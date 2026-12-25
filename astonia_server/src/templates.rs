//! Astonia 3 TOML zone template loader (`items.toml` and `chars.toml`).
//! Reads UTF-8 TOML files from `data/zones/generic/` and `data/zones/<zone_id>/`.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

use astonia_proto::{
    CF_ALIVE, CF_ARCH, CF_FEMALE, CF_GOD, CF_HASNAME, CF_IMMORTAL, CF_MAGE, CF_MALE, CF_NOATTACK,
    CF_NOGIVE, CF_NOPLRATT, CF_PAID, CF_PLAYER, CF_PLAYERLIKE, CF_QUESTITEM, CF_RESPAWN, CF_STAFF,
    CF_USED, CF_WARRIOR, IF_AXE, IF_BEYONDBOUNDS, IF_BEYONDMAXMOD, IF_BONDTAKE, IF_BONDWEAR,
    IF_DAGGER, IF_DEPOT, IF_DOOR, IF_FRONTWALL, IF_HAND, IF_LABITEM, IF_MONEY, IF_MOVEBLOCK,
    IF_NODECAY, IF_NODEPOT, IF_NODROP, IF_NOENHANCE, IF_NOJUNK, IF_PLAYERBODY, IF_QUEST, IF_SHIELD,
    IF_SIGHTBLOCK, IF_SOUNDBLOCK, IF_STAFF, IF_STEPACTION, IF_SWORD, IF_TAKE, IF_TWOHAND, IF_USE,
    IF_USED, IF_VOID, IF_WNARMS, IF_WNBELT, IF_WNBODY, IF_WNCLOAK, IF_WNFEET, IF_WNHEAD, IF_WNLEGS,
    IF_WNLHAND, IF_WNLRING, IF_WNNECK, IF_WNRHAND, IF_WNRRING, IF_WNTWOHANDED, MAXMOD, V_AGI,
    V_ARMOR, V_ARMORSKILL, V_ATTACK, V_BARTER, V_BLESS, V_BODYCONTROL, V_COLD, V_DAGGER, V_DEMON,
    V_DURATION, V_EMPTY, V_ENDURANCE, V_FIREBALL, V_FLASH, V_FREEZE, V_HAND, V_HEAL, V_HP,
    V_IMMUNITY, V_INT, V_LIGHT, V_MAGICSHIELD, V_MANA, V_MAX, V_MEDITATE, V_PARRY, V_PERCEPT,
    V_PROFESSION, V_PULSE, V_RAGE, V_REGENERATE, V_SPEED, V_SPEEDSKILL, V_STAFF, V_STEALTH, V_STR,
    V_SURROUND, V_SWORD, V_TACTICS, V_TWOHAND, V_WARCRY, V_WEAPON, V_WIS, WN_ARMS, WN_BELT,
    WN_BODY, WN_CLOAK, WN_FEET, WN_HEAD, WN_LEGS, WN_LHAND, WN_LRING, WN_NECK, WN_RHAND, WN_RRING,
};
use serde::Deserialize;

#[derive(Clone, Debug, Default)]
pub struct ItemTemplate {
    pub key: String,
    pub name: String,
    pub description: String,
    pub value: u32,
    pub sprite: u32,
    pub flags: u64,
    pub min_level: u8,
    pub max_level: u8,
    pub needs_class: u8,
    /// `(mod_index, mod_value)`. Positive `mod_index` = modifier (`V_*`);
    /// negative `mod_index` = requirement (`-V_*`), matching `server.h`.
    pub mods: [(i16, i16); MAXMOD],
    pub driver: u16,
    pub drdata: Vec<u8>,
    pub id: u32,
}

#[derive(Clone, Debug)]
pub struct CharTemplate {
    pub key: String,
    pub name: String,
    pub description: String,
    pub sprite: u32,
    pub flags: u64,
    pub base_values: [i16; V_MAX],
    pub worn: Vec<(usize, String)>,
    pub items: Vec<String>,
    pub spells: Vec<String>,
    pub driver: u16,
    pub arg: String,
    #[allow(dead_code)]
    pub group: u32,
    pub respawn: u32,
}

impl Default for CharTemplate {
    fn default() -> Self {
        Self {
            key: String::new(),
            name: String::new(),
            description: String::new(),
            sprite: 0,
            flags: 0,
            base_values: [0; V_MAX],
            worn: Vec::new(),
            items: Vec::new(),
            spells: Vec::new(),
            driver: 0,
            arg: String::new(),
            group: 0,
            respawn: 0,
        }
    }
}

