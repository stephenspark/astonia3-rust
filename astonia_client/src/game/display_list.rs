//! Drawlist management, sorting, RT/minimap grid builder, prefetching, and quick-grid builder.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/game.c`.

use crate::app::APP;
use crate::audio::sound_mood;
use crate::display::cache::dd_copysprite_fx;
use crate::display::text::{
    dd_display_pulseback, dd_display_strike, dd_draw_bless, dd_draw_curve, dd_draw_potion,
    dd_draw_rain, dd_drawtext, dd_pixel,
};
use crate::display::window::{dd_cfg, view};
use crate::gui::math::{MAP_SCROLL, mtos, set_mapadd, set_mapoff};
use crate::{
    hd_add_distortion, hd_add_light, hd_draw_shadow, hd_minimap_clear, hd_minimap_dot,
    hd_set_sprite_highlight, hd_update_rt_grid, hd_update_rt_origin,
};

use crate::net::{WORLD, player_state};
use std::ffi::{c_char, c_void};
use std::io::Write;
use std::ptr;

use crate::game::map::{CQuick, quick_qcmp};
use crate::game::overlays::CDl;
use astonia_proto::{CMF_LIGHT, CMF_TAKE, CMF_VISIBLE, DIST, MAP_CELLS, MAPDX, MAPDY};

const MAXSPRITE: i32 = 250000;

const DD_CENTER: i32 = 1;
const DD_SMALL: i32 = 8;
const DD_FRAME: i32 = 16;
const DDFX_LEFTGRID: i8 = 1;
const DDFX_RIGHTGRID: i8 = 2;
const GMEGRD_LAYADD: i32 = 500;

const DL_STEP: usize = 128;

const DLC_STRIKE: i8 = 1;
const DLC_NUMBER: i8 = 2;
const DLC_DUMMY: i8 = 3;
const DLC_PIXEL: i8 = 4;
const DLC_BLESS: i8 = 5;
const DLC_POTION: i8 = 6;
const DLC_RAIN: i8 = 7;
const DLC_PULSE: i8 = 8;
const DLC_PULSEBACK: i8 = 9;
const DLC_SHADOW: i8 = 10;

// Shared performance / target-lock / drawlist / quick-grid globals
/// Per-frame drawlist sprite counts and timing accumulators.
#[derive(Copy, Clone)]
pub struct DlStats {
    pub fsprite_cnt: i32,
    pub f2sprite_cnt: i32,
    pub gsprite_cnt: i32,
    pub g2sprite_cnt: i32,
    pub isprite_cnt: i32,
    pub csprite_cnt: i32,
    pub qs_time: i32,
    pub dg_time: i32,
    pub ds_time: i32,
    pub stat_dlsortcalls: i32,
    pub stat_dlused: i32,
}

impl DlStats {
    pub const fn new() -> Self {
        Self {
            fsprite_cnt: 0,
            f2sprite_cnt: 0,
            gsprite_cnt: 0,
            g2sprite_cnt: 0,
            isprite_cnt: 0,
            csprite_cnt: 0,
            qs_time: 0,
            dg_time: 0,
            ds_time: 0,
            stat_dlsortcalls: 0,
            stat_dlused: 0,
        }
    }
}

/// Active tab-target lock and local player freeze indicator.
#[derive(Copy, Clone)]
pub struct TargetLock {
    pub player_frozen: i32,
    pub kind: i32,
    pub cn: u32,
    pub wx: i32,
    pub wy: i32,
}

impl TargetLock {
    pub const fn new() -> Self {
        Self { player_frozen: 0, kind: 0, cn: 0, wx: 0, wy: 0 }
    }
}

use std::cell::{Cell, RefCell};

thread_local! {
    pub static DL_STATS: Cell<DlStats> = const { Cell::new(DlStats::new()) };
    pub static TARGET_LOCK: Cell<TargetLock> = const { Cell::new(TargetLock::new()) };
}

#[derive(Copy, Clone)]
struct CachedFixtureLight {
    gx: i32,
    gy: i32,
    dist2: i32,
    rad: f32,
    r: f32,
    g: f32,
    b: f32,
    intensity: f32,
    flicker: f32,
    y_lift: i32,
    lava_distort: bool,
}

