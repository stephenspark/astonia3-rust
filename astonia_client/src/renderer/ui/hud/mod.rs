//! Modern HUD, world nameplates, hotkey ribbon, target frame, chat chronicle, and radar minimap.

use crate::renderer::*;

mod chrome;
mod hotkeys;
mod plates;

impl WgpuRenderer {
    pub fn toggle_zone_map(&mut self) {
        self.zone_map_open = !self.zone_map_open;
    }

    pub fn close_zone_map(&mut self) -> bool {
        if self.zone_map_open {
            self.zone_map_open = false;
            true
        } else {
            false
        }
    }

    pub fn set_map_and_quests(&mut self, px: i32, py: i32, active_quests: Vec<(String, String)>) {
        self.player_coords = (px, py);
        self.active_quests = active_quests;
    }

    pub(in crate::renderer) fn radar_rect(&self) -> [f32; 4] {
        let size = 112.0f32;
        [self.log_w as f32 - size - 12.0, 58.0, size, size]
    }

    pub(in crate::renderer) fn zone_map_rect(&self) -> [f32; 4] {
        let w = 336.0f32.min((self.log_w as f32 - 32.0).max(280.0));
        let h = 354.0f32.min((self.log_h as f32 - 56.0).max(300.0));
        let x = ((self.log_w as f32 - w) * 0.5).floor();
        let y = ((self.log_h as f32 - h) * 0.36).clamp(18.0, 48.0).floor();
        [x, y, w, h]
    }

    /// Compact right-edge pinned quest tracker directly below the corner radar.
    /// Hidden automatically whenever a right-hand drawer, Help/Questlog, or F12 is open.
    pub(in crate::renderer) fn quest_tracker_rect(&self) -> Option<[f32; 4]> {
        let rc = crate::render_cfg();
        if self.tuning.photo_mode
            || !self.in_game_frame
            || rc.drawer_mode != 0
            || rc.show_overlay != 0
            || self.hud_state.con_cnt > 0
            || crate::gui::state::gui_panel().display_help != 0
            || crate::gui::state::gui_panel().display_quest != 0
        {
            return None;
        }
        if self.active_quests.is_empty() && self.hud_state.level > 5 {
            return None;
        }
        let w = 184.0f32;
        let x = (self.log_w as f32 - w - 12.0).max(8.0);
        let y = if self.tuning.show_minimap { 190.0 } else { 44.0 };
        let h = if self.quest_tracker_collapsed {
            22.0
        } else if self.active_quests.is_empty() {
            46.0
        } else {
            26.0 + self.active_quests.len().min(3) as f32 * 28.0 + 4.0
        };
        // Keep clear of the bottom-right nav strip
        let nav = self.nav_strip_rect();
        if y + h > nav[1] - 8.0 {
            return None;
        }
        Some([x, y, w, h])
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
        self.world_labels.push(WorldLabel { lx, ly, text, kind });
    }

    pub fn set_target_frame(
        &mut self,
        active: bool,
        name: String,
        level: i32,
        vitals: (f32, f32),
        kind: i32,
        locked: bool,
    ) {
        let (hp_pct, shield_pct) = vitals;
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

    pub fn set_hotkey_bar(&mut self, title: &str, slots: Vec<HotkeySlotInfo>) {
        self.hud_state.hotkey_title.clear();
        self.hud_state.hotkey_title.push_str(title);
        self.hud_state.hotkey_slots = slots;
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
        burn_pct: f32,
        burn_sec: i32,
        poison_pct: f32,
        poison_sec: i32,
        con_cnt: i32,
        con_name: String,
        cmdline: String,
        fkey_items: [i32; 4],
    ) {
        let prev_title = std::mem::take(&mut self.hud_state.hotkey_title);
        let prev_slots = std::mem::take(&mut self.hud_state.hotkey_slots);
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
            burn_pct: burn_pct.clamp(0.0, 1.0),
            burn_sec,
            poison_pct: poison_pct.clamp(0.0, 1.0),
            poison_sec,
            con_cnt,
            _con_name: con_name,
            cmdline,
            fkey_items,
            fkey_sprites: self.hud_state.fkey_sprites,
            hotkey_title: prev_title,
            hotkey_slots: prev_slots,
        };
    }

