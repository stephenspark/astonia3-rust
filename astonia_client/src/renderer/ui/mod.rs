//! Frosted HUD, Modern HUD, F12 Remaster overlay, GPU login screen rendering, and frame presentation.
//! Split from the former monolithic `renderer/ui.rs`.

use super::*;

pub(crate) mod actions;
pub(crate) mod cards;
pub(crate) mod companion;
pub(crate) mod drawers;
mod f12;
mod frame;
mod hud;
mod login;
mod widgets;

impl WgpuRenderer {
    pub(super) fn save_modern_settings_unlocked(&self) {
        let mut s = crate::util::build_base_modern_settings();
        s.show_minimap = self.tuning.show_minimap;
        s.native_unit_bars = self.tuning.native_unit_bars;
        s.rtgi_enabled = self.tuning.rtgi_enabled;
        s.sun_shadows = self.tuning.sun_shadows;
        s.water_fx = self.tuning.water_fx;
        s.water_reflections = self.tuning.water_reflections;
        s.particles_enabled = self.tuning.particles_enabled;
        s.shadows_enabled = self.tuning.shadows_enabled;
        s.distortion_fx = self.tuning.distortion_fx;
        s.audio_occlusion = self.tuning.audio_occlusion;
        s.hdr_output = self.tuning.hdr_output;
        s.weather_mode = self.tuning.weather_mode;
        s.weather_intensity = self.tuning.weather_intensity;
        s.light_strength = self.tuning.light_strength;
        s.normal_strength = self.tuning.normal_strength;
        s.fog_strength = self.tuning.fog_strength;
        s.night_tint = self.tuning.night_tint;
        s.dof_strength = self.tuning.dof_strength;
        s.bloom_intensity = self.tuning.bloom_intensity;
        s.cas_sharpness = self.tuning.cas_sharpness;
        crate::util::write_modern_settings(&s);
    }

    pub fn draw_frosted_panel_hud(&mut self, bounds: [i32; 4], title: &str, offset: [i32; 2]) {
        let [sx, sy, ex, ey] = bounds;
        let [x_offset, y_offset] = offset;
        unsafe {
            self.ensure_fonts();
            self.ensure_login_assets();
            let sc = self.full_viewport_scissor();
            let lx = (sx + x_offset) as f32;
            let ly = (sy + y_offset) as f32;
            let lw = (ex - sx).max(8) as f32;
            let lh = (ey - sy).max(8) as f32;
            if self.ui_drawer_panel.is_some() {
                self.draw_drawer_nine_slice(lx, ly, lw, lh, sc);
            } else {
                self.draw_ornate_frame(
                    [lx, ly, lw, lh],
                    [0.055, 0.048, 0.044, 0.88],
                    [0.72, 0.58, 0.34, 0.90],
                    sc,
                );
            }
            if !title.is_empty() {
                // Header sits flush inside the exact inner gold pinstripe (13px inset)
                let ix = lx + 13.0;
                let iw = (lw - 26.0).max(8.0);
                let iy = ly + 13.5;
                self.draw_hud_fill(ix, iy, iw, 20.0, [0.055, 0.048, 0.042, 0.88], sc);
                self.draw_hud_fill(ix, iy + 20.0, iw, 1.0, [0.76, 0.61, 0.34, 0.72], sc);
                let title_ty = self.text_vcenter_y(1, iy + 10.0);
                if title.ends_with("'s Shop") {
                    let jr = [ix + iw - 54.0, iy + 2.0, 50.0, 16.0];
                    let br = [ix + iw - 108.0, iy + 2.0, 50.0, 16.0];
                    let max_tw = (br[0] - (ix + 6.0) - 4.0).max(40.0);
                    let mut disp = title.to_string();
                    if self.measure_ttf_text(1, &disp) > max_tw {
                        while disp.len() > 4
                            && self.measure_ttf_text(1, &format!("{disp}..")) > max_tw
                        {
                            disp.pop();
                        }
                        disp.push_str("..");
                    }
                    self.draw_overlay_text(
                        1,
                        ix + 6.0,
                        title_ty,
                        [0.98, 0.89, 0.64, 1.0],
                        sc,
                        &disp,
                    );
                    self.draw_ornate_button(
                        br[0],
                        br[1],
                        br[2],
                        br[3],
                        false,
                        [0.64, 0.72, 0.88, 0.88],
                        None,
                        "Buyback",
                        sc,
                    );
                    self.draw_ornate_button(
                        jr[0],
                        jr[1],
                        jr[2],
                        jr[3],
                        true,
                        [0.86, 0.68, 0.34, 0.90],
                        None,
                        "Sell Junk",
                        sc,
                    );
                    self.shop_buyback_rect = Some(br);
                    self.shop_sell_junk_rect = Some(jr);
                } else {
                    self.draw_overlay_text_centered(
                        1,
                        lx + lw * 0.5,
                        title_ty,
                        [0.98, 0.89, 0.64, 1.0],
                        sc,
                        title,
                    );
                    if title == "Equipment & Bag" {
                        let sr = [ix + iw - 42.0, iy + 2.0, 38.0, 16.0];
                        self.draw_ornate_button(
                            sr[0],
                            sr[1],
                            sr[2],
                            sr[3],
                            false,
                            [0.64, 0.52, 0.32, 0.84],
                            None,
                            "Sort",
                            sc,
                        );
                        self.bag_sort_rect = Some(sr);

                        let lr = [ix + 4.0, iy + 2.0, 56.0, 16.0];
                        let on = self.auto_loot_mode != 0;
                        let lbl = match self.auto_loot_mode {
                            1 => "Loot:All",
                            2 => "Loot:Val",
                            3 => "Loot:Rare",
                            _ => "Loot:Off",
                        };
                        self.draw_ornate_button(
                            lr[0],
                            lr[1],
                            lr[2],
                            lr[3],
                            on,
                            [0.78, 0.62, 0.32, 0.88],
                            None,
                            lbl,
                            sc,
                        );
                        self.bag_loot_rect = Some(lr);
                    }
                }
            }
        }
    }

