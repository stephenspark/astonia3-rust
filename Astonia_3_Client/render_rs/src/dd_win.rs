//! Win32 window viewport, resize, borderless fullscreen, widescreen cycling, surface stubs,
//! and `dd_init`/`dd_exit`/`dd_flip` bridge into the `wgpu` renderer.
//! Direct ABI-compatible port of the remaining section of `Astonia_3_Client/moac/dd.c`.

use std::ffi::{c_char, c_void};
use std::io::Write;
use std::ptr;

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRect, GetClientRect, GetSystemMetrics, GetWindowLongW, GetWindowPlacement,
    SetWindowLongW, SetWindowPlacement, SetWindowPos, SystemParametersInfoW, GWL_EXSTYLE,
    GWL_STYLE, HWND_TOP, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    WINDOWPLACEMENT, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};

use crate::dd_cache::{dd_init_cache, max_systemcache};
use crate::dd_text::{clippos, dd_black, dd_create_font, dd_init_text};
use crate::font_data::DdFont;
use crate::gfx::gfx_init;
use crate::gui_layout::gui_update_top_layout;
use crate::hd_spawn_popup;

const MEM_GLOB: i32 = 3;
const RGBM_R5G6B5: i32 = 0;
const DDCS_MAX: usize = 32;
const DD_VID32MB: i32 = 0xFFFD;

#[repr(C)]
pub struct DdSurface {
    pub w: i32,
    pub h: i32,
    pub pixels: *mut u16,
}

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
#[no_mangle]
pub static mut dd_usesysmem: i32 = 0;
#[no_mangle]
pub static mut dd_usealpha: i32 = 1;
#[no_mangle]
pub static mut dd_windowed: i32 = 1;
#[no_mangle]
pub static mut dd_scale: i32 = 1;
#[no_mangle]
pub static mut dd_maxtile: i32 = DD_VID32MB;
#[no_mangle]
pub static mut dd_gamma: i32 = 8;
#[no_mangle]
pub static mut dd_lighteffect: i32 = 16;
#[no_mangle]
pub static mut newlight: i32 = 0;
#[no_mangle]
pub static mut XRES: i32 = 0;
#[no_mangle]
pub static mut YRES: i32 = 0;
#[no_mangle]
pub static mut dd_usevidmem: i32 = 0;
#[no_mangle]
pub static mut dderr: [u8; 256] = [0u8; 256];
#[no_mangle]
pub static mut BPP: u32 = 0;
#[no_mangle]
pub static mut R_MASK: u32 = 0;
#[no_mangle]
pub static mut G_MASK: u32 = 0;
#[no_mangle]
pub static mut B_MASK: u32 = 0;
#[no_mangle]
pub static mut D_MASK: u32 = 0;
#[no_mangle]
pub static mut x_offset: i32 = 0;
#[no_mangle]
pub static mut y_offset: i32 = 0;
#[no_mangle]
pub static mut x_max: i32 = 0;
#[no_mangle]
pub static mut y_max: i32 = 0;
#[no_mangle]
pub static mut vc_cnt: i32 = 0;
#[no_mangle]
pub static mut sc_cnt: i32 = 0;
#[no_mangle]
pub static mut ap_cnt: i32 = 0;
#[no_mangle]
pub static mut np_cnt: i32 = 0;
#[no_mangle]
pub static mut tp_cnt: i32 = 0;
#[no_mangle]
pub static mut vm_cnt: i32 = 0;
#[no_mangle]
pub static mut sm_cnt: i32 = 0;
#[no_mangle]
pub static mut vc_time: i32 = 0;
#[no_mangle]
pub static mut ap_time: i32 = 0;
#[no_mangle]
pub static mut tp_time: i32 = 0;
#[no_mangle]
pub static mut sc_time: i32 = 0;
#[no_mangle]
pub static mut vm_time: i32 = 0;
#[no_mangle]
pub static mut bless_time: i32 = 0;
#[no_mangle]
pub static mut vi_time: i32 = 0;
#[no_mangle]
pub static mut im_time: i32 = 0;
#[no_mangle]
pub static mut rgbm: i32 = -1;
#[no_mangle]
pub static mut xres: i32 = 0;
#[no_mangle]
pub static mut yres: i32 = 0;
#[no_mangle]
pub static mut dd_tick: i32 = 0;
#[no_mangle]
pub static mut ddcs_usemem: [i32; DDCS_MAX] = [0; DDCS_MAX];
#[no_mangle]
pub static mut ddcs_used: i32 = 0;
#[no_mangle]
pub static mut ddcs_xres: [i32; DDCS_MAX] = [0; DDCS_MAX];
#[no_mangle]
pub static mut ddcs_yres: [i32; DDCS_MAX] = [0; DDCS_MAX];
#[no_mangle]
pub static mut ddcs_xmax: [i32; DDCS_MAX] = [0; DDCS_MAX];
#[no_mangle]
pub static mut ddcs_ymax: [i32; DDCS_MAX] = [0; DDCS_MAX];
#[no_mangle]
pub static mut ddcs_tdx: [i32; DDCS_MAX] = [0; DDCS_MAX];
#[no_mangle]
pub static mut ddcs_tdy: [i32; DDCS_MAX] = [0; DDCS_MAX];
#[no_mangle]
pub static mut ddcs_tiles: [i32; DDCS_MAX] = [0; DDCS_MAX];
#[no_mangle]
pub static mut ddcs_total: i32 = 0;
#[no_mangle]
pub static mut dd_vidmeminuse: i32 = 0;
#[no_mangle]
pub static mut fonta_shaded: *mut DdFont = ptr::null_mut();
#[no_mangle]
pub static mut fonta_framed: *mut DdFont = ptr::null_mut();
#[no_mangle]
pub static mut fontb_shaded: *mut DdFont = ptr::null_mut();
#[no_mangle]
pub static mut fontb_framed: *mut DdFont = ptr::null_mut();
#[no_mangle]
pub static mut fontc_shaded: *mut DdFont = ptr::null_mut();
#[no_mangle]
pub static mut fontc_framed: *mut DdFont = ptr::null_mut();

