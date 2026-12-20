//! Runtime `.pak` & PNG sprite loader (`gfx_init`, `gfx_exit`, `gfx_load_image`).
//! Direct ABI-compatible replacement for `Astonia_3_Client/moac/gfx.c` using pure-Rust
//! `std::fs::File`, `flate2::Decompress`, and `png::Decoder`.

use std::ffi::{c_char, c_void, CString};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Mutex;

use flate2::{Decompress, FlushDecompress, Status};
use windows_sys::Win32::System::SystemInformation::GetTickCount;

const GFXPATH: &str = "../gfx/";
const MAXSPRITE: i32 = 250_000;
const MAX_PAKCACHE: usize = (MAXSPRITE as usize) / 1000; // 250
const MAX_OPEN_PAK: usize = 10;
const MAX_READ_PAK: usize = 20;
const MEM_IC: i32 = 5;

const DATATYPE_GFX_1: i32 = 1;
const DATATYPE_GFX_2: i32 = 2;
const DATATYPE_GFX_3: i32 = 3;

#[repr(C)]
pub struct CImage {
    pub xres: u16,
    pub yres: u16,
    pub xoff: i16,
    pub yoff: i16,
    pub rgb: *mut u16,
    pub a: *mut u8,
}

#[derive(Clone, Copy)]
struct PakDat {
    offset: u32,
    totsize: u32,
    dat_id: i32,
    dat_type: i32,
}

struct PakCacheEntry {
    use_time: u32,
    file: Option<File>,
    savetime: i32,
    dat: Vec<PakDat>,
    pal: Vec<u16>,
}

impl PakCacheEntry {
    const fn empty() -> Self {
        Self {
            use_time: 0,
            file: None,
            savetime: -1,
            dat: Vec::new(),
            pal: Vec::new(),
        }
    }
}

struct GfxState {
    cache: Vec<PakCacheEntry>,
    num_open: usize,
    num_read: usize,
}

impl GfxState {
    fn new() -> Self {
        let mut cache = Vec::with_capacity(MAX_PAKCACHE);
        for _ in 0..MAX_PAKCACHE {
            cache.push(PakCacheEntry::empty());
        }
        Self {
            cache,
            num_open: 0,
            num_read: 0,
        }
    }
}

#[no_mangle]
pub static mut gfx_force_png: i32 = 0;

#[no_mangle]
pub static mut gfx_force_dh: i32 = 0;

static GFX: Mutex<Option<GfxState>> = Mutex::new(None);

extern "C" {
    static dd_usealpha: i32;
    static rgbcolorkey: u16;

    fn xrealloc(ptr: *mut c_void, size: i32, id: i32) -> *mut c_void;
    fn xfree(ptr: *mut c_void);
}

#[inline]
fn irgb(r: u16, g: u16, b: u16) -> u16 {
    ((r & 0x1F) << 10) | ((g & 0x1F) << 5) | (b & 0x1F)
}

#[inline]
fn read_u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

#[inline]
fn read_i16_le(b: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([b[off], b[off + 1]])
}

