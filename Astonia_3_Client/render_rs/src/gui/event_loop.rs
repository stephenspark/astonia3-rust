//! Cross-platform input dispatch, GUI initialization/teardown, and high-refresh frame loop.
//! Driven by `winit::application::ApplicationHandler` in `app.rs`.

use std::ffi::c_void;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::app::APP;
use crate::audio::{sound_adjust_music_volume, sound_adjust_sfx_volume, sound_gc, sound_mood};
use crate::display::cache::rgb2scr_at;
use crate::display::text::{dd_text_linedown, dd_text_lineup};
use crate::display::window::{
    dd_flip, dd_get_client_info, dd_islost, dd_logical_to_window, dd_on_resize, dd_restore,
    dd_toggle_fullscreen, dd_toggle_widescreen, dd_window_to_logical, DD_CFG, VIEW,
};
use crate::game::map::init_game;
use crate::game::overlays::exit_game;
use crate::gui::actions::exec_cmd;
use crate::gui::cmd::{cmd_proc, CMD_STATE};
use crate::gui::frame::display;
use crate::gui::hud::{hd_cycle_target, hd_smart_interact};
use crate::gui::layout::{gui_get_modern_drawer_rects, set_but, set_dot, CBut, CDot};
use crate::gui::pick::{set_conoff, set_invoff, set_skloff};
use crate::gui::state::{
    gui_keyproc, set_cmd_states, BUT_CON_BEG, BUT_GLD, BUT_INV_BEG, BUT_JNK, BUT_MAP,
    BUT_MOD_COMB0, BUT_MOD_COMB1, BUT_MOD_COMB2, BUT_MOD_WALK0, BUT_MOD_WALK1, BUT_MOD_WALK2,
    BUT_SCL_DW, BUT_SCL_TR, BUT_SCL_UP, BUT_SCR_DW, BUT_SCR_TR, BUT_SCR_UP, BUT_SKL_BEG,
    BUT_WEA_BEG, CMD_USE_FKEYITEM, GUI_BUFS, GUI_CFG, GUI_COLORS, GUI_PANEL, GUI_RT, INPUT, SEL,
};
use crate::net::protocol::{cl_client_info, cl_ticker};
use crate::net::server_dispatch::do_tick;
use crate::net::{close_client, next_tick, poll_network, CON, NET, SYNC};
use crate::platform::{
    self, VK_ADD, VK_NUMPAD0, VK_OEM_4, VK_OEM_6, VK_OEM_MINUS, VK_OEM_PLUS, VK_RETURN, VK_SPACE,
    VK_SUBTRACT, VK_TAB, VK_F10, VK_F11, VK_F12, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9,
};
use crate::{
    hd_adjust_zoom, hd_invalidate_all_sprites, hd_login_active, hd_login_char, hd_login_key,
    hd_login_mouse, hd_login_sync_display, hd_mouse_event, hd_overlay_captures_mouse,
    hd_reload_shaders, hd_reset_zoom, hd_toggle_minimap, hd_toggle_photo_mode, RENDER_CFG,
};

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

const TICKS: i32 = 24;
const MPT: i32 = 1000 / TICKS;
const MPT_F64: f64 = 1000.0 / (TICKS as f64);

struct LoopState {
    nextframe: u32,
    wheel_delta: i32,
    next_render_ms: f64,
}

static mut LOOP_STATE: LoopState = LoopState {
    nextframe: 0,
    wheel_delta: 0,
    next_render_ms: 0.0,
};

static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

#[inline]
fn hi_res_ms() -> f64 {
    let start = MONOTONIC_EPOCH.get_or_init(Instant::now);
    start.elapsed().as_secs_f64() * 1000.0
}

#[inline]
fn ms_to_instant(target_ms: f64) -> Instant {
    let start = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let clamped = target_ms.max(0.0);
    *start + Duration::from_secs_f64(clamped / 1000.0)
}

#[inline]
fn irgb(r: u32, g: u32, b: u32) -> usize {
    (((r & 31) << 10) | ((g & 31) << 5) | (b & 31)) as usize
}

pub fn handle_resize(w: i32, h: i32) {
    unsafe {
        GUI_CFG.winxres = w;
        GUI_CFG.winyres = h;
        dd_on_resize(w, h);
    }
}

