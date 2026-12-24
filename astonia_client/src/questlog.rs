//! Questlog & Random Dungeon shrine display.
//! Direct ABI-compatible port of `Astonia_3_Client/moac/questlog.c`.

use crate::display::text::{dd_drawtext, dd_drawtext_break};
use crate::gui::state::gui_colors;
use crate::net::protocol::{cmd_getquestlog, cmd_reopen_quest};
use crate::net::WORLD;
use std::ffi::CString;
use std::sync::Mutex;

const QLF_REPEATABLE: u32 = 1 << 0;
const QLF_XREPEAT: u32 = 1 << 1;

const MAXQUEST: usize = 100;
const QF_OPEN: u8 = 1;
const QF_DONE: u8 = 2;
const MAXSHRINE: usize = 256;

const DD_CENTER: i32 = 1;
const DD_RIGHT: i32 = 2;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CQuest {
    /// C bitfield: `unsigned char done:6; unsigned char flags:2;` (LSB-first on MSVC x64)
    pub bits: u8,
}

impl CQuest {
    #[inline]
    fn done(self) -> u8 {
        self.bits & 0x3F
    }
    #[inline]
    fn flags(self) -> u8 {
        (self.bits >> 6) & 0x03
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CShrinePpd {
    pub used: [u32; MAXSHRINE / 32],
    pub continuity: u8,
}

struct QuestEntry {
    name: &'static str,
    minlevel: i32,
    maxlevel: i32,
    giver: &'static str,
    area: &'static str,
    _exp: i32,
    flags: u32,
}

static QUESTLOG: &[QuestEntry] = &[
    QuestEntry {
        name: "Lydia's Potion",
        minlevel: 1,
        maxlevel: 2,
        giver: "James",
        area: "Cameron",
        _exp: 15,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Find the Magic Item",
        minlevel: 2,
        maxlevel: 3,
        giver: "Gwendylon",
        area: "Cameron",
        _exp: 75,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "The Second Skull",
        minlevel: 3,
        maxlevel: 5,
        giver: "Gwendylon",
        area: "Cameron",
        _exp: 150,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "The Third Skull",
        minlevel: 5,
        maxlevel: 7,
        giver: "Gwendylon",
        area: "Cameron",
        _exp: 300,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Kill the Foul Magician",
        minlevel: 6,
        maxlevel: 8,
        giver: "Gwendylon",
        area: "Cameron",
        _exp: 800,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Bear Hunt",
        minlevel: 6,
        maxlevel: 8,
        giver: "Yoakin",
        area: "Cameron",
        _exp: 600,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "A Fool's Request",
        minlevel: 6,
        maxlevel: 8,
        giver: "Nook",
        area: "Cameron",
        _exp: 400,
        flags: 0,
    },
    QuestEntry {
        name: "Mages Gone Berserk",
        minlevel: 6,
        maxlevel: 9,
        giver: "Guiwynn",
        area: "Cameron",
        _exp: 800,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "The Recipe for Happiness",
        minlevel: 7,
        maxlevel: 10,
        giver: "Guiwynn",
        area: "Cameron",
        _exp: 900,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Knightly Troubles",
        minlevel: 7,
        maxlevel: 10,
        giver: "Logain",
        area: "Cameron",
        _exp: 1200,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Loisan's House",
        minlevel: 9,
        maxlevel: 12,
        giver: "Seymour",
        area: "Aston",
        _exp: 850,
        flags: 0,
    },
    QuestEntry {
        name: "The Silver Skull",
        minlevel: 10,
        maxlevel: 13,
        giver: "Seymour",
        area: "Aston",
        _exp: 1000,
        flags: 0,
    },
    QuestEntry {
        name: "Find Loisan",
        minlevel: 11,
        maxlevel: 15,
        giver: "Seymour",
        area: "Aston",
        _exp: 1500,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Jeepers Creepers",
        minlevel: 12,
        maxlevel: 18,
        giver: "Kelly",
        area: "Aston",
        _exp: 1850,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Underground Park Shrines",
        minlevel: 15,
        maxlevel: 20,
        giver: "Kelly",
        area: "Aston",
        _exp: 0,
        flags: 0,
    },
    QuestEntry {
        name: "In Search of Clara",
        minlevel: 20,
        maxlevel: 27,
        giver: "Kelly",
        area: "Aston",
        _exp: 2500,
        flags: 0,
    },
    QuestEntry {
        name: "The Astronomer's Notes",
        minlevel: 15,
        maxlevel: 20,
        giver: "Gerassimo",
        area: "Aston",
        _exp: 5000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "The Unwanted Tenants",
        minlevel: 9,
        maxlevel: 12,
        giver: "Reskin",
        area: "Cameron",
        _exp: 1250,
        flags: 0,
    },
    QuestEntry {
        name: "The Toughest Monster",
        minlevel: 20,
        maxlevel: 25,
        giver: "Sir Jones",
        area: "Aston",
        _exp: 7500,
        flags: 0,
    },
    QuestEntry {
        name: "The Toughestest Monster",
        minlevel: 20,
        maxlevel: 26,
        giver: "Sir Jones",
        area: "Aston",
        _exp: 12000,
        flags: 0,
    },
    QuestEntry {
        name: "Wanted: Occult Staff",
        minlevel: 30,
        maxlevel: 36,
        giver: "Carlos",
        area: "Aston",
        _exp: 40000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Slay the Swampbeast",
        minlevel: 23,
        maxlevel: 30,
        giver: "Clara",
        area: "Swamp",
        _exp: 22500,
        flags: 0,
    },
    QuestEntry {
        name: "Impish Bear Hunt",
        minlevel: 20,
        maxlevel: 27,
        giver: "William/Imp",
        area: "Forest",
        _exp: 12500,
        flags: 0,
    },
    QuestEntry {
        name: "Praying Mantis Stew",
        minlevel: 20,
        maxlevel: 27,
        giver: "William",
        area: "Forest",
        _exp: 15000,
        flags: 0,
    },
    QuestEntry {
        name: "The Spider Queen",
        minlevel: 25,
        maxlevel: 30,
        giver: "Hermit",
        area: "Forest",
        _exp: 25000,
        flags: 0,
    },
    QuestEntry {
        name: "Earning the Lockpick",
        minlevel: 25,
        maxlevel: 30,
        giver: "Guildmaster",
        area: "Exkordon",
        _exp: 0,
        flags: QLF_XREPEAT,
    },
    QuestEntry {
        name: "Extortion",
        minlevel: 25,
        maxlevel: 30,
        giver: "Guildmaster",
        area: "Exkordon",
        _exp: 0,
        flags: QLF_XREPEAT,
    },
    QuestEntry {
        name: "Price Fix Exposed",
        minlevel: 25,
        maxlevel: 30,
        giver: "Guildmaster",
        area: "Exkordon",
        _exp: 15000,
        flags: QLF_XREPEAT,
    },
    QuestEntry {
        name: "The Golden Lockpick",
        minlevel: 26,
        maxlevel: 33,
        giver: "Guildmaster",
        area: "Exkordon",
        _exp: 15000,
        flags: QLF_XREPEAT,
    },
    QuestEntry {
        name: "Dirty Hands",
        minlevel: 26,
        maxlevel: 33,
        giver: "Sanwyn",
        area: "Exkordon",
        _exp: 0,
        flags: 0,
    },
    QuestEntry {
        name: "The Old Governor's Cross",
        minlevel: 33,
        maxlevel: 40,
        giver: "Skeleton",
        area: "Exkordon",
        _exp: 30000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Spider Poison",
        minlevel: 30,
        maxlevel: 40,
        giver: "Cervik",
        area: "Exkordon",
        _exp: 30000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Join the Tribe",
        minlevel: 63,
        maxlevel: 80,
        giver: "Kalanur",
        area: "Nomad Plains",
        _exp: 10000,
        flags: 0,
    },
    QuestEntry {
        name: "Searching Sarkilar",
        minlevel: 63,
        maxlevel: 80,
        giver: "Kir Laas",
        area: "Nomad Plains",
        _exp: 450000,
        flags: 0,
    },
    QuestEntry {
        name: "A Golden Statue",
        minlevel: 72,
        maxlevel: 90,
        giver: "Kir Garan",
        area: "Nomad Plains",
        _exp: 280000,
        flags: 0,
    },
    QuestEntry {
        name: "Smuggler Book",
        minlevel: 10,
        maxlevel: 15,
        giver: "Imp. Commander",
        area: "Below Aston 2",
        _exp: 1000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Contraband",
        minlevel: 10,
        maxlevel: 15,
        giver: "Imp. Commander",
        area: "Below Aston 2",
        _exp: 0,
        flags: 0,
    },
    QuestEntry {
        name: "Smuggler Leader",
        minlevel: 10,
        maxlevel: 15,
        giver: "Imp. Commander",
        area: "Below Aston 2",
        _exp: 2000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "The Family Heirloom",
        minlevel: 32,
        maxlevel: 40,
        giver: "Aristocrat",
        area: "Bran. Forest",
        _exp: 40000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Bear Hunt - Again",
        minlevel: 32,
        maxlevel: 36,
        giver: "Yoatin",
        area: "Bran. Forest",
        _exp: 40000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "The Jewels of Brannington ",
        minlevel: 34,
        maxlevel: 40,
        giver: "Count B.",
        area: "Brannington",
        _exp: 0,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "A Grolm's Spoils",
        minlevel: 33,
        maxlevel: 42,
        giver: "Brenneth",
        area: "Brannington",
        _exp: 15000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "A Thief's Loot ",
        minlevel: 33,
        maxlevel: 42,
        giver: "Brenneth",
        area: "Brannington",
        _exp: 15000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "A Necromancer's Notes",
        minlevel: 33,
        maxlevel: 42,
        giver: "Brenneth",
        area: "Brannington",
        _exp: 15000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "A Rest Disturbed",
        minlevel: 36,
        maxlevel: 43,
        giver: "Spirit",
        area: "Brannington",
        _exp: 60000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "Searching a Miner's Tool",
        minlevel: 42,
        maxlevel: 48,
        giver: "Broklin",
        area: "Brannington",
        _exp: 60000,
        flags: QLF_REPEATABLE,
    },
    QuestEntry {
        name: "A Miner's Vengeance",
        minlevel: 44,
        maxlevel: 50,
        giver: "Broklin",
        area: "Brannington",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "A Miner's Misery",
        minlevel: 85,
        maxlevel: 95,
        giver: "Dwarven Chief",
        area: "Grimroot",
        _exp: 285000,
        flags: 0,
    },
    QuestEntry {
        name: "A Miner's Bane",
        minlevel: 95,
        maxlevel: 105,
        giver: "Dwarven Chief",
        area: "Grimroot",
        _exp: 395000,
        flags: 0,
    },
    QuestEntry {
        name: "A Miner's Anguish",
        minlevel: 105,
        maxlevel: 115,
        giver: "Dwarven Chief",
        area: "Grimroot",
        _exp: 525000,
        flags: 0,
    },
    QuestEntry {
        name: "A Miner Lost",
        minlevel: 115,
        maxlevel: 125,
        giver: "Dwarven Chief",
        area: "Grimroot",
        _exp: 680000,
        flags: 0,
    },
    QuestEntry {
        name: "Lizard's Teeth",
        minlevel: 95,
        maxlevel: 105,
        giver: "Dwarven Shaman",
        area: "Grimroot",
        _exp: 395000,
        flags: 0,
    },
    QuestEntry {
        name: "Collecting Berries",
        minlevel: 100,
        maxlevel: 110,
        giver: "Dwarven Shaman",
        area: "Grimroot",
        _exp: 455000,
        flags: 0,
    },
    QuestEntry {
        name: "Elitist Head",
        minlevel: 105,
        maxlevel: 115,
        giver: "Dwarven Shaman",
        area: "Grimroot",
        _exp: 525000,
        flags: 0,
    },
    QuestEntry {
        name: "Looking for Caligar",
        minlevel: 55,
        maxlevel: 65,
        giver: "Kelly",
        area: "Aston",
        _exp: 80000,
        flags: 0,
    },
    QuestEntry {
        name: "Fighting Styles",
        minlevel: 55,
        maxlevel: 65,
        giver: "Glori",
        area: "Caligar",
        _exp: 80000,
        flags: 0,
    },
    QuestEntry {
        name: "Obelisk Hunt",
        minlevel: 55,
        maxlevel: 65,
        giver: "Glori",
        area: "Caligar",
        _exp: 80000,
        flags: 0,
    },
    QuestEntry {
        name: "Find the Keyparts",
        minlevel: 55,
        maxlevel: 65,
        giver: "Glori",
        area: "Caligar",
        _exp: 80000,
        flags: 0,
    },
    QuestEntry {
        name: "Assemble the Key",
        minlevel: 55,
        maxlevel: 65,
        giver: "Glori",
        area: "Caligar",
        _exp: 80000,
        flags: 0,
    },
    QuestEntry {
        name: "Amazon Invaders",
        minlevel: 55,
        maxlevel: 65,
        giver: "Homdem",
        area: "Caligar",
        _exp: 80000,
        flags: 0,
    },
    QuestEntry {
        name: "The Emperor's Plaque",
        minlevel: 55,
        maxlevel: 65,
        giver: "Kelly",
        area: "Aston",
        _exp: 240000,
        flags: 0,
    },
    QuestEntry {
        name: "The Imperial Vault",
        minlevel: 26,
        maxlevel: 28,
        giver: "Carlos",
        area: "Aston",
        _exp: 20000,
        flags: 0,
    },
    QuestEntry {
        name: "Tunnel Magics",
        minlevel: 26,
        maxlevel: 28,
        giver: "Rouven",
        area: "Imperial Vault",
        _exp: 10000,
        flags: 0,
    },
    QuestEntry {
        name: "Chronicles of Seyan",
        minlevel: 26,
        maxlevel: 28,
        giver: "Rouven",
        area: "Imperial Vault",
        _exp: 10000,
        flags: 0,
    },
    QuestEntry {
        name: "Finding Arkhata",
        minlevel: 47,
        maxlevel: 55,
        giver: "Guard",
        area: "Brannington",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "Rammy's Crown",
        minlevel: 48,
        maxlevel: 58,
        giver: "Rammy",
        area: "Arkhata",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "Ishtar's Bracelet",
        minlevel: 49,
        maxlevel: 59,
        giver: "Jaz",
        area: "Arkhata",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "Queen Fiona's Ring",
        minlevel: 50,
        maxlevel: 60,
        giver: "Queen Fiona",
        area: "Arkhata",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "A Shopkeeper's Fright",
        minlevel: 51,
        maxlevel: 61,
        giver: "Ramin",
        area: "Arkhata",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "The Monks' Request",
        minlevel: 52,
        maxlevel: 62,
        giver: "Johnatan",
        area: "Arkhata",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "The Book Eater",
        minlevel: 53,
        maxlevel: 63,
        giver: "Tracy",
        area: "Arkhata",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "Entrance Passes",
        minlevel: 54,
        maxlevel: 64,
        giver: "Rammy",
        area: "Arkhata",
        _exp: 90000,
        flags: 0,
    },
    QuestEntry {
        name: "The Source",
        minlevel: 60,
        maxlevel: 70,
        giver: "Jada",
        area: "Arkhata",
        _exp: 120000,
        flags: 0,
    },
    QuestEntry {
        name: "Ceremonial Pot",
        minlevel: 48,
        maxlevel: 58,
        giver: "Pot Maker",
        area: "Arkhata",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "The Lost Secrets",
        minlevel: 49,
        maxlevel: 59,
        giver: "Thai Pan",
        area: "Arkhata",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "A Kidnapped Student",
        minlevel: 53,
        maxlevel: 63,
        giver: "Trainer",
        area: "Arkhata",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "The Traitors",
        minlevel: 53,
        maxlevel: 63,
        giver: "Clerk",
        area: "Arkhata",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "The Blue Harpy",
        minlevel: 58,
        maxlevel: 68,
        giver: "Hunter",
        area: "Arkhata",
        _exp: 60000,
        flags: 0,
    },
    QuestEntry {
        name: "The Mysterious Language",
        minlevel: 60,
        maxlevel: 65,
        giver: "Johnatan",
        area: "Arkhata",
        _exp: 60000,
        flags: 0,
    },
];

struct QuestState {
    havequest: bool,
    questinit: bool,
    questlist: [usize; MAXQUEST],
    questonscreen: [i32; 10],
}

static STATE: Mutex<QuestState> = Mutex::new(QuestState {
    havequest: false,
    questinit: false,
    questlist: [0; MAXQUEST],
    questonscreen: [-1; 10],
});

fn draw_text(sx: i32, sy: i32, color: u16, flags: i32, text: &str) -> i32 {
    let cs = CString::new(text).unwrap_or_default();
    dd_drawtext(sx, sy, color, flags, cs.as_ptr())
}

fn draw_text_break(x: i32, y: i32, breakx: i32, color: u16, flags: i32, text: &str) -> i32 {
    let cs = CString::new(text).unwrap_or_default();
    dd_drawtext_break(x, y, breakx, color, flags, cs.as_ptr())
}

fn questproz(cnt: u8) -> i32 {
    let mut val = 100.0f32;
    for _ in 0..cnt {
        val *= 0.825;
    }
    val as i32
}

fn draw_shrine_row(
    y: i32,
    label: &str,
    values: &[i16],
    bit_offset: usize,
    used: &[u32; 8],
    continuity: i16,
    gray: u16,
) {
    let mut x = draw_text(10, y, gray, 0, label);
    for (n, &val) in values.iter().enumerate().skip(1) {
        let m = n + bit_offset;
        let idx = m / 32;
        let bit = 1u32 << (m & 31);
        if (used[idx] & bit) != 0 {
            x = draw_text(x, y, gray, 0, "- ");
        } else if val < continuity {
            let s = format!("{val} ");
            x = draw_text(x, y, gray, 0, &s);
        }
    }
}

pub fn do_display_random() -> i32 {
    const INDEC: [i16; 10] = [0, 11, 24, 38, 43, 57, 64, 76, 83, 96];
    const BRIBES: [i16; 10] = [0, 15, 22, 34, 48, 54, 67, 78, 86, 93];
    const WELDING: [i16; 10] = [0, 18, 27, 32, 46, 52, 62, 72, 81, 98];
    const EDGE: [i16; 10] = [0, 13, 26, 36, 42, 59, 66, 74, 88, 91];
    const KINDNESS: [i16; 3] = [0, 21, 55];
    const JOBLESS: [i16; 6] = [0, 20, 45, 61, 82, 97];
    const SECURITY: [i16; 9] = [0, 10, 29, 41, 58, 69, 75, 85, 94];

    let (used, continuity, white, gray) = (
        WORLD.with_borrow(|w| w.shrine.used),
        WORLD.with_borrow(|w| w.shrine.continuity as i16),
        gui_colors().white,
        gui_colors().gray,
    );

    let mut y = 55;
    draw_text((10 + 204) / 2, y, white, DD_CENTER, "Random Dungeon");
    y += 24;

    draw_text(10, y, gray, 0, &format!("Continuity: {continuity}"));
    y += 12;

    draw_shrine_row(y, "Indecisiveness: ", &INDEC, 0, &used, continuity, gray);
    y += 12;
    draw_shrine_row(y, "Bribes: ", &BRIBES, 10, &used, continuity, gray);
    y += 12;
    draw_shrine_row(y, "Welding: ", &WELDING, 20, &used, continuity, gray);
    y += 12;
    draw_shrine_row(y, "LOE: ", &EDGE, 30, &used, continuity, gray);
    y += 12;
    draw_shrine_row(y, "Kindness: ", &KINDNESS, 40, &used, continuity, gray);
    y += 12;
    draw_shrine_row(y, "Security: ", &SECURITY, 53, &used, continuity, gray);
    y += 12;
    draw_shrine_row(y, "Jobless: ", &JOBLESS, 63, &used, continuity, gray);
    y += 12;

    let x = draw_text(10, y, gray, 0, "Vitality: ");
    if (used[50 / 32] & (1 << (50 & 31))) != 0 {
        draw_text(x, y, gray, 0, "- ");
    } else if 30 < continuity {
        draw_text(x, y, gray, 0, "30");
    }
    y += 12;

    let x = draw_text(10, y, gray, 0, "Death: ");
    if (used[51 / 32] & (1 << (51 & 31))) != 0 {
        draw_text(x, y, gray, 0, "- ");
    } else if 37 < continuity {
        draw_text(x, y, gray, 0, "37");
    }
    y += 12;

    let x = draw_text(10, y, gray, 0, "Braveness: ");
    if (used[52 / 32] & (1 << (52 & 31))) != 0 {
        draw_text(x, y, gray, 0, "- ");
    } else if 51 < continuity {
        draw_text(x, y, gray, 0, "51");
    }
    y += 24;

    draw_text_break(
        10,
        y,
        204,
        gray,
        0,
        "Only shrines in dungeons you have already solved (used the continuity shrine), but not yet used, are shown. The continuity shrine shown is the first one you haven't used yet.",
    )
}

pub fn do_display_questlog(nr: i32) -> i32 {
    let mut need_fetch = false;
    let sorted = {
        let mut st = STATE.lock().unwrap();
        if !st.questinit {
            let count = QUESTLOG.len();
            for (n, slot) in st.questlist.iter_mut().enumerate().take(count) {
                *slot = n;
            }
            st.questlist[..count].sort_by(|&a, &b| {
                QUESTLOG[b]
                    .minlevel
                    .cmp(&QUESTLOG[a].minlevel)
                    .then_with(|| QUESTLOG[b].maxlevel.cmp(&QUESTLOG[a].maxlevel))
                    .then_with(|| a.cmp(&b))
            });
            st.questinit = true;
        }
        if !st.havequest {
            st.havequest = true;
            need_fetch = true;
        }
        st.questlist
    };

    if need_fetch {
        cmd_getquestlog();
    }

    if nr == 10 {
        return do_display_random();
    }

    let off = (nr - 1) * 9;
    let mut onscreen = [-1i32; 10];
    let (white, gray, lightblue) = (gui_colors().white, gui_colors().gray, gui_colors().lightblue);

    let mut y = 55;
    let mut cnt = 0i32;

    for pass in 0..2 {
        for &n in &sorted[..QUESTLOG.len()] {
            let q = WORLD.with_borrow(|w| w.quest[n]);
            let qflags = q.flags();
            let qdone = q.done();
            let entry = &QUESTLOG[n];

            let show =
                (pass == 0 && qflags == QF_OPEN && qdone < 10) || (pass == 1 && qflags == QF_DONE);
            if !show {
                continue;
            }

            if cnt >= off {
                if (entry.flags & QLF_REPEATABLE) != 0 && (qflags & QF_DONE) != 0 && qdone < 10 {
                    draw_text(200, y, lightblue, DD_RIGHT, "Re-Open");
                }
                if (entry.flags & QLF_XREPEAT) != 0 && (qflags & QF_DONE) != 0 {
                    draw_text(200, y, gray, DD_RIGHT, "(Junk Item)");
                }
                draw_text(10, y, white, 0, &format!("Quest: {}", entry.name));
                y += 10;

                draw_text(10, y, gray, 0, &format!("From: {} in {}.", entry.giver, entry.area));
                y += 10;

                let status = if (qflags & QF_DONE) != 0 { "Done" } else { "Open" };
                if (entry.flags & (QLF_REPEATABLE | QLF_XREPEAT)) != 0 {
                    let plural = if qdone != 1 { "s" } else { "" };
                    draw_text(
                        10,
                        y,
                        gray,
                        0,
                        &format!(
                            "Done: {} time{} ({}% exp). {}.",
                            qdone,
                            plural,
                            questproz(qdone),
                            status
                        ),
                    );
                } else {
                    draw_text(
                        10,
                        y,
                        gray,
                        0,
                        &format!("Done: {qdone} time. (not repeatable). {status}."),
                    );
                }
                y += 20;
            }

            let slot = cnt - off;
            if (0..10).contains(&slot) {
                onscreen[slot as usize] = n as i32;
            }
            cnt += 1;
            if cnt >= off + 9 {
                break;
            }
        }
        if cnt >= off + 9 {
            break;
        }
    }

    if cnt == 0 {
        y += 50;
        y = draw_text((10 + 202) / 2, y, white, DD_CENTER, "Your questlog is empty.");
    }

    STATE.lock().unwrap().questonscreen = onscreen;
    y
}

pub fn quest_select(nr: i32) {
    if !(0..=9).contains(&nr) {
        return;
    }
    let selected = STATE.lock().unwrap().questonscreen[nr as usize];
    if selected != -1 {
        cmd_reopen_quest(selected);
    }
}

#[derive(Clone, Debug)]
pub struct QuestCardSnapshot {
    pub name: String,
    pub giver: String,
    pub area: String,
    pub done: u8,
    pub exp_pct: i32,
    pub is_done: bool,
    pub repeatable: bool,
    pub can_reopen: bool,
    pub is_xrepeat_done: bool,
}

#[derive(Clone, Debug)]
pub struct QuestPageSnapshot {
    pub total_pages: i32,
    pub reopen_mask: u16,
    pub cards: Vec<QuestCardSnapshot>,
}

#[derive(Clone, Debug)]
pub struct ShrineRowSnapshot {
    pub label: &'static str,
    pub tokens: Vec<(String, bool)>,
}

#[derive(Clone, Debug)]
pub struct ShrineSnapshot {
    pub continuity: i16,
    pub rows: Vec<ShrineRowSnapshot>,
}

fn ensure_quest_init_and_fetch() -> [usize; MAXQUEST] {
    let mut need_fetch = false;
    let sorted = {
        let mut st = STATE.lock().unwrap();
        if !st.questinit {
            let count = QUESTLOG.len();
            for (n, slot) in st.questlist.iter_mut().enumerate().take(count) {
                *slot = n;
            }
            st.questlist[..count].sort_by(|&a, &b| {
                QUESTLOG[b]
                    .minlevel
                    .cmp(&QUESTLOG[a].minlevel)
                    .then_with(|| QUESTLOG[b].maxlevel.cmp(&QUESTLOG[a].maxlevel))
                    .then_with(|| a.cmp(&b))
            });
            st.questinit = true;
        }
        if !st.havequest {
            st.havequest = true;
            need_fetch = true;
        }
        st.questlist
    };
    if need_fetch {
        cmd_getquestlog();
    }
    sorted
}

pub fn get_quest_page_snapshot(page: i32, per_page: usize) -> QuestPageSnapshot {
    let sorted = ensure_quest_init_and_fetch();
    let per_page = per_page.max(1);
    let p = page.clamp(1, 9) as usize;
    let off = (p - 1) * per_page;
    let mut all_indices = Vec::new();
    for pass in 0..2 {
        for &n in &sorted[..QUESTLOG.len()] {
            let q = WORLD.with_borrow(|w| w.quest[n]);
            let qflags = q.flags();
            let qdone = q.done();
            let show =
                (pass == 0 && qflags == QF_OPEN && qdone < 10) || (pass == 1 && qflags == QF_DONE);
            if show {
                all_indices.push(n);
            }
        }
    }
    let total_pages = all_indices.len().div_ceil(per_page).max(1) as i32;
    let mut onscreen = [-1i32; 10];
    let mut reopen_mask = 0u16;
    let mut cards = Vec::new();
    for (slot, &n) in all_indices.iter().skip(off).take(per_page.min(10)).enumerate() {
        let q = WORLD.with_borrow(|w| w.quest[n]);
        let qflags = q.flags();
        let qdone = q.done();
        let entry = &QUESTLOG[n];
        let is_done = (qflags & QF_DONE) != 0;
        let can_reopen = (entry.flags & QLF_REPEATABLE) != 0 && is_done && qdone < 10;
        let is_xrepeat_done = (entry.flags & QLF_XREPEAT) != 0 && is_done;
        if can_reopen {
            reopen_mask |= 1u16 << slot;
        }
        onscreen[slot] = n as i32;
        cards.push(QuestCardSnapshot {
            name: entry.name.trim().to_string(),
            giver: entry.giver.to_string(),
            area: entry.area.to_string(),
            done: qdone,
            exp_pct: questproz(qdone),
            is_done,
            repeatable: (entry.flags & (QLF_REPEATABLE | QLF_XREPEAT)) != 0,
            can_reopen,
            is_xrepeat_done,
        });
    }
    STATE.lock().unwrap().questonscreen = onscreen;
    QuestPageSnapshot { total_pages, reopen_mask, cards }
}

pub fn get_shrine_snapshot() -> ShrineSnapshot {
    const INDEC: [i16; 10] = [0, 11, 24, 38, 43, 57, 64, 76, 83, 96];
    const BRIBES: [i16; 10] = [0, 15, 22, 34, 48, 54, 67, 78, 86, 93];
    const WELDING: [i16; 10] = [0, 18, 27, 32, 46, 52, 62, 72, 81, 98];
    const EDGE: [i16; 10] = [0, 13, 26, 36, 42, 59, 66, 74, 88, 91];
    const KINDNESS: [i16; 3] = [0, 21, 55];
    const JOBLESS: [i16; 6] = [0, 20, 45, 61, 82, 97];
    const SECURITY: [i16; 9] = [0, 10, 29, 41, 58, 69, 75, 85, 94];

    ensure_quest_init_and_fetch();
    let (used, continuity) = WORLD.with_borrow(|w| (w.shrine.used, w.shrine.continuity as i16));

    let build_row = |label: &'static str, values: &[i16], bit_offset: usize| -> ShrineRowSnapshot {
        let mut tokens = Vec::new();
        for (n, &val) in values.iter().enumerate().skip(1) {
            let m = n + bit_offset;
            let idx = m / 32;
            let bit = 1u32 << (m & 31);
            if (used[idx] & bit) != 0 {
                tokens.push(("-".to_string(), true));
            } else if val < continuity {
                tokens.push((val.to_string(), false));
            }
        }
        ShrineRowSnapshot { label, tokens }
    };
    let build_single = |label: &'static str, bit_idx: usize, val: i16| -> ShrineRowSnapshot {
        let mut tokens = Vec::new();
        if (used[bit_idx / 32] & (1u32 << (bit_idx & 31))) != 0 {
            tokens.push(("-".to_string(), true));
        } else if val < continuity {
            tokens.push((val.to_string(), false));
        }
        ShrineRowSnapshot { label, tokens }
    };

    ShrineSnapshot {
        continuity,
        rows: vec![
            build_row("Indecisiveness", &INDEC, 0),
            build_row("Bribes", &BRIBES, 10),
            build_row("Welding", &WELDING, 20),
            build_row("LOE", &EDGE, 30),
            build_row("Kindness", &KINDNESS, 40),
            build_row("Security", &SECURITY, 53),
            build_row("Jobless", &JOBLESS, 63),
            build_single("Vitality", 50, 30),
            build_single("Death", 51, 37),
            build_single("Braveness", 52, 51),
        ],
    }
}
