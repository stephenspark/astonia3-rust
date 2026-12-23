//! Target cycling, smart interact, HUD bars/tooltips, active buffs, exp, military rank, and VITALS.rage.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use crate::display::window::VIEW;
use crate::gui::cmd::display_cmd;
use crate::gui::state::{GUI_BUFS, GUI_COLORS, GUI_RT, INPUT, SEL};
use crate::net::{PLAYER_STATE, SYNC, VITALS, WORLD};
use crate::{hd_set_environment, hd_set_player_status};
use std::ffi::{c_char, CStr};
use std::io::Write;

use crate::display::color::dd_copysprite;
use crate::display::text::{
    dd_display_text, dd_drawtext, dd_more_clip, dd_pop_clip, dd_push_clip, dd_scantext,
};
use crate::game::display_list::TARGET_LOCK;
use crate::game::map::hd_is_friendly_char;
use crate::gui::math::{dx_copysprite_emerald, dx_drawtext_gold, mil_rank, trans_date};
use crate::net::protocol::{cmd_kill, cmd_move, cmd_take, cmd_text, cmd_use, exp2level, level2exp};
use crate::net::server_effects::find_cn_ceffect;

const DIST: usize = crate::net::server_map::DIST;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;

const V_HP: usize = 0;
const V_MANA: usize = 2;
const V_RAGE: usize = 40;

const CMF_VISIBLE: u32 = 16;
const CMF_TAKE: u32 = 32;
const CMF_USE: u32 = 64;
const CMF_UNDERWATER: u32 = 256;

const SPR_GOLD_BEG: i32 = 100;

const BUT_GLD: usize = 67;
const BUT_MOD_WALK0: usize = 69;
const BUT_MOD_WALK1: usize = 70;
const BUT_MOD_WALK2: usize = 71;

const CMD_DROP_GOLD: i32 = 52;
const CMD_TAKE_GOLD: i32 = 53;

const DD_CENTER: i32 = 1;
const DD_RIGHT: i32 = 2;
const DD_NORMAL: i32 = 2;
const DD_SMALL: i32 = 8;
const DD_FRAME: i32 = 16;
const DD_BIG: i32 = 32;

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

struct HudState {
    time_text: [u8; 120],
    bless_text: [u8; 120],
    freeze_text: [u8; 120],
    potion_text: [u8; 120],
    rage_text: [u8; 120],
    level_text: [u8; 120],
    rank_text: [u8; 120],
    rh1: i32,
    rh2: i32,
    rm1: i32,
    rm2: i32,
    last_exp: i32,
    exp_ticker: i32,
}

impl HudState {
    const fn new() -> Self {
        Self {
            time_text: [0u8; 120],
            bless_text: [0u8; 120],
            freeze_text: [0u8; 120],
            potion_text: [0u8; 120],
            rage_text: [0u8; 120],
            level_text: [0u8; 120],
            rank_text: [0u8; 120],
            rh1: 0,
            rh2: 0,
            rm1: 0,
            rm2: 0,
            last_exp: 0,
            exp_ticker: 0,
        }
    }
}

static mut HUD_STATE: HudState = HudState::new();

static RANKNAME: [&str; 25] = [
    "nobody",
    "Private",
    "Private First Class",
    "Lance Corporal",
    "Corporal",
    "Sergeant",
    "Staff Sergeant",
    "Master Sergeant",
    "First Sergeant",
    "Sergeant Major",
    "Second Lieutenant",
    "First Lieutenant",
    "Captain",
    "Major",
    "Lieutenant Colonel",
    "Colonel",
    "Brigadier General",
    "Major General",
    "Lieutenant General",
    "General",
    "Field Marshal",
    "Knight of Astonia",
    "Baron of Astonia",
    "Earl of Astonia",
    "Warlord of Astonia",
];

#[inline]
fn set_cstr(dst: &mut [u8; 120], s: &str) {
    let bytes = s.as_bytes();
    let n = bytes.len().min(119);
    dst[..n].copy_from_slice(&bytes[..n]);
    dst[n] = 0;
}

