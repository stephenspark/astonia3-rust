//! Command execution dispatcher (`exec_cmd`) and client option setters (`exec_gen`).
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use crate::app::APP;
use crate::display::window::with_dd_cfg;
use crate::gui::state::{
    GUI_BUFS, GUI_RT, gui_cfg, gui_panel, sel, weatab, with_gui_cfg, with_gui_panel,
};
use crate::net::{WORLD, player_state};
use crate::sprite_loader::GFX_CFG;
use std::ffi::c_char;

use crate::display::cache::{dd_exit_cache, dd_init_cache, dd_reset_cache};
use crate::gui::cmd::cmd_add_text;
use crate::gui::pick::{cmd_look_skill, set_conoff, set_invoff, set_skloff};
use crate::gui::popups::{POPUP_STATE, cmd_color};
use crate::net::protocol::{
    cmd_combat, cmd_con, cmd_con_fast, cmd_drop, cmd_drop_gold, cmd_fastsell, cmd_give,
    cmd_junk_item, cmd_kill, cmd_look_char, cmd_look_con, cmd_look_inv, cmd_look_item,
    cmd_look_map, cmd_move, cmd_raise, cmd_some_spell, cmd_speed, cmd_swap, cmd_take,
    cmd_take_gold, cmd_teleport, cmd_use, cmd_use_inv,
};
use crate::questlog::quest_select;
use astonia_proto::{CL_BALL, CL_FIREBALL, MAPDX, MAPDY};

const MAXHELP: i32 = 24;

const CMD_NONE: i32 = 0;
const CMD_MAP_MOVE: i32 = 1;
const CMD_MAP_DROP: i32 = 2;
const CMD_ITM_TAKE: i32 = 3;
const CMD_ITM_USE: i32 = 4;
const CMD_ITM_USE_WITH: i32 = 5;
const CMD_CHR_ATTACK: i32 = 6;
const CMD_CHR_GIVE: i32 = 7;
const CMD_INV_USE: i32 = 8;
const CMD_INV_USE_WITH: i32 = 9;
const CMD_INV_TAKE: i32 = 10;
const CMD_INV_SWAP: i32 = 11;
const CMD_INV_DROP: i32 = 12;
const CMD_WEA_USE: i32 = 13;
const CMD_WEA_USE_WITH: i32 = 14;
const CMD_WEA_TAKE: i32 = 15;
const CMD_WEA_SWAP: i32 = 16;
const CMD_WEA_DROP: i32 = 17;
const CMD_CON_TAKE: i32 = 18;
const CMD_CON_BUY: i32 = 19;
const CMD_CON_SWAP: i32 = 20;
const CMD_CON_DROP: i32 = 21;
const CMD_CON_SELL: i32 = 22;
const CMD_MAP_LOOK: i32 = 23;
const CMD_ITM_LOOK: i32 = 24;
const CMD_CHR_LOOK: i32 = 25;
const CMD_INV_LOOK: i32 = 26;
const CMD_WEA_LOOK: i32 = 27;
const CMD_CON_LOOK: i32 = 28;
const CMD_MAP_CAST_L: i32 = 29;
const CMD_ITM_CAST_L: i32 = 30;
const CMD_CHR_CAST_L: i32 = 31;
const CMD_MAP_CAST_R: i32 = 32;
const CMD_ITM_CAST_R: i32 = 33;
const CMD_CHR_CAST_R: i32 = 34;
const CMD_MAP_CAST_K: i32 = 35;
const CMD_CHR_CAST_K: i32 = 36;
const CMD_SLF_CAST_K: i32 = 37;
const CMD_SPL_SET_L: i32 = 38;
const CMD_SPL_SET_R: i32 = 39;
const CMD_SKL_RAISE: i32 = 40;
const CMD_INV_OFF_UP: i32 = 41;
const CMD_INV_OFF_DW: i32 = 42;
const CMD_INV_OFF_TR: i32 = 43;
const CMD_SKL_OFF_UP: i32 = 44;
const CMD_SKL_OFF_DW: i32 = 45;
const CMD_SKL_OFF_TR: i32 = 46;
const CMD_CON_OFF_UP: i32 = 47;
const CMD_CON_OFF_DW: i32 = 48;
const CMD_CON_OFF_TR: i32 = 49;
const CMD_USE_FKEYITEM: i32 = 50;
const CMD_SAY_HITSEL: i32 = 51;
const CMD_DROP_GOLD: i32 = 52;
const CMD_TAKE_GOLD: i32 = 53;
const CMD_JUNK_ITEM: i32 = 54;
const CMD_SPEED0: i32 = 55;
const CMD_SPEED1: i32 = 56;
const CMD_SPEED2: i32 = 57;
const CMD_COMBAT0: i32 = 58;
const CMD_COMBAT1: i32 = 59;
const CMD_COMBAT2: i32 = 60;
const CMD_CON_FASTTAKE: i32 = 61;
const CMD_CON_FASTBUY: i32 = 62;
const CMD_CON_FASTSELL: i32 = 63;
const CMD_TELEPORT: i32 = 64;
const CMD_CON_FASTDROP: i32 = 65;
const CMD_HELP_NEXT: i32 = 66;
const CMD_HELP_PREV: i32 = 67;
const CMD_HELP_MISC: i32 = 68;
const CMD_HELP_CLOSE: i32 = 69;
const CMD_EXIT: i32 = 70;
const CMD_HELP: i32 = 71;
const CMD_NOLOOK: i32 = 72;
const CMD_COLOR: i32 = 73;
const CMD_SKL_LOOK: i32 = 74;
const CMD_QUEST: i32 = 75;

