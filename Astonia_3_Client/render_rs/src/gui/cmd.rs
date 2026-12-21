//! Chat command line input, history, `/set` keybinds, `#*` debug commands, and `/tell` recall.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use crate::display::cache::rgb2scr_at;
use crate::display::window::{DD_CFG};
use crate::sprite_loader::GFX_CFG;
use crate::gui::actions::{exec_gen};
use crate::gui::state::{keytab, GUI_CFG};
use crate::app::APP;
use crate::util::save_options;
use crate::net::{PLAYER_STATE, WORLD};
use std::ffi::{c_char, CStr};
use std::ptr;

use crate::display::text::{dd_char_len, dd_drawtext_char, dd_shaded_rect};
use crate::gui::math::strcasestr;
use crate::gui::popups::{POPUP_STATE};
use crate::net::protocol::cmd_text;

const DIST: usize = crate::net::server_map::DIST;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;

const MAXCMDLINE: usize = 199;
const MAXHIST: usize = 20;

const CMD_DELETE: i32 = 257;
const CMD_BACK: i32 = 258;
const CMD_LEFT: i32 = 259;
const CMD_RIGHT: i32 = 260;
const CMD_HOME: i32 = 261;
const CMD_END: i32 = 262;
const CMD_UP: i32 = 263;
const CMD_DOWN: i32 = 264;

const GEN_SET_ALPHA: i32 = 1;
const GEN_SET_GAMMA: i32 = 2;
const GEN_FORCE_PNG: i32 = 3;
const GEN_SET_LIGHTQUALITY: i32 = 4;
const GEN_SET_LIGHTEFFECT: i32 = 5;
const GEN_FORCE_DH: i32 = 6;

#[inline]
const fn irgb(r: i32, g: i32, b: i32) -> usize {
    (((r) << 10) | ((g) << 5) | (b)) as usize
}

/// Chat input line, command history, and reminder ring buffer.
pub struct CmdState {
    pub cmdline: [u8; MAXCMDLINE + 1],
    pub rem_buf: [[u8; 256]; 10],
    pub rem_in: i32,
    pub rem_out: i32,
    history: Vec<Vec<u8>>,
    cmdcursor: usize,
    cmddisplay: usize,
    histpos: i32,
}

impl CmdState {
    pub const fn new() -> Self {
        Self {
            cmdline: [0u8; MAXCMDLINE + 1],
            rem_buf: [[0u8; 256]; 10],
            rem_in: 0,
            rem_out: 0,
            history: Vec::new(),
            cmdcursor: 0,
            cmddisplay: 0,
            histpos: -1,
        }
    }
}

pub static mut CMD_STATE: CmdState = CmdState::new();


#[inline]
unsafe fn atoi_bytes(mut p: *const u8) -> i32 {
    while *p == b' ' || *p == b'\t' {
        p = p.add(1);
    }
    let neg = if *p == b'-' {
        p = p.add(1);
        true
    } else {
        if *p == b'+' {
            p = p.add(1);
        }
        false
    };
    let mut v = 0i32;
    while (*p).is_ascii_digit() {
        v = v.wrapping_mul(10).wrapping_add((*p - b'0') as i32);
        p = p.add(1);
    }
    if neg { -v } else { v }
}

#[inline]
unsafe fn starts_with(p: *const u8, prefix: &[u8]) -> bool {
    for (i, &b) in prefix.iter().enumerate() {
        if *p.add(i) != b {
            return false;
        }
    }
    true
}

pub fn update_user_keys() {
    unsafe {
        let kt = &mut *(&raw mut keytab);
        let uk = &*(&raw const APP.user_keys);
        for n in 0..10 {
            let k = uk[n] as i32;
            kt[n].userdef = k;
            kt[n + 10].userdef = k;
            kt[n + 20].userdef = k;
        }
    }
}

