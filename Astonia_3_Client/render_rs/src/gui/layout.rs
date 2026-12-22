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

/// Pure rect tuple for Modern HUD drawers: (bag, con, skl), each `(x0, y0, x1, y1)`.
/// All drawers live in the RIGHT zone clear of Companion (top-left) and Chat (bottom-left).
pub fn compute_modern_drawer_rects(
    xres: i32,
    yres: i32,
    x_offset: i32,
    y_offset: i32,
) -> ([i32; 4], [i32; 4], [i32; 4]) {
    let r_edge = xres - x_offset - 14;
    let mp_top_screen = yres - 108;
    let safe_b_edge = (mp_top_screen - 8) - y_offset;
    let b_edge = (yres - y_offset - 48).min(safe_b_edge);
    let t_edge = -y_offset + 46;

    // Exact 9-slice inner canvas starts at +13px L/R/B and +35px top (13.5px border + 21px header).
    let bw = 358;
    let bh = 244;
    let bx1 = r_edge;
    let bx0 = bx1 - bw;
    let mut by1 = b_edge;
    let mut by0 = by1 - bh;
    if by0 < t_edge {
        by0 = t_edge;
        by1 = by0 + bh;
    }

    let cw = 198;
    let cx1 = bx0 - 4;
    let cx0 = cx1 - cw;
    let cy0 = by0;
    let cy1 = by1;

    // Anchor Skills drawer in the RIGHT zone (aligned with Bag bottom/right, clear of minimap & Companion!)
    let sw = 232;
    let sh = 256;
    let sx1 = r_edge;
    let sx0 = sx1 - sw;
    let mut sy1 = b_edge;
    let mut sy0 = sy1 - sh;
    if sy0 < t_edge {
        sy0 = t_edge;
        sy1 = sy0 + sh;
    }

    ([bx0, by0, bx1, by1], [cx0, cy0, cx1, cy1], [sx0, sy0, sx1, sy1])
}

/// Pure rect for the Modern HUD Help & Quest Log drawer `(x0, y0, x1, y1)` in game-offset coords.
/// Shared single source of truth across `gui/frame.rs`, `gui/state.rs`, and `renderer/ui/drawers.rs`.
pub fn compute_modern_help_quest_rect(
    xres: i32,
    yres: i32,
    x_offset: i32,
    y_offset: i32,
) -> [i32; 4] {
    let pw = 332;
    let ph = 376;
    let px1 = xres - x_offset - 14;
    let px0 = px1 - pw;
    let screen_px0 = px0 + x_offset;
    // Clear the MP globe on narrow viewports; on widescreen the drawer sits right of the MP globe above nav strip.
    let mp_right_est = (xres / 2) + 278;
    let safe_bottom = if screen_px0 >= mp_right_est + 8 {
        yres - y_offset - 50
    } else {
        (yres - 116) - y_offset
    };
    let min_top = -y_offset + 188;
    let py1 = safe_bottom.max(min_top + 220);
    let py0 = (py1 - ph).max(min_top);
    [px0, py0, px1, py1]
}

/// Pure screen-space rect `[x0, y0, x1, y1]` for the Modern HUD Color Toolbox (`316x252`).
pub fn compute_modern_color_rect(xres: i32, yres: i32) -> [i32; 4] {
    let pw = 316;
    let ph = 252;
    let px0 = ((xres - pw) / 2).max(8);
    let max_y0 = (yres - ph - 52).max(46);
    let py0 = ((yres - ph) / 2).clamp(46, max_y0);
    [px0, py0, px0 + pw, py0 + ph]
}

/// Pure screen-space rect `[x0, y0, x1, y1]` for the Modern HUD Teleport Network (`548x398`).
/// Map canvas (520x320) sits at exact 1:1 scale at `(px0 + 14, py0 + 38)`.
pub fn compute_modern_teleport_rect(xres: i32, yres: i32) -> [i32; 4] {
    let pw = 548;
    let ph = 398;
    let px0 = ((xres - pw) / 2).max(4);
    let max_y0 = (yres - ph - 128).max(38);
    let py0 = ((yres - ph - 88) / 2).clamp(38, max_y0);
    [px0, py0, px0 + pw, py0 + ph]
}

