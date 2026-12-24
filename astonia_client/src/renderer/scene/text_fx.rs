//! World unit plates, TrueType UI text runs, floating popups, and FPS tracking.

use super::*;

impl WgpuRenderer {
    #[allow(clippy::too_many_arguments)]
    pub fn push_unit_plate(
        &mut self,
        scrx: f32,
        scry: f32,
        x_offset: i32,
        y_offset: i32,
        mut plate: WorldUnitPlate,
    ) {
        if self.world_unit_plates.len() >= 128 {
            return;
        }
        let z = crate::render_cfg().zoom;
        let piv_x = self.zoom_pivot_x();
        let piv_y = self.zoom_pivot_y();
        let base_x = scrx + x_offset as f32 + self.cam_sub_x;
        let base_y = scry + y_offset as f32 + self.cam_sub_y;
        let lx = piv_x + (base_x - piv_x) * z;
        let ly = piv_y + (base_y - piv_y) * z;
        if lx < -80.0
            || lx > self.log_w as f32 + 80.0
            || ly < -40.0
            || ly > self.log_h as f32 + 40.0
        {
            return;
        }
        plate.lx = lx;
        plate.ly = ly;
        self.world_unit_plates.push(plate);
    }

    pub(in crate::renderer) unsafe fn ensure_fonts(&mut self) {
        if !self.ttf_fonts_ready {
            // High-DPI semantic TrueType atlases:
            //   0 = Body (sans regular), 1 = Label/Bold (sans bold),
            //   2 = Title (Georgia serif bold), 3 = Micro/Keycap (sans bold small)
            let specs: [(&str, i32, bool, f32); 4] = [
                ("Segoe UI", 34, false, 11.0),
                ("Segoe UI", 32, true, 10.2),
                ("Georgia", 42, true, 13.8),
                ("Segoe UI", 26, true, 8.8),
            ];
            for (i, (face, px, bold, lh)) in specs.into_iter().enumerate() {
                let data = font::rasterize_ttf_atlas_face(face, px, bold, lh);
                let tex = Self::upload_rgba_tex(
                    &self.device,
                    &self.queue,
                    &self.tex_bgl,
                    &self.sampler_linear,
                    &self.sampler_nearest,
                    TTF_ATLAS_W,
                    TTF_ATLAS_H,
                    &data.pixels,
                );
                self.ttf_fonts[i] = TtfSlot {
                    tex: Some(tex),
                    raster_px: data.raster_px,
                    logical_h: data.logical_h,
                    glyphs: data.glyphs,
                };
            }
            self.ttf_fonts_ready = true;
        }
        let df = font::dd_fonts();
        if !self.bmp_fonts_ready && !df.fonta_shaded.is_null() {
            let bmp_ptrs: [*const font::DdFont; 9] = [
                font::fonta.as_ptr(),
                font::fontb.as_ptr(),
                font::fontc.as_ptr(),
                df.fonta_shaded,
                df.fontb_shaded,
                df.fontc_shaded,
                df.fonta_framed,
                df.fontb_framed,
                df.fontc_framed,
            ];
            for (i, &ptr) in bmp_ptrs.iter().enumerate() {
                let rgba = font::rasterize_bmp_font(ptr);
                self.bmp_fonts[i] = Some(Self::upload_rgba_tex(
                    &self.device,
                    &self.queue,
                    &self.tex_bgl,
                    &self.sampler_linear,
                    &self.sampler_nearest,
                    BMP_ATLAS_W,
                    BMP_ATLAS_H,
                    &rgba,
                ));
            }
            self.bmp_fonts_ready = true;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) unsafe fn draw_bmp_run(
        &mut self,
        atlas_idx: usize,
        metric_idx: usize,
        lx: f32,
        ly: f32,
        color: [f32; 4],
        scissor: [u32; 4],
        bytes: &[u8],
        use_world_map: bool,
    ) {
        let mut cur_x = lx;
        let inv_w = 1.0 / BMP_ATLAS_W as f32;
        let inv_h = 1.0 / BMP_ATLAS_H as f32;

        for &b in bytes {
            if b == 0 || b == DDT {
                break;
            }
            if (32..127).contains(&b) {
                let col = (b as u32 % 16) * BMP_CELL;
                let row = (b as u32 / 16) * BMP_CELL;
                let u0 = col as f32 * inv_w;
                let v0 = row as f32 * inv_h;
                let u1 = (col + BMP_CELL) as f32 * inv_w;
                let v1 = (row + BMP_CELL) as f32 * inv_h;

                let (px0, py0, px1, py1) = if use_world_map {
                    (
                        self.map_lx(cur_x),
                        self.map_ly(ly),
                        self.map_lx(cur_x + BMP_CELL as f32),
                        self.map_ly(ly + BMP_CELL as f32),
                    )
                } else {
                    (
                        self.map_raw_lx(cur_x),
                        self.map_raw_ly(ly),
                        self.map_raw_lx(cur_x + BMP_CELL as f32),
                        self.map_raw_ly(ly + BMP_CELL as f32),
                    )
                };
                self.push_quad_px(
                    TexKey::BmpFont(atlas_idx),
                    BlendKind::Alpha,
                    scissor,
                    px0,
                    py0,
                    px1,
                    py1,
                    u0,
                    v0,
                    u1,
                    v1,
                    color,
                    [0.0, 0.0, 1.0, 0.0],
                );
            }
            cur_x += font::char_dim(metric_idx, b) as f32;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) unsafe fn draw_ttf_run(
        &mut self,
        font_idx: usize,
        lx: f32,
        ly: f32,
        color: [f32; 4],
        scissor: [u32; 4],
        bytes: &[u8],
        use_world_map: bool,
    ) {
        let fscale = self.ttf_fonts[font_idx].logical_h / self.ttf_fonts[font_idx].raster_px as f32;
        let inv_w = 1.0 / TTF_ATLAS_W as f32;
        let inv_h = 1.0 / TTF_ATLAS_H as f32;
        let mut cur_x = lx;

        for &b in bytes {
            if b == 0 || b == DDT {
                break;
            }
            let mut adv = font::char_dim(font_idx, b) as f32;
            if (32..127).contains(&b) {
                let g = self.ttf_fonts[font_idx].glyphs[b as usize];
                if g.valid {
                    adv = g.adv_x * fscale;
                }
                if g.valid && g.w > 0 && g.h > 0 {
                    let cx = (b as u32 % TTF_COLS) * TTF_CELL_W;
                    let cy = (b as u32 / TTF_COLS) * TTF_CELL_H;
                    let u0 = cx as f32 * inv_w;
                    let v0 = cy as f32 * inv_h;
                    let u1 = (cx + g.w) as f32 * inv_w;
                    let v1 = (cy + g.h) as f32 * inv_h;

                    let gx0 = cur_x + g.off_x as f32 * fscale;
                    let gy0 = ly + g.off_y as f32 * fscale - 1.5;
                    let gx1 = gx0 + g.w as f32 * fscale;
                    let gy1 = gy0 + g.h as f32 * fscale;

                    let (px0, py0, px1, py1) = if use_world_map {
                        (self.map_lx(gx0), self.map_ly(gy0), self.map_lx(gx1), self.map_ly(gy1))
                    } else {
                        (
                            self.map_raw_lx(gx0),
                            self.map_raw_ly(gy0),
                            self.map_raw_lx(gx1),
                            self.map_raw_ly(gy1),
                        )
                    };

                    self.push_quad_px(
                        TexKey::TtfFont(font_idx),
                        BlendKind::Alpha,
                        scissor,
                        px0,
                        py0,
                        px1,
                        py1,
                        u0,
                        v0,
                        u1,
                        v1,
                        color,
                        [0.0, 0.0, 1.0, 0.0],
                    );
                }
            }
            cur_x += adv;
        }
    }

    /// True proportional TrueType UI text run (advances strictly by `g.adv_x * fscale`,
    /// never by legacy 1999 bitmap font widths) so every HUD/chat/menu string has crisp spacing.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn draw_ui_ttf_run(
        &mut self,
        font_idx: usize,
        lx: f32,
        ly: f32,
        color: [f32; 4],
        scissor: [u32; 4],
        text: &str,
    ) {
        let fi = font_idx.min(3);
        let fscale = self.ttf_fonts[fi].logical_h / self.ttf_fonts[fi].raster_px.max(1) as f32;
        let inv_w = 1.0 / TTF_ATLAS_W as f32;
        let inv_h = 1.0 / TTF_ATLAS_H as f32;
        let mut cur_x = lx;

        for b in text.bytes() {
            if b == 0 || b == DDT {
                break;
            }
            if (32..127).contains(&b) {
                let g = self.ttf_fonts[fi].glyphs[b as usize];
                if g.valid {
                    if g.w > 0 && g.h > 0 {
                        let cx = (b as u32 % TTF_COLS) * TTF_CELL_W;
                        let cy = (b as u32 / TTF_COLS) * TTF_CELL_H;
                        let u0 = cx as f32 * inv_w;
                        let v0 = cy as f32 * inv_h;
                        let u1 = (cx + g.w) as f32 * inv_w;
                        let v1 = (cy + g.h) as f32 * inv_h;

                        let gx0 = cur_x + g.off_x as f32 * fscale;
                        let gy0 = ly + g.off_y as f32 * fscale - 1.5;
                        let gx1 = gx0 + g.w as f32 * fscale;
                        let gy1 = gy0 + g.h as f32 * fscale;

                        let px0 = self.map_raw_lx(gx0);
                        let py0 = self.map_raw_ly(gy0);
                        let px1 = self.map_raw_lx(gx1);
                        let py1 = self.map_raw_ly(gy1);

                        self.push_quad_px(
                            TexKey::TtfFont(fi),
                            BlendKind::Alpha,
                            scissor,
                            px0,
                            py0,
                            px1,
                            py1,
                            u0,
                            v0,
                            u1,
                            v1,
                            color,
                            [0.0, 0.0, 1.0, 0.0],
                        );
                    }
                    cur_x += g.adv_x * fscale;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn draw_text(
        &mut self,
        mut sx: i32,
        sy: i32,
        color565: u16,
        flags: i32,
        bytes: &[u8],
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
    ) -> i32 {
        let use_ttf = crate::render_cfg().fonts_enabled != 0 || crate::render_cfg().modern_hud != 0;
        let bmp_font_idx = if (flags & DD_SMALL) != 0 {
            1
        } else if (flags & DD_BIG) != 0 {
            2
        } else {
            0
        };
        let font_idx = if use_ttf && (flags & DD_SMALL) != 0 {
            3 // Crisp 8.8px sans bold micro font for labels/chips/badges
        } else {
            bmp_font_idx
        };

        self.ensure_fonts();

        let width = if use_ttf {
            let slot = &self.ttf_fonts[font_idx];
            let fscale = slot.logical_h / slot.raster_px.max(1) as f32;
            let mut w = 0.0f32;
            for &b in bytes {
                if b == 0 || b == DDT {
                    break;
                }
                if (32..127).contains(&b) {
                    let g = slot.glyphs[b as usize];
                    if g.valid {
                        w += g.adv_x * fscale;
                    }
                }
            }
            w.round() as i32
        } else {
            let mut w = 0;
            for &b in bytes {
                if b == 0 || b == DDT {
                    break;
                }
                w += font::char_dim(bmp_font_idx, b);
            }
            w
        };

        if (flags & DD_CENTER) != 0 {
            sx -= width / 2;
        } else if (flags & DD_RIGHT) != 0 {
            sx -= width;
        }

        if sy >= clipey {
            return sx + width;
        }

        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        let [r, g, b] = upscale::rgb565_to_rgb8(color565);
        let col = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0];
        let lx = (sx + x_offset) as f32;
        let ly = (sy + y_offset) as f32;

        if use_ttf {
            if (flags & DD_FRAME) != 0 {
                let blk = [0.0, 0.0, 0.0, 0.86];
                self.draw_ttf_run(font_idx, lx - 0.8, ly, blk, sc, bytes, true);
                self.draw_ttf_run(font_idx, lx + 0.8, ly, blk, sc, bytes, true);
                self.draw_ttf_run(font_idx, lx, ly - 0.8, blk, sc, bytes, true);
                self.draw_ttf_run(font_idx, lx, ly + 0.8, blk, sc, bytes, true);
            } else if (flags & DD_SHADE) != 0 {
                self.draw_ttf_run(
                    font_idx,
                    lx + 0.9,
                    ly + 0.9,
                    [0.0, 0.0, 0.0, 0.82],
                    sc,
                    bytes,
                    true,
                );
            }
            self.draw_ttf_run(font_idx, lx, ly, col, sc, bytes, true);
        } else {
            if (flags & DD_SHADE) != 0 {
                self.draw_bmp_run(
                    3 + font_idx,
                    font_idx,
                    lx - 1.0,
                    ly - 1.0,
                    [0.0, 0.0, 0.0, 1.0],
                    sc,
                    bytes,
                    true,
                );
            } else if (flags & DD_FRAME) != 0 {
                self.draw_bmp_run(
                    6 + font_idx,
                    font_idx,
                    lx - 1.0,
                    ly - 1.0,
                    [0.0, 0.0, 0.0, 1.0],
                    sc,
                    bytes,
                    true,
                );
            }
            self.draw_bmp_run(font_idx, font_idx, lx, ly, col, sc, bytes, true);
        }

        sx + width
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn draw_text_char(
        &mut self,
        sx: i32,
        sy: i32,
        c: i32,
        color565: u16,
        big_font: i32,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
    ) -> i32 {
        if !(0..=127).contains(&c) {
            return 0;
        }
        let font_idx = if big_font != 0 { 2 } else { 0 };
        self.ensure_fonts();
        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        let [r, g, b] = upscale::rgb565_to_rgb8(color565);
        let col = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0];
        let tmp = [c as u8, 0];
        let lx = (sx + x_offset) as f32;
        let ly = (sy + y_offset) as f32;

        if crate::render_cfg().fonts_enabled != 0 || crate::render_cfg().modern_hud != 0 {
            self.draw_ttf_run(font_idx, lx + 0.7, ly + 0.7, [0.0, 0.0, 0.0, 0.78], sc, &tmp, true);
            self.draw_ttf_run(font_idx, lx, ly, col, sc, &tmp, true);
        } else {
            self.draw_bmp_run(font_idx, font_idx, lx, ly, col, sc, &tmp, true);
        }
        font::char_dim(font_idx, c as u8)
    }

    pub fn spawn_popup(&mut self, text: &str, r: u8, g: u8, b: u8, scrx: i32, scry: i32) {
        if text.is_empty() {
            return;
        }
        let now = crate::util::ticks_ms();
        let mut slot = 0usize;
        let mut oldest = u32::MAX;
        for (i, p) in self.popups.iter().enumerate() {
            if !p.active {
                slot = i;
                break;
            }
            if p.start_ms < oldest {
                oldest = p.start_ms;
                slot = i;
            }
        }
        let p = &mut self.popups[slot];
        p.active = true;
        p.text = text.to_string();
        p.r = r;
        p.g = g;
        p.b = b;
        p.x = scrx as f32 + ((slot % 5) as f32 * 6.0 - 12.0);
        p.y = scry as f32;
        p.start_ms = now;
        p.dur_ms = 1400;
    }

    pub fn update_fps(&mut self) {
        let now = crate::util::ticks_ms();
        self.fps_frames += 1;
        if self.fps_last_ms == 0 {
            self.fps_last_ms = now;
            return;
        }
        let dt = now.wrapping_sub(self.fps_last_ms);
        if dt >= 500 {
            self.cur_fps = self.fps_frames as f32 * 1000.0 / dt as f32;
            self.fps_frames = 0;
            self.fps_last_ms = now;
        }
    }

    // ========================================================================
    // Interactive 3-Tab Frosted-Glass F12 Remaster & Shader Panel + GPU Minimap
    // ========================================================================
}
