//! Master 77-archetype 3D character roster (`export_all_chars.py` port).

use super::creatures::{
    build_arachnid, build_dragon, build_floating_orb, build_monster_biped, build_quadruped,
    ArachnidSpec, MonsterBipedSpec, OrbSpec, QuadrupedSpec,
};
use super::humanoid::{build_humanoid, Beard, Build, BuiltCharacter, HumanoidSpec, Style};
use super::skeleton::build_skeleton;

pub enum CharJobKind {
    Skeleton,
    Humanoid(HumanoidSpec),
    Quadruped(QuadrupedSpec),
    Arachnid(ArachnidSpec),
    MonsterBiped(MonsterBipedSpec),
    Orb(OrbSpec),
    Dragon,
}

pub struct CharJob {
    pub archetype: i32,
    pub name: &'static str,
    pub kind: CharJobKind,
}

impl CharJob {
    pub fn build(&self) -> BuiltCharacter {
        match &self.kind {
            CharJobKind::Skeleton => build_skeleton(),
            CharJobKind::Humanoid(sp) => build_humanoid(sp),
            CharJobKind::Quadruped(sp) => build_quadruped(sp),
            CharJobKind::Arachnid(sp) => build_arachnid(sp),
            CharJobKind::MonsterBiped(sp) => build_monster_biped(sp),
            CharJobKind::Orb(sp) => build_floating_orb(sp),
            CharJobKind::Dragon => build_dragon(),
        }
    }
}

fn hum(nr: i32, name: &'static str, f: impl FnOnce(&mut HumanoidSpec)) -> CharJob {
    let mut sp = HumanoidSpec::new();
    f(&mut sp);
    CharJob { archetype: nr, name, kind: CharJobKind::Humanoid(sp) }
}

fn mon(nr: i32, name: &'static str, f: impl FnOnce(&mut MonsterBipedSpec)) -> CharJob {
    let mut sp = MonsterBipedSpec::new();
    f(&mut sp);
    CharJob { archetype: nr, name, kind: CharJobKind::MonsterBiped(sp) }
}

