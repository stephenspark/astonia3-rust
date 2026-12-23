//! Remaining GUI globals, cursor management, input state, clipboard paste, and keyboard dispatch.
//! Direct ABI-compatible port of lines 49-1009 of `Astonia_3_Client/moac/gui.c`.

use crate::app::APP;
use crate::game::display_list::TARGET_LOCK;
use crate::game::map::set_map_values;
use crate::net::protocol::{cmd_speed, cmd_stop};
use crate::platform;
use crate::sprite::PLR_GFX_OFF;
use crate::{
    hd_overlay_captures_mouse, hd_set_cam_subpixel, hd_set_cam_world_pos, hd_unproject_world,
    RENDER_CFG,
};
use std::io::Write;
use winit::window::CursorIcon;

use crate::display::text::{dd_text_pagedown, dd_text_pageup};
use crate::display::window::{dd_window_to_logical, VIEW};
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
use crate::net::{CON, NET, PLAYER_STATE, SYNC, VITALS, WORLD};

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

pub static mut GUI_CFG: GuiConfig = GuiConfig::new();
pub static mut GUI_PANEL: GuiPanels = GuiPanels::new();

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

pub static mut GUI_COLORS: GuiColors = GuiColors::new();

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

pub static mut GUI_RT: GuiRuntime = GuiRuntime::new();
pub static mut GUI_BUFS: GuiBuffers = GuiBuffers::new();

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

pub static mut INPUT: InputState = InputState::new();
pub static mut SEL: SelectionState = SelectionState::new();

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

pub static mut keytab: [CKeyTab; 30] = [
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
];
pub static max_keytab: i32 = 30;

#[allow(non_upper_case_globals)]
#[inline]
fn mapmn(x: usize, y: usize) -> usize {
    x + y * MAPDX
}

pub fn gui_is_alt_down() -> i32 {
    if (platform::is_focused() && platform::alt_down()) || crate::autotest::force_alt() {
        1
    } else {
        0
    }
}

pub unsafe fn set_cmd_cursor(cmd: i32) {
    use platform::GameCursor;
    let cursor = match cmd {
        CMD_MAP_MOVE => GameCursor::Default,
        CMD_MAP_DROP | CMD_INV_DROP | CMD_WEA_DROP | CMD_CON_DROP | CMD_CON_FASTDROP
        | CMD_DROP_GOLD => GameCursor::System(CursorIcon::Grabbing),
        CMD_ITM_TAKE | CMD_INV_TAKE | CMD_WEA_TAKE | CMD_CON_TAKE | CMD_CON_FASTTAKE
        | CMD_TAKE_GOLD | CMD_TELEPORT => GameCursor::System(CursorIcon::Grab),
        CMD_ITM_USE | CMD_INV_USE | CMD_WEA_USE | CMD_HELP_NEXT | CMD_HELP_PREV
        | CMD_HELP_CLOSE | CMD_HELP | CMD_QUEST | CMD_EXIT | CMD_NOLOOK | CMD_COLOR => {
            GameCursor::System(CursorIcon::Pointer)
        }
        CMD_ITM_USE_WITH | CMD_INV_USE_WITH | CMD_WEA_USE_WITH => {
            GameCursor::System(CursorIcon::Alias)
        }
        CMD_CHR_ATTACK => GameCursor::Attack,
        CMD_CHR_GIVE => GameCursor::System(CursorIcon::Copy),
        CMD_INV_SWAP | CMD_WEA_SWAP | CMD_CON_SWAP => GameCursor::System(CursorIcon::Move),
        CMD_CON_BUY | CMD_CON_FASTBUY | CMD_CON_SELL | CMD_CON_FASTSELL => {
            GameCursor::System(CursorIcon::Pointer)
        }
        CMD_MAP_LOOK | CMD_ITM_LOOK | CMD_CHR_LOOK | CMD_INV_LOOK | CMD_WEA_LOOK | CMD_CON_LOOK => {
            GameCursor::System(CursorIcon::Help)
        }
        CMD_MAP_CAST_L | CMD_ITM_CAST_L | CMD_CHR_CAST_L | CMD_MAP_CAST_R | CMD_ITM_CAST_R
        | CMD_CHR_CAST_R => GameCursor::Spell,
        CMD_SPL_SET_L | CMD_SPL_SET_R | CMD_SPEED0 | CMD_SPEED1 | CMD_SPEED2 | CMD_COMBAT0
        | CMD_COMBAT1 | CMD_COMBAT2 => GameCursor::System(CursorIcon::Pointer),
        CMD_SKL_RAISE => GameCursor::System(CursorIcon::Cell),
        CMD_SAY_HITSEL => GameCursor::System(CursorIcon::Text),
        CMD_JUNK_ITEM => GameCursor::System(CursorIcon::NotAllowed),
        CMD_HELP_MISC => {
            if SEL.helpsel != -1 || SEL.questsel != -1 {
                GameCursor::System(CursorIcon::Pointer)
            } else {
                GameCursor::Default
            }
        }
        _ => GameCursor::Default,
    };

    platform::set_game_cursor(cursor);
}

