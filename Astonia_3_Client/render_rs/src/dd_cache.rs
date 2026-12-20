//! Image cache, system cache, prefetch queue, light/freeze LUTs, and `dd_copysprite_fx`.
//! Direct ABI-compatible port of the cache pipeline in `Astonia_3_Client/moac/dd.c`.

use std::ffi::c_void;
use std::ptr;

use crate::dd_color::{colorbalance, colorize_pix, shine_pix};
use crate::dd_text::{dd_more_clip, dd_pop_clip, dd_push_clip};
use crate::game_ui::CDdfx;
use crate::gfx::{gfx_load_image, CImage};
use crate::upscale::HdApix;

const MAXSPRITE: i32 = 250_000;
const MEM_GLOB: i32 = 3;
const MEM_SC: i32 = 6;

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
const MAXPRE: usize = 16384;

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
pub struct CImageCache {
    pub prev: i32,
    pub next: i32,
    pub hnext: i32,
    pub hprev: i32,
    pub sprite: i32,
    pub image: CImage,
}

#[repr(C)]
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

#[repr(C)]
#[derive(Copy, Clone)]
struct Prefetch {
    attick: i32,
    sprite: i32,
    sink: i8,
    scale: u8,
    cr: u8,
    cg: u8,
    cb: u8,
    light: u8,
    sat: u8,
    c1: u16,
    c2: u16,
    c3: u16,
    shine: u16,
    ml: i8,
    ll: i8,
    rl: i8,
    ul: i8,
    dl: i8,
    freeze: u8,
    grid: u8,
}

const EMPTY_PREFETCH: Prefetch = Prefetch {
    attick: 0,
    sprite: 0,
    sink: 0,
    scale: 0,
    cr: 0,
    cg: 0,
    cb: 0,
    light: 0,
    sat: 0,
    c1: 0,
    c2: 0,
    c3: 0,
    shine: 0,
    ml: 0,
    ll: 0,
    rl: 0,
    ul: 0,
    dl: 0,
    freeze: 0,
    grid: 0,
};

// Shared cache globals (owned here)
#[no_mangle]
pub static mut max_imagecache: i32 = 0;
#[no_mangle]
pub static mut max_systemcache: i32 = 0;
#[no_mangle]
pub static mut imagecache: *mut CImageCache = ptr::null_mut();
#[no_mangle]
pub static mut systemcache: *mut CSystemCache = ptr::null_mut();
#[no_mangle]
pub static mut sidx_best: i32 = 0;
#[no_mangle]
pub static mut sidx_last: i32 = 0;
#[no_mangle]
pub static mut iidx_best: i32 = 0;
#[no_mangle]
pub static mut iidx_last: i32 = 0;

#[no_mangle]
pub static mut rgbcolorkey: u16 = irgb(31, 0, 31);
#[no_mangle]
pub static mut rgbcolorkey2: u16 = irgb(16, 0, 16);
#[no_mangle]
pub static mut scrcolorkey: u16 = 0;
#[no_mangle]
pub static mut rgb2scr: *mut u16 = ptr::null_mut();
#[no_mangle]
pub static mut scr2rgb: *mut u16 = ptr::null_mut();
#[no_mangle]
pub static mut rgbfx_light: *mut *mut u16 = ptr::null_mut();
#[no_mangle]
pub static mut rgbfx_freeze: *mut *mut u16 = ptr::null_mut();

#[no_mangle]
pub static mut sc_miss: i32 = 0;
#[no_mangle]
pub static mut sc_hit: i32 = 0;
#[no_mangle]
pub static mut sc_maxstep: i32 = 0;
#[no_mangle]
pub static mut vc_miss: i32 = 0;
#[no_mangle]
pub static mut vc_hit: i32 = 0;
#[no_mangle]
pub static mut vc_unique: i32 = 0;
#[no_mangle]
pub static mut vc_unique24: i32 = 0;
#[no_mangle]
pub static mut sc_blits: i32 = 0;

static mut IMA_HASH: *mut i32 = ptr::null_mut();
static mut SYS_HASH: *mut i32 = ptr::null_mut();
static mut PRE: [Prefetch; MAXPRE] = [EMPTY_PREFETCH; MAXPRE];
static mut PRE_IN: usize = 0;
static mut PRE_OUT: usize = 0;