pub fn client_cmd(buf: *mut c_char) -> i32 {
    if buf.is_null() {
        return 0;
    }
    unsafe {
        let p = buf as *const u8;
        if starts_with(p, b"#ps") {
            GUI_CFG.playersprite_override = atoi_bytes(p.add(3));
            return 1;
        }
        if starts_with(p, b"#ua ") {
            exec_gen(GEN_SET_ALPHA, atoi_bytes(p.add(4)), ptr::null_mut());
            let v = DD_CFG.usealpha;
            crate::log_addline!("alpha={}", v);
            return 1;
        }
        if starts_with(p, b"#lq") {
            exec_gen(GEN_SET_LIGHTQUALITY, (GUI_CFG.lightquality + 1) % 4, ptr::null_mut());
            let v = GUI_CFG.lightquality;
            crate::log_addline!("GUI_CFG.lightquality={}", v);
            return 1;
        }
        if starts_with(p, b"#gamma ") {
            exec_gen(GEN_SET_GAMMA, atoi_bytes(p.add(7)), ptr::null_mut());
            let v = DD_CFG.gamma;
            crate::log_addline!("using gamma {}", v);
            return 1;
        }
        if starts_with(p, b"#light ") {
            exec_gen(GEN_SET_LIGHTEFFECT, atoi_bytes(p.add(7)), ptr::null_mut());
            let v = DD_CFG.lighteffect;
            crate::log_addline!("using light {}", v);
            return 1;
        }
        if starts_with(p, b"#png") {
            exec_gen(GEN_FORCE_PNG, GFX_CFG.force_png ^ 1, ptr::null_mut());
            let v = GFX_CFG.force_png;
            crate::log_addline!("png={}", v);
            return 1;
        }
        if starts_with(p, b"#dh") {
            exec_gen(GEN_FORCE_DH, GFX_CFG.force_dh ^ 1, ptr::null_mut());
            let v = GFX_CFG.force_dh;
            crate::log_addline!("dh={}", v);
            return 1;
        }
        if starts_with(p, b"#col1")
            || starts_with(p, b"#col2")
            || starts_with(p, b"#col3")
            || starts_with(p, b"/col1")
            || starts_with(p, b"/col2")
            || starts_with(p, b"/col3")
        {
            POPUP_STATE.show_color = 1;
            POPUP_STATE.show_cur = 0;
            let rc = &(*(&raw const WORLD.map))[MAPDX * MAPDY / 2].rc;
            let colors = &mut *(&raw mut POPUP_STATE.show_color_c);
            colors[0] = rc.c1 as i32;
            colors[1] = rc.c2 as i32;
            colors[2] = rc.c3 as i32;
            return 1;
        }
        if starts_with(p, b"#set ") || starts_with(p, b"/set ") {
            let mut ptr = p.add(5);
            while (*ptr).is_ascii_whitespace() {
                ptr = ptr.add(1);
            }
            let mut what = atoi_bytes(ptr);
            what = if what == 0 { 9 } else { what - 1 };
            while (*ptr).is_ascii_digit() {
                ptr = ptr.add(1);
            }
            while (*ptr).is_ascii_whitespace() {
                ptr = ptr.add(1);
            }
            let key = (*ptr).to_ascii_uppercase();
            if !(0..=9).contains(&what) {
                crate::log_addline!("Spell is out of bounds (must be between 0 and 9)");
                return 1;
            }
            if !key.is_ascii_uppercase() {
                crate::log_addline!("Key is out of bounds (must be between A and Z)");
                return 1;
            }
            (*(&raw mut APP.user_keys))[what as usize] = key;
            update_user_keys();
            save_options();
            crate::log_addline!(
                "Set key {} for spell {}.",
                key as char,
                if what == 9 { 0 } else { what + 1 },
            );
            return 1;
        }
        if !strcasestr(buf, (*(&raw const PLAYER_STATE.password)).as_ptr() as *const c_char).is_null() {
            crate::log_addline!("\u{00b0}c3Sorry, but you are not allowed to say your PLAYER_STATE.password. No matter what you're promised, do not give your PLAYER_STATE.password to anyone! The only things which happened to players who did are: Loss of all items, lots of negative VITALS.experience, bad karma and locked characters. If you really, really think you have to tell your PLAYER_STATE.password to someone, then I'm sure you'll find a way around this block.");
            return 1;
        }
        0
    }
}

