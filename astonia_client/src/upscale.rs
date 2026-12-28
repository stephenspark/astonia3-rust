//! HD Sprite pipeline: RGB565/APIX unpacking, assets/gfx_hd/ PNG LRU cache,
//! dynamic lighting/dye transfer, and real-time 2x edge-aware RGBA upscaler.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

pub const DDFX_LEFTGRID: i32 = 1;
pub const DDFX_RIGHTGRID: i32 = 2;
pub const DDFX_MAX_FREEZE: i32 = 8;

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
type DecodeReq = (u64, i32);
type DecodeResult = (u64, i32, Option<DecodedPng>);

/// Whether `sprite_id` belongs to the world tile/wall/prop/item range tracked for `.pak` fallback QA.
/// Excludes `1..=9_999` (UI/cursor/spell FX) and `>= 59_000` (color-shifted aliases & 2D char frames).
#[inline]
pub fn is_tracked_world_sprite(sprite_id: i32) -> bool {
    (10_000..59_000).contains(&sprite_id)
}

pub struct PngDiskCache {
    entries: Vec<HdPngEntry>,
    index: HashMap<i32, usize>,
    available_ids: HashSet<i32>,
    pending: HashSet<i32>,
    req_tx: Option<Sender<DecodeReq>>,
    resp_rx: Option<Receiver<DecodeResult>>,
    tick: u64,
    reload_epoch: u64,
    checked_dir: bool,
    pub gfx_hd_exists: bool,
    frame_hd_hits: u32,
    frame_pending_hd: u32,
    frame_pak_fallbacks: BTreeSet<i32>,
    last_frame_hd_hits: u32,
    last_frame_pending_hd: u32,
    last_frame_pak_fallbacks: Vec<i32>,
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
            reload_epoch: 1,
            checked_dir: false,
            gfx_hd_exists: false,
            frame_hd_hits: 0,
            frame_pending_hd: 0,
            frame_pak_fallbacks: BTreeSet::new(),
            last_frame_hd_hits: 0,
            last_frame_pending_hd: 0,
            last_frame_pak_fallbacks: Vec::new(),
        }
    }

    fn scan_available_ids(root: &Path) -> (bool, HashSet<i32>) {
        let mut ids = HashSet::new();
        let exists = root.is_dir();
        if !exists {
            return (false, ids);
        }
        if let Ok(buckets) = fs::read_dir(root) {
            for b in buckets.flatten() {
                if let Ok(files) = fs::read_dir(b.path()) {
                    for f in files.flatten() {
                        if let Some(stem) = f.path().file_stem().and_then(|s| s.to_str())
                            && let Ok(id) = stem.parse::<i32>()
                        {
                            ids.insert(id);
                        }
                    }
                }
            }
        }
        (true, ids)
    }

    fn ensure_initialized(&mut self) {
        if self.checked_dir {
            return;
        }
        self.checked_dir = true;
        let (exists, ids) = Self::scan_available_ids(Path::new("assets/gfx_hd"));
        self.gfx_hd_exists = exists;
        self.available_ids = ids;
        if !self.gfx_hd_exists {
            return;
        }
        let (req_tx, req_rx) = mpsc::channel::<DecodeReq>();
        let (resp_tx, resp_rx) = mpsc::channel::<DecodeResult>();
        if thread::Builder::new()
            .name("hd-png-decode".into())
            .spawn(move || {
                while let Ok((epoch, sprite_id)) = req_rx.recv() {
                    let bucket = (sprite_id / 1000) * 1000;
                    let path = format!("assets/gfx_hd/{bucket:08}/{sprite_id:08}.png");
                    let decoded = load_rgba_png(&path);
                    if resp_tx.send((epoch, sprite_id, decoded)).is_err() {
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

    /// Clear cached decoded PNGs, invalidate any in-flight background decodes via epoch bump,
    /// and rescan `assets/gfx_hd/` on disk for live hot-reload.
    pub fn reload(&mut self) -> usize {
        self.reload_in_dir(Path::new("assets/gfx_hd"))
    }

    /// Testable hot-reload helper targeting a specific `gfx_hd` directory.
    pub fn reload_in_dir(&mut self, root: &Path) -> usize {
        self.reload_epoch = self.reload_epoch.wrapping_add(1);
        if let Some(rx) = self.resp_rx.as_ref() {
            while rx.try_recv().is_ok() {}
        }
        for e in &mut self.entries {
            *e = HdPngEntry::default();
        }
        self.index.clear();
        self.pending.clear();
        let (exists, ids) = Self::scan_available_ids(root);
        self.checked_dir = true;
        self.gfx_hd_exists = exists;
        self.available_ids = ids;
        if exists && self.req_tx.is_none() {
            let (req_tx, req_rx) = mpsc::channel::<DecodeReq>();
            let (resp_tx, resp_rx) = mpsc::channel::<DecodeResult>();
            let root_owned = root.to_path_buf();
            if thread::Builder::new()
                .name("hd-png-decode".into())
                .spawn(move || {
                    while let Ok((epoch, sprite_id)) = req_rx.recv() {
                        let bucket = (sprite_id / 1000) * 1000;
                        let path = root_owned
                            .join(format!("{bucket:08}"))
                            .join(format!("{sprite_id:08}.png"));
                        let decoded = load_rgba_png(&path.to_string_lossy());
                        if resp_tx.send((epoch, sprite_id, decoded)).is_err() {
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
        self.frame_hd_hits = 0;
        self.frame_pending_hd = 0;
        self.frame_pak_fallbacks.clear();
        self.last_frame_hd_hits = 0;
        self.last_frame_pending_hd = 0;
        self.last_frame_pak_fallbacks.clear();
        self.available_ids.len()
    }

    pub fn begin_world_pass(&mut self) {
        self.frame_hd_hits = 0;
        self.frame_pending_hd = 0;
        self.frame_pak_fallbacks.clear();
    }

    pub fn end_world_pass(&mut self) {
        self.last_frame_hd_hits = self.frame_hd_hits;
        self.last_frame_pending_hd = self.frame_pending_hd;
        self.last_frame_pak_fallbacks = self.frame_pak_fallbacks.iter().copied().collect();
    }

    /// Record whether a world-pass draw call rendered an HD PNG, is still waiting on async HD decode,
    /// or fell back to legacy `.pak` art.
    pub fn record_world_sprite(&mut self, sprite_id: i32, used_hd_png: bool, hd_enabled: bool) {
        if !is_tracked_world_sprite(sprite_id) {
            return;
        }
        if used_hd_png {
            self.frame_hd_hits = self.frame_hd_hits.saturating_add(1);
        } else if hd_enabled && self.available_ids.contains(&sprite_id) {
            self.frame_pending_hd = self.frame_pending_hd.saturating_add(1);
        } else {
            self.frame_pak_fallbacks.insert(sprite_id);
        }
    }

    /// Returns `(hd_hits, hd_pending, sorted_pak_fallback_ids)` from the most recently finished world frame.
    pub fn hd_stats_snapshot(&self) -> (u32, u32, Vec<i32>) {
        (self.last_frame_hd_hits, self.last_frame_pending_hd, self.last_frame_pak_fallbacks.clone())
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
        for (epoch, sprite_id, decoded) in drained {
            if epoch != self.reload_epoch {
                continue;
            }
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
                let _ = tx.send((self.reload_epoch, sprite_id));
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

pub(crate) fn load_rgba_png(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    let file = File::open(path).ok()?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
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

/// Per-sprite lighting and color-balance parameters from `CSystemCache`, used so
/// custom `gfx_hd/` replacement PNGs inherit tile darkness, 4-corner floor light,
/// night/underwater/infrared tints, and gamma identically to `.pak` sprites.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SpriteShade {
    pub ml: i8,
    pub ll: i8,
    pub rl: i8,
    pub ul: i8,
    pub dl: i8,
    pub cr: i8,
    pub cg: i8,
    pub cb: i8,
    pub clight: i8,
    pub sat: i8,
    pub gamma: i32,
}

impl Default for SpriteShade {
    fn default() -> Self {
        Self::neutral()
    }
}

impl SpriteShade {
    pub const fn neutral() -> Self {
        Self {
            ml: 15,
            ll: 15,
            rl: 15,
            ul: 15,
            dl: 15,
            cr: 0,
            cg: 0,
            cb: 0,
            clight: 0,
            sat: 0,
            gamma: 8,
        }
    }

    #[inline]
    pub const fn is_neutral(&self) -> bool {
        self.ml == 15
            && self.ll == 15
            && self.rl == 15
            && self.ul == 15
            && self.dl == 15
            && self.cr == 0
            && self.cg == 0
            && self.cb == 0
            && self.clight == 0
            && self.sat == 0
            && self.gamma == 8
    }
}

const HD_LIGHTMULTI: [i32; 16] = [0, 2, 4, 8, 16, 18, 20, 22, 24, 26, 27, 28, 29, 30, 31, 32];

#[inline]
pub(crate) fn hd_light_scale(light_idx: i8, gamma: i32) -> f32 {
    let g = gamma.clamp(4, 16) as f32 / 8.0;
    let idx = light_idx.clamp(0, 15) as usize;
    if idx == 0 {
        // DDFX_BRIGHT: boosted highlight brightness
        return 1.35 * g;
    }
    let lm = HD_LIGHTMULTI[idx] as f32;
    let le = idx as f32;
    ((lm + le) / (32.0 + le)) * g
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
    shade: SpriteShade,
) -> (u32, u32, Vec<u8>, bool) {
    // Fast path: check cached `gfx_hd/` PNG replacement BEFORE allocating/unpacking the
    // legacy RGB565 + APIX buffer.
    if hd_enabled
        && let Some((hw, hh, hd_rgba)) = cache.lookup(sprite_id)
        && hw > 0
        && hh > 0
    {
        let out = apply_replacement_hd_png(
            hd_rgba,
            hw as usize,
            hh as usize,
            grid,
            freeze,
            xoff,
            yoff,
            shade,
        );
        return (hw, hh, out, true);
    }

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
            if p.is_null() { None } else { Some(p) }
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

    (w as u32, h as u32, base, false)
}

/// Applies custom replacement PNG art from `gfx_hd/` preserving its own crisp
/// RGBA silhouette and painted colors while respecting tile lighting, 4-corner
/// shading, colorbalance tints (underwater/infrared/night), invisibility grid, and freeze.
#[allow(clippy::too_many_arguments)]
pub fn apply_replacement_hd_png(
    hd_rgba: &[u8],
    hw: usize,
    hh: usize,
    grid: i32,
    freeze: i32,
    xoff: i32,
    yoff: i32,
    shade: SpriteShade,
) -> Vec<u8> {
    if grid == 0 && freeze <= 0 && shade.is_neutral() {
        return hd_rgba.to_vec();
    }
    let need_cb =
        shade.cr != 0 || shade.cg != 0 || shade.cb != 0 || shade.clight != 0 || shade.sat != 0;
    let cr_f = (shade.cr as f32 * 0.75).trunc();
    let cg_f = ((shade.cg as f32 * 0.75).trunc() * 0.75).trunc();
    let cb_f = shade.cb as f32;
    let cl_f = shade.clight as f32;
    let sat_f = shade.sat as f32;

    let ml_s = hd_light_scale(shade.ml, shade.gamma);
    let has_corner_grad = shade.ll != shade.ml
        || shade.rl != shade.ml
        || shade.ul != shade.ml
        || shade.dl != shade.ml;
    let ll_s = hd_light_scale(shade.ll, shade.gamma);
    let rl_s = hd_light_scale(shade.rl, shade.gamma);
    let ul_s = hd_light_scale(shade.ul, shade.gamma);
    let dl_s = hd_light_scale(shade.dl, shade.gamma);
    let inv_w = 1.0 / (hw.saturating_sub(1).max(1) as f32);
    let inv_h = 1.0 / (hh.saturating_sub(1).max(1) as f32);

    let mut out = hd_rgba.to_vec();
    for y in 0..hh {
        let vy = y as f32 * inv_h;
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

            let mut r = out[i] as f32;
            let mut g = out[i + 1] as f32;
            let mut b = out[i + 2] as f32;

            if need_cb {
                if shade.clight != 0 {
                    r += cl_f;
                    g += cl_f;
                    b += cl_f;
                }
                if shade.sat != 0 {
                    let grey = (r + g + b) / 3.0;
                    r = (r * (20.0 - sat_f) + grey * sat_f) / 20.0;
                    g = (g * (20.0 - sat_f) + grey * sat_f) / 20.0;
                    b = (b * (20.0 - sat_f) + grey * sat_f) / 20.0;
                }
                r += cr_f - cg_f * 0.5 - cb_f * 0.5;
                g += cg_f - cr_f * 0.5 - cb_f * 0.5;
                b += cb_f - cr_f * 0.5 - cg_f * 0.5;
                r = r.max(0.0);
                g = g.max(0.0);
                b = b.max(0.0);
                if r > 255.0 {
                    let ex = (r - 255.0) * 0.5;
                    g += ex;
                    b += ex;
                    r = 255.0;
                }
                if g > 255.0 {
                    let ex = (g - 255.0) * 0.5;
                    r += ex;
                    b += ex;
                    g = 255.0;
                }
                if b > 255.0 {
                    let ex = (b - 255.0) * 0.5;
                    r += ex;
                    g += ex;
                    b = 255.0;
                }
                r = r.min(255.0);
                g = g.min(255.0);
                b = b.min(255.0);
            }

            let l_scale = if has_corner_grad {
                let vx = x as f32 * inv_w;
                let horiz = ll_s * (1.0 - vx) + rl_s * vx;
                let vert = ul_s * (1.0 - vy) + dl_s * vy;
                (horiz + vert + ml_s) / 3.0
            } else {
                ml_s
            };
            r *= l_scale;
            g *= l_scale;
            b *= l_scale;

            if freeze > 0 {
                let t = (freeze as f32 / DDFX_MAX_FREEZE as f32).clamp(0.0, 0.75);
                r *= 1.0 - t * 0.48;
                g *= 1.0 - t * 0.16;
                b *= 1.0 + t * 0.35;
            }

            out[i] = r.round().clamp(0.0, 255.0) as u8;
            out[i + 1] = g.round().clamp(0.0, 255.0) as u8;
            out[i + 2] = b.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

#[cfg(test)]
#[path = "upscale_tests.rs"]
mod tests;
