//! Modern HUD, world nameplates, hotkey ribbon, target frame, chat chronicle, and radar minimap.

use crate::renderer::*;

impl WgpuRenderer {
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
        if lx < -60.0
            || lx > self.log_w as f32 + 60.0
            || ly < -20.0
            || ly > self.log_h as f32 + 20.0
        {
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

    /// Layout rects for Modern HUD widgets in logical (0..log_w, 0..log_h) coordinates.
    /// Returns (top_strip, chat_box, action_bar, target_frame)
    pub(super) fn nav_strip_rect(&self) -> [f32; 4] {
        let w = 188.0f32;
        let h = 28.0f32;
        [self.log_w as f32 - w - 14.0, self.log_h as f32 - h - 14.0, w, h]
    }

    pub(super) fn modern_hud_rects(&self) -> ([f32; 4], [f32; 4], [f32; 4], [f32; 4]) {
        let lw = self.log_w as f32;
        let lh = self.log_h as f32;

        let tf_w = 264.0f32;
        let tf_h = 44.0f32;
        let target_frame = [((lw - tf_w) * 0.5).floor(), 10.0, tf_w, tf_h];

        // Keep top-left strip generous for longer rank/gold labels without overlapping Target Frame.
        let top_w = (target_frame[0] - 24.0).clamp(320.0, 408.0);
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

    pub(super) unsafe fn render_minimap(&mut self, sc: [u32; 4]) {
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
            wgpu::Extent3d { width: RT_GRID_W, height: RT_GRID_H, depth_or_array_layers: 1 },
        );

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
                "Ctrl+M to hide",
            );
        }
    }

    pub(super) fn unit_plate_visibility(p: &WorldUnitPlate) -> (bool, bool, bool, bool, bool) {
        let damaged = p.hp_pct > 0.01 && p.hp_pct < 0.99;
        let has_shield = p.shield_pct > 0.01;
        let casting = p.cast_pct > 0.01;
        let mana_low = p.mana_pct > 0.01 && p.mana_pct < 0.99;
        let active_focus = p.is_locked || p.is_hovered || p.highlight_all;
        let show_hp = p.hp_pct > 0.01
            && (damaged
                || has_shield
                || active_focus
                || (!p.is_friendly && !p.is_self && p.is_locked));
        let show_mana = p.mana_pct > 0.01 && (mana_low || (active_focus && !p.is_self));
        let show_cast = casting;
        let show_pill_bg = damaged || has_shield || casting || active_focus;
        let show_name =
            if p.is_self { damaged || has_shield || casting || p.highlight_all } else { true };
        (show_name, show_pill_bg, show_hp || has_shield, show_mana, show_cast)
    }

    pub(super) unsafe fn render_world_unit_plates(&mut self, sc: [u32; 4]) -> Vec<[f32; 4]> {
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

        // Priority: TargetLock (0) > Self (1) > Hostile (2) > Companion (3) > Hovered (4) > NPC (5)
        let mut order: Vec<usize> = (0..plates.len()).collect();
        order.sort_by_key(|&i| {
            let p = &plates[i];
            if p.is_locked {
                0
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
            let px = (p.lx - total_w * 0.5)
                .clamp(4.0, (self.log_w as f32 - total_w - 4.0).max(4.0))
                .floor();
            let mut base_y = (p.ly - 4.0)
                .clamp(stack_h + 4.0, (self.log_h as f32 - 4.0).max(stack_h + 4.0))
                .floor();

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

            let center_x = (px + total_w * 0.5).floor();
            let bx = (center_x - bar_w * 0.5).floor();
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
                let nx = (center_x - pill_w * 0.5).floor();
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

    pub(super) unsafe fn render_world_labels(&mut self, sc: [u32; 4], placed: &mut Vec<[f32; 4]>) {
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
            let x = (lbl.lx - w * 0.5).clamp(4.0, (self.log_w as f32 - w - 4.0).max(4.0)).floor();
            let mut y =
                (lbl.ly - h + bob).clamp(4.0, (self.log_h as f32 - h - 4.0).max(4.0)).floor();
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

    pub(super) fn format_hotkey_name(raw: &str) -> String {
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

    pub(super) unsafe fn render_hotkey_bar(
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

    pub(super) unsafe fn render_target_frame(&mut self, sc: [u32; 4]) {
        if !self.target_frame.active || self.world_batch_end == 0 {
            return;
        }
        let (_, _, _, r) = self.modern_hud_rects();
        let (x, y, w, h) = (r[0], r[1], r[2], r[3]);
        let (bdr, bar_col, name_col, role_lbl) = match self.target_frame.kind {
            1 => {
                ([0.96, 0.78, 0.24, 0.92], [0.92, 0.72, 0.20, 0.95], [1.0, 0.90, 0.50, 1.0], "LOOT")
            }
            3 => {
                ([0.34, 0.84, 0.98, 0.92], [0.22, 0.72, 0.90, 0.95], [0.78, 0.96, 1.0, 1.0], "NPC")
            }
            4 => {
                ([0.30, 0.90, 0.52, 0.92], [0.22, 0.80, 0.44, 0.95], [0.78, 1.0, 0.84, 1.0], "USE")
            }
            _ => (
                [0.92, 0.32, 0.30, 0.94],
                [0.80, 0.16, 0.18, 0.96],
                [1.0, 0.86, 0.84, 1.0],
                "ENEMY",
            ),
        };
        if self.ui_top_strip.is_some() {
            self.draw_horiz_three_slice(
                TexKey::UiTopStrip,
                x - 10.0,
                y - 5.0,
                w + 20.0,
                h + 10.0,
                64.0 / 1024.0,
                64.0 / 165.0,
                [1.0, 1.0, 1.0, 0.98],
                sc,
            );
            self.draw_hud_fill(x + 8.0, y + h - 2.0, w - 16.0, 1.5, bdr, sc);
        } else {
            self.draw_ornate_frame([x, y, w, h], [0.055, 0.045, 0.045, 0.88], bdr, sc);
        }

        let title = if self.target_frame.level > 0 {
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

    pub(super) fn sync_fkey_textures(&mut self) {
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
            let path = format!("../gfx_hd/{bucket:08}/{sid:08}.png");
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

    pub(super) unsafe fn render_modern_hud(&mut self, sc: [u32; 4]) {
        if crate::render_cfg().modern_hud == 0 || self.world_batch_end == 0 {
            return;
        }
        self.sync_fkey_textures();
        self.ensure_login_assets();
        let (top_strip, chat_box, action_bar, _) = self.modern_hud_rects();
        let st = self.hud_state.clone();

        // 1. Top-Left Illustrated Carved-Stone Character Strip
        if self.ui_top_strip.is_some() {
            self.draw_horiz_three_slice(
                TexKey::UiTopStrip,
                top_strip[0] - 10.0,
                top_strip[1] - 4.0,
                top_strip[2] + 20.0,
                top_strip[3] + 8.0,
                64.0 / 1024.0,
                64.0 / 165.0,
                [1.0, 1.0, 1.0, 0.98],
                sc,
            );
        } else {
            self.draw_ornate_frame(
                [top_strip[0], top_strip[1], top_strip[2], top_strip[3]],
                [0.038, 0.036, 0.038, 0.84],
                [0.48, 0.41, 0.30, 0.68],
                sc,
            );
        }
        // Forged gilded level badge
        let lv_lbl = format!("Lv.{}", st.level);
        if self.ui_button_iron.is_some() {
            self.draw_horiz_three_slice(
                TexKey::UiButtonIron,
                top_strip[0] + 5.0,
                top_strip[1] + 4.5,
                38.0,
                17.0,
                32.0 / 384.0,
                32.0 / 138.0,
                [1.16, 1.04, 0.78, 1.0],
                sc,
            );
        } else {
            self.draw_ui_box(
                [top_strip[0] + 5.0, top_strip[1] + 5.0, 38.0, 16.0],
                [0.18, 0.14, 0.08, 0.92],
                [0.68, 0.55, 0.30, 0.78],
                sc,
            );
        }
        self.draw_overlay_text_centered(
            0,
            top_strip[0] + 24.0,
            top_strip[1] + 7.5,
            [0.98, 0.88, 0.62, 1.0],
            sc,
            &lv_lbl,
        );

        let rank_short = if st.rank_name.is_empty() || st.rank_name == "nobody" {
            "Adventurer"
        } else {
            st.rank_name.as_str()
        };
        let phase = if self.is_night { "Night" } else { "Day" };
        let gold_str = if st.gold > 99 {
            format!("{}.{:02}G", st.gold / 100, st.gold % 100)
        } else {
            format!("{}s", st.gold)
        };
        let qx = top_strip[0] + top_strip[2] - 48.0;
        let hx = qx - 42.0;
        let max_top_w = (hx - (top_strip[0] + 50.0) - 8.0).max(80.0);
        let mut top_txt =
            format!("{}  |  {} {}  |  {}", rank_short, phase, st.clock_text, gold_str);
        if self.measure_ttf_text(0, &top_txt) > max_top_w {
            while top_txt.len() > 6
                && self.measure_ttf_text(0, &format!("{top_txt}...")) > max_top_w
            {
                top_txt.pop();
            }
            top_txt.push_str("...");
        }
        self.draw_overlay_text(
            0,
            top_strip[0] + 50.0,
            top_strip[1] + 7.5,
            [0.90, 0.85, 0.74, 0.98],
            sc,
            &top_txt,
        );

        // Compact understated [Help] and [Quest] buttons with comfortable border padding
        self.draw_ornate_button(
            hx,
            top_strip[1] + 4.5,
            38.0,
            17.0,
            false,
            [0.46, 0.42, 0.36, 0.65],
            None,
            "Help",
            sc,
        );
        self.draw_ornate_button(
            qx,
            top_strip[1] + 4.5,
            41.0,
            17.0,
            false,
            [0.60, 0.50, 0.34, 0.70],
            None,
            "Quest",
            sc,
        );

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
        let chat_typing = crate::render_cfg().chat_focused != 0 || !st.cmdline.is_empty();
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
                [chat_box[0], chat_box[1], chat_box[2], chat_box[3]],
                [0.032, 0.031, 0.033, 0.72 * chat_alpha],
                [0.44, 0.38, 0.28, 0.58 * chat_alpha],
                sc,
            );
        }

        let max_px = chat_box[2] - 28.0;
        let mut wrapped: Vec<(String, [f32; 4])> =
            Vec::with_capacity(self.hud_chat_lines.len() + 4);
        for (line, mut col) in self.hud_chat_lines.iter().cloned() {
            col[3] = (0.72 + 0.28 * chat_alpha).min(1.0);
            if self.measure_ttf_text(0, &line) <= max_px {
                wrapped.push((line, col));
                continue;
            }
            let mut cur = String::new();
            for word in line.split_whitespace() {
                let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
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
        let line_count = wrapped.len().min(7);
        let skip_n = wrapped.len().saturating_sub(line_count);
        let start_y = chat_box[1] + 14.0;
        for (i, (line, col)) in wrapped.into_iter().skip(skip_n).enumerate() {
            let ly = start_y + i as f32 * 14.0;
            self.draw_overlay_text(0, chat_box[0] + 15.0, ly, col, sc, line.trim_start());
        }

        // Subtle input well along bottom of chat
        let inp_y = chat_box[1] + chat_box[3] - 31.0;
        let inp_bdr = if chat_typing {
            [0.78, 0.64, 0.36, 0.88]
        } else {
            [0.34, 0.30, 0.26, 0.48 * chat_alpha]
        };
        self.draw_ui_box(
            [chat_box[0] + 13.0, inp_y, chat_box[2] - 26.0, 18.0],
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
        } else if crate::render_cfg().action_keys != 0 {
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

        // 3. Slim Active Buff / Debuff Pills floating cleanly ABOVE the 17px top rail of ui_action_bar.png
        let buff_y = action_bar[1] - 43.0;
        let buffs: [(&str, f32, i32, [f32; 4]); 4] = [
            ("Bless", st.bless_pct, st.bless_sec, [0.90, 0.72, 0.30, 0.92]),
            ("Potion", st.potion_pct, st.potion_sec, [0.34, 0.84, 0.52, 0.92]),
            ("Freeze", st.freeze_pct, st.freeze_sec, [0.44, 0.80, 0.98, 0.92]),
            ("Rage", (st.rage as f32 / 100.0).clamp(0.0, 1.0), st.rage, [0.92, 0.36, 0.30, 0.92]),
        ];
        type ActiveBuffPill<'a> = (&'a str, f32, i32, [f32; 4], f32, String);
        let active_buffs: Vec<ActiveBuffPill<'_>> = buffs
            .into_iter()
            .filter(|b| b.2 > 0)
            .map(|(name, pct, sec, col)| {
                let txt =
                    if name == "Rage" { format!("Rage {sec}") } else { format!("{name}  {sec}s") };
                let bw = (self.measure_ttf_text(0, &txt) + 26.0).clamp(66.0, 108.0);
                (name, pct, sec, col, bw, txt)
            })
            .collect();
        let has_active_buff = !active_buffs.is_empty();
        if has_active_buff {
            let total_bw: f32 = active_buffs.iter().map(|b| b.4).sum::<f32>()
                + 6.0 * (active_buffs.len().saturating_sub(1) as f32);
            let mut bx = (action_bar[0] + (action_bar[2] - total_bw) * 0.5).floor();
            for (_, pct, _, col, bw, txt) in active_buffs {
                self.draw_hud_fill(bx + 1.0, buff_y + 2.0, bw, 20.0, [0.0, 0.0, 0.0, 0.48], sc);
                self.draw_ui_box(
                    [bx, buff_y, bw, 20.0],
                    [0.032, 0.028, 0.030, 0.92],
                    [0.64, 0.52, 0.30, 0.78],
                    sc,
                );
                // Category-tinted left pip emblem
                self.draw_hud_fill(bx + 5.0, buff_y + 6.5, 5.0, 5.0, col, sc);
                // Duration bar along bottom edge
                self.draw_hud_fill(
                    bx + 1.0,
                    buff_y + 18.0,
                    bw - 2.0,
                    1.5,
                    [col[0] * 0.25, col[1] * 0.25, col[2] * 0.25, 0.55],
                    sc,
                );
                self.draw_hud_fill(
                    bx + 1.0,
                    buff_y + 18.0,
                    (bw - 2.0) * pct.clamp(0.0, 1.0),
                    1.5,
                    col,
                    sc,
                );
                self.draw_overlay_text_centered(
                    0,
                    bx + bw * 0.5 + 3.0,
                    buff_y + 4.5,
                    [0.96, 0.92, 0.84, 0.98],
                    sc,
                    &txt,
                );
                bx += bw + 6.0;
            }
        }

        // 4. Option A — Classic ARPG Refractive Glass Globes (HP left | Focused Combat Dock | MP right) + Bottom-Right Nav
        let (ax, ay, aw, ah) = (action_bar[0], action_bar[1], action_bar[2], action_bar[3]);
        let globe_sz = 108.0f32;
        let globe_cy = ay + ah * 0.5;
        let hp_cx = ax - 60.0;
        let mp_cx = ax + aw + 60.0;

        if self.ui_action_bar.is_some() {
            self.draw_action_bar_nine_slice(ax, ay, aw, ah, sc);
        } else {
            self.draw_ornate_frame(
                [ax, ay, aw, ah],
                [0.038, 0.036, 0.038, 0.90],
                [0.52, 0.44, 0.32, 0.72],
                sc,
            );
        }

        self.render_hotkey_bar(sc, chat_box, action_bar, has_active_buff, buff_y);
        let dock_tip_y = if has_active_buff { buff_y - 24.0 } else { ay - 43.0 };

        // Hover tooltip tracking: (label, anchor_center_x, anchor_top_y)
        let mut tip: Option<(&str, f32, f32)> = None;
        let hm = (self.hover_mx, self.hover_my);
        if Self::point_in_rect(hm.0, hm.1, [hx, top_strip[1] + 4.5, 38.0, 17.0]) {
            tip = Some(("Help & Controls [F11]", hx + 19.0, top_strip[1] + 30.0));
        } else if Self::point_in_rect(hm.0, hm.1, [qx, top_strip[1] + 4.5, 41.0, 17.0]) {
            tip = Some(("Quest Log", qx + 20.5, top_strip[1] + 30.0));
        } else if (hm.0 - hp_cx).hypot(hm.1 - globe_cy) <= globe_sz * 0.32 {
            tip = Some((
                if st.shield > 0 { "Health & Magic Shield" } else { "Health (HP)" },
                hp_cx,
                globe_cy - globe_sz * 0.5 - 12.0,
            ));
        } else if (hm.0 - mp_cx).hypot(hm.1 - globe_cy) <= globe_sz * 0.32 {
            tip = Some(("Mana (MP) — Used for spells", mp_cx, globe_cy - globe_sz * 0.5 - 12.0));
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
                tip = Some((
                    if has_item {
                        "Quick Slot — Click or press F-key to use"
                    } else {
                        "Empty Quick Slot — Bind an item for F-key use"
                    },
                    px + slot_w * 0.5,
                    dock_tip_y,
                ));
            }
            if self.ui_button_iron.is_some() {
                let tint = if has_item {
                    if hov {
                        [1.22, 1.12, 0.90, 1.0]
                    } else {
                        [1.06, 0.96, 0.78, 1.0]
                    }
                } else if hov {
                    [1.08, 1.02, 0.94, 1.0]
                } else {
                    [0.78, 0.76, 0.72, 0.95]
                };
                self.draw_horiz_three_slice(
                    TexKey::UiButtonIron,
                    px,
                    r1_y,
                    slot_w,
                    slot_h,
                    32.0 / 384.0,
                    32.0 / 138.0,
                    tint,
                    sc,
                );
            } else {
                self.draw_ui_box(
                    [px, r1_y, slot_w, slot_h],
                    [0.05, 0.048, 0.046, 0.92],
                    [0.46, 0.38, 0.26, 0.72],
                    sc,
                );
            }
            if has_item {
                if self.fkey_tex[i].1.is_some() {
                    let isz = 18.0f32;
                    let ix = px + slot_w - isz - 1.5;
                    let iy = r1_y + 4.0;
                    self.push_quad_px(
                        TexKey::FkeyIcon(i),
                        BlendKind::Alpha,
                        sc,
                        self.map_raw_lx(ix),
                        self.map_raw_ly(iy),
                        self.map_raw_lx(ix + isz),
                        self.map_raw_ly(iy + isz),
                        0.0,
                        0.0,
                        1.0,
                        1.0,
                        [1.0, 1.0, 1.0, 1.0],
                        [0.0, 0.0, 0.0, 0.0],
                    );
                } else {
                    self.draw_hud_fill(
                        px + slot_w - 11.0,
                        r1_y + 12.0,
                        6.0,
                        6.0,
                        [0.92, 0.68, 0.24, 0.94],
                        sc,
                    );
                }
                self.draw_hud_fill(
                    px + 4.0,
                    r1_y + slot_h - 2.0,
                    slot_w - 8.0,
                    1.5,
                    [0.95, 0.74, 0.32, 0.96],
                    sc,
                );
            } else {
                self.draw_overlay_text_centered(
                    0,
                    px + slot_w * 0.5,
                    r1_y + 11.5,
                    [0.48, 0.44, 0.40, 0.65],
                    sc,
                    "-",
                );
            }
            let fk = format!("F{}", i + 1);
            self.draw_overlay_text(0, px + 3.0, r1_y + 2.5, [0.96, 0.84, 0.52, 1.0], sc, &fk);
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
            tip = Some((
                "Movement Stance — Click to cycle Walk / Fast / Sneak",
                px + 33.0,
                dock_tip_y,
            ));
        }
        self.draw_ornate_button(
            px,
            r1_y,
            66.0,
            slot_h,
            false,
            [0.52, 0.45, 0.34, 0.78],
            Some(spd_pip),
            spd_lbl,
            sc,
        );
        px += 70.0;

        let act_w = (ax + aw - 10.0 - px).max(62.0);
        if Self::point_in_rect(hm.0, hm.1, [px, r1_y, act_w, slot_h]) {
            tip = Some((
                "Interact [E] — Loot, open doors, or talk nearby",
                px + act_w * 0.5,
                dock_tip_y,
            ));
        }
        self.draw_ornate_button(
            px,
            r1_y,
            act_w,
            slot_h,
            false,
            [0.42, 0.72, 0.50, 0.82],
            Some([0.38, 0.86, 0.54, 1.0]),
            "Interact",
            sc,
        );

        // Row 2: Full-width Endurance (EN) Bar + slim golden XP hairline
        let en_x = ax + 10.0;
        let en_y = ay + 38.0;
        let en_w = aw - 20.0;
        let en_h = 14.0;
        if Self::point_in_rect(hm.0, hm.1, [en_x, en_y, en_w, en_h]) {
            tip = Some((
                "Endurance (EN) — Used for running & attacks",
                en_x + en_w * 0.5,
                dock_tip_y,
            ));
        }
        let en_frac = (st.endurance as f32 / st.max_endurance.max(1) as f32).clamp(0.0, 1.0);
        let en_lbl = format!("EN  {} / {}", st.endurance, st.max_endurance);
        self.draw_vital_bar(
            en_x,
            en_y,
            en_w,
            en_h,
            en_frac,
            0.0,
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
            [0.86, 0.14, 0.18],
            0.0,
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
            [0.16, 0.48, 0.96],
            1.0,
            "MP",
            &mn_val,
            sc,
        );

        // Compact Bottom-Right Panel Nav Strip: Bag | Skills | Menu
        let nav = self.nav_strip_rect();
        let bag_on = crate::render_cfg().drawer_mode == 1 || st.con_cnt > 0;
        let skl_on = crate::render_cfg().drawer_mode == 2;
        let f12_on = crate::render_cfg().show_overlay != 0;
        if Self::point_in_rect(hm.0, hm.1, [nav[0], nav[1], 60.0, nav[3]]) {
            tip = Some(("Inventory & Equipment [I]", nav[0] + 30.0, nav[1] - 24.0));
        } else if Self::point_in_rect(hm.0, hm.1, [nav[0] + 64.0, nav[1], 60.0, nav[3]]) {
            tip = Some(("Character Skills [K]", nav[0] + 94.0, nav[1] - 24.0));
        } else if Self::point_in_rect(hm.0, hm.1, [nav[0] + 128.0, nav[1], 60.0, nav[3]]) {
            tip = Some(("Engine & Graphics Settings [F12]", nav[0] + 158.0, nav[1] - 24.0));
        }
        self.draw_ornate_button(
            nav[0],
            nav[1],
            60.0,
            nav[3],
            bag_on,
            [0.64, 0.52, 0.32, 0.82],
            None,
            "Bag",
            sc,
        );
        self.draw_ornate_button(
            nav[0] + 64.0,
            nav[1],
            60.0,
            nav[3],
            skl_on,
            [0.46, 0.58, 0.74, 0.82],
            None,
            "Skills",
            sc,
        );
        self.draw_ornate_button(
            nav[0] + 128.0,
            nav[1],
            60.0,
            nav[3],
            f12_on,
            [0.54, 0.48, 0.38, 0.82],
            None,
            "Menu",
            sc,
        );

        // Contextual hover tooltip anchored over the hovered element (clamped to screen bounds)
        if let Some((txt, anchor_cx, anchor_y)) = tip {
            let tw = self.measure_ttf_text(0, txt) + 20.0;
            let tx =
                (anchor_cx - tw * 0.5).clamp(8.0, (self.log_w as f32 - tw - 8.0).max(8.0)).floor();
            let ty = anchor_y.clamp(8.0, (self.log_h as f32 - 26.0).max(8.0)).floor();
            self.draw_hud_fill(tx + 1.0, ty + 2.0, tw, 18.0, [0.0, 0.0, 0.0, 0.48], sc);
            self.draw_ui_box(
                [tx, ty, tw, 18.0],
                [0.032, 0.028, 0.030, 0.94],
                [0.66, 0.54, 0.34, 0.84],
                sc,
            );
            self.draw_overlay_text_centered(
                0,
                tx + tw * 0.5,
                ty + 4.0,
                [0.97, 0.91, 0.76, 1.0],
                sc,
                txt,
            );
        }
    }
}

#[cfg(test)]
#[path = "hud_tests.rs"]
mod tests;
