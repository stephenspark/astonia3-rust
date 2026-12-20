//! Skill table, descriptions, and raise cost calculation.
//! Direct ABI-compatible port of `Astonia_3_Client/moac/skill.c`.

use std::ffi::c_char;

pub const V_WIS: i32 = 3;
pub const V_INT: i32 = 4;
pub const V_AGI: i32 = 5;
pub const V_STR: i32 = 6;
pub const V_ATTACK: usize = 18;
pub const V_BLESS: usize = 28;
pub const V_PROFBASE: usize = 43;
pub const P_MAX: usize = 20;
pub const V_MAX: usize = V_PROFBASE + P_MAX; // 63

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

#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct StaticCStr(*const c_char);

// Safety: only constructed from `'static` null-terminated byte string literals.
unsafe impl Sync for StaticCStr {}

const fn skill_entry(name: &str, base1: i32, base2: i32, base3: i32, cost: i32, start: i32) -> SkillDef {
    let mut buf = [0u8; 80];
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() && i < 79 {
        buf[i] = bytes[i];
        i += 1;
    }
    SkillDef {
        name: buf,
        base1,
        base2,
        base3,
        cost,
        start,
    }
}

const fn cstr(s: &'static [u8]) -> StaticCStr {
    StaticCStr(s.as_ptr() as *const c_char)
}

