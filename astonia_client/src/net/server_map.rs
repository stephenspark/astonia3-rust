//! Server-to-client map tile delta decoders (`sv_map01`, `sv_map10`, `sv_map11`)
//! and viewport scroll helpers (`sv_scroll_*`).
//! Direct ABI-compatible port of the map section in `Astonia_3_Client/moac/client.c`.

use astonia_proto::{SV_MAPNEXT, SV_MAPOFF, SV_MAPTHIS};
use std::cell::Cell;

pub use astonia_proto::{DIST, MAP_CELLS, MAPDX, MAPDY};

thread_local! {
    static MAP_GEN: Cell<u64> = const { Cell::new(1) };
    static MAP_STATIC_GEN: Cell<u64> = const { Cell::new(1) };
}

#[inline]
pub fn map_generation() -> u64 {
    MAP_GEN.get()
}

/// Generation counter bumped only when map tiles, lights, items, or entity tile positions
/// actually change (`sv_map*`, `scroll_shift`, `bzero_client`) — NOT on `auto_tick` animation steps.
#[inline]
pub fn map_static_generation() -> u64 {
    MAP_STATIC_GEN.get()
}

#[inline]
pub fn bump_map_generation() {
    MAP_GEN.set(MAP_GEN.get().wrapping_add(1));
    MAP_STATIC_GEN.set(MAP_STATIC_GEN.get().wrapping_add(1));
}

