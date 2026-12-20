//! Win32 message procedure, GUI initialization/teardown, and high-refresh main loop.
//! Direct ABI-compatible port of lines 1011-1708 of `Astonia_3_Client/moac/gui.c`.

use std::ffi::c_void;
use std::ptr;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, EndPaint, EnumDisplaySettingsA, DEVMODEA, ENUM_CURRENT_SETTINGS,
    PAINTSTRUCT,
};
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::{Sleep, SwitchToThread};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcA, DispatchMessageA, LoadCursorA, PeekMessageA, PostQuitMessage, SetCursor,
    SetCursorPos, ShowCursor, TranslateMessage, IDC_ARROW, MNC_CLOSE, MSG, PM_REMOVE, WM_CHAR,
    WM_CREATE, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_MENUCHAR, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_SETCURSOR, WM_SIZE, WM_SYSCHAR, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::dd_cache::rgb2scr;
use crate::dd_text::{dd_text_linedown, dd_text_lineup};
use crate::dd_win::{
    dd_flip, dd_get_client_info, dd_islost, dd_logical_to_window, dd_on_resize, dd_restore,
    dd_toggle_fullscreen, dd_toggle_widescreen, dd_window_to_logical, dd_windowed, x_offset,
    y_offset, XRES, YRES,
};
use crate::gui_actions::exec_cmd;
use crate::gui_cmd::{cmd_proc, cmdline};
use crate::gui_display::display;
use crate::gui_layout::{set_but, set_dot, CBut, CDot};
use crate::gui_panels::{vk_special_dec, vk_special_inc};
use crate::gui_pick::{set_conoff, set_invoff, set_skloff};
use crate::gui_state::{
    blackcolor, bluecolor, but, butsel, c_attack, c_buy, c_drop, c_get, c_give, c_junk, c_look,
    c_only, c_pix, c_raise, c_say, c_sell, c_set, c_spell, c_swap, c_take, c_use, c_usewith,
    capbut, control_override, cur_cursor, darkbluecolor, darkgraycolor, darkgreencolor,
    darkorangecolor, darkredcolor, dot, endurancecolor, fkeyitem, frames, graycolor, greencolor,
    gui_keyproc, healthcolor, idle, lcmd, lightbluecolor, lightgraycolor, lightgreencolor,
    lightorangecolor, lightredcolor, manacolor, mousedx, mousedy, mousex, mousey, now, orangecolor,
    rcmd, redcolor, set_cmd_states, shieldcolor, shift_override, skip, skltab, skltab_cnt,
    skltab_max, special_tab, textcolor, tota, vk_lbut, vk_rbut, vk_special, vk_special_time,
    whitecolor, winxres, winyres, BUT_CON_BEG, BUT_GLD, BUT_INV_BEG, BUT_JNK, BUT_MAP,
    BUT_MOD_COMB0, BUT_MOD_COMB1, BUT_MOD_COMB2, BUT_MOD_WALK0, BUT_MOD_WALK1, BUT_MOD_WALK2,
    BUT_SCL_DW, BUT_SCL_TR, BUT_SCL_UP, BUT_SCR_DW, BUT_SCR_TR, BUT_SCR_UP, BUT_SKL_BEG,
    BUT_WEA_BEG, CMD_CHR_CAST_K, CMD_MAP_CAST_K, CMD_SLF_CAST_K, CMD_USE_FKEYITEM, TGT_CHR,
    TGT_MAP, TGT_SLF, VK_RETURN,
};
use crate::net::{lasttick, q_size, sockstate, tick};
use crate::protocol::cl_client_info;

const MEM_GUI: i32 = 9;
const MAX_DOT: usize = 16;
const MAX_BUT: usize = 86;
const FDX: i32 = 40;
const LINEHEIGHT: i32 = 10;
const DOTF_V: i32 = 1 << 0;
const DOTF_H: i32 = 1 << 1;
const BUTF_NOHIT: i32 = 1 << 1;
const BUTF_CAPTURE: i32 = 1 << 2;
const BUTF_MOVEEXEC: i32 = 1 << 3;

const DOT_TL: i32 = 0;
const DOT_BR: i32 = 1;
const DOT_WEA: i32 = 2;
const DOT_INV: i32 = 3;
const DOT_CON: i32 = 4;
const DOT_SCL: i32 = 5;
const DOT_SCR: i32 = 6;
const DOT_SCU: i32 = 7;
const DOT_SCD: i32 = 8;
const DOT_TXT: i32 = 9;
const DOT_MTL: i32 = 10;
const DOT_MBR: i32 = 11;
const DOT_SKL: i32 = 12;
const DOT_GLD: i32 = 13;
const DOT_JNK: i32 = 14;
const DOT_MOD: i32 = 15;

const BUTID_MAP: i32 = 0;
const BUTID_WEA: i32 = 1;
const BUTID_INV: i32 = 2;
const BUTID_CON: i32 = 3;
const BUTID_SCL: i32 = 4;
const BUTID_SCR: i32 = 5;
const BUTID_SKL: i32 = 6;
const BUTID_GLD: i32 = 7;
const BUTID_JNK: i32 = 8;
const BUTID_MOD: i32 = 9;

