//! Shared Astonia 3 wire-protocol constants, opcodes, authenticated encryption, and WorldRates.

pub mod crypto;

use serde::{Deserialize, Serialize};

/// View radius in tiles (121x121 viewport). Must match server & client.
pub const DIST: usize = 60;
pub const MAPDX: usize = DIST * 2 + 1;
pub const MAPDY: usize = DIST * 2 + 1;
pub const MAP_CELLS: usize = MAPDX * MAPDY;

/// Simulation ticks per second (modernized from legacy 24 Hz to 60 Hz).
pub const TICKS: u32 = 60;

/// Scale a legacy 24 Hz tick count to the current `TICKS` rate, preserving real-world duration.
#[inline]
pub const fn ticks_from_legacy(t24: u32) -> u32 {
    let scaled = (t24 * TICKS + 12) / 24;
    if t24 > 0 && scaled == 0 { 1 } else { scaled }
}

pub const DEFAULT_PORT: u16 = 5556;
pub const MAX_USERNAME: usize = 40;
pub const MAX_PASSWORD: usize = 16;

// Native Account Creation / Deletion magic (client <-> server)
pub const ACCT_REQ_MAGIC: [u8; 2] = [0xA3, 0x01];
pub const ACCT_RESP_MAGIC: [u8; 2] = [0xA3, 0xAC];
pub const ACCT_OP_CREATE: u8 = 1;
pub const ACCT_OP_DELETE: u8 = 2;
pub const CREATE_FLAG_FEMALE: u8 = 1;
pub const CREATE_FLAG_MAGE: u8 = 2;
pub const CREATE_PKT_LEN: usize = 140;
pub const DELETE_PKT_LEN: usize = 60;

// Client -> Server opcodes
pub const CL_NOP: u8 = 1;
pub const CL_MOVE: u8 = 2;
pub const CL_SWAP: u8 = 3;
pub const CL_TAKE: u8 = 4;
pub const CL_DROP: u8 = 5;
pub const CL_KILL: u8 = 6;
pub const CL_CONTAINER: u8 = 7;
pub const CL_TEXT: u8 = 8;
pub const CL_USE: u8 = 9;
pub const CL_BLESS: u8 = 10;
pub const CL_FIREBALL: u8 = 11;
pub const CL_HEAL: u8 = 12;
pub const CL_MAGICSHIELD: u8 = 13;
pub const CL_FREEZE: u8 = 14;
pub const CL_RAISE: u8 = 15;
pub const CL_USE_INV: u8 = 16;
pub const CL_FLASH: u8 = 17;
pub const CL_BALL: u8 = 18;
pub const CL_WARCRY: u8 = 19;
pub const CL_LOOK_CONTAINER: u8 = 20;
pub const CL_LOOK_MAP: u8 = 21;
pub const CL_LOOK_INV: u8 = 22;
pub const CL_LOOK_CHAR: u8 = 23;
pub const CL_LOOK_ITEM: u8 = 24;
pub const CL_GIVE: u8 = 25;
pub const CL_SPEED: u8 = 26;
pub const CL_STOP: u8 = 27;
pub const CL_TAKE_GOLD: u8 = 28;
pub const CL_DROP_GOLD: u8 = 29;
pub const CL_JUNK_ITEM: u8 = 30;
pub const CL_CLIENTINFO: u8 = 31;
pub const CL_FIGHTMODE: u8 = 32;
pub const CL_TICKER: u8 = 33;
pub const CL_CONTAINER_FAST: u8 = 34;
pub const CL_FASTSELL: u8 = 35;
pub const CL_LOG: u8 = 36;
pub const CL_TELEPORT: u8 = 37;
pub const CL_PULSE: u8 = 38;
pub const CL_PING: u8 = 39;
pub const CL_GETQUESTLOG: u8 = 40;
pub const CL_REOPENQUEST: u8 = 41;

pub const CLIENT_INFO_SIZE: usize = 152;

// Auto-loot filter modes (stored in SQLite `auto_loot` column and synced via `#L0`..`#L3`).
pub const AUTO_LOOT_OFF: u8 = 0;
pub const AUTO_LOOT_ALL: u8 = 1;
pub const AUTO_LOOT_VALUABLES: u8 = 2;
pub const AUTO_LOOT_RARE: u8 = 3;