const GEN_SET_ALPHA: i32 = 1;
const GEN_SET_GAMMA: i32 = 2;
const GEN_FORCE_PNG: i32 = 3;
const GEN_SET_LIGHTQUALITY: i32 = 4;
const GEN_SET_LIGHTEFFECT: i32 = 5;
const GEN_FORCE_DH: i32 = 6;
const JUNK_CONFIRM_MS: u32 = 3000;

thread_local! {
    static JUNK_ARM: std::cell::Cell<(u32, u32)> = const { std::cell::Cell::new((0, 0)) };
}

/// Returns `true` when the held `csprite` is currently armed for second-click junk confirmation.
pub fn is_junk_armed(csprite: u32, now_ms: u32) -> bool {
    if csprite == 0 {
        return false;
    }
    let (armed_spr, until_ms) = JUNK_ARM.get();
    armed_spr == csprite && until_ms != 0 && now_ms.wrapping_sub(until_ms) > 0x8000_0000
}

/// Clear any pending two-step junk confirmation.
pub fn disarm_junk() {
    JUNK_ARM.set((0, 0));
}

/// Advance the two-step Junk button confirmation state machine.
/// Returns `true` only on the second click within `JUNK_CONFIRM_MS` for the same held item.
pub fn junk_confirm_step(csprite: u32, now_ms: u32) -> bool {
    if csprite == 0 {
        disarm_junk();
        return false;
    }
    if is_junk_armed(csprite, now_ms) {
        disarm_junk();
        true
    } else {
        JUNK_ARM.set((csprite, now_ms.wrapping_add(JUNK_CONFIRM_MS)));
        false
    }
}

