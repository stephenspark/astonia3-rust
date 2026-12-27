//! Target cycling, smart interact, HUD bars/tooltips, active buffs, exp, military rank, and rage.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use crate::display::window::view;
use crate::gui::cmd::display_cmd;
use crate::gui::state::{gui_colors, input, sel, GUI_RT};
use crate::net::{player_state, vitals, SYNC, WORLD};
use crate::{hd_set_environment, hd_set_player_status};
use std::ffi::{c_char, CStr};
use std::io::Write;

use crate::display::color::dd_copysprite;
use crate::display::text::{dd_display_text, dd_drawtext, dd_scantext};
use crate::game::display_list::TARGET_LOCK;
use crate::game::map::hd_is_friendly_char;
use crate::gui::math::trans_date;
use crate::net::protocol::{cmd_kill, cmd_move, cmd_take, cmd_text, cmd_use};

const DIST: usize = crate::net::server_map::DIST;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;

const V_HP: usize = 0;
const V_MANA: usize = 2;

const CMF_VISIBLE: u32 = 16;
const CMF_TAKE: u32 = 32;
const CMF_USE: u32 = 64;
const CMF_UNDERWATER: u32 = 256;

const BUT_GLD: usize = 67;

const CMD_DROP_GOLD: i32 = 52;
const CMD_TAKE_GOLD: i32 = 53;

const DD_SMALL: i32 = 8;
const DD_FRAME: i32 = 16;

const DDFX_BRIGHT: i32 = 0;
const DDFX_NLIGHT: i32 = 15;

#[derive(Copy, Clone)]
struct HdTargetCand {
    cand_type: i32,
    prio: i32,
    dist2: i32,
    cn: u32,
    wx: i32,
    wy: i32,
    mn: i32,
}

const EMPTY_CAND: HdTargetCand =
    HdTargetCand { cand_type: 0, prio: 0, dist2: 0, cn: 0, wx: 0, wy: 0, mn: 0 };

#[inline]
fn mapmn(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= (MAPDX as i32) || y >= (MAPDY as i32) {
        return -1;
    }
    x + y * (MAPDX as i32)
}

