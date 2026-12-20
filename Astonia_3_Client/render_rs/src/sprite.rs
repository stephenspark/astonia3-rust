//! Sprite classification, offset, layer, alpha, and character animation frame lookups.
//! Direct ABI-compatible port of the pure helper functions in `Astonia_3_Client/moac/sprite.c`.

const GND_LAY: i32 = 100;
const GME_LAY: i32 = 110;

extern "C" {
    static tick: i32;
    static reduce_anim: i32;
}

#[no_mangle]
pub extern "C" fn is_mov_sprite(sprite: i32, itemhint: i32) -> i32 {
    match sprite {
        20039..=20042 // wood door
        | 20122..=20125 // steel door
        | 20152..=20155 // poor wood door
        | 20429..=20432 // dungeon_door
        | 20461..=20464 // castlelike_door
        | 20516..=20519 // moonie_door
        | 20544 | 20545 | 20549 | 20550 // moonie_prison_door
        => -5,
        20664..=20667 // grave_large_door
        | 20695..=20702 // grave_lesssecret_door
        => -9,
        _ => itemhint,
    }
}

#[no_mangle]
pub extern "C" fn is_door_sprite(sprite: i32) -> i32 {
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

#[no_mangle]
pub extern "C" fn is_yadd_sprite(sprite: i32) -> i32 {
    match sprite {
        13103 | 13104 => 29,
        20159..=20162 => 16,
        20158 => 21,
        20569 => 30,
        21047..=21056 | 21067..=21071 => 25,
        20784..=20788 => 26,
        21057..=21060 => 45,
        21061..=21066 => 55,
        21118 => 50,
        21121..=21124 => 30,
        21213 | 21214 => 25,
        21228 => 20,
        21662 => 25,
        50286 => 20,
        14147..=14155 | 14410 => 20,
        15539 => 24,
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn get_chr_height(csprite: i32) -> i32 {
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

#[no_mangle]
pub extern "C" fn get_player_sprite(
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
            step = unsafe { tick } % 16;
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

#[no_mangle]
pub extern "C" fn get_lay_sprite(sprite: i32, lay: i32) -> i32 {
    match sprite {
        14363..=14366 => GND_LAY,
        14004 | 14034 | 14064 | 14096 | 15250 | 20441 | 21196 | 40004 | 50077 | 59159 | 59167
        | 50143 | 20469..=20472 | 20477..=20480 | 23239..=23242 | 60019..=60022 => GME_LAY,
        51096 => GND_LAY - 10,
        _ => lay,
    }
}

#[no_mangle]
pub extern "C" fn get_offset_sprite(sprite: i32, px: *mut i32, py: *mut i32) -> i32 {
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

#[no_mangle]
pub extern "C" fn no_alpha_sprite(sprite: i32) -> i32 {
    if (21430..=21710).contains(&sprite) {
        return 31;
    }
    match sprite {
        21350..=21357 | 21410..=21427 => 16,
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn additional_sprite(sprite: i32, attick: i32) -> i32 {
    match sprite {
        50495..=50498 => 50500 + attick % 6,
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn is_cut_sprite(sprite: i32) -> i32 {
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

#[no_mangle]
pub extern "C" fn trans_csprite(mn: i32, cmap: *mut crate::sv_map::CMap, _attick: i32) {
    if cmap.is_null() {
        return;
    }
    const DIRXADD: [i32; 8] = [1, 0, -1, -2, -1, 0, 1, 2];
    const DIRYADD: [i32; 8] = [1, 2, 1, 0, -1, -2, -1, 0];
    const CENTER_MN: usize = (73 / 2) + (73 / 2) * 73;

    extern "C" {
        static playersprite_override: i32;
        static player: [crate::sv_effects::CPlayer; 2048];
        static mut hd_plr_fxadd: f32;
        static mut hd_plr_fyadd: f32;
    }

    unsafe {
        let idx = mn as usize;
        let cell = &mut *cmap.add(idx);
        let raw_cspr = if playersprite_override != 0 && idx == CENTER_MN {
            playersprite_override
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
            let p = &(*(&raw const player))[cell.cn as usize];
            cell.rc.c1 = p.c1;
            cell.rc.c2 = p.c2;
            cell.rc.c3 = p.c3;
        } else {
            cell.rc.c1 = c1 as u16;
            cell.rc.c2 = c2 as u16;
            cell.rc.c3 = c3 as u16;
        }

        if cell.duration != 0 && cell.action == 1 {
            let alpha = if crate::hd_interp_enabled != 0 {
                crate::hd_subtick_alpha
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
                hd_plr_fxadd = fx;
                hd_plr_fyadd = fy;
            }
        } else {
            cell.xadd = 0;
            cell.yadd = 0;
            if idx == CENTER_MN {
                hd_plr_fxadd = 0.0;
                hd_plr_fyadd = 0.0;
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

#[no_mangle]
#[allow(unused_assignments, unused_mut, unused_parens)]
pub extern "C" fn trans_charno(
    mut csprite: i32,
    pscale: *mut i32,
    pcr: *mut i32,
    pcg: *mut i32,
    pcb: *mut i32,
    plight: *mut i32,
    psat: *mut i32,
    pc1: *mut i32,
    pc2: *mut i32,
    pc3: *mut i32,
    pshine: *mut i32,
) -> i32 {
    let mut scale: i32 = 100;
    let mut cr: i32 = 0;
    let mut cg: i32 = 0;
    let mut cb: i32 = 0;
    let mut light: i32 = 0;
    let mut sat: i32 = 0;
    let mut c1: i32 = 0;
    let mut c2: i32 = 0;
    let mut c3: i32 = 0;
    let mut shine: i32 = 0;
    let mut helper: i32 = 0;
    let _ = helper;

    match csprite {
        121 => {
            csprite=8;
            scale=105;
        }
        122 => {
            csprite=8;
            scale=110;
        }
        123 => {
            csprite=8;
            scale=115;
        }
        124 => {
            csprite=8;
            scale=120;
        }
        125 => {
            csprite=16;
            scale=100;
            cb=50;
        }
        126 => {
            csprite=16;
            scale=100;
            cr=50;
        }
        127 => {
            csprite=16;
            scale=120;
        }
        134 => {
            csprite=21;
            scale=60;
            light=-50;
            cg=80;
        }
        135 => {
            csprite=22;
            scale=75;
        }
        136 => {
            csprite=22;
            scale=100;
        }
        137 => {
            csprite=22;
            scale=100;
        }
        138 => {
            csprite=22;
            scale=110;
        }
        139 => {
            csprite=22;
            scale=125;
        }
        140 => {
            csprite=13;
            scale=90;
            c3=0x001f;
        }
        141 => {
            csprite=13;
            scale=105;
            c3=0x03700;
        }
        142 => {
            csprite=13;
            scale=95;
            c3=0x7c1f;
        }
        143 => {
            csprite=4;
            scale=90;
            c3=0x001f;
        }
        144 => {
            csprite=4;
            scale=105;
            c3=0x03700;
        }
        145 => {
            csprite=4;
            scale=95;
            c3=0x7c1f;
        }
        146 => {
            csprite=2;
            c1=0x4108;
            c2=0x1884;
            c3=0x2884;
        }
        147 => {
            csprite=4;
            c1=0x1092;
            c2=0x49c8;
            c3=0x1092;
        }
        148 => {
            csprite=1;
            c1=0x2108;
            c2=0x6284;
            c3=0x318C;
        }
        149 => {
            csprite=2;
            c1=0x4108;
            c2=0x1884;
            c3=0x2884;
        }
        150 => {
            csprite=3;
            c1=0x4252;
            c2=0x40C6;
            c3=0x294A;
        }
        151 => {
            csprite=2;
            c1=0x4863;
            c2=0x5A44;
            c3=0x5a44;
        }
        152 => {
            csprite=1;
            c1=0x18c6;
            c2=0x3104;
            c3=0x2108;
        }
        153 => {
            csprite=2;
            c1=0x1098;
            c2=0x3104;
            c3=0x1090;
        }
        154 => {
            csprite=29;
            scale=95;
            sat=10;
            cr=50;
        }
        155 => {
            csprite=29;
            sat=10;
            cr=70;
        }
        156 => {
            csprite=30;
        }
        157 => {
            csprite=39;
            helper=unsafe { tick }&31;
            if helper>15 { helper=32-helper; }
            if unsafe { reduce_anim != 0 } { helper=16; }
            sat=5;
            light=-80;
            cr=60+helper*3;
        }
        158 => {
            csprite=2;
            c1=0x108c;
            c2=0x3d88;
            c3=0x108c;
        }
        159 => {
            csprite=4;
            c1=0x108c;
            c2=0x3d88;
            c3=0x108c;
        }
        160 => {
            csprite=2;
            c1=0x108c;
            c2=0x48c0;
            c3=0x3842;
        }
        161 => {
            csprite=4;
            c1=0x108c;
            c2=0x48c0;
            c3=0x3842;
        }
        162 => {
            csprite=2;
            c1=0x108c;
            c2=0x4a04;
            c3=0x3842;
        }
        163 => {
            csprite=4;
            c1=0x108c;
            c2=0x4a04;
            c3=0x3842;
        }
        164 => {
            csprite=2;
            c1=0x2188;
            c2=0x18c6;
            c3=0x1204;
        }
        165 => {
            csprite=4;
            c1=0x2188;
            c2=0x18c6;
            c3=0x1204;
        }
        166 => {
            csprite=2;
            c1=0x2188;
            c2=0x4a04;
            c3=0x1204;
        }
        167 => {
            csprite=4;
            c1=0x2188;
            c2=0x4a04;
            c3=0x1204;
        }
        168 => {
            csprite=2;
            c1=0x2188;
            c2=0x3d88;
            c3=0x3842;
        }
        169 => {
            csprite=4;
            c1=0x2188;
            c2=0x3d88;
            c3=0x3842;
        }
        170 => {
            csprite=2;
            c1=0x4a52;
            c2=0x18c6;
            c3=0x2108;
        }
        171 => {
            csprite=4;
            c1=0x4a52;
            c2=0x18c6;
            c3=0x2108;
        }
        173 => {
            csprite=8;
            scale=110;
            cr=50;
        }
        174 => {
            csprite=8;
            scale=110;
            cb=50;
        }
        176 => {
            csprite=1;
            c1=0x18cc;
            c2=0x5a68;
            c3=0x5ad6;
        }
        177 => {
            csprite=3;
            c1=0x18cc;
            c2=0x5a68;
            c3=0x5ad6;
        }
        178 => {
            csprite=1;
            c1=0x5294;
            c2=0x14a5;
            c3=0x108c;
        }
        179 => {
            csprite=3;
            c1=0x5294;
            c2=0x14a5;
            c3=0x108c;
        }
        180 => {
            csprite=1;
            c1=0x481c;
            c2=0x394a;
            c3=0x3084;
        }
        181 => {
            csprite=3;
            c1=0x481c;
            c2=0x394a;
            c3=0x3084;
        }
        182 => {
            csprite=1;
            c1=0x18cc;
            c2=0x394a;
            c3=0x5ad6;
        }
        183 => {
            csprite=3;
            c1=0x18cc;
            c2=0x394a;
            c3=0x5ad6;
        }
        184 => {
            csprite=1;
            c1=0x5294;
            c2=0x5a68;
            c3=0x108c;
        }
        185 => {
            csprite=3;
            c1=0x5294;
            c2=0x5a68;
            c3=0x108c;
        }
        186 => {
            csprite=1;
            c1=0x481c;
            c2=0x14a5;
            c3=0x3084;
        }
        187 => {
            csprite=3;
            c1=0x481c;
            c2=0x14a5;
            c3=0x3084;
        }
        188 => {
            csprite=1;
            c1=0x320c;
            c2=0x4944;
            c3=0x4084;
        }
        189 => {
            csprite=3;
            c1=0x320c;
            c2=0x4944;
            c3=0x4084;
        }
        190 => {
            csprite=33;
            cr=50;
        }
        200 => {
            csprite=54;
            c1=0x3def;
            c2=0x0300;
            c3=0x4108;
        }
        201 => {
            csprite=59;
            c1=0x4042;
            c2=0x2118;
            c3=0x4210;
        }
        202 => {
            csprite=47;
            c1=0x1204;
            c2=0x1184;
            c3=0x1CE7;
        }
        203 => {
            csprite=47;
            c1=0x2308;
            c2=0x4310;
            c3=0x3108;
        }
        204 => {
            csprite=55;
            c1=0x6050;
            c2=0x0858;
            c3=0x0858;
        }
        205 => {
            csprite=49;
            c1=0x3def;
            c2=0x294a;
            c3=0x5220;
        }
        206 => {
            csprite=52;
            c1=0x4980;
            c2=0x4a40;
            c3=0x0000;
        }
        207 => {
            csprite=54;
            c1=0x3def;
            c2=0x294a;
            c3=0x5220;
        }
        208 => {
            csprite=49;
            c1=0x70e7;
            c2=0x4084;
            c3=0x730c;
        }
        209 => {
            csprite=49;
            c1=0x2884;
            c2=0x2884;
            c3=0x1ce7;
        }
        210 => {
            csprite=49;
            c1=0x21c8;
            c2=0x4108;
            c3=0x59e7;
        }
        211 => {
            csprite=49;
            c1=0x21c8;
            c2=0x4108;
            c3=0x4948;
        }
        212 => {
            csprite=49;
            c1=0x21c8;
            c2=0x4108;
            c3=0x14a5;
        }
        213 => {
            csprite=57;
            c1=0x739c;
            c2=0x739c;
            c3=0x1ce7;
        }
        214 => {
            csprite=57;
            c1=0x5294;
            c2=0x5294;
            c3=0x3d47;
        }
        215 => {
            csprite=49;
            c1=0x5294;
            c2=0x5294;
            c3=0x3d47;
        }
        216 => {
            csprite=43;
            light=40;
        }
        217 => {
            csprite=43;
            light=40;
            cr=10;
        }
        218 => {
            csprite=43;
            light=40;
            cb=10;
        }
        219 => {
            csprite=43;
            light=40;
            cg=10;
        }
        220 => {
            csprite=36;
            light=-10;
            cg=20;
            scale=90;
        }
        221 => {
            csprite=36;
            light=-10;
            cg=20;
            scale=100;
        }
        222 => {
            csprite=36;
            light=-10;
            cg=20;
            scale=110;
        }
        223 => {
            csprite=35;
            cg=10;
            scale=90;
        }
        224 => {
            csprite=35;
            cg=10;
            scale=100;
        }
        225 => {
            csprite=35;
            cg=10;
            scale=110;
        }
        226 => {
            csprite=42;
            sat=15;
            cb=60;
            light=100;
            scale=110;
        }
        227 => {
            csprite=39;
            sat=12;
            cb=15;
            light=30;
            scale=110;
        }
        228 => {
            csprite=44;
            sat=15;
            cb=60;
            light=100;
        }
        229 => {
            csprite=59;
            c1=0x5000;
            c2=0x3ca5;
            c3=0x5294;
        }
        230 => {
            csprite=47;
            c1=0x5000;
            c2=0x3ca5;
            c3=0x5294;
        }
        231 => {
            csprite=47;
            c1=0x21e8;
            c2=0x1144;
            c3=0x1ce7;
            scale=95;
        }
        232 => {
            csprite=47;
            c1=0x3c05;
            c2=0x6012;
            c3=0x5ad6;
        }
        233 => {
            csprite=47;
            c1=0x6fb7;
            c2=0x2110;
            c3=0x5ad6;
        }
        234 => {
            csprite=54;
            c1=0x6fb7;
            c2=0x2110;
            c3=0x5ad6;
        }
        235 => {
            csprite=55;
            c1=irgb(31, 0, 0);
            c2=irgb(31, 0, 0);
            c3=0x5ad6;
        }
        236 => {
            csprite=55;
            c1=irgb( 0,31, 0);
            c2=irgb( 0,31, 0);
            c3=0x5ad6;
        }
        237 => {
            csprite=55;
            c1=irgb( 0, 0,31);
            c2=irgb( 0, 0,31);
            c3=0x5ad6;
        }
        238 => {
            csprite=55;
            c1=irgb(31, 31, 0);
            c2=irgb(31, 31, 0);
            c3=0x5ad6;
        }
        239 => {
            csprite=55;
            c1=irgb(31, 0, 31);
            c2=irgb(31, 0, 31);
            c3=0x5ad6;
        }
        240 => {
            csprite=55;
            c1=irgb( 0,31,31);
            c2=irgb( 0,31,31);
            c3=0x5ad6;
        }
        241 => {
            csprite=55;
            c1=irgb(31, 16, 16);
            c2=irgb(31, 16, 16);
            c3=0x5ad6;
        }
        242 => {
            csprite=55;
            c1=irgb(16, 16, 31);
            c2=irgb(16, 16, 31);
            c3=0x5ad6;
        }
        243 => {
            csprite=33;
            sat=20;
            light=0;
            shine=0;
            scale=80;
        }
        244 => {
            csprite=33;
            sat=20;
            light=10;
            shine=10;
            scale=85;
        }
        245 => {
            csprite=33;
            sat=20;
            light=20;
            shine=20;
            scale=90;
        }
        246 => {
            csprite=33;
            sat=20;
            light=30;
            shine=30;
            scale=95;
        }
        247 => {
            csprite=33;
            sat=20;
            light=40;
            shine=40;
            scale=100;
        }
        248 => {
            csprite=33;
            sat=20;
            light=50;
            shine=50;
            scale=105;
        }
        249 => {
            csprite=33;
            sat=20;
            light=60;
            shine=60;
            scale=110;
        }
        250 => {
            csprite=33;
            sat=20;
            light=70;
            shine=70;
            scale=115;
        }
        251 => {
            csprite=33;
            sat=20;
            light=35;
            shine=35;
            scale=80;
            cr=50;
            cg=50;
        }
        252 => {
            csprite=33;
            sat=20;
            light=40;
            shine=40;
            scale=85;
            cr=50;
            cg=50;
        }
        253 => {
            csprite=33;
            sat=20;
            light=45;
            shine=45;
            scale=90;
            cr=50;
            cg=50;
        }
        254 => {
            csprite=33;
            sat=20;
            light=50;
            shine=50;
            scale=95;
            cr=50;
            cg=50;
        }
        255 => {
            csprite=33;
            sat=20;
            light=55;
            shine=55;
            scale=100;
            cr=50;
            cg=50;
        }
        256 => {
            csprite=33;
            sat=20;
            light=60;
            shine=60;
            scale=105;
            cr=50;
            cg=50;
        }
        257 => {
            csprite=33;
            sat=20;
            light=65;
            shine=65;
            scale=110;
            cr=50;
            cg=50;
        }
        258 => {
            csprite=33;
            sat=20;
            light=70;
            shine=70;
            scale=115;
            cr=50;
            cg=50;
        }
        259 => {
            csprite=55;
            c1=irgb(24, 8, 8);
            c2=irgb(24, 8, 8);
            c3=0x5ad6;
        }
        260 => {
            csprite=55;
            c1=irgb( 8,24, 8);
            c2=irgb( 8,24, 8);
            c3=0x5ad6;
        }
        261 => {
            csprite=55;
            c1=irgb( 8, 8,24);
            c2=irgb( 8, 8,24);
            c3=0x5ad6;
        }
        262 => {
            csprite=55;
            c1=irgb(24, 24, 8);
            c2=irgb(24, 24, 8);
            c3=0x5ad6;
        }
        263 => {
            csprite=55;
            c1=irgb(24, 8, 24);
            c2=irgb(24, 8, 24);
            c3=0x5ad6;
        }
        264 => {
            csprite=55;
            c1=irgb( 8,24,24);
            c2=irgb( 8,24,24);
            c3=0x5ad6;
        }
        265 => {
            csprite=55;
            c1=irgb(24, 24, 24);
            c2=irgb(24, 24, 24);
            c3=0x5ad6;
        }
        266 => {
            csprite=55;
            c1=irgb(16, 16, 16);
            c2=irgb(16, 16, 16);
            c3=0x5ad6;
        }
        267 => {
            csprite=50;
            c1=irgb(31, 0, 0);
            c2=irgb(31, 0, 0);
            c3=0x5ad6;
        }
        268 => {
            csprite=50;
            c1=irgb( 0,31, 0);
            c2=irgb( 0,31, 0);
            c3=0x5ad6;
        }
        269 => {
            csprite=50;
            c1=irgb( 0, 0,31);
            c2=irgb( 0, 0,31);
            c3=0x5ad6;
        }
        270 => {
            csprite=50;
            c1=irgb(31, 31, 0);
            c2=irgb(31, 31, 0);
            c3=0x5ad6;
        }
        271 => {
            csprite=50;
            c1=irgb(31, 0, 31);
            c2=irgb(31, 0, 31);
            c3=0x5ad6;
        }
        272 => {
            csprite=50;
            c1=irgb( 0,31,31);
            c2=irgb( 0,31,31);
            c3=0x5ad6;
        }
        273 => {
            csprite=50;
            c1=irgb(31, 16, 16);
            c2=irgb(31, 16, 16);
            c3=0x5ad6;
        }
        274 => {
            csprite=50;
            c1=irgb(16, 16, 31);
            c2=irgb(16, 16, 31);
            c3=0x5ad6;
        }
        275 => {
            csprite=50;
            c1=irgb(24, 8, 8);
            c2=irgb(24, 8, 8);
            c3=0x5ad6;
        }
        276 => {
            csprite=50;
            c1=irgb( 8,24, 8);
            c2=irgb( 8,24, 8);
            c3=0x5ad6;
        }
        277 => {
            csprite=50;
            c1=irgb( 8, 8,24);
            c2=irgb( 8, 8,24);
            c3=0x5ad6;
        }
        278 => {
            csprite=50;
            c1=irgb(24, 24, 8);
            c2=irgb(24, 24, 8);
            c3=0x5ad6;
        }
        279 => {
            csprite=50;
            c1=irgb(24, 8, 24);
            c2=irgb(24, 8, 24);
            c3=0x5ad6;
        }
        280 => {
            csprite=50;
            c1=irgb( 8,24,24);
            c2=irgb( 8,24,24);
            c3=0x5ad6;
        }
        281 => {
            csprite=50;
            c1=irgb(24, 24, 24);
            c2=irgb(24, 24, 24);
            c3=0x5ad6;
        }
        282 => {
            csprite=50;
            c1=irgb(16, 16, 16);
            c2=irgb(16, 16, 16);
            c3=0x5ad6;
        }
        283 => {
            csprite=51;
            c1=irgb(31, 0, 0);
            c2=irgb(31, 0, 0);
            c3=0x5ad6;
        }
        284 => {
            csprite=51;
            c1=irgb( 0,31, 0);
            c2=irgb( 0,31, 0);
            c3=0x5ad6;
        }
        285 => {
            csprite=51;
            c1=irgb( 0, 0,31);
            c2=irgb( 0, 0,31);
            c3=0x5ad6;
        }
        286 => {
            csprite=51;
            c1=irgb(31, 31, 0);
            c2=irgb(31, 31, 0);
            c3=0x5ad6;
        }
        287 => {
            csprite=51;
            c1=irgb(31, 0, 31);
            c2=irgb(31, 0, 31);
            c3=0x5ad6;
        }
        288 => {
            csprite=51;
            c1=irgb( 0,31,31);
            c2=irgb( 0,31,31);
            c3=0x5ad6;
        }
        289 => {
            csprite=51;
            c1=irgb(31, 16, 16);
            c2=irgb(31, 16, 16);
            c3=0x5ad6;
        }
        290 => {
            csprite=51;
            c1=irgb(16, 16, 31);
            c2=irgb(16, 16, 31);
            c3=0x5ad6;
        }
        291 => {
            csprite=51;
            c1=irgb(24, 8, 8);
            c2=irgb(24, 8, 8);
            c3=0x5ad6;
        }
        292 => {
            csprite=51;
            c1=irgb( 8,24, 8);
            c2=irgb( 8,24, 8);
            c3=0x5ad6;
        }
        293 => {
            csprite=51;
            c1=irgb( 8, 8,24);
            c2=irgb( 8, 8,24);
            c3=0x5ad6;
        }
        294 => {
            csprite=51;
            c1=irgb(24, 24, 8);
            c2=irgb(24, 24, 8);
            c3=0x5ad6;
        }
        295 => {
            csprite=51;
            c1=irgb(24, 8, 24);
            c2=irgb(24, 8, 24);
            c3=0x5ad6;
        }
        296 => {
            csprite=51;
            c1=irgb( 8,24,24);
            c2=irgb( 8,24,24);
            c3=0x5ad6;
        }
        297 => {
            csprite=51;
            c1=irgb(24, 24, 24);
            c2=irgb(24, 24, 24);
            c3=0x5ad6;
        }
        298 => {
            csprite=51;
            c1=irgb(16, 16, 16);
            c2=irgb(16, 16, 16);
            c3=0x5ad6;
        }
        299 => {
            csprite=8;
            cg=5;
            light=-80;
            shine=70;
        }
        300 => {
            csprite=24;
            cr=20;
            cg=20;
            light=10;
            scale=80;
        }
        301 => {
            csprite=24;
            cr=25;
            light=-40;
            shine=0;
        }
        302 => {
            csprite=24;
            sat=8;
            light=20;
            scale=105;
        }
        303 => {
            csprite=24;
            cg=10;
            light=-20;
            shine=10;
            scale=110;
        }
        304 => {
            csprite=24;
            cg=10;
            light=-20;
            shine=25;
            scale=150;
        }
        305 => {
            csprite=58;
            c1=irgb(16, 16, 31);
            c2=irgb(4, 4, 12);
            c3=irgb(28, 24, 0);
        }
        306 => {
            csprite=12;
            sat=10;
            light=30;
        }
        307 => {
            csprite=19;
            sat=8;
            cr=15;
            light=15;
            scale=120;
        }
        308 => {
            csprite=21;
            cg=120;
            light=-125;
            scale=80;
        }
        309 => {
            csprite=21;
            cg=120;
            light=-125;
            scale=120;
        }
        310 => {
            csprite=40;
            cg=40;
            light=-10;
        }
        311 => {
            csprite=46;
            c1=0x41aa;
            c2=0x360a;
            c3=0x7f92;
            scale=80;
            shine=25;
        }
        312 => {
            csprite=53;
            c1=0x41aa;
            c2=0x360a;
            c3=0x7f92;
        }
        313 => {
            csprite=58;
            c1=irgb(18, 18, 18);
            c2=irgb(22, 22, 22);
            c3=irgb(12, 7, 6);
        }
        314 => {
            csprite=13;
            c3=0x3def;
        }
        315 => {
            csprite=54;
            c1=0x7380;
            c2=0x739c;
        }
        316 => {
            csprite=59;
            c1=0x7380;
            c2=0x739c;
            c3=0x739c;
        }
        317 => {
            csprite=113;
            c1=0x4829;
            c2=0x18EF;
            c3=0x6646;
        }
        318 => {
            csprite=111;
            c1=0x4829;
            c2=0x18EF;
            c3=0x6646;
        }
        319 => {
            csprite=30;
            light=-50;
            cg=40;
        }
        320 => {
            csprite=49;
            c1=0x2421;
            c2=0x3C22;
            c3=0x6646;
        }
        321 => {
            csprite=49;
            c1=0x3031;
            c2=0x2837;
            c3=0x1C42;
        }
        322 => {
            csprite=41;
            cr=10;
            scale=110;
        }
        323 => {
            csprite=41;
            cr=10;
            scale=120;
        }
        324 => {
            csprite=13;
            c3=0x6E82;
            cg=70;
            light=-10;
        }
        325 => {
            csprite=9;
            cg=20;
            scale=110;
            light=-10;
        }
        326 => {
            csprite=9;
            cr=20;
            scale=110;
            light=-10;
        }
        327 => {
            csprite=9;
            scale=110;
            light=-10;
        }
        328 => {
            csprite=21;
            cr=120;
            cg=60;
            light=-125;
        }
        329 => {
            csprite=21;
            cr=100;
            cg=80;
            light=-125;
        }
        330 => {
            csprite=21;
            cr=120;
            cg=30;
            light=-125;
        }
        331 => {
            csprite=36;
            light=-10;
            cr=20;
            scale=100;
        }
        332 => {
            csprite=43;
            light=50;
            cr=10;
            shine=20;
        }
        333 => {
            csprite=8;
            shine=20;
            light=-20;
        }
        334 => {
            csprite=43;
            light=30;
            sat=20;
        }
        335 => {
            csprite=19;
            sat=20;
            cr=40;
            cg=30;
            light=40;
            scale=95;
        }
        336 => {
            csprite=19;
            sat=20;
            cr=40;
            cg=35;
            light=45;
        }
        337 => {
            csprite=19;
            sat=20;
            cr=45;
            cg=30;
            light=20;
            scale=105;
        }
        338 => {
            csprite=19;
            sat=20;
            light=125;
            scale=110;
        }
        339 => {
            csprite=14;
            c1=0x2965;
            c2=0x318D;
            c3=0x4DC1;
        }
        340 => {
            csprite=14;
            c1=0x2965;
            c2=0x318D;
            c3=0x1C41;
        }
        341 => {
            csprite=11;
            c1=0x2165;
            c2=0x30A5;
            c3=0x1C41;
        }
        342 => {
            csprite=11;
            c1=0x2172;
            c2=0x1C2E;
            c3=0x1C4E;
        }
        343 => {
            csprite=11;
            c1=0x2172;
            c2=0x198A;
            c3=0x1C4E;
        }
        344 => {
            csprite=48;
            c1=0x2A5F;
            c2=0x4A55;
            c3=0x3421;
        }
        345 => {
            csprite=48;
            c1=0x52DF;
            c2=0x4A55;
            c3=0x3421;
        }
        346 => {
            csprite=34;
            c1=0x7FFF;
            c2=0x56B5;
            c3=0x7FDF;
        }
        347 => {
            csprite=34;
            c1=0x5C34;
            c2=0x3C54;
            c3=0x7FDF;
        }
        348 => {
            csprite=34;
            c1=0x7329;
            c2=0x6681;
            c3=0x7FDF;
        }
        349 => {
            csprite=34;
            c1=0x2C39;
            c2=0x1CEF;
            c3=0x7FDF;
        }
        350 => {
            csprite=35;
            cr=20;
            cb=40;
            light=-20;
        }
        351 => {
            csprite=100;
            c1=0x0819;
            c2=0x2014;
            c3=0x5E00;
        }
        352 => {
            csprite=110;
            c1=0x0819;
            c2=0x2014;
            c3=0x5E00;
        }
        353 => {
            csprite=35;
            sat=20;
            cr=40;
        }
        354 => {
            csprite=35;
            sat=20;
            cg=40;
        }
        355 => {
            csprite=35;
            sat=20;
            cb=40;
        }
        356 => {
            csprite=35;
            sat=20;
            cr=40;
            cg=40;
        }
        357 => {
            csprite=35;
            sat=20;
            light=40;
        }
        360 => {
            csprite=45;
            c1=0x0431;
            c2=0x2110;
            c3=0x6622;
        }
        361 => {
            csprite=39;
            sat=20;
            light=-50;
            cr=30;
        }
        400 => {
            csprite=16;
            scale=180;
        }
        401 => {
            csprite=22;
            c1=0x3D88;
            c2=0x3D46;
            c3=0x6A8C;
            scale=96;
        }
        402 => {
            csprite=22;
            c1=0x3D88;
            c2=0x2D26;
            c3=0x34E6;
            scale=90;
        }
        403 => {
            csprite=22;
            c1=0x3D88;
            c2=0x2D26;
            c3=0x4D50;
            scale=96;
        }
        404 => {
            csprite=22;
            c1=0x3D88;
            c2=0x2D26;
            c3=0x6F0F;
            scale=100;
        }
        405 => {
            csprite=22;
            c1=0x55A6;
            c2=0x1839;
            c3=0x5568;
            scale=95;
        }
        406 => {
            csprite=32;
            scale=110;
        }
        407 => {
            csprite=27;
            scale=110;
        }
        408 => {
            csprite=29;
            scale=110;
        }
        409 => {
            csprite=34;
            c1=0x7D31;
            c2=0x316B;
            c3=0x5568;
        }
        411 => {
            csprite=34;
            c1=0x6E0C;
            c2=0x62B5;
            c3=0x5568;
        }
        412 => {
            csprite=42;
            cr=40;
            cg=70;
            cb=60;
        }
        410 => {
            csprite=34;
            c1=0x7D21;
            c2=0x7BBC;
            c3=0x5568;
        }
        413 => {
            csprite=48;
            c1=0x197A;
            c2=0x4A55;
            c3=0x3421;
        }
        414 => {
            csprite=48;
            c1=0x7063;
            c2=0x4A55;
            c3=0x3421;
        }
        415 => {
            csprite=48;
            c1=0x7F28;
            c2=0x7F28;
            c3=0x7F28;
        }
        416 => {
            csprite=48;
            c1=0xFFFF;
            c2=0xFFFF;
            c3=0xFFFF;
        }
        417 => {
            csprite=39;
            scale=100;
        }
        418 => {
            csprite=39;
            scale=103;
        }
        419 => {
            csprite=39;
            scale=116;
        }
        420 => {
            csprite=39;
            scale=119;
        }
        421 => {
            csprite=39;
            scale=112;
        }
        422 => {
            csprite=39;
            scale=115;
        }
        423 => {
            csprite=39;
            scale=118;
        }
        424 => {
            csprite=39;
            scale=121;
        }
        425 => {
            csprite=39;
            scale=124;
        }
        426 => {
            csprite=39;
            scale=127;
        }
        500 => {
            csprite=55;
            c1=irgb(31, 24, 24);
            c2=irgb(31, 24, 24);
            c3=0x5ad6;
        }
        501 => {
            csprite=55;
            c1=irgb(24, 31, 24);
            c2=irgb(24, 31, 24);
            c3=0x5ad6;
        }
        502 => {
            csprite=55;
            c1=irgb(24, 24, 31);
            c2=irgb(24, 24, 31);
            c3=0x5ad6;
        }
        503 => {
            csprite=55;
            c1=irgb(31, 31, 24);
            c2=irgb(31, 31, 24);
            c3=0x5ad6;
        }
        504 => {
            csprite=55;
            c1=irgb(31, 24, 31);
            c2=irgb(31, 24, 31);
            c3=0x5ad6;
        }
        505 => {
            csprite=55;
            c1=irgb(24, 31, 31);
            c2=irgb(24, 31, 31);
            c3=0x5ad6;
        }
        506 => {
            csprite=55;
            c1=irgb(31, 8, 8);
            c2=irgb(31, 8, 8);
            c3=0x5ad6;
        }
        507 => {
            csprite=55;
            c1=irgb( 8, 8,31);
            c2=irgb( 8, 8,31);
            c3=0x5ad6;
        }
        508 => {
            csprite=55;
            c1=irgb(16, 8, 8);
            c2=irgb(16, 8, 8);
            c3=0x5ad6;
        }
        509 => {
            csprite=55;
            c1=irgb( 8,16, 8);
            c2=irgb( 8,16, 8);
            c3=0x5ad6;
        }
        510 => {
            csprite=55;
            c1=irgb( 8, 8,16);
            c2=irgb( 8, 8,16);
            c3=0x5ad6;
        }
        511 => {
            csprite=55;
            c1=irgb(16, 16, 8);
            c2=irgb(16, 16, 8);
            c3=0x5ad6;
        }
        512 => {
            csprite=55;
            c1=irgb(16, 8, 16);
            c2=irgb(16, 8, 16);
            c3=0x5ad6;
        }
        513 => {
            csprite=55;
            c1=irgb( 8,16,16);
            c2=irgb( 8,16,16);
            c3=0x5ad6;
        }
        514 => {
            csprite=55;
            c1=irgb( 8,31, 8);
            c2=irgb( 8,31, 8);
            c3=0x5ad6;
        }
        515 => {
            csprite=55;
            c1=irgb(31, 8, 31);
            c2=irgb(31, 8, 31);
            c3=0x5ad6;
        }
        516 => {
            csprite=50;
            c1=irgb(31, 24, 24);
            c2=irgb(31, 24, 24);
            c3=0x5ad6;
        }
        517 => {
            csprite=50;
            c1=irgb(24, 31, 24);
            c2=irgb(24, 31, 24);
            c3=0x5ad6;
        }
        518 => {
            csprite=50;
            c1=irgb(24, 24, 31);
            c2=irgb(24, 24, 31);
            c3=0x5ad6;
        }
        519 => {
            csprite=50;
            c1=irgb(31, 31, 24);
            c2=irgb(31, 31, 24);
            c3=0x5ad6;
        }
        520 => {
            csprite=50;
            c1=irgb(31, 24, 31);
            c2=irgb(31, 24, 31);
            c3=0x5ad6;
        }
        521 => {
            csprite=50;
            c1=irgb(24, 31, 31);
            c2=irgb(24, 31, 31);
            c3=0x5ad6;
        }
        522 => {
            csprite=50;
            c1=irgb(31, 8, 8);
            c2=irgb(31, 8, 8);
            c3=0x5ad6;
        }
        523 => {
            csprite=50;
            c1=irgb( 8, 8,31);
            c2=irgb( 8, 8,31);
            c3=0x5ad6;
        }
        524 => {
            csprite=50;
            c1=irgb(16, 8, 8);
            c2=irgb(16, 8, 8);
            c3=0x5ad6;
        }
        525 => {
            csprite=50;
            c1=irgb( 8,16, 8);
            c2=irgb( 8,16, 8);
            c3=0x5ad6;
        }
        526 => {
            csprite=50;
            c1=irgb( 8, 8,16);
            c2=irgb( 8, 8,16);
            c3=0x5ad6;
        }
        527 => {
            csprite=50;
            c1=irgb(16, 16, 8);
            c2=irgb(16, 16, 8);
            c3=0x5ad6;
        }
        528 => {
            csprite=50;
            c1=irgb(16, 8, 16);
            c2=irgb(16, 8, 16);
            c3=0x5ad6;
        }
        529 => {
            csprite=50;
            c1=irgb( 8,16,16);
            c2=irgb( 8,16,16);
            c3=0x5ad6;
        }
        530 => {
            csprite=50;
            c1=irgb( 8,31, 8);
            c2=irgb( 8,31, 8);
            c3=0x5ad6;
        }
        531 => {
            csprite=50;
            c1=irgb(31, 8, 31);
            c2=irgb(31, 8, 31);
            c3=0x5ad6;
        }
        532 => {
            csprite=51;
            c1=irgb(31, 24, 24);
            c2=irgb(31, 24, 24);
            c3=0x5ad6;
        }
        533 => {
            csprite=51;
            c1=irgb(24, 31, 24);
            c2=irgb(24, 31, 24);
            c3=0x5ad6;
        }
        534 => {
            csprite=51;
            c1=irgb(24, 24, 31);
            c2=irgb(24, 24, 31);
            c3=0x5ad6;
        }
        535 => {
            csprite=51;
            c1=irgb(31, 31, 24);
            c2=irgb(31, 31, 24);
            c3=0x5ad6;
        }
        536 => {
            csprite=51;
            c1=irgb(31, 24, 31);
            c2=irgb(31, 24, 31);
            c3=0x5ad6;
        }
        537 => {
            csprite=51;
            c1=irgb(24, 31, 31);
            c2=irgb(24, 31, 31);
            c3=0x5ad6;
        }
        538 => {
            csprite=51;
            c1=irgb(31, 8, 8);
            c2=irgb(31, 8, 8);
            c3=0x5ad6;
        }
        539 => {
            csprite=51;
            c1=irgb( 8, 8,31);
            c2=irgb( 8, 8,31);
            c3=0x5ad6;
        }
        540 => {
            csprite=51;
            c1=irgb(16, 8, 8);
            c2=irgb(16, 8, 8);
            c3=0x5ad6;
        }
        541 => {
            csprite=51;
            c1=irgb( 8,16, 8);
            c2=irgb( 8,16, 8);
            c3=0x5ad6;
        }
        542 => {
            csprite=51;
            c1=irgb( 8, 8,16);
            c2=irgb( 8, 8,16);
            c3=0x5ad6;
        }
        543 => {
            csprite=51;
            c1=irgb(16, 16, 8);
            c2=irgb(16, 16, 8);
            c3=0x5ad6;
        }
        544 => {
            csprite=51;
            c1=irgb(16, 8, 16);
            c2=irgb(16, 8, 16);
            c3=0x5ad6;
        }
        545 => {
            csprite=51;
            c1=irgb( 8,16,16);
            c2=irgb( 8,16,16);
            c3=0x5ad6;
        }
        546 => {
            csprite=51;
            c1=irgb( 8,31, 8);
            c2=irgb( 8,31, 8);
            c3=0x5ad6;
        }
        547 => {
            csprite=51;
            c1=irgb(31, 8, 31);
            c2=irgb(31, 8, 31);
            c3=0x5ad6;
        }
        550 => {
            csprite=19;
            sat=10;
            cr=5;
            light=-5;
            scale=135;
        }
        551 => {
            csprite=37;
            sat=10;
            cr=5;
            light=-50;
        }
        552 => {
            csprite=30;
            light=-40;
            sat=10;
            cg=30;
            scale=80;
        }
        553 => {
            csprite=30;
            light=-40;
            sat=10;
            cg=30;
            scale=90;
        }
        554 => {
            csprite=30;
            light=-40;
            sat=10;
            cg=30;
            scale=100;
        }
        555 => {
            csprite=30;
            light=-40;
            sat=10;
            cg=30;
            scale=110;
        }
        556 => {
            csprite=30;
            light=10;
            sat=15;
            cb=20;
            scale= 60;
        }
        557 => {
            csprite=30;
            light=10;
            sat=15;
            cb=20;
            scale= 80;
        }
        558 => {
            csprite=30;
            light=10;
            sat=15;
            cb=20;
            scale=100;
        }
        559 => {
            csprite=30;
            light=10;
            sat=15;
            cb=20;
            scale=120;
        }
        560 => {
            csprite=30;
            light=10;
            sat=15;
            cb=20;
            scale=140;
        }
        561 => {
            csprite=30;
            light=10;
            sat=15;
            cb=20;
            scale=160;
        }
        562 => {
            csprite=30;
            light=-20;
            sat=15;
            cr=60;
            scale= 60;
        }
        563 => {
            csprite=30;
            light=-20;
            sat=15;
            cr=60;
            scale= 80;
        }
        564 => {
            csprite=30;
            light=-20;
            sat=15;
            cr=60;
            scale=100;
        }
        565 => {
            csprite=30;
            light=-20;
            sat=15;
            cr=60;
            scale=120;
        }
        566 => {
            csprite=30;
            light=-20;
            sat=15;
            cr=60;
            scale=140;
        }
        567 => {
            csprite=30;
            light=-20;
            sat=15;
            cr=60;
            scale=160;
        }
        568 => {
            csprite=58;
            c1=irgb(16, 31, 16);
            c2=irgb(6, 20, 6);
            c3=irgb(28, 16, 16);
        }
        _ => {}
    }

    unsafe {
        if !pscale.is_null() { *pscale = scale; }
        if !pcr.is_null() { *pcr = cr; }
        if !pcg.is_null() { *pcg = cg; }
        if !pcb.is_null() { *pcb = cb; }
        if !plight.is_null() { *plight = light; }
        if !psat.is_null() { *psat = sat; }
        if !pc1.is_null() { *pc1 = c1; }
        if !pc2.is_null() { *pc2 = c2; }
        if !pc3.is_null() { *pc3 = c3; }
        if !pshine.is_null() { *pshine = shine; }
    }
    csprite
}
#[no_mangle]
pub static mut hd_plr_fxadd: f32 = 0.0;

#[no_mangle]
pub static mut hd_plr_fyadd: f32 = 0.0;

#[no_mangle]
#[allow(unused_assignments, unused_mut, unused_parens)]
pub extern "C" fn trans_asprite(
    mn: i32,
    mut sprite: i32,
    attick: i32,
    pscale: *mut u8,
    pcr: *mut u8,
    pcg: *mut u8,
    pcb: *mut u8,
    plight: *mut u8,
    psat: *mut u8,
    pc1: *mut u16,
    pc2: *mut u16,
    pc3: *mut u16,
    pshine: *mut u16,
) -> i32 {
    extern "C" {
        static originx: i32;
        static originy: i32;
        static editor: i32;
        fn rrand(n: i32) -> i32;
    }

    let mut help: i32 = 0;
    let mut scale: i32 = 100;
    let mut cr: i32 = 0;
    let mut cg: i32 = 0;
    let mut cb: i32 = 0;
    let mut light: i32 = 0;
    let mut sat: i32 = 0;
    let mut c1: i32 = 0;
    let mut c2: i32 = 0;
    let mut c3: i32 = 0;
    let mut shine: i32 = 0;
    let edi: i32 = if unsafe { editor } != 0 { 1 } else { 0 };
    let _ = (help, edi);

    match sprite {
        60042 => {
            sprite=1012+((attick/8)%8);
        }
        60043 => {
            sprite=1012+((attick/4)%8);
        }
        60044 => {
            sprite=1012+((attick/2)%8);
        }
        60045 => {
            sprite=1012+((attick/1)%8);
        }
        11204 => {
            sprite=sprite+((attick/4)%3);
        }
        11127 => {
            help=(attick/4)%16;
            if help < 8 { sprite += help; } else { sprite += 15 - help; }
        }
        11139 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
        }
        13063 | 13071 | 13079 | 13087 | 13095 | 13214 | 13223 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/5)%8;
        }
        13232 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/5)%16;
        }
        12163 | 14353 => {
            help=(mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick/31);
            if help % 17 < 14 { sprite = 14353+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/5)%8; }
            else if help % 17 < 16 { sprite = 14353+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/9)%8; }
            else { sprite = 14353+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%8; }
        }
        12164 | 12165 | 12166 | 14361 => {
            sprite=14361+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/5)%8;
        }
        1024 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%10;
        }
        1034 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%24;
        }
        1060 | 1061 | 1062 | 1063 | 1064 | 1065 | 1066 | 1067 | 1068 | 1069 | 1070 | 1071 | 1072 | 1073 | 1074 | 1075 | 1076 | 1077 | 1078 | 1079 | 1080 | 1081 | 1082 | 1083 | 1084 | 1085 | 1086 | 1087 | 1088 | 1089 | 1090 | 1091 | 1092 | 1093 | 1094 | 1095 | 1096 | 1097 | 1098 | 1099 | 1100 | 1101 | 1102 | 1103 | 1104 | 1105 | 1106 | 1107 | 1108 | 1109 | 1110 | 1111 | 1112 | 1113 | 1114 | 1115 | 1116 | 1117 | 1118 | 1119 | 1120 | 1121 | 1122 | 1123 | 1124 | 1125 | 1126 | 1127 | 1128 | 1129 | 1130 | 1131 => {
            c3 = irgb(20, 20, 30); c2 = c3; c1 = c2;
        }
        14363 => {
            sprite=14361+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/8)%8;
            light=-30;
            cr=-10;
        }
        14364 => {
            sprite=14361+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/16)%8;
            light=-60;
            cr=-20;
        }
        14365 => {
            sprite=14361+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/32)%8;
            light=-90;
            cr=-30;
        }
        14366 => {
            sprite=14361+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/64)%8;
            light=-120;
            cr=-40;
        }
        14205 | 14207 => {
            c2=irgb(0,16,0);
        }
        14224 => {
            c2=irgb(0,16,0);
        }
        14228 => {
            c2=irgb(4,4,4);
        }
        14136 => {
            sprite=14136+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(0,16,0);
        }
        14137 => {
            sprite=14136;
            c2=irgb(4,4,4);
        }
        14138 => {
            sprite=14136+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,12,0);
        }
        14139 => {
            sprite=14136+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,0,0);
        }
        14140 => {
            sprite=14136+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(0,0,16);
        }
        14141 => {
            sprite=14136+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,16,24);
        }
        14159 => {
            sprite=14159+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(0,16,0);
        }
        14160 => {
            c2=irgb(4,4,4);
        }
        14161 => {
            sprite=14159+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,12,0);
        }
        14162 => {
            sprite=14159+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,0,0);
        }
        14163 => {
            sprite=14159+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(0,0,16);
        }
        14164 => {
            sprite=14159+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,16,24);
        }
        14190 => {
            sprite=14190+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(0,16,0);
        }
        14191 => {
            sprite=14190+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,12,0);
        }
        14192 => {
            sprite=14190+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,0,0);
        }
        14193 => {
            sprite=14190+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(0,0,16);
        }
        14194 => {
            sprite=14190+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,16,24);
        }
        14200 => {
            sprite=14200+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%4;
            c2=irgb(0,16,0);
        }
        14201 => {
            sprite=14200+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%4;
            c2=irgb(16,12,0);
        }
        14202 => {
            sprite=14200+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%4;
            c2=irgb(16,0,0);
        }
        14203 => {
            sprite=14200+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%4;
            c2=irgb(0,0,16);
        }
        14275 => {
            sprite=14275+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(0,16,0);
        }
        14276 => {
            sprite=14275+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,12,0);
        }
        14277 => {
            sprite=14275+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,0,0);
        }
        14256 => {
            c2=irgb(16,12,0);
        }
        14241 | 14242 | 14243 | 14244 | 14245 | 14246 | 14247 => {
            c2=irgb(16,12,0);
        }
        14248 => {
            sprite=14248+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,12,0);
        }
        14257 | 14258 | 14259 | 14260 | 14261 | 14262 => {
            c2=irgb(16,12,0);
        }
        14378 => {
            sprite=14378;
            c2=irgb(4,4,4);
        }
        14379 => {
            sprite=14378+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,0,0);
        }
        14380 => {
            sprite=14389;
            c2=irgb(4,4,4);
        }
        14381 => {
            sprite=14386+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,0,0);
        }
        14382 => {
            sprite=14394;
            c2=irgb(4,4,4);
        }
        14383 => {
            sprite=14394+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,0,0);
        }
        14384 => {
            sprite=14402;
            c2=irgb(4,4,4);
        }
        14385 => {
            sprite=14402+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,0,0);
        }
        14411 => {
            sprite=14411+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
        }
        16035 => {
            sprite=16039;
        }
        16036 => {
            sprite=16043;
        }
        16037 => {
            sprite=16043;
        }
        16038 => {
            sprite=16039;
        }
        16051 => {
            sprite=16055;
        }
        16052 => {
            sprite=16059;
        }
        16053 => {
            sprite=16059;
        }
        16054 => {
            sprite=16055;
        }
        16055 => {
            sprite=16087;
        }
        16056 => {
            sprite=16091;
        }
        16057 => {
            sprite=16091;
        }
        16058 => {
            sprite=16087;
        }
        21340 => {
            c2=irgb(0,0,abs(31-(attick%63)));
        }
        21681 => {
            sprite=21689;
        }
        21682 => {
            sprite=21693;
        }
        21683 => {
            sprite=21693;
        }
        21684 => {
            sprite=21689;
        }
        21685 => {
            sprite=21705;
        }
        21686 => {
            sprite=21709;
        }
        21687 => {
            sprite=21709;
        }
        21688 => {
            sprite=21705;
        }
        20026 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
        }
        50022 | 10004 => {
            sprite=10004+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%8;
        }
        20044 | 20054 | 20064 | 20074 | 20283 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
        }
        20284 => {
            sprite=20283+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            c3=irgb(0,12,4);
        }
        20926 => {
            sprite=20926+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
        }
        21086 | 21090 | 21094 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%3;
        }
        11113 | 20111 | 20521 | 20530 | 20704 | 20713 | 20722 | 20731 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%8;
        }
        20754 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%3;
        }
        20388 | 20397 | 20406 | 20415 => {
            help=((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+attick/10+unsafe { rrand(2) });
            help %= 50; if help > 15 { sprite += 5; }
            else if help < 8 { sprite += help; }
            else { sprite = sprite+15-help; }
        }
        22500 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%8;
        }
        22508 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%8;
        }
        50132 | 50136 => {
            sprite=sprite+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%4;
        }
        50265 => {
            sprite=sprite+(((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%16);
        }
        50289 => {
            help=(((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%16);
            if help>7 { help=15-help; }
            sprite=sprite+help;
        }
        50297 => {
            help=(((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%16);
            if help>7 { help=15-help; }
            sprite=sprite+help;
        }
        51085 | 51086 => {
            c2=irgb(0,0,abs(30-(attick%61))/2+10);
            light=abs(30-(attick%61))/2;
            cg=10;
            shine=5;
        }
        51098 => {
            c2=irgb(0,0,abs(30-(attick%61))/2+10);
        }
        51600 => {
            sprite=sprite+((((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick))%8)*2);
        }
        51601 => {
            sprite=sprite+((((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick))%8)*2);
        }
        51617 => {
            cr=-30;
        }
        51625 => {
            help=(((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%10);
            if help>4 { help=9-help; }
            sprite=sprite+help;
        }
        51632 => {
            light=-20;
            shine=5;
            cr=10;
        }
        56002 => {
            help=(attick/2)%8;
            if help > 3 { sprite = 56002 + 7 - help; }
            else { sprite = 56002 + help; }
        }
        59000 => {
            sprite=14205;
            c2=irgb(16,12,0);
        }
        59001 => {
            sprite=14207;
            c2=irgb(16,12,0);
        }
        59002 | 59003 | 59004 | 59005 | 59006 | 59007 | 59008 | 59009 | 59010 => {
            sprite=sprite-59002+14330;
            light=-20;
        }
        59011 | 59012 | 59013 | 59014 | 59015 | 59016 | 59017 | 59018 | 59019 => {
            sprite=sprite-59011+14330;
            light=-10;
        }
        59020 => {
            sprite=14256;
            c2=irgb(12,0,0);
            scale=75;
        }
        59021 | 59022 | 59023 | 59024 | 59025 | 59026 | 59027 | 59028 => {
            sprite=sprite-59021+14241;
            c2=irgb(16,0,0);
        }
        59029 => {
            sprite=14248+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,0,0);
        }
        59030 => {
            sprite=14257;
            c2=irgb(20,0,0);
        }
        59031 => {
            sprite=14257;
            c2=irgb(18,0,0);
        }
        59032 => {
            sprite=14257;
            c2=irgb(16,0,0);
        }
        59033 => {
            sprite=14257;
            c2=irgb(14,0,0);
        }
        59034 | 59035 | 59036 | 59037 | 59038 | 59039 => {
            sprite=sprite-59034+14257;
            c2=irgb(12,0,0);
        }
        59040 => {
            sprite=14256;
            c2=irgb(14,0,0);
            scale=80;
        }
        59041 => {
            sprite=14256;
            c2=irgb(16,0,0);
            scale=90;
        }
        59042 => {
            sprite=14256;
            c2=irgb(18,0,0);
            scale=100;
        }
        59043 => {
            sprite=14256;
            c2=irgb(20,0,0);
            scale=110;
        }
        59044 | 59045 | 59046 | 59047 | 59048 | 59049 | 59050 | 59051 | 59052 | 59053 => {
            sprite=sprite+20909-59044;
            cr=20;
            cg=10;
            light=30;
        }
        59054 | 59055 | 59056 | 59057 | 59058 | 59059 | 59060 | 59061 | 59062 | 59063 | 59064 | 59065 | 59066 | 59067 => {
            sprite=sprite+21302-59054;
            cr=10;
            light=-20;
        }
        59068 | 59069 | 59070 | 59071 | 59072 | 59073 | 59074 | 59075 | 59076 | 59077 | 59078 | 59079 | 59080 | 59081 => {
            sprite=sprite+21302-59068;
            cr=15;
            light=-30;
        }
        59082 | 59083 | 59084 | 59085 => {
            sprite=sprite+21252-59082;
            scale=80;
        }
        59086 | 59087 | 59088 | 59089 | 59090 | 59091 | 59092 | 59093 => {
            sprite=sprite+21256-59086;
            cr=40;
            cg=40;
            light=-10;
        }
        59094 | 59095 | 59096 | 59097 | 59098 | 59099 => {
            sprite=sprite+21209-59094;
            sat=10;
            cr=-10;
            cg=-10;
            light=10;
            cb=5;
        }
        59100 | 59101 | 59102 | 59103 | 59104 | 59105 => {
            sprite=sprite+21209-59100;
            sat=15;
            cr=-30;
            cg=-30;
            light=15;
            cb=-5;
        }
        59106 | 59107 => {
            sprite=sprite+21209-59106;
            c3=irgb(0,0,24);
        }
        59108 | 59109 | 59110 | 59111 | 59112 | 59113 | 59114 | 59115 | 59116 => {
            sprite=sprite+12090-59108;
            cr=30;
            cb=-20;
            cg=10;
            light=20;
            sat=5;
        }
        59117 | 59118 | 59119 | 59120 => {
            sprite=sprite+12110-59117;
            cr=30;
            cb=-20;
            cg=10;
            light=20;
            sat=5;
        }
        59121 | 59122 | 59123 | 59124 | 59125 | 59126 | 59127 | 59128 | 59129 => {
            sprite=sprite+20318-59121;
            cr=-10;
            cg=-10;
            sat=5;
            light=-60;
        }
        59130 | 59131 | 59132 | 59133 | 59134 | 59135 | 59136 | 59137 | 59138 => {
            sprite=sprite+20309-59130;
            sat=10;
            light=-90;
        }
        59139 | 59140 => {
            sprite=sprite+21269-59139;
            sat=5;
            light=-30;
            cg=30;
        }
        59141 | 59142 => {
            sprite=sprite+21309-59141;
            light=-80;
            cr=10;
            cg=45;
        }
        59143 | 59144 => {
            sprite=sprite+21240-59143;
            light=-120;
            cg=30;
            cb=-30;
        }
        59145 | 59146 | 59147 | 59148 | 59149 | 59150 => {
            sprite=sprite+21209-59145;
            light=-70;
            cg=30;
            sat=10;
        }
        59151 | 59152 | 59153 | 59154 => {
            sprite=sprite+21252-59151;
            scale=80;
            cg=30;
            light=-20;
        }
        59155 | 59156 | 59157 | 59158 | 59159 | 59160 | 59161 | 59162 => {
            sprite=sprite+14030-59155;
            light=-30;
            cr=10;
        }
        59163 | 59164 | 59165 | 59166 | 59167 | 59168 | 59169 | 59170 => {
            sprite=sprite+14060-59163;
            light=-30;
            cr=10;
        }
        59171 | 59172 | 59173 | 59174 | 59175 | 59176 | 59177 | 59178 | 59179 | 59180 | 59181 | 59182 | 59183 | 59184 | 59185 | 59186 | 59187 | 59188 | 59189 | 59190 | 59191 | 59192 => {
            sprite=sprite+14090-59171;
            light=-20;
            cg=20;
        }
        59193 => {
            sprite=14092;
            light=-5;
        }
        59194 => {
            sprite=0;
        }
        59195 => {
            c2=irgb(abs(30-(attick%61))/4,abs(30-(attick%61))/2+5,abs(30-(attick%61))/4);
            light=abs(30-(attick%61))/3;
            shine=5;
            sprite=51085;
        }
        59196 => {
            sprite=51110+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(0,16,0);
        }
        59197 => {
            sprite=51110+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,12,0);
        }
        59198 => {
            sprite=51110+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,0,0);
        }
        59199 => {
            sprite=51110+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(0,0,16);
        }
        59200 | 59201 | 59202 | 59203 | 59204 | 59205 | 59206 | 59207 | 59208 | 59209 | 59210 | 59211 | 59212 | 59213 | 59214 | 59215 | 59216 | 59217 | 59218 | 59219 | 59220 | 59221 | 59222 | 59223 | 59224 | 59225 | 59226 | 59227 | 59228 | 59229 | 59230 | 59231 | 59232 | 59233 | 59234 | 59235 | 59236 | 59237 | 59238 | 59239 => {
            sprite=sprite-59200+10120;
            sat=20;
            light=-30;
            cr=50;
            cg=50;
            shine=50;
        }
        59240 | 59241 | 59242 | 59243 | 59244 | 59245 | 59246 | 59247 | 59248 | 59249 => {
            sprite=sprite-59240+10190;
            sat=20;
            light=-30;
            cr=50;
            cg=50;
            shine=50;
        }
        59250 | 59251 | 59252 | 59253 | 59254 | 59255 | 59256 | 59257 | 59258 | 59259 => {
            sprite=sprite-59250+10220;
            sat=20;
            light=-30;
            cr=50;
            cg=50;
            shine=50;
        }
        59260 | 59261 | 59262 | 59263 | 59264 | 59265 | 59266 | 59267 | 59268 | 59269 => {
            sprite=sprite-59260+10250;
            sat=20;
            light=-30;
            cr=50;
            cg=50;
            shine=50;
        }
        59270 | 59271 | 59272 | 59273 | 59274 | 59275 | 59276 | 59277 | 59278 | 59279 => {
            sprite=sprite-59270+10280;
            sat=20;
            light=-30;
            cr=50;
            cg=50;
            shine=50;
        }
        59288 => {
            sprite=50510;
            sat=20;
            light=50;
            cr=80;
            cg=80;
            shine=95;
        }
        59280 => {
            sprite=50025;
            sat=20;
            light=0;
            cr=50;
            cg=50;
            shine=60;
        }
        59281 => {
            sprite=50026;
            sat=20;
            light=0;
            cr=50;
            cg=50;
            shine=60;
        }
        59282 => {
            sprite=50122;
            sat=20;
            light=60;
            cr=80;
            cg=80;
            shine=85;
        }
        59283 => {
            sprite=50123;
            sat=20;
            light=60;
            cr=80;
            cg=80;
            shine=85;
        }
        59284 => {
            sprite=50124;
            sat=20;
            light=60;
            cr=80;
            cg=80;
            shine=85;
        }
        59285 => {
            sprite=50125;
            sat=20;
            light=60;
            cr=80;
            cg=80;
            shine=85;
        }
        59286 => {
            sprite=50126;
            sat=20;
            light=60;
            cr=80;
            cg=80;
            shine=85;
        }
        59287 => {
            sprite=50141;
            sat=20;
            light=0;
            cr=50;
            cg=50;
            shine=60;
        }
        59289 => {
            sprite=50512;
            sat=20;
            light=40;
            cr=80;
            cg=80;
            shine=85;
        }
        59290 => {
            sprite=50513;
            sat=20;
            light=60;
            cr=80;
            cg=80;
            shine=95;
        }
        59291 => {
            sprite=51617;
            sat=20;
            light=20;
            cr=65;
            cg=80;
            shine=95;
        }
        59299 => {
            sprite=51617;
            sat=20;
            light=40;
            shine=100;
        }
        59300 | 59301 | 59302 | 59303 | 59304 | 59305 | 59306 | 59307 | 59308 | 59309 | 59310 | 59311 | 59312 | 59313 | 59314 | 59315 | 59316 | 59317 | 59318 | 59319 | 59320 | 59321 | 59322 | 59323 | 59324 | 59325 | 59326 | 59327 | 59328 | 59329 | 59330 | 59331 | 59332 | 59333 | 59334 | 59335 | 59336 | 59337 | 59338 | 59339 => {
            sprite=sprite-59300+10120;
            sat=20;
            light=-10;
            shine=40;
        }
        59340 | 59341 | 59342 | 59343 | 59344 | 59345 | 59346 | 59347 | 59348 | 59349 => {
            sprite=sprite-59340+10190;
            sat=20;
            light=-10;
            shine=40;
        }
        59350 | 59351 | 59352 | 59353 | 59354 | 59355 | 59356 | 59357 | 59358 | 59359 => {
            sprite=sprite-59350+10220;
            sat=20;
            light=-10;
            shine=40;
        }
        59360 | 59361 | 59362 | 59363 | 59364 | 59365 | 59366 | 59367 | 59368 | 59369 => {
            sprite=sprite-59360+10250;
            sat=20;
            light=-10;
            shine=40;
        }
        59370 | 59371 | 59372 | 59373 | 59374 | 59375 | 59376 | 59377 | 59378 | 59379 => {
            sprite=sprite-59370+10280;
            sat=20;
            light=-10;
            shine=40;
        }
        59388 => {
            sprite=50510;
            sat=20;
            light=80;
            shine=95;
        }
        59380 => {
            sprite=50025;
            sat=20;
            light=0;
            shine=60;
        }
        59381 => {
            sprite=50026;
            sat=20;
            light=0;
            shine=60;
        }
        59382 => {
            sprite=50122;
            sat=20;
            light=90;
            shine=85;
        }
        59383 => {
            sprite=50123;
            sat=20;
            light=90;
            shine=85;
        }
        59384 => {
            sprite=50124;
            sat=20;
            light=90;
            shine=85;
        }
        59385 => {
            sprite=50125;
            sat=20;
            light=90;
            shine=85;
        }
        59386 => {
            sprite=50126;
            sat=20;
            light=90;
            shine=85;
        }
        59387 => {
            sprite=50141;
            sat=20;
            light=0;
            shine=60;
        }
        59389 => {
            sprite=50512;
            sat=20;
            light=40;
            shine=85;
        }
        59390 => {
            sprite=50513;
            sat=20;
            light=90;
            shine=95;
        }
        59391 => {
            sprite=51055;
            c1=irgb(16,2,2);
            c2=irgb(10,2,2);
        }
        59392 => {
            sprite=51055;
            c1=irgb(2,16,2);
            c2=irgb(10,2,2);
        }
        59393 => {
            sprite=51055;
            c1=irgb(2,2,16);
            c2=irgb(10,2,2);
        }
        59394 => {
            sprite=51055;
            c1=irgb(16,16,2);
            c2=irgb(10,2,2);
        }
        59395 => {
            sprite=51055;
            c1=irgb(16,2,2);
            c2=irgb(2,10,2);
        }
        59396 => {
            sprite=51055;
            c1=irgb(2,16,2);
            c2=irgb(2,10,2);
        }
        59397 => {
            sprite=51055;
            c1=irgb(2,2,16);
            c2=irgb(2,10,2);
        }
        59398 => {
            sprite=51055;
            c1=irgb(16,16,2);
            c2=irgb(2,10,2);
        }
        59399 => {
            sprite=51055;
            c1=irgb(16,2,2);
            c2=irgb(2,2,10);
        }
        59400 => {
            sprite=51055;
            c1=irgb(2,16,2);
            c2=irgb(2,2,10);
        }
        59401 => {
            sprite=51055;
            c1=irgb(2,2,16);
            c2=irgb(2,2,10);
        }
        59402 => {
            sprite=51055;
            c1=irgb(16,16,2);
            c2=irgb(2,2,10);
        }
        59403 => {
            sprite=51055;
            c1=irgb(16,2,2);
            c2=irgb(4,4,4);
        }
        59404 => {
            sprite=51055;
            c1=irgb(2,16,2);
            c2=irgb(4,4,4);
        }
        59405 | 59406 | 59407 | 59408 | 59409 | 59410 | 59411 | 59412 | 59413 => {
            sprite=sprite-59405+20815;
            light=60*edi;
        }
        59414 | 59415 | 59416 | 59417 | 59418 | 59419 | 59420 | 59421 | 59422 => {
            sprite=sprite-59414+20815;
            light=40*edi;
        }
        59423 | 59424 | 59425 | 59426 | 59427 | 59428 | 59429 | 59430 | 59431 => {
            sprite=sprite-59423+20815;
            light=20*edi;
        }
        59432 | 59433 | 59434 | 59435 | 59436 | 59437 | 59438 | 59439 | 59440 => {
            sprite=sprite-59432+51057;
            cr=20;
            cg=20;
            light=10;
            scale=80;
        }
        59441 | 59442 | 59443 | 59444 | 59445 | 59446 | 59447 | 59448 | 59449 => {
            sprite=sprite-59441+51057;
            cr=25;
            light=-40;
            shine=0;
        }
        59450 | 59451 | 59452 | 59453 | 59454 | 59455 | 59456 | 59457 | 59458 => {
            sprite=sprite-59450+51057;
            sat=8;
            light=20;
            scale=105;
        }
        59459 | 59460 | 59461 | 59462 | 59463 | 59464 | 59465 | 59466 | 59467 => {
            sprite=sprite-59459+51057;
            cg=10;
            light=-20;
            shine=10;
            scale=110;
        }
        59468 => {
            sprite=51068;
            cr=20;
            cg=20;
            light=10;
            scale=80;
        }
        59469 => {
            sprite=51068;
            cr=25;
            light=-40;
            shine=0;
        }
        59470 => {
            sprite=51068;
            sat=8;
            light=20;
            scale=105;
        }
        59471 => {
            sprite=51068;
            cg=10;
            light=-20;
            shine=10;
            scale=110;
        }
        59472 => {
            sprite=51068;
            cg=10;
            light=-20;
            shine=25;
            scale=150;
        }
        59473 => {
            sprite=51084;
            sat=20;
            light=25;
            shine=40;
        }
        59474 => {
            sprite=51084;
            sat=20;
            light=25;
            cr=50;
            cg=50;
            shine=50;
        }
        59475 | 59476 | 59477 | 59478 | 59479 | 59480 | 59481 | 59482 | 59483 => {
            sprite=sprite-59475+22462;
            light=10-40*edi;
            cr=-10;
            cg=5;
            shine=15;
        }
        59484 => {
            sprite=15447;
        }
        59485 => {
            sprite=15486;
        }
        59486 => {
            sprite=15457;
        }
        59487 => {
            sprite=15488;
        }
        59488 => {
            sprite=20640;
            cr=50;
        }
        59489 => {
            sprite=20640;
            cg=50;
        }
        59490 => {
            sprite=20640;
            cb=50;
        }
        59491 => {
            sprite=20640;
            cr=40;
            cg=40;
            light=20;
        }
        59492 => {
            sprite=20640;
            sat=20;
            light=-50;
        }
        59493 => {
            sprite=20640;
            sat=20;
            light=50;
        }
        59494 => {
            sprite=sprite-59494+20044+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=-20;
            cg=50;
            cr=-100;
        }
        59495 => {
            sprite=sprite-59495+20054+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=-20;
            cg=50;
            cr=-100;
        }
        59496 => {
            sprite=sprite-59496+20064+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=-20;
            cg=50;
            cr=-100;
        }
        59497 => {
            sprite=sprite-59497+20074+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=-20;
            cg=50;
            cr=-100;
        }
        59498 | 59499 | 59500 | 59501 | 59502 | 59503 | 59504 | 59505 | 59506 => {
            sprite=sprite-59498+20636;
            cg=15;
            light=-40;
        }
        59507 | 59508 | 59509 | 59510 | 59511 | 59512 => {
            sprite=sprite-59507+15279;
            cg=20;
            light=-20;
        }
        59513 => {
            sprite=15432;
            cg=20;
            light=-20;
        }
        59514 => {
            sprite=15439;
            cg=20;
            light=-20;
        }
        59515 => {
            sprite=sprite-59515+20044+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=-20;
            cr=50;
            cg=-50;
        }
        59516 => {
            sprite=sprite-59516+20054+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=-20;
            cr=50;
            cg=-50;
        }
        59517 => {
            sprite=sprite-59517+20064+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=-20;
            cr=50;
            cg=-50;
        }
        59518 => {
            sprite=sprite-59518+20074+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=-20;
            cr=50;
            cg=-50;
        }
        59519 | 59520 | 59521 | 59522 | 59523 | 59524 | 59525 | 59526 | 59527 => {
            sprite=sprite-59519+20636;
            cr=15;
            light=-40;
        }
        59528 | 59529 | 59530 | 59531 | 59532 | 59533 => {
            sprite=sprite-59528+15279;
            cr=20;
            light=-20;
        }
        59534 => {
            sprite=15432;
            cr=20;
            light=-20;
        }
        59535 => {
            sprite=15439;
            cr=20;
            light=-20;
        }
        59536 | 59537 | 59538 | 59539 | 59540 | 59541 | 59542 | 59543 | 59544 => {
            sprite=sprite-59536+20636;
            light=-40;
        }
        59545 | 59546 => {
            sprite=sprite-59545+20122;
            sat=20;
            cg=60;
            light=20;
            shine=30;
        }
        59547 | 59548 => {
            sprite=sprite-59547+20122;
            sat=20;
            cr=60;
            light=20;
            shine=30;
        }
        59549 => {
            sprite=50004;
            sat=20;
            cg=60;
            light=20;
            shine=30;
        }
        59550 => {
            sprite=50004;
            sat=20;
            cr=60;
            light=20;
            shine=30;
        }
        59551 => {
            sprite=15432;
        }
        59552 => {
            sprite=15439;
        }
        59553 => {
            sprite=20779;
            light=70;
            shine=70;
            cr=75;
            cg=75;
        }
        59554 | 59555 | 59556 | 59557 | 59558 | 59559 | 59560 | 59561 | 59562 => {
            sprite=sprite+20300-59554;
            light=-50;
            cr=15;
        }
        59563 | 59564 | 59565 | 59566 | 59567 | 59568 | 59569 | 59570 => {
            sprite=sprite+14030-59563;
            light=-50;
            cr=30;
            cg=10;
        }
        59571 | 59572 | 59573 | 59574 => {
            sprite=sprite+20272-59571;
            c1=irgb(20,8,0);
        }
        59575 | 59576 | 59577 | 59578 | 59579 | 59580 | 59581 | 59582 | 59583 => {
            sprite=sprite+20327-59575;
            cr=5;
            sat=10;
            light=-100;
        }
        59584 | 59585 | 59586 | 59587 | 59588 | 59589 | 59590 | 59591 | 59592 => {
            sprite=sprite+20327-59584;
            cr=5;
            sat=7;
            light=-50;
        }
        59593 | 59594 | 59595 | 59596 | 59597 | 59598 | 59599 | 59600 => {
            sprite=sprite+14060-59593;
            light=15;
            cr=-10;
            cg=-15;
            cb=5;
        }
        59601 | 59602 | 59603 | 59604 | 59605 | 59606 | 59607 | 59608 | 59609 | 59610 | 59611 | 59612 | 59613 | 59614 | 59615 | 59616 | 59617 | 59618 => {
            sprite=sprite+23900-59601;
            light-=30;
        }
        59619 | 59620 | 59621 | 59622 | 59623 | 59624 | 59625 | 59626 | 59627 => {
            sprite=sprite+23036-59619;
            light-=30;
        }
        59628 | 59629 | 59630 | 59631 | 59632 | 59633 | 59634 | 59635 | 59636 => {
            sprite=sprite+23927-59628;
            light-=30;
        }
        59637 | 59638 | 59639 | 59640 | 59641 | 59642 | 59643 | 59644 | 59645 => {
            sprite=sprite+21789-59637;
            light=15;
            cr=25;
            cg=10;
        }
        59646 | 59647 | 59648 | 59649 | 59650 | 59651 | 59652 | 59653 | 59654 => {
            sprite=sprite+12050-59646;
            sat=12;
            light=25;
            cr=20;
            cg=15;
        }
        59655 => {
            sprite=51099;
            sat=20;
            cr=40;
            cg=30;
            light=40;
            scale=95;
        }
        59656 => {
            sprite=51100;
            sat=20;
            cr=40;
            cg=30;
            light=40;
            scale=95;
        }
        59657 => {
            sprite=51101;
            sat=20;
            cr=40;
            cg=30;
            light=40;
            scale=95;
        }
        59658 => {
            sprite=51102;
            sat=20;
            cr=40;
            cg=30;
            light=40;
            scale=95;
        }
        59659 => {
            sprite=51103;
            sat=20;
            cr=40;
            cg=30;
            light=40;
            scale=95;
        }
        59660 => {
            sprite=51099;
            sat=20;
            light=125;
            scale=110;
        }
        59661 => {
            sprite=51100;
            sat=20;
            light=125;
            scale=110;
        }
        59662 => {
            sprite=51101;
            sat=20;
            light=125;
            scale=110;
        }
        59663 => {
            sprite=51102;
            sat=20;
            light=125;
            scale=110;
        }
        59664 => {
            sprite=51103;
            sat=20;
            light=125;
            scale=110;
        }
        59665 => {
            sprite=51110+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%8;
            c2=irgb(16,16,24);
        }
        59666 | 59667 | 59668 | 59669 => {
            sprite=sprite-59666+51104;
            cg=40;
            light=-90;
            shine=0;
        }
        59670 | 59671 | 59672 | 59673 => {
            sprite=sprite-59670+17000;
            cg=40;
            light=-50;
            shine=0;
        }
        59674 | 59675 | 59676 | 59677 => {
            sprite=sprite-59674+17032;
            cg=40;
            light=-50;
            shine=0;
        }
        59678 | 59679 | 59680 | 59681 => {
            sprite=sprite-59678+17048;
            light=30;
            cr=40;
            shine=10;
        }
        59682 | 59683 | 59684 | 59685 => {
            sprite=sprite-59682+51104;
            cg=30;
            cr=30;
            light=-90;
            shine=0;
        }
        59686 | 59687 | 59688 | 59689 => {
            sprite=sprite-59686+17000;
            cg=30;
            cr=30;
            light=-50;
            shine=0;
        }
        59690 | 59691 | 59692 | 59693 => {
            sprite=sprite-59690+17032;
            cg=30;
            cr=30;
            light=-50;
            shine=0;
        }
        59694 | 59695 | 59696 | 59697 => {
            sprite=sprite-59694+51104;
            cr=40;
            light=-90;
            shine=0;
        }
        59698 | 59699 | 59700 | 59701 => {
            sprite=sprite-59698+17000;
            cr=40;
            light=-50;
            shine=0;
        }
        59702 | 59703 | 59704 | 59705 => {
            sprite=sprite-59702+17032;
            cr=40;
            light=-50;
            shine=0;
        }
        59706 | 59707 | 59708 | 59709 => {
            sprite=sprite-59706+51104;
            cb=50;
            cr=-10;
            light=-100;
            shine=0;
        }
        59710 | 59711 | 59712 | 59713 => {
            sprite=sprite-59710+17000;
            cb=50;
            cr=-10;
            light=-60;
            shine=0;
        }
        59714 | 59715 | 59716 | 59717 => {
            sprite=sprite-59714+17032;
            cb=50;
            cr=-10;
            light=-60;
            shine=0;
        }
        59718 | 59719 | 59720 | 59721 => {
            sprite=sprite-59718+51104;
            cb=40;
            cr=-10;
            light=-40;
            shine=5;
        }
        59722 | 59723 | 59724 | 59725 => {
            sprite=sprite-59722+17000;
            cb=40;
            cr=-10;
            light=-10;
            shine=5;
        }
        59726 | 59727 | 59728 | 59729 => {
            sprite=sprite-59726+17032;
            cb=40;
            cr=-10;
            light=-10;
            shine=5;
        }
        59730 => {
            sprite=20044+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=-20;
            sat=20;
            cb=50;
        }
        59731 => {
            sprite=20054+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=-20;
            sat=20;
            cb=50;
        }
        59732 => {
            sprite=20064+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=-20;
            sat=20;
            cb=50;
        }
        59733 => {
            sprite=20074+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=-20;
            sat=20;
            cb=50;
        }
        59734 => {
            sprite=20044+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=20;
            sat=20;
            cb=30;
        }
        59735 => {
            sprite=20054+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=20;
            sat=20;
            cb=30;
        }
        59736 => {
            sprite=20064+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=20;
            sat=20;
            cb=30;
        }
        59737 => {
            sprite=20074+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/4)%8;
            light=20;
            sat=20;
            cb=30;
        }
        59738 => {
            sprite=51118;
            c2=irgb(0,16,0);
        }
        59739 | 59740 | 59741 | 59742 => {
            sprite=sprite-59739+17048;
            sat=20;
            light=30;
            cg=50;
            shine=10;
        }
        59743 => {
            sprite=14200+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/3)%4;
            c2=irgb(16,16,24);
        }
        59744 | 59745 | 59746 | 59747 | 59748 | 59749 | 59750 | 59751 | 59752 | 59753 | 59754 | 59755 | 59756 | 59757 | 59758 | 59759 | 59760 | 59761 => {
            sprite=sprite-59744+20797;
            light=65;
            sat=12;
            shine=18;
            cb=5;
        }
        59762 | 59763 | 59764 | 59765 | 59766 | 59767 | 59768 | 59769 | 59770 => {
            sprite=sprite-59762+21780;
            light=-20;
            shine=5;
            cr=10;
        }
        59771 => {
            sprite=10318;
            sat=15;
            cg=70;
            light=-40;
        }
        59772 => {
            sprite=50337;
            scale=150;
            sat=20;
            cr=80;
            shine=10;
            light=-10;
        }
        59780 | 59781 | 59782 | 59783 | 59784 | 59785 | 59786 | 59787 | 59788 => {
            sprite=sprite-59780+30060;
            shine=10;
            light=-55;
            cg=50;
            cr=20;
        }
        59790 | 59791 | 59792 | 59793 | 59794 | 59795 | 59796 | 59797 => {
            sprite=sprite-59790+14030;
            cg=50;
            light=-55;
        }
        59798 => {
            sprite=10004+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%8;
            light=-20;
            cg=100;
            cr=-100;
        }
        59799 => {
            sprite=50023;
            light=-20;
            cg=100;
            cr=-100;
        }
        59800 => {
            sprite=10004+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%8;
            light=-20;
            cb=100;
            cr=-100;
        }
        59801 => {
            sprite=50023;
            light=-20;
            cb=100;
            cr=-100;
        }
        59802 => {
            sprite=22500+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%8;
            c3=irgb(4,6,0);
        }
        59803 => {
            sprite=22508+((mn%73+unsafe { originx })+(mn/73+unsafe { originy })*256+(attick)/2)%8;
            c3=irgb(4,6,0);
        }
        59804 => {
            sprite=50075;
            scale=35;
        }
        60000 | 60001 | 60002 | 60003 | 60004 | 60005 | 60006 | 60007 | 60008 | 60009 | 60010 | 60011 | 60012 | 60013 | 60014 => {
            sprite=11020+(sprite-60000);
            sat=10;
            light=125;
            scale=70;
        }
        60015 | 60016 | 60017 | 60018 | 60019 | 60020 | 60021 | 60022 | 60023 | 60024 | 60025 | 60026 | 60027 | 60028 | 60029 | 60030 | 60031 | 60032 | 60033 | 60034 | 60035 | 60036 | 60037 | 60038 | 60039 | 60040 | 60041 => {
            sprite=14433+(sprite-60015);
            sat=10;
        }
        _ => {}
    }

    if sprite >= 100_000 {
        let nr = trans_charno(
            (sprite - 100_000) / 1000,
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
        sprite = nr * 1000 + sprite % 1000 + 100_000;
    }

    unsafe {
        if !pscale.is_null() { *pscale = scale as u8; }
        if !pcr.is_null() { *pcr = cr as u8; }
        if !pcg.is_null() { *pcg = cg as u8; }
        if !pcb.is_null() { *pcb = cb as u8; }
        if !plight.is_null() { *plight = light as u8; }
        if !psat.is_null() { *psat = sat as u8; }
        if !pc1.is_null() { *pc1 = c1 as u16; }
        if !pc2.is_null() { *pc2 = c2 as u16; }
        if !pc3.is_null() { *pc3 = c3 as u16; }
        if !pshine.is_null() { *pshine = shine as u16; }
    }
    sprite
}