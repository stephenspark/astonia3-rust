//! Connected client session state, quest rewards, military ranks, and zone transitions.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{self, Write};
use std::net::{IpAddr, TcpStream};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::companion::CompanionState;
use crate::db::{CharacterRecord, QuestState, SqliteStore, Store};
use crate::items::ItemInstance;
use crate::quests::QuestCatalog;
use crate::wire::{ClientViewport, FrameEncoder, SFX_CHIME, SFX_TELEPORT};
use crate::world::{PlayerIntent, World};
use crate::zones::ZoneManager;
use astonia_proto::crypto::{EncryptedChannel, HANDSHAKE_LEN, HandshakeState};
use astonia_proto::{
    AC_IDLE, ACCT_RESP_MAGIC, MAX_PASSWORD, MAX_USERNAME, P_MERCENARY, PAC_IDLE, WorldRates,
    read_cstr,
};
pub(crate) const LOGIN_PKT_LEN: usize = MAX_USERNAME + MAX_PASSWORD + 4 + 12; // 72 bytes
pub(crate) const PLAYER_CN_BASE: u16 = 100;
pub(crate) const COMP_CN_BASE: u16 = 300;
pub(crate) const VIEW_RADIUS: i32 = 44;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenContainer {
    None,
    Merchant(u16),
    Depot,
}

pub(crate) enum SocialEvent {
    Shout {
        speaker: String,
        msg: String,
    },
    Tell {
        from: String,
        to: String,
        msg: String,
    },
    ClanSay {
        clan_id: i64,
        speaker: String,
        msg: String,
    },
    InspectPlayer {
        viewer_cn: u16,
        target_cn: u16,
    },
    GivePlayer {
        from_cn: u16,
        target_cn: u16,
    },
    HealPlayer {
        caster_cn: u16,
        target_cn: u16,
        heal_power: i32,
    },
    BlessPlayer {
        caster_cn: u16,
        target_cn: u16,
        bonus: i16,
        dur_secs: u32,
    },
    PartyInvite {
        from_cn: u16,
        target_name: String,
    },
    PartyAccept {
        member_cn: u16,
    },
    PartyLeave {
        member_cn: u16,
    },
    PartyKick {
        leader_cn: u16,
        target_name: String,
    },
    PartySay {
        sender_cn: u16,
        msg: String,
    },
    PartyStatus {
        viewer_cn: u16,
    },
    PartyKillShare {
        killer_cn: u16,
        area_id: u16,
        x: i32,
        y: i32,
        kills: Vec<(String, String)>,
        bonus_exp: u32,
    },
    PayGold {
        from_cn: u16,
        target_name: String,
        amount: u32,
    },
    DuelInvite {
        from_cn: u16,
        target_name: String,
    },
    DuelAccept {
        accepter_cn: u16,
    },
    DuelForfeit {
        player_cn: u16,
    },
    DuelStrike {
        attacker_cn: u16,
        target_cn: u16,
        raw_dmg: i32,
    },
    ClanKicked {
        char_id: i64,
    },
    ClanJewelUpdated {
        clan_id: i64,
        jewels: i16,
    },
    RatesChanged,
    TimeChanged(u32),
    BackupNow,
    ShutdownNow,
}

pub(crate) fn military_rank_name(mil_exp: u32) -> &'static str {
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

static WORLD_TIME_OVERRIDE: AtomicU32 = AtomicU32::new(0);

pub(crate) fn unix_now_u32() -> u32 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0)
}

/// Set (`Some(ts)`) or clear (`None`) the server-wide QA/admin time-of-day override.
pub(crate) fn set_world_time_override(override_ts: Option<u32>) {
    WORLD_TIME_OVERRIDE.store(override_ts.unwrap_or(0), Ordering::Relaxed);
}

/// Returns the effective world timestamp (`unix_now_u32()` unless overridden via `/time`).
pub(crate) fn effective_world_time_u32() -> u32 {
    let ov = WORLD_TIME_OVERRIDE.load(Ordering::Relaxed);
    if ov != 0 { ov } else { unix_now_u32() }
}

