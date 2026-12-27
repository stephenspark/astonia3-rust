//! C FFI entrypoints for Astonia 3's Rust wgpu renderer and cpal audio engine.
#![allow(non_upper_case_globals)]
#![allow(unsafe_op_in_unsafe_fn)]

mod app;
mod atlas;
mod audio;
mod autotest;
pub mod char_sheet;
mod font;
mod font_data;
mod log;
mod login;
pub mod model3d;
mod sprite_loader;
mod util;
pub use app::run_client;
mod display;
mod game;
mod gui;
mod net;
mod particles;
pub mod platform;
mod questlog;
mod renderer;
mod skill;
mod sprite;
mod upscale;

use std::ffi::{c_char, c_void, CStr};
use std::sync::{Mutex, OnceLock};

use login::LoginState;
use renderer::WgpuRenderer;
use upscale::HdApix;

/// Consolidated remaster & rendering configuration (previously 19 separate `hd_*` globals).
#[derive(Copy, Clone)]
pub struct RenderConfig {
    pub sprites_enabled: i32,
    pub widescreen: i32, // 1=Dynamic Native, 2=21:9, 3=16:9, 0=Classic 4:3 (800x600)
    pub interp_enabled: i32,
    pub show_fps: i32,
    pub show_overlay: i32,
    pub subtick_alpha: f32,
    pub widescreen_dx: i32,
    pub widescreen_dy: i32,
    pub view_scale: f32, // Dynamic Native UI/world scale (1.0=crisp native, up to 2.0)
    pub viewport_dirty: i32,
    pub shader_mode: i32, // 2=Full (Bloom+CAS+Vig+Lights), 1=CAS only, 0=Raw
    pub zoom: f32,
    pub underwater_flag: i32,
    pub action_keys: i32, // F12: 1=Bare E/I/K/Space action keys, 0=Classic chat
    pub highlight_all: i32, // 1 while Alt is held
    pub drawer_mode: i32, // 0=Closed, 1=Inventory+Gear, 2=Skills, 3=Actions
    pub chat_focused: i32, // 1 when chat typing is active in Action Keys mode
    pub f12_tab_req: i32, // >= 0 requests switching F12 panel to that tab once
}

impl Default for RenderConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderConfig {
    pub const fn new() -> Self {
        Self {
            sprites_enabled: 1,
            widescreen: 1,
            interp_enabled: 1,
            show_fps: 1,
            show_overlay: 0,
            subtick_alpha: 0.0,
            widescreen_dx: 0,
            widescreen_dy: 0,
            view_scale: 1.0,
            viewport_dirty: 0,
            shader_mode: 2,
            zoom: 0.75,
            underwater_flag: 0,
            action_keys: 1,
            highlight_all: 0,
            drawer_mode: 0,
            chat_focused: 0,
            f12_tab_req: -1,
        }
    }
}

use std::cell::RefCell;

thread_local! {
    static RENDER_CFG: RefCell<RenderConfig> = const { RefCell::new(RenderConfig::new()) };
}

/// Returns a copy of the current render/UI configuration.
#[inline]
pub fn render_cfg() -> RenderConfig {
    RENDER_CFG.with_borrow(|c| *c)
}

/// Mutates the thread-local render/UI configuration in place.
#[inline]
pub fn with_render_cfg<R>(f: impl FnOnce(&mut RenderConfig) -> R) -> R {
    RENDER_CFG.with_borrow_mut(f)
}

static RENDERER: OnceLock<Mutex<Option<Box<WgpuRenderer>>>> = OnceLock::new();
static LOGIN: OnceLock<Mutex<LoginState>> = OnceLock::new();

fn ren_cell() -> &'static Mutex<Option<Box<WgpuRenderer>>> {
    RENDERER.get_or_init(|| Mutex::new(None))
}

fn login_cell() -> &'static Mutex<LoginState> {
    LOGIN.get_or_init(|| Mutex::new(LoginState::default()))
}

unsafe fn copy_cstr_out(dst: *mut c_char, cap: i32, src: &str) {
    if dst.is_null() || cap <= 0 {
        return;
    }
    let bytes = src.as_bytes();
    let n = bytes.len().min((cap - 1) as usize);
    std::ptr::copy_nonoverlapping(bytes.as_ptr() as *const c_char, dst, n);
    *dst.add(n) = 0;
}

unsafe fn read_cstr_lossy(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    CStr::from_ptr(ptr).to_string_lossy().into_owned()
}