extern "C" {
    static rgbm: i32;
    static R_MASK: u32;
    static B_MASK: u32;
    static dd_gamma: i32;
    static dd_lighteffect: i32;
    static newlight: i32;
    static mut im_time: i32;
    static mut sc_time: i32;
    static mut sm_cnt: i32;
    static x_offset: i32;
    static y_offset: i32;
    static clipsx: i32;
    static clipsy: i32;
    static clipex: i32;
    static clipey: i32;

    fn xcalloc(size: i32, typ: i32) -> *mut c_void;
    fn xmalloc(size: i32, typ: i32) -> *mut c_void;
    fn xrealloc(ptr: *mut c_void, size: i32, typ: i32) -> *mut c_void;
    fn xfree(ptr: *mut c_void);
    fn GetTickCount() -> u32;
    fn hd_invalidate_sc(sidx: i32);
    fn hd_draw_sprite(
        sidx: i32,
        sprite: i32,
        xres: i32,
        yres: i32,
        rgb: *const u16,
        colorkey: u16,
        apix: *const HdApix,
        acnt: i32,
        grid: i32,
        freeze: i32,
        xoff: i32,
        yoff: i32,
        scrx: i32,
        scry: i32,
        x_off: i32,
        y_off: i32,
        csx: i32,
        csy: i32,
        cex: i32,
        cey: i32,
        s2r: *const u16,
        frz: *const *const u16,
    );
}

#[no_mangle]
pub extern "C" fn vget(tx: i32, ty: i32, tdx: i32, _tdy: i32) -> i32 {
    tx + ty * tdx
}

#[no_mangle]
pub extern "C" fn dd_init_cache() -> i32 {
    unsafe {
        max_imagecache = 4096;
        let ic_bytes = (max_imagecache as usize * std::mem::size_of::<CImageCache>()) as i32;
        imagecache = xcalloc(ic_bytes, MEM_GLOB) as *mut CImageCache;
        for i in 0..max_imagecache {
            let e = &mut *imagecache.add(i as usize);
            e.sprite = SPRITE_NONE;
            e.prev = i - 1;
            e.next = i + 1;
            e.hnext = -1;
            e.hprev = -1;
        }
        (*imagecache).prev = IIDX_NONE;
        (*imagecache.add((max_imagecache - 1) as usize)).next = IIDX_NONE;
        iidx_best = 0;
        iidx_last = max_imagecache - 1;

        IMA_HASH = xmalloc((IMA_HASH_SIZE * std::mem::size_of::<i32>()) as i32, MEM_GLOB) as *mut i32;
        for i in 0..IMA_HASH_SIZE {
            *IMA_HASH.add(i) = -1;
        }

        max_systemcache = 1024 * 16;
        let sc_bytes = (max_systemcache as usize * std::mem::size_of::<CSystemCache>()) as i32;
        systemcache = xcalloc(sc_bytes, MEM_GLOB) as *mut CSystemCache;
        for i in 0..max_systemcache {
            let e = &mut *systemcache.add(i as usize);
            e.sprite = SPRITE_NONE;
            e.prev = i - 1;
            e.next = i + 1;
            e.hnext = -1;
            e.hprev = -1;
        }
        (*systemcache).prev = SIDX_NONE;
        (*systemcache.add((max_systemcache - 1) as usize)).next = SIDX_NONE;
        sidx_best = 0;
        sidx_last = max_systemcache - 1;

        SYS_HASH = xmalloc((SYS_HASH_SIZE * std::mem::size_of::<i32>()) as i32, MEM_GLOB) as *mut i32;
        for i in 0..SYS_HASH_SIZE {
            *SYS_HASH.add(i) = -1;
        }

        rgb2scr = xmalloc((65536 * std::mem::size_of::<u16>()) as i32, MEM_GLOB) as *mut u16;
        scr2rgb = xmalloc((65536 * std::mem::size_of::<u16>()) as i32, MEM_GLOB) as *mut u16;

        for scr in 0u32..65536 {
            let (r, g, b) = if rgbm == RGBM_R5G6B5 {
                (((scr >> 11) & 0x1F) as i32, ((scr >> 6) & 0x1F) as i32, (scr & 0x1F) as i32)
            } else if rgbm == RGBM_X1R5G5B5 {
                (((scr >> 10) & 0x1F) as i32, ((scr >> 5) & 0x1F) as i32, (scr & 0x1F) as i32)
            } else if rgbm == RGBM_B5G6R5 {
                ((scr & 0x1F) as i32, ((scr >> 6) & 0x1F) as i32, ((scr >> 11) & 0x1F) as i32)
            } else {
                return -1;
            };
            let key = irgb(r, g, b);
            *scr2rgb.add(scr as usize) = key;
            *rgb2scr.add(key as usize) = scr as u16;
        }

        scrcolorkey = (R_MASK | B_MASK) as u16;
        *scr2rgb.add(scrcolorkey as usize) = irgb(31, 31, 0);
        *rgb2scr.add(rgbcolorkey as usize) = scrcolorkey;

        rgbfx_light =
            xcalloc((MAX_RGBFX_LIGHT * std::mem::size_of::<*mut u16>()) as i32, MEM_GLOB)
                as *mut *mut u16;
        for i in 0..16usize {
            *rgbfx_light.add(i) =
                xcalloc((65536 * std::mem::size_of::<u16>()) as i32, MEM_GLOB) as *mut u16;
        }
        let l0 = *rgbfx_light;
        for rgb in 0u16..32768 {
            *l0.add(rgb as usize) = irgb(
                (2 * iget_r(rgb) + 4).min(31),
                (2 * iget_g(rgb) + 4).min(31),
                (2 * iget_b(rgb) + 4).min(31),
            );
        }
        for i in 1..=15usize {
            let li = *rgbfx_light.add(i);
            let lm = LIGHTMULTI[i];
            let le = if newlight != 0 { i as i32 } else { dd_lighteffect };
            for rgb in 0u16..32768 {
                let r = ((lm + le) * (iget_r(rgb) * dd_gamma / 8) / (32 + le)).min(31);
                let g = ((lm + le) * (iget_g(rgb) * dd_gamma / 8) / (32 + le)).min(31);
                let b = ((lm + le) * (iget_b(rgb) * dd_gamma / 8) / (32 + le)).min(31);
                if !(0..=31).contains(&r) || !(0..=31).contains(&g) || !(0..=31).contains(&b) {
                    crate::log_paranoia!(
                        "some ill rgbfx_light here r={} g={} b={} i={}",
                        r, g, b, i
                    );
                }
                *li.add(rgb as usize) = irgb(r, g, b);
            }
        }

        rgbfx_freeze =
            xcalloc((DDFX_MAX_FREEZE * std::mem::size_of::<*mut u16>()) as i32, MEM_GLOB)
                as *mut *mut u16;
        for i in 1..DDFX_MAX_FREEZE {
            let fi = xcalloc((65536 * std::mem::size_of::<u16>()) as i32, MEM_GLOB) as *mut u16;
            *rgbfx_freeze.add(i) = fi;
            let ii = i as i32;
            let denom = (3 * DDFX_MAX_FREEZE - 1) as i32;
            for rgb in 0u16..32768 {
                let r = (iget_r(rgb) + 31 * ii / denom).min(31);
                let g = (iget_g(rgb) + 31 * ii / denom).min(31);
                let b = (iget_b(rgb) + 31 * 3 * ii / denom).min(31);
                *fi.add(rgb as usize) = irgb(r, g, b);
            }
        }

        0
    }
}

