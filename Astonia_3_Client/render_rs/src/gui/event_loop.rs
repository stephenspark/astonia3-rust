//! Win32 message procedure, GUI initialization/teardown, and high-refresh main loop.
//! Direct ABI-compatible port of lines 1011-1708 of `Astonia_3_Client/moac/gui.c`.

use crate::{hd_adjust_zoom, hd_invalidate_all_sprites, hd_login_active, hd_login_char, hd_login_key, hd_login_mouse, hd_login_sync_display, hd_mouse_event, hd_overlay_captures_mouse, hd_reload_shaders, hd_reset_zoom, hd_toggle_minimap, hd_toggle_photo_mode, RENDER_CFG};
use crate::audio::{sound_adjust_music_volume, sound_adjust_sfx_volume, sound_gc, sound_mood};
use crate::game::map::{init_game};
use crate::game::overlays::{exit_game};
use crate::gui::hud::{hd_cycle_target, hd_smart_interact};
use crate::app::{APP};
use crate::net::{close_client, next_tick, poll_network};
use crate::net::protocol::{cl_ticker};
use crate::net::server_dispatch::{do_tick};
use std::ffi::c_void;
use std::ptr;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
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

use crate::display::cache::rgb2scr_at;
use crate::display::text::{dd_text_linedown, dd_text_lineup};
use crate::display::window::{dd_flip, dd_get_client_info, dd_islost, dd_logical_to_window, dd_on_resize, dd_restore, dd_toggle_fullscreen, dd_toggle_widescreen, dd_window_to_logical, DD_CFG, VIEW};
use crate::gui::actions::exec_cmd;
use crate::gui::cmd::{cmd_proc, CMD_STATE};
use crate::gui::frame::display;
use crate::gui::layout::{set_but, set_dot, CBut, CDot};
use crate::gui::panels::{vk_special_dec, vk_special_inc};
use crate::gui::pick::{set_conoff, set_invoff, set_skloff};
use crate::gui::state::{gui_keyproc, set_cmd_states, special_tab, BUT_CON_BEG, BUT_GLD, BUT_INV_BEG, BUT_JNK, BUT_MAP, BUT_MOD_COMB0, BUT_MOD_COMB1, BUT_MOD_COMB2, BUT_MOD_WALK0, BUT_MOD_WALK1, BUT_MOD_WALK2, BUT_SCL_DW, BUT_SCL_TR, BUT_SCL_UP, BUT_SCR_DW, BUT_SCR_TR, BUT_SCR_UP, BUT_SKL_BEG, BUT_WEA_BEG, CMD_CHR_CAST_K, CMD_MAP_CAST_K, CMD_SLF_CAST_K, CMD_USE_FKEYITEM, TGT_CHR, TGT_MAP, TGT_SLF, VK_RETURN, GUI_COLORS, GUI_CURSORS, INPUT, SEL, GUI_CFG, GUI_PANEL, GUI_BUFS, GUI_RT};
use crate::net::{NET, SYNC};
use crate::net::protocol::cl_client_info;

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


struct LoopState {
    nextframe: u32,
    wheel_delta: i32,
    mdown: i32,
    qpc_freq: i64,
    cached_frame_ms: f64,
    next_render_ms: f64,
}

static mut LOOP_STATE: LoopState = LoopState {
    nextframe: 0,
    wheel_delta: 0,
    mdown: 0,
    qpc_freq: 0,
    cached_frame_ms: 0.0,
    next_render_ms: 0.0,
};

/// Hybrid sleep/yield/spin wait that avoids Windows `Sleep(1)` 1.5-4 ms overshoot
/// on high-refresh monitors while staying idle-friendly for longer waits.
#[inline]
unsafe fn wait_briefly(wait_ms: f64) {
    if wait_ms > 3.5 {
        Sleep(1);
    } else if wait_ms > 0.5 {
        SwitchToThread();
    } else {
        std::hint::spin_loop();
    }
}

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


