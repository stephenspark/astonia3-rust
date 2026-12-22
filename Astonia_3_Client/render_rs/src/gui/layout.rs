//! Layout dots, buttons, and Modern/Classic HUD drawer rect computation.
//! Direct ABI-compatible port of the corresponding section in `Astonia_3_Client/moac/gui.c`.

use crate::display::window::{VIEW};
use crate::gui::state::{GUI_PANEL, GUI_BUFS};
use crate::net::CON;

const FDX: i32 = 40;
const LINEHEIGHT: i32 = 10;

const DOT_BR: usize = 1;
const DOT_WEA: usize = 2;
const DOT_INV: usize = 3;
const DOT_CON: usize = 4;
const DOT_SCL: usize = 5;
const DOT_SCR: usize = 6;
const DOT_SCU: usize = 7;
const DOT_SCD: usize = 8;
const DOT_SKL: usize = 12;
const DOT_GLD: usize = 13;
const DOT_JNK: usize = 14;

const DOTF_V: i32 = 1 << 0;
const DOTF_H: i32 = 1 << 1;

const BUTID_WEA: i32 = 1;
const BUTID_INV: i32 = 2;
const BUTID_CON: i32 = 3;
const BUTID_SKL: i32 = 6;

const BUT_WEA_BEG: usize = 1;
const BUT_INV_BEG: usize = 13;
const BUT_CON_BEG: usize = 29;
const BUT_SCL_UP: usize = 45;
const BUT_SCL_TR: usize = 46;
const BUT_SCL_DW: usize = 47;
const BUT_SCR_UP: usize = 48;
const BUT_SCR_TR: usize = 49;
const BUT_SCR_DW: usize = 50;
const BUT_SKL_BEG: usize = 51;
const BUT_GLD: usize = 67;
const BUT_JNK: usize = 68;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CDot {
    pub flags: i32,
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CBut {
    pub flags: i32,
    pub id: i32,
    pub val: i32,
    pub x: i32,
    pub y: i32,
    pub dx: i32,
    pub dy: i32,
    pub sqhitrad: i32,
}

const _: () = assert!(std::mem::size_of::<CDot>() == 12);
const _: () = assert!(std::mem::size_of::<CBut>() == 32);


pub fn set_dot(didx: i32, x: i32, y: i32, flags: i32) {
    unsafe {
        if (*(&raw const GUI_BUFS.dot_vec)).is_empty() {
            return;
        }
        let d = &mut (&mut (*(&raw mut GUI_BUFS.dot_vec)))[(didx as usize) as usize];
        d.flags = flags;
        d.x = x;
        d.y = y;
    }
}

pub fn set_but(
    bidx: i32,
    x: i32,
    y: i32,
    hitrad: i32,
    id: i32,
    val: i32,
    flags: i32,
) {
    unsafe {
        if (*(&raw const GUI_BUFS.but_vec)).is_empty() {
            return;
        }
        let b = &mut (&mut (*(&raw mut GUI_BUFS.but_vec)))[(bidx as usize) as usize];
        b.flags = flags;
        b.id = id;
        b.val = val;
        b.x = x;
        b.y = y;
        b.sqhitrad = hitrad * hitrad;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn gui_get_modern_drawer_rects(
    bag_x0: *mut i32,
    bag_y0: *mut i32,
    bag_x1: *mut i32,
    bag_y1: *mut i32,
    con_x0: *mut i32,
    con_y0: *mut i32,
    con_x1: *mut i32,
    con_y1: *mut i32,
    skl_x0: *mut i32,
    skl_y0: *mut i32,
    skl_x1: *mut i32,
    skl_y1: *mut i32,
) {
    unsafe {
        let r_edge = VIEW.XRES - VIEW.x_offset - 14;
        let b_edge = VIEW.YRES - VIEW.y_offset - 48;
        let l_edge = -VIEW.x_offset + 14;
        let t_edge = -VIEW.y_offset + 46;

        // Exact 9-slice inner canvas starts at +13px L/R/B and +35px top (13.5px border + 21px header).
        let bw = 216;
        let bh = 342;
        let bx1 = r_edge;
        let bx0 = bx1 - bw;
        let mut by1 = b_edge;
        let mut by0 = by1 - bh;
        if by0 < t_edge {
            by0 = t_edge;
            by1 = by0 + bh;
        }

        let cw = 216;
        let ch = 220;
        let cx1 = bx0 - 8;
        let cx0 = cx1 - cw;
        let cy1 = by1;
        let cy0 = cy1 - ch;

        let sw = 218;
        let sh = 214;
        let sx0 = l_edge;
        let sx1 = sx0 + sw;
        let sy0 = t_edge;
        let sy1 = sy0 + sh;

        if !bag_x0.is_null() { *bag_x0 = bx0; }
        if !bag_y0.is_null() { *bag_y0 = by0; }
        if !bag_x1.is_null() { *bag_x1 = bx1; }
        if !bag_y1.is_null() { *bag_y1 = by1; }
        if !con_x0.is_null() { *con_x0 = cx0; }
        if !con_y0.is_null() { *con_y0 = cy0; }
        if !con_x1.is_null() { *con_x1 = cx1; }
        if !con_y1.is_null() { *con_y1 = cy1; }
        if !skl_x0.is_null() { *skl_x0 = sx0; }
        if !skl_y0.is_null() { *skl_y0 = sy0; }
        if !skl_x1.is_null() { *skl_x1 = sx1; }
        if !skl_y1.is_null() { *skl_y1 = sy1; }
    }
}

pub fn gui_update_top_layout() {
    unsafe {
        if (*(&raw const GUI_BUFS.dot_vec)).is_empty() || (*(&raw const GUI_BUFS.but_vec)).is_empty() || GUI_BUFS.dot_vec[(DOT_BR) as usize].x == 0 {
            return;
        }

        if crate::RENDER_CFG.modern_hud == 0 {
            set_dot(DOT_WEA as i32, 180, 20 - VIEW.y_offset, DOTF_H | DOTF_V);
            set_dot(DOT_INV as i32, 660, 458, DOTF_H | DOTF_V);
            set_dot(DOT_CON as i32, 20, 458, DOTF_H | DOTF_V);
            set_dot(DOT_SKL as i32, 8, 443, DOTF_V);
            set_dot(DOT_GLD as i32, 195, 580, DOTF_H | DOTF_V);
            set_dot(DOT_JNK as i32, 610, 580, DOTF_H | DOTF_V);
            set_dot(DOT_SCL as i32, 165, 0, DOTF_V);
            set_dot(DOT_SCR as i32, 635, 0, DOTF_V);
            set_dot(DOT_SCU as i32, 0, 445, DOTF_H);
            set_dot(DOT_SCD as i32, 0, 590, DOTF_H);

            let dw = GUI_BUFS.dot_vec[(DOT_WEA) as usize].x;
            let dwy = GUI_BUFS.dot_vec[(DOT_WEA) as usize].y;
            for i in 0..12 {
                set_but((BUT_WEA_BEG + i) as i32, dw + i as i32 * FDX, dwy, 40, BUTID_WEA, 0, 0);
            }
            let di = GUI_BUFS.dot_vec[(DOT_INV) as usize].x;
            let diy = GUI_BUFS.dot_vec[(DOT_INV) as usize].y;
            for x in 0..4 {
                for y in 0..4 {
                    set_but(
                        (BUT_INV_BEG + x + y * 4) as i32,
                        di + x as i32 * FDX,
                        diy + y as i32 * FDX,
                        40,
                        BUTID_INV,
                        0,
                        0,
                    );
                }
            }
            let dc = GUI_BUFS.dot_vec[(DOT_CON) as usize].x;
            let dcy = GUI_BUFS.dot_vec[(DOT_CON) as usize].y;
            for x in 0..4 {
                for y in 0..4 {
                    set_but(
                        (BUT_CON_BEG + x + y * 4) as i32,
                        dc + x as i32 * FDX,
                        dcy + y as i32 * FDX,
                        40,
                        BUTID_CON,
                        0,
                        0,
                    );
                }
            }
            let ds = GUI_BUFS.dot_vec[(DOT_SKL) as usize].x;
            let dsy = GUI_BUFS.dot_vec[(DOT_SKL) as usize].y;
            for i in 0..16 {
                let flags = GUI_BUFS.but_vec[(BUT_SKL_BEG + i) as usize].flags;
                set_but(
                    (BUT_SKL_BEG + i) as i32,
                    ds,
                    dsy + i as i32 * LINEHEIGHT,
                    40,
                    BUTID_SKL,
                    0,
                    flags,
                );
            }

            let dcl = GUI_BUFS.dot_vec[(DOT_SCL) as usize].x;
            let dcr = GUI_BUFS.dot_vec[(DOT_SCR) as usize].x;
            let dcu = GUI_BUFS.dot_vec[(DOT_SCU) as usize].y;
            let dcd = GUI_BUFS.dot_vec[(DOT_SCD) as usize].y;

            GUI_BUFS.but_vec[(BUT_SCL_UP) as usize].x = dcl;
            GUI_BUFS.but_vec[(BUT_SCL_UP) as usize].y = dcu;
            GUI_BUFS.but_vec[(BUT_SCL_TR) as usize].x = dcl;
            GUI_BUFS.but_vec[(BUT_SCL_DW) as usize].x = dcl;
            GUI_BUFS.but_vec[(BUT_SCL_DW) as usize].y = dcd;

            GUI_BUFS.but_vec[(BUT_SCR_UP) as usize].x = dcr;
            GUI_BUFS.but_vec[(BUT_SCR_UP) as usize].y = dcu;
            GUI_BUFS.but_vec[(BUT_SCR_TR) as usize].x = dcr;
            GUI_BUFS.but_vec[(BUT_SCR_DW) as usize].x = dcr;
            GUI_BUFS.but_vec[(BUT_SCR_DW) as usize].y = dcd;

            GUI_BUFS.but_vec[(BUT_GLD) as usize].x = GUI_BUFS.dot_vec[(DOT_GLD) as usize].x;
            GUI_BUFS.but_vec[(BUT_GLD) as usize].y = GUI_BUFS.dot_vec[(DOT_GLD) as usize].y;
            GUI_BUFS.but_vec[(BUT_JNK) as usize].x = GUI_BUFS.dot_vec[(DOT_JNK) as usize].x;
            GUI_BUFS.but_vec[(BUT_JNK) as usize].y = GUI_BUFS.dot_vec[(DOT_JNK) as usize].y;
        } else {
            let (mut bx0, mut by0, mut bx1, mut by1) = (0, 0, 0, 0);
            let (mut cx0, mut cy0, mut cx1, mut cy1) = (0, 0, 0, 0);
            let (mut sx0, mut sy0, mut sx1, mut sy1) = (0, 0, 0, 0);
            gui_get_modern_drawer_rects(
                &mut bx0, &mut by0, &mut bx1, &mut by1, &mut cx0, &mut cy0, &mut cx1, &mut cy1,
                &mut sx0, &mut sy0, &mut sx1, &mut sy1,
            );

            for i in 0..12 {
                let col = (i % 4) as i32;
                let row = (i / 4) as i32;
                set_but(
                    (BUT_WEA_BEG + i) as i32,
                    bx0 + 44 + col * 42,
                    by0 + 54 + row * 36,
                    40,
                    BUTID_WEA,
                    0,
                    0,
                );
            }
            for x in 0..4 {
                for y in 0..4 {
                    set_but(
                        (BUT_INV_BEG + x + y * 4) as i32,
                        bx0 + 58 + x as i32 * FDX,
                        by0 + 170 + y as i32 * FDX,
                        40,
                        BUTID_INV,
                        0,
                        0,
                    );
                }
            }
            GUI_BUFS.but_vec[(BUT_SCR_UP) as usize].x = bx0 + 26;
            GUI_BUFS.but_vec[(BUT_SCR_UP) as usize].y = by0 + 160;
            GUI_BUFS.but_vec[(BUT_SCR_TR) as usize].x = bx0 + 26;
            GUI_BUFS.but_vec[(BUT_SCR_DW) as usize].x = bx0 + 26;
            GUI_BUFS.but_vec[(BUT_SCR_DW) as usize].y = by0 + 298;

            GUI_BUFS.but_vec[(BUT_GLD) as usize].x = bx0 + 58;
            GUI_BUFS.but_vec[(BUT_GLD) as usize].y = by1 - 24;
            GUI_BUFS.but_vec[(BUT_JNK) as usize].x = bx1 - 36;
            GUI_BUFS.but_vec[(BUT_JNK) as usize].y = by1 - 24;

            for x in 0..4 {
                for y in 0..4 {
                    set_but(
                        (BUT_CON_BEG + x + y * 4) as i32,
                        cx0 + 42 + x as i32 * FDX,
                        cy0 + 60 + y as i32 * FDX,
                        40,
                        BUTID_CON,
                        0,
                        0,
                    );
                }
            }
            for i in 0..16 {
                let flags = GUI_BUFS.but_vec[(BUT_SKL_BEG + i) as usize].flags;
                set_but(
                    (BUT_SKL_BEG + i) as i32,
                    sx0 + 22,
                    sy0 + 46 + i as i32 * LINEHEIGHT,
                    40,
                    BUTID_SKL,
                    0,
                    flags,
                );
            }

            if CON.cnt > 0 {
                GUI_BUFS.but_vec[(BUT_SCL_UP) as usize].x = cx1 - 24;
                GUI_BUFS.but_vec[(BUT_SCL_UP) as usize].y = cy0 + 46;
                GUI_BUFS.but_vec[(BUT_SCL_TR) as usize].x = cx1 - 24;
                GUI_BUFS.but_vec[(BUT_SCL_DW) as usize].x = cx1 - 24;
                GUI_BUFS.but_vec[(BUT_SCL_DW) as usize].y = cy1 - 24;
            } else {
                GUI_BUFS.but_vec[(BUT_SCL_UP) as usize].x = sx1 - 24;
                GUI_BUFS.but_vec[(BUT_SCL_UP) as usize].y = sy0 + 46;
                GUI_BUFS.but_vec[(BUT_SCL_TR) as usize].x = sx1 - 24;
                GUI_BUFS.but_vec[(BUT_SCL_DW) as usize].x = sx1 - 24;
                GUI_BUFS.but_vec[(BUT_SCL_DW) as usize].y = sy1 - 24;
            }
        }

        let r_up = GUI_BUFS.but_vec[(BUT_SCR_UP) as usize].y;
        let r_dw = GUI_BUFS.but_vec[(BUT_SCR_DW) as usize].y;
        GUI_BUFS.but_vec[(BUT_SCR_TR) as usize].y = r_up + 10 + (r_dw - r_up - 20) * GUI_PANEL.invoff / GUI_PANEL.max_invoff.max(1);

        let l_up = GUI_BUFS.but_vec[(BUT_SCL_UP) as usize].y;
        let l_dw = GUI_BUFS.but_vec[(BUT_SCL_DW) as usize].y;
        if CON.cnt > 0 {
            GUI_BUFS.but_vec[(BUT_SCL_TR) as usize].y = l_up + 10 + (l_dw - l_up - 20) * GUI_PANEL.conoff / GUI_PANEL.max_conoff.max(1);
        } else {
            GUI_BUFS.but_vec[(BUT_SCL_TR) as usize].y = l_up + 10 + (l_dw - l_up - 20) * GUI_PANEL.skloff / GUI_PANEL.max_skloff.max(1);
        }
    }
}
