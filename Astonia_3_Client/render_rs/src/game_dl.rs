//! Drawlist management, sorting, RT/minimap grid builder, prefetching, and quick-grid builder.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/game.c`.

use std::ffi::{c_char, c_void};
use std::io::Write;
use std::ptr;

use crate::game_map::{quick_qcmp, CQuick};
use crate::game_ui::CDl;
use crate::sv_map::CMap;

const DIST: i32 = 36;
const MAPDX: usize = (DIST as usize) * 2 + 1;
const MAPDY: usize = (DIST as usize) * 2 + 1;
const MAP_CELLS: usize = MAPDX * MAPDY;

const FDX: i32 = 40;
const FDY: i32 = 20;
const MAXSPRITE: i32 = 250000;

const MEM_DL: i32 = 4;
const MEM_GAME: i32 = 10;
const MEM_EDIT: i32 = 11;

const CMF_LIGHT: u32 = 1 + 2 + 4 + 8;
const CMF_VISIBLE: u32 = 16;
const CMF_TAKE: u32 = 32;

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

#[inline]
const fn irgb(r: i32, g: i32, b: i32) -> usize {
    (((r) << 10) | ((g) << 5) | (b)) as usize
}

// Shared performance / target-lock / drawlist / quick-grid globals
#[no_mangle]
pub static mut fsprite_cnt: i32 = 0;
#[no_mangle]
pub static mut f2sprite_cnt: i32 = 0;
#[no_mangle]
pub static mut gsprite_cnt: i32 = 0;
#[no_mangle]
pub static mut g2sprite_cnt: i32 = 0;
#[no_mangle]
pub static mut isprite_cnt: i32 = 0;
#[no_mangle]
pub static mut csprite_cnt: i32 = 0;
#[no_mangle]
pub static mut qs_time: i32 = 0;
#[no_mangle]
pub static mut dg_time: i32 = 0;
#[no_mangle]
pub static mut ds_time: i32 = 0;

#[no_mangle]
pub static mut hd_player_frozen: i32 = 0;
#[no_mangle]
pub static mut hd_lock_type: i32 = 0;
#[no_mangle]
pub static mut hd_lock_cn: u32 = 0;
#[no_mangle]
pub static mut hd_lock_wx: i32 = 0;
#[no_mangle]
pub static mut hd_lock_wy: i32 = 0;

#[no_mangle]
pub static mut dllist: *mut CDl = ptr::null_mut();
#[no_mangle]
pub static mut dlsort: *mut *mut CDl = ptr::null_mut();
#[no_mangle]
pub static mut dlused: i32 = 0;
#[no_mangle]
pub static mut dlmax: i32 = 0;
#[no_mangle]
pub static mut stat_dlsortcalls: i32 = 0;
#[no_mangle]
pub static mut stat_dlused: i32 = 0;

#[no_mangle]
pub static mut quick: *mut CQuick = ptr::null_mut();
#[no_mangle]
pub static mut maxquick: i32 = 0;

static mut RT_GRID: [u8; MAP_CELLS * 4] = [0u8; MAP_CELLS * 4];

