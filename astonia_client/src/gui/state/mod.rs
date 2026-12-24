//! Remaining GUI globals, cursor management, input state, clipboard paste, and keyboard dispatch.
//! Direct ABI-compatible port of lines 49-1009 of `Astonia_3_Client/moac/gui.c`.

mod key_states;
mod keyboard;
pub use key_states::*;
pub use keyboard::*;

use crate::app::APP;
use crate::game::display_list::TARGET_LOCK;
use crate::game::map::set_map_values;
use crate::net::protocol::{cmd_speed, cmd_stop};
use crate::platform;
use crate::sprite::PLR_GFX_OFF;
use crate::{
    hd_overlay_captures_mouse, hd_set_cam_subpixel, hd_set_cam_world_pos, hd_unproject_world,
    render_cfg, with_render_cfg,
};
use std::io::Write;
use winit::window::CursorIcon;

use crate::display::text::{dd_text_pagedown, dd_text_pageup};
use crate::display::window::{dd_window_to_logical, view};
use crate::gui::actions::exec_cmd;
use crate::gui::cmd::cmd_proc;
use crate::gui::layout::{gui_get_modern_drawer_rects, CBut, CDot};
use crate::gui::math::set_mapadd;
use crate::gui::panels::{CKeyTab, CSklTab};
use crate::gui::pick::{
    get_near_button, get_near_char, get_near_ground, get_near_item, get_skl_look, is_fkey_use_item,
    set_button_flags, set_conoff, set_skloff, set_skltab,
};
use crate::gui::popups::{get_color, get_teleport, POPUP_STATE};
use crate::net::{player_state, vitals, with_player_state, CON, NET, SYNC, WORLD};

// Constants matching `gui.c` / `gui.h` / `client.h` / `sprite.h`
pub const MAXHELP: i32 = 24;
pub const MAPDX: usize = crate::net::server_map::MAPDX;
pub const MAPDY: usize = crate::net::server_map::MAPDY;
pub const INVENTORYSIZE: usize = 110;
pub const INVDX: i32 = 4;
pub const INVDY: i32 = 4;
pub const CONDX: i32 = 4;
pub const CONDY: i32 = 4;
pub const VERSION: u32 = 0x030100;

pub const CMF_TAKE: u32 = 32;
pub const CMF_USE: u32 = 64;
pub const SPR_GOLD_BEG: u32 = 100;
pub const SPR_GOLD_END: u32 = 109;

pub const DOT_MTL: usize = 10;
pub const DOT_MBR: usize = 11;

pub const BUT_MAP: i32 = 0;
pub const BUT_WEA_BEG: i32 = 1;
pub const BUT_WEA_END: i32 = 12;
pub const BUT_INV_BEG: i32 = 13;
pub const BUT_INV_END: i32 = 28;
pub const BUT_CON_BEG: i32 = 29;
pub const BUT_CON_END: i32 = 44;
pub const BUT_SCL_UP: i32 = 45;
pub const BUT_SCL_TR: i32 = 46;
pub const BUT_SCL_DW: i32 = 47;
pub const BUT_SCR_UP: i32 = 48;
pub const BUT_SCR_TR: i32 = 49;
pub const BUT_SCR_DW: i32 = 50;
pub const BUT_SKL_BEG: i32 = 51;
pub const BUT_SKL_END: i32 = 66;
pub const BUT_GLD: i32 = 67;
pub const BUT_JNK: i32 = 68;
pub const BUT_MOD_WALK0: i32 = 69;
pub const BUT_MOD_WALK1: i32 = 70;
pub const BUT_MOD_WALK2: i32 = 71;
pub const BUT_MOD_COMB0: i32 = 72;
pub const BUT_MOD_COMB1: i32 = 73;
pub const BUT_MOD_COMB2: i32 = 74;
pub const BUT_TEL: i32 = 75;
pub const BUT_HELP_NEXT: i32 = 76;
pub const BUT_HELP_PREV: i32 = 77;
pub const BUT_HELP_MISC: i32 = 78;
pub const BUT_HELP_CLOSE: i32 = 79;
pub const BUT_EXIT: i32 = 80;
pub const BUT_HELP: i32 = 81;
pub const BUT_NOLOOK: i32 = 82;
pub const BUT_COLOR: i32 = 83;
pub const BUT_QUEST: i32 = 85;

