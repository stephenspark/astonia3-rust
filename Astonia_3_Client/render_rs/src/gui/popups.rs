//! Teleporter map, tutor hint popup, and character color picker.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use crate::display::cache::rgb2scr_at;
use crate::gui::state::SEL;
use crate::net::protocol::cmd_text;
use crate::net::{SYNC, WORLD};
use std::ffi::c_char;
use std::io::Write;

use crate::display::cache::dd_copysprite_fx;
use crate::display::color::dd_copysprite;
use crate::display::text::{dd_drawtext, dd_line, dd_rect, dd_textlength};
use crate::game::overlays::CDdfx;
use crate::gui::math::dx_copysprite_emerald;
use crate::sprite::{get_player_sprite, trans_charno};

const DIST: usize = crate::net::server_map::DIST;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;

const TELE_X: i32 = 100;
const TELE_Y: i32 = 100;
const COLO_X: i32 = 400 - 120 / 2;
const COLO_Y: i32 = 300 - 120 / 2;

const DD_OFFSET: i8 = 0;
const DDFX_NLIGHT: i8 = 15;
const FX_ITEMLIGHT: i8 = DDFX_NLIGHT;

#[inline]
const fn iget_r(c: u16) -> i32 {
    ((c >> 10) & 31) as i32
}
#[inline]
const fn iget_g(c: u16) -> i32 {
    ((c >> 5) & 31) as i32
}
#[inline]
const fn iget_b(c: u16) -> i32 {
    (c & 31) as i32
}
#[inline]
const fn irgb(r: i32, g: i32, b: i32) -> u16 {
    (((r) << 10) | ((g) << 5) | (b)) as u16
}

static TELE: [i32; 64 * 2] = {
    let mut t = [0i32; 128];
    let init: [i32; 54] = [
        133, 229, -1, -1, 143, 206, 370, 191, 370, 179, 370, 167, 370, 155, 370, 143, 370, 131,
        130, 123, -1, -1, -1, -1, 458, 108, 458, 96, 458, 84, 458, 72, 458, 60, 225, 123, -1, -1,
        -1, -1, 162, 180, 164, 167, 194, 146, 174, 115, 139, 149, 205, 132, 0, 0,
    ];
    let mut i = 0;
    while i < init.len() {
        t[i] = init[i];
        i += 1;
    }
    t
};

static MIRROR_POS: [i32; 26 * 2] = [
    346, 210, 346, 222, 346, 234, 346, 246, 346, 258, 346, 270, 346, 282, 346, 294, 384, 210, 384,
    222, 384, 234, 384, 246, 384, 258, 384, 270, 384, 282, 384, 294, 429, 210, 429, 222, 429, 234,
    429, 246, 429, 258, 429, 270, 429, 282, 429, 294, 469, 210, 469, 222,
];

/// Modal popup state (teleporter, clan, tutor, color picker).
pub struct PopupState {
    pub teleporter: i32,
    pub clan_offset: i32,
    pub tutor_text: [u8; 1024],
    pub show_tutor: i32,
    pub show_color: i32,
    pub show_cur: i32,
    pub show_color_c: [i32; 3],
    pub show_cx: i32,
    col_anim: i32,
    col_step: i32,
    col_dir: i32,
    pub col_paused: bool,
}

impl PopupState {
    pub const fn new() -> Self {
        Self {
            teleporter: 0,
            clan_offset: 0,
            tutor_text: [0u8; 1024],
            show_tutor: 0,
            show_color: 0,
            show_cur: 0,
            show_color_c: [1, 1, 1],
            show_cx: 0,
            col_anim: 4,
            col_step: 0,
            col_dir: 0,
            col_paused: false,
        }
    }
}

pub static mut POPUP_STATE: PopupState = PopupState::new();

