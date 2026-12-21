//! GPU Font Atlases: classic Astonia RLE bitmap font atlases (default)
//! + cross-platform antialiased TrueType glyph atlases via pure-Rust `fontdue`.

pub use crate::display::window::DD_FONTS;
pub use crate::font_data::{fonta, fontb, fontc, DdFont};

pub const BMP_CELL: u32 = 16;
pub const BMP_ATLAS_W: u32 = BMP_CELL * 16;
pub const BMP_ATLAS_H: u32 = BMP_CELL * 8;

pub const TTF_CELL_W: u32 = 48;
pub const TTF_CELL_H: u32 = 52;
pub const TTF_COLS: u32 = 16;
pub const TTF_ROWS: u32 = 8;
pub const TTF_ATLAS_W: u32 = TTF_CELL_W * TTF_COLS;
pub const TTF_ATLAS_H: u32 = TTF_CELL_H * TTF_ROWS;

pub const DDT: u8 = 0xB0; // '°' draw text terminator

pub const DD_CENTER: i32 = 1;
pub const DD_RIGHT: i32 = 2;
pub const DD_SHADE: i32 = 4;
pub const DD_SMALL: i32 = 8;
pub const DD_FRAME: i32 = 16;
pub const DD_BIG: i32 = 32;


pub unsafe fn metric_font_ptr(font_idx: usize) -> *const DdFont {
    match font_idx {
        1 => fontb.as_ptr(),
        2 => fontc.as_ptr(),
        _ => fonta.as_ptr(),
    }
}

pub unsafe fn char_dim(font_idx: usize, ch: u8) -> i32 {
    if ch < 128 {
        (*metric_font_ptr(font_idx).add(ch as usize)).dim as i32
    } else {
        0
    }
}

pub unsafe fn rasterize_bmp_font(font: *const DdFont) -> Vec<u8> {
    let aw = BMP_ATLAS_W as usize;
    let ah = BMP_ATLAS_H as usize;
    let mut pixels = vec![0u8; aw * ah * 4];
    if font.is_null() {
        return pixels;
    }

    for c in 32usize..127usize {
        let mut raw = (*font.add(c)).raw;
        if raw.is_null() {
            continue;
        }
        let cx = (c % 16) * BMP_CELL as usize;
        let cy = (c / 16) * BMP_CELL as usize;
        let mut x: usize = 0;
        let mut y: usize = 0;

        while *raw != 255 {
            if *raw == 254 {
                y += 1;
                x = 0;
                raw = raw.add(1);
                if y >= BMP_CELL as usize {
                    break;
                }
                continue;
            }
            x += *raw as usize;
            raw = raw.add(1);
            if x < BMP_CELL as usize && y < BMP_CELL as usize {
                let idx = ((cy + y) * aw + (cx + x)) * 4;
                pixels[idx] = 255;
                pixels[idx + 1] = 255;
                pixels[idx + 2] = 255;
                pixels[idx + 3] = 255;
            }
        }
    }
    pixels
}

#[derive(Copy, Clone, Default)]
pub struct TtfGlyphInfo {
    pub valid: bool,
    pub w: u32,
    pub h: u32,
    pub off_x: i32,
    pub off_y: i32,
    pub adv_x: f32,
}

pub struct TtfAtlasData {
    pub raster_px: i32,
    pub logical_h: f32,
    pub glyphs: [TtfGlyphInfo; 128],
    pub pixels: Vec<u8>,
}

pub fn rasterize_ttf_atlas(pixel_h: i32, bold: bool, logical_h: f32) -> TtfAtlasData {
    rasterize_ttf_atlas_face("Segoe UI", pixel_h, bold, logical_h)
}

fn find_system_font(face_name: &str, bold: bool) -> Option<Vec<u8>> {
    let want_serif = face_name.eq_ignore_ascii_case("Georgia")
        || face_name.to_ascii_lowercase().contains("serif");
    let candidates: &[&str] = if want_serif {
        if bold {
            &[
                "res/ui_serif_bold.ttf",
                "C:\\Windows\\Fonts\\georgiab.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationSerif-Bold.ttf",
                "/System/Library/Fonts/Supplemental/Georgia Bold.ttf",
                "/System/Library/Fonts/Supplemental/Times New Roman Bold.ttf",
            ]
        } else {
            &[
                "res/ui_serif.ttf",
                "C:\\Windows\\Fonts\\georgia.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
                "/System/Library/Fonts/Supplemental/Georgia.ttf",
                "/System/Library/Fonts/Supplemental/Times New Roman.ttf",
            ]
        }
    } else if bold {
        &[
            "res/ui_sans_bold.ttf",
            "C:\\Windows\\Fonts\\segoeuib.ttf",
            "C:\\Windows\\Fonts\\arialbd.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        ]
    } else {
        &[
            "res/ui_sans.ttf",
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "C:\\Windows\\Fonts\\arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
        ]
    };
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    None
}

pub fn rasterize_ttf_atlas_face(face_name: &str, pixel_h: i32, bold: bool, logical_h: f32) -> TtfAtlasData {
    let aw = TTF_ATLAS_W as usize;
    let ah = TTF_ATLAS_H as usize;
    let mut pixels = vec![0u8; aw * ah * 4];
    let mut glyphs = [TtfGlyphInfo::default(); 128];

    let Some(font_bytes) = find_system_font(face_name, bold) else {
        return TtfAtlasData { raster_px: pixel_h, logical_h, glyphs, pixels };
    };
    let Ok(font) = fontdue::Font::from_bytes(font_bytes, fontdue::FontSettings::default()) else {
        return TtfAtlasData { raster_px: pixel_h, logical_h, glyphs, pixels };
    };

    let px_size = pixel_h.max(8) as f32;
    let ascent = font
        .horizontal_line_metrics(px_size)
        .map(|m| m.ascent)
        .unwrap_or(px_size * 0.8);

    for c in 32u8..127u8 {
        let ch = c as char;
        let (metrics, bitmap) = font.rasterize(ch, px_size);
        let cw = metrics.width.min((TTF_CELL_W - 2) as usize);
        let ch_h = metrics.height.min((TTF_CELL_H - 2) as usize);

        if cw == 0 || ch_h == 0 {
            glyphs[c as usize] = TtfGlyphInfo {
                valid: true,
                w: 0,
                h: 0,
                off_x: 0,
                off_y: 0,
                adv_x: metrics.advance_width.max(px_size * 0.28),
            };
            continue;
        }

        let cell_x = (c as usize % TTF_COLS as usize) * TTF_CELL_W as usize;
        let cell_y = (c as usize / TTF_COLS as usize) * TTF_CELL_H as usize;
        let base_y = (ascent - (metrics.ymin as f32 + metrics.height as f32)).round().max(0.0) as i32;
        let base_x = metrics.xmin.max(0);

        glyphs[c as usize] = TtfGlyphInfo {
            valid: true,
            w: cw as u32,
            h: ch_h as u32,
            off_x: base_x,
            off_y: base_y,
            adv_x: if metrics.advance_width > 0.0 {
                metrics.advance_width
            } else {
                cw as f32 + 2.0
            },
        };

        for gy in 0..ch_h {
            for gx in 0..cw {
                let alpha = bitmap[gy * metrics.width + gx];
                let idx = ((cell_y + gy) * aw + (cell_x + gx)) * 4;
                pixels[idx] = 255;
                pixels[idx + 1] = 255;
                pixels[idx + 2] = 255;
                pixels[idx + 3] = alpha;
            }
        }
    }

    TtfAtlasData {
        raster_px: pixel_h,
        logical_h,
        glyphs,
        pixels,
    }
}
