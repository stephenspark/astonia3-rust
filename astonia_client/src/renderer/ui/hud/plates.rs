//! World unit plates, nameplates, and target frame rendering.

use super::*;

impl WgpuRenderer {
    pub(in crate::renderer) fn unit_plate_visibility(
        p: &WorldUnitPlate,
    ) -> (bool, bool, bool, bool, bool) {
        let damaged = p.hp_pct > 0.01 && p.hp_pct < 0.99;
        let has_shield = p.shield_pct > 0.01;
        let casting = p.cast_pct > 0.01;
        let mana_low = p.mana_pct > 0.01 && p.mana_pct < 0.99;
        let active_focus = p.is_locked || p.is_hovered || p.highlight_all;
        let show_hp = p.hp_pct > 0.01 && (!p.is_self || damaged || has_shield || active_focus);
        let show_mana = p.mana_pct > 0.01 && (mana_low || (active_focus && !p.is_self));
        let show_cast = casting;
        let show_pill_bg = damaged || has_shield || casting || active_focus;
        let show_name =
            if p.is_self { damaged || has_shield || casting || p.highlight_all } else { true };
        (show_name, show_pill_bg, show_hp || has_shield, show_mana, show_cast)
    }

    pub(in crate::renderer) unsafe fn render_world_unit_plates(
        &mut self,
        sc: [u32; 4],
    ) -> Vec<[f32; 4]> {
        let mut placed: Vec<[f32; 4]> =
            Vec::with_capacity(self.world_unit_plates.len() + self.world_labels.len());
        if self.world_unit_plates.is_empty() {
            return placed;
        }
        let plates = std::mem::take(&mut self.world_unit_plates);
        let t = self.start_time.elapsed().as_secs_f32();
        let z = crate::render_cfg().zoom;
        let bar_w = (46.0 * (0.85 + 0.15 * z)).clamp(38.0, 56.0).round();
        let show_bars_cfg = self.tuning.native_unit_bars;

        // Priority: TargetLock (0) > Self (1) > Hostile (2) > Companion (3) > Hovered (4) > NPC (5),
        // with stable name tie-breaking so nearby overlapping units never swap stack order mid-walk.
        let mut order: Vec<usize> = (0..plates.len()).collect();
        order.sort_by(|&a, &b| {
            let prio = |p: &WorldUnitPlate| {
                if p.is_locked {
                    0u8
                } else if p.is_self {
                    1
                } else if !p.is_friendly {
                    2
                } else if p.is_companion {
                    3
                } else if p.is_hovered {
                    4
                } else {
                    5
                }
            };
            prio(&plates[a])
                .cmp(&prio(&plates[b]))
                .then_with(|| plates[a].name.cmp(&plates[b].name))
        });

        for idx in order {
            let p = &plates[idx];
            let (show_name, show_pill_bg, mut show_hp, mut show_mana, mut show_cast) =
                Self::unit_plate_visibility(p);
            if !show_bars_cfg {
                show_hp = false;
                show_mana = false;
                show_cast = false;
            }
            if !show_name && !show_hp && !show_mana && !show_cast {
                continue;
            }

            let name_txt = p.name.as_str();
            let lv_txt = if p.level > 0 { format!("Lv.{}", p.level) } else { String::new() };
            let name_w = if show_name { self.measure_ttf_text(1, name_txt) } else { 0.0 };
            let pk_w = if show_name && !p.pk_sign.is_empty() {
                self.measure_ttf_text(3, &p.pk_sign) + 3.0
            } else {
                0.0
            };
            let lv_w = if show_name && !lv_txt.is_empty() {
                self.measure_ttf_text(3, &lv_txt) + 5.0
            } else {
                0.0
            };
            let pill_w =
                if show_name { (name_w + pk_w + lv_w + 12.0).clamp(40.0, 176.0) } else { 0.0 };
            let pill_h = if show_name { 14.0 } else { 0.0 };

            let mut stack_h = 0.0f32;
            if show_cast {
                stack_h += 4.0;
            }
            if show_mana {
                stack_h += 3.5;
            }
            if show_hp {
                stack_h += 6.0;
            }
            if show_name {
                if stack_h > 0.0 {
                    stack_h += 2.0;
                }
                stack_h += pill_h;
            }
            let total_w =
                pill_w.max(if show_hp || show_mana || show_cast { bar_w + 2.0 } else { 0.0 });
            let px =
                (p.lx - total_w * 0.5).clamp(4.0, (self.log_w as f32 - total_w - 4.0).max(4.0));
            let mut base_y =
                (p.ly - 4.0).clamp(stack_h + 4.0, (self.log_h as f32 - 4.0).max(stack_h + 4.0));

            for _ in 0..4 {
                let top_y = base_y - stack_h;
                let hit = placed.iter().any(|r| {
                    px < r[0] + r[2] + 3.0
                        && px + total_w + 3.0 > r[0]
                        && top_y < r[1] + r[3] + 2.0
                        && base_y + 2.0 > r[1]
                });
                if !hit {
                    break;
                }
                base_y = (base_y - (stack_h + 3.0)).max(stack_h + 4.0);
            }
            placed.push([px, base_y - stack_h, total_w, stack_h]);

            let center_x = px + total_w * 0.5;
            let bx = center_x - bar_w * 0.5;
            let mut cy = base_y;

            // Optional caret for Tab-locked target
            if p.is_locked {
                self.draw_hud_fill(
                    center_x - 3.0,
                    cy + 1.0,
                    6.0,
                    1.5,
                    [0.98, 0.80, 0.30, 0.96],
                    sc,
                );
                self.draw_hud_fill(
                    center_x - 1.5,
                    cy + 2.5,
                    3.0,
                    1.5,
                    [0.98, 0.80, 0.30, 0.96],
                    sc,
                );
            }

            // 1. Cast bar (bottom-most, only while casting)
            if show_cast {
                cy -= 3.0;
                self.draw_hud_fill(
                    bx - 1.0,
                    cy - 1.0,
                    bar_w + 2.0,
                    5.0,
                    [0.03, 0.026, 0.028, 0.90],
                    sc,
                );
                self.draw_hud_fill(bx, cy, bar_w, 3.0, [0.08, 0.06, 0.04, 0.90], sc);
                let fw = (bar_w * p.cast_pct.clamp(0.0, 1.0)).max(1.0);
                self.draw_hud_fill(bx, cy, fw, 3.0, [0.96, 0.58, 0.16, 0.96], sc);
                self.draw_hud_fill(
                    (bx + fw - 2.0).max(bx),
                    cy,
                    2.0,
                    3.0,
                    [1.0, 0.90, 0.56, 1.0],
                    sc,
                );
                cy -= 1.0;
            }
            // 2. Mana bar (sapphire)
            if show_mana {
                cy -= 2.5;
                self.draw_hud_fill(
                    bx - 1.0,
                    cy - 1.0,
                    bar_w + 2.0,
                    4.5,
                    [0.03, 0.026, 0.032, 0.90],
                    sc,
                );
                self.draw_hud_fill(bx, cy, bar_w, 2.5, [0.04, 0.06, 0.12, 0.88], sc);
                let fw = (bar_w * p.mana_pct.clamp(0.0, 1.0)).max(1.0);
                self.draw_hud_fill(bx, cy, fw, 2.5, [0.20, 0.54, 0.96, 0.96], sc);
                cy -= 1.0;
            }
            // 3. HP bar + integrated crystalline ice-violet Shield overlay (distinct from amber HP!)
            if show_hp {
                cy -= 5.0;
                let border_col = if p.shield_pct > 0.01 {
                    [0.52, 0.72, 0.96, 0.96]
                } else {
                    [0.03, 0.026, 0.028, 0.92]
                };
                self.draw_hud_fill(bx - 1.0, cy, bar_w + 2.0, 7.0, [0.0, 0.0, 0.0, 0.42], sc);
                self.draw_hud_fill(bx - 1.0, cy - 1.0, bar_w + 2.0, 7.0, border_col, sc);
                self.draw_hud_fill(bx, cy, bar_w, 5.0, [0.06, 0.04, 0.04, 0.92], sc);
                if p.hp_pct > 0.01 {
                    let hp_col = if !p.is_friendly && !p.is_self {
                        [0.86, 0.20, 0.22, 0.96]
                    } else if p.hp_pct > 0.55 {
                        [0.24, 0.78, 0.36, 0.96]
                    } else if p.hp_pct > 0.25 {
                        [0.94, 0.70, 0.18, 0.96]
                    } else {
                        let pulse =
                            if p.hp_pct < 0.20 { 0.80 + 0.20 * (t * 6.0).sin() } else { 1.0 };
                        [0.92 * pulse, 0.22, 0.20, 0.98]
                    };
                    let fw = (bar_w * p.hp_pct.clamp(0.0, 1.0)).max(1.0);
                    self.draw_hud_fill(bx, cy, fw, 5.0, hp_col, sc);
                    self.draw_hud_fill(bx, cy, fw, 1.0, [1.0, 1.0, 1.0, 0.20], sc);
                    self.draw_hud_fill(bx, cy + 4.0, fw, 1.0, [0.0, 0.0, 0.0, 0.28], sc);
                }
                if p.shield_pct > 0.01 {
                    let sw = (bar_w * p.shield_pct.clamp(0.0, 1.0)).max(2.0);
                    self.draw_hud_fill(bx, cy, sw, 2.0, [0.68, 0.86, 1.0, 0.94], sc);
                    self.draw_hud_fill(bx, cy, sw, 1.0, [0.92, 0.97, 1.0, 1.0], sc);
                }
                cy -= 2.0;
            }
            // 4. Name plate (TrueType + Arabic Lv.X + optional PK tag)
            if show_name {
                let ny = cy - pill_h;
                let nx = center_x - pill_w * 0.5;
                let (name_col, accent) = if p.is_locked {
                    let pulse = 0.78 + 0.22 * (t * 4.8).sin();
                    ([1.0, 0.94, 0.72, 1.0], [0.98, 0.80 * pulse, 0.30, 0.96])
                } else if p.is_self {
                    ([0.96, 0.93, 0.86, 1.0], [0.76, 0.62, 0.34, 0.78])
                } else if p.is_companion {
                    ([0.86, 0.95, 1.0, 1.0], [0.42, 0.78, 0.92, 0.84])
                } else if !p.is_friendly {
                    ([0.98, 0.80, 0.78, 1.0], [0.88, 0.30, 0.28, 0.86])
                } else {
                    ([0.88, 0.94, 0.98, 0.96], [0.42, 0.76, 0.90, 0.72])
                };
                if show_pill_bg {
                    let bg_a = if p.is_locked { 0.88 } else { 0.76 };
                    self.draw_hud_fill(nx, ny + 1.0, pill_w, pill_h, [0.0, 0.0, 0.0, 0.36], sc);
                    self.draw_hud_fill(nx, ny, pill_w, pill_h, [0.028, 0.026, 0.030, bg_a], sc);
                    self.draw_hud_fill(nx + 2.0, ny + pill_h - 1.0, pill_w - 4.0, 1.0, accent, sc);
                    if p.is_locked {
                        self.draw_hud_fill(nx + 2.0, ny, pill_w - 4.0, 1.0, accent, sc);
                    }
                }
                let tx = nx + 6.0;
                self.draw_overlay_text(1, tx, ny + 2.0, name_col, sc, name_txt);
                if !p.pk_sign.is_empty() {
                    let pk_col = if p.pk_sign.contains('*') {
                        [0.98, 0.34, 0.32, 1.0]
                    } else {
                        [0.96, 0.82, 0.38, 1.0]
                    };
                    self.draw_overlay_text(3, tx + name_w + 3.0, ny + 3.0, pk_col, sc, &p.pk_sign);
                }
                if !lv_txt.is_empty() && (show_pill_bg || p.is_companion || !p.is_friendly) {
                    self.draw_overlay_text(
                        3,
                        tx + name_w + pk_w + 5.0,
                        ny + 3.0,
                        [0.86, 0.73, 0.44, 0.96],
                        sc,
                        &lv_txt,
                    );
                }
            }
        }
        placed
    }

