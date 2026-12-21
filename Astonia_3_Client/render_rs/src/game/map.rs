//! Map lighting, sprite assignment, wall-cut, straight-edge, sink, and friendly-char helpers.
//! Direct ABI-compatible port of the map analysis section in `Astonia_3_Client/moac/game.c`.

use crate::display::text::{dd_drawtext};
use crate::game::display_list::{make_quick, DL_BUF};
use crate::gui::state::{GUI_COLORS, GUI_CFG};
use crate::app::{APP};
use crate::net::{WORLD};
use std::ffi::c_char;

use crate::sprite::{is_cut_sprite, is_door_sprite, trans_asprite, trans_csprite};
use crate::net::server_map::CMap;

const DIST: usize = crate::net::server_map::DIST;
const MAPDX: usize = DIST * 2 + 1; // 73
const MAPDY: usize = DIST * 2 + 1; // 73
const MAP_CELLS: usize = MAPDX * MAPDY;
const CENTER_MN: usize = (MAPDX / 2) + (MAPDY / 2) * MAPDX;
const MAXCHARS: usize = 2048;

const CMF_LIGHT: u32 = 1 + 2 + 4 + 8;
const CMF_VISIBLE: u32 = 16;

const MMF_SIGHTBLOCK: i32 = 1 << 1;
const MMF_DOOR: i32 = 1 << 2;
const MMF_CUT: i32 = 1 << 3;
const MMF_STRAIGHT_T: i32 = 1 << 5;
const MMF_STRAIGHT_B: i32 = 1 << 6;
const MMF_STRAIGHT_L: i32 = 1 << 7;
const MMF_STRAIGHT_R: i32 = 1 << 8;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CQuick {
    pub mn: [i32; 9],
    pub qi: [i32; 9],
    pub mapx: i32,
    pub mapy: i32,
    pub cx: i32,
    pub cy: i32,
}

const _: () = assert!(std::mem::size_of::<CQuick>() == 88);


pub fn hd_is_friendly_char(mn: i32) -> i32 {
    if mn < 0 || (mn as usize) >= MAP_CELLS {
        return 0;
    }
    unsafe {
        let idx = mn as usize;
        let cn = (*(&raw const WORLD.map))[idx].cn as usize;
        if cn < 1 || cn >= MAXCHARS {
            return 0;
        }
        if idx == CENTER_MN {
            return 1;
        }
        let p = &(*(&raw const WORLD.player))[cn];
        if p.pk_status >= 1 {
            return 1;
        }
        let name_len = p.name.iter().position(|&b| b == 0).unwrap_or(p.name.len());
        if p.name[..name_len].windows(9).any(|w| w == b"Companion") {
            return 1;
        }
        0
    }
}

pub fn set_map_lights(cmap: *mut CMap) {
    if cmap.is_null() {
        return;
    }
    unsafe {
        let qptr = (&mut (*(&raw mut DL_BUF.quick_vec))).as_mut_ptr();
        let mq = DL_BUF.maxquick.max(0) as usize;
        let red_light = APP.reduce_light != 0;
        if qptr.is_null() {
            return;
        }
        let cells = std::slice::from_raw_parts_mut(cmap, MAP_CELLS);
        let qslice = std::slice::from_raw_parts(qptr, mq);

        for q in qslice {
            let mn = q.mn[4] as usize;
            if (cells[mn].flags & CMF_VISIBLE) == 0 {
                cells[mn].rlight = 0;
                continue;
            }

            cells[mn].value = 0;
            let raw_l = (cells[mn].flags & CMF_LIGHT) as i32;
            let mut rl = if raw_l == 15 {
                15
            } else if red_light {
                (raw_l / 4) * 4
            } else {
                raw_l
            };

            if rl != 15 {
                rl = rl.clamp(0, 14);
            }
            cells[mn].mmf = 0;

            if rl == 15 {
                for &ni in &[1usize, 3, 5, 7] {
                    let nb = &cells[q.mn[ni] as usize];
                    if (nb.flags & CMF_VISIBLE) != 0 {
                        rl = rl.min((nb.flags & CMF_LIGHT) as i32);
                    }
                }
                if rl == 15 {
                    for &ni in &[0usize, 2, 6, 8] {
                        let nb = &cells[q.mn[ni] as usize];
                        if (nb.flags & CMF_VISIBLE) != 0 {
                            rl = rl.min((nb.flags & CMF_LIGHT) as i32);
                        }
                    }
                    if rl == 15 {
                        cells[mn].rlight = 0;
                        continue;
                    }
                }
                cells[mn].mmf |= MMF_SIGHTBLOCK;
            }

            cells[mn].rlight = (15 - rl) as i8;
        }
    }
}