    pub fn hud_chat_clear(&mut self) {
        self.hud_chat_lines.clear();
    }

    pub fn hud_chat_push(&mut self, line: String, color: [f32; 4]) {
        if self.hud_chat_lines.len() < 24 {
            self.hud_chat_lines.push((line, color));
        }
    }

    pub fn hud_poll_action(&mut self) -> i32 {
        let a = self.hud_pending_action;
        self.hud_pending_action = 0;
        a
    }

    pub fn poll_slash_cmd(&mut self) -> Option<(String, bool)> {
        self.pending_slash_cmd.take()
    }

    pub fn set_auto_loot_mode(&mut self, mode: u8) {
        self.auto_loot_mode = mode.min(3);
    }

    pub fn set_is_admin(&mut self, is_admin: bool) {
        self.is_admin = is_admin;
        if !is_admin && self.actions_tab >= 3 {
            self.actions_tab = 0;
        }
    }

    /// Layout rects for Modern HUD widgets in logical (0..log_w, 0..log_h) coordinates.
    /// Returns (top_strip, chat_box, action_bar, target_frame)
    pub(in crate::renderer) fn nav_strip_rect(&self) -> [f32; 4] {
        let w = 252.0f32;
        let h = 28.0f32;
        [self.log_w as f32 - w - 14.0, self.log_h as f32 - h - 14.0, w, h]
    }

    pub(in crate::renderer) fn modern_hud_rects(&self) -> ([f32; 4], [f32; 4], [f32; 4], [f32; 4]) {
        let lw = self.log_w as f32;
        let lh = self.log_h as f32;

        let tf_w = 264.0f32;
        let tf_h = 44.0f32;
        let target_frame = [((lw - tf_w) * 0.5).floor(), 10.0, tf_w, tf_h];

        // Keep top-left strip generous for longer rank/gold labels without overlapping Target Frame.
        let top_w = (target_frame[0] - 20.0).clamp(220.0, 408.0);
        let top_strip = [12.0, 10.0, top_w, 26.0];

        // Focused combat dock flanked by circular refractive HP & MP globes (108px each)
        let bar_w = 324.0f32.min(lw - 260.0).max(248.0);
        let bar_h = 66.0f32;
        let bar_y = lh - bar_h - 21.0;
        let ideal_bar_x = ((lw - bar_w) * 0.5).floor();
        let chat_w =
            if ideal_bar_x >= 470.0 { 344.0 } else { (ideal_bar_x - 128.0).clamp(210.0, 336.0) };
        let bar_x = ideal_bar_x.max(chat_w + 124.0).min((lw - bar_w - 118.0).max(10.0));
        let action_bar = [bar_x, bar_y, bar_w, bar_h];

        let chat_h = 152.0f32;
        let chat_box = [12.0, lh - chat_h - 12.0, chat_w, chat_h];

        (top_strip, chat_box, action_bar, target_frame)
    }