// Cursor resource IDs from `resource.h`
const IDCU_ATTACK: usize = 1;
const IDCU_BUY: usize = 2;
const IDCU_DROP: usize = 3;
const IDCU_GIVE: usize = 4;
const IDCU_LOOK: usize = 5;
const IDCU_ONLY: usize = 6;
const IDCU_PIX: usize = 7;
const IDCU_RAISE: usize = 8;
const IDCU_SELL: usize = 9;
const IDCU_SET: usize = 10;
const IDCU_SPELL: usize = 11;
const IDCU_SWAP: usize = 12;
const IDCU_TAKE: usize = 13;
const IDCU_USE: usize = 14;
const IDCU_USEWITH: usize = 15;
const IDCU_SAY: usize = 16;
const IDCU_JUNK: usize = 17;
const IDCU_GET: usize = 18;

const TICKS: i32 = 24;
const MPT: i32 = 1000 / TICKS;

const VK_TAB: usize = 0x09;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_MENU: i32 = 0x12;
const VK_SPACE: usize = 0x20;
const VK_NUMPAD0: usize = 0x60;
const VK_ADD: usize = 0x6B;
const VK_SUBTRACT: usize = 0x6D;
const VK_F5: usize = 0x74;
const VK_F6: usize = 0x75;
const VK_F7: usize = 0x76;
const VK_F8: usize = 0x77;
const VK_F9: usize = 0x78;
const VK_F10: usize = 0x79;
const VK_F11: usize = 0x7A;
const VK_F12: usize = 0x7B;
const VK_OEM_PLUS: usize = 0xBB;
const VK_OEM_MINUS: usize = 0xBD;
const VK_OEM_4: usize = 0xDB;
const VK_OEM_6: usize = 0xDD;

#[no_mangle]
pub static mut nextframe: u32 = 0;

static mut WHEEL_DELTA: i32 = 0;
static mut MDOWN: i32 = 0;
static mut QPC_FREQ: i64 = 0;
static mut CACHED_FRAME_MS: f64 = 0.0;

#[inline]
fn loword(l: usize) -> u16 {
    (l & 0xFFFF) as u16
}

#[inline]
fn hiword(l: usize) -> u16 {
    ((l >> 16) & 0xFFFF) as u16
}

#[inline]
fn irgb(r: u32, g: u32, b: u32) -> usize {
    (((r & 31) << 10) | ((g & 31) << 5) | (b & 31)) as usize
}

#[inline]
fn key_down(vk: i32) -> bool {
    unsafe { (GetKeyState(vk) as u16 & 0x8000) != 0 }
}

extern "C" {
    static instance: HINSTANCE;
    static mut mainwnd: HWND;
    static mut quit: i32;

    static mut hd_shader_mode: i32;
    static mut hd_interp_enabled: i32;
    static mut hd_subtick_alpha: f32;
    static mut hd_show_fps: i32;
    static mut hd_fonts_enabled: i32;
    static mut hd_sprites_enabled: i32;
    static mut hd_show_overlay: i32;
    static mut hd_modern_hud: i32;
    static mut hd_drawer_mode: i32;
    static mut hd_viewport_dirty: i32;
    static mut hd_chat_focused: i32;
    static hd_action_keys: i32;
    static hd_widescreen: i32;

    fn xmalloc(size: i32, typ: i32) -> *mut c_void;
    fn xfree(ptr: *mut c_void);

    fn init_game();
    fn exit_game();
    fn poll_network();
    fn next_tick() -> i32;
    fn do_tick();
    fn cl_ticker();
    fn close_client();

    fn sound_gc();
    fn sound_mood();
    fn sound_adjust_sfx_volume(delta: i32);
    fn sound_adjust_music_volume(delta: i32);

    fn hd_login_active() -> i32;
    fn hd_login_mouse(lx: i32, ly: i32, ev: i32);
    fn hd_login_key(vk: u32, shift: i32, ctrl: i32);
    fn hd_login_char(ch: u32);
    fn hd_login_sync_display(windowed: i32, widescreen: i32);
    fn hd_invalidate_all_sprites();
    fn hd_reset_zoom();
    fn hd_adjust_zoom(delta: f32);
    fn hd_reload_shaders();
    fn hd_toggle_minimap();
    fn hd_toggle_photo_mode();
    fn hd_smart_interact();
    fn hd_cycle_target(reverse: i32);
    fn hd_mouse_event(x: i32, y: i32, ev: i32) -> i32;
    fn hd_overlay_captures_mouse(x: i32, y: i32) -> i32;
}

