//! Shared Astonia 3 wire-protocol constants, opcodes, password codec, and WorldRates.

use serde::{Deserialize, Serialize};

/// View radius in tiles (121x121 viewport). Must match server & client.
pub const DIST: usize = 60;
pub const MAPDX: usize = DIST * 2 + 1;
pub const MAPDY: usize = DIST * 2 + 1;
pub const MAP_CELLS: usize = MAPDX * MAPDY;

/// Simulation ticks per second.
pub const TICKS: u32 = 24;

pub const DEFAULT_PORT: u16 = 5556;
pub const MAX_USERNAME: usize = 40;
pub const MAX_PASSWORD: usize = 16;

// Native Account Creation / Deletion magic (client <-> server)
pub const ACCT_REQ_MAGIC: [u8; 2] = [0xA3, 0x01];
pub const ACCT_RESP_MAGIC: [u8; 2] = [0xA3, 0xAC];
pub const ACCT_OP_CREATE: u8 = 1;
pub const ACCT_OP_DELETE: u8 = 2;
pub const CREATE_PKT_LEN: usize = 140;
pub const DELETE_PKT_LEN: usize = 60;

// Client -> Server opcodes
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
pub const CL_TELEPORT: u8 = 37;
pub const CL_PULSE: u8 = 38;
pub const CL_GETQUESTLOG: u8 = 40;
pub const CL_REOPENQUEST: u8 = 41;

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

// SV_MAP header bits
pub const SV_MAPTHIS: u8 = 0;
pub const SV_MAPNEXT: u8 = 16;
pub const SV_MAPOFF: u8 = 32;
pub const SV_MAPPOS: u8 = 16 + 32;
pub const SV_MAP01: u8 = 64;
pub const SV_MAP10: u8 = 128;
pub const SV_MAP11: u8 = 64 + 128;

// Map flags (subset used for movement & sight)
pub const MF_MOVEBLOCK: u32 = 1 << 0;
pub const MF_SIGHTBLOCK: u32 = 1 << 1;
pub const MF_INDOORS: u32 = 1 << 2;
pub const MF_RESTAREA: u32 = 1 << 3;
pub const MF_SOUNDBLOCK: u32 = 1 << 4;
pub const MF_SHOUTBLOCK: u32 = 1 << 5;
pub const MF_PEACE: u32 = 1 << 11;
pub const MF_NEUTRAL: u32 = 1 << 12;

/// Server gameplay rates. Multipliers & speed bonus default to vanilla;
/// `skill_max` (500) and `auto_vip` (true) retain their quality-of-life defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldRates {
    pub exp_multiplier: u32,
    pub gold_multiplier: u32,
    pub military_multiplier: u32,
    pub player_speed_bonus: u32,
    pub skill_max: u32,
    pub auto_vip: bool,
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
                self.exp_multiplier = value.parse::<u32>().map_err(|_| "expected integer 1..=1000")?;
            }
            "gold" | "gold_multiplier" => {
                self.gold_multiplier = value.parse::<u32>().map_err(|_| "expected integer 1..=1000")?;
            }
            "military" | "mil" | "military_multiplier" => {
                self.military_multiplier = value.parse::<u32>().map_err(|_| "expected integer 1..=1000")?;
            }
            "speed" | "player_speed_bonus" => {
                self.player_speed_bonus = value.parse::<u32>().map_err(|_| "expected integer 0..=1000")?;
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
            _ => return Err(format!("unknown rate key '{key}'")),
        }
        self.clamp_all();
        Ok(())
    }
}

/// Reversible Astonia 3 login password XOR obfuscation (identical to client `decrypt`).
pub fn xor_password(name: &[u8; MAX_USERNAME], password: &mut [u8; MAX_PASSWORD]) {
    const SECRET: [[u8; MAX_PASSWORD]; 4] = [
        *b"\x00cgf\x00de8etzdf\x00dx",
        *b"jrfa\x00v7d\x00drt\x00edm",
        *b"t6zh\x00dlr\x00fu4dms\x00",
        *b"jkdm\x00u7z5g\x00j77\x00g",
    ];
    let idx = (name[1] % 4) as usize;
    for i in 0..MAX_PASSWORD {
        let k = SECRET[idx][i] ^ name[i % 3];
        password[i] ^= k;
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
    }

    #[test]
    fn xor_password_is_involution() {
        let mut name = [0u8; MAX_USERNAME];
        name[..6].copy_from_slice(b"QAMage");
        let mut pw = [0u8; MAX_PASSWORD];
        pw[..6].copy_from_slice(b"qamage");
        let orig = pw;
        xor_password(&name, &mut pw);
        assert_ne!(pw, orig);
        xor_password(&name, &mut pw);
        assert_eq!(pw, orig);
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
        assert!(r.set_field("nope", "1").is_err());
    }
}