pub fn handle_mouse_move(sx: i32, sy: i32) {
    platform::set_cursor_pos(sx, sy);
    unsafe {
        if APP.quit != 0 {
            return;
        }
        if hd_login_active() != 0 {
            let (mut lx, mut ly) = (0, 0);
            dd_window_to_logical(sx, sy, &mut lx, &mut ly);
            hd_login_mouse(lx, ly, 0);
            return;
        }
        dd_window_to_logical(sx, sy, &raw mut INPUT.mousex, &raw mut INPUT.mousey);
        INPUT.mousex -= VIEW.x_offset;
        INPUT.mousey -= VIEW.y_offset;
        if hd_mouse_event(INPUT.mousex + VIEW.x_offset, INPUT.mousey + VIEW.y_offset, 0) != 0 {
            return;
        }
        if SEL.capbut != -1 && (INPUT.mousex != 400 || INPUT.mousey != 300) {
            INPUT.mousedx += INPUT.mousex - 400;
            INPUT.mousedy += INPUT.mousey - 300;
            let (mut wx, mut wy) = (0, 0);
            dd_logical_to_window(400 + VIEW.x_offset, 300 + VIEW.y_offset, &mut wx, &mut wy);
            platform::set_cursor_position_px(wx, wy);
        }
        if SEL.butsel != -1
            && INPUT.vk_lbut != 0
            && (GUI_BUFS.but_vec[SEL.butsel as usize].flags & BUTF_MOVEEXEC) != 0
        {
            exec_cmd(SEL.lcmd, 0);
        }
    }
}

/// `button`: `0` = left, `1` = right, `2` = middle.
pub fn handle_mouse_button(button: u8, pressed: bool) {
    unsafe {
        if APP.quit != 0 {
            return;
        }
        if hd_login_active() != 0 {
            if button == 0 {
                let (sx, sy) = platform::cursor_pos();
                let (mut lx, mut ly) = (0, 0);
                dd_window_to_logical(sx, sy, &mut lx, &mut ly);
                hd_login_mouse(lx, ly, if pressed { 1 } else { 2 });
            }
            return;
        }

        match (button, pressed) {
            (0, true) => {
                if hd_mouse_event(INPUT.mousex + VIEW.x_offset, INPUT.mousey + VIEW.y_offset, 1)
                    != 0
                {
                    return;
                }
                INPUT.vk_lbut = 1;
                if SEL.butsel != -1
                    && SEL.capbut == -1
                    && (GUI_BUFS.but_vec[SEL.butsel as usize].flags & BUTF_CAPTURE) != 0
                {
                    platform::set_cursor_visible(false);
                    INPUT.mousedx = 0;
                    INPUT.mousedy = 0;
                    let (mut wx, mut wy) = (0, 0);
                    dd_logical_to_window(VIEW.XRES / 2, VIEW.YRES / 2, &mut wx, &mut wy);
                    platform::set_cursor_position_px(wx, wy);
                    SEL.capbut = SEL.butsel;
                }
            }
            (0, false) => handle_lbutton_up(),
            (1, true) => {
                if hd_overlay_captures_mouse(
                    INPUT.mousex + VIEW.x_offset,
                    INPUT.mousey + VIEW.y_offset,
                ) != 0
                {
                    return;
                }
                INPUT.vk_rbut = 1;
            }
            (1, false) => {
                if hd_overlay_captures_mouse(
                    INPUT.mousex + VIEW.x_offset,
                    INPUT.mousey + VIEW.y_offset,
                ) != 0
                {
                    INPUT.vk_rbut = 0;
                    return;
                }
                INPUT.vk_rbut = 0;
                exec_cmd(SEL.rcmd, 0);
            }
            _ => {}
        }
    }
}

unsafe fn handle_lbutton_up() {
    if hd_mouse_event(INPUT.mousex + VIEW.x_offset, INPUT.mousey + VIEW.y_offset, 2) != 0 {
        INPUT.vk_lbut = 0;
        return;
    }
    INPUT.vk_lbut = 0;
    if SEL.capbut != -1 {
        let b = GUI_BUFS.but_vec[SEL.capbut as usize];
        let (mut wx, mut wy) = (0, 0);
        dd_logical_to_window(b.x + VIEW.x_offset, b.y + VIEW.y_offset, &mut wx, &mut wy);
        platform::set_cursor_position_px(wx, wy);
        platform::set_cursor_visible(true);
        if (b.flags & BUTF_MOVEEXEC) == 0 {
            exec_cmd(SEL.lcmd, 0);
        }
        SEL.capbut = -1;
    } else {
        exec_cmd(SEL.lcmd, 0);
    }
}

