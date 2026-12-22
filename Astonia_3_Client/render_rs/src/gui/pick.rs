//! Hit-testing (`get_near_*`), scrollbar offset math, skill table construction, and button flags.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use crate::display::window::{VIEW};
use crate::gui::state::{INPUT, GUI_PANEL, GUI_BUFS};

use crate::net::{CON, VITALS, WORLD};
use crate::skill::{skill, skilldesc};
use std::ffi::{c_char, CStr};

use crate::gui::math::{mtos, stom};
use crate::skill::raise_cost;

const DIST: usize = crate::net::server_map::DIST;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;

const LINEHEIGHT: i32 = 10;
const SKLDY: i32 = 16;
const SKLWIDTH: i32 = 145;

const STV_EMPTYLINE: i32 = -1;
const STV_JUSTAVALUE: i32 = -2;

const V_ARMOR: usize = 7;
const V_WEAPON: usize = 8;
const V_LIGHT: usize = 9;
const V_SPEED: usize = 10;
const V_DEMON: usize = 38;
const V_COLD: usize = 41;
const V_PROFBASE: usize = 43;
const V_MAX: usize = 63;

const IF_USE: u32 = 1 << 4;

const MAX_BUT: usize = 86;
const BUT_CON_BEG: usize = 29;
const BUT_CON_END: usize = 44;
const BUT_SCL_UP: usize = 45;
const BUT_SCL_TR: usize = 46;
const BUT_SCL_DW: usize = 47;
const BUT_SCR_UP: usize = 48;
const BUT_SCR_TR: usize = 49;
const BUT_SCR_DW: usize = 50;
const BUT_SKL_BEG: usize = 51;
const BUT_SKL_END: usize = 66;
const BUTF_NOHIT: i32 = 1 << 1;

static ITAB: [i32; V_MAX + 1] = [
    -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 38, 41, 12, 13, 14, 15, 16, 40, 17, 18, 19, 20, 21, 22,
    23, 24, 28, 29, 30, 31, 32, 33, 34, 11, 39, 25, 26, 27, 35, 36, 37, 42, 43, 44, 45, 46, 47, 48,
    49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62,
];

#[repr(C)]
#[allow(dead_code)]
struct CSkillInfo {
    name: [u8; 80],
    base1: i32,
    base2: i32,
    base3: i32,
    cost: i32,
    start: i32,
}


#[inline]
fn mapmn(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= (MAPDX as i32) || y >= (MAPDY as i32) {
        return -1;
    }
    x + y * (MAPDX as i32)
}

pub fn get_near_ground(x: i32, y: i32) -> i32 {
    unsafe {
        let mut mapx = 0i32;
        let mut mapy = 0i32;
        if GUI_PANEL.display_help != 0 || GUI_PANEL.display_quest != 0 {
            stom(x - 110, y, &mut mapx, &mut mapy);
        } else {
            stom(x, y, &mut mapx, &mut mapy);
        }
        mapmn(mapx, mapy)
    }
}

pub fn get_near_item(x: i32, y: i32, flag: u32, small_range: i32) -> i32 {
    unsafe {
        let mut mapx = 0i32;
        let mut mapy = 0i32;
        if GUI_PANEL.display_help != 0 || GUI_PANEL.display_quest != 0 {
            stom(x - 110, y, &mut mapx, &mut mapy);
        } else {
            stom(x, y, &mut mapx, &mut mapy);
        }
        let look = if small_range != 0 { 2 } else { MAPDX as i32 };
        let sx = (mapx - look).max(0);
        let sy = (mapy - look).max(0);
        let ex = (mapx + look).min(MAPDX as i32 - 1);
        let ey = (mapy + look).min(MAPDY as i32 - 1);

        let cells = &*(&raw const WORLD.map);
        let mut nearest = -1i32;
        let mut nearest_dist = 100_000_000.0f64;

        for my in sy..=ey {
            for mx in sx..=ex {
                let mn = mapmn(mx, my);
                if mn < 0 {
                    continue;
                }
                let c = &cells[mn as usize];
                if c.rlight == 0 || (c.flags & flag) == 0 || c.isprite == 0 {
                    continue;
                }
                let mut scrx = 0i32;
                let mut scry = 0i32;
                mtos(mx, my, &mut scrx, &mut scry);
                if GUI_PANEL.display_help != 0 || GUI_PANEL.display_quest != 0 {
                    scrx += 110;
                }
                let dx = (x - scrx) as f64;
                let dy = (y - scry) as f64;
                let dist = dx * dx + dy * dy;
                if dist < nearest_dist {
                    nearest_dist = dist;
                    nearest = mn;
                }
            }
        }
        nearest
    }
}