pub fn hd_init_window(
    window: std::sync::Arc<winit::window::Window>,
    width: i32,
    height: i32,
    max_sc: i32,
) -> i32 {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("RUST PANIC: {info}\n");
        eprintln!("{msg}");
        let _ = std::fs::write("moac_crash.log", msg);
    }));
    let w = width.max(1) as u32;
    let h = height.max(1) as u32;
    let sc = max_sc.max(1) as usize;

    match WgpuRenderer::new_from_window(window, w, h, sc) {
        Ok(r) => {
            println!(
                "NOTE: Rust wgpu renderer initialized: {} ({}) [{}x{} HDR + PointLights + Particles + CAS]",
                r.adapter_name, r.backend_name, w, h
            );
            if let Ok(mut guard) = ren_cell().lock() {
                *guard = Some(Box::new(r));
            }
            0
        }
        Err(e) => {
            eprintln!("ERROR: Rust wgpu renderer init failed: {e}");
            -1
        }
    }
}

pub fn hd_shutdown() {
    if let Ok(mut guard) = ren_cell().lock() {
        *guard = None;
    }
}

pub fn hd_resize(width: i32, height: i32) {
    if width <= 0 || height <= 0 {
        return;
    }
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.resize(width as u32, height as u32);
        }
    }
}

pub fn hd_reload_shaders() -> i32 {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            return if r.reload_shaders() { 1 } else { 0 };
        }
    }
    0
}

pub fn hd_invalidate_sc(sidx: i32) {
    if sidx < 0 {
        return;
    }
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.invalidate_sc(sidx as usize);
        }
    }
}

pub fn hd_invalidate_all_sprites() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.invalidate_all_sprites();
        }
    }
}

pub fn hd_set_viewport(x: i32, y: i32, w: i32, h: i32, log_w: i32, log_h: i32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_viewport(x, y, w, h, log_w, log_h);
        }
    }
}

pub fn hd_begin_world_pass(x_offset: i32, y_offset: i32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.begin_world_pass(x_offset, y_offset);
        }
    }
}

pub fn hd_end_world_pass() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.end_world_pass();
        }
    }
}

pub fn hd_set_cam_subpixel(fx: f32, fy: f32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_cam_subpixel(fx, fy);
        }
    }
}

pub fn hd_set_cam_world_pos(wx: f32, wy: f32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_cam_world_pos(wx, wy);
        }
    }
}

/// # Safety
/// If `rgba` is non-null, it must be valid for reads of `w * h * 4` bytes.
pub unsafe fn hd_update_rt_grid(
    rgba: *const u8,
    w: i32,
    h: i32,
    map_ox: f32,
    map_oy: f32,
    origin_x: i32,
    origin_y: i32,
) {
    if rgba.is_null() || w <= 0 || h <= 0 {
        return;
    }
    let len = (w as usize) * (h as usize) * 4;
    let slice = unsafe { std::slice::from_raw_parts(rgba, len) };
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.update_rt_grid(slice, (w as usize, h as usize), map_ox, map_oy, origin_x, origin_y);
        }
    }
}

pub fn hd_set_environment(indoor: i32, hour: i32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_environment(indoor != 0, hour);
        }
    }
}

pub fn hd_set_player_status(hp_pct: f32, mana_pct: f32, shield_pct: f32, frozen: i32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_player_status(hp_pct, mana_pct, shield_pct, frozen != 0);
        }
    }
}

pub fn hd_set_sprite_highlight(kind: i32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_sprite_highlight(kind);
        }
    }
}

pub fn hd_set_next_sprite_subpixel(fx: f32, fy: f32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_next_sprite_subpixel(fx, fy);
        }
    }
}

pub fn hd_set_next_ui_icon_box(cx: f32, cy: f32, size: f32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_next_ui_icon_box(cx, cy, size);
        }
    }
}

pub fn hd_request_screenshot(path: &str) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.request_screenshot(path.to_string());
        }
    }
}

pub fn hd_trigger_shake(intensity: f32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.trigger_shake(intensity);
        }
    }
}

pub fn hd_add_distortion(
    scrx: f32,
    scry: f32,
    x_offset: i32,
    radius: f32,
    strength: f32,
    kind: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.add_distortion(scrx, scry, x_offset, radius, strength, kind);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hd_draw_lightning(
    fx: f32,
    fy: f32,
    tx: f32,
    ty: f32,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.draw_lightning(fx, fy, tx, ty, x_offset, y_offset, clipsx, clipsy, clipex, clipey);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hd_draw_magic_ring(
    cx: f32,
    cy: f32,
    radius: f32,
    red: f32,
    green: f32,
    blue: f32,
    alpha: f32,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.draw_magic_ring(
                cx, cy, radius, red, green, blue, alpha, x_offset, y_offset, clipsx, clipsy,
                clipex, clipey,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hd_draw_move_target(
    cx: f32,
    cy: f32,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.draw_move_target(cx, cy, x_offset, y_offset, clipsx, clipsy, clipex, clipey);
        }
    }
}

pub fn hd_minimap_clear() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.clear_minimap_dots();
        }
    }
}