/// Display list, sort buffer, quick-pick list, and hit-test grid.
pub struct DlBuffers {
    pub dllist_vec: Vec<CDl>,
    pub dlsort_vec: Vec<usize>,
    pub dlused: i32,
    pub dlmax: i32,
    pub quick_vec: Vec<CQuick>,
    pub maxquick: i32,
    rt_grid: [u8; MAP_CELLS * 4],
    cached_map_gen: u64,
    cached_fixtures: Vec<CachedFixtureLight>,
}

impl DlBuffers {
    pub const fn new() -> Self {
        Self {
            dllist_vec: Vec::new(),
            dlsort_vec: Vec::new(),
            dlused: 0,
            dlmax: 0,
            quick_vec: Vec::new(),
            maxquick: 0,
            rt_grid: [0u8; MAP_CELLS * 4],
            cached_map_gen: u64::MAX,
            cached_fixtures: Vec::new(),
        }
    }
}

thread_local! {
    pub static DL_BUF: RefCell<DlBuffers> = const { RefCell::new(DlBuffers::new()) };
}

/// Snapshot the quick-grid raw pointer and count without holding a `RefCell` borrow
/// across drawlist emissions (`dl_next_set`).
pub fn quick_grid_raw() -> (*mut CQuick, usize) {
    DL_BUF.with_borrow_mut(|dl| (dl.quick_vec.as_mut_ptr(), dl.maxquick.max(0) as usize))
}

pub fn dl_next() -> *mut CDl {
    loop {
        let (slot, hit_dummy) = unsafe {
            DL_BUF.with_borrow_mut(|buf| {
                if buf.dlused == buf.dlmax {
                    let new_cap = (buf.dlmax as usize) + DL_STEP;
                    buf.dllist_vec.resize(new_cap, std::mem::zeroed());
                    buf.dlsort_vec.reserve(DL_STEP);
                    for d in (buf.dlmax as usize)..new_cap {
                        buf.dlsort_vec.push(d);
                    }
                    buf.dlmax += DL_STEP as i32;
                } else if buf.dlused > buf.dlmax {
                    crate::log_fail!(
                        "dlused normally shouldn't exceed dlmax - the error is somewhere else ;-)"
                    );
                    let idx = buf.dlsort_vec[(buf.dlused - 1) as usize];
                    return (buf.dllist_vec.as_mut_ptr().add(idx), false);
                }

                buf.dlused += 1;
                let idx = buf.dlsort_vec[(buf.dlused - 1) as usize];
                let slot = buf.dllist_vec.as_mut_ptr().add(idx);
                ptr::write_bytes(slot, 0, 1);

                if buf.dlused % 16 == 0 {
                    (*slot).call = DLC_DUMMY;
                    (slot, true)
                } else {
                    (slot, false)
                }
            })
        };
        if hit_dummy {
            continue;
        }
        unsafe {
            (*slot).ddfx.sink = 0;
            (*slot).ddfx.scale = 100;
            (*slot).ddfx.cr = 0;
            (*slot).ddfx.cg = 0;
            (*slot).ddfx.cb = 0;
            (*slot).ddfx.clight = 0;
            (*slot).ddfx.sat = 0;
            (*slot).ddfx.c1 = 0;
            (*slot).ddfx.c2 = 0;
            (*slot).ddfx.c3 = 0;
            (*slot).ddfx.shine = 0;
            return slot;
        }
    }
}

pub fn dl_next_set(layer: i32, sprite: i32, scrx: i32, scry: i32, light: i32) -> *mut CDl {
    unsafe {
        if !(0..=MAXSPRITE).contains(&sprite) {
            crate::log_note!("trying to add illegal sprite {} in dl_next_set", sprite);
            return ptr::null_mut();
        }
        let dl = dl_next();
        (*dl).x = scrx;
        (*dl).y = scry;
        (*dl).layer = layer;

        let ddfx = &mut (*dl).ddfx;
        ddfx.sprite = sprite;
        let l = light as i8;
        ddfx.ml = l;
        ddfx.ll = l;
        ddfx.rl = l;
        ddfx.ul = l;
        ddfx.dl = l;
        ddfx.sink = 0;
        ddfx.scale = 100;
        ddfx.cr = 0;
        ddfx.cg = 0;
        ddfx.cb = 0;
        ddfx.clight = 0;
        ddfx.sat = 0;
        ddfx.c1 = 0;
        ddfx.c2 = 0;
        ddfx.c3 = 0;
        ddfx.shine = 0;
        dl
    }
}

