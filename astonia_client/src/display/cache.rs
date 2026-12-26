//! Image cache, system cache, prefetch queue, light/freeze LUTs, and `dd_copysprite_fx`.
//! Direct ABI-compatible port of the cache pipeline in `Astonia_3_Client/moac/dd.c`.

use crate::display::window::{dd_cfg, view, with_dd_stats};
use crate::{hd_draw_sprite, hd_invalidate_sc};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr;

use crate::display::color::{colorbalance, colorize_pix, shine_pix};
use crate::display::text::{dd_more_clip, dd_pop_clip, dd_push_clip};
use crate::game::overlays::CDdfx;
use crate::sprite_loader::{gfx_load_image_vecs, CImage};
use crate::upscale::HdApix;

const MAXSPRITE: i32 = 250_000;

const RGBM_R5G6B5: i32 = 0;
const RGBM_X1R5G5B5: i32 = 1;
const RGBM_B5G6R5: i32 = 2;

const MAX_RGBFX_LIGHT: usize = 16;
const DDFX_MAX_FREEZE: usize = 8;
const DDFX_LEFTGRID: u8 = 1;
const DDFX_RIGHTGRID: u8 = 2;
const DD_OFFSET: i8 = 0;
const DD_CENTER: i8 = 1;

const TILESIZEDX: i32 = 48;
const TILESIZEDY: i32 = 48;

const SIDX_NONE: i32 = -1;
const SPRITE_NONE: i32 = -1;
const IIDX_NONE: i32 = -1;

const IMA_HASH_SIZE: usize = 1024;
const SYS_HASH_SIZE: usize = 1024;

const LIGHTMULTI: [i32; 16] = [0, 2, 4, 8, 16, 18, 20, 22, 24, 26, 27, 28, 29, 30, 31, 32];

#[inline]
const fn iget_r(c: u16) -> i32 {
    ((c >> 10) & 31) as i32
}

#[inline]
const fn iget_g(c: u16) -> i32 {
    ((c >> 5) & 31) as i32
}

#[inline]
const fn iget_b(c: u16) -> i32 {
    (c & 31) as i32
}

