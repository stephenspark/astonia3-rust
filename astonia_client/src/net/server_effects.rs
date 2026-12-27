//! Server-to-client character name & effect handlers (`sv_name`, `sv_ceffect`, `sv_ueffect`,
//! `svl_ceffect`, `find_ceffect`, `find_cn_ceffect`).
//! Direct ABI-compatible port of the player-name and effect section in `Astonia_3_Client/moac/client.c`.

use crate::net::WORLD;
use crate::net::protocol::is_char_ceffect;
use astonia_proto::MAXEF;

const MAXCHARS: usize = 2048;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CPlayer {
    pub name: [u8; 80],
    pub csprite: i32,
    pub level: i16,
    pub c1: u16,
    pub c2: u16,
    pub c3: u16,
    pub clan: u8,
    pub pk_status: u8,
    pub rhand_equip: u8,
    pub lhand_equip: u8,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CCeffectSlot {
    /// Raw storage matching `union ceffect` (largest member is `cef_edemonball` = 8 × i32 = 32 bytes).
    /// `[0]` = `nr`, `[1]` = `type`, `[2]` = `cn` (for `cef_flash` and char-attached effects).
    pub words: [i32; 8],
}

const _: () = assert!(std::mem::size_of::<CPlayer>() == 96);
const _: () = assert!(std::mem::size_of::<CCeffectSlot>() == 32);

#[inline]
fn read_u16(buf: &[u8], off: usize) -> Option<u16> {
    let b = buf.get(off..off + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

#[inline]
fn read_i32(buf: &[u8], off: usize) -> Option<i32> {
    let b = buf.get(off..off + 4)?;
    Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

#[inline]
fn ceffect_payload_words(effect_type: i32) -> Option<usize> {
    let ints = match effect_type {
        1 => 4,  // cef_shield
        2 => 7,  // cef_ball
        3 => 5,  // cef_strike
        4 => 7,  // cef_fireball
        5 => 3,  // cef_flash
        7 => 4,  // cef_explode
        8 => 4,  // cef_warcry
        9 => 6,  // cef_bless
        10 => 4, // cef_heal
        11 => 5, // cef_freeze
        12 => 4, // cef_burn
        13 => 3, // cef_mist
        14 => 6, // cef_potion
        15 => 3, // cef_earthrain
        16 => 2, // cef_earthmud
        17 => 8, // cef_edemonball
        18 => 6, // cef_curse
        19 => 3, // cef_cap
        20 => 3, // cef_lag
        21 => 3, // cef_pulse
        22 => 5, // cef_pulseback
        23 => 4, // cef_firering
        24 => 3, // cef_bubble
        _ => return None,
    };
    Some(ints)
}

pub fn sv_name(buf: &[u8]) -> Option<usize> {
    let len = *buf.get(12)? as usize;
    let total = 13usize.checked_add(len)?;
    let name_bytes = buf.get(13..total)?;
    let cn = read_u16(buf, 1)? as usize;
    if !(1..MAXCHARS).contains(&cn) {
        crate::log_addline!("illegal cn {} in sv_name", cn as i32);
    } else {
        let level = *buf.get(3)? as i16;
        let c1 = read_u16(buf, 4)?;
        let c2 = read_u16(buf, 6)?;
        let c3 = read_u16(buf, 8)?;
        let clan = *buf.get(10)?;
        let pk_status = *buf.get(11)?;
        WORLD.with_borrow_mut(|w| {
            let p = &mut w.player[cn];
            let copy_len = name_bytes.len().min(p.name.len() - 1);
            p.name[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
            p.name[copy_len] = 0;
            p.level = level;
            p.c1 = c1;
            p.c2 = c2;
            p.c3 = c3;
            p.clan = clan;
            p.pk_status = pk_status;
        });
    }
    Some(total)
}

pub fn find_cn_ceffect(cn: i32, mut skip: i32) -> i32 {
    WORLD.with_borrow(|w| {
        for n in 0..MAXEF {
            if w.ueffect[n] != 0
                && is_char_ceffect(w.ceffect[n].words[1]) != 0
                && w.ceffect[n].words[2] == cn
            {
                if skip != 0 {
                    skip -= 1;
                    continue;
                }
                return n as i32;
            }
        }
        -1
    })
}

pub fn sv_ceffect(buf: &[u8]) -> Option<usize> {
    let nr = *buf.get(1)? as usize;
    if nr >= MAXEF {
        crate::log_note!("sv_ceffect: invalid nr {nr}");
        return None;
    }
    let effect_type = read_i32(buf, 6)?; // offsetof(cef_generic, type) == 4, + 2 header = 6
    let words = match ceffect_payload_words(effect_type) {
        Some(w) => w,
        None => {
            crate::log_note!("unknown effect {}", effect_type);
            return None;
        }
    };
    let payload_len = words * std::mem::size_of::<i32>();
    let total = 2usize.checked_add(payload_len)?;
    let payload = buf.get(2..total)?;
    WORLD.with_borrow_mut(|w| {
        let slot = &mut w.ceffect[nr];
        slot.words = [0; 8];
        for (i, chunk) in payload.as_chunks::<4>().0.iter().enumerate().take(8) {
            slot.words[i] = i32::from_le_bytes(*chunk);
        }
    });
    Some(total)
}

pub fn sv_ueffect(buf: &[u8]) -> Option<usize> {
    let mask = buf.get(1..9)?;
    WORLD.with_borrow_mut(|w| {
        for (n, slot) in w.ueffect.iter_mut().enumerate() {
            let byte = mask[n / 8];
            let bit = 1u8 << (n & 7);
            *slot = if (byte & bit) != 0 { 1 } else { 0 };
        }
    });
    Some(9)
}

pub fn svl_ceffect(buf: &[u8]) -> Option<usize> {
    let nr = *buf.get(1)? as usize;
    if nr >= MAXEF {
        crate::log_note!("svl_ceffect: invalid nr {nr}");
        return None;
    }
    let effect_type = read_i32(buf, 6)?;
    let words = match ceffect_payload_words(effect_type) {
        Some(w) => w,
        None => {
            crate::log_note!("unknown effect {}", effect_type);
            return None;
        }
    };
    let total = 2usize.checked_add(words * std::mem::size_of::<i32>())?;
    if buf.len() < total {
        return None;
    }
    Some(total)
}
