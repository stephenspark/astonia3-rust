//! World pass, camera/RT grid, dynamic lighting, particles, spell geometry, primitives, text, and popups.
//! Extracted from `renderer.rs`.

mod geom;
mod text_fx;

use super::*;

impl WgpuRenderer {
    pub fn set_viewport(&mut self, x: i32, y: i32, w: i32, h: i32, log_w: i32, log_h: i32) {
        self.dst_x = x;
        self.dst_y = y;
        self.dst_w = w.max(1);
        self.dst_h = h.max(1);
        self.log_w = log_w.max(1);
        self.log_h = log_h.max(1);
    }

    pub fn begin_world_pass(&mut self, x_offset: i32, y_offset: i32) {
        self.in_world_pass = true;
        self.world_x_offset = x_offset;
        self.world_y_offset = y_offset;
        self.world_batch_end = 0;
        self.frame_lights.clear();
        self.frame_heat_zones.clear();
        self.water_verts.clear();
        self.water_batches.clear();
        self.overlay_verts.clear();
        self.overlay_batches.clear();
        self.minimap_dots.clear();
        self.next_highlight_kind = 0;
    }

    pub fn end_world_pass(&mut self) {
        self.world_batch_end = self.batches.len();
        self.in_world_pass = false;
        self.next_highlight_kind = 0;
    }

    pub fn set_cam_subpixel(&mut self, fx: f32, fy: f32) {
        self.cam_sub_x = fx;
        self.cam_sub_y = fy;
    }

    pub fn set_cam_world_pos(&mut self, wx: f32, wy: f32) {
        self.cam_world_x = wx;
        self.cam_world_y = wy;
    }

    pub fn update_rt_grid(
        &mut self,
        rgba: &[u8],
        size: (usize, usize),
        map_ox: f32,
        map_oy: f32,
        origin_x: i32,
        origin_y: i32,
    ) {
        let (w, h) = size;
        let expected = (RT_GRID_W * RT_GRID_H * 4) as usize;
        if w == RT_GRID_W as usize && h == RT_GRID_H as usize && rgba.len() >= expected {
            self.rt_grid_cpu[..expected].copy_from_slice(&rgba[..expected]);
            self.rt_grid_dirty = true;
            crate::audio::update_rt_occlusion_grid(&self.rt_grid_cpu, self.tuning.audio_occlusion);
        }
        self.rt_map_ox = map_ox;
        self.rt_map_oy = map_oy;
        if self.rt_origin_init {
            self.rt_tile_dx = (origin_x - self.rt_prev_origin_x) as f32;
            self.rt_tile_dy = (origin_y - self.rt_prev_origin_y) as f32;
        } else {
            self.rt_origin_init = true;
            self.rt_tile_dx = 0.0;
            self.rt_tile_dy = 0.0;
        }
        self.rt_prev_origin_x = origin_x;
        self.rt_prev_origin_y = origin_y;
    }

    pub fn set_environment(&mut self, indoor: bool, hour: i32) {
        self.is_indoor = indoor;
        self.env_hour = hour.rem_euclid(24);
        self.is_night = !(6..20).contains(&self.env_hour);
        crate::audio::set_env_mood(indoor, self.is_night);
    }

    pub fn set_player_status(
        &mut self,
        hp_pct: f32,
        _mana_pct: f32,
        _shield_pct: f32,
        frozen: bool,
    ) {
        self.player_hp_pct = hp_pct.clamp(0.0, 1.0);
        self.player_frozen = frozen;
    }

    pub fn set_sprite_highlight(&mut self, kind: i32) {
        self.next_highlight_kind = kind.clamp(0, 4);
    }

    pub fn set_next_sprite_subpixel(&mut self, fx: f32, fy: f32) {
        self.next_sprite_sub_x = fx;
        self.next_sprite_sub_y = fy;
    }

    pub fn set_next_ui_icon_box(&mut self, cx: f32, cy: f32, size: f32) {
        self.next_ui_icon_box = Some((cx, cy, size));
    }