extern "C" {
    static map: [CMap; MAP_CELLS];
    static quit: i32;
    static originx: i32;
    static originy: i32;
    static mapaddx: i32;
    static mapaddy: i32;
    static mapoffx: i32;
    static mapoffy: i32;
    static x_offset: i32;
    static y_offset: i32;
    static clipsx: i32;
    static clipsy: i32;
    static clipex: i32;
    static clipey: i32;
    static XRES: i32;
    static YRES: i32;
    static xres: i32;

    // Editor globals used only when make_quick(0) is called
    static editor: i32;
    static winxres: i32;
    static winyres: i32;
    static mut emapdx: i32;
    static mut emapdy: i32;
    static mut emap: *mut CMap;

    fn xrealloc(ptr: *mut c_void, size: i32, typ: i32) -> *mut c_void;
    fn GetTickCount() -> u32;
    fn mtos(mapx: i32, mapy: i32, scrx: *mut i32, scry: *mut i32);
    fn set_mapoff(offx: i32, offy: i32, dx: i32, dy: i32);
    fn set_mapadd(addx: i32, addy: i32);

    fn dd_pixel(x: i32, y: i32, color: i32);
    fn dd_copysprite_fx(ddfx: *mut crate::game_ui::CDdfx, x: i32, y: i32) -> i32;
    fn dd_display_strike(x1: i32, y1: i32, x2: i32, y2: i32);
    fn dd_display_pulseback(x1: i32, y1: i32, x2: i32, y2: i32);
    fn dd_drawtext(sx: i32, sy: i32, color: u16, flags: i32, text: *const c_char) -> i32;
    fn dd_draw_bless(x: i32, y: i32, ticker: i32, strength: i32, front: i32);
    fn dd_draw_potion(x: i32, y: i32, ticker: i32, strength: i32, front: i32);
    fn dd_draw_rain(x: i32, y: i32, ticker: i32, strength: i32, front: i32);
    fn dd_draw_curve(x: i32, y: i32, nr: i32, size: i32, color: i32);
    fn dd_lock_ptr() -> *mut u16;
    fn dd_unlock_ptr() -> i32;

    fn pre_add(
        attick: i32,
        sprite: i32,
        sink: i8,
        freeze: u8,
        grid: u8,
        scale: u8,
        cr: i8,
        cg: i8,
        cb: i8,
        light: i8,
        sat: i8,
        c1: i32,
        c2: i32,
        c3: i32,
        shine: i32,
        ml: i8,
        ll: i8,
        rl: i8,
        ul: i8,
        dl: i8,
    );

    fn sound_mood();

    fn hd_minimap_clear();
    fn hd_minimap_dot(gx: i32, gy: i32, kind: i32);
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
    fn hd_update_rt_grid(
        grid: *const u8,
        w: i32,
        h: i32,
        offx: f32,
        offy: f32,
        ox: i32,
        oy: i32,
    );
    fn hd_set_sprite_highlight(hl: i32);
    fn hd_draw_shadow(
        x: f32,
        y: f32,
        rx: f32,
        ry: f32,
        alpha: f32,
        x_off: i32,
        y_off: i32,
        csx: i32,
        csy: i32,
        cex: i32,
        cey: i32,
    );
}

#[no_mangle]
pub extern "C" fn dl_next() -> *mut CDl {
    unsafe {
        if dlused == dlmax {
            let rem = dllist;
            let new_cap = (dlmax as usize) + DL_STEP;
            dllist = xrealloc(
                dllist as *mut c_void,
                (new_cap * std::mem::size_of::<CDl>()) as i32,
                MEM_DL,
            ) as *mut CDl;
            dlsort = xrealloc(
                dlsort as *mut c_void,
                (new_cap * std::mem::size_of::<*mut CDl>()) as i32,
                MEM_DL,
            ) as *mut *mut CDl;
            let diff = (dllist as *mut u8).offset_from(rem as *mut u8);
            for d in 0..(dlmax as usize) {
                let p = (*dlsort.add(d)) as *mut u8;
                *dlsort.add(d) = p.offset(diff) as *mut CDl;
            }
            for d in (dlmax as usize)..new_cap {
                *dlsort.add(d) = dllist.add(d);
            }
            dlmax += DL_STEP as i32;
        } else if dlused > dlmax {
            crate::log_fail!("dlused normally shouldn't exceed dlmax - the error is somewhere else ;-)");
            return *dlsort.add((dlused - 1) as usize);
        }

        dlused += 1;
        let slot = *dlsort.add((dlused - 1) as usize);
        ptr::write_bytes(slot, 0, 1);

        if dlused % 16 == 0 {
            (*slot).call = DLC_DUMMY;
            return dl_next();
        }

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
        slot
    }
}

