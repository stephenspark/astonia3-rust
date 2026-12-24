//! Equipment, look, inventory, container, scrollbars, held item, skills, and hotkey bar rendering.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use crate::gui::state::{
    gui_colors, gui_panel, input, max_keytab, sel, weaname, weatab, GUI_BUFS, GUI_RT, KEYTAB,
};
use crate::net::{player_state, vitals, CON, LOOK, SYNC, WORLD};
use std::ffi::c_char;
use std::io::Write;

use crate::display::cache::dd_copysprite_fx;
use crate::display::color::dd_copysprite;
use crate::display::text::{
    dd_drawtext, dd_drawtext_break, dd_more_clip, dd_pop_clip, dd_push_clip, dd_rect,
};
use crate::game::overlays::CDdfx;
use crate::gui::math::{dx_copysprite_emerald, dx_drawtext_gold};
use crate::sprite::{additional_sprite, get_player_sprite, trans_asprite, trans_charno};

const INVDX: usize = 4;
const CONDX: usize = 4;
const SKLWIDTH: i32 = 145;

const SPR_ITPAD: i32 = 13;
const SPR_ITSEL: i32 = 14;
const SPR_SCRBAR: i32 = 26;
const SPR_SCRUP: i32 = 27;
const SPR_SCRLT: i32 = 28;
const SPR_SCRDW: i32 = 29;
const SPR_SCRRT: i32 = 30;
const SPR_TEXTF: i32 = 35;

const DD_OFFSET: i8 = 0;
const DD_CENTER: i32 = 1;
const DD_RIGHT: i32 = 2;
const DD_LEFT: i32 = 0;
const DD_LARGE: i32 = 0;
const DD_SMALL: i32 = 8;
const DD_FRAME: i32 = 16;
const DD_NORMAL: i32 = 2;

const DDFX_BRIGHT: i32 = 0;
const DDFX_NLIGHT: i32 = 15;
const FX_ITEMLIGHT: i8 = DDFX_NLIGHT as i8;
const FX_ITEMBRIGHT: i8 = DDFX_BRIGHT as i8;

const BUTF_NOHIT: i32 = 1 << 1;

const DOT_CON: usize = 4;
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
const BUT_JNK: usize = 68;

const CMD_JUNK_ITEM: i32 = 54;

const IF_WNHEAD: u32 = 1 << 5;
const IF_WNNECK: u32 = 1 << 6;
const IF_WNBODY: u32 = 1 << 7;
const IF_WNARMS: u32 = 1 << 8;
const IF_WNBELT: u32 = 1 << 9;
const IF_WNLEGS: u32 = 1 << 10;
const IF_WNFEET: u32 = 1 << 11;
const IF_WNLHAND: u32 = 1 << 12;
const IF_WNRHAND: u32 = 1 << 13;
const IF_WNCLOAK: u32 = 1 << 14;
const IF_WNLRING: u32 = 1 << 15;
const IF_WNRRING: u32 = 1 << 16;
const IF_WNTWOHANDED: u32 = 1 << 17;

const STV_EMPTYLINE: i32 = -1;
const STV_JUSTAVALUE: i32 = -2;