/// Maximum queued outbound ciphertext bytes per session before dropping a stalled peer.
const MAX_OUTBOUND_BUF: usize = 2 * 1024 * 1024;
/// Maximum number of recently sold items retained per session for merchant buyback.
pub(crate) const MAX_BUYBACK_ITEMS: usize = 20;

pub(crate) enum SessionTransport {
    Handshaking { state: Option<HandshakeState>, buf: Vec<u8> },
    Encrypted(EncryptedChannel),
}

pub(crate) struct ClientSession {
    pub(crate) stream: TcpStream,
    pub(crate) peer_ip: IpAddr,
    pub(crate) connected_at: Instant,
    pub(crate) transport: SessionTransport,
    pub(crate) enc: FrameEncoder,
    pub(crate) vp: ClientViewport,
    pub(crate) inbuf: Vec<u8>,
    pub(crate) outbound: Vec<u8>,
    pub(crate) outbound_off: usize,
    pub(crate) tx_wire_scratch: Vec<u8>,
    pub(crate) tx_frame_scratch: Vec<u8>,
    pub(crate) auth_pending: bool,
    pub(crate) pending_close: bool,
    pub(crate) logged_in: bool,
    pub(crate) char_rec: Option<CharacterRecord>,
    pub(crate) cn: u16,
    pub(crate) companion_cn: u16,
    pub(crate) companion: Option<CompanionState>,
    pub(crate) flags: HashSet<String>,
    pub(crate) quest_progress: HashMap<String, (QuestState, u32)>,
    pub(crate) cached_path: VecDeque<(i32, i32)>,
    pub(crate) cached_path_goal: Option<(i32, i32, i32)>,
    pub(crate) intent: PlayerIntent,
    pub(crate) action: u8,
    pub(crate) duration: u8,
    pub(crate) step: u8,
    pub(crate) walk_to: Option<(i32, i32)>,
    pub(crate) combat_cooldown: u32,
    pub(crate) last_cmd_tick: u32,
    pub(crate) last_regen_tick: u32,
    pub(crate) last_save_tick: u32,
    pub(crate) bless: Option<(u32, i16)>,
    pub(crate) potion_buff: Option<(u32, i16)>,
    pub(crate) clan_bonus: i16,
    pub(crate) poison: Option<(u32, u32, i32)>,
    pub(crate) burn: Option<(u32, u32, i32)>,
    pub(crate) frozen_until_tick: u32,
    pub(crate) underwater_until_tick: u32,
    pub(crate) auto_loot: u8,
    pub(crate) buyback: VecDeque<(ItemInstance, u32)>,
    pub(crate) party_leader: Option<u16>,
    pub(crate) party_invite_from: Option<u16>,
    pub(crate) duel_invite_from: Option<u16>,
    pub(crate) duel_opponent: Option<u16>,
    pub(crate) rage: i32,
    pub(crate) sent_rage: i32,
    pub(crate) sent_act: (u16, u16, u16),
    pub(crate) container: OpenContainer,
    pub(crate) teleporter_open: bool,
    pub(crate) ignored: HashSet<String>,
    pub(crate) greeted: bool,
    pub(crate) qa_commands: bool,
    pub(crate) c1: u16,
    pub(crate) c2: u16,
    pub(crate) c3: u16,
}