impl CharTemplate {
    /// Parse an integer key from `arg="key=val;key2=val2;"`.
    pub fn arg_int(&self, key: &str) -> Option<i32> {
        for part in self.arg.split(';') {
            let p = part.trim();
            if let Some((k, v)) = p.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    return v.trim().parse::<i32>().ok();
                }
            }
        }
        None
    }

    pub fn is_aggressive(&self) -> bool {
        self.arg_int("aggressive").unwrap_or(0) != 0
    }

    #[allow(dead_code)]
    pub fn is_helper(&self) -> bool {
        self.arg_int("helper").unwrap_or(0) != 0
    }

    pub fn initial_dir(&self) -> u8 {
        self.arg_int("dir").map(|d| d.clamp(1, 8) as u8).unwrap_or(3) // DX_DOWN
    }

    pub fn aggro_dist(&self) -> i32 {
        let chardist = self.arg_int("chardist").unwrap_or(0);
        if chardist > 0 {
            return chardist.clamp(0, 24);
        }
        let startdist = self.arg_int("startdist").unwrap_or(0);
        if startdist > 0 {
            return startdist.clamp(0, 24);
        }
        if self.arg_int("chardist").is_some() || self.arg_int("startdist").is_some() {
            0
        } else {
            8
        }
    }

    pub fn stop_dist(&self) -> i32 {
        self.arg_int("stopdist").unwrap_or(18).clamp(4, 48)
    }
}

#[derive(Clone, Debug, Default)]
pub struct TemplateCatalog {
    pub items: HashMap<String, ItemTemplate>,
    pub chars: HashMap<String, CharTemplate>,
}

#[derive(Deserialize)]
struct ModEntry {
    key: String,
    value: i16,
}

#[derive(Deserialize)]
struct ItemToml {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    value: u32,
    #[serde(default)]
    sprite: u32,
    #[serde(default)]
    flags: Vec<String>,
    #[serde(default)]
    min_level: u8,
    #[serde(default)]
    max_level: u8,
    #[serde(default)]
    needs_class: u8,
    #[serde(default)]
    mods: Vec<ModEntry>,
    #[serde(default)]
    reqs: Vec<ModEntry>,
    #[serde(default)]
    driver: u16,
    #[serde(default)]
    arg: String,
    #[serde(default)]
    id: String,
}

#[derive(Deserialize)]
struct ItemsFile {
    items: BTreeMap<String, ItemToml>,
}

#[derive(Deserialize)]
struct WornEntry {
    slot: String,
    item: String,
}

#[derive(Deserialize)]
struct CharToml {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    sprite: u32,
    #[serde(default)]
    flags: Vec<String>,
    #[serde(default)]
    stats: BTreeMap<String, i16>,
    #[serde(default)]
    worn: Vec<WornEntry>,
    #[serde(default)]
    items: Vec<String>,
    #[serde(default)]
    spells: Vec<String>,
    #[serde(default)]
    driver: u16,
    #[serde(default)]
    arg: String,
    #[serde(default)]
    group: u32,
    #[serde(default)]
    respawn: u32,
}

#[derive(Deserialize)]
struct CharsFile {
    chars: BTreeMap<String, CharToml>,
}

fn decode_hex_bytes(hex: &str) -> Vec<u8> {
    let s = hex.trim();
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        let hi = (bytes[i] as char).to_digit(16);
        let lo = (bytes[i + 1] as char).to_digit(16);
        if let (Some(h), Some(l)) = (hi, lo) {
            out.push(((h << 4) | l) as u8);
        }
        i += 2;
    }
    out
}