// Server -> Client opcodes
pub const SV_SCROLL_UP: u8 = 1;
pub const SV_SCROLL_DOWN: u8 = 2;
pub const SV_SCROLL_LEFT: u8 = 3;
pub const SV_SCROLL_RIGHT: u8 = 4;
pub const SV_SCROLL_LEFTUP: u8 = 5;
pub const SV_SCROLL_RIGHTUP: u8 = 6;
pub const SV_SCROLL_LEFTDOWN: u8 = 7;
pub const SV_SCROLL_RIGHTDOWN: u8 = 8;
pub const SV_TEXT: u8 = 9;
pub const SV_SETVAL0: u8 = 10;
pub const SV_SETVAL1: u8 = 11;
pub const SV_SETHP: u8 = 12;
pub const SV_SETMANA: u8 = 13;
pub const SV_SETITEM: u8 = 14;
pub const SV_SETORIGIN: u8 = 15;
pub const SV_SETTICK: u8 = 16;
pub const SV_SETCITEM: u8 = 17;
pub const SV_ACT: u8 = 18;
pub const SV_EXIT: u8 = 19;
pub const SV_NAME: u8 = 20;
pub const SV_SERVER: u8 = 21;
pub const SV_CONTAINER: u8 = 22;
pub const SV_CONCNT: u8 = 23;
pub const SV_ENDURANCE: u8 = 24;
pub const SV_LIFESHIELD: u8 = 25;
pub const SV_EXP: u8 = 26;
pub const SV_EXP_USED: u8 = 27;
pub const SV_PRICE: u8 = 28;
pub const SV_CPRICE: u8 = 29;
pub const SV_GOLD: u8 = 30;
pub const SV_LOOKINV: u8 = 31;
pub const SV_ITEMPRICE: u8 = 32;
pub const SV_CYCLES: u8 = 33;
pub const SV_CEFFECT: u8 = 34;
pub const SV_UEFFECT: u8 = 35;
pub const SV_REALTIME: u8 = 36;
pub const SV_SPEEDMODE: u8 = 37;
pub const SV_FIGHTMODE: u8 = 38;
pub const SV_CONTYPE: u8 = 39;
pub const SV_CONNAME: u8 = 40;
pub const SV_LOGINDONE: u8 = 43;
pub const SV_SPECIAL: u8 = 44;
pub const SV_TELEPORT: u8 = 45;
pub const SV_SETRAGE: u8 = 46;
pub const SV_MIRROR: u8 = 47;
pub const SV_PROF: u8 = 48;
pub const SV_PING: u8 = 49;
pub const SV_UNIQUE: u8 = 50;
pub const SV_MIL_EXP: u8 = 51;
pub const SV_QUESTLOG: u8 = 52;
pub const SV_COMPANION: u8 = 53;
pub const SV_TICKRATE: u8 = 54;
/// Equipped right/left hand 3D visual kinds for any character (`[SV_EQUIP, cn_lo, cn_hi, rhand, lhand]`, 5 bytes).
pub const SV_EQUIP: u8 = 55;

// Modular 3D hand-socket equipment visual kinds (used by SV_EQUIP and assets/models/items/<id>/model.glb)
pub const EQUIP_NONE: u8 = 0;
pub const EQUIP_DAGGER: u8 = 1;
pub const EQUIP_SWORD: u8 = 2;
pub const EQUIP_TWOHAND: u8 = 3;
pub const EQUIP_AXE: u8 = 4;
pub const EQUIP_STAFF: u8 = 5;
pub const EQUIP_TORCH_UNLIT: u8 = 6;
pub const EQUIP_TORCH_LIT: u8 = 7;
pub const EQUIP_SHIELD: u8 = 8;
pub const EQUIP_ORB: u8 = 9;
pub const EQUIP_TORCH_GREEN: u8 = 10;
pub const EQUIP_TORCH_BLUE: u8 = 11;

/// Map an equipped right-hand or left-hand item (`flags`, `sprite`) into a compact `EQUIP_*`
/// 3D socket visual ID. Works both server-side (with full `IF_*` flags) and client-side (from
/// sprite ID alone when `flags == 0`).
pub const fn classify_hand_equip(flags: u64, sprite: u32, is_offhand: bool) -> u8 {
    if sprite == 0 && flags == 0 {
        return EQUIP_NONE;
    }
    match sprite {
        50022 => return EQUIP_TORCH_LIT,
        59798 => return EQUIP_TORCH_GREEN,
        59800 => return EQUIP_TORCH_BLUE,
        50023 | 50024 | 59799 | 59801 => return EQUIP_TORCH_UNLIT,
        _ => {}
    }
    if !is_offhand {
        if (flags & IF_STAFF) != 0 || (sprite >= 10230 && sprite <= 10259) {
            EQUIP_STAFF
        } else if (flags & IF_TWOHAND) != 0 || (sprite >= 10260 && sprite <= 10289) {
            EQUIP_TWOHAND
        } else if (flags & IF_AXE) != 0 {
            EQUIP_AXE
        } else if (flags & IF_DAGGER) != 0 || (sprite >= 10170 && sprite <= 10199) {
            EQUIP_DAGGER
        } else if (flags & (IF_SWORD | IF_WEAPON)) != 0 || sprite != 0 {
            EQUIP_SWORD
        } else {
            EQUIP_NONE
        }
    } else if sprite != 0 {
        if (flags & IF_STAFF) != 0 { EQUIP_ORB } else { EQUIP_SHIELD }
    } else {
        EQUIP_NONE
    }
}

// SV_MAP header bits
pub const SV_MAPTHIS: u8 = 0;
pub const SV_MAPNEXT: u8 = 16;
pub const SV_MAPOFF: u8 = 32;
pub const SV_MAPPOS: u8 = 16 + 32;
pub const SV_MAP01: u8 = 64;
pub const SV_MAP10: u8 = 128;
pub const SV_MAP11: u8 = 64 + 128;

