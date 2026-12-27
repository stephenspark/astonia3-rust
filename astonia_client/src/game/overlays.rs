//! Game HUD overlays, bubbles, coordinate projection, and top-level frame display.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/game.c`.

use crate::display::text::dd_drawtext;
use crate::display::window::{dd_cfg, view, with_dd_stats};
use crate::game::display_list::{dl_next_set, quick_grid_raw, DL_BUF, TARGET_LOCK};
use crate::game::scene_build::{display_game_map, display_game_spells, display_game_spells2};
use crate::gui::math::{mtos, MAP_SCROLL};
use crate::gui::state::gui_colors;
use crate::net::{player_state, SYNC, WORLD};
use std::ffi::{c_char, CStr};

use crate::game::map::{display_pents, get_sink};
use crate::net::server_map::CMap;
use crate::sprite::get_chr_height;

const DIST: i32 = crate::net::server_map::DIST as i32;
const MAPDX: usize = (DIST as usize) * 2 + 1;
const MAPDY: usize = (DIST as usize) * 2 + 1;
const MAXBUB: usize = 100;
const FDY: i32 = 20;

const GME_LAY: i32 = 110;

const DDFX_NLIGHT: i32 = 15;
const DD_CENTER: i32 = 1;
const DD_SMALL: i32 = 8;
const DD_FRAME: i32 = 16;