pub fn hd_minimap_dot(gx: i32, gy: i32, kind: i32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.add_minimap_dot(gx, gy, kind.clamp(0, 4) as u8);
        }
    }
}

pub fn hd_toggle_minimap() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.toggle_minimap();
        }
    }
}

pub fn hd_toggle_photo_mode() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.toggle_photo_mode();
        }
    }
}

pub fn hd_record_rpg_gain(exp_delta: i32, gold_delta: i32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.record_rpg_gain(exp_delta, gold_delta);
        }
    }
}

pub fn hd_flush_world_plates() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            unsafe {
                r.flush_world_plates();
            }
        }
    }
}

pub fn hd_push_unit_plate(
    scrx: f32,
    scry: f32,
    x_offset: i32,
    y_offset: i32,
    plate: renderer::WorldUnitPlate,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.push_unit_plate(scrx, scry, x_offset, y_offset, plate);
        }
    }
}

/// # Safety
/// If `text` is non-null, it must point to a valid NUL-terminated C string.
pub unsafe fn hd_draw_world_label(
    scrx: f32,
    scry: f32,
    text: *const c_char,
    kind: i32,
    x_offset: i32,
    y_offset: i32,
) {
    let s = unsafe { read_cstr_lossy(text) };
    if s.is_empty() {
        return;
    }
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.push_world_label(scrx, scry, s, kind, x_offset, y_offset);
        }
    }
}

/// # Safety
/// If `name` is non-null, it must point to a valid NUL-terminated C string.
pub unsafe fn hd_set_target_frame(
    active: i32,
    name: *const c_char,
    level: i32,
    hp_pct: f32,
    shield_pct: f32,
    kind: i32,
    locked: i32,
) {
    let n = unsafe { read_cstr_lossy(name) };
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_target_frame(active != 0, n, level, (hp_pct, shield_pct), kind, locked != 0);
        }
    }
}

pub fn hd_set_hotkey_bar(title: &str, slots: Vec<renderer::HotkeySlotInfo>) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_hotkey_bar(title, slots);
        }
    }
}

#[allow(clippy::too_many_arguments)]
/// # Safety
/// Any non-null C string pointers must point to valid NUL-terminated strings.
pub unsafe fn hd_update_hud_state(
    hp: i32,
    max_hp: i32,
    mana: i32,
    max_mana: i32,
    shield: i32,
    max_shield: i32,
    endurance: i32,
    max_endurance: i32,
    rage: i32,
    level: i32,
    exp_pct: f32,
    rank_name: *const c_char,
    gold: i32,
    mirror: i32,
    clock_text: *const c_char,
    pspeed: i32,
    bless_pct: f32,
    bless_sec: i32,
    freeze_pct: f32,
    freeze_sec: i32,
    potion_pct: f32,
    potion_sec: i32,
    burn_pct: f32,
    burn_sec: i32,
    poison_pct: f32,
    poison_sec: i32,
    con_cnt: i32,
    con_name: *const c_char,
    cmdline: *const c_char,
    fk0: i32,
    fk1: i32,
    fk2: i32,
    fk3: i32,
) {
    let rank_s = unsafe { read_cstr_lossy(rank_name) };
    let clk_s = unsafe { read_cstr_lossy(clock_text) };
    let con_s = unsafe { read_cstr_lossy(con_name) };
    let cmd_s = unsafe { read_cstr_lossy(cmdline) };
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.update_hud_state(
                hp,
                max_hp,
                mana,
                max_mana,
                shield,
                max_shield,
                endurance,
                max_endurance,
                rage,
                level,
                exp_pct,
                rank_s,
                gold,
                mirror,
                clk_s,
                pspeed,
                bless_pct,
                bless_sec,
                freeze_pct,
                freeze_sec,
                potion_pct,
                potion_sec,
                burn_pct,
                burn_sec,
                poison_pct,
                poison_sec,
                con_cnt,
                con_s,
                cmd_s,
                [fk0, fk1, fk2, fk3],
            );
        }
    }
}

pub fn hd_set_fkey_sprites(sprites: [i32; 4]) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_fkey_sprites(sprites);
        }
    }
}

pub fn hd_hud_chat_clear() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.hud_chat_clear();
        }
    }
}

pub fn hd_hud_chat_line(line: &str, r_col: u8, g_col: u8, b_col: u8) {
    let s = line.to_string();
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.hud_chat_push(
                s,
                [r_col as f32 / 255.0, g_col as f32 / 255.0, b_col as f32 / 255.0, 1.0],
            );
        }
    }
}

