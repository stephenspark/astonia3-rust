//! Modifier hotkey ribbon and F1-F4 quickslot icon texture sync.

use super::*;

impl WgpuRenderer {
    pub(in crate::renderer) fn format_hotkey_name(raw: &str) -> String {
        match raw.trim().to_ascii_uppercase().as_str() {
            "LIGHTNINGBALL" => "Lightning Ball".to_string(),
            "FIRERING" => "Fire Ring".to_string(),
            "MAGICSHIELD" => "Magic Shield".to_string(),
            other => {
                let mut out = String::with_capacity(other.len());
                for (wi, word) in other.split_whitespace().enumerate() {
                    if wi > 0 {
                        out.push(' ');
                    }
                    let mut chars = word.chars();
                    if let Some(first) = chars.next() {
                        out.push(first.to_ascii_uppercase());
                        for ch in chars {
                            out.push(ch.to_ascii_lowercase());
                        }
                    }
                }
                out
            }
        }
    }

    pub(in crate::renderer) unsafe fn render_hotkey_bar(
        &mut self,
        sc: [u32; 4],
        chat_box: [f32; 4],
        action_bar: [f32; 4],
        has_buffs: bool,
        buff_y: f32,
    ) {
        if self.hud_state.hotkey_slots.is_empty() {
            return;
        }
        let title = match self.hud_state.hotkey_title.as_str() {
            "ALT  SPELLS" => "ALT | Spells".to_string(),
            "CTRL  CHAR" => "CTRL | Target".to_string(),
            "SHIFT  ITEMS" => "SHIFT | Items".to_string(),
            other => other.to_string(),
        };
        let slots: Vec<(String, String, bool, f32, f32)> = self
            .hud_state
            .hotkey_slots
            .iter()
            .map(|s| {
                let nice = Self::format_hotkey_name(&s.name);
                let kw = (self.measure_ttf_text(0, &s.key_label) + 8.0).max(18.0);
                let nw = self.measure_ttf_text(0, &nice);
                (s.key_label.clone(), nice, s.active, kw, nw)
            })
            .collect();

        // Constrain strip cleanly to the open center lane between chat box and right nav strip
        let nav = self.nav_strip_rect();
        let safe_left = chat_box[0] + chat_box[2] + 18.0;
        let safe_right = (nav[0] - 18.0).max(safe_left + 320.0);
        let max_ribbon_w = (safe_right - safe_left).clamp(320.0, 620.0);
        let item_gap = 14.0f32;
        let inner_pad_x = 14.0f32;
        let max_row_w = max_ribbon_w - inner_pad_x * 2.0;

        // Pack items cleanly across 1 or 2 balanced rows so nothing clips or overlaps the chat box
        let total_w: f32 = slots.iter().map(|s| s.3 + 6.0 + s.4).sum::<f32>()
            + item_gap * (slots.len().saturating_sub(1) as f32);
        let split_idx = if total_w <= max_row_w || slots.len() <= 2 {
            slots.len()
        } else {
            // Balanced split closest to half the count
            slots.len().div_ceil(2)
        };
        type HotkeySlotMeasured = (String, String, bool, f32, f32);
        let rows: Vec<&[HotkeySlotMeasured]> = if split_idx < slots.len() {
            vec![&slots[..split_idx], &slots[split_idx..]]
        } else {
            vec![&slots[..]]
        };

        let row_w = |r: &[HotkeySlotMeasured]| -> f32 {
            r.iter().map(|s| s.3 + 6.0 + s.4).sum::<f32>()
                + item_gap * (r.len().saturating_sub(1) as f32)
        };
        let widest_row = rows.iter().map(|r| row_w(r)).fold(0.0f32, f32::max);
        let title_w = self.measure_ttf_text(0, &title);
        let ribbon_w = (widest_row.max(title_w) + inner_pad_x * 2.0).min(max_ribbon_w);
        let header_h = 16.0f32;
        let row_h = 22.0f32;
        let ribbon_h = header_h + rows.len() as f32 * row_h + 10.0;

        // Center directly over the action bar (clamped inside the safe lane clear of chat)
        let ideal_cx = action_bar[0] + action_bar[2] * 0.5;
        let ribbon_x = (ideal_cx - ribbon_w * 0.5)
            .clamp(safe_left, (safe_right - ribbon_w).max(safe_left))
            .floor();
        let bottom_anchor = if has_buffs {
            buff_y - 7.0
        } else {
            // Clear the 17px top iron rail of ui_action_bar.png
            action_bar[1] - 24.0
        };
        let ribbon_y = (bottom_anchor - ribbon_h).max(52.0).floor();

        // Single sleek translucent obsidian ribbon — zero nested heavy rectangles!
        self.draw_hud_fill(
            ribbon_x + 2.0,
            ribbon_y + 3.0,
            ribbon_w,
            ribbon_h,
            [0.0, 0.0, 0.0, 0.44],
            sc,
        );
        self.draw_hud_fill(ribbon_x, ribbon_y, ribbon_w, ribbon_h, [0.024, 0.022, 0.026, 0.86], sc);
        // Subtle antique-gold top & bottom hairline rules matching the forged-iron HUD language
        self.draw_hud_fill(
            ribbon_x + 8.0,
            ribbon_y,
            ribbon_w - 16.0,
            1.0,
            [0.76, 0.62, 0.34, 0.72],
            sc,
        );
        self.draw_hud_fill(
            ribbon_x + 8.0,
            ribbon_y + ribbon_h - 1.0,
            ribbon_w - 16.0,
            1.0,
            [0.62, 0.50, 0.28, 0.58],
            sc,
        );

        // Quiet centered modifier caption
        self.draw_overlay_text_centered(
            0,
            ribbon_x + ribbon_w * 0.5,
            ribbon_y + 4.5,
            [0.86, 0.74, 0.48, 0.92],
            sc,
            &title,
        );
        self.draw_hud_fill(
            ribbon_x + 18.0,
            ribbon_y + header_h + 1.0,
            ribbon_w - 36.0,
            1.0,
            [0.64, 0.54, 0.36, 0.22],
            sc,
        );

        for (ri, row) in rows.iter().enumerate() {
            let rw = row_w(row);
            let mut x = ribbon_x + ((ribbon_w - rw) * 0.5).floor();
            let ry = ribbon_y + header_h + 4.0 + ri as f32 * row_h;
            for (ci, (key_lbl, nice_name, active, kw, nw)) in row.iter().enumerate() {
                if ci > 0 {
                    // Whisper-thin vertical divider between entries
                    self.draw_hud_fill(
                        x - item_gap * 0.5,
                        ry + 5.0,
                        1.0,
                        row_h - 10.0,
                        [0.72, 0.60, 0.40, 0.22],
                        sc,
                    );
                }
                let entry_w = kw + 8.0 + nw;
                if *active {
                    self.draw_hud_fill(
                        x - 4.0,
                        ry + 1.0,
                        entry_w + 8.0,
                        row_h - 2.0,
                        [0.44, 0.34, 0.14, 0.55],
                        sc,
                    );
                }
                let school_col: [f32; 4] = match nice_name.to_ascii_lowercase().as_str() {
                    s if s.contains("fire") => [0.98, 0.42, 0.24, 0.96],
                    s if s.contains("lightning") || s.contains("flash") => [0.46, 0.78, 1.0, 0.96],
                    s if s.contains("freeze") => [0.48, 0.90, 0.98, 0.96],
                    s if s.contains("shield") || s.contains("pulse") => [0.72, 0.56, 1.0, 0.96],
                    s if s.contains("heal") => [0.36, 0.88, 0.54, 0.96],
                    s if s.contains("bless") => [0.96, 0.78, 0.34, 0.96],
                    s if s.contains("warcry") => [0.96, 0.34, 0.34, 0.96],
                    _ => [0.82, 0.68, 0.38, 0.78],
                };
                // Minimal keycap chip with school-colored accent bar
                self.draw_hud_fill(x, ry + 3.5, *kw, row_h - 7.0, [0.10, 0.088, 0.072, 0.92], sc);
                self.draw_hud_fill(x, ry + row_h - 4.5, *kw, 1.5, school_col, sc);
                self.draw_overlay_text_centered(
                    0,
                    x + kw * 0.5,
                    ry + 6.0,
                    [0.98, 0.88, 0.56, 1.0],
                    sc,
                    key_lbl,
                );
                let name_col =
                    if *active { [0.98, 0.92, 0.76, 1.0] } else { [0.92, 0.89, 0.84, 0.95] };
                self.draw_hud_fill(x + kw + 3.5, ry + 7.5, 2.0, row_h - 15.0, school_col, sc);
                self.draw_overlay_text(0, x + kw + 8.0, ry + 6.0, name_col, sc, nice_name);
                x += entry_w + item_gap;
            }
        }
    }