#[no_mangle]
pub extern "C" fn dd_exit_cache() {
    unsafe {
        xfree(rgb2scr as *mut c_void);
        rgb2scr = ptr::null_mut();
        xfree(scr2rgb as *mut c_void);
        scr2rgb = ptr::null_mut();

        if !rgbfx_freeze.is_null() {
            for i in 1..DDFX_MAX_FREEZE {
                xfree(*rgbfx_freeze.add(i) as *mut c_void);
            }
            xfree(rgbfx_freeze as *mut c_void);
            rgbfx_freeze = ptr::null_mut();
        }
        if !rgbfx_light.is_null() {
            for i in 0..16usize {
                xfree(*rgbfx_light.add(i) as *mut c_void);
            }
            xfree(rgbfx_light as *mut c_void);
            rgbfx_light = ptr::null_mut();
        }

        if !systemcache.is_null() {
            for i in 0..max_systemcache as usize {
                let e = &mut *systemcache.add(i);
                xfree(e.rgb as *mut c_void);
                xfree(e.apix as *mut c_void);
                xfree(e.vc as *mut c_void);
            }
            xfree(systemcache as *mut c_void);
            systemcache = ptr::null_mut();
        }
        max_systemcache = 0;

        xfree(SYS_HASH as *mut c_void);
        SYS_HASH = ptr::null_mut();

        if !imagecache.is_null() {
            for i in 0..max_imagecache as usize {
                let e = &mut *imagecache.add(i);
                xfree(e.image.rgb as *mut c_void);
                xfree(e.image.a as *mut c_void);
            }
            xfree(imagecache as *mut c_void);
            imagecache = ptr::null_mut();
        }
        max_imagecache = 0;

        xfree(IMA_HASH as *mut c_void);
        IMA_HASH = ptr::null_mut();
    }
}

#[no_mangle]
pub extern "C" fn dd_reset_cache(reset_image: i32, reset_system: i32, reset_video: i32) -> i32 {
    unsafe {
        crate::log_note!(
            "reset{}{}{}",
            if reset_image != 0 { " image_cache" } else { "" },
            if reset_system != 0 { " system_cache" } else { "" },
            if reset_video != 0 { " video_cache" } else { "" },
        );

        if reset_image != 0 && !imagecache.is_null() {
            for i in 0..max_imagecache as usize {
                let e = &mut *imagecache.add(i);
                if e.sprite == SPRITE_NONE {
                    continue;
                }
                e.sprite = SPRITE_NONE;
                e.hnext = -1;
                e.hprev = -1;
            }
            for i in 0..IMA_HASH_SIZE {
                *IMA_HASH.add(i) = -1;
            }
        }

        if reset_system != 0 && !systemcache.is_null() {
            for i in 0..max_systemcache as usize {
                let e = &mut *systemcache.add(i);
                if e.sprite == SPRITE_NONE {
                    continue;
                }
                e.sprite = SPRITE_NONE;
            }
            for i in 0..SYS_HASH_SIZE {
                *SYS_HASH.add(i) = -1;
            }
        }
        0
    }
}

