//! Clip stack, 2D primitive/effect drawing, bitmap font derivation, and chat text buffer.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/dd.c`.

use crate::display::window::{
    dd_cfg, dd_fonts, dd_lock_ptr, dd_unlock_ptr, set_dd_fonts, view, with_dd_cfg, with_dd_stats,
};
use crate::font_data::{fonta, fontb, fontc};
use crate::util::rrand;
use crate::{
    hd_clear_frame, hd_draw_lightning, hd_draw_line, hd_draw_magic_ring, hd_draw_pixel,
    hd_draw_text, hd_draw_text_char, hd_fill_rect, hd_hud_chat_clear, hd_hud_chat_line,
    hd_shaded_rect,
};
use std::f64::consts::PI;
use std::ffi::c_char;
use std::ptr;

use crate::font_data::DdFont;

const DD_SMALL: i32 = 8;
const DD_BIG: i32 = 32;
/// Latin-1 `'°'` byte used as draw-text terminator / color escape marker.
const DDT_BYTE: u8 = 0xB0;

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

use std::cell::RefCell;

/// Clip stack, chat buffer, font, and palette state.
struct TextState {
    clipstore: [[i32; 4]; 32],
    clippos: i32,
    textfont: *mut DdFont,
    text_vec: Vec<CLetter>,
    pub textdisplay_dy: i32,
    pub textnextline: i32,
    pub textdisplayline: i32,
    pub palette: [u16; 256],
    bless_init: bool,
    bless_sin: [i32; 36],
    bless_cos: [i32; 36],
    bless_height: [i32; 200],
}

impl TextState {
    pub const fn new() -> Self {
        Self {
            clipstore: [[0; 4]; 32],
            clippos: 0,
            textfont: ptr::null_mut(),
            text_vec: Vec::new(),
            textdisplay_dy: 10,
            textnextline: 0,
            textdisplayline: 0,
            palette: [0u16; 256],
            bless_init: false,
            bless_sin: [0; 36],
            bless_cos: [0; 36],
            bless_height: [0; 200],
        }
    }
}

thread_local! {
    pub static TEXT_STATE: RefCell<TextState> = const { RefCell::new(TextState::new()) };
}

pub fn reset_clip_stack() {
    TEXT_STATE.with_borrow_mut(|ts| ts.clippos = 0);
}

#[inline]
unsafe fn active_textfont() -> *mut DdFont {
    let tf = TEXT_STATE.with_borrow(|ts| ts.textfont);
    if tf.is_null() {
        fonta.as_ptr() as *mut DdFont
    } else {
        tf
    }
}

#[inline]
fn ensure_bless_tables() {
    TEXT_STATE.with_borrow_mut(|ts| {
        if ts.bless_init {
            return;
        }
        for nr in 0..36 {
            let a = nr as f64 / 36.0 * PI * 2.0;
            ts.bless_sin[nr] = (a.sin() * 8.0) as i32;
            ts.bless_cos[nr] = (a.cos() * 16.0) as i32;
        }
        for (nr, slot) in ts.bless_height.iter_mut().enumerate() {
            let a = nr as f64 / 200.0 * PI * 2.0;
            *slot = (-20.0 + a.sin() * 20.0) as i32;
        }
        ts.bless_init = true;
    });
}

// --- Clipping ---

pub fn dd_push_clip() {
    TEXT_STATE.with_borrow_mut(|ts| {
        if ts.clippos >= 32 {
            return;
        }
        let idx = ts.clippos as usize;
        ts.clipstore[idx][0] = dd_cfg().clipsx;
        ts.clipstore[idx][1] = dd_cfg().clipsy;
        ts.clipstore[idx][2] = dd_cfg().clipex;
        ts.clipstore[idx][3] = dd_cfg().clipey;
        ts.clippos += 1;
    });
}

pub fn dd_pop_clip() {
    TEXT_STATE.with_borrow_mut(|ts| {
        if ts.clippos == 0 {
            return;
        }
        ts.clippos -= 1;
        let idx = ts.clippos as usize;
        with_dd_cfg(|cfg| {
            cfg.clipsx = ts.clipstore[idx][0];
            cfg.clipsy = ts.clipstore[idx][1];
            cfg.clipex = ts.clipstore[idx][2];
            cfg.clipey = ts.clipstore[idx][3];
        });
    });
}

