//! Spell effects and main isometric map drawlist submission.
//! Direct ABI-compatible port of `display_game_spells`, `display_game_spells2`,
//! and `display_game_map` from `Astonia_3_Client/moac/game.c`.

use crate::display::window::{dd_cfg, view};
use crate::gui::math::{MAP_SCROLL, mtos, stom};
use crate::gui::state::{GUI_RT, gui_cfg, sel};
use crate::net::{SYNC, WORLD, player_state};
use crate::{
    hd_add_distortion, hd_add_light, hd_draw_magic_ring, hd_draw_world_label, hd_set_target_frame,
    hd_spawn_particles, hd_trigger_shake,
};
use std::f64::consts::PI;
use std::ffi::c_char;

use crate::game::display_list::{
    DL_STATS, TARGET_LOCK, dl_autogrid, dl_call_bless, dl_call_potion, dl_call_pulse,
    dl_call_pulseback, dl_call_rain2, dl_call_shadow, dl_call_strike, dl_next_set, dl_play,
    quick_grid_raw,
};
use crate::game::map::{get_sink, hd_is_friendly_char};
use crate::game::overlays::{CDdfx, add_bubble, display_game_act, show_bubbles, trans_x, trans_y};
use crate::net::protocol::is_char_ceffect;
use crate::net::server_map::{CComplexSprite, CMap};
use crate::sprite::{get_lay_sprite, get_offset_sprite};

const DIST: i32 = crate::net::server_map::DIST as i32;
const MAPDX: usize = crate::net::server_map::MAPDX;
const MAPDY: usize = crate::net::server_map::MAPDY;
const MAP_CELLS: usize = crate::net::server_map::MAP_CELLS;
const MAXCHARS: usize = 2048;
const MAXEF: usize = 64;

const SPR_FFIELD: i32 = 10;
const SPR_FIELD: i32 = 12;

const GND_LAY: i32 = 100;
const GND2_LAY: i32 = 101;
const GNDSTR_LAY: i32 = 103;
const GNDSEL_LAY: i32 = 105;
const GME_LAY: i32 = 110;
const GME_LAY2: i32 = 111;

const DDFX_BRIGHT: i32 = 0;
const DDFX_NLIGHT: i32 = 15;
const DDFX_MAX_FREEZE: i32 = 8;

const CMF_VISIBLE: u32 = 16;
const CMF_TAKE: u32 = 32;
const CMF_USE: u32 = 64;
const CMF_INFRA: u32 = 128;
const CMF_UNDERWATER: u32 = 256;

const MMF_SIGHTBLOCK: i32 = 1 << 1;
const MMF_STRAIGHT_T: i32 = 1 << 5;
const MMF_STRAIGHT_B: i32 = 1 << 6;
const MMF_STRAIGHT_L: i32 = 1 << 7;
const MMF_STRAIGHT_R: i32 = 1 << 8;

const EXF_BRIGHT: u32 = 1 << 0;

#[inline]
const fn irgb(r: i32, g: i32, b: i32) -> u16 {
    (((r) << 10) | ((g) << 5) | (b)) as u16
}

#[inline]
fn mapmn(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= (MAPDX as i32) || y >= (MAPDY as i32) {
        return -1;
    }
    x + y * (MAPDX as i32)
}

#[inline]
fn apply_complex_sprite(ddfx: &mut CDdfx, cs: &CComplexSprite) {
    ddfx.scale = cs.scale;
    ddfx.cr = cs.cr as i8;
    ddfx.cg = cs.cg as i8;
    ddfx.cb = cs.cb as i8;
    ddfx.clight = cs.light as i8;
    ddfx.sat = cs.sat as i8;
    ddfx.c1 = cs.c1;
    ddfx.c2 = cs.c2;
    ddfx.c3 = cs.c3;
    ddfx.shine = cs.shine;
}

#[inline]
fn apply_env_tint(ddfx: &mut CDdfx, flags: u32) {
    if (flags & CMF_INFRA) != 0 {
        ddfx.cr = (ddfx.cr as i32 + 80).min(120) as i8;
        ddfx.sat = (ddfx.sat as i32 + 15).min(20) as i8;
    }
    if (flags & CMF_UNDERWATER) != 0 {
        ddfx.cb = (ddfx.cb as i32 + 80).min(120) as i8;
        ddfx.sat = (ddfx.sat as i32 + 10).min(20) as i8;
    }
}

#[inline]
fn apply_underwater_tint(ddfx: &mut CDdfx, flags: u32) {
    if (flags & CMF_UNDERWATER) != 0 {
        ddfx.cb = (ddfx.cb as i32 + 80).min(120) as i8;
        ddfx.sat = (ddfx.sat as i32 + 10).min(20) as i8;
    }
}

#[inline]
fn apply_neighbor_lights(ddfx: &mut CDdfx, q_mn: &[i32; 9], cells: &[CMap], default_light: i32) {
    let pick = |slot: usize| -> i8 {
        let mna = q_mn[slot];
        if mna != 0 && cells[mna as usize].rlight != 0 {
            cells[mna as usize].rlight
        } else {
            default_light as i8
        }
    };
    ddfx.ll = pick(3);
    ddfx.rl = pick(5);
    ddfx.ul = pick(1);
    ddfx.dl = pick(7);
}