unsafe fn ic_best(iidx: i32) {
    let e = &mut *imagecache.add(iidx as usize);
    if e.prev == IIDX_NONE {
        return;
    }
    if e.next == IIDX_NONE {
        iidx_last = e.prev;
        (*imagecache.add(iidx_last as usize)).next = IIDX_NONE;
        (*imagecache.add(iidx_best as usize)).prev = iidx;
        e.prev = IIDX_NONE;
        e.next = iidx_best;
        iidx_best = iidx;
        return;
    }
    let prev = e.prev;
    let next = e.next;
    (*imagecache.add(prev as usize)).next = next;
    (*imagecache.add(next as usize)).prev = prev;
    e.prev = IIDX_NONE;
    e.next = iidx_best;
    (*imagecache.add(iidx_best as usize)).prev = iidx;
    iidx_best = iidx;
}

unsafe fn ic_last(iidx: i32) {
    let e = &mut *imagecache.add(iidx as usize);
    if e.next == IIDX_NONE {
        return;
    }
    if e.prev == IIDX_NONE {
        iidx_best = e.next;
        (*imagecache.add(iidx_best as usize)).prev = IIDX_NONE;
        (*imagecache.add(iidx_last as usize)).next = iidx;
        e.prev = iidx_last;
        e.next = IIDX_NONE;
        iidx_last = iidx;
        return;
    }
    let prev = e.prev;
    let next = e.next;
    (*imagecache.add(prev as usize)).next = next;
    (*imagecache.add(next as usize)).prev = prev;
    e.prev = iidx_last;
    e.next = IIDX_NONE;
    (*imagecache.add(iidx_last as usize)).next = iidx;
    iidx_last = iidx;
}

unsafe fn sc_best(sidx: i32) {
    let e = &mut *systemcache.add(sidx as usize);
    if e.prev == SIDX_NONE {
        return;
    }
    if e.next == SIDX_NONE {
        sidx_last = e.prev;
        (*systemcache.add(sidx_last as usize)).next = SIDX_NONE;
        (*systemcache.add(sidx_best as usize)).prev = sidx;
        e.prev = SIDX_NONE;
        e.next = sidx_best;
        sidx_best = sidx;
        return;
    }
    let prev = e.prev;
    let next = e.next;
    (*systemcache.add(prev as usize)).next = next;
    (*systemcache.add(next as usize)).prev = prev;
    e.prev = SIDX_NONE;
    e.next = sidx_best;
    (*systemcache.add(sidx_best as usize)).prev = sidx;
    sidx_best = sidx;
}

unsafe fn sc_last(sidx: i32) {
    let e = &mut *systemcache.add(sidx as usize);
    if e.next == SIDX_NONE {
        return;
    }
    if e.prev == SIDX_NONE {
        sidx_best = e.next;
        (*systemcache.add(sidx_best as usize)).prev = SIDX_NONE;
        (*systemcache.add(sidx_last as usize)).next = sidx;
        e.prev = sidx_last;
        e.next = SIDX_NONE;
        sidx_last = sidx;
        return;
    }
    let prev = e.prev;
    let next = e.next;
    (*systemcache.add(prev as usize)).next = next;
    (*systemcache.add(next as usize)).prev = prev;
    e.prev = sidx_last;
    e.next = SIDX_NONE;
    (*systemcache.add(sidx_last as usize)).next = sidx;
    sidx_last = sidx;
}

