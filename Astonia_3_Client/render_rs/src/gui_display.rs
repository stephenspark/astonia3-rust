//! Top-level frame display orchestrator (`display()`).
//! Direct ABI-compatible port of `display()` in `Astonia_3_Client/moac/gui.c`.

use std::ffi::{c_char, CStr};
use std::io::Write;

use crate::dd_cache::{sc_blits, sc_hit, sc_maxstep, sc_miss, vc_hit, vc_miss, vc_unique, vc_unique24};
use crate::dd_color::dd_copysprite;
use crate::dd_text::{dd_drawtext, dd_more_clip, dd_pop_clip, dd_push_clip, dd_rect, dd_sync_modern_chat};
use crate::game_dl::{
    csprite_cnt, dg_time, ds_time, f2sprite_cnt, fsprite_cnt, g2sprite_cnt, gsprite_cnt,
    hd_lock_cn, hd_lock_type, isprite_cnt,
};
use crate::game_ui::display_game;
use crate::gui_cmd::cmdline;
use crate::gui_hud::{
    display_exp, display_game_special, display_gold, display_military, display_mode,
    display_mouseover, display_rage, display_screen, display_selfspells, display_text,
    gui_rank_name, hd_smart_interact,
};
use crate::gui_layout::{gui_get_modern_drawer_rects, gui_update_top_layout, CDot};
use crate::gui_math::{mil_rank, trans_date};
use crate::gui_panels::{
    display_citem, display_container, display_inventory, display_keys, display_look,
    display_scrollbars, display_skill, display_wear,
};
use crate::gui_popups::{display_color, display_teleport, display_tutor};
use crate::protocol::{cmd_speed, cmd_use_inv, exp2level, level2exp};
use crate::sv_effects::{find_cn_ceffect, CCeffectSlot, CPlayer};
use crate::sv_map::CMap;

const DIST: usize = 36;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;
const MAP_CELLS: usize = MAPDX * MAPDY;
const MAXCHARS: usize = 2048;
const MAXEF: usize = 64;
const V_MAX: usize = 63;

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

static mut UNIQUE24: i32 = 0;
static mut LASTUNI: i32 = 0;
static mut CNT: i32 = 1;
static mut VC_AVG: f64 = 0.0;
static mut AP_AVG: f64 = 0.0;
static mut TP_AVG: f64 = 0.0;
static mut SC_AVG: f64 = 0.0;
static mut TT_AVG: f64 = 0.0;
static mut VM_AVG: f64 = 0.0;
static mut QS_AVG: f64 = 0.0;
static mut BT_AVG: f64 = 0.0;
static mut MIS_AVG: f64 = 0.0;
static mut DG_AVG: f64 = 0.0;
static mut DS_AVG: f64 = 0.0;
static mut VI_AVG: f64 = 0.0;
static mut IM_AVG: f64 = 0.0;

#[no_mangle]
pub static mut perf_text: [u8; 256] = [0u8; 256];