const PAC_IDLE: i32 = 0;
const PAC_MOVE: i32 = 1;
const PAC_TAKE: i32 = 2;
const PAC_DROP: i32 = 3;
const PAC_KILL: i32 = 4;
const PAC_USE: i32 = 5;
const PAC_BLESS: i32 = 6;
const PAC_HEAL: i32 = 7;
const PAC_FREEZE: i32 = 8;
const PAC_FIREBALL: i32 = 9;
const PAC_BALL: i32 = 10;
const PAC_MAGICSHIELD: i32 = 11;
const PAC_FLASH: i32 = 12;
const PAC_WARCRY: i32 = 13;
const PAC_LOOK_MAP: i32 = 14;
const PAC_GIVE: i32 = 15;
const PAC_BERSERK: i32 = 16;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CDdfx {
    pub sprite: i32,
    pub sink: i8,
    pub scale: u8,
    pub cr: i8,
    pub cg: i8,
    pub cb: i8,
    pub clight: i8,
    pub sat: i8,
    pub c1: u16,
    pub c2: u16,
    pub c3: u16,
    pub shine: u16,
    pub light: i8,
    pub freeze: i8,
    pub grid: i8,
    pub ml: i8,
    pub ll: i8,
    pub rl: i8,
    pub ul: i8,
    pub dl: i8,
    pub align: i8,
    pub clipsx: i16,
    pub clipex: i16,
    pub clipsy: i16,
    pub clipey: i16,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CDl {
    pub layer: i32,
    pub x: i32,
    pub y: i32,
    pub h: i32,
    pub ddfx: CDdfx,
    pub highlight: u8,
    pub call: i8,
    pub call_x1: i32,
    pub call_y1: i32,
    pub call_x2: i32,
    pub call_y2: i32,
    pub call_x3: i32,
    pub sub_x: f32,
    pub sub_y: f32,
    pub hd_char: crate::char_sheet::CharHdDraw,
}

const _: () = assert!(std::mem::size_of::<CDdfx>() == 40);
const _: () = assert!(std::mem::size_of::<CDl>() == 116);

#[derive(Copy, Clone)]
struct Bubble {
    bub_type: i32,
    origx: i32,
    origy: i32,
    cx: i32,
    cy: i32,
    state: i32,
}

const EMPTY_BUBBLE: Bubble = Bubble { bub_type: 0, origx: 0, origy: 0, cx: 0, cy: 0, state: 0 };

pub struct UiState {
    bubbles: [Bubble; MAXBUB],
}

use std::cell::RefCell;

thread_local! {
    pub static UI_STATE: RefCell<UiState> = const { RefCell::new(UiState { bubbles: [EMPTY_BUBBLE; MAXBUB] }) };
}

use crate::util::c_rand as rand;

#[inline]
fn mapmn(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= (MAPDX as i32) || y >= (MAPDY as i32) {
        return -1;
    }
    x + y * (MAPDX as i32)
}

#[inline]
unsafe fn random_n(a: i32) -> i32 {
    rand() % a
}

pub fn add_bubble(x: i32, y: i32, h: i32) {
    unsafe {
        let mut offx = 0i32;
        let mut offy = 0i32;
        let ms = MAP_SCROLL.get();
        mtos(player_state().originx, player_state().originy, &mut offx, &mut offy);
        offx -= ms.mapaddx * 2;
        offy -= ms.mapaddy * 2;

        UI_STATE.with_borrow_mut(|ui| {
            for b in ui.bubbles.iter_mut() {
                if b.state == 0 {
                    b.state = 1;
                    b.origx = x + offx;
                    b.origy = y + offy;
                    b.cx = x + offx;
                    b.cy = y - h + offy;
                    b.bub_type = random_n(3);
                    return;
                }
            }
        });
    }
}

pub fn show_bubbles() {
    unsafe {
        let mut offx = 0i32;
        let mut offy = 0i32;
        let ms = MAP_SCROLL.get();
        mtos(player_state().originx, player_state().originy, &mut offx, &mut offy);
        offx -= ms.mapaddx * 2;
        offy -= ms.mapaddy * 2;

        UI_STATE.with_borrow_mut(|ui| {
            for b in ui.bubbles.iter_mut() {
                if b.state == 0 {
                    continue;
                }
                let mut spr = (b.state - 1) % 6;
                if spr > 3 {
                    spr = 3 - (spr - 3);
                }
                spr += b.bub_type * 3;

                let dl = dl_next_set(GME_LAY, 1140 + spr, b.cx - offx, b.origy - offy, DDFX_NLIGHT);
                if !dl.is_null() {
                    (*dl).h = b.origy - b.cy;
                }
                b.state += 1;
                b.cx += 2 - random_n(5);
                b.cy -= 1 + random_n(3);
                if b.cy < 1 {
                    b.state = 0;
                }
                if b.state > 50 {
                    b.state = 0;
                }
            }
        });
    }
}

pub fn trans_x(frx: i32, fry: i32, tox: i32, toy: i32, step: i32, start: i32) -> i32 {
    let mut dx = tox - frx;
    let mut dy = toy - fry;
    if dx != 0 || dy != 0 {
        let step_s = (step * 24 / crate::net::current_tickrate()).max(1);
        if dx.abs() > dy.abs() {
            dy = dy * step_s / dx.abs();
            dx = dx * step_s / dx.abs();
        } else {
            dx = dx * step_s / dy.abs();
            dy = dy * step_s / dy.abs();
        }
    }

    let mut x = frx * 1024 + 512;
    let mut y = fry * 1024 + 512;

    let tick = SYNC.with_borrow(|s| s.tick);
    x += dx * (tick - start);
    y += dy * (tick - start);
    let rc = crate::render_cfg();
    if rc.interp_enabled != 0 {
        x += (dx as f32 * rc.subtick_alpha) as i32;
        y += (dy as f32 * rc.subtick_alpha) as i32;
    }

    x -= (player_state().originx - DIST) * 1024;
    y -= (player_state().originy - DIST) * 1024;

    let ms = MAP_SCROLL.get();
    (x - y) * 20 / 1024 + ms.mapoffx + ms.mapaddx
}

pub fn trans_y(frx: i32, fry: i32, tox: i32, toy: i32, step: i32, start: i32) -> i32 {
    let mut dx = tox - frx;
    let mut dy = toy - fry;
    if dx != 0 || dy != 0 {
        let step_s = (step * 24 / crate::net::current_tickrate()).max(1);
        if dx.abs() > dy.abs() {
            dy = dy * step_s / dx.abs();
            dx = dx * step_s / dx.abs();
        } else {
            dx = dx * step_s / dy.abs();
            dy = dy * step_s / dy.abs();
        }
    }

    let mut x = frx * 1024 + 512;
    let mut y = fry * 1024 + 512;

    let tick = SYNC.with_borrow(|s| s.tick);
    x += dx * (tick - start);
    y += dy * (tick - start);
    let rc = crate::render_cfg();
    if rc.interp_enabled != 0 {
        x += (dx as f32 * rc.subtick_alpha) as i32;
        y += (dy as f32 * rc.subtick_alpha) as i32;
    }

    x -= (player_state().originx - DIST) * 1024;
    y -= (player_state().originy - DIST) * 1024;

    let ms = MAP_SCROLL.get();
    (x + y) * 10 / 1024 + ms.mapoffy + ms.mapaddy - FDY / 2
}

/// Maps wire-protocol `cell.action` (`astonia_proto::AC_*`) to `(spell_name, icon_idx, accent)`.
/// Returns `None` for non-spell actions (idle, walk, melee attacks 4..=6, use 7, die 50).
pub(crate) fn classify_cast_action(action: u8) -> Option<(&'static str, Option<usize>, [f32; 4])> {
    match action {
        10 | 11 => Some(("Fireball", Some(3), [0.98, 0.44, 0.22, 1.0])),
        12 | 13 => Some(("Lightning Ball", Some(4), [0.44, 0.78, 1.0, 1.0])),
        14 => Some(("Magic Shield", Some(2), [0.68, 0.60, 1.0, 1.0])),
        15 => Some(("Lightning Flash", Some(5), [0.54, 0.86, 1.0, 1.0])),
        16..=18 => Some(("Bless", Some(0), [0.96, 0.78, 0.34, 1.0])),
        19..=21 => Some(("Heal", Some(1), [0.36, 0.88, 0.54, 1.0])),
        22 => Some(("Freeze", Some(6), [0.46, 0.90, 0.98, 1.0])),
        23 => Some(("Warcry", Some(7), [0.96, 0.34, 0.34, 1.0])),
        27 => Some(("Pulse", Some(8), [0.78, 0.52, 0.98, 1.0])),
        24..=26 => Some(("Casting Spell", None, [0.94, 0.68, 0.26, 1.0])),
        _ => None,
    }
}

pub fn display_game_names() {
    unsafe {
        let (qptr, mq) = quick_grid_raw();
        if qptr.is_null() {
            return;
        }
        let qslice = std::slice::from_raw_parts(qptr, mq);
        WORLD.with_borrow(|w| {
            let map_cells = &w.map;
            let players = &w.player;

            // Sync Traditional Centered Player Cast Bar from center tile action state
            let self_cell = &map_cells[MAPDX * MAPDY / 2];
            let player_cast =
                if self_cell.csprite != 0 && self_cell.duration > 2 && self_cell.step > 0 {
                    classify_cast_action(self_cell.action).map(|(spell_name, icon_idx, accent)| {
                        let rem_ticks =
                            (self_cell.duration as i32 - self_cell.step as i32).max(0) as f32;
                        let tickrate = crate::net::current_tickrate().max(1) as f32;
                        crate::renderer::PlayerCastState {
                            spell_name: spell_name.to_string(),
                            icon_idx,
                            progress: (self_cell.step as f32 / self_cell.duration as f32)
                                .clamp(0.0, 1.0),
                            remaining_sec: rem_ticks / tickrate,
                            accent,
                        }
                    })
                } else {
                    None
                };
            crate::hd_set_player_cast(player_cast);

            let ms = MAP_SCROLL.get();
            for q in qslice {
                let mn = q.mn[4] as usize;
                let cell = &map_cells[mn];
                let scrx = ms.mapaddx + q.cx;
                let scry = ms.mapaddy + q.cy;

                if cell.rlight == 0 || cell.rlight <= 1 {
                    continue;
                }
                if cell.csprite == 0 {
                    continue;
                }
                if cell.gsprite == 51066 || cell.gsprite == 51067 {
                    continue;
                }

                let (sub_x, sub_y) = crate::sprite::cell_subpixel_err(cell);
                let x = (scrx + cell.xadd as i32) as f32 + sub_x;
                let head_y = (scry + cell.yadd as i32 + get_chr_height(cell.csprite as i32) - 18
                    + get_sink(mn as i32, map_cells.as_ptr() as *mut CMap))
                    as f32
                    + sub_y;

                let p = &players[cell.cn as usize];
                let is_self = mn == (MAPDX * MAPDY / 2);
                let is_hovered = crate::gui::state::sel().chrsel == mn as i32;
                let tl = TARGET_LOCK.get();
                let is_locked = tl.kind == 1 && tl.cn == cell.cn;
                let is_friendly = crate::game::map::hd_is_friendly_char(mn as i32) != 0;
                let pname = CStr::from_ptr(p.name.as_ptr() as *const c_char).to_bytes();
                let name_s = String::from_utf8_lossy(pname).into_owned();
                let is_companion = name_s.contains("Companion");
                let pk_sign = match p.pk_status {
                    5 => "**",
                    4 => "*",
                    3 => "++",
                    2 => "+",
                    1 => "-",
                    _ => "",
                };
                let hp_pct = if cell.health > 1 {
                    (cell.health as f32 / 100.0).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let shield_pct = if cell.shield > 1 {
                    (cell.shield as f32 / 100.0).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let mana_pct =
                    if cell.mana > 1 { (cell.mana as f32 / 100.0).clamp(0.0, 1.0) } else { 0.0 };
                let cast_pct = if cell.duration > 2
                    && cell.step > 0
                    && classify_cast_action(cell.action).is_some()
                {
                    (cell.step as f32 / cell.duration as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                crate::hd_push_unit_plate(
                    x,
                    head_y,
                    view().x_offset,
                    view().y_offset,
                    crate::renderer::WorldUnitPlate {
                        lx: 0.0,
                        ly: 0.0,
                        name: name_s,
                        level: p.level as i32,
                        pk_sign: pk_sign.to_string(),
                        clan: p.clan,
                        is_self,
                        is_friendly,
                        is_companion,
                        is_hovered,
                        is_locked,
                        hp_pct,
                        shield_pct,
                        mana_pct,
                        cast_pct,
                        highlight_all: crate::render_cfg().highlight_all != 0,
                    },
                );
            }
        });
    }
}

pub fn display_game_act() {
    let ps = player_state();
    let (acttyp, actstr): (i32, Option<&std::ffi::CStr>) = match ps.act {
        PAC_MOVE => (0, Some(c"")),
        PAC_FIREBALL => (1, Some(c"fireball")),
        PAC_BALL => (1, Some(c"ball")),
        PAC_LOOK_MAP => (1, Some(c"look")),
        PAC_DROP => (1, Some(c"drop")),
        PAC_TAKE => (2, Some(c"take")),
        PAC_USE => (2, Some(c"use")),
        PAC_KILL => (3, Some(c"attack")),
        PAC_HEAL => (3, Some(c"heal")),
        PAC_BLESS => (3, Some(c"bless")),
        PAC_FREEZE => (3, Some(c"freeze")),
        PAC_GIVE => (3, Some(c"give")),
        PAC_IDLE | PAC_MAGICSHIELD | PAC_FLASH | PAC_WARCRY | PAC_BERSERK => (-1, None),
        _ => (-1, None),
    };

    if acttyp != -1 {
        if let Some(s) = actstr {
            let mn = mapmn(
                ps.actx - ps.originx + (MAPDX as i32) / 2,
                ps.acty - ps.originy + (MAPDY as i32) / 2,
            );
            if mn < 0 {
                return;
            }
            let mapx = mn % (MAPDX as i32);
            let mapy = mn / (MAPDX as i32);
            let mut scrx = 0i32;
            let mut scry = 0i32;
            mtos(mapx, mapy, &mut scrx, &mut scry);
            if acttyp == 0 {
                crate::hd_draw_move_target(
                    scrx as f32,
                    scry as f32,
                    view().x_offset,
                    view().y_offset,
                    dd_cfg().clipsx,
                    dd_cfg().clipsy,
                    dd_cfg().clipex,
                    dd_cfg().clipey,
                );
            } else {
                dd_drawtext(
                    scrx,
                    scry,
                    gui_colors().text,
                    DD_CENTER | DD_SMALL | DD_FRAME,
                    s.as_ptr(),
                );
            }
        }
    }
}

pub fn display_game() {
    with_dd_stats(|st| st.dd_tick += 1);
    display_game_spells();
    display_game_spells2();
    display_game_map();
    display_game_names();
    display_pents();
}

pub fn exit_game() {
    DL_BUF.with_borrow_mut(|buf| {
        buf.quick_vec.clear();
        buf.quick_vec.shrink_to_fit();
        buf.maxquick = 0;
        buf.dllist_vec.clear();
        buf.dllist_vec.shrink_to_fit();
        buf.dlsort_vec.clear();
        buf.dlsort_vec.shrink_to_fit();
        buf.dlused = 0;
        buf.dlmax = 0;
    });
}
