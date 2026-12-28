//! Pure-Rust Astonia 3 Server (Phase 3: Multi-Zone World, Visual Effects,
//! AI Companion, Persistent Depot, Banking & Quest Log).

mod commands;
mod companion;
mod db;
mod items;
mod map;
mod packets;
#[cfg(test)]
mod playthrough_tests;
mod quests;
mod security;
mod session;
mod templates;
mod wire;
mod world;
mod zones;

use std::collections::{HashMap, HashSet};
use std::env;
use std::io::{ErrorKind, Read};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use astonia_proto::crypto::{HANDSHAKE_LEN, HandshakeState, ServerIdentityKey};
use astonia_proto::{
    ACCT_OP_CREATE, ACCT_OP_DELETE, ACCT_REQ_MAGIC, CREATE_FLAG_FEMALE, CREATE_FLAG_MAGE,
    CREATE_PKT_LEN, DEFAULT_PORT, DELETE_PKT_LEN, IF_NODROP, IF_QUEST, MAX_PASSWORD, MAX_USERNAME,
    PAC_IDLE, PAC_KILL, PAC_MOVE, PAC_TAKE, PAC_USE, TICKS, read_cstr,
};
use db::{SqliteStore, Store};
use quests::QuestCatalog;
use security::{
    ACCT_WRITE_LIMIT, ACCT_WRITE_WINDOW, AUTH_FAIL_LIMIT, AUTH_FAIL_WINDOW, IpRateLimiter,
    MAX_CLIENT_INBUF, MAX_CONNS_PER_IP, MAX_PREAUTH_CONNECTIONS, MAX_TOTAL_CONNECTIONS,
    PREAUTH_TIMEOUT, allocate_free_cn,
};
use wire::{
    ClientViewport, SFX_AGGRO, SFX_CHIME, SFX_DEATH_FEMALE, SFX_DEATH_MALE, SFX_EXPLODE,
    SFX_FREEZE, SFX_HURT_FEMALE, SFX_HURT_MALE, SFX_WARCRY, ViewportParams, VisibleChar,
    sound_vol_pan,
};
use world::{PlayerIntent, SPAWN_X, SPAWN_Y, World};
use zones::ZoneManager;

use packets::{consume_client_commands, step_player_intent};
use session::*;

struct Config {
    port: u16,
    db_path: PathBuf,
    map_path: PathBuf,
    zones_dir: Option<PathBuf>,
    quest_dir: PathBuf,
    grant_admins: Vec<String>,
    backup_interval_mins: u64,
    backup_on_start: bool,
    seed_qa: bool,
    qa_commands: bool,
    tick_hz: u32,
}

fn parse_tick_hz(val: &str) -> Option<u32> {
    let hz: u32 = val.parse().ok()?;
    (1..=600).contains(&hz).then_some(hz)
}

impl Config {
    fn from_args() -> Self {
        let mut cfg = Self {
            port: DEFAULT_PORT,
            db_path: PathBuf::from("astonia.db"),
            map_path: PathBuf::from("data/zones/1/zone.toml"),
            zones_dir: None,
            quest_dir: PathBuf::from("data/quests"),
            grant_admins: Vec::new(),
            backup_interval_mins: 60,
            backup_on_start: false,
            seed_qa: false,
            qa_commands: false,
            tick_hz: TICKS,
        };
        let args: Vec<String> = env::args().collect();
        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "--port" if i + 1 < args.len() => {
                    if let Ok(p) = args[i + 1].parse() {
                        cfg.port = p;
                    }
                    i += 1;
                }
                "--db" if i + 1 < args.len() => {
                    cfg.db_path = PathBuf::from(&args[i + 1]);
                    i += 1;
                }
                "--map" if i + 1 < args.len() => {
                    cfg.map_path = PathBuf::from(&args[i + 1]);
                    i += 1;
                }
                "--zones" if i + 1 < args.len() => {
                    cfg.zones_dir = Some(PathBuf::from(&args[i + 1]));
                    i += 1;
                }
                "--quests" if i + 1 < args.len() => {
                    cfg.quest_dir = PathBuf::from(&args[i + 1]);
                    i += 1;
                }
                "--grant-admin" if i + 1 < args.len() => {
                    cfg.grant_admins.push(args[i + 1].clone());
                    i += 1;
                }
                "--backup-interval-mins" if i + 1 < args.len() => {
                    if let Ok(m) = args[i + 1].parse() {
                        cfg.backup_interval_mins = m;
                    }
                    i += 1;
                }
                "--backup-on-start" => {
                    cfg.backup_on_start = true;
                }
                "--seed-qa" => {
                    cfg.seed_qa = true;
                }
                "--qa-commands" => {
                    cfg.qa_commands = true;
                }
                "--tick-hz" if i + 1 < args.len() => {
                    if let Some(hz) = parse_tick_hz(&args[i + 1]) {
                        cfg.tick_hz = hz;
                    } else {
                        eprintln!(
                            "warning: ignoring invalid --tick-hz '{}' (expected 1..=600)",
                            args[i + 1]
                        );
                    }
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }
        cfg
    }

    fn resolve_zones_root(&self) -> PathBuf {
        if let Some(ref z) = self.zones_dir {
            return z.clone();
        }
        self.map_path
            .parent()
            .and_then(|p| p.parent())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("data/zones"))
    }
}

static SHUTDOWN_SIGNAL: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
fn install_shutdown_handler() {
    extern "system" fn handler(ctrl_type: u32) -> i32 {
        match ctrl_type {
            0 | 1 | 2 | 6 => {
                SHUTDOWN_SIGNAL.store(true, Ordering::SeqCst);
                1
            }
            _ => 0,
        }
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<extern "system" fn(u32) -> i32>, add: i32) -> i32;
    }
    unsafe {
        SetConsoleCtrlHandler(Some(handler), 1);
    }
}

#[cfg(unix)]
fn install_shutdown_handler() {
    extern "C" fn handler(_sig: i32) {
        SHUTDOWN_SIGNAL.store(true, Ordering::SeqCst);
    }
    unsafe extern "C" {
        fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    }
    unsafe {
        signal(2, handler); // SIGINT
        signal(15, handler); // SIGTERM
    }
}

#[cfg(not(any(windows, unix)))]
fn install_shutdown_handler() {}

enum DbJob {
    SaveChar { ch: Box<db::CharacterRecord>, epoch: u64 },
    Backup(PathBuf),
    Shutdown,
}

/// Offloads periodic SQLite autosaves and `VACUUM INTO` rolling backups onto a dedicated
/// WAL-mode worker thread so disk I/O never stalls the 60 Hz game tick loop.
struct DbWorker {
    tx: Sender<DbJob>,
    handle: Option<JoinHandle<()>>,
}

impl DbWorker {
    fn spawn(db_path: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel::<DbJob>();
        let saver_tx = tx.clone();
        db::register_async_char_saver(move |ch| {
            let epoch = db::next_char_save_epoch(ch.id);
            let _ = saver_tx.send(DbJob::SaveChar { ch: Box::new(ch.clone()), epoch });
        });
        let handle = thread::Builder::new()
            .name("sqlite-persist".into())
            .spawn(move || {
                let Ok(worker_store) = SqliteStore::open(&db_path) else {
                    eprintln!("[db-worker] failed to open {}", db_path.display());
                    return;
                };
                while let Ok(job) = rx.recv() {
                    match job {
                        DbJob::SaveChar { ch, epoch } => {
                            if let Err(e) = worker_store.save_character_if_current(&ch, epoch) {
                                eprintln!("[db-worker] autosave error for {}: {e}", ch.name);
                            }
                        }
                        DbJob::Backup(path) => match run_rolling_backup(&worker_store, &path) {
                            Ok(bak) => {
                                println!("[backup] async snapshot saved to {}", bak.display())
                            }
                            Err(e) => eprintln!("[backup] async snapshot error: {e}"),
                        },
                        DbJob::Shutdown => break,
                    }
                }
            })
            .ok();
        Self { tx, handle }
    }

    fn save_char_async(&self, ch: &db::CharacterRecord) {
        let epoch = db::next_char_save_epoch(ch.id);
        let _ = self.tx.send(DbJob::SaveChar { ch: Box::new(ch.clone()), epoch });
    }

    fn backup_async(&self, db_path: &Path) {
        let _ = self.tx.send(DbJob::Backup(db_path.to_path_buf()));
    }

