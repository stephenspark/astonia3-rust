//! Modern ARPG HUD chrome (top strip, chat chronicle, globes, combat dock, nav strip).

use super::*;

pub(super) fn zone_display_name(area_id: i32) -> Option<&'static str> {
    Some(match area_id {
        1 => "Cameron",
        2 => "Cameron Outskirts",
        3 => "Aston",
        4 => "Aston Arena",
        5 => "Aston Sewers",
        6 => "Earth Demon",
        7 => "Pentagram Hall",
        8 => "Fire Demon",
        9 => "Ice Army",
        10 => "Ice Fortress",
        11 => "Ice Palace",
        12 => "Aston Mines",
        13 => "Clan Hall",
        14 => "Yendor",
        15 => "Swamp",
        16 => "Forest",
        17 => "Exkordon",
        18 => "Bone Bridge",
        19 => "Nomad Plains",
        20 => "Lab Entrance",
        21 => "Warped Gate",
        22 => "Labyrinth",
        23 => "Strategy Hall",
        24 => "Dark Mines",
        25 => "Warped World",
        26 => "Below Aston",
        27 => "Underground",
        28 => "Brannington Forest",
        29 => "Brannington",
        30 => "Grimroot",
        31 => "Deep Mines",
        32 => "Missions",
        33 => "Creeper Tunnels",
        34 => "Fire Rat Caves",
        35 => "Labyrinth Annex",
        36 => "Caligar",
        37 => "Arkhata",
        _ => return None,
    })
}

