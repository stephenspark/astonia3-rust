//! World unit plates, medieval serif floating nameplates, and world labels.

use super::*;

impl WgpuRenderer {
    /// Returns `(show_name, show_banner, show_hp, show_mana, show_cast)`.
    /// Idle friendly town NPCs show clean dark-outlined medieval serif names without bar clutter;
    /// hostile foes, companions, damaged/shielded units, hovered, and Tab-locked units reveal full context.
    pub(in crate::renderer) fn unit_plate_visibility(
        p: &WorldUnitPlate,
    ) -> (bool, bool, bool, bool, bool) {
        let damaged = p.hp_pct > 0.01 && p.hp_pct < 0.99;
        let has_shield = p.shield_pct > 0.01;
        let casting = p.cast_pct > 0.01;
        let mana_low = p.mana_pct > 0.01 && p.mana_pct < 0.99;
        let active_focus = p.is_locked || p.is_hovered || p.highlight_all;
        let show_hp = p.hp_pct > 0.01
            && if p.is_self {
                damaged || has_shield || active_focus
            } else if p.is_friendly && !p.is_companion {
                damaged || has_shield || casting || active_focus
            } else {
                true
            };
        let show_mana = p.mana_pct > 0.01 && (mana_low || (active_focus && !p.is_self));
        let show_cast = casting;
        let show_banner = damaged || has_shield || casting || active_focus;
        let show_name =
            if p.is_self { damaged || has_shield || casting || p.highlight_all } else { true };
        (show_name, show_banner, show_hp || has_shield, show_mana, show_cast)
    }

