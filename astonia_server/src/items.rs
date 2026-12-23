//! Runtime item instances, legacy `item_disk32` binary unpacking, equipment
//! validation, starter gear, and Astonia `tool.c:look_item` tooltip formatting.

use astonia_proto::{
    worn_slot_flag, IF_BEYONDMAXMOD, IF_LABITEM, IF_NOENHANCE, IF_QUEST, IF_WNTWOHANDED,
    INVENTORYSIZE, MAXDEPOT, MAXMOD, SKILL_TABLE, V_AGI, V_ARMOR, V_ARMORSKILL, V_ATTACK, V_BARTER,
    V_BLESS, V_BODYCONTROL, V_DAGGER, V_DURATION, V_ENDURANCE, V_FIREBALL, V_FLASH, V_FREEZE,
    V_HAND, V_HEAL, V_HP, V_IMMUNITY, V_INT, V_MAGICSHIELD, V_MANA, V_MAX, V_MEDITATE, V_PARRY,
    V_PERCEPT, V_PULSE, V_RAGE, V_REGENERATE, V_SPEEDSKILL, V_STAFF, V_STEALTH, V_STR, V_SURROUND,
    V_SWORD, V_TACTICS, V_TWOHAND, V_WARCRY, V_WIS, WN_ARMS, WN_BODY, WN_HEAD, WN_LEGS, WN_LHAND,
    WN_RHAND,
};
use serde::{Deserialize, Serialize};

use crate::templates::{ItemTemplate, TemplateCatalog};

pub const ITEM_DISK32_SIZE: usize = 228;
pub const CHAR_DISK32_MIN_LEN: usize = 1092;
/// `MAKE_DRD(DEV_ID_DB, 67 | PERSISTENT_PLAYER_DATA)` from `Astonia_3_Server/drdata.h`.
pub const DRD_DEPOT_PPD: u32 = (1u32 << 31) | (1u32 << 24) | 67;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemInstance {
    #[serde(default)]
    pub template_key: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub sprite: u32,
    pub flags: u64,
    #[serde(default)]
    pub value: u32,
    #[serde(default)]
    pub min_level: u8,
    #[serde(default)]
    pub max_level: u8,
    #[serde(default)]
    pub needs_class: u8,
    #[serde(default)]
    pub mods: [(i16, i16); MAXMOD],
    #[serde(default)]
    pub driver: u16,
    #[serde(default)]
    pub drdata: Vec<u8>,
    #[serde(default)]
    pub id: u32,
}

impl ItemInstance {
    pub fn from_template(tpl: &ItemTemplate) -> Self {
        Self {
            template_key: tpl.key.clone(),
            name: tpl.name.clone(),
            description: tpl.description.clone(),
            sprite: tpl.sprite,
            flags: tpl.flags,
            value: tpl.value,
            min_level: tpl.min_level,
            max_level: tpl.max_level,
            needs_class: tpl.needs_class,
            mods: tpl.mods,
            driver: tpl.driver,
            drdata: tpl.drdata.clone(),
            id: tpl.id,
        }
    }
}

fn read_cstr(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    buf[..end].iter().map(|&b| b as char).collect()
}