#[no_mangle]
pub unsafe extern "system" fn main_wnd_proc(
    wnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if quit != 0 {
        if msg == WM_DESTROY {
            PostQuitMessage(0);
        }
        return DefWindowProcA(wnd, msg, wparam, lparam);
    }

    if hd_login_active() != 0 {
        let mut lx = 0i32;
        let mut ly = 0i32;
        match msg {
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                BeginPaint(wnd, &mut ps);
                EndPaint(wnd, &mut ps);
                return 0;
            }
            WM_SETCURSOR => {
                SetCursor(LoadCursorA(ptr::null_mut(), IDC_ARROW as *const u8));
                return 1;
            }
            WM_SIZE => {
                winxres = loword(lparam as usize) as i32;
                winyres = hiword(lparam as usize) as i32;
                dd_on_resize(winxres, winyres);
                return 0;
            }
            WM_DESTROY => {
                mainwnd = ptr::null_mut();
                quit = 1;
                PostQuitMessage(0);
                return 0;
            }
            WM_MOUSEMOVE => {
                let sx = loword(lparam as usize) as i16 as i32;
                let sy = hiword(lparam as usize) as i16 as i32;
                dd_window_to_logical(sx, sy, &mut lx, &mut ly);
                hd_login_mouse(lx, ly, 0);
                return 0;
            }
            WM_LBUTTONDOWN => {
                let sx = loword(lparam as usize) as i16 as i32;
                let sy = hiword(lparam as usize) as i16 as i32;
                dd_window_to_logical(sx, sy, &mut lx, &mut ly);
                hd_login_mouse(lx, ly, 1);
                return 0;
            }
            WM_LBUTTONUP => {
                let sx = loword(lparam as usize) as i16 as i32;
                let sy = hiword(lparam as usize) as i16 as i32;
                dd_window_to_logical(sx, sy, &mut lx, &mut ly);
                hd_login_mouse(lx, ly, 2);
                return 0;
            }
            WM_SYSKEYDOWN | WM_KEYDOWN => {
                if wparam == VK_F9 {
                    dd_toggle_widescreen();
                    hd_login_sync_display(dd_windowed, hd_widescreen);
                    return 0;
                }
                if wparam == VK_F11 || (wparam == VK_RETURN as usize && key_down(VK_MENU)) {
                    dd_toggle_fullscreen();
                    hd_login_sync_display(dd_windowed, hd_widescreen);
                    return 0;
                }
                hd_login_key(
                    wparam as u32,
                    if key_down(VK_SHIFT) { 1 } else { 0 },
                    if key_down(VK_CONTROL) { 1 } else { 0 },
                );
                return 0;
            }
            WM_CHAR => {
                hd_login_char(wparam as u32);
                return 0;
            }
            WM_SYSCHAR | WM_SYSKEYUP => return 0,
            WM_MENUCHAR => return ((MNC_CLOSE as usize) << 16) as LRESULT,
            _ => return DefWindowProcA(wnd, msg, wparam, lparam),
        }
    }

    match msg {
        WM_SYSKEYDOWN | WM_KEYDOWN => {
            if wparam == VK_F5 {
                hd_shader_mode = (hd_shader_mode + 2) % 3;
                return 0;
            }
            if wparam == VK_F6 {
                hd_interp_enabled = if hd_interp_enabled != 0 { 0 } else { 1 };
                if hd_interp_enabled == 0 {
                    hd_subtick_alpha = 0.0;
                }
                return 0;
            }
            if wparam == VK_F7 {
                hd_show_fps = if hd_show_fps != 0 { 0 } else { 1 };
                return 0;
            }
            if wparam == VK_F8 {
                hd_fonts_enabled = if hd_fonts_enabled != 0 { 0 } else { 1 };
                return 0;
            }
            if wparam == VK_F9 {
                dd_toggle_widescreen();
                return 0;
            }
            if wparam == VK_F10 {
                hd_sprites_enabled = if hd_sprites_enabled != 0 { 0 } else { 1 };
                hd_invalidate_all_sprites();
                return 0;
            }
            if wparam == VK_F11 || (wparam == VK_RETURN as usize && key_down(VK_MENU)) {
                dd_toggle_fullscreen();
                return 0;
            }
            if wparam == VK_F12 {
                hd_show_overlay = if hd_show_overlay != 0 { 0 } else { 1 };
                return 0;
            }
            if key_down(VK_CONTROL) {
                if wparam == VK_OEM_PLUS || wparam == VK_ADD {
                    sound_adjust_sfx_volume(10);
                    return 0;
                }
                if wparam == VK_OEM_MINUS || wparam == VK_SUBTRACT {
                    sound_adjust_sfx_volume(-10);
                    return 0;
                }
                if wparam == VK_OEM_6 {
                    sound_adjust_music_volume(10);
                    return 0;
                }
                if wparam == VK_OEM_4 {
                    sound_adjust_music_volume(-10);
                    return 0;
                }
                if wparam == b'0' as usize || wparam == VK_NUMPAD0 {
                    hd_reset_zoom();
                    return 0;
                }
                if wparam == b'R' as usize {
                    hd_reload_shaders();
                    return 0;
                }
                if wparam == b'M' as usize {
                    hd_toggle_minimap();
                    return 0;
                }
                if wparam == b'P' as usize {
                    hd_toggle_photo_mode();
                    return 0;
                }
                if wparam == b'H' as usize {
                    hd_modern_hud = if hd_modern_hud != 0 { 0 } else { 1 };
                    hd_drawer_mode = 0;
                    hd_viewport_dirty = 1;
                    return 0;
                }
                if wparam == b'I' as usize {
                    if hd_modern_hud != 0 {
                        hd_drawer_mode = if hd_drawer_mode == 1 { 0 } else { 1 };
                    }
                    return 0;
                }
                if wparam == b'K' as usize {
                    if hd_modern_hud != 0 {
                        hd_drawer_mode = if hd_drawer_mode == 2 { 0 } else { 2 };
                    }
                    return 0;
                }
                if wparam == b'E' as usize || wparam == VK_SPACE {
                    hd_smart_interact();
                    return 0;
                }
            }
            if wparam == VK_TAB && cmdline[0] == 0 {
                hd_cycle_target(if key_down(VK_SHIFT) { 1 } else { 0 });
                return 0;
            }
            if hd_action_keys != 0 && !key_down(VK_CONTROL) && !key_down(VK_MENU) {
                if wparam == VK_RETURN as usize {
                    if hd_chat_focused == 0 {
                        hd_chat_focused = 1;
                        return 0;
                    }
                } else if hd_chat_focused == 0 {
                    if wparam == b'E' as usize || wparam == VK_SPACE {
                        hd_smart_interact();
                        return 0;
                    }
                    if wparam == b'I' as usize {
                        if hd_modern_hud != 0 {
                            hd_drawer_mode = if hd_drawer_mode == 1 { 0 } else { 1 };
                        }
                        return 0;
                    }
                    if wparam == b'K' as usize {
                        if hd_modern_hud != 0 {
                            hd_drawer_mode = if hd_drawer_mode == 2 { 0 } else { 2 };
                        }
                        return 0;
                    }
                    if wparam == b'1' as usize && fkeyitem[0] != 0 {
                        exec_cmd(CMD_USE_FKEYITEM, 0);
                        return 0;
                    }
                    if wparam == b'2' as usize && fkeyitem[1] != 0 {
                        exec_cmd(CMD_USE_FKEYITEM, 1);
                        return 0;
                    }
                    if wparam == b'3' as usize && fkeyitem[2] != 0 {
                        exec_cmd(CMD_USE_FKEYITEM, 2);
                        return 0;
                    }
                    if wparam == b'4' as usize && fkeyitem[3] != 0 {
                        exec_cmd(CMD_USE_FKEYITEM, 3);
                        return 0;
                    }
                }
            }
            gui_keyproc(wparam as i32);
            return 0;
        }
        WM_CHAR => {
            if (lparam as u32 & (1u32 << 30)) == 0 {
                if wparam == 9 && cmdline[0] == 0 {
                    return 0;
                }
                if hd_action_keys != 0 {
                    if wparam == 13 {
                        if hd_chat_focused != 0 {
                            cmd_proc(13);
                            hd_chat_focused = 0;
                        }
                        return 0;
                    }
                    if hd_chat_focused == 0 {
                        if wparam == b'/' as usize || wparam == b'#' as usize {
                            hd_chat_focused = 1;
                            cmd_proc(wparam as i32);
                        }
                        return 0;
                    }
                }
                cmd_proc(wparam as i32);
            }
            return 0;
        }
        WM_SYSCHAR | WM_SYSKEYUP => return 0,
        WM_MENUCHAR => return ((MNC_CLOSE as usize) << 16) as LRESULT,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            BeginPaint(wnd, &mut ps);
            EndPaint(wnd, &mut ps);
            return 0;
        }
        WM_SETCURSOR => {
            SetCursor(cur_cursor);
        }
        WM_CREATE => {
            mainwnd = wnd;
            return 0;
        }
        WM_SIZE => {
            winxres = loword(lparam as usize) as i32;
            winyres = hiword(lparam as usize) as i32;
            dd_on_resize(winxres, winyres);
            return 0;
        }
        WM_DESTROY => {
            mainwnd = ptr::null_mut();
            quit = 1;
            PostQuitMessage(0);
            return 0;
        }
        WM_MOUSEMOVE => {
            let sx = loword(lparam as usize) as i16 as i32;
            let sy = hiword(lparam as usize) as i16 as i32;
            dd_window_to_logical(sx, sy, &raw mut mousex, &raw mut mousey);
            mousex -= x_offset;
            mousey -= y_offset;
            if hd_mouse_event(mousex + x_offset, mousey + y_offset, 0) != 0 {
                return 0;
            }
            if capbut != -1 && (mousex != 400 || mousey != 300) {
                let mut p = POINT { x: 0, y: 0 };
                mousedx += mousex - 400;
                mousedy += mousey - 300;
                dd_logical_to_window(400 + x_offset, 300 + y_offset, &mut p.x, &mut p.y);
                ClientToScreen(wnd, &mut p);
                SetCursorPos(p.x, p.y);
            }
            if butsel != -1 && vk_lbut != 0 && ((*but.add(butsel as usize)).flags & BUTF_MOVEEXEC) != 0 {
                exec_cmd(lcmd, 0);
            }
            return 0;
        }
        WM_LBUTTONDOWN => {
            if hd_mouse_event(mousex + x_offset, mousey + y_offset, 1) != 0 {
                return 0;
            }
            vk_lbut = 1;
            if butsel != -1 && capbut == -1 && ((*but.add(butsel as usize)).flags & BUTF_CAPTURE) != 0 {
                let mut p = POINT { x: 0, y: 0 };
                ShowCursor(0);
                SetCapture(wnd);
                mousedx = 0;
                mousedy = 0;
                dd_logical_to_window(XRES / 2, YRES / 2, &mut p.x, &mut p.y);
                ClientToScreen(wnd, &mut p);
                SetCursorPos(p.x, p.y);
                capbut = butsel;
            }
            return 0;
        }
        WM_RBUTTONUP => {
            if hd_overlay_captures_mouse(mousex + x_offset, mousey + y_offset) != 0 {
                vk_rbut = 0;
                return 0;
            }
            vk_rbut = 0;
            exec_cmd(rcmd, 0);
            return 0;
        }
        WM_MBUTTONUP => {
            if hd_overlay_captures_mouse(mousex + x_offset, mousey + y_offset) != 0 {
                MDOWN = 0;
                return 0;
            }
            shift_override = 0;
            control_override = 0;
            MDOWN = 0;
            let sp = special_tab[vk_special as usize];
            if sp.spell != 0 {
                if sp.target == TGT_MAP {
                    exec_cmd(CMD_MAP_CAST_K, sp.spell);
                } else if sp.target == TGT_CHR {
                    exec_cmd(CMD_CHR_CAST_K, sp.spell);
                } else if sp.target == TGT_SLF {
                    exec_cmd(CMD_SLF_CAST_K, sp.spell);
                }
                return 0;
            }
            return handle_lbutton_up(wnd);
        }
        WM_LBUTTONUP => return handle_lbutton_up(wnd),
        WM_RBUTTONDOWN => {
            if hd_overlay_captures_mouse(mousex + x_offset, mousey + y_offset) != 0 {
                return 0;
            }
            vk_rbut = 1;
            return 0;
        }
        WM_MOUSEWHEEL => {
            if hd_show_overlay != 0
                && hd_overlay_captures_mouse(mousex + x_offset, mousey + y_offset) != 0
            {
                return 0;
            }
            let d = hiword(wparam) as i16 as i32;
            if d == 0 {
                return 0;
            }
            WHEEL_DELTA += d;

            if key_down(VK_CONTROL) {
                while WHEEL_DELTA >= 120 {
                    hd_adjust_zoom(0.10);
                    WHEEL_DELTA -= 120;
                }
                while WHEEL_DELTA <= -120 {
                    hd_adjust_zoom(-0.10);
                    WHEEL_DELTA += 120;
                }
                return 0;
            }
            let mx = mousex;
            let my = mousey;
            if (hd_modern_hud == 0 && (225..=630).contains(&mx) && (432..=596).contains(&my))
                || (hd_modern_hud != 0
                    && (8..=360).contains(&(mousex + x_offset))
                    && (mousey + y_offset) >= YRES - 160)
            {
                while WHEEL_DELTA >= 120 {
                    dd_text_lineup();
                    WHEEL_DELTA -= 120;
                }
                while WHEEL_DELTA <= -120 {
                    dd_text_linedown();
                    WHEEL_DELTA += 120;
                }
                return 0;
            }

            while WHEEL_DELTA >= 120 {
                vk_special_inc();
                WHEEL_DELTA -= 120;
            }
            while WHEEL_DELTA <= -120 {
                vk_special_dec();
                WHEEL_DELTA += 120;
            }
            vk_special_time = now as i32;

            if MDOWN != 0 {
                shift_override = special_tab[vk_special as usize].shift_over;
                control_override = special_tab[vk_special as usize].control_over;
            }
            return 0;
        }
        WM_MBUTTONDOWN => {
            if hd_overlay_captures_mouse(mousex + x_offset, mousey + y_offset) != 0 {
                return 0;
            }
            shift_override = special_tab[vk_special as usize].shift_over;
            control_override = special_tab[vk_special as usize].control_over;
            MDOWN = 1;
            return 0;
        }
        _ => {}
    }

    DefWindowProcA(wnd, msg, wparam, lparam)
}

