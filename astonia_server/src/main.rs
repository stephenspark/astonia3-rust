//! Pure-Rust Astonia 3 Server (Phase 3: Multi-Zone World, Visual Effects,
//! AI Companion, Persistent Depot, Banking & Quest Log).

mod companion;
mod db;
mod import;
mod items;
mod map;
mod quests;
mod templates;
mod wire;
mod world;
mod zones;

use std::collections::{HashMap, HashSet};
use std::env;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use astonia_proto::{
    dir_from_delta, find_prof_by_name, read_cstr, ticks_from_legacy, xor_password, WorldRates,
    ACCT_OP_CREATE, ACCT_OP_DELETE, ACCT_REQ_MAGIC, ACCT_RESP_MAGIC, AC_IDLE, AC_WALK,
    CLIENT_INFO_SIZE, CL_BALL, CL_BLESS, CL_CLIENTINFO, CL_CONTAINER, CL_CONTAINER_FAST, CL_DROP,
    CL_DROP_GOLD, CL_FASTSELL, CL_FIGHTMODE, CL_FIREBALL, CL_FLASH, CL_FREEZE, CL_GETQUESTLOG,
    CL_GIVE, CL_HEAL, CL_JUNK_ITEM, CL_KILL, CL_LOG, CL_LOOK_CHAR, CL_LOOK_CONTAINER, CL_LOOK_INV,
    CL_LOOK_ITEM, CL_LOOK_MAP, CL_MAGICSHIELD, CL_MOVE, CL_NOP, CL_PING, CL_PULSE, CL_RAISE,
    CL_REOPENQUEST, CL_SPEED, CL_STOP, CL_SWAP, CL_TAKE, CL_TAKE_GOLD, CL_TELEPORT, CL_TEXT,
    CL_TICKER, CL_USE, CL_USE_INV, CL_WARCRY, COMP_STANCE_AGGRESSIVE, COMP_STANCE_DEFENSIVE,
    COMP_STANCE_PASSIVE, COMP_TYPE_MAGE, COMP_TYPE_WARRIOR, CREATE_PKT_LEN, DEFAULT_PORT,
    DELETE_PKT_LEN, IF_QUEST, MAX_PASSWORD, MAX_USERNAME, PAC_IDLE, PAC_KILL, PAC_MOVE, PAC_TAKE,
    PAC_USE, PROF_TABLE, P_MERCENARY, P_TRADER, TICKS,
};
use companion::CompanionState;
use db::{CharacterRecord, QuestState, SqliteStore, Store};
use items::{format_item_look, ItemInstance};
use quests::{QuestCatalog, QuestOutcome};
use wire::{ClientViewport, FrameEncoder, ViewportParams, VisibleChar};
use world::{
    open_depot_window, open_merchant_store, PlayerIntent, SpellCast, StepActionOutcome, World,
    WorldUseOutcome, SPAWN_X, SPAWN_Y,
};
use zones::{teleport_unlock_mask, ZoneManager, TELEPORT_NODES};

const LOGIN_PKT_LEN: usize = MAX_USERNAME + MAX_PASSWORD + 4 + 12; // 72 bytes
const PLAYER_CN_BASE: u16 = 100;
const COMP_CN_BASE: u16 = 300;
const VIEW_RADIUS: i32 = 44;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenContainer {
    None,
    Merchant(u16),
    Depot,
}

enum SocialEvent {
    Shout { speaker: String, msg: String },
    Tell { from: String, to: String, msg: String },
    ClanSay { clan_id: u8, speaker: String, msg: String },
    InspectPlayer { viewer_cn: u16, target_cn: u16 },
    GivePlayer { from_cn: u16, target_cn: u16 },
    BackupNow,
    ShutdownNow,
}

fn military_rank_name(mil_exp: u32) -> &'static str {
    match mil_exp {
        0..=99 => "Recruit",
        100..=499 => "Private",
        500..=1_499 => "Corporal",
        1_500..=3_999 => "Sergeant",
        4_000..=9_999 => "Lieutenant",
        10_000..=24_999 => "Captain",
        25_000..=59_999 => "Major",
        60_000..=149_999 => "Colonel",
        _ => "Marshal",
    }
}

struct Config {
    port: u16,
    db_path: PathBuf,
    map_path: PathBuf,
    zones_dir: Option<PathBuf>,
    quest_dir: PathBuf,
    import_sql: Option<PathBuf>,
    grant_admins: Vec<String>,
    backup_interval_mins: u64,
    backup_on_start: bool,
}