pub fn set_cmd_key_states() {
    unsafe {
        INPUT.vk_shift = if platform::shift_down() { 0x8000 } else { 0 };
        INPUT.vk_control =
            if platform::ctrl_down() || crate::autotest::force_ctrl() { 0x8000 } else { 0 };
        INPUT.vk_alt =
            if platform::alt_down() || crate::autotest::force_alt() { 0x8000 } else { 0 };

        INPUT.vk_char = INPUT.vk_control;
        INPUT.vk_item = INPUT.vk_shift;
        INPUT.vk_spell = INPUT.vk_alt;

        let (px, py) = platform::cursor_pos();
        let (mut lx, mut ly) = (px, py);
        dd_window_to_logical(px, py, &mut lx, &mut ly);
        INPUT.mousex = lx - VIEW.x_offset;
        INPUT.mousey = ly - VIEW.y_offset;
    }
}

pub unsafe fn set_cmd_states() {
    set_cmd_key_states();
    set_map_values((&raw mut WORLD.map) as *mut crate::net::server_map::CMap, SYNC.tick);

    let cmn = mapmn(MAPDX / 2, MAPDY / 2);
    let xadd = WORLD.map[cmn].xadd as i32;
    let yadd = WORLD.map[cmn].yadd as i32;
    set_mapadd(-xadd, -yadd);
    hd_set_cam_subpixel(-(PLR_GFX_OFF.fx - xadd as f32), -(PLR_GFX_OFF.fy - yadd as f32));
    let cam_wx = (PLAYER_STATE.originx - PLAYER_STATE.originy) as f32 * 20.0 + PLR_GFX_OFF.fx;
    let cam_wy = (PLAYER_STATE.originx + PLAYER_STATE.originy) as f32 * 10.0 + PLR_GFX_OFF.fy;
    hd_set_cam_world_pos(cam_wx, cam_wy);
    crate::autotest::record_cam_sample(
        (cam_wx, cam_wy),
        crate::RENDER_CFG.subtick_alpha,
        SYNC.tick,
        WORLD.map[cmn].step,
        WORLD.map[cmn].duration,
        (PLAYER_STATE.originx, PLAYER_STATE.originy),
    );

    if GUI_PANEL.update_skltab != 0 {
        set_skltab();
        GUI_PANEL.update_skltab = 0;
    }
    if GUI_RT.oldconcnt != CON.cnt {
        GUI_PANEL.conoff = 0;
        GUI_PANEL.max_conoff = (CON.cnt / CONDX) - CONDY;
        GUI_RT.oldconcnt = CON.cnt;
        set_conoff(0, GUI_PANEL.conoff);
        set_skloff(0, GUI_PANEL.skloff);
    }
    GUI_PANEL.max_invoff = ((INVENTORYSIZE as i32 - 30) / INVDX) - INVDY;
    set_button_flags();

    SEL.plrmn = cmn as i32;

    let cn = WORLD.map[cmn].cn as usize;
    let name_bytes: &[u8] = if cn != 0 && cn < 4096 && WORLD.player[cn].name[0] != 0 {
        let raw = &WORLD.player[cn].name;
        let len = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        &raw[..len]
    } else {
        b"Someone"
    };
    let name_str = std::str::from_utf8(name_bytes).unwrap_or("Someone");

    let srv = NET.target_server as u32;
    let port = NET.target_port as u32;
    let mut buf = [0u8; 256];
    let mut w = &mut buf[..255];
    let _ = write!(
        w,
        "{} - Astonia 3 v{}.{}.{} - ({}.{}.{}.{}:{})",
        name_str,
        (VERSION >> 16) & 255,
        (VERSION >> 8) & 255,
        VERSION & 255,
        (srv >> 24) & 255,
        (srv >> 16) & 255,
        (srv >> 8) & 255,
        srv & 255,
        port
    );
    let len = 255 - w.len();
    buf[len] = 0;
    if GUI_RT.title_cache[..=len] != buf[..=len] {
        if let Ok(title) = std::str::from_utf8(&buf[..len]) {
            platform::set_title(title);
        }
        GUI_RT.title_cache = buf;
    }

    GUI_RT.fkeyitem = [0; 4];
    for i in 30..INVENTORYSIZE {
        let c = (i - 2) % 4;
        if GUI_RT.fkeyitem[c] == 0 && is_fkey_use_item(i as i32) != 0 {
            GUI_RT.fkeyitem[c] = i as i32;
        }
    }

    if SEL.capbut != -1 {
        if SEL.capbut == BUT_GLD {
            let sign = if INPUT.mousedy <= 0 { 1 } else { -1 };
            SEL.takegold += (INPUT.mousedy / 2) * (INPUT.mousedy / 2) * sign;
            if SEL.takegold < 0 {
                SEL.takegold = 0;
            }
            if SEL.takegold > VITALS.gold {
                SEL.takegold = VITALS.gold;
            }
            INPUT.mousedy = 0;
        }
        return;
    }

    SEL.butsel = -1;
    SEL.mapsel = -1;
    SEL.itmsel = -1;
    SEL.chrsel = -1;
    SEL.invsel = -1;
    SEL.weasel = -1;
    SEL.consel = -1;
    SEL.splsel = -1;
    SEL.sklsel = -1;
    SEL.telsel = -1;
    SEL.helpsel = -1;
    SEL.colsel = -1;
    SEL.skl_look_sel = -1;
    SEL.questsel = -1;

    if hd_overlay_captures_mouse(INPUT.mousex + VIEW.x_offset, INPUT.mousey + VIEW.y_offset) != 0 {
        SEL.lcmd = CMD_NONE;
        SEL.rcmd = CMD_NONE;
        set_cmd_cursor(CMD_NONE);
        return;
    }

    SEL.telsel = get_teleport(INPUT.mousex, INPUT.mousey);
    if SEL.telsel != -1 {
        SEL.butsel = BUT_TEL;
    }

    SEL.colsel = get_color(INPUT.mousex, INPUT.mousey);
    if SEL.colsel != -1 {
        SEL.butsel = BUT_COLOR;
    }

    if RENDER_CFG.modern_hud != 0 && POPUP_STATE.show_tutor != 0 && SEL.butsel == -1 {
        let sx = INPUT.mousex + VIEW.x_offset;
        let sy = INPUT.mousey + VIEW.y_offset;
        let target_active = crate::game::display_list::TARGET_LOCK.kind == 1;
        let rect =
            crate::gui::layout::compute_modern_tutor_rect(VIEW.XRES, VIEW.YRES, target_active, 3);
        let hit = crate::gui::layout::hit_test_modern_tutor(sx, sy, rect);
        if hit == 1 {
            SEL.butsel = BUT_HELP_MISC;
            SEL.lcmd = CMD_NONE;
            POPUP_STATE.show_tutor = 0;
        } else if hit == 0 {
            SEL.butsel = BUT_HELP_MISC;
        }
    }

    if (GUI_PANEL.display_help != 0 || GUI_PANEL.display_quest != 0) && SEL.butsel == -1 {
        if RENDER_CFG.modern_hud != 0 {
            let [px0, py0, px1, py1] = crate::gui::layout::compute_modern_help_quest_rect(
                VIEW.XRES,
                VIEW.YRES,
                VIEW.x_offset,
                VIEW.y_offset,
            );
            let lx = INPUT.mousex - px0;
            let ly = INPUT.mousey - py0;
            let (reopen_mask, total_pages) =
                if GUI_PANEL.display_quest != 0 && GUI_PANEL.display_quest != 10 {
                    let snap = crate::questlog::get_quest_page_snapshot(
                        GUI_PANEL.display_quest,
                        crate::gui::layout::MODERN_QUEST_CARDS_PER_PAGE,
                    );
                    (snap.reopen_mask, snap.total_pages)
                } else {
                    (0, 1)
                };
            match crate::gui::layout::hit_test_modern_help_quest(
                (lx, ly),
                (px1 - px0, py1 - py0),
                GUI_PANEL.display_help,
                GUI_PANEL.display_quest,
                reopen_mask,
                total_pages,
            ) {
                crate::gui::layout::HelpQuestHit::None => {}
                crate::gui::layout::HelpQuestHit::Close => SEL.butsel = BUT_HELP_CLOSE,
                crate::gui::layout::HelpQuestHit::Prev => SEL.butsel = BUT_HELP_PREV,
                crate::gui::layout::HelpQuestHit::Next => SEL.butsel = BUT_HELP_NEXT,
                crate::gui::layout::HelpQuestHit::BackToIndex => {
                    SEL.butsel = BUT_HELP_MISC;
                    SEL.helpsel = 1;
                }
                crate::gui::layout::HelpQuestHit::TabQuests => {
                    SEL.butsel = BUT_HELP_MISC;
                    SEL.questsel = -2;
                }
                crate::gui::layout::HelpQuestHit::TabShrines => {
                    SEL.butsel = BUT_HELP_MISC;
                    SEL.questsel = -3;
                }
                crate::gui::layout::HelpQuestHit::HelpTopic(pg) => {
                    SEL.butsel = BUT_HELP_MISC;
                    SEL.helpsel = pg;
                }
                crate::gui::layout::HelpQuestHit::QuestReopen(slot) => {
                    SEL.butsel = BUT_HELP_MISC;
                    SEL.questsel = slot;
                }
                crate::gui::layout::HelpQuestHit::Inside => {
                    SEL.butsel = BUT_HELP_MISC;
                }
            }
        } else {
            let (hx, hy, close_x, close_y, nav_y, prev_x, next_x) =
                (INPUT.mousex, INPUT.mousey, 208, 46, 421, 186, 209);
            if (0..=222).contains(&hx) && (40..=434).contains(&hy) {
                SEL.butsel = BUT_HELP_MISC;

                if GUI_PANEL.display_help == 1
                    && (7..=136).contains(&hx)
                    && (234..=234 + MAXHELP * 10).contains(&hy)
                {
                    SEL.helpsel = (hy - 234) / 10 + 2;
                    if hx > 110 {
                        SEL.helpsel += 12;
                    }
                    if SEL.helpsel < 2 || SEL.helpsel > MAXHELP {
                        SEL.helpsel = -1;
                    }
                }

                if GUI_PANEL.display_quest != 0 && (165..=199).contains(&hx) {
                    let tmp = (hy - 55) / 40;
                    let y = tmp * 40 + 55;
                    if (0..=8).contains(&tmp) && hy >= y && hy <= y + 10 {
                        SEL.questsel = tmp;
                    }
                }
            }
            if (hx - prev_x).abs() <= 18 && (hy - nav_y).abs() <= 9 {
                SEL.butsel = BUT_HELP_PREV;
            }
            if (hx - next_x).abs() <= 18 && (hy - nav_y).abs() <= 9 {
                SEL.butsel = BUT_HELP_NEXT;
            }
            if (hx - close_x).abs() <= 12 && (hy - close_y).abs() <= 12 {
                SEL.butsel = BUT_HELP_CLOSE;
            }
        }
    }

    {
        let top_my = INPUT.mousey + VIEW.y_offset;
        let mut in_modern_drawer = false;
        if RENDER_CFG.modern_hud == 0 {
            if INPUT.mousex >= 704 && INPUT.mousex <= 739 && (22..=30).contains(&top_my) {
                SEL.butsel = BUT_HELP;
            }
            if INPUT.mousex >= 741 && INPUT.mousex <= 775 && (22..=30).contains(&top_my) {
                SEL.butsel = BUT_QUEST;
            }
            if INPUT.mousex >= 704 && INPUT.mousex <= 723 && (7..=18).contains(&top_my) {
                SEL.butsel = BUT_EXIT;
            }
        } else {
            let (mut bx0, mut by0, mut bx1, mut by1) = (0, 0, 0, 0);
            let (mut cx0, mut cy0, mut cx1, mut cy1) = (0, 0, 0, 0);
            let (mut sx0, mut sy0, mut sx1, mut sy1) = (0, 0, 0, 0);
            gui_get_modern_drawer_rects(
                &mut bx0, &mut by0, &mut bx1, &mut by1, &mut cx0, &mut cy0, &mut cx1, &mut cy1,
                &mut sx0, &mut sy0, &mut sx1, &mut sy1,
            );
            if (RENDER_CFG.drawer_mode == 1 || CON.cnt > 0)
                && INPUT.mousex >= bx0
                && INPUT.mousex <= bx1
                && INPUT.mousey >= by0
                && INPUT.mousey <= by1
            {
                in_modern_drawer = true;
            }
            if CON.cnt > 0
                && INPUT.mousex >= cx0
                && INPUT.mousex <= cx1
                && INPUT.mousey >= cy0
                && INPUT.mousey <= cy1
            {
                in_modern_drawer = true;
            }
            if CON.cnt == 0
                && RENDER_CFG.drawer_mode == 2
                && INPUT.mousex >= sx0
                && INPUT.mousex <= sx1
                && INPUT.mousey >= sy0
                && INPUT.mousey <= sy1
            {
                in_modern_drawer = true;
            }
        }
        let mx = INPUT.mousex;
        let my = INPUT.mousey;
        if GUI_PANEL.show_look != 0
            && ((RENDER_CFG.modern_hud != 0
                && (432..=456).contains(&mx)
                && (58..=82).contains(&my))
                || (RENDER_CFG.modern_hud == 0
                    && (643..=650).contains(&mx)
                    && (53..=60).contains(&my)))
        {
            SEL.butsel = BUT_NOLOOK;
        }

        let hit_map = if RENDER_CFG.modern_hud != 0 {
            !in_modern_drawer
                && INPUT.mousex >= -VIEW.x_offset
                && INPUT.mousex < VIEW.XRES - VIEW.x_offset
                && INPUT.mousey >= -VIEW.y_offset
                && INPUT.mousey < VIEW.YRES - VIEW.y_offset
        } else if RENDER_CFG.widescreen == 0 {
            !(*(&raw const GUI_BUFS.dot_vec)).is_empty()
                && INPUT.mousex >= GUI_BUFS.dot_vec[DOT_MTL].x
                && INPUT.mousey >= GUI_BUFS.dot_vec[DOT_MTL].y
                && INPUT.mousex < GUI_BUFS.dot_vec[DOT_MBR].x
                && INPUT.mousey < GUI_BUFS.dot_vec[DOT_MBR].y
        } else {
            let mx = INPUT.mousex;
            INPUT.mousex >= -VIEW.x_offset
                && INPUT.mousex < VIEW.XRES - VIEW.x_offset
                && INPUT.mousey >= -VIEW.y_offset
                && INPUT.mousey < 600
                && !((0..800).contains(&mx) && (top_my < 39 || INPUT.mousey >= 437))
        };

        if GUI_RT.hitsel[0] == 0 && SEL.butsel == -1 && hit_map {
            let mut wmx = INPUT.mousex;
            let mut wmy = INPUT.mousey;
            hd_unproject_world(INPUT.mousex, INPUT.mousey, &mut wmx, &mut wmy);
            if INPUT.vk_char != 0 {
                SEL.chrsel = get_near_char(wmx, wmy);
            }
            if SEL.chrsel == -1 && INPUT.vk_item != 0 {
                SEL.itmsel =
                    get_near_item(wmx, wmy, CMF_USE | CMF_TAKE, PLAYER_STATE.csprite as i32);
            }
            if SEL.chrsel == -1
                && SEL.itmsel == -1
                && INPUT.vk_char == 0
                && (INPUT.vk_item == 0 || PLAYER_STATE.csprite != 0)
            {
                SEL.mapsel = get_near_ground(wmx, wmy);
            }
            if SEL.mapsel != -1 || SEL.itmsel != -1 || SEL.chrsel != -1 {
                SEL.butsel = BUT_MAP;
            }
        }
    }

    if GUI_RT.hitsel[0] == 0
        && SEL.butsel == -1
        && (RENDER_CFG.modern_hud == 0 || RENDER_CFG.drawer_mode != 0 || CON.cnt > 0)
    {
        SEL.butsel = get_near_button(INPUT.mousex, INPUT.mousey);
        let bs = SEL.butsel;
        if RENDER_CFG.modern_hud != 0 && bs != -1 {
            let mut allow = false;
            if (RENDER_CFG.drawer_mode == 1 || CON.cnt > 0)
                && (BUT_WEA_BEG..=BUT_WEA_END).contains(&bs)
            {
                allow = true;
            }
            if (RENDER_CFG.drawer_mode == 1 || CON.cnt > 0)
                && ((BUT_INV_BEG..=BUT_INV_END).contains(&bs)
                    || bs == BUT_GLD
                    || bs == BUT_JNK
                    || bs == BUT_SCR_UP
                    || bs == BUT_SCR_TR
                    || bs == BUT_SCR_DW)
            {
                allow = true;
            }
            if CON.cnt > 0
                && ((BUT_CON_BEG..=BUT_CON_END).contains(&bs)
                    || bs == BUT_SCL_UP
                    || bs == BUT_SCL_TR
                    || bs == BUT_SCL_DW)
            {
                allow = true;
            }
            if CON.cnt == 0
                && RENDER_CFG.drawer_mode == 2
                && ((BUT_SKL_BEG..=BUT_SKL_END).contains(&bs)
                    || bs == BUT_SCL_UP
                    || bs == BUT_SCL_TR
                    || bs == BUT_SCL_DW)
            {
                allow = true;
            }
            if !allow {
                SEL.butsel = -1;
            }
        }

        let bs = SEL.butsel;
        if (BUT_INV_BEG..=BUT_INV_END).contains(&bs) {
            SEL.invsel = 30 + GUI_PANEL.invoff * INVDX + bs - BUT_INV_BEG;
        } else if (BUT_WEA_BEG..=BUT_WEA_END).contains(&bs) {
            SEL.weasel = bs - BUT_WEA_BEG;
        } else if (BUT_CON_BEG..=BUT_CON_END).contains(&bs) {
            SEL.consel = GUI_PANEL.conoff * CONDX + bs - BUT_CON_BEG;
        } else if (BUT_SKL_BEG..=BUT_SKL_END).contains(&bs) {
            SEL.sklsel = GUI_PANEL.skloff + bs - BUT_SKL_BEG;
        }
    }

    // set SEL.lcmd
    SEL.lcmd = CMD_NONE;
    if SEL.mapsel != -1 && INPUT.vk_item == 0 && INPUT.vk_char == 0 {
        SEL.lcmd = CMD_MAP_MOVE;
    }
    if SEL.mapsel != -1 && INPUT.vk_item != 0 && INPUT.vk_char == 0 && PLAYER_STATE.csprite != 0 {
        SEL.lcmd = CMD_MAP_DROP;
    }

    if SEL.itmsel != -1
        && INPUT.vk_item != 0
        && INPUT.vk_char == 0
        && PLAYER_STATE.csprite == 0
        && (WORLD.map[SEL.itmsel as usize].flags & CMF_USE) != 0
    {
        SEL.lcmd = CMD_ITM_USE;
    }
    if SEL.itmsel != -1
        && INPUT.vk_item != 0
        && INPUT.vk_char == 0
        && PLAYER_STATE.csprite == 0
        && (WORLD.map[SEL.itmsel as usize].flags & CMF_TAKE) != 0
    {
        SEL.lcmd = CMD_ITM_TAKE;
    }
    if SEL.itmsel != -1
        && INPUT.vk_item != 0
        && INPUT.vk_char == 0
        && PLAYER_STATE.csprite != 0
        && (WORLD.map[SEL.itmsel as usize].flags & CMF_USE) != 0
    {
        SEL.lcmd = CMD_ITM_USE_WITH;
    }

    if SEL.chrsel != -1 && INPUT.vk_item == 0 && INPUT.vk_char != 0 && PLAYER_STATE.csprite == 0 {
        SEL.lcmd = CMD_CHR_ATTACK;
    }
    if SEL.chrsel != -1 && INPUT.vk_item == 0 && INPUT.vk_char != 0 && PLAYER_STATE.csprite != 0 {
        SEL.lcmd = CMD_CHR_GIVE;
    }

    if SEL.invsel != -1 {
        let has_item = SEL.invsel >= 0
            && (SEL.invsel as usize) < INVENTORYSIZE
            && WORLD.item[SEL.invsel as usize] != 0;
        if INPUT.vk_item == 0
            && INPUT.vk_char == 0
            && PLAYER_STATE.csprite == 0
            && (CON.kind == 0 || CON.cnt == 0)
        {
            SEL.lcmd = CMD_INV_USE;
        }
        if INPUT.vk_item == 0
            && INPUT.vk_char == 0
            && PLAYER_STATE.csprite != 0
            && has_item
            && (CON.kind == 0 || CON.cnt == 0)
        {
            SEL.lcmd = CMD_INV_USE_WITH;
        }
        if INPUT.vk_item == 0 && INPUT.vk_char == 0 && CON.kind == 2 && CON.cnt != 0 {
            SEL.lcmd = CMD_CON_FASTSELL;
        }
        if INPUT.vk_item == 0 && INPUT.vk_char == 0 && CON.kind == 1 && CON.cnt != 0 {
            SEL.lcmd = CMD_CON_FASTDROP;
        }
        if INPUT.vk_item == 0 && INPUT.vk_char == 0 && PLAYER_STATE.csprite != 0 && !has_item {
            SEL.lcmd = CMD_INV_USE_WITH;
        }
        if INPUT.vk_item != 0 && INPUT.vk_char == 0 && PLAYER_STATE.csprite == 0 {
            SEL.lcmd = CMD_INV_TAKE;
        }
        if INPUT.vk_item != 0 && INPUT.vk_char == 0 && PLAYER_STATE.csprite != 0 && has_item {
            SEL.lcmd = CMD_INV_SWAP;
        }
        if INPUT.vk_item != 0 && INPUT.vk_char == 0 && PLAYER_STATE.csprite != 0 && !has_item {
            SEL.lcmd = CMD_INV_DROP;
        }
    }

    if SEL.weasel != -1 {
        let has_item = WORLD.item[weatab[SEL.weasel as usize] as usize] != 0;
        if INPUT.vk_item == 0 && INPUT.vk_char == 0 && PLAYER_STATE.csprite == 0 {
            SEL.lcmd = CMD_WEA_USE;
        }
        if INPUT.vk_item == 0 && INPUT.vk_char == 0 && PLAYER_STATE.csprite != 0 {
            SEL.lcmd = CMD_WEA_USE_WITH;
        }
        if INPUT.vk_item != 0 && INPUT.vk_char == 0 && PLAYER_STATE.csprite == 0 {
            SEL.lcmd = CMD_WEA_TAKE;
        }
        if INPUT.vk_item != 0 && INPUT.vk_char == 0 && PLAYER_STATE.csprite != 0 && has_item {
            SEL.lcmd = CMD_WEA_SWAP;
        }
        if INPUT.vk_item != 0 && INPUT.vk_char == 0 && PLAYER_STATE.csprite != 0 && !has_item {
            SEL.lcmd = CMD_WEA_DROP;
        }
    }

    if SEL.consel != -1 {
        let has_con = SEL.consel >= 0
            && (SEL.consel as usize) < INVENTORYSIZE
            && CON.items[SEL.consel as usize] != 0;
        if INPUT.vk_item != 0
            && INPUT.vk_char == 0
            && PLAYER_STATE.csprite == 0
            && CON.kind == 1
            && CON.cnt != 0
        {
            SEL.lcmd = CMD_CON_TAKE;
        }
        if INPUT.vk_item == 0
            && INPUT.vk_char == 0
            && PLAYER_STATE.csprite == 0
            && CON.kind == 1
            && CON.cnt != 0
        {
            SEL.lcmd = CMD_CON_FASTTAKE;
        }
        if INPUT.vk_item != 0
            && INPUT.vk_char == 0
            && PLAYER_STATE.csprite == 0
            && CON.kind == 2
            && CON.cnt != 0
        {
            SEL.lcmd = CMD_CON_BUY;
        }
        if INPUT.vk_item == 0
            && INPUT.vk_char == 0
            && PLAYER_STATE.csprite == 0
            && CON.kind == 2
            && CON.cnt != 0
        {
            SEL.lcmd = CMD_CON_FASTBUY;
        }
        if INPUT.vk_item != 0
            && INPUT.vk_char == 0
            && PLAYER_STATE.csprite != 0
            && CON.kind == 1
            && CON.cnt != 0
            && has_con
        {
            SEL.lcmd = CMD_CON_SWAP;
        }
        if INPUT.vk_item != 0
            && INPUT.vk_char == 0
            && PLAYER_STATE.csprite != 0
            && CON.kind == 1
            && CON.cnt != 0
            && !has_con
        {
            SEL.lcmd = CMD_CON_DROP;
        }
        if INPUT.vk_item != 0
            && INPUT.vk_char == 0
            && PLAYER_STATE.csprite != 0
            && CON.kind == 2
            && CON.cnt != 0
        {
            SEL.lcmd = CMD_CON_SELL;
        }
    }

    if SEL.splsel != -1 && INPUT.vk_item == 0 && INPUT.vk_char == 0 {
        SEL.lcmd = CMD_SPL_SET_L;
    }
    if SEL.telsel != -1 && SEL.telsel != 1098 {
        SEL.lcmd = CMD_TELEPORT;
    }
    if SEL.colsel != -1 {
        SEL.lcmd = CMD_COLOR;
    }

    if SEL.lcmd == CMD_NONE {
        if SEL.butsel == BUT_SCR_UP {
            SEL.lcmd = CMD_INV_OFF_UP;
        }
        if SEL.butsel == BUT_SCR_DW {
            SEL.lcmd = CMD_INV_OFF_DW;
        }
        if SEL.butsel == BUT_SCR_TR && INPUT.vk_lbut == 0 {
            SEL.lcmd = CMD_INV_OFF_TR;
        }

        if SEL.butsel == BUT_SCL_UP && CON.cnt == 0 {
            SEL.lcmd = CMD_SKL_OFF_UP;
        }
        if SEL.butsel == BUT_SCL_DW && CON.cnt == 0 {
            SEL.lcmd = CMD_SKL_OFF_DW;
        }
        if SEL.butsel == BUT_SCL_TR && CON.cnt == 0 && INPUT.vk_lbut == 0 {
            SEL.lcmd = CMD_SKL_OFF_TR;
        }

        if SEL.butsel == BUT_SCL_UP && CON.cnt != 0 {
            SEL.lcmd = CMD_CON_OFF_UP;
        }
        if SEL.butsel == BUT_SCL_DW && CON.cnt != 0 {
            SEL.lcmd = CMD_CON_OFF_DW;
        }
        if SEL.butsel == BUT_SCL_TR && CON.cnt != 0 && INPUT.vk_lbut == 0 {
            SEL.lcmd = CMD_CON_OFF_TR;
        }

        if SEL.sklsel != -1 {
            SEL.lcmd = CMD_SKL_RAISE;
        }
        if GUI_RT.hitsel[0] != 0 {
            SEL.lcmd = CMD_SAY_HITSEL;
        }

        let cs = PLAYER_STATE.csprite;
        let bs = SEL.butsel;
        if INPUT.vk_item != 0 && bs == BUT_GLD && (SPR_GOLD_BEG..=SPR_GOLD_END).contains(&cs) {
            SEL.lcmd = CMD_DROP_GOLD;
        }
        if INPUT.vk_item == 0 && bs == BUT_GLD && (SPR_GOLD_BEG..=SPR_GOLD_END).contains(&cs) {
            SEL.takegold = CON.cprice;
            SEL.lcmd = CMD_TAKE_GOLD;
        }
        if INPUT.vk_item == 0 && bs == BUT_GLD && cs == 0 {
            SEL.takegold = 0;
            SEL.lcmd = CMD_TAKE_GOLD;
        }
        if INPUT.vk_item != 0 && bs == BUT_JNK {
            SEL.lcmd = CMD_JUNK_ITEM;
        }

        if (BUT_MOD_WALK0..=BUT_MOD_WALK2).contains(&bs) {
            SEL.lcmd = CMD_SPEED0 + bs - BUT_MOD_WALK0;
        }
        if (BUT_MOD_COMB0..=BUT_MOD_COMB2).contains(&bs) {
            SEL.lcmd = CMD_COMBAT0 + bs - BUT_MOD_COMB0;
        }

        if SEL.butsel == BUT_HELP_MISC {
            SEL.lcmd = CMD_HELP_MISC;
        }
        if SEL.butsel == BUT_HELP_PREV {
            SEL.lcmd = CMD_HELP_PREV;
        }
        if SEL.butsel == BUT_HELP_NEXT {
            SEL.lcmd = CMD_HELP_NEXT;
        }
        if SEL.butsel == BUT_HELP_CLOSE {
            SEL.lcmd = CMD_HELP_CLOSE;
        }
        if SEL.butsel == BUT_EXIT {
            SEL.lcmd = CMD_EXIT;
        }
        if SEL.butsel == BUT_HELP {
            SEL.lcmd = CMD_HELP;
        }
        if SEL.butsel == BUT_QUEST {
            SEL.lcmd = CMD_QUEST;
        }
        if SEL.butsel == BUT_NOLOOK {
            SEL.lcmd = CMD_NOLOOK;
        }
    }

    // set SEL.rcmd
    SEL.rcmd = CMD_NONE;
    SEL.skl_look_sel = get_skl_look(INPUT.mousex, INPUT.mousey);
    if CON.cnt == 0 && SEL.skl_look_sel != -1 {
        SEL.rcmd = CMD_SKL_LOOK;
    } else if INPUT.vk_spell == 0 {
        if SEL.mapsel != -1 {
            SEL.rcmd = CMD_MAP_LOOK;
        }
        if SEL.itmsel != -1 {
            SEL.rcmd = CMD_ITM_LOOK;
        }
        if SEL.chrsel != -1 {
            SEL.rcmd = CMD_CHR_LOOK;
        }
        if SEL.invsel != -1 {
            SEL.rcmd = CMD_INV_LOOK;
        }
        if SEL.weasel != -1 {
            SEL.rcmd = CMD_WEA_LOOK;
        }
        if SEL.consel != -1 {
            SEL.rcmd = CMD_CON_LOOK;
        }
        if SEL.splsel != -1 {
            SEL.rcmd = CMD_SPL_SET_R;
        }
    } else {
        if SEL.mapsel != -1 {
            SEL.rcmd = CMD_MAP_CAST_R;
        }
        if SEL.itmsel != -1 {
            SEL.rcmd = CMD_ITM_CAST_R;
        }
        if SEL.chrsel != -1 {
            SEL.rcmd = CMD_CHR_CAST_R;
        }
        if SEL.splsel != -1 {
            SEL.rcmd = CMD_SPL_SET_R;
        }
    }

    if INPUT.vk_rbut != 0 {
        set_cmd_cursor(SEL.rcmd);
    } else {
        set_cmd_cursor(SEL.lcmd);
    }
}

