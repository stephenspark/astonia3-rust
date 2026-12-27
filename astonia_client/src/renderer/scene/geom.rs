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

    /// Upload a parsed `Model3DAsset` into GPU vertex/index buffers and embedded textures.
    fn upload_model3d_asset(&mut self, asset: crate::model3d::Model3DAsset) -> usize {
        use wgpu::util::DeviceExt;
        let vbuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("model3d_vbuf"),
            contents: bytemuck::cast_slice(&asset.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let ibuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("model3d_ibuf"),
            contents: bytemuck::cast_slice(&asset.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let mut textures = Vec::with_capacity(asset.textures.len());
        for t in &asset.textures {
            textures.push(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                t.width,
                t.height,
                &t.rgba,
            ));
        }
        let slot = self.gpu_models3d.len();
        self.gpu_models3d.push(GpuModel3D { asset, vbuf, ibuf, textures });
        slot
    }

    /// Lazily load and cache a standalone rigid 3D equipment prop (`assets/models/items/<kind>/model.glb`).
    fn ensure_item_model3d(&mut self, equip_kind: u8) -> Option<usize> {
        if equip_kind == 0 {
            return None;
        }
        if let Some(&cached) = self.item_models3d.get(&equip_kind) {
            return cached;
        }
        let path = Path::new("assets/models/items").join(equip_kind.to_string()).join("model.glb");
        if !path.is_file() {
            self.item_models3d.insert(equip_kind, None);
            return None;
        }
        match crate::model3d::load_item_glb_file(equip_kind, &path) {
            Ok(asset) => {
                let slot = self.upload_model3d_asset(asset);
                self.item_models3d.insert(equip_kind, Some(slot));
                Some(slot)
            }
            Err(err) => {
                crate::log_note!("model3d: failed to load item {}: {}", equip_kind, err);
                self.item_models3d.insert(equip_kind, None);
                None
            }
        }
    }

    /// Drain any background-parsed `.glb` models and upload them to `wgpu` buffers.
    fn drain_ready_models3d(&mut self) {
        let mut ready = Vec::new();
        self.model3d_loader.drain_ready(|nr, res| ready.push((nr, res)));
        for (nr, res) in ready {
            match res {
                Ok(asset) => {
                    let slot = self.upload_model3d_asset(asset);
                    self.models3d.insert(nr, Some(slot));
                }
                Err(err) => {
                    crate::log_note!("model3d: failed to load archetype {}: {}", nr, err);
                    self.models3d.insert(nr, None);
                }
            }
        }
    }

    /// Resolve a real-time 3D `.glb` character model (`raw_cspr` bespoke override first, then
    /// `archetype`, then canonical alias), queuing async background load with zero frame stall.
    fn ensure_model3d(&mut self, raw_cspr: i32, archetype: i32) -> Option<usize> {
        if !self.models3d_scanned {
            self.models3d_scanned = true;
            self.model3d_paths = crate::model3d::scan_model_paths(Path::new("assets/models/chars"));
        }
        self.drain_ready_models3d();

        let resolved_nr = if raw_cspr > 0 && self.model3d_paths.contains_key(&raw_cspr) {
            raw_cspr
        } else if self.model3d_paths.contains_key(&archetype) {
            archetype
        } else {
            crate::model3d::resolve_model_alias(archetype)
        };
        if let Some(&cached) = self.models3d.get(&resolved_nr) {
            return cached;
        }
        let path = self.model3d_paths.get(&resolved_nr)?.clone();
        self.model3d_loader.request(resolved_nr, path);
        None
    }

    /// Render a real-time 3D rigged `.glb` character directly into `scene_hdr_world` at native
    /// monitor refresh rate (60 / 120 / 144 / 240+ FPS) with frustum culling, zero-alloc skinning,
    /// continuous walk cycles, live `c1/c2/c3` dye channels, and Painter-Order Depth Slicing.
    #[allow(clippy::too_many_arguments)]
    fn draw_char_3d(
        &mut self,
        hd_char: crate::char_sheet::CharHdDraw,
        scale: u8,
        sink: i32,
        grid: i32,
        freeze: i32,
        cx: i32,
        cy: i32,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
        shade: upscale::SpriteShade,
    ) -> bool {
        if !self.in_world_pass || self.mesh3d_char_count >= 3800 {
            return false;
        }
        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        if sc[2] == 0 || sc[3] == 0 {
            return true;
        }

        // Viewport frustum cull BEFORE bone evaluation or GPU upload so off-screen NPCs inside
        // the 121x121 map diamond cost zero CPU/GPU while moving!
        let rc = crate::render_cfg();
        let zoom = rc.zoom;
        let sx = (self.dst_w as f32 / self.log_w as f32) * zoom;
        let sy = (self.dst_h as f32 / self.log_h as f32) * zoom;
        let sink_f = (sink.max(0) as f32).min(48.0);
        let foot_lx = cx as f32 + x_offset as f32 + self.next_sprite_sub_x;
        let foot_ly = (cy + 2) as f32 + y_offset as f32 + self.next_sprite_sub_y + sink_f * 0.5;
        let foot_px_x = self.map_lx(foot_lx);
        let foot_px_y = self.map_ly(foot_ly);

        let pad_x = 120.0 * sx;
        let pad_y_top = 185.0 * sy;
        let pad_y_bot = 60.0 * sy;
        let sc_x0 = sc[0] as f32;
        let sc_y0 = sc[1] as f32;
        let sc_x1 = (sc[0] + sc[2]) as f32;
        let sc_y1 = (sc[1] + sc[3]) as f32;
        if foot_px_x + pad_x < sc_x0
            || foot_px_x - pad_x > sc_x1
            || foot_px_y + pad_y_bot < sc_y0
            || foot_px_y - pad_y_top > sc_y1
        {
            self.next_highlight_kind = 0;
            self.next_sprite_sub_x = 0.0;
            self.next_sprite_sub_y = 0.0;
            return true;
        }

        let Some(model_slot) = self.ensure_model3d(hd_char.raw_cspr, hd_char.archetype) else {
            return false;
        };

        let alpha = if rc.interp_enabled != 0 { rc.subtick_alpha } else { 0.0 };
        let now_sec = self.start_time.elapsed().as_secs_f32();
        let target_yaw = crate::model3d::zdir_to_yaw(hd_char.dir as i32);
        let is_walk = hd_char.action == 1;

        let (clip_idx, clip_time, clip_dur, is_idle) = {
            let asset = &self.gpu_models3d[model_slot].asset;
            let Some((ci, range_start, range_end, is_idle)) =
                asset.pick_clip(hd_char.action as i32)
            else {
                return false;
            };
            let clip_dur = asset.clips[ci].duration.max(0.001);
            let t = if is_idle || hd_char.duration == 0 {
                let seed_sec = (hd_char.seed % 997) as f32 * 0.017;
                (now_sec + seed_sec).rem_euclid(clip_dur)
            } else {
                let fstep = (hd_char.step as f32 + alpha.clamp(0.0, 1.0)).max(0.0);
                let raw_prog = (fstep / hd_char.duration as f32).clamp(0.0, 1.0);
                let prog = (range_start + raw_prog * (range_end - range_start)).clamp(0.0, 1.0);
                prog * clip_dur
            };
            (ci, t, clip_dur, is_idle)
        };

        let is_static_corpse =
            hd_char.action == 50 && hd_char.duration > 0 && hd_char.step >= hd_char.duration;
        let (smooth_yaw, cur_clip, cur_time, prev_blend) = if is_static_corpse {
            // Static slain corpse: hold exact final fallen Death pose & facing with zero spin-in.
            (target_yaw, clip_idx, clip_dur, None)
        } else {
            self.entity_anim.update_full(
                hd_char.entity_id,
                target_yaw,
                clip_idx,
                clip_time,
                clip_dur,
                is_walk,
                is_idle,
                now_sec,
            )
        };

        let mut palette = [crate::model3d::MAT4_IDENTITY; crate::model3d::MAX_JOINTS_PER_CHAR];
        let (socket_r, socket_l) = self.gpu_models3d[model_slot]
            .asset
            .eval_blended_palette_with_sockets(cur_clip, cur_time, prev_blend, &mut palette);

        let hl_kind = self.next_highlight_kind;
        self.next_highlight_kind = 0;
        let sub_y = self.next_sprite_sub_y;
        self.next_sprite_sub_x = 0.0;
        self.next_sprite_sub_y = 0.0;

        let s = if scale == 0 { 1.0 } else { (scale as f32 / 100.0).clamp(0.25, 3.0) };
        let px_per_m = self.gpu_models3d[model_slot].asset.px_per_meter * s;
        let sink_cut_py = if sink_f > 0.5 {
            self.map_ly((cy + 2) as f32 + y_offset as f32 + sub_y - sink_f * 0.5)
        } else {
            -1.0
        };

        // Painter-Order Depth Slice: strictly front-to-back matching Astonia's isometric sort
        const MAX_SLICES: f32 = 4096.0;
        let k = self.mesh3d_char_count as f32;
        let slice_far = 1.0 - k / MAX_SLICES;
        let slice_near = 1.0 - (k + 1.0) / MAX_SLICES;
        self.mesh3d_char_count += 1;

        let joint_base = self.mesh3d_joints.len() as u32;
        self.mesh3d_joints.extend_from_slice(&palette);

        let tint = crate::char_sheet::compute_char_tint(shade, freeze, grid);
        let hit_flash = super::update_entity_hit_flash(
            &mut self.entity_hit_flash,
            hd_char.entity_id,
            hd_char.health,
            is_static_corpse,
            now_sec,
        );
        let flash_boost = hit_flash * 0.36;
        let flash_em = [hit_flash * 1.25, hit_flash * 0.32, hit_flash * 0.22];
        let dye1 = crate::model3d::decode_irgb_dye(hd_char.c1);
        let dye2 = crate::model3d::decode_irgb_dye(hd_char.c2);
        let dye3 = crate::model3d::decode_irgb_dye(hd_char.c3);
        let uw = if rc.underwater_flag != 0 { 1.0 } else { 0.0 };
        let first_draw_idx = self.mesh3d_draws.len() as u32;

        let prims = &self.gpu_models3d[model_slot].asset.primitives;
        for prim in prims {
            let m = &prim.material;
            let dye = match m.dye_channel {
                1 => dye1,
                2 => dye2,
                3 => dye3,
                _ => None,
            };
            let (br, bg, bb) = if let Some([r, g, b]) = dye {
                (r, g, b)
            } else {
                (m.base_color[0], m.base_color[1], m.base_color[2])
            };
            self.mesh3d_draws.push(Mesh3DDrawGpu {
                foot_ppm: [foot_px_x, foot_px_y, px_per_m * sx, px_per_m * sy],
                yaw_depth_joint: [smooth_yaw, slice_near, slice_far, joint_base as f32],
                base_tint: [
                    (br * tint[0] + flash_boost).min(1.5),
                    (bg * tint[1] + flash_boost * 0.62).min(1.5),
                    (bb * tint[2] + flash_boost * 0.55).min(1.5),
                    m.base_color[3] * tint[3],
                ],
                emissive_sink: [
                    m.emissive[0] + flash_em[0],
                    m.emissive[1] + flash_em[1],
                    m.emissive[2] + flash_em[2],
                    sink_cut_py,
                ],
                pbr_flags: [m.metallic, m.roughness, hl_kind as f32, uw],
            });
        }

        let call_idx = self.mesh3d_calls.len();
        self.mesh3d_calls.push(Mesh3DCall { model_slot, first_draw_idx, scissor: sc });
        self.batches.push(DrawBatch {
            tex_key: TexKey::Mesh3D(call_idx),
            blend: BlendKind::Alpha,
            scissor: sc,
            start_vert: 0,
            vert_count: 0,
        });

        // Attach live equipped right-hand / left-hand 3D props onto the animated `weapon.R` /
        // `weapon.L` bone sockets inside the exact same Painter-Order Depth Slice!
        for (eq_kind, sock_opt) in
            [(hd_char.rhand_equip, socket_r), (hd_char.lhand_equip, socket_l)]
        {
            let Some(sock_mat) = sock_opt else { continue };
            let Some(item_slot) = self.ensure_item_model3d(eq_kind) else { continue };
            let item_joint_base = self.mesh3d_joints.len() as u32;
            self.mesh3d_joints.push(sock_mat);
            let item_first_draw = self.mesh3d_draws.len() as u32;
            let item_prims = &self.gpu_models3d[item_slot].asset.primitives;
            for prim in item_prims {
                let m = &prim.material;
                self.mesh3d_draws.push(Mesh3DDrawGpu {
                    foot_ppm: [foot_px_x, foot_px_y, px_per_m * sx, px_per_m * sy],
                    yaw_depth_joint: [smooth_yaw, slice_near, slice_far, item_joint_base as f32],
                    base_tint: [
                        m.base_color[0] * tint[0],
                        m.base_color[1] * tint[1],
                        m.base_color[2] * tint[2],
                        m.base_color[3] * tint[3],
                    ],
                    emissive_sink: [m.emissive[0], m.emissive[1], m.emissive[2], sink_cut_py],
                    pbr_flags: [m.metallic, m.roughness, hl_kind as f32, uw],
                });
            }
            let icall = self.mesh3d_calls.len();
            self.mesh3d_calls.push(Mesh3DCall {
                model_slot: item_slot,
                first_draw_idx: item_first_draw,
                scissor: sc,
            });
            self.batches.push(DrawBatch {
                tex_key: TexKey::Mesh3D(icall),
                blend: BlendKind::Alpha,
                scissor: sc,
                start_vert: 0,
                vert_count: 0,
            });
        }
        true
    }

    /// Render a real-time 3D `.glb` model or variable-frame HD character sprite sheet if available.
    /// Returns `true` if drawn; returns `false` to fall back cleanly to legacy `.pak` sprites
    /// without consuming `next_highlight_kind` or `next_sprite_sub_x/y`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_char_sheet(
        &mut self,
        hd_char: crate::char_sheet::CharHdDraw,
        scale: u8,
        sink: i32,
        grid: i32,
        freeze: i32,
        cx: i32,
        cy: i32,
        x_offset: i32,
        y_offset: i32,
        clipsx: i32,
        clipsy: i32,
        clipex: i32,
        clipey: i32,
        shade: upscale::SpriteShade,
    ) -> bool {
        let rc = crate::render_cfg();
        if rc.sprites_enabled == 0 || hd_char.archetype <= 0 {
            return false;
        }
        // Prefer real-time 3D skeletal .glb rendering (120/144/240+ FPS GPU skinning) when present!
        if self.draw_char_3d(
            hd_char, scale, sink, grid, freeze, cx, cy, x_offset, y_offset, clipsx, clipsy, clipex,
            clipey, shade,
        ) {
            return true;
        }

        // Non-blockingly upload any freshly decoded character sprite sheets from the worker thread.
        let device = &self.device;
        let queue = &self.queue;
        let tex_bgl = &self.tex_bgl;
        let sampler_linear = &self.sampler_linear;
        let sampler_nearest = &self.sampler_nearest;
        let sheet_tex = &mut self.char_sheet_tex;
        self.char_sheets.drain_ready(|w, h, rgba| {
            let tex = Self::upload_rgba_tex(
                device,
                queue,
                tex_bgl,
                sampler_linear,
                sampler_nearest,
                w,
                h,
                rgba,
            );
            let idx = sheet_tex.len();
            sheet_tex.push(tex);
            idx
        });

        let alpha = if rc.interp_enabled != 0 { rc.subtick_alpha } else { 0.0 };
        let time_sec = self.start_time.elapsed().as_secs_f32();
        let resolved = {
            let Some(manifest) = self.char_sheets.manifest(hd_char.archetype) else {
                return false;
            };
            let Some(frame) = manifest.resolve_frame(
                hd_char.action as i32,
                hd_char.dir as i32,
                hd_char.step as i32,
                hd_char.duration as i32,
                alpha,
                time_sec,
                hd_char.seed as u32,
            ) else {
                return false;
            };
            (
                frame.file.to_string(),
                frame.row,
                frame.frame,
                frame.frame_w,
                frame.frame_h,
                manifest.display_w,
                manifest.display_h,
                manifest.foot_x,
                manifest.foot_y,
            )
        };

        let (file, row, frame, frame_w, frame_h, disp_w, disp_h, foot_x, foot_y) = resolved;
        let Some((tex_idx, sheet_w, sheet_h)) =
            self.char_sheets.get_or_request(hd_char.archetype, &file)
        else {
            return false;
        };

        let hl_kind = self.next_highlight_kind;
        self.next_highlight_kind = 0;
        let sub_x = self.next_sprite_sub_x;
        let sub_y = self.next_sprite_sub_y;
        self.next_sprite_sub_x = 0.0;
        self.next_sprite_sub_y = 0.0;

        let s = if scale == 0 { 1.0 } else { (scale as f32 / 100.0).clamp(0.25, 3.0) };
        let dw = disp_w * s;
        let dh = disp_h * s;
        let sink_f = (sink.max(0) as f32).min(dh * 0.65);
        let clipped_dh = (dh - sink_f).max(1.0);

        let lx0 = cx as f32 - dw * foot_x + x_offset as f32 + sub_x;
        let ly0 = (cy + 2) as f32 - dh * foot_y + sink_f * 0.5 + y_offset as f32 + sub_y;
        let lx1 = lx0 + dw;
        let ly1 = ly0 + clipped_dh;

        let [u0, v0, u1, v1_full] =
            crate::char_sheet::compute_sheet_uv(row, frame, frame_w, frame_h, sheet_w, sheet_h);
        let v1 = v0 + (v1_full - v0) * (clipped_dh / dh);

        let sc = self.compute_scissor(clipsx, clipsy, clipex, clipey, x_offset, y_offset);
        let px0 = self.map_lx(lx0);
        let py0 = self.map_ly(ly0);
        let px1 = self.map_lx(lx1);
        let py1 = self.map_ly(ly1);

        let is_world = if self.in_world_pass { 1.0 } else { 0.0 };
        let emissive = if self.in_world_pass && rc.shader_mode == 2 { 0.78 } else { 0.0 };
        let env_mode = if self.in_world_pass && rc.underwater_flag != 0 { 4.0 } else { 0.0 };
        let color = crate::char_sheet::compute_char_tint(shade, freeze, grid);
        let params = [emissive, env_mode, hl_kind as f32, is_world];

        self.push_quad_px(
            TexKey::CharSheet(tex_idx),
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
            color,
            params,
        );
        true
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
