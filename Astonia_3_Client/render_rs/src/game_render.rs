//! Spell effects and main isometric map drawlist submission.
//! Direct ABI-compatible port of `display_game_spells`, `display_game_spells2`,
//! and `display_game_map` from `Astonia_3_Client/moac/game.c`.

use std::f64::consts::PI;
use std::ffi::c_char;

use crate::game_dl::{
    csprite_cnt, dg_time, dl_autogrid, dl_call_bless, dl_call_potion, dl_call_pulse,
    dl_call_pulseback, dl_call_rain2, dl_call_shadow, dl_call_strike, dl_next_set, dl_play,
    ds_time, f2sprite_cnt, fsprite_cnt, g2sprite_cnt, gsprite_cnt, hd_lock_cn, hd_lock_type,
    hd_lock_wx, hd_lock_wy, hd_player_frozen, isprite_cnt, maxquick, quick,
};
use crate::game_map::{get_sink, hd_is_friendly_char};
use crate::game_ui::{add_bubble, display_game_act, show_bubbles, trans_x, trans_y, CDdfx};
use crate::protocol::is_char_ceffect;
use crate::sprite::{get_lay_sprite, get_offset_sprite};
use crate::sv_effects::{find_ceffect, CCeffectSlot, CPlayer};
use crate::sv_map::{CComplexSprite, CMap};

const DIST: i32 = 36;
const MAPDX: usize = (DIST as usize) * 2 + 1;
const MAPDY: usize = (DIST as usize) * 2 + 1;
const MAP_CELLS: usize = MAPDX * MAPDY;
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
const PAC_MOVE: i32 = 1;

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
fn apply_neighbor_lights(
    ddfx: &mut CDdfx,
    q_mn: &[i32; 9],
    cells: &[CMap],
    default_light: i32,
) {
    let pick = |slot: usize| -> i8 {
        let mna = q_mn[slot];
        if mna != 0 && cells[mna as usize].rlight != 0 {
            cells[mna as usize].rlight as i8
        } else {
            default_light as i8
        }
    };
    ddfx.ll = pick(3);
    ddfx.rl = pick(5);
    ddfx.ul = pick(1);
    ddfx.dl = pick(7);
}

extern "C" {
    static mut map: [CMap; MAP_CELLS];
    static player: [CPlayer; MAXCHARS];
    static ceffect: [CCeffectSlot; MAXEF];
    static ueffect: [u8; MAXEF];

    static originx: i32;
    static originy: i32;
    static mapaddx: i32;
    static mapaddy: i32;
    static tick: i32;
    static now: u32;
    static act: i32;
    static mapsel: i32;
    static itmsel: i32;
    static chrsel: i32;
    static lightquality: i32;
    static nocut: i32;

    static x_offset: i32;
    static y_offset: i32;
    static clipsx: i32;
    static clipsy: i32;
    static clipex: i32;
    static clipey: i32;

    static editor: i32;
    static emapdx: i32;
    static emapdy: i32;

    fn GetTickCount() -> u32;
    fn mtos(mapx: i32, mapy: i32, scrx: *mut i32, scry: *mut i32);
    fn stom(scrx: i32, scry: i32, mapx: *mut i32, mapy: *mut i32);

    fn hd_add_light(
        sx: f32,
        sy: f32,
        x_off: i32,
        radius: f32,
        r: f32,
        g: f32,
        b: f32,
        intensity: f32,
        flicker: f32,
    );
    fn hd_add_distortion(sx: f32, sy: f32, x_off: i32, radius: f32, strength: f32, kind: i32);
    fn hd_spawn_particles(
        sx: f32,
        sy: f32,
        x_off: i32,
        r: f32,
        g: f32,
        b: f32,
        count: i32,
    );
    fn hd_trigger_shake(amount: f32);
    fn hd_draw_world_label(
        sx: f32,
        sy: f32,
        text: *const c_char,
        kind: i32,
        x_off: i32,
        y_off: i32,
    );
    fn hd_draw_magic_ring(
        cx: f32,
        cy: f32,
        radius: f32,
        r: f32,
        g: f32,
        b: f32,
        alpha: f32,
        x_off: i32,
        y_off: i32,
        csx: i32,
        csy: i32,
        cex: i32,
        cey: i32,
    );
    fn hd_set_target_frame(
        active: i32,
        name: *const c_char,
        level: i32,
        hp_pct: f32,
        sh_pct: f32,
        kind: i32,
        locked: i32,
    );
}