#[inline]
fn read_u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
fn read_i32_le(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn log_note(msg: &str) {
    if let Ok(cs) = CString::new(msg) {
        crate::log_note!("{}", cs.to_string_lossy());
    }
}

fn log_fail(msg: &str) -> i32 {
    if let Ok(cs) = CString::new(msg) {
        crate::log_fail!("{}", cs.to_string_lossy())
    } else {
        -1
    }
}

fn pak_filename(sprite: i32) -> String {
    format!("{}{:08}.pak", GFXPATH, (sprite / 1000) * 1000)
}

fn zlib_uncompress(src: &[u8], dst_size: usize) -> Option<Vec<u8>> {
    let mut out = vec![0u8; dst_size];
    let mut dec = Decompress::new(true);
    match dec.decompress(src, &mut out, FlushDecompress::Finish) {
        Ok(Status::StreamEnd) | Ok(Status::Ok) => {
            if dec.total_out() as usize == dst_size {
                Some(out)
            } else {
                None
            }
        }
        _ => None,
    }
}

unsafe fn alloc_image_buffers(image: &mut CImage) -> (*mut u16, *mut u8, usize) {
    let pixels = (image.xres as usize) * (image.yres as usize);
    image.rgb = xrealloc(image.rgb as *mut c_void, (pixels * 2) as i32, MEM_IC) as *mut u16;
    image.a = xrealloc(image.a as *mut c_void, pixels as i32, MEM_IC) as *mut u8;
    (image.rgb, image.a, pixels)
}

unsafe fn finish_alpha(image: &mut CImage, has_alpha: bool) {
    if !has_alpha && !image.a.is_null() {
        xfree(image.a as *mut c_void);
        image.a = std::ptr::null_mut();
    }
}

unsafe fn load_gfx_1(image: &mut CImage, src: &[u8], usealpha: i32) -> i32 {
    let (rgb_ptr, a_ptr, pixels) = alloc_image_buffers(image);
    let colorkey = rgbcolorkey;
    let mut pos = 0usize;
    let mut rgb = 0u16;
    let mut has_alpha = false;

    for i in 0..pixels {
        if pos >= src.len() {
            return log_fail("srcsize seems to be not long enough [type 1]!");
        }
        let mut a = src[pos] as i32;
        pos += 1;
        if a != 0 {
            if pos + 3 > src.len() {
                return log_fail("srcsize seems to be not long enough [type 1]!");
            }
            let r = src[pos] as u16;
            let g = src[pos + 1] as u16;
            let b = src[pos + 2] as u16;
            pos += 3;
            rgb = irgb(r, g, b);
        }
        if a <= usealpha / 2 {
            a = 0;
        } else if a >= 31 - usealpha / 2 {
            a = 31;
        }
        if a == 0 {
            rgb = colorkey;
        }
        *rgb_ptr.add(i) = rgb;
        *a_ptr.add(i) = a as u8;
        if a != 0 && a != 31 {
            has_alpha = true;
        }
    }

    finish_alpha(image, has_alpha);
    0
}

unsafe fn load_gfx_2(image: &mut CImage, src: &[u8], pal: &[u16], usealpha: i32) -> i32 {
    let (rgb_ptr, a_ptr, pixels) = alloc_image_buffers(image);
    let colorkey = rgbcolorkey;
    let mut pos = 0usize;
    let mut rgb = 0u16;
    let mut has_alpha = false;

    for i in 0..pixels {
        if pos >= src.len() {
            return log_fail("srcsize seems to be not long enough [type 2]!");
        }
        let mut a = src[pos] as i32;
        pos += 1;
        if a != 0 {
            if pos >= src.len() {
                return log_fail("srcsize seems to be not long enough [type 2]!");
            }
            let p = src[pos] as usize;
            pos += 1;
            if p >= pal.len() {
                return log_fail(&format!(
                    "index({}) out of palette({}) [type 2]!",
                    p,
                    pal.len()
                ));
            }
            rgb = pal[p];
        }
        if a <= usealpha / 2 {
            a = 0;
        } else if a >= 31 - usealpha / 2 {
            a = 31;
        }
        if a == 0 {
            rgb = colorkey;
        }
        *rgb_ptr.add(i) = rgb;
        *a_ptr.add(i) = a as u8;
        if a != 0 && a != 31 {
            has_alpha = true;
        }
    }

    finish_alpha(image, has_alpha);
    0
}

unsafe fn load_gfx_3(image: &mut CImage, src: &[u8], pal: &[u16], usealpha: i32) -> i32 {
    let (rgb_ptr, a_ptr, pixels) = alloc_image_buffers(image);
    let colorkey = rgbcolorkey;
    let mut pos = 0usize;
    let mut rgb = 0u16;
    let mut has_alpha = false;

    let pal_cnt = pal.len();
    let amask: u8 = if pal_cnt <= 64 {
        128 | 64
    } else if pal_cnt <= 128 {
        128
    } else {
        0
    };

    if pal_cnt <= 128 {
        for i in 0..pixels {
            if pos >= src.len() {
                return log_fail("srcsize seems to be not long enough [type 3]!");
            }
            let byte = src[pos];
            pos += 1;
            let mut a: i32;
            if byte != 0 {
                let raw_a = byte & amask;
                a = if raw_a == amask {
                    31
                } else {
                    (raw_a >> 3) as i32
                };
                let p = (byte & !amask) as usize;
                if p >= pal_cnt {
                    return log_fail(&format!(
                        "index({}) out of palette({}) [type 3]!",
                        p, pal_cnt
                    ));
                }
                rgb = pal[p];
            } else {
                a = 0;
            }
            if a <= usealpha / 2 {
                a = 0;
            } else if a >= 31 - usealpha / 2 {
                a = 31;
            }
            if a == 0 {
                rgb = colorkey;
            }
            *rgb_ptr.add(i) = rgb;
            *a_ptr.add(i) = a as u8;
            if a != 0 && a != 31 {
                has_alpha = true;
            }
        }
    } else {
        for i in 0..pixels {
            if pos >= src.len() {
                return log_fail("srcsize seems to be not long enough [type 3]!");
            }
            *a_ptr.add(i) = src[pos];
            pos += 1;
        }
        for i in 0..pixels {
            let mut a = *a_ptr.add(i) as i32;
            if a != 0 {
                if pos >= src.len() {
                    return log_fail("srcsize seems to be not long enough [type 3]!");
                }
                let p = src[pos] as usize;
                pos += 1;
                if p >= pal_cnt {
                    return log_fail(&format!(
                        "index({}) out of palette({}) [type 3]!",
                        p, pal_cnt
                    ));
                }
                rgb = pal[p];
            }
            if a <= usealpha / 2 {
                a = 0;
            } else if a >= 31 - usealpha / 2 {
                a = 31;
            }
            if a == 0 {
                rgb = colorkey;
            }
            *rgb_ptr.add(i) = rgb;
            *a_ptr.add(i) = a as u8;
            if a != 0 && a != 31 {
                has_alpha = true;
            }
        }
    }

    if pos != src.len() {
        log_note("type 3 is confused");
    }

    finish_alpha(image, has_alpha);
    0
}

fn load_pak_locked(state: &mut GfxState, sprite: i32) -> Result<usize, String> {
    let pidx = (sprite / 1000) as usize;
    if pidx >= state.cache.len() {
        return Err(format!("gfx_load_pak: increase max_pak to {}/1000", sprite));
    }
    let now = unsafe { GetTickCount() };

    if state.cache[pidx].file.is_some() {
        state.cache[pidx].use_time = now;
        return Ok(pidx);
    }

    // Evict LRU open file handle if needed
    if state.num_open >= MAX_OPEN_PAK {
        if let Some((kill, _)) = state
            .cache
            .iter()
            .enumerate()
            .filter(|(_, e)| e.file.is_some())
            .min_by_key(|(_, e)| e.use_time)
        {
            state.cache[kill].file = None;
            state.num_open -= 1;
        }
    }

    // Evict LRU parsed pack data if needed
    if state.num_read >= MAX_READ_PAK {
        if let Some((kill, _)) = state
            .cache
            .iter()
            .enumerate()
            .filter(|(_, e)| e.file.is_none() && e.savetime != -1)
            .min_by_key(|(_, e)| e.use_time)
        {
            let e = &mut state.cache[kill];
            e.savetime = -1;
            e.dat.clear();
            e.pal.clear();
            state.num_read -= 1;
        }
    }

    let filename = pak_filename(sprite);
    let mut file = File::open(&filename).map_err(|_| format!("failed to open {}", filename))?;
    state.num_open += 1;

    if state.cache[pidx].savetime != -1 {
        state.cache[pidx].file = Some(file);
        state.cache[pidx].use_time = now;
        return Ok(pidx);
    }

    // Read header: savetime (i32) + dat_cnt (i32)
    let mut hdr = [0u8; 8];
    if file.read_exact(&mut hdr).is_err() {
        state.num_open -= 1;
        return Err(format!("failed to read header of {}", filename));
    }
    let savetime = read_i32_le(&hdr, 0);
    let dat_cnt = read_i32_le(&hdr, 4).max(0) as usize;
    if dat_cnt == 0 {
        state.num_open -= 1;
        return Err(format!("empty pak {}", filename));
    }

    // Read directory table (16 bytes per `struct pakdat`)
    let mut dir_bytes = vec![0u8; dat_cnt * 16];
    if file.read_exact(&mut dir_bytes).is_err() {
        state.num_open -= 1;
        return Err(format!("failed to read directory of {}", filename));
    }
    let mut dat = Vec::with_capacity(dat_cnt);
    for i in 0..dat_cnt {
        let base = i * 16;
        dat.push(PakDat {
            offset: read_u32_le(&dir_bytes, base),
            totsize: read_u32_le(&dir_bytes, base + 4),
            dat_id: read_i32_le(&dir_bytes, base + 8),
            dat_type: read_i32_le(&dir_bytes, base + 12),
        });
    }

    // Read palette located immediately after the last sprite entry
    let last = dat[dat_cnt - 1];
    let pal_off = (last.offset as u64) + (last.totsize as u64);
    if file.seek(SeekFrom::Start(pal_off)).is_err() {
        state.num_open -= 1;
        return Err(format!("failed to seek palette in {}", filename));
    }
    let mut pal_cnt_buf = [0u8; 4];
    if file.read_exact(&mut pal_cnt_buf).is_err() {
        state.num_open -= 1;
        return Err(format!("failed to read palette count in {}", filename));
    }
    let pal_cnt = (read_u32_le(&pal_cnt_buf, 0) & !0xFF00_0000) as usize;
    let mut pal_bytes = vec![0u8; pal_cnt * 2];
    if file.read_exact(&mut pal_bytes).is_err() {
        state.num_open -= 1;
        return Err(format!("failed to read palette in {}", filename));
    }
    let mut pal = Vec::with_capacity(pal_cnt);
    for i in 0..pal_cnt {
        pal.push(read_u16_le(&pal_bytes, i * 2));
    }

    let entry = &mut state.cache[pidx];
    entry.file = Some(file);
    entry.savetime = savetime;
    entry.dat = dat;
    entry.pal = pal;
    entry.use_time = now;
    state.num_read += 1;

    Ok(pidx)
}

unsafe fn load_image_png_fallback(image: &mut CImage, filename: &str, usealpha: i32) -> i32 {
    let Ok(file) = File::open(filename) else {
        return -1;
    };
    let decoder = png::Decoder::new(file);
    let Ok(mut reader) = decoder.read_info() else {
        return -1;
    };
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let Ok(info) = reader.next_frame(&mut buf) else {
        return -1;
    };
    let bytes = &buf[..info.buffer_size()];
    let w = info.width as u16;
    let h = info.height as u16;
    image.xres = w;
    image.yres = h;
    image.xoff = 0;
    image.yoff = 0;
    let (rgb_ptr, a_ptr, pixels) = alloc_image_buffers(image);
    let colorkey = rgbcolorkey;
    let mut has_alpha = false;

    let bpp = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        _ => return -1,
    };
    if bytes.len() < pixels * bpp {
        return -1;
    }

    for i in 0..pixels {
        let base = i * bpp;
        let r = (bytes[base] >> 3) as u16;
        let g = (bytes[base + 1] >> 3) as u16;
        let b = (bytes[base + 2] >> 3) as u16;
        let mut a = if bpp == 4 {
            (bytes[base + 3] >> 3) as i32
        } else {
            31
        };
        if a <= usealpha / 2 {
            a = 0;
        } else if a >= 31 - usealpha / 2 {
            a = 31;
        }
        let rgb = if a == 0 { colorkey } else { irgb(r, g, b) };
        *rgb_ptr.add(i) = rgb;
        *a_ptr.add(i) = a as u8;
        if a != 0 && a != 31 {
            has_alpha = true;
        }
    }

    finish_alpha(image, has_alpha);
    0
}