pub fn display_game_spells() {
    unsafe {
        let start = crate::util::ticks_ms();
        let (qptr, mq) = quick_grid_raw();
        if qptr.is_null() {
            let mut st = DL_STATS.get();
            st.ds_time = crate::util::ticks_ms().wrapping_sub(start) as i32;
            DL_STATS.set(st);
            return;
        }
        let qslice = std::slice::from_raw_parts(qptr, mq);
        WORLD.with_borrow_mut(|w| {
            let map_cells = &mut w.map;
            let cef = &w.ceffect;
            let uef = &w.ueffect;

            let ms = MAP_SCROLL.get();
            for q in qslice {
                let mn = q.mn[4] as usize;
                let scrx = ms.mapaddx + q.cx;
                let scry = ms.mapaddy + q.cy;
                let light = map_cells[mn].rlight as i32;
                if light == 0 {
                    continue;
                }

                let gs = map_cells[mn].gsprite;
                let mut sink = 0u8;
                if (59405..=59413).contains(&gs) {
                    sink = 8;
                }
                if (59414..=59422).contains(&gs) {
                    sink = 16;
                }
                if (59423..=59431).contains(&gs) {
                    sink = 24;
                }
                if (20815..=20823).contains(&gs) {
                    sink = 36;
                }
                map_cells[mn].sink = sink;

                let mut e = 0usize;
                while e < 68 {
                    let nr: i32;
                    if e < 4 {
                        let fn_nr = map_cells[mn].ef[e] as i32;
                        if fn_nr != 0 {
                            nr = (0..MAXEF)
                                .find(|&i| uef[i] != 0 && cef[i].words[0] == fn_nr)
                                .map(|i| i as i32)
                                .unwrap_or(-1);
                        } else {
                            e += 1;
                            continue;
                        }
                    } else if map_cells[mn].cn != 0 {
                        let mut found = e - 4;
                        while found < MAXEF {
                            if uef[found] != 0
                                && is_char_ceffect(cef[found].words[1]) != 0
                                && (cef[found].words[2] as u32) == map_cells[mn].cn
                            {
                                break;
                            }
                            found += 1;
                        }
                        if found == MAXEF {
                            break;
                        }
                        nr = found as i32;
                        e = found + 4;
                    } else {
                        break;
                    }

                    if nr != -1 {
                        let ef = &cef[nr as usize].words;
                        let ef_type = ef[1];
                        let mxadd = map_cells[mn].xadd as i32;
                        let myadd = map_cells[mn].yadd as i32;
                        let mflags = map_cells[mn].flags;

                        match ef_type {
                            1 => {
                                // shield: [2]=cn, [3]=start
                                let diff = (SYNC.with_borrow(|s| s.tick) - ef[3]) * 24
                                    / crate::net::current_tickrate();
                                if (0..3).contains(&diff) {
                                    let dl = dl_next_set(
                                        GME_LAY,
                                        1002 + diff,
                                        scrx + mxadd,
                                        scry + myadd + 1,
                                        DDFX_NLIGHT,
                                    );
                                    if dl.is_null() {
                                        crate::log_note!("error in shield #1");
                                    } else {
                                        hd_add_light(
                                            (scrx + mxadd) as f32,
                                            (scry + myadd - 18) as f32,
                                            view().x_offset,
                                            95.0,
                                            0.42,
                                            0.56,
                                            1.0,
                                            0.65,
                                            0.35,
                                        );
                                    }
                                }
                            }
                            5 => {
                                // flash: [2]=cn
                                let ang = 2.0 * PI * (GUI_RT.with_borrow(|r| r.now) % 1000) as f64
                                    / 1000.0;
                                let x = scrx + mxadd + (ang.cos() * 16.0) as i32;
                                let y = scry + myadd + (ang.sin() * 8.0) as i32;
                                let dl = dl_next_set(GME_LAY, 1006, x, y, DDFX_NLIGHT);
                                if dl.is_null() {
                                    crate::log_note!("error in flash #1");
                                } else {
                                    hd_add_light(
                                        x as f32,
                                        (y - 24) as f32,
                                        view().x_offset,
                                        105.0,
                                        0.35,
                                        0.78,
                                        1.0,
                                        0.70,
                                        0.8,
                                    );
                                    let dl2 = dl_next_set(GME_LAY, 1005, x, y, DDFX_NLIGHT);
                                    if dl2.is_null() {
                                        crate::log_note!("error in flash #2");
                                    } else {
                                        (*dl2).h = 50;
                                    }
                                }
                            }
                            3 => {
                                // strike: [2]=cn, [3]=x, [4]=y
                                let mapx = ef[3] - player_state().originx + DIST;
                                let mapy = ef[4] - player_state().originy + DIST;
                                let mna = mapmn(mapx, mapy);
                                let mut x1 = 0i32;
                                let mut y1 = 0i32;
                                mtos(mapx, mapy, &mut x1, &mut y1);

                                let h1 = if mna >= 0 && map_cells[mna as usize].cn != 0 {
                                    let ang =
                                        2.0 * PI * (GUI_RT.with_borrow(|r| r.now) % 1000) as f64
                                            / 1000.0;
                                    x1 = x1
                                        + map_cells[mna as usize].xadd as i32
                                        + (ang.cos() * 16.0) as i32;
                                    y1 = y1
                                        + map_cells[mna as usize].yadd as i32
                                        + (ang.sin() * 8.0) as i32;
                                    50
                                } else {
                                    // Snap Lightning Ball arcs directly to the flying `CEF_BALL` orb
                                    // when one is near `(x1, y1)` so the bolt leaps right out of the ball.
                                    let mut best_d = 120i32;
                                    for b_idx in 0..MAXEF {
                                        if uef[b_idx] != 0 && cef[b_idx].words[1] == 2 {
                                            let bef = &cef[b_idx].words;
                                            let bx = trans_x(
                                                bef[3], bef[4], bef[5], bef[6], 128, bef[2],
                                            );
                                            let by = trans_y(
                                                bef[3], bef[4], bef[5], bef[6], 128, bef[2],
                                            );
                                            let d = (bx - x1).abs() + (by - y1).abs();
                                            if d < best_d {
                                                best_d = d;
                                                x1 = bx;
                                                y1 = by;
                                            }
                                        }
                                    }
                                    20
                                };

                                let x2 = scrx + mxadd;
                                let y2 = scry + myadd;
                                let h2 = 25;

                                if (x1 - x2).abs() + (y1 - y2).abs() <= 480 {
                                    hd_add_light(
                                        x2 as f32,
                                        (y2 - 18) as f32,
                                        view().x_offset,
                                        125.0,
                                        0.40,
                                        0.85,
                                        1.0,
                                        0.95,
                                        1.0,
                                    );
                                    if crate::render_cfg().subtick_alpha < 0.05 {
                                        hd_spawn_particles(
                                            x2 as f32,
                                            (y2 - 18) as f32,
                                            view().x_offset,
                                            0.45,
                                            0.88,
                                            1.0,
                                            10,
                                        );
                                        hd_trigger_shake(0.45);
                                    }
                                    dl_call_strike(GME_LAY, x1, y1, h1, x2, y2, h2);
                                }
                            }
                            7 => {
                                // explode: [2]=start, [3]=base
                                let raw_diff = SYNC.with_borrow(|s| s.tick) - ef[2];
                                let diff = raw_diff * 24 / crate::net::current_tickrate();
                                if (0..8).contains(&diff) {
                                    let x = scrx;
                                    let y = scry;
                                    let base = ef[3];
                                    let dx = 15;
                                    let sprite =
                                        if (50450..=50454).contains(&base) { 50450 } else { base };

                                    let fade = 1.0 - diff as f32 / 8.0;
                                    hd_add_light(
                                        x as f32,
                                        (y - 10) as f32,
                                        view().x_offset,
                                        155.0,
                                        1.0,
                                        0.48,
                                        0.14,
                                        1.15 * fade,
                                        1.0,
                                    );
                                    if raw_diff == 0 && crate::render_cfg().subtick_alpha < 0.05 {
                                        hd_spawn_particles(
                                            x as f32,
                                            (y - 14) as f32,
                                            view().x_offset,
                                            1.0,
                                            0.55,
                                            0.16,
                                            22,
                                        );
                                        hd_add_distortion(
                                            x as f32,
                                            (y - 10) as f32,
                                            view().x_offset,
                                            145.0,
                                            1.20,
                                            0,
                                        );
                                        hd_trigger_shake(1.4);
                                    }

                                    let dl = dl_next_set(
                                        GME_LAY2,
                                        (sprite + diff).min(sprite + 7),
                                        x,
                                        y - dx,
                                        DDFX_NLIGHT,
                                    );
                                    if dl.is_null() {
                                        crate::log_note!("error in explosion #1");
                                    } else {
                                        (*dl).h = dx;
                                        if !(50450..=50454).contains(&base) {
                                            apply_underwater_tint(&mut (*dl).ddfx, mflags);
                                        } else {
                                            if base == 50451 {
                                                (*dl).ddfx.c1 = irgb(16, 12, 0);
                                            }
                                            let dl2 = dl_next_set(
                                                GME_LAY2,
                                                (sprite + 8 + diff).min(sprite + 15),
                                                x,
                                                y + dx,
                                                DDFX_NLIGHT,
                                            );
                                            if dl2.is_null() {
                                                crate::log_note!("error in explosion #2");
                                            } else {
                                                (*dl2).h = dx;
                                                if base == 50451 {
                                                    (*dl2).ddfx.c1 = irgb(16, 12, 0);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            8 => {
                                // warcry
                                let alpha =
                                    -2.0 * PI * (GUI_RT.with_borrow(|r| r.now) % 1000) as f64
                                        / 1000.0;
                                for k in 0..4 {
                                    let a = alpha + k as f64 * PI / 2.0;
                                    let x = scrx + mxadd + (a.cos() * 15.0) as i32;
                                    let y = scry + myadd + (a.sin() * 15.0 / 2.0) as i32;
                                    let t24 = SYNC.with_borrow(|s| s.tick) * 24
                                        / crate::net::current_tickrate();
                                    let dl = dl_next_set(
                                        GME_LAY,
                                        1020 + ((t24 / 4 + k) % 4),
                                        x,
                                        y,
                                        DDFX_NLIGHT,
                                    );
                                    if dl.is_null() {
                                        crate::log_note!("error in warcry #1");
                                        break;
                                    }
                                    (*dl).h = 40;
                                }
                            }
                            9 => {
                                // bless: [2]=cn, [3]=start, [4]=stop, [5]=strength
                                let rem24 = (ef[4] - SYNC.with_borrow(|s| s.tick)) * 24
                                    / crate::net::current_tickrate();
                                dl_call_bless(GME_LAY, scrx + mxadd, scry + myadd, rem24, ef[5], 1);
                                dl_call_bless(GME_LAY, scrx + mxadd, scry + myadd, rem24, ef[5], 0);
                            }
                            10 => {
                                // heal: [2]=cn, [3]=start
                                let diff = (SYNC.with_borrow(|s| s.tick) - ef[3]) * 24
                                    / crate::net::current_tickrate();
                                if (0..4).contains(&diff) {
                                    let dl = dl_next_set(
                                        GME_LAY,
                                        50114,
                                        scrx + mxadd,
                                        scry + myadd + 1,
                                        DDFX_NLIGHT,
                                    );
                                    if dl.is_null() {
                                        crate::log_note!("error in heal #1");
                                    }
                                }
                            }
                            12 => {
                                // burn
                                let x = scrx + mxadd;
                                let y = scry + myadd - 3;
                                let t24 = SYNC.with_borrow(|s| s.tick) * 24
                                    / crate::net::current_tickrate();
                                let dl = dl_next_set(GME_LAY, 1024 + (t24 % 10), x, y, DDFX_NLIGHT);
                                if dl.is_null() {
                                    crate::log_note!("error in burn #1");
                                } else {
                                    apply_underwater_tint(&mut (*dl).ddfx, mflags);
                                    let y2 = scry + myadd + 3;
                                    let dl2 = dl_next_set(
                                        GME_LAY,
                                        1024 + ((5 + t24) % 10),
                                        x,
                                        y2,
                                        DDFX_NLIGHT,
                                    );
                                    if dl2.is_null() {
                                        crate::log_note!("error in burn #2");
                                    } else {
                                        apply_underwater_tint(&mut (*dl2).ddfx, mflags);
                                    }
                                }
                            }
                            13 => {
                                // mist: [2]=start
                                let diff = (SYNC.with_borrow(|s| s.tick) - ef[2]) * 24
                                    / crate::net::current_tickrate();
                                if (0..24).contains(&diff) {
                                    let dl = dl_next_set(
                                        GME_LAY + 1,
                                        1034 + diff,
                                        scrx,
                                        scry,
                                        DDFX_NLIGHT,
                                    );
                                    if dl.is_null() {
                                        crate::log_note!("error in mist #1");
                                    }
                                }
                            }
                            14 => {
                                // potion: [2]=cn, [3]=start, [4]=stop, [5]=strength
                                let rem24 = (ef[4] - SYNC.with_borrow(|s| s.tick)) * 24
                                    / crate::net::current_tickrate();
                                dl_call_potion(
                                    GME_LAY,
                                    scrx + mxadd,
                                    scry + myadd,
                                    rem24,
                                    ef[5],
                                    1,
                                );
                                dl_call_potion(
                                    GME_LAY,
                                    scrx + mxadd,
                                    scry + myadd,
                                    rem24,
                                    ef[5],
                                    0,
                                );
                            }
                            15 => {
                                // earthrain: [2]=strength
                                let t24 = SYNC.with_borrow(|s| s.tick) * 24
                                    / crate::net::current_tickrate();
                                dl_call_rain2(GME_LAY, scrx, scry, t24, ef[2], 1);
                                dl_call_rain2(GME_LAY, scrx, scry, t24, ef[2], 0);
                            }
                            16 => {
                                // earthmud
                                let mapx = (mn % MAPDX) as i32 + player_state().originx
                                    - (MAPDX as i32) / 2;
                                let mapy = (mn / MAPDX) as i32 + player_state().originy
                                    - (MAPDY as i32) / 2;
                                let dl = dl_next_set(
                                    GME_LAY - 1,
                                    50254 + (mapx % 3) + ((mapy / 3) % 3),
                                    scrx,
                                    scry,
                                    light,
                                );
                                if dl.is_null() {
                                    crate::log_note!("error in mud #1");
                                } else {
                                    map_cells[mn].sink = 12;
                                }
                            }
                            21 => {
                                // pulse: [2]=start
                                let size = (((SYNC.with_borrow(|s| s.tick) - ef[2]) * 24
                                    / crate::net::current_tickrate())
                                    % 6)
                                    * 4
                                    + 10;
                                for n in 0..4 {
                                    dl_call_pulse(
                                        GME_LAY,
                                        scrx,
                                        scry - 3,
                                        n,
                                        size + 1,
                                        irgb(0, 12, 0) as i32,
                                    );
                                    dl_call_pulse(
                                        GME_LAY,
                                        scrx,
                                        scry - 2,
                                        n,
                                        size - 2,
                                        irgb(0, 16, 0) as i32,
                                    );
                                    dl_call_pulse(
                                        GME_LAY,
                                        scrx,
                                        scry - 1,
                                        n,
                                        size - 1,
                                        irgb(0, 20, 0) as i32,
                                    );
                                    dl_call_pulse(
                                        GME_LAY,
                                        scrx,
                                        scry,
                                        n,
                                        size,
                                        irgb(16, 31, 16) as i32,
                                    );
                                }
                            }
                            22 => {
                                // pulseback: [2]=cn, [3]=x, [4]=y
                                let mapx = ef[3] - player_state().originx + DIST;
                                let mapy = ef[4] - player_state().originy + DIST;
                                let mna = mapmn(mapx, mapy);
                                let mut x1 = 0i32;
                                let mut y1 = 0i32;
                                mtos(mapx, mapy, &mut x1, &mut y1);

                                let h1 = if mna >= 0 && map_cells[mna as usize].cn != 0 {
                                    50
                                } else {
                                    20
                                };
                                let x2 = scrx + mxadd;
                                let y2 = scry + myadd;
                                let h2 = 25;
                                if (x1 - x2).abs() + (y1 - y2).abs() <= 200 {
                                    dl_call_pulseback(GME_LAY, x1, y1, h1, x2, y2, h2);
                                }
                            }
                            23 => {
                                // firering: [2]=cn, [3]=start
                                let diff = (SYNC.with_borrow(|s| s.tick) - ef[3]) * 24
                                    / crate::net::current_tickrate();
                                if (0..7).contains(&diff) {
                                    let dl1 = dl_next_set(
                                        GME_LAY,
                                        51601 + diff * 2,
                                        scrx,
                                        scry + 20,
                                        DDFX_NLIGHT,
                                    );
                                    if !dl1.is_null() {
                                        (*dl1).h = 40;
                                        apply_underwater_tint(&mut (*dl1).ddfx, mflags);
                                    }
                                    let dl2 = dl_next_set(
                                        GME_LAY,
                                        51600 + diff * 2,
                                        scrx,
                                        scry,
                                        DDFX_NLIGHT,
                                    );
                                    if !dl2.is_null() {
                                        (*dl2).h = 20;
                                        apply_underwater_tint(&mut (*dl2).ddfx, mflags);
                                    }
                                }
                            }
                            24 => {
                                // bubble: [2]=yoff
                                let yoff = ef[2];
                                if yoff != 0 {
                                    add_bubble(scrx + mxadd, scry + myadd, yoff);
                                } else {
                                    add_bubble(scrx, scry, yoff);
                                }
                            }
                            _ => {}
                        }
                    }
                    e += 1;
                }
            }
        });

        let mut st = DL_STATS.get();
        st.ds_time = crate::util::ticks_ms().wrapping_sub(start) as i32;
        DL_STATS.set(st);
    }
}

pub fn display_game_spells2() {
    unsafe {
        WORLD.with_borrow(|w| {
            let cef = &w.ceffect;
            let uef = &w.ueffect;
            let map_cells = &w.map;

            for nr in 0..MAXEF {
                if uef[nr] == 0 {
                    continue;
                }
                let ef = &cef[nr].words;
                match ef[1] {
                    2 => {
                        // ball: [2]=start, [3]=frx, [4]=fry, [5]=tox, [6]=toy
                        let x = trans_x(ef[3], ef[4], ef[5], ef[6], 128, ef[2]);
                        let y = trans_y(ef[3], ef[4], ef[5], ef[6], 128, ef[2]);
                        let mut mapx = 0i32;
                        let mut mapy = 0i32;
                        stom(x, y, &mut mapx, &mut mapy);
                        let mn = mapmn(mapx, mapy);
                        if mn < 0 || map_cells[mn as usize].rlight == 0 {
                            continue;
                        }
                        if dl_next_set(GME_LAY, 1008, x, y, DDFX_NLIGHT).is_null() {
                            crate::log_note!("error in ball #1");
                            continue;
                        }
                        hd_add_light(
                            x as f32,
                            (y - 16) as f32,
                            view().x_offset,
                            135.0,
                            0.35,
                            0.82,
                            1.0,
                            0.95,
                            1.0,
                        );
                        let dl = dl_next_set(GME_LAY, 1000, x, y, DDFX_NLIGHT);
                        if dl.is_null() {
                            crate::log_note!("error in ball #2");
                            continue;
                        }
                        (*dl).h = 20;
                    }
                    4 => {
                        // fireball: [2]=start, [3]=frx, [4]=fry, [5]=tox, [6]=toy
                        let x = trans_x(ef[3], ef[4], ef[5], ef[6], 1024, ef[2]);
                        let y = trans_y(ef[3], ef[4], ef[5], ef[6], 1024, ef[2]);
                        let mut mapx = 0i32;
                        let mut mapy = 0i32;
                        stom(x, y, &mut mapx, &mut mapy);
                        let mn = mapmn(mapx, mapy);
                        if mn < 0 || map_cells[mn as usize].rlight == 0 {
                            continue;
                        }
                        let mflags = map_cells[mn as usize].flags;
                        let dl = dl_next_set(GME_LAY, 1007, x, y, DDFX_NLIGHT);
                        if dl.is_null() {
                            crate::log_note!("error in fireball #1");
                            continue;
                        }
                        apply_underwater_tint(&mut (*dl).ddfx, mflags);
                        hd_add_light(
                            x as f32,
                            (y - 12) as f32,
                            view().x_offset,
                            130.0,
                            1.0,
                            0.42,
                            0.10,
                            0.90,
                            1.0,
                        );
                        hd_add_distortion(
                            x as f32,
                            (y - 16) as f32,
                            view().x_offset,
                            48.0,
                            1.15,
                            1,
                        );
                        if crate::render_cfg().subtick_alpha < 0.08 {
                            hd_spawn_particles(
                                x as f32,
                                (y - 18) as f32,
                                view().x_offset,
                                1.0,
                                0.50,
                                0.12,
                                2,
                            );
                        }
                        let dl2 = dl_next_set(GME_LAY, 1001, x, y, DDFX_NLIGHT);
                        if dl2.is_null() {
                            crate::log_note!("error in fireball #2");
                            continue;
                        }
                        apply_underwater_tint(&mut (*dl2).ddfx, mflags);
                        (*dl2).h = 20;
                    }
                    17 => {
                        // edemonball: [2]=start, [3]=base, [4]=frx, [5]=fry, [6]=tox, [7]=toy
                        let x = trans_x(ef[4], ef[5], ef[6], ef[7], 256, ef[2]);
                        let y = trans_y(ef[4], ef[5], ef[6], ef[7], 256, ef[2]);
                        let mut mapx = 0i32;
                        let mut mapy = 0i32;
                        stom(x, y, &mut mapx, &mut mapy);
                        let mn = mapmn(mapx, mapy);
                        if mn < 0 || map_cells[mn as usize].rlight == 0 {
                            continue;
                        }
                        if dl_next_set(GME_LAY, 50281, x, y, DDFX_NLIGHT).is_null() {
                            crate::log_note!("error in edemonball #1");
                            continue;
                        }
                        hd_add_light(
                            x as f32,
                            (y - 10) as f32,
                            view().x_offset,
                            120.0,
                            0.85,
                            0.25,
                            0.95,
                            0.85,
                            0.8,
                        );
                        let dl2 = dl_next_set(GME_LAY, 50264, x, y, DDFX_NLIGHT);
                        if dl2.is_null() {
                            crate::log_note!("error in edemonball #2");
                            continue;
                        }
                        (*dl2).h = 10;
                        if ef[3] == 1 {
                            (*dl2).ddfx.c1 = irgb(16, 12, 0);
                        }
                    }
                    _ => {}
                }
            }
        });
    }
}

pub fn display_game_map() {
    unsafe {
        let start = crate::util::ticks_ms();
        let (qptr, mq) = quick_grid_raw();
        WORLD.with_borrow(|w| {
            let cells = &w.map;
            let main_cells = &w.map;
            let players = &w.player;
            let cef = &w.ceffect;
            let uef = &w.ueffect;
            let is_main_map = true;
            let center_mn = mapmn((MAPDX as i32) / 2, (MAPDY as i32) / 2);

            if !qptr.is_null() {
                let qslice = std::slice::from_raw_parts(qptr, mq);
                let ms = MAP_SCROLL.get();
                for q in qslice {
                    let mn = q.mn[4];
                    let cell = &cells[mn as usize];
                    let scrx = ms.mapaddx + q.cx;
                    let scry = ms.mapaddy + q.cy;
                    let mut light = cell.rlight as i32;

                    if light == 0 {
                        continue;
                    }
                    if (cell.ex_flags & EXF_BRIGHT) != 0 {
                        light = DDFX_BRIGHT;
                    }

                    // Ground 1
                    if cell.rg.sprite != 0 {
                        let dl = dl_next_set(
                            get_lay_sprite(cell.gsprite as i32, GND_LAY),
                            cell.rg.sprite as i32,
                            scrx,
                            scry - 10,
                            light,
                        );
                        if dl.is_null() {
                            crate::log_note!("error in game #1");
                            continue;
                        }
                        if (gui_cfg().lightquality & 2) != 0 {
                            apply_neighbor_lights(&mut (*dl).ddfx, &q.mn, cells, light);
                        }
                        apply_complex_sprite(&mut (*dl).ddfx, &cell.rg);
                        (*dl).h = -10;
                        apply_env_tint(&mut (*dl).ddfx, cell.flags);
                        let mut st = DL_STATS.get();
                        st.gsprite_cnt += 1;
                        DL_STATS.set(st);
                    }

                    // Ground 2
                    if cell.rg2.sprite != 0 {
                        let dl = dl_next_set(
                            get_lay_sprite(cell.gsprite2 as i32, GND2_LAY),
                            cell.rg2.sprite as i32,
                            scrx,
                            scry,
                            light,
                        );
                        if dl.is_null() {
                            crate::log_note!("error in game #2");
                            continue;
                        }
                        if (gui_cfg().lightquality & 2) != 0 {
                            apply_neighbor_lights(&mut (*dl).ddfx, &q.mn, cells, light);
                        }
                        apply_complex_sprite(&mut (*dl).ddfx, &cell.rg2);
                        apply_env_tint(&mut (*dl).ddfx, cell.flags);
                        let mut st = DL_STATS.get();
                        st.g2sprite_cnt += 1;
                        DL_STATS.set(st);
                    }

                    if (cell.mmf & MMF_STRAIGHT_T) != 0 {
                        dl_next_set(GNDSTR_LAY, 50, scrx, scry, DDFX_NLIGHT);
                    }
                    if (cell.mmf & MMF_STRAIGHT_B) != 0 {
                        dl_next_set(GNDSTR_LAY, 51, scrx, scry, DDFX_NLIGHT);
                    }
                    if (cell.mmf & MMF_STRAIGHT_L) != 0 {
                        dl_next_set(GNDSTR_LAY, 52, scrx, scry, DDFX_NLIGHT);
                    }
                    if (cell.mmf & MMF_STRAIGHT_R) != 0 {
                        dl_next_set(GNDSTR_LAY, 53, scrx, scry, DDFX_NLIGHT);
                    }

                    let mut heightadd = 0i32;

                    // Foreground 1
                    if cell.rf.sprite != 0 {
                        let dl = if (gui_cfg().lightquality & 1) != 0 {
                            let d = dl_next_set(
                                get_lay_sprite(cell.fsprite as i32, GME_LAY),
                                cell.rf.sprite as i32,
                                scrx,
                                scry - 9,
                                light,
                            );
                            if d.is_null() {
                                crate::log_note!("error in game #3");
                                continue;
                            }
                            (*d).h = -9;
                            apply_neighbor_lights(&mut (*d).ddfx, &q.mn, cells, light);
                            d
                        } else {
                            let d =
                                dl_next_set(GME_LAY, cell.rf.sprite as i32, scrx, scry - 9, light);
                            if d.is_null() {
                                crate::log_note!("error in game #4");
                                continue;
                            }
                            (*d).h = -9;
                            d
                        };
                        if cell.fsprite == 16216 || cell.fsprite == 16217 {
                            (*dl).h += 15;
                        }
                        if cell.fsprite == 16220 || cell.fsprite == 16221 {
                            (*dl).h += 15;
                        }
                        if cell.fsprite == 16222 || cell.fsprite == 16223 {
                            (*dl).h += 15;
                        }
                        apply_complex_sprite(&mut (*dl).ddfx, &cell.rf);
                        apply_env_tint(&mut (*dl).ddfx, cell.flags);
                        let mut xoff = 0i32;
                        let mut yoff = 0i32;
                        if get_offset_sprite(cell.fsprite as i32, &mut xoff, &mut yoff) != 0 {
                            (*dl).x += xoff;
                            (*dl).y += yoff;
                        }
                        let mut st = DL_STATS.get();
                        st.fsprite_cnt += 1;
                        DL_STATS.set(st);
                        heightadd = 2;
                    }

                    // Foreground 2
                    if cell.rf2.sprite != 0 {
                        let dl = if (gui_cfg().lightquality & 1) != 0 {
                            let d = dl_next_set(
                                get_lay_sprite(cell.fsprite2 as i32, GME_LAY),
                                cell.rf2.sprite as i32,
                                scrx,
                                scry + 1,
                                light,
                            );
                            if d.is_null() {
                                crate::log_note!("error in game #5");
                                continue;
                            }
                            (*d).h = 1;
                            apply_neighbor_lights(&mut (*d).ddfx, &q.mn, cells, light);
                            d
                        } else {
                            let d =
                                dl_next_set(GME_LAY, cell.rf2.sprite as i32, scrx, scry + 1, light);
                            if d.is_null() {
                                crate::log_note!("error in game #6");
                                continue;
                            }
                            (*d).h = 1;
                            d
                        };
                        (*dl).y += 1;
                        (*dl).h += 1 + heightadd;
                        apply_complex_sprite(&mut (*dl).ddfx, &cell.rf2);
                        apply_env_tint(&mut (*dl).ddfx, cell.flags);
                        let mut xoff = 0i32;
                        let mut yoff = 0i32;
                        if get_offset_sprite(cell.fsprite2 as i32, &mut xoff, &mut yoff) != 0 {
                            (*dl).x += xoff;
                            (*dl).y += yoff;
                        }
                        let mut st = DL_STATS.get();
                        st.f2sprite_cnt += 1;
                        DL_STATS.set(st);
                    }

                    // Items
                    if cell.isprite != 0 {
                        let mx = mn % (MAPDX as i32);
                        let my = mn / (MAPDX as i32);
                        let it_wx = player_state().originx - (MAPDX as i32) / 2 + mx;
                        let it_wy = player_state().originy - (MAPDY as i32) / 2 + my;
                        let it_dx = mx - (MAPDX as i32) / 2;
                        let it_dy = my - (MAPDY as i32) / 2;
                        let it_dist2 = it_dx * it_dx + it_dy * it_dy;
                        let tl = TARGET_LOCK.get();
                        let it_locked =
                            is_main_map && tl.kind == 2 && it_wx == tl.wx && it_wy == tl.wy;
                        let it_kind = if (cell.flags & CMF_TAKE) != 0 {
                            1
                        } else if (cell.flags & CMF_USE) != 0 {
                            4
                        } else {
                            0
                        };

                        let is_ground_loot = it_kind == 1 && cell.rlight > 0;
                        let item_light = if sel().itmsel == mn || it_locked {
                            DDFX_BRIGHT
                        } else if is_ground_loot {
                            // Keep takeable ground loot crisp and readable even on dark dungeon floors
                            light.min(2)
                        } else {
                            light
                        };

                        let dl = dl_next_set(
                            get_lay_sprite(cell.isprite as i32, GME_LAY),
                            cell.ri.sprite as i32,
                            scrx,
                            scry - 8,
                            item_light,
                        );
                        if dl.is_null() {
                            crate::log_note!(
                                "error in game #8 ({},{})",
                                cell.ri.sprite,
                                cell.isprite
                            );
                            continue;
                        }
                        if sel().itmsel == mn
                            || it_locked
                            || is_ground_loot
                            || (crate::render_cfg().highlight_all != 0
                                && it_kind != 0
                                && cell.rlight > 0)
                        {
                            (*dl).highlight = if it_kind != 0 { it_kind as u8 } else { 1 };
                        }
                        if is_main_map && is_ground_loot && it_dist2 <= 196 {
                            // Subtle warm-gold floor shimmer so dropped items never vanish into dark tiles.
                            hd_add_light(
                                scrx as f32,
                                (scry - 10) as f32,
                                view().x_offset,
                                48.0,
                                1.0,
                                0.84,
                                0.36,
                                0.42,
                                0.0,
                            );
                        }
                        // Show clean ground-loot tags automatically for nearby CMF_TAKE drops (<= 9 tiles)
                        // and up to 14 tiles when holding Alt; keep usable chests/props quiet unless
                        // hovered or Tab-locked.
                        if is_main_map
                            && it_kind != 0
                            && (sel().itmsel == mn
                                || it_locked
                                || (is_ground_loot
                                    && (it_dist2 <= 81
                                        || (crate::render_cfg().highlight_all != 0
                                            && it_dist2 <= 196))))
                        {
                            let ilbl = if it_kind == 1 {
                                match cell.isprite {
                                    100..=110 | 700 | 10282..=10284 => c"Gold".as_ptr(),
                                    51086 => c"Orb".as_ptr(),
                                    51053 => c"Gold Ore".as_ptr(),
                                    51054 => c"Silver Ore".as_ptr(),
                                    10290..=10305 | 56006 => c"Potion".as_ptr(),
                                    53007..=53024 => c"Chip".as_ptr(),
                                    _ => c"Loot".as_ptr(),
                                }
                            } else {
                                c"Interact".as_ptr()
                            };
                            hd_draw_world_label(
                                scrx as f32,
                                (scry - 24) as f32,
                                ilbl,
                                if it_locked { 5 } else { it_kind },
                                view().x_offset,
                                view().y_offset,
                            );
                        }
                        if (gui_cfg().lightquality & 1) != 0 && !is_ground_loot {
                            apply_neighbor_lights(&mut (*dl).ddfx, &q.mn, cells, item_light);
                        }
                        (*dl).h += heightadd - 8;
                        apply_complex_sprite(&mut (*dl).ddfx, &cell.ri);
                        apply_env_tint(&mut (*dl).ddfx, cell.flags);

                        // Slain enemy corpses (`100_000 + npc_sprite * 1000 + 328..=367`):
                        // render the real 3D character/mob `.glb` frozen at the final fallen
                        // frame of its `Death` clip (action 50) instead of a 2D corpse sprite!
                        // Keep `layer = GME_LAY` so walls/trees/props BEHIND the corpse never
                        // overdraw and hide it, while `y = scry - 2` ensures living units on
                        // the same tile still stand cleanly on top of the fallen body.
                        let mut is_3d_corpse = false;
                        if cell.isprite >= 100_000 {
                            let rel = (cell.isprite - 100_000) % 1000;
                            if (328..=367).contains(&rel) {
                                let raw_cspr = ((cell.isprite - 100_000) / 1000) as i32;
                                let mut c_out = crate::sprite::CharSpriteOut::default();
                                let base_nr =
                                    crate::sprite::trans_charno(raw_cspr, Some(&mut c_out));
                                if base_nr > 0 {
                                    let quad = ((rel - 328) / 8).min(3) as u8;
                                    let entity_id = 0x4000_0000
                                        | (((it_wx as u32) & 0x7FFF) << 15)
                                        | ((it_wy as u32) & 0x7FFF);
                                    (*dl).layer = GME_LAY;
                                    (*dl).y = scry - 2;
                                    (*dl).h = 2;
                                    (*dl).hd_char = crate::char_sheet::CharHdDraw {
                                        raw_cspr,
                                        archetype: base_nr,
                                        entity_id,
                                        dir: quad * 2,
                                        action: 50,
                                        step: 100,
                                        duration: 100,
                                        seed: (entity_id & 0xFFFF) as u16,
                                        c1: c_out.c1 as u16,
                                        c2: c_out.c2 as u16,
                                        c3: c_out.c3 as u16,
                                        rhand_equip: 0,
                                        lhand_equip: 0,
                                        health: 0,
                                    };
                                    is_3d_corpse = true;
                                }
                            }
                        }

                        if !is_3d_corpse {
                            let csink = cell.sink as i32;
                            if (cell.flags & CMF_TAKE) != 0 {
                                (*dl).ddfx.sink = csink.min(12) as i8;
                                let dy = (csink / 2).min(6);
                                (*dl).y += dy;
                                (*dl).h -= dy;
                            } else if (cell.flags & CMF_USE) != 0 {
                                (*dl).ddfx.sink = csink.min(20) as i8;
                                let dy = (csink / 2).min(10);
                                (*dl).y += dy;
                                (*dl).h -= dy;
                            }

                            let mut xoff = 0i32;
                            let mut yoff = 0i32;
                            if get_offset_sprite(cell.isprite as i32, &mut xoff, &mut yoff) != 0 {
                                (*dl).x += xoff;
                                (*dl).y += yoff;
                            }
                        }
                        let mut st = DL_STATS.get();
                        st.isprite_cnt += 1;
                        DL_STATS.set(st);
                    }

                    // Characters
                    if cell.csprite != 0 {
                        let is_self = mn == center_mn;
                        let is_fr = if is_self { 1 } else { hd_is_friendly_char(mn) };
                        let mcn = main_cells[mn as usize].cn;
                        let tl = TARGET_LOCK.get();
                        let ch_locked =
                            is_main_map && !is_self && tl.kind == 1 && mcn != 0 && mcn == tl.cn;
                        let cx = scrx + cell.xadd as i32;
                        let cy = scry + cell.yadd as i32;

                        dl_call_shadow(GND_LAY + 8, cx, cy + 2, 13, 6, 38);
                        let (sub_x, sub_y) = crate::sprite::cell_subpixel_err(cell);
                        if ch_locked {
                            let pulse =
                                0.65 + 0.35 * (crate::util::ticks_ms() as f64 * 0.008).sin() as f32;
                            let (r, g, b) =
                                if is_fr != 0 { (0.30, 0.85, 1.0) } else { (1.0, 0.78, 0.22) };
                            hd_draw_magic_ring(
                                cx as f32 + sub_x,
                                (cy + 1) as f32 + sub_y,
                                15.0 + pulse * 3.0,
                                r,
                                g,
                                b,
                                0.72 * pulse,
                                view().x_offset,
                                view().y_offset,
                                dd_cfg().clipsx,
                                dd_cfg().clipsy,
                                dd_cfg().clipex,
                                dd_cfg().clipey,
                            );
                        }
                        let dl = dl_next_set(
                            GME_LAY,
                            cell.rc.sprite as i32,
                            cx,
                            cy,
                            if sel().chrsel == mn || ch_locked { DDFX_BRIGHT } else { light },
                        );
                        if dl.is_null() {
                            crate::log_note!("error in game #9");
                            continue;
                        }
                        (*dl).sub_x = sub_x;
                        (*dl).sub_y = sub_y;
                        if sel().chrsel == mn
                            || ch_locked
                            || (!is_self
                                && crate::render_cfg().highlight_all != 0
                                && cell.rlight >= 4)
                        {
                            (*dl).highlight = if is_fr != 0 { 3 } else { 2 };
                        }
                        let sink = get_sink(mn, cells.as_ptr() as *mut CMap);
                        (*dl).ddfx.sink = sink as i8;
                        (*dl).y += sink / 2;
                        (*dl).h = -sink / 2;
                        apply_complex_sprite(&mut (*dl).ddfx, &cell.rc);

                        let raw_cspr = if gui_cfg().playersprite_override != 0 && is_self {
                            gui_cfg().playersprite_override
                        } else {
                            cell.csprite as i32
                        };
                        let base_nr = crate::sprite::trans_charno(raw_cspr, None);
                        let (mut rhand_equip, mut lhand_equip) = if (mcn as usize) < 2048 {
                            WORLD.with_borrow(|w| {
                                let p = &w.player[mcn as usize];
                                (p.rhand_equip, p.lhand_equip)
                            })
                        } else {
                            (0, 0)
                        };
                        if is_self && rhand_equip == 0 && lhand_equip == 0 {
                            let (l_spr, r_spr) = WORLD.with_borrow(|w| (w.item[8], w.item[9]));
                            rhand_equip =
                                astonia_proto::classify_hand_equip(0, r_spr as u32, false);
                            lhand_equip = astonia_proto::classify_hand_equip(0, l_spr as u32, true);
                        }
                        (*dl).hd_char = crate::char_sheet::CharHdDraw {
                            raw_cspr,
                            archetype: base_nr,
                            entity_id: if mcn != 0 { mcn } else { 0x8000_0000 | (mn as u32) },
                            dir: (cell.dir as i32 - 1).clamp(0, 7) as u8,
                            action: cell.action,
                            step: cell.step as u16,
                            duration: cell.duration as u16,
                            // Stable per-entity phase seed independent of viewport cell index `mn`
                            // so walking/scrolling never jerks idle animations!
                            seed: if mcn != 0 {
                                mcn.wrapping_mul(2654435761 >> 16) as u16
                            } else {
                                0
                            },
                            c1: cell.rc.c1,
                            c2: cell.rc.c2,
                            c3: cell.rc.c3,
                            rhand_equip,
                            lhand_equip,
                            health: cell.health,
                        };

                        if is_self {
                            let mut tl = TARGET_LOCK.get();
                            tl.player_frozen = 0;
                            TARGET_LOCK.set(tl);

                            // Equipped/carried light source (lit torch or V_LIGHT gear): emit warm
                            // flickering dynamic HDR point light around the character without
                            // stamping a disembodied torch sprite next to the body.
                            let (lhand_spr, player_light_val) =
                                WORLD.with_borrow(|w| (w.item[8], w.value[0][9]));
                            let torch_light = match lhand_spr {
                                50022 => Some((1.0f32, 0.66f32, 0.26f32)),
                                59798 => Some((0.34f32, 0.96f32, 0.44f32)),
                                59800 => Some((0.38f32, 0.72f32, 1.0f32)),
                                _ if player_light_val >= 50 => Some((1.0f32, 0.68f32, 0.30f32)),
                                _ => None,
                            };
                            if let Some((tr, tg, tb)) = torch_light {
                                hd_add_light(
                                    cx as f32 + sub_x,
                                    cy as f32 + sub_y - 24.0,
                                    view().x_offset,
                                    215.0,
                                    tr,
                                    tg,
                                    tb,
                                    0.96,
                                    0.95,
                                );
                            }
                        }
                        for nr in 0..MAXEF {
                            if uef[nr] == 0 {
                                continue;
                            }
                            let ef = &cef[nr].words;
                            if (ef[2] as u32) == mcn && ef[1] == 11 {
                                // freeze: [2]=cn, [3]=start, [4]=stop
                                let cur_tick = SYNC.with_borrow(|s| s.tick);
                                if cur_tick < ef[3] || cur_tick >= ef[4] {
                                    continue;
                                }
                                let diff_s = cur_tick - ef[3];
                                let diff_e = ef[4] - cur_tick;
                                let ramp = if diff_s < DDFX_MAX_FREEZE * 4 {
                                    diff_s / 4
                                } else if diff_e < DDFX_MAX_FREEZE * 4 {
                                    diff_e / 4
                                } else {
                                    DDFX_MAX_FREEZE - 1
                                };
                                (*dl).ddfx.freeze = ramp.clamp(0, DDFX_MAX_FREEZE - 1) as i8;
                                if is_self && (*dl).ddfx.freeze > 0 {
                                    let mut tl = TARGET_LOCK.get();
                                    tl.player_frozen = 1;
                                    TARGET_LOCK.set(tl);
                                }
                            }
                            if (ef[2] as u32) == mcn && ef[1] == 18 {
                                // curse: [2]=cn, [3]=start, [4]=stop, [5]=strength
                                (*dl).ddfx.sat =
                                    ((*dl).ddfx.sat as i32 + (ef[5] / 4) + 5).min(20) as i8;
                                (*dl).ddfx.clight =
                                    ((*dl).ddfx.clight as i32 + ef[5] * 2 + 40).min(120) as i8;
                                (*dl).ddfx.cr =
                                    ((*dl).ddfx.cr as i32 + ef[5] * 2 + 40).min(120) as i8;
                                (*dl).ddfx.cg =
                                    ((*dl).ddfx.cg as i32 - ef[5] * 2 - 40).max(-120) as i8;
                                (*dl).ddfx.cb =
                                    ((*dl).ddfx.cb as i32 - ef[5] * 2 - 40).max(-120) as i8;
                            }
                        }

                        if cell.gsprite == 51066 {
                            (*dl).ddfx.sat = 20;
                            (*dl).ddfx.cr = 80;
                            (*dl).ddfx.clight = -80;
                            (*dl).ddfx.shine = 50;
                            let l =
                                if sel().chrsel == mn { DDFX_BRIGHT } else { DDFX_NLIGHT } as i8;
                            (*dl).ddfx.ml = l;
                            (*dl).ddfx.ll = l;
                            (*dl).ddfx.rl = l;
                            (*dl).ddfx.ul = l;
                            (*dl).ddfx.dl = l;
                        } else if cell.gsprite == 51067 {
                            (*dl).ddfx.sat = 20;
                            (*dl).ddfx.cb = 80;
                            (*dl).ddfx.clight = -80;
                            (*dl).ddfx.shine = 50;
                            let l =
                                if sel().chrsel == mn { DDFX_BRIGHT } else { DDFX_NLIGHT } as i8;
                            (*dl).ddfx.ml = l;
                            (*dl).ddfx.ll = l;
                            (*dl).ddfx.rl = l;
                            (*dl).ddfx.ul = l;
                            (*dl).ddfx.dl = l;
                        } else {
                            apply_env_tint(&mut (*dl).ddfx, cell.flags);
                        }

                        if gui_cfg().nocut != 0 {
                            dl_autogrid();
                        }
                        let mut st = DL_STATS.get();
                        st.csprite_cnt += 1;
                        DL_STATS.set(st);
                    }
                }
            }

            show_bubbles();
            let mut st = DL_STATS.get();
            st.dg_time += crate::util::ticks_ms().wrapping_sub(start) as i32;
            DL_STATS.set(st);

            if is_main_map {
                if sel().mapsel != -1 {
                    let mn = sel().mapsel;
                    let (mapx, mapy) = (mn % (MAPDX as i32), mn / (MAPDX as i32));
                    let mut scrx = 0i32;
                    let mut scry = 0i32;
                    mtos(mapx, mapy, &mut scrx, &mut scry);
                    let sprite = if cells[mn as usize].rlight == 0
                        || (cells[mn as usize].mmf & MMF_SIGHTBLOCK) != 0
                    {
                        SPR_FFIELD
                    } else {
                        SPR_FIELD
                    };
                    if dl_next_set(GNDSEL_LAY, sprite, scrx, scry, DDFX_NLIGHT).is_null() {
                        crate::log_note!("error in game #10");
                    }
                    dl_autogrid();
                }

                dl_play();
                display_game_act();

                // Top-Center Target Frame (Tab-locked takes priority over hover)
                let mut tf_set = false;
                let tl = TARGET_LOCK.get();
                if tl.kind == 1 && tl.cn > 0 {
                    let mut found_mn: Option<usize> = None;
                    for (k, c) in main_cells.iter().enumerate() {
                        if c.csprite != 0 && c.cn == tl.cn && (c.flags & CMF_VISIBLE) != 0 {
                            found_mn = Some(k);
                            break;
                        }
                    }
                    if let Some(k) = found_mn {
                        let cn = main_cells[k].cn as usize;
                        let fr = hd_is_friendly_char(k as i32);
                        let nm = if cn < MAXCHARS && players[cn].name[0] != 0 {
                            players[cn].name.as_ptr() as *const c_char
                        } else if fr != 0 {
                            c"NPC".as_ptr()
                        } else {
                            c"Enemy".as_ptr()
                        };
                        let lv = if cn < MAXCHARS { players[cn].level as i32 } else { 0 };
                        hd_set_target_frame(
                            1,
                            nm,
                            lv,
                            main_cells[k].health as f32 / 100.0,
                            main_cells[k].shield as f32 / 100.0,
                            if fr != 0 { 3 } else { 2 },
                            1,
                        );
                        tf_set = true;
                    } else {
                        let mut tl = TARGET_LOCK.get();
                        tl.kind = 0;
                        tl.cn = 0;
                        TARGET_LOCK.set(tl);
                    }
                } else if tl.kind == 2 {
                    let lx = tl.wx - (player_state().originx - (MAPDX as i32) / 2);
                    let ly = tl.wy - (player_state().originy - (MAPDY as i32) / 2);
                    if lx >= 0 && lx < (MAPDX as i32) && ly >= 0 && ly < (MAPDY as i32) {
                        let k = (lx + ly * (MAPDX as i32)) as usize;
                        if main_cells[k].isprite != 0
                            && (main_cells[k].flags & (CMF_TAKE | CMF_USE)) != 0
                            && (main_cells[k].flags & CMF_VISIBLE) != 0
                        {
                            let is_take = (main_cells[k].flags & CMF_TAKE) != 0;
                            hd_set_target_frame(
                                1,
                                if is_take {
                                    c"Ground Loot".as_ptr()
                                } else {
                                    c"Interactable".as_ptr()
                                },
                                0,
                                1.0,
                                0.0,
                                if is_take { 1 } else { 4 },
                                1,
                            );
                            tf_set = true;
                        } else {
                            let mut tl = TARGET_LOCK.get();
                            tl.kind = 0;
                            TARGET_LOCK.set(tl);
                        }
                    } else {
                        let mut tl = TARGET_LOCK.get();
                        tl.kind = 0;
                        TARGET_LOCK.set(tl);
                    }
                }
                if !tf_set
                    && sel().chrsel >= 0
                    && (sel().chrsel as usize) < MAP_CELLS
                    && sel().chrsel != center_mn
                    && main_cells[sel().chrsel as usize].csprite != 0
                    && main_cells[sel().chrsel as usize].cn != 0
                {
                    let k = sel().chrsel as usize;
                    let cn = main_cells[k].cn as usize;
                    let fr = hd_is_friendly_char(sel().chrsel);
                    let nm = if cn < MAXCHARS && players[cn].name[0] != 0 {
                        players[cn].name.as_ptr() as *const c_char
                    } else if fr != 0 {
                        c"NPC".as_ptr()
                    } else {
                        c"Enemy".as_ptr()
                    };
                    let lv = if cn < MAXCHARS { players[cn].level as i32 } else { 0 };
                    hd_set_target_frame(
                        1,
                        nm,
                        lv,
                        main_cells[k].health as f32 / 100.0,
                        main_cells[k].shield as f32 / 100.0,
                        if fr != 0 { 3 } else { 2 },
                        0,
                    );
                    tf_set = true;
                }
                if !tf_set
                    && sel().itmsel >= 0
                    && (sel().itmsel as usize) < MAP_CELLS
                    && main_cells[sel().itmsel as usize].isprite != 0
                    && (main_cells[sel().itmsel as usize].flags & (CMF_TAKE | CMF_USE)) != 0
                {
                    let is_take = (main_cells[sel().itmsel as usize].flags & CMF_TAKE) != 0;
                    hd_set_target_frame(
                        1,
                        if is_take {
                            c"Ground Item (Click / E to Take)".as_ptr()
                        } else {
                            c"Usable Object (Click / E to Use)".as_ptr()
                        },
                        0,
                        1.0,
                        0.0,
                        if is_take { 1 } else { 4 },
                        0,
                    );
                    tf_set = true;
                }
                if !tf_set {
                    hd_set_target_frame(0, c"".as_ptr(), 0, 0.0, 0.0, 0, 0);
                }
            }
        });
    }
}