pub fn hd_cycle_target(reverse: i32) {
    let cx = (MAPDX / 2) as i32;
    let cy = (MAPDY / 2) as i32;
    let (my_cn, mut cands, count) = WORLD.with_borrow(|w| {
        let cells = &w.map;
        let my_cn = cells[mapmn(cx, cy) as usize].cn;
        let mut cands = [EMPTY_CAND; 64];
        let mut count = 0usize;

        for gy in (cy - 14)..=(cy + 14) {
            if gy < 0 || gy >= MAPDY as i32 {
                continue;
            }
            for gx in (cx - 14)..=(cx + 14) {
                if gx < 0 || gx >= MAPDX as i32 || (gx == cx && gy == cy) {
                    continue;
                }
                let mn = (gx + gy * MAPDX as i32) as usize;
                let c = &cells[mn];
                if (c.flags & CMF_VISIBLE) == 0 {
                    continue;
                }
                let dx = gx - cx;
                let dy = gy - cy;
                let d2 = dx * dx + dy * dy;

                if c.csprite != 0 && c.cn != 0 && c.cn != my_cn && d2 <= 196 && count < 64 {
                    let fr = hd_is_friendly_char(mn as i32);
                    cands[count] = HdTargetCand {
                        cand_type: 1,
                        prio: if fr != 0 { 3 } else { 0 },
                        dist2: d2,
                        cn: c.cn,
                        wx: player_state().originx - cx + gx,
                        wy: player_state().originy - cy + gy,
                        mn: mn as i32,
                    };
                    count += 1;
                } else if c.isprite != 0
                    && (c.flags & (CMF_TAKE | CMF_USE)) != 0
                    && d2 <= 64
                    && count < 64
                {
                    cands[count] = HdTargetCand {
                        cand_type: 2,
                        prio: if (c.flags & CMF_TAKE) != 0 { 1 } else { 2 },
                        dist2: d2,
                        cn: 0,
                        wx: player_state().originx - cx + gx,
                        wy: player_state().originy - cy + gy,
                        mn: mn as i32,
                    };
                    count += 1;
                }
            }
        }
        (my_cn, cands, count)
    });
    let _ = my_cn;

    if count == 0 {
        let mut tl = TARGET_LOCK.get();
        tl.kind = 0;
        tl.cn = 0;
        TARGET_LOCK.set(tl);
        return;
    }

    cands[..count].sort_unstable_by(|a, b| {
        a.prio.cmp(&b.prio).then_with(|| a.dist2.cmp(&b.dist2)).then_with(|| a.mn.cmp(&b.mn))
    });

    let tl = TARGET_LOCK.get();
    let mut cur_idx: Option<usize> = None;
    for (i, c) in cands[..count].iter().enumerate() {
        if tl.kind == 1 && c.cand_type == 1 && c.cn == tl.cn {
            cur_idx = Some(i);
            break;
        }
        if tl.kind == 2 && c.cand_type == 2 && c.wx == tl.wx && c.wy == tl.wy {
            cur_idx = Some(i);
            break;
        }
    }

    let next_idx = match cur_idx {
        None => {
            if reverse != 0 {
                count - 1
            } else {
                0
            }
        }
        Some(i) => {
            if reverse != 0 {
                (i + count - 1) % count
            } else {
                (i + 1) % count
            }
        }
    };

    let chosen = cands[next_idx];
    let mut tl = tl;
    tl.kind = chosen.cand_type;
    tl.cn = chosen.cn;
    tl.wx = chosen.wx;
    tl.wy = chosen.wy;
    TARGET_LOCK.set(tl);
}