    pub(in crate::renderer) unsafe fn render_world_labels(
        &mut self,
        sc: [u32; 4],
        placed: &mut Vec<[f32; 4]>,
    ) {
        if self.world_labels.is_empty() {
            return;
        }
        let t = self.start_time.elapsed().as_secs_f32();
        let labels = std::mem::take(&mut self.world_labels);
        let mut order: Vec<usize> = (0..labels.len()).collect();
        order.sort_by_key(|&i| if labels[i].kind == 5 { 0 } else { 1 });

        for idx in order {
            let lbl = &labels[idx];
            let (bg, accent, name_col) = match lbl.kind {
                1 => ([0.04, 0.035, 0.02, 0.80], [0.92, 0.74, 0.28, 0.85], [0.98, 0.88, 0.56, 1.0]), // Loot
                2 => {
                    ([0.05, 0.022, 0.026, 0.78], [0.88, 0.30, 0.28, 0.82], [0.98, 0.78, 0.76, 1.0])
                } // Enemy
                3 => {
                    ([0.024, 0.036, 0.046, 0.78], [0.42, 0.78, 0.92, 0.78], [0.88, 0.95, 0.98, 1.0])
                } // NPC
                4 => {
                    ([0.024, 0.042, 0.032, 0.78], [0.36, 0.82, 0.54, 0.78], [0.84, 0.96, 0.88, 1.0])
                } // Use
                _ => {
                    let pulse = 0.78 + 0.22 * (t * 4.8).sin();
                    (
                        [0.06, 0.045, 0.02, 0.88],
                        [0.98, 0.80 * pulse, 0.30, 0.96],
                        [1.0, 0.94, 0.72, 1.0],
                    )
                }
            };
            let bob = if lbl.kind == 5 { (t * 4.6).sin() * 1.8 } else { 0.0 };
            // Split optional "  Lv.X" suffix so the level renders in subtle antique gold
            let (base_name, lv_part) = if let Some(pos) = lbl.text.find("  Lv.") {
                (&lbl.text[..pos], Some(&lbl.text[pos + 2..]))
            } else {
                (lbl.text.as_str(), None)
            };
            let base_w = self.measure_ttf_text(0, base_name);
            let lv_w = lv_part.map(|s| self.measure_ttf_text(0, s) + 6.0).unwrap_or(0.0);
            let w = (base_w + lv_w + 14.0).clamp(32.0, 196.0);
            let h = 15.0;
            let x = (lbl.lx - w * 0.5).clamp(4.0, (self.log_w as f32 - w - 4.0).max(4.0));
            let mut y = (lbl.ly - h + bob).clamp(4.0, (self.log_h as f32 - h - 4.0).max(4.0));
            for _ in 0..5 {
                let hit = placed.iter().any(|r| {
                    x < r[0] + r[2] + 3.0
                        && x + w + 3.0 > r[0]
                        && y < r[1] + r[3] + 2.0
                        && y + h + 2.0 > r[1]
                });
                if !hit {
                    break;
                }
                y = (y - (h + 3.0)).max(4.0);
            }
            placed.push([x, y, w, h]);
            // Minimalist borderless obsidian nameplate with a single crisp bottom accent hairline
            self.draw_hud_fill(x, y + 1.0, w, h, [0.0, 0.0, 0.0, 0.36], sc);
            self.draw_hud_fill(x, y, w, h, bg, sc);
            self.draw_hud_fill(x + 2.0, y + h - 1.0, w - 4.0, 1.0, accent, sc);
            if lbl.kind == 5 {
                self.draw_hud_fill(x + 2.0, y, w - 4.0, 1.0, accent, sc);
            }
            self.draw_overlay_text(0, x + 7.0, y + 3.0, name_col, sc, base_name);
            if let Some(lv) = lv_part {
                self.draw_overlay_text(
                    0,
                    x + 7.0 + base_w + 6.0,
                    y + 3.0,
                    [0.84, 0.72, 0.44, 0.92],
                    sc,
                    lv,
                );
            }
            if lbl.kind == 5 {
                let cx = lbl.lx;
                let cy = y + h + 2.0;
                self.draw_hud_fill(cx - 3.0, cy, 6.0, 1.5, accent, sc);
                self.draw_hud_fill(cx - 1.5, cy + 1.5, 3.0, 1.5, accent, sc);
            }
        }
    }
}
