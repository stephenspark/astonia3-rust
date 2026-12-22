//! Pure-Rust Astonia 3 Server (Phase 1 Vertical Slice).
//! Zero Docker, embedded SQLite (WAL mode), no domains/shards/mirrors,
//! declarative TOML quests, and live-tunable World Rates.

mod db;
mod import;
mod map;
mod quests;
mod wire;

use std::collections::HashSet;
use std::env;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use astonia_proto::{
    read_cstr, xor_password, WorldRates, ACCT_OP_CREATE, ACCT_OP_DELETE, ACCT_REQ_MAGIC,
    ACCT_RESP_MAGIC, CL_BALL, CL_BLESS, CL_CLIENTINFO, CL_CONTAINER, CL_CONTAINER_FAST, CL_DROP, CL_DROP_GOLD,
    CL_FASTSELL, CL_FIGHTMODE, CL_FIREBALL, CL_FLASH, CL_FREEZE, CL_GETQUESTLOG, CL_GIVE, CL_HEAL,
    CL_JUNK_ITEM, CL_KILL, CL_LOOK_CHAR, CL_LOOK_CONTAINER, CL_LOOK_INV, CL_LOOK_ITEM, CL_LOOK_MAP,
    CL_MAGICSHIELD, CL_MOVE, CL_PULSE, CL_RAISE, CL_REOPENQUEST, CL_SPEED, CL_STOP, CL_SWAP,
    CL_TAKE, CL_TAKE_GOLD, CL_TELEPORT, CL_TEXT, CL_TICKER, CL_USE, CL_USE_INV, CL_WARCRY,
    CREATE_PKT_LEN, DEFAULT_PORT, DELETE_PKT_LEN, DIST, MAPDX, MAX_PASSWORD, MAX_USERNAME, TICKS,
};
use db::{CharacterRecord, QuestState, SqliteStore, Store};
use map::WorldMap;
use quests::{QuestCatalog, QuestOutcome};
use wire::FrameEncoder;

const LOGIN_PKT_LEN: usize = MAX_USERNAME + MAX_PASSWORD + 4 + 12; // 72 bytes
const JAMES_CN: u16 = 2;
const JAMES_X: i32 = 122;
const JAMES_Y: i32 = 180;
const JAMES_SPRITE: u32 = 86;
const PLAYER_CN_BASE: u16 = 100;

struct Config {
    port: u16,
    db_path: PathBuf,
    map_path: PathBuf,
    quest_dir: PathBuf,
    import_sql: Option<PathBuf>,
    grant_admins: Vec<String>,
}

impl Config {
    fn from_args() -> Self {
        let mut cfg = Self {
            port: DEFAULT_PORT,
            db_path: PathBuf::from("astonia.db"),
            map_path: PathBuf::from("Astonia_3_Server/zones/1/above1.map"),
            quest_dir: PathBuf::from("data/quests"),
            import_sql: None,
            grant_admins: Vec::new(),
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
                "--quests" if i + 1 < args.len() => {
                    cfg.quest_dir = PathBuf::from(&args[i + 1]);
                    i += 1;
                }
                "--import-sql" if i + 1 < args.len() => {
                    cfg.import_sql = Some(PathBuf::from(&args[i + 1]));
                    i += 1;
                }
                "--grant-admin" if i + 1 < args.len() => {
                    cfg.grant_admins.push(args[i + 1].clone());
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }
        cfg
    }
}

fn unix_now_u32() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0)
}

struct ClientSession {
    stream: TcpStream,
    enc: FrameEncoder,
    inbuf: Vec<u8>,
    logged_in: bool,
    char_rec: Option<CharacterRecord>,
    cn: u16,
    flags: HashSet<String>,
    move_target: Option<(i32, i32)>,
    move_cooldown: u32,
    dirty_viewport: bool,
    last_save_tick: u32,
    greeted: bool,
}

impl ClientSession {
    fn new(stream: TcpStream, cn: u16) -> Self {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_nonblocking(true);
        Self {
            stream,
            enc: FrameEncoder::new(),
            inbuf: Vec::with_capacity(512),
            logged_in: false,
            char_rec: None,
            cn,
            flags: HashSet::new(),
            move_target: None,
            move_cooldown: 0,
            dirty_viewport: false,
            last_save_tick: 0,
            greeted: false,
        }
    }
}

