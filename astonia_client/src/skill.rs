//! Skill table, descriptions, and raise cost calculation.
//! Direct ABI-compatible port of `Astonia_3_Client/moac/skill.c`.

use crate::net::WORLD;

pub use astonia_proto::{P_MAX, V_AGI, V_ATTACK, V_BLESS, V_INT, V_STR, V_WIS};
pub const V_PROFBASE: usize = astonia_proto::V_MAX;
pub const V_MAX: usize = astonia_proto::V_MAX + astonia_proto::P_MAX; // 63

#[repr(C)]
#[derive(Copy, Clone)]
pub struct SkillDef {
    pub name: [u8; 80],
    pub base1: i32,
    pub base2: i32,
    pub base3: i32,
    pub cost: i32,
    pub start: i32,
}

const fn skill_entry(
    name: &str,
    base1: i32,
    base2: i32,
    base3: i32,
    cost: i32,
    start: i32,
) -> SkillDef {
    let mut buf = [0u8; 80];
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() && i < 79 {
        buf[i] = bytes[i];
        i += 1;
    }
    SkillDef { name: buf, base1, base2, base3, cost, start }
}

pub static skill: [SkillDef; V_MAX] = [
    // Powers
    skill_entry("Hitpoints", -1, -1, -1, 3, 10), // 0
    skill_entry("Endurance", -1, -1, -1, 3, 10), // 1
    skill_entry("Mana", -1, -1, -1, 3, 10),      // 2
    // Attributes
    skill_entry("Wisdom", -1, -1, -1, 2, 10),    // 3
    skill_entry("Intuition", -1, -1, -1, 2, 10), // 4
    skill_entry("Agility", -1, -1, -1, 2, 10),   // 5
    skill_entry("Strength", -1, -1, -1, 2, 10),  // 6
    // Values
    skill_entry("Armor", -1, -1, -1, 0, 0),  // 7
    skill_entry("Weapon", -1, -1, -1, 0, 0), // 8
    skill_entry("Light", -1, -1, -1, 0, 0),  // 9
    skill_entry("Speed", V_AGI as i32, V_AGI as i32, V_STR as i32, 0, 0), // 10
    skill_entry("Pulse", V_INT as i32, V_WIS as i32, V_STR as i32, 1, 1), // 11
    // Primary Fighting Skills
    skill_entry("Dagger", V_INT as i32, V_AGI as i32, V_STR as i32, 1, 1), // 12
    skill_entry("Hand to Hand", V_AGI as i32, V_STR as i32, V_STR as i32, 1, 1), // 13
    skill_entry("Staff", V_INT as i32, V_AGI as i32, V_STR as i32, 1, 1),  // 14
    skill_entry("Sword", V_INT as i32, V_AGI as i32, V_STR as i32, 1, 1),  // 15
    skill_entry("Two-Handed", V_AGI as i32, V_STR as i32, V_STR as i32, 1, 1), // 16
    // Secondary Fighting Skills
    skill_entry("Armor Skill", V_AGI as i32, V_AGI as i32, V_STR as i32, 1, 1), // 17
    skill_entry("Attack", V_INT as i32, V_AGI as i32, V_STR as i32, 1, 1),      // 18
    skill_entry("Parry", V_INT as i32, V_AGI as i32, V_STR as i32, 1, 1),       // 19
    skill_entry("Warcry", V_INT as i32, V_AGI as i32, V_STR as i32, 1, 1),      // 20
    skill_entry("Tactics", V_INT as i32, V_AGI as i32, V_STR as i32, 1, 1),     // 21
    skill_entry("Surround Hit", V_INT as i32, V_AGI as i32, V_STR as i32, 1, 1), // 22
    skill_entry("Body Control", V_INT as i32, V_AGI as i32, V_STR as i32, 1, 1), // 23
    skill_entry("Speed Skill", V_INT as i32, V_AGI as i32, V_STR as i32, 1, 1), // 24
    // Misc. Skills
    skill_entry("Bartering", V_INT as i32, V_INT as i32, V_WIS as i32, 1, 1), // 25
    skill_entry("Perception", V_INT as i32, V_INT as i32, V_WIS as i32, 1, 1), // 26
    skill_entry("Stealth", V_INT as i32, V_AGI as i32, V_AGI as i32, 1, 1),   // 27
    // Spells
    skill_entry("Bless", V_INT as i32, V_INT as i32, V_WIS as i32, 1, 1), // 28
    skill_entry("Heal", V_INT as i32, V_INT as i32, V_WIS as i32, 1, 1),  // 29
    skill_entry("Freeze", V_INT as i32, V_INT as i32, V_WIS as i32, 1, 1), // 30
    skill_entry("Magic Shield", V_INT as i32, V_INT as i32, V_WIS as i32, 1, 1), // 31
    skill_entry("Lightning", V_INT as i32, V_INT as i32, V_WIS as i32, 1, 1), // 32
    skill_entry("Fire", V_INT as i32, V_INT as i32, V_WIS as i32, 1, 1),  // 33
    skill_entry("empty", V_INT as i32, V_INT as i32, V_WIS as i32, 1, 1), // 34
    skill_entry("Regenerate", V_STR as i32, V_STR as i32, V_STR as i32, 1, 1), // 35
    skill_entry("Meditate", V_WIS as i32, V_WIS as i32, V_WIS as i32, 1, 1), // 36
    skill_entry("Immunity", V_INT as i32, V_WIS as i32, V_STR as i32, 1, 1), // 37
    skill_entry("Ancient Knowledge", V_WIS as i32, V_INT as i32, V_STR as i32, 1, 1), // 38
    skill_entry("Duration", V_WIS as i32, V_INT as i32, V_STR as i32, 1, 1), // 39
    skill_entry("Rage", V_WIS as i32, V_INT as i32, V_STR as i32, 1, 1),  // 40
    skill_entry("Resist Cold", -1, -1, -1, 0, 1),                         // 41
    skill_entry("Profession", -1, -1, -1, 3, 1),                          // 42
    // Professions (0..19)
    skill_entry("Athlete", -1, -1, -1, 0, 1),   // 0
    skill_entry("Alchemist", -1, -1, -1, 0, 1), // 1
    skill_entry("Miner", -1, -1, -1, 0, 1),     // 2
    skill_entry("Assassin", -1, -1, -1, 0, 1),  // 3
    skill_entry("Thief", -1, -1, -1, 0, 1),     // 4
    skill_entry("Light", -1, -1, -1, 0, 1),     // 5
    skill_entry("Dark", -1, -1, -1, 0, 1),      // 6
    skill_entry("Trader", -1, -1, -1, 0, 1),    // 7
    skill_entry("Mercenary", -1, -1, -1, 0, 1), // 8
    skill_entry("Clan", -1, -1, -1, 0, 1),      // 9
    skill_entry("Herbalist", -1, -1, -1, 0, 1), // 10
    skill_entry("empty", -1, -1, -1, 0, 1),     // 11
    skill_entry("empty", -1, -1, -1, 0, 1),     // 12
    skill_entry("empty", -1, -1, -1, 0, 1),     // 13
    skill_entry("empty", -1, -1, -1, 0, 1),     // 14
    skill_entry("empty", -1, -1, -1, 0, 1),     // 15
    skill_entry("empty", -1, -1, -1, 0, 1),     // 16
    skill_entry("empty", -1, -1, -1, 0, 1),     // 17
    skill_entry("empty", -1, -1, -1, 0, 1),     // 18
    skill_entry("empty", -1, -1, -1, 0, 1),     // 19
];