pub fn exec_cmd(cmd: i32, a: i32) {
    if cmd != CMD_NONE && cmd != CMD_JUNK_ITEM {
        disarm_junk();
    }
    let cells_cn = |idx: i32| WORLD.with_borrow(|w| w.map[idx as usize].cn as i32);
    let wx = |mn: i32| player_state().originx - MAPDX as i32 / 2 + mn % MAPDX as i32;
    let wy = |mn: i32| player_state().originy - MAPDY as i32 / 2 + mn / MAPDX as i32;
    let wt = &weatab;

    match cmd {
        CMD_NONE => {}
        CMD_MAP_MOVE => cmd_move(wx(sel().mapsel), wy(sel().mapsel)),
        CMD_MAP_DROP => cmd_drop(wx(sel().mapsel), wy(sel().mapsel)),

        CMD_ITM_TAKE => cmd_take(wx(sel().itmsel), wy(sel().itmsel)),
        CMD_ITM_USE | CMD_ITM_USE_WITH => cmd_use(wx(sel().itmsel), wy(sel().itmsel)),

        CMD_CHR_ATTACK => cmd_kill(cells_cn(sel().chrsel)),
        CMD_CHR_GIVE => cmd_give(cells_cn(sel().chrsel)),

        CMD_INV_USE | CMD_INV_USE_WITH => cmd_use_inv(sel().invsel),
        CMD_INV_TAKE | CMD_INV_SWAP | CMD_INV_DROP => cmd_swap(sel().invsel),

        CMD_CON_FASTDROP | CMD_CON_FASTSELL => cmd_fastsell(sel().invsel),

        CMD_WEA_USE | CMD_WEA_USE_WITH => cmd_use_inv(wt[sel().weasel as usize]),
        CMD_WEA_TAKE | CMD_WEA_SWAP | CMD_WEA_DROP => cmd_swap(wt[sel().weasel as usize]),

        CMD_CON_TAKE | CMD_CON_BUY | CMD_CON_SWAP | CMD_CON_DROP | CMD_CON_SELL => {
            cmd_con(sel().consel)
        }
        CMD_CON_FASTTAKE | CMD_CON_FASTBUY => cmd_con_fast(sel().consel),

        CMD_MAP_LOOK => cmd_look_map(wx(sel().mapsel), wy(sel().mapsel)),
        CMD_ITM_LOOK => cmd_look_item(wx(sel().itmsel), wy(sel().itmsel)),
        CMD_CHR_LOOK => cmd_look_char(cells_cn(sel().chrsel)),
        CMD_INV_LOOK => {
            let slot = sel().invsel;
            if slot >= 0
                && !crate::gui::tooltip::mark_manual_look_for(crate::gui::tooltip::ItemTipKey::Inv(
                    slot as usize,
                ))
            {
                cmd_look_inv(slot);
            }
        }
        CMD_WEA_LOOK => {
            let slot = wt[sel().weasel as usize];
            if slot >= 0
                && !crate::gui::tooltip::mark_manual_look_for(crate::gui::tooltip::ItemTipKey::Inv(
                    slot as usize,
                ))
            {
                cmd_look_inv(slot);
            }
        }
        CMD_CON_LOOK => {
            let slot = sel().consel;
            if slot >= 0
                && !crate::gui::tooltip::mark_manual_look_for(crate::gui::tooltip::ItemTipKey::Con(
                    slot as usize,
                ))
            {
                cmd_look_con(slot);
            }
        }

        CMD_MAP_CAST_L => cmd_some_spell(CL_FIREBALL as i32, wx(sel().mapsel), wy(sel().mapsel), 0),
        CMD_ITM_CAST_L => cmd_some_spell(CL_FIREBALL as i32, wx(sel().itmsel), wy(sel().itmsel), 0),
        CMD_CHR_CAST_L => cmd_some_spell(CL_FIREBALL as i32, 0, 0, cells_cn(sel().chrsel)),
        CMD_MAP_CAST_R => cmd_some_spell(CL_BALL as i32, wx(sel().mapsel), wy(sel().mapsel), 0),
        CMD_ITM_CAST_R => cmd_some_spell(CL_BALL as i32, wx(sel().itmsel), wy(sel().itmsel), 0),
        CMD_CHR_CAST_R => cmd_some_spell(CL_BALL as i32, 0, 0, cells_cn(sel().chrsel)),

        CMD_SLF_CAST_K => cmd_some_spell(a, 0, 0, cells_cn(sel().plrmn)),
        CMD_MAP_CAST_K => cmd_some_spell(a, wx(sel().mapsel), wy(sel().mapsel), 0),
        CMD_CHR_CAST_K => cmd_some_spell(a, 0, 0, cells_cn(sel().chrsel)),

        CMD_SPL_SET_L => with_gui_panel(|p| p.curspell_l = sel().splsel),
        CMD_SPL_SET_R => with_gui_panel(|p| p.curspell_r = sel().splsel),

        CMD_SKL_RAISE => {
            let sk = sel().sklsel as usize;
            let v = GUI_BUFS.with_borrow(|b| b.skltab_vec[sk].v);
            cmd_raise(v);
        }

        CMD_INV_OFF_UP => set_invoff(0, gui_panel().invoff - 1),
        CMD_INV_OFF_DW => set_invoff(0, gui_panel().invoff + 1),
        CMD_INV_OFF_TR => set_invoff(1, 0),

        CMD_SKL_OFF_UP => set_skloff(0, gui_panel().skloff - 1),
        CMD_SKL_OFF_DW => set_skloff(0, gui_panel().skloff + 1),
        CMD_SKL_OFF_TR => set_skloff(1, 0),

        CMD_CON_OFF_UP => set_conoff(0, gui_panel().conoff - 1),
        CMD_CON_OFF_DW => set_conoff(0, gui_panel().conoff + 1),
        CMD_CON_OFF_TR => set_conoff(1, 0),

        CMD_SAY_HITSEL => {
            let mut hs = GUI_RT.with_borrow(|r| r.hitsel);
            cmd_add_text(hs.as_mut_ptr() as *mut c_char);
        }
        CMD_USE_FKEYITEM => {
            let fk = GUI_RT.with_borrow(|r| r.fkeyitem[a as usize]);
            cmd_use_inv(fk);
        }

        CMD_DROP_GOLD => cmd_drop_gold(),
        CMD_TAKE_GOLD => {
            let amt = sel().takegold;
            if amt > 0 {
                cmd_take_gold(amt);
            }
        }
        CMD_JUNK_ITEM => {
            let cs = player_state().csprite;
            let now = crate::util::ticks_ms();
            if junk_confirm_step(cs, now) {
                cmd_junk_item();
            } else if cs != 0 {
                crate::log_addline!(
                    "Click Junk again within 3s to permanently destroy the held item."
                );
                unsafe {
                    crate::hd_spawn_popup(
                        c"Click Junk again to destroy".as_ptr(),
                        255,
                        155,
                        95,
                        400 + crate::render_cfg().widescreen_dx / 2,
                        188 + crate::render_cfg().widescreen_dy / 2,
                    );
                }
            }
        }

        CMD_SPEED0 => {
            if player_state().pspeed != 0 {
                cmd_speed(0);
            }
        }
        CMD_SPEED1 => {
            if player_state().pspeed != 1 {
                cmd_speed(1);
            }
        }
        CMD_SPEED2 => {
            if player_state().pspeed != 2 {
                cmd_speed(2);
            }
        }
        CMD_COMBAT0 => {
            if player_state().pcombat != 0 {
                cmd_combat(0);
            }
        }
        CMD_COMBAT1 => {
            if player_state().pcombat != 1 {
                cmd_combat(1);
            }
        }
        CMD_COMBAT2 => {
            if player_state().pcombat != 2 {
                cmd_combat(2);
            }
        }

        CMD_TELEPORT => match sel().telsel {
            1099 => POPUP_STATE.with_borrow_mut(|p| p.teleporter = 0),
            1098 => {}
            1042 => POPUP_STATE.with_borrow_mut(|p| p.clan_offset = 16 - p.clan_offset),
            64..=100 => {
                let off = POPUP_STATE.with_borrow(|p| p.clan_offset);
                POPUP_STATE.with_borrow_mut(|p| p.teleporter = 0);
                cmd_teleport(sel().telsel + off);
            }
            ts => {
                POPUP_STATE.with_borrow_mut(|p| p.teleporter = 0);
                cmd_teleport(ts);
            }
        },
        CMD_COLOR => cmd_color(sel().colsel),
        CMD_SKL_LOOK => cmd_look_skill(sel().skl_look_sel),

        CMD_HELP_NEXT => {
            let max_q = crate::questlog::get_quest_page_snapshot(
                1,
                crate::gui::layout::MODERN_QUEST_CARDS_PER_PAGE,
            )
            .total_pages
            .clamp(1, 9);
            with_gui_panel(|p| {
                if p.display_help != 0 {
                    p.display_help += 1;
                    if p.display_help > MAXHELP {
                        p.display_help = 1;
                    }
                }
                if (1..10).contains(&p.display_quest) {
                    p.display_quest += 1;
                    if p.display_quest > max_q {
                        p.display_quest = 1;
                    }
                }
            });
        }
        CMD_HELP_PREV => {
            let max_q = crate::questlog::get_quest_page_snapshot(
                1,
                crate::gui::layout::MODERN_QUEST_CARDS_PER_PAGE,
            )
            .total_pages
            .clamp(1, 9);
            with_gui_panel(|p| {
                if p.display_help != 0 {
                    p.display_help -= 1;
                    if p.display_help < 1 {
                        p.display_help = MAXHELP;
                    }
                }
                if (1..10).contains(&p.display_quest) {
                    p.display_quest -= 1;
                    if p.display_quest < 1 {
                        p.display_quest = max_q;
                    }
                }
            });
        }
        CMD_HELP_CLOSE => with_gui_panel(|p| {
            p.display_help = 0;
            p.display_quest = 0;
        }),
        CMD_HELP_MISC => {
            let s = sel();
            if s.helpsel == -99 {
                crate::gui::popups::POPUP_STATE.with_borrow_mut(|pop| pop.show_tutor = 0);
            }
            if s.helpsel > 0 && s.helpsel <= MAXHELP && gui_panel().display_help != 0 {
                with_gui_panel(|p| p.display_help = s.helpsel);
            }
            if s.questsel == -2 {
                with_gui_panel(|p| p.display_quest = 1);
            } else if s.questsel == -3 {
                with_gui_panel(|p| p.display_quest = 10);
            } else if s.questsel != -1 {
                quest_select(s.questsel);
            }
        }
        CMD_HELP => with_gui_panel(|p| {
            if p.display_help != 0 {
                p.display_help = 0;
            } else {
                p.display_help = 1;
                p.display_quest = 0;
            }
        }),
        CMD_QUEST => with_gui_panel(|p| {
            if p.display_quest != 0 {
                p.display_quest = 0;
            } else {
                p.display_quest = 1;
                p.display_help = 0;
            }
        }),
        CMD_EXIT => APP.with_borrow_mut(|app| app.quit = 1),
        CMD_NOLOOK => with_gui_panel(|p| p.show_look = 0),
        _ => {}
    }
}