#[no_mangle]
pub static mut clipsx: i32 = 0;
#[no_mangle]
pub static mut clipsy: i32 = 0;
#[no_mangle]
pub static mut clipex: i32 = 0;
#[no_mangle]
pub static mut clipey: i32 = 0;

static mut DDBS: *mut DdSurface = ptr::null_mut();
static mut DDBS_CAP: i32 = 0;
static mut GPU_READY: bool = false;
static mut WIN_W: i32 = 0;
static mut WIN_H: i32 = 0;
static mut DST_RECT: Rect2D = Rect2D {
    x: 0,
    y: 0,
    w: 800,
    h: 600,
};
static mut FULLSCREEN: bool = false;
static mut SAVED_STYLE: i32 = 0;
static mut SAVED_EXSTYLE: i32 = 0;
static mut SAVED_WP: WINDOWPLACEMENT = WINDOWPLACEMENT {
    length: 0,
    flags: 0,
    showCmd: 0,
    ptMinPosition: windows_sys::Win32::Foundation::POINT { x: 0, y: 0 },
    ptMaxPosition: windows_sys::Win32::Foundation::POINT { x: 0, y: 0 },
    rcNormalPosition: RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    },
};

extern "C" {
    static mainwnd: HWND;

    fn xcalloc(size: i32, typ: i32) -> *mut c_void;
    fn xrealloc(ptr: *mut c_void, size: i32, typ: i32) -> *mut c_void;
    fn xfree(ptr: *mut c_void);

    fn hd_init(hwnd: *mut c_void, w: i32, h: i32, max_sc: i32) -> i32;
    fn hd_shutdown();
    fn hd_resize(w: i32, h: i32);
    fn hd_set_viewport(dx: i32, dy: i32, dw: i32, dh: i32, lw: i32, lh: i32);
    fn hd_present();
}

