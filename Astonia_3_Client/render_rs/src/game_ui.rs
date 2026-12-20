//! Game HUD overlays, bubbles, coordinate projection, and top-level frame display.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/game.c`.

use std::ffi::{c_char, c_void, CStr};
use std::io::Write;

use crate::game_help::do_display_help;
use crate::game_map::{display_pents, get_sink, CQuick};
use crate::questlog::do_display_questlog;
use crate::sprite::get_chr_height;
use crate::sv_effects::CPlayer;
use crate::sv_map::CMap;

const DIST: i32 = 36;
const MAPDX: usize = (DIST as usize) * 2 + 1;
const MAPDY: usize = (DIST as usize) * 2 + 1;
const MAP_CELLS: usize = MAPDX * MAPDY;
const MAXCHARS: usize = 2048;
const MAXBUB: usize = 100;
const FDY: i32 = 20;

const GME_LAY: i32 = 110;
const GNDSEL_LAY: i32 = 105;

const DDFX_NLIGHT: i32 = 15;
const DD_CENTER: i32 = 1;
const DD_NORMAL: i32 = 2;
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

#[inline]
const fn irgb(r: i32, g: i32, b: i32) -> usize {
    (((r) << 10) | ((g) << 5) | (b)) as usize
}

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
}

const _: () = assert!(std::mem::size_of::<CDdfx>() == 40);
const _: () = assert!(std::mem::size_of::<CDl>() == 80);

#[derive(Copy, Clone)]
struct Bubble {
    bub_type: i32,
    origx: i32,
    origy: i32,
    cx: i32,
    cy: i32,
    state: i32,
}

const EMPTY_BUBBLE: Bubble = Bubble {
    bub_type: 0,
    origx: 0,
    origy: 0,
    cx: 0,
    cy: 0,
    state: 0,
};

static mut BUBBLES: [Bubble; MAXBUB] = [EMPTY_BUBBLE; MAXBUB];

#[no_mangle]
pub static mut namesize: i32 = DD_SMALL;

extern "C" {
    static mut map: [CMap; MAP_CELLS];
    static player: [CPlayer; MAXCHARS];
    static mut quick: *mut CQuick;
    static mut maxquick: i32;
    static mut dllist: *mut CDl;
    static mut dlsort: *mut *mut CDl;
    static mut dlused: i32;
    static mut dlmax: i32;

    static originx: i32;
    static originy: i32;
    static mapaddx: i32;
    static mapaddy: i32;
    static mapoffx: i32;
    static mapoffy: i32;
    static tick: i32;
    static act: i32;
    static actx: i32;
    static acty: i32;

    static mut dd_tick: i32;
    static mut x_offset: i32;
    static y_offset: i32;
    static clipsx: i32;
    static clipsy: i32;
    static clipex: i32;
    static clipey: i32;
    static display_help: i32;
    static display_quest: i32;

    static whitecolor: u16;
    static blackcolor: u16;
    static healthcolor: u16;
    static shieldcolor: u16;
    static manacolor: u16;
    static textcolor: u16;

    fn rand() -> i32;
    fn xfree(ptr: *mut c_void);
    fn mtos(mapx: i32, mapy: i32, scrx: *mut i32, scry: *mut i32);
    fn dl_next_set(layer: i32, sprite: i32, scrx: i32, scry: i32, light: i32) -> *mut CDl;
    fn dl_autogrid() -> *mut CDl;

    fn dd_drawtext(sx: i32, sy: i32, color: u16, flags: i32, text: *const c_char) -> i32;
    fn dd_rect(sx: i32, sy: i32, ex: i32, ey: i32, color: u16);
    fn dd_push_clip();
    fn dd_pop_clip();
    fn dd_more_clip(sx: i32, sy: i32, ex: i32, ey: i32);
    fn dd_copysprite(nr: i32, x: i32, y: i32, light: i32, align: i32);

    fn display_game_spells();
    fn display_game_spells2();
    fn display_game_map(cmap: *mut CMap);
    fn hd_draw_unit_bar(
        cx: f32,
        y: f32,
        hp_p: f32,
        sh_p: f32,
        mn_p: f32,
        cst_p: f32,
        x_off: i32,
        y_off: i32,
        csx: i32,
        csy: i32,
        cex: i32,
        cey: i32,
    ) -> i32;
}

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

