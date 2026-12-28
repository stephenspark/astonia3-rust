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
    dd_cfg, dd_flip, dd_get_client_info, dd_islost, dd_logical_to_window, dd_on_resize, dd_restore,
    dd_toggle_fullscreen, dd_toggle_widescreen, dd_window_to_logical, view,
};
use crate::game::map::init_game;
use crate::game::overlays::exit_game;
use crate::gui::actions::exec_cmd;
use crate::gui::cmd::{CMD_STATE, cmd_proc};
use crate::gui::frame::display;
use crate::gui::hud::{hd_cycle_target, hd_quick_loot, hd_smart_interact};
use crate::gui::layout::{CBut, CDot, gui_get_modern_drawer_rects, set_but, set_dot};
use crate::gui::pick::{set_conoff, set_invoff, set_skloff};
use crate::gui::state::{
    BUT_CON_BEG, BUT_GLD, BUT_INV_BEG, BUT_JNK, BUT_MAP, BUT_MOD_COMB0, BUT_MOD_COMB1,
    BUT_MOD_COMB2, BUT_MOD_WALK0, BUT_MOD_WALK1, BUT_MOD_WALK2, BUT_SCL_DW, BUT_SCL_TR, BUT_SCL_UP,
    BUT_SCR_DW, BUT_SCR_TR, BUT_SCR_UP, BUT_SKL_BEG, BUT_WEA_BEG, CMD_USE_FKEYITEM, GUI_BUFS,
    GUI_RT, gui_cfg, gui_keyproc, gui_panel, input, sel, set_cmd_states, with_gui_cfg,
    with_gui_colors, with_gui_panel, with_input, with_sel,
};
use crate::net::protocol::{cl_client_info, cl_ticker};
use crate::net::server_dispatch::do_tick;
use crate::net::{CON, NET, SYNC, close_client, next_tick, poll_network};
use crate::platform::{
    self, VK_ADD, VK_F5, VK_F6, VK_F7, VK_F9, VK_F10, VK_F11, VK_F12, VK_NUMPAD0, VK_OEM_4,
    VK_OEM_6, VK_OEM_MINUS, VK_OEM_PLUS, VK_RETURN, VK_SPACE, VK_SUBTRACT, VK_TAB,
};
use crate::{
    hd_adjust_zoom, hd_login_active, hd_login_char, hd_login_key, hd_login_mouse,
    hd_login_sync_display, hd_mouse_event, hd_overlay_captures_mouse, hd_reload_art,
    hd_reload_shaders, hd_reset_zoom, hd_set_sprites_enabled, hd_toggle_minimap,
    hd_toggle_photo_mode, render_cfg, with_render_cfg,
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

use std::cell::Cell;

#[derive(Copy, Clone)]
struct LoopState {
    wheel_delta: i32,
    next_render_ms: f64,
}

thread_local! {
    static LOOP_STATE: Cell<LoopState> = const { Cell::new(LoopState { wheel_delta: 0, next_render_ms: 0.0 }) };
}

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
    with_gui_cfg(|c| {
        c.winxres = w;
        c.winyres = h;
    });
    dd_on_resize(w, h);
}

pub fn handle_mouse_move(sx: i32, sy: i32) {
    platform::set_cursor_pos(sx, sy);
    if APP.with_borrow(|app| app.quit != 0) {
        return;
    }
    if hd_login_active() != 0 {
        let (mut lx, mut ly) = (0, 0);
        dd_window_to_logical(sx, sy, &mut lx, &mut ly);
        hd_login_mouse(lx, ly, 0);
        return;
    }
    let (mut lx, mut ly) = (0, 0);
    dd_window_to_logical(sx, sy, &mut lx, &mut ly);
    let mx = lx - view().x_offset;
    let my = ly - view().y_offset;
    with_input(|i| {
        i.mousex = mx;
        i.mousey = my;
    });
    let s = sel();
    if s.capbut != -1 {
        let anchor_x = view().XRES / 2;
        let anchor_y = view().YRES / 2;
        if lx != anchor_x || ly != anchor_y {
            with_input(|i| {
                i.mousedx += lx - anchor_x;
                i.mousedy += ly - anchor_y;
            });
            let (mut wx, mut wy) = (0, 0);
            dd_logical_to_window(anchor_x, anchor_y, &mut wx, &mut wy);
            platform::set_cursor_position_px(wx, wy);
        }
        if s.butsel != -1
            && input().vk_lbut != 0
            && GUI_BUFS.with_borrow(|b| (b.but_vec[s.butsel as usize].flags & BUTF_MOVEEXEC) != 0)
        {
            exec_cmd(s.lcmd, 0);
        }
        return;
    }
    if hd_mouse_event(lx, ly, 0) != 0 {
        return;
    }
    if s.butsel != -1
        && input().vk_lbut != 0
        && GUI_BUFS.with_borrow(|b| (b.but_vec[s.butsel as usize].flags & BUTF_MOVEEXEC) != 0)
    {
        exec_cmd(s.lcmd, 0);
    }
}

