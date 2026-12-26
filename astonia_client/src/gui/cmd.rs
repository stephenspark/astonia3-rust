//! Chat command line input, history, `/set` keybinds, `#*` debug commands, and `/tell` recall.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use crate::app::APP;
use crate::display::cache::rgb2scr_at;
use crate::display::window::dd_cfg;
use crate::gui::actions::exec_gen;
use crate::gui::state::{gui_cfg, with_gui_cfg, KEYTAB};
use crate::net::{player_state, WORLD};
use crate::sprite_loader::GFX_CFG;
use crate::util::save_options;
use std::ffi::{c_char, CStr};
use std::ptr;

use crate::display::text::{dd_char_len, dd_drawtext_char, dd_shaded_rect};
use crate::gui::math::strcasestr;
use crate::gui::popups::POPUP_STATE;
use crate::net::protocol::cmd_text;

const DIST: usize = crate::net::server_map::DIST;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;

const MAXCMDLINE: usize = 199;
const MAXHIST: usize = 20;

const CMD_RETURN: i32 = 256;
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
#[allow(dead_code)]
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

use std::cell::RefCell;

thread_local! {
    pub static CMD_STATE: RefCell<CmdState> = const { RefCell::new(CmdState::new()) };
}

/// Pre-fill the chat input line with a command prefix (e.g. `"/party invite "`) and focus chat.
pub fn prefill_chat_cmd(prefix: &str) {
    let bytes = prefix.as_bytes();
    let len = bytes.len().min(MAXCMDLINE);
    CMD_STATE.with_borrow_mut(|c| {
        c.cmdline.fill(0);
        c.cmdline[..len].copy_from_slice(&bytes[..len]);
        c.cmdcursor = len;
        c.cmddisplay = 0;
        c.histpos = -1;
    });
    crate::with_render_cfg(|cfg| cfg.chat_focused = 1);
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
    if neg {
        -v
    } else {
        v
    }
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
    KEYTAB.with_borrow_mut(|kt| {
        let uk = APP.with_borrow(|app| app.user_keys);
        for (n, &kv) in uk.iter().enumerate() {
            let k = kv as i32;
            kt[n].userdef = k;
            kt[n + 10].userdef = k;
            kt[n + 20].userdef = k;
        }
    });
}