pub const CMD_NONE: i32 = 0;
pub const CMD_MAP_MOVE: i32 = 1;
pub const CMD_MAP_DROP: i32 = 2;
pub const CMD_ITM_TAKE: i32 = 3;
pub const CMD_ITM_USE: i32 = 4;
pub const CMD_ITM_USE_WITH: i32 = 5;
pub const CMD_CHR_ATTACK: i32 = 6;
pub const CMD_CHR_GIVE: i32 = 7;
pub const CMD_INV_USE: i32 = 8;
pub const CMD_INV_USE_WITH: i32 = 9;
pub const CMD_INV_TAKE: i32 = 10;
pub const CMD_INV_SWAP: i32 = 11;
pub const CMD_INV_DROP: i32 = 12;
pub const CMD_WEA_USE: i32 = 13;
pub const CMD_WEA_USE_WITH: i32 = 14;
pub const CMD_WEA_TAKE: i32 = 15;
pub const CMD_WEA_SWAP: i32 = 16;
pub const CMD_WEA_DROP: i32 = 17;
pub const CMD_CON_TAKE: i32 = 18;
pub const CMD_CON_BUY: i32 = 19;
pub const CMD_CON_SWAP: i32 = 20;
pub const CMD_CON_DROP: i32 = 21;
pub const CMD_CON_SELL: i32 = 22;
pub const CMD_MAP_LOOK: i32 = 23;
pub const CMD_ITM_LOOK: i32 = 24;
pub const CMD_CHR_LOOK: i32 = 25;
pub const CMD_INV_LOOK: i32 = 26;
pub const CMD_WEA_LOOK: i32 = 27;
pub const CMD_CON_LOOK: i32 = 28;
pub const CMD_MAP_CAST_L: i32 = 29;
pub const CMD_ITM_CAST_L: i32 = 30;
pub const CMD_CHR_CAST_L: i32 = 31;
pub const CMD_MAP_CAST_R: i32 = 32;
pub const CMD_ITM_CAST_R: i32 = 33;
pub const CMD_CHR_CAST_R: i32 = 34;
pub const CMD_MAP_CAST_K: i32 = 35;
pub const CMD_CHR_CAST_K: i32 = 36;
pub const CMD_SLF_CAST_K: i32 = 37;
pub const CMD_SPL_SET_L: i32 = 38;
pub const CMD_SPL_SET_R: i32 = 39;
pub const CMD_SKL_RAISE: i32 = 40;
pub const CMD_INV_OFF_UP: i32 = 41;
pub const CMD_INV_OFF_DW: i32 = 42;
pub const CMD_INV_OFF_TR: i32 = 43;
pub const CMD_SKL_OFF_UP: i32 = 44;
pub const CMD_SKL_OFF_DW: i32 = 45;
pub const CMD_SKL_OFF_TR: i32 = 46;
pub const CMD_CON_OFF_UP: i32 = 47;
pub const CMD_CON_OFF_DW: i32 = 48;
pub const CMD_CON_OFF_TR: i32 = 49;
pub const CMD_USE_FKEYITEM: i32 = 50;
pub const CMD_SAY_HITSEL: i32 = 51;
pub const CMD_DROP_GOLD: i32 = 52;
pub const CMD_TAKE_GOLD: i32 = 53;
pub const CMD_JUNK_ITEM: i32 = 54;
pub const CMD_SPEED0: i32 = 55;
pub const CMD_SPEED1: i32 = 56;
pub const CMD_SPEED2: i32 = 57;
pub const CMD_COMBAT0: i32 = 58;
pub const CMD_COMBAT1: i32 = 59;
pub const CMD_COMBAT2: i32 = 60;
pub const CMD_CON_FASTTAKE: i32 = 61;
pub const CMD_CON_FASTBUY: i32 = 62;
pub const CMD_CON_FASTSELL: i32 = 63;
pub const CMD_TELEPORT: i32 = 64;
pub const CMD_CON_FASTDROP: i32 = 65;
pub const CMD_HELP_NEXT: i32 = 66;
pub const CMD_HELP_PREV: i32 = 67;
pub const CMD_HELP_MISC: i32 = 68;
pub const CMD_HELP_CLOSE: i32 = 69;
pub const CMD_EXIT: i32 = 70;
pub const CMD_HELP: i32 = 71;
pub const CMD_NOLOOK: i32 = 72;
pub const CMD_COLOR: i32 = 73;
pub const CMD_SKL_LOOK: i32 = 74;
pub const CMD_QUEST: i32 = 75;

