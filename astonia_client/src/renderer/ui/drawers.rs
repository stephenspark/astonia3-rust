//! Native TrueType Modern HUD drawers: Help & Controls, Quest Log / Shrines, Character Skills, and Look Card.

use crate::gui::layout::MODERN_QUEST_CARDS_PER_PAGE;
use crate::renderer::*;

#[derive(Clone, Debug)]
pub struct ModernSkillRow {
    pub skill_id: i32,
    pub name: String,
    pub value_text: String,
    pub shield_suffix: Option<String>,
    pub value_prefix: Option<String>,
    pub barsize: i32,
    pub raisecost: i32,
    pub can_raise: bool,
    pub has_pip: bool,
    pub is_empty: bool,
    pub is_selected: bool,
}

fn skill_spell_icon_idx(skill_id: i32) -> Option<usize> {
    match skill_id {
        28 => Some(0), // Bless
        29 => Some(1), // Heal
        31 => Some(2), // Magic Shield
        33 => Some(3), // Fire
        32 => Some(4), // Lightning
        30 => Some(6), // Freeze
        20 => Some(7), // Warcry
        11 => Some(8), // Pulse
        _ => None,
    }
}

impl WgpuRenderer {
    fn drawer_close_btn(&mut self, lx: f32, ly: f32, pw: f32, sc: [u32; 4]) {
        let bx = lx + pw - 34.0;
        let by = ly + 15.0;
        unsafe {
            self.draw_close_button([bx, by, 18.0, 17.0], sc);
        }
    }

