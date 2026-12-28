//! Server-side AI Companion party system (`Knight Companion` & `Mage Companion`).
//! Matches `SV_COMPANION` (20 bytes) and client `CompanionSnapshot::parse_packet`.

use std::collections::VecDeque;

use astonia_proto::{
    AC_ATTACK1, AC_FREEZE, AC_HEAL_SELF, AC_IDLE, AC_WALK, AC_WARCRY, CEF_EXPLODE, CEF_FREEZE,
    CEF_HEAL, CEF_WARCRY, COMP_STANCE_AGGRESSIVE, COMP_STANCE_DEFENSIVE, COMP_STANCE_PASSIVE,
    COMP_STATE_ALIVE, COMP_STATE_DISMISSED, COMP_STATE_RALLYING, COMP_TYPE_MAGE, COMP_TYPE_SEYAN,
    COMP_TYPE_WARRIOR, COMPANION_PKT_LEN, SV_COMPANION, TICKS, WorldRates, dir_from_delta,
    ticks_from_legacy,
};

use crate::db::CharacterRecord;
use crate::world::World;

const COMP_AMBIENT_INTERVAL_TICKS: u32 = 42 * TICKS;
const COMP_BARK_COOLDOWN_TICKS: u32 = 18 * TICKS;

#[derive(Clone, Debug)]
pub struct CompanionState {
    pub active: bool,
    pub kind: u8,
    pub stance: u8,
    pub cn: u16,
    pub area_id: u16,
    pub x: i32,
    pub y: i32,
    pub dir: u8,
    pub level: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub mana: i32,
    pub max_mana: i32,
    pub shield: i32,
    pub max_shield: i32,
    pub action: u8,
    pub duration: u8,
    pub step: u8,
    pub walk_dest: Option<(i32, i32)>,
    pub action_end_tick: u32,
    pub cooldown_until_tick: u32,
    pub rally_until_tick: Option<u32>,
    pub last_ambient_tick: u32,
    pub last_bark_tick: u32,
    chatter_seq: u32,
    cached_path: VecDeque<(i32, i32)>,
    cached_goal: Option<(i32, i32)>,
}

impl CompanionState {
    #[cfg(test)]
    pub fn summon(owner: &CharacterRecord, cn: u16, kind: u8) -> Self {
        Self::summon_in_world(owner, cn, kind, None)
    }

    pub fn summon_in_world(
        owner: &CharacterRecord,
        cn: u16,
        kind: u8,
        world: Option<&World>,
    ) -> Self {
        let lvl = owner.level.max(1);
        let norm_kind = match kind {
            COMP_TYPE_MAGE => COMP_TYPE_MAGE,
            COMP_TYPE_SEYAN => COMP_TYPE_SEYAN,
            _ => COMP_TYPE_WARRIOR,
        };
        let (max_hp, max_mana, max_shield) = match norm_kind {
            COMP_TYPE_MAGE => (20 + lvl * 3, 24 + lvl * 4, 16 + lvl * 2),
            COMP_TYPE_SEYAN => (28 + lvl * 4, 20 + lvl * 3, 12 + lvl * 2),
            _ => (32 + lvl * 5, 0, 0),
        };
        let (sx, sy) = world
            .map(|w| Self::open_tile_near(w, owner.x, owner.y))
            .unwrap_or((owner.x + 1, owner.y));

        Self {
            active: true,
            kind: norm_kind,
            stance: COMP_STANCE_AGGRESSIVE,
            cn,
            area_id: owner.area_id,
            x: sx,
            y: sy,
            dir: owner.dir,
            level: lvl,
            hp: max_hp,
            max_hp,
            mana: max_mana,
            max_mana,
            shield: max_shield,
            max_shield,
            action: AC_IDLE,
            duration: 1,
            step: 0,
            walk_dest: None,
            action_end_tick: 0,
            cooldown_until_tick: 0,
            rally_until_tick: None,
            last_ambient_tick: 0,
            last_bark_tick: 0,
            chatter_seq: 0,
            cached_path: VecDeque::new(),
            cached_goal: None,
        }
    }