pub const CMD_RETURN: i32 = 256;
pub const CMD_DELETE: i32 = 257;
pub const CMD_BACK: i32 = 258;
pub const CMD_LEFT: i32 = 259;
pub const CMD_RIGHT: i32 = 260;
pub const CMD_HOME: i32 = 261;
pub const CMD_END: i32 = 262;
pub const CMD_UP: i32 = 263;
pub const CMD_DOWN: i32 = 264;

pub const TGT_MAP: i32 = 1;
pub const TGT_CHR: i32 = 3;
pub const TGT_SLF: i32 = 4;

const CL_BLESS: i32 = 10;
const CL_FIREBALL: i32 = 11;
const CL_HEAL: i32 = 12;
const CL_MAGICSHIELD: i32 = 13;
const CL_FREEZE: i32 = 14;
const CL_FLASH: i32 = 17;
const CL_BALL: i32 = 18;
const CL_WARCRY: i32 = 19;
const CL_PULSE: i32 = 38;

const V_PULSE: i32 = 11;
const V_WARCRY: i32 = 20;
const V_BLESS: i32 = 28;
const V_HEAL: i32 = 29;
const V_FREEZE: i32 = 30;
const V_MAGICSHIELD: i32 = 31;
const V_FLASH: i32 = 32;
const V_FIREBALL: i32 = 33;

const VK_BACK: i32 = 0x08;
const VK_ESCAPE: i32 = 0x1B;
const VK_PRIOR: i32 = 0x21;
const VK_NEXT: i32 = 0x22;
const VK_END: i32 = 0x23;
const VK_HOME: i32 = 0x24;
const VK_LEFT: i32 = 0x25;
pub const VK_RETURN: i32 = 0x0D;
const VK_UP: i32 = 0x26;
const VK_RIGHT: i32 = 0x27;
const VK_DOWN: i32 = 0x28;
const VK_INSERT: i32 = 0x2D;
const VK_DELETE: i32 = 0x2E;
const VK_NUMPAD0: i32 = 0x60;
const VK_NUMPAD9: i32 = 0x69;
const VK_F1: i32 = 0x70;
const VK_F2: i32 = 0x71;
const VK_F3: i32 = 0x72;
const VK_F4: i32 = 0x73;
const VK_F5: i32 = 0x74;
const VK_F6: i32 = 0x75;
const VK_F7: i32 = 0x76;
const VK_F8: i32 = 0x77;
const VK_F9: i32 = 0x78;
const VK_F10: i32 = 0x79;
const VK_F11: i32 = 0x7A;
const VK_F12: i32 = 0x7B;

const fn name40(s: &[u8]) -> [u8; 40] {
    let mut out = [0u8; 40];
    let mut i = 0;
    while i < s.len() && i < 39 {
        out[i] = s[i];
        i += 1;
    }
    out
}

const fn name32(s: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < s.len() && i < 31 {
        out[i] = s[i];
        i += 1;
    }
    out
}

const fn make_keytab(
    keycode: i32,
    vk: [i32; 3],
    name: &[u8],
    tgt: i32,
    cl_spell: i32,
    skill: i32,
) -> CKeyTab {
    let [vki, vkc, vks] = vk;
    CKeyTab {
        keycode,
        userdef: 0,
        vk_item: vki,
        vk_char: vkc,
        vk_spell: vks,
        name: name40(name),
        tgt,
        cl_spell,
        skill,
        usetime: 0,
    }
}

/// Display, frame-pacing, and rendering flags previously owned by `gui.c`.
#[derive(Copy, Clone)]
pub struct GuiConfig {
    pub skip: i32,
    pub idle: i32,
    pub tota: i32,
    pub frames: i32,
    pub winxres: i32,
    pub winyres: i32,
    pub display_vc: i32,
    pub playersprite_override: i32,
    pub lightquality: i32,
    pub nocut: i32,
    pub allcut: i32,
}

impl GuiConfig {
    pub const fn new() -> Self {
        Self {
            skip: 1,
            idle: 0,
            tota: 1,
            frames: 0,
            winxres: 0,
            winyres: 0,
            display_vc: 0,
            playersprite_override: 0,
            lightquality: 0,
            nocut: 0,
            allcut: 0,
        }
    }
}

