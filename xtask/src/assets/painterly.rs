//! Pure-Rust 2D Painterly Isometric HD Sprite Pipeline (`painterly_pipeline.py` port).
//!
//! Provides:
//! - Pure-Rust `.pak` sprite reader (`read_pak_sprite`) returning exact `(w, h, xoff, yoff, rgba)`
//! - Exact 3×3 seamless periodic `(u, v)` isometric ground slicer (`slice_ground_3x3`)
//! - Studio white-background flood-fill + interior-hole cutout + color decontamination (`extract_white_bg_rgba`)
//! - Premultiplied 4×4 supersampled RGBA downscaling aligned to legacy 4× `.pak` bounding boxes (`fit_rgba_to_pak_sprite`)
//! - Grid sheet cell splitter (`split_grid_cells`)

use std::collections::{HashMap, VecDeque};
use std::f32::consts::PI;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read};
use std::path::{Path, PathBuf};

use flate2::read::ZlibDecoder;

/// Floating-point sRGB RGBA image buffer (`height * width * 4`, top-to-bottom).
#[derive(Clone, Debug)]
pub struct ImageF32 {
    pub width: usize,
    pub height: usize,
    pub data: Vec<[f32; 4]>,
}

impl ImageF32 {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, data: vec![[0.0; 4]; width * height] }
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> [f32; 4] {
        self.data[y * self.width + x]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, px: [f32; 4]) {
        self.data[y * self.width + x] = px;
    }

    pub fn flip_x(&self) -> Self {
        let mut out = Self::new(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                out.set(self.width - 1 - x, y, self.get(x, y));
            }
        }
        out
    }

    pub fn crop(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> Self {
        let cw = x1.saturating_sub(x0);
        let ch = y1.saturating_sub(y0);
        let mut out = Self::new(cw, ch);
        for y in 0..ch {
            for x in 0..cw {
                out.set(x, y, self.get(x0 + x, y0 + y));
            }
        }
        out
    }

    pub fn sample_bilinear(&self, mut x: f32, mut y: f32, wrap: bool) -> [f32; 4] {
        let wf = self.width as f32;
        let hf = self.height as f32;
        let (x0, x1, y0, y1, fx, fy) = if wrap {
            x = x.rem_euclid(wf);
            y = y.rem_euclid(hf);
            let ix0 = (x.floor() as usize) % self.width;
            let iy0 = (y.floor() as usize) % self.height;
            (
                ix0,
                (ix0 + 1) % self.width,
                iy0,
                (iy0 + 1) % self.height,
                x - x.floor(),
                y - y.floor(),
            )
        } else {
            x = x.clamp(0.0, (wf - 1.0001).max(0.0));
            y = y.clamp(0.0, (hf - 1.0001).max(0.0));
            let ix0 = x.floor() as usize;
            let iy0 = y.floor() as usize;
            (
                ix0,
                (ix0 + 1).min(self.width - 1),
                iy0,
                (iy0 + 1).min(self.height - 1),
                x - x.floor(),
                y - y.floor(),
            )
        };
        let c00 = self.get(x0, y0);
        let c10 = self.get(x1, y0);
        let c01 = self.get(x0, y1);
        let c11 = self.get(x1, y1);
        let mut out = [0.0f32; 4];
        for k in 0..4 {
            let top = c00[k] * (1.0 - fx) + c10[k] * fx;
            let bot = c01[k] * (1.0 - fx) + c11[k] * fx;
            out[k] = top * (1.0 - fy) + bot * fy;
        }
        out
    }
}

pub struct PakSprite {
    pub width: usize,
    pub height: usize,
    pub rgba: ImageF32,
}

pub fn hd_sprite_path(root: &Path, spr_id: u32) -> PathBuf {
    let bucket = (spr_id / 1000) * 1000;
    root.join("assets").join("gfx_hd").join(format!("{bucket:08}")).join(format!("{spr_id:08}.png"))
}

pub fn load_png_rgba(path: &Path) -> Result<ImageF32, String> {
    let file = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader =
        decoder.read_info().map_err(|e| format!("png info {}: {e}", path.display()))?;
    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("png buffer size overflow {}", path.display()))?;
    let mut buf = vec![0u8; buf_size];
    let info =
        reader.next_frame(&mut buf).map_err(|e| format!("png frame {}: {e}", path.display()))?;
    let w = info.width as usize;
    let h = info.height as usize;
    let src = &buf[..info.buffer_size()];
    let mut img = ImageF32::new(w, h);
    match info.color_type {
        png::ColorType::Rgba => {
            for (dst, px) in img.data.iter_mut().zip(src.as_chunks::<4>().0) {
                *dst = [
                    px[0] as f32 / 255.0,
                    px[1] as f32 / 255.0,
                    px[2] as f32 / 255.0,
                    px[3] as f32 / 255.0,
                ];
            }
        }
        png::ColorType::Rgb => {
            for (dst, px) in img.data.iter_mut().zip(src.as_chunks::<3>().0) {
                *dst = [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0, 1.0];
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for (dst, px) in img.data.iter_mut().zip(src.as_chunks::<2>().0) {
                let g = px[0] as f32 / 255.0;
                *dst = [g, g, g, px[1] as f32 / 255.0];
            }
        }
        png::ColorType::Grayscale => {
            for (dst, &g) in img.data.iter_mut().zip(src.iter()) {
                let v = g as f32 / 255.0;
                *dst = [v, v, v, 1.0];
            }
        }
        other => return Err(format!("unsupported PNG color type {other:?} in {}", path.display())),
    }
    Ok(img)
}