/// Pure screen-space rect `[x0, y0, x1, y1]` for the Modern HUD Tutor Hint (top-center below Target Frame).
pub fn compute_modern_tutor_rect(xres: i32, _yres: i32, target_active: bool, lines: usize) -> [i32; 4] {
    let pw = (xres - 320).clamp(420, 480).min((xres - 16).max(200));
    let ph = (lines as i32 * 14 + 34).clamp(52, 120);
    let px0 = ((xres - pw) / 2).max(8);
    let py0 = if target_active { 62 } else { 44 };
    [px0, py0, px0 + pw, py0 + ph]
}

/// Hit-test Modern Color Toolbox in screen coordinates.
/// Returns `(code, slider_val_1_to_31)`:
/// `-1` outside, `0` inside, `1..=3` Shirt/Pants/Hair tab, `4..=6` R/G/B slider,
/// `7` Cancel/Close `[X]`, `8` Apply, `9` rotate left, `10` rotate right.
pub fn hit_test_modern_color(sx: i32, sy: i32, rect: [i32; 4]) -> (i32, i32) {
    let [x0, y0, x1, y1] = rect;
    if sx < x0 || sx > x1 || sy < y0 || sy > y1 {
        return (-1, 0);
    }
    let lx = sx - x0;
    let ly = sy - y0;
    let pw = x1 - x0;
    let ph = y1 - y0;
    // Header [X]
    if lx >= pw - 36 && lx <= pw - 12 && ly >= 12 && ly <= 34 {
        return (7, 0);
    }
    // Segmented tabs: Shirt | Pants | Hair (y: 44..66, x: 16..170)
    if (44..=66).contains(&ly) {
        for i in 0..3 {
            let tx = 16 + i * 53;
            if (tx..=tx + 48).contains(&lx) {
                return (1 + i, 0);
            }
        }
    }
    // 3 horizontal RGB sliders (track x: 34..150, width 116, readout at 154..174)
    for s in 0..3 {
        let row_y = 82 + s * 26;
        if (row_y - 3..=row_y + 17).contains(&ly) && (30..=154).contains(&lx) {
            let t = ((lx - 34) as f32 / 116.0).clamp(0.0, 1.0);
            let val = (1.0 + t * 30.0).round() as i32;
            return (4 + s, val.clamp(1, 31));
        }
    }
    // Preview rotate arrows (< | >) below portrait bay
    if (192..=210).contains(&ly) {
        if (184..=218).contains(&lx) {
            return (9, 0);
        }
        if (264..=298).contains(&lx) {
            return (10, 0);
        }
    }
    // Footer Cancel / Apply
    if ly >= ph - 40 && ly <= ph - 14 {
        if (16..=92).contains(&lx) {
            return (7, 0);
        }
        if (pw - 96..=pw - 16).contains(&lx) {
            return (8, 0);
        }
    }
    (0, 0)
}

/// Hit-test Modern Tutor Hint in screen coordinates (`1` = dismiss `[X]`, `0` = inside, `-1` = outside).
pub fn hit_test_modern_tutor(sx: i32, sy: i32, rect: [i32; 4]) -> i32 {
    let [x0, y0, x1, y1] = rect;
    if sx < x0 || sx > x1 || sy < y0 || sy > y1 {
        return -1;
    }
    if sx >= x1 - 24 && sx <= x1 - 4 && sy >= y0 + 4 && sy <= y0 + 24 {
        1
    } else {
        0
    }
}