pub fn all_character_jobs() -> Vec<CharJob> {
    let mut jobs = Vec::with_capacity(77);

    // Archetype 8 — Bespoke Skeleton Warrior
    jobs.push(CharJob { archetype: 8, name: "Skeleton Warrior", kind: CharJobKind::Skeleton });

    // Players & Companions
    jobs.push(hum(86, "Warrior Player", |s| {
        s.outfit = "warrior_armor";
        s.primary = [0.18, 0.34, 0.20];
        s.secondary = [0.16, 0.20, 0.34];
        s.metal = [0.70, 0.74, 0.80];
        s.accent = [0.76, 0.58, 0.22];
        s.hair = [0.34, 0.17, 0.10];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.dye_hair = 3;
    }));
    jobs.push(hum(87, "Warrior Greatsword", |s| {
        s.outfit = "warrior_armor";
        s.weapon_r = "greatsword";
        s.primary = [0.18, 0.34, 0.20];
        s.secondary = [0.16, 0.20, 0.34];
        s.metal = [0.70, 0.74, 0.80];
        s.accent = [0.76, 0.58, 0.22];
        s.hair = [0.34, 0.17, 0.10];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.dye_hair = 3;
    }));
    jobs.push(hum(88, "Warrior Torch", |s| {
        s.outfit = "warrior_armor";
        s.weapon_r = "torch";
        s.primary = [0.18, 0.34, 0.20];
        s.secondary = [0.16, 0.20, 0.34];
        s.metal = [0.70, 0.74, 0.80];
        s.accent = [0.76, 0.58, 0.22];
        s.hair = [0.34, 0.17, 0.10];
        s.glow = [1.0, 0.62, 0.16];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.dye_hair = 3;
    }));
    jobs.push(hum(76, "Mage Player", |s| {
        s.outfit = "mage_robe";
        s.primary = [0.18, 0.36, 0.22];
        s.secondary = [0.14, 0.18, 0.40];
        s.accent = [0.78, 0.60, 0.22];
        s.hair = [0.36, 0.16, 0.10];
        s.glow = [0.28, 0.76, 1.0];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.dye_hair = 3;
        s.style = Style::Caster;
    }));
    jobs.push(hum(77, "Mage Staff Player", |s| {
        s.outfit = "mage_robe";
        s.weapon_r = "tri_staff";
        s.shield = "orb";
        s.primary = [0.18, 0.36, 0.22];
        s.secondary = [0.14, 0.18, 0.40];
        s.accent = [0.78, 0.60, 0.22];
        s.hair = [0.36, 0.16, 0.10];
        s.glow = [0.30, 0.80, 1.0];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.dye_hair = 3;
        s.style = Style::Caster;
    }));
    jobs.push(hum(85, "Seyan'Du Player", |s| {
        s.outfit = "warrior_armor";
        s.cape = true;
        s.accessories = &["shoulder_sash"];
        s.primary = [0.18, 0.34, 0.22];
        s.secondary = [0.16, 0.20, 0.36];
        s.metal = [0.72, 0.75, 0.82];
        s.cloak = [0.18, 0.30, 0.20];
        s.accent = [0.82, 0.62, 0.22];
        s.hair = [0.36, 0.17, 0.11];
        s.glow = [0.90, 0.32, 0.62];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.dye_hair = 3;
        s.dye_cloak = 1;
    }));

    // Guards, Knights, Warriors
    jobs.push(hum(5, "City Guard", |s| {
        s.outfit = "plate";
        s.headgear = "knight_helm";
        s.weapon_r = "halberd";
        s.primary = [0.76, 0.79, 0.84];
        s.metal = [0.84, 0.87, 0.92];
        s.accent = [0.56, 0.58, 0.64];
    }));
    jobs.push(hum(6, "Yoakin / Dorugin", |s| {
        s.build = Build::Huge;
        s.scale = 1.10;
        s.outfit = "yoakin_bulky";
        s.headgear = "bald_lean";
        s.skin = [0.30, 0.20, 0.14];
        s.secondary = [0.16, 0.14, 0.13];
        s.metal = [0.62, 0.65, 0.70];
        s.accent = [0.64, 0.50, 0.24];
    }));
    jobs.push(hum(15, "Mad Knight", |s| {
        s.scale = 1.06;
        s.outfit = "brigandine";
        s.headgear = "long_hair";
        s.weapon_r = "greatsword";
        s.primary = [0.58, 0.50, 0.44];
        s.secondary = [0.30, 0.20, 0.15];
        s.metal = [0.64, 0.62, 0.60];
        s.hair = [0.18, 0.12, 0.09];
        s.accent = [0.62, 0.48, 0.26];
    }));
    jobs.push(hum(17, "Seymour / Carlos / Super Max", |s| {
        s.outfit = "seymour_tunic";
        s.headgear = "long_hair";
        s.secondary = [0.26, 0.18, 0.12];
        s.tertiary = [0.64, 0.52, 0.36];
        s.hair = [0.66, 0.56, 0.38];
        s.accent = [0.62, 0.48, 0.24];
        s.style = Style::Civilian;
    }));
    jobs.push(hum(49, "Guildsman / Asturin / Reskin", |s| {
        s.outfit = "guild_surcoat";
        s.primary = [0.18, 0.44, 0.20];
        s.secondary = [0.16, 0.20, 0.50];
        s.metal = [0.66, 0.68, 0.72];
        s.hair = [0.58, 0.20, 0.14];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.dye_hair = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(50, "Imperial Seyan", |s| {
        s.scale = 1.06;
        s.outfit = "plate";
        s.headgear = "knight_helm";
        s.cape = true;
        s.weapon_l = "sword";
        s.primary = [0.74, 0.77, 0.82];
        s.metal = [0.80, 0.83, 0.88];
        s.cloak = [0.16, 0.42, 0.18];
        s.secondary = [0.16, 0.20, 0.48];
        s.accent = [0.82, 0.64, 0.22];
        s.dye_cloak = 1;
        s.dye_secondary = 2;
    }));
    jobs.push(hum(52, "Logain / Battle Veteran", |s| {
        s.scale = 1.04;
        s.outfit = "plate";
        s.headgear = "open_helm";
        s.cape = true;
        s.weapon_r = "sword";
        s.primary = [0.70, 0.73, 0.78];
        s.metal = [0.78, 0.81, 0.86];
        s.cloak = [0.42, 0.38, 0.14];
        s.secondary = [0.36, 0.34, 0.14];
        s.accent = [0.76, 0.60, 0.22];
        s.dye_cloak = 1;
        s.dye_secondary = 2;
    }));
    jobs.push(hum(48, "Valkyrie", |s| {
        s.female = true;
        s.outfit = "brigandine";
        s.headgear = "long_hair";
        s.cape = true;
        s.weapon_l = "spear";
        s.primary = [0.66, 0.56, 0.38];
        s.secondary = [0.30, 0.20, 0.14];
        s.metal = [0.76, 0.66, 0.40];
        s.cloak = [0.18, 0.46, 0.20];
        s.hair = [0.18, 0.24, 0.58];
        s.dye_cloak = 1;
        s.dye_hair = 2;
    }));

    // Mages, Scholars & Cultists
    jobs.push(hum(13, "Gwendylon / Moakin / Teachers", |s| {
        s.outfit = "open_elder_robe";
        s.headgear = "bald_fringe";
        s.beard = Beard::LongWhite;
        s.primary = [0.62, 0.10, 0.10];
        s.accent = [0.68, 0.68, 0.72];
        s.dye_primary = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(51, "Archmage NPC", |s| {
        s.outfit = "archmage_staff";
        s.headgear = "headband";
        s.weapon_l = "tri_staff";
        s.primary = [0.14, 0.52, 0.16];
        s.secondary = [0.14, 0.20, 0.58];
        s.hair = [0.64, 0.14, 0.14];
        s.accent = [0.84, 0.66, 0.22];
        s.glow = [0.35, 0.88, 1.0];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.dye_hair = 3;
        s.style = Style::Caster;
    }));
    jobs.push(hum(34, "Evil Monk", |s| {
        s.outfit = "robe";
        s.headgear = "hood";
        s.cape = true;
        s.weapon_r = "staff";
        s.primary = [0.14, 0.12, 0.16];
        s.cloak = [0.10, 0.08, 0.12];
        s.accent = [0.52, 0.18, 0.22];
        s.glow = [0.85, 0.18, 0.95];
        s.glow_eyes = true;
        s.style = Style::Caster;
    }));
    jobs.push(hum(59, "Talaman / Lugh / Governor", |s| {
        s.hunched = 0.22;
        s.outfit = "statesman_doublet";
        s.headgear = "white_cap";
        s.beard = Beard::TrimmedWhite;
        s.accessories = &["quill_left_ear"];
        s.primary = [0.56, 0.10, 0.10];
        s.secondary = [0.14, 0.18, 0.44];
        s.accent = [0.82, 0.66, 0.24];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.style = Style::Civilian;
    }));

    // Townsfolk, Merchants, Barkeepers, Clerks, Ladies & Royalty
    jobs.push(hum(4, "James / Townsman / Official", |s| {
        s.hunched = 0.20;
        s.outfit = "townsman_tunic";
        s.weapon_r = "cane";
        s.accessories = &["quill_left_ear"];
        s.primary = [0.16, 0.46, 0.18];
        s.tertiary = [0.48, 0.12, 0.14];
        s.hair = [0.18, 0.22, 0.54];
        s.accent = [0.76, 0.62, 0.24];
        s.dye_primary = 1;
        s.dye_hair = 2;
        s.dye_tertiary = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(47, "Merchant / Dolf / Egbert / Trader", |s| {
        s.build = Build::Stout;
        s.hunched = 0.28;
        s.outfit = "merchant_vest";
        s.headgear = "bald_fringe";
        s.accessories = &["quill_left_ear"];
        s.primary = [0.18, 0.48, 0.18];
        s.secondary = [0.16, 0.22, 0.52];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(54, "Fred / Terion / Barkeeper", |s| {
        s.build = Build::Stout;
        s.hunched = 0.22;
        s.outfit = "apron_keeper";
        s.headgear = "white_cap";
        s.beard = Beard::TrimmedWhite;
        s.accessories = &["quill_left_ear"];
        s.primary = [0.44, 0.46, 0.24];
        s.secondary = [0.14, 0.22, 0.54];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(55, "Nook / Clerks", |s| {
        s.build = Build::Lean;
        s.outfit = "clerk_waistcoat";
        s.headgear = "bald_lean";
        s.primary = [0.18, 0.46, 0.18];
        s.secondary = [0.14, 0.18, 0.48];
        s.tertiary = [0.48, 0.14, 0.16];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.dye_tertiary = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(1, "Lydia / Kelly / Young Woman", |s| {
        s.female = true;
        s.outfit = "fitted_lady";
        s.headgear = "long_hair";
        s.high_collar = true;
        s.weapon_r = "hip_dagger";
        s.primary = [0.18, 0.46, 0.20];
        s.tertiary = [0.50, 0.14, 0.16];
        s.hair = [0.18, 0.24, 0.58];
        s.dye_primary = 1;
        s.dye_hair = 2;
        s.dye_tertiary = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(3, "Guiwynn / Mature Lady", |s| {
        s.female = true;
        s.outfit = "fitted_lady";
        s.headgear = "long_hair";
        s.high_collar = true;
        s.weapon_r = "hip_dagger";
        s.primary = [0.20, 0.48, 0.22];
        s.tertiary = [0.50, 0.14, 0.16];
        s.hair = [0.18, 0.24, 0.58];
        s.dye_primary = 1;
        s.dye_hair = 2;
        s.dye_tertiary = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(25, "Countess / Noble Lady", |s| {
        s.female = true;
        s.outfit = "ballgown";
        s.headgear = "bob_hair";
        s.primary = [0.14, 0.16, 0.36];
        s.hair = [0.08, 0.08, 0.10];
        s.accent = [0.82, 0.72, 0.44];
        s.style = Style::Civilian;
    }));
    jobs.push(hum(26, "Maid / Duchess", |s| {
        s.female = true;
        s.outfit = "ballgown";
        s.headgear = "maid_cap";
        s.primary = [0.68, 0.62, 0.52];
        s.hair = [0.34, 0.20, 0.12];
        s.accent = [0.76, 0.58, 0.28];
        s.style = Style::Civilian;
    }));
    jobs.push(hum(58, "Queen Fiona / Islena", |s| {
        s.female = true;
        s.outfit = "gown";
        s.headgear = "crown";
        s.cape = true;
        s.weapon_r = "scepter";
        s.primary = [0.20, 0.52, 0.22];
        s.cloak = [0.14, 0.20, 0.54];
        s.hair = [0.56, 0.16, 0.14];
        s.accent = [0.88, 0.70, 0.22];
        s.glow = [1.0, 0.80, 0.28];
        s.dye_primary = 1;
        s.dye_cloak = 2;
        s.dye_hair = 3;
        s.style = Style::Caster;
    }));

    // Bespoke Per-NPC Raw-Sprite Overrides
    jobs.push(hum(147, "James / Arenamaster / Clanmaster", |s| {
        s.hunched = 0.22;
        s.outfit = "townsman_tunic";
        s.weapon_r = "cane";
        s.accessories = &["quill_left_ear", "ledger_book"];
        s.primary = [0.16, 0.46, 0.18];
        s.tertiary = [0.48, 0.12, 0.14];
        s.hair = [0.18, 0.22, 0.54];
        s.accent = [0.80, 0.66, 0.24];
        s.dye_primary = 1;
        s.dye_hair = 2;
        s.dye_tertiary = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(148, "Lydia (Cameron)", |s| {
        s.female = true;
        s.outfit = "fitted_lady";
        s.headgear = "long_hair";
        s.high_collar = true;
        s.weapon_r = "hip_dagger";
        s.primary = [0.24, 0.24, 0.26];
        s.tertiary = [0.24, 0.24, 0.28];
        s.hair = [0.76, 0.64, 0.24];
        s.dye_primary = 1;
        s.dye_hair = 2;
        s.dye_tertiary = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(150, "Guiwynn (Cameron)", |s| {
        s.female = true;
        s.outfit = "fitted_lady";
        s.headgear = "long_hair";
        s.high_collar = true;
        s.weapon_r = "hip_dagger";
        s.accessories = &["shoulder_sash"];
        s.primary = [0.52, 0.54, 0.56];
        s.tertiary = [0.26, 0.24, 0.26];
        s.hair = [0.52, 0.18, 0.14];
        s.accent = [0.78, 0.66, 0.42];
        s.dye_primary = 1;
        s.dye_hair = 2;
        s.dye_tertiary = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(152, "Kelly (Aston)", |s| {
        s.female = true;
        s.outfit = "fitted_lady";
        s.headgear = "long_hair";
        s.high_collar = true;
        s.weapon_r = "hip_dagger";
        s.accessories = &["coin_pouch"];
        s.primary = [0.20, 0.20, 0.22];
        s.tertiary = [0.22, 0.22, 0.24];
        s.hair = [0.36, 0.22, 0.12];
        s.dye_primary = 1;
        s.dye_hair = 2;
        s.dye_tertiary = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(200, "Fred (Cameron Alchemist/Barkeep)", |s| {
        s.build = Build::Stout;
        s.hunched = 0.22;
        s.outfit = "apron_keeper";
        s.headgear = "white_cap";
        s.beard = Beard::TrimmedWhite;
        s.accessories = &["quill_left_ear", "potion_belt"];
        s.primary = [0.44, 0.46, 0.24];
        s.secondary = [0.14, 0.52, 0.16];
        s.glow = [0.24, 0.92, 0.42];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(201, "Talaman (Cameron)", |s| {
        s.hunched = 0.20;
        s.outfit = "statesman_doublet";
        s.headgear = "white_cap";
        s.beard = Beard::TrimmedWhite;
        s.accessories = &["quill_left_ear", "ledger_book"];
        s.primary = [0.56, 0.10, 0.10];
        s.secondary = [0.14, 0.18, 0.44];
        s.accent = [0.82, 0.66, 0.24];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(202, "Egbert (Cameron Smith/Merchant)", |s| {
        s.build = Build::Stout;
        s.hunched = 0.28;
        s.outfit = "merchant_vest";
        s.headgear = "bald_fringe";
        s.accessories = &["quill_left_ear", "smith_hammer_belt"];
        s.primary = [0.16, 0.38, 0.16];
        s.secondary = [0.14, 0.20, 0.18];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(203, "Dolf (Cameron Merchant)", |s| {
        s.build = Build::Stout;
        s.hunched = 0.28;
        s.outfit = "merchant_vest";
        s.headgear = "bald_fringe";
        s.accessories = &["quill_left_ear", "coin_pouch"];
        s.primary = [0.22, 0.56, 0.22];
        s.secondary = [0.26, 0.42, 0.28];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(204, "Nook (Cameron)", |s| {
        s.build = Build::Lean;
        s.outfit = "clerk_waistcoat";
        s.headgear = "bald_lean";
        s.accessories = &["coin_pouch"];
        s.primary = [0.66, 0.14, 0.48];
        s.secondary = [0.10, 0.16, 0.56];
        s.tertiary = [0.24, 0.12, 0.50];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.dye_tertiary = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(205, "Reskin (Cameron)", |s| {
        s.outfit = "guild_surcoat";
        s.accessories = &["ledger_book"];
        s.primary = [0.36, 0.36, 0.38];
        s.secondary = [0.24, 0.24, 0.26];
        s.metal = [0.66, 0.68, 0.72];
        s.hair = [0.48, 0.40, 0.14];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.dye_hair = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(206, "Logain (Cameron)", |s| {
        s.scale = 1.05;
        s.outfit = "plate";
        s.headgear = "open_helm";
        s.cape = true;
        s.weapon_r = "sword";
        s.accessories = &["shoulder_sash"];
        s.primary = [0.70, 0.73, 0.78];
        s.metal = [0.78, 0.81, 0.86];
        s.cloak = [0.44, 0.40, 0.12];
        s.secondary = [0.40, 0.38, 0.12];
        s.accent = [0.80, 0.64, 0.22];
        s.dye_cloak = 1;
        s.dye_secondary = 2;
    }));
    jobs.push(hum(207, "Terion (Cameron)", |s| {
        s.build = Build::Stout;
        s.hunched = 0.24;
        s.outfit = "apron_keeper";
        s.headgear = "white_cap";
        s.beard = Beard::TrimmedWhite;
        s.accessories = &["quill_left_ear", "coin_pouch"];
        s.primary = [0.48, 0.46, 0.26];
        s.secondary = [0.22, 0.22, 0.24];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(208, "Asturin (Cameron)", |s| {
        s.outfit = "guild_surcoat";
        s.accessories = &["shoulder_sash"];
        s.primary = [0.68, 0.14, 0.16];
        s.secondary = [0.36, 0.14, 0.14];
        s.metal = [0.68, 0.70, 0.74];
        s.hair = [0.82, 0.66, 0.28];
        s.accent = [0.82, 0.66, 0.24];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.dye_hair = 3;
        s.style = Style::Civilian;
    }));
    jobs.push(hum(230, "Trader / Dibbler / Karl", |s| {
        s.build = Build::Stout;
        s.hunched = 0.26;
        s.outfit = "merchant_vest";
        s.headgear = "bald_fringe";
        s.accessories = &["quill_left_ear", "coin_pouch"];
        s.primary = [0.56, 0.12, 0.12];
        s.secondary = [0.36, 0.26, 0.20];
        s.dye_primary = 1;
        s.dye_secondary = 2;
        s.style = Style::Civilian;
    }));

    // Robbers, Bandits, Assassins, Nomads & Undead Humanoids
    jobs.push(hum(2, "Robber", |s| {
        s.outfit = "brigandine";
        s.weapon_r = "sword";
        s.primary = [0.62, 0.16, 0.16];
        s.secondary = [0.18, 0.44, 0.18];
        s.metal = [0.68, 0.70, 0.74];
        s.hair = [0.18, 0.22, 0.56];
        s.dye_secondary = 1;
        s.dye_hair = 2;
        s.dye_primary = 3;
    }));
    jobs.push(hum(53, "Cutthroat Robber", |s| {
        s.outfit = "leather";
        s.headgear = "hood";
        s.weapon_r = "dagger";
        s.primary = [0.28, 0.18, 0.12];
        s.secondary = [0.16, 0.12, 0.10];
        s.cloak = [0.22, 0.14, 0.10];
    }));
    jobs.push(hum(57, "Guild Assassin", |s| {
        s.build = Build::Lean;
        s.outfit = "leather";
        s.headgear = "bald_lean";
        s.side_tufts = true;
        s.weapon_l = "dagger";
        s.primary = [0.16, 0.42, 0.18];
        s.secondary = [0.12, 0.16, 0.46];
        s.hair = [0.34, 0.18, 0.12];
        s.dye_primary = 1;
        s.dye_secondary = 2;
    }));
    jobs.push(hum(10, "Bandit", |s| {
        s.outfit = "brigandine";
        s.cape = true;
        s.weapon_r = "axe";
        s.primary = [0.34, 0.20, 0.14];
        s.metal = [0.36, 0.34, 0.34];
        s.cloak = [0.24, 0.16, 0.12];
        s.beard = Beard::Dark;
    }));
    jobs.push(hum(14, "Desert Warrior", |s| {
        s.outfit = "brigandine";
        s.headgear = "turban";
        s.cape = true;
        s.weapon_r = "scimitar";
        s.shield = "round";
        s.primary = [0.64, 0.48, 0.24];
        s.cloak = [0.56, 0.16, 0.12];
        s.accent = [0.82, 0.64, 0.22];
        s.skin = [0.56, 0.38, 0.26];
    }));
    jobs.push(hum(28, "Miner Fighter", |s| {
        s.outfit = "leather";
        s.weapon_r = "hammer";
        s.primary = [0.34, 0.24, 0.16];
        s.secondary = [0.20, 0.16, 0.14];
        s.beard = Beard::Dark;
    }));
    jobs.push(hum(38, "Rogue", |s| {
        s.outfit = "tunic";
        s.headgear = "hat";
        s.weapon_r = "dagger";
        s.primary = [0.30, 0.26, 0.18];
        s.secondary = [0.20, 0.16, 0.12];
        s.cloak = [0.26, 0.20, 0.14];
    }));
    jobs.push(hum(9, "Ancient Skeleton Champion", |s| {
        s.scale = 1.08;
        s.outfit = "plate";
        s.headgear = "crown";
        s.cape = true;
        s.weapon_r = "greatsword";
        s.skin = [0.74, 0.68, 0.54];
        s.primary = [0.40, 0.30, 0.16];
        s.metal = [0.54, 0.40, 0.20];
        s.cloak = [0.28, 0.08, 0.10];
        s.glow = [0.45, 0.95, 0.35];
        s.glow_eyes = true;
    }));
    jobs.push(hum(43, "Zombie", |s| {
        s.hunched = 1.0;
        s.outfit = "tunic";
        s.skin = [0.38, 0.44, 0.32];
        s.primary = [0.24, 0.22, 0.18];
        s.secondary = [0.18, 0.16, 0.14];
        s.hair = [0.14, 0.14, 0.12];
        s.glow = [0.72, 0.95, 0.22];
        s.glow_eyes = true;
        s.style = Style::Zombie;
    }));
    jobs.push(hum(23, "Vampire Lord", |s| {
        s.scale = 1.05;
        s.outfit = "robe";
        s.high_collar = true;
        s.cape = true;
        s.weapon_r = "rapier";
        s.skin = [0.78, 0.78, 0.84];
        s.primary = [0.12, 0.10, 0.14];
        s.cloak = [0.50, 0.06, 0.08];
        s.accent = [0.72, 0.64, 0.68];
        s.hair = [0.08, 0.08, 0.10];
        s.glow = [1.0, 0.10, 0.14];
        s.glow_eyes = true;
    }));

    // Quadrupeds
    for (nr, sp) in [
        (
            19,
            QuadrupedSpec {
                name: "Wolf",
                is_bear: false,
                scale: 1.0,
                fur: [0.28, 0.29, 0.33],
                ruff: [0.48, 0.50, 0.55],
                eye: [1.0, 0.68, 0.14],
            },
        ),
        (
            12,
            QuadrupedSpec {
                name: "Forest Bear",
                is_bear: true,
                scale: 1.18,
                fur: [0.28, 0.17, 0.10],
                ruff: [0.20, 0.12, 0.07],
                eye: [0.95, 0.55, 0.12],
            },
        ),
        (
            20,
            QuadrupedSpec {
                name: "Baby Bear",
                is_bear: true,
                scale: 0.72,
                fur: [0.36, 0.23, 0.14],
                ruff: [0.28, 0.18, 0.10],
                eye: [0.90, 0.62, 0.22],
            },
        ),
    ] {
        jobs.push(CharJob { archetype: nr, name: sp.name, kind: CharJobKind::Quadruped(sp) });
    }

    // Arachnids
    for (nr, sp) in [
        (
            21,
            ArachnidSpec {
                name: "Giant Spider",
                kind: "spider",
                scale: 1.05,
                shell: [0.10, 0.09, 0.13],
                accent: [0.68, 0.10, 0.10],
                eye: [1.0, 0.14, 0.10],
            },
        ),
        (
            16,
            ArachnidSpec {
                name: "Crustacean / Creeper",
                kind: "crab",
                scale: 1.0,
                shell: [0.46, 0.18, 0.12],
                accent: [0.66, 0.30, 0.16],
                eye: [1.0, 0.75, 0.18],
            },
        ),
        (
            40,
            ArachnidSpec {
                name: "Praying Mantis",
                kind: "mantis",
                scale: 1.0,
                shell: [0.18, 0.48, 0.18],
                accent: [0.32, 0.66, 0.22],
                eye: [1.0, 0.86, 0.20],
            },
        ),
    ] {
        jobs.push(CharJob { archetype: nr, name: sp.name, kind: CharJobKind::Arachnid(sp) });
    }

    // Monster Bipeds
    jobs.push(mon(39, "Ice Demon", |s| {
        s.scale = 1.15;
        s.bulky = 1.25;
        s.horns = true;
        s.spikes = true;
        s.wings = true;
        s.weapon = "axe";
        s.body = [0.36, 0.62, 0.86];
        s.armor = [0.20, 0.38, 0.60];
        s.eye = [0.45, 0.96, 1.0];
        s.metallic = 0.35;
        s.roughness = 0.32;
    }));
    jobs.push(mon(27, "Infernal Demon", |s| {
        s.scale = 1.18;
        s.bulky = 1.28;
        s.horns = true;
        s.spikes = true;
        s.wings = true;
        s.tail = true;
        s.weapon = "sword";
        s.body = [0.56, 0.12, 0.10];
        s.armor = [0.14, 0.10, 0.12];
        s.eye = [1.0, 0.55, 0.10];
        s.roughness = 0.55;
    }));
    jobs.push(mon(29, "Earth Daemon", |s| {
        s.scale = 1.16;
        s.bulky = 1.32;
        s.horns = true;
        s.spikes = true;
        s.weapon = "hammer";
        s.body = [0.36, 0.28, 0.20];
        s.armor = [0.24, 0.20, 0.16];
        s.eye = [1.0, 0.72, 0.18];
        s.roughness = 0.85;
    }));
    jobs.push(mon(33, "Silver Golem", |s| {
        s.scale = 1.22;
        s.bulky = 1.38;
        s.core_glow = true;
        s.body = [0.68, 0.72, 0.78];
        s.armor = [0.44, 0.48, 0.56];
        s.eye = [0.32, 0.82, 1.0];
        s.metallic = 0.90;
        s.roughness = 0.26;
    }));
    jobs.push(mon(42, "Ice Golem", |s| {
        s.scale = 1.20;
        s.bulky = 1.35;
        s.spikes = true;
        s.core_glow = true;
        s.body = [0.48, 0.78, 0.96];
        s.armor = [0.28, 0.56, 0.80];
        s.eye = [0.62, 0.98, 1.0];
        s.metallic = 0.45;
        s.roughness = 0.20;
    }));
    jobs.push(mon(41, "Stone Sentinel", |s| {
        s.scale = 1.16;
        s.bulky = 1.24;
        s.weapon = "sword";
        s.body = [0.42, 0.42, 0.40];
        s.armor = [0.30, 0.30, 0.28];
        s.eye = [0.40, 0.95, 0.72];
        s.roughness = 0.88;
    }));
    jobs.push(mon(24, "Swamp Beast", |s| {
        s.scale = 1.16;
        s.bulky = 1.34;
        s.spikes = true;
        s.body = [0.18, 0.30, 0.16];
        s.armor = [0.12, 0.20, 0.10];
        s.eye = [0.90, 0.96, 0.18];
        s.roughness = 0.90;
    }));
    jobs.push(mon(37, "Werewolf", |s| {
        s.scale = 1.16;
        s.bulky = 1.20;
        s.snout = true;
        s.pointed_ears = true;
        s.tail = true;
        s.body = [0.24, 0.22, 0.24];
        s.armor = [0.14, 0.12, 0.14];
        s.eye = [1.0, 0.72, 0.14];
        s.roughness = 0.84;
    }));
    jobs.push(mon(7, "Grolm / Ogre", |s| {
        s.scale = 1.18;
        s.bulky = 1.36;
        s.weapon = "club";
        s.body = [0.40, 0.36, 0.32];
        s.armor = [0.24, 0.16, 0.10];
        s.eye = [1.0, 0.42, 0.14];
        s.roughness = 0.82;
    }));
    jobs.push(mon(31, "Knoger / Orc", |s| {
        s.scale = 1.08;
        s.bulky = 1.22;
        s.pointed_ears = true;
        s.spikes = true;
        s.weapon = "axe";
        s.body = [0.26, 0.36, 0.20];
        s.armor = [0.26, 0.24, 0.24];
        s.eye = [1.0, 0.30, 0.12];
        s.roughness = 0.76;
    }));
    jobs.push(mon(30, "Greenling / Goblin", |s| {
        s.scale = 0.72;
        s.bulky = 0.92;
        s.pointed_ears = true;
        s.weapon = "club";
        s.body = [0.24, 0.46, 0.18];
        s.armor = [0.26, 0.18, 0.10];
        s.eye = [1.0, 0.82, 0.14];
        s.roughness = 0.74;
    }));
    jobs.push(mon(35, "Gnome Fighter", |s| {
        s.scale = 0.70;
        s.bulky = 1.12;
        s.weapon = "hammer";
        s.body = [0.66, 0.50, 0.40];
        s.armor = [0.36, 0.38, 0.44];
        s.eye = [0.10, 0.10, 0.12];
        s.roughness = 0.68;
    }));
    jobs.push(mon(46, "Imp", |s| {
        s.scale = 0.66;
        s.bulky = 0.88;
        s.horns = true;
        s.wings = true;
        s.tail = true;
        s.body = [0.62, 0.14, 0.12];
        s.armor = [0.24, 0.08, 0.08];
        s.eye = [1.0, 0.78, 0.12];
        s.roughness = 0.62;
    }));
    jobs.push(mon(22, "Gnalb / Kobold", |s| {
        s.scale = 0.84;
        s.bulky = 0.98;
        s.snout = true;
        s.pointed_ears = true;
        s.weapon = "spear";
        s.body = [0.42, 0.30, 0.18];
        s.armor = [0.24, 0.18, 0.14];
        s.eye = [1.0, 0.62, 0.14];
        s.roughness = 0.76;
    }));
    jobs.push(mon(36, "Hrus Insectoid", |s| {
        s.scale = 1.02;
        s.bulky = 1.10;
        s.spikes = true;
        s.weapon = "spear";
        s.body = [0.44, 0.28, 0.12];
        s.armor = [0.26, 0.16, 0.08];
        s.eye = [0.86, 1.0, 0.20];
        s.metallic = 0.25;
        s.roughness = 0.40;
    }));
    jobs.push(mon(11, "Winged Harpy", |s| {
        s.scale = 0.96;
        s.bulky = 0.92;
        s.wings = true;
        s.body = [0.56, 0.44, 0.38];
        s.armor = [0.24, 0.20, 0.28];
        s.eye = [1.0, 0.80, 0.18];
        s.roughness = 0.72;
    }));

    // Floating Orbs
    jobs.push(CharJob {
        archetype: 44,
        name: "Ice Eye / Seeker",
        kind: CharJobKind::Orb(OrbSpec { shell: [0.34, 0.64, 0.90], core: [0.48, 0.96, 1.0] }),
    });
    jobs.push(CharJob {
        archetype: 45,
        name: "Ruby Familiar",
        kind: CharJobKind::Orb(OrbSpec { shell: [0.68, 0.16, 0.22], core: [1.0, 0.36, 0.24] }),
    });

    // Dragon of Death
    jobs.push(CharJob { archetype: 32, name: "Dragon of Death", kind: CharJobKind::Dragon });

    jobs
}
