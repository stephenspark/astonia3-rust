//! HD Sprite pipeline: RGB565/APIX unpacking, assets/gfx_hd/ PNG LRU cache,
//! dynamic lighting/dye transfer, and real-time 2x edge-aware RGBA upscaler.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

pub const DDFX_LEFTGRID: i32 = 1;
pub const DDFX_RIGHTGRID: i32 = 2;
pub const DDFX_MAX_FREEZE: i32 = 32;

/// Must match `struct apix` in dd.c byte-for-byte (6 bytes).
#[repr(C)]
#[derive(Copy, Clone)]
pub struct HdApix {
    pub x: u8,
    pub y: u8,
    pub a: u8,
    pub rgb: u16,
}

const _: () = assert!(std::mem::size_of::<HdApix>() == 6);

#[inline]
pub fn rgb565_to_rgb8(c: u16) -> [u8; 3] {
    let r5 = ((c >> 11) & 0x1F) as u8;
    let g6 = ((c >> 5) & 0x3F) as u8;
    let b5 = (c & 0x1F) as u8;
    [(r5 << 3) | (r5 >> 2), (g6 << 2) | (g6 >> 4), (b5 << 3) | (b5 >> 2)]
}

#[inline]
pub fn irgb_to_rgb8(c: u16) -> [u8; 3] {
    // Astonia IRGB is 5-5-5: R=(c>>10)&31, G=(c>>5)&31, B=c&31
    let r5 = ((c >> 10) & 0x1F) as u8;
    let g5 = ((c >> 5) & 0x1F) as u8;
    let b5 = (c & 0x1F) as u8;
    [(r5 << 3) | (r5 >> 2), (g5 << 3) | (g5 >> 2), (b5 << 3) | (b5 >> 2)]
}

const HD_PNG_CACHE_SIZE: usize = 2048;

pub struct HdPngEntry {
    pub sprite_id: i32,
    pub status: i8, // 0=unused, 1=loaded, -1=not_found
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub last_use: u64,
}

impl Default for HdPngEntry {
    fn default() -> Self {
        Self { sprite_id: -1, status: 0, w: 0, h: 0, rgba: Vec::new(), last_use: 0 }
    }
}

type DecodedPng = (u32, u32, Vec<u8>);
type DecodeResult = (i32, Option<DecodedPng>);

pub struct PngDiskCache {
    entries: Vec<HdPngEntry>,
    index: HashMap<i32, usize>,
    available_ids: HashSet<i32>,
    pending: HashSet<i32>,
    req_tx: Option<Sender<i32>>,
    resp_rx: Option<Receiver<DecodeResult>>,
    tick: u64,
    checked_dir: bool,
    pub gfx_hd_exists: bool,
}

impl PngDiskCache {
    pub fn new() -> Self {
        let mut entries = Vec::with_capacity(HD_PNG_CACHE_SIZE);
        for _ in 0..HD_PNG_CACHE_SIZE {
            entries.push(HdPngEntry::default());
        }
        Self {
            entries,
            index: HashMap::with_capacity(HD_PNG_CACHE_SIZE),
            available_ids: HashSet::new(),
            pending: HashSet::new(),
            req_tx: None,
            resp_rx: None,
            tick: 1,
            checked_dir: false,
            gfx_hd_exists: false,
        }
    }

    fn ensure_initialized(&mut self) {
        if self.checked_dir {
            return;
        }
        self.checked_dir = true;
        let root = Path::new("assets/gfx_hd");
        self.gfx_hd_exists = root.is_dir();
        if !self.gfx_hd_exists {
            return;
        }
        // Pre-index available HD sprite IDs once so non-HD sprites skip filesystem stat() calls in O(1).
        if let Ok(buckets) = fs::read_dir(root) {
            for b in buckets.flatten() {
                if let Ok(files) = fs::read_dir(b.path()) {
                    for f in files.flatten() {
                        if let Some(stem) = f.path().file_stem().and_then(|s| s.to_str()) {
                            if let Ok(id) = stem.parse::<i32>() {
                                self.available_ids.insert(id);
                            }
                        }
                    }
                }
            }
        }
        let (req_tx, req_rx) = mpsc::channel::<i32>();
        let (resp_tx, resp_rx) = mpsc::channel::<DecodeResult>();
        if thread::Builder::new()
            .name("hd-png-decode".into())
            .spawn(move || {
                while let Ok(sprite_id) = req_rx.recv() {
                    let bucket = (sprite_id / 1000) * 1000;
                    let path = format!("assets/gfx_hd/{bucket:08}/{sprite_id:08}.png");
                    let decoded = load_rgba_png(&path);
                    if resp_tx.send((sprite_id, decoded)).is_err() {
                        break;
                    }
                }
            })
            .is_ok()
        {
            self.req_tx = Some(req_tx);
            self.resp_rx = Some(resp_rx);
        }
    }