fn send_acct_reply(stream: &mut TcpStream, ok: bool, msg: &str) {
    let mut resp = vec![ACCT_RESP_MAGIC[0], ACCT_RESP_MAGIC[1], if ok { 1 } else { 0 }];
    let b = msg.as_bytes();
    let len = b.len().min(200);
    resp.push(len as u8);
    resp.extend_from_slice(&b[..len]);
    let _ = stream.write_all(&resp);
    let _ = stream.flush();
}

fn parse_login_name_pw(buf: &[u8]) -> (String, String) {
    let mut name_arr = [0u8; MAX_USERNAME];
    name_arr.copy_from_slice(&buf[..MAX_USERNAME]);
    let mut pw_arr = [0u8; MAX_PASSWORD];
    pw_arr.copy_from_slice(&buf[MAX_USERNAME..MAX_USERNAME + MAX_PASSWORD]);
    xor_password(&name_arr, &mut pw_arr);
    (read_cstr(&name_arr), read_cstr(&pw_arr))
}

fn push_entities(sess: &mut ClientSession, others: &[(u16, i32, i32, u32, u8, i32, String)]) {
    let Some(ch) = sess.char_rec.as_ref() else { return };
    let ox = ch.x;
    let oy = ch.y;

    // Self at center cell (DIST, DIST)
    let center = DIST + DIST * MAPDX;
    let hp_pct = ((ch.hp * 255) / ch.max_hp.max(1)).clamp(0, 255) as u8;
    let mp_pct = ((ch.mana * 255) / ch.max_mana.max(1)).clamp(0, 255) as u8;
    sess.enc.push_name(sess.cn, ch.level as u8, &ch.name, 0, 0, 0);
    sess.enc.push_tile_char(center, ch.sprite, sess.cn, 0, 1, 0, ch.dir, hp_pct, mp_pct, 0);

    // NPC James in the courtyard
    let jdx = JAMES_X - ox;
    let jdy = JAMES_Y - oy;
    if jdx.abs() + jdy.abs() <= DIST as i32 {
        let jcell = (DIST as i32 + jdx) as usize + (DIST as i32 + jdy) as usize * MAPDX;
        sess.enc.push_name(JAMES_CN, 10, "James", 0, 0, 0);
        sess.enc.push_tile_char(jcell, JAMES_SPRITE, JAMES_CN, 0, 1, 0, 2, 255, 255, 0);
    }

    // Other connected players
    for (ocn, x, y, spr, dir, lvl, name) in others {
        if *ocn == sess.cn {
            continue;
        }
        let dx = *x - ox;
        let dy = *y - oy;
        if dx.abs() + dy.abs() <= DIST as i32 {
            let cell = (DIST as i32 + dx) as usize + (DIST as i32 + dy) as usize * MAPDX;
            sess.enc.push_name(*ocn, *lvl as u8, name, 0, 0, 0);
            sess.enc.push_tile_char(cell, *spr, *ocn, 0, 1, 0, *dir, 255, 255, 0);
        }
    }
}

fn push_rates_summary(enc: &mut FrameEncoder, rates: &WorldRates) {
    enc.push_text(&format!(
        "\u{00B0}c5World Rates: \u{00B0}c0EXP={}x  Gold={}x  Mil={}x  Speed=+{}  SkillMax={}  AutoVIP={}",
        rates.exp_multiplier,
        rates.gold_multiplier,
        rates.military_multiplier,
        rates.player_speed_bonus,
        rates.skill_max,
        if rates.auto_vip { "ON" } else { "OFF" }
    ));
}

