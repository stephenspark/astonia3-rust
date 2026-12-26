//! Hit-testing (`get_near_*`), scrollbar offset math, skill table construction, and button flags.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use crate::display::window::view;
use crate::gui::state::{gui_panel, input, with_gui_panel, with_input, GUI_BUFS};

use crate::net::{vitals, CON, WORLD};
use crate::skill::{skill, skilldesc};
use std::ffi::{c_char, CStr};

use crate::gui::math::{mtos, stom};
use crate::skill::raise_cost;

const DIST: usize = crate::net::server_map::DIST;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;

const LINEHEIGHT: i32 = 10;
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
const BUT_WEA_BEG: usize = 1;
const BUT_WEA_END: usize = 12;
const BUT_INV_BEG: usize = 13;
const BUT_INV_END: usize = 28;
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

#[inline]
fn mapmn(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= (MAPDX as i32) || y >= (MAPDY as i32) {
        return -1;
    }
    x + y * (MAPDX as i32)
}

pub fn get_near_ground(x: i32, y: i32) -> i32 {
    let mut mapx = 0i32;
    let mut mapy = 0i32;
    let p = gui_panel();
    if p.display_help != 0 || p.display_quest != 0 {
        stom(x - 110, y, &mut mapx, &mut mapy);
    } else {
        stom(x, y, &mut mapx, &mut mapy);
    }
    mapmn(mapx, mapy)
}