    pub fn trigger_shake(&mut self, intensity: f32) {
        if self.tuning.distortion_fx {
            self.shake_mag = (self.shake_mag + intensity).min(14.0);
        }
    }

    pub fn add_distortion(
        &mut self,
        scrx: f32,
        scry: f32,
        x_offset: i32,
        radius_logical: f32,
        strength: f32,
        kind: i32,
    ) {
        if !self.tuning.distortion_fx {
            return;
        }
        if kind == 0 {
            // Persistent expanding blast shockwave anchored in world space
            let piv_x = self.zoom_pivot_x();
            let piv_y = self.zoom_pivot_y();
            let wx = (scrx + x_offset as f32 + self.cam_sub_x) - piv_x + self.cam_world_x;
            let wy =
                (scry + self.world_y_offset as f32 + self.cam_sub_y) - piv_y + self.cam_world_y;
            let now = self.start_time.elapsed().as_secs_f32();
            if self.shockwaves.len() >= MAX_DISTORTIONS {
                self.shockwaves.remove(0);
            }
            self.shockwaves.push(ActiveShockwave {
                wx,
                wy,
                radius_logical: radius_logical.max(24.0),
                start_sec: now,
                duration: 0.42,
                strength: strength.clamp(0.1, 2.0),
            });
        } else if self.frame_heat_zones.len() < MAX_DISTORTIONS {
            // Per-frame rising thermal heat-haze zone (lava/fireball)
            let px = self.map_lx(scrx + x_offset as f32);
            let py = self.map_ly(scry + self.world_y_offset as f32);
            let uv_x = px / self.targets.width.max(1) as f32;
            let uv_y = py / self.targets.height.max(1) as f32;
            let zoom = crate::render_cfg().zoom;
            let rad_px = radius_logical * (self.dst_w as f32 / self.log_w as f32) * zoom;
            let rad_uv = rad_px / self.targets.width.max(1) as f32;
            self.frame_heat_zones.push((uv_x, uv_y, rad_uv, strength.clamp(0.1, 2.0)));
        }
    }

    pub fn clear_minimap_dots(&mut self) {
        self.minimap_dots.clear();
    }

    pub fn add_minimap_dot(&mut self, gx: i32, gy: i32, kind: u8) {
        if gx >= 0
            && gx < RT_GRID_W as i32
            && gy >= 0
            && gy < RT_GRID_H as i32
            && self.minimap_dots.len() < 256
        {
            self.minimap_dots.push(MinimapDot { gx, gy, kind });
        }
    }

    pub fn toggle_minimap(&mut self) {
        self.tuning.show_minimap = !self.tuning.show_minimap;
    }

    pub fn toggle_photo_mode(&mut self) {
        self.tuning.photo_mode = !self.tuning.photo_mode;
        if self.tuning.photo_mode {
            self.spawn_popup(
                "Photo Mode ON (Ctrl+P to exit)",
                140,
                230,
                255,
                self.log_w / 2 - 90,
                42,
            );
        }
    }

    pub fn record_rpg_gain(&mut self, _exp_delta: i32, _gold_delta: i32) {}