unsafe fn ic_load(sprite: i32) -> i32 {
    let start = GetTickCount();
    if sprite > MAXSPRITE || sprite < 0 {
        crate::log_note!("illegal sprite {} wanted in ic_load", sprite);
        return IIDX_NONE;
    }

    let bucket = (sprite as usize) % IMA_HASH_SIZE;
    let mut iidx = *IMA_HASH.add(bucket);
    while iidx != -1 {
        let e = &mut *imagecache.add(iidx as usize);
        if e.sprite == sprite {
            ic_best(iidx);
            let nidx = e.hnext;
            let pidx = e.hprev;
            if pidx == -1 {
                *IMA_HASH.add(bucket) = nidx;
            } else {
                (*imagecache.add(pidx as usize)).hnext = nidx;
            }
            if nidx != -1 {
                (*imagecache.add(nidx as usize)).hprev = pidx;
            }
            let top = *IMA_HASH.add(bucket);
            if top != -1 {
                (*imagecache.add(top as usize)).hprev = iidx;
            }
            e.hprev = -1;
            e.hnext = top;
            *IMA_HASH.add(bucket) = iidx;
            return iidx;
        }
        iidx = e.hnext;
    }

    let iidx = iidx_last;
    let e = &mut *imagecache.add(iidx as usize);
    if e.sprite != SPRITE_NONE {
        let old_bucket = (e.sprite as usize) % IMA_HASH_SIZE;
        let nidx = e.hnext;
        let pidx = e.hprev;
        if pidx == -1 {
            *IMA_HASH.add(old_bucket) = nidx;
        } else {
            (*imagecache.add(pidx as usize)).hnext = nidx;
        }
        if nidx != -1 {
            (*imagecache.add(nidx as usize)).hprev = pidx;
        }
        e.sprite = SPRITE_NONE;
    }

    if gfx_load_image(&mut e.image, sprite) != 0 {
        ic_last(iidx);
        crate::log_fail!("ic_load: load_image({},{}) failed", iidx, sprite);
        return IIDX_NONE;
    }

    e.sprite = sprite;
    ic_best(iidx);

    let top = *IMA_HASH.add(bucket);
    if top != -1 {
        (*imagecache.add(top as usize)).hprev = iidx;
    }
    e.hprev = -1;
    e.hnext = top;
    *IMA_HASH.add(bucket) = iidx;

    im_time += GetTickCount().wrapping_sub(start) as i32;
    iidx
}

#[no_mangle]
pub extern "C" fn sys_hash_key2(sprite: i32, ml: i32, cr: i32, cg: i32, cb: i32, light: i32) -> i32 {
    (sprite
        .wrapping_add(ml << 4)
        .wrapping_add(cr << 8)
        .wrapping_add(cg << 12)
        .wrapping_add(cb << 16)
        .wrapping_add(light))
        & ((SYS_HASH_SIZE - 1) as i32)
}