impl Config {
    fn from_args() -> Self {
        let mut cfg = Self {
            port: DEFAULT_PORT,
            db_path: PathBuf::from("astonia.db"),
            map_path: PathBuf::from("Astonia_3_Server/zones/1/above1.map"),
            zones_dir: None,
            quest_dir: PathBuf::from("data/quests"),
            import_sql: None,
            grant_admins: Vec::new(),
            backup_interval_mins: 60,
            backup_on_start: false,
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
                "--import-sql" if i + 1 < args.len() => {
                    cfg.import_sql = Some(PathBuf::from(&args[i + 1]));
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
            .unwrap_or_else(|| PathBuf::from("Astonia_3_Server/zones"))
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

fn unix_now_u32() -> u32 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0)
}

struct ClientSession {
    stream: TcpStream,
    enc: FrameEncoder,
    vp: ClientViewport,
    inbuf: Vec<u8>,
    logged_in: bool,
    char_rec: Option<CharacterRecord>,
    cn: u16,
    companion_cn: u16,
    companion: Option<CompanionState>,
    flags: HashSet<String>,
    intent: PlayerIntent,
    action: u8,
    duration: u8,
    step: u8,
    walk_to: Option<(i32, i32)>,
    combat_cooldown: u32,
    last_cmd_tick: u32,
    last_regen_tick: u32,
    last_save_tick: u32,
    bless: Option<(u32, i16)>,
    rage: i32,
    sent_rage: i32,
    sent_act: (u16, u16, u16),
    container: OpenContainer,
    ignored: HashSet<String>,
    greeted: bool,
}

impl ClientSession {
    fn new(stream: TcpStream, cn: u16, companion_cn: u16) -> Self {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_nonblocking(true);
        Self {
            stream,
            enc: FrameEncoder::new(),
            vp: ClientViewport::new(),
            inbuf: Vec::with_capacity(512),
            logged_in: false,
            char_rec: None,
            cn,
            companion_cn,
            companion: None,
            flags: HashSet::new(),
            intent: PlayerIntent::Idle,
            action: AC_IDLE,
            duration: 1,
            step: 0,
            walk_to: None,
            combat_cooldown: 0,
            last_cmd_tick: 0,
            last_regen_tick: 0,
            last_save_tick: 0,
            bless: None,
            rage: 0,
            sent_rage: 0,
            sent_act: (PAC_IDLE, 0, 0),
            container: OpenContainer::None,
            ignored: HashSet::new(),
            greeted: false,
        }
    }

    fn bless_bonus(&self) -> i16 {
        self.bless.map(|(_, b)| b).unwrap_or(0)
    }

    fn close_container(&mut self) {
        if self.container != OpenContainer::None {
            self.container = OpenContainer::None;
            self.enc.push_concnt(0);
            self.enc.push_contype(0);
        }
    }

    fn area_id(&self) -> u16 {
        self.char_rec.as_ref().map(|c| c.area_id).unwrap_or(1)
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

fn push_rates_summary(enc: &mut FrameEncoder, rates: &WorldRates) {
    enc.push_text(&format!(
        "\u{00B0}c5World Rates: \u{00B0}c0EXP={}x  Gold={}x  Mil={}x  Speed=+{}  SkillMax={}  AutoVIP={}  NoFog={}",
        rates.exp_multiplier,
        rates.gold_multiplier,
        rates.military_multiplier,
        rates.player_speed_bonus,
        rates.skill_max,
        if rates.auto_vip { "ON" } else { "OFF" },
        if rates.no_fog_of_war { "ON" } else { "OFF" }
    ));
}

fn send_questlog(sess: &mut ClientSession, store: &SqliteStore, quests: &QuestCatalog) {
    let (cid, shrine_used, continuity) = sess
        .char_rec
        .as_ref()
        .map(|c| (c.id, c.shrine_used, c.shrine_continuity))
        .unwrap_or((0, [0u32; 8], 100));
    let bytes = quests.build_questlog_bytes(|qid| {
        store.get_quest_state(cid, qid).unwrap_or(QuestState::NotStarted)
    });
    sess.enc.push_questlog(&bytes, &shrine_used, continuity);
}

fn record_npc_kills(
    sess: &mut ClientSession,
    store: &SqliteStore,
    quests: &QuestCatalog,
    rates: &WorldRates,
    kills: &[(String, String)],
) {
    if kills.is_empty() {
        return;
    }
    let cid = sess.char_rec.as_ref().map(|c| c.id).unwrap_or(0);
    // Award scaled Military EXP per kill (`military_multiplier` + `Mercenary` bonus).
    if let Some(ch) = sess.char_rec.as_mut() {
        let base_mil = (kills.len() as u32) * 5;
        let merc_bonus = 100 + (ch.prof[P_MERCENARY] as u32) * 2;
        let mil_gain = (base_mil * rates.military_multiplier * merc_bonus) / 100;
        let old_rank = military_rank_name(ch.mil_exp);
        ch.mil_exp = ch.mil_exp.saturating_add(mil_gain);
        let new_rank = military_rank_name(ch.mil_exp);
        if new_rank != old_rank {
            sess.enc
                .push_text(&format!("\u{00B0}c5Promoted! Your new military rank is {new_rank}!"));
        }
    }
    for (kname, ktpl) in kills {
        let updates = quests.on_npc_killed(kname, ktpl, |qid| {
            store.get_quest_progress(cid, qid).unwrap_or((QuestState::NotStarted, 0))
        });
        for (qid, title, cur, target, giver) in updates {
            let _ = store.set_quest_progress(cid, &qid, QuestState::Active, cur);
            if cur >= target {
                sess.enc.push_text(&format!(
                    "\u{00B0}c2Quest Ready [{title}]: {cur}/{target}! Return to {giver} and say 'report'."
                ));
            } else {
                sess.enc.push_text(&format!("\u{00B0}c5Quest Progress [{title}]: {cur}/{target}."));
            }
        }
    }
}

struct QuestReward {
    quest_id: String,
    npc: String,
    text: String,
    exp_awarded: u32,
    gold_awarded: u32,
    grants_flags: Vec<String>,
    reward_items: Vec<String>,
}

fn complete_quest_rewards(
    sess: &mut ClientSession,
    store: &SqliteStore,
    quests: &QuestCatalog,
    rates: &WorldRates,
    world: &World,
    reward: QuestReward,
) {
    let QuestReward { quest_id, npc, text, exp_awarded, gold_awarded, grants_flags, reward_items } =
        reward;
    let Some(ch) = sess.char_rec.as_mut() else { return };
    let cid = ch.id;
    let _ = store.set_quest_state(cid, &quest_id, QuestState::Completed);
    for f in grants_flags {
        sess.flags.insert(f.clone());
        let _ = store.add_flag(cid, &f);
    }
    ch.exp = ch.exp.saturating_add(exp_awarded);
    ch.gold = ch.gold.saturating_add(gold_awarded);
    World::recalc_char_stats(ch, rates, sess.bless.map(|(_, b)| b).unwrap_or(0));
    let mut got_names = Vec::new();
    for key in reward_items {
        if let Some(tpl) = world.templates.items.get(&key) {
            let inst = ItemInstance::from_template(tpl);
            let nm = inst.name.clone();
            if let Some(slot) = World::find_free_bag_slot(ch) {
                ch.inventory[slot] = Some(inst);
                got_names.push(nm);
            } else if ch.citem.is_none() {
                ch.citem = Some(inst);
                got_names.push(nm);
            }
        }
    }
    let _ = store.save_character(ch);
    sess.enc.push_text(&format!("\u{00B0}c5{npc} says: \u{00B0}c0\"{text}\""));
    let mut reward_line =
        format!("\u{00B0}c2Quest complete! +{exp_awarded} EXP, +{gold_awarded} Gold");
    if !got_names.is_empty() {
        reward_line.push_str(&format!(", received {}", got_names.join(", ")));
    }
    reward_line.push('.');
    sess.enc.push_text(&reward_line);
    send_questlog(sess, store, quests);
}

fn transition_player_zone(
    sess: &mut ClientSession,
    zones: &mut ZoneManager,
    store: &SqliteStore,
    target_area: u16,
    tx: i32,
    ty: i32,
    msg: Option<&str>,
) {
    if let Err(e) = zones.ensure_zone(target_area) {
        sess.enc.push_text(&format!("\u{00B0}c3{e}"));
        return;
    }
    sess.close_container();
    sess.intent = PlayerIntent::Idle;
    sess.walk_to = None;
    sess.action = AC_IDLE;
    sess.duration = 1;
    sess.step = 0;
    if let Some(ch) = sess.char_rec.as_mut() {
        ch.area_id = target_area;
        ch.x = tx.clamp(1, 254);
        ch.y = ty.clamp(1, 254);
        if let Some(comp) = sess.companion.as_mut() {
            comp.area_id = ch.area_id;
            comp.x = ch.x + 1;
            comp.y = ch.y;
        }
        let _ = store.save_character(ch);
    }
    sess.vp.clear_cells(&mut sess.enc);
    if let Some(m) = msg {
        sess.enc.push_text(m);
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_command(
    sess: &mut ClientSession,
    text: &str,
    store: &SqliteStore,
    zones: &mut ZoneManager,
    rates: &mut WorldRates,
    quests: &mut QuestCatalog,
    quest_dir: &PathBuf,
    online_names: &[String],
    social: &mut Vec<SocialEvent>,
) -> Option<(String, String)> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(cmd) = trimmed.strip_prefix('/') {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        let verb = parts.first().copied().unwrap_or("").to_ascii_lowercase();
        let is_admin = sess.char_rec.as_ref().map(|c| c.is_admin).unwrap_or(false);
        let bless = sess.bless_bonus();
        let cur_area = sess.area_id();
        match verb.as_str() {
            "help" => {
                sess.enc.push_text("\u{00B0}c5Commands: \u{00B0}c0/rates, /quests, /prof, /brew, /enhance, /military, /clan, /mail, /teleport, /depot, /bank, /deposit, /withdraw, /companion, /tell, /shout, /ignore, /pos, /stats, /who");
                if is_admin {
                    sess.enc.push_text("\u{00B0}c5Admin: \u{00B0}c0/rates set|reset, /reloadquests, /zone <id> [x y], /tp <x> <y>, /heal, /givexp <n>, /givegold <n>, /giveitem <key>, /spawn <npc>, /backup, /shutdown");
                }
            }
            "military" | "mil" | "rank" => {
                if let Some(ch) = sess.char_rec.as_ref() {
                    sess.enc.push_text(&format!(
                        "\u{00B0}c5Military Rank:\u{00B0}c0 {} ({} pts, {}x rate, Mercenary +{:.0}%)",
                        military_rank_name(ch.mil_exp),
                        ch.mil_exp,
                        rates.military_multiplier,
                        ch.prof[P_MERCENARY] as f32 * 2.0
                    ));
                }
            }
            "clan" => {
                let sub = parts.get(1).copied().unwrap_or("info").to_ascii_lowercase();
                match sub.as_str() {
                    "create" if parts.len() >= 3 => {
                        let nm = parts[2..].join(" ");
                        if let Some(ch) = sess.char_rec.as_mut() {
                            match store.create_clan(ch.id, &nm) {
                                Ok(cid) => {
                                    ch.clan_id = cid;
                                    sess.enc.push_text(&format!(
                                        "\u{00B0}c2Founded clan '{nm}' (id={cid})!"
                                    ));
                                }
                                Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                            }
                        }
                    }
                    "join" if parts.len() >= 3 => {
                        let nm = parts[2..].join(" ");
                        if let Some(ch) = sess.char_rec.as_mut() {
                            match store.join_clan(ch.id, &nm) {
                                Ok(cid) => {
                                    ch.clan_id = cid;
                                    sess.enc.push_text(&format!("\u{00B0}c2Joined clan '{nm}'!"));
                                }
                                Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                            }
                        }
                    }
                    "leave" => {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            let _ = store.leave_clan(ch.id);
                            ch.clan_id = 0;
                            sess.enc.push_text("You have left your clan.");
                        }
                    }
                    "say" if parts.len() >= 3 => {
                        if let Some(ch) = sess.char_rec.as_ref() {
                            if ch.clan_id == 0 {
                                sess.enc.push_text("\u{00B0}c3You are not in a clan.");
                            } else {
                                social.push(SocialEvent::ClanSay {
                                    clan_id: ch.clan_id,
                                    speaker: ch.name.clone(),
                                    msg: parts[2..].join(" "),
                                });
                            }
                        }
                    }
                    _ => {
                        if let Some(ch) = sess.char_rec.as_ref() {
                            if ch.clan_id == 0 {
                                sess.enc.push_text("You are not in a clan. Use /clan create <name> or /clan join <name>.");
                            } else if let Ok(Some(info)) = store.get_clan_info(ch.clan_id as i64) {
                                let members: Vec<String> =
                                    info.members.iter().map(|(n, _)| n.clone()).collect();
                                sess.enc.push_text(&format!(
                                    "\u{00B0}c5Clan {} (id={}): \u{00B0}c0{}",
                                    info.name,
                                    info.id,
                                    members.join(", ")
                                ));
                            }
                        }
                    }
                }
            }
            "mail" => {
                let sub = parts.get(1).copied().unwrap_or("list").to_ascii_lowercase();
                match sub.as_str() {
                    "send" if parts.len() >= 4 => {
                        let to = parts[2];
                        let body = parts[3..].join(" ");
                        let from =
                            sess.char_rec.as_ref().map(|c| c.name.clone()).unwrap_or_default();
                        match store.send_mail(&from, to, &body) {
                            Ok(()) => sess.enc.push_text(&format!("\u{00B0}c2Sent mail to {to}.")),
                            Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                        }
                    }
                    "clear" => {
                        if let Some(ch) = sess.char_rec.as_ref() {
                            let n = store.clear_mail(&ch.name).unwrap_or(0);
                            sess.enc.push_text(&format!("Cleared {n} mail message(s)."));
                        }
                    }
                    _ => {
                        if let Some(ch) = sess.char_rec.as_ref() {
                            let inbox = store.list_mail(&ch.name).unwrap_or_default();
                            if inbox.is_empty() {
                                sess.enc
                                    .push_text("No mail. Send with /mail send <player> <message>.");
                            } else {
                                sess.enc.push_text(&format!("\u{00B0}c5Mail ({}):", inbox.len()));
                                for m in inbox.iter().take(10) {
                                    sess.enc
                                        .push_text(&format!("  From {}: {}", m.sender, m.content));
                                }
                            }
                        }
                    }
                }
            }
            "brew" => {
                let recipe = parts.get(1).copied().unwrap_or("");
                if let (Some(ch), Some(world)) = (sess.char_rec.as_mut(), zones.zone(cur_area)) {
                    match World::brew_potion(ch, recipe, &world.templates) {
                        Ok(msg) => {
                            let _ = store.save_character(ch);
                            sess.enc.push_text(&msg);
                        }
                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                    }
                }
            }
            "enhance" => {
                if let Some(ch) = sess.char_rec.as_mut() {
                    let mat_slot = ch.inventory.iter().enumerate().find_map(|(i, o)| {
                        o.as_ref().and_then(|it| (it.driver == 83 || it.driver == 61).then_some(i))
                    });
                    if let (Some(mslot), Some(mut target)) = (mat_slot, ch.citem.take()) {
                        let mat = ch.inventory[mslot].clone().unwrap();
                        let res = if mat.driver == 83 {
                            World::enhance_item_with_orb(&mut target, &mat)
                        } else {
                            World::enhance_item_with_metal(&mut target, &mat)
                        };
                        match res {
                            Ok(msg) => {
                                ch.citem = Some(target);
                                ch.inventory[mslot] = None;
                                World::recalc_char_stats(ch, rates, bless);
                                let _ = store.save_character(ch);
                                sess.enc.push_text(&msg);
                            }
                            Err(e) => {
                                ch.citem = Some(target);
                                sess.enc.push_text(&format!("\u{00B0}c3{e}"));
                            }
                        }
                    } else {
                        sess.enc.push_text("\u{00B0}c3Hold a piece of gear on your cursor and keep an orb or silver/gold in your bag.");
                    }
                }
            }
            "tell" | "msg" | "whisper" if parts.len() >= 3 => {
                let target = parts[1].to_string();
                let msg = parts[2..].join(" ");
                let from = sess.char_rec.as_ref().map(|c| c.name.clone()).unwrap_or_default();
                social.push(SocialEvent::Tell { from, to: target, msg });
            }
            "shout" | "yell" if parts.len() >= 2 => {
                let msg = parts[1..].join(" ");
                let speaker = sess.char_rec.as_ref().map(|c| c.name.clone()).unwrap_or_default();
                social.push(SocialEvent::Shout { speaker, msg });
            }
            "ignore" if parts.len() >= 2 => {
                let name = parts[1].to_ascii_lowercase();
                if sess.ignored.contains(&name) {
                    sess.ignored.remove(&name);
                    sess.enc.push_text(&format!("Unignored {}.", parts[1]));
                } else {
                    sess.ignored.insert(name);
                    sess.enc.push_text(&format!("Ignored {}.", parts[1]));
                }
            }
            "backup" => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else {
                    social.push(SocialEvent::BackupNow);
                    sess.enc.push_text("\u{00B0}c2SQLite backup requested.");
                }
            }
            "shutdown" => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else {
                    social.push(SocialEvent::ShutdownNow);
                    sess.enc.push_text("\u{00B0}c5Server shutting down gracefully...");
                }
            }
            "prof" => {
                if parts.len() >= 3 && parts[1].eq_ignore_ascii_case("train") {
                    if let Some(meta) = find_prof_by_name(parts[2]) {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            match World::learn_or_raise_prof(ch, meta.id, rates, bless) {
                                Ok(msg) => {
                                    let _ = store.save_character(ch);
                                    sess.enc.push_text(&msg);
                                }
                                Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                            }
                        }
                    } else {
                        sess.enc
                            .push_text(&format!("\u{00B0}c3Unknown profession '{}'.", parts[2]));
                    }
                } else if let Some(ch) = sess.char_rec.as_ref() {
                    sess.enc.push_text("\u{00B0}c5Professions (use /prof train <name>):");
                    let list: Vec<String> = PROF_TABLE
                        .iter()
                        .map(|p| format!("{} {}/{}", p.name, ch.prof[p.id], p.max_level))
                        .collect();
                    sess.enc.push_text(&format!("  {}", list.join("  ")));
                }
            }
            "pos" => {
                if let Some(ch) = sess.char_rec.as_ref() {
                    sess.enc
                        .push_text(&format!("Zone {} Position: ({}, {})", ch.area_id, ch.x, ch.y));
                }
            }
            "who" => {
                sess.enc.push_text(&format!(
                    "\u{00B0}c5Online ({}): \u{00B0}c0{}",
                    online_names.len(),
                    online_names.join(", ")
                ));
            }
            "stats" => {
                if let Some(ch) = sess.char_rec.as_ref() {
                    sess.enc.push_text(&format!(
                        "\u{00B0}c5{} \u{00B0}c0Lv.{}  HP {}/{}  MP {}/{}  End {}/{}  Gold {} (Bank {})  EXP {}/{}",
                        ch.name, ch.level, ch.hp, ch.max_hp, ch.mana, ch.max_mana, ch.endurance, ch.max_endurance, ch.gold, ch.bank_gold, ch.exp_used, ch.exp
                    ));
                }
            }
            "teleport" => {
                let mask = teleport_unlock_mask();
                sess.enc.push_teleport(&mask);
            }
            "zone" if parts.len() >= 2 => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let Ok(area_id) = parts[1].parse::<u16>() {
                    let (tx, ty) = if parts.len() >= 4 {
                        (
                            parts[2].parse::<i32>().unwrap_or(128),
                            parts[3].parse::<i32>().unwrap_or(128),
                        )
                    } else if let Some(node) = TELEPORT_NODES.iter().find(|n| n.area == area_id) {
                        (node.x, node.y)
                    } else {
                        (128, 128)
                    };
                    transition_player_zone(
                        sess,
                        zones,
                        store,
                        area_id,
                        tx,
                        ty,
                        Some(&format!("\u{00B0}c5Entered zone {area_id} at ({tx}, {ty}).")),
                    );
                }
            }
            "depot" => {
                if let Some(ch) = sess.char_rec.as_ref() {
                    sess.container = OpenContainer::Depot;
                    open_depot_window(&mut sess.enc, ch);
                    sess.enc.push_text("\u{00B0}c5Opened Your Depot (80 slots).");
                }
            }
            "bank" => {
                if let Some(ch) = sess.char_rec.as_ref() {
                    sess.enc.push_text(&format!(
                        "\u{00B0}c5Bank Balance:\u{00B0}c0 {} Gold (carrying {} Gold). Use /deposit <n|all> or /withdraw <n|all>.",
                        ch.bank_gold, ch.gold
                    ));
                }
            }
            "deposit" if parts.len() >= 2 => {
                if let Some(ch) = sess.char_rec.as_mut() {
                    let amt = if parts[1].eq_ignore_ascii_case("all") {
                        ch.gold
                    } else {
                        parts[1].parse::<u32>().unwrap_or(0).min(ch.gold)
                    };
                    if amt == 0 {
                        sess.enc.push_text("\u{00B0}c3Nothing to deposit.");
                    } else {
                        ch.gold -= amt;
                        ch.bank_gold = ch.bank_gold.saturating_add(amt);
                        let _ = store.save_character(ch);
                        sess.enc.push_text(&format!(
                            "\u{00B0}c2Deposited {amt} Gold. Bank balance: {} Gold.",
                            ch.bank_gold
                        ));
                    }
                }
            }
            "withdraw" if parts.len() >= 2 => {
                if let Some(ch) = sess.char_rec.as_mut() {
                    let amt = if parts[1].eq_ignore_ascii_case("all") {
                        ch.bank_gold
                    } else {
                        parts[1].parse::<u32>().unwrap_or(0).min(ch.bank_gold)
                    };
                    if amt == 0 {
                        sess.enc.push_text("\u{00B0}c3Nothing to withdraw.");
                    } else {
                        ch.bank_gold -= amt;
                        ch.gold = ch.gold.saturating_add(amt);
                        let _ = store.save_character(ch);
                        sess.enc.push_text(&format!(
                            "\u{00B0}c2Withdrew {amt} Gold. Bank balance: {} Gold.",
                            ch.bank_gold
                        ));
                    }
                }
            }
            "companion" => {
                let sub = parts.get(1).copied().unwrap_or("").to_ascii_lowercase();
                match sub.as_str() {
                    "warrior" | "knight" => {
                        if let Some(ch) = sess.char_rec.as_ref() {
                            let c =
                                CompanionState::summon(ch, sess.companion_cn, COMP_TYPE_WARRIOR);
                            sess.enc
                                .push_text(&format!("\u{00B0}c2Summoned {}.", c.display_name()));
                            sess.companion = Some(c);
                        }
                    }
                    "mage" => {
                        if let Some(ch) = sess.char_rec.as_ref() {
                            let c = CompanionState::summon(ch, sess.companion_cn, COMP_TYPE_MAGE);
                            sess.enc
                                .push_text(&format!("\u{00B0}c2Summoned {}.", c.display_name()));
                            sess.companion = Some(c);
                        }
                    }
                    "aggressive" => {
                        if let Some(c) = sess.companion.as_mut() {
                            c.stance = COMP_STANCE_AGGRESSIVE;
                            sess.enc.push_text("Companion stance: Aggressive.");
                        }
                    }
                    "defensive" => {
                        if let Some(c) = sess.companion.as_mut() {
                            c.stance = COMP_STANCE_DEFENSIVE;
                            sess.enc.push_text("Companion stance: Defensive.");
                        }
                    }
                    "passive" => {
                        if let Some(c) = sess.companion.as_mut() {
                            c.stance = COMP_STANCE_PASSIVE;
                            sess.enc.push_text("Companion stance: Passive.");
                        }
                    }
                    "dismiss" => {
                        sess.companion = None;
                        sess.vp.sync_companion(&mut sess.enc, CompanionState::dismissed_packet());
                        sess.enc.push_text("Companion dismissed.");
                    }
                    _ => {
                        sess.enc.push_text(
                            "Usage: /companion warrior|mage|aggressive|defensive|passive|dismiss",
                        );
                    }
                }
            }
            "tp" if parts.len() >= 3 => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let (Ok(tx), Ok(ty)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>())
                {
                    if (1..255).contains(&tx) && (1..255).contains(&ty) {
                        transition_player_zone(
                            sess,
                            zones,
                            store,
                            cur_area,
                            tx,
                            ty,
                            Some(&format!("\u{00B0}c5Teleported to ({tx}, {ty}).")),
                        );
                    }
                }
            }
            "heal" => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let Some(ch) = sess.char_rec.as_mut() {
                    ch.hp = ch.max_hp;
                    ch.mana = ch.max_mana;
                    ch.endurance = ch.max_endurance;
                    sess.enc.push_text("\u{00B0}c2Fully restored.");
                }
            }
            "spawn" if parts.len() >= 2 => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let (Some(ch), Some(world)) =
                    (sess.char_rec.as_ref(), zones.zone_mut(cur_area))
                {
                    if let Some(cn) = world.spawn_npc(parts[1], ch.x + 1, ch.y) {
                        sess.enc.push_text(&format!("\u{00B0}c2Spawned '{}' (cn={cn}).", parts[1]));
                    } else {
                        sess.enc
                            .push_text(&format!("\u{00B0}c3Unknown NPC template '{}'.", parts[1]));
                    }
                }
            }
            "giveitem" if parts.len() >= 2 => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let (Some(ch), Some(world)) =
                    (sess.char_rec.as_mut(), zones.zone(cur_area))
                {
                    if let Some(tpl) = world.templates.items.get(parts[1]) {
                        let inst = ItemInstance::from_template(tpl);
                        let name = inst.name.clone();
                        if let Some(slot) = World::find_free_bag_slot(ch) {
                            ch.inventory[slot] = Some(inst);
                            sess.enc.push_text(&format!("\u{00B0}c2Received {name}."));
                        } else if ch.citem.is_none() {
                            ch.citem = Some(inst);
                            sess.enc.push_text(&format!("\u{00B0}c2Received {name}."));
                        } else {
                            sess.enc.push_text("\u{00B0}c3Backpack is full.");
                        }
                    } else {
                        sess.enc
                            .push_text(&format!("\u{00B0}c3Unknown item template '{}'.", parts[1]));
                    }
                }
            }
            "rates" => {
                if parts.len() == 1 {
                    push_rates_summary(&mut sess.enc, rates);
                } else if parts[1].eq_ignore_ascii_case("reset") {
                    if !is_admin {
                        sess.enc.push_text(
                            "\u{00B0}c3Admin permission required to change world rates.",
                        );
                    } else {
                        *rates = WorldRates::default();
                        let _ = store.save_rates(rates);
                        if let Some(ch) = sess.char_rec.as_mut() {
                            World::recalc_char_stats(ch, rates, bless);
                        }
                        push_rates_summary(&mut sess.enc, rates);
                    }
                } else if parts[1].eq_ignore_ascii_case("set") && parts.len() >= 4 {
                    if !is_admin {
                        sess.enc.push_text(
                            "\u{00B0}c3Admin permission required to change world rates.",
                        );
                    } else {
                        match rates.set_field(parts[2], parts[3]) {
                            Ok(()) => {
                                let _ = store.save_rates(rates);
                                if let Some(ch) = sess.char_rec.as_mut() {
                                    World::recalc_char_stats(ch, rates, bless);
                                }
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
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else {
                    match QuestCatalog::load_dir(quest_dir) {
                        Ok(cat) => {
                            let n = cat.quests.len();
                            *quests = cat;
                            sess.enc.push_text(&format!(
                                "\u{00B0}c2Reloaded {n} TOML quest(s) from {}.",
                                quest_dir.display()
                            ));
                        }
                        Err(e) => {
                            sess.enc.push_text(&format!("\u{00B0}c3Quest reload failed: {e}"))
                        }
                    }
                }
            }
            "quests" => {
                let cid = sess.char_rec.as_ref().map(|c| c.id).unwrap_or(0);
                sess.enc.push_text("\u{00B0}c5Active / Available Quests:");
                for q in &quests.quests {
                    let (st, prog) =
                        store.get_quest_progress(cid, &q.id).unwrap_or((QuestState::NotStarted, 0));
                    let tag = match st {
                        QuestState::NotStarted => "New".to_string(),
                        QuestState::Active if q.target_kills > 0 => {
                            format!("Active {prog}/{}", q.target_kills)
                        }
                        QuestState::Active if q.turnin_item.is_some() => "Give Item".to_string(),
                        QuestState::Active => "Active".to_string(),
                        QuestState::Completed => "Done".to_string(),
                    };
                    sess.enc.push_text(&format!(
                        "  [{tag}] {} ({}) - {}",
                        q.title, q.npc, q.description
                    ));
                }
            }
            "givexp" if parts.len() >= 2 => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let (Ok(raw), Some(ch)) =
                    (parts[1].parse::<u32>(), sess.char_rec.as_mut())
                {
                    let gain = raw.saturating_mul(rates.exp_multiplier);
                    ch.exp = ch.exp.saturating_add(gain);
                    World::recalc_char_stats(ch, rates, bless);
                    let _ = store.save_character(ch);
                    sess.enc
                        .push_text(&format!("\u{00B0}c2+{gain} EXP ({}x)", rates.exp_multiplier));
                }
            }
            "givegold" if parts.len() >= 2 => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let (Ok(raw), Some(ch)) =
                    (parts[1].parse::<u32>(), sess.char_rec.as_mut())
                {
                    let gain = raw.saturating_mul(rates.gold_multiplier);
                    ch.gold = ch.gold.saturating_add(gain);
                    let _ = store.save_character(ch);
                    sess.enc
                        .push_text(&format!("\u{00B0}c2+{gain} Gold ({}x)", rates.gold_multiplier));
                }
            }
            _ => {
                sess.enc.push_text(&format!("Unknown command '/{verb}'. Try /help."));
            }
        }
        return None;
    }

    // Plain speech -> evaluate declarative TOML quests near each quest's own NPC + return broadcast.
    let (speaker, outcome) = {
        let ch = sess.char_rec.as_ref()?;
        let out = if let Some(w) = zones.zone(ch.area_id) {
            let cid = ch.id;
            quests.handle_speech(
                trimmed,
                ch.level,
                &sess.flags,
                rates,
                |npc_name| w.find_nearby_quest_npc(ch.x, ch.y, npc_name, 10),
                |qid| store.get_quest_progress(cid, qid).unwrap_or((QuestState::NotStarted, 0)),
            )
        } else {
            None
        };
        (ch.name.clone(), out)
    };
    if let Some(o) = outcome {
        match o {
            QuestOutcome::Started { quest_id, npc, text } => {
                let cid = sess.char_rec.as_ref().map(|c| c.id).unwrap_or(0);
                let _ = store.set_quest_progress(cid, &quest_id, QuestState::Active, 0);
                sess.enc.push_text(&format!("\u{00B0}c5{npc} says: \u{00B0}c0\"{text}\""));
                send_questlog(sess, store, quests);
            }
            QuestOutcome::Progress { npc, text } => {
                sess.enc.push_text(&format!("\u{00B0}c5{npc} says: \u{00B0}c0\"{text}\""));
            }
            QuestOutcome::Completed {
                quest_id,
                npc,
                text,
                exp_awarded,
                gold_awarded,
                grants_flags,
                reward_items,
            } => {
                let area_id = sess.area_id();
                if let Some(world) = zones.zone(area_id) {
                    complete_quest_rewards(
                        sess,
                        store,
                        quests,
                        rates,
                        world,
                        QuestReward {
                            quest_id,
                            npc,
                            text,
                            exp_awarded,
                            gold_awarded,
                            grants_flags,
                            reward_items,
                        },
                    );
                }
            }
            QuestOutcome::AlreadyDone { npc, text } => {
                sess.enc.push_text(&format!("\u{00B0}c5{npc} says: \u{00B0}c0\"{text}\""));
            }
        }
    }
    Some((speaker, trimmed.to_string()))
}