    pub(in crate::renderer) unsafe fn render_minimap(&mut self, sc: [u32; 4]) {
        if !self.tuning.show_minimap || !self.rt_origin_init || self.world_batch_end == 0 {
            return;
        }
        // Only rebuild and re-upload the 121x121 RGBA8 radar texture when map data or dots changed.
        if self.minimap_dirty {
            let gw = RT_GRID_W as usize;
            let gh = RT_GRID_H as usize;
            for gy in 0..gh {
                for gx in 0..gw {
                    let idx = (gy * gw + gx) * 4;
                    let er = self.rt_grid_base[idx];
                    let eg = self.rt_grid_base[idx + 1];
                    let eb = self.rt_grid_base[idx + 2];
                    let occ = self.rt_grid_base[idx + 3];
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
            // Bright player marker at grid center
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
                wgpu::Extent3d { width: RT_GRID_W, height: RT_GRID_H, depth_or_array_layers: 1 },
            );
            self.minimap_dirty = false;
        }

        let size = 112.0f32;
        let mx = self.log_w as f32 - size - 12.0;
        let my = 58.0;

        let radar_hov = Self::point_in_rect(
            self.hover_mx,
            self.hover_my,
            [mx - 4.0, my - 4.0, size + 8.0, size + 8.0],
        );
        let px0 = self.map_raw_lx(mx);
        let py0 = self.map_raw_ly(my);
        let px1 = self.map_raw_lx(mx + size);
        let py1 = self.map_raw_ly(my + size);
        if self.ui_radar_frame.is_some() {
            // Draw radar backing & live map, then overlay the carved-stone compass frame cutout
            self.draw_hud_fill(
                mx - 2.0,
                my - 2.0,
                size + 4.0,
                size + 4.0,
                [0.02, 0.02, 0.025, 0.92],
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
                [mx - 3.0, my - 3.0, size + 6.0, size + 6.0],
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
            self.draw_overlay_text_centered(
                0,
                ncx,
                my + size + 14.0,
                [0.88, 0.80, 0.64, 0.90],
                sc,
                "Click / [M] Map | Ctrl+M Hide",
            );
        }
    }

    pub(in crate::renderer) unsafe fn render_quest_tracker(&mut self, sc: [u32; 4]) {
        let Some(r) = self.quest_tracker_rect() else {
            return;
        };
        let [x, y, w, _h] = r;
        let hm = (self.hover_mx, self.hover_my);
        let hdr_hov = Self::point_in_rect(hm.0, hm.1, [x, y, w, 22.0]);
        self.draw_ornate_frame(
            r,
            [0.034, 0.029, 0.026, 0.90],
            if hdr_hov { [0.88, 0.72, 0.38, 0.92] } else { [0.58, 0.47, 0.29, 0.76] },
            sc,
        );
        // Carved antique-bronze header banner with painted wax-seal quest emblem
        self.draw_hud_fill(x + 4.0, y + 3.5, w - 8.0, 18.0, [0.055, 0.045, 0.036, 0.88], sc);
        let qhdr_ty = self.text_vcenter_y(1, y + 12.5);
        if self.hud_icons[HUD_ICON_QUEST_SEAL].is_some() {
            self.push_quad_px(
                TexKey::HudIcon(HUD_ICON_QUEST_SEAL),
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(x + 6.0),
                self.map_raw_ly(y + 5.5),
                self.map_raw_lx(x + 20.0),
                self.map_raw_ly(y + 19.5),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.02, 0.98, 0.92, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
            self.draw_overlay_text(
                1,
                x + 23.0,
                qhdr_ty,
                [0.96, 0.85, 0.56, 1.0],
                sc,
                "Active Quests",
            );
        } else {
            self.draw_hud_fill(x + 8.0, y + 10.5, 4.0, 4.0, [0.92, 0.76, 0.36, 0.96], sc);
            self.draw_overlay_text(
                1,
                x + 16.0,
                qhdr_ty,
                [0.96, 0.85, 0.56, 1.0],
                sc,
                "Active Quests",
            );
        }
        let arrow = if self.quest_tracker_collapsed { "+" } else { "-" };
        let tog_r = [x + w - 21.0, y + 5.0, 15.0, 15.0];
        let tog_hov = Self::point_in_rect(hm.0, hm.1, tog_r);
        self.draw_icon_socket(
            tog_r,
            None,
            0.0,
            [1.0, 1.0, 1.0, 1.0],
            if tog_hov { Some([0.92, 0.76, 0.40, 0.95]) } else { None },
            sc,
        );
        let tog_ty = self.text_vcenter_y(3, tog_r[1] + tog_r[3] * 0.5);
        self.draw_overlay_text_centered(
            3,
            tog_r[0] + tog_r[2] * 0.5,
            tog_ty,
            if tog_hov { [1.0, 0.94, 0.72, 1.0] } else { [0.88, 0.80, 0.62, 0.96] },
            sc,
            arrow,
        );
        if self.quest_tracker_collapsed {
            return;
        }
        // Etched bronze rule beneath header
        self.draw_hud_fill(x + 8.0, y + 22.0, w - 16.0, 1.0, [0.64, 0.52, 0.30, 0.55], sc);
        let quests = self.active_quests.clone();
        if quests.is_empty() {
            self.draw_overlay_text(
                0,
                x + 10.0,
                y + 27.5,
                [0.80, 0.76, 0.66, 0.90],
                sc,
                "Speak to James or Lydia",
            );
            return;
        }
        for (i, (qname, sub)) in quests.iter().take(3).enumerate() {
            let ry = y + 25.0 + i as f32 * 28.0;
            let row_hov = Self::point_in_rect(hm.0, hm.1, [x + 4.0, ry, w - 8.0, 26.0]);
            if row_hov {
                self.draw_hud_fill(x + 4.0, ry, w - 8.0, 25.0, [0.16, 0.125, 0.08, 0.72], sc);
                self.draw_hud_fill(x + 4.0, ry + 1.0, 2.0, 23.0, [0.94, 0.76, 0.36, 0.95], sc);
            }
            if self.hud_icons[HUD_ICON_QUEST_SEAL].is_some() {
                self.push_quad_px(
                    TexKey::HudIcon(HUD_ICON_QUEST_SEAL),
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(x + 7.0),
                    self.map_raw_ly(ry + 4.0),
                    self.map_raw_lx(x + 17.0),
                    self.map_raw_ly(ry + 14.0),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    [1.0, 0.96, 0.90, 0.96],
                    [0.0, 0.0, 0.0, 0.0],
                );
            } else {
                self.draw_hud_fill(x + 8.0, ry + 5.5, 4.0, 4.0, [0.94, 0.76, 0.32, 0.98], sc);
                self.draw_hud_fill(x + 9.0, ry + 6.5, 2.0, 2.0, [1.0, 0.94, 0.72, 0.95], sc);
            }
            let title =
                if qname.len() > 21 { format!("{}..", &qname[..19]) } else { qname.clone() };
            let sub_s = if sub.len() > 26 { format!("{}..", &sub[..24]) } else { sub.clone() };
            self.draw_overlay_text(
                1,
                x + 20.0,
                ry + 2.0,
                if row_hov { [1.0, 0.95, 0.76, 1.0] } else { [0.94, 0.90, 0.80, 0.98] },
                sc,
                &title,
            );
            self.draw_overlay_text(3, x + 20.0, ry + 14.0, [0.72, 0.67, 0.58, 0.90], sc, &sub_s);
        }
    }

    pub(in crate::renderer) unsafe fn render_zone_map(&mut self, sc: [u32; 4]) {
        if !self.zone_map_open || !self.rt_origin_init || self.world_batch_end == 0 {
            return;
        }
        let r = self.zone_map_rect();
        let [x, y, w, h] = r;
        if self.ui_drawer_panel.is_some() {
            self.draw_drawer_nine_slice(x, y, w, h, sc);
        } else {
            self.draw_ornate_frame(r, [0.044, 0.040, 0.038, 0.95], [0.78, 0.62, 0.34, 0.94], sc);
        }
        let zname = chrome::zone_display_name(self.hud_state._mirror).unwrap_or("Astonia");
        let title = format!("{zname}  ({}, {})", self.player_coords.0, self.player_coords.1);
        self.draw_hud_fill(x + 13.0, y + 13.5, w - 26.0, 23.0, [0.055, 0.048, 0.042, 0.90], sc);
        self.draw_hud_fill(x + 13.0, y + 36.5, w - 26.0, 1.0, [0.76, 0.61, 0.34, 0.72], sc);
        let title_ty = self.text_vcenter_y(2, y + 25.0);
        self.draw_overlay_text_centered(
            2,
            x + w * 0.5 - 4.0,
            title_ty,
            [0.98, 0.89, 0.62, 1.0],
            sc,
            &title,
        );
        if self.hud_icons[HUD_ICON_COMPASS].is_some() {
            self.push_quad_px(
                TexKey::HudIcon(HUD_ICON_COMPASS),
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(x + 18.0),
                self.map_raw_ly(y + 17.0),
                self.map_raw_lx(x + 34.0),
                self.map_raw_ly(y + 33.0),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 0.96, 0.88, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        }
        // Close [X]
        let close_r = [x + w - 34.0, y + 16.0, 18.0, 18.0];
        self.draw_close_button(close_r, sc);

        // Centered 244x244 live map view framed in our 9-sliced `ui_card_bezel.png`
        let map_sz = (w - 64.0).min(h - 118.0).clamp(180.0, 256.0).floor();
        let mx = (x + (w - map_sz) * 0.5).floor();
        let my = (y + 52.0).floor();
        self.draw_ornate_frame(
            [mx - 4.0, my - 4.0, map_sz + 8.0, map_sz + 8.0],
            [0.02, 0.02, 0.026, 0.96],
            [0.72, 0.58, 0.34, 0.88],
            sc,
        );
        self.push_quad_px(
            TexKey::Minimap,
            BlendKind::Alpha,
            sc,
            self.map_raw_lx(mx),
            self.map_raw_ly(my),
            self.map_raw_lx(mx + map_sz),
            self.map_raw_ly(my + map_sz),
            0.0,
            0.0,
            1.0,
            1.0,
            [1.0, 1.0, 1.0, 0.98],
            [0.0, 0.0, 0.0, 0.0],
        );
        // Cardinal compass labels optically centered outside the 4px map bezel
        let comp_col = [0.94, 0.82, 0.52, 0.94];
        let n_ty = self.text_vcenter_y(3, my - 9.5);
        let s_ty = self.text_vcenter_y(3, my + map_sz + 10.0);
        let we_ty = self.text_vcenter_y(3, my + map_sz * 0.5);
        self.draw_overlay_text_centered(3, mx + map_sz * 0.5, n_ty, comp_col, sc, "N");
        self.draw_overlay_text_centered(3, mx + map_sz * 0.5, s_ty, comp_col, sc, "S");
        self.draw_overlay_text_centered(3, mx - 11.0, we_ty, comp_col, sc, "W");
        self.draw_overlay_text_centered(3, mx + map_sz + 11.0, we_ty, comp_col, sc, "E");

        // Legend + quick [Teleport] button in footer
        let leg_y = my + map_sz + 20.0;
        let legend: [(&str, [f32; 4]); 5] = [
            ("You", [0.45, 1.0, 0.56, 1.0]),
            ("NPC", [0.35, 0.88, 1.0, 1.0]),
            ("Foe", [1.0, 0.30, 0.28, 1.0]),
            ("Loot", [1.0, 0.84, 0.28, 1.0]),
            ("Portal", [0.75, 0.44, 1.0, 1.0]),
        ];
        let mut lx = x + 22.0;
        let leg_ty = self.text_vcenter_y(3, leg_y + 5.5);
        for (lbl, col) in legend {
            self.draw_hud_fill(lx, leg_y + 3.0, 5.0, 5.0, col, sc);
            self.draw_overlay_text(3, lx + 8.0, leg_ty, [0.88, 0.84, 0.76, 0.94], sc, lbl);
            lx += self.measure_ttf_text(3, lbl) + 18.0;
        }
        let tp_r = [x + w - 92.0, y + h - 38.0, 72.0, 20.0];
        self.draw_ornate_button(
            tp_r[0],
            tp_r[1],
            tp_r[2],
            tp_r[3],
            false,
            [0.64, 0.52, 0.88, 0.90],
            None,
            "Teleport",
            sc,
        );
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