unsafe fn handle_lbutton_up(wnd: HWND) -> LRESULT {
    if hd_mouse_event(mousex + x_offset, mousey + y_offset, 2) != 0 {
        vk_lbut = 0;
        return 0;
    }
    vk_lbut = 0;
    if capbut != -1 {
        let mut p = POINT { x: 0, y: 0 };
        let b = *but.add(capbut as usize);
        dd_logical_to_window(b.x + x_offset, b.y + y_offset, &mut p.x, &mut p.y);
        ClientToScreen(wnd, &mut p);
        SetCursorPos(p.x, p.y);
        ReleaseCapture();
        ShowCursor(1);
        if (b.flags & BUTF_MOVEEXEC) == 0 {
            exec_cmd(lcmd, 0);
        }
        capbut = -1;
    } else {
        exec_cmd(lcmd, 0);
    }
    0
}

#[no_mangle]
pub extern "C" fn main_init() -> i32 {
    unsafe {
        c_only = LoadCursorA(instance, IDCU_ONLY as *const u8);
        c_take = LoadCursorA(instance, IDCU_TAKE as *const u8);
        c_drop = LoadCursorA(instance, IDCU_DROP as *const u8);
        c_attack = LoadCursorA(instance, IDCU_ATTACK as *const u8);
        c_raise = LoadCursorA(instance, IDCU_RAISE as *const u8);
        c_give = LoadCursorA(instance, IDCU_GIVE as *const u8);
        c_use = LoadCursorA(instance, IDCU_USE as *const u8);
        c_usewith = LoadCursorA(instance, IDCU_USEWITH as *const u8);
        c_swap = LoadCursorA(instance, IDCU_SWAP as *const u8);
        c_sell = LoadCursorA(instance, IDCU_SELL as *const u8);
        c_buy = LoadCursorA(instance, IDCU_BUY as *const u8);
        c_look = LoadCursorA(instance, IDCU_LOOK as *const u8);
        c_set = LoadCursorA(instance, IDCU_SET as *const u8);
        c_spell = LoadCursorA(instance, IDCU_SPELL as *const u8);
        c_pix = LoadCursorA(instance, IDCU_PIX as *const u8);
        c_say = LoadCursorA(instance, IDCU_SAY as *const u8);
        c_junk = LoadCursorA(instance, IDCU_JUNK as *const u8);
        c_get = LoadCursorA(instance, IDCU_GET as *const u8);

        whitecolor = *rgb2scr.add(irgb(31, 31, 31));
        lightgraycolor = *rgb2scr.add(irgb(28, 28, 28));
        graycolor = *rgb2scr.add(irgb(22, 22, 22));
        darkgraycolor = *rgb2scr.add(irgb(15, 15, 15));
        blackcolor = *rgb2scr.add(irgb(0, 0, 0));

        lightredcolor = *rgb2scr.add(irgb(31, 0, 0));
        redcolor = *rgb2scr.add(irgb(22, 0, 0));
        darkredcolor = *rgb2scr.add(irgb(15, 0, 0));

        lightgreencolor = *rgb2scr.add(irgb(0, 31, 0));
        greencolor = *rgb2scr.add(irgb(0, 22, 0));
        darkgreencolor = *rgb2scr.add(irgb(0, 15, 0));

        lightbluecolor = *rgb2scr.add(irgb(5, 15, 31));
        bluecolor = *rgb2scr.add(irgb(3, 10, 22));
        darkbluecolor = *rgb2scr.add(irgb(1, 5, 15));

        lightorangecolor = *rgb2scr.add(irgb(31, 20, 16));
        orangecolor = *rgb2scr.add(irgb(31, 16, 8));
        darkorangecolor = *rgb2scr.add(irgb(15, 8, 4));

        textcolor = *rgb2scr.add(irgb(27, 22, 22));

        healthcolor = lightredcolor;
        manacolor = lightbluecolor;
        endurancecolor = *rgb2scr.add(irgb(31, 31, 5));
        shieldcolor = *rgb2scr.add(irgb(31, 15, 5));

        dot = xmalloc((MAX_DOT * std::mem::size_of::<CDot>()) as i32, MEM_GUI) as *mut CDot;
        set_dot(DOT_TL, 0, 0, 0);
        set_dot(DOT_BR, 800, 600, 0);
        set_dot(DOT_WEA, 180, 20 - y_offset, DOTF_H | DOTF_V);
        set_dot(DOT_INV, 660, 458, DOTF_H | DOTF_V);
        set_dot(DOT_CON, 20, 458, DOTF_H | DOTF_V);
        set_dot(DOT_SCL, 165, 0, DOTF_V);
        set_dot(DOT_SCR, 635, 0, DOTF_V);
        set_dot(DOT_SCU, 0, 445, DOTF_H);
        set_dot(DOT_SCD, 0, 590, DOTF_H);
        set_dot(DOT_TXT, 230, 438, DOTF_H | DOTF_V);
        set_dot(DOT_MTL, 0, 39, DOTF_H);
        set_dot(DOT_MBR, 800, 437, DOTF_H);
        set_dot(DOT_SKL, 8, 443, DOTF_V);
        set_dot(DOT_GLD, 195, 580, DOTF_H | DOTF_V);
        set_dot(DOT_JNK, 610, 580, DOTF_H | DOTF_V);
        set_dot(DOT_MOD, 181, 453, DOTF_H | DOTF_V);

        but = xmalloc((MAX_BUT * std::mem::size_of::<CBut>()) as i32, MEM_GUI) as *mut CBut;

        set_but(BUT_MAP, 400, 270, 0, BUTID_MAP, 0, BUTF_NOHIT);

        let wea = *dot.add(DOT_WEA as usize);
        for i in 0..12 {
            set_but(BUT_WEA_BEG + i as i32, wea.x + i as i32 * FDX, wea.y, 40, BUTID_WEA, 0, 0);
        }
        let inv = *dot.add(DOT_INV as usize);
        for x in 0..4 {
            for y in 0..4 {
                set_but(
                    BUT_INV_BEG + x + y * 4,
                    inv.x + x * FDX,
                    inv.y + y * FDX,
                    40,
                    BUTID_INV,
                    0,
                    0,
                );
            }
        }
        let con = *dot.add(DOT_CON as usize);
        for x in 0..4 {
            for y in 0..4 {
                set_but(
                    BUT_CON_BEG + x + y * 4,
                    con.x + x * FDX,
                    con.y + y * FDX,
                    40,
                    BUTID_CON,
                    0,
                    0,
                );
            }
        }
        let skl = *dot.add(DOT_SKL as usize);
        for i in 0..16 {
            set_but(
                BUT_SKL_BEG + i,
                skl.x,
                skl.y + i * LINEHEIGHT,
                40,
                BUTID_SKL,
                0,
                0,
            );
        }

        let scl = *dot.add(DOT_SCL as usize);
        let scr = *dot.add(DOT_SCR as usize);
        let scu = *dot.add(DOT_SCU as usize);
        let scd = *dot.add(DOT_SCD as usize);
        set_but(BUT_SCL_UP, scl.x, scu.y, 30, BUTID_SCL, 0, 0);
        set_but(BUT_SCL_TR, scl.x, scu.y + 10, 40, BUTID_SCL, 0, BUTF_CAPTURE | BUTF_MOVEEXEC);
        set_but(BUT_SCL_DW, scl.x, scd.y, 30, BUTID_SCL, 0, 0);

        set_but(BUT_SCR_UP, scr.x, scu.y, 30, BUTID_SCR, 0, 0);
        set_but(BUT_SCR_TR, scr.x, scu.y + 10, 40, BUTID_SCR, 0, BUTF_CAPTURE | BUTF_MOVEEXEC);
        set_but(BUT_SCR_DW, scr.x, scd.y, 30, BUTID_SCR, 0, 0);

        let gld = *dot.add(DOT_GLD as usize);
        let jnk = *dot.add(DOT_JNK as usize);
        let m = *dot.add(DOT_MOD as usize);
        set_but(BUT_GLD, gld.x, gld.y, 30, BUTID_GLD, 0, BUTF_CAPTURE);
        set_but(BUT_JNK, jnk.x, jnk.y, 30, BUTID_JNK, 0, 0);

        set_but(BUT_MOD_WALK0, m.x + 14, m.y, 30, BUTID_MOD, 0, 0);
        set_but(BUT_MOD_WALK1, m.x, m.y, 30, BUTID_MOD, 0, 0);
        set_but(BUT_MOD_WALK2, m.x + 28, m.y, 30, BUTID_MOD, 0, 0);
        set_but(BUT_MOD_COMB0, m.x + 10, m.y + 30, 30, BUTID_MOD, 0, 0);
        set_but(BUT_MOD_COMB1, m.x, m.y + 30, 30, BUTID_MOD, 0, 0);
        set_but(BUT_MOD_COMB2, m.x + 20, m.y + 30, 30, BUTID_MOD, 0, 0);

        set_invoff(0, 0);
        set_skloff(0, 0);
        set_conoff(0, 0);
        capbut = -1;

        init_game();
        0
    }
}

