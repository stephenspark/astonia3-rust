//! Teleporter map, tutor hint popup, and character color picker.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use crate::gui::state::sel;
use crate::net::protocol::cmd_text;
use crate::net::{SYNC, WORLD};
use std::ffi::c_char;
use std::io::Write;

use crate::display::cache::dd_copysprite_fx;
use crate::game::overlays::CDdfx;
use crate::sprite::{get_player_sprite, trans_charno};

const DIST: usize = crate::net::server_map::DIST;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;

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

use std::cell::RefCell;

thread_local! {
    pub static POPUP_STATE: RefCell<PopupState> = const { RefCell::new(PopupState::new()) };
}

pub fn get_teleport(x: i32, y: i32) -> i32 {
    let (teleporter, clan_offset) = POPUP_STATE.with_borrow(|p| (p.teleporter, p.clan_offset));
    if teleporter == 0 {
        return -1;
    }
    let sx = x + crate::display::window::view().x_offset;
    let sy = y + crate::display::window::view().y_offset;
    let rect = crate::gui::layout::compute_modern_teleport_rect(
        crate::display::window::view().XRES,
        crate::display::window::view().YRES,
    );
    match crate::gui::layout::hit_test_modern_teleport_frame(sx, sy, rect) {
        1 => return 1099, // Close [X]
        2 => return 1042, // Clan Page 1/2 toggle
        -1 => return -1,
        _ => {}
    }
    let tx = rect[0] + 14 - crate::display::window::view().x_offset;
    let ty = rect[1] + 38 - crate::display::window::view().y_offset;

    let mt = WORLD.with_borrow(|w| w.may_teleport);
    for n in 0..64usize {
        if TELE[n * 2] == 0 {
            break;
        }
        if TELE[n * 2] == -1 || mt[n] == 0 {
            continue;
        }
        let Some((px, py)) = crate::gui::layout::modern_teleport_pin_pos(0, n) else {
            continue;
        };
        if (px + tx - x).abs() < 9 && (py + ty - y).abs() < 8 {
            return n as i32;
        }
    }
    for n in 0..8usize {
        if mt[n + 64 + clan_offset as usize] == 0 {
            continue;
        }
        let (px, py) =
            crate::gui::layout::modern_teleport_pin_pos(1, n).unwrap_or((336, 38 + n as i32 * 13));
        if (px + tx - x).abs() < 12 && (py + ty - y).abs() < 7 {
            return (n + 64) as i32;
        }
    }
    for n in 0..8usize {
        if 8 + clan_offset + n as i32 == 31 {
            continue;
        }
        if mt[n + 64 + 8 + clan_offset as usize] == 0 {
            continue;
        }
        let (px, py) = crate::gui::layout::modern_teleport_pin_pos(1, n + 8)
            .unwrap_or((408, 38 + n as i32 * 13));
        if (px + tx - x).abs() < 12 && (py + ty - y).abs() < 7 {
            return (n + 64 + 8) as i32;
        }
    }
    for n in 0..26usize {
        let (px, py) = crate::gui::layout::modern_teleport_pin_pos(2, n)
            .unwrap_or((MIRROR_POS[n * 2], MIRROR_POS[n * 2 + 1]));
        if (px + tx - x).abs() < 10 && (py + ty - y).abs() < 7 {
            return (n + 101) as i32;
        }
    }
    1098
}

