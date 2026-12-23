//! Top-level frame display orchestrator (`display()`).
//! Direct ABI-compatible port of `display()` in `Astonia_3_Client/moac/gui.c`.

use crate::display::window::{DD_STATS, VIEW};
use crate::gui::state::{gui_is_alt_down, GUI_BUFS, GUI_CFG, GUI_COLORS, GUI_PANEL, GUI_RT, INPUT};
use crate::net::{CON, NET, PLAYER_STATE, SYNC, VITALS, WORLD};
use crate::{
    hd_begin_world_pass, hd_draw_frosted_panel, hd_end_world_pass, hd_hud_poll_action,
    hd_update_hud_state,
};
use std::ffi::{c_char, CStr};
use std::io::Write;

use crate::display::cache::CACHE_STATS;
use crate::display::color::dd_copysprite;
use crate::display::text::{
    dd_drawtext, dd_more_clip, dd_pop_clip, dd_push_clip, dd_rect, dd_sync_modern_chat,
};
use crate::game::display_list::{DL_STATS, TARGET_LOCK};
use crate::game::overlays::display_game;
use crate::gui::cmd::CMD_STATE;
use crate::gui::hud::{
    display_exp, display_game_special, display_gold, display_military, display_mode,
    display_mouseover, display_rage, display_screen, display_selfspells, display_text,
    gui_rank_name, hd_smart_interact,
};
use crate::gui::layout::{gui_get_modern_drawer_rects, gui_update_top_layout};
use crate::gui::math::{mil_rank, trans_date};
use crate::gui::panels::{
    display_citem, display_container, display_inventory, display_keys, display_look,
    display_scrollbars, display_skill, display_wear,
};
use crate::gui::popups::{display_color, display_teleport, display_tutor};
use crate::net::protocol::{cmd_speed, cmd_text, cmd_use_inv, exp2level, level2exp};
use crate::net::server_effects::find_cn_ceffect;

const DIST: usize = crate::net::server_map::DIST;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;
const MAXCHARS: usize = 2048;

const V_HP: usize = 0;
const V_ENDURANCE: usize = 1;
const V_MANA: usize = 2;

const DOT_MTL: usize = 10;
const DOT_MBR: usize = 11;

const DD_CENTER: i32 = 1;
const DD_LEFT: i32 = 0;
const DD_LARGE: i32 = 0;
const DD_SMALL: i32 = 8;
const DD_FRAME: i32 = 16;

const DDFX_BRIGHT: i32 = 0;
const DDFX_NLIGHT: i32 = 15;

pub struct PerfState {
    unique24: i32,
    lastuni: i32,
    cnt: i32,
    vc_avg: f64,
    ap_avg: f64,
    tp_avg: f64,
    sc_avg: f64,
    tt_avg: f64,
    vm_avg: f64,
    qs_avg: f64,
    bt_avg: f64,
    mis_avg: f64,
    dg_avg: f64,
    ds_avg: f64,
    vi_avg: f64,
    im_avg: f64,
    pub perf_text: [u8; 256],
}

impl PerfState {
    const fn new() -> Self {
        Self {
            unique24: 0,
            lastuni: 0,
            cnt: 1,
            vc_avg: 0.0,
            ap_avg: 0.0,
            tp_avg: 0.0,
            sc_avg: 0.0,
            tt_avg: 0.0,
            vm_avg: 0.0,
            qs_avg: 0.0,
            bt_avg: 0.0,
            mis_avg: 0.0,
            dg_avg: 0.0,
            ds_avg: 0.0,
            vi_avg: 0.0,
            im_avg: 0.0,
            perf_text: [0u8; 256],
        }
    }
}

pub static mut PERF: PerfState = PerfState::new();

