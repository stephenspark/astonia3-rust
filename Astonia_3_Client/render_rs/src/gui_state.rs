//! Remaining GUI globals, cursor management, input state, clipboard paste, and keyboard dispatch.
//! Direct ABI-compatible port of lines 49-1009 of `Astonia_3_Client/moac/gui.c`.

use std::ffi::{c_char, c_void};
use std::io::Write;
use std::ptr;

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, SetCursor, SetWindowTextA, HCURSOR,
};

extern "system" {
    fn MessageBeep(utype: u32) -> i32;
}

use crate::dd_text::{dd_text_pagedown, dd_text_pageup};
use crate::dd_win::{dd_window_to_logical, x_offset, y_offset, XRES, YRES};
use crate::gui_actions::exec_cmd;
use crate::gui_cmd::cmd_proc;
use crate::gui_layout::{gui_get_modern_drawer_rects, CBut, CDot};
use crate::gui_math::set_mapadd;
use crate::gui_panels::{CKeyTab, CSklTab, CSpecialTab};
use crate::gui_pick::{
    get_near_button, get_near_char, get_near_ground, get_near_item, get_skl_look,
    is_fkey_use_item, set_button_flags, set_conoff, set_skloff, set_skltab,
};
use crate::gui_popups::{get_color, get_teleport, show_color, show_tutor, teleporter};
use crate::net::{
    con_cnt, con_type, container, cprice, csprite, gold, item, map, originx, originy, player,
    target_port, target_server, tick,
};

// Constants matching `gui.c` / `gui.h` / `client.h` / `sprite.h`
pub const MAXHELP: i32 = 24;
pub const MAPDX: usize = 35;
pub const MAPDY: usize = 35;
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

const CF_TEXT: u32 = 1;

