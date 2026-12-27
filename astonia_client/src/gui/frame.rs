//! Top-level frame display orchestrator (`display()`).
//! Direct ABI-compatible port of `display()` in `Astonia_3_Client/moac/gui.c`.

use crate::app::APP;
use crate::display::window::{view, with_dd_stats};
use crate::gui::state::{gui_is_alt_down, gui_panel, input, with_gui_panel, GUI_RT};
use crate::net::{player_state, vitals, CON, NET, SYNC, WORLD};
use crate::{
    hd_begin_world_pass, hd_draw_frosted_panel, hd_end_world_pass, hd_hud_poll_action,
    hd_update_hud_state,
};
use std::ffi::{c_char, CStr};
use std::io::Write;

use crate::display::cache::CACHE_STATS;
use crate::display::text::{dd_more_clip, dd_pop_clip, dd_push_clip, dd_sync_modern_chat};
use crate::game::display_list::{DL_STATS, TARGET_LOCK};
use crate::game::overlays::display_game;
use crate::gui::cmd::CMD_STATE;
use crate::gui::hud::{
    display_game_special, display_gold, display_screen, gui_rank_name, hd_smart_interact,
};
use crate::gui::layout::{gui_get_modern_drawer_rects, gui_update_top_layout};
use crate::gui::math::{mil_rank, trans_date};
use crate::gui::panels::{
    display_citem, display_container, display_inventory, display_keys, display_look,
    display_scrollbars, display_skill, display_wear,
};
use crate::gui::popups::{display_color, display_teleport, display_tutor};
use crate::net::protocol::{
    cmd_combat, cmd_some_spell, cmd_speed, cmd_text, cmd_use_inv, exp2level, level2exp, CL_BALL,
    CL_BLESS, CL_FIREBALL, CL_FLASH, CL_FREEZE, CL_HEAL, CL_MAGICSHIELD, CL_PULSE, CL_WARCRY,
};
use crate::net::server_effects::find_cn_ceffect;

const DIST: usize = crate::net::server_map::DIST;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;
const MAXCHARS: usize = 2048;

const V_HP: usize = 0;
const V_ENDURANCE: usize = 1;
const V_MANA: usize = 2;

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

use std::cell::RefCell;

thread_local! {
    pub static PERF: RefCell<PerfState> = const { RefCell::new(PerfState::new()) };
}