/// `delta`: normalized wheel units where one notch is `120`.
pub fn handle_mouse_wheel(delta: i32) {
    unsafe {
        if APP.quit != 0 || hd_login_active() != 0 || delta == 0 {
            return;
        }
        if RENDER_CFG.show_overlay != 0
            && hd_overlay_captures_mouse(
                INPUT.mousex + VIEW.x_offset,
                INPUT.mousey + VIEW.y_offset,
            ) != 0
        {
            return;
        }
        LOOP_STATE.wheel_delta += delta;

        if platform::ctrl_down() {
            while LOOP_STATE.wheel_delta >= 120 {
                hd_adjust_zoom(0.10);
                LOOP_STATE.wheel_delta -= 120;
            }
            while LOOP_STATE.wheel_delta <= -120 {
                hd_adjust_zoom(-0.10);
                LOOP_STATE.wheel_delta += 120;
            }
            return;
        }
        let mx = INPUT.mousex;
        let my = INPUT.mousey;
        // 1. Chat log wheel scrolling
        if (RENDER_CFG.modern_hud == 0 && (225..=630).contains(&mx) && (432..=596).contains(&my))
            || (RENDER_CFG.modern_hud != 0
                && (8..=360).contains(&(mx + VIEW.x_offset))
                && (my + VIEW.y_offset) >= VIEW.YRES - 160)
        {
            while LOOP_STATE.wheel_delta >= 120 {
                dd_text_lineup();
                LOOP_STATE.wheel_delta -= 120;
            }
            while LOOP_STATE.wheel_delta <= -120 {
                dd_text_linedown();
                LOOP_STATE.wheel_delta += 120;
            }
            return;
        }

        // 2. Modern HUD drawer wheel scrolling (Bag, Container, Skills)
        if RENDER_CFG.modern_hud != 0 {
            let (mut bx0, mut by0, mut bx1, mut by1) = (0, 0, 0, 0);
            let (mut cx0, mut cy0, mut cx1, mut cy1) = (0, 0, 0, 0);
            let (mut sx0, mut sy0, mut sx1, mut sy1) = (0, 0, 0, 0);
            gui_get_modern_drawer_rects(
                &mut bx0, &mut by0, &mut bx1, &mut by1, &mut cx0, &mut cy0, &mut cx1, &mut cy1,
                &mut sx0, &mut sy0, &mut sx1, &mut sy1,
            );
            let in_bag = (RENDER_CFG.drawer_mode == 1 || CON.cnt > 0)
                && (bx0..=bx1).contains(&mx)
                && (by0..=by1).contains(&my);
            let in_con = CON.cnt > 0 && (cx0..=cx1).contains(&mx) && (cy0..=cy1).contains(&my);
            let in_skl = RENDER_CFG.drawer_mode == 2
                && CON.cnt == 0
                && GUI_PANEL.display_help == 0
                && GUI_PANEL.display_quest == 0
                && (sx0..=sx1).contains(&mx)
                && (sy0..=sy1).contains(&my);

            if in_bag {
                while LOOP_STATE.wheel_delta >= 120 {
                    set_invoff(1, -1);
                    LOOP_STATE.wheel_delta -= 120;
                }
                while LOOP_STATE.wheel_delta <= -120 {
                    set_invoff(1, 1);
                    LOOP_STATE.wheel_delta += 120;
                }
                return;
            }
            if in_con {
                while LOOP_STATE.wheel_delta >= 120 {
                    set_conoff(1, -1);
                    LOOP_STATE.wheel_delta -= 120;
                }
                while LOOP_STATE.wheel_delta <= -120 {
                    set_conoff(1, 1);
                    LOOP_STATE.wheel_delta += 120;
                }
                return;
            }
            if in_skl {
                while LOOP_STATE.wheel_delta >= 120 {
                    set_skloff(1, -1);
                    LOOP_STATE.wheel_delta -= 120;
                }
                while LOOP_STATE.wheel_delta <= -120 {
                    set_skloff(1, 1);
                    LOOP_STATE.wheel_delta += 120;
                }
                return;
            }
        }

        // Discard unused wheel notches (legacy vk_special wheel spell menu removed).
        LOOP_STATE.wheel_delta = 0;
    }
}