pub fn hd_smart_interact() {
    let cx = (MAPDX / 2) as i32;
    let cy = (MAPDY / 2) as i32;
    WORLD.with_borrow(|w| {
        let cells = &w.map;
        let my_cn = cells[mapmn(cx, cy) as usize].cn;

        let tl = TARGET_LOCK.get();
        if tl.kind == 1 && tl.cn > 0 {
            for gy in 0..MAPDY as i32 {
                for gx in 0..MAPDX as i32 {
                    let mn = (gx + gy * MAPDX as i32) as usize;
                    let c = &cells[mn];
                    if c.csprite != 0 && c.cn == tl.cn && (c.flags & CMF_VISIBLE) != 0 {
                        let dx = gx - cx;
                        let dy = gy - cy;
                        let d2 = dx * dx + dy * dy;
                        if hd_is_friendly_char(mn as i32) != 0 {
                            if d2 <= 9 {
                                cmd_text(c"hello".as_ptr());
                            } else {
                                cmd_move(
                                    player_state().originx - cx + gx,
                                    player_state().originy - cy + gy,
                                );
                            }
                        } else {
                            cmd_kill(tl.cn as i32);
                        }
                        return;
                    }
                }
            }
        } else if tl.kind == 2 {
            let lx = tl.wx - (player_state().originx - cx);
            let ly = tl.wy - (player_state().originy - cy);
            if lx >= 0 && lx < MAPDX as i32 && ly >= 0 && ly < MAPDY as i32 {
                let mn = (lx + ly * MAPDX as i32) as usize;
                let c = &cells[mn];
                if c.isprite != 0 && (c.flags & CMF_VISIBLE) != 0 {
                    if (c.flags & CMF_TAKE) != 0 {
                        cmd_take(tl.wx, tl.wy);
                        return;
                    }
                    if (c.flags & CMF_USE) != 0 {
                        cmd_use(tl.wx, tl.wy);
                        return;
                    }
                }
            }
        }

        let mut best_prio = 99;
        let mut best_d2 = 999999;
        let mut best_mn: i32 = -1;
        let mut best_wx = 0;
        let mut best_wy = 0;
        let mut best_cn = 0u32;

        for gy in (cy - 6)..=(cy + 6) {
            if gy < 0 || gy >= MAPDY as i32 {
                continue;
            }
            for gx in (cx - 6)..=(cx + 6) {
                if gx < 0 || gx >= MAPDX as i32 || (gx == cx && gy == cy) {
                    continue;
                }
                let mn = (gx + gy * MAPDX as i32) as usize;
                let c = &cells[mn];
                if (c.flags & CMF_VISIBLE) == 0 {
                    continue;
                }
                let dx = gx - cx;
                let dy = gy - cy;
                let d2 = dx * dx + dy * dy;
                let mut prio = 99;

                if c.isprite != 0 && (c.flags & CMF_TAKE) != 0 && d2 <= 20 {
                    prio = 0;
                } else if c.isprite != 0 && (c.flags & CMF_USE) != 0 && d2 <= 20 {
                    prio = 1;
                } else if c.csprite != 0 && c.cn != 0 && c.cn != my_cn {
                    let fr = hd_is_friendly_char(mn as i32);
                    if fr == 0 && d2 <= 36 {
                        prio = 2;
                    } else if fr != 0 && d2 <= 10 {
                        prio = 3;
                    }
                }
                if prio < best_prio || (prio == best_prio && d2 < best_d2) {
                    best_prio = prio;
                    best_d2 = d2;
                    best_mn = mn as i32;
                    best_wx = player_state().originx - cx + gx;
                    best_wy = player_state().originy - cy + gy;
                    best_cn = c.cn;
                }
            }
        }

        if best_mn != -1 {
            match best_prio {
                0 => cmd_take(best_wx, best_wy),
                1 => cmd_use(best_wx, best_wy),
                2 => {
                    let mut tl = TARGET_LOCK.get();
                    tl.kind = 1;
                    tl.cn = best_cn;
                    TARGET_LOCK.set(tl);
                    cmd_kill(best_cn as i32);
                }
                3 => {
                    if best_d2 <= 9 {
                        cmd_text(c"hello".as_ptr());
                    } else {
                        cmd_move(best_wx, best_wy);
                    }
                }
                _ => {}
            }
        }
    });
}

/// 1-key quick pickup (`G`): pick up the nearest visible ground item or gold within 8 tiles.
pub fn hd_quick_loot() {
    WORLD.with_borrow(|w| {
        let cells = &w.map;
        let cx = (MAPDX / 2) as i32;
        let cy = (MAPDY / 2) as i32;
        let mut best_d2 = 9999i32;
        let mut best_pos: Option<(i32, i32)> = None;

        for gy in (cy - 8).max(0)..=(cy + 8).min(MAPDY as i32 - 1) {
            for gx in (cx - 8).max(0)..=(cx + 8).min(MAPDX as i32 - 1) {
                let mn = (gx + gy * MAPDX as i32) as usize;
                let c = &cells[mn];
                if (c.flags & CMF_VISIBLE) == 0 || c.isprite == 0 || (c.flags & CMF_TAKE) == 0 {
                    continue;
                }
                let dx = gx - cx;
                let dy = gy - cy;
                let d2 = dx * dx + dy * dy;
                if d2 < best_d2 {
                    best_d2 = d2;
                    let wx = player_state().originx - cx + gx;
                    let wy = player_state().originy - cy + gy;
                    best_pos = Some((wx, wy));
                }
            }
        }
        if let Some((wx, wy)) = best_pos {
            cmd_take(wx, wy);
        }
    });
}

