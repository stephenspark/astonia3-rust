//! Interactive 3-tab F12 Remaster & Shader settings panel.

use crate::renderer::*;

type F12Metrics = (f32, f32, f32, f32, f32, f32, f32, f32, f32, f32, f32, f32, f32);

impl WgpuRenderer {
    pub(super) fn panel_rect(&self) -> (f32, f32, f32, f32) {
        let pw = 480.0f32.min((self.log_w as f32 - 28.0).max(380.0));
        let ph = 414.0f32;
        let ox = ((self.log_w as f32 - pw) * 0.5).floor();
        let oy = ((self.log_h as f32 - ph) * 0.34).clamp(20.0, 52.0).floor();
        (ox, oy, pw, ph)
    }

    pub(super) fn f12_close_rect(&self, ox: f32, oy: f32, pw: f32) -> [f32; 4] {
        [ox + pw - 36.0, oy + 16.0, 19.0, 18.0]
    }

    /// Single source of truth for F12 inner layout geometry aligned to the 9-slice inner
    /// gold pinstripe (13px x 13.5px border + 14px symmetric inner margin).
    pub(super) fn f12_metrics(&self, ox: f32, oy: f32, pw: f32, ph: f32) -> F12Metrics {
        let pad_x = 27.0f32;
        let inner_x = ox + pad_x;
        let inner_w = pw - pad_x * 2.0;
        let tab_y = oy + 49.0;
        let tab_h = 22.0;
        let btn_y0 = oy + 81.0;
        let btn_h = 22.0;
        let btn_gap = 27.0;
        let slider_x = inner_x + 112.0;
        let slider_w = inner_w - 158.0;
        let slider_y0 = oy + 201.0;
        let slider_step = 19.0;
        let act_y = oy + ph - 78.0;
        let act_h = 24.0;
        (
            inner_x,
            inner_w,
            tab_y,
            tab_h,
            btn_y0,
            btn_h,
            btn_gap,
            slider_x,
            slider_w,
            slider_y0,
            slider_step,
            act_y,
            act_h,
        )
    }

    pub(super) fn trigger_toggle(&mut self, id: usize) {
        match (self.tuning.f12_tab, id) {
            // Tab 0: Lighting & RT
            (0, 0) => crate::with_render_cfg(|c| c.shader_mode = (c.shader_mode + 2) % 3),
            (0, 1) => self.tuning.rtgi_enabled = !self.tuning.rtgi_enabled,
            (0, 2) => self.tuning.sun_shadows = !self.tuning.sun_shadows,
            (0, 3) => self.tuning.water_fx = !self.tuning.water_fx,
            (0, 4) => self.tuning.water_reflections = !self.tuning.water_reflections,
            (0, 5) => self.tuning.shadows_enabled = !self.tuning.shadows_enabled,
            (0, 6) => self.tuning.distortion_fx = !self.tuning.distortion_fx,
            (0, 7) => {
                self.tuning.dof_strength = if self.tuning.dof_strength > 0.05 { 0.0 } else { 0.55 }
            }
            // Tab 1: VFX & Post
            (1, 0) => self.tuning.particles_enabled = !self.tuning.particles_enabled,
            (1, 1) => self.tuning.weather_mode = (self.tuning.weather_mode + 1) % 4,
            (1, 2) => {
                crate::with_render_cfg(|c| {
                    c.sprites_enabled = if c.sprites_enabled != 0 { 0 } else { 1 };
                });
                self.invalidate_all_sprites();
            }
            (1, 3) => crate::with_render_cfg(|c| {
                c.interp_enabled = if c.interp_enabled != 0 { 0 } else { 1 };
                if c.interp_enabled == 0 {
                    c.subtick_alpha = 0.0;
                }
            }),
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
            (2, 2) => crate::with_render_cfg(|c| {
                c.show_fps = if c.show_fps != 0 { 0 } else { 1 };
            }),
            (2, 3) => crate::with_render_cfg(|c| {
                c.action_keys = if c.action_keys != 0 { 0 } else { 1 };
                c.chat_focused = 0;
            }),
            (2, 4) => {
                self.auto_loot_enabled = !self.auto_loot_enabled;
                Self::send_raw_cmd("/autoloot");
            }
            (2, 5) => crate::with_render_cfg(|c| {
                c.widescreen = if c.widescreen != 0 { 0 } else { 1 };
                c.viewport_dirty = 1;
            }),
            (2, 6) => self.tuning.debug_view = (self.tuning.debug_view + 1) % 6,
            (2, 7) => self.tuning.photo_mode = !self.tuning.photo_mode,
            // Tab 3: World Rates (admin only)
            (3, _) if !self.is_admin => {}
            (3, 0) => {
                self.tuning.rate_auto_vip = !self.tuning.rate_auto_vip;
                let val = if self.tuning.rate_auto_vip { "on" } else { "off" };
                Self::send_rate_cmd("auto_vip", val);
            }
            (3, 1) => {
                self.tuning.rate_no_fog_of_war = !self.tuning.rate_no_fog_of_war;
                let val = if self.tuning.rate_no_fog_of_war { "on" } else { "off" };
                Self::send_rate_cmd("no_fog_of_war", val);
            }
            (3, 2) => {
                self.tuning.rate_exp = if self.tuning.rate_exp >= 100 { 1 } else { 100 };
                Self::send_rate_cmd("exp", &self.tuning.rate_exp.to_string());
            }
            (3, 3) => {
                self.tuning.rate_gold = if self.tuning.rate_gold >= 50 { 1 } else { 50 };
                Self::send_rate_cmd("gold", &self.tuning.rate_gold.to_string());
            }
            (3, 4) => {
                self.tuning.rate_military = if self.tuning.rate_military >= 50 { 1 } else { 50 };
                Self::send_rate_cmd("military", &self.tuning.rate_military.to_string());
            }
            (3, 5) => {
                self.tuning.rate_speed = if self.tuning.rate_speed >= 360 { 0 } else { 360 };
                Self::send_rate_cmd("speed", &self.tuning.rate_speed.to_string());
            }
            (3, 6) => {
                Self::send_raw_cmd("/rates");
            }
            (3, 7) => {
                Self::send_raw_cmd("/reloadquests");
            }
            _ => {}
        }
    }