    /// Assign each active speech bubble to at most ONE matching visible unit plate.
    /// When multiple enemies share the same name (e.g. several `"Skeleton"`s on screen),
    /// only the single best-matching unit (locked target > actively fighting/damaged >
    /// nearest to the player at screen center) displays the dialogue plaque.
    pub(in crate::renderer) fn assign_speech_bubbles(
        plates: &[WorldUnitPlate],
        bubbles: &[SpeechBubble],
        screen_cx: f32,
        screen_cy: f32,
    ) -> Vec<Option<usize>> {
        let mut claimed = vec![false; plates.len()];
        bubbles
            .iter()
            .map(|b| {
                let best = plates
                    .iter()
                    .enumerate()
                    .filter(|&(i, p)| {
                        !claimed[i] && p.name.eq_ignore_ascii_case(b.speaker.as_str())
                    })
                    .min_by(|&(_, a), &(_, c)| {
                        let rank = |p: &WorldUnitPlate| -> (u8, i64) {
                            let tier = if p.is_locked {
                                0
                            } else if p.hp_pct > 0.01 && p.hp_pct < 0.99 || p.cast_pct > 0.01 {
                                1
                            } else if p.is_companion {
                                2
                            } else {
                                3
                            };
                            let dx = p.lx - screen_cx;
                            let dy = p.ly - screen_cy;
                            (tier, ((dx * dx + dy * dy) * 100.0) as i64)
                        };
                        rank(a).cmp(&rank(c))
                    })
                    .map(|(i, _)| i);
                if let Some(i) = best {
                    claimed[i] = true;
                }
                best
            })
            .collect()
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
        let now_ms = crate::util::ticks_ms();
        self.speech_bubbles.retain(|b| now_ms.wrapping_sub(b.start_ms) < b.dur_ms);
        let active_bubbles = self.speech_bubbles.clone();
        let t = self.start_time.elapsed().as_secs_f32();
        let z = crate::render_cfg().zoom;
        let bar_w = (50.0 * (0.86 + 0.14 * z)).clamp(44.0, 60.0).round();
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

        // Assign each active speech bubble to AT MOST ONE matching unit on screen so that when
        // one Skeleton/Bandit/Wolf shouts an aggro bark, every other mob sharing that name does
        // not pop up the same dialogue bubble simultaneously.
        let screen_cx = self.log_w as f32 * 0.5;
        let screen_cy = self.log_h as f32 * 0.5;
        let bubble_owners =
            Self::assign_speech_bubbles(&plates, &active_bubbles, screen_cx, screen_cy);

        for idx in order {
            let p = &plates[idx];
            let (show_name, _show_banner, mut show_hp, mut show_mana, mut show_cast) =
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
            let show_crest = p.level > 0 && show_hp && !p.is_self;
            let crest_w = if show_crest {
                if p.level >= 100 {
                    19.0
                } else if p.level >= 10 {
                    15.0
                } else {
                    12.0
                }
            } else {
                0.0
            };
            let name_w = if show_name { self.measure_ttf_text(1, name_txt) } else { 0.0 };
            let pk_w = if show_name && !p.pk_sign.is_empty() {
                self.measure_ttf_text(3, &p.pk_sign) + 3.0
            } else {
                0.0
            };
            let title_w = if show_name {
                (name_w + pk_w + if p.is_locked { 18.0 } else { 8.0 }).clamp(36.0, 186.0)
            } else {
                0.0
            };
            let title_h = if show_name { 14.0 } else { 0.0 };
            let bar_total_w =
                if show_hp || show_mana || show_cast { bar_w + crest_w + 4.0 } else { 0.0 };

            let mut stack_h = 0.0f32;
            if show_cast {
                stack_h += 4.5;
            }
            if show_mana {
                stack_h += 3.5;
            }
            if show_hp {
                stack_h += 8.0;
            }
            if show_name {
                if stack_h > 0.0 {
                    stack_h += 2.0;
                } else {
                    stack_h += 2.0; // subtle filigree underline clearance
                }
                stack_h += title_h;
            }
            let total_w = title_w.max(bar_total_w);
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
            let plate_top_y = base_y - stack_h;
            placed.push([px, plate_top_y, total_w, stack_h]);

            let center_x = (px + total_w * 0.5).floor();
            let bar_group_x = (center_x - (bar_w + crest_w) * 0.5).floor();
            let bx = bar_group_x + crest_w;
            let mut cy = base_y;

            // Gilded downward chevron caret for Tab-locked target
            if p.is_locked {
                let pulse = 0.80 + 0.20 * (t * 5.0).sin();
                let gcol = [1.0, 0.84 * pulse + 0.12, 0.34, 0.98];
                self.draw_hud_fill(
                    center_x - 4.0,
                    cy + 1.0,
                    8.0,
                    1.5,
                    [0.02, 0.015, 0.01, 0.85],
                    sc,
                );
                self.draw_hud_fill(center_x - 3.5, cy + 1.0, 7.0, 1.2, gcol, sc);
                self.draw_hud_fill(center_x - 2.0, cy + 2.2, 4.0, 1.2, gcol, sc);
                self.draw_hud_fill(center_x - 0.75, cy + 3.4, 1.5, 1.2, gcol, sc);
            }

            // 1. World Cast bar (bottom-most, only while unit is casting)
            if show_cast {
                cy -= 3.5;
                self.draw_hud_fill(
                    bx - 1.0,
                    cy - 1.0,
                    bar_w + 2.0,
                    5.0,
                    [0.03, 0.024, 0.020, 0.94],
                    sc,
                );
                self.draw_hud_fill(bx, cy, bar_w, 3.0, [0.09, 0.06, 0.03, 0.92], sc);
                let fw = (bar_w * p.cast_pct.clamp(0.0, 1.0)).max(1.5);
                self.draw_hud_fill(bx, cy, fw, 3.0, [0.94, 0.56, 0.14, 0.98], sc);
                self.draw_hud_fill(bx, cy, fw, 1.0, [1.0, 0.86, 0.46, 0.80], sc);
                self.draw_hud_fill(
                    (bx + fw - 2.0).max(bx),
                    cy,
                    2.0,
                    3.0,
                    [1.0, 0.96, 0.72, 1.0],
                    sc,
                );
                cy -= 1.0;
            }
            // 2. Sapphire Mana bar
            if show_mana {
                cy -= 2.5;
                self.draw_hud_fill(
                    bx - 1.0,
                    cy - 1.0,
                    bar_w + 2.0,
                    4.5,
                    [0.03, 0.028, 0.036, 0.92],
                    sc,
                );
                self.draw_hud_fill(bx, cy, bar_w, 2.5, [0.035, 0.055, 0.11, 0.92], sc);
                let fw = (bar_w * p.mana_pct.clamp(0.0, 1.0)).max(1.0);
                self.draw_hud_fill(bx, cy, fw, 2.5, [0.18, 0.52, 0.94, 0.96], sc);
                self.draw_hud_fill(bx, cy, fw, 0.8, [0.58, 0.84, 1.0, 0.55], sc);
                cy -= 3.5;
            }
            // 3. Forged Hammered-Iron & Tarnished-Bronze HP Bar + Integrated Left Level Crest
            if show_hp {
                cy -= 6.0;
                let bar_h = 5.0f32;
                let rim_col = if p.is_locked {
                    [0.94, 0.76, 0.34, 0.96]
                } else if p.shield_pct > 0.01 {
                    [0.52, 0.76, 0.98, 0.96]
                } else if !p.is_friendly && !p.is_self {
                    [0.54, 0.34, 0.24, 0.90]
                } else {
                    [0.54, 0.45, 0.30, 0.88]
                };

                // Grounding shadow & recessed obsidian trough
                self.draw_hud_fill(
                    bar_group_x - 1.0,
                    cy + 1.0,
                    bar_w + crest_w + 3.0,
                    bar_h + 2.5,
                    [0.0, 0.0, 0.0, 0.50],
                    sc,
                );
                self.draw_hud_fill(bx, cy, bar_w, bar_h, [0.055, 0.032, 0.030, 0.95], sc);

                if p.hp_pct > 0.01 {
                    let hp_col = if !p.is_friendly && !p.is_self {
                        [0.80, 0.16, 0.18, 0.98]
                    } else if p.hp_pct > 0.55 {
                        [0.24, 0.72, 0.34, 0.98]
                    } else if p.hp_pct > 0.25 {
                        [0.90, 0.64, 0.16, 0.98]
                    } else {
                        let pulse =
                            if p.hp_pct < 0.20 { 0.80 + 0.20 * (t * 6.0).sin() } else { 1.0 };
                        [0.90 * pulse, 0.20, 0.18, 0.98]
                    };
                    let fw = (bar_w * p.hp_pct.clamp(0.0, 1.0)).max(1.5);
                    let deep = [hp_col[0] * 0.55, hp_col[1] * 0.55, hp_col[2] * 0.55, 0.98];
                    self.draw_hud_fill(bx, cy, fw, bar_h, deep, sc);
                    self.draw_hud_fill(bx, cy, fw, bar_h * 0.66, hp_col, sc);
                    self.draw_hud_fill(bx, cy, fw, 1.0, [1.0, 0.96, 0.90, 0.28], sc);
                    for q in [0.25f32, 0.50, 0.75] {
                        let tx = (bx + bar_w * q).floor();
                        self.draw_hud_fill(
                            tx,
                            cy + 1.0,
                            1.0,
                            bar_h - 1.0,
                            [0.0, 0.0, 0.0, 0.22],
                            sc,
                        );
                    }
                }
                if p.shield_pct > 0.01 {
                    let sw = (bar_w * p.shield_pct.clamp(0.0, 1.0)).max(2.0);
                    self.draw_hud_fill(bx, cy, sw, 2.0, [0.64, 0.84, 1.0, 0.95], sc);
                    self.draw_hud_fill(bx, cy, sw, 0.9, [0.94, 0.98, 1.0, 1.0], sc);
                }
                if self.ui_bar_frame.is_some() {
                    let ftint = if p.is_locked {
                        [1.22, 1.08, 0.78, 1.0]
                    } else if p.shield_pct > 0.01 {
                        [0.86, 1.02, 1.20, 0.98]
                    } else {
                        [1.0, 0.96, 0.90, 0.98]
                    };
                    self.draw_bar_frame_three_slice(
                        bx - 3.0,
                        cy - 2.0,
                        bar_w + 6.0,
                        bar_h + 4.0,
                        ftint,
                        sc,
                    );
                } else {
                    self.draw_hud_fill(bx - 1.0, cy - 1.0, bar_w + 2.0, 1.0, rim_col, sc);
                    self.draw_hud_fill(bx - 1.0, cy + bar_h, bar_w + 2.0, 1.0, rim_col, sc);
                }

                // Integrated forged dark-iron & bronze Level Crest docked left of the HP bar
                if show_crest {
                    let cr_x = bar_group_x - 1.0;
                    let cr_y = cy - 3.0;
                    let cr_w = crest_w + 1.0;
                    let cr_h = 11.0;
                    self.draw_icon_socket(
                        [cr_x, cr_y, cr_w, cr_h],
                        None,
                        0.0,
                        [1.0, 1.0, 1.0, 1.0],
                        Some(rim_col),
                        sc,
                    );
                    let lv_num = format!("{}", p.level);
                    let lv_col = if p.is_locked {
                        [1.0, 0.92, 0.60, 1.0]
                    } else if !p.is_friendly {
                        [0.98, 0.80, 0.52, 1.0]
                    } else {
                        [0.92, 0.82, 0.56, 0.98]
                    };
                    self.draw_overlay_text_centered(
                        3,
                        cr_x + cr_w * 0.5 + 0.5,
                        cr_y + 1.2,
                        lv_col,
                        sc,
                        &lv_num,
                    );
                }
                cy -= 2.5;
            }

            // 4. Floating Medieval Serif Name (dark-ink outlined, zero clunky opaque rectangles!)
            if show_name {
                let ny = cy - title_h;
                let (name_col, accent) = if p.is_locked {
                    let pulse = 0.82 + 0.18 * (t * 4.8).sin();
                    ([1.0, 0.93, 0.70, 1.0], [0.98, 0.80 * pulse, 0.30, 0.96])
                } else if p.is_self {
                    ([0.96, 0.93, 0.85, 1.0], [0.78, 0.64, 0.36, 0.84])
                } else if p.is_companion {
                    ([0.84, 0.94, 0.99, 1.0], [0.46, 0.78, 0.92, 0.88])
                } else if !p.is_friendly {
                    ([0.98, 0.82, 0.78, 1.0], [0.84, 0.30, 0.26, 0.88])
                } else if p.is_hovered {
                    ([0.98, 0.95, 0.86, 1.0], [0.78, 0.68, 0.44, 0.85])
                } else {
                    ([0.91, 0.89, 0.83, 0.96], [0.64, 0.55, 0.38, 0.58])
                };

                if p.is_locked {
                    // Tapered smoked-obsidian filigree banner exclusively for the locked target
                    let bw = title_w;
                    let nx = center_x - bw * 0.5;
                    self.draw_hud_fill(
                        nx + 4.0,
                        ny,
                        bw - 8.0,
                        title_h,
                        [0.025, 0.020, 0.018, 0.76],
                        sc,
                    );
                    self.draw_hud_fill(
                        nx + 1.0,
                        ny + 2.0,
                        3.0,
                        title_h - 4.0,
                        [0.025, 0.020, 0.018, 0.50],
                        sc,
                    );
                    self.draw_hud_fill(
                        nx + bw - 4.0,
                        ny + 2.0,
                        3.0,
                        title_h - 4.0,
                        [0.025, 0.020, 0.018, 0.50],
                        sc,
                    );
                    self.draw_hud_fill(nx + 6.0, ny, bw - 12.0, 1.0, accent, sc);
                    self.draw_hud_fill(nx + 6.0, ny + title_h - 1.0, bw - 12.0, 1.0, accent, sc);
                    // Small antique-gold diamond flourishes flanking the locked name
                    self.draw_hud_fill(nx + 3.0, ny + title_h * 0.5 - 1.5, 3.0, 3.0, accent, sc);
                    self.draw_hud_fill(
                        nx + bw - 6.0,
                        ny + title_h * 0.5 - 1.5,
                        3.0,
                        3.0,
                        accent,
                        sc,
                    );
                } else if !show_hp {
                    // Whisper-thin antique-bronze filigree rule under idle friendly town NPCs
                    let fw = (name_w * 0.55).clamp(14.0, 36.0);
                    let fx = (center_x - fw * 0.5).floor();
                    self.draw_hud_fill(fx, ny + title_h - 1.0, fw, 1.0, accent, sc);
                    self.draw_hud_fill(
                        center_x - 1.0,
                        ny + title_h - 1.5,
                        2.0,
                        2.0,
                        [0.84, 0.72, 0.44, 0.78],
                        sc,
                    );
                }

                let text_total_w = name_w + pk_w;
                let tx = (center_x - text_total_w * 0.5).floor();
                self.draw_outlined_text(1, tx, ny + 1.5, name_col, sc, name_txt);
                if !p.pk_sign.is_empty() {
                    let pk_col = if p.pk_sign.contains('*') {
                        [0.98, 0.34, 0.32, 1.0]
                    } else {
                        [0.96, 0.82, 0.38, 1.0]
                    };
                    self.draw_outlined_text(3, tx + name_w + 3.0, ny + 2.5, pk_col, sc, &p.pk_sign);
                }
            }

            // 5. Overhead Medieval Dialogue Plaque (companions & NPCs speaking in world)
            if let Some(bubble) = bubble_owners
                .iter()
                .enumerate()
                .find_map(|(bi, &owner)| (owner == Some(idx)).then_some(&active_bubbles[bi]))
            {
                let elapsed = now_ms.wrapping_sub(bubble.start_ms) as f32;
                let dur = bubble.dur_ms.max(1) as f32;
                let fade_in = (elapsed / 180.0).clamp(0.0, 1.0);
                let fade_out = ((dur - elapsed) / 650.0).clamp(0.0, 1.0);
                let alpha = (fade_in * fade_out).clamp(0.0, 1.0);
                if alpha > 0.03 {
                    let max_line_w = 156.0f32;
                    let mut lines = self.wrap_ttf_lines(0, &bubble.text, max_line_w);
                    if lines.len() > 3 {
                        lines.truncate(3);
                        if let Some(last) = lines.last_mut() {
                            if last.len() > 3 {
                                last.truncate(last.len().saturating_sub(2));
                            }
                            last.push_str("..");
                        }
                    }
                    let text_w =
                        lines.iter().map(|l| self.measure_ttf_text(0, l)).fold(0.0f32, f32::max);
                    let bw = (text_w + 18.0).clamp(56.0, max_line_w + 18.0).floor();
                    let line_h = 12.5f32;
                    let bh = (lines.len().max(1) as f32 * line_h + 10.0).floor();
                    let bx = (center_x - bw * 0.5)
                        .clamp(6.0, (self.log_w as f32 - bw - 6.0).max(6.0))
                        .floor();
                    let mut by = (plate_top_y - bh - 7.0)
                        .clamp(42.0, (self.log_h as f32 - bh - 12.0).max(42.0))
                        .floor();
                    for _ in 0..4 {
                        let hit = placed.iter().any(|r| {
                            bx < r[0] + r[2] + 3.0
                                && bx + bw + 3.0 > r[0]
                                && by < r[1] + r[3] + 3.0
                                && by + bh + 3.0 > r[1]
                        });
                        if !hit {
                            break;
                        }
                        by = (by - (bh + 4.0)).max(42.0);
                    }
                    placed.push([bx, by, bw, bh + 4.0]);

                    let border_col = if p.is_companion {
                        [0.64, 0.80, 0.90, 0.88 * alpha]
                    } else if !p.is_friendly {
                        [0.86, 0.36, 0.30, 0.88 * alpha]
                    } else {
                        [0.74, 0.60, 0.34, 0.86 * alpha]
                    };
                    let text_col = if p.is_companion {
                        [0.95, 0.92, 0.82, alpha]
                    } else {
                        [0.92, 0.89, 0.80, alpha]
                    };

                    // Smoked-obsidian parchment dialogue plaque + subtle bronze/cerulean bezel
                    self.draw_ornate_frame(
                        [bx, by, bw, bh],
                        [0.042, 0.035, 0.029, 0.92 * alpha],
                        border_col,
                        sc,
                    );
                    // Crisp downward speech pointer anchored toward speaker's head
                    let tail_x = center_x.clamp(bx + 10.0, bx + bw - 10.0).floor();
                    self.draw_hud_fill(
                        tail_x - 3.0,
                        by + bh - 1.0,
                        6.0,
                        2.0,
                        [0.042, 0.035, 0.029, 0.92 * alpha],
                        sc,
                    );
                    self.draw_hud_fill(tail_x - 2.5, by + bh, 5.0, 1.5, border_col, sc);
                    self.draw_hud_fill(tail_x - 1.5, by + bh + 1.5, 3.0, 1.5, border_col, sc);
                    self.draw_hud_fill(tail_x - 0.5, by + bh + 3.0, 1.0, 1.2, border_col, sc);

                    for (li, line) in lines.iter().enumerate() {
                        let ly = by + 5.0 + li as f32 * line_h;
                        self.draw_overlay_text_centered(0, bx + bw * 0.5, ly, text_col, sc, line);
                    }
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
                1 => {
                    ([0.045, 0.036, 0.022, 0.90], [0.88, 0.70, 0.30, 0.90], [0.98, 0.88, 0.56, 1.0])
                } // Loot
                2 => {
                    ([0.055, 0.024, 0.024, 0.88], [0.84, 0.30, 0.26, 0.88], [0.98, 0.80, 0.76, 1.0])
                } // Enemy
                3 => {
                    ([0.028, 0.036, 0.042, 0.88], [0.48, 0.76, 0.88, 0.82], [0.90, 0.95, 0.98, 1.0])
                } // NPC
                4 => {
                    ([0.026, 0.042, 0.030, 0.88], [0.42, 0.78, 0.50, 0.82], [0.86, 0.96, 0.88, 1.0])
                } // Use
                _ => {
                    let pulse = 0.80 + 0.20 * (t * 4.8).sin();
                    (
                        [0.06, 0.045, 0.022, 0.92],
                        [0.98, 0.80 * pulse, 0.30, 0.96],
                        [1.0, 0.94, 0.72, 1.0],
                    )
                }
            };
            let bob = if lbl.kind == 5 { (t * 4.6).sin() * 1.8 } else { 0.0 };
            // Split optional "  Lv.X" suffix so the level renders in antique gold
            let (base_name, lv_part) = if let Some(pos) = lbl.text.find("  Lv.") {
                (&lbl.text[..pos], Some(&lbl.text[pos + 2..]))
            } else {
                (lbl.text.as_str(), None)
            };
            let font_idx = if lbl.kind == 5 { 1 } else { 0 };
            let base_w = self.measure_ttf_text(font_idx, base_name);
            let lv_w = lv_part.map(|s| self.measure_ttf_text(3, s) + 6.0).unwrap_or(0.0);
            let w = (base_w + lv_w + 16.0).clamp(36.0, 204.0);
            let h = 16.0;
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
            // Medieval wrought-iron & tarnished-bronze plaque (`ui_button_iron.png` 3-slice)
            self.draw_hud_fill(x + 1.0, y + 2.0, w, h, [0.0, 0.0, 0.0, 0.46], sc);
            if self.ui_button_iron.is_some() {
                self.draw_horiz_three_slice(
                    TexKey::UiButtonIron,
                    x,
                    y,
                    w,
                    h,
                    32.0 / 384.0,
                    32.0 / 138.0,
                    [0.82, 0.80, 0.78, 0.95],
                    sc,
                );
            } else {
                self.draw_ui_box(
                    [x, y, w, h],
                    bg,
                    [accent[0] * 0.72, accent[1] * 0.72, accent[2] * 0.72, 0.78],
                    sc,
                );
            }
            self.draw_hud_fill(x + 3.0, y + h - 1.5, w - 6.0, 1.2, accent, sc);
            if lbl.kind == 5 {
                self.draw_hud_fill(x + 3.0, y + 0.5, w - 6.0, 1.2, accent, sc);
            }
            let lbl_cy = y + h * 0.5 - 0.5;
            let name_ty = self.text_vcenter_y(font_idx, lbl_cy);
            self.draw_overlay_text(font_idx, x + 8.0, name_ty, name_col, sc, base_name);
            if let Some(lv) = lv_part {
                let lv_ty = self.text_vcenter_y(3, lbl_cy);
                self.draw_overlay_text(
                    3,
                    x + 8.0 + base_w + 5.0,
                    lv_ty,
                    [0.88, 0.74, 0.44, 0.96],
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