/// Panel visibility, scroll offsets, skill table counts, and active spells.
#[derive(Copy, Clone)]
pub struct GuiPanels {
    pub update_skltab: i32,
    pub show_look: i32,
    pub display_help: i32,
    pub display_quest: i32,
    pub skltab_max: i32,
    pub skltab_cnt: i32,
    pub invoff: i32,
    pub max_invoff: i32,
    pub conoff: i32,
    pub max_conoff: i32,
    pub skloff: i32,
    pub max_skloff: i32,
    pub curspell_l: i32,
    pub curspell_r: i32,
}

impl GuiPanels {
    pub const fn new() -> Self {
        Self {
            update_skltab: 0,
            show_look: 0,
            display_help: 0,
            display_quest: 0,
            skltab_max: 0,
            skltab_cnt: 0,
            invoff: 0,
            max_invoff: 0,
            conoff: 0,
            max_conoff: 0,
            skloff: 0,
            max_skloff: 0,
            curspell_l: 4,
            curspell_r: 6,
        }
    }
}

use std::cell::RefCell;

thread_local! {
    static GUI_CFG: RefCell<GuiConfig> = const { RefCell::new(GuiConfig::new()) };
    static GUI_PANEL: RefCell<GuiPanels> = const { RefCell::new(GuiPanels::new()) };
}

#[inline]
pub fn gui_cfg() -> GuiConfig {
    GUI_CFG.with_borrow(|c| *c)
}

#[inline]
pub fn with_gui_cfg<R>(f: impl FnOnce(&mut GuiConfig) -> R) -> R {
    GUI_CFG.with_borrow_mut(f)
}

#[inline]
pub fn gui_panel() -> GuiPanels {
    GUI_PANEL.with_borrow(|p| *p)
}

#[inline]
pub fn with_gui_panel<R>(f: impl FnOnce(&mut GuiPanels) -> R) -> R {
    GUI_PANEL.with_borrow_mut(f)
}

/// Palette colors initialized from `rgb2scr` in `main_init`.
#[derive(Copy, Clone)]
pub struct GuiColors {
    pub health: u16,
    pub mana: u16,
    pub endurance: u16,
    pub shield: u16,
    pub white: u16,
    pub lightgray: u16,
    pub gray: u16,
    pub darkgray: u16,
    pub black: u16,
    pub lightred: u16,
    pub red: u16,
    pub darkred: u16,
    pub lightgreen: u16,
    pub green: u16,
    pub darkgreen: u16,
    pub lightblue: u16,
    pub blue: u16,
    pub darkblue: u16,
    pub text: u16,
    pub lightorange: u16,
    pub orange: u16,
    pub darkorange: u16,
}

impl GuiColors {
    pub const fn new() -> Self {
        Self {
            health: 0,
            mana: 0,
            endurance: 0,
            shield: 0,
            white: 0,
            lightgray: 0,
            gray: 0,
            darkgray: 0,
            black: 0,
            lightred: 0,
            red: 0,
            darkred: 0,
            lightgreen: 0,
            green: 0,
            darkgreen: 0,
            lightblue: 0,
            blue: 0,
            darkblue: 0,
            text: 0,
            lightorange: 0,
            orange: 0,
            darkorange: 0,
        }
    }
}

thread_local! {
    static GUI_COLORS: RefCell<GuiColors> = const { RefCell::new(GuiColors::new()) };
}

#[inline]
pub fn gui_colors() -> GuiColors {
    GUI_COLORS.with_borrow(|c| *c)
}

#[inline]
pub fn with_gui_colors<R>(f: impl FnOnce(&mut GuiColors) -> R) -> R {
    GUI_COLORS.with_borrow_mut(f)
}

/// Runtime GUI timer, quick-bar items, highlight state, and window title cache.
pub struct GuiRuntime {
    pub now: u32,
    pub fkeyitem: [i32; 4],
    pub hitsel: [u8; 256],
    oldconcnt: i32,
    title_cache: [u8; 256],
}

impl GuiRuntime {
    pub const fn new() -> Self {
        Self { now: 0, fkeyitem: [0; 4], hitsel: [0u8; 256], oldconcnt: 0, title_cache: [0u8; 256] }
    }
}

/// Dynamic widget and skill table backing buffers.
pub struct GuiBuffers {
    pub dot_vec: Vec<CDot>,
    pub but_vec: Vec<CBut>,
    pub skltab_vec: Vec<CSklTab>,
}

