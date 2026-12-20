//! Server-to-client character name & effect handlers (`sv_name`, `sv_ceffect`, `sv_ueffect`,
//! `svl_ceffect`, `find_ceffect`, `find_cn_ceffect`).
//! Direct ABI-compatible port of the player-name and effect section in `Astonia_3_Client/moac/client.c`.


use crate::protocol::is_char_ceffect;

const MAXCHARS: usize = 2048;
const MAXEF: usize = 64;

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

extern "C" {
    static mut player: [CPlayer; MAXCHARS];
    static mut ceffect: [CCeffectSlot; MAXEF];
    static mut ueffect: [u8; MAXEF];

}

#[inline]
unsafe fn read_u16(buf: *const u8, off: usize) -> u16 {
    u16::from_le_bytes([*buf.add(off), *buf.add(off + 1)])
}

#[inline]
unsafe fn read_i32(buf: *const u8, off: usize) -> i32 {
    i32::from_le_bytes([
        *buf.add(off),
        *buf.add(off + 1),
        *buf.add(off + 2),
        *buf.add(off + 3),
    ])
}

#[inline]
fn ceffect_payload_len(effect_type: i32) -> Option<usize> {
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
    Some(ints * std::mem::size_of::<i32>())
}

#[no_mangle]
pub extern "C" fn sv_name(buf: *const u8) -> i32 {
    if buf.is_null() {
        return 13;
    }
    unsafe {
        let len = *buf.add(12) as usize;
        let cn = read_u16(buf, 1) as usize;
        if cn < 1 || cn >= MAXCHARS {
            crate::log_addline!("illegal cn {} in sv_name", cn as i32);
        } else {
            let p = &mut (*(&raw mut player))[cn];
            let copy_len = len.min(p.name.len() - 1);
            std::ptr::copy_nonoverlapping(buf.add(13), p.name.as_mut_ptr(), copy_len);
            p.name[copy_len] = 0;
            p.level = *buf.add(3) as i16;
            p.c1 = read_u16(buf, 4);
            p.c2 = read_u16(buf, 6);
            p.c3 = read_u16(buf, 8);
            p.clan = *buf.add(10);
            p.pk_status = *buf.add(11);
        }
        len as i32 + 13
    }
}

#[no_mangle]
pub extern "C" fn find_ceffect(fn_nr: i32) -> i32 {
    unsafe {
        let u = &*(&raw const ueffect);
        let c = &*(&raw const ceffect);
        for n in 0..MAXEF {
            if u[n] != 0 && c[n].words[0] == fn_nr {
                return n as i32;
            }
        }
        -1
    }
}

#[no_mangle]
pub extern "C" fn find_cn_ceffect(cn: i32, mut skip: i32) -> i32 {
    unsafe {
        let u = &*(&raw const ueffect);
        let c = &*(&raw const ceffect);
        for n in 0..MAXEF {
            if u[n] != 0 && is_char_ceffect(c[n].words[1]) != 0 && c[n].words[2] == cn {
                if skip != 0 {
                    skip -= 1;
                    continue;
                }
                return n as i32;
            }
        }
        -1
    }
}

#[no_mangle]
pub extern "C" fn sv_ceffect(buf: *const u8) -> i32 {
    if buf.is_null() {
        return 2;
    }
    unsafe {
        let nr = *buf.add(1) as usize;
        let effect_type = read_i32(buf, 6); // offsetof(cef_generic, type) == 4, + 2 header = 6
        let len = match ceffect_payload_len(effect_type) {
            Some(l) => l,
            None => {
                crate::log_note!("unknown effect {}", effect_type);
                0
            }
        };
        if nr >= MAXEF {
            eprintln!("sv_ceffect: invalid nr {}", nr);
            std::process::exit(-1);
        }
        let dst = (&raw mut ceffect as *mut CCeffectSlot).add(nr) as *mut u8;
        std::ptr::copy_nonoverlapping(buf.add(2), dst, len);
        len as i32 + 2
    }
}

#[no_mangle]
pub extern "C" fn sv_ueffect(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let u = &mut *(&raw mut ueffect);
        for n in 0..MAXEF {
            let byte = *buf.add(n / 8 + 1);
            let bit = 1u8 << (n & 7);
            u[n] = if (byte & bit) != 0 { 1 } else { 0 };
        }
    }
}

#[no_mangle]
pub extern "C" fn svl_ceffect(buf: *const u8) -> i32 {
    if buf.is_null() {
        return 2;
    }
    unsafe {
        let nr = *buf.add(1) as usize;
        let effect_type = read_i32(buf, 6);
        let len = match ceffect_payload_len(effect_type) {
            Some(l) => l,
            None => {
                crate::log_note!("unknown effect {}", effect_type);
                0
            }
        };
        if nr >= MAXEF {
            eprintln!("svl_ceffect: invalid nr {}", nr);
            std::process::exit(-1);
        }
        len as i32 + 2
    }
}
