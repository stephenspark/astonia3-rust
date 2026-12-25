//! Live Zone 1 simulation: NPC & item spawning from `.map` + templates, stat derivation,
//! melee combat, spells, monster AI/loot/respawn, doors, chests, teleporters, and shops.

mod combat;
mod inventory;
mod spells;
mod triggers;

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
    V_TACTICS, V_TWOHAND, V_WARCRY, V_WEAPON, V_WIS, WN_RHAND,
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
    pub group: u32,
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
        ((self.hp.max(0) * 100) / self.max_hp.max(1)).clamp(0, 100) as u8
    }

    pub fn mana_pct(&self) -> u8 {
        if self.max_mana <= 0 {
            0
        } else {
            ((self.mana.max(0) * 100) / self.max_mana.max(1)).clamp(0, 100) as u8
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
        let is_hostile = (tpl.is_aggressive() || tpl.driver == 26)
            && !is_merchant
            && (tpl.flags & (CF_NOATTACK | CF_IMMORTAL | CF_PLAYERLIKE)) == 0;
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
            group: tpl.group,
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
#[path = "tests.rs"]
mod tests;
