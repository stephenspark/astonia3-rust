//! Modifier hotkey ribbon and F1-F4 quickslot icon texture sync.

use super::*;

impl WgpuRenderer {
    pub fn set_spell_bar(&mut self, slots: Vec<SpellBarSlot>) {
        self.spell_bar = slots;
        if let Some(op) = self.armed_spell {
            if !self.spell_bar.iter().any(|s| s.opcode == op && s.can_afford) {
                self.armed_spell = None;
            }
        }
    }

    pub fn poll_spell_cast(&mut self) -> Option<(u8, bool)> {
        self.pending_spell_cast.take()
    }

    pub fn armed_spell(&self) -> Option<u8> {
        self.armed_spell
    }

    pub fn set_armed_spell(&mut self, op: Option<u8>) {
        self.armed_spell = op;
    }

    pub fn set_player_cast(&mut self, cast: Option<PlayerCastState>) {
        self.player_cast = cast;
    }

    pub fn spell_bar_rclick(&mut self, lx: f32, ly: f32) -> bool {
        if self.tuning.photo_mode || !self.in_game_frame {
            return false;
        }
        if let Some(op) = self.hit_test_spell_bar(lx, ly) {
            self.pending_spell_cast = Some((op, true));
            return true;
        }
        false
    }

    /// Computes clickable square icon spell-slot rects directly above the bottom action bar,
    /// shifting left if necessary so a docked Container/Shop drawer never overlaps the rightmost slot.
    pub(in crate::renderer) fn spell_bar_slot_rects_clamped(
        action_bar: [f32; 4],
        count: usize,
        max_right_x: Option<f32>,
    ) -> Vec<[f32; 4]> {
        if count == 0 {
            return Vec::new();
        }
        let slot_h = 30.0f32;
        let gap = 4.0f32;
        let max_total = (action_bar[2] + 92.0).max(260.0);
        let slot_w =
            ((max_total - gap * count.saturating_sub(1) as f32) / count as f32).clamp(28.0, 32.0);
        let total_w = slot_w * count as f32 + gap * count.saturating_sub(1) as f32;
        let mut x0 = (action_bar[0] + (action_bar[2] - total_w) * 0.5).floor();
        if let Some(lim) = max_right_x {
            let max_x0 = (lim - total_w - 8.0).floor();
            if x0 > max_x0 {
                x0 = max_x0.max(12.0);
            }
        }
        let y0 = (action_bar[1] - 51.0).floor();
        (0..count).map(|i| [x0 + i as f32 * (slot_w + gap), y0, slot_w, slot_h]).collect()
    }

    #[cfg(test)]
    pub(in crate::renderer) fn spell_bar_slot_rects(
        action_bar: [f32; 4],
        count: usize,
    ) -> Vec<[f32; 4]> {
        Self::spell_bar_slot_rects_clamped(action_bar, count, None)
    }

    fn spell_bar_right_limit(&self) -> Option<f32> {
        if self.hud_state.con_cnt <= 0 {
            return None;
        }
        let v = crate::display::window::view();
        let (_, [cx0, _, _, _], _) =
            crate::gui::layout::compute_modern_drawer_rects(v.XRES, v.YRES, v.x_offset, v.y_offset);
        Some((cx0 + v.x_offset) as f32)
    }

    pub(in crate::renderer) fn spell_bar_bounds(&self) -> Option<[f32; 4]> {
        if self.spell_bar.is_empty() {
            return None;
        }
        let (_, _, action_bar, _) = self.modern_hud_rects();
        let rects = Self::spell_bar_slot_rects_clamped(
            action_bar,
            self.spell_bar.len(),
            self.spell_bar_right_limit(),
        );
        let first = rects.first()?;
        let last = rects.last()?;
        Some([first[0] - 4.0, first[1] - 3.0, (last[0] + last[2] - first[0]) + 8.0, first[3] + 6.0])
    }

    pub(in crate::renderer) fn hit_test_spell_bar(&self, lx: f32, ly: f32) -> Option<u8> {
        if self.spell_bar.is_empty() {
            return None;
        }
        let (_, _, action_bar, _) = self.modern_hud_rects();
        let rects = Self::spell_bar_slot_rects_clamped(
            action_bar,
            self.spell_bar.len(),
            self.spell_bar_right_limit(),
        );
        for (i, r) in rects.iter().enumerate() {
            if Self::point_in_rect(lx, ly, *r) {
                return Some(self.spell_bar[i].opcode);
            }
        }
        None
    }