pub fn get_teleport(x: i32, y: i32) -> i32 {
    unsafe {
        if POPUP_STATE.teleporter == 0 {
            return -1;
        }
        let modern = crate::RENDER_CFG.modern_hud != 0;
        let (tx, ty) = if modern {
            let sx = x + crate::display::window::VIEW.x_offset;
            let sy = y + crate::display::window::VIEW.y_offset;
            let rect = crate::gui::layout::compute_modern_teleport_rect(
                crate::display::window::VIEW.XRES,
                crate::display::window::VIEW.YRES,
            );
            match crate::gui::layout::hit_test_modern_teleport_frame(sx, sy, rect) {
                1 => return 1099, // Close [X]
                2 => return 1042, // Clan Page 1/2 toggle
                -1 => return -1,
                _ => {}
            }
            (
                rect[0] + 14 - crate::display::window::VIEW.x_offset,
                rect[1] + 38 - crate::display::window::VIEW.y_offset,
            )
        } else {
            (TELE_X, TELE_Y)
        };
        let mt = &*(&raw const WORLD.may_teleport);
        for n in 0..64usize {
            if TELE[n * 2] == 0 {
                break;
            }
            if TELE[n * 2] == -1 || mt[n] == 0 {
                continue;
            }
            let (px, py) = if modern {
                match crate::gui::layout::modern_teleport_pin_pos(0, n) {
                    Some(pos) => pos,
                    None => continue,
                }
            } else {
                (TELE[n * 2], TELE[n * 2 + 1])
            };
            if (px + tx - x).abs() < 9 && (py + ty - y).abs() < 8 {
                return n as i32;
            }
        }
        for n in 0..8usize {
            if mt[n + 64 + POPUP_STATE.clan_offset as usize] == 0 {
                continue;
            }
            let (px, py) = if modern {
                crate::gui::layout::modern_teleport_pin_pos(1, n)
                    .unwrap_or((336, 38 + n as i32 * 13))
            } else {
                (337, 24 + n as i32 * 12)
            };
            if (px + tx - x).abs() < 12 && (py + ty - y).abs() < 7 {
                return (n + 64) as i32;
            }
        }
        for n in 0..8usize {
            if 8 + POPUP_STATE.clan_offset + n as i32 == 31 {
                continue;
            }
            if mt[n + 64 + 8 + POPUP_STATE.clan_offset as usize] == 0 {
                continue;
            }
            let (px, py) = if modern {
                crate::gui::layout::modern_teleport_pin_pos(1, n + 8)
                    .unwrap_or((408, 38 + n as i32 * 13))
            } else {
                (389, 24 + n as i32 * 12)
            };
            if (px + tx - x).abs() < 12 && (py + ty - y).abs() < 7 {
                return (n + 64 + 8) as i32;
            }
        }
        for n in 0..26usize {
            let (px, py) = if modern {
                crate::gui::layout::modern_teleport_pin_pos(2, n)
                    .unwrap_or((MIRROR_POS[n * 2], MIRROR_POS[n * 2 + 1]))
            } else {
                (MIRROR_POS[n * 2], MIRROR_POS[n * 2 + 1])
            };
            if (px + tx - x).abs() < 10 && (py + ty - y).abs() < 7 {
                return (n + 101) as i32;
            }
        }
        if !modern && (389 + tx - x).abs() < 8 && (24 + 8 * 12 + ty - y).abs() < 8 {
            return 1042;
        }
        if modern {
            1098
        } else {
            -1
        }
    }
}