impl GuiBuffers {
    pub const fn new() -> Self {
        Self { dot_vec: Vec::new(), but_vec: Vec::new(), skltab_vec: Vec::new() }
    }
}

thread_local! {
    pub static GUI_RT: RefCell<GuiRuntime> = const { RefCell::new(GuiRuntime::new()) };
    pub static GUI_BUFS: RefCell<GuiBuffers> = const { RefCell::new(GuiBuffers::new()) };
}

/// Mouse and modifier input state.
#[derive(Copy, Clone)]
pub struct InputState {
    pub mousex: i32,
    pub mousey: i32,
    pub vk_shift: i32,
    pub vk_control: i32,
    pub vk_alt: i32,
    pub vk_rbut: i32,
    pub vk_lbut: i32,
    pub mousedx: i32,
    pub mousedy: i32,
    pub vk_item: i32,
    pub vk_char: i32,
    pub vk_spell: i32,
}

impl InputState {
    pub const fn new() -> Self {
        Self {
            mousex: 0,
            mousey: 0,
            vk_shift: 0,
            vk_control: 0,
            vk_alt: 0,
            vk_rbut: 0,
            vk_lbut: 0,
            mousedx: 0,
            mousedy: 0,
            vk_item: 0,
            vk_char: 0,
            vk_spell: 0,
        }
    }
}

/// Active hover/click selection indices and queued left/right commands.
#[derive(Copy, Clone)]
pub struct SelectionState {
    pub plrmn: i32,
    pub mapsel: i32,
    pub itmsel: i32,
    pub chrsel: i32,
    pub invsel: i32,
    pub weasel: i32,
    pub consel: i32,
    pub splsel: i32,
    pub sklsel: i32,
    pub butsel: i32,
    pub telsel: i32,
    pub helpsel: i32,
    pub questsel: i32,
    pub colsel: i32,
    pub skl_look_sel: i32,
    pub capbut: i32,
    pub takegold: i32,
    pub lcmd: i32,
    pub rcmd: i32,
}

impl SelectionState {
    pub const fn new() -> Self {
        Self {
            plrmn: 0,
            mapsel: 0,
            itmsel: 0,
            chrsel: 0,
            invsel: 0,
            weasel: 0,
            consel: 0,
            splsel: 0,
            sklsel: 0,
            butsel: 0,
            telsel: 0,
            helpsel: 0,
            questsel: 0,
            colsel: 0,
            skl_look_sel: 0,
            capbut: -1,
            takegold: 0,
            lcmd: 0,
            rcmd: 0,
        }
    }
}

thread_local! {
    static INPUT: RefCell<InputState> = const { RefCell::new(InputState::new()) };
    static SEL: RefCell<SelectionState> = const { RefCell::new(SelectionState::new()) };
}

#[inline]
pub fn input() -> InputState {
    INPUT.with_borrow(|i| *i)
}

#[inline]
pub fn with_input<R>(f: impl FnOnce(&mut InputState) -> R) -> R {
    INPUT.with_borrow_mut(f)
}

#[inline]
pub fn sel() -> SelectionState {
    SEL.with_borrow(|s| *s)
}

#[inline]
pub fn with_sel<R>(f: impl FnOnce(&mut SelectionState) -> R) -> R {
    SEL.with_borrow_mut(f)
}

#[allow(non_upper_case_globals)]
pub static weatab: [i32; 12] = [9, 6, 8, 11, 0, 1, 2, 4, 5, 3, 7, 10];
pub static weaname: [[u8; 32]; 12] = [
    name32(b"RING"),
    name32(b"HAND"),
    name32(b"HAND"),
    name32(b"RING"),
    name32(b"NECK"),
    name32(b"HEAD"),
    name32(b"BACK"),
    name32(b"BODY"),
    name32(b"BELT"),
    name32(b"ARMS"),
    name32(b"LEGS"),
    name32(b"FEET"),
];