fn read_i16_le(b: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_u64_le(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(b[off..off + 8].try_into().unwrap())
}

/// Decode `value[1][0..43]` base skills from a legacy `1092`-byte `char_disk32` blob.
pub fn decode_legacy_skills(chr_blob: &[u8]) -> Option<[i16; V_MAX]> {
    if chr_blob.len() < CHAR_DISK32_MIN_LEN {
        return None;
    }
    let mut base = [0i16; V_MAX];
    // `struct character`: offset 224 = value[0][0..43] (86 bytes),
    // offset 310 = value[1][0..43] (86 bytes).
    for (i, slot) in base.iter_mut().enumerate() {
        *slot = read_i16_le(chr_blob, 310 + i * 2);
    }
    if base[V_HP] <= 0 {
        return None;
    }
    Some(base)
}

/// Unpack a single `228`-byte `item_disk32` record matching `Astonia_3_Server/server.h`.
pub fn unpack_item_disk32(b: &[u8]) -> Option<ItemInstance> {
    if b.len() < ITEM_DISK32_SIZE {
        return None;
    }
    let flags = read_u64_le(b, 0);
    if flags == 0 || (flags & IF_LABITEM) != 0 {
        return None;
    }
    let name = read_cstr(&b[8..48]);
    let description = read_cstr(&b[48..128]);
    let value = read_u32_le(b, 128);
    let min_level = b[132];
    let max_level = b[133];
    let needs_class = b[134];
    let mut mods = [(0i16, 0i16); MAXMOD];
    for (i, slot) in mods.iter_mut().enumerate() {
        let mi = read_i16_le(b, 140 + i * 2);
        let mv = read_i16_le(b, 150 + i * 2);
        *slot = (mi, mv);
    }
    let driver = read_u16_le(b, 170);
    let drdata = b[172..212].to_vec();
    let id = read_u32_le(b, 212);
    let sprite = read_u32_le(b, 220);

    Some(ItemInstance {
        template_key: String::new(),
        name,
        description,
        sprite,
        flags,
        value,
        min_level,
        max_level,
        needs_class,
        mods,
        driver,
        drdata,
        id,
    })
}

/// Decode worn (`0..12`), bag (`30..110`), and cursor (`citem`) items from legacy MariaDB blobs.
pub fn decode_legacy_inventory(
    chr_blob: &[u8],
    item_blob: &[u8],
) -> (Vec<Option<ItemInstance>>, Option<ItemInstance>) {
    let mut slots: Vec<Option<ItemInstance>> = vec![None; INVENTORYSIZE];
    if chr_blob.len() < CHAR_DISK32_MIN_LEN || item_blob.len() < ITEM_DISK32_SIZE {
        return (slots, None);
    }
    let mut off = 0usize;
    // In `struct character` (`disk32.h`): citem is at 432, item[0..110] is at 436..876.
    for (slot, dst) in slots.iter_mut().enumerate() {
        let present = read_u32_le(chr_blob, 436 + slot * 4);
        if present == 0 {
            continue;
        }
        if off + ITEM_DISK32_SIZE > item_blob.len() {
            break;
        }
        let chunk = &item_blob[off..off + ITEM_DISK32_SIZE];
        off += ITEM_DISK32_SIZE;
        // Skip legacy active-spell pseudo-items stored in slots 12..30.
        if (12..30).contains(&slot) {
            continue;
        }
        if let Some(inst) = unpack_item_disk32(chunk) {
            *dst = Some(inst);
        }
    }
    let citem_present = read_u32_le(chr_blob, 432);
    let citem = if citem_present != 0 && off + ITEM_DISK32_SIZE <= item_blob.len() {
        unpack_item_disk32(&item_blob[off..off + ITEM_DISK32_SIZE])
    } else {
        None
    };
    (slots, citem)
}

/// Scan a legacy `legacy_ppd` TLV blob for `DRD_DEPOT_PPD` and unpack up to `MAXDEPOT`
/// (80) `item_disk32` slots. Returns `None` if no depot PPD record is present.
pub fn decode_legacy_depot(ppd_blob: &[u8]) -> Option<Vec<Option<ItemInstance>>> {
    let mut off = 0usize;
    while let Some(header_end) = off.checked_add(8) {
        if header_end > ppd_blob.len() {
            break;
        }
        let id = read_u32_le(ppd_blob, off);
        let len = read_u32_le(ppd_blob, off + 4) as usize;
        off = header_end;
        let Some(end) = off.checked_add(len) else {
            break;
        };
        if end > ppd_blob.len() {
            break;
        }
        if id == DRD_DEPOT_PPD {
            let payload = &ppd_blob[off..end];
            let mut depot: Vec<Option<ItemInstance>> = vec![None; MAXDEPOT];
            let max_slots = (payload.len() / ITEM_DISK32_SIZE).min(MAXDEPOT);
            for (slot, dst) in depot.iter_mut().enumerate().take(max_slots) {
                let start = slot * ITEM_DISK32_SIZE;
                *dst = unpack_item_disk32(&payload[start..start + ITEM_DISK32_SIZE]);
            }
            return Some(depot);
        }
        off = end;
    }
    None
}

/// Sensible default base skills matching `zones/generic/player.chr`, scaled gently for QA levels.
pub fn default_class_skills(class_id: i32, level: i32) -> [i16; V_MAX] {
    let mut v = [0i16; V_MAX];
    let bonus = (level - 1).max(0) as i16;
    v[V_HP] = 10 + bonus;
    v[V_ENDURANCE] = 10 + bonus / 2;
    v[V_WIS] = 10 + bonus / 2;
    v[V_INT] = 10 + bonus / 2;
    v[V_AGI] = 10 + bonus / 2;
    v[V_STR] = 10 + bonus / 2;
    v[V_BARTER] = 1;
    v[V_PERCEPT] = 1;
    v[V_STEALTH] = 1;
    v[V_IMMUNITY] = 1 + bonus;

    if class_id == 2 {
        // Mage
        v[V_MANA] = 10 + bonus;
        v[V_DAGGER] = 1 + bonus;
        v[V_HAND] = 1;
        v[V_STAFF] = 1 + bonus;
        v[V_BLESS] = 1 + bonus;
        v[V_HEAL] = 1 + bonus;
        v[V_FREEZE] = 1 + bonus;
        v[V_MAGICSHIELD] = 1 + bonus;
        v[V_FLASH] = 1 + bonus;
        v[V_FIREBALL] = 1 + bonus;
        v[V_PULSE] = 1;
        v[V_MEDITATE] = 1 + bonus;
        v[V_DURATION] = 1;
    } else {
        // Warrior
        v[V_MANA] = 0;
        v[V_DAGGER] = 1 + bonus;
        v[V_HAND] = 1 + bonus;
        v[V_SWORD] = 1 + bonus;
        v[V_TWOHAND] = 1 + bonus;
        v[V_ATTACK] = 1 + bonus;
        v[V_PARRY] = 1 + bonus;
        v[V_WARCRY] = 1 + bonus;
        v[V_TACTICS] = 1 + bonus;
        v[V_SURROUND] = 1 + bonus;
        v[V_ARMORSKILL] = 1 + bonus;
        v[V_BODYCONTROL] = 1 + bonus;
        v[V_SPEEDSKILL] = 1 + bonus;
        v[V_REGENERATE] = 1 + bonus;
        v[V_RAGE] = 1;
    }
    v
}

/// Starter equipment & backpack matching `zones/generic/player.chr`.
pub fn starter_inventory(class_id: i32, templates: &TemplateCatalog) -> Vec<Option<ItemInstance>> {
    let mut inv: Vec<Option<ItemInstance>> = vec![None; INVENTORYSIZE];
    let put = |inv: &mut Vec<Option<ItemInstance>>, slot: usize, key: &str| {
        if let Some(tpl) = templates.items.get(key) {
            inv[slot] = Some(ItemInstance::from_template(tpl));
        }
    };

    if class_id == 2 {
        put(&mut inv, WN_RHAND, "dagger1q1");
        put(&mut inv, WN_LHAND, "torch");
        put(&mut inv, 30, "mana_potion1");
        put(&mut inv, 31, "healing_potion1");
        put(&mut inv, 32, "torch");
    } else {
        put(&mut inv, WN_RHAND, "sword1q1");
        put(&mut inv, WN_LHAND, "torch");
        put(&mut inv, WN_BODY, "armor1q1");
        put(&mut inv, WN_LEGS, "leggings1q1");
        put(&mut inv, WN_ARMS, "sleeves1q1");
        put(&mut inv, WN_HEAD, "helmet1q1");
        put(&mut inv, 30, "healing_potion1");
        put(&mut inv, 31, "healing_potion1");
        put(&mut inv, 32, "torch");
    }
    inv
}

/// Validate whether `item` can be equipped into worn slot `0..12`.
pub fn can_equip(
    item: &ItemInstance,
    slot: usize,
    inv: &[Option<ItemInstance>],
    base_values: &[i16; V_MAX],
    level: i32,
    class_id: i32,
) -> Result<(), String> {
    let need_flag = worn_slot_flag(slot);
    if need_flag == 0 || (item.flags & need_flag) == 0 {
        return Err("You cannot wear that item there.".into());
    }
    if slot == WN_RHAND
        && (item.flags & IF_WNTWOHANDED) != 0
        && inv.get(WN_LHAND).and_then(|o| o.as_ref()).is_some()
    {
        return Err("Remove your off-hand item before equipping a two-handed weapon.".into());
    }
    if slot == WN_LHAND {
        if let Some(rh) = inv.get(WN_RHAND).and_then(|o| o.as_ref()) {
            if (rh.flags & IF_WNTWOHANDED) != 0 {
                return Err("You are wielding a two-handed weapon.".into());
            }
        }
    }
    if item.min_level > 0 && level < item.min_level as i32 {
        return Err(format!("Requires level {}.", item.min_level));
    }
    if item.max_level > 0 && level > item.max_level as i32 {
        return Err(format!("Maximum level {}.", item.max_level));
    }
    if (item.needs_class & 1) != 0 && class_id != 1 {
        return Err("Only usable by a Warrior.".into());
    }
    if (item.needs_class & 2) != 0 && class_id != 2 {
        return Err("Only usable by a Mage.".into());
    }
    for &(mi, mv) in &item.mods {
        if mi < 0 && mv > 0 {
            let vi = (-mi) as usize;
            if vi < V_MAX && (base_values[vi] as i32) < mv as i32 {
                return Err(format!(
                    "Requires {} {} (you have {}).",
                    SKILL_TABLE[vi].name, mv, base_values[vi]
                ));
            }
        }
    }
    Ok(())
}

/// Format an item look response matching `Astonia_3_Server/tool.c:look_item` so
/// the client's silent FIFO hover tooltip parser (`gui/tooltip.rs`) parses it cleanly.
pub fn format_item_look(
    item: &ItemInstance,
    base_values: &[i16; V_MAX],
    is_admin: bool,
) -> Vec<String> {
    if item.name.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    lines.push(format!("\u{00B0}c5{}:", item.name));
    if !item.description.is_empty() {
        lines.push(item.description.clone());
    }

    let mut has_mod = false;
    for (n, &(mi, mv)) in item.mods.iter().enumerate() {
        if mi >= 0 && mv != 0 && (mi as usize) < V_MAX {
            if !has_mod {
                lines.push("\u{00B0}c5Modifiers:".into());
                has_mod = true;
            }
            let s = mi as usize;
            let name = SKILL_TABLE[s].name;
            if s == V_ARMOR {
                if is_admin {
                    lines
                        .push(format!("{name} {:+.2} \u{00B0}c1({n}: {s}+{mv})", mv as f32 / 20.0));
                } else {
                    lines.push(format!("{name} {:+.2}", mv as f32 / 20.0));
                }
            } else if is_admin {
                lines.push(format!("{name} {mv:+} \u{00B0}c1({n}: {s}+{mv})"));
            } else {
                lines.push(format!("{name} {mv:+}"));
            }
        }
    }

    let mut has_req = false;
    for &(mi, mv) in &item.mods {
        if mi < 0 && mv != 0 {
            let s = (-mi) as usize;
            if s < V_MAX {
                if !has_req {
                    lines.push("\u{00B0}c5Requirements:".into());
                    has_req = true;
                }
                lines.push(format!("{} {} (you have {})", SKILL_TABLE[s].name, mv, base_values[s]));
            }
        }
    }
    if !has_req && (item.min_level > 0 || item.max_level > 0 || item.needs_class != 0) {
        lines.push("\u{00B0}c5Requirements:".into());
    }
    if item.min_level > 0 {
        lines.push(format!("Minimum Level: {}", item.min_level));
    }
    if item.max_level > 0 {
        lines.push(format!("Maximum Level: {}", item.max_level));
    }
    if (item.needs_class & 1) != 0 {
        lines.push("Only usable by a Warrior.".into());
    }
    if (item.needs_class & 2) != 0 {
        lines.push("Only usable by a Mage.".into());
    }
    if (item.flags & IF_QUEST) != 0 {
        lines.push("This is a quest item. You cannot drop it or give it away.".into());
    }
    if (item.flags & IF_NOENHANCE) != 0 {
        lines.push(
            "This item resists magic, so you cannot enhance it using orbs, metals or shrines."
                .into(),
        );
    }
    if (item.flags & IF_BEYONDMAXMOD) != 0 {
        lines.push("This item goes beyond maximum modifier limits.".into());
    }
    if (59200..59299).contains(&item.sprite) || item.sprite == 59474 {
        lines.push("The item has been gilded.".into());
    }
    if (59299..=59390).contains(&item.sprite) || item.sprite == 59473 {
        lines.push("The item has been silvered.".into());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use astonia_proto::{IF_TAKE, IF_WNRHAND, V_WEAPON};

    #[test]
    fn unpacks_item_disk32_record() {
        let mut raw = vec![0u8; ITEM_DISK32_SIZE];
        raw[0..8].copy_from_slice(&(IF_TAKE | IF_WNRHAND).to_le_bytes());
        raw[8..15].copy_from_slice(b"Sword I");
        raw[48..61].copy_from_slice(b"A sharp sword");
        raw[128..132].copy_from_slice(&42u32.to_le_bytes());
        raw[140..142].copy_from_slice(&(V_WEAPON as i16).to_le_bytes());
        raw[150..152].copy_from_slice(&8i16.to_le_bytes());
        raw[220..224].copy_from_slice(&10200u32.to_le_bytes());

        let inst = unpack_item_disk32(&raw).unwrap();
        assert_eq!(inst.name, "Sword I");
        assert_eq!(inst.description, "A sharp sword");
        assert_eq!(inst.value, 42);
        assert_eq!(inst.sprite, 10200);
        assert_eq!(inst.mods[0], (V_WEAPON as i16, 8));
    }

    #[test]
    fn can_equip_enforces_slot_twohanded_and_req() {
        let mut inv: Vec<Option<ItemInstance>> = vec![None; INVENTORYSIZE];
        let base = default_class_skills(1, 1);
        let staff = ItemInstance {
            name: "Staff".into(),
            sprite: 10230,
            flags: IF_TAKE | IF_WNRHAND | IF_WNTWOHANDED,
            mods: [(-(astonia_proto::V_STAFF as i16), 10), (0, 0), (0, 0), (0, 0), (0, 0)],
            ..ItemInstance::default()
        };
        assert!(can_equip(&staff, WN_BODY, &inv, &base, 1, 1).is_err());
        inv[WN_LHAND] = Some(ItemInstance { name: "Torch".into(), ..ItemInstance::default() });
        assert!(can_equip(&staff, WN_RHAND, &inv, &base, 1, 1).is_err());
        inv[WN_LHAND] = None;
        assert!(can_equip(&staff, WN_RHAND, &inv, &base, 1, 1).is_err()); // requires staff 10
        let mut skilled = base;
        skilled[astonia_proto::V_STAFF] = 10;
        assert!(can_equip(&staff, WN_RHAND, &inv, &skilled, 1, 1).is_ok());
    }

    #[test]
    fn format_item_look_emits_tooltip_sections() {
        let item = ItemInstance {
            name: "Iron Armor".into(),
            description: "Sturdy chain mail.".into(),
            sprite: 10040,
            flags: IF_TAKE | IF_QUEST,
            mods: [(V_ARMOR as i16, 80), (-(V_ARMORSKILL as i16), 5), (0, 0), (0, 0), (0, 0)],
            ..ItemInstance::default()
        };
        let base = default_class_skills(1, 1);
        let lines = format_item_look(&item, &base, false);
        assert_eq!(lines[0], "\u{00B0}c5Iron Armor:");
        assert!(lines.iter().any(|l| l == "Armor +4.00"));
        assert!(lines.iter().any(|l| l == "Armor Skill 5 (you have 1)"));
        assert!(lines.iter().any(|l| l.contains("quest item")));
    }

    #[test]
    fn decode_legacy_depot_unpacks_tlv_slots() {
        let mut tlv = Vec::new();
        // Preceding unrelated record
        tlv.extend_from_slice(&0x8100_0010u32.to_le_bytes());
        tlv.extend_from_slice(&4u32.to_le_bytes());
        tlv.extend_from_slice(&[1, 2, 3, 4]);

        // DRD_DEPOT_PPD record with 2 item_disk32 slots (slot 0 empty, slot 1 filled)
        let mut payload = vec![0u8; ITEM_DISK32_SIZE * 2];
        let slot1 = &mut payload[ITEM_DISK32_SIZE..ITEM_DISK32_SIZE * 2];
        slot1[0..8].copy_from_slice(&astonia_proto::IF_TAKE.to_le_bytes());
        slot1[8..13].copy_from_slice(b"Torch");
        slot1[220..224].copy_from_slice(&10299u32.to_le_bytes());
        tlv.extend_from_slice(&DRD_DEPOT_PPD.to_le_bytes());
        tlv.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        tlv.extend_from_slice(&payload);

        let depot = decode_legacy_depot(&tlv).expect("depot record should be found");
        assert_eq!(depot.len(), MAXDEPOT);
        assert!(depot[0].is_none());
        let item = depot[1].as_ref().expect("slot 1 should unpack");
        assert_eq!(item.name, "Torch");
        assert_eq!(item.sprite, 10299);
        assert!(decode_legacy_depot(&[0u8; 8]).is_none());
    }
}