impl ClientSession {
    pub(crate) fn new(
        stream: TcpStream,
        peer_ip: IpAddr,
        cn: u16,
        companion_cn: u16,
    ) -> Result<Self, &'static str> {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_nonblocking(true);
        let hs = HandshakeState::generate()?;
        Ok(Self {
            stream,
            peer_ip,
            connected_at: Instant::now(),
            transport: SessionTransport::Handshaking {
                state: Some(hs),
                buf: Vec::with_capacity(HANDSHAKE_LEN),
            },
            enc: FrameEncoder::new(),
            vp: ClientViewport::new(),
            inbuf: Vec::with_capacity(512),
            outbound: Vec::with_capacity(16_384),
            outbound_off: 0,
            tx_wire_scratch: Vec::with_capacity(16_384),
            tx_frame_scratch: Vec::with_capacity(16_384),
            auth_pending: false,
            pending_close: false,
            logged_in: false,
            char_rec: None,
            cn,
            companion_cn,
            companion: None,
            flags: HashSet::new(),
            quest_progress: HashMap::new(),
            cached_path: VecDeque::new(),
            cached_path_goal: None,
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
            potion_buff: None,
            clan_bonus: 0,
            poison: None,
            burn: None,
            frozen_until_tick: 0,
            underwater_until_tick: 0,
            auto_loot: 0,
            buyback: VecDeque::with_capacity(MAX_BUYBACK_ITEMS),
            party_leader: None,
            party_invite_from: None,
            duel_invite_from: None,
            duel_opponent: None,
            rage: 0,
            sent_rage: 0,
            sent_act: (PAC_IDLE, 0, 0),
            container: OpenContainer::None,
            teleporter_open: false,
            ignored: HashSet::new(),
            greeted: false,
            qa_commands: false,
            c1: 0,
            c2: 0,
            c3: 0,
        })
    }

    pub(crate) fn is_encrypted(&self) -> bool {
        matches!(self.transport, SessionTransport::Encrypted(_))
    }

    /// True if this session is an admin OR the server was started with `--qa-commands`
    /// and this session is one of the dedicated local QA accounts (`QATest` / `QAMage`).
    pub(crate) fn can_use_qa_commands(&self) -> bool {
        let Some(ch) = self.char_rec.as_ref() else {
            return false;
        };
        if ch.is_admin {
            return true;
        }
        self.qa_commands && matches!(ch.name.as_str(), "QATest" | "QAMage")
    }

    pub(crate) fn record_buyback(&mut self, item: ItemInstance, price: u32) {
        if self.buyback.len() >= MAX_BUYBACK_ITEMS {
            self.buyback.pop_back();
        }
        self.buyback.push_front((item, price));
    }

    /// Queue raw bytes into the per-session non-blocking send buffer and drain as much as the
    /// kernel socket accepts right now without disconnecting on transient `WouldBlock`.
    pub(crate) fn queue_raw_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        if bytes.is_empty() {
            return self.drain_outbound();
        }
        let unread = self.outbound.len().saturating_sub(self.outbound_off);
        if unread.saturating_add(bytes.len()) > MAX_OUTBOUND_BUF {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "client outbound send buffer overflow",
            ));
        }
        if self.outbound_off > 0 && unread == 0 {
            self.outbound.clear();
            self.outbound_off = 0;
        }
        self.outbound.extend_from_slice(bytes);
        self.drain_outbound()
    }

    /// Drain queued outbound bytes to the non-blocking TCP socket. Stops cleanly on `WouldBlock`.
    pub(crate) fn drain_outbound(&mut self) -> io::Result<()> {
        while self.outbound_off < self.outbound.len() {
            match self.stream.write(&self.outbound[self.outbound_off..]) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::WriteZero,
                        "client socket closed during write",
                    ));
                }
                Ok(n) => {
                    self.outbound_off += n;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            }
        }
        if self.outbound_off >= self.outbound.len() {
            self.outbound.clear();
            self.outbound_off = 0;
        } else if self.outbound_off >= 65_536 {
            self.outbound.drain(..self.outbound_off);
            self.outbound_off = 0;
        }
        Ok(())
    }

    pub(crate) fn has_outbound_pending(&self) -> bool {
        self.outbound_off < self.outbound.len()
    }

    /// Encrypt pending wire bytes using reusable scratch buffers and queue + drain non-blockingly.
    pub(crate) fn flush_encrypted(&mut self, tick_heartbeat: bool) -> io::Result<()> {
        if !self.is_encrypted() {
            return self.drain_outbound();
        }
        if tick_heartbeat {
            self.enc.encode_tick_into(&mut self.tx_wire_scratch)?;
        } else {
            self.enc.encode_pending_into(&mut self.tx_wire_scratch)?;
        }
        if self.tx_wire_scratch.is_empty() {
            return self.drain_outbound();
        }
        let SessionTransport::Encrypted(ref mut chan) = self.transport else {
            return Ok(());
        };
        chan.encrypt_frame_into(&self.tx_wire_scratch, &mut self.tx_frame_scratch)
            .map_err(io::Error::other)?;
        let unread = self.outbound.len().saturating_sub(self.outbound_off);
        if unread.saturating_add(self.tx_frame_scratch.len()) > MAX_OUTBOUND_BUF {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "client outbound send buffer overflow",
            ));
        }
        if self.outbound_off > 0 && unread == 0 {
            self.outbound.clear();
            self.outbound_off = 0;
        }
        self.outbound.extend_from_slice(&self.tx_frame_scratch);
        self.drain_outbound()
    }

    /// Encrypt and queue an account API response frame.
    pub(crate) fn send_acct_reply(&mut self, ok: bool, msg: &str) {
        let SessionTransport::Encrypted(ref mut chan) = self.transport else {
            return;
        };
        self.tx_wire_scratch.clear();
        self.tx_wire_scratch.push(ACCT_RESP_MAGIC[0]);
        self.tx_wire_scratch.push(ACCT_RESP_MAGIC[1]);
        self.tx_wire_scratch.push(if ok { 1 } else { 0 });
        let b = msg.as_bytes();
        let len = b.len().min(200);
        self.tx_wire_scratch.push(len as u8);
        self.tx_wire_scratch.extend_from_slice(&b[..len]);
        if chan.encrypt_frame_into(&self.tx_wire_scratch, &mut self.tx_frame_scratch).is_ok() {
            self.outbound.extend_from_slice(&self.tx_frame_scratch);
            let _ = self.drain_outbound();
        }
    }

    pub(crate) fn bless_bonus(&self) -> i16 {
        let prof_bonus = self
            .char_rec
            .as_ref()
            .map(|c| World::passive_prof_attr_bonus(c, World::is_daytime(unix_now_u32())))
            .unwrap_or(0);
        self.bless
            .map(|(_, b)| b)
            .unwrap_or(0)
            .saturating_add(self.potion_buff.map(|(_, b)| b).unwrap_or(0))
            .saturating_add(self.clan_bonus)
            .saturating_add(prof_bonus)
    }

    pub(crate) fn close_container(&mut self) {
        if self.container != OpenContainer::None {
            self.container = OpenContainer::None;
            self.enc.push_concnt(0);
            self.enc.push_contype(0);
            let is_money = self
                .char_rec
                .as_ref()
                .and_then(|c| c.citem.as_ref())
                .is_some_and(|it| (it.flags & astonia_proto::IF_MONEY) != 0);
            if !is_money {
                self.enc.push_cprice(0);
            }
        }
    }

    pub(crate) fn area_id(&self) -> u16 {
        self.char_rec.as_ref().map(|c| c.area_id).unwrap_or(1)
    }

    #[inline]
    pub(crate) fn quest_progress_of(&self, qid: &str) -> (QuestState, u32) {
        self.quest_progress.get(qid).copied().unwrap_or((QuestState::NotStarted, 0))
    }

    #[inline]
    pub(crate) fn quest_state_of(&self, qid: &str) -> QuestState {
        self.quest_progress_of(qid).0
    }

    pub(crate) fn set_quest_progress_cached(
        &mut self,
        store: &SqliteStore,
        qid: &str,
        state: QuestState,
        progress: u32,
    ) {
        self.quest_progress.insert(qid.to_string(), (state, progress));
        if let Some(cid) = self.char_rec.as_ref().map(|c| c.id) {
            let _ = store.set_quest_progress(cid, qid, state, progress);
        }
    }

    pub(crate) fn clear_cached_path(&mut self) {
        self.cached_path.clear();
        self.cached_path_goal = None;
    }
}