pub fn get_near_char(x: i32, y: i32) -> i32 {
    unsafe {
        let mut mapx = 0i32;
        let mut mapy = 0i32;
        if GUI_PANEL.display_help != 0 || GUI_PANEL.display_quest != 0 {
            stom(x - 110, y, &mut mapx, &mut mapy);
        } else {
            stom(x, y, &mut mapx, &mut mapy);
        }
        let look = MAPDX as i32;
        let sx = (mapx - look).max(0);
        let sy = (mapy - look).max(0);
        let ex = (mapx + look).min(MAPDX as i32 - 1);
        let ey = (mapy + look).min(MAPDY as i32 - 1);

        let cells = &*(&raw const WORLD.map);
        let mut nearest = -1i32;
        let mut nearest_dist = 100_000_000.0f64;

        for my in sy..=ey {
            for mx in sx..=ex {
                let mn = mapmn(mx, my);
                if mn < 0 {
                    continue;
                }
                let c = &cells[mn as usize];
                if c.rlight == 0 || c.csprite == 0 {
                    continue;
                }
                let mut scrx = 0i32;
                let mut scry = 0i32;
                mtos(mx, my, &mut scrx, &mut scry);
                if GUI_PANEL.display_help != 0 || GUI_PANEL.display_quest != 0 {
                    scrx += 110;
                }
                let dx = (x - scrx) as f64;
                let dy = (y - scry) as f64;
                let dist = dx * dx + dy * dy;
                if dist < nearest_dist {
                    nearest_dist = dist;
                    nearest = mn;
                }
            }
        }
        nearest
    }
}

pub fn get_near_button(x: i32, y: i32) -> i32 {
    unsafe {
        if x < -VIEW.x_offset || y < -VIEW.y_offset || x >= VIEW.XRES - VIEW.x_offset || y >= 600 {
            return -1;
        }
        if (*(&raw const GUI_BUFS.but_vec)).is_empty() {
            return -1;
        }
        // Exact rect hit-tests for Modern HUD Gold & Junk footer buttons
        if crate::RENDER_CFG.modern_hud != 0 && (crate::RENDER_CFG.drawer_mode == 1 || CON.cnt > 0) {
            let ([bx0, by0, _, _], _, _) =
                crate::gui::layout::compute_modern_drawer_rects(VIEW.XRES, VIEW.YRES, VIEW.x_offset, VIEW.y_offset);
            let [gx0, gy0, gx1, gy1] = crate::gui::layout::modern_gold_rect(bx0, by0);
            if x >= gx0 && x <= gx1 && y >= gy0 && y <= gy1 {
                return 67; // BUT_GLD
            }
            let [jx0, jy0, jx1, jy1] = crate::gui::layout::modern_junk_rect(bx0, by0);
            if x >= jx0 && x <= jx1 && y >= jy0 && y <= jy1 {
                return 68; // BUT_JNK
            }
        }
        let mut n = -1i32;
        let mut ndist = 1_000_000i32;
        for b in 0..MAX_BUT {
            let bt = &(&(*(&raw const GUI_BUFS.but_vec)))[(b) as usize];
            if (bt.flags & BUTF_NOHIT) != 0 {
                continue;
            }
            let dx = bt.x - x;
            let dy = bt.y - y;
            let dist = dx * dx + dy * dy;
            if dist > bt.sqhitrad || dist > ndist {
                continue;
            }
            ndist = dist;
            n = b as i32;
        }
        n
    }
}

pub fn set_invoff(bymouse: i32, ny: i32) {
    unsafe {
        if bymouse != 0 {
            GUI_PANEL.invoff += INPUT.mousedy / LINEHEIGHT;
            INPUT.mousedy %= LINEHEIGHT;
        } else {
            GUI_PANEL.invoff = ny;
        }
        GUI_PANEL.invoff = GUI_PANEL.invoff.clamp(0, GUI_PANEL.max_invoff.max(0));
        let up = GUI_BUFS.but_vec[(BUT_SCR_UP) as usize].y;
        let dw = GUI_BUFS.but_vec[(BUT_SCR_DW) as usize].y;
        GUI_BUFS.but_vec[(BUT_SCR_TR) as usize].y = up + 10 + (dw - up - 20) * GUI_PANEL.invoff / GUI_PANEL.max_invoff.max(1);
    }
}