    pub(super) fn send_raw_cmd(cmd: &str) {
        if let Ok(cs) = std::ffi::CString::new(cmd) {
            crate::net::protocol::cmd_text(cs.as_ptr());
        }
    }

    fn send_rate_cmd(key: &str, value: &str) {
        Self::send_raw_cmd(&format!("/rates set {key} {value}"));
    }

    pub(super) fn apply_slider(&mut self, idx: usize, t: f32) {
        match (self.tuning.f12_tab, idx) {
            // Tab 0: Lighting & RT
            (0, 0) => self.tuning.light_strength = t * 2.0,
            (0, 1) => self.tuning.normal_strength = t,
            (0, 2) => self.tuning.fog_strength = t,
            (0, 3) => self.tuning.night_tint = t,
            (0, 4) => self.tuning.bloom_intensity = t,
            (0, 5) => {
                crate::with_render_cfg(|c| c.zoom = 0.75 + t * 1.25);
            }
            // Tab 1: VFX & Post (6 live sliders — dead WGSL Upscale removed)
            (1, 0) => self.tuning.dof_strength = t,
            (1, 1) => self.tuning.cas_sharpness = t,
            (1, 2) => self.tuning.weather_intensity = t,
            (1, 3) => crate::audio::set_sfx_vol((t * 100.0).round() as i32),
            (1, 4) => crate::audio::set_music_vol((t * 100.0).round() as i32),
            (1, 5) => crate::audio::set_reverb_pct((t * 100.0).round() as i32),
            // Tab 2: UI & Debug
            (2, 0) => {
                crate::with_render_cfg(|c| {
                    c.view_scale = 1.0 + t * 1.0; // 1.00x (max world) .. 2.00x (larger UI)
                    c.viewport_dirty = 1;
                });
            }
            (2, 1) => self.tuning.dof_strength = t,
            (2, 2) => {
                crate::with_render_cfg(|c| c.zoom = 0.75 + t * 1.25);
            }
            // Tab 3: World Rates (admin only)
            (3, _) if !self.is_admin => {}
            (3, 0) => {
                let v = (1.0 + t * 199.0).round() as u32;
                self.tuning.rate_exp = v.clamp(1, 200);
                Self::send_rate_cmd("exp", &self.tuning.rate_exp.to_string());
            }
            (3, 1) => {
                let v = (1.0 + t * 199.0).round() as u32;
                self.tuning.rate_gold = v.clamp(1, 200);
                Self::send_rate_cmd("gold", &self.tuning.rate_gold.to_string());
            }
            (3, 2) => {
                let v = (1.0 + t * 199.0).round() as u32;
                self.tuning.rate_military = v.clamp(1, 200);
                Self::send_rate_cmd("military", &self.tuning.rate_military.to_string());
            }
            (3, 3) => {
                let v = (t * 600.0).round() as u32;
                self.tuning.rate_speed = v.clamp(0, 600);
                Self::send_rate_cmd("speed", &self.tuning.rate_speed.to_string());
            }
            (3, 4) => {
                let v = (100.0 + t * 900.0).round() as u32;
                self.tuning.rate_skill_max = v.clamp(100, 1000);
                Self::send_rate_cmd("skill_max", &self.tuning.rate_skill_max.to_string());
            }
            _ => {}
        }
    }