pub fn hd_hud_poll_action() -> i32 {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            return r.hud_poll_action();
        }
    }
    0
}

pub fn hd_poll_slash_cmd() -> Option<(String, bool)> {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            return r.poll_slash_cmd();
        }
    }
    None
}

pub fn hd_set_spell_bar(slots: Vec<renderer::SpellBarSlot>) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_spell_bar(slots);
        }
    }
}

pub fn hd_poll_spell_cast() -> Option<(u8, bool)> {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            return r.poll_spell_cast();
        }
    }
    None
}

pub fn hd_armed_spell() -> Option<u8> {
    if let Ok(guard) = ren_cell().lock() {
        if let Some(r) = guard.as_ref() {
            return r.armed_spell();
        }
    }
    None
}

pub fn hd_set_armed_spell(op: Option<u8>) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_armed_spell(op);
        }
    }
}

pub fn hd_set_player_cast(cast: Option<renderer::PlayerCastState>) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_player_cast(cast);
        }
    }
}

pub fn hd_spell_bar_rclick(lx: i32, ly: i32) -> bool {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            return r.spell_bar_rclick(lx as f32, ly as f32);
        }
    }
    false
}

pub fn hd_begin_cursor_item() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.begin_cursor_item();
        }
    }
}

pub fn hd_end_cursor_item() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.end_cursor_item();
        }
    }
}

pub fn hd_toggle_zone_map() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.toggle_zone_map();
        }
    }
}

pub fn hd_close_zone_map() -> bool {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            return r.close_zone_map();
        }
    }
    false
}

pub fn hd_set_map_and_quests(px: i32, py: i32, active_quests: Vec<(String, String)>) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_map_and_quests(px, py, active_quests);
        }
    }
}

pub fn hd_set_info_card(card: renderer::ui::cards::InfoCard) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_info_card(card);
        }
    }
}

pub fn hd_close_info_card() -> bool {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            return r.close_info_card();
        }
    }
    false
}

pub fn hd_set_auto_loot_enabled(on: bool) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_auto_loot_enabled(on);
        }
    }
}

pub fn hd_set_is_admin(is_admin: bool) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_is_admin(is_admin);
        }
    }
}

pub fn hd_set_companion_packet(buf: &[u8]) {
    if let Some(snap) = renderer::ui::companion::CompanionSnapshot::parse_packet(buf) {
        if let Ok(mut guard) = ren_cell().lock() {
            if let Some(r) = guard.as_mut() {
                r.set_companion_state(snap);
            }
        }
    }
}

/// # Safety
/// If `title` is non-null, it must point to a valid NUL-terminated C string.
pub unsafe fn hd_draw_frosted_panel(
    sx: i32,
    sy: i32,
    ex: i32,
    ey: i32,
    title: *const c_char,
    x_offset: i32,
    y_offset: i32,
) {
    let t = unsafe { read_cstr_lossy(title) };
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.draw_frosted_panel_hud([sx, sy, ex, ey], &t, [x_offset, y_offset]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hd_add_light(
    scrx: f32,
    scry: f32,
    x_offset: i32,
    radius: f32,
    r: f32,
    g: f32,
    b: f32,
    intensity: f32,
    flicker: f32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(ren) = guard.as_mut() {
            ren.add_point_light(scrx, scry, x_offset, radius, r, g, b, intensity, flicker);
        }
    }
}

pub fn hd_spawn_particles(scrx: f32, scry: f32, x_offset: i32, r: f32, g: f32, b: f32, count: i32) {
    if count <= 0 {
        return;
    }
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(ren) = guard.as_mut() {
            ren.spawn_particles(scrx, scry, x_offset, [r, g, b], count as usize);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hd_draw_shadow(
    scrx: f32,
    scry: f32,
    rx: f32,
    ry: f32,
    alpha: f32,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(ren) = guard.as_mut() {
            ren.draw_shadow(
                [scrx, scry],
                [rx, ry],
                alpha,
                [x_offset, y_offset],
                [clipsx, clipsy, clipex, clipey],
            );
        }
    }
}

pub fn hd_mouse_event(lx: i32, ly: i32, event: i32) -> i32 {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(ren) = guard.as_mut() {
            return if ren.handle_mouse(lx as f32, ly as f32, event) { 1 } else { 0 };
        }
    }
    0
}

pub fn hd_overlay_captures_mouse(lx: i32, ly: i32) -> i32 {
    if let Ok(guard) = ren_cell().lock() {
        if let Some(ren) = guard.as_ref() {
            return if ren.overlay_captures_mouse(lx as f32, ly as f32) { 1 } else { 0 };
        }
    }
    0
}

pub fn hd_reset_session() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(ren) = guard.as_mut() {
            ren.reset_session();
        }
    }
}