    #[allow(clippy::too_many_arguments)]
    pub fn add_point_light(
        &mut self,
        scrx: f32,
        scry: f32,
        x_offset: i32,
        radius_logical: f32,
        r: f32,
        g: f32,
        b: f32,
        intensity: f32,
        flicker: f32,
    ) {
        if self.frame_lights.len() >= MAX_POINT_LIGHTS {
            return;
        }
        let t = self.start_time.elapsed().as_secs_f32();
        let flick = if flicker > 0.0 {
            1.0 + (t * 9.5 + scrx * 0.13 + scry * 0.07).sin() * (0.08 * flicker)
                + (t * 17.3 + scrx * 0.29).cos() * (0.05 * flicker)
        } else {
            1.0
        };

        let px = self.map_lx(scrx + x_offset as f32);
        let py = self.map_ly(scry + self.world_y_offset as f32);
        let zoom = crate::render_cfg().zoom;
        let scale = (self.dst_w as f32 / self.log_w as f32) * zoom;
        let rad_px = (radius_logical * scale).max(8.0);

        self.frame_lights.push(PointLightGpu {
            pos_radius: [px, py, rad_px, intensity * flick],
            color_pad: [r, g, b, 0.0],
        });

        // Also stamp dynamic spell/lantern light into tile-space RT emissive grid so it casts multi-bounce GI!
        let rx = (scrx - self.rt_map_ox) * 0.05;
        let ry = (scry - self.rt_map_oy + 10.0) * 0.10;
        let tx = (0.5 * (ry + rx)).floor() as i32;
        let ty = (0.5 * (ry - rx)).floor() as i32;
        if tx >= 0 && tx < RT_GRID_W as i32 && ty >= 0 && ty < RT_GRID_H as i32 {
            let idx = ((ty as u32 * RT_GRID_W + tx as u32) * 4) as usize;
            let boost = (intensity * flick).clamp(0.0, 1.5);
            let er = (r * boost * 255.0).clamp(0.0, 255.0) as u8;
            let eg = (g * boost * 255.0).clamp(0.0, 255.0) as u8;
            let eb = (b * boost * 255.0).clamp(0.0, 255.0) as u8;
            self.rt_grid_cpu[idx] = self.rt_grid_cpu[idx].saturating_add(er);
            self.rt_grid_cpu[idx + 1] = self.rt_grid_cpu[idx + 1].saturating_add(eg);
            self.rt_grid_cpu[idx + 2] = self.rt_grid_cpu[idx + 2].saturating_add(eb);
            self.rt_grid_dirty = true;
        }
    }

    pub fn spawn_particles(
        &mut self,
        scrx: f32,
        scry: f32,
        x_offset: i32,
        rgb: [f32; 3],
        count: usize,
    ) {
        let piv_x = self.zoom_pivot_x();
        let piv_y = self.zoom_pivot_y();
        let wx = (scrx + x_offset as f32 + self.cam_sub_x) - piv_x + self.cam_world_x;
        let wy = (scry + self.world_y_offset as f32 + self.cam_sub_y) - piv_y + self.cam_world_y;
        self.particles.spawn_burst(wx, wy, rgb, count, 62.0);
    }

    /// Draw an oriented HDR glowing plasma segment (mode 6) used by procedural GPU lightning
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn push_beam_segment_px(
        &mut self,
        sc: [u32; 4],
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        half_w: f32,
        color: [f32; 4],
    ) {
        if sc[2] == 0 || sc[3] == 0 {
            return;
        }
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt().max(0.5);
        let nx = (-dy / len) * half_w;
        let ny = (dx / len) * half_w;

        let p00 = [self.px_to_ndc_x(x0 - nx), self.px_to_ndc_y(y0 - ny)];
        let p01 = [self.px_to_ndc_x(x0 + nx), self.px_to_ndc_y(y0 + ny)];
        let p10 = [self.px_to_ndc_x(x1 - nx), self.px_to_ndc_y(y1 - ny)];
        let p11 = [self.px_to_ndc_x(x1 + nx), self.px_to_ndc_y(y1 + ny)];
        let params = [1.4, 6.0, 0.0, 1.0]; // mode 6 = HDR lightning beam

        let start = self.verts.len() as u32;
        self.verts.extend_from_slice(&[
            QuadVertex { pos: p00, uv: [0.0, 0.0], color, params },
            QuadVertex { pos: p10, uv: [1.0, 0.0], color, params },
            QuadVertex { pos: p11, uv: [1.0, 1.0], color, params },
            QuadVertex { pos: p00, uv: [0.0, 0.0], color, params },
            QuadVertex { pos: p11, uv: [1.0, 1.0], color, params },
            QuadVertex { pos: p01, uv: [0.0, 1.0], color, params },
        ]);

        if let Some(last) = self.batches.last_mut() {
            if last.tex_key == TexKey::White
                && last.blend == BlendKind::Additive
                && last.scissor == sc
                && last.start_vert + last.vert_count == start
            {
                last.vert_count += 6;
                return;
            }
        }
        self.batches.push(DrawBatch {
            tex_key: TexKey::White,
            blend: BlendKind::Additive,
            scissor: sc,
            start_vert: start,
            vert_count: 6,
        });
    }