pub fn encode_png_rgba(img: &ImageF32) -> Result<Vec<u8>, String> {
    let mut raw = Vec::with_capacity(img.width * img.height * 4);
    for px in &img.data {
        raw.push((px[0].clamp(0.0, 1.0) * 255.0).round() as u8);
        raw.push((px[1].clamp(0.0, 1.0) * 255.0).round() as u8);
        raw.push((px[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        raw.push((px[3].clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width as u32, img.height as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::High);
        let mut writer = enc.write_header().map_err(|e| format!("png header: {e}"))?;
        writer.write_image_data(&raw).map_err(|e| format!("png data: {e}"))?;
    }
    Ok(out)
}

/// Decode a PNG or JPEG image into a normalized sRGB `ImageF32` RGBA buffer.
pub fn load_image_rgba(path: &Path) -> Result<ImageF32, String> {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if matches!(ext.as_str(), "jpg" | "jpeg") {
        let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
        let mut decoder = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(bytes));
        let pixels =
            decoder.decode().map_err(|e| format!("jpeg decode {}: {e:?}", path.display()))?;
        let info = decoder.info().ok_or_else(|| format!("jpeg info missing {}", path.display()))?;
        let w = info.width as usize;
        let h = info.height as usize;
        let mut img = ImageF32::new(w, h);
        let comps = pixels.len() / (w * h).max(1);
        match comps {
            3 => {
                for (dst, px) in img.data.iter_mut().zip(pixels.as_chunks::<3>().0) {
                    *dst = [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0, 1.0];
                }
            }
            4 => {
                for (dst, px) in img.data.iter_mut().zip(pixels.as_chunks::<4>().0) {
                    *dst = [
                        px[0] as f32 / 255.0,
                        px[1] as f32 / 255.0,
                        px[2] as f32 / 255.0,
                        px[3] as f32 / 255.0,
                    ];
                }
            }
            1 => {
                for (dst, &g) in img.data.iter_mut().zip(pixels.iter()) {
                    let v = g as f32 / 255.0;
                    *dst = [v, v, v, 1.0];
                }
            }
            other => {
                return Err(format!(
                    "unsupported JPEG component count {other} in {}",
                    path.display()
                ));
            }
        }
        Ok(img)
    } else {
        load_png_rgba(path)
    }
}

pub fn save_png_rgba(path: &Path, img: &ImageF32) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let bytes = encode_png_rgba(img)?;
    let file = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut w = BufWriter::new(file);
    std::io::Write::write_all(&mut w, &bytes).map_err(|e| format!("write {}: {e}", path.display()))
}

/// Premultiplied 4×4 supersampled RGBA resize (zero background bleed).
pub fn resize_area_rgba(img: &ImageF32, out_w: usize, out_h: usize) -> ImageF32 {
    let mut pm = img.clone();
    for px in &mut pm.data {
        px[0] *= px[3];
        px[1] *= px[3];
        px[2] *= px[3];
    }
    let sx_scale = img.width as f32 / out_w as f32;
    let sy_scale = img.height as f32 / out_h as f32;
    let dx = sx_scale * 0.25;
    let dy = sy_scale * 0.25;

    let mut out = ImageF32::new(out_w, out_h);
    for oy in 0..out_h {
        let cy = (oy as f32 + 0.5) * sy_scale;
        for ox in 0..out_w {
            let cx = (ox as f32 + 0.5) * sx_scale;
            let mut acc = [0.0f32; 4];
            for iy in [-1.5f32, -0.5, 0.5, 1.5] {
                for ix in [-1.5f32, -0.5, 0.5, 1.5] {
                    let s = pm.sample_bilinear(cx + ix * dx, cy + iy * dy, false);
                    for k in 0..4 {
                        acc[k] += s[k];
                    }
                }
            }
            for v in &mut acc {
                *v /= 16.0;
            }
            let a = acc[3];
            let px = if a > 1e-4 {
                [
                    (acc[0] / a).clamp(0.0, 1.0),
                    (acc[1] / a).clamp(0.0, 1.0),
                    (acc[2] / a).clamp(0.0, 1.0),
                    a.clamp(0.0, 1.0),
                ]
            } else {
                [0.0, 0.0, 0.0, 0.0]
            };
            out.set(ox, oy, px);
        }
    }
    out
}

fn rgb555_to_f32(c: u16) -> [f32; 3] {
    [((c >> 10) & 0x1F) as f32 / 31.0, ((c >> 5) & 0x1F) as f32 / 31.0, (c & 0x1F) as f32 / 31.0]
}

fn read_u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_i32_le(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

/// Read an Astonia 3 legacy `.pak` sprite from `assets/gfx/<bucket>.pak`.
pub fn read_pak_sprite(root: &Path, spr_id: u32) -> Result<PakSprite, String> {
    let bucket = (spr_id / 1000) * 1000;
    let path = root.join("assets").join("gfx").join(format!("{bucket:08}.pak"));
    let data = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    if data.len() < 8 {
        return Err(format!("truncated pak {}", path.display()));
    }
    let dat_cnt = read_i32_le(&data, 4).max(0) as usize;
    let mut entry = None;
    let mut last_off = 0usize;
    let mut last_tot = 0usize;
    for i in 0..dat_cnt {
        let base = 8 + i * 16;
        let off = read_u32_le(&data, base) as usize;
        let tot = read_u32_le(&data, base + 4) as usize;
        let did = read_i32_le(&data, base + 8);
        let dtype = read_i32_le(&data, base + 12);
        if did == spr_id as i32 {
            entry = Some((off, tot, dtype));
        }
        last_off = off;
        last_tot = tot;
    }
    let Some((off, tot, dtype)) = entry else {
        return Err(format!("sprite {spr_id} not found in {}", path.display()));
    };

    let pal_off = last_off + last_tot;
    let pal_cnt = (read_u32_le(&data, pal_off) & 0x00FF_FFFF) as usize;
    let mut pal = Vec::with_capacity(pal_cnt);
    for i in 0..pal_cnt {
        pal.push(read_u16_le(&data, pal_off + 4 + i * 2));
    }

    let rec = &data[off..off + tot];
    let compsize = read_u32_le(rec, 0) as usize;
    let mut dec = ZlibDecoder::new(&rec[8..8 + compsize]);
    let mut uncomp = Vec::new();
    dec.read_to_end(&mut uncomp).map_err(|e| format!("zlib sprite {spr_id}: {e}"))?;

    let meta = 8 + compsize;
    let xres = read_u16_le(rec, meta) as usize;
    let yres = read_u16_le(rec, meta + 2) as usize;
    let pixels = xres * yres;
    let mut rgba = ImageF32::new(xres, yres);

    let mut pos = 0usize;
    match dtype {
        1 => {
            for px in rgba.data.iter_mut().take(pixels) {
                let a = uncomp[pos];
                pos += 1;
                if a != 0 {
                    let r = uncomp[pos];
                    let g = uncomp[pos + 1];
                    let b = uncomp[pos + 2];
                    pos += 3;
                    *px = [r as f32 / 31.0, g as f32 / 31.0, b as f32 / 31.0, a as f32 / 31.0];
                }
            }
        }
        2 => {
            for px in rgba.data.iter_mut().take(pixels) {
                let a = uncomp[pos];
                pos += 1;
                if a != 0 {
                    let p = uncomp[pos] as usize;
                    pos += 1;
                    let [r, g, b] = rgb555_to_f32(pal[p]);
                    *px = [r, g, b, a as f32 / 31.0];
                }
            }
        }
        3 => {
            if pal_cnt <= 128 {
                let amask: u8 = if pal_cnt <= 64 { 128 | 64 } else { 128 };
                for px in rgba.data.iter_mut().take(pixels) {
                    let byte = uncomp[pos];
                    pos += 1;
                    if byte != 0 {
                        let raw_a = byte & amask;
                        let a = if raw_a == amask { 31 } else { raw_a >> 3 };
                        let p = (byte & !amask) as usize;
                        let [r, g, b] = rgb555_to_f32(pal[p]);
                        *px = [r, g, b, a as f32 / 31.0];
                    }
                }
            } else {
                let alphas = &uncomp[pos..pos + pixels];
                pos += pixels;
                for (i, px) in rgba.data.iter_mut().take(pixels).enumerate() {
                    let a = alphas[i];
                    if a != 0 {
                        let p = uncomp[pos] as usize;
                        pos += 1;
                        let [r, g, b] = rgb555_to_f32(pal[p]);
                        *px = [r, g, b, a as f32 / 31.0];
                    }
                }
            }
        }
        _ => return Err(format!("unsupported pak dtype {dtype} for sprite {spr_id}")),
    }
    Ok(PakSprite { width: xres, height: yres, rgba })
}

fn upscale_pak_alpha(pak: &ImageF32, scale: usize) -> (usize, usize, Vec<f32>) {
    let out_w = pak.width * scale;
    let out_h = pak.height * scale;
    let mut mask = vec![0.0f32; out_w * out_h];
    for y in 0..out_h {
        let sy = (y as f32 + 0.5) / scale as f32 - 0.5;
        for x in 0..out_w {
            let sx = (x as f32 + 0.5) / scale as f32 - 0.5;
            let a = pak.sample_bilinear(sx, sy, false)[3];
            mask[y * out_w + x] = ((a - 0.22) / 0.36).clamp(0.0, 1.0);
        }
    }
    (out_w, out_h, mask)
}

/// Slice a square painterly ground texture into a seamless 3×3 isometric metatile set.
pub fn slice_ground_3x3(
    root: &Path,
    src_path: &Path,
    sprite_ids: &[u32],
    source_axis_aligned: bool,
) -> Result<usize, String> {
    let src = load_image_rgba(src_path)?;
    let (sw, sh) = (src.width as f32, src.height as f32);
    let n = 512usize;
    let slope = 0.74f32;
    let span = 470.0f32;
    let margin = 0.16f32;
    let contrast = 1.12f32;

    let sample_uv_raw = |u: f32, v: f32| -> [f32; 4] {
        if source_axis_aligned {
            let sx = sw * 0.5 + (u - 0.5) * (sw * (1.0 - margin * 1.15));
            let sy = sh * 0.5 + (v - 0.5) * (sh * (1.0 - margin * 1.15));
            src.sample_bilinear(sx, sy, false)
        } else {
            let du = u - 0.5;
            let dv = v - 0.5;
            let sx = sw * 0.5 + (du - dv) * span;
            let sy = sh * 0.5 + (du + dv) * (span * slope);
            src.sample_bilinear(sx, sy, false)
        }
    };

    let blend_w = |t: f32| -> f32 {
        if t > 1.0 - margin {
            let frac = ((t - (1.0 - margin)) / margin).clamp(0.0, 1.0);
            0.5 * (1.0 + (PI * frac).cos())
        } else {
            1.0
        }
    };

    let mut uv_tex = ImageF32::new(n, n);
    let mut sum_rgb = 0.0f64;
    for y in 0..n {
        let v = y as f32 / n as f32;
        let wv = blend_w(v);
        for x in 0..n {
            let u = x as f32 / n as f32;
            let wu = blend_w(u);
            let c00 = sample_uv_raw(u, v);
            let c10 = sample_uv_raw(u - 1.0, v);
            let c01 = sample_uv_raw(u, v - 1.0);
            let c11 = sample_uv_raw(u - 1.0, v - 1.0);
            let mut px = [0.0f32; 4];
            for k in 0..3 {
                let top = c00[k] * wu + c10[k] * (1.0 - wu);
                let bot = c01[k] * wu + c11[k] * (1.0 - wu);
                px[k] = top * wv + bot * (1.0 - wv);
                sum_rgb += px[k] as f64;
            }
            px[3] = 1.0;
            uv_tex.set(x, y, px);
        }
    }
    let mean_l = (sum_rgb / (n * n * 3) as f64) as f32;
    for px in &mut uv_tex.data {
        for c in px.iter_mut().take(3) {
            *c = ((*c - mean_l) * contrast + mean_l).clamp(0.0, 1.0);
        }
    }

    let mut written = 0usize;
    for (idx, &spr_id) in sprite_ids.iter().enumerate() {
        let Ok(pak) = read_pak_sprite(root, spr_id) else {
            eprintln!("  WARN: sprite {spr_id} missing from .pak, skipping");
            continue;
        };
        let (tw, th, mask) = upscale_pak_alpha(&pak.rgba, 4);
        let gx = (idx % 3) as f32;
        let gy = ((idx / 3) % 3) as f32;
        let extra_off = (idx / 9) as f32 * 0.5;
        let cx = (gx - gy) * 80.0;
        let cy = (gx + gy) * 40.0;

        let mut tile = ImageF32::new(tw, th);
        for y in 0..th {
            let py = y as f32 - th as f32 * 0.5 + 0.5;
            for x in 0..tw {
                let px_f = x as f32 - tw as f32 * 0.5 + 0.5;
                let mut acc = [0.0f32; 4];
                for oy in [-0.25f32, 0.25] {
                    for ox in [-0.25f32, 0.25] {
                        let sx = cx + px_f + ox;
                        let sy = cy + py + oy;
                        let u_s = (sx / 480.0 + sy / 240.0 + extra_off) * n as f32;
                        let v_s = (sy / 240.0 - sx / 480.0 + extra_off) * n as f32;
                        let s = uv_tex.sample_bilinear(u_s, v_s, true);
                        for k in 0..4 {
                            acc[k] += s[k];
                        }
                    }
                }
                for c in &mut acc {
                    *c *= 0.25;
                }
                tile.set(x, y, acc);
            }
        }

        // Mild unsharp mask + apply exact 4x interlocking alpha mask
        let mut sharp = ImageF32::new(tw, th);
        for y in 0..th {
            let ym = (y + th - 1) % th;
            let yp = (y + 1) % th;
            for x in 0..tw {
                let xm = (x + tw - 1) % tw;
                let xp = (x + 1) % tw;
                let c = tile.get(x, y);
                let a = mask[y * tw + x];
                if a <= 1e-4 {
                    sharp.set(x, y, [0.0, 0.0, 0.0, 0.0]);
                } else {
                    let n1 = tile.get(x, ym);
                    let n2 = tile.get(x, yp);
                    let n3 = tile.get(xm, y);
                    let n4 = tile.get(xp, y);
                    let mut out = [0.0, 0.0, 0.0, a];
                    for k in 0..3 {
                        let blur = (n1[k] + n2[k] + n3[k] + n4[k] + c[k] * 2.0) / 6.0;
                        out[k] = (c[k] + (c[k] - blur) * 0.40).clamp(0.0, 1.0);
                    }
                    sharp.set(x, y, out);
                }
            }
        }
        save_png_rgba(&hd_sprite_path(root, spr_id), &sharp)?;
        written += 1;
    }
    Ok(written)
}

/// Extract clean RGBA from a white studio background with border flood-fill, interior
/// hole cutout, and halo color decontamination.
pub fn extract_white_bg_rgba(src: &ImageF32, remove_holes: bool) -> ImageF32 {
    let (sw, sh) = (src.width, src.height);
    let len = sw * sh;
    let mut is_white = vec![false; len];
    let mut luma = vec![0.0f32; len];
    let mut sat = vec![0.0f32; len];
    let mut cmin_arr = vec![0.0f32; len];

    for (i, px) in src.data.iter().enumerate() {
        let cmax = px[0].max(px[1]).max(px[2]);
        let cmin = px[0].min(px[1]).min(px[2]);
        let s = cmax - cmin;
        cmin_arr[i] = cmin;
        sat[i] = s;
        luma[i] = 0.299 * px[0] + 0.587 * px[1] + 0.114 * px[2];
        is_white[i] = cmin > 0.89 && s < 0.075;
    }

    let mut bg = vec![false; len];
    let mut q = VecDeque::new();
    for x in 0..sw {
        for y in [0, sh.saturating_sub(1)] {
            let idx = y * sw + x;
            if is_white[idx] && !bg[idx] {
                bg[idx] = true;
                q.push_back((x, y));
            }
        }
    }
    for y in 0..sh {
        for x in [0, sw.saturating_sub(1)] {
            let idx = y * sw + x;
            if is_white[idx] && !bg[idx] {
                bg[idx] = true;
                q.push_back((x, y));
            }
        }
    }
    while let Some((cx, cy)) = q.pop_front() {
        for (nx, ny) in
            [(cx.wrapping_sub(1), cy), (cx + 1, cy), (cx, cy.wrapping_sub(1)), (cx, cy + 1)]
        {
            if nx < sw && ny < sh {
                let nidx = ny * sw + nx;
                if !bg[nidx] && is_white[nidx] {
                    bg[nidx] = true;
                    q.push_back((nx, ny));
                }
            }
        }
    }

    if remove_holes {
        let mut visited = vec![false; len];
        for y0 in 0..sh {
            for x0 in 0..sw {
                let idx0 = y0 * sw + x0;
                if bg[idx0] || visited[idx0] || !(cmin_arr[idx0] > 0.93 && sat[idx0] < 0.055) {
                    continue;
                }
                let mut comp = Vec::new();
                let mut cq = VecDeque::new();
                visited[idx0] = true;
                cq.push_back((x0, y0));
                let mut sum_l = 0.0f32;
                while let Some((cx, cy)) = cq.pop_front() {
                    let cidx = cy * sw + cx;
                    comp.push(cidx);
                    sum_l += luma[cidx];
                    for (nx, ny) in [
                        (cx.wrapping_sub(1), cy),
                        (cx + 1, cy),
                        (cx, cy.wrapping_sub(1)),
                        (cx, cy + 1),
                    ] {
                        if nx < sw && ny < sh {
                            let nidx = ny * sw + nx;
                            if !bg[nidx]
                                && !visited[nidx]
                                && cmin_arr[nidx] > 0.93
                                && sat[nidx] < 0.055
                            {
                                visited[nidx] = true;
                                cq.push_back((nx, ny));
                            }
                        }
                    }
                }
                if comp.len() >= 18 && (sum_l / comp.len() as f32) >= 0.96 {
                    for cidx in comp {
                        bg[cidx] = true;
                    }
                }
            }
        }
    }

    let dilate = |src_mask: &[bool]| -> Vec<bool> {
        let mut out = src_mask.to_vec();
        for y in 0..sh {
            for x in 0..sw {
                let i = y * sw + x;
                if src_mask[i] {
                    if x > 0 {
                        out[i - 1] = true;
                    }
                    if x + 1 < sw {
                        out[i + 1] = true;
                    }
                    if y > 0 {
                        out[i - sw] = true;
                    }
                    if y + 1 < sh {
                        out[i + sw] = true;
                    }
                }
            }
        }
        out
    };
    let bg_d1 = dilate(&bg);
    let bg_d2 = dilate(&bg_d1);

    let mut out = ImageF32::new(sw, sh);
    for i in 0..len {
        if bg[i] {
            continue;
        }
        let edge_ring = bg_d2[i] && !bg[i];
        let mut a = 1.0f32;
        if edge_ring && luma[i] > 0.42 && sat[i] < 0.15 {
            a = a.min(((0.97 - luma[i]) / 0.55).clamp(0.0, 1.0));
        }
        if a <= 0.02 {
            continue;
        }
        let mut rgb = [src.data[i][0], src.data[i][1], src.data[i][2]];
        if a < 0.995 {
            let denom = a.max(0.08);
            for c in &mut rgb {
                *c = ((*c - (1.0 - a)) / denom).clamp(0.0, 1.0);
            }
        }
        if bg_d1[i] && luma[i] > 0.45 {
            for c in &mut rgb {
                *c *= 0.72;
            }
        }
        out.data[i] = [rgb[0], rgb[1], rgb[2], a];
    }
    out
}

/// Fit an extracted RGBA subject cleanly onto sprite `spr_id`'s legacy 4× canvas
/// (capped to `max_dim` = 512) anchored bottom-center to the legacy opaque bbox.
pub fn fit_rgba_to_pak_sprite(
    root: &Path,
    rgba: &ImageF32,
    spr_id: u32,
    flip_x: bool,
    stretch: bool,
) -> Result<ImageF32, String> {
    let pak = read_pak_sprite(root, spr_id)?;
    let max_dim = 512.0f32;
    let eff_scale =
        4.0f32.min(max_dim / pak.width.max(1) as f32).min(max_dim / pak.height.max(1) as f32);
    let out_w = ((pak.width as f32 * eff_scale).round() as usize).max(4);
    let out_h = ((pak.height as f32 * eff_scale).round() as usize).max(4);

    let (mut min_px, mut max_px, mut min_py, mut max_py) = (pak.width, 0usize, pak.height, 0usize);
    for y in 0..pak.height {
        for x in 0..pak.width {
            if pak.rgba.get(x, y)[3] > 0.05 {
                min_px = min_px.min(x);
                max_px = max_px.max(x);
                min_py = min_py.min(y);
                max_py = max_py.max(y);
            }
        }
    }
    let (hx0, hx1, hy0, hy1) = if min_px <= max_px && min_py <= max_py {
        (
            (min_px as f32 * eff_scale).round() as usize,
            (((max_px + 1) as f32 * eff_scale).round() as usize).saturating_sub(1),
            (min_py as f32 * eff_scale).round() as usize,
            (((max_py + 1) as f32 * eff_scale).round() as usize).saturating_sub(1),
        )
    } else {
        (0, out_w - 1, 0, out_h - 1)
    };

    let work = if flip_x { rgba.flip_x() } else { rgba.clone() };
    let (mut sx0, mut sx1, mut sy0, mut sy1) = (work.width, 0usize, work.height, 0usize);
    for y in 0..work.height {
        for x in 0..work.width {
            if work.get(x, y)[3] > 0.12 {
                sx0 = sx0.min(x);
                sx1 = sx1.max(x);
                sy0 = sy0.min(y);
                sy1 = sy1.max(y);
            }
        }
    }
    if sx0 > sx1 || sy0 > sy1 {
        return Err(format!("extracted RGBA for sprite {spr_id} is empty"));
    }
    let cropped = work.crop(
        sx0.saturating_sub(1),
        sy0.saturating_sub(1),
        (sx1 + 2).min(work.width),
        (sy1 + 2).min(work.height),
    );
    let tw = (hx1 + 1).saturating_sub(hx0).max(1);
    let th = (hy1 + 1).saturating_sub(hy0).max(1);
    let (nw, nh) = if stretch {
        (tw, th)
    } else {
        let s = (tw as f32 / cropped.width as f32).min(th as f32 / cropped.height as f32);
        (
            ((cropped.width as f32 * s).round() as usize).max(1),
            ((cropped.height as f32 * s).round() as usize).max(1),
        )
    };
    let resized = resize_area_rgba(&cropped, nw, nh);
    let mut canvas = ImageF32::new(out_w, out_h);
    let px0 = (((hx0 + hx1 + 1) as f32 * 0.5 - nw as f32 * 0.5).round() as isize)
        .clamp(0, out_w.saturating_sub(nw) as isize) as usize;
    let py0 =
        ((hy1 + 1) as isize - nh as isize).clamp(0, out_h.saturating_sub(nh) as isize) as usize;
    for y in 0..nh {
        for x in 0..nw {
            canvas.set(px0 + x, py0 + y, resized.get(x, y));
        }
    }
    save_png_rgba(&hd_sprite_path(root, spr_id), &canvas)?;
    Ok(canvas)
}

/// Measure the mean RGB of the `top`, `left`, and `right` prism faces of a `.pak` wall sprite.
fn measure_pak_wall_faces(pak: &PakSprite) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let wf = pak.width as f32;
    let cx = wf * 0.5;
    let ry = wf * 0.25;
    let mut sum = [[0.0_f32; 3]; 3];
    let mut cnt = [0.0_f32; 3];
    for y in 0..pak.height {
        for x in 0..pak.width {
            let p = pak.rgba.get(x, y);
            if p[3] < 0.5 {
                continue;
            }
            let dx = (x as f32 + 0.5 - cx).abs();
            let y_ridge = 2.0 * ry - (dx / cx) * ry;
            let face = if (y as f32 + 0.5) < y_ridge {
                0
            } else if (x as f32 + 0.5) < cx {
                1
            } else {
                2
            };
            for k in 0..3 {
                sum[face][k] += p[k];
            }
            cnt[face] += 1.0;
        }
    }
    let avg = |i: usize, fallback: [f32; 3]| -> [f32; 3] {
        if cnt[i] > 4.0 {
            [sum[i][0] / cnt[i], sum[i][1] / cnt[i], sum[i][2] / cnt[i]]
        } else {
            fallback
        }
    };
    let top = avg(0, [0.65, 0.58, 0.48]);
    let left = avg(1, [top[0] * 0.62, top[1] * 0.62, top[2] * 0.62]);
    let right = avg(2, [left[0] * 0.65, left[1] * 0.65, left[2] * 0.65]);
    (top, left, right)
}

/// Project a flat seamless orthographic masonry texture onto exact 2:1 isometric wall prism
/// sprites (full-height `40x81`/`40x80` walls and `40x32`/`40x31` cutaway stubs).
///
/// Every face follows the exact `ry / rx = 0.5` (`26.565 deg`) Astonia tile slope so adjacent
/// blocks form razor-straight continuous walls, while automatically matching the `.pak` wall
/// family's 3-plane sculptural lighting (`top` sunlit cap, warm lit `left` face, cool shaded
/// `right` face) so walls respond richly to Astonia's torchlight and ambient lightmap.
pub fn slice_wall_prism(
    root: &Path,
    src_path: &Path,
    sprite_ids: &[u32],
    tint: [f32; 3],
) -> Result<usize, String> {
    let raw = load_image_rgba(src_path)?;
    // Apply a gentle toroidal edge crossfade so AI-generated textures wrap with zero 1px seam.
    let tex = make_toroidal_seamless(&raw, 0.12);
    let tw = tex.width as f32;
    let th = tex.height as f32;

    // Measure flat source texture mean RGB so we can accurately target each face's lighting.
    let mut tex_mean = [0.0_f32; 3];
    let tex_n = (tex.width * tex.height).max(1) as f32;
    for p in &tex.data {
        tex_mean[0] += p[0];
        tex_mean[1] += p[1];
        tex_mean[2] += p[2];
    }
    for c in &mut tex_mean {
        *c = (*c / tex_n).max(0.08);
    }

    // Load all .pak sprites in this family and compute a unified family lighting profile
    // (preferring full-height wall sprites when present so cutaway stubs match their wall seamlessly).
    let mut paks = Vec::with_capacity(sprite_ids.len());
    for &spr_id in sprite_ids {
        paks.push((spr_id, read_pak_sprite(root, spr_id)?));
    }
    let has_tall = paks.iter().any(|(_, p)| p.height >= 50);
    let mut fam_top = [0.0_f32; 3];
    let mut fam_left = [0.0_f32; 3];
    let mut fam_right = [0.0_f32; 3];
    let mut fam_n = 0.0_f32;
    for (_, pak) in &paks {
        if has_tall && pak.height < 50 {
            continue;
        }
        let (t, l, r) = measure_pak_wall_faces(pak);
        for k in 0..3 {
            fam_top[k] += t[k];
            fam_left[k] += l[k];
            fam_right[k] += r[k];
        }
        fam_n += 1.0;
    }
    let fam_n = fam_n.max(1.0);
    for k in 0..3 {
        fam_top[k] /= fam_n;
        fam_left[k] /= fam_n;
        fam_right[k] /= fam_n;
    }

    // Enforce clean sculptural 3-plane separation (avoid flat walls even if a stub had low contrast)
    // and compute per-channel scale factors preserving 35% of the painterly texture's own hue.
    let face_gain = |target: [f32; 3], floor_lum: f32| -> [f32; 3] {
        let t_lum = (0.299 * target[0] + 0.587 * target[1] + 0.114 * target[2]).max(floor_lum);
        let s_lum = (0.299 * tex_mean[0] + 0.587 * tex_mean[1] + 0.114 * tex_mean[2]).max(0.08);
        let lum_scale = (t_lum / s_lum).clamp(0.45, 2.45);
        let mut g = [0.0_f32; 3];
        for k in 0..3 {
            let exact = (target[k] / tex_mean[k]).clamp(0.35, 2.65);
            // Blend 65% target biome hue + 35% natural painted texture hue
            g[k] = (0.65 * exact + 0.35 * lum_scale) * tint[k];
        }
        g
    };

    // Lift side walls slightly above raw .pak average (~1.12x) so mortar detail stays rich under
    // Astonia's night/interior lightmap while preserving strong top > left > right 3D contrast.
    let top_target = [
        (fam_top[0] * 1.04).clamp(0.28, 0.92),
        (fam_top[1] * 1.04).clamp(0.28, 0.92),
        (fam_top[2] * 1.04).clamp(0.28, 0.92),
    ];
    let left_target = [
        (fam_left[0] * 1.15).clamp(0.20, 0.80),
        (fam_left[1] * 1.14).clamp(0.20, 0.80),
        (fam_left[2] * 1.11).clamp(0.20, 0.80),
    ];
    let right_target = [
        (fam_right[0] * 1.05).clamp(0.13, 0.62),
        (fam_right[1] * 1.06).clamp(0.13, 0.62),
        (fam_right[2] * 1.09).clamp(0.13, 0.62),
    ];

    let gain_top = face_gain(top_target, 0.28);
    let gain_left = face_gain(left_target, 0.20);
    let gain_right = face_gain(right_target, 0.13);

    for (idx, (spr_id, pak)) in paks.iter().enumerate() {
        let scale = (4.0_f32).min(512.0 / (pak.width.max(pak.height) as f32));
        let out_w = ((pak.width as f32 * scale).round() as usize).max(16);
        let out_h = ((pak.height as f32 * scale).round() as usize).max(16);
        let wf = out_w as f32;
        let hf = out_h as f32;
        let cx = wf * 0.5;
        let rx = wf * 0.5;
        let ry = wf * 0.25; // exact 2:1 diamond slope (dy/dx = 0.5)
        let wall_h = (hf - 2.0 * ry).max(1.0);
        // Keep brick scale consistent across full walls (61px) and cutaway stubs (12px),
        // with exact 0.5 horizontal tile periods so brick courses flow continuously across blocks.
        let u_tiles = 0.5_f32;
        let v_tiles = (wall_h / (rx * 2.0)) * 0.75;
        let u_off = ((idx % 2) as f32) * 0.5;
        let top_u_off = ((idx % 2) as f32) * 0.5;
        let top_v_off = (((idx / 2) % 2) as f32) * 0.5;

        let mut canvas = ImageF32::new(out_w, out_h);
        const SS: usize = 2;
        let inv_ss = 1.0 / (SS as f32);
        let inv_samples = 1.0 / ((SS * SS) as f32);

        for py in 0..out_h {
            for px in 0..out_w {
                let mut acc = [0.0_f32; 4];
                for sy in 0..SS {
                    for sx in 0..SS {
                        let x = px as f32 + (sx as f32 + 0.5) * inv_ss;
                        let y = py as f32 + (sy as f32 + 0.5) * inv_ss;
                        let dx = (x - cx).abs();
                        if dx > rx {
                            continue;
                        }
                        let y_back = (dx / rx) * ry;
                        let y_ridge = 2.0 * ry - (dx / rx) * ry;
                        let y_bot = y_ridge + wall_h;
                        if y < y_back || y > y_bot {
                            continue;
                        }

                        let (rgb, gain, mod_shade) = if y < y_ridge {
                            // Top 2:1 diamond cap (brightest sunlit plane)
                            let a = (x - cx) / rx;
                            let b = (y - ry) / ry;
                            let u = (top_u_off + (0.5 * (a + b) + 0.5) * u_tiles).rem_euclid(1.0);
                            let v = (top_v_off + (0.5 * (b - a) + 0.5) * u_tiles).rem_euclid(1.0);
                            let s = tex.sample_bilinear(u * tw, v * th, true);
                            // Crisp stone lip highlight along front-top ridge
                            let ridge_dist = (y_ridge - y).max(0.0);
                            let bevel = if ridge_dist < 2.5 { 1.12 } else { 1.0 };
                            ([s[0], s[1], s[2]], gain_top, bevel)
                        } else if x < cx {
                            // Left vertical face (warm lit face, sheared at exact +0.5 slope)
                            let u_loc = x / rx;
                            let v_loc = (y - y_ridge) / wall_h;
                            let u = (u_off + u_loc * u_tiles).rem_euclid(1.0);
                            let v = (v_loc * v_tiles).rem_euclid(1.0);
                            let s = tex.sample_bilinear(u * tw, v * th, true);
                            let lip_ao = if (y - y_ridge) < 3.0 { 0.90 } else { 1.0 };
                            let corner_hi = if (cx - x) < 2.2 { 1.07 } else { 1.0 };
                            let v_grad = 1.05 - 0.10 * v_loc;
                            let bot_ao = 0.84 + 0.16 * ((1.0 - v_loc) / 0.12).clamp(0.0, 1.0);
                            ([s[0], s[1], s[2]], gain_left, lip_ao * corner_hi * v_grad * bot_ao)
                        } else {
                            // Right vertical face (cool shaded face, sheared at exact -0.5 slope)
                            let u_loc = (x - cx) / rx;
                            let v_loc = (y - y_ridge) / wall_h;
                            let u = (u_off + u_loc * u_tiles).rem_euclid(1.0);
                            let v = (v_loc * v_tiles).rem_euclid(1.0);
                            let s = tex.sample_bilinear(u * tw, v * th, true);
                            let lip_ao = if (y - y_ridge) < 3.0 { 0.88 } else { 1.0 };
                            let corner_ao = if (x - cx) < 2.2 { 0.93 } else { 1.0 };
                            let v_grad = 1.05 - 0.10 * v_loc;
                            let bot_ao = 0.84 + 0.16 * ((1.0 - v_loc) / 0.12).clamp(0.0, 1.0);
                            ([s[0], s[1], s[2]], gain_right, lip_ao * corner_ao * v_grad * bot_ao)
                        };

                        acc[0] += (rgb[0] * gain[0] * mod_shade).clamp(0.0, 1.0);
                        acc[1] += (rgb[1] * gain[1] * mod_shade).clamp(0.0, 1.0);
                        acc[2] += (rgb[2] * gain[2] * mod_shade).clamp(0.0, 1.0);
                        acc[3] += 1.0;
                    }
                }
                if acc[3] > 0.0 {
                    let a = acc[3] * inv_samples;
                    let inv_a = 1.0 / acc[3];
                    canvas.set(px, py, [acc[0] * inv_a, acc[1] * inv_a, acc[2] * inv_a, a]);
                }
            }
        }
        save_png_rgba(&hd_sprite_path(root, *spr_id), &canvas)?;
    }
    Ok(sprite_ids.len())
}

/// Crossfade opposite borders of a flat texture over `margin_frac` so toroidal sampling has no seam.
fn make_toroidal_seamless(src: &ImageF32, margin_frac: f32) -> ImageF32 {
    let w = src.width;
    let h = src.height;
    let mx = ((w as f32 * margin_frac).round() as usize).clamp(4, w / 4);
    let my = ((h as f32 * margin_frac).round() as usize).clamp(4, h / 4);
    // Offset by half-tile, then blend across the center seam in X then Y
    let mut tmp = ImageF32::new(w, h);
    let hx = w / 2;
    let hy = h / 2;
    for y in 0..h {
        for x in 0..w {
            let sx = (x + hx) % w;
            let sy = (y + hy) % h;
            let p_off = src.get(sx, sy);
            let p_orig = src.get(x, y);
            let dx = x.abs_diff(hx);
            let dy = y.abs_diff(hy);
            let wx = if dx < mx { 0.5 * (1.0 + (PI * dx as f32 / mx as f32).cos()) } else { 0.0 };
            let wy = if dy < my { 0.5 * (1.0 + (PI * dy as f32 / my as f32).cos()) } else { 0.0 };
            let blend = wx.max(wy).clamp(0.0, 1.0);
            let mut out = [0.0; 4];
            for k in 0..4 {
                out[k] = p_off[k] * (1.0 - blend) + p_orig[k] * blend;
            }
            tmp.set(x, y, out);
        }
    }
    tmp
}

/// Split a `rows x cols` PNG sprite sheet cleanly into individual cell images.
pub fn split_grid_cells(
    src: &ImageF32,
    rows: usize,
    cols: usize,
    inset_px: usize,
) -> Vec<ImageF32> {
    let ch = src.height / rows.max(1);
    let cw = src.width / cols.max(1);
    let mut cells = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        for c in 0..cols {
            let x0 = c * cw + inset_px;
            let x1 = ((c + 1) * cw).saturating_sub(inset_px);
            let y0 = r * ch + inset_px;
            let y1 = ((r + 1) * ch).saturating_sub(inset_px);
            cells.push(src.crop(x0, y0, x1, y1));
        }
    }
    cells
}

/// Load & downscale `xtask/assets/textures/*.png` to 128×128 PNG bytes for GLB embedding.
pub fn load_embedded_textures(root: &Path) -> HashMap<String, Vec<u8>> {
    let dir = root.join("xtask").join("assets").join("textures");
    let mut cache = HashMap::new();
    let Ok(entries) = fs::read_dir(&dir) else {
        return cache;
    };
    for ent in entries.flatten() {
        let path = ent.path();
        if path.extension().and_then(|s| s.to_str()) != Some("png") {
            continue;
        }
        let Some(fname) = path.file_name().and_then(|s| s.to_str()).map(String::from) else {
            continue;
        };
        if let Ok(img) = load_png_rgba(&path) {
            let small = if img.width > 128 || img.height > 128 {
                resize_area_rgba(&img, 128, 128)
            } else {
                img
            };
            if let Ok(bytes) = encode_png_rgba(&small) {
                cache.insert(fname, bytes);
            }
        }
    }
    cache
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_bg_extractor_removes_background_and_keeps_subject() {
        let mut img = ImageF32::new(24, 24);
        img.data.fill([1.0, 1.0, 1.0, 1.0]);
        for y in 6..18 {
            for x in 6..18 {
                img.set(x, y, [0.35, 0.20, 0.12, 1.0]);
            }
        }
        let cut = extract_white_bg_rgba(&img, true);
        assert_eq!(cut.get(0, 0)[3], 0.0, "corner must be transparent");
        assert!(cut.get(12, 12)[3] > 0.99, "subject center must be opaque");
    }

    #[test]
    fn pak_reader_decodes_cameron_ground_tile() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let spr =
            read_pak_sprite(root, 50150).expect("50150 must decode from assets/gfx/00050000.pak");
        assert!(spr.width >= 32 && spr.height >= 16);
        assert!(spr.rgba.data.iter().any(|p| p[3] > 0.5));
    }

    #[test]
    fn toroidal_seamless_preserves_dimensions_and_opaque_alpha() {
        let mut src = ImageF32::new(32, 32);
        src.data.fill([0.5, 0.4, 0.3, 1.0]);
        let out = make_toroidal_seamless(&src, 0.12);
        assert_eq!((out.width, out.height), (32, 32));
        assert!((out.get(16, 16)[3] - 1.0).abs() < 1e-4);
    }
}