pub fn dd_more_clip(sx: i32, sy: i32, ex: i32, ey: i32) {
    with_dd_cfg(|cfg| {
        if sx > cfg.clipsx {
            cfg.clipsx = sx;
        }
        if sy > cfg.clipsy {
            cfg.clipsy = sy;
        }
        if ex < cfg.clipex {
            cfg.clipex = ex;
        }
        if ey < cfg.clipey {
            cfg.clipey = ey;
        }
    });
}

// --- Primitives & Effects ---

pub fn dd_rect(sx: i32, sy: i32, ex: i32, ey: i32, color: u16) {
    hd_fill_rect(
        sx,
        sy,
        ex,
        ey,
        color,
        view().x_offset,
        view().y_offset,
        dd_cfg().clipsx,
        dd_cfg().clipsy,
        dd_cfg().clipex,
        dd_cfg().clipey,
    );
}

pub fn dd_black() {
    hd_clear_frame();
}

pub fn dd_shaded_rect(sx: i32, sy: i32, ex: i32, ey: i32) {
    hd_shaded_rect(
        sx,
        sy,
        ex,
        ey,
        view().x_offset,
        view().y_offset,
        dd_cfg().clipsx,
        dd_cfg().clipsy,
        dd_cfg().clipex,
        dd_cfg().clipey,
    );
}

pub fn dd_line(fx: i32, fy: i32, tx: i32, ty: i32, col: u16) {
    hd_draw_line(
        fx,
        fy,
        tx,
        ty,
        col,
        view().x_offset,
        view().y_offset,
        dd_cfg().clipsx,
        dd_cfg().clipsy,
        dd_cfg().clipex,
        dd_cfg().clipey,
    );
}

pub fn dd_pixel(x: i32, y: i32, col: u16) {
    hd_draw_pixel(
        x,
        y,
        col,
        view().x_offset,
        view().y_offset,
        dd_cfg().clipsx,
        dd_cfg().clipsy,
        dd_cfg().clipex,
        dd_cfg().clipey,
    );
}

pub fn dd_pixel_fast(x: i32, y: i32, col: u16, _ptr: *mut u16) {
    hd_draw_pixel(
        x,
        y,
        col,
        view().x_offset,
        view().y_offset,
        dd_cfg().clipsx,
        dd_cfg().clipsy,
        dd_cfg().clipex,
        dd_cfg().clipey,
    );
    with_dd_stats(|st| st.np_cnt += 1);
}

pub fn dd_display_strike(fx: i32, fy: i32, tx: i32, ty: i32) {
    if crate::render_cfg().shader_mode > 0 {
        hd_draw_lightning(
            fx as f32,
            fy as f32,
            tx as f32,
            ty as f32,
            view().x_offset,
            view().y_offset,
            dd_cfg().clipsx,
            dd_cfg().clipsy,
            dd_cfg().clipex,
            dd_cfg().clipey,
        );
        return;
    }
    let dx = (tx - fx).abs();
    let dy = (ty - fy).abs();
    let mx = (fx + tx) / 2 + 15 - rrand(30);
    let my = (fy + ty) / 2 + 15 - rrand(30);

    if dx >= dy {
        for d in -4i32..5 {
            let l = (4 - d.abs()) * 4;
            let col = crate::display::cache::rgb2scr_at(irgb(l, l, 31));
            dd_line(fx, fy, mx, my + d, col);
            dd_line(mx, my + d, tx, ty, col);
        }
    } else {
        for d in -4i32..5 {
            let l = (4 - d.abs()) * 4;
            let col = crate::display::cache::rgb2scr_at(irgb(l, l, 31));
            dd_line(fx, fy, mx + d, my, col);
            dd_line(mx + d, my, tx, ty, col);
        }
    }
}