pub fn hd_adjust_zoom(delta: f32) {
    with_render_cfg(|c| {
        c.zoom = (c.zoom + delta).clamp(0.75, 2.0);
        if (c.zoom - 1.0).abs() < 0.04 {
            c.zoom = 1.0;
        }
    });
}

pub fn hd_reset_zoom() {
    with_render_cfg(|c| c.zoom = 0.75);
}

/// # Safety
/// Any non-null output pointer must be valid for writes of a single `i32`.
pub unsafe fn hd_unproject_world(mx: i32, my: i32, out_x: *mut i32, out_y: *mut i32) {
    let z = render_cfg().zoom;
    let y_off = crate::display::window::view().y_offset;
    let (ux, uy) = if (z - 1.0).abs() > 0.001 {
        // Exact inverse of `renderer::scene::map_lx` / `map_ly` after subtracting `(x_offset, y_offset)`:
        //   map_lx pivot = 400 + x_offset  =>  world-space pivot = 400
        //   map_ly pivot = 270 + 0.5 * y_offset  =>  world-space pivot = 270 - 0.5 * y_offset
        let px = 400.0f32;
        let py = 270.0f32 - y_off as f32 * 0.5;
        ((px + (mx as f32 - px) / z).round() as i32, (py + (my as f32 - py) / z).round() as i32)
    } else {
        (mx, my)
    };
    unsafe {
        if !out_x.is_null() {
            *out_x = ux;
        }
        if !out_y.is_null() {
            *out_y = uy;
        }
    }
}

pub fn hd_begin_frame_if_needed() {}

pub fn hd_clear_frame() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.clear_frame();
        }
    }
}

pub fn hd_present() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            unsafe {
                r.present();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
/// # Safety
/// All non-null pixel, palette, and LUT pointers must remain valid for the duration of the call.
pub unsafe fn hd_draw_sprite(
    sidx: i32,
    sprite_id: i32,
    w: i32,
    h: i32,
    rgb565: *const u16,
    colorkey565: u16,
    apix_ptr: *const c_void,
    acnt: i32,
    grid: i32,
    freeze: i32,
    xoff: i32,
    yoff: i32,
    scrx: i32,
    scry: i32,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
    _scr2rgb_lut: *const u16,
    rgbfx_freeze_lut: *const *const u16,
    shade: crate::upscale::SpriteShade,
) {
    if sidx < 0 {
        return;
    }
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            unsafe {
                r.draw_sprite(
                    sidx as usize,
                    sprite_id,
                    w,
                    h,
                    rgb565,
                    colorkey565,
                    apix_ptr as *const HdApix,
                    acnt,
                    grid,
                    freeze,
                    xoff,
                    yoff,
                    scrx,
                    scry,
                    x_offset,
                    y_offset,
                    clipsx,
                    clipsy,
                    clipex,
                    clipey,
                    rgbfx_freeze_lut,
                    shade,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hd_draw_char_sheet(
    hd_char: char_sheet::CharHdDraw,
    scale: u8,
    sink: i32,
    grid: i32,
    freeze: i32,
    cx: i32,
    cy: i32,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
    shade: crate::upscale::SpriteShade,
) -> bool {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            return r.draw_char_sheet(
                hd_char, scale, sink, grid, freeze, cx, cy, x_offset, y_offset, clipsx, clipsy,
                clipex, clipey, shade,
            );
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
pub fn hd_fill_rect(
    sx: i32,
    sy: i32,
    ex: i32,
    ey: i32,
    color565: u16,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.fill_rect(
                sx, sy, ex, ey, color565, x_offset, y_offset, clipsx, clipsy, clipex, clipey,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hd_darken_rect(
    sx: i32,
    sy: i32,
    ex: i32,
    ey: i32,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.darken_rect(sx, sy, ex, ey, x_offset, y_offset, clipsx, clipsy, clipex, clipey);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hd_shaded_rect(
    sx: i32,
    sy: i32,
    ex: i32,
    ey: i32,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.shaded_rect(sx, sy, ex, ey, x_offset, y_offset, clipsx, clipsy, clipex, clipey);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hd_draw_line(
    fx: i32,
    fy: i32,
    tx: i32,
    ty: i32,
    color565: u16,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.draw_line(
                fx, fy, tx, ty, color565, x_offset, y_offset, clipsx, clipsy, clipex, clipey,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hd_draw_pixel(
    x: i32,
    y: i32,
    color565: u16,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.draw_pixel(x, y, color565, x_offset, y_offset, clipsx, clipsy, clipex, clipey);
        }
    }
}

#[allow(clippy::too_many_arguments)]
/// # Safety
/// If `text` is non-null, it must point to a valid NUL-terminated C string.
pub unsafe fn hd_draw_text(
    sx: i32,
    sy: i32,
    color565: u16,
    flags: i32,
    text: *const c_char,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
) -> i32 {
    if text.is_null() {
        return sx;
    }
    let bytes = unsafe { CStr::from_ptr(text).to_bytes() };
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            return unsafe {
                r.draw_text(
                    sx, sy, color565, flags, bytes, x_offset, y_offset, clipsx, clipsy, clipex,
                    clipey,
                )
            };
        }
    }
    sx
}

#[allow(clippy::too_many_arguments)]
pub fn hd_draw_text_char(
    sx: i32,
    sy: i32,
    c: i32,
    color565: u16,
    big_font: i32,
    x_offset: i32,
    y_offset: i32,
    clipsx: i32,
    clipsy: i32,
    clipex: i32,
    clipey: i32,
) -> i32 {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            return unsafe {
                r.draw_text_char(
                    sx, sy, c, color565, big_font, x_offset, y_offset, clipsx, clipsy, clipex,
                    clipey,
                )
            };
        }
    }
    0
}

/// # Safety
/// If `text` is non-null, it must point to a valid NUL-terminated C string.
pub unsafe fn hd_spawn_popup(text: *const c_char, r: u8, g: u8, b: u8, scrx: i32, scry: i32) {
    if text.is_null() {
        return;
    }
    let s = unsafe { CStr::from_ptr(text).to_string_lossy() };
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(ren) = guard.as_mut() {
            ren.spawn_popup(&s, r, g, b, scrx, scry);
        }
    }
}

pub fn hd_push_speech_bubble(speaker: &str, text: &str) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(ren) = guard.as_mut() {
            ren.push_speech_bubble(speaker, text);
        }
    }
}

pub fn hd_update_fps_sample() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.update_fps();
        }
    }
}

