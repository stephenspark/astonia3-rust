//! Live Zone 1 simulation: NPC & item spawning from `.map` + templates, stat derivation,
//! melee combat, spells, monster AI/loot/respawn, doors, chests, teleporters, and shops.

use std::collections::HashMap;

use astonia_proto::{
    dir_from_delta, exp2level, skill_raise_cost, ticks_from_legacy, WorldRates, AC_ATTACK1,
    AC_ATTACK2, AC_BLESS_SELF, AC_FLASH, AC_FREEZE, AC_HEAL_SELF, AC_IDLE, AC_MAGICSHIELD,
    AC_PULSE, AC_USE, AC_WALK, AC_WARCRY, BAG_START, CEF_BALL, CEF_BLESS, CEF_EXPLODE,
    CEF_FIREBALL, CEF_FIRERING, CEF_FLASH, CEF_FREEZE, CEF_HEAL, CEF_PULSE, CEF_PULSEBACK,
    CEF_SHIELD, CEF_STRIKE, CEF_WARCRY, CF_HASNAME, CF_IMMORTAL, CF_NOATTACK, CF_PLAYERLIKE,
    IF_AXE, IF_BEYONDBOUNDS, IF_BEYONDMAXMOD, IF_DAGGER, IF_DEPOT, IF_DOOR, IF_MONEY, IF_MOVEBLOCK,
    IF_NODEPOT, IF_NOENHANCE, IF_QUEST, IF_SIGHTBLOCK, IF_STAFF, IF_STEPACTION, IF_SWORD, IF_TAKE,
    IF_TWOHAND, IF_WEAR, INVENTORYSIZE, MAXDEPOT, MF_RESTAREA, PROF_TABLE, P_ALCHEMIST, P_ASSASSIN,
    P_ATHLETE, P_DARK, P_HERBALIST, P_LIGHT, P_TRADER, SKILL_TABLE, STORESIZE, TICKS, V_AGI,
    V_ARMOR, V_ATTACK, V_BARTER, V_BLESS, V_BODYCONTROL, V_DAGGER, V_ENDURANCE, V_FIREBALL,
    V_FLASH, V_FREEZE, V_HAND, V_HEAL, V_HP, V_INT, V_MAGICSHIELD, V_MANA, V_MAX, V_MEDITATE,
    V_PARRY, V_PULSE, V_RAGE, V_REGENERATE, V_SPEED, V_STAFF, V_STR, V_SURROUND, V_SWORD,
    V_TACTICS, V_TWOHAND, V_WEAPON, V_WIS, WN_RHAND,
};

use crate::db::CharacterRecord;
use crate::items::{can_equip, starter_inventory, ItemInstance};
use crate::map::WorldMap;
use crate::templates::{CharTemplate, TemplateCatalog};

pub const SPAWN_X: i32 = 126;
pub const SPAWN_Y: i32 = 178;
pub const NPC_CN_BASE: u16 = 500;

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct WorldNpc {
    pub cn: u16,
    pub template_key: String,
    pub name: String,
    pub description: String,
    pub sprite: u32,
    pub flags: u64,
    pub home_x: i32,
    pub home_y: i32,
    pub x: i32,
    pub y: i32,
    pub dir: u8,
    pub level: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub mana: i32,
    pub max_mana: i32,
    pub attack_skill: i32,
    pub parry_skill: i32,
    pub weapon_dmg: i32,
    pub armor: i32,
    pub fireball_skill: i32,
    pub flash_skill: i32,
    pub freeze_skill: i32,
    pub heal_skill: i32,
    pub is_helper: bool,
    pub is_hostile: bool,
    pub is_merchant: bool,
    pub wares: Vec<ItemInstance>,
    pub loot_templates: Vec<String>,
    pub aggro_dist: i32,
    pub stop_dist: i32,
    pub respawn_ticks: u32,
    pub dead_until_tick: Option<u32>,
    pub action: u8,
    pub duration: u8,
    pub step: u8,
    pub action_end_tick: u32,
    pub cooldown_until_tick: u32,
    pub frozen_until_tick: u32,
    pub stunned_until_tick: u32,
    pub target_player_cn: Option<u16>,
}

impl WorldNpc {
    pub fn is_alive(&self) -> bool {
        self.dead_until_tick.is_none()
    }

    pub fn is_friendly(&self) -> bool {
        self.is_merchant
            || (self.flags & (CF_NOATTACK | CF_IMMORTAL | CF_PLAYERLIKE)) != 0
            || !self.is_hostile
    }

    pub fn pk_status(&self) -> u8 {
        if self.is_friendly() {
            6
        } else {
            0
        }
    }

    pub fn hp_pct(&self) -> u8 {
        ((self.hp.max(0) * 255) / self.max_hp.max(1)).clamp(0, 255) as u8
    }

    pub fn mana_pct(&self) -> u8 {
        if self.max_mana <= 0 {
            0
        } else {
            ((self.mana.max(0) * 255) / self.max_mana.max(1)).clamp(0, 255) as u8
        }
    }
}