#[no_mangle]
pub extern "C" fn gfx_init() -> i32 {
    if let Ok(mut guard) = GFX.lock() {
        *guard = Some(GfxState::new());
    }
    0
}

#[no_mangle]
pub extern "C" fn gfx_exit() {
    if let Ok(mut guard) = GFX.lock() {
        *guard = None;
    }
}

#[no_mangle]
pub extern "C" fn gfx_load_pak(sprite: i32) -> i32 {
    let Ok(mut guard) = GFX.lock() else {
        return -1;
    };
    let Some(state) = guard.as_mut() else {
        return -1;
    };
    match load_pak_locked(state, sprite) {
        Ok(pidx) => pidx as i32,
        Err(e) => log_fail(&e),
    }
}

#[no_mangle]
pub extern "C" fn gfx_load_image_pak(image: *mut CImage, sprite: i32) -> i32 {
    if image.is_null() {
        return -1;
    }
    let (raw_bytes, dat_type, pal) = {
        let Ok(mut guard) = GFX.lock() else {
            return -1;
        };
        let Some(state) = guard.as_mut() else {
            return -1;
        };
        let pidx = match load_pak_locked(state, sprite) {
            Ok(p) => p,
            Err(e) => return log_fail(&e),
        };
        let entry = &mut state.cache[pidx];
        let Some(rec) = entry.dat.iter().find(|d| d.dat_id == sprite).copied() else {
            return log_fail(&format!("sprite {} isn't in pack {}", sprite, pidx));
        };
        let Some(file) = entry.file.as_mut() else {
            return -1;
        };
        if file.seek(SeekFrom::Start(rec.offset as u64)).is_err() {
            return log_fail(&format!("seek failed for sprite {}", sprite));
        }
        let mut dat = vec![0u8; rec.totsize as usize];
        if file.read_exact(&mut dat).is_err() {
            return log_fail(&format!("read failed for sprite {}", sprite));
        }
        (dat, rec.dat_type, entry.pal.clone())
    };

    if raw_bytes.len() < 8 {
        return log_fail(&format!("truncated sprite {} header", sprite));
    }
    let compsize = read_u32_le(&raw_bytes, 0) as usize;
    let realsize = read_u32_le(&raw_bytes, 4) as usize;
    if raw_bytes.len() < 8 + compsize + 8 {
        return log_fail(&format!("truncated sprite {} body", sprite));
    }

    let Some(uncompressed) = zlib_uncompress(&raw_bytes[8..8 + compsize], realsize) else {
        return log_fail(&format!("uncompressing sprite {} failed", sprite));
    };

    let meta = 8 + compsize;
    unsafe {
        let img = &mut *image;
        img.xres = read_u16_le(&raw_bytes, meta);
        img.yres = read_u16_le(&raw_bytes, meta + 2);
        img.xoff = read_i16_le(&raw_bytes, meta + 4);
        img.yoff = read_i16_le(&raw_bytes, meta + 6);

        let ua = dd_usealpha;
        let ret = match dat_type {
            DATATYPE_GFX_1 => load_gfx_1(img, &uncompressed, ua),
            DATATYPE_GFX_2 => load_gfx_2(img, &uncompressed, &pal, ua),
            DATATYPE_GFX_3 => load_gfx_3(img, &uncompressed, &pal, ua),
            _ => return log_fail(&format!("oops in gfx_load_image_pak({})", sprite)),
        };
        if ret != 0 {
            return log_fail(&format!("failed to convert {}", sprite));
        }
    }
    0
}