pub fn parse_v_name(name: &str) -> Option<usize> {
    match name.trim() {
        "V_HP" => Some(V_HP),
        "V_ENDURANCE" => Some(V_ENDURANCE),
        "V_MANA" => Some(V_MANA),
        "V_WIS" => Some(V_WIS),
        "V_INT" => Some(V_INT),
        "V_AGI" => Some(V_AGI),
        "V_STR" => Some(V_STR),
        "V_ARMOR" => Some(V_ARMOR),
        "V_WEAPON" => Some(V_WEAPON),
        "V_LIGHT" => Some(V_LIGHT),
        "V_SPEED" => Some(V_SPEED),
        "V_PULSE" => Some(V_PULSE),
        "V_DAGGER" => Some(V_DAGGER),
        "V_HAND" => Some(V_HAND),
        "V_STAFF" => Some(V_STAFF),
        "V_SWORD" => Some(V_SWORD),
        "V_TWOHAND" => Some(V_TWOHAND),
        "V_ARMORSKILL" => Some(V_ARMORSKILL),
        "V_ATTACK" => Some(V_ATTACK),
        "V_PARRY" => Some(V_PARRY),
        "V_WARCRY" => Some(V_WARCRY),
        "V_TACTICS" => Some(V_TACTICS),
        "V_SURROUND" => Some(V_SURROUND),
        "V_BODYCONTROL" => Some(V_BODYCONTROL),
        "V_SPEEDSKILL" => Some(V_SPEEDSKILL),
        "V_BARTER" => Some(V_BARTER),
        "V_PERCEPT" => Some(V_PERCEPT),
        "V_STEALTH" => Some(V_STEALTH),
        "V_BLESS" => Some(V_BLESS),
        "V_HEAL" => Some(V_HEAL),
        "V_FREEZE" => Some(V_FREEZE),
        "V_MAGICSHIELD" => Some(V_MAGICSHIELD),
        "V_FLASH" => Some(V_FLASH),
        "V_FIREBALL" | "V_FIRE" => Some(V_FIREBALL),
        "V_EMPTY" => Some(V_EMPTY),
        "V_REGENERATE" => Some(V_REGENERATE),
        "V_MEDITATE" => Some(V_MEDITATE),
        "V_IMMUNITY" => Some(V_IMMUNITY),
        "V_DEMON" | "V_ARCANE" => Some(V_DEMON),
        "V_DURATION" => Some(V_DURATION),
        "V_RAGE" => Some(V_RAGE),
        "V_COLD" => Some(V_COLD),
        "V_PROFESSION" => Some(V_PROFESSION),
        _ => None,
    }
}

fn parse_wn_slot(name: &str) -> Option<usize> {
    match name.trim() {
        "WN_NECK" => Some(WN_NECK),
        "WN_HEAD" => Some(WN_HEAD),
        "WN_CLOAK" => Some(WN_CLOAK),
        "WN_ARMS" => Some(WN_ARMS),
        "WN_BODY" => Some(WN_BODY),
        "WN_BELT" => Some(WN_BELT),
        "WN_RHAND" => Some(WN_RHAND),
        "WN_LEGS" => Some(WN_LEGS),
        "WN_LHAND" => Some(WN_LHAND),
        "WN_RRING" => Some(WN_RRING),
        "WN_FEET" => Some(WN_FEET),
        "WN_LRING" => Some(WN_LRING),
        _ => None,
    }
}

fn parse_item_flag(name: &str) -> u64 {
    match name.trim() {
        "IF_USED" => IF_USED,
        "IF_MOVEBLOCK" => IF_MOVEBLOCK,
        "IF_SIGHTBLOCK" => IF_SIGHTBLOCK,
        "IF_TAKE" => IF_TAKE,
        "IF_USE" => IF_USE,
        "IF_WNHEAD" => IF_WNHEAD,
        "IF_WNNECK" => IF_WNNECK,
        "IF_WNBODY" => IF_WNBODY,
        "IF_WNARMS" => IF_WNARMS,
        "IF_WNBELT" => IF_WNBELT,
        "IF_WNLEGS" => IF_WNLEGS,
        "IF_WNFEET" => IF_WNFEET,
        "IF_WNLHAND" => IF_WNLHAND,
        "IF_WNRHAND" => IF_WNRHAND,
        "IF_WNCLOAK" => IF_WNCLOAK,
        "IF_WNLRING" => IF_WNLRING,
        "IF_WNRRING" => IF_WNRRING,
        "IF_WNTWOHANDED" => IF_WNTWOHANDED,
        "IF_AXE" => IF_AXE,
        "IF_DAGGER" => IF_DAGGER,
        "IF_HAND" => IF_HAND,
        "IF_SHIELD" => IF_SHIELD,
        "IF_STAFF" => IF_STAFF,
        "IF_SWORD" => IF_SWORD,
        "IF_TWOHAND" => IF_TWOHAND,
        "IF_DOOR" => IF_DOOR,
        "IF_QUEST" => IF_QUEST,
        "IF_SOUNDBLOCK" => IF_SOUNDBLOCK,
        "IF_STEPACTION" => IF_STEPACTION,
        "IF_MONEY" => IF_MONEY,
        "IF_NODECAY" => IF_NODECAY,
        "IF_FRONTWALL" => IF_FRONTWALL,
        "IF_DEPOT" => IF_DEPOT,
        "IF_NODEPOT" => IF_NODEPOT,
        "IF_NODROP" => IF_NODROP,
        "IF_NOJUNK" => IF_NOJUNK,
        "IF_PLAYERBODY" => IF_PLAYERBODY,
        "IF_BONDTAKE" => IF_BONDTAKE,
        "IF_BONDWEAR" => IF_BONDWEAR,
        "IF_LABITEM" => IF_LABITEM,
        "IF_VOID" => IF_VOID,
        "IF_NOENHANCE" => IF_NOENHANCE,
        "IF_BEYONDBOUNDS" => IF_BEYONDBOUNDS,
        "IF_BEYONDMAXMOD" => IF_BEYONDMAXMOD,
        _ => 0,
    }
}

