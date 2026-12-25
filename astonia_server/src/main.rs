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
mod session;
mod templates;
mod wire;
mod world;
mod zones;

use std::collections::HashMap;
use std::env;
use std::io::{ErrorKind, Read};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use astonia_proto::{
    read_cstr, ACCT_OP_CREATE, ACCT_OP_DELETE, ACCT_REQ_MAGIC, CREATE_PKT_LEN, DEFAULT_PORT,
    DELETE_PKT_LEN, IF_QUEST, MAX_PASSWORD, MAX_USERNAME, PAC_IDLE, PAC_KILL, PAC_MOVE, PAC_TAKE,
    PAC_USE, TICKS,
};
use db::{SqliteStore, Store};
use quests::QuestCatalog;
use wire::{
    ClientViewport, ViewportParams, VisibleChar, SFX_DEATH_FEMALE, SFX_DEATH_MALE, SFX_EXPLODE,
    SFX_HURT_FEMALE, SFX_HURT_MALE,
};
use world::{PlayerIntent, World, SPAWN_X, SPAWN_Y};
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
    extern "system" {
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
    extern "C" {
        fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    }
    unsafe {
        signal(2, handler); // SIGINT
        signal(15, handler); // SIGTERM
    }
}

#[cfg(not(any(windows, unix)))]
fn install_shutdown_handler() {}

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
    if !cfg.grant_admins.is_empty() {
        for name in &cfg.grant_admins {
            let ok = store.set_admin(name, true).unwrap_or(false);
            println!("{}: {}", name, if ok { "granted admin" } else { "character not found" });
        }
        return;
    }

    store.seed_defaults().expect("failed to seed QA accounts");
    let mut rates = store.load_rates().expect("failed to load world rates");
    let mut quests = QuestCatalog::load_dir(&cfg.quest_dir).expect("failed to load TOML quests");

    let zones_root = cfg.resolve_zones_root();
    let mut zones = ZoneManager::new(zones_root, cfg.map_path.clone());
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
    let mut next_cn = PLAYER_CN_BASE;
    let mut next_comp_cn = COMP_CN_BASE;
    let mut tick: u32 = 0;
    let mut last_backup = Instant::now();
    let tick_dur = Duration::from_secs_f64(1.0 / cfg.tick_hz as f64);
    let mut next_tick = Instant::now() + tick_dur;

    loop {
        tick = tick.wrapping_add(1);

        while let Ok((stream, addr)) = listener.accept() {
            let cn = next_cn;
            next_cn = next_cn.wrapping_add(1).max(PLAYER_CN_BASE);
            if next_cn >= COMP_CN_BASE {
                next_cn = PLAYER_CN_BASE;
            }
            let ccn = next_comp_cn;
            next_comp_cn = next_comp_cn.wrapping_add(1);
            if next_comp_cn >= 500 {
                next_comp_cn = COMP_CN_BASE;
            }
            println!("[net] connect from {addr} (cn={cn})");
            sessions.push(ClientSession::new(stream, cn, ccn));
        }

        let online_names: Vec<String> =
            sessions.iter().filter_map(|s| s.char_rec.as_ref().map(|c| c.name.clone())).collect();
        let mut broadcasts: Vec<(String, String)> = Vec::new();
        let mut social: Vec<SocialEvent> = Vec::new();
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
                if sess.inbuf.len() >= 3 && sess.inbuf[0..2] == ACCT_REQ_MAGIC {
                    let op = sess.inbuf[2];
                    let need = if op == ACCT_OP_CREATE { CREATE_PKT_LEN } else { DELETE_PKT_LEN };
                    if sess.inbuf.len() < need {
                        continue;
                    }
                    let pkt: Vec<u8> = sess.inbuf.drain(..need).collect();
                    if op == ACCT_OP_CREATE {
                        let (name, pw) =
                            parse_login_name_pw(&pkt[4..4 + MAX_USERNAME + MAX_PASSWORD]);
                        let email = read_cstr(&pkt[60..140]);
                        let class_id = if (pkt[3] & 1) != 0 { 2 } else { 1 };
                        let female = (pkt[3] & 2) != 0;
                        match store.create_character(&name, &pw, &email, class_id, female) {
                            Ok(_) => {
                                send_acct_reply(&mut sess.stream, true, &format!("Created {name}!"))
                            }
                            Err(e) => send_acct_reply(&mut sess.stream, false, &e),
                        }
                    } else if op == ACCT_OP_DELETE {
                        let (name, pw) =
                            parse_login_name_pw(&pkt[4..4 + MAX_USERNAME + MAX_PASSWORD]);
                        match store.delete_character(&name, &pw) {
                            Ok(true) => {
                                send_acct_reply(&mut sess.stream, true, &format!("Deleted {name}."))
                            }
                            Ok(false) => send_acct_reply(
                                &mut sess.stream,
                                false,
                                "Invalid name or password.",
                            ),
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
                    Ok(Some((_acc, mut ch))) => {
                        sess.flags = store.load_flags(ch.id).unwrap_or_default();
                        ch.clan_id = store.get_char_clan_id(ch.id).unwrap_or(0);
                        if zones.ensure_zone(ch.area_id).is_err() {
                            ch.area_id = 1;
                            ch.x = SPAWN_X;
                            ch.y = SPAWN_Y;
                        }
                        if let Some(world) = zones.zone(ch.area_id) {
                            world.ensure_starter_gear(&mut ch);
                        }
                        World::recalc_char_stats(&mut ch, &rates, 0);
                        if ch.hp <= 0 {
                            ch.hp = ch.max_hp;
                        }
                        // Send `SV_LOGINDONE` before initial state so client `bzero_client(1)` does not wipe it.
                        sess.enc.push_mirror(0);
                        sess.enc.push_tick(tick);
                        sess.enc.push_logindone();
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
                step_player_intent(sess, &mut zones, &store, &quests, &rates, tick);

                // Tick active AI companion
                let area_id = sess.area_id();
                let scn = sess.cn;
                if let (Some(comp), Some(ch), Some(world)) =
                    (sess.companion.as_mut(), sess.char_rec.as_mut(), zones.zone_mut(area_id))
                {
                    let cmsgs = comp.tick_companion(ch, scn, world, &rates, tick);
                    for m in cmsgs {
                        sess.enc.push_text(&m);
                    }
                }
            }

            if tick.wrapping_sub(sess.last_save_tick) >= TICKS * 30 {
                if let Some(ch) = sess.char_rec.as_ref() {
                    let _ = store.save_character(ch);
                }
                sess.last_save_tick = tick;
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
                        Some((c.name.clone(), c.level, c.sprite, worn))
                    });
                    if let (Some((name, lvl, spr, worn)), Some(viewer)) =
                        (info, sessions.iter_mut().find(|s| s.cn == viewer_cn))
                    {
                        viewer.enc.push_text(&format!("\u{00B0}c5{name} (Lv.{lvl})"));
                        viewer.enc.push_lookinv(spr, &worn);
                    }
                }
                SocialEvent::GivePlayer { from_cn, target_cn } => {
                    let from_idx = sessions.iter().position(|s| s.cn == from_cn);
                    let to_idx = sessions.iter().position(|s| s.cn == target_cn);
                    if let (Some(fi), Some(ti)) = (from_idx, to_idx) {
                        if fi != ti {
                            let item_opt = sessions[fi].char_rec.as_mut().and_then(|c| {
                                if c.citem
                                    .as_ref()
                                    .map(|i| (i.flags & IF_QUEST) != 0)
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
                                    sessions[ti].enc.push_text(&format!(
                                        "\u{00B0}c2Received {nm} from {fname}."
                                    ));
                                } else if let Some(fc) = sessions[fi].char_rec.as_mut() {
                                    fc.citem = Some(item);
                                    sessions[fi]
                                        .enc
                                        .push_text("\u{00B0}c3That player's backpack is full.");
                                }
                            }
                        }
                    }
                }
                SocialEvent::BackupNow => {
                    match run_rolling_backup(&store, &cfg.db_path) {
                        Ok(bak) => println!("[backup] saved SQLite snapshot to {}", bak.display()),
                        Err(e) => eprintln!("[backup] error: {e}"),
                    }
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

        // Tick every loaded zone's NPCs and visual effects (stealthed players avoid aggro)
        let loaded_ids = zones.loaded_zone_ids();
        let mut players_by_zone: HashMap<u16, Vec<(u16, i32, i32)>> = HashMap::new();
        for s in &sessions {
            if let Some(c) = s.char_rec.as_ref() {
                if c.speed_mode != 2 {
                    players_by_zone.entry(c.area_id).or_default().push((s.cn, c.x, c.y));
                }
            }
        }
        for zid in &loaded_ids {
            if let Some(world) = zones.zone_mut(*zid) {
                world.tick_effects(tick);
                world.tick_world_items(tick);
                let plist = players_by_zone.get(zid).map(Vec::as_slice).unwrap_or(&[]);
                let npc_attacks = world.tick_npcs(tick, plist);
                for ev in npc_attacks {
                    if let Some(sess) = sessions.iter_mut().find(|s| s.cn == ev.player_cn) {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            let dmg_dealt = World::apply_npc_attack(ch, ev.dmg);
                            sess.enc.push_text(&format!(
                                "\u{00B0}c3{} hits you for {} damage.",
                                ev.npc_name, dmg_dealt
                            ));
                            let is_female = ch.sprite == 86;
                            let hurt_sid = if is_female { SFX_HURT_FEMALE } else { SFX_HURT_MALE };
                            sess.enc.push_sound(hurt_sid, -220, 0);
                            if ch.hp <= 0 {
                                let death_sid =
                                    if is_female { SFX_DEATH_FEMALE } else { SFX_DEATH_MALE };
                                sess.enc.push_sound(death_sid, -100, 0);
                                ch.area_id = 1;
                                ch.x = SPAWN_X;
                                ch.y = SPAWN_Y;
                                ch.hp = ch.max_hp;
                                ch.mana = ch.max_mana;
                                ch.endurance = ch.max_endurance;
                                sess.intent = PlayerIntent::Idle;
                                sess.close_container();
                                sess.vp.clear_cells(&mut sess.enc);
                                sess.enc.push_text(
                                    "\u{00B0}c3You have been defeated! Returning to the courtyard.",
                                );
                            }
                        }
                    }
                }
                if tick.is_multiple_of(TICKS * 2) {
                    let trap_hits = world.tick_balltraps(tick, plist);
                    for (player_cn, dmg) in trap_hits {
                        if let Some(sess) = sessions.iter_mut().find(|s| s.cn == player_cn) {
                            if let Some(ch) = sess.char_rec.as_mut() {
                                let mut rem = dmg;
                                if ch.lifeshield > 0 {
                                    let absorb = ch.lifeshield.min(rem);
                                    ch.lifeshield -= absorb;
                                    rem -= absorb;
                                }
                                if rem > 0 {
                                    ch.hp = (ch.hp - rem).max(0);
                                }
                                sess.enc.push_text(&format!(
                                    "\u{00B0}c3A magical ball trap blasts you for {dmg} damage!"
                                ));
                                sess.enc.push_sound(SFX_EXPLODE, -150, 0);
                                if ch.hp <= 0 {
                                    let death_sid = if ch.sprite == 86 {
                                        SFX_DEATH_FEMALE
                                    } else {
                                        SFX_DEATH_MALE
                                    };
                                    sess.enc.push_sound(death_sid, -100, 0);
                                    ch.area_id = 1;
                                    ch.x = SPAWN_X;
                                    ch.y = SPAWN_Y;
                                    ch.hp = ch.max_hp;
                                    ch.mana = ch.max_mana;
                                    ch.endurance = ch.max_endurance;
                                    sess.intent = PlayerIntent::Idle;
                                    sess.close_container();
                                    sess.vp.clear_cells(&mut sess.enc);
                                    sess.enc.push_text("\u{00B0}c3You have been defeated! Returning to the courtyard.");
                                }
                            }
                        }
                    }
                }
            }
        }

        // Build per-zone visible character lists (players + companions + live NPCs)
        let mut vis_by_zone: HashMap<u16, Vec<VisibleChar>> = HashMap::new();
        for s in &sessions {
            if let Some(c) = s.char_rec.as_ref() {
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
                    shield_pct: if c.lifeshield > 0 { 100 } else { 0 },
                    level: c.level.clamp(1, 255) as u8,
                    name: c.name.clone(),
                    clan: c.clan_id,
                    pk_status: 0,
                });
            }
            if let Some(comp) = s.companion.as_ref() {
                if comp.is_alive() {
                    vis_by_zone.entry(comp.area_id).or_default().push(VisibleChar {
                        cn: comp.cn,
                        x: comp.x,
                        y: comp.y,
                        sprite: comp.sprite(),
                        action: comp.action,
                        duration: comp.duration,
                        step: 0,
                        dir: comp.dir,
                        hp_pct: comp.hp_pct(),
                        mana_pct: comp.mana_pct(),
                        shield_pct: comp.shield_pct(),
                        level: comp.level.clamp(1, 255) as u8,
                        name: comp.display_name().to_string(),
                        clan: 0,
                        pk_status: 6,
                    });
                }
            }
        }
        for zid in &loaded_ids {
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
                        clan: 0,
                        pk_status: npc.pk_status(),
                    });
                }
            }
        }

        for (idx, sess) in sessions.iter_mut().enumerate() {
            if dead.contains(&idx) {
                continue;
            }
            if sess.logged_in {
                for (speaker, msg) in &broadcasts {
                    sess.enc.push_text(&format!("\u{00B0}c2{speaker}: \u{00B0}c0{msg}"));
                }
                if let Some(ch) = sess.char_rec.as_ref() {
                    if let Some(world) = zones.zone(ch.area_id) {
                        let empty: &[VisibleChar] = &[];
                        let vis = vis_by_zone.get(&ch.area_id).map(Vec::as_slice).unwrap_or(empty);
                        sess.vp.sync_origin_and_scroll(&mut sess.enc, ch.x, ch.y);
                        sess.vp.sync_viewport(
                            &mut sess.enc,
                            world,
                            ViewportParams {
                                ox: ch.x,
                                oy: ch.y,
                                radius: VIEW_RADIUS,
                                player_light: ClientViewport::get_light(ch),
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
            let flush_res = if sess.logged_in {
                sess.enc.flush_tick(&mut sess.stream)
            } else {
                sess.enc.flush(&mut sess.stream)
            };
            if flush_res.is_err() {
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

        if cfg.backup_interval_mins > 0
            && last_backup.elapsed() >= Duration::from_secs(cfg.backup_interval_mins * 60)
        {
            match run_rolling_backup(&store, &cfg.db_path) {
                Ok(bak) => println!("[backup] periodic snapshot saved to {}", bak.display()),
                Err(e) => eprintln!("[backup] periodic snapshot error: {e}"),
            }
            last_backup = Instant::now();
        }

        if shutdown_requested {
            for s in &sessions {
                if let Some(ch) = s.char_rec.as_ref() {
                    let _ = store.save_character(ch);
                }
            }
            match run_rolling_backup(&store, &cfg.db_path) {
                Ok(bak) => println!("[backup] shutdown snapshot saved to {}", bak.display()),
                Err(e) => eprintln!("[backup] shutdown snapshot error: {e}"),
            }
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
