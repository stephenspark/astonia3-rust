//! Equipment, look, inventory, container, scrollbars, held item, skills, and hotkey bar rendering.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/gui.c`.

use std::ffi::c_char;
use std::io::Write;

use crate::dd_cache::dd_copysprite_fx;
use crate::dd_color::dd_copysprite;
use crate::dd_text::{dd_drawtext, dd_drawtext_break, dd_pop_clip, dd_push_clip, dd_more_clip, dd_rect};
use crate::game_ui::CDdfx;
use crate::gui_layout::{CBut, CDot};
use crate::gui_math::{dx_copysprite_emerald, dx_drawtext_gold};
use crate::sprite::{additional_sprite, get_player_sprite, trans_asprite, trans_charno};

const INVDX: usize = 4;
const CONDX: usize = 4;
const SKLWIDTH: i32 = 145;

const SPR_ITPAD: i32 = 13;
const SPR_ITSEL: i32 = 14;
const SPR_SCRBAR: i32 = 26;
const SPR_SCRUP: i32 = 27;
const SPR_SCRLT: i32 = 28;
const SPR_SCRDW: i32 = 29;
const SPR_SCRRT: i32 = 30;
const SPR_TEXTF: i32 = 35;

const DD_OFFSET: i8 = 0;
const DD_CENTER: i32 = 1;
const DD_RIGHT: i32 = 2;
const DD_LEFT: i32 = 0;
const DD_LARGE: i32 = 0;
const DD_SMALL: i32 = 8;
const DD_FRAME: i32 = 16;
const DD_NORMAL: i32 = 2;

const DDFX_BRIGHT: i32 = 0;
const DDFX_NLIGHT: i32 = 15;
const FX_ITEMLIGHT: i8 = DDFX_NLIGHT as i8;
const FX_ITEMBRIGHT: i8 = DDFX_BRIGHT as i8;

const BUTF_NOHIT: i32 = 1 << 1;

const DOT_CON: usize = 4;
const BUT_WEA_BEG: usize = 1;
const BUT_WEA_END: usize = 12;
const BUT_INV_BEG: usize = 13;
const BUT_INV_END: usize = 28;
const BUT_CON_BEG: usize = 29;
const BUT_CON_END: usize = 44;
const BUT_SCL_UP: usize = 45;
const BUT_SCL_TR: usize = 46;
const BUT_SCL_DW: usize = 47;
const BUT_SCR_UP: usize = 48;
const BUT_SCR_TR: usize = 49;
const BUT_SCR_DW: usize = 50;
const BUT_SKL_BEG: usize = 51;
const BUT_SKL_END: usize = 66;
const BUT_JNK: usize = 68;

const CMD_JUNK_ITEM: i32 = 54;

const IF_WNHEAD: u32 = 1 << 5;
const IF_WNNECK: u32 = 1 << 6;
const IF_WNBODY: u32 = 1 << 7;
const IF_WNARMS: u32 = 1 << 8;
const IF_WNBELT: u32 = 1 << 9;
const IF_WNLEGS: u32 = 1 << 10;
const IF_WNFEET: u32 = 1 << 11;
const IF_WNLHAND: u32 = 1 << 12;
const IF_WNRHAND: u32 = 1 << 13;
const IF_WNCLOAK: u32 = 1 << 14;
const IF_WNLRING: u32 = 1 << 15;
const IF_WNRRING: u32 = 1 << 16;
const IF_WNTWOHANDED: u32 = 1 << 17;

const STV_EMPTYLINE: i32 = -1;
const STV_JUSTAVALUE: i32 = -2;

const V_HP: i32 = 0;
const V_ENDURANCE: i32 = 1;
const V_MANA: i32 = 2;
const V_ARMOR: i32 = 7;
const V_WEAPON: i32 = 8;
const V_LIGHT: i32 = 9;
const V_SPEED: i32 = 10;
const V_COLD: i32 = 41;
const V_PROFBASE: i32 = 43;