// Map flags (matching Astonia_3_Server/server.h)
pub const MF_MOVEBLOCK: u32 = 1 << 0;
pub const MF_SIGHTBLOCK: u32 = 1 << 1;
pub const MF_TMOVEBLOCK: u32 = 1 << 2;
pub const MF_TSIGHTBLOCK: u32 = 1 << 3;
pub const MF_INDOORS: u32 = 1 << 4;
pub const MF_RESTAREA: u32 = 1 << 5;
pub const MF_DOOR: u32 = 1 << 6;
pub const MF_SOUNDBLOCK: u32 = 1 << 7;
pub const MF_SHOUTBLOCK: u32 = 1 << 9;
pub const MF_CLAN: u32 = 1 << 10;
pub const MF_ARENA: u32 = 1 << 11;
pub const MF_PEACE: u32 = 1 << 12;
pub const MF_NEUTRAL: u32 = 1 << 13;
pub const MF_FIRETHRU: u32 = 1 << 14;
pub const MF_SLOWDEATH: u32 = 1 << 15;
pub const MF_NOLIGHT: u32 = 1 << 16;
pub const MF_NOMAGIC: u32 = 1 << 17;
pub const MF_UNDERWATER: u32 = 1 << 18;
pub const MF_NOREGEN: u32 = 1 << 19;

// Client map flags (matching Astonia_3_Server/client.h)
pub const CMF_LIGHT: u32 = 15;
pub const CMF_VISIBLE: u32 = 16;
pub const CMF_TAKE: u32 = 32;
pub const CMF_USE: u32 = 64;
pub const CMF_INFRA: u32 = 128;
pub const CMF_UNDERWATER: u32 = 256;

// Astonia direction constants (matching Astonia_3_Server/direction.h)
pub const DX_RIGHT: u8 = 1;
pub const DX_RIGHTDOWN: u8 = 2;
pub const DX_DOWN: u8 = 3;
pub const DX_LEFTDOWN: u8 = 4;
pub const DX_LEFT: u8 = 5;
pub const DX_LEFTUP: u8 = 6;
pub const DX_UP: u8 = 7;
pub const DX_RIGHTUP: u8 = 8;

/// Convert a tile delta `(dx, dy)` into an Astonia direction constant `1..=8`.
pub fn dir_from_delta(dx: i32, dy: i32) -> u8 {
    match (dx.signum(), dy.signum()) {
        (1, 0) => DX_RIGHT,
        (1, 1) => DX_RIGHTDOWN,
        (0, 1) => DX_DOWN,
        (-1, 1) => DX_LEFTDOWN,
        (-1, 0) => DX_LEFT,
        (-1, -1) => DX_LEFTUP,
        (0, -1) => DX_UP,
        (1, -1) => DX_RIGHTUP,
        _ => DX_DOWN,
    }
}

// Character action constants (matching Astonia_3_Server/act.h)
pub const AC_IDLE: u8 = 0;
pub const AC_WALK: u8 = 1;
pub const AC_TAKE: u8 = 2;
pub const AC_DROP: u8 = 3;
pub const AC_ATTACK1: u8 = 4;
pub const AC_ATTACK2: u8 = 5;
pub const AC_ATTACK3: u8 = 6;
pub const AC_USE: u8 = 7;
pub const AC_FIREBALL1: u8 = 10;
pub const AC_BALL1: u8 = 12;
pub const AC_MAGICSHIELD: u8 = 14;
pub const AC_FLASH: u8 = 15;
pub const AC_BLESS_SELF: u8 = 16;
pub const AC_HEAL_SELF: u8 = 19;
pub const AC_FREEZE: u8 = 22;
pub const AC_WARCRY: u8 = 23;
pub const AC_PULSE: u8 = 27;
pub const AC_DIE: u8 = 50;

// Inventory / container sizes
pub const INVENTORYSIZE: usize = 110;
pub const BAG_START: usize = 30;
pub const STORESIZE: usize = 110;
pub const MAXDEPOT: usize = 80;
pub const MAXQUEST: usize = 100;
pub const MAXMOD: usize = 5;
pub const MAXEF: usize = 64;

// Phase 3 fixed packet lengths (including opcode byte)
pub const QUESTLOG_PKT_LEN: usize = 137; // 1 + 100 CQuest + 36 CShrinePpd (3 bytes C tail pad)
pub const COMPANION_PKT_LEN: usize = 20;
pub const TELEPORT_PKT_LEN: usize = 13; // 1 + 12 bytes (96 node bits)

// Client `cef_*` effect type IDs (matching astonia_client/src/net/server_effects.rs)
pub const CEF_SHIELD: i32 = 1;
pub const CEF_BALL: i32 = 2;
pub const CEF_STRIKE: i32 = 3;
pub const CEF_FIREBALL: i32 = 4;
pub const CEF_FLASH: i32 = 5;
pub const CEF_EXPLODE: i32 = 7;
pub const CEF_WARCRY: i32 = 8;
pub const CEF_BLESS: i32 = 9;
pub const CEF_HEAL: i32 = 10;
pub const CEF_FREEZE: i32 = 11;
pub const CEF_BURN: i32 = 12;
pub const CEF_POTION: i32 = 14;
pub const CEF_CURSE: i32 = 18;
pub const CEF_PULSE: i32 = 21;
pub const CEF_PULSEBACK: i32 = 22;
pub const CEF_FIRERING: i32 = 23;