pub unsafe extern "system" fn main_wnd_proc(
    wnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if APP.quit != 0 {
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
                GUI_CFG.winxres = loword(lparam as usize) as i32;
                GUI_CFG.winyres = hiword(lparam as usize) as i32;
                dd_on_resize(GUI_CFG.winxres, GUI_CFG.winyres);
                return 0;
            }
            WM_DESTROY => {
                APP.mainwnd = ptr::null_mut();
                APP.quit = 1;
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
                    hd_login_sync_display(DD_CFG.windowed, RENDER_CFG.widescreen);
                    return 0;
                }
                if wparam == VK_F11 || (wparam == VK_RETURN as usize && key_down(VK_MENU)) {
                    dd_toggle_fullscreen();
                    hd_login_sync_display(DD_CFG.windowed, RENDER_CFG.widescreen);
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
                RENDER_CFG.shader_mode = (RENDER_CFG.shader_mode + 2) % 3;
                return 0;
            }
            if wparam == VK_F6 {
                RENDER_CFG.interp_enabled = if RENDER_CFG.interp_enabled != 0 { 0 } else { 1 };
                if RENDER_CFG.interp_enabled == 0 {
                    RENDER_CFG.subtick_alpha = 0.0;
                }
                return 0;
            }
            if wparam == VK_F7 {
                RENDER_CFG.show_fps = if RENDER_CFG.show_fps != 0 { 0 } else { 1 };
                return 0;
            }
            if wparam == VK_F8 {
                RENDER_CFG.fonts_enabled = if RENDER_CFG.fonts_enabled != 0 { 0 } else { 1 };
                return 0;
            }
            if wparam == VK_F9 {
                dd_toggle_widescreen();
                return 0;
            }
            if wparam == VK_F10 {
                RENDER_CFG.sprites_enabled = if RENDER_CFG.sprites_enabled != 0 { 0 } else { 1 };
                hd_invalidate_all_sprites();
                return 0;
            }
            if wparam == VK_F11 || (wparam == VK_RETURN as usize && key_down(VK_MENU)) {
                dd_toggle_fullscreen();
                return 0;
            }
            if wparam == VK_F12 {
                RENDER_CFG.show_overlay = if RENDER_CFG.show_overlay != 0 { 0 } else { 1 };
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
                    RENDER_CFG.modern_hud = if RENDER_CFG.modern_hud != 0 { 0 } else { 1 };
                    RENDER_CFG.drawer_mode = 0;
                    RENDER_CFG.viewport_dirty = 1;
                    return 0;
                }
                if wparam == b'I' as usize {
                    if RENDER_CFG.modern_hud != 0 {
                        RENDER_CFG.drawer_mode = if RENDER_CFG.drawer_mode == 1 { 0 } else { 1 };
                    }
                    return 0;
                }
                if wparam == b'K' as usize {
                    if RENDER_CFG.modern_hud != 0 {
                        RENDER_CFG.drawer_mode = if RENDER_CFG.drawer_mode == 2 { 0 } else { 2 };
                    }
                    return 0;
                }
                if wparam == b'E' as usize || wparam == VK_SPACE {
                    hd_smart_interact();
                    return 0;
                }
            }
            if wparam == VK_TAB && CMD_STATE.cmdline[0] == 0 {
                hd_cycle_target(if key_down(VK_SHIFT) { 1 } else { 0 });
                return 0;
            }
            if RENDER_CFG.action_keys != 0 && !key_down(VK_CONTROL) && !key_down(VK_MENU) {
                if wparam == VK_RETURN as usize {
                    if RENDER_CFG.chat_focused == 0 {
                        RENDER_CFG.chat_focused = 1;
                        return 0;
                    }
                } else if RENDER_CFG.chat_focused == 0 {
                    if wparam == b'E' as usize || wparam == VK_SPACE {
                        hd_smart_interact();
                        return 0;
                    }
                    if wparam == b'I' as usize {
                        if RENDER_CFG.modern_hud != 0 {
                            RENDER_CFG.drawer_mode = if RENDER_CFG.drawer_mode == 1 { 0 } else { 1 };
                        }
                        return 0;
                    }
                    if wparam == b'K' as usize {
                        if RENDER_CFG.modern_hud != 0 {
                            RENDER_CFG.drawer_mode = if RENDER_CFG.drawer_mode == 2 { 0 } else { 2 };
                        }
                        return 0;
                    }
                    if wparam == b'1' as usize && GUI_RT.fkeyitem[0] != 0 {
                        exec_cmd(CMD_USE_FKEYITEM, 0);
                        return 0;
                    }
                    if wparam == b'2' as usize && GUI_RT.fkeyitem[1] != 0 {
                        exec_cmd(CMD_USE_FKEYITEM, 1);
                        return 0;
                    }
                    if wparam == b'3' as usize && GUI_RT.fkeyitem[2] != 0 {
                        exec_cmd(CMD_USE_FKEYITEM, 2);
                        return 0;
                    }
                    if wparam == b'4' as usize && GUI_RT.fkeyitem[3] != 0 {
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
                if wparam == 9 && CMD_STATE.cmdline[0] == 0 {
                    return 0;
                }
                if RENDER_CFG.action_keys != 0 {
                    if wparam == 13 {
                        if RENDER_CFG.chat_focused != 0 {
                            cmd_proc(13);
                            RENDER_CFG.chat_focused = 0;
                        }
                        return 0;
                    }
                    if RENDER_CFG.chat_focused == 0 {
                        if wparam == b'/' as usize || wparam == b'#' as usize {
                            RENDER_CFG.chat_focused = 1;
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
            SetCursor(GUI_CURSORS.current);
        }
        WM_CREATE => {
            APP.mainwnd = wnd;
            return 0;
        }
        WM_SIZE => {
            GUI_CFG.winxres = loword(lparam as usize) as i32;
            GUI_CFG.winyres = hiword(lparam as usize) as i32;
            dd_on_resize(GUI_CFG.winxres, GUI_CFG.winyres);
            return 0;
        }
        WM_DESTROY => {
            APP.mainwnd = ptr::null_mut();
            APP.quit = 1;
            PostQuitMessage(0);
            return 0;
        }
        WM_MOUSEMOVE => {
            let sx = loword(lparam as usize) as i16 as i32;
            let sy = hiword(lparam as usize) as i16 as i32;
            dd_window_to_logical(sx, sy, &raw mut INPUT.mousex, &raw mut INPUT.mousey);
            INPUT.mousex -= VIEW.x_offset;
            INPUT.mousey -= VIEW.y_offset;
            if hd_mouse_event(INPUT.mousex + VIEW.x_offset, INPUT.mousey + VIEW.y_offset, 0) != 0 {
                return 0;
            }
            if SEL.capbut != -1 && (INPUT.mousex != 400 || INPUT.mousey != 300) {
                let mut p = POINT { x: 0, y: 0 };
                INPUT.mousedx += INPUT.mousex - 400;
                INPUT.mousedy += INPUT.mousey - 300;
                dd_logical_to_window(400 + VIEW.x_offset, 300 + VIEW.y_offset, &mut p.x, &mut p.y);
                ClientToScreen(wnd, &mut p);
                SetCursorPos(p.x, p.y);
            }
            if SEL.butsel != -1 && INPUT.vk_lbut != 0 && (GUI_BUFS.but_vec[(SEL.butsel as usize) as usize].flags & BUTF_MOVEEXEC) != 0 {
                exec_cmd(SEL.lcmd, 0);
            }
            return 0;
        }
        WM_LBUTTONDOWN => {
            if hd_mouse_event(INPUT.mousex + VIEW.x_offset, INPUT.mousey + VIEW.y_offset, 1) != 0 {
                return 0;
            }
            INPUT.vk_lbut = 1;
            if SEL.butsel != -1 && SEL.capbut == -1 && (GUI_BUFS.but_vec[(SEL.butsel as usize) as usize].flags & BUTF_CAPTURE) != 0 {
                let mut p = POINT { x: 0, y: 0 };
                ShowCursor(0);
                SetCapture(wnd);
                INPUT.mousedx = 0;
                INPUT.mousedy = 0;
                dd_logical_to_window(VIEW.XRES / 2, VIEW.YRES / 2, &mut p.x, &mut p.y);
                ClientToScreen(wnd, &mut p);
                SetCursorPos(p.x, p.y);
                SEL.capbut = SEL.butsel;
            }
            return 0;
        }
        WM_RBUTTONUP => {
            if hd_overlay_captures_mouse(INPUT.mousex + VIEW.x_offset, INPUT.mousey + VIEW.y_offset) != 0 {
                INPUT.vk_rbut = 0;
                return 0;
            }
            INPUT.vk_rbut = 0;
            exec_cmd(SEL.rcmd, 0);
            return 0;
        }
        WM_MBUTTONUP => {
            if hd_overlay_captures_mouse(INPUT.mousex + VIEW.x_offset, INPUT.mousey + VIEW.y_offset) != 0 {
                LOOP_STATE.mdown = 0;
                return 0;
            }
            INPUT.shift_override = 0;
            INPUT.control_override = 0;
            LOOP_STATE.mdown = 0;
            let sp = special_tab[INPUT.vk_special as usize];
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
            if hd_overlay_captures_mouse(INPUT.mousex + VIEW.x_offset, INPUT.mousey + VIEW.y_offset) != 0 {
                return 0;
            }
            INPUT.vk_rbut = 1;
            return 0;
        }
        WM_MOUSEWHEEL => {
            if RENDER_CFG.show_overlay != 0
                && hd_overlay_captures_mouse(INPUT.mousex + VIEW.x_offset, INPUT.mousey + VIEW.y_offset) != 0
            {
                return 0;
            }
            let d = hiword(wparam) as i16 as i32;
            if d == 0 {
                return 0;
            }
            LOOP_STATE.wheel_delta += d;

            if key_down(VK_CONTROL) {
                while LOOP_STATE.wheel_delta >= 120 {
                    hd_adjust_zoom(0.10);
                    LOOP_STATE.wheel_delta -= 120;
                }
                while LOOP_STATE.wheel_delta <= -120 {
                    hd_adjust_zoom(-0.10);
                    LOOP_STATE.wheel_delta += 120;
                }
                return 0;
            }
            let mx = INPUT.mousex;
            let my = INPUT.mousey;
            if (RENDER_CFG.modern_hud == 0 && (225..=630).contains(&mx) && (432..=596).contains(&my))
                || (RENDER_CFG.modern_hud != 0
                    && (8..=360).contains(&(INPUT.mousex + VIEW.x_offset))
                    && (INPUT.mousey + VIEW.y_offset) >= VIEW.YRES - 160)
            {
                while LOOP_STATE.wheel_delta >= 120 {
                    dd_text_lineup();
                    LOOP_STATE.wheel_delta -= 120;
                }
                while LOOP_STATE.wheel_delta <= -120 {
                    dd_text_linedown();
                    LOOP_STATE.wheel_delta += 120;
                }
                return 0;
            }

            while LOOP_STATE.wheel_delta >= 120 {
                vk_special_inc();
                LOOP_STATE.wheel_delta -= 120;
            }
            while LOOP_STATE.wheel_delta <= -120 {
                vk_special_dec();
                LOOP_STATE.wheel_delta += 120;
            }
            INPUT.vk_special_time = GUI_RT.now as i32;

            if LOOP_STATE.mdown != 0 {
                INPUT.shift_override = special_tab[INPUT.vk_special as usize].shift_over;
                INPUT.control_override = special_tab[INPUT.vk_special as usize].control_over;
            }
            return 0;
        }
        WM_MBUTTONDOWN => {
            if hd_overlay_captures_mouse(INPUT.mousex + VIEW.x_offset, INPUT.mousey + VIEW.y_offset) != 0 {
                return 0;
            }
            INPUT.shift_override = special_tab[INPUT.vk_special as usize].shift_over;
            INPUT.control_override = special_tab[INPUT.vk_special as usize].control_over;
            LOOP_STATE.mdown = 1;
            return 0;
        }
        _ => {}
    }

    DefWindowProcA(wnd, msg, wparam, lparam)
}

unsafe fn handle_lbutton_up(wnd: HWND) -> LRESULT {
    if hd_mouse_event(INPUT.mousex + VIEW.x_offset, INPUT.mousey + VIEW.y_offset, 2) != 0 {
        INPUT.vk_lbut = 0;
        return 0;
    }
    INPUT.vk_lbut = 0;
    if SEL.capbut != -1 {
        let mut p = POINT { x: 0, y: 0 };
        let b = GUI_BUFS.but_vec[(SEL.capbut as usize) as usize];
        dd_logical_to_window(b.x + VIEW.x_offset, b.y + VIEW.y_offset, &mut p.x, &mut p.y);
        ClientToScreen(wnd, &mut p);
        SetCursorPos(p.x, p.y);
        ReleaseCapture();
        ShowCursor(1);
        if (b.flags & BUTF_MOVEEXEC) == 0 {
            exec_cmd(SEL.lcmd, 0);
        }
        SEL.capbut = -1;
    } else {
        exec_cmd(SEL.lcmd, 0);
    }
    0
}

pub fn main_init() -> i32 {
    unsafe {
        GUI_CURSORS.only = LoadCursorA(APP.instance, IDCU_ONLY as *const u8);
        GUI_CURSORS.take = LoadCursorA(APP.instance, IDCU_TAKE as *const u8);
        GUI_CURSORS.drop = LoadCursorA(APP.instance, IDCU_DROP as *const u8);
        GUI_CURSORS.attack = LoadCursorA(APP.instance, IDCU_ATTACK as *const u8);
        GUI_CURSORS.raise = LoadCursorA(APP.instance, IDCU_RAISE as *const u8);
        GUI_CURSORS.give = LoadCursorA(APP.instance, IDCU_GIVE as *const u8);
        GUI_CURSORS.use_ = LoadCursorA(APP.instance, IDCU_USE as *const u8);
        GUI_CURSORS.usewith = LoadCursorA(APP.instance, IDCU_USEWITH as *const u8);
        GUI_CURSORS.swap = LoadCursorA(APP.instance, IDCU_SWAP as *const u8);
        GUI_CURSORS.sell = LoadCursorA(APP.instance, IDCU_SELL as *const u8);
        GUI_CURSORS.buy = LoadCursorA(APP.instance, IDCU_BUY as *const u8);
        GUI_CURSORS.look = LoadCursorA(APP.instance, IDCU_LOOK as *const u8);
        GUI_CURSORS.set = LoadCursorA(APP.instance, IDCU_SET as *const u8);
        GUI_CURSORS.spell = LoadCursorA(APP.instance, IDCU_SPELL as *const u8);
        GUI_CURSORS.pix = LoadCursorA(APP.instance, IDCU_PIX as *const u8);
        GUI_CURSORS.say = LoadCursorA(APP.instance, IDCU_SAY as *const u8);
        GUI_CURSORS.junk = LoadCursorA(APP.instance, IDCU_JUNK as *const u8);
        GUI_CURSORS.get = LoadCursorA(APP.instance, IDCU_GET as *const u8);

        GUI_COLORS.white = rgb2scr_at(irgb(31, 31, 31));
        GUI_COLORS.lightgray = rgb2scr_at(irgb(28, 28, 28));
        GUI_COLORS.gray = rgb2scr_at(irgb(22, 22, 22));
        GUI_COLORS.darkgray = rgb2scr_at(irgb(15, 15, 15));
        GUI_COLORS.black = rgb2scr_at(irgb(0, 0, 0));

        GUI_COLORS.lightred = rgb2scr_at(irgb(31, 0, 0));
        GUI_COLORS.red = rgb2scr_at(irgb(22, 0, 0));
        GUI_COLORS.darkred = rgb2scr_at(irgb(15, 0, 0));

        GUI_COLORS.lightgreen = rgb2scr_at(irgb(0, 31, 0));
        GUI_COLORS.green = rgb2scr_at(irgb(0, 22, 0));
        GUI_COLORS.darkgreen = rgb2scr_at(irgb(0, 15, 0));

        GUI_COLORS.lightblue = rgb2scr_at(irgb(5, 15, 31));
        GUI_COLORS.blue = rgb2scr_at(irgb(3, 10, 22));
        GUI_COLORS.darkblue = rgb2scr_at(irgb(1, 5, 15));

        GUI_COLORS.lightorange = rgb2scr_at(irgb(31, 20, 16));
        GUI_COLORS.orange = rgb2scr_at(irgb(31, 16, 8));
        GUI_COLORS.darkorange = rgb2scr_at(irgb(15, 8, 4));

        GUI_COLORS.text = rgb2scr_at(irgb(27, 22, 22));

        GUI_COLORS.health = GUI_COLORS.lightred;
        GUI_COLORS.mana = GUI_COLORS.lightblue;
        GUI_COLORS.endurance = rgb2scr_at(irgb(31, 31, 5));
        GUI_COLORS.shield = rgb2scr_at(irgb(31, 15, 5));

        let dv = &mut *(&raw mut GUI_BUFS.dot_vec);
        *dv = vec![CDot { flags: 0, x: 0, y: 0 }; MAX_DOT];
        set_dot(DOT_TL, 0, 0, 0);
        set_dot(DOT_BR, 800, 600, 0);
        set_dot(DOT_WEA, 180, 20 - VIEW.y_offset, DOTF_H | DOTF_V);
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

        let bv = &mut *(&raw mut GUI_BUFS.but_vec);
        *bv = vec![
            CBut { flags: 0, id: 0, val: 0, x: 0, y: 0, dx: 0, dy: 0, sqhitrad: 0 };
            MAX_BUT
        ];

        set_but(BUT_MAP, 400, 270, 0, BUTID_MAP, 0, BUTF_NOHIT);

        let wea = GUI_BUFS.dot_vec[(DOT_WEA as usize) as usize];
        for i in 0..12 {
            set_but(BUT_WEA_BEG + i as i32, wea.x + i as i32 * FDX, wea.y, 40, BUTID_WEA, 0, 0);
        }
        let inv = GUI_BUFS.dot_vec[(DOT_INV as usize) as usize];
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
        let con = GUI_BUFS.dot_vec[(DOT_CON as usize) as usize];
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
        let skl = GUI_BUFS.dot_vec[(DOT_SKL as usize) as usize];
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

        let scl = GUI_BUFS.dot_vec[(DOT_SCL as usize) as usize];
        let scr = GUI_BUFS.dot_vec[(DOT_SCR as usize) as usize];
        let scu = GUI_BUFS.dot_vec[(DOT_SCU as usize) as usize];
        let scd = GUI_BUFS.dot_vec[(DOT_SCD as usize) as usize];
        set_but(BUT_SCL_UP, scl.x, scu.y, 30, BUTID_SCL, 0, 0);
        set_but(BUT_SCL_TR, scl.x, scu.y + 10, 40, BUTID_SCL, 0, BUTF_CAPTURE | BUTF_MOVEEXEC);
        set_but(BUT_SCL_DW, scl.x, scd.y, 30, BUTID_SCL, 0, 0);

        set_but(BUT_SCR_UP, scr.x, scu.y, 30, BUTID_SCR, 0, 0);
        set_but(BUT_SCR_TR, scr.x, scu.y + 10, 40, BUTID_SCR, 0, BUTF_CAPTURE | BUTF_MOVEEXEC);
        set_but(BUT_SCR_DW, scr.x, scd.y, 30, BUTID_SCR, 0, 0);

        let gld = GUI_BUFS.dot_vec[(DOT_GLD as usize) as usize];
        let jnk = GUI_BUFS.dot_vec[(DOT_JNK as usize) as usize];
        let m = GUI_BUFS.dot_vec[(DOT_MOD as usize) as usize];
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
        SEL.capbut = -1;

        init_game();
        0
    }
}

pub fn main_exit() {
    unsafe {
        let dv = &mut *(&raw mut GUI_BUFS.dot_vec);
        dv.clear();
        dv.shrink_to_fit();
        let bv = &mut *(&raw mut GUI_BUFS.but_vec);
        bv.clear();
        bv.shrink_to_fit();
        let sv = &mut *(&raw mut GUI_BUFS.skltab_vec);
        sv.clear();
        sv.shrink_to_fit();
        GUI_PANEL.skltab_max = 0;
        GUI_PANEL.skltab_cnt = 0;
        exit_game();
    }
}

unsafe fn hi_res_ms() -> f64 {
    if LOOP_STATE.qpc_freq == 0 {
        let mut f = 0i64;
        QueryPerformanceFrequency(&mut f);
        LOOP_STATE.qpc_freq = f;
    }
    let mut now_qpc = 0i64;
    QueryPerformanceCounter(&mut now_qpc);
    now_qpc as f64 * 1000.0 / LOOP_STATE.qpc_freq as f64
}

unsafe fn get_target_frame_ms() -> f64 {
    if LOOP_STATE.cached_frame_ms <= 0.0 {
        let mut dm: DEVMODEA = std::mem::zeroed();
        dm.dmSize = std::mem::size_of::<DEVMODEA>() as u16;
        let mut hz = 120i32;
        if EnumDisplaySettingsA(ptr::null(), ENUM_CURRENT_SETTINGS, &mut dm) != 0
            && dm.dmDisplayFrequency >= 120
            && dm.dmDisplayFrequency <= 360
        {
            hz = dm.dmDisplayFrequency as i32;
        }
        LOOP_STATE.cached_frame_ms = 1000.0 / hz as f64;
    }
    LOOP_STATE.cached_frame_ms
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

    if RENDER_CFG.interp_enabled == 0 || NET.sockstate != 4 {
        RENDER_CFG.subtick_alpha = 0.0;
        LOOP_STATE.next_render_ms = 0.0;
        while APP.quit == 0 {
            pump_messages();
            let now_ms = hi_res_ms();
            let rem_ms = target_ms - now_ms;
            if rem_ms <= 0.0 {
                break;
            }
            wait_briefly(rem_ms);
            sound_mood();
        }
        return;
    }

    // Carry frame cadence seamlessly across server ticks to eliminate 24 Hz stutter.
    if LOOP_STATE.next_render_ms <= tick_start_ms - frame_ms * 2.0
        || LOOP_STATE.next_render_ms > tick_start_ms + frame_ms * 2.0
    {
        LOOP_STATE.next_render_ms = tick_start_ms + frame_ms;
    } else {
        LOOP_STATE.next_render_ms += frame_ms;
        if LOOP_STATE.next_render_ms < tick_start_ms {
            LOOP_STATE.next_render_ms = tick_start_ms + frame_ms;
        }
    }

    while APP.quit == 0 {
        pump_messages();
        let now_ms = hi_res_ms();
        let rem_tick_ms = target_ms - now_ms;
        if rem_tick_ms <= 0.0 {
            break;
        }

        let rem_frame_ms = LOOP_STATE.next_render_ms - now_ms;
        if rem_frame_ms <= 0.0 {
            let elapsed_ms = now_ms - tick_start_ms;
            RENDER_CFG.subtick_alpha = (elapsed_ms / tick_span_ms).clamp(0.0, 1.0) as f32;
            set_cmd_states();
            display();
            dd_flip();
            LOOP_STATE.next_render_ms += frame_ms;
            if LOOP_STATE.next_render_ms < now_ms {
                LOOP_STATE.next_render_ms = now_ms + frame_ms;
            }
        } else {
            wait_briefly(rem_frame_ms.min(rem_tick_ms));
        }
        sound_mood();
    }

    RENDER_CFG.subtick_alpha = 0.0;
}

#[repr(C)]
struct ClientInfoRaw {
    skip: u32,
    idle: u32,
    rest: [u8; 144],
}

const _: () = assert!(std::mem::size_of::<ClientInfoRaw>() == 152);

pub fn main_loop() -> i32 {
    unsafe {
        let mut ltick = 0i32;
        let mut nextframe_ms = hi_res_ms() + MPT as f64;
        LOOP_STATE.nextframe = GetTickCount().wrapping_add(MPT as u32);

        while APP.quit == 0 {
            GUI_RT.now = GetTickCount();
            poll_network();
            sound_gc();

            if NET.sockstate > 2 {
                while next_tick() != 0 {}
                do_tick();
                crate::autotest::tick();
                ltick += 1;

                if ltick == TICKS * 10 {
                    let mut ci = ClientInfoRaw {
                        skip: 0,
                        idle: 0,
                        rest: [0u8; 144],
                    };
                    dd_get_client_info(&mut ci as *mut ClientInfoRaw as *mut c_void);
                    ci.idle = (100 * GUI_CFG.idle / GUI_CFG.tota) as u32;
                    ci.skip = (100 * GUI_CFG.skip / GUI_CFG.tota) as u32;
                    cl_client_info(&ci as *const ClientInfoRaw as *const c_void);
                }

                if NET.sockstate == 4 && ltick % TICKS == 0 {
                    cl_ticker();
                }
            }

            let mut timediff = if NET.sockstate == 4 {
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
                    GUI_CFG.idle += timediff;
                } else {
                    GUI_CFG.skip -= timediff;
                }
                GUI_CFG.frames += 1;
                flip_at_ms(nextframe_ms);
            } else {
                GUI_CFG.skip -= timediff;
                pump_messages();
            }

            let q = SYNC.lasttick + SYNC.q_size;
            let tmp = if q > 4 {
                MPT - MPT / 4
            } else if q > 1 {
                MPT - 1
            } else if q > 0 {
                MPT
            } else {
                MPT + 1
            };

            nextframe_ms += tmp as f64;
            LOOP_STATE.nextframe = LOOP_STATE.nextframe.wrapping_add(tmp as u32);
            GUI_CFG.tota += tmp;
            if SYNC.tick % 24 == 0 {
                GUI_CFG.tota /= 2;
                GUI_CFG.skip /= 2;
                GUI_CFG.idle /= 2;
                GUI_CFG.frames /= 2;
            }
        }

        close_client();
        0
    }
}
