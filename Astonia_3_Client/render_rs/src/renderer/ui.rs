//! Frosted HUD, Modern HUD, F12 Remaster overlay, GPU login screen rendering, and frame presentation.
//! Extracted from `renderer.rs`.

use super::*;

impl WgpuRenderer {
    fn panel_rect(&self) -> (f32, f32, f32, f32) {
        let pw = 432.0f32.min((self.log_w as f32 - 20.0).max(340.0));
        let ph = 328.0f32;
        let ox = ((self.log_w as f32 - pw) * 0.5).floor();
        let oy = 36.0f32;
        (ox, oy, pw, ph)
    }

    fn draw_frosted_box(&mut self, lx: f32, ly: f32, lw: f32, lh: f32, rgba: [f32; 4], border: [f32; 4], sc: [u32; 4]) {
        let px0 = self.map_raw_lx(lx);
        let py0 = self.map_raw_ly(ly);
        let px1 = self.map_raw_lx(lx + lw);
        let py1 = self.map_raw_ly(ly + lh);
        let mode = if self.tuning.frosted_ui && self.world_batch_end > 0 { 8.0 } else { 0.0 };
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py0, px1, py1, 0.0, 0.0, 1.0, 1.0, rgba, [0.0, mode, 0.0, 0.0]);

        let t = 1.0;
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py0, px1, py0 + t, 0.0, 0.0, 1.0, 1.0, border, [0.0, 0.0, 0.0, 0.0]);
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py1 - t, px1, py1, 0.0, 0.0, 1.0, 1.0, border, [0.0, 0.0, 0.0, 0.0]);
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py0, px0 + t, py1, 0.0, 0.0, 1.0, 1.0, border, [0.0, 0.0, 0.0, 0.0]);
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px1 - t, py0, px1, py1, 0.0, 0.0, 1.0, 1.0, border, [0.0, 0.0, 0.0, 0.0]);
    }

    pub fn push_world_label(
        &mut self,
        scrx: f32,
        scry: f32,
        text: String,
        kind: i32,
        x_offset: i32,
        y_offset: i32,
    ) {
        if self.world_labels.len() >= 64 {
            return;
        }
        let z = unsafe { crate::RENDER_CFG.zoom };
        let piv_x = self.zoom_pivot_x();
        let piv_y = self.zoom_pivot_y();
        let base_x = scrx + x_offset as f32 + self.cam_sub_x;
        let base_y = scry + y_offset as f32 + self.cam_sub_y;
        let lx = piv_x + (base_x - piv_x) * z;
        let ly = piv_y + (base_y - piv_y) * z;
        if lx < -60.0 || lx > self.log_w as f32 + 60.0 || ly < -20.0 || ly > self.log_h as f32 + 20.0 {
            return;
        }
        self.world_labels.push(WorldLabel { lx, ly, text, kind });
    }

    pub fn set_target_frame(
        &mut self,
        active: bool,
        name: String,
        level: i32,
        hp_pct: f32,
        shield_pct: f32,
        kind: i32,
        locked: bool,
    ) {
        self.target_frame = TargetFrameState {
            active,
            name,
            level,
            hp_pct: hp_pct.clamp(0.0, 1.0),
            shield_pct: shield_pct.clamp(0.0, 1.0),
            kind,
            locked,
        };
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_hud_state(
        &mut self,
        hp: i32,
        max_hp: i32,
        mana: i32,
        max_mana: i32,
        shield: i32,
        max_shield: i32,
        endurance: i32,
        max_endurance: i32,
        rage: i32,
        level: i32,
        exp_pct: f32,
        rank_name: String,
        gold: i32,
        mirror: i32,
        clock_text: String,
        pspeed: i32,
        bless_pct: f32,
        bless_sec: i32,
        freeze_pct: f32,
        freeze_sec: i32,
        potion_pct: f32,
        potion_sec: i32,
        con_cnt: i32,
        con_name: String,
        cmdline: String,
        fkey_items: [i32; 4],
    ) {
        self.hud_state = ModernHudState {
            hp,
            max_hp,
            mana,
            max_mana,
            shield,
            max_shield,
            endurance,
            max_endurance,
            rage,
            level,
            exp_pct: exp_pct.clamp(0.0, 1.0),
            rank_name,
            gold,
            _mirror: mirror,
            clock_text,
            pspeed,
            bless_pct: bless_pct.clamp(0.0, 1.0),
            bless_sec,
            freeze_pct: freeze_pct.clamp(0.0, 1.0),
            freeze_sec,
            potion_pct: potion_pct.clamp(0.0, 1.0),
            potion_sec,
            con_cnt,
            _con_name: con_name,
            cmdline,
            fkey_items,
        };
    }

    pub fn hud_chat_clear(&mut self) {
        self.hud_chat_lines.clear();
    }

    pub fn hud_chat_push(&mut self, line: String, color: [f32; 4]) {
        if self.hud_chat_lines.len() < 16 {
            self.hud_chat_lines.push((line, color));
        }
    }

    pub fn hud_poll_action(&mut self) -> i32 {
        let a = self.hud_pending_action;
        self.hud_pending_action = 0;
        a
    }

    pub fn draw_frosted_panel_hud(
        &mut self,
        sx: i32,
        sy: i32,
        ex: i32,
        ey: i32,
        title: &str,
        x_offset: i32,
        y_offset: i32,
    ) {
        unsafe {
            self.ensure_fonts();
            let sc = self.full_viewport_scissor();
            let lx = (sx + x_offset) as f32;
            let ly = (sy + y_offset) as f32;
            let lw = (ex - sx).max(8) as f32;
            let lh = (ey - sy).max(8) as f32;
            self.draw_ornate_frame(
                lx,
                ly,
                lw,
                lh,
                [0.055, 0.048, 0.044, 0.88],
                [0.72, 0.58, 0.34, 0.90],
                sc,
            );
            if !title.is_empty() {
                self.draw_hud_fill(lx + 3.0, ly + 3.0, lw - 6.0, 19.0, [0.10, 0.082, 0.062, 0.92], sc);
                self.draw_hud_fill(lx + 4.0, ly + 21.5, lw - 8.0, 1.0, [0.68, 0.54, 0.30, 0.72], sc);
                self.draw_overlay_text_centered(1, lx + lw * 0.5, ly + 6.5, [0.98, 0.88, 0.62, 1.0], sc, title);
            }
        }
    }

    /// Layout rects for Modern HUD widgets in logical (0..log_w, 0..log_h) coordinates.
    /// Returns (top_strip, chat_box, action_bar, target_frame)
    fn nav_strip_rect(&self) -> [f32; 4] {
        let w = 188.0f32;
        let h = 28.0f32;
        [self.log_w as f32 - w - 14.0, self.log_h as f32 - h - 14.0, w, h]
    }

    fn modern_hud_rects(&self) -> ([f32; 4], [f32; 4], [f32; 4], [f32; 4]) {
        let lw = self.log_w as f32;
        let lh = self.log_h as f32;

        let top_strip = [12.0, 10.0, 368.0, 26.0];

        // Focused combat dock flanked by circular HP & MP globes (96px each)
        let bar_w = 316.0f32.min(lw - 220.0).max(240.0);
        let bar_h = 64.0f32;
        let bar_y = lh - bar_h - 16.0;
        let ideal_bar_x = ((lw - bar_w) * 0.5).floor();
        let chat_w = if ideal_bar_x >= 470.0 {
            344.0
        } else {
            (ideal_bar_x - 118.0).clamp(210.0, 336.0)
        };
        let bar_x = ideal_bar_x.max(chat_w + 114.0).min((lw - bar_w - 104.0).max(10.0));
        let action_bar = [bar_x, bar_y, bar_w, bar_h];

        let chat_h = 152.0f32;
        let chat_box = [12.0, lh - chat_h - 12.0, chat_w, chat_h];

        let tf_w = 264.0f32;
        let tf_h = 44.0f32;
        let target_frame = [((lw - tf_w) * 0.5).floor(), 10.0, tf_w, tf_h];

        (top_strip, chat_box, action_bar, target_frame)
    }

    fn point_in_rect(lx: f32, ly: f32, r: [f32; 4]) -> bool {
        lx >= r[0] && lx <= r[0] + r[2] && ly >= r[1] && ly <= r[1] + r[3]
    }

    pub fn overlay_captures_mouse(&self, lx: f32, ly: f32) -> bool {
        if unsafe { crate::RENDER_CFG.show_overlay } != 0 {
            if self.dragging_slider.is_some() || self.panel_mouse_captured {
                return true;
            }
            let (ox, oy, pw, ph) = self.panel_rect();
            if lx >= ox && lx <= ox + pw && ly >= oy && ly <= oy + ph {
                return true;
            }
        }
        if self.hud_mouse_captured {
            return true;
        }
        if unsafe { crate::RENDER_CFG.modern_hud } != 0 && !self.tuning.photo_mode && self.in_game_frame {
            let (top_strip, chat_box, action_bar, target_frame) = self.modern_hud_rects();
            if Self::point_in_rect(lx, ly, top_strip)
                || Self::point_in_rect(lx, ly, action_bar)
                || Self::point_in_rect(lx, ly, chat_box)
            {
                return true;
            }
            if self.target_frame.active && self.target_frame.locked && Self::point_in_rect(lx, ly, target_frame) {
                return true;
            }
        }
        false
    }

    /// Handle mouse events (logical screen coords 0..log_w, 0..log_h).
    /// Returns true if the F12 panel or a Modern HUD widget consumed the event.
    pub fn handle_mouse(&mut self, lx: f32, ly: f32, event: i32) -> bool {
        self.hover_mx = lx;
        self.hover_my = ly;

        if unsafe { crate::RENDER_CFG.show_overlay } == 0 {
            self.dragging_slider = None;
            self.panel_mouse_captured = false;
        } else {
            let (ox, oy, pw, ph) = self.panel_rect();
            let in_panel = lx >= ox && lx <= ox + pw && ly >= oy && ly <= oy + ph;
            let slider_x = ox + 170.0;
            let slider_w = pw - 236.0;
            let slider_y0 = oy + 158.0;
            let slider_step = 19.0;

            if event == 2 && (self.panel_mouse_captured || self.dragging_slider.is_some() || in_panel) {
                self.dragging_slider = None;
                self.panel_mouse_captured = false;
                return true;
            }
            if event == 0 {
                if let Some(idx) = self.dragging_slider {
                    let t = ((lx - slider_x) / slider_w).clamp(0.0, 1.0);
                    self.apply_slider(idx, t);
                    return true;
                }
                if self.panel_mouse_captured || in_panel {
                    return true;
                }
            }
            if event == 1 && in_panel {
                self.panel_mouse_captured = true;

                // Check 3 Tab buttons at oy + 26
                let tab_y = oy + 26.0;
                let tab_h = 20.0;
                let tab_w = (pw - 28.0) / 3.0;
                if ly >= tab_y && ly <= tab_y + tab_h {
                    for t in 0..3 {
                        let tx = ox + 10.0 + t as f32 * (tab_w + 4.0);
                        if lx >= tx && lx <= tx + tab_w {
                            self.tuning.f12_tab = t;
                            self.dragging_slider = None;
                            return true;
                        }
                    }
                }

                // Check 8 Toggle buttons (2 columns x 4 rows starting at oy + 54)
                let btn_y0 = oy + 54.0;
                let btn_h = 20.0;
                let btn_gap = 24.0;
                let col_w = (pw - 28.0) * 0.5;
                for row in 0..4 {
                    let by = btn_y0 + row as f32 * btn_gap;
                    if ly >= by && ly <= by + btn_h {
                        if lx >= ox + 10.0 && lx <= ox + 10.0 + col_w {
                            self.trigger_toggle(row * 2);
                            return true;
                        }
                        if lx >= ox + 18.0 + col_w && lx <= ox + 18.0 + col_w * 2.0 {
                            self.trigger_toggle(row * 2 + 1);
                            return true;
                        }
                    }
                }

                // Check sliders for active tab
                let slider_count = match self.tuning.f12_tab {
                    0 => 6,
                    1 => 7,
                    _ => 3,
                };
                for idx in 0..slider_count {
                    let sy = slider_y0 + idx as f32 * slider_step;
                    if ly >= sy - 2.0 && ly <= sy + 16.0 && lx >= slider_x - 6.0 && lx <= slider_x + slider_w + 6.0 {
                        self.dragging_slider = Some(idx);
                        let t = ((lx - slider_x) / slider_w).clamp(0.0, 1.0);
                        self.apply_slider(idx, t);
                        return true;
                    }
                }

                // Bottom action buttons
                let act_y = oy + ph - 30.0;
                let half_act = (pw - 32.0) * 0.5;
                if ly >= act_y && ly <= act_y + 21.0 {
                    if lx >= ox + 12.0 && lx <= ox + 12.0 + half_act {
                        self.reload_shaders();
                        return true;
                    }
                    if lx >= ox + 20.0 + half_act && lx <= ox + pw - 12.0 {
                        let keep_tab = self.tuning.f12_tab;
                        self.tuning = RenderTuning::default();
                        self.tuning.f12_tab = keep_tab;
                        self.apply_hdr_swapchain();
                        unsafe {
                            crate::RENDER_CFG.zoom = 0.75;
                            crate::RENDER_CFG.shader_mode = 2;
                        }
                        crate::audio::set_reverb_pct(45);
                        self.spawn_popup("Settings Reset!", 255, 220, 110, self.log_w / 2 - 45, 120);
                        return true;
                    }
                }

                return true;
            }
        }

        // Modern HUD click / hover handling (uses persisted `in_game_frame` since Win32 mouse
        // events arrive between frames after `clear_frame()` resets `world_batch_end`!)
        if unsafe { crate::RENDER_CFG.modern_hud } != 0 && !self.tuning.photo_mode && self.in_game_frame {
            let (top_strip, chat_box, action_bar, target_frame) = self.modern_hud_rects();
            let in_top = Self::point_in_rect(lx, ly, top_strip);
            let in_chat = Self::point_in_rect(lx, ly, chat_box);
            let in_bar = Self::point_in_rect(lx, ly, action_bar);
            let nav_strip = self.nav_strip_rect();
            let in_nav = Self::point_in_rect(lx, ly, nav_strip);
            let in_tf = self.target_frame.active && self.target_frame.locked && Self::point_in_rect(lx, ly, target_frame);
            let in_any = in_top || in_chat || in_bar || in_nav || in_tf;

            if event == 2 {
                let was = self.hud_mouse_captured;
                self.hud_mouse_captured = false;
                return was || in_any;
            }
            if event == 0 {
                return self.hud_mouse_captured || in_any;
            }
            if event == 1 && in_any {
                self.hud_mouse_captured = true;
                if in_top {
                    let qx = top_strip[0] + top_strip[2] - 46.0;
                    let hx = qx - 42.0;
                    if lx >= qx {
                        self.hud_pending_action = 21;
                    } else if lx >= hx {
                        self.hud_pending_action = 20;
                    }
                    return true;
                }
                if in_chat {
                    self.hud_pending_action = 15;
                    return true;
                }
                if in_tf {
                    self.hud_pending_action = 16;
                    return true;
                }
                if in_nav {
                    let rx = lx - nav_strip[0];
                    if rx < 62.0 {
                        self.hud_pending_action = 11; // Bag
                    } else if rx < 125.0 {
                        self.hud_pending_action = 12; // Skills
                    } else {
                        self.hud_pending_action = 14; // Menu (F12)
                    }
                    return true;
                }
                if in_bar {
                    let by = action_bar[1] + 6.0;
                    if ly >= by && ly <= by + 30.0 {
                        let rx = lx - (action_bar[0] + 10.0);
                        if rx >= 0.0 {
                            if rx < 148.0 {
                                let slot = (rx / 37.0) as i32;
                                if (0..4).contains(&slot) {
                                    self.hud_pending_action = 1 + slot;
                                }
                            } else if rx >= 158.0 && rx < 224.0 {
                                self.hud_pending_action = 10; // Movement stance cycle
                            } else if rx >= 228.0 {
                                self.hud_pending_action = 13; // Smart Interact [E]
                            }
                        }
                    }
                    return true;
                }
            }
        } else if event == 2 {
            self.hud_mouse_captured = false;
        }

        false
    }

    fn trigger_toggle(&mut self, id: usize) {
        unsafe {
            match (self.tuning.f12_tab, id) {
                // Tab 0: Lighting & RT
                (0, 0) => crate::RENDER_CFG.shader_mode = (crate::RENDER_CFG.shader_mode + 2) % 3,
                (0, 1) => self.tuning.rtgi_enabled = !self.tuning.rtgi_enabled,
                (0, 2) => self.tuning.sun_shadows = !self.tuning.sun_shadows,
                (0, 3) => self.tuning.water_fx = !self.tuning.water_fx,
                (0, 4) => self.tuning.water_reflections = !self.tuning.water_reflections,
                (0, 5) => self.tuning.shadows_enabled = !self.tuning.shadows_enabled,
                (0, 6) => self.tuning.distortion_fx = !self.tuning.distortion_fx,
                (0, 7) => self.tuning.dof_strength = if self.tuning.dof_strength > 0.05 { 0.0 } else { 0.55 },
                // Tab 1: VFX & Post
                (1, 0) => self.tuning.particles_enabled = !self.tuning.particles_enabled,
                (1, 1) => self.tuning.weather_mode = (self.tuning.weather_mode + 1) % 4,
                (1, 2) => {
                    crate::RENDER_CFG.sprites_enabled = if crate::RENDER_CFG.sprites_enabled != 0 { 0 } else { 1 };
                    self.invalidate_all_sprites();
                }
                (1, 3) => {
                    crate::RENDER_CFG.interp_enabled = if crate::RENDER_CFG.interp_enabled != 0 { 0 } else { 1 };
                    if crate::RENDER_CFG.interp_enabled == 0 {
                        crate::RENDER_CFG.subtick_alpha = 0.0;
                    }
                }
                (1, 4) => {
                    self.tuning.hdr_output = !self.tuning.hdr_output;
                    self.apply_hdr_swapchain();
                }
                (1, 5) => self.tuning.distortion_fx = !self.tuning.distortion_fx,
                (1, 6) => self.tuning.audio_occlusion = !self.tuning.audio_occlusion,
                (1, 7) => self.tuning.photo_mode = !self.tuning.photo_mode,
                // Tab 2: UI & Debug
                (2, 0) => self.tuning.show_minimap = !self.tuning.show_minimap,
                (2, 1) => self.tuning.native_unit_bars = !self.tuning.native_unit_bars,
                (2, 2) => {
                    crate::RENDER_CFG.modern_hud = if crate::RENDER_CFG.modern_hud != 0 { 0 } else { 1 };
                    crate::RENDER_CFG.drawer_mode = 0;
                    crate::RENDER_CFG.viewport_dirty = 1;
                }
                (2, 3) => {
                    crate::RENDER_CFG.action_keys = if crate::RENDER_CFG.action_keys != 0 { 0 } else { 1 };
                    crate::RENDER_CFG.chat_focused = 0;
                }
                (2, 4) => crate::RENDER_CFG.fonts_enabled = if crate::RENDER_CFG.fonts_enabled != 0 { 0 } else { 1 },
                (2, 5) => {
                    crate::RENDER_CFG.widescreen = if crate::RENDER_CFG.widescreen != 0 { 0 } else { 1 };
                    crate::RENDER_CFG.viewport_dirty = 1;
                }
                (2, 6) => self.tuning.debug_view = (self.tuning.debug_view + 1) % 6,
                (2, 7) => self.tuning.photo_mode = !self.tuning.photo_mode,
                _ => {}
            }
        }
    }

    fn apply_slider(&mut self, idx: usize, t: f32) {
        match (self.tuning.f12_tab, idx) {
            // Tab 0: Lighting & RT
            (0, 0) => self.tuning.light_strength = t * 2.0,
            (0, 1) => self.tuning.normal_strength = t,
            (0, 2) => self.tuning.fog_strength = t,
            (0, 3) => self.tuning.night_tint = t,
            (0, 4) => self.tuning.bloom_intensity = t,
            (0, 5) => unsafe { crate::RENDER_CFG.zoom = 0.75 + t * 1.25; },
            // Tab 1: VFX & Post
            (1, 0) => self.tuning.dof_strength = t,
            (1, 1) => self.tuning.cas_sharpness = t,
            (1, 2) => self.tuning.gpu_upscale = t,
            (1, 3) => self.tuning.weather_intensity = t,
            (1, 4) => crate::audio::set_sfx_vol((t * 100.0).round() as i32),
            (1, 5) => crate::audio::set_music_vol((t * 100.0).round() as i32),
            (1, 6) => crate::audio::set_reverb_pct((t * 100.0).round() as i32),
            // Tab 2: UI & Debug
            (2, 0) => unsafe {
                crate::RENDER_CFG.view_scale = 1.0 + t * 1.0; // 1.00x (max world) .. 2.00x (larger UI)
                crate::RENDER_CFG.viewport_dirty = 1;
            },
            (2, 1) => self.tuning.dof_strength = t,
            (2, 2) => unsafe { crate::RENDER_CFG.zoom = 0.75 + t * 1.25; },
            _ => {}
        }
    }

    fn draw_ui_box(&mut self, lx: f32, ly: f32, lw: f32, lh: f32, rgba: [f32; 4], border: [f32; 4], sc: [u32; 4]) {
        let px0 = self.map_raw_lx(lx);
        let py0 = self.map_raw_ly(ly);
        let px1 = self.map_raw_lx(lx + lw);
        let py1 = self.map_raw_ly(ly + lh);
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py0, px1, py1, 0.0, 0.0, 1.0, 1.0, rgba, [0.0, 0.0, 0.0, 0.0]);

        let t = 1.0;
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py0, px1, py0 + t, 0.0, 0.0, 1.0, 1.0, border, [0.0, 0.0, 0.0, 0.0]);
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py1 - t, px1, py1, 0.0, 0.0, 1.0, 1.0, border, [0.0, 0.0, 0.0, 0.0]);
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py0, px0 + t, py1, 0.0, 0.0, 1.0, 1.0, border, [0.0, 0.0, 0.0, 0.0]);
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px1 - t, py0, px1, py1, 0.0, 0.0, 1.0, 1.0, border, [0.0, 0.0, 0.0, 0.0]);
    }

    unsafe fn render_minimap(&mut self, sc: [u32; 4]) {
        if !self.tuning.show_minimap || !self.rt_origin_init || self.world_batch_end == 0 {
            return;
        }
        // Build 73x73 RGBA8 radar image from rt_grid_cpu + live entity dots
        let gw = RT_GRID_W as usize;
        let gh = RT_GRID_H as usize;
        for gy in 0..gh {
            for gx in 0..gw {
                let idx = (gy * gw + gx) * 4;
                let er = self.rt_grid_cpu[idx];
                let eg = self.rt_grid_cpu[idx + 1];
                let eb = self.rt_grid_cpu[idx + 2];
                let occ = self.rt_grid_cpu[idx + 3];
                let (r, g, b, a) = if occ > 128 {
                    (22u8, 28u8, 40u8, 235u8)
                } else if (er | eg | eb) > 32 {
                    (
                        (70 + (er as u16 * 185 / 255)) as u8,
                        (70 + (eg as u16 * 185 / 255)) as u8,
                        (70 + (eb as u16 * 185 / 255)) as u8,
                        245u8,
                    )
                } else {
                    (58u8, 72u8, 86u8, 225u8)
                };
                self.minimap_rgba[idx] = r;
                self.minimap_rgba[idx + 1] = g;
                self.minimap_rgba[idx + 2] = b;
                self.minimap_rgba[idx + 3] = a;
            }
        }

        // Stamp live entities onto radar (2x2 pixels for crisp visibility)
        let stamp = |buf: &mut [u8], cx: i32, cy: i32, rgba: [u8; 4], rad: i32| {
            for dy in -rad..=rad {
                for dx in -rad..=rad {
                    let x = cx + dx;
                    let y = cy + dy;
                    if x >= 0 && x < RT_GRID_W as i32 && y >= 0 && y < RT_GRID_H as i32 {
                        let i = ((y as usize) * gw + (x as usize)) * 4;
                        buf[i..i + 4].copy_from_slice(&rgba);
                    }
                }
            }
        };

        for dot in &self.minimap_dots {
            let col = match dot.kind {
                1 => [90, 225, 255, 255],  // Friendly / NPC
                2 => [255, 76, 70, 255],   // Hostile / Combat
                3 => [255, 214, 72, 255],  // Loot / Item
                4 => [190, 110, 255, 255], // Portal / Crystal
                _ => [110, 255, 130, 255],
            };
            let rad = if dot.kind == 3 { 0 } else { 1 };
            stamp(&mut self.minimap_rgba, dot.gx, dot.gy, col, rad);
        }
        // Bright pulsing player marker at grid center
        let p_cx = (RT_GRID_W / 2) as i32;
        let p_cy = (RT_GRID_H / 2) as i32;
        stamp(&mut self.minimap_rgba, p_cx, p_cy, [255, 255, 255, 255], 1);
        stamp(&mut self.minimap_rgba, p_cx, p_cy, [110, 255, 145, 255], 0);

        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.minimap_tex.tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.minimap_rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(RT_GRID_W * 4),
                rows_per_image: Some(RT_GRID_H),
            },
            wgpu::Extent3d {
                width: RT_GRID_W,
                height: RT_GRID_H,
                depth_or_array_layers: 1,
            },
        );

        let size = 112.0f32;
        let mx = self.log_w as f32 - size - 12.0;
        let my = if self.tuning.show_rpg_stats && (self.session_exp > 0 || self.session_gold > 0) {
            66.0
        } else {
            48.0
        };

        let radar_hov = Self::point_in_rect(self.hover_mx, self.hover_my, [mx - 4.0, my - 4.0, size + 8.0, size + 8.0]);
        let px0 = self.map_raw_lx(mx);
        let py0 = self.map_raw_ly(my);
        let px1 = self.map_raw_lx(mx + size);
        let py1 = self.map_raw_ly(my + size);
        if self.ui_radar_frame.is_some() {
            // Draw radar backing & live map, then overlay the carved-stone compass frame cutout
            self.draw_hud_fill(mx - 2.0, my - 2.0, size + 4.0, size + 4.0, [0.02, 0.02, 0.025, 0.92], sc);
            self.push_quad_px(
                TexKey::Minimap,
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
                [1.0, 1.0, 1.0, 0.96],
                [0.0, 0.0, 0.0, 0.0],
            );
            let pad_x = 12.0;
            let pad_top = 20.0;
            let pad_bot = 12.0;
            let fx = mx - pad_x;
            let fy = my - pad_top;
            let fw = size + pad_x * 2.0;
            let fh = size + pad_top + pad_bot;
            self.push_quad_px(
                TexKey::UiRadarFrame,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(fx),
                self.map_raw_ly(fy),
                self.map_raw_lx(fx + fw),
                self.map_raw_ly(fy + fh),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ornate_frame(
                mx - 3.0,
                my - 3.0,
                size + 6.0,
                size + 6.0,
                [0.035, 0.034, 0.036, 0.90],
                [0.46, 0.39, 0.28, 0.70],
                sc,
            );
            self.push_quad_px(
                TexKey::Minimap,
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
                [1.0, 1.0, 1.0, 0.96],
                [0.0, 0.0, 0.0, 0.0],
            );
        }
        let ncx = mx + size * 0.5;
        if radar_hov {
            self.draw_overlay_text_centered(0, ncx, my + size + 14.0, [0.88, 0.80, 0.64, 0.90], sc, "Ctrl+M to hide");
        }
    }

    fn measure_ttf_text(&self, font_idx: usize, text: &str) -> f32 {
        let slot = &self.ttf_fonts[font_idx.min(2)];
        let fscale = slot.logical_h / slot.raster_px.max(1) as f32;
        let mut w = 0.0f32;
        for b in text.bytes() {
            if (32..127).contains(&b) {
                let g = slot.glyphs[b as usize];
                if g.valid {
                    w += g.adv_x * fscale;
                }
            }
        }
        w
    }

    unsafe fn draw_overlay_text(
        &mut self,
        font_idx: usize,
        lx: f32,
        ly: f32,
        color: [f32; 4],
        sc: [u32; 4],
        text: &str,
    ) {
        // Always render Modern HUD, F12 menu, Target Frame & Chat with crisp proportional TrueType + shadow
        let sh = [0.0, 0.0, 0.0, (color[3] * 0.88).clamp(0.0, 0.92)];
        self.draw_ui_ttf_run(font_idx, lx + 0.9, ly + 1.0, sh, sc, text);
        self.draw_ui_ttf_run(font_idx, lx, ly, color, sc, text);
    }

    unsafe fn draw_overlay_text_centered(
        &mut self,
        font_idx: usize,
        cx: f32,
        ly: f32,
        color: [f32; 4],
        sc: [u32; 4],
        text: &str,
    ) {
        let tw = self.measure_ttf_text(font_idx, text);
        self.draw_overlay_text(font_idx, (cx - tw * 0.5).floor(), ly, color, sc, text);
    }

    /// Sleek smoked-obsidian & muted antique-bronze panel frame with soft shadow,
    /// translucent vertical depth, 1px hairline border, and subtle 3px corner ticks.
    unsafe fn draw_ornate_frame(
        &mut self,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        bg: [f32; 4],
        accent: [f32; 4],
        sc: [u32; 4],
    ) {
        let a = bg[3].clamp(0.0, 1.0);
        // Soft ambient drop shadow
        self.draw_hud_fill(lx + 1.0, ly + 2.5, lw, lh, [0.0, 0.0, 0.0, 0.42 * a], sc);
        // Smoked-obsidian body with ultra-subtle outer dark rim
        self.draw_frosted_box(lx, ly, lw, lh, bg, [0.02, 0.02, 0.02, 0.72 * a], sc);
        // Subtle top-to-bottom lighting gradient (very quiet glass sheen, dark base)
        self.draw_hud_fill(lx + 1.0, ly + 1.0, lw - 2.0, (lh * 0.45).min(26.0), [1.0, 0.96, 0.88, 0.035 * a], sc);
        self.draw_hud_fill(lx + 1.0, ly + lh - 12.0, lw - 2.0, 11.0, [0.0, 0.0, 0.0, 0.16 * a], sc);

        // Clean 1px muted-bronze hairline border inset by 1px
        let bx = lx + 1.0;
        let by = ly + 1.0;
        let bw = (lw - 2.0).max(2.0);
        let bh = (lh - 2.0).max(2.0);
        let side = [accent[0] * 0.75, accent[1] * 0.75, accent[2] * 0.75, accent[3] * 0.50];
        let bot = [accent[0] * 0.55, accent[1] * 0.55, accent[2] * 0.55, accent[3] * 0.42];
        let top = [accent[0], accent[1], accent[2], accent[3] * 0.65];
        self.draw_hud_fill(bx, by, bw, 1.0, top, sc);
        self.draw_hud_fill(bx, by + bh - 1.0, bw, 1.0, bot, sc);
        self.draw_hud_fill(bx, by, 1.0, bh, side, sc);
        self.draw_hud_fill(bx + bw - 1.0, by, 1.0, bh, side, sc);

        // Subtle 1px highlight glint at the top edge
        self.draw_hud_fill(bx + 8.0, by + 1.0, (bw - 16.0).max(0.0), 1.0, [1.0, 0.95, 0.84, 0.06 * a], sc);

        // Refined 4px bronze corner ticks (delicate, never chunky)
        let tick = 4.0f32.min(lw * 0.12).min(lh * 0.25);
        let hi = [(accent[0] * 1.18).min(1.0), (accent[1] * 1.15).min(1.0), (accent[2] * 1.10).min(1.0), accent[3] * 0.85];
        self.draw_hud_fill(bx, by, tick, 1.0, hi, sc);
        self.draw_hud_fill(bx, by, 1.0, tick, hi, sc);
        self.draw_hud_fill(bx + bw - tick, by, tick, 1.0, hi, sc);
        self.draw_hud_fill(bx + bw - 1.0, by, 1.0, tick, hi, sc);
        self.draw_hud_fill(bx, by + bh - 1.0, tick, 1.0, top, sc);
        self.draw_hud_fill(bx, by + bh - tick, 1.0, tick, top, sc);
        self.draw_hud_fill(bx + bw - tick, by + bh - 1.0, tick, 1.0, top, sc);
        self.draw_hud_fill(bx + bw - 1.0, by + bh - tick, 1.0, tick, top, sc);
    }

    /// Refined dark-slate interactive button with soft hover illumination, active amber underline,
    /// and crisp optional glowing indicator dot.
    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_ornate_button(
        &mut self,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        active: bool,
        accent: [f32; 4],
        pip: Option<[f32; 4]>,
        label: &str,
        sc: [u32; 4],
    ) {
        let hovered = self.hover_mx >= lx && self.hover_mx <= lx + lw && self.hover_my >= ly && self.hover_my <= ly + lh;
        let bg = if active {
            if hovered { [0.18, 0.145, 0.095, 0.96] } else { [0.14, 0.115, 0.08, 0.94] }
        } else if hovered {
            [0.14, 0.125, 0.11, 0.94]
        } else {
            [0.075, 0.070, 0.068, 0.90]
        };
        let bdr = if active {
            [0.78, 0.62, 0.34, 0.90]
        } else if hovered {
            [(accent[0] * 1.1).min(1.0), (accent[1] * 1.1).min(1.0), (accent[2] * 1.1).min(1.0), 0.78]
        } else {
            [accent[0] * 0.70, accent[1] * 0.70, accent[2] * 0.70, 0.42]
        };

        if self.ui_button_iron.is_some() {
            let tint = if active {
                if hovered { [1.22, 1.12, 0.92, 1.0] } else { [1.08, 0.98, 0.80, 1.0] }
            } else if hovered {
                [1.14, 1.08, 0.98, 1.0]
            } else {
                [0.92, 0.90, 0.86, 0.98]
            };
            self.push_quad_px(
                TexKey::UiButtonIron,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(lx),
                self.map_raw_ly(ly),
                self.map_raw_lx(lx + lw),
                self.map_raw_ly(ly + lh),
                0.0,
                0.0,
                1.0,
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
            if active {
                self.draw_hud_fill(lx + 4.0, ly + lh - 2.0, (lw - 8.0).max(2.0), 1.5, [0.95, 0.74, 0.32, 0.96], sc);
            }
        } else {
            self.draw_ui_box(lx, ly, lw, lh, bg, bdr, sc);
            self.draw_hud_fill(lx + 1.0, ly + 1.0, lw - 2.0, (lh * 0.42).min(9.0), [1.0, 0.96, 0.88, if hovered || active { 0.07 } else { 0.03 }], sc);
            if active {
                // Clean amber bottom indicator line for active state
                self.draw_hud_fill(lx + 4.0, ly + lh - 2.0, (lw - 8.0).max(2.0), 1.5, [0.92, 0.72, 0.32, 0.95], sc);
            }
        }

        let txt_col = if active || hovered {
            [0.98, 0.94, 0.84, 1.0]
        } else {
            [0.82, 0.78, 0.72, 0.95]
        };
        if let Some(pcol) = pip {
            self.draw_hud_fill(lx + 7.0, ly + lh * 0.5 - 2.0, 4.0, 4.0, pcol, sc);
            self.draw_overlay_text_centered(0, lx + lw * 0.5 + 3.5, ly + (lh - 10.0) * 0.5, txt_col, sc, label);
        } else {
            self.draw_overlay_text_centered(0, lx + lw * 0.5, ly + (lh - 10.0) * 0.5, txt_col, sc, label);
        }
    }

    /// Rich dark-fantasy glass-tube vital bar with muted jewel gradient & subtle shield sheen.
    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_vital_bar(
        &mut self,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        frac: f32,
        shield_frac: f32,
        trough: [f32; 4],
        core: [f32; 4],
        rim: [f32; 4],
        label: &str,
        sc: [u32; 4],
    ) {
        // Recessed obsidian trough + jewel liquid fill
        self.draw_hud_fill(lx + 1.0, ly + 1.0, lw - 2.0, lh - 2.0, trough, sc);
        self.draw_hud_fill(lx + 1.0, ly + 1.0, lw - 2.0, 2.5, [0.0, 0.0, 0.0, 0.48], sc);

        let fill_w = ((lw - 4.0) * frac.clamp(0.0, 1.0)).max(0.0);
        if fill_w > 0.5 {
            let deep = [core[0] * 0.46, core[1] * 0.46, core[2] * 0.46, core[3]];
            let mid = [core[0] * 0.86, core[1] * 0.86, core[2] * 0.86, core[3]];
            let sheen = [(core[0] * 1.18).min(1.0), (core[1] * 1.18).min(1.0), (core[2] * 1.18).min(1.0), core[3]];
            self.draw_hud_fill(lx + 2.0, ly + 2.0, fill_w, lh - 4.0, deep, sc);
            self.draw_hud_fill(lx + 2.0, ly + 2.0, fill_w, (lh - 4.0) * 0.62, mid, sc);
            self.draw_hud_fill(lx + 2.0, ly + 2.0, fill_w, (lh - 4.0) * 0.28, sheen, sc);
            self.draw_hud_fill(lx + 2.0, ly + 2.0, fill_w, 1.0, [1.0, 0.96, 0.90, 0.22], sc);
        }

        // Translucent ice-cyan Magic Shield overlay along top rim
        if shield_frac > 0.01 {
            let sw = (lw - 4.0) * shield_frac.clamp(0.0, 1.0);
            self.draw_hud_fill(lx + 2.0, ly + 2.0, sw, 3.0, [0.42, 0.82, 0.98, 0.86], sc);
            self.draw_hud_fill(lx + 2.0, ly + 2.0, sw, 1.0, [0.82, 0.96, 1.0, 0.80], sc);
        }

        if self.ui_bar_frame.is_some() {
            // Illustrated antique-bronze & wrought-iron bezel cutout over the liquid bar
            self.push_quad_px(
                TexKey::UiBarFrame,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(lx - 4.0),
                self.map_raw_ly(ly - 2.0),
                self.map_raw_lx(lx + lw + 4.0),
                self.map_raw_ly(ly + lh + 2.0),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 0.98],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ui_box(lx, ly, lw, lh, [0.0, 0.0, 0.0, 0.0], [rim[0], rim[1], rim[2], rim[3] * 0.55], sc);
        }

        self.draw_overlay_text_centered(0, lx + lw * 0.5, ly + (lh - 9.5) * 0.5, [0.98, 0.94, 0.86, 1.0], sc, label);
    }

    /// Classic ARPG circular glass vital orb (Ruby HP or Sapphire MP) framed by `ui_globe_frame.png`.
    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_vital_globe(
        &mut self,
        cx: f32,
        cy: f32,
        outer_sz: f32,
        frac: f32,
        shield_frac: f32,
        deep: [f32; 4],
        mid: [f32; 4],
        bright: [f32; 4],
        title: &str,
        val_lbl: &str,
        sc: [u32; 4],
    ) {
        let r = outer_sz * 0.345;
        let fill_top = cy + r - (r * 2.0 * frac.clamp(0.0, 1.0));
        let step = 1.5f32;
        let mut y = cy - r;
        while y <= cy + r {
            let dy = y - cy;
            let hw = (r * r - dy * dy).max(0.0).sqrt();
            if hw > 0.5 {
                // Dark smoked-glass backing
                self.draw_hud_fill(cx - hw, y, hw * 2.0, step + 0.5, [0.03, 0.028, 0.032, 0.96], sc);
                if y >= fill_top {
                    let depth = ((y - fill_top) / (r * 1.4).max(1.0)).clamp(0.0, 1.0);
                    let col = if (y - fill_top) < 3.0 {
                        bright
                    } else {
                        [
                            mid[0] * (1.0 - depth * 0.48) + deep[0] * (depth * 0.48),
                            mid[1] * (1.0 - depth * 0.48) + deep[1] * (depth * 0.48),
                            mid[2] * (1.0 - depth * 0.48) + deep[2] * (depth * 0.48),
                            0.98,
                        ]
                    };
                    self.draw_hud_fill(cx - hw, y, hw * 2.0, step + 0.5, col, sc);
                }
                if shield_frac > 0.01 && dy < -r * (1.0 - shield_frac.clamp(0.0, 1.0) * 0.55) {
                    self.draw_hud_fill(cx - hw * 0.94, y, hw * 1.88, step + 0.5, [0.42, 0.84, 1.0, 0.42], sc);
                }
            }
            y += step;
        }
        // Subtle hand-blown curved specular glass glint in upper-left quadrant
        self.draw_hud_fill(cx - r * 0.48, cy - r * 0.50, r * 0.28, r * 0.14, [1.0, 0.98, 0.95, 0.22], sc);
        self.draw_hud_fill(cx - r * 0.54, cy - r * 0.36, r * 0.14, r * 0.22, [1.0, 0.98, 0.95, 0.14], sc);

        // Ornate Gothic wrought-iron & gold filigree globe bezel
        if self.ui_globe_frame.is_some() {
            let half = outer_sz * 0.5;
            self.push_quad_px(
                TexKey::UiGlobeFrame,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(cx - half),
                self.map_raw_ly(cy - half),
                self.map_raw_lx(cx + half),
                self.map_raw_ly(cy + half),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        }

        self.draw_overlay_text_centered(0, cx, cy - 11.0, [0.96, 0.88, 0.68, 0.94], sc, title);
        self.draw_overlay_text_centered(0, cx, cy + 1.0, [1.0, 0.98, 0.94, 1.0], sc, val_lbl);
    }

    unsafe fn draw_hud_fill(&mut self, lx: f32, ly: f32, lw: f32, lh: f32, color: [f32; 4], sc: [u32; 4]) {
        if lw <= 0.5 || lh <= 0.5 {
            return;
        }
        let px0 = self.map_raw_lx(lx);
        let py0 = self.map_raw_ly(ly);
        let px1 = self.map_raw_lx(lx + lw);
        let py1 = self.map_raw_ly(ly + lh);
        if px1 > px0 && py1 > py0 {
            self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py0, px1, py1, 0.0, 0.0, 1.0, 1.0, color, [0.0, 0.0, 0.0, 0.0]);
        }
    }

    unsafe fn render_world_labels(&mut self, sc: [u32; 4]) {
        if self.world_labels.is_empty() {
            return;
        }
        let t = self.start_time.elapsed().as_secs_f32();
        let labels = std::mem::take(&mut self.world_labels);
        for lbl in &labels {
            let (bg, bdr, txt_col) = match lbl.kind {
                1 => ([0.14, 0.11, 0.03, 0.86], [0.96, 0.78, 0.24, 0.96], [1.0, 0.90, 0.48, 1.0]), // Gold Loot
                2 => ([0.16, 0.04, 0.05, 0.86], [0.96, 0.30, 0.28, 0.95], [1.0, 0.76, 0.74, 1.0]), // Crimson Enemy
                3 => ([0.04, 0.12, 0.16, 0.86], [0.30, 0.84, 0.98, 0.95], [0.76, 0.96, 1.0, 1.0]), // Cyan NPC/Ally
                4 => ([0.04, 0.15, 0.08, 0.86], [0.28, 0.92, 0.52, 0.95], [0.76, 1.0, 0.84, 1.0]), // Emerald Use
                _ => {
                    let pulse = 0.78 + 0.22 * (t * 6.0).sin();
                    (
                        [0.18, 0.12, 0.02, 0.92],
                        [1.0, 0.82 * pulse, 0.24, 1.0],
                        [1.0, 0.95, 0.65, 1.0],
                    )
                }
            };
            let bob = if lbl.kind == 5 { (t * 5.0).sin() * 2.5 } else { 0.0 };
            let text = if lbl.kind == 5 {
                format!("> {} <", lbl.text)
            } else {
                lbl.text.clone()
            };
            let w = (text.len() as f32 * 5.6 + 10.0).clamp(32.0, 148.0);
            let h = 13.0;
            let x = (lbl.lx - w * 0.5).clamp(4.0, (self.log_w as f32 - w - 4.0).max(4.0));
            let y = (lbl.ly - h + bob).clamp(4.0, (self.log_h as f32 - h - 4.0).max(4.0));
            self.draw_ui_box(x, y, w, h, bg, bdr, sc);
            self.draw_overlay_text(1, x + 5.0, y + 2.5, txt_col, sc, &text);
            if lbl.kind == 5 {
                // Pulsing target chevron underneath locked badge
                let cx = lbl.lx;
                let cy = y + h + 1.5;
                self.draw_hud_fill(cx - 4.0, cy, 8.0, 2.0, bdr, sc);
                self.draw_hud_fill(cx - 2.0, cy + 2.0, 4.0, 2.0, bdr, sc);
                self.draw_hud_fill(cx - 1.0, cy + 4.0, 2.0, 1.5, bdr, sc);
            }
        }
    }

    unsafe fn render_target_frame(&mut self, sc: [u32; 4]) {
        if !self.target_frame.active || self.world_batch_end == 0 {
            return;
        }
        let (_, _, _, r) = self.modern_hud_rects();
        let (x, y, w, h) = (r[0], r[1], r[2], r[3]);
        let (bdr, bar_col, name_col) = match self.target_frame.kind {
            1 => ([0.96, 0.78, 0.24, 0.92], [0.92, 0.72, 0.20, 0.95], [1.0, 0.90, 0.50, 1.0]),
            3 => ([0.34, 0.84, 0.98, 0.92], [0.22, 0.72, 0.90, 0.95], [0.78, 0.96, 1.0, 1.0]),
            4 => ([0.30, 0.90, 0.52, 0.92], [0.22, 0.80, 0.44, 0.95], [0.78, 1.0, 0.84, 1.0]),
            _ => ([0.92, 0.32, 0.30, 0.94], [0.80, 0.16, 0.18, 0.96], [1.0, 0.86, 0.84, 1.0]),
        };
        if self.ui_top_strip.is_some() {
            self.push_quad_px(
                TexKey::UiTopStrip,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(x - 10.0),
                self.map_raw_ly(y - 5.0),
                self.map_raw_lx(x + w + 10.0),
                self.map_raw_ly(y + h + 5.0),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 0.98],
                [0.0, 0.0, 0.0, 0.0],
            );
            self.draw_hud_fill(x + 8.0, y + h - 2.0, w - 16.0, 1.5, bdr, sc);
        } else {
            self.draw_ornate_frame(x, y, w, h, [0.055, 0.045, 0.045, 0.88], bdr, sc);
        }

        let title = if self.target_frame.level > 0 {
            format!("{}   (Lv. {})", self.target_frame.name, self.target_frame.level)
        } else {
            self.target_frame.name.clone()
        };
        self.draw_overlay_text(1, x + 10.0, y + 6.0, name_col, sc, &title);

        if self.target_frame.locked {
            let lx = x + w - 54.0;
            self.draw_ornate_button(lx, y + 4.5, 46.0, 15.0, true, [0.96, 0.78, 0.28, 0.96], None, "TAB X", sc);
        }

        let pct_str = format!("{}%", (self.target_frame.hp_pct * 100.0).round() as i32);
        self.draw_vital_bar(
            x + 10.0,
            y + 23.0,
            w - 20.0,
            16.0,
            self.target_frame.hp_pct,
            self.target_frame.shield_pct,
            [0.08, 0.04, 0.04, 0.96],
            bar_col,
            bdr,
            &pct_str,
            sc,
        );
    }

    unsafe fn render_modern_hud(&mut self, sc: [u32; 4]) {
        if crate::RENDER_CFG.modern_hud == 0 || self.world_batch_end == 0 {
            return;
        }
        self.ensure_login_assets();
        let (top_strip, chat_box, action_bar, _) = self.modern_hud_rects();
        let st = self.hud_state.clone();

        // 1. Top-Left Illustrated Carved-Stone Character Strip
        if self.ui_top_strip.is_some() {
            let fx = top_strip[0] - 10.0;
            let fy = top_strip[1] - 4.0;
            let fw = top_strip[2] + 20.0;
            let fh = top_strip[3] + 8.0;
            self.push_quad_px(
                TexKey::UiTopStrip,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(fx),
                self.map_raw_ly(fy),
                self.map_raw_lx(fx + fw),
                self.map_raw_ly(fy + fh),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 0.98],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ornate_frame(
                top_strip[0],
                top_strip[1],
                top_strip[2],
                top_strip[3],
                [0.038, 0.036, 0.038, 0.84],
                [0.48, 0.41, 0.30, 0.68],
                sc,
            );
        }
        // Forged gilded level badge
        let lv_lbl = format!("Lv.{}", st.level);
        if self.ui_button_iron.is_some() {
            self.push_quad_px(
                TexKey::UiButtonIron,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(top_strip[0] + 5.0),
                self.map_raw_ly(top_strip[1] + 4.5),
                self.map_raw_lx(top_strip[0] + 43.0),
                self.map_raw_ly(top_strip[1] + 21.5),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.16, 1.04, 0.78, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ui_box(
                top_strip[0] + 5.0,
                top_strip[1] + 5.0,
                38.0,
                16.0,
                [0.18, 0.14, 0.08, 0.92],
                [0.68, 0.55, 0.30, 0.78],
                sc,
            );
        }
        self.draw_overlay_text_centered(0, top_strip[0] + 24.0, top_strip[1] + 8.0, [0.98, 0.88, 0.62, 1.0], sc, &lv_lbl);

        let rank_short = if st.rank_name.is_empty() || st.rank_name == "nobody" { "Adventurer" } else { st.rank_name.as_str() };
        let phase = if self.is_night { "Night" } else { "Day" };
        let top_txt = format!("{}  |  {} {}  |  {} Gold", rank_short, phase, st.clock_text, st.gold);
        self.draw_overlay_text(0, top_strip[0] + 50.0, top_strip[1] + 8.0, [0.90, 0.85, 0.74, 0.98], sc, &top_txt);

        // Compact understated [Help] and [Quest] buttons
        let qx = top_strip[0] + top_strip[2] - 46.0;
        let hx = qx - 42.0;
        self.draw_ornate_button(hx, top_strip[1] + 4.5, 38.0, 17.0, false, [0.46, 0.42, 0.36, 0.65], None, "Help", sc);
        self.draw_ornate_button(qx, top_strip[1] + 4.5, 41.0, 17.0, false, [0.60, 0.50, 0.34, 0.70], None, "Quest", sc);

        // 2. Bottom-Left Atmospheric Chat Chronicle
        let mut sig: u64 = self.hud_chat_lines.len() as u64;
        for (line, _) in &self.hud_chat_lines {
            for b in line.bytes() {
                sig = sig.wrapping_mul(131).wrapping_add(b as u64);
            }
        }
        if sig != self.hud_last_chat_sig {
            self.hud_last_chat_sig = sig;
            self.hud_last_chat_time = Instant::now();
        }
        let chat_hov = Self::point_in_rect(self.hover_mx, self.hover_my, chat_box);
        let chat_typing = crate::RENDER_CFG.chat_focused != 0 || !st.cmdline.is_empty();
        let idle_sec = self.hud_last_chat_time.elapsed().as_secs_f32();
        let chat_alpha = if chat_hov || chat_typing {
            0.96f32
        } else if idle_sec < 8.0 {
            0.88f32
        } else {
            (0.88 - (idle_sec - 8.0) * 0.08).max(0.58)
        };

        if self.ui_chat_frame.is_some() {
            let fx = chat_box[0] - 6.0;
            let fy = chat_box[1] - 6.0;
            let fw = chat_box[2] + 12.0;
            let fh = chat_box[3] + 12.0;
            self.push_quad_px(
                TexKey::UiChatFrame,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(fx),
                self.map_raw_ly(fy),
                self.map_raw_lx(fx + fw),
                self.map_raw_ly(fy + fh),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, (0.76 + 0.24 * chat_alpha).min(0.98)],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ornate_frame(
                chat_box[0],
                chat_box[1],
                chat_box[2],
                chat_box[3],
                [0.032, 0.031, 0.033, 0.72 * chat_alpha],
                [0.44, 0.38, 0.28, 0.58 * chat_alpha],
                sc,
            );
        }

        let max_px = chat_box[2] - 28.0;
        let mut wrapped: Vec<(String, [f32; 4])> = Vec::with_capacity(self.hud_chat_lines.len() + 4);
        for (line, mut col) in self.hud_chat_lines.iter().cloned() {
            col[3] = (0.72 + 0.28 * chat_alpha).min(1.0);
            if self.measure_ttf_text(0, &line) <= max_px {
                wrapped.push((line, col));
                continue;
            }
            let mut cur = String::new();
            for word in line.split_whitespace() {
                let cand = if cur.is_empty() {
                    word.to_string()
                } else {
                    format!("{cur} {word}")
                };
                if !cur.is_empty() && self.measure_ttf_text(0, &cand) > max_px {
                    wrapped.push((cur, col));
                    cur = word.to_string();
                } else {
                    cur = cand;
                }
            }
            if !cur.is_empty() {
                wrapped.push((cur, col));
            }
        }
        let line_count = wrapped.len().min(8);
        let skip_n = wrapped.len().saturating_sub(line_count);
        let start_y = chat_box[1] + 13.0;
        for (i, (line, col)) in wrapped.into_iter().skip(skip_n).enumerate() {
            let ly = start_y + i as f32 * 14.0;
            self.draw_overlay_text(0, chat_box[0] + 15.0, ly, col, sc, &line);
        }

        // Subtle input well along bottom of chat
        let inp_y = chat_box[1] + chat_box[3] - 29.0;
        let inp_bdr = if chat_typing {
            [0.78, 0.64, 0.36, 0.88]
        } else {
            [0.34, 0.30, 0.26, 0.48 * chat_alpha]
        };
        self.draw_ui_box(
            chat_box[0] + 12.0,
            inp_y,
            chat_box[2] - 24.0,
            18.0,
            [0.020, 0.020, 0.022, 0.78 * chat_alpha],
            inp_bdr,
            sc,
        );
        let blink = ((self.start_time.elapsed().as_millis() / 480) & 1) == 0;
        let prompt = if !st.cmdline.is_empty() || chat_typing {
            let max_c = ((chat_box[2] - 28.0) / 6.2).max(18.0) as usize;
            let tail: String = if st.cmdline.len() > max_c {
                st.cmdline.chars().skip(st.cmdline.len() - max_c).collect()
            } else {
                st.cmdline.clone()
            };
            format!("> {}{}", tail, if blink { "_" } else { "" })
        } else if crate::RENDER_CFG.action_keys != 0 {
            "Enter to chat  |  E Use  |  I Bag  |  K Skills".to_string()
        } else {
            "Press Enter to chat".to_string()
        };
        let p_col = if chat_typing {
            [0.98, 0.94, 0.84, 1.0]
        } else {
            [0.62, 0.59, 0.54, 0.72 * chat_alpha]
        };
        self.draw_overlay_text(0, chat_box[0] + 17.0, inp_y + 4.0, p_col, sc, &prompt);

        // 3. Slim Active Buff Pills floating cleanly above the Action Dock
        let mut bx = action_bar[0] + 8.0;
        let buff_y = action_bar[1] - 21.0;
        let buffs: [(&str, f32, i32, [f32; 4]); 4] = [
            ("Bless", st.bless_pct, st.bless_sec, [0.88, 0.70, 0.28, 0.90]),
            ("Potion", st.potion_pct, st.potion_sec, [0.30, 0.80, 0.48, 0.90]),
            ("Freeze", st.freeze_pct, st.freeze_sec, [0.42, 0.78, 0.95, 0.90]),
            ("Rage", (st.rage as f32 / 100.0).clamp(0.0, 1.0), st.rage, [0.88, 0.34, 0.28, 0.90]),
        ];
        for (name, pct, sec, col) in buffs {
            if sec > 0 {
                let bw = 72.0;
                if self.ui_button_iron.is_some() {
                    self.push_quad_px(
                        TexKey::UiButtonIron,
                        BlendKind::Alpha,
                        sc,
                        self.map_raw_lx(bx),
                        self.map_raw_ly(buff_y),
                        self.map_raw_lx(bx + bw),
                        self.map_raw_ly(buff_y + 18.0),
                        0.0,
                        0.0,
                        1.0,
                        1.0,
                        [0.98, 0.94, 0.88, 0.98],
                        [0.0, 0.0, 0.0, 0.0],
                    );
                } else {
                    self.draw_ui_box(bx, buff_y, bw, 16.0, [0.04, 0.038, 0.040, 0.88], [col[0], col[1], col[2], 0.55], sc);
                }
                self.draw_hud_fill(bx + 3.0, buff_y + 15.0, (bw - 6.0) * pct.clamp(0.0, 1.0), 1.5, col, sc);
                let txt = if name == "Rage" {
                    format!("Rage {}", sec)
                } else {
                    format!("{} {}s", name, sec)
                };
                self.draw_overlay_text_centered(0, bx + bw * 0.5, buff_y + 3.5, [0.96, 0.92, 0.82, 0.98], sc, &txt);
                bx += bw + 5.0;
            }
        }

        // 4. Option A — Classic ARPG Globes (HP left | Focused Combat Dock | MP right) + Bottom-Right Nav
        let (ax, ay, aw, ah) = (action_bar[0], action_bar[1], action_bar[2], action_bar[3]);
        let globe_sz = 104.0f32;
        let globe_cy = ay + ah * 0.5 + 1.0;
        let hp_cx = ax - 48.0;
        let mp_cx = ax + aw + 48.0;

        if self.ui_action_bar.is_some() {
            let pad_x = 18.0;
            let pad_top = 12.0;
            let pad_bot = 11.0;
            let fx = ax - pad_x;
            let fy = ay - pad_top;
            let fw = aw + pad_x * 2.0;
            let fh = ah + pad_top + pad_bot;
            self.push_quad_px(
                TexKey::UiActionBar,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(fx),
                self.map_raw_ly(fy),
                self.map_raw_lx(fx + fw),
                self.map_raw_ly(fy + fh),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ornate_frame(
                ax,
                ay,
                aw,
                ah,
                [0.038, 0.036, 0.038, 0.90],
                [0.52, 0.44, 0.32, 0.72],
                sc,
            );
        }

        // Hover tooltip tracking
        let mut tip: Option<&str> = None;
        let hm = (self.hover_mx, self.hover_my);
        if (hm.0 - hp_cx).hypot(hm.1 - globe_cy) <= globe_sz * 0.40 {
            tip = Some(if st.shield > 0 { "Health & Magic Shield" } else { "Health (HP)" });
        } else if (hm.0 - mp_cx).hypot(hm.1 - globe_cy) <= globe_sz * 0.40 {
            tip = Some("Mana (MP) — Used for spells");
        }

        // Row 1: Recessed Quickslots (F1-F4) | Stance (Walk/Fast/Sneak) | Interact [E]
        let r1_y = ay + 7.0;
        let slot_h = 26.0;
        let slot_w = 34.0;
        let mut px = ax + 10.0;
        for i in 0..4 {
            let has_item = st.fkey_items[i] != 0;
            let slot_rect = [px, r1_y, slot_w, slot_h];
            let hov = Self::point_in_rect(hm.0, hm.1, slot_rect);
            if hov {
                tip = Some(if has_item {
                    "Quick Slot — Click or press F-key to use"
                } else {
                    "Empty Quick Slot — Bind an item for F-key use"
                });
            }
            if self.ui_button_iron.is_some() {
                let tint = if has_item {
                    if hov { [1.22, 1.12, 0.90, 1.0] } else { [1.06, 0.96, 0.78, 1.0] }
                } else if hov {
                    [1.08, 1.02, 0.94, 1.0]
                } else {
                    [0.78, 0.76, 0.72, 0.95]
                };
                self.push_quad_px(
                    TexKey::UiButtonIron,
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(px),
                    self.map_raw_ly(r1_y),
                    self.map_raw_lx(px + slot_w),
                    self.map_raw_ly(r1_y + slot_h),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    tint,
                    [0.0, 0.0, 0.0, 0.0],
                );
            } else {
                self.draw_ui_box(px, r1_y, slot_w, slot_h, [0.05, 0.048, 0.046, 0.92], [0.46, 0.38, 0.26, 0.72], sc);
            }
            if has_item {
                // Warm amber gem indicator cleanly tucked lower-right of hotkey tag
                self.draw_hud_fill(px + slot_w - 12.0, r1_y + 13.0, 7.0, 7.0, [0.92, 0.68, 0.24, 0.94], sc);
                self.draw_hud_fill(px + slot_w - 10.0, r1_y + 14.5, 3.0, 3.0, [1.0, 0.94, 0.72, 0.88], sc);
                self.draw_hud_fill(px + 4.0, r1_y + slot_h - 2.0, slot_w - 8.0, 1.5, [0.95, 0.74, 0.32, 0.96], sc);
            } else {
                self.draw_overlay_text_centered(0, px + slot_w * 0.5, r1_y + 12.5, [0.48, 0.44, 0.40, 0.65], sc, "-");
            }
            let fk = format!("F{}", i + 1);
            self.draw_overlay_text(0, px + 4.0, r1_y + 2.0, [0.88, 0.76, 0.50, 0.96], sc, &fk);
            px += 37.0;
        }

        // Subtle engraved vertical divider separating Quickslots from Actions
        self.draw_hud_fill(px + 3.0, r1_y + 3.0, 1.0, slot_h - 6.0, [0.58, 0.48, 0.32, 0.55], sc);
        px += 10.0;

        let (spd_lbl, spd_pip) = match st.pspeed {
            1 => ("Fast", [0.95, 0.76, 0.28, 1.0]),
            2 => ("Sneak", [0.44, 0.78, 0.98, 1.0]),
            _ => ("Walk", [0.50, 0.82, 0.54, 1.0]),
        };
        if Self::point_in_rect(hm.0, hm.1, [px, r1_y, 66.0, slot_h]) {
            tip = Some("Movement Stance — Click to cycle Walk / Fast / Sneak");
        }
        self.draw_ornate_button(px, r1_y, 66.0, slot_h, false, [0.52, 0.45, 0.34, 0.78], Some(spd_pip), spd_lbl, sc);
        px += 70.0;

        let act_w = (ax + aw - 10.0 - px).max(62.0);
        if Self::point_in_rect(hm.0, hm.1, [px, r1_y, act_w, slot_h]) {
            tip = Some("Interact [E] — Loot, open doors, or talk nearby");
        }
        self.draw_ornate_button(px, r1_y, act_w, slot_h, false, [0.42, 0.72, 0.50, 0.82], Some([0.38, 0.86, 0.54, 1.0]), "Interact", sc);

        // Row 2: Full-width Endurance (EN) Bar + slim golden XP hairline
        let en_x = ax + 10.0;
        let en_y = ay + 38.0;
        let en_w = aw - 20.0;
        let en_h = 14.0;
        if Self::point_in_rect(hm.0, hm.1, [en_x, en_y, en_w, en_h]) {
            tip = Some("Endurance (EN) — Used for running & attacks");
        }
        let en_frac = (st.endurance as f32 / st.max_endurance.max(1) as f32).clamp(0.0, 1.0);
        let en_lbl = format!("EN  {} / {}", st.endurance, st.max_endurance);
        self.draw_vital_bar(
            en_x, en_y, en_w, en_h, en_frac, 0.0,
            [0.035, 0.075, 0.048, 0.94],
            [0.18, 0.56, 0.32, 0.96],
            [0.36, 0.58, 0.42, 0.85],
            &en_lbl,
            sc,
        );

        let xp_y = ay + ah - 7.0;
        self.draw_hud_fill(en_x, xp_y, en_w, 3.0, [0.02, 0.02, 0.02, 0.88], sc);
        let xp_fw = en_w * st.exp_pct;
        if xp_fw > 0.5 {
            self.draw_hud_fill(en_x, xp_y, xp_fw, 3.0, [0.82, 0.64, 0.22, 0.96], sc);
            self.draw_hud_fill(en_x, xp_y, xp_fw, 1.0, [1.0, 0.88, 0.52, 0.78], sc);
        }

        // Flanking Ruby HP Globe (left) & Sapphire MP Globe (right)
        let hp_frac = (st.hp as f32 / st.max_hp.max(1) as f32).clamp(0.0, 1.0);
        let sh_frac = if st.max_shield > 0 {
            (st.shield as f32 / st.max_shield as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let hp_val = format!("{}/{}", st.hp, st.max_hp);
        self.draw_vital_globe(
            hp_cx,
            globe_cy,
            globe_sz,
            hp_frac,
            sh_frac,
            [0.30, 0.05, 0.06, 0.98],
            [0.72, 0.14, 0.16, 0.98],
            [0.98, 0.42, 0.38, 0.98],
            "HP",
            &hp_val,
            sc,
        );

        let mn_frac = (st.mana as f32 / st.max_mana.max(1) as f32).clamp(0.0, 1.0);
        let mn_val = format!("{}/{}", st.mana, st.max_mana);
        self.draw_vital_globe(
            mp_cx,
            globe_cy,
            globe_sz,
            mn_frac,
            0.0,
            [0.05, 0.12, 0.32, 0.98],
            [0.16, 0.42, 0.86, 0.98],
            [0.48, 0.76, 1.0, 0.98],
            "MP",
            &mn_val,
            sc,
        );

        // Compact Bottom-Right Panel Nav Strip: Bag | Skills | Menu
        let nav = self.nav_strip_rect();
        let bag_on = crate::RENDER_CFG.drawer_mode == 1 || st.con_cnt > 0;
        let skl_on = crate::RENDER_CFG.drawer_mode == 2;
        let f12_on = crate::RENDER_CFG.show_overlay != 0;
        if Self::point_in_rect(hm.0, hm.1, [nav[0], nav[1], 60.0, nav[3]]) {
            tip = Some("Inventory & Equipment [I]");
        } else if Self::point_in_rect(hm.0, hm.1, [nav[0] + 64.0, nav[1], 60.0, nav[3]]) {
            tip = Some("Character Skills [K]");
        } else if Self::point_in_rect(hm.0, hm.1, [nav[0] + 128.0, nav[1], 60.0, nav[3]]) {
            tip = Some("Engine & Graphics Settings [F12]");
        }
        self.draw_ornate_button(nav[0], nav[1], 60.0, nav[3], bag_on, [0.64, 0.52, 0.32, 0.82], None, "Bag", sc);
        self.draw_ornate_button(nav[0] + 64.0, nav[1], 60.0, nav[3], skl_on, [0.46, 0.58, 0.74, 0.82], None, "Skills", sc);
        self.draw_ornate_button(nav[0] + 128.0, nav[1], 60.0, nav[3], f12_on, [0.54, 0.48, 0.38, 0.82], None, "Menu", sc);

        // One-line contextual hover tooltip floating cleanly above the combat dock
        if let Some(txt) = tip {
            let tw = self.measure_ttf_text(0, txt) + 20.0;
            let tx = (ax + aw * 0.5 - tw * 0.5).floor();
            let ty = ay - 36.0;
            self.draw_ui_box(tx, ty, tw, 18.0, [0.03, 0.028, 0.030, 0.92], [0.58, 0.48, 0.32, 0.78], sc);
            self.draw_overlay_text_centered(0, tx + tw * 0.5, ty + 4.0, [0.96, 0.90, 0.76, 1.0], sc, txt);
        }
    }

    unsafe fn render_popups_and_overlay(&mut self) {
        self.ensure_fonts();
        let sc = self.full_viewport_scissor();
        let now = crate::util::ticks_ms();

        if self.tuning.photo_mode {
            return;
        }

        // 0. Floating Alt-Highlight / Tab-Locked World Labels & Top-Center Target Frame
        self.render_world_labels(sc);
        self.render_target_frame(sc);
        self.render_modern_hud(sc);

        // 1. Floating XP / Gold / HP popups
        let active_popups: Vec<(String, f32, f32, [f32; 4])> = self
            .popups
            .iter_mut()
            .filter_map(|p| {
                if !p.active {
                    return None;
                }
                let elapsed = now.wrapping_sub(p.start_ms);
                if elapsed >= p.dur_ms {
                    p.active = false;
                    return None;
                }
                let t = elapsed as f32 / p.dur_ms as f32;
                let py = p.y - t * 38.0;
                let alpha = if t < 0.7 { 1.0 } else { 1.0 - (t - 0.7) / 0.3 };
                Some((
                    p.text.clone(),
                    p.x,
                    py,
                    [p.r as f32 / 255.0, p.g as f32 / 255.0, p.b as f32 / 255.0, alpha],
                ))
            })
            .collect();

        for (txt, px, py, col) in active_popups {
            self.draw_overlay_text(2, px + 1.0, py + 1.0, [0.0, 0.0, 0.0, col[3]], sc, &txt);
            self.draw_overlay_text(2, px, py, col, sc, &txt);
        }

        // 2. Quiet Top-Right FPS / Backend / Zoom Status Pill (F7)
        if crate::RENDER_CFG.show_fps != 0 {
            let z = crate::RENDER_CFG.zoom;
            let pill = format!(
                "{:.0} FPS  |  {}  |  {:.2}x",
                self.cur_fps, self.backend_name, z
            );
            let w = 166.0f32;
            let x = self.log_w as f32 - w - 12.0;
            if self.ui_top_strip.is_some() {
                self.push_quad_px(
                    TexKey::UiTopStrip,
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(x - 8.0),
                    self.map_raw_ly(6.0),
                    self.map_raw_lx(x + w + 8.0),
                    self.map_raw_ly(33.0),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    [0.92, 0.90, 0.86, 0.92],
                    [0.0, 0.0, 0.0, 0.0],
                );
            } else {
                self.draw_ornate_frame(x, 10.0, w, 20.0, [0.035, 0.034, 0.036, 0.78], [0.42, 0.37, 0.29, 0.58], sc);
            }
            self.draw_overlay_text_centered(0, x + w * 0.5, 15.0, [0.88, 0.83, 0.72, 0.96], sc, &pill);
        }

        // 3. Compact RPG Session Telemetry Pill (XP/hr & Gold/hr)
        if self.tuning.show_rpg_stats && (self.session_exp > 0 || self.session_gold > 0) {
            let elapsed_hr = (self.session_start.elapsed().as_secs_f64() / 3600.0).max(1.0 / 3600.0);
            let exp_hr = (self.session_exp as f64 / elapsed_hr) as i64;
            let gold_hr = (self.session_gold as f64 / elapsed_hr) as i64;
            let stats = format!(
                "XP/hr: {}k  |  Gold/hr: {}g",
                exp_hr / 1000,
                gold_hr
            );
            let w = 228.0f32;
            let x = self.log_w as f32 - w - 10.0;
            self.draw_ui_box(x, 30.0, w, 18.0, [0.04, 0.08, 0.06, 0.82], [0.35, 0.68, 0.46, 0.78], sc);
            self.draw_overlay_text_centered(1, x + w * 0.5, 33.5, [0.78, 0.98, 0.82, 1.0], sc, &stats);
        }

        // 4. Live GPU Corner Minimap / Radar
        self.render_minimap(sc);

        // 5. Interactive 3-Tab Ornate Medieval F12 Remaster & Shader Panel
        if crate::RENDER_CFG.show_overlay != 0 {
            let (ox, oy, pw, ph) = self.panel_rect();
            if self.ui_drawer_panel.is_some() {
                self.push_quad_px(
                    TexKey::UiDrawerPanel,
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(ox - 10.0),
                    self.map_raw_ly(oy - 10.0),
                    self.map_raw_lx(ox + pw + 10.0),
                    self.map_raw_ly(oy + ph + 10.0),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    [1.0, 1.0, 1.0, 0.98],
                    [0.0, 0.0, 0.0, 0.0],
                );
            } else {
                self.draw_ornate_frame(ox, oy, pw, ph, [0.052, 0.046, 0.042, 0.93], [0.78, 0.62, 0.34, 0.94], sc);
            }
            self.draw_overlay_text(
                2,
                ox + 12.0,
                oy + 6.0,
                [0.98, 0.88, 0.58, 1.0],
                sc,
                "Astonia 3 Remaster Engine (F12)",
            );

            // 3 Tab Buttons
            let tab_names = ["1. Lighting & RT", "2. VFX & Post", "3. UI & Controls"];
            let tab_y = oy + 26.0;
            let tab_h = 20.0;
            let tab_w = (pw - 28.0) / 3.0;
            for (t, name) in tab_names.iter().enumerate() {
                let tx = ox + 10.0 + t as f32 * (tab_w + 4.0);
                let active = self.tuning.f12_tab == t;
                self.draw_ornate_button(tx, tab_y, tab_w, tab_h, active, [0.64, 0.54, 0.36, 0.85], None, name, sc);
            }

            let fx_str = match crate::RENDER_CFG.shader_mode {
                2 => "FX: Full HDR",
                1 => "FX: CAS Only",
                _ => "FX: Raw OFF",
            };
            let weather_str = match self.tuning.weather_mode {
                1 => "Weather: Rain",
                2 => "Weather: Snow",
                3 => "Weather: Ash",
                _ => "Weather: Clear",
            };
            let dbg_str = match self.tuning.debug_view {
                1 => "Debug: RT-GI",
                2 => "Debug: RT-AO",
                3 => "Debug: Grid",
                4 => "Debug: Normals",
                5 => "Debug: Bloom",
                _ => "Debug: Normal",
            };
            let hdr_str = if self.hdr_format_opt.is_none() {
                "HDR10: SDR Only"
            } else if self.tuning.hdr_output {
                "HDR10 Output: ON"
            } else {
                "HDR10 Output: OFF"
            };

            let vp_mode_str = if crate::RENDER_CFG.widescreen != 0 {
                "View [F9]: Dynamic"
            } else {
                "View [F9]: 4:3"
            };
            let toggles: [(&str, bool); 8] = match self.tuning.f12_tab {
                0 => [
                    (fx_str, crate::RENDER_CFG.shader_mode > 0),
                    (if self.tuning.rtgi_enabled { "Ray-Traced GI: ON" } else { "Ray-Traced GI: OFF" }, self.tuning.rtgi_enabled),
                    (if self.tuning.sun_shadows { "24h Sun/Moon: ON" } else { "24h Sun/Moon: OFF" }, self.tuning.sun_shadows),
                    (if self.tuning.water_fx { "Water/Lava: ON" } else { "Water/Lava: OFF" }, self.tuning.water_fx),
                    (if self.tuning.water_reflections { "Water Reflect: ON" } else { "Water Reflect: OFF" }, self.tuning.water_reflections),
                    (if self.tuning.shadows_enabled { "Contact Shadows: ON" } else { "Contact Shadows: OFF" }, self.tuning.shadows_enabled),
                    (if self.tuning.distortion_fx { "Shockwaves: ON" } else { "Shockwaves: OFF" }, self.tuning.distortion_fx),
                    (if self.tuning.dof_strength > 0.05 { "Tilt-Shift DoF: ON" } else { "Tilt-Shift DoF: OFF" }, self.tuning.dof_strength > 0.05),
                ],
                1 => [
                    (if self.tuning.particles_enabled { "GPU Particles: ON" } else { "GPU Particles: OFF" }, self.tuning.particles_enabled),
                    (weather_str, self.tuning.weather_mode > 0),
                    (if crate::RENDER_CFG.sprites_enabled != 0 { "HD Sprites: ON" } else { "HD Sprites: OFF" }, crate::RENDER_CFG.sprites_enabled != 0),
                    (if crate::RENDER_CFG.interp_enabled != 0 { "120 FPS Interp: ON" } else { "120 FPS Interp: OFF" }, crate::RENDER_CFG.interp_enabled != 0),
                    (hdr_str, self.tuning.hdr_output && self.hdr_format_opt.is_some()),
                    (if self.tuning.distortion_fx { "Heat/Shake: ON" } else { "Heat/Shake: OFF" }, self.tuning.distortion_fx),
                    (if self.tuning.audio_occlusion { "3D Audio RT: ON" } else { "3D Audio RT: OFF" }, self.tuning.audio_occlusion),
                    (if self.tuning.photo_mode { "Photo Mode: ON" } else { "Photo Mode [Ctrl+P]" }, self.tuning.photo_mode),
                ],
                _ => [
                    (if self.tuning.show_minimap { "Radar [Ctrl+M]: ON" } else { "Radar [Ctrl+M]: OFF" }, self.tuning.show_minimap),
                    (if self.tuning.native_unit_bars { "HD Unit Bars: ON" } else { "HD Unit Bars: OFF" }, self.tuning.native_unit_bars),
                    (if crate::RENDER_CFG.modern_hud != 0 { "Modern HUD [Ctrl+H]: ON" } else { "Modern HUD [Ctrl+H]: OFF" }, crate::RENDER_CFG.modern_hud != 0),
                    (if crate::RENDER_CFG.action_keys != 0 { "Action Keys (E): ON" } else { "Action Keys (E): OFF" }, crate::RENDER_CFG.action_keys != 0),
                    (if crate::RENDER_CFG.fonts_enabled != 0 { "World Font: TrueType" } else { "World Font: Classic" }, crate::RENDER_CFG.fonts_enabled != 0),
                    (vp_mode_str, crate::RENDER_CFG.widescreen > 0),
                    (dbg_str, self.tuning.debug_view > 0),
                    (if self.tuning.photo_mode { "Photo Mode: ON" } else { "Photo Mode [Ctrl+P]" }, self.tuning.photo_mode),
                ],
            };

            let btn_y0 = oy + 54.0;
            let btn_h = 20.0;
            let btn_gap = 24.0;
            let col_w = (pw - 28.0) * 0.5;
            for (i, (label, active)) in toggles.iter().enumerate() {
                let row = i / 2;
                let col = i % 2;
                let bx = ox + if col == 0 { 10.0 } else { 18.0 + col_w };
                let by = btn_y0 + row as f32 * btn_gap;
                let hovered = self.hover_mx >= bx
                    && self.hover_mx <= bx + col_w
                    && self.hover_my >= by
                    && self.hover_my <= by + btn_h;
                let bg = if *active {
                    if hovered { [0.16, 0.38, 0.54, 0.96] } else { [0.11, 0.27, 0.42, 0.92] }
                } else if hovered {
                    [0.20, 0.23, 0.30, 0.96]
                } else {
                    [0.09, 0.11, 0.16, 0.88]
                };
                let bdr = if *active { [0.46, 0.82, 1.0, 0.95] } else { [0.42, 0.46, 0.56, 0.76] };
                self.draw_ui_box(bx, by, col_w, btn_h, bg, bdr, sc);
                self.draw_overlay_text(1, bx + 8.0, by + 4.5, [0.95, 0.97, 1.0, 1.0], sc, label);
            }

            let z = crate::RENDER_CFG.zoom;
            let sfx = crate::audio::get_sfx_vol();
            let mus = crate::audio::get_music_vol();
            let rev = crate::audio::get_reverb_pct();

            let sliders: Vec<(&str, f32, String)> = match self.tuning.f12_tab {
                0 => vec![
                    ("Point Lights", self.tuning.light_strength * 0.5, format!("{:.1}x", self.tuning.light_strength)),
                    ("2.5D Normals", self.tuning.normal_strength, format!("{}%", (self.tuning.normal_strength * 100.0).round() as i32)),
                    ("Volumetric Fog", self.tuning.fog_strength, format!("{}%", (self.tuning.fog_strength * 100.0).round() as i32)),
                    ("Moonlit Tint", self.tuning.night_tint, format!("{}%", (self.tuning.night_tint * 100.0).round() as i32)),
                    ("Kawase Bloom", self.tuning.bloom_intensity, format!("{}%", (self.tuning.bloom_intensity * 100.0).round() as i32)),
                    ("Camera Zoom", ((z - 0.75) / 1.25).clamp(0.0, 1.0), format!("{:.2}x", z)),
                ],
                1 => vec![
                    ("Tilt-Shift DoF", self.tuning.dof_strength, format!("{}%", (self.tuning.dof_strength * 100.0).round() as i32)),
                    ("CAS Sharpen", self.tuning.cas_sharpness, format!("{}%", (self.tuning.cas_sharpness * 100.0).round() as i32)),
                    ("WGSL Upscale", self.tuning.gpu_upscale, format!("{}%", (self.tuning.gpu_upscale * 100.0).round() as i32)),
                    ("Weather Int.", self.tuning.weather_intensity, format!("{}%", (self.tuning.weather_intensity * 100.0).round() as i32)),
                    ("SFX Volume", sfx as f32 / 100.0, format!("{}%", sfx)),
                    ("Music Volume", mus as f32 / 100.0, format!("{}%", mus)),
                    ("Space Reverb", rev as f32 / 100.0, format!("{}%", rev)),
                ],
                _ => {
                    let vs = crate::RENDER_CFG.view_scale;
                    vec![
                        ("View Scale", (vs - 1.0).clamp(0.0, 1.0), format!("{:.2}x", vs)),
                        ("Tilt-Shift DoF", self.tuning.dof_strength, format!("{}%", (self.tuning.dof_strength * 100.0).round() as i32)),
                        ("Camera Zoom", ((z - 0.75) / 1.25).clamp(0.0, 1.0), format!("{:.2}x", z)),
                    ]
                }
            };

            let slider_x = ox + 170.0;
            let slider_w = pw - 236.0;
            let slider_y0 = oy + 158.0;
            let slider_step = 19.0;

            for (idx, (name, frac, val_str)) in sliders.iter().enumerate() {
                let sy = slider_y0 + idx as f32 * slider_step;
                self.draw_overlay_text(0, ox + 12.0, sy + 2.0, [0.90, 0.94, 0.98, 1.0], sc, name);
                self.draw_ui_box(slider_x, sy + 4.0, slider_w, 8.0, [0.07, 0.09, 0.14, 0.96], [0.38, 0.45, 0.58, 0.85], sc);
                let fw = (slider_w * frac.clamp(0.0, 1.0)).max(2.0);
                self.draw_hud_fill(slider_x + 1.0, sy + 5.0, fw - 2.0, 6.0, [0.32, 0.76, 1.0, 0.96], sc);
                let kx = slider_x + slider_w * frac.clamp(0.0, 1.0) - 3.0;
                self.draw_ui_box(kx, sy + 1.5, 6.0, 13.0, [0.96, 0.98, 1.0, 1.0], [0.22, 0.46, 0.72, 1.0], sc);
                self.draw_overlay_text(1, slider_x + slider_w + 10.0, sy + 2.5, [0.82, 0.94, 1.0, 1.0], sc, val_str);
            }

            // Live GPU Telemetry readout on Tab 2
            if self.tuning.f12_tab == 2 {
                let stats1 = format!(
                    "Atlas: {} pages (2048px) | Batches: {} | Lights: {}",
                    self.atlas.pages.len(),
                    self.last_batch_count,
                    self.frame_lights.len()
                );
                let stats2 = format!(
                    "View: {}x{} (Window {}x{}) | Hour: {:02}:00",
                    self.log_w,
                    self.log_h,
                    self.targets.width,
                    self.targets.height,
                    self.env_hour,
                );
                self.draw_overlay_text(0, ox + 12.0, oy + 224.0, [0.76, 0.92, 0.98, 0.95], sc, &stats1);
                self.draw_overlay_text(0, ox + 12.0, oy + 242.0, [0.80, 0.96, 0.82, 0.95], sc, &stats2);
                self.draw_overlay_text(1, ox + 12.0, oy + 264.0, [0.92, 0.86, 0.68, 0.95], sc, "Tab: Target  |  Alt: Highlight  |  Ctrl+E: Use  |  Ctrl+H: HUD");
            }

            // Bottom action buttons
            let act_y = oy + ph - 30.0;
            let half_act = (pw - 32.0) * 0.5;
            self.draw_ui_box(ox + 12.0, act_y, half_act, 21.0, [0.11, 0.28, 0.18, 0.94], [0.42, 0.90, 0.56, 0.94], sc);
            self.draw_overlay_text_centered(1, ox + 12.0 + half_act * 0.5, act_y + 5.0, [0.90, 1.0, 0.94, 1.0], sc, "Reload Shaders [Ctrl+R]");

            self.draw_ui_box(ox + 20.0 + half_act, act_y, half_act, 21.0, [0.26, 0.13, 0.14, 0.94], [0.86, 0.46, 0.48, 0.90], sc);
            self.draw_overlay_text_centered(1, ox + 20.0 + half_act * 1.5, act_y + 5.0, [1.0, 0.90, 0.90, 1.0], sc, "Reset Defaults");
        }
    }

    pub fn logical_size(&self) -> (f32, f32) {
        (self.log_w as f32, self.log_h as f32)
    }

    fn decode_embedded_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = dec.read_info().ok()?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let w = info.width;
        let h = info.height;
        let raw = &buf[..info.buffer_size()];
        let rgba = match info.color_type {
            png::ColorType::Rgba => raw.to_vec(),
            png::ColorType::Rgb => {
                let mut out = Vec::with_capacity((w * h * 4) as usize);
                for ch in raw.chunks_exact(3) {
                    out.extend_from_slice(&[ch[0], ch[1], ch[2], 255]);
                }
                out
            }
            png::ColorType::GrayscaleAlpha => {
                let mut out = Vec::with_capacity((w * h * 4) as usize);
                for ch in raw.chunks_exact(2) {
                    out.extend_from_slice(&[ch[0], ch[0], ch[0], ch[1]]);
                }
                out
            }
            png::ColorType::Grayscale => {
                let mut out = Vec::with_capacity((w * h * 4) as usize);
                for &v in raw {
                    out.extend_from_slice(&[v, v, v, 255]);
                }
                out
            }
            _ => return None,
        };
        Some((w, h, rgba))
    }

    fn ensure_login_assets(&mut self) {
        if self.login_assets_ready {
            return;
        }
        // Serif medieval typography (Georgia) for classic dark-fantasy CRPG login screen
        let specs = [(24, false, 10.5f32), (28, true, 12.5f32)];
        for (i, (px, bold, lh)) in specs.into_iter().enumerate() {
            let data = font::rasterize_ttf_atlas_face("Georgia", px, bold, lh);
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
            self.login_fonts[i] = TtfSlot {
                tex: Some(tex),
                raster_px: data.raster_px,
                logical_h: data.logical_h,
                glyphs: data.glyphs,
            };
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/login_bg.png")) {
            self.login_bg = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/login_banner.png")) {
            self.login_banner = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/ui_action_bar.png")) {
            self.ui_action_bar = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/ui_login_panel.png")) {
            self.ui_login_panel = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/ui_crest_astonia.png")) {
            self.ui_crest_astonia = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/ui_radar_frame.png")) {
            self.ui_radar_frame = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/ui_top_strip.png")) {
            self.ui_top_strip = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/ui_chat_frame.png")) {
            self.ui_chat_frame = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/ui_button_crimson.png")) {
            self.ui_button_crimson = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/ui_button_iron.png")) {
            self.ui_button_iron = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/ui_bar_frame.png")) {
            self.ui_bar_frame = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/ui_drawer_panel.png")) {
            self.ui_drawer_panel = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../moac/res/ui_globe_frame.png")) {
            self.ui_globe_frame = Some(Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                w,
                h,
                &rgba,
            ));
        }

        self.login_assets_ready = true;
    }

    fn measure_login_text(&self, font_idx: usize, scale: f32, text: &str) -> f32 {
        let slot = &self.login_fonts[font_idx.min(1)];
        let fscale = (slot.logical_h / slot.raster_px as f32) * scale;
        let mut w = 0.0f32;
        for b in text.bytes() {
            if (32..127).contains(&b) {
                let g = slot.glyphs[b as usize];
                if g.valid {
                    w += g.adv_x * fscale;
                }
            }
        }
        w
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_login_text(
        &mut self,
        font_idx: usize,
        scale: f32,
        lx: f32,
        ly: f32,
        color: [f32; 4],
        sc: [u32; 4],
        text: &str,
    ) -> f32 {
        let fidx = font_idx.min(1);
        let fscale = (self.login_fonts[fidx].logical_h / self.login_fonts[fidx].raster_px as f32) * scale;
        let inv_w = 1.0 / TTF_ATLAS_W as f32;
        let inv_h = 1.0 / TTF_ATLAS_H as f32;
        let mut cur_x = lx;

        for b in text.bytes() {
            if !(32..127).contains(&b) {
                continue;
            }
            let g = self.login_fonts[fidx].glyphs[b as usize];
            if g.valid && g.w > 0 && g.h > 0 {
                let cx = (b as u32 % TTF_COLS) * TTF_CELL_W;
                let cy = (b as u32 / TTF_COLS) * TTF_CELL_H;
                let u0 = cx as f32 * inv_w;
                let v0 = cy as f32 * inv_h;
                let u1 = (cx + g.w) as f32 * inv_w;
                let v1 = (cy + g.h) as f32 * inv_h;

                let gx0 = cur_x + g.off_x as f32 * fscale;
                let gy0 = ly + g.off_y as f32 * fscale;
                let gx1 = gx0 + g.w as f32 * fscale;
                let gy1 = gy0 + g.h as f32 * fscale;

                let px0 = self.map_raw_lx(gx0);
                let py0 = self.map_raw_ly(gy0);
                let px1 = self.map_raw_lx(gx1);
                let py1 = self.map_raw_ly(gy1);

                self.push_quad_px(
                    TexKey::LoginFont(fidx),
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
                    [0.0, 0.0, 1.0, 0.0],
                );
            }
            if g.valid {
                cur_x += g.adv_x * fscale;
            }
        }
        cur_x
    }

    /// Beveled forged-iron & antique-bronze medieval frame (with optional corner rivets).
    #[allow(clippy::too_many_arguments)]
    fn draw_forged_frame(
        &mut self,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        fill: [f32; 4],
        hi: [f32; 4],
        lo: [f32; 4],
        rivets: bool,
        sc: [u32; 4],
    ) {
        let px0 = self.map_raw_lx(lx);
        let py0 = self.map_raw_ly(ly);
        let px1 = self.map_raw_lx(lx + lw);
        let py1 = self.map_raw_ly(ly + lh);

        // Main stone/iron fill
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py0, px1, py1, 0.0, 0.0, 1.0, 1.0, fill, [0.0, 0.0, 1.0, 0.0]);

        // Top & left burnished bronze highlight bevel
        let t = 1.4;
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py0, px1, py0 + t, 0.0, 0.0, 1.0, 1.0, hi, [0.0, 0.0, 1.0, 0.0]);
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py0, px0 + t, py1, 0.0, 0.0, 1.0, 1.0, hi, [0.0, 0.0, 1.0, 0.0]);
        // Bottom & right forged shadow bevel
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px0, py1 - t, px1, py1, 0.0, 0.0, 1.0, 1.0, lo, [0.0, 0.0, 1.0, 0.0]);
        self.push_quad_px(TexKey::White, BlendKind::Alpha, sc, px1 - t, py0, px1, py1, 0.0, 0.0, 1.0, 1.0, lo, [0.0, 0.0, 1.0, 0.0]);

        if rivets {
            let rv = [0.68, 0.54, 0.34, 0.90];
            let inset = 4.5;
            let sz = 2.6;
            for (rx, ry) in [
                (lx + inset, ly + inset),
                (lx + lw - inset - sz, ly + inset),
                (lx + inset, ly + lh - inset - sz),
                (lx + lw - inset - sz, ly + lh - inset - sz),
            ] {
                self.push_quad_px(
                    TexKey::White,
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(rx),
                    self.map_raw_ly(ry),
                    self.map_raw_lx(rx + sz),
                    self.map_raw_ly(ry + sz),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    rv,
                    [0.0, 0.0, 1.0, 0.0],
                );
            }
        }
    }

    pub unsafe fn render_login_frame(&mut self, state: &crate::login::LoginState) {
        use crate::login::{LoginField, LoginLayout, Rect};

        self.ensure_login_assets();
        self.verts.clear();
        self.batches.clear();
        self.frame_lights.clear();
        self.in_world_pass = false;

        let log_w = self.log_w as f32;
        let log_h = self.log_h as f32;
        let sc = self.full_viewport_scissor();
        let t = state.opened_at.elapsed().as_secs_f32();
        let lay = LoginLayout::compute(log_w, log_h);

        // 1. Oil-painted dark-fantasy Gothic courtyard backdrop (aspect-cover so 16:9 & 4:3 never stretch)
        let vp_aspect = log_w / log_h.max(1.0);
        let img_aspect = 16.0 / 9.0;
        let (u0, u1) = if vp_aspect < img_aspect {
            let frac = vp_aspect / img_aspect;
            let margin = (1.0 - frac) * 0.5;
            (margin, 1.0 - margin)
        } else {
            (0.0, 1.0)
        };
        let px0 = self.map_raw_lx(0.0);
        let py0 = self.map_raw_ly(0.0);
        let px1 = self.map_raw_lx(log_w);
        let py1 = self.map_raw_ly(log_h);

        if self.login_bg.is_some() {
            self.push_quad_px(
                TexKey::LoginBg,
                BlendKind::Opaque,
                sc,
                px0,
                py0,
                px1,
                py1,
                u0,
                0.0,
                u1,
                1.0,
                [0.92, 0.89, 0.85, 1.0],
                [0.0, 0.0, 1.0, 0.0],
            );
        } else {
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
                [0.05, 0.045, 0.04, 1.0],
                [0.0, 0.0, 1.0, 0.0],
            );
        }

        // Subtle live flickering torchlight anchored directly over the two wrought-iron wall torches
        let map_u = |u: f32| -> f32 { ((u - u0) / (u1 - u0).max(0.001)) * log_w };
        let flick_l = 0.88 + 0.12 * (t * 8.3).sin() + 0.06 * (t * 15.1).cos();
        let flick_r = 0.88 + 0.12 * (t * 7.7 + 1.9).sin() + 0.06 * (t * 13.9).cos();
        for (tu, ty, flick) in [(0.122f32, 0.305f32, flick_l), (0.882f32, 0.305f32, flick_r)] {
            let tx = map_u(tu);
            let ty_px = ty * log_h;
            if tx > -120.0 && tx < log_w + 120.0 {
                let rad = 115.0 * flick;
                self.push_quad_px(
                    TexKey::White,
                    BlendKind::Additive,
                    sc,
                    self.map_raw_lx(tx - rad),
                    self.map_raw_ly(ty_px - rad),
                    self.map_raw_lx(tx + rad),
                    self.map_raw_ly(ty_px + rad),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    [0.95, 0.48, 0.12, 0.24 * flick],
                    [0.65, 2.0, 1.0, 0.0],
                );
                // Tiny rising embers drifting up from each torch flame
                for e in 0..5 {
                    let fe = e as f32;
                    let life = (t * (0.45 + fe * 0.09) + fe * 0.23).fract();
                    let ex = tx + (t * 2.1 + fe * 2.3).sin() * (4.0 + life * 14.0);
                    let ey = ty_px - 8.0 - life * 75.0;
                    let alpha = (1.0 - life) * (life * 4.0).min(1.0) * 0.65;
                    let sz = 1.4 + (1.0 - life) * 1.1;
                    self.push_quad_px(
                        TexKey::White,
                        BlendKind::Additive,
                        sc,
                        self.map_raw_lx(ex - sz),
                        self.map_raw_ly(ey - sz),
                        self.map_raw_lx(ex + sz),
                        self.map_raw_ly(ey + sz),
                        0.0,
                        0.0,
                        1.0,
                        1.0,
                        [1.0, 0.62, 0.18, alpha],
                        [0.9, 2.0, 1.0, 0.0],
                    );
                }
            }
        }

        // 2. Centered Illustrated Gothic Carved-Stone & Gold-Filigree Panel
        if self.ui_login_panel.is_some() {
            let pad_x = 30.0;
            let pad_top = 48.0;
            let pad_bot = 32.0;
            let fx = lay.card.x - pad_x;
            let fy = lay.card.y - pad_top;
            let fw = lay.card.w + pad_x * 2.0;
            let fh = lay.card.h + pad_top + pad_bot;
            // Grounded shadow beneath the carved stone slab
            self.draw_hud_fill(fx + 6.0, fy + 18.0, fw - 12.0, fh - 16.0, [0.0, 0.0, 0.0, 0.58], sc);
            self.push_quad_px(
                TexKey::UiLoginPanel,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(fx),
                self.map_raw_ly(fy),
                self.map_raw_lx(fx + fw),
                self.map_raw_ly(fy + fh),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ornate_frame(
                lay.card.x,
                lay.card.y,
                lay.card.w,
                lay.card.h,
                [0.042, 0.039, 0.038, 0.90],
                [0.52, 0.44, 0.32, 0.78],
                sc,
            );
        }

        // 3. Hand-painted chiseled antique-gold "ASTONIA III" title crest
        let b = lay.banner;
        if self.ui_crest_astonia.is_some() {
            let aspect = 768.0 / 132.0;
            let cw = (b.w - 18.0).min(380.0);
            let ch = cw / aspect;
            let cx = b.x + (b.w - cw) * 0.5;
            let cy = b.y + (b.h - ch) * 0.5 + 2.0;
            self.push_quad_px(
                TexKey::UiCrestAstonia,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(cx),
                self.map_raw_ly(cy),
                self.map_raw_lx(cx + cw),
                self.map_raw_ly(cy + ch),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else if self.login_banner.is_some() {
            self.push_quad_px(
                TexKey::LoginBanner,
                BlendKind::Opaque,
                sc,
                self.map_raw_lx(b.x),
                self.map_raw_ly(b.y),
                self.map_raw_lx(b.x + b.w),
                self.map_raw_ly(b.y + b.h),
                0.0,
                0.0,
                1.0,
                1.0,
                [0.78, 0.74, 0.68, 1.0],
                [0.0, 0.0, 1.0, 0.0],
            );
            // Soft top/bottom/side fade so the banner melts into the dark obsidian card
            self.draw_hud_fill(b.x, b.y, b.w, 6.0, [0.04, 0.038, 0.036, 0.55], sc);
            self.draw_hud_fill(b.x, b.y + b.h - 10.0, b.w, 10.0, [0.04, 0.038, 0.036, 0.78], sc);
            self.draw_hud_fill(b.x, b.y, 18.0, b.h, [0.04, 0.038, 0.036, 0.45], sc);
            self.draw_hud_fill(b.x + b.w - 18.0, b.y, 18.0, b.h, [0.04, 0.038, 0.036, 0.45], sc);
            self.draw_hud_fill(b.x, b.y + b.h - 1.0, b.w, 1.0, [0.52, 0.44, 0.30, 0.55], sc);
        } else {
            let tw = self.measure_login_text(1, 1.75, "ASTONIA III");
            self.draw_login_text(1, 1.75, b.x + (b.w - tw) * 0.5, b.y + 14.0, [0.90, 0.85, 0.76, 1.0], sc, "ASTONIA III");
        }

        // 4. Saved Character Pills (full names, active amber underline)
        let (pills, new_btn) = lay.profile_rects(state.profiles.len());
        for (idx, (pill, del)) in pills.iter().enumerate() {
            if let Some(p) = state.profiles.get(idx) {
                let selected = state.username.eq_ignore_ascii_case(&p.name);
                let hovered = pill.contains(state.hover_x, state.hover_y);
                let bg = if selected {
                    [0.16, 0.13, 0.09, 0.96]
                } else if hovered {
                    [0.12, 0.105, 0.09, 0.92]
                } else {
                    [0.075, 0.070, 0.066, 0.88]
                };
                let bdr = if selected {
                    [0.74, 0.58, 0.32, 0.88]
                } else if hovered {
                    [0.44, 0.38, 0.30, 0.75]
                } else {
                    [0.28, 0.24, 0.20, 0.58]
                };
                if self.ui_button_iron.is_some() {
                    let tint = if selected {
                        [1.16, 1.06, 0.86, 1.0]
                    } else if hovered {
                        [1.10, 1.04, 0.96, 1.0]
                    } else {
                        [0.88, 0.86, 0.82, 0.96]
                    };
                    self.push_quad_px(
                        TexKey::UiButtonIron,
                        BlendKind::Alpha,
                        sc,
                        self.map_raw_lx(pill.x),
                        self.map_raw_ly(pill.y),
                        self.map_raw_lx(pill.x + pill.w),
                        self.map_raw_ly(pill.y + pill.h),
                        0.0,
                        0.0,
                        1.0,
                        1.0,
                        tint,
                        [0.0, 0.0, 0.0, 0.0],
                    );
                    if selected {
                        self.draw_hud_fill(pill.x + 6.0, pill.y + pill.h - 2.0, pill.w - 12.0, 1.5, [0.95, 0.74, 0.32, 0.96], sc);
                    }
                } else {
                    self.draw_ui_box(pill.x, pill.y, pill.w, pill.h, bg, bdr, sc);
                    if selected {
                        self.draw_hud_fill(pill.x + 4.0, pill.y + pill.h - 2.0, pill.w - 8.0, 1.5, [0.92, 0.72, 0.32, 0.95], sc);
                    }
                }

                let short_name: String = p.name.chars().take(14).collect();
                let tc = if selected {
                    [0.97, 0.92, 0.80, 1.0]
                } else {
                    [0.76, 0.71, 0.64, 1.0]
                };
                self.draw_login_text(0, 0.90, pill.x + 8.0, pill.y + 5.0, tc, sc, &short_name);

                let del_col = if del.contains(state.hover_x, state.hover_y) {
                    [0.92, 0.36, 0.30, 1.0]
                } else {
                    [0.46, 0.41, 0.36, 0.80]
                };
                self.draw_login_text(0, 0.85, del.x + 4.0, pill.y + 5.0, del_col, sc, "x");
            }
        }
        let new_hov = new_btn.contains(state.hover_x, state.hover_y);
        if self.ui_button_iron.is_some() {
            let tint = if new_hov { [1.14, 1.08, 0.96, 1.0] } else { [0.90, 0.88, 0.84, 0.96] };
            self.push_quad_px(
                TexKey::UiButtonIron,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(new_btn.x),
                self.map_raw_ly(new_btn.y),
                self.map_raw_lx(new_btn.x + new_btn.w),
                self.map_raw_ly(new_btn.y + new_btn.h),
                0.0,
                0.0,
                1.0,
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ui_box(
                new_btn.x,
                new_btn.y,
                new_btn.w,
                new_btn.h,
                if new_hov { [0.14, 0.12, 0.10, 0.94] } else { [0.075, 0.070, 0.066, 0.86] },
                if new_hov { [0.52, 0.44, 0.32, 0.82] } else { [0.28, 0.24, 0.20, 0.58] },
                sc,
            );
        }
        self.draw_login_text(0, 0.88, new_btn.x + 9.0, new_btn.y + 5.0, [0.80, 0.74, 0.64, 1.0], sc, "+ New");

        // 5. Recessed Obsidian Input Wells
        let blink_on = ((t * 2.0) as i32) % 2 == 0;
        let masked_pass: String = "*".repeat(state.password.len());
        let pass_display = if state.show_password {
            state.password.as_str()
        } else {
            masked_pass.as_str()
        };

        let fields: [(&str, Rect, &str, &str, LoginField); 3] = [
            ("Character Name", lay.user_box, state.username.as_str(), "Enter character name", LoginField::Username),
            ("Account Password", lay.pass_box, pass_display, "Enter password", LoginField::Password),
            ("Realm Server", lay.server_box, state.server.as_str(), "127.0.0.1:5556", LoginField::Server),
        ];

        for (label, r, val, placeholder, kind) in fields {
            let focused = state.focus == kind;
            let lbl_col = if focused {
                [0.88, 0.75, 0.50, 1.0]
            } else {
                [0.68, 0.61, 0.51, 0.96]
            };
            self.draw_login_text(0, 0.90, r.x, r.y - 14.0, lbl_col, sc, label);

            let bg = if focused {
                [0.055, 0.048, 0.040, 0.98]
            } else {
                [0.038, 0.033, 0.028, 0.96]
            };
            // Inset well bevel (dark top/left, lighter bottom/right) — lights up warm bronze on focus
            let (top_b, bot_b) = if focused {
                ([0.76, 0.58, 0.32, 0.98], [0.54, 0.41, 0.23, 0.95])
            } else if r.contains(state.hover_x, state.hover_y) {
                ([0.34, 0.28, 0.21, 0.92], [0.46, 0.37, 0.26, 0.92])
            } else {
                ([0.16, 0.13, 0.10, 0.95], [0.36, 0.29, 0.21, 0.88])
            };
            self.draw_forged_frame(r.x, r.y, r.w, r.h, bg, top_b, bot_b, false, sc);

            let end_x = if val.is_empty() {
                self.draw_login_text(0, 0.96, r.x + 9.0, r.y + 7.5, [0.40, 0.36, 0.30, 0.88], sc, placeholder);
                r.x + 9.0
            } else {
                self.draw_login_text(0, 1.02, r.x + 9.0, r.y + 7.0, [0.92, 0.87, 0.77, 1.0], sc, val)
            };

            if focused && blink_on {
                let cx = (end_x + 1.5).min(r.x + r.w - 6.0);
                self.push_quad_px(
                    TexKey::White,
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(cx),
                    self.map_raw_ly(r.y + 6.0),
                    self.map_raw_lx(cx + 1.5),
                    self.map_raw_ly(r.y + r.h - 6.0),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    [0.90, 0.76, 0.48, 0.98],
                    [0.0, 0.0, 1.0, 0.0],
                );
            }
        }

        // Show/Hide password iron button
        let sp = lay.show_pass_btn;
        let sp_hov = sp.contains(state.hover_x, state.hover_y);
        if self.ui_button_iron.is_some() {
            let tint = if sp_hov { [1.14, 1.08, 0.96, 1.0] } else { [0.94, 0.90, 0.86, 0.98] };
            self.push_quad_px(
                TexKey::UiButtonIron,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(sp.x),
                self.map_raw_ly(sp.y),
                self.map_raw_lx(sp.x + sp.w),
                self.map_raw_ly(sp.y + sp.h),
                0.0,
                0.0,
                1.0,
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_forged_frame(
                sp.x,
                sp.y,
                sp.w,
                sp.h,
                if sp_hov { [0.18, 0.14, 0.11, 0.96] } else { [0.11, 0.09, 0.075, 0.94] },
                [0.44, 0.35, 0.24, 0.88],
                [0.08, 0.06, 0.05, 0.95],
                false,
                sc,
            );
        }
        let sp_lbl = if state.show_password { "Hide" } else { "Show" };
        let sp_tw = self.measure_login_text(0, 0.92, sp_lbl);
        self.draw_login_text(0, 0.92, sp.x + (sp.w - sp_tw) * 0.5, sp.y + 7.5, [0.82, 0.75, 0.64, 1.0], sc, sp_lbl);

        // 6. Grounded Medieval Iron-Framed Checkboxes (2x2 — zero neon!)
        let toggles: [(Rect, &str, bool); 4] = [
            (
                lay.btn_windowed,
                if state.windowed { "Windowed Mode" } else { "Borderless Fullscreen" },
                state.windowed,
            ),
            (lay.btn_widescreen, "Dynamic Native", state.widescreen),
            (lay.btn_sound, "Sound & Music", state.enable_sound),
            (lay.btn_save_pwd, "Remember Login", state.save_pwd),
        ];

        for (r, txt, on) in toggles {
            let hov = r.contains(state.hover_x, state.hover_y);
            if hov {
                self.draw_hud_fill(r.x, r.y, r.w, r.h, [1.0, 0.96, 0.88, 0.04], sc);
            }
            // Minimal hairline checkbox square
            let bx = r.x + 4.0;
            let by = r.y + 7.0;
            let bsz = 11.0;
            self.draw_ui_box(
                bx,
                by,
                bsz,
                bsz,
                [0.03, 0.028, 0.026, 0.96],
                if on { [0.74, 0.58, 0.30, 0.92] } else { [0.36, 0.31, 0.26, 0.78] },
                sc,
            );
            if on {
                self.push_quad_px(
                    TexKey::White,
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(bx + 2.5),
                    self.map_raw_ly(by + 2.5),
                    self.map_raw_lx(bx + bsz - 2.5),
                    self.map_raw_ly(by + bsz - 2.5),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    [0.86, 0.66, 0.30, 0.96],
                    [0.0, 0.0, 1.0, 0.0],
                );
            }
            let tc = if on || hov { [0.90, 0.85, 0.76, 1.0] } else { [0.62, 0.57, 0.50, 1.0] };
            self.draw_login_text(0, 0.90, r.x + 22.0, r.y + 6.5, tc, sc, txt);
        }

        // 7. Error message or quiet keybind hint
        if !state.error_msg.is_empty() {
            let ew = self.measure_login_text(0, 0.92, &state.error_msg);
            self.draw_login_text(
                0,
                0.92,
                lay.ix + (lay.inner_w - ew) * 0.5,
                lay.status_y,
                [0.92, 0.38, 0.32, 1.0],
                sc,
                &state.error_msg,
            );
        } else {
            let hint = "Enter: Play   |   Tab: Next Field   |   F11: Fullscreen   |   F12: Menu";
            let hw = self.measure_login_text(0, 0.82, hint);
            self.draw_login_text(
                0,
                0.82,
                lay.ix + (lay.inner_w - hw) * 0.5,
                lay.status_y + 2.0,
                [0.52, 0.47, 0.41, 0.88],
                sc,
                hint,
            );
        }

        // 8. Illustrated Crimson "Enter World" Plate + Hammered-Iron "Quit" Plate
        let pb = lay.btn_play;
        let pb_hov = pb.contains(state.hover_x, state.hover_y);
        if self.ui_button_crimson.is_some() {
            let tint = if pb_hov { [1.18, 1.10, 1.04, 1.0] } else { [1.0, 1.0, 1.0, 1.0] };
            self.push_quad_px(
                TexKey::UiButtonCrimson,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(pb.x - 2.0),
                self.map_raw_ly(pb.y - 4.0),
                self.map_raw_lx(pb.x + pb.w + 2.0),
                self.map_raw_ly(pb.y + pb.h + 4.0),
                0.0,
                0.0,
                1.0,
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_hud_fill(pb.x + 1.0, pb.y + 2.0, pb.w, pb.h, [0.0, 0.0, 0.0, 0.42], sc);
            self.draw_ui_box(
                pb.x,
                pb.y,
                pb.w,
                pb.h,
                if pb_hov { [0.34, 0.095, 0.075, 0.98] } else { [0.26, 0.075, 0.060, 0.96] },
                if pb_hov { [0.88, 0.68, 0.36, 0.95] } else { [0.68, 0.52, 0.28, 0.86] },
                sc,
            );
            // Subtle vertical gradient sheen
            self.draw_hud_fill(
                pb.x + 1.0,
                pb.y + 1.0,
                pb.w - 2.0,
                pb.h * 0.48,
                if pb_hov { [0.68, 0.22, 0.14, 0.40] } else { [0.56, 0.17, 0.11, 0.32] },
                sc,
            );
            self.draw_hud_fill(pb.x + 1.0, pb.y + 1.0, pb.w - 2.0, 1.0, [1.0, 0.88, 0.68, 0.22], sc);
        }
        let play_txt = "Enter World";
        let ptw = self.measure_login_text(1, 1.15, play_txt);
        self.draw_login_text(
            1,
            1.15,
            pb.x + (pb.w - ptw) * 0.5 + 1.0,
            pb.y + 12.0,
            [0.04, 0.02, 0.01, 0.92],
            sc,
            play_txt,
        );
        self.draw_login_text(
            1,
            1.15,
            pb.x + (pb.w - ptw) * 0.5,
            pb.y + 11.0,
            [0.98, 0.92, 0.78, 1.0],
            sc,
            play_txt,
        );

        let qbtn = lay.btn_quit;
        let q_hov = qbtn.contains(state.hover_x, state.hover_y);
        if self.ui_button_iron.is_some() {
            let tint = if q_hov { [1.16, 1.08, 0.96, 1.0] } else { [0.96, 0.92, 0.88, 1.0] };
            self.push_quad_px(
                TexKey::UiButtonIron,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(qbtn.x),
                self.map_raw_ly(qbtn.y),
                self.map_raw_lx(qbtn.x + qbtn.w),
                self.map_raw_ly(qbtn.y + qbtn.h),
                0.0,
                0.0,
                1.0,
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ui_box(
                qbtn.x,
                qbtn.y,
                qbtn.w,
                qbtn.h,
                if q_hov { [0.15, 0.13, 0.11, 0.95] } else { [0.078, 0.072, 0.068, 0.90] },
                if q_hov { [0.52, 0.44, 0.32, 0.86] } else { [0.32, 0.28, 0.22, 0.64] },
                sc,
            );
        }
        let q_lbl = "Quit";
        let qbw = self.measure_login_text(1, 1.02, q_lbl);
        self.draw_login_text(
            1,
            1.02,
            qbtn.x + (qbtn.w - qbw) * 0.5,
            qbtn.y + 12.0,
            [0.82, 0.77, 0.68, 1.0],
            sc,
            q_lbl,
        );

        // Quiet subtle engine credit in bottom-right corner
        let credit = format!("{}  -  {}", self.backend_name, self.adapter_name);
        let cw = self.measure_login_text(0, 0.80, &credit);
        self.draw_login_text(
            0,
            0.80,
            log_w - cw - 10.0,
            log_h - 16.0,
            [0.52, 0.47, 0.40, 0.75],
            sc,
            &credit,
        );

        self.submit_frame();
    }
    pub fn request_screenshot(&mut self, path: String) {
        self.pending_shot = Some(path);
    }

    pub unsafe fn present(&mut self) {
        self.update_fps();
        self.render_popups_and_overlay();
        self.submit_frame();
    }

    unsafe fn submit_frame(&mut self) {
        let now_inst = Instant::now();
        let dt = now_inst
            .duration_since(self.last_particle_time)
            .as_secs_f32()
            .clamp(0.0001, 0.05);
        self.last_particle_time = now_inst;
        let time_sec = self.start_time.elapsed().as_secs_f32();
        let has_world = self.world_batch_end > 0;
        let shader_mode = crate::RENDER_CFG.shader_mode;

        // Decay micro camera shake
        if self.shake_mag > 0.01 {
            self.shake_mag *= (-14.0 * dt).exp();
        } else {
            self.shake_mag = 0.0;
        }
        let shake_px_x = if self.shake_mag > 0.01 {
            (time_sec * 67.0).sin() * self.shake_mag
        } else {
            0.0
        };
        let shake_px_y = if self.shake_mag > 0.01 {
            (time_sec * 83.0 + 1.4).cos() * self.shake_mag * 0.75
        } else {
            0.0
        };

        // Compute 24-hour rotating sun / moon direction, color & outdoor time-of-day grading
        let h = self.env_hour as f32;
        let (sun_dir, sun_rgb, sun_str, tod_warmth, tod_night) = if self.is_indoor || !self.tuning.sun_shadows {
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
            let rgb = [
                1.0,
                0.96 - warm * 0.22,
                0.90 - warm * 0.42,
            ];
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

        let rt_active = has_world && self.tuning.rtgi_enabled && shader_mode > 0 && self.rt_origin_init;
        let rt_gi_str = if rt_active {
            (0.95 * self.tuning.light_strength).clamp(0.0, 2.2)
        } else {
            0.0
        };
        self.rt_frame_idx = self.rt_frame_idx.wrapping_add(1);

        // Upload 73x73 tile-space occluder & emissive grid when updated
        if self.rt_grid_dirty {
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
                wgpu::Extent3d {
                    width: RT_GRID_W,
                    height: RT_GRID_H,
                    depth_or_array_layers: 1,
                },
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
            vp_rect: [
                self.dst_x as f32,
                self.dst_y as f32,
                self.dst_w as f32,
                self.dst_h as f32,
            ],
            cam_iso: [
                self.log_w as f32,
                self.log_h as f32,
                self.world_x_offset as f32 + self.cam_sub_x,
                self.world_y_offset as f32 + self.cam_sub_y,
            ],
            cam_zoom: [
                crate::RENDER_CFG.zoom,
                self.zoom_pivot_x(),
                self.zoom_pivot_y(),
                0.0,
            ],
            map_origin: [
                self.rt_map_ox,
                self.rt_map_oy,
                RT_GRID_W as f32,
                RT_GRID_H as f32,
            ],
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
        self.queue
            .write_buffer(&self.u_scene, 0, bytemuck::bytes_of(&scene_u));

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
                grid_origin: [
                    self.rt_map_ox,
                    self.rt_map_oy,
                    RT_GRID_W as f32,
                    RT_GRID_H as f32,
                ],
                cam_iso_zoom: [
                    self.world_x_offset as f32 + self.cam_sub_x,
                    self.world_y_offset as f32 + self.cam_sub_y,
                    crate::RENDER_CFG.zoom,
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
            self.queue
                .write_buffer(&self.u_part_sim, 0, bytemuck::bytes_of(&psim));
        }

        // Pack active expanding shockwaves & heat-haze zones into WorldPostParams
        self.shockwaves
            .retain(|sw| (time_sec - sw.start_sec) < sw.duration);
        let mut dist_arr = [DistortionZoneGpu::zeroed(); MAX_DISTORTIONS];
        let mut dcnt = 0usize;
        if self.tuning.distortion_fx && has_world && shader_mode == 2 {
            let aspect = self.targets.width as f32 / self.targets.height.max(1) as f32;
            let piv_x = self.zoom_pivot_x();
            let piv_y = self.zoom_pivot_y();
            let z = crate::RENDER_CFG.zoom;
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
            vp_rect: [
                self.dst_x as f32,
                self.dst_y as f32,
                self.dst_w as f32,
                self.dst_h as f32,
            ],
            cam_iso: [
                self.log_w as f32,
                self.log_h as f32,
                self.world_x_offset as f32 + self.cam_sub_x,
                self.world_y_offset as f32 + self.cam_sub_y,
            ],
            cam_zoom: [
                crate::RENDER_CFG.zoom,
                self.zoom_pivot_x(),
                self.zoom_pivot_y(),
                if self.is_indoor { 1.0 } else { 0.0 },
            ],
            map_origin: [
                self.rt_map_ox,
                self.rt_map_oy,
                RT_GRID_W as f32,
                RT_GRID_H as f32,
            ],
            distortions: dist_arr,
        };
        self.queue
            .write_buffer(&self.targets.u_world_post, 0, bytemuck::bytes_of(&wp_u));

        // Append crisp world-overlay unit bars to main vertex/batch lists so Pass 5 draws them seamlessly
        let overlay_batch_start = self.batches.len();
        if has_world && !self.overlay_batches.is_empty() && !self.tuning.photo_mode {
            let base_v = self.verts.len() as u32;
            self.verts.extend_from_slice(&self.overlay_verts);
            for b in &self.overlay_batches {
                self.batches.push(DrawBatch {
                    tex_key: b.tex_key,
                    blend: b.blend,
                    scissor: b.scissor,
                    start_vert: base_v + b.start_vert,
                    vert_count: b.vert_count,
                });
            }
        }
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
            self.queue
                .write_buffer(&self.vbuf, 0, bytemuck::cast_slice(&self.verts));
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
            self.queue
                .write_buffer(&self.water_vbuf, 0, bytemuck::cast_slice(&self.water_verts));
        }

        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                self.clear_frame();
                return;
            }
            Err(_) => {
                self.clear_frame();
                return;
            }
        };
        let swap_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let use_bloom = shader_mode == 2 && self.tuning.bloom_intensity > 0.005;
        let cas_sharp = if shader_mode >= 1 { self.tuning.cas_sharpness } else { 0.0 };
        let bloom_int = if use_bloom { self.tuning.bloom_intensity } else { 0.0 };
        let vig = if shader_mode == 2 { 0.14 } else { 0.0 };
        let hdr_active = if self.tuning.hdr_output && self.hdr_format_opt.is_some() { 1.0 } else { 0.0 };

        let p_base = PostParams {
            texel_size: [
                1.0 / self.targets.width as f32,
                1.0 / self.targets.height as f32,
            ],
            direction: [0.0, 0.0],
            bloom_intensity: bloom_int,
            cas_sharpness: cas_sharp,
            vignette_strength: vig,
            bloom_threshold: 1.18,
            extra_flags: [1.0, self.tuning.debug_view as f32, hdr_active, time_sec],
        };
        self.queue
            .write_buffer(&self.targets.u_extract, 0, bytemuck::bytes_of(&p_base));
        self.queue
            .write_buffer(&self.targets.u_composite, 0, bytemuck::bytes_of(&p_base));

        for lvl in 0..3 {
            let (sw, sh) = self.targets.mip_sizes[lvl];
            let p_d = PostParams {
                texel_size: [1.0 / sw.max(1) as f32, 1.0 / sh.max(1) as f32],
                extra_flags: [1.0, 0.0, 0.0, time_sec],
                ..p_base
            };
            self.queue
                .write_buffer(&self.targets.u_down[lvl], 0, bytemuck::bytes_of(&p_d));

            let (uw, uh) = self.targets.mip_sizes[3 - lvl];
            let p_u = PostParams {
                texel_size: [1.0 / uw.max(1) as f32, 1.0 / uh.max(1) as f32],
                extra_flags: [1.25, 0.0, 0.0, time_sec],
                ..p_base
            };
            self.queue
                .write_buffer(&self.targets.u_up[lvl], 0, bytemuck::bytes_of(&p_u));
        }

        let p_frost = PostParams {
            texel_size: [
                2.5 / self.targets.width.max(1) as f32,
                2.5 / self.targets.height.max(1) as f32,
            ],
            extra_flags: [1.8, 0.0, 0.0, time_sec],
            ..p_base
        };
        self.queue
            .write_buffer(&self.targets.u_frost, 0, bytemuck::bytes_of(&p_frost));

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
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
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(&self.pipes.rt_gi);
            rp.set_bind_group(0, src_bg, &[]);
            rp.draw(0..3, 0..1);
            self.rt_ping = 1 - self.rt_ping;
        }
        let bg_scene_cur = if write_a { &self.bg_scene_a } else { &self.bg_scene_b };
        let bg_water_cur = if write_a { &self.bg_water_a } else { &self.bg_water_b };
        let bg_wp_cur = if write_a { &self.targets.bg_world_post_a } else { &self.targets.bg_world_post_b };
        let hd_linear = crate::RENDER_CFG.sprites_enabled != 0;

        let resolve_bg = |key: TexKey| -> Option<&wgpu::BindGroup> {
            match key {
                TexKey::White => Some(&self.white_tex.bg_nearest),
                TexKey::Atlas(page) => self.atlas.pages.get(page).map(|p| {
                    if hd_linear { &p.bg_linear } else { &p.bg_nearest }
                }),
                TexKey::Sprite(idx) => self.sprites.get(idx).and_then(|s| s.tex.as_ref()).map(|t| {
                    if hd_linear { &t.bg_linear } else { &t.bg_nearest }
                }),
                TexKey::BmpFont(idx) => self.bmp_fonts[idx].as_ref().map(|t| &t.bg_nearest),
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
                TexKey::UiBarFrame => self.ui_bar_frame.as_ref().map(|t| &t.bg_linear),
                TexKey::UiDrawerPanel => self.ui_drawer_panel.as_ref().map(|t| &t.bg_linear),
                TexKey::UiGlobeFrame => self.ui_globe_frame.as_ref().map(|t| &t.bg_linear),
                TexKey::Minimap => Some(&self.minimap_tex.bg_nearest),
            }
        };

        let world_end = if has_world {
            self.world_batch_end.min(overlay_batch_start)
        } else {
            self.batches.len()
        };

        // Pass 1: World (or Login Screen) -> HDR Offscreen Target
        {
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene_hdr_world"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.hdr_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            if world_end > 0 {
                rp.set_vertex_buffer(0, self.vbuf.slice(..));
                let mut cur_blend: Option<BlendKind> = None;
                for b in &self.batches[..world_end] {
                    let Some(bg) = resolve_bg(b.tex_key) else { continue; };
                    if cur_blend != Some(b.blend) {
                        match b.blend {
                            BlendKind::Alpha => rp.set_pipeline(&self.pipes.alpha),
                            BlendKind::Opaque => rp.set_pipeline(&self.pipes.opaque),
                            BlendKind::Additive => rp.set_pipeline(&self.pipes.additive),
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
            let run_refl = self.tuning.water_reflections && !self.water_batches.is_empty() && shader_mode > 0;
            let run_fog = self.tuning.fog_strength > 0.005 && shader_mode == 2 && self.rt_origin_init;
            if run_refl || run_fog || part_active {
                let vp_sc = self.full_viewport_scissor();
                let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("world_fx_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.hdr_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });

                // 2a. Real-Time Planar Water Reflections
                if run_refl {
                    rp.set_pipeline(&self.pipes.water_reflect);
                    rp.set_vertex_buffer(0, self.water_vbuf.slice(..));
                    rp.set_bind_group(1, bg_water_cur, &[]);
                    for b in &self.water_batches {
                        let Some(bg) = resolve_bg(b.tex_key) else { continue; };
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
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                rp.set_pipeline(&self.pipes.world_post);
                rp.set_bind_group(0, bg_wp_cur, &[]);
                rp.draw(0..3, 0..1);
            }

            // Pass 4a: Frosted Glass UI Backdrop Blur (1/4-res Dual-Kawase downsample of world)
            if self.tuning.frosted_ui && (crate::RENDER_CFG.show_overlay != 0 || self.tuning.show_minimap) {
                let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("frosted_ui_blur"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.frosted_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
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
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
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
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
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
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                rp.set_pipeline(&self.pipes.kawase_up);
                rp.set_bind_group(0, &self.targets.bg_up[step], &[]);
                rp.draw(0..3, 0..1);
            }
        }

        // Pass 5: Crisp Native-Res World Unit Bars + Classic HUD + GPU Minimap + Frosted-Glass F12 Panel
        if has_world && !self.tuning.photo_mode && world_end < self.batches.len() {
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hud_and_overlay"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.hdr_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_vertex_buffer(0, self.vbuf.slice(..));
            let mut cur_blend: Option<BlendKind> = None;

            // Draw crisp native unit bars first (behind HUD/minimap/F12)
            for b in &self.batches[overlay_batch_start..] {
                let Some(bg) = resolve_bg(b.tex_key) else { continue; };
                if cur_blend != Some(b.blend) {
                    match b.blend {
                        BlendKind::Alpha => rp.set_pipeline(&self.pipes.alpha),
                        BlendKind::Opaque => rp.set_pipeline(&self.pipes.opaque),
                        BlendKind::Additive => rp.set_pipeline(&self.pipes.additive),
                    }
                    rp.set_bind_group(1, bg_scene_cur, &[]);
                    cur_blend = Some(b.blend);
                }
                rp.set_scissor_rect(b.scissor[0], b.scissor[1], b.scissor[2], b.scissor[3]);
                rp.set_bind_group(0, bg, &[]);
                rp.draw(b.start_vert..b.start_vert + b.vert_count, 0..1);
            }

            // Draw HUD, Minimap, Popups, and Frosted-Glass F12 panel
            for b in &self.batches[world_end..overlay_batch_start] {
                let Some(bg) = resolve_bg(b.tex_key) else { continue; };
                if cur_blend != Some(b.blend) {
                    match b.blend {
                        BlendKind::Alpha => rp.set_pipeline(&self.pipes.alpha),
                        BlendKind::Opaque => rp.set_pipeline(&self.pipes.opaque),
                        BlendKind::Additive => rp.set_pipeline(&self.pipes.additive),
                    }
                    rp.set_bind_group(1, bg_scene_cur, &[]);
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
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(&self.pipes.composite);
            rp.set_bind_group(0, &self.targets.bg_composite, &[]);
            rp.draw(0..3, 0..1);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();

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
            });
            let shot_view = shot_tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bpp = 4u32;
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
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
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
            self.device.poll(wgpu::Maintain::Wait);
            if matches!(rx.recv(), Ok(Ok(()))) {
                let data = slice.get_mapped_range();
                let is_bgra = matches!(
                    fmt,
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
                );
                let mut rgba = Vec::with_capacity((w * h * 4) as usize);
                for y in 0..h {
                    let row = &data[(y * padded_bpr) as usize..(y * padded_bpr + unpadded_bpr) as usize];
                    if is_bgra {
                        for px in row.chunks_exact(4) {
                            rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
                        }
                    } else {
                        for px in row.chunks_exact(4) {
                            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                        }
                    }
                }
                drop(data);
                staging.unmap();
                if let Some(parent) = std::path::Path::new(&shot_path).parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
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