#[no_mangle]
pub extern "C" fn sys_hash_key(sidx: i32) -> i32 {
    unsafe {
        let e = &*systemcache.add(sidx as usize);
        sys_hash_key2(
            e.sprite,
            e.ml as i32,
            e.cr as i32,
            e.cg as i32,
            e.cb as i32,
            e.light as i32,
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn sc_make_slow(
    sc: &mut CSystemCache,
    image: &CImage,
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
    sc.rgb = xrealloc(sc.rgb as *mut c_void, (sw * sh * 2) as i32, MEM_SC) as *mut u16;

    let mut amax = sc.acnt as usize;
    sc.acnt = 0;

    let iw = image.xres as usize;
    let need_colorize = (c1v | c2v | c3v) != 0;
    let need_colorbalance = cr != 0 || cg != 0 || cb != 0 || light != 0 || sat != 0;
    let ck = rgbcolorkey;
    let sck = scrcolorkey;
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
                    let sidx = sx + sy * iw;
                    let mut p = *image.rgb.add(sidx);
                    if p != ck {
                        if need_colorize {
                            p = colorize_pix(p, c1v, c2v, c3v) as u16;
                        }
                        dbr += iget_r(p) as f64 * w;
                        dbg += iget_g(p) as f64 * w;
                        dbb += iget_b(p) as f64 * w;
                        let sa = if image.a.is_null() { 31 } else { *image.a.add(sidx) };
                        dba += sa as f64 * w;
                    }
                }
                irgb_val = irgb(dbr as i32, dbg as i32, dbb as i32);
                a = dba as u8;
            } else {
                let sidx = x + y * iw;
                irgb_val = *image.rgb.add(sidx);
                if need_colorize {
                    irgb_val = colorize_pix(irgb_val, c1v, c2v, c3v) as u16;
                }
                a = if irgb_val == ck {
                    0
                } else if image.a.is_null() {
                    31
                } else {
                    *image.a.add(sidx)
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

                let lut_l = *rgbfx_light.add(ll as usize);
                let lut_r = *rgbfx_light.add(rl as usize);
                let lut_u = *rgbfx_light.add(ul as usize);
                let lut_d = *rgbfx_light.add(dl as usize);
                let lut_m = *rgbfx_light.add(ml as usize);

                if yi < 10 + (20 - (20 - xi).abs()) / 2 {
                    if xi / 2 < 20 - yi {
                        v2 = -(xi / 2 - (20 - yi)) + 1;
                        let p = *lut_l.add(irgb_val as usize);
                        r2 = iget_r(p);
                        g2 = iget_g(p);
                        b2 = iget_b(p);
                    }
                    if xi / 2 > 20 - yi {
                        v3 = (xi / 2 - (20 - yi)) + 1;
                        let p = *lut_r.add(irgb_val as usize);
                        r3 = iget_r(p);
                        g3 = iget_g(p);
                        b3 = iget_b(p);
                    }
                    if xi / 2 > yi {
                        v4 = (xi / 2 - yi) + 1;
                        let p = *lut_u.add(irgb_val as usize);
                        r4 = iget_r(p);
                        g4 = iget_g(p);
                        b4 = iget_b(p);
                    }
                    if xi / 2 < yi {
                        v5 = -(xi / 2 - yi) + 1;
                        let p = *lut_d.add(irgb_val as usize);
                        r5 = iget_r(p);
                        g5 = iget_g(p);
                        b5 = iget_b(p);
                    }
                } else {
                    if xi < 10 {
                        v2 = (10 - xi) * 2 - 2;
                        let p = *lut_l.add(irgb_val as usize);
                        r2 = iget_r(p);
                        g2 = iget_g(p);
                        b2 = iget_b(p);
                    }
                    if xi > 10 && xi < 20 {
                        v3 = (xi - 10) * 2 - 2;
                        let p = *lut_r.add(irgb_val as usize);
                        r3 = iget_r(p);
                        g3 = iget_g(p);
                        b3 = iget_b(p);
                    }
                    if xi > 20 && xi < 30 {
                        v5 = (10 - (xi - 20)) * 2 - 2;
                        let p = *lut_d.add(irgb_val as usize);
                        r5 = iget_r(p);
                        g5 = iget_g(p);
                        b5 = iget_b(p);
                    }
                    if xi > 30 && xi < 40 {
                        v4 = (xi - 30) * 2 - 2;
                        let p = *lut_u.add(irgb_val as usize);
                        r4 = iget_r(p);
                        g4 = iget_g(p);
                        b4 = iget_b(p);
                    }
                }

                let v1 = 20 - (v2 + v3 + v4 + v5) / 2;
                let pm = *lut_m.add(irgb_val as usize);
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
                irgb_val = *(*rgbfx_light.add(ml as usize)).add(irgb_val as usize);
            }

            if sink != 0 && (sc.yres as i32 - sink as i32) < yi {
                a = 0;
            }
            if freeze != 0 {
                irgb_val = *(*rgbfx_freeze.add(freeze as usize)).add(irgb_val as usize);
            }
            if grid == DDFX_LEFTGRID && ((sc.xoff as i32 + xi + sc.yoff as i32 + yi) & 1) != 0 {
                a = 0;
            }
            if grid == DDFX_RIGHTGRID && ((sc.xoff as i32 + xi + sc.yoff as i32 + yi + 1) & 1) != 0
            {
                a = 0;
            }

            let sptr = sc.rgb.add(x + y * sw);
            if a == 31 {
                *sptr = *rgb2scr.add(irgb_val as usize);
            } else if a == 0 {
                *sptr = sck;
            } else {
                let cnt = sc.acnt as usize;
                if cnt == amax {
                    amax += 64;
                    sc.apix = xrealloc(
                        sc.apix as *mut c_void,
                        (amax * std::mem::size_of::<HdApix>()) as i32,
                        MEM_SC,
                    ) as *mut HdApix;
                }
                *sc.apix.add(cnt) = HdApix {
                    x: x as u8,
                    y: y as u8,
                    a,
                    rgb: irgb_val,
                };
                sc.acnt += 1;
                *sptr = sck;
            }
        }
    }

    sc.apix = xrealloc(
        sc.apix as *mut c_void,
        (sc.acnt as usize * std::mem::size_of::<HdApix>()) as i32,
        MEM_SC,
    ) as *mut HdApix;
}