pub fn handle_key_down(vk: i32) {
    unsafe {
        if APP.quit != 0 {
            return;
        }
        if hd_login_active() != 0 {
            if vk == VK_F9 {
                dd_toggle_widescreen();
                hd_login_sync_display(DD_CFG.windowed, RENDER_CFG.widescreen);
                return;
            }
            if vk == VK_F11 || (vk == VK_RETURN && platform::alt_down()) {
                dd_toggle_fullscreen();
                hd_login_sync_display(DD_CFG.windowed, RENDER_CFG.widescreen);
                return;
            }
            hd_login_key(
                vk as u32,
                if platform::shift_down() { 1 } else { 0 },
                if platform::ctrl_down() { 1 } else { 0 },
            );
            return;
        }

        if vk == VK_F5 {
            RENDER_CFG.shader_mode = (RENDER_CFG.shader_mode + 2) % 3;
            return;
        }
        if vk == VK_F6 {
            RENDER_CFG.interp_enabled = if RENDER_CFG.interp_enabled != 0 { 0 } else { 1 };
            if RENDER_CFG.interp_enabled == 0 {
                RENDER_CFG.subtick_alpha = 0.0;
            }
            return;
        }
        if vk == VK_F7 {
            RENDER_CFG.show_fps = if RENDER_CFG.show_fps != 0 { 0 } else { 1 };
            return;
        }
        if vk == VK_F8 {
            RENDER_CFG.fonts_enabled = if RENDER_CFG.fonts_enabled != 0 { 0 } else { 1 };
            return;
        }
        if vk == VK_F9 {
            dd_toggle_widescreen();
            return;
        }
        if vk == VK_F10 {
            RENDER_CFG.sprites_enabled = if RENDER_CFG.sprites_enabled != 0 { 0 } else { 1 };
            hd_invalidate_all_sprites();
            return;
        }
        if vk == VK_F11 || (vk == VK_RETURN && platform::alt_down()) {
            dd_toggle_fullscreen();
            return;
        }
        if vk == VK_F12 {
            RENDER_CFG.show_overlay = if RENDER_CFG.show_overlay != 0 { 0 } else { 1 };
            return;
        }
        if platform::ctrl_down() {
            if vk == VK_OEM_PLUS || vk == VK_ADD {
                sound_adjust_sfx_volume(10);
                return;
            }
            if vk == VK_OEM_MINUS || vk == VK_SUBTRACT {
                sound_adjust_sfx_volume(-10);
                return;
            }
            if vk == VK_OEM_6 {
                sound_adjust_music_volume(10);
                return;
            }
            if vk == VK_OEM_4 {
                sound_adjust_music_volume(-10);
                return;
            }
            if vk == b'0' as i32 || vk == VK_NUMPAD0 {
                hd_reset_zoom();
                return;
            }
            if vk == b'R' as i32 {
                hd_reload_shaders();
                return;
            }
            if vk == b'M' as i32 {
                hd_toggle_minimap();
                return;
            }
            if vk == b'P' as i32 {
                hd_toggle_photo_mode();
                return;
            }
            if vk == b'H' as i32 {
                RENDER_CFG.modern_hud = if RENDER_CFG.modern_hud != 0 { 0 } else { 1 };
                RENDER_CFG.drawer_mode = 0;
                RENDER_CFG.viewport_dirty = 1;
                return;
            }
            if vk == b'I' as i32 {
                if RENDER_CFG.modern_hud != 0 {
                    RENDER_CFG.drawer_mode = if RENDER_CFG.drawer_mode == 1 { 0 } else { 1 };
                }
                return;
            }
            if vk == b'K' as i32 {
                if RENDER_CFG.modern_hud != 0 {
                    RENDER_CFG.drawer_mode = if RENDER_CFG.drawer_mode == 2 { 0 } else { 2 };
                }
                return;
            }
            if vk == b'E' as i32 || vk == VK_SPACE {
                hd_smart_interact();
                return;
            }
        }
        if vk == VK_TAB && CMD_STATE.cmdline[0] == 0 {
            hd_cycle_target(if platform::shift_down() { 1 } else { 0 });
            return;
        }
        if RENDER_CFG.action_keys != 0 && !platform::ctrl_down() && !platform::alt_down() {
            if vk == VK_RETURN {
                if RENDER_CFG.chat_focused == 0 {
                    RENDER_CFG.chat_focused = 1;
                    return;
                }
            } else if RENDER_CFG.chat_focused == 0 {
                if vk == b'E' as i32 || vk == VK_SPACE {
                    hd_smart_interact();
                    return;
                }
                if vk == b'I' as i32 {
                    if RENDER_CFG.modern_hud != 0 {
                        RENDER_CFG.drawer_mode = if RENDER_CFG.drawer_mode == 1 { 0 } else { 1 };
                    }
                    return;
                }
                if vk == b'K' as i32 {
                    if RENDER_CFG.modern_hud != 0 {
                        RENDER_CFG.drawer_mode = if RENDER_CFG.drawer_mode == 2 { 0 } else { 2 };
                    }
                    return;
                }
                if vk == b'1' as i32 && GUI_RT.fkeyitem[0] != 0 {
                    exec_cmd(CMD_USE_FKEYITEM, 0);
                    return;
                }
                if vk == b'2' as i32 && GUI_RT.fkeyitem[1] != 0 {
                    exec_cmd(CMD_USE_FKEYITEM, 1);
                    return;
                }
                if vk == b'3' as i32 && GUI_RT.fkeyitem[2] != 0 {
                    exec_cmd(CMD_USE_FKEYITEM, 2);
                    return;
                }
                if vk == b'4' as i32 && GUI_RT.fkeyitem[3] != 0 {
                    exec_cmd(CMD_USE_FKEYITEM, 3);
                    return;
                }
            }
        }
        gui_keyproc(vk);
    }
}