// Player action states (`SV_ACT`) matching `astonia_client/src/game/overlays.rs`.
pub const PAC_IDLE: u16 = 0;
pub const PAC_MOVE: u16 = 1;
pub const PAC_TAKE: u16 = 2;
pub const PAC_DROP: u16 = 3;
pub const PAC_KILL: u16 = 4;
pub const PAC_USE: u16 = 5;

// Companion protocol constants (matching astonia_client/src/renderer/ui/companion.rs)
pub const COMP_STATE_DISMISSED: u8 = 0;
pub const COMP_STATE_ALIVE: u8 = 1;
pub const COMP_STATE_RALLYING: u8 = 2;
pub const COMP_TYPE_WARRIOR: u8 = 1;
pub const COMP_TYPE_MAGE: u8 = 2;
pub const COMP_TYPE_SEYAN: u8 = 3;
pub const COMP_STANCE_AGGRESSIVE: u8 = 0;
pub const COMP_STANCE_DEFENSIVE: u8 = 1;
pub const COMP_STANCE_PASSIVE: u8 = 2;

// Questlog CQuest bitfield helpers
pub const QF_OPEN: u8 = 1;
pub const QF_DONE: u8 = 2;

#[inline]
pub fn pack_cquest(done_count: u8, flags: u8) -> u8 {
    (done_count & 0x3F) | ((flags & 0x03) << 6)
}

// Professions (matching Astonia_3_Server/server.h & client skill.rs)
pub const P_ATHLETE: usize = 0;
pub const P_ALCHEMIST: usize = 1;
pub const P_MINER: usize = 2;
pub const P_ASSASSIN: usize = 3;
pub const P_THIEF: usize = 4;
pub const P_LIGHT: usize = 5;
pub const P_DARK: usize = 6;
pub const P_TRADER: usize = 7;
pub const P_MERCENARY: usize = 8;
pub const P_CLAN: usize = 9;
pub const P_HERBALIST: usize = 10;
pub const P_DEMON: usize = 11;
pub const P_MAX: usize = 20;
pub const PROF_PKT_LEN: usize = 21;

#[derive(Clone, Copy, Debug)]
pub struct ProfMeta {
    pub id: usize,
    pub name: &'static str,
    pub base_cost: u8,
    pub max_level: u8,
}

pub const PROF_TABLE: [ProfMeta; 11] = [
    ProfMeta { id: P_ATHLETE, name: "Athlete", base_cost: 6, max_level: 30 },
    ProfMeta { id: P_ALCHEMIST, name: "Alchemist", base_cost: 10, max_level: 50 },
    ProfMeta { id: P_MINER, name: "Miner", base_cost: 4, max_level: 20 },
    ProfMeta { id: P_ASSASSIN, name: "Assassin", base_cost: 10, max_level: 50 },
    ProfMeta { id: P_THIEF, name: "Thief", base_cost: 6, max_level: 30 },
    ProfMeta { id: P_LIGHT, name: "Light", base_cost: 6, max_level: 30 },
    ProfMeta { id: P_DARK, name: "Dark", base_cost: 6, max_level: 30 },
    ProfMeta { id: P_TRADER, name: "Trader", base_cost: 4, max_level: 20 },
    ProfMeta { id: P_MERCENARY, name: "Mercenary", base_cost: 4, max_level: 20 },
    ProfMeta { id: P_CLAN, name: "Clan", base_cost: 6, max_level: 30 },
    ProfMeta { id: P_HERBALIST, name: "Herbalist", base_cost: 10, max_level: 30 },
];

pub fn find_prof_by_name(name: &str) -> Option<&'static ProfMeta> {
    let key = name.trim();
    PROF_TABLE.iter().find(|p| p.name.eq_ignore_ascii_case(key))
}

// Worn slot indices (matching Astonia_3_Server/server.h)
pub const WN_NECK: usize = 0;
pub const WN_HEAD: usize = 1;
pub const WN_CLOAK: usize = 2;
pub const WN_ARMS: usize = 3;
pub const WN_BODY: usize = 4;
pub const WN_BELT: usize = 5;
pub const WN_RHAND: usize = 6;
pub const WN_LEGS: usize = 7;
pub const WN_LHAND: usize = 8;
pub const WN_RRING: usize = 9;
pub const WN_FEET: usize = 10;
pub const WN_LRING: usize = 11;

