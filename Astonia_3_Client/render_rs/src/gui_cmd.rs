//! Chat command line input, history, `/set` keybinds, `#*` debug commands, and `/tell` recall.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use std::ffi::{c_char, c_void, CStr};
use std::ptr;

use crate::dd_text::{dd_char_len, dd_drawtext_char, dd_shaded_rect};
use crate::gui_math::strcasestr;
use crate::gui_panels::CKeyTab;
use crate::gui_popups::{show_color, show_color_c, show_cur};
use crate::protocol::cmd_text;
use crate::sv_map::CMap;

const DIST: usize = 36;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;
const MAP_CELLS: usize = MAPDX * MAPDY;

const MAXCMDLINE: usize = 199;
const MAXHIST: usize = 20;
const MEM_TEMP: i32 = 2;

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

#[no_mangle]
pub static mut cmdline: [u8; MAXCMDLINE + 1] = [0u8; MAXCMDLINE + 1];
#[no_mangle]
pub static mut rem_buf: [[u8; 256]; 10] = [[0u8; 256]; 10];
#[no_mangle]
pub static mut rem_in: i32 = 0;
#[no_mangle]
pub static mut rem_out: i32 = 0;

static mut HISTORY: [*mut c_char; MAXHIST] = [ptr::null_mut(); MAXHIST];
static mut CMDCURSOR: usize = 0;
static mut CMDDISPLAY: usize = 0;
static mut HISTPOS: i32 = -1;

extern "C" {
    static map: [CMap; MAP_CELLS];
    static mut keytab: [CKeyTab; 30];
    static mut user_keys: [u8; 10];
    static mut playersprite_override: i32;
    static dd_usealpha: i32;
    static dd_gamma: i32;
    static dd_lighteffect: i32;
    static lightquality: i32;
    static gfx_force_png: i32;
    static gfx_force_dh: i32;
    static password: [u8; 80];
    static rgb2scr: *const u16;
    static editor: i32;

    fn exec_gen(gen: i32, a: i32, c: *mut c_char) -> i32;
    fn save_options();
    fn editor_tinproc(t: i32, buf: *mut c_char);
    fn xfree(ptr: *mut c_void);
    fn xstrdup(s: *const c_char, typ: i32) -> *mut c_char;
}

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

#[no_mangle]
pub extern "C" fn update_user_keys() {
    unsafe {
        let kt = &mut *(&raw mut keytab);
        let uk = &*(&raw const user_keys);
        for n in 0..10 {
            let k = uk[n] as i32;
            kt[n].userdef = k;
            kt[n + 10].userdef = k;
            kt[n + 20].userdef = k;
        }
    }
}

#[no_mangle]
pub extern "C" fn client_cmd(buf: *mut c_char) -> i32 {
    if buf.is_null() {
        return 0;
    }
    unsafe {
        let p = buf as *const u8;
        if starts_with(p, b"#ps") {
            playersprite_override = atoi_bytes(p.add(3));
            return 1;
        }
        if starts_with(p, b"#ua ") {
            exec_gen(GEN_SET_ALPHA, atoi_bytes(p.add(4)), ptr::null_mut());
            crate::log_addline!("alpha={}", dd_usealpha);
            return 1;
        }
        if starts_with(p, b"#lq") {
            exec_gen(GEN_SET_LIGHTQUALITY, (lightquality + 1) % 4, ptr::null_mut());
            crate::log_addline!("lightquality={}", lightquality);
            return 1;
        }
        if starts_with(p, b"#gamma ") {
            exec_gen(GEN_SET_GAMMA, atoi_bytes(p.add(7)), ptr::null_mut());
            crate::log_addline!("using gamma {}", dd_gamma);
            return 1;
        }
        if starts_with(p, b"#light ") {
            exec_gen(GEN_SET_LIGHTEFFECT, atoi_bytes(p.add(7)), ptr::null_mut());
            crate::log_addline!("using light {}", dd_lighteffect);
            return 1;
        }
        if starts_with(p, b"#png") {
            exec_gen(GEN_FORCE_PNG, gfx_force_png ^ 1, ptr::null_mut());
            crate::log_addline!("png={}", gfx_force_png);
            return 1;
        }
        if starts_with(p, b"#dh") {
            exec_gen(GEN_FORCE_DH, gfx_force_dh ^ 1, ptr::null_mut());
            crate::log_addline!("dh={}", gfx_force_dh);
            return 1;
        }
        if starts_with(p, b"#col1")
            || starts_with(p, b"#col2")
            || starts_with(p, b"#col3")
            || starts_with(p, b"/col1")
            || starts_with(p, b"/col2")
            || starts_with(p, b"/col3")
        {
            show_color = 1;
            show_cur = 0;
            let rc = &(*(&raw const map))[MAPDX * MAPDY / 2].rc;
            let colors = &mut *(&raw mut show_color_c);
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
            (*(&raw mut user_keys))[what as usize] = key;
            update_user_keys();
            save_options();
            crate::log_addline!(
                "Set key {} for spell {}.",
                key as char,
                if what == 9 { 0 } else { what + 1 },
            );
            return 1;
        }
        if !strcasestr(buf, (*(&raw const password)).as_ptr() as *const c_char).is_null() {
            crate::log_addline!("\u{00b0}c3Sorry, but you are not allowed to say your password. No matter what you're promised, do not give your password to anyone! The only things which happened to players who did are: Loss of all items, lots of negative experience, bad karma and locked characters. If you really, really think you have to tell your password to someone, then I'm sure you'll find a way around this block.");
            return 1;
        }
        if editor != 0 {
            editor_tinproc(42, buf);
        }
        0
    }
}