#[allow(clippy::too_many_arguments)]
fn consume_client_commands(
    sess: &mut ClientSession,
    store: &SqliteStore,
    zones: &mut ZoneManager,
    rates: &mut WorldRates,
    quests: &mut QuestCatalog,
    quest_dir: &PathBuf,
    tick: u32,
    online_names: &[String],
    broadcasts: &mut Vec<(String, String)>,
    social: &mut Vec<SocialEvent>,
) {
    loop {
        if sess.inbuf.is_empty() {
            break;
        }
        let op = sess.inbuf[0];
        let needed = match op {
            CL_NOP | CL_MAGICSHIELD | CL_FLASH | CL_WARCRY | CL_FREEZE | CL_PULSE | CL_STOP
            | CL_DROP_GOLD | CL_JUNK_ITEM | CL_GETQUESTLOG => 1,
            CL_SWAP | CL_CONTAINER | CL_CONTAINER_FAST | CL_LOOK_CONTAINER | CL_USE_INV
            | CL_FASTSELL | CL_LOOK_INV | CL_SPEED | CL_FIGHTMODE | CL_REOPENQUEST => 2,
            CL_KILL | CL_BLESS | CL_HEAL | CL_RAISE | CL_LOOK_CHAR | CL_GIVE | CL_TELEPORT => 3,
            CL_MOVE | CL_TAKE | CL_DROP | CL_USE | CL_LOOK_MAP | CL_LOOK_ITEM | CL_FIREBALL
            | CL_BALL | CL_TAKE_GOLD | CL_TICKER | CL_PING => 5,
            CL_TEXT | CL_LOG => {
                if sess.inbuf.len() < 2 {
                    break;
                }
                2 + sess.inbuf[1] as usize
            }
            CL_CLIENTINFO => 1 + CLIENT_INFO_SIZE,
            _ => {
                sess.inbuf.clear();
                break;
            }
        };
        if sess.inbuf.len() < needed {
            break;
        }
        let pkt: Vec<u8> = sess.inbuf.drain(..needed).collect();
        if op != CL_TICKER {
            sess.last_cmd_tick = tick;
        }

        let bless_bonus = sess.bless_bonus();
        let cur_area = sess.area_id();
        let sess_cn = sess.cn;
        match op {
            CL_MOVE => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                sess.intent = PlayerIntent::MoveTo(x, y);
            }
            CL_STOP => {
                sess.intent = PlayerIntent::Idle;
                sess.close_container();
            }
            CL_TAKE => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                sess.intent = PlayerIntent::TakeItem(x, y);
            }
            CL_DROP => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                sess.intent = PlayerIntent::DropItem(x, y);
            }
            CL_USE => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                sess.intent = PlayerIntent::UseItem(x, y);
            }
            CL_KILL => {
                let cn = u16::from_le_bytes([pkt[1], pkt[2]]);
                sess.intent = PlayerIntent::AttackNpc(cn);
            }
            CL_GIVE => {
                let cn = u16::from_le_bytes([pkt[1], pkt[2]]);
                let has_citem = sess.char_rec.as_ref().and_then(|c| c.citem.as_ref()).is_some();
                if has_citem && (PLAYER_CN_BASE..COMP_CN_BASE).contains(&cn) && cn != sess_cn {
                    social.push(SocialEvent::GivePlayer { from_cn: sess_cn, target_cn: cn });
                } else if has_citem {
                    sess.intent = PlayerIntent::GiveNpc(cn);
                } else if zones
                    .zone(cur_area)
                    .and_then(|w| w.npc_by_cn(cn))
                    .map(|n| n.is_merchant)
                    .unwrap_or(false)
                {
                    sess.intent = PlayerIntent::OpenMerchant(cn);
                }
            }
            CL_SWAP => {
                let slot = pkt[1] as usize;
                if let Some(ch) = sess.char_rec.as_mut() {
                    if let Err(e) = World::swap_item(ch, slot, rates, bless_bonus) {
                        sess.enc.push_text(&format!("\u{00B0}c3{e}"));
                    }
                }
            }
            CL_USE_INV => {
                let slot = pkt[1] as usize;
                if let (Some(ch), Some(world)) = (sess.char_rec.as_mut(), zones.zone(cur_area)) {
                    match World::use_inventory_item(ch, slot, &world.templates) {
                        Ok((msg, teleported)) => {
                            sess.enc.push_text(&msg);
                            if teleported {
                                transition_player_zone(
                                    sess, zones, store, 1, SPAWN_X, SPAWN_Y, None,
                                );
                            }
                        }
                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                    }
                }
            }
            CL_JUNK_ITEM => {
                if let Some(ch) = sess.char_rec.as_mut() {
                    if let Some(it) = ch.citem.clone() {
                        if (it.flags & IF_QUEST) != 0 {
                            sess.enc.push_text("\u{00B0}c3Cannot junk a quest item.");
                        } else {
                            ch.citem = None;
                            sess.enc.push_text(&format!("Destroyed {}.", it.name));
                        }
                    }
                }
            }
            CL_RAISE => {
                let vn = u16::from_le_bytes([pkt[1], pkt[2]]) as usize;
                if let Some(ch) = sess.char_rec.as_mut() {
                    match World::raise_skill(ch, vn, rates, bless_bonus) {
                        Ok(msg) => sess.enc.push_text(&msg),
                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                    }
                }
            }
            CL_SPEED => {
                let mode = pkt[1].min(2);
                if let Some(ch) = sess.char_rec.as_mut() {
                    ch.speed_mode = mode;
                    sess.enc.push_modes(ch.speed_mode, ch.fight_mode);
                }
            }
            CL_FIGHTMODE => {
                let mode = pkt[1].min(2);
                if let Some(ch) = sess.char_rec.as_mut() {
                    ch.fight_mode = mode;
                    sess.enc.push_modes(ch.speed_mode, ch.fight_mode);
                }
            }
            CL_TELEPORT => {
                let nr = pkt[1] as usize;
                if let Some(node) = TELEPORT_NODES.get(nr) {
                    if node.area > 0 {
                        transition_player_zone(
                            sess,
                            zones,
                            store,
                            node.area,
                            node.x,
                            node.y,
                            Some(&format!("\u{00B0}c5Arrived in {}.", node.name)),
                        );
                    }
                }
            }
            CL_CONTAINER | CL_CONTAINER_FAST => {
                let slot = pkt[1] as usize;
                match sess.container {
                    OpenContainer::Depot => {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            if op == CL_CONTAINER_FAST {
                                match World::depot_fast_move(ch, slot) {
                                    Ok(m) => sess.enc.push_text(&m),
                                    Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                                }
                            } else if let Err(e) = World::depot_swap(ch, slot) {
                                sess.enc.push_text(&format!("\u{00B0}c3{e}"));
                            }
                            open_depot_window(&mut sess.enc, ch);
                            let _ = store.save_character(ch);
                        }
                    }
                    OpenContainer::Merchant(mcn) => {
                        if let (Some(ch), Some(world)) =
                            (sess.char_rec.as_mut(), zones.zone(cur_area))
                        {
                            if let Some(npc) = world.npc_by_cn(mcn) {
                                if let Some(ware) = npc.wares.get(slot).cloned() {
                                    let price = World::shop_buy_price(
                                        &ware,
                                        ch.eff_values[astonia_proto::V_BARTER],
                                        ch.prof[P_TRADER],
                                    );
                                    if ch.gold < price {
                                        sess.enc.push_text(&format!(
                                            "\u{00B0}c3You need {price} gold to buy {}.",
                                            ware.name
                                        ));
                                    } else if op == CL_CONTAINER_FAST {
                                        if let Some(bag_slot) = World::find_free_bag_slot(ch) {
                                            ch.gold -= price;
                                            let name = ware.name.clone();
                                            ch.inventory[bag_slot] = Some(ware);
                                            sess.enc.push_text(&format!(
                                                "\u{00B0}c2Bought {name} for {price} gold."
                                            ));
                                        } else {
                                            sess.enc.push_text("\u{00B0}c3Your backpack is full.");
                                        }
                                    } else if ch.citem.is_none() {
                                        ch.gold -= price;
                                        let name = ware.name.clone();
                                        ch.citem = Some(ware);
                                        sess.enc.push_text(&format!(
                                            "\u{00B0}c2Bought {name} for {price} gold."
                                        ));
                                    } else {
                                        sess.enc.push_text(
                                            "\u{00B0}c3Empty your cursor before buying.",
                                        );
                                    }
                                }
                            }
                        }
                    }
                    OpenContainer::None => {}
                }
            }
            CL_FASTSELL => {
                let slot = pkt[1] as usize;
                if matches!(sess.container, OpenContainer::Merchant(_)) {
                    if let Some(ch) = sess.char_rec.as_mut() {
                        if let Some(item) = ch.inventory.get(slot).and_then(|o| o.clone()) {
                            if (item.flags & IF_QUEST) != 0 {
                                sess.enc.push_text("\u{00B0}c3You cannot sell a quest item.");
                            } else if item.value == 0 {
                                sess.enc.push_text("\u{00B0}c3That item has no resale value.");
                            } else {
                                let price = World::shop_sell_price(
                                    &item,
                                    ch.eff_values[astonia_proto::V_BARTER],
                                    ch.prof[P_TRADER],
                                );
                                ch.inventory[slot] = None;
                                ch.gold = ch.gold.saturating_add(price);
                                sess.enc.push_text(&format!(
                                    "\u{00B0}c2Sold {} for {price} gold.",
                                    item.name
                                ));
                            }
                        }
                    }
                }
            }
            CL_HEAL | CL_BLESS | CL_MAGICSHIELD | CL_FIREBALL | CL_BALL | CL_FLASH | CL_FREEZE
            | CL_WARCRY | CL_PULSE => {
                let spell = match op {
                    CL_HEAL => SpellCast::Heal,
                    CL_BLESS => SpellCast::Bless,
                    CL_MAGICSHIELD => SpellCast::MagicShield,
                    CL_FIREBALL => {
                        let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                        let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                        let target_cn = (x == 0 && y > 0).then_some(y as u16);
                        let (px, py) = sess.char_rec.as_ref().map(|c| (c.x, c.y)).unwrap_or((0, 0));
                        if target_cn == Some(sess_cn) || (x == px && y == py) {
                            SpellCast::FireRing
                        } else {
                            SpellCast::Fireball { x, y, target_cn }
                        }
                    }
                    CL_BALL => {
                        let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                        let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                        let target_cn = (x == 0 && y > 0).then_some(y as u16);
                        SpellCast::Ball { x, y, target_cn }
                    }
                    CL_FLASH => SpellCast::Flash,
                    CL_FREEZE => SpellCast::Freeze,
                    CL_WARCRY => SpellCast::Warcry,
                    _ => SpellCast::Pulse,
                };
                let spell_kills = if let (Some(ch), Some(world)) =
                    (sess.char_rec.as_mut(), zones.zone_mut(cur_area))
                {
                    let (msgs, anim, ks) =
                        world.cast_spell(ch, sess_cn, spell, rates, tick, &mut sess.bless);
                    for m in msgs {
                        sess.enc.push_text(&m);
                    }
                    if anim != AC_IDLE {
                        let d = ticks_from_legacy(10);
                        sess.action = anim;
                        sess.duration = d as u8;
                        sess.step = 0;
                        sess.walk_to = None;
                    }
                    ks
                } else {
                    Vec::new()
                };
                record_npc_kills(sess, store, quests, rates, &spell_kills);
            }
            CL_LOOK_INV => {
                let slot = pkt[1] as usize;
                if let Some(ch) = sess.char_rec.as_ref() {
                    if let Some(item) = ch.inventory.get(slot).and_then(|o| o.as_ref()) {
                        for line in format_item_look(item, &ch.base_values, ch.is_admin) {
                            sess.enc.push_text(&line);
                        }
                    }
                }
            }
            CL_LOOK_CONTAINER => {
                let slot = pkt[1] as usize;
                match sess.container {
                    OpenContainer::Depot => {
                        if let Some(ch) = sess.char_rec.as_ref() {
                            if let Some(item) = ch.depot.get(slot).and_then(|o| o.as_ref()) {
                                for line in format_item_look(item, &ch.base_values, ch.is_admin) {
                                    sess.enc.push_text(&line);
                                }
                            }
                        }
                    }
                    OpenContainer::Merchant(mcn) => {
                        if let (Some(ch), Some(world)) =
                            (sess.char_rec.as_ref(), zones.zone(cur_area))
                        {
                            if let Some(ware) = world.npc_by_cn(mcn).and_then(|n| n.wares.get(slot))
                            {
                                for line in format_item_look(ware, &ch.base_values, ch.is_admin) {
                                    sess.enc.push_text(&line);
                                }
                            }
                        }
                    }
                    OpenContainer::None => {}
                }
            }
            CL_LOOK_ITEM => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                if let (Some(ch), Some(world)) = (sess.char_rec.as_ref(), zones.zone(cur_area)) {
                    if let Some(wi) = world.items.get(&(x, y)) {
                        for line in format_item_look(&wi.item, &ch.base_values, ch.is_admin) {
                            sess.enc.push_text(&line);
                        }
                    }
                }
            }
            CL_LOOK_CHAR => {
                let cn = u16::from_le_bytes([pkt[1], pkt[2]]);
                if (PLAYER_CN_BASE..COMP_CN_BASE).contains(&cn) {
                    social.push(SocialEvent::InspectPlayer { viewer_cn: sess_cn, target_cn: cn });
                } else if let Some(npc) =
                    zones.zone(cur_area).and_then(|w| w.npc_by_cn(cn)).cloned()
                {
                    sess.enc.push_text(&format!("\u{00B0}c5{} (Lv.{}):", npc.name, npc.level));
                    if !npc.description.is_empty() {
                        sess.enc.push_text(&npc.description);
                    }
                    if npc.is_merchant {
                        sess.intent = PlayerIntent::OpenMerchant(cn);
                    }
                }
            }
            CL_LOOK_MAP => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                if let Some(wi) = zones.zone(cur_area).and_then(|w| w.items.get(&(x, y))) {
                    sess.enc.push_text(&format!("{}: {}", wi.item.name, wi.item.description));
                }
            }
            CL_TEXT => {
                let text = read_cstr(&pkt[2..]);
                if let Some(msg) = handle_command(
                    sess,
                    &text,
                    store,
                    zones,
                    rates,
                    quests,
                    quest_dir,
                    online_names,
                    social,
                ) {
                    broadcasts.push(msg);
                }
            }
            CL_PING => {
                let ts = u32::from_le_bytes([pkt[1], pkt[2], pkt[3], pkt[4]]);
                sess.enc.push_ping(ts);
            }
            CL_GETQUESTLOG => {
                send_questlog(sess, store, quests);
            }
            CL_REOPENQUEST => {
                let slot = pkt[1] as usize;
                let cid = sess.char_rec.as_ref().map(|c| c.id).unwrap_or(0);
                if let Some(qid) = quests.quest_id_by_slot(slot).map(str::to_string) {
                    let _ = store.set_quest_state(cid, &qid, QuestState::NotStarted);
                    sess.enc.push_text("\u{00B0}c5Quest reopened.");
                }
                send_questlog(sess, store, quests);
            }
            _ => {}
        }
    }
}