#[inline]
fn mapmn(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= (MAPDX as i32) || y >= (MAPDY as i32) {
        return -1;
    }
    x + y * (MAPDX as i32)
}

pub fn hd_cycle_target(reverse: i32) {
    unsafe {
        let mut cands = [EMPTY_CAND; 64];
        let mut count = 0usize;
        let cx = (MAPDX / 2) as i32;
        let cy = (MAPDY / 2) as i32;
        let cells = &*(&raw const WORLD.map);
        let my_cn = cells[mapmn(cx, cy) as usize].cn;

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
                        wx: PLAYER_STATE.originx - cx + gx,
                        wy: PLAYER_STATE.originy - cy + gy,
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
                        wx: PLAYER_STATE.originx - cx + gx,
                        wy: PLAYER_STATE.originy - cy + gy,
                        mn: mn as i32,
                    };
                    count += 1;
                }
            }
        }

        if count == 0 {
            TARGET_LOCK.kind = 0;
            TARGET_LOCK.cn = 0;
            return;
        }

        cands[..count].sort_unstable_by(|a, b| {
            a.prio.cmp(&b.prio).then_with(|| a.dist2.cmp(&b.dist2)).then_with(|| a.mn.cmp(&b.mn))
        });

        let mut cur_idx: Option<usize> = None;
        for (i, c) in cands[..count].iter().enumerate() {
            if TARGET_LOCK.kind == 1 && c.cand_type == 1 && c.cn == TARGET_LOCK.cn {
                cur_idx = Some(i);
                break;
            }
            if TARGET_LOCK.kind == 2
                && c.cand_type == 2
                && c.wx == TARGET_LOCK.wx
                && c.wy == TARGET_LOCK.wy
            {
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
        TARGET_LOCK.kind = chosen.cand_type;
        TARGET_LOCK.cn = chosen.cn;
        TARGET_LOCK.wx = chosen.wx;
        TARGET_LOCK.wy = chosen.wy;
    }
}

