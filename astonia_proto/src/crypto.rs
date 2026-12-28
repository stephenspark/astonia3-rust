//! Authenticated encrypted transport (`X25519` ephemeral key exchange + `Ed25519` server
//! identity authentication + `SHA-256` key derivation + `ChaCha20-Poly1305` AEAD framing).
//!
//! Protocol v2 (`HANDSHAKE_MAGIC = [0xA3, 0xE1, 0x02, 0x00]`):
//! 1. Client -> Server (36 bytes): `HANDSHAKE_MAGIC || client_x25519_pub (32)`
//! 2. Server -> Client (132 bytes):
//!    `HANDSHAKE_MAGIC || server_x25519_pub (32) || server_ed25519_pub (32) || ed25519_sig (64)`
//!    where `ed25519_sig` signs `SHA-256("astonia3-handshake-v2" || magic || client_x25519_pub || server_x25519_pub || server_ed25519_pub)`.
//! 3. Client verifies the Ed25519 signature strictly and enforces server key pinning (`ASTONIA_SERVER_PUBKEY`
//!    or `ServerKeyPolicy::Pinned`) or SSH-style Trust-On-First-Use (`ServerKeyPolicy::Tofu`), rejecting any
//!    active MITM substitution or identity mismatch before credentials are transmitted.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use chacha20poly1305::aead::{Aead, AeadInOut, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

/// 4-byte protocol magic + version prefix for the authenticated v2 handshake.
pub const HANDSHAKE_MAGIC: [u8; 4] = [0xA3, 0xE1, 0x02, 0x00];
/// Client hello message length: 4-byte magic + 32-byte ephemeral X25519 public key.
pub const HANDSHAKE_LEN: usize = 36;
/// Server hello message length: 4-byte magic + 32-byte X25519 pub + 32-byte Ed25519 pub + 64-byte Ed25519 signature.
pub const SERVER_HELLO_LEN: usize = 4 + 32 + 32 + 64;
/// Poly1305 authentication tag length in bytes.
pub const AEAD_TAG_LEN: usize = 16;
/// Maximum encrypted frame payload length (including AEAD tag).
pub const MAX_CIPHER_FRAME: usize = 262_144;
/// Maximum buffered raw ciphertext bytes allowed in the receive queue.
pub const MAX_RX_RAW_BUF: usize = MAX_CIPHER_FRAME * 2;