pub fn dl_call_shadow(layer: i32, x: i32, y: i32, rx: i32, ry: i32, alpha100: i32) -> *mut CDl {
    unsafe {
        let dl = dl_next();
        (*dl).call = DLC_SHADOW;
        (*dl).layer = layer;
        (*dl).x = x;
        (*dl).y = y;
        (*dl).call_x1 = x;
        (*dl).call_y1 = y;
        (*dl).call_x2 = rx;
        (*dl).call_y2 = ry;
        (*dl).call_x3 = alpha100;
        dl
    }
}

pub fn dl_call_strike(
    layer: i32,
    x1: i32,
    y1: i32,
    h1: i32,
    x2: i32,
    y2: i32,
    h2: i32,
) -> *mut CDl {
    unsafe {
        let dl = dl_next();
        (*dl).call = DLC_STRIKE;
        (*dl).layer = layer;
        (*dl).call_x1 = x1;
        (*dl).call_y1 = y1 - h1;
        (*dl).call_x2 = x2;
        (*dl).call_y2 = y2 - h2;
        if y1 > y2 {
            (*dl).x = x1;
            (*dl).y = y1;
        } else {
            (*dl).x = x2;
            (*dl).y = y2;
        }
        dl
    }
}

pub fn dl_call_pulseback(
    layer: i32,
    x1: i32,
    y1: i32,
    h1: i32,
    x2: i32,
    y2: i32,
    h2: i32,
) -> *mut CDl {
    unsafe {
        let dl = dl_next();
        (*dl).call = DLC_PULSEBACK;
        (*dl).layer = layer;
        (*dl).call_x1 = x1;
        (*dl).call_y1 = y1 - h1;
        (*dl).call_x2 = x2;
        (*dl).call_y2 = y2 - h2;
        if y1 > y2 {
            (*dl).x = x1;
            (*dl).y = y1;
        } else {
            (*dl).x = x2;
            (*dl).y = y2;
        }
        dl
    }
}

pub fn dl_call_bless(
    layer: i32,
    x: i32,
    y: i32,
    ticker: i32,
    strength: i32,
    front: i32,
) -> *mut CDl {
    unsafe {
        let dl = dl_next();
        (*dl).call = DLC_BLESS;
        (*dl).layer = layer;
        (*dl).call_x1 = x;
        (*dl).call_y1 = y;
        (*dl).call_x2 = ticker;
        (*dl).call_y2 = strength;
        (*dl).call_x3 = front;
        (*dl).x = x;
        (*dl).y = if front != 0 { y + 8 } else { y - 8 };
        dl
    }
}

pub fn dl_call_pulse(layer: i32, x: i32, y: i32, nr: i32, size: i32, color: i32) -> *mut CDl {
    unsafe {
        let dl = dl_next();
        (*dl).call = DLC_PULSE;
        (*dl).layer = layer;
        (*dl).call_x1 = x;
        (*dl).call_y1 = y - 20;
        (*dl).call_x2 = nr;
        (*dl).call_y2 = size;
        (*dl).call_x3 = color;
        (*dl).x = x;
        match nr {
            0 => {
                (*dl).x = x + 20;
                (*dl).y = y + 10;
            }
            1 => {
                (*dl).x = x + 20;
                (*dl).y = y - 10;
            }
            2 => {
                (*dl).x = x - 20;
                (*dl).y = y - 10;
            }
            3 => {
                (*dl).x = x - 20;
                (*dl).y = y + 10;
            }
            _ => {}
        }
        dl
    }
}

pub fn dl_call_potion(
    layer: i32,
    x: i32,
    y: i32,
    ticker: i32,
    strength: i32,
    front: i32,
) -> *mut CDl {
    unsafe {
        let dl = dl_next();
        (*dl).call = DLC_POTION;
        (*dl).layer = layer;
        (*dl).call_x1 = x;
        (*dl).call_y1 = y;
        (*dl).call_x2 = ticker;
        (*dl).call_y2 = strength;
        (*dl).call_x3 = front;
        (*dl).x = x;
        (*dl).y = if front != 0 { y + 8 } else { y - 8 };
        dl
    }
}

pub fn dl_call_rain2(
    layer: i32,
    x: i32,
    y: i32,
    ticker: i32,
    strength: i32,
    front: i32,
) -> *mut CDl {
    unsafe {
        let dl = dl_next();
        (*dl).call = DLC_RAIN;
        (*dl).layer = layer;
        (*dl).call_x1 = x;
        (*dl).call_y1 = y;
        (*dl).call_x2 = ticker;
        (*dl).call_y2 = strength;
        (*dl).call_x3 = front;
        (*dl).x = x;
        (*dl).y = if front != 0 { y + 10 } else { y - 10 };
        dl
    }
}