pub fn exec_gen(cmd: i32, a: i32, _c: *mut c_char) -> i32 {
    match cmd {
        GEN_SET_ALPHA => {
            if !(1..=32).contains(&a) {
                return -1;
            }
            with_dd_cfg(|c| c.usealpha = a);
            dd_reset_cache(1, 1, 1);
            a
        }
        GEN_SET_GAMMA => {
            if !(1..=31).contains(&a) {
                return -1;
            }
            with_dd_cfg(|c| c.gamma = a);
            dd_exit_cache();
            dd_init_cache();
            a
        }
        GEN_FORCE_PNG => {
            let mut g = GFX_CFG.get();
            g.force_png = a;
            GFX_CFG.set(g);
            dd_reset_cache(1, 1, 1);
            a
        }
        GEN_SET_LIGHTQUALITY => {
            with_gui_cfg(|c| c.lightquality = a);
            gui_cfg().lightquality
        }
        GEN_SET_LIGHTEFFECT => {
            if !(1..=31).contains(&a) {
                return -1;
            }
            with_dd_cfg(|c| c.lighteffect = a);
            dd_exit_cache();
            dd_init_cache();
            a
        }
        GEN_FORCE_DH => {
            let mut g = GFX_CFG.get();
            g.force_dh = a;
            GFX_CFG.set(g);
            dd_reset_cache(1, 1, 1);
            a
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junk_two_step_confirmation_arms_confirms_expires_and_disarms() {
        disarm_junk();
        // Empty cursor never arms or confirms
        assert!(!junk_confirm_step(0, 1000));
        assert!(!is_junk_armed(0, 1000));

        // First click arms for 3000ms without deleting
        assert!(!junk_confirm_step(5012, 1000));
        assert!(is_junk_armed(5012, 2500));
        assert!(!is_junk_armed(9999, 2500));

        // Expired after 3000ms -> re-arms instead of deleting
        assert!(!is_junk_armed(5012, 4500));
        assert!(!junk_confirm_step(5012, 4500));
        assert!(is_junk_armed(5012, 5000));

        // Second click within 3000ms confirms and disarms
        assert!(junk_confirm_step(5012, 6000));
        assert!(!is_junk_armed(5012, 6000));

        // Explicit disarm cancels pending confirmation
        assert!(!junk_confirm_step(5012, 7000));
        disarm_junk();
        assert!(!is_junk_armed(5012, 7100));
    }
}