pub fn cmd_remember(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let start = ptr as *const u8;
        let mut p = start;
        if *p != b'#' && *p != b'/' {
            return;
        }
        p = p.add(1);
        if *p != b't' && *p != b'T' {
            return;
        }
        p = p.add(1);
        if *p != b' ' {
            if *p != b'e' && *p != b'E' {
                return;
            }
            p = p.add(1);
            if *p != b' ' {
                if *p != b'l' && *p != b'L' {
                    return;
                }
                p = p.add(1);
                if *p != b' ' {
                    if *p != b'l' && *p != b'L' {
                        return;
                    }
                    p = p.add(1);
                    if *p != b' ' {
                        return;
                    }
                }
            }
        }
        while (*p).is_ascii_whitespace() {
            p = p.add(1);
        }
        while *p != 0 && !(*p).is_ascii_whitespace() {
            p = p.add(1);
        }
        let mut tmp = [0u8; 256];
        let mut len = (p.offset_from(start) as usize + 1).min(255);
        for i in 0..len {
            let b = *start.add(i);
            tmp[i] = b;
            if b == 0 {
                len = i;
                break;
            }
        }
        tmp[len] = 0;

        let rb = &mut *(&raw mut CMD_STATE.rem_buf);
        let cur = CStr::from_ptr(rb[CMD_STATE.rem_in as usize].as_ptr() as *const c_char).to_bytes();
        if cur != &tmp[..len] {
            CMD_STATE.rem_in = (CMD_STATE.rem_in + 1) % 10;
            let dst = &mut rb[CMD_STATE.rem_in as usize];
            dst[..len].copy_from_slice(&tmp[..len]);
            dst[len] = 0;
        }
        CMD_STATE.rem_out = CMD_STATE.rem_in;
    }
}

pub fn cmd_fetch(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        if CMD_STATE.rem_out != (CMD_STATE.rem_in + 1) % 10 {
            let src = &(*(&raw const CMD_STATE.rem_buf))[CMD_STATE.rem_out as usize];
            let len = CStr::from_ptr(src.as_ptr() as *const c_char).to_bytes().len();
            ptr::copy_nonoverlapping(src.as_ptr(), ptr as *mut u8, len);
            *(ptr as *mut u8).add(len) = 0;
        }
        CMD_STATE.rem_out = (CMD_STATE.rem_out + 9) % 10;
    }
}

#[inline]
unsafe fn cmd_end_pos(cl: &[u8; MAXCMDLINE + 1]) -> usize {
    let mut i = MAXCMDLINE as isize - 2;
    while i >= 0 {
        if cl[i as usize] != 0 {
            return (i + 1) as usize;
        }
        i -= 1;
    }
    0
}