pub fn display() {
    unsafe {
        let start = crate::util::ticks_ms();
        let t = (crate::util::unix_time() - NET.with_borrow(|n| n.socktimeout) as i64) as i32;
        let (sockstate, kicked_out, reason_bytes) =
            NET.with_borrow(|n| (n.sockstate, n.kicked_out, n.disconnect_reason));
        if sockstate < 4 && (t > 10 || player_state().originx == 0 || kicked_out != 0) {
            let reason = if kicked_out != 0 {
                let end = reason_bytes.iter().position(|&b| b == 0).unwrap_or(reason_bytes.len());
                String::from_utf8_lossy(&reason_bytes[..end]).into_owned()
            } else {
                format!("Trying to establish connection... ({}s)", t.max(0))
            };
            crate::hd_set_disconnect_overlay(kicked_out != 0, &reason);
            match hd_hud_poll_action() {
                40 => APP.with_borrow_mut(|app| app.return_to_login = 1),
                41 => APP.with_borrow_mut(|app| app.quit = 1),
                42 => {
                    NET.with_borrow_mut(|n| {
                        n.kicked_out = 0;
                        n.sockstate = 0;
                        n.socktime = 0;
                        n.socktimeout = crate::util::unix_time() as i32;
                        n.disconnect_reason.fill(0);
                    });
                }
                _ => {}
            }
            return;
        }
        crate::hd_clear_disconnect_overlay();

        dd_push_clip();
        crate::with_render_cfg(|c| c.highlight_all = gui_is_alt_down());
        dd_more_clip(
            -view().x_offset,
            -view().y_offset,
            view().XRES - view().x_offset,
            view().YRES - view().y_offset,
        );
        hd_begin_world_pass(view().x_offset, view().y_offset);
        display_game();
        hd_end_world_pass();
        crate::hd_flush_world_plates();
        dd_pop_clip();

        display_screen();

        // Poll clickable Modern HUD bar actions
        let hud_act = hd_hud_poll_action();
        match hud_act {
            1..=4 => {
                let fk = GUI_RT.with_borrow(|r| r.fkeyitem[(hud_act - 1) as usize]);
                if fk != 0 {
                    cmd_use_inv(fk);
                }
            }
            10 => cmd_speed((player_state().pspeed + 1) % 3),
            18 => cmd_combat((player_state().pcombat + 1) % 3),
            11 => {
                crate::audio::play_ui_click();
                let mut opened = false;
                crate::with_render_cfg(|c| {
                    c.drawer_mode = if c.drawer_mode == 1 { 0 } else { 1 };
                    opened = c.drawer_mode != 0;
                });
                if opened {
                    with_gui_panel(|p| {
                        p.display_help = 0;
                        p.display_quest = 0;
                    });
                }
            }
            12 => {
                crate::audio::play_ui_click();
                let mut opened = false;
                crate::with_render_cfg(|c| {
                    c.drawer_mode = if c.drawer_mode == 2 { 0 } else { 2 };
                    opened = c.drawer_mode != 0;
                });
                if opened {
                    with_gui_panel(|p| {
                        p.display_help = 0;
                        p.display_quest = 0;
                    });
                }
            }
            13 => hd_smart_interact(),
            14 => {
                crate::audio::play_ui_click();
                crate::with_render_cfg(|c| c.show_overlay = if c.show_overlay == 0 { 1 } else { 0 })
            }
            15 => crate::with_render_cfg(|c| c.chat_focused = 1),
            16 => {
                let mut tl = TARGET_LOCK.get();
                tl.kind = 0;
                tl.cn = 0;
                TARGET_LOCK.set(tl);
            }
            17 => {
                crate::audio::play_ui_click();
                let mut opened = false;
                crate::with_render_cfg(|c| {
                    c.drawer_mode = if c.drawer_mode == 3 { 0 } else { 3 };
                    opened = c.drawer_mode != 0;
                });
                if opened {
                    with_gui_panel(|p| {
                        p.display_help = 0;
                        p.display_quest = 0;
                    });
                }
            }
            20 => {
                crate::audio::play_ui_click();
                let mut opened = false;
                with_gui_panel(|p| {
                    p.display_help = if p.display_help == 0 { 1 } else { 0 };
                    if p.display_help != 0 {
                        p.display_quest = 0;
                        opened = true;
                    }
                });
                if opened {
                    crate::with_render_cfg(|c| c.drawer_mode = 0);
                }
            }
            21 => {
                let mut opened = false;
                with_gui_panel(|p| {
                    p.display_quest = if p.display_quest == 0 { 1 } else { 0 };
                    if p.display_quest != 0 {
                        p.display_help = 0;
                        opened = true;
                    }
                });
                if opened {
                    crate::with_render_cfg(|c| c.drawer_mode = 0);
                }
            }
            30 => cmd_text(c"/companion warrior".as_ptr()),
            31 => cmd_text(c"/companion mage".as_ptr()),
            32 => cmd_text(c"/companion aggressive".as_ptr()),
            33 => cmd_text(c"/companion defensive".as_ptr()),
            34 => cmd_text(c"/companion passive".as_ptr()),
            35 => cmd_text(c"/companion dismiss".as_ptr()),
            36 => cmd_text(c"/companion seyan".as_ptr()),
            37 => cmd_text(c"/sortbag".as_ptr()),
            40 => APP.with_borrow_mut(|app| app.return_to_login = 1),
            41 => APP.with_borrow_mut(|app| app.quit = 1),
            _ => {}
        }
        if let Some((cmd, prefill)) = crate::hd_poll_slash_cmd() {
            if prefill {
                crate::gui::cmd::prefill_chat_cmd(&cmd);
            } else if let Ok(cs) = std::ffi::CString::new(cmd) {
                cmd_text(cs.as_ptr());
            }
        }
        if let Some((op, is_rclick)) = crate::hd_poll_spell_cast() {
            let cur_armed = crate::hd_armed_spell();
            match op {
                CL_FIREBALL => {
                    if is_rclick {
                        // Right-click Fireball slot: cast Fire Ring centered on self
                        crate::hd_set_armed_spell(None);
                        cmd_some_spell(
                            CL_FIREBALL as i32,
                            player_state().originx,
                            player_state().originy,
                            0,
                        );
                    } else if cur_armed == Some(CL_FIREBALL) {
                        crate::hd_set_armed_spell(None);
                    } else {
                        crate::hd_set_armed_spell(Some(CL_FIREBALL));
                    }
                }
                CL_BALL => {
                    if is_rclick {
                        // Right-click Lightning Ball slot: quick-cast at locked target if any
                        let tl = TARGET_LOCK.get();
                        if tl.kind == 1 && tl.cn != 0 {
                            crate::hd_set_armed_spell(None);
                            cmd_some_spell(CL_BALL as i32, 0, 0, tl.cn as i32);
                        } else {
                            crate::hd_set_armed_spell(Some(CL_BALL));
                        }
                    } else if cur_armed == Some(CL_BALL) {
                        crate::hd_set_armed_spell(None);
                    } else {
                        crate::hd_set_armed_spell(Some(CL_BALL));
                    }
                }
                CL_BLESS | CL_HEAL => {
                    if is_rclick || cur_armed == Some(op) {
                        // Right-click or second click on Bless/Heal: immediate self-cast
                        crate::hd_set_armed_spell(None);
                        cmd_some_spell(op as i32, 0, 0, 0);
                    } else {
                        crate::hd_set_armed_spell(Some(op));
                    }
                }
                _ => {
                    crate::hd_set_armed_spell(None);
                    cmd_some_spell(op as i32, 0, 0, 0);
                }
            }
        }

        // Sync Modern HUD stats, buffs & chat lines
        {
            let mut hh = 0i32;
            let mut mm = 0i32;
            let (cn_self, plv) = WORLD.with_borrow(|w| {
                let cn_self = w.map[(MAPDX / 2) + (MAPDY / 2) * MAPDX].cn as usize;
                let plv = if cn_self > 0 && cn_self < MAXCHARS {
                    w.player[cn_self].level as i32
                } else {
                    exp2level(vitals().experience)
                };
                (cn_self, plv)
            });
            let clev = exp2level(vitals().experience);
            let nlev = plv + 1;
            let estep = level2exp(nlev) - vitals().experience;
            let etot = level2exp(nlev) - level2exp(clev);
            let exp_pct =
                if etot > 0 { 1.0 - estep.clamp(0, etot) as f32 / etot as f32 } else { 0.0 };
            let rnk = mil_rank(vitals().mil_exp);
            let rname = gui_rank_name(rnk);
            let mut clk_buf = [0u8; 16];
            trans_date(SYNC.with_borrow(|s| s.realtime), &mut hh, &mut mm);
            let mut cw = &mut clk_buf[..15];
            let _ = write!(cw, "{hh:02}:{mm:02}");
            let clen = 15 - cw.len();
            clk_buf[clen] = 0;

            let (bl_pct, bl_sec, fr_pct, fr_sec, po_pct, po_sec, bu_pct, bu_sec, ps_pct, ps_sec) =
                if cn_self > 0 {
                    let cef = WORLD.with_borrow(|w| w.ceffect);
                    let mut bl_pct = 0.0f32;
                    let mut bl_sec = 0i32;
                    let mut fr_pct = 0.0f32;
                    let mut fr_sec = 0i32;
                    let mut po_pct = 0.0f32;
                    let mut po_sec = 0i32;
                    let mut bu_pct = 0.0f32;
                    let mut bu_sec = 0i32;
                    let mut ps_pct = 0.0f32;
                    let mut ps_sec = 0i32;
                    let tick = SYNC.with_borrow(|s| s.tick);
                    let tps = crate::net::current_tickrate();
                    for bn in 0..8 {
                        let bnr = find_cn_ceffect(cn_self as i32, bn);
                        if bnr == -1 {
                            continue;
                        }
                        let w = &cef[bnr as usize].words;
                        if w[1] == 9 && w[4] > tick {
                            let dur = (w[4] - w[3]).max(1);
                            bl_sec = (w[4] - tick) / tps;
                            bl_pct = (w[4] - tick) as f32 / dur as f32;
                        } else if w[1] == 11 && w[4] > tick {
                            let dur = (w[4] - w[3]).max(1);
                            fr_sec = ((w[4] - tick) / tps).max(1);
                            fr_pct = (w[4] - tick) as f32 / dur as f32;
                        } else if w[1] == 12 {
                            // `cef_burn`: `[nr, 12, cn, start]` (default 5s server burn duration)
                            let est_dur = (5 * tps).max(1);
                            let rem = (w[3] + est_dur - tick).max(tps);
                            bu_sec = (rem / tps).max(1);
                            bu_pct = (rem as f32 / est_dur as f32).clamp(0.15, 1.0);
                        } else if w[1] == 14 && w[4] > tick {
                            let dur = (w[4] - w[3]).max(1);
                            po_sec = (w[4] - tick) / tps;
                            po_pct = (w[4] - tick) as f32 / dur as f32;
                        } else if w[1] == 18 && w[4] > tick {
                            let dur = (w[4] - w[3]).max(1);
                            ps_sec = ((w[4] - tick) / tps).max(1);
                            ps_pct = (w[4] - tick) as f32 / dur as f32;
                        }
                    }
                    (bl_pct, bl_sec, fr_pct, fr_sec, po_pct, po_sec, bu_pct, bu_sec, ps_pct, ps_sec)
                } else {
                    (0.0, 0, 0.0, 0, 0.0, 0, 0.0, 0, 0.0, 0)
                };

            let vals = WORLD.with_borrow(|w| w.value);
            let fk = GUI_RT.with_borrow(|r| r.fkeyitem);
            let (con_cnt, con_name) = CON.with_borrow(|c| (c.cnt, c.name));
            let max_ls = (vals[0][astonia_proto::V_MAGICSHIELD] * 2).max(1);
            hd_update_hud_state(
                vitals().hp,
                vals[0][V_HP].max(1),
                vitals().mana,
                vals[0][V_MANA].max(1),
                vitals().lifeshield,
                max_ls,
                vitals().endurance,
                vals[0][V_ENDURANCE].max(1),
                vitals().rage,
                plv,
                exp_pct,
                rname,
                vitals().gold,
                SYNC.with_borrow(|s| s.mirror),
                clk_buf.as_ptr() as *const c_char,
                player_state().pspeed,
                bl_pct,
                bl_sec,
                fr_pct,
                fr_sec,
                po_pct,
                po_sec,
                bu_pct,
                bu_sec,
                ps_pct,
                ps_sec,
                con_cnt,
                con_name.as_ptr() as *const c_char,
                CMD_STATE.with_borrow(|c| c.cmdline).as_ptr() as *const c_char,
                fk[0],
                fk[1],
                fk[2],
                fk[3],
            );
            let inv = WORLD.with_borrow(|w| w.item);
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

            // Sync clickable Spell & Ability Hotbar for skills this character actually knows
            let mana = vitals().mana;
            let shield_on = vitals().lifeshield > 0;
            struct SpellDef {
                skill: usize,
                opcode: u8,
                key_hint: &'static str,
                short_name: &'static str,
                name: &'static str,
                school: &'static str,
                desc: &'static str,
                icon_idx: usize,
                cost: i32,
                active: bool,
                accent: [f32; 4],
            }
            let spell_defs = [
                SpellDef {
                    skill: 33,
                    opcode: CL_FIREBALL,
                    key_hint: "A1",
                    short_name: "Fire",
                    name: "Fireball",
                    school: "Fire Evocation",
                    desc: "Hurls a blazing orb of fire at your target or tile. Right-click slot to unleash a Fire Ring around yourself.",
                    icon_idx: 3,
                    cost: 3,
                    active: false,
                    accent: [0.98, 0.44, 0.22, 1.0],
                },
                SpellDef {
                    skill: 32,
                    opcode: CL_BALL,
                    key_hint: "A2",
                    short_name: "Bolt",
                    name: "Lightning Ball",
                    school: "Storm Evocation",
                    desc: "Launches a crackling sphere of lightning that arcs into nearby foes. Right-click to cast at your locked target.",
                    icon_idx: 4,
                    cost: 3,
                    active: false,
                    accent: [0.44, 0.78, 1.0, 1.0],
                },
                SpellDef {
                    skill: 32,
                    opcode: CL_FLASH,
                    key_hint: "A3",
                    short_name: "Flash",
                    name: "Lightning Flash",
                    school: "Storm Evocation",
                    desc: "Instantly discharges chain lightning around you, searing hostile creatures within close range.",
                    icon_idx: 5,
                    cost: 3,
                    active: false,
                    accent: [0.54, 0.86, 1.0, 1.0],
                },
                SpellDef {
                    skill: 30,
                    opcode: CL_FREEZE,
                    key_hint: "A4",
                    short_name: "Freeze",
                    name: "Freeze",
                    school: "Frost Conjuration",
                    desc: "Encases surrounding enemies in biting frost, slowing their movement and attacks.",
                    icon_idx: 6,
                    cost: 2,
                    active: fr_sec > 0,
                    accent: [0.46, 0.90, 0.98, 1.0],
                },
                SpellDef {
                    skill: 31,
                    opcode: CL_MAGICSHIELD,
                    key_hint: "A5",
                    short_name: "Shield",
                    name: "Magic Shield",
                    school: "Arcane Abjuration",
                    desc: "Weaves a crystalline ward around yourself that absorbs incoming damage using your Mana.",
                    icon_idx: 2,
                    cost: 1,
                    active: shield_on,
                    accent: [0.68, 0.60, 1.0, 1.0],
                },
                SpellDef {
                    skill: 28,
                    opcode: CL_BLESS,
                    key_hint: "A6",
                    short_name: "Bless",
                    name: "Bless",
                    school: "Sacred Aura",
                    desc: "Invokes divine favor to bolster all combat attributes. Click twice or Right-click to bless yourself.",
                    icon_idx: 0,
                    cost: 2,
                    active: bl_sec > 0,
                    accent: [0.96, 0.78, 0.34, 1.0],
                },
                SpellDef {
                    skill: 29,
                    opcode: CL_HEAL,
                    key_hint: "A7",
                    short_name: "Heal",
                    name: "Heal",
                    school: "Restoration",
                    desc: "Mends wounds with restorative vitality. Click an ally to heal them, or click twice / Right-click for self.",
                    icon_idx: 1,
                    cost: 2,
                    active: false,
                    accent: [0.36, 0.88, 0.54, 1.0],
                },
                SpellDef {
                    skill: 20,
                    opcode: CL_WARCRY,
                    key_hint: "A8",
                    short_name: "Warcry",
                    name: "Warcry",
                    school: "Martial Shout",
                    desc: "Unleashes a thunderous battle cry that staggers and weakens nearby enemies.",
                    icon_idx: 7,
                    cost: 0,
                    active: false,
                    accent: [0.96, 0.34, 0.34, 1.0],
                },
                SpellDef {
                    skill: 11,
                    opcode: CL_PULSE,
                    key_hint: "A9",
                    short_name: "Pulse",
                    name: "Pulse",
                    school: "Arcane Shockwave",
                    desc: "Releases an expanding arcane shockwave that damages surrounding foes.",
                    icon_idx: 8,
                    cost: 4,
                    active: false,
                    accent: [0.78, 0.52, 0.98, 1.0],
                },
            ];
            let spell_slots: Vec<crate::renderer::SpellBarSlot> = spell_defs
                .into_iter()
                .filter(|s| vals[0][s.skill] > 0)
                .map(|s| {
                    let cost_txt =
                        if s.cost > 0 { format!("{} MP", s.cost) } else { "No Mana".into() };
                    crate::renderer::SpellBarSlot {
                        opcode: s.opcode,
                        key_hint: s.key_hint.to_string(),
                        short_name: s.short_name.to_string(),
                        name: s.name.to_string(),
                        school: s.school.to_string(),
                        mana_cost: s.cost,
                        desc: s.desc.to_string(),
                        icon_idx: s.icon_idx,
                        tooltip: format!("{} [{}] - {}", s.name, s.key_hint, cost_txt),
                        can_afford: mana >= s.cost,
                        active: s.active,
                        accent: s.accent,
                    }
                })
                .collect();
            crate::hd_set_spell_bar(spell_slots);
            crate::hd_set_map_and_quests(
                player_state().originx,
                player_state().originy,
                crate::questlog::get_active_quest_tracker(3),
            );
            dd_sync_modern_chat();
        }

        display_keys();
        {
            let (mut bx0, mut by0, mut bx1, mut by1) = (0, 0, 0, 0);
            let (mut cx0, mut cy0, mut cx1, mut cy1) = (0, 0, 0, 0);
            let (mut sx0, mut sy0, mut sx1, mut sy1) = (0, 0, 0, 0);
            GUI_RT.with_borrow_mut(|r| r.hitsel[0] = 0);
            gui_update_top_layout();
            gui_get_modern_drawer_rects(
                &mut bx0, &mut by0, &mut bx1, &mut by1, &mut cx0, &mut cy0, &mut cx1, &mut cy1,
                &mut sx0, &mut sy0, &mut sx1, &mut sy1,
            );

            let (con_cnt, con_kind, con_name) = CON.with_borrow(|c| (c.cnt, c.kind, c.name));
            let help_or_quest = gui_panel().display_help != 0 || gui_panel().display_quest != 0;
            let (bag_visible, con_visible, skl_visible) = crate::gui::pick::active_gui_panels(
                crate::render_cfg().drawer_mode,
                con_cnt > 0,
                help_or_quest,
            );
            if bag_visible {
                hd_draw_frosted_panel(
                    bx0,
                    by0,
                    bx1,
                    by1,
                    c"Equipment & Bag".as_ptr(),
                    view().x_offset,
                    view().y_offset,
                );
                display_wear();
                display_inventory();
                display_gold();
            }
            if con_visible {
                let name_bytes = CStr::from_ptr(con_name.as_ptr() as *const c_char).to_bytes();
                let mut shop_buf = [0u8; 100];
                let title = if name_bytes.is_empty() {
                    c"Container".as_ptr()
                } else if con_kind == 2 {
                    let mut w = &mut shop_buf[..99];
                    let _ = w.write_all(name_bytes);
                    let _ = w.write_all(b"'s Shop");
                    let written = 99 - w.len();
                    shop_buf[written] = 0;
                    shop_buf.as_ptr() as *const c_char
                } else {
                    con_name.as_ptr() as *const c_char
                };
                hd_draw_frosted_panel(cx0, cy0, cx1, cy1, title, view().x_offset, view().y_offset);
                display_container();
            } else if skl_visible {
                hd_draw_frosted_panel(
                    sx0,
                    sy0,
                    sx1,
                    sy1,
                    c"Character Skills".as_ptr(),
                    view().x_offset,
                    view().y_offset,
                );
                display_skill();
            }
            if bag_visible || con_visible || skl_visible {
                display_scrollbars();
            }
            if gui_panel().show_look != 0 {
                display_look();
            }
            if gui_panel().display_help != 0 || gui_panel().display_quest != 0 {
                // Anchor Help & Quest drawers in the RIGHT zone clear of Companion (top-left) and Chat (bottom-left)
                let [px0, py0, px1, py1] = crate::gui::layout::compute_modern_help_quest_rect(
                    view().XRES,
                    view().YRES,
                    view().x_offset,
                    view().y_offset,
                );
                if gui_panel().display_help != 0 {
                    crate::hd_draw_help_drawer(
                        px0,
                        py0,
                        px1,
                        py1,
                        gui_panel().display_help,
                        view().x_offset,
                        view().y_offset,
                    );
                } else {
                    crate::hd_draw_quest_drawer(
                        px0,
                        py0,
                        px1,
                        py1,
                        gui_panel().display_quest,
                        view().x_offset,
                        view().y_offset,
                    );
                }
            }
        }
        display_teleport();
        display_color();
        display_game_special();
        display_tutor();
        display_citem();

        PERF.with_borrow_mut(|perf| {
            let pt = &mut perf.perf_text;
            let mut pw = &mut pt[..255];
            let _ = write!(pw, "mem allocator: pure Rust (Vec/Box)");
            let plen = 255 - pw.len();
            pt[plen] = 0;

            let tt_time = crate::util::ticks_ms().wrapping_sub(start) as i32;
            let mis_time = 0i32;

            let mut cs = CACHE_STATS.get();
            cs.sc_hit = 0;
            cs.sc_miss = 0;
            cs.sc_maxstep = 0;
            cs.vc_hit = 0;
            cs.vc_miss = 0;
            cs.vc_unique = 0;
            cs.sc_blits = 0;
            CACHE_STATS.set(cs);
            with_dd_stats(|dds| {
                dds.sm_cnt = 0;
                dds.vc_cnt = 0;
                dds.sc_cnt = 0;
                dds.ap_cnt = 0;
                dds.np_cnt = 0;
                dds.tp_cnt = 0;
                dds.vm_cnt = 0;

                let mut dls = DL_STATS.get();
                if perf.cnt < 99 {
                    let k = (100.0 / perf.cnt as f64) / 100.0;
                    let ik = 1.0 - k;
                    perf.vc_avg = perf.vc_avg * ik + dds.vc_time as f64 * k;
                    perf.vm_avg = perf.vm_avg * ik + dds.vm_time as f64 * k;
                    perf.sc_avg = perf.sc_avg * ik + dds.sc_time as f64 * k;
                    perf.ap_avg = perf.ap_avg * ik + dds.ap_time as f64 * k;
                    perf.tp_avg = perf.tp_avg * ik + dds.tp_time as f64 * k;
                    perf.tt_avg = perf.tt_avg * ik + tt_time as f64 * k;
                    perf.qs_avg = perf.qs_avg * ik + dls.qs_time as f64 * k;
                    perf.bt_avg = perf.bt_avg * ik + dds.bless_time as f64 * k;
                    perf.mis_avg = perf.mis_avg * ik + mis_time as f64 * k;
                    perf.dg_avg = perf.dg_avg * ik + dls.dg_time as f64 * k;
                    perf.ds_avg = perf.ds_avg * ik + dls.ds_time as f64 * k;
                    perf.vi_avg = perf.vi_avg * ik + dds.vi_time as f64 * k;
                    perf.im_avg = perf.im_avg * ik + dds.im_time as f64 * k;
                    perf.cnt += 1;
                } else {
                    perf.vc_avg = perf.vc_avg * 0.99 + dds.vc_time as f64 * 0.01;
                    perf.vm_avg = perf.vm_avg * 0.99 + dds.vm_time as f64 * 0.01;
                    perf.sc_avg = perf.sc_avg * 0.99 + dds.sc_time as f64 * 0.01;
                    perf.ap_avg = perf.ap_avg * 0.99 + dds.ap_time as f64 * 0.01;
                    perf.tp_avg = perf.tp_avg * 0.99 + dds.tp_time as f64 * 0.01;
                    perf.tt_avg = perf.tt_avg * 0.99 + tt_time as f64 * 0.01;
                    perf.qs_avg = perf.qs_avg * 0.99 + dls.qs_time as f64 * 0.01;
                    perf.bt_avg = perf.bt_avg * 0.99 + dds.bless_time as f64 * 0.01;
                    perf.mis_avg = perf.mis_avg * 0.99 + mis_time as f64 * 0.01;
                    perf.dg_avg = perf.dg_avg * 0.99 + dls.dg_time as f64 * 0.01;
                    perf.ds_avg = perf.ds_avg * 0.99 + dls.ds_time as f64 * 0.01;
                    perf.vi_avg = perf.vi_avg * 0.99 + dds.vi_time as f64 * 0.01;
                    perf.im_avg = perf.im_avg * 0.99 + dds.im_time as f64 * 0.01;
                }

                dds.vm_time = 0;
                dds.vc_time = 0;
                dds.sc_time = 0;
                dds.ap_time = 0;
                dds.tp_time = 0;
                dls.qs_time = 0;
                dds.bless_time = 0;
                dls.dg_time = 0;
                dls.ds_time = 0;
                dds.vi_time = 0;
                dds.im_time = 0;
                DL_STATS.set(dls);
            });
            if SYNC.with_borrow(|s| s.tick) / crate::net::current_tickrate()
                != perf.lastuni / crate::net::current_tickrate()
            {
                let mut cs = CACHE_STATS.get();
                perf.unique24 = cs.vc_unique24;
                cs.vc_unique24 = 0;
                CACHE_STATS.set(cs);
                perf.lastuni = SYNC.with_borrow(|s| s.tick);
            }
            let _ = perf.unique24;
        });
        let mut dls = DL_STATS.get();
        dls.fsprite_cnt = 0;
        dls.f2sprite_cnt = 0;
        dls.gsprite_cnt = 0;
        dls.g2sprite_cnt = 0;
        dls.isprite_cnt = 0;
        dls.csprite_cnt = 0;
        DL_STATS.set(dls);

        if let Some(tip) = crate::gui::tooltip::poll_active_tooltip() {
            let (ax, ay) = crate::gui::tooltip::forced_hover_anchor().unwrap_or((
                (input().mousex + view().x_offset) as f32,
                (input().mousey + view().y_offset) as f32,
            ));
            crate::hd_draw_item_tooltip(&tip, ax, ay);
        }
    }
}