#[no_mangle]
pub extern "C" fn display_game_spells() {
    unsafe {
        let start = GetTickCount();
        let qptr = quick;
        let mq = maxquick.max(0) as usize;
        if qptr.is_null() {
            ds_time = GetTickCount().wrapping_sub(start) as i32;
            return;
        }
        let qslice = std::slice::from_raw_parts(qptr, mq);
        let map_cells = &mut *(&raw mut map);
        let cef = &*(&raw const ceffect);
        let uef = &*(&raw const ueffect);

        for q in qslice {
            let mn = q.mn[4] as usize;
            let scrx = mapaddx + q.cx;
            let scry = mapaddy + q.cy;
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
                        nr = find_ceffect(fn_nr);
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
                            let diff = tick - ef[3];
                            if diff < 3 {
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
                                        x_offset,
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
                            let ang = 2.0 * PI * (now % 1000) as f64 / 1000.0;
                            let x = scrx + mxadd + (ang.cos() * 16.0) as i32;
                            let y = scry + myadd + (ang.sin() * 8.0) as i32;
                            let dl = dl_next_set(GME_LAY, 1006, x, y, DDFX_NLIGHT);
                            if dl.is_null() {
                                crate::log_note!("error in flash #1");
                            } else {
                                hd_add_light(
                                    x as f32,
                                    (y - 24) as f32,
                                    x_offset,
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
                            let mapx = ef[3] - originx + DIST;
                            let mapy = ef[4] - originy + DIST;
                            let mna = mapmn(mapx, mapy);
                            let mut x1 = 0i32;
                            let mut y1 = 0i32;
                            mtos(mapx, mapy, &mut x1, &mut y1);

                            let h1 = if mna >= 0 && map_cells[mna as usize].cn != 0 {
                                let ang = 2.0 * PI * (now % 1000) as f64 / 1000.0;
                                x1 = x1 + map_cells[mna as usize].xadd as i32 + (ang.cos() * 16.0) as i32;
                                y1 = y1 + map_cells[mna as usize].yadd as i32 + (ang.sin() * 8.0) as i32;
                                50
                            } else {
                                20
                            };

                            let x2 = scrx + mxadd;
                            let y2 = scry + myadd;
                            let h2 = 25;

                            if (x1 - x2).abs() + (y1 - y2).abs() <= 200 {
                                hd_add_light(
                                    x2 as f32,
                                    (y2 - 18) as f32,
                                    x_offset,
                                    125.0,
                                    0.40,
                                    0.85,
                                    1.0,
                                    0.95,
                                    1.0,
                                );
                                if crate::hd_subtick_alpha < 0.05 {
                                    hd_spawn_particles(
                                        x2 as f32,
                                        (y2 - 18) as f32,
                                        x_offset,
                                        0.45,
                                        0.88,
                                        1.0,
                                        10,
                                    );
                                    hd_trigger_shake(1.8);
                                }
                                dl_call_strike(GME_LAY, x1, y1, h1, x2, y2, h2);
                            }
                        }
                        7 => {
                            // explode: [2]=start, [3]=base
                            let diff = tick - ef[2];
                            if diff < 8 {
                                let x = scrx;
                                let y = scry;
                                let base = ef[3];
                                let dx = 15;
                                let sprite = if (50450..=50454).contains(&base) {
                                    50450
                                } else {
                                    base
                                };

                                let fade = 1.0 - diff as f32 / 8.0;
                                hd_add_light(
                                    x as f32,
                                    (y - 10) as f32,
                                    x_offset,
                                    155.0,
                                    1.0,
                                    0.48,
                                    0.14,
                                    1.15 * fade,
                                    1.0,
                                );
                                if diff == 0 && crate::hd_subtick_alpha < 0.05 {
                                    hd_spawn_particles(
                                        x as f32,
                                        (y - 14) as f32,
                                        x_offset,
                                        1.0,
                                        0.55,
                                        0.16,
                                        22,
                                    );
                                    hd_add_distortion(
                                        x as f32,
                                        (y - 10) as f32,
                                        x_offset,
                                        145.0,
                                        1.20,
                                        0,
                                    );
                                    hd_trigger_shake(4.5);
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
                            let alpha = -2.0 * PI * (now % 1000) as f64 / 1000.0;
                            for k in 0..4 {
                                let a = alpha + k as f64 * PI / 2.0;
                                let x = scrx + mxadd + (a.cos() * 15.0) as i32;
                                let y = scry + myadd + (a.sin() * 15.0 / 2.0) as i32;
                                let dl = dl_next_set(
                                    GME_LAY,
                                    1020 + ((tick / 4 + k) % 4),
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
                            dl_call_bless(GME_LAY, scrx + mxadd, scry + myadd, ef[4] - tick, ef[5], 1);
                            dl_call_bless(GME_LAY, scrx + mxadd, scry + myadd, ef[4] - tick, ef[5], 0);
                        }
                        10 => {
                            // heal: [2]=cn, [3]=start
                            if tick - ef[3] < 4 {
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
                            let dl = dl_next_set(GME_LAY, 1024 + (tick % 10), x, y, DDFX_NLIGHT);
                            if dl.is_null() {
                                crate::log_note!("error in burn #1");
                            } else {
                                apply_underwater_tint(&mut (*dl).ddfx, mflags);
                                let y2 = scry + myadd + 3;
                                let dl2 = dl_next_set(
                                    GME_LAY,
                                    1024 + ((5 + tick) % 10),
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
                            let diff = tick - ef[2];
                            if diff < 24 {
                                let dl = dl_next_set(GME_LAY + 1, 1034 + diff, scrx, scry, DDFX_NLIGHT);
                                if dl.is_null() {
                                    crate::log_note!("error in mist #1");
                                }
                            }
                        }
                        14 => {
                            // potion: [2]=cn, [3]=start, [4]=stop, [5]=strength
                            dl_call_potion(GME_LAY, scrx + mxadd, scry + myadd, ef[4] - tick, ef[5], 1);
                            dl_call_potion(GME_LAY, scrx + mxadd, scry + myadd, ef[4] - tick, ef[5], 0);
                        }
                        15 => {
                            // earthrain: [2]=strength
                            dl_call_rain2(GME_LAY, scrx, scry, tick, ef[2], 1);
                            dl_call_rain2(GME_LAY, scrx, scry, tick, ef[2], 0);
                        }
                        16 => {
                            // earthmud
                            let mapx = (mn % MAPDX) as i32 + originx - (MAPDX as i32) / 2;
                            let mapy = (mn / MAPDX) as i32 + originy - (MAPDY as i32) / 2;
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
                            let size = ((tick - ef[2]) % 6) * 4 + 10;
                            for n in 0..4 {
                                dl_call_pulse(GME_LAY, scrx, scry - 3, n, size + 1, irgb(0, 12, 0) as i32);
                                dl_call_pulse(GME_LAY, scrx, scry - 2, n, size - 2, irgb(0, 16, 0) as i32);
                                dl_call_pulse(GME_LAY, scrx, scry - 1, n, size - 1, irgb(0, 20, 0) as i32);
                                dl_call_pulse(GME_LAY, scrx, scry, n, size, irgb(16, 31, 16) as i32);
                            }
                        }
                        22 => {
                            // pulseback: [2]=cn, [3]=x, [4]=y
                            let mapx = ef[3] - originx + DIST;
                            let mapy = ef[4] - originy + DIST;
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
                            let diff = tick - ef[3];
                            if diff < 7 {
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

        ds_time = GetTickCount().wrapping_sub(start) as i32;
    }
}

#[no_mangle]
pub extern "C" fn display_game_spells2() {
    unsafe {
        let cef = &*(&raw const ceffect);
        let uef = &*(&raw const ueffect);
        let map_cells = &*(&raw const map);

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
                        x_offset,
                        130.0,
                        1.0,
                        0.42,
                        0.10,
                        0.90,
                        1.0,
                    );
                    hd_add_distortion(x as f32, (y - 16) as f32, x_offset, 48.0, 1.15, 1);
                    if crate::hd_subtick_alpha < 0.08 {
                        hd_spawn_particles(x as f32, (y - 18) as f32, x_offset, 1.0, 0.50, 0.12, 2);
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
                        x_offset,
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
    }
}

#[no_mangle]
pub extern "C" fn display_game_map(cmap: *mut CMap) {
    if cmap.is_null() {
        return;
    }
    unsafe {
        let start = GetTickCount();
        let qptr = quick;
        let mq = maxquick.max(0) as usize;
        let map_ptr = (*(&raw mut map)).as_mut_ptr();
        let is_main_map = cmap == map_ptr;
        let cells = std::slice::from_raw_parts(cmap, MAP_CELLS);
        let main_cells = &*(&raw const map);
        let players = &*(&raw const player);
        let cef = &*(&raw const ceffect);
        let uef = &*(&raw const ueffect);
        let center_mn = mapmn((MAPDX as i32) / 2, (MAPDY as i32) / 2);

        if !qptr.is_null() {
            let qslice = std::slice::from_raw_parts(qptr, mq);
            for q in qslice {
                let mn = q.mn[4];
                let cell = &cells[mn as usize];
                let scrx = mapaddx + q.cx;
                let scry = mapaddy + q.cy;
                let mut light = cell.rlight as i32;

                if light == 0 {
                    dl_next_set(GNDSTR_LAY, 0, scrx, scry, DDFX_NLIGHT);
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
                    if (lightquality & 2) != 0 {
                        apply_neighbor_lights(&mut (*dl).ddfx, &q.mn, cells, light);
                    }
                    apply_complex_sprite(&mut (*dl).ddfx, &cell.rg);
                    (*dl).h = -10;
                    apply_env_tint(&mut (*dl).ddfx, cell.flags);
                    gsprite_cnt += 1;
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
                    if (lightquality & 2) != 0 {
                        apply_neighbor_lights(&mut (*dl).ddfx, &q.mn, cells, light);
                    }
                    apply_complex_sprite(&mut (*dl).ddfx, &cell.rg2);
                    apply_env_tint(&mut (*dl).ddfx, cell.flags);
                    g2sprite_cnt += 1;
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
                    let dl = if (lightquality & 1) != 0 {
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
                        let d = dl_next_set(GME_LAY, cell.rf.sprite as i32, scrx, scry - 9, light);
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
                    fsprite_cnt += 1;
                    heightadd = 2;
                }

                // Foreground 2
                if cell.rf2.sprite != 0 {
                    let dl = if (lightquality & 1) != 0 {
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
                        let d = dl_next_set(GME_LAY, cell.rf2.sprite as i32, scrx, scry + 1, light);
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
                    f2sprite_cnt += 1;
                }

                // Items
                if cell.isprite != 0 {
                    let mx = mn % (MAPDX as i32);
                    let my = mn / (MAPDX as i32);
                    let it_wx = originx - (MAPDX as i32) / 2 + mx;
                    let it_wy = originy - (MAPDY as i32) / 2 + my;
                    let it_dx = mx - (MAPDX as i32) / 2;
                    let it_dy = my - (MAPDY as i32) / 2;
                    let it_dist2 = it_dx * it_dx + it_dy * it_dy;
                    let it_locked = is_main_map
                        && hd_lock_type == 2
                        && it_wx == hd_lock_wx
                        && it_wy == hd_lock_wy;
                    let it_kind = if (cell.flags & CMF_TAKE) != 0 {
                        1
                    } else if (cell.flags & CMF_USE) != 0 {
                        4
                    } else {
                        0
                    };

                    let dl = dl_next_set(
                        get_lay_sprite(cell.isprite as i32, GME_LAY),
                        cell.ri.sprite as i32,
                        scrx,
                        scry - 8,
                        if itmsel == mn || it_locked {
                            DDFX_BRIGHT
                        } else {
                            light
                        },
                    );
                    if dl.is_null() {
                        crate::log_note!("error in game #8 ({},{})", cell.ri.sprite, cell.isprite);
                        continue;
                    }
                    if itmsel == mn
                        || it_locked
                        || (crate::hd_highlight_all != 0 && it_kind != 0)
                    {
                        (*dl).highlight = if it_kind != 0 { it_kind as u8 } else { 1 };
                    }
                    if is_main_map
                        && it_kind != 0
                        && (it_locked || (crate::hd_highlight_all != 0 && it_dist2 <= 144))
                    {
                        let ilbl = if it_kind == 1 {
                            c"Loot".as_ptr()
                        } else {
                            c"Use".as_ptr()
                        };
                        hd_draw_world_label(
                            scrx as f32,
                            (scry - 24) as f32,
                            ilbl,
                            if it_locked { 5 } else { it_kind },
                            x_offset,
                            y_offset,
                        );
                    }
                    if (lightquality & 1) != 0 {
                        apply_neighbor_lights(&mut (*dl).ddfx, &q.mn, cells, light);
                    }
                    (*dl).h += heightadd - 8;
                    apply_complex_sprite(&mut (*dl).ddfx, &cell.ri);
                    apply_env_tint(&mut (*dl).ddfx, cell.flags);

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
                    isprite_cnt += 1;
                }

                // Characters
                if cell.csprite != 0 {
                    let is_self = mn == center_mn;
                    let is_fr = if is_self { 1 } else { hd_is_friendly_char(mn) };
                    let mcn = main_cells[mn as usize].cn;
                    let ch_locked =
                        is_main_map && !is_self && hd_lock_type == 1 && mcn != 0 && mcn == hd_lock_cn;
                    let ch_dx = (mn % (MAPDX as i32)) - (MAPDX as i32) / 2;
                    let ch_dy = (mn / (MAPDX as i32)) - (MAPDY as i32) / 2;
                    let ch_dist2 = ch_dx * ch_dx + ch_dy * ch_dy;
                    let cx = scrx + cell.xadd as i32;
                    let cy = scry + cell.yadd as i32;

                    dl_call_shadow(GND_LAY + 8, cx, cy + 2, 13, 6, 38);
                    if ch_locked {
                        let pulse = 0.65 + 0.35 * (GetTickCount() as f64 * 0.008).sin() as f32;
                        let (r, g, b) = if is_fr != 0 {
                            (0.30, 0.85, 1.0)
                        } else {
                            (1.0, 0.78, 0.22)
                        };
                        hd_draw_magic_ring(
                            cx as f32,
                            (cy + 1) as f32,
                            15.0 + pulse * 3.0,
                            r,
                            g,
                            b,
                            0.72 * pulse,
                            x_offset,
                            y_offset,
                            clipsx,
                            clipsy,
                            clipex,
                            clipey,
                        );
                    }
                    let dl = dl_next_set(
                        GME_LAY,
                        cell.rc.sprite as i32,
                        cx,
                        cy,
                        if chrsel == mn || ch_locked {
                            DDFX_BRIGHT
                        } else {
                            light
                        },
                    );
                    if dl.is_null() {
                        crate::log_note!("error in game #9");
                        continue;
                    }
                    if chrsel == mn || ch_locked || (!is_self && crate::hd_highlight_all != 0) {
                        (*dl).highlight = if is_fr != 0 { 3 } else { 2 };
                    }
                    if is_main_map
                        && !is_self
                        && (ch_locked || (crate::hd_highlight_all != 0 && ch_dist2 <= 196))
                    {
                        let cnm = if mcn > 0
                            && (mcn as usize) < MAXCHARS
                            && players[mcn as usize].name[0] != 0
                        {
                            players[mcn as usize].name.as_ptr() as *const c_char
                        } else if is_fr != 0 {
                            c"NPC".as_ptr()
                        } else {
                            c"Enemy".as_ptr()
                        };
                        hd_draw_world_label(
                            cx as f32,
                            (cy - 46) as f32,
                            cnm,
                            if ch_locked {
                                5
                            } else if is_fr != 0 {
                                3
                            } else {
                                2
                            },
                            x_offset,
                            y_offset,
                        );
                    }
                    let sink = get_sink(mn, cmap);
                    (*dl).ddfx.sink = sink as i8;
                    (*dl).y += sink / 2;
                    (*dl).h = -sink / 2;
                    apply_complex_sprite(&mut (*dl).ddfx, &cell.rc);

                    if is_self {
                        hd_player_frozen = 0;
                    }
                    for nr in 0..MAXEF {
                        if uef[nr] == 0 {
                            continue;
                        }
                        let ef = &cef[nr].words;
                        if (ef[2] as u32) == mcn && ef[1] == 11 {
                            // freeze: [2]=cn, [3]=start, [4]=stop
                            let diff_s = tick - ef[3];
                            let diff_e = ef[4] - tick;
                            if diff_s < DDFX_MAX_FREEZE * 4 {
                                (*dl).ddfx.freeze = (diff_s / 4) as i8;
                            } else if ef[4] < tick {
                                continue;
                            } else if diff_e < DDFX_MAX_FREEZE * 4 {
                                (*dl).ddfx.freeze = (diff_e / 4) as i8;
                            } else {
                                (*dl).ddfx.freeze = (DDFX_MAX_FREEZE - 1) as i8;
                            }
                            if is_self && (*dl).ddfx.freeze > 0 {
                                hd_player_frozen = 1;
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
                        let l = if chrsel == mn { DDFX_BRIGHT } else { DDFX_NLIGHT } as i8;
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
                        let l = if chrsel == mn { DDFX_BRIGHT } else { DDFX_NLIGHT } as i8;
                        (*dl).ddfx.ml = l;
                        (*dl).ddfx.ll = l;
                        (*dl).ddfx.rl = l;
                        (*dl).ddfx.ul = l;
                        (*dl).ddfx.dl = l;
                    } else {
                        apply_env_tint(&mut (*dl).ddfx, cell.flags);
                    }

                    if nocut != 0 {
                        dl_autogrid();
                    }
                    csprite_cnt += 1;
                }
            }
        }

        show_bubbles();
        dg_time += GetTickCount().wrapping_sub(start) as i32;

        if is_main_map || editor != 0 {
            if mapsel != -1 {
                let mn = mapsel;
                let (mapx, mapy) = if editor != 0 {
                    (mn % emapdx, mn / emapdy)
                } else {
                    (mn % (MAPDX as i32), mn / (MAPDX as i32))
                };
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

            if act == PAC_MOVE {
                display_game_act();
            }
            dl_play();
            if act != PAC_MOVE {
                display_game_act();
            }

            // Top-Center Target Frame (Tab-locked takes priority over hover)
            let mut tf_set = false;
            if hd_lock_type == 1 && hd_lock_cn > 0 {
                let mut found_mn: Option<usize> = None;
                for (k, c) in main_cells.iter().enumerate() {
                    if c.csprite != 0 && c.cn == hd_lock_cn && (c.flags & CMF_VISIBLE) != 0 {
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
                    let lv = if cn < MAXCHARS {
                        players[cn].level as i32
                    } else {
                        0
                    };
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
                    hd_lock_type = 0;
                    hd_lock_cn = 0;
                }
            } else if hd_lock_type == 2 {
                let lx = hd_lock_wx - (originx - (MAPDX as i32) / 2);
                let ly = hd_lock_wy - (originy - (MAPDY as i32) / 2);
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
                        hd_lock_type = 0;
                    }
                } else {
                    hd_lock_type = 0;
                }
            }
            if !tf_set
                && chrsel >= 0
                && (chrsel as usize) < MAP_CELLS
                && chrsel != center_mn
                && main_cells[chrsel as usize].csprite != 0
                && main_cells[chrsel as usize].cn != 0
            {
                let k = chrsel as usize;
                let cn = main_cells[k].cn as usize;
                let fr = hd_is_friendly_char(chrsel);
                let nm = if cn < MAXCHARS && players[cn].name[0] != 0 {
                    players[cn].name.as_ptr() as *const c_char
                } else if fr != 0 {
                    c"NPC".as_ptr()
                } else {
                    c"Enemy".as_ptr()
                };
                let lv = if cn < MAXCHARS {
                    players[cn].level as i32
                } else {
                    0
                };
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
            if !tf_set {
                hd_set_target_frame(0, c"".as_ptr(), 0, 0.0, 0.0, 0, 0);
            }
        }
    }
}