/// Encode 32 bytes as lowercase 64-character hex.
pub fn encode_hex32(bytes: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Decode a 64-character hex string into 32 bytes.
pub fn decode_hex32(hex: &str) -> Result<[u8; 32], &'static str> {
    let s = hex.trim();
    if s.len() != 64 || !s.is_ascii() {
        return Err("expected 64-char hex public key");
    }
    let mut out = [0u8; 32];
    let raw = s.as_bytes();
    for i in 0..32 {
        let hi = hex_nibble(raw[i * 2]).ok_or("invalid hex character")?;
        let lo = hex_nibble(raw[i * 2 + 1]).ok_or("invalid hex character")?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

#[inline]
fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Long-term server Ed25519 identity keypair used to authenticate ephemeral X25519 handshakes.
pub struct ServerIdentityKey {
    signing: SigningKey,
}

impl ServerIdentityKey {
    /// Generate a fresh Ed25519 identity keypair from the OS CSPRNG.
    pub fn generate() -> Result<Self, &'static str> {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|_| "OS CSPRNG unavailable")?;
        Ok(Self { signing: SigningKey::from_bytes(&seed) })
    }

    /// Construct from a 32-byte secret seed.
    pub fn from_bytes(seed: [u8; 32]) -> Self {
        Self { signing: SigningKey::from_bytes(&seed) }
    }

    /// Load an existing Ed25519 identity key from `path` (64-char hex seed), or generate and
    /// persist a new one if the file does not exist yet.
    pub fn load_or_create(path: &Path) -> io::Result<Self> {
        if path.exists() {
            let text = fs::read_to_string(path)?;
            let seed =
                decode_hex32(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            return Ok(Self::from_bytes(seed));
        }
        let key = Self::generate().map_err(io::Error::other)?;
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let hex = encode_hex32(&key.signing.to_bytes());
        fs::write(path, format!("{hex}\n"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        }
        Ok(key)
    }

    /// 32-byte compressed Ed25519 public key.
    pub fn public_key_bytes(&self) -> [u8; 32] {
        self.signing.verifying_key().to_bytes()
    }

    /// 64-character lowercase hex fingerprint of the server's Ed25519 public key.
    pub fn public_key_hex(&self) -> String {
        encode_hex32(&self.public_key_bytes())
    }
}

/// Client verification policy for authenticating the server's Ed25519 identity key.
#[derive(Clone, Debug)]
pub enum ServerKeyPolicy {
    /// Require an exact pinned 32-byte Ed25519 public key (zero TOFU window).
    Pinned([u8; 32]),
    /// SSH-style Trust-On-First-Use persisted per `endpoint` (`host:port`) in `store_path`.
    /// First connection records the key; any subsequent mismatch hard-fails as potential MITM.
    Tofu { endpoint: String, store_path: PathBuf },
}

impl ServerKeyPolicy {
    /// Build a policy that honors `ASTONIA_SERVER_PUBKEY` (64-char hex pin) when set,
    /// falling back to persistent TOFU in `store_path` for `endpoint`.
    pub fn from_env_or_tofu(endpoint: impl Into<String>, store_path: PathBuf) -> Self {
        if let Ok(hex) = std::env::var("ASTONIA_SERVER_PUBKEY")
            && let Ok(pk) = decode_hex32(&hex)
        {
            return Self::Pinned(pk);
        }
        Self::Tofu { endpoint: endpoint.into(), store_path }
    }

    /// Verify `server_id_pub` against this policy (persisting on first use for TOFU).
    pub fn verify(&self, server_id_pub: &[u8; 32]) -> Result<(), String> {
        let got_hex = encode_hex32(server_id_pub);
        match self {
            Self::Pinned(expected) => {
                if server_id_pub == expected {
                    Ok(())
                } else {
                    Err(format!(
                        "server identity key mismatch (possible MITM): expected {}, got {got_hex}",
                        encode_hex32(expected)
                    ))
                }
            }
            Self::Tofu { endpoint, store_path } => {
                let mut map = BTreeMap::<String, String>::new();
                if let Ok(text) = fs::read_to_string(store_path) {
                    for line in text.lines() {
                        let line = line.trim();
                        if line.is_empty() || line.starts_with('#') {
                            continue;
                        }
                        if let Some((k, v)) = line.split_once('=') {
                            map.insert(k.trim().to_string(), v.trim().to_ascii_lowercase());
                        }
                    }
                }
                if let Some(expected_hex) = map.get(endpoint) {
                    if expected_hex == &got_hex {
                        Ok(())
                    } else {
                        Err(format!(
                            "SERVER IDENTITY KEY CHANGED for {endpoint} (possible MITM attack!): expected {expected_hex}, got {got_hex}"
                        ))
                    }
                } else {
                    map.insert(endpoint.clone(), got_hex);
                    let mut out = String::from(
                        "# Astonia 3 known server Ed25519 identity keys (endpoint=pubkey_hex)\n",
                    );
                    for (k, v) in &map {
                        out.push_str(k);
                        out.push('=');
                        out.push_str(v);
                        out.push('\n');
                    }
                    let _ = fs::write(store_path, out);
                    Ok(())
                }
            }
        }
    }
}

fn handshake_transcript(
    client_x25519_pub: &[u8; 32],
    server_x25519_pub: &[u8; 32],
    server_id_pub: &[u8; 32],
) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"astonia3-handshake-v2");
    h.update(HANDSHAKE_MAGIC);
    h.update(client_x25519_pub);
    h.update(server_x25519_pub);
    h.update(server_id_pub);
    h.finalize().into()
}

/// Ephemeral X25519 handshake state for either client or server.
pub struct HandshakeState {
    secret: StaticSecret,
    public: PublicKey,
}

impl HandshakeState {
    /// Generate a fresh ephemeral X25519 keypair using the OS CSPRNG.
    pub fn generate() -> Result<Self, &'static str> {
        let mut raw = [0u8; 32];
        getrandom::fill(&mut raw).map_err(|_| "OS CSPRNG unavailable")?;
        let secret = StaticSecret::from(raw);
        let public = PublicKey::from(&secret);
        Ok(Self { secret, public })
    }

    /// Return this side's 32-byte ephemeral X25519 public key.
    pub fn public_bytes(&self) -> &[u8; 32] {
        self.public.as_bytes()
    }

    /// Encode the client's 36-byte hello packet (`HANDSHAKE_MAGIC || client_x25519_pub`).
    pub fn encode_hello(&self) -> [u8; HANDSHAKE_LEN] {
        let mut out = [0u8; HANDSHAKE_LEN];
        out[..4].copy_from_slice(&HANDSHAKE_MAGIC);
        out[4..36].copy_from_slice(self.public.as_bytes());
        out
    }

    /// Parse a 36-byte client hello packet, validating the v2 magic header.
    pub fn parse_hello(buf: &[u8]) -> Result<[u8; 32], &'static str> {
        if buf.len() < HANDSHAKE_LEN {
            return Err("incomplete handshake");
        }
        if buf[..4] != HANDSHAKE_MAGIC {
            return Err("invalid or unauthenticated handshake header");
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&buf[4..36]);
        Ok(key)
    }

    /// Encode the server's 132-byte authenticated hello packet:
    /// `HANDSHAKE_MAGIC || server_x25519_pub (32) || server_ed25519_pub (32) || ed25519_sig (64)`.
    pub fn encode_server_hello(
        &self,
        client_x25519_pub: &[u8; 32],
        identity: &ServerIdentityKey,
    ) -> [u8; SERVER_HELLO_LEN] {
        let server_id_pub = identity.public_key_bytes();
        let transcript =
            handshake_transcript(client_x25519_pub, self.public.as_bytes(), &server_id_pub);
        let sig = identity.signing.sign(&transcript);

        let mut out = [0u8; SERVER_HELLO_LEN];
        out[..4].copy_from_slice(&HANDSHAKE_MAGIC);
        out[4..36].copy_from_slice(self.public.as_bytes());
        out[36..68].copy_from_slice(&server_id_pub);
        out[68..132].copy_from_slice(&sig.to_bytes());
        out
    }

    /// Parse and cryptographically authenticate a 132-byte server hello packet against
    /// `client_x25519_pub` and `policy`, returning `(server_x25519_pub, server_ed25519_pub)`.
    pub fn parse_and_verify_server_hello(
        buf: &[u8],
        client_x25519_pub: &[u8; 32],
        policy: &ServerKeyPolicy,
    ) -> Result<([u8; 32], [u8; 32]), String> {
        if buf.len() < SERVER_HELLO_LEN {
            return Err("incomplete server handshake".into());
        }
        if buf[..4] != HANDSHAKE_MAGIC {
            return Err("invalid or unauthenticated server handshake header".into());
        }
        let mut server_x25519_pub = [0u8; 32];
        server_x25519_pub.copy_from_slice(&buf[4..36]);
        let mut server_id_pub = [0u8; 32];
        server_id_pub.copy_from_slice(&buf[36..68]);
        let mut sig_bytes = [0u8; 64];
        sig_bytes.copy_from_slice(&buf[68..132]);

        let vk = VerifyingKey::from_bytes(&server_id_pub)
            .map_err(|_| "invalid server Ed25519 public key".to_string())?;
        let sig = Signature::from_bytes(&sig_bytes);
        let transcript =
            handshake_transcript(client_x25519_pub, &server_x25519_pub, &server_id_pub);
        vk.verify_strict(&transcript, &sig).map_err(|_| {
            "server handshake signature verification failed (possible MITM)".to_string()
        })?;

        policy.verify(&server_id_pub)?;
        Ok((server_x25519_pub, server_id_pub))
    }

    /// Complete the authenticated X25519 handshake and derive directional ChaCha20-Poly1305
    /// session keys bound to `(shared_secret, client_x25519_pub, server_x25519_pub, server_id_pub)`.
    pub fn finish_authenticated(
        self,
        peer_pub: [u8; 32],
        server_id_pub: &[u8; 32],
        is_server: bool,
    ) -> Result<EncryptedChannel, &'static str> {
        let peer = PublicKey::from(peer_pub);
        let shared = self.secret.diffie_hellman(&peer);
        if !shared.was_contributory() {
            return Err("rejected low-order peer public key");
        }
        let (c_pub, s_pub) = if is_server {
            (&peer_pub, self.public.as_bytes())
        } else {
            (self.public.as_bytes(), &peer_pub)
        };

        let c2s_key =
            derive_key(b"astonia3-aead-v2-c2s", shared.as_bytes(), c_pub, s_pub, server_id_pub);
        let s2c_key =
            derive_key(b"astonia3-aead-v2-s2c", shared.as_bytes(), c_pub, s_pub, server_id_pub);
        let c2s_iv =
            derive_iv(b"astonia3-aead-v2-iv-c2s", shared.as_bytes(), c_pub, s_pub, server_id_pub);
        let s2c_iv =
            derive_iv(b"astonia3-aead-v2-iv-s2c", shared.as_bytes(), c_pub, s_pub, server_id_pub);
        let (tx_key, rx_key, tx_iv, rx_iv) = if is_server {
            (s2c_key, c2s_key, s2c_iv, c2s_iv)
        } else {
            (c2s_key, s2c_key, c2s_iv, s2c_iv)
        };

        Ok(EncryptedChannel {
            tx: ChaCha20Poly1305::new(&tx_key),
            rx: ChaCha20Poly1305::new(&rx_key),
            tx_iv,
            rx_iv,
            tx_nonce: 0,
            rx_nonce: 0,
            rx_raw: Vec::new(),
        })
    }
}