    /// HDR Procedural Branching GPU Lightning Bolt (replaces legacy pixel-loop dd_display_strike)
    #[allow(clippy::too_many_arguments)]
    pub fn draw_lightning(
        &mut self,
        fx: f32,
        fy: f32,
        tx: f32,
        ty: f32,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
    ) {
        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        let p0x = self.map_lx(fx + x_offset as f32);
        let p0y = self.map_ly(fy + y_offset as f32);
        let p1x = self.map_lx(tx + x_offset as f32);
        let p1y = self.map_ly(ty + y_offset as f32);

        let dx = p1x - p0x;
        let dy = p1y - p0y;
        let len = (dx * dx + dy * dy).sqrt().max(1.0);
        let perp_x = -dy / len;
        let perp_y = dx / len;

        let t_quant = (self.start_time.elapsed().as_secs_f32() * 28.0).floor();
        let segs = 7usize;
        let mut pts = [(0.0f32, 0.0f32); 8];
        pts[0] = (p0x, p0y);
        pts[segs] = (p1x, p1y);
        for (i, pt) in pts.iter_mut().enumerate().take(segs).skip(1) {
            let frac = i as f32 / segs as f32;
            let env = (frac * std::f32::consts::PI).sin();
            let h = ((t_quant * 17.3 + i as f32 * 31.7 + fx * 0.13 + fy * 0.19).sin() * 43_758.547)
                .fract();
            let jitter = (h * 2.0 - 1.0) * (len * 0.16 * env);
            *pt = (p0x + dx * frac + perp_x * jitter, p0y + dy * frac + perp_y * jitter);
        }

        let scale = (self.dst_w as f32 / self.log_w as f32) * crate::render_cfg().zoom;
        let core_w = (4.6 * scale).max(2.5);
        for i in 0..segs {
            self.push_beam_segment_px(
                sc,
                pts[i].0,
                pts[i].1,
                pts[i + 1].0,
                pts[i + 1].1,
                core_w,
                [0.42, 0.84, 1.0, 0.96],
            );
            // Spawn 2 jagged sub-branches off midpoints
            if i == 2 || i == 4 {
                let sign = if i == 2 { 1.0 } else { -1.0 };
                let bx = pts[i].0 + dx * 0.24 + perp_x * (sign * len * 0.18);
                let by = pts[i].1 + dy * 0.24 + perp_y * (sign * len * 0.18);
                let mx = (pts[i].0 + bx) * 0.5 + perp_x * (-sign * len * 0.05);
                let my = (pts[i].1 + by) * 0.5 + perp_y * (-sign * len * 0.05);
                self.push_beam_segment_px(
                    sc,
                    pts[i].0,
                    pts[i].1,
                    mx,
                    my,
                    core_w * 0.55,
                    [0.35, 0.72, 1.0, 0.72],
                );
                self.push_beam_segment_px(
                    sc,
                    mx,
                    my,
                    bx,
                    by,
                    core_w * 0.42,
                    [0.30, 0.65, 1.0, 0.55],
                );
            }
        }
    }

