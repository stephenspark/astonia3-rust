//! Server-to-client map tile delta decoders (`sv_map01`, `sv_map10`, `sv_map11`)
//! and viewport scroll helpers (`sv_scroll_*`).
//! Direct ABI-compatible port of the map section in `Astonia_3_Client/moac/client.c`.

pub const DIST: usize = 60;
pub const MAPDX: usize = DIST * 2 + 1; // 121
pub const MAPDY: usize = DIST * 2 + 1; // 121
pub const MAP_CELLS: usize = MAPDX * MAPDY; // 14641

const SV_MAPTHIS: u8 = 0;
const SV_MAPNEXT: u8 = 16;
const SV_MAPOFF: u8 = 32;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CComplexSprite {
    pub sprite: u32,
    pub c1: u16,
    pub c2: u16,
    pub c3: u16,
    pub shine: u16,
    pub cr: u8,
    pub cg: u8,
    pub cb: u8,
    pub light: u8,
    pub sat: u8,
    pub scale: u8,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CMap {
    pub gsprite: u16,
    pub gsprite2: u16,
    pub fsprite: u16,
    pub fsprite2: u16,

    pub isprite: u32,
    pub ic1: u16,
    pub ic2: u16,
    pub ic3: u16,

    pub flags: u32,

    pub csprite: u32,
    pub cn: u32,
    pub cflags: u8,
    pub action: u8,
    pub duration: u8,
    pub step: u8,
    pub dir: u8,
    pub health: u8,
    pub mana: u8,
    pub shield: u8,

    pub ef: [u32; 4],

    pub sink: u8,
    pub value: i32,
    pub mmf: i32,
    pub rlight: i8,

    pub rc: CComplexSprite,
    pub ri: CComplexSprite,
    pub rf: CComplexSprite,
    pub rf2: CComplexSprite,
    pub rg: CComplexSprite,
    pub rg2: CComplexSprite,

    pub xadd: i8,
    pub yadd: i8,

    // `EDITOR` is enabled in `main.h` (`DEVELOPER` build).
    pub ex_flags: u32,
    pub ex_map_flags: u32,
    pub ex_chrname: *mut u8,
    pub ex_itmname: *mut u8,
    pub sec_nr: u16,
    pub sec_line: u16,
}

const _: () = assert!(std::mem::size_of::<CComplexSprite>() == 20);
const _: () = assert!(std::mem::size_of::<CMap>() == 232);

#[inline]
unsafe fn read_u16(buf: *const u8, off: usize) -> u16 {
    u16::from_le_bytes([*buf.add(off), *buf.add(off + 1)])
}

#[inline]
unsafe fn read_u32(buf: *const u8, off: usize) -> u32 {
    u32::from_le_bytes([
        *buf.add(off),
        *buf.add(off + 1),
        *buf.add(off + 2),
        *buf.add(off + 3),
    ])
}

#[inline]
unsafe fn decode_map_cursor(buf: *const u8, last: *mut i32, fn_name: &str) -> (usize, usize) {
    let hdr = *buf;
    let mode = hdr & (16 + 32);
    let (p, c) = if mode == SV_MAPTHIS {
        (1usize, *last)
    } else if mode == SV_MAPNEXT {
        (1usize, *last + 1)
    } else if mode == SV_MAPOFF {
        (2usize, *last + *buf.add(1) as i32)
    } else {
        (3usize, read_u16(buf, 1) as i32)
    };
    if c < 0 || (c as usize) > MAP_CELLS {
        eprintln!("{} illegal call with c={}", fn_name, c);
        std::process::exit(-1);
    }
    (p, c as usize)
}

pub fn sv_map01(buf: *const u8, last: *mut i32, cmap: *mut CMap) -> i32 {
    if buf.is_null() || last.is_null() || cmap.is_null() {
        return 0;
    }
    unsafe {
        let hdr = *buf;
        let (mut p, c) = decode_map_cursor(buf, last, "sv_map01");
        let cell = &mut *cmap.add(c);

        if (hdr & 1) != 0 {
            cell.ef[0] = read_u32(buf, p);
            p += 4;
        }
        if (hdr & 2) != 0 {
            cell.ef[1] = read_u32(buf, p);
            p += 4;
        }
        if (hdr & 4) != 0 {
            cell.ef[2] = read_u32(buf, p);
            p += 4;
        }
        if (hdr & 8) != 0 {
            cell.ef[3] = read_u32(buf, p);
            p += 4;
        }

        *last = c as i32;
        p as i32
    }
}

pub fn sv_map10(buf: *const u8, last: *mut i32, cmap: *mut CMap) -> i32 {
    if buf.is_null() || last.is_null() || cmap.is_null() {
        return 0;
    }
    unsafe {
        let hdr = *buf;
        let (mut p, c) = decode_map_cursor(buf, last, "sv_map10");
        let cell = &mut *cmap.add(c);

        if (hdr & 1) != 0 {
            cell.csprite = read_u32(buf, p);
            p += 4;
            cell.cn = read_u16(buf, p) as u32;
            p += 2;
        }
        if (hdr & 2) != 0 {
            cell.action = *buf.add(p);
            p += 1;
            cell.duration = *buf.add(p);
            p += 1;
            cell.step = *buf.add(p);
            p += 1;
        }
        if (hdr & 4) != 0 {
            cell.dir = *buf.add(p);
            p += 1;
            cell.health = *buf.add(p);
            p += 1;
            cell.mana = *buf.add(p);
            p += 1;
            cell.shield = *buf.add(p);
            p += 1;
        }
        if (hdr & 8) != 0 {
            cell.csprite = 0;
            cell.cn = 0;
            cell.action = 0;
            cell.duration = 0;
            cell.step = 0;
            cell.dir = 0;
            cell.health = 0;
        }

        *last = c as i32;
        p as i32
    }
}

pub fn sv_map11(buf: *const u8, last: *mut i32, cmap: *mut CMap) -> i32 {
    if buf.is_null() || last.is_null() || cmap.is_null() {
        return 0;
    }
    unsafe {
        let hdr = *buf;
        let (mut p, c) = decode_map_cursor(buf, last, "sv_map11");
        let cell = &mut *cmap.add(c);

        if (hdr & 1) != 0 {
            let tmp32 = read_u32(buf, p);
            p += 4;
            cell.gsprite = (tmp32 & 0xFFFF) as u16;
            cell.gsprite2 = (tmp32 >> 16) as u16;
        }
        if (hdr & 2) != 0 {
            let tmp32 = read_u32(buf, p);
            p += 4;
            cell.fsprite = (tmp32 & 0xFFFF) as u16;
            cell.fsprite2 = (tmp32 >> 16) as u16;
        }
        if (hdr & 4) != 0 {
            let spr = read_u32(buf, p);
            p += 4;
            if (spr & 0x8000_0000) != 0 {
                cell.isprite = spr & !0x8000_0000;
                cell.ic1 = read_u16(buf, p);
                p += 2;
                cell.ic2 = read_u16(buf, p);
                p += 2;
                cell.ic3 = read_u16(buf, p);
                p += 2;
            } else {
                cell.isprite = spr;
                cell.ic1 = 0;
                cell.ic2 = 0;
                cell.ic3 = 0;
            }
        }
        if (hdr & 8) != 0 {
            if *buf.add(p) != 0 {
                cell.flags = read_u16(buf, p) as u32;
                p += 2;
            } else {
                cell.flags = *buf.add(p) as u32;
                p += 1;
            }
        }

        *last = c as i32;
        p as i32
    }
}

#[inline]
unsafe fn scroll_shift(cmap: *mut CMap, dst_off: usize, src_off: usize, count: usize) {
    if !cmap.is_null() {
        std::ptr::copy(cmap.add(src_off), cmap.add(dst_off), count);
    }
}

pub fn sv_scroll_right(cmap: *mut CMap) {
    unsafe { scroll_shift(cmap, 0, 1, MAP_CELLS - 1) };
}

pub fn sv_scroll_left(cmap: *mut CMap) {
    unsafe { scroll_shift(cmap, 1, 0, MAP_CELLS - 1) };
}

pub fn sv_scroll_down(cmap: *mut CMap) {
    unsafe { scroll_shift(cmap, 0, MAPDX, MAP_CELLS - MAPDX) };
}

pub fn sv_scroll_up(cmap: *mut CMap) {
    unsafe { scroll_shift(cmap, MAPDX, 0, MAP_CELLS - MAPDX) };
}

pub fn sv_scroll_leftup(cmap: *mut CMap) {
    unsafe { scroll_shift(cmap, MAPDX + 1, 0, MAP_CELLS - MAPDX - 1) };
}

pub fn sv_scroll_leftdown(cmap: *mut CMap) {
    unsafe { scroll_shift(cmap, 0, MAPDX - 1, MAP_CELLS - MAPDX + 1) };
}

pub fn sv_scroll_rightup(cmap: *mut CMap) {
    unsafe { scroll_shift(cmap, MAPDX - 1, 0, MAP_CELLS - MAPDX + 1) };
}

pub fn sv_scroll_rightdown(cmap: *mut CMap) {
    unsafe { scroll_shift(cmap, 0, MAPDX + 1, MAP_CELLS - MAPDX - 1) };
}

pub fn auto_tick(cmap: *mut CMap) {
    if cmap.is_null() {
        return;
    }
    unsafe {
        let cells = std::slice::from_raw_parts_mut(cmap, MAP_CELLS);
        for cell in cells {
            if cell.csprite == 0 {
                continue;
            }
            cell.step = cell.step.wrapping_add(1);
            if cell.step >= cell.duration {
                cell.step = 0;
            }
        }
    }
}
