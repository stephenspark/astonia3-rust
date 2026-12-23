//! Authentic Astonia 3 `.itm` and `.chr` zone template loader.
//! Reads Latin-1 template files from `zones/generic/` and `zones/<zone_id>/`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use astonia_proto::{
    CF_ALIVE, CF_ARCH, CF_FEMALE, CF_GOD, CF_HASNAME, CF_IMMORTAL, CF_MAGE, CF_MALE, CF_NOATTACK,
    CF_NOGIVE, CF_NOPLRATT, CF_PAID, CF_PLAYER, CF_PLAYERLIKE, CF_QUESTITEM, CF_RESPAWN, CF_STAFF,
    CF_USED, CF_WARRIOR, IF_AXE, IF_BEYONDBOUNDS, IF_BEYONDMAXMOD, IF_BONDTAKE, IF_BONDWEAR, IF_DAGGER,
    IF_DEPOT, IF_DOOR, IF_FRONTWALL, IF_HAND, IF_LABITEM, IF_MONEY, IF_MOVEBLOCK, IF_NODECAY,
    IF_NODEPOT, IF_NODROP, IF_NOENHANCE, IF_NOJUNK, IF_PLAYERBODY, IF_QUEST, IF_SHIELD,
    IF_SIGHTBLOCK, IF_SOUNDBLOCK, IF_STAFF, IF_STEPACTION, IF_SWORD, IF_TAKE, IF_TWOHAND, IF_USE,
    IF_USED, IF_VOID, IF_WNARMS, IF_WNBELT, IF_WNBODY, IF_WNCLOAK, IF_WNFEET, IF_WNHEAD, IF_WNLEGS,
    IF_WNLHAND, IF_WNLRING, IF_WNNECK, IF_WNRHAND, IF_WNRRING, IF_WNTWOHANDED, MAXMOD, V_AGI,
    V_ARMOR, V_ARMORSKILL, V_ATTACK, V_BARTER, V_BLESS, V_BODYCONTROL, V_COLD, V_DAGGER, V_DEMON,
    V_DURATION, V_EMPTY, V_ENDURANCE, V_FIREBALL, V_FLASH, V_FREEZE, V_HAND, V_HEAL, V_HP,
    V_IMMUNITY, V_INT, V_LIGHT, V_MAGICSHIELD, V_MANA, V_MAX, V_MEDITATE, V_PARRY, V_PERCEPT,
    V_PROFESSION, V_PULSE, V_RAGE, V_REGENERATE, V_SPEED, V_SPEEDSKILL, V_STAFF, V_STEALTH, V_STR,
    V_SURROUND, V_SWORD, V_TACTICS, V_TWOHAND, V_WARCRY, V_WEAPON, V_WIS, WN_ARMS, WN_BELT, WN_BODY,
    WN_CLOAK, WN_FEET, WN_HEAD, WN_LEGS, WN_LHAND, WN_LRING, WN_NECK, WN_RHAND, WN_RRING,
};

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
        self.arg_int("dir")
            .map(|d| d.clamp(1, 8) as u8)
            .unwrap_or(3) // DX_DOWN
    }

    pub fn aggro_dist(&self) -> i32 {
        self.arg_int("chardist").unwrap_or(8).clamp(0, 24)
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

fn read_latin1_file(path: &Path) -> Result<String, String> {
    let raw = fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    Ok(raw.into_iter().map(|b| b as char).collect())
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let bytes = line.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'"' {
            in_quotes = !in_quotes;
        } else if b == b'#' && !in_quotes {
            return &line[..i];
        }
    }
    line
}