#[no_mangle]
pub static skill: [SkillDef; V_MAX] = [
    // Powers
    skill_entry("Hitpoints", -1, -1, -1, 3, 10),           // 0
    skill_entry("Endurance", -1, -1, -1, 3, 10),           // 1
    skill_entry("Mana", -1, -1, -1, 3, 10),                // 2

    // Attributes
    skill_entry("Wisdom", -1, -1, -1, 2, 10),              // 3
    skill_entry("Intuition", -1, -1, -1, 2, 10),           // 4
    skill_entry("Agility", -1, -1, -1, 2, 10),             // 5
    skill_entry("Strength", -1, -1, -1, 2, 10),            // 6

    // Values
    skill_entry("Armor", -1, -1, -1, 0, 0),                // 7
    skill_entry("Weapon", -1, -1, -1, 0, 0),               // 8
    skill_entry("Light", -1, -1, -1, 0, 0),                // 9
    skill_entry("Speed", V_AGI, V_AGI, V_STR, 0, 0),       // 10

    skill_entry("Pulse", V_INT, V_WIS, V_STR, 1, 1),       // 11

    // Primary Fighting Skills
    skill_entry("Dagger", V_INT, V_AGI, V_STR, 1, 1),      // 12
    skill_entry("Hand to Hand", V_AGI, V_STR, V_STR, 1, 1), // 13
    skill_entry("Staff", V_INT, V_AGI, V_STR, 1, 1),       // 14
    skill_entry("Sword", V_INT, V_AGI, V_STR, 1, 1),       // 15
    skill_entry("Two-Handed", V_AGI, V_STR, V_STR, 1, 1),  // 16

    // Secondary Fighting Skills
    skill_entry("Armor Skill", V_AGI, V_AGI, V_STR, 1, 1), // 17
    skill_entry("Attack", V_INT, V_AGI, V_STR, 1, 1),      // 18
    skill_entry("Parry", V_INT, V_AGI, V_STR, 1, 1),       // 19
    skill_entry("Warcry", V_INT, V_AGI, V_STR, 1, 1),      // 20
    skill_entry("Tactics", V_INT, V_AGI, V_STR, 1, 1),     // 21
    skill_entry("Surround Hit", V_INT, V_AGI, V_STR, 1, 1), // 22
    skill_entry("Body Control", V_INT, V_AGI, V_STR, 1, 1), // 23
    skill_entry("Speed Skill", V_INT, V_AGI, V_STR, 1, 1), // 24

    // Misc. Skills
    skill_entry("Bartering", V_INT, V_INT, V_WIS, 1, 1),   // 25
    skill_entry("Perception", V_INT, V_INT, V_WIS, 1, 1),  // 26
    skill_entry("Stealth", V_INT, V_AGI, V_AGI, 1, 1),     // 27

    // Spells
    skill_entry("Bless", V_INT, V_INT, V_WIS, 1, 1),       // 28
    skill_entry("Heal", V_INT, V_INT, V_WIS, 1, 1),        // 29
    skill_entry("Freeze", V_INT, V_INT, V_WIS, 1, 1),      // 30
    skill_entry("Magic Shield", V_INT, V_INT, V_WIS, 1, 1), // 31
    skill_entry("Lightning", V_INT, V_INT, V_WIS, 1, 1),   // 32
    skill_entry("Fire", V_INT, V_INT, V_WIS, 1, 1),        // 33
    skill_entry("empty", V_INT, V_INT, V_WIS, 1, 1),       // 34

    skill_entry("Regenerate", V_STR, V_STR, V_STR, 1, 1),  // 35
    skill_entry("Meditate", V_WIS, V_WIS, V_WIS, 1, 1),    // 36
    skill_entry("Immunity", V_INT, V_WIS, V_STR, 1, 1),    // 37

    skill_entry("Ancient Knowledge", V_WIS, V_INT, V_STR, 1, 1), // 38

    skill_entry("Duration", V_WIS, V_INT, V_STR, 1, 1),    // 39
    skill_entry("Rage", V_WIS, V_INT, V_STR, 1, 1),        // 40
    skill_entry("Resist Cold", -1, -1, -1, 0, 1),          // 41
    skill_entry("Profession", -1, -1, -1, 3, 1),           // 42

    // Professions (0..19)
    skill_entry("Athlete", -1, -1, -1, 0, 1),              // 0
    skill_entry("Alchemist", -1, -1, -1, 0, 1),            // 1
    skill_entry("Miner", -1, -1, -1, 0, 1),                // 2
    skill_entry("Assassin", -1, -1, -1, 0, 1),             // 3
    skill_entry("Thief", -1, -1, -1, 0, 1),                // 4
    skill_entry("Light", -1, -1, -1, 0, 1),                // 5
    skill_entry("Dark", -1, -1, -1, 0, 1),                 // 6
    skill_entry("Trader", -1, -1, -1, 0, 1),               // 7
    skill_entry("Mercenary", -1, -1, -1, 0, 1),            // 8
    skill_entry("Clan", -1, -1, -1, 0, 1),                 // 9
    skill_entry("Herbalist", -1, -1, -1, 0, 1),            // 10
    skill_entry("empty", -1, -1, -1, 0, 1),                // 11
    skill_entry("empty", -1, -1, -1, 0, 1),                // 12
    skill_entry("empty", -1, -1, -1, 0, 1),                // 13
    skill_entry("empty", -1, -1, -1, 0, 1),                // 14
    skill_entry("empty", -1, -1, -1, 0, 1),                // 15
    skill_entry("empty", -1, -1, -1, 0, 1),                // 16
    skill_entry("empty", -1, -1, -1, 0, 1),                // 17
    skill_entry("empty", -1, -1, -1, 0, 1),                // 18
    skill_entry("empty", -1, -1, -1, 0, 1),                // 19
];