#[inline]
fn bump_anim_generation_only() {
    MAP_GEN.set(MAP_GEN.get().wrapping_add(1));
}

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
fn read_u16(buf: &[u8], off: usize) -> Option<u16> {
    let b = buf.get(off..off + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

#[inline]
fn read_u32(buf: &[u8], off: usize) -> Option<u32> {
    let b = buf.get(off..off + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

#[inline]
fn decode_map_cursor(buf: &[u8], last: &mut i32, fn_name: &str) -> Option<(usize, usize)> {
    let hdr = *buf.first()?;
    let mode = hdr & (16 + 32);
    let (p, c) = if mode == SV_MAPTHIS {
        (1usize, *last)
    } else if mode == SV_MAPNEXT {
        (1usize, last.checked_add(1)?)
    } else if mode == SV_MAPOFF {
        let off = *buf.get(1)? as i32;
        (2usize, last.checked_add(off)?)
    } else {
        (3usize, read_u16(buf, 1)? as i32)
    };
    if c < 0 || (c as usize) >= MAP_CELLS {
        crate::log_note!("{fn_name} illegal call with c={c}");
        return None;
    }
    Some((p, c as usize))
}

pub fn sv_map01(buf: &[u8], last: &mut i32, cmap: &mut [CMap]) -> Option<usize> {
    let hdr = *buf.first()?;
    let (mut p, c) = decode_map_cursor(buf, last, "sv_map01")?;
    let cell = cmap.get_mut(c)?;

    if (hdr & 1) != 0 {
        cell.ef[0] = read_u32(buf, p)?;
        p += 4;
    }
    if (hdr & 2) != 0 {
        cell.ef[1] = read_u32(buf, p)?;
        p += 4;
    }
    if (hdr & 4) != 0 {
        cell.ef[2] = read_u32(buf, p)?;
        p += 4;
    }
    if (hdr & 8) != 0 {
        cell.ef[3] = read_u32(buf, p)?;
        p += 4;
    }

    *last = c as i32;
    bump_map_generation();
    Some(p)
}

pub fn sv_map10(buf: &[u8], last: &mut i32, cmap: &mut [CMap]) -> Option<usize> {
    let hdr = *buf.first()?;
    let (mut p, c) = decode_map_cursor(buf, last, "sv_map10")?;
    let cell = cmap.get_mut(c)?;

    if (hdr & 1) != 0 {
        cell.csprite = read_u32(buf, p)?;
        p += 4;
        cell.cn = read_u16(buf, p)? as u32;
        p += 2;
    }
    if (hdr & 2) != 0 {
        let b = buf.get(p..p + 3)?;
        cell.action = b[0];
        cell.duration = b[1];
        cell.step = b[2];
        p += 3;
    }
    if (hdr & 4) != 0 {
        let b = buf.get(p..p + 4)?;
        cell.dir = b[0];
        cell.health = b[1];
        cell.mana = b[2];
        cell.shield = b[3];
        p += 4;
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
    bump_map_generation();
    Some(p)
}

pub fn sv_map11(buf: &[u8], last: &mut i32, cmap: &mut [CMap]) -> Option<usize> {
    let hdr = *buf.first()?;
    let (mut p, c) = decode_map_cursor(buf, last, "sv_map11")?;
    let cell = cmap.get_mut(c)?;

    if (hdr & 1) != 0 {
        let tmp32 = read_u32(buf, p)?;
        p += 4;
        cell.gsprite = (tmp32 & 0xFFFF) as u16;
        cell.gsprite2 = (tmp32 >> 16) as u16;
    }
    if (hdr & 2) != 0 {
        let tmp32 = read_u32(buf, p)?;
        p += 4;
        cell.fsprite = (tmp32 & 0xFFFF) as u16;
        cell.fsprite2 = (tmp32 >> 16) as u16;
    }
    if (hdr & 4) != 0 {
        let spr = read_u32(buf, p)?;
        p += 4;
        if (spr & 0x8000_0000) != 0 {
            cell.isprite = spr & !0x8000_0000;
            cell.ic1 = read_u16(buf, p)?;
            p += 2;
            cell.ic2 = read_u16(buf, p)?;
            p += 2;
            cell.ic3 = read_u16(buf, p)?;
            p += 2;
        } else {
            cell.isprite = spr;
            cell.ic1 = 0;
            cell.ic2 = 0;
            cell.ic3 = 0;
        }
    }
    if (hdr & 8) != 0 {
        let first = *buf.get(p)?;
        if first != 0 {
            cell.flags = read_u16(buf, p)? as u32;
            p += 2;
        } else {
            cell.flags = first as u32;
            p += 1;
        }
    }

    *last = c as i32;
    bump_map_generation();
    Some(p)
}

#[inline]
fn scroll_shift(cmap: &mut [CMap], dst_off: usize, src_off: usize, count: usize) {
    if cmap.len() >= src_off + count && cmap.len() >= dst_off + count {
        cmap.copy_within(src_off..src_off + count, dst_off);
        bump_map_generation();
    }
}

pub fn sv_scroll_right(cmap: &mut [CMap]) {
    scroll_shift(cmap, 0, 1, MAP_CELLS - 1);
}

pub fn sv_scroll_left(cmap: &mut [CMap]) {
    scroll_shift(cmap, 1, 0, MAP_CELLS - 1);
}

pub fn sv_scroll_down(cmap: &mut [CMap]) {
    scroll_shift(cmap, 0, MAPDX, MAP_CELLS - MAPDX);
}

pub fn sv_scroll_up(cmap: &mut [CMap]) {
    scroll_shift(cmap, MAPDX, 0, MAP_CELLS - MAPDX);
}

pub fn sv_scroll_leftup(cmap: &mut [CMap]) {
    scroll_shift(cmap, MAPDX + 1, 0, MAP_CELLS - MAPDX - 1);
}

pub fn sv_scroll_leftdown(cmap: &mut [CMap]) {
    scroll_shift(cmap, 0, MAPDX - 1, MAP_CELLS - MAPDX + 1);
}

pub fn sv_scroll_rightup(cmap: &mut [CMap]) {
    scroll_shift(cmap, MAPDX - 1, 0, MAP_CELLS - MAPDX + 1);
}

pub fn sv_scroll_rightdown(cmap: &mut [CMap]) {
    scroll_shift(cmap, 0, MAPDX + 1, MAP_CELLS - MAPDX - 1);
}

pub fn auto_tick(cmap: &mut [CMap]) {
    let mut any_changed = false;
    for cell in cmap.iter_mut().take(MAP_CELLS) {
        if cell.csprite == 0 {
            continue;
        }
        cell.step = cell.step.wrapping_add(1);
        if cell.step >= cell.duration {
            cell.step = 0;
        }
        any_changed = true;
    }
    if any_changed {
        bump_anim_generation_only();
    }
}