pub fn get_near_item(x: i32, y: i32, flag: u32, small_range: i32) -> i32 {
    let mut mapx = 0i32;
    let mut mapy = 0i32;
    let p = gui_panel();
    let shifted = p.display_help != 0 || p.display_quest != 0;
    if shifted {
        stom(x - 110, y, &mut mapx, &mut mapy);
    } else {
        stom(x, y, &mut mapx, &mut mapy);
    }
    let look = if small_range != 0 { 2 } else { MAPDX as i32 };
    let sx = (mapx - look).max(0);
    let sy = (mapy - look).max(0);
    let ex = (mapx + look).min(MAPDX as i32 - 1);
    let ey = (mapy + look).min(MAPDY as i32 - 1);

    let mut nearest = -1i32;
    let mut nearest_dist = 100_000_000.0f64;

    WORLD.with_borrow(|w| {
        let cells = &w.map;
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
                if shifted {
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
    });
    nearest
}

pub fn get_near_char(x: i32, y: i32) -> i32 {
    let mut mapx = 0i32;
    let mut mapy = 0i32;
    let p = gui_panel();
    let shifted = p.display_help != 0 || p.display_quest != 0;
    if shifted {
        stom(x - 110, y, &mut mapx, &mut mapy);
    } else {
        stom(x, y, &mut mapx, &mut mapy);
    }
    let look = MAPDX as i32;
    let sx = (mapx - look).max(0);
    let sy = (mapy - look).max(0);
    let ex = (mapx + look).min(MAPDX as i32 - 1);
    let ey = (mapy + look).min(MAPDY as i32 - 1);

    let mut nearest = -1i32;
    let mut nearest_dist = 100_000_000.0f64;

    WORLD.with_borrow(|w| {
        let cells = &w.map;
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
                if shifted {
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
    });
    nearest
}

/// Single source of truth for which right-side GUI drawers are currently visible and interactive.
/// Returns `(bag_visible, con_visible, skl_visible)`.
#[inline]
pub fn active_gui_panels(
    drawer_mode: i32,
    con_open: bool,
    help_or_quest_open: bool,
) -> (bool, bool, bool) {
    if help_or_quest_open {
        return (false, false, false);
    }
    let bag_visible = drawer_mode == 1 || con_open;
    let con_visible = con_open;
    let skl_visible = !con_open && drawer_mode == 2;
    (bag_visible, con_visible, skl_visible)
}

/// Returns `true` if button index `b` belongs to a currently visible Modern HUD drawer.
/// Legacy 800x600-only buttons (`BUT_MOD_*`, etc.) are never returned so hidden controls
/// cannot steal clicks from active drawers.
#[inline]
pub fn is_button_active_in_modern_hud(
    b: usize,
    bag_visible: bool,
    con_visible: bool,
    skl_visible: bool,
) -> bool {
    if bag_visible
        && ((BUT_WEA_BEG..=BUT_WEA_END).contains(&b)
            || (BUT_INV_BEG..=BUT_INV_END).contains(&b)
            || matches!(b, 67 | 68) // BUT_GLD, BUT_JNK
            || b == BUT_SCR_UP
            || b == BUT_SCR_TR
            || b == BUT_SCR_DW)
    {
        return true;
    }
    if con_visible
        && ((BUT_CON_BEG..=BUT_CON_END).contains(&b)
            || b == BUT_SCL_UP
            || b == BUT_SCL_TR
            || b == BUT_SCL_DW)
    {
        return true;
    }
    if skl_visible
        && ((BUT_SKL_BEG..=BUT_SKL_END).contains(&b)
            || b == BUT_SCL_UP
            || b == BUT_SCL_TR
            || b == BUT_SCL_DW)
    {
        return true;
    }
    false
}

pub fn get_near_button(x: i32, y: i32) -> i32 {
    if x < -view().x_offset
        || y < -view().y_offset
        || x >= view().XRES - view().x_offset
        || y >= view().YRES - view().y_offset
    {
        return -1;
    }
    if GUI_BUFS.with_borrow(|b| b.but_vec.is_empty()) {
        return -1;
    }
    let con_open = CON.with_borrow(|c| c.cnt > 0);
    let help_or_quest = gui_panel().display_help != 0 || gui_panel().display_quest != 0;
    let (bag_visible, con_visible, skl_visible) =
        active_gui_panels(crate::render_cfg().drawer_mode, con_open, help_or_quest);
    if !bag_visible && !con_visible && !skl_visible {
        return -1;
    }

    // Exact rect hit-tests for Modern HUD Gold & Junk footer buttons (Bag drawer only)
    if bag_visible {
        let ([bx0, by0, _, _], _, _) = crate::gui::layout::compute_modern_drawer_rects(
            view().XRES,
            view().YRES,
            view().x_offset,
            view().y_offset,
        );
        let [gx0, gy0, gx1, gy1] = crate::gui::layout::modern_gold_rect(bx0, by0);
        if x >= gx0 && x <= gx1 && y >= gy0 && y <= gy1 {
            return 67; // BUT_GLD
        }
        let [jx0, jy0, jx1, jy1] = crate::gui::layout::modern_junk_rect(bx0, by0);
        if x >= jx0 && x <= jx1 && y >= jy0 && y <= jy1 {
            return 68; // BUT_JNK
        }
    }
    GUI_BUFS.with_borrow(|bufs| {
        // Horizontal row hit-test for Skills drawer rows ONLY when Skills drawer is active.
        if skl_visible {
            for (b, bt) in bufs.but_vec.iter().enumerate().take(BUT_SKL_END + 1).skip(BUT_SKL_BEG) {
                if (bt.flags & BUTF_NOHIT) != 0 {
                    continue;
                }
                if x >= bt.x - 5 && x <= bt.x + 195 && y >= bt.y - 5 && y <= bt.y + 11 {
                    return b as i32;
                }
            }
        }
        // Exact 36x36 square slot-well hit-tests for visible Bag/Equipment/Container grids so
        // every pixel inside a slot well (including corners) responds cleanly.
        if bag_visible {
            for (b, bt) in bufs.but_vec.iter().enumerate().take(BUT_INV_END + 1).skip(BUT_INV_BEG) {
                if (bt.flags & BUTF_NOHIT) == 0 && (x - bt.x).abs() <= 18 && (y - bt.y).abs() <= 18
                {
                    return b as i32;
                }
            }
            for (b, bt) in bufs.but_vec.iter().enumerate().take(BUT_WEA_END + 1).skip(BUT_WEA_BEG) {
                if (bt.flags & BUTF_NOHIT) == 0 && (x - bt.x).abs() <= 18 && (y - bt.y).abs() <= 18
                {
                    return b as i32;
                }
            }
        }
        if con_visible {
            for (b, bt) in bufs.but_vec.iter().enumerate().take(BUT_CON_END + 1).skip(BUT_CON_BEG) {
                if (bt.flags & BUTF_NOHIT) == 0 && (x - bt.x).abs() <= 18 && (y - bt.y).abs() <= 18
                {
                    return b as i32;
                }
            }
        }
        let mut n = -1i32;
        let mut ndist = 1_000_000i32;
        for (b, bt) in bufs.but_vec.iter().enumerate().take(MAX_BUT) {
            if (bt.flags & BUTF_NOHIT) != 0
                || (BUT_SKL_BEG..=BUT_SKL_END).contains(&b)
                || !is_button_active_in_modern_hud(b, bag_visible, con_visible, skl_visible)
            {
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
    })
}

pub fn set_invoff(bymouse: i32, ny: i32) {
    let dy = input().mousedy;
    if bymouse != 0 {
        with_gui_panel(|p| p.invoff += dy / LINEHEIGHT);
        with_input(|i| i.mousedy %= LINEHEIGHT);
    } else {
        with_gui_panel(|p| p.invoff = ny);
    }
    let (invoff, max_invoff) = with_gui_panel(|p| {
        p.invoff = p.invoff.clamp(0, p.max_invoff.max(0));
        (p.invoff, p.max_invoff)
    });
    GUI_BUFS.with_borrow_mut(|b| {
        let up = b.but_vec[BUT_SCR_UP].y;
        let dw = b.but_vec[BUT_SCR_DW].y;
        b.but_vec[BUT_SCR_TR].y = up + 10 + (dw - up - 20) * invoff / max_invoff.max(1);
    });
}

pub fn set_skloff(bymouse: i32, ny: i32) {
    let dy = input().mousedy;
    if bymouse != 0 {
        with_gui_panel(|p| p.skloff += dy / LINEHEIGHT);
        with_input(|i| i.mousedy %= LINEHEIGHT);
    } else {
        with_gui_panel(|p| p.skloff = ny);
    }
    let (skloff, max_skloff) = with_gui_panel(|p| {
        p.skloff = p.skloff.clamp(0, p.max_skloff.max(0));
        (p.skloff, p.max_skloff)
    });
    if CON.with_borrow(|c| c.cnt == 0) {
        GUI_BUFS.with_borrow_mut(|b| {
            let up = b.but_vec[BUT_SCL_UP].y;
            let dw = b.but_vec[BUT_SCL_DW].y;
            b.but_vec[BUT_SCL_TR].y = up + 10 + (dw - up - 20) * skloff / max_skloff.max(1);
        });
    }
}

pub fn set_conoff(bymouse: i32, ny: i32) {
    let dy = input().mousedy;
    if bymouse != 0 {
        with_gui_panel(|p| p.conoff += dy / LINEHEIGHT);
        with_input(|i| i.mousedy %= LINEHEIGHT);
    } else {
        with_gui_panel(|p| p.conoff = ny);
    }
    let (conoff, max_conoff) = with_gui_panel(|p| {
        p.conoff = p.conoff.clamp(0, p.max_conoff.max(0));
        (p.conoff, p.max_conoff)
    });
    if CON.with_borrow(|c| c.cnt != 0) {
        GUI_BUFS.with_borrow_mut(|b| {
            let up = b.but_vec[BUT_SCL_UP].y;
            let dw = b.but_vec[BUT_SCL_DW].y;
            b.but_vec[BUT_SCL_TR].y = up + 10 + (dw - up - 20) * conoff / max_conoff.max(1);
        });
    }
}

pub fn set_skltab() {
    unsafe {
        let exp_left = vitals().experience - vitals().experience_used;
        let mut use_cnt = 0usize;
        let mut flag = false;
        let vals = WORLD.with_borrow(|w| w.value);
        let sk_info = &skill;

        GUI_BUFS.with_borrow_mut(|bufs| {
            let ensure_cap = |bufs: &mut crate::gui::state::GuiBuffers, u: usize| {
                if u == gui_panel().skltab_max as usize {
                    let new_max = with_gui_panel(|p| {
                        p.skltab_max += 8;
                        p.skltab_max
                    });
                    bufs.skltab_vec.resize(new_max as usize, std::mem::zeroed());
                }
            };

            for &i in &ITAB {
                if flag && matches!(i, 0 | 3 | 7 | 12 | 17 | 25 | 28 | 42 | 43) {
                    ensure_cap(bufs, use_cnt);
                    let row = &mut bufs.skltab_vec[use_cnt];
                    std::ptr::write_bytes(row, 0, 1);
                    row.v = STV_EMPTYLINE;
                    use_cnt += 1;
                    flag = false;
                }

                if i == -1 {
                    if exp_left >= 0 {
                        continue;
                    }
                    ensure_cap(bufs, use_cnt);
                    let row = &mut bufs.skltab_vec[use_cnt];
                    std::ptr::write_bytes(row, 0, 1);
                    let label = b"Negative experience";
                    row.name[..label.len()].copy_from_slice(label);
                    row.v = STV_JUSTAVALUE;
                    row.curr =
                        (-1000.0 * exp_left as f64 / vitals().experience_used.max(1) as f64) as i32;
                    row.button = 0;
                    use_cnt += 1;
                    flag = true;
                } else {
                    let idx = i as usize;
                    if vals[0][idx] != 0
                        || vals[1][idx] != 0
                        || matches!(idx, V_WEAPON | V_ARMOR | V_SPEED | V_LIGHT)
                    {
                        ensure_cap(bufs, use_cnt);
                        let row = &mut bufs.skltab_vec[use_cnt];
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
                        let src =
                            CStr::from_ptr(sk_info[idx].name.as_ptr() as *const c_char).to_bytes();
                        let n = src.len().min(row.name.len() - 1);
                        row.name[..n].copy_from_slice(&src[..n]);
                        row.name[n] = 0;
                        row.base = vals[1][idx];
                        row.curr = vals[0][idx];
                        let rc = raise_cost(i, vals[1][idx]);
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
        });

        let skldy = 12;
        let skloff = with_gui_panel(|p| {
            p.skltab_cnt = use_cnt as i32;
            p.max_skloff = (p.skltab_cnt - skldy).max(0);
            p.skloff
        });
        set_skloff(0, skloff);
    }
}

pub fn set_button_flags() {
    let p = gui_panel();
    GUI_BUFS.with_borrow_mut(|bufs| {
        if CON.with_borrow(|c| c.cnt != 0) {
            for bt in &mut bufs.but_vec[BUT_CON_BEG..=BUT_CON_END] {
                bt.flags &= !BUTF_NOHIT;
            }
            for bt in &mut bufs.but_vec[BUT_SKL_BEG..=BUT_SKL_END] {
                bt.flags |= BUTF_NOHIT;
            }
        } else {
            let (btns, skltab) = (&mut bufs.but_vec, &bufs.skltab_vec);
            for (off, bt) in btns[BUT_SKL_BEG..=BUT_SKL_END].iter_mut().enumerate() {
                let i = (p.skloff as usize) + off;
                if i as i32 >= p.skltab_cnt || skltab[i].button == 0 || skltab[i].barsize <= 0 {
                    bt.flags |= BUTF_NOHIT;
                } else {
                    bt.flags &= !BUTF_NOHIT;
                }
            }
        }
    });
}

pub fn is_fkey_use_item(i: i32) -> i32 {
    if i < 0 || (i as usize) >= 110 {
        return 0;
    }
    let idx = i as usize;
    WORLD.with_borrow(|w| match w.item[idx] {
        10290 | 10294 | 10298 | 10302 | 10000 | 50204..=50209 | 50211 | 50212 => 0,
        _ => w.item_flags[idx] & IF_USE as i32,
    })
}

pub fn get_skl_look(x: i32, y: i32) -> i32 {
    let p = gui_panel();
    let con_open = CON.with_borrow(|c| c.cnt > 0);
    let help_or_quest = p.display_help != 0 || p.display_quest != 0;
    let (_, _, skl_visible) =
        active_gui_panels(crate::render_cfg().drawer_mode, con_open, help_or_quest);
    if !skl_visible {
        return -1;
    }
    let (dy_up, dy_dn) = (5, 11);
    GUI_BUFS.with_borrow(|bufs| {
        if bufs.but_vec.len() <= BUT_SKL_END {
            return -1;
        }
        for b in BUT_SKL_BEG..=BUT_SKL_END {
            let i = (p.skloff as usize) + b - BUT_SKL_BEG;
            if i as i32 >= p.skltab_cnt {
                continue;
            }
            let v = bufs.skltab_vec[i].v;
            if v < 0 {
                continue;
            }
            let bt = &bufs.but_vec[b];
            if x > bt.x - 5 && x < bt.x + 190 && y > bt.y - dy_up && y < bt.y + dy_dn {
                return v;
            }
        }
        -1
    })
}

pub fn cmd_look_skill(nr: i32) {
    unsafe {
        if nr >= 0 && (nr as usize) < V_MAX {
            let idx = nr as usize;
            let name = std::ffi::CStr::from_ptr(skill[idx].name.as_ptr() as *const c_char)
                .to_string_lossy();
            let desc = skilldesc[idx];
            crate::log_addline!("{}: {}", name, desc);
        } else {
            crate::log_addline!("Unknown.");
        }
    }
}

#[cfg(test)]
#[path = "pick_tests.rs"]
mod tests;