pub fn set_map_sprites(cmap: *mut CMap, attick: i32) {
    if cmap.is_null() {
        return;
    }
    unsafe {
        let qptr = (&mut (*(&raw mut DL_BUF.quick_vec))).as_mut_ptr();
        let mq = DL_BUF.maxquick.max(0) as usize;
        if qptr.is_null() {
            return;
        }
        let cells = std::slice::from_raw_parts_mut(cmap, MAP_CELLS);
        let qslice = std::slice::from_raw_parts(qptr, mq);

        for q in qslice {
            let mn = q.mn[4] as usize;
            let cell = &mut cells[mn];
            if cell.rlight == 0 {
                continue;
            }

            if cell.gsprite != 0 {
                let s = &mut cell.rg;
                s.sprite = trans_asprite(
                    mn as i32,
                    cell.gsprite as i32,
                    attick,
                    &mut s.scale,
                    &mut s.cr,
                    &mut s.cg,
                    &mut s.cb,
                    &mut s.light,
                    &mut s.sat,
                    &mut s.c1,
                    &mut s.c2,
                    &mut s.c3,
                    &mut s.shine,
                ) as u32;
            } else {
                cell.rg.sprite = 0;
            }

            if cell.fsprite != 0 {
                let s = &mut cell.rf;
                s.sprite = trans_asprite(
                    mn as i32,
                    cell.fsprite as i32,
                    attick,
                    &mut s.scale,
                    &mut s.cr,
                    &mut s.cg,
                    &mut s.cb,
                    &mut s.light,
                    &mut s.sat,
                    &mut s.c1,
                    &mut s.c2,
                    &mut s.c3,
                    &mut s.shine,
                ) as u32;
            } else {
                cell.rf.sprite = 0;
            }

            if cell.gsprite2 != 0 {
                let s = &mut cell.rg2;
                s.sprite = trans_asprite(
                    mn as i32,
                    cell.gsprite2 as i32,
                    attick,
                    &mut s.scale,
                    &mut s.cr,
                    &mut s.cg,
                    &mut s.cb,
                    &mut s.light,
                    &mut s.sat,
                    &mut s.c1,
                    &mut s.c2,
                    &mut s.c3,
                    &mut s.shine,
                ) as u32;
            } else {
                cell.rg2.sprite = 0;
            }

            if cell.fsprite2 != 0 {
                let s = &mut cell.rf2;
                s.sprite = trans_asprite(
                    mn as i32,
                    cell.fsprite2 as i32,
                    attick,
                    &mut s.scale,
                    &mut s.cr,
                    &mut s.cg,
                    &mut s.cb,
                    &mut s.light,
                    &mut s.sat,
                    &mut s.c1,
                    &mut s.c2,
                    &mut s.c3,
                    &mut s.shine,
                ) as u32;
            } else {
                cell.rf2.sprite = 0;
            }

            if cell.isprite != 0 {
                let s = &mut cell.ri;
                s.sprite = trans_asprite(
                    mn as i32,
                    cell.isprite as i32,
                    attick,
                    &mut s.scale,
                    &mut s.cr,
                    &mut s.cg,
                    &mut s.cb,
                    &mut s.light,
                    &mut s.sat,
                    &mut s.c1,
                    &mut s.c2,
                    &mut s.c3,
                    &mut s.shine,
                ) as u32;
                if cell.ic1 != 0 || cell.ic2 != 0 || cell.ic3 != 0 {
                    cell.ri.c1 = cell.ic1;
                    cell.ri.c2 = cell.ic2;
                    cell.ri.c3 = cell.ic3;
                }
                if is_door_sprite(cell.ri.sprite as i32) != 0 {
                    cell.mmf |= MMF_DOOR;
                }
            } else {
                cell.ri.sprite = 0;
            }

            if cell.csprite != 0 {
                trans_csprite(mn as i32, cmap, attick);
            }
        }
    }
}

#[inline]
fn is_cut_blocker(spr: u32) -> bool {
    let c = is_cut_sprite(spr as i32);
    c > 0 && (c.abs() as u32) != spr
}