pub(crate) fn parse_login_name_pw(buf: &[u8]) -> (String, String) {
    (read_cstr(&buf[..MAX_USERNAME]), read_cstr(&buf[MAX_USERNAME..MAX_USERNAME + MAX_PASSWORD]))
}

pub(crate) fn push_rates_summary(enc: &mut FrameEncoder, rates: &WorldRates) {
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

pub(crate) fn send_questlog(sess: &mut ClientSession, _store: &SqliteStore, quests: &QuestCatalog) {
    let (shrine_used, continuity) = sess
        .char_rec
        .as_ref()
        .map(|c| (c.shrine_used, c.shrine_continuity))
        .unwrap_or(([0u32; 8], 100));
    let bytes = quests.build_questlog_bytes(|qid| sess.quest_state_of(qid));
    sess.enc.push_questlog(&bytes, &shrine_used, continuity);
}

pub(crate) fn record_npc_kills(
    sess: &mut ClientSession,
    store: &SqliteStore,
    quests: &QuestCatalog,
    rates: &WorldRates,
    kills: &[(String, String)],
) {
    if kills.is_empty() {
        return;
    }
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
        let updates = quests.on_npc_killed(kname, ktpl, |qid| sess.quest_progress_of(qid));
        for (qid, title, cur, target, giver) in updates {
            sess.set_quest_progress_cached(store, &qid, QuestState::Active, cur);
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

pub(crate) fn emit_party_kill_share(
    sess: &ClientSession,
    kills: &[(String, String)],
    rates: &WorldRates,
    social: &mut Vec<SocialEvent>,
) {
    if kills.is_empty() || sess.party_leader.is_none() {
        return;
    }
    if let Some(ch) = sess.char_rec.as_ref() {
        let bonus_exp = ((ch.level.max(1) as u32) * 18)
            .saturating_mul(kills.len() as u32)
            .saturating_mul(rates.exp_multiplier);
        social.push(SocialEvent::PartyKillShare {
            killer_cn: sess.cn,
            area_id: ch.area_id,
            x: ch.x,
            y: ch.y,
            kills: kills.to_vec(),
            bonus_exp,
        });
    }
}

pub(crate) struct QuestReward {
    pub(crate) quest_id: String,
    pub(crate) npc: String,
    pub(crate) text: String,
    pub(crate) exp_awarded: u32,
    pub(crate) gold_awarded: u32,
    pub(crate) grants_flags: Vec<String>,
    pub(crate) reward_items: Vec<String>,
}

pub(crate) fn complete_quest_rewards(
    sess: &mut ClientSession,
    store: &SqliteStore,
    quests: &QuestCatalog,
    rates: &WorldRates,
    world: &World,
    reward: QuestReward,
) {
    let QuestReward { quest_id, npc, text, exp_awarded, gold_awarded, grants_flags, reward_items } =
        reward;
    let attr_bonus = sess.bless_bonus();
    sess.set_quest_progress_cached(store, &quest_id, QuestState::Completed, 0);
    let Some(ch) = sess.char_rec.as_mut() else { return };
    let cid = ch.id;
    for f in grants_flags {
        sess.flags.insert(f.clone());
        let _ = store.add_flag(cid, &f);
    }
    ch.exp = ch.exp.saturating_add(exp_awarded);
    ch.gold = ch.gold.saturating_add(gold_awarded);
    World::recalc_char_stats(ch, rates, attr_bonus);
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
            } else if let Some(dslot) = ch.depot.iter().position(|s| s.is_none()) {
                ch.depot[dslot] = Some(inst);
                got_names.push(format!("{nm} (sent to Depot)"));
            } else {
                sess.enc.push_text(&format!(
                    "\u{00B0}c3Warning: backpack & depot full — could not store {nm}."
                ));
            }
        }
    }
    crate::db::save_character_async_or_sync(store, ch);
    sess.enc.push_text(&format!("\u{00B0}c5{npc} says: \u{00B0}c0\"{text}\""));
    let mut reward_line = format!(
        "\u{00B0}c2Quest complete! +{exp_awarded} EXP, +{}",
        World::format_currency(gold_awarded)
    );
    if !got_names.is_empty() {
        reward_line.push_str(&format!(", received {}", got_names.join(", ")));
    }
    reward_line.push('.');
    sess.enc.push_text(&reward_line);
    sess.enc.push_sound(SFX_CHIME, -150, 0);
    send_questlog(sess, store, quests);
}