pub fn display_teleport() {
    unsafe {
        if POPUP_STATE.teleporter == 0 {
            return;
        }
        let sprite = if POPUP_STATE.clan_offset == 0 { 53519 } else { 53520 };
        if crate::RENDER_CFG.modern_hud != 0 {
            let rect = crate::gui::layout::compute_modern_teleport_rect(
                crate::display::window::VIEW.XRES,
                crate::display::window::VIEW.YRES,
            );
            let map_x0 = rect[0] + 14;
            let map_y0 = rect[1] + 38;
            crate::hd_draw_modern_teleport_frame(POPUP_STATE.clan_offset);

            let mt = &*(&raw const WORLD.may_teleport);
            let mut pins = Vec::with_capacity(72);
            let mut hover_label = String::new();
            for n in 0..64usize {
                if TELE[n * 2] == 0 {
                    break;
                }
                if TELE[n * 2] == -1 {
                    continue;
                }
                let Some((px, py)) = crate::gui::layout::modern_teleport_pin_pos(0, n) else {
                    continue;
                };
                let label =
                    crate::gui::layout::modern_teleport_world_label(n).unwrap_or("").to_string();
                let state = if mt[n] == 0 {
                    0
                } else if SEL.telsel == n as i32 {
                    hover_label =
                        if label.is_empty() { format!("Waystone #{n}") } else { label.clone() };
                    2
                } else {
                    1
                };
                pins.push(crate::renderer::ui::drawers::TeleportPin {
                    x: px,
                    y: py,
                    state,
                    label,
                    compact: false,
                });
            }
            for n in 0..8usize {
                let idx = n + 64 + POPUP_STATE.clan_offset as usize;
                let (px, py) = crate::gui::layout::modern_teleport_pin_pos(1, n)
                    .unwrap_or((336, 38 + n as i32 * 13));
                let cname = format!("Clan {}", 1 + n + POPUP_STATE.clan_offset as usize);
                let state = if mt[idx] == 0 {
                    0
                } else if SEL.telsel == (n + 64) as i32 {
                    hover_label = cname.clone();
                    2
                } else {
                    1
                };
                pins.push(crate::renderer::ui::drawers::TeleportPin {
                    x: px,
                    y: py,
                    state,
                    label: cname,
                    compact: false,
                });
            }
            for n in 0..8usize {
                if 8 + POPUP_STATE.clan_offset + n as i32 == 31 {
                    continue;
                }
                let idx = n + 64 + 8 + POPUP_STATE.clan_offset as usize;
                let (px, py) = crate::gui::layout::modern_teleport_pin_pos(1, n + 8)
                    .unwrap_or((408, 38 + n as i32 * 13));
                let cname = format!("Clan {}", 9 + n + POPUP_STATE.clan_offset as usize);
                let state = if mt[idx] == 0 {
                    0
                } else if SEL.telsel == (n + 64 + 8) as i32 {
                    hover_label = cname.clone();
                    2
                } else {
                    1
                };
                pins.push(crate::renderer::ui::drawers::TeleportPin {
                    x: px,
                    y: py,
                    state,
                    label: cname,
                    compact: false,
                });
            }
            for n in 0..26usize {
                let (px, py) = crate::gui::layout::modern_teleport_pin_pos(2, n)
                    .unwrap_or((MIRROR_POS[n * 2], MIRROR_POS[n * 2 + 1]));
                let mname = format!("M{}", n + 1);
                let state = if SEL.telsel == (n + 101) as i32 {
                    hover_label = format!("Mirror #{}", n + 1);
                    2
                } else if SYNC.newmirror == (n + 1) as i32 {
                    3
                } else {
                    1
                };
                pins.push(crate::renderer::ui::drawers::TeleportPin {
                    x: px,
                    y: py,
                    state,
                    label: mname,
                    compact: true,
                });
            }
            crate::hd_draw_modern_teleport_pins(map_x0, map_y0, &pins, &hover_label);
            return;
        }
        dd_copysprite(sprite, TELE_X + 520 / 2, TELE_Y + 320 / 2, 14, 0);

        let mt = &*(&raw const WORLD.may_teleport);
        for n in 0..64usize {
            if TELE[n * 2] == 0 {
                break;
            }
            if TELE[n * 2] == -1 {
                continue;
            }
            let emy = if mt[n] == 0 {
                0
            } else if SEL.telsel == n as i32 {
                2
            } else {
                1
            };
            dx_copysprite_emerald(TELE[n * 2] + TELE_X, TELE[n * 2 + 1] + TELE_Y, 2, emy);
        }

        for n in 0..8usize {
            let idx = n + 64 + POPUP_STATE.clan_offset as usize;
            let emy = if mt[idx] == 0 {
                0
            } else if SEL.telsel == idx as i32 {
                2
            } else {
                1
            };
            dx_copysprite_emerald(337 + TELE_X, 24 + n as i32 * 12 + TELE_Y, 3, emy);
        }

        for n in 0..8usize {
            if 8 + POPUP_STATE.clan_offset + n as i32 == 31 {
                continue;
            }
            let idx = n + 64 + 8 + POPUP_STATE.clan_offset as usize;
            let emy = if mt[idx] == 0 {
                0
            } else if SEL.telsel == idx as i32 {
                2
            } else {
                1
            };
            dx_copysprite_emerald(389 + TELE_X, 24 + n as i32 * 12 + TELE_Y, 3, emy);
        }

        for n in 0..26usize {
            let emy = if SEL.telsel == (n + 101) as i32 {
                2
            } else if SYNC.newmirror == (n + 1) as i32 {
                1
            } else {
                0
            };
            dx_copysprite_emerald(
                MIRROR_POS[n * 2] + TELE_X,
                MIRROR_POS[n * 2 + 1] + TELE_Y,
                1,
                emy,
            );
        }

        let emy = if SEL.telsel == 1042 { 2 } else { 1 };
        dx_copysprite_emerald(389 + TELE_X, 24 + 8 * 12 + TELE_Y, 2, emy);
    }
}