#[allow(clippy::too_many_arguments)]
unsafe fn sc_make_fast(
    sc: &mut CSystemCache,
    image: &CImage,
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
    sc.xres = image.xres;
    sc.yres = image.yres;
    sc.size = (sc.xres as i32 * sc.yres as i32) as i16;
    sc.xoff = image.xoff;
    sc.yoff = image.yoff;

    let sw = sc.xres as usize;
    let sh = sc.yres as usize;
    sc.rgb = xrealloc(sc.rgb as *mut c_void, (sw * sh * 2) as i32, MEM_SC) as *mut u16;

    let mut amax = sc.acnt as usize;
    sc.acnt = 0;

    let need_colorize = (c1v | c2v | c3v) != 0;
    let need_colorbalance = cr != 0 || cg != 0 || cb != 0 || light != 0 || sat != 0;
    let ck = rgbcolorkey;
    let sck = scrcolorkey;
    let lut_m = *rgbfx_light.add(ml as usize);
    let lut_f = if freeze != 0 {
        *rgbfx_freeze.add(freeze as usize)
    } else {
        ptr::null_mut()
    };

    let mut pos = 0usize;
    for y in 0..sh {
        for x in 0..sw {
            let mut irgb_val = *image.rgb.add(pos);
            if irgb_val == ck {
                *sc.rgb.add(pos) = sck;
                pos += 1;
                continue;
            }
            let a = if image.a.is_null() {
                31
            } else {
                *image.a.add(pos)
            };
            if need_colorize {
                irgb_val = colorize_pix(irgb_val, c1v, c2v, c3v) as u16;
            }
            if need_colorbalance {
                irgb_val = colorbalance(irgb_val, cr, cg, cb, light, sat);
            }
            if shine != 0 {
                irgb_val = shine_pix(irgb_val, shine);
            }
            irgb_val = *lut_m.add(irgb_val as usize);
            if !lut_f.is_null() {
                irgb_val = *lut_f.add(irgb_val as usize);
            }

            if a == 31 {
                *sc.rgb.add(pos) = *rgb2scr.add(irgb_val as usize);
            } else if a == 0 {
                *sc.rgb.add(pos) = sck;
            } else {
                let cnt = sc.acnt as usize;
                if cnt == amax {
                    amax += 64;
                    sc.apix = xrealloc(
                        sc.apix as *mut c_void,
                        (amax * std::mem::size_of::<HdApix>()) as i32,
                        MEM_SC,
                    ) as *mut HdApix;
                }
                *sc.apix.add(cnt) = HdApix {
                    x: x as u8,
                    y: y as u8,
                    a,
                    rgb: irgb_val,
                };
                sc.acnt += 1;
                *sc.rgb.add(pos) = sck;
            }
            pos += 1;
        }
    }

    sc.apix = xrealloc(
        sc.apix as *mut c_void,
        (sc.acnt as usize * std::mem::size_of::<HdApix>()) as i32,
        MEM_SC,
    ) as *mut HdApix;
}

