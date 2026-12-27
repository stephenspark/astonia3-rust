//! Reusable UI drawing primitives, 9-slice frames, vital globes/bars, and text helpers.

use crate::renderer::*;

impl WgpuRenderer {
    pub(super) fn draw_frosted_box(
        &mut self,
        rect: [f32; 4],
        rgba: [f32; 4],
        border: [f32; 4],
        sc: [u32; 4],
    ) {
        let [lx, ly, lw, lh] = rect;
        let px0 = self.map_raw_lx(lx);
        let py0 = self.map_raw_ly(ly);
        let px1 = self.map_raw_lx(lx + lw);
        let py1 = self.map_raw_ly(ly + lh);
        let mode = if self.tuning.frosted_ui && self.world_batch_end > 0 { 8.0 } else { 0.0 };
        self.push_quad_px(
            TexKey::White,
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
            rgba,
            [0.0, mode, 0.0, 0.0],
        );

        let t = 1.0;
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px0,
            py0,
            px1,
            py0 + t,
            0.0,
            0.0,
            1.0,
            1.0,
            border,
            [0.0, 0.0, 0.0, 0.0],
        );
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px0,
            py1 - t,
            px1,
            py1,
            0.0,
            0.0,
            1.0,
            1.0,
            border,
            [0.0, 0.0, 0.0, 0.0],
        );
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px0,
            py0,
            px0 + t,
            py1,
            0.0,
            0.0,
            1.0,
            1.0,
            border,
            [0.0, 0.0, 0.0, 0.0],
        );
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px1 - t,
            py0,
            px1,
            py1,
            0.0,
            0.0,
            1.0,
            1.0,
            border,
            [0.0, 0.0, 0.0, 0.0],
        );
    }

    /// Horizontal 3-slice renderer so brass end caps & rivets never stretch on wide/narrow buttons & strips.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_horiz_three_slice(
        &mut self,
        tex: TexKey,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        cap_uv: f32,
        cap_aspect: f32,
        tint: [f32; 4],
        sc: [u32; 4],
    ) {
        let cap_w = (lh * cap_aspect).min(lw * 0.42);
        let xs = [lx, lx + cap_w, lx + lw - cap_w, lx + lw];
        let us = [0.0, cap_uv, 1.0 - cap_uv, 1.0];
        let py0 = self.map_raw_ly(ly);
        let py1 = self.map_raw_ly(ly + lh);
        if py1 <= py0 {
            return;
        }
        for col in 0..3 {
            let px0 = self.map_raw_lx(xs[col]);
            let px1 = self.map_raw_lx(xs[col + 1]);
            if px1 <= px0 {
                continue;
            }
            self.push_quad_px(
                tex,
                BlendKind::Alpha,
                sc,
                px0,
                py0,
                px1,
                py1,
                us[col],
                0.0,
                us[col + 1],
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
        }
    }

    /// True 9-slice renderer for `ui_drawer_panel.png` (504x1097) so corner gold filigree,
    /// riveted iron rails, and the inner gold pinstripe keep identical unstretched thickness
    /// on every drawer size (Bag, Skills, Container, Help, Quest, and F12).
    pub(super) unsafe fn draw_drawer_nine_slice(
        &mut self,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        sc: [u32; 4],
    ) {
        const TEX_W: f32 = 504.0;
        const TEX_H: f32 = 1097.0;
        const SLICE_X: f32 = 128.0;
        const SLICE_Y: f32 = 132.0;
        const BORDER_SCALE: f32 = 0.25;

        let cw = (SLICE_X * BORDER_SCALE).min(lw * 0.45);
        let ch = (SLICE_Y * BORDER_SCALE).min(lh * 0.45);
        let u1 = SLICE_X / TEX_W;
        let u2 = (TEX_W - SLICE_X) / TEX_W;
        let v1 = SLICE_Y / TEX_H;
        let v2 = (TEX_H - SLICE_Y) / TEX_H;

        let xs = [lx, lx + cw, lx + lw - cw, lx + lw];
        let ys = [ly, ly + ch, ly + lh - ch, ly + lh];
        let us = [0.0, u1, u2, 1.0];
        let vs = [0.0, v1, v2, 1.0];

        self.draw_hud_fill(lx + 2.0, ly + 4.0, lw, lh, [0.0, 0.0, 0.0, 0.48], sc);
        for row in 0..3 {
            let py0 = self.map_raw_ly(ys[row]);
            let py1 = self.map_raw_ly(ys[row + 1]);
            if py1 <= py0 {
                continue;
            }
            for col in 0..3 {
                let px0 = self.map_raw_lx(xs[col]);
                let px1 = self.map_raw_lx(xs[col + 1]);
                if px1 <= px0 {
                    continue;
                }
                self.push_quad_px(
                    TexKey::UiDrawerPanel,
                    BlendKind::Alpha,
                    sc,
                    px0,
                    py0,
                    px1,
                    py1,
                    us[col],
                    vs[row],
                    us[col + 1],
                    vs[row + 1],
                    [1.0, 1.0, 1.0, 0.99],
                    [0.0, 0.0, 0.0, 0.0],
                );
            }
        }
    }

    pub(super) fn draw_ui_box(
        &mut self,
        rect: [f32; 4],
        rgba: [f32; 4],
        border: [f32; 4],
        sc: [u32; 4],
    ) {
        let [lx, ly, lw, lh] = rect;
        let px0 = self.map_raw_lx(lx);
        let py0 = self.map_raw_ly(ly);
        let px1 = self.map_raw_lx(lx + lw);
        let py1 = self.map_raw_ly(ly + lh);
        self.push_quad_px(
            TexKey::White,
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
            rgba,
            [0.0, 0.0, 0.0, 0.0],
        );

        let t = 1.0;
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px0,
            py0,
            px1,
            py0 + t,
            0.0,
            0.0,
            1.0,
            1.0,
            border,
            [0.0, 0.0, 0.0, 0.0],
        );
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px0,
            py1 - t,
            px1,
            py1,
            0.0,
            0.0,
            1.0,
            1.0,
            border,
            [0.0, 0.0, 0.0, 0.0],
        );
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px0,
            py0,
            px0 + t,
            py1,
            0.0,
            0.0,
            1.0,
            1.0,
            border,
            [0.0, 0.0, 0.0, 0.0],
        );
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px1 - t,
            py0,
            px1,
            py1,
            0.0,
            0.0,
            1.0,
            1.0,
            border,
            [0.0, 0.0, 0.0, 0.0],
        );
    }

    pub(super) fn measure_ttf_text(&self, font_idx: usize, text: &str) -> f32 {
        let slot = &self.ttf_fonts[font_idx.min(3)];
        let fscale = slot.logical_h / slot.raster_px.max(1) as f32;
        let mut w = 0.0f32;
        for b in text.bytes() {
            if (32..127).contains(&b) {
                let g = slot.glyphs[b as usize];
                if g.valid {
                    w += g.adv_x * fscale;
                }
            }
        }
        w
    }

    pub(super) fn wrap_ttf_lines(&self, font_idx: usize, text: &str, max_w: f32) -> Vec<String> {
        let mut out = Vec::new();
        for para in text.split('\n') {
            if para.trim().is_empty() {
                out.push(String::new());
                continue;
            }
            let mut cur = String::new();
            for word in para.split_whitespace() {
                let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
                if !cur.is_empty() && self.measure_ttf_text(font_idx, &cand) > max_w {
                    out.push(cur);
                    cur = word.to_string();
                } else {
                    cur = cand;
                }
            }
            if !cur.is_empty() {
                out.push(cur);
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw_wrapped_text(
        &mut self,
        font_idx: usize,
        lx: f32,
        mut ly: f32,
        max_w: f32,
        line_h: f32,
        color: [f32; 4],
        sc: [u32; 4],
        text: &str,
    ) -> f32 {
        for line in self.wrap_ttf_lines(font_idx, text, max_w) {
            if !line.is_empty() {
                self.draw_overlay_text(font_idx, lx, ly, color, sc, &line);
            }
            ly += line_h;
        }
        ly
    }

    /// Right-aligned fixed-advance numeric draw so live stats/gold never jitter horizontally.
    pub(super) unsafe fn draw_tabular_right(
        &mut self,
        font_idx: usize,
        right_x: f32,
        ly: f32,
        color: [f32; 4],
        sc: [u32; 4],
        text: &str,
    ) {
        let idx = font_idx.min(3);
        let items: Vec<(u8, f32, f32)> = {
            let slot = &self.ttf_fonts[idx];
            let fscale = slot.logical_h / slot.raster_px.max(1) as f32;
            let digit_w = (b'0'..=b'9')
                .map(|d| {
                    let g = slot.glyphs[d as usize];
                    if g.valid {
                        g.adv_x * fscale
                    } else {
                        6.0
                    }
                })
                .fold(0.0f32, f32::max);
            text.bytes()
                .map(|b: u8| {
                    let g_adv = if (32..127).contains(&b) {
                        let g = slot.glyphs[b as usize];
                        if g.valid {
                            g.adv_x * fscale
                        } else {
                            digit_w * 0.6
                        }
                    } else {
                        0.0
                    };
                    let adv = if b.is_ascii_digit() { digit_w } else { g_adv };
                    (b, adv, g_adv)
                })
                .collect()
        };
        let total_w: f32 = items.iter().map(|it| it.1).sum();
        let mut cx = (right_x - total_w).floor();
        let sh = [0.0, 0.0, 0.0, (color[3] * 0.88).clamp(0.0, 0.92)];
        for (b, adv, gw) in items {
            if (33..127).contains(&b) {
                let ch = [b];
                if let Ok(s) = std::str::from_utf8(&ch) {
                    let ox = cx + (adv - gw) * 0.5;
                    self.draw_ui_ttf_run(idx, ox + 0.9, ly + 1.0, sh, sc, s);
                    self.draw_ui_ttf_run(idx, ox, ly, color, sc, s);
                }
            }
            cx += adv;
        }
    }

    /// Returns the exact logical Y coordinate for `draw_overlay_text*` so that the measured
    /// ink vertical midpoint of capital letters/digits lands dead-center on `center_y`.
    /// Accounts for the `-1.5` baseline shift in `draw_ui_ttf_run`.
    #[inline]
    pub(super) fn text_vcenter_y(&self, font_idx: usize, center_y: f32) -> f32 {
        let slot = &self.ttf_fonts[font_idx.min(3)];
        let mid_offset = slot.cap_top_logical + slot.cap_h_logical * 0.5 - 1.5;
        (center_y - mid_offset).round()
    }

    /// Returns the exact logical Y coordinate for `draw_login_text*` so that the measured
    /// ink vertical midpoint of capital letters/digits lands dead-center on `center_y`.
    #[inline]
    pub(super) fn login_text_vcenter_y(&self, font_idx: usize, scale: f32, center_y: f32) -> f32 {
        let slot = &self.login_fonts[font_idx.min(1)];
        let mid_offset = (slot.cap_top_logical + slot.cap_h_logical * 0.5) * scale;
        (center_y - mid_offset).round()
    }

    pub(super) unsafe fn draw_overlay_text(
        &mut self,
        font_idx: usize,
        lx: f32,
        ly: f32,
        color: [f32; 4],
        sc: [u32; 4],
        text: &str,
    ) {
        // Always render Modern HUD, F12 menu, Target Frame & Chat with crisp proportional TrueType + shadow
        let sh = [0.0, 0.0, 0.0, (color[3] * 0.88).clamp(0.0, 0.92)];
        self.draw_ui_ttf_run(font_idx, lx + 0.9, ly + 1.0, sh, sc, text);
        self.draw_ui_ttf_run(font_idx, lx, ly, color, sc, text);
    }

    pub(super) unsafe fn draw_overlay_text_centered(
        &mut self,
        font_idx: usize,
        cx: f32,
        ly: f32,
        color: [f32; 4],
        sc: [u32; 4],
        text: &str,
    ) {
        let tw = self.measure_ttf_text(font_idx, text);
        self.draw_overlay_text(font_idx, (cx - tw * 0.5).floor(), ly, color, sc, text);
    }

    pub(super) unsafe fn draw_overlay_text_right(
        &mut self,
        font_idx: usize,
        right_x: f32,
        ly: f32,
        color: [f32; 4],
        sc: [u32; 4],
        text: &str,
    ) {
        let tw = self.measure_ttf_text(font_idx, text);
        self.draw_overlay_text(font_idx, (right_x - tw).floor(), ly, color, sc, text);
    }

    /// Dark-fantasy world text with crisp 8-way obsidian ink outline + grounding shadow so floating
    /// character names read effortlessly over bright stone, torches, and foliage without clunky boxes.
    pub(super) unsafe fn draw_outlined_text(
        &mut self,
        font_idx: usize,
        lx: f32,
        ly: f32,
        color: [f32; 4],
        sc: [u32; 4],
        text: &str,
    ) {
        let a = color[3].clamp(0.0, 1.0);
        let sh = [0.02, 0.015, 0.012, 0.65 * a];
        let ink = [0.03, 0.022, 0.018, 0.94 * a];
        // Grounding drop shadow
        self.draw_ui_ttf_run(font_idx, lx + 1.0, ly + 1.6, sh, sc, text);
        // 4 cardinal + 4 diagonal ink outline passes
        for (ox, oy) in [
            (-0.95, 0.0),
            (0.95, 0.0),
            (0.0, -0.95),
            (0.0, 0.95),
            (-0.7, -0.7),
            (0.7, -0.7),
            (-0.7, 0.7),
            (0.7, 0.7),
        ] {
            self.draw_ui_ttf_run(font_idx, lx + ox, ly + oy, ink, sc, text);
        }
        self.draw_ui_ttf_run(font_idx, lx, ly, color, sc, text);
    }

    /// Rich dark-fantasy RPG hover tooltip card (smoked-obsidian parchment, tarnished-bronze double
    /// bezel, corner rivets, antique-gold serif title, right-aligned badge, etched rule, wrapped body).
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw_rich_tooltip_card(
        &mut self,
        title: &str,
        right_tag: Option<&str>,
        subtitle: Option<(&str, [f32; 4])>,
        body: &str,
        footer: Option<(&str, [f32; 4])>,
        accent: [f32; 4],
        anchor_cx: f32,
        anchor_bottom_y: f32,
        max_w: f32,
        sc: [u32; 4],
    ) {
        let pad_x = 10.0f32;
        let pad_y = 7.0f32;
        let inner_max = (max_w - pad_x * 2.0).max(120.0);
        let body_lines =
            if body.is_empty() { Vec::new() } else { self.wrap_ttf_lines(0, body, inner_max) };
        let title_w = self.measure_ttf_text(1, title)
            + right_tag.map(|t| self.measure_ttf_text(3, t) + 14.0).unwrap_or(0.0);
        let sub_w = subtitle.map(|(s, _)| self.measure_ttf_text(3, s)).unwrap_or(0.0);
        let foot_w = footer.map(|(f, _)| self.measure_ttf_text(3, f)).unwrap_or(0.0);
        let body_w = body_lines.iter().map(|l| self.measure_ttf_text(0, l)).fold(0.0f32, f32::max);
        let card_w = (title_w.max(sub_w).max(foot_w).max(body_w) + pad_x * 2.0).clamp(132.0, max_w);

        let mut card_h = pad_y * 2.0 + 14.0; // title
        if subtitle.is_some() {
            card_h += 12.0;
        }
        if !body_lines.is_empty() {
            card_h += 6.0 + body_lines.len() as f32 * 13.0;
        }
        if footer.is_some() {
            card_h += 14.0;
        }

        let tx = (anchor_cx - card_w * 0.5)
            .clamp(8.0, (self.log_w as f32 - card_w - 8.0).max(8.0))
            .floor();
        let ty = (anchor_bottom_y - card_h)
            .clamp(8.0, (self.log_h as f32 - card_h - 8.0).max(8.0))
            .floor();

        // Deep drop shadow + ornate parchment-obsidian frame
        self.draw_hud_fill(tx + 2.0, ty + 3.0, card_w, card_h, [0.0, 0.0, 0.0, 0.56], sc);
        self.draw_ornate_frame(
            [tx, ty, card_w, card_h],
            [0.036, 0.031, 0.028, 0.96],
            [accent[0] * 0.88, accent[1] * 0.84, accent[2] * 0.78, 0.92],
            sc,
        );
        // Subtle warm top glow wash under title
        self.draw_hud_fill(
            tx + 2.0,
            ty + 2.0,
            card_w - 4.0,
            18.0,
            [accent[0] * 0.24, accent[1] * 0.20, accent[2] * 0.14, 0.28],
            sc,
        );

        let mut cy = ty + pad_y;
        self.draw_overlay_text(1, tx + pad_x, cy, [0.98, 0.90, 0.62, 1.0], sc, title);
        if let Some(tag) = right_tag {
            self.draw_overlay_text_right(
                3,
                tx + card_w - pad_x,
                cy + 1.5,
                [0.86, 0.76, 0.52, 0.94],
                sc,
                tag,
            );
        }
        cy += 14.0;

        if let Some((sub, scol)) = subtitle {
            self.draw_overlay_text(3, tx + pad_x, cy, scol, sc, sub);
            cy += 12.0;
        }

        if !body_lines.is_empty() {
            // Etched bronze divider with centered diamond
            let div_y = cy + 1.0;
            self.draw_hud_fill(
                tx + pad_x,
                div_y,
                card_w - pad_x * 2.0,
                1.0,
                [accent[0] * 0.75, accent[1] * 0.68, accent[2] * 0.48, 0.42],
                sc,
            );
            let dcx = (tx + card_w * 0.5).floor();
            self.draw_hud_fill(dcx - 1.5, div_y - 1.0, 3.0, 3.0, accent, sc);
            cy += 6.0;
            for line in &body_lines {
                if !line.is_empty() {
                    self.draw_overlay_text(0, tx + pad_x, cy, [0.89, 0.86, 0.79, 0.98], sc, line);
                }
                cy += 13.0;
            }
        }

        if let Some((foot, fcol)) = footer {
            cy += 2.0;
            self.draw_overlay_text(3, tx + pad_x, cy, fcol, sc, foot);
        }
    }

    /// True 3-slice renderer for `ui_bar_frame.png` (640x96) so pointed bronze end-caps
    /// maintain identical proportions on wide Endurance bars, Cast bars, Companion bars, and sliders.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_bar_frame_three_slice(
        &mut self,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        tint: [f32; 4],
        sc: [u32; 4],
    ) {
        self.draw_horiz_three_slice(
            TexKey::UiBarFrame,
            lx,
            ly,
            lw,
            lh,
            68.0 / 640.0,
            68.0 / 96.0,
            tint,
            sc,
        );
    }

    /// True 9-slice renderer for `ui_card_bezel.png` (384x512) over a smoked-obsidian backdrop.
    /// Keeps the forged wrought-iron rails & ornate bronze corner filigree crisp at every panel size.
    pub(super) unsafe fn draw_card_bezel_nine_slice(
        &mut self,
        rect: [f32; 4],
        bg: [f32; 4],
        tint: [f32; 4],
        sc: [u32; 4],
    ) {
        const TEX_W: f32 = 384.0;
        const TEX_H: f32 = 512.0;
        const SLICE: f32 = 72.0;
        const BORDER_SCALE: f32 = 0.22;

        let [lx, ly, lw, lh] = rect;
        let a = bg[3].clamp(0.0, 1.0);
        self.draw_hud_fill(lx + 1.5, ly + 3.0, lw, lh, [0.0, 0.0, 0.0, 0.46 * a], sc);
        // Dark obsidian interior inset 2px so nothing pokes outside the carved iron rim
        self.draw_frosted_box(
            [lx + 2.0, ly + 2.0, (lw - 4.0).max(2.0), (lh - 4.0).max(2.0)],
            bg,
            [0.02, 0.018, 0.016, 0.55 * a],
            sc,
        );

        let cw = (SLICE * BORDER_SCALE).min(lw * 0.44);
        let ch = (SLICE * BORDER_SCALE).min(lh * 0.44);
        let u1 = SLICE / TEX_W;
        let u2 = (TEX_W - SLICE) / TEX_W;
        let v1 = SLICE / TEX_H;
        let v2 = (TEX_H - SLICE) / TEX_H;

        let xs = [lx, lx + cw, lx + lw - cw, lx + lw];
        let ys = [ly, ly + ch, ly + lh - ch, ly + lh];
        let us = [0.0, u1, u2, 1.0];
        let vs = [0.0, v1, v2, 1.0];

        for row in 0..3 {
            let py0 = self.map_raw_ly(ys[row]);
            let py1 = self.map_raw_ly(ys[row + 1]);
            if py1 <= py0 {
                continue;
            }
            for col in 0..3 {
                let px0 = self.map_raw_lx(xs[col]);
                let px1 = self.map_raw_lx(xs[col + 1]);
                if px1 <= px0 {
                    continue;
                }
                self.push_quad_px(
                    TexKey::UiCardBezel,
                    BlendKind::Alpha,
                    sc,
                    px0,
                    py0,
                    px1,
                    py1,
                    us[col],
                    vs[row],
                    us[col + 1],
                    vs[row + 1],
                    tint,
                    [0.0, 0.0, 0.0, 0.0],
                );
            }
        }
    }

    /// Unified forged crimson danger/destructive button (`ui_button_crimson.png` 3-slice).
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw_crimson_button(
        &mut self,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        font_idx: usize,
        label: &str,
        sc: [u32; 4],
    ) {
        let hovered = self.hover_mx >= lx
            && self.hover_mx <= lx + lw
            && self.hover_my >= ly
            && self.hover_my <= ly + lh;
        if self.ui_button_crimson.is_some() {
            let tint = if hovered { [1.18, 1.06, 1.04, 1.0] } else { [0.96, 0.94, 0.94, 0.98] };
            self.draw_horiz_three_slice(
                TexKey::UiButtonCrimson,
                lx,
                ly,
                lw,
                lh,
                38.0 / 512.0,
                38.0 / 123.0,
                tint,
                sc,
            );
        } else {
            self.draw_ui_box(
                [lx, ly, lw, lh],
                if hovered { [0.36, 0.12, 0.12, 0.96] } else { [0.24, 0.09, 0.10, 0.94] },
                if hovered { [0.95, 0.48, 0.44, 0.98] } else { [0.76, 0.34, 0.34, 0.90] },
                sc,
            );
        }
        let ty = self.text_vcenter_y(font_idx, ly + lh * 0.5);
        self.draw_overlay_text_centered(
            font_idx,
            lx + lw * 0.5,
            ty,
            if hovered { [1.0, 0.96, 0.92, 1.0] } else { [0.96, 0.88, 0.84, 0.98] },
            sc,
            label,
        );
    }

    /// Unified forged medieval `[X]` close button rendered with `ui_slot_well.png` (and crimson hover).
    pub(super) unsafe fn draw_close_button(&mut self, rect: [f32; 4], sc: [u32; 4]) {
        let [bx, by, bw, bh] = rect;
        let hov = Self::point_in_rect(self.hover_mx, self.hover_my, rect);
        if self.ui_slot_well.is_some() {
            let tint = if hov { [1.28, 0.62, 0.54, 1.0] } else { [0.94, 0.90, 0.84, 0.98] };
            self.push_quad_px(
                TexKey::UiSlotWell,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(bx),
                self.map_raw_ly(by),
                self.map_raw_lx(bx + bw),
                self.map_raw_ly(by + bh),
                0.0,
                0.0,
                1.0,
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
            if hov {
                self.draw_hud_fill(
                    bx + 2.0,
                    by + 2.0,
                    (bw - 4.0).max(2.0),
                    (bh - 4.0).max(2.0),
                    [0.52, 0.12, 0.12, 0.58],
                    sc,
                );
            }
        } else {
            self.draw_ui_box(
                rect,
                if hov { [0.36, 0.14, 0.14, 0.96] } else { [0.10, 0.08, 0.075, 0.88] },
                if hov { [0.92, 0.54, 0.42, 0.96] } else { [0.56, 0.46, 0.30, 0.82] },
                sc,
            );
        }
        let xy = self.text_vcenter_y(3, by + bh * 0.5);
        self.draw_overlay_text_centered(
            3,
            bx + bw * 0.5,
            xy,
            if hov { [1.0, 0.94, 0.88, 1.0] } else { [0.90, 0.82, 0.64, 0.98] },
            sc,
            "X",
        );
    }

    /// Draw a painted icon seated cleanly inside a forged `ui_slot_well.png` iron socket.
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw_icon_socket(
        &mut self,
        rect: [f32; 4],
        tex: Option<TexKey>,
        inset: f32,
        icon_tint: [f32; 4],
        border_accent: Option<[f32; 4]>,
        sc: [u32; 4],
    ) {
        let [lx, ly, lw, lh] = rect;
        if self.ui_slot_well.is_some() {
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
                [0.98, 0.95, 0.90, 0.98],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ui_box(rect, [0.05, 0.045, 0.04, 0.95], [0.54, 0.44, 0.28, 0.85], sc);
        }
        if let Some(tk) = tex {
            let ix = lx + inset;
            let iy = ly + inset;
            let iw = (lw - inset * 2.0).max(4.0);
            let ih = (lh - inset * 2.0).max(4.0);
            self.push_quad_px(
                tk,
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
        }
        if let Some(bdr) = border_accent {
            self.draw_hud_fill(lx, ly, lw, 1.0, bdr, sc);
            self.draw_hud_fill(lx, ly + lh - 1.0, lw, 1.0, bdr, sc);
            self.draw_hud_fill(lx, ly, 1.0, lh, bdr, sc);
            self.draw_hud_fill(lx + lw - 1.0, ly, 1.0, lh, bdr, sc);
        }
    }

    /// Sleek smoked-obsidian & muted antique-bronze panel frame.
    /// Automatically uses the illustrated 9-slice `ui_card_bezel.png` when loaded so every
    /// tooltip, dialogue plaque, quest tracker, and popover shares one forged-iron HUD language.
    pub(super) unsafe fn draw_ornate_frame(
        &mut self,
        rect: [f32; 4],
        bg: [f32; 4],
        accent: [f32; 4],
        sc: [u32; 4],
    ) {
        if self.ui_card_bezel.is_some() && rect[2] >= 28.0 && rect[3] >= 22.0 {
            let a = accent[3].clamp(0.0, 1.0);
            let tint = [
                (0.76 + accent[0] * 0.34).min(1.18),
                (0.76 + accent[1] * 0.32).min(1.16),
                (0.74 + accent[2] * 0.30).min(1.14),
                (0.78 + 0.22 * a).min(1.0) * bg[3].clamp(0.25, 1.0).min(1.0),
            ];
            self.draw_card_bezel_nine_slice(rect, bg, tint, sc);
            return;
        }
        let [lx, ly, lw, lh] = rect;
        let a = bg[3].clamp(0.0, 1.0);
        // Soft ambient drop shadow
        self.draw_hud_fill(lx + 1.0, ly + 2.5, lw, lh, [0.0, 0.0, 0.0, 0.42 * a], sc);
        // Smoked-obsidian body with ultra-subtle outer dark rim
        self.draw_frosted_box([lx, ly, lw, lh], bg, [0.02, 0.02, 0.02, 0.72 * a], sc);
        // Subtle top-to-bottom lighting gradient (very quiet glass sheen, dark base)
        self.draw_hud_fill(
            lx + 1.0,
            ly + 1.0,
            lw - 2.0,
            (lh * 0.45).min(26.0),
            [1.0, 0.96, 0.88, 0.035 * a],
            sc,
        );
        self.draw_hud_fill(lx + 1.0, ly + lh - 12.0, lw - 2.0, 11.0, [0.0, 0.0, 0.0, 0.16 * a], sc);

        // Clean 1px muted-bronze hairline border inset by 1px
        let bx = lx + 1.0;
        let by = ly + 1.0;
        let bw = (lw - 2.0).max(2.0);
        let bh = (lh - 2.0).max(2.0);
        let side = [accent[0] * 0.75, accent[1] * 0.75, accent[2] * 0.75, accent[3] * 0.50];
        let bot = [accent[0] * 0.55, accent[1] * 0.55, accent[2] * 0.55, accent[3] * 0.42];
        let top = [accent[0], accent[1], accent[2], accent[3] * 0.65];
        self.draw_hud_fill(bx, by, bw, 1.0, top, sc);
        self.draw_hud_fill(bx, by + bh - 1.0, bw, 1.0, bot, sc);
        self.draw_hud_fill(bx, by, 1.0, bh, side, sc);
        self.draw_hud_fill(bx + bw - 1.0, by, 1.0, bh, side, sc);

        // Subtle 1px highlight glint at the top edge
        self.draw_hud_fill(
            bx + 8.0,
            by + 1.0,
            (bw - 16.0).max(0.0),
            1.0,
            [1.0, 0.95, 0.84, 0.06 * a],
            sc,
        );

        // Refined 4px bronze corner ticks (delicate, never chunky)
        let tick = 4.0f32.min(lw * 0.12).min(lh * 0.25);
        let hi = [
            (accent[0] * 1.18).min(1.0),
            (accent[1] * 1.15).min(1.0),
            (accent[2] * 1.10).min(1.0),
            accent[3] * 0.85,
        ];
        self.draw_hud_fill(bx, by, tick, 1.0, hi, sc);
        self.draw_hud_fill(bx, by, 1.0, tick, hi, sc);
        self.draw_hud_fill(bx + bw - tick, by, tick, 1.0, hi, sc);
        self.draw_hud_fill(bx + bw - 1.0, by, 1.0, tick, hi, sc);
        self.draw_hud_fill(bx, by + bh - 1.0, tick, 1.0, top, sc);
        self.draw_hud_fill(bx, by + bh - tick, 1.0, tick, top, sc);
        self.draw_hud_fill(bx + bw - tick, by + bh - 1.0, tick, 1.0, top, sc);
        self.draw_hud_fill(bx + bw - 1.0, by + bh - tick, 1.0, tick, top, sc);
    }

    /// Refined dark-slate interactive button with soft hover illumination, active amber underline,
    /// and crisp optional glowing indicator dot.
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw_ornate_button(
        &mut self,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        active: bool,
        accent: [f32; 4],
        pip: Option<[f32; 4]>,
        label: &str,
        sc: [u32; 4],
    ) {
        let hovered = self.hover_mx >= lx
            && self.hover_mx <= lx + lw
            && self.hover_my >= ly
            && self.hover_my <= ly + lh;
        let bg = if active {
            if hovered {
                [0.18, 0.145, 0.095, 0.96]
            } else {
                [0.14, 0.115, 0.08, 0.94]
            }
        } else if hovered {
            [0.14, 0.125, 0.11, 0.94]
        } else {
            [0.075, 0.070, 0.068, 0.90]
        };
        let bdr = if active {
            [0.78, 0.62, 0.34, 0.90]
        } else if hovered {
            [
                (accent[0] * 1.1).min(1.0),
                (accent[1] * 1.1).min(1.0),
                (accent[2] * 1.1).min(1.0),
                0.78,
            ]
        } else {
            [accent[0] * 0.70, accent[1] * 0.70, accent[2] * 0.70, 0.42]
        };

        if self.ui_button_iron.is_some() {
            let tint = if active {
                if hovered {
                    [1.26, 1.14, 0.90, 1.0]
                } else {
                    [1.14, 1.02, 0.80, 1.0]
                }
            } else if hovered {
                [1.14, 1.08, 0.98, 1.0]
            } else {
                [0.86, 0.84, 0.80, 0.96]
            };
            self.draw_horiz_three_slice(
                TexKey::UiButtonIron,
                lx,
                ly,
                lw,
                lh,
                32.0 / 384.0,
                32.0 / 138.0,
                tint,
                sc,
            );
            if active {
                self.draw_hud_fill(
                    lx + 4.0,
                    ly + lh - 2.0,
                    (lw - 8.0).max(2.0),
                    1.5,
                    [0.95, 0.74, 0.32, 0.96],
                    sc,
                );
            }
        } else {
            self.draw_ui_box([lx, ly, lw, lh], bg, bdr, sc);
            self.draw_hud_fill(
                lx + 1.0,
                ly + 1.0,
                lw - 2.0,
                (lh * 0.42).min(9.0),
                [1.0, 0.96, 0.88, if hovered || active { 0.07 } else { 0.03 }],
                sc,
            );
            if active {
                // Clean amber bottom indicator line for active state
                self.draw_hud_fill(
                    lx + 4.0,
                    ly + lh - 2.0,
                    (lw - 8.0).max(2.0),
                    1.5,
                    [0.92, 0.72, 0.32, 0.95],
                    sc,
                );
            }
        }

        let txt_col =
            if active || hovered { [0.98, 0.94, 0.84, 1.0] } else { [0.82, 0.78, 0.72, 0.95] };
        let ty = self.text_vcenter_y(0, ly + lh * 0.5);
        if let Some(pcol) = pip {
            self.draw_hud_fill(lx + 7.0, ly + lh * 0.5 - 2.0, 4.0, 4.0, pcol, sc);
            self.draw_overlay_text_centered(0, lx + lw * 0.5 + 3.5, ty, txt_col, sc, label);
        } else {
            self.draw_overlay_text_centered(0, lx + lw * 0.5, ty, txt_col, sc, label);
        }
    }

    /// Rich dark-fantasy glass-tube vital bar with muted jewel gradient & subtle shield sheen.
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw_vital_bar(
        &mut self,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        frac: f32,
        shield_frac: f32,
        trough: [f32; 4],
        core: [f32; 4],
        rim: [f32; 4],
        label: &str,
        sc: [u32; 4],
    ) {
        // Recessed obsidian trough + jewel liquid fill
        self.draw_hud_fill(lx + 1.0, ly + 1.0, lw - 2.0, lh - 2.0, trough, sc);
        self.draw_hud_fill(lx + 1.0, ly + 1.0, lw - 2.0, 2.5, [0.0, 0.0, 0.0, 0.48], sc);

        let fill_w = ((lw - 4.0) * frac.clamp(0.0, 1.0)).max(0.0);
        if fill_w > 0.5 {
            let deep = [core[0] * 0.46, core[1] * 0.46, core[2] * 0.46, core[3]];
            let mid = [core[0] * 0.86, core[1] * 0.86, core[2] * 0.86, core[3]];
            let sheen = [
                (core[0] * 1.18).min(1.0),
                (core[1] * 1.18).min(1.0),
                (core[2] * 1.18).min(1.0),
                core[3],
            ];
            self.draw_hud_fill(lx + 2.0, ly + 2.0, fill_w, lh - 4.0, deep, sc);
            self.draw_hud_fill(lx + 2.0, ly + 2.0, fill_w, (lh - 4.0) * 0.62, mid, sc);
            self.draw_hud_fill(lx + 2.0, ly + 2.0, fill_w, (lh - 4.0) * 0.28, sheen, sc);
            self.draw_hud_fill(lx + 2.0, ly + 2.0, fill_w, 1.0, [1.0, 0.96, 0.90, 0.22], sc);
        }

        // Translucent ice-cyan Magic Shield overlay along top rim
        if shield_frac > 0.01 {
            let sw = (lw - 4.0) * shield_frac.clamp(0.0, 1.0);
            self.draw_hud_fill(lx + 2.0, ly + 2.0, sw, 3.0, [0.42, 0.82, 0.98, 0.86], sc);
            self.draw_hud_fill(lx + 2.0, ly + 2.0, sw, 1.0, [0.82, 0.96, 1.0, 0.80], sc);
        }

        if self.ui_bar_frame.is_some() {
            // 3-sliced antique-bronze & wrought-iron bezel cutout so pointed end-caps never stretch
            self.draw_bar_frame_three_slice(
                lx - 4.0,
                ly - 2.0,
                lw + 8.0,
                lh + 4.0,
                [1.0, 1.0, 1.0, 0.98],
                sc,
            );
        } else {
            self.draw_ui_box(
                [lx, ly, lw, lh],
                [0.0, 0.0, 0.0, 0.0],
                [rim[0], rim[1], rim[2], rim[3] * 0.55],
                sc,
            );
        }

        let label_font = if lh <= 14.5 { 3 } else { 0 };
        let ty = self.text_vcenter_y(label_font, ly + lh * 0.5);
        self.draw_overlay_text_centered(
            label_font,
            lx + lw * 0.5,
            ty,
            [0.98, 0.94, 0.86, 1.0],
            sc,
            label,
        );
    }

    /// 9-slice renderer for `ui_action_bar.png` (1024x221, exact dark groove at 114px L/R, 50px top, 51px bot).
    pub(super) unsafe fn draw_action_bar_nine_slice(
        &mut self,
        ax: f32,
        ay: f32,
        aw: f32,
        ah: f32,
        sc: [u32; 4],
    ) {
        const TEX_W: f32 = 1024.0;
        const TEX_H: f32 = 221.0;
        const INSET_X: f32 = 114.0;
        const INSET_TOP: f32 = 50.0;
        const INSET_BOT: f32 = 51.0;
        const SLICE_X: f32 = 132.0;
        const SLICE_Y: f32 = 58.0;
        const BORDER_SCALE: f32 = 0.34;

        let fx = ax - INSET_X * BORDER_SCALE;
        let fy = ay - INSET_TOP * BORDER_SCALE;
        let fw = aw + INSET_X * 2.0 * BORDER_SCALE;
        let fh = ah + (INSET_TOP + INSET_BOT) * BORDER_SCALE;

        let cw = (SLICE_X * BORDER_SCALE).min(fw * 0.45);
        let ch = (SLICE_Y * BORDER_SCALE).min(fh * 0.45);
        let u1 = SLICE_X / TEX_W;
        let u2 = (TEX_W - SLICE_X) / TEX_W;
        let v1 = SLICE_Y / TEX_H;
        let v2 = (TEX_H - SLICE_Y) / TEX_H;

        let xs = [fx, fx + cw, fx + fw - cw, fx + fw];
        let ys = [fy, fy + ch, fy + fh - ch, fy + fh];
        let us = [0.0, u1, u2, 1.0];
        let vs = [0.0, v1, v2, 1.0];

        self.draw_hud_fill(ax, ay + 4.0, aw, ah, [0.0, 0.0, 0.0, 0.46], sc);
        for row in 0..3 {
            let py0 = self.map_raw_ly(ys[row]);
            let py1 = self.map_raw_ly(ys[row + 1]);
            if py1 <= py0 {
                continue;
            }
            for col in 0..3 {
                let px0 = self.map_raw_lx(xs[col]);
                let px1 = self.map_raw_lx(xs[col + 1]);
                if px1 <= px0 {
                    continue;
                }
                self.push_quad_px(
                    TexKey::UiActionBar,
                    BlendKind::Alpha,
                    sc,
                    px0,
                    py0,
                    px1,
                    py1,
                    us[col],
                    vs[row],
                    us[col + 1],
                    vs[row + 1],
                    [1.0, 1.0, 1.0, 1.0],
                    [0.0, 0.0, 0.0, 0.0],
                );
            }
        }
    }

    /// 9-slice renderer for `ui_login_panel.png` (768x1075, exact inner groove at 91px L/R, 116px top, 93px bot)
    /// with a 5-segment top rail so the centered gothic arch crest stays crisp and unstretched.
    pub(super) unsafe fn draw_login_panel_nine_slice(
        &mut self,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        sc: [u32; 4],
    ) {
        const TEX_W: f32 = 768.0;
        const TEX_H: f32 = 1075.0;
        const INSET_X: f32 = 91.0;
        const INSET_TOP: f32 = 116.0;
        const INSET_BOT: f32 = 93.0;
        const SLICE_X: f32 = 128.0;
        const SLICE_TOP: f32 = 132.0;
        const SLICE_BOT: f32 = 112.0;
        const CREST_X0: f32 = 240.0;
        const CREST_X1: f32 = 528.0;
        const BORDER_SCALE: f32 = 0.36;

        let fx = lx - INSET_X * BORDER_SCALE;
        let fy = ly - INSET_TOP * BORDER_SCALE;
        let fw = lw + INSET_X * 2.0 * BORDER_SCALE;
        let fh = lh + (INSET_TOP + INSET_BOT) * BORDER_SCALE;

        let cw = (SLICE_X * BORDER_SCALE).min(fw * 0.40);
        let ct = (SLICE_TOP * BORDER_SCALE).min(fh * 0.35);
        let cb = (SLICE_BOT * BORDER_SCALE).min(fh * 0.35);

        let u1 = SLICE_X / TEX_W;
        let u2 = (TEX_W - SLICE_X) / TEX_W;
        let uc0 = CREST_X0 / TEX_W;
        let uc1 = CREST_X1 / TEX_W;
        let v1 = SLICE_TOP / TEX_H;
        let v2 = (TEX_H - SLICE_BOT) / TEX_H;

        self.draw_hud_fill(fx + 10.0, fy + 16.0, fw - 20.0, fh - 16.0, [0.0, 0.0, 0.0, 0.56], sc);

        // Top row: 5 segments keeping the gothic arch crest at exact aspect ratio
        let crest_w = ((CREST_X1 - CREST_X0) * BORDER_SCALE).min((fw - cw * 2.0).max(0.0));
        let crest_x0 = fx + (fw - crest_w) * 0.5;
        let crest_x1 = crest_x0 + crest_w;
        let top_xs = [fx, fx + cw, crest_x0, crest_x1, fx + fw - cw, fx + fw];
        let top_us = [0.0, u1, uc0, uc1, u2, 1.0];
        let py0_t = self.map_raw_ly(fy);
        let py1_t = self.map_raw_ly(fy + ct);
        for col in 0..5 {
            let px0 = self.map_raw_lx(top_xs[col]);
            let px1 = self.map_raw_lx(top_xs[col + 1]);
            if px1 <= px0 {
                continue;
            }
            self.push_quad_px(
                TexKey::UiLoginPanel,
                BlendKind::Alpha,
                sc,
                px0,
                py0_t,
                px1,
                py1_t,
                top_us[col],
                0.0,
                top_us[col + 1],
                v1,
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        }

        // Middle & bottom rows: standard 3-column slice
        let xs = [fx, fx + cw, fx + fw - cw, fx + fw];
        let ys = [fy + ct, fy + fh - cb, fy + fh];
        let us = [0.0, u1, u2, 1.0];
        let vs = [v1, v2, 1.0];
        for row in 0..2 {
            let py0 = self.map_raw_ly(ys[row]);
            let py1 = self.map_raw_ly(ys[row + 1]);
            if py1 <= py0 {
                continue;
            }
            for col in 0..3 {
                let px0 = self.map_raw_lx(xs[col]);
                let px1 = self.map_raw_lx(xs[col + 1]);
                if px1 <= px0 {
                    continue;
                }
                self.push_quad_px(
                    TexKey::UiLoginPanel,
                    BlendKind::Alpha,
                    sc,
                    px0,
                    py0,
                    px1,
                    py1,
                    us[col],
                    vs[row],
                    us[col + 1],
                    vs[row + 1],
                    [1.0, 1.0, 1.0, 1.0],
                    [0.0, 0.0, 0.0, 0.0],
                );
            }
        }
    }

    /// Classic ARPG circular glass vital orb (Ruby HP or Sapphire MP) with live scene-sampled
    /// Snell's-law refraction, chromatic dispersion, sloshing liquid caustics, and Fresnel rim,
    /// framed exactly inside `ui_globe_frame.png` (measured hole radius = 0.290 * outer_sz).
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw_vital_globe(
        &mut self,
        cx: f32,
        cy: f32,
        outer_sz: f32,
        frac: f32,
        shield_frac: f32,
        liq_rgb: [f32; 3],
        orb_seed: f32,
        title: &str,
        val_lbl: &str,
        sc: [u32; 4],
    ) {
        let r = outer_sz * 0.298;
        let use_refract = self.world_batch_end > 0 && crate::render_cfg().shader_mode > 0;
        let blend = if use_refract { BlendKind::Refract } else { BlendKind::Alpha };
        self.push_quad_px(
            TexKey::White,
            blend,
            sc,
            self.map_raw_lx(cx - r),
            self.map_raw_ly(cy - r),
            self.map_raw_lx(cx + r),
            self.map_raw_ly(cy + r),
            0.0,
            0.0,
            1.0,
            1.0,
            [liq_rgb[0], liq_rgb[1], liq_rgb[2], 1.0],
            [frac.clamp(0.0, 1.0), 9.0, shield_frac.clamp(0.0, 1.0), orb_seed],
        );

        // Ornate Gothic wrought-iron & gold filigree globe bezel
        if self.ui_globe_frame.is_some() {
            let half = outer_sz * 0.5;
            self.push_quad_px(
                TexKey::UiGlobeFrame,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(cx - half),
                self.map_raw_ly(cy - half),
                self.map_raw_lx(cx + half),
                self.map_raw_ly(cy + half),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        }

        // Crisp single-shadow text optically centered inside the glass sphere
        let t_y = self.text_vcenter_y(0, cy - 6.0);
        let v_y = self.text_vcenter_y(0, cy + 6.5);
        self.draw_overlay_text_centered(0, cx, t_y, [0.98, 0.90, 0.72, 0.98], sc, title);
        self.draw_overlay_text_centered(0, cx, v_y, [1.0, 0.99, 0.95, 1.0], sc, val_lbl);
    }

    pub(super) unsafe fn draw_hud_fill(
        &mut self,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        color: [f32; 4],
        sc: [u32; 4],
    ) {
        if lw <= 0.5 || lh <= 0.5 {
            return;
        }
        let px0 = self.map_raw_lx(lx);
        let py0 = self.map_raw_ly(ly);
        let px1 = self.map_raw_lx(lx + lw);
        let py1 = self.map_raw_ly(ly + lh);
        if px1 > px0 && py1 > py0 {
            self.push_quad_px(
                TexKey::White,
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
                color,
                [0.0, 0.0, 0.0, 0.0],
            );
        }
    }

    pub(crate) fn decode_embedded_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = dec.read_info().ok()?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let w = info.width;
        let h = info.height;
        let raw = &buf[..info.buffer_size()];
        let rgba = match info.color_type {
            png::ColorType::Rgba => raw.to_vec(),
            png::ColorType::Rgb => {
                let mut out = Vec::with_capacity((w * h * 4) as usize);
                for ch in raw.as_chunks::<3>().0 {
                    out.extend_from_slice(&[ch[0], ch[1], ch[2], 255]);
                }
                out
            }
            png::ColorType::GrayscaleAlpha => {
                let mut out = Vec::with_capacity((w * h * 4) as usize);
                for ch in raw.as_chunks::<2>().0 {
                    out.extend_from_slice(&[ch[0], ch[0], ch[0], ch[1]]);
                }
                out
            }
            png::ColorType::Grayscale => {
                let mut out = Vec::with_capacity((w * h * 4) as usize);
                for &v in raw {
                    out.extend_from_slice(&[v, v, v, 255]);
                }
                out
            }
            _ => return None,
        };
        Some((w, h, rgba))
    }

    pub(super) fn measure_login_text(&self, font_idx: usize, scale: f32, text: &str) -> f32 {
        let slot = &self.login_fonts[font_idx.min(1)];
        let fscale = (slot.logical_h / slot.raster_px as f32) * scale;
        let mut w = 0.0f32;
        for b in text.bytes() {
            if (32..127).contains(&b) {
                let g = slot.glyphs[b as usize];
                if g.valid {
                    w += g.adv_x * fscale;
                }
            }
        }
        w
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_login_text(
        &mut self,
        font_idx: usize,
        scale: f32,
        lx: f32,
        ly: f32,
        color: [f32; 4],
        sc: [u32; 4],
        text: &str,
    ) -> f32 {
        let fidx = font_idx.min(1);
        let fscale =
            (self.login_fonts[fidx].logical_h / self.login_fonts[fidx].raster_px as f32) * scale;
        let inv_w = 1.0 / TTF_ATLAS_W as f32;
        let inv_h = 1.0 / TTF_ATLAS_H as f32;
        let mut cur_x = lx;

        for b in text.bytes() {
            if !(32..127).contains(&b) {
                continue;
            }
            let g = self.login_fonts[fidx].glyphs[b as usize];
            if g.valid && g.w > 0 && g.h > 0 {
                let cx = (b as u32 % TTF_COLS) * TTF_CELL_W;
                let cy = (b as u32 / TTF_COLS) * TTF_CELL_H;
                let u0 = cx as f32 * inv_w;
                let v0 = cy as f32 * inv_h;
                let u1 = (cx + g.w) as f32 * inv_w;
                let v1 = (cy + g.h) as f32 * inv_h;

                let gx0 = cur_x + g.off_x as f32 * fscale;
                let gy0 = ly + g.off_y as f32 * fscale;
                let gx1 = gx0 + g.w as f32 * fscale;
                let gy1 = gy0 + g.h as f32 * fscale;

                let px0 = self.map_raw_lx(gx0);
                let py0 = self.map_raw_ly(gy0);
                let px1 = self.map_raw_lx(gx1);
                let py1 = self.map_raw_ly(gy1);

                self.push_quad_px(
                    TexKey::LoginFont(fidx),
                    BlendKind::Alpha,
                    sc,
                    px0,
                    py0,
                    px1,
                    py1,
                    u0,
                    v0,
                    u1,
                    v1,
                    color,
                    [0.0, 0.0, 1.0, 0.0],
                );
            }
            if g.valid {
                cur_x += g.adv_x * fscale;
            }
        }
        cur_x
    }

    /// Beveled forged-iron & antique-bronze medieval frame (with optional corner rivets).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_forged_frame(
        &mut self,
        lx: f32,
        ly: f32,
        lw: f32,
        lh: f32,
        fill: [f32; 4],
        hi: [f32; 4],
        lo: [f32; 4],
        rivets: bool,
        sc: [u32; 4],
    ) {
        let px0 = self.map_raw_lx(lx);
        let py0 = self.map_raw_ly(ly);
        let px1 = self.map_raw_lx(lx + lw);
        let py1 = self.map_raw_ly(ly + lh);

        // Main stone/iron fill
        self.push_quad_px(
            TexKey::White,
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
            fill,
            [0.0, 0.0, 1.0, 0.0],
        );

        // Top & left burnished bronze highlight bevel
        let t = 1.4;
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px0,
            py0,
            px1,
            py0 + t,
            0.0,
            0.0,
            1.0,
            1.0,
            hi,
            [0.0, 0.0, 1.0, 0.0],
        );
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px0,
            py0,
            px0 + t,
            py1,
            0.0,
            0.0,
            1.0,
            1.0,
            hi,
            [0.0, 0.0, 1.0, 0.0],
        );
        // Bottom & right forged shadow bevel
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px0,
            py1 - t,
            px1,
            py1,
            0.0,
            0.0,
            1.0,
            1.0,
            lo,
            [0.0, 0.0, 1.0, 0.0],
        );
        self.push_quad_px(
            TexKey::White,
            BlendKind::Alpha,
            sc,
            px1 - t,
            py0,
            px1,
            py1,
            0.0,
            0.0,
            1.0,
            1.0,
            lo,
            [0.0, 0.0, 1.0, 0.0],
        );

        if rivets {
            let rv = [0.68, 0.54, 0.34, 0.90];
            let inset = 4.5;
            let sz = 2.6;
            for (rx, ry) in [
                (lx + inset, ly + inset),
                (lx + lw - inset - sz, ly + inset),
                (lx + inset, ly + lh - inset - sz),
                (lx + lw - inset - sz, ly + lh - inset - sz),
            ] {
                self.push_quad_px(
                    TexKey::White,
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(rx),
                    self.map_raw_ly(ry),
                    self.map_raw_lx(rx + sz),
                    self.map_raw_ly(ry + sz),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    rv,
                    [0.0, 0.0, 1.0, 0.0],
                );
            }
        }
    }
}