// Skill / stat indices (matching Astonia_3_Server/server.h)
pub const V_HP: usize = 0;
pub const V_ENDURANCE: usize = 1;
pub const V_MANA: usize = 2;
pub const V_WIS: usize = 3;
pub const V_INT: usize = 4;
pub const V_AGI: usize = 5;
pub const V_STR: usize = 6;
pub const V_ARMOR: usize = 7;
pub const V_WEAPON: usize = 8;
pub const V_LIGHT: usize = 9;
pub const V_SPEED: usize = 10;
pub const V_PULSE: usize = 11;
pub const V_DAGGER: usize = 12;
pub const V_HAND: usize = 13;
pub const V_STAFF: usize = 14;
pub const V_SWORD: usize = 15;
pub const V_TWOHAND: usize = 16;
pub const V_ARMORSKILL: usize = 17;
pub const V_ATTACK: usize = 18;
pub const V_PARRY: usize = 19;
pub const V_WARCRY: usize = 20;
pub const V_TACTICS: usize = 21;
pub const V_SURROUND: usize = 22;
pub const V_BODYCONTROL: usize = 23;
pub const V_SPEEDSKILL: usize = 24;
pub const V_BARTER: usize = 25;
pub const V_PERCEPT: usize = 26;
pub const V_STEALTH: usize = 27;
pub const V_BLESS: usize = 28;
pub const V_HEAL: usize = 29;
pub const V_FREEZE: usize = 30;
pub const V_MAGICSHIELD: usize = 31;
pub const V_FLASH: usize = 32;
pub const V_FIREBALL: usize = 33;
pub const V_EMPTY: usize = 34;
pub const V_REGENERATE: usize = 35;
pub const V_MEDITATE: usize = 36;
pub const V_IMMUNITY: usize = 37;
pub const V_DEMON: usize = 38;
pub const V_DURATION: usize = 39;
pub const V_RAGE: usize = 40;
pub const V_COLD: usize = 41;
pub const V_PROFESSION: usize = 42;
pub const V_MAX: usize = 43;

// Item flags (u64, matching Astonia_3_Server/server.h)
pub const IF_USED: u64 = 1 << 0;
pub const IF_MOVEBLOCK: u64 = 1 << 1;
pub const IF_SIGHTBLOCK: u64 = 1 << 2;
pub const IF_TAKE: u64 = 1 << 3;
pub const IF_USE: u64 = 1 << 4;
pub const IF_WNHEAD: u64 = 1 << 5;
pub const IF_WNNECK: u64 = 1 << 6;
pub const IF_WNBODY: u64 = 1 << 7;
pub const IF_WNARMS: u64 = 1 << 8;
pub const IF_WNBELT: u64 = 1 << 9;
pub const IF_WNLEGS: u64 = 1 << 10;
pub const IF_WNFEET: u64 = 1 << 11;
pub const IF_WNLHAND: u64 = 1 << 12;
pub const IF_WNRHAND: u64 = 1 << 13;
pub const IF_WNCLOAK: u64 = 1 << 14;
pub const IF_WNLRING: u64 = 1 << 15;
pub const IF_WNRRING: u64 = 1 << 16;
pub const IF_WNTWOHANDED: u64 = 1 << 17;
pub const IF_AXE: u64 = 1 << 18;
pub const IF_DAGGER: u64 = 1 << 19;
pub const IF_HAND: u64 = 1 << 20;
pub const IF_SHIELD: u64 = 1 << 21;
pub const IF_STAFF: u64 = 1 << 22;
pub const IF_SWORD: u64 = 1 << 23;
pub const IF_TWOHAND: u64 = 1 << 24;
pub const IF_DOOR: u64 = 1 << 25;
pub const IF_QUEST: u64 = 1 << 26;
pub const IF_SOUNDBLOCK: u64 = 1 << 27;
pub const IF_STEPACTION: u64 = 1 << 28;
pub const IF_MONEY: u64 = 1 << 29;
pub const IF_NODECAY: u64 = 1 << 30;
pub const IF_FRONTWALL: u64 = 1 << 31;
pub const IF_DEPOT: u64 = 1 << 32;
pub const IF_NODEPOT: u64 = 1 << 33;
pub const IF_NODROP: u64 = 1 << 34;
pub const IF_NOJUNK: u64 = 1 << 35;
pub const IF_PLAYERBODY: u64 = 1 << 36;
pub const IF_BONDTAKE: u64 = 1 << 37;
pub const IF_BONDWEAR: u64 = 1 << 38;
pub const IF_LABITEM: u64 = 1 << 39;
pub const IF_VOID: u64 = 1 << 40;
pub const IF_NOENHANCE: u64 = 1 << 41;
pub const IF_BEYONDBOUNDS: u64 = 1 << 42;
pub const IF_BEYONDMAXMOD: u64 = 1 << 43;

pub const IF_WEAPON: u64 = IF_AXE | IF_DAGGER | IF_HAND | IF_STAFF | IF_SWORD | IF_TWOHAND;
pub const IF_WEAR: u64 = IF_WNHEAD
    | IF_WNNECK
    | IF_WNBODY
    | IF_WNARMS
    | IF_WNBELT
    | IF_WNLEGS
    | IF_WNFEET
    | IF_WNLHAND
    | IF_WNRHAND
    | IF_WNCLOAK
    | IF_WNLRING
    | IF_WNRRING;

/// Item flag mask sent over the wire in `SV_SETITEM` / `SV_SETCITEM` (matching `player.c`).
pub const ITEM_WIRE_FLAGS_MASK: u64 = IF_USE | IF_WEAR | IF_WNTWOHANDED;