pub fn set_map_cut(cmap: *mut CMap) {
    if cmap.is_null() {
        return;
    }
    unsafe {
        let qptr = (&mut (*(&raw mut DL_BUF.quick_vec))).as_mut_ptr();
        let mq = DL_BUF.maxquick.max(0) as usize;
        let do_allcut = GUI_CFG.allcut != 0;
        if qptr.is_null() {
            return;
        }
        let cells = std::slice::from_raw_parts_mut(cmap, MAP_CELLS);
        let qall = std::slice::from_raw_parts(qptr, mq + 1);
        let qslice = &qall[..mq];

        for q in qslice {
            let mn = q.mn[3] as usize;
            let mn2 = if mn != 0 {
                qall[q.qi[0] as usize].mn[0] as usize
            } else {
                0
            };

            let blocked_1 = mn == 0
                || cells[mn].rlight == 0
                || is_cut_blocker(cells[mn].rf.sprite)
                || is_cut_blocker(cells[mn].rf2.sprite)
                || is_cut_blocker(cells[mn].ri.sprite);
            let blocked_2 = mn2 == 0
                || cells[mn2].rlight == 0
                || is_cut_blocker(cells[mn2].rf.sprite)
                || is_cut_blocker(cells[mn2].rf2.sprite)
                || is_cut_blocker(cells[mn2].ri.sprite);

            if blocked_1 && blocked_2 {
                continue;
            }
            cells[q.mn[4] as usize].mmf |= MMF_CUT;
        }

        for q in qslice {
            let c4 = q.mn[4] as usize;
            if !do_allcut && (cells[c4].mmf & MMF_CUT) == 0 {
                continue;
            }
            let c1 = q.mn[1] as usize;
            let c3 = q.mn[3] as usize;
            if is_cut_sprite(cells[c4].rf.sprite as i32) < 0
                && (((cells[c1].mmf & MMF_CUT) == 0 && is_cut_sprite(cells[c1].rf.sprite as i32) != 0)
                    || ((cells[c3].mmf & MMF_CUT) == 0
                        && is_cut_sprite(cells[c3].rf.sprite as i32) != 0))
            {
                continue;
            }

            let tmp = is_cut_sprite(cells[c4].rf.sprite as i32).abs() as u32;
            if tmp != cells[c4].rf.sprite {
                cells[c4].rf.sprite = tmp;
            }
            let tmp = is_cut_sprite(cells[c4].rf2.sprite as i32).abs() as u32;
            if tmp != cells[c4].rf2.sprite {
                cells[c4].rf2.sprite = tmp;
            }
            let tmp = is_cut_sprite(cells[c4].ri.sprite as i32).abs() as u32;
            if tmp != cells[c4].ri.sprite {
                cells[c4].ri.sprite = tmp;
            }
        }
    }
}

pub fn set_map_straight(cmap: *mut CMap) {
    if cmap.is_null() {
        return;
    }
    unsafe {
        let qptr = (&mut (*(&raw mut DL_BUF.quick_vec))).as_mut_ptr();
        let mq = DL_BUF.maxquick.max(0) as usize;
        if qptr.is_null() {
            return;
        }
        let cells = std::slice::from_raw_parts_mut(cmap, MAP_CELLS);
        let qslice = std::slice::from_raw_parts(qptr, mq);

        for q in qslice {
            let mn = q.mn[4] as usize;
            if cells[mn].rlight == 0 {
                continue;
            }

            let nb = |idx: usize| -> (i8, bool) {
                let mna = q.mn[idx] as usize;
                if mna != 0 {
                    (cells[mna].rlight, (cells[mna].mmf & MMF_SIGHTBLOCK) != 0)
                } else {
                    (0, false)
                }
            };
            let (vl, wl) = nb(3);
            let (vr, wr) = nb(5);
            let (vt, wt) = nb(1);
            let (vb, wb) = nb(7);

            if (cells[mn].mmf & MMF_SIGHTBLOCK) == 0 {
                if (vl == 0 || wl) && (vb == 0 || wb) && vt != 0 && vr != 0 && (!wl || !wb) {
                    cells[mn].mmf |= MMF_STRAIGHT_L;
                }
                if vl != 0 && vb != 0 && (vt == 0 || wt) && (vr == 0 || wr) && (!wt || !wr) {
                    cells[mn].mmf |= MMF_STRAIGHT_R;
                }
                if (vl == 0 || wl) && vb != 0 && (vt == 0 || wt) && vr != 0 && (!wl || !wt) {
                    cells[mn].mmf |= MMF_STRAIGHT_T;
                }
                if vl != 0 && (vb == 0 || wb) && vt != 0 && (vr == 0 || wr) && (!wb || !wr) {
                    cells[mn].mmf |= MMF_STRAIGHT_B;
                }
            } else {
                if vt == 0 && vr == 0 && !(wl && wb) {
                    cells[mn].mmf |= MMF_STRAIGHT_R;
                }
                if vb == 0 && vl == 0 && !(wr && wt) {
                    cells[mn].mmf |= MMF_STRAIGHT_L;
                }
            }
        }
    }
}