pub(crate) fn transition_player_zone(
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
    let old_area = sess.area_id();
    if let Some(old_world) = zones.zone_mut(old_area) {
        old_world.clear_player_state(sess.cn);
    }
    sess.close_container();
    sess.intent = PlayerIntent::Idle;
    sess.clear_cached_path();
    sess.walk_to = None;
    sess.action = AC_IDLE;
    sess.duration = 1;
    sess.step = 0;
    if let Some(ch) = sess.char_rec.as_mut() {
        ch.area_id = target_area;
        ch.x = tx.clamp(1, 254);
        ch.y = ty.clamp(1, 254);
        if let (Some(comp), Some(dst_world)) = (sess.companion.as_mut(), zones.zone(target_area)) {
            comp.reposition_for_zone(ch.area_id, ch.x, ch.y, dst_world);
        }
        crate::db::save_character_async_or_sync(store, ch);
    }
    // Re-emit active character buff auras (Bless / Elixir) in the destination zone so HUD pills
    // and visual effects persist seamlessly across zone transitions.
    // Both `CEF_BLESS` and `CEF_POTION` strictly require 4 payload words (`[cn, start, until, bonus]`)
    // matching `ceffect_payload_words` on the client.
    if let Some(dst_world) = zones.zone_mut(target_area) {
        if let Some((until, bonus)) = sess.bless {
            let start = until.saturating_sub(180 * astonia_proto::TICKS);
            dst_world.spawn_char_effect(
                astonia_proto::CEF_BLESS,
                &[sess.cn as i32, start as i32, until as i32, bonus as i32],
                until,
            );
        }
        if let Some((until, bonus)) = sess.potion_buff {
            let start = until.saturating_sub(180 * astonia_proto::TICKS);
            dst_world.spawn_char_effect(
                astonia_proto::CEF_POTION,
                &[sess.cn as i32, start as i32, until as i32, bonus as i32],
                until,
            );
        }
    }
    sess.vp.clear_cells(&mut sess.enc);
    sess.enc.push_mirror(target_area as u32);
    sess.enc.push_sound(SFX_TELEPORT, -250, 0);
    if let (Some(ch), Some(world)) = (sess.char_rec.as_ref(), zones.zone(target_area)) {
        if world.has_pentagrams() {
            if let Some(fid) = world.nearest_pent_floor(ch.x, ch.y) {
                for line in world.pent_hud_lines(fid, ch.id) {
                    sess.enc.push_text(&line);
                }
            }
        } else {
            // Clear the client Pentagram HUD overlay when leaving a pentagram zone.
            sess.enc.push_text("#3");
        }
    }
    if let Some(m) = msg {
        sess.enc.push_text(m);
    }
}

