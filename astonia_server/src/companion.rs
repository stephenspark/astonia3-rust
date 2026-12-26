//! Server-side AI Companion party system (`Knight Companion` & `Mage Companion`).
//! Matches `SV_COMPANION` (20 bytes) and client `CompanionSnapshot::parse_packet`.

use std::collections::VecDeque;

use astonia_proto::{
    dir_from_delta, ticks_from_legacy, WorldRates, AC_ATTACK1, AC_FREEZE, AC_HEAL_SELF, AC_IDLE,
    AC_WALK, AC_WARCRY, CEF_EXPLODE, CEF_FREEZE, CEF_HEAL, CEF_WARCRY, COMPANION_PKT_LEN,
    COMP_STANCE_AGGRESSIVE, COMP_STANCE_DEFENSIVE, COMP_STANCE_PASSIVE, COMP_STATE_ALIVE,
    COMP_STATE_DISMISSED, COMP_STATE_RALLYING, COMP_TYPE_MAGE, COMP_TYPE_SEYAN, COMP_TYPE_WARRIOR,
    SV_COMPANION, TICKS,
};

use crate::db::CharacterRecord;
use crate::world::World;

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
        if self.cached_goal == Some(goal) {
            if let Some(&(nx, ny)) = self.cached_path.front() {
                if (nx - self.x).abs().max((ny - self.y).abs()) <= 1
                    && !world.map.is_blocked(nx, ny)
                    && !blocked(nx, ny)
                {
                    return self.cached_path.pop_front();
                }
            }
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
            let target = world
                .npcs
                .iter()
                .enumerate()
                .filter(|(_, n)| {
                    n.is_alive()
                        && n.is_hostile
                        && (!defensive
                            || n.target_player_cn == Some(owner_cn)
                            || n.target_player_cn == Some(comp_cn))
                        && (n.x - owner.x).abs().max((n.y - owner.y).abs()) <= scan_range
                        && world.map.has_los(self.x, self.y, n.x, n.y, |bx, by| {
                            world.tile_blocks_sight(bx, by)
                        })
                })
                .min_by_key(|(_, n)| (n.x - self.x).abs().max((n.y - self.y).abs()))
                .map(|(i, n)| (i, n.x, n.y));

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
        if dist_owner > 2 {
            if let Some((nx, ny)) = self.next_step_cached(world, owner, (owner.x, owner.y)) {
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
}