#[no_mangle]
pub extern "C" fn main_exit() {
    unsafe {
        xfree(dot as *mut c_void);
        dot = ptr::null_mut();
        xfree(but as *mut c_void);
        but = ptr::null_mut();
        xfree(skltab as *mut c_void);
        skltab = ptr::null_mut();
        skltab_max = 0;
        skltab_cnt = 0;
        exit_game();
    }
}

unsafe fn hi_res_ms() -> f64 {
    if QPC_FREQ == 0 {
        let mut f = 0i64;
        QueryPerformanceFrequency(&mut f);
        QPC_FREQ = f;
    }
    let mut now_qpc = 0i64;
    QueryPerformanceCounter(&mut now_qpc);
    now_qpc as f64 * 1000.0 / QPC_FREQ as f64
}

unsafe fn get_target_frame_ms() -> f64 {
    if CACHED_FRAME_MS <= 0.0 {
        let mut dm: DEVMODEA = std::mem::zeroed();
        dm.dmSize = std::mem::size_of::<DEVMODEA>() as u16;
        let mut hz = 120i32;
        if EnumDisplaySettingsA(ptr::null(), ENUM_CURRENT_SETTINGS, &mut dm) != 0
            && dm.dmDisplayFrequency >= 120
            && dm.dmDisplayFrequency <= 360
        {
            hz = dm.dmDisplayFrequency as i32;
        }
        CACHED_FRAME_MS = 1000.0 / hz as f64;
    }
    CACHED_FRAME_MS
}