pub fn insert_text() {
    unsafe {
        if INPUT.vk_shift == 0 {
            return;
        }
    }
    let Some(text) = platform::read_clipboard_text() else {
        return;
    };
    for ch in text.chars() {
        let code = ch as u32;
        if (32..=126).contains(&code) || (160..=255).contains(&code) {
            cmd_proc(code as i32);
        }
    }
}

pub fn gui_keyproc(mut wparam: i32) -> bool {
    unsafe {
        match wparam {
            VK_ESCAPE => {
                if RENDER_CFG.modern_hud != 0 {
                    if POPUP_STATE.show_color != 0 {
                        POPUP_STATE.show_color = 0;
                        return true;
                    }
                    if POPUP_STATE.teleporter != 0 {
                        POPUP_STATE.teleporter = 0;
                        return true;
                    }
                    if POPUP_STATE.show_tutor != 0 {
                        POPUP_STATE.show_tutor = 0;
                        return true;
                    }
                    if GUI_PANEL.show_look != 0 {
                        GUI_PANEL.show_look = 0;
                        return true;
                    }
                    if GUI_PANEL.display_help != 0 || GUI_PANEL.display_quest != 0 {
                        GUI_PANEL.display_help = 0;
                        GUI_PANEL.display_quest = 0;
                        return true;
                    }
                }
                cmd_stop();
                GUI_PANEL.show_look = 0;
                PLAYER_STATE.display_gfx = 0;
                POPUP_STATE.teleporter = 0;
                POPUP_STATE.show_tutor = 0;
                GUI_PANEL.display_help = 0;
                GUI_PANEL.display_quest = 0;
                POPUP_STATE.show_color = 0;
                TARGET_LOCK.kind = 0;
                TARGET_LOCK.cn = 0;
                RENDER_CFG.drawer_mode = 0;
                RENDER_CFG.chat_focused = 0;
                true
            }
            VK_F1 => {
                if GUI_RT.fkeyitem[0] != 0 {
                    exec_cmd(CMD_USE_FKEYITEM, 0);
                }
                true
            }
            VK_F2 => {
                if GUI_RT.fkeyitem[1] != 0 {
                    exec_cmd(CMD_USE_FKEYITEM, 1);
                }
                true
            }
            VK_F3 => {
                if GUI_RT.fkeyitem[2] != 0 {
                    exec_cmd(CMD_USE_FKEYITEM, 2);
                }
                true
            }
            VK_F4 => {
                if GUI_RT.fkeyitem[3] != 0 {
                    exec_cmd(CMD_USE_FKEYITEM, 3);
                }
                true
            }
            VK_F5 => {
                cmd_speed(1);
                true
            }
            VK_F6 => {
                cmd_speed(0);
                true
            }
            VK_F7 => {
                cmd_speed(2);
                true
            }
            VK_F8 => {
                GUI_CFG.nocut ^= 1;
                true
            }
            VK_F9 => {
                if GUI_PANEL.display_quest != 0 {
                    GUI_PANEL.display_quest = 0;
                } else {
                    GUI_PANEL.display_help = 0;
                    GUI_PANEL.display_quest = 1;
                }
                true
            }
            VK_F10 => {
                GUI_CFG.display_vc ^= 1;
                true
            }
            VK_F11 => {
                if GUI_PANEL.display_help != 0 {
                    GUI_PANEL.display_help = 0;
                } else {
                    GUI_PANEL.display_quest = 0;
                    GUI_PANEL.display_help = 1;
                }
                true
            }
            VK_F12 => {
                APP.quit = 1;
                true
            }
            VK_RETURN => {
                if RENDER_CFG.modern_hud != 0
                    && POPUP_STATE.show_color != 0
                    && RENDER_CFG.chat_focused == 0
                    && crate::gui::cmd::CMD_STATE.cmdline[0] == 0
                {
                    crate::gui::popups::cmd_color(8);
                    return true;
                }
                cmd_proc(CMD_RETURN);
                true
            }
            VK_DELETE => {
                cmd_proc(CMD_DELETE);
                true
            }
            VK_BACK => {
                cmd_proc(CMD_BACK);
                true
            }
            VK_LEFT => {
                cmd_proc(CMD_LEFT);
                true
            }
            VK_RIGHT => {
                cmd_proc(CMD_RIGHT);
                true
            }
            VK_HOME => {
                cmd_proc(CMD_HOME);
                true
            }
            VK_END => {
                cmd_proc(CMD_END);
                true
            }
            VK_UP => {
                cmd_proc(CMD_UP);
                true
            }
            VK_DOWN => {
                cmd_proc(CMD_DOWN);
                true
            }
            VK_INSERT => {
                insert_text();
                true
            }
            VK_PRIOR => {
                dd_text_pageup();
                true
            }
            VK_NEXT => {
                dd_text_pagedown();
                true
            }
            _ => {
                if (VK_NUMPAD0..=VK_NUMPAD9).contains(&wparam) {
                    wparam = wparam - 96 + b'0' as i32;
                }
                if !((b'0' as i32..=b'9' as i32).contains(&wparam)
                    || (b'A' as i32..=b'Z' as i32).contains(&wparam))
                {
                    return false;
                }
                if INPUT.vk_item == 0 && INPUT.vk_char == 0 && INPUT.vk_spell == 0 {
                    return false;
                }
                let n = (max_keytab as usize).min(30);
                let kts = &mut *(&raw mut keytab);
                for kt in kts.iter_mut().take(n) {
                    if kt.keycode != wparam && kt.userdef != wparam {
                        continue;
                    }
                    if (kt.vk_item != 0) != (INPUT.vk_item != 0) {
                        continue;
                    }
                    if (kt.vk_char != 0) != (INPUT.vk_char != 0) {
                        continue;
                    }
                    if (kt.vk_spell != 0) != (INPUT.vk_spell != 0) {
                        continue;
                    }
                    if kt.cl_spell != 0 {
                        match kt.tgt {
                            TGT_MAP => exec_cmd(CMD_MAP_CAST_K, kt.cl_spell),
                            TGT_CHR => exec_cmd(CMD_CHR_CAST_K, kt.cl_spell),
                            TGT_SLF => exec_cmd(CMD_SLF_CAST_K, kt.cl_spell),
                            _ => return true,
                        }
                        kt.usetime = GUI_RT.now;
                    }
                    return true;
                }
                false
            }
        }
    }
}