    fn shutdown(mut self) {
        let _ = self.tx.send(DbJob::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

struct LoadedLogin {
    acc: db::AccountRecord,
    ch: db::CharacterRecord,
    flags: HashSet<String>,
    quest_progress: HashMap<String, (db::QuestState, u32)>,
    clan_bonus: i16,
}

enum AuthJob {
    CreateChar {
        session_cn: u16,
        name: String,
        pw: String,
        email: String,
        class_id: i32,
        female: bool,
    },
    DeleteChar {
        session_cn: u16,
        peer_ip: std::net::IpAddr,
        name: String,
        pw: String,
    },
    Login {
        session_cn: u16,
        peer_ip: std::net::IpAddr,
        name: String,
        pw: String,
    },
    Shutdown,
}

enum AuthResult {
    CreateChar {
        session_cn: u16,
        name: String,
        res: Result<i64, String>,
    },
    DeleteChar {
        session_cn: u16,
        peer_ip: std::net::IpAddr,
        name: String,
        res: Result<bool, String>,
    },
    Login {
        session_cn: u16,
        peer_ip: std::net::IpAddr,
        name: String,
        res: Result<Option<Box<LoadedLogin>>, String>,
    },
}

/// Offloads Argon2id password hashing/verification and login DB lookups onto dedicated worker
/// threads so logins, failures, character creation, and deletion never stall the 60 Hz tick loop.
struct AuthWorker {
    tx: Sender<AuthJob>,
    rx: mpsc::Receiver<AuthResult>,
    handles: Vec<JoinHandle<()>>,
}

impl AuthWorker {
    fn spawn(db_path: PathBuf) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<AuthJob>();
        let (res_tx, res_rx) = mpsc::channel::<AuthResult>();
        let shared_rx = std::sync::Arc::new(std::sync::Mutex::new(job_rx));
        let mut handles = Vec::new();
        for worker_idx in 0..2 {
            let rx = std::sync::Arc::clone(&shared_rx);
            let tx = res_tx.clone();
            let path = db_path.clone();
            if let Ok(h) =
                thread::Builder::new().name(format!("auth-worker-{worker_idx}")).spawn(move || {
                    let Ok(worker_store) = SqliteStore::open(&path) else {
                        eprintln!("[auth-worker] failed to open {}", path.display());
                        return;
                    };
                    loop {
                        let job = {
                            let Ok(guard) = rx.lock() else { break };
                            guard.recv()
                        };
                        let Ok(job) = job else { break };
                        match job {
                            AuthJob::Shutdown => break,
                            AuthJob::CreateChar {
                                session_cn,
                                name,
                                pw,
                                email,
                                class_id,
                                female,
                            } => {
                                let res = worker_store
                                    .create_character(&name, &pw, &email, class_id, female);
                                let _ = tx.send(AuthResult::CreateChar { session_cn, name, res });
                            }
                            AuthJob::DeleteChar { session_cn, peer_ip, name, pw } => {
                                let res = worker_store.delete_character(&name, &pw);
                                let _ = tx.send(AuthResult::DeleteChar {
                                    session_cn,
                                    peer_ip,
                                    name,
                                    res,
                                });
                            }
                            AuthJob::Login { session_cn, peer_ip, name, pw } => {
                                let res = match worker_store.authenticate(&name, &pw) {
                                    Ok(Some((acc, mut ch))) => {
                                        let flags =
                                            worker_store.load_flags(ch.id).unwrap_or_default();
                                        let quest_progress = worker_store
                                            .load_all_quest_progress(ch.id)
                                            .unwrap_or_default();
                                        ch.clan_id =
                                            worker_store.get_char_clan_id(ch.id).unwrap_or(0);
                                        let clan_bonus = if ch.clan_id > 0 {
                                            worker_store
                                                .get_clan_info(ch.clan_id)
                                                .ok()
                                                .flatten()
                                                .map(|i| i.jewels as i16)
                                                .unwrap_or(0)
                                        } else {
                                            0
                                        };
                                        Ok(Some(Box::new(LoadedLogin {
                                            acc,
                                            ch,
                                            flags,
                                            quest_progress,
                                            clan_bonus,
                                        })))
                                    }
                                    Ok(None) => Ok(None),
                                    Err(e) => Err(e),
                                };
                                let _ =
                                    tx.send(AuthResult::Login { session_cn, peer_ip, name, res });
                            }
                        }
                    }
                })
            {
                handles.push(h);
            }
        }
        Self { tx: job_tx, rx: res_rx, handles }
    }

    fn submit(&self, job: AuthJob) {
        let _ = self.tx.send(job);
    }

    fn try_recv(&self) -> Option<AuthResult> {
        self.rx.try_recv().ok()
    }

    fn shutdown(mut self) {
        for _ in 0..self.handles.len() {
            let _ = self.tx.send(AuthJob::Shutdown);
        }
        for h in self.handles.drain(..) {
            let _ = h.join();
        }
    }
}

fn run_rolling_backup(store: &SqliteStore, db_path: &Path) -> Result<PathBuf, String> {
    let bak = db_path.with_extension("bak.db");
    if bak.exists() {
        let _ = std::fs::remove_file(&bak);
    }
    store.backup_to(&bak)?;
    Ok(bak)
}

fn main() {
    let cfg = Config::from_args();
    println!("astonia_server (pure Rust) starting...");
    println!("  port   : {}", cfg.port);
    println!("  sqlite : {}", cfg.db_path.display());
    println!("  map    : {}", cfg.map_path.display());
    println!("  quests : {}", cfg.quest_dir.display());

    let store = SqliteStore::open(&cfg.db_path).expect("failed to open SQLite database");
    let identity_path = env::var("ASTONIA_IDENTITY_KEY")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| cfg.db_path.with_extension("identity.key"));
    let server_identity = ServerIdentityKey::load_or_create(&identity_path)
        .expect("failed to load or create server Ed25519 identity key");
    let server_identity_pub = server_identity.public_key_bytes();
    println!("  pubkey : {} ({})", server_identity.public_key_hex(), identity_path.display());
    if !cfg.grant_admins.is_empty() {
        for name in &cfg.grant_admins {
            let ok = store.set_admin(name, true).unwrap_or(false);
            println!("{}: {}", name, if ok { "granted admin" } else { "character not found" });
        }
        return;
    }

    if cfg.seed_qa {
        let gen_pw = || -> String {
            let mut b = [0u8; 6];
            getrandom::fill(&mut b).expect("OS CSPRNG unavailable");
            b.iter().map(|v| format!("{v:02x}")).collect()
        };
        let qa_pw =
            env::var("ASTONIA_QA_PASSWORD").ok().filter(|s| !s.is_empty()).unwrap_or_else(gen_pw);
        let mage_pw = env::var("ASTONIA_QA_MAGE_PASSWORD")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(gen_pw);
        store.seed_qa_accounts(&qa_pw, &mage_pw).expect("failed to seed QA accounts");
        println!(
            "  qa     : seeded QATest/QAMage (non-admin; set ASTONIA_QA_PASSWORD / ASTONIA_QA_MAGE_PASSWORD or use --grant-admin)"
        );
    }
    let mut rates = store.load_rates().expect("failed to load world rates");
    let mut quests = QuestCatalog::load_dir(&cfg.quest_dir).expect("failed to load TOML quests");

    let zones_root = cfg.resolve_zones_root();
    let mut zones = ZoneManager::new(zones_root, cfg.map_path.clone());
    // Pre-warm Aston (Zone 3) and all remaining zones asynchronously off the main tick thread.
    zones.preload_all_remaining_async();
    let db_worker = DbWorker::spawn(cfg.db_path.clone());
    let auth_worker = AuthWorker::spawn(cfg.db_path.clone());
    println!(
        "Loaded {} TOML quest(s). Rates: EXP={}x Gold={}x Mil={}x Speed=+{} SkillMax={} AutoVIP={} NoFog={}",
        quests.quests.len(),
        rates.exp_multiplier,
        rates.gold_multiplier,
        rates.military_multiplier,
        rates.player_speed_bonus,
        rates.skill_max,
        if rates.auto_vip { "ON" } else { "OFF" },
        if rates.no_fog_of_war { "ON" } else { "OFF" }
    );

    if cfg.backup_on_start {
        match run_rolling_backup(&store, &cfg.db_path) {
            Ok(bak) => println!("[backup] startup snapshot saved to {}", bak.display()),
            Err(e) => eprintln!("[backup] startup snapshot error: {e}"),
        }
    }

    install_shutdown_handler();

    let listener = TcpListener::bind(("0.0.0.0", cfg.port))
        .unwrap_or_else(|e| panic!("failed to bind port {}: {e}", cfg.port));
    listener.set_nonblocking(true).expect("set_nonblocking failed");
    if cfg.tick_hz != TICKS {
        println!(
            "Listening on 0.0.0.0:{} ({} Hz - dev/QA fast-tick; default is {} Hz)",
            cfg.port, cfg.tick_hz, TICKS
        );
    } else {
        println!("Listening on 0.0.0.0:{} ({} Hz)", cfg.port, cfg.tick_hz);
    }

    let mut sessions: Vec<ClientSession> = Vec::new();
    let mut acct_limiter = IpRateLimiter::new(ACCT_WRITE_LIMIT, ACCT_WRITE_WINDOW);
    let mut auth_fail_limiter = IpRateLimiter::new(AUTH_FAIL_LIMIT, AUTH_FAIL_WINDOW);
    let mut tick: u32 = 0;
    let mut last_backup = Instant::now();
    let tick_dur = Duration::from_secs_f64(1.0 / cfg.tick_hz as f64);
    let mut next_tick = Instant::now() + tick_dur;

    loop {
        tick = tick.wrapping_add(1);
        zones.poll_preloaded();

        loop {
            let Ok((stream, addr)) = listener.accept() else {
                break;
            };
            let ip = addr.ip();
            let preauth_cnt = sessions.iter().filter(|s| !s.logged_in).count();
            let ip_cnt = sessions.iter().filter(|s| s.peer_ip == ip).count();
            if sessions.len() >= MAX_TOTAL_CONNECTIONS
                || preauth_cnt >= MAX_PREAUTH_CONNECTIONS
                || ip_cnt >= MAX_CONNS_PER_IP
            {
                eprintln!("[sec] rejecting connection from {addr}: connection limit reached");
                drop(stream);
                continue;
            }
            let used_cns: Vec<u16> = sessions.iter().map(|s| s.cn).collect();
            let used_comp_cns: Vec<u16> = sessions.iter().map(|s| s.companion_cn).collect();
            let (Some(cn), Some(ccn)) = (
                allocate_free_cn(&used_cns, PLAYER_CN_BASE, COMP_CN_BASE),
                allocate_free_cn(&used_comp_cns, COMP_CN_BASE, 500),
            ) else {
                eprintln!("[sec] rejecting connection from {addr}: no free CN slots");
                drop(stream);
                continue;
            };
            match ClientSession::new(stream, ip, cn, ccn) {
                Ok(mut sess) => {
                    sess.qa_commands = cfg.qa_commands;
                    println!("[net] connect from {addr} (cn={cn})");
                    sessions.push(sess);
                }
                Err(e) => {
                    eprintln!("[sec] handshake init failed for {addr}: {e}");
                }
            }
        }

        let online_names: Vec<String> =
            sessions.iter().filter_map(|s| s.char_rec.as_ref().map(|c| c.name.clone())).collect();
        let mut active_char_ids: std::collections::HashSet<i64> = sessions
            .iter()
            .filter(|s| s.logged_in)
            .filter_map(|s| s.char_rec.as_ref().map(|c| c.id))
            .collect();
        let mut active_account_ids: std::collections::HashSet<i64> = sessions
            .iter()
            .filter(|s| s.logged_in)
            .filter_map(|s| s.char_rec.as_ref().map(|c| c.account_id))
            .collect();
        let mut active_positions: HashMap<u16, Vec<(i32, i32)>> = HashMap::new();
        for s in sessions.iter().filter(|s| s.logged_in) {
            if let Some(c) = s.char_rec.as_ref() {
                active_positions.entry(c.area_id).or_default().push((c.x, c.y));
            }
        }
        let mut broadcasts: Vec<packets::LocalSpeech> = Vec::new();
        let mut social: Vec<SocialEvent> = Vec::new();
        let mut dead: Vec<usize> = Vec::new();
        let now_instant = Instant::now();

        for (idx, sess) in sessions.iter_mut().enumerate() {
            if !sess.logged_in
                && now_instant.saturating_duration_since(sess.connected_at) >= PREAUTH_TIMEOUT
            {
                dead.push(idx);
                continue;
            }

            let mut tmp = [0u8; 4096];
            let read_n = match sess.stream.read(&mut tmp) {
                Ok(0) => {
                    dead.push(idx);
                    continue;
                }
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => 0,
                Err(_) => {
                    dead.push(idx);
                    continue;
                }
            };

            match &mut sess.transport {
                SessionTransport::Handshaking { state, buf } => {
                    let mut take = 0usize;
                    if read_n > 0 {
                        take = read_n.min(HANDSHAKE_LEN.saturating_sub(buf.len()));
                        buf.extend_from_slice(&tmp[..take]);
                    }
                    if buf.len() < HANDSHAKE_LEN {
                        continue;
                    }
                    let peer_pub = match HandshakeState::parse_hello(buf) {
                        Ok(k) => k,
                        Err(e) => {
                            eprintln!("[sec] bad handshake from {}: {e}", sess.peer_ip);
                            dead.push(idx);
                            continue;
                        }
                    };
                    let Some(hs) = state.take() else {
                        dead.push(idx);
                        continue;
                    };
                    let server_hello = hs.encode_server_hello(&peer_pub, &server_identity);
                    if sess.queue_raw_bytes(&server_hello).is_err() {
                        dead.push(idx);
                        continue;
                    }
                    let extra = &tmp[take..read_n];
                    let mut chan =
                        match hs.finish_authenticated(peer_pub, &server_identity_pub, true) {
                            Ok(c) => c,
                            Err(e) => {
                                eprintln!("[sec] handshake failed for {}: {e}", sess.peer_ip);
                                dead.push(idx);
                                continue;
                            }
                        };
                    if !extra.is_empty() && chan.push_ciphertext(extra).is_err() {
                        dead.push(idx);
                        continue;
                    }
                    sess.transport = SessionTransport::Encrypted(chan);
                }
                SessionTransport::Encrypted(chan) => {
                    if read_n > 0 && chan.push_ciphertext(&tmp[..read_n]).is_err() {
                        dead.push(idx);
                        continue;
                    }
                }
            }

            if !sess.is_encrypted() {
                continue;
            }

            if let SessionTransport::Encrypted(chan) = &mut sess.transport {
                let mut crypto_err = false;
                loop {
                    match chan.next_plaintext() {
                        Ok(Some(pt)) => {
                            if sess.inbuf.len().saturating_add(pt.len()) > MAX_CLIENT_INBUF {
                                eprintln!(
                                    "[sec] disconnecting {} (cn={}): inbuf cap exceeded",
                                    sess.peer_ip, sess.cn
                                );
                                crypto_err = true;
                                break;
                            }
                            sess.inbuf.extend_from_slice(&pt);
                        }
                        Ok(None) => break,
                        Err(e) => {
                            eprintln!("[sec] AEAD error from {}: {e}", sess.peer_ip);
                            crypto_err = true;
                            break;
                        }
                    }
                }
                if crypto_err {
                    dead.push(idx);
                    continue;
                }
            }

            if !sess.greeted {
                sess.enc.push_realtime(effective_world_time_u32());
                sess.greeted = true;
            }

            if !sess.logged_in {
                if sess.auth_pending || sess.pending_close {
                    continue;
                }
                if sess.inbuf.len() >= 3 && sess.inbuf[0..2] == ACCT_REQ_MAGIC {
                    let op = sess.inbuf[2];
                    let need = if op == ACCT_OP_CREATE { CREATE_PKT_LEN } else { DELETE_PKT_LEN };
                    if sess.inbuf.len() < need {
                        continue;
                    }
                    let pkt: Vec<u8> = sess.inbuf.drain(..need).collect();
                    if !acct_limiter.check_and_record(sess.peer_ip, now_instant) {
                        sess.send_acct_reply(false, "Too many account requests. Try again later.");
                        sess.pending_close = true;
                        continue;
                    }
                    if op == ACCT_OP_CREATE {
                        let (name, pw) =
                            parse_login_name_pw(&pkt[4..4 + MAX_USERNAME + MAX_PASSWORD]);
                        let email = read_cstr(&pkt[60..140]);
                        let female = (pkt[3] & CREATE_FLAG_FEMALE) != 0;
                        let class_id = if (pkt[3] & CREATE_FLAG_MAGE) != 0 { 2 } else { 1 };
                        sess.auth_pending = true;
                        auth_worker.submit(AuthJob::CreateChar {
                            session_cn: sess.cn,
                            name,
                            pw,
                            email,
                            class_id,
                            female,
                        });
                    } else if op == ACCT_OP_DELETE {
                        let (name, pw) =
                            parse_login_name_pw(&pkt[4..4 + MAX_USERNAME + MAX_PASSWORD]);
                        sess.auth_pending = true;
                        auth_worker.submit(AuthJob::DeleteChar {
                            session_cn: sess.cn,
                            peer_ip: sess.peer_ip,
                            name,
                            pw,
                        });
                    } else {
                        sess.pending_close = true;
                    }
                    continue;
                }

                if sess.inbuf.len() < LOGIN_PKT_LEN {
                    continue;
                }
                if auth_fail_limiter.is_limited(sess.peer_ip, now_instant) {
                    sess.enc.push_exit("Too many failed login attempts. Try again shortly.");
                    let _ = sess.flush_encrypted(false);
                    sess.pending_close = true;
                    continue;
                }
                let pkt: Vec<u8> = sess.inbuf.drain(..LOGIN_PKT_LEN).collect();
                let (name, pw) = parse_login_name_pw(&pkt);
                sess.auth_pending = true;
                auth_worker.submit(AuthJob::Login {
                    session_cn: sess.cn,
                    peer_ip: sess.peer_ip,
                    name,
                    pw,
                });
            } else {
                consume_client_commands(
                    sess,
                    &store,
                    &mut zones,
                    &mut rates,
                    &mut quests,
                    &cfg.quest_dir,
                    tick,
                    &online_names,
                    &mut broadcasts,
                    &mut social,
                );
                step_player_intent(sess, &mut zones, &store, &quests, &rates, tick, &mut social);

                // Tick active AI companion and credit owner for companion kills.
                let area_id = sess.area_id();
                let scn = sess.cn;
                let comp_kills = if let (Some(comp), Some(ch), Some(world)) =
                    (sess.companion.as_mut(), sess.char_rec.as_mut(), zones.zone_mut(area_id))
                {
                    let (cmsgs, ckills) = comp.tick_companion(ch, scn, world, &rates, tick);
                    for m in cmsgs {
                        sess.enc.push_text(&m);
                    }
                    ckills
                } else {
                    Vec::new()
                };
                if !comp_kills.is_empty() {
                    record_npc_kills(sess, &store, &quests, &rates, &comp_kills);
                    emit_party_kill_share(sess, &comp_kills, &rates, &mut social);
                    if sess.auto_loot != astonia_proto::AUTO_LOOT_OFF
                        && let (Some(ch), Some(world)) =
                            (sess.char_rec.as_mut(), zones.zone_mut(area_id))
                    {
                        let mode = sess.auto_loot;
                        for m in world.auto_loot_nearby_with_filter(ch, 8, mode) {
                            sess.enc.push_text(&m);
                        }
                    }
                }
            }

            if tick.wrapping_sub(sess.last_save_tick) >= TICKS * 30 {
                if let Some(ch) = sess.char_rec.as_ref() {
                    db_worker.save_char_async(ch);
                }
                sess.last_save_tick = tick;
            }
        }

        // Prevent co-teleported / co-spawned players from stacking on the exact same tile
        // (client CMap holds a single `cn` per tile, so overlapping players hide each other).
        {
            let mut seen_by_zone: HashMap<u16, Vec<(i32, i32)>> = HashMap::new();
            for sess in sessions.iter_mut() {
                if !sess.logged_in {
                    continue;
                }
                if let Some(ch) = sess.char_rec.as_mut() {
                    let occ = seen_by_zone.entry(ch.area_id).or_default();
                    if occ.contains(&(ch.x, ch.y))
                        && let Some(world) = zones.zone(ch.area_id)
                    {
                        let (nx, ny) = world.find_open_tile_avoiding(ch.x, ch.y, occ);
                        ch.x = nx;
                        ch.y = ny;
                    }
                    occ.push((ch.x, ch.y));
                }
            }
        }

        // Dispatch Phase 6 social, inspect, p2p give, backup, and shutdown events
        let mut shutdown_requested = SHUTDOWN_SIGNAL.load(Ordering::SeqCst);
        for ev in social {
            match ev {
                SocialEvent::Shout { speaker, msg } => {
                    let key = speaker.to_ascii_lowercase();
                    for s in
                        sessions.iter_mut().filter(|s| s.logged_in && !s.ignored.contains(&key))
                    {
                        s.enc.push_text(&format!("\u{00B0}c5[Shout] {speaker}: \u{00B0}c0{msg}"));
                    }
                }
                SocialEvent::ClanSay { clan_id, speaker, msg } => {
                    for s in sessions.iter_mut().filter(|s| {
                        s.char_rec.as_ref().map(|c| c.clan_id == clan_id).unwrap_or(false)
                    }) {
                        s.enc.push_text(&format!("\u{00B0}c2[Clan] {speaker}: \u{00B0}c0{msg}"));
                    }
                }
                SocialEvent::Tell { from, to, msg } => {
                    let from_low = from.to_ascii_lowercase();
                    let delivered = if let Some(dst) = sessions.iter_mut().find(|s| {
                        s.char_rec
                            .as_ref()
                            .map(|c| c.name.eq_ignore_ascii_case(&to))
                            .unwrap_or(false)
                    }) {
                        if !dst.ignored.contains(&from_low) {
                            dst.enc.push_text(&format!(
                                "\u{00B0}c4[Tell from {from}]: \u{00B0}c0{msg}"
                            ));
                        }
                        true
                    } else {
                        false
                    };
                    if let Some(src) = sessions.iter_mut().find(|s| {
                        s.char_rec
                            .as_ref()
                            .map(|c| c.name.eq_ignore_ascii_case(&from))
                            .unwrap_or(false)
                    }) {
                        if delivered {
                            src.enc
                                .push_text(&format!("\u{00B0}c4[Tell to {to}]: \u{00B0}c0{msg}"));
                        } else {
                            src.enc.push_text(&format!("\u{00B0}c3Player '{to}' is not online."));
                        }
                    }
                }
                SocialEvent::InspectPlayer { viewer_cn, target_cn } => {
                    let info = sessions.iter().find(|s| s.cn == target_cn).and_then(|t| {
                        let c = t.char_rec.as_ref()?;
                        let mut worn = [0u32; 12];
                        for (slot, dst) in worn.iter_mut().enumerate() {
                            *dst = c
                                .inventory
                                .get(slot)
                                .and_then(|o| o.as_ref())
                                .map(|i| i.sprite)
                                .unwrap_or(0);
                        }
                        Some((c.name.clone(), c.level, c.sprite, t.c1, t.c2, t.c3, worn))
                    });
                    if let (Some((name, lvl, spr, c1, c2, c3, worn)), Some(viewer)) =
                        (info, sessions.iter_mut().find(|s| s.cn == viewer_cn))
                    {
                        viewer.enc.push_text(&format!("\u{00B0}c5{name} (Lv.{lvl})"));
                        viewer.enc.push_lookinv(spr, c1, c2, c3, &worn);
                    }
                }
                SocialEvent::GivePlayer { from_cn, target_cn } => {
                    let from_idx = sessions.iter().position(|s| s.cn == from_cn);
                    let to_idx = sessions.iter().position(|s| s.cn == target_cn);
                    if let (Some(fi), Some(ti)) = (from_idx, to_idx)
                        && fi != ti
                    {
                        let in_range = match (
                            sessions[fi].char_rec.as_ref(),
                            sessions[ti].char_rec.as_ref(),
                        ) {
                            (Some(fc), Some(tc)) => {
                                fc.area_id == tc.area_id
                                    && (fc.x - tc.x).abs().max((fc.y - tc.y).abs()) <= 3
                            }
                            _ => false,
                        };
                        if !in_range {
                            sessions[fi]
                                .enc
                                .push_text("\u{00B0}c3Move closer to hand over an item.");
                            continue;
                        }
                        let item_opt = sessions[fi].char_rec.as_mut().and_then(|c| {
                            if c.citem
                                .as_ref()
                                .map(|i| (i.flags & (IF_QUEST | IF_NODROP)) != 0)
                                .unwrap_or(false)
                            {
                                None
                            } else {
                                c.citem.take()
                            }
                        });
                        if let Some(item) = item_opt {
                            let nm = item.name.clone();
                            let gave = if let Some(tc) = sessions[ti].char_rec.as_mut() {
                                if let Some(slot) = World::find_free_bag_slot(tc) {
                                    tc.inventory[slot] = Some(item.clone());
                                    true
                                } else {
                                    false
                                }
                            } else {
                                false
                            };
                            if gave {
                                if let Some(fc) = sessions[fi].char_rec.as_ref() {
                                    db::save_character_async_or_sync(&store, fc);
                                }
                                if let Some(tc) = sessions[ti].char_rec.as_ref() {
                                    db::save_character_async_or_sync(&store, tc);
                                }
                                let fname = sessions[fi]
                                    .char_rec
                                    .as_ref()
                                    .map(|c| c.name.clone())
                                    .unwrap_or_default();
                                let tname = sessions[ti]
                                    .char_rec
                                    .as_ref()
                                    .map(|c| c.name.clone())
                                    .unwrap_or_default();
                                sessions[fi].enc.push_text(&format!("Gave {nm} to {tname}."));
                                sessions[ti]
                                    .enc
                                    .push_text(&format!("\u{00B0}c2Received {nm} from {fname}."));
                            } else if let Some(fc) = sessions[fi].char_rec.as_mut() {
                                fc.citem = Some(item);
                                sessions[fi]
                                    .enc
                                    .push_text("\u{00B0}c3That player's backpack is full.");
                            }
                        }
                    }
                }
                SocialEvent::HealPlayer { caster_cn, target_cn, heal_power } => {
                    let ci = sessions.iter().position(|s| s.cn == caster_cn);
                    let ti = sessions.iter().position(|s| s.cn == target_cn);
                    if let (Some(ci), Some(ti)) = (ci, ti) {
                        if sessions[ci].combat_cooldown > 0 || tick < sessions[ci].frozen_until_tick
                        {
                            continue;
                        }
                        let valid = match (
                            sessions[ci].char_rec.as_ref(),
                            sessions[ti].char_rec.as_ref(),
                        ) {
                            (Some(cch), Some(tch)) => {
                                if cch.mana < 2 {
                                    Err("Not enough mana.")
                                } else if tch.area_id != cch.area_id
                                    || (tch.x - cch.x).abs().max((tch.y - cch.y).abs()) > 8
                                {
                                    Err("Target is out of range.")
                                } else if tch.hp >= tch.max_hp {
                                    Err("That player is already at full health.")
                                } else {
                                    Ok((cch.name.clone(), tch.name.clone(), cch.area_id))
                                }
                            }
                            _ => Err("Invalid target."),
                        };
                        match valid {
                            Ok((cname, tname, carea)) => {
                                if let Some(cch) = sessions[ci].char_rec.as_mut() {
                                    cch.mana -= 2;
                                    sessions[ci].combat_cooldown =
                                        astonia_proto::ticks_from_legacy(16);
                                }
                                let d = astonia_proto::ticks_from_legacy(10);
                                sessions[ci].action = astonia_proto::AC_HEAL_SELF;
                                sessions[ci].duration = d as u8;
                                sessions[ci].step = 0;
                                sessions[ci].walk_to = None;
                                sessions[ci].enc.push_sound(SFX_CHIME, -150, 0);
                                let heal = if let Some(tch) = sessions[ti].char_rec.as_mut() {
                                    let h = heal_power.min((tch.max_hp - tch.hp).max(0));
                                    tch.hp = (tch.hp + h).min(tch.max_hp);
                                    h
                                } else {
                                    0
                                };
                                sessions[ci].enc.push_text(&format!(
                                    "\u{00B0}c2You heal {tname} for +{heal} HP (-2 mana)."
                                ));
                                sessions[ti].enc.push_text(&format!(
                                    "\u{00B0}c2{cname} heals you for +{heal} HP."
                                ));
                                if let Some(w) = zones.zone_mut(carea) {
                                    w.spawn_char_effect(
                                        astonia_proto::CEF_HEAL,
                                        &[target_cn as i32, tick as i32],
                                        tick + astonia_proto::ticks_from_legacy(12),
                                    );
                                }
                            }
                            Err(msg) => {
                                sessions[ci].enc.push_text(&format!("\u{00B0}c3{msg}"));
                            }
                        }
                    }
                }
                SocialEvent::BlessPlayer { caster_cn, target_cn, bonus, dur_secs } => {
                    let ci = sessions.iter().position(|s| s.cn == caster_cn);
                    let ti = sessions.iter().position(|s| s.cn == target_cn);
                    if let (Some(ci), Some(ti)) = (ci, ti) {
                        if sessions[ci].combat_cooldown > 0 || tick < sessions[ci].frozen_until_tick
                        {
                            continue;
                        }
                        let valid = match (
                            sessions[ci].char_rec.as_ref(),
                            sessions[ti].char_rec.as_ref(),
                        ) {
                            (Some(cch), Some(tch)) => {
                                if cch.mana < 2 {
                                    Err("Not enough mana.")
                                } else if tch.area_id != cch.area_id
                                    || (tch.x - cch.x).abs().max((tch.y - cch.y).abs()) > 8
                                {
                                    Err("Target is out of range.")
                                } else {
                                    Ok((cch.name.clone(), tch.name.clone(), cch.area_id))
                                }
                            }
                            _ => Err("Invalid target."),
                        };
                        match valid {
                            Ok((cname, tname, carea)) => {
                                if let Some(cch) = sessions[ci].char_rec.as_mut() {
                                    cch.mana -= 2;
                                    sessions[ci].combat_cooldown =
                                        astonia_proto::ticks_from_legacy(16);
                                }
                                let d = astonia_proto::ticks_from_legacy(10);
                                sessions[ci].action = astonia_proto::AC_BLESS_SELF;
                                sessions[ci].duration = d as u8;
                                sessions[ci].step = 0;
                                sessions[ci].walk_to = None;
                                sessions[ci].enc.push_sound(crate::wire::SFX_BUFF, -150, 0);
                                let until = tick + dur_secs * TICKS;
                                sessions[ti].bless = Some((until, bonus));
                                let total_bonus = sessions[ti].bless_bonus();
                                if let Some(tch) = sessions[ti].char_rec.as_mut() {
                                    World::recalc_char_stats(tch, &rates, total_bonus);
                                }
                                sessions[ci].enc.push_text(&format!(
                                    "\u{00B0}c2You bless {tname} (+{bonus} to attributes for {dur_secs}s)."
                                ));
                                sessions[ti].enc.push_text(&format!(
                                    "\u{00B0}c2{cname} blesses you (+{bonus} to attributes for {dur_secs}s)."
                                ));
                                if let Some(w) = zones.zone_mut(carea) {
                                    w.spawn_char_effect(
                                        astonia_proto::CEF_BLESS,
                                        &[
                                            target_cn as i32,
                                            tick as i32,
                                            until as i32,
                                            bonus as i32,
                                        ],
                                        until,
                                    );
                                }
                            }
                            Err(msg) => {
                                sessions[ci].enc.push_text(&format!("\u{00B0}c3{msg}"));
                            }
                        }
                    }
                }
                SocialEvent::PartyInvite { from_cn, target_name } => {
                    let inviter = sessions.iter().find(|s| s.cn == from_cn).and_then(|s| {
                        s.char_rec.as_ref().map(|c| (c.name.clone(), s.party_leader))
                    });
                    if let Some((from_name, cur_leader)) = inviter {
                        let leader_cn = cur_leader.unwrap_or(from_cn);
                        let found_target = sessions.iter_mut().find(|s| {
                            s.cn != from_cn
                                && s.char_rec
                                    .as_ref()
                                    .map(|c| c.name.eq_ignore_ascii_case(&target_name))
                                    .unwrap_or(false)
                        });
                        if let Some(dst) = found_target {
                            dst.party_invite_from = Some(leader_cn);
                            dst.enc.push_text(&format!(
                                "\u{00B0}c2{from_name} invited you to a party! Type /party accept to join."
                            ));
                            if let Some(src) = sessions.iter_mut().find(|s| s.cn == from_cn) {
                                src.party_leader = Some(leader_cn);
                                src.enc.push_text(&format!(
                                    "\u{00B0}c2Invited {target_name} to your party."
                                ));
                            }
                        } else if let Some(src) = sessions.iter_mut().find(|s| s.cn == from_cn) {
                            src.enc.push_text(&format!(
                                "\u{00B0}c3Player '{target_name}' is not online."
                            ));
                        }
                    }
                }
                SocialEvent::PartyAccept { member_cn } => {
                    let invite = sessions.iter().find(|s| s.cn == member_cn).and_then(|s| {
                        Some((s.party_invite_from?, s.char_rec.as_ref()?.name.clone()))
                    });
                    if let Some((leader_cn, joiner_name)) = invite {
                        let leader_online =
                            sessions.iter().any(|s| s.cn == leader_cn && s.logged_in);
                        if leader_online {
                            if let Some(m) = sessions.iter_mut().find(|s| s.cn == member_cn) {
                                m.party_leader = Some(leader_cn);
                                m.party_invite_from = None;
                            }
                            for s in
                                sessions.iter_mut().filter(|s| s.party_leader == Some(leader_cn))
                            {
                                s.enc.push_text(&format!(
                                    "\u{00B0}c2[Party] {joiner_name} joined the party! (Shared EXP & quest kills enabled.)"
                                ));
                            }
                        } else if let Some(m) = sessions.iter_mut().find(|s| s.cn == member_cn) {
                            m.party_invite_from = None;
                            m.enc.push_text("\u{00B0}c3That party invite has expired.");
                        }
                    } else if let Some(m) = sessions.iter_mut().find(|s| s.cn == member_cn) {
                        m.enc.push_text("\u{00B0}c3You have no pending party invite.");
                    }
                }
                SocialEvent::PartyLeave { member_cn } => {
                    let info = sessions
                        .iter()
                        .find(|s| s.cn == member_cn)
                        .and_then(|s| Some((s.party_leader?, s.char_rec.as_ref()?.name.clone())));
                    if let Some((leader_cn, leaver_name)) = info {
                        if let Some(m) = sessions.iter_mut().find(|s| s.cn == member_cn) {
                            m.party_leader = None;
                            m.enc.push_text("You left the party.");
                        }
                        let new_leader = if leader_cn == member_cn {
                            sessions
                                .iter()
                                .find(|s| s.party_leader == Some(leader_cn))
                                .map(|s| s.cn)
                        } else {
                            Some(leader_cn)
                        };
                        for s in sessions.iter_mut().filter(|s| s.party_leader == Some(leader_cn)) {
                            s.party_leader = new_leader;
                            s.enc.push_text(&format!(
                                "\u{00B0}c5[Party] {leaver_name} left the party."
                            ));
                        }
                    } else if let Some(m) = sessions.iter_mut().find(|s| s.cn == member_cn) {
                        m.enc.push_text("You are not in a party.");
                    }
                }
                SocialEvent::PartyKick { leader_cn, target_name } => {
                    let is_leader = sessions
                        .iter()
                        .find(|s| s.cn == leader_cn)
                        .is_some_and(|s| s.party_leader == Some(leader_cn));
                    if !is_leader {
                        if let Some(l) = sessions.iter_mut().find(|s| s.cn == leader_cn) {
                            l.enc.push_text("\u{00B0}c3Only the party leader can kick members.");
                        }
                        continue;
                    }
                    let target_info = sessions
                        .iter()
                        .find(|s| {
                            s.party_leader == Some(leader_cn)
                                && s.cn != leader_cn
                                && s.char_rec
                                    .as_ref()
                                    .is_some_and(|c| c.name.eq_ignore_ascii_case(&target_name))
                        })
                        .and_then(|s| Some((s.cn, s.char_rec.as_ref()?.name.clone())));
                    if let Some((tcn, tname)) = target_info {
                        if let Some(t) = sessions.iter_mut().find(|s| s.cn == tcn) {
                            t.party_leader = None;
                            t.enc.push_text("\u{00B0}c3You were removed from the party.");
                        }
                        for s in sessions.iter_mut().filter(|s| s.party_leader == Some(leader_cn)) {
                            s.enc.push_text(&format!(
                                "\u{00B0}c5[Party] {tname} was removed from the party."
                            ));
                        }
                    } else if let Some(l) = sessions.iter_mut().find(|s| s.cn == leader_cn) {
                        l.enc.push_text(&format!(
                            "\u{00B0}c3'{target_name}' is not a member of your party."
                        ));
                    }
                }
                SocialEvent::PartySay { sender_cn, msg } => {
                    let info = sessions
                        .iter()
                        .find(|s| s.cn == sender_cn)
                        .and_then(|s| Some((s.party_leader?, s.char_rec.as_ref()?.name.clone())));
                    if let Some((leader_cn, speaker)) = info {
                        for s in sessions.iter_mut().filter(|s| s.party_leader == Some(leader_cn)) {
                            s.enc.push_text(&format!(
                                "\u{00B0}c2[Party] {speaker}: \u{00B0}c0{msg}"
                            ));
                        }
                    } else if let Some(s) = sessions.iter_mut().find(|s| s.cn == sender_cn) {
                        s.enc.push_text(
                            "\u{00B0}c3You are not in a party. Use /party invite <player>.",
                        );
                    }
                }
                SocialEvent::PartyStatus { viewer_cn } => {
                    let leader_opt =
                        sessions.iter().find(|s| s.cn == viewer_cn).and_then(|s| s.party_leader);
                    if let Some(leader_cn) = leader_opt {
                        let members: Vec<String> = sessions
                            .iter()
                            .filter(|s| s.party_leader == Some(leader_cn))
                            .filter_map(|s| {
                                let c = s.char_rec.as_ref()?;
                                let tag = if s.cn == leader_cn { " (Leader)" } else { "" };
                                Some(format!(
                                    "{}{tag} Lv.{} [HP {}/{} Z{}]",
                                    c.name, c.level, c.hp, c.max_hp, c.area_id
                                ))
                            })
                            .collect();
                        if let Some(v) = sessions.iter_mut().find(|s| s.cn == viewer_cn) {
                            v.enc.push_text(&format!(
                                "\u{00B0}c5Party ({}): \u{00B0}c0{}",
                                members.len(),
                                members.join(", ")
                            ));
                        }
                    } else if let Some(v) = sessions.iter_mut().find(|s| s.cn == viewer_cn) {
                        v.enc.push_text("Not in a party. Use /party invite <player>, /party accept, /party leave, /p <msg>.");
                    }
                }
                SocialEvent::PartyKillShare { killer_cn, area_id, x, y, kills, bonus_exp } => {
                    let leader_opt =
                        sessions.iter().find(|s| s.cn == killer_cn).and_then(|s| s.party_leader);
                    if let Some(leader_cn) = leader_opt {
                        for s in sessions.iter_mut() {
                            if s.cn == killer_cn || s.party_leader != Some(leader_cn) {
                                continue;
                            }
                            let in_range = s
                                .char_rec
                                .as_ref()
                                .map(|c| {
                                    c.area_id == area_id
                                        && (c.x - x).abs().max((c.y - y).abs()) <= 24
                                })
                                .unwrap_or(false);
                            if !in_range {
                                continue;
                            }
                            let bonus = s.bless_bonus();
                            if let Some(ch) = s.char_rec.as_mut() {
                                ch.exp = ch.exp.saturating_add(bonus_exp);
                                World::recalc_char_stats(ch, &rates, bonus);
                            }
                            s.enc.push_text(&format!(
                                "\u{00B0}c2[Party] Shared +{bonus_exp} EXP from party kill!"
                            ));
                            record_npc_kills(s, &store, &quests, &rates, &kills);
                        }
                    }
                }
                SocialEvent::PayGold { from_cn, target_name, amount } => {
                    let fi = sessions.iter().position(|s| s.cn == from_cn);
                    let ti = sessions.iter().position(|s| {
                        s.cn != from_cn
                            && s.char_rec
                                .as_ref()
                                .map(|c| c.name.eq_ignore_ascii_case(&target_name))
                                .unwrap_or(false)
                    });
                    if let (Some(fi), Some(ti)) = (fi, ti) {
                        let valid = match (&sessions[fi].char_rec, &sessions[ti].char_rec) {
                            (Some(fc), Some(tc)) => {
                                fc.area_id == tc.area_id
                                    && (fc.x - tc.x).abs().max((fc.y - tc.y).abs()) <= 10
                                    && fc.gold >= amount
                            }
                            _ => false,
                        };
                        if valid {
                            let fname = sessions[fi].char_rec.as_ref().unwrap().name.clone();
                            let tname = sessions[ti].char_rec.as_ref().unwrap().name.clone();
                            if let Some(fc) = sessions[fi].char_rec.as_mut() {
                                fc.gold -= amount;
                                db::save_character_async_or_sync(&store, fc);
                            }
                            if let Some(tc) = sessions[ti].char_rec.as_mut() {
                                tc.gold = tc.gold.saturating_add(amount);
                                db::save_character_async_or_sync(&store, tc);
                            }
                            sessions[fi]
                                .enc
                                .push_text(&format!("\u{00B0}c2Paid {amount} Gold to {tname}."));
                            sessions[ti].enc.push_text(&format!(
                                "\u{00B0}c2Received {amount} Gold from {fname}."
                            ));
                        } else {
                            sessions[fi].enc.push_text(
                                "\u{00B0}c3Cannot pay: insufficient gold or player is too far away.",
                            );
                        }
                    } else if let Some(fi) = fi {
                        sessions[fi]
                            .enc
                            .push_text(&format!("\u{00B0}c3Player '{target_name}' is not online."));
                    }
                }
                SocialEvent::DuelInvite { from_cn, target_name } => {
                    let fi = sessions.iter().position(|s| s.cn == from_cn);
                    let ti = sessions.iter().position(|s| {
                        s.cn != from_cn
                            && s.char_rec
                                .as_ref()
                                .map(|c| c.name.eq_ignore_ascii_case(&target_name))
                                .unwrap_or(false)
                    });
                    if let (Some(fi), Some(ti)) = (fi, ti) {
                        let same_area = match (&sessions[fi].char_rec, &sessions[ti].char_rec) {
                            (Some(fc), Some(tc)) => {
                                fc.area_id == tc.area_id
                                    && (fc.x - tc.x).abs().max((fc.y - tc.y).abs()) <= 15
                            }
                            _ => false,
                        };
                        if same_area {
                            let fname = sessions[fi].char_rec.as_ref().unwrap().name.clone();
                            let tname = sessions[ti].char_rec.as_ref().unwrap().name.clone();
                            sessions[ti].duel_invite_from = Some(from_cn);
                            sessions[ti].enc.push_text(&format!(
                                "\u{00B0}c5{fname} challenges you to a friendly Duel! Type /duel accept."
                            ));
                            sessions[fi]
                                .enc
                                .push_text(&format!("\u{00B0}c5Challenged {tname} to a Duel."));
                        } else {
                            sessions[fi].enc.push_text(
                                "\u{00B0}c3Move closer (within 15 tiles) to challenge them to a duel.",
                            );
                        }
                    } else if let Some(fi) = fi {
                        sessions[fi]
                            .enc
                            .push_text(&format!("\u{00B0}c3Player '{target_name}' is not online."));
                    }
                }
                SocialEvent::DuelAccept { accepter_cn } => {
                    let inv = sessions
                        .iter()
                        .find(|s| s.cn == accepter_cn)
                        .and_then(|s| s.duel_invite_from);
                    if let Some(challenger_cn) = inv {
                        let ai = sessions.iter().position(|s| s.cn == accepter_cn);
                        let ci = sessions.iter().position(|s| s.cn == challenger_cn);
                        if let (Some(ai), Some(ci)) = (ai, ci) {
                            let aname = sessions[ai]
                                .char_rec
                                .as_ref()
                                .map(|c| c.name.clone())
                                .unwrap_or_default();
                            let cname = sessions[ci]
                                .char_rec
                                .as_ref()
                                .map(|c| c.name.clone())
                                .unwrap_or_default();
                            sessions[ai].duel_invite_from = None;
                            sessions[ai].duel_opponent = Some(challenger_cn);
                            sessions[ci].duel_opponent = Some(accepter_cn);
                            for idx in [ai, ci] {
                                if let Some(ch) = sessions[idx].char_rec.as_mut() {
                                    ch.hp = ch.max_hp;
                                    ch.mana = ch.max_mana;
                                    ch.endurance = ch.max_endurance;
                                }
                                sessions[idx].enc.push_sound(SFX_WARCRY, -200, 0);
                            }
                            sessions[ai].enc.push_text(&format!(
                                "\u{00B0}c5Duel begun against {cname}! Attack them to spar (safe finish at 1 HP)."
                            ));
                            sessions[ci].enc.push_text(&format!(
                                "\u{00B0}c5Duel begun against {aname}! Attack them to spar (safe finish at 1 HP)."
                            ));
                        }
                    } else if let Some(s) = sessions.iter_mut().find(|s| s.cn == accepter_cn) {
                        s.enc.push_text("\u{00B0}c3No pending duel challenge.");
                    }
                }
                SocialEvent::DuelForfeit { player_cn } => {
                    let opp =
                        sessions.iter().find(|s| s.cn == player_cn).and_then(|s| s.duel_opponent);
                    if let Some(opp_cn) = opp {
                        let lname = sessions
                            .iter()
                            .find(|s| s.cn == player_cn)
                            .and_then(|s| s.char_rec.as_ref())
                            .map(|c| c.name.clone())
                            .unwrap_or_default();
                        if let Some(p) = sessions.iter_mut().find(|s| s.cn == player_cn) {
                            p.duel_opponent = None;
                            p.enc.push_text("You forfeited the duel.");
                        }
                        if let Some(o) = sessions.iter_mut().find(|s| s.cn == opp_cn) {
                            o.duel_opponent = None;
                            o.enc.push_text(&format!("\u{00B0}c2{lname} forfeited the duel!"));
                        }
                    }
                }
                SocialEvent::DuelStrike { attacker_cn, target_cn, raw_dmg } => {
                    let ai = sessions.iter().position(|s| s.cn == attacker_cn);
                    let ti = sessions.iter().position(|s| s.cn == target_cn);
                    if let (Some(ai), Some(ti)) = (ai, ti)
                        && sessions[ai].duel_opponent == Some(target_cn)
                        && sessions[ti].duel_opponent == Some(attacker_cn)
                    {
                        if sessions[ai].combat_cooldown > 0 || tick < sessions[ai].frozen_until_tick
                        {
                            continue;
                        }
                        let in_melee_range = match (
                            sessions[ai].char_rec.as_ref(),
                            sessions[ti].char_rec.as_ref(),
                        ) {
                            (Some(ac), Some(tc)) => {
                                ac.area_id == tc.area_id
                                    && (ac.x - tc.x).abs().max((ac.y - tc.y).abs()) <= 2
                            }
                            _ => false,
                        };
                        if !in_melee_range {
                            sessions[ai]
                                .enc
                                .push_text("\u{00B0}c3Move closer to strike your duel opponent.");
                            continue;
                        }
                        sessions[ai].combat_cooldown = astonia_proto::ticks_from_legacy(18);
                        sessions[ai].action = astonia_proto::AC_ATTACK1;
                        sessions[ai].duration = astonia_proto::ticks_from_legacy(10) as u8;
                        sessions[ai].step = 0;
                        sessions[ai].enc.push_sound(crate::wire::SFX_HIT, -200, 0);
                        let aname = sessions[ai]
                            .char_rec
                            .as_ref()
                            .map(|c| c.name.clone())
                            .unwrap_or_default();
                        let tname = sessions[ti]
                            .char_rec
                            .as_ref()
                            .map(|c| c.name.clone())
                            .unwrap_or_default();
                        let (dealt, finished) = if let Some(tc) = sessions[ti].char_rec.as_mut() {
                            let d = World::apply_npc_attack(tc, raw_dmg);
                            if tc.hp <= 1 {
                                tc.hp = tc.max_hp;
                                tc.mana = tc.max_mana;
                                tc.endurance = tc.max_endurance;
                                (d, true)
                            } else {
                                (d, false)
                            }
                        } else {
                            (0, false)
                        };
                        sessions[ai].enc.push_text(&format!(
                            "\u{00B0}c5[Duel] You strike {tname} for {dealt} damage."
                        ));
                        sessions[ti].enc.push_text(&format!(
                            "\u{00B0}c3[Duel] {aname} strikes you for {dealt} damage!"
                        ));
                        if finished {
                            sessions[ai].duel_opponent = None;
                            sessions[ti].duel_opponent = None;
                            if let Some(ac) = sessions[ai].char_rec.as_mut() {
                                ac.hp = ac.max_hp;
                                ac.mana = ac.max_mana;
                                ac.endurance = ac.max_endurance;
                                ac.mil_exp =
                                    ac.mil_exp.saturating_add(100 * rates.military_multiplier);
                            }
                            sessions[ai].enc.push_sound(SFX_CHIME, -150, 0);
                            sessions[ai].enc.push_text(&format!(
                                    "\u{00B0}c2[Duel] Victory over {tname}! (+{} Military EXP, vitals restored.)",
                                    100 * rates.military_multiplier
                                ));
                            sessions[ti].enc.push_text(&format!(
                                "\u{00B0}c5[Duel] {aname} wins the match! Vitals restored."
                            ));
                        }
                    }
                }
                SocialEvent::ClanKicked { char_id } => {
                    for sess in sessions.iter_mut() {
                        if sess.char_rec.as_ref().is_some_and(|c| c.id == char_id) {
                            sess.clan_bonus = 0;
                            let total = sess.bless_bonus();
                            if let Some(ch) = sess.char_rec.as_mut() {
                                ch.clan_id = 0;
                                World::recalc_char_stats(ch, &rates, total);
                            }
                            sess.enc.push_text("\u{00B0}c3You have been removed from your clan.");
                            if let Some(ch) = sess.char_rec.as_ref() {
                                crate::commands::push_clan_card_sync(&mut sess.enc, &store, ch);
                            }
                        }
                    }
                }
                SocialEvent::ClanJewelUpdated { clan_id, jewels } => {
                    for sess in sessions.iter_mut() {
                        if sess.char_rec.as_ref().is_some_and(|c| c.clan_id == clan_id) {
                            sess.clan_bonus = jewels;
                            let total = sess.bless_bonus();
                            if let Some(ch) = sess.char_rec.as_mut() {
                                World::recalc_char_stats(ch, &rates, total);
                            }
                        }
                    }
                }
                SocialEvent::RatesChanged => {
                    for sess in sessions.iter_mut() {
                        let total = sess.bless_bonus();
                        if let Some(ch) = sess.char_rec.as_mut() {
                            World::recalc_char_stats(ch, &rates, total);
                        }
                    }
                }
                SocialEvent::TimeChanged(ts) => {
                    for sess in sessions.iter_mut() {
                        sess.enc.push_realtime(ts);
                    }
                }
                SocialEvent::BackupNow => {
                    db_worker.backup_async(&cfg.db_path);
                    println!("[backup] queued async SQLite snapshot");
                    last_backup = Instant::now();
                }
                SocialEvent::ShutdownNow => {
                    shutdown_requested = true;
                }
            }
        }

        // Passive rage decay while idle
        for sess in sessions.iter_mut() {
            if sess.rage > 0 && tick.is_multiple_of(TICKS * 2) && sess.intent == PlayerIntent::Idle
            {
                sess.rage = (sess.rage - 2).max(0);
            }
            if sess.sent_rage != sess.rage {
                sess.enc.push_rage(sess.rage);
                sess.sent_rage = sess.rage;
            }
        }

        // Tick only occupied zones unconditionally; idle zones skip NPC/AI/trap work
        // (and only expire doors/items at a low 10s cadence).
        let loaded_ids = zones.loaded_zone_ids();
        let mut players_by_zone: HashMap<u16, Vec<(u16, i32, i32)>> = HashMap::new();
        let mut players_stealth_by_zone: HashMap<u16, Vec<(u16, i32, i32, i32)>> = HashMap::new();
        for s in &sessions {
            if let Some(c) = s.char_rec.as_ref() {
                let stealth = if c.speed_mode == 2 {
                    c.eff_values[astonia_proto::V_STEALTH].max(1) as i32
                } else {
                    0
                };
                players_by_zone.entry(c.area_id).or_default().push((s.cn, c.x, c.y));
                players_stealth_by_zone
                    .entry(c.area_id)
                    .or_default()
                    .push((s.cn, c.x, c.y, stealth));
            }
        }
        let occupied_zones: HashSet<u16> = players_by_zone.keys().copied().collect();
        let mut pending_respawns: Vec<(u16, u32)> = Vec::new();
        for zid in &loaded_ids {
            if !occupied_zones.contains(zid) {
                if (tick as u64 + *zid as u64 * 17).is_multiple_of((TICKS * 10) as u64)
                    && let Some(world) = zones.zone_mut(*zid)
                {
                    world.tick_effects(tick);
                    world.tick_world_items(tick);
                    world.decay_expired_items(tick);
                }
                continue;
            }
            if let Some(world) = zones.zone_mut(*zid) {
                world.tick_effects(tick);
                let plist = players_by_zone.get(zid).map(Vec::as_slice).unwrap_or(&[]);
                let mut door_occ: Vec<(u16, i32, i32)> = plist.to_vec();
                for s in &sessions {
                    if let Some(comp) = s.companion.as_ref()
                        && comp.is_alive()
                        && comp.area_id == *zid
                    {
                        door_occ.push((comp.cn, comp.x, comp.y));
                    }
                }
                let closed_doors = world.tick_world_items_with_occupied(tick, &door_occ);
                let plist_stealth =
                    players_stealth_by_zone.get(zid).map(Vec::as_slice).unwrap_or(&[]);
                let mut npc_targets: Vec<(u16, i32, i32, i32)> = plist_stealth.to_vec();
                for s in &sessions {
                    if let Some(comp) = s.companion.as_ref()
                        && comp.is_alive()
                        && comp.area_id == *zid
                        && comp.stance != astonia_proto::COMP_STANCE_PASSIVE
                        && matches!(
                            comp.kind,
                            astonia_proto::COMP_TYPE_WARRIOR | astonia_proto::COMP_TYPE_SEYAN
                        )
                    {
                        npc_targets.push((comp.cn, comp.x, comp.y, 0));
                    }
                }
                let npc_attacks = world.tick_npcs_with_stealth(tick, &npc_targets);
                let aggro_sfx = world.take_aggro_sounds();
                let npc_speech = world.tick_npc_ambient(tick, plist, &quests);
                for (dx, dy) in closed_doors {
                    for sess in sessions.iter_mut() {
                        if let Some(ch) = sess.char_rec.as_ref()
                            && ch.area_id == *zid
                            && let Some((vol, pan)) = sound_vol_pan(ch.x, ch.y, dx, dy)
                        {
                            sess.enc.push_sound(crate::wire::SFX_DOOR_CLOSE, vol, pan);
                        }
                    }
                }
                for (ax, ay) in aggro_sfx {
                    for sess in sessions.iter_mut() {
                        if let Some(ch) = sess.char_rec.as_ref()
                            && ch.area_id == *zid
                            && let Some((vol, pan)) = sound_vol_pan(ch.x, ch.y, ax, ay)
                        {
                            sess.enc.push_sound(SFX_AGGRO, (vol - 180).max(-3200), pan);
                        }
                    }
                }
                for sp in npc_speech {
                    let line = format!("\u{00B0}c5{} says: \u{00B0}c0\"{}\"", sp.npc_name, sp.text);
                    for sess in sessions.iter_mut() {
                        if let Some(ch) = sess.char_rec.as_ref()
                            && ch.area_id == *zid
                            && (ch.x - sp.x).abs().max((ch.y - sp.y).abs()) <= 10
                        {
                            sess.enc.push_text(&line);
                        }
                    }
                }
                for ev in npc_attacks {
                    if ev.player_cn >= crate::session::COMP_CN_BASE {
                        if let Some(sess) = sessions.iter_mut().find(|s| {
                            s.companion
                                .as_ref()
                                .is_some_and(|c| c.cn == ev.player_cn && c.is_alive())
                        }) && let Some(comp) = sess.companion.as_mut()
                        {
                            let mut rem = (ev.dmg * 3 / 4).max(1);
                            if comp.shield > 0 {
                                let absorbed = rem.min(comp.shield);
                                comp.shield -= absorbed;
                                rem -= absorbed;
                            }
                            comp.hp = (comp.hp - rem).max(0);
                            if comp.hp == 0 {
                                comp.rally_until_tick = Some(tick + 15 * TICKS);
                                comp.action = astonia_proto::AC_IDLE;
                                comp.walk_dest = None;
                                sess.enc.push_text(&format!(
                                    "\u{00B0}c3{} was overwhelmed by {} and will rally in 15s!",
                                    comp.display_name(),
                                    ev.npc_name
                                ));
                            }
                        }
                        continue;
                    }
                    if let Some(sess) = sessions.iter_mut().find(|s| s.cn == ev.player_cn)
                        && let Some(ch) = sess.char_rec.as_mut()
                    {
                        // Classic auto-retaliate in melee: when idle and attacked at melee
                        // range (even on a parry), automatically strike back without
                        // overriding active movement or explicit target selection.
                        if ev.is_melee && ch.hp > 0 && sess.intent == PlayerIntent::Idle {
                            sess.intent = PlayerIntent::AttackNpc(ev.npc_cn);
                        }
                        let Some(dmg_dealt) = world.resolve_npc_attack(ch, &ev) else {
                            sess.enc.push_sound(crate::wire::SFX_PARRY, -220, 0);
                            sess.enc.push_text(&format!(
                                "\u{00B0}c2You parry {}'s attack!",
                                ev.npc_name
                            ));
                            continue;
                        };
                        sess.enc.push_text(&format!(
                            "\u{00B0}c3{} hits you for {} damage.",
                            ev.npc_name, dmg_dealt
                        ));
                        let is_female = ch.is_female;
                        let hurt_sid = if is_female { SFX_HURT_FEMALE } else { SFX_HURT_MALE };
                        sess.enc.push_sound(hurt_sid, -220, 0);
                        if ch.hp > 0 {
                            let imm = ch.eff_values[astonia_proto::V_IMMUNITY].max(0) as i32;
                            if ev.inflict_poison && imm < ev.dmg * 4 {
                                let pdmg = ((ev.dmg / 2).max(1) * 100 / (100 + imm * 3)).max(1);
                                let dur = 8 * TICKS;
                                if sess.poison.is_none() {
                                    sess.enc.push_text(
                                            "\u{00B0}c3You have been poisoned! Drink a Cure Poison potion or seek a healer.",
                                        );
                                }
                                sess.poison = Some((tick + dur, tick + TICKS + TICKS / 2, pdmg));
                                world.spawn_char_effect(
                                    astonia_proto::CEF_CURSE,
                                    &[sess.cn as i32, tick as i32, (tick + dur) as i32, pdmg],
                                    tick + dur,
                                );
                            }
                            if ev.inflict_burn && imm < ev.dmg * 5 {
                                let bdmg = ((ev.dmg / 2).max(1) * 100 / (100 + imm * 2)).max(1);
                                let dur = 5 * TICKS;
                                if sess.burn.is_none() {
                                    sess.enc.push_text("\u{00B0}c3You are set ablaze!");
                                }
                                sess.burn = Some((tick + dur, tick + TICKS, bdmg));
                                world.spawn_char_effect(
                                    astonia_proto::CEF_BURN,
                                    &[sess.cn as i32, tick as i32],
                                    tick + dur,
                                );
                            }
                            if ev.inflict_freeze && imm < ev.dmg * 6 {
                                sess.frozen_until_tick = tick + 2 * TICKS;
                                sess.enc.push_sound(SFX_FREEZE, -180, 0);
                                sess.enc.push_text(&format!(
                                    "\u{00B0}c3{} freezes you in place!",
                                    ev.npc_name
                                ));
                            }
                            if ev.inflict_stun && imm < ev.dmg * 6 {
                                sess.frozen_until_tick = tick + 2 * TICKS;
                                sess.enc.push_sound(SFX_WARCRY, -180, 0);
                                sess.enc.push_text(&format!(
                                    "\u{00B0}c3{}'s Warcry stuns you!",
                                    ev.npc_name
                                ));
                            }
                        }
                        if ch.hp <= 0 {
                            sess.intent = PlayerIntent::Idle;
                            let death_sid =
                                if is_female { SFX_DEATH_FEMALE } else { SFX_DEATH_MALE };
                            pending_respawns.push((sess.cn, death_sid));
                        }
                    }
                }
                // Tick player Poison & Burn DoTs.
                for sess in sessions.iter_mut() {
                    let Some(ch) = sess.char_rec.as_mut() else { continue };
                    if ch.area_id != *zid || ch.hp <= 0 {
                        continue;
                    }
                    let mut dot_hit = 0i32;
                    let mut dot_label = "";
                    if let Some((until, next_t, pdmg)) = sess.poison {
                        if tick >= until {
                            sess.poison = None;
                            sess.enc.push_text("The poison fades from your veins.");
                        } else if tick >= next_t {
                            sess.poison = Some((until, tick + TICKS + TICKS / 2, pdmg));
                            dot_hit += pdmg;
                            dot_label = "Poison";
                        }
                    }
                    if let Some((until, next_t, bdmg)) = sess.burn {
                        if tick >= until {
                            sess.burn = None;
                            sess.enc.push_text("The flames die out.");
                        } else if tick >= next_t {
                            sess.burn = Some((until, tick + TICKS, bdmg));
                            dot_hit += bdmg;
                            dot_label =
                                if dot_label.is_empty() { "Burn" } else { "Poison and Burn" };
                        }
                    }
                    if dot_hit > 0 {
                        let mut rem = dot_hit;
                        if ch.lifeshield > 0 {
                            let absorb = ch.lifeshield.min(rem);
                            ch.lifeshield -= absorb;
                            rem -= absorb;
                        }
                        if rem > 0 {
                            ch.hp = (ch.hp - rem).max(0);
                        }
                        sess.enc
                            .push_text(&format!("\u{00B0}c3{dot_label} deals {dot_hit} damage!"));
                        let is_female = ch.is_female;
                        if ch.hp <= 0 {
                            let death_sid =
                                if is_female { SFX_DEATH_FEMALE } else { SFX_DEATH_MALE };
                            pending_respawns.push((sess.cn, death_sid));
                        }
                    }
                }
                // Tick active periodic spells (Flash aura, moving Lightning Ball, Pulse aura).
                type FieldKillShare = (u16, u16, i32, i32, Vec<(String, String)>, u32);
                let mut field_party_shares: Vec<FieldKillShare> = Vec::new();
                for sess in sessions.iter_mut() {
                    let Some(ch) = sess.char_rec.as_mut() else {
                        continue;
                    };
                    if ch.area_id != *zid || ch.hp <= 0 {
                        continue;
                    }
                    let (fmsgs, fkills, fsfx) =
                        world.tick_spell_fields_for_player(ch, sess.cn, &rates, tick);
                    for m in fmsgs {
                        sess.enc.push_text(&m);
                    }
                    if let Some(sid) = fsfx {
                        sess.enc.push_sound(sid, -220, 0);
                    }
                    if !fkills.is_empty() {
                        if sess.auto_loot != astonia_proto::AUTO_LOOT_OFF {
                            let mode = sess.auto_loot;
                            for m in world.auto_loot_nearby_with_filter(ch, 8, mode) {
                                sess.enc.push_text(&m);
                            }
                        }
                        if sess.party_leader.is_some() {
                            let bonus = 15u32
                                .saturating_mul(fkills.len() as u32)
                                .saturating_mul(rates.exp_multiplier);
                            field_party_shares.push((
                                sess.cn,
                                ch.area_id,
                                ch.x,
                                ch.y,
                                fkills.clone(),
                                bonus,
                            ));
                        }
                        record_npc_kills(sess, &store, &quests, &rates, &fkills);
                    }
                }
                for (killer_cn, area_id, kx, ky, kills, bonus_exp) in field_party_shares {
                    let leader =
                        sessions.iter().find(|s| s.cn == killer_cn).and_then(|s| s.party_leader);
                    if let Some(lcn) = leader {
                        for sess in sessions.iter_mut() {
                            if sess.cn != killer_cn && sess.party_leader == Some(lcn) {
                                let in_range = sess
                                    .char_rec
                                    .as_ref()
                                    .map(|c| {
                                        c.area_id == area_id
                                            && (c.x - kx).abs().max((c.y - ky).abs()) <= 20
                                    })
                                    .unwrap_or(false);
                                if in_range {
                                    if let Some(ch) = sess.char_rec.as_mut() {
                                        ch.exp = ch.exp.saturating_add(bonus_exp);
                                        ch.level = astonia_proto::exp2level(ch.exp);
                                    }
                                    sess.enc.push_text(&format!(
                                        "\u{00B0}c2[Party] Shared combat experience: +{bonus_exp} EXP."
                                    ));
                                    record_npc_kills(sess, &store, &quests, &rates, &kills);
                                }
                            }
                        }
                    }
                }
                if tick.is_multiple_of(TICKS * 2) {
                    // Underwater breath drain (`MF_UNDERWATER`) unless protected by Underwater Potion (`driver == 128`).
                    for sess in sessions.iter_mut() {
                        let Some(ch) = sess.char_rec.as_mut() else {
                            continue;
                        };
                        if ch.area_id != *zid
                            || ch.hp <= 0
                            || ch.is_admin
                            || tick < sess.underwater_until_tick
                        {
                            continue;
                        }
                        if (world.map.get(ch.x, ch.y).flags & astonia_proto::MF_UNDERWATER) != 0 {
                            if ch.endurance >= 4 {
                                ch.endurance -= 4;
                                if ch.endurance < 8 {
                                    sess.enc.push_text(
                                        "\u{00B0}c3Your lungs burn for air — surface or drink an Underwater Potion!",
                                    );
                                }
                            } else {
                                ch.endurance = 0;
                                ch.hp = (ch.hp - 6).max(0);
                                sess.enc.push_text(
                                    "\u{00B0}c3You are drowning! (-6 HP) Surface or drink an Underwater Potion!",
                                );
                                if ch.hp <= 0 {
                                    let death_sid = if ch.is_female {
                                        SFX_DEATH_FEMALE
                                    } else {
                                        SFX_DEATH_MALE
                                    };
                                    pending_respawns.push((sess.cn, death_sid));
                                }
                            }
                        }
                    }
                    let trap_hits = world.tick_balltraps(tick, plist);
                    for (player_cn, dmg) in trap_hits {
                        if let Some(sess) = sessions.iter_mut().find(|s| s.cn == player_cn)
                            && let Some(ch) = sess.char_rec.as_mut()
                        {
                            if ch.hp <= 0 {
                                continue;
                            }
                            let imm = ch.eff_values[astonia_proto::V_IMMUNITY].max(0) as i32;
                            let eff_dmg = ((dmg * 100) / (100 + imm * 2)).max(1);
                            let mut rem = eff_dmg;
                            if ch.lifeshield > 0 {
                                let absorb = ch.lifeshield.min(rem);
                                ch.lifeshield -= absorb;
                                rem -= absorb;
                            }
                            if rem > 0 {
                                ch.hp = (ch.hp - rem).max(0);
                            }
                            sess.enc.push_text(&format!(
                                "\u{00B0}c3A magical ball trap blasts you for {eff_dmg} damage!"
                            ));
                            sess.enc.push_sound(SFX_EXPLODE, -150, 0);
                            if ch.hp <= 0 {
                                let death_sid =
                                    if ch.is_female { SFX_DEATH_FEMALE } else { SFX_DEATH_MALE };
                                pending_respawns.push((sess.cn, death_sid));
                            }
                        }
                    }
                }
            }
        }
        let mut respawned_cns: HashSet<u16> = HashSet::new();
        for (pcn, death_sid) in pending_respawns {
            if !respawned_cns.insert(pcn) {
                continue;
            }
            let opp_cn = sessions.iter().find(|s| s.cn == pcn).and_then(|s| s.duel_opponent);
            if let Some(ocn) = opp_cn
                && let Some(o) = sessions.iter_mut().find(|s| s.cn == ocn)
            {
                o.duel_opponent = None;
            }
            if let Some(sess) = sessions.iter_mut().find(|s| s.cn == pcn) {
                respawn_player_at_rest(sess, &mut zones, &store, death_sid);
            }
        }

        // Build per-zone visible character lists (players + companions + live NPCs)
        let mut vis_by_zone: HashMap<u16, Vec<VisibleChar>> = HashMap::new();
        for s in &sessions {
            if let Some(c) = s.char_rec.as_ref() {
                let max_ls = (c.eff_values[astonia_proto::V_MAGICSHIELD].max(0) as i32 * 2).max(1);
                let shield_pct = if c.lifeshield > 0 {
                    ((c.lifeshield * 100) / max_ls).clamp(1, 100) as u8
                } else {
                    0
                };
                let rhand_equip = c.inventory[astonia_proto::WN_RHAND]
                    .as_ref()
                    .map(|it| astonia_proto::classify_hand_equip(it.flags, it.sprite, false))
                    .unwrap_or(astonia_proto::EQUIP_NONE);
                let lhand_equip = c.inventory[astonia_proto::WN_LHAND]
                    .as_ref()
                    .map(|it| astonia_proto::classify_hand_equip(it.flags, it.sprite, true))
                    .unwrap_or(astonia_proto::EQUIP_NONE);
                vis_by_zone.entry(c.area_id).or_default().push(VisibleChar {
                    cn: s.cn,
                    x: c.x,
                    y: c.y,
                    sprite: c.sprite,
                    action: s.action,
                    duration: s.duration,
                    step: s.step,
                    dir: c.dir,
                    hp_pct: ((c.hp * 100) / c.max_hp.max(1)).clamp(0, 100) as u8,
                    mana_pct: ((c.mana * 100) / c.max_mana.max(1)).clamp(0, 100) as u8,
                    shield_pct,
                    level: c.level.clamp(1, 255) as u8,
                    name: c.name.clone(),
                    c1: s.c1,
                    c2: s.c2,
                    c3: s.c3,
                    clan: if c.clan_id <= 0 { 0 } else { 1 + ((c.clan_id - 1) % 250) as u8 },
                    pk_status: if s.duel_opponent.is_some() { 0 } else { 6 },
                    rhand_equip,
                    lhand_equip,
                });
            }
            if let Some(comp) = s.companion.as_ref()
                && comp.is_alive()
            {
                let (rhand_equip, lhand_equip) = match comp.kind {
                    astonia_proto::COMP_TYPE_MAGE => {
                        (astonia_proto::EQUIP_STAFF, astonia_proto::EQUIP_ORB)
                    }
                    astonia_proto::COMP_TYPE_SEYAN => {
                        (astonia_proto::EQUIP_SWORD, astonia_proto::EQUIP_ORB)
                    }
                    _ => (astonia_proto::EQUIP_SWORD, astonia_proto::EQUIP_SHIELD),
                };
                vis_by_zone.entry(comp.area_id).or_default().push(VisibleChar {
                    cn: comp.cn,
                    x: comp.x,
                    y: comp.y,
                    sprite: comp.sprite(),
                    action: comp.action,
                    duration: comp.duration,
                    step: comp.step,
                    dir: comp.dir,
                    hp_pct: comp.hp_pct(),
                    mana_pct: comp.mana_pct(),
                    shield_pct: comp.shield_pct(),
                    level: comp.level.clamp(1, 255) as u8,
                    name: comp.display_name().to_string(),
                    c1: 0,
                    c2: 0,
                    c3: 0,
                    clan: 0,
                    pk_status: 6,
                    rhand_equip,
                    lhand_equip,
                });
            }
        }
        for zid in &occupied_zones {
            if let Some(world) = zones.zone(*zid) {
                let list = vis_by_zone.entry(*zid).or_default();
                for npc in &world.npcs {
                    if !npc.is_alive() {
                        continue;
                    }
                    list.push(VisibleChar {
                        cn: npc.cn,
                        x: npc.x,
                        y: npc.y,
                        sprite: npc.sprite,
                        action: npc.action,
                        duration: npc.duration,
                        step: npc.step,
                        dir: npc.dir,
                        hp_pct: npc.hp_pct(),
                        mana_pct: npc.mana_pct(),
                        shield_pct: 0,
                        level: npc.level.clamp(1, 255) as u8,
                        name: npc.name.clone(),
                        c1: 0,
                        c2: 0,
                        c3: 0,
                        clan: 0,
                        pk_status: npc.pk_status(),
                        rhand_equip: astonia_proto::EQUIP_NONE,
                        lhand_equip: astonia_proto::EQUIP_NONE,
                    });
                }
            }
        }

        for (idx, sess) in sessions.iter_mut().enumerate() {
            if dead.contains(&idx) {
                continue;
            }
            if sess.logged_in {
                if let Some(ch) = sess.char_rec.as_ref() {
                    for (b_area, bx, by, speaker, msg) in &broadcasts {
                        if ch.area_id == *b_area && (ch.x - *bx).abs().max((ch.y - *by).abs()) <= 16
                        {
                            sess.enc.push_text(&format!("\u{00B0}c2{speaker}: \u{00B0}c0{msg}"));
                        }
                    }
                    if let Some(world) = zones.zone(ch.area_id) {
                        let empty: &[VisibleChar] = &[];
                        let vis = vis_by_zone.get(&ch.area_id).map(Vec::as_slice).unwrap_or(empty);
                        sess.vp.sync_origin_and_scroll(&mut sess.enc, ch.x, ch.y);
                        let outdoor_dim = World::outdoor_night_dim(effective_world_time_u32());
                        sess.vp.sync_viewport(
                            &mut sess.enc,
                            world,
                            ViewportParams {
                                ox: ch.x,
                                oy: ch.y,
                                radius: VIEW_RADIUS,
                                player_light: ClientViewport::get_light(ch),
                                outdoor_dim,
                                no_fog_of_war: rates.no_fog_of_war,
                                chars: vis,
                            },
                        );
                        sess.vp.sync_effects(&mut sess.enc, &world.effects);
                        let desired_act = match sess.intent {
                            PlayerIntent::MoveTo(tx, ty) => (PAC_MOVE, tx as u16, ty as u16),
                            PlayerIntent::TakeItem(tx, ty) => (PAC_TAKE, tx as u16, ty as u16),
                            PlayerIntent::UseItem(tx, ty) => (PAC_USE, tx as u16, ty as u16),
                            PlayerIntent::AttackNpc(ncn) => world
                                .npc_by_cn(ncn)
                                .map(|n| (PAC_KILL, n.x as u16, n.y as u16))
                                .unwrap_or((PAC_IDLE, 0, 0)),
                            _ => (PAC_IDLE, 0, 0),
                        };
                        if desired_act != sess.sent_act {
                            sess.enc.push_act(desired_act.0, desired_act.1, desired_act.2);
                            sess.sent_act = desired_act;
                        }
                    }
                    sess.vp.sync_stats_and_items(&mut sess.enc, ch);
                }
                if let Some(comp) = sess.companion.as_ref() {
                    sess.vp.sync_companion(&mut sess.enc, comp.to_packet(tick));
                }
                if tick.is_multiple_of(TICKS) {
                    sess.enc.push_tick(tick);
                }
            }
            let flush_res = sess.flush_encrypted(sess.logged_in);
            if flush_res.is_err() || (sess.pending_close && !sess.has_outbound_pending()) {
                dead.push(idx);
            }
        }

        // Drain completed async Argon2id auth/account jobs off the tick thread.
        while let Some(auth_res) = auth_worker.try_recv() {
            match auth_res {
                AuthResult::CreateChar { session_cn, name, res } => {
                    if let Some(sess) = sessions.iter_mut().find(|s| s.cn == session_cn) {
                        sess.auth_pending = false;
                        match res {
                            Ok(_) => sess.send_acct_reply(true, &format!("Created {name}!")),
                            Err(e) => sess.send_acct_reply(false, &e),
                        }
                        sess.pending_close = true;
                    }
                }
                AuthResult::DeleteChar { session_cn, peer_ip, name, res } => {
                    if let Some(sess) = sessions.iter_mut().find(|s| s.cn == session_cn) {
                        sess.auth_pending = false;
                        match res {
                            Ok(true) => sess.send_acct_reply(true, &format!("Deleted {name}.")),
                            Ok(false) => {
                                auth_fail_limiter.check_and_record(peer_ip, now_instant);
                                sess.send_acct_reply(false, "Invalid name or password.");
                            }
                            Err(e) => sess.send_acct_reply(false, &e),
                        }
                        sess.pending_close = true;
                    }
                }
                AuthResult::Login { session_cn, peer_ip, name, res } => {
                    if let Some(sess_idx) = sessions.iter().position(|s| s.cn == session_cn) {
                        sessions[sess_idx].auth_pending = false;
                        match res {
                            Ok(Some(loaded)) => {
                                let LoadedLogin { acc, mut ch, flags, quest_progress, clan_bonus } =
                                    *loaded;
                                if active_char_ids.contains(&ch.id)
                                    || active_account_ids.contains(&acc.id)
                                {
                                    sessions[sess_idx].enc.push_exit(
                                        "This account or character is already logged in.",
                                    );
                                    let _ = sessions[sess_idx].flush_encrypted(false);
                                    sessions[sess_idx].pending_close = true;
                                    continue;
                                }
                                active_char_ids.insert(ch.id);
                                active_account_ids.insert(acc.id);
                                if zones.ensure_zone(ch.area_id).is_err() {
                                    ch.area_id = 1;
                                    ch.x = SPAWN_X;
                                    ch.y = SPAWN_Y;
                                }
                                if let Some(world) = zones.zone(ch.area_id) {
                                    world.ensure_starter_gear(&mut ch);
                                }
                                let sess = &mut sessions[sess_idx];
                                sess.flags = flags;
                                sess.quest_progress = quest_progress;
                                sess.clan_bonus = clan_bonus;
                                World::recalc_char_stats(&mut ch, &rates, sess.bless_bonus());
                                if ch.hp <= 0 || ch.hp > ch.max_hp {
                                    ch.hp = ch.max_hp;
                                }
                                let occ = active_positions.entry(ch.area_id).or_default();
                                if occ.contains(&(ch.x, ch.y))
                                    && let Some(world) = zones.zone(ch.area_id)
                                {
                                    let (fx, fy) = world.find_open_tile_avoiding(ch.x, ch.y, occ);
                                    ch.x = fx;
                                    ch.y = fy;
                                }
                                occ.push((ch.x, ch.y));
                                sess.auto_loot = ch.auto_loot;
                                sess.c1 = ch.c1;
                                sess.c2 = ch.c2;
                                sess.c3 = ch.c3;
                                if ch.companion_kind > 0 {
                                    let mut comp =
                                        crate::companion::CompanionState::summon_in_world(
                                            &ch,
                                            sess.companion_cn,
                                            ch.companion_kind,
                                            zones.zone(ch.area_id),
                                        );
                                    comp.stance = ch.companion_stance;
                                    sess.companion = Some(comp);
                                }
                                sess.enc.push_tick(tick);
                                sess.enc.push_logindone();
                                sess.enc.push_mirror(ch.area_id as u32);
                                sess.enc.push_text(if ch.is_admin { "#A1" } else { "#A0" });
                                sess.enc.push_text(&format!("#L{}", ch.auto_loot));
                                sess.enc.push_tickrate(cfg.tick_hz.clamp(12, 120) as u8);
                                sess.vp.sync_origin_and_scroll(&mut sess.enc, ch.x, ch.y);
                                sess.vp.sync_stats_and_items(&mut sess.enc, &ch);
                                sess.enc.push_modes(ch.speed_mode, ch.fight_mode);
                                sess.enc.push_act(0, 0, 0);
                                sess.enc.push_text(&format!(
                                    "\u{00B0}c5Welcome to Astonia 3 Rust Server (SQLite), {}!",
                                    ch.name
                                ));
                                sess.enc.push_text("Say 'hello' near James for a quest. Try /help, /teleport, /depot, /bank, or /companion.");
                                push_rates_summary(&mut sess.enc, &rates);
                                println!(
                                    "[auth] {} logged in (zone {} at {}, {})",
                                    ch.name, ch.area_id, ch.x, ch.y
                                );
                                sess.char_rec = Some(ch);
                                sess.logged_in = true;
                                sess.last_cmd_tick = tick;
                                sess.last_regen_tick = tick;
                                sess.last_save_tick = tick;
                                let _ = sess.flush_encrypted(false);
                            }
                            Ok(None) => {
                                println!("[auth] failed login for '{name}'");
                                auth_fail_limiter.check_and_record(peer_ip, now_instant);
                                sessions[sess_idx].enc.push_exit("Invalid username or password.");
                                let _ = sessions[sess_idx].flush_encrypted(false);
                                sessions[sess_idx].pending_close = true;
                            }
                            Err(e) => {
                                eprintln!("auth error for {name}: {e}");
                                dead.push(sess_idx);
                            }
                        }
                    }
                }
            }
        }

        dead.sort_unstable();
        dead.dedup();
        for idx in dead.into_iter().rev() {
            let dead_cn = sessions[idx].cn;
            let dead_area = sessions[idx].area_id();
            if let Some(ch) = sessions[idx].char_rec.as_ref() {
                db_worker.save_char_async(ch);
            }
            if let Some(world) = zones.zone_mut(dead_area) {
                world.clear_player_state(dead_cn);
            }
            sessions.remove(idx);
            // Clear stale party/duel/invite links so the next player reusing `dead_cn`
            // never inherits the disconnected session's social state.
            for other in sessions.iter_mut() {
                if other.party_leader == Some(dead_cn) {
                    other.party_leader = None;
                }
                if other.party_invite_from == Some(dead_cn) {
                    other.party_invite_from = None;
                }
                if other.duel_opponent == Some(dead_cn) {
                    other.duel_opponent = None;
                    other.enc.push_text("Your duel opponent disconnected.");
                }
                if other.duel_invite_from == Some(dead_cn) {
                    other.duel_invite_from = None;
                }
            }
        }

        if cfg.backup_interval_mins > 0
            && last_backup.elapsed() >= Duration::from_secs(cfg.backup_interval_mins * 60)
        {
            db_worker.backup_async(&cfg.db_path);
            last_backup = Instant::now();
        }

        if shutdown_requested {
            for s in &sessions {
                if let Some(ch) = s.char_rec.as_ref() {
                    db_worker.save_char_async(ch);
                }
            }
            db_worker.backup_async(&cfg.db_path);
            auth_worker.shutdown();
            db_worker.shutdown();
            println!("Graceful shutdown complete. Saved {} session(s).", sessions.len());
            break;
        }

        let now = Instant::now();
        if next_tick > now {
            thread::sleep(next_tick - now);
        }
        next_tick += tick_dur;
        if next_tick + Duration::from_millis(250) < Instant::now() {
            next_tick = Instant::now() + tick_dur;
        }
    }
}

#[cfg(test)]
mod tick_hz_tests {
    use super::parse_tick_hz;

    #[test]
    fn parse_tick_hz_validates_bounds() {
        assert_eq!(parse_tick_hz("60"), Some(60));
        assert_eq!(parse_tick_hz("1"), Some(1));
        assert_eq!(parse_tick_hz("240"), Some(240));
        assert_eq!(parse_tick_hz("600"), Some(600));
        assert_eq!(parse_tick_hz("0"), None);
        assert_eq!(parse_tick_hz("601"), None);
        assert_eq!(parse_tick_hz("fast"), None);
    }
}