    /// Pop the next cached A* step toward `goal`, recomputing only when the goal moves or the path blocks.
    /// Allows stepping through closed unlocked doors so companions open doors instead of getting trapped.
    fn next_step_cached(
        &mut self,
        world: &World,
        owner: &CharacterRecord,
        goal: (i32, i32),
    ) -> Option<(i32, i32)> {
        let blocked = |x: i32, y: i32| {
            world.npc_pos.contains_key(&(x, y))
                || (world
                    .items
                    .get(&(x, y))
                    .map(|wi| {
                        (wi.item.flags & astonia_proto::IF_MOVEBLOCK) != 0 && !wi.is_door_open
                    })
                    .unwrap_or(false)
                    && !world.can_auto_open_door(owner, x, y))
        };
        if self.cached_goal == Some(goal)
            && let Some(&(nx, ny)) = self.cached_path.front()
            && (nx - self.x).abs().max((ny - self.y).abs()) <= 1
            && !world.map.is_blocked(nx, ny)
            && !blocked(nx, ny)
        {
            return self.cached_path.pop_front();
        }
        self.cached_path.clear();
        self.cached_goal = Some(goal);
        if let Some(mut path) = world.map.find_path((self.x, self.y), goal, 1, 120, blocked) {
            let first = path.pop_front();
            self.cached_path = path;
            first
        } else {
            self.cached_goal = None;
            None
        }
    }

    /// Reset transient movement/path state and place companion on an open tile near `(ox, oy)`
    /// after a zone transition so old-zone `walk_dest` never warps it across the new map.
    pub fn reposition_for_zone(&mut self, area_id: u16, ox: i32, oy: i32, world: &World) {
        self.area_id = area_id;
        self.walk_dest = None;
        self.cached_path.clear();
        self.cached_goal = None;
        self.action = AC_IDLE;
        self.duration = 1;
        self.step = 0;
        let (tx, ty) = Self::open_tile_near(world, ox, oy);
        self.x = tx;
        self.y = ty;
    }

