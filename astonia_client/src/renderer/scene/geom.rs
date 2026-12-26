//! Coordinate projection, scissoring, and primitive quad/rect/line builders.

use super::*;

impl WgpuRenderer {
    #[inline]
    pub(in crate::renderer) fn zoom_pivot_x(&self) -> f32 {
        400.0 + self.world_x_offset as f32
    }

    #[inline]
    pub(in crate::renderer) fn zoom_pivot_y(&self) -> f32 {
        270.0 + self.world_y_offset as f32 * 0.5
    }

    #[inline]
    pub(in crate::renderer) fn map_lx(&self, lx: f32) -> f32 {
        let mut x = lx;
        if self.in_world_pass {
            x += self.cam_sub_x;
            let z = crate::render_cfg().zoom;
            if (z - 1.0).abs() > 0.001 {
                let px = self.zoom_pivot_x();
                x = px + (x - px) * z;
            }
        }
        self.dst_x as f32 + x * (self.dst_w as f32 / self.log_w as f32)
    }

    #[inline]
    pub(in crate::renderer) fn map_ly(&self, ly: f32) -> f32 {
        let mut y = ly;
        if self.in_world_pass {
            y += self.cam_sub_y;
            let z = crate::render_cfg().zoom;
            if (z - 1.0).abs() > 0.001 {
                let py = self.zoom_pivot_y();
                y = py + (y - py) * z;
            }
        }
        self.dst_y as f32 + y * (self.dst_h as f32 / self.log_h as f32)
    }

    #[inline]
    pub(in crate::renderer) fn map_raw_lx(&self, lx: f32) -> f32 {
        self.dst_x as f32 + lx * (self.dst_w as f32 / self.log_w as f32)
    }

    #[inline]
    pub(in crate::renderer) fn map_raw_ly(&self, ly: f32) -> f32 {
        self.dst_y as f32 + ly * (self.dst_h as f32 / self.log_h as f32)
    }

    #[inline]
    pub(in crate::renderer) fn px_to_ndc_x(&self, px: f32) -> f32 {
        (px / self.config.width as f32) * 2.0 - 1.0
    }

    #[inline]
    pub(in crate::renderer) fn px_to_ndc_y(&self, py: f32) -> f32 {
        1.0 - (py / self.config.height as f32) * 2.0
    }

    pub(in crate::renderer) fn compute_scissor(
        &self,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
        x_offset: i32,
        y_offset: i32,
    ) -> [u32; 4] {
        let mut x0 = self.map_raw_lx((clipsx + x_offset) as f32).floor() as i32;
        let mut y0 = self.map_raw_ly((clipsy + y_offset) as f32).floor() as i32;
        let mut x1 = self.map_raw_lx((clipex + x_offset) as f32).ceil() as i32;
        let mut y1 = self.map_raw_ly((clipey + y_offset) as f32).ceil() as i32;

        x0 = x0.max(self.dst_x).max(0);
        y0 = y0.max(self.dst_y).max(0);
        x1 = x1.min(self.dst_x + self.dst_w).min(self.config.width as i32);
        y1 = y1.min(self.dst_y + self.dst_h).min(self.config.height as i32);

        if x1 <= x0 || y1 <= y0 {
            [0, 0, 0, 0]
        } else {
            [x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32]
        }
    }