pub fn dd_draw_curve(cx: i32, cy: i32, nr: i32, size: i32, col: u16) {
    unsafe {
        if crate::render_cfg().shader_mode > 0 {
            if nr == 0 {
                let r = ((col >> 10) & 31) as f32 / 31.0;
                let g = ((col >> 5) & 31) as f32 / 31.0;
                let b = (col & 31) as f32 / 31.0;
                hd_draw_magic_ring(
                    cx as f32,
                    cy as f32,
                    size as f32,
                    r,
                    g,
                    b,
                    0.88,
                    view().x_offset,
                    view().y_offset,
                    dd_cfg().clipsx,
                    dd_cfg().clipsy,
                    dd_cfg().clipex,
                    dd_cfg().clipey,
                );
            }
            return;
        }

        let mapped = crate::display::cache::rgb2scr_at(col as usize);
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
            if x >= dd_cfg().clipsx
                && y >= dd_cfg().clipsy
                && x < dd_cfg().clipex
                && y + 10 < dd_cfg().clipey
            {
                x += view().x_offset;
                y += view().y_offset;
                let base = (x + y * view().xres) as usize;
                let ptr = ptr as *mut u16;
                *ptr.add(base) = mapped;
                *ptr.add(base + (view().xres as usize) * 5) = mapped;
                *ptr.add(base + (view().xres as usize) * 10) = mapped;
            }
            n += 4;
        }

        dd_unlock_ptr();
    }
}

pub fn dd_display_pulseback(fx: i32, fy: i32, tx: i32, ty: i32) {
    {
        let dx = (tx - fx).abs();
        let dy = (ty - fy).abs();
        let mx = (fx + tx) / 2 + 15 - rrand(30);
        let my = (fy + ty) / 2 + 15 - rrand(30);

        if dx >= dy {
            for d in -4i32..5 {
                let l = (4 - d.abs()) * 4;
                let col = crate::display::cache::rgb2scr_at(irgb(l, 31, l));
                dd_line(fx, fy, mx, my + d, col);
                dd_line(mx, my + d, tx, ty, col);
            }
        } else {
            for d in -4i32..5 {
                let l = (4 - d.abs()) * 4;
                let col = crate::display::cache::rgb2scr_at(irgb(l, 31, l));
                dd_line(fx, fy, mx + d, my, col);
                dd_line(mx + d, my, tx, ty, col);
            }
        }
    }
}

pub fn dd_draw_bless_pix(mut x: i32, mut y: i32, nr: i32, color: i32, front: i32, _ptr: *mut u16) {
    let (sy, dx, dy) = TEXT_STATE.with_borrow(|ts| {
        (
            ts.bless_sin[(nr as usize) % 36],
            ts.bless_cos[(nr as usize) % 36],
            ts.bless_height[(nr as usize) % 200],
        )
    });
    if (front != 0 && sy < 0) || (front == 0 && sy >= 0) {
        return;
    }
    x += dx;
    y += sy + dy;
    if x < dd_cfg().clipsx || x >= dd_cfg().clipex || y < dd_cfg().clipsy || y >= dd_cfg().clipey {
        return;
    }
    dd_pixel_fast(x, y, color as u16, _ptr);
}

pub fn dd_draw_rain_pix(mut x: i32, mut y: i32, nr: i32, color: i32, front: i32, _ptr: *mut u16) {
    x += ((nr / 30) % 30) + 15;
    let sy = ((nr / 330) % 20) + 10;
    if (front != 0 && sy < 0) || (front == 0 && sy >= 0) {
        return;
    }
    y = y + sy - ((nr * 2) % 60) - 60;
    if x < dd_cfg().clipsx || x >= dd_cfg().clipex || y < dd_cfg().clipsy || y >= dd_cfg().clipey {
        return;
    }
    dd_pixel_fast(x, y, color as u16, _ptr);
}

pub fn dd_draw_bless(x: i32, y: i32, ticker: i32, strength: i32, front: i32) {
    {
        let start = crate::util::ticks_ms();
        ensure_bless_tables();
        let ptr = dd_lock_ptr();
        if ptr.is_null() {
            return;
        }
        let light = if ticker > 62 { 1.0 } else { ticker as f64 / 62.0 };

        let mut step = 0i32;
        while step < strength * 10 {
            for off in 0..5i32 {
                let c = 24 - off * 4;
                let cb = 31 - if off == 0 { 0 } else { 3 + (off - 1) * 4 };
                let col = crate::display::cache::rgb2scr_at(irgb(
                    (c as f64 * light) as i32,
                    (c as f64 * light) as i32,
                    (cb as f64 * light) as i32,
                ));
                dd_draw_bless_pix(x, y, ticker + step + off, col as i32, front, ptr as *mut u16);
            }
            step += 17;
        }

        dd_unlock_ptr();
        with_dd_stats(|st| st.bless_time += crate::util::ticks_ms().wrapping_sub(start) as i32);
    }
}

