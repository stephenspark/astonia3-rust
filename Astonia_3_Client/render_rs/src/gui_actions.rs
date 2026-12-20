//! Command execution dispatcher (`exec_cmd`) and client option setters (`exec_gen`).
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use std::ffi::c_char;

use crate::dd_cache::{dd_exit_cache, dd_init_cache, dd_reset_cache};
use crate::gui_cmd::cmd_add_text;
use crate::gui_panels::CSklTab;
use crate::gui_pick::{cmd_look_skill, set_conoff, set_invoff, set_skloff};
use crate::gui_popups::{clan_offset, cmd_color};
use crate::protocol::{
    cmd_combat, cmd_con, cmd_con_fast, cmd_drop, cmd_drop_gold, cmd_fastsell, cmd_give,
    cmd_junk_item, cmd_kill, cmd_look_char, cmd_look_con, cmd_look_inv, cmd_look_item,
    cmd_look_map, cmd_move, cmd_raise, cmd_some_spell, cmd_speed, cmd_swap, cmd_take,
    cmd_take_gold, cmd_teleport, cmd_use, cmd_use_inv,
};
use crate::questlog::quest_select;
use crate::sv_map::CMap;

const DIST: usize = 36;
const MAPDX: i32 = (DIST as i32) * 2 + 1;
const MAPDY: i32 = (DIST as i32) * 2 + 1;
const MAP_CELLS: usize = (MAPDX as usize) * (MAPDY as usize);

const MAXHELP: i32 = 24;
const MAXQUEST2: i32 = 10;

const CL_FIREBALL: i32 = 11;
const CL_BALL: i32 = 18;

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

extern "C" {
    static map: [CMap; MAP_CELLS];
    static weatab: [i32; 12];
    static skltab: *const CSklTab;
    static fkeyitem: [i32; 4];
    static mut hitsel: [u8; 256];

    static originx: i32;
    static originy: i32;
    static plrmn: i32;
    static mapsel: i32;
    static itmsel: i32;
    static chrsel: i32;
    static invsel: i32;
    static weasel: i32;
    static consel: i32;
    static splsel: i32;
    static sklsel: i32;
    static telsel: i32;
    static colsel: i32;
    static helpsel: i32;
    static questsel: i32;
    static skl_look_sel: i32;
    static mut curspell_l: i32;
    static mut curspell_r: i32;
    static invoff: i32;
    static skloff: i32;
    static conoff: i32;
    static takegold: i32;
    static pspeed: i32;
    static pcombat: i32;

    static mut display_help: i32;
    static mut display_quest: i32;
    static mut quit: i32;
    static mut show_look: i32;

    static mut dd_usealpha: i32;
    static mut dd_gamma: i32;
    static mut dd_lighteffect: i32;
    static mut lightquality: i32;
    static mut gfx_force_png: i32;
    static mut gfx_force_dh: i32;
}