// Character flags (u64, matching Astonia_3_Server/server.h)
pub const CF_USED: u64 = 1 << 0;
pub const CF_IMMORTAL: u64 = 1 << 1;
pub const CF_GOD: u64 = 1 << 2;
pub const CF_PLAYER: u64 = 1 << 3;
pub const CF_STAFF: u64 = 1 << 4;
pub const CF_RESPAWN: u64 = 1 << 13;
pub const CF_MALE: u64 = 1 << 14;
pub const CF_FEMALE: u64 = 1 << 15;
pub const CF_WARRIOR: u64 = 1 << 16;
pub const CF_MAGE: u64 = 1 << 17;
pub const CF_ARCH: u64 = 1 << 18;
pub const CF_NOATTACK: u64 = 1 << 20;
pub const CF_HASNAME: u64 = 1 << 21;
pub const CF_QUESTITEM: u64 = 1 << 22;
pub const CF_NOGIVE: u64 = 1 << 31;
pub const CF_PLAYERLIKE: u64 = 1 << 32;
pub const CF_PAID: u64 = 1 << 34;
pub const CF_ALIVE: u64 = 1 << 36;
pub const CF_NOPLRATT: u64 = 1 << 50;

/// Metadata for each character stat/skill (`V_0..V_42`).
#[derive(Clone, Copy, Debug)]
pub struct SkillMeta {
    pub name: &'static str,
    pub base1: i8,
    pub base2: i8,
    pub base3: i8,
    pub cost: u8,
    pub start: i16,
}

const fn sk(
    name: &'static str,
    base1: i8,
    base2: i8,
    base3: i8,
    cost: u8,
    start: i16,
) -> SkillMeta {
    SkillMeta { name, base1, base2, base3, cost, start }
}

/// Skill table matching `Astonia_3_Server/skill.c` and client `skill.rs`.
pub const SKILL_TABLE: [SkillMeta; V_MAX] = [
    sk("Hitpoints", -1, -1, -1, 3, 10),     // 0
    sk("Endurance", -1, -1, -1, 3, 10),     // 1
    sk("Mana", -1, -1, -1, 3, 10),          // 2
    sk("Wisdom", -1, -1, -1, 2, 10),        // 3
    sk("Intuition", -1, -1, -1, 2, 10),     // 4
    sk("Agility", -1, -1, -1, 2, 10),       // 5
    sk("Strength", -1, -1, -1, 2, 10),      // 6
    sk("Armor", -1, -1, -1, 0, 0),          // 7
    sk("Weapon", -1, -1, -1, 0, 0),         // 8
    sk("Light", -1, -1, -1, 0, 0),          // 9
    sk("Speed", 5, 5, 6, 0, 0),             // 10
    sk("Pulse", 4, 4, 3, 1, 1),             // 11
    sk("Dagger", 4, 5, 6, 1, 1),            // 12
    sk("Hand to Hand", 5, 6, 6, 1, 1),      // 13
    sk("Staff", 4, 5, 6, 1, 1),             // 14
    sk("Sword", 4, 5, 6, 1, 1),             // 15
    sk("Two-Handed", 5, 6, 6, 1, 1),        // 16
    sk("Armor Skill", 5, 5, 6, 1, 1),       // 17
    sk("Attack", 4, 5, 6, 1, 1),            // 18
    sk("Parry", 4, 5, 6, 1, 1),             // 19
    sk("Warcry", 4, 5, 6, 1, 1),            // 20
    sk("Tactics", 4, 5, 6, 1, 1),           // 21
    sk("Surround Hit", 4, 5, 6, 1, 1),      // 22
    sk("Body Control", 4, 5, 6, 1, 1),      // 23
    sk("Speed Skill", 4, 5, 6, 1, 1),       // 24
    sk("Bartering", 4, 4, 3, 1, 1),         // 25
    sk("Perception", 4, 4, 3, 1, 1),        // 26
    sk("Stealth", 4, 5, 5, 1, 1),           // 27
    sk("Bless", 4, 4, 3, 1, 1),             // 28
    sk("Heal", 4, 4, 3, 1, 1),              // 29
    sk("Freeze", 4, 4, 3, 1, 1),            // 30
    sk("Magic Shield", 4, 4, 3, 1, 1),      // 31
    sk("Lightning", 4, 4, 3, 1, 1),         // 32
    sk("Fire", 4, 4, 3, 1, 1),              // 33
    sk("empty", 4, 4, 3, 1, 1),             // 34
    sk("Regenerate", 6, 6, 6, 1, 1),        // 35
    sk("Meditate", 3, 3, 3, 1, 1),          // 36
    sk("Immunity", 4, 3, 6, 1, 1),          // 37
    sk("Ancient Knowledge", 4, 3, 6, 0, 1), // 38
    sk("Duration", 4, 3, 6, 1, 1),          // 39
    sk("Rage", 4, 6, 6, 1, 1),              // 40
    sk("Resist Cold", -1, -1, -1, 0, 1),    // 41
    sk("Profession", -1, -1, -1, 3, 1),     // 42
];

/// Experience to character level (matching client `exp2level`).
pub fn exp2level(exp: u32) -> i32 {
    if exp < 1 {
        return 1;
    }
    ((exp as f64).sqrt().sqrt() as i32).max(1)
}

/// EXP cost to raise skill `v` from `cur` to `cur + 1` (matching `skill.c:raise_cost`).
pub fn skill_raise_cost(v: usize, cur: i32, seyan: bool) -> u32 {
    if v >= V_MAX {
        return u32::MAX;
    }
    let meta = &SKILL_TABLE[v];
    if meta.cost == 0 {
        return u32::MAX;
    }
    let nr = (cur - meta.start as i32 + 1 + 5).max(1) as i64;
    let base = nr * nr * nr * meta.cost as i64;
    let cost = if seyan { (base * 4) / 30 } else { base / 10 };
    cost.max(1) as u32
}