pub fn display_tutor() {
    unsafe {
        if POPUP_STATE.show_tutor == 0 {
            return;
        }
        if crate::RENDER_CFG.modern_hud != 0 {
            let bytes = std::ffi::CStr::from_ptr(
                (*(&raw const POPUP_STATE.tutor_text)).as_ptr() as *const c_char
            )
            .to_bytes();
            let text = String::from_utf8_lossy(bytes);
            crate::hd_draw_modern_tutor_hint(&text);
            return;
        }
        let bg = rgb2scr_at(irgb(24, 22, 16) as usize);
        let bd = rgb2scr_at(irgb(12, 10, 4) as usize);
        let fg = rgb2scr_at(irgb(0, 0, 0) as usize);
        dd_rect(220, 350, 630, 426, bg);
        dd_line(220, 350, 630, 350, bd);
        dd_line(630, 350, 630, 426, bd);
        dd_line(220, 426, 360, 426, bd);
        dd_line(220, 350, 220, 426, bd);

        let mut x = 224i32;
        let mut y = 354i32;
        let mx = 626i32;
        let my = 416i32;
        let mut p = (*(&raw const POPUP_STATE.tutor_text)).as_ptr();
        let mut buf = [0u8; 80];

        while *p != 0 {
            while *p == b' ' {
                p = p.add(1);
            }
            while *p == b'$' {
                p = p.add(1);
                x = 224;
                y += 10;
                if y >= my {
                    break;
                }
            }
            let mut n = 0usize;
            while *p != 0 && *p != b' ' && *p != b'$' && n < 79 {
                buf[n] = *p;
                n += 1;
                p = p.add(1);
            }
            buf[n] = 0;
            let len = dd_textlength(0, buf.as_ptr() as *const c_char);
            if x + len >= mx {
                x = 224;
                y += 10;
            }
            if y >= my {
                break;
            }
            dd_drawtext(x, y, fg, 0, buf.as_ptr() as *const c_char);
            x += len + 4;
        }
    }
}