    /// Renders the forged dark-fantasy Spell Icon Bar and returns the hovered slot & anchor X
    /// so `render_modern_hud` can draw a rich multi-line tooltip card cleanly above all HUD chrome.
    pub(in crate::renderer) unsafe fn render_spell_bar(
        &mut self,
        sc: [u32; 4],
        action_bar: [f32; 4],
    ) -> Option<(SpellBarSlot, f32, f32)> {
        if self.spell_bar.is_empty() {
            return None;
        }
        if crate::gui::popups::POPUP_STATE.with_borrow(|p| p.teleporter != 0 || p.show_color != 0) {
            return None;
        }
        let slots = self.spell_bar.clone();
        let rects = Self::spell_bar_slot_rects_clamped(
            action_bar,
            slots.len(),
            self.spell_bar_right_limit(),
        );
        let bar_top_y = rects.first().map(|r| r[1] - 5.0).unwrap_or(action_bar[1] - 56.0);
        if let (Some(first), Some(last)) = (rects.first(), rects.last()) {
            let bx = first[0] - 6.0;
            let by = first[1] - 4.0;
            let bw = (last[0] + last[2] - first[0]) + 12.0;
            let bh = first[3] + 8.0;
            self.draw_ornate_frame(
                [bx, by, bw, bh],
                [0.028, 0.024, 0.022, 0.92],
                [0.64, 0.52, 0.32, 0.86],
                sc,
            );
            // Tiny brass flange rivets on the left & right rails
            let rcol = [0.84, 0.68, 0.38, 0.90];
            self.draw_hud_fill(bx + 2.0, by + bh * 0.5 - 1.5, 2.0, 3.0, rcol, sc);
            self.draw_hud_fill(bx + bw - 4.0, by + bh * 0.5 - 1.5, 2.0, 3.0, rcol, sc);
        }

        let hm = (self.hover_mx, self.hover_my);
        let armed_op = self.armed_spell;
        let pulse = 0.65 + 0.35 * (self.start_time.elapsed().as_secs_f32() * 7.0).sin();
        let mut hovered_slot: Option<(SpellBarSlot, f32, f32)> = None;
        for (slot, r) in slots.iter().zip(rects.iter()) {
            let hov = Self::point_in_rect(hm.0, hm.1, *r);
            let is_armed = armed_op == Some(slot.opcode);
            if hov {
                hovered_slot = Some((slot.clone(), r[0] + r[2] * 0.5, bar_top_y - 6.0));
            }
            let alpha_mul = if slot.can_afford { 1.0 } else { 0.42 };

            // 1. Textured iron slot socket (`ui_slot_well.png`)
            if self.ui_slot_well.is_some() {
                let well_tint = if is_armed {
                    [1.30, 1.15, 0.86, 1.0]
                } else if hov && slot.can_afford {
                    [1.16, 1.08, 0.94, 1.0]
                } else if !slot.can_afford {
                    [0.55, 0.52, 0.52, 0.90]
                } else {
                    [0.94, 0.92, 0.88, 0.98]
                };
                self.push_quad_px(
                    TexKey::UiSlotWell,
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(r[0]),
                    self.map_raw_ly(r[1]),
                    self.map_raw_lx(r[0] + r[2]),
                    self.map_raw_ly(r[1] + r[3]),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    well_tint,
                    [0.0, 0.0, 0.0, 0.0],
                );
            } else {
                self.draw_ui_box(
                    *r,
                    [0.04, 0.036, 0.034, 0.94],
                    [0.48, 0.39, 0.25, 0.82 * alpha_mul],
                    sc,
                );
            }

            // 2. Painted dark-fantasy spell icon inset inside the socket
            let has_icon = self.spell_icons.get(slot.icon_idx).and_then(|o| o.as_ref()).is_some();
            if has_icon {
                let inset = 2.5f32;
                let ix = r[0] + inset;
                let iy = r[1] + inset;
                let iw = (r[2] - inset * 2.0).max(8.0);
                let ih = (r[3] - inset * 2.0).max(8.0);
                let icon_tint = if !slot.can_afford {
                    [0.42, 0.40, 0.44, 0.78]
                } else if is_armed {
                    [1.18, 1.12, 0.98, 1.0]
                } else if hov {
                    [1.12, 1.08, 1.02, 1.0]
                } else {
                    [0.98, 0.96, 0.94, 0.98]
                };
                self.push_quad_px(
                    TexKey::SpellIcon(slot.icon_idx),
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(ix),
                    self.map_raw_ly(iy),
                    self.map_raw_lx(ix + iw),
                    self.map_raw_ly(iy + ih),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    icon_tint,
                    [0.0, 0.0, 0.0, 0.0],
                );
            } else {
                self.draw_overlay_text_centered(
                    3,
                    r[0] + r[2] * 0.5,
                    r[1] + 10.0,
                    [0.94, 0.88, 0.76, alpha_mul],
                    sc,
                    &slot.short_name,
                );
            }

            // 3. School-tinted metallic bezel highlight (pulsing gilded border when armed or active)
            let bdr = if is_armed {
                [1.0, 0.88 * pulse + 0.12, 0.44, 1.0]
            } else if slot.active {
                [slot.accent[0], slot.accent[1], slot.accent[2], 0.98]
            } else if hov && slot.can_afford {
                [0.95, 0.80, 0.44, 0.96]
            } else {
                [
                    slot.accent[0] * 0.55,
                    slot.accent[1] * 0.55,
                    slot.accent[2] * 0.55,
                    0.58 * alpha_mul,
                ]
            };
            let t_bdr = if is_armed || slot.active { 1.5 } else { 1.0 };
            self.draw_hud_fill(r[0], r[1], r[2], t_bdr, bdr, sc);
            self.draw_hud_fill(r[0], r[1] + r[3] - t_bdr, r[2], t_bdr, bdr, sc);
            self.draw_hud_fill(r[0], r[1], t_bdr, r[3], bdr, sc);
            self.draw_hud_fill(r[0] + r[2] - t_bdr, r[1], t_bdr, r[3], bdr, sc);

            // 4. Micro keycap tag tucked top-left (`A1`..`A9`) over tiny smoked obsidian backing
            self.draw_hud_fill(r[0] + 1.5, r[1] + 1.5, 13.0, 8.5, [0.02, 0.018, 0.018, 0.76], sc);
            self.draw_overlay_text(
                3,
                r[0] + 2.2,
                r[1] + 1.2,
                [0.96, 0.85, 0.56, 0.96 * alpha_mul],
                sc,
                &slot.key_hint,
            );

            // 5. Sapphire mana cost gem tucked bottom-right (or crimson if OOM)
            if slot.mana_cost > 0 {
                let cost_s = format!("{}", slot.mana_cost);
                let cw = (self.measure_ttf_text(3, &cost_s) + 4.0).max(9.0);
                let cx = r[0] + r[2] - cw - 1.5;
                let cy = r[1] + r[3] - 9.5;
                self.draw_hud_fill(cx, cy, cw, 8.5, [0.02, 0.026, 0.052, 0.82], sc);
                let mcol = if slot.can_afford {
                    [0.54, 0.84, 1.0, 0.98]
                } else {
                    [0.98, 0.36, 0.34, 0.98]
                };
                self.draw_overlay_text_centered(3, cx + cw * 0.5, cy - 0.3, mcol, sc, &cost_s);
            }

            // 6. Active buff diamond glint top-right
            if slot.active {
                self.draw_hud_fill(r[0] + r[2] - 5.5, r[1] + 2.5, 3.5, 3.5, slot.accent, sc);
            }
        }

        if let Some(op) = armed_op {
            use crate::net::protocol::{CL_BALL, CL_BLESS, CL_FIREBALL, CL_HEAL};
            let hint = match op {
                CL_FIREBALL => {
                    "Aiming Fireball - Click target or tile  |  R-Click slot: Fire Ring  |  Esc: Cancel"
                }
                CL_BALL => {
                    "Aiming Lightning Ball - Click target or tile  |  Esc / R-Click: Cancel"
                }
                CL_BLESS => {
                    "Targeting Bless - Click ally, or click Bless again / R-Click slot for Self  |  Esc: Cancel"
                }
                CL_HEAL => {
                    "Targeting Heal - Click ally, or click Heal again / R-Click slot for Self  |  Esc: Cancel"
                }
                _ => "Targeting Spell - Click target  |  Esc / R-Click: Cancel",
            };
            let cx = action_bar[0] + action_bar[2] * 0.5;
            let hw = (self.measure_ttf_text(0, hint) + 22.0).min(self.log_w as f32 - 20.0);
            let hx = (cx - hw * 0.5).clamp(8.0, (self.log_w as f32 - hw - 8.0).max(8.0)).floor();
            let hy = (bar_top_y - 23.0).floor();
            self.draw_hud_fill(hx + 1.0, hy + 2.0, hw, 19.0, [0.0, 0.0, 0.0, 0.54], sc);
            self.draw_ornate_frame(
                [hx, hy, hw, 19.0],
                [0.055, 0.042, 0.026, 0.95],
                [0.96, 0.78, 0.36, 0.94],
                sc,
            );
            self.draw_overlay_text_centered(
                0,
                hx + hw * 0.5,
                hy + 4.0,
                [1.0, 0.94, 0.76, 1.0],
                sc,
                hint,
            );
        }
        hovered_slot
    }