pub fn set_map_values(cmap: *mut CMap, attick: i32) {
    set_map_lights(cmap);
    set_map_sprites(cmap, attick);
    set_map_cut(cmap);
    set_map_straight(cmap);
}

pub fn get_sink(mn: i32, cmap: *const CMap) -> i32 {
    if cmap.is_null() || mn < 0 || (mn as usize) >= MAP_CELLS {
        return 0;
    }
    unsafe {
        let idx = mn as usize;
        let x = (*cmap.add(idx)).xadd as i32;
        let y = (*cmap.add(idx)).yadd as i32;
        let base_sink = (*cmap.add(idx)).sink as i32;
        if x == 0 && y == 0 {
            return base_sink;
        }

        let xp = idx % MAPDX;
        let yp = idx / MAPDX;
        let mut tot = 0i32;
        let mut mn2: Option<usize> = None;

        if x > 0 && y == 0 && xp < MAPDX - 1 { tot = 40; mn2 = Some(idx - MAPDX + 1); }
        if x < 0 && y == 0 && xp > 0         { tot = 40; mn2 = Some(idx + MAPDX - 1); }
        if x == 0 && y > 0 && yp < MAPDY - 1 { tot = 20; mn2 = Some(idx + MAPDX + 1); }
        if x == 0 && y < 0 && yp > 0         { tot = 20; mn2 = Some(idx - MAPDX - 1); }

        if x > 0 && y > 0 && xp < MAPDX - 1 && yp < MAPDY - 1 { tot = 30; mn2 = Some(idx + 1); }
        if x > 0 && y < 0 && xp < MAPDY - 1 && yp > 0         { tot = 30; mn2 = Some(idx - MAPDX); }
        if x < 0 && y > 0 && xp > 0 && yp < MAPDY - 1         { tot = 30; mn2 = Some(idx + MAPDX); }
        if x < 0 && y < 0 && xp > 0 && yp > 0                 { tot = 30; mn2 = Some(idx - 1); }

        let Some(n2) = mn2 else {
            return base_sink;
        };
        let n2_sink = (*cmap.add(n2)).sink as i32;
        let ax = x.abs();
        let ay = y.abs();
        (base_sink * (tot - ax - ay) + n2_sink * (ax + ay)) / tot
    }
}

pub fn display_pents() {
    const DD_SMALL: i32 = 8;
    const DD_FRAME: i32 = 16;
    unsafe {
        let rows = &*(&raw const WORLD.pent_str);
        for (n, row) in rows.iter().enumerate() {
            let col = match row[0] {
                b'0' => GUI_COLORS.gray,
                b'1' => GUI_COLORS.red,
                b'2' => GUI_COLORS.green,
                b'3' => GUI_COLORS.blue,
                _ => continue,
            };
            dd_drawtext(
                600,
                350 + (n as i32) * 10,
                col,
                DD_SMALL | DD_FRAME,
                row.as_ptr().add(1) as *const c_char,
            );
        }
    }
}

pub fn quick_qcmp(va: *const std::ffi::c_void, vb: *const std::ffi::c_void) -> i32 {
    if va.is_null() || vb.is_null() {
        return 0;
    }
    unsafe {
        let a = &*(va as *const CQuick);
        let b = &*(vb as *const CQuick);
        let sa = a.mapx + a.mapy;
        let sb = b.mapx + b.mapy;
        if sa < sb {
            -1
        } else if sa > sb {
            1
        } else {
            a.mapx - b.mapx
        }
    }
}

pub fn init_game() {
    make_quick(1);
}