    /// HDR Glowing Magic Pulse Ring (replaces legacy pixel-loop dd_draw_curve)
    #[allow(clippy::too_many_arguments)]
    pub fn draw_magic_ring(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        r: f32,
        g: f32,
        b: f32,
        alpha: f32,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
    ) {
        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        let rx = radius.max(6.0);
        let ry = rx * 0.66;
        let x = cx + x_offset as f32;
        let y = cy + y_offset as f32;
        let px0 = self.map_lx(x - rx);
        let py0 = self.map_ly(y - ry);
        let px1 = self.map_lx(x + rx);
        let py1 = self.map_ly(y + ry);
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
            [r, g, b, alpha],
            [1.1, 7.0, 0.0, 1.0], // mode 7 = HDR magic pulse ring
        );
    }

    /// Draw the newly generated forged-gold & emerald-cyan isometric move-target waypoint sigil.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_move_target(
        &mut self,
        cx: f32,
        cy: f32,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
    ) {
        let t = self.start_time.elapsed().as_secs_f32();
        let pulse = 0.88 + 0.12 * (t * 4.2).sin();
        let half_w = 22.0 * (0.95 + 0.05 * pulse);
        let half_h = half_w * 0.52;
        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        let x = cx + x_offset as f32;
        let y = cy + y_offset as f32;
        let px0 = self.map_lx(x - half_w);
        let py0 = self.map_ly(y - half_h);
        let px1 = self.map_lx(x + half_w);
        let py1 = self.map_ly(y + half_h);
        if self.ui_move_target.is_some() {
            self.push_quad_px(
                TexKey::UiMoveTarget,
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
                [1.0, 1.0, 1.0, 0.94 * pulse],
                [0.0, 0.0, 0.0, 0.0],
            );
            // Subtle additive glow pass so the arcane core pops cleanly on dark flagstones
            self.push_quad_px(
                TexKey::UiMoveTarget,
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
                [0.45, 0.95, 0.82, 0.34 * pulse],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_magic_ring(
                cx,
                cy,
                18.0,
                0.95,
                0.80,
                0.35,
                0.8 * pulse,
                x_offset,
                y_offset,
                clipsx,
                clipsy,
                clipex,
                clipey,
            );
        }
    }

    /// Queue crisp native-res bevelled world-space HP / Shield / Mana / Cast bars (drawn after WorldPost!)
    #[allow(clippy::too_many_arguments)]
    pub fn draw_unit_bar(
        &mut self,
        scrx: f32,
        scry: f32,
        hp_pct: f32,
        shield_pct: f32,
        mana_pct: f32,
        cast_pct: f32,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
    ) -> bool {
        if !self.tuning.native_unit_bars {
            return false;
        }
        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        if sc[2] == 0 || sc[3] == 0 {
            return true;
        }
        let cx = self.map_lx(scrx + x_offset as f32);
        let mut cy = self.map_ly(scry + y_offset as f32);
        let scale = (self.dst_w as f32 / self.log_w as f32).max(1.0);
        let bar_w = (34.0 * scale).round();
        let bar_h = (3.2 * scale).max(3.0);
        let pad = (1.0 * scale).max(1.0);
        let x0 = (cx - bar_w * 0.5).round();

        let mut push_ov = |px0: f32, py0: f32, px1: f32, py1: f32, color: [f32; 4]| {
            let nx0 = (px0 / self.targets.width.max(1) as f32) * 2.0 - 1.0;
            let ny0 = 1.0 - (py0 / self.targets.height.max(1) as f32) * 2.0;
            let nx1 = (px1 / self.targets.width.max(1) as f32) * 2.0 - 1.0;
            let ny1 = 1.0 - (py1 / self.targets.height.max(1) as f32) * 2.0;
            let params = [0.0, 0.0, 0.0, 0.0];
            let start = self.overlay_verts.len() as u32;
            self.overlay_verts.extend_from_slice(&[
                QuadVertex { pos: [nx0, ny0], uv: [0.0, 0.0], color, params },
                QuadVertex { pos: [nx1, ny0], uv: [1.0, 0.0], color, params },
                QuadVertex { pos: [nx1, ny1], uv: [1.0, 1.0], color, params },
                QuadVertex { pos: [nx0, ny0], uv: [0.0, 0.0], color, params },
                QuadVertex { pos: [nx1, ny1], uv: [1.0, 1.0], color, params },
                QuadVertex { pos: [nx0, ny1], uv: [0.0, 1.0], color, params },
            ]);
            if let Some(last) = self.overlay_batches.last_mut() {
                if last.scissor == sc && last.start_vert + last.vert_count == start {
                    last.vert_count += 6;
                    return;
                }
            }
            self.overlay_batches.push(DrawBatch {
                tex_key: TexKey::White,
                blend: BlendKind::Alpha,
                scissor: sc,
                start_vert: start,
                vert_count: 6,
            });
        };

        let mut draw_row = |frac: f32, col_hi: [f32; 4]| {
            if frac <= 0.01 {
                return;
            }
            let f = frac.clamp(0.0, 1.0);
            // Dark bevel frame
            push_ov(
                x0 - pad,
                cy - pad,
                x0 + bar_w + pad,
                cy + bar_h + pad,
                [0.04, 0.04, 0.06, 0.86],
            );
            // Subtle inner track
            push_ov(x0, cy, x0 + bar_w, cy + bar_h, [0.12, 0.12, 0.16, 0.82]);
            // Fill bar
            let fw = (bar_w * f).max(1.0);
            push_ov(x0, cy, x0 + fw, cy + bar_h, col_hi);
            // Crisp top specular highlight line
            push_ov(x0, cy, x0 + fw, cy + (bar_h * 0.35).max(1.0), [1.0, 1.0, 1.0, 0.24]);
            cy += bar_h + pad * 2.0;
        };

        // HP bar (green -> amber -> crimson)
        if hp_pct > 0.01 {
            let hp_col = if hp_pct > 0.55 {
                [0.24, 0.86, 0.34, 0.96]
            } else if hp_pct > 0.25 {
                [0.95, 0.72, 0.18, 0.96]
            } else {
                [0.94, 0.22, 0.20, 0.98]
            };
            draw_row(hp_pct, hp_col);
        }
        if shield_pct > 0.01 {
            draw_row(shield_pct, [0.88, 0.82, 0.42, 0.95]);
        }
        if mana_pct > 0.01 {
            draw_row(mana_pct, [0.24, 0.56, 0.98, 0.95]);
        }
        if cast_pct > 0.01 {
            draw_row(cast_pct, [0.95, 0.56, 0.18, 0.95]);
        }
        true
    }

    pub fn draw_shadow(
        &mut self,
        pos: [f32; 2],
        radii: [f32; 2],
        alpha: f32,
        offset: [i32; 2],
        clip: [i32; 4],
    ) {
        if !self.tuning.shadows_enabled {
            return;
        }
        let [scrx, scry] = pos;
        let [rx, ry] = radii;
        let [x_offset, y_offset] = offset;
        let [clipsx, clipsy, clipex, clipey] = clip;
        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        let cx = scrx + x_offset as f32;
        let cy = scry + y_offset as f32;
        let px0 = self.map_lx(cx - rx);
        let py0 = self.map_ly(cy - ry);
        let px1 = self.map_lx(cx + rx);
        let py1 = self.map_ly(cy + ry);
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
            [0.0, 0.0, 0.0, alpha],
            [0.0, 1.0, 0.0, 1.0], // mode 1 = soft elliptical contact shadow
        );
    }

    pub fn invalidate_sc(&mut self, sidx: usize) {
        if let Some(slot) = self.sprites.get_mut(sidx) {
            slot.atlas = None;
            slot.tex = None;
            slot.built_hd = -1;
        }
    }

    pub fn invalidate_all_sprites(&mut self) {
        self.atlas.reset();
        for slot in &mut self.sprites {
            slot.atlas = None;
            slot.tex = None;
            slot.built_hd = -1;
            slot.is_hd_square = false;
        }
    }

    pub fn clear_frame(&mut self) {
        self.verts.clear();
        self.batches.clear();
        self.water_verts.clear();
        self.water_batches.clear();
        self.overlay_verts.clear();
        self.overlay_batches.clear();
        self.world_labels.clear();
        self.world_unit_plates.clear();
        self.world_batch_end = 0;
    }
}
