//! Hit-testing (`get_near_*`), scrollbar offset math, skill table construction, and button flags.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use std::ffi::{c_char, c_void, CStr};

use crate::gui_layout::CBut;
use crate::gui_math::{mtos, stom};
use crate::gui_panels::CSklTab;
use crate::skill::raise_cost;
use crate::sv_map::CMap;

const DIST: usize = 36;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;
const MAP_CELLS: usize = MAPDX * MAPDY;

const LINEHEIGHT: i32 = 10;
const SKLDY: i32 = 16;
const SKLWIDTH: i32 = 145;
const MEM_GUI: i32 = 9;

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
struct CSkillInfo {
    name: [u8; 80],
    base1: i32,
    base2: i32,
    base3: i32,
    cost: i32,
    start: i32,
}

extern "C" {
    static map: [CMap; MAP_CELLS];
    static mut but: *mut CBut;
    static mut skltab: *mut CSklTab;
    static mut skltab_max: i32;
    static mut skltab_cnt: i32;
    static skill: [CSkillInfo; V_MAX];
    static skilldesc: [*const c_char; V_MAX];
    static value: [[i32; V_MAX]; 2];
    static item: [i32; 110];
    static item_flags: [u32; 110];

    static XRES: i32;
    static x_offset: i32;
    static y_offset: i32;
    static mousex: i32;
    static mousey: i32;
    static mut mousedy: i32;
    static display_help: i32;
    static display_quest: i32;
    static con_cnt: i32;
    static mut invoff: i32;
    static max_invoff: i32;
    static mut conoff: i32;
    static max_conoff: i32;
    static mut skloff: i32;
    static mut max_skloff: i32;
    static experience: i32;
    static experience_used: i32;

    fn xrealloc(ptr: *mut c_void, size: i32, typ: i32) -> *mut c_void;
}

#[inline]
fn mapmn(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= (MAPDX as i32) || y >= (MAPDY as i32) {
        return -1;
    }
    x + y * (MAPDX as i32)
}

#[no_mangle]
pub extern "C" fn get_near_ground(_x: i32, _y: i32) -> i32 {
    unsafe {
        let mut mapx = 0i32;
        let mut mapy = 0i32;
        if display_help != 0 || display_quest != 0 {
            stom(mousex - 110, mousey, &mut mapx, &mut mapy);
        } else {
            stom(mousex, mousey, &mut mapx, &mut mapy);
        }
        mapmn(mapx, mapy)
    }
}

