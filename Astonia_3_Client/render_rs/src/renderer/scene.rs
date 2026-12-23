//! World pass, camera/RT grid, dynamic lighting, particles, spell geometry, primitives, text, and popups.
//! Extracted from `renderer.rs`.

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
            let zoom = unsafe { crate::RENDER_CFG.zoom };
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
        let zoom = unsafe { crate::RENDER_CFG.zoom };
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
    fn push_beam_segment_px(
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

        let scale = (self.dst_w as f32 / self.log_w as f32) * unsafe { crate::RENDER_CFG.zoom };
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

    #[inline]
    pub(super) fn zoom_pivot_x(&self) -> f32 {
        400.0 + self.world_x_offset as f32
    }

    #[inline]
    pub(super) fn zoom_pivot_y(&self) -> f32 {
        270.0 + self.world_y_offset as f32 * 0.5
    }

    #[inline]
    fn map_lx(&self, lx: f32) -> f32 {
        let mut x = lx;
        if self.in_world_pass {
            x += self.cam_sub_x;
            let z = unsafe { crate::RENDER_CFG.zoom };
            if (z - 1.0).abs() > 0.001 {
                let px = self.zoom_pivot_x();
                x = px + (x - px) * z;
            }
        }
        self.dst_x as f32 + x * (self.dst_w as f32 / self.log_w as f32)
    }

    #[inline]
    fn map_ly(&self, ly: f32) -> f32 {
        let mut y = ly;
        if self.in_world_pass {
            y += self.cam_sub_y;
            let z = unsafe { crate::RENDER_CFG.zoom };
            if (z - 1.0).abs() > 0.001 {
                let py = self.zoom_pivot_y();
                y = py + (y - py) * z;
            }
        }
        self.dst_y as f32 + y * (self.dst_h as f32 / self.log_h as f32)
    }

    #[inline]
    pub(super) fn map_raw_lx(&self, lx: f32) -> f32 {
        self.dst_x as f32 + lx * (self.dst_w as f32 / self.log_w as f32)
    }

    #[inline]
    pub(super) fn map_raw_ly(&self, ly: f32) -> f32 {
        self.dst_y as f32 + ly * (self.dst_h as f32 / self.log_h as f32)
    }

    #[inline]
    fn px_to_ndc_x(&self, px: f32) -> f32 {
        (px / self.config.width as f32) * 2.0 - 1.0
    }

    #[inline]
    fn px_to_ndc_y(&self, py: f32) -> f32 {
        1.0 - (py / self.config.height as f32) * 2.0
    }

    fn compute_scissor(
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

    pub(super) fn full_viewport_scissor(&self) -> [u32; 4] {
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
    pub(super) fn push_quad_px(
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
        let hd_mode = crate::RENDER_CFG.sprites_enabled;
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
            if self.in_world_pass && crate::RENDER_CFG.shader_mode == 2 { 0.78 } else { 0.0 };
        let env_mode = if self.in_world_pass {
            classify_env_sprite(sprite_id, crate::RENDER_CFG.underwater_flag != 0)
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
        let emissive = if self.in_world_pass && unsafe { crate::RENDER_CFG.shader_mode } == 2 {
            1.1
        } else {
            0.0
        };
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
        let z = unsafe { crate::RENDER_CFG.zoom };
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

    pub(super) unsafe fn ensure_fonts(&mut self) {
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
        if !self.bmp_fonts_ready && !font::DD_FONTS.fonta_shaded.is_null() {
            let bmp_ptrs: [*const font::DdFont; 9] = [
                font::fonta.as_ptr(),
                font::fontb.as_ptr(),
                font::fontc.as_ptr(),
                font::DD_FONTS.fonta_shaded,
                font::DD_FONTS.fontb_shaded,
                font::DD_FONTS.fontc_shaded,
                font::DD_FONTS.fonta_framed,
                font::DD_FONTS.fontb_framed,
                font::DD_FONTS.fontc_framed,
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
    unsafe fn draw_bmp_run(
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
    unsafe fn draw_ttf_run(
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
    pub(super) fn draw_ui_ttf_run(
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
        let use_ttf = crate::RENDER_CFG.fonts_enabled != 0 || crate::RENDER_CFG.modern_hud != 0;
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

        if crate::RENDER_CFG.fonts_enabled != 0 || crate::RENDER_CFG.modern_hud != 0 {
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