pub fn display_screen() {
    let mut h = 0i32;
    let mut m = 0i32;
    trans_date(SYNC.with_borrow(|s| s.realtime), &mut h, &mut m);

    let cmn = mapmn((MAPDX / 2) as i32, (MAPDY / 2) as i32) as usize;
    let cell = WORLD.with_borrow(|w| w.map[cmn]);
    let indoor = if (cell.flags & CMF_UNDERWATER) != 0 || (cell.rlight < 10 && (7..19).contains(&h))
    {
        1
    } else {
        0
    };
    hd_set_environment(indoor, h);

    let vals = WORLD.with_borrow(|w| w.value);
    let mhp = vals[0][V_HP];
    let mmn = vals[0][V_MANA];
    let mls = vals[0][astonia_proto::V_MAGICSHIELD] * 2;
    let hp_pct = if mhp > 0 { vitals().hp as f32 / mhp as f32 } else { 1.0 };
    let mn_pct = if mmn > 0 { vitals().mana as f32 / mmn as f32 } else { 1.0 };
    let sh_pct = if mls > 0 { (vitals().lifeshield as f32 / mls as f32).min(1.0) } else { 0.0 };
    hd_set_player_status(hp_pct, mn_pct, sh_pct, TARGET_LOCK.get().player_frozen);
}

#[allow(dead_code)]
pub fn display_text() {
    dd_display_text();
    let inp = input();
    GUI_RT.with_borrow_mut(|rt| {
        if dd_scantext(inp.mousex, inp.mousey, rt.hitsel.as_mut_ptr() as *mut c_char) == 0 {
            rt.hitsel[0] = 0;
        }
    });
    display_cmd();
}

pub fn display_gold() {
    let s = sel();
    let cols = gui_colors();
    let light =
        if s.lcmd == CMD_TAKE_GOLD || s.lcmd == CMD_DROP_GOLD { DDFX_BRIGHT } else { DDFX_NLIGHT };
    let ([bx0, by0, _, _], _, _) = crate::gui::layout::compute_modern_drawer_rects(
        view().XRES,
        view().YRES,
        view().x_offset,
        view().y_offset,
    );
    let [gx0, gy0, gx1, gy1] = crate::gui::layout::modern_gold_rect(bx0, by0);
    let hov = s.butsel == BUT_GLD as i32;
    let bdr = if hov || s.capbut == BUT_GLD as i32 {
        ((210u16 >> 3) << 11) | ((174u16 >> 2) << 5) | (98u16 >> 3)
    } else {
        ((92u16 >> 3) << 11) | ((74u16 >> 2) << 5) | (48u16 >> 3)
    };
    let bg = ((18u16 >> 3) << 11) | ((16u16 >> 2) << 5) | (14u16 >> 3);
    crate::display::text::dd_rect(gx0, gy0, gx1, gy1, bdr);
    crate::display::text::dd_rect(gx0 + 1, gy0 + 1, gx1 - 1, gy1 - 1, bg);
    // Crisp pixel-centered metallic gold coin emblem inside footer box
    let cx = bx0 + 168;
    let cy = by0 + 216;
    let rim = if light == DDFX_BRIGHT {
        ((252u16 >> 3) << 11) | ((224u16 >> 2) << 5) | (124u16 >> 3)
    } else {
        ((168u16 >> 3) << 11) | ((124u16 >> 2) << 5) | (40u16 >> 3)
    };
    let fill = ((232u16 >> 3) << 11) | ((184u16 >> 2) << 5) | (64u16 >> 3);
    let gleam = ((255u16 >> 3) << 11) | ((238u16 >> 2) << 5) | (162u16 >> 3);
    crate::display::text::dd_rect(cx - 4, cy - 5, cx + 4, cy + 5, rim);
    crate::display::text::dd_rect(cx - 5, cy - 4, cx + 5, cy + 4, rim);
    crate::display::text::dd_rect(cx - 3, cy - 4, cx + 3, cy + 4, fill);
    crate::display::text::dd_rect(cx - 4, cy - 3, cx + 4, cy + 3, fill);
    crate::display::text::dd_rect(cx - 2, cy - 2, cx, cy - 1, gleam);
    crate::display::text::dd_rect(cx - 1, cy - 3, cx + 1, cy - 2, gleam);
    let mut buf = [0u8; 64];
    let shown = if s.capbut == BUT_GLD as i32 { s.takegold } else { vitals().gold };
    let mut w = &mut buf[..63];
    if shown > 99 {
        let _ = write!(w, "{}.{:02}G", shown / 100, shown % 100);
    } else {
        let _ = write!(w, "{shown}s");
    }
    let written = 63 - w.len();
    buf[written] = 0;
    dd_drawtext(
        bx0 + 182,
        by0 + 212,
        cols.text,
        DD_SMALL | DD_FRAME,
        buf.as_ptr() as *const c_char,
    );
}