pub fn cmd_proc(key: i32) {
    unsafe {
        let cl = &mut *(&raw mut CMD_STATE.cmdline);
        let hist = &mut *(&raw mut CMD_STATE.history);
        match key {
            CMD_BACK => {
                if CMD_STATE.cmdcursor >= 1 {
                    cl.copy_within(CMD_STATE.cmdcursor..MAXCMDLINE, CMD_STATE.cmdcursor - 1);
                    cl[MAXCMDLINE - 1] = 0;
                    CMD_STATE.cmdcursor -= 1;
                }
            }
            CMD_DELETE => {
                if CMD_STATE.cmdcursor + 1 < MAXCMDLINE {
                    cl.copy_within((CMD_STATE.cmdcursor + 1)..MAXCMDLINE, CMD_STATE.cmdcursor);
                    cl[MAXCMDLINE - 1] = 0;
                }
            }
            CMD_LEFT => {
                if CMD_STATE.cmdcursor > 0 {
                    CMD_STATE.cmdcursor -= 1;
                }
            }
            CMD_RIGHT => {
                if CMD_STATE.cmdcursor < MAXCMDLINE - 1 {
                    if cl[CMD_STATE.cmdcursor] == 0 {
                        cl[CMD_STATE.cmdcursor] = b' ';
                    }
                    CMD_STATE.cmdcursor += 1;
                }
            }
            CMD_HOME => {
                CMD_STATE.cmdcursor = 0;
            }
            CMD_END => {
                CMD_STATE.cmdcursor = cmd_end_pos(cl);
            }
            CMD_UP => {
                if (CMD_STATE.histpos + 1) >= 0 && ((CMD_STATE.histpos + 1) as usize) < hist.len() {
                    CMD_STATE.histpos += 1;
                    cl.fill(0);
                    let src = &hist[CMD_STATE.histpos as usize];
                    let n = src.len().min(MAXCMDLINE);
                    cl[..n].copy_from_slice(&src[..n]);
                    CMD_STATE.cmdcursor = cmd_end_pos(cl);
                }
            }
            CMD_DOWN => {
                if CMD_STATE.histpos > 0 && ((CMD_STATE.histpos - 1) as usize) < hist.len() {
                    CMD_STATE.histpos -= 1;
                    cl.fill(0);
                    let src = &hist[CMD_STATE.histpos as usize];
                    let n = src.len().min(MAXCMDLINE);
                    cl[..n].copy_from_slice(&src[..n]);
                    CMD_STATE.cmdcursor = cmd_end_pos(cl);
                } else {
                    cl.fill(0);
                    CMD_STATE.cmdcursor = 0;
                    CMD_STATE.histpos = -1;
                }
            }
            13 => {
                if client_cmd(cl.as_mut_ptr() as *mut c_char) == 0 && cl[0] != 0 {
                    cmd_text(cl.as_ptr() as *const c_char);
                }
                cmd_remember(cl.as_mut_ptr() as *mut c_char);
                let end = cmd_end_pos(cl);
                hist.insert(0, cl[..end].to_vec());
                if hist.len() > MAXHIST {
                    hist.truncate(MAXHIST);
                }
                CMD_STATE.cmdcursor = 0;
                CMD_STATE.cmddisplay = 0;
                CMD_STATE.histpos = -1;
                cl.fill(0);
            }
            9 => {
                cl.fill(0);
                cmd_fetch(cl.as_mut_ptr() as *mut c_char);
                CMD_STATE.cmdcursor = cmd_end_pos(cl);
            }
            _ => {
                if (32..=127).contains(&key) && CMD_STATE.cmdcursor < MAXCMDLINE - 1 {
                    cl.copy_within(CMD_STATE.cmdcursor..(MAXCMDLINE - 1), CMD_STATE.cmdcursor + 1);
                    cl[CMD_STATE.cmdcursor] = key as u8;
                    CMD_STATE.cmdcursor += 1;
                }
            }
        }
    }
}

pub fn cmd_add_text(mut buf: *mut c_char) {
    if buf.is_null() {
        return;
    }
    unsafe {
        while *buf != 0 {
            cmd_proc(*buf as i32);
            buf = buf.add(1);
        }
    }
}

pub fn display_cmd() {
    unsafe {
        let cl = &*(&raw const CMD_STATE.cmdline);
        if CMD_STATE.cmdcursor < CMD_STATE.cmddisplay {
            CMD_STATE.cmddisplay = 0;
        }
        let mut x = 0i32;
        let mut n = CMD_STATE.cmdcursor;
        while n > CMD_STATE.cmddisplay {
            x += dd_char_len(cl[n] as c_char);
            if x > 625 - 230 - 4 {
                CMD_STATE.cmddisplay = n;
                break;
            }
            n -= 1;
        }

        let white = rgb2scr_at(irgb(31, 31, 31));
        x = 0;
        n = CMD_STATE.cmddisplay;
        while n < MAXCMDLINE {
            let tmp = dd_drawtext_char(230 + x, 587, cl[n] as i32, white);
            if n == CMD_STATE.cmdcursor {
                if cl[n] != 0 {
                    dd_shaded_rect(230 + x - 1, 587, 230 + x + tmp + 1, 587 + 9);
                } else {
                    dd_shaded_rect(230 + x, 587, 230 + x + 4, 587 + 9);
                }
            }
            x += tmp;
            if x > 625 - 230 {
                break;
            }
            n += 1;
        }
    }
}


#[cfg(test)]
#[path = "cmd_tests.rs"]
mod tests;