pub fn dd_draw_potion(x: i32, y: i32, ticker: i32, strength: i32, front: i32) {
    {
        ensure_bless_tables();
        let ptr = dd_lock_ptr();
        if ptr.is_null() {
            return;
        }
        let light = if ticker > 62 { 1.0 } else { ticker as f64 / 62.0 };

        let mut step = 0i32;
        while step < strength * 10 {
            for off in 0..5i32 {
                let cr = 31 - if off == 0 { 0 } else { 3 + (off - 1) * 4 };
                let c = 24 - off * 4;
                let col = crate::display::cache::rgb2scr_at(irgb(
                    (cr as f64 * light) as i32,
                    (c as f64 * light) as i32,
                    (c as f64 * light) as i32,
                ));
                dd_draw_bless_pix(x, y, ticker + step + off, col as i32, front, ptr as *mut u16);
            }
            step += 17;
        }

        dd_unlock_ptr();
    }
}

pub fn dd_draw_rain(x: i32, y: i32, ticker: i32, strength: i32, front: i32) {
    {
        let ptr = dd_lock_ptr();
        if ptr.is_null() {
            return;
        }
        let (c0, c1, c2) = crate::display::cache::with_rgb2scr(|pal| {
            (pal[irgb(31, 24, 16)] as i32, pal[irgb(24, 16, 8)] as i32, pal[irgb(16, 8, 0)] as i32)
        });

        let mut step = -(strength * 100);
        while step < 0 {
            dd_draw_rain_pix(x, y, -ticker + step, c0, front, ptr as *mut u16);
            dd_draw_rain_pix(x, y, -ticker + step + 1, c1, front, ptr as *mut u16);
            dd_draw_rain_pix(x, y, -ticker + step + 2, c2, front, ptr as *mut u16);
            step += 237;
        }
        dd_unlock_ptr();
    }
}

// --- Text Drawing & Metrics ---