fn derive_key(
    label: &[u8],
    shared: &[u8; 32],
    c_pub: &[u8; 32],
    s_pub: &[u8; 32],
    server_id_pub: &[u8; 32],
) -> Key {
    let mut h = Sha256::new();
    h.update(label);
    h.update(shared);
    h.update(c_pub);
    h.update(s_pub);
    h.update(server_id_pub);
    let digest: [u8; 32] = h.finalize().into();
    Key::from(digest)
}

fn derive_iv(
    label: &[u8],
    shared: &[u8; 32],
    c_pub: &[u8; 32],
    s_pub: &[u8; 32],
    server_id_pub: &[u8; 32],
) -> [u8; 12] {
    let mut h = Sha256::new();
    h.update(label);
    h.update(shared);
    h.update(c_pub);
    h.update(s_pub);
    h.update(server_id_pub);
    let digest: [u8; 32] = h.finalize().into();
    std::array::from_fn(|i| digest[i])
}

/// TLS 1.3-style per-record nonce (`iv XOR counter_le`) derived from session key material.
#[inline]
fn make_nonce(iv: &[u8; 12], counter: u64) -> Nonce {
    let c = counter.to_le_bytes();
    let bytes: [u8; 12] = std::array::from_fn(|i| if i < 4 { iv[i] } else { iv[i] ^ c[i - 4] });
    Nonce::from(bytes)
}