pub fn client_cmd(buf: *mut c_char) -> i32 {
    if buf.is_null() {
        return 0;
    }
    unsafe {
        let p = buf as *const u8;
        if starts_with(p, b"#ps") {
            let v = atoi_bytes(p.add(3));
            with_gui_cfg(|c| c.playersprite_override = v);
            return 1;
        }
        if starts_with(p, b"#ua ") {
            exec_gen(GEN_SET_ALPHA, atoi_bytes(p.add(4)), ptr::null_mut());
            let v = dd_cfg().usealpha;
            crate::log_addline!("alpha={}", v);
            return 1;
        }
        if starts_with(p, b"#lq") {
            exec_gen(GEN_SET_LIGHTQUALITY, (gui_cfg().lightquality + 1) % 4, ptr::null_mut());
            let v = gui_cfg().lightquality;
            crate::log_addline!("lightquality={}", v);
            return 1;
        }
        if starts_with(p, b"#gamma ") {
            exec_gen(GEN_SET_GAMMA, atoi_bytes(p.add(7)), ptr::null_mut());
            let v = dd_cfg().gamma;
            crate::log_addline!("using gamma {}", v);
            return 1;
        }
        if starts_with(p, b"#light ") {
            exec_gen(GEN_SET_LIGHTEFFECT, atoi_bytes(p.add(7)), ptr::null_mut());
            let v = dd_cfg().lighteffect;
            crate::log_addline!("using light {}", v);
            return 1;
        }
        if starts_with(p, b"#png") {
            let cur = GFX_CFG.get().force_png;
            exec_gen(GEN_FORCE_PNG, cur ^ 1, ptr::null_mut());
            let v = GFX_CFG.get().force_png;
            crate::log_addline!("png={}", v);
            return 1;
        }
        if starts_with(p, b"#dh") {
            let cur = GFX_CFG.get().force_dh;
            exec_gen(GEN_FORCE_DH, cur ^ 1, ptr::null_mut());
            let v = GFX_CFG.get().force_dh;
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
            crate::hd_close_info_card();
            crate::hd_close_zone_map();
            POPUP_STATE.with_borrow_mut(|pop| {
                pop.teleporter = 0;
                pop.show_tutor = 0;
                pop.show_color = 1;
                pop.show_cur = 0;
                let rc = WORLD.with_borrow(|w| w.map[MAPDX * MAPDY / 2].rc);
                pop.show_color_c[0] = rc.c1 as i32;
                pop.show_color_c[1] = rc.c2 as i32;
                pop.show_color_c[2] = rc.c3 as i32;
            });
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
            APP.with_borrow_mut(|app| app.user_keys[what as usize] = key);
            update_user_keys();
            save_options();
            crate::log_addline!(
                "Set key {} for spell {}.",
                key as char,
                if what == 9 { 0 } else { what + 1 },
            );
            return 1;
        }
        if !strcasestr(buf, player_state().password.as_ptr() as *const c_char).is_null() {
            crate::display::text::dd_add_text_bytes(
                b"\xb0c3Sorry, but you are not allowed to say your password. No matter what you're promised, do not give your password to anyone! The only things which happened to players who did are: Loss of all items, lots of negative experience, bad karma and locked characters. If you really, really think you have to tell your password to someone, then I'm sure you'll find a way around this block.",
            );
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
        for (i, dst) in tmp.iter_mut().enumerate().take(len) {
            let b = *start.add(i);
            *dst = b;
            if b == 0 {
                len = i;
                break;
            }
        }
        tmp[len] = 0;

        CMD_STATE.with_borrow_mut(|st| {
            let rb = &mut st.rem_buf;
            let cur = CStr::from_ptr(rb[st.rem_in as usize].as_ptr() as *const c_char).to_bytes();
            if cur != &tmp[..len] {
                st.rem_in = (st.rem_in + 1) % 10;
                let dst = &mut rb[st.rem_in as usize];
                dst[..len].copy_from_slice(&tmp[..len]);
                dst[len] = 0;
            }
            st.rem_out = st.rem_in;
        });
    }
}

pub fn cmd_fetch(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        CMD_STATE.with_borrow_mut(|st| {
            if st.rem_out != (st.rem_in + 1) % 10 {
                let src = &st.rem_buf[st.rem_out as usize];
                let len = CStr::from_ptr(src.as_ptr() as *const c_char).to_bytes().len();
                ptr::copy_nonoverlapping(src.as_ptr(), ptr as *mut u8, len);
                *(ptr as *mut u8).add(len) = 0;
            }
            st.rem_out = (st.rem_out + 9) % 10;
        });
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
        if key == 13 || key == CMD_RETURN {
            let mut cl_copy = CMD_STATE.with_borrow(|st| st.cmdline);
            if client_cmd(cl_copy.as_mut_ptr() as *mut c_char) == 0 && cl_copy[0] != 0 {
                cmd_text(cl_copy.as_ptr() as *const c_char);
            }
            cmd_remember(cl_copy.as_mut_ptr() as *mut c_char);
            let end = cmd_end_pos(&cl_copy);
            CMD_STATE.with_borrow_mut(|st| {
                st.history.insert(0, cl_copy[..end].to_vec());
                if st.history.len() > MAXHIST {
                    st.history.truncate(MAXHIST);
                }
                st.cmdcursor = 0;
                st.cmddisplay = 0;
                st.histpos = -1;
                st.cmdline.fill(0);
            });
            return;
        }
        if key == 9 {
            let mut buf = [0u8; MAXCMDLINE + 1];
            cmd_fetch(buf.as_mut_ptr() as *mut c_char);
            let cursor = cmd_end_pos(&buf);
            CMD_STATE.with_borrow_mut(|st| {
                st.cmdline = buf;
                st.cmdcursor = cursor;
            });
            return;
        }
        CMD_STATE.with_borrow_mut(|st| match key {
            CMD_BACK => {
                if st.cmdcursor >= 1 {
                    st.cmdline.copy_within(st.cmdcursor..MAXCMDLINE, st.cmdcursor - 1);
                    st.cmdline[MAXCMDLINE - 1] = 0;
                    st.cmdcursor -= 1;
                }
            }
            CMD_DELETE => {
                if st.cmdcursor + 1 < MAXCMDLINE {
                    st.cmdline.copy_within((st.cmdcursor + 1)..MAXCMDLINE, st.cmdcursor);
                    st.cmdline[MAXCMDLINE - 1] = 0;
                }
            }
            CMD_LEFT => {
                if st.cmdcursor > 0 {
                    st.cmdcursor -= 1;
                }
            }
            CMD_RIGHT => {
                if st.cmdcursor < MAXCMDLINE - 1 {
                    if st.cmdline[st.cmdcursor] == 0 {
                        st.cmdline[st.cmdcursor] = b' ';
                    }
                    st.cmdcursor += 1;
                }
            }
            CMD_HOME => {
                st.cmdcursor = 0;
            }
            CMD_END => {
                st.cmdcursor = cmd_end_pos(&st.cmdline);
            }
            CMD_UP => {
                if (st.histpos + 1) >= 0 && ((st.histpos + 1) as usize) < st.history.len() {
                    st.histpos += 1;
                    st.cmdline.fill(0);
                    let src = &st.history[st.histpos as usize];
                    let n = src.len().min(MAXCMDLINE);
                    st.cmdline[..n].copy_from_slice(&src[..n]);
                    st.cmdcursor = cmd_end_pos(&st.cmdline);
                }
            }
            CMD_DOWN => {
                if st.histpos > 0 && ((st.histpos - 1) as usize) < st.history.len() {
                    st.histpos -= 1;
                    st.cmdline.fill(0);
                    let src = &st.history[st.histpos as usize];
                    let n = src.len().min(MAXCMDLINE);
                    st.cmdline[..n].copy_from_slice(&src[..n]);
                    st.cmdcursor = cmd_end_pos(&st.cmdline);
                } else {
                    st.cmdline.fill(0);
                    st.cmdcursor = 0;
                    st.histpos = -1;
                }
            }
            _ => {
                if (32..=127).contains(&key) && st.cmdcursor < MAXCMDLINE - 1 {
                    st.cmdline.copy_within(st.cmdcursor..(MAXCMDLINE - 1), st.cmdcursor + 1);
                    st.cmdline[st.cmdcursor] = key as u8;
                    st.cmdcursor += 1;
                }
            }
        });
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

#[allow(dead_code)]
pub fn display_cmd() {
    CMD_STATE.with_borrow_mut(|st| {
        let cl = &st.cmdline;
        if st.cmdcursor < st.cmddisplay {
            st.cmddisplay = 0;
        }
        let mut x = 0i32;
        let mut n = st.cmdcursor;
        while n > st.cmddisplay {
            x += dd_char_len(cl[n] as c_char);
            if x > 625 - 230 - 4 {
                st.cmddisplay = n;
                break;
            }
            n -= 1;
        }

        let white = rgb2scr_at(irgb(31, 31, 31));
        x = 0;
        n = st.cmddisplay;
        while n < MAXCMDLINE {
            let tmp = dd_drawtext_char(230 + x, 587, cl[n] as i32, white);
            if n == st.cmdcursor {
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
    });
}

#[cfg(test)]
#[path = "cmd_tests.rs"]
mod tests;