const V_HP: i32 = 0;
const V_ENDURANCE: i32 = 1;
const V_MANA: i32 = 2;
const V_ARMOR: i32 = 7;
const V_WEAPON: i32 = 8;
const V_LIGHT: i32 = 9;
const V_SPEED: i32 = 10;
const V_COLD: i32 = 41;
const V_PROFBASE: i32 = 43;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CSklTab {
    pub v: i32,
    pub button: i32,
    pub name: [u8; 80],
    pub base: i32,
    pub curr: i32,
    pub raisecost: i32,
    pub barsize: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CKeyTab {
    pub keycode: i32,
    pub userdef: i32,
    pub vk_item: i32,
    pub vk_char: i32,
    pub vk_spell: i32,
    pub name: [u8; 40],
    pub tgt: i32,
    pub cl_spell: i32,
    pub skill: i32,
    pub usetime: u32,
}

const _: () = assert!(std::mem::size_of::<CSklTab>() == 104);
const _: () = assert!(std::mem::size_of::<CKeyTab>() == 76);

use std::cell::Cell;

#[derive(Copy, Clone)]
struct LookPreview {
    anim: i32,
    step: i32,
    dir: i32,
}

thread_local! {
    static LOOK_PREVIEW: Cell<LookPreview> = const { Cell::new(LookPreview { anim: 4, step: 0, dir: 0 }) };
}

#[inline]
fn zero_fx() -> CDdfx {
    CDdfx {
        sprite: 0,
        sink: 0,
        scale: 100,
        cr: 0,
        cg: 0,
        cb: 0,
        clight: 0,
        sat: 0,
        c1: 0,
        c2: 0,
        c3: 0,
        shine: 0,
        light: 0,
        freeze: 0,
        grid: 0,
        ml: 0,
        ll: 0,
        rl: 0,
        ul: 0,
        dl: 0,
        align: 0,
        clipsx: 0,
        clipex: 0,
        clipsy: 0,
        clipey: 0,
    }
}

#[inline]
unsafe fn build_item_fx(raw_sprite: i32, ml: i8, align: i8) -> CDdfx {
    let mut fx = zero_fx();
    let mut aout = crate::sprite::AspriteOut::default();
    fx.sprite = trans_asprite(0, raw_sprite, SYNC.with_borrow(|s| s.tick), &mut aout);
    fx.c1 = aout.c1;
    fx.c2 = aout.c2;
    fx.c3 = aout.c3;
    fx.cr = aout.cr as i8;
    fx.cg = aout.cg as i8;
    fx.cb = aout.cb as i8;
    fx.clight = aout.light as i8;
    fx.sat = aout.sat as i8;
    fx.shine = aout.shine;
    fx.scale = aout.scale;
    fx.sink = 0;
    fx.align = align;
    fx.ml = ml;
    fx.ll = ml;
    fx.rl = ml;
    fx.ul = ml;
    fx.dl = ml;
    fx
}

#[inline]
unsafe fn draw_modern_slot_well(x: i32, y: i32, selected: bool) {
    crate::hd_draw_ui_slot_well(
        x,
        y,
        36,
        selected,
        crate::display::window::view().x_offset,
        crate::display::window::view().y_offset,
    );
}

pub fn display_wear() {
    unsafe {
        let items = WORLD.with_borrow(|w| w.item);
        let iflags = WORLD.with_borrow(|w| w.item_flags);
        let (con_cnt, con_kind, iprice) = CON.with_borrow(|c| (c.cnt, c.kind, c.itemprice));
        let wt = &weatab;
        let wn = &weaname;
        let modern = crate::render_cfg().modern_hud != 0;

        if modern {
            let ([bx0, by0, bx1, by1], _, _) = crate::gui::layout::compute_modern_drawer_rects(
                crate::display::window::view().XRES,
                crate::display::window::view().YRES,
                crate::display::window::view().x_offset,
                crate::display::window::view().y_offset,
            );
            let div_col = rgb565(92, 74, 48);
            let conn_col = rgb565(56, 46, 32);
            let hdr_col = rgb565(198, 166, 108);
            let ghost_col = rgb565(120, 108, 86);
            let chip_bg = rgb565(18, 16, 14);
            let chip_lbl = rgb565(168, 144, 98);

            // Section headers & crisp hairlines
            dd_drawtext(bx0 + 80, by0 + 39, hdr_col, DD_CENTER | DD_SMALL, c"EQUIPMENT".as_ptr());
            dd_rect(bx0 + 20, by0 + 48, bx0 + 140, by0 + 49, div_col);
            dd_drawtext(bx0 + 232, by0 + 39, hdr_col, DD_CENTER | DD_SMALL, c"BACKPACK".as_ptr());
            dd_rect(bx0 + 156, by0 + 48, bx0 + 338, by0 + 49, div_col);
            dd_rect(bx0 + 148, by0 + 39, bx0 + 149, by0 + 227, div_col);
            dd_rect(bx0 + 156, by0 + 203, bx0 + 338, by0 + 204, div_col);

            // Subtle paper-doll silhouette connectors behind slot pads
            let col_l = bx0 + 38;
            let col_c = bx0 + 80;
            let col_r = bx0 + 122;
            let r0 = by0 + 68;
            let r1 = by0 + 104;
            let r2 = by0 + 140;
            let r4 = by0 + 212;
            dd_rect(col_c, r0, col_c + 1, r4, conn_col);
            dd_rect(col_l, r1, col_r, r1 + 1, conn_col);
            dd_rect(col_l, r2, col_r, r2 + 1, conn_col);

            // Always-visible Junk button (modern footer)
            let [jx0, jy0, jx1, jy1] = crate::gui::layout::modern_junk_rect(bx0, by0);
            let hov_jnk = sel().butsel == BUT_JNK as i32;
            let holding = input().vk_item != 0;
            let j_bdr = if hov_jnk && holding {
                rgb565(224, 96, 82)
            } else if hov_jnk {
                rgb565(184, 128, 72)
            } else if holding {
                rgb565(156, 62, 54)
            } else {
                div_col
            };
            let j_bg = if hov_jnk && holding {
                rgb565(72, 22, 20)
            } else if hov_jnk {
                rgb565(48, 30, 22)
            } else {
                rgb565(24, 18, 16)
            };
            let j_txt = if hov_jnk && holding {
                rgb565(252, 168, 152)
            } else if hov_jnk {
                rgb565(232, 188, 124)
            } else if holding {
                rgb565(212, 118, 106)
            } else {
                rgb565(156, 134, 98)
            };
            dd_rect(jx0, jy0, jx1, jy1, j_bdr);
            dd_rect(jx0 + 1, jy0 + 1, jx1 - 1, jy1 - 1, j_bg);
            dd_drawtext((jx0 + jx1) / 2, jy0 + 6, j_txt, DD_CENTER | DD_SMALL, c"JUNK".as_ptr());

            // Live ARM / WPN stat chips flanking FEET (Row 4)
            let (arm_val, wpn_val) = WORLD.with_borrow(|w| {
                (w.value[0][V_ARMOR as usize] as f64 / 20.0, w.value[0][V_WEAPON as usize])
            });
            let mut arm_buf = [0u8; 24];
            let mut aw = &mut arm_buf[..23];
            let _ = write!(aw, "{arm_val:.1}");
            let alen = 23 - aw.len();
            arm_buf[alen] = 0;
            let mut wpn_buf = [0u8; 24];
            let mut ww = &mut wpn_buf[..23];
            let _ = write!(ww, "{wpn_val}");
            let wlen = 23 - ww.len();
            wpn_buf[wlen] = 0;

            dd_rect(bx0 + 18, by0 + 199, bx0 + 58, by0 + 225, div_col);
            dd_rect(bx0 + 19, by0 + 200, bx0 + 57, by0 + 224, chip_bg);
            dd_drawtext(bx0 + 38, by0 + 203, chip_lbl, DD_CENTER | DD_SMALL, c"ARM".as_ptr());
            dd_drawtext(
                bx0 + 38,
                by0 + 213,
                gui_colors().white,
                DD_CENTER | DD_SMALL,
                arm_buf.as_ptr() as *const c_char,
            );

            dd_rect(bx0 + 102, by0 + 199, bx0 + 142, by0 + 225, div_col);
            dd_rect(bx0 + 103, by0 + 200, bx0 + 141, by0 + 224, chip_bg);
            dd_drawtext(bx0 + 122, by0 + 203, chip_lbl, DD_CENTER | DD_SMALL, c"WPN".as_ptr());
            dd_drawtext(
                bx0 + 122,
                by0 + 213,
                gui_colors().white,
                DD_CENTER | DD_SMALL,
                wpn_buf.as_ptr() as *const c_char,
            );
            let _ = (bx1, by1);

            const GHOST_LABELS: [&std::ffi::CStr; 12] = [
                c"RING", c"MAIN", c"OFF", c"RING", c"NECK", c"HEAD", c"BACK", c"BODY", c"BELT",
                c"ARMS", c"LEGS", c"FEET",
            ];

            GUI_BUFS.with_borrow(|bufs| {
                let btns = &bufs.but_vec;
                for (i, bt) in btns[BUT_WEA_BEG..=BUT_WEA_END].iter().enumerate() {
                    let x = bt.x;
                    let y = bt.y;
                    let slot = wt[i] as usize;
                    let two_handed_locked = i == 2
                        && items[wt[1] as usize] != 0
                        && (iflags[wt[1] as usize] & IF_WNTWOHANDED as i32) != 0;

                    draw_modern_slot_well(x, y, i as i32 == sel().weasel);
                    if two_handed_locked {
                        dd_rect(x - 16, y - 16, x + 16, y + 16, rgb565(138, 48, 44));
                        dd_rect(x - 15, y - 15, x + 15, y + 15, rgb565(42, 14, 14));
                        dd_drawtext(
                            x,
                            y - 4,
                            rgb565(224, 110, 98),
                            DD_CENTER | DD_SMALL,
                            c"OFF".as_ptr(),
                        );
                        dd_drawtext(
                            x,
                            y + 4,
                            rgb565(224, 110, 98),
                            DD_CENTER | DD_SMALL,
                            c"2H".as_ptr(),
                        );
                    } else if items[slot] != 0 {
                        let light =
                            if i as i32 == sel().weasel { FX_ITEMBRIGHT } else { FX_ITEMLIGHT };
                        let mut fx = build_item_fx(items[slot], light, DD_CENTER as i8);
                        crate::hd_set_next_ui_icon_box(x as f32, y as f32, 30.0);
                        dd_copysprite_fx(&mut fx, x, y);
                    } else {
                        dd_drawtext(
                            x,
                            y - 3,
                            ghost_col,
                            DD_CENTER | DD_SMALL,
                            GHOST_LABELS[i].as_ptr(),
                        );
                    }

                    if sel().butsel == (BUT_WEA_BEG + i) as i32
                        && input().vk_item == 0
                        && sel().capbut == -1
                    {
                        dd_drawtext(
                            x,
                            y - 20,
                            gui_colors().white,
                            DD_CENTER | DD_SMALL | DD_FRAME,
                            GHOST_LABELS[i].as_ptr(),
                        );
                    }
                    if con_cnt != 0 && con_kind == 2 && iprice[slot] != 0 {
                        dx_drawtext_gold(x, y + 10, gui_colors().text, iprice[slot]);
                    }
                }
            });
            return;
        }

        GUI_BUFS.with_borrow(|bufs| {
            let btns = &bufs.but_vec;
            for (i, bt) in btns[BUT_WEA_BEG..=BUT_WEA_END].iter().enumerate() {
                let x = bt.x;
                let y = bt.y;
                let yt = y + 23;
                let slot = wt[i] as usize;

                dd_copysprite(SPR_ITPAD, x, y, DDFX_NLIGHT, DD_CENTER);
                if i as i32 == sel().weasel {
                    dd_copysprite(SPR_ITSEL, x, y, DDFX_NLIGHT, DD_CENTER);
                }
                if items[slot] != 0 {
                    let light = if i as i32 == sel().weasel { FX_ITEMBRIGHT } else { FX_ITEMLIGHT };
                    let mut fx = build_item_fx(items[slot], light, DD_CENTER as i8);
                    dd_copysprite_fx(&mut fx, x, y);
                }

                let name_ptr = wn[i].as_ptr() as *const c_char;
                if sel().butsel >= BUT_WEA_BEG as i32
                    && sel().butsel <= BUT_WEA_END as i32
                    && input().vk_item == 0
                    && sel().capbut == -1
                {
                    dd_drawtext(
                        x,
                        yt,
                        gui_colors().text,
                        DD_CENTER | DD_SMALL | DD_FRAME,
                        name_ptr,
                    );
                }

                let worn_col = match i {
                    0 if (player_state().cflags & IF_WNRRING) != 0 => Some(gui_colors().white),
                    1 if (player_state().cflags & IF_WNRHAND) != 0 => Some(gui_colors().white),
                    2 if (player_state().cflags & IF_WNLHAND) != 0
                        && (player_state().cflags & IF_WNTWOHANDED) == 0 =>
                    {
                        Some(gui_colors().white)
                    }
                    2 if (player_state().cflags & IF_WNTWOHANDED) != 0 => Some(gui_colors().red),
                    3 if (player_state().cflags & IF_WNLRING) != 0 => Some(gui_colors().white),
                    4 if (player_state().cflags & IF_WNNECK) != 0 => Some(gui_colors().white),
                    5 if (player_state().cflags & IF_WNHEAD) != 0 => Some(gui_colors().white),
                    6 if (player_state().cflags & IF_WNCLOAK) != 0 => Some(gui_colors().white),
                    7 if (player_state().cflags & IF_WNBODY) != 0 => Some(gui_colors().white),
                    8 if (player_state().cflags & IF_WNBELT) != 0 => Some(gui_colors().white),
                    9 if (player_state().cflags & IF_WNARMS) != 0 => Some(gui_colors().white),
                    10 if (player_state().cflags & IF_WNLEGS) != 0 => Some(gui_colors().white),
                    11 if (player_state().cflags & IF_WNFEET) != 0 => Some(gui_colors().white),
                    _ => None,
                };
                if let Some(col) = worn_col {
                    dd_drawtext(x, yt, col, DD_CENTER | DD_SMALL | DD_FRAME, name_ptr);
                }

                if i == 2
                    && items[wt[1] as usize] != 0
                    && (iflags[wt[1] as usize] & IF_WNTWOHANDED as i32) != 0
                {
                    dd_copysprite(5, x, y, DDFX_NLIGHT, DD_CENTER);
                }
                if con_cnt != 0 && con_kind == 2 && iprice[slot] != 0 {
                    dx_drawtext_gold(x, y + 12, gui_colors().text, iprice[slot]);
                }
            }
        });
    }
}

pub fn display_look() {
    unsafe {
        let modern = crate::render_cfg().modern_hud != 0;
        let look = LOOK.with_borrow(|l| *l);
        let name_ptr = look.name.as_ptr() as *const c_char;
        let desc_ptr = look.desc.as_ptr() as *const c_char;
        if modern {
            let name = std::ffi::CStr::from_ptr(name_ptr).to_string_lossy();
            let desc = std::ffi::CStr::from_ptr(desc_ptr).to_string_lossy();
            crate::hd_draw_modern_look_card(
                &name,
                &desc,
                crate::display::window::view().x_offset,
                crate::display::window::view().y_offset,
            );
        } else {
            dd_copysprite(994, 151, 50, DDFX_NLIGHT, DD_NORMAL);
        }
        let linv = &look.inv;
        let wt = &weatab;

        GUI_BUFS.with_borrow(|bufs| {
            let btns = &bufs.but_vec;
            for (i, bt) in btns[BUT_WEA_BEG..=BUT_WEA_END].iter().enumerate() {
                let (x, y) = if modern {
                    let col = (i % 4) as i32;
                    let row = (i / 4) as i32;
                    (235 + col * 48, 266 + row * 40)
                } else {
                    (bt.x, bt.y + 50)
                };
                if modern {
                    draw_modern_slot_well(x, y, false);
                } else {
                    dd_copysprite(SPR_ITPAD, x, y, DDFX_NLIGHT, DD_CENTER);
                }
                let slot = wt[i] as usize;
                if linv[slot] != 0 {
                    let mut fx = build_item_fx(linv[slot], FX_ITEMLIGHT, DD_CENTER as i8);
                    if modern {
                        crate::hd_set_next_ui_icon_box(x as f32, y as f32, 30.0);
                    }
                    dd_copysprite_fx(&mut fx, x, y);
                }
            }
        });

        if !modern {
            dd_drawtext(220, 100, 0xffff, DD_LEFT, name_ptr);
            dd_drawtext_break(220, 110, 440, 0xffff, DD_LEFT, desc_ptr);
        }

        let mut cout = crate::sprite::CharSpriteOut::default();
        let cs = trans_charno(look.sprite, Some(&mut cout));
        let (scale, cr, cg, cb, light, sat) =
            (cout.scale, cout.cr, cout.cg, cout.cb, cout.light, cout.sat);
        let (c1, c2, c3, shine) = (cout.c1, cout.c2, cout.c3, cout.shine);

        let mut lp = LOOK_PREVIEW.get();
        let mut fx = zero_fx();
        fx.sprite = get_player_sprite(cs, lp.dir, lp.anim, lp.step, 16);
        lp.step += 1;
        if lp.step == 16 {
            lp.step = 0;
            lp.anim += 1;
            if lp.anim > 6 {
                lp.anim = 4;
                lp.dir += 2;
                if lp.dir > 7 {
                    lp.dir = 0;
                }
            }
        }
        LOOK_PREVIEW.set(lp);
        fx.scale = scale as u8;
        fx.shine = shine as u16;
        fx.cr = cr as i8;
        fx.cg = cg as i8;
        fx.cb = cb as i8;
        fx.clight = light as i8;
        fx.sat = sat as i8;
        if look.sprite < 120 {
            fx.c1 = look.c1 as u16;
            fx.c2 = look.c2 as u16;
            fx.c3 = look.c3 as u16;
        } else {
            fx.c1 = c1 as u16;
            fx.c2 = c2 as u16;
            fx.c3 = c3 as u16;
        }
        fx.sink = 0;
        fx.align = DD_OFFSET;
        fx.ml = FX_ITEMLIGHT;
        fx.ll = FX_ITEMLIGHT;
        fx.rl = FX_ITEMLIGHT;
        fx.ul = FX_ITEMLIGHT;
        fx.dl = FX_ITEMLIGHT;
        if modern {
            crate::hd_set_next_ui_icon_box(212.0, 174.0, 96.0);
            dd_copysprite_fx(&mut fx, 212, 174);
        } else {
            dd_copysprite_fx(&mut fx, 190, 160);
        }
    }
}

pub fn display_inventory() {
    static FSTR: [&std::ffi::CStr; 4] = [c"F1", c"F2", c"F3", c"F4"];
    unsafe {
        let items = WORLD.with_borrow(|w| w.item);
        let (con_cnt, con_kind, iprice) = CON.with_borrow(|c| (c.cnt, c.kind, c.itemprice));
        let fkeys = GUI_RT.with_borrow(|r| r.fkeyitem);

        GUI_BUFS.with_borrow(|bufs| {
            let btns = &bufs.but_vec;
            for (off, bt) in btns[BUT_INV_BEG..=BUT_INV_END].iter().enumerate() {
                let i = 30 + (gui_panel().invoff as usize) * INVDX + off;
                let c = (i - 2) % 4;
                let x = bt.x;
                let y = bt.y;
                let yt = y + 12;

                if crate::render_cfg().modern_hud != 0 {
                    draw_modern_slot_well(x, y, i as i32 == sel().invsel);
                } else {
                    dd_copysprite(SPR_ITPAD, x, y, DDFX_NLIGHT, DD_CENTER);
                    if i as i32 == sel().invsel {
                        dd_copysprite(SPR_ITSEL, x, y, DDFX_NLIGHT, DD_CENTER);
                    }
                }
                if items[i] != 0 {
                    let light = if i as i32 == sel().invsel { FX_ITEMBRIGHT } else { FX_ITEMLIGHT };
                    let mut fx = build_item_fx(items[i], light, DD_CENTER as i8);
                    if crate::render_cfg().modern_hud != 0 {
                        crate::hd_set_next_ui_icon_box(x as f32, y as f32, 30.0);
                    }
                    dd_copysprite_fx(&mut fx, x, y);
                    let add = additional_sprite(items[i], SYNC.with_borrow(|s| s.tick));
                    if add != 0 {
                        fx.sprite = add;
                        dd_copysprite_fx(&mut fx, x, y);
                    }
                }
                if fkeys[c] == i as i32 {
                    if crate::render_cfg().modern_hud != 0 {
                        // Inset top-left hotkey badge
                        dd_rect(x - 16, y - 16, x, y - 4, rgb565(18, 16, 14));
                        dd_rect(x - 15, y - 5, x - 1, y - 4, rgb565(204, 168, 92));
                        dd_drawtext(
                            x - 8,
                            y - 14,
                            rgb565(242, 212, 138),
                            DD_SMALL | DD_CENTER,
                            FSTR[c].as_ptr(),
                        );
                    } else {
                        dd_drawtext(
                            x,
                            y - 18,
                            gui_colors().text,
                            DD_SMALL | DD_CENTER | DD_FRAME,
                            FSTR[c].as_ptr(),
                        );
                    }
                }
                if con_cnt != 0 && con_kind == 2 && iprice[i] != 0 {
                    dx_drawtext_gold(x, yt, gui_colors().text, iprice[i]);
                }
            }
        });
    }
}

pub fn display_container() {
    unsafe {
        let con = CON.with_borrow(|c| *c);
        if crate::render_cfg().modern_hud == 0 {
            let (dx, dy) = GUI_BUFS.with_borrow(|b| (b.dot_vec[DOT_CON].x, b.dot_vec[DOT_CON].y));
            dd_copysprite(SPR_TEXTF, dx - 20, dy - 55, DDFX_NLIGHT, DD_NORMAL);
            let name_ptr = con.name.as_ptr() as *const c_char;
            if con.kind == 1 {
                dd_drawtext(dx, dy - 50 + 2, gui_colors().text, DD_LEFT | DD_LARGE, name_ptr);
            } else {
                let mut buf = [0u8; 100];
                let name_bytes = std::ffi::CStr::from_ptr(name_ptr).to_bytes();
                let mut w = &mut buf[..99];
                let _ = w.write_all(name_bytes);
                let _ = w.write_all(b"'s Shop");
                let written = 99 - w.len();
                buf[written] = 0;
                dd_drawtext(
                    dx,
                    dy - 50 + 2,
                    gui_colors().text,
                    DD_LEFT | DD_LARGE,
                    buf.as_ptr() as *const c_char,
                );
            }
        } else {
            let (_, [cx0, cy0, _, _], _) = crate::gui::layout::compute_modern_drawer_rects(
                crate::display::window::view().XRES,
                crate::display::window::view().YRES,
                crate::display::window::view().x_offset,
                crate::display::window::view().y_offset,
            );
            let div_col = rgb565(92, 74, 48);
            dd_rect(cx0 + 16, cy0 + 203, cx0 + 182, cy0 + 204, div_col);
            let hint = if con.kind == 2 {
                c"Click: Buy | R-Click: Look"
            } else {
                c"Click: Take | R-Click: Look"
            };
            dd_drawtext(
                cx0 + 99,
                cy0 + 213,
                rgb565(172, 152, 114),
                DD_CENTER | DD_SMALL,
                hint.as_ptr(),
            );
        }

        let cont = &con.items;
        let pr = &con.price;
        GUI_BUFS.with_borrow(|bufs| {
            let btns = &bufs.but_vec;
            for (off, bt) in btns[BUT_CON_BEG..=BUT_CON_END].iter().enumerate() {
                let i = (gui_panel().conoff as usize) * CONDX + off;
                let x = bt.x;
                let y = bt.y;
                let yt = y + 12;

                if crate::render_cfg().modern_hud != 0 {
                    draw_modern_slot_well(x, y, i as i32 == sel().consel);
                } else {
                    dd_copysprite(SPR_ITPAD, x, y, DDFX_NLIGHT, DD_CENTER);
                    if i as i32 == sel().consel {
                        dd_copysprite(SPR_ITSEL, x, y, DDFX_NLIGHT, DD_CENTER);
                    }
                }
                if i as i32 >= con.cnt {
                    continue;
                }
                if cont[i] != 0 {
                    let light = if i as i32 == sel().consel { FX_ITEMBRIGHT } else { FX_ITEMLIGHT };
                    let mut fx = build_item_fx(cont[i], light, DD_CENTER as i8);
                    if crate::render_cfg().modern_hud != 0 {
                        crate::hd_set_next_ui_icon_box(x as f32, y as f32, 30.0);
                    }
                    dd_copysprite_fx(&mut fx, x, y);
                }
                if con.kind == 2 && pr[i] != 0 {
                    let color = if pr[i] > vitals().gold && i as i32 != sel().consel {
                        gui_colors().darkred
                    } else if pr[i] > vitals().gold && i as i32 == sel().consel {
                        gui_colors().red
                    } else if i as i32 == sel().consel {
                        gui_colors().white
                    } else {
                        gui_colors().text
                    };
                    dx_drawtext_gold(x, yt, color, pr[i]);
                }
            }
        });
    }
}

#[inline]
fn rgb565(r: u16, g: u16, b: u16) -> u16 {
    ((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3)
}

unsafe fn draw_modern_scrollbar(
    cx: i32,
    y_up: i32,
    y_tr: i32,
    y_dw: i32,
    hov_up: bool,
    hov_tr: bool,
    hov_dw: bool,
) {
    let track_bg = rgb565(14, 13, 12);
    let track_bdr = rgb565(92, 74, 48);
    let btn_bg = rgb565(32, 28, 24);
    let btn_hov = rgb565(72, 58, 36);
    let gold = rgb565(190, 152, 82);
    let gold_hi = rgb565(238, 200, 122);

    // Recessed track spanning between up and down caps
    let ty0 = y_up + 5;
    let ty1 = y_dw - 5;
    dd_rect(cx - 4, ty0, cx + 4, ty1, track_bdr);
    dd_rect(cx - 3, ty0 + 1, cx + 3, ty1 - 1, track_bg);

    // Up arrow cap
    dd_rect(cx - 4, y_up - 4, cx + 4, y_up + 4, if hov_up { gold_hi } else { track_bdr });
    dd_rect(cx - 3, y_up - 3, cx + 3, y_up + 3, if hov_up { btn_hov } else { btn_bg });
    let ucol = if hov_up { gold_hi } else { gold };
    dd_rect(cx, y_up - 1, cx + 1, y_up, ucol);
    dd_rect(cx - 1, y_up, cx + 2, y_up + 1, ucol);
    dd_rect(cx - 2, y_up + 1, cx + 3, y_up + 2, ucol);

    // Down arrow cap
    dd_rect(cx - 4, y_dw - 4, cx + 4, y_dw + 4, if hov_dw { gold_hi } else { track_bdr });
    dd_rect(cx - 3, y_dw - 3, cx + 3, y_dw + 3, if hov_dw { btn_hov } else { btn_bg });
    let dcol = if hov_dw { gold_hi } else { gold };
    dd_rect(cx - 2, y_dw - 1, cx + 3, y_dw, dcol);
    dd_rect(cx - 1, y_dw, cx + 2, y_dw + 1, dcol);
    dd_rect(cx, y_dw + 1, cx + 1, y_dw + 2, dcol);

    // Unified brushed-gold thumb
    let thumb_y = y_tr.clamp(ty0 + 8, (ty1 - 8).max(ty0 + 8));
    let tcol = if hov_tr { gold_hi } else { gold };
    dd_rect(cx - 3, thumb_y - 7, cx + 3, thumb_y + 7, rgb565(64, 48, 24));
    dd_rect(cx - 2, thumb_y - 6, cx + 2, thumb_y + 6, tcol);
    dd_rect(cx - 1, thumb_y - 4, cx + 1, thumb_y - 2, gold_hi);
}

pub fn display_scrollbars() {
    unsafe {
        let modern = crate::render_cfg().modern_hud != 0;
        let con_cnt = CON.with_borrow(|c| c.cnt);
        let show_left = !modern
            || con_cnt > 0
            || (crate::render_cfg().drawer_mode == 2
                && gui_panel().display_help == 0
                && gui_panel().display_quest == 0);
        let show_right = !modern || con_cnt > 0 || crate::render_cfg().drawer_mode == 1;

        if show_left {
            let (up, tr, dw) = GUI_BUFS.with_borrow(|b| {
                (b.but_vec[BUT_SCL_UP], b.but_vec[BUT_SCL_TR], b.but_vec[BUT_SCL_DW])
            });
            if modern {
                draw_modern_scrollbar(
                    up.x,
                    up.y,
                    tr.y,
                    dw.y,
                    sel().butsel == BUT_SCL_UP as i32,
                    sel().butsel == BUT_SCL_TR as i32,
                    sel().butsel == BUT_SCL_DW as i32,
                );
            } else {
                dd_copysprite(
                    SPR_SCRBAR,
                    up.x,
                    up.y + (dw.y - up.y) / 2,
                    DDFX_NLIGHT,
                    DD_OFFSET as i32,
                );
                dd_copysprite(
                    SPR_SCRUP,
                    up.x,
                    up.y,
                    if sel().butsel == BUT_SCL_UP as i32 { DDFX_BRIGHT } else { DDFX_NLIGHT },
                    DD_OFFSET as i32,
                );
                dd_copysprite(
                    SPR_SCRLT,
                    tr.x,
                    tr.y,
                    if sel().butsel == BUT_SCL_TR as i32 { DDFX_BRIGHT } else { DDFX_NLIGHT },
                    DD_OFFSET as i32,
                );
                dd_copysprite(
                    SPR_SCRDW,
                    dw.x,
                    dw.y,
                    if sel().butsel == BUT_SCL_DW as i32 { DDFX_BRIGHT } else { DDFX_NLIGHT },
                    DD_OFFSET as i32,
                );
            }
        }
        if show_right {
            let (up, tr, dw) = GUI_BUFS.with_borrow(|b| {
                (b.but_vec[BUT_SCR_UP], b.but_vec[BUT_SCR_TR], b.but_vec[BUT_SCR_DW])
            });
            if modern {
                draw_modern_scrollbar(
                    up.x,
                    up.y,
                    tr.y,
                    dw.y,
                    sel().butsel == BUT_SCR_UP as i32,
                    sel().butsel == BUT_SCR_TR as i32,
                    sel().butsel == BUT_SCR_DW as i32,
                );
            } else {
                dd_copysprite(
                    SPR_SCRBAR,
                    up.x,
                    up.y + (dw.y - up.y) / 2,
                    DDFX_NLIGHT,
                    DD_OFFSET as i32,
                );
                dd_copysprite(
                    SPR_SCRUP,
                    up.x,
                    up.y,
                    if sel().butsel == BUT_SCR_UP as i32 { DDFX_BRIGHT } else { DDFX_NLIGHT },
                    DD_OFFSET as i32,
                );
                dd_copysprite(
                    SPR_SCRRT,
                    tr.x,
                    tr.y,
                    if sel().butsel == BUT_SCR_TR as i32 { DDFX_BRIGHT } else { DDFX_NLIGHT },
                    DD_OFFSET as i32,
                );
                dd_copysprite(
                    SPR_SCRDW,
                    dw.x,
                    dw.y,
                    if sel().butsel == BUT_SCR_DW as i32 { DDFX_BRIGHT } else { DDFX_NLIGHT },
                    DD_OFFSET as i32,
                );
            }
        }
    }
}

pub fn display_citem() {
    unsafe {
        if crate::render_cfg().modern_hud == 0 && input().vk_item != 0 {
            let j = GUI_BUFS.with_borrow(|b| b.but_vec[BUT_JNK]);
            dd_copysprite(
                25,
                j.x,
                j.y,
                if sel().lcmd == CMD_JUNK_ITEM { DDFX_BRIGHT } else { DDFX_NLIGHT },
                DD_CENTER,
            );
        }
        if player_state().csprite == 0 || sel().capbut != -1 {
            return;
        }
        let x = input().mousex;
        let y = input().mousey;
        let mut fx = build_item_fx(player_state().csprite as i32, FX_ITEMLIGHT, DD_CENTER as i8);
        dd_push_clip();
        dd_more_clip(0, 0, 800, 600);
        if crate::render_cfg().modern_hud != 0 {
            crate::hd_set_next_ui_icon_box(x as f32, y as f32, 30.0);
        }
        dd_copysprite_fx(&mut fx, x, y);
        let add = additional_sprite(player_state().csprite as i32, SYNC.with_borrow(|s| s.tick));
        if add != 0 {
            fx.sprite = add;
            dd_copysprite_fx(&mut fx, x, y);
        }
        let cprice = CON.with_borrow(|c| c.cprice);
        if cprice != 0 {
            dx_drawtext_gold(x, y + 5 + 12, gui_colors().text, cprice);
        }
        dd_pop_clip();
    }
}

pub fn display_skill() {
    unsafe {
        let modern = crate::render_cfg().modern_hud != 0;
        if modern {
            let (_, _, [sx0, sy0, sx1, sy1]) = crate::gui::layout::compute_modern_drawer_rects(
                crate::display::window::view().XRES,
                crate::display::window::view().YRES,
                crate::display::window::view().x_offset,
                crate::display::window::view().y_offset,
            );
            let mut rows = Vec::with_capacity(16);
            let mut cy = sy0 + 40;
            GUI_BUFS.with_borrow(|bufs| {
                for b in BUT_SKL_BEG..=BUT_SKL_END {
                    let i = (gui_panel().skloff as usize) + b - BUT_SKL_BEG;
                    if i as i32 >= gui_panel().skltab_cnt {
                        break;
                    }
                    let bt = &bufs.but_vec[b];
                    let sk = &bufs.skltab_vec[i];
                    if sk.v == STV_EMPTYLINE {
                        if cy + 9 > sy1 - 14 {
                            break;
                        }
                        rows.push(crate::renderer::ui::drawers::ModernSkillRow {
                            name: String::new(),
                            value_text: String::new(),
                            shield_suffix: None,
                            value_prefix: None,
                            barsize: 0,
                            can_raise: false,
                            has_pip: false,
                            is_empty: true,
                            is_selected: false,
                        });
                        cy += 9;
                        continue;
                    }
                    if cy + 16 > sy1 - 14 {
                        break;
                    }
                    let name = std::ffi::CStr::from_ptr(sk.name.as_ptr() as *const c_char)
                        .to_string_lossy()
                        .into_owned();
                    let mut value_prefix = None;
                    let mut shield_suffix = None;
                    let value_text = if sk.v == STV_JUSTAVALUE {
                        format!("{}", sk.curr)
                    } else {
                        match sk.v {
                            V_WEAPON | V_SPEED | V_LIGHT | V_COLD => format!("{}", sk.curr),
                            V_ARMOR => format!("{:.1}", sk.curr as f64 / 20.0),
                            V_MANA => {
                                let m = vitals().mana;
                                format!("{}/{}/{}", m, sk.base, sk.curr)
                            }
                            V_HP => {
                                let h = vitals().hp;
                                let ls = vitals().lifeshield;
                                if ls != 0 {
                                    value_prefix = Some(format!("{h}"));
                                    shield_suffix = Some(format!("+{ls}"));
                                    format!("/{}/{}", sk.base, sk.curr)
                                } else {
                                    format!("{}/{}/{}", h, sk.base, sk.curr)
                                }
                            }
                            V_ENDURANCE => {
                                let e = vitals().endurance;
                                format!("{}/{}/{}", e, sk.base, sk.curr)
                            }
                            _ => {
                                if sk.v >= V_PROFBASE {
                                    format!("{}", sk.base)
                                } else {
                                    format!("{}/{}", sk.base, sk.curr)
                                }
                            }
                        }
                    };
                    rows.push(crate::renderer::ui::drawers::ModernSkillRow {
                        name,
                        value_text,
                        shield_suffix,
                        value_prefix,
                        barsize: if sk.v == STV_JUSTAVALUE { 0 } else { sk.barsize },
                        can_raise: (bt.flags & BUTF_NOHIT) == 0,
                        has_pip: sk.button != 0 || (bt.flags & BUTF_NOHIT) == 0,
                        is_empty: false,
                        is_selected: i as i32 == sel().sklsel,
                    });
                    cy += 16;
                }
            });
            crate::hd_draw_modern_skills_rows(
                sx0,
                sy0,
                sx1,
                sy1,
                crate::display::window::view().x_offset,
                crate::display::window::view().y_offset,
                &rows,
            );
            return;
        }
        let mut buf = [0u8; 256];
        GUI_BUFS.with_borrow(|bufs| {
            for b in BUT_SKL_BEG..=BUT_SKL_END {
                let i = (gui_panel().skloff as usize) + b - BUT_SKL_BEG;
                if i as i32 >= gui_panel().skltab_cnt {
                    continue;
                }
                let bt = &bufs.but_vec[b];
                let sk = &bufs.skltab_vec[i];
                let x = bt.x;
                let y = bt.y;
                let yt = if modern { y - 5 } else { y - 4 };
                let bsx = x + 10;
                let bex = x + SKLWIDTH;
                let bsy = y + 4;

                if modern {
                    if (bt.flags & BUTF_NOHIT) == 0 {
                        let s = i as i32 == sel().sklsel;
                        let rim = if s { rgb565(242, 208, 122) } else { rgb565(68, 148, 88) };
                        let core = if s { rgb565(252, 224, 148) } else { rgb565(56, 178, 92) };
                        dd_rect(x - 3, y - 3, x + 3, y + 3, rim);
                        dd_rect(x - 2, y - 2, x + 2, y + 2, core);
                    } else if sk.button != 0 {
                        dd_rect(x - 2, y - 2, x + 2, y + 2, rgb565(74, 66, 56));
                    }
                } else if (bt.flags & BUTF_NOHIT) == 0 {
                    dx_copysprite_emerald(x, y, 4, if i as i32 == sel().sklsel { 2 } else { 1 });
                } else if sk.button != 0 {
                    dx_copysprite_emerald(x, y, 1, 0);
                }

                if sk.v == STV_EMPTYLINE {
                    continue;
                }
                if sk.v == STV_JUSTAVALUE {
                    dd_drawtext(
                        bsx,
                        yt,
                        gui_colors().text,
                        DD_LARGE | DD_LEFT,
                        sk.name.as_ptr() as *const c_char,
                    );
                    let mut w = &mut buf[..255];
                    let _ = write!(w, "{}", sk.curr);
                    let written = 255 - w.len();
                    buf[written] = 0;
                    dd_drawtext(
                        bex,
                        yt,
                        gui_colors().text,
                        DD_LARGE | DD_RIGHT,
                        buf.as_ptr() as *const c_char,
                    );
                    continue;
                }

                if modern {
                    if sk.barsize > 0 {
                        dd_rect(bsx, bsy, bex, bsy + 1, rgb565(22, 28, 38));
                        dd_rect(bsx, bsy, bsx + sk.barsize, bsy + 1, rgb565(82, 146, 224));
                    } else if sk.barsize < 0 {
                        dd_rect(bsx, bsy, bex, bsy + 1, rgb565(38, 22, 22));
                        dd_rect(
                            bsx,
                            bsy,
                            (bex + sk.barsize).max(bsx),
                            bsy + 1,
                            rgb565(204, 78, 72),
                        );
                    }
                } else if sk.barsize > 0 {
                    dd_rect(bsx, bsy, bsx + sk.barsize, bsy + 1, gui_colors().blue);
                } else if sk.barsize < 0 {
                    dd_rect(bsx, bsy, bex + sk.barsize, bsy + 1, gui_colors().red);
                }

                let mut w = &mut buf[..255];
                match sk.v {
                    V_WEAPON | V_SPEED | V_LIGHT | V_COLD => {
                        let _ = write!(w, "{}", sk.curr);
                    }
                    V_ARMOR => {
                        let _ = write!(w, "{:.1}", sk.curr as f64 / 20.0);
                    }
                    V_MANA => {
                        let m = vitals().mana;
                        let _ = write!(w, "{}/{:2}/{:2}", m, sk.base, sk.curr);
                    }
                    V_HP => {
                        if vitals().lifeshield != 0 {
                            let h = vitals().hp;
                            let ls = vitals().lifeshield;
                            let _ = write!(w, "{}+{}/{:2}/{:2}", h, ls, sk.base, sk.curr);
                        } else {
                            let h = vitals().hp;
                            let _ = write!(w, "{}/{:2}/{:2}", h, sk.base, sk.curr);
                        }
                    }
                    V_ENDURANCE => {
                        let e = vitals().endurance;
                        let _ = write!(w, "{}/{:2}/{:2}", e, sk.base, sk.curr);
                    }
                    _ => {
                        if sk.v >= V_PROFBASE {
                            let _ = write!(w, "{}", sk.base);
                        } else {
                            let _ = write!(w, "{:2}/{:2}", sk.base, sk.curr);
                        }
                    }
                }
                let written = 255 - w.len();
                buf[written] = 0;

                dd_drawtext(
                    bsx,
                    yt,
                    gui_colors().text,
                    DD_LARGE | DD_LEFT,
                    sk.name.as_ptr() as *const c_char,
                );
                dd_drawtext(
                    bex,
                    yt,
                    gui_colors().text,
                    DD_LARGE | DD_RIGHT,
                    buf.as_ptr() as *const c_char,
                );
            }
        });
    }
}

pub fn display_keys() {
    unsafe {
        let now = GUI_RT.with_borrow(|r| r.now);
        let vals = WORLD.with_borrow(|w| w.value);
        let inp = input();
        if crate::render_cfg().modern_hud != 0 {
            let any_mod = inp.vk_spell != 0 || inp.vk_char != 0 || inp.vk_item != 0;
            if !any_mod {
                crate::hd_set_hotkey_bar("", Vec::new());
                return;
            }
            let title = if inp.vk_spell != 0 && inp.vk_char == 0 && inp.vk_item == 0 {
                "ALT  SPELLS"
            } else if inp.vk_char != 0 && inp.vk_spell == 0 && inp.vk_item == 0 {
                "CTRL  CHAR"
            } else if inp.vk_item != 0 && inp.vk_spell == 0 && inp.vk_char == 0 {
                "SHIFT  ITEMS"
            } else {
                "HOTKEYS"
            };
            let slots = KEYTAB.with_borrow(|kt| {
                let mut slots = Vec::new();
                for k in kt.iter().take(max_keytab as usize) {
                    if (k.vk_item != 0) != (inp.vk_item != 0)
                        || (k.vk_char != 0) != (inp.vk_char != 0)
                        || (k.vk_spell != 0) != (inp.vk_spell != 0)
                    {
                        continue;
                    }
                    if k.skill == -1 || vals[0][k.skill as usize] == 0 {
                        continue;
                    }
                    let key_label = if k.userdef != 0 {
                        format!("{}/{}", k.keycode as u8 as char, k.userdef as u8 as char)
                    } else {
                        format!("{}", k.keycode as u8 as char)
                    };
                    let name_bytes =
                        std::ffi::CStr::from_ptr(k.name.as_ptr() as *const c_char).to_bytes();
                    let name = String::from_utf8_lossy(name_bytes).into_owned();
                    let active = k.usetime > now.wrapping_sub(300);
                    slots.push(crate::renderer::HotkeySlotInfo { key_label, name, active });
                }
                slots
            });
            crate::hd_set_hotkey_bar(title, slots);
            return;
        }
        crate::hd_set_hotkey_bar("", Vec::new());
        let mut buf = [0u8; 256];
        let mut u = 0i32;

        KEYTAB.with_borrow(|kt| {
            for k in kt.iter().take(max_keytab as usize) {
                if (k.vk_item != 0) != (inp.vk_item != 0) {
                    continue;
                }
                if (k.vk_char != 0) != (inp.vk_char != 0) {
                    continue;
                }
                if (k.vk_spell != 0) != (inp.vk_spell != 0) {
                    continue;
                }

                let col = if k.usetime > now.wrapping_sub(300) {
                    gui_colors().blue
                } else {
                    gui_colors().text
                };
                let x = 10 + u * ((800 - 20) / 10);
                u += 1;

                if k.skill == -1 || vals[0][k.skill as usize] == 0 {
                    continue;
                }

                let name_bytes =
                    std::ffi::CStr::from_ptr(k.name.as_ptr() as *const c_char).to_bytes();
                let mut w = &mut buf[..255];
                if k.userdef != 0 {
                    let _ = write!(w, "{}/{} ", k.keycode as u8 as char, k.userdef as u8 as char);
                } else {
                    let _ = write!(w, "{} ", k.keycode as u8 as char);
                }
                let _ = w.write_all(name_bytes);
                let written = 255 - w.len();
                buf[written] = 0;

                dd_drawtext(
                    x,
                    427,
                    col,
                    DD_LEFT | DD_SMALL | DD_FRAME,
                    buf.as_ptr() as *const c_char,
                );
            }
        });
    }
}