#[inline]
const fn irgb(r: i32, g: i32, b: i32) -> u16 {
    (((r) << 10) | ((g) << 5) | (b)) as u16
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CImageCache {
    pub prev: i32,
    pub next: i32,
    pub hnext: i32,
    pub hprev: i32,
    pub sprite: i32,
    pub image: CImage,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CSystemCache {
    pub prev: i32,
    pub next: i32,
    pub sprite: i32,
    pub sink: i8,
    pub scale: u8,
    pub cr: i8,
    pub cg: i8,
    pub cb: i8,
    pub light: i8,
    pub sat: i8,
    pub c1: u16,
    pub c2: u16,
    pub c3: u16,
    pub shine: u16,
    pub freeze: u8,
    pub grid: u8,
    pub ml: i8,
    pub ll: i8,
    pub rl: i8,
    pub ul: i8,
    pub dl: i8,
    pub hnext: i32,
    pub hprev: i32,
    pub xres: u16,
    pub yres: u16,
    pub tdx: u8,
    pub tdy: u8,
    pub xoff: i16,
    pub yoff: i16,
    pub size: i16,
    pub rgb: *mut u16,
    pub acnt: i16,
    pub apix: *mut HdApix,
    pub used: u32,
    pub lost: u32,
    pub tick: u32,
    pub vc: *mut *mut c_void,
}

/// Public image/system cache bounds, LRU heads, and color keys.
#[derive(Copy, Clone)]
pub struct CacheState {
    pub max_imagecache: i32,
    pub max_systemcache: i32,
    pub sidx_best: i32,
    pub sidx_last: i32,
    pub iidx_best: i32,
    pub iidx_last: i32,
    pub rgbcolorkey: u16,
    pub scrcolorkey: u16,
}

impl CacheState {
    pub const fn new() -> Self {
        Self {
            max_imagecache: 0,
            max_systemcache: 0,
            sidx_best: 0,
            sidx_last: 0,
            iidx_best: 0,
            iidx_last: 0,
            rgbcolorkey: irgb(31, 0, 31),
            scrcolorkey: 0,
        }
    }
}

/// Private backing stores for image/system caches, hash maps, and LUTs.
struct CacheTables {
    imagecache: Vec<CImageCache>,
    systemcache: Vec<CSystemCache>,
    ima_hash_vec: Vec<i32>,
    sys_hash_vec: Vec<i32>,
    rgb2scr_vec: Vec<u16>,
    scr2rgb_vec: Vec<u16>,
    rgbfx_light_rows: Vec<Vec<u16>>,
    rgbfx_light_ptrs: Vec<*mut u16>,
    rgbfx_freeze_rows: Vec<Vec<u16>>,
    rgbfx_freeze_ptrs: Vec<*mut u16>,
    sc_rgb_vecs: Vec<Vec<u16>>,
    sc_apix_vecs: Vec<Vec<HdApix>>,
    ic_rgb_vecs: Vec<Vec<u16>>,
    ic_a_vecs: Vec<Vec<u8>>,
}

impl CacheTables {
    const fn new() -> Self {
        Self {
            imagecache: Vec::new(),
            systemcache: Vec::new(),
            ima_hash_vec: Vec::new(),
            sys_hash_vec: Vec::new(),
            rgb2scr_vec: Vec::new(),
            scr2rgb_vec: Vec::new(),
            rgbfx_light_rows: Vec::new(),
            rgbfx_light_ptrs: Vec::new(),
            rgbfx_freeze_rows: Vec::new(),
            rgbfx_freeze_ptrs: Vec::new(),
            sc_rgb_vecs: Vec::new(),
            sc_apix_vecs: Vec::new(),
            ic_rgb_vecs: Vec::new(),
            ic_a_vecs: Vec::new(),
        }
    }
}

/// Cache hit/miss and blit counters.
#[derive(Copy, Clone)]
pub struct CacheStats {
    pub sc_miss: i32,
    pub sc_hit: i32,
    pub sc_maxstep: i32,
    pub vc_miss: i32,
    pub vc_hit: i32,
    pub vc_unique: i32,
    pub vc_unique24: i32,
    pub sc_blits: i32,
}

impl CacheStats {
    pub const fn new() -> Self {
        Self {
            sc_miss: 0,
            sc_hit: 0,
            sc_maxstep: 0,
            vc_miss: 0,
            vc_hit: 0,
            vc_unique: 0,
            vc_unique24: 0,
            sc_blits: 0,
        }
    }
}

thread_local! {
    pub static CACHE: Cell<CacheState> = const { Cell::new(CacheState::new()) };
    static CACHE_TABLES: RefCell<CacheTables> = const { RefCell::new(CacheTables::new()) };
    pub static CACHE_STATS: Cell<CacheStats> = const { Cell::new(CacheStats::new()) };
}

#[inline]
pub fn with_rgb2scr<R>(f: impl FnOnce(&[u16]) -> R) -> R {
    CACHE_TABLES.with_borrow(|t| f(&t.rgb2scr_vec))
}

#[inline]
pub fn rgb2scr_at(idx: usize) -> u16 {
    CACHE_TABLES.with_borrow(|t| t.rgb2scr_vec[idx])
}

pub fn dd_init_cache() -> i32 {
    unsafe {
        let mut cache = CACHE.get();
        let res = CACHE_TABLES.with_borrow_mut(|t| {
            cache.max_imagecache = 4096;
            t.imagecache.clear();
            t.imagecache.resize(cache.max_imagecache as usize, std::mem::zeroed());
            t.ic_rgb_vecs.clear();
            t.ic_rgb_vecs.resize_with(cache.max_imagecache as usize, Vec::new);
            t.ic_a_vecs.clear();
            t.ic_a_vecs.resize_with(cache.max_imagecache as usize, Vec::new);
            for (i, e) in t.imagecache.iter_mut().enumerate() {
                let ii = i as i32;
                e.sprite = SPRITE_NONE;
                e.prev = ii - 1;
                e.next = ii + 1;
                e.hnext = -1;
                e.hprev = -1;
            }
            t.imagecache[0].prev = IIDX_NONE;
            t.imagecache[(cache.max_imagecache - 1) as usize].next = IIDX_NONE;
            cache.iidx_best = 0;
            cache.iidx_last = cache.max_imagecache - 1;

            t.ima_hash_vec.clear();
            t.ima_hash_vec.resize(IMA_HASH_SIZE, -1);

            cache.max_systemcache = 1024 * 16;
            t.systemcache.clear();
            t.systemcache.resize(cache.max_systemcache as usize, std::mem::zeroed());
            t.sc_rgb_vecs.clear();
            t.sc_rgb_vecs.resize_with(cache.max_systemcache as usize, Vec::new);
            t.sc_apix_vecs.clear();
            t.sc_apix_vecs.resize_with(cache.max_systemcache as usize, Vec::new);
            for (i, e) in t.systemcache.iter_mut().enumerate() {
                let ii = i as i32;
                e.sprite = SPRITE_NONE;
                e.prev = ii - 1;
                e.next = ii + 1;
                e.hnext = -1;
                e.hprev = -1;
            }
            t.systemcache[0].prev = SIDX_NONE;
            t.systemcache[(cache.max_systemcache - 1) as usize].next = SIDX_NONE;
            cache.sidx_best = 0;
            cache.sidx_last = cache.max_systemcache - 1;

            t.sys_hash_vec.clear();
            t.sys_hash_vec.resize(SYS_HASH_SIZE, -1);

            t.rgb2scr_vec.clear();
            t.rgb2scr_vec.resize(65536, 0);
            t.scr2rgb_vec.clear();
            t.scr2rgb_vec.resize(65536, 0);

            for scr in 0u32..65536 {
                let (r, g, b) = if dd_cfg().rgbm == RGBM_R5G6B5 {
                    (((scr >> 11) & 0x1F) as i32, ((scr >> 6) & 0x1F) as i32, (scr & 0x1F) as i32)
                } else if dd_cfg().rgbm == RGBM_X1R5G5B5 {
                    (((scr >> 10) & 0x1F) as i32, ((scr >> 5) & 0x1F) as i32, (scr & 0x1F) as i32)
                } else if dd_cfg().rgbm == RGBM_B5G6R5 {
                    ((scr & 0x1F) as i32, ((scr >> 6) & 0x1F) as i32, ((scr >> 11) & 0x1F) as i32)
                } else {
                    return -1;
                };
                let key = irgb(r, g, b);
                t.scr2rgb_vec[scr as usize] = key;
                t.rgb2scr_vec[key as usize] = scr as u16;
            }

            cache.scrcolorkey = (view().R_MASK | view().B_MASK) as u16;
            t.scr2rgb_vec[cache.scrcolorkey as usize] = irgb(31, 31, 0);
            t.rgb2scr_vec[cache.rgbcolorkey as usize] = cache.scrcolorkey;

            t.rgbfx_light_rows.clear();
            t.rgbfx_light_ptrs.clear();
            t.rgbfx_light_rows.resize_with(MAX_RGBFX_LIGHT, Vec::new);
            t.rgbfx_light_ptrs.resize(MAX_RGBFX_LIGHT, ptr::null_mut());
            for i in 0..16usize {
                t.rgbfx_light_rows[i].resize(65536, 0);
                t.rgbfx_light_ptrs[i] = t.rgbfx_light_rows[i].as_mut_ptr();
            }
            let l0 = &mut t.rgbfx_light_rows[0];
            for rgb in 0u16..32768 {
                l0[rgb as usize] = irgb(
                    (2 * iget_r(rgb) + 4).min(31),
                    (2 * iget_g(rgb) + 4).min(31),
                    (2 * iget_b(rgb) + 4).min(31),
                );
            }
            for (i, &lm) in LIGHTMULTI.iter().enumerate().skip(1) {
                let li = &mut t.rgbfx_light_rows[i];
                let le = if dd_cfg().newlight != 0 { i as i32 } else { dd_cfg().lighteffect };
                for rgb in 0u16..32768 {
                    let r = ((lm + le) * (iget_r(rgb) * dd_cfg().gamma / 8) / (32 + le)).min(31);
                    let g = ((lm + le) * (iget_g(rgb) * dd_cfg().gamma / 8) / (32 + le)).min(31);
                    let b = ((lm + le) * (iget_b(rgb) * dd_cfg().gamma / 8) / (32 + le)).min(31);
                    if !(0..=31).contains(&r) || !(0..=31).contains(&g) || !(0..=31).contains(&b) {
                        crate::log_paranoia!(
                            "some ill rgbfx_light here r={} g={} b={} i={}",
                            r,
                            g,
                            b,
                            i
                        );
                    }
                    li[rgb as usize] = irgb(r, g, b);
                }
            }

            t.rgbfx_freeze_rows.clear();
            t.rgbfx_freeze_ptrs.clear();
            t.rgbfx_freeze_rows.resize_with(DDFX_MAX_FREEZE, Vec::new);
            t.rgbfx_freeze_ptrs.resize(DDFX_MAX_FREEZE, ptr::null_mut());
            for (i, row) in t.rgbfx_freeze_rows.iter_mut().enumerate().skip(1) {
                row.resize(65536, 0);
                t.rgbfx_freeze_ptrs[i] = row.as_mut_ptr();
                let ii = i as i32;
                let denom = (3 * DDFX_MAX_FREEZE - 1) as i32;
                for rgb in 0u16..32768 {
                    let r = (iget_r(rgb) + 31 * ii / denom).min(31);
                    let g = (iget_g(rgb) + 31 * ii / denom).min(31);
                    let b = (iget_b(rgb) + 31 * 3 * ii / denom).min(31);
                    row[rgb as usize] = irgb(r, g, b);
                }
            }

            0
        });
        CACHE.set(cache);
        res
    }
}

pub fn dd_exit_cache() {
    CACHE_TABLES.with_borrow_mut(|t| {
        t.rgb2scr_vec.clear();
        t.rgb2scr_vec.shrink_to_fit();
        t.scr2rgb_vec.clear();
        t.scr2rgb_vec.shrink_to_fit();

        t.rgbfx_freeze_rows.clear();
        t.rgbfx_freeze_rows.shrink_to_fit();
        t.rgbfx_freeze_ptrs.clear();
        t.rgbfx_freeze_ptrs.shrink_to_fit();

        t.rgbfx_light_rows.clear();
        t.rgbfx_light_rows.shrink_to_fit();
        t.rgbfx_light_ptrs.clear();
        t.rgbfx_light_ptrs.shrink_to_fit();

        t.sc_rgb_vecs.clear();
        t.sc_rgb_vecs.shrink_to_fit();
        t.sc_apix_vecs.clear();
        t.sc_apix_vecs.shrink_to_fit();
        t.systemcache.clear();
        t.systemcache.shrink_to_fit();

        t.sys_hash_vec.clear();
        t.sys_hash_vec.shrink_to_fit();

        t.ic_rgb_vecs.clear();
        t.ic_rgb_vecs.shrink_to_fit();
        t.ic_a_vecs.clear();
        t.ic_a_vecs.shrink_to_fit();
        t.imagecache.clear();
        t.imagecache.shrink_to_fit();

        t.ima_hash_vec.clear();
        t.ima_hash_vec.shrink_to_fit();
    });
    let mut cache = CACHE.get();
    cache.max_systemcache = 0;
    cache.max_imagecache = 0;
    CACHE.set(cache);
}

pub fn dd_reset_cache(reset_image: i32, reset_system: i32, reset_video: i32) -> i32 {
    crate::log_note!(
        "reset{}{}{}",
        if reset_image != 0 { " image_cache" } else { "" },
        if reset_system != 0 { " system_cache" } else { "" },
        if reset_video != 0 { " video_cache" } else { "" },
    );

    let cache = CACHE.get();
    CACHE_TABLES.with_borrow_mut(|t| {
        if reset_image != 0 && !t.imagecache.is_empty() {
            for e in t.imagecache.iter_mut().take(cache.max_imagecache as usize) {
                if e.sprite == SPRITE_NONE {
                    continue;
                }
                e.sprite = SPRITE_NONE;
                e.hnext = -1;
                e.hprev = -1;
            }
            t.ima_hash_vec[..IMA_HASH_SIZE].fill(-1);
        }

        if reset_system != 0 && !t.systemcache.is_empty() {
            for e in t.systemcache.iter_mut().take(cache.max_systemcache as usize) {
                if e.sprite == SPRITE_NONE {
                    continue;
                }
                e.sprite = SPRITE_NONE;
            }
            t.sys_hash_vec[..SYS_HASH_SIZE].fill(-1);
        }
    });
    0
}

fn ic_best(t: &mut CacheTables, cache: &mut CacheState, iidx: i32) {
    let (prev, next) = (t.imagecache[iidx as usize].prev, t.imagecache[iidx as usize].next);
    if prev == IIDX_NONE {
        return;
    }
    if next == IIDX_NONE {
        cache.iidx_last = prev;
        t.imagecache[cache.iidx_last as usize].next = IIDX_NONE;
        t.imagecache[cache.iidx_best as usize].prev = iidx;
        t.imagecache[iidx as usize].prev = IIDX_NONE;
        t.imagecache[iidx as usize].next = cache.iidx_best;
        cache.iidx_best = iidx;
        return;
    }
    t.imagecache[prev as usize].next = next;
    t.imagecache[next as usize].prev = prev;
    t.imagecache[iidx as usize].prev = IIDX_NONE;
    t.imagecache[iidx as usize].next = cache.iidx_best;
    t.imagecache[cache.iidx_best as usize].prev = iidx;
    cache.iidx_best = iidx;
}

fn ic_last(t: &mut CacheTables, cache: &mut CacheState, iidx: i32) {
    let (prev, next) = (t.imagecache[iidx as usize].prev, t.imagecache[iidx as usize].next);
    if next == IIDX_NONE {
        return;
    }
    if prev == IIDX_NONE {
        cache.iidx_best = next;
        t.imagecache[cache.iidx_best as usize].prev = IIDX_NONE;
        t.imagecache[cache.iidx_last as usize].next = iidx;
        t.imagecache[iidx as usize].prev = cache.iidx_last;
        t.imagecache[iidx as usize].next = IIDX_NONE;
        cache.iidx_last = iidx;
        return;
    }
    t.imagecache[prev as usize].next = next;
    t.imagecache[next as usize].prev = prev;
    t.imagecache[iidx as usize].prev = cache.iidx_last;
    t.imagecache[iidx as usize].next = IIDX_NONE;
    t.imagecache[cache.iidx_last as usize].next = iidx;
    cache.iidx_last = iidx;
}

fn sc_best(t: &mut CacheTables, cache: &mut CacheState, sidx: i32) {
    let (prev, next) = (t.systemcache[sidx as usize].prev, t.systemcache[sidx as usize].next);
    if prev == SIDX_NONE {
        return;
    }
    if next == SIDX_NONE {
        cache.sidx_last = prev;
        t.systemcache[cache.sidx_last as usize].next = SIDX_NONE;
        t.systemcache[cache.sidx_best as usize].prev = sidx;
        t.systemcache[sidx as usize].prev = SIDX_NONE;
        t.systemcache[sidx as usize].next = cache.sidx_best;
        cache.sidx_best = sidx;
        return;
    }
    t.systemcache[prev as usize].next = next;
    t.systemcache[next as usize].prev = prev;
    t.systemcache[sidx as usize].prev = SIDX_NONE;
    t.systemcache[sidx as usize].next = cache.sidx_best;
    t.systemcache[cache.sidx_best as usize].prev = sidx;
    cache.sidx_best = sidx;
}

fn sc_last(t: &mut CacheTables, cache: &mut CacheState, sidx: i32) {
    let (prev, next) = (t.systemcache[sidx as usize].prev, t.systemcache[sidx as usize].next);
    if next == SIDX_NONE {
        return;
    }
    if prev == SIDX_NONE {
        cache.sidx_best = next;
        t.systemcache[cache.sidx_best as usize].prev = SIDX_NONE;
        t.systemcache[cache.sidx_last as usize].next = sidx;
        t.systemcache[sidx as usize].prev = cache.sidx_last;
        t.systemcache[sidx as usize].next = SIDX_NONE;
        cache.sidx_last = sidx;
        return;
    }
    t.systemcache[prev as usize].next = next;
    t.systemcache[next as usize].prev = prev;
    t.systemcache[sidx as usize].prev = cache.sidx_last;
    t.systemcache[sidx as usize].next = SIDX_NONE;
    t.systemcache[cache.sidx_last as usize].next = sidx;
    cache.sidx_last = sidx;
}

unsafe fn ic_load(t: &mut CacheTables, cache: &mut CacheState, sprite: i32) -> i32 {
    let start = crate::util::ticks_ms();
    if !(0..=MAXSPRITE).contains(&sprite) {
        crate::log_note!("illegal sprite {} wanted in ic_load", sprite);
        return IIDX_NONE;
    }

    let bucket = (sprite as usize) % IMA_HASH_SIZE;
    let mut iidx = t.ima_hash_vec[bucket];
    while iidx != -1 {
        let (spr, nidx, pidx) = {
            let e = &t.imagecache[iidx as usize];
            (e.sprite, e.hnext, e.hprev)
        };
        if spr == sprite {
            ic_best(t, cache, iidx);
            if pidx == -1 {
                t.ima_hash_vec[bucket] = nidx;
            } else {
                t.imagecache[pidx as usize].hnext = nidx;
            }
            if nidx != -1 {
                t.imagecache[nidx as usize].hprev = pidx;
            }
            let top = t.ima_hash_vec[bucket];
            if top != -1 {
                t.imagecache[top as usize].hprev = iidx;
            }
            t.imagecache[iidx as usize].hprev = -1;
            t.imagecache[iidx as usize].hnext = top;
            t.ima_hash_vec[bucket] = iidx;
            return iidx;
        }
        iidx = nidx;
    }

    let iidx = cache.iidx_last;
    let (old_sprite, nidx, pidx) = {
        let e = &t.imagecache[iidx as usize];
        (e.sprite, e.hnext, e.hprev)
    };
    if old_sprite != SPRITE_NONE {
        let old_bucket = (old_sprite as usize) % IMA_HASH_SIZE;
        if pidx == -1 {
            t.ima_hash_vec[old_bucket] = nidx;
        } else {
            t.imagecache[pidx as usize].hnext = nidx;
        }
        if nidx != -1 {
            t.imagecache[nidx as usize].hprev = pidx;
        }
        t.imagecache[iidx as usize].sprite = SPRITE_NONE;
    }

    let ok = gfx_load_image_vecs(
        &mut t.imagecache[iidx as usize].image,
        &mut t.ic_rgb_vecs[iidx as usize],
        &mut t.ic_a_vecs[iidx as usize],
        sprite,
    );
    if ok != 0 {
        ic_last(t, cache, iidx);
        crate::log_fail!("ic_load: load_image({},{}) failed", iidx, sprite);
        return IIDX_NONE;
    }

    t.imagecache[iidx as usize].sprite = sprite;
    ic_best(t, cache, iidx);

    let top = t.ima_hash_vec[bucket];
    if top != -1 {
        t.imagecache[top as usize].hprev = iidx;
    }
    t.imagecache[iidx as usize].hprev = -1;
    t.imagecache[iidx as usize].hnext = top;
    t.ima_hash_vec[bucket] = iidx;

    with_dd_stats(|st| st.im_time += crate::util::ticks_ms().wrapping_sub(start) as i32);
    iidx
}

pub fn sys_hash_key2(sprite: i32, ml: i32, cr: i32, cg: i32, cb: i32, light: i32) -> i32 {
    (sprite
        .wrapping_add(ml << 4)
        .wrapping_add(cr << 8)
        .wrapping_add(cg << 12)
        .wrapping_add(cb << 16)
        .wrapping_add(light))
        & ((SYS_HASH_SIZE - 1) as i32)
}

fn sys_hash_key_in(t: &CacheTables, sidx: i32) -> i32 {
    let e = &t.systemcache[sidx as usize];
    sys_hash_key2(e.sprite, e.ml as i32, e.cr as i32, e.cg as i32, e.cb as i32, e.light as i32)
}

#[allow(clippy::too_many_arguments)]
unsafe fn sc_make_slow(
    t: &mut CacheTables,
    cache: &CacheState,
    sidx: usize,
    iidx: usize,
    mut sink: i8,
    freeze: u8,
    grid: u8,
    mut scale: u8,
    cr: i8,
    cg: i8,
    cb: i8,
    light: i8,
    sat: i8,
    c1v: u16,
    c2v: u16,
    c3v: u16,
    shine: u16,
    ml: i8,
    ll: i8,
    rl: i8,
    ul: i8,
    dl: i8,
) {
    let image = t.imagecache[iidx].image;
    let sc = &mut t.systemcache[sidx];
    if image.xres == 0 || image.yres == 0 {
        scale = 100;
    }

    if scale != 100 {
        sc.xres = ((image.xres - 1) as f64 * scale as f64 / 100.0).ceil() as u16;
        sc.yres = ((image.yres - 1) as f64 * scale as f64 / 100.0).ceil() as u16;
        sc.size = (sc.xres as i32 * sc.yres as i32) as i16;
        sc.xoff = (image.xoff as f64 * scale as f64 / 100.0 + 0.5).floor() as i16;
        sc.yoff = (image.yoff as f64 * scale as f64 / 100.0 + 0.5).floor() as i16;
    } else {
        sc.xres = image.xres;
        sc.yres = image.yres;
        sc.size = (sc.xres as i32 * sc.yres as i32) as i16;
        sc.xoff = image.xoff;
        sc.yoff = image.yoff;
    }

    if sink != 0 {
        sink = (sink as i32).min((sc.yres as i32 - 4).max(0)) as i8;
    }

    let sw = sc.xres as usize;
    let sh = sc.yres as usize;
    let xoff = sc.xoff as i32;
    let yoff = sc.yoff as i32;
    let yres_i = sc.yres as i32;
    let rgb_vec = &mut t.sc_rgb_vecs[sidx];
    rgb_vec.resize(sw * sh, 0);
    let sc_rgb_ptr = rgb_vec.as_mut_ptr();
    sc.rgb = sc_rgb_ptr;

    let apix_vec = &mut t.sc_apix_vecs[sidx];
    apix_vec.clear();
    let mut acnt = 0i16;

    let iw = image.xres as usize;
    let need_colorize = (c1v | c2v | c3v) != 0;
    let need_colorbalance = cr != 0 || cg != 0 || cb != 0 || light != 0 || sat != 0;
    let ck = cache.rgbcolorkey;
    let sck = cache.scrcolorkey;
    let neighbor_lit = ll != ml || rl != ml || ul != ml || dl != ml;

    for y in 0..sh {
        let yi = y as i32;
        for x in 0..sw {
            let xi = x as i32;
            let (mut irgb_val, mut a): (u16, u8);

            if scale != 100 {
                let ix = x as f64 * 100.0 / scale as f64;
                let iy = y as f64 * 100.0 / scale as f64;
                let fx = ix.floor() as usize;
                let fy = iy.floor() as usize;
                let cx = ix.ceil() as usize;
                let cy = iy.ceil() as usize;
                let high_x = ix - ix.floor();
                let high_y = iy - iy.floor();
                let low_x = 1.0 - high_x;
                let low_y = 1.0 - high_y;

                let mut dbr = 0.0f64;
                let mut dbg = 0.0f64;
                let mut dbb = 0.0f64;
                let mut dba = 0.0f64;

                let samples = [
                    (fx, fy, low_x * low_y),
                    (cx, fy, high_x * low_y),
                    (fx, cy, low_x * high_y),
                    (cx, cy, high_x * high_y),
                ];
                for &(sx, sy, w) in &samples {
                    let sidx_px = sx + sy * iw;
                    let mut p = *image.rgb.add(sidx_px);
                    if p != ck {
                        if need_colorize {
                            p = colorize_pix(p, c1v, c2v, c3v) as u16;
                        }
                        dbr += iget_r(p) as f64 * w;
                        dbg += iget_g(p) as f64 * w;
                        dbb += iget_b(p) as f64 * w;
                        let sa = if image.a.is_null() { 31 } else { *image.a.add(sidx_px) };
                        dba += sa as f64 * w;
                    }
                }
                irgb_val = irgb(dbr as i32, dbg as i32, dbb as i32);
                a = dba as u8;
            } else {
                let sidx_px = x + y * iw;
                irgb_val = *image.rgb.add(sidx_px);
                if need_colorize {
                    irgb_val = colorize_pix(irgb_val, c1v, c2v, c3v) as u16;
                }
                a = if irgb_val == ck {
                    0
                } else if image.a.is_null() {
                    31
                } else {
                    *image.a.add(sidx_px)
                };
            }

            if need_colorbalance && irgb_val != ck {
                irgb_val = colorbalance(irgb_val, cr, cg, cb, light, sat);
            }
            if shine != 0 {
                irgb_val = shine_pix(irgb_val, shine);
            }

            if neighbor_lit {
                let (mut v2, mut v3, mut v4, mut v5) = (0i32, 0i32, 0i32, 0i32);
                let (mut r2, mut g2, mut b2) = (0i32, 0i32, 0i32);
                let (mut r3, mut g3, mut b3) = (0i32, 0i32, 0i32);
                let (mut r4, mut g4, mut b4) = (0i32, 0i32, 0i32);
                let (mut r5, mut g5, mut b5) = (0i32, 0i32, 0i32);

                let lut_l = &t.rgbfx_light_rows[ll as usize];
                let lut_r = &t.rgbfx_light_rows[rl as usize];
                let lut_u = &t.rgbfx_light_rows[ul as usize];
                let lut_d = &t.rgbfx_light_rows[dl as usize];
                let lut_m = &t.rgbfx_light_rows[ml as usize];

                if yi < 10 + (20 - (20 - xi).abs()) / 2 {
                    if xi / 2 < 20 - yi {
                        v2 = -(xi / 2 - (20 - yi)) + 1;
                        let p = lut_l[irgb_val as usize];
                        r2 = iget_r(p);
                        g2 = iget_g(p);
                        b2 = iget_b(p);
                    }
                    if xi / 2 > 20 - yi {
                        v3 = (xi / 2 - (20 - yi)) + 1;
                        let p = lut_r[irgb_val as usize];
                        r3 = iget_r(p);
                        g3 = iget_g(p);
                        b3 = iget_b(p);
                    }
                    if xi / 2 > yi {
                        v4 = (xi / 2 - yi) + 1;
                        let p = lut_u[irgb_val as usize];
                        r4 = iget_r(p);
                        g4 = iget_g(p);
                        b4 = iget_b(p);
                    }
                    if xi / 2 < yi {
                        v5 = -(xi / 2 - yi) + 1;
                        let p = lut_d[irgb_val as usize];
                        r5 = iget_r(p);
                        g5 = iget_g(p);
                        b5 = iget_b(p);
                    }
                } else {
                    if xi < 10 {
                        v2 = (10 - xi) * 2 - 2;
                        let p = lut_l[irgb_val as usize];
                        r2 = iget_r(p);
                        g2 = iget_g(p);
                        b2 = iget_b(p);
                    }
                    if xi > 10 && xi < 20 {
                        v3 = (xi - 10) * 2 - 2;
                        let p = lut_r[irgb_val as usize];
                        r3 = iget_r(p);
                        g3 = iget_g(p);
                        b3 = iget_b(p);
                    }
                    if xi > 20 && xi < 30 {
                        v5 = (10 - (xi - 20)) * 2 - 2;
                        let p = lut_d[irgb_val as usize];
                        r5 = iget_r(p);
                        g5 = iget_g(p);
                        b5 = iget_b(p);
                    }
                    if xi > 30 && xi < 40 {
                        v4 = (xi - 30) * 2 - 2;
                        let p = lut_u[irgb_val as usize];
                        r4 = iget_r(p);
                        g4 = iget_g(p);
                        b4 = iget_b(p);
                    }
                }

                let v1 = 20 - (v2 + v3 + v4 + v5) / 2;
                let pm = lut_m[irgb_val as usize];
                let (r1, g1, b1) = (iget_r(pm), iget_g(pm), iget_b(pm));
                let div = v1 + v2 + v3 + v4 + v5;
                if div != 0 {
                    irgb_val = irgb(
                        (r1 * v1 + r2 * v2 + r3 * v3 + r4 * v4 + r5 * v5) / div,
                        (g1 * v1 + g2 * v2 + g3 * v3 + g4 * v4 + g5 * v5) / div,
                        (b1 * v1 + b2 * v2 + b3 * v3 + b4 * v4 + b5 * v5) / div,
                    );
                } else {
                    irgb_val = pm;
                }
            } else {
                irgb_val = t.rgbfx_light_rows[ml as usize][irgb_val as usize];
            }

            if sink != 0 && (yres_i - sink as i32) < yi {
                a = 0;
            }
            if freeze != 0 {
                irgb_val = t.rgbfx_freeze_rows[freeze as usize][irgb_val as usize];
            }
            if grid == DDFX_LEFTGRID && ((xoff + xi + yoff + yi) & 1) != 0 {
                a = 0;
            }
            if grid == DDFX_RIGHTGRID && ((xoff + xi + yoff + yi + 1) & 1) != 0 {
                a = 0;
            }

            let sptr = sc_rgb_ptr.add(x + y * sw);
            if a == 31 {
                *sptr = t.rgb2scr_vec[irgb_val as usize];
            } else if a == 0 {
                *sptr = sck;
            } else {
                apix_vec.push(HdApix { x: x as u8, y: y as u8, a, rgb: irgb_val });
                acnt += 1;
                *sptr = sck;
            }
        }
    }

    let sc = &mut t.systemcache[sidx];
    sc.acnt = acnt;
    sc.apix = if apix_vec.is_empty() { ptr::null_mut() } else { apix_vec.as_mut_ptr() };
}

#[allow(clippy::too_many_arguments)]
unsafe fn sc_make_fast(
    t: &mut CacheTables,
    cache: &CacheState,
    sidx: usize,
    iidx: usize,
    freeze: u8,
    cr: i8,
    cg: i8,
    cb: i8,
    light: i8,
    sat: i8,
    c1v: u16,
    c2v: u16,
    c3v: u16,
    shine: u16,
    ml: i8,
) {
    let image = t.imagecache[iidx].image;
    let sc = &mut t.systemcache[sidx];
    sc.xres = image.xres;
    sc.yres = image.yres;
    sc.size = (sc.xres as i32 * sc.yres as i32) as i16;
    sc.xoff = image.xoff;
    sc.yoff = image.yoff;

    let sw = sc.xres as usize;
    let sh = sc.yres as usize;
    let rgb_vec = &mut t.sc_rgb_vecs[sidx];
    rgb_vec.resize(sw * sh, 0);
    let sc_rgb_ptr = rgb_vec.as_mut_ptr();
    sc.rgb = sc_rgb_ptr;

    let apix_vec = &mut t.sc_apix_vecs[sidx];
    apix_vec.clear();
    let mut acnt = 0i16;

    let need_colorize = (c1v | c2v | c3v) != 0;
    let need_colorbalance = cr != 0 || cg != 0 || cb != 0 || light != 0 || sat != 0;
    let ck = cache.rgbcolorkey;
    let sck = cache.scrcolorkey;
    let lut_m = &t.rgbfx_light_rows[ml as usize];
    let lut_f = if freeze != 0 { Some(&t.rgbfx_freeze_rows[freeze as usize]) } else { None };

    let mut pos = 0usize;
    for y in 0..sh {
        for x in 0..sw {
            let mut irgb_val = *image.rgb.add(pos);
            if irgb_val == ck {
                *sc_rgb_ptr.add(pos) = sck;
                pos += 1;
                continue;
            }
            let a = if image.a.is_null() { 31 } else { *image.a.add(pos) };
            if need_colorize {
                irgb_val = colorize_pix(irgb_val, c1v, c2v, c3v) as u16;
            }
            if need_colorbalance {
                irgb_val = colorbalance(irgb_val, cr, cg, cb, light, sat);
            }
            if shine != 0 {
                irgb_val = shine_pix(irgb_val, shine);
            }
            irgb_val = lut_m[irgb_val as usize];
            if let Some(f_row) = lut_f {
                irgb_val = f_row[irgb_val as usize];
            }

            if a == 31 {
                *sc_rgb_ptr.add(pos) = t.rgb2scr_vec[irgb_val as usize];
            } else if a == 0 {
                *sc_rgb_ptr.add(pos) = sck;
            } else {
                apix_vec.push(HdApix { x: x as u8, y: y as u8, a, rgb: irgb_val });
                acnt += 1;
                *sc_rgb_ptr.add(pos) = sck;
            }
            pos += 1;
        }
    }

    let sc = &mut t.systemcache[sidx];
    sc.acnt = acnt;
    sc.apix = if apix_vec.is_empty() { ptr::null_mut() } else { apix_vec.as_mut_ptr() };
}

#[allow(clippy::too_many_arguments)]
unsafe fn sc_load(
    t: &mut CacheTables,
    cache: &mut CacheState,
    sprite: i32,
    sink: i32,
    freeze: i32,
    grid: i32,
    scale: i32,
    cr: i32,
    cg: i32,
    cb: i32,
    light: i32,
    sat: i32,
    c1: i32,
    c2: i32,
    c3: i32,
    shine: i32,
    ml: i32,
    ll: i32,
    rl: i32,
    ul: i32,
    dl: i32,
    checkonly: bool,
    isprefetch: bool,
) -> i32 {
    if !(0..=MAXSPRITE).contains(&sprite) {
        crate::log_note!("illegal sprite {} wanted in sc_load", sprite);
        return SIDX_NONE;
    }
    let freeze = freeze.clamp(0, DDFX_MAX_FREEZE as i32 - 1);

    let bucket = sys_hash_key2(sprite, ml, cr, cg, cb, light) as usize;
    let mut sidx = t.sys_hash_vec[bucket];
    let mut step = 0i32;
    while sidx != -1 {
        let (matched, nidx, pidx) = {
            let e = &t.systemcache[sidx as usize];
            let m = e.sprite == sprite
                && e.sink as i32 == sink
                && e.freeze as i32 == freeze
                && e.grid as i32 == grid
                && e.scale as i32 == scale
                && e.cr as i32 == cr
                && e.cg as i32 == cg
                && e.cb as i32 == cb
                && e.light as i32 == light
                && e.sat as i32 == sat
                && e.c1 as i32 == c1
                && e.c2 as i32 == c2
                && e.c3 as i32 == c3
                && e.shine as i32 == shine
                && e.ml as i32 == ml
                && e.ll as i32 == ll
                && e.rl as i32 == rl
                && e.ul as i32 == ul
                && e.dl as i32 == dl;
            (m, e.hnext, e.hprev)
        };
        if matched {
            if checkonly {
                return 1;
            }
            let mut cs = CACHE_STATS.get();
            cs.sc_hit += 1;
            cs.sc_maxstep += step;
            CACHE_STATS.set(cs);
            sc_best(t, cache, sidx);

            if pidx == -1 {
                t.sys_hash_vec[bucket] = nidx;
            } else {
                t.systemcache[pidx as usize].hnext = nidx;
            }
            if nidx != -1 {
                t.systemcache[nidx as usize].hprev = pidx;
            }
            let top = t.sys_hash_vec[bucket];
            if top != -1 {
                t.systemcache[top as usize].hprev = sidx;
            }
            t.systemcache[sidx as usize].hprev = -1;
            t.systemcache[sidx as usize].hnext = top;
            t.sys_hash_vec[bucket] = sidx;
            return sidx;
        }
        sidx = nidx;
        step += 1;
    }

    if checkonly {
        return 0;
    }
    if !isprefetch {
        let mut cs = CACHE_STATS.get();
        cs.sc_miss += 1;
        CACHE_STATS.set(cs);
    }

    let sidx = cache.sidx_last;
    let (old_sprite, nidx, pidx) = {
        let e = &t.systemcache[sidx as usize];
        (e.sprite, e.hnext, e.hprev)
    };
    if old_sprite != SPRITE_NONE {
        let old_bucket = sys_hash_key_in(t, sidx) as usize;
        if pidx == -1 {
            t.sys_hash_vec[old_bucket] = nidx;
        } else {
            t.systemcache[pidx as usize].hnext = nidx;
        }
        if nidx != -1 {
            t.systemcache[nidx as usize].hprev = pidx;
        }
        t.systemcache[sidx as usize].sprite = SPRITE_NONE;
    }

    let iidx = ic_load(t, cache, sprite);
    if iidx == IIDX_NONE {
        sc_last(t, cache, sidx);
        return SIDX_NONE;
    }

    let start = crate::util::ticks_ms();
    if scale != 100 || ll != ml || rl != ml || ul != ml || dl != ml || grid != 0 || sink != 0 {
        sc_make_slow(
            t,
            cache,
            sidx as usize,
            iidx as usize,
            sink as i8,
            freeze as u8,
            grid as u8,
            scale as u8,
            cr as i8,
            cg as i8,
            cb as i8,
            light as i8,
            sat as i8,
            c1 as u16,
            c2 as u16,
            c3 as u16,
            shine as u16,
            ml as i8,
            ll as i8,
            rl as i8,
            ul as i8,
            dl as i8,
        );
    } else {
        sc_make_fast(
            t,
            cache,
            sidx as usize,
            iidx as usize,
            freeze as u8,
            cr as i8,
            cg as i8,
            cb as i8,
            light as i8,
            sat as i8,
            c1 as u16,
            c2 as u16,
            c3 as u16,
            shine as u16,
            ml as i8,
        );
    }
    with_dd_stats(|st| {
        st.sc_time += crate::util::ticks_ms().wrapping_sub(start) as i32;
        st.sm_cnt += 1;
    });

    let top = t.sys_hash_vec[bucket];
    if top != -1 {
        t.systemcache[top as usize].hprev = sidx;
    }
    let e = &mut t.systemcache[sidx as usize];
    e.sprite = sprite;
    e.sink = sink as i8;
    e.freeze = freeze as u8;
    e.grid = grid as u8;
    e.scale = scale as u8;
    e.cr = cr as i8;
    e.cg = cg as i8;
    e.cb = cb as i8;
    e.light = light as i8;
    e.sat = sat as i8;
    e.c1 = c1 as u16;
    e.c2 = c2 as u16;
    e.c3 = c3 as u16;
    e.shine = shine as u16;
    e.ml = ml as i8;
    e.ll = ll as i8;
    e.rl = rl as i8;
    e.ul = ul as i8;
    e.dl = dl as i8;
    e.hprev = -1;
    e.hnext = top;
    t.sys_hash_vec[bucket] = sidx;

    let e = &mut t.systemcache[sidx as usize];
    e.tdx = ((e.xres as i32 + TILESIZEDX - 1) / TILESIZEDX) as u8;
    e.tdy = ((e.yres as i32 + TILESIZEDY - 1) / TILESIZEDY) as u8;
    e.lost = 1;
    hd_invalidate_sc(sidx);

    sc_best(t, cache, sidx);
    sidx
}

pub fn dd_copysprite_fx(ddfx: *mut CDdfx, mut scrx: i32, mut scry: i32) -> i32 {
    if ddfx.is_null() {
        return 0;
    }
    unsafe {
        let fx = &*ddfx;
        let mut cache = CACHE.get();
        let draw_args = CACHE_TABLES.with_borrow_mut(|t| {
            let sidx = sc_load(
                t,
                &mut cache,
                fx.sprite,
                fx.sink as i32,
                fx.freeze as i32,
                fx.grid as i32,
                fx.scale as i32,
                fx.cr as i32,
                fx.cg as i32,
                fx.cb as i32,
                fx.clight as i32,
                fx.sat as i32,
                fx.c1 as i32,
                fx.c2 as i32,
                fx.c3 as i32,
                fx.shine as i32,
                fx.ml as i32,
                fx.ll as i32,
                fx.rl as i32,
                fx.ul as i32,
                fx.dl as i32,
                false,
                false,
            );
            if sidx == SIDX_NONE {
                return None;
            }
            let sc = t.systemcache[sidx as usize];
            Some((sidx, sc, t.scr2rgb_vec.as_ptr(), t.rgbfx_freeze_ptrs.as_ptr()))
        });
        CACHE.set(cache);
        let Some((sidx, sc, scr2rgb_ptr, freeze_ptrs)) = draw_args else {
            return 0;
        };

        if fx.align == DD_OFFSET {
            scrx += sc.xoff as i32;
            scry += sc.yoff as i32;
        } else if fx.align == DD_CENTER {
            scrx -= sc.xres as i32 / 2;
            scry -= sc.yres as i32 / 2;
        }

        let extra_clip = fx.clipsx != fx.clipex || fx.clipsy != fx.clipey;
        if extra_clip {
            dd_push_clip();
            if fx.clipsx != fx.clipex {
                dd_more_clip(
                    scrx - sc.xoff as i32 + fx.clipsx as i32,
                    dd_cfg().clipsy,
                    scrx - sc.xoff as i32 + fx.clipex as i32,
                    dd_cfg().clipey,
                );
            }
            if fx.clipsy != fx.clipey {
                dd_more_clip(
                    dd_cfg().clipsx,
                    scry - sc.yoff as i32 + fx.clipsy as i32,
                    dd_cfg().clipex,
                    scry - sc.yoff as i32 + fx.clipey as i32,
                );
            }
        }

        let shade = crate::upscale::SpriteShade {
            ml: sc.ml,
            ll: sc.ll,
            rl: sc.rl,
            ul: sc.ul,
            dl: sc.dl,
            cr: sc.cr,
            cg: sc.cg,
            cb: sc.cb,
            clight: sc.light,
            sat: sc.sat,
            gamma: dd_cfg().gamma,
        };
        hd_draw_sprite(
            sidx,
            sc.sprite,
            sc.xres as i32,
            sc.yres as i32,
            sc.rgb,
            cache.scrcolorkey,
            sc.apix as *const c_void,
            sc.acnt as i32,
            fx.grid as i32,
            fx.freeze as i32,
            sc.xoff as i32,
            sc.yoff as i32,
            scrx,
            scry,
            view().x_offset,
            view().y_offset,
            dd_cfg().clipsx,
            dd_cfg().clipsy,
            dd_cfg().clipex,
            dd_cfg().clipey,
            scr2rgb_ptr as *mut u16,
            freeze_ptrs as *const *const u16,
            shade,
        );

        if extra_clip {
            dd_pop_clip();
        }
        1
    }
}