#[inline]
unsafe fn dd_error(txt: &str, err: i32) -> i32 {
    let dst = &mut *(&raw mut dderr);
    let mut w = &mut dst[..255];
    let _ = write!(w, "{} ({})", txt, err);
    let len = 255 - w.len();
    dst[len] = 0;
    let msg = std::str::from_utf8(&dst[..len]).unwrap_or("");
    crate::log_fail!("{}", msg);
    -1
}

unsafe fn dd_update_dst_rect(cw: i32, ch: i32) {
    if cw <= 0 || ch <= 0 || XRES <= 0 || YRES <= 0 {
        return;
    }
    let sx = cw as f64 / XRES as f64;
    let sy = ch as f64 / YRES as f64;
    let s = sx.min(sy);
    let dw = ((XRES as f64 * s + 0.5) as i32).clamp(1, cw);
    let dh = ((YRES as f64 * s + 0.5) as i32).clamp(1, ch);
    DST_RECT = Rect2D {
        x: (cw - dw) / 2,
        y: (ch - dh) / 2,
        w: dw,
        h: dh,
    };
}

unsafe fn dd_apply_viewport(cw: i32, ch: i32) {
    let (new_w, new_h) = if crate::hd_widescreen != 0 && cw > 0 && ch > 0 {
        let sc = crate::hd_view_scale.clamp(1.0, 2.5) as f64;
        let min_h = if crate::hd_modern_hud != 0 { 540.0 } else { 600.0 };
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
    } else {
        (800, 600)
    };

    if new_w != XRES || new_h != YRES {
        XRES = new_w;
        YRES = new_h;
        xres = XRES;
        yres = YRES;
        if !DDBS.is_null() {
            let need = XRES * YRES;
            if DDBS_CAP == 0 {
                DDBS_CAP = (*DDBS).w * (*DDBS).h;
            }
            if need > DDBS_CAP {
                (*DDBS).pixels = xrealloc(
                    (*DDBS).pixels as *mut c_void,
                    need * std::mem::size_of::<u16>() as i32,
                    MEM_GLOB,
                ) as *mut u16;
                DDBS_CAP = need;
            }
            (*DDBS).w = XRES;
            (*DDBS).h = YRES;
        }
    }

    crate::hd_widescreen_dx = XRES - 800;
    crate::hd_widescreen_dy = YRES - 600;
    x_offset = crate::hd_widescreen_dx / 2;
    y_offset = if crate::hd_modern_hud != 0 {
        (YRES / 2) - 270
    } else {
        crate::hd_widescreen_dy
    };

    clippos = 0;
    clipsx = -x_offset;
    clipsy = -y_offset;
    clipex = XRES - x_offset;
    clipey = YRES - y_offset;
    gui_update_top_layout();
}

unsafe fn dd_resize_gpu(cw: i32, ch: i32) -> i32 {
    if mainwnd.is_null() || XRES <= 0 || YRES <= 0 {
        return -1;
    }
    if cw <= 0 || ch <= 0 {
        return 0;
    }
    if crate::hd_widescreen != 0 {
        dd_apply_viewport(cw, ch);
    }
    dd_update_dst_rect(cw, ch);
    WIN_W = cw;
    WIN_H = ch;
    if GPU_READY {
        hd_resize(cw, ch);
        let r = DST_RECT;
        hd_set_viewport(r.x, r.y, r.w, r.h, XRES, YRES);
    }
    0
}

#[no_mangle]
pub extern "C" fn dd_on_resize(w: i32, h: i32) {
    unsafe {
        if w <= 0 || h <= 0 || DDBS.is_null() {
            return;
        }
        if w == WIN_W && h == WIN_H {
            return;
        }
        dd_resize_gpu(w, h);
    }
}