pub fn gui_rank_name(rnk: i32) -> *const c_char {
    static NAMES: [&CStr; 25] = [
        c"nobody",
        c"Private",
        c"Private First Class",
        c"Lance Corporal",
        c"Corporal",
        c"Sergeant",
        c"Staff Sergeant",
        c"Master Sergeant",
        c"First Sergeant",
        c"Sergeant Major",
        c"Second Lieutenant",
        c"First Lieutenant",
        c"Captain",
        c"Major",
        c"Lieutenant Colonel",
        c"Colonel",
        c"Brigadier General",
        c"Major General",
        c"Lieutenant General",
        c"General",
        c"Field Marshal",
        c"Knight of Astonia",
        c"Baron of Astonia",
        c"Earl of Astonia",
        c"Warlord of Astonia",
    ];
    if (0..25).contains(&rnk) {
        NAMES[rnk as usize].as_ptr()
    } else {
        c"Warlord".as_ptr()
    }
}

pub fn display_game_special() {
    if player_state().display_gfx == 0 {
        return;
    }
    match player_state().display_gfx {
        1 => dd_copysprite(50473, 343, 540, 14, 0),
        2 => dd_copysprite(50473, 423, 167, 14, 0),
        3 => {
            let dx = (SYNC.with_borrow(|s| s.tick) - player_state().display_time) * 450 / 120;
            if dx < 450 {
                dd_copysprite(50475, 175 + dx, 60, 14, 0);
            }
        }
        4 => dd_copysprite(50475, 218, 60, 14, 0),
        5 => dd_copysprite(50475, 257, 60, 14, 0),
        6 => dd_copysprite(50475, 23, 45, 14, 0),
        7 => dd_copysprite(50475, 75, 47, 14, 0),
        8 => dd_copysprite(50475, 763, 62, 14, 0),
        9 => {
            let dx = (SYNC.with_borrow(|s| s.tick) - player_state().display_time) * 150 / 120;
            if dx < 150 {
                dd_copysprite(50474, 188, 447 + dx, 14, 0);
            }
        }
        10 => dd_copysprite(50474, 205, 459, 14, 0),
        11 => {
            let dx = (SYNC.with_borrow(|s| s.tick) - player_state().display_time) * 150 / 120;
            if dx < 150 {
                dd_copysprite(50476, 200, 440 + dx, 14, 0);
            }
        }
        12 => {
            let dx = (SYNC.with_borrow(|s| s.tick) - player_state().display_time) * 150 / 120;
            if dx < 150 {
                dd_copysprite(50476, 618, 445 + dx, 14, 0);
            }
        }
        13 => dd_copysprite(50476, 625, 456, 14, 0),
        14 => dd_copysprite(50476, 700, 456, 14, 0),
        15 => dd_copysprite(50476, 741, 456, 14, 0),
        16 => dd_copysprite(50476, 353, 203, 14, 0),
        17 => {
            dd_copysprite(50473, 722, 382, 14, 0);
            dd_copysprite(50475, 257, 60, 14, 0);
        }
        other => dd_copysprite(other, 550, 250, 14, 0),
    }
}