#[no_mangle]
pub extern "C" fn get_near_item(x: i32, y: i32, flag: u32, small_range: i32) -> i32 {
    unsafe {
        let mut mapx = 0i32;
        let mut mapy = 0i32;
        if display_help != 0 || display_quest != 0 {
            stom(mousex - 110, mousey, &mut mapx, &mut mapy);
        } else {
            stom(mousex, mousey, &mut mapx, &mut mapy);
        }
        let look = if small_range != 0 { 2 } else { MAPDX as i32 };
        let sx = (mapx - look).max(0);
        let sy = (mapy - look).max(0);
        let ex = (mapx + look).min(MAPDX as i32 - 1);
        let ey = (mapy + look).min(MAPDY as i32 - 1);

        let cells = &*(&raw const map);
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
                if display_help != 0 || display_quest != 0 {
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

#[no_mangle]
pub extern "C" fn get_near_char(x: i32, y: i32) -> i32 {
    unsafe {
        let mut mapx = 0i32;
        let mut mapy = 0i32;
        if display_help != 0 || display_quest != 0 {
            stom(mousex - 110, mousey, &mut mapx, &mut mapy);
        } else {
            stom(mousex, mousey, &mut mapx, &mut mapy);
        }
        let look = MAPDX as i32;
        let sx = (mapx - look).max(0);
        let sy = (mapy - look).max(0);
        let ex = (mapx + look).min(MAPDX as i32 - 1);
        let ey = (mapy + look).min(MAPDY as i32 - 1);

        let cells = &*(&raw const map);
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
                if display_help != 0 || display_quest != 0 {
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

#[no_mangle]
pub extern "C" fn get_near_button(x: i32, y: i32) -> i32 {
    unsafe {
        if x < -x_offset || y < -y_offset || x >= XRES - x_offset || y >= 600 {
            return -1;
        }
        if but.is_null() {
            return -1;
        }
        let mut n = -1i32;
        let mut ndist = 1_000_000i32;
        for b in 0..MAX_BUT {
            let bt = &*but.add(b);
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

#[no_mangle]
pub extern "C" fn set_invoff(bymouse: i32, ny: i32) {
    unsafe {
        if bymouse != 0 {
            invoff += mousedy / LINEHEIGHT;
            mousedy %= LINEHEIGHT;
        } else {
            invoff = ny;
        }
        invoff = invoff.clamp(0, max_invoff.max(0));
        let up = (*but.add(BUT_SCR_UP)).y;
        let dw = (*but.add(BUT_SCR_DW)).y;
        (*but.add(BUT_SCR_TR)).y = up + 10 + (dw - up - 20) * invoff / max_invoff.max(1);
    }
}

#[no_mangle]
pub extern "C" fn set_skloff(bymouse: i32, ny: i32) {
    unsafe {
        if bymouse != 0 {
            skloff += mousedy / LINEHEIGHT;
            mousedy %= LINEHEIGHT;
        } else {
            skloff = ny;
        }
        skloff = skloff.clamp(0, max_skloff.max(0));
        if con_cnt == 0 {
            let up = (*but.add(BUT_SCL_UP)).y;
            let dw = (*but.add(BUT_SCL_DW)).y;
            (*but.add(BUT_SCL_TR)).y = up + 10 + (dw - up - 20) * skloff / max_skloff.max(1);
        }
    }
}

#[no_mangle]
pub extern "C" fn set_conoff(bymouse: i32, ny: i32) {
    unsafe {
        if bymouse != 0 {
            conoff += mousedy / LINEHEIGHT;
            mousedy %= LINEHEIGHT;
        } else {
            conoff = ny;
        }
        conoff = conoff.clamp(0, max_conoff.max(0));
        if con_cnt != 0 {
            let up = (*but.add(BUT_SCL_UP)).y;
            let dw = (*but.add(BUT_SCL_DW)).y;
            (*but.add(BUT_SCL_TR)).y = up + 10 + (dw - up - 20) * conoff / max_conoff.max(1);
        }
    }
}

#[no_mangle]
pub extern "C" fn set_skltab() {
    unsafe {
        let exp_left = experience - experience_used;
        let mut use_cnt = 0usize;
        let mut flag = false;
        let vals = &*(&raw const value);
        let sk_info = &*(&raw const skill);

        let ensure_cap = |u: usize| {
            if u == skltab_max as usize {
                skltab_max += 8;
                skltab = xrealloc(
                    skltab as *mut c_void,
                    (skltab_max as usize * std::mem::size_of::<CSklTab>()) as i32,
                    MEM_GUI,
                ) as *mut CSklTab;
            }
        };

        for &i in &ITAB {
            if flag
                && matches!(i, 0 | 3 | 7 | 12 | 17 | 25 | 28 | 42 | 43)
            {
                ensure_cap(use_cnt);
                let row = &mut *skltab.add(use_cnt);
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
                let row = &mut *skltab.add(use_cnt);
                std::ptr::write_bytes(row, 0, 1);
                let label = b"Negative experience";
                row.name[..label.len()].copy_from_slice(label);
                row.v = STV_JUSTAVALUE;
                row.curr = (-1000.0 * exp_left as f64 / experience_used.max(1) as f64) as i32;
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
                    let row = &mut *skltab.add(use_cnt);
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

        skltab_cnt = use_cnt as i32;
        max_skloff = (skltab_cnt - SKLDY).max(0);
        set_skloff(0, skloff);
    }
}

#[no_mangle]
pub extern "C" fn set_button_flags() {
    unsafe {
        if con_cnt != 0 {
            for b in BUT_CON_BEG..=BUT_CON_END {
                (*but.add(b)).flags &= !BUTF_NOHIT;
            }
            for b in BUT_SKL_BEG..=BUT_SKL_END {
                (*but.add(b)).flags |= BUTF_NOHIT;
            }
        } else {
            for b in BUT_SKL_BEG..=BUT_SKL_END {
                let i = (skloff as usize) + b - BUT_SKL_BEG;
                if i as i32 >= skltab_cnt
                    || (*skltab.add(i)).button == 0
                    || (*skltab.add(i)).barsize <= 0
                {
                    (*but.add(b)).flags |= BUTF_NOHIT;
                } else {
                    (*but.add(b)).flags &= !BUTF_NOHIT;
                }
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn is_fkey_use_item(i: i32) -> i32 {
    if i < 0 || (i as usize) >= 110 {
        return 0;
    }
    unsafe {
        let idx = i as usize;
        match (*(&raw const item))[idx] {
            10290 | 10294 | 10298 | 10302 | 10000 | 50204..=50209 | 50211 | 50212 => 0,
            _ => ((*(&raw const item_flags))[idx] & IF_USE) as i32,
        }
    }
}

#[no_mangle]
pub extern "C" fn get_skl_look(x: i32, y: i32) -> i32 {
    unsafe {
        for b in BUT_SKL_BEG..=BUT_SKL_END {
            let i = (skloff as usize) + b - BUT_SKL_BEG;
            if i as i32 >= skltab_cnt {
                continue;
            }
            let bt = &*but.add(b);
            if x > bt.x - 5 && x < bt.x + 70 && y > bt.y - 5 && y < bt.y + 5 {
                return (*skltab.add(i)).v;
            }
        }
        -1
    }
}

#[no_mangle]
pub extern "C" fn cmd_look_skill(nr: i32) {
    unsafe {
        if nr >= 0 && (nr as usize) < V_MAX {
            let idx = nr as usize;
            let name = std::ffi::CStr::from_ptr((*(&raw const skill))[idx].name.as_ptr() as *const c_char).to_string_lossy();
            let desc = std::ffi::CStr::from_ptr((*(&raw const skilldesc))[idx]).to_string_lossy();
            crate::log_addline!("{}: {}", name, desc);
        } else {
            crate::log_addline!("Unknown.");
        }
    }
}