    pub fn draw_ui_slot_well(
        &mut self,
        cx: i32,
        cy: i32,
        size: i32,
        selected: bool,
        x_offset: i32,
        y_offset: i32,
    ) {
        self.ensure_login_assets();
        let sc = self.full_viewport_scissor();
        let hs = size as f32 * 0.5;
        let lx = (cx + x_offset) as f32 - hs;
        let ly = (cy + y_offset) as f32 - hs;
        let lw = size as f32;
        if self.ui_slot_well.is_some() {
            let tint = if selected { [1.24, 1.12, 0.90, 1.0] } else { [0.96, 0.94, 0.92, 0.98] };
            self.push_quad_px(
                TexKey::UiSlotWell,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(lx),
                self.map_raw_ly(ly),
                self.map_raw_lx(lx + lw),
                self.map_raw_ly(ly + lw),
                0.0,
                0.0,
                1.0,
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
            if selected {
                let g = [0.96, 0.78, 0.36, 0.95];
                unsafe {
                    self.draw_hud_fill(lx, ly, lw, 1.0, g, sc);
                    self.draw_hud_fill(lx, ly + lw - 1.0, lw, 1.0, g, sc);
                    self.draw_hud_fill(lx, ly, 1.0, lw, g, sc);
                    self.draw_hud_fill(lx + lw - 1.0, ly, 1.0, lw, g, sc);
                }
            }
        } else {
            self.draw_ui_box(
                [lx, ly, lw, lw],
                [0.06, 0.056, 0.06, 0.94],
                if selected { [0.90, 0.72, 0.36, 0.96] } else { [0.30, 0.25, 0.17, 0.82] },
                sc,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_ui_rect_plate(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        highlighted: bool,
        x_offset: i32,
        y_offset: i32,
    ) {
        self.ensure_login_assets();
        let sc = self.full_viewport_scissor();
        let lx = (x0 + x_offset) as f32;
        let ly = (y0 + y_offset) as f32;
        let lw = (x1 - x0).max(4) as f32;
        let lh = (y1 - y0).max(4) as f32;
        if self.ui_slot_well.is_some() {
            let tint = if highlighted { [1.18, 1.08, 0.90, 1.0] } else { [0.92, 0.90, 0.88, 0.98] };
            self.push_quad_px(
                TexKey::UiSlotWell,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(lx),
                self.map_raw_ly(ly),
                self.map_raw_lx(lx + lw),
                self.map_raw_ly(ly + lh),
                0.0,
                0.0,
                1.0,
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
            if highlighted {
                let g = [0.94, 0.78, 0.38, 0.92];
                unsafe {
                    self.draw_hud_fill(lx, ly, lw, 1.0, g, sc);
                    self.draw_hud_fill(lx, ly + lh - 1.0, lw, 1.0, g, sc);
                }
            }
        } else {
            self.draw_ui_box(
                [lx, ly, lw, lh],
                [0.055, 0.050, 0.048, 0.94],
                if highlighted { [0.88, 0.70, 0.34, 0.95] } else { [0.36, 0.29, 0.19, 0.82] },
                sc,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_ui_hud_icon(
        &mut self,
        icon_idx: usize,
        cx: i32,
        cy: i32,
        size: i32,
        bright: bool,
        x_offset: i32,
        y_offset: i32,
    ) {
        self.ensure_login_assets();
        if icon_idx >= self.hud_icons.len() || self.hud_icons[icon_idx].is_none() {
            return;
        }
        let sc = self.full_viewport_scissor();
        let hs = size as f32 * 0.5;
        let lx = (cx + x_offset) as f32 - hs;
        let ly = (cy + y_offset) as f32 - hs;
        let lw = size as f32;
        let tint = if bright { [1.20, 1.14, 1.0, 1.0] } else { [1.02, 0.98, 0.92, 1.0] };
        self.push_quad_px(
            TexKey::HudIcon(icon_idx),
            BlendKind::Alpha,
            sc,
            self.map_raw_lx(lx),
            self.map_raw_ly(ly),
            self.map_raw_lx(lx + lw),
            self.map_raw_ly(ly + lw),
            0.0,
            0.0,
            1.0,
            1.0,
            tint,
            [0.0, 0.0, 0.0, 0.0],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_ui_forged_button(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        label: &str,
        danger: bool,
        hovered: bool,
        x_offset: i32,
        y_offset: i32,
    ) {
        self.ensure_login_assets();
        let sc = self.full_viewport_scissor();
        let lx = (x0 + x_offset) as f32;
        let ly = (y0 + y_offset) as f32;
        let lw = (x1 - x0).max(8) as f32;
        let lh = (y1 - y0).max(8) as f32;
        unsafe {
            self.ensure_fonts();
            if danger {
                self.draw_crimson_button(lx, ly, lw, lh, 1, label, sc);
            } else {
                self.draw_ornate_button(
                    lx,
                    ly,
                    lw,
                    lh,
                    hovered,
                    [0.72, 0.56, 0.34, 0.88],
                    None,
                    label,
                    sc,
                );
            }
        }
    }

    fn drawer_nav_btn(&mut self, x: f32, y: f32, w: f32, h: f32, label: &str, sc: [u32; 4]) {
        let hov = Self::point_in_rect(self.hover_mx, self.hover_my, [x, y, w, h]);
        if self.ui_button_iron.is_some() {
            let tint = if hov { [1.24, 1.16, 1.02, 1.0] } else { [1.04, 1.00, 0.95, 1.0] };
            self.draw_horiz_three_slice(
                TexKey::UiButtonIron,
                x,
                y,
                w,
                h,
                32.0 / 384.0,
                32.0 / 138.0,
                tint,
                sc,
            );
        } else {
            let bg = if hov { [0.24, 0.19, 0.12, 0.94] } else { [0.09, 0.08, 0.072, 0.90] };
            let bdr = if hov { [0.88, 0.71, 0.38, 0.96] } else { [0.46, 0.38, 0.25, 0.78] };
            self.draw_ui_box([x, y, w, h], bg, bdr, sc);
        }
        let fg = if hov { [1.0, 0.92, 0.68, 1.0] } else { [0.90, 0.82, 0.64, 0.98] };
        let ty = self.text_vcenter_y(3, y + h * 0.5);
        unsafe {
            self.draw_overlay_text_centered(3, x + w * 0.5, ty, fg, sc, label);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn draw_help_drawer(
        &mut self,
        px0: i32,
        py0: i32,
        px1: i32,
        py1: i32,
        page: i32,
        x_offset: i32,
        y_offset: i32,
    ) {
        self.ensure_fonts();
        self.ensure_login_assets();
        let sc = self.full_viewport_scissor();
        let lx = (px0 + x_offset) as f32;
        let ly = (py0 + y_offset) as f32;
        let lw = (px1 - px0).max(160) as f32;
        let lh = (py1 - py0).max(160) as f32;

        self.draw_frosted_panel_hud([px0, py0, px1, py1], "Help & Controls", [x_offset, y_offset]);
        self.drawer_close_btn(lx, ly, lw, sc);

        let inner_x = lx + 16.0;
        let inner_w = lw - 32.0;
        let foot_y = ly + lh - 34.0;
        self.draw_hud_fill(inner_x, foot_y - 4.0, inner_w, 1.0, [0.46, 0.37, 0.24, 0.72], sc);

        let gold = [0.94, 0.80, 0.48, 1.0];
        let body = [0.85, 0.82, 0.76, 0.96];
        let muted = [0.66, 0.61, 0.52, 0.94];
        let link = [0.76, 0.88, 0.98, 0.98];
        let link_hov = [1.0, 0.90, 0.58, 1.0];

        if page == 1 {
            // Controls at a Glance card (2 columns x 6 rows)
            let card_y = ly + 37.0;
            let card_h = 93.0;
            self.draw_ui_box(
                [inner_x, card_y, inner_w, card_h],
                [0.055, 0.050, 0.048, 0.86],
                [0.36, 0.29, 0.20, 0.68],
                sc,
            );
            let card_hdr_ty = self.text_vcenter_y(3, card_y + 8.0);
            self.draw_overlay_text(3, inner_x + 8.0, card_hdr_ty, gold, sc, "CONTROLS AT A GLANCE");
            let col_w = (inner_w - 16.0) * 0.5;
            for (i, (key, desc)) in crate::game::help::HELP_CONTROLS.iter().enumerate() {
                let col = i / 6;
                let row = i % 6;
                let rx = inner_x + 8.0 + col as f32 * (col_w + 4.0);
                let ry = card_y + 15.5 + row as f32 * 12.4;
                let kw = (self.measure_ttf_text(3, key) + 8.0).max(34.0);
                let box_h = 11.2;
                self.draw_ui_box(
                    [rx, ry, kw, box_h],
                    [0.12, 0.10, 0.08, 0.95],
                    [0.54, 0.43, 0.26, 0.78],
                    sc,
                );
                let row_ty = self.text_vcenter_y(3, ry + box_h * 0.5);
                self.draw_overlay_text_centered(3, rx + kw * 0.5, row_ty, gold, sc, key);
                self.draw_overlay_text(3, rx + kw + 4.0, row_ty, body, sc, desc);
            }

            // Topic directory header & 2-column clickable links (exact match to gui::layout::hit_test_modern_help_quest)
            let hdr_y = ly + 135.0;
            let topics_hdr_ty = self.text_vcenter_y(3, hdr_y + 4.0);
            self.draw_overlay_text(
                3,
                inner_x + 2.0,
                topics_hdr_ty,
                gold,
                sc,
                "TOPICS  (CLICK TO OPEN)",
            );
            self.draw_hud_fill(inner_x, hdr_y + 9.5, inner_w, 1.0, [0.38, 0.31, 0.21, 0.68], sc);

            let topic_y0 = ly + 148.0;
            let row_h = if lh < 360.0 { 12.0 } else { 15.0 };
            let tcol_w = (lw - 40.0) * 0.5;
            for (idx, title) in crate::game::help::HELP_TOPIC_TITLES.iter().enumerate() {
                let col = idx / 12;
                let row = idx % 12;
                let tx = lx + 18.0 + col as f32 * (tcol_w + 4.0);
                let ty = topic_y0 + row as f32 * row_h;
                if ty + row_h > foot_y - 2.0 {
                    continue;
                }
                let hov = Self::point_in_rect(
                    self.hover_mx,
                    self.hover_my,
                    [tx - 2.0, ty - 1.0, tcol_w, row_h],
                );
                if hov {
                    self.draw_hud_fill(
                        tx - 2.0,
                        ty,
                        tcol_w - 2.0,
                        row_h - 1.0,
                        [0.22, 0.17, 0.10, 0.65],
                        sc,
                    );
                }
                let fg = if hov { link_hov } else { link };
                let bullet = if hov { ">" } else { "-" };
                self.draw_overlay_text(3, tx, ty + 1.0, if hov { gold } else { muted }, sc, bullet);
                self.draw_overlay_text(0, tx + 9.0, ty - 0.5, fg, sc, title);
            }
        } else {
            // Back to Index pill
            self.drawer_nav_btn(inner_x, ly + 39.0, 64.0, 18.0, "< Index", sc);
            let topic_name = crate::game::help::HELP_TOPIC_TITLES
                .get((page - 2) as usize)
                .copied()
                .unwrap_or("Help");
            self.draw_overlay_text_right(3, lx + lw - 16.0, ly + 44.0, muted, sc, topic_name);
            self.draw_hud_fill(inner_x, ly + 61.0, inner_w, 1.0, [0.36, 0.29, 0.20, 0.65], sc);

            let mut cy = ly + 68.0;
            let body_sc = [
                self.map_raw_lx(inner_x).max(0.0) as u32,
                self.map_raw_ly(ly + 64.0).max(0.0) as u32,
                ((self.map_raw_lx(inner_x + inner_w) - self.map_raw_lx(inner_x)).max(1.0)) as u32,
                ((self.map_raw_ly(foot_y - 6.0) - self.map_raw_ly(ly + 64.0)).max(1.0)) as u32,
            ];
            for &(heading, text) in crate::game::help::help_page_sections(page) {
                if cy >= foot_y - 18.0 {
                    break;
                }
                self.draw_overlay_text(2, inner_x, cy, gold, body_sc, heading);
                cy += 18.0;
                cy = self.draw_wrapped_text(
                    0,
                    inner_x,
                    cy,
                    inner_w - 2.0,
                    13.5,
                    body,
                    body_sc,
                    text,
                );
                cy += 10.0;
            }
        }

        // Footer pagination
        let pg_lbl = format!("{page} / 24");
        let pg_ty = self.text_vcenter_y(3, foot_y + 10.5);
        self.draw_overlay_text(3, inner_x + 2.0, pg_ty, muted, sc, &pg_lbl);
        self.drawer_nav_btn(lx + lw - 118.0, foot_y + 1.0, 50.0, 19.0, "Prev", sc);
        self.drawer_nav_btn(lx + lw - 64.0, foot_y + 1.0, 50.0, 19.0, "Next", sc);
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn draw_quest_drawer(
        &mut self,
        px0: i32,
        py0: i32,
        px1: i32,
        py1: i32,
        page: i32,
        x_offset: i32,
        y_offset: i32,
    ) {
        self.ensure_fonts();
        self.ensure_login_assets();
        let sc = self.full_viewport_scissor();
        let lx = (px0 + x_offset) as f32;
        let ly = (py0 + y_offset) as f32;
        let lw = (px1 - px0).max(160) as f32;
        let lh = (py1 - py0).max(160) as f32;

        self.draw_frosted_panel_hud([px0, py0, px1, py1], "Quest Log", [x_offset, y_offset]);
        self.drawer_close_btn(lx, ly, lw, sc);

        let inner_x = lx + 16.0;
        let inner_w = lw - 32.0;
        let foot_y = ly + lh - 34.0;
        let gold = [0.94, 0.80, 0.48, 1.0];
        let body = [0.85, 0.82, 0.76, 0.96];
        let muted = [0.66, 0.61, 0.52, 0.94];

        // Tabs: Quests | Shrines (forged iron 3-slice tabs with antique-gold active rail)
        let tab_y = ly + 37.0;
        let is_shrines = page == 10;
        let draw_tab = |r: &mut WgpuRenderer, x: f32, w: f32, label: &str, active: bool| {
            let hov = Self::point_in_rect(r.hover_mx, r.hover_my, [x, tab_y, w, 20.0]);
            if r.ui_button_iron.is_some() {
                let tint = if active {
                    [1.22, 1.10, 0.86, 1.0]
                } else if hov {
                    [1.06, 1.02, 0.94, 1.0]
                } else {
                    [0.72, 0.70, 0.66, 0.92]
                };
                r.draw_horiz_three_slice(
                    TexKey::UiButtonIron,
                    x,
                    tab_y,
                    w,
                    20.0,
                    32.0 / 384.0,
                    32.0 / 138.0,
                    tint,
                    sc,
                );
            } else {
                let bg = if active {
                    [0.14, 0.115, 0.085, 0.95]
                } else if hov {
                    [0.10, 0.09, 0.08, 0.88]
                } else {
                    [0.05, 0.046, 0.046, 0.78]
                };
                r.draw_hud_fill(x, tab_y, w, 20.0, bg, sc);
            }
            if active {
                r.draw_hud_fill(x + 3.0, tab_y + 18.0, w - 6.0, 2.0, [0.94, 0.76, 0.36, 0.98], sc);
            } else {
                r.draw_hud_fill(x, tab_y + 19.0, w, 1.0, [0.38, 0.30, 0.20, 0.62], sc);
            }
            let fg = if active {
                gold
            } else if hov {
                body
            } else {
                muted
            };
            let tab_ty = r.text_vcenter_y(1, tab_y + 10.0);
            r.draw_overlay_text_centered(1, x + w * 0.5, tab_ty, fg, sc, label);
        };
        draw_tab(self, lx + 16.0, 88.0, "Quests", !is_shrines);
        draw_tab(self, lx + 108.0, 104.0, "Shrines", is_shrines);
        self.draw_hud_fill(inner_x, tab_y + 20.0, inner_w, 1.0, [0.56, 0.45, 0.28, 0.72], sc);

        if is_shrines {
            let snap = crate::questlog::get_shrine_snapshot();
            let mut cy = ly + 65.0;
            let cont_lbl = format!("Continuity Shrine: {}", snap.continuity);
            self.draw_ui_box(
                [inner_x, cy, inner_w, 20.0],
                [0.08, 0.07, 0.06, 0.90],
                [0.48, 0.39, 0.24, 0.76],
                sc,
            );
            let cont_ty = self.text_vcenter_y(1, cy + 10.0);
            self.draw_overlay_text(1, inner_x + 10.0, cont_ty, gold, sc, &cont_lbl);
            cy += 26.0;

            for row in &snap.rows {
                if cy + 14.0 > foot_y - 34.0 {
                    break;
                }
                self.draw_overlay_text(0, inner_x + 4.0, cy, body, sc, row.label);
                let mut tx = inner_x + 104.0;
                if row.tokens.is_empty() {
                    self.draw_overlay_text(3, tx, cy + 1.5, muted, sc, "none available");
                } else {
                    for (tok, is_used) in &row.tokens {
                        let col = if *is_used { muted } else { gold };
                        self.draw_overlay_text(3, tx, cy + 1.5, col, sc, tok);
                        tx += self.measure_ttf_text(3, tok) + 7.0;
                        if tx > inner_x + inner_w - 14.0 {
                            break;
                        }
                    }
                }
                self.draw_hud_fill(
                    inner_x + 4.0,
                    cy + 13.0,
                    inner_w - 8.0,
                    1.0,
                    [0.22, 0.18, 0.14, 0.55],
                    sc,
                );
                cy += 15.0;
            }
            self.draw_hud_fill(inner_x, foot_y - 4.0, inner_w, 1.0, [0.46, 0.37, 0.24, 0.72], sc);
            let note_y = (cy + 4.0).min(foot_y - 32.0);
            self.draw_wrapped_text(
                3,
                inner_x + 2.0,
                note_y,
                inner_w - 4.0,
                11.0,
                muted,
                sc,
                "Shows unused shrines from solved dungeons below your current continuity value.",
            );
            self.draw_overlay_text(3, inner_x + 2.0, foot_y + 7.0, muted, sc, "Random Dungeon");
        } else {
            let snap = crate::questlog::get_quest_page_snapshot(page, MODERN_QUEST_CARDS_PER_PAGE);
            if snap.cards.is_empty() {
                let mid_y = ly + (lh - 60.0) * 0.5 + 10.0;
                let cx = lx + lw * 0.5;
                self.draw_overlay_text_centered(2, cx, mid_y, gold, sc, "No Active Quests");
                self.draw_overlay_text_centered(
                    0,
                    cx,
                    mid_y + 22.0,
                    muted,
                    sc,
                    "Speak with NPCs in town or open Help",
                );
                self.draw_overlay_text_centered(
                    0,
                    cx,
                    mid_y + 36.0,
                    muted,
                    sc,
                    "for your first adventure.",
                );
                self.draw_hud_fill(
                    inner_x,
                    foot_y - 4.0,
                    inner_w,
                    1.0,
                    [0.46, 0.37, 0.24, 0.52],
                    sc,
                );
            } else {
                let card_y0 = ly + 66.0;
                let card_h = 52.0;
                let card_gap = 6.0;
                for (i, card) in snap.cards.iter().enumerate() {
                    let cy = card_y0 + i as f32 * (card_h + card_gap);
                    if cy + card_h > foot_y - 4.0 {
                        break;
                    }
                    let card_hov = Self::point_in_rect(
                        self.hover_mx,
                        self.hover_my,
                        [inner_x, cy, inner_w, card_h],
                    );
                    let (seal_rim, seal_core, status_lbl) = if card.is_done {
                        ([0.78, 0.62, 0.32, 0.96], [0.94, 0.78, 0.42, 1.0], "Completed")
                    } else {
                        ([0.24, 0.66, 0.38, 0.96], [0.36, 0.88, 0.50, 1.0], "Active")
                    };
                    self.draw_ornate_frame(
                        [inner_x, cy, inner_w, card_h],
                        if card_hov {
                            [0.085, 0.072, 0.056, 0.94]
                        } else {
                            [0.056, 0.048, 0.042, 0.92]
                        },
                        if card_hov { [0.86, 0.70, 0.38, 0.88] } else { [0.48, 0.39, 0.25, 0.76] },
                        sc,
                    );
                    // Left engraved status ribbon + painted wax-seal quest emblem
                    self.draw_hud_fill(inner_x + 2.0, cy + 3.0, 2.5, card_h - 6.0, seal_rim, sc);
                    if self.hud_icons[HUD_ICON_QUEST_SEAL].is_some() {
                        let st = if card.is_done {
                            [1.06, 0.96, 0.76, 0.96]
                        } else {
                            [0.82, 1.12, 0.86, 1.0]
                        };
                        self.push_quad_px(
                            TexKey::HudIcon(HUD_ICON_QUEST_SEAL),
                            BlendKind::Alpha,
                            sc,
                            self.map_raw_lx(inner_x + 7.0),
                            self.map_raw_ly(cy + 6.0),
                            self.map_raw_lx(inner_x + 20.0),
                            self.map_raw_ly(cy + 19.0),
                            0.0,
                            0.0,
                            1.0,
                            1.0,
                            st,
                            [0.0, 0.0, 0.0, 0.0],
                        );
                    } else {
                        self.draw_hud_fill(inner_x + 9.0, cy + 9.5, 6.0, 6.0, seal_rim, sc);
                        self.draw_hud_fill(inner_x + 10.5, cy + 11.0, 3.0, 3.0, seal_core, sc);
                    }
                    self.draw_overlay_text(
                        1,
                        inner_x + 22.0,
                        cy + 6.5,
                        if card_hov { [1.0, 0.95, 0.78, 1.0] } else { [0.96, 0.91, 0.80, 1.0] },
                        sc,
                        &card.name,
                    );
                    let meta = format!("Given by {}  -  {}", card.giver, card.area);
                    self.draw_overlay_text(0, inner_x + 11.0, cy + 21.0, muted, sc, &meta);
                    // Subtle parchment rule above footer metadata
                    self.draw_hud_fill(
                        inner_x + 10.0,
                        cy + 34.0,
                        inner_w - 20.0,
                        1.0,
                        [0.52, 0.42, 0.26, 0.24],
                        sc,
                    );
                    let foot_txt = if card.repeatable {
                        let pl = if card.done == 1 { "" } else { "s" };
                        format!(
                            "{} time{} ({}% exp)  |  {}",
                            card.done, pl, card.exp_pct, status_lbl
                        )
                    } else {
                        format!("{} time (one-time)  |  {}", card.done, status_lbl)
                    };
                    self.draw_overlay_text(3, inner_x + 11.0, cy + 37.5, seal_core, sc, &foot_txt);

                    if card.can_reopen {
                        self.drawer_nav_btn(lx + lw - 82.0, cy + 7.0, 58.0, 18.0, "Re-Open", sc);
                    } else if card.is_xrepeat_done {
                        self.draw_overlay_text_right(
                            3,
                            lx + lw - 24.0,
                            cy + 11.0,
                            muted,
                            sc,
                            "Junk Item",
                        );
                    }
                }
                self.draw_hud_fill(
                    inner_x,
                    foot_y - 4.0,
                    inner_w,
                    1.0,
                    [0.46, 0.37, 0.24, 0.72],
                    sc,
                );
                if snap.total_pages > 1 {
                    let pg_lbl = format!("{page} / {}", snap.total_pages);
                    let pg_ty = self.text_vcenter_y(3, foot_y + 10.5);
                    self.draw_overlay_text(3, inner_x + 2.0, pg_ty, muted, sc, &pg_lbl);
                    self.drawer_nav_btn(lx + lw - 118.0, foot_y + 1.0, 50.0, 19.0, "Prev", sc);
                    self.drawer_nav_btn(lx + lw - 64.0, foot_y + 1.0, 50.0, 19.0, "Next", sc);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn draw_modern_skills_rows(
        &mut self,
        sx0: i32,
        sy0: i32,
        sx1: i32,
        _sy1: i32,
        x_offset: i32,
        y_offset: i32,
        rows: &[ModernSkillRow],
    ) {
        self.ensure_fonts();
        self.ensure_login_assets();
        let sc = self.full_viewport_scissor();
        let lx = (sx0 + x_offset) as f32;
        let ly = (sy0 + y_offset) as f32;
        let lw = (sx1 - sx0).max(160) as f32;
        let left_x = lx + 18.0;
        let text_x = left_x + 12.0;
        let right_x = lx + lw - 35.0;
        let bar_w = (right_x - text_x).max(40.0);
        let row_h = 16.0f32;
        let mut cy = ly + 40.0;
        let hm = (self.hover_mx, self.hover_my);
        let mut hovered_row: Option<(ModernSkillRow, f32)> = None;
        let mut stripe_idx = 0usize;

        for row in rows {
            if row.is_empty {
                // Engraved antique-bronze section divider with centered gold diamond
                let div_y = cy + 4.5;
                self.draw_hud_fill(text_x, div_y, bar_w, 1.0, [0.52, 0.42, 0.25, 0.56], sc);
                let dcx = (text_x + bar_w * 0.5).floor();
                self.draw_hud_fill(dcx - 1.5, div_y - 1.0, 3.0, 3.0, [0.86, 0.70, 0.36, 0.85], sc);
                cy += 9.0;
                stripe_idx = 0;
                continue;
            }
            let row_rect = [left_x - 3.0, cy - 1.0, lw - 38.0, row_h];
            let hov = Self::point_in_rect(hm.0, hm.1, row_rect);
            if hov && row.skill_id >= 0 {
                hovered_row = Some((row.clone(), cy + row_h * 0.5));
            }
            if row.is_selected || hov {
                self.draw_hud_fill(
                    row_rect[0],
                    row_rect[1],
                    row_rect[2],
                    row_rect[3],
                    if row.is_selected {
                        [0.24, 0.18, 0.10, 0.62]
                    } else {
                        [0.16, 0.13, 0.085, 0.48]
                    },
                    sc,
                );
                self.draw_hud_fill(
                    row_rect[0],
                    row_rect[1] + 1.0,
                    2.0,
                    row_rect[3] - 2.0,
                    [0.92, 0.76, 0.38, 0.92],
                    sc,
                );
            } else if stripe_idx % 2 == 1 {
                self.draw_hud_fill(
                    row_rect[0],
                    row_rect[1],
                    row_rect[2],
                    row_rect[3],
                    [0.08, 0.068, 0.054, 0.26],
                    sc,
                );
            }
            stripe_idx += 1;

            // Sculpted beveled raise gem (glowing emerald-gold when affordable)
            if row.has_pip {
                let pcx = left_x + 2.0;
                let pcy = cy + 6.0;
                if row.can_raise {
                    let rim = if row.is_selected || hov {
                        [0.98, 0.84, 0.44, 1.0]
                    } else {
                        [0.34, 0.68, 0.38, 0.96]
                    };
                    let core = if row.is_selected || hov {
                        [1.0, 0.92, 0.62, 1.0]
                    } else {
                        [0.26, 0.82, 0.44, 1.0]
                    };
                    self.draw_hud_fill(
                        pcx - 3.5,
                        pcy - 3.5,
                        7.0,
                        7.0,
                        [0.03, 0.025, 0.02, 0.92],
                        sc,
                    );
                    self.draw_hud_fill(pcx - 3.0, pcy - 3.0, 6.0, 6.0, rim, sc);
                    self.draw_hud_fill(pcx - 2.0, pcy - 2.0, 4.0, 4.0, core, sc);
                    self.draw_hud_fill(pcx - 1.5, pcy - 1.5, 1.5, 1.5, [1.0, 1.0, 0.92, 0.70], sc);
                } else {
                    self.draw_hud_fill(
                        pcx - 2.5,
                        pcy - 2.5,
                        5.0,
                        5.0,
                        [0.05, 0.04, 0.035, 0.85],
                        sc,
                    );
                    self.draw_hud_fill(
                        pcx - 1.5,
                        pcy - 1.5,
                        3.0,
                        3.0,
                        [0.30, 0.26, 0.22, 0.78],
                        sc,
                    );
                }
            }

            // Optional 11x11 painted spell emblem inline for magic/shout skills
            let mut label_x = text_x;
            if let Some(icon_idx) = skill_spell_icon_idx(row.skill_id)
                && self.spell_icons.get(icon_idx).and_then(|o| o.as_ref()).is_some()
            {
                let isz = 11.0f32;
                let iy = cy + 0.5;
                self.draw_ui_box(
                    [label_x - 0.5, iy - 0.5, isz + 1.0, isz + 1.0],
                    [0.03, 0.026, 0.024, 0.95],
                    [0.64, 0.52, 0.30, 0.82],
                    sc,
                );
                self.push_quad_px(
                    TexKey::SpellIcon(icon_idx),
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(label_x),
                    self.map_raw_ly(iy),
                    self.map_raw_lx(label_x + isz),
                    self.map_raw_ly(iy + isz),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    [1.0, 0.98, 0.95, 0.98],
                    [0.0, 0.0, 0.0, 0.0],
                );
                label_x += isz + 4.0;
            }

            // Medieval serif skill label
            let name_col = if row.is_selected || hov {
                [1.0, 0.94, 0.76, 1.0]
            } else if row.can_raise {
                [0.95, 0.90, 0.78, 1.0]
            } else {
                [0.84, 0.79, 0.70, 0.95]
            };
            self.draw_overlay_text(0, label_x, cy, name_col, sc, &row.name);

            // Tabular right-aligned stat (with ice-blue highlight on Magic Shield bonus!)
            if let (Some(pref), Some(sh)) = (&row.value_prefix, &row.shield_suffix) {
                self.draw_tabular_right(0, right_x, cy, name_col, sc, &row.value_text);
                let tail_w = self.measure_ttf_text(0, &row.value_text);
                let sh_right = right_x - tail_w;
                let sh_col = [0.64, 0.85, 1.0, 1.0];
                self.draw_tabular_right(0, sh_right, cy, sh_col, sc, sh);
                let sh_w = self.measure_ttf_text(0, sh);
                self.draw_tabular_right(0, sh_right - sh_w, cy, name_col, sc, pref);
            } else {
                self.draw_tabular_right(0, right_x, cy, name_col, sc, &row.value_text);
            }

            // Beveled 2.5px XP progress bar strictly BELOW text baseline
            if row.barsize > 0 {
                let by = cy + 12.2;
                self.draw_hud_fill(text_x, by, bar_w, 2.5, [0.06, 0.07, 0.10, 0.94], sc);
                let fw = ((row.barsize as f32 / 135.0) * bar_w).clamp(2.0, bar_w);
                let bar_col =
                    if row.can_raise { [0.86, 0.68, 0.28, 0.96] } else { [0.32, 0.62, 0.94, 0.94] };
                self.draw_hud_fill(text_x, by, fw, 2.5, bar_col, sc);
                self.draw_hud_fill(text_x, by, fw, 0.9, [1.0, 0.96, 0.88, 0.28], sc);
            } else if row.barsize < 0 {
                let by = cy + 12.2;
                self.draw_hud_fill(text_x, by, bar_w, 2.5, [0.14, 0.06, 0.06, 0.94], sc);
                let fw = (((-row.barsize) as f32 / 135.0) * bar_w).clamp(2.0, bar_w);
                self.draw_hud_fill(text_x + bar_w - fw, by, fw, 2.5, [0.84, 0.30, 0.28, 0.96], sc);
            }
            cy += row_h;
        }

        // Rich Dark-Fantasy Skill Hover Tooltip Card docked cleanly to the left of the Skills drawer
        if let Some((row, row_cy)) = hovered_row {
            let sid = row.skill_id as usize;
            let desc = crate::skill::skilldesc
                .get(sid)
                .copied()
                .filter(|d| !d.is_empty() && *d != "empty")
                .unwrap_or("Character attribute or combat proficiency.");
            let val_tag = if let (Some(p), Some(s)) = (&row.value_prefix, &row.shield_suffix) {
                format!("{p}{s}{}", row.value_text)
            } else {
                row.value_text.clone()
            };
            let (sub_txt, sub_col) = if row.raisecost > 0 {
                if row.can_raise {
                    (
                        format!("Next Raise: {} EXP  |  Ready to Train", row.raisecost),
                        [0.44, 0.90, 0.54, 0.98],
                    )
                } else {
                    (format!("Next Raise: {} EXP", row.raisecost), [0.86, 0.76, 0.52, 0.96])
                }
            } else {
                ("Derived Stat".to_string(), [0.76, 0.72, 0.64, 0.94])
            };
            let foot = if row.can_raise {
                Some((
                    "L-Click row to raise  |  R-Click for chat details",
                    [0.78, 0.74, 0.64, 0.90],
                ))
            } else {
                None
            };
            let tip_cx = (lx - 122.0).max(122.0);
            let tip_bottom = (row_cy + 46.0).clamp(96.0, self.log_h as f32 - 48.0);
            self.draw_rich_tooltip_card(
                &row.name,
                Some(&val_tag),
                Some((&sub_txt, sub_col)),
                desc,
                foot,
                if row.can_raise { [0.88, 0.72, 0.36, 0.95] } else { [0.64, 0.54, 0.34, 0.90] },
                tip_cx,
                tip_bottom,
                230.0,
                sc,
            );
        }
    }

    pub unsafe fn draw_modern_look_card(
        &mut self,
        name: &str,
        desc: &str,
        x_offset: i32,
        y_offset: i32,
    ) {
        self.ensure_fonts();
        self.ensure_login_assets();
        let sc = self.full_viewport_scissor();
        let px0 = 148;
        let py0 = 46;
        let px1 = 466;
        let py1 = 378;
        let lx = (px0 + x_offset) as f32;
        let ly = (py0 + y_offset) as f32;
        let lw = (px1 - px0) as f32;

        self.draw_frosted_panel_hud([px0, py0, px1, py1], "Inspect", [x_offset, y_offset]);
        self.drawer_close_btn(lx, ly, lw, sc);

        // Obsidian gothic arched portrait bay
        if self.ui_portrait_frame.is_some() {
            self.push_quad_px(
                TexKey::UiPortraitFrame,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(lx + 16.0),
                self.map_raw_ly(ly + 42.0),
                self.map_raw_lx(lx + 112.0),
                self.map_raw_ly(ly + 170.0),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ui_box(
                [lx + 16.0, ly + 42.0, 96.0, 128.0],
                [0.045, 0.042, 0.042, 0.92],
                [0.44, 0.36, 0.23, 0.78],
                sc,
            );
        }
        // Name + wrapped description shifted clear of wider gothic portrait niche
        self.draw_overlay_text(2, lx + 124.0, ly + 46.0, [0.96, 0.85, 0.54, 1.0], sc, name);
        self.draw_hud_fill(lx + 124.0, ly + 66.0, lw - 144.0, 1.0, [0.44, 0.36, 0.23, 0.65], sc);
        self.draw_wrapped_text(
            0,
            lx + 124.0,
            ly + 72.0,
            lw - 144.0,
            13.5,
            [0.86, 0.83, 0.77, 0.96],
            sc,
            desc,
        );
        // Equipment divider
        self.draw_overlay_text(
            3,
            lx + 20.0,
            ly + 178.0,
            [0.92, 0.78, 0.48, 0.96],
            sc,
            "EQUIPPED GEAR",
        );
        self.draw_hud_fill(lx + 20.0, ly + 189.0, lw - 40.0, 1.0, [0.44, 0.36, 0.23, 0.65], sc);
    }
}

#[derive(Clone, Debug)]
pub struct TeleportPin {
    pub x: i32,
    pub y: i32,
    pub state: u8, // 0 = locked, 1 = available, 2 = hovered, 3 = current mirror
    pub label: String,
    pub compact: bool, // true = mirror short label (M1..M26)
}

impl WgpuRenderer {
    pub unsafe fn draw_modern_tutor_hint(&mut self, raw_text: &str) {
        self.ensure_fonts();
        let sc = self.full_viewport_scissor();
        let normalized = raw_text.replace('$', "\n");
        let target_active = self.target_frame.active && self.target_frame.locked;
        let est_w =
            ((self.log_w - 320).clamp(420, 480).min((self.log_w - 16).max(200)) - 34) as f32;
        let wrapped = self.wrap_ttf_lines(0, &normalized, est_w.max(120.0));
        let line_count = wrapped.len().max(1);
        let [x0, y0, x1, y1] = crate::gui::layout::compute_modern_tutor_rect(
            self.log_w,
            self.log_h,
            target_active,
            line_count,
        );
        let (lx, ly, lw, lh) = (x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32);

        self.draw_hud_fill(lx + 2.0, ly + 3.0, lw, lh, [0.0, 0.0, 0.0, 0.45], sc);
        self.draw_ornate_frame(
            [lx, ly, lw, lh],
            [0.048, 0.042, 0.039, 0.94],
            [0.72, 0.58, 0.34, 0.88],
            sc,
        );

        // Micro forged HINT badge
        if self.ui_button_iron.is_some() {
            self.draw_horiz_three_slice(
                TexKey::UiButtonIron,
                lx + 12.0,
                ly + 5.5,
                38.0,
                14.0,
                32.0 / 384.0,
                32.0 / 138.0,
                [1.14, 1.04, 0.86, 1.0],
                sc,
            );
        } else {
            self.draw_ui_box(
                [lx + 12.0, ly + 6.0, 34.0, 12.0],
                [0.16, 0.13, 0.08, 0.95],
                [0.72, 0.56, 0.30, 0.88],
                sc,
            );
        }
        let hint_ty = self.text_vcenter_y(3, ly + 12.5);
        self.draw_overlay_text_centered(3, lx + 31.0, hint_ty, [0.98, 0.86, 0.54, 1.0], sc, "HINT");

        // Unified medieval [X] dismiss
        self.draw_close_button([lx + lw - 24.0, ly + 5.0, 16.0, 15.0], sc);

        let mut cy = ly + 24.0;
        let max_y = ly + lh - 6.0;
        for line in wrapped {
            if cy + 12.0 > max_y {
                break;
            }
            if !line.is_empty() {
                self.draw_overlay_text(0, lx + 14.0, cy, [0.85, 0.82, 0.76, 0.98], sc, &line);
            }
            cy += 14.0;
        }
    }

    pub unsafe fn draw_modern_color_toolbox(
        &mut self,
        cur_tab: i32,
        r: i32,
        g: i32,
        b: i32,
        paused: bool,
    ) {
        self.ensure_fonts();
        self.ensure_login_assets();
        let sc = self.full_viewport_scissor();
        let [px0, py0, px1, py1] =
            crate::gui::layout::compute_modern_color_rect(self.log_w, self.log_h);
        let (lx, ly, lw, lh) = (px0 as f32, py0 as f32, (px1 - px0) as f32, (py1 - py0) as f32);

        self.draw_frosted_panel_hud([px0, py0, px1, py1], "Character Colors", [0, 0]);
        self.drawer_close_btn(lx, ly, lw, sc);

        let gold = [0.94, 0.80, 0.48, 1.0];
        let body = [0.85, 0.82, 0.76, 0.96];
        let muted = [0.66, 0.61, 0.52, 0.94];

        // 3 segmented tabs: Shirt | Pants | Hair (using painted iron buttons)
        const TABS: [&str; 3] = ["Shirt", "Pants", "Hair"];
        for (i, label) in TABS.iter().enumerate() {
            let tx = lx + 16.0 + i as f32 * 53.0;
            let ty = ly + 44.0;
            let active = cur_tab == i as i32;
            let hov = Self::point_in_rect(self.hover_mx, self.hover_my, [tx, ty, 48.0, 22.0]);
            if self.ui_button_iron.is_some() {
                let tint = if active {
                    [1.22, 1.12, 0.92, 1.0]
                } else if hov {
                    [1.06, 1.02, 0.94, 1.0]
                } else {
                    [0.76, 0.74, 0.70, 0.94]
                };
                self.draw_horiz_three_slice(
                    TexKey::UiButtonIron,
                    tx,
                    ty,
                    48.0,
                    22.0,
                    32.0 / 384.0,
                    32.0 / 138.0,
                    tint,
                    sc,
                );
            } else {
                self.draw_ui_box(
                    [tx, ty, 48.0, 22.0],
                    [0.08, 0.07, 0.06, 0.92],
                    [0.46, 0.37, 0.24, 0.78],
                    sc,
                );
            }
            if active {
                self.draw_hud_fill(tx + 4.0, ty + 20.0, 40.0, 2.0, gold, sc);
            }
            let tab_ty = self.text_vcenter_y(1, ty + 11.0);
            self.draw_overlay_text_centered(
                1,
                tx + 24.0,
                tab_ty,
                if active { gold } else { muted },
                sc,
                label,
            );
        }

        // 3 horizontal RGB sliders (1..=31) over painted bar chrome
        let channels = [
            ("R", r.clamp(1, 31), [0.86, 0.20, 0.22, 0.96]),
            ("G", g.clamp(1, 31), [0.24, 0.78, 0.42, 0.96]),
            ("B", b.clamp(1, 31), [0.22, 0.55, 0.97, 0.96]),
        ];
        for (idx, (lbl, val, fill)) in channels.iter().enumerate() {
            let ry = ly + 82.0 + idx as f32 * 26.0;
            let row_ty = self.text_vcenter_y(1, ry + 7.5);
            self.draw_overlay_text(1, lx + 18.0, row_ty, *fill, sc, lbl);
            let track_x = lx + 34.0;
            let track_w = 116.0;
            let track_h = 13.0;
            if self.ui_bar_frame.is_some() {
                self.draw_hud_fill(
                    track_x + 2.0,
                    ry + 2.5,
                    track_w - 4.0,
                    track_h - 3.0,
                    [0.035, 0.032, 0.034, 0.94],
                    sc,
                );
                self.draw_bar_frame_three_slice(
                    track_x,
                    ry + 1.0,
                    track_w,
                    track_h,
                    [0.96, 0.92, 0.86, 0.98],
                    sc,
                );
            } else {
                self.draw_ui_box(
                    [track_x, ry + 1.0, track_w, track_h],
                    [0.04, 0.036, 0.038, 0.94],
                    [0.40, 0.33, 0.23, 0.78],
                    sc,
                );
            }
            let t = (*val - 1) as f32 / 30.0;
            let fw = (track_w - 6.0) * t;
            if fw > 0.5 {
                self.draw_hud_fill(track_x + 3.0, ry + 3.5, fw, track_h - 5.0, *fill, sc);
                self.draw_hud_fill(track_x + 3.0, ry + 3.5, fw, 1.5, [1.0, 1.0, 1.0, 0.24], sc);
            }
            let thumb_x = (track_x + 3.0 + fw - 3.5).clamp(track_x, track_x + track_w - 7.0);
            self.draw_hud_fill(thumb_x, ry - 0.5, 7.0, track_h + 3.0, [0.22, 0.16, 0.08, 0.96], sc);
            self.draw_hud_fill(
                thumb_x + 1.0,
                ry + 0.5,
                5.0,
                track_h + 1.0,
                [0.94, 0.78, 0.44, 1.0],
                sc,
            );
            self.draw_hud_fill(
                thumb_x + 1.5,
                ry + 1.0,
                2.0,
                track_h - 3.0,
                [1.0, 0.93, 0.72, 0.90],
                sc,
            );
            let val_s = format!("{val}");
            self.draw_tabular_right(1, lx + 174.0, row_ty, body, sc, &val_s);
        }

        // Active color swatch strip framed with bar chrome
        let sw_col = [
            r.clamp(1, 31) as f32 / 31.0,
            g.clamp(1, 31) as f32 / 31.0,
            b.clamp(1, 31) as f32 / 31.0,
            1.0,
        ];
        self.draw_ui_box(
            [lx + 16.0, ly + 162.0, 152.0, 16.0],
            sw_col,
            [0.68, 0.54, 0.30, 0.92],
            sc,
        );
        self.draw_hud_fill(lx + 17.0, ly + 163.0, 150.0, 3.0, [1.0, 1.0, 1.0, 0.18], sc);
        self.draw_overlay_text(
            3,
            lx + 16.0,
            ly + 184.0,
            muted,
            sc,
            "Matte 1-31  |  /col for glossy",
        );

        // Right column: painted gothic arched portrait niche (3:4 exact)
        let bay_x = lx + 184.0;
        let bay_y = ly + 42.0;
        let bay_w = 114.0;
        let bay_h = 148.0;
        if self.ui_portrait_frame.is_some() {
            self.push_quad_px(
                TexKey::UiPortraitFrame,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(bay_x),
                self.map_raw_ly(bay_y),
                self.map_raw_lx(bay_x + bay_w),
                self.map_raw_ly(bay_y + bay_h),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ui_box(
                [bay_x, bay_y, bay_w, bay_h],
                [0.04, 0.038, 0.040, 0.94],
                [0.46, 0.37, 0.24, 0.82],
                sc,
            );
        }
        // Rotate arrows below bay
        self.drawer_nav_btn(bay_x, ly + 192.0, 34.0, 17.0, "<", sc);
        let spin_ty = self.text_vcenter_y(3, ly + 200.5);
        self.draw_overlay_text_centered(
            3,
            bay_x + bay_w * 0.5,
            spin_ty,
            muted,
            sc,
            if paused { "Held" } else { "Spin" },
        );
        self.drawer_nav_btn(bay_x + bay_w - 34.0, ly + 192.0, 34.0, 17.0, ">", sc);

        // Footer divider + Cancel / Apply buttons
        let foot_y = ly + lh - 40.0;
        self.draw_hud_fill(lx + 16.0, foot_y - 6.0, lw - 32.0, 1.0, [0.46, 0.37, 0.24, 0.72], sc);
        self.drawer_nav_btn(lx + 16.0, foot_y, 76.0, 24.0, "Cancel", sc);
        self.draw_crimson_button(lx + lw - 96.0, foot_y, 80.0, 24.0, 1, "Apply", sc);
    }

    pub unsafe fn draw_modern_teleport_frame(&mut self, clan_offset: i32) {
        self.ensure_fonts();
        self.ensure_login_assets();
        let sc = self.full_viewport_scissor();
        let [px0, py0, px1, py1] =
            crate::gui::layout::compute_modern_teleport_rect(self.log_w, self.log_h);
        let (lx, ly, lw, lh) = (px0 as f32, py0 as f32, (px1 - px0) as f32, (py1 - py0) as f32);

        self.draw_frosted_panel_hud([px0, py0, px1, py1], "Teleport Network", [0, 0]);
        // Clan Page 1/2 toggle button left of [X]
        let clan_lbl = if clan_offset == 0 { "Clan 1/2" } else { "Clan 2/2" };
        self.drawer_nav_btn(lx + lw - 134.0, ly + 14.0, 92.0, 19.0, clan_lbl, sc);
        self.drawer_close_btn(lx, ly, lw, sc);

        // Painted dark-fantasy cartography background (520x320 exact)
        if self.ui_teleport_map.is_some() {
            self.push_quad_px(
                TexKey::UiTeleportMap,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(lx + 14.0),
                self.map_raw_ly(ly + 38.0),
                self.map_raw_lx(lx + 534.0),
                self.map_raw_ly(ly + 358.0),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ui_box(
                [lx + 13.0, ly + 37.0, 522.0, 322.0],
                [0.02, 0.02, 0.025, 0.96],
                [0.46, 0.37, 0.24, 0.82],
                sc,
            );
        }
        // Subtle ledger section headers in right charcoal-vellum panel
        let gold = [0.94, 0.80, 0.48, 0.98];
        let hdr_lbl = if clan_offset == 0 { "CLAN HALLS  (1-16)" } else { "CLAN HALLS  (17-31)" };
        self.draw_overlay_text(3, lx + 344.0, ly + 56.0, gold, sc, hdr_lbl);
        self.draw_hud_fill(lx + 344.0, ly + 67.0, 174.0, 1.0, [0.58, 0.46, 0.28, 0.58], sc);
        self.draw_overlay_text(3, lx + 344.0, ly + 186.0, gold, sc, "ICE & DUNGEONS");
        self.draw_hud_fill(lx + 344.0, ly + 197.0, 174.0, 1.0, [0.58, 0.46, 0.28, 0.58], sc);
        self.draw_overlay_text(3, lx + 344.0, ly + 276.0, gold, sc, "REALM MIRRORS");
        self.draw_hud_fill(lx + 344.0, ly + 287.0, 174.0, 1.0, [0.58, 0.46, 0.28, 0.58], sc);

        // Footer legend
        let fy = ly + lh - 24.0;
        self.draw_hud_fill(lx + 16.0, fy - 4.0, lw - 32.0, 1.0, [0.46, 0.37, 0.24, 0.72], sc);
        let muted = [0.72, 0.67, 0.58, 0.96];
        let items = [
            ([0.24, 0.78, 0.42, 1.0], "Available"),
            ([0.29, 0.27, 0.26, 1.0], "Locked"),
            ([0.94, 0.80, 0.48, 1.0], "Current Mirror"),
        ];
        let mut sx = lx + 128.0;
        let leg_ty = self.text_vcenter_y(3, fy + 7.5);
        for (col, label) in items {
            self.draw_hud_fill(sx, fy + 4.0, 7.0, 7.0, col, sc);
            self.draw_overlay_text(3, sx + 11.0, leg_ty, muted, sc, label);
            sx += self.measure_ttf_text(3, label) + 32.0;
        }
        self.draw_overlay_text(3, sx + 6.0, leg_ty, [0.58, 0.53, 0.46, 0.92], sc, "Esc to close");
    }

    pub unsafe fn draw_modern_teleport_pins(
        &mut self,
        map_x0: i32,
        map_y0: i32,
        pins: &[TeleportPin],
        hover_label: &str,
    ) {
        self.ensure_fonts();
        let sc = self.full_viewport_scissor();
        let t = self.start_time.elapsed().as_secs_f32();
        for p in pins {
            let cx = (map_x0 + p.x) as f32;
            let cy = (map_y0 + p.y) as f32;
            let (outer, inner, sz) = match p.state {
                2 => ([1.0, 1.0, 1.0, 1.0], [0.34, 0.92, 0.54, 1.0], 11.0), // Hovered
                3 => {
                    let pulse = 0.78 + 0.22 * (t * 4.5).sin();
                    ([0.98, 0.82 * pulse, 0.36, 1.0], [0.94, 0.76, 0.32, 1.0], 10.0)
                }
                1 => ([0.05, 0.08, 0.06, 0.95], [0.24, 0.78, 0.42, 0.98], 9.0), // Available
                _ => ([0.04, 0.04, 0.04, 0.85], [0.29, 0.27, 0.26, 0.88], 7.0), // Locked
            };
            let hs = sz * 0.5;
            self.draw_hud_fill(cx - hs, cy - hs, sz, sz, outer, sc);
            self.draw_hud_fill(cx - hs + 1.5, cy - hs + 1.5, sz - 3.0, sz - 3.0, inner, sc);
            if !p.label.is_empty() {
                let col = match p.state {
                    2 => [1.0, 0.95, 0.78, 1.0],
                    3 => [0.98, 0.84, 0.44, 1.0],
                    1 => [0.90, 0.88, 0.80, 0.96],
                    _ => [0.58, 0.54, 0.48, 0.76],
                };
                let tx = cx + if p.compact { 6.0 } else { 7.0 };
                let ty = self.text_vcenter_y(3, cy);
                self.draw_overlay_text(3, tx, ty, col, sc, &p.label);
            }
        }
        if !hover_label.is_empty() {
            let tw = self.measure_ttf_text(0, hover_label) + 20.0;
            let tx = (self.hover_mx - tw * 0.5).clamp(8.0, (self.log_w as f32 - tw - 8.0).max(8.0));
            let ty = (self.hover_my - 26.0).clamp(8.0, (self.log_h as f32 - 24.0).max(8.0));
            self.draw_hud_fill(tx + 1.0, ty + 2.0, tw, 19.0, [0.0, 0.0, 0.0, 0.48], sc);
            self.draw_ornate_frame(
                [tx, ty, tw, 19.0],
                [0.032, 0.028, 0.030, 0.95],
                [0.76, 0.61, 0.34, 0.90],
                sc,
            );
            let h_ty = self.text_vcenter_y(0, ty + 9.5);
            self.draw_overlay_text_centered(
                0,
                tx + tw * 0.5,
                h_ty,
                [0.97, 0.91, 0.76, 1.0],
                sc,
                hover_label,
            );
        }
    }
}

type MeasuredTooltipCard = (f32, f32, Vec<String>, Vec<String>, Vec<(String, f32)>);

impl WgpuRenderer {
    fn measure_tooltip_card(
        &mut self,
        data: &crate::gui::tooltip::ItemTooltipData,
        badge: Option<&str>,
        deltas: Option<&[(String, f32)]>,
    ) -> MeasuredTooltipCard {
        let pad_x = 12.0f32;
        let max_w = 246.0f32;
        let inner_max = max_w - pad_x * 2.0;

        let mut content_w = self.measure_ttf_text(2, &data.title);
        if let Some(b) = badge {
            content_w = content_w.max(self.measure_ttf_text(3, b));
        }
        let mut desc_lines: Vec<String> = Vec::new();
        for d in &data.desc {
            for l in self.wrap_ttf_lines(0, d, inner_max) {
                content_w = content_w.max(self.measure_ttf_text(0, &l));
                desc_lines.push(l);
            }
        }
        for m in &data.modifiers {
            content_w = content_w.max(self.measure_ttf_text(1, m));
        }
        let mut delta_lines: Vec<(String, f32)> = Vec::new();
        if let Some(ds) = deltas {
            for (name, diff) in ds.iter().take(6) {
                let s = crate::gui::tooltip::format_stat_delta(name, *diff);
                content_w = content_w.max(self.measure_ttf_text(1, &s));
                delta_lines.push((s, *diff));
            }
        }
        for (r, _) in &data.requirements {
            content_w = content_w.max(self.measure_ttf_text(0, r));
        }
        let mut tag_lines: Vec<String> = Vec::new();
        for tg in &data.tags {
            for l in self.wrap_ttf_lines(3, tg, inner_max) {
                content_w = content_w.max(self.measure_ttf_text(3, &l));
                tag_lines.push(l);
            }
        }

        let card_w = (content_w + pad_x * 2.0 + 4.0).clamp(156.0, max_w).round();
        let mut card_h = 10.0 + 18.0 + 6.0; // top pad + title + bottom pad
        if badge.is_some() {
            card_h += 13.0;
        }
        if !desc_lines.is_empty() {
            card_h += 4.0 + desc_lines.len() as f32 * 13.0;
        }
        if !data.modifiers.is_empty() {
            card_h += 8.0 + 12.0 + data.modifiers.len() as f32 * 13.0;
        }
        if !delta_lines.is_empty() {
            card_h += 8.0 + 12.0 + delta_lines.len() as f32 * 12.5;
        }
        if !data.requirements.is_empty() {
            card_h += 8.0 + 12.0 + data.requirements.len() as f32 * 13.0;
        }
        if !tag_lines.is_empty() {
            card_h += 7.0 + tag_lines.len() as f32 * 11.5;
        }
        if data.price > 0 {
            card_h += 9.0 + 16.0;
        }
        card_h += 4.0;
        (card_w, card_h, desc_lines, tag_lines, delta_lines)
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_tooltip_card(
        &mut self,
        data: &crate::gui::tooltip::ItemTooltipData,
        badge: Option<&str>,
        desc_lines: &[String],
        tag_lines: &[String],
        delta_lines: &[(String, f32)],
        tx: f32,
        ty: f32,
        card_w: f32,
        card_h: f32,
        sc: [u32; 4],
    ) {
        let pad_x = 12.0f32;
        let (title_col, rim_col) = match data.tier {
            4 => ([0.92, 0.66, 1.0, 1.0], [0.78, 0.44, 0.96, 0.98]), // Runed / Mythic
            2 => ([0.99, 0.85, 0.44, 1.0], [0.84, 0.67, 0.30, 0.96]), // Silvered / Gilded
            3 => ([0.48, 0.90, 0.60, 1.0], [0.34, 0.72, 0.46, 0.92]), // Quest
            1 => ([0.58, 0.84, 1.0, 1.0], [0.42, 0.66, 0.88, 0.92]), // Modded / Magic
            _ => ([0.96, 0.91, 0.80, 1.0], [0.64, 0.52, 0.32, 0.92]), // Standard
        };

        self.draw_hud_fill(tx + 3.0, ty + 4.0, card_w, card_h, [0.0, 0.0, 0.0, 0.62], sc);
        self.draw_ornate_frame([tx, ty, card_w, card_h], [0.042, 0.037, 0.036, 0.97], rim_col, sc);
        self.draw_hud_fill(tx + 4.0, ty + 2.0, card_w - 8.0, 1.5, rim_col, sc);
        self.draw_hud_fill(
            tx + 2.0,
            ty + 2.0,
            card_w - 4.0,
            if badge.is_some() { 36.0 } else { 24.0 },
            [title_col[0] * 0.14, title_col[1] * 0.12, title_col[2] * 0.10, 0.35],
            sc,
        );

        let ix = tx + pad_x;
        let iw = card_w - pad_x * 2.0;
        let mut cy = ty + 9.0;

        if let Some(b) = badge {
            self.draw_overlay_text(3, ix, cy, [0.86, 0.78, 0.56, 0.94], sc, b);
            cy += 13.0;
        }

        self.draw_overlay_text(2, ix, cy, title_col, sc, &data.title);
        cy += 19.0;

        if !desc_lines.is_empty() {
            cy += 2.0;
            for l in desc_lines {
                self.draw_overlay_text(0, ix, cy, [0.81, 0.77, 0.68, 0.96], sc, l);
                cy += 13.0;
            }
        }

        if !data.modifiers.is_empty() {
            cy += 4.0;
            self.draw_hud_fill(ix, cy, iw, 1.0, [0.46, 0.37, 0.24, 0.62], sc);
            cy += 4.0;
            self.draw_overlay_text(3, ix, cy, [0.90, 0.76, 0.46, 0.92], sc, "MODIFIERS");
            cy += 12.0;
            for m in &data.modifiers {
                self.draw_overlay_text(1, ix, cy, [0.54, 0.86, 0.98, 1.0], sc, m);
                cy += 13.0;
            }
        }

        if !delta_lines.is_empty() {
            cy += 4.0;
            self.draw_hud_fill(ix, cy, iw, 1.0, [0.46, 0.37, 0.24, 0.62], sc);
            cy += 4.0;
            self.draw_overlay_text(3, ix, cy, [0.92, 0.80, 0.50, 0.94], sc, "VS EQUIPPED");
            cy += 12.0;
            for (line, diff) in delta_lines {
                let col = if *diff >= 0.0 {
                    [0.44, 0.94, 0.56, 1.0] // Upgrade (emerald)
                } else {
                    [0.98, 0.42, 0.38, 1.0] // Downgrade (crimson)
                };
                self.draw_overlay_text(1, ix, cy, col, sc, line);
                cy += 12.5;
            }
        }

        if !data.requirements.is_empty() {
            cy += 4.0;
            self.draw_hud_fill(ix, cy, iw, 1.0, [0.46, 0.37, 0.24, 0.62], sc);
            cy += 4.0;
            self.draw_overlay_text(3, ix, cy, [0.90, 0.76, 0.46, 0.92], sc, "REQUIREMENTS");
            cy += 12.0;
            for (r, unmet) in &data.requirements {
                let col = if *unmet { [0.95, 0.38, 0.36, 1.0] } else { [0.72, 0.78, 0.66, 0.94] };
                self.draw_overlay_text(0, ix, cy, col, sc, r);
                cy += 13.0;
            }
        }

        if !tag_lines.is_empty() {
            cy += 3.0;
            self.draw_hud_fill(ix, cy, iw, 1.0, [0.36, 0.30, 0.20, 0.50], sc);
            cy += 4.0;
            for l in tag_lines {
                self.draw_overlay_text(3, ix, cy, [0.68, 0.63, 0.54, 0.94], sc, l);
                cy += 11.5;
            }
        }

        if data.price > 0 {
            cy += 4.0;
            self.draw_hud_fill(ix, cy, iw, 1.0, [0.46, 0.37, 0.24, 0.66], sc);
            cy += 5.0;
            let price_s = if data.price > 99 {
                format!("{}.{:02}G", data.price / 100, data.price % 100)
            } else {
                format!("{}s", data.price)
            };
            self.draw_overlay_text(3, ix, cy + 1.5, [0.68, 0.62, 0.52, 0.94], sc, "VALUE");
            self.draw_hud_fill(
                ix + iw - self.measure_ttf_text(1, &price_s) - 12.0,
                cy + 2.5,
                7.0,
                7.0,
                [0.95, 0.77, 0.28, 1.0],
                sc,
            );
            self.draw_hud_fill(
                ix + iw - self.measure_ttf_text(1, &price_s) - 10.0,
                cy + 4.0,
                3.0,
                3.0,
                [1.0, 0.94, 0.64, 1.0],
                sc,
            );
            self.draw_overlay_text_right(1, ix + iw, cy, [0.98, 0.85, 0.44, 1.0], sc, &price_s);
        }
    }

    pub unsafe fn draw_item_tooltip(
        &mut self,
        data: &crate::gui::tooltip::ItemTooltipData,
        anchor_x: f32,
        anchor_y: f32,
    ) {
        self.ensure_fonts();
        self.ensure_login_assets();
        let sc = self.full_viewport_scissor();
        let deltas_slice = data.equipped_compare.as_deref().map(|c| c.deltas.as_slice());
        let (card_w, card_h, desc_lines, tag_lines, delta_lines) =
            self.measure_tooltip_card(data, None, deltas_slice);

        let lw = self.log_w as f32;
        let lh = self.log_h as f32;
        let tx = if anchor_x + 18.0 + card_w <= lw - 8.0 {
            anchor_x + 18.0
        } else {
            (anchor_x - card_w - 18.0).max(8.0)
        }
        .clamp(8.0, (lw - card_w - 8.0).max(8.0))
        .floor();
        let ty = (anchor_y - 16.0).clamp(8.0, (lh - card_h - 8.0).max(8.0)).floor();

        self.draw_tooltip_card(
            data,
            None,
            &desc_lines,
            &tag_lines,
            &delta_lines,
            tx,
            ty,
            card_w,
            card_h,
            sc,
        );

        if let Some(cmp) = data.equipped_compare.as_deref() {
            let badge = format!("EQUIPPED ({})", cmp.slot_label.to_ascii_uppercase());
            let (eq_w, eq_h, eq_desc, eq_tags, _) =
                self.measure_tooltip_card(&cmp.equipped, Some(&badge), None);
            let gap = 8.0;
            // Place equipped card beside the primary card on whichever side has more viewport room.
            let eq_x = if tx - gap - eq_w >= 8.0 {
                tx - gap - eq_w
            } else if tx + card_w + gap + eq_w <= lw - 8.0 {
                tx + card_w + gap
            } else {
                (tx - gap - eq_w).max(8.0)
            }
            .floor();
            let eq_y = ty.clamp(8.0, (lh - eq_h - 8.0).max(8.0)).floor();
            self.draw_tooltip_card(
                &cmp.equipped,
                Some(&badge),
                &eq_desc,
                &eq_tags,
                &[],
                eq_x,
                eq_y,
                eq_w,
                eq_h,
                sc,
            );
        }
    }
}