pub fn dl_autogrid() -> *mut CDl {
    unsafe {
        let prev_used = DL_BUF.with_borrow(|buf| buf.dlused);
        let dl = dl_next();
        if prev_used <= 0 {
            return dl;
        }
        let dllast = DL_BUF.with_borrow_mut(|buf| {
            let dlbase = buf.dllist_vec.as_mut_ptr();
            let mut last = dlbase.add(buf.dlsort_vec[(prev_used - 1) as usize]);
            if (*last).call == DLC_DUMMY && prev_used >= 2 {
                last = dlbase.add(buf.dlsort_vec[(prev_used - 2) as usize]);
            }
            last
        });
        ptr::copy_nonoverlapping(dllast, dl, 1);

        let ms = MAP_SCROLL.get();
        if ((ms.mapaddx + ms.mapaddy + (*dllast).x + (*dllast).y) & 1) != 0 {
            (*dl).ddfx.grid = DDFX_RIGHTGRID;
            (*dllast).ddfx.grid = DDFX_LEFTGRID;
        } else {
            (*dl).ddfx.grid = DDFX_LEFTGRID;
            (*dllast).ddfx.grid = DDFX_RIGHTGRID;
        }
        (*dl).layer += GMEGRD_LAYADD;
        dl
    }
}

pub fn draw_pixel(x: i32, y: i32, color: i32) {
    dd_pixel(x, y, color as u16);
}