pub fn handle_char(ch: char) {
    let code = ch as u32;
    if code == 0 || code > 255 {
        return;
    }
    unsafe {
        if APP.quit != 0 {
            return;
        }
        if hd_login_active() != 0 {
            hd_login_char(code);
            return;
        }
        if code == 9 && CMD_STATE.cmdline[0] == 0 {
            return;
        }
        if RENDER_CFG.action_keys != 0 {
            if code == 13 {
                if RENDER_CFG.chat_focused != 0 {
                    cmd_proc(13);
                    RENDER_CFG.chat_focused = 0;
                }
                return;
            }
            if RENDER_CFG.chat_focused == 0 {
                if code == b'/' as u32 || code == b'#' as u32 {
                    RENDER_CFG.chat_focused = 1;
                    cmd_proc(code as i32);
                }
                return;
            }
        }
        cmd_proc(code as i32);
    }
}

pub fn main_init() -> i32 {
    unsafe {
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

        let wea = GUI_BUFS.dot_vec[DOT_WEA as usize];
        for i in 0..12 {
            set_but(BUT_WEA_BEG + i as i32, wea.x + i as i32 * FDX, wea.y, 40, BUTID_WEA, 0, 0);
        }
        let inv = GUI_BUFS.dot_vec[DOT_INV as usize];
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
        let con = GUI_BUFS.dot_vec[DOT_CON as usize];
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
        let skl = GUI_BUFS.dot_vec[DOT_SKL as usize];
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

        let scl = GUI_BUFS.dot_vec[DOT_SCL as usize];
        let scr = GUI_BUFS.dot_vec[DOT_SCR as usize];
        let scu = GUI_BUFS.dot_vec[DOT_SCU as usize];
        let scd = GUI_BUFS.dot_vec[DOT_SCD as usize];
        set_but(BUT_SCL_UP, scl.x, scu.y, 30, BUTID_SCL, 0, 0);
        set_but(BUT_SCL_TR, scl.x, scu.y + 10, 40, BUTID_SCL, 0, BUTF_CAPTURE | BUTF_MOVEEXEC);
        set_but(BUT_SCL_DW, scl.x, scd.y, 30, BUTID_SCL, 0, 0);

        set_but(BUT_SCR_UP, scr.x, scu.y, 30, BUTID_SCR, 0, 0);
        set_but(BUT_SCR_TR, scr.x, scu.y + 10, 40, BUTID_SCR, 0, BUTF_CAPTURE | BUTF_MOVEEXEC);
        set_but(BUT_SCR_DW, scr.x, scd.y, 30, BUTID_SCR, 0, 0);

        let gld = GUI_BUFS.dot_vec[DOT_GLD as usize];
        let jnk = GUI_BUFS.dot_vec[DOT_JNK as usize];
        let m = GUI_BUFS.dot_vec[DOT_MOD as usize];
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

#[repr(C)]
struct ClientInfoRaw {
    skip: u32,
    idle: u32,
    rest: [u8; 144],
}

const _: () = assert!(std::mem::size_of::<ClientInfoRaw>() == 152);

/// Non-blocking, event-loop-driven game tick & high-refresh interpolation controller.
pub struct GameLoop {
    ltick: i32,
    nextframe_ms: f64,
    tick_start_ms: f64,
    tick_span_ms: f64,
    in_subtick: bool,
    closed: bool,
}

impl GameLoop {
    pub fn new() -> Self {
        let now_ms = hi_res_ms();
        unsafe {
            LOOP_STATE.nextframe = crate::util::ticks_ms().wrapping_add(MPT as u32);
            LOOP_STATE.next_render_ms = 0.0;
        }
        Self {
            ltick: 0,
            nextframe_ms: now_ms + MPT as f64,
            tick_start_ms: now_ms,
            tick_span_ms: MPT_F64,
            in_subtick: false,
            closed: false,
        }
    }

    /// Advances the game simulation and/or renders an interpolated sub-tick frame.
    /// Returns the `Instant` at which `winit` should wake up next.
    pub fn step(&mut self) -> Instant {
        unsafe {
            if APP.quit != 0 {
                self.shutdown();
                return Instant::now();
            }

            let frame_ms = platform::refresh_frame_ms();
            let now_ms = hi_res_ms();

            // Sub-tick interpolation phase between server ticks
            if self.in_subtick {
                if now_ms >= self.nextframe_ms {
                    self.finish_tick();
                } else if RENDER_CFG.interp_enabled != 0 && NET.sockstate == 4 {
                    if now_ms >= LOOP_STATE.next_render_ms {
                        let elapsed_ms = now_ms - self.tick_start_ms;
                        RENDER_CFG.subtick_alpha =
                            (elapsed_ms / self.tick_span_ms).clamp(0.0, 1.0) as f32;
                        set_cmd_states();
                        display();
                        dd_flip();
                        LOOP_STATE.next_render_ms += frame_ms;
                        if LOOP_STATE.next_render_ms < now_ms {
                            LOOP_STATE.next_render_ms = now_ms + frame_ms;
                        }
                    }
                    sound_mood();
                    let wake_ms = self.nextframe_ms.min(LOOP_STATE.next_render_ms);
                    return ms_to_instant(wake_ms);
                } else {
                    sound_mood();
                    return ms_to_instant(self.nextframe_ms);
                }
            }

            // Server tick phase
            GUI_RT.now = crate::util::ticks_ms();
            poll_network();
            sound_gc();

            let mut ticked = false;
            if NET.sockstate > 2 {
                while next_tick() != 0 {}
                ticked = do_tick() != 0;
                crate::autotest::tick();
                self.ltick += 1;

                if self.ltick == crate::net::current_tickrate() * 10 {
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

                if NET.sockstate == 4 && self.ltick % crate::net::current_tickrate() == 0 {
                    cl_ticker();
                }
            }

            // Never rewind subtick_alpha back to 0.0 on a queue underrun (when no new server tick
            // arrived yet) — holding at 1.0 prevents visible backwards tile-to-tile snaps!
            if NET.sockstate == 4 && RENDER_CFG.interp_enabled != 0 {
                RENDER_CFG.subtick_alpha = if ticked { 0.0 } else { 1.0 };
            }

            let tps = crate::net::current_tickrate();
            let mpt_f64 = 1000.0 / (tps as f64);
            let mpt = mpt_f64.round() as i32;

            let mut timediff = if NET.sockstate == 4 {
                (self.nextframe_ms - hi_res_ms()) as i32
            } else {
                1
            };

            if dd_islost() != 0 {
                dd_restore();
                self.finish_tick();
                return ms_to_instant(self.nextframe_ms);
            } else if timediff > -mpt / 2 {
                set_cmd_states();
                display();
                timediff = (self.nextframe_ms - hi_res_ms()) as i32;
                if timediff > 0 {
                    GUI_CFG.idle += timediff;
                } else {
                    GUI_CFG.skip -= timediff;
                }
                GUI_CFG.frames += 1;

                let tick_end = hi_res_ms();
                if ticked || RENDER_CFG.interp_enabled == 0 {
                    let raw_span = self.nextframe_ms - now_ms;
                    let span = if raw_span < 4.0 || raw_span > mpt_f64 * 2.0 {
                        mpt_f64
                    } else {
                        raw_span
                    };
                    self.tick_start_ms = now_ms;
                    self.tick_span_ms = span;
                } else {
                    // Stay pinned smoothly at alpha=1.0 until the next real server tick lands.
                    self.tick_start_ms = now_ms - mpt_f64;
                    self.tick_span_ms = mpt_f64;
                }

                dd_flip();

                if RENDER_CFG.interp_enabled == 0 || NET.sockstate != 4 {
                    RENDER_CFG.subtick_alpha = 0.0;
                    LOOP_STATE.next_render_ms = 0.0;
                    self.in_subtick = true;
                    return ms_to_instant(self.nextframe_ms);
                }

                // Carry frame cadence seamlessly across server ticks to eliminate 24 Hz stutter.
                if LOOP_STATE.next_render_ms <= tick_end - frame_ms * 2.0
                    || LOOP_STATE.next_render_ms > tick_end + frame_ms * 2.0
                {
                    LOOP_STATE.next_render_ms = tick_end + frame_ms;
                } else {
                    LOOP_STATE.next_render_ms += frame_ms;
                    if LOOP_STATE.next_render_ms < tick_end {
                        LOOP_STATE.next_render_ms = tick_end + frame_ms;
                    }
                }
                self.in_subtick = true;
                let wake_ms = self.nextframe_ms.min(LOOP_STATE.next_render_ms);
                ms_to_instant(wake_ms)
            } else {
                GUI_CFG.skip -= timediff;
                self.finish_tick();
                Instant::now()
            }
        }
    }

    unsafe fn finish_tick(&mut self) {
        self.in_subtick = false;

        let tps = crate::net::current_tickrate();
        let mpt_f64 = 1000.0 / (tps as f64);
        // Dynamic pacing matching negotiated server tickrate (24 Hz legacy or 60 Hz modern).
        let q = SYNC.lasttick + SYNC.q_size;
        let tmp = compute_tick_interval_ms(q, tps);

        self.nextframe_ms += tmp;
        // Clamp runaway drift if the window was minimized/dragged
        let now_ms = hi_res_ms();
        if self.nextframe_ms < now_ms - mpt_f64 * 4.0 || self.nextframe_ms > now_ms + mpt_f64 * 4.0 {
            self.nextframe_ms = now_ms + mpt_f64;
        }
        LOOP_STATE.nextframe = LOOP_STATE.nextframe.wrapping_add(tmp.round() as u32);
        GUI_CFG.tota += tmp.round() as i32;
        if SYNC.tick % tps == 0 {
            GUI_CFG.tota /= 2;
            GUI_CFG.skip /= 2;
            GUI_CFG.idle /= 2;
            GUI_CFG.frames /= 2;
        }
    }

    pub fn shutdown(&mut self) {
        if !self.closed {
            self.closed = true;
            close_client();
        }
    }
}

pub(crate) fn compute_tick_interval_ms(buffered_ticks: i32, tickrate: i32) -> f64 {
    let mpt = 1000.0 / (tickrate.clamp(12, 120) as f64);
    if buffered_ticks > 4 {
        mpt * 0.75
    } else if buffered_ticks > 2 {
        mpt * 0.96
    } else if buffered_ticks >= 1 {
        mpt
    } else {
        mpt * 1.04
    }
}

#[cfg(test)]
#[path = "event_loop_tests.rs"]
mod tests;