    /// Traditional dark-fantasy centered Cast Bar floating cleanly above the Spell Bar
    /// whenever the player is actively channeling or casting a spell.
    pub(in crate::renderer) unsafe fn render_player_cast_bar(
        &mut self,
        sc: [u32; 4],
        action_bar: [f32; 4],
        has_spell_bar: bool,
    ) {
        let Some(cast) = self.player_cast.clone() else {
            return;
        };
        if crate::gui::popups::POPUP_STATE.with_borrow(|p| p.teleporter != 0 || p.show_color != 0) {
            return;
        }
        let bar_w = 212.0f32;
        let bar_h = 20.0f32;
        let icon_sz = 22.0f32;
        let has_icon =
            cast.icon_idx.and_then(|i| self.spell_icons.get(i)).and_then(|o| o.as_ref()).is_some();
        let total_w = if has_icon { bar_w + icon_sz + 4.0 } else { bar_w };
        let x0 = (action_bar[0] + (action_bar[2] - total_w) * 0.5).floor();
        let y0 = if has_spell_bar {
            (action_bar[1] - 83.0).floor()
        } else {
            (action_bar[1] - 50.0).floor()
        };

        let bx = if has_icon { x0 + icon_sz + 4.0 } else { x0 };
        let by = y0 + 1.0;

        // Docked painted spell icon in tarnished-gold iron socket on the left
        if has_icon {
            let idx = cast.icon_idx.unwrap_or(0);
            self.draw_hud_fill(x0 + 1.0, y0 + 2.0, icon_sz, icon_sz, [0.0, 0.0, 0.0, 0.56], sc);
            self.draw_ui_box(
                [x0, y0, icon_sz, icon_sz],
                [0.04, 0.034, 0.030, 0.98],
                [cast.accent[0], cast.accent[1], cast.accent[2], 0.94],
                sc,
            );
            self.push_quad_px(
                TexKey::SpellIcon(idx),
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(x0 + 2.0),
                self.map_raw_ly(y0 + 2.0),
                self.map_raw_lx(x0 + icon_sz - 2.0),
                self.map_raw_ly(y0 + icon_sz - 2.0),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.05, 1.02, 0.98, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        }

        // Forged iron & antique-bronze cast bar frame
        self.draw_hud_fill(bx + 1.0, by + 2.0, bar_w, bar_h, [0.0, 0.0, 0.0, 0.54], sc);
        self.draw_ornate_frame(
            [bx, by, bar_w, bar_h],
            [0.042, 0.034, 0.028, 0.95],
            [cast.accent[0] * 0.92, cast.accent[1] * 0.86, cast.accent[2] * 0.72, 0.95],
            sc,
        );

        // Recessed inner trough & luminous jewel progress fill
        let tx = bx + 3.0;
        let ty = by + 3.0;
        let tw = bar_w - 6.0;
        let th = bar_h - 6.0;
        self.draw_hud_fill(tx, ty, tw, th, [0.028, 0.024, 0.024, 0.95], sc);
        let fw = (tw * cast.progress.clamp(0.0, 1.0)).max(2.0);
        let core = cast.accent;
        let deep = [core[0] * 0.48, core[1] * 0.48, core[2] * 0.48, 0.96];
        let bright =
            [(core[0] * 1.18).min(1.0), (core[1] * 1.18).min(1.0), (core[2] * 1.18).min(1.0), 0.98];
        self.draw_hud_fill(tx, ty, fw, th, deep, sc);
        self.draw_hud_fill(
            tx,
            ty,
            fw,
            th * 0.64,
            [core[0] * 0.85, core[1] * 0.85, core[2] * 0.85, 0.96],
            sc,
        );
        self.draw_hud_fill(tx, ty, fw, th * 0.28, bright, sc);
        self.draw_hud_fill(tx, ty, fw, 1.0, [1.0, 0.97, 0.88, 0.35], sc);
        // Leading incandescent casting spark
        let spark_x = (tx + fw - 3.0).max(tx);
        self.draw_hud_fill(spark_x, ty - 0.5, 3.0, th + 1.0, [1.0, 0.96, 0.82, 0.96], sc);

        // Medieval serif spell name (left) + tabular remaining time (right)
        self.draw_outlined_text(
            1,
            tx + 6.0,
            by + 4.5,
            [1.0, 0.96, 0.84, 1.0],
            sc,
            &cast.spell_name,
        );
        let rem_s = format!("{:.1}s", cast.remaining_sec.max(0.0));
        self.draw_tabular_right(3, tx + tw - 5.0, by + 5.5, [0.98, 0.90, 0.66, 0.98], sc, &rem_s);
    }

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
        } else if self.player_cast.is_some() {
            if !self.spell_bar.is_empty() {
                action_bar[1] - 90.0
            } else {
                action_bar[1] - 58.0
            }
        } else if !self.spell_bar.is_empty() {
            action_bar[1] - 60.0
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