fn handle_command(
    sess: &mut ClientSession,
    text: &str,
    store: &SqliteStore,
    rates: &mut WorldRates,
    quests: &mut QuestCatalog,
    quest_dir: &PathBuf,
) -> Option<(String, String)> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(cmd) = trimmed.strip_prefix('/') {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        let verb = parts.first().copied().unwrap_or("").to_ascii_lowercase();
        match verb.as_str() {
            "help" => {
                sess.enc.push_text("\u{00B0}c5Commands: \u{00B0}c0/rates, /rates set <key> <val>, /rates reset, /quests, /reloadquests, /pos");
            }
            "pos" => {
                if let Some(ch) = sess.char_rec.as_ref() {
                    sess.enc.push_text(&format!("Position: ({}, {})", ch.x, ch.y));
                }
            }
            "rates" => {
                if parts.len() == 1 {
                    push_rates_summary(&mut sess.enc, rates);
                } else if parts[1].eq_ignore_ascii_case("reset") {
                    if !sess.char_rec.as_ref().map(|c| c.is_admin).unwrap_or(false) {
                        sess.enc.push_text("\u{00B0}c3Admin permission required to change world rates.");
                    } else {
                        *rates = WorldRates::default();
                        let _ = store.save_rates(rates);
                        push_rates_summary(&mut sess.enc, rates);
                    }
                } else if parts[1].eq_ignore_ascii_case("set") && parts.len() >= 4 {
                    if !sess.char_rec.as_ref().map(|c| c.is_admin).unwrap_or(false) {
                        sess.enc.push_text("\u{00B0}c3Admin permission required to change world rates.");
                    } else {
                        match rates.set_field(parts[2], parts[3]) {
                            Ok(()) => {
                                let _ = store.save_rates(rates);
                                push_rates_summary(&mut sess.enc, rates);
                            }
                            Err(e) => sess.enc.push_text(&format!("\u{00B0}c3Rate error: {e}")),
                        }
                    }
                } else {
                    sess.enc.push_text("Usage: /rates | /rates set <exp|gold|military|speed|skill_max|auto_vip> <val> | /rates reset");
                }
            }
            "reloadquests" => {
                if !sess.char_rec.as_ref().map(|c| c.is_admin).unwrap_or(false) {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else {
                    match QuestCatalog::load_dir(quest_dir) {
                        Ok(cat) => {
                            let n = cat.quests.len();
                            *quests = cat;
                            sess.enc.push_text(&format!("\u{00B0}c2Reloaded {n} TOML quest(s) from {}.", quest_dir.display()));
                        }
                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3Quest reload failed: {e}")),
                    }
                }
            }
            "quests" => {
                let cid = sess.char_rec.as_ref().map(|c| c.id).unwrap_or(0);
                sess.enc.push_text("\u{00B0}c5Active / Available Quests:");
                for q in &quests.quests {
                    let st = store.get_quest_state(cid, &q.id).unwrap_or(QuestState::NotStarted);
                    let tag = match st {
                        QuestState::NotStarted => "New",
                        QuestState::Active => "Active",
                        QuestState::Completed => "Done",
                    };
                    sess.enc.push_text(&format!("  [{tag}] {} ({}) - {}", q.title, q.npc, q.description));
                }
            }
            "givexp" if parts.len() >= 2 => {
                if let (Ok(raw), Some(ch)) = (parts[1].parse::<u32>(), sess.char_rec.as_mut()) {
                    let gain = raw.saturating_mul(rates.exp_multiplier);
                    ch.exp = ch.exp.saturating_add(gain);
                    sess.enc.push_exp(ch.exp);
                    let _ = store.save_character(ch);
                    sess.enc.push_text(&format!("\u{00B0}c2+{gain} EXP ({}x)", rates.exp_multiplier));
                }
            }
            "givegold" if parts.len() >= 2 => {
                if let (Ok(raw), Some(ch)) = (parts[1].parse::<u32>(), sess.char_rec.as_mut()) {
                    let gain = raw.saturating_mul(rates.gold_multiplier);
                    ch.gold = ch.gold.saturating_add(gain);
                    sess.enc.push_gold(ch.gold);
                    let _ = store.save_character(ch);
                    sess.enc.push_text(&format!("\u{00B0}c2+{gain} Gold ({}x)", rates.gold_multiplier));
                }
            }
            _ => {
                sess.enc.push_text(&format!("Unknown command '/{verb}'. Try /help."));
            }
        }
        return None;
    }

    // Plain speech -> evaluate declarative TOML quests near James + return broadcast
    let Some(ch) = sess.char_rec.as_mut() else { return None };
    let speaker = ch.name.clone();
    let near_james = (ch.x - JAMES_X).abs() + (ch.y - JAMES_Y).abs() <= 10;
    if near_james {
        let cid = ch.id;
        let lvl = ch.level;
        let outcome = quests.handle_speech(trimmed, lvl, &sess.flags, rates, |qid| {
            store.get_quest_state(cid, qid).unwrap_or(QuestState::NotStarted)
        });
        if let Some(o) = outcome {
            match o {
                QuestOutcome::Started { quest_id, npc, text } => {
                    let _ = store.set_quest_state(cid, &quest_id, QuestState::Active);
                    sess.enc.push_text(&format!("\u{00B0}c5{npc} says: \u{00B0}c0\"{text}\""));
                }
                QuestOutcome::Completed {
                    quest_id,
                    npc,
                    text,
                    exp_awarded,
                    gold_awarded,
                    grants_flags,
                } => {
                    let _ = store.set_quest_state(cid, &quest_id, QuestState::Completed);
                    for f in grants_flags {
                        sess.flags.insert(f.clone());
                        let _ = store.add_flag(cid, &f);
                    }
                    ch.exp = ch.exp.saturating_add(exp_awarded);
                    ch.gold = ch.gold.saturating_add(gold_awarded);
                    sess.enc.push_exp(ch.exp);
                    sess.enc.push_gold(ch.gold);
                    let _ = store.save_character(ch);
                    sess.enc.push_text(&format!("\u{00B0}c5{npc} says: \u{00B0}c0\"{text}\""));
                    sess.enc.push_text(&format!("\u{00B0}c2Quest complete! +{exp_awarded} EXP, +{gold_awarded} Gold."));
                }
                QuestOutcome::AlreadyDone { npc, text } => {
                    sess.enc.push_text(&format!("\u{00B0}c5{npc} says: \u{00B0}c0\"{text}\""));
                }
            }
        }
    }
    Some((speaker, trimmed.to_string()))
}