pub fn dl_play() {
    unsafe {
        let start = crate::util::ticks_ms();
        #[derive(Copy, Clone)]
        struct FixtureSpec {
            r: f32,
            g: f32,
            b: f32,
            rad: f32,
            intensity: f32,
            flicker: f32,
            y_lift: i32,
            lava_distort: bool,
        }
        let fspec = |r, g, b, rad, intensity, flicker, y_lift, lava_distort| FixtureSpec {
            r,
            g,
            b,
            rad,
            intensity,
            flicker,
            y_lift,
            lava_distort,
        };
        let vw = view();
        let zoom = crate::render_cfg().zoom.max(0.5);
        let half_w = (vw.XRES as f32 * 0.5) / zoom + 220.0;
        let half_h = (vw.YRES as f32 * 0.5) / zoom + 220.0;
        let piv_x = (vw.XRES as f32 * 0.5) - vw.x_offset as f32;
        let piv_y = 270.0 - vw.y_offset as f32 * 0.5;

        // Only rescan the 121x121 map grid, rebuild minimap dots, and upload the RT/occlusion
        // grid when `map_static_generation()` actually changed (skipping `auto_tick` animation steps
        // and interpolated frames).
        let cur_gen = crate::net::server_map::map_static_generation();
        let map_changed = DL_BUF.with_borrow(|buf| buf.cached_map_gen != cur_gen);
        let ms = MAP_SCROLL.get();

        if map_changed {
            let rt_grid = DL_BUF.with_borrow_mut(|buf| {
                buf.cached_map_gen = cur_gen;
                buf.cached_fixtures.clear();
                buf.rt_grid.as_mut_ptr()
            });
            let rt_grid = std::slice::from_raw_parts_mut(rt_grid, MAP_CELLS * 4);
            let mut scanned_fixtures: Vec<CachedFixtureLight> = Vec::with_capacity(64);

            hd_minimap_clear();
            WORLD.with_borrow(|w| {
                let map_cells = &w.map;
                for gy in 0..MAPDY {
                    for gx in 0..MAPDX {
                        let mn = gx + gy * MAPDX;
                        let idx = mn * 4;
                        let cell = &map_cells[mn];
                        let vis = (cell.flags & CMF_VISIBLE) != 0;
                        let raw_l = cell.flags & CMF_LIGHT;
                        let rl = cell.rlight as i32;
                        let occ: u8 = if !vis || raw_l == 15 { 255 } else { 0 };
                        let mut er = 0u8;
                        let mut eg = 0u8;
                        let mut eb = 0u8;

                        if vis {
                            let gs = cell.gsprite as i32;
                            let ispr = cell.isprite as i32;
                            let ris = cell.ri.sprite as i32;

                            if occ == 0 {
                                if cell.csprite != 0 && !(gx == MAPDX / 2 && gy == MAPDY / 2) {
                                    let dot_kind =
                                        if cell.action >= 4 && cell.action <= 15 { 2 } else { 1 };
                                    hd_minimap_dot(gx as i32, gy as i32, dot_kind);
                                } else if cell.isprite != 0 && (cell.flags & CMF_TAKE) != 0 {
                                    hd_minimap_dot(gx as i32, gy as i32, 3);
                                } else if cell.isprite != 0
                                    && (ris == 50491 || ris == 50492 || ris == 50493)
                                {
                                    hd_minimap_dot(gx as i32, gy as i32, 4);
                                }
                            }

                            let is_lit_fixture = |s: i32| {
                                (20026..=20033).contains(&s)
                                    || (20044..=20051).contains(&s)
                                    || (20054..=20061).contains(&s)
                                    || (20064..=20071).contains(&s)
                                    || (20074..=20081).contains(&s)
                                    || (20521..=20528).contains(&s)
                                    || (20530..=20537).contains(&s)
                                    || (20754..=20756).contains(&s)
                                    || (59494..=59497).contains(&s)
                                    || (59515..=59518).contains(&s)
                                    || (59730..=59737).contains(&s)
                                    || s == 20111
                            };

                            let mut fixture_light: Option<FixtureSpec> = None;
                            if cell.isprite != 0 && (ris == 50491 || ispr == 50491) {
                                er = 255;
                                eg = 60;
                                eb = 45;
                                fixture_light =
                                    Some(fspec(1.0, 0.24, 0.18, 150.0, 0.68, 0.25, 16, false));
                            } else if cell.isprite != 0 && (ris == 50492 || ispr == 50492) {
                                er = 60;
                                eg = 255;
                                eb = 90;
                                fixture_light =
                                    Some(fspec(0.24, 1.0, 0.35, 150.0, 0.68, 0.25, 16, false));
                            } else if cell.isprite != 0 && (ris == 50493 || ispr == 50493) {
                                er = 70;
                                eg = 155;
                                eb = 255;
                                fixture_light =
                                    Some(fspec(0.27, 0.61, 1.0, 150.0, 0.68, 0.25, 16, false));
                            } else if cell.isprite != 0
                                && (is_lit_fixture(ris) || is_lit_fixture(ispr))
                            {
                                if (59494..=59497).contains(&ispr) {
                                    er = 68;
                                    eg = 245;
                                    eb = 104;
                                    fixture_light =
                                        Some(fspec(0.30, 0.96, 0.42, 160.0, 0.68, 0.14, 22, false));
                                } else if (59515..=59518).contains(&ispr) {
                                    er = 255;
                                    eg = 72;
                                    eb = 40;
                                    fixture_light =
                                        Some(fspec(1.0, 0.30, 0.16, 160.0, 0.70, 0.14, 22, false));
                                } else if (59730..=59737).contains(&ispr) {
                                    er = 72;
                                    eg = 155;
                                    eb = 255;
                                    fixture_light =
                                        Some(fspec(0.32, 0.64, 1.0, 160.0, 0.68, 0.12, 22, false));
                                } else {
                                    er = 255;
                                    eg = 158;
                                    eb = 64;
                                    fixture_light =
                                        Some(fspec(1.0, 0.58, 0.22, 165.0, 0.70, 0.15, 22, false));
                                }
                            } else if cell.isprite != 0 && (ris == 21340 || ispr == 21340) {
                                er = 64;
                                eg = 148;
                                eb = 255;
                                fixture_light =
                                    Some(fspec(0.28, 0.60, 1.0, 185.0, 0.68, 0.22, 26, false));
                            } else if occ == 0
                                && ((14353..=14368).contains(&gs) || (12163..=12166).contains(&gs))
                            {
                                er = 255;
                                eg = 100;
                                eb = 22;
                                if (gx + gy) % 3 == 0 {
                                    fixture_light =
                                        Some(fspec(1.0, 0.38, 0.08, 120.0, 0.40, 0.35, 6, true));
                                }
                            } else if occ == 0
                                && rl >= 11
                                && gx > 1
                                && gx < MAPDX - 2
                                && gy > 1
                                && gy < MAPDY - 2
                            {
                                let n1 = map_cells[mn - 1].rlight as i32;
                                let n2 = map_cells[mn + 1].rlight as i32;
                                let n3 = map_cells[mn - MAPDX].rlight as i32;
                                let n4 = map_cells[mn + MAPDX].rlight as i32;
                                let nsum = n1 + n2 + n3 + n4;
                                if rl >= n1
                                    && rl >= n2
                                    && rl >= n3
                                    && rl >= n4
                                    && (rl * 4 - nsum) >= 5
                                {
                                    er = 255;
                                    eg = 172;
                                    eb = 78;
                                    fixture_light =
                                        Some(fspec(1.0, 0.66, 0.28, 145.0, 0.52, 0.20, 14, false));
                                }
                            }

                            if let Some(fs) = fixture_light {
                                let dx = gx as i32 - (MAPDX as i32) / 2;
                                let dy = gy as i32 - (MAPDY as i32) / 2;
                                if dx.abs() <= 36 && dy.abs() <= 36 {
                                    scanned_fixtures.push(CachedFixtureLight {
                                        gx: gx as i32,
                                        gy: gy as i32,
                                        dist2: dx * dx + dy * dy,
                                        rad: fs.rad,
                                        r: fs.r,
                                        g: fs.g,
                                        b: fs.b,
                                        intensity: fs.intensity,
                                        flicker: fs.flicker,
                                        y_lift: fs.y_lift,
                                        lava_distort: fs.lava_distort,
                                    });
                                }
                            }
                        }

                        rt_grid[idx] = er;
                        rt_grid[idx + 1] = eg;
                        rt_grid[idx + 2] = eb;
                        rt_grid[idx + 3] = occ;
                    }
                }
            });

            scanned_fixtures.sort_unstable_by_key(|l| l.dist2);
            DL_BUF.with_borrow_mut(|buf| {
                buf.cached_fixtures = scanned_fixtures;
            });

            hd_update_rt_grid(
                rt_grid.as_ptr(),
                MAPDX as i32,
                MAPDY as i32,
                (ms.mapoffx + ms.mapaddx) as f32,
                (ms.mapoffy + ms.mapaddy) as f32,
                player_state().originx,
                player_state().originy,
            );
        } else {
            hd_update_rt_origin(
                (ms.mapoffx + ms.mapaddx) as f32,
                (ms.mapoffy + ms.mapaddy) as f32,
                player_state().originx,
                player_state().originy,
            );
        }

        // Emit screen-space dynamic lights from the cached nearest-first fixture list (O(fixtures), not O(14,641)).
        let mut emitted = 0usize;
        DL_BUF.with_borrow(|buf| {
            for fl in &buf.cached_fixtures {
                if emitted >= 48 {
                    break;
                }
                let mut sx = 0i32;
                let mut sy = 0i32;
                mtos(fl.gx, fl.gy, &mut sx, &mut sy);
                let lsx = sx as f32;
                let lsy = (sy - fl.y_lift) as f32;
                if (lsx - piv_x).abs() <= half_w && (lsy - piv_y).abs() <= half_h {
                    hd_add_light(
                        lsx,
                        lsy,
                        vw.x_offset,
                        fl.rad,
                        fl.r,
                        fl.g,
                        fl.b,
                        fl.intensity,
                        fl.flicker,
                    );
                    if fl.lava_distort {
                        hd_add_distortion(lsx, lsy - 4.0, vw.x_offset, 62.0, 0.90, 1);
                    }
                    emitted += 1;
                }
            }
        });

        hd_add_light(
            400.0,
            (258 - view().y_offset / 2) as f32,
            view().x_offset,
            155.0,
            1.0,
            0.78,
            0.52,
            0.28,
            0.25,
        );

        let (dlused, sortcalls, dl_base, sort_ptr) = DL_BUF.with_borrow_mut(|buf| {
            let dlused = buf.dlused;
            let mut sortcalls = 0i32;
            if dlused > 1 && !buf.dlsort_vec.is_empty() {
                let dl_slice = &buf.dllist_vec;
                let slice = &mut buf.dlsort_vec[..dlused as usize];
                slice.sort_unstable_by(|&ia, &ib| {
                    sortcalls += 1;
                    let a = &dl_slice[ia];
                    let b = &dl_slice[ib];
                    if a.call == DLC_DUMMY && b.call == DLC_DUMMY {
                        return std::cmp::Ordering::Equal;
                    }
                    if a.call == DLC_DUMMY {
                        return std::cmp::Ordering::Less;
                    }
                    if b.call == DLC_DUMMY {
                        return std::cmp::Ordering::Greater;
                    }
                    a.layer
                        .cmp(&b.layer)
                        .then_with(|| a.y.cmp(&b.y))
                        .then_with(|| a.x.cmp(&b.x))
                        .then_with(|| a.ddfx.sprite.cmp(&b.ddfx.sprite))
                });
            }
            (dlused, sortcalls, buf.dllist_vec.as_mut_ptr(), buf.dlsort_vec.as_ptr())
        });
        let mut stats = DL_STATS.get();
        stats.stat_dlsortcalls = sortcalls;
        stats.stat_dlused = dlused;
        stats.qs_time += crate::util::ticks_ms().wrapping_sub(start) as i32;
        DL_STATS.set(stats);

        let mut num_buf = [0u8; 32];
        // Update ambient audio mood once per frame instead of locking the audio mutex per display-list item.
        sound_mood();
        for d in 0..dlused {
            if APP.with_borrow(|app| app.quit != 0) {
                break;
            }

            let item = dl_base.add(*sort_ptr.add(d as usize));
            if (*item).call == 0 {
                let uw = if (*item).ddfx.cb >= 80 && (*item).ddfx.sat >= 10 { 1 } else { 0 };
                crate::with_render_cfg(|c| c.underwater_flag = uw);
                hd_set_sprite_highlight((*item).highlight as i32);
                crate::hd_set_next_sprite_subpixel((*item).sub_x, (*item).sub_y);
                let drawn_hd = if (*item).hd_char.archetype > 0 {
                    let fx = &(*item).ddfx;
                    let shade = crate::upscale::SpriteShade {
                        ml: fx.ml,
                        ll: fx.ll,
                        rl: fx.rl,
                        ul: fx.ul,
                        dl: fx.dl,
                        cr: fx.cr,
                        cg: fx.cg,
                        cb: fx.cb,
                        clight: fx.clight,
                        sat: fx.sat,
                        gamma: dd_cfg().gamma,
                    };
                    crate::hd_draw_char_sheet(
                        (*item).hd_char,
                        fx.scale,
                        fx.sink as i32,
                        fx.grid as i32,
                        fx.freeze as i32,
                        (*item).x,
                        (*item).y + (*item).h,
                        view().x_offset,
                        view().y_offset,
                        dd_cfg().clipsx,
                        dd_cfg().clipsy,
                        dd_cfg().clipex,
                        dd_cfg().clipey,
                        shade,
                    )
                } else {
                    false
                };
                if !drawn_hd {
                    dd_copysprite_fx(&mut (*item).ddfx, (*item).x, (*item).y - (*item).h);
                }
                crate::with_render_cfg(|c| c.underwater_flag = 0);
            } else {
                match (*item).call {
                    DLC_STRIKE => {
                        dd_display_strike(
                            (*item).call_x1,
                            (*item).call_y1,
                            (*item).call_x2,
                            (*item).call_y2,
                        );
                    }
                    DLC_NUMBER => {
                        let mut w = &mut num_buf[..31];
                        let _ = write!(w, "{}", (*item).call_x2);
                        let written = 31 - w.len();
                        num_buf[written] = 0;
                        dd_drawtext(
                            (*item).call_x1,
                            (*item).call_y1,
                            0xffff,
                            DD_CENTER | DD_SMALL | DD_FRAME,
                            num_buf.as_ptr() as *const c_char,
                        );
                    }
                    DLC_DUMMY => {}
                    DLC_PIXEL => {
                        draw_pixel((*item).call_x1, (*item).call_y1, (*item).call_x2);
                    }
                    DLC_BLESS => {
                        dd_draw_bless(
                            (*item).call_x1,
                            (*item).call_y1,
                            (*item).call_x2,
                            (*item).call_y2,
                            (*item).call_x3,
                        );
                    }
                    DLC_POTION => {
                        dd_draw_potion(
                            (*item).call_x1,
                            (*item).call_y1,
                            (*item).call_x2,
                            (*item).call_y2,
                            (*item).call_x3,
                        );
                    }
                    DLC_SHADOW => {
                        hd_draw_shadow(
                            (*item).call_x1 as f32,
                            (*item).call_y1 as f32,
                            (*item).call_x2 as f32,
                            (*item).call_y2 as f32,
                            (*item).call_x3 as f32 / 100.0,
                            view().x_offset,
                            view().y_offset,
                            dd_cfg().clipsx,
                            dd_cfg().clipsy,
                            dd_cfg().clipex,
                            dd_cfg().clipey,
                        );
                    }
                    DLC_RAIN => {
                        dd_draw_rain(
                            (*item).call_x1,
                            (*item).call_y1,
                            (*item).call_x2,
                            (*item).call_y2,
                            (*item).call_x3,
                        );
                    }
                    DLC_PULSE => {
                        dd_draw_curve(
                            (*item).call_x1,
                            (*item).call_y1,
                            (*item).call_x2,
                            (*item).call_y2,
                            (*item).call_x3 as u16,
                        );
                    }
                    DLC_PULSEBACK => {
                        dd_display_pulseback(
                            (*item).call_x1,
                            (*item).call_y1,
                            (*item).call_x2,
                            (*item).call_y2,
                        );
                    }
                    _ => {}
                }
            }
        }

        DL_BUF.with_borrow_mut(|buf| buf.dlused = 0);
    }
}