extern "C" {
    static map: [CMap; MAP_CELLS];
    static player: [CPlayer; MAXCHARS];
    static ceffect: [CCeffectSlot; MAXEF];
    static dot: *const CDot;
    static value: [[i32; V_MAX]; 2];
    static fkeyitem: [i32; 4];
    static con_name: [u8; 80];
    static mut hitsel: [u8; 256];

    static originx: i32;
    static sockstate: i32;
    static socktimeout: i32;
    static kicked_out: i32;
    static realtime: i32;
    static tick: i32;
    static now: u32;
    static mousex: i32;
    static mousey: i32;
    static XRES: i32;
    static YRES: i32;
    static x_offset: i32;
    static y_offset: i32;
    static pspeed: i32;
    static hp: i32;
    static mana: i32;
    static lifeshield: i32;
    static endurance: i32;
    static rage: i32;
    static gold: i32;
    static mirror: i32;
    static experience: i32;
    static mil_exp: i32;
    static con_cnt: i32;
    static show_look: i32;
    static display_vc: i32;
    static mut display_help: i32;
    static mut display_quest: i32;
    static skip: i32;
    static idle: i32;
    static tota: i32;

    static blackcolor: u16;
    static redcolor: u16;
    static textcolor: u16;

    static mut sm_cnt: i32;
    static mut vc_cnt: i32;
    static mut sc_cnt: i32;
    static mut ap_cnt: i32;
    static mut np_cnt: i32;
    static mut tp_cnt: i32;
    static mut vm_cnt: i32;
    static mut vc_time: i32;
    static mut vm_time: i32;
    static mut sc_time: i32;
    static mut ap_time: i32;
    static mut tp_time: i32;
    static mut qs_time: i32;
    static mut bless_time: i32;
    static mut vi_time: i32;
    static mut im_time: i32;

    static memsize: [i32; 25];
    static memused: i32;
    static memptrs: [i32; 25];
    static memptrused: i32;

    fn GetTickCount() -> u32;
    fn _time64(t: *mut i64) -> i64;
    fn gui_is_alt_down() -> i32;
    fn hd_begin_world_pass(x_off: i32, y_off: i32);
    fn hd_end_world_pass();
    fn hd_hud_poll_action() -> i32;
    fn hd_update_hud_state(
        hp: i32,
        max_hp: i32,
        mana: i32,
        max_mana: i32,
        shield: i32,
        max_shield: i32,
        endurance: i32,
        max_endurance: i32,
        rage: i32,
        level: i32,
        exp_pct: f32,
        rank_name: *const c_char,
        gold: i32,
        mirror: i32,
        clock: *const c_char,
        speed: i32,
        bl_pct: f32,
        bl_sec: i32,
        fr_pct: f32,
        fr_sec: i32,
        po_pct: f32,
        po_sec: i32,
        con_cnt: i32,
        con_name: *const c_char,
        cmdline: *const c_char,
        fk0: i32,
        fk1: i32,
        fk2: i32,
        fk3: i32,
    );
    fn hd_draw_frosted_panel(
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        title: *const c_char,
        x_off: i32,
        y_off: i32,
    );
}