    pub(super) unsafe fn render_f12_panel(&mut self, sc: [u32; 4]) {
        let tab_req = crate::render_cfg().f12_tab_req;
        if tab_req >= 0 {
            self.tuning.f12_tab = (tab_req as usize).min(3);
            crate::with_render_cfg(|c| c.f12_tab_req = -1);
        }
        let (ox, oy, pw, ph) = self.panel_rect();
        let (
            inner_x,
            inner_w,
            tab_y,
            tab_h,
            btn_y0,
            btn_h,
            btn_gap,
            slider_x,
            slider_w,
            slider_y0,
            slider_step,
            act_y,
            act_h,
        ) = self.f12_metrics(ox, oy, pw, ph);
        if self.ui_drawer_panel.is_some() {
            self.draw_drawer_nine_slice(ox, oy, pw, ph, sc);
        } else {
            self.draw_ornate_frame(
                [ox, oy, pw, ph],
                [0.052, 0.046, 0.042, 0.93],
                [0.78, 0.62, 0.34, 0.94],
                sc,
            );
        }
        // Header plate flush inside the exact inner gold pinstripe
        self.draw_hud_fill(ox + 13.0, oy + 13.5, pw - 26.0, 23.0, [0.055, 0.048, 0.042, 0.88], sc);
        self.draw_hud_fill(ox + 13.0, oy + 36.5, pw - 26.0, 1.0, [0.76, 0.61, 0.34, 0.72], sc);
        self.draw_overlay_text_centered(
            2,
            ox + pw * 0.5,
            oy + 19.5,
            [0.98, 0.89, 0.62, 1.0],
            sc,
            "Astonia 3 Remaster Engine (F12)",
        );
        // Header close [X] button
        let close_r = self.f12_close_rect(ox, oy, pw);
        let hov_close = Self::point_in_rect(self.hover_mx, self.hover_my, close_r);
        self.draw_ui_box(
            close_r,
            if hov_close { [0.34, 0.12, 0.12, 0.96] } else { [0.14, 0.08, 0.08, 0.90] },
            if hov_close { [0.95, 0.55, 0.45, 1.0] } else { [0.64, 0.48, 0.30, 0.85] },
            sc,
        );
        self.draw_overlay_text_centered(
            0,
            close_r[0] + close_r[2] * 0.5,
            close_r[1] + 4.0,
            [0.98, 0.90, 0.82, 1.0],
            sc,
            "X",
        );

        // 4 Tab Buttons (visually distinct top-attached underline tabs vs recessed toggles)
        let tab_names = ["1. Lighting", "2. VFX & Audio", "3. UI & Keys", "4. World Rates"];
        let tab_gap = 4.0;
        let tab_w = (inner_w - tab_gap * 3.0) / 4.0;
        self.draw_hud_fill(inner_x, tab_y + tab_h, inner_w, 1.0, [0.58, 0.48, 0.30, 0.50], sc);
        for (t, name) in tab_names.iter().enumerate() {
            let tx = inner_x + t as f32 * (tab_w + tab_gap);
            let active = self.tuning.f12_tab == t;
            let hov = Self::point_in_rect(self.hover_mx, self.hover_my, [tx, tab_y, tab_w, tab_h]);
            let tbg = if active {
                [0.14, 0.11, 0.072, 0.96]
            } else if hov {
                [0.09, 0.08, 0.070, 0.88]
            } else {
                [0.04, 0.036, 0.034, 0.72]
            };
            let tbdr = if active { [0.82, 0.66, 0.36, 0.92] } else { [0.36, 0.32, 0.26, 0.45] };
            self.draw_ui_box([tx, tab_y, tab_w, tab_h], tbg, tbdr, sc);
            if active {
                self.draw_hud_fill(
                    tx + 1.0,
                    tab_y + tab_h - 1.0,
                    tab_w - 2.0,
                    2.0,
                    [0.96, 0.78, 0.34, 1.0],
                    sc,
                );
            }
            let tcol = if active {
                [0.98, 0.90, 0.64, 1.0]
            } else if hov {
                [0.90, 0.86, 0.78, 1.0]
            } else {
                [0.68, 0.64, 0.58, 0.90]
            };
            self.draw_overlay_text_centered(0, tx + tab_w * 0.5, tab_y + 6.0, tcol, sc, name);
        }

        let fx_str = match crate::render_cfg().shader_mode {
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

        let vp_mode_str = if crate::render_cfg().widescreen != 0 {
            "View [F9]: Dynamic"
        } else {
            "View [F9]: 4:3"
        };
        let toggles: [(&str, bool); 8] = match self.tuning.f12_tab {
            0 => [
                (fx_str, crate::render_cfg().shader_mode > 0),
                (
                    if self.tuning.rtgi_enabled {
                        "Ray-Traced GI: ON"
                    } else {
                        "Ray-Traced GI: OFF"
                    },
                    self.tuning.rtgi_enabled,
                ),
                (
                    if self.tuning.sun_shadows { "24h Sun/Moon: ON" } else { "24h Sun/Moon: OFF" },
                    self.tuning.sun_shadows,
                ),
                (
                    if self.tuning.water_fx { "Water/Lava: ON" } else { "Water/Lava: OFF" },
                    self.tuning.water_fx,
                ),
                (
                    if self.tuning.water_reflections {
                        "Water Reflect: ON"
                    } else {
                        "Water Reflect: OFF"
                    },
                    self.tuning.water_reflections,
                ),
                (
                    if self.tuning.shadows_enabled {
                        "Contact Shadows: ON"
                    } else {
                        "Contact Shadows: OFF"
                    },
                    self.tuning.shadows_enabled,
                ),
                (
                    if self.tuning.distortion_fx { "Shockwaves: ON" } else { "Shockwaves: OFF" },
                    self.tuning.distortion_fx,
                ),
                (
                    if self.tuning.dof_strength > 0.05 {
                        "Tilt-Shift DoF: ON"
                    } else {
                        "Tilt-Shift DoF: OFF"
                    },
                    self.tuning.dof_strength > 0.05,
                ),
            ],
            1 => [
                (
                    if self.tuning.particles_enabled {
                        "GPU Particles: ON"
                    } else {
                        "GPU Particles: OFF"
                    },
                    self.tuning.particles_enabled,
                ),
                (weather_str, self.tuning.weather_mode > 0),
                (
                    if crate::render_cfg().sprites_enabled != 0 {
                        "HD Sprites: ON"
                    } else {
                        "HD Sprites: OFF"
                    },
                    crate::render_cfg().sprites_enabled != 0,
                ),
                (
                    if crate::render_cfg().interp_enabled != 0 {
                        "120 FPS Interp: ON"
                    } else {
                        "120 FPS Interp: OFF"
                    },
                    crate::render_cfg().interp_enabled != 0,
                ),
                (hdr_str, self.tuning.hdr_output && self.hdr_format_opt.is_some()),
                (
                    if self.tuning.distortion_fx { "Heat/Shake: ON" } else { "Heat/Shake: OFF" },
                    self.tuning.distortion_fx,
                ),
                (
                    if self.tuning.audio_occlusion {
                        "3D Audio RT: ON"
                    } else {
                        "3D Audio RT: OFF"
                    },
                    self.tuning.audio_occlusion,
                ),
                (
                    if self.tuning.photo_mode { "Photo Mode: ON" } else { "Photo Mode [Ctrl+P]" },
                    self.tuning.photo_mode,
                ),
            ],
            2 => [
                (
                    if self.tuning.show_minimap {
                        "Radar [Ctrl+M]: ON"
                    } else {
                        "Radar [Ctrl+M]: OFF"
                    },
                    self.tuning.show_minimap,
                ),
                (
                    if self.tuning.native_unit_bars {
                        "HD Unit Bars: ON"
                    } else {
                        "HD Unit Bars: OFF"
                    },
                    self.tuning.native_unit_bars,
                ),
                (
                    if crate::render_cfg().show_fps != 0 {
                        "FPS Counter [F7]: ON"
                    } else {
                        "FPS Counter [F7]: OFF"
                    },
                    crate::render_cfg().show_fps != 0,
                ),
                (
                    if crate::render_cfg().action_keys != 0 {
                        "Action Keys (E): ON"
                    } else {
                        "Action Keys (E): OFF"
                    },
                    crate::render_cfg().action_keys != 0,
                ),
                (
                    if self.auto_loot_enabled { "Auto-Loot: ON" } else { "Auto-Loot: OFF" },
                    self.auto_loot_enabled,
                ),
                (vp_mode_str, crate::render_cfg().widescreen > 0),
                (dbg_str, self.tuning.debug_view > 0),
                (
                    if self.tuning.photo_mode { "Photo Mode: ON" } else { "Photo Mode [Ctrl+P]" },
                    self.tuning.photo_mode,
                ),
            ],
            _ => [
                (
                    if self.tuning.rate_auto_vip { "Auto-VIP: ON" } else { "Auto-VIP: OFF" },
                    self.tuning.rate_auto_vip,
                ),
                (
                    if self.tuning.rate_no_fog_of_war {
                        "No Fog of War: ON"
                    } else {
                        "No Fog of War: OFF"
                    },
                    self.tuning.rate_no_fog_of_war,
                ),
                (
                    if self.tuning.rate_exp > 1 {
                        "EXP Boost: ON (100x)"
                    } else {
                        "EXP: Vanilla (1x)"
                    },
                    self.tuning.rate_exp > 1,
                ),
                (
                    if self.tuning.rate_gold > 1 {
                        "Gold Boost: ON (50x)"
                    } else {
                        "Gold: Vanilla (1x)"
                    },
                    self.tuning.rate_gold > 1,
                ),
                (
                    if self.tuning.rate_military > 1 {
                        "Mil Boost: ON (50x)"
                    } else {
                        "Military: Vanilla (1x)"
                    },
                    self.tuning.rate_military > 1,
                ),
                (
                    if self.tuning.rate_speed > 0 {
                        "Speed Bonus: +360"
                    } else {
                        "Speed: Vanilla (+0)"
                    },
                    self.tuning.rate_speed > 0,
                ),
                ("Sync / Show Rates", false),
                ("Reload TOML Quests", false),
            ],
        };

        let col_gap = 10.0;
        let col_w = (inner_w - col_gap) * 0.5;
        let read_only_rates = self.tuning.f12_tab == 3 && !self.is_admin;
        if read_only_rates {
            self.draw_ui_box(
                [inner_x, btn_y0, inner_w, 162.0],
                [0.055, 0.048, 0.042, 0.90],
                [0.52, 0.42, 0.26, 0.72],
                sc,
            );
            self.draw_overlay_text_centered(
                1,
                inner_x + inner_w * 0.5,
                btn_y0 + 18.0,
                [0.96, 0.84, 0.54, 1.0],
                sc,
                "Server World Rates (Read-Only)",
            );
            let lines = [
                format!(
                    "EXP: {}x   |   Gold: {}x   |   Military: {}x",
                    self.tuning.rate_exp, self.tuning.rate_gold, self.tuning.rate_military
                ),
                format!(
                    "Speed Bonus: +{}   |   Skill Cap: {}",
                    self.tuning.rate_speed, self.tuning.rate_skill_max
                ),
                format!(
                    "Auto-VIP: {}   |   No Fog of War: {}",
                    if self.tuning.rate_auto_vip { "ON" } else { "OFF" },
                    if self.tuning.rate_no_fog_of_war { "ON" } else { "OFF" }
                ),
                "Admin privileges are required to modify live server rates.".to_string(),
            ];
            for (li, line) in lines.iter().enumerate() {
                let col = if li == 3 { [0.78, 0.72, 0.62, 0.88] } else { [0.92, 0.88, 0.78, 1.0] };
                self.draw_overlay_text_centered(
                    0,
                    inner_x + inner_w * 0.5,
                    btn_y0 + 50.0 + li as f32 * 24.0,
                    col,
                    sc,
                    line,
                );
            }
        } else {
            for (i, (label, active)) in toggles.iter().enumerate() {
                let row = i / 2;
                let col = i % 2;
                let bx = inner_x + if col == 0 { 0.0 } else { col_w + col_gap };
                let by = btn_y0 + row as f32 * btn_gap;
                let pip = if *active { [0.95, 0.78, 0.34, 1.0] } else { [0.36, 0.34, 0.32, 0.75] };
                let accent =
                    if *active { [0.86, 0.68, 0.34, 0.92] } else { [0.44, 0.40, 0.34, 0.68] };
                self.draw_ornate_button(
                    bx,
                    by,
                    col_w,
                    btn_h,
                    *active,
                    accent,
                    Some(pip),
                    label,
                    sc,
                );
            }
            self.draw_hud_fill(
                inner_x,
                slider_y0 - 8.0,
                inner_w,
                1.0,
                [0.58, 0.48, 0.30, 0.48],
                sc,
            );
        }

        let z = crate::render_cfg().zoom;
        let sfx = crate::audio::get_sfx_vol();
        let mus = crate::audio::get_music_vol();
        let rev = crate::audio::get_reverb_pct();

        let sliders: Vec<(&str, f32, String)> = if read_only_rates {
            Vec::new()
        } else {
            match self.tuning.f12_tab {
                0 => vec![
                    (
                        "Point Lights",
                        self.tuning.light_strength * 0.5,
                        format!("{:.1}x", self.tuning.light_strength),
                    ),
                    (
                        "2.5D Normals",
                        self.tuning.normal_strength,
                        format!("{}%", (self.tuning.normal_strength * 100.0).round() as i32),
                    ),
                    (
                        "Volumetric Fog",
                        self.tuning.fog_strength,
                        format!("{}%", (self.tuning.fog_strength * 100.0).round() as i32),
                    ),
                    (
                        "Moonlit Tint",
                        self.tuning.night_tint,
                        format!("{}%", (self.tuning.night_tint * 100.0).round() as i32),
                    ),
                    (
                        "Kawase Bloom",
                        self.tuning.bloom_intensity,
                        format!("{}%", (self.tuning.bloom_intensity * 100.0).round() as i32),
                    ),
                    ("Camera Zoom", ((z - 0.75) / 1.25).clamp(0.0, 1.0), format!("{z:.2}x")),
                ],
                1 => vec![
                    (
                        "Tilt-Shift DoF",
                        self.tuning.dof_strength,
                        format!("{}%", (self.tuning.dof_strength * 100.0).round() as i32),
                    ),
                    (
                        "CAS Sharpen",
                        self.tuning.cas_sharpness,
                        format!("{}%", (self.tuning.cas_sharpness * 100.0).round() as i32),
                    ),
                    (
                        "Weather Int.",
                        self.tuning.weather_intensity,
                        format!("{}%", (self.tuning.weather_intensity * 100.0).round() as i32),
                    ),
                    ("SFX Volume", sfx as f32 / 100.0, format!("{sfx}%")),
                    ("Music Volume", mus as f32 / 100.0, format!("{mus}%")),
                    ("Space Reverb", rev as f32 / 100.0, format!("{rev}%")),
                ],
                2 => {
                    let vs = crate::render_cfg().view_scale;
                    vec![
                        ("View Scale", (vs - 1.0).clamp(0.0, 1.0), format!("{vs:.2}x")),
                        (
                            "Tilt-Shift DoF",
                            self.tuning.dof_strength,
                            format!("{}%", (self.tuning.dof_strength * 100.0).round() as i32),
                        ),
                        ("Camera Zoom", ((z - 0.75) / 1.25).clamp(0.0, 1.0), format!("{z:.2}x")),
                    ]
                }
                _ => vec![
                    (
                        "EXP Mult.",
                        (self.tuning.rate_exp.saturating_sub(1) as f32) / 199.0,
                        format!("{}x", self.tuning.rate_exp),
                    ),
                    (
                        "Gold Mult.",
                        (self.tuning.rate_gold.saturating_sub(1) as f32) / 199.0,
                        format!("{}x", self.tuning.rate_gold),
                    ),
                    (
                        "Military Mult.",
                        (self.tuning.rate_military.saturating_sub(1) as f32) / 199.0,
                        format!("{}x", self.tuning.rate_military),
                    ),
                    (
                        "Speed Bonus",
                        self.tuning.rate_speed as f32 / 600.0,
                        format!("+{}", self.tuning.rate_speed),
                    ),
                    (
                        "Skill Cap",
                        (self.tuning.rate_skill_max.saturating_sub(100) as f32) / 900.0,
                        format!("{}", self.tuning.rate_skill_max),
                    ),
                ],
            }
        };

        for (idx, (name, frac, val_str)) in sliders.iter().enumerate() {
            let sy = slider_y0 + idx as f32 * slider_step;
            let f = frac.clamp(0.0, 1.0);
            self.draw_overlay_text(0, inner_x, sy + 2.0, [0.90, 0.85, 0.74, 1.0], sc, name);
            self.draw_ui_box(
                [slider_x, sy + 4.0, slider_w, 8.0],
                [0.045, 0.040, 0.036, 0.96],
                [0.46, 0.38, 0.26, 0.85],
                sc,
            );
            let fw = (slider_w * f).max(2.0);
            self.draw_hud_fill(
                slider_x + 1.0,
                sy + 5.0,
                fw - 2.0,
                6.0,
                [0.74, 0.56, 0.24, 0.96],
                sc,
            );
            self.draw_hud_fill(
                slider_x + 1.0,
                sy + 5.0,
                fw - 2.0,
                2.0,
                [0.98, 0.86, 0.54, 0.78],
                sc,
            );
            let kx = slider_x + slider_w * f - 3.5;
            self.draw_ui_box(
                [kx, sy + 1.5, 7.0, 13.0],
                [0.88, 0.74, 0.44, 1.0],
                [0.24, 0.18, 0.10, 1.0],
                sc,
            );
            self.draw_hud_fill(kx + 1.5, sy + 2.5, 4.0, 2.0, [1.0, 0.94, 0.72, 0.82], sc);
            let val_w = self.measure_ttf_text(0, val_str);
            self.draw_overlay_text(
                0,
                inner_x + inner_w - val_w,
                sy + 2.5,
                [0.96, 0.88, 0.64, 1.0],
                sc,
                val_str,
            );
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
                self.log_w, self.log_h, self.targets.width, self.targets.height, self.env_hour,
            );
            self.draw_overlay_text(0, inner_x, oy + 268.0, [0.88, 0.82, 0.68, 0.95], sc, &stats1);
            self.draw_overlay_text(0, inner_x, oy + 286.0, [0.80, 0.88, 0.72, 0.95], sc, &stats2);
            self.draw_overlay_text(
                0,
                inner_x,
                oy + 308.0,
                [0.96, 0.86, 0.60, 0.95],
                sc,
                "Tab: Target  |  Alt: Highlight  |  E/Ctrl+E: Use  |  C: Actions",
            );
        }

        // Bottom action buttons matching the dark-fantasy forged-iron / crimson suite
        let half_act = (inner_w - col_gap) * 0.5;
        let hov_reload =
            Self::point_in_rect(self.hover_mx, self.hover_my, [inner_x, act_y, half_act, act_h]);
        let hov_reset = Self::point_in_rect(
            self.hover_mx,
            self.hover_my,
            [inner_x + half_act + col_gap, act_y, half_act, act_h],
        );
        if self.ui_button_iron.is_some() {
            let tint = if hov_reload { [1.14, 1.08, 0.96, 1.0] } else { [0.94, 0.90, 0.84, 1.0] };
            self.draw_horiz_three_slice(
                TexKey::UiButtonIron,
                inner_x,
                act_y,
                half_act,
                act_h,
                32.0 / 384.0,
                32.0 / 138.0,
                tint,
                sc,
            );
        } else {
            self.draw_ui_box(
                [inner_x, act_y, half_act, act_h],
                [0.10, 0.09, 0.08, 0.94],
                [0.58, 0.48, 0.32, 0.90],
                sc,
            );
        }
        self.draw_overlay_text_centered(
            1,
            inner_x + half_act * 0.5,
            act_y + 6.5,
            [0.94, 0.88, 0.76, 1.0],
            sc,
            "Reload Shaders [Ctrl+R]",
        );

        let rx = inner_x + half_act + col_gap;
        if self.ui_button_crimson.is_some() {
            let tint = if hov_reset { [1.16, 1.06, 1.04, 1.0] } else { [1.0, 1.0, 1.0, 1.0] };
            self.draw_horiz_three_slice(
                TexKey::UiButtonCrimson,
                rx,
                act_y,
                half_act,
                act_h,
                38.0 / 512.0,
                38.0 / 123.0,
                tint,
                sc,
            );
        } else {
            self.draw_ui_box(
                [rx, act_y, half_act, act_h],
                [0.24, 0.10, 0.11, 0.94],
                [0.76, 0.36, 0.36, 0.90],
                sc,
            );
        }
        self.draw_overlay_text_centered(
            1,
            rx + half_act * 0.5,
            act_y + 6.5,
            [0.98, 0.90, 0.86, 1.0],
            sc,
            "Reset Defaults",
        );

        // Session footer row: Return to Login / Quit Game
        let act_y2 = act_y + 30.0;
        let hov_logout =
            Self::point_in_rect(self.hover_mx, self.hover_my, [inner_x, act_y2, half_act, act_h]);
        let hov_quit =
            Self::point_in_rect(self.hover_mx, self.hover_my, [rx, act_y2, half_act, act_h]);
        self.draw_ui_box(
            [inner_x, act_y2, half_act, act_h],
            if hov_logout { [0.16, 0.13, 0.09, 0.96] } else { [0.09, 0.08, 0.07, 0.94] },
            if hov_logout { [0.88, 0.72, 0.40, 0.96] } else { [0.58, 0.48, 0.32, 0.88] },
            sc,
        );
        self.draw_overlay_text_centered(
            1,
            inner_x + half_act * 0.5,
            act_y2 + 6.5,
            [0.96, 0.89, 0.72, 1.0],
            sc,
            "Logout to Login",
        );
        self.draw_ui_box(
            [rx, act_y2, half_act, act_h],
            if hov_quit { [0.34, 0.11, 0.12, 0.96] } else { [0.22, 0.08, 0.09, 0.94] },
            if hov_quit { [0.95, 0.48, 0.44, 0.98] } else { [0.72, 0.32, 0.32, 0.90] },
            sc,
        );
        self.draw_overlay_text_centered(
            1,
            rx + half_act * 0.5,
            act_y2 + 6.5,
            [0.98, 0.88, 0.84, 1.0],
            sc,
            "Quit Game",
        );
    }