#[allow(clippy::too_many_arguments)]
unsafe fn sc_load(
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
    if sprite > MAXSPRITE || sprite < 0 {
        crate::log_note!("illegal sprite {} wanted in sc_load", sprite);
        return SIDX_NONE;
    }

    let bucket = sys_hash_key2(sprite, ml, cr, cg, cb, light) as usize;
    let mut sidx = *SYS_HASH.add(bucket);
    let mut step = 0i32;
    while sidx != -1 {
        let e = &mut *systemcache.add(sidx as usize);
        if e.sprite == sprite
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
            && e.dl as i32 == dl
        {
            if checkonly {
                return 1;
            }
            sc_hit += 1;
            sc_best(sidx);
            sc_maxstep += step;

            let nidx = e.hnext;
            let pidx = e.hprev;
            if pidx == -1 {
                *SYS_HASH.add(bucket) = nidx;
            } else {
                (*systemcache.add(pidx as usize)).hnext = nidx;
            }
            if nidx != -1 {
                (*systemcache.add(nidx as usize)).hprev = pidx;
            }
            let top = *SYS_HASH.add(bucket);
            if top != -1 {
                (*systemcache.add(top as usize)).hprev = sidx;
            }
            e.hprev = -1;
            e.hnext = top;
            *SYS_HASH.add(bucket) = sidx;
            return sidx;
        }
        sidx = e.hnext;
        step += 1;
    }

    if checkonly {
        return 0;
    }
    if !isprefetch {
        sc_miss += 1;
    }

    let sidx = sidx_last;
    let e = &mut *systemcache.add(sidx as usize);
    if e.sprite != SPRITE_NONE {
        let old_bucket = sys_hash_key(sidx) as usize;
        let nidx = e.hnext;
        let pidx = e.hprev;
        if pidx == -1 {
            *SYS_HASH.add(old_bucket) = nidx;
        } else {
            (*systemcache.add(pidx as usize)).hnext = nidx;
        }
        if nidx != -1 {
            (*systemcache.add(nidx as usize)).hprev = pidx;
        }
        e.sprite = SPRITE_NONE;
    }

    let iidx = ic_load(sprite);
    if iidx == IIDX_NONE {
        sc_last(sidx);
        return SIDX_NONE;
    }

    let img = &(*imagecache.add(iidx as usize)).image;
    let start = GetTickCount();
    if scale != 100 || ll != ml || rl != ml || ul != ml || dl != ml || grid != 0 || sink != 0 {
        sc_make_slow(
            e,
            img,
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
            e,
            img,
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
    sc_time += GetTickCount().wrapping_sub(start) as i32;
    sm_cnt += 1;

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

    let top = *SYS_HASH.add(bucket);
    if top != -1 {
        (*systemcache.add(top as usize)).hprev = sidx;
    }
    e.hprev = -1;
    e.hnext = top;
    *SYS_HASH.add(bucket) = sidx;

    e.tdx = ((e.xres as i32 + TILESIZEDX - 1) / TILESIZEDX) as u8;
    e.tdy = ((e.yres as i32 + TILESIZEDY - 1) / TILESIZEDY) as u8;
    e.lost = 1;
    hd_invalidate_sc(sidx);

    sc_best(sidx);
    sidx
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn pre_add(
    attick: i32,
    sprite: i32,
    sink: i8,
    freeze: u8,
    grid: u8,
    scale: u8,
    cr: i8,
    cg: i8,
    cb: i8,
    light: i8,
    sat: i8,
    c1: i32,
    c2: i32,
    c3: i32,
    shine: i32,
    ml: i8,
    ll: i8,
    rl: i8,
    ul: i8,
    dl: i8,
) {
    unsafe {
        if (PRE_IN + 1) % MAXPRE == PRE_OUT {
            return;
        }
        if sprite > MAXSPRITE || sprite < 0 {
            crate::log_note!("illegal sprite {} wanted in pre_add", sprite);
            return;
        }
        if sc_load(
            sprite,
            sink as i32,
            freeze as i32,
            grid as i32,
            scale as i32,
            cr as i32,
            cg as i32,
            cb as i32,
            light as i32,
            sat as i32,
            c1,
            c2,
            c3,
            shine,
            ml as i32,
            ll as i32,
            rl as i32,
            ul as i32,
            dl as i32,
            true,
            true,
        ) != 0
        {
            return;
        }

        let p = &mut (*(&raw mut PRE))[PRE_IN];
        p.attick = attick;
        p.sprite = sprite;
        p.sink = sink;
        p.freeze = freeze;
        p.grid = grid;
        p.scale = scale;
        p.cr = cr as u8;
        p.cg = cg as u8;
        p.cb = cb as u8;
        p.light = light as u8;
        p.sat = sat as u8;
        p.c1 = c1 as u16;
        p.c2 = c2 as u16;
        p.c3 = c3 as u16;
        p.shine = shine as u16;
        p.ml = ml;
        p.ll = ll;
        p.rl = rl;
        p.dl = dl;
        p.ul = ul;
        PRE_IN = (PRE_IN + 1) % MAXPRE;
    }
}

#[no_mangle]
pub extern "C" fn pre_do(curtick: i32) -> i32 {
    unsafe {
        let pre = &*(&raw const PRE);
        while pre[PRE_OUT].attick < curtick && PRE_IN != PRE_OUT {
            PRE_OUT = (PRE_OUT + 1) % MAXPRE;
        }
        if PRE_IN == PRE_OUT {
            return 0;
        }
        let p = pre[PRE_OUT];
        sc_load(
            p.sprite,
            p.sink as i32,
            p.freeze as i32,
            p.grid as i32,
            p.scale as i32,
            p.cr as i8 as i32,
            p.cg as i8 as i32,
            p.cb as i8 as i32,
            p.light as i8 as i32,
            p.sat as i8 as i32,
            p.c1 as i32,
            p.c2 as i32,
            p.c3 as i32,
            p.shine as i32,
            p.ml as i32,
            p.ll as i32,
            p.rl as i32,
            p.ul as i32,
            p.dl as i32,
            false,
            true,
        );
        PRE_OUT = (PRE_OUT + 1) % MAXPRE;
        if PRE_IN >= PRE_OUT {
            (PRE_IN - PRE_OUT) as i32
        } else {
            (MAXPRE + PRE_IN - PRE_OUT) as i32
        }
    }
}

#[no_mangle]
pub extern "C" fn dd_copysprite_fx(ddfx: *mut CDdfx, mut scrx: i32, mut scry: i32) -> i32 {
    if ddfx.is_null() {
        return 0;
    }
    unsafe {
        let fx = &*ddfx;
        let sidx = sc_load(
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
            return 0;
        }

        let sc = &*systemcache.add(sidx as usize);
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
                    clipsy,
                    scrx - sc.xoff as i32 + fx.clipex as i32,
                    clipey,
                );
            }
            if fx.clipsy != fx.clipey {
                dd_more_clip(
                    clipsx,
                    scry - sc.yoff as i32 + fx.clipsy as i32,
                    clipex,
                    scry - sc.yoff as i32 + fx.clipey as i32,
                );
            }
        }

        hd_draw_sprite(
            sidx,
            sc.sprite,
            sc.xres as i32,
            sc.yres as i32,
            sc.rgb,
            scrcolorkey,
            sc.apix,
            sc.acnt as i32,
            fx.grid as i32,
            fx.freeze as i32,
            sc.xoff as i32,
            sc.yoff as i32,
            scrx,
            scry,
            x_offset,
            y_offset,
            clipsx,
            clipsy,
            clipex,
            clipey,
            scr2rgb,
            rgbfx_freeze as *const *const u16,
        );

        if extra_clip {
            dd_pop_clip();
        }
        1
    }
}
