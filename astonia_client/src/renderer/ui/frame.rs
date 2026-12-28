//! Frame presentation, multi-pass wgpu submission, and headless screenshot capture.

use crate::renderer::*;

impl WgpuRenderer {
    pub fn request_screenshot(&mut self, path: String) {
        self.pending_shot = Some(path);
    }

    pub fn begin_cursor_item(&mut self) {
        self.citem_batch_start = Some(self.batches.len());
    }

    pub fn end_cursor_item(&mut self) {
        if let Some(start) = self.citem_batch_start.take() {
            let end = self.batches.len();
            if end > start {
                self.citem_batch_range = Some((start, end));
            }
        }
    }

    pub unsafe fn present(&mut self) {
        self.update_fps();
        self.render_popups_and_overlay();
        // Promote held cursor item batches strictly to the very top of the UI pass so
        // shift-clicked items never tuck behind HUD drawers, globes, or modals.
        if let Some((s, e)) = self.citem_batch_range.take()
            && s >= self.world_batch_end
            && s < e
            && e <= self.batches.len()
        {
            let tail: Vec<DrawBatch> = self.batches.drain(s..e).collect();
            self.batches.extend(tail);
        }
        self.submit_frame();
    }

    pub(super) unsafe fn submit_frame(&mut self) {
        let now_inst = Instant::now();
        let dt = now_inst.duration_since(self.last_particle_time).as_secs_f32().clamp(0.0001, 0.05);
        self.last_particle_time = now_inst;
        let time_sec = self.start_time.elapsed().as_secs_f32();
        let has_world = self.world_batch_end > 0;
        let shader_mode = crate::render_cfg().shader_mode;

        // Decay micro camera shake crisply so hits never wobble
        if self.shake_mag > 0.01 {
            self.shake_mag *= (-18.0 * dt).exp();
        } else {
            self.shake_mag = 0.0;
        }
        let shake_px_x =
            if self.shake_mag > 0.01 { (time_sec * 67.0).sin() * self.shake_mag } else { 0.0 };
        let shake_px_y = if self.shake_mag > 0.01 {
            (time_sec * 83.0 + 1.4).cos() * self.shake_mag * 0.75
        } else {
            0.0
        };

        // Compute 24-hour rotating sun / moon direction, color & outdoor time-of-day grading
        let h = self.env_hour as f32;
        let (sun_dir, sun_rgb, sun_str, tod_warmth, tod_night) =
            if self.is_indoor || !self.tuning.sun_shadows {
                ([0.7, 0.7], [1.0, 0.96, 0.88], 0.0f32, 0.0f32, 0.0f32)
            } else if (5.0..=20.0).contains(&h) {
                let frac = ((h - 5.0) / 15.0).clamp(0.0, 1.0);
                let ang = frac * std::f32::consts::PI;
                let dx = -ang.cos();
                let dy = 0.35 + 0.65 * ang.sin();
                let len = (dx * dx + dy * dy).sqrt().max(0.001);
                // Warm amber golden hour at dawn (5..8) and dusk (17..20)
                let dawn = ((8.0 - h) / 3.0).clamp(0.0, 1.0);
                let dusk = ((h - 17.0) / 3.0).clamp(0.0, 1.0);
                let warm = dawn.max(dusk);
                let rgb = [1.0, 0.96 - warm * 0.22, 0.90 - warm * 0.42];
                let str_v = 0.55 + 0.30 * (1.0 - warm * 0.35);
                ([dx / len, dy / len], rgb, str_v, warm, 0.0)
            } else {
                // Night moonlight rotating smoothly across the sky
                let nh = if h > 20.0 { h - 20.0 } else { h + 4.0 }; // 0..9
                let ang = (nh / 9.0) * std::f32::consts::PI;
                let dx = -ang.cos();
                let dy = 0.45 + 0.55 * ang.sin();
                let len = (dx * dx + dy * dy).sqrt().max(0.001);
                ([dx / len, dy / len], [0.58, 0.74, 1.0], 0.48, 0.0, 0.85)
            };

        // Upload scene uniforms (time, dynamic lights, sun/moon, moonlit tint, FX controls)
        let mut lights_arr = [PointLightGpu::zeroed(); MAX_POINT_LIGHTS];
        let lcnt = self.frame_lights.len().min(MAX_POINT_LIGHTS);
        lights_arr[..lcnt].copy_from_slice(&self.frame_lights[..lcnt]);

        let nt = self.tuning.night_tint;
        let ambient_rgb = if self.is_indoor {
            [1.0 - 0.08 * nt, 1.0 - 0.10 * nt, 1.0 + 0.06 * nt]
        } else {
            [1.0 - 0.22 * nt, 1.0 - 0.10 * nt, 1.0 + 0.28 * nt]
        };

        let rt_active =
            has_world && self.tuning.rtgi_enabled && shader_mode > 0 && self.rt_origin_init;
        let rt_gi_str =
            if rt_active { (0.95 * self.tuning.light_strength).clamp(0.0, 2.2) } else { 0.0 };
        self.rt_frame_idx = self.rt_frame_idx.wrapping_add(1);

        // Apply dynamic point-light GI stamps only when the base map grid or stamp set changed,
        // so unchanged interpolated frames skip full 121x121 GPU texture uploads.
        if self.rt_grid_dirty || self.rt_dynamic_stamps != self.rt_dynamic_stamps_prev {
            if !self.rt_grid_dirty {
                for &(idx, _, _, _) in &self.rt_dynamic_stamps_prev {
                    self.rt_grid_cpu[idx..idx + 3]
                        .copy_from_slice(&self.rt_grid_base[idx..idx + 3]);
                }
            }
            for &(idx, er, eg, eb) in &self.rt_dynamic_stamps {
                self.rt_grid_cpu[idx] = self.rt_grid_cpu[idx].saturating_add(er);
                self.rt_grid_cpu[idx + 1] = self.rt_grid_cpu[idx + 1].saturating_add(eg);
                self.rt_grid_cpu[idx + 2] = self.rt_grid_cpu[idx + 2].saturating_add(eb);
            }
            self.rt_dynamic_stamps_prev.clear();
            self.rt_dynamic_stamps_prev.extend_from_slice(&self.rt_dynamic_stamps);
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.rt_grid_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &self.rt_grid_cpu,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(RT_GRID_W * 4),
                    rows_per_image: Some(RT_GRID_H),
                },
                wgpu::Extent3d { width: RT_GRID_W, height: RT_GRID_H, depth_or_array_layers: 1 },
            );
            self.rt_grid_dirty = false;
        }

        let scene_u = SceneUniforms {
            screen_size: [self.targets.width as f32, self.targets.height as f32],
            time_sec,
            light_count: lcnt as u32,
            ambient_tint: [
                ambient_rgb[0],
                ambient_rgb[1],
                ambient_rgb[2],
                if shader_mode > 0 { self.tuning.light_strength } else { 0.0 },
            ],
            extra: [
                (self.tuning.bloom_intensity * 1.4).clamp(0.0, 1.4),
                if self.tuning.water_fx && shader_mode > 0 { 1.0 } else { 0.0 },
                rt_gi_str,
                (self.rt_frame_idx & 0xFFFF) as f32,
            ],
            vp_rect: [self.dst_x as f32, self.dst_y as f32, self.dst_w as f32, self.dst_h as f32],
            cam_iso: [
                self.log_w as f32,
                self.log_h as f32,
                self.world_x_offset as f32 + self.cam_sub_x,
                self.world_y_offset as f32 + self.cam_sub_y,
            ],
            cam_zoom: [crate::render_cfg().zoom, self.zoom_pivot_x(), self.zoom_pivot_y(), 0.0],
            map_origin: [self.rt_map_ox, self.rt_map_oy, RT_GRID_W as f32, RT_GRID_H as f32],
            rt_reproj: [
                self.rt_tile_dx,
                self.rt_tile_dy,
                if rt_active { 0.85 } else { 0.0 },
                if rt_active { 0.92 } else { 0.0 },
            ],
            env_sun: [
                sun_dir[0],
                sun_dir[1],
                if shader_mode > 0 { sun_str } else { 0.0 },
                if self.is_indoor { 1.0 } else { 0.0 },
            ],
            sun_color: [sun_rgb[0], sun_rgb[1], sun_rgb[2], h],
            fx_ctrl: [
                if shader_mode > 0 { self.tuning.normal_strength } else { 0.0 },
                if shader_mode == 2 { self.tuning.fog_strength } else { 0.0 },
                if shader_mode > 0 { self.tuning.gpu_upscale } else { 0.0 },
                self.tuning.debug_view as f32,
            ],
            world_cam: [self.cam_world_x, self.cam_world_y, shake_px_x, shake_px_y],
            lights: lights_arr,
        };
        self.queue.write_buffer(&self.u_scene, 0, bytemuck::bytes_of(&scene_u));

        // Update GPU Compute Particle & Weather simulation uniforms + flush newly spawned bursts
        let part_active = has_world
            && shader_mode > 0
            && (self.tuning.particles_enabled || self.tuning.weather_mode > 0);
        if part_active {
            self.particles.flush_to_gpu(&self.queue, &self.part_buf);
            let wind = (time_sec * 0.45).sin() * 24.0;
            let psim = ParticleSimUniforms {
                cam_dt: [self.cam_world_x, self.cam_world_y, dt, time_sec],
                view_env: [
                    self.log_w as f32,
                    self.log_h as f32,
                    if self.is_indoor { 1.0 } else { 0.0 },
                    if self.is_night { 1.0 } else { 0.0 },
                ],
                weather_cfg: [
                    self.tuning.weather_mode as f32,
                    self.tuning.weather_intensity,
                    if self.tuning.particles_enabled { 1.0 } else { 0.0 },
                    (self.rt_frame_idx & 0xFFFF) as f32,
                ],
                grid_origin: [self.rt_map_ox, self.rt_map_oy, RT_GRID_W as f32, RT_GRID_H as f32],
                cam_iso_zoom: [
                    self.world_x_offset as f32 + self.cam_sub_x,
                    self.world_y_offset as f32 + self.cam_sub_y,
                    crate::render_cfg().zoom,
                    self.zoom_pivot_x(),
                ],
                vp_rect: [
                    self.dst_x as f32,
                    self.dst_y as f32,
                    self.dst_w as f32,
                    self.dst_h as f32,
                ],
                extra: [
                    self.zoom_pivot_y(),
                    self.targets.width as f32,
                    self.targets.height as f32,
                    wind,
                ],
            };
            self.queue.write_buffer(&self.u_part_sim, 0, bytemuck::bytes_of(&psim));
        }

        // Pack active expanding shockwaves & heat-haze zones into WorldPostParams
        self.shockwaves.retain(|sw| (time_sec - sw.start_sec) < sw.duration);
        let mut dist_arr = [DistortionZoneGpu::zeroed(); MAX_DISTORTIONS];
        let mut dcnt = 0usize;
        if self.tuning.distortion_fx && has_world && shader_mode == 2 {
            let aspect = self.targets.width as f32 / self.targets.height.max(1) as f32;
            let piv_x = self.zoom_pivot_x();
            let piv_y = self.zoom_pivot_y();
            let z = crate::render_cfg().zoom;
            let scale_x = self.dst_w as f32 / self.log_w.max(1) as f32;
            let scale_y = self.dst_h as f32 / self.log_h.max(1) as f32;
            for sw in &self.shockwaves {
                if dcnt >= MAX_DISTORTIONS {
                    break;
                }
                let prog = ((time_sec - sw.start_sec) / sw.duration).clamp(0.0, 1.0);
                let lx = piv_x + (sw.wx - self.cam_world_x) * z;
                let ly = piv_y + (sw.wy - self.cam_world_y) * z;
                let px = self.dst_x as f32 + lx * scale_x;
                let py = self.dst_y as f32 + ly * scale_y;
                let uv_x = px / self.targets.width.max(1) as f32;
                let uv_y = py / self.targets.height.max(1) as f32;
                let rad_uv = (sw.radius_logical * scale_x * z) / self.targets.width.max(1) as f32;
                dist_arr[dcnt] = DistortionZoneGpu {
                    pos_rad_prog: [uv_x, uv_y, rad_uv, prog],
                    str_kind: [sw.strength, 0.0, aspect, 0.0],
                };
                dcnt += 1;
            }
            for &(uv_x, uv_y, rad_uv, str_v) in &self.frame_heat_zones {
                if dcnt >= MAX_DISTORTIONS {
                    break;
                }
                dist_arr[dcnt] = DistortionZoneGpu {
                    pos_rad_prog: [uv_x, uv_y, rad_uv, 0.0],
                    str_kind: [str_v, 1.0, aspect, 0.0],
                };
                dcnt += 1;
            }
        }

        let effective_dof = if self.tuning.photo_mode {
            self.tuning.dof_strength.max(0.68)
        } else if shader_mode == 2 {
            self.tuning.dof_strength
        } else {
            0.0
        };
        let low_hp_pulse = if self.player_hp_pct < 0.28 {
            ((0.28 - self.player_hp_pct) / 0.28).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let wp_u = WorldPostParams {
            texel_time: [
                1.0 / self.targets.width.max(1) as f32,
                1.0 / self.targets.height.max(1) as f32,
                time_sec,
                dcnt as f32,
            ],
            dof_cfg: [
                effective_dof,
                (self.zoom_pivot_y() / self.log_h.max(1) as f32).clamp(0.25, 0.70),
                0.14,
                self.tuning.debug_view as f32,
            ],
            status_fx: [
                low_hp_pulse,
                if self.player_frozen { 0.85 } else { 0.0 },
                tod_warmth,
                tod_night,
            ],
            vp_rect: [self.dst_x as f32, self.dst_y as f32, self.dst_w as f32, self.dst_h as f32],
            cam_iso: [
                self.log_w as f32,
                self.log_h as f32,
                self.world_x_offset as f32 + self.cam_sub_x,
                self.world_y_offset as f32 + self.cam_sub_y,
            ],
            cam_zoom: [
                crate::render_cfg().zoom,
                self.zoom_pivot_x(),
                self.zoom_pivot_y(),
                if self.is_indoor { 1.0 } else { 0.0 },
            ],
            map_origin: [self.rt_map_ox, self.rt_map_oy, RT_GRID_W as f32, RT_GRID_H as f32],
            distortions: dist_arr,
        };
        self.queue.write_buffer(&self.targets.u_world_post, 0, bytemuck::bytes_of(&wp_u));

        self.last_batch_count = self.batches.len();

        // Grow GPU vertex buffers if needed
        if self.verts.len() > self.vbuf_cap {
            self.vbuf_cap = self.verts.len().next_power_of_two();
            self.vbuf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("quad_vbuf"),
                size: (self.vbuf_cap * std::mem::size_of::<QuadVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !self.verts.is_empty() {
            self.queue.write_buffer(&self.vbuf, 0, bytemuck::cast_slice(&self.verts));
        }

        if self.water_verts.len() > self.water_vbuf_cap {
            self.water_vbuf_cap = self.water_verts.len().next_power_of_two();
            self.water_vbuf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("water_vbuf"),
                size: (self.water_vbuf_cap * std::mem::size_of::<QuadVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !self.water_verts.is_empty() {
            self.queue.write_buffer(&self.water_vbuf, 0, bytemuck::cast_slice(&self.water_verts));
        }

        // Grow & upload real-time 3D skinned character draw/joint storage buffers if active
        if !self.mesh3d_draws.is_empty() {
            let mut rebuild_bg = false;
            if self.mesh3d_draws.len() > self.mesh3d_draw_cap {
                self.mesh3d_draw_cap = self.mesh3d_draws.len().next_power_of_two();
                self.mesh3d_draw_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("mesh3d_draw_buf"),
                    size: (self.mesh3d_draw_cap * std::mem::size_of::<Mesh3DDrawGpu>()) as u64,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                rebuild_bg = true;
            }
            if self.mesh3d_joints.len() > self.mesh3d_joint_cap {
                self.mesh3d_joint_cap = self.mesh3d_joints.len().next_power_of_two();
                self.mesh3d_joint_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("mesh3d_joint_buf"),
                    size: (self.mesh3d_joint_cap * std::mem::size_of::<crate::model3d::Mat4>())
                        as u64,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                rebuild_bg = true;
            }
            if rebuild_bg {
                self.bg_mesh3d = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("bg_mesh3d"),
                    layout: &self.mesh3d_bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.mesh3d_draw_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: self.mesh3d_joint_buf.as_entire_binding(),
                        },
                    ],
                });
            }
            self.queue.write_buffer(
                &self.mesh3d_draw_buf,
                0,
                bytemuck::cast_slice(&self.mesh3d_draws),
            );
            self.queue.write_buffer(
                &self.mesh3d_joint_buf,
                0,
                bytemuck::cast_slice(&self.mesh3d_joints),
            );
            if self.rt_frame_idx.is_multiple_of(240) {
                self.entity_anim.prune(time_sec);
                self.entity_hit_flash.retain(|_, st| time_sec - st.last_seen <= 12.0);
            }
        }

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) => f,
            wgpu::CurrentSurfaceTexture::Suboptimal(f) => {
                self.surface.configure(&self.device, &self.config);
                f
            }
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                self.clear_frame();
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => {
                self.clear_frame();
                return;
            }
        };
        let swap_view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());

        let use_bloom = shader_mode == 2 && self.tuning.bloom_intensity > 0.005;
        let cas_sharp = if shader_mode >= 1 { self.tuning.cas_sharpness } else { 0.0 };
        let bloom_int = if use_bloom { self.tuning.bloom_intensity } else { 0.0 };
        let vig = if shader_mode == 2 { 0.14 } else { 0.0 };
        let hdr_active =
            if self.tuning.hdr_output && self.hdr_format_opt.is_some() { 1.0 } else { 0.0 };

        let p_base = PostParams {
            texel_size: [1.0 / self.targets.width as f32, 1.0 / self.targets.height as f32],
            direction: [0.0, 0.0],
            bloom_intensity: bloom_int,
            cas_sharpness: cas_sharp,
            vignette_strength: vig,
            bloom_threshold: 1.18,
            extra_flags: [1.0, self.tuning.debug_view as f32, hdr_active, time_sec],
        };
        self.queue.write_buffer(&self.targets.u_extract, 0, bytemuck::bytes_of(&p_base));
        self.queue.write_buffer(&self.targets.u_composite, 0, bytemuck::bytes_of(&p_base));

        for lvl in 0..3 {
            let (sw, sh) = self.targets.mip_sizes[lvl];
            let p_d = PostParams {
                texel_size: [1.0 / sw.max(1) as f32, 1.0 / sh.max(1) as f32],
                extra_flags: [1.0, 0.0, 0.0, time_sec],
                ..p_base
            };
            self.queue.write_buffer(&self.targets.u_down[lvl], 0, bytemuck::bytes_of(&p_d));

            let (uw, uh) = self.targets.mip_sizes[3 - lvl];
            let p_u = PostParams {
                texel_size: [1.0 / uw.max(1) as f32, 1.0 / uh.max(1) as f32],
                extra_flags: [1.25, 0.0, 0.0, time_sec],
                ..p_base
            };
            self.queue.write_buffer(&self.targets.u_up[lvl], 0, bytemuck::bytes_of(&p_u));
        }

        let p_frost = PostParams {
            texel_size: [
                2.5 / self.targets.width.max(1) as f32,
                2.5 / self.targets.height.max(1) as f32,
            ],
            extra_flags: [1.8, 0.0, 0.0, time_sec],
            ..p_base
        };
        self.queue.write_buffer(&self.targets.u_frost, 0, bytemuck::bytes_of(&p_frost));

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("astonia_frame"),
        });

        // Pass 0a: GPU Compute Particles & Roof-Aware Weather (4,096 slots)
        if part_active {
            let mut cp = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("cs_particles_pass"),
                timestamp_writes: None,
            });
            cp.set_pipeline(&self.pipes.cs_particles);
            cp.set_bind_group(0, &self.bg_part_cs, &[]);
            cp.dispatch_workgroups((MAX_GPU_PARTICLES as u32) / 64, 1, 1);
        }

        // Pass 0b: 2.5D GPU Path-Traced Multi-Bounce Global Illumination (146x146 ping-pong HDR)
        let write_a = self.rt_ping == 0;
        if rt_active {
            let (dst_view, src_bg) = if write_a {
                (&self.rt_gi_a_view, &self.bg_rt_gi_from_b)
            } else {
                (&self.rt_gi_b_view, &self.bg_rt_gi_from_a)
            };
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rt_gi_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: dst_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_pipeline(&self.pipes.rt_gi);
            rp.set_bind_group(0, src_bg, &[]);
            rp.draw(0..3, 0..1);
            self.rt_ping = 1 - self.rt_ping;
        }
        let bg_scene_cur = if write_a { &self.bg_scene_a } else { &self.bg_scene_b };
        let bg_water_cur = if write_a { &self.bg_water_a } else { &self.bg_water_b };
        let bg_wp_cur =
            if write_a { &self.targets.bg_world_post_a } else { &self.targets.bg_world_post_b };
        let hd_linear = crate::render_cfg().sprites_enabled != 0;

        let resolve_bg = |key: TexKey| -> Option<&wgpu::BindGroup> {
            match key {
                TexKey::White => Some(&self.white_tex.bg_nearest),
                TexKey::Atlas(page) => self
                    .atlas
                    .pages
                    .get(page)
                    .map(|p| if hd_linear { &p.bg_linear } else { &p.bg_nearest }),
                TexKey::Sprite(idx) => self
                    .sprites
                    .get(idx)
                    .and_then(|s| s.tex.as_ref())
                    .map(|t| if hd_linear { &t.bg_linear } else { &t.bg_nearest }),
                TexKey::TtfFont(idx) => self.ttf_fonts[idx].tex.as_ref().map(|t| &t.bg_linear),
                TexKey::LoginFont(idx) => self.login_fonts[idx].tex.as_ref().map(|t| &t.bg_linear),
                TexKey::LoginBg => self.login_bg.as_ref().map(|t| &t.bg_linear),
                TexKey::LoginBanner => self.login_banner.as_ref().map(|t| &t.bg_linear),
                TexKey::UiActionBar => self.ui_action_bar.as_ref().map(|t| &t.bg_linear),
                TexKey::UiLoginPanel => self.ui_login_panel.as_ref().map(|t| &t.bg_linear),
                TexKey::UiCrestAstonia => self.ui_crest_astonia.as_ref().map(|t| &t.bg_linear),
                TexKey::UiRadarFrame => self.ui_radar_frame.as_ref().map(|t| &t.bg_linear),
                TexKey::UiTopStrip => self.ui_top_strip.as_ref().map(|t| &t.bg_linear),
                TexKey::UiChatFrame => self.ui_chat_frame.as_ref().map(|t| &t.bg_linear),
                TexKey::UiButtonCrimson => self.ui_button_crimson.as_ref().map(|t| &t.bg_linear),
                TexKey::UiButtonIron => self.ui_button_iron.as_ref().map(|t| &t.bg_linear),
                TexKey::UiMoveTarget => self.ui_move_target.as_ref().map(|t| &t.bg_linear),
                TexKey::UiBarFrame => self.ui_bar_frame.as_ref().map(|t| &t.bg_linear),
                TexKey::UiDrawerPanel => self.ui_drawer_panel.as_ref().map(|t| &t.bg_linear),
                TexKey::UiGlobeFrame => self.ui_globe_frame.as_ref().map(|t| &t.bg_linear),
                TexKey::UiClassWarrior => self.ui_class_warrior.as_ref().map(|t| &t.bg_linear),
                TexKey::UiClassWarriorFemale => {
                    self.ui_class_warrior_female.as_ref().map(|t| &t.bg_linear)
                }
                TexKey::UiClassMage => self.ui_class_mage.as_ref().map(|t| &t.bg_linear),
                TexKey::UiClassMageFemale => {
                    self.ui_class_mage_female.as_ref().map(|t| &t.bg_linear)
                }
                TexKey::UiClassSeyan => self.ui_class_seyan.as_ref().map(|t| &t.bg_linear),
                TexKey::UiWarningCrest => self.ui_warning_crest.as_ref().map(|t| &t.bg_linear),
                TexKey::UiCardBezel => self.ui_card_bezel.as_ref().map(|t| &t.bg_linear),
                TexKey::UiSlotWell => self.ui_slot_well.as_ref().map(|t| &t.bg_linear),
                TexKey::UiPortraitFrame => self.ui_portrait_frame.as_ref().map(|t| &t.bg_linear),
                TexKey::UiTeleportMap => self.ui_teleport_map.as_ref().map(|t| &t.bg_linear),
                TexKey::SpellIcon(i) => {
                    self.spell_icons.get(i).and_then(|o| o.as_ref()).map(|t| &t.bg_linear)
                }
                TexKey::BuffIcon(i) => {
                    self.buff_icons.get(i).and_then(|o| o.as_ref()).map(|t| &t.bg_linear)
                }
                TexKey::HudIcon(i) => {
                    self.hud_icons.get(i).and_then(|o| o.as_ref()).map(|t| &t.bg_linear)
                }
                TexKey::CharSheet(i) => self.char_sheet_tex.get(i).map(|t| &t.bg_linear),
                TexKey::Mesh3D(_) => None,
                TexKey::FkeyIcon(i) => self.fkey_tex[i.min(3)].1.as_ref().map(|t| &t.bg_linear),
                TexKey::Minimap => Some(&self.minimap_tex.bg_nearest),
            }
        };

        let world_end = if has_world {
            self.world_batch_end.min(self.batches.len())
        } else {
            self.batches.len()
        };

        // Pass 1: World (or Login Screen) -> HDR Offscreen Target (+ Depth32Float for Real-Time 3D Characters)
        {
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene_hdr_world"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.hdr_depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            if world_end > 0 {
                rp.set_vertex_buffer(0, self.vbuf.slice(..));
                let mut cur_blend: Option<BlendKind> = None;
                let mut in_3d = false;
                for b in &self.batches[..world_end] {
                    if let TexKey::Mesh3D(call_idx) = b.tex_key {
                        let Some(call) = self.mesh3d_calls.get(call_idx) else {
                            continue;
                        };
                        let Some(model) = self.gpu_models3d.get(call.model_slot) else {
                            continue;
                        };
                        if !in_3d {
                            rp.set_pipeline(&self.pipes.mesh3d);
                            rp.set_bind_group(1, bg_scene_cur, &[]);
                            rp.set_bind_group(2, &self.bg_mesh3d, &[]);
                            in_3d = true;
                            cur_blend = None;
                        }
                        rp.set_scissor_rect(
                            call.scissor[0],
                            call.scissor[1],
                            call.scissor[2],
                            call.scissor[3],
                        );
                        rp.set_vertex_buffer(0, model.vbuf.slice(..));
                        rp.set_index_buffer(model.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                        for (pi, prim) in model.asset.primitives.iter().enumerate() {
                            let bg_tex = prim
                                .material
                                .albedo_tex
                                .and_then(|ti| model.textures.get(ti))
                                .map(|t| &t.bg_linear)
                                .unwrap_or(&self.white_tex.bg_linear);
                            let draw_idx = call.first_draw_idx + pi as u32;
                            rp.set_bind_group(0, bg_tex, &[]);
                            rp.draw_indexed(
                                prim.first_index..prim.first_index + prim.index_count,
                                0,
                                draw_idx..draw_idx + 1,
                            );
                        }
                        continue;
                    }
                    let Some(bg) = resolve_bg(b.tex_key) else {
                        continue;
                    };
                    if in_3d {
                        rp.set_vertex_buffer(0, self.vbuf.slice(..));
                        in_3d = false;
                    }
                    if cur_blend != Some(b.blend) {
                        match b.blend {
                            BlendKind::Alpha | BlendKind::Refract => {
                                rp.set_pipeline(&self.pipes.world_alpha)
                            }
                            BlendKind::Opaque => rp.set_pipeline(&self.pipes.world_opaque),
                            BlendKind::Additive => rp.set_pipeline(&self.pipes.world_additive),
                        }
                        rp.set_bind_group(1, bg_scene_cur, &[]);
                        cur_blend = Some(b.blend);
                    }
                    rp.set_scissor_rect(b.scissor[0], b.scissor[1], b.scissor[2], b.scissor[3]);
                    rp.set_bind_group(0, bg, &[]);
                    rp.draw(b.start_vert..b.start_vert + b.vert_count, 0..1);
                }
            }
        }

        // World-Only Post Passes (Planar Water Reflections, Volumetric Fog, Compute Particles, World Post)
        if has_world {
            let copy_size = wgpu::Extent3d {
                width: self.targets.width,
                height: self.targets.height,
                depth_or_array_layers: 1,
            };

            // Copy 1: Snapshot clean lit world for real-time Planar Water Reflections
            if self.tuning.water_reflections && !self.water_batches.is_empty() && shader_mode > 0 {
                encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.targets.hdr_tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.targets.world_snap_tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    copy_size,
                );
            }

            // Pass 2: Planar Water Reflections + Volumetric Ground Fog + Instanced Compute Particles
            let run_refl =
                self.tuning.water_reflections && !self.water_batches.is_empty() && shader_mode > 0;
            let run_fog =
                self.tuning.fog_strength > 0.005 && shader_mode == 2 && self.rt_origin_init;
            if run_refl || run_fog || part_active {
                let vp_sc = self.full_viewport_scissor();
                let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("world_fx_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.hdr_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });

                // 2a. Real-Time Planar Water Reflections
                if run_refl {
                    rp.set_pipeline(&self.pipes.water_reflect);
                    rp.set_vertex_buffer(0, self.water_vbuf.slice(..));
                    rp.set_bind_group(1, bg_water_cur, &[]);
                    for b in &self.water_batches {
                        let Some(bg) = resolve_bg(b.tex_key) else {
                            continue;
                        };
                        rp.set_scissor_rect(b.scissor[0], b.scissor[1], b.scissor[2], b.scissor[3]);
                        rp.set_bind_group(0, bg, &[]);
                        rp.draw(b.start_vert..b.start_vert + b.vert_count, 0..1);
                    }
                }

                // 2b. World-Space Volumetric Ground Fog & Light Shafts
                if run_fog && vp_sc[2] > 0 && vp_sc[3] > 0 {
                    rp.set_scissor_rect(vp_sc[0], vp_sc[1], vp_sc[2], vp_sc[3]);
                    rp.set_pipeline(&self.pipes.volumetric_fog);
                    rp.set_bind_group(0, bg_scene_cur, &[]);
                    rp.draw(0..3, 0..1);
                }

                // 2c. Single-Draw Instanced 4,096 GPU Compute Particles & Roof-Aware Weather
                if part_active && vp_sc[2] > 0 && vp_sc[3] > 0 {
                    rp.set_scissor_rect(vp_sc[0], vp_sc[1], vp_sc[2], vp_sc[3]);
                    rp.set_pipeline(&self.pipes.gpu_particles);
                    rp.set_bind_group(0, &self.bg_part_draw, &[]);
                    rp.draw(0..6, 0..MAX_GPU_PARTICLES as u32);
                }
            }

            // Copy 2: Snapshot complete world for World Post (Distortion/Tilt-Shift DoF/Grading/Debug) + Frosted UI
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.targets.hdr_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &self.targets.world_snap_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                copy_size,
            );

            // Pass 3: World Post-Process (Shockwaves, Heat Haze, Tilt-Shift DoF, ToD Grading, Combat Status, Debug)
            {
                let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("world_post_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.hdr_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                rp.set_pipeline(&self.pipes.world_post);
                rp.set_bind_group(0, bg_wp_cur, &[]);
                rp.draw(0..3, 0..1);
            }

            // Pass 4a: Frosted Glass UI Backdrop Blur (1/4-res Dual-Kawase downsample of world)
            if self.tuning.frosted_ui
                && (crate::render_cfg().show_overlay != 0 || self.tuning.show_minimap)
            {
                let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("frosted_ui_blur"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.frosted_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                rp.set_pipeline(&self.pipes.kawase_down);
                rp.set_bind_group(0, &self.targets.bg_frost, &[]);
                rp.draw(0..3, 0..1);
            }
        }

        // Pass 4b: 4-Level Dual-Kawase HDR Bloom Pyramid (on world HDR before HUD so UI text stays razor-sharp!)
        if use_bloom {
            {
                let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom_extract"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.bloom_view[0],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                rp.set_pipeline(&self.pipes.bloom_extract);
                rp.set_bind_group(0, &self.targets.bg_extract, &[]);
                rp.draw(0..3, 0..1);
            }
            // Downsample pyramid: mip0 -> mip1 -> mip2 -> mip3
            for lvl in 0..3 {
                let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom_kawase_down"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.bloom_view[lvl + 1],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                rp.set_pipeline(&self.pipes.kawase_down);
                rp.set_bind_group(0, &self.targets.bg_down[lvl], &[]);
                rp.draw(0..3, 0..1);
            }
            // Additive tent upsample pyramid: mip3 -> mip2 -> mip1 -> mip0
            for step in 0..3 {
                let dst_mip = 2 - step;
                let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom_kawase_up"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.bloom_view[dst_mip],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                rp.set_pipeline(&self.pipes.kawase_up);
                rp.set_bind_group(0, &self.targets.bg_up[step], &[]);
                rp.draw(0..3, 0..1);
            }
        }

        // Pass 5: Modern HUD + World Plates + GPU Minimap + Frosted-Glass F12 Panel
        // In Photo Mode, skip gameplay HUD/legacy panels but still render critical overlays
        // (exit hint banner, F12 settings panel, and Disconnect modal) emitted after `photo_overlay_batch_start`.
        let ui_start = if self.tuning.photo_mode {
            self.photo_overlay_batch_start.max(world_end)
        } else {
            world_end
        };
        if has_world && ui_start < self.batches.len() {
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hud_and_overlay"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_vertex_buffer(0, self.vbuf.slice(..));
            let mut cur_blend: Option<BlendKind> = None;

            // Draw HUD, World Plates, Minimap, Popups, and Frosted-Glass F12 panel
            for b in &self.batches[ui_start..] {
                let Some(bg) = resolve_bg(b.tex_key) else {
                    continue;
                };
                if cur_blend != Some(b.blend) {
                    match b.blend {
                        BlendKind::Alpha | BlendKind::Refract => rp.set_pipeline(&self.pipes.alpha),
                        BlendKind::Opaque => rp.set_pipeline(&self.pipes.opaque),
                        BlendKind::Additive => rp.set_pipeline(&self.pipes.additive),
                    }
                    rp.set_bind_group(
                        1,
                        if b.blend == BlendKind::Refract { bg_water_cur } else { bg_scene_cur },
                        &[],
                    );
                    cur_blend = Some(b.blend);
                }
                rp.set_scissor_rect(b.scissor[0], b.scissor[1], b.scissor[2], b.scissor[3]);
                rp.set_bind_group(0, bg, &[]);
                rp.draw(b.start_vert..b.start_vert + b.vert_count, 0..1);
            }
        }

        // Pass 6: Final Composite (AMD CAS + Dual-Kawase Bloom + Vignette + Soft ACES / HDR10 -> Swapchain)
        {
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("final_composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &swap_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_pipeline(&self.pipes.composite);
            rp.set_bind_group(0, &self.targets.bg_composite, &[]);
            rp.draw(0..3, 0..1);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        self.queue.present(frame);

        if let Some(shot_path) = self.pending_shot.take() {
            let w = self.config.width.max(1);
            let h = self.config.height.max(1);
            let fmt = self.config.format;
            let shot_tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("autotest_shot_tex"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: fmt,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let shot_view = shot_tex.create_view(&wgpu::TextureViewDescriptor::default());
            let is_f16 = fmt == wgpu::TextureFormat::Rgba16Float;
            let bpp = if is_f16 { 8u32 } else { 4u32 };
            let unpadded_bpr = w * bpp;
            let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let padded_bpr = (unpadded_bpr + align - 1) & !(align - 1);
            let buf_size = (padded_bpr * h) as u64;
            let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("autotest_shot_staging"),
                size: buf_size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("autotest_shot_enc"),
            });
            {
                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("autotest_shot_composite"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &shot_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                rp.set_pipeline(&self.pipes.composite);
                rp.set_bind_group(0, &self.targets.bg_composite, &[]);
                rp.draw(0..3, 0..1);
            }
            enc.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &shot_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &staging,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded_bpr),
                        rows_per_image: Some(h),
                    },
                },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            self.queue.submit(std::iter::once(enc.finish()));
            let slice = staging.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |res| {
                let _ = tx.send(res);
            });
            let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
            if matches!(rx.recv(), Ok(Ok(())))
                && let Ok(data) = slice.get_mapped_range()
            {
                let is_bgra = matches!(
                    fmt,
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
                );
                let mut rgba = Vec::with_capacity((w * h * 4) as usize);
                for y in 0..h {
                    let row =
                        &data[(y * padded_bpr) as usize..(y * padded_bpr + unpadded_bpr) as usize];
                    if is_f16 {
                        for px in row.as_chunks::<8>().0 {
                            let r = scrgb_f16_to_srgb_u8(u16::from_le_bytes([px[0], px[1]]));
                            let g = scrgb_f16_to_srgb_u8(u16::from_le_bytes([px[2], px[3]]));
                            let b = scrgb_f16_to_srgb_u8(u16::from_le_bytes([px[4], px[5]]));
                            rgba.extend_from_slice(&[r, g, b, 255]);
                        }
                    } else if is_bgra {
                        for px in row.as_chunks::<4>().0 {
                            rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
                        }
                    } else {
                        for px in row.as_chunks::<4>().0 {
                            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                        }
                    }
                }
                drop(data);
                staging.unmap();
                if let Some(parent) = std::path::Path::new(&shot_path).parent()
                    && !parent.as_os_str().is_empty()
                {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Ok(file) = std::fs::File::create(&shot_path) {
                    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
                    encoder.set_color(png::ColorType::Rgba);
                    encoder.set_depth(png::BitDepth::Eight);
                    if let Ok(mut writer) = encoder.write_header() {
                        let _ = writer.write_image_data(&rgba);
                    }
                }
            }
        }

        self.in_game_frame = self.world_batch_end > 0;
        self.clear_frame();
    }
}

fn f16_bits_to_f32(bits: u16) -> f32 {
    let sign = ((bits >> 15) & 1) as u32;
    let exp = ((bits >> 10) & 0x1f) as i32;
    let frac = (bits & 0x03ff) as u32;
    let val = if exp == 0 {
        if frac == 0 { 0.0f32 } else { (frac as f32) * 2.0f32.powi(-24) }
    } else if exp == 31 {
        if frac == 0 { f32::INFINITY } else { 0.0 }
    } else {
        (1.0 + (frac as f32) / 1024.0) * 2.0f32.powi(exp - 15)
    };
    if sign != 0 { -val } else { val }
}

fn scrgb_f16_to_srgb_u8(bits: u16) -> u8 {
    // Normalize linear scRGB back by paper_white (2.5) and apply sRGB OETF for PNG output.
    let lin = (f16_bits_to_f32(bits) / 2.5).clamp(0.0, 1.0);
    let srgb = if lin <= 0.0031308 { lin * 12.92 } else { 1.055 * lin.powf(1.0 / 2.4) - 0.055 };
    (srgb.clamp(0.0, 1.0) * 255.0).round() as u8
}