    pub(super) fn point_in_rect(lx: f32, ly: f32, r: [f32; 4]) -> bool {
        lx >= r[0] && lx <= r[0] + r[2] && ly >= r[1] && ly <= r[1] + r[3]
    }

    pub fn overlay_captures_mouse(&self, lx: f32, ly: f32) -> bool {
        if crate::render_cfg().show_overlay != 0 {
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
        if !self.tuning.photo_mode && self.in_game_frame {
            let (top_strip, chat_box, action_bar, target_frame) = self.modern_hud_rects();
            if Self::point_in_rect(lx, ly, top_strip)
                || Self::point_in_rect(lx, ly, action_bar)
                || Self::point_in_rect(lx, ly, chat_box)
                || Self::point_in_rect(lx, ly, self.nav_strip_rect())
            {
                return true;
            }
            if self.target_frame.active
                && self.target_frame.locked
                && Self::point_in_rect(lx, ly, target_frame)
            {
                return true;
            }
            if self.companion_captures_point(lx, ly)
                || self.actions_captures_point(lx, ly)
                || self.info_card_captures_point(lx, ly)
            {
                return true;
            }
            if self.spell_bar_bounds().is_some_and(|r| Self::point_in_rect(lx, ly, r)) {
                return true;
            }
            if self.zone_map_open && Self::point_in_rect(lx, ly, self.zone_map_rect()) {
                return true;
            }
            if self.tuning.show_minimap && Self::point_in_rect(lx, ly, self.radar_rect()) {
                return true;
            }
            if self.quest_tracker_rect().is_some_and(|r| Self::point_in_rect(lx, ly, r)) {
                return true;
            }
            let gp = crate::gui::state::gui_panel();
            let (bag_open, con_open, _) = crate::gui::pick::active_gui_panels(
                crate::render_cfg().drawer_mode,
                self.hud_state.con_cnt > 0,
                gp.display_help != 0 || gp.display_quest != 0,
            );
            if bag_open
                && (self.bag_sort_rect.is_some_and(|r| Self::point_in_rect(lx, ly, r))
                    || self.bag_loot_rect.is_some_and(|r| Self::point_in_rect(lx, ly, r)))
            {
                return true;
            }
            if con_open
                && crate::net::CON.with_borrow(|c| c.kind == 2)
                && (self.shop_sell_junk_rect.is_some_and(|r| Self::point_in_rect(lx, ly, r))
                    || self.shop_buyback_rect.is_some_and(|r| Self::point_in_rect(lx, ly, r)))
            {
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

        if self.disconnect_overlay.is_some() {
            if event == 1 {
                let (_card, retry_r, login_r, quit_r) = self.disconnect_overlay_rects();
                if Self::point_in_rect(lx, ly, retry_r) {
                    self.hud_pending_action = 42;
                } else if Self::point_in_rect(lx, ly, login_r) {
                    self.hud_pending_action = 40;
                } else if Self::point_in_rect(lx, ly, quit_r) {
                    self.hud_pending_action = 41;
                }
            }
            return true;
        }

        if crate::render_cfg().show_overlay == 0 {
            self.dragging_slider = None;
            self.panel_mouse_captured = false;
            self.rebind_action = None;
        } else {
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
            let in_panel = lx >= ox && lx <= ox + pw && ly >= oy && ly <= oy + ph;

            if event == 2
                && (self.panel_mouse_captured || self.dragging_slider.is_some() || in_panel)
            {
                let was_dragging = self.dragging_slider.is_some();
                self.dragging_slider = None;
                self.panel_mouse_captured = false;
                if was_dragging {
                    self.save_modern_settings_unlocked();
                }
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

                // Header [X] close button
                if Self::point_in_rect(lx, ly, self.f12_close_rect(ox, oy, pw)) {
                    crate::with_render_cfg(|c| c.show_overlay = 0);
                    self.dragging_slider = None;
                    self.panel_mouse_captured = false;
                    self.rebind_action = None;
                    return true;
                }

                // Check 4 Tab buttons
                let tab_gap = 4.0;
                let tab_w = (inner_w - tab_gap * 3.0) / 4.0;
                if ly >= tab_y && ly <= tab_y + tab_h {
                    for t in 0..4 {
                        let tx = inner_x + t as f32 * (tab_w + tab_gap);
                        if lx >= tx && lx <= tx + tab_w {
                            self.tuning.f12_tab = t;
                            self.dragging_slider = None;
                            self.rebind_action = None;
                            return true;
                        }
                    }
                }

                let col_gap = 10.0;
                let col_w = (inner_w - col_gap) * 0.5;
                if self.tuning.f12_tab == 2 {
                    // Tab 2 (Controls & UI): 4 toggles (2 rows), View Scale slider, Reset Keys, 10 keybinds
                    let t2_btn_h = 20.0;
                    let t2_btn_gap = 24.0;
                    for row in 0..2 {
                        let by = btn_y0 + row as f32 * t2_btn_gap;
                        if ly >= by && ly <= by + t2_btn_h {
                            if lx >= inner_x && lx <= inner_x + col_w {
                                self.rebind_action = None;
                                self.trigger_toggle(row * 2);
                                self.save_modern_settings_unlocked();
                                return true;
                            }
                            if lx >= inner_x + col_w + col_gap && lx <= inner_x + inner_w {
                                self.rebind_action = None;
                                self.trigger_toggle(row * 2 + 1);
                                self.save_modern_settings_unlocked();
                                return true;
                            }
                        }
                    }
                    // View Scale slider at oy + 132.0
                    let sy = oy + 132.0;
                    if ly >= sy - 2.0
                        && ly <= sy + 16.0
                        && lx >= slider_x - 6.0
                        && lx <= slider_x + slider_w + 6.0
                    {
                        self.rebind_action = None;
                        self.dragging_slider = Some(0);
                        let t = ((lx - slider_x) / slider_w).clamp(0.0, 1.0);
                        self.apply_slider(0, t);
                        return true;
                    }
                    // Reset Keys button
                    let rk_rect = [inner_x + inner_w - 76.0, oy + 153.0, 76.0, 17.0];
                    if Self::point_in_rect(lx, ly, rk_rect) {
                        self.rebind_action = None;
                        crate::with_render_cfg(|c| c.keybinds = crate::util::Keybinds::new());
                        self.save_modern_settings_unlocked();
                        self.spawn_popup("Keybinds Reset!", 255, 220, 110, self.log_w / 2, 118);
                        return true;
                    }
                    // 10 interactive Keybind buttons (2 cols x 5 rows)
                    let ky0 = oy + 175.0;
                    let kh = 21.0;
                    let kgap = 24.5;
                    for idx in 0..crate::util::KEYBIND_COUNT {
                        let row = idx / 2;
                        let col = idx % 2;
                        let bx = inner_x + if col == 0 { 0.0 } else { col_w + col_gap };
                        let by = ky0 + row as f32 * kgap;
                        if Self::point_in_rect(lx, ly, [bx, by, col_w, kh]) {
                            self.rebind_action =
                                if self.rebind_action == Some(idx) { None } else { Some(idx) };
                            return true;
                        }
                    }
                } else if self.tuning.f12_tab == 3 && !self.is_admin {
                    // Tab 3 (Dev & Rates) for non-admins: Dev tools row (Debug View + Reload Shaders)
                    if ly >= btn_y0 && ly <= btn_y0 + btn_h {
                        if lx >= inner_x && lx <= inner_x + col_w {
                            self.tuning.debug_view = (self.tuning.debug_view + 1) % 6;
                            return true;
                        }
                        if lx >= inner_x + col_w + col_gap && lx <= inner_x + inner_w {
                            self.reload_shaders();
                            return true;
                        }
                    }
                } else {
                    for row in 0..4 {
                        let by = btn_y0 + row as f32 * btn_gap;
                        if ly >= by && ly <= by + btn_h {
                            if lx >= inner_x && lx <= inner_x + col_w {
                                self.trigger_toggle(row * 2);
                                self.save_modern_settings_unlocked();
                                return true;
                            }
                            if lx >= inner_x + col_w + col_gap && lx <= inner_x + inner_w {
                                self.trigger_toggle(row * 2 + 1);
                                self.save_modern_settings_unlocked();
                                return true;
                            }
                        }
                    }

                    // Check sliders for active tab
                    let slider_count = match self.tuning.f12_tab {
                        0 => 6,
                        1 => 6,
                        _ => 5,
                    };
                    for idx in 0..slider_count {
                        let sy = slider_y0 + idx as f32 * slider_step;
                        if ly >= sy - 2.0
                            && ly <= sy + 16.0
                            && lx >= slider_x - 6.0
                            && lx <= slider_x + slider_w + 6.0
                        {
                            self.dragging_slider = Some(idx);
                            let t = ((lx - slider_x) / slider_w).clamp(0.0, 1.0);
                            self.apply_slider(idx, t);
                            return true;
                        }
                    }
                }

                // Bottom action buttons (Row 1: Save Settings / Reload Shaders on Dev tab | Reset Defaults)
                let half_act = (inner_w - col_gap) * 0.5;
                if ly >= act_y && ly <= act_y + act_h {
                    self.rebind_action = None;
                    if lx >= inner_x && lx <= inner_x + half_act {
                        if self.tuning.f12_tab == 3 {
                            self.reload_shaders();
                        } else {
                            self.save_modern_settings_unlocked();
                            self.spawn_popup("Settings Saved!", 150, 240, 170, self.log_w / 2, 118);
                        }
                        return true;
                    }
                    if lx >= inner_x + half_act + col_gap && lx <= inner_x + inner_w {
                        let keep_tab = self.tuning.f12_tab;
                        self.tuning = RenderTuning::default();
                        self.tuning.f12_tab = keep_tab;
                        if keep_tab == 3 && self.is_admin {
                            Self::send_raw_cmd("/rates reset");
                        }
                        self.apply_hdr_swapchain();
                        crate::with_render_cfg(|c| {
                            c.zoom = 0.75;
                            c.shader_mode = 2;
                            c.action_keys = 1;
                            c.sprites_enabled = 1;
                            c.interp_enabled = 1;
                            c.show_fps = 1;
                            c.widescreen = 1;
                            c.view_scale = 1.0;
                            c.keybinds = crate::util::Keybinds::new();
                            c.viewport_dirty = 1;
                        });
                        self.invalidate_all_sprites();
                        crate::audio::set_sfx_vol(100);
                        crate::audio::set_music_vol(55);
                        crate::audio::set_reverb_pct(45);
                        self.save_modern_settings_unlocked();
                        self.spawn_popup("Settings Reset!", 255, 220, 110, self.log_w / 2, 118);
                        return true;
                    }
                }

                // Bottom session row (Row 2: Logout to Login / Quit Game)
                let act_y2 = act_y + 30.0;
                if ly >= act_y2 && ly <= act_y2 + act_h {
                    if lx >= inner_x && lx <= inner_x + half_act {
                        crate::with_render_cfg(|c| c.show_overlay = 0);
                        self.hud_pending_action = 40;
                        return true;
                    }
                    if lx >= inner_x + half_act + col_gap && lx <= inner_x + inner_w {
                        self.hud_pending_action = 41;
                        return true;
                    }
                }

                return true;
            }
        }

        // Modern HUD click / hover handling (uses persisted `in_game_frame` since Win32 mouse
        // events arrive between frames after `clear_frame()` resets `world_batch_end`!)
        if !self.tuning.photo_mode && self.in_game_frame {
            let legacy_modal_open = crate::gui::popups::POPUP_STATE
                .with_borrow(|p| p.teleporter != 0 || p.show_color != 0);
            if legacy_modal_open {
                if event == 2 {
                    self.hud_mouse_captured = false;
                }
                return false;
            }
            if self.handle_info_card_mouse(lx, ly, event)
                || self.handle_companion_mouse(lx, ly, event)
                || self.handle_actions_mouse(lx, ly, event)
            {
                return true;
            }
            let (top_strip, chat_box, action_bar, target_frame) = self.modern_hud_rects();
            let in_top = Self::point_in_rect(lx, ly, top_strip);
            let in_chat = Self::point_in_rect(lx, ly, chat_box);
            let in_bar = Self::point_in_rect(lx, ly, action_bar);
            let nav_strip = self.nav_strip_rect();
            let in_nav = Self::point_in_rect(lx, ly, nav_strip);
            let in_tf = self.target_frame.active
                && self.target_frame.locked
                && Self::point_in_rect(lx, ly, target_frame);
            let gp = crate::gui::state::gui_panel();
            let (bag_open, con_open, _) = crate::gui::pick::active_gui_panels(
                crate::render_cfg().drawer_mode,
                self.hud_state.con_cnt > 0,
                gp.display_help != 0 || gp.display_quest != 0,
            );
            let in_sort =
                bag_open && self.bag_sort_rect.is_some_and(|r| Self::point_in_rect(lx, ly, r));
            let in_loot =
                bag_open && self.bag_loot_rect.is_some_and(|r| Self::point_in_rect(lx, ly, r));
            let in_sell_junk = con_open
                && crate::net::CON.with_borrow(|c| c.kind == 2)
                && self.shop_sell_junk_rect.is_some_and(|r| Self::point_in_rect(lx, ly, r));
            let in_buyback = con_open
                && crate::net::CON.with_borrow(|c| c.kind == 2)
                && self.shop_buyback_rect.is_some_and(|r| Self::point_in_rect(lx, ly, r));
            let in_spell_bar =
                self.spell_bar_bounds().is_some_and(|r| Self::point_in_rect(lx, ly, r));
            let in_zone_map =
                self.zone_map_open && Self::point_in_rect(lx, ly, self.zone_map_rect());
            let in_radar =
                self.tuning.show_minimap && Self::point_in_rect(lx, ly, self.radar_rect());
            let in_quest_tracker =
                self.quest_tracker_rect().is_some_and(|r| Self::point_in_rect(lx, ly, r));
            let in_any = in_top
                || in_chat
                || in_bar
                || in_nav
                || in_tf
                || in_sort
                || in_loot
                || in_sell_junk
                || in_buyback
                || in_spell_bar
                || in_zone_map
                || in_radar
                || in_quest_tracker;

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
                if in_zone_map {
                    let r = self.zone_map_rect();
                    let close_r = [r[0] + r[2] - 34.0, r[1] + 16.0, 18.0, 18.0];
                    let tp_r = [r[0] + r[2] - 92.0, r[1] + r[3] - 38.0, 72.0, 20.0];
                    if Self::point_in_rect(lx, ly, close_r) {
                        self.zone_map_open = false;
                    } else if Self::point_in_rect(lx, ly, tp_r) {
                        self.zone_map_open = false;
                        self.pending_slash_cmd = Some(("/teleport".to_string(), false));
                    }
                    return true;
                }
                if in_radar {
                    self.zone_map_open = !self.zone_map_open;
                    return true;
                }
                if in_quest_tracker {
                    if let Some(qr) = self.quest_tracker_rect() {
                        if ly <= qr[1] + 22.0 {
                            self.quest_tracker_collapsed = !self.quest_tracker_collapsed;
                        } else {
                            self.hud_pending_action = 21; // Open Quest Log
                        }
                    }
                    return true;
                }
                if in_spell_bar {
                    if let Some(op) = self.hit_test_spell_bar(lx, ly) {
                        self.pending_spell_cast = Some((op, false));
                    }
                    return true;
                }
                if in_sort {
                    self.hud_pending_action = 37;
                    return true;
                }
                if in_loot {
                    self.pending_slash_cmd = Some(("/autoloot".into(), false));
                    return true;
                }
                if in_sell_junk {
                    self.pending_slash_cmd = Some(("/selljunk".into(), false));
                    return true;
                }
                if in_buyback {
                    self.pending_slash_cmd = Some(("/buyback".into(), false));
                    return true;
                }
                if in_top {
                    let qx = top_strip[0] + top_strip[2] - 48.0;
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
                    } else if rx < 126.0 {
                        self.hud_pending_action = 12; // Skills
                    } else if rx < 190.0 {
                        self.hud_pending_action = 17; // Actions [C]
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
                            } else if (158.0..224.0).contains(&rx) {
                                self.hud_pending_action = 10; // Movement stance cycle
                            } else if rx >= 230.0 {
                                self.hud_pending_action = 18; // Combat stance cycle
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

    pub unsafe fn flush_world_plates(&mut self) {
        if self.tuning.photo_mode {
            return;
        }
        self.ensure_fonts();
        let sc = self.full_viewport_scissor();
        let mut placed_plates = self.render_world_unit_plates(sc);
        self.render_world_labels(sc, &mut placed_plates);
    }

    pub(super) unsafe fn render_popups_and_overlay(&mut self) {
        self.ensure_fonts();
        let sc = self.full_viewport_scissor();
        let now = crate::util::ticks_ms();

        if self.tuning.photo_mode {
            // Mark where Photo-Mode-visible overlays begin so Pass 5 omits gameplay HUD/legacy
            // panels while still rendering the exit hint banner, F12 settings, and disconnect modal.
            self.photo_overlay_batch_start = self.batches.len();

            // Render active Banner popups (such as the Photo Mode exit hint)
            let banner_popups: Vec<(String, f32, f32, [f32; 4])> = self
                .popups
                .iter_mut()
                .filter_map(|p| {
                    if !p.active || p.kind != PopupKind::Banner {
                        return None;
                    }
                    let elapsed = now.wrapping_sub(p.start_ms);
                    if elapsed >= p.dur_ms {
                        p.active = false;
                        return None;
                    }
                    let t = (elapsed as f32 / p.dur_ms.max(1) as f32).clamp(0.0, 1.0);
                    let ease = 1.0 - (1.0 - t).powi(3);
                    let py = p.y - ease * 16.0;
                    let fade_in = (t / 0.08).clamp(0.0, 1.0);
                    let fade_out =
                        if t < 0.68 { 1.0 } else { (1.0 - (t - 0.68) / 0.32).clamp(0.0, 1.0) };
                    let alpha = fade_in * fade_out;
                    Some((
                        p.text.clone(),
                        p.x,
                        py,
                        [p.r as f32 / 255.0, p.g as f32 / 255.0, p.b as f32 / 255.0, alpha],
                    ))
                })
                .collect();
            for (txt, px, py, col) in banner_popups {
                let a = col[3];
                if a <= 0.02 {
                    continue;
                }
                let tw = self.measure_ttf_text(2, &txt);
                let bw = (tw + 44.0).clamp(124.0, self.log_w as f32 - 32.0);
                let bh = 26.0f32;
                let bx =
                    (px - bw * 0.5).clamp(12.0, (self.log_w as f32 - bw - 12.0).max(12.0)).floor();
                let by =
                    (py - bh * 0.5).clamp(12.0, (self.log_h as f32 - bh - 12.0).max(12.0)).floor();
                let gold_rule = [col[0] * 0.92, col[1] * 0.80, col[2] * 0.48, 0.85 * a];
                self.draw_ornate_frame(
                    [bx, by, bw, bh],
                    [0.03, 0.024, 0.020, 0.86 * a],
                    [col[0] * 0.85, col[1] * 0.74, col[2] * 0.48, 0.88 * a],
                    sc,
                );
                self.draw_hud_fill(bx + 9.0, by + bh * 0.5 - 1.5, 3.0, 3.0, gold_rule, sc);
                self.draw_hud_fill(bx + bw - 12.0, by + bh * 0.5 - 1.5, 3.0, 3.0, gold_rule, sc);
                let tx = (bx + (bw - tw) * 0.5).floor();
                let ty = self.text_vcenter_y(2, by + bh * 0.5);
                self.draw_outlined_text(2, tx, ty, col, sc, &txt);
            }

            // Always render F12 settings & Disconnect recovery modal if active so clicks never hit invisible UI.
            if crate::render_cfg().show_overlay != 0 {
                self.render_f12_panel(sc);
            }
            if self.disconnect_overlay.is_some() {
                self.render_disconnect_overlay(sc);
            }
            return;
        }

        // 0. Top-Center Target Frame (world unit plates & ALT labels already flushed strictly beneath UI panels)
        self.render_target_frame(sc);
        self.render_modern_hud(sc);
        self.render_companion_frame(sc);
        self.render_actions_drawer(sc);

        // 1. Dark-Fantasy Floating Combat, Loot & Event Popups
        let active_popups: Vec<(PopupKind, String, f32, f32, [f32; 4], bool)> = self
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
                let t = (elapsed as f32 / p.dur_ms.max(1) as f32).clamp(0.0, 1.0);
                // Punchy initial impact burst followed by smooth cubic float arc
                let ease = 1.0 - (1.0 - t).powi(3);
                let pop_kick = if p.kind != PopupKind::Banner && t < 0.14 {
                    (t / 0.14 * std::f32::consts::PI).sin() * 5.0
                } else {
                    0.0
                };
                let rise = if p.kind == PopupKind::Banner { 16.0 } else { 40.0 };
                let py = p.y - ease * rise - pop_kick;
                let fade_in = (t / 0.08).clamp(0.0, 1.0);
                let fade_out =
                    if t < 0.68 { 1.0 } else { (1.0 - (t - 0.68) / 0.32).clamp(0.0, 1.0) };
                let alpha = fade_in * fade_out;
                // Brief warm-white flash during the first 150ms of damage/heal hits so impacts pop
                let flash = if matches!(p.kind, PopupKind::Damage | PopupKind::Heal) && t < 0.14 {
                    (1.0 - t / 0.14) * 0.48
                } else {
                    0.0
                };
                let pr = (p.r as f32 / 255.0 + flash).min(1.0);
                let pg = (p.g as f32 / 255.0 + flash).min(1.0);
                let pb = (p.b as f32 / 255.0 + flash).min(1.0);
                // Promote heavy damage/heal numbers (>= 15) to bold display serif
                let heavy_hit = matches!(p.kind, PopupKind::Damage | PopupKind::Heal)
                    && p.text
                        .trim_start_matches(['-', '+'])
                        .split_whitespace()
                        .next()
                        .and_then(|n| n.parse::<i32>().ok())
                        .is_some_and(|v| v >= 15);
                Some((p.kind, p.text.clone(), p.x, py, [pr, pg, pb, alpha], heavy_hit))
            })
            .collect();

        for (kind, txt, px, py, col, heavy_hit) in active_popups {
            let a = col[3];
            if a <= 0.02 {
                continue;
            }
            if kind == PopupKind::Banner {
                // Forged smoked-obsidian announcement ribbon framed with painted card bezel
                let tw = self.measure_ttf_text(2, &txt);
                let bw = (tw + 44.0).clamp(124.0, self.log_w as f32 - 32.0);
                let bh = 26.0f32;
                let bx =
                    (px - bw * 0.5).clamp(12.0, (self.log_w as f32 - bw - 12.0).max(12.0)).floor();
                let by =
                    (py - bh * 0.5).clamp(12.0, (self.log_h as f32 - bh - 12.0).max(12.0)).floor();
                let gold_rule = [col[0] * 0.92, col[1] * 0.80, col[2] * 0.48, 0.85 * a];
                self.draw_ornate_frame(
                    [bx, by, bw, bh],
                    [0.03, 0.024, 0.020, 0.86 * a],
                    [col[0] * 0.85, col[1] * 0.74, col[2] * 0.48, 0.88 * a],
                    sc,
                );
                // Flanking gold diamonds
                self.draw_hud_fill(bx + 9.0, by + bh * 0.5 - 1.5, 3.0, 3.0, gold_rule, sc);
                self.draw_hud_fill(bx + bw - 12.0, by + bh * 0.5 - 1.5, 3.0, 3.0, gold_rule, sc);
                let tx = (bx + (bw - tw) * 0.5).floor();
                let ty = self.text_vcenter_y(2, by + bh * 0.5);
                self.draw_outlined_text(2, tx, ty, col, sc, &txt);
            } else {
                // Crisp dark-ink outlined medieval serif combat/loot numerals centered on anchor
                let fidx = if heavy_hit { 2 } else { 1 };
                let tw = self.measure_ttf_text(fidx, &txt);
                let tx =
                    (px - tw * 0.5).clamp(8.0, (self.log_w as f32 - tw - 8.0).max(8.0)).floor();
                let ty = self.text_vcenter_y(fidx, py);
                self.draw_outlined_text(fidx, tx, ty, col, sc, &txt);
            }
        }

        // 2. Quiet Top-Right FPS / Backend / Zoom Status Pill (F7)
        if crate::render_cfg().show_fps != 0 {
            let z = crate::render_cfg().zoom;
            let pill = format!("{:.0} FPS  |  {}  |  {:.2}x", self.cur_fps, self.backend_name, z);
            let w = 166.0f32;
            let x = self.log_w as f32 - w - 12.0;
            if self.ui_top_strip.is_some() {
                self.draw_horiz_three_slice(
                    TexKey::UiTopStrip,
                    x - 8.0,
                    6.0,
                    w + 16.0,
                    27.0,
                    64.0 / 1024.0,
                    64.0 / 165.0,
                    [0.92, 0.90, 0.86, 0.94],
                    sc,
                );
            } else {
                self.draw_ornate_frame(
                    [x, 10.0, w, 20.0],
                    [0.035, 0.034, 0.036, 0.78],
                    [0.42, 0.37, 0.29, 0.58],
                    sc,
                );
            }
            self.draw_overlay_text_centered(
                0,
                x + w * 0.5,
                15.0,
                [0.88, 0.83, 0.72, 0.96],
                sc,
                &pill,
            );
        }

        // 3. Live GPU Corner Minimap / Radar + Compact Pinned Quest Tracker + Zone Map & Info Cards
        self.render_minimap(sc);
        self.render_quest_tracker(sc);
        self.render_zone_map(sc);
        self.render_info_card(sc);

        // 5. Interactive 3-Tab Ornate Medieval F12 Remaster & Shader Panel
        if crate::render_cfg().show_overlay != 0 {
            self.render_f12_panel(sc);
        }

        // 6. Connection / Disconnected Recovery Modal (always topmost)
        if self.disconnect_overlay.is_some() {
            self.render_disconnect_overlay(sc);
        }
    }

    pub fn logical_size(&self) -> (f32, f32) {
        (self.log_w as f32, self.log_h as f32)
    }

    pub fn set_disconnect_overlay(&mut self, state: Option<(bool, String)>) {
        self.disconnect_overlay = state;
    }
}