unsafe fn pump_messages() {
    let mut msg: MSG = std::mem::zeroed();
    while PeekMessageA(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
        TranslateMessage(&msg);
        DispatchMessageA(&msg);
    }
}

unsafe fn flip_at_ms(target_ms: f64) {
    let tick_start_ms = hi_res_ms();
    let mut tick_span_ms = target_ms - tick_start_ms;
    let frame_ms = get_target_frame_ms();
    if tick_span_ms < 1.0 {
        tick_span_ms = MPT as f64;
    }

    dd_flip();

    if hd_interp_enabled == 0 || sockstate != 4 {
        hd_subtick_alpha = 0.0;
        while quit == 0 {
            pump_messages();
            let now_ms = hi_res_ms();
            let rem_ms = target_ms - now_ms;
            if rem_ms <= 0.0 {
                break;
            }
            if rem_ms > 2.0 {
                Sleep(1);
            } else {
                SwitchToThread();
            }
            sound_mood();
        }
        return;
    }

    let mut next_render_ms = tick_start_ms + frame_ms;

    while quit == 0 {
        pump_messages();
        let now_ms = hi_res_ms();
        let rem_tick_ms = target_ms - now_ms;
        if rem_tick_ms <= 0.0 {
            break;
        }

        let rem_frame_ms = next_render_ms - now_ms;
        if rem_frame_ms <= 0.0 {
            if rem_tick_ms > frame_ms * 0.35 {
                let elapsed_ms = now_ms - tick_start_ms;
                hd_subtick_alpha = (elapsed_ms / tick_span_ms).clamp(0.0, 0.98) as f32;
                set_cmd_states();
                display();
                dd_flip();
            }
            next_render_ms += frame_ms;
            if next_render_ms < now_ms {
                next_render_ms = now_ms + frame_ms;
            }
        } else {
            let wait_ms = rem_frame_ms.min(rem_tick_ms);
            if wait_ms > 2.0 {
                Sleep(1);
            } else {
                SwitchToThread();
            }
        }
        sound_mood();
    }

    hd_subtick_alpha = 0.0;
}