#[no_mangle]
pub extern "C" fn _gfx_load_image(image: *mut CImage, sprite: i32) -> i32 {
    if image.is_null() {
        return -1;
    }
    if !(0..=MAXSPRITE).contains(&sprite) {
        log_note(&format!("illegal sprite {} wanted", sprite));
        return -1;
    }

    let png_path = format!("{}{:08}/{:08}.png", GFXPATH, (sprite / 1000) * 1000, sprite);
    unsafe {
        if gfx_force_png != 0 {
            if load_image_png_fallback(&mut *image, &png_path, dd_usealpha) == 0 {
                return 0;
            }
            log_note(&format!("{} not found", png_path));
        }
    }

    if gfx_load_image_pak(image, sprite) == 0 {
        return 0;
    }

    unsafe {
        if load_image_png_fallback(&mut *image, &png_path, dd_usealpha) == 0 {
            return 0;
        }
    }

    log_note(&format!("missing sprite {}!", sprite));
    if gfx_load_image_pak(image, 2) == 0 {
        return 0;
    }
    log_note("update your .pak files (missing sprite image is missing)!!!");

    let fallback = format!("{}00000000/00000002.png", GFXPATH);
    unsafe {
        if load_image_png_fallback(&mut *image, &fallback, dd_usealpha) == 0 {
            return 0;
        }
        crate::log_paranoia!("can't even find the missing image as png file - i'll quit");
    }
}

#[no_mangle]
pub extern "C" fn gfx_load_image(image: *mut CImage, sprite: i32) -> i32 {
    _gfx_load_image(image, sprite)
}

#[no_mangle]
pub extern "C" fn gfx_main(_cmd: c_char, _nr: i32) -> i32 {
    log_note("offline gfx_main pak builder is deprecated; use pak_tool.exe");
    -1
}