#[no_mangle]
pub extern "C" fn display() {
    unsafe {
        let start = GetTickCount();
        let t = (_time64(std::ptr::null_mut()) - socktimeout as i64) as i32;
        if sockstate < 4 && (t > 10 || originx == 0) {
            dd_rect(0, 0, 800, 600, blackcolor);
            display_screen();
            display_text();
            if ((now / 1000) & 1) != 0 {
                dd_drawtext(400, 240, redcolor, DD_CENTER | DD_LARGE, c"not connected".as_ptr());
            }
            dd_copysprite(60, 400, (600 - 240) / 2, DDFX_NLIGHT, DD_CENTER);
            dd_copysprite(1, mousex, mousey + 5, DDFX_BRIGHT, DD_CENTER);
            if kicked_out == 0 {
                let mut buf = [0u8; 96];
                let mut w = &mut buf[..95];
                let _ = write!(w, "Trying to establish connection. {} seconds...", t);
                let len = 95 - w.len();
                buf[len] = 0;
                dd_drawtext(400, 260, textcolor, DD_SMALL | DD_CENTER | DD_FRAME, buf.as_ptr() as *const c_char);
                if t > 15 {
                    dd_drawtext(
                        400,
                        280,
                        textcolor,
                        DD_LARGE | DD_CENTER | DD_FRAME,
                        c"If you have connection problems, please try a different connection in the lower left of the client startup screen.".as_ptr(),
                    );
                    dd_drawtext(
                        400,
                        300,
                        textcolor,
                        DD_LARGE | DD_CENTER | DD_FRAME,
                        c"Additional information can be found at www.astonia.com.".as_ptr(),
                    );
                }
            }
            return;
        }

        dd_push_clip();
        crate::hd_highlight_all = gui_is_alt_down();
        if crate::hd_widescreen != 0 || crate::hd_modern_hud != 0 {
            dd_more_clip(-x_offset, -y_offset, XRES - x_offset, YRES - y_offset);
        } else {
            let tl = &*dot.add(DOT_MTL);
            let br = &*dot.add(DOT_MBR);
            dd_more_clip(tl.x, tl.y, br.x, br.y);
        }
        hd_begin_world_pass(x_offset, y_offset);
        display_game();
        hd_end_world_pass();
        dd_pop_clip();

        display_screen();

        // Poll clickable Modern HUD bar actions
        let hud_act = hd_hud_poll_action();
        match hud_act {
            1..=4 => {
                let fk = (*(&raw const fkeyitem))[(hud_act - 1) as usize];
                if fk != 0 {
                    cmd_use_inv(fk);
                }
            }
            10 => cmd_speed((pspeed + 1) % 3),
            11 => crate::hd_drawer_mode = if crate::hd_drawer_mode == 1 { 0 } else { 1 },
            12 => crate::hd_drawer_mode = if crate::hd_drawer_mode == 2 { 0 } else { 2 },
            13 => hd_smart_interact(),
            14 => crate::hd_show_overlay = if crate::hd_show_overlay == 0 { 1 } else { 0 },
            15 => crate::hd_chat_focused = 1,
            16 => {
                hd_lock_type = 0;
                hd_lock_cn = 0;
            }
            20 => {
                display_help = if display_help == 0 { 1 } else { 0 };
                if display_help != 0 {
                    display_quest = 0;
                }
            }
            21 => {
                display_quest = if display_quest == 0 { 1 } else { 0 };
                if display_quest != 0 {
                    display_help = 0;
                }
            }
            _ => {}
        }

        // Sync Modern HUD stats, buffs & chat lines
        if crate::hd_modern_hud != 0 {
            let mut hh = 0i32;
            let mut mm = 0i32;
            let cn_self = (*(&raw const map))[(MAPDX / 2) + (MAPDY / 2) * MAPDX].cn as usize;
            let plv = if cn_self > 0 && cn_self < MAXCHARS {
                (*(&raw const player))[cn_self].level as i32
            } else {
                exp2level(experience)
            };
            let clev = exp2level(experience);
            let nlev = plv + 1;
            let estep = level2exp(nlev) - experience;
            let etot = level2exp(nlev) - level2exp(clev);
            let exp_pct = if etot > 0 {
                1.0 - estep.clamp(0, etot) as f32 / etot as f32
            } else {
                0.0
            };
            let rnk = mil_rank(mil_exp);
            let rname = gui_rank_name(rnk);
            let mut clk_buf = [0u8; 16];
            trans_date(realtime, &mut hh, &mut mm);
            let mut cw = &mut clk_buf[..15];
            let _ = write!(cw, "{:02}:{:02}", hh, mm);
            let clen = 15 - cw.len();
            clk_buf[clen] = 0;

            let (mut bl_pct, mut fr_pct, mut po_pct) = (0.0f32, 0.0f32, 0.0f32);
            let (mut bl_sec, mut fr_sec, mut po_sec) = (0i32, 0i32, 0i32);
            if cn_self > 0 {
                let cef = &*(&raw const ceffect);
                for bn in 0..4 {
                    let bnr = find_cn_ceffect(cn_self as i32, bn);
                    if bnr == -1 {
                        continue;
                    }
                    let w = &cef[bnr as usize].words;
                    if w[1] == 9 && w[4] > tick {
                        let dur = (w[4] - w[3]).max(1);
                        bl_sec = (w[4] - tick) / 24;
                        bl_pct = (w[4] - tick) as f32 / dur as f32;
                    } else if w[1] == 11 && w[4] > tick {
                        let dur = (w[4] - w[3]).max(1);
                        fr_sec = (w[4] - tick) / 24;
                        fr_pct = (w[4] - tick) as f32 / dur as f32;
                    } else if w[1] == 14 && w[4] > tick {
                        let dur = (w[4] - w[3]).max(1);
                        po_sec = (w[4] - tick) / 24;
                        po_pct = (w[4] - tick) as f32 / dur as f32;
                    }
                }
            }

            let vals = &*(&raw const value);
            let fk = &*(&raw const fkeyitem);
            hd_update_hud_state(
                hp,
                (vals[0][V_HP] as i32).max(1),
                mana,
                (vals[0][V_MANA] as i32).max(1),
                lifeshield,
                (vals[0][V_HP] as i32).max(1),
                endurance,
                (vals[0][V_ENDURANCE] as i32).max(1),
                rage,
                plv,
                exp_pct,
                rname,
                gold,
                mirror,
                clk_buf.as_ptr() as *const c_char,
                pspeed,
                bl_pct,
                bl_sec,
                fr_pct,
                fr_sec,
                po_pct,
                po_sec,
                con_cnt,
                (*(&raw const con_name)).as_ptr() as *const c_char,
                (*(&raw const cmdline)).as_ptr() as *const c_char,
                fk[0],
                fk[1],
                fk[2],
                fk[3],
            );
            dd_sync_modern_chat();
        }

        display_keys();
        if show_look != 0 {
            display_look();
        }
        if crate::hd_modern_hud == 0 {
            display_wear();
            display_inventory();
            if con_cnt != 0 {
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
            (*(&raw mut hitsel))[0] = 0;
            gui_update_top_layout();
            gui_get_modern_drawer_rects(
                &mut bx0, &mut by0, &mut bx1, &mut by1, &mut cx0, &mut cy0, &mut cx1, &mut cy1,
                &mut sx0, &mut sy0, &mut sx1, &mut sy1,
            );

            if crate::hd_drawer_mode == 1 || con_cnt > 0 {
                hd_draw_frosted_panel(bx0, by0, bx1, by1, c"Equipment & Bag".as_ptr(), x_offset, y_offset);
                display_wear();
                display_inventory();
                display_gold();
            }
            if con_cnt > 0 {
                let cname = &*(&raw const con_name);
                let title = if !CStr::from_ptr(cname.as_ptr() as *const c_char).to_bytes().is_empty() {
                    cname.as_ptr() as *const c_char
                } else {
                    c"Container".as_ptr()
                };
                hd_draw_frosted_panel(cx0, cy0, cx1, cy1, title, x_offset, y_offset);
                display_container();
            } else if crate::hd_drawer_mode == 2 {
                hd_draw_frosted_panel(sx0, sy0, sx1, sy1, c"Character Skills".as_ptr(), x_offset, y_offset);
                display_skill();
            }
            if crate::hd_drawer_mode != 0 || con_cnt > 0 {
                display_scrollbars();
            }
        }
        display_teleport();
        display_color();
        display_game_special();
        display_tutor();
        display_citem();

        if crate::hd_modern_hud == 0 {
            let mut buf = [0u8; 64];
            if display_vc != 0 {
                let mut w = &mut buf[..63];
                let _ = write!(w, "Mirror {}", mirror);
                let l = 63 - w.len();
                buf[l] = 0;
                dd_drawtext(650, 5 - y_offset, 0xffff, DD_SMALL | DD_FRAME, buf.as_ptr() as *const c_char);

                let mut w = &mut buf[..63];
                let _ = write!(w, "skip={:3.0}%", 100.0 * skip as f64 / tota as f64);
                let l = 63 - w.len();
                buf[l] = 0;
                dd_drawtext(650, 15 - y_offset, 0xffff, DD_SMALL | DD_LEFT | DD_FRAME, buf.as_ptr() as *const c_char);

                let mut w = &mut buf[..63];
                let _ = write!(w, "idle={:3.0}%", 100.0 * idle as f64 / tota as f64);
                let l = 63 - w.len();
                buf[l] = 0;
                dd_drawtext(650, 25 - y_offset, 0xffff, DD_SMALL | DD_LEFT | DD_FRAME, buf.as_ptr() as *const c_char);
            } else {
                let mut w = &mut buf[..63];
                let _ = write!(w, "Mirror {}", mirror);
                let l = 63 - w.len();
                buf[l] = 0;
                dd_drawtext(650, 15 - y_offset, 0xffff, DD_SMALL | DD_FRAME, buf.as_ptr() as *const c_char);
            }
        }

        let pt = &mut *(&raw mut perf_text);
        let mut pw = &mut pt[..255];
        let _ = write!(
            pw,
            "mem usage={:.2}/{:.2}MB, {:.2}/{:.2}KBlocks",
            memsize[0] as f64 / 1024.0 / 1024.0,
            memused as f64 / 1024.0 / 1024.0,
            memptrs[0] as f64 / 1024.0,
            memptrused as f64 / 1024.0,
        );
        let plen = 255 - pw.len();
        pt[plen] = 0;

        let tt_time = GetTickCount().wrapping_sub(start) as i32;
        let mis_time = 0i32;

        sc_hit = 0;
        sc_miss = 0;
        sc_maxstep = 0;
        vc_hit = 0;
        vc_miss = 0;
        vc_unique = 0;
        sc_blits = 0;
        sm_cnt = 0;
        vc_cnt = 0;
        sc_cnt = 0;
        ap_cnt = 0;
        np_cnt = 0;
        tp_cnt = 0;
        vm_cnt = 0;

        if CNT < 99 {
            let k = (100.0 / CNT as f64) / 100.0;
            let ik = 1.0 - k;
            VC_AVG = VC_AVG * ik + vc_time as f64 * k;
            VM_AVG = VM_AVG * ik + vm_time as f64 * k;
            SC_AVG = SC_AVG * ik + sc_time as f64 * k;
            AP_AVG = AP_AVG * ik + ap_time as f64 * k;
            TP_AVG = TP_AVG * ik + tp_time as f64 * k;
            TT_AVG = TT_AVG * ik + tt_time as f64 * k;
            QS_AVG = QS_AVG * ik + qs_time as f64 * k;
            BT_AVG = BT_AVG * ik + bless_time as f64 * k;
            MIS_AVG = MIS_AVG * ik + mis_time as f64 * k;
            DG_AVG = DG_AVG * ik + dg_time as f64 * k;
            DS_AVG = DS_AVG * ik + ds_time as f64 * k;
            VI_AVG = VI_AVG * ik + vi_time as f64 * k;
            IM_AVG = IM_AVG * ik + im_time as f64 * k;
            CNT += 1;
        } else {
            VC_AVG = VC_AVG * 0.99 + vc_time as f64 * 0.01;
            VM_AVG = VM_AVG * 0.99 + vm_time as f64 * 0.01;
            SC_AVG = SC_AVG * 0.99 + sc_time as f64 * 0.01;
            AP_AVG = AP_AVG * 0.99 + ap_time as f64 * 0.01;
            TP_AVG = TP_AVG * 0.99 + tp_time as f64 * 0.01;
            TT_AVG = TT_AVG * 0.99 + tt_time as f64 * 0.01;
            QS_AVG = QS_AVG * 0.99 + qs_time as f64 * 0.01;
            BT_AVG = BT_AVG * 0.99 + bless_time as f64 * 0.01;
            MIS_AVG = MIS_AVG * 0.99 + mis_time as f64 * 0.01;
            DG_AVG = DG_AVG * 0.99 + dg_time as f64 * 0.01;
            DS_AVG = DS_AVG * 0.99 + ds_time as f64 * 0.01;
            VI_AVG = VI_AVG * 0.99 + vi_time as f64 * 0.01;
            IM_AVG = IM_AVG * 0.99 + im_time as f64 * 0.01;
        }

        vm_time = 0;
        vc_time = 0;
        sc_time = 0;
        ap_time = 0;
        tp_time = 0;
        qs_time = 0;
        bless_time = 0;
        dg_time = 0;
        ds_time = 0;
        vi_time = 0;
        im_time = 0;
        if tick / 24 != LASTUNI / 24 {
            UNIQUE24 = vc_unique24;
            vc_unique24 = 0;
            LASTUNI = tick;
        }
        let _ = UNIQUE24;
        fsprite_cnt = 0;
        f2sprite_cnt = 0;
        gsprite_cnt = 0;
        g2sprite_cnt = 0;
        isprite_cnt = 0;
        csprite_cnt = 0;

        display_mouseover();
    }
}
