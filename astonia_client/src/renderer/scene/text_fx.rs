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
        if lx < 4.0 || lx > self.log_w as f32 - 4.0 || ly < 4.0 || ly > self.log_h as f32 - 4.0 {
            return;
        }
        plate.lx = lx;
        plate.ly = ly;
        self.world_unit_plates.push(plate);
    }

    pub(in crate::renderer) unsafe fn ensure_fonts(&mut self) {
        if !self.ttf_fonts_ready {
            // High-DPI dark-fantasy medieval serif TrueType atlases (Palatino Linotype -> Book Antiqua -> Constantia -> Georgia):
            //   0 = Body (chiseled serif regular), 1 = Label/Nameplate (serif bold),
            //   2 = Display Title (large serif bold), 3 = Micro/Keycap/Crest (compact serif bold)
            let specs: [(&str, i32, bool, f32); 4] = [
                ("Palatino", 34, false, 11.2),
                ("Palatino", 34, true, 10.6),
                ("Palatino", 42, true, 14.0),
                ("Palatino", 28, true, 9.0),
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
                    cap_top_logical: data.cap_top_logical,
                    cap_h_logical: data.cap_h_logical,
                    glyphs: data.glyphs,
                };
            }
            self.ttf_fonts_ready = true;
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
        let font_idx = if (flags & DD_SMALL) != 0 {
            3 // Crisp 8.8px sans bold micro font for labels/chips/badges
        } else if (flags & DD_BIG) != 0 {
            2
        } else {
            0
        };

        self.ensure_fonts();

        let width = {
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

        if (flags & DD_FRAME) != 0 {
            let blk = [0.0, 0.0, 0.0, 0.86];
            self.draw_ttf_run(font_idx, lx - 0.8, ly, blk, sc, bytes, true);
            self.draw_ttf_run(font_idx, lx + 0.8, ly, blk, sc, bytes, true);
            self.draw_ttf_run(font_idx, lx, ly - 0.8, blk, sc, bytes, true);
            self.draw_ttf_run(font_idx, lx, ly + 0.8, blk, sc, bytes, true);
        } else if (flags & DD_SHADE) != 0 {
            self.draw_ttf_run(font_idx, lx + 0.9, ly + 0.9, [0.0, 0.0, 0.0, 0.82], sc, bytes, true);
        }
        self.draw_ttf_run(font_idx, lx, ly, col, sc, bytes, true);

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

        self.draw_ttf_run(font_idx, lx + 0.7, ly + 0.7, [0.0, 0.0, 0.0, 0.78], sc, &tmp, true);
        self.draw_ttf_run(font_idx, lx, ly, col, sc, &tmp, true);
        font::char_dim(font_idx, c as u8)
    }

    pub fn push_speech_bubble(&mut self, speaker: &str, text: &str) {
        let sp = speaker.trim();
        let tx = text.trim();
        if sp.is_empty() || tx.is_empty() {
            return;
        }
        let now = crate::util::ticks_ms();
        let dur_ms = (3800 + tx.len() as u32 * 45).clamp(4200, 7200);
        if let Some(existing) =
            self.speech_bubbles.iter_mut().find(|b| b.speaker.eq_ignore_ascii_case(sp))
        {
            existing.text = tx.to_string();
            existing.start_ms = now;
            existing.dur_ms = dur_ms;
            return;
        }
        if self.speech_bubbles.len() >= 16 {
            self.speech_bubbles.remove(0);
        }
        self.speech_bubbles.push(SpeechBubble {
            speaker: sp.to_string(),
            text: tx.to_string(),
            start_ms: now,
            dur_ms,
        });
    }

    pub fn spawn_popup(&mut self, text: &str, r: u8, g: u8, _b: u8, scrx: i32, scry: i32) {
        if text.is_empty() {
            return;
        }
        if self.popups.is_empty() {
            self.popups.resize_with(24, Popup::default);
        }
        let now = crate::util::ticks_ms();
        let kind = if text.ends_with(" HP") && text.starts_with('-') {
            PopupKind::Damage
        } else if text.ends_with(" HP") && text.starts_with('+') {
            PopupKind::Heal
        } else if text.starts_with('+')
            && (text.ends_with('G') || text.ends_with('g') || text.ends_with('s'))
        {
            PopupKind::Gold
        } else if text.ends_with(" XP") && text.starts_with('+') {
            PopupKind::Exp
        } else {
            PopupKind::Banner
        };
        // Remap legacy neon RGBs into cohesive dark-fantasy jewel & parchment tones
        let (pr, pg, pb, dur_ms) = match kind {
            PopupKind::Damage => (244u8, 76u8, 66u8, 1250u32),
            PopupKind::Heal => (108u8, 224u8, 138u8, 1250u32),
            PopupKind::Gold => (248u8, 208u8, 92u8, 1350u32),
            PopupKind::Exp => (206u8, 224u8, 246u8, 1350u32),
            PopupKind::Banner => {
                // Keep warm gold / parchment / ember distinction for banner popups
                if r > 200 && g < 140 {
                    (244, 118, 98, 1800)
                } else if r > 200 && g > 180 {
                    (252, 220, 118, 1950)
                } else {
                    (236, 222, 186, 1700)
                }
            }
        };

        let mut slot = 0usize;
        let mut oldest = u32::MAX;
        let mut base_y = scry as f32;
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
        // Iteratively de-stack simultaneous combat/loot popups with slight horizontal fan-out
        // so rapid -HP, +XP, and +G hits never stack into an unreadable column
        let mut base_x = scrx as f32;
        if kind != PopupKind::Banner {
            for step in 0..6i32 {
                let hit = self.popups.iter().any(|p| {
                    p.active
                        && p.kind != PopupKind::Banner
                        && now.wrapping_sub(p.start_ms) < 650
                        && (p.x - base_x).abs() < 48.0
                        && (p.y - base_y).abs() < 18.0
                });
                if !hit {
                    break;
                }
                base_y -= 17.0;
                let dir = if step % 2 == 0 { 1.0 } else { -1.0 };
                base_x = scrx as f32 + dir * (10.0 + (step / 2) as f32 * 8.0);
            }
        }
        let p = &mut self.popups[slot];
        p.active = true;
        p.kind = kind;
        p.text = text.to_string();
        p.r = pr;
        p.g = pg;
        p.b = pb;
        p.x = base_x;
        p.y = base_y;
        p.start_ms = now;
        p.dur_ms = dur_ms;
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