    pub(in crate::renderer) unsafe fn render_target_frame(&mut self, sc: [u32; 4]) {
        if !self.target_frame.active || self.world_batch_end == 0 {
            return;
        }
        let (_, _, _, r) = self.modern_hud_rects();
        let is_boss = self.target_frame.kind == 2
            && (self.target_frame.level >= 50 || {
                let low = self.target_frame.name.to_ascii_lowercase();
                ["lord", "dragon", "king", "queen", "boss", "islena", "baron", "fire demon"]
                    .iter()
                    .any(|t| low.contains(t))
            });
        let (x, y, w, h) = if is_boss {
            (r[0] - 24.0, r[1], r[2] + 48.0, r[3] + 4.0)
        } else {
            (r[0], r[1], r[2], r[3])
        };
        let (bdr, bar_col, name_col, role_lbl) = if is_boss {
            ([0.98, 0.78, 0.28, 0.98], [0.86, 0.14, 0.22, 0.98], [1.0, 0.91, 0.56, 1.0], "BOSS")
        } else {
            match self.target_frame.kind {
                1 => (
                    [0.96, 0.78, 0.24, 0.92],
                    [0.92, 0.72, 0.20, 0.95],
                    [1.0, 0.90, 0.50, 1.0],
                    "LOOT",
                ),
                3 => (
                    [0.34, 0.84, 0.98, 0.92],
                    [0.22, 0.72, 0.90, 0.95],
                    [0.78, 0.96, 1.0, 1.0],
                    "NPC",
                ),
                4 => (
                    [0.30, 0.90, 0.52, 0.92],
                    [0.22, 0.80, 0.44, 0.95],
                    [0.78, 1.0, 0.84, 1.0],
                    "USE",
                ),
                _ => (
                    [0.92, 0.32, 0.30, 0.94],
                    [0.80, 0.16, 0.18, 0.96],
                    [1.0, 0.86, 0.84, 1.0],
                    "ENEMY",
                ),
            }
        };
        if self.ui_top_strip.is_some() {
            let tint = if is_boss { [1.14, 0.96, 0.78, 0.99] } else { [1.0, 1.0, 1.0, 0.98] };
            self.draw_horiz_three_slice(
                TexKey::UiTopStrip,
                x - 10.0,
                y - 5.0,
                w + 20.0,
                h + 10.0,
                64.0 / 1024.0,
                64.0 / 165.0,
                tint,
                sc,
            );
            if is_boss {
                self.draw_hud_fill(x + 8.0, y + 1.0, w - 16.0, 1.5, bdr, sc);
            }
            self.draw_hud_fill(x + 8.0, y + h - 2.0, w - 16.0, 1.5, bdr, sc);
        } else {
            self.draw_ornate_frame([x, y, w, h], [0.055, 0.045, 0.045, 0.88], bdr, sc);
        }

        let title = if is_boss && self.target_frame.level > 0 {
            format!("[BOSS] {}  (Lv. {})", self.target_frame.name, self.target_frame.level)
        } else if self.target_frame.level > 0 {
            format!("{}  (Lv. {})", self.target_frame.name, self.target_frame.level)
        } else {
            self.target_frame.name.clone()
        };
        self.draw_overlay_text(1, x + 12.0, y + 6.5, name_col, sc, &title);

        if self.target_frame.locked {
            let lx = x + w - 56.0;
            self.draw_ornate_button(
                lx,
                y + 4.5,
                46.0,
                15.0,
                true,
                [0.96, 0.78, 0.28, 0.96],
                None,
                "TAB X",
                sc,
            );
        } else {
            // Subtle borderless role tag tucked cleanly inside right edge
            let rw = self.measure_ttf_text(0, role_lbl);
            let role_col = [bdr[0], bdr[1], bdr[2], 0.88];
            self.draw_overlay_text(0, x + w - rw - 12.0, y + 8.0, role_col, sc, role_lbl);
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

    pub fn set_fkey_sprites(&mut self, sprites: [i32; 4]) {
        self.hud_state.fkey_sprites = sprites;
    }

    pub(in crate::renderer) fn sync_fkey_textures(&mut self) {
        for i in 0..4 {
            let sid = self.hud_state.fkey_sprites[i];
            if self.fkey_tex[i].0 == sid {
                continue;
            }
            self.fkey_tex[i].0 = sid;
            self.fkey_tex[i].1 = None;
            if sid <= 0 {
                continue;
            }
            let bucket = (sid / 1000) * 1000;
            let path = format!("assets/gfx_hd/{bucket:08}/{sid:08}.png");
            if let Ok(bytes) = std::fs::read(&path) {
                if let Some((w, h, rgba)) = Self::decode_embedded_png(&bytes) {
                    let tex = Self::upload_rgba_tex(
                        &self.device,
                        &self.queue,
                        &self.tex_bgl,
                        &self.sampler_linear,
                        &self.sampler_nearest,
                        w,
                        h,
                        &rgba,
                    );
                    self.fkey_tex[i].1 = Some(tex);
                }
            }
        }
    }
}