/// `button`: `0` = left, `1` = right, `2` = middle.
pub fn handle_mouse_button(button: u8, pressed: bool) {
    if APP.with_borrow(|app| app.quit != 0) {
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

    let inp = input();
    match (button, pressed) {
        (0, true) => {
            if hd_mouse_event(inp.mousex + view().x_offset, inp.mousey + view().y_offset, 1) != 0 {
                return;
            }
            if let Some(op) = crate::hd_armed_spell() {
                cast_armed_spell_at_cursor(op);
                crate::hd_set_armed_spell(None);
                return;
            }
            with_input(|i| i.vk_lbut = 1);
            let s = sel();
            if s.butsel != -1
                && s.capbut == -1
                && GUI_BUFS
                    .with_borrow(|b| (b.but_vec[s.butsel as usize].flags & BUTF_CAPTURE) != 0)
            {
                platform::set_cursor_visible(false);
                with_input(|i| {
                    i.mousedx = 0;
                    i.mousedy = 0;
                });
                let (mut wx, mut wy) = (0, 0);
                dd_logical_to_window(view().XRES / 2, view().YRES / 2, &mut wx, &mut wy);
                platform::set_cursor_position_px(wx, wy);
                with_sel(|sl| sl.capbut = sl.butsel);
            }
        }
        (0, false) => handle_lbutton_up(),
        (1, true) => {
            let lx = inp.mousex + view().x_offset;
            let ly = inp.mousey + view().y_offset;
            if crate::hd_spell_bar_rclick(lx, ly) {
                return;
            }
            if hd_overlay_captures_mouse(lx, ly) != 0 {
                return;
            }
            if crate::hd_armed_spell().is_some() {
                crate::hd_set_armed_spell(None);
                return;
            }
            with_input(|i| i.vk_rbut = 1);
        }
        (1, false) => {
            let lx = inp.mousex + view().x_offset;
            let ly = inp.mousey + view().y_offset;
            if hd_overlay_captures_mouse(lx, ly) != 0 {
                with_input(|i| i.vk_rbut = 0);
                return;
            }
            if input().vk_rbut == 0 {
                return;
            }
            with_input(|i| i.vk_rbut = 0);
            exec_cmd(sel().rcmd, 0);
        }
        _ => {}
    }
}

fn cast_armed_spell_at_cursor(op: u8) {
    use crate::gui::pick::get_near_char;
    use crate::hd_unproject_world;
    use crate::net::protocol::{CL_BALL, CL_BLESS, CL_FIREBALL, CL_HEAL, cmd_some_spell};
    use crate::net::server_map::{MAPDX, MAPDY};
    use crate::net::{WORLD, player_state};

    let s = sel();
    let inp = input();
    let mut wmx = inp.mousex;
    let mut wmy = inp.mousey;
    unsafe {
        hd_unproject_world(inp.mousex, inp.mousey, &mut wmx, &mut wmy);
    }
    // Pick any character directly under the cursor even when Ctrl (`vk_char`) isn't held,
    // so armed Spell Bar casts (Heal/Bless on allies, Fireball/Ball on foes) work with a plain click!
    let picked_chr = if s.chrsel != -1 { s.chrsel } else { get_near_char(wmx, wmy) };
    let center_mn = (MAPDX * MAPDY / 2) as i32;
    match op {
        CL_FIREBALL | CL_BALL => {
            if picked_chr != -1 && picked_chr != center_mn {
                let cn = WORLD.with_borrow(|w| w.map[picked_chr as usize].cn as i32);
                if cn != 0 {
                    cmd_some_spell(op as i32, 0, 0, cn);
                    return;
                }
            }
            if s.mapsel != -1 {
                let wx = player_state().originx - (MAPDX as i32) / 2 + (s.mapsel % (MAPDX as i32));
                let wy = player_state().originy - (MAPDY as i32) / 2 + (s.mapsel / (MAPDX as i32));
                cmd_some_spell(op as i32, wx, wy, 0);
            }
        }
        CL_BLESS | CL_HEAL => {
            if picked_chr != -1 && picked_chr != center_mn {
                let cn = WORLD.with_borrow(|w| w.map[picked_chr as usize].cn as i32);
                if cn != 0 {
                    cmd_some_spell(op as i32, 0, 0, cn);
                    return;
                }
            }
            cmd_some_spell(op as i32, 0, 0, 0);
        }
        _ => cmd_some_spell(op as i32, 0, 0, 0),
    }
}

fn handle_lbutton_up() {
    let inp = input();
    let s = sel();
    // Always complete active scrollbar/gold drag capture before forwarding to Modern HUD overlays,
    // otherwise releasing LMB over a HUD bar leaves the cursor hidden and trapped.
    if s.capbut != -1 {
        with_input(|i| i.vk_lbut = 0);
        let b = GUI_BUFS.with_borrow(|bufs| bufs.but_vec[s.capbut as usize]);
        let (mut wx, mut wy) = (0, 0);
        dd_logical_to_window(b.x + view().x_offset, b.y + view().y_offset, &mut wx, &mut wy);
        platform::set_cursor_position_px(wx, wy);
        platform::set_cursor_visible(true);
        if (b.flags & BUTF_MOVEEXEC) == 0 {
            exec_cmd(s.lcmd, 0);
        }
        with_sel(|sl| sl.capbut = -1);
        return;
    }
    if hd_mouse_event(inp.mousex + view().x_offset, inp.mousey + view().y_offset, 2) != 0 {
        with_input(|i| i.vk_lbut = 0);
        return;
    }
    if inp.vk_lbut == 0 {
        return;
    }
    with_input(|i| i.vk_lbut = 0);
    exec_cmd(s.lcmd, 0);
}

/// `delta`: normalized wheel units where one notch is `120`.
pub fn handle_mouse_wheel(delta: i32) {
    if APP.with_borrow(|app| app.quit != 0) || hd_login_active() != 0 || delta == 0 {
        return;
    }
    if render_cfg().show_overlay != 0
        && hd_overlay_captures_mouse(
            input().mousex + view().x_offset,
            input().mousey + view().y_offset,
        ) != 0
    {
        return;
    }
    let mut wheel_delta = LOOP_STATE.get().wheel_delta + delta;
    let set_wheel = |wd: i32| {
        let mut st = LOOP_STATE.get();
        st.wheel_delta = wd;
        LOOP_STATE.set(st);
    };

    if platform::ctrl_down() {
        while wheel_delta >= 120 {
            hd_adjust_zoom(0.10);
            wheel_delta -= 120;
        }
        while wheel_delta <= -120 {
            hd_adjust_zoom(-0.10);
            wheel_delta += 120;
        }
        set_wheel(wheel_delta);
        return;
    }
    let mx = input().mousex;
    let my = input().mousey;
    // 1. Chat log wheel scrolling
    if (8..=360).contains(&(mx + view().x_offset)) && (my + view().y_offset) >= view().YRES - 160 {
        while wheel_delta >= 120 {
            dd_text_lineup();
            wheel_delta -= 120;
        }
        while wheel_delta <= -120 {
            dd_text_linedown();
            wheel_delta += 120;
        }
        set_wheel(wheel_delta);
        return;
    }

    // 2. Modern HUD drawer wheel scrolling (Bag, Container, Skills)
    {
        let (mut bx0, mut by0, mut bx1, mut by1) = (0, 0, 0, 0);
        let (mut cx0, mut cy0, mut cx1, mut cy1) = (0, 0, 0, 0);
        let (mut sx0, mut sy0, mut sx1, mut sy1) = (0, 0, 0, 0);
        gui_get_modern_drawer_rects(
            &mut bx0, &mut by0, &mut bx1, &mut by1, &mut cx0, &mut cy0, &mut cx1, &mut cy1,
            &mut sx0, &mut sy0, &mut sx1, &mut sy1,
        );
        let con_open = CON.with_borrow(|c| c.cnt > 0);
        let help_or_quest = gui_panel().display_help != 0 || gui_panel().display_quest != 0;
        let (bag_visible, con_visible, skl_visible) =
            crate::gui::pick::active_gui_panels(render_cfg().drawer_mode, con_open, help_or_quest);
        let in_bag = bag_visible && (bx0..=bx1).contains(&mx) && (by0..=by1).contains(&my);
        let in_con = con_visible && (cx0..=cx1).contains(&mx) && (cy0..=cy1).contains(&my);
        let in_skl = skl_visible && (sx0..=sx1).contains(&mx) && (sy0..=sy1).contains(&my);

        if in_bag {
            while wheel_delta >= 120 {
                set_invoff(0, gui_panel().invoff - 1);
                wheel_delta -= 120;
            }
            while wheel_delta <= -120 {
                set_invoff(0, gui_panel().invoff + 1);
                wheel_delta += 120;
            }
            set_wheel(wheel_delta);
            return;
        }
        if in_con {
            while wheel_delta >= 120 {
                set_conoff(0, gui_panel().conoff - 1);
                wheel_delta -= 120;
            }
            while wheel_delta <= -120 {
                set_conoff(0, gui_panel().conoff + 1);
                wheel_delta += 120;
            }
            set_wheel(wheel_delta);
            return;
        }
        if in_skl {
            while wheel_delta >= 120 {
                set_skloff(0, gui_panel().skloff - 1);
                wheel_delta -= 120;
            }
            while wheel_delta <= -120 {
                set_skloff(0, gui_panel().skloff + 1);
                wheel_delta += 120;
            }
            set_wheel(wheel_delta);
            return;
        }
    }

    // Discard unused wheel notches (legacy vk_special wheel spell menu removed).
    set_wheel(0);
}

pub fn handle_key_down(vk: i32) -> bool {
    if APP.with_borrow(|app| app.quit != 0) {
        return true;
    }
    if hd_login_active() != 0 {
        if vk == VK_F9 {
            dd_toggle_widescreen();
            hd_login_sync_display(dd_cfg().windowed, render_cfg().widescreen);
            return true;
        }
        if vk == VK_F11 || (vk == VK_RETURN && platform::alt_down()) {
            dd_toggle_fullscreen();
            hd_login_sync_display(dd_cfg().windowed, render_cfg().widescreen);
            return true;
        }
        return hd_login_key(
            vk as u32,
            if platform::shift_down() { 1 } else { 0 },
            if platform::ctrl_down() { 1 } else { 0 },
        );
    }

    if render_cfg().show_overlay != 0 && crate::hd_f12_rebind_key(vk) {
        return true;
    }

    if vk == VK_F5 {
        with_render_cfg(|c| c.shader_mode = (c.shader_mode + 2) % 3);
        return true;
    }
    if vk == VK_F6 {
        with_render_cfg(|c| {
            c.interp_enabled = if c.interp_enabled != 0 { 0 } else { 1 };
            if c.interp_enabled == 0 {
                c.subtick_alpha = 0.0;
            }
        });
        return true;
    }
    if vk == VK_F7 {
        with_render_cfg(|c| c.show_fps = if c.show_fps != 0 { 0 } else { 1 });
        return true;
    }
    if vk == VK_F9 {
        dd_toggle_widescreen();
        return true;
    }
    if vk == VK_F10 {
        let next = render_cfg().sprites_enabled == 0;
        hd_set_sprites_enabled(next);
        return true;
    }
    if vk == VK_F11 || (vk == VK_RETURN && platform::alt_down()) {
        dd_toggle_fullscreen();
        return true;
    }
    if vk == VK_F12 {
        if sel().capbut != -1 {
            with_sel(|s| s.capbut = -1);
            with_input(|i| i.vk_lbut = 0);
            platform::set_cursor_visible(true);
        }
        with_render_cfg(|c| c.show_overlay = if c.show_overlay != 0 { 0 } else { 1 });
        return true;
    }
    if platform::ctrl_down() {
        if vk == VK_OEM_PLUS || vk == VK_ADD {
            sound_adjust_sfx_volume(10);
            return true;
        }
        if vk == VK_OEM_MINUS || vk == VK_SUBTRACT {
            sound_adjust_sfx_volume(-10);
            return true;
        }
        if vk == VK_OEM_6 {
            sound_adjust_music_volume(10);
            return true;
        }
        if vk == VK_OEM_4 {
            sound_adjust_music_volume(-10);
            return true;
        }
        if vk == b'0' as i32 || vk == VK_NUMPAD0 {
            hd_reset_zoom();
            return true;
        }
        if vk == b'R' as i32 {
            if platform::shift_down() {
                let n = hd_reload_art();
                crate::log_addline!("Reloaded {n} HD sprites from assets/gfx_hd/");
            } else {
                hd_reload_shaders();
            }
            return true;
        }
        if vk == b'M' as i32 {
            hd_toggle_minimap();
            return true;
        }
        if vk == b'P' as i32 {
            hd_toggle_photo_mode();
            return true;
        }
        if vk == b'I' as i32 {
            let mut opened = false;
            with_render_cfg(|c| {
                c.drawer_mode = if c.drawer_mode == 1 { 0 } else { 1 };
                opened = c.drawer_mode != 0;
            });
            if opened {
                with_gui_panel(|p| {
                    p.display_help = 0;
                    p.display_quest = 0;
                });
            }
            return true;
        }
        if vk == b'K' as i32 {
            let mut opened = false;
            with_render_cfg(|c| {
                c.drawer_mode = if c.drawer_mode == 2 { 0 } else { 2 };
                opened = c.drawer_mode != 0;
            });
            if opened {
                with_gui_panel(|p| {
                    p.display_help = 0;
                    p.display_quest = 0;
                });
            }
            return true;
        }
        if vk == b'E' as i32 || vk == VK_SPACE {
            hd_smart_interact();
            return true;
        }
    }
    if vk == VK_TAB && CMD_STATE.with_borrow(|c| c.cmdline[0] == 0) {
        hd_cycle_target(if platform::shift_down() { 1 } else { 0 });
        return true;
    }
    if render_cfg().action_keys != 0 && !platform::ctrl_down() && !platform::alt_down() {
        if vk == VK_RETURN {
            if render_cfg().chat_focused == 0 {
                with_render_cfg(|c| c.chat_focused = 1);
                return true;
            }
        } else if render_cfg().chat_focused == 0 {
            let kb = render_cfg().keybinds;
            if vk == kb.interact || (kb.interact == b'E' as i32 && vk == VK_SPACE) {
                hd_smart_interact();
                return true;
            }
            if vk == kb.loot {
                hd_quick_loot();
                return true;
            }
            if vk == kb.bag {
                if sel().capbut != -1 {
                    with_sel(|s| s.capbut = -1);
                    with_input(|i| i.vk_lbut = 0);
                    platform::set_cursor_visible(true);
                }
                let mut opened = false;
                with_render_cfg(|c| {
                    c.drawer_mode = if c.drawer_mode == 1 { 0 } else { 1 };
                    opened = c.drawer_mode != 0;
                });
                if opened {
                    with_gui_panel(|p| {
                        p.display_help = 0;
                        p.display_quest = 0;
                    });
                }
                return true;
            }
            if vk == kb.skills {
                if sel().capbut != -1 {
                    with_sel(|s| s.capbut = -1);
                    with_input(|i| i.vk_lbut = 0);
                    platform::set_cursor_visible(true);
                }
                let mut opened = false;
                with_render_cfg(|c| {
                    c.drawer_mode = if c.drawer_mode == 2 { 0 } else { 2 };
                    opened = c.drawer_mode != 0;
                });
                if opened {
                    with_gui_panel(|p| {
                        p.display_help = 0;
                        p.display_quest = 0;
                    });
                }
                return true;
            }
            if vk == kb.actions {
                if sel().capbut != -1 {
                    with_sel(|s| s.capbut = -1);
                    with_input(|i| i.vk_lbut = 0);
                    platform::set_cursor_visible(true);
                }
                let mut opened = false;
                with_render_cfg(|c| {
                    c.drawer_mode = if c.drawer_mode == 3 { 0 } else { 3 };
                    opened = c.drawer_mode != 0;
                });
                if opened {
                    with_gui_panel(|p| {
                        p.display_help = 0;
                        p.display_quest = 0;
                    });
                }
                return true;
            }
            if vk == kb.map {
                crate::hd_toggle_zone_map();
                return true;
            }
            let fkey = GUI_RT.with_borrow(|r| r.fkeyitem);
            if vk == kb.quick1 && fkey[0] != 0 {
                exec_cmd(CMD_USE_FKEYITEM, 0);
                return true;
            }
            if vk == kb.quick2 && fkey[1] != 0 {
                exec_cmd(CMD_USE_FKEYITEM, 1);
                return true;
            }
            if vk == kb.quick3 && fkey[2] != 0 {
                exec_cmd(CMD_USE_FKEYITEM, 2);
                return true;
            }
            if vk == kb.quick4 && fkey[3] != 0 {
                exec_cmd(CMD_USE_FKEYITEM, 3);
                return true;
            }
        }
    }
    gui_keyproc(vk)
}

pub fn handle_char(ch: char) {
    let code = ch as u32;
    if code == 0 || code > 255 {
        return;
    }
    if platform::alt_down() || platform::ctrl_down() {
        return;
    }
    if APP.with_borrow(|app| app.quit != 0) {
        return;
    }
    if hd_login_active() != 0 {
        hd_login_char(code);
        return;
    }
    if code == 9 && CMD_STATE.with_borrow(|c| c.cmdline[0] == 0) {
        return;
    }
    if render_cfg().action_keys != 0 {
        if code == 13 {
            if render_cfg().chat_focused != 0 {
                cmd_proc(13);
                with_render_cfg(|c| c.chat_focused = 0);
            }
            return;
        }
        if render_cfg().chat_focused == 0 {
            if code == b'/' as u32 || code == b'#' as u32 {
                with_render_cfg(|c| c.chat_focused = 1);
                cmd_proc(code as i32);
            }
            return;
        }
    }
    cmd_proc(code as i32);
}

pub fn main_init() -> i32 {
    with_gui_colors(|c| {
        c.white = rgb2scr_at(irgb(31, 31, 31));
        c.lightgray = rgb2scr_at(irgb(28, 28, 28));
        c.gray = rgb2scr_at(irgb(22, 22, 22));
        c.darkgray = rgb2scr_at(irgb(15, 15, 15));
        c.black = rgb2scr_at(irgb(0, 0, 0));

        c.lightred = rgb2scr_at(irgb(31, 0, 0));
        c.red = rgb2scr_at(irgb(22, 0, 0));
        c.darkred = rgb2scr_at(irgb(15, 0, 0));

        c.lightgreen = rgb2scr_at(irgb(0, 31, 0));
        c.green = rgb2scr_at(irgb(0, 22, 0));
        c.darkgreen = rgb2scr_at(irgb(0, 15, 0));

        c.lightblue = rgb2scr_at(irgb(5, 15, 31));
        c.blue = rgb2scr_at(irgb(3, 10, 22));
        c.darkblue = rgb2scr_at(irgb(1, 5, 15));

        c.lightorange = rgb2scr_at(irgb(31, 20, 16));
        c.orange = rgb2scr_at(irgb(31, 16, 8));
        c.darkorange = rgb2scr_at(irgb(15, 8, 4));

        c.text = rgb2scr_at(irgb(27, 22, 22));

        c.health = c.lightred;
        c.mana = c.lightblue;
        c.endurance = rgb2scr_at(irgb(31, 31, 5));
        c.shield = rgb2scr_at(irgb(31, 15, 5));
    });

    GUI_BUFS.with_borrow_mut(|bufs| {
        bufs.dot_vec = vec![CDot { flags: 0, x: 0, y: 0 }; MAX_DOT];
        bufs.but_vec =
            vec![CBut { flags: 0, id: 0, val: 0, x: 0, y: 0, dx: 0, dy: 0, sqhitrad: 0 }; MAX_BUT];
    });
    set_dot(DOT_TL, 0, 0, 0);
    set_dot(DOT_BR, 800, 600, 0);
    set_dot(DOT_WEA, 180, 20 - view().y_offset, DOTF_H | DOTF_V);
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

    set_but(BUT_MAP, 400, 270, 0, BUTID_MAP, 0, BUTF_NOHIT);

    let (wea, inv, con, skl, scl, scr, scu, scd, gld, jnk, m) = GUI_BUFS.with_borrow(|b| {
        (
            b.dot_vec[DOT_WEA as usize],
            b.dot_vec[DOT_INV as usize],
            b.dot_vec[DOT_CON as usize],
            b.dot_vec[DOT_SKL as usize],
            b.dot_vec[DOT_SCL as usize],
            b.dot_vec[DOT_SCR as usize],
            b.dot_vec[DOT_SCU as usize],
            b.dot_vec[DOT_SCD as usize],
            b.dot_vec[DOT_GLD as usize],
            b.dot_vec[DOT_JNK as usize],
            b.dot_vec[DOT_MOD as usize],
        )
    });
    for i in 0..12 {
        set_but(BUT_WEA_BEG + i, wea.x + i * FDX, wea.y, 40, BUTID_WEA, 0, 0);
    }
    for x in 0..4 {
        for y in 0..4 {
            set_but(BUT_INV_BEG + x + y * 4, inv.x + x * FDX, inv.y + y * FDX, 40, BUTID_INV, 0, 0);
        }
    }
    for x in 0..4 {
        for y in 0..4 {
            set_but(BUT_CON_BEG + x + y * 4, con.x + x * FDX, con.y + y * FDX, 40, BUTID_CON, 0, 0);
        }
    }
    for i in 0..16 {
        set_but(BUT_SKL_BEG + i, skl.x, skl.y + i * LINEHEIGHT, 40, BUTID_SKL, 0, 0);
    }

    set_but(BUT_SCL_UP, scl.x, scu.y, 30, BUTID_SCL, 0, 0);
    set_but(BUT_SCL_TR, scl.x, scu.y + 10, 40, BUTID_SCL, 0, BUTF_CAPTURE | BUTF_MOVEEXEC);
    set_but(BUT_SCL_DW, scl.x, scd.y, 30, BUTID_SCL, 0, 0);

    set_but(BUT_SCR_UP, scr.x, scu.y, 30, BUTID_SCR, 0, 0);
    set_but(BUT_SCR_TR, scr.x, scu.y + 10, 40, BUTID_SCR, 0, BUTF_CAPTURE | BUTF_MOVEEXEC);
    set_but(BUT_SCR_DW, scr.x, scd.y, 30, BUTID_SCR, 0, 0);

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
    with_sel(|s| s.capbut = -1);

    init_game();
    0
}

pub fn main_exit() {
    GUI_BUFS.with_borrow_mut(|bufs| {
        bufs.dot_vec.clear();
        bufs.dot_vec.shrink_to_fit();
        bufs.but_vec.clear();
        bufs.but_vec.shrink_to_fit();
        bufs.skltab_vec.clear();
        bufs.skltab_vec.shrink_to_fit();
    });
    with_gui_panel(|p| {
        p.skltab_max = 0;
        p.skltab_cnt = 0;
    });
    exit_game();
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
        let mut st = LOOP_STATE.get();
        st.next_render_ms = 0.0;
        LOOP_STATE.set(st);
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
            if APP.with_borrow(|app| app.quit != 0) {
                self.shutdown();
                return Instant::now();
            }

            let frame_ms = platform::refresh_frame_ms();
            let now_ms = hi_res_ms();

            // Sub-tick interpolation phase between server ticks
            if self.in_subtick {
                if now_ms >= self.nextframe_ms {
                    self.finish_tick();
                } else if render_cfg().interp_enabled != 0 && NET.with_borrow(|n| n.sockstate == 4)
                {
                    let mut next_render_ms = LOOP_STATE.get().next_render_ms;
                    if now_ms >= next_render_ms {
                        let elapsed_ms = now_ms - self.tick_start_ms;
                        with_render_cfg(|c| {
                            c.subtick_alpha =
                                (elapsed_ms / self.tick_span_ms).clamp(0.0, 1.0) as f32;
                        });
                        set_cmd_states();
                        display();
                        dd_flip();
                        next_render_ms += frame_ms;
                        if next_render_ms < now_ms {
                            next_render_ms = now_ms + frame_ms;
                        }
                        let mut st = LOOP_STATE.get();
                        st.next_render_ms = next_render_ms;
                        LOOP_STATE.set(st);
                    }
                    sound_mood();
                    let wake_ms = self.nextframe_ms.min(next_render_ms);
                    return ms_to_instant(wake_ms);
                } else {
                    sound_mood();
                    return ms_to_instant(self.nextframe_ms);
                }
            }

            // Server tick phase
            GUI_RT.with_borrow_mut(|r| r.now = crate::util::ticks_ms());
            poll_network();
            sound_gc();

            let mut ticked = false;
            if NET.with_borrow(|n| n.sockstate > 2) {
                while next_tick() != 0 {}
                ticked = do_tick() != 0;
                self.ltick += 1;

                if self.ltick == crate::net::current_tickrate() * 10 {
                    let mut ci = ClientInfoRaw { skip: 0, idle: 0, rest: [0u8; 144] };
                    dd_get_client_info(&mut ci as *mut ClientInfoRaw as *mut c_void);
                    let cfg = gui_cfg();
                    ci.idle = (100 * cfg.idle / cfg.tota) as u32;
                    ci.skip = (100 * cfg.skip / cfg.tota) as u32;
                    cl_client_info(&ci as *const ClientInfoRaw as *const c_void);
                }

                if NET.with_borrow(|n| n.sockstate == 4)
                    && self.ltick % crate::net::current_tickrate() == 0
                {
                    cl_ticker();
                }
            }
            crate::autotest::tick();

            // Never rewind subtick_alpha back to 0.0 on a queue underrun (when no new server tick
            // arrived yet) — holding at 1.0 prevents visible backwards tile-to-tile snaps!
            if NET.with_borrow(|n| n.sockstate == 4) && render_cfg().interp_enabled != 0 {
                with_render_cfg(|c| c.subtick_alpha = if ticked { 0.0 } else { 1.0 });
            }

            let tps = crate::net::current_tickrate();
            let mpt_f64 = 1000.0 / (tps as f64);
            let mpt = mpt_f64.round() as i32;

            let mut timediff = if NET.with_borrow(|n| n.sockstate == 4) {
                (self.nextframe_ms - hi_res_ms()) as i32
            } else {
                1
            };

            if dd_islost() != 0 {
                dd_restore();
                self.finish_tick();
                ms_to_instant(self.nextframe_ms)
            } else if timediff > -mpt / 2 {
                set_cmd_states();
                display();
                timediff = (self.nextframe_ms - hi_res_ms()) as i32;
                with_gui_cfg(|c| {
                    if timediff > 0 {
                        c.idle += timediff;
                    } else {
                        c.skip -= timediff;
                    }
                    c.frames += 1;
                });

                let tick_end = hi_res_ms();
                if ticked || render_cfg().interp_enabled == 0 {
                    let raw_span = self.nextframe_ms - now_ms;
                    let span =
                        if raw_span < 4.0 || raw_span > mpt_f64 * 2.0 { mpt_f64 } else { raw_span };
                    self.tick_start_ms = now_ms;
                    self.tick_span_ms = span;
                } else {
                    // Stay pinned smoothly at alpha=1.0 until the next real server tick lands.
                    self.tick_start_ms = now_ms - mpt_f64;
                    self.tick_span_ms = mpt_f64;
                }

                dd_flip();

                if render_cfg().interp_enabled == 0 || NET.with_borrow(|n| n.sockstate != 4) {
                    with_render_cfg(|c| c.subtick_alpha = 0.0);
                    let mut st = LOOP_STATE.get();
                    st.next_render_ms = 0.0;
                    LOOP_STATE.set(st);
                    self.in_subtick = true;
                    return ms_to_instant(self.nextframe_ms);
                }

                // Carry frame cadence seamlessly across server ticks to eliminate 24 Hz stutter.
                let mut st = LOOP_STATE.get();
                if st.next_render_ms <= tick_end - frame_ms * 2.0
                    || st.next_render_ms > tick_end + frame_ms * 2.0
                {
                    st.next_render_ms = tick_end + frame_ms;
                } else {
                    st.next_render_ms += frame_ms;
                    if st.next_render_ms < tick_end {
                        st.next_render_ms = tick_end + frame_ms;
                    }
                }
                LOOP_STATE.set(st);
                self.in_subtick = true;
                let wake_ms = self.nextframe_ms.min(st.next_render_ms);
                ms_to_instant(wake_ms)
            } else {
                with_gui_cfg(|c| c.skip -= timediff);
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
        let (q, tick) = SYNC.with_borrow(|s| (s.lasttick + s.q_size, s.tick));
        let tmp = compute_tick_interval_ms(q, tps);

        self.nextframe_ms += tmp;
        // Clamp runaway drift if the window was minimized/dragged
        let now_ms = hi_res_ms();
        if self.nextframe_ms < now_ms - mpt_f64 * 4.0 || self.nextframe_ms > now_ms + mpt_f64 * 4.0
        {
            self.nextframe_ms = now_ms + mpt_f64;
        }
        with_gui_cfg(|c| {
            c.tota += tmp.round() as i32;
            if tick % tps == 0 {
                c.tota /= 2;
                c.skip /= 2;
                c.idle /= 2;
                c.frames /= 2;
            }
        });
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