/// Single-source-of-truth pin position inside the painted `520x320` Modern Teleport map.
/// `kind`: `0` = world `TELE[idx]`, `1` = clan slot `0..16`, `2` = mirror `0..26`.
pub fn modern_teleport_pin_pos(kind: u8, idx: usize) -> Option<(i32, i32)> {
    match kind {
        0 => match idx {
            // Island world waystones (aligned onto painted dark-fantasy landmass)
            0 => Some((126, 248)),  // Cameron
            2 => Some((150, 212)),  // Aston
            9 => Some((146, 76)),   // Teufelheim
            17 => Some((236, 78)),  // Nomads
            20 => Some((186, 160)), // Exkordon
            21 => Some((204, 186)), // Forest
            22 => Some((220, 128)), // Brannington
            23 => Some((188, 66)),  // Grimroot
            24 => Some((172, 118)), // Caligar
            25 => Some((194, 244)), // Waystone #25
            // Ice 1..5 in right ledger col 1
            12..=16 => Some((336, 166 + (idx as i32 - 12) * 12)),
            // More dungeons in right ledger col 2
            3..=8 => Some((408, 166 + (idx as i32 - 3) * 12)),
            _ => None,
        },
        // Clan halls 1..16 (two columns in right ledger)
        1 => {
            if idx < 8 {
                Some((336, 38 + idx as i32 * 13))
            } else if idx < 16 {
                Some((408, 38 + (idx as i32 - 8) * 13))
            } else {
                None
            }
        }
        // Realm mirrors M1..M26 (compact 6x5 grid in right ledger — generous room for 2-digit labels)
        2 => {
            if idx < 26 {
                let col = (idx % 6) as i32;
                let row = (idx / 6) as i32;
                Some((334 + col * 30, 254 + row * 12))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Authentic world/ledger label for Modern Teleport pins (no invented names).
pub fn modern_teleport_world_label(idx: usize) -> Option<&'static str> {
    match idx {
        0 => Some("Cameron"),
        2 => Some("Aston"),
        3 => Some("Zalina"),
        4 => Some("Zalina Ent."),
        5 => Some("Cerasa Tun."),
        6 => Some("Cerasa Maze"),
        7 => Some("Cerasa"),
        8 => Some("Isara"),
        9 => Some("Teufelheim"),
        12 => Some("Ice 1"),
        13 => Some("Ice 2"),
        14 => Some("Ice 3"),
        15 => Some("Ice 4"),
        16 => Some("Ice 5"),
        17 => Some("Nomads"),
        20 => Some("Exkordon"),
        21 => Some("Forest"),
        22 => Some("Brannington"),
        23 => Some("Grimroot"),
        24 => Some("Caligar"),
        _ => None,
    }
}

/// Hit-test Modern Teleport chrome in screen coordinates (`1` = close `[X]`, `2` = clan page toggle, `0` = inside, `-1` = outside).
pub fn hit_test_modern_teleport_frame(sx: i32, sy: i32, rect: [i32; 4]) -> i32 {
    let [x0, y0, x1, y1] = rect;
    if sx < x0 || sx > x1 || sy < y0 || sy > y1 {
        return -1;
    }
    let lx = sx - x0;
    let ly = sy - y0;
    let pw = x1 - x0;
    if lx >= pw - 36 && lx <= pw - 12 && ly >= 12 && ly <= 34 {
        return 1;
    }
    if lx >= pw - 134 && lx <= pw - 42 && ly >= 14 && ly <= 33 {
        return 2;
    }
    0
}

/// Shared hit-test target inside the Help/Quest drawer (local to `(px0, py0)`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HelpQuestHit {
    None,
    Close,
    Prev,
    Next,
    BackToIndex,
    TabQuests,
    TabShrines,
    HelpTopic(i32), // page 2..=24
    QuestReopen(i32), // slot 0..
    Inside,
}

pub const MODERN_QUEST_CARDS_PER_PAGE: usize = 5;

/// Shared hit-test math matching `renderer/ui/drawers.rs` pixel-for-pixel.
pub fn hit_test_modern_help_quest(
    lx: i32,
    ly: i32,
    pw: i32,
    ph: i32,
    display_help: i32,
    display_quest: i32,
    quest_reopen_mask: u16,
    quest_total_pages: i32,
) -> HelpQuestHit {
    if lx < 0 || lx > pw || ly < 0 || ly > ph {
        return HelpQuestHit::None;
    }
    // Close [X] in header bar (lx: pw-36..pw-12, ly: 12..34)
    if lx >= pw - 36 && lx <= pw - 12 && ly >= 12 && ly <= 34 {
        return HelpQuestHit::Close;
    }
    let foot_y = ph - 34;
    if display_help != 0 {
        if ly >= foot_y && ly <= ph - 12 {
            if lx >= pw - 118 && lx <= pw - 68 {
                return HelpQuestHit::Prev;
            }
            if lx >= pw - 64 && lx <= pw - 14 {
                return HelpQuestHit::Next;
            }
        }
        if display_help == 1 {
            // 2-column topic index below compact Controls card
            let topic_y0 = 148;
            let row_h = if ph < 360 { 12 } else { 15 };
            let col_w = (pw - 40) / 2;
            if ly >= topic_y0 && lx >= 16 && lx <= pw - 16 {
                let row = (ly - topic_y0) / row_h;
                let col = if lx >= 20 + col_w { 1 } else { 0 };
                let idx = col * 12 + row;
                if (0..12).contains(&row) && (0..23).contains(&idx) {
                    return HelpQuestHit::HelpTopic(idx + 2);
                }
            }
        } else if lx >= 16 && lx <= 82 && ly >= 38 && ly <= 58 {
            return HelpQuestHit::BackToIndex;
        }
    } else if display_quest != 0 {
        // Tabs: Quests | Shrines
        if ly >= 37 && ly <= 58 {
            if lx >= 16 && lx <= 104 {
                return HelpQuestHit::TabQuests;
            }
            if lx >= 108 && lx <= 212 {
                return HelpQuestHit::TabShrines;
            }
        }
        if display_quest != 10 {
            if quest_total_pages > 1 && ly >= foot_y && ly <= ph - 12 {
                if lx >= pw - 118 && lx <= pw - 68 {
                    return HelpQuestHit::Prev;
                }
                if lx >= pw - 64 && lx <= pw - 14 {
                    return HelpQuestHit::Next;
                }
            }
            let card_y0 = 66;
            let card_h = 52;
            let card_gap = 6;
            for slot in 0..MODERN_QUEST_CARDS_PER_PAGE {
                if (quest_reopen_mask & (1u16 << slot)) == 0 {
                    continue;
                }
                let cy0 = card_y0 + slot as i32 * (card_h + card_gap);
                if lx >= pw - 82 && lx <= pw - 24 && ly >= cy0 + 8 && ly <= cy0 + 26 {
                    return HelpQuestHit::QuestReopen(slot as i32);
                }
            }
        }
    }
    HelpQuestHit::Inside
}

/// Paper-doll equipment slot `(x, y)` inside the Modern HUD Bag drawer `(bx0, by0)`.
/// Slot order matches `weatab`: RING(L), MAIN, OFF, RING(R), NECK, HEAD, BACK, BODY, BELT, ARMS, LEGS, FEET.
#[inline]
pub fn modern_paperdoll_slot_pos(bx0: i32, by0: i32, slot_idx: usize) -> (i32, i32) {
    let col_l = bx0 + 38;
    let col_c = bx0 + 80;
    let col_r = bx0 + 122;
    let r0 = by0 + 68;
    let r1 = by0 + 104;
    let r2 = by0 + 140;
    let r3 = by0 + 176;
    let r4 = by0 + 212;
    match slot_idx {
        0 => (col_l, r3), // RING (L)
        1 => (col_l, r2), // MAIN HAND
        2 => (col_r, r2), // OFF HAND
        3 => (col_r, r3), // RING (R)
        4 => (col_r, r0), // NECK
        5 => (col_c, r0), // HEAD
        6 => (col_l, r1), // BACK
        7 => (col_c, r1), // BODY
        8 => (col_c, r2), // BELT
        9 => (col_r, r1), // ARMS
        10 => (col_c, r3), // LEGS
        _ => (col_c, r4), // FEET
    }
}

#[inline]
pub fn modern_gold_rect(bx0: i32, by0: i32) -> [i32; 4] {
    [bx0 + 156, by0 + 206, bx0 + 266, by0 + 226]
}

#[inline]
pub fn modern_junk_rect(bx0: i32, by0: i32) -> [i32; 4] {
    [bx0 + 274, by0 + 206, bx0 + 338, by0 + 226]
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
        let ([bx0, by0, bx1, by1], [cx0, cy0, cx1, cy1], [sx0, sy0, sx1, sy1]) =
            compute_modern_drawer_rects(VIEW.XRES, VIEW.YRES, VIEW.x_offset, VIEW.y_offset);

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

            // Paper-doll equipment column (left side of Bag drawer)
            for i in 0..12 {
                let (px, py) = modern_paperdoll_slot_pos(bx0, by0, i);
                set_but(
                    (BUT_WEA_BEG + i) as i32,
                    px,
                    py,
                    18,
                    BUTID_WEA,
                    0,
                    0,
                );
            }
            // 4x4 Backpack grid (right side of Bag drawer)
            for x in 0..4 {
                for y in 0..4 {
                    set_but(
                        (BUT_INV_BEG + x + y * 4) as i32,
                        bx0 + 172 + x as i32 * 40,
                        by0 + 68 + y as i32 * 38,
                        19,
                        BUTID_INV,
                        0,
                        0,
                    );
                }
            }
            // Right-aligned Bag scrollbar
            set_but(BUT_SCR_UP as i32, bx0 + 327, by0 + 58, 12, GUI_BUFS.but_vec[BUT_SCR_UP].id, GUI_BUFS.but_vec[BUT_SCR_UP].val, GUI_BUFS.but_vec[BUT_SCR_UP].flags);
            set_but(BUT_SCR_TR as i32, bx0 + 327, GUI_BUFS.but_vec[BUT_SCR_TR].y, 14, GUI_BUFS.but_vec[BUT_SCR_TR].id, GUI_BUFS.but_vec[BUT_SCR_TR].val, GUI_BUFS.but_vec[BUT_SCR_TR].flags);
            set_but(BUT_SCR_DW as i32, bx0 + 327, by0 + 194, 12, GUI_BUFS.but_vec[BUT_SCR_DW].id, GUI_BUFS.but_vec[BUT_SCR_DW].val, GUI_BUFS.but_vec[BUT_SCR_DW].flags);

            // Footer Gold & Junk centers (exact rect hit-test in gui/pick.rs)
            let [gx0, gy0, gx1, gy1] = modern_gold_rect(bx0, by0);
            let [jx0, jy0, jx1, jy1] = modern_junk_rect(bx0, by0);
            GUI_BUFS.but_vec[(BUT_GLD) as usize].x = (gx0 + gx1) / 2;
            GUI_BUFS.but_vec[(BUT_GLD) as usize].y = (gy0 + gy1) / 2;
            GUI_BUFS.but_vec[(BUT_JNK) as usize].x = (jx0 + jx1) / 2;
            GUI_BUFS.but_vec[(BUT_JNK) as usize].y = (jy0 + jy1) / 2;

            // 4x4 Container/Shop grid (docked left of Bag drawer)
            for x in 0..4 {
                for y in 0..4 {
                    set_but(
                        (BUT_CON_BEG + x + y * 4) as i32,
                        cx0 + 34 + x as i32 * 38,
                        cy0 + 68 + y as i32 * 38,
                        19,
                        BUTID_CON,
                        0,
                        0,
                    );
                }
            }
            let mut sy_row = sy0 + 46;
            for i in 0..16 {
                let flags = GUI_BUFS.but_vec[(BUT_SKL_BEG + i) as usize].flags;
                let sidx = (GUI_PANEL.skloff as usize) + i;
                let is_empty = (sidx as i32) < GUI_PANEL.skltab_cnt
                    && GUI_BUFS.skltab_vec[sidx].v == -1;
                let ry = sy_row;
                sy_row += if is_empty { 9 } else { 16 };
                set_but(
                    (BUT_SKL_BEG + i) as i32,
                    sx0 + 20,
                    ry,
                    40,
                    BUTID_SKL,
                    0,
                    if ry > sy1 - 18 { flags | 2 } else { flags },
                );
            }

            if CON.cnt > 0 {
                set_but(BUT_SCL_UP as i32, cx0 + 175, cy0 + 58, 12, GUI_BUFS.but_vec[BUT_SCL_UP].id, GUI_BUFS.but_vec[BUT_SCL_UP].val, GUI_BUFS.but_vec[BUT_SCL_UP].flags);
                set_but(BUT_SCL_TR as i32, cx0 + 175, GUI_BUFS.but_vec[BUT_SCL_TR].y, 14, GUI_BUFS.but_vec[BUT_SCL_TR].id, GUI_BUFS.but_vec[BUT_SCL_TR].val, GUI_BUFS.but_vec[BUT_SCL_TR].flags);
                set_but(BUT_SCL_DW as i32, cx0 + 175, cy0 + 194, 12, GUI_BUFS.but_vec[BUT_SCL_DW].id, GUI_BUFS.but_vec[BUT_SCL_DW].val, GUI_BUFS.but_vec[BUT_SCL_DW].flags);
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

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