#[no_mangle]
pub static skilldesc: [StaticCStr; V_MAX] = [
    cstr(b"Hitpoints ('life force') are reduced as you battle and sustain injury. The top red line above your head shows your Hitpoints level. If your Hitpoints level drops to zero, then you will die!\0"),
    cstr(b"Endurance enables you to run and fight with greater speed. When your Endurance is gone, you will slow down and feel exhausted.\0"),
    cstr(b"Magic users need Mana to cast spells. If your Mana runs out, then you can no longer cast spells or perform magic. If you stand completely still for a few moments, your Mana will replenish itself.\0"),
    cstr(b"Wisdom, a base attribute, deepens your comprehension of the secrets of spells and magic; enhances all spells and some skills.\0"),
    cstr(b"Intuition helps you remain calm and focused when fighting. This base attribute is needed for all spells and most other skills.\0"),
    cstr(b"Agility will improve your control over your body movements. This base attribute enhances all fighting skills; it will help you move and fight faster.\0"),
    cstr(b"Strength increases your physical power, allowing you to hit harder. This base attribute is needed for all fighting skills and some other skills.\0"),
    cstr(b"The amount of protection given by your armor.\0"),
    cstr(b"The amount of damage your weapon is doing.\0"),
    cstr(b"The amount of light you are radiating.\0"),
    cstr(b"How fast your movements are.\0"),
    cstr(b"Destroys the weakened enemies that surround you by transferring their Hitpoints to you in form of Mana.\0"),
    cstr(b"The Dagger skill helps you to hit the enemy more often when attacking and increases your chances to parry an enemy's hits; this skill is mainly used when fighting with daggers.\0"),
    cstr(b"This skill helps you to hit the enemy more often when attacking and increases your chances to parry an enemy's hits; this skill is mainly used when fighting with no weapons.\0"),
    cstr(b"The Staff skill helps you to hit the enemy more often when attacking and increases your chances to parry an enemy's hits; this skill is mainly used when fighting with a mage's staff.\0"),
    cstr(b"The Sword skill helps you to hit the enemy more often when attacking and increases your chances to parry an enemy's hits; this skill is mainly used when fighting with swords or other similar weapons.\0"),
    cstr(b"The Two-Handed skill helps you to hit the enemy more often when attacking and increases your chances to parry an enemy's hits; this skill is mainly used when fighting with Two-Handed weapons.\0"),
    cstr(b"This skill allows you to wear stronger armor. It may also enhance the protection value of your armor.\0"),
    cstr(b"Raise this skill to exploit your enemy's weaknesses and hit him when his defenses are down.\0"),
    cstr(b"Parry allows you to raise your defenses by fending off hits from the enemy.\0"),
    cstr(b"In the heat of battle, cry out loud, and your enemy will be stunned in terror.\0"),
    cstr(b"Tactical usage of Attack and Parry; transfers part of Parry to Attack when you hit, and vice versa when you defend.\0"),
    cstr(b"Inflicts injury to the enemies on your left side and on your right side.\0"),
    cstr(b"As you train, your body will become hard and strong, providing you with additional protection from enemy hits; Body Control helps increase your weapon value too.\0"),
    cstr(b"Helps make you a better, faster fighter - the faster you fight, the faster you kill, and the less injury you sustain. It may save thy life.\0"),
    cstr(b"Bartering increases your negotiating skills, particularly with merchants, enabling you to purchase shop items at a lower price, and sell your own items to shops for a higher price.\0"),
    cstr(b"Perception increases the depth of your sight, thus allowing you to see enemies better at night. It also allows you to more easily see those who are using Stealth.\0"),
    cstr(b"Stealth allows you to approach an enemy without being seen.\0"),
    cstr(b"Bless increases all attributes. It will make you more powerful, but only for a limited time. Casting one Bless spell costs two Mana points.\0"),
    cstr(b"This spell will heal injuries and recover Hitpoints - the greater the damage suffered, the more Mana that must be used for healing.\0"),
    cstr(b"Turns the enemy to ice. Casting one Freeze spell costs two Mana points.\0"),
    cstr(b"This spell creates a Magic Shield to increase the strength of your armor, but becomes weaker with each enemy hit received. It costs one Mana point to raise Magic Shield by two.\0"),
    cstr(b"This spell will either send a Lightning ball, or create lightning flashes to harm your enemies. One Lightning spell costs three Mana points.\0"),
    cstr(b"Fire unleashes its energy in an enormous explosion. Cost: three Mana points.\0"),
    cstr(b"empty\0"),
    cstr(b"Regenerate helps recover Hitpoints when you are standing motionless; the higher you train this skill, the faster your Hitpoints will replenish.\0"),
    cstr(b"Meditate helps a magic user recover Mana; the higher you train this skill, the faster your Mana will replenish when standing still.\0"),
    cstr(b"Reduces the power of spells cast on you by the enemy.\0"),
    cstr(b"Your knowledge of the ancients, their language and magic.\0"),
    cstr(b"Makes spells last longer.\0"),
    cstr(b"As you fight continuously, your Rage builds up to increase Attack and Parry.\0"),
    cstr(b"Resisting demonic cold.\0"),
    cstr(b"Raise this skill to be able to learn/improve your professions.\0"),
    cstr(b"Increases speed, has three times the effect of Speed Skill; also reduces endurance cost of fast mode by up to 66%; all classes, base cost 6, maxes at 30.\0"),
    cstr(b"Capable of making full moon, equinox, and solstice potions at any time (depending on profession level attained); all classes, base cost 10, maxes at 50.\0"),
    cstr(b"Increases probability to find silver/gold by 10% per PPS; reduced endurance cost (by PPS*4%); all classes, base cost 4, maxes at 20.\0"),
    cstr(b"Gets +1 to attack per PPS when attacking an enemy from the side/behind; if attacking an idle enemy from behind, gets +3 to attack per PPS, +5 damage per PPS, and backstab; all classes, base cost 10, maxes at 50.\0"),
    cstr(b"Gets +2 to stealth for each PPS; will remain invisible even when next to another character when walking or idle; a PK thief can steal from another PK within level limits; all classes, base cost 6, maxes at 30.\0"),
    cstr(b"Gets +0.5 per PPS to all bases from 6:00 to 18:00; also gets holy vision (ie. can see undead creatures in the dark but not walls/items/living beings); all classes, base cost 6, maxes at 30.\0"),
    cstr(b"Gets +0.5 per PPS to all bases from 18:00 to 6:00; also gets infravision (ie. can see other living characters in the dark but not walls/items/undead); cannot be learned by someone knowing 'Master of Light'; all classes, base cost 6, maxes at 30.\0"),
    cstr(b"Bonus (better prices) when buying/selling in shops; all classes, base cost 4, maxes at 20.\0"),
    cstr(b"PPS*2% more military points from military missions, also gets paid for doing them; all classes, base cost 4, maxes at 20.\0"),
    cstr(b"+PPS on all base stats in clan-catacombs; all classes, base cost 6, maxes at 30.\0"),
    cstr(b"Capable of picking a flower/berry/mushroom every 4-12 hours (depending on profession level attained); all classes, base cost 10, maxes at 30.\0"),
    cstr(b"Demon, non-player prof.\0"),
    cstr(b"prof13: write me!\0"),
    cstr(b"prof14: write me!\0"),
    cstr(b"prof15: write me!\0"),
    cstr(b"prof16: write me!\0"),
    cstr(b"prof17: write me!\0"),
    cstr(b"prof18: write me!\0"),
    cstr(b"prof19: write me!\0"),
    cstr(b"prof20: write me!\0"),
];

extern "C" {
    static value: [[i32; V_MAX]; 2];
}

#[no_mangle]
pub extern "C" fn raise_cost(v: i32, n: i32) -> i32 {
    if v < 0 || (v as usize) >= V_MAX {
        return 1;
    }
    let idx = v as usize;
    // Hack to determine if we are a seyan:
    let seyan = unsafe { value[0][V_ATTACK] != 0 && value[0][V_BLESS] != 0 };
    let nr = n - skill[idx].start + 1 + 5;
    let base = nr
        .wrapping_mul(nr)
        .wrapping_mul(nr)
        .wrapping_mul(skill[idx].cost);

    if seyan {
        (base.wrapping_mul(4) / 30).max(1)
    } else {
        (base / 10).max(1)
    }
}