#[no_mangle]
pub extern "C" fn exec_cmd(cmd: i32, a: i32) {
    unsafe {
        let cells = &*(&raw const map);
        let wx = |mn: i32| originx - MAPDX / 2 + mn % MAPDX;
        let wy = |mn: i32| originy - MAPDY / 2 + mn / MAPDX;
        let wt = &*(&raw const weatab);

        match cmd {
            CMD_NONE => {}
            CMD_MAP_MOVE => cmd_move(wx(mapsel), wy(mapsel)),
            CMD_MAP_DROP => cmd_drop(wx(mapsel), wy(mapsel)),

            CMD_ITM_TAKE => cmd_take(wx(itmsel), wy(itmsel)),
            CMD_ITM_USE | CMD_ITM_USE_WITH => cmd_use(wx(itmsel), wy(itmsel)),

            CMD_CHR_ATTACK => cmd_kill(cells[chrsel as usize].cn as i32),
            CMD_CHR_GIVE => cmd_give(cells[chrsel as usize].cn as i32),

            CMD_INV_USE | CMD_INV_USE_WITH => cmd_use_inv(invsel),
            CMD_INV_TAKE | CMD_INV_SWAP | CMD_INV_DROP => cmd_swap(invsel),

            CMD_CON_FASTDROP | CMD_CON_FASTSELL => cmd_fastsell(invsel),

            CMD_WEA_USE | CMD_WEA_USE_WITH => cmd_use_inv(wt[weasel as usize]),
            CMD_WEA_TAKE | CMD_WEA_SWAP | CMD_WEA_DROP => cmd_swap(wt[weasel as usize]),

            CMD_CON_TAKE | CMD_CON_BUY | CMD_CON_SWAP | CMD_CON_DROP | CMD_CON_SELL => {
                cmd_con(consel)
            }
            CMD_CON_FASTTAKE | CMD_CON_FASTBUY => cmd_con_fast(consel),

            CMD_MAP_LOOK => cmd_look_map(wx(mapsel), wy(mapsel)),
            CMD_ITM_LOOK => cmd_look_item(wx(itmsel), wy(itmsel)),
            CMD_CHR_LOOK => cmd_look_char(cells[chrsel as usize].cn as i32),
            CMD_INV_LOOK => cmd_look_inv(invsel),
            CMD_WEA_LOOK => cmd_look_inv(wt[weasel as usize]),
            CMD_CON_LOOK => cmd_look_con(consel),

            CMD_MAP_CAST_L => cmd_some_spell(CL_FIREBALL, wx(mapsel), wy(mapsel), 0),
            CMD_ITM_CAST_L => cmd_some_spell(CL_FIREBALL, wx(itmsel), wy(itmsel), 0),
            CMD_CHR_CAST_L => cmd_some_spell(CL_FIREBALL, 0, 0, cells[chrsel as usize].cn as i32),
            CMD_MAP_CAST_R => cmd_some_spell(CL_BALL, wx(mapsel), wy(mapsel), 0),
            CMD_ITM_CAST_R => cmd_some_spell(CL_BALL, wx(itmsel), wy(itmsel), 0),
            CMD_CHR_CAST_R => cmd_some_spell(CL_BALL, 0, 0, cells[chrsel as usize].cn as i32),

            CMD_SLF_CAST_K => cmd_some_spell(a, 0, 0, cells[plrmn as usize].cn as i32),
            CMD_MAP_CAST_K => cmd_some_spell(a, wx(mapsel), wy(mapsel), 0),
            CMD_CHR_CAST_K => cmd_some_spell(a, 0, 0, cells[chrsel as usize].cn as i32),

            CMD_SPL_SET_L => curspell_l = splsel,
            CMD_SPL_SET_R => curspell_r = splsel,

            CMD_SKL_RAISE => cmd_raise((*skltab.add(sklsel as usize)).v),

            CMD_INV_OFF_UP => set_invoff(0, invoff - 1),
            CMD_INV_OFF_DW => set_invoff(0, invoff + 1),
            CMD_INV_OFF_TR => set_invoff(1, 0),

            CMD_SKL_OFF_UP => set_skloff(0, skloff - 1),
            CMD_SKL_OFF_DW => set_skloff(0, skloff + 1),
            CMD_SKL_OFF_TR => set_skloff(1, 0),

            CMD_CON_OFF_UP => set_conoff(0, conoff - 1),
            CMD_CON_OFF_DW => set_conoff(0, conoff + 1),
            CMD_CON_OFF_TR => set_conoff(1, 0),

            CMD_SAY_HITSEL => cmd_add_text((*(&raw mut hitsel)).as_mut_ptr() as *mut c_char),
            CMD_USE_FKEYITEM => cmd_use_inv((*(&raw const fkeyitem))[a as usize]),

            CMD_DROP_GOLD => cmd_drop_gold(),
            CMD_TAKE_GOLD => cmd_take_gold(takegold),
            CMD_JUNK_ITEM => cmd_junk_item(),

            CMD_SPEED0 => {
                if pspeed != 0 {
                    cmd_speed(0);
                }
            }
            CMD_SPEED1 => {
                if pspeed != 1 {
                    cmd_speed(1);
                }
            }
            CMD_SPEED2 => {
                if pspeed != 2 {
                    cmd_speed(2);
                }
            }
            CMD_COMBAT0 => {
                if pcombat != 0 {
                    cmd_combat(0);
                }
            }
            CMD_COMBAT1 => {
                if pcombat != 1 {
                    cmd_combat(1);
                }
            }
            CMD_COMBAT2 => {
                if pcombat != 2 {
                    cmd_combat(2);
                }
            }

            CMD_TELEPORT => {
                if telsel == 1042 {
                    clan_offset = 16 - clan_offset;
                } else if (64..=100).contains(&telsel) {
                    cmd_teleport(telsel + clan_offset);
                } else {
                    cmd_teleport(telsel);
                }
            }
            CMD_COLOR => cmd_color(colsel),
            CMD_SKL_LOOK => cmd_look_skill(skl_look_sel),

            CMD_HELP_NEXT => {
                if display_help != 0 {
                    display_help += 1;
                    if display_help > MAXHELP {
                        display_help = 1;
                    }
                }
                if display_quest != 0 {
                    display_quest += 1;
                    if display_quest > MAXQUEST2 {
                        display_quest = 1;
                    }
                }
            }
            CMD_HELP_PREV => {
                if display_help != 0 {
                    display_help -= 1;
                    if display_help < 1 {
                        display_help = MAXHELP;
                    }
                }
                if display_quest != 0 {
                    display_quest -= 1;
                    if display_quest < 1 {
                        display_quest = MAXQUEST2;
                    }
                }
            }
            CMD_HELP_CLOSE => {
                display_help = 0;
                display_quest = 0;
            }
            CMD_HELP_MISC => {
                if helpsel > 0 && helpsel <= MAXHELP && display_help != 0 {
                    display_help = helpsel;
                }
                if questsel != -1 {
                    quest_select(questsel);
                }
            }
            CMD_HELP => {
                if display_help != 0 {
                    display_help = 0;
                } else {
                    display_help = 1;
                    display_quest = 0;
                }
            }
            CMD_QUEST => {
                if display_quest != 0 {
                    display_quest = 0;
                } else {
                    display_quest = 1;
                    display_help = 0;
                }
            }
            CMD_EXIT => quit = 1,
            CMD_NOLOOK => show_look = 0,
            _ => {}
        }
    }
}

#[no_mangle]
pub extern "C" fn exec_gen(gen: i32, a: i32, _c: *mut c_char) -> i32 {
    unsafe {
        match gen {
            GEN_SET_ALPHA => {
                if !(1..=32).contains(&a) {
                    return -1;
                }
                dd_usealpha = a;
                dd_reset_cache(1, 1, 1);
                dd_usealpha
            }
            GEN_SET_GAMMA => {
                if !(1..=31).contains(&a) {
                    return -1;
                }
                dd_gamma = a;
                dd_exit_cache();
                dd_init_cache();
                dd_gamma
            }
            GEN_FORCE_PNG => {
                gfx_force_png = a;
                dd_reset_cache(1, 1, 1);
                gfx_force_png
            }
            GEN_SET_LIGHTQUALITY => {
                lightquality = a;
                lightquality
            }
            GEN_SET_LIGHTEFFECT => {
                if !(1..=31).contains(&a) {
                    return -1;
                }
                dd_lighteffect = a;
                dd_exit_cache();
                dd_init_cache();
                dd_lighteffect
            }
            GEN_FORCE_DH => {
                gfx_force_dh = a;
                dd_reset_cache(1, 1, 1);
                gfx_force_dh
            }
            _ => 0,
        }
    }
}