#[no_mangle]
pub extern "C" fn dl_next_set(
    layer: i32,
    sprite: i32,
    scrx: i32,
    scry: i32,
    light: i32,
) -> *mut CDl {
    unsafe {
        if sprite > MAXSPRITE || sprite < 0 {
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

#[no_mangle]
pub extern "C" fn dl_call_shadow(
    layer: i32,
    x: i32,
    y: i32,
    rx: i32,
    ry: i32,
    alpha100: i32,
) -> *mut CDl {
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

#[no_mangle]
pub extern "C" fn dl_call_strike(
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

#[no_mangle]
pub extern "C" fn dl_call_pulseback(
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

#[no_mangle]
pub extern "C" fn dl_call_bless(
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

#[no_mangle]
pub extern "C" fn dl_call_pulse(
    layer: i32,
    x: i32,
    y: i32,
    nr: i32,
    size: i32,
    color: i32,
) -> *mut CDl {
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

#[no_mangle]
pub extern "C" fn dl_call_potion(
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

#[no_mangle]
pub extern "C" fn dl_call_rain(layer: i32, mut x: i32, y: i32, nr: i32, color: i32) -> *mut CDl {
    unsafe {
        x += ((nr / 30) % 30) + 15;
        let sy = y + ((nr / 330) % 20) + 10;
        let ry = sy - ((nr * 2) % 60) - 60;

        let dl = dl_next();
        (*dl).call = DLC_PIXEL;
        (*dl).layer = layer;
        (*dl).call_x1 = x;
        (*dl).call_y1 = ry;
        (*dl).call_x2 = color;
        (*dl).x = x;
        (*dl).y = sy;
        dl
    }
}

#[no_mangle]
pub extern "C" fn dl_call_rain2(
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

#[no_mangle]
pub extern "C" fn dl_call_number(layer: i32, x: i32, y: i32, nr: i32) -> *mut CDl {
    unsafe {
        let dl = dl_next();
        (*dl).call = DLC_NUMBER;
        (*dl).layer = layer;
        (*dl).call_x1 = x;
        (*dl).call_y1 = y;
        (*dl).call_x2 = nr;
        dl
    }
}

#[no_mangle]
pub extern "C" fn dl_autogrid() -> *mut CDl {
    unsafe {
        let dl = dl_next();
        let mut dllast = *dlsort.add((dlused - 1) as usize);
        if (*dllast).call == DLC_DUMMY {
            dllast = *dlsort.add((dlused - 2) as usize);
        }
        ptr::copy_nonoverlapping(dllast, dl, 1);

        if ((mapaddx + mapaddy + (*dllast).x + (*dllast).y) & 1) != 0 {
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

#[no_mangle]
pub extern "C" fn dl_qcmp(ca: *const c_void, cb: *const c_void) -> i32 {
    unsafe {
        stat_dlsortcalls += 1;
        let a = &**(ca as *const *const CDl);
        let b = &**(cb as *const *const CDl);

        if a.call == DLC_DUMMY && b.call == DLC_DUMMY {
            return 0;
        }
        if a.call == DLC_DUMMY {
            return -1;
        }
        if b.call == DLC_DUMMY {
            return 1;
        }
        let diff = a.layer - b.layer;
        if diff != 0 {
            return diff;
        }
        let diff = a.y - b.y;
        if diff != 0 {
            return diff;
        }
        let diff = a.x - b.x;
        if diff != 0 {
            return diff;
        }
        a.ddfx.sprite - b.ddfx.sprite
    }
}

#[no_mangle]
pub extern "C" fn draw_pixel(x: i32, y: i32, color: i32) {
    unsafe {
        dd_pixel(x, y, color);
    }
}

#[no_mangle]
pub extern "C" fn dl_play() {
    unsafe {
        let start = GetTickCount();
        let map_cells = &*(&raw const map);
        let rt_grid = &mut *(&raw mut RT_GRID);
        let mut map_torches = 0i32;

        hd_minimap_clear();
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

                if vis && occ == 0 {
                    let gs = cell.gsprite as i32;
                    let ris = cell.ri.sprite as i32;

                    if cell.csprite != 0 && !(gx == MAPDX / 2 && gy == MAPDY / 2) {
                        let dot_kind = if cell.action >= 4 && cell.action <= 15 {
                            2
                        } else {
                            1
                        };
                        hd_minimap_dot(gx as i32, gy as i32, dot_kind);
                    } else if cell.isprite != 0 && (cell.flags & CMF_TAKE) != 0 {
                        hd_minimap_dot(gx as i32, gy as i32, 3);
                    } else if cell.isprite != 0 && (ris == 50491 || ris == 50492 || ris == 50493) {
                        hd_minimap_dot(gx as i32, gy as i32, 4);
                    }

                    if cell.isprite != 0 && ris == 50491 {
                        er = 255;
                        eg = 60;
                        eb = 45;
                    } else if cell.isprite != 0 && ris == 50492 {
                        er = 60;
                        eg = 255;
                        eb = 90;
                    } else if cell.isprite != 0 && ris == 50493 {
                        er = 70;
                        eg = 155;
                        eb = 255;
                    } else if (14353..=14368).contains(&gs) || (12163..=12166).contains(&gs) {
                        er = 255;
                        eg = 100;
                        eb = 22;
                    } else if rl >= 11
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
                        if rl >= n1 && rl >= n2 && rl >= n3 && rl >= n4 && (rl * 4 - nsum) >= 5 {
                            er = 255;
                            eg = 172;
                            eb = 78;
                            if map_torches < 22
                                && (gx as i32 - (MAPDX as i32) / 2).abs() <= 18
                                && (gy as i32 - (MAPDY as i32) / 2).abs() <= 18
                            {
                                let mut sx = 0i32;
                                let mut sy = 0i32;
                                mtos(gx as i32, gy as i32, &mut sx, &mut sy);
                                hd_add_light(
                                    sx as f32,
                                    (sy - 14) as f32,
                                    x_offset,
                                    145.0,
                                    1.0,
                                    0.66,
                                    0.28,
                                    0.52,
                                    0.75,
                                );
                                map_torches += 1;
                            }
                        }
                    }

                    if (er | eg | eb) != 0
                        && map_torches < 26
                        && (gx as i32 - (MAPDX as i32) / 2).abs() <= 18
                        && (gy as i32 - (MAPDY as i32) / 2).abs() <= 18
                    {
                        if cell.isprite != 0 && (ris == 50491 || ris == 50492 || ris == 50493) {
                            let mut sx = 0i32;
                            let mut sy = 0i32;
                            mtos(gx as i32, gy as i32, &mut sx, &mut sy);
                            hd_add_light(
                                sx as f32,
                                (sy - 16) as f32,
                                x_offset,
                                150.0,
                                er as f32 / 255.0,
                                eg as f32 / 255.0,
                                eb as f32 / 255.0,
                                0.68,
                                0.35,
                            );
                            map_torches += 1;
                        } else if ((14353..=14368).contains(&gs) || (12163..=12166).contains(&gs))
                            && ((gx + gy) % 3 == 0)
                        {
                            let mut sx = 0i32;
                            let mut sy = 0i32;
                            mtos(gx as i32, gy as i32, &mut sx, &mut sy);
                            hd_add_light(
                                sx as f32,
                                (sy - 6) as f32,
                                x_offset,
                                120.0,
                                1.0,
                                0.38,
                                0.08,
                                0.40,
                                0.85,
                            );
                            hd_add_distortion(
                                sx as f32,
                                (sy - 10) as f32,
                                x_offset,
                                62.0,
                                0.90,
                                1,
                            );
                            map_torches += 1;
                        }
                    }
                }

                rt_grid[idx] = er;
                rt_grid[idx + 1] = eg;
                rt_grid[idx + 2] = eb;
                rt_grid[idx + 3] = occ;
            }
        }

        hd_update_rt_grid(
            rt_grid.as_ptr(),
            MAPDX as i32,
            MAPDY as i32,
            (mapoffx + mapaddx) as f32,
            (mapoffy + mapaddy) as f32,
            originx,
            originy,
        );

        hd_add_light(
            400.0,
            (258 - y_offset / 2) as f32,
            x_offset,
            155.0,
            1.0,
            0.78,
            0.52,
            0.28,
            0.25,
        );

        stat_dlsortcalls = 0;
        stat_dlused = dlused;

        if dlused > 1 && !dlsort.is_null() {
            let slice = std::slice::from_raw_parts_mut(dlsort, dlused as usize);
            slice.sort_unstable_by(|pa, pb| {
                stat_dlsortcalls += 1;
                let a = &**pa;
                let b = &**pb;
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
        qs_time += GetTickCount().wrapping_sub(start) as i32;

        let mut num_buf = [0u8; 32];
        for d in 0..dlused {
            if quit != 0 {
                break;
            }
            sound_mood();

            let item = *dlsort.add(d as usize);
            if (*item).call == 0 {
                crate::hd_underwater_flag =
                    if (*item).ddfx.cb >= 80 && (*item).ddfx.sat >= 10 {
                        1
                    } else {
                        0
                    };
                hd_set_sprite_highlight((*item).highlight as i32);
                dd_copysprite_fx(&mut (*item).ddfx, (*item).x, (*item).y - (*item).h);
                crate::hd_underwater_flag = 0;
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
                            x_offset,
                            y_offset,
                            clipsx,
                            clipsy,
                            clipex,
                            clipey,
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
                            (*item).call_x3,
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

        dlused = 0;
    }
}

#[no_mangle]
pub extern "C" fn dl_prefetch(attick: i32) {
    unsafe {
        for d in 0..dlused {
            if quit != 0 {
                break;
            }
            let item = *dlsort.add(d as usize);
            if (*item).call == 0 {
                let fx = &(*item).ddfx;
                pre_add(
                    attick,
                    fx.sprite,
                    fx.sink,
                    fx.freeze as u8,
                    fx.grid as u8,
                    fx.scale,
                    fx.cr,
                    fx.cg,
                    fx.cb,
                    fx.clight,
                    fx.sat,
                    fx.c1 as i32,
                    fx.c2 as i32,
                    fx.c3 as i32,
                    fx.shine as i32,
                    fx.ml,
                    fx.ll,
                    fx.rl,
                    fx.ul,
                    fx.dl,
                );
            }
        }
        dlused = 0;
    }
}

#[inline]
unsafe fn safepix(ptr: *mut u16, x: i32, y: i32, irgb_val: usize) {
    if x < 0 || y < 0 || x >= XRES || y >= YRES {
        return;
    }
    let pal = std::slice::from_raw_parts(crate::dd_cache::rgb2scr, 32768);
    *ptr.add((x + y * xres) as usize) = pal[irgb_val];
}

#[no_mangle]
pub extern "C" fn display_quick(q: i32) {
    unsafe {
        let sx = XRES / 2;
        let sy = YRES / 2;
        let ptr = dd_lock_ptr();
        if ptr.is_null() || quick.is_null() || maxquick <= 0 {
            return;
        }
        let qslice = std::slice::from_raw_parts(quick, (maxquick + 1) as usize);
        for (i, item) in qslice.iter().enumerate() {
            let r = (i as i32) * 31 / maxquick;
            let g = 15;
            let b = r;
            safepix(ptr, sx + item.mapx, sy + item.mapy, irgb(r, g, b));
        }
        let center = &qslice[q as usize];
        for ii in 0..9 {
            let nb = &qslice[center.qi[ii] as usize];
            safepix(ptr, sx + nb.mapx, sy + nb.mapy, irgb(31, 31, 31));
        }
        dd_unlock_ptr();
    }
}

#[no_mangle]
pub extern "C" fn make_quick(game: i32) {
    unsafe {
        let mut dist = DIST;
        if game != 0 {
            if editor != 0 {
                return;
            }
            crate::log_note!("make_quick: game");
            set_mapoff(400, 270 - y_offset / 2, MAPDX as i32, MAPDY as i32);
            set_mapadd(0, 0);
        } else {
            crate::log_note!("make_quick: winxres={} winyres={}", winxres, winyres);
            dist = (winxres / FDX).max(winyres / FDY + 5);
            emapdx = 2 * dist + 1;
            emapdy = 2 * dist + 1;
            emap = xrealloc(
                emap as *mut c_void,
                ((emapdx * emapdy) as usize * std::mem::size_of::<CMap>()) as i32,
                MEM_EDIT,
            ) as *mut CMap;
            set_mapoff(
                winxres / 2,
                winyres / 2 + 2 * FDY - 15,
                dist * 2 + 1,
                dist * 2 + 1,
            );
            set_mapadd(0, 0);
        }

        let mut i = 0usize;
        for y in 0..=(dist * 2) {
            let (xs, xe) = if y < dist {
                (dist - y, dist + y)
            } else {
                (y - dist, dist * 3 - y)
            };
            i += (xe - xs + 1) as usize;
        }
        maxquick = i as i32;

        quick = xrealloc(
            quick as *mut c_void,
            ((i + 1) * std::mem::size_of::<CQuick>()) as i32,
            MEM_GAME,
        ) as *mut CQuick;
        let qslice = std::slice::from_raw_parts_mut(quick, i + 1);

        let mut idx = 0usize;
        for y in 0..=(dist * 2) {
            let (xs, xe) = if y < dist {
                (dist - y, dist + y)
            } else {
                (y - dist, dist * 3 - y)
            };
            for x in xs..=xe {
                let item = &mut qslice[idx];
                item.mn[4] = x + y * (dist * 2 + 1);
                item.mapx = x;
                item.mapy = y;
                mtos(x, y, &mut item.cx, &mut item.cy);
                idx += 1;
            }
        }

        let t = GetTickCount();
        qslice[..i].sort_unstable_by(|a, b| {
            let ord = quick_qcmp(
                a as *const CQuick as *const c_void,
                b as *const CQuick as *const c_void,
            );
            ord.cmp(&0)
        });
        crate::log_note!(
            "quicktime sort={:.2}",
            GetTickCount().wrapping_sub(t) as f64 / 1000.0,
        );

        let t = GetTickCount();
        let mut cnt = 0i32;
        for qi in 0..i {
            let cur_x = qslice[qi].mapx;
            let cur_y = qslice[qi].mapy;
            for y in -1i32..=1 {
                for x in -1i32..=1 {
                    let found: usize = if x == 1 || (x == 0 && y == 1) {
                        let mut ii = qi + 1;
                        while ii < i {
                            if cur_x + x == qslice[ii].mapx && cur_y + y == qslice[ii].mapy {
                                break;
                            }
                            cnt += 1;
                            ii += 1;
                        }
                        ii
                    } else if x == -1 || (x == 0 && y == -1) {
                        let mut ii = qi as isize - 1;
                        while ii >= 0 {
                            if cur_x + x == qslice[ii as usize].mapx
                                && cur_y + y == qslice[ii as usize].mapy
                            {
                                break;
                            }
                            cnt += 1;
                            ii -= 1;
                        }
                        if ii == -1 {
                            i
                        } else {
                            ii as usize
                        }
                    } else {
                        qi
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
            GetTickCount().wrapping_sub(t) as f64 / 1000.0,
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