fn parse_char_flag(name: &str) -> u64 {
    match name.trim() {
        "CF_USED" => CF_USED,
        "CF_IMMORTAL" => CF_IMMORTAL,
        "CF_GOD" => CF_GOD,
        "CF_PLAYER" => CF_PLAYER,
        "CF_STAFF" => CF_STAFF,
        "CF_RESPAWN" => CF_RESPAWN,
        "CF_MALE" => CF_MALE,
        "CF_FEMALE" => CF_FEMALE,
        "CF_WARRIOR" => CF_WARRIOR,
        "CF_MAGE" => CF_MAGE,
        "CF_ARCH" => CF_ARCH,
        "CF_NOATTACK" => CF_NOATTACK,
        "CF_HASNAME" => CF_HASNAME,
        "CF_QUESTITEM" => CF_QUESTITEM,
        "CF_NOGIVE" => CF_NOGIVE,
        "CF_PLAYERLIKE" => CF_PLAYERLIKE,
        "CF_PAID" => CF_PAID,
        "CF_ALIVE" => CF_ALIVE,
        "CF_NOPLRATT" => CF_NOPLRATT,
        _ => 0,
    }
}

impl TemplateCatalog {
    #[cfg(test)]
    pub fn load_zone_dirs<P: AsRef<Path>, Q: AsRef<Path>>(
        generic_dir: P,
        zone_dir: Q,
    ) -> Result<Self, String> {
        let mut cat = Self::default();
        if generic_dir.as_ref().is_dir() {
            cat.load_dir(generic_dir.as_ref())?;
        }
        if zone_dir.as_ref().is_dir() {
            cat.load_dir(zone_dir.as_ref())?;
        }
        Ok(cat)
    }

