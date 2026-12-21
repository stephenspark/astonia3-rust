//! Sprite classification, offset, layer, alpha, and character animation frame lookups.
//! Direct ABI-compatible port of the pure helper functions in `Astonia_3_Client/moac/sprite.c`.

use crate::net::SYNC;

const GND_LAY: i32 = 100;
const GME_LAY: i32 = 110;


pub fn is_door_sprite(sprite: i32) -> i32 {
    match sprite {
        20039..=20042
        | 20122..=20125
        | 20152..=20155
        | 20423..=20426
        | 20429..=20432
        | 20461..=20464
        | 20516..=20519
        | 20544 | 20545 | 20549 | 20550
        | 20664..=20667
        | 20695..=20702 => 1,
        _ => 0,
    }
}

pub fn get_chr_height(csprite: i32) -> i32 {
    match csprite {
        20 => -35,
        21 => -20,
        247 | 255 => -54,
        248 | 256 => -58,
        249 | 257 => -62,
        250 | 258 => -66,
        304 => -70,
        _ => -50,
    }
}

pub fn get_player_sprite(
    mut nr: i32,
    zdir: i32,
    mut action: i32,
    mut step: i32,
    mut duration: i32,
) -> i32 {
    if nr > 100 {
        nr = trans_charno(
                nr,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
    }

    let base = 100_000 + nr * 1000;

    if action == 0 {
        let animated_idle = matches!(
            nr,
            45 | 63
                | 64
                | 68
                | 69
                | 73
                | 74
                | 78
                | 79
                | 83
                | 84
                | 88
                | 89
                | 93
                | 94
                | 98
                | 99
                | 103
                | 104
                | 108
                | 109
                | 113
                | 114
                | 118
                | 119
                | 360
        );
        if animated_idle {
            action = 60;
            step = unsafe { SYNC.tick } % 16;
            duration = 16;
        }
    }

    if nr == 21 && (action == 2 || action == 3 || (6..=49).contains(&action) || action > 60) {
        action = 4;
    }

    if action != 0 && duration == 0 {
        return base;
    }

    match action {
        0 => base + zdir,
        1 => base + 8 + zdir * 8 + step * 8 / duration,
        2 | 3 => base + 104 + (zdir / 2) * 8 + step * 8 / duration,
        4 => base + 136 + (zdir / 2) * 8 + step * 8 / duration,
        5 => base + 168 + (zdir / 2) * 8 + step * 8 / duration,
        6 => base + 200 + (zdir / 2) * 8 + step * 8 / duration,
        7 | 24 => base + 72 + (zdir / 2) * 8 + step * 8 / duration,
        10 | 12 | 17 | 20 => base + 232 + zdir * 8 + step * 4 / duration,
        11 | 13 | 18 | 21 => base + 236 + zdir * 8 + step * 4 / duration,
        14..=16 | 19 | 22 | 23 | 25..=28 => base + 296 + (zdir / 2) * 8 + step * 8 / duration,
        50 => base + 328 + (zdir / 2) * 8 + step * 8 / duration,
        60 => base + 800 + zdir * 8 + step * 8 / duration,
        _ => base,
    }
}

pub fn get_lay_sprite(sprite: i32, lay: i32) -> i32 {
    match sprite {
        14363..=14366 => GND_LAY,
        14004 | 14034 | 14064 | 14096 | 15250 | 20441 | 21196 | 40004 | 50077 | 59159 | 59167
        | 50143 | 20469..=20472 | 20477..=20480 | 23239..=23242 | 60019..=60022 => GME_LAY,
        51096 => GND_LAY - 10,
        _ => lay,
    }
}

pub fn get_offset_sprite(sprite: i32, px: *mut i32, py: *mut i32) -> i32 {
    let (x, y) = match sprite {
        16035 | 16036 | 16051 | 16052 | 16055 | 16056 | 21681 | 21682 | 21685 | 21686 => (6, 8),
        16037 | 16038 | 16053 | 16054 | 16057 | 16058 | 21683 | 21684 | 21687 | 21688 => (-6, 8),
        _ => (0, 0),
    };
    unsafe {
        if !px.is_null() {
            *px = x;
        }
        if !py.is_null() {
            *py = y;
        }
    }
    if x != 0 || y != 0 {
        1
    } else {
        0
    }
}

pub fn additional_sprite(sprite: i32, attick: i32) -> i32 {
    match sprite {
        50495..=50498 => 50500 + attick % 6,
        _ => 0,
    }
}

pub fn is_cut_sprite(sprite: i32) -> i32 {
    match sprite {
        11104 | 11105 | 11106 | 11107 => sprite+4,
        11176 => 17006,
        13004 | 13005 | 13006 | 13007 => sprite+4,
        14000 | 14001 | 14002 | 14003 => sprite+4,
        14010 | 14011 => sprite+2,
        14014 | 14015 | 14016 | 14017 => sprite+4,
        14030 | 14031 | 14032 | 14033 => sprite+4,
        14040 | 14041 => sprite+2,
        14060 | 14061 | 14062 | 14063 => sprite+4,
        14068 | 14069 => 0,
        14074 | 14075 | 14076 | 14077 => sprite+4,
        14090 | 14091 | 14092 | 14093 => sprite+4,
        14098 | 14099 => 0,
        14112 | 14113 | 14114 | 14115 => sprite+4,
        14120 | 14121 | 14122 | 14123 => sprite+4,
        14128 | 14129 | 14130 | 14131 => -(sprite+4),
        14167 | 14168 | 14169 | 14170 => sprite+4,
        14179 | 14180 | 14181 | 14182 => -(sprite+4),
        14303 | 14304 | 14305 | 14306 | 14307 | 14308 | 14309 | 14310 | 14311 => sprite+18,
        14339 | 14340 | 14341 | 14342 => sprite+4,
        14433 | 14434 | 14435 | 14436 => sprite+4,
        14447 | 14448 | 14449 | 14450 => -(sprite+4),
        15000 | 15001 | 15002 | 15003 | 15004 | 15005 | 15006 | 15007 | 15008 => sprite+10,
        15040 | 15041 | 15042 | 15043 => sprite+4,
        15070 => 15077,
        15078 => 15085,
        15086 => 15093,
        15223 | 15224 | 15225 | 15226 => sprite+4,
        15246 | 15247 | 15248 | 15249 => sprite+4,
        15254 | 15255 => 0,
        15256 | 15257 => sprite+2,
        15260 | 15261 | 15262 | 15263 => sprite+4,
        15340 | 15341 | 15342 | 15343 => sprite+4,
        15348 | 15349 => sprite+2,
        15446 | 15447 | 15448 | 15449 | 15450 => sprite+5,
        15456 | 15457 | 15458 | 15459 | 15460 => sprite+5,
        15466 | 15467 | 15468 | 15469 | 15470 => sprite+5,
        15476 | 15477 | 15478 | 15479 | 15480 => sprite+5,
        15486 => sprite+1,
        15488 => sprite+1,
        15490 | 15491 | 15492 | 15493 => sprite+4,
        15498 | 15499 => sprite+2,
        15502 | 15503 => sprite+2,
        16225 | 16226 | 16227 | 16228 => sprite+4,
        16233 | 16234 | 16235 | 16236 => sprite+4,
        16245 | 16246 | 16247 | 16248 => sprite+4,
        16253 | 16254 | 16255 | 16256 => sprite+4,
        16316 | 16318 | 16320 | 16322 | 16324 | 16326 | 16328 | 16330 => sprite+1,
        16406 | 16407 | 16408 | 16409 => sprite+4,
        17000 | 17001 | 17002 | 17003 | 17008 | 17009 | 17010 | 17011 | 17016 | 17017 | 17018 | 17019 | 17040 | 17041 | 17042 | 17043 => sprite+4,
        17032 | 17033 | 17034 | 17035 => -(sprite+4),
        17024 | 17025 | 17026 | 17027 | 17028 | 17029 | 17030 | 17031 => 0,
        20668 | 20669 | 20670 | 20671 => -(sprite+4),
        20695 | 20696 | 20699 | 20700 => -(sprite+2),
        20776 | 20778 => sprite-1,
        20163 | 20164 | 20165 | 20166 => 40000+(sprite-20163)+4,
        20167 | 20168 | 20169 | 20170 => 40012+(sprite-20167)+4,
        20195 | 20196 | 20197 | 20198 => 50143,
        20909 | 20910 | 20911 | 20912 | 20913 => sprite+5,
        40000 | 40001 | 40002 | 40003 | 40012 | 40013 | 40014 | 40015 | 20336 | 20337 | 20338 | 20339 | 20371 | 20372 | 20373 | 20374 | 20437 | 20438 | 20439 | 20440 | 20445 | 20446 | 20447 | 20448 | 20465 | 20466 | 20467 | 20468 | 20473 | 20474 | 20475 | 20476 | 20628 | 20629 | 20630 | 20631 => sprite+4,
        20654 | 20655 | 20659 | 20660 => sprite+3,
        40008 | 40009 | 20763 | 20764 => sprite+2,
        21000 | 21001 | 21002 | 21003 | 21004 | 21005 | 21006 | 21007 | 21008 | 21009 | 21010 | 21011 | 21012 | 21013 | 21014 | 21015 | 21016 | 21017 | 21018 | 21019 | 21020 | 21021 | 21022 | 21023 | 21024 | 21025 | 21026 | 21027 | 21028 | 21103 | 21105 | 21107 | 21109 | 21195 | 21197 | 21199 | 21201 | 40020 | 40022 | 40024 | 40026 | 20481 | 20483 => sprite+1,
        21204 | 21205 | 21206 | 21207 | 21208 => 21196,
        21350 | 21351 | 21352 | 21353 => sprite+4,
        21430 | 21431 | 21432 | 21433 => sprite+4,
        21450 | 21452 | 21454 | 21456 | 21458 | 21460 | 21462 | 21464 | 21466 | 21468 | 21470 | 21472 | 21474 | 21476 | 21478 | 21480 | 21482 | 21484 | 21486 | 21488 | 21490 | 21492 | 21494 | 21498 | 21500 | 21502 | 21504 | 21506 | 21508 | 21510 | 21512 | 21514 | 21516 | 21518 | 21520 | 21522 | 21524 | 21526 | 21528 | 21530 | 21532 | 21534 | 21536 | 21538 | 21540 | 21542 | 21544 => sprite+1,
        20512 | 20513 => 50160,
        20514 | 20515 => 50161,
        20272 | 20273 | 20274 | 20275 => 50142,
        50009 => 40016,
        50076 | 50078 | 50080 | 50082 => sprite+1,
        50116 => 21001,
        50164 | 50165 => 0,
        50330 => 14305+18,
        20427 | 20428 | 20656 | 20661 => 0,
        20846 | 20847 | 20848 | 20849 | 20850 | 20851 | 20852 | 20853 | 20854 | 20855 | 20856 | 20857 | 20858 | 20859 | 20860 | 20861 | 20862 | 20863 | 20864 | 20865 | 20866 | 20867 | 20868 | 20869 => sprite+24,
        23093 | 23094 | 23095 | 23096 => sprite+4,
        22000 | 22001 | 22002 | 22003 | 22004 | 22005 | 22006 | 22007 | 22008 => sprite+9,
        22027 | 22028 | 22029 | 22030 | 22031 | 22032 | 22033 => sprite+8,
        50189 => sprite+2,
        50190 => 0,
        22454 | 22455 | 22456 | 22457 => sprite+4,
        22471 | 22473 | 22474 | 22475 | 22476 | 22478 => sprite+8,
        22472 | 22477 => 0,
        23116 | 23117 | 23118 | 23119 => sprite+4,
        23126 | 23127 => sprite+2,
        23235 | 23236 | 23237 | 23238 => sprite+4,
        23102 | 23103 | 23104 | 23105 | 23106 | 23107 | 23108 | 23109 | 23110 | 23111 | 23112 | 23113 | 23114 | 23115 => 0,
        51005 => 21435,
        51007 => 21501,
        51009 => 21451,
        51072 => 21196,
        59044 | 59045 | 59046 | 59047 | 59048 => sprite+5,
        59155 | 59156 | 59157 | 59158 | 59163 | 59164 | 59165 | 59166 | 59171 | 59172 | 59173 | 59174 | 59185 | 59186 | 59187 | 59188 => sprite+4,
        59179 | 59180 => 0,
        59181 | 59182 => sprite+2,
        59193 => 14092+4,
        59484 => 15447+5,
        59485 => 15486+1,
        59486 => 15457+5,
        59487 => 15488+1,
        59790 | 59791 | 59792 | 59793 => sprite+4,
        60038 | 60039 | 60040 | 60041 | 14456 | 14457 | 14458 | 14459 => -(sprite-19),
        _ => sprite,
    }
}

pub fn trans_csprite(mn: i32, cmap: *mut crate::net::server_map::CMap, _attick: i32) {
    if cmap.is_null() {
        return;
    }
    const DIRXADD: [i32; 8] = [1, 0, -1, -2, -1, 0, 1, 2];
    const DIRYADD: [i32; 8] = [1, 2, 1, 0, -1, -2, -1, 0];
    const CENTER_MN: usize = (crate::net::server_map::MAPDX / 2) + (crate::net::server_map::MAPDY / 2) * crate::net::server_map::MAPDX;

    use crate::gui::state::GUI_CFG;
    use crate::net::WORLD;

    unsafe {
        let idx = mn as usize;
        let cell = &mut *cmap.add(idx);
        let raw_cspr = if GUI_CFG.playersprite_override != 0 && idx == CENTER_MN {
            GUI_CFG.playersprite_override
        } else {
            cell.csprite as i32
        };

        let (mut scale, mut cr, mut cg, mut cb, mut light, mut sat) = (0, 0, 0, 0, 0, 0);
        let (mut c1, mut c2, mut c3, mut shine) = (0, 0, 0, 0);
        let cspr = trans_charno(
            raw_cspr,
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
        );

        cell.rc.sprite = get_player_sprite(
            cspr,
            cell.dir as i32 - 1,
            cell.action as i32,
            cell.step as i32,
            cell.duration as i32,
        ) as u32;
        cell.rc.scale = scale as u8;
        cell.rc.shine = shine as u16;
        cell.rc.cr = cr as u8;
        cell.rc.cg = cg as u8;
        cell.rc.cb = cb as u8;
        cell.rc.light = light as u8;
        cell.rc.sat = sat as u8;

        if cell.csprite < 120 {
            let p = &(*(&raw const WORLD.player))[cell.cn as usize];
            cell.rc.c1 = p.c1;
            cell.rc.c2 = p.c2;
            cell.rc.c3 = p.c3;
        } else {
            cell.rc.c1 = c1 as u16;
            cell.rc.c2 = c2 as u16;
            cell.rc.c3 = c3 as u16;
        }

        if cell.duration != 0 && cell.action == 1 {
            let alpha = if crate::RENDER_CFG.interp_enabled != 0 {
                crate::RENDER_CFG.subtick_alpha
            } else {
                0.0
            };
            let mut fstep = cell.step as f32 + alpha;
            let fdur = cell.duration as f32;
            if fstep > fdur {
                fstep = fdur;
            }
            let dir_idx = (cell.dir as usize).wrapping_sub(1).min(7);
            let fx = 20.0 * fstep * DIRXADD[dir_idx] as f32 / fdur;
            let fy = 10.0 * fstep * DIRYADD[dir_idx] as f32 / fdur;
            cell.xadd = (fx + 0.5).floor() as i8;
            cell.yadd = (fy + 0.5).floor() as i8;
            if idx == CENTER_MN {
                PLR_GFX_OFF.fx = fx;
                PLR_GFX_OFF.fy = fy;
            }
        } else {
            cell.xadd = 0;
            cell.yadd = 0;
            if idx == CENTER_MN {
                PLR_GFX_OFF.fx = 0.0;
                PLR_GFX_OFF.fy = 0.0;
            }
        }
    }
}
#[inline]
const fn abs(x: i32) -> i32 { x.abs() }

#[inline]
const fn irgb(r: i32, g: i32, b: i32) -> i32 {
    ((r) << 10) | ((g) << 5) | (b)
}

#[allow(unused_assignments, unused_mut, unused_parens)]

mod anim;
mod char_sprite;

pub use anim::trans_asprite;
pub use char_sprite::trans_charno;

pub struct PlayerGfxOffset {
    pub fx: f32,
    pub fy: f32,
}

pub static mut PLR_GFX_OFF: PlayerGfxOffset = PlayerGfxOffset { fx: 0.0, fy: 0.0 };


/// Subpixel rounding error `(fx - xadd, fy - yadd)` for a walking map cell.
/// Adding this back when drawing character sprites eliminates the +/-0.5 px
/// wobble against the floating-point camera offset.
pub fn cell_subpixel_err(cell: &crate::net::server_map::CMap) -> (f32, f32) {
    const DIRXADD: [i32; 8] = [1, 0, -1, -2, -1, 0, 1, 2];
    const DIRYADD: [i32; 8] = [1, 2, 1, 0, -1, -2, -1, 0];
    if cell.duration == 0 || cell.action != 1 {
        return (0.0, 0.0);
    }
    let alpha = unsafe {
        if crate::RENDER_CFG.interp_enabled != 0 {
            crate::RENDER_CFG.subtick_alpha
        } else {
            0.0
        }
    };
    let mut fstep = cell.step as f32 + alpha;
    let fdur = cell.duration as f32;
    if fstep > fdur {
        fstep = fdur;
    }
    let dir_idx = (cell.dir as usize).wrapping_sub(1).min(7);
    let fx = 20.0 * fstep * DIRXADD[dir_idx] as f32 / fdur;
    let fy = 10.0 * fstep * DIRYADD[dir_idx] as f32 / fdur;
    (fx - cell.xadd as f32, fy - cell.yadd as f32)
}