pub fn make_quick(game: i32) {
    unsafe {
        let dist = DIST as i32;
        if game != 0 {
            crate::log_note!("make_quick: game");
            set_mapoff(400, 270 - view().y_offset / 2, MAPDX as i32, MAPDY as i32);
            set_mapadd(0, 0);
        } else {
            return;
        }

        let mut i = 0usize;
        for y in 0..=(dist * 2) {
            let (xs, xe) = if y < dist { (dist - y, dist + y) } else { (y - dist, dist * 3 - y) };
            i += (xe - xs + 1) as usize;
        }
        let qv_ptr = DL_BUF.with_borrow_mut(|buf| {
            buf.maxquick = i as i32;
            buf.quick_vec.resize(i + 1, std::mem::zeroed());
            buf.quick_vec.as_mut_ptr()
        });
        let qslice = std::slice::from_raw_parts_mut(qv_ptr, i + 1);

        let mut idx = 0usize;
        for y in 0..=(dist * 2) {
            let (xs, xe) = if y < dist { (dist - y, dist + y) } else { (y - dist, dist * 3 - y) };
            for x in xs..=xe {
                let item = &mut qslice[idx];
                item.mn[4] = x + y * (dist * 2 + 1);
                item.mapx = x;
                item.mapy = y;
                mtos(x, y, &mut item.cx, &mut item.cy);
                idx += 1;
            }
        }

        let t = crate::util::ticks_ms();
        qslice[..i].sort_unstable_by(|a, b| {
            let ord = quick_qcmp(
                a as *const CQuick as *const c_void,
                b as *const CQuick as *const c_void,
            );
            ord.cmp(&0)
        });
        crate::log_note!(
            "quicktime sort={:.2}",
            crate::util::ticks_ms().wrapping_sub(t) as f64 / 1000.0,
        );

        let t = crate::util::ticks_ms();
        // Direct O(1) `(mapx, mapy) -> qi` lookup replaces the legacy O(N^2) linear neighbor scan.
        let mut pos_to_qi = vec![i; MAP_CELLS];
        for (qi, item) in qslice[..i].iter().enumerate() {
            let cell = (item.mapx as usize) + (item.mapy as usize) * MAPDX;
            if cell < MAP_CELLS {
                pos_to_qi[cell] = qi;
            }
        }
        let cnt = (i * 9) as i32;
        let max_coord = dist * 2;
        for qi in 0..i {
            let cur_x = qslice[qi].mapx;
            let cur_y = qslice[qi].mapy;
            for y in -1i32..=1 {
                for x in -1i32..=1 {
                    let nx = cur_x + x;
                    let ny = cur_y + y;
                    let found = if (0..=max_coord).contains(&nx) && (0..=max_coord).contains(&ny) {
                        pos_to_qi[(nx as usize) + (ny as usize) * MAPDX]
                    } else {
                        i
                    };
                    let slot = ((x + 1) + (y + 1) * 3) as usize;
                    if found == i {
                        qslice[qi].mn[slot] = 0;
                        qslice[qi].qi[slot] = i as i32;
                    } else {
                        qslice[qi].mn[slot] = qslice[found].mn[4];
                        qslice[qi].qi[slot] = found as i32;
                    }
                }
            }
        }
        crate::log_note!(
            "quicktime find={:.2} (cnt={})",
            crate::util::ticks_ms().wrapping_sub(t) as f64 / 1000.0,
            cnt,
        );

        for y in -1i32..=1 {
            for x in -1i32..=1 {
                let slot = ((x + 1) + (y + 1) * 3) as usize;
                qslice[i].mn[slot] = 0;
                qslice[i].qi[slot] = i as i32;
            }
        }
    }
}

#[cfg(test)]
#[path = "display_list_tests.rs"]
mod tests;