pub fn set_skloff(bymouse: i32, ny: i32) {
    unsafe {
        if bymouse != 0 {
            GUI_PANEL.skloff += INPUT.mousedy / LINEHEIGHT;
            INPUT.mousedy %= LINEHEIGHT;
        } else {
            GUI_PANEL.skloff = ny;
        }
        GUI_PANEL.skloff = GUI_PANEL.skloff.clamp(0, GUI_PANEL.max_skloff.max(0));
        if CON.cnt == 0 {
            let up = GUI_BUFS.but_vec[(BUT_SCL_UP) as usize].y;
            let dw = GUI_BUFS.but_vec[(BUT_SCL_DW) as usize].y;
            GUI_BUFS.but_vec[(BUT_SCL_TR) as usize].y = up + 10 + (dw - up - 20) * GUI_PANEL.skloff / GUI_PANEL.max_skloff.max(1);
        }
    }
}

pub fn set_conoff(bymouse: i32, ny: i32) {
    unsafe {
        if bymouse != 0 {
            GUI_PANEL.conoff += INPUT.mousedy / LINEHEIGHT;
            INPUT.mousedy %= LINEHEIGHT;
        } else {
            GUI_PANEL.conoff = ny;
        }
        GUI_PANEL.conoff = GUI_PANEL.conoff.clamp(0, GUI_PANEL.max_conoff.max(0));
        if CON.cnt != 0 {
            let up = GUI_BUFS.but_vec[(BUT_SCL_UP) as usize].y;
            let dw = GUI_BUFS.but_vec[(BUT_SCL_DW) as usize].y;
            GUI_BUFS.but_vec[(BUT_SCL_TR) as usize].y = up + 10 + (dw - up - 20) * GUI_PANEL.conoff / GUI_PANEL.max_conoff.max(1);
        }
    }
}

pub fn set_skltab() {
    unsafe {
        let exp_left = VITALS.experience - VITALS.experience_used;
        let mut use_cnt = 0usize;
        let mut flag = false;
        let vals = &*(&raw const WORLD.value);
        let sk_info = &*(&raw const skill);

        let ensure_cap = |u: usize| {
            if u == GUI_PANEL.skltab_max as usize {
                GUI_PANEL.skltab_max += 8;
                let sv = &mut *(&raw mut GUI_BUFS.skltab_vec);
                sv.resize(GUI_PANEL.skltab_max as usize, std::mem::zeroed());
            }
        };

        for &i in &ITAB {
            if flag
                && matches!(i, 0 | 3 | 7 | 12 | 17 | 25 | 28 | 42 | 43)
            {
                ensure_cap(use_cnt);
                let row = &mut (&mut (*(&raw mut GUI_BUFS.skltab_vec)))[(use_cnt) as usize];
                std::ptr::write_bytes(row, 0, 1);
                row.v = STV_EMPTYLINE;
                use_cnt += 1;
                flag = false;
            }

            if i == -1 {
                if exp_left >= 0 {
                    continue;
                }
                ensure_cap(use_cnt);
                let row = &mut (&mut (*(&raw mut GUI_BUFS.skltab_vec)))[(use_cnt) as usize];
                std::ptr::write_bytes(row, 0, 1);
                let label = b"Negative VITALS.experience";
                row.name[..label.len()].copy_from_slice(label);
                row.v = STV_JUSTAVALUE;
                row.curr = (-1000.0 * exp_left as f64 / VITALS.experience_used.max(1) as f64) as i32;
                row.button = 0;
                use_cnt += 1;
                flag = true;
            } else {
                let idx = i as usize;
                if vals[0][idx] != 0
                    || vals[1][idx] != 0
                    || matches!(idx, V_WEAPON | V_ARMOR | V_SPEED | V_LIGHT)
                {
                    ensure_cap(use_cnt);
                    let row = &mut (&mut (*(&raw mut GUI_BUFS.skltab_vec)))[(use_cnt) as usize];
                    row.button = if vals[1][idx] != 0
                        && idx != V_DEMON
                        && idx != V_COLD
                        && idx < V_PROFBASE
                    {
                        1
                    } else {
                        0
                    };
                    row.v = i;
                    let src = CStr::from_ptr(sk_info[idx].name.as_ptr() as *const c_char).to_bytes();
                    let n = src.len().min(row.name.len() - 1);
                    row.name[..n].copy_from_slice(&src[..n]);
                    row.name[n] = 0;
                    row.base = vals[1][idx] as i32;
                    row.curr = vals[0][idx] as i32;
                    let rc = raise_cost(i, vals[1][idx] as i32);
                    row.raisecost = rc;

                    row.barsize = if matches!(
                        idx,
                        V_WEAPON | V_ARMOR | V_SPEED | V_LIGHT | V_DEMON | V_COLD
                    ) || idx >= V_PROFBASE
                    {
                        0
                    } else if exp_left >= 0 && rc > 0 {
                        if exp_left >= rc {
                            (rc * (SKLWIDTH - 10) / exp_left).max(1)
                        } else {
                            -exp_left * (SKLWIDTH - 10) / rc
                        }
                    } else {
                        0
                    };

                    use_cnt += 1;
                    flag = true;
                }
            }
        }

        GUI_PANEL.skltab_cnt = use_cnt as i32;
        let skldy = if crate::RENDER_CFG.modern_hud != 0 { 12 } else { SKLDY };
        GUI_PANEL.max_skloff = (GUI_PANEL.skltab_cnt - skldy).max(0);
        set_skloff(0, GUI_PANEL.skloff);
    }
}

