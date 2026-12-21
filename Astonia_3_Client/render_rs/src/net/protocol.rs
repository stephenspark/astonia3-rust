//! Client-to-server protocol packet builders (`cmd_*`) and level/XP math.
//! Direct ABI-compatible port of the command builders in `Astonia_3_Client/moac/client.c`.

use crate::net::{NET, SYNC};
use std::ffi::{c_char, c_void, CString};

// Client -> Server opcodes (must match `Astonia_3_Client/moac/client.h`)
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

const MAX_OUTBUF: usize = 0xFFFFF;


pub fn client_send(buf: *const c_void, len: i32) {
    if buf.is_null() || len <= 0 {
        return;
    }
    unsafe {
        let used = NET.outused.max(0) as usize;
        let n = len as usize;
        if n > MAX_OUTBUF.saturating_sub(used) {
            return;
        }
        let dst = (&raw mut NET.outbuf as *mut u8).add(used);
        std::ptr::copy_nonoverlapping(buf as *const u8, dst, n);
        NET.outused = (used + n) as i32;
    }
}

#[inline]
fn send(bytes: &[u8]) {
    client_send(bytes.as_ptr() as *const c_void, bytes.len() as i32);
}

#[inline]
fn send_op(op: u8) {
    send(&[op]);
}

#[inline]
fn send_u8(op: u8, v: i32) {
    send(&[op, v as u8]);
}

#[inline]
fn send_u16(op: u8, v: i32) {
    let b = (v as u16).to_le_bytes();
    send(&[op, b[0], b[1]]);
}

#[inline]
fn send_xy(op: u8, x: i32, y: i32) {
    let xb = (x as u16).to_le_bytes();
    let yb = (y as u16).to_le_bytes();
    send(&[op, xb[0], xb[1], yb[0], yb[1]]);
}

#[inline]
fn send_u32(op: u8, v: u32) {
    let b = v.to_le_bytes();
    send(&[op, b[0], b[1], b[2], b[3]]);
}

pub fn cmd_move(x: i32, y: i32) {
    send_xy(CL_MOVE, x, y);
}

pub fn cmd_swap(with: i32) {
    send_u8(CL_SWAP, with);
}

pub fn cmd_fastsell(with: i32) {
    send_u8(CL_FASTSELL, with);
}

pub fn cmd_use_inv(with: i32) {
    send_u8(CL_USE_INV, with);
}

pub fn cmd_take(x: i32, y: i32) {
    send_xy(CL_TAKE, x, y);
}

pub fn cmd_look_map(x: i32, y: i32) {
    send_xy(CL_LOOK_MAP, x, y);
}

pub fn cmd_look_item(x: i32, y: i32) {
    send_xy(CL_LOOK_ITEM, x, y);
}

pub fn cmd_look_inv(pos: i32) {
    send_u8(CL_LOOK_INV, pos);
}

pub fn cmd_look_char(cn: i32) {
    send_u16(CL_LOOK_CHAR, cn);
}

pub fn cmd_use(x: i32, y: i32) {
    send_xy(CL_USE, x, y);
}

pub fn cmd_drop(x: i32, y: i32) {
    send_xy(CL_DROP, x, y);
}

pub fn cmd_speed(mode: i32) {
    send_u8(CL_SPEED, mode);
}

pub fn cmd_combat(mode: i32) {
    send_u8(CL_FIGHTMODE, mode);
}

pub fn cmd_teleport(nr: i32) {
    if nr > 100 {
        unsafe { SYNC.newmirror = nr - 100 };
        return;
    }
    let mirror = unsafe { SYNC.newmirror } as u8;
    send(&[CL_TELEPORT, nr as u8, mirror]);
}

pub fn cmd_stop() {
    send_op(CL_STOP);
}

pub fn cmd_kill(cn: i32) {
    send_u16(CL_KILL, cn);
}

pub fn cmd_give(cn: i32) {
    send_u16(CL_GIVE, cn);
}

pub fn cmd_some_spell(spell: i32, x: i32, y: i32, chr: i32) {
    let sp = spell as u8;
    match sp {
        CL_BLESS | CL_HEAL => send_u16(sp, chr),
        CL_FIREBALL | CL_BALL => {
            if x != 0 {
                send_xy(sp, x, y);
            } else {
                send_xy(sp, 0, chr);
            }
        }
        CL_MAGICSHIELD | CL_FLASH | CL_WARCRY | CL_FREEZE | CL_PULSE => send_op(sp),
        _ => {
            if let Ok(msg) = CString::new(format!("WARNING: unknown spell {}\n", spell)) {
                crate::log::addline_str(&msg.to_string_lossy());
            }
        }
    }
}

pub fn cmd_raise(vn: i32) {
    send_u16(CL_RAISE, vn);
}

pub fn cmd_take_gold(vn: i32) {
    send_u32(CL_TAKE_GOLD, vn as u32);
}

pub fn cmd_drop_gold() {
    send_op(CL_DROP_GOLD);
}

pub fn cmd_junk_item() {
    send_op(CL_JUNK_ITEM);
}

