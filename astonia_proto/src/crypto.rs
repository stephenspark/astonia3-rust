//! Authenticated encrypted transport (`X25519` ephemeral key exchange + `SHA-256` key derivation
//! + `ChaCha20-Poly1305` AEAD framing) replacing cleartext TCP and legacy XOR password obfuscation.

use std::io::{self, Read, Write};

use chacha20poly1305::aead::{Aead, AeadInOut, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

/// 4-byte protocol magic + version prefix for the encrypted handshake.
pub const HANDSHAKE_MAGIC: [u8; 4] = [0xA3, 0xE1, 0x01, 0x00];
/// Handshake message length: 4-byte magic + 32-byte X25519 public key.
pub const HANDSHAKE_LEN: usize = 36;
/// Poly1305 authentication tag length in bytes.
pub const AEAD_TAG_LEN: usize = 16;
/// Maximum encrypted frame payload length (including AEAD tag).
pub const MAX_CIPHER_FRAME: usize = 262_144;
/// Maximum buffered raw ciphertext bytes allowed in the receive queue.
pub const MAX_RX_RAW_BUF: usize = MAX_CIPHER_FRAME * 2;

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

    /// Encode this side's 36-byte hello packet (`HANDSHAKE_MAGIC || public_key`).
    pub fn encode_hello(&self) -> [u8; HANDSHAKE_LEN] {
        let mut out = [0u8; HANDSHAKE_LEN];
        out[..4].copy_from_slice(&HANDSHAKE_MAGIC);
        out[4..36].copy_from_slice(self.public.as_bytes());
        out
    }

    /// Parse a 36-byte peer hello packet, validating the magic header.
    pub fn parse_hello(buf: &[u8]) -> Result<[u8; 32], &'static str> {
        if buf.len() < HANDSHAKE_LEN {
            return Err("incomplete handshake");
        }
        if buf[..4] != HANDSHAKE_MAGIC {
            return Err("invalid encrypted handshake header");
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&buf[4..36]);
        Ok(key)
    }

    /// Complete the X25519 handshake and derive directional ChaCha20-Poly1305 session keys.
    pub fn finish(
        self,
        peer_pub: [u8; 32],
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

        let c2s_key = derive_key(b"astonia3-aead-v1-c2s", shared.as_bytes(), c_pub, s_pub);
        let s2c_key = derive_key(b"astonia3-aead-v1-s2c", shared.as_bytes(), c_pub, s_pub);
        let c2s_iv = derive_iv(b"astonia3-aead-v1-iv-c2s", shared.as_bytes(), c_pub, s_pub);
        let s2c_iv = derive_iv(b"astonia3-aead-v1-iv-s2c", shared.as_bytes(), c_pub, s_pub);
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

fn derive_key(label: &[u8], shared: &[u8; 32], c_pub: &[u8; 32], s_pub: &[u8; 32]) -> Key {
    let mut h = Sha256::new();
    h.update(label);
    h.update(shared);
    h.update(c_pub);
    h.update(s_pub);
    let digest: [u8; 32] = h.finalize().into();
    Key::from(digest)
}

fn derive_iv(label: &[u8], shared: &[u8; 32], c_pub: &[u8; 32], s_pub: &[u8; 32]) -> [u8; 12] {
    let mut h = Sha256::new();
    h.update(label);
    h.update(shared);
    h.update(c_pub);
    h.update(s_pub);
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

    /// Perform a blocking client-side handshake over a connected `Read + Write` stream.
    pub fn client_handshake_blocking<S: Read + Write>(stream: &mut S) -> io::Result<Self> {
        let hs = HandshakeState::generate().map_err(io::Error::other)?;
        stream.write_all(&hs.encode_hello())?;
        let mut peer_hello = [0u8; HANDSHAKE_LEN];
        stream.read_exact(&mut peer_hello)?;
        let peer_pub = HandshakeState::parse_hello(&peer_hello)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        hs.finish(peer_pub, false).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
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

    #[test]
    fn handshake_and_bidirectional_aead_roundtrip() {
        let c_hs = HandshakeState::generate().unwrap();
        let s_hs = HandshakeState::generate().unwrap();
        let c_hello = c_hs.encode_hello();
        let s_hello = s_hs.encode_hello();

        let c_pub = HandshakeState::parse_hello(&c_hello).unwrap();
        let s_pub = HandshakeState::parse_hello(&s_hello).unwrap();

        let mut client = c_hs.finish(s_pub, false).unwrap();
        let mut server = s_hs.finish(c_pub, true).unwrap();

        let msg = b"secret_user\0super_secret_pw";
        let frame = client.encrypt_frame(msg).unwrap();
        // Ciphertext must not contain plaintext password bytes.
        assert!(!frame.windows(15).any(|w| w == b"super_secret_pw"));

        // Feed in two partial chunks to test non-blocking reassembly.
        server.push_ciphertext(&frame[..7]).unwrap();
        assert!(server.next_plaintext().unwrap().is_none());
        server.push_ciphertext(&frame[7..]).unwrap();
        assert_eq!(server.next_plaintext().unwrap().as_deref(), Some(msg.as_slice()));

        // Reverse direction (server -> client).
        let reply = b"welcome";
        let s_frame = server.encrypt_frame(reply).unwrap();
        client.push_ciphertext(&s_frame).unwrap();
        assert_eq!(client.next_plaintext().unwrap().as_deref(), Some(reply.as_slice()));
    }

    #[test]
    fn tampered_ciphertext_is_rejected() {
        let c_hs = HandshakeState::generate().unwrap();
        let s_hs = HandshakeState::generate().unwrap();
        let c_pub = HandshakeState::parse_hello(&c_hs.encode_hello()).unwrap();
        let s_pub = HandshakeState::parse_hello(&s_hs.encode_hello()).unwrap();

        let mut client = c_hs.finish(s_pub, false).unwrap();
        let mut server = s_hs.finish(c_pub, true).unwrap();

        let mut frame = client.encrypt_frame(b"hello world").unwrap();
        frame[6] ^= 0xFF;
        server.push_ciphertext(&frame).unwrap();
        assert!(server.next_plaintext().is_err());
    }

    #[test]
    fn rejects_low_order_public_key_and_bad_magic() {
        let c_hs = HandshakeState::generate().unwrap();
        assert!(c_hs.finish([0u8; 32], false).is_err());
        assert!(HandshakeState::parse_hello(&[0u8; HANDSHAKE_LEN]).is_err());
    }

    #[test]
    fn encrypt_frame_into_reuses_buffer_and_roundtrips() {
        let c_hs = HandshakeState::generate().unwrap();
        let s_hs = HandshakeState::generate().unwrap();
        let c_pub = HandshakeState::parse_hello(&c_hs.encode_hello()).unwrap();
        let s_pub = HandshakeState::parse_hello(&s_hs.encode_hello()).unwrap();

        let mut client = c_hs.finish(s_pub, false).unwrap();
        let mut server = s_hs.finish(c_pub, true).unwrap();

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