/// Return the required `IF_WN*` flag for an equipment slot (`0..12`).
pub fn worn_slot_flag(slot: usize) -> u64 {
    match slot {
        WN_NECK => IF_WNNECK,
        WN_HEAD => IF_WNHEAD,
        WN_CLOAK => IF_WNCLOAK,
        WN_ARMS => IF_WNARMS,
        WN_BODY => IF_WNBODY,
        WN_BELT => IF_WNBELT,
        WN_RHAND => IF_WNRHAND,
        WN_LEGS => IF_WNLEGS,
        WN_LHAND => IF_WNLHAND,
        WN_RRING => IF_WNRRING,
        WN_FEET => IF_WNFEET,
        WN_LRING => IF_WNLRING,
        _ => 0,
    }
}

/// Server gameplay rates. Multipliers & speed bonus default to vanilla;
/// `skill_max` (500), `auto_vip` (true), and `no_fog_of_war` (true) retain their quality-of-life defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldRates {
    pub exp_multiplier: u32,
    pub gold_multiplier: u32,
    pub military_multiplier: u32,
    pub player_speed_bonus: u32,
    pub skill_max: u32,
    pub auto_vip: bool,
    #[serde(default = "default_true")]
    pub no_fog_of_war: bool,
}

fn default_true() -> bool {
    true
}

impl Default for WorldRates {
    fn default() -> Self {
        Self {
            exp_multiplier: 1,
            gold_multiplier: 1,
            military_multiplier: 1,
            player_speed_bonus: 0,
            skill_max: 500,
            auto_vip: true,
            no_fog_of_war: true,
        }
    }
}

impl WorldRates {
    pub fn clamp_all(&mut self) {
        self.exp_multiplier = self.exp_multiplier.clamp(1, 1000);
        self.gold_multiplier = self.gold_multiplier.clamp(1, 1000);
        self.military_multiplier = self.military_multiplier.clamp(1, 1000);
        self.player_speed_bonus = self.player_speed_bonus.clamp(0, 1000);
        self.skill_max = self.skill_max.clamp(100, 1000);
    }

    pub fn set_field(&mut self, key: &str, value: &str) -> Result<(), String> {
        match key.to_ascii_lowercase().as_str() {
            "exp" | "exp_multiplier" => {
                self.exp_multiplier =
                    value.parse::<u32>().map_err(|_| "expected integer 1..=1000")?;
            }
            "gold" | "gold_multiplier" => {
                self.gold_multiplier =
                    value.parse::<u32>().map_err(|_| "expected integer 1..=1000")?;
            }
            "military" | "mil" | "military_multiplier" => {
                self.military_multiplier =
                    value.parse::<u32>().map_err(|_| "expected integer 1..=1000")?;
            }
            "speed" | "player_speed_bonus" => {
                self.player_speed_bonus =
                    value.parse::<u32>().map_err(|_| "expected integer 0..=1000")?;
            }
            "skill_max" | "skillmax" => {
                self.skill_max = value.parse::<u32>().map_err(|_| "expected integer 100..=1000")?;
            }
            "auto_vip" | "autovip" | "vip" => {
                self.auto_vip = match value.to_ascii_lowercase().as_str() {
                    "1" | "true" | "on" | "yes" => true,
                    "0" | "false" | "off" | "no" => false,
                    _ => return Err("expected on/off or 1/0".into()),
                };
            }
            "no_fog_of_war" | "nofog" => {
                self.no_fog_of_war = match value.to_ascii_lowercase().as_str() {
                    "1" | "true" | "on" | "yes" => true,
                    "0" | "false" | "off" | "no" => false,
                    _ => return Err("expected on/off or 1/0".into()),
                };
            }
            "fog" | "fog_of_war" | "los" => {
                self.no_fog_of_war = match value.to_ascii_lowercase().as_str() {
                    "1" | "true" | "on" | "yes" => false,
                    "0" | "false" | "off" | "no" => true,
                    _ => return Err("expected on/off or 1/0".into()),
                };
            }
            _ => return Err(format!("unknown rate key '{key}'")),
        }
        self.clamp_all();
        Ok(())
    }
}