const V_MAX: usize = 63;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CSklTab {
    pub v: i32,
    pub button: i32,
    pub name: [u8; 80],
    pub base: i32,
    pub curr: i32,
    pub raisecost: i32,
    pub barsize: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CKeyTab {
    pub keycode: i32,
    pub userdef: i32,
    pub vk_item: i32,
    pub vk_char: i32,
    pub vk_spell: i32,
    pub name: [u8; 40],
    pub tgt: i32,
    pub cl_spell: i32,
    pub skill: i32,
    pub usetime: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CSpecialTab {
    pub name: *mut c_char,
    pub shift_over: i32,
    pub control_over: i32,
    pub spell: i32,
    pub target: i32,
    pub req: i32,
}

const _: () = assert!(std::mem::size_of::<CSklTab>() == 104);
const _: () = assert!(std::mem::size_of::<CKeyTab>() == 76);
const _: () = assert!(std::mem::size_of::<CSpecialTab>() == 32);

static mut LOOK_ANIM: i32 = 4;
static mut LOOK_STEP: i32 = 0;
static mut LOOK_DIR: i32 = 0;

extern "C" {
    static dot: *const CDot;
    static but: *const CBut;
    static weatab: [i32; 12];
    static weaname: [[u8; 32]; 12];

    static item: [i32; 110];
    static item_flags: [u32; 110];
    static itemprice: [i32; 110];
    static lookinv: [i32; 12];
    static container: [i32; 110];
    static price: [i32; 110];
    static con_name: [u8; 80];
    static con_cnt: i32;
    static con_type: i32;
    static cflags: u32;
    static csprite: i32;
    static cprice: i32;
    static gold: i32;
    static hp: i32;
    static lifeshield: i32;
    static mana: i32;
    static endurance: i32;
    static value: [[i32; V_MAX]; 2];

    static look_name: [u8; 80];
    static look_desc: [u8; 512];
    static looksprite: i32;
    static lookc1: i32;
    static lookc2: i32;
    static lookc3: i32;

    static tick: i32;
    static now: u32;
    static mousex: i32;
    static mousey: i32;
    static butsel: i32;
    static weasel: i32;
    static invsel: i32;
    static consel: i32;
    static sklsel: i32;
    static capbut: i32;
    static invoff: i32;
    static conoff: i32;
    static skloff: i32;
    static lcmd: i32;
    static vk_item: i32;
    static vk_char: i32;
    static vk_spell: i32;
    static mut vk_special: i32;
    static vk_special_time: u32;
    static fkeyitem: [i32; 4];

    static skltab: *const CSklTab;
    static skltab_cnt: i32;
    static keytab: [CKeyTab; 30];
    static max_keytab: i32;
    static special_tab: [CSpecialTab; 17];
    static max_special: i32;

    static textcolor: u16;
    static whitecolor: u16;
    static redcolor: u16;
    static darkredcolor: u16;
    static bluecolor: u16;
    static graycolor: u16;
}

#[inline]
fn zero_fx() -> CDdfx {
    CDdfx {
        sprite: 0,
        sink: 0,
        scale: 100,
        cr: 0,
        cg: 0,
        cb: 0,
        clight: 0,
        sat: 0,
        c1: 0,
        c2: 0,
        c3: 0,
        shine: 0,
        light: 0,
        freeze: 0,
        grid: 0,
        ml: 0,
        ll: 0,
        rl: 0,
        ul: 0,
        dl: 0,
        align: 0,
        clipsx: 0,
        clipex: 0,
        clipsy: 0,
        clipey: 0,
    }
}

#[inline]
unsafe fn build_item_fx(raw_sprite: i32, ml: i8, align: i8) -> CDdfx {
    let mut fx = zero_fx();
    let (mut scale, mut cr, mut cg, mut cb, mut light, mut sat) = (0u8, 0u8, 0u8, 0u8, 0u8, 0u8);
    let (mut c1, mut c2, mut c3, mut shine) = (0u16, 0u16, 0u16, 0u16);
    fx.sprite = trans_asprite(
        0,
        raw_sprite,
        tick,
        &mut scale,
        &mut cr,
        &mut cg,
        &mut cb,
        &mut light,
        &mut sat,
        &mut c1,
        &mut c2,
        &mut c3,
        &mut shine,
    ) as i32;
    fx.c1 = c1;
    fx.c2 = c2;
    fx.c3 = c3;
    fx.cr = cr as i8;
    fx.cg = cg as i8;
    fx.cb = cb as i8;
    fx.clight = light as i8;
    fx.sat = sat as i8;
    fx.shine = shine;
    fx.scale = scale;
    fx.sink = 0;
    fx.align = align;
    fx.ml = ml;
    fx.ll = ml;
    fx.rl = ml;
    fx.ul = ml;
    fx.dl = ml;
    fx
}

#[no_mangle]
pub extern "C" fn display_wear() {
    unsafe {
        let items = &*(&raw const item);
        let iflags = &*(&raw const item_flags);
        let iprice = &*(&raw const itemprice);
        let wt = &*(&raw const weatab);
        let wn = &*(&raw const weaname);

        for b in BUT_WEA_BEG..=BUT_WEA_END {
            let i = b - BUT_WEA_BEG;
            let x = (*but.add(b)).x;
            let y = (*but.add(b)).y;
            let yt = y + 23;
            let slot = wt[i] as usize;

            dd_copysprite(SPR_ITPAD, x, y, DDFX_NLIGHT, DD_CENTER);
            if i as i32 == weasel {
                dd_copysprite(SPR_ITSEL, x, y, DDFX_NLIGHT, DD_CENTER);
            }
            if items[slot] != 0 {
                let light = if i as i32 == weasel {
                    FX_ITEMBRIGHT
                } else {
                    FX_ITEMLIGHT
                };
                let mut fx = build_item_fx(items[slot], light, DD_CENTER as i8);
                dd_copysprite_fx(&mut fx, x, y);
            }

            let name_ptr = wn[i].as_ptr() as *const c_char;
            if butsel >= BUT_WEA_BEG as i32
                && butsel <= BUT_WEA_END as i32
                && vk_item == 0
                && capbut == -1
            {
                dd_drawtext(x, yt, textcolor, DD_CENTER | DD_SMALL | DD_FRAME, name_ptr);
            }

            let worn_col = match i {
                0 if (cflags & IF_WNRRING) != 0 => Some(whitecolor),
                1 if (cflags & IF_WNRHAND) != 0 => Some(whitecolor),
                2 if (cflags & IF_WNLHAND) != 0 && (cflags & IF_WNTWOHANDED) == 0 => {
                    Some(whitecolor)
                }
                2 if (cflags & IF_WNTWOHANDED) != 0 => Some(redcolor),
                3 if (cflags & IF_WNLRING) != 0 => Some(whitecolor),
                4 if (cflags & IF_WNNECK) != 0 => Some(whitecolor),
                5 if (cflags & IF_WNHEAD) != 0 => Some(whitecolor),
                6 if (cflags & IF_WNCLOAK) != 0 => Some(whitecolor),
                7 if (cflags & IF_WNBODY) != 0 => Some(whitecolor),
                8 if (cflags & IF_WNBELT) != 0 => Some(whitecolor),
                9 if (cflags & IF_WNARMS) != 0 => Some(whitecolor),
                10 if (cflags & IF_WNLEGS) != 0 => Some(whitecolor),
                11 if (cflags & IF_WNFEET) != 0 => Some(whitecolor),
                _ => None,
            };
            if let Some(col) = worn_col {
                dd_drawtext(x, yt, col, DD_CENTER | DD_SMALL | DD_FRAME, name_ptr);
            }

            if i == 2 && items[wt[1] as usize] != 0 && (iflags[wt[1] as usize] & IF_WNTWOHANDED) != 0
            {
                dd_copysprite(5, x, y, DDFX_NLIGHT, DD_CENTER);
            }
            if con_cnt != 0 && con_type == 2 && iprice[slot] != 0 {
                dx_drawtext_gold(x, y + 12, textcolor, iprice[slot]);
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn display_look() {
    unsafe {
        dd_copysprite(994, 151, 50, DDFX_NLIGHT, DD_NORMAL);
        let linv = &*(&raw const lookinv);
        let wt = &*(&raw const weatab);

        for b in BUT_WEA_BEG..=BUT_WEA_END {
            let i = b - BUT_WEA_BEG;
            let x = (*but.add(b)).x;
            let y = (*but.add(b)).y + 50;
            dd_copysprite(SPR_ITPAD, x, y, DDFX_NLIGHT, DD_CENTER);
            let slot = wt[i] as usize;
            if linv[slot] != 0 {
                let mut fx = build_item_fx(linv[slot], FX_ITEMLIGHT, DD_CENTER as i8);
                dd_copysprite_fx(&mut fx, x, y);
            }
        }

        dd_drawtext(
            220,
            100,
            0xffff,
            DD_LEFT,
            (*(&raw const look_name)).as_ptr() as *const c_char,
        );
        dd_drawtext_break(
            220,
            110,
            440,
            0xffff,
            DD_LEFT,
            (*(&raw const look_desc)).as_ptr() as *const c_char,
        );

        let (mut scale, mut cr, mut cg, mut cb, mut light, mut sat) = (0, 0, 0, 0, 0, 0);
        let (mut c1, mut c2, mut c3, mut shine) = (0, 0, 0, 0);
        let cs = trans_charno(
            looksprite, &mut scale, &mut cr, &mut cg, &mut cb, &mut light, &mut sat, &mut c1,
            &mut c2, &mut c3, &mut shine,
        );

        let mut fx = zero_fx();
        fx.sprite = get_player_sprite(cs, LOOK_DIR, LOOK_ANIM, LOOK_STEP, 16);
        LOOK_STEP += 1;
        if LOOK_STEP == 16 {
            LOOK_STEP = 0;
            LOOK_ANIM += 1;
            if LOOK_ANIM > 6 {
                LOOK_ANIM = 4;
                LOOK_DIR += 2;
                if LOOK_DIR > 7 {
                    LOOK_DIR = 0;
                }
            }
        }
        fx.scale = scale as u8;
        fx.shine = shine as u16;
        fx.cr = cr as i8;
        fx.cg = cg as i8;
        fx.cb = cb as i8;
        fx.clight = light as i8;
        fx.sat = sat as i8;
        if looksprite < 120 {
            fx.c1 = lookc1 as u16;
            fx.c2 = lookc2 as u16;
            fx.c3 = lookc3 as u16;
        } else {
            fx.c1 = c1 as u16;
            fx.c2 = c2 as u16;
            fx.c3 = c3 as u16;
        }
        fx.sink = 0;
        fx.align = DD_OFFSET;
        fx.ml = FX_ITEMLIGHT;
        fx.ll = FX_ITEMLIGHT;
        fx.rl = FX_ITEMLIGHT;
        fx.ul = FX_ITEMLIGHT;
        fx.dl = FX_ITEMLIGHT;
        dd_copysprite_fx(&mut fx, 190, 160);
    }
}

#[no_mangle]
pub extern "C" fn display_inventory() {
    static FSTR: [&std::ffi::CStr; 4] = [c"F1", c"F2", c"F3", c"F4"];
    unsafe {
        let items = &*(&raw const item);
        let iprice = &*(&raw const itemprice);
        let fkeys = &*(&raw const fkeyitem);

        for b in BUT_INV_BEG..=BUT_INV_END {
            let i = 30 + (invoff as usize) * INVDX + b - BUT_INV_BEG;
            let c = (i - 2) % 4;
            let x = (*but.add(b)).x;
            let y = (*but.add(b)).y;
            let yt = y + 12;

            dd_copysprite(SPR_ITPAD, x, y, DDFX_NLIGHT, DD_CENTER);
            if i as i32 == invsel {
                dd_copysprite(SPR_ITSEL, x, y, DDFX_NLIGHT, DD_CENTER);
            }
            if items[i] != 0 {
                let light = if i as i32 == invsel {
                    FX_ITEMBRIGHT
                } else {
                    FX_ITEMLIGHT
                };
                let mut fx = build_item_fx(items[i], light, DD_CENTER as i8);
                dd_copysprite_fx(&mut fx, x, y);
                let add = additional_sprite(items[i], tick);
                if add != 0 {
                    fx.sprite = add as i32;
                    dd_copysprite_fx(&mut fx, x, y);
                }
            }
            if fkeys[c] == i as i32 {
                dd_drawtext(
                    x,
                    y - 18,
                    textcolor,
                    DD_SMALL | DD_CENTER | DD_FRAME,
                    FSTR[c].as_ptr(),
                );
            }
            if con_cnt != 0 && con_type == 2 && iprice[i] != 0 {
                dx_drawtext_gold(x, yt, textcolor, iprice[i]);
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn display_container() {
    unsafe {
        let dx = (*dot.add(DOT_CON)).x;
        let dy = (*dot.add(DOT_CON)).y;
        dd_copysprite(SPR_TEXTF, dx - 20, dy - 55, DDFX_NLIGHT, DD_NORMAL);
        let name_ptr = (*(&raw const con_name)).as_ptr() as *const c_char;
        if con_type == 1 {
            dd_drawtext(dx, dy - 50 + 2, textcolor, DD_LEFT | DD_LARGE, name_ptr);
        } else {
            let mut buf = [0u8; 100];
            let name_bytes = std::ffi::CStr::from_ptr(name_ptr).to_bytes();
            let mut w = &mut buf[..99];
            let _ = w.write_all(name_bytes);
            let _ = w.write_all(b"'s Shop");
            let written = 99 - w.len();
            buf[written] = 0;
            dd_drawtext(
                dx,
                dy - 50 + 2,
                textcolor,
                DD_LEFT | DD_LARGE,
                buf.as_ptr() as *const c_char,
            );
        }

        let cont = &*(&raw const container);
        let pr = &*(&raw const price);
        for b in BUT_CON_BEG..=BUT_CON_END {
            let i = (conoff as usize) * CONDX + b - BUT_CON_BEG;
            let x = (*but.add(b)).x;
            let y = (*but.add(b)).y;
            let yt = y + 12;

            dd_copysprite(SPR_ITPAD, x, y, DDFX_NLIGHT, DD_CENTER);
            if i as i32 == consel {
                dd_copysprite(SPR_ITSEL, x, y, DDFX_NLIGHT, DD_CENTER);
            }
            if i as i32 >= con_cnt {
                continue;
            }
            if cont[i] != 0 {
                let light = if i as i32 == consel {
                    FX_ITEMBRIGHT
                } else {
                    FX_ITEMLIGHT
                };
                let mut fx = build_item_fx(cont[i], light, DD_CENTER as i8);
                dd_copysprite_fx(&mut fx, x, y);
            }
            if con_type == 2 && pr[i] != 0 {
                let color = if pr[i] > gold && i as i32 != consel {
                    darkredcolor
                } else if pr[i] > gold && i as i32 == consel {
                    redcolor
                } else if i as i32 == consel {
                    whitecolor
                } else {
                    textcolor
                };
                dx_drawtext_gold(x, yt, color, pr[i]);
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn display_scrollbars() {
    unsafe {
        let show_left = crate::hd_modern_hud == 0 || con_cnt > 0 || crate::hd_drawer_mode == 2;
        let show_right = crate::hd_modern_hud == 0 || con_cnt > 0 || crate::hd_drawer_mode == 1;

        if show_left {
            let up = &*but.add(BUT_SCL_UP);
            let tr = &*but.add(BUT_SCL_TR);
            let dw = &*but.add(BUT_SCL_DW);
            dd_copysprite(SPR_SCRBAR, up.x, up.y + (dw.y - up.y) / 2, DDFX_NLIGHT, DD_OFFSET as i32);
            dd_copysprite(SPR_SCRUP, up.x, up.y, if butsel == BUT_SCL_UP as i32 { DDFX_BRIGHT } else { DDFX_NLIGHT }, DD_OFFSET as i32);
            dd_copysprite(SPR_SCRLT, tr.x, tr.y, if butsel == BUT_SCL_TR as i32 { DDFX_BRIGHT } else { DDFX_NLIGHT }, DD_OFFSET as i32);
            dd_copysprite(SPR_SCRDW, dw.x, dw.y, if butsel == BUT_SCL_DW as i32 { DDFX_BRIGHT } else { DDFX_NLIGHT }, DD_OFFSET as i32);
        }
        if show_right {
            let up = &*but.add(BUT_SCR_UP);
            let tr = &*but.add(BUT_SCR_TR);
            let dw = &*but.add(BUT_SCR_DW);
            dd_copysprite(SPR_SCRBAR, up.x, up.y + (dw.y - up.y) / 2, DDFX_NLIGHT, DD_OFFSET as i32);
            dd_copysprite(SPR_SCRUP, up.x, up.y, if butsel == BUT_SCR_UP as i32 { DDFX_BRIGHT } else { DDFX_NLIGHT }, DD_OFFSET as i32);
            dd_copysprite(SPR_SCRRT, tr.x, tr.y, if butsel == BUT_SCR_TR as i32 { DDFX_BRIGHT } else { DDFX_NLIGHT }, DD_OFFSET as i32);
            dd_copysprite(SPR_SCRDW, dw.x, dw.y, if butsel == BUT_SCR_DW as i32 { DDFX_BRIGHT } else { DDFX_NLIGHT }, DD_OFFSET as i32);
        }
    }
}

#[no_mangle]
pub extern "C" fn display_citem() {
    unsafe {
        if vk_item != 0 {
            let j = &*but.add(BUT_JNK);
            dd_copysprite(
                25,
                j.x,
                j.y,
                if lcmd == CMD_JUNK_ITEM {
                    DDFX_BRIGHT
                } else {
                    DDFX_NLIGHT
                },
                DD_CENTER,
            );
        }
        if csprite == 0 || capbut != -1 {
            return;
        }
        let x = mousex;
        let y = mousey;
        let mut fx = build_item_fx(csprite, FX_ITEMLIGHT, DD_CENTER as i8);
        dd_push_clip();
        dd_more_clip(0, 0, 800, 600);
        dd_copysprite_fx(&mut fx, x, y);
        let add = additional_sprite(csprite, tick);
        if add != 0 {
            fx.sprite = add as i32;
            dd_copysprite_fx(&mut fx, x, y);
        }
        if cprice != 0 {
            dx_drawtext_gold(x, y + 5 + 12, textcolor, cprice);
        }
        dd_pop_clip();
    }
}

#[no_mangle]
pub extern "C" fn display_skill() {
    unsafe {
        let mut buf = [0u8; 256];
        for b in BUT_SKL_BEG..=BUT_SKL_END {
            let i = (skloff as usize) + b - BUT_SKL_BEG;
            if i as i32 >= skltab_cnt {
                continue;
            }
            let bt = &*but.add(b);
            let sk = &*skltab.add(i);
            let x = bt.x;
            let y = bt.y;
            let yt = y - 4;
            let bsx = x + 10;
            let bex = x + SKLWIDTH;
            let bsy = y + 4;

            if (bt.flags & BUTF_NOHIT) == 0 {
                dx_copysprite_emerald(x, y, 4, if i as i32 == sklsel { 2 } else { 1 });
            } else if sk.button != 0 {
                dx_copysprite_emerald(x, y, 1, 0);
            }

            if sk.v == STV_EMPTYLINE {
                continue;
            }
            if sk.v == STV_JUSTAVALUE {
                dd_drawtext(bsx, yt, textcolor, DD_LARGE | DD_LEFT, sk.name.as_ptr() as *const c_char);
                let mut w = &mut buf[..255];
                let _ = write!(w, "{}", sk.curr);
                let written = 255 - w.len();
                buf[written] = 0;
                dd_drawtext(bex, yt, textcolor, DD_LARGE | DD_RIGHT, buf.as_ptr() as *const c_char);
                continue;
            }

            if sk.barsize > 0 {
                dd_rect(bsx, bsy, bsx + sk.barsize, bsy + 1, bluecolor);
            } else if sk.barsize < 0 {
                dd_rect(bsx, bsy, bex + sk.barsize, bsy + 1, redcolor);
            }

            let mut w = &mut buf[..255];
            match sk.v {
                V_WEAPON | V_SPEED | V_LIGHT | V_COLD => {
                    let _ = write!(w, "{}", sk.curr);
                }
                V_ARMOR => {
                    let _ = write!(w, "{:.2}", sk.curr as f64 / 20.0);
                }
                V_MANA => {
                    let _ = write!(w, "{}/{:2}/{:2}", mana, sk.base, sk.curr);
                }
                V_HP => {
                    if lifeshield != 0 {
                        let _ = write!(w, "{}+{}/{:2}/{:2}", hp, lifeshield, sk.base, sk.curr);
                    } else {
                        let _ = write!(w, "{}/{:2}/{:2}", hp, sk.base, sk.curr);
                    }
                }
                V_ENDURANCE => {
                    let _ = write!(w, "{}/{:2}/{:2}", endurance, sk.base, sk.curr);
                }
                _ => {
                    if sk.v >= V_PROFBASE {
                        let _ = write!(w, "{}", sk.base);
                    } else {
                        let _ = write!(w, "{:2}/{:2}", sk.base, sk.curr);
                    }
                }
            }
            let written = 255 - w.len();
            buf[written] = 0;

            dd_drawtext(bsx, yt, textcolor, DD_LARGE | DD_LEFT, sk.name.as_ptr() as *const c_char);
            dd_drawtext(bex, yt, textcolor, DD_LARGE | DD_RIGHT, buf.as_ptr() as *const c_char);
        }
    }
}

#[no_mangle]
pub extern "C" fn vk_special_dec() -> i32 {
    unsafe {
        let mut panic = 99;
        let ms = max_special;
        let mut n = (vk_special + ms - 1) % ms;
        let vals = &*(&raw const value);
        let st = &*(&raw const special_tab);
        while panic > 0 {
            panic -= 1;
            let req = st[n as usize].req;
            if req == 0 || vals[0][req as usize] != 0 {
                vk_special = n;
                return 1;
            }
            n = (n + ms - 1) % ms;
        }
        0
    }
}

#[no_mangle]
pub extern "C" fn vk_special_inc() -> i32 {
    unsafe {
        let mut panic = 99;
        let ms = max_special;
        let mut n = (vk_special + 1) % ms;
        let vals = &*(&raw const value);
        let st = &*(&raw const special_tab);
        while panic > 0 {
            panic -= 1;
            let req = st[n as usize].req;
            if req == 0 || vals[0][req as usize] != 0 {
                vk_special = n;
                return 1;
            }
            n = (n + 1) % ms;
        }
        0
    }
}

#[no_mangle]
pub extern "C" fn display_keys() {
    unsafe {
        let kt = &*(&raw const keytab);
        let vals = &*(&raw const value);
        let st = &*(&raw const special_tab);
        let mut buf = [0u8; 256];
        let mut u = 0i32;

        for i in 0..(max_keytab as usize) {
            let k = &kt[i];
            if (k.vk_item != 0) != (vk_item != 0) {
                continue;
            }
            if (k.vk_char != 0) != (vk_char != 0) {
                continue;
            }
            if (k.vk_spell != 0) != (vk_spell != 0) {
                continue;
            }

            let col = if k.usetime > now.wrapping_sub(300) {
                bluecolor
            } else {
                textcolor
            };
            let x = 10 + u * ((800 - 20) / 10);
            u += 1;

            if k.skill == -1 || vals[0][k.skill as usize] == 0 {
                continue;
            }

            let name_bytes = std::ffi::CStr::from_ptr(k.name.as_ptr() as *const c_char).to_bytes();
            let mut w = &mut buf[..255];
            if k.userdef != 0 {
                let _ = write!(w, "{}/{} ", k.keycode as u8 as char, k.userdef as u8 as char);
            } else {
                let _ = write!(w, "{} ", k.keycode as u8 as char);
            }
            let _ = w.write_all(name_bytes);
            let written = 255 - w.len();
            buf[written] = 0;

            dd_drawtext(
                x,
                427,
                col,
                DD_LEFT | DD_SMALL | DD_FRAME,
                buf.as_ptr() as *const c_char,
            );
        }

        dd_push_clip();
        dd_more_clip(0, 0, 800, 600);
        if now.wrapping_sub(vk_special_time) < 2000 {
            let ms = max_special;
            let mut panic = 99;
            let mut n = (vk_special + 1) % ms;
            let mut i = -1i32;
            while panic > 0 && i > -3 {
                panic -= 1;
                let req = st[n as usize].req;
                if req == 0 || vals[0][req as usize] != 0 {
                    dd_drawtext(
                        mousex + 9,
                        mousey - 3 + i * 10,
                        graycolor,
                        DD_LEFT | DD_FRAME,
                        st[n as usize].name,
                    );
                    i -= 1;
                }
                n = (n + 1) % ms;
            }
            dd_drawtext(
                mousex + 9,
                mousey - 3,
                whitecolor,
                DD_LEFT | DD_FRAME,
                st[vk_special as usize].name,
            );
            let mut n = (vk_special + ms - 1) % ms;
            let mut i = 1i32;
            while panic > 0 && i < 3 {
                panic -= 1;
                let req = st[n as usize].req;
                if req == 0 || vals[0][req as usize] != 0 {
                    dd_drawtext(
                        mousex + 9,
                        mousey - 3 + i * 10,
                        graycolor,
                        DD_LEFT | DD_FRAME,
                        st[n as usize].name,
                    );
                    i += 1;
                }
                n = (n + ms - 1) % ms;
            }
        }
        dd_pop_clip();
    }
}