// ============================================================================
// Built-In GPU Login & Launcher Screen FFI (replaces legacy Win32 DialogBox)
// ============================================================================

#[allow(clippy::too_many_arguments)]
/// # Safety
/// Non-null output buffers must be writable for their given capacities; scalar pointers must be writable.
pub unsafe fn hd_launcher_load_prefs(
    out_user: *mut c_char,
    user_cap: i32,
    out_pass: *mut c_char,
    pass_cap: i32,
    out_server: *mut c_char,
    srv_cap: i32,
    out_windowed: *mut i32,
    out_widescreen: *mut i32,
    out_sound: *mut i32,
    out_save_pwd: *mut i32,
) -> i32 {
    let Some(cfg) = login::load_launcher_ini() else {
        return 0;
    };
    unsafe {
        copy_cstr_out(out_user, user_cap, &cfg.username);
        copy_cstr_out(out_pass, pass_cap, &cfg.password);
        copy_cstr_out(out_server, srv_cap, &cfg.server);
        if !out_windowed.is_null() {
            *out_windowed = if cfg.windowed { 1 } else { 0 };
        }
        if !out_widescreen.is_null() {
            *out_widescreen = if cfg.widescreen { 1 } else { 0 };
        }
        if !out_sound.is_null() {
            *out_sound = if cfg.enable_sound { 1 } else { 0 };
        }
        if !out_save_pwd.is_null() {
            *out_save_pwd = if cfg.save_pwd { 1 } else { 0 };
        }
    }
    1
}

#[allow(clippy::too_many_arguments)]
/// # Safety
/// Any non-null C string pointers must point to valid NUL-terminated strings.
pub unsafe fn hd_login_open(
    user: *const c_char,
    pass: *const c_char,
    server: *const c_char,
    save_pwd: i32,
    windowed: i32,
    widescreen: i32,
    enable_sound: i32,
) {
    let u = unsafe { read_cstr_lossy(user) };
    let p = unsafe { read_cstr_lossy(pass) };
    let s = unsafe { read_cstr_lossy(server) };
    if let Ok(mut st) = login_cell().lock() {
        st.open(&u, &p, &s, save_pwd != 0, windowed != 0, widescreen != 0, enable_sound != 0);
    }
}

pub fn hd_login_active() -> i32 {
    if let Ok(st) = login_cell().lock() {
        if st.active {
            return 1;
        }
    }
    0
}

pub fn hd_login_result() -> i32 {
    if let Ok(st) = login_cell().lock() {
        return st.result;
    }
    -1
}