pub fn hd_smart_interact() {
    unsafe {
        let cx = (MAPDX / 2) as i32;
        let cy = (MAPDY / 2) as i32;
        let cells = &*(&raw const WORLD.map);
        let my_cn = cells[mapmn(cx, cy) as usize].cn;

        if TARGET_LOCK.kind == 1 && TARGET_LOCK.cn > 0 {
            for gy in 0..MAPDY as i32 {
                for gx in 0..MAPDX as i32 {
                    let mn = (gx + gy * MAPDX as i32) as usize;
                    let c = &cells[mn];
                    if c.csprite != 0 && c.cn == TARGET_LOCK.cn && (c.flags & CMF_VISIBLE) != 0 {
                        let dx = gx - cx;
                        let dy = gy - cy;
                        let d2 = dx * dx + dy * dy;
                        if hd_is_friendly_char(mn as i32) != 0 {
                            if d2 <= 9 {
                                cmd_text(c"hi".as_ptr());
                            } else {
                                cmd_move(
                                    PLAYER_STATE.originx - cx + gx,
                                    PLAYER_STATE.originy - cy + gy,
                                );
                            }
                        } else {
                            cmd_kill(TARGET_LOCK.cn as i32);
                        }
                        return;
                    }
                }
            }
        } else if TARGET_LOCK.kind == 2 {
            let lx = TARGET_LOCK.wx - (PLAYER_STATE.originx - cx);
            let ly = TARGET_LOCK.wy - (PLAYER_STATE.originy - cy);
            if lx >= 0 && lx < MAPDX as i32 && ly >= 0 && ly < MAPDY as i32 {
                let mn = (lx + ly * MAPDX as i32) as usize;
                let c = &cells[mn];
                if c.isprite != 0 && (c.flags & CMF_VISIBLE) != 0 {
                    if (c.flags & CMF_TAKE) != 0 {
                        cmd_take(TARGET_LOCK.wx, TARGET_LOCK.wy);
                        return;
                    }
                    if (c.flags & CMF_USE) != 0 {
                        cmd_use(TARGET_LOCK.wx, TARGET_LOCK.wy);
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
                    best_wx = PLAYER_STATE.originx - cx + gx;
                    best_wy = PLAYER_STATE.originy - cy + gy;
                    best_cn = c.cn;
                }
            }
        }

        if best_mn != -1 {
            match best_prio {
                0 => cmd_take(best_wx, best_wy),
                1 => cmd_use(best_wx, best_wy),
                2 => {
                    TARGET_LOCK.kind = 1;
                    TARGET_LOCK.cn = best_cn;
                    cmd_kill(best_cn as i32);
                }
                3 => {
                    if best_d2 <= 9 {
                        cmd_text(c"hi".as_ptr());
                    } else {
                        cmd_move(best_wx, best_wy);
                    }
                }
                _ => {}
            }
        }
    }
}

pub fn display_screen() {
    unsafe {
        if crate::RENDER_CFG.modern_hud == 0 {
            dd_copysprite(999, 0, -VIEW.y_offset, DDFX_NLIGHT, DD_NORMAL);
            dd_copysprite(998, 0, 430, DDFX_NLIGHT, DD_NORMAL);
        }

        let mut h = 0i32;
        let mut m = 0i32;
        trans_date(SYNC.realtime, &mut h, &mut m);
        let (h1, h2, m1, m2) = ((h / 10) * 3, (h % 10) * 3, (m / 10) * 3, (m % 10) * 3);

        if h1 != HUD_STATE.rh1 {
            HUD_STATE.rh1 += 1;
        }
        if HUD_STATE.rh1 == 30 {
            HUD_STATE.rh1 = 0;
        }
        if h2 != HUD_STATE.rh2 {
            HUD_STATE.rh2 += 1;
        }
        if HUD_STATE.rh2 == 30 {
            HUD_STATE.rh2 = 0;
        }
        if m1 != HUD_STATE.rm1 {
            HUD_STATE.rm1 += 1;
        }
        if HUD_STATE.rm1 == 18 {
            HUD_STATE.rm1 = 0;
        }
        if m2 != HUD_STATE.rm2 {
            HUD_STATE.rm2 += 1;
        }
        if HUD_STATE.rm2 == 30 {
            HUD_STATE.rm2 = 0;
        }

        if crate::RENDER_CFG.modern_hud == 0 {
            dd_copysprite(200 + HUD_STATE.rh1, 730 - 2, 8 - VIEW.y_offset, DDFX_NLIGHT, DD_NORMAL);
            dd_copysprite(200 + HUD_STATE.rh2, 740 - 2, 8 - VIEW.y_offset, DDFX_NLIGHT, DD_NORMAL);
            dd_copysprite(200 + HUD_STATE.rm1, 754 - 2, 8 - VIEW.y_offset, DDFX_NLIGHT, DD_NORMAL);
            dd_copysprite(200 + HUD_STATE.rm2, 764 - 2, 8 - VIEW.y_offset, DDFX_NLIGHT, DD_NORMAL);
        }

        let tt = &mut *(&raw mut HUD_STATE.time_text);
        let mut w = &mut tt[..119];
        let _ = write!(w, "{h:02}:{m:02} Astonia Standard Time");
        let written = 119 - w.len();
        tt[written] = 0;

        let cmn = mapmn((MAPDX / 2) as i32, (MAPDY / 2) as i32) as usize;
        let cell = &(*(&raw const WORLD.map))[cmn];
        let indoor =
            if (cell.flags & CMF_UNDERWATER) != 0 || (cell.rlight < 10 && (7..19).contains(&h)) {
                1
            } else {
                0
            };
        hd_set_environment(indoor, h);

        let vals = &*(&raw const WORLD.value);
        let mhp = vals[0][V_HP];
        let mmn = vals[0][V_MANA];
        let hp_pct = if mhp > 0 { VITALS.hp as f32 / mhp as f32 } else { 1.0 };
        let mn_pct = if mmn > 0 { VITALS.mana as f32 / mmn as f32 } else { 1.0 };
        let sh_pct = if mhp > 0 { VITALS.lifeshield as f32 / mhp as f32 } else { 0.0 };
        hd_set_player_status(hp_pct, mn_pct, sh_pct, TARGET_LOCK.player_frozen);
    }
}

pub fn display_text() {
    unsafe {
        dd_display_text();
        let hs = &mut *(&raw mut GUI_RT.hitsel);
        if dd_scantext(INPUT.mousex, INPUT.mousey, hs.as_mut_ptr() as *mut c_char) == 0 {
            hs[0] = 0;
        }
        display_cmd();
    }
}

pub fn display_gold() {
    unsafe {
        let g = &(&(*(&raw const GUI_BUFS.but_vec)))[BUT_GLD];
        let x = g.x;
        let y = g.y;
        let light = if SEL.lcmd == CMD_TAKE_GOLD || SEL.lcmd == CMD_DROP_GOLD {
            DDFX_BRIGHT
        } else {
            DDFX_NLIGHT
        };
        if crate::RENDER_CFG.modern_hud != 0 {
            let ([bx0, by0, _, _], _, _) = crate::gui::layout::compute_modern_drawer_rects(
                VIEW.XRES,
                VIEW.YRES,
                VIEW.x_offset,
                VIEW.y_offset,
            );
            let [gx0, gy0, gx1, gy1] = crate::gui::layout::modern_gold_rect(bx0, by0);
            let hov = SEL.butsel == BUT_GLD as i32;
            let bdr = if hov || SEL.capbut == BUT_GLD as i32 {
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
            let shown = if SEL.capbut == BUT_GLD as i32 { SEL.takegold } else { VITALS.gold };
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
                GUI_COLORS.text,
                DD_SMALL | DD_FRAME,
                buf.as_ptr() as *const c_char,
            );
            return;
        }
        dd_copysprite(SPR_GOLD_BEG + 7, x, y, light, DD_CENTER);
        if SEL.capbut == BUT_GLD as i32 {
            dx_drawtext_gold(x, y, GUI_COLORS.text, SEL.takegold);
            dx_drawtext_gold(x, y + 12, GUI_COLORS.text, VITALS.gold - SEL.takegold);
        } else {
            dx_drawtext_gold(x, y + 12, GUI_COLORS.text, VITALS.gold);
        }
    }
}

pub fn display_mode() {
    static SPEEDTEXT: [&CStr; 3] = [c"NORMAL", c"FAST", c"STEALTH"];
    unsafe {
        let (seltxt, lg, col) = if SEL.butsel >= BUT_MOD_WALK0 as i32
            && SEL.butsel <= BUT_MOD_WALK2 as i32
        {
            let st = SEL.butsel - BUT_MOD_WALK0 as i32;
            (st, 2, if st == PLAYER_STATE.pspeed { GUI_COLORS.lightblue } else { GUI_COLORS.blue })
        } else {
            (PLAYER_STATE.pspeed, 1, GUI_COLORS.lightblue)
        };
        let sel = PLAYER_STATE.pspeed;
        let b0 = &(&(*(&raw const GUI_BUFS.but_vec)))[BUT_MOD_WALK0];
        let b1 = &(&(*(&raw const GUI_BUFS.but_vec)))[BUT_MOD_WALK1];
        let b2 = &(&(*(&raw const GUI_BUFS.but_vec)))[BUT_MOD_WALK2];

        dx_copysprite_emerald(b0.x, b0.y, 4, if sel == 0 { lg } else { 0 });
        dx_copysprite_emerald(b1.x, b1.y, 4, if sel == 1 { lg } else { 0 });
        dx_copysprite_emerald(b2.x, b2.y, 4, if sel == 2 { lg } else { 0 });

        dd_drawtext(
            b0.x,
            b0.y + 7,
            GUI_COLORS.blue,
            DD_SMALL | DD_FRAME | DD_CENTER,
            c"F6".as_ptr(),
        );
        dd_drawtext(
            b1.x,
            b1.y + 7,
            GUI_COLORS.blue,
            DD_SMALL | DD_FRAME | DD_CENTER,
            c"F5".as_ptr(),
        );
        dd_drawtext(
            b2.x,
            b2.y + 7,
            GUI_COLORS.blue,
            DD_SMALL | DD_FRAME | DD_CENTER,
            c"F7".as_ptr(),
        );

        if (0..3).contains(&seltxt) {
            dd_drawtext(
                b0.x,
                b0.y - 13,
                col,
                DD_SMALL | DD_CENTER | DD_FRAME,
                SPEEDTEXT[seltxt as usize].as_ptr(),
            );
        }
    }
}

pub fn display_mouseover() {
    unsafe {
        let mx = INPUT.mousex;
        let my = INPUT.mousey;
        if (496..=551).contains(&my) {
            if (207..=214).contains(&mx) {
                dd_drawtext(
                    INPUT.mousex,
                    INPUT.mousey - 16,
                    0xffff,
                    DD_BIG | DD_FRAME | DD_CENTER,
                    (*(&raw const HUD_STATE.rage_text)).as_ptr() as *const c_char,
                );
            }
            if (197..=204).contains(&mx) {
                dd_drawtext(
                    INPUT.mousex,
                    INPUT.mousey - 16,
                    0xffff,
                    DD_BIG | DD_FRAME | DD_CENTER,
                    (*(&raw const HUD_STATE.bless_text)).as_ptr() as *const c_char,
                );
            }
            if (187..=194).contains(&mx) {
                dd_drawtext(
                    INPUT.mousex,
                    INPUT.mousey - 16,
                    0xffff,
                    DD_BIG | DD_FRAME | DD_CENTER,
                    (*(&raw const HUD_STATE.freeze_text)).as_ptr() as *const c_char,
                );
            }
            if (177..=184).contains(&mx) {
                dd_drawtext(
                    INPUT.mousex,
                    INPUT.mousey - 16,
                    0xffff,
                    DD_BIG | DD_FRAME | DD_CENTER,
                    (*(&raw const HUD_STATE.potion_text)).as_ptr() as *const c_char,
                );
            }
        }
        let top_my = INPUT.mousey + VIEW.y_offset;
        let mx = INPUT.mousex;
        if (25..=135).contains(&mx) {
            if (5..=13).contains(&top_my) {
                dd_drawtext(
                    INPUT.mousex + 16,
                    INPUT.mousey - 4,
                    0xffff,
                    DD_BIG | DD_FRAME,
                    (*(&raw const HUD_STATE.level_text)).as_ptr() as *const c_char,
                );
            }
            if (22..=30).contains(&top_my) {
                dd_drawtext(
                    INPUT.mousex + 16,
                    INPUT.mousey - 4,
                    0xffff,
                    DD_BIG | DD_FRAME,
                    (*(&raw const HUD_STATE.rank_text)).as_ptr() as *const c_char,
                );
            }
        }
        let mx = INPUT.mousex;
        if (728..=772).contains(&mx) && (7..=17).contains(&top_my) {
            dd_drawtext(
                INPUT.mousex - 16,
                INPUT.mousey - 4,
                0xffff,
                DD_BIG | DD_FRAME | DD_RIGHT,
                (*(&raw const HUD_STATE.time_text)).as_ptr() as *const c_char,
            );
        }
    }
}

pub fn display_selfspells() {
    unsafe {
        let cn =
            (*(&raw const WORLD.map))[mapmn((MAPDX / 2) as i32, (MAPDY / 2) as i32) as usize].cn;
        if cn == 0 {
            return;
        }
        set_cstr(&mut *(&raw mut HUD_STATE.bless_text), "Bless: Not active");
        set_cstr(&mut *(&raw mut HUD_STATE.freeze_text), "Freeze: Not active");
        set_cstr(&mut *(&raw mut HUD_STATE.potion_text), "Potion: Not active");

        let cef = &*(&raw const WORLD.ceffect);
        for n in 0..4 {
            let nr = find_cn_ceffect(cn as i32, n);
            if nr == -1 {
                continue;
            }
            let w = &cef[nr as usize].words;
            match w[1] {
                9 => {
                    let dur = (w[4] - w[3]).max(1);
                    let rem = w[4] - SYNC.tick;
                    let step = 50 - 50 * rem / dur;
                    dd_push_clip();
                    dd_more_clip(0, 0, 800, 119 + 430);
                    let l = if rem < 24 * 30 && (SYNC.tick & 4) != 0 {
                        DDFX_BRIGHT
                    } else {
                        DDFX_NLIGHT
                    };
                    dd_copysprite(997, 179 + 20, 68 + 430 + step, l, DD_NORMAL);
                    dd_pop_clip();
                    let bt = &mut *(&raw mut HUD_STATE.bless_text);
                    let mut wr = &mut bt[..119];
                    let _ = write!(wr, "Bless: {}s to go", rem / crate::net::current_tickrate());
                    let len = 119 - wr.len();
                    bt[len] = 0;
                }
                11 => {
                    let dur = (w[4] - w[3]).max(1);
                    let rem = w[4] - SYNC.tick;
                    let step = 50 - 50 * rem / dur;
                    dd_push_clip();
                    dd_more_clip(0, 0, 800, 119 + 430);
                    dd_copysprite(997, 179 + 10, 68 + 430 + step, DDFX_NLIGHT, DD_NORMAL);
                    dd_pop_clip();
                    let ft = &mut *(&raw mut HUD_STATE.freeze_text);
                    let mut wr = &mut ft[..119];
                    let _ = write!(wr, "Freeze: {}s to go", rem / crate::net::current_tickrate());
                    let len = 119 - wr.len();
                    ft[len] = 0;
                }
                14 => {
                    let dur = (w[4] - w[3]).max(1);
                    let rem = w[4] - SYNC.tick;
                    let step = 50 - 50 * rem / dur;
                    dd_push_clip();
                    dd_more_clip(0, 0, 800, 119 + 430);
                    let l =
                        if step >= 40 && (SYNC.tick & 4) != 0 { DDFX_BRIGHT } else { DDFX_NLIGHT };
                    dd_copysprite(997, 179, 68 + 430 + step, l, DD_NORMAL);
                    dd_pop_clip();
                    let pt = &mut *(&raw mut HUD_STATE.potion_text);
                    let mut wr = &mut pt[..119];
                    let _ = write!(wr, "Potion: {}s to go", rem / crate::net::current_tickrate());
                    let len = 119 - wr.len();
                    pt[len] = 0;
                }
                _ => {}
            }
        }
    }
}

pub fn display_exp() {
    unsafe {
        set_cstr(&mut *(&raw mut HUD_STATE.level_text), "Level: unknown");
        let cn = (*(&raw const WORLD.map))[MAPDX * MAPDY / 2].cn as usize;
        let level = (*(&raw const WORLD.player))[cn].level as i32;
        let expe = VITALS.experience;
        let clevel = exp2level(expe);
        let nlevel = level + 1;
        let mut step = level2exp(nlevel) - expe;
        let total = level2exp(nlevel) - level2exp(clevel);
        if step > total {
            step = total;
        }
        if total != 0 {
            if HUD_STATE.last_exp != expe {
                HUD_STATE.exp_ticker = 3;
                HUD_STATE.last_exp = expe;
            }
            dd_push_clip();
            dd_more_clip(0, -VIEW.y_offset, 31 + 100 - 100 * step / total, 15 - VIEW.y_offset);
            dd_copysprite(
                996,
                31,
                7 - VIEW.y_offset,
                if HUD_STATE.exp_ticker != 0 { DDFX_BRIGHT } else { DDFX_NLIGHT },
                DD_NORMAL,
            );
            dd_pop_clip();
            if HUD_STATE.exp_ticker != 0 {
                HUD_STATE.exp_ticker -= 1;
            }
            let lt = &mut *(&raw mut HUD_STATE.level_text);
            let mut wr = &mut lt[..119];
            let _ = write!(wr, "Level: From {clevel} to {nlevel}");
            let len = 119 - wr.len();
            lt[len] = 0;
        }
    }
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

pub fn display_military() {
    unsafe {
        set_cstr(&mut *(&raw mut HUD_STATE.rank_text), "Rank: none or unknown");
        let rank = mil_rank(VITALS.mil_exp);
        let cost1 = rank * rank * rank;
        let cost2 = (rank + 1) * (rank + 1) * (rank + 1);
        let total = cost2 - cost1;
        let step = (VITALS.mil_exp - cost1).min(total);
        if VITALS.mil_exp != 0 && total != 0 {
            if rank < 24 {
                dd_push_clip();
                dd_more_clip(0, -VIEW.y_offset, 31 + 100 * step / total, 32 - VIEW.y_offset);
                dd_copysprite(993, 31, 24 - VIEW.y_offset, DDFX_NLIGHT, DD_NORMAL);
                dd_pop_clip();
                let rt = &mut *(&raw mut HUD_STATE.rank_text);
                let mut wr = &mut rt[..119];
                let _ = write!(
                    wr,
                    "Rank: '{}' to '{}'",
                    RANKNAME[rank as usize],
                    RANKNAME[(rank + 1) as usize]
                );
                let len = 119 - wr.len();
                rt[len] = 0;
            } else {
                set_cstr(&mut *(&raw mut HUD_STATE.rank_text), "Rank: Warlord of Astonia");
            }
        }
    }
}

pub fn display_rage() {
    unsafe {
        set_cstr(&mut *(&raw mut HUD_STATE.rage_text), "Rage: Not active");
        let max_rage = (*(&raw const WORLD.value))[0][V_RAGE];
        if max_rage == 0 || VITALS.rage == 0 {
            return;
        }
        let step = 50 - 50 * VITALS.rage / max_rage;
        dd_push_clip();
        dd_more_clip(0, 0, 800, 119 + 430);
        dd_copysprite(997, 179 + 30, 68 + 430 + step, DDFX_NLIGHT, DD_NORMAL);
        dd_pop_clip();
        let rt = &mut *(&raw mut HUD_STATE.rage_text);
        let mut wr = &mut rt[..119];
        let _ = write!(wr, "Rage: {}%", 100 * VITALS.rage / max_rage);
        let len = 119 - wr.len();
        rt[len] = 0;
    }
}

pub fn display_game_special() {
    unsafe {
        if PLAYER_STATE.display_gfx == 0 {
            return;
        }
        match PLAYER_STATE.display_gfx {
            1 => dd_copysprite(50473, 343, 540, 14, 0),
            2 => dd_copysprite(50473, 423, 167, 14, 0),
            3 => {
                let dx = (SYNC.tick - PLAYER_STATE.display_time) * 450 / 120;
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
                let dx = (SYNC.tick - PLAYER_STATE.display_time) * 150 / 120;
                if dx < 150 {
                    dd_copysprite(50474, 188, 447 + dx, 14, 0);
                }
            }
            10 => dd_copysprite(50474, 205, 459, 14, 0),
            11 => {
                let dx = (SYNC.tick - PLAYER_STATE.display_time) * 150 / 120;
                if dx < 150 {
                    dd_copysprite(50476, 200, 440 + dx, 14, 0);
                }
            }
            12 => {
                let dx = (SYNC.tick - PLAYER_STATE.display_time) * 150 / 120;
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
}