unsafe fn send_text_packet(op: u8, text: *const c_char, stop_at_deg: bool) {
    if text.is_null() {
        return;
    }
    let mut buf = [0u8; 257];
    buf[0] = op;
    let mut len = 0usize;
    while len < 254 {
        let b = *text.add(len) as u8;
        if b == 0 || (stop_at_deg && b == 0xB0) {
            break;
        }
        buf[2 + len] = b;
        len += 1;
    }
    buf[2 + len] = 0;
    buf[1] = (len + 1) as u8;
    send(&buf[..len + 3]);
}

pub fn cmd_text(text: *const c_char) {
    unsafe { send_text_packet(CL_TEXT, text, true) };
}

pub fn cmd_con(pos: i32) {
    send_u8(CL_CONTAINER, pos);
}

pub fn cmd_con_fast(pos: i32) {
    send_u8(CL_CONTAINER_FAST, pos);
}

pub fn cmd_look_con(pos: i32) {
    send_u8(CL_LOOK_CONTAINER, pos);
}

pub fn cmd_getquestlog() {
    send_op(CL_GETQUESTLOG);
}

pub fn cmd_reopen_quest(nr: i32) {
    send_u8(CL_REOPENQUEST, nr);
}

pub fn cl_ticker() {
    let t = unsafe { SYNC.tick } as u32;
    send_u32(CL_TICKER, t);
}

pub fn cl_client_info(ci: *const c_void) {
    if ci.is_null() {
        return;
    }
    const CLIENT_INFO_SIZE: usize = 152;
    let mut buf = [0u8; 1 + CLIENT_INFO_SIZE];
    buf[0] = CL_CLIENTINFO;
    unsafe {
        std::ptr::copy_nonoverlapping(ci as *const u8, buf.as_mut_ptr().add(1), CLIENT_INFO_SIZE);
    }
    send(&buf);
}

/// X exp yields level Y.
pub fn exp2level(val: i32) -> i32 {
    if val < 1 {
        return 1;
    }
    ((val as f64).sqrt().sqrt() as i32).max(1)
}

/// To reach level X you need Y exp.
pub fn level2exp(level: i32) -> i32 {
    (level as f64).powi(4) as i32
}

const MAXPASSWORD: usize = 16;

/// XOR-obfuscates/deobfuscates the login password using the character name.
pub fn decrypt(name: *const c_char, password: *mut c_char) {
    if name.is_null() || password.is_null() {
        return;
    }
    const SECRET: [[u8; MAXPASSWORD]; 4] = [
        *b"\x00cgf\x00de8etzdf\x00dx",
        *b"jrfa\x00v7d\x00drt\x00edm",
        *b"t6zh\x00dlr\x00fu4dms\x00",
        *b"jkdm\x00u7z5g\x00j77\x00g",
    ];
    unsafe {
        let idx = ((*name.add(1) as u8) % 4) as usize;
        for i in 0..MAXPASSWORD {
            let p = *password.add(i) as u8;
            let k = SECRET[idx][i] ^ (*name.add(i % 3) as u8);
            *password.add(i) = (p ^ k) as c_char;
        }
    }
}

pub fn is_char_ceffect(effect_type: i32) -> i32 {
    match effect_type {
        1 | 3 | 5 | 8 | 9 | 10 | 11 | 12 | 14 | 22 | 23 => 1,
        _ => 0,
    }
}

pub fn svl_ping(buf: *const u8) -> i32 {
    if !buf.is_null() {
        let t = unsafe { u32::from_le_bytes([*buf.add(1), *buf.add(2), *buf.add(3), *buf.add(4)]) };
        let diff = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount() }
            .wrapping_sub(t) as i32;
        if let Ok(msg) = CString::new(format!("RTT1: {:.2}ms", diff as f64 / 1000.0)) {
            crate::log::addline_str(&msg.to_string_lossy());
        }
    }
    5
}

pub fn sv_ping(buf: *const u8) -> i32 {
    if !buf.is_null() {
        let t = unsafe { u32::from_le_bytes([*buf.add(1), *buf.add(2), *buf.add(3), *buf.add(4)]) };
        let diff = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount() }
            .wrapping_sub(t) as i32;
        if let Ok(msg) = CString::new(format!("RTT2: {:.2}ms", diff as f64 / 1000.0)) {
            crate::log::addline_str(&msg.to_string_lossy());
        }
    }
    5
}

pub fn svl_text(buf: *const u8) -> i32 {
    if buf.is_null() {
        return 3;
    }
    let len = unsafe { u16::from_le_bytes([*buf.add(1), *buf.add(2)]) };
    len as i32 + 3
}

pub fn svl_conname(buf: *const u8) -> i32 {
    if buf.is_null() {
        return 2;
    }
    unsafe { *buf.add(1) as i32 + 2 }
}

pub fn svl_exit(buf: *const u8) -> i32 {
    if buf.is_null() {
        return 2;
    }
    unsafe { *buf.add(1) as i32 + 2 }
}

pub fn svl_name(buf: *const u8) -> i32 {
    if buf.is_null() {
        return 13;
    }
    unsafe { *buf.add(12) as i32 + 13 }
}

#[cfg(test)]
#[path = "protocol_tests.rs"]
mod tests;