pub fn dd_textlength(flags: i32, text_ptr: *const c_char) -> i32 {
    if text_ptr.is_null() {
        return 0;
    }
    unsafe {
        let font = if (flags & DD_SMALL) != 0 {
            fontb.as_ptr()
        } else if (flags & DD_BIG) != 0 {
            fontc.as_ptr()
        } else {
            fonta.as_ptr()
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

pub fn dd_drawtext(sx: i32, sy: i32, color: u16, flags: i32, text_ptr: *const c_char) -> i32 {
    unsafe {
        hd_draw_text(
            sx,
            sy,
            color,
            flags,
            text_ptr,
            view().x_offset,
            view().y_offset,
            dd_cfg().clipsx,
            dd_cfg().clipsy,
            dd_cfg().clipex,
            dd_cfg().clipey,
        )
    }
}

pub fn dd_drawtext_break(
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

pub fn dd_create_letter(mut rawrun: *const u8, sx: i32, sy: i32, val: i32, letter: *mut [i8; 16]) {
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

pub fn dd_create_rawrun(letter: *const [i8; 16]) -> *mut u8 {
    unsafe {
        let mut fon = [0u8; 256];
        let mut p = 0usize;
        let mut last = 0usize;

        for y in 3usize..16 {
            let mut step = 0u8;
            for x in 3usize..16 {
                if (*letter.add(y))[x] == 2 {
                    fon[p] = step;
                    p += 1;
                    last = p;
                    step = 1;
                } else {
                    step += 1;
                }
            }
            fon[p] = 254;
            p += 1;
        }
        fon[last] = 255;
        let len = last + 1;
        Box::leak(fon[..len].to_vec().into_boxed_slice()).as_mut_ptr()
    }
}

pub fn create_shade_font(src: *const DdFont, dst: *mut DdFont) {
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

pub fn create_frame_font(src: *const DdFont, dst: *mut DdFont) {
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

pub fn dd_create_font() {
    if !dd_fonts().fonta_shaded.is_null() {
        return;
    }
    let alloc_font = || -> *mut DdFont {
        Box::leak(vec![DdFont { dim: 0, raw: ptr::null() }; 128].into_boxed_slice()).as_mut_ptr()
    };
    let mut df = dd_fonts();
    df.fonta_shaded = alloc_font();
    create_shade_font(fonta.as_ptr(), df.fonta_shaded);
    df.fontb_shaded = alloc_font();
    create_shade_font(fontb.as_ptr(), df.fontb_shaded);
    df.fontc_shaded = alloc_font();
    create_shade_font(fontc.as_ptr(), df.fontc_shaded);

    df.fonta_framed = alloc_font();
    create_frame_font(fonta.as_ptr(), df.fonta_framed);
    df.fontb_framed = alloc_font();
    create_frame_font(fontb.as_ptr(), df.fontb_framed);
    df.fontc_framed = alloc_font();
    create_frame_font(fontc.as_ptr(), df.fontc_framed);
    set_dd_fonts(df);
}

// --- Chat Text Buffer ---

pub fn dd_drawtext_char(sx: i32, sy: i32, c: i32, color: u16) -> i32 {
    unsafe {
        let is_big = if std::ptr::eq(active_textfont(), fontc.as_ptr()) { 1 } else { 0 };
        hd_draw_text_char(
            sx,
            sy,
            c,
            color,
            is_big,
            view().x_offset,
            view().y_offset,
            dd_cfg().clipsx,
            dd_cfg().clipsy,
            dd_cfg().clipex,
            dd_cfg().clipey,
        )
    }
}

pub fn dd_text_len(text_ptr: *const c_char) -> i32 {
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

pub fn dd_char_len(c: c_char) -> i32 {
    unsafe {
        let tf = active_textfont();
        (*tf.add((c as u8 as usize) & 0x7f)).dim as i32
    }
}

pub fn dd_init_text() {
    crate::display::cache::with_rgb2scr(|pal| {
        TEXT_STATE.with_borrow_mut(|ts| {
            ts.text_vec = vec![CLetter { c: 0, color: 0, link: 0 }; MAXTEXTLINES * MAXTEXTLETTERS];
            ts.textfont = fonta.as_ptr() as *mut DdFont;
            let p = &mut ts.palette;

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
        });
    });
}

pub fn dd_set_textfont(nr: i32) {
    TEXT_STATE.with_borrow_mut(|ts| {
        match nr {
            0 => {
                ts.textfont = fonta.as_ptr() as *mut DdFont;
                ts.textdisplay_dy = 10;
            }
            1 => {
                ts.textfont = fontc.as_ptr() as *mut DdFont;
                ts.textdisplay_dy = 12;
            }
            _ => {}
        }
        ts.text_vec.fill(CLetter { c: 0, color: 0, link: 0 });
        ts.textnextline = 0;
        ts.textdisplayline = 0;
    });
}

pub fn dd_display_text() {
    unsafe {
        let tf = active_textfont();
        TEXT_STATE.with_borrow(|ts| {
            if ts.text_vec.is_empty() {
                return;
            }
            let pal = &ts.palette;
            let dy = ts.textdisplay_dy.max(1);
            let mut n = ts.textdisplayline;
            let mut y = TEXTDISPLAY_Y;

            while y <= TEXTDISPLAY_Y + TEXTDISPLAY_SY - dy {
                let rn = (n as usize) % MAXTEXTLINES;
                let mut x = TEXTDISPLAY_X;
                let mut pos = rn * MAXTEXTLETTERS;

                for _m in 0..MAXTEXTLETTERS {
                    let ch = ts.text_vec[pos].c;
                    if ch == 0 {
                        break;
                    }
                    if ch > 0 && ch < 32 {
                        x = (ch as i32) * 12 + TEXTDISPLAY_X;
                        let mut i = pos + 1;
                        while i < MAXTEXTLINES * MAXTEXTLETTERS {
                            let ic = ts.text_vec[i].c as u8;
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
                    x += dd_drawtext_char(x, y, ch as i32, pal[ts.text_vec[pos].color as usize]);
                    pos += 1;
                }

                n += 1;
                y += dy;
            }
        });
    }
}

pub fn dd_sync_modern_chat() {
    hd_hud_chat_clear();
    TEXT_STATE.with_borrow(|ts| {
        if ts.text_vec.is_empty() {
            return;
        }
        let pal = &ts.palette;
        let mut buf = [0u8; 256];

        let disp_lines = (TEXTDISPLAY_SY / ts.textdisplay_dy.max(1)).max(1);
        for n in ts.textdisplayline..(ts.textdisplayline + disp_lines) {
            let rn = (n as usize) % MAXTEXTLINES;
            let mut pos = rn * MAXTEXTLETTERS;
            let mut out_len = 0usize;
            let mut col565 = pal[0];

            for _m in 0..MAXTEXTLETTERS {
                if out_len >= buf.len() - 1 {
                    break;
                }
                let ch = ts.text_vec[pos].c as u8;
                if ch == 0 {
                    break;
                }
                if out_len == 0 {
                    col565 = pal[ts.text_vec[pos].color as usize];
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
                let line_s = String::from_utf8_lossy(&buf[..out_len]);
                hd_hud_chat_line(&line_s, r, g, b);
            }
        }
    });
}

pub fn dd_add_text_bytes(bytes: &[u8]) {
    let mut nul = Vec::with_capacity(bytes.len() + 1);
    for &b in bytes {
        if b == 0 {
            break;
        }
        nul.push(b);
    }
    nul.push(0);
    let ptr_c = nul.as_ptr() as *mut c_char;
    unsafe {
        let tf = active_textfont();
        let (is_empty, disp_lines) = TEXT_STATE.with_borrow(|ts| {
            (ts.text_vec.is_empty(), (TEXTDISPLAY_SY / ts.textdisplay_dy.max(1)) as usize)
        });
        if is_empty {
            return;
        }
        let total = MAXTEXTLINES * MAXTEXTLETTERS;
        let mut p = ptr_c as *const u8;
        let mut x = 0i32;
        let mut color = 0u8;
        let mut link = 0u8;
        let mut buf = [0u8; 256];

        let mut pos = TEXT_STATE.with_borrow_mut(|ts| {
            let p0 = (ts.textnextline as usize) * MAXTEXTLETTERS;
            ts.text_vec[p0..p0 + MAXTEXTLETTERS].fill(CLetter { c: 0, color: 0, link: 0 });
            p0
        });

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
            TEXT_STATE.with_borrow_mut(|ts| {
                if x + word_len >= TEXTDISPLAY_SX {
                    if (ts.textdisplayline as usize)
                        == (ts.textnextline as usize + (MAXTEXTLINES - disp_lines)) % MAXTEXTLINES
                    {
                        ts.textdisplayline = (ts.textdisplayline + 1) % (MAXTEXTLINES as i32);
                    }
                    ts.textnextline = (ts.textnextline + 1) % (MAXTEXTLINES as i32);
                    pos = (ts.textnextline as usize) * MAXTEXTLETTERS;
                    ts.text_vec[pos..pos + MAXTEXTLETTERS].fill(CLetter {
                        c: 0,
                        color: 0,
                        link: 0,
                    });
                    x = word_len;

                    for _m in 0..2 {
                        ts.text_vec[pos] = CLetter { c: 32, color, link };
                        x += (*tf.add(32)).dim as i32;
                        pos += 1;
                    }
                } else {
                    x += word_len;
                }

                for &ch in &buf[..n] {
                    ts.text_vec[pos] = CLetter { c: ch as i8, color, link };
                    pos += 1;
                }
                ts.text_vec[pos] = CLetter { c: 32, color, link };
                x += (*tf.add(32)).dim as i32;
                pos += 1;
            });
        }

        TEXT_STATE.with_borrow_mut(|ts| {
            pos = (pos + total - 1) % total;
            if ts.text_vec[pos].c == 32 {
                ts.text_vec[pos] = CLetter { c: 0, color: 0, link: 0 };
            }

            if (ts.textdisplayline as usize)
                == (ts.textnextline as usize + (MAXTEXTLINES - disp_lines)) % MAXTEXTLINES
            {
                ts.textdisplayline = (ts.textdisplayline + 1) % (MAXTEXTLINES as i32);
            }
            ts.textnextline = (ts.textnextline + 1) % (MAXTEXTLINES as i32);
            if ts.textnextline == ts.textdisplayline {
                ts.textdisplayline = (ts.textdisplayline + 1) % (MAXTEXTLINES as i32);
            }
        });
    }
}

pub fn dd_text_init_done() -> i32 {
    TEXT_STATE.with_borrow(|ts| (!ts.text_vec.is_empty()) as i32)
}

/// Snapshot up to `max_lines` most recent non-empty chat lines (oldest -> newest)
/// with the distinct `CLetter.color` codes present on each line.
pub fn recent_chat_lines(max_lines: usize) -> Vec<(String, Vec<u8>)> {
    if max_lines == 0 {
        return Vec::new();
    }
    TEXT_STATE.with_borrow(|ts| {
        if ts.text_vec.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut line_idx = (ts.textnextline as usize + MAXTEXTLINES - 1) % MAXTEXTLINES;
        for _ in 0..MAXTEXTLINES {
            if out.len() >= max_lines {
                break;
            }
            let base = line_idx * MAXTEXTLETTERS;
            let mut text = String::new();
            let mut colors = Vec::new();
            for offset in 0..MAXTEXTLETTERS {
                let cell = ts.text_vec[base + offset];
                if cell.c == 0 {
                    break;
                }
                let byte = cell.c as u8;
                if byte >= 32 {
                    text.push(byte as char);
                    if !colors.contains(&cell.color) {
                        colors.push(cell.color);
                    }
                }
            }
            if text.is_empty() {
                break;
            }
            out.push((text, colors));
            line_idx = (line_idx + MAXTEXTLINES - 1) % MAXTEXTLINES;
        }
        out.reverse();
        out
    })
}

pub fn dd_scantext(x: i32, y: i32, hit: *mut c_char) -> i32 {
    if hit.is_null() {
        return 0;
    }
    unsafe {
        if x < TEXTDISPLAY_X || y < TEXTDISPLAY_Y {
            return 0;
        }
        if x > TEXTDISPLAY_X + TEXTDISPLAY_SX || y > TEXTDISPLAY_Y + TEXTDISPLAY_SY {
            return 0;
        }

        let tf = active_textfont();
        TEXT_STATE.with_borrow(|ts| {
            if ts.text_vec.is_empty() {
                return 0;
            }
            let dy = ts.textdisplay_dy.max(1);
            let n = (((y - TEXTDISPLAY_Y) / dy) + ts.textdisplayline) as usize % MAXTEXTLINES;
            let total = MAXTEXTLINES * MAXTEXTLETTERS;
            let mut pos = n * MAXTEXTLETTERS;
            let mut dx = 0i32;

            for _m in 0..MAXTEXTLETTERS {
                let ch = ts.text_vec[pos].c;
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
                    if ts.text_vec[pos].link != 0 {
                        let mut panic = 0i32;
                        let mut p = pos as isize;
                        while (ts.text_vec[p as usize].link != 0 || ts.text_vec[p as usize].c == 0)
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
                        while (ts.text_vec[p as usize].link != 0 || ts.text_vec[p as usize].c == 0)
                            && panic < 5000
                            && tmp < 80
                        {
                            panic += 1;
                            let c = ts.text_vec[p as usize].c as u8;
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
        })
    }
}

pub fn dd_text_lineup() {
    TEXT_STATE.with_borrow_mut(|ts| {
        let tmp = (ts.textdisplayline + (MAXTEXTLINES as i32) - 1) % (MAXTEXTLINES as i32);
        if tmp != ts.textnextline {
            ts.textdisplayline = tmp;
        }
    });
}

pub fn dd_text_pageup() {
    TEXT_STATE.with_borrow_mut(|ts| {
        let disp_lines = TEXTDISPLAY_SY / ts.textdisplay_dy.max(1);
        for _ in 0..disp_lines {
            let tmp = (ts.textdisplayline + (MAXTEXTLINES as i32) - 1) % (MAXTEXTLINES as i32);
            if tmp == ts.textnextline {
                break;
            }
            ts.textdisplayline = tmp;
        }
    });
}

pub fn dd_text_linedown() {
    TEXT_STATE.with_borrow_mut(|ts| {
        let disp_lines = TEXTDISPLAY_SY / ts.textdisplay_dy.max(1);
        let tmp = (ts.textdisplayline + 1) % (MAXTEXTLINES as i32);
        if tmp != (ts.textnextline + (MAXTEXTLINES as i32) - disp_lines + 1) % (MAXTEXTLINES as i32)
        {
            ts.textdisplayline = tmp;
        }
    });
}

pub fn dd_text_pagedown() {
    TEXT_STATE.with_borrow_mut(|ts| {
        let disp_lines = TEXTDISPLAY_SY / ts.textdisplay_dy.max(1);
        for _ in 0..disp_lines {
            let tmp = (ts.textdisplayline + 1) % (MAXTEXTLINES as i32);
            if tmp
                == (ts.textnextline + (MAXTEXTLINES as i32) - disp_lines + 1)
                    % (MAXTEXTLINES as i32)
            {
                break;
            }
            ts.textdisplayline = tmp;
        }
    });
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