pub static skilldesc: [&str; V_MAX] = [
    "Hitpoints ('life force') are reduced as you battle and sustain injury. The top red line above your head shows your Hitpoints level. If your Hitpoints level drops to zero, then you will die!",
    "Endurance enables you to run and fight with greater speed. When your Endurance is gone, you will slow down and feel exhausted.",
    "Magic users need Mana to cast spells. If your Mana runs out, then you can no longer cast spells or perform magic. If you stand completely still for a few moments, your Mana will replenish itself.",
    "Wisdom, a base attribute, deepens your comprehension of the secrets of spells and magic; enhances all spells and some skills.",
    "Intuition helps you remain calm and focused when fighting. This base attribute is needed for all spells and most other skills.",
    "Agility will improve your control over your body movements. This base attribute enhances all fighting skills; it will help you move and fight faster.",
    "Strength increases your physical power, allowing you to hit harder. This base attribute is needed for all fighting skills and some other skills.",
    "The amount of protection given by your armor.",
    "The amount of damage your weapon is doing.",
    "The amount of light you are radiating.",
    "How fast your movements are.",
    "Destroys the weakened enemies that surround you by transferring their Hitpoints to you in form of Mana.",
    "The Dagger skill helps you to hit the enemy more often when attacking and increases your chances to parry an enemy's hits; this skill is mainly used when fighting with daggers.",
    "This skill helps you to hit the enemy more often when attacking and increases your chances to parry an enemy's hits; this skill is mainly used when fighting with no weapons.",
    "The Staff skill helps you to hit the enemy more often when attacking and increases your chances to parry an enemy's hits; this skill is mainly used when fighting with a mage's staff.",
    "The Sword skill helps you to hit the enemy more often when attacking and increases your chances to parry an enemy's hits; this skill is mainly used when fighting with swords or other similar weapons.",
    "The Two-Handed skill helps you to hit the enemy more often when attacking and increases your chances to parry an enemy's hits; this skill is mainly used when fighting with Two-Handed weapons.",
    "This skill allows you to wear stronger armor. It may also enhance the protection value of your armor.",
    "Raise this skill to exploit your enemy's weaknesses and hit him when his defenses are down.",
    "Parry allows you to raise your defenses by fending off hits from the enemy.",
    "In the heat of battle, cry out loud, and your enemy will be stunned in terror.",
    "Tactical usage of Attack and Parry; transfers part of Parry to Attack when you hit, and vice versa when you defend.",
    "Inflicts injury to the enemies on your left side and on your right side.",
    "As you train, your body will become hard and strong, providing you with additional protection from enemy hits; Body Control helps increase your weapon value too.",
    "Helps make you a better, faster fighter - the faster you fight, the faster you kill, and the less injury you sustain. It may save thy life.",
    "Bartering increases your negotiating skills, particularly with merchants, enabling you to purchase shop items at a lower price, and sell your own items to shops for a higher price.",
    "Perception increases the depth of your sight, thus allowing you to see enemies better at night. It also allows you to more easily see those who are using Stealth.",
    "Stealth allows you to approach an enemy without being seen.",
    "Bless increases all attributes. It will make you more powerful, but only for a limited time. Casting one Bless spell costs two Mana points.",
    "This spell will heal injuries and recover Hitpoints - the greater the damage suffered, the more Mana that must be used for healing.",
    "Turns the enemy to ice. Casting one Freeze spell costs two Mana points.",
    "This spell creates a Magic Shield to increase the strength of your armor, but becomes weaker with each enemy hit received. It costs one Mana point to raise Magic Shield by two.",
    "This spell will either send a Lightning ball, or create lightning flashes to harm your enemies. One Lightning spell costs three Mana points.",
    "Fire unleashes its energy in an enormous explosion. Cost: three Mana points.",
    "empty",
    "Regenerate helps recover Hitpoints when you are standing motionless; the higher you train this skill, the faster your Hitpoints will replenish.",
    "Meditate helps a magic user recover Mana; the higher you train this skill, the faster your Mana will replenish when standing still.",
    "Reduces the power of spells cast on you by the enemy.",
    "Your knowledge of the ancients, their language and magic.",
    "Makes spells last longer.",
    "As you fight continuously, your Rage builds up to increase Attack and Parry.",
    "Resisting demonic cold.",
    "Raise this skill to be able to learn/improve your professions.",
    "Increases speed, has three times the effect of Speed Skill; also reduces endurance cost of fast mode by up to 66%; all classes, base cost 6, maxes at 30.",
    "Capable of making full moon, equinox, and solstice potions at any time (depending on profession level attained); all classes, base cost 10, maxes at 50.",
    "Increases probability to find silver/gold by 10% per PPS; reduced endurance cost (by PPS*4%); all classes, base cost 4, maxes at 20.",
    "Gets +1 to attack per PPS when attacking an enemy from the side/behind; if attacking an idle enemy from behind, gets +3 to attack per PPS, +5 damage per PPS, and backstab; all classes, base cost 10, maxes at 50.",
    "Gets +2 to stealth for each PPS; will remain invisible even when next to another character when walking or idle; a PK thief can steal from another PK within level limits; all classes, base cost 6, maxes at 30.",
    "Gets +0.5 per PPS to all bases from 6:00 to 18:00; also gets holy vision (ie. can see undead creatures in the dark but not walls/items/living beings); all classes, base cost 6, maxes at 30.",
    "Gets +0.5 per PPS to all bases from 18:00 to 6:00; also gets infravision (ie. can see other living characters in the dark but not walls/items/undead); cannot be learned by someone knowing 'Master of Light'; all classes, base cost 6, maxes at 30.",
    "Bonus (better prices) when buying/selling in shops; all classes, base cost 4, maxes at 20.",
    "PPS*2% more military points from military missions, also gets paid for doing them; all classes, base cost 4, maxes at 20.",
    "+PPS on all base stats in clan-catacombs; all classes, base cost 6, maxes at 30.",
    "Capable of picking a flower/berry/mushroom every 4-12 hours (depending on profession level attained); all classes, base cost 10, maxes at 30.",
    "Demon, non-player prof.",
    "prof13: write me!",
    "prof14: write me!",
    "prof15: write me!",
    "prof16: write me!",
    "prof17: write me!",
    "prof18: write me!",
    "prof19: write me!",
    "prof20: write me!",
];

pub fn raise_cost(v: i32, n: i32) -> i32 {
    if v < 0 || (v as usize) >= V_MAX {
        return 1;
    }
    let idx = v as usize;
    // Determine Seyan'Du status from BASE skills (`value[1]`), never gear-boosted `value[0]`,
    // so Warriors equipping `+Bless` gear or Mages equipping `+Attack` gear aren't overcharged.
    let seyan = WORLD.with_borrow(|w| w.value[1][V_ATTACK] != 0 && w.value[1][V_BLESS] != 0);
    let nr = n - skill[idx].start + 1 + 5;
    let base = nr.wrapping_mul(nr).wrapping_mul(nr).wrapping_mul(skill[idx].cost);

    if seyan {
        (base.wrapping_mul(4) / 30).max(1)
    } else {
        (base / 10).max(1)
    }
}

#[cfg(test)]
#[path = "skill_tests.rs"]
mod tests;