    pub fn load_dir(&mut self, dir: &Path) -> Result<(), String> {
        let items_path = dir.join("items.toml");
        if items_path.is_file() {
            let text = fs::read_to_string(&items_path)
                .map_err(|e| format!("failed to read {}: {e}", items_path.display()))?;
            let parsed: ItemsFile = toml::from_str(&text)
                .map_err(|e| format!("failed to parse {}: {e}", items_path.display()))?;
            for (key, raw) in parsed.items {
                let mut flags = 0u64;
                for f in &raw.flags {
                    flags |= parse_item_flag(f);
                }
                let mut mods = [(0i16, 0i16); MAXMOD];
                let mut idx = 0usize;
                for m in &raw.mods {
                    if let Some(vi) = parse_v_name(&m.key) {
                        if idx < MAXMOD {
                            mods[idx] = (vi as i16, m.value);
                            idx += 1;
                        }
                    }
                }
                for r in &raw.reqs {
                    if let Some(vi) = parse_v_name(&r.key) {
                        if idx < MAXMOD {
                            mods[idx] = (-(vi as i16), r.value);
                            idx += 1;
                        }
                    }
                }
                let id = if raw.id.is_empty() {
                    0
                } else {
                    u32::from_str_radix(raw.id.trim_start_matches("0x"), 16).unwrap_or(0)
                };
                self.items.insert(
                    key.clone(),
                    ItemTemplate {
                        key,
                        name: raw.name,
                        description: raw.description,
                        value: raw.value,
                        sprite: raw.sprite,
                        flags,
                        min_level: raw.min_level,
                        max_level: raw.max_level,
                        needs_class: raw.needs_class,
                        mods,
                        driver: raw.driver,
                        drdata: decode_hex_bytes(&raw.arg),
                        id,
                    },
                );
            }
        }

        let chars_path = dir.join("chars.toml");
        if chars_path.is_file() {
            let text = fs::read_to_string(&chars_path)
                .map_err(|e| format!("failed to read {}: {e}", chars_path.display()))?;
            let parsed: CharsFile = toml::from_str(&text)
                .map_err(|e| format!("failed to parse {}: {e}", chars_path.display()))?;
            for (key, raw) in parsed.chars {
                let mut flags = 0u64;
                for f in &raw.flags {
                    flags |= parse_char_flag(f);
                }
                let mut base_values = [0i16; V_MAX];
                for (sk, sv) in raw.stats {
                    if let Some(vi) = parse_v_name(&sk) {
                        base_values[vi] = sv;
                    }
                }
                let mut worn = Vec::with_capacity(raw.worn.len());
                for w in raw.worn {
                    if let Some(slot) = parse_wn_slot(&w.slot) {
                        worn.push((slot, w.item));
                    }
                }
                self.chars.insert(
                    key.clone(),
                    CharTemplate {
                        key,
                        name: raw.name,
                        description: raw.description,
                        sprite: raw.sprite,
                        flags,
                        base_values,
                        worn,
                        items: raw.items,
                        spells: raw.spells,
                        driver: raw.driver,
                        arg: raw.arg,
                        group: raw.group,
                        respawn: raw.respawn,
                    },
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_zones() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("data").join("zones")
    }

    #[test]
    fn loads_real_zone1_and_generic_templates() {
        let zones = repo_zones();
        let cat = TemplateCatalog::load_zone_dirs(zones.join("generic"), zones.join("1")).unwrap();
        assert!(cat.chars.contains_key("knight_castle_james"));
        assert!(cat.chars.contains_key("south_wood_baby_bear"));
        assert!(cat.chars.contains_key("city_dolf"));
        assert!(cat.items.contains_key("healing_potion1"));
        assert!(cat.items.contains_key("sword1q1"));
        assert!(cat.items.contains_key("knight_chest4"));
        assert!(cat.items.contains_key("city_teleport1"));
        assert!(cat.items.contains_key("mr_wood_door_ds"));

        let bear = &cat.chars["south_wood_baby_bear"];
        assert!(bear.is_aggressive());
        assert_eq!(bear.base_values[V_HP], 8);
        assert_eq!(bear.sprite, 20);

        let dolf = &cat.chars["city_dolf"];
        assert_eq!(dolf.driver, 6);
        assert!(!dolf.items.is_empty());

        let tp = &cat.items["city_teleport1"];
        assert_eq!(tp.driver, 10);
        assert!(tp.drdata.len() >= 4);
        assert_eq!(u16::from_le_bytes([tp.drdata[0], tp.drdata[1]]), 211);
        assert_eq!(u16::from_le_bytes([tp.drdata[2], tp.drdata[3]]), 173);

        let sw = &cat.items["sword1q1"];
        assert!(sw.flags & IF_WNRHAND != 0);
        assert!(sw.mods.iter().any(|&(mi, mv)| mi == V_WEAPON as i16 && mv > 0));
    }

    #[test]
    fn loads_all_repo_zone_toml_templates() {
        let zones = repo_zones();
        let mut dirs: Vec<_> =
            fs::read_dir(&zones).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).collect();
        dirs.sort();
        let mut loaded_items = 0usize;
        let mut loaded_chars = 0usize;
        for dir in dirs {
            if !dir.is_dir() {
                continue;
            }
            let mut cat = TemplateCatalog::default();
            cat.load_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
            loaded_items += cat.items.len();
            loaded_chars += cat.chars.len();
        }
        assert_eq!(loaded_items, 4210);
        assert_eq!(loaded_chars, 1282);
    }

    #[test]
    fn aggro_dist_uses_startdist_when_chardist_is_zero() {
        let thief = CharTemplate {
            arg: "aggressive=1;helper=1;scavenger=0;startdist=20;chardist=0;stopdist=50;".into(),
            ..CharTemplate::default()
        };
        assert_eq!(thief.aggro_dist(), 20);

        let guard = CharTemplate {
            arg: "aggressive=1;helper=0;scavenger=20;startdist=0;chardist=24;stopdist=40;".into(),
            ..CharTemplate::default()
        };
        assert_eq!(guard.aggro_dist(), 24);

        let far = CharTemplate {
            arg: "aggressive=1;startdist=30;chardist=0;stopdist=60;".into(),
            ..CharTemplate::default()
        };
        assert_eq!(far.aggro_dist(), 24);

        let unset = CharTemplate::default();
        assert_eq!(unset.aggro_dist(), 8);

        let zero_both =
            CharTemplate { arg: "startdist=0;chardist=0;".into(), ..CharTemplate::default() };
        assert_eq!(zero_both.aggro_dist(), 0);
    }
}