#[no_mangle]
pub extern "C" fn cmd_remember(ptr: *mut c_char) {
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

        let rb = &mut *(&raw mut rem_buf);
        let cur = CStr::from_ptr(rb[rem_in as usize].as_ptr() as *const c_char).to_bytes();
        if cur != &tmp[..len] {
            rem_in = (rem_in + 1) % 10;
            let dst = &mut rb[rem_in as usize];
            dst[..len].copy_from_slice(&tmp[..len]);
            dst[len] = 0;
        }
        rem_out = rem_in;
    }
}

#[no_mangle]
pub extern "C" fn cmd_fetch(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        if rem_out != (rem_in + 1) % 10 {
            let src = &(*(&raw const rem_buf))[rem_out as usize];
            let len = CStr::from_ptr(src.as_ptr() as *const c_char).to_bytes().len();
            ptr::copy_nonoverlapping(src.as_ptr(), ptr as *mut u8, len);
            *(ptr as *mut u8).add(len) = 0;
        }
        rem_out = (rem_out + 9) % 10;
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

#[no_mangle]
pub extern "C" fn cmd_proc(key: i32) {
    unsafe {
        let cl = &mut *(&raw mut cmdline);
        let hist = &mut *(&raw mut HISTORY);
        match key {
            CMD_BACK => {
                if CMDCURSOR >= 1 {
                    cl.copy_within(CMDCURSOR..MAXCMDLINE, CMDCURSOR - 1);
                    cl[MAXCMDLINE - 1] = 0;
                    CMDCURSOR -= 1;
                }
            }
            CMD_DELETE => {
                if CMDCURSOR + 1 < MAXCMDLINE {
                    cl.copy_within((CMDCURSOR + 1)..MAXCMDLINE, CMDCURSOR);
                    cl[MAXCMDLINE - 1] = 0;
                }
            }
            CMD_LEFT => {
                if CMDCURSOR > 0 {
                    CMDCURSOR -= 1;
                }
            }
            CMD_RIGHT => {
                if CMDCURSOR < MAXCMDLINE - 1 {
                    if cl[CMDCURSOR] == 0 {
                        cl[CMDCURSOR] = b' ';
                    }
                    CMDCURSOR += 1;
                }
            }
            CMD_HOME => {
                CMDCURSOR = 0;
            }
            CMD_END => {
                CMDCURSOR = cmd_end_pos(cl);
            }
            CMD_UP => {
                if (HISTPOS as usize) < MAXHIST - 1 && !hist[(HISTPOS + 1) as usize].is_null() {
                    HISTPOS += 1;
                    cl.fill(0);
                    let src = CStr::from_ptr(hist[HISTPOS as usize]).to_bytes();
                    let n = src.len().min(MAXCMDLINE);
                    cl[..n].copy_from_slice(&src[..n]);
                    CMDCURSOR = cmd_end_pos(cl);
                }
            }
            CMD_DOWN => {
                if HISTPOS > 0 {
                    HISTPOS -= 1;
                    cl.fill(0);
                    let src = CStr::from_ptr(hist[HISTPOS as usize]).to_bytes();
                    let n = src.len().min(MAXCMDLINE);
                    cl[..n].copy_from_slice(&src[..n]);
                    CMDCURSOR = cmd_end_pos(cl);
                } else {
                    cl.fill(0);
                    CMDCURSOR = 0;
                    HISTPOS = -1;
                }
            }
            13 => {
                if client_cmd(cl.as_mut_ptr() as *mut c_char) == 0 && cl[0] != 0 {
                    cmd_text(cl.as_ptr() as *const c_char);
                }
                cmd_remember(cl.as_mut_ptr() as *mut c_char);
                if !hist[MAXHIST - 1].is_null() {
                    xfree(hist[MAXHIST - 1] as *mut c_void);
                }
                for i in (1..MAXHIST).rev() {
                    hist[i] = hist[i - 1];
                }
                hist[0] = xstrdup(cl.as_ptr() as *const c_char, MEM_TEMP);
                CMDCURSOR = 0;
                CMDDISPLAY = 0;
                HISTPOS = -1;
                cl.fill(0);
            }
            9 => {
                cl.fill(0);
                cmd_fetch(cl.as_mut_ptr() as *mut c_char);
                CMDCURSOR = cmd_end_pos(cl);
            }
            _ => {
                if (32..=127).contains(&key) && CMDCURSOR < MAXCMDLINE - 1 {
                    cl.copy_within(CMDCURSOR..(MAXCMDLINE - 1), CMDCURSOR + 1);
                    cl[CMDCURSOR] = key as u8;
                    CMDCURSOR += 1;
                }
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn cmd_add_text(mut buf: *mut c_char) {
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

#[no_mangle]
pub extern "C" fn display_cmd() {
    unsafe {
        let cl = &*(&raw const cmdline);
        if CMDCURSOR < CMDDISPLAY {
            CMDDISPLAY = 0;
        }
        let mut x = 0i32;
        let mut n = CMDCURSOR;
        while n > CMDDISPLAY {
            x += dd_char_len(cl[n] as c_char);
            if x > 625 - 230 - 4 {
                CMDDISPLAY = n;
                break;
            }
            n -= 1;
        }

        let white = *rgb2scr.add(irgb(31, 31, 31));
        x = 0;
        n = CMDDISPLAY;
        while n < MAXCMDLINE {
            let tmp = dd_drawtext_char(230 + x, 587, cl[n] as i32, white);
            if n == CMDCURSOR {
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