#[no_mangle]
pub extern "C" fn add_bubble(x: i32, y: i32, h: i32) {
    unsafe {
        let mut offx = 0i32;
        let mut offy = 0i32;
        mtos(originx, originy, &mut offx, &mut offy);
        offx -= mapaddx * 2;
        // Original C used `mapaddx*2` for `offy` as well.
        offy -= mapaddx * 2;

        let list = &mut *(&raw mut BUBBLES);
        for b in list.iter_mut() {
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
    }
}

#[no_mangle]
pub extern "C" fn show_bubbles() {
    unsafe {
        let mut offx = 0i32;
        let mut offy = 0i32;
        mtos(originx, originy, &mut offx, &mut offy);
        offx -= mapaddx * 2;
        offy -= mapaddy * 2;

        let list = &mut *(&raw mut BUBBLES);
        for b in list.iter_mut() {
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
    }
}

#[no_mangle]
pub extern "C" fn trans_x_off(x: i32, y: i32) -> i32 {
    let mut xoff = x % 1024 - 512;
    let mut yoff = y % 1024 - 512;
    xoff = xoff * 20 / 512;
    yoff = -yoff * 20 / 512;
    (xoff / 2) + (yoff / 2)
}

#[no_mangle]
pub extern "C" fn trans_y_off(x: i32, y: i32) -> i32 {
    let mut xoff = x % 1024 - 512;
    let mut yoff = y % 1024 - 512;
    xoff = xoff * 20 / 512;
    yoff = -yoff * 20 / 512;
    (xoff / 4) - (yoff / 4)
}

#[no_mangle]
pub extern "C" fn trans_x(frx: i32, fry: i32, tox: i32, toy: i32, step: i32, start: i32) -> i32 {
    unsafe {
        let mut dx = tox - frx;
        let mut dy = toy - fry;
        if dx.abs() > dy.abs() {
            dy = dy * step / dx.abs();
            dx = dx * step / dx.abs();
        } else {
            dx = dx * step / dy.abs();
            dy = dy * step / dy.abs();
        }

        let mut x = frx * 1024 + 512;
        let mut y = fry * 1024 + 512;

        x += dx * (tick - start);
        y += dy * (tick - start);
        if crate::hd_interp_enabled != 0 {
            x += (dx as f32 * crate::hd_subtick_alpha) as i32;
            y += (dy as f32 * crate::hd_subtick_alpha) as i32;
        }

        x -= (originx - DIST) * 1024;
        y -= (originy - DIST) * 1024;

        (x - y) * 20 / 1024 + mapoffx + mapaddx
    }
}

#[no_mangle]
pub extern "C" fn trans_y(frx: i32, fry: i32, tox: i32, toy: i32, step: i32, start: i32) -> i32 {
    unsafe {
        let mut dx = tox - frx;
        let mut dy = toy - fry;
        if dx.abs() > dy.abs() {
            dy = dy * step / dx.abs();
            dx = dx * step / dx.abs();
        } else {
            dx = dx * step / dy.abs();
            dy = dy * step / dy.abs();
        }

        let mut x = frx * 1024 + 512;
        let mut y = fry * 1024 + 512;

        x += dx * (tick - start);
        y += dy * (tick - start);
        if crate::hd_interp_enabled != 0 {
            x += (dx as f32 * crate::hd_subtick_alpha) as i32;
            y += (dy as f32 * crate::hd_subtick_alpha) as i32;
        }

        x -= (originx - DIST) * 1024;
        y -= (originy - DIST) * 1024;

        (x + y) * 10 / 1024 + mapoffy + mapaddy - FDY / 2
    }
}

fn format_roman(mut nr: i32, buf: &mut [u8; 80]) -> *const c_char {
    if nr > 399 {
        return c"???".as_ptr();
    }
    let mut len = 0usize;
    let mut push = |b: u8| {
        if len < 79 {
            buf[len] = b;
            len += 1;
        }
    };

    let mut h = nr / 100;
    nr -= h * 100;
    let mut t = nr / 10;
    nr -= t * 10;
    let mut o = nr;

    while h > 0 {
        push(b'C');
        h -= 1;
    }
    if t == 9 {
        push(b'X');
        push(b'C');
        t = 0;
    }
    if t > 4 {
        push(b'L');
        t -= 5;
    }
    if t == 4 {
        push(b'X');
        push(b'L');
        t = 0;
    }
    while t > 0 {
        push(b'X');
        t -= 1;
    }
    if o == 9 {
        push(b'I');
        push(b'X');
        o = 0;
    }
    if o > 4 {
        push(b'V');
        o -= 5;
    }
    if o == 4 {
        push(b'I');
        push(b'V');
        o = 0;
    }
    while o > 0 {
        push(b'I');
        o -= 1;
    }
    buf[len] = 0;
    buf.as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn display_game_names() {
    unsafe {
        let mut clancolor = [0u16; 33];
        let pal = std::slice::from_raw_parts(crate::dd_cache::rgb2scr, 32768);
        clancolor[1] = pal[irgb(31, 0, 0)];
        clancolor[2] = pal[irgb(0, 31, 0)];
        clancolor[3] = pal[irgb(0, 0, 31)];
        clancolor[4] = pal[irgb(31, 31, 0)];
        clancolor[5] = pal[irgb(31, 0, 31)];
        clancolor[6] = pal[irgb(0, 31, 31)];
        clancolor[7] = pal[irgb(31, 16, 16)];
        clancolor[8] = pal[irgb(16, 16, 31)];

        clancolor[9] = pal[irgb(24, 8, 8)];
        clancolor[10] = pal[irgb(8, 24, 8)];
        clancolor[11] = pal[irgb(8, 8, 24)];
        clancolor[12] = pal[irgb(24, 24, 8)];
        clancolor[13] = pal[irgb(24, 8, 24)];
        clancolor[14] = pal[irgb(8, 24, 24)];
        clancolor[15] = pal[irgb(24, 24, 24)];
        clancolor[16] = pal[irgb(16, 16, 16)];

        clancolor[17] = pal[irgb(31, 24, 24)];
        clancolor[18] = pal[irgb(24, 31, 24)];
        clancolor[19] = pal[irgb(24, 24, 31)];
        clancolor[20] = pal[irgb(31, 31, 24)];
        clancolor[21] = pal[irgb(31, 24, 31)];
        clancolor[22] = pal[irgb(24, 31, 31)];
        clancolor[23] = pal[irgb(31, 8, 8)];
        clancolor[24] = pal[irgb(8, 8, 31)];

        clancolor[25] = pal[irgb(16, 8, 8)];
        clancolor[26] = pal[irgb(8, 16, 8)];
        clancolor[27] = pal[irgb(8, 8, 16)];
        clancolor[28] = pal[irgb(16, 16, 8)];
        clancolor[29] = pal[irgb(16, 8, 16)];
        clancolor[30] = pal[irgb(8, 16, 16)];
        clancolor[31] = pal[irgb(8, 31, 8)];
        clancolor[32] = pal[irgb(31, 8, 31)];

        let qptr = quick;
        let mq = maxquick.max(0) as usize;
        if qptr.is_null() {
            return;
        }
        let qslice = std::slice::from_raw_parts(qptr, mq);
        let map_cells = &*(&raw const map);
        let players = &*(&raw const player);
        let mut roman_buf = [0u8; 80];
        let mut name_buf = [0u8; 128];

        for q in qslice {
            let mn = q.mn[4] as usize;
            let cell = &map_cells[mn];
            let scrx = mapaddx + q.cx;
            let scry = mapaddy + q.cy;

            if cell.rlight == 0 {
                continue;
            }
            if cell.csprite == 0 {
                continue;
            }
            if cell.gsprite == 51066 || cell.gsprite == 51067 {
                continue;
            }

            let mut x = scrx + cell.xadd as i32;
            let mut y = scry + 4 + cell.yadd as i32 + get_chr_height(cell.csprite as i32) - 25
                + get_sink(mn as i32, map_cells.as_ptr() as *mut CMap);

            let p = &players[cell.cn as usize];
            let mut col = whitecolor;
            if p.clan != 0 && (p.clan as usize) < clancolor.len() {
                col = clancolor[p.clan as usize];
            }

            let sign = match p.pk_status {
                5 => b" **".as_slice(),
                4 => b" *".as_slice(),
                3 => b" ++".as_slice(),
                2 => b" +".as_slice(),
                1 => b" -".as_slice(),
                _ => b"".as_slice(),
            };

            let pname = CStr::from_ptr(p.name.as_ptr() as *const c_char).to_bytes();
            let mut w = &mut name_buf[..127];
            let _ = w.write_all(pname);
            let _ = w.write_all(sign);
            let written = 127 - w.len();
            name_buf[written] = 0;

            if namesize != DD_SMALL {
                y -= 3;
            }
            dd_drawtext(
                x,
                y,
                col,
                DD_CENTER | namesize | DD_FRAME,
                name_buf.as_ptr() as *const c_char,
            );

            if namesize != DD_SMALL {
                y += 3;
            }
            y += 12;
            dd_drawtext(
                x,
                y,
                whitecolor,
                DD_CENTER | DD_SMALL | DD_FRAME,
                format_roman(p.level as i32, &mut roman_buf),
            );

            x -= 12;
            y -= 6;
            let hp_p = if cell.health > 1 {
                cell.health as f32 / 100.0
            } else {
                0.0
            };
            let sh_p = if cell.shield > 1 {
                cell.shield as f32 / 100.0
            } else {
                0.0
            };
            let mn_p = if cell.mana > 1 {
                cell.mana as f32 / 100.0
            } else {
                0.0
            };
            let cst_p = if cell.duration > 2 && cell.action >= 6 && cell.step > 0 {
                cell.step as f32 / cell.duration as f32
            } else {
                0.0
            };
            if hd_draw_unit_bar(
                (x + 12) as f32,
                (y - 1) as f32,
                hp_p,
                sh_p,
                mn_p,
                cst_p,
                x_offset,
                y_offset,
                clipsx,
                clipsy,
                clipex,
                clipey,
            ) == 0
            {
                if cell.health > 1 {
                    dd_rect(x, y, x + 25, y + 1, blackcolor);
                    dd_rect(x, y, x + (cell.health as i32) / 4, y + 1, healthcolor);
                    y += 1;
                }
                if cell.shield > 1 {
                    dd_rect(x, y, x + 25, y + 1, blackcolor);
                    dd_rect(x, y, x + (cell.shield as i32) / 4, y + 1, shieldcolor);
                    y += 1;
                }
                if cell.mana > 1 {
                    dd_rect(x, y, x + 25, y + 1, blackcolor);
                    dd_rect(x, y, x + (cell.mana as i32) / 4, y + 1, manacolor);
                }
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn display_game_act() {
    unsafe {
        let (acttyp, actstr): (i32, Option<&std::ffi::CStr>) = match act {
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
                    actx - originx + (MAPDX as i32) / 2,
                    acty - originy + (MAPDY as i32) / 2,
                );
                let mapx = mn % (MAPDX as i32);
                let mapy = mn / (MAPDX as i32);
                let mut scrx = 0i32;
                let mut scry = 0i32;
                mtos(mapx, mapy, &mut scrx, &mut scry);
                if acttyp == 0 {
                    dl_next_set(GNDSEL_LAY, 5, scrx, scry, DDFX_NLIGHT);
                    dl_autogrid();
                } else {
                    dd_drawtext(
                        scrx,
                        scry,
                        textcolor,
                        DD_CENTER | DD_SMALL | DD_FRAME,
                        s.as_ptr(),
                    );
                }
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn display_game() {
    unsafe {
        dd_tick += 1;

        if display_help != 0 || display_quest != 0 {
            dd_push_clip();
            dd_more_clip(110, 0, 800 - 110, 600);
            x_offset += 110;
        }

        display_game_spells();
        display_game_spells2();
        display_game_map((*(&raw mut map)).as_mut_ptr());
        display_game_names();

        if display_help != 0 || display_quest != 0 {
            x_offset -= 110;
            dd_pop_clip();

            dd_copysprite(995, 0, 40, DDFX_NLIGHT, DD_NORMAL);

            if display_help != 0 {
                do_display_help(display_help);
            }
            if display_quest != 0 {
                do_display_questlog(display_quest);
            }
        }
        display_pents();
    }
}

#[no_mangle]
pub extern "C" fn exit_game() {
    unsafe {
        xfree(quick as *mut c_void);
        quick = std::ptr::null_mut();
        maxquick = 0;
        xfree(dllist as *mut c_void);
        dllist = std::ptr::null_mut();
        xfree(dlsort as *mut c_void);
        dlsort = std::ptr::null_mut();
        dlused = 0;
        dlmax = 0;
    }
}