fn consume_client_commands(
    sess: &mut ClientSession,
    store: &SqliteStore,
    rates: &mut WorldRates,
    quests: &mut QuestCatalog,
    quest_dir: &PathBuf,
    broadcasts: &mut Vec<(String, String)>,
) {
    loop {
        if sess.inbuf.is_empty() {
            break;
        }
        let op = sess.inbuf[0];
        let needed = match op {
            CL_MOVE | CL_TAKE | CL_DROP | CL_KILL | CL_USE | CL_LOOK_MAP | CL_GIVE | CL_BLESS
            | CL_FIREBALL | CL_HEAL | CL_MAGICSHIELD | CL_FREEZE | CL_FLASH | CL_BALL => 5,
            CL_SWAP | CL_CONTAINER | CL_RAISE | CL_USE_INV | CL_LOOK_CONTAINER | CL_LOOK_INV
            | CL_LOOK_CHAR | CL_LOOK_ITEM | CL_SPEED | CL_FIGHTMODE | CL_CONTAINER_FAST
            | CL_FASTSELL | CL_TELEPORT | CL_JUNK_ITEM => 2,
            CL_TAKE_GOLD | CL_DROP_GOLD | CL_TICKER | CL_PULSE => 5,
            CL_STOP | CL_WARCRY | CL_GETQUESTLOG | CL_REOPENQUEST => 1,
            CL_CLIENTINFO => {
                if sess.inbuf.len() < 2 {
                    break;
                }
                2 + sess.inbuf[1] as usize
            }
            CL_TEXT => {
                if sess.inbuf.len() < 2 {
                    break;
                }
                2 + sess.inbuf[1] as usize
            }
            _ => 1,
        };
        if sess.inbuf.len() < needed {
            break;
        }
        let pkt: Vec<u8> = sess.inbuf.drain(..needed).collect();
        match op {
            CL_MOVE => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                sess.move_target = Some((x, y));
            }
            CL_STOP => {
                sess.move_target = None;
            }
            CL_TEXT => {
                let text = read_cstr(&pkt[2..]);
                if let Some(msg) = handle_command(sess, &text, store, rates, quests, quest_dir) {
                    broadcasts.push(msg);
                }
            }
            CL_LOOK_CHAR => {
                let cn = pkt[1] as u16;
                if cn == JAMES_CN {
                    sess.enc.push_text("\u{00B0}c5James:\u{00B0}c0 Courtyard Quartermaster. Say 'hello' or 'quest' nearby to start a TOML-configured quest!");
                }
            }
            CL_PULSE => {
                sess.enc.push_ping();
            }
            _ => {}
        }
    }
}

