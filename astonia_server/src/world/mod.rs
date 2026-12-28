//! Live Zone 1 simulation: NPC & item spawning from `.map` + templates, stat derivation,
//! melee combat, spells, monster AI/loot/respawn, doors, chests, teleporters, and shops.

mod combat;
mod inventory;
mod npc_ai;
mod spells;
mod triggers;

pub use npc_ai::{is_banker_npc, is_clan_clerk_npc, is_healer_npc, is_military_npc};

use std::collections::{HashMap, HashSet};

use astonia_proto::{
    AC_ATTACK1, AC_ATTACK2, AC_BLESS_SELF, AC_FLASH, AC_FREEZE, AC_HEAL_SELF, AC_IDLE,
    AC_MAGICSHIELD, AC_PULSE, AC_USE, AC_WALK, AC_WARCRY, BAG_START, CEF_BALL, CEF_BLESS, CEF_BURN,
    CEF_CURSE, CEF_EXPLODE, CEF_FIREBALL, CEF_FIRERING, CEF_FLASH, CEF_FREEZE, CEF_HEAL, CEF_PULSE,
    CEF_PULSEBACK, CEF_SHIELD, CEF_STRIKE, CEF_WARCRY, CF_HASNAME, CF_IMMORTAL, CF_NOATTACK,
    CF_PLAYERLIKE, IF_AXE, IF_BEYONDBOUNDS, IF_BEYONDMAXMOD, IF_DAGGER, IF_DEPOT, IF_DOOR,
    IF_MONEY, IF_MOVEBLOCK, IF_NODEPOT, IF_NOENHANCE, IF_QUEST, IF_SIGHTBLOCK, IF_STAFF,
    IF_STEPACTION, IF_SWORD, IF_TAKE, IF_TWOHAND, IF_USE, IF_WEAR, INVENTORYSIZE, MAXDEPOT,
    MF_RESTAREA, P_ALCHEMIST, P_ASSASSIN, P_ATHLETE, P_CLAN, P_DARK, P_DEMON, P_HERBALIST, P_LIGHT,
    P_MINER, P_THIEF, P_TRADER, PROF_TABLE, SKILL_TABLE, STORESIZE, TICKS, V_AGI, V_ARMOR,
    V_ARMORSKILL, V_ATTACK, V_BARTER, V_BLESS, V_BODYCONTROL, V_DAGGER, V_DURATION, V_ENDURANCE,
    V_FIREBALL, V_FLASH, V_FREEZE, V_HAND, V_HEAL, V_HP, V_IMMUNITY, V_INT, V_MAGICSHIELD, V_MANA,
    V_MAX, V_MEDITATE, V_PARRY, V_PERCEPT, V_PULSE, V_RAGE, V_REGENERATE, V_SPEED, V_SPEEDSKILL,
    V_STAFF, V_STEALTH, V_STR, V_SURROUND, V_SWORD, V_TACTICS, V_TWOHAND, V_WARCRY, V_WEAPON,
    V_WIS, WN_RHAND, WorldRates, dir_from_delta, exp2level, skill_raise_cost, ticks_from_legacy,
};

use crate::db::CharacterRecord;
use crate::items::{ItemInstance, can_equip, starter_inventory};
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
    pub immunity: i32,
    pub percept: i32,
    pub fireball_skill: i32,
    pub flash_skill: i32,
    pub freeze_skill: i32,
    pub heal_skill: i32,
    pub warcry_skill: i32,
    pub is_helper: bool,
    pub is_hostile: bool,
    pub is_merchant: bool,
    pub driver: u16,
    pub teacher_prof: Option<usize>,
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
    pub walk_dest: Option<(i32, i32)>,
    pub action_end_tick: u32,
    pub cooldown_until_tick: u32,
    pub aggro_ready_tick: u32,
    pub last_aggro_sfx_tick: u32,
    pub frozen_until_tick: u32,
    pub stunned_until_tick: u32,
    pub burn_until_tick: u32,
    pub target_player_cn: Option<u16>,
    pub next_ambient_tick: u32,
    pub last_bark_tick: u32,
    pub greeted_at: HashMap<u16, u32>,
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
        if self.is_friendly() { 6 } else { 0 }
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
    pub npc_cn: u16,
    pub npc_name: String,
    pub dmg: i32,
    pub attack_skill: i32,
    pub is_melee: bool,
    pub inflict_poison: bool,
    pub inflict_burn: bool,
    pub inflict_freeze: bool,
    pub inflict_stun: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvUseOutcome {
    pub msg: String,
    pub teleported: bool,
    pub cured_afflictions: bool,
    /// Optional stat-buff elixir `(attr_bonus, duration_secs)` rendered via `CEF_POTION`.
    pub potion_buff: Option<(i16, u32)>,
}