pub fn display_color() {
    unsafe {
        if POPUP_STATE.show_color == 0 {
            return;
        }
        let modern = crate::RENDER_CFG.modern_hud != 0;
        if modern {
            let cur =
                (*(&raw const POPUP_STATE.show_color_c))[POPUP_STATE.show_cur as usize] as u16;
            crate::hd_draw_modern_color_toolbox(
                POPUP_STATE.show_cur,
                iget_r(cur),
                iget_g(cur),
                iget_b(cur),
                POPUP_STATE.col_paused,
            );
        } else {
            dd_copysprite(51082, COLO_X, COLO_Y, 14, 0);

            dx_copysprite_emerald(
                COLO_X - 38,
                COLO_Y + 40,
                2,
                if POPUP_STATE.show_cur == 0 { 2 } else { 1 },
            );
            dx_copysprite_emerald(
                COLO_X - 26,
                COLO_Y + 40,
                2,
                if POPUP_STATE.show_cur == 1 { 2 } else { 1 },
            );
            dx_copysprite_emerald(
                COLO_X - 14,
                COLO_Y + 40,
                2,
                if POPUP_STATE.show_cur == 2 { 2 } else { 1 },
            );

            let cur =
                (*(&raw const POPUP_STATE.show_color_c))[POPUP_STATE.show_cur as usize] as u16;
            dd_copysprite(51083, COLO_X - 55, COLO_Y - 50 + 64 - iget_r(cur) * 2, 14, 0);
            dd_copysprite(51083, COLO_X - 35, COLO_Y - 50 + 64 - iget_g(cur) * 2, 14, 0);
            dd_copysprite(51083, COLO_X - 15, COLO_Y - 50 + 64 - iget_b(cur) * 2, 14, 0);
        }

        let mut cout = crate::sprite::CharSpriteOut::default();
        let base_cs = (*(&raw const WORLD.map))[MAPDX * MAPDY / 2].csprite as i32;
        let csprite = trans_charno(base_cs, Some(&mut cout));
        let (scale, cr, cg, cb, light, sat) =
            (cout.scale, cout.cr, cout.cg, cout.cb, cout.light, cout.sat);
        let shine = cout.shine;

        let sprite = get_player_sprite(
            csprite,
            POPUP_STATE.col_dir,
            POPUP_STATE.col_anim,
            POPUP_STATE.col_step,
            16,
        );
        if !POPUP_STATE.col_paused {
            POPUP_STATE.col_step += 1;
            if POPUP_STATE.col_step == 16 {
                POPUP_STATE.col_step = 0;
                POPUP_STATE.col_anim += 1;
                if POPUP_STATE.col_anim > 6 {
                    POPUP_STATE.col_anim = 4;
                    POPUP_STATE.col_dir += 2;
                    if POPUP_STATE.col_dir > 7 {
                        POPUP_STATE.col_dir = 0;
                    }
                }
            }
        }

        let colors = *(&raw const POPUP_STATE.show_color_c);
        let mut fx = CDdfx {
            sprite,
            sink: 0,
            scale: scale as u8,
            cr: cr as i8,
            cg: cg as i8,
            cb: cb as i8,
            clight: light as i8,
            sat: sat as i8,
            c1: colors[0] as u16,
            c2: colors[1] as u16,
            c3: colors[2] as u16,
            shine: shine as u16,
            light: 0,
            freeze: 0,
            grid: 0,
            ml: FX_ITEMLIGHT,
            ll: FX_ITEMLIGHT,
            rl: FX_ITEMLIGHT,
            ul: FX_ITEMLIGHT,
            dl: FX_ITEMLIGHT,
            align: DD_OFFSET,
            clipsx: 0,
            clipex: 0,
            clipsy: 0,
            clipey: 0,
        };
        if modern {
            let rect = crate::gui::layout::compute_modern_color_rect(
                crate::display::window::VIEW.XRES,
                crate::display::window::VIEW.YRES,
            );
            let bay_cx = rect[0] + 184 + 57 - crate::display::window::VIEW.x_offset;
            let bay_cy = rect[1] + 42 + 110 - crate::display::window::VIEW.y_offset;
            crate::hd_set_next_ui_icon_box(bay_cx as f32, bay_cy as f32, 108.0);
            dd_copysprite_fx(&mut fx, bay_cx, bay_cy);
        } else {
            dd_copysprite_fx(&mut fx, COLO_X + 30, COLO_Y);
        }
    }
}