    fn insert_decoded(&mut self, sprite_id: i32, decoded: Option<(u32, u32, Vec<u8>)>) -> usize {
        self.tick += 1;
        let slot = if let Some(&idx) = self.index.get(&sprite_id) {
            idx
        } else {
            let mut victim = 0usize;
            let mut oldest = u64::MAX;
            for (i, e) in self.entries.iter().enumerate() {
                if e.status == 0 {
                    victim = i;
                    break;
                }
                if e.last_use < oldest {
                    oldest = e.last_use;
                    victim = i;
                }
            }
            let old_id = self.entries[victim].sprite_id;
            if self.entries[victim].status != 0 {
                self.index.remove(&old_id);
            }
            self.index.insert(sprite_id, victim);
            victim
        };

        let e = &mut self.entries[slot];
        e.sprite_id = sprite_id;
        e.last_use = self.tick;
        e.rgba.clear();
        if let Some((w, h, rgba)) = decoded {
            e.w = w;
            e.h = h;
            e.rgba = rgba;
            e.status = 1;
        } else {
            e.status = -1;
        }
        slot
    }

    /// Non-blockingly drain any HD PNG sprites finished by the background decoder thread.
    /// Returns the list of newly loaded sprite IDs so GPU atlas slots can refresh cleanly.
    pub fn poll_decoded(&mut self) -> Vec<i32> {
        let mut drained = Vec::new();
        if let Some(rx) = self.resp_rx.as_ref() {
            while let Ok(item) = rx.try_recv() {
                drained.push(item);
            }
        }
        let mut ready_ids = Vec::new();
        for (sprite_id, decoded) in drained {
            self.pending.remove(&sprite_id);
            let ok = decoded.is_some();
            self.insert_decoded(sprite_id, decoded);
            if ok {
                ready_ids.push(sprite_id);
            }
        }
        ready_ids
    }

    /// O(1) non-blocking cache lookup. On an HD sprite cache miss, queues disk I/O + PNG decode
    /// on the background worker thread so the render thread never stalls.
    pub fn lookup(&mut self, sprite_id: i32) -> Option<(u32, u32, &[u8])> {
        self.ensure_initialized();
        if !self.gfx_hd_exists || sprite_id < 0 {
            return None;
        }
        if let Some(&idx) = self.index.get(&sprite_id) {
            self.tick += 1;
            self.entries[idx].last_use = self.tick;
            if self.entries[idx].status == 1 {
                let e = &self.entries[idx];
                return Some((e.w, e.h, &e.rgba));
            }
            return None;
        }
        if !self.available_ids.contains(&sprite_id) {
            return None;
        }
        if let Some(tx) = self.req_tx.as_ref() {
            if self.pending.insert(sprite_id) {
                let _ = tx.send(sprite_id);
            }
            return None;
        }
        // Fallback if worker thread could not spawn
        let bucket = (sprite_id / 1000) * 1000;
        let path = format!("assets/gfx_hd/{bucket:08}/{sprite_id:08}.png");
        let slot = self.insert_decoded(sprite_id, load_rgba_png(&path));
        if self.entries[slot].status == 1 {
            let e = &self.entries[slot];
            Some((e.w, e.h, &e.rgba))
        } else {
            None
        }
    }
}