impl WgpuRenderer {
    pub(in crate::renderer) unsafe fn render_modern_hud(&mut self, sc: [u32; 4]) {
        if self.world_batch_end == 0 {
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
        let top_ty = self.text_vcenter_y(0, top_strip[1] + top_strip[3] * 0.5);
        self.draw_overlay_text_centered(
            0,
            top_strip[0] + 24.0,
            top_ty,
            [0.98, 0.88, 0.62, 1.0],
            sc,
            &lv_lbl,
        );

        let zone_or_rank = zone_display_name(st._mirror).unwrap_or_else(|| {
            if st.rank_name.is_empty() || st.rank_name == "nobody" {
                "Adventurer"
            } else {
                st.rank_name.as_str()
            }
        });
        let phase = if self.is_night { "Night" } else { "Day" };
        let gold_str = if st.gold > 99 {
            format!("{}.{:02}G", st.gold / 100, st.gold % 100)
        } else {
            format!("{}s", st.gold)
        };
        let qx = top_strip[0] + top_strip[2] - 48.0;
        let hx = qx - 42.0;
        let gold_w = self.measure_ttf_text(0, &gold_str);
        let coin_sz = if self.hud_icons[HUD_ICON_GOLD_COIN].is_some() { 13.0 } else { 0.0 };
        let gold_block_w = gold_w + if coin_sz > 0.0 { coin_sz + 4.0 } else { 0.0 };
        let gold_right = hx - 10.0;
        let max_left_w = (gold_right - gold_block_w - (top_strip[0] + 50.0) - 10.0).max(64.0);
        let mut top_txt = format!("{}  |  {} {}", zone_or_rank, phase, st.clock_text);
        if self.measure_ttf_text(0, &top_txt) > max_left_w {
            while top_txt.len() > 6
                && self.measure_ttf_text(0, &format!("{top_txt}...")) > max_left_w
            {
                top_txt.pop();
            }
            top_txt.push_str("...");
        }
        self.draw_overlay_text(
            0,
            top_strip[0] + 50.0,
            top_ty,
            [0.90, 0.85, 0.74, 0.98],
            sc,
            &top_txt,
        );
        // Painted gold sovereign coin emblem + tabular gold readout
        if coin_sz > 0.0 {
            let cx = (gold_right - gold_block_w).floor();
            let cy = (top_strip[1] + (top_strip[3] - coin_sz) * 0.5).floor();
            self.push_quad_px(
                TexKey::HudIcon(HUD_ICON_GOLD_COIN),
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(cx),
                self.map_raw_ly(cy),
                self.map_raw_lx(cx + coin_sz),
                self.map_raw_ly(cy + coin_sz),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 0.98, 0.92, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        }
        self.draw_overlay_text_right(0, gold_right, top_ty, [0.98, 0.86, 0.46, 1.0], sc, &gold_str);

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
            "Enter to chat  |  E Use  |  G Loot  |  I Bag  |  K Skills".to_string()
        } else {
            "Press Enter to chat".to_string()
        };
        let p_col = if chat_typing {
            [0.98, 0.94, 0.84, 1.0]
        } else {
            [0.62, 0.59, 0.54, 0.72 * chat_alpha]
        };
        let prompt_y = self.text_vcenter_y(0, inp_y + 9.0);
        self.draw_overlay_text(0, chat_box[0] + 17.0, prompt_y, p_col, sc, &prompt);

        // 3. Slim Active Buff / Debuff Pills floating cleanly ABOVE the spell bar & cast bar
        let has_spell_bar = !self.spell_bar.is_empty();
        let has_cast_bar = self.player_cast.is_some();
        let buff_y = match (has_spell_bar, has_cast_bar) {
            (true, true) => action_bar[1] - 110.0,
            (true, false) => action_bar[1] - 80.0,
            (false, true) => action_bar[1] - 78.0,
            (false, false) => action_bar[1] - 43.0,
        };
        struct BuffSpec<'a> {
            name: &'a str,
            pct: f32,
            sec: i32,
            col: [f32; 4],
            border: [f32; 4],
            icon: TexKey,
        }
        let buffs = [
            BuffSpec {
                name: "Bless",
                pct: st.bless_pct,
                sec: st.bless_sec,
                col: [0.90, 0.72, 0.30, 0.92],
                border: [0.64, 0.52, 0.30, 0.78],
                icon: TexKey::SpellIcon(0),
            },
            BuffSpec {
                name: "Potion",
                pct: st.potion_pct,
                sec: st.potion_sec,
                col: [0.34, 0.84, 0.52, 0.92],
                border: [0.36, 0.74, 0.48, 0.84],
                icon: TexKey::BuffIcon(BUFF_ICON_POTION),
            },
            BuffSpec {
                name: "Rage",
                pct: (st.rage as f32 / 100.0).clamp(0.0, 1.0),
                sec: st.rage,
                col: [0.92, 0.36, 0.30, 0.92],
                border: [0.84, 0.36, 0.28, 0.86],
                icon: TexKey::BuffIcon(BUFF_ICON_RAGE),
            },
            BuffSpec {
                name: "Burn",
                pct: st.burn_pct,
                sec: st.burn_sec,
                col: [0.98, 0.48, 0.16, 0.95],
                border: [0.86, 0.34, 0.18, 0.88],
                icon: TexKey::BuffIcon(BUFF_ICON_BURN),
            },
            BuffSpec {
                name: "Poison",
                pct: st.poison_pct,
                sec: st.poison_sec,
                col: [0.46, 0.92, 0.24, 0.95],
                border: [0.36, 0.76, 0.22, 0.88],
                icon: TexKey::BuffIcon(BUFF_ICON_POISON),
            },
            BuffSpec {
                name: "Freeze",
                pct: st.freeze_pct,
                sec: st.freeze_sec,
                col: [0.44, 0.80, 0.98, 0.92],
                border: [0.38, 0.72, 0.92, 0.88],
                icon: TexKey::SpellIcon(6),
            },
        ];
        struct ActiveBuffPill {
            pct: f32,
            col: [f32; 4],
            border: [f32; 4],
            icon: TexKey,
            bw: f32,
            txt: String,
        }
        let active_buffs: Vec<ActiveBuffPill> = buffs
            .into_iter()
            .filter(|b| b.sec > 0)
            .map(|b| {
                let txt = if b.name == "Rage" {
                    format!("Rage {}", b.sec)
                } else {
                    format!("{} {}s", b.name, b.sec)
                };
                let bw = (self.measure_ttf_text(0, &txt) + 34.0).clamp(74.0, 118.0);
                ActiveBuffPill { pct: b.pct, col: b.col, border: b.border, icon: b.icon, bw, txt }
            })
            .collect();
        let legacy_modal_open =
            crate::gui::popups::POPUP_STATE.with_borrow(|p| p.teleporter != 0 || p.show_color != 0);
        let has_active_buff = !active_buffs.is_empty() && !legacy_modal_open;
        if has_active_buff {
            let total_bw: f32 = active_buffs.iter().map(|b| b.bw).sum::<f32>()
                + 6.0 * (active_buffs.len().saturating_sub(1) as f32);
            let mut bx = (action_bar[0] + (action_bar[2] - total_bw) * 0.5).floor();
            for ActiveBuffPill { pct, col, border, icon, bw, txt } in active_buffs {
                self.draw_hud_fill(bx + 1.0, buff_y + 2.0, bw, 22.0, [0.0, 0.0, 0.0, 0.48], sc);
                if self.ui_button_iron.is_some() {
                    self.draw_horiz_three_slice(
                        TexKey::UiButtonIron,
                        bx,
                        buff_y,
                        bw,
                        22.0,
                        32.0 / 384.0,
                        32.0 / 138.0,
                        [0.86, 0.84, 0.82, 0.96],
                        sc,
                    );
                } else {
                    self.draw_ui_box(
                        [bx, buff_y, bw, 22.0],
                        [0.032, 0.028, 0.030, 0.92],
                        border,
                        sc,
                    );
                }
                // Painted status/buff icon seated in a miniature wrought-iron socket
                self.draw_icon_socket(
                    [bx + 3.0, buff_y + 2.0, 17.0, 17.0],
                    Some(icon),
                    1.5,
                    [1.04, 1.02, 0.98, 1.0],
                    Some(border),
                    sc,
                );
                // Duration bar along bottom edge
                self.draw_hud_fill(
                    bx + 22.0,
                    buff_y + 18.5,
                    bw - 26.0,
                    1.8,
                    [col[0] * 0.25, col[1] * 0.25, col[2] * 0.25, 0.65],
                    sc,
                );
                self.draw_hud_fill(
                    bx + 22.0,
                    buff_y + 18.5,
                    (bw - 26.0) * pct.clamp(0.0, 1.0),
                    1.8,
                    col,
                    sc,
                );
                let buff_ty = self.text_vcenter_y(0, buff_y + 9.5);
                self.draw_overlay_text_centered(
                    0,
                    bx + 21.0 + (bw - 24.0) * 0.5,
                    buff_ty,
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

        let dock_tip_y = if has_active_buff {
            buff_y - 24.0
        } else if has_cast_bar {
            if has_spell_bar {
                action_bar[1] - 108.0
            } else {
                action_bar[1] - 76.0
            }
        } else if has_spell_bar {
            action_bar[1] - 78.0
        } else {
            action_bar[1] - 43.0
        };
        let hovered_spell = self.render_spell_bar(sc, action_bar);
        self.render_player_cast_bar(sc, action_bar, has_spell_bar);
        self.render_hotkey_bar(sc, chat_box, action_bar, has_active_buff, buff_y);

        // Hover tooltip tracking: (label, anchor_center_x, anchor_top_y)
        let mut tip: Option<(String, f32, f32)> = None;
        let hm = (self.hover_mx, self.hover_my);
        if Self::point_in_rect(hm.0, hm.1, [hx, top_strip[1] + 4.5, 38.0, 17.0]) {
            tip = Some(("Help & Controls [F11]".to_string(), hx + 19.0, top_strip[1] + 30.0));
        } else if Self::point_in_rect(hm.0, hm.1, [qx, top_strip[1] + 4.5, 41.0, 17.0]) {
            tip = Some(("Quest Log".to_string(), qx + 20.5, top_strip[1] + 30.0));
        } else if (hm.0 - hp_cx).hypot(hm.1 - globe_cy) <= globe_sz * 0.32 {
            tip = Some((
                if st.shield > 0 { "Health & Magic Shield" } else { "Health (HP)" }.to_string(),
                hp_cx,
                globe_cy - globe_sz * 0.5 - 12.0,
            ));
        } else if (hm.0 - mp_cx).hypot(hm.1 - globe_cy) <= globe_sz * 0.32 {
            tip = Some((
                "Mana (MP) — Used for spells".to_string(),
                mp_cx,
                globe_cy - globe_sz * 0.5 - 12.0,
            ));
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
                    }
                    .to_string(),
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
                let dash_y = self.text_vcenter_y(0, r1_y + slot_h * 0.5 + 2.0);
                self.draw_overlay_text_centered(
                    0,
                    px + slot_w * 0.5,
                    dash_y,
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
        let spd_w = 66.0f32;
        if Self::point_in_rect(hm.0, hm.1, [px, r1_y, spd_w, slot_h]) {
            tip = Some((
                "Movement Stance — Walk | Fast (faster, -1 EN/step) | Sneak (stealth + Ambush)"
                    .to_string(),
                px + spd_w * 0.5,
                dock_tip_y,
            ));
        }
        self.draw_ornate_button(
            px,
            r1_y,
            spd_w,
            slot_h,
            false,
            [0.52, 0.45, 0.34, 0.78],
            Some(spd_pip),
            spd_lbl,
            sc,
        );
        px += spd_w + 6.0;

        let pcombat = crate::net::player_state().pcombat;
        let (cmb_lbl, cmb_pip) = match pcombat {
            1 => ("Offense", [0.94, 0.34, 0.28, 1.0]),
            2 => ("Defense", [0.40, 0.76, 0.96, 1.0]),
            _ => ("Normal", [0.84, 0.76, 0.56, 1.0]),
        };
        let cmb_w = (ax + aw - 10.0 - px).max(66.0);
        if Self::point_in_rect(hm.0, hm.1, [px, r1_y, cmb_w, slot_h]) {
            tip = Some((
                "Combat Stance — Normal | Offense (+12% Atk, -10% Parry) | Defense (+18% Parry, -9% Atk)"
                    .to_string(),
                px + cmb_w * 0.5,
                dock_tip_y,
            ));
        }
        self.draw_ornate_button(
            px,
            r1_y,
            cmb_w,
            slot_h,
            pcombat != 0,
            [0.64, 0.44, 0.32, 0.82],
            Some(cmb_pip),
            cmb_lbl,
            sc,
        );

        // Row 2: Full-width Endurance (EN) Bar + slim golden XP hairline
        let en_x = ax + 10.0;
        let en_y = ay + 38.0;
        let en_w = aw - 20.0;
        let en_h = 14.0;
        if Self::point_in_rect(hm.0, hm.1, [en_x, en_y, en_w, en_h]) {
            tip = Some((
                "Endurance (EN) — Used for running & attacks".to_string(),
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
            [0.075, 0.052, 0.022, 0.94],
            [0.82, 0.56, 0.14, 0.96],
            [0.66, 0.48, 0.22, 0.86],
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

        // Compact Bottom-Right Panel Nav Strip framed in a forged carved-stone dock rail
        let nav = self.nav_strip_rect();
        if self.ui_top_strip.is_some() {
            self.draw_horiz_three_slice(
                TexKey::UiTopStrip,
                nav[0] - 12.0,
                nav[1] - 6.0,
                nav[2] + 24.0,
                nav[3] + 12.0,
                64.0 / 1024.0,
                64.0 / 165.0,
                [0.96, 0.94, 0.92, 0.98],
                sc,
            );
        } else {
            self.draw_ornate_frame(
                [nav[0] - 5.0, nav[1] - 4.0, nav[2] + 10.0, nav[3] + 8.0],
                [0.035, 0.032, 0.030, 0.90],
                [0.54, 0.45, 0.30, 0.78],
                sc,
            );
        }
        let gp = crate::gui::state::gui_panel();
        let hq = gp.display_help != 0 || gp.display_quest != 0;
        let bag_on = !hq && (crate::render_cfg().drawer_mode == 1 || st.con_cnt > 0);
        let skl_on = !hq && st.con_cnt == 0 && crate::render_cfg().drawer_mode == 2;
        let act_on = !hq && st.con_cnt == 0 && crate::render_cfg().drawer_mode == 3;
        let f12_on = crate::render_cfg().show_overlay != 0;
        if Self::point_in_rect(hm.0, hm.1, [nav[0], nav[1], 60.0, nav[3]]) {
            tip = Some(("Inventory & Equipment [I]".to_string(), nav[0] + 30.0, nav[1] - 24.0));
        } else if Self::point_in_rect(hm.0, hm.1, [nav[0] + 64.0, nav[1], 60.0, nav[3]]) {
            tip = Some(("Character Skills [K]".to_string(), nav[0] + 94.0, nav[1] - 24.0));
        } else if Self::point_in_rect(hm.0, hm.1, [nav[0] + 128.0, nav[1], 60.0, nav[3]]) {
            tip = Some((
                "Craft, Town & Social Actions [C]".to_string(),
                nav[0] + 158.0,
                nav[1] - 24.0,
            ));
        } else if Self::point_in_rect(hm.0, hm.1, [nav[0] + 192.0, nav[1], 60.0, nav[3]]) {
            tip = Some((
                "Engine & Graphics Settings [F12]".to_string(),
                nav[0] + 222.0,
                nav[1] - 24.0,
            ));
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
            act_on,
            [0.74, 0.60, 0.34, 0.86],
            None,
            "Actions",
            sc,
        );
        self.draw_ornate_button(
            nav[0] + 192.0,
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
        if !legacy_modal_open {
            if let Some((slot, anchor_cx, anchor_bottom_y)) = hovered_spell {
                let key_tag = format!("[Alt+{}]", slot.key_hint.trim_start_matches('A'));
                let sub = if slot.mana_cost > 0 {
                    format!("{}  |  {} Mana", slot.school, slot.mana_cost)
                } else {
                    format!("{}  |  No Mana Cost", slot.school)
                };
                let sub_col = if slot.can_afford {
                    [0.78, 0.84, 0.92, 0.96]
                } else {
                    [0.98, 0.42, 0.38, 0.98]
                };
                let footer = if !slot.can_afford {
                    Some(("Not enough Mana to cast", [0.98, 0.42, 0.38, 0.98]))
                } else if slot.active {
                    Some(("Active Effect", [0.56, 0.92, 0.62, 0.98]))
                } else {
                    None
                };
                self.draw_rich_tooltip_card(
                    &slot.name,
                    Some(&key_tag),
                    Some((&sub, sub_col)),
                    &slot.desc,
                    footer,
                    slot.accent,
                    anchor_cx,
                    anchor_bottom_y,
                    244.0,
                    sc,
                );
            } else if let Some((txt, anchor_cx, anchor_y)) = tip {
                let tw = self.measure_ttf_text(0, &txt) + 22.0;
                let tx = (anchor_cx - tw * 0.5)
                    .clamp(8.0, (self.log_w as f32 - tw - 8.0).max(8.0))
                    .floor();
                let ty = anchor_y.clamp(8.0, (self.log_h as f32 - 26.0).max(8.0)).floor();
                self.draw_hud_fill(tx + 1.0, ty + 2.0, tw, 19.0, [0.0, 0.0, 0.0, 0.52], sc);
                self.draw_ornate_frame(
                    [tx, ty, tw, 19.0],
                    [0.036, 0.031, 0.028, 0.96],
                    [0.72, 0.58, 0.34, 0.88],
                    sc,
                );
                let tip_ty = self.text_vcenter_y(0, ty + 9.5);
                self.draw_overlay_text_centered(
                    0,
                    tx + tw * 0.5,
                    tip_ty,
                    [0.97, 0.91, 0.76, 1.0],
                    sc,
                    &txt,
                );
            }
        }
    }
}