fn unquote(val: &str) -> String {
    let t = val.trim();
    if let Some(inner) = t.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        inner.to_string()
    } else {
        t.to_string()
    }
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
        let mut entries: Vec<_> = fs::read_dir(dir)
            .map_err(|e| format!("failed to read template dir {}: {e}", dir.display()))?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .collect();
        entries.sort();

        for path in entries {
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if ext.eq_ignore_ascii_case("itm") {
                let text = read_latin1_file(&path)?;
                self.parse_itm_str(&text);
            } else if ext.eq_ignore_ascii_case("chr") {
                let text = read_latin1_file(&path)?;
                self.parse_chr_str(&text);
            }
        }
        Ok(())
    }

    pub fn parse_itm_str(&mut self, text: &str) {
        let mut cur: Option<ItemTemplate> = None;
        let mut mod_idx = 0usize;
        let mut pending_mod_idx: Option<i16> = None;

        for raw_line in text.lines() {
            let line = strip_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if line == ";" {
                if let Some(mut tpl) = cur.take() {
                    if let Some(mi) = pending_mod_idx.take() {
                        if mod_idx < MAXMOD {
                            tpl.mods[mod_idx] = (mi, 0);
                        }
                    }
                    self.items.insert(tpl.key.clone(), tpl);
                }
                mod_idx = 0;
                pending_mod_idx = None;
                continue;
            }
            if cur.is_none() {
                if let Some(key) = line.strip_suffix(':') {
                    let k = key.trim().to_string();
                    if !k.is_empty() {
                        cur = Some(ItemTemplate {
                            key: k,
                            ..ItemTemplate::default()
                        });
                        mod_idx = 0;
                        pending_mod_idx = None;
                    }
                }
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            let Some(tpl) = cur.as_mut() else { continue };
            match key {
                "name" => tpl.name = unquote(val),
                "description" => tpl.description = unquote(val),
                "value" => {
                    if let Ok(n) = val.parse::<u32>() {
                        tpl.value = n;
                    }
                }
                "sprite" => {
                    if let Ok(n) = val.parse::<u32>() {
                        tpl.sprite = n;
                    }
                }
                "flag" => tpl.flags |= parse_item_flag(val),
                "min_level" => {
                    if let Ok(n) = val.parse::<u8>() {
                        tpl.min_level = n;
                    }
                }
                "max_level" => {
                    if let Ok(n) = val.parse::<u8>() {
                        tpl.max_level = n;
                    }
                }
                "needs_class" => {
                    if let Ok(n) = val.parse::<u8>() {
                        tpl.needs_class = n;
                    }
                }
                "driver" => {
                    if let Ok(n) = val.parse::<u16>() {
                        tpl.driver = n;
                    }
                }
                "ID" => {
                    if let Ok(n) = u32::from_str_radix(val.trim_start_matches("0x"), 16) {
                        tpl.id = n;
                    }
                }
                "arg" => {
                    tpl.drdata = decode_hex_bytes(&unquote(val));
                }
                "mod_index" => {
                    if let Some(vi) = parse_v_name(val) {
                        pending_mod_idx = Some(vi as i16);
                    }
                }
                "req_index" => {
                    if let Some(vi) = parse_v_name(val) {
                        pending_mod_idx = Some(-(vi as i16));
                    }
                }
                "mod_value" | "req_value" => {
                    if let (Some(mi), Ok(mv)) = (pending_mod_idx.take(), val.parse::<i16>()) {
                        if mod_idx < MAXMOD {
                            tpl.mods[mod_idx] = (mi, mv);
                            mod_idx += 1;
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(tpl) = cur.take() {
            self.items.insert(tpl.key.clone(), tpl);
        }
    }

    pub fn parse_chr_str(&mut self, text: &str) {
        let mut cur: Option<CharTemplate> = None;

        for raw_line in text.lines() {
            let line = strip_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if line == ";" {
                if let Some(tpl) = cur.take() {
                    self.chars.insert(tpl.key.clone(), tpl);
                }
                continue;
            }
            if cur.is_none() {
                if let Some(key) = line.strip_suffix(':') {
                    let k = key.trim().to_string();
                    if !k.is_empty() {
                        cur = Some(CharTemplate {
                            key: k,
                            ..CharTemplate::default()
                        });
                    }
                }
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            let Some(tpl) = cur.as_mut() else { continue };
            match key {
                "name" => tpl.name = unquote(val),
                "description" => tpl.description = unquote(val),
                "sprite" => {
                    if let Ok(n) = val.parse::<u32>() {
                        tpl.sprite = n;
                    }
                }
                "flag" => tpl.flags |= parse_char_flag(val),
                "driver" => {
                    if let Ok(n) = val.parse::<u16>() {
                        tpl.driver = n;
                    }
                }
                "arg" => tpl.arg = unquote(val),
                "group" => {
                    if let Ok(n) = val.parse::<u32>() {
                        tpl.group = n;
                    }
                }
                "respawn" => {
                    if let Ok(n) = val.parse::<u32>() {
                        tpl.respawn = n;
                    }
                }
                "item" => {
                    let item_key = unquote(val);
                    if !item_key.is_empty() {
                        tpl.items.push(item_key);
                    }
                }
                "spell" => {
                    let spell_key = unquote(val);
                    if !spell_key.is_empty() {
                        tpl.spells.push(spell_key);
                    }
                }
                other if other.starts_with("V_") => {
                    if let (Some(vi), Ok(n)) = (parse_v_name(other), val.parse::<i16>()) {
                        tpl.base_values[vi] = n;
                    }
                }
                other if other.starts_with("WN_") => {
                    if let Some(slot) = parse_wn_slot(other) {
                        let item_key = unquote(val);
                        if !item_key.is_empty() {
                            tpl.worn.push((slot, item_key));
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(tpl) = cur.take() {
            self.chars.insert(tpl.key.clone(), tpl);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_zones() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("Astonia_3_Server")
            .join("zones")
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
}