const VK_BACK: i32 = 0x08;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_MENU: i32 = 0x12;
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
    vki: i32,
    vkc: i32,
    vks: i32,
    name: &[u8],
    tgt: i32,
    cl_spell: i32,
    skill: i32,
) -> CKeyTab {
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

const fn make_special(
    name: *const u8,
    shift_over: i32,
    control_over: i32,
    spell: i32,
    target: i32,
    req: i32,
) -> CSpecialTab {
    CSpecialTab {
        name: name as *mut c_char,
        shift_over,
        control_over,
        spell,
        target,
        req,
    }
}

// Exported globals previously owned by `gui.c`
#[no_mangle]
pub static mut skip: i32 = 1;
#[no_mangle]
pub static mut idle: i32 = 0;
#[no_mangle]
pub static mut tota: i32 = 1;
#[no_mangle]
pub static mut frames: i32 = 0;
#[no_mangle]
pub static mut winxres: i32 = 0;
#[no_mangle]
pub static mut winyres: i32 = 0;

#[no_mangle]
pub static mut display_vc: i32 = 0;
#[no_mangle]
pub static mut playersprite_override: i32 = 0;
#[no_mangle]
pub static mut lightquality: i32 = 0;
#[no_mangle]
pub static mut nocut: i32 = 0;
#[no_mangle]
pub static mut allcut: i32 = 0;

#[no_mangle]
pub static mut update_skltab: i32 = 0;
#[no_mangle]
pub static mut show_look: i32 = 0;
#[no_mangle]
pub static mut display_help: i32 = 0;
#[no_mangle]
pub static mut display_quest: i32 = 0;

#[no_mangle]
pub static mut healthcolor: u16 = 0;
#[no_mangle]
pub static mut manacolor: u16 = 0;
#[no_mangle]
pub static mut endurancecolor: u16 = 0;
#[no_mangle]
pub static mut shieldcolor: u16 = 0;
#[no_mangle]
pub static mut whitecolor: u16 = 0;
#[no_mangle]
pub static mut lightgraycolor: u16 = 0;
#[no_mangle]
pub static mut graycolor: u16 = 0;
#[no_mangle]
pub static mut darkgraycolor: u16 = 0;
#[no_mangle]
pub static mut blackcolor: u16 = 0;
#[no_mangle]
pub static mut lightredcolor: u16 = 0;
#[no_mangle]
pub static mut redcolor: u16 = 0;
#[no_mangle]
pub static mut darkredcolor: u16 = 0;
#[no_mangle]
pub static mut lightgreencolor: u16 = 0;
#[no_mangle]
pub static mut greencolor: u16 = 0;
#[no_mangle]
pub static mut darkgreencolor: u16 = 0;
#[no_mangle]
pub static mut lightbluecolor: u16 = 0;
#[no_mangle]
pub static mut bluecolor: u16 = 0;
#[no_mangle]
pub static mut darkbluecolor: u16 = 0;
#[no_mangle]
pub static mut textcolor: u16 = 0;
#[no_mangle]
pub static mut lightorangecolor: u16 = 0;
#[no_mangle]
pub static mut orangecolor: u16 = 0;
#[no_mangle]
pub static mut darkorangecolor: u16 = 0;

#[no_mangle]
pub static mut now: u32 = 0;

#[no_mangle]
pub static mut c_only: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_take: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_drop: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_attack: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_raise: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_give: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_use: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_usewith: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_swap: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_sell: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_buy: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_look: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_set: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_spell: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_pix: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_say: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_junk: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut c_get: HCURSOR = ptr::null_mut();
#[no_mangle]
pub static mut cur_cursor: HCURSOR = ptr::null_mut();

#[no_mangle]
pub static mut mousex: i32 = 0;
#[no_mangle]
pub static mut mousey: i32 = 0;
#[no_mangle]
pub static mut vk_shift: i32 = 0;
#[no_mangle]
pub static mut vk_control: i32 = 0;
#[no_mangle]
pub static mut vk_alt: i32 = 0;
#[no_mangle]
pub static mut vk_rbut: i32 = 0;
#[no_mangle]
pub static mut vk_lbut: i32 = 0;
#[no_mangle]
pub static mut shift_override: i32 = 0;
#[no_mangle]
pub static mut control_override: i32 = 0;
#[no_mangle]
pub static mut mousedx: i32 = 0;
#[no_mangle]
pub static mut mousedy: i32 = 0;
#[no_mangle]
pub static mut vk_item: i32 = 0;
#[no_mangle]
pub static mut vk_char: i32 = 0;
#[no_mangle]
pub static mut vk_spell: i32 = 0;

#[no_mangle]
pub static mut vk_special: i32 = 0;
#[no_mangle]
pub static mut vk_special_time: i32 = 0;

#[no_mangle]
pub static mut dot: *mut CDot = ptr::null_mut();
#[no_mangle]
pub static mut but: *mut CBut = ptr::null_mut();

#[no_mangle]
pub static mut weatab: [i32; 12] = [9, 6, 8, 11, 0, 1, 2, 4, 5, 3, 7, 10];
#[no_mangle]
pub static mut weaname: [[u8; 32]; 12] = [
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

#[no_mangle]
pub static mut keytab: [CKeyTab; 30] = [
    make_keytab(b'1' as i32, 0, 1, 0, b"FIREBALL", TGT_CHR, CL_FIREBALL, V_FIREBALL),
    make_keytab(b'2' as i32, 0, 1, 0, b"LIGHTNINGBALL", TGT_CHR, CL_BALL, V_FLASH),
    make_keytab(b'3' as i32, 0, 1, 0, b"FLASH", TGT_SLF, CL_FLASH, V_FLASH),
    make_keytab(b'4' as i32, 0, 1, 0, b"FREEZE", TGT_SLF, CL_FREEZE, V_FREEZE),
    make_keytab(b'5' as i32, 0, 1, 0, b"SHIELD", TGT_SLF, CL_MAGICSHIELD, V_MAGICSHIELD),
    make_keytab(b'6' as i32, 0, 1, 0, b"BLESS", TGT_CHR, CL_BLESS, V_BLESS),
    make_keytab(b'7' as i32, 0, 1, 0, b"HEAL", TGT_CHR, CL_HEAL, V_HEAL),
    make_keytab(b'8' as i32, 0, 1, 0, b"WARCRY", TGT_SLF, CL_WARCRY, V_WARCRY),
    make_keytab(b'9' as i32, 0, 1, 0, b"PULSE", TGT_SLF, CL_PULSE, V_PULSE),
    make_keytab(b'0' as i32, 0, 1, 0, b"FIRERING", TGT_SLF, CL_FIREBALL, V_FIREBALL),
    make_keytab(b'1' as i32, 0, 1, 1, b"FIREBALL", TGT_CHR, CL_FIREBALL, V_FIREBALL),
    make_keytab(b'2' as i32, 0, 1, 1, b"LIGHTNINGBALL", TGT_CHR, CL_BALL, V_FLASH),
    make_keytab(b'3' as i32, 0, 1, 1, b"FLASH", TGT_SLF, CL_FLASH, V_FLASH),
    make_keytab(b'4' as i32, 0, 1, 1, b"FREEZE", TGT_SLF, CL_FREEZE, V_FREEZE),
    make_keytab(b'5' as i32, 0, 1, 1, b"SHIELD", TGT_SLF, CL_MAGICSHIELD, V_MAGICSHIELD),
    make_keytab(b'6' as i32, 0, 1, 1, b"BLESS", TGT_CHR, CL_BLESS, V_BLESS),
    make_keytab(b'7' as i32, 0, 1, 1, b"HEAL", TGT_CHR, CL_HEAL, V_HEAL),
    make_keytab(b'8' as i32, 0, 1, 1, b"WARCRY", TGT_SLF, CL_WARCRY, V_WARCRY),
    make_keytab(b'9' as i32, 0, 1, 1, b"PULSE", TGT_SLF, CL_PULSE, V_PULSE),
    make_keytab(b'0' as i32, 0, 1, 1, b"FIRERING", TGT_SLF, CL_FIREBALL, V_FIREBALL),
    make_keytab(b'1' as i32, 0, 0, 1, b"FIREBALL", TGT_MAP, CL_FIREBALL, V_FIREBALL),
    make_keytab(b'2' as i32, 0, 0, 1, b"LIGHTNINGBALL", TGT_MAP, CL_BALL, V_FLASH),
    make_keytab(b'3' as i32, 0, 0, 1, b"FLASH", TGT_SLF, CL_FLASH, V_FLASH),
    make_keytab(b'4' as i32, 0, 0, 1, b"FREEZE", TGT_SLF, CL_FREEZE, V_FREEZE),
    make_keytab(b'5' as i32, 0, 0, 1, b"SHIELD", TGT_SLF, CL_MAGICSHIELD, V_MAGICSHIELD),
    make_keytab(b'6' as i32, 0, 0, 1, b"BLESS SELF", TGT_SLF, CL_BLESS, V_BLESS),
    make_keytab(b'7' as i32, 0, 0, 1, b"HEAL SELF", TGT_SLF, CL_HEAL, V_HEAL),
    make_keytab(b'8' as i32, 0, 0, 1, b"WARCRY", TGT_SLF, CL_WARCRY, V_WARCRY),
    make_keytab(b'9' as i32, 0, 0, 1, b"PULSE", TGT_SLF, CL_PULSE, V_PULSE),
    make_keytab(b'0' as i32, 0, 0, 1, b"FIRERING", TGT_SLF, CL_FIREBALL, V_FIREBALL),
];
#[no_mangle]
pub static mut max_keytab: i32 = 30;

#[no_mangle]
pub static mut special_tab: [CSpecialTab; 17] = [
    make_special(b"Walk\0".as_ptr(), 0, 0, 0, 0, 0),
    make_special(b"Use/Take\0".as_ptr(), 1, 0, 0, 0, 0),
    make_special(b"Attack/Give\0".as_ptr(), 0, 1, 0, 0, 0),
    make_special(b"Warcry\0".as_ptr(), 0, 0, CL_WARCRY, TGT_SLF, V_WARCRY),
    make_special(b"Pulse\0".as_ptr(), 0, 0, CL_PULSE, TGT_SLF, V_PULSE),
    make_special(b"Fireball-CHAR\0".as_ptr(), 0, 1, CL_FIREBALL, TGT_CHR, V_FIREBALL),
    make_special(b"Fireball-MAP\0".as_ptr(), 0, 0, CL_FIREBALL, TGT_MAP, V_FIREBALL),
    make_special(b"Firering\0".as_ptr(), 0, 0, CL_FIREBALL, TGT_SLF, V_FIREBALL),
    make_special(b"LBall-CHAR\0".as_ptr(), 0, 1, CL_BALL, TGT_CHR, V_FLASH),
    make_special(b"LBall-MAP\0".as_ptr(), 0, 0, CL_BALL, TGT_MAP, V_FLASH),
    make_special(b"Flash\0".as_ptr(), 0, 0, CL_FLASH, TGT_SLF, V_FLASH),
    make_special(b"Freeze\0".as_ptr(), 0, 0, CL_FREEZE, TGT_SLF, V_FREEZE),
    make_special(b"Shield\0".as_ptr(), 0, 0, CL_MAGICSHIELD, TGT_SLF, V_MAGICSHIELD),
    make_special(b"Bless-SELF\0".as_ptr(), 0, 0, CL_BLESS, TGT_SLF, V_BLESS),
    make_special(b"Bless-CHAR\0".as_ptr(), 0, 1, CL_BLESS, TGT_CHR, V_BLESS),
    make_special(b"Heal-SELF\0".as_ptr(), 0, 0, CL_HEAL, TGT_SLF, V_HEAL),
    make_special(b"Heal-CHAR\0".as_ptr(), 0, 1, CL_HEAL, TGT_CHR, V_HEAL),
];
#[no_mangle]
pub static mut max_special: i32 = 17;

#[no_mangle]
pub static mut fkeyitem: [i32; 4] = [0; 4];

#[no_mangle]
pub static mut plrmn: i32 = 0;

#[no_mangle]
pub static mut mapsel: i32 = 0;
#[no_mangle]
pub static mut itmsel: i32 = 0;
#[no_mangle]
pub static mut chrsel: i32 = 0;
#[no_mangle]
pub static mut invsel: i32 = 0;
#[no_mangle]
pub static mut weasel: i32 = 0;
#[no_mangle]
pub static mut consel: i32 = 0;
#[no_mangle]
pub static mut splsel: i32 = 0;
#[no_mangle]
pub static mut sklsel: i32 = 0;
#[no_mangle]
pub static mut butsel: i32 = 0;
#[no_mangle]
pub static mut telsel: i32 = 0;
#[no_mangle]
pub static mut helpsel: i32 = 0;
#[no_mangle]
pub static mut questsel: i32 = 0;
#[no_mangle]
pub static mut colsel: i32 = 0;
#[no_mangle]
pub static mut skl_look_sel: i32 = 0;

#[no_mangle]
pub static mut capbut: i32 = -1;
#[no_mangle]
pub static mut takegold: i32 = 0;
#[no_mangle]
pub static mut hitsel: [u8; 256] = [0u8; 256];

#[no_mangle]
pub static mut skltab: *mut CSklTab = ptr::null_mut();
#[no_mangle]
pub static mut skltab_max: i32 = 0;
#[no_mangle]
pub static mut skltab_cnt: i32 = 0;

#[no_mangle]
pub static mut invoff: i32 = 0;
#[no_mangle]
pub static mut max_invoff: i32 = 0;
#[no_mangle]
pub static mut conoff: i32 = 0;
#[no_mangle]
pub static mut max_conoff: i32 = 0;
#[no_mangle]
pub static mut skloff: i32 = 0;
#[no_mangle]
pub static mut max_skloff: i32 = 0;

#[no_mangle]
pub static mut lcmd: i32 = 0;
#[no_mangle]
pub static mut rcmd: i32 = 0;
#[no_mangle]
pub static mut curspell_l: i32 = 4;
#[no_mangle]
pub static mut curspell_r: i32 = 6;

static mut OLDCONCNT: i32 = 0;
static mut TITLE_CACHE: [u8; 256] = [0u8; 256];

extern "C" {
    static mainwnd: HWND;
    static mut quit: i32;
    static mut display_gfx: i32;

    static mut hd_lock_type: i32;
    static mut hd_lock_cn: u32;
    static mut hd_drawer_mode: i32;
    static mut hd_chat_focused: i32;
    static hd_modern_hud: i32;
    static hd_widescreen: i32;
    static hd_plr_fxadd: f32;
    static hd_plr_fyadd: f32;

    fn set_map_values(cmap: *mut c_void, attick: i32);
    fn cmd_stop();
    fn cmd_speed(mode: i32);
    fn hd_set_cam_subpixel(fx: f32, fy: f32);
    fn hd_set_cam_world_pos(wx: f32, wy: f32);
    fn hd_overlay_captures_mouse(x: i32, y: i32) -> i32;
    fn hd_unproject_world(sx: i32, sy: i32, wx: *mut i32, wy: *mut i32);
}

#[inline]
fn mapmn(x: usize, y: usize) -> usize {
    x + y * MAPDX
}

#[no_mangle]
pub extern "C" fn gui_is_alt_down() -> i32 {
    unsafe {
        if GetForegroundWindow() == mainwnd && (GetKeyState(VK_MENU) as u16 & 0x8000) != 0 {
            1
        } else {
            0
        }
    }
}

pub unsafe fn set_cmd_cursor(cmd: i32) {
    let cursor = match cmd {
        CMD_MAP_MOVE => c_only,
        CMD_MAP_DROP | CMD_INV_DROP | CMD_WEA_DROP | CMD_CON_DROP | CMD_CON_FASTDROP
        | CMD_DROP_GOLD => c_drop,
        CMD_ITM_TAKE | CMD_INV_TAKE | CMD_WEA_TAKE | CMD_CON_TAKE | CMD_CON_FASTTAKE
        | CMD_TAKE_GOLD | CMD_TELEPORT => c_take,
        CMD_ITM_USE | CMD_INV_USE | CMD_WEA_USE | CMD_HELP_NEXT | CMD_HELP_PREV
        | CMD_HELP_CLOSE | CMD_HELP | CMD_QUEST | CMD_EXIT | CMD_NOLOOK | CMD_COLOR => c_use,
        CMD_ITM_USE_WITH | CMD_INV_USE_WITH | CMD_WEA_USE_WITH => c_usewith,
        CMD_CHR_ATTACK => c_attack,
        CMD_CHR_GIVE => c_give,
        CMD_INV_SWAP | CMD_WEA_SWAP | CMD_CON_SWAP => c_swap,
        CMD_CON_BUY | CMD_CON_FASTBUY => c_buy,
        CMD_CON_SELL | CMD_CON_FASTSELL => c_sell,
        CMD_MAP_LOOK | CMD_ITM_LOOK | CMD_CHR_LOOK | CMD_INV_LOOK | CMD_WEA_LOOK
        | CMD_CON_LOOK => c_look,
        CMD_MAP_CAST_L | CMD_ITM_CAST_L | CMD_CHR_CAST_L | CMD_MAP_CAST_R | CMD_ITM_CAST_R
        | CMD_CHR_CAST_R => c_spell,
        CMD_SPL_SET_L | CMD_SPL_SET_R | CMD_SPEED0 | CMD_SPEED1 | CMD_SPEED2 | CMD_COMBAT0
        | CMD_COMBAT1 | CMD_COMBAT2 => c_set,
        CMD_SKL_RAISE => c_raise,
        CMD_SAY_HITSEL => c_say,
        CMD_JUNK_ITEM => c_junk,
        CMD_HELP_MISC => {
            if helpsel != -1 || questsel != -1 {
                c_use
            } else {
                c_only
            }
        }
        _ => c_only,
    };

    if cur_cursor != cursor {
        SetCursor(cursor);
        cur_cursor = cursor;
    }
}

#[no_mangle]
pub extern "C" fn set_cmd_key_states() {
    unsafe {
        vk_shift = ((GetAsyncKeyState(VK_SHIFT) as i32) & 0x8000) | shift_override;
        vk_control = ((GetAsyncKeyState(VK_CONTROL) as i32) & 0x8000) | control_override;
        vk_alt = (GetAsyncKeyState(VK_MENU) as i32) & 0x8000;

        vk_char = vk_control;
        vk_item = vk_shift;
        vk_spell = vk_alt;

        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        ScreenToClient(mainwnd, &mut p);
        dd_window_to_logical(p.x, p.y, &mut p.x, &mut p.y);
        mousex = p.x - x_offset;
        mousey = p.y - y_offset;
    }
}

pub unsafe fn set_cmd_states() {
    set_cmd_key_states();
    set_map_values((&raw mut map) as *mut c_void, tick);

    let cmn = mapmn(MAPDX / 2, MAPDY / 2);
    let xadd = map[cmn].xadd as i32;
    let yadd = map[cmn].yadd as i32;
    set_mapadd(-xadd, -yadd);
    hd_set_cam_subpixel(-(hd_plr_fxadd - xadd as f32), -(hd_plr_fyadd - yadd as f32));
    hd_set_cam_world_pos(
        (originx - originy) as f32 * 20.0 + hd_plr_fxadd,
        (originx + originy) as f32 * 10.0 + hd_plr_fyadd,
    );

    if update_skltab != 0 {
        set_skltab();
        update_skltab = 0;
    }
    if OLDCONCNT != con_cnt {
        conoff = 0;
        max_conoff = (con_cnt / CONDX) - CONDY;
        OLDCONCNT = con_cnt;
        set_conoff(0, conoff);
        set_skloff(0, skloff);
    }
    max_invoff = ((INVENTORYSIZE as i32 - 30) / INVDX) - INVDY;
    set_button_flags();

    plrmn = cmn as i32;

    let cn = map[cmn].cn as usize;
    let name_bytes: &[u8] = if cn != 0 && cn < 4096 && player[cn].name[0] != 0 {
        let raw = &player[cn].name;
        let len = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        &raw[..len]
    } else {
        b"Someone"
    };
    let name_str = std::str::from_utf8(name_bytes).unwrap_or("Someone");

    let srv = target_server as u32;
    let port = target_port as u32;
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
    if TITLE_CACHE[..=len] != buf[..=len] {
        SetWindowTextA(mainwnd, buf.as_ptr());
        TITLE_CACHE = buf;
    }

    fkeyitem = [0; 4];
    for i in 30..INVENTORYSIZE {
        let c = (i - 2) % 4;
        if fkeyitem[c] == 0 && is_fkey_use_item(i as i32) != 0 {
            fkeyitem[c] = i as i32;
        }
    }

    if capbut != -1 {
        if capbut == BUT_GLD {
            let sign = if mousedy <= 0 { 1 } else { -1 };
            takegold += (mousedy / 2) * (mousedy / 2) * sign;
            if takegold < 0 {
                takegold = 0;
            }
            if takegold > gold {
                takegold = gold;
            }
            mousedy = 0;
        }
        return;
    }

    butsel = -1;
    mapsel = -1;
    itmsel = -1;
    chrsel = -1;
    invsel = -1;
    weasel = -1;
    consel = -1;
    splsel = -1;
    sklsel = -1;
    telsel = -1;
    helpsel = -1;
    colsel = -1;
    skl_look_sel = -1;
    questsel = -1;

    if hd_overlay_captures_mouse(mousex + x_offset, mousey + y_offset) != 0 {
        lcmd = CMD_NONE;
        rcmd = CMD_NONE;
        set_cmd_cursor(CMD_NONE);
        return;
    }

    telsel = get_teleport(mousex, mousey);
    if telsel != -1 {
        butsel = BUT_TEL;
    }

    colsel = get_color(mousex, mousey);
    if colsel != -1 {
        butsel = BUT_COLOR;
    }

    if (display_help != 0 || display_quest != 0) && butsel == -1 {
        if mousex >= 0 && mousex <= 222 && mousey >= 40 && mousey <= 434 {
            butsel = BUT_HELP_MISC;

            if display_help == 1
                && mousex >= 7
                && mousex <= 136
                && mousey >= 234
                && mousey <= 234 + MAXHELP * 10
            {
                helpsel = (mousey - 234) / 10 + 2;
                if mousex > 110 {
                    helpsel += 12;
                }
                if helpsel < 2 || helpsel > MAXHELP {
                    helpsel = -1;
                }
            }

            if display_quest != 0 && mousex >= 165 && mousex <= 199 {
                let tmp = (mousey - 55) / 40;
                let y = tmp * 40 + 55;
                if (0..=8).contains(&tmp) && mousey >= y && mousey <= y + 10 {
                    questsel = tmp;
                }
            }
        }
        if mousex >= 177 && mousex <= 196 && mousey >= 418 && mousey <= 425 {
            butsel = BUT_HELP_PREV;
        }
        if mousex >= 200 && mousex <= 219 && mousey >= 418 && mousey <= 425 {
            butsel = BUT_HELP_NEXT;
        }
        if mousex >= 211 && mousex <= 218 && mousey >= 43 && mousey <= 50 {
            butsel = BUT_HELP_CLOSE;
        }
    }

    {
        let top_my = mousey + y_offset;
        let mut in_modern_drawer = false;
        if hd_modern_hud == 0 {
            if mousex >= 704 && mousex <= 739 && (22..=30).contains(&top_my) {
                butsel = BUT_HELP;
            }
            if mousex >= 741 && mousex <= 775 && (22..=30).contains(&top_my) {
                butsel = BUT_QUEST;
            }
            if mousex >= 704 && mousex <= 723 && (7..=18).contains(&top_my) {
                butsel = BUT_EXIT;
            }
        } else {
            let (mut bx0, mut by0, mut bx1, mut by1) = (0, 0, 0, 0);
            let (mut cx0, mut cy0, mut cx1, mut cy1) = (0, 0, 0, 0);
            let (mut sx0, mut sy0, mut sx1, mut sy1) = (0, 0, 0, 0);
            gui_get_modern_drawer_rects(
                &mut bx0, &mut by0, &mut bx1, &mut by1, &mut cx0, &mut cy0, &mut cx1, &mut cy1,
                &mut sx0, &mut sy0, &mut sx1, &mut sy1,
            );
            if (hd_drawer_mode == 1 || con_cnt > 0)
                && mousex >= bx0
                && mousex <= bx1
                && mousey >= by0
                && mousey <= by1
            {
                in_modern_drawer = true;
            }
            if con_cnt > 0 && mousex >= cx0 && mousex <= cx1 && mousey >= cy0 && mousey <= cy1 {
                in_modern_drawer = true;
            }
            if con_cnt == 0
                && hd_drawer_mode == 2
                && mousex >= sx0
                && mousex <= sx1
                && mousey >= sy0
                && mousey <= sy1
            {
                in_modern_drawer = true;
            }
        }
        let mx = mousex;
        let my = mousey;
        if show_look != 0 && (643..=650).contains(&mx) && (53..=60).contains(&my) {
            butsel = BUT_NOLOOK;
        }

        let hit_map = if hd_modern_hud != 0 {
            !in_modern_drawer
                && mousex >= -x_offset
                && mousex < XRES - x_offset
                && mousey >= -y_offset
                && mousey < YRES - y_offset
        } else if hd_widescreen == 0 {
            !dot.is_null()
                && mousex >= (*dot.add(DOT_MTL)).x
                && mousey >= (*dot.add(DOT_MTL)).y
                && mousex < (*dot.add(DOT_MBR)).x
                && mousey < (*dot.add(DOT_MBR)).y
        } else {
            let mx = mousex;
            mousex >= -x_offset
                && mousex < XRES - x_offset
                && mousey >= -y_offset
                && mousey < 600
                && !((0..800).contains(&mx) && (top_my < 39 || mousey >= 437))
        };

        if hitsel[0] == 0 && butsel == -1 && hit_map {
            let mut wmx = mousex;
            let mut wmy = mousey;
            hd_unproject_world(mousex, mousey, &mut wmx, &mut wmy);
            if vk_char != 0 {
                chrsel = get_near_char(wmx, wmy);
            }
            if chrsel == -1 && vk_item != 0 {
                itmsel = get_near_item(wmx, wmy, CMF_USE | CMF_TAKE, csprite as i32);
            }
            if chrsel == -1 && itmsel == -1 && vk_char == 0 && (vk_item == 0 || csprite != 0) {
                mapsel = get_near_ground(wmx, wmy);
            }
            if mapsel != -1 || itmsel != -1 || chrsel != -1 {
                butsel = BUT_MAP;
            }
        }
    }

    if hitsel[0] == 0 && butsel == -1 && (hd_modern_hud == 0 || hd_drawer_mode != 0 || con_cnt > 0)
    {
        butsel = get_near_button(mousex, mousey);
        let bs = butsel;
        if hd_modern_hud != 0 && bs != -1 {
            let mut allow = false;
            if (hd_drawer_mode == 1 || con_cnt > 0) && (BUT_WEA_BEG..=BUT_WEA_END).contains(&bs)
            {
                allow = true;
            }
            if (hd_drawer_mode == 1 || con_cnt > 0)
                && ((BUT_INV_BEG..=BUT_INV_END).contains(&bs)
                    || bs == BUT_GLD
                    || bs == BUT_JNK
                    || bs == BUT_SCR_UP
                    || bs == BUT_SCR_TR
                    || bs == BUT_SCR_DW)
            {
                allow = true;
            }
            if con_cnt > 0
                && ((BUT_CON_BEG..=BUT_CON_END).contains(&bs)
                    || bs == BUT_SCL_UP
                    || bs == BUT_SCL_TR
                    || bs == BUT_SCL_DW)
            {
                allow = true;
            }
            if con_cnt == 0
                && hd_drawer_mode == 2
                && ((BUT_SKL_BEG..=BUT_SKL_END).contains(&bs)
                    || bs == BUT_SCL_UP
                    || bs == BUT_SCL_TR
                    || bs == BUT_SCL_DW)
            {
                allow = true;
            }
            if !allow {
                butsel = -1;
            }
        }

        let bs = butsel;
        if (BUT_INV_BEG..=BUT_INV_END).contains(&bs) {
            invsel = 30 + invoff * INVDX + bs - BUT_INV_BEG;
        } else if (BUT_WEA_BEG..=BUT_WEA_END).contains(&bs) {
            weasel = bs - BUT_WEA_BEG;
        } else if (BUT_CON_BEG..=BUT_CON_END).contains(&bs) {
            consel = conoff * CONDX + bs - BUT_CON_BEG;
        } else if (BUT_SKL_BEG..=BUT_SKL_END).contains(&bs) {
            sklsel = skloff + bs - BUT_SKL_BEG;
        }
    }

    // set lcmd
    lcmd = CMD_NONE;
    if mapsel != -1 && vk_item == 0 && vk_char == 0 {
        lcmd = CMD_MAP_MOVE;
    }
    if mapsel != -1 && vk_item != 0 && vk_char == 0 && csprite != 0 {
        lcmd = CMD_MAP_DROP;
    }

    if itmsel != -1 && vk_item != 0 && vk_char == 0 && csprite == 0 && (map[itmsel as usize].flags & CMF_USE) != 0 {
        lcmd = CMD_ITM_USE;
    }
    if itmsel != -1 && vk_item != 0 && vk_char == 0 && csprite == 0 && (map[itmsel as usize].flags & CMF_TAKE) != 0 {
        lcmd = CMD_ITM_TAKE;
    }
    if itmsel != -1 && vk_item != 0 && vk_char == 0 && csprite != 0 && (map[itmsel as usize].flags & CMF_USE) != 0 {
        lcmd = CMD_ITM_USE_WITH;
    }

    if chrsel != -1 && vk_item == 0 && vk_char != 0 && csprite == 0 {
        lcmd = CMD_CHR_ATTACK;
    }
    if chrsel != -1 && vk_item == 0 && vk_char != 0 && csprite != 0 {
        lcmd = CMD_CHR_GIVE;
    }

    if invsel != -1 {
        let has_item = invsel >= 0 && (invsel as usize) < INVENTORYSIZE && item[invsel as usize] != 0;
        if vk_item == 0 && vk_char == 0 && csprite == 0 && (con_type == 0 || con_cnt == 0) {
            lcmd = CMD_INV_USE;
        }
        if vk_item == 0 && vk_char == 0 && csprite != 0 && has_item && (con_type == 0 || con_cnt == 0) {
            lcmd = CMD_INV_USE_WITH;
        }
        if vk_item == 0 && vk_char == 0 && con_type == 2 && con_cnt != 0 {
            lcmd = CMD_CON_FASTSELL;
        }
        if vk_item == 0 && vk_char == 0 && con_type == 1 && con_cnt != 0 {
            lcmd = CMD_CON_FASTDROP;
        }
        if vk_item == 0 && vk_char == 0 && csprite != 0 && !has_item {
            lcmd = CMD_INV_USE_WITH;
        }
        if vk_item != 0 && vk_char == 0 && csprite == 0 {
            lcmd = CMD_INV_TAKE;
        }
        if vk_item != 0 && vk_char == 0 && csprite != 0 && has_item {
            lcmd = CMD_INV_SWAP;
        }
        if vk_item != 0 && vk_char == 0 && csprite != 0 && !has_item {
            lcmd = CMD_INV_DROP;
        }
    }

    if weasel != -1 {
        let has_item = item[weatab[weasel as usize] as usize] != 0;
        if vk_item == 0 && vk_char == 0 && csprite == 0 {
            lcmd = CMD_WEA_USE;
        }
        if vk_item == 0 && vk_char == 0 && csprite != 0 {
            lcmd = CMD_WEA_USE_WITH;
        }
        if vk_item != 0 && vk_char == 0 && csprite == 0 {
            lcmd = CMD_WEA_TAKE;
        }
        if vk_item != 0 && vk_char == 0 && csprite != 0 && has_item {
            lcmd = CMD_WEA_SWAP;
        }
        if vk_item != 0 && vk_char == 0 && csprite != 0 && !has_item {
            lcmd = CMD_WEA_DROP;
        }
    }

    if consel != -1 {
        let has_con = consel >= 0 && (consel as usize) < INVENTORYSIZE && container[consel as usize] != 0;
        if vk_item != 0 && vk_char == 0 && csprite == 0 && con_type == 1 && con_cnt != 0 {
            lcmd = CMD_CON_TAKE;
        }
        if vk_item == 0 && vk_char == 0 && csprite == 0 && con_type == 1 && con_cnt != 0 {
            lcmd = CMD_CON_FASTTAKE;
        }
        if vk_item != 0 && vk_char == 0 && csprite == 0 && con_type == 2 && con_cnt != 0 {
            lcmd = CMD_CON_BUY;
        }
        if vk_item == 0 && vk_char == 0 && csprite == 0 && con_type == 2 && con_cnt != 0 {
            lcmd = CMD_CON_FASTBUY;
        }
        if vk_item != 0 && vk_char == 0 && csprite != 0 && con_type == 1 && con_cnt != 0 && has_con {
            lcmd = CMD_CON_SWAP;
        }
        if vk_item != 0 && vk_char == 0 && csprite != 0 && con_type == 1 && con_cnt != 0 && !has_con {
            lcmd = CMD_CON_DROP;
        }
        if vk_item != 0 && vk_char == 0 && csprite != 0 && con_type == 2 && con_cnt != 0 {
            lcmd = CMD_CON_SELL;
        }
    }

    if splsel != -1 && vk_item == 0 && vk_char == 0 {
        lcmd = CMD_SPL_SET_L;
    }
    if telsel != -1 {
        lcmd = CMD_TELEPORT;
    }
    if colsel != -1 {
        lcmd = CMD_COLOR;
    }

    if lcmd == CMD_NONE {
        if butsel == BUT_SCR_UP {
            lcmd = CMD_INV_OFF_UP;
        }
        if butsel == BUT_SCR_DW {
            lcmd = CMD_INV_OFF_DW;
        }
        if butsel == BUT_SCR_TR && vk_lbut == 0 {
            lcmd = CMD_INV_OFF_TR;
        }

        if butsel == BUT_SCL_UP && con_cnt == 0 {
            lcmd = CMD_SKL_OFF_UP;
        }
        if butsel == BUT_SCL_DW && con_cnt == 0 {
            lcmd = CMD_SKL_OFF_DW;
        }
        if butsel == BUT_SCL_TR && con_cnt == 0 && vk_lbut == 0 {
            lcmd = CMD_SKL_OFF_TR;
        }

        if butsel == BUT_SCL_UP && con_cnt != 0 {
            lcmd = CMD_CON_OFF_UP;
        }
        if butsel == BUT_SCL_DW && con_cnt != 0 {
            lcmd = CMD_CON_OFF_DW;
        }
        if butsel == BUT_SCL_TR && con_cnt != 0 && vk_lbut == 0 {
            lcmd = CMD_CON_OFF_TR;
        }

        if sklsel != -1 {
            lcmd = CMD_SKL_RAISE;
        }
        if hitsel[0] != 0 {
            lcmd = CMD_SAY_HITSEL;
        }

        let cs = csprite;
        let bs = butsel;
        if vk_item != 0 && bs == BUT_GLD && (SPR_GOLD_BEG..=SPR_GOLD_END).contains(&cs) {
            lcmd = CMD_DROP_GOLD;
        }
        if vk_item == 0 && bs == BUT_GLD && (SPR_GOLD_BEG..=SPR_GOLD_END).contains(&cs) {
            takegold = cprice;
            lcmd = CMD_TAKE_GOLD;
        }
        if vk_item == 0 && bs == BUT_GLD && cs == 0 {
            takegold = 0;
            lcmd = CMD_TAKE_GOLD;
        }
        if vk_item != 0 && bs == BUT_JNK {
            lcmd = CMD_JUNK_ITEM;
        }

        if (BUT_MOD_WALK0..=BUT_MOD_WALK2).contains(&bs) {
            lcmd = CMD_SPEED0 + bs - BUT_MOD_WALK0;
        }
        if (BUT_MOD_COMB0..=BUT_MOD_COMB2).contains(&bs) {
            lcmd = CMD_COMBAT0 + bs - BUT_MOD_COMB0;
        }

        if butsel == BUT_HELP_MISC {
            lcmd = CMD_HELP_MISC;
        }
        if butsel == BUT_HELP_PREV {
            lcmd = CMD_HELP_PREV;
        }
        if butsel == BUT_HELP_NEXT {
            lcmd = CMD_HELP_NEXT;
        }
        if butsel == BUT_HELP_CLOSE {
            lcmd = CMD_HELP_CLOSE;
        }
        if butsel == BUT_EXIT {
            lcmd = CMD_EXIT;
        }
        if butsel == BUT_HELP {
            lcmd = CMD_HELP;
        }
        if butsel == BUT_QUEST {
            lcmd = CMD_QUEST;
        }
        if butsel == BUT_NOLOOK {
            lcmd = CMD_NOLOOK;
        }
    }

    // set rcmd
    rcmd = CMD_NONE;
    skl_look_sel = get_skl_look(mousex, mousey);
    if con_cnt == 0 && skl_look_sel != -1 {
        rcmd = CMD_SKL_LOOK;
    } else if vk_spell == 0 {
        if mapsel != -1 {
            rcmd = CMD_MAP_LOOK;
        }
        if itmsel != -1 {
            rcmd = CMD_ITM_LOOK;
        }
        if chrsel != -1 {
            rcmd = CMD_CHR_LOOK;
        }
        if invsel != -1 {
            rcmd = CMD_INV_LOOK;
        }
        if weasel != -1 {
            rcmd = CMD_WEA_LOOK;
        }
        if consel != -1 {
            rcmd = CMD_CON_LOOK;
        }
        if splsel != -1 {
            rcmd = CMD_SPL_SET_R;
        }
    } else {
        if mapsel != -1 {
            rcmd = CMD_MAP_CAST_R;
        }
        if itmsel != -1 {
            rcmd = CMD_ITM_CAST_R;
        }
        if chrsel != -1 {
            rcmd = CMD_CHR_CAST_R;
        }
        if splsel != -1 {
            rcmd = CMD_SPL_SET_R;
        }
    }

    if vk_rbut != 0 {
        set_cmd_cursor(rcmd);
    } else {
        set_cmd_cursor(lcmd);
    }
}

#[no_mangle]
pub extern "C" fn insert_text() {
    unsafe {
        if vk_shift == 0 {
            return;
        }
        OpenClipboard(mainwnd);
        let h = GetClipboardData(CF_TEXT);
        if !h.is_null() {
            let mut ptr = GlobalLock(h) as *const u8;
            if !ptr.is_null() {
                while *ptr != 0 {
                    if *ptr >= 32 {
                        cmd_proc(*ptr as i32);
                    }
                    ptr = ptr.add(1);
                }
                GlobalUnlock(h);
            } else {
                MessageBeep(0xFFFFFFFF);
            }
        } else {
            MessageBeep(0xFFFFFFFF);
        }
        CloseClipboard();
    }
}

#[no_mangle]
pub extern "C" fn gui_keyproc(mut wparam: i32) {
    unsafe {
        match wparam {
            VK_ESCAPE => {
                cmd_stop();
                show_look = 0;
                display_gfx = 0;
                teleporter = 0;
                show_tutor = 0;
                display_help = 0;
                display_quest = 0;
                show_color = 0;
                hd_lock_type = 0;
                hd_lock_cn = 0;
                hd_drawer_mode = 0;
                hd_chat_focused = 0;
            }
            VK_F1 => {
                if fkeyitem[0] != 0 {
                    exec_cmd(CMD_USE_FKEYITEM, 0);
                }
            }
            VK_F2 => {
                if fkeyitem[1] != 0 {
                    exec_cmd(CMD_USE_FKEYITEM, 1);
                }
            }
            VK_F3 => {
                if fkeyitem[2] != 0 {
                    exec_cmd(CMD_USE_FKEYITEM, 2);
                }
            }
            VK_F4 => {
                if fkeyitem[3] != 0 {
                    exec_cmd(CMD_USE_FKEYITEM, 3);
                }
            }
            VK_F5 => cmd_speed(1),
            VK_F6 => cmd_speed(0),
            VK_F7 => cmd_speed(2),
            VK_F8 => nocut ^= 1,
            VK_F9 => {
                if display_quest != 0 {
                    display_quest = 0;
                } else {
                    display_help = 0;
                    display_quest = 1;
                }
            }
            VK_F10 => display_vc ^= 1,
            VK_F11 => {
                if display_help != 0 {
                    display_help = 0;
                } else {
                    display_quest = 0;
                    display_help = 1;
                }
            }
            VK_F12 => quit = 1,
            VK_RETURN => cmd_proc(CMD_RETURN),
            VK_DELETE => cmd_proc(CMD_DELETE),
            VK_BACK => cmd_proc(CMD_BACK),
            VK_LEFT => cmd_proc(CMD_LEFT),
            VK_RIGHT => cmd_proc(CMD_RIGHT),
            VK_HOME => cmd_proc(CMD_HOME),
            VK_END => cmd_proc(CMD_END),
            VK_UP => cmd_proc(CMD_UP),
            VK_DOWN => cmd_proc(CMD_DOWN),
            VK_INSERT => insert_text(),
            VK_PRIOR => dd_text_pageup(),
            VK_NEXT => dd_text_pagedown(),
            _ => {
                if (VK_NUMPAD0..=VK_NUMPAD9).contains(&wparam) {
                    wparam = wparam - 96 + b'0' as i32;
                }
                if !((b'0' as i32..=b'9' as i32).contains(&wparam)
                    || (b'A' as i32..=b'Z' as i32).contains(&wparam))
                {
                    return;
                }
                if vk_item == 0 && vk_char == 0 && vk_spell == 0 {
                    return;
                }
                let n = (max_keytab as usize).min(30);
                for i in 0..n {
                    let kt = &mut keytab[i];
                    if kt.keycode != wparam && kt.userdef != wparam {
                        continue;
                    }
                    if (kt.vk_item != 0) != (vk_item != 0) {
                        continue;
                    }
                    if (kt.vk_char != 0) != (vk_char != 0) {
                        continue;
                    }
                    if (kt.vk_spell != 0) != (vk_spell != 0) {
                        continue;
                    }
                    if kt.cl_spell != 0 {
                        match kt.tgt {
                            TGT_MAP => exec_cmd(CMD_MAP_CAST_K, kt.cl_spell),
                            TGT_CHR => exec_cmd(CMD_CHR_CAST_K, kt.cl_spell),
                            TGT_SLF => exec_cmd(CMD_SLF_CAST_K, kt.cl_spell),
                            _ => return,
                        }
                        kt.usetime = now;
                    }
                    return;
                }
            }
        }
    }
}