#[no_mangle]
pub extern "C" fn flip_at(t: u32) {
    unsafe {
        let rem = t.wrapping_sub(GetTickCount()) as i32 as f64;
        flip_at_ms(hi_res_ms() + if rem > 0.0 { rem } else { 0.0 });
    }
}

#[repr(C)]
struct ClientInfoRaw {
    skip: u32,
    idle: u32,
    rest: [u8; 144],
}

const _: () = assert!(std::mem::size_of::<ClientInfoRaw>() == 152);

#[no_mangle]
pub extern "C" fn main_loop() -> i32 {
    unsafe {
        let mut ltick = 0i32;
        let mut nextframe_ms = hi_res_ms() + MPT as f64;
        nextframe = GetTickCount().wrapping_add(MPT as u32);

        while quit == 0 {
            now = GetTickCount();
            poll_network();
            sound_gc();

            if sockstate > 2 {
                while next_tick() != 0 {}
                do_tick();
                ltick += 1;

                if ltick == TICKS * 10 {
                    let mut ci = ClientInfoRaw {
                        skip: 0,
                        idle: 0,
                        rest: [0u8; 144],
                    };
                    dd_get_client_info(&mut ci as *mut ClientInfoRaw as *mut c_void);
                    ci.idle = (100 * idle / tota) as u32;
                    ci.skip = (100 * skip / tota) as u32;
                    cl_client_info(&ci as *const ClientInfoRaw as *const c_void);
                }

                if sockstate == 4 && ltick % TICKS == 0 {
                    cl_ticker();
                }
            }

            let mut timediff = if sockstate == 4 {
                (nextframe_ms - hi_res_ms()) as i32
            } else {
                1
            };

            if dd_islost() != 0 {
                loop {
                    pump_messages();
                    let now_ms = hi_res_ms();
                    if nextframe_ms <= now_ms {
                        break;
                    }
                    let ms = (nextframe_ms - now_ms).min(50.0) as u32;
                    Sleep(ms);
                }
                dd_restore();
            } else if timediff > -MPT / 2 {
                set_cmd_states();
                display();
                timediff = (nextframe_ms - hi_res_ms()) as i32;
                if timediff > 0 {
                    idle += timediff;
                } else {
                    skip -= timediff;
                }
                frames += 1;
                flip_at_ms(nextframe_ms);
            } else {
                skip -= timediff;
                pump_messages();
            }

            let q = lasttick + q_size;
            let tmp = if q > 2 {
                MPT - MPT / 4
            } else if q > 1 {
                MPT - 2
            } else if q > 0 {
                MPT
            } else {
                MPT + 2
            };

            nextframe_ms += tmp as f64;
            nextframe = nextframe.wrapping_add(tmp as u32);
            tota += tmp;
            if tick % 24 == 0 {
                tota /= 2;
                skip /= 2;
                idle /= 2;
                frames /= 2;
            }
        }

        close_client();
        0
    }
}