    pub(in crate::renderer) fn full_viewport_scissor(&self) -> [u32; 4] {
        let x0 = self.dst_x.max(0);
        let y0 = self.dst_y.max(0);
        let x1 = (self.dst_x + self.dst_w).min(self.config.width as i32);
        let y1 = (self.dst_y + self.dst_h).min(self.config.height as i32);
        if x1 <= x0 || y1 <= y0 {
            [0, 0, 0, 0]
        } else {
            [x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32]
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn push_quad_px(
        &mut self,
        tex_key: TexKey,
        blend: BlendKind,
        scissor: [u32; 4],
        px0: f32,
        py0: f32,
        px1: f32,
        py1: f32,
        u0: f32,
        v0: f32,
        u1: f32,
        v1: f32,
        color: [f32; 4],
        params: [f32; 4],
    ) {
        if scissor[2] == 0 || scissor[3] == 0 {
            return;
        }
        let x0 = self.px_to_ndc_x(px0);
        let y0 = self.px_to_ndc_y(py0);
        let x1 = self.px_to_ndc_x(px1);
        let y1 = self.px_to_ndc_y(py1);

        let start = self.verts.len() as u32;
        self.verts.extend_from_slice(&[
            QuadVertex { pos: [x0, y0], uv: [u0, v0], color, params },
            QuadVertex { pos: [x1, y0], uv: [u1, v0], color, params },
            QuadVertex { pos: [x1, y1], uv: [u1, v1], color, params },
            QuadVertex { pos: [x0, y0], uv: [u0, v0], color, params },
            QuadVertex { pos: [x1, y1], uv: [u1, v1], color, params },
            QuadVertex { pos: [x0, y1], uv: [u0, v1], color, params },
        ]);

        if let Some(last) = self.batches.last_mut() {
            if last.tex_key == tex_key
                && last.blend == blend
                && last.scissor == scissor
                && last.start_vert + last.vert_count == start
            {
                last.vert_count += 6;
                return;
            }
        }
        self.batches.push(DrawBatch { tex_key, blend, scissor, start_vert: start, vert_count: 6 });
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn draw_sprite(
        &mut self,
        sidx: usize,
        sprite_id: i32,
        w: i32,
        h: i32,
        rgb565: *const u16,
        colorkey565: u16,
        apix_ptr: *const HdApix,
        acnt: i32,
        grid: i32,
        freeze: i32,
        xoff: i32,
        yoff: i32,
        scrx: i32,
        scry: i32,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
        rgbfx_freeze_lut: *const *const u16,
        shade: upscale::SpriteShade,
    ) {
        let hl_kind = self.next_highlight_kind;
        self.next_highlight_kind = 0;
        let sub_x = self.next_sprite_sub_x;
        let sub_y = self.next_sprite_sub_y;
        let ui_icon_box = self.next_ui_icon_box.take();
        self.next_sprite_sub_x = 0.0;
        self.next_sprite_sub_y = 0.0;

        if w <= 0 || h <= 0 || rgb565.is_null() || sidx >= self.sprites.len() {
            return;
        }
        let hd_mode = crate::render_cfg().sprites_enabled;
        let has_gpu = self.sprites[sidx].atlas.is_some() || self.sprites[sidx].tex.is_some();
        let need_build = !has_gpu || self.sprites[sidx].built_hd != hd_mode;
        if need_build {
            let (tw, th, rgba) = upscale::build_sprite_rgba(
                &mut self.png_cache,
                hd_mode != 0,
                sprite_id,
                w as usize,
                h as usize,
                rgb565,
                colorkey565,
                apix_ptr,
                acnt,
                grid,
                freeze,
                xoff,
                yoff,
                rgbfx_freeze_lut,
                shade,
            );
            if let Some(region) = self.atlas.upload(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                [&self.sampler_linear, &self.sampler_nearest],
                (tw, th),
                &rgba,
            ) {
                self.sprites[sidx].atlas = Some(region);
                self.sprites[sidx].tex = None;
            } else {
                let tex = Self::upload_rgba_tex(
                    &self.device,
                    &self.queue,
                    &self.tex_bgl,
                    &self.sampler_linear,
                    &self.sampler_nearest,
                    tw,
                    th,
                    &rgba,
                );
                self.sprites[sidx].atlas = None;
                self.sprites[sidx].tex = Some(tex);
            }
            self.sprites[sidx].sprite_id = sprite_id;
            self.sprites[sidx].built_hd = hd_mode;
            self.sprites[sidx].is_hd_square = hd_mode != 0 && tw == th && tw >= 64;
        }

        let (tex_key, u0, v0, u1, v1) = if let Some(reg) = self.sprites[sidx].atlas {
            (TexKey::Atlas(reg.page), reg.u0, reg.v0, reg.u1, reg.v1)
        } else {
            (TexKey::Sprite(sidx), 0.0, 0.0, 1.0, 1.0)
        };

        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        let (px0, py0, px1, py1) = if let (Some((cx, cy, size)), true) =
            (ui_icon_box, !self.in_world_pass && self.sprites[sidx].is_hd_square)
        {
            let half = size * 0.5;
            (
                self.map_lx(cx + x_offset as f32 - half),
                self.map_ly(cy + y_offset as f32 - half),
                self.map_lx(cx + x_offset as f32 + half),
                self.map_ly(cy + y_offset as f32 + half),
            )
        } else {
            (
                self.map_lx((scrx + x_offset) as f32 + sub_x),
                self.map_ly((scry + y_offset) as f32 + sub_y),
                self.map_lx((scrx + x_offset + w) as f32 + sub_x),
                self.map_ly((scry + y_offset + h) as f32 + sub_y),
            )
        };

        let is_world = if self.in_world_pass { 1.0 } else { 0.0 };
        let emissive =
            if self.in_world_pass && crate::render_cfg().shader_mode == 2 { 0.78 } else { 0.0 };
        let env_mode = if self.in_world_pass {
            classify_env_sprite(sprite_id, crate::render_cfg().underwater_flag != 0)
        } else {
            0.0
        };

        let params = [emissive, env_mode, hl_kind as f32, is_world];
        self.push_quad_px(
            tex_key,
            BlendKind::Alpha,
            sc,
            px0,
            py0,
            px1,
            py1,
            u0,
            v0,
            u1,
            v1,
            [1.0, 1.0, 1.0, 1.0],
            params,
        );

        // Mirror visible water tiles into water_batches for Pass 2a Planar Water Reflections!
        if self.in_world_pass
            && env_mode == 3.0
            && self.tuning.water_reflections
            && sc[2] > 0
            && sc[3] > 0
        {
            let x0 = self.px_to_ndc_x(px0);
            let y0 = self.px_to_ndc_y(py0);
            let x1 = self.px_to_ndc_x(px1);
            let y1 = self.px_to_ndc_y(py1);
            let start = self.water_verts.len() as u32;
            let col = [1.0, 1.0, 1.0, 1.0];
            self.water_verts.extend_from_slice(&[
                QuadVertex { pos: [x0, y0], uv: [u0, v0], color: col, params },
                QuadVertex { pos: [x1, y0], uv: [u1, v0], color: col, params },
                QuadVertex { pos: [x1, y1], uv: [u1, v1], color: col, params },
                QuadVertex { pos: [x0, y0], uv: [u0, v0], color: col, params },
                QuadVertex { pos: [x1, y1], uv: [u1, v1], color: col, params },
                QuadVertex { pos: [x0, y1], uv: [u0, v1], color: col, params },
            ]);
            if let Some(last) = self.water_batches.last_mut() {
                if last.tex_key == tex_key
                    && last.scissor == sc
                    && last.start_vert + last.vert_count == start
                {
                    last.vert_count += 6;
                } else {
                    self.water_batches.push(DrawBatch {
                        tex_key,
                        blend: BlendKind::Alpha,
                        scissor: sc,
                        start_vert: start,
                        vert_count: 6,
                    });
                }
            } else {
                self.water_batches.push(DrawBatch {
                    tex_key,
                    blend: BlendKind::Alpha,
                    scissor: sc,
                    start_vert: start,
                    vert_count: 6,
                });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fill_rect(
        &mut self,
        mut sx: i32,
        mut sy: i32,
        mut ex: i32,
        mut ey: i32,
        color565: u16,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
    ) {
        sx = sx.max(clipsx);
        sy = sy.max(clipsy);
        ex = ex.min(clipex);
        ey = ey.min(clipey);
        if sx >= ex || sy >= ey {
            return;
        }
        let [r, g, b] = upscale::rgb565_to_rgb8(color565);
        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        let px0 = self.map_lx((sx + x_offset) as f32);
        let py0 = self.map_ly((sy + y_offset) as f32);
        let px1 = self.map_lx((ex + x_offset) as f32);
        let py1 = self.map_ly((ey + y_offset) as f32);
        self.push_quad_px(
            TexKey::White,
            BlendKind::Opaque,
            sc,
            px0,
            py0,
            px1,
            py1,
            0.0,
            0.0,
            1.0,
            1.0,
            [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0],
            [0.0, 0.0, 1.0, 0.0],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn darken_rect(
        &mut self,
        mut sx: i32,
        mut sy: i32,
        mut ex: i32,
        mut ey: i32,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
    ) {
        sx = sx.max(clipsx);
        sy = sy.max(clipsy);
        ex = ex.min(clipex);
        ey = ey.min(clipey);
        if sx >= ex || sy >= ey {
            return;
        }
        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        let px0 = self.map_lx((sx + x_offset) as f32);
        let py0 = self.map_ly((sy + y_offset) as f32);
        let px1 = self.map_lx((ex + x_offset) as f32);
        let py1 = self.map_ly((ey + y_offset) as f32);
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px0,
            py0,
            px1,
            py1,
            0.0,
            0.0,
            1.0,
            1.0,
            [0.0, 0.0, 0.0, 0.5],
            [0.0, 0.0, 1.0, 0.0],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn shaded_rect(
        &mut self,
        mut sx: i32,
        mut sy: i32,
        mut ex: i32,
        mut ey: i32,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
    ) {
        sx = sx.max(clipsx);
        sy = sy.max(clipsy);
        ex = ex.min(clipex);
        ey = ey.min(clipey);
        if sx >= ex || sy >= ey {
            return;
        }
        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        let px0 = self.map_lx((sx + x_offset) as f32);
        let py0 = self.map_ly((sy + y_offset) as f32);
        let px1 = self.map_lx((ex + x_offset) as f32);
        let py1 = self.map_ly((ey + y_offset) as f32);
        self.push_quad_px(
            TexKey::White,
            BlendKind::Additive,
            sc,
            px0,
            py0,
            px1,
            py1,
            0.0,
            0.0,
            1.0,
            1.0,
            [0.5, 0.5, 0.0, 1.0],
            [0.0, 0.0, 1.0, 0.0],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_line(
        &mut self,
        fx: i32,
        fy: i32,
        tx: i32,
        ty: i32,
        color565: u16,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
    ) {
        let [r, g, b] = upscale::rgb565_to_rgb8(color565);
        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        if sc[2] == 0 || sc[3] == 0 {
            return;
        }
        let x0 = self.map_lx((fx + x_offset) as f32);
        let y0 = self.map_ly((fy + y_offset) as f32);
        let x1 = self.map_lx((tx + x_offset) as f32);
        let y1 = self.map_ly((ty + y_offset) as f32);

        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        let half_w = (self.dst_w as f32 / self.log_w as f32).max(1.0) * 0.55;
        let nx = (-dy / len) * half_w;
        let ny = (dx / len) * half_w;

        let p0 = [self.px_to_ndc_x(x0 + nx), self.px_to_ndc_y(y0 + ny)];
        let p1 = [self.px_to_ndc_x(x0 - nx), self.px_to_ndc_y(y0 - ny)];
        let p2 = [self.px_to_ndc_x(x1 - nx), self.px_to_ndc_y(y1 - ny)];
        let p3 = [self.px_to_ndc_x(x1 + nx), self.px_to_ndc_y(y1 + ny)];
        let col = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0];
        let emissive =
            if self.in_world_pass && crate::render_cfg().shader_mode == 2 { 1.1 } else { 0.0 };
        let params = [emissive, 0.0, 1.0, if self.in_world_pass { 1.0 } else { 0.0 }];

        let start = self.verts.len() as u32;
        self.verts.extend_from_slice(&[
            QuadVertex { pos: p0, uv: [0.0, 0.0], color: col, params },
            QuadVertex { pos: p1, uv: [0.0, 1.0], color: col, params },
            QuadVertex { pos: p2, uv: [1.0, 1.0], color: col, params },
            QuadVertex { pos: p0, uv: [0.0, 0.0], color: col, params },
            QuadVertex { pos: p2, uv: [1.0, 1.0], color: col, params },
            QuadVertex { pos: p3, uv: [1.0, 0.0], color: col, params },
        ]);

        if let Some(last) = self.batches.last_mut() {
            if last.tex_key == TexKey::White
                && last.blend == BlendKind::Alpha
                && last.scissor == sc
                && last.start_vert + last.vert_count == start
            {
                last.vert_count += 6;
                return;
            }
        }
        self.batches.push(DrawBatch {
            tex_key: TexKey::White,
            blend: BlendKind::Alpha,
            scissor: sc,
            start_vert: start,
            vert_count: 6,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_pixel(
        &mut self,
        x: i32,
        y: i32,
        color565: u16,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
    ) {
        if x < clipsx || y < clipsy || x >= clipex || y >= clipey {
            return;
        }
        let [r, g, b] = upscale::rgb565_to_rgb8(color565);
        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        let px0 = self.map_lx((x + x_offset) as f32);
        let py0 = self.map_ly((y + y_offset) as f32);
        let sx = (self.dst_w as f32 / self.log_w as f32).max(1.0);
        let sy = (self.dst_h as f32 / self.log_h as f32).max(1.0);
        self.push_quad_px(
            TexKey::White,
            BlendKind::Opaque,
            sc,
            px0,
            py0,
            px0 + sx,
            py0 + sy,
            0.0,
            0.0,
            1.0,
            1.0,
            [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0],
            [0.0, 0.0, 1.0, 0.0],
        );
    }
}
