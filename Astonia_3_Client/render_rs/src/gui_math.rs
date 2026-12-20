//! Coordinate projection, time/rank formatting, string matching, and small draw helpers.
//! Direct ABI-compatible port of the corresponding functions in `Astonia_3_Client/moac/gui.c`.

use std::ffi::c_char;
use std::io::Write;

use crate::dd_cache::dd_copysprite_fx;
use crate::dd_text::dd_drawtext;
use crate::game_ui::CDdfx;

const FDX: i32 = 40;
const FDY: i32 = 20;
const DD_OFFSET: i8 = 0;
const DD_CENTER: i32 = 1;
const DD_SMALL: i32 = 8;
const DD_FRAME: i32 = 16;
const DDFX_NLIGHT: i8 = 15;

const DAYLEN: i32 = 60 * 60 * 2;
const HOURLEN: i32 = DAYLEN / 24;
const MINLEN: i32 = HOURLEN / 60;

#[no_mangle]
pub static mut mapoffx: i32 = 0;
#[no_mangle]
pub static mut mapoffy: i32 = 0;
#[no_mangle]
pub static mut mapaddx: i32 = 0;
#[no_mangle]
pub static mut mapaddy: i32 = 0;

#[no_mangle]
pub extern "C" fn set_mapoff(cx: i32, cy: i32, mdx: i32, mdy: i32) {
    unsafe {
        mapoffx = cx - (mdx / 2 - mdy / 2) * (FDX / 2);
        mapoffy = cy - (mdx / 2 + mdy / 2) * (FDY / 2);
    }
}

#[no_mangle]
pub extern "C" fn set_mapadd(addx: i32, addy: i32) {
    unsafe {
        mapaddx = addx;
        mapaddy = addy;
    }
}

#[no_mangle]
pub extern "C" fn mtos(mapx: i32, mapy: i32, scrx: *mut i32, scry: *mut i32) {
    unsafe {
        *scrx = (mapoffx + mapaddx) + (mapx - mapy) * (FDX / 2);
        *scry = (mapoffy + mapaddy) + (mapx + mapy) * (FDY / 2);
    }
}

#[no_mangle]
pub extern "C" fn stom(mut scrx: i32, mut scry: i32, mapx: *mut i32, mapy: *mut i32) {
    unsafe {
        scrx -= mapoffx + mapaddx;
        scry -= (mapoffy + mapaddy) - 10;
        *mapy = (40 * scry - 20 * scrx - 1) / (20 * 40);
        *mapx = (40 * scry + 20 * scrx) / (20 * 40);
    }
}

#[no_mangle]
pub extern "C" fn dx_copysprite_emerald(scrx: i32, scry: i32, emx: i32, emy: i32) {
    let mut ddfx = CDdfx {
        sprite: 37,
        sink: 0,
        scale: 100,
        cr: 0,
        cg: 0,
        cb: 0,
        clight: 0,
        sat: 0,
        c1: 0,
        c2: 0,
        c3: 0,
        shine: 0,
        light: 0,
        freeze: 0,
        grid: 0,
        ml: DDFX_NLIGHT,
        ll: DDFX_NLIGHT,
        rl: DDFX_NLIGHT,
        ul: DDFX_NLIGHT,
        dl: DDFX_NLIGHT,
        align: DD_OFFSET,
        clipsx: (emx * 10) as i16,
        clipex: (emx * 10 + 10) as i16,
        clipsy: (emy * 10) as i16,
        clipey: (emy * 10 + 10) as i16,
    };
    dd_copysprite_fx(
        &mut ddfx,
        scrx - ddfx.clipsx as i32 - 5,
        scry - ddfx.clipsy as i32 - 5,
    );
}

#[no_mangle]
pub extern "C" fn dx_drawtext_gold(x: i32, y: i32, color: u16, amount: i32) {
    let mut buf = [0u8; 64];
    let mut w = &mut buf[..63];
    if amount > 99 {
        let _ = write!(w, "{}.{:02}G", amount / 100, amount % 100);
    } else {
        let _ = write!(w, "{}s", amount);
    }
    let written = 63 - w.len();
    buf[written] = 0;
    dd_drawtext(
        x,
        y,
        color,
        DD_CENTER | DD_FRAME | DD_SMALL,
        buf.as_ptr() as *const c_char,
    );
}

#[no_mangle]
pub extern "C" fn trans_date(t: i32, phour: *mut i32, pmin: *mut i32) {
    unsafe {
        if !pmin.is_null() {
            *pmin = (t / MINLEN) % 60;
        }
        if !phour.is_null() {
            *phour = (t / HOURLEN) % 24;
        }
    }
}

#[no_mangle]
pub extern "C" fn mil_rank(exp: i32) -> i32 {
    for n in 1..50 {
        if exp < n * n * n {
            return n - 1;
        }
    }
    99
}

#[no_mangle]
pub extern "C" fn strcasestr(mut haystack: *const c_char, needle: *const c_char) -> *mut c_char {
    if haystack.is_null() || needle.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let mut p = needle as *const u8;
        let mut h = haystack as *const u8;
        while *h != 0 {
            if (*p).to_ascii_uppercase() == (*h).to_ascii_uppercase() {
                p = p.add(1);
                if *p == 0 {
                    let off = (needle as *const u8).offset_from(p) + 1;
                    return h.offset(off) as *mut c_char;
                }
            } else {
                p = needle as *const u8;
            }
            h = h.add(1);
        }
        haystack = h as *const c_char;
        let _ = haystack;
        std::ptr::null_mut()
    }
}