#[no_mangle]
pub extern "C" fn dd_window_to_logical(wx: i32, wy: i32, lx: *mut i32, ly: *mut i32) {
    unsafe {
        let r = DST_RECT;
        if r.w <= 0 || r.h <= 0 || XRES <= 0 || YRES <= 0 {
            if !lx.is_null() {
                *lx = wx;
            }
            if !ly.is_null() {
                *ly = wy;
            }
            return;
        }
        let x = (((wx - r.x) * XRES) / r.w).clamp(0, XRES - 1);
        let y = (((wy - r.y) * YRES) / r.h).clamp(0, YRES - 1);
        if !lx.is_null() {
            *lx = x;
        }
        if !ly.is_null() {
            *ly = y;
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_logical_to_window(lx: i32, ly: i32, wx: *mut i32, wy: *mut i32) {
    unsafe {
        let r = DST_RECT;
        if r.w <= 0 || r.h <= 0 || XRES <= 0 || YRES <= 0 {
            if !wx.is_null() {
                *wx = lx;
            }
            if !wy.is_null() {
                *wy = ly;
            }
            return;
        }
        if !wx.is_null() {
            *wx = r.x + (lx * r.w) / XRES;
        }
        if !wy.is_null() {
            *wy = r.y + (ly * r.h) / YRES;
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_toggle_fullscreen() {
    unsafe {
        if mainwnd.is_null() {
            return;
        }
        if !FULLSCREEN {
            SAVED_STYLE = GetWindowLongW(mainwnd, GWL_STYLE);
            SAVED_EXSTYLE = GetWindowLongW(mainwnd, GWL_EXSTYLE);
            SAVED_WP.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
            GetWindowPlacement(mainwnd, &raw mut SAVED_WP);

            let mon = MonitorFromWindow(mainwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(mon, &mut mi) != 0 {
                SetWindowLongW(mainwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE) as i32);
                SetWindowLongW(mainwnd, GWL_EXSTYLE, 0);
                SetWindowPos(
                    mainwnd,
                    HWND_TOP,
                    mi.rcMonitor.left,
                    mi.rcMonitor.top,
                    mi.rcMonitor.right - mi.rcMonitor.left,
                    mi.rcMonitor.bottom - mi.rcMonitor.top,
                    SWP_NOOWNERZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
                FULLSCREEN = true;
                dd_windowed = 0;
            }
        } else {
            let style = if SAVED_STYLE != 0 {
                SAVED_STYLE
            } else {
                (WS_OVERLAPPEDWINDOW | WS_VISIBLE) as i32
            };
            SetWindowLongW(mainwnd, GWL_STYLE, style);
            SetWindowLongW(mainwnd, GWL_EXSTYLE, SAVED_EXSTYLE);
            if SAVED_STYLE != 0 {
                SetWindowPlacement(mainwnd, &raw const SAVED_WP);
                SetWindowPos(
                    mainwnd,
                    ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED
                        | SWP_SHOWWINDOW,
                );
            } else {
                let mut wa = RECT {
                    left: 0,
                    top: 0,
                    right: GetSystemMetrics(SM_CXSCREEN),
                    bottom: GetSystemMetrics(SM_CYSCREEN),
                };
                SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut RECT as *mut c_void, 0);
                let (ww, wh) = if crate::hd_widescreen != 0 {
                    let waw = wa.right - wa.left;
                    let wah = wa.bottom - wa.top;
                    let w = ((waw * 4) / 5).max(waw.min(1066));
                    let h = ((wah * 4) / 5).max(wah.min(640));
                    (w, h)
                } else {
                    let mut rc = RECT {
                        left: 0,
                        top: 0,
                        right: 800 * dd_scale,
                        bottom: 600 * dd_scale,
                    };
                    AdjustWindowRect(&mut rc, WS_OVERLAPPEDWINDOW, 0);
                    (rc.right - rc.left, rc.bottom - rc.top)
                };
                let px = wa.left + ((wa.right - wa.left) - ww) / 2;
                let py = wa.top + ((wa.bottom - wa.top) - wh) / 2;
                SetWindowPos(
                    mainwnd,
                    HWND_TOP,
                    px,
                    py,
                    ww,
                    wh,
                    SWP_NOOWNERZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
            }
            FULLSCREEN = false;
            dd_windowed = 1;
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_toggle_widescreen() {
    unsafe {
        crate::hd_widescreen = match crate::hd_widescreen {
            1 => 2,
            2 => 3,
            3 => 0,
            _ => 1,
        };
        let (mut cw, mut ch) = (0, 0);
        if !mainwnd.is_null() {
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(mainwnd, &mut cr);
            cw = cr.right - cr.left;
            ch = cr.bottom - cr.top;
        }
        dd_apply_viewport(cw, ch);

        if !mainwnd.is_null() && !FULLSCREEN && crate::hd_widescreen != 1 {
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: XRES * dd_scale,
                bottom: YRES * dd_scale,
            };
            let style = GetWindowLongW(mainwnd, GWL_STYLE) as u32;
            let monw = GetSystemMetrics(SM_CXSCREEN);
            let monh = GetSystemMetrics(SM_CYSCREEN);
            AdjustWindowRect(&mut rc, style, 0);
            let winw = (rc.right - rc.left).min(monw - 20);
            let winh = (rc.bottom - rc.top).min(monh - 60);
            let posx = ((monw - winw) / 2).max(0);
            let posy = ((monh - winh) / 2).max(0);
            SetWindowPos(
                mainwnd,
                ptr::null_mut(),
                posx,
                posy,
                winw,
                winh,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(mainwnd, &mut cr);
            cw = cr.right - cr.left;
            ch = cr.bottom - cr.top;
        }

        dd_update_dst_rect(cw, ch);
        WIN_W = cw;
        WIN_H = ch;
        if GPU_READY {
            hd_resize(cw, ch);
            let r = DST_RECT;
            hd_set_viewport(r.x, r.y, r.w, r.h, XRES, YRES);
        }

        let xr = XRES;
        let yr = YRES;
        let mut buf = [0u8; 96];
        let mut w = &mut buf[..95];
        let _ = write!(w, "Aspect Ratio: {}x{}", xr, yr);
        let len = 95 - w.len();
        buf[len] = 0;
        hd_spawn_popup(buf.as_ptr() as *const c_char, 130, 235, 255, xr / 2 - 75, 58);
    }
}

#[no_mangle]
pub extern "C" fn dd_get_client_info(_ci: *mut c_void) {
    // Legacy DirectDraw surface telemetry (ddcs_used is always 0 on wgpu)
}

#[no_mangle]
pub extern "C" fn dd_init(width: i32, height: i32) -> i32 {
    unsafe {
        XRES = if width != 0 { width } else { 800 };
        YRES = if height != 0 { height } else { 600 };
        xres = XRES;
        yres = YRES;
        BPP = 16;
        R_MASK = 0xF800;
        G_MASK = 0x07E0;
        B_MASK = 0x001F;
        D_MASK = 0xE79C;
        rgbm = RGBM_R5G6B5;
        dd_usevidmem = 0;
        dd_usesysmem = 1;
        ddcs_used = 0;
        ddcs_total = 0;
        dd_vidmeminuse = 0;
        FULLSCREEN = dd_windowed == 0;

        DDBS = xcalloc(std::mem::size_of::<DdSurface>() as i32, MEM_GLOB) as *mut DdSurface;
        if DDBS.is_null() {
            return dd_error("alloc ddbs", -1);
        }
        (*DDBS).w = XRES;
        (*DDBS).h = YRES;
        (*DDBS).pixels = xcalloc(
            XRES * YRES * std::mem::size_of::<u16>() as i32,
            MEM_GLOB,
        ) as *mut u16;
        if (*DDBS).pixels.is_null() {
            return dd_error("alloc ddbs pixels", -1);
        }

        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(mainwnd, &mut cr);
        let cw = if cr.right - cr.left > 0 {
            cr.right - cr.left
        } else {
            XRES * dd_scale
        };
        let ch = if cr.bottom - cr.top > 0 {
            cr.bottom - cr.top
        } else {
            YRES * dd_scale
        };

        if dd_init_cache() == -1 {
            return -1;
        }

        dd_apply_viewport(cw, ch);
        dd_update_dst_rect(cw, ch);
        let xr = XRES;
        let yr = YRES;
        crate::log_note!(
            "Rust wgpu renderer starting {} ({}x{} logical, {}x{} window)",
            if dd_windowed != 0 {
                "WINDOWED"
            } else {
                "BORDERLESS FULLSCREEN"
            },
            xr,
            yr,
            cw,
            ch,
        );
        WIN_W = cw;
        WIN_H = ch;
        if hd_init(mainwnd as *mut c_void, cw, ch, max_systemcache) != 0 {
            return dd_error("hd_init(wgpu)", -1);
        }
        GPU_READY = true;
        let r = DST_RECT;
        hd_set_viewport(r.x, r.y, r.w, r.h, XRES, YRES);

        clippos = 0;
        clipsx = -x_offset;
        clipsy = -y_offset;
        clipex = XRES - x_offset;
        clipey = YRES - y_offset;

        gfx_init();
        dd_create_font();
        dd_init_text();
        dd_black();
        0
    }
}

#[no_mangle]
pub extern "C" fn dd_exit() -> i32 {
    unsafe {
        ddcs_used = 0;
        ddcs_total = 0;
        GPU_READY = false;
        hd_shutdown();
        if !DDBS.is_null() {
            if !(*DDBS).pixels.is_null() {
                xfree((*DDBS).pixels as *mut c_void);
            }
            xfree(DDBS as *mut c_void);
            DDBS = ptr::null_mut();
        }
        dd_vidmeminuse = 0;
        0
    }
}

#[no_mangle]
pub extern "C" fn dd_lock_surface(surface: *mut DdSurface) -> *mut c_void {
    unsafe {
        if surface.is_null() {
            ptr::null_mut()
        } else {
            (*surface).pixels as *mut c_void
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_unlock_surface(_surface: *mut DdSurface) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn dd_lock_ptr() -> *mut c_void {
    unsafe { dd_lock_surface(DDBS) }
}

#[no_mangle]
pub extern "C" fn dd_unlock_ptr() -> i32 {
    unsafe { dd_unlock_surface(DDBS) }
}

#[no_mangle]
pub extern "C" fn dd_flip() {
    unsafe {
        if DDBS.is_null() || (*DDBS).pixels.is_null() || mainwnd.is_null() {
            return;
        }
        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(mainwnd, &mut cr);
        let cw = cr.right - cr.left;
        let ch = cr.bottom - cr.top;
        if cw <= 0 || ch <= 0 || !GPU_READY {
            return;
        }
        if crate::hd_viewport_dirty != 0 {
            crate::hd_viewport_dirty = 0;
            dd_apply_viewport(cw, ch);
            dd_update_dst_rect(cw, ch);
            let r = DST_RECT;
            hd_set_viewport(r.x, r.y, r.w, r.h, XRES, YRES);
        }
        if cw != WIN_W || ch != WIN_H {
            if dd_resize_gpu(cw, ch) != 0 {
                return;
            }
        }
        dd_update_dst_rect(cw, ch);
        let r = DST_RECT;
        hd_set_viewport(r.x, r.y, r.w, r.h, XRES, YRES);
        hd_present();
    }
}

#[no_mangle]
pub extern "C" fn dd_islost() -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn dd_restore() -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn vid_init() {}