/// Read a null-terminated ASCII/Latin-1 string from a fixed buffer.
pub fn read_cstr(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    buf[..end].iter().map(|&b| b as char).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_rates_defaults_match_spec() {
        let r = WorldRates::default();
        assert_eq!(r.exp_multiplier, 1);
        assert_eq!(r.gold_multiplier, 1);
        assert_eq!(r.military_multiplier, 1);
        assert_eq!(r.player_speed_bonus, 0);
        assert_eq!(r.skill_max, 500);
        assert!(r.auto_vip);
        assert!(r.no_fog_of_war);
    }

    #[test]
    fn world_rates_set_field_and_clamping() {
        let mut r = WorldRates::default();
        r.set_field("exp", "5000").unwrap();
        assert_eq!(r.exp_multiplier, 1000);
        r.set_field("gold", "0").unwrap();
        assert_eq!(r.gold_multiplier, 1);
        r.set_field("auto_vip", "off").unwrap();
        assert!(!r.auto_vip);
        r.set_field("skill_max", "750").unwrap();
        assert_eq!(r.skill_max, 750);
        r.set_field("fog", "on").unwrap();
        assert!(!r.no_fog_of_war);
        r.set_field("fog", "off").unwrap();
        assert!(r.no_fog_of_war);
        r.set_field("no_fog_of_war", "0").unwrap();
        assert!(!r.no_fog_of_war);
        r.set_field("no_fog_of_war", "1").unwrap();
        assert!(r.no_fog_of_war);
        assert!(r.set_field("nope", "1").is_err());
    }

    #[test]
    fn dir_from_delta_matches_astonia_constants() {
        assert_eq!(dir_from_delta(1, 0), DX_RIGHT);
        assert_eq!(dir_from_delta(1, 1), DX_RIGHTDOWN);
        assert_eq!(dir_from_delta(0, 1), DX_DOWN);
        assert_eq!(dir_from_delta(-1, 1), DX_LEFTDOWN);
        assert_eq!(dir_from_delta(-1, 0), DX_LEFT);
        assert_eq!(dir_from_delta(-1, -1), DX_LEFTUP);
        assert_eq!(dir_from_delta(0, -1), DX_UP);
        assert_eq!(dir_from_delta(1, -1), DX_RIGHTUP);
        assert_eq!(dir_from_delta(0, 0), DX_DOWN);
    }

    #[test]
    fn exp2level_and_skill_raise_cost_match_c_server() {
        assert_eq!(exp2level(0), 1);
        assert_eq!(exp2level(1), 1);
        assert_eq!(exp2level(16), 2);
        assert_eq!(exp2level(81), 3);
        assert_eq!(exp2level(10_000), 10);
        assert_eq!(exp2level(306_800), 23);

        // V_ATTACK (cost=1, start=1) at cur=1 -> nr = 1-1+1+5 = 6 -> 216/10 = 21
        assert_eq!(skill_raise_cost(V_ATTACK, 1, false), 21);
        // Seyan: 216*4/30 = 28
        assert_eq!(skill_raise_cost(V_ATTACK, 1, true), 28);
        // V_HP (cost=3, start=10) at cur=10 -> nr = 6 -> 216*3/10 = 64
        assert_eq!(skill_raise_cost(V_HP, 10, false), 64);
        // Non-raisable V_ARMOR returns u32::MAX
        assert_eq!(skill_raise_cost(V_ARMOR, 1, false), u32::MAX);
    }

    #[test]
    fn worn_slot_flag_mapping() {
        assert_eq!(worn_slot_flag(WN_NECK), IF_WNNECK);
        assert_eq!(worn_slot_flag(WN_RHAND), IF_WNRHAND);
        assert_eq!(worn_slot_flag(WN_LHAND), IF_WNLHAND);
        assert_eq!(worn_slot_flag(WN_BODY), IF_WNBODY);
        assert_eq!(worn_slot_flag(WN_LRING), IF_WNLRING);
        assert_eq!(worn_slot_flag(30), 0);
    }

    #[test]
    fn phase3_constants_and_pack_cquest() {
        assert_eq!(QUESTLOG_PKT_LEN, 137);
        assert_eq!(COMPANION_PKT_LEN, 20);
        assert_eq!(TELEPORT_PKT_LEN, 13);
        assert_eq!(MAXDEPOT, 80);
        assert_eq!(PROF_PKT_LEN, 21);
        assert_eq!(pack_cquest(0, QF_OPEN), 0x40);
        assert_eq!(pack_cquest(1, QF_DONE), 0x81);
        assert_eq!(pack_cquest(0xFF, 0xFF), 0xFF);
        assert_eq!(find_prof_by_name("athlete").map(|p| p.id), Some(P_ATHLETE));
        assert_eq!(find_prof_by_name("Herbalist").map(|p| p.max_level), Some(30));
        assert!(find_prof_by_name("nope").is_none());
        assert_eq!(TICKS, 60);
        assert_eq!(SV_TICKRATE, 54);
        assert_eq!(SV_EQUIP, 55);
        assert_eq!(ticks_from_legacy(24), 60);
        assert_eq!(ticks_from_legacy(6), 15);
        assert_eq!(ticks_from_legacy(0), 0);
        assert_eq!(classify_hand_equip(0, 0, false), EQUIP_NONE);
        assert_eq!(classify_hand_equip(IF_DAGGER, 10170, false), EQUIP_DAGGER);
        assert_eq!(classify_hand_equip(IF_SWORD, 10200, false), EQUIP_SWORD);
        assert_eq!(classify_hand_equip(IF_TWOHAND, 10280, false), EQUIP_TWOHAND);
        assert_eq!(classify_hand_equip(IF_STAFF, 10250, false), EQUIP_STAFF);
        assert_eq!(classify_hand_equip(0, 50022, true), EQUIP_TORCH_LIT);
        assert_eq!(classify_hand_equip(0, 50023, true), EQUIP_TORCH_UNLIT);
        assert_eq!(classify_hand_equip(0, 59798, true), EQUIP_TORCH_GREEN);
        assert_eq!(classify_hand_equip(0, 59800, true), EQUIP_TORCH_BLUE);
    }
}