#[derive(Clone, Debug)]
pub struct WorldItem {
    pub item: ItemInstance,
    pub is_door_open: bool,
    pub closed_sprite: u32,
    pub decay_at_tick: Option<u32>,
    pub chest_nr: Option<u8>,
    pub auto_close_at_tick: Option<u32>,
    pub respawn_at_tick: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerIntent {
    Idle,
    MoveTo(i32, i32),
    AttackNpc(u16),
    TakeItem(i32, i32),
    UseItem(i32, i32),
    DropItem(i32, i32),
    OpenMerchant(u16),
    GiveNpc(u16),
}

pub struct NpcAttackEvent {
    pub player_cn: u16,
    pub npc_name: String,
    pub dmg: i32,
}

#[derive(Clone, Debug)]
pub struct ActiveEffect {
    pub nr: i32,
    pub words: [i32; 8],
    pub word_count: usize,
    pub expires_at_tick: u32,
    pub tile: Option<(i32, i32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepActionOutcome {
    Message(String),
    Teleport { area: u16, x: i32, y: i32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldUseOutcome {
    None,
    Messages(Vec<String>),
    Teleport { area: u16, x: i32, y: i32, msg: String },
    OpenTeleportMap,
    OpenDepot,
    ShrineUsed(String),
}

pub struct World {
    pub map: WorldMap,
    pub templates: TemplateCatalog,
    pub npcs: Vec<WorldNpc>,
    pub items: HashMap<(i32, i32), WorldItem>,
    pub npc_pos: HashMap<(i32, i32), usize>,
    pub chest_cooldowns: HashMap<(i64, u8), u32>,
    pub effects: Vec<ActiveEffect>,
    next_effect_nr: i32,
    next_npc_cn: u16,
    rng_state: u64,
}

impl World {
    pub fn from_map_and_templates(map: WorldMap, templates: TemplateCatalog) -> Self {
        let mut world = Self {
            map,
            templates,
            npcs: Vec::new(),
            items: HashMap::new(),
            npc_pos: HashMap::new(),
            chest_cooldowns: HashMap::new(),
            effects: Vec::new(),
            next_effect_nr: 1,
            next_npc_cn: NPC_CN_BASE,
            rng_state: 0x9E37_79B9_7F4A_7C15,
        };

        let char_spawns = world.map.char_spawns.clone();
        for sp in char_spawns {
            world.spawn_npc(&sp.template, sp.x, sp.y);
        }

        let item_spawns = world.map.item_spawns.clone();
        for sp in item_spawns {
            if let Some(tpl) = world.templates.items.get(&sp.template) {
                let inst = ItemInstance::from_template(tpl);
                let chest_nr = if inst.driver == 5 { inst.drdata.first().copied() } else { None };
                world.items.insert(
                    (sp.x, sp.y),
                    WorldItem {
                        closed_sprite: inst.sprite,
                        item: inst,
                        is_door_open: false,
                        decay_at_tick: None,
                        chest_nr,
                        auto_close_at_tick: None,
                        respawn_at_tick: None,
                    },
                );
            }
        }

        // Ensure James exists in the starting courtyard even on minimal/empty maps.
        if !world.npcs.iter().any(|n| n.name.eq_ignore_ascii_case("James")) {
            let tpl =
                world.templates.chars.get("knight_castle_james").cloned().unwrap_or_else(|| {
                    CharTemplate {
                        key: "knight_castle_james".into(),
                        name: "James".into(),
                        description: "Courtyard Quartermaster.".into(),
                        sprite: 86,
                        flags: CF_NOATTACK | CF_IMMORTAL | CF_HASNAME,
                        ..CharTemplate::default()
                    }
                });
            world.spawn_npc_from_template(&tpl, 122, 183);
        }

        world
    }

    pub fn next_rand(&mut self) -> u32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        (x >> 16) as u32
    }

    fn alloc_effect_nr(&mut self) -> i32 {
        let nr = self.next_effect_nr;
        self.next_effect_nr = if nr >= 0x3FFF_FFFF { 1 } else { nr + 1 };
        nr
    }

    pub fn spawn_char_effect(
        &mut self,
        ef_type: i32,
        payload: &[i32],
        expires_at_tick: u32,
    ) -> i32 {
        let nr = self.alloc_effect_nr();
        let mut words = [0i32; 8];
        words[0] = nr;
        words[1] = ef_type;
        let n = payload.len().min(6);
        words[2..(n + 2)].copy_from_slice(&payload[..n]);
        self.effects.push(ActiveEffect {
            nr,
            words,
            word_count: 2 + n,
            expires_at_tick,
            tile: None,
        });
        nr
    }

    pub fn spawn_tile_effect(
        &mut self,
        x: i32,
        y: i32,
        type_and_payload: &[i32],
        expires_at_tick: u32,
    ) -> i32 {
        let nr = self.alloc_effect_nr();
        let mut words = [0i32; 8];
        words[0] = nr;
        let n = type_and_payload.len().min(7);
        words[1..(n + 1)].copy_from_slice(&type_and_payload[..n]);
        self.effects.push(ActiveEffect {
            nr,
            words,
            word_count: 1 + n,
            expires_at_tick,
            tile: Some((x, y)),
        });
        nr
    }

    pub fn tick_effects(&mut self, tick: u32) {
        self.effects.retain(|e| tick < e.expires_at_tick);
    }

    #[inline]
    pub fn tile_blocks_sight(&self, x: i32, y: i32) -> bool {
        self.items.get(&(x, y)).map(|wi| (wi.item.flags & IF_SIGHTBLOCK) != 0).unwrap_or(false)
    }

    fn open_door_at(&mut self, tx: i32, ty: i32, tick: u32) -> bool {
        let Some(wi) = self.items.get_mut(&(tx, ty)) else {
            return false;
        };
        if wi.item.driver != 2 && (wi.item.flags & IF_DOOR) == 0 {
            return false;
        }
        if wi.is_door_open && (wi.item.flags & IF_MOVEBLOCK) == 0 {
            return false;
        }
        wi.is_door_open = true;
        wi.item.sprite = wi.closed_sprite.saturating_add(1);
        wi.item.flags &= !(IF_MOVEBLOCK | IF_SIGHTBLOCK);
        wi.auto_close_at_tick = Some(tick + 15 * TICKS);
        true
    }

    /// Trigger an `IF_STEPACTION` floor item when a player steps onto `(x, y)`.
    pub fn trigger_step_action(&mut self, x: i32, y: i32, tick: u32) -> Option<StepActionOutcome> {
        let (flags, driver, drdata) = {
            let wi = self.items.get(&(x, y))?;
            (wi.item.flags, wi.item.driver, wi.item.drdata.clone())
        };
        if (flags & IF_STEPACTION) == 0 {
            return None;
        }
        if driver == 6 && drdata.len() >= 2 {
            let tx = drdata[0] as i32;
            let ty = drdata[1] as i32;
            if self.open_door_at(tx, ty, tick) {
                return Some(StepActionOutcome::Message(
                    "You hear a heavy mechanism click open nearby.".into(),
                ));
            }
            return None;
        }
        if driver == 10 && drdata.len() >= 4 {
            let tx = u16::from_le_bytes([drdata[0], drdata[1]]) as i32;
            let ty = u16::from_le_bytes([drdata[2], drdata[3]]) as i32;
            let area =
                if drdata.len() >= 6 { u16::from_le_bytes([drdata[4], drdata[5]]) } else { 0 };
            if (1..255).contains(&tx) && (1..255).contains(&ty) {
                return Some(StepActionOutcome::Teleport { area, x: tx, y: ty });
            }
        }
        None
    }

    /// Periodically fire `driver == 3` ball traps at players standing along their firing line.
    /// Returns `(player_cn, damage)` pairs for hits.
    pub fn tick_balltraps(&mut self, tick: u32, targets: &[(u16, i32, i32)]) -> Vec<(u16, i32)> {
        if targets.is_empty() {
            return Vec::new();
        }
        let mut trap_hits: Vec<(u16, i32, i32, i32)> = Vec::new();
        for (&(ix, iy), wi) in &self.items {
            if wi.item.driver != 3 || wi.item.drdata.len() < 3 {
                continue;
            }
            let dx = wi.item.drdata[0] as i32 - 128;
            let dy = wi.item.drdata[1] as i32 - 128;
            if dx == 0 && dy == 0 {
                continue;
            }
            let power = (wi.item.drdata[2] as i32).max(12);
            let ex = ix + dx;
            let ey = iy + dy;
            let min_x = ix.min(ex) - 1;
            let max_x = ix.max(ex) + 1;
            let min_y = iy.min(ey) - 1;
            let max_y = iy.max(ey) + 1;
            let seg_len_sq = (dx * dx + dy * dy) as f32;

            for &(cn, px, py) in targets {
                if px < min_x || px > max_x || py < min_y || py > max_y {
                    continue;
                }
                let t = (((px - ix) * dx + (py - iy) * dy) as f32 / seg_len_sq).clamp(0.0, 1.0);
                let proj_x = ix as f32 + t * dx as f32;
                let proj_y = iy as f32 + t * dy as f32;
                let dist_sq = (px as f32 - proj_x).powi(2) + (py as f32 - proj_y).powi(2);
                if dist_sq <= 1.25 {
                    let dmg = (power / 2).clamp(8, 120);
                    trap_hits.push((cn, px, py, dmg));
                    break;
                }
            }
        }
        let mut out = Vec::with_capacity(trap_hits.len());
        for (cn, px, py, dmg) in trap_hits {
            self.spawn_tile_effect(px, py, &[CEF_EXPLODE, 1, 2], tick + TICKS / 2);
            out.push((cn, dmg));
        }
        out
    }

    /// Auto-close expired doors and regrow harvested herbs/berries/mushrooms.
    pub fn tick_world_items(&mut self, tick: u32) {
        for wi in self.items.values_mut() {
            if let Some(close_at) = wi.auto_close_at_tick {
                if tick >= close_at && wi.is_door_open {
                    wi.is_door_open = false;
                    wi.item.sprite = wi.closed_sprite;
                    wi.item.flags |= IF_MOVEBLOCK | IF_SIGHTBLOCK;
                    wi.auto_close_at_tick = None;
                }
            }
            if let Some(respawn_at) = wi.respawn_at_tick {
                if tick >= respawn_at {
                    wi.item.sprite = wi.closed_sprite;
                    wi.respawn_at_tick = None;
                }
            }
        }
    }

    pub fn has_key(ch: &CharacterRecord, key_id: u32) -> bool {
        if key_id == 0 {
            return true;
        }
        if ch.citem.as_ref().map(|i| i.id == key_id).unwrap_or(false) {
            return true;
        }
        ch.inventory.iter().any(|o| o.as_ref().map(|i| i.id == key_id).unwrap_or(false))
    }

    pub fn learn_or_raise_prof(
        ch: &mut CharacterRecord,
        prof_id: usize,
        rates: &WorldRates,
        bless_bonus: i16,
    ) -> Result<String, String> {
        let Some(meta) = PROF_TABLE.iter().find(|p| p.id == prof_id) else {
            return Err("Unknown profession.".into());
        };
        if prof_id == P_LIGHT && ch.prof[P_DARK] > 0 {
            return Err("Cannot learn Light while knowing Dark.".into());
        }
        if prof_id == P_DARK && ch.prof[P_LIGHT] > 0 {
            return Err("Cannot learn Dark while knowing Light.".into());
        }
        let cur = ch.prof[prof_id];
        if cur >= meta.max_level {
            return Err(format!("{} is already at max level ({}).", meta.name, meta.max_level));
        }
        let cost = (meta.base_cost as u32) * 100 * (cur as u32 + 1);
        let avail = ch.exp.saturating_sub(ch.exp_used);
        if avail < cost {
            return Err(format!(
                "Need {cost} EXP to train {} (you have {avail} available).",
                meta.name
            ));
        }
        ch.exp_used = ch.exp_used.saturating_add(cost);
        ch.prof[prof_id] = cur + 1;
        Self::recalc_char_stats(ch, rates, bless_bonus);
        Ok(format!("\u{00B0}c2Trained {} to {} (-{cost} EXP).", meta.name, ch.prof[prof_id]))
    }

    pub fn depot_swap(ch: &mut CharacterRecord, slot: usize) -> Result<(), String> {
        if slot >= MAXDEPOT {
            return Err("Invalid depot slot.".into());
        }
        if let Some(ref ci) = ch.citem {
            if (ci.flags & IF_NODEPOT) != 0 {
                return Err("You cannot store that item in your depot.".into());
            }
        }
        let old = ch.depot[slot].take();
        ch.depot[slot] = ch.citem.take();
        ch.citem = old;
        Ok(())
    }

    pub fn depot_fast_move(ch: &mut CharacterRecord, slot: usize) -> Result<String, String> {
        if slot >= MAXDEPOT {
            return Err("Invalid depot slot.".into());
        }
        if ch.depot[slot].is_some() {
            if let Some(bag_slot) = Self::find_free_bag_slot(ch) {
                let item = ch.depot[slot].take().unwrap();
                let name = item.name.clone();
                ch.inventory[bag_slot] = Some(item);
                return Ok(format!("Withdrew {name} from depot."));
            }
            return Err("Your backpack is full.".into());
        }
        if let Some(ref ci) = ch.citem {
            if (ci.flags & IF_NODEPOT) != 0 {
                return Err("You cannot store that item in your depot.".into());
            }
            let item = ch.citem.take().unwrap();
            let name = item.name.clone();
            ch.depot[slot] = Some(item);
            return Ok(format!("Stored {name} in depot."));
        }
        Err("Nothing in that depot slot.".into())
    }

    pub fn spawn_npc(&mut self, template_key: &str, x: i32, y: i32) -> Option<u16> {
        let tpl = self.templates.chars.get(template_key)?.clone();
        Some(self.spawn_npc_from_template(&tpl, x, y))
    }

    pub fn spawn_npc_from_template(&mut self, tpl: &CharTemplate, x: i32, y: i32) -> u16 {
        let cn = self.next_npc_cn;
        self.next_npc_cn = self.next_npc_cn.saturating_add(1);

        let mut weapon_dmg = 0i32;
        let mut armor = 0i32;
        for (_, item_key) in &tpl.worn {
            if let Some(it) = self.templates.items.get(item_key) {
                for &(mi, mv) in &it.mods {
                    if mi == V_WEAPON as i16 {
                        weapon_dmg += mv as i32;
                    } else if mi == V_ARMOR as i16 {
                        armor += mv as i32;
                    }
                }
            }
        }
        // Parse `weapon_spell_N` / `armor_spell_N` bonuses from monster templates.
        for sp in &tpl.spells {
            if let Some(n) = sp.strip_prefix("weapon_spell_").and_then(|s| s.parse::<i32>().ok()) {
                weapon_dmg = weapon_dmg.max(n);
            } else if let Some(n) =
                sp.strip_prefix("armor_spell_").and_then(|s| s.parse::<i32>().ok())
            {
                armor = armor.max(n * 8);
            }
        }

        let str_v = tpl.base_values[V_STR] as i32;
        let agi_v = tpl.base_values[V_AGI] as i32;
        let int_v = tpl.base_values[V_INT] as i32;
        let base_avg = (int_v + agi_v + str_v) / 5;
        let attack_skill = (tpl.base_values[V_ATTACK] as i32 + base_avg).max(1);
        let parry_skill = (tpl.base_values[V_PARRY] as i32 + base_avg).max(1);
        let max_hp = (tpl.base_values[V_HP] as i32).max(6);
        let max_mana = (tpl.base_values[V_MANA] as i32).max(0);
        let level = ((max_hp + attack_skill + parry_skill) / 4).clamp(1, 120);

        let is_merchant = tpl.driver == 6;
        let is_hostile =
            tpl.is_aggressive() && (tpl.flags & (CF_NOATTACK | CF_IMMORTAL | CF_PLAYERLIKE)) == 0;
        let is_helper = tpl.is_helper();
        let fireball_skill = tpl.base_values[V_FIREBALL] as i32;
        let flash_skill = tpl.base_values[V_FLASH] as i32;
        let freeze_skill = tpl.base_values[V_FREEZE] as i32;
        let heal_skill = tpl.base_values[V_HEAL] as i32;

        let mut wares = Vec::new();
        let mut loot_templates = Vec::new();
        if is_merchant {
            for k in &tpl.items {
                if let Some(it) = self.templates.items.get(k) {
                    wares.push(ItemInstance::from_template(it));
                }
            }
        } else {
            loot_templates = tpl.items.clone();
        }

        let respawn_ticks =
            if tpl.respawn > 0 { tpl.respawn.saturating_mul(TICKS) } else { 45 * TICKS };

        let idx = self.npcs.len();
        self.npcs.push(WorldNpc {
            cn,
            template_key: tpl.key.clone(),
            name: if tpl.name.is_empty() { tpl.key.clone() } else { tpl.name.clone() },
            description: tpl.description.clone(),
            sprite: tpl.sprite,
            flags: tpl.flags,
            home_x: x,
            home_y: y,
            x,
            y,
            dir: tpl.initial_dir(),
            level,
            hp: max_hp,
            max_hp,
            mana: max_mana,
            max_mana,
            attack_skill,
            parry_skill,
            weapon_dmg,
            armor,
            fireball_skill,
            flash_skill,
            freeze_skill,
            heal_skill,
            is_helper,
            is_hostile,
            is_merchant,
            wares,
            loot_templates,
            aggro_dist: tpl.aggro_dist(),
            stop_dist: tpl.stop_dist(),
            respawn_ticks,
            dead_until_tick: None,
            action: AC_IDLE,
            duration: 1,
            step: 0,
            action_end_tick: 0,
            cooldown_until_tick: 0,
            frozen_until_tick: 0,
            stunned_until_tick: 0,
            target_player_cn: None,
        });
        self.npc_pos.insert((x, y), idx);
        cn
    }

    pub fn npc_idx_by_cn(&self, cn: u16) -> Option<usize> {
        self.npcs.iter().position(|n| n.cn == cn)
    }

    pub fn npc_by_cn(&self, cn: u16) -> Option<&WorldNpc> {
        self.npcs.iter().find(|n| n.cn == cn)
    }

    #[cfg(test)]
    pub fn is_tile_blocked(&self, x: i32, y: i32, ignore_cn: Option<u16>) -> bool {
        if self.map.is_blocked(x, y) {
            return true;
        }
        if let Some(wi) = self.items.get(&(x, y)) {
            if (wi.item.flags & IF_MOVEBLOCK) != 0 && !wi.is_door_open {
                return true;
            }
        }
        if let Some(&idx) = self.npc_pos.get(&(x, y)) {
            let npc = &self.npcs[idx];
            if npc.is_alive() && ignore_cn != Some(npc.cn) {
                return true;
            }
        }
        false
    }

    pub fn ensure_starter_gear(&self, ch: &mut CharacterRecord) {
        if !ch.has_saved_inventory {
            ch.inventory = starter_inventory(ch.class_id, &self.templates);
            ch.has_saved_inventory = true;
        }
    }

    pub fn find_nearby_quest_npc(&self, x: i32, y: i32, npc_name: &str, max_dist: i32) -> bool {
        self.npcs.iter().any(|n| {
            n.is_alive()
                && n.name.eq_ignore_ascii_case(npc_name)
                && (n.x - x).abs() + (n.y - y).abs() <= max_dist
        })
    }

    pub fn find_free_bag_slot(ch: &CharacterRecord) -> Option<usize> {
        (BAG_START..INVENTORYSIZE).find(|&s| ch.inventory.get(s).and_then(|o| o.as_ref()).is_none())
    }

    /// Recompute `eff_values[0..43]`, `max_hp`, `max_endurance`, `max_mana`, and `level`.
    pub fn recalc_char_stats(ch: &mut CharacterRecord, rates: &WorldRates, bless_bonus: i16) {
        let mut eff = ch.base_values;

        // Add worn equipment modifiers (positive `mod_index`).
        for slot in 0..12 {
            if let Some(item) = ch.inventory.get(slot).and_then(|o| o.as_ref()) {
                for &(mi, mv) in &item.mods {
                    if mi >= 0 && (mi as usize) < V_MAX && mv != 0 {
                        eff[mi as usize] = eff[mi as usize].saturating_add(mv);
                    }
                }
            }
        }

        // Apply Bless to core attributes.
        if bless_bonus > 0 {
            for attr in [V_WIS, V_INT, V_AGI, V_STR] {
                eff[attr] = eff[attr].saturating_add(bless_bonus);
            }
        }

        // Add skill base attribute contributions (`(b1 + b2 + b3) / 5`).
        for v in 0..V_MAX {
            let meta = &SKILL_TABLE[v];
            if meta.base1 >= 0 && ch.base_values[v] > 0 {
                let sum = eff[meta.base1 as usize] as i32
                    + eff[meta.base2 as usize] as i32
                    + eff[meta.base3 as usize] as i32;
                eff[v] = eff[v].saturating_add((sum / 5) as i16);
            }
        }

        // Live World Rates speed bonus + Athlete profession speed bonus.
        eff[V_SPEED] = eff[V_SPEED]
            .saturating_add(rates.player_speed_bonus as i16)
            .saturating_add(ch.prof[P_ATHLETE] as i16 * 3);

        ch.eff_values = eff;
        ch.max_hp = (eff[V_HP] as i32).max(10);
        ch.max_endurance = (eff[V_ENDURANCE] as i32).max(10);
        ch.max_mana = (eff[V_MANA] as i32).max(0);
        ch.hp = ch.hp.clamp(0, ch.max_hp);
        ch.endurance = ch.endurance.clamp(0, ch.max_endurance);
        ch.mana = ch.mana.clamp(0, ch.max_mana);
        ch.lifeshield =
            ch.lifeshield.clamp(0, (eff[V_MAGICSHIELD] as i32 * 2).max(ch.lifeshield).max(0));
        ch.level = exp2level(ch.exp);
    }

    pub fn raise_skill(
        ch: &mut CharacterRecord,
        v: usize,
        rates: &WorldRates,
        bless_bonus: i16,
    ) -> Result<String, String> {
        if v >= V_MAX {
            return Err("Invalid skill.".into());
        }
        let meta = &SKILL_TABLE[v];
        if meta.cost == 0 || ch.base_values[v] <= 0 {
            return Err("That skill cannot be raised.".into());
        }
        if ch.base_values[v] as u32 >= rates.skill_max {
            return Err(format!("{} is already at the cap ({}).", meta.name, rates.skill_max));
        }
        let seyan = ch.base_values[V_ATTACK] > 0 && ch.base_values[V_BLESS] > 0;
        let cost = skill_raise_cost(v, ch.base_values[v] as i32, seyan);
        let avail = ch.exp.saturating_sub(ch.exp_used);
        if avail < cost {
            return Err(format!(
                "Need {cost} EXP to raise {} (you have {avail} available).",
                meta.name
            ));
        }
        ch.exp_used = ch.exp_used.saturating_add(cost);
        ch.base_values[v] += 1;
        Self::recalc_char_stats(ch, rates, bless_bonus);
        Ok(format!("\u{00B0}c2Raised {} to {} (-{cost} EXP).", meta.name, ch.base_values[v]))
    }

    pub fn swap_item(
        ch: &mut CharacterRecord,
        slot: usize,
        rates: &WorldRates,
        bless_bonus: i16,
    ) -> Result<(), String> {
        if slot >= INVENTORYSIZE {
            return Err("Invalid slot.".into());
        }
        // Reject spells range (12..30)
        if (12..BAG_START).contains(&slot) {
            return Err("Cannot place items in spell slots.".into());
        }
        if slot < 12 {
            if let Some(ref citem) = ch.citem {
                can_equip(citem, slot, &ch.inventory, &ch.base_values, ch.level, ch.class_id)?;
            }
        }
        let old = ch.inventory[slot].take();
        ch.inventory[slot] = ch.citem.take();
        ch.citem = old;
        Self::recalc_char_stats(ch, rates, bless_bonus);
        Ok(())
    }

    pub fn enhance_item_with_orb(
        target: &mut ItemInstance,
        orb: &ItemInstance,
    ) -> Result<String, String> {
        if (target.flags & IF_WEAR) == 0 {
            return Err("Orbs can only enhance wearable equipment.".into());
        }
        if (target.flags & IF_NOENHANCE) != 0 {
            return Err("This item resists enhancement.".into());
        }
        if orb.drdata.is_empty() {
            return Err("That orb holds no enchantment.".into());
        }
        let skill_v = orb.drdata[0] as usize;
        if skill_v >= V_MAX {
            return Err("Invalid orb enchantment.".into());
        }
        let amount = orb.drdata.get(1).copied().unwrap_or(3).max(1) as i16;
        let cap = if (target.flags & IF_BEYONDMAXMOD) != 0 { 50 } else { 20 };

        // Check existing positive modifier slot for the same skill.
        for (mi, mv) in target.mods.iter_mut() {
            if *mi == skill_v as i16 && *mv > 0 {
                if *mv >= cap && skill_v != V_ARMOR && skill_v != V_WEAPON {
                    return Err(format!(
                        "{} is already at the modifier cap (+{cap}).",
                        SKILL_TABLE[skill_v].name
                    ));
                }
                let next = if skill_v == V_ARMOR || skill_v == V_WEAPON {
                    mv.saturating_add(amount)
                } else {
                    mv.saturating_add(amount).min(cap)
                };
                let added = next - *mv;
                *mv = next;
                return Ok(format!(
                    "\u{00B0}c2Enhanced {}: +{added} {} (total +{next}).",
                    target.name, SKILL_TABLE[skill_v].name
                ));
            }
        }

        let pos_count = target.mods.iter().filter(|&&(mi, mv)| mi >= 0 && mv > 0).count();
        let max_mods = if (target.flags & IF_BEYONDBOUNDS) != 0 { 5 } else { 3 };
        if pos_count >= max_mods {
            return Err("This item cannot hold any more modifiers.".into());
        }
        let Some(slot) = target.mods.iter_mut().find(|s| s.0 == 0 && s.1 == 0) else {
            return Err("This item has no free modifier slots.".into());
        };
        let applied =
            if skill_v == V_ARMOR || skill_v == V_WEAPON { amount } else { amount.min(cap) };
        *slot = (skill_v as i16, applied);
        Ok(format!("\u{00B0}c2Enhanced {}: +{applied} {}!", target.name, SKILL_TABLE[skill_v].name))
    }

    pub fn enhance_item_with_metal(
        target: &mut ItemInstance,
        metal: &ItemInstance,
    ) -> Result<String, String> {
        if (target.flags & IF_WEAR) == 0 {
            return Err("Silver and Gold can only enhance wearable equipment.".into());
        }
        if (target.flags & IF_NOENHANCE) != 0 {
            return Err("This item resists enhancement.".into());
        }
        let kind = metal.drdata.first().copied().unwrap_or(1);
        let units = if metal.drdata.len() >= 5 {
            u32::from_le_bytes([metal.drdata[1], metal.drdata[2], metal.drdata[3], metal.drdata[4]])
                .max(1)
        } else {
            1
        };
        let (label, boost) = if kind == 2 {
            ("Gilded", ((units / 25).max(1) * 2).min(8) as i16)
        } else {
            ("Silvered", (units / 25).clamp(1, 4) as i16)
        };

        let mut applied_desc = String::new();
        for (mi, mv) in target.mods.iter_mut() {
            if *mi == V_WEAPON as i16 && *mv > 0 {
                *mv = mv.saturating_add(boost);
                applied_desc = format!("+{boost} Weapon");
                break;
            }
            if *mi == V_ARMOR as i16 && *mv > 0 {
                let arm_add = boost.saturating_mul(10);
                *mv = mv.saturating_add(arm_add);
                applied_desc = format!("+{:.2} Armor", arm_add as f32 / 20.0);
                break;
            }
        }
        if applied_desc.is_empty() {
            if let Some((mi, mv)) = target.mods.iter_mut().find(|(mi, mv)| *mi >= 0 && *mv > 0) {
                *mv = mv.saturating_add(boost);
                applied_desc = format!("+{boost} {}", SKILL_TABLE[*mi as usize].name);
            } else if let Some(slot) = target.mods.iter_mut().find(|s| s.0 == 0 && s.1 == 0) {
                *slot = (V_HP as i16, boost);
                applied_desc = format!("+{boost} Hitpoints");
            }
        }
        let tag = format!(" ({label})");
        if !target.description.contains(&tag) {
            target.description.push_str(&tag);
        }
        Ok(format!("\u{00B0}c2{label} {} ({applied_desc})!", target.name))
    }

    pub fn brew_potion(
        ch: &mut CharacterRecord,
        recipe: &str,
        templates: &TemplateCatalog,
    ) -> Result<String, String> {
        let kind = match recipe.trim().to_ascii_lowercase().as_str() {
            "heal" | "healing" | "hp" => "healing",
            "mana" | "mp" => "mana",
            "combo" | "both" => "combo",
            _ => return Err("Recipes: /brew healing | /brew mana | /brew combo (needs 1 empty flask + 1 alc_* herb).".into()),
        };
        let flask_slot = ch.inventory.iter().enumerate().find_map(|(i, o)| {
            o.as_ref().and_then(|it| {
                (it.driver == 32 || it.template_key.starts_with("empty_potion")).then_some(i)
            })
        });
        let Some(fslot) = flask_slot else {
            return Err("You need an Empty Potion flask in your backpack.".into());
        };
        let ing_slot = ch.inventory.iter().enumerate().find_map(|(i, o)| {
            o.as_ref().and_then(|it| {
                (i != fslot && (it.template_key.starts_with("alc_") || it.id == 0x0100_0043))
                    .then_some(i)
            })
        });
        let ing_in_citem = ing_slot.is_none()
            && ch
                .citem
                .as_ref()
                .map(|it| it.template_key.starts_with("alc_") || it.id == 0x0100_0043)
                .unwrap_or(false);
        if ing_slot.is_none() && !ing_in_citem {
            return Err("You need a gathered herb/berry/mushroom (alc_*) to brew.".into());
        }
        let alch = ch.prof[P_ALCHEMIST];
        let tier = if alch >= 15 {
            3
        } else if alch >= 5 {
            2
        } else {
            1
        };
        let out_key = format!("{kind}_potion{tier}");
        let Some(tpl) = templates.items.get(&out_key) else {
            return Err(format!("Potion template '{out_key}' not found."));
        };
        let potion = ItemInstance::from_template(tpl);
        let name = potion.name.clone();
        if let Some(islot) = ing_slot {
            ch.inventory[islot] = None;
        } else {
            ch.citem = None;
        }
        ch.inventory[fslot] = Some(potion);
        Ok(format!("\u{00B0}c2Brewed {name} (Tier {tier})!"))
    }

    pub fn use_inventory_item(
        ch: &mut CharacterRecord,
        slot: usize,
        templates: &TemplateCatalog,
    ) -> Result<(String, bool), String> {
        if slot >= INVENTORYSIZE {
            return Err("Invalid slot.".into());
        }
        let Some(item) = ch.inventory[slot].clone() else {
            return Err("No item in that slot.".into());
        };
        // Interactive orb / metal enhancement: bag orb/metal + held wearable on cursor.
        if item.driver == 83 {
            let Some(mut target) = ch.citem.take() else {
                return Err("Hold a piece of equipment on your cursor, then use the orb.".into());
            };
            match Self::enhance_item_with_orb(&mut target, &item) {
                Ok(msg) => {
                    ch.citem = Some(target);
                    ch.inventory[slot] = None;
                    return Ok((msg, false));
                }
                Err(e) => {
                    ch.citem = Some(target);
                    return Err(e);
                }
            }
        }
        if item.driver == 61 {
            let Some(mut target) = ch.citem.take() else {
                return Err("Hold a piece of equipment on your cursor, then use the metal.".into());
            };
            match Self::enhance_item_with_metal(&mut target, &item) {
                Ok(msg) => {
                    ch.citem = Some(target);
                    ch.inventory[slot] = None;
                    return Ok((msg, false));
                }
                Err(e) => {
                    ch.citem = Some(target);
                    return Err(e);
                }
            }
        }
        // Interactive alchemy brewing: use empty flask while holding an alc_* ingredient.
        if item.driver == 32 {
            if let Some(ref ing) = ch.citem {
                if ing.template_key.starts_with("alc_") || ing.id == 0x0100_0043 {
                    let recipe = if ing.template_key.contains("mushroom") {
                        "healing"
                    } else if ing.template_key.contains("berry") {
                        "combo"
                    } else {
                        "mana"
                    };
                    return Self::brew_potion(ch, recipe, templates).map(|m| (m, false));
                }
            }
            return Err("Hold an herb/berry/mushroom or use /brew healing|mana|combo.".into());
        }
        // Potions (driver == 1): drdata = [size, hp, mana, endurance]
        if item.driver == 1 && item.drdata.len() >= 4 {
            let size = item.drdata[0];
            let d_hp = item.drdata[1] as i32;
            let d_mana = item.drdata[2] as i32;
            let d_end = item.drdata[3] as i32;
            ch.hp = (ch.hp + d_hp).min(ch.max_hp);
            ch.mana = (ch.mana + d_mana).min(ch.max_mana);
            ch.endurance = (ch.endurance + d_end).min(ch.max_endurance);
            let empty_key = format!("empty_potion{}", size.clamp(1, 3));
            ch.inventory[slot] = templates.items.get(&empty_key).map(ItemInstance::from_template);
            return Ok((format!("\u{00B0}c2You drink the {}.", item.name), false));
        }
        // Recall scrolls (name contains "Recall")
        if item.name.to_ascii_lowercase().contains("recall") {
            ch.x = SPAWN_X;
            ch.y = SPAWN_Y;
            ch.inventory[slot] = None;
            return Ok(("\u{00B0}c5A warm light carries you back to the courtyard.".into(), true));
        }
        Err(format!("You cannot use {}.", item.name))
    }

    pub fn player_take_item(
        &mut self,
        ch: &mut CharacterRecord,
        x: i32,
        y: i32,
    ) -> Result<String, String> {
        let Some(wi) = self.items.get(&(x, y)) else {
            return Err("Nothing to take there.".into());
        };
        if (wi.item.flags & IF_TAKE) == 0 && (wi.item.flags & IF_MONEY) == 0 {
            return Err("You cannot pick that up.".into());
        }
        if (wi.item.flags & IF_MONEY) != 0 {
            let val = wi.item.value;
            let removed = self.items.remove(&(x, y)).unwrap();
            ch.gold = ch.gold.saturating_add(val);
            return Ok(format!("\u{00B0}c2Picked up {} gold.", removed.item.value));
        }
        if ch.citem.is_none() {
            let removed = self.items.remove(&(x, y)).unwrap();
            let name = removed.item.name.clone();
            ch.citem = Some(removed.item);
            return Ok(format!("Picked up {name}."));
        }
        if let Some(slot) = Self::find_free_bag_slot(ch) {
            let removed = self.items.remove(&(x, y)).unwrap();
            let name = removed.item.name.clone();
            ch.inventory[slot] = Some(removed.item);
            return Ok(format!("Picked up {name}."));
        }
        Err("Your backpack is full.".into())
    }

    pub fn player_drop_item(
        &mut self,
        ch: &mut CharacterRecord,
        x: i32,
        y: i32,
        tick: u32,
    ) -> Result<String, String> {
        let Some(item) = ch.citem.clone() else {
            return Err("You are not holding an item.".into());
        };
        if (item.flags & IF_QUEST) != 0 {
            return Err("You cannot drop a quest item.".into());
        }
        if self.map.is_blocked(x, y) || self.items.contains_key(&(x, y)) {
            return Err("You cannot drop that here.".into());
        }
        ch.citem = None;
        let name = item.name.clone();
        self.items.insert(
            (x, y),
            WorldItem {
                closed_sprite: item.sprite,
                item,
                is_door_open: false,
                decay_at_tick: Some(tick + 5 * 60 * TICKS),
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        Ok(format!("Dropped {name}."))
    }

    /// Interact with a world item (doors, chests, teleporters, depots, transport pads, signs).
    pub fn use_world_item(
        &mut self,
        ch: &mut CharacterRecord,
        x: i32,
        y: i32,
        rates: &WorldRates,
        tick: u32,
    ) -> WorldUseOutcome {
        let Some(wi) = self.items.get_mut(&(x, y)) else {
            return WorldUseOutcome::None;
        };
        // Depot storage box (IF_DEPOT)
        if (wi.item.flags & IF_DEPOT) != 0 {
            return WorldUseOutcome::OpenDepot;
        }
        // Teleport Network pad (driver == 18)
        if wi.item.driver == 18 {
            return WorldUseOutcome::OpenTeleportMap;
        }
        // World Shrines (driver == 112 or name contains "shrine")
        if wi.item.driver == 112 || wi.item.name.to_ascii_lowercase().contains("shrine") {
            let nr = wi.item.drdata.first().copied().unwrap_or(((x.abs() + y.abs()) % 64) as u8)
                as usize;
            let word = (nr / 32).min(7);
            let bit = 1u32 << (nr & 31);
            if (ch.shrine_used[word] & bit) != 0 {
                return WorldUseOutcome::Messages(vec![
                    "You have already received this shrine's blessing.".into(),
                ]);
            }
            ch.shrine_used[word] |= bit;
            let exp_gain = 250u32.saturating_mul(rates.exp_multiplier);
            ch.exp = ch.exp.saturating_add(exp_gain);
            if ch.class_id == 2 {
                ch.base_values[V_MANA] = ch.base_values[V_MANA].saturating_add(1);
            } else {
                ch.base_values[V_HP] = ch.base_values[V_HP].saturating_add(1);
            }
            Self::recalc_char_stats(ch, rates, 0);
            ch.hp = ch.max_hp;
            ch.mana = ch.max_mana;
            ch.endurance = ch.max_endurance;
            return WorldUseOutcome::ShrineUsed(format!(
                "\u{00B0}c2The shrine blesses you! +{exp_gain} EXP, +1 base power, vitals restored."
            ));
        }
        // Doors (driver == 2 or IF_DOOR) with optional key ID check & auto-close timer.
        if wi.item.driver == 2 || (wi.item.flags & IF_DOOR) != 0 {
            if !wi.is_door_open && wi.item.drdata.len() >= 5 {
                let key_id = u32::from_le_bytes([
                    wi.item.drdata[1],
                    wi.item.drdata[2],
                    wi.item.drdata[3],
                    wi.item.drdata[4],
                ]);
                if key_id != 0 && !Self::has_key(ch, key_id) {
                    return WorldUseOutcome::Messages(vec![
                        "The door is locked. You need the matching key.".into(),
                    ]);
                }
            }
            wi.is_door_open = !wi.is_door_open;
            if wi.is_door_open {
                wi.item.sprite = wi.closed_sprite.saturating_add(1);
                wi.item.flags &= !(IF_MOVEBLOCK | IF_SIGHTBLOCK);
                if wi.item.drdata.get(5).copied().unwrap_or(0) != 0 {
                    wi.auto_close_at_tick = Some(tick + 15 * TICKS);
                }
            } else {
                wi.item.sprite = wi.closed_sprite;
                wi.item.flags |= IF_MOVEBLOCK | IF_SIGHTBLOCK;
                wi.auto_close_at_tick = None;
            }
            return WorldUseOutcome::None;
        }
        // Herbalist gathering: flowers, berries, mushrooms (`driver == 33`, `crt_*` -> `alc_*`).
        if wi.item.driver == 33 {
            if wi.respawn_at_tick.is_some() {
                return WorldUseOutcome::Messages(vec!["Nothing left to pick here yet.".into()]);
            }
            let alc_key = wi.item.template_key.replacen("crt_", "alc_", 1);
            let picked =
                self.templates.items.get(&alc_key).map(ItemInstance::from_template).unwrap_or_else(
                    || {
                        let mut c = wi.item.clone();
                        c.flags |= IF_TAKE;
                        c
                    },
                );
            let name = picked.name.clone();
            if let Some(slot) = Self::find_free_bag_slot(ch) {
                ch.inventory[slot] = Some(picked);
            } else if ch.citem.is_none() {
                ch.citem = Some(picked);
            } else {
                return WorldUseOutcome::Messages(vec!["Your backpack is full.".into()]);
            }
            let herb_lvl = ch.prof[P_HERBALIST] as u32;
            let cd_secs = 60u32.saturating_sub(herb_lvl * 2).max(15);
            wi.respawn_at_tick = Some(tick + cd_secs * TICKS);
            return WorldUseOutcome::Messages(vec![format!("\u{00B0}c2You picked {name}!")]);
        }
        // Chests (driver == 5) with optional key ID check.
        if wi.item.driver == 5 {
            if wi.item.drdata.len() >= 5 {
                let key_id = u32::from_le_bytes([
                    wi.item.drdata[1],
                    wi.item.drdata[2],
                    wi.item.drdata[3],
                    wi.item.drdata[4],
                ]);
                if key_id != 0 && !Self::has_key(ch, key_id) {
                    return WorldUseOutcome::Messages(vec![
                        "The chest is locked. You need the matching key.".into(),
                    ]);
                }
            }
            let nr = wi.chest_nr.unwrap_or(0);
            if let Some(&ready) = self.chest_cooldowns.get(&(ch.id, nr)) {
                if tick < ready {
                    return WorldUseOutcome::Messages(vec!["The chest is empty.".into()]);
                }
            }
            self.chest_cooldowns.insert((ch.id, nr), tick + 5 * 60 * TICKS);
            let treasure_key = format!("treasure_{nr}");
            if let Some(tpl) = self.templates.items.get(&treasure_key) {
                let inst = ItemInstance::from_template(tpl);
                let name = inst.name.clone();
                if let Some(slot) = Self::find_free_bag_slot(ch) {
                    ch.inventory[slot] = Some(inst);
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c2You found {name} inside the chest!"
                    )]);
                } else if ch.citem.is_none() {
                    ch.citem = Some(inst);
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c2You found {name} inside the chest!"
                    )]);
                }
            }
            let gold = 25u32.saturating_mul(rates.gold_multiplier);
            ch.gold = ch.gold.saturating_add(gold);
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c2You found {gold} gold in the chest!"
            )]);
        }
        // Intra-zone & cross-zone teleporter (driver == 10, drdata = [x_lo, x_hi, y_lo, y_hi, area_lo, area_hi])
        if wi.item.driver == 10 && wi.item.drdata.len() >= 4 {
            let tx = u16::from_le_bytes([wi.item.drdata[0], wi.item.drdata[1]]) as i32;
            let ty = u16::from_le_bytes([wi.item.drdata[2], wi.item.drdata[3]]) as i32;
            let area = if wi.item.drdata.len() >= 6 {
                u16::from_le_bytes([wi.item.drdata[4], wi.item.drdata[5]])
            } else {
                0
            };
            if (1..255).contains(&tx) && (1..255).contains(&ty) {
                let target_area = if area == 0 { ch.area_id } else { area };
                return WorldUseOutcome::Teleport {
                    area: target_area,
                    x: tx,
                    y: ty,
                    msg: "\u{00B0}c5You step through the passage.".into(),
                };
            }
            return WorldUseOutcome::Messages(vec!["That passage appears sealed.".into()]);
        }
        // Wall switch / lever (`driver == 6`) that opens a linked door at `(drdata[0], drdata[1])`.
        if wi.item.driver == 6 && wi.item.drdata.len() >= 2 {
            let tx = wi.item.drdata[0] as i32;
            let ty = wi.item.drdata[1] as i32;
            if self.open_door_at(tx, ty, tick) {
                return WorldUseOutcome::Messages(vec![
                    "You pull the lever and hear a door unlock nearby.".into(),
                ]);
            }
            return WorldUseOutcome::Messages(vec![
                "The lever clicks, but nothing seems to happen.".into(),
            ]);
        }
        // Ball trap (`driver == 3`) manual inspection.
        if wi.item.driver == 3 {
            return WorldUseOutcome::Messages(vec![
                "An ancient magical trap hums with volatile energy.".into(),
            ]);
        }
        // Signs / generic readable objects
        if !wi.item.description.is_empty() {
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c5{}: \u{00B0}c0{}",
                wi.item.name, wi.item.description
            )]);
        }
        WorldUseOutcome::None
    }

    pub fn kill_npc(
        &mut self,
        idx: usize,
        ch: &mut CharacterRecord,
        rates: &WorldRates,
        tick: u32,
    ) -> (Vec<String>, String, String) {
        let mut msgs = Vec::new();
        let (x, y, name, tpl_key, lvl, respawn, loot_key) = {
            let npc = &mut self.npcs[idx];
            npc.hp = 0;
            npc.dead_until_tick = Some(tick + npc.respawn_ticks);
            npc.target_player_cn = None;
            npc.action = AC_IDLE;
            let lk = npc.loot_templates.first().cloned();
            (
                npc.x,
                npc.y,
                npc.name.clone(),
                npc.template_key.clone(),
                npc.level,
                npc.respawn_ticks,
                lk,
            )
        };
        self.npc_pos.remove(&(x, y));
        let _ = respawn;

        let base_exp = (lvl as u32).max(1) * 35;
        let exp_gain = base_exp.saturating_mul(rates.exp_multiplier);
        let base_gold = (lvl as u32).max(1) * 6;
        let gold_gain = base_gold.saturating_mul(rates.gold_multiplier);

        let old_lvl = ch.level;
        ch.exp = ch.exp.saturating_add(exp_gain);
        ch.gold = ch.gold.saturating_add(gold_gain);
        Self::recalc_char_stats(ch, rates, 0);

        msgs.push(format!("\u{00B0}c2You defeated {name}! +{exp_gain} EXP, +{gold_gain} Gold."));
        if ch.level > old_lvl {
            msgs.push(format!("\u{00B0}c5Congratulations! You reached level {}!", ch.level));
        }

        if !self.items.contains_key(&(x, y)) {
            let mut drop_key = loot_key;
            if drop_key.is_none() && (self.next_rand() % 100) < 35 {
                let pool: &[&str] = if lvl <= 5 {
                    &["healing_potion1", "mana_potion1", "combo_potion1", "silver"]
                } else if lvl <= 15 {
                    &[
                        "healing_potion2",
                        "mana_potion2",
                        "silver100",
                        "sword2q2",
                        "armor2q2",
                        "hitpoint_orb5",
                        "attack_orb5",
                    ]
                } else {
                    &[
                        "healing_potion3",
                        "mana_potion3",
                        "gold100",
                        "bless_orb5",
                        "parry_orb5",
                        "tactics_orb5",
                    ]
                };
                let pick = (self.next_rand() as usize) % pool.len();
                drop_key = Some(pool[pick].to_string());
            }
            if let Some(lk) = drop_key {
                if let Some(tpl) = self.templates.items.get(&lk) {
                    let inst = ItemInstance::from_template(tpl);
                    if (inst.flags & IF_TAKE) != 0 {
                        msgs.push(format!("{} dropped {}.", name, inst.name));
                        self.items.insert(
                            (x, y),
                            WorldItem {
                                closed_sprite: inst.sprite,
                                item: inst,
                                is_door_open: false,
                                decay_at_tick: Some(tick + 5 * 60 * TICKS),
                                chest_nr: None,
                                auto_close_at_tick: None,
                                respawn_at_tick: None,
                            },
                        );
                    }
                }
            }
        }
        (msgs, name, tpl_key)
    }

    /// Compute effective weapon skill bonus from equipped weapon flags.
    pub fn weapon_skill_value(ch: &CharacterRecord) -> i32 {
        let flags =
            ch.inventory.get(WN_RHAND).and_then(|o| o.as_ref()).map(|i| i.flags).unwrap_or(0);
        if (flags & IF_DAGGER) != 0 {
            ch.eff_values[V_DAGGER] as i32
        } else if (flags & IF_STAFF) != 0 {
            ch.eff_values[V_STAFF] as i32
        } else if (flags & (IF_SWORD | IF_AXE)) != 0 {
            ch.eff_values[V_SWORD] as i32
        } else if (flags & IF_TWOHAND) != 0 {
            ch.eff_values[V_TWOHAND] as i32
        } else {
            ch.eff_values[V_HAND] as i32
        }
    }

    /// Melee attack from player `ch` against NPC with `target_cn`.
    /// Integrates weapon-type skill, `V_TACTICS`, `V_BODYCONTROL`, `V_SURROUND` cleave,
    /// `V_RAGE` bonus, and `P_ASSASSIN` backstab bonus.
    pub fn player_melee_attack(
        &mut self,
        ch: &mut CharacterRecord,
        target_cn: u16,
        rage: &mut i32,
        rates: &WorldRates,
        tick: u32,
    ) -> (Vec<String>, u8, Vec<(String, String)>) {
        let Some(idx) = self.npc_idx_by_cn(target_cn) else {
            return (vec![], AC_IDLE, vec![]);
        };
        if !self.npcs[idx].is_alive() || self.npcs[idx].is_friendly() {
            return (vec!["You cannot attack that.".into()], AC_IDLE, vec![]);
        }
        let (nx, ny) = (self.npcs[idx].x, self.npcs[idx].y);
        ch.dir = dir_from_delta(nx - ch.x, ny - ch.y);
        let attack_anim = if (tick & 1) == 0 { AC_ATTACK1 } else { AC_ATTACK2 };

        let atk_bonus = match ch.fight_mode {
            1 => 4,  // aggressive
            2 => -3, // defensive
            _ => 0,
        };
        let wep_skill = Self::weapon_skill_value(ch);
        let tactics = ch.eff_values[V_TACTICS] as i32 / 3;
        let rage_bonus = if ch.eff_values[V_RAGE] > 0 { (*rage / 10).min(20) } else { 0 };
        let assassin_bonus = ch.prof[P_ASSASSIN] as i32 * 2;
        let atk = ch.eff_values[V_ATTACK] as i32
            + wep_skill / 2
            + tactics
            + rage_bonus
            + assassin_bonus
            + atk_bonus;
        let def = self.npcs[idx].parry_skill;
        let roll = (self.next_rand() % 100) as i32;
        let hit_chance = (60 + (atk - def) * 3).clamp(15, 95);
        let mut msgs = Vec::new();
        let mut kills = Vec::new();

        if roll < hit_chance {
            let body_bonus = ch.eff_values[V_BODYCONTROL] as i32 / 4;
            let dmg_raw = 3
                + ch.eff_values[V_WEAPON] as i32 / 2
                + ch.eff_values[V_STR] as i32 / 5
                + body_bonus
                + rage_bonus / 2;
            let mitigated = dmg_raw - self.npcs[idx].armor / 25;
            let dmg = mitigated.max(1);
            self.npcs[idx].hp = (self.npcs[idx].hp - dmg).max(0);
            self.npcs[idx].target_player_cn = Some(ch.id as u16);

            // Helper aggro: alert nearby friendly allies of the victim.
            if self.npcs[idx].is_helper {
                for other in &mut self.npcs {
                    if other.is_alive()
                        && other.is_hostile
                        && (other.x - nx).abs().max((other.y - ny).abs()) <= 5
                    {
                        other.target_player_cn = Some(ch.id as u16);
                    }
                }
            }

            let npc_name = self.npcs[idx].name.clone();
            msgs.push(format!("You hit {npc_name} for {dmg} damage."));
            if self.npcs[idx].hp <= 0 {
                let (kmsgs, kname, ktpl) = self.kill_npc(idx, ch, rates, tick);
                msgs.extend(kmsgs);
                kills.push((kname, ktpl));
            }

            // Build Rage in combat when the player knows `V_RAGE`.
            if ch.eff_values[V_RAGE] > 0 {
                *rage = (*rage + 8).min(ch.eff_values[V_RAGE] as i32 * 4).min(120);
            }
        }

        // Surround Hit cleave against adjacent hostile enemies to the sides.
        let surround_skill = ch.eff_values[V_SURROUND] as i32;
        if surround_skill > 0 {
            let cleave_dmg = (2 + surround_skill / 4 + ch.eff_values[V_WEAPON] as i32 / 4).max(1);
            let adj_hostiles: Vec<usize> = self
                .npcs
                .iter()
                .enumerate()
                .filter(|(i, n)| {
                    *i != idx
                        && n.is_alive()
                        && n.is_hostile
                        && (n.x - ch.x).abs().max((n.y - ch.y).abs()) <= 1
                })
                .take(2)
                .map(|(i, _)| i)
                .collect();
            for sidx in adj_hostiles {
                let (smsgs, sk) =
                    self.damage_npc_magic(sidx, ch, cleave_dmg, "Surround Hit", rates, tick);
                msgs.extend(smsgs);
                if let Some(k) = sk {
                    kills.push(k);
                }
            }
        }

        (msgs, attack_anim, kills)
    }

    pub fn damage_npc_magic(
        &mut self,
        idx: usize,
        ch: &mut CharacterRecord,
        dmg: i32,
        spell_name: &str,
        rates: &WorldRates,
        tick: u32,
    ) -> (Vec<String>, Option<(String, String)>) {
        let name = self.npcs[idx].name.clone();
        let d = dmg.max(1);
        self.npcs[idx].hp = (self.npcs[idx].hp - d).max(0);
        let mut msgs = vec![format!("\u{00B0}c5Your {spell_name} hits {name} for {d} damage.")];
        if self.npcs[idx].hp <= 0 {
            let (kmsgs, kname, ktpl) = self.kill_npc(idx, ch, rates, tick);
            msgs.extend(kmsgs);
            (msgs, Some((kname, ktpl)))
        } else {
            (msgs, None)
        }
    }

    pub fn shop_buy_price(item: &ItemInstance, barter: i16, trader_prof: u8) -> u32 {
        let base = item.value.max(10) as f32;
        let discount = (barter.max(0) as f32 * 0.005 + trader_prof as f32 * 0.01).min(0.45);
        (base * (1.2 - discount)).round().max(1.0) as u32
    }

    pub fn shop_sell_price(item: &ItemInstance, barter: i16, trader_prof: u8) -> u32 {
        let base = item.value as f32;
        let bonus = (barter.max(0) as f32 * 0.004 + trader_prof as f32 * 0.01).min(0.35);
        (base * (0.4 + bonus)).round().max(1.0) as u32
    }

    /// Tick all NPCs: respawn, action expiry, hostile aggro/movement/melee.
    /// Returns melee hits against online players as `NpcAttackEvent`.
    pub fn tick_npcs(
        &mut self,
        tick: u32,
        players: &[(u16, i32, i32)], // (session_cn, x, y)
    ) -> Vec<NpcAttackEvent> {
        let mut attacks = Vec::new();
        let player_positions: std::collections::HashSet<(i32, i32)> =
            players.iter().map(|&(_, px, py)| (px, py)).collect();

        for idx in 0..self.npcs.len() {
            // Respawn dead NPCs
            if let Some(dead_until) = self.npcs[idx].dead_until_tick {
                if tick >= dead_until {
                    let (hx, hy) = (self.npcs[idx].home_x, self.npcs[idx].home_y);
                    if !self.npc_pos.contains_key(&(hx, hy))
                        && !player_positions.contains(&(hx, hy))
                    {
                        self.npcs[idx].dead_until_tick = None;
                        self.npcs[idx].x = hx;
                        self.npcs[idx].y = hy;
                        self.npcs[idx].hp = self.npcs[idx].max_hp;
                        self.npcs[idx].mana = self.npcs[idx].max_mana;
                        self.npcs[idx].action = AC_IDLE;
                        self.npcs[idx].target_player_cn = None;
                        self.npc_pos.insert((hx, hy), idx);
                    }
                }
                continue;
            }

            if self.npcs[idx].action != AC_IDLE && tick >= self.npcs[idx].action_end_tick {
                self.npcs[idx].action = AC_IDLE;
                self.npcs[idx].duration = 1;
            }

            if !self.npcs[idx].is_hostile {
                continue;
            }
            if tick < self.npcs[idx].frozen_until_tick || tick < self.npcs[idx].stunned_until_tick {
                continue;
            }
            if tick < self.npcs[idx].cooldown_until_tick {
                continue;
            }

            let (nx, ny) = (self.npcs[idx].x, self.npcs[idx].y);
            let (hx, hy) = (self.npcs[idx].home_x, self.npcs[idx].home_y);
            let aggro = self.npcs[idx].aggro_dist;
            let stop_d = self.npcs[idx].stop_dist;

            // Find closest player within aggro range (and within leash range from home).
            let target = players
                .iter()
                .filter_map(|&(pcn, px, py)| {
                    let dist = (px - nx).abs().max((py - ny).abs());
                    let leash = (px - hx).abs().max((py - hy).abs());
                    if dist <= aggro && leash <= stop_d {
                        Some((dist, pcn, px, py))
                    } else {
                        None
                    }
                })
                .min_by_key(|t| t.0);

            if let Some((dist, pcn, px, py)) = target {
                self.npcs[idx].dir = dir_from_delta(px - nx, py - ny);
                // Caster monster AI: heal when wounded, or cast Fireball/Lightning at range.
                if self.npcs[idx].heal_skill > 0
                    && self.npcs[idx].mana >= 3
                    && self.npcs[idx].hp * 100 < self.npcs[idx].max_hp * 45
                {
                    let heal = (4 + self.npcs[idx].heal_skill / 2)
                        .min(self.npcs[idx].max_hp - self.npcs[idx].hp);
                    self.npcs[idx].hp += heal;
                    self.npcs[idx].mana -= 3;
                    let d = ticks_from_legacy(12);
                    self.npcs[idx].action = AC_HEAL_SELF;
                    self.npcs[idx].duration = d as u8;
                    self.npcs[idx].action_end_tick = tick + d;
                    self.npcs[idx].cooldown_until_tick = tick + ticks_from_legacy(36);
                    let ncn = self.npcs[idx].cn as i32;
                    self.spawn_char_effect(
                        CEF_HEAL,
                        &[ncn, tick as i32],
                        tick + ticks_from_legacy(24),
                    );
                    continue;
                }
                if (self.npcs[idx].fireball_skill > 0 || self.npcs[idx].flash_skill > 0)
                    && self.npcs[idx].mana >= 3
                    && (2..=5).contains(&dist)
                {
                    let use_fire = self.npcs[idx].fireball_skill >= self.npcs[idx].flash_skill;
                    let skill_val = if use_fire {
                        self.npcs[idx].fireball_skill
                    } else {
                        self.npcs[idx].flash_skill
                    };
                    let dmg = (3 + skill_val / 3).max(2);
                    self.npcs[idx].mana -= 3;
                    let d = ticks_from_legacy(12);
                    self.npcs[idx].action = if use_fire { AC_ATTACK1 } else { AC_FLASH };
                    self.npcs[idx].duration = d as u8;
                    self.npcs[idx].action_end_tick = tick + d;
                    self.npcs[idx].cooldown_until_tick = tick + ticks_from_legacy(34);
                    let ncn = self.npcs[idx].cn as i32;
                    if use_fire {
                        self.spawn_tile_effect(
                            px,
                            py,
                            &[CEF_EXPLODE, tick as i32, 59000],
                            tick + ticks_from_legacy(18),
                        );
                    } else {
                        self.spawn_char_effect(
                            CEF_STRIKE,
                            &[ncn, px, py],
                            tick + ticks_from_legacy(14),
                        );
                    }
                    attacks.push(NpcAttackEvent {
                        player_cn: pcn,
                        npc_name: self.npcs[idx].name.clone(),
                        dmg,
                    });
                    continue;
                }
                if dist <= 1 {
                    let dmg = (2 + self.npcs[idx].weapon_dmg / 3 + self.npcs[idx].level / 3).max(1);
                    let d = ticks_from_legacy(12);
                    self.npcs[idx].action = AC_ATTACK1;
                    self.npcs[idx].duration = d as u8;
                    self.npcs[idx].action_end_tick = tick + d;
                    self.npcs[idx].cooldown_until_tick = tick + ticks_from_legacy(24);
                    attacks.push(NpcAttackEvent {
                        player_cn: pcn,
                        npc_name: self.npcs[idx].name.clone(),
                        dmg,
                    });
                } else {
                    let dx = (px - nx).signum();
                    let dy = (py - ny).signum();
                    let tx = nx + dx;
                    let ty = ny + dy;
                    if !self.map.is_blocked(tx, ty)
                        && !self.npc_pos.contains_key(&(tx, ty))
                        && !player_positions.contains(&(tx, ty))
                    {
                        self.npc_pos.remove(&(nx, ny));
                        self.npcs[idx].x = tx;
                        self.npcs[idx].y = ty;
                        let d = ticks_from_legacy(10);
                        self.npcs[idx].action = AC_WALK;
                        self.npcs[idx].duration = d as u8;
                        self.npcs[idx].action_end_tick = tick + d;
                        self.npcs[idx].cooldown_until_tick = tick + ticks_from_legacy(14);
                        self.npc_pos.insert((tx, ty), idx);
                    }
                }
            } else if (nx, ny) != (hx, hy) {
                // Walk gently back home.
                let dx = (hx - nx).signum();
                let dy = (hy - ny).signum();
                let tx = nx + dx;
                let ty = ny + dy;
                if !self.map.is_blocked(tx, ty)
                    && !self.npc_pos.contains_key(&(tx, ty))
                    && !player_positions.contains(&(tx, ty))
                {
                    self.npc_pos.remove(&(nx, ny));
                    self.npcs[idx].x = tx;
                    self.npcs[idx].y = ty;
                    self.npcs[idx].dir = dir_from_delta(dx, dy);
                    let d = ticks_from_legacy(12);
                    self.npcs[idx].action = AC_WALK;
                    self.npcs[idx].duration = d as u8;
                    self.npcs[idx].action_end_tick = tick + d;
                    self.npcs[idx].cooldown_until_tick = tick + ticks_from_legacy(16);
                    self.npc_pos.insert((tx, ty), idx);
                }
            }
        }

        // Decay dropped player items
        self.items.retain(|_, wi| match wi.decay_at_tick {
            Some(at) => tick < at,
            None => true,
        });

        attacks
    }

    pub fn cast_spell(
        &mut self,
        ch: &mut CharacterRecord,
        caster_cn: u16,
        spell: SpellCast,
        rates: &WorldRates,
        tick: u32,
        bless_state: &mut Option<(u32, i16)>,
    ) -> (Vec<String>, u8, Vec<(String, String)>) {
        let mut msgs = Vec::new();
        let mut kills = Vec::new();
        match spell {
            SpellCast::Heal => {
                if ch.eff_values[V_HEAL] <= 0 {
                    return (vec!["You do not know the Heal spell.".into()], AC_IDLE, kills);
                }
                let missing = (ch.max_hp - ch.hp).max(0);
                if missing == 0 {
                    return (vec!["You are already at full health.".into()], AC_IDLE, kills);
                }
                let cost = (missing / 4).max(2).min(ch.mana);
                if ch.mana < 2 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                let heal = (ch.eff_values[V_HEAL] as i32 * 2).min(missing).max(2);
                ch.mana -= cost;
                ch.hp = (ch.hp + heal).min(ch.max_hp);
                self.spawn_char_effect(
                    CEF_HEAL,
                    &[caster_cn as i32, tick as i32],
                    tick + ticks_from_legacy(12),
                );
                msgs.push(format!("\u{00B0}c2Heal restores +{heal} HP (-{cost} mana)."));
                (msgs, AC_HEAL_SELF, kills)
            }
            SpellCast::Bless => {
                if ch.eff_values[V_BLESS] <= 0 {
                    return (vec!["You do not know the Bless spell.".into()], AC_IDLE, kills);
                }
                if ch.mana < 2 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                ch.mana -= 2;
                let bonus = (ch.eff_values[V_BLESS] / 4).max(2);
                let until = tick + 120 * TICKS;
                *bless_state = Some((until, bonus));
                Self::recalc_char_stats(ch, rates, bonus);
                self.spawn_char_effect(
                    CEF_BLESS,
                    &[caster_cn as i32, tick as i32, until as i32, bonus as i32],
                    until,
                );
                msgs.push(format!("\u{00B0}c2Blessed! +{bonus} to attributes for 2 minutes."));
                (msgs, AC_BLESS_SELF, kills)
            }
            SpellCast::MagicShield => {
                if ch.eff_values[V_MAGICSHIELD] <= 0 {
                    return (vec!["You do not know Magic Shield.".into()], AC_IDLE, kills);
                }
                let max_ls = ch.eff_values[V_MAGICSHIELD] as i32 * 2;
                let need = (max_ls - ch.lifeshield).max(0);
                if need == 0 || ch.mana < 1 {
                    return (
                        vec!["Magic Shield is already full or out of mana.".into()],
                        AC_IDLE,
                        kills,
                    );
                }
                let mana_cost = ((need + 1) / 2).min(ch.mana);
                let gain = (mana_cost * 2).min(need);
                ch.mana -= mana_cost;
                ch.lifeshield += gain;
                self.spawn_char_effect(
                    CEF_SHIELD,
                    &[caster_cn as i32, tick as i32],
                    tick + ticks_from_legacy(18),
                );
                msgs.push(format!("\u{00B0}c2Magic Shield raised by +{gain} (-{mana_cost} mana)."));
                (msgs, AC_MAGICSHIELD, kills)
            }
            SpellCast::Fireball { x, y, target_cn } => {
                if ch.eff_values[V_FIREBALL] <= 0 {
                    return (vec!["You do not know Fire.".into()], AC_IDLE, kills);
                }
                if ch.mana < 3 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                let (raw_tx, raw_ty) = if let Some(cn) = target_cn {
                    let Some(npc) = self.npc_by_cn(cn) else {
                        return (vec!["Invalid target.".into()], AC_IDLE, kills);
                    };
                    (npc.x, npc.y)
                } else {
                    (x, y)
                };
                // Clamp projectile range to 16 tiles and trace ray so Fireball never passes through walls.
                let tx = raw_tx.clamp(ch.x - 16, ch.x + 16);
                let ty = raw_ty.clamp(ch.y - 16, ch.y + 16);
                let (ix, iy, hit_wall) =
                    self.map.trace_ray_until_blocked(ch.x, ch.y, tx, ty, |bx, by| {
                        self.tile_blocks_sight(bx, by)
                    });
                ch.mana -= 3;
                if (ix, iy) != (ch.x, ch.y) {
                    let dist = (ix - ch.x).abs().max((iy - ch.y).abs()) as u32;
                    let flight = ticks_from_legacy(dist.clamp(2, 16));
                    self.spawn_char_effect(
                        CEF_FIREBALL,
                        &[tick as i32, ch.x, ch.y, ix, iy],
                        tick + flight,
                    );
                }
                self.spawn_tile_effect(
                    ix,
                    iy,
                    &[CEF_EXPLODE, tick as i32, 50450],
                    tick + ticks_from_legacy(10),
                );
                let dmg = 6 + ch.eff_values[V_FIREBALL] as i32;
                let targets: Vec<usize> = self
                    .npcs
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        n.is_alive()
                            && !n.is_friendly()
                            && (n.x - ix).abs().max((n.y - iy).abs()) <= 2
                            && self
                                .map
                                .has_los(ix, iy, n.x, n.y, |bx, by| self.tile_blocks_sight(bx, by))
                    })
                    .map(|(i, _)| i)
                    .collect();
                for idx in targets {
                    let (dmsgs, k) = self.damage_npc_magic(idx, ch, dmg, "Fireball", rates, tick);
                    msgs.extend(dmsgs);
                    if let Some(ki) = k {
                        kills.push(ki);
                    }
                }
                if msgs.is_empty() {
                    if hit_wall {
                        msgs.push("Your Fireball slams into a wall.".into());
                    } else {
                        msgs.push("Your Fireball erupts harmlessly.".into());
                    }
                }
                (msgs, AC_ATTACK1, kills)
            }
            SpellCast::Ball { x, y, target_cn } => {
                if ch.eff_values[V_FLASH] <= 0 {
                    return (vec!["You do not know Lightning.".into()], AC_IDLE, kills);
                }
                if ch.mana < 3 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                let (raw_tx, raw_ty) = if let Some(cn) = target_cn {
                    let Some(npc) = self.npc_by_cn(cn) else {
                        return (vec!["Invalid target.".into()], AC_IDLE, kills);
                    };
                    (npc.x, npc.y)
                } else {
                    (x, y)
                };
                let tx = raw_tx.clamp(ch.x - 16, ch.x + 16);
                let ty = raw_ty.clamp(ch.y - 16, ch.y + 16);
                let (ix, iy, hit_wall) =
                    self.map.trace_ray_until_blocked(ch.x, ch.y, tx, ty, |bx, by| {
                        self.tile_blocks_sight(bx, by)
                    });
                ch.mana -= 3;
                if (ix, iy) != (ch.x, ch.y) {
                    let dist = (ix - ch.x).abs().max((iy - ch.y).abs()) as u32;
                    let flight = ticks_from_legacy((dist * 2).clamp(4, 24));
                    self.spawn_char_effect(
                        CEF_BALL,
                        &[tick as i32, ch.x, ch.y, ix, iy],
                        tick + flight,
                    );
                }
                let dmg = 5 + ch.eff_values[V_FLASH] as i32;
                let targets: Vec<(usize, u16)> = self
                    .npcs
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        n.is_alive()
                            && !n.is_friendly()
                            && (n.x - ix).abs().max((n.y - iy).abs()) <= 2
                            && self
                                .map
                                .has_los(ix, iy, n.x, n.y, |bx, by| self.tile_blocks_sight(bx, by))
                    })
                    .map(|(i, n)| (i, n.cn))
                    .collect();
                for (idx, ncn) in targets {
                    self.spawn_char_effect(
                        CEF_STRIKE,
                        &[ncn as i32, ix, iy],
                        tick + ticks_from_legacy(14),
                    );
                    let (dmsgs, k) =
                        self.damage_npc_magic(idx, ch, dmg, "Lightning Ball", rates, tick);
                    msgs.extend(dmsgs);
                    if let Some(ki) = k {
                        kills.push(ki);
                    }
                }
                if msgs.is_empty() {
                    if hit_wall {
                        msgs.push("Your Lightning Ball fizzles against a wall.".into());
                    } else {
                        msgs.push("Your Lightning Ball dissipates.".into());
                    }
                }
                (msgs, AC_FLASH, kills)
            }
            SpellCast::Flash => {
                if ch.eff_values[V_FLASH] <= 0 {
                    return (vec!["You do not know Lightning.".into()], AC_IDLE, kills);
                }
                if ch.mana < 3 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                ch.mana -= 3;
                self.spawn_char_effect(
                    CEF_FLASH,
                    &[caster_cn as i32],
                    tick + ticks_from_legacy(18),
                );
                let dmg = 5 + ch.eff_values[V_FLASH] as i32;
                let targets: Vec<(usize, u16)> = self
                    .npcs
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        n.is_alive()
                            && !n.is_friendly()
                            && (n.x - ch.x).abs().max((n.y - ch.y).abs()) <= 3
                            && self.map.has_los(ch.x, ch.y, n.x, n.y, |bx, by| {
                                self.tile_blocks_sight(bx, by)
                            })
                    })
                    .map(|(i, n)| (i, n.cn))
                    .collect();
                for (idx, ncn) in targets {
                    self.spawn_char_effect(
                        CEF_STRIKE,
                        &[ncn as i32, ch.x, ch.y],
                        tick + ticks_from_legacy(14),
                    );
                    let (dmsgs, k) = self.damage_npc_magic(idx, ch, dmg, "Lightning", rates, tick);
                    msgs.extend(dmsgs);
                    if let Some(ki) = k {
                        kills.push(ki);
                    }
                }
                if msgs.is_empty() {
                    msgs.push("Lightning crackles around you.".into());
                }
                (msgs, AC_FLASH, kills)
            }
            SpellCast::Freeze => {
                if ch.eff_values[V_FREEZE] <= 0 {
                    return (vec!["You do not know Freeze.".into()], AC_IDLE, kills);
                }
                if ch.mana < 2 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                ch.mana -= 2;
                let until = tick + 6 * TICKS;
                let mut frozen_cns = Vec::new();
                for npc in &mut self.npcs {
                    if npc.is_alive()
                        && !npc.is_friendly()
                        && (npc.x - ch.x).abs().max((npc.y - ch.y).abs()) <= 3
                    {
                        let blocked = {
                            let nx = npc.x;
                            let ny = npc.y;
                            !self.map.has_los(ch.x, ch.y, nx, ny, |bx, by| {
                                self.items
                                    .get(&(bx, by))
                                    .map(|wi| (wi.item.flags & IF_SIGHTBLOCK) != 0)
                                    .unwrap_or(false)
                            })
                        };
                        if !blocked {
                            npc.frozen_until_tick = until;
                            frozen_cns.push(npc.cn);
                        }
                    }
                }
                let count = frozen_cns.len();
                for ncn in frozen_cns {
                    self.spawn_char_effect(
                        CEF_FREEZE,
                        &[ncn as i32, tick as i32, until as i32],
                        until,
                    );
                }
                msgs.push(format!("\u{00B0}c5Freeze locks {count} nearby enemy(s) in ice!"));
                (msgs, AC_FREEZE, kills)
            }
            SpellCast::Warcry => {
                if ch.endurance < 4 {
                    return (vec!["Not enough endurance.".into()], AC_IDLE, kills);
                }
                ch.endurance -= 4;
                let until = tick + 3 * TICKS;
                self.spawn_char_effect(
                    CEF_WARCRY,
                    &[caster_cn as i32, until as i32],
                    tick + ticks_from_legacy(36),
                );
                let mut stunned_cns = Vec::new();
                for npc in &mut self.npcs {
                    if npc.is_alive()
                        && !npc.is_friendly()
                        && (npc.x - ch.x).abs().max((npc.y - ch.y).abs()) <= 2
                    {
                        let nx = npc.x;
                        let ny = npc.y;
                        let los = self.map.has_los(ch.x, ch.y, nx, ny, |bx, by| {
                            self.items
                                .get(&(bx, by))
                                .map(|wi| (wi.item.flags & IF_SIGHTBLOCK) != 0)
                                .unwrap_or(false)
                        });
                        if los {
                            npc.stunned_until_tick = until;
                            stunned_cns.push(npc.cn);
                        }
                    }
                }
                let count = stunned_cns.len();
                for ncn in stunned_cns {
                    self.spawn_char_effect(
                        CEF_WARCRY,
                        &[ncn as i32, until as i32],
                        tick + ticks_from_legacy(36),
                    );
                }
                msgs.push(format!("\u{00B0}c5You roar a Warcry! {count} enemy(s) stunned."));
                (msgs, AC_WARCRY, kills)
            }
            SpellCast::Pulse => {
                if ch.eff_values[V_PULSE] <= 0 {
                    return (vec!["You do not know Pulse.".into()], AC_IDLE, kills);
                }
                if ch.mana < 2 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                ch.mana -= 2;
                self.spawn_tile_effect(
                    ch.x,
                    ch.y,
                    &[CEF_PULSE, tick as i32],
                    tick + ticks_from_legacy(20),
                );
                let dmg = 4 + ch.eff_values[V_PULSE] as i32;
                let targets: Vec<(usize, u16)> = self
                    .npcs
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        n.is_alive()
                            && !n.is_friendly()
                            && (n.x - ch.x).abs().max((n.y - ch.y).abs()) <= 4
                            && self.map.has_los(ch.x, ch.y, n.x, n.y, |bx, by| {
                                self.tile_blocks_sight(bx, by)
                            })
                    })
                    .map(|(i, n)| (i, n.cn))
                    .collect();
                let mut gained = 0i32;
                for (idx, ncn) in targets {
                    self.spawn_char_effect(
                        CEF_PULSEBACK,
                        &[ncn as i32, ch.x, ch.y],
                        tick + ticks_from_legacy(14),
                    );
                    gained += 2;
                    let (dmsgs, k) = self.damage_npc_magic(idx, ch, dmg, "Pulse", rates, tick);
                    msgs.extend(dmsgs);
                    if let Some(ki) = k {
                        kills.push(ki);
                    }
                }
                if gained > 0 {
                    ch.mana = (ch.mana + gained).min(ch.max_mana);
                    msgs.push(format!("\u{00B0}c2Pulse drains +{gained} mana!"));
                } else {
                    msgs.push("An arcane pulse ripples outward.".into());
                }
                (msgs, AC_PULSE, kills)
            }
            SpellCast::FireRing => {
                if ch.eff_values[V_FIREBALL] <= 0 {
                    return (vec!["You do not know Fire.".into()], AC_IDLE, kills);
                }
                if ch.mana < 4 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                ch.mana -= 4;
                self.spawn_char_effect(
                    CEF_FIRERING,
                    &[caster_cn as i32, tick as i32],
                    tick + ticks_from_legacy(14),
                );
                let dmg = 5 + ch.eff_values[V_FIREBALL] as i32;
                let targets: Vec<usize> = self
                    .npcs
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        n.is_alive()
                            && !n.is_friendly()
                            && (n.x - ch.x).abs().max((n.y - ch.y).abs()) <= 2
                            && self.map.has_los(ch.x, ch.y, n.x, n.y, |bx, by| {
                                self.tile_blocks_sight(bx, by)
                            })
                    })
                    .map(|(i, _)| i)
                    .collect();
                for idx in targets {
                    let (dmsgs, k) = self.damage_npc_magic(idx, ch, dmg, "Fire Ring", rates, tick);
                    msgs.extend(dmsgs);
                    if let Some(ki) = k {
                        kills.push(ki);
                    }
                }
                if msgs.is_empty() {
                    msgs.push("A ring of fire erupts around you!".into());
                }
                (msgs, AC_ATTACK1, kills)
            }
        }
    }

    pub fn passive_regen(&self, ch: &mut CharacterRecord) {
        let on_rest = (self.map.get(ch.x, ch.y).flags & MF_RESTAREA) != 0;
        let mult = if on_rest { 2 } else { 1 };
        if ch.hp < ch.max_hp {
            let hp_r = (1 + ch.eff_values[V_REGENERATE] as i32 / 8) * mult;
            ch.hp = (ch.hp + hp_r).min(ch.max_hp);
        }
        if ch.mana < ch.max_mana {
            let mp_r = (1 + ch.eff_values[V_MEDITATE] as i32 / 8) * mult;
            ch.mana = (ch.mana + mp_r).min(ch.max_mana);
        }
        if ch.endurance < ch.max_endurance {
            ch.endurance = (ch.endurance + 2 * mult).min(ch.max_endurance);
        }
    }

    pub fn npc_action_anim(use_anim: bool) -> u8 {
        if use_anim {
            AC_USE
        } else {
            AC_IDLE
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum SpellCast {
    Heal,
    Bless,
    MagicShield,
    Fireball { x: i32, y: i32, target_cn: Option<u16> },
    Ball { x: i32, y: i32, target_cn: Option<u16> },
    Flash,
    Freeze,
    Warcry,
    Pulse,
    FireRing,
}

#[cfg(test)]
pub fn make_test_char(class_id: i32, level: i32) -> CharacterRecord {
    let base = crate::items::default_class_skills(class_id, level);
    CharacterRecord {
        id: 1,
        account_id: 1,
        name: "TestHero".into(),
        class_id,
        level,
        hp: 25,
        max_hp: 25,
        mana: 20,
        max_mana: 20,
        endurance: 12,
        max_endurance: 12,
        lifeshield: 0,
        exp: 1000,
        exp_used: 0,
        mil_exp: 0,
        gold: 500,
        x: SPAWN_X,
        y: SPAWN_Y,
        sprite: if class_id == 2 { 76 } else { 86 },
        dir: astonia_proto::DX_DOWN,
        is_admin: true,
        base_values: base,
        eff_values: base,
        inventory: vec![None; INVENTORYSIZE],
        citem: None,
        speed_mode: 0,
        fight_mode: 0,
        has_saved_inventory: false,
        area_id: 1,
        bank_gold: 0,
        depot: vec![None; MAXDEPOT],
        prof: [0; astonia_proto::P_MAX],
        shrine_used: [0; 8],
        shrine_continuity: 100,
        clan_id: 0,
    }
}

pub fn open_depot_window(enc: &mut crate::wire::FrameEncoder, ch: &CharacterRecord) {
    enc.push_contype(1);
    enc.push_conname("Your Depot");
    enc.push_concnt(MAXDEPOT as u8);
    for slot in 0..MAXDEPOT {
        let sprite = ch.depot.get(slot).and_then(|o| o.as_ref()).map(|i| i.sprite).unwrap_or(0);
        enc.push_container(slot as u8, sprite);
    }
}

pub fn open_merchant_store(
    enc: &mut crate::wire::FrameEncoder,
    npc: &WorldNpc,
    ch: &CharacterRecord,
) {
    let barter = ch.eff_values[V_BARTER];
    let trader = ch.prof[P_TRADER];
    enc.push_contype(2);
    enc.push_conname(&npc.name);
    enc.push_concnt(STORESIZE as u8);
    for slot in 0..STORESIZE {
        if let Some(ware) = npc.wares.get(slot) {
            enc.push_container(slot as u8, ware.sprite);
            enc.push_price(slot as u8, World::shop_buy_price(ware, barter, trader));
        } else {
            enc.push_container(slot as u8, 0);
            enc.push_price(slot as u8, 0);
        }
    }
    for slot in 0..INVENTORYSIZE {
        let p = ch
            .inventory
            .get(slot)
            .and_then(|o| o.as_ref())
            .filter(|i| (i.flags & IF_QUEST) == 0 && i.value > 0)
            .map(|i| World::shop_sell_price(i, barter, trader))
            .unwrap_or(0);
        enc.push_itemprice(slot as u8, p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates::ItemTemplate;
    use astonia_proto::{IF_USE, IF_WNRHAND, V_SWORD};

    fn test_world() -> World {
        let mut tpl = TemplateCatalog::default();
        tpl.items.insert(
            "sword1q1".into(),
            ItemTemplate {
                key: "sword1q1".into(),
                name: "Sword".into(),
                sprite: 10200,
                value: 100,
                flags: IF_TAKE | IF_WNRHAND,
                mods: [(V_WEAPON as i16, 12), (-(V_SWORD as i16), 1), (0, 0), (0, 0), (0, 0)],
                ..ItemTemplate::default()
            },
        );
        tpl.items.insert(
            "healing_potion1".into(),
            ItemTemplate {
                key: "healing_potion1".into(),
                name: "Healing Potion".into(),
                sprite: 10292,
                value: 100,
                flags: IF_TAKE | IF_USE,
                driver: 1,
                drdata: vec![1, 8, 0, 0],
                ..ItemTemplate::default()
            },
        );
        tpl.items.insert(
            "empty_potion1".into(),
            ItemTemplate {
                key: "empty_potion1".into(),
                name: "Empty Potion".into(),
                sprite: 10290,
                value: 25,
                flags: IF_TAKE | IF_USE,
                ..ItemTemplate::default()
            },
        );
        tpl.items.insert(
            "door".into(),
            ItemTemplate {
                key: "door".into(),
                name: "Wood Door".into(),
                sprite: 20038,
                flags: IF_MOVEBLOCK | IF_SIGHTBLOCK | IF_USE | IF_DOOR,
                driver: 2,
                ..ItemTemplate::default()
            },
        );
        let mut bear = CharTemplate {
            key: "baby_bear".into(),
            name: "Baby Bear".into(),
            sprite: 20,
            flags: astonia_proto::CF_ALIVE | astonia_proto::CF_RESPAWN,
            arg: "aggressive=1;chardist=8;stopdist=18;".into(),
            ..CharTemplate::default()
        };
        bear.base_values[V_HP] = 10;
        bear.base_values[V_ATTACK] = 1;
        bear.base_values[V_PARRY] = 1;
        tpl.chars.insert("baby_bear".into(), bear);

        let mut map = WorldMap::empty(64, 64);
        map.item_spawns.push(crate::map::MapItemSpawn { x: 10, y: 10, template: "door".into() });
        World::from_map_and_templates(map, tpl)
    }

    #[test]
    fn stat_recalc_and_skill_raise_work() {
        let world = test_world();
        let rates = WorldRates::default();
        let mut ch = make_test_char(1, 1);
        world.ensure_starter_gear(&mut ch);
        World::recalc_char_stats(&mut ch, &rates, 0);
        assert_eq!(ch.eff_values[V_WEAPON], 12);

        let msg = World::raise_skill(&mut ch, V_ATTACK, &rates, 0).unwrap();
        assert!(msg.contains("Raised Attack to 2"));
        assert!(ch.exp_used > 0);
    }

    #[test]
    fn melee_combat_kills_and_respawns_npc() {
        let mut world = test_world();
        let rates = WorldRates { exp_multiplier: 2, gold_multiplier: 3, ..WorldRates::default() };
        let cn = world.spawn_npc("baby_bear", 15, 15).unwrap();
        let mut ch = make_test_char(1, 10);
        ch.x = 14;
        ch.y = 15;
        ch.exp = 0;
        ch.gold = 0;
        World::recalc_char_stats(&mut ch, &rates, 0);

        let mut killed = false;
        let mut rage = 0i32;
        for t in 1..40 {
            let (msgs, _, ks) = world.player_melee_attack(&mut ch, cn, &mut rage, &rates, t);
            if !ks.is_empty() || msgs.iter().any(|m| m.contains("defeated")) {
                killed = true;
                break;
            }
        }
        assert!(killed);
        assert!(ch.exp > 0);
        assert!(ch.gold > 0);

        let idx = world.npc_idx_by_cn(cn).unwrap();
        let dead_until = world.npcs[idx].dead_until_tick.unwrap();
        world.tick_npcs(dead_until + 1, &[]);
        assert!(world.npcs[idx].is_alive());
    }

    #[test]
    fn spells_potions_and_doors_work() {
        let mut world = test_world();
        let rates = WorldRates::default();
        let mut ch = make_test_char(2, 10);
        world.ensure_starter_gear(&mut ch);
        World::recalc_char_stats(&mut ch, &rates, 0);
        ch.hp = 5;
        ch.mana = 20;

        let mut bless = None;
        let (heal_msgs, _, _) =
            world.cast_spell(&mut ch, 100, SpellCast::Heal, &rates, 10, &mut bless);
        assert!(heal_msgs[0].contains("Heal restores"));
        assert!(ch.hp > 5);
        assert!(!world.effects.is_empty());

        let (bless_msgs, _, _) =
            world.cast_spell(&mut ch, 100, SpellCast::Bless, &rates, 10, &mut bless);
        assert!(bless_msgs[0].contains("Blessed"));
        assert!(bless.is_some());

        let (ms_msgs, _, _) =
            world.cast_spell(&mut ch, 100, SpellCast::MagicShield, &rates, 10, &mut bless);
        assert!(ms_msgs[0].contains("Magic Shield"));
        assert!(ch.lifeshield > 0);

        // Effect expiry
        world.tick_effects(100);
        assert!(world.effects.iter().any(|e| e.words[1] == CEF_BLESS));

        // Door toggle
        assert!(world.is_tile_blocked(10, 10, None));
        assert_eq!(world.use_world_item(&mut ch, 10, 10, &rates, 10), WorldUseOutcome::None);
        assert!(!world.is_tile_blocked(10, 10, None));
        world.use_world_item(&mut ch, 10, 10, &rates, 11);
        assert!(world.is_tile_blocked(10, 10, None));

        // Potion drinking turns healing_potion1 -> empty_potion1
        ch.hp = 1;
        let (msg, _) = World::use_inventory_item(&mut ch, 31, &world.templates).unwrap();
        assert!(msg.contains("Healing Potion"));
        assert_eq!(ch.hp, 9);
        assert_eq!(
            ch.inventory[31].as_ref().map(|i| i.template_key.as_str()),
            Some("empty_potion1")
        );

        // Cross-zone portal, Transport pad, and Depot swap/fast-move
        world.items.insert(
            (12, 12),
            WorldItem {
                item: ItemInstance {
                    driver: 10,
                    drdata: vec![129, 0, 201, 0, 3, 0],
                    ..ItemInstance::default()
                },
                is_door_open: false,
                closed_sprite: 0,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        assert_eq!(
            world.use_world_item(&mut ch, 12, 12, &rates, 12),
            WorldUseOutcome::Teleport {
                area: 3,
                x: 129,
                y: 201,
                msg: "\u{00B0}c5You step through the passage.".into(),
            }
        );

        world.items.insert(
            (13, 13),
            WorldItem {
                item: ItemInstance { driver: 18, ..ItemInstance::default() },
                is_door_open: false,
                closed_sprite: 0,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        assert_eq!(
            world.use_world_item(&mut ch, 13, 13, &rates, 13),
            WorldUseOutcome::OpenTeleportMap
        );

        world.items.insert(
            (14, 14),
            WorldItem {
                item: ItemInstance { flags: IF_DEPOT, ..ItemInstance::default() },
                is_door_open: false,
                closed_sprite: 0,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        assert_eq!(world.use_world_item(&mut ch, 14, 14, &rates, 14), WorldUseOutcome::OpenDepot);

        ch.citem = Some(ItemInstance {
            name: "Gem".into(),
            sprite: 50000,
            flags: IF_TAKE,
            ..ItemInstance::default()
        });
        World::depot_swap(&mut ch, 0).unwrap();
        assert!(ch.citem.is_none());
        assert_eq!(ch.depot[0].as_ref().map(|i| i.name.as_str()), Some("Gem"));
        assert!(World::depot_fast_move(&mut ch, 0).unwrap().contains("Withdrew Gem"));
        assert!(ch.depot[0].is_none());
    }

    #[test]
    fn locked_door_gathering_and_professions_work() {
        let mut world = test_world();
        let rates = WorldRates::default();
        let mut ch = make_test_char(1, 10);
        ch.exp = 50_000;
        let key_id: u32 = 0x0100_0002;
        world.items.insert(
            (20, 20),
            WorldItem {
                item: ItemInstance {
                    sprite: 20038,
                    flags: IF_MOVEBLOCK | IF_SIGHTBLOCK | IF_USE | IF_DOOR,
                    driver: 2,
                    drdata: vec![0, 0x02, 0x00, 0x00, 0x01, 1],
                    ..ItemInstance::default()
                },
                is_door_open: false,
                closed_sprite: 20038,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        // Locked without key
        let res = world.use_world_item(&mut ch, 20, 20, &rates, 10);
        assert!(matches!(res, WorldUseOutcome::Messages(_)));
        assert!(world.is_tile_blocked(20, 20, None));
        // Unlocks with key & auto-closes after timer
        ch.inventory[30] = Some(ItemInstance {
            name: "Skel-Key-1".into(),
            id: key_id,
            flags: IF_TAKE,
            ..ItemInstance::default()
        });
        world.use_world_item(&mut ch, 20, 20, &rates, 10);
        assert!(!world.is_tile_blocked(20, 20, None));
        world.tick_world_items(10 + 16 * TICKS);
        assert!(world.is_tile_blocked(20, 20, None));

        // Profession training + Light/Dark mutual exclusion + Athlete speed bonus
        let base_spd = ch.eff_values[V_SPEED];
        assert!(World::learn_or_raise_prof(&mut ch, P_ATHLETE, &rates, 0).is_ok());
        assert!(ch.eff_values[V_SPEED] > base_spd);
        assert!(World::learn_or_raise_prof(&mut ch, P_LIGHT, &rates, 0).is_ok());
        assert!(World::learn_or_raise_prof(&mut ch, P_DARK, &rates, 0).is_err());

        // Herbalist flower gathering
        world.items.insert(
            (22, 22),
            WorldItem {
                item: ItemInstance {
                    template_key: "crt_flower1".into(),
                    name: "Adygalah".into(),
                    sprite: 50192,
                    flags: IF_USE,
                    driver: 33,
                    ..ItemInstance::default()
                },
                is_door_open: false,
                closed_sprite: 50192,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        let picked = world.use_world_item(&mut ch, 22, 22, &rates, 20);
        assert!(
            matches!(picked, WorldUseOutcome::Messages(ref m) if m[0].contains("picked Adygalah"))
        );
        let picked_again = world.use_world_item(&mut ch, 22, 22, &rates, 21);
        assert!(
            matches!(picked_again, WorldUseOutcome::Messages(ref m) if m[0].contains("Nothing left"))
        );
    }

    #[test]
    fn orbs_metals_alchemy_and_shrines_work() {
        let mut world = test_world();
        world.templates.items.insert(
            "mana_potion1".into(),
            ItemTemplate {
                key: "mana_potion1".into(),
                name: "Mana Potion".into(),
                sprite: 10291,
                flags: IF_TAKE | IF_USE,
                ..ItemTemplate::default()
            },
        );
        world.templates.items.insert(
            "healing_potion2".into(),
            ItemTemplate {
                key: "healing_potion2".into(),
                name: "Healing Potion II".into(),
                sprite: 10296,
                flags: IF_TAKE | IF_USE,
                ..ItemTemplate::default()
            },
        );
        let rates = WorldRates::default();
        let mut ch = make_test_char(1, 10);

        // Orb enhancement + IF_NOENHANCE check
        let mut sword = ItemInstance {
            name: "Iron Sword".into(),
            flags: IF_TAKE | IF_WNRHAND,
            mods: [(V_WEAPON as i16, 10), (0, 0), (0, 0), (0, 0), (0, 0)],
            ..ItemInstance::default()
        };
        let orb = ItemInstance {
            name: "Orb of 5 Attack".into(),
            driver: 83,
            drdata: vec![V_ATTACK as u8, 5],
            ..ItemInstance::default()
        };
        assert!(World::enhance_item_with_orb(&mut sword, &orb).unwrap().contains("+5 Attack"));
        assert!(sword.mods.iter().any(|&(m, v)| m == V_ATTACK as i16 && v == 5));
        let mut cursed = sword.clone();
        cursed.flags |= IF_NOENHANCE;
        assert!(World::enhance_item_with_orb(&mut cursed, &orb).is_err());

        // Silver/Gold metal enhancement
        let gold_bar = ItemInstance {
            name: "Gold".into(),
            driver: 61,
            drdata: vec![2, 100, 0, 0, 0],
            ..ItemInstance::default()
        };
        assert!(World::enhance_item_with_metal(&mut sword, &gold_bar).unwrap().contains("Gilded"));
        assert_eq!(sword.mods[0].1, 18); // 10 + 8

        // Alchemy brewing with Alchemist tier scaling
        ch.prof[P_ALCHEMIST] = 5;
        ch.inventory[30] = Some(ItemInstance {
            template_key: "empty_potion1".into(),
            driver: 32,
            ..ItemInstance::default()
        });
        ch.inventory[31] = Some(ItemInstance {
            template_key: "alc_flower1".into(),
            id: 0x0100_0043,
            ..ItemInstance::default()
        });
        let brewed = World::brew_potion(&mut ch, "healing", &world.templates).unwrap();
        assert!(brewed.contains("Tier 2"));
        assert_eq!(
            ch.inventory[30].as_ref().map(|i| i.template_key.as_str()),
            Some("healing_potion2")
        );

        // World Shrine blessing & duplicate guard
        world.items.insert(
            (30, 30),
            WorldItem {
                item: ItemInstance {
                    name: "Ancient Shrine".into(),
                    driver: 112,
                    drdata: vec![3],
                    ..ItemInstance::default()
                },
                is_door_open: false,
                closed_sprite: 0,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        let s1 = world.use_world_item(&mut ch, 30, 30, &rates, 10);
        assert!(matches!(s1, WorldUseOutcome::ShrineUsed(_)));
        assert_ne!(ch.shrine_used[0] & (1 << 3), 0);
        let s2 = world.use_world_item(&mut ch, 30, 30, &rates, 11);
        assert!(
            matches!(s2, WorldUseOutcome::Messages(ref m) if m[0].contains("already received"))
        );
    }

    #[test]
    fn step_action_and_balltrap_mechanics() {
        let mut world =
            World::from_map_and_templates(WorldMap::empty(64, 64), TemplateCatalog::default());
        world.items.insert(
            (12, 10),
            WorldItem {
                item: ItemInstance {
                    name: "Castle Door".into(),
                    driver: 2,
                    flags: IF_DOOR | IF_MOVEBLOCK | IF_SIGHTBLOCK,
                    sprite: 100,
                    ..ItemInstance::default()
                },
                is_door_open: false,
                closed_sprite: 100,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        world.items.insert(
            (10, 10),
            WorldItem {
                item: ItemInstance {
                    name: "opentrap".into(),
                    driver: 6,
                    flags: IF_STEPACTION,
                    drdata: vec![12, 10],
                    ..ItemInstance::default()
                },
                is_door_open: false,
                closed_sprite: 0,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        assert!(world.tile_blocks_sight(12, 10));
        let out = world.trigger_step_action(10, 10, 100);
        assert!(matches!(out, Some(StepActionOutcome::Message(_))));
        assert!(!world.tile_blocks_sight(12, 10));
        assert!(world.items.get(&(12, 10)).unwrap().is_door_open);

        // Step teleporter (driver 10)
        world.items.insert(
            (15, 15),
            WorldItem {
                item: ItemInstance {
                    name: "city_exit".into(),
                    driver: 10,
                    flags: IF_STEPACTION,
                    drdata: vec![50, 0, 60, 0, 2, 0],
                    ..ItemInstance::default()
                },
                is_door_open: false,
                closed_sprite: 0,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        assert_eq!(
            world.trigger_step_action(15, 15, 100),
            Some(StepActionOutcome::Teleport { area: 2, x: 50, y: 60 })
        );

        // Ball trap (driver 3) firing +6 east with power 40
        world.items.insert(
            (20, 20),
            WorldItem {
                item: ItemInstance {
                    name: "balltrap".into(),
                    driver: 3,
                    drdata: vec![128 + 6, 128, 40],
                    ..ItemInstance::default()
                },
                is_door_open: false,
                closed_sprite: 0,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        let misses = world.tick_balltraps(200, &[(100, 20, 25)]);
        assert!(misses.is_empty());
        let hits = world.tick_balltraps(200, &[(100, 23, 20)]);
        assert_eq!(hits, vec![(100, 20)]);
    }

    #[test]
    fn spells_blocked_by_walls_and_cover_all_ten() {
        let mut map = WorldMap::empty(32, 32);
        // Solid wall along x = 12 blocking sight and movement
        for y in 0..32 {
            map.tiles[12 + y * 32].flags |=
                astonia_proto::MF_SIGHTBLOCK | astonia_proto::MF_MOVEBLOCK;
        }
        let mut tpl = TemplateCatalog::default();
        tpl.chars.insert(
            "skel".into(),
            CharTemplate {
                key: "skel".into(),
                name: "Skeleton".into(),
                flags: CF_HASNAME,
                base_values: {
                    let mut bv = [0i16; astonia_proto::V_MAX];
                    bv[astonia_proto::V_HP] = 50;
                    bv
                },
                ..CharTemplate::default()
            },
        );
        let mut world = World::from_map_and_templates(map, tpl);
        world.spawn_npc("skel", 13, 10);
        let mut ch = make_test_char(2, 20);
        ch.x = 10;
        ch.y = 10;
        ch.mana = 100;
        ch.max_mana = 100;
        ch.endurance = 50;
        ch.max_endurance = 50;
        ch.base_values[V_FIREBALL] = 10;
        ch.base_values[V_FLASH] = 10;
        ch.base_values[V_FREEZE] = 10;
        ch.base_values[V_PULSE] = 10;
        let rates = WorldRates::default();
        World::recalc_char_stats(&mut ch, &rates, 0);
        let mut bless = None;

        // Fireball, Ball, Flash, Freeze, Pulse, and FireRing must not hit enemy behind wall.
        for spell in [
            SpellCast::Fireball { x: 13, y: 10, target_cn: None },
            SpellCast::Ball { x: 13, y: 10, target_cn: None },
            SpellCast::Flash,
            SpellCast::Freeze,
            SpellCast::Pulse,
            SpellCast::FireRing,
        ] {
            world.cast_spell(&mut ch, 100, spell, &rates, 100, &mut bless);
        }
        assert_eq!(world.npcs[0].hp, world.npcs[0].max_hp);
        assert_eq!(world.npcs[0].frozen_until_tick, 0);
        assert!(world.effects.iter().any(|e| e.words[1] == CEF_FIREBALL));
        assert!(world.effects.iter().any(|e| e.words[1] == CEF_BALL));
        assert!(world.effects.iter().any(|e| e.words[1] == CEF_FLASH));
        assert!(world.effects.iter().any(|e| e.words[1] == CEF_PULSE));
        assert!(world.effects.iter().any(|e| e.words[1] == CEF_FIRERING));
    }
}
