//! Clip stack, 2D primitive/effect drawing, bitmap font derivation, and chat text buffer.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/dd.c`.

use std::f64::consts::PI;
use std::ffi::{c_char, c_void};
use std::ptr;

use crate::font_data::DdFont;

const DD_SMALL: i32 = 8;
const DD_BIG: i32 = 32;
/// Latin-1 `'°'` byte used as draw-text terminator / color escape marker.
const DDT_BYTE: u8 = 0xB0;

const MEM_TEMP: i32 = 2;
const MEM_GLOB: i32 = 3;

const MAXTEXTLINES: usize = 256;
const MAXTEXTLETTERS: usize = 256;
const TEXTDISPLAY_X: i32 = 230;
const TEXTDISPLAY_Y: i32 = 438;
const TEXTDISPLAY_SX: i32 = 396;
const TEXTDISPLAY_SY: i32 = 150;

#[inline]
fn irgb(r: i32, g: i32, b: i32) -> usize {
    (((r.clamp(0, 31)) << 10) | ((g.clamp(0, 31)) << 5) | (b.clamp(0, 31))) as usize
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CLetter {
    pub c: i8,
    pub color: u8,
    pub link: u8,
}

const _: () = assert!(std::mem::size_of::<CLetter>() == 3);

// Clip stack state (owned here)
#[no_mangle]
pub static mut clipstore: [[i32; 4]; 32] = [[0; 4]; 32];
#[no_mangle]
pub static mut clippos: i32 = 0;

// Font & chat state (owned here)
#[no_mangle]
pub static mut textfont: *mut DdFont = ptr::null_mut();
#[no_mangle]
pub static mut textdisplay_dy: i32 = 10;
#[no_mangle]
pub static mut textnextline: i32 = 0;
#[no_mangle]
pub static mut textdisplayline: i32 = 0;
#[no_mangle]
pub static mut text: *mut CLetter = ptr::null_mut();
#[no_mangle]
pub static mut palette: [u16; 256] = [0u16; 256];

static mut BLESS_INIT: bool = false;
static mut BLESS_SIN: [i32; 36] = [0; 36];
static mut BLESS_COS: [i32; 36] = [0; 36];
static mut BLESS_HEIGHT: [i32; 200] = [0; 200];

extern "C" {
    static mut clipsx: i32;
    static mut clipsy: i32;
    static mut clipex: i32;
    static mut clipey: i32;
    static x_offset: i32;
    static y_offset: i32;
    static xres: i32;
    static mut np_cnt: i32;
    static mut bless_time: i32;

    static mut fonta: [DdFont; 128];
    static mut fontb: [DdFont; 128];
    static mut fontc: [DdFont; 128];
    static mut fonta_shaded: *mut DdFont;
    static mut fontb_shaded: *mut DdFont;
    static mut fontc_shaded: *mut DdFont;
    static mut fonta_framed: *mut DdFont;
    static mut fontb_framed: *mut DdFont;
    static mut fontc_framed: *mut DdFont;

    fn xmalloc(size: i32, typ: i32) -> *mut c_void;
    fn xcalloc(size: i32, typ: i32) -> *mut c_void;
    fn xrealloc(ptr: *mut c_void, size: i32, typ: i32) -> *mut c_void;
    fn GetTickCount() -> u32;
    fn rrand(a: i32) -> i32;
    fn dd_lock_ptr() -> *mut u16;
    fn dd_unlock_ptr() -> i32;

    fn hd_clear_frame();
    fn hd_fill_rect(
        sx: i32,
        sy: i32,
        ex: i32,
        ey: i32,
        color: u16,
        x_off: i32,
        y_off: i32,
        csx: i32,
        csy: i32,
        cex: i32,
        cey: i32,
    );
    fn hd_shaded_rect(
        sx: i32,
        sy: i32,
        ex: i32,
        ey: i32,
        x_off: i32,
        y_off: i32,
        csx: i32,
        csy: i32,
        cex: i32,
        cey: i32,
    );
    fn hd_draw_line(
        fx: i32,
        fy: i32,
        tx: i32,
        ty: i32,
        col: u16,
        x_off: i32,
        y_off: i32,
        csx: i32,
        csy: i32,
        cex: i32,
        cey: i32,
    );
    fn hd_draw_pixel(
        x: i32,
        y: i32,
        col: u16,
        x_off: i32,
        y_off: i32,
        csx: i32,
        csy: i32,
        cex: i32,
        cey: i32,
    );
    fn hd_draw_lightning(
        fx: f32,
        fy: f32,
        tx: f32,
        ty: f32,
        x_off: i32,
        y_off: i32,
        csx: i32,
        csy: i32,
        cex: i32,
        cey: i32,
    );
    fn hd_draw_magic_ring(
        cx: f32,
        cy: f32,
        radius: f32,
        r: f32,
        g: f32,
        b: f32,
        alpha: f32,
        x_off: i32,
        y_off: i32,
        csx: i32,
        csy: i32,
        cex: i32,
        cey: i32,
    );
    fn hd_draw_text(
        sx: i32,
        sy: i32,
        color: u16,
        flags: i32,
        text: *const c_char,
        x_off: i32,
        y_off: i32,
        csx: i32,
        csy: i32,
        cex: i32,
        cey: i32,
    ) -> i32;
    fn hd_draw_text_char(
        sx: i32,
        sy: i32,
        c: i32,
        color: u16,
        is_big: i32,
        x_off: i32,
        y_off: i32,
        csx: i32,
        csy: i32,
        cex: i32,
        cey: i32,
    ) -> i32;
    fn hd_hud_chat_clear();
    fn hd_hud_chat_line(text: *const c_char, r: u8, g: u8, b: u8);
}

#[inline]
unsafe fn active_textfont() -> *mut DdFont {
    if textfont.is_null() {
        (*(&raw mut fonta)).as_mut_ptr()
    } else {
        textfont
    }
}

#[inline]
unsafe fn ensure_bless_tables() {
    if BLESS_INIT {
        return;
    }
    let bsin = &mut *(&raw mut BLESS_SIN);
    let bcos = &mut *(&raw mut BLESS_COS);
    let bh = &mut *(&raw mut BLESS_HEIGHT);
    for nr in 0..36 {
        let a = nr as f64 / 36.0 * PI * 2.0;
        bsin[nr] = (a.sin() * 8.0) as i32;
        bcos[nr] = (a.cos() * 16.0) as i32;
    }
    for nr in 0..200 {
        let a = nr as f64 / 200.0 * PI * 2.0;
        bh[nr] = (-20.0 + a.sin() * 20.0) as i32;
    }
    BLESS_INIT = true;
}

// --- Clipping ---

#[no_mangle]
pub extern "C" fn dd_push_clip() {
    unsafe {
        if clippos >= 32 {
            return;
        }
        let store = &mut *(&raw mut clipstore);
        let idx = clippos as usize;
        store[idx][0] = clipsx;
        store[idx][1] = clipsy;
        store[idx][2] = clipex;
        store[idx][3] = clipey;
        clippos += 1;
    }
}

#[no_mangle]
pub extern "C" fn dd_pop_clip() {
    unsafe {
        if clippos == 0 {
            return;
        }
        clippos -= 1;
        let store = &*(&raw const clipstore);
        let idx = clippos as usize;
        clipsx = store[idx][0];
        clipsy = store[idx][1];
        clipex = store[idx][2];
        clipey = store[idx][3];
    }
}

#[no_mangle]
pub extern "C" fn dd_more_clip(sx: i32, sy: i32, ex: i32, ey: i32) {
    unsafe {
        if sx > clipsx {
            clipsx = sx;
        }
        if sy > clipsy {
            clipsy = sy;
        }
        if ex < clipex {
            clipex = ex;
        }
        if ey < clipey {
            clipey = ey;
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_set_clip(sx: i32, sy: i32, ex: i32, ey: i32) {
    unsafe {
        clipsx = sx;
        clipsy = sy;
        clipex = ex;
        clipey = ey;
    }
}

// --- Primitives & Effects ---

#[no_mangle]
pub extern "C" fn dd_rect(sx: i32, sy: i32, ex: i32, ey: i32, color: u16) {
    unsafe {
        hd_fill_rect(sx, sy, ex, ey, color, x_offset, y_offset, clipsx, clipsy, clipex, clipey);
    }
}

#[no_mangle]
pub extern "C" fn dd_black() {
    unsafe {
        hd_clear_frame();
    }
}

#[no_mangle]
pub extern "C" fn dd_shaded_rect(sx: i32, sy: i32, ex: i32, ey: i32) {
    unsafe {
        hd_shaded_rect(sx, sy, ex, ey, x_offset, y_offset, clipsx, clipsy, clipex, clipey);
    }
}

#[no_mangle]
pub extern "C" fn dd_line(fx: i32, fy: i32, tx: i32, ty: i32, col: u16) {
    unsafe {
        hd_draw_line(fx, fy, tx, ty, col, x_offset, y_offset, clipsx, clipsy, clipex, clipey);
    }
}

#[no_mangle]
pub extern "C" fn dd_line2(fx: i32, fy: i32, tx: i32, ty: i32, col: u16, _ptr: *mut u16) {
    unsafe {
        hd_draw_line(fx, fy, tx, ty, col, x_offset, y_offset, clipsx, clipsy, clipex, clipey);
    }
}

#[no_mangle]
pub extern "C" fn dd_pixel(x: i32, y: i32, col: u16) {
    unsafe {
        hd_draw_pixel(x, y, col, x_offset, y_offset, clipsx, clipsy, clipex, clipey);
    }
}

#[no_mangle]
pub extern "C" fn dd_pixel_fast(x: i32, y: i32, col: u16, _ptr: *mut u16) {
    unsafe {
        hd_draw_pixel(x, y, col, x_offset, y_offset, clipsx, clipsy, clipex, clipey);
        np_cnt += 1;
    }
}

#[no_mangle]
pub extern "C" fn dd_display_strike(fx: i32, fy: i32, tx: i32, ty: i32) {
    unsafe {
        if crate::hd_shader_mode > 0 {
            hd_draw_lightning(
                fx as f32, fy as f32, tx as f32, ty as f32, x_offset, y_offset, clipsx, clipsy,
                clipex, clipey,
            );
            return;
        }
        let dx = (tx - fx).abs();
        let dy = (ty - fy).abs();
        let mx = (fx + tx) / 2 + 15 - rrand(30);
        let my = (fy + ty) / 2 + 15 - rrand(30);
        let pal = std::slice::from_raw_parts(crate::dd_cache::rgb2scr, 32768);

        if dx >= dy {
            for d in -4i32..5 {
                let l = (4 - d.abs()) * 4;
                let col = pal[irgb(l, l, 31)];
                dd_line(fx, fy, mx, my + d, col);
                dd_line(mx, my + d, tx, ty, col);
            }
        } else {
            for d in -4i32..5 {
                let l = (4 - d.abs()) * 4;
                let col = pal[irgb(l, l, 31)];
                dd_line(fx, fy, mx + d, my, col);
                dd_line(mx + d, my, tx, ty, col);
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_draw_curve(cx: i32, cy: i32, nr: i32, size: i32, col: u16) {
    unsafe {
        if crate::hd_shader_mode > 0 {
            if nr == 0 {
                let r = ((col >> 10) & 31) as f32 / 31.0;
                let g = ((col >> 5) & 31) as f32 / 31.0;
                let b = (col & 31) as f32 / 31.0;
                hd_draw_magic_ring(
                    cx as f32, cy as f32, size as f32, r, g, b, 0.88, x_offset, y_offset, clipsx,
                    clipsy, clipex, clipey,
                );
            }
            return;
        }

        let mapped = *crate::dd_cache::rgb2scr.add(col as usize);
        let ptr = dd_lock_ptr();
        if ptr.is_null() {
            return;
        }

        let mut n = nr * 90;
        let end = n + 90;
        while n < end {
            let ang = n as f64 / 360.0 * PI * 2.0;
            let mut x = (ang.sin() * size as f64) as i32 + cx;
            let mut y = (ang.cos() * size as f64 * 2.0 / 3.0) as i32 + cy;
            if x >= clipsx && y >= clipsy && x < clipex && y + 10 < clipey {
                x += x_offset;
                y += y_offset;
                let base = (x + y * xres) as usize;
                *ptr.add(base) = mapped;
                *ptr.add(base + (xres as usize) * 5) = mapped;
                *ptr.add(base + (xres as usize) * 10) = mapped;
            }
            n += 4;
        }

        dd_unlock_ptr();
    }
}

#[no_mangle]
pub extern "C" fn dd_display_pulseback(fx: i32, fy: i32, tx: i32, ty: i32) {
    unsafe {
        let dx = (tx - fx).abs();
        let dy = (ty - fy).abs();
        let mx = (fx + tx) / 2 + 15 - rrand(30);
        let my = (fy + ty) / 2 + 15 - rrand(30);
        let pal = std::slice::from_raw_parts(crate::dd_cache::rgb2scr, 32768);

        if dx >= dy {
            for d in -4i32..5 {
                let l = (4 - d.abs()) * 4;
                let col = pal[irgb(l, 31, l)];
                dd_line(fx, fy, mx, my + d, col);
                dd_line(mx, my + d, tx, ty, col);
            }
        } else {
            for d in -4i32..5 {
                let l = (4 - d.abs()) * 4;
                let col = pal[irgb(l, 31, l)];
                dd_line(fx, fy, mx + d, my, col);
                dd_line(mx + d, my, tx, ty, col);
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_draw_bless_pix(
    mut x: i32,
    mut y: i32,
    nr: i32,
    color: i32,
    front: i32,
    _ptr: *mut u16,
) {
    unsafe {
        let bsin = &*(&raw const BLESS_SIN);
        let bcos = &*(&raw const BLESS_COS);
        let bh = &*(&raw const BLESS_HEIGHT);
        let sy = bsin[(nr as usize) % 36];
        if (front != 0 && sy < 0) || (front == 0 && sy >= 0) {
            return;
        }
        x += bcos[(nr as usize) % 36];
        y += sy + bh[(nr as usize) % 200];
        if x < clipsx || x >= clipex || y < clipsy || y >= clipey {
            return;
        }
        dd_pixel_fast(x, y, color as u16, _ptr);
    }
}

#[no_mangle]
pub extern "C" fn dd_draw_rain_pix(
    mut x: i32,
    mut y: i32,
    nr: i32,
    color: i32,
    front: i32,
    _ptr: *mut u16,
) {
    unsafe {
        x += ((nr / 30) % 30) + 15;
        let sy = ((nr / 330) % 20) + 10;
        if (front != 0 && sy < 0) || (front == 0 && sy >= 0) {
            return;
        }
        y = y + sy - ((nr * 2) % 60) - 60;
        if x < clipsx || x >= clipex || y < clipsy || y >= clipey {
            return;
        }
        dd_pixel_fast(x, y, color as u16, _ptr);
    }
}

#[no_mangle]
pub extern "C" fn dd_draw_bless(x: i32, y: i32, ticker: i32, strength: i32, front: i32) {
    unsafe {
        let start = GetTickCount();
        ensure_bless_tables();
        let ptr = dd_lock_ptr();
        if ptr.is_null() {
            return;
        }
        let light = if ticker > 62 { 1.0 } else { ticker as f64 / 62.0 };
        let pal = std::slice::from_raw_parts(crate::dd_cache::rgb2scr, 32768);

        let mut step = 0i32;
        while step < strength * 10 {
            for off in 0..5i32 {
                let c = 24 - off * 4;
                let cb = 31 - if off == 0 { 0 } else { 3 + (off - 1) * 4 };
                let col = pal[irgb(
                    (c as f64 * light) as i32,
                    (c as f64 * light) as i32,
                    (cb as f64 * light) as i32,
                )];
                dd_draw_bless_pix(x, y, ticker + step + off, col as i32, front, ptr);
            }
            step += 17;
        }

        dd_unlock_ptr();
        bless_time += GetTickCount().wrapping_sub(start) as i32;
    }
}

#[no_mangle]
pub extern "C" fn dd_draw_potion(x: i32, y: i32, ticker: i32, strength: i32, front: i32) {
    unsafe {
        ensure_bless_tables();
        let ptr = dd_lock_ptr();
        if ptr.is_null() {
            return;
        }
        let light = if ticker > 62 { 1.0 } else { ticker as f64 / 62.0 };
        let pal = std::slice::from_raw_parts(crate::dd_cache::rgb2scr, 32768);

        let mut step = 0i32;
        while step < strength * 10 {
            for off in 0..5i32 {
                let cr = 31 - if off == 0 { 0 } else { 3 + (off - 1) * 4 };
                let c = 24 - off * 4;
                let col = pal[irgb(
                    (cr as f64 * light) as i32,
                    (c as f64 * light) as i32,
                    (c as f64 * light) as i32,
                )];
                dd_draw_bless_pix(x, y, ticker + step + off, col as i32, front, ptr);
            }
            step += 17;
        }

        dd_unlock_ptr();
    }
}

#[no_mangle]
pub extern "C" fn dd_draw_rain(x: i32, y: i32, ticker: i32, strength: i32, front: i32) {
    unsafe {
        let ptr = dd_lock_ptr();
        if ptr.is_null() {
            return;
        }
        let pal = std::slice::from_raw_parts(crate::dd_cache::rgb2scr, 32768);
        let c0 = pal[irgb(31, 24, 16)] as i32;
        let c1 = pal[irgb(24, 16, 8)] as i32;
        let c2 = pal[irgb(16, 8, 0)] as i32;

        let mut step = -(strength * 100);
        while step < 0 {
            dd_draw_rain_pix(x, y, -ticker + step, c0, front, ptr);
            dd_draw_rain_pix(x, y, -ticker + step + 1, c1, front, ptr);
            dd_draw_rain_pix(x, y, -ticker + step + 2, c2, front, ptr);
            step += 237;
        }
        dd_unlock_ptr();
    }
}

// --- Text Drawing & Metrics ---

#[no_mangle]
pub extern "C" fn dd_textlength(flags: i32, text_ptr: *const c_char) -> i32 {
    if text_ptr.is_null() {
        return 0;
    }
    unsafe {
        let font = if (flags & DD_SMALL) != 0 {
            (*(&raw const fontb)).as_ptr()
        } else if (flags & DD_BIG) != 0 {
            (*(&raw const fontc)).as_ptr()
        } else {
            (*(&raw const fonta)).as_ptr()
        };
        let mut x = 0i32;
        let mut p = text_ptr as *const u8;
        while *p != 0 && *p != DDT_BYTE {
            let idx = (*p as usize) & 0x7f;
            x += (*font.add(idx)).dim as i32;
            p = p.add(1);
        }
        x
    }
}

#[no_mangle]
pub extern "C" fn dd_textlen(flags: i32, text_ptr: *const c_char, mut n: i32) -> i32 {
    if text_ptr.is_null() {
        return 0;
    }
    if n < 0 {
        return dd_textlength(flags, text_ptr);
    }
    unsafe {
        let font = if (flags & DD_SMALL) != 0 {
            (*(&raw const fontb)).as_ptr()
        } else if (flags & DD_BIG) != 0 {
            (*(&raw const fontc)).as_ptr()
        } else {
            (*(&raw const fonta)).as_ptr()
        };
        let mut x = 0i32;
        let mut p = text_ptr as *const u8;
        while *p != 0 && *p != DDT_BYTE && n > 0 {
            let idx = (*p as usize) & 0x7f;
            x += (*font.add(idx)).dim as i32;
            p = p.add(1);
            n -= 1;
        }
        x
    }
}

#[no_mangle]
pub extern "C" fn dd_drawtext(
    sx: i32,
    sy: i32,
    color: u16,
    flags: i32,
    text_ptr: *const c_char,
) -> i32 {
    unsafe {
        hd_draw_text(
            sx, sy, color, flags, text_ptr, x_offset, y_offset, clipsx, clipsy, clipex, clipey,
        )
    }
}

#[no_mangle]
pub extern "C" fn dd_drawtext_break(
    x: i32,
    mut y: i32,
    breakx: i32,
    color: u16,
    flags: i32,
    mut ptr_c: *const c_char,
) -> i32 {
    if ptr_c.is_null() {
        return y + 10;
    }
    unsafe {
        let mut buf = [0u8; 257];
        let mut xp = x;
        let mut p = ptr_c as *const u8;

        while *p != 0 {
            while *p == b' ' {
                p = p.add(1);
            }
            let mut n = 0usize;
            while n < 256 && *p != 0 && *p != b' ' {
                buf[n] = *p;
                n += 1;
                p = p.add(1);
            }
            buf[n] = 0;

            let size = dd_textlength(flags, buf.as_ptr() as *const c_char);
            if xp + size > breakx {
                xp = x;
                y += 10;
            }
            dd_drawtext(xp, y, color, flags, buf.as_ptr() as *const c_char);
            xp += size + 4;
        }
        ptr_c = p as *const c_char;
        let _ = ptr_c;
        y + 10
    }
}

// --- Bitmap Font Creation ---

#[no_mangle]
pub extern "C" fn dd_create_letter(
    mut rawrun: *const u8,
    sx: i32,
    sy: i32,
    val: i32,
    letter: *mut [i8; 16],
) {
    unsafe {
        let mut x = sx;
        let mut y = sy;
        while *rawrun != 255 {
            if *rawrun == 254 {
                y += 1;
                x = sx;
                rawrun = rawrun.add(1);
                continue;
            }
            x += *rawrun as i32;
            rawrun = rawrun.add(1);
            if (0..16).contains(&y) && (0..16).contains(&x) {
                (*letter.add(y as usize))[x as usize] = val as i8;
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_create_rawrun(letter: *const [i8; 16]) -> *mut u8 {
    unsafe {
        let fon = xmalloc(256, MEM_TEMP) as *mut u8;
        let mut p = fon;
        let mut last = fon;

        for y in 3usize..16 {
            let mut step = 0u8;
            for x in 3usize..16 {
                if (*letter.add(y))[x] == 2 {
                    *p = step;
                    p = p.add(1);
                    last = p;
                    step = 1;
                } else {
                    step += 1;
                }
            }
            *p = 254;
            p = p.add(1);
        }
        p = last;
        *p = 255;
        p = p.add(1);

        let len = p.offset_from(fon) as i32;
        xrealloc(fon as *mut c_void, len, MEM_GLOB) as *mut u8
    }
}

#[no_mangle]
pub extern "C" fn create_shade_font(src: *const DdFont, dst: *mut DdFont) {
    unsafe {
        for c in 0..128usize {
            let mut letter = [[0i8; 16]; 16];
            let raw = (*src.add(c)).raw;
            dd_create_letter(raw, 4, 5, 2, letter.as_mut_ptr());
            dd_create_letter(raw, 5, 4, 2, letter.as_mut_ptr());
            dd_create_letter(raw, 4, 4, 1, letter.as_mut_ptr());
            (*dst.add(c)).raw = dd_create_rawrun(letter.as_ptr());
            (*dst.add(c)).dim = (*src.add(c)).dim;
        }
    }
}

#[no_mangle]
pub extern "C" fn create_frame_font(src: *const DdFont, dst: *mut DdFont) {
    unsafe {
        for c in 0..128usize {
            let mut letter = [[0i8; 16]; 16];
            let raw = (*src.add(c)).raw;
            dd_create_letter(raw, 5, 4, 2, letter.as_mut_ptr());
            dd_create_letter(raw, 3, 4, 2, letter.as_mut_ptr());
            dd_create_letter(raw, 4, 5, 2, letter.as_mut_ptr());
            dd_create_letter(raw, 4, 3, 2, letter.as_mut_ptr());
            dd_create_letter(raw, 5, 5, 2, letter.as_mut_ptr());
            dd_create_letter(raw, 5, 3, 2, letter.as_mut_ptr());
            dd_create_letter(raw, 3, 5, 2, letter.as_mut_ptr());
            dd_create_letter(raw, 3, 3, 2, letter.as_mut_ptr());
            dd_create_letter(raw, 4, 4, 1, letter.as_mut_ptr());
            (*dst.add(c)).raw = dd_create_rawrun(letter.as_ptr());
            (*dst.add(c)).dim = (*src.add(c)).dim;
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_create_font() {
    unsafe {
        if !fonta_shaded.is_null() {
            return;
        }
        let sz = (std::mem::size_of::<DdFont>() * 128) as i32;
        fonta_shaded = xmalloc(sz, MEM_GLOB) as *mut DdFont;
        create_shade_font((*(&raw const fonta)).as_ptr(), fonta_shaded);
        fontb_shaded = xmalloc(sz, MEM_GLOB) as *mut DdFont;
        create_shade_font((*(&raw const fontb)).as_ptr(), fontb_shaded);
        fontc_shaded = xmalloc(sz, MEM_GLOB) as *mut DdFont;
        create_shade_font((*(&raw const fontc)).as_ptr(), fontc_shaded);

        fonta_framed = xmalloc(sz, MEM_GLOB) as *mut DdFont;
        create_frame_font((*(&raw const fonta)).as_ptr(), fonta_framed);
        fontb_framed = xmalloc(sz, MEM_GLOB) as *mut DdFont;
        create_frame_font((*(&raw const fontb)).as_ptr(), fontb_framed);
        fontc_framed = xmalloc(sz, MEM_GLOB) as *mut DdFont;
        create_frame_font((*(&raw const fontc)).as_ptr(), fontc_framed);
    }
}

// --- Chat Text Buffer ---

#[no_mangle]
pub extern "C" fn dd_drawtext_char(sx: i32, sy: i32, c: i32, color: u16) -> i32 {
    unsafe {
        let is_big = if active_textfont() == (*(&raw mut fontc)).as_mut_ptr() {
            1
        } else {
            0
        };
        hd_draw_text_char(
            sx, sy, c, color, is_big, x_offset, y_offset, clipsx, clipsy, clipex, clipey,
        )
    }
}

#[no_mangle]
pub extern "C" fn dd_text_len(text_ptr: *const c_char) -> i32 {
    if text_ptr.is_null() {
        return 0;
    }
    unsafe {
        let tf = active_textfont();
        let mut x = 0i32;
        let mut p = text_ptr as *const u8;
        while *p != 0 {
            let idx = (*p as usize) & 0x7f;
            x += (*tf.add(idx)).dim as i32;
            p = p.add(1);
        }
        x
    }
}

#[no_mangle]
pub extern "C" fn dd_char_len(c: c_char) -> i32 {
    unsafe {
        let tf = active_textfont();
        (*tf.add((c as u8 as usize) & 0x7f)).dim as i32
    }
}

#[no_mangle]
pub extern "C" fn dd_init_text() {
    unsafe {
        let total = (std::mem::size_of::<CLetter>() * MAXTEXTLINES * MAXTEXTLETTERS) as i32;
        text = xcalloc(total, MEM_GLOB) as *mut CLetter;
        textfont = (*(&raw mut fonta)).as_mut_ptr();
        let pal = std::slice::from_raw_parts(crate::dd_cache::rgb2scr, 32768);
        let p = &mut *(&raw mut palette);

        p[0] = pal[irgb(31, 31, 31)];
        p[1] = pal[irgb(16, 16, 16)];
        p[2] = pal[irgb(16, 31, 16)];
        p[3] = pal[irgb(31, 16, 16)];
        p[4] = pal[irgb(16, 16, 31)];
        p[5] = pal[irgb(24, 24, 31)];
        p[6] = pal[irgb(31, 31, 16)];
        p[7] = pal[irgb(16, 24, 31)];
        p[8] = pal[irgb(24, 24, 31)];
        p[9] = pal[irgb(24, 24, 16)];
        p[10] = pal[irgb(24, 16, 24)];
        p[11] = pal[irgb(16, 24, 24)];
        p[12] = pal[irgb(31, 24, 16)];
        p[13] = pal[irgb(31, 16, 24)];
        p[14] = pal[irgb(16, 31, 24)];
        p[15] = pal[irgb(24, 31, 16)];
        p[16] = pal[irgb(24, 16, 31)];
        p[17] = pal[irgb(31, 31, 31)];
    }
}

#[no_mangle]
pub extern "C" fn dd_set_textfont(nr: i32) {
    unsafe {
        match nr {
            0 => {
                textfont = (*(&raw mut fonta)).as_mut_ptr();
                textdisplay_dy = 10;
            }
            1 => {
                textfont = (*(&raw mut fontc)).as_mut_ptr();
                textdisplay_dy = 12;
            }
            _ => {}
        }
        if !text.is_null() {
            ptr::write_bytes(text, 0, MAXTEXTLINES * MAXTEXTLETTERS);
        }
        textnextline = 0;
        textdisplayline = 0;
    }
}

#[no_mangle]
pub extern "C" fn dd_display_text() {
    unsafe {
        if text.is_null() {
            return;
        }
        let tf = active_textfont();
        let pal = &*(&raw const palette);
        let dy = textdisplay_dy.max(1);
        let mut n = textdisplayline;
        let mut y = TEXTDISPLAY_Y;

        while y <= TEXTDISPLAY_Y + TEXTDISPLAY_SY - dy {
            let rn = (n as usize) % MAXTEXTLINES;
            let mut x = TEXTDISPLAY_X;
            let mut pos = rn * MAXTEXTLETTERS;

            for _m in 0..MAXTEXTLETTERS {
                let ch = (*text.add(pos)).c;
                if ch == 0 {
                    break;
                }
                if ch > 0 && ch < 32 {
                    x = (ch as i32) * 12 + TEXTDISPLAY_X;
                    let mut i = pos + 1;
                    while i < MAXTEXTLINES * MAXTEXTLETTERS {
                        let ic = (*text.add(i)).c as u8;
                        if ic.is_ascii_digit() || ic == b'-' {
                            x -= (*tf.add((ic as usize) & 0x7f)).dim as i32;
                            i += 1;
                        } else {
                            break;
                        }
                    }
                    pos += 1;
                    continue;
                }
                x += dd_drawtext_char(x, y, ch as i32, pal[(*text.add(pos)).color as usize]);
                pos += 1;
            }

            n += 1;
            y += dy;
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_sync_modern_chat() {
    unsafe {
        hd_hud_chat_clear();
        if text.is_null() {
            return;
        }
        let pal = &*(&raw const palette);
        let mut buf = [0u8; 256];

        for n in textdisplayline..(textdisplayline + 14) {
            let rn = (n as usize) % MAXTEXTLINES;
            let mut pos = rn * MAXTEXTLETTERS;
            let mut out_len = 0usize;
            let mut col565 = pal[0];

            for _m in 0..MAXTEXTLETTERS {
                if out_len >= buf.len() - 1 {
                    break;
                }
                let ch = (*text.add(pos)).c as u8;
                if ch == 0 {
                    break;
                }
                if out_len == 0 {
                    col565 = pal[(*text.add(pos)).color as usize];
                }
                if ch < 32 {
                    if out_len > 0 && buf[out_len - 1] != b' ' {
                        buf[out_len] = b' ';
                        out_len += 1;
                    }
                    pos += 1;
                    continue;
                }
                buf[out_len] = ch;
                out_len += 1;
                pos += 1;
            }
            buf[out_len] = 0;
            if out_len > 0 {
                let r = (((col565 >> 11) & 31) * 255 / 31) as u8;
                let g = (((col565 >> 5) & 63) * 255 / 63) as u8;
                let b = ((col565 & 31) * 255 / 31) as u8;
                hd_hud_chat_line(buf.as_ptr() as *const c_char, r, g, b);
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_add_text(ptr_c: *mut c_char) {
    if ptr_c.is_null() {
        return;
    }
    unsafe {
        if text.is_null() {
            return;
        }
        let tf = active_textfont();
        let disp_lines = (TEXTDISPLAY_SY / textdisplay_dy.max(1)) as usize;
        let total = MAXTEXTLINES * MAXTEXTLETTERS;
        let mut p = ptr_c as *const u8;
        let mut x = 0i32;
        let mut color = 0u8;
        let mut link = 0u8;
        let mut buf = [0u8; 256];

        let mut pos = (textnextline as usize) * MAXTEXTLETTERS;
        ptr::write_bytes(text.add(pos), 0, MAXTEXTLETTERS);

        while *p != 0 {
            while *p == b' ' {
                p = p.add(1);
            }
            while *p == DDT_BYTE {
                p = p.add(1);
                if *p == b'c' {
                    p = p.add(1);
                    let mut tmp = 0i32;
                    while (*p).is_ascii_digit() {
                        tmp = tmp * 10 + (*p - b'0') as i32;
                        p = p.add(1);
                    }
                    if tmp == 18 {
                        link = 0;
                    } else if tmp != 17 {
                        color = tmp as u8;
                        link = 0;
                    }
                    if tmp == 4 || tmp == 17 {
                        link = 1;
                    }
                } else {
                    p = p.add(1);
                }
            }
            while *p == b' ' {
                p = p.add(1);
            }

            let mut n = 0usize;
            while *p != 0 && *p != b' ' && *p != DDT_BYTE && n < 49 {
                buf[n] = *p;
                n += 1;
                p = p.add(1);
            }
            buf[n] = 0;

            let word_len = dd_text_len(buf.as_ptr() as *const c_char);
            if x + word_len >= TEXTDISPLAY_SX {
                if (textdisplayline as usize)
                    == (textnextline as usize + (MAXTEXTLINES - disp_lines)) % MAXTEXTLINES
                {
                    textdisplayline = (textdisplayline + 1) % (MAXTEXTLINES as i32);
                }
                textnextline = (textnextline + 1) % (MAXTEXTLINES as i32);
                pos = (textnextline as usize) * MAXTEXTLETTERS;
                ptr::write_bytes(text.add(pos), 0, MAXTEXTLETTERS);
                x = word_len;

                for _m in 0..2 {
                    (*text.add(pos)) = CLetter {
                        c: 32,
                        color,
                        link,
                    };
                    x += (*tf.add(32)).dim as i32;
                    pos += 1;
                }
            } else {
                x += word_len;
            }

            for m in 0..n {
                (*text.add(pos)) = CLetter {
                    c: buf[m] as i8,
                    color,
                    link,
                };
                pos += 1;
            }
            (*text.add(pos)) = CLetter {
                c: 32,
                color,
                link,
            };
            x += (*tf.add(32)).dim as i32;
            pos += 1;
        }

        pos = (pos + total - 1) % total;
        if (*text.add(pos)).c == 32 {
            (*text.add(pos)) = CLetter {
                c: 0,
                color: 0,
                link: 0,
            };
        }

        if (textdisplayline as usize)
            == (textnextline as usize + (MAXTEXTLINES - disp_lines)) % MAXTEXTLINES
        {
            textdisplayline = (textdisplayline + 1) % (MAXTEXTLINES as i32);
        }
        textnextline = (textnextline + 1) % (MAXTEXTLINES as i32);
        if textnextline == textdisplayline {
            textdisplayline = (textdisplayline + 1) % (MAXTEXTLINES as i32);
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_text_init_done() -> i32 {
    unsafe { (!text.is_null()) as i32 }
}

#[no_mangle]
pub extern "C" fn dd_scantext(x: i32, y: i32, hit: *mut c_char) -> i32 {
    if hit.is_null() {
        return 0;
    }
    unsafe {
        if text.is_null() {
            return 0;
        }
        if x < TEXTDISPLAY_X || y < TEXTDISPLAY_Y {
            return 0;
        }
        if x > TEXTDISPLAY_X + TEXTDISPLAY_SX || y > TEXTDISPLAY_Y + TEXTDISPLAY_SY {
            return 0;
        }

        let tf = active_textfont();
        let dy = textdisplay_dy.max(1);
        let n = (((y - TEXTDISPLAY_Y) / dy) + textdisplayline) as usize % MAXTEXTLINES;
        let total = MAXTEXTLINES * MAXTEXTLETTERS;
        let mut pos = n * MAXTEXTLETTERS;
        let mut dx = 0i32;

        for _m in 0..MAXTEXTLETTERS {
            let ch = (*text.add(pos)).c;
            if ch == 0 {
                break;
            }
            if ch > 0 && ch < 32 {
                dx = (ch as i32) * 12 + TEXTDISPLAY_X;
                pos += 1;
                continue;
            }
            dx += (*tf.add((ch as u8 as usize) & 0x7f)).dim as i32;
            if dx + TEXTDISPLAY_X > x {
                if (*text.add(pos)).link != 0 {
                    let mut panic = 0i32;
                    let mut p = pos as isize;
                    while ((*text.add(p as usize)).link != 0 || (*text.add(p as usize)).c == 0)
                        && panic < 5000
                    {
                        panic += 1;
                        p -= 1;
                        if p < 0 {
                            p = (total - 1) as isize;
                        }
                    }
                    p += 1;
                    if p as usize == total {
                        p = 0;
                    }
                    let mut tmp = 0usize;
                    let out = hit as *mut u8;
                    while ((*text.add(p as usize)).link != 0 || (*text.add(p as usize)).c == 0)
                        && panic < 5000
                        && tmp < 80
                    {
                        panic += 1;
                        let c = (*text.add(p as usize)).c as u8;
                        if !(tmp > 0 && c == b' ' && *out.add(tmp - 1) == b' ') && c != 0 {
                            *out.add(tmp) = c;
                            tmp += 1;
                        }
                        p += 1;
                    }
                    if tmp > 0 && *out.add(tmp - 1) == b' ' {
                        *out.add(tmp - 1) = 0;
                    } else {
                        *out.add(tmp) = 0;
                    }
                    return 1;
                }
                return 0;
            }
            pos += 1;
        }
        0
    }
}

#[no_mangle]
pub extern "C" fn dd_text_lineup() {
    unsafe {
        let tmp = (textdisplayline + (MAXTEXTLINES as i32) - 1) % (MAXTEXTLINES as i32);
        if tmp != textnextline {
            textdisplayline = tmp;
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_text_pageup() {
    unsafe {
        let disp_lines = TEXTDISPLAY_SY / textdisplay_dy.max(1);
        for _ in 0..disp_lines {
            let tmp = (textdisplayline + (MAXTEXTLINES as i32) - 1) % (MAXTEXTLINES as i32);
            if tmp == textnextline {
                break;
            }
            textdisplayline = tmp;
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_text_linedown() {
    unsafe {
        let disp_lines = TEXTDISPLAY_SY / textdisplay_dy.max(1);
        let tmp = (textdisplayline + 1) % (MAXTEXTLINES as i32);
        if tmp != (textnextline + (MAXTEXTLINES as i32) - disp_lines + 1) % (MAXTEXTLINES as i32) {
            textdisplayline = tmp;
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_text_pagedown() {
    unsafe {
        let disp_lines = TEXTDISPLAY_SY / textdisplay_dy.max(1);
        for _ in 0..disp_lines {
            let tmp = (textdisplayline + 1) % (MAXTEXTLINES as i32);
            if tmp == (textnextline + (MAXTEXTLINES as i32) - disp_lines + 1) % (MAXTEXTLINES as i32)
            {
                break;
            }
            textdisplayline = tmp;
        }
    }
}