/// Unified player death respawn: clears debuffs, restores vitals, and returns the player
/// to their last bound `MF_RESTAREA` blue square (persisted in SQLite, defaulting to Cameron Courtyard).
pub(crate) fn respawn_player_at_rest(
    sess: &mut ClientSession,
    zones: &mut ZoneManager,
    store: &SqliteStore,
    death_sid: u32,
) {
    sess.enc.push_sound(death_sid, -100, 0);
    let (cur_area, target_area, rx, ry) = if let Some(ch) = sess.char_rec.as_mut() {
        ch.hp = ch.max_hp;
        ch.mana = ch.max_mana;
        ch.endurance = ch.max_endurance;
        ch.lifeshield = 0;
        let ra = ch.rest_area.max(1);
        let rx = ch.rest_x.clamp(1, 254);
        let ry = ch.rest_y.clamp(1, 254);
        (ch.area_id, ra, rx, ry)
    } else {
        (1, 1, crate::world::SPAWN_X, crate::world::SPAWN_Y)
    };
    sess.poison = None;
    sess.burn = None;
    sess.frozen_until_tick = 0;
    sess.bless = None;
    sess.potion_buff = None;
    sess.rage = 0;
    sess.combat_cooldown = 0;
    sess.duel_opponent = None;
    let total_buff = sess.bless_bonus();
    let rates = store.load_rates().unwrap_or_default();
    if let Some(ch) = sess.char_rec.as_mut() {
        World::recalc_char_stats(ch, &rates, total_buff);
        ch.hp = ch.max_hp;
        ch.mana = ch.max_mana;
        ch.endurance = ch.max_endurance;
    }
    if let Some(w) = zones.zone_mut(cur_area) {
        w.clear_player_state(sess.cn);
    }
    transition_player_zone(
        sess,
        zones,
        store,
        target_area,
        rx,
        ry,
        Some("\u{00B0}c3You have been defeated! Returning to your bound rest square."),
    );
}