thread_local! {
    pub static KEYTAB: RefCell<[CKeyTab; 30]> = const {
        RefCell::new([
    make_keytab(b'1' as i32, [0, 1, 0], b"FIREBALL", TGT_CHR, CL_FIREBALL, V_FIREBALL),
    make_keytab(b'2' as i32, [0, 1, 0], b"LIGHTNINGBALL", TGT_CHR, CL_BALL, V_FLASH),
    make_keytab(b'3' as i32, [0, 1, 0], b"FLASH", TGT_SLF, CL_FLASH, V_FLASH),
    make_keytab(b'4' as i32, [0, 1, 0], b"FREEZE", TGT_SLF, CL_FREEZE, V_FREEZE),
    make_keytab(b'5' as i32, [0, 1, 0], b"SHIELD", TGT_SLF, CL_MAGICSHIELD, V_MAGICSHIELD),
    make_keytab(b'6' as i32, [0, 1, 0], b"BLESS", TGT_CHR, CL_BLESS, V_BLESS),
    make_keytab(b'7' as i32, [0, 1, 0], b"HEAL", TGT_CHR, CL_HEAL, V_HEAL),
    make_keytab(b'8' as i32, [0, 1, 0], b"WARCRY", TGT_SLF, CL_WARCRY, V_WARCRY),
    make_keytab(b'9' as i32, [0, 1, 0], b"PULSE", TGT_SLF, CL_PULSE, V_PULSE),
    make_keytab(b'0' as i32, [0, 1, 0], b"FIRERING", TGT_SLF, CL_FIREBALL, V_FIREBALL),
    make_keytab(b'1' as i32, [0, 1, 1], b"FIREBALL", TGT_CHR, CL_FIREBALL, V_FIREBALL),
    make_keytab(b'2' as i32, [0, 1, 1], b"LIGHTNINGBALL", TGT_CHR, CL_BALL, V_FLASH),
    make_keytab(b'3' as i32, [0, 1, 1], b"FLASH", TGT_SLF, CL_FLASH, V_FLASH),
    make_keytab(b'4' as i32, [0, 1, 1], b"FREEZE", TGT_SLF, CL_FREEZE, V_FREEZE),
    make_keytab(b'5' as i32, [0, 1, 1], b"SHIELD", TGT_SLF, CL_MAGICSHIELD, V_MAGICSHIELD),
    make_keytab(b'6' as i32, [0, 1, 1], b"BLESS", TGT_CHR, CL_BLESS, V_BLESS),
    make_keytab(b'7' as i32, [0, 1, 1], b"HEAL", TGT_CHR, CL_HEAL, V_HEAL),
    make_keytab(b'8' as i32, [0, 1, 1], b"WARCRY", TGT_SLF, CL_WARCRY, V_WARCRY),
    make_keytab(b'9' as i32, [0, 1, 1], b"PULSE", TGT_SLF, CL_PULSE, V_PULSE),
    make_keytab(b'0' as i32, [0, 1, 1], b"FIRERING", TGT_SLF, CL_FIREBALL, V_FIREBALL),
    make_keytab(b'1' as i32, [0, 0, 1], b"FIREBALL", TGT_MAP, CL_FIREBALL, V_FIREBALL),
    make_keytab(b'2' as i32, [0, 0, 1], b"LIGHTNINGBALL", TGT_MAP, CL_BALL, V_FLASH),
    make_keytab(b'3' as i32, [0, 0, 1], b"FLASH", TGT_SLF, CL_FLASH, V_FLASH),
    make_keytab(b'4' as i32, [0, 0, 1], b"FREEZE", TGT_SLF, CL_FREEZE, V_FREEZE),
    make_keytab(b'5' as i32, [0, 0, 1], b"SHIELD", TGT_SLF, CL_MAGICSHIELD, V_MAGICSHIELD),
    make_keytab(b'6' as i32, [0, 0, 1], b"BLESS SELF", TGT_SLF, CL_BLESS, V_BLESS),
    make_keytab(b'7' as i32, [0, 0, 1], b"HEAL SELF", TGT_SLF, CL_HEAL, V_HEAL),
    make_keytab(b'8' as i32, [0, 0, 1], b"WARCRY", TGT_SLF, CL_WARCRY, V_WARCRY),
    make_keytab(b'9' as i32, [0, 0, 1], b"PULSE", TGT_SLF, CL_PULSE, V_PULSE),
    make_keytab(b'0' as i32, [0, 0, 1], b"FIRERING", TGT_SLF, CL_FIREBALL, V_FIREBALL),
        ])
    };
}
pub static max_keytab: i32 = 30;

#[allow(non_upper_case_globals)]
#[inline]
pub(super) fn mapmn(x: usize, y: usize) -> usize {
    x + y * MAPDX
}