fn dir_from_delta(dx: i32, dy: i32) -> u8 {
    match (dx.signum(), dy.signum()) {
        (0, -1) => 4,
        (1, -1) => 5,
        (1, 0) => 6,
        (1, 1) => 7,
        (0, 1) => 0,
        (-1, 1) => 1,
        (-1, 0) => 2,
        (-1, -1) => 3,
        _ => 2,
    }
}

fn main() {
    let cfg = Config::from_args();
    println!("astonia_server (pure Rust) starting...");
    println!("  port   : {}", cfg.port);
    println!("  sqlite : {}", cfg.db_path.display());
    println!("  map    : {}", cfg.map_path.display());
    println!("  quests : {}", cfg.quest_dir.display());

    let store = SqliteStore::open(&cfg.db_path).expect("failed to open SQLite database");
    if let Some(dump_path) = &cfg.import_sql {
        let s = import::import_mariadb_dump(&store, dump_path)
            .unwrap_or_else(|e| panic!("import failed: {e}"));
        println!(
            "Import complete into {}: {} accounts, {} characters, {} storage blobs, {} clanlog rows, {} constants.",
            cfg.db_path.display(),
            s.accounts,
            s.characters,
            s.storage_rows,
            s.clanlog_rows,
            s.constants_rows
        );
        return;
    }
    if !cfg.grant_admins.is_empty() {
        for name in &cfg.grant_admins {
            let ok = store.set_admin(name, true).unwrap_or(false);
            println!(
                "{}: {}",
                name,
                if ok { "granted admin" } else { "character not found" }
            );
        }
        return;
    }
    store.seed_defaults().expect("failed to seed QA accounts");
    let mut rates = store.load_rates().expect("failed to load world rates");
    let mut quests = QuestCatalog::load_dir(&cfg.quest_dir).expect("failed to load TOML quests");
    let map = WorldMap::load_astonia_map(&cfg.map_path, 256, 256).unwrap_or_else(|e| {
        eprintln!("warning: {e} (falling back to empty map)");
        WorldMap::empty(256, 256)
    });

    println!(
        "Loaded {} TOML quest(s). Rates: EXP={}x Gold={}x Mil={}x Speed=+{} SkillMax={} AutoVIP={}",
        quests.quests.len(),
        rates.exp_multiplier,
        rates.gold_multiplier,
        rates.military_multiplier,
        rates.player_speed_bonus,
        rates.skill_max,
        if rates.auto_vip { "ON" } else { "OFF" }
    );

    let listener = TcpListener::bind(("0.0.0.0", cfg.port))
        .unwrap_or_else(|e| panic!("failed to bind port {}: {e}", cfg.port));
    listener.set_nonblocking(true).expect("set_nonblocking failed");
    println!("Listening on 0.0.0.0:{}", cfg.port);

    let mut sessions: Vec<ClientSession> = Vec::new();
    let mut next_cn = PLAYER_CN_BASE;
    let mut tick: u32 = 0;
    let tick_dur = Duration::from_secs_f64(1.0 / TICKS as f64);

    loop {
        let tick_start = Instant::now();
        tick = tick.wrapping_add(1);

        // Accept new TCP connections
        while let Ok((stream, addr)) = listener.accept() {
            let cn = next_cn;
            next_cn = next_cn.wrapping_add(1).max(PLAYER_CN_BASE);
            println!("[net] connect from {addr} (cn={cn})");
            sessions.push(ClientSession::new(stream, cn));
        }

        let mut broadcasts: Vec<(String, String)> = Vec::new();
        let mut dead: Vec<usize> = Vec::new();

        for (idx, sess) in sessions.iter_mut().enumerate() {
            if !sess.greeted {
                sess.enc.push_realtime(unix_now_u32());
                sess.greeted = true;
            }

            let mut tmp = [0u8; 1024];
            match sess.stream.read(&mut tmp) {
                Ok(0) => {
                    dead.push(idx);
                    continue;
                }
                Ok(n) => sess.inbuf.extend_from_slice(&tmp[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                Err(_) => {
                    dead.push(idx);
                    continue;
                }
            }

            if !sess.logged_in {
                // Native Character Creation / Deletion (`0xA3 0x01`)
                if sess.inbuf.len() >= 3 && sess.inbuf[0..2] == ACCT_REQ_MAGIC {
                    let op = sess.inbuf[2];
                    let need = if op == ACCT_OP_CREATE { CREATE_PKT_LEN } else { DELETE_PKT_LEN };
                    if sess.inbuf.len() < need {
                        continue;
                    }
                    let pkt: Vec<u8> = sess.inbuf.drain(..need).collect();
                    if op == ACCT_OP_CREATE {
                        let (name, pw) = parse_login_name_pw(&pkt[4..4 + MAX_USERNAME + MAX_PASSWORD]);
                        let email = read_cstr(&pkt[60..140]);
                        let class_id = if (pkt[3] & 1) != 0 { 2 } else { 1 };
                        let female = (pkt[3] & 2) != 0;
                        match store.create_character(&name, &pw, &email, class_id, female) {
                            Ok(_) => send_acct_reply(&mut sess.stream, true, &format!("Created {name}!")),
                            Err(e) => send_acct_reply(&mut sess.stream, false, &e),
                        }
                    } else if op == ACCT_OP_DELETE {
                        let (name, pw) = parse_login_name_pw(&pkt[4..4 + MAX_USERNAME + MAX_PASSWORD]);
                        match store.delete_character(&name, &pw) {
                            Ok(true) => send_acct_reply(&mut sess.stream, true, &format!("Deleted {name}.")),
                            Ok(false) => send_acct_reply(&mut sess.stream, false, "Invalid name or password."),
                            Err(e) => send_acct_reply(&mut sess.stream, false, &e),
                        }
                    }
                    dead.push(idx);
                    continue;
                }

                if sess.inbuf.len() < LOGIN_PKT_LEN {
                    continue;
                }
                let pkt: Vec<u8> = sess.inbuf.drain(..LOGIN_PKT_LEN).collect();
                let (name, pw) = parse_login_name_pw(&pkt);
                match store.authenticate(&name, &pw) {
                    Ok(Some((_acc, ch))) => {
                        sess.flags = store.load_flags(ch.id).unwrap_or_default();
                        let ox = ch.x;
                        let oy = ch.y;
                        sess.enc.push_mirror(0);
                        sess.enc.push_origin(ox, oy);
                        sess.enc.push_tick(tick);
                        sess.enc.push_viewport(&map, ox, oy, 24);
                        // Send base/current max V_HP (0), V_ENDURANCE (1), V_MANA (2)
                        sess.enc.push_val(0, 0, ch.max_hp as i16);
                        sess.enc.push_val(1, 0, ch.max_hp as i16);
                        sess.enc.push_val(0, 1, ch.max_endurance as i16);
                        sess.enc.push_val(1, 1, ch.max_endurance as i16);
                        sess.enc.push_val(0, 2, ch.max_mana as i16);
                        sess.enc.push_val(1, 2, ch.max_mana as i16);
                        sess.enc.push_hp(ch.hp);
                        sess.enc.push_mana(ch.mana);
                        sess.enc.push_endurance(ch.endurance);
                        sess.enc.push_lifeshield(ch.lifeshield);
                        sess.enc.push_exp(ch.exp);
                        sess.enc.push_exp_used(ch.exp_used);
                        sess.enc.push_mil_exp(ch.mil_exp);
                        sess.enc.push_gold(ch.gold);
                        sess.enc.push_modes(0, 0);
                        sess.enc.push_text(&format!(
                            "\u{00B0}c5Welcome to Astonia 3 Rust Server (SQLite), {}!",
                            ch.name
                        ));
                        sess.enc.push_text("Say 'hello' near James for a TOML quest. Use /rates or F12 > 4. Rates.");
                        push_rates_summary(&mut sess.enc, &rates);
                        sess.enc.push_logindone();
                        println!("[auth] {} logged in at ({}, {})", ch.name, ch.x, ch.y);
                        sess.char_rec = Some(ch);
                        sess.logged_in = true;
                        sess.dirty_viewport = true;
                        sess.last_save_tick = tick;
                    }
                    Ok(None) => {
                        println!("[auth] failed login for '{name}'");
                        sess.enc.push_exit("Invalid username or password.");
                        let _ = sess.enc.flush(&mut sess.stream);
                        dead.push(idx);
                        continue;
                    }
                    Err(e) => {
                        eprintln!("auth error for {name}: {e}");
                        dead.push(idx);
                        continue;
                    }
                }
            } else {
                consume_client_commands(sess, &store, &mut rates, &mut quests, &cfg.quest_dir, &mut broadcasts);
            }

            // Tile-by-tile movement step
            if let (Some((tx, ty)), Some(ch)) = (sess.move_target, sess.char_rec.as_mut()) {
                if sess.move_cooldown > 0 {
                    sess.move_cooldown -= 1;
                } else if (tx, ty) == (ch.x, ch.y) {
                    sess.move_target = None;
                } else {
                    let dx = (tx - ch.x).signum();
                    let dy = (ty - ch.y).signum();
                    let nx = ch.x + dx;
                    let ny = ch.y + dy;
                    if !map.is_blocked(nx, ny) {
                        ch.dir = dir_from_delta(dx, dy);
                        ch.x = nx;
                        ch.y = ny;
                        sess.dirty_viewport = true;
                        // Higher player_speed_bonus shortens step delay slightly
                        let bonus_ticks = (rates.player_speed_bonus / 180).min(4);
                        sess.move_cooldown = 6u32.saturating_sub(bonus_ticks);
                    } else {
                        sess.move_target = None;
                    }
                }
            }

            // Periodic autosave every 30s
            if tick.wrapping_sub(sess.last_save_tick) >= TICKS * 30 {
                if let Some(ch) = sess.char_rec.as_ref() {
                    let _ = store.save_character(ch);
                }
                sess.last_save_tick = tick;
            }
        }

        // Gather online snapshot for rendering other players
        let others: Vec<(u16, i32, i32, u32, u8, i32, String)> = sessions
            .iter()
            .filter_map(|s| {
                let c = s.char_rec.as_ref()?;
                Some((s.cn, c.x, c.y, c.sprite, c.dir, c.level, c.name.clone()))
            })
            .collect();

        for (idx, sess) in sessions.iter_mut().enumerate() {
            if dead.contains(&idx) {
                continue;
            }
            if sess.logged_in {
                for (speaker, msg) in &broadcasts {
                    sess.enc.push_text(&format!("\u{00B0}c2{speaker}: \u{00B0}c0{msg}"));
                }
                if sess.dirty_viewport {
                    if let Some(ch) = sess.char_rec.as_ref() {
                        sess.enc.push_origin(ch.x, ch.y);
                        sess.enc.push_viewport(&map, ch.x, ch.y, 24);
                    }
                    sess.dirty_viewport = false;
                }
                push_entities(sess, &others);
                if tick % 8 == 0 {
                    sess.enc.push_tick(tick);
                }
            }
            if sess.enc.flush(&mut sess.stream).is_err() {
                dead.push(idx);
            }
        }

        dead.sort_unstable();
        dead.dedup();
        for idx in dead.into_iter().rev() {
            if let Some(ch) = sessions[idx].char_rec.as_ref() {
                let _ = store.save_character(ch);
            }
            sessions.remove(idx);
        }

        let elapsed = tick_start.elapsed();
        if elapsed < tick_dur {
            thread::sleep(tick_dur - elapsed);
        }
    }
}