/// # Safety
/// Any non-null output pointer must be valid for writes of a single `i32`.
pub unsafe fn hd_login_poll_actions(out_toggle_fs: *mut i32, out_toggle_wide: *mut i32) {
    if let Ok(mut st) = login_cell().lock() {
        st.poll_pending();
        unsafe {
            if !out_toggle_fs.is_null() {
                *out_toggle_fs = if st.pending_toggle_fullscreen { 1 } else { 0 };
            }
            if !out_toggle_wide.is_null() {
                *out_toggle_wide = if st.pending_toggle_widescreen { 1 } else { 0 };
            }
        }
        st.pending_toggle_fullscreen = false;
        st.pending_toggle_widescreen = false;
    }
}

pub fn hd_login_sync_display(windowed: i32, widescreen: i32) {
    if let Ok(mut st) = login_cell().lock() {
        st.windowed = windowed != 0;
        st.widescreen = widescreen != 0;
    }
}

pub fn hd_login_set_shot_mode(mode: &str) {
    if let Ok(mut st) = login_cell().lock() {
        match mode {
            "create" | "create-male" => {
                st.mode = login::LoginMode::CreateCharacter;
                st.create_gender = login::CharGender::Male;
            }
            "create-female" => {
                st.mode = login::LoginMode::CreateCharacter;
                st.create_gender = login::CharGender::Female;
            }
            "delete" => {
                st.mode = login::LoginMode::DeleteCharacter;
            }
            _ => {}
        }
    }
}

pub fn hd_login_mouse(lx: i32, ly: i32, event: i32) {
    let (log_w, log_h) = if let Ok(guard) = ren_cell().lock() {
        if let Some(r) = guard.as_ref() {
            r.logical_size()
        } else {
            (1066.0, 600.0)
        }
    } else {
        (1066.0, 600.0)
    };
    if let Ok(mut st) = login_cell().lock() {
        if st.active {
            st.handle_mouse(lx as f32, ly as f32, event, log_w, log_h);
        }
    }
}

pub fn hd_login_key(vk: u32, shift: i32, ctrl: i32) -> bool {
    if let Ok(mut st) = login_cell().lock() {
        if st.active {
            return st.handle_key(vk, shift != 0, ctrl != 0);
        }
    }
    false
}

pub fn hd_login_char(ch: u32) {
    if let Ok(mut st) = login_cell().lock() {
        if st.active {
            st.handle_char(ch);
        }
    }
}

pub fn hd_login_render_frame() {
    let st_guard = login_cell().lock();
    let Ok(st) = st_guard else {
        return;
    };
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            unsafe { r.render_login_frame(&st) };
        }
    }
}

#[allow(clippy::too_many_arguments)]
/// # Safety
/// Non-null output buffers must be writable for their given capacities; scalar pointers must be writable.
pub unsafe fn hd_login_get_result(
    out_user: *mut c_char,
    user_cap: i32,
    out_pass: *mut c_char,
    pass_cap: i32,
    out_host: *mut c_char,
    host_cap: i32,
    out_port: *mut i32,
    out_save_pwd: *mut i32,
    out_windowed: *mut i32,
    out_widescreen: *mut i32,
    out_sound: *mut i32,
) {
    if let Ok(st) = login_cell().lock() {
        let (host, port) = st.split_server();
        unsafe {
            copy_cstr_out(out_user, user_cap, &st.username);
            copy_cstr_out(out_pass, pass_cap, &st.password);
            copy_cstr_out(out_host, host_cap, &host);
            if !out_port.is_null() {
                *out_port = port;
            }
            if !out_save_pwd.is_null() {
                *out_save_pwd = if st.save_pwd { 1 } else { 0 };
            }
            if !out_windowed.is_null() {
                *out_windowed = if st.windowed { 1 } else { 0 };
            }
            if !out_widescreen.is_null() {
                *out_widescreen = if st.widescreen { 1 } else { 0 };
            }
            if !out_sound.is_null() {
                *out_sound = if st.enable_sound { 1 } else { 0 };
            }
        }
    }
}

pub fn hd_draw_help_drawer(
    px0: i32,
    py0: i32,
    px1: i32,
    py1: i32,
    page: i32,
    x_offset: i32,
    y_offset: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            unsafe { r.draw_help_drawer(px0, py0, px1, py1, page, x_offset, y_offset) };
        }
    }
}

pub fn hd_draw_quest_drawer(
    px0: i32,
    py0: i32,
    px1: i32,
    py1: i32,
    page: i32,
    x_offset: i32,
    y_offset: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            unsafe { r.draw_quest_drawer(px0, py0, px1, py1, page, x_offset, y_offset) };
        }
    }
}

