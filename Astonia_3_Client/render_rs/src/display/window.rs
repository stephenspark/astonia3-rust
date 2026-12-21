//! Win32 window viewport, resize, borderless fullscreen, widescreen cycling, surface stubs,
//! and `dd_init`/`dd_exit`/`dd_flip` bridge into the `wgpu` renderer.
//! Direct ABI-compatible port of the remaining section of `Astonia_3_Client/moac/dd.c`.

use crate::{hd_init_window, hd_present, hd_resize, hd_set_viewport, hd_shutdown};
use crate::platform;
use std::ffi::{c_char, c_void};
use std::io::Write;
use std::ptr;

use crate::display::cache::{dd_init_cache, CACHE};
use crate::display::text::{dd_black, dd_create_font, dd_init_text, TEXT_STATE};
use crate::font_data::DdFont;
use crate::sprite_loader::gfx_init;
use crate::gui::layout::gui_update_top_layout;
use crate::hd_spawn_popup;

const RGBM_R5G6B5: i32 = 0;
const DD_VID32MB: i32 = 0xFFFD;

#[repr(C)]
#[derive(Copy, Clone)]
struct Rect2D {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct CSurfaceInfo {
    pub width: u16,
    pub height: u16,
    pub tiles: u16,
    pub xres: u16,
    pub yres: u16,
    pub surface_type: u8,
}

// Exported globals previously owned by `dd.c`
/// Display, scaling, lighting, and active clip-rect state.
#[derive(Copy, Clone)]
pub struct DdConfig {
    pub usesysmem: i32,
    pub usealpha: i32,
    pub windowed: i32,
    pub scale: i32,
    pub maxtile: i32,
    pub gamma: i32,
    pub lighteffect: i32,
    pub newlight: i32,
    pub usevidmem: i32,
    pub rgbm: i32,
    pub clipsx: i32,
    pub clipsy: i32,
    pub clipex: i32,
    pub clipey: i32,
}

impl DdConfig {
    pub const fn new() -> Self {
        Self {
            usesysmem: 0, usealpha: 1, windowed: 1, scale: 1,
            maxtile: DD_VID32MB, gamma: 8, lighteffect: 16, newlight: 0,
            usevidmem: 0, rgbm: -1, clipsx: 0, clipsy: 0, clipex: 0, clipey: 0,
        }
    }
}

/// Frame performance counters and timing accumulators.
#[derive(Copy, Clone)]
pub struct DdStats {
    pub dd_tick: i32,
    pub dderr: [u8; 256],
    pub vc_cnt: i32, pub sc_cnt: i32, pub ap_cnt: i32, pub np_cnt: i32,
    pub tp_cnt: i32, pub vm_cnt: i32, pub sm_cnt: i32,
    pub vc_time: i32, pub ap_time: i32, pub tp_time: i32, pub sc_time: i32,
    pub vm_time: i32, pub bless_time: i32, pub vi_time: i32, pub im_time: i32,
    pub ddcs_used: i32, pub ddcs_total: i32, pub dd_vidmeminuse: i32,
}

impl DdStats {
    pub const fn new() -> Self {
        Self {
            dd_tick: 0,
            dderr: [0u8; 256],
            vc_cnt: 0, sc_cnt: 0, ap_cnt: 0, np_cnt: 0,
            tp_cnt: 0, vm_cnt: 0, sm_cnt: 0,
            vc_time: 0, ap_time: 0, tp_time: 0, sc_time: 0,
            vm_time: 0, bless_time: 0, vi_time: 0, im_time: 0,
            ddcs_used: 0, ddcs_total: 0, dd_vidmeminuse: 0,
        }
    }
}

/// Logical viewport dimensions, offsets, and pixel format masks.
#[allow(non_snake_case)]
#[derive(Copy, Clone)]
pub struct ViewState {
    pub xres: i32,
    pub yres: i32,
    pub XRES: i32,
    pub YRES: i32,
    pub x_offset: i32,
    pub y_offset: i32,
    pub x_max: i32,
    pub y_max: i32,
    pub BPP: u32,
    pub R_MASK: u32,
    pub G_MASK: u32,
    pub B_MASK: u32,
    pub D_MASK: u32,
}

impl ViewState {
    pub const fn new() -> Self {
        Self {
            xres: 0,
            yres: 0,
            XRES: 0,
            YRES: 0,
            x_offset: 0,
            y_offset: 0,
            x_max: 0,
            y_max: 0,
            BPP: 0,
            R_MASK: 0,
            G_MASK: 0,
            B_MASK: 0,
            D_MASK: 0,
        }
    }
}

/// Private window, backbuffer, and fullscreen state.
struct WinState {
    ddbs_pixels: Vec<u16>,
    ddbs_ready: bool,
    gpu_ready: bool,
    win_w: i32,
    win_h: i32,
    dst_rect: Rect2D,
    fullscreen: bool,
}

impl WinState {
    const fn new() -> Self {
        Self {
            ddbs_pixels: Vec::new(),
            ddbs_ready: false,
            gpu_ready: false,
            win_w: 0,
            win_h: 0,
            dst_rect: Rect2D {
                x: 0,
                y: 0,
                w: 800,
                h: 600,
            },
            fullscreen: false,
        }
    }
}

pub static mut DD_CFG: DdConfig = DdConfig::new();
pub static mut DD_STATS: DdStats = DdStats::new();
pub static mut VIEW: ViewState = ViewState::new();
static mut WIN: WinState = WinState::new();

/// Derived shaded and framed font pointers initialized in dd_init_text.
pub struct DdFonts {
    pub fonta_shaded: *mut DdFont,
    pub fonta_framed: *mut DdFont,
    pub fontb_shaded: *mut DdFont,
    pub fontb_framed: *mut DdFont,
    pub fontc_shaded: *mut DdFont,
    pub fontc_framed: *mut DdFont,
}

pub static mut DD_FONTS: DdFonts = DdFonts {
    fonta_shaded: ptr::null_mut(),
    fonta_framed: ptr::null_mut(),
    fontb_shaded: ptr::null_mut(),
    fontb_framed: ptr::null_mut(),
    fontc_shaded: ptr::null_mut(),
    fontc_framed: ptr::null_mut(),
};


#[inline]
unsafe fn dd_error(txt: &str, err: i32) -> i32 {
    let dst = &mut *(&raw mut DD_STATS.dderr);
    let mut w = &mut dst[..255];
    let _ = write!(w, "{} ({})", txt, err);
    let len = 255 - w.len();
    dst[len] = 0;
    let msg = std::str::from_utf8(&dst[..len]).unwrap_or("");
    crate::log_fail!("{}", msg);
    -1
}

fn compute_dst_rect(cw: i32, ch: i32, xres: i32, yres: i32) -> Rect2D {
    let sx = cw as f64 / xres as f64;
    let sy = ch as f64 / yres as f64;
    let s = sx.min(sy);
    let dw = ((xres as f64 * s + 0.5) as i32).clamp(1, cw);
    let dh = ((yres as f64 * s + 0.5) as i32).clamp(1, ch);
    Rect2D {
        x: (cw - dw) / 2,
        y: (ch - dh) / 2,
        w: dw,
        h: dh,
    }
}

fn compute_viewport_size(cw: i32, ch: i32, widescreen: bool, view_scale: f32, modern_hud: bool) -> (i32, i32) {
    if !widescreen || cw <= 0 || ch <= 0 {
        return (800, 600);
    }
    let sc = view_scale.clamp(1.0, 2.5) as f64;
    let min_h = if modern_hud { 540.0 } else { 600.0 };
    let max_w = 1360.0;
    let max_h = 670.0;
    let mut fw = cw as f64 / sc;
    let mut fh = ch as f64 / sc;

    if fw < 800.0 {
        let k = 800.0 / fw;
        fw *= k;
        fh *= k;
    }
    if fh < min_h {
        let k = min_h / fh;
        fw *= k;
        fh *= k;
    }
    if fw > max_w {
        let k = max_w / fw;
        fw *= k;
        fh *= k;
    }
    if fh > max_h {
        let k = max_h / fh;
        fw *= k;
        fh *= k;
    }

    let w = (((fw + 0.5) as i32) & !1).clamp(800, max_w as i32);
    let h = (((fh + 0.5) as i32) & !1).clamp(min_h as i32, max_h as i32);
    (w, h)
}

unsafe fn dd_update_dst_rect(cw: i32, ch: i32) {
    if cw <= 0 || ch <= 0 || VIEW.XRES <= 0 || VIEW.YRES <= 0 {
        return;
    }
    WIN.dst_rect = compute_dst_rect(cw, ch, VIEW.XRES, VIEW.YRES);
}

unsafe fn dd_apply_viewport(cw: i32, ch: i32) {
    let (new_w, new_h) = compute_viewport_size(
        cw,
        ch,
        crate::RENDER_CFG.widescreen != 0,
        crate::RENDER_CFG.view_scale,
        crate::RENDER_CFG.modern_hud != 0,
    );

    if new_w != VIEW.XRES || new_h != VIEW.YRES {
        VIEW.XRES = new_w;
        VIEW.YRES = new_h;
        VIEW.xres = VIEW.XRES;
        VIEW.yres = VIEW.YRES;
        if WIN.ddbs_ready {
            let need = (VIEW.XRES * VIEW.YRES) as usize;
            let px = &mut *(&raw mut WIN.ddbs_pixels);
            if need > px.len() {
                px.resize(need, 0);
            }
        }
    }

    crate::RENDER_CFG.widescreen_dx = VIEW.XRES - 800;
    crate::RENDER_CFG.widescreen_dy = VIEW.YRES - 600;
    VIEW.x_offset = crate::RENDER_CFG.widescreen_dx / 2;
    VIEW.y_offset = if crate::RENDER_CFG.modern_hud != 0 {
        (VIEW.YRES / 2) - 270
    } else {
        crate::RENDER_CFG.widescreen_dy
    };

    TEXT_STATE.clippos = 0;
    DD_CFG.clipsx = -VIEW.x_offset;
    DD_CFG.clipsy = -VIEW.y_offset;
    DD_CFG.clipex = VIEW.XRES - VIEW.x_offset;
    DD_CFG.clipey = VIEW.YRES - VIEW.y_offset;
    gui_update_top_layout();
}

unsafe fn dd_resize_gpu(cw: i32, ch: i32) -> i32 {
    if !platform::has_window() || VIEW.XRES <= 0 || VIEW.YRES <= 0 {
        return -1;
    }
    if cw <= 0 || ch <= 0 {
        return 0;
    }
    if crate::RENDER_CFG.widescreen != 0 {
        dd_apply_viewport(cw, ch);
    }
    dd_update_dst_rect(cw, ch);
    WIN.win_w = cw;
    WIN.win_h = ch;
    if WIN.gpu_ready {
        hd_resize(cw, ch);
        let r = WIN.dst_rect;
        hd_set_viewport(r.x, r.y, r.w, r.h, VIEW.XRES, VIEW.YRES);
    }
    0
}

pub fn dd_on_resize(w: i32, h: i32) {
    unsafe {
        if w <= 0 || h <= 0 || !WIN.ddbs_ready {
            return;
        }
        if w == WIN.win_w && h == WIN.win_h {
            return;
        }
        dd_resize_gpu(w, h);
    }
}

pub fn dd_window_to_logical(wx: i32, wy: i32, lx: *mut i32, ly: *mut i32) {
    unsafe {
        let r = WIN.dst_rect;
        if r.w <= 0 || r.h <= 0 || VIEW.XRES <= 0 || VIEW.YRES <= 0 {
            if !lx.is_null() {
                *lx = wx;
            }
            if !ly.is_null() {
                *ly = wy;
            }
            return;
        }
        let x = (((wx - r.x) * VIEW.XRES) / r.w).clamp(0, VIEW.XRES - 1);
        let y = (((wy - r.y) * VIEW.YRES) / r.h).clamp(0, VIEW.YRES - 1);
        if !lx.is_null() {
            *lx = x;
        }
        if !ly.is_null() {
            *ly = y;
        }
    }
}

pub fn dd_logical_to_window(lx: i32, ly: i32, wx: *mut i32, wy: *mut i32) {
    unsafe {
        let r = WIN.dst_rect;
        if r.w <= 0 || r.h <= 0 || VIEW.XRES <= 0 || VIEW.YRES <= 0 {
            if !wx.is_null() {
                *wx = lx;
            }
            if !wy.is_null() {
                *wy = ly;
            }
            return;
        }
        if !wx.is_null() {
            *wx = r.x + (lx * r.w) / VIEW.XRES;
        }
        if !wy.is_null() {
            *wy = r.y + (ly * r.h) / VIEW.YRES;
        }
    }
}

pub fn dd_toggle_fullscreen() {
    unsafe {
        if !platform::has_window() {
            return;
        }
        WIN.fullscreen = !WIN.fullscreen;
        DD_CFG.windowed = if WIN.fullscreen { 0 } else { 1 };
        platform::set_fullscreen(WIN.fullscreen);
    }
}

pub fn dd_toggle_widescreen() {
    unsafe {
        crate::RENDER_CFG.widescreen = match crate::RENDER_CFG.widescreen {
            1 => 2,
            2 => 3,
            3 => 0,
            _ => 1,
        };
        let (mut cw, mut ch) = platform::inner_size();
        dd_apply_viewport(cw, ch);

        if platform::has_window() && !WIN.fullscreen && crate::RENDER_CFG.widescreen != 1 {
            platform::set_inner_size(VIEW.XRES * DD_CFG.scale, VIEW.YRES * DD_CFG.scale);
            let (nw, nh) = platform::inner_size();
            if nw > 0 && nh > 0 {
                cw = nw;
                ch = nh;
            }
        }

        dd_update_dst_rect(cw, ch);
        WIN.win_w = cw;
        WIN.win_h = ch;
        if WIN.gpu_ready {
            hd_resize(cw, ch);
            let r = WIN.dst_rect;
            hd_set_viewport(r.x, r.y, r.w, r.h, VIEW.XRES, VIEW.YRES);
        }

        let xr = VIEW.XRES;
        let yr = VIEW.YRES;
        let mut buf = [0u8; 96];
        let mut w = &mut buf[..95];
        let _ = write!(w, "Aspect Ratio: {}x{}", xr, yr);
        let len = 95 - w.len();
        buf[len] = 0;
        hd_spawn_popup(buf.as_ptr() as *const c_char, 130, 235, 255, xr / 2 - 75, 58);
    }
}

pub fn dd_get_client_info(_ci: *mut c_void) {
    // Legacy DirectDraw surface telemetry (DD_STATS.ddcs_used is always 0 on wgpu)
}

pub fn dd_init(width: i32, height: i32) -> i32 {
    unsafe {
        VIEW.XRES = if width != 0 { width } else { 800 };
        VIEW.YRES = if height != 0 { height } else { 600 };
        VIEW.xres = VIEW.XRES;
        VIEW.yres = VIEW.YRES;
        VIEW.BPP = 16;
        VIEW.R_MASK = 0xF800;
        VIEW.G_MASK = 0x07E0;
        VIEW.B_MASK = 0x001F;
        VIEW.D_MASK = 0xE79C;
        DD_CFG.rgbm = RGBM_R5G6B5;
        DD_CFG.usevidmem = 0;
        DD_CFG.usesysmem = 1;
        DD_STATS.ddcs_used = 0;
        DD_STATS.ddcs_total = 0;
        DD_STATS.dd_vidmeminuse = 0;
        WIN.fullscreen = DD_CFG.windowed == 0;

        WIN.ddbs_pixels = vec![0u16; (VIEW.XRES * VIEW.YRES) as usize];
        WIN.ddbs_ready = true;

        let (raw_w, raw_h) = platform::inner_size();
        let cw = if raw_w > 0 {
            raw_w
        } else {
            VIEW.XRES * DD_CFG.scale
        };
        let ch = if raw_h > 0 {
            raw_h
        } else {
            VIEW.YRES * DD_CFG.scale
        };

        if dd_init_cache() == -1 {
            return -1;
        }

        dd_apply_viewport(cw, ch);
        dd_update_dst_rect(cw, ch);
        let xr = VIEW.XRES;
        let yr = VIEW.YRES;
        crate::log_note!(
            "Rust wgpu renderer starting {} ({}x{} logical, {}x{} window)",
            if DD_CFG.windowed != 0 {
                "WINDOWED"
            } else {
                "BORDERLESS FULLSCREEN"
            },
            xr,
            yr,
            cw,
            ch,
        );
        WIN.win_w = cw;
        WIN.win_h = ch;
        let Some(win) = platform::window_arc() else {
            return dd_error("hd_init_window(no window)", -1);
        };
        if hd_init_window(win, cw, ch, CACHE.max_systemcache) != 0 {
            return dd_error("hd_init_window(wgpu)", -1);
        }
        WIN.gpu_ready = true;
        let r = WIN.dst_rect;
        hd_set_viewport(r.x, r.y, r.w, r.h, VIEW.XRES, VIEW.YRES);

        TEXT_STATE.clippos = 0;
        DD_CFG.clipsx = -VIEW.x_offset;
        DD_CFG.clipsy = -VIEW.y_offset;
        DD_CFG.clipex = VIEW.XRES - VIEW.x_offset;
        DD_CFG.clipey = VIEW.YRES - VIEW.y_offset;

        gfx_init();
        dd_create_font();
        dd_init_text();
        dd_black();
        0
    }
}

pub fn dd_exit() -> i32 {
    unsafe {
        DD_STATS.ddcs_used = 0;
        DD_STATS.ddcs_total = 0;
        WIN.gpu_ready = false;
        hd_shutdown();
        let px = &mut *(&raw mut WIN.ddbs_pixels);
        px.clear();
        px.shrink_to_fit();
        WIN.ddbs_ready = false;
        DD_STATS.dd_vidmeminuse = 0;
        0
    }
}

pub fn dd_lock_ptr() -> *mut c_void {
    unsafe {
        let px = &mut *(&raw mut WIN.ddbs_pixels);
        if !WIN.ddbs_ready || px.is_empty() {
            ptr::null_mut()
        } else {
            px.as_mut_ptr() as *mut c_void
        }
    }
}

pub fn dd_unlock_ptr() -> i32 {
    0
}

pub fn dd_flip() {
    unsafe {
        if !WIN.ddbs_ready || (*(&raw const WIN.ddbs_pixels)).is_empty() || !platform::has_window() {
            return;
        }
        let (cw, ch) = platform::inner_size();
        if cw <= 0 || ch <= 0 || !WIN.gpu_ready {
            return;
        }
        if crate::RENDER_CFG.viewport_dirty != 0 {
            crate::RENDER_CFG.viewport_dirty = 0;
            dd_apply_viewport(cw, ch);
            dd_update_dst_rect(cw, ch);
            let r = WIN.dst_rect;
            hd_set_viewport(r.x, r.y, r.w, r.h, VIEW.XRES, VIEW.YRES);
        }
        if cw != WIN.win_w || ch != WIN.win_h {
            if dd_resize_gpu(cw, ch) != 0 {
                return;
            }
        }
        dd_update_dst_rect(cw, ch);
        let r = WIN.dst_rect;
        hd_set_viewport(r.x, r.y, r.w, r.h, VIEW.XRES, VIEW.YRES);
        hd_present();
    }
}

pub fn dd_islost() -> i32 {
    0
}

pub fn dd_restore() -> i32 {
    0
}

pub fn vid_init() {}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;