pub fn set_button_flags() {
    unsafe {
        if CON.cnt != 0 {
            for b in BUT_CON_BEG..=BUT_CON_END {
                GUI_BUFS.but_vec[(b) as usize].flags &= !BUTF_NOHIT;
            }
            for b in BUT_SKL_BEG..=BUT_SKL_END {
                GUI_BUFS.but_vec[(b) as usize].flags |= BUTF_NOHIT;
            }
        } else {
            for b in BUT_SKL_BEG..=BUT_SKL_END {
                let i = (GUI_PANEL.skloff as usize) + b - BUT_SKL_BEG;
                if i as i32 >= GUI_PANEL.skltab_cnt
                    || GUI_BUFS.skltab_vec[(i) as usize].button == 0
                    || GUI_BUFS.skltab_vec[(i) as usize].barsize <= 0
                {
                    GUI_BUFS.but_vec[(b) as usize].flags |= BUTF_NOHIT;
                } else {
                    GUI_BUFS.but_vec[(b) as usize].flags &= !BUTF_NOHIT;
                }
            }
        }
    }
}

pub fn is_fkey_use_item(i: i32) -> i32 {
    if i < 0 || (i as usize) >= 110 {
        return 0;
    }
    unsafe {
        let idx = i as usize;
        match (*(&raw const WORLD.item))[idx] {
            10290 | 10294 | 10298 | 10302 | 10000 | 50204..=50209 | 50211 | 50212 => 0,
            _ => ((*(&raw const WORLD.item_flags))[idx] & IF_USE as i32) as i32,
        }
    }
}

pub fn get_skl_look(x: i32, y: i32) -> i32 {
    unsafe {
        for b in BUT_SKL_BEG..=BUT_SKL_END {
            let i = (GUI_PANEL.skloff as usize) + b - BUT_SKL_BEG;
            if i as i32 >= GUI_PANEL.skltab_cnt {
                continue;
            }
            let bt = &(&(*(&raw const GUI_BUFS.but_vec)))[(b) as usize];
            let (dy_up, dy_dn) = if crate::RENDER_CFG.modern_hud != 0 { (5, 11) } else { (5, 5) };
            if x > bt.x - 5 && x < bt.x + 190 && y > bt.y - dy_up && y < bt.y + dy_dn {
                return GUI_BUFS.skltab_vec[(i) as usize].v;
            }
        }
        -1
    }
}

pub fn cmd_look_skill(nr: i32) {
    unsafe {
        if nr >= 0 && (nr as usize) < V_MAX {
            let idx = nr as usize;
            let name = std::ffi::CStr::from_ptr((*(&raw const skill))[idx].name.as_ptr() as *const c_char).to_string_lossy();
            let desc = skilldesc[idx];
            crate::log_addline!("{}: {}", name, desc);
        } else {
            crate::log_addline!("Unknown.");
        }
    }
}