/// Directional ChaCha20-Poly1305 framed stream with monotonic nonces and bounded RX reassembly.
pub struct EncryptedChannel {
    tx: ChaCha20Poly1305,
    rx: ChaCha20Poly1305,
    tx_iv: [u8; 12],
    rx_iv: [u8; 12],
    tx_nonce: u64,
    rx_nonce: u64,
    rx_raw: Vec<u8>,
}

impl EncryptedChannel {
    /// Encrypt `plaintext` in-place into `out` as a length-prefixed AEAD frame
    /// (`[u32_le len][ciphertext+tag]`), reusing `out`'s allocation with zero extra copies.
    pub fn encrypt_frame_into(
        &mut self,
        plaintext: &[u8],
        out: &mut Vec<u8>,
    ) -> Result<(), &'static str> {
        if plaintext.len() + AEAD_TAG_LEN > MAX_CIPHER_FRAME {
            return Err("plaintext exceeds max encrypted frame size");
        }
        if self.tx_nonce == u64::MAX {
            return Err("tx nonce exhausted");
        }
        let nonce = make_nonce(&self.tx_iv, self.tx_nonce);
        let ct_len = plaintext.len() + AEAD_TAG_LEN;
        out.clear();
        out.reserve(4 + ct_len);
        out.extend_from_slice(&(ct_len as u32).to_le_bytes());
        out.extend_from_slice(plaintext);
        let tag = self
            .tx
            .encrypt_inout_detached(&nonce, b"", (&mut out[4..]).into())
            .map_err(|_| "AEAD encryption failed")?;
        out.extend_from_slice(&tag);
        self.tx_nonce += 1;
        Ok(())
    }

    /// Encrypt `plaintext` into a length-prefixed AEAD frame (`[u32_le len][ciphertext+tag]`).
    pub fn encrypt_frame(&mut self, plaintext: &[u8]) -> Result<Vec<u8>, &'static str> {
        let mut frame = Vec::with_capacity(4 + plaintext.len() + AEAD_TAG_LEN);
        self.encrypt_frame_into(plaintext, &mut frame)?;
        Ok(frame)
    }

    /// Append raw ciphertext bytes received from TCP into the bounded reassembly buffer.
    pub fn push_ciphertext(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        if self.rx_raw.len().saturating_add(bytes.len()) > MAX_RX_RAW_BUF {
            return Err("encrypted receive buffer overflow");
        }
        self.rx_raw.extend_from_slice(bytes);
        Ok(())
    }

    /// Attempt to decode and authenticate the next complete frame from the RX buffer.
    pub fn next_plaintext(&mut self) -> Result<Option<Vec<u8>>, &'static str> {
        if self.rx_raw.len() < 4 {
            return Ok(None);
        }
        let frame_len =
            u32::from_le_bytes([self.rx_raw[0], self.rx_raw[1], self.rx_raw[2], self.rx_raw[3]])
                as usize;
        if !(AEAD_TAG_LEN..=MAX_CIPHER_FRAME).contains(&frame_len) {
            return Err("invalid encrypted frame length");
        }
        if self.rx_raw.len() < 4 + frame_len {
            return Ok(None);
        }
        if self.rx_nonce == u64::MAX {
            return Err("rx nonce exhausted");
        }
        let nonce = make_nonce(&self.rx_iv, self.rx_nonce);
        let pt = self
            .rx
            .decrypt(&nonce, &self.rx_raw[4..4 + frame_len])
            .map_err(|_| "AEAD authentication failed")?;
        self.rx_raw.drain(..4 + frame_len);
        self.rx_nonce += 1;
        Ok(Some(pt))
    }

    /// Perform an authenticated blocking client-side handshake over `stream`, verifying
    /// the server's Ed25519 signature and enforcing `policy` (pinned key or TOFU).
    pub fn client_handshake_blocking_with_policy<S: Read + Write>(
        stream: &mut S,
        policy: &ServerKeyPolicy,
    ) -> io::Result<Self> {
        let hs = HandshakeState::generate().map_err(io::Error::other)?;
        let client_pub = *hs.public_bytes();
        stream.write_all(&hs.encode_hello())?;
        let mut server_hello = [0u8; SERVER_HELLO_LEN];
        stream.read_exact(&mut server_hello)?;
        let (server_x25519_pub, server_id_pub) =
            HandshakeState::parse_and_verify_server_hello(&server_hello, &client_pub, policy)
                .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;
        hs.finish_authenticated(server_x25519_pub, &server_id_pub, false)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    /// Encrypt and write a single frame to a blocking writer.
    pub fn write_frame_blocking<W: Write>(
        &mut self,
        writer: &mut W,
        plaintext: &[u8],
    ) -> io::Result<()> {
        let frame = self.encrypt_frame(plaintext).map_err(io::Error::other)?;
        writer.write_all(&frame)
    }

    /// Read and decrypt a single frame from a blocking reader.
    pub fn read_frame_blocking<R: Read>(&mut self, reader: &mut R) -> io::Result<Vec<u8>> {
        let mut len_buf = [0u8; 4];
        reader.read_exact(&mut len_buf)?;
        let frame_len = u32::from_le_bytes(len_buf) as usize;
        if !(AEAD_TAG_LEN..=MAX_CIPHER_FRAME).contains(&frame_len) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid encrypted frame length",
            ));
        }
        let mut ct = vec![0u8; frame_len];
        reader.read_exact(&mut ct)?;
        if self.rx_nonce == u64::MAX {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "rx nonce exhausted"));
        }
        let nonce = make_nonce(&self.rx_iv, self.rx_nonce);
        let pt = self.rx.decrypt(&nonce, ct.as_slice()).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidData, "AEAD authentication failed")
        })?;
        self.rx_nonce += 1;
        Ok(pt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (EncryptedChannel, EncryptedChannel) {
        let id = ServerIdentityKey::generate().unwrap();
        let policy = ServerKeyPolicy::Pinned(id.public_key_bytes());
        let c_hs = HandshakeState::generate().unwrap();
        let s_hs = HandshakeState::generate().unwrap();
        let c_hello = c_hs.encode_hello();
        let c_pub = HandshakeState::parse_hello(&c_hello).unwrap();
        let s_hello = s_hs.encode_server_hello(&c_pub, &id);
        let (s_pub, s_id_pub) =
            HandshakeState::parse_and_verify_server_hello(&s_hello, c_hs.public_bytes(), &policy)
                .unwrap();

        let client = c_hs.finish_authenticated(s_pub, &s_id_pub, false).unwrap();
        let server = s_hs.finish_authenticated(c_pub, &id.public_key_bytes(), true).unwrap();
        (client, server)
    }

    #[test]
    fn handshake_and_bidirectional_aead_roundtrip() {
        let (mut client, mut server) = pair();

        let msg = b"secret_user\0super_secret_pw";
        let frame = client.encrypt_frame(msg).unwrap();
        assert!(!frame.windows(15).any(|w| w == b"super_secret_pw"));

        server.push_ciphertext(&frame[..7]).unwrap();
        assert!(server.next_plaintext().unwrap().is_none());
        server.push_ciphertext(&frame[7..]).unwrap();
        assert_eq!(server.next_plaintext().unwrap().as_deref(), Some(msg.as_slice()));

        let reply = b"welcome";
        let s_frame = server.encrypt_frame(reply).unwrap();
        client.push_ciphertext(&s_frame).unwrap();
        assert_eq!(client.next_plaintext().unwrap().as_deref(), Some(reply.as_slice()));
    }

    #[test]
    fn mitm_identity_substitution_and_forged_signature_are_rejected() {
        let real_id = ServerIdentityKey::generate().unwrap();
        let mitm_id = ServerIdentityKey::generate().unwrap();
        let c_hs = HandshakeState::generate().unwrap();
        let s_hs = HandshakeState::generate().unwrap();
        let c_pub = HandshakeState::parse_hello(&c_hs.encode_hello()).unwrap();

        // 1. Pinned policy rejects MITM signing with a rogue identity key.
        let mitm_hello = s_hs.encode_server_hello(&c_pub, &mitm_id);
        let pinned = ServerKeyPolicy::Pinned(real_id.public_key_bytes());
        assert!(
            HandshakeState::parse_and_verify_server_hello(&mitm_hello, &c_pub, &pinned).is_err()
        );

        // 2. MITM swapping server ephemeral X25519 key while replaying real server signature fails verification.
        let mut tampered_hello = s_hs.encode_server_hello(&c_pub, &real_id);
        tampered_hello[4] ^= 0xFF;
        assert!(
            HandshakeState::parse_and_verify_server_hello(&tampered_hello, &c_pub, &pinned)
                .is_err()
        );

        // 3. TOFU policy accepts first-seen server key, then rejects any subsequent MITM key change.
        let tmp_store =
            std::env::temp_dir().join(format!("astonia_tofu_test_{}.dat", std::process::id()));
        let _ = fs::remove_file(&tmp_store);
        let tofu = ServerKeyPolicy::Tofu {
            endpoint: "127.0.0.1:5556".into(),
            store_path: tmp_store.clone(),
        };
        let legit_hello = s_hs.encode_server_hello(&c_pub, &real_id);
        assert!(HandshakeState::parse_and_verify_server_hello(&legit_hello, &c_pub, &tofu).is_ok());
        assert!(
            HandshakeState::parse_and_verify_server_hello(&mitm_hello, &c_pub, &tofu).is_err(),
            "TOFU must reject changed server identity key on reconnect"
        );
        let _ = fs::remove_file(&tmp_store);
    }

    #[test]
    fn tampered_ciphertext_is_rejected() {
        let (mut client, mut server) = pair();
        let mut frame = client.encrypt_frame(b"hello world").unwrap();
        frame[6] ^= 0xFF;
        server.push_ciphertext(&frame).unwrap();
        assert!(server.next_plaintext().is_err());
    }

    #[test]
    fn rejects_low_order_public_key_and_bad_magic() {
        let c_hs = HandshakeState::generate().unwrap();
        assert!(c_hs.finish_authenticated([0u8; 32], &[1u8; 32], false).is_err());
        assert!(HandshakeState::parse_hello(&[0u8; HANDSHAKE_LEN]).is_err());
    }

    #[test]
    fn encrypt_frame_into_reuses_buffer_and_roundtrips() {
        let (mut client, mut server) = pair();
        let mut scratch = Vec::with_capacity(256);
        let orig_cap = scratch.capacity();
        for i in 0u8..8 {
            let msg = [i; 32];
            client.encrypt_frame_into(&msg, &mut scratch).unwrap();
            assert_eq!(scratch.capacity(), orig_cap);
            server.push_ciphertext(&scratch).unwrap();
            assert_eq!(server.next_plaintext().unwrap().as_deref(), Some(msg.as_slice()));
        }
    }
}