    pub(super) fn disconnect_overlay_rects(&self) -> ([f32; 4], [f32; 4], [f32; 4], [f32; 4]) {
        let pw = 420.0f32.min((self.log_w as f32 - 32.0).max(320.0));
        let ph = 186.0f32;
        let ox = ((self.log_w as f32 - pw) * 0.5).floor();
        let oy = ((self.log_h as f32 - ph) * 0.45).floor();
        let pad = 24.0;
        let gap = 10.0;
        let bw = (pw - pad * 2.0 - gap * 2.0) / 3.0;
        let by = oy + ph - 48.0;
        let bh = 28.0;
        (
            [ox, oy, pw, ph],
            [ox + pad, by, bw, bh],
            [ox + pad + bw + gap, by, bw, bh],
            [ox + pad + (bw + gap) * 2.0, by, bw, bh],
        )
    }

    pub(super) unsafe fn render_disconnect_overlay(&mut self, sc: [u32; 4]) {
        let Some((is_kicked, reason)) = self.disconnect_overlay.clone() else {
            return;
        };
        // Subtle dark backdrop so the connection card reads cleanly at any resolution.
        self.draw_hud_fill(
            0.0,
            0.0,
            self.log_w as f32,
            self.log_h as f32,
            [0.02, 0.02, 0.03, 0.72],
            sc,
        );
        let (card, retry_r, login_r, quit_r) = self.disconnect_overlay_rects();
        if self.ui_drawer_panel.is_some() {
            self.draw_drawer_nine_slice(card[0], card[1], card[2], card[3], sc);
        } else {
            self.draw_ornate_frame(card, [0.055, 0.048, 0.044, 0.96], [0.80, 0.62, 0.34, 0.95], sc);
        }
        let title = if is_kicked { "Disconnected from Server" } else { "Connecting to Server..." };
        let title_col = if is_kicked { [0.98, 0.56, 0.46, 1.0] } else { [0.98, 0.88, 0.58, 1.0] };
        self.draw_overlay_text_centered(
            2,
            card[0] + card[2] * 0.5,
            card[1] + 24.0,
            title_col,
            sc,
            title,
        );
        self.draw_hud_fill(
            card[0] + 24.0,
            card[1] + 48.0,
            card[2] - 48.0,
            1.0,
            [0.64, 0.50, 0.30, 0.60],
            sc,
        );
        let msg = if reason.is_empty() {
            if is_kicked {
                "Your session was closed by the server."
            } else {
                "Attempting to reach the game server..."
            }
        } else {
            reason.as_str()
        };
        self.draw_overlay_text_centered(
            0,
            card[0] + card[2] * 0.5,
            card[1] + 76.0,
            [0.92, 0.88, 0.80, 1.0],
            sc,
            msg,
        );

        for (rect, label, is_danger) in
            [(retry_r, "Retry", false), (login_r, "Back to Login", false), (quit_r, "Quit", true)]
        {
            let hov = Self::point_in_rect(self.hover_mx, self.hover_my, rect);
            let bg = if is_danger {
                if hov {
                    [0.36, 0.12, 0.12, 0.96]
                } else {
                    [0.24, 0.09, 0.10, 0.94]
                }
            } else if hov {
                [0.18, 0.14, 0.10, 0.96]
            } else {
                [0.10, 0.09, 0.08, 0.94]
            };
            let bdr = if is_danger {
                [0.86, 0.38, 0.36, 0.95]
            } else if hov {
                [0.94, 0.76, 0.40, 0.98]
            } else {
                [0.64, 0.52, 0.32, 0.88]
            };
            self.draw_ui_box(rect, bg, bdr, sc);
            self.draw_overlay_text_centered(
                1,
                rect[0] + rect[2] * 0.5,
                rect[1] + 8.0,
                [0.98, 0.92, 0.82, 1.0],
                sc,
                label,
            );
        }
    }
}