fn step_player_intent(
    sess: &mut ClientSession,
    zones: &mut ZoneManager,
    store: &SqliteStore,
    quests: &QuestCatalog,
    rates: &WorldRates,
    tick: u32,
) {
    if let Some((until, _)) = sess.bless {
        if tick >= until {
            sess.bless = None;
            if let Some(ch) = sess.char_rec.as_mut() {
                World::recalc_char_stats(ch, rates, 0);
                sess.enc.push_text("Your Bless has worn off.");
            }
        }
    }

    let cur_area = sess.area_id();
    if let (OpenContainer::Merchant(mcn), Some(ch)) = (sess.container, sess.char_rec.as_ref()) {
        let too_far = zones
            .zone(cur_area)
            .and_then(|w| w.npc_by_cn(mcn))
            .map(|n| (n.x - ch.x).abs().max((n.y - ch.y).abs()) > 4)
            .unwrap_or(true);
        if too_far {
            sess.close_container();
        }
    }

    if sess.combat_cooldown > 0 {
        sess.combat_cooldown -= 1;
    }

    let mut pending_tp: Option<(u16, i32, i32, String)> = None;
    let mut pending_kills: Vec<(String, String)> = Vec::new();
    let mut pending_turnin: Option<QuestOutcome> = None;
    let mut pending_shrine_refresh = false;

    // Advance active animation/walk step first (true Astonia `act_walk` step-then-move).
    if sess.action != AC_IDLE {
        sess.step = sess.step.saturating_add(1);
        if sess.step < sess.duration {
            return;
        }
        if let Some((nx, ny)) = sess.walk_to.take() {
            if let (Some(ch), Some(world)) = (sess.char_rec.as_mut(), zones.zone_mut(cur_area)) {
                ch.x = nx;
                ch.y = ny;
                if let Some(step_out) = world.trigger_step_action(ch.x, ch.y, tick) {
                    match step_out {
                        StepActionOutcome::Message(msg) => {
                            sess.enc.push_text(&format!("\u{00B0}c5{msg}"));
                        }
                        StepActionOutcome::Teleport { area, x, y } => {
                            let target_area = if area == 0 { ch.area_id } else { area };
                            pending_tp = Some((
                                target_area,
                                x,
                                y,
                                "\u{00B0}c5You step through the passage.".into(),
                            ));
                        }
                    }
                }
            }
        }
        sess.action = AC_IDLE;
        sess.duration = 1;
        sess.step = 0;
    }

    let intent = sess.intent;

    if pending_tp.is_none() {
        let Some(ch) = sess.char_rec.as_mut() else { return };
        let Some(world) = zones.zone_mut(cur_area) else { return };

        let (goal, stop_dist): ((i32, i32), i32) = match intent {
            PlayerIntent::Idle => {
                if tick.wrapping_sub(sess.last_cmd_tick) >= 4 * TICKS
                    && tick.wrapping_sub(sess.last_regen_tick) >= TICKS
                {
                    world.passive_regen(ch);
                    sess.last_regen_tick = tick;
                }
                return;
            }
            PlayerIntent::MoveTo(x, y) => ((x, y), 0),
            PlayerIntent::TakeItem(x, y)
            | PlayerIntent::UseItem(x, y)
            | PlayerIntent::DropItem(x, y) => ((x, y), 1),
            PlayerIntent::AttackNpc(cn)
            | PlayerIntent::OpenMerchant(cn)
            | PlayerIntent::GiveNpc(cn) => {
                let Some(npc) = world.npc_by_cn(cn).filter(|n| n.is_alive()) else {
                    sess.intent = PlayerIntent::Idle;
                    return;
                };
                ((npc.x, npc.y), 1)
            }
        };

        let dist = (goal.0 - ch.x).abs().max((goal.1 - ch.y).abs());
        if dist <= stop_dist {
            match intent {
                PlayerIntent::MoveTo(_, _) => {
                    sess.intent = PlayerIntent::Idle;
                }
                PlayerIntent::TakeItem(x, y) => {
                    match world.player_take_item(ch, x, y) {
                        Ok(m) => sess.enc.push_text(&m),
                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                    }
                    sess.intent = PlayerIntent::Idle;
                }
                PlayerIntent::DropItem(x, y) => {
                    match world.player_drop_item(ch, x, y, tick) {
                        Ok(m) => sess.enc.push_text(&m),
                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                    }
                    sess.intent = PlayerIntent::Idle;
                }
                PlayerIntent::UseItem(x, y) => {
                    match world.use_world_item(ch, x, y, rates, tick) {
                        WorldUseOutcome::None => {}
                        WorldUseOutcome::Messages(msgs) => {
                            for m in msgs {
                                sess.enc.push_text(&m);
                            }
                        }
                        WorldUseOutcome::Teleport { area, x, y, msg } => {
                            pending_tp = Some((area, x, y, msg));
                        }
                        WorldUseOutcome::OpenTeleportMap => {
                            let mask = teleport_unlock_mask();
                            sess.enc.push_teleport(&mask);
                        }
                        WorldUseOutcome::OpenDepot => {
                            sess.container = OpenContainer::Depot;
                            open_depot_window(&mut sess.enc, ch);
                        }
                        WorldUseOutcome::ShrineUsed(msg) => {
                            sess.enc.push_text(&msg);
                            let _ = store.save_character(ch);
                            pending_shrine_refresh = true;
                        }
                    }
                    let d = ticks_from_legacy(6);
                    sess.action = World::npc_action_anim(true);
                    sess.duration = d as u8;
                    sess.step = 0;
                    sess.walk_to = None;
                    sess.intent = PlayerIntent::Idle;
                }
                PlayerIntent::AttackNpc(cn) => {
                    if sess.combat_cooldown == 0 {
                        let (msgs, anim, killed) =
                            world.player_melee_attack(ch, cn, &mut sess.rage, rates, tick);
                        for m in msgs {
                            sess.enc.push_text(&m);
                        }
                        pending_kills.extend(killed);
                        let d = ticks_from_legacy(10);
                        sess.action = anim;
                        sess.duration = d as u8;
                        sess.step = 0;
                        sess.walk_to = None;
                        sess.combat_cooldown = ticks_from_legacy(16);
                    }
                }
                PlayerIntent::GiveNpc(cn) => {
                    if let (Some(npc), Some(item)) = (world.npc_by_cn(cn), ch.citem.clone()) {
                        let cid = ch.id;
                        if let Some(o) = quests.handle_item_turnin(&npc.name, &item, rates, |qid| {
                            store.get_quest_state(cid, qid).unwrap_or(QuestState::NotStarted)
                        }) {
                            ch.citem = None;
                            pending_turnin = Some(o);
                        } else {
                            sess.enc.push_text(&format!(
                                "{} doesn't seem to want {}.",
                                npc.name, item.name
                            ));
                        }
                    }
                    sess.intent = PlayerIntent::Idle;
                }
                PlayerIntent::OpenMerchant(cn) => {
                    if let Some(npc) = world.npc_by_cn(cn) {
                        if npc.is_merchant {
                            sess.container = OpenContainer::Merchant(cn);
                            open_merchant_store(&mut sess.enc, npc, ch);
                        }
                    }
                    sess.intent = PlayerIntent::Idle;
                }
                PlayerIntent::Idle => {}
            }
        } else {
            let next_step = world.map.find_next_step((ch.x, ch.y), goal, stop_dist, 400, |x, y| {
                if let Some(wi) = world.items.get(&(x, y)) {
                    if (wi.item.flags & astonia_proto::IF_MOVEBLOCK) != 0 && !wi.is_door_open {
                        return true;
                    }
                }
                if let Some(&idx) = world.npc_pos.get(&(x, y)) {
                    if world.npcs[idx].is_alive() {
                        return true;
                    }
                }
                false
            });
            if let Some((nx, ny)) = next_step {
                let dx = nx - ch.x;
                let dy = ny - ch.y;
                ch.dir = dir_from_delta(dx, dy);
                let bonus_ticks = (rates.player_speed_bonus / 60).min(8);
                let speed_mode_bonus = if ch.speed_mode == 1 && ch.endurance > 0 {
                    ch.endurance = (ch.endurance - 1).max(0);
                    2
                } else {
                    0
                };
                let dur = ticks_from_legacy(6)
                    .saturating_sub(bonus_ticks)
                    .saturating_sub(speed_mode_bonus)
                    .clamp(6, 20);
                // Begin AC_WALK from the current tile; ch.x/ch.y commit when step reaches dur.
                sess.walk_to = Some((nx, ny));
                sess.action = AC_WALK;
                sess.duration = dur as u8;
                sess.step = 0;
            } else {
                sess.intent = PlayerIntent::Idle;
            }
        }
    }

    if let Some((area, tx, ty, msg)) = pending_tp {
        transition_player_zone(sess, zones, store, area, tx, ty, Some(&msg));
    }
    if pending_shrine_refresh {
        send_questlog(sess, store, quests);
    }
    record_npc_kills(sess, store, quests, rates, &pending_kills);
    if let Some(QuestOutcome::Completed {
        quest_id,
        npc,
        text,
        exp_awarded,
        gold_awarded,
        grants_flags,
        reward_items,
    }) = pending_turnin
    {
        if let Some(world) = zones.zone(cur_area) {
            complete_quest_rewards(
                sess,
                store,
                quests,
                rates,
                world,
                QuestReward {
                    quest_id,
                    npc,
                    text,
                    exp_awarded,
                    gold_awarded,
                    grants_flags,
                    reward_items,
                },
            );
        }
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
    println!("Listening on 0.0.0.0:{} ({} Hz)", cfg.port, TICKS);

    let mut sessions: Vec<ClientSession> = Vec::new();
    let mut next_cn = PLAYER_CN_BASE;
    let mut next_comp_cn = COMP_CN_BASE;
    let mut tick: u32 = 0;
    let mut last_backup = Instant::now();
    let tick_dur = Duration::from_secs_f64(1.0 / TICKS as f64);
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
                        sess.enc.push_tickrate(TICKS as u8);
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
                            let mut rem = ev.dmg;
                            if ch.lifeshield > 0 {
                                let absorb = ch.lifeshield.min(rem);
                                ch.lifeshield -= absorb;
                                rem -= absorb;
                            }
                            if rem > 0 {
                                ch.hp = (ch.hp - rem).max(0);
                            }
                            sess.enc.push_text(&format!(
                                "\u{00B0}c3{} hits you for {} damage.",
                                ev.npc_name, ev.dmg
                            ));
                            if ch.hp <= 0 {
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
                                if ch.hp <= 0 {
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
                    hp_pct: ((c.hp * 255) / c.max_hp.max(1)).clamp(0, 255) as u8,
                    mana_pct: ((c.mana * 255) / c.max_mana.max(1)).clamp(0, 255) as u8,
                    shield_pct: if c.lifeshield > 0 { 255 } else { 0 },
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
