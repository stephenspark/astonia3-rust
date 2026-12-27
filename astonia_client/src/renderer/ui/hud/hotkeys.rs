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
            if self.ui_top_strip.is_some() {
                self.draw_horiz_three_slice(
                    TexKey::UiTopStrip,
                    bx - 9.0,
                    by - 4.0,
                    bw + 18.0,
                    bh + 8.0,
                    64.0 / 1024.0,
                    64.0 / 165.0,
                    [0.96, 0.94, 0.92, 0.98],
                    sc,
                );
            } else {
                self.draw_ornate_frame(
                    [bx, by, bw, bh],
                    [0.028, 0.024, 0.022, 0.92],
                    [0.64, 0.52, 0.32, 0.86],
                    sc,
                );
            }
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
            let key_ty = self.text_vcenter_y(3, r[1] + 5.75);
            self.draw_overlay_text(
                3,
                r[0] + 2.2,
                key_ty,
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
                let cost_ty = self.text_vcenter_y(3, cy + 4.25);
                self.draw_overlay_text_centered(3, cx + cw * 0.5, cost_ty, mcol, sc, &cost_s);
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
            if self.ui_top_strip.is_some() {
                self.draw_horiz_three_slice(
                    TexKey::UiTopStrip,
                    hx - 9.0,
                    hy - 3.0,
                    hw + 18.0,
                    25.0,
                    64.0 / 1024.0,
                    64.0 / 165.0,
                    [1.12, 1.02, 0.84, 0.98],
                    sc,
                );
            } else {
                self.draw_hud_fill(hx + 1.0, hy + 2.0, hw, 19.0, [0.0, 0.0, 0.0, 0.54], sc);
                self.draw_ornate_frame(
                    [hx, hy, hw, 19.0],
                    [0.055, 0.042, 0.026, 0.95],
                    [0.96, 0.78, 0.36, 0.94],
                    sc,
                );
            }
            let hint_ty = self.text_vcenter_y(0, hy + 9.5);
            self.draw_overlay_text_centered(
                0,
                hx + hw * 0.5,
                hint_ty,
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

        // Docked painted spell icon in tarnished-gold iron socket (`ui_slot_well.png`) on the left
        if has_icon {
            let idx = cast.icon_idx.unwrap_or(0);
            self.draw_hud_fill(x0 + 1.0, y0 + 2.0, icon_sz, icon_sz, [0.0, 0.0, 0.0, 0.56], sc);
            self.draw_icon_socket(
                [x0, y0, icon_sz, icon_sz],
                Some(TexKey::SpellIcon(idx)),
                2.0,
                [1.05, 1.02, 0.98, 1.0],
                Some([cast.accent[0], cast.accent[1], cast.accent[2], 0.94]),
                sc,
            );
        }

        // Forged iron & antique-bronze cast bar using the unified 3-sliced `ui_bar_frame.png`
        self.draw_hud_fill(bx + 1.0, by + 2.0, bar_w, bar_h, [0.0, 0.0, 0.0, 0.54], sc);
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
        let spark_x = (tx + fw - 3.0).max(tx);
        self.draw_hud_fill(spark_x, ty - 0.5, 3.0, th + 1.0, [1.0, 0.96, 0.82, 0.96], sc);
        if self.ui_bar_frame.is_some() {
            self.draw_bar_frame_three_slice(
                bx - 4.0,
                by - 2.0,
                bar_w + 8.0,
                bar_h + 4.0,
                [1.0, 0.98, 0.94, 0.99],
                sc,
            );
        } else {
            self.draw_ornate_frame(
                [bx, by, bar_w, bar_h],
                [0.0, 0.0, 0.0, 0.0],
                [cast.accent[0] * 0.92, cast.accent[1] * 0.86, cast.accent[2] * 0.72, 0.95],
                sc,
            );
        }

        // Medieval serif spell name (left) + tabular remaining time (right)
        let cast_cy = by + bar_h * 0.5;
        let name_ty = self.text_vcenter_y(1, cast_cy);
        let rem_ty = self.text_vcenter_y(3, cast_cy);
        self.draw_outlined_text(1, tx + 6.0, name_ty, [1.0, 0.96, 0.84, 1.0], sc, &cast.spell_name);
        let rem_s = format!("{:.1}s", cast.remaining_sec.max(0.0));
        self.draw_tabular_right(3, tx + tw - 5.0, rem_ty, [0.98, 0.90, 0.66, 0.98], sc, &rem_s);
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

    fn hotkey_spell_visual(name: &str) -> (Option<usize>, [f32; 4]) {
        let low = name.to_ascii_lowercase();
        if low.contains("fire") {
            (Some(3), [0.98, 0.44, 0.24, 0.96])
        } else if low.contains("flash") {
            (Some(5), [0.52, 0.84, 1.0, 0.96])
        } else if low.contains("lightning") {
            (Some(4), [0.46, 0.76, 1.0, 0.96])
        } else if low.contains("freeze") {
            (Some(6), [0.48, 0.90, 0.98, 0.96])
        } else if low.contains("shield") {
            (Some(2), [0.68, 0.56, 1.0, 0.96])
        } else if low.contains("pulse") {
            (Some(8), [0.76, 0.48, 0.98, 0.96])
        } else if low.contains("heal") {
            (Some(1), [0.36, 0.88, 0.54, 0.96])
        } else if low.contains("bless") {
            (Some(0), [0.96, 0.78, 0.34, 0.96])
        } else if low.contains("warcry") {
            (Some(7), [0.96, 0.36, 0.34, 0.96])
        } else {
            (None, [0.84, 0.70, 0.38, 0.86])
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
        let (mod_tag, subtitle, tag_accent) = match self.hud_state.hotkey_title.as_str() {
            "ALT  SPELLS" => {
                ("ALT", "Quick Cast  (Self / Ground)".to_string(), [0.96, 0.78, 0.36, 0.96])
            }
            "CTRL  CHAR" => {
                ("CTRL", "Target Cast  (Hostile / Ally)".to_string(), [0.94, 0.38, 0.30, 0.96])
            }
            "SHIFT  ITEMS" => {
                ("SHIFT", "Quick Items & Actions".to_string(), [0.46, 0.78, 0.98, 0.96])
            }
            other => ("MOD", other.to_string(), [0.88, 0.74, 0.44, 0.94]),
        };

        struct ModCard {
            key_label: String,
            name: String,
            active: bool,
            icon_idx: Option<usize>,
            accent: [f32; 4],
        }
        let cards: Vec<ModCard> = self
            .hud_state
            .hotkey_slots
            .iter()
            .map(|s| {
                let nice = Self::format_hotkey_name(&s.name);
                let (icon_idx, accent) = Self::hotkey_spell_visual(&nice);
                let key_clean = s.key_label.replace('/', " / ");
                ModCard { key_label: key_clean, name: nice, active: s.active, icon_idx, accent }
            })
            .collect();

        // Constrain panel cleanly to the open center lane between chat box and right nav strip
        let nav = self.nav_strip_rect();
        let safe_left = chat_box[0] + chat_box[2] + 16.0;
        let safe_right = (nav[0] - 16.0).max(safe_left + 340.0);
        let max_panel_w = (safe_right - safe_left).clamp(340.0, 640.0);

        let pad_x = 12.0f32;
        let gap_x = 6.0f32;
        let gap_y = 6.0f32;
        let tile_h = 30.0f32;
        let header_h = 22.0f32;

        // Uniform forged card width sized to fit the longest spell name cleanly without truncation
        let widest_text = cards
            .iter()
            .map(|c| self.measure_ttf_text(1, &c.name).max(self.measure_ttf_text(3, &c.key_label)))
            .fold(64.0f32, f32::max);
        let ideal_tile_w = (34.0 + widest_text + 8.0).clamp(96.0, 112.0).ceil();
        let max_cols = (((max_panel_w - pad_x * 2.0 + gap_x) / (ideal_tile_w + gap_x)).floor()
            as usize)
            .clamp(2, 5);
        let cols_per_row = if cards.len() <= max_cols {
            cards.len()
        } else {
            cards.len().div_ceil(2).min(max_cols)
        };
        let row_count = cards.len().div_ceil(cols_per_row.max(1));
        let tile_w = ideal_tile_w
            .min(
                (max_panel_w - pad_x * 2.0 - gap_x * cols_per_row.saturating_sub(1) as f32)
                    / cols_per_row.max(1) as f32,
            )
            .floor();
        let grid_w = tile_w * cols_per_row as f32 + gap_x * cols_per_row.saturating_sub(1) as f32;
        let panel_w = (grid_w + pad_x * 2.0).max(260.0).min(max_panel_w);
        let panel_h = header_h
            + 10.0
            + row_count as f32 * tile_h
            + row_count.saturating_sub(1) as f32 * gap_y
            + 10.0;

        let ideal_cx = action_bar[0] + action_bar[2] * 0.5;
        let px = (ideal_cx - panel_w * 0.5)
            .clamp(safe_left, (safe_right - panel_w).max(safe_left))
            .floor();
        let bottom_anchor = if has_buffs {
            buff_y - 8.0
        } else if self.player_cast.is_some() {
            if !self.spell_bar.is_empty() {
                action_bar[1] - 92.0
            } else {
                action_bar[1] - 60.0
            }
        } else if !self.spell_bar.is_empty() {
            action_bar[1] - 62.0
        } else {
            action_bar[1] - 24.0
        };
        let py = (bottom_anchor - panel_h).max(52.0).floor();

        // Ornate 9-sliced obsidian grimoire card frame + grounding shadow
        self.draw_hud_fill(px + 2.0, py + 3.0, panel_w, panel_h, [0.0, 0.0, 0.0, 0.54], sc);
        self.draw_ornate_frame(
            [px, py, panel_w, panel_h],
            [0.032, 0.028, 0.028, 0.95],
            [tag_accent[0] * 0.82, tag_accent[1] * 0.78, tag_accent[2] * 0.68, 0.88],
            sc,
        );

        // Carved header bar with forged modifier key badge + clear mode subtitle
        self.draw_hud_fill(
            px + 5.0,
            py + 4.0,
            panel_w - 10.0,
            header_h,
            [0.052, 0.044, 0.038, 0.92],
            sc,
        );
        self.draw_hud_fill(
            px + 10.0,
            py + 4.0 + header_h,
            panel_w - 20.0,
            1.0,
            [tag_accent[0] * 0.76, tag_accent[1] * 0.68, tag_accent[2] * 0.52, 0.58],
            sc,
        );
        let hdr_cy = py + 4.0 + header_h * 0.5;
        let badge_w = (self.measure_ttf_text(3, mod_tag) + 14.0).max(34.0);
        let badge_h = 15.0;
        let badge_x = px + 11.0;
        let badge_y = (hdr_cy - badge_h * 0.5).floor();
        if self.ui_button_iron.is_some() {
            self.draw_horiz_three_slice(
                TexKey::UiButtonIron,
                badge_x,
                badge_y,
                badge_w,
                badge_h,
                32.0 / 384.0,
                32.0 / 138.0,
                [1.16, 1.06, 0.88, 1.0],
                sc,
            );
        } else {
            self.draw_ui_box(
                [badge_x, badge_y, badge_w, badge_h],
                [0.14, 0.11, 0.08, 0.96],
                tag_accent,
                sc,
            );
        }
        self.draw_hud_fill(
            badge_x + 3.0,
            badge_y + badge_h - 1.5,
            badge_w - 6.0,
            1.5,
            tag_accent,
            sc,
        );
        let badge_ty = self.text_vcenter_y(3, hdr_cy);
        self.draw_overlay_text_centered(
            3,
            badge_x + badge_w * 0.5,
            badge_ty,
            [1.0, 0.93, 0.72, 1.0],
            sc,
            mod_tag,
        );
        let sub_ty = self.text_vcenter_y(1, hdr_cy);
        self.draw_overlay_text(
            1,
            badge_x + badge_w + 8.0,
            sub_ty,
            [0.96, 0.88, 0.66, 0.98],
            sc,
            &subtitle,
        );
        if panel_w >= 360.0 {
            let hint_ty = self.text_vcenter_y(3, hdr_cy);
            self.draw_overlay_text_right(
                3,
                px + panel_w - 12.0,
                hint_ty,
                [0.68, 0.63, 0.54, 0.88],
                sc,
                "Press key to cast",
            );
        }

        // Uniform forged spell-tile grid (centered per row)
        let grid_y0 = py + 4.0 + header_h + 7.0;
        for row_idx in 0..row_count {
            let start = row_idx * cols_per_row;
            let end = (start + cols_per_row).min(cards.len());
            let row_slice = &cards[start..end];
            let rw =
                row_slice.len() as f32 * tile_w + row_slice.len().saturating_sub(1) as f32 * gap_x;
            let mut tx = (px + (panel_w - rw) * 0.5).floor();
            let ty = grid_y0 + row_idx as f32 * (tile_h + gap_y);

            for card in row_slice {
                // Forged iron card backing (`ui_button_iron.png` 3-slice)
                if self.ui_button_iron.is_some() {
                    let tint = if card.active {
                        [1.20, 1.08, 0.84, 1.0]
                    } else {
                        [0.88, 0.86, 0.83, 0.98]
                    };
                    self.draw_horiz_three_slice(
                        TexKey::UiButtonIron,
                        tx,
                        ty,
                        tile_w,
                        tile_h,
                        32.0 / 384.0,
                        32.0 / 138.0,
                        tint,
                        sc,
                    );
                } else {
                    self.draw_ui_box(
                        [tx, ty, tile_w, tile_h],
                        if card.active {
                            [0.16, 0.13, 0.08, 0.95]
                        } else {
                            [0.06, 0.055, 0.052, 0.94]
                        },
                        if card.active { [0.95, 0.78, 0.36, 0.95] } else { card.accent },
                        sc,
                    );
                }
                if card.active {
                    self.draw_hud_fill(
                        tx + 4.0,
                        ty + tile_h - 2.0,
                        tile_w - 8.0,
                        1.8,
                        [0.96, 0.78, 0.34, 0.98],
                        sc,
                    );
                }

                // Painted spell icon seated inside a crisp wrought-iron socket on the left
                let icon_tex = card
                    .icon_idx
                    .and_then(|i| {
                        self.spell_icons
                            .get(i)
                            .and_then(|o| o.as_ref())
                            .map(|_| TexKey::SpellIcon(i))
                    })
                    .or_else(|| {
                        self.hud_icons[HUD_ICON_QUEST_SEAL]
                            .as_ref()
                            .map(|_| TexKey::HudIcon(HUD_ICON_QUEST_SEAL))
                    });
                let sock_sz = 22.0;
                let sock_x = tx + 4.0;
                let sock_y = ty + (tile_h - sock_sz) * 0.5;
                self.draw_icon_socket(
                    [sock_x, sock_y, sock_sz, sock_sz],
                    icon_tex,
                    1.5,
                    if card.active { [1.14, 1.08, 0.96, 1.0] } else { [1.0, 0.98, 0.96, 1.0] },
                    Some([card.accent[0], card.accent[1], card.accent[2], 0.85]),
                    sc,
                );

                // Clean two-line hierarchy: Spell Name (top) + Keybind (bottom)
                let text_x = sock_x + sock_sz + 6.0;
                let name_ty = self.text_vcenter_y(1, ty + 10.0);
                let key_ty = self.text_vcenter_y(3, ty + 21.5);
                let name_col =
                    if card.active { [1.0, 0.94, 0.76, 1.0] } else { [0.94, 0.90, 0.82, 0.98] };
                self.draw_overlay_text(1, text_x, name_ty, name_col, sc, &card.name);
                self.draw_overlay_text(
                    3,
                    text_x,
                    key_ty,
                    [0.92, 0.78, 0.46, 0.96],
                    sc,
                    &card.key_label,
                );

                tx += tile_w + gap_x;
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
        let hdr_cy = y + 12.5;
        let title_ty = self.text_vcenter_y(1, hdr_cy);
        self.draw_overlay_text(1, x + 12.0, title_ty, name_col, sc, &title);

        if self.target_frame.locked {
            let lx = x + w - 56.0;
            self.draw_ornate_button(
                lx,
                y + 5.0,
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
            let role_ty = self.text_vcenter_y(0, hdr_cy);
            self.draw_overlay_text(0, x + w - rw - 12.0, role_ty, role_col, sc, role_lbl);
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
