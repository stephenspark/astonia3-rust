//! Runtime item instances, equipment validation, starter gear, and tooltip formatting.

use astonia_proto::{
    IF_BEYONDBOUNDS, IF_BEYONDMAXMOD, IF_MONEY, IF_NODEPOT, IF_NOENHANCE, IF_QUEST, IF_WNTWOHANDED,
    INVENTORYSIZE, MAXMOD, SKILL_TABLE, V_AGI, V_ARMOR, V_ARMORSKILL, V_ATTACK, V_BARTER, V_BLESS,
    V_BODYCONTROL, V_DAGGER, V_DURATION, V_ENDURANCE, V_FIREBALL, V_FLASH, V_FREEZE, V_HAND,
    V_HEAL, V_HP, V_IMMUNITY, V_INT, V_LIGHT, V_MAGICSHIELD, V_MANA, V_MAX, V_MEDITATE, V_PARRY,
    V_PERCEPT, V_PULSE, V_RAGE, V_REGENERATE, V_SPEEDSKILL, V_STAFF, V_STEALTH, V_STR, V_SURROUND,
    V_SWORD, V_TACTICS, V_TWOHAND, V_WARCRY, V_WEAPON, V_WIS, WN_ARMS, WN_BELT, WN_BODY, WN_CLOAK,
    WN_FEET, WN_HEAD, WN_LEGS, WN_LHAND, WN_LRING, WN_NECK, WN_RHAND, WN_RRING, worn_slot_flag,
};
use serde::{Deserialize, Serialize};

use crate::templates::{ItemTemplate, TemplateCatalog};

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

/// Sensible default base skills matching `chars.toml` player defaults, scaled gently for QA levels.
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

    if class_id == 2 || class_id == 3 {
        // Mage & Seyan'Du magical skills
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
    }
    if class_id != 2 {
        // Warrior & Seyan'Du martial skills
        if class_id != 3 {
            v[V_MANA] = 0;
        }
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
    if slot == WN_LHAND
        && let Some(rh) = inv.get(WN_RHAND).and_then(|o| o.as_ref())
        && (rh.flags & IF_WNTWOHANDED) != 0
    {
        return Err("You are wielding a two-handed weapon.".into());
    }
    if item.min_level > 0 && level < item.min_level as i32 {
        return Err(format!("Requires level {}.", item.min_level));
    }
    if item.max_level > 0 && level > item.max_level as i32 {
        return Err(format!("Maximum level {}.", item.max_level));
    }
    if (item.needs_class & 1) != 0 && class_id != 1 && class_id != 3 {
        return Err("Only usable by a Warrior or Seyan'Du.".into());
    }
    if (item.needs_class & 2) != 0 && class_id != 2 && class_id != 3 {
        return Err("Only usable by a Mage or Seyan'Du.".into());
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

/// Human-readable equipment slot label emitted in `format_item_look` so both players and the
/// client's side-by-side comparison tooltip know which worn slot an item occupies (even in shops/depots).
pub fn item_wear_slot_label(flags: u64) -> Option<&'static str> {
    if (flags & IF_WNTWOHANDED) != 0 {
        return Some("Two-Handed Weapon");
    }
    const SLOTS: &[(usize, &str)] = &[
        (WN_RHAND, "Weapon"),
        (WN_LHAND, "Off-Hand / Shield"),
        (WN_HEAD, "Helmet"),
        (WN_NECK, "Necklace"),
        (WN_BODY, "Armor"),
        (WN_CLOAK, "Cloak"),
        (WN_ARMS, "Gloves"),
        (WN_BELT, "Belt"),
        (WN_LEGS, "Leggings"),
        (WN_FEET, "Boots"),
        (WN_RRING, "Ring"),
        (WN_LRING, "Ring"),
    ];
    for &(slot, label) in SLOTS {
        if (flags & worn_slot_flag(slot)) != 0 {
            return Some(label);
        }
    }
    None
}

/// True for utility / consumable / quest / progression drivers that must never be bulk-sold as trash.
pub fn is_protected_driver(driver: u16) -> bool {
    matches!(
        driver,
        1 | 12
            | 13
            | 14
            | 16
            | 29
            | 32
            | 52
            | 55
            | 59
            | 61
            | 64
            | 77
            | 83
            | 85
            | 88
            | 89
            | 93
            | 94
            | 95
            | 118
            | 126
            | 128
            | 130
            | 132
            | 133
            | 136
            | 146
            | 192
            | 193
            | 197
    )
}

/// True for rare, enchanted, orb-enhanced, gilded/silvered, or multi-modded equipment.
pub fn is_rare_or_enhanced_item(it: &ItemInstance) -> bool {
    if (it.flags & (IF_BEYONDMAXMOD | IF_BEYONDBOUNDS)) != 0 {
        return true;
    }
    if it.name.starts_with("Fine ")
        || it.name.starts_with("Enchanted ")
        || it.name.starts_with("Runed ")
        || it.name.starts_with("Mythic ")
        || it.description.contains("(Gilded)")
        || it.description.contains("(Silvered)")
    {
        return true;
    }
    // Any item with bonus stat modifiers beyond plain single-stat Armor/Weapon/Light is enhanced/magic.
    let mut pos_mods = 0usize;
    for &(mi, mv) in &it.mods {
        if mi >= 0 && mv > 0 {
            let s = mi as usize;
            if s != V_ARMOR && s != V_WEAPON && s != V_LIGHT {
                return true;
            }
            pos_mods += 1;
        }
    }
    pos_mods >= 2
}

/// True if an item is valuable (quest, currency, potion/orb/key/scroll, or rare/enhanced gear)
/// and therefore protected from `/selljunk` and included in `Valuables` auto-loot mode.
pub fn is_valuable_item(it: &ItemInstance) -> bool {
    if (it.flags & (IF_QUEST | IF_BEYONDMAXMOD | IF_BEYONDBOUNDS | IF_NODEPOT | IF_MONEY)) != 0 {
        return true;
    }
    is_protected_driver(it.driver) || is_rare_or_enhanced_item(it)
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
    if let Some(slot_label) = item_wear_slot_label(item.flags) {
        lines.push(format!("Slot: {slot_label}"));
    }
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
    if (item.flags & IF_WNTWOHANDED) != 0 {
        lines.push("This is a two-handed weapon.".into());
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
    use astonia_proto::{IF_TAKE, IF_WNRHAND};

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
            flags: IF_TAKE | IF_QUEST | astonia_proto::IF_WNBODY,
            mods: [(V_ARMOR as i16, 80), (-(V_ARMORSKILL as i16), 5), (0, 0), (0, 0), (0, 0)],
            ..ItemInstance::default()
        };
        let base = default_class_skills(1, 1);
        let lines = format_item_look(&item, &base, false);
        assert_eq!(lines[0], "\u{00B0}c5Iron Armor:");
        assert!(lines.iter().any(|l| l == "Slot: Armor"));
        assert!(lines.iter().any(|l| l == "Armor +4.00"));
        assert!(lines.iter().any(|l| l == "Armor Skill 5 (you have 1)"));
        assert!(lines.iter().any(|l| l.contains("quest item")));
    }
}