pub fn display() {
    unsafe {
        let start = crate::util::ticks_ms();
        let t = (crate::util::unix_time() - NET.socktimeout as i64) as i32;
        if NET.sockstate < 4 && (t > 10 || PLAYER_STATE.originx == 0) {
            dd_rect(0, 0, 800, 600, GUI_COLORS.black);
            display_screen();
            display_text();
            if ((GUI_RT.now / 1000) & 1) != 0 {
                dd_drawtext(
                    400,
                    240,
                    GUI_COLORS.red,
                    DD_CENTER | DD_LARGE,
                    c"not connected".as_ptr(),
                );
            }
            dd_copysprite(60, 400, (600 - 240) / 2, DDFX_NLIGHT, DD_CENTER);
            dd_copysprite(1, INPUT.mousex, INPUT.mousey + 5, DDFX_BRIGHT, DD_CENTER);
            if NET.kicked_out == 0 {
                let mut buf = [0u8; 96];
                let mut w = &mut buf[..95];
                let _ = write!(w, "Trying to establish connection. {t} seconds...");
                let len = 95 - w.len();
                buf[len] = 0;
                dd_drawtext(
                    400,
                    260,
                    GUI_COLORS.text,
                    DD_SMALL | DD_CENTER | DD_FRAME,
                    buf.as_ptr() as *const c_char,
                );
                if t > 15 {
                    dd_drawtext(
                        400,
                        280,
                        GUI_COLORS.text,
                        DD_LARGE | DD_CENTER | DD_FRAME,
                        c"If you have connection problems, please try a different connection in the lower left of the client startup screen.".as_ptr(),
                    );
                    dd_drawtext(
                        400,
                        300,
                        GUI_COLORS.text,
                        DD_LARGE | DD_CENTER | DD_FRAME,
                        c"Additional information can be found at www.astonia.com.".as_ptr(),
                    );
                }
            }
            return;
        }

        dd_push_clip();
        crate::RENDER_CFG.highlight_all = gui_is_alt_down();
        if crate::RENDER_CFG.widescreen != 0 || crate::RENDER_CFG.modern_hud != 0 {
            dd_more_clip(
                -VIEW.x_offset,
                -VIEW.y_offset,
                VIEW.XRES - VIEW.x_offset,
                VIEW.YRES - VIEW.y_offset,
            );
        } else {
            let tl = &(&(*(&raw const GUI_BUFS.dot_vec)))[DOT_MTL];
            let br = &(&(*(&raw const GUI_BUFS.dot_vec)))[DOT_MBR];
            dd_more_clip(tl.x, tl.y, br.x, br.y);
        }
        hd_begin_world_pass(VIEW.x_offset, VIEW.y_offset);
        display_game();
        hd_end_world_pass();
        crate::hd_flush_world_plates();
        dd_pop_clip();

        display_screen();

        // Poll clickable Modern HUD bar actions
        let hud_act = hd_hud_poll_action();
        match hud_act {
            1..=4 => {
                let fk = (*(&raw const GUI_RT.fkeyitem))[(hud_act - 1) as usize];
                if fk != 0 {
                    cmd_use_inv(fk);
                }
            }
            10 => cmd_speed((PLAYER_STATE.pspeed + 1) % 3),
            11 => {
                crate::RENDER_CFG.drawer_mode =
                    if crate::RENDER_CFG.drawer_mode == 1 { 0 } else { 1 }
            }
            12 => {
                crate::RENDER_CFG.drawer_mode =
                    if crate::RENDER_CFG.drawer_mode == 2 { 0 } else { 2 }
            }
            13 => hd_smart_interact(),
            14 => {
                crate::RENDER_CFG.show_overlay =
                    if crate::RENDER_CFG.show_overlay == 0 { 1 } else { 0 }
            }
            15 => crate::RENDER_CFG.chat_focused = 1,
            16 => {
                TARGET_LOCK.kind = 0;
                TARGET_LOCK.cn = 0;
            }
            20 => {
                GUI_PANEL.display_help = if GUI_PANEL.display_help == 0 { 1 } else { 0 };
                if GUI_PANEL.display_help != 0 {
                    GUI_PANEL.display_quest = 0;
                }
            }
            21 => {
                GUI_PANEL.display_quest = if GUI_PANEL.display_quest == 0 { 1 } else { 0 };
                if GUI_PANEL.display_quest != 0 {
                    GUI_PANEL.display_help = 0;
                }
            }
            30 => cmd_text(c"/companion warrior".as_ptr()),
            31 => cmd_text(c"/companion mage".as_ptr()),
            32 => cmd_text(c"/companion aggressive".as_ptr()),
            33 => cmd_text(c"/companion defensive".as_ptr()),
            34 => cmd_text(c"/companion passive".as_ptr()),
            35 => cmd_text(c"/companion dismiss".as_ptr()),
            _ => {}
        }

        // Sync Modern HUD stats, buffs & chat lines
        if crate::RENDER_CFG.modern_hud != 0 {
            let mut hh = 0i32;
            let mut mm = 0i32;
            let cn_self = (*(&raw const WORLD.map))[(MAPDX / 2) + (MAPDY / 2) * MAPDX].cn as usize;
            let plv = if cn_self > 0 && cn_self < MAXCHARS {
                (*(&raw const WORLD.player))[cn_self].level as i32
            } else {
                exp2level(VITALS.experience)
            };
            let clev = exp2level(VITALS.experience);
            let nlev = plv + 1;
            let estep = level2exp(nlev) - VITALS.experience;
            let etot = level2exp(nlev) - level2exp(clev);
            let exp_pct =
                if etot > 0 { 1.0 - estep.clamp(0, etot) as f32 / etot as f32 } else { 0.0 };
            let rnk = mil_rank(VITALS.mil_exp);
            let rname = gui_rank_name(rnk);
            let mut clk_buf = [0u8; 16];
            trans_date(SYNC.realtime, &mut hh, &mut mm);
            let mut cw = &mut clk_buf[..15];
            let _ = write!(cw, "{hh:02}:{mm:02}");
            let clen = 15 - cw.len();
            clk_buf[clen] = 0;

            let (mut bl_pct, mut fr_pct, mut po_pct) = (0.0f32, 0.0f32, 0.0f32);
            let (mut bl_sec, mut fr_sec, mut po_sec) = (0i32, 0i32, 0i32);
            if cn_self > 0 {
                let cef = &*(&raw const WORLD.ceffect);
                for bn in 0..4 {
                    let bnr = find_cn_ceffect(cn_self as i32, bn);
                    if bnr == -1 {
                        continue;
                    }
                    let w = &cef[bnr as usize].words;
                    if w[1] == 9 && w[4] > SYNC.tick {
                        let tps = crate::net::current_tickrate();
                        let dur = (w[4] - w[3]).max(1);
                        bl_sec = (w[4] - SYNC.tick) / tps;
                        bl_pct = (w[4] - SYNC.tick) as f32 / dur as f32;
                    } else if w[1] == 11 && w[4] > SYNC.tick {
                        let tps = crate::net::current_tickrate();
                        let dur = (w[4] - w[3]).max(1);
                        fr_sec = (w[4] - SYNC.tick) / tps;
                        fr_pct = (w[4] - SYNC.tick) as f32 / dur as f32;
                    } else if w[1] == 14 && w[4] > SYNC.tick {
                        let tps = crate::net::current_tickrate();
                        let dur = (w[4] - w[3]).max(1);
                        po_sec = (w[4] - SYNC.tick) / tps;
                        po_pct = (w[4] - SYNC.tick) as f32 / dur as f32;
                    }
                }
            }

            let vals = &*(&raw const WORLD.value);
            let fk = &*(&raw const GUI_RT.fkeyitem);
            hd_update_hud_state(
                VITALS.hp,
                vals[0][V_HP].max(1),
                VITALS.mana,
                vals[0][V_MANA].max(1),
                VITALS.lifeshield,
                vals[0][V_HP].max(1),
                VITALS.endurance,
                vals[0][V_ENDURANCE].max(1),
                VITALS.rage,
                plv,
                exp_pct,
                rname,
                VITALS.gold,
                SYNC.mirror,
                clk_buf.as_ptr() as *const c_char,
                PLAYER_STATE.pspeed,
                bl_pct,
                bl_sec,
                fr_pct,
                fr_sec,
                po_pct,
                po_sec,
                CON.cnt,
                (*(&raw const CON.name)).as_ptr() as *const c_char,
                (*(&raw const CMD_STATE.cmdline)).as_ptr() as *const c_char,
                fk[0],
                fk[1],
                fk[2],
                fk[3],
            );
            let inv = &*(&raw const WORLD.item);
            let fk_spr = |idx: i32| -> i32 {
                if idx > 0 && (idx as usize) < inv.len() {
                    inv[idx as usize]
                } else {
                    0
                }
            };
            crate::hd_set_fkey_sprites([
                fk_spr(fk[0]),
                fk_spr(fk[1]),
                fk_spr(fk[2]),
                fk_spr(fk[3]),
            ]);
            dd_sync_modern_chat();
        }

        display_keys();
        if GUI_PANEL.show_look != 0 {
            display_look();
        }
        if crate::RENDER_CFG.modern_hud == 0 {
            display_wear();
            display_inventory();
            if CON.cnt != 0 {
                display_container();
            } else {
                display_skill();
            }
            display_scrollbars();
            display_text();
            display_gold();
            display_mode();
            display_selfspells();
            display_exp();
            display_military();
            display_rage();
        } else {
            let (mut bx0, mut by0, mut bx1, mut by1) = (0, 0, 0, 0);
            let (mut cx0, mut cy0, mut cx1, mut cy1) = (0, 0, 0, 0);
            let (mut sx0, mut sy0, mut sx1, mut sy1) = (0, 0, 0, 0);
            (*(&raw mut GUI_RT.hitsel))[0] = 0;
            gui_update_top_layout();
            gui_get_modern_drawer_rects(
                &mut bx0, &mut by0, &mut bx1, &mut by1, &mut cx0, &mut cy0, &mut cx1, &mut cy1,
                &mut sx0, &mut sy0, &mut sx1, &mut sy1,
            );

            if (crate::RENDER_CFG.drawer_mode == 1 || CON.cnt > 0)
                && GUI_PANEL.display_help == 0
                && GUI_PANEL.display_quest == 0
            {
                hd_draw_frosted_panel(
                    bx0,
                    by0,
                    bx1,
                    by1,
                    c"Equipment & Bag".as_ptr(),
                    VIEW.x_offset,
                    VIEW.y_offset,
                );
                display_wear();
                display_inventory();
                display_gold();
            }
            if CON.cnt > 0 {
                let cname = &*(&raw const CON.name);
                let name_bytes = CStr::from_ptr(cname.as_ptr() as *const c_char).to_bytes();
                let mut shop_buf = [0u8; 100];
                let title = if name_bytes.is_empty() {
                    c"Container".as_ptr()
                } else if CON.kind == 2 {
                    let mut w = &mut shop_buf[..99];
                    let _ = w.write_all(name_bytes);
                    let _ = w.write_all(b"'s Shop");
                    let written = 99 - w.len();
                    shop_buf[written] = 0;
                    shop_buf.as_ptr() as *const c_char
                } else {
                    cname.as_ptr() as *const c_char
                };
                hd_draw_frosted_panel(cx0, cy0, cx1, cy1, title, VIEW.x_offset, VIEW.y_offset);
                display_container();
            } else if crate::RENDER_CFG.drawer_mode == 2
                && GUI_PANEL.display_help == 0
                && GUI_PANEL.display_quest == 0
            {
                hd_draw_frosted_panel(
                    sx0,
                    sy0,
                    sx1,
                    sy1,
                    c"Character Skills".as_ptr(),
                    VIEW.x_offset,
                    VIEW.y_offset,
                );
                display_skill();
            }
            if (crate::RENDER_CFG.drawer_mode != 0
                && !(crate::RENDER_CFG.drawer_mode == 2
                    && (GUI_PANEL.display_help != 0 || GUI_PANEL.display_quest != 0)))
                || CON.cnt > 0
            {
                display_scrollbars();
            }
            if GUI_PANEL.display_help != 0 || GUI_PANEL.display_quest != 0 {
                // Anchor Help & Quest drawers in the RIGHT zone clear of Companion (top-left) and Chat (bottom-left)
                let [px0, py0, px1, py1] = crate::gui::layout::compute_modern_help_quest_rect(
                    VIEW.XRES,
                    VIEW.YRES,
                    VIEW.x_offset,
                    VIEW.y_offset,
                );
                if GUI_PANEL.display_help != 0 {
                    crate::hd_draw_help_drawer(
                        px0,
                        py0,
                        px1,
                        py1,
                        GUI_PANEL.display_help,
                        VIEW.x_offset,
                        VIEW.y_offset,
                    );
                } else {
                    crate::hd_draw_quest_drawer(
                        px0,
                        py0,
                        px1,
                        py1,
                        GUI_PANEL.display_quest,
                        VIEW.x_offset,
                        VIEW.y_offset,
                    );
                }
            }
        }
        display_teleport();
        display_color();
        display_game_special();
        display_tutor();
        display_citem();

        if crate::RENDER_CFG.modern_hud == 0 {
            let mut buf = [0u8; 64];
            if GUI_CFG.display_vc != 0 {
                let mut w = &mut buf[..63];
                let mv = SYNC.mirror;
                let _ = write!(w, "Mirror {mv}");
                let l = 63 - w.len();
                buf[l] = 0;
                dd_drawtext(
                    650,
                    5 - VIEW.y_offset,
                    0xffff,
                    DD_SMALL | DD_FRAME,
                    buf.as_ptr() as *const c_char,
                );

                let mut w = &mut buf[..63];
                let _ = write!(
                    w,
                    "GUI_CFG.skip={:3.0}%",
                    100.0 * GUI_CFG.skip as f64 / GUI_CFG.tota as f64
                );
                let l = 63 - w.len();
                buf[l] = 0;
                dd_drawtext(
                    650,
                    15 - VIEW.y_offset,
                    0xffff,
                    DD_SMALL | DD_LEFT | DD_FRAME,
                    buf.as_ptr() as *const c_char,
                );

                let mut w = &mut buf[..63];
                let _ = write!(
                    w,
                    "GUI_CFG.idle={:3.0}%",
                    100.0 * GUI_CFG.idle as f64 / GUI_CFG.tota as f64
                );
                let l = 63 - w.len();
                buf[l] = 0;
                dd_drawtext(
                    650,
                    25 - VIEW.y_offset,
                    0xffff,
                    DD_SMALL | DD_LEFT | DD_FRAME,
                    buf.as_ptr() as *const c_char,
                );
            } else {
                let mut w = &mut buf[..63];
                let mv = SYNC.mirror;
                let _ = write!(w, "Mirror {mv}");
                let l = 63 - w.len();
                buf[l] = 0;
                dd_drawtext(
                    650,
                    15 - VIEW.y_offset,
                    0xffff,
                    DD_SMALL | DD_FRAME,
                    buf.as_ptr() as *const c_char,
                );
            }
        }

        let pt = &mut *(&raw mut PERF.perf_text);
        let mut pw = &mut pt[..255];
        let _ = write!(pw, "mem allocator: pure Rust (Vec/Box)");
        let plen = 255 - pw.len();
        pt[plen] = 0;

        let tt_time = crate::util::ticks_ms().wrapping_sub(start) as i32;
        let mis_time = 0i32;

        CACHE_STATS.sc_hit = 0;
        CACHE_STATS.sc_miss = 0;
        CACHE_STATS.sc_maxstep = 0;
        CACHE_STATS.vc_hit = 0;
        CACHE_STATS.vc_miss = 0;
        CACHE_STATS.vc_unique = 0;
        CACHE_STATS.sc_blits = 0;
        DD_STATS.sm_cnt = 0;
        DD_STATS.vc_cnt = 0;
        DD_STATS.sc_cnt = 0;
        DD_STATS.ap_cnt = 0;
        DD_STATS.np_cnt = 0;
        DD_STATS.tp_cnt = 0;
        DD_STATS.vm_cnt = 0;

        if PERF.cnt < 99 {
            let k = (100.0 / PERF.cnt as f64) / 100.0;
            let ik = 1.0 - k;
            PERF.vc_avg = PERF.vc_avg * ik + DD_STATS.vc_time as f64 * k;
            PERF.vm_avg = PERF.vm_avg * ik + DD_STATS.vm_time as f64 * k;
            PERF.sc_avg = PERF.sc_avg * ik + DD_STATS.sc_time as f64 * k;
            PERF.ap_avg = PERF.ap_avg * ik + DD_STATS.ap_time as f64 * k;
            PERF.tp_avg = PERF.tp_avg * ik + DD_STATS.tp_time as f64 * k;
            PERF.tt_avg = PERF.tt_avg * ik + tt_time as f64 * k;
            PERF.qs_avg = PERF.qs_avg * ik + DL_STATS.qs_time as f64 * k;
            PERF.bt_avg = PERF.bt_avg * ik + DD_STATS.bless_time as f64 * k;
            PERF.mis_avg = PERF.mis_avg * ik + mis_time as f64 * k;
            PERF.dg_avg = PERF.dg_avg * ik + DL_STATS.dg_time as f64 * k;
            PERF.ds_avg = PERF.ds_avg * ik + DL_STATS.ds_time as f64 * k;
            PERF.vi_avg = PERF.vi_avg * ik + DD_STATS.vi_time as f64 * k;
            PERF.im_avg = PERF.im_avg * ik + DD_STATS.im_time as f64 * k;
            PERF.cnt += 1;
        } else {
            PERF.vc_avg = PERF.vc_avg * 0.99 + DD_STATS.vc_time as f64 * 0.01;
            PERF.vm_avg = PERF.vm_avg * 0.99 + DD_STATS.vm_time as f64 * 0.01;
            PERF.sc_avg = PERF.sc_avg * 0.99 + DD_STATS.sc_time as f64 * 0.01;
            PERF.ap_avg = PERF.ap_avg * 0.99 + DD_STATS.ap_time as f64 * 0.01;
            PERF.tp_avg = PERF.tp_avg * 0.99 + DD_STATS.tp_time as f64 * 0.01;
            PERF.tt_avg = PERF.tt_avg * 0.99 + tt_time as f64 * 0.01;
            PERF.qs_avg = PERF.qs_avg * 0.99 + DL_STATS.qs_time as f64 * 0.01;
            PERF.bt_avg = PERF.bt_avg * 0.99 + DD_STATS.bless_time as f64 * 0.01;
            PERF.mis_avg = PERF.mis_avg * 0.99 + mis_time as f64 * 0.01;
            PERF.dg_avg = PERF.dg_avg * 0.99 + DL_STATS.dg_time as f64 * 0.01;
            PERF.ds_avg = PERF.ds_avg * 0.99 + DL_STATS.ds_time as f64 * 0.01;
            PERF.vi_avg = PERF.vi_avg * 0.99 + DD_STATS.vi_time as f64 * 0.01;
            PERF.im_avg = PERF.im_avg * 0.99 + DD_STATS.im_time as f64 * 0.01;
        }

        DD_STATS.vm_time = 0;
        DD_STATS.vc_time = 0;
        DD_STATS.sc_time = 0;
        DD_STATS.ap_time = 0;
        DD_STATS.tp_time = 0;
        DL_STATS.qs_time = 0;
        DD_STATS.bless_time = 0;
        DL_STATS.dg_time = 0;
        DL_STATS.ds_time = 0;
        DD_STATS.vi_time = 0;
        DD_STATS.im_time = 0;
        if SYNC.tick / crate::net::current_tickrate()
            != PERF.lastuni / crate::net::current_tickrate()
        {
            PERF.unique24 = CACHE_STATS.vc_unique24;
            CACHE_STATS.vc_unique24 = 0;
            PERF.lastuni = SYNC.tick;
        }
        let _ = PERF.unique24;
        DL_STATS.fsprite_cnt = 0;
        DL_STATS.f2sprite_cnt = 0;
        DL_STATS.gsprite_cnt = 0;
        DL_STATS.g2sprite_cnt = 0;
        DL_STATS.isprite_cnt = 0;
        DL_STATS.csprite_cnt = 0;

        if crate::RENDER_CFG.modern_hud == 0 {
            display_mouseover();
        } else if let Some(tip) = crate::gui::tooltip::poll_active_tooltip() {
            let (ax, ay) = crate::gui::tooltip::forced_hover_anchor().unwrap_or((
                (INPUT.mousex + VIEW.x_offset) as f32,
                (INPUT.mousey + VIEW.y_offset) as f32,
            ));
            crate::hd_draw_item_tooltip(&tip, ax, ay);
        }
    }
}