fn load_rgba_png(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    let file = File::open(path).ok()?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let w = info.width;
    let h = info.height;
    let src = &buf[..info.buffer_size()];

    let rgba = match info.color_type {
        png::ColorType::Rgba => src.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for chunk in src.as_chunks::<3>().0 {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for chunk in src.as_chunks::<2>().0 {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for &g in src {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        _ => return None,
    };

    Some((w, h, rgba))
}

/// Unpack Astonia's 16-bit SYSTEMCACHE + APIX into 32-bit RGBA8888, then apply
/// custom `gfx_hd/` PNG override if present and enabled.
#[allow(clippy::too_many_arguments)]
pub unsafe fn build_sprite_rgba(
    cache: &mut PngDiskCache,
    hd_enabled: bool,
    sprite_id: i32,
    w: usize,
    h: usize,
    rgb565: *const u16,
    colorkey565: u16,
    apix_ptr: *const HdApix,
    acnt: i32,
    grid: i32,
    freeze: i32,
    xoff: i32,
    yoff: i32,
    rgbfx_freeze_lut: *const *const u16,
) -> (u32, u32, Vec<u8>) {
    let mut base = vec![0u8; w * h * 4];
    let src = std::slice::from_raw_parts(rgb565, w * h);

    for (idx, &c) in src.iter().enumerate() {
        if c != colorkey565 {
            let [r, g, b] = rgb565_to_rgb8(c);
            let o = idx * 4;
            base[o] = r;
            base[o + 1] = g;
            base[o + 2] = b;
            base[o + 3] = 255;
        }
    }

    if !apix_ptr.is_null() && acnt > 0 {
        let apix = std::slice::from_raw_parts(apix_ptr, acnt as usize);
        let freeze_table = if freeze > 0 && freeze < DDFX_MAX_FREEZE && !rgbfx_freeze_lut.is_null()
        {
            let p = *rgbfx_freeze_lut.add(freeze as usize);
            if p.is_null() {
                None
            } else {
                Some(p)
            }
        } else {
            None
        };

        for a in apix {
            let ax = a.x as usize;
            let ay = a.y as usize;
            if ax >= w || ay >= h {
                continue;
            }
            if grid == DDFX_LEFTGRID && ((xoff + ax as i32 + yoff + ay as i32) & 1) != 0 {
                continue;
            }
            if grid == DDFX_RIGHTGRID && ((xoff + ax as i32 + yoff + ay as i32 + 1) & 1) != 0 {
                continue;
            }
            let mut irgb = a.rgb;
            if let Some(ft) = freeze_table {
                irgb = *ft.add(irgb as usize);
            }
            let [r, g, b] = irgb_to_rgb8(irgb);
            let o = (ay * w + ax) * 4;
            base[o] = r;
            base[o + 1] = g;
            base[o + 2] = b;
            let a5 = a.a & 31;
            base[o + 3] = (a5 << 3) | (a5 >> 2);
        }
    }

    if hd_enabled {
        if let Some((hw, hh, hd_rgba)) = cache.lookup(sprite_id) {
            if hw > 0 && hh > 0 {
                let out = apply_replacement_hd_png(
                    hd_rgba,
                    hw as usize,
                    hh as usize,
                    grid,
                    freeze,
                    xoff,
                    yoff,
                );
                return (hw, hh, out);
            }
        }
    }

    (w as u32, h as u32, base)
}

/// Applies custom replacement PNG art from `gfx_hd/` preserving its own crisp
/// RGBA silhouette and painted colors while respecting invisibility grid and freeze tint.
pub fn apply_replacement_hd_png(
    hd_rgba: &[u8],
    hw: usize,
    hh: usize,
    grid: i32,
    freeze: i32,
    xoff: i32,
    yoff: i32,
) -> Vec<u8> {
    if grid == 0 && freeze <= 0 {
        return hd_rgba.to_vec();
    }
    let mut out = hd_rgba.to_vec();
    for y in 0..hh {
        for x in 0..hw {
            let i = (y * hw + x) * 4;
            if out[i + 3] == 0 {
                continue;
            }
            if grid == DDFX_LEFTGRID && ((xoff + x as i32 + yoff + y as i32) & 1) != 0 {
                out[i + 3] = 0;
                continue;
            }
            if grid == DDFX_RIGHTGRID && ((xoff + x as i32 + yoff + y as i32 + 1) & 1) != 0 {
                out[i + 3] = 0;
                continue;
            }
            if freeze > 0 {
                let t = (freeze as f32 / DDFX_MAX_FREEZE as f32).clamp(0.0, 0.75);
                out[i] = (out[i] as f32 * (1.0 - t * 0.48)).round().clamp(0.0, 255.0) as u8;
                out[i + 1] = (out[i + 1] as f32 * (1.0 - t * 0.16)).round().clamp(0.0, 255.0) as u8;
                out[i + 2] = (out[i + 2] as f32 * (1.0 + t * 0.35)).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "upscale_tests.rs"]
mod tests;
