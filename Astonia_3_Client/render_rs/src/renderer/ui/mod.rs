//! Frosted HUD, Modern HUD, F12 Remaster overlay, GPU login screen rendering, and frame presentation.
//! Split from the former monolithic `renderer/ui.rs`.

use super::*;

pub(crate) mod companion;
pub(crate) mod drawers;
mod f12;
mod frame;
mod hud;
mod login;
mod widgets;

impl WgpuRenderer {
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
                    lx,
                    ly,
                    lw,
                    lh,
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
                self.draw_overlay_text_centered(1, lx + lw * 0.5, iy + 4.5, [0.98, 0.89, 0.64, 1.0], sc, title);
            }
        }
    }

    pub(super) fn point_in_rect(lx: f32, ly: f32, r: [f32; 4]) -> bool {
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
                || Self::point_in_rect(lx, ly, self.nav_strip_rect())
            {
                return true;
            }
            if self.target_frame.active && self.target_frame.locked && Self::point_in_rect(lx, ly, target_frame) {
                return true;
            }
            if self.companion_captures_point(lx, ly) {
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
            let (inner_x, inner_w, tab_y, tab_h, btn_y0, btn_h, btn_gap, slider_x, slider_w, slider_y0, slider_step, act_y, act_h) =
                self.f12_metrics(ox, oy, pw, ph);
            let in_panel = lx >= ox && lx <= ox + pw && ly >= oy && ly <= oy + ph;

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

                // Check 4 Tab buttons
                let tab_gap = 4.0;
                let tab_w = (inner_w - tab_gap * 3.0) / 4.0;
                if ly >= tab_y && ly <= tab_y + tab_h {
                    for t in 0..4 {
                        let tx = inner_x + t as f32 * (tab_w + tab_gap);
                        if lx >= tx && lx <= tx + tab_w {
                            self.tuning.f12_tab = t;
                            self.dragging_slider = None;
                            return true;
                        }
                    }
                }

                // Check 8 Toggle buttons (2 columns x 4 rows)
                let col_gap = 10.0;
                let col_w = (inner_w - col_gap) * 0.5;
                for row in 0..4 {
                    let by = btn_y0 + row as f32 * btn_gap;
                    if ly >= by && ly <= by + btn_h {
                        if lx >= inner_x && lx <= inner_x + col_w {
                            self.trigger_toggle(row * 2);
                            return true;
                        }
                        if lx >= inner_x + col_w + col_gap && lx <= inner_x + inner_w {
                            self.trigger_toggle(row * 2 + 1);
                            return true;
                        }
                    }
                }

                // Check sliders for active tab
                let slider_count = match self.tuning.f12_tab {
                    0 => 6,
                    1 => 7,
                    2 => 3,
                    _ => 5,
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
                let half_act = (inner_w - col_gap) * 0.5;
                if ly >= act_y && ly <= act_y + act_h {
                    if lx >= inner_x && lx <= inner_x + half_act {
                        self.reload_shaders();
                        return true;
                    }
                    if lx >= inner_x + half_act + col_gap && lx <= inner_x + inner_w {
                        let keep_tab = self.tuning.f12_tab;
                        self.tuning = RenderTuning::default();
                        self.tuning.f12_tab = keep_tab;
                        if keep_tab == 3 {
                            Self::send_raw_cmd("/rates reset");
                        }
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
            if self.handle_companion_mouse(lx, ly, event) {
                return true;
            }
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

    pub unsafe fn flush_world_plates(&mut self) {
        if self.tuning.photo_mode || crate::RENDER_CFG.modern_hud == 0 {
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
            return;
        }

        // 0. Top-Center Target Frame (world unit plates & ALT labels already flushed strictly beneath UI panels)
        self.render_target_frame(sc);
        self.render_modern_hud(sc);
        self.render_companion_frame(sc);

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
                self.draw_ornate_frame(x, 10.0, w, 20.0, [0.035, 0.034, 0.036, 0.78], [0.42, 0.37, 0.29, 0.58], sc);
            }
            self.draw_overlay_text_centered(0, x + w * 0.5, 15.0, [0.88, 0.83, 0.72, 0.96], sc, &pill);
        }

        // 3. Compact RPG Session Telemetry Pill (XP/hr & Gold/hr) styled to match the status bar
        if self.tuning.show_rpg_stats && (self.session_exp > 0 || self.session_gold > 0) {
            let elapsed_hr = (self.session_start.elapsed().as_secs_f64() / 3600.0).max(1.0 / 3600.0);
            let exp_hr = (self.session_exp as f64 / elapsed_hr) as i64;
            let gold_hr = (self.session_gold as f64 / elapsed_hr) as i64;
            let stats = format!(
                "XP/hr: {}k  |  Gold/hr: {}g",
                exp_hr / 1000,
                gold_hr
            );
            let w = 196.0f32;
            let x = self.log_w as f32 - w - 12.0;
            if self.ui_top_strip.is_some() {
                self.push_quad_px(
                    TexKey::UiTopStrip,
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(x - 8.0),
                    self.map_raw_ly(33.0),
                    self.map_raw_lx(x + w + 8.0),
                    self.map_raw_ly(56.0),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    [0.92, 0.90, 0.84, 0.94],
                    [0.0, 0.0, 0.0, 0.0],
                );
            } else {
                self.draw_ornate_frame(x, 35.0, w, 18.0, [0.038, 0.036, 0.034, 0.86], [0.58, 0.48, 0.30, 0.78], sc);
            }
            self.draw_overlay_text_centered(0, x + w * 0.5, 39.5, [0.94, 0.86, 0.62, 1.0], sc, &stats);
        }

        // 4. Live GPU Corner Minimap / Radar
        self.render_minimap(sc);


        // 5. Interactive 3-Tab Ornate Medieval F12 Remaster & Shader Panel
        if crate::RENDER_CFG.show_overlay != 0 {
            self.render_f12_panel(sc);
        }
    }

    pub fn logical_size(&self) -> (f32, f32) {
        (self.log_w as f32, self.log_h as f32)
    }
}