    pub fn display_name(&self) -> &'static str {
        match self.kind {
            COMP_TYPE_MAGE => "Mage Companion",
            COMP_TYPE_SEYAN => "Seyan'Du Companion",
            _ => "Knight Companion",
        }
    }

    pub fn format_speech(&self, line: &str) -> String {
        format!("\u{00B0}c5{} says: \u{00B0}c0\"{line}\"", self.display_name())
    }

    pub fn summon_greeting(&self) -> String {
        let line = match self.kind {
            COMP_TYPE_MAGE => "The arcane currents stir. I stand ready.",
            COMP_TYPE_SEYAN => "Steel and spell, bound to your side.",
            _ => "My shield is yours. Lead the way.",
        };
        self.format_speech(line)
    }

    pub fn stance_ack(&self) -> String {
        let line = match (self.kind, self.stance) {
            (COMP_TYPE_MAGE, COMP_STANCE_AGGRESSIVE) => "I will meet our foes with frost and fire.",
            (COMP_TYPE_MAGE, COMP_STANCE_DEFENSIVE) => {
                "I will guard your flank and mend your wounds."
            }
            (COMP_TYPE_MAGE, _) => "Understood. I will hold my spells and follow.",
            (COMP_TYPE_SEYAN, COMP_STANCE_AGGRESSIVE) => "Good. Let's take the fight to them.",
            (COMP_TYPE_SEYAN, COMP_STANCE_DEFENSIVE) => {
                "Eyes open - I'll strike whoever comes at us."
            }
            (COMP_TYPE_SEYAN, _) => "Sheathing the blade. I'm right behind you.",
            (_, COMP_STANCE_AGGRESSIVE) => "Point the way; I'll strike first.",
            (_, COMP_STANCE_DEFENSIVE) => "I'll hold the line beside you.",
            _ => "Holding back. I'll stay at your heels.",
        };
        self.format_speech(line)
    }

    fn next_line<'a>(&mut self, tick: u32, lines: &'a [&'a str]) -> &'a str {
        let idx =
            (self.chatter_seq as usize).wrapping_add((tick / TICKS.max(1)) as usize) % lines.len();
        self.chatter_seq = self.chatter_seq.wrapping_add(1);
        lines[idx]
    }

    fn maybe_bark(&mut self, tick: u32, lines: &[&str], msgs: &mut Vec<String>) {
        if tick >= self.last_bark_tick {
            let line = self.next_line(tick, lines);
            self.last_bark_tick = tick + COMP_BARK_COOLDOWN_TICKS;
            // Push ambient idle chatter back slightly so lines never crowd each other
            if self.last_ambient_tick < tick + 15 * TICKS {
                self.last_ambient_tick = tick + 15 * TICKS;
            }
            msgs.push(self.format_speech(line));
        }
    }

    fn ambient_lines(&self, in_peace: bool, owner_low_hp: bool) -> &'static [&'static str] {
        if owner_low_hp {
            return match self.kind {
                COMP_TYPE_MAGE => &[
                    "You're bleeding - let me tend those wounds.",
                    "Steady yourself; keep a healing potion close.",
                ],
                COMP_TYPE_SEYAN => &[
                    "Careful now - you're taking heavy blows.",
                    "Pull back a step if you need a breather.",
                ],
                _ => &[
                    "Get behind my shield until you catch your breath!",
                    "You're wounded - let me draw their blades.",
                ],
            };
        }
        match (self.kind, in_peace) {
            (COMP_TYPE_MAGE, true) => &[
                "A rare moment of calm to steady the ley lines.",
                "Check your potions before we venture back out.",
                "The runes hum quietly within these walls.",
                "Even ancient stone remembers old magic.",
                "Wisdom outlasts brute strength in the deep halls.",
            ],
            (COMP_TYPE_MAGE, false) => &[
                "I sense restless magic ahead. Tread lightly.",
                "Shadows gather thick in places like this.",
                "Frost and lightning stand ready at my fingertips.",
                "Keep your mana reserves in mind.",
                "Stay close; the dark hides more than beasts.",
            ],
            (COMP_TYPE_SEYAN, true) => &[
                "A blade for the brave, a spell for the stubborn.",
                "Quiet streets never stay quiet for long in Astonia.",
                "No rest for long - there's always another hunt.",
                "Ready when you are. Don't keep the monsters waiting.",
                "Good steel and clear wards - all a traveler needs.",
            ],
            (COMP_TYPE_SEYAN, false) => &[
                "Watch the corners; ambushes love tight stone.",
                "Blade's sharp, runes are warm. Let's hunt.",
                "If they rush us, I'll freeze 'em and carve 'em.",
                "Stick together and we'll walk out richer.",
                "Something's watching from the dark. Good.",
            ],
            (_, true) => &[
                "Good to catch our breath behind stone walls.",
                "My blade could use a whetstone before we march.",
                "Say the word and we head back out.",
                "Keep your guard up, even in quiet towns.",
                "A sturdy helm and good company - can't ask for more.",
            ],
            (_, false) => &[
                "Stay close. These corridors reek of trouble.",
                "Let me take the first blow if anything lunges.",
                "Something stirs in the dark ahead.",
                "Our torches burn steady. Press on.",
                "Hold the formation; we'll cut right through them.",
            ],
        }
    }

    pub fn sprite(&self) -> u32 {
        match self.kind {
            COMP_TYPE_MAGE => 76,
            COMP_TYPE_SEYAN => 85,
            _ => 86,
        }
    }

    fn sync_level(&mut self, owner_level: i32) {
        let lvl = owner_level.max(1);
        if self.level != lvl {
            self.level = lvl;
            let (max_hp, max_mana, max_shield) = match self.kind {
                COMP_TYPE_MAGE => (20 + lvl * 3, 24 + lvl * 4, 16 + lvl * 2),
                COMP_TYPE_SEYAN => (28 + lvl * 4, 20 + lvl * 3, 12 + lvl * 2),
                _ => (32 + lvl * 5, 0, 0),
            };
            self.max_hp = max_hp;
            self.max_mana = max_mana;
            self.max_shield = max_shield;
            self.hp = self.hp.min(max_hp);
            self.mana = self.mana.min(max_mana);
            self.shield = self.shield.min(max_shield);
        }
    }

    pub fn hp_pct(&self) -> u8 {
        ((self.hp.max(0) * 100) / self.max_hp.max(1)).clamp(0, 100) as u8
    }

    pub fn mana_pct(&self) -> u8 {
        if self.max_mana <= 0 {
            0
        } else {
            ((self.mana.max(0) * 100) / self.max_mana.max(1)).clamp(0, 100) as u8
        }
    }

    pub fn shield_pct(&self) -> u8 {
        if self.max_shield <= 0 || self.shield <= 0 {
            0
        } else {
            ((self.shield * 100) / self.max_shield.max(1)).clamp(0, 100) as u8
        }
    }

    pub fn dismissed_packet() -> [u8; COMPANION_PKT_LEN] {
        let mut buf = [0u8; COMPANION_PKT_LEN];
        buf[0] = SV_COMPANION;
        buf[1] = COMP_STATE_DISMISSED;
        buf
    }

    /// Encode exact 20-byte `SV_COMPANION` packet matching `CompanionSnapshot::parse_packet`.
    pub fn to_packet(&self, tick: u32) -> [u8; COMPANION_PKT_LEN] {
        if !self.active {
            return Self::dismissed_packet();
        }
        let mut buf = [0u8; COMPANION_PKT_LEN];
        let (state, respawn_sec) = if let Some(until) = self.rally_until_tick {
            let rem_ticks = until.saturating_sub(tick);
            let secs = rem_ticks.div_ceil(TICKS).min(255) as u8;
            (COMP_STATE_RALLYING, secs)
        } else {
            (COMP_STATE_ALIVE, 0)
        };
        buf[0] = SV_COMPANION;
        buf[1] = state;
        buf[2] = self.kind;
        buf[3] = self.stance.min(COMP_STANCE_PASSIVE);
        buf[4] = self.level.clamp(1, 255) as u8;
        buf[5..7].copy_from_slice(&(self.hp.max(0) as u16).to_le_bytes());
        buf[7..9].copy_from_slice(&(self.max_hp.max(0) as u16).to_le_bytes());
        buf[9..11].copy_from_slice(&(self.mana.max(0) as u16).to_le_bytes());
        buf[11..13].copy_from_slice(&(self.max_mana.max(0) as u16).to_le_bytes());
        buf[13..15].copy_from_slice(&(self.shield.max(0) as u16).to_le_bytes());
        buf[15..17].copy_from_slice(&(self.max_shield.max(0) as u16).to_le_bytes());
        buf[17..19].copy_from_slice(&self.cn.to_le_bytes());
        buf[19] = respawn_sec;
        buf
    }

    pub fn is_alive(&self) -> bool {
        self.active && self.rally_until_tick.is_none()
    }

    fn open_tile_near(world: &World, cx: i32, cy: i32) -> (i32, i32) {
        const OFFSETS: [(i32, i32); 8] =
            [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];
        for (dx, dy) in OFFSETS {
            let (tx, ty) = (cx + dx, cy + dy);
            if (1..255).contains(&tx)
                && (1..255).contains(&ty)
                && !world.map.is_blocked(tx, ty)
                && !world.npc_pos.contains_key(&(tx, ty))
            {
                return (tx, ty);
            }
        }
        (cx, cy)
    }

    pub fn tick_companion(
        &mut self,
        owner: &mut CharacterRecord,
        owner_cn: u16,
        world: &mut World,
        rates: &WorldRates,
        tick: u32,
    ) -> (Vec<String>, Vec<(String, String)>) {
        let mut msgs = Vec::new();
        let mut kills = Vec::new();
        if !self.active {
            return (msgs, kills);
        }
        self.sync_level(owner.level);

        // Rally countdown if downed
        if let Some(until) = self.rally_until_tick {
            if tick >= until {
                self.rally_until_tick = None;
                self.hp = self.max_hp;
                self.mana = self.max_mana;
                self.shield = self.max_shield;
                self.area_id = owner.area_id;
                let (rx, ry) = Self::open_tile_near(world, owner.x, owner.y);
                self.x = rx;
                self.y = ry;
                msgs.push(format!("\u{00B0}c2{} has rallied to your side!", self.display_name()));
                let rally_line = match self.kind {
                    COMP_TYPE_MAGE => "The light restores me - back to the fray.",
                    COMP_TYPE_SEYAN => "Still breathing. Let's finish what they started.",
                    _ => "I am back on my feet. Lead on!",
                };
                self.last_bark_tick = tick + COMP_BARK_COOLDOWN_TICKS;
                self.last_ambient_tick = tick + COMP_AMBIENT_INTERVAL_TICKS;
                msgs.push(self.format_speech(rally_line));
            }
            return (msgs, kills);
        }

        if self.action != AC_IDLE {
            if tick >= self.action_end_tick {
                if let Some((dx, dy)) = self.walk_dest.take() {
                    self.x = dx;
                    self.y = dy;
                }
                self.action = AC_IDLE;
                self.duration = 1;
                self.step = 0;
            } else {
                let dur = self.duration.max(1) as u32;
                let rem = self.action_end_tick.saturating_sub(tick);
                let elapsed = dur.saturating_sub(rem);
                self.step = elapsed.min(dur.saturating_sub(1)) as u8;
            }
        }

        // Keep synced with owner zone
        if self.area_id != owner.area_id {
            self.area_id = owner.area_id;
            let (rx, ry) = Self::open_tile_near(world, owner.x, owner.y);
            self.x = rx;
            self.y = ry;
            self.walk_dest = None;
            self.action = AC_IDLE;
            self.step = 0;
        }

        // Teleport beside owner if too far away or stuck on a blocked tile
        let dist_owner = (owner.x - self.x).abs().max((owner.y - self.y).abs());
        if dist_owner > 12 || world.map.is_blocked(self.x, self.y) {
            let (rx, ry) = Self::open_tile_near(world, owner.x, owner.y);
            self.x = rx;
            self.y = ry;
            self.walk_dest = None;
            self.action = AC_IDLE;
            self.step = 0;
            return (msgs, kills);
        }

        if self.action == AC_WALK {
            return (msgs, kills);
        }

        // Passive regeneration every 2 seconds
        if tick.is_multiple_of(TICKS * 2) {
            self.hp = (self.hp + 1).min(self.max_hp);
            if self.max_mana > 0 {
                self.mana = (self.mana + 2).min(self.max_mana);
            }
        }

        if tick < self.cooldown_until_tick {
            return (msgs, kills);
        }

        // Mage & Seyan'Du companion heals owner when HP drops below 65%
        let can_cast = matches!(self.kind, COMP_TYPE_MAGE | COMP_TYPE_SEYAN);
        let can_warcry = matches!(self.kind, COMP_TYPE_WARRIOR | COMP_TYPE_SEYAN);
        if can_cast && self.mana >= 3 && owner.hp > 0 && owner.hp * 100 < owner.max_hp * 65 {
            let heal = (6 + self.level).min(owner.max_hp - owner.hp);
            owner.hp += heal;
            self.mana -= 3;
            let d = ticks_from_legacy(10);
            self.action = AC_HEAL_SELF;
            self.duration = d as u8;
            self.action_end_tick = tick + d;
            self.cooldown_until_tick = tick + ticks_from_legacy(36);
            world.spawn_char_effect(
                CEF_HEAL,
                &[owner_cn as i32, tick as i32],
                tick + ticks_from_legacy(24),
            );
            msgs.push(format!("\u{00B0}c2{} heals you for +{heal} HP.", self.display_name()));
            let heal_lines: &[&str] = match self.kind {
                COMP_TYPE_SEYAN => &[
                    "Keep fighting - I'll knit those wounds!",
                    "Hold your ground - mending you now!",
                ],
                _ => &["Hold fast - light mend your wounds!", "Stand strong, I have you."],
            };
            self.maybe_bark(tick, heal_lines, &mut msgs);
            return (msgs, kills);
        }

        // Combat scan when not Passive (respecting MF_PEACE, MF_NOMAGIC, and LOS)
        let in_peace = (world.map.get(self.x, self.y).flags & astonia_proto::MF_PEACE) != 0
            || (world.map.get(owner.x, owner.y).flags & astonia_proto::MF_PEACE) != 0;
        let in_nomagic = (world.map.get(self.x, self.y).flags & astonia_proto::MF_NOMAGIC) != 0;
        if self.stance != COMP_STANCE_PASSIVE && !in_peace {
            let scan_range = if self.stance == COMP_STANCE_AGGRESSIVE { 6 } else { 4 };
            let defensive = self.stance == COMP_STANCE_DEFENSIVE;
            let comp_cn = self.cn;
            let mut target: Option<(usize, i32, i32, i32)> = None;
            world.for_each_npc_in_radius(owner.x, owner.y, scan_range, |i| {
                let n = &world.npcs[i];
                if !n.is_alive()
                    || !n.is_hostile
                    || (defensive
                        && n.target_player_cn != Some(owner_cn)
                        && n.target_player_cn != Some(comp_cn))
                {
                    return;
                }
                let d_self = (n.x - self.x).abs().max((n.y - self.y).abs());
                if target.is_some_and(|(_, _, _, best_d)| d_self >= best_d) {
                    return;
                }
                if world
                    .map
                    .has_los(self.x, self.y, n.x, n.y, |bx, by| world.tile_blocks_sight(bx, by))
                {
                    target = Some((i, n.x, n.y, d_self));
                }
            });
            let target = target.map(|(i, x, y, _)| (i, x, y));

            if let Some((idx, tx, ty)) = target {
                let d_target = (tx - self.x).abs().max((ty - self.y).abs());
                self.dir = dir_from_delta(tx - self.x, ty - self.y);

                // Mage / Seyan'Du Freeze crowd control on unfrozen hostiles within 3 tiles.
                if can_cast
                    && !in_nomagic
                    && d_target <= 3
                    && self.mana >= 3
                    && tick >= world.npcs[idx].frozen_until_tick
                    && tick.is_multiple_of(3)
                {
                    self.mana -= 3;
                    let until = tick + 3 * TICKS;
                    let ncn = world.npcs[idx].cn as i32;
                    world.npcs[idx].frozen_until_tick = until;
                    world.alert_npc_and_allies(idx, owner_cn, tick);
                    let d = ticks_from_legacy(10);
                    self.action = AC_FREEZE;
                    self.duration = d as u8;
                    self.action_end_tick = tick + d;
                    self.cooldown_until_tick = tick + ticks_from_legacy(32);
                    world.spawn_char_effect(CEF_FREEZE, &[ncn, tick as i32, until as i32], until);
                    msgs.push(format!(
                        "\u{00B0}c5{} freezes {}!",
                        self.display_name(),
                        world.npcs[idx].name
                    ));
                    let freeze_lines: &[&str] = match self.kind {
                        COMP_TYPE_SEYAN => {
                            &["Frost take their footing!", "Cold iron and colder ice!"]
                        }
                        _ => &["Be still, bound in frost.", "Winter claims you!"],
                    };
                    self.maybe_bark(tick, freeze_lines, &mut msgs);
                    return (msgs, kills);
                }

                // Knight / Seyan'Du Warcry stun on adjacent unstunned hostiles.
                if can_warcry
                    && d_target <= 1
                    && tick >= world.npcs[idx].stunned_until_tick
                    && tick.is_multiple_of(5)
                {
                    let until = tick + 2 * TICKS;
                    let ncn = world.npcs[idx].cn as i32;
                    world.npcs[idx].stunned_until_tick = until;
                    world.alert_npc_and_allies(idx, owner_cn, tick);
                    let d = ticks_from_legacy(10);
                    self.action = AC_WARCRY;
                    self.duration = d as u8;
                    self.action_end_tick = tick + d;
                    self.cooldown_until_tick = tick + ticks_from_legacy(30);
                    world.spawn_char_effect(CEF_WARCRY, &[ncn, until as i32], until);
                    msgs.push(format!(
                        "\u{00B0}c5{} stuns {} with Warcry!",
                        self.display_name(),
                        world.npcs[idx].name
                    ));
                    let cry_lines: &[&str] = match self.kind {
                        COMP_TYPE_SEYAN => &["Shatter their resolve!", "Break before the storm!"],
                        _ => &["Stand and face me, curs!", "Feel the thunder of the Bastion!"],
                    };
                    self.maybe_bark(tick, cry_lines, &mut msgs);
                    return (msgs, kills);
                }

                if can_cast && !in_nomagic && d_target <= 5 && self.mana >= 2 {
                    self.mana -= 2;
                    let dmg = 4 + self.level;
                    let d = ticks_from_legacy(10);
                    self.action = AC_ATTACK1;
                    self.duration = d as u8;
                    self.action_end_tick = tick + d;
                    self.cooldown_until_tick = tick + ticks_from_legacy(28);
                    world.spawn_tile_effect(
                        tx,
                        ty,
                        &[CEF_EXPLODE, tick as i32, 59000],
                        tick + ticks_from_legacy(18),
                    );
                    let (dmsgs, k) = world.damage_npc_magic_by(
                        idx,
                        Some(owner_cn),
                        owner,
                        dmg,
                        "Companion Firebolt",
                        rates,
                        tick,
                    );
                    msgs.extend(dmsgs);
                    if let Some(ki) = k {
                        kills.push(ki);
                        let kill_lines: &[&str] = match self.kind {
                            COMP_TYPE_MAGE => &["Reduced to ash.", "The shadows thin."],
                            COMP_TYPE_SEYAN => {
                                &["Clean strike. Who's next?", "Another fiend down."]
                            }
                            _ => &["Another fiend felled!", "Stand ready - more may come."],
                        };
                        self.maybe_bark(tick, kill_lines, &mut msgs);
                    }
                    return (msgs, kills);
                }

                if d_target <= 1 {
                    let dmg = (3 + self.level / 2).max(2);
                    let d = ticks_from_legacy(10);
                    self.action = AC_ATTACK1;
                    self.duration = d as u8;
                    self.action_end_tick = tick + d;
                    self.cooldown_until_tick = tick + ticks_from_legacy(20);
                    let (dmsgs, k) = world.damage_npc_magic_by(
                        idx,
                        Some(owner_cn),
                        owner,
                        dmg,
                        self.display_name(),
                        rates,
                        tick,
                    );
                    msgs.extend(dmsgs);
                    if let Some(ki) = k {
                        kills.push(ki);
                        let kill_lines: &[&str] = match self.kind {
                            COMP_TYPE_SEYAN => {
                                &["Clean strike. Who's next?", "Another fiend down."]
                            }
                            _ => &["Another fiend felled!", "Well fought!"],
                        };
                        self.maybe_bark(tick, kill_lines, &mut msgs);
                    }
                    return (msgs, kills);
                }

                if let Some((nx, ny)) = self.next_step_cached(world, owner, (tx, ty)) {
                    if world.can_auto_open_door(owner, nx, ny) {
                        world.open_door_at(nx, ny, tick);
                    }
                    self.dir = dir_from_delta(nx - self.x, ny - self.y);
                    self.walk_dest = Some((nx, ny));
                    let d = ticks_from_legacy(6);
                    self.action = AC_WALK;
                    self.duration = d as u8;
                    self.step = 0;
                    self.action_end_tick = tick + d;
                    self.cooldown_until_tick = tick + ticks_from_legacy(7);
                    return (msgs, kills);
                }
            }
        }

        // Follow owner if further than 2 tiles
        if dist_owner > 2
            && let Some((nx, ny)) = self.next_step_cached(world, owner, (owner.x, owner.y))
        {
            if world.can_auto_open_door(owner, nx, ny) {
                world.open_door_at(nx, ny, tick);
            }
            self.dir = dir_from_delta(nx - self.x, ny - self.y);
            self.walk_dest = Some((nx, ny));
            let d = ticks_from_legacy(6);
            self.action = AC_WALK;
            self.duration = d as u8;
            self.step = 0;
            self.action_end_tick = tick + d;
            self.cooldown_until_tick = tick + ticks_from_legacy(7);
        }

        // Ambient exploration / idle dialogue when walking or resting beside owner
        if self.last_ambient_tick == 0 {
            self.last_ambient_tick = tick + COMP_AMBIENT_INTERVAL_TICKS;
        } else if dist_owner <= 5 && tick >= self.last_ambient_tick && tick >= self.last_bark_tick {
            let owner_low_hp = owner.hp > 0 && owner.hp * 100 < owner.max_hp * 50;
            let pool = self.ambient_lines(in_peace, owner_low_hp);
            let line = self.next_line(tick, pool);
            self.last_ambient_tick = tick + COMP_AMBIENT_INTERVAL_TICKS;
            msgs.push(self.format_speech(line));
        }

        (msgs, kills)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::WorldMap;
    use crate::templates::{CharTemplate, TemplateCatalog};
    use crate::world::make_test_char;
    use astonia_proto::V_HP;

    #[test]
    fn companion_packet_matches_client_layout() {
        let owner = make_test_char(2, 12);
        let comp = CompanionState::summon(&owner, 301, COMP_TYPE_MAGE);
        let pkt = comp.to_packet(100);
        assert_eq!(pkt.len(), COMPANION_PKT_LEN);
        assert_eq!(pkt[0], SV_COMPANION);
        assert_eq!(pkt[1], COMP_STATE_ALIVE);
        assert_eq!(pkt[2], COMP_TYPE_MAGE);
        assert_eq!(pkt[3], COMP_STANCE_AGGRESSIVE);
        assert_eq!(pkt[4], 12);
        assert_eq!(u16::from_le_bytes([pkt[17], pkt[18]]), 301);
        assert_eq!(pkt[19], 0);

        let dis = CompanionState::dismissed_packet();
        assert_eq!(dis[0], SV_COMPANION);
        assert_eq!(dis[1], COMP_STATE_DISMISSED);
    }

    #[test]
    fn mage_companion_heals_owner_and_attacks_hostile() {
        let mut tpl = TemplateCatalog::default();
        let mut bear = CharTemplate {
            key: "baby_bear".into(),
            name: "Baby Bear".into(),
            sprite: 20,
            arg: "aggressive=1;chardist=8;".into(),
            ..CharTemplate::default()
        };
        bear.base_values[V_HP] = 10;
        tpl.chars.insert("baby_bear".into(), bear);
        let mut world = World::from_map_and_templates(WorldMap::empty(32, 32), tpl);

        let mut owner = make_test_char(2, 10);
        owner.x = 15;
        owner.y = 15;
        owner.hp = 10;
        owner.max_hp = 30;
        let rates = WorldRates::default();

        let mut comp = CompanionState::summon(&owner, 301, COMP_TYPE_MAGE);
        let (msgs, _) = comp.tick_companion(&mut owner, 100, &mut world, &rates, 10);
        assert!(owner.hp > 10);
        assert!(msgs.iter().any(|m| m.contains("heals you")));
        assert!(!world.effects.is_empty());

        // Now attack a hostile bear nearby
        world.spawn_npc("baby_bear", 17, 15);
        owner.hp = owner.max_hp;
        let (msgs2, kills2) = comp.tick_companion(&mut owner, 100, &mut world, &rates, 100);
        assert!(msgs2.iter().any(|m| m.contains("Companion Firebolt")));
        assert_eq!(kills2.len(), 1);
        assert_eq!(kills2[0].1, "baby_bear");
    }

    #[test]
    fn seyan_companion_freezes_warcries_and_syncs_owner_level() {
        let mut tpl = TemplateCatalog::default();
        let mut bear = CharTemplate {
            key: "baby_bear".into(),
            name: "Baby Bear".into(),
            sprite: 20,
            arg: "aggressive=1;chardist=8;".into(),
            ..CharTemplate::default()
        };
        bear.base_values[V_HP] = 80;
        tpl.chars.insert("baby_bear".into(), bear);
        let mut world = World::from_map_and_templates(WorldMap::empty(32, 32), tpl);

        let mut owner = make_test_char(3, 12);
        owner.x = 15;
        owner.y = 15;
        owner.hp = owner.max_hp;
        let rates = WorldRates::default();

        let mut comp = CompanionState::summon(&owner, 302, COMP_TYPE_SEYAN);
        assert_eq!(comp.display_name(), "Seyan'Du Companion");
        assert!(comp.max_mana > 0);

        // Level syncs automatically when owner levels up
        owner.level = 20;
        let bcn = world.spawn_npc("baby_bear", 17, 15).unwrap();
        let bidx = world.npc_idx_by_cn(bcn).unwrap();
        // tick % 3 == 0 triggers Freeze on unfrozen hostile
        let (fmsgs, _) = comp.tick_companion(&mut owner, 100, &mut world, &rates, 102);
        assert_eq!(comp.level, 20);
        assert!(fmsgs.iter().any(|m| m.contains("freezes")));
        assert!(world.npcs[bidx].frozen_until_tick > 102);

        // tick % 5 == 0 (not % 3) triggers Warcry on adjacent unstunned hostile
        comp.cooldown_until_tick = 0;
        let (wmsgs, _) = comp.tick_companion(&mut owner, 100, &mut world, &rates, 110);
        assert!(wmsgs.iter().any(|m| m.contains("Warcry")));
        assert!(world.npcs[bidx].stunned_until_tick > 110);
    }

    #[test]
    fn companion_emits_summon_greeting_and_ambient_dialogue_on_cooldown() {
        let mut world =
            World::from_map_and_templates(WorldMap::empty(32, 32), TemplateCatalog::default());
        let mut owner = make_test_char(2, 12);
        owner.x = 15;
        owner.y = 15;
        let rates = WorldRates::default();

        let mut comp = CompanionState::summon(&owner, 303, COMP_TYPE_SEYAN);
        assert!(comp.summon_greeting().contains("Seyan'Du Companion says:"));
        assert!(comp.stance_ack().contains("Seyan'Du Companion says:"));

        // First tick arms the ambient timer without speaking immediately.
        let (m1, _) = comp.tick_companion(&mut owner, 100, &mut world, &rates, 10);
        assert!(m1.is_empty());

        // Once the ambient interval elapses, companion speaks a formatted overhead line.
        let t2 = 10 + COMP_AMBIENT_INTERVAL_TICKS;
        let (m2, _) = comp.tick_companion(&mut owner, 100, &mut world, &rates, t2);
        assert!(
            m2.iter().any(|m| m.contains("Seyan'Du Companion says:")),
            "expected ambient dialogue after cooldown, got {m2:?}"
        );

        // Next tick right after must stay quiet until cooldown expires again.
        let (m3, _) = comp.tick_companion(&mut owner, 100, &mut world, &rates, t2 + 1);
        assert!(m3.is_empty());
    }
}