pub fn get_color(x: i32, y: i32) -> i32 {
    unsafe {
        if POPUP_STATE.show_color == 0 {
            return -1;
        }
        if crate::RENDER_CFG.modern_hud != 0 {
            let rect = crate::gui::layout::compute_modern_color_rect(
                crate::display::window::VIEW.XRES,
                crate::display::window::VIEW.YRES,
            );
            let sx = x + crate::display::window::VIEW.x_offset;
            let sy = y + crate::display::window::VIEW.y_offset;
            let (code, sval) = crate::gui::layout::hit_test_modern_color(sx, sy, rect);
            if (4..=6).contains(&code) {
                POPUP_STATE.show_cx = sval * 2;
            }
            return code;
        }
        if (x - COLO_X + 38).abs() < 4 && (y - COLO_Y - 39).abs() < 4 {
            return 1;
        }
        if (x - COLO_X + 26).abs() < 4 && (y - COLO_Y - 39).abs() < 4 {
            return 2;
        }
        if (x - COLO_X + 14).abs() < 4 && (y - COLO_Y - 39).abs() < 4 {
            return 3;
        }
        if (x - COLO_X + 50).abs() < 11 && (y - COLO_Y + 18).abs() < 34 {
            POPUP_STATE.show_cx = 64 - (y - COLO_Y + 50);
            return 4;
        }
        if (x - COLO_X + 30).abs() < 11 && (y - COLO_Y + 18).abs() < 34 {
            POPUP_STATE.show_cx = 64 - (y - COLO_Y + 50);
            return 5;
        }
        if (x - COLO_X + 10).abs() < 11 && (y - COLO_Y + 18).abs() < 34 {
            POPUP_STATE.show_cx = 64 - (y - COLO_Y + 50);
            return 6;
        }
        if (x - COLO_X - 43).abs() < 10 && (y - COLO_Y - 39).abs() < 5 {
            return 7;
        }
        if (x - COLO_X - 19).abs() < 10 && (y - COLO_Y - 39).abs() < 5 {
            return 8;
        }
        if x - COLO_X < -60 || x - COLO_X > 60 || y - COLO_Y < -60 || y - COLO_Y > 60 {
            return -1;
        }
        0
    }
}

pub fn cmd_color(nr: i32) {
    unsafe {
        let colors = &mut *(&raw mut POPUP_STATE.show_color_c);
        match nr {
            1 => POPUP_STATE.show_cur = 0,
            2 => POPUP_STATE.show_cur = 1,
            3 => POPUP_STATE.show_cur = 2,
            4 => {
                let val = (POPUP_STATE.show_cx / 2).clamp(1, 31);
                let cur = colors[POPUP_STATE.show_cur as usize] as u16;
                colors[POPUP_STATE.show_cur as usize] = irgb(val, iget_g(cur), iget_b(cur)) as i32;
            }
            5 => {
                let val = (POPUP_STATE.show_cx / 2).clamp(1, 31);
                let cur = colors[POPUP_STATE.show_cur as usize] as u16;
                colors[POPUP_STATE.show_cur as usize] = irgb(iget_r(cur), val, iget_b(cur)) as i32;
            }
            6 => {
                let val = (POPUP_STATE.show_cx / 2).clamp(1, 31);
                let cur = colors[POPUP_STATE.show_cur as usize] as u16;
                colors[POPUP_STATE.show_cur as usize] = irgb(iget_r(cur), iget_g(cur), val) as i32;
            }
            7 => POPUP_STATE.show_color = 0,
            9 => {
                POPUP_STATE.col_paused = true;
                POPUP_STATE.col_dir = (POPUP_STATE.col_dir + 6) % 8;
            }
            10 => {
                POPUP_STATE.col_paused = true;
                POPUP_STATE.col_dir = (POPUP_STATE.col_dir + 2) % 8;
            }
            8 => {
                let mut buf = [0u8; 80];
                for (i, &col) in colors.iter().enumerate() {
                    let c = col as u16;
                    let mut w = &mut buf[..79];
                    let _ = write!(w, "/col{} {} {} {}", i + 1, iget_r(c), iget_g(c), iget_b(c));
                    let written = 79 - w.len();
                    buf[written] = 0;
                    cmd_text(buf.as_ptr() as *const c_char);
                }
            }
            _ => {}
        }
    }
}