pub fn hd_draw_modern_skills_rows(
    sx0: i32,
    sy0: i32,
    sx1: i32,
    sy1: i32,
    x_offset: i32,
    y_offset: i32,
    rows: &[renderer::ui::drawers::ModernSkillRow],
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            unsafe { r.draw_modern_skills_rows(sx0, sy0, sx1, sy1, x_offset, y_offset, rows) };
        }
    }
}

pub fn hd_draw_modern_look_card(name: &str, desc: &str, x_offset: i32, y_offset: i32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            unsafe { r.draw_modern_look_card(name, desc, x_offset, y_offset) };
        }
    }
}

pub fn hd_draw_modern_tutor_hint(text: &str) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            unsafe { r.draw_modern_tutor_hint(text) };
        }
    }
}

pub fn hd_draw_modern_color_toolbox(cur_tab: i32, r: i32, g: i32, b: i32, paused: bool) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(ren) = guard.as_mut() {
            unsafe { ren.draw_modern_color_toolbox(cur_tab, r, g, b, paused) };
        }
    }
}

pub fn hd_draw_modern_teleport_frame(clan_offset: i32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            unsafe { r.draw_modern_teleport_frame(clan_offset) };
        }
    }
}

pub fn hd_draw_modern_teleport_pins(
    map_x0: i32,
    map_y0: i32,
    pins: &[renderer::ui::drawers::TeleportPin],
    hover_label: &str,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            unsafe { r.draw_modern_teleport_pins(map_x0, map_y0, pins, hover_label) };
        }
    }
}

pub fn hd_draw_ui_slot_well(
    cx: i32,
    cy: i32,
    size: i32,
    selected: bool,
    x_offset: i32,
    y_offset: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.draw_ui_slot_well(cx, cy, size, selected, x_offset, y_offset);
        }
    }
}

pub fn hd_draw_ui_rect_plate(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    highlighted: bool,
    x_offset: i32,
    y_offset: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.draw_ui_rect_plate(x0, y0, x1, y1, highlighted, x_offset, y_offset);
        }
    }
}

pub fn hd_draw_ui_hud_icon(
    icon_idx: usize,
    cx: i32,
    cy: i32,
    size: i32,
    bright: bool,
    x_offset: i32,
    y_offset: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.draw_ui_hud_icon(icon_idx, cx, cy, size, bright, x_offset, y_offset);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hd_draw_ui_forged_button(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    label: &str,
    danger: bool,
    hovered: bool,
    x_offset: i32,
    y_offset: i32,
) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.draw_ui_forged_button(x0, y0, x1, y1, label, danger, hovered, x_offset, y_offset);
        }
    }
}

pub fn hd_draw_item_tooltip(data: &gui::tooltip::ItemTooltipData, anchor_x: f32, anchor_y: f32) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            unsafe { r.draw_item_tooltip(data, anchor_x, anchor_y) };
        }
    }
}

pub fn hd_set_disconnect_overlay(is_kicked: bool, reason: &str) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_disconnect_overlay(Some((is_kicked, reason.to_string())));
        }
    }
}

pub fn hd_clear_disconnect_overlay() {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.set_disconnect_overlay(None);
        }
    }
}

pub fn hd_apply_modern_settings(s: &util::ModernSettings) {
    if let Ok(mut guard) = ren_cell().lock() {
        if let Some(r) = guard.as_mut() {
            r.tuning.show_minimap = s.show_minimap;
            r.tuning.rtgi_enabled = s.rtgi_enabled;
            r.tuning.sun_shadows = s.sun_shadows;
            r.tuning.water_fx = s.water_fx;
            r.tuning.shadows_enabled = s.shadows_enabled;
            r.tuning.hdr_output = s.hdr_output;
            r.tuning.weather_mode = s.weather_mode;
            r.tuning.dof_strength = s.dof_strength;
            r.tuning.bloom_intensity = s.bloom_intensity;
            r.tuning.cas_sharpness = s.cas_sharpness;
            r.apply_hdr_swapchain();
        }
    }
}

pub fn hd_collect_modern_settings(s: &mut util::ModernSettings) {
    if let Ok(guard) = ren_cell().lock() {
        if let Some(r) = guard.as_ref() {
            s.show_minimap = r.tuning.show_minimap;
            s.rtgi_enabled = r.tuning.rtgi_enabled;
            s.sun_shadows = r.tuning.sun_shadows;
            s.water_fx = r.tuning.water_fx;
            s.shadows_enabled = r.tuning.shadows_enabled;
            s.hdr_output = r.tuning.hdr_output;
            s.weather_mode = r.tuning.weather_mode;
            s.dof_strength = r.tuning.dof_strength;
            s.bloom_intensity = r.tuning.bloom_intensity;
            s.cas_sharpness = r.tuning.cas_sharpness;
        }
    }
}