pub struct NpcSpeechEvent {
    pub npc_name: String,
    pub x: i32,
    pub y: i32,
    pub text: String,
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
    Damage { dmg: i32, msg: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldUseOutcome {
    None,
    Messages(Vec<String>),
    Teleport { area: u16, x: i32, y: i32, msg: String },
    OpenTeleportMap,
    OpenDepot,
    InspectClanVault,
    ShrineUsed(String),
    PentagramUpdated { msgs: Vec<String>, floor_id: u8, solved: bool },
}

#[derive(Clone, Debug, Default)]
pub struct PentFloorState {
    pub target_count: u32,
    pub active_count: u32,
    pub solved_count: u32,
    pub player_touches: HashMap<i64, u32>,
}

#[derive(Clone, Debug)]
pub enum SpellFieldKind {
    FlashAura {
        power: i32,
    },
    MovingBall {
        start_x: i32,
        start_y: i32,
        end_x: i32,
        end_y: i32,
        start_tick: u32,
        flight: u32,
        power: i32,
    },
    PulseAura {
        power: i32,
    },
    BurnDot {
        target_cn: u16,
        power: i32,
    },
}

#[derive(Clone, Debug)]
pub struct ActiveSpellField {
    pub owner_cn: u16,
    pub kind: SpellFieldKind,
    pub next_tick: u32,
    pub expires_at_tick: u32,
}

pub struct World {
    pub map: WorldMap,
    pub templates: TemplateCatalog,
    pub npcs: Vec<WorldNpc>,
    pub items: HashMap<(i32, i32), WorldItem>,
    pub items_gen: u64,
    pub light_sources: Vec<(i32, i32, i32)>,
    pub opaque_items: HashSet<(i32, i32)>,
    pub timed_items: HashSet<(i32, i32)>,
    pub balltrap_positions: Vec<(i32, i32)>,
    indexed_items_len: usize,
    pub npc_pos: HashMap<(i32, i32), usize>,
    pub npc_by_cn_map: HashMap<u16, usize>,
    pub chest_cooldowns: HashMap<(i64, u8), u32>,
    pub pent_floors: HashMap<u8, PentFloorState>,
    pub effects: Vec<ActiveEffect>,
    pub spell_fields: Vec<ActiveSpellField>,
    pub pending_aggro_sfx: Vec<(i32, i32)>,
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
            items_gen: 1,
            light_sources: Vec::new(),
            opaque_items: HashSet::new(),
            timed_items: HashSet::new(),
            balltrap_positions: Vec::new(),
            indexed_items_len: 0,
            npc_pos: HashMap::new(),
            npc_by_cn_map: HashMap::new(),
            chest_cooldowns: HashMap::new(),
            pent_floors: HashMap::new(),
            effects: Vec::new(),
            spell_fields: Vec::new(),
            pending_aggro_sfx: Vec::new(),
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
                let mut inst = ItemInstance::from_template(tpl);
                // Make decorative wall torches & standing braziers (`driver` 0, 11 `nightlight`,
                // 117 `toylight`) interactive so players can ignite or snuff them out.
                if matches!(inst.driver, 0 | 11 | 117)
                    && matches!(
                        inst.sprite,
                        20025
                            | 20026
                            | 20043
                            | 20044
                            | 20053
                            | 20054
                            | 20063
                            | 20064
                            | 20073
                            | 20074
                    )
                {
                    inst.flags |= IF_USE;
                    if inst.name.is_empty() {
                        inst.name = if matches!(inst.sprite, 20025 | 20026) {
                            "Brazier".into()
                        } else {
                            "Wall Torch".into()
                        };
                    }
                }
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

        // Ensure James exists on minimal/empty test maps that have no char spawns at all.
        if world.npcs.is_empty() {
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

        world.rebuild_light_sources();
        world
    }

    /// Increment `items_gen` and refresh compact light, sight-blocking, and timed-item indices
    /// so per-tick viewport sync, FOV, and item ticking never have to scan all zone items.
    pub fn mark_items_dirty(&mut self) {
        self.items_gen = self.items_gen.wrapping_add(1);
        self.rebuild_light_sources();
    }

    pub fn ensure_item_indices(&mut self) {
        if self.indexed_items_len != self.items.len() {
            self.rebuild_light_sources();
        }
    }

    pub fn rebuild_light_sources(&mut self) {
        self.light_sources.clear();
        self.opaque_items.clear();
        self.timed_items.clear();
        self.balltrap_positions.clear();
        self.indexed_items_len = self.items.len();
        for (&(ix, iy), wi) in &self.items {
            let power: i32 = wi
                .item
                .mods
                .iter()
                .filter(|(idx, val)| *idx as usize == astonia_proto::V_LIGHT && *val > 0)
                .map(|(_, val)| *val as i32)
                .sum();
            if power > 0 {
                self.light_sources.push((ix, iy, power));
            }
            if (wi.item.flags & IF_SIGHTBLOCK) != 0
                || (!wi.is_door_open && Self::is_door_item(&wi.item))
            {
                self.opaque_items.insert((ix, iy));
            }
            if wi.auto_close_at_tick.is_some()
                || wi.respawn_at_tick.is_some()
                || wi.decay_at_tick.is_some()
            {
                self.timed_items.insert((ix, iy));
            }
            if matches!(wi.item.driver, 3 | 15 | 145) {
                self.balltrap_positions.push((ix, iy));
            }
        }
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
        // Deduplicate persistent char-attached buffs/debuffs by `(ef_type, target_cn)` so
        // repeated hits or recasts never exhaust the zone's `MAXEF` (64) active-effect cap.
        if let Some(&target_cn) = payload.first()
            && matches!(
                ef_type,
                CEF_BLESS
                    | astonia_proto::CEF_POTION
                    | CEF_CURSE
                    | CEF_BURN
                    | CEF_FREEZE
                    | CEF_WARCRY
            )
        {
            self.effects.retain(|e| {
                !(e.tile.is_none() && e.words[1] == ef_type && e.words[2] == target_cn)
            });
        }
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

    /// Drain spatial coordinates `(x, y)` where hostile NPCs just aggroed this tick.
    pub fn take_aggro_sounds(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.pending_aggro_sfx)
    }

    /// Begin a smooth `AC_WALK` step from `(npc.x, npc.y)` to `(tx, ty)`.
    /// Keeps `(npc.x, npc.y)` on the origin tile until `action_end_tick` (matching client walk
    /// interpolation so the sprite never rubberbands), while reserving `(tx, ty)` in `npc_pos`.
    pub(crate) fn begin_npc_walk(
        &mut self,
        idx: usize,
        tx: i32,
        ty: i32,
        dur_ticks: u32,
        cooldown_ticks: u32,
        tick: u32,
    ) {
        let (nx, ny) = (self.npcs[idx].x, self.npcs[idx].y);
        if let Some(prev_dest) = self.npcs[idx].walk_dest.take()
            && prev_dest != (nx, ny)
        {
            self.npc_pos.remove(&prev_dest);
        }
        self.npcs[idx].dir = dir_from_delta(tx - nx, ty - ny);
        self.npcs[idx].action = AC_WALK;
        self.npcs[idx].duration = dur_ticks.clamp(1, 255) as u8;
        self.npcs[idx].step = 0;
        self.npcs[idx].walk_dest = Some((tx, ty));
        self.npcs[idx].action_end_tick = tick + dur_ticks.max(1);
        if cooldown_ticks > 0 {
            self.npcs[idx].cooldown_until_tick = tick + cooldown_ticks;
        }
        self.npc_pos.insert((tx, ty), idx);
    }

    /// Release any reserved walk destination tile if an NPC dies or aborts mid-step.
    pub(crate) fn clear_npc_walk_dest(&mut self, idx: usize) {
        if let Some(dest) = self.npcs[idx].walk_dest.take()
            && dest != (self.npcs[idx].x, self.npcs[idx].y)
        {
            self.npc_pos.remove(&dest);
        }
    }

    /// Clear active char-attached debuff effects (`CEF_BURN`, `CEF_CURSE`, `CEF_FREEZE`) on `cn`.
    pub fn clear_char_debuffs(&mut self, cn: u16) {
        let target = cn as i32;
        self.effects.retain(|e| {
            !(e.tile.is_none()
                && e.words[2] == target
                && matches!(e.words[1], CEF_BURN | CEF_CURSE | CEF_FREEZE))
        });
    }

    /// Purge all transient zone state owned by or targeting player `cn` on death, zone change,
    /// or disconnect (`spell_fields`, char-attached effects, and NPC aggro targets).
    pub fn clear_player_state(&mut self, cn: u16) {
        let target = cn as i32;
        self.spell_fields.retain(|f| f.owner_cn != cn);
        self.effects.retain(|e| !(e.tile.is_none() && e.words[2] == target));
        for npc in &mut self.npcs {
            if npc.target_player_cn == Some(cn) {
                npc.target_player_cn = None;
                npc.aggro_ready_tick = 0;
            }
        }
    }

    #[inline]
    pub fn tile_blocks_sight(&self, x: i32, y: i32) -> bool {
        if self.indexed_items_len == self.items.len() {
            !self.opaque_items.is_empty() && self.opaque_items.contains(&(x, y))
        } else {
            self.items
                .get(&(x, y))
                .map(|wi| {
                    (wi.item.flags & IF_SIGHTBLOCK) != 0
                        || (!wi.is_door_open && Self::is_door_item(&wi.item))
                })
                .unwrap_or(false)
        }
    }

    pub fn spawn_npc(&mut self, template_key: &str, x: i32, y: i32) -> Option<u16> {
        let tpl = self.templates.chars.get(template_key)?.clone();
        Some(self.spawn_npc_from_template(&tpl, x, y))
    }

    /// Spawn a scaled Arena Champion near `(near_x, near_y)` for an Aston Arena PvE trial.
    pub fn spawn_arena_challenger(
        &mut self,
        target_level: i32,
        near_x: i32,
        near_y: i32,
    ) -> Result<(u16, String, i32), String> {
        let lvl = target_level.clamp(5, 100);
        let spawn_pos = [
            (2, 0),
            (-2, 0),
            (0, 2),
            (0, -2),
            (1, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
        ]
        .iter()
        .find_map(|&(dx, dy)| {
            let (sx, sy) = (near_x + dx, near_y + dy);
            ((1..255).contains(&sx)
                && (1..255).contains(&sy)
                && !self.map.is_blocked(sx, sy)
                && !self.npc_pos.contains_key(&(sx, sy)))
            .then_some((sx, sy))
        });
        let Some((sx, sy)) = spawn_pos else {
            return Err("No open arena tile nearby to summon a challenger.".into());
        };
        let (title, sprite, chip_drop) = if lvl >= 45 {
            ("Grand Arena Champion", 27u32, "goldchip")
        } else if lvl >= 20 {
            ("Arena Gladiator", 86u32, "silverchip")
        } else {
            ("Arena Contender", 85u32, "bronzechip")
        };
        let mut tpl = CharTemplate {
            key: "arena_challenger".into(),
            name: format!("{title} (Lv.{lvl})"),
            description: "A fierce combatant of the Aston Arena.".into(),
            sprite,
            flags: astonia_proto::CF_ALIVE | astonia_proto::CF_HASNAME,
            arg: "aggressive=1;chardist=12;stopdist=18;".into(),
            respawn: 999_999,
            items: vec![chip_drop.into()],
            ..CharTemplate::default()
        };
        let s = (lvl as i16).clamp(5, 100);
        tpl.base_values[V_HP] = (20 + s * 3).min(450);
        tpl.base_values[V_MANA] = (15 + s * 2).min(250);
        tpl.base_values[V_STR] = 10 + s / 2;
        tpl.base_values[V_AGI] = 10 + s / 2;
        tpl.base_values[V_INT] = 10 + s / 2;
        tpl.base_values[V_WIS] = 10 + s / 2;
        tpl.base_values[V_ATTACK] = 4 + s;
        tpl.base_values[V_PARRY] = 4 + s;
        tpl.base_values[V_IMMUNITY] = s / 2;
        tpl.base_values[V_PERCEPT] = 10 + s / 2;
        if lvl >= 15 {
            tpl.base_values[V_WARCRY] = s / 2;
        }
        if lvl >= 25 {
            tpl.base_values[V_FIREBALL] = s / 2;
            tpl.base_values[V_HEAL] = s / 2;
        }
        if lvl >= 40 {
            tpl.base_values[V_FREEZE] = s / 2;
        }
        let cn = self.spawn_npc_from_template(&tpl, sx, sy);
        if let Some(idx) = self.npc_idx_by_cn(cn) {
            self.npcs[idx].level = lvl;
            self.npcs[idx].weapon_dmg = 8 + lvl;
            self.npcs[idx].armor = lvl * 12;
        }
        Ok((cn, tpl.name, lvl))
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

        let is_merchant = tpl.driver == 6 || tpl.driver == 72;
        let is_hostile = (tpl.is_aggressive()
            || matches!(tpl.driver, 7 | 10 | 17 | 25 | 26 | 31 | 46 | 47 | 57 | 76 | 136 | 193))
            && !is_merchant
            && (tpl.flags & (CF_NOATTACK | CF_IMMORTAL | CF_PLAYERLIKE)) == 0;
        let teacher_prof = if tpl.driver == 55 {
            tpl.arg
                .split(';')
                .find_map(|kv| kv.trim().strip_prefix("nr=").and_then(|v| v.parse::<usize>().ok()))
                .filter(|&id| PROF_TABLE.iter().any(|p| p.id == id))
        } else {
            None
        };
        let is_helper = tpl.is_helper();
        let fireball_skill = tpl.base_values[V_FIREBALL] as i32;
        let flash_skill = tpl.base_values[V_FLASH] as i32;
        let freeze_skill = tpl.base_values[V_FREEZE] as i32;
        let heal_skill = tpl.base_values[V_HEAL] as i32;
        let warcry_skill = tpl.base_values[V_WARCRY] as i32;

        let mut wares = Vec::new();
        let mut loot_templates = Vec::new();
        if is_merchant {
            for k in &tpl.items {
                if let Some(it) = self.templates.items.get(k) {
                    wares.push(ItemInstance::from_template(it));
                }
            }
            // General Traders (`driver == 72`) stock baseline adventuring supplies when their
            // template doesn't list fixed shop items, and accept loot sales like any merchant.
            if tpl.driver == 72 && wares.is_empty() {
                const TRADER_STOCK: &[&str] = &[
                    "healing_potion1",
                    "healing_potion2",
                    "healing_potion3",
                    "mana_potion1",
                    "mana_potion2",
                    "mana_potion3",
                    "combo_potion1",
                    "combo_potion2",
                    "cure_poison1",
                    "recall_scroll15",
                    "recall_scroll28",
                    "torch",
                    "empty_potion1",
                    "empty_potion2",
                    "empty_potion3",
                ];
                for k in TRADER_STOCK {
                    if let Some(it) = self.templates.items.get(*k) {
                        wares.push(ItemInstance::from_template(it));
                    }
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
            immunity: tpl.base_values[V_IMMUNITY] as i32,
            percept: tpl.base_values[V_PERCEPT] as i32,
            fireball_skill,
            flash_skill,
            freeze_skill,
            heal_skill,
            warcry_skill,
            is_helper,
            is_hostile,
            is_merchant,
            driver: tpl.driver,
            teacher_prof,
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
            walk_dest: None,
            action_end_tick: 0,
            cooldown_until_tick: 0,
            aggro_ready_tick: 0,
            last_aggro_sfx_tick: 0,
            frozen_until_tick: 0,
            stunned_until_tick: 0,
            burn_until_tick: 0,
            target_player_cn: None,
            next_ambient_tick: 3 * TICKS + ((cn as u32 * 53) % (15 * TICKS)),
            last_bark_tick: 0,
            greeted_at: HashMap::new(),
        });
        self.npc_pos.insert((x, y), idx);
        self.npc_by_cn_map.insert(cn, idx);
        cn
    }

    pub fn npc_idx_by_cn(&self, cn: u16) -> Option<usize> {
        self.npc_by_cn_map.get(&cn).copied()
    }

    pub fn npc_by_cn(&self, cn: u16) -> Option<&WorldNpc> {
        self.npc_by_cn_map.get(&cn).and_then(|&idx| self.npcs.get(idx))
    }

    /// Visit each live NPC whose current position `(npc.x, npc.y)` is within Chebyshev `radius`
    /// of `(cx, cy)` using the `npc_pos` spatial index. Filtering `npc.x == tx && npc.y == ty`
    /// guarantees walking NPCs (which temporarily occupy two `npc_pos` keys) are visited once.
    pub fn for_each_npc_in_radius(&self, cx: i32, cy: i32, radius: i32, mut f: impl FnMut(usize)) {
        if self.npc_pos.is_empty() || radius < 0 {
            return;
        }
        let min_x = (cx - radius).max(0);
        let max_x = (cx + radius).min(255);
        let min_y = (cy - radius).max(0);
        let max_y = (cy + radius).min(255);
        for ty in min_y..=max_y {
            for tx in min_x..=max_x {
                if let Some(&idx) = self.npc_pos.get(&(tx, ty)) {
                    let npc = &self.npcs[idx];
                    if npc.x == tx && npc.y == ty {
                        f(idx);
                    }
                }
            }
        }
    }

    /// Collect indices of all NPCs whose current position is within Chebyshev `radius` of `(cx, cy)`.
    pub fn collect_npcs_in_radius(&self, cx: i32, cy: i32, radius: i32) -> Vec<usize> {
        let mut out = Vec::new();
        self.for_each_npc_in_radius(cx, cy, radius, |idx| out.push(idx));
        out
    }

    #[cfg(test)]
    pub fn is_tile_blocked(&self, x: i32, y: i32, ignore_cn: Option<u16>) -> bool {
        if self.map.is_blocked(x, y) {
            return true;
        }
        if let Some(wi) = self.items.get(&(x, y))
            && (wi.item.flags & IF_MOVEBLOCK) != 0
            && !wi.is_door_open
        {
            return true;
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

    /// Format raw silver units consistently with the client HUD (`11s`, `2.50G`).
    pub fn format_currency(silver: u32) -> String {
        if silver >= 100 {
            format!("{}.{:02}G", silver / 100, silver % 100)
        } else {
            format!("{silver}s")
        }
    }

    /// Find the nearest walkable tile at or around `(tx, ty)` not occupied by any NPC, blocking
    /// item, or coordinates in `occupied`.
    pub fn find_open_tile_avoiding(&self, tx: i32, ty: i32, occupied: &[(i32, i32)]) -> (i32, i32) {
        let is_free = |x: i32, y: i32| -> bool {
            if !(1..255).contains(&x) || !(1..255).contains(&y) {
                return false;
            }
            if self.map.is_blocked(x, y) || self.npc_pos.contains_key(&(x, y)) {
                return false;
            }
            if occupied.contains(&(x, y)) {
                return false;
            }
            if let Some(wi) = self.items.get(&(x, y))
                && (wi.item.flags & IF_MOVEBLOCK) != 0
                && !wi.is_door_open
            {
                return false;
            }
            true
        };
        let cx = tx.clamp(1, 254);
        let cy = ty.clamp(1, 254);
        if is_free(cx, cy) {
            return (cx, cy);
        }
        for r in 1i32..=5 {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dy.abs()) != r {
                        continue;
                    }
                    let (nx, ny) = (cx + dx, cy + dy);
                    if is_free(nx, ny) {
                        return (nx, ny);
                    }
                }
            }
        }
        (cx, cy)
    }

    pub fn nearby_quest_npc_dist(
        &self,
        x: i32,
        y: i32,
        npc_name: &str,
        max_dist: i32,
    ) -> Option<i32> {
        let mut best: Option<i32> = None;
        self.for_each_npc_in_radius(x, y, max_dist, |idx| {
            let n = &self.npcs[idx];
            if !n.is_alive() || !n.name.eq_ignore_ascii_case(npc_name) {
                return;
            }
            let d = (n.x - x).abs() + (n.y - y).abs();
            if d <= max_dist
                && best.is_none_or(|b| d < b)
                && self.map.has_los(x, y, n.x, n.y, |bx, by| self.tile_blocks_sight(bx, by))
            {
                best = Some(d);
            }
        });
        best
    }

    pub fn find_nearby_quest_npc(&self, x: i32, y: i32, npc_name: &str, max_dist: i32) -> bool {
        self.nearby_quest_npc_dist(x, y, npc_name, max_dist).is_some()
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

        // Base V_SPEED derives unconditionally from AGI/STR plus V_SPEEDSKILL (V_SPEED has cost 0
        // so base_values[V_SPEED] is always 0), plus World Rates & Athlete profession bonuses.
        let speed_base = ((eff[V_AGI] as i32 * 2 + eff[V_STR] as i32) / 5) as i16;
        eff[V_SPEED] = eff[V_SPEED]
            .saturating_add(speed_base)
            .saturating_add(eff[V_SPEEDSKILL])
            .saturating_add(rates.player_speed_bonus as i16)
            .saturating_add(ch.prof[P_ATHLETE] as i16 * 3);
        if ch.prof[P_THIEF] > 0 {
            eff[V_STEALTH] = eff[V_STEALTH].saturating_add(ch.prof[P_THIEF] as i16 * 2);
        }

        ch.eff_values = eff;
        ch.max_hp = (eff[V_HP] as i32).max(10);
        ch.max_endurance = (eff[V_ENDURANCE] as i32).max(10);
        ch.max_mana = (eff[V_MANA] as i32).max(0);
        ch.hp = ch.hp.clamp(0, ch.max_hp);
        ch.endurance = ch.endurance.clamp(0, ch.max_endurance);
        ch.mana = ch.mana.clamp(0, ch.max_mana);
        ch.lifeshield = ch.lifeshield.clamp(0, (eff[V_MAGICSHIELD] as i32 * 2).max(0));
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

    /// Promote a Warrior or Mage (`Lv.10+`, or admin) to the hybrid Seyan'Du class (`class_id = 3`),
    /// unlocking all missing Warrior & Mage skills and allowing both Warrior and Mage gear.
    pub fn promote_to_seyan(
        ch: &mut CharacterRecord,
        rates: &WorldRates,
        bless_bonus: i16,
    ) -> Result<String, String> {
        if ch.class_id == 3 {
            return Err("You have already walked the path of the Seyan'Du.".into());
        }
        if ch.level < 10 && !ch.is_admin {
            return Err(format!(
                "You must reach level 10 before becoming a Seyan'Du (currently Lv.{}).",
                ch.level
            ));
        }
        ch.class_id = 3;
        ch.base_values[V_HP] = ch.base_values[V_HP].max(10);
        ch.base_values[V_ENDURANCE] = ch.base_values[V_ENDURANCE].max(10);
        ch.base_values[V_MANA] = ch.base_values[V_MANA].max(10);
        let hybrid_skills = [
            V_DAGGER,
            V_HAND,
            V_STAFF,
            V_SWORD,
            V_TWOHAND,
            V_ATTACK,
            V_PARRY,
            V_WARCRY,
            V_TACTICS,
            V_SURROUND,
            V_ARMORSKILL,
            V_BODYCONTROL,
            V_SPEEDSKILL,
            V_REGENERATE,
            V_RAGE,
            V_BLESS,
            V_HEAL,
            V_FREEZE,
            V_MAGICSHIELD,
            V_FLASH,
            V_FIREBALL,
            V_PULSE,
            V_MEDITATE,
            V_DURATION,
            V_BARTER,
            V_PERCEPT,
            V_STEALTH,
            V_IMMUNITY,
        ];
        for sv in hybrid_skills {
            if ch.base_values[sv] <= 0 {
                ch.base_values[sv] = 1;
            }
        }
        Self::recalc_char_stats(ch, rates, bless_bonus);
        ch.mana = ch.max_mana;
        Ok("\u{00B0}c5By blade and arcane flame, you are now a Seyan'Du! Both Warrior and Mage skills and gear are unlocked.".into())
    }

    /// Canonical Astonia in-game hour (`0..24`), matching client `trans_date` (`DAYLEN=7200`, `HOURLEN=300`).
    pub fn game_hour(unix_secs: u32) -> u32 {
        (unix_secs / 300) % 24
    }

    /// True during Astonia daytime (`06:00..19:59`), matching client `self.is_night = !(6..20)`.
    pub fn is_daytime(unix_secs: u32) -> bool {
        let h = Self::game_hour(unix_secs);
        (6..20).contains(&h)
    }

    /// Outdoor darkness penalty (`0` full daylight, `1` dawn/dusk, `3` night) on the inverted light scale.
    pub fn outdoor_night_dim(unix_secs: u32) -> i32 {
        match Self::game_hour(unix_secs) {
            8..=17 => 0,
            6 | 7 | 18 | 19 => 1,
            _ => 3,
        }
    }

    /// Profession bonus from `P_LIGHT` (daytime), `P_DARK` (nighttime), and `P_CLAN` (in a clan).
    pub fn passive_prof_attr_bonus(ch: &CharacterRecord, is_day: bool) -> i16 {
        let time_bonus = if is_day {
            (ch.prof[P_LIGHT] / 3).min(10) as i16
        } else {
            (ch.prof[P_DARK] / 3).min(10) as i16
        };
        let clan_prof = if ch.clan_id != 0 { (ch.prof[P_CLAN] / 5).min(6) as i16 } else { 0 };
        time_bonus.saturating_add(clan_prof)
    }

    /// Sort backpack items (`BAG_START + 4..INVENTORYSIZE`, preserving F1-F4 quickslots, or all bag slots).
    pub fn sort_backpack(ch: &mut CharacterRecord, include_quickslots: bool) -> usize {
        let start = if include_quickslots { BAG_START } else { BAG_START + 4 };
        let mut items: Vec<ItemInstance> =
            ch.inventory[start..INVENTORYSIZE].iter_mut().filter_map(Option::take).collect();
        items.sort_by(|a, b| {
            let cat = |it: &ItemInstance| -> u8 {
                if matches!(it.driver, 1 | 14 | 32 | 88 | 128 | 133) {
                    0 // Potions & flasks
                } else if matches!(it.driver, 13 | 55) {
                    1 // Recall & teleport scrolls
                } else if (it.flags & IF_QUEST) != 0
                    || matches!(it.driver, 29 | 52 | 59 | 118 | 126 | 146)
                {
                    2 // Quest items & keys
                } else if matches!(it.driver, 61 | 83 | 136) {
                    3 // Orbs, ores, chips
                } else if (it.flags & IF_WEAR) != 0 {
                    4 // Wearable equipment
                } else {
                    5 // Misc
                }
            };
            cat(a)
                .cmp(&cat(b))
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
                .then_with(|| b.value.cmp(&a.value))
        });
        let count = items.len();
        for (i, item) in items.into_iter().enumerate() {
            ch.inventory[start + i] = Some(item);
        }
        count
    }

    pub fn passive_regen_at_time(&self, ch: &mut CharacterRecord, is_day: bool) {
        let on_rest = (self.map.get(ch.x, ch.y).flags & MF_RESTAREA) != 0;
        let mult = if on_rest { 2 } else { 1 };
        let time_regen =
            if is_day { ch.prof[P_LIGHT] as i32 / 6 } else { ch.prof[P_DARK] as i32 / 6 };
        if ch.hp < ch.max_hp {
            let hp_r = (1 + ch.eff_values[V_REGENERATE] as i32 / 8 + time_regen) * mult;
            ch.hp = (ch.hp + hp_r).min(ch.max_hp);
        }
        if ch.mana < ch.max_mana {
            let mp_r = (1 + ch.eff_values[V_MEDITATE] as i32 / 8 + time_regen) * mult;
            ch.mana = (ch.mana + mp_r).min(ch.max_mana);
        }
        if ch.endurance < ch.max_endurance {
            ch.endurance = (ch.endurance + (2 + time_regen) * mult).min(ch.max_endurance);
        }
    }

    pub fn npc_action_anim(use_anim: bool) -> u8 {
        if use_anim { AC_USE } else { AC_IDLE }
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
        companion_kind: 0,
        companion_stance: 0,
        rest_area: 1,
        rest_x: SPAWN_X,
        rest_y: SPAWN_Y,
        auto_loot: 0,
        is_female: false,
        c1: 0,
        c2: 0,
        c3: 0,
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
            .filter(|i| (i.flags & (IF_QUEST | astonia_proto::IF_NODROP)) == 0 && i.value > 0)
            .map(|i| World::shop_sell_price(i, barter, trader))
            .unwrap_or(0);
        enc.push_itemprice(slot as u8, p);
    }
    let cp = ch
        .citem
        .as_ref()
        .filter(|i| (i.flags & (IF_QUEST | astonia_proto::IF_NODROP)) == 0 && i.value > 0)
        .map(|i| World::shop_sell_price(i, barter, trader))
        .unwrap_or(0);
    enc.push_cprice(cp);
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