pub fn display_teleport() {
    let (teleporter, clan_offset) = POPUP_STATE.with_borrow(|p| (p.teleporter, p.clan_offset));
    if teleporter == 0 {
        return;
    }
    let rect = crate::gui::layout::compute_modern_teleport_rect(
        crate::display::window::view().XRES,
        crate::display::window::view().YRES,
    );
    let map_x0 = rect[0] + 14;
    let map_y0 = rect[1] + 38;
    crate::hd_draw_modern_teleport_frame(clan_offset);

    let mt = WORLD.with_borrow(|w| w.may_teleport);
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
        let label = crate::gui::layout::modern_teleport_world_label(n).unwrap_or("").to_string();
        let state = if mt[n] == 0 {
            0
        } else if sel().telsel == n as i32 {
            hover_label = if label.is_empty() { format!("Waystone #{n}") } else { label.clone() };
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
        let idx = n + 64 + clan_offset as usize;
        let (px, py) =
            crate::gui::layout::modern_teleport_pin_pos(1, n).unwrap_or((336, 38 + n as i32 * 13));
        let cname = format!("Clan {}", 1 + n + clan_offset as usize);
        let state = if mt[idx] == 0 {
            0
        } else if sel().telsel == (n + 64) as i32 {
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
        if 8 + clan_offset + n as i32 == 31 {
            continue;
        }
        let idx = n + 64 + 8 + clan_offset as usize;
        let (px, py) = crate::gui::layout::modern_teleport_pin_pos(1, n + 8)
            .unwrap_or((408, 38 + n as i32 * 13));
        let cname = format!("Clan {}", 9 + n + clan_offset as usize);
        let state = if mt[idx] == 0 {
            0
        } else if sel().telsel == (n + 64 + 8) as i32 {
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
        let state = if sel().telsel == (n + 101) as i32 {
            hover_label = format!("Mirror #{}", n + 1);
            2
        } else if SYNC.with_borrow(|s| s.newmirror) == (n + 1) as i32 {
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
}

pub fn display_tutor() {
    unsafe {
        let tutor_copy =
            POPUP_STATE.with_borrow(|p| if p.show_tutor == 0 { None } else { Some(p.tutor_text) });
        let Some(tutor_text) = tutor_copy else {
            return;
        };
        let bytes = std::ffi::CStr::from_ptr(tutor_text.as_ptr() as *const c_char).to_bytes();
        let text = String::from_utf8_lossy(bytes);
        crate::hd_draw_modern_tutor_hint(&text);
    }
}

pub fn display_color() {
    let Some((show_cur, colors, col_dir, col_anim, col_step, col_paused)) = POPUP_STATE
        .with_borrow_mut(|pop| {
            if pop.show_color == 0 {
                return None;
            }
            let snap = (
                pop.show_cur,
                pop.show_color_c,
                pop.col_dir,
                pop.col_anim,
                pop.col_step,
                pop.col_paused,
            );
            if !pop.col_paused {
                pop.col_step += 1;
                if pop.col_step == 16 {
                    pop.col_step = 0;
                    pop.col_anim += 1;
                    if pop.col_anim > 6 {
                        pop.col_anim = 4;
                        pop.col_dir += 2;
                        if pop.col_dir > 7 {
                            pop.col_dir = 0;
                        }
                    }
                }
            }
            Some(snap)
        })
    else {
        return;
    };
    let cur = colors[show_cur as usize] as u16;
    crate::hd_draw_modern_color_toolbox(
        show_cur,
        iget_r(cur),
        iget_g(cur),
        iget_b(cur),
        col_paused,
    );

    let mut cout = crate::sprite::CharSpriteOut::default();
    let base_cs = WORLD.with_borrow(|w| w.map[MAPDX * MAPDY / 2].csprite as i32);
    let csprite = trans_charno(base_cs, Some(&mut cout));
    let (scale, cr, cg, cb, light, sat) =
        (cout.scale, cout.cr, cout.cg, cout.cb, cout.light, cout.sat);
    let shine = cout.shine;

    let sprite = get_player_sprite(csprite, col_dir, col_anim, col_step, 16);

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
    let rect = crate::gui::layout::compute_modern_color_rect(
        crate::display::window::view().XRES,
        crate::display::window::view().YRES,
    );
    let bay_cx = rect[0] + 184 + 57 - crate::display::window::view().x_offset;
    let bay_cy = rect[1] + 42 + 110 - crate::display::window::view().y_offset;
    crate::hd_set_next_ui_icon_box(bay_cx as f32, bay_cy as f32, 108.0);
    dd_copysprite_fx(&mut fx, bay_cx, bay_cy);
}

pub fn get_color(x: i32, y: i32) -> i32 {
    if POPUP_STATE.with_borrow(|p| p.show_color == 0) {
        return -1;
    }
    let rect = crate::gui::layout::compute_modern_color_rect(
        crate::display::window::view().XRES,
        crate::display::window::view().YRES,
    );
    let sx = x + crate::display::window::view().x_offset;
    let sy = y + crate::display::window::view().y_offset;
    let (code, sval) = crate::gui::layout::hit_test_modern_color(sx, sy, rect);
    if (4..=6).contains(&code) {
        POPUP_STATE.with_borrow_mut(|p| p.show_cx = sval * 2);
    }
    code
}

pub fn cmd_color(nr: i32) {
    let apply_colors = POPUP_STATE.with_borrow_mut(|pop| {
        match nr {
            1 => pop.show_cur = 0,
            2 => pop.show_cur = 1,
            3 => pop.show_cur = 2,
            4 => {
                let val = (pop.show_cx / 2).clamp(1, 31);
                let cur = pop.show_color_c[pop.show_cur as usize] as u16;
                pop.show_color_c[pop.show_cur as usize] =
                    irgb(val, iget_g(cur), iget_b(cur)) as i32;
            }
            5 => {
                let val = (pop.show_cx / 2).clamp(1, 31);
                let cur = pop.show_color_c[pop.show_cur as usize] as u16;
                pop.show_color_c[pop.show_cur as usize] =
                    irgb(iget_r(cur), val, iget_b(cur)) as i32;
            }
            6 => {
                let val = (pop.show_cx / 2).clamp(1, 31);
                let cur = pop.show_color_c[pop.show_cur as usize] as u16;
                pop.show_color_c[pop.show_cur as usize] =
                    irgb(iget_r(cur), iget_g(cur), val) as i32;
            }
            7 => pop.show_color = 0,
            9 => {
                pop.col_paused = true;
                pop.col_dir = (pop.col_dir + 6) % 8;
            }
            10 => {
                pop.col_paused = true;
                pop.col_dir = (pop.col_dir + 2) % 8;
            }
            8 => return Some(pop.show_color_c),
            _ => {}
        }
        None
    });
    if let Some(colors) = apply_colors {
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
}
