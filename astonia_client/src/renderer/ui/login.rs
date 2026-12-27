//! Built-in GPU dark-fantasy login, character creation, and character deletion screens.

use crate::login::{
    CharClass, CharGender, CreateField, CreateLayout, DeleteField, DeleteLayout, LoginField,
    LoginLayout, LoginMode, LoginState, PendingAction, Rect,
};
use crate::renderer::*;

impl WgpuRenderer {
    pub(super) fn ensure_login_assets(&mut self) {
        if self.login_assets_ready {
            return;
        }
        // Dark-fantasy medieval serif typography (Palatino -> Book Antiqua -> Georgia) for login screen
        let specs = [(24, false, 10.6f32), (28, true, 12.6f32)];
        for (i, (px, bold, lh)) in specs.into_iter().enumerate() {
            let data = font::rasterize_ttf_atlas_face("Palatino", px, bold, lh);
            let tex = Self::upload_rgba_tex(
                &self.device,
                &self.queue,
                &self.tex_bgl,
                &self.sampler_linear,
                &self.sampler_nearest,
                TTF_ATLAS_W,
                TTF_ATLAS_H,
                &data.pixels,
            );
            self.login_fonts[i] = TtfSlot {
                tex: Some(tex),
                raster_px: data.raster_px,
                logical_h: data.logical_h,
                cap_top_logical: data.cap_top_logical,
                cap_h_logical: data.cap_h_logical,
                glyphs: data.glyphs,
            };
        }

        macro_rules! load_ui_png {
            ($field:ident, $path:literal) => {
                if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!($path)) {
                    self.$field = Some(Self::upload_rgba_tex(
                        &self.device,
                        &self.queue,
                        &self.tex_bgl,
                        &self.sampler_linear,
                        &self.sampler_nearest,
                        w,
                        h,
                        &rgba,
                    ));
                }
            };
        }

        load_ui_png!(login_bg, "../../../../assets/ui/login_bg.png");
        load_ui_png!(login_banner, "../../../../assets/ui/login_banner.png");
        load_ui_png!(ui_action_bar, "../../../../assets/ui/ui_action_bar.png");
        load_ui_png!(ui_login_panel, "../../../../assets/ui/ui_login_panel.png");
        load_ui_png!(ui_crest_astonia, "../../../../assets/ui/ui_crest_astonia.png");
        load_ui_png!(ui_radar_frame, "../../../../assets/ui/ui_radar_frame.png");
        load_ui_png!(ui_top_strip, "../../../../assets/ui/ui_top_strip.png");
        load_ui_png!(ui_chat_frame, "../../../../assets/ui/ui_chat_frame.png");
        load_ui_png!(ui_button_crimson, "../../../../assets/ui/ui_button_crimson.png");
        load_ui_png!(ui_button_iron, "../../../../assets/ui/ui_button_iron.png");
        load_ui_png!(ui_move_target, "../../../../assets/ui/ui_move_target.png");
        load_ui_png!(ui_bar_frame, "../../../../assets/ui/ui_bar_frame.png");
        load_ui_png!(ui_drawer_panel, "../../../../assets/ui/ui_drawer_panel.png");
        load_ui_png!(ui_globe_frame, "../../../../assets/ui/ui_globe_frame.png");
        load_ui_png!(ui_class_warrior, "../../../../assets/ui/ui_class_warrior.png");
        load_ui_png!(ui_class_warrior_female, "../../../../assets/ui/ui_class_warrior_female.png");
        load_ui_png!(ui_class_mage, "../../../../assets/ui/ui_class_mage.png");
        load_ui_png!(ui_class_mage_female, "../../../../assets/ui/ui_class_mage_female.png");
        load_ui_png!(ui_class_seyan, "../../../../assets/ui/ui_class_seyan.png");
        load_ui_png!(ui_warning_crest, "../../../../assets/ui/ui_warning_crest.png");
        load_ui_png!(ui_card_bezel, "../../../../assets/ui/ui_card_bezel.png");
        load_ui_png!(ui_slot_well, "../../../../assets/ui/ui_slot_well.png");
        load_ui_png!(ui_portrait_frame, "../../../../assets/ui/ui_portrait_frame.png");
        load_ui_png!(ui_teleport_map, "../../../../assets/ui/ui_teleport_map.png");

        let spell_pngs: [&[u8]; 9] = [
            include_bytes!("../../../../assets/ui/spell_bless.png"),
            include_bytes!("../../../../assets/ui/spell_heal.png"),
            include_bytes!("../../../../assets/ui/spell_magicshield.png"),
            include_bytes!("../../../../assets/ui/spell_fireball.png"),
            include_bytes!("../../../../assets/ui/spell_ball.png"),
            include_bytes!("../../../../assets/ui/spell_flash.png"),
            include_bytes!("../../../../assets/ui/spell_freeze.png"),
            include_bytes!("../../../../assets/ui/spell_warcry.png"),
            include_bytes!("../../../../assets/ui/spell_pulse.png"),
        ];
        for (i, bytes) in spell_pngs.into_iter().enumerate() {
            if let Some((w, h, rgba)) = Self::decode_embedded_png(bytes) {
                self.spell_icons[i] = Some(Self::upload_rgba_tex(
                    &self.device,
                    &self.queue,
                    &self.tex_bgl,
                    &self.sampler_linear,
                    &self.sampler_nearest,
                    w,
                    h,
                    &rgba,
                ));
            }
        }

        let buff_pngs: [&[u8]; 4] = [
            include_bytes!("../../../../assets/ui/buff_potion.png"),
            include_bytes!("../../../../assets/ui/buff_rage.png"),
            include_bytes!("../../../../assets/ui/buff_burn.png"),
            include_bytes!("../../../../assets/ui/buff_poison.png"),
        ];
        for (i, bytes) in buff_pngs.into_iter().enumerate() {
            if let Some((w, h, rgba)) = Self::decode_embedded_png(bytes) {
                self.buff_icons[i] = Some(Self::upload_rgba_tex(
                    &self.device,
                    &self.queue,
                    &self.tex_bgl,
                    &self.sampler_linear,
                    &self.sampler_nearest,
                    w,
                    h,
                    &rgba,
                ));
            }
        }

        let hud_pngs: [&[u8]; 4] = [
            include_bytes!("../../../../assets/ui/icon_quest_seal.png"),
            include_bytes!("../../../../assets/ui/icon_companion_crest.png"),
            include_bytes!("../../../../assets/ui/icon_gold_coin.png"),
            include_bytes!("../../../../assets/ui/icon_compass.png"),
        ];
        for (i, bytes) in hud_pngs.into_iter().enumerate() {
            if let Some((w, h, rgba)) = Self::decode_embedded_png(bytes) {
                self.hud_icons[i] = Some(Self::upload_rgba_tex(
                    &self.device,
                    &self.queue,
                    &self.tex_bgl,
                    &self.sampler_linear,
                    &self.sampler_nearest,
                    w,
                    h,
                    &rgba,
                ));
            }
        }

        self.login_assets_ready = true;
    }

    pub(super) fn trailing_fit_slice<'a>(
        &self,
        font_idx: usize,
        scale: f32,
        text: &'a str,
        max_w: f32,
    ) -> &'a str {
        if self.measure_login_text(font_idx, scale, text) <= max_w {
            return text;
        }
        let mut start = 0usize;
        for (idx, _) in text.char_indices() {
            if self.measure_login_text(font_idx, scale, &text[idx..]) <= max_w {
                start = idx;
                break;
            }
            start = idx;
        }
        &text[start..]
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw_login_text_centered(
        &mut self,
        font_idx: usize,
        scale: f32,
        cx: f32,
        y: f32,
        col: [f32; 4],
        sc: [u32; 4],
        text: &str,
        shadow: bool,
    ) {
        let tw = self.measure_login_text(font_idx, scale, text);
        let x = cx - tw * 0.5;
        if shadow {
            self.draw_login_text(
                font_idx,
                scale,
                x + 1.0,
                y + 1.0,
                [0.04, 0.02, 0.01, 0.92],
                sc,
                text,
            );
        }
        self.draw_login_text(font_idx, scale, x, y, col, sc, text);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw_login_input_well(
        &mut self,
        r: Rect,
        val: &str,
        placeholder: &str,
        focused: bool,
        hovered: bool,
        is_error: bool,
        is_match: bool,
        blink_on: bool,
        sc: [u32; 4],
    ) {
        let bg = if focused { [0.055, 0.048, 0.040, 0.98] } else { [0.038, 0.033, 0.028, 0.96] };
        let (top_b, bot_b) = if is_error {
            ([0.84, 0.30, 0.24, 0.96], [0.56, 0.18, 0.14, 0.92])
        } else if is_match {
            ([0.88, 0.70, 0.34, 0.98], [0.62, 0.48, 0.22, 0.95])
        } else if focused {
            ([0.76, 0.58, 0.32, 0.98], [0.54, 0.41, 0.23, 0.95])
        } else if hovered {
            ([0.34, 0.28, 0.21, 0.92], [0.46, 0.37, 0.26, 0.92])
        } else {
            ([0.16, 0.13, 0.10, 0.95], [0.36, 0.29, 0.21, 0.88])
        };
        self.draw_forged_frame(r.x, r.y, r.w, r.h, bg, top_b, bot_b, false, sc);

        let reserve_right = if is_match { 30.0 } else { 10.0 };
        let max_text_w = (r.w - 9.0 - reserve_right).max(16.0);
        let well_cy = r.y + r.h * 0.5;
        let end_x = if val.is_empty() {
            let py = self.login_text_vcenter_y(0, 0.96, well_cy);
            self.draw_login_text(0, 0.96, r.x + 9.0, py, [0.40, 0.36, 0.30, 0.88], sc, placeholder);
            r.x + 9.0
        } else {
            let shown = self.trailing_fit_slice(0, 1.02, val, max_text_w);
            let vy = self.login_text_vcenter_y(0, 1.02, well_cy);
            self.draw_login_text(0, 1.02, r.x + 9.0, vy, [0.92, 0.87, 0.77, 1.0], sc, shown)
        };

        if is_match {
            let oky = self.login_text_vcenter_y(0, 0.80, well_cy);
            self.draw_login_text(
                0,
                0.80,
                r.x + r.w - 24.0,
                oky,
                [0.86, 0.72, 0.34, 0.96],
                sc,
                "OK",
            );
        }

        if focused && blink_on {
            let cx = (end_x + 1.5).min(r.x + r.w - 6.0);
            self.push_quad_px(
                TexKey::White,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(cx),
                self.map_raw_ly(r.y + 7.5),
                self.map_raw_lx(cx + 1.5),
                self.map_raw_ly(r.y + r.h - 7.5),
                0.0,
                0.0,
                1.0,
                1.0,
                [0.90, 0.76, 0.48, 0.98],
                [0.0, 0.0, 1.0, 0.0],
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw_login_iron_btn(
        &mut self,
        r: Rect,
        label: &str,
        scale: f32,
        hovered: bool,
        selected: bool,
        disabled: bool,
        sc: [u32; 4],
    ) {
        if self.ui_button_iron.is_some() {
            let tint = if disabled {
                [0.46, 0.44, 0.42, 0.58]
            } else if selected {
                [1.16, 1.06, 0.86, 1.0]
            } else if hovered {
                [1.14, 1.08, 0.96, 1.0]
            } else {
                [0.92, 0.90, 0.86, 0.98]
            };
            self.draw_horiz_three_slice(
                TexKey::UiButtonIron,
                r.x,
                r.y,
                r.w,
                r.h,
                32.0 / 384.0,
                32.0 / 138.0,
                tint,
                sc,
            );
        } else {
            self.draw_forged_frame(
                r.x,
                r.y,
                r.w,
                r.h,
                if selected {
                    [0.18, 0.14, 0.10, 0.96]
                } else if hovered && !disabled {
                    [0.15, 0.13, 0.11, 0.95]
                } else {
                    [0.08, 0.072, 0.068, 0.90]
                },
                if selected { [0.86, 0.68, 0.34, 0.95] } else { [0.44, 0.35, 0.24, 0.88] },
                [0.08, 0.06, 0.05, 0.95],
                false,
                sc,
            );
        }
        if selected {
            self.draw_hud_fill(
                r.x + 8.0,
                r.y + r.h - 2.5,
                r.w - 16.0,
                1.5,
                [0.95, 0.74, 0.32, 0.96],
                sc,
            );
        }
        let tc = if disabled {
            [0.52, 0.49, 0.46, 0.70]
        } else if selected {
            [0.98, 0.92, 0.78, 1.0]
        } else {
            [0.82, 0.77, 0.68, 1.0]
        };
        let ty = self.login_text_vcenter_y(1, scale, r.y + r.h * 0.5);
        self.draw_login_text_centered(1, scale, r.x + r.w * 0.5, ty, tc, sc, label, !disabled);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw_login_crimson_btn(
        &mut self,
        r: Rect,
        label: &str,
        scale: f32,
        hovered: bool,
        disabled: bool,
        sc: [u32; 4],
    ) {
        if self.ui_button_crimson.is_some() {
            let tint = if disabled {
                [0.42, 0.36, 0.36, 0.58]
            } else if hovered {
                [1.18, 1.10, 1.04, 1.0]
            } else {
                [1.0, 1.0, 1.0, 1.0]
            };
            self.draw_horiz_three_slice(
                TexKey::UiButtonCrimson,
                r.x,
                r.y,
                r.w,
                r.h,
                38.0 / 512.0,
                38.0 / 123.0,
                tint,
                sc,
            );
        } else {
            self.draw_ui_box(
                [r.x, r.y, r.w, r.h],
                if disabled {
                    [0.14, 0.08, 0.08, 0.72]
                } else if hovered {
                    [0.34, 0.095, 0.075, 0.98]
                } else {
                    [0.26, 0.075, 0.060, 0.96]
                },
                if disabled {
                    [0.36, 0.28, 0.26, 0.56]
                } else if hovered {
                    [0.88, 0.68, 0.36, 0.95]
                } else {
                    [0.68, 0.52, 0.28, 0.86]
                },
                sc,
            );
        }
        let tc = if disabled { [0.55, 0.48, 0.46, 0.72] } else { [0.98, 0.92, 0.78, 1.0] };
        let ty = self.login_text_vcenter_y(1, scale, r.y + r.h * 0.5);
        self.draw_login_text_centered(1, scale, r.x + r.w * 0.5, ty, tc, sc, label, !disabled);
    }

    pub(super) unsafe fn render_login_card(
        &mut self,
        state: &LoginState,
        log_w: f32,
        log_h: f32,
        t: f32,
        interactive: bool,
        sc: [u32; 4],
    ) {
        let lay = LoginLayout::compute(log_w, log_h);
        let hx = if interactive { state.hover_x } else { -1.0 };
        let hy = if interactive { state.hover_y } else { -1.0 };

        if self.ui_login_panel.is_some() {
            self.draw_login_panel_nine_slice(lay.card.x, lay.card.y, lay.card.w, lay.card.h, sc);
        } else {
            self.draw_ornate_frame(
                [lay.card.x, lay.card.y, lay.card.w, lay.card.h],
                [0.042, 0.039, 0.038, 0.90],
                [0.52, 0.44, 0.32, 0.78],
                sc,
            );
        }

        // Hand-painted chiseled antique-gold "ASTONIA III" title crest
        let b = lay.banner;
        if self.ui_crest_astonia.is_some() {
            let aspect = 768.0 / 132.0;
            let cw = (b.w - 18.0).min(380.0);
            let ch = cw / aspect;
            let cx = b.x + (b.w - cw) * 0.5;
            let cy = b.y + (b.h - ch) * 0.5 + 2.0;
            self.push_quad_px(
                TexKey::UiCrestAstonia,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(cx),
                self.map_raw_ly(cy),
                self.map_raw_lx(cx + cw),
                self.map_raw_ly(cy + ch),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else if self.login_banner.is_some() {
            self.push_quad_px(
                TexKey::LoginBanner,
                BlendKind::Opaque,
                sc,
                self.map_raw_lx(b.x),
                self.map_raw_ly(b.y),
                self.map_raw_lx(b.x + b.w),
                self.map_raw_ly(b.y + b.h),
                0.0,
                0.0,
                1.0,
                1.0,
                [0.78, 0.74, 0.68, 1.0],
                [0.0, 0.0, 1.0, 0.0],
            );
        } else {
            self.draw_login_text_centered(
                1,
                1.75,
                b.x + b.w * 0.5,
                b.y + 14.0,
                [0.90, 0.85, 0.76, 1.0],
                sc,
                "ASTONIA III",
                true,
            );
        }

        // Saved character chips (local INI only)
        let (pills, new_btn) = lay.profile_rects(state.profiles.len());
        for (idx, (pill, del)) in pills.iter().enumerate() {
            if let Some(p) = state.profiles.get(idx) {
                let selected = state.username.eq_ignore_ascii_case(&p.name);
                let hovered = pill.contains(hx, hy);
                if self.ui_button_iron.is_some() {
                    let tint = if selected {
                        [1.16, 1.06, 0.86, 1.0]
                    } else if hovered {
                        [1.10, 1.04, 0.96, 1.0]
                    } else {
                        [0.88, 0.86, 0.82, 0.96]
                    };
                    self.draw_horiz_three_slice(
                        TexKey::UiButtonIron,
                        pill.x,
                        pill.y,
                        pill.w,
                        pill.h,
                        32.0 / 384.0,
                        32.0 / 138.0,
                        tint,
                        sc,
                    );
                } else {
                    self.draw_ui_box(
                        [pill.x, pill.y, pill.w, pill.h],
                        if selected {
                            [0.16, 0.13, 0.09, 0.96]
                        } else {
                            [0.075, 0.070, 0.066, 0.88]
                        },
                        if selected { [0.74, 0.58, 0.32, 0.88] } else { [0.28, 0.24, 0.20, 0.58] },
                        sc,
                    );
                }
                if selected {
                    self.draw_hud_fill(
                        pill.x + 6.0,
                        pill.y + pill.h - 2.0,
                        pill.w - 12.0,
                        1.5,
                        [0.95, 0.74, 0.32, 0.96],
                        sc,
                    );
                }
                let pill_cy = pill.y + pill.h * 0.5;
                let short_name: String = p.name.chars().take(14).collect();
                let tc = if selected { [0.97, 0.92, 0.80, 1.0] } else { [0.76, 0.71, 0.64, 1.0] };
                let name_ty = self.login_text_vcenter_y(0, 0.88, pill_cy);
                self.draw_login_text(0, 0.88, pill.x + 9.0, name_ty, tc, sc, &short_name);

                let del_hov = del.contains(hx, hy);
                if del_hov {
                    self.draw_hud_fill(
                        del.x + 1.0,
                        pill.y + 4.0,
                        del.w - 2.0,
                        pill.h - 8.0,
                        [0.44, 0.14, 0.12, 0.78],
                        sc,
                    );
                }
                let del_col =
                    if del_hov { [0.98, 0.52, 0.44, 1.0] } else { [0.60, 0.54, 0.46, 0.88] };
                let del_ty = self.login_text_vcenter_y(0, 0.80, pill_cy);
                self.draw_login_text_centered(
                    0,
                    0.80,
                    del.x + del.w * 0.5,
                    del_ty,
                    del_col,
                    sc,
                    "x",
                    false,
                );
            }
        }
        self.draw_login_iron_btn(
            new_btn,
            "+ Clear",
            0.78,
            new_btn.contains(hx, hy),
            false,
            false,
            sc,
        );

        // Recessed Obsidian Input Wells
        let blink_on = interactive && ((t * 2.0) as i32) % 2 == 0;
        let masked_pass: String = "*".repeat(state.password.len());
        let pass_display =
            if state.show_password { state.password.as_str() } else { masked_pass.as_str() };

        let fields: [(&str, Rect, &str, &str, LoginField); 3] = [
            (
                "Character Name",
                lay.user_box,
                state.username.as_str(),
                "Enter character name",
                LoginField::Username,
            ),
            (
                "Account Password",
                lay.pass_box,
                pass_display,
                "Enter password",
                LoginField::Password,
            ),
            (
                "Realm Server",
                lay.server_box,
                state.server.as_str(),
                "127.0.0.1:5556",
                LoginField::Server,
            ),
        ];

        for (label, r, val, placeholder, kind) in fields {
            let focused = interactive && state.focus == kind;
            let lbl_col = if focused { [0.88, 0.75, 0.50, 1.0] } else { [0.68, 0.61, 0.51, 0.96] };
            let lbl_ty = self.login_text_vcenter_y(0, 0.88, r.y - 9.0);
            self.draw_login_text(0, 0.88, r.x + 1.0, lbl_ty, lbl_col, sc, label);
            self.draw_login_input_well(
                r,
                val,
                placeholder,
                focused,
                r.contains(hx, hy),
                false,
                false,
                blink_on,
                sc,
            );
        }

        // Show/Hide password iron button
        let sp = lay.show_pass_btn;
        let sp_lbl = if state.show_password { "Hide" } else { "Show" };
        self.draw_login_iron_btn(sp, sp_lbl, 0.84, sp.contains(hx, hy), false, false, sc);

        // Grounded Medieval Iron-Framed Checkboxes (2x2) using `ui_slot_well.png` sockets
        let toggles: [(Rect, &str, bool); 4] = [
            (
                lay.btn_windowed,
                if state.windowed { "Windowed Mode" } else { "Borderless Fullscreen" },
                state.windowed,
            ),
            (lay.btn_widescreen, "Dynamic Native", state.widescreen),
            (lay.btn_sound, "Sound & Music", state.enable_sound),
            (lay.btn_save_pwd, "Remember Name", state.save_pwd),
        ];
        for (r, txt, on) in toggles {
            let hov = r.contains(hx, hy);
            if hov {
                self.draw_hud_fill(r.x, r.y, r.w, r.h, [1.0, 0.96, 0.88, 0.04], sc);
            }
            let row_cy = r.y + r.h * 0.5;
            let bsz = 13.0;
            let bx = r.x + 3.0;
            let by = (row_cy - bsz * 0.5).floor();
            self.draw_icon_socket(
                [bx, by, bsz, bsz],
                None,
                0.0,
                [1.0, 1.0, 1.0, 1.0],
                if on {
                    Some([0.84, 0.66, 0.32, 0.94])
                } else if hov {
                    Some([0.56, 0.48, 0.34, 0.82])
                } else {
                    None
                },
                sc,
            );
            if on {
                self.draw_hud_fill(
                    bx + 3.0,
                    by + 3.0,
                    bsz - 6.0,
                    bsz - 6.0,
                    [0.92, 0.72, 0.30, 0.98],
                    sc,
                );
                self.draw_hud_fill(bx + 3.5, by + 3.5, bsz - 7.0, 2.0, [1.0, 0.94, 0.72, 0.72], sc);
            }
            let tc = if on || hov { [0.92, 0.87, 0.78, 1.0] } else { [0.64, 0.59, 0.52, 1.0] };
            let txt_ty = self.login_text_vcenter_y(0, 0.90, row_cy);
            self.draw_login_text(0, 0.90, r.x + 22.0, txt_ty, tc, sc, txt);
        }

        // Error, warm gold confirmation notice, or quiet keybind hint optically centered in gap
        let status_cy = lay.status_y + 5.0;
        if !state.error_msg.is_empty() {
            let st_ty = self.login_text_vcenter_y(0, 0.88, status_cy);
            self.draw_login_text_centered(
                0,
                0.88,
                lay.ix + lay.inner_w * 0.5,
                st_ty,
                [0.92, 0.38, 0.32, 1.0],
                sc,
                &state.error_msg,
                false,
            );
        } else if !state.notice_msg.is_empty() {
            let st_ty = self.login_text_vcenter_y(0, 0.88, status_cy);
            self.draw_login_text_centered(
                0,
                0.88,
                lay.ix + lay.inner_w * 0.5,
                st_ty,
                [0.94, 0.78, 0.38, 1.0],
                sc,
                &state.notice_msg,
                false,
            );
        } else {
            let st_ty = self.login_text_vcenter_y(0, 0.82, status_cy);
            self.draw_login_text_centered(
                0,
                0.82,
                lay.ix + lay.inner_w * 0.5,
                st_ty,
                [0.56, 0.51, 0.44, 0.90],
                sc,
                "Enter: Play   |   Tab: Next Field   |   F11: Fullscreen   |   F12: Menu",
                false,
            );
        }

        // Primary CTAs (matched height & 3-sliced ornate end-caps)
        self.draw_login_crimson_btn(
            lay.btn_play,
            "Enter World",
            1.08,
            lay.btn_play.contains(hx, hy),
            false,
            sc,
        );
        self.draw_login_iron_btn(
            lay.btn_quit,
            "Quit",
            1.00,
            lay.btn_quit.contains(hx, hy),
            false,
            false,
            sc,
        );

        // Subtle bottom utility row: Create Character | Delete Character
        self.draw_hud_fill(lay.ix, lay.util_div_y, lay.inner_w, 1.0, [0.52, 0.44, 0.30, 0.25], sc);
        let cr = lay.btn_open_create;
        let dl = lay.btn_open_delete;
        let util_cy = cr.y + cr.h * 0.5;
        let pipe_x = lay.ix + lay.inner_w * 0.5;
        self.draw_hud_fill(pipe_x, util_cy - 6.0, 1.0, 12.0, [0.52, 0.44, 0.30, 0.38], sc);

        let cr_hov = cr.contains(hx, hy);
        if cr_hov {
            self.draw_hud_fill(cr.x, cr.y, cr.w, cr.h, [1.0, 0.90, 0.66, 0.06], sc);
            self.draw_hud_fill(
                cr.x + 28.0,
                cr.y + cr.h - 2.0,
                cr.w - 56.0,
                1.0,
                [0.86, 0.68, 0.34, 0.75],
                sc,
            );
        }
        let util_ty = self.login_text_vcenter_y(0, 0.90, util_cy);
        self.draw_login_text_centered(
            0,
            0.90,
            cr.x + cr.w * 0.5,
            util_ty,
            if cr_hov { [0.96, 0.84, 0.56, 1.0] } else { [0.78, 0.70, 0.56, 0.94] },
            sc,
            "Create Character",
            false,
        );

        let dl_hov = dl.contains(hx, hy);
        if dl_hov {
            self.draw_hud_fill(dl.x, dl.y, dl.w, dl.h, [0.88, 0.26, 0.20, 0.07], sc);
            self.draw_hud_fill(
                dl.x + 28.0,
                dl.y + dl.h - 2.0,
                dl.w - 56.0,
                1.0,
                [0.88, 0.32, 0.26, 0.75],
                sc,
            );
        }
        self.draw_login_text_centered(
            0,
            0.90,
            dl.x + dl.w * 0.5,
            util_ty,
            if dl_hov { [0.94, 0.42, 0.34, 1.0] } else { [0.66, 0.52, 0.48, 0.88] },
            sc,
            "Delete Character",
            false,
        );
    }

    pub(super) unsafe fn render_create_card(
        &mut self,
        state: &LoginState,
        log_w: f32,
        log_h: f32,
        t: f32,
        sc: [u32; 4],
    ) {
        let lay = CreateLayout::compute(log_w, log_h);
        let busy = state.pending != PendingAction::None;
        let hx = if busy { -1.0 } else { state.hover_x };
        let hy = if busy { -1.0 } else { state.hover_y };
        let blink_on = !busy && ((t * 2.0) as i32) % 2 == 0;
        let c = lay.card;

        if self.ui_login_panel.is_some() {
            self.draw_login_panel_nine_slice(c.x, c.y, c.w, c.h, sc);
        } else {
            self.draw_ornate_frame(
                [c.x, c.y, c.w, c.h],
                [0.042, 0.039, 0.038, 0.94],
                [0.52, 0.44, 0.32, 0.82],
                sc,
            );
        }

        // Header
        let hdr_ty = self.login_text_vcenter_y(1, 1.44, c.y + 30.0);
        self.draw_login_text_centered(
            1,
            1.44,
            c.x + c.w * 0.5,
            hdr_ty,
            [0.92, 0.84, 0.66, 1.0],
            sc,
            "CREATE CHARACTER",
            true,
        );
        let sub_ty = self.login_text_vcenter_y(0, 0.86, c.y + 52.0);
        self.draw_login_text_centered(
            0,
            0.86,
            c.x + c.w * 0.5,
            sub_ty,
            [0.64, 0.58, 0.49, 0.94],
            sc,
            "Forge a new hero to enter the realm of Astonia",
            false,
        );
        self.draw_hud_fill(lay.ix, c.y + 68.0, lay.inner_w, 1.0, [0.58, 0.48, 0.32, 0.38], sc);
        self.draw_hud_fill(
            c.x + c.w * 0.5 - 2.5,
            c.y + 66.0,
            5.0,
            5.0,
            [0.84, 0.68, 0.36, 0.82],
            sc,
        );

        // Left Column: Class Portrait Cards
        let cls_lbl_ty = self.login_text_vcenter_y(0, 0.88, lay.card_warrior.y - 9.0);
        self.draw_login_text(
            0,
            0.88,
            lay.ix,
            cls_lbl_ty,
            [0.80, 0.72, 0.54, 1.0],
            sc,
            "Choose Class",
        );

        let is_female = state.create_gender == CharGender::Female;
        let (war_tex, war_ok) = if is_female && self.ui_class_warrior_female.is_some() {
            (TexKey::UiClassWarriorFemale, true)
        } else {
            (TexKey::UiClassWarrior, self.ui_class_warrior.is_some())
        };
        let (mage_tex, mage_ok) = if is_female && self.ui_class_mage_female.is_some() {
            (TexKey::UiClassMageFemale, true)
        } else {
            (TexKey::UiClassMage, self.ui_class_mage.is_some())
        };
        let classes: [(Rect, &str, CharClass, TexKey, bool); 2] = [
            (lay.card_warrior, "Warrior", CharClass::Warrior, war_tex, war_ok),
            (lay.card_mage, "Mage", CharClass::Mage, mage_tex, mage_ok),
        ];

        for (r, label, kind, tex_key, has_tex) in classes {
            let selected = state.create_class == kind;
            let hovered = r.contains(hx, hy);
            if selected {
                self.push_quad_px(
                    TexKey::White,
                    BlendKind::Additive,
                    sc,
                    self.map_raw_lx(r.x - 4.0),
                    self.map_raw_ly(r.y - 4.0),
                    self.map_raw_lx(r.x + r.w + 4.0),
                    self.map_raw_ly(r.y + r.h + 4.0),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    [0.92, 0.64, 0.24, 0.16],
                    [0.0, 0.0, 1.0, 0.0],
                );
            }
            if has_tex {
                let tint = if selected {
                    [1.06, 1.02, 0.96, 1.0]
                } else if hovered {
                    [0.92, 0.90, 0.86, 1.0]
                } else {
                    [0.72, 0.70, 0.68, 0.94]
                };
                self.push_quad_px(
                    tex_key,
                    BlendKind::Opaque,
                    sc,
                    self.map_raw_lx(r.x),
                    self.map_raw_ly(r.y),
                    self.map_raw_lx(r.x + r.w),
                    self.map_raw_ly(r.y + r.h),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    tint,
                    [0.0, 0.0, 1.0, 0.0],
                );
            } else {
                self.draw_ui_box(
                    [r.x, r.y, r.w, r.h],
                    [0.09, 0.08, 0.075, 0.96],
                    [0.46, 0.38, 0.28, 0.88],
                    sc,
                );
            }

            // Bottom name scrim inside card (optically centered)
            self.draw_hud_fill(
                r.x + 2.0,
                r.y + r.h - 26.0,
                r.w - 4.0,
                24.0,
                [0.04, 0.035, 0.03, 0.84],
                sc,
            );
            let card_lbl_ty = self.login_text_vcenter_y(1, 0.92, r.y + r.h - 14.0);
            self.draw_login_text_centered(
                1,
                0.92,
                r.x + r.w * 0.5,
                card_lbl_ty,
                if selected { [0.98, 0.90, 0.72, 1.0] } else { [0.76, 0.71, 0.64, 0.96] },
                sc,
                label,
                true,
            );

            // Ornate cutout gothic bezel overlay
            if self.ui_card_bezel.is_some() {
                let btint = if selected {
                    [1.22, 1.08, 0.78, 1.0]
                } else if hovered {
                    [1.06, 1.00, 0.90, 0.98]
                } else {
                    [0.78, 0.74, 0.70, 0.92]
                };
                self.push_quad_px(
                    TexKey::UiCardBezel,
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(r.x),
                    self.map_raw_ly(r.y),
                    self.map_raw_lx(r.x + r.w),
                    self.map_raw_ly(r.y + r.h),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    btint,
                    [0.0, 0.0, 0.0, 0.0],
                );
            } else {
                let (hi, lo) = if selected {
                    ([0.88, 0.70, 0.36, 0.98], [0.58, 0.44, 0.22, 0.95])
                } else {
                    ([0.36, 0.30, 0.22, 0.82], [0.16, 0.13, 0.10, 0.92])
                };
                self.draw_forged_frame(r.x, r.y, r.w, r.h, [0.0, 0.0, 0.0, 0.0], hi, lo, false, sc);
            }

            if selected {
                self.draw_hud_fill(
                    r.x + 6.0,
                    r.y + r.h - 2.0,
                    r.w - 12.0,
                    2.0,
                    [0.95, 0.74, 0.32, 0.96],
                    sc,
                );
            }
        }

        // Class blurb
        let blurb = if state.create_class == CharClass::Warrior {
            "Steel-forged melee warrior."
        } else {
            "Arcane spellcaster."
        };
        self.draw_login_text_centered(
            0,
            0.78,
            lay.ix + 108.0,
            c.y + 244.0,
            [0.78, 0.72, 0.62, 0.94],
            sc,
            blurb,
            false,
        );
        self.draw_login_text_centered(
            0,
            0.76,
            lay.ix + 108.0,
            c.y + 258.0,
            [0.56, 0.51, 0.45, 0.90],
            sc,
            "Begins in Cameron.",
            false,
        );

        // Gender selector
        let gen_lbl_ty = self.login_text_vcenter_y(0, 0.88, lay.btn_male.y - 9.0);
        self.draw_login_text(0, 0.88, lay.ix, gen_lbl_ty, [0.80, 0.72, 0.54, 1.0], sc, "Gender");
        self.draw_login_iron_btn(
            lay.btn_male,
            "Male",
            0.90,
            lay.btn_male.contains(hx, hy),
            state.create_gender == CharGender::Male,
            busy,
            sc,
        );
        self.draw_login_iron_btn(
            lay.btn_female,
            "Female",
            0.90,
            lay.btn_female.contains(hx, hy),
            state.create_gender == CharGender::Female,
            busy,
            sc,
        );

        self.draw_hud_fill(lay.ix, c.y + 348.0, 216.0, 1.0, [0.52, 0.44, 0.30, 0.25], sc);
        self.draw_login_text_centered(
            0,
            0.78,
            lay.ix + 108.0,
            c.y + 357.0,
            [0.64, 0.57, 0.46, 0.92],
            sc,
            "Starting Area: Area 1 - Cameron",
            false,
        );

        // Column divider
        self.draw_hud_fill(lay.col_div_x, c.y + 84.0, 1.0, 286.0, [0.52, 0.44, 0.30, 0.24], sc);

        // Right Column: Credentials
        let rx = lay.rx;
        let name_foc = !busy && state.create_focus == CreateField::Name;
        let name_lbl_ty = self.login_text_vcenter_y(0, 0.88, lay.name_box.y - 9.0);
        self.draw_login_text(
            0,
            0.88,
            rx,
            name_lbl_ty,
            if name_foc { [0.88, 0.75, 0.50, 1.0] } else { [0.68, 0.61, 0.51, 0.96] },
            sc,
            "Character Name",
        );
        let cnt = format!("{}/39", state.create_name.len());
        let cnt_w = self.measure_login_text(0, 0.76, &cnt);
        let cnt_ty = self.login_text_vcenter_y(0, 0.76, lay.name_box.y - 9.0);
        self.draw_login_text(
            0,
            0.76,
            rx + lay.rw - cnt_w,
            cnt_ty,
            [0.54, 0.49, 0.42, 0.90],
            sc,
            &cnt,
        );
        self.draw_login_input_well(
            lay.name_box,
            &state.create_name,
            "Enter hero name",
            name_foc,
            lay.name_box.contains(hx, hy),
            state.create_error_field == Some(CreateField::Name),
            false,
            blink_on,
            sc,
        );
        self.draw_login_text(
            0,
            0.75,
            rx,
            c.y + 131.0,
            [0.52, 0.47, 0.41, 0.88],
            sc,
            "Letters only (A-Z, a-z), 3-39 chars",
        );

        let pass_foc = !busy && state.create_focus == CreateField::Password;
        let pass_lbl_ty = self.login_text_vcenter_y(0, 0.88, lay.pass_box.y - 9.0);
        self.draw_login_text(
            0,
            0.88,
            rx,
            pass_lbl_ty,
            if pass_foc { [0.88, 0.75, 0.50, 1.0] } else { [0.68, 0.61, 0.51, 0.96] },
            sc,
            "Password",
        );
        let masked_p = "*".repeat(state.create_password.len());
        let p_disp = if state.show_create_password {
            state.create_password.as_str()
        } else {
            masked_p.as_str()
        };
        self.draw_login_input_well(
            lay.pass_box,
            p_disp,
            "Choose password",
            pass_foc,
            lay.pass_box.contains(hx, hy),
            state.create_error_field == Some(CreateField::Password),
            false,
            blink_on,
            sc,
        );
        self.draw_login_iron_btn(
            lay.show_pass_btn,
            if state.show_create_password { "Hide" } else { "Show" },
            0.84,
            lay.show_pass_btn.contains(hx, hy),
            false,
            busy,
            sc,
        );
        self.draw_login_text(
            0,
            0.75,
            rx,
            c.y + 207.0,
            [0.52, 0.47, 0.41, 0.88],
            sc,
            "1-15 characters (masked by default)",
        );

        let email_foc = !busy && state.create_focus == CreateField::Email;
        let email_lbl_ty = self.login_text_vcenter_y(0, 0.88, lay.email_box.y - 9.0);
        self.draw_login_text(
            0,
            0.88,
            rx,
            email_lbl_ty,
            if email_foc { [0.88, 0.75, 0.50, 1.0] } else { [0.68, 0.61, 0.51, 0.96] },
            sc,
            "Email (Optional)",
        );
        self.draw_login_input_well(
            lay.email_box,
            &state.create_email,
            "Optional account email",
            email_foc,
            lay.email_box.contains(hx, hy),
            state.create_error_field == Some(CreateField::Email),
            false,
            blink_on,
            sc,
        );
        self.draw_login_text(
            0,
            0.73,
            rx,
            c.y + 283.0,
            [0.52, 0.47, 0.41, 0.88],
            sc,
            "Existing email: verifies password & attaches.",
        );
        self.draw_login_text(
            0,
            0.73,
            rx,
            c.y + 296.0,
            [0.52, 0.47, 0.41, 0.88],
            sc,
            "Blank or new email: creates new account.",
        );

        // Read-only Realm pill
        let rp = lay.realm_pill;
        self.draw_ui_box(
            [rp.x, rp.y, rp.w, rp.h],
            [0.032, 0.028, 0.024, 0.92],
            [0.34, 0.28, 0.20, 0.72],
            sc,
        );
        let realm_txt = format!("Realm: {}", state.server.trim());
        let realm_shown = self.trailing_fit_slice(0, 0.80, &realm_txt, rp.w - 14.0);
        let realm_ty = self.login_text_vcenter_y(0, 0.80, rp.y + rp.h * 0.5);
        self.draw_login_text_centered(
            0,
            0.80,
            rp.x + rp.w * 0.5,
            realm_ty,
            [0.74, 0.68, 0.56, 0.96],
            sc,
            realm_shown,
            false,
        );
        self.draw_login_text(
            0,
            0.73,
            rx,
            c.y + 356.0,
            [0.52, 0.47, 0.41, 0.85],
            sc,
            "Auto-saves to local profiles on success.",
        );

        // Status Band
        self.draw_hud_fill(lay.ix, c.y + 380.0, lay.inner_w, 1.0, [0.52, 0.44, 0.30, 0.28], sc);
        let center_x = lay.ix + lay.inner_w * 0.5;
        let st_cy = lay.status_y + 9.0;
        if busy {
            let alpha = 0.78 + 0.22 * (t * 4.0).sin();
            let ty = self.login_text_vcenter_y(0, 0.88, st_cy);
            self.draw_login_text_centered(
                0,
                0.88,
                center_x,
                ty,
                [0.94, 0.76, 0.36, alpha],
                sc,
                "Creating character...",
                false,
            );
        } else if !state.create_error.is_empty() {
            let err_scale =
                if self.measure_login_text(0, 0.88, &state.create_error) > lay.inner_w - 16.0 {
                    0.78
                } else {
                    0.88
                };
            let ty = self.login_text_vcenter_y(0, err_scale, st_cy);
            self.draw_login_text_centered(
                0,
                err_scale,
                center_x,
                ty,
                [0.92, 0.38, 0.32, 1.0],
                sc,
                &state.create_error,
                false,
            );
        } else {
            let ty = self.login_text_vcenter_y(0, 0.78, st_cy);
            self.draw_login_text_centered(
                0,
                0.78,
                center_x,
                ty,
                [0.54, 0.49, 0.42, 0.90],
                sc,
                "Tab: Next   |   Arrows: Class/Gender   |   Enter: Create   |   Esc: Back",
                false,
            );
        }

        // Action Bar
        self.draw_login_crimson_btn(
            lay.btn_create,
            "Create & Enter World",
            1.06,
            lay.btn_create.contains(hx, hy),
            busy,
            sc,
        );
        self.draw_login_iron_btn(
            lay.btn_back,
            "Back",
            1.00,
            lay.btn_back.contains(hx, hy),
            false,
            busy,
            sc,
        );
    }

    pub(super) unsafe fn render_delete_modal(
        &mut self,
        state: &LoginState,
        log_w: f32,
        log_h: f32,
        t: f32,
        sc: [u32; 4],
    ) {
        // Full-viewport dimming scrim over the login screen
        self.draw_hud_fill(0.0, 0.0, log_w, log_h, [0.015, 0.012, 0.010, 0.72], sc);

        let lay = DeleteLayout::compute(log_w, log_h);
        let busy = state.pending != PendingAction::None;
        let armed = state.is_delete_armed();
        let hx = if busy { -1.0 } else { state.hover_x };
        let hy = if busy { -1.0 } else { state.hover_y };
        let blink_on = !busy && ((t * 2.0) as i32) % 2 == 0;
        let c = lay.card;

        if self.ui_login_panel.is_some() {
            self.draw_login_panel_nine_slice(c.x, c.y, c.w, c.h, sc);
        } else {
            self.draw_ornate_frame(
                [c.x, c.y, c.w, c.h],
                [0.048, 0.036, 0.034, 0.96],
                [0.72, 0.34, 0.28, 0.88],
                sc,
            );
        }

        // Warning medallion crest
        let em = lay.emblem;
        if self.ui_warning_crest.is_some() {
            self.push_quad_px(
                TexKey::UiWarningCrest,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(em.x),
                self.map_raw_ly(em.y),
                self.map_raw_lx(em.x + em.w),
                self.map_raw_ly(em.y + em.h),
                0.0,
                0.0,
                1.0,
                1.0,
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ui_box(
                [em.x, em.y, em.w, em.h],
                [0.22, 0.08, 0.08, 0.95],
                [0.84, 0.34, 0.28, 0.92],
                sc,
            );
            self.draw_login_text_centered(
                1,
                1.6,
                em.x + em.w * 0.5,
                em.y + 12.0,
                [0.96, 0.44, 0.34, 1.0],
                sc,
                "!",
                true,
            );
        }

        let center_x = c.x + c.w * 0.5;
        let del_hdr_ty = self.login_text_vcenter_y(1, 1.30, c.y + 76.0);
        self.draw_login_text_centered(
            1,
            1.30,
            center_x,
            del_hdr_ty,
            [0.94, 0.46, 0.36, 1.0],
            sc,
            "DELETE CHARACTER",
            true,
        );
        let del_sub1_ty = self.login_text_vcenter_y(0, 0.84, c.y + 98.0);
        self.draw_login_text_centered(
            0,
            0.84,
            center_x,
            del_sub1_ty,
            [0.82, 0.72, 0.66, 0.96],
            sc,
            "Permanent server deletion. This cannot be undone.",
            false,
        );
        let del_sub2_ty = self.login_text_vcenter_y(0, 0.76, c.y + 112.0);
        self.draw_login_text_centered(
            0,
            0.76,
            center_x,
            del_sub2_ty,
            [0.58, 0.52, 0.47, 0.90],
            sc,
            "To only forget locally, use the 'x' on a profile chip.",
            false,
        );
        self.draw_hud_fill(lay.ix, c.y + 124.0, lay.inner_w, 1.0, [0.64, 0.24, 0.20, 0.48], sc);

        // Character Name
        let nfoc = !busy && state.delete_focus == DeleteField::Name;
        let del_n_ty = self.login_text_vcenter_y(0, 0.88, lay.name_box.y - 9.0);
        self.draw_login_text(
            0,
            0.88,
            lay.ix,
            del_n_ty,
            if nfoc { [0.88, 0.75, 0.50, 1.0] } else { [0.68, 0.61, 0.51, 0.96] },
            sc,
            "Character Name",
        );
        self.draw_login_input_well(
            lay.name_box,
            &state.delete_name,
            "Enter character name",
            nfoc,
            lay.name_box.contains(hx, hy),
            false,
            false,
            blink_on,
            sc,
        );

        // Account Password
        let pfoc = !busy && state.delete_focus == DeleteField::Password;
        let del_p_ty = self.login_text_vcenter_y(0, 0.88, lay.pass_box.y - 9.0);
        self.draw_login_text(
            0,
            0.88,
            lay.ix,
            del_p_ty,
            if pfoc { [0.88, 0.75, 0.50, 1.0] } else { [0.68, 0.61, 0.51, 0.96] },
            sc,
            "Account Password",
        );
        let masked_dp = "*".repeat(state.delete_password.len());
        let dp_disp = if state.show_delete_password {
            state.delete_password.as_str()
        } else {
            masked_dp.as_str()
        };
        self.draw_login_input_well(
            lay.pass_box,
            dp_disp,
            "Enter account password",
            pfoc,
            lay.pass_box.contains(hx, hy),
            false,
            false,
            blink_on,
            sc,
        );
        self.draw_login_iron_btn(
            lay.show_pass_btn,
            if state.show_delete_password { "Hide" } else { "Show" },
            0.84,
            lay.show_pass_btn.contains(hx, hy),
            false,
            busy,
            sc,
        );

        // Confirm Name
        let cfoc = !busy && state.delete_focus == DeleteField::ConfirmName;
        let target_trim = state.delete_name.trim();
        let conf_match = !target_trim.is_empty() && state.delete_confirm.trim() == target_trim;
        let conf_label = if !target_trim.is_empty() && target_trim.len() <= 18 {
            format!("Type '{target_trim}' to confirm")
        } else {
            "Type character name to confirm".to_string()
        };
        let del_c_ty = self.login_text_vcenter_y(0, 0.88, lay.confirm_box.y - 9.0);
        self.draw_login_text(
            0,
            0.88,
            lay.ix,
            del_c_ty,
            if cfoc { [0.88, 0.75, 0.50, 1.0] } else { [0.68, 0.61, 0.51, 0.96] },
            sc,
            &conf_label,
        );
        self.draw_login_input_well(
            lay.confirm_box,
            &state.delete_confirm,
            "Exact character name",
            cfoc,
            lay.confirm_box.contains(hx, hy),
            false,
            conf_match,
            blink_on,
            sc,
        );
        self.draw_login_text_centered(
            0,
            0.76,
            center_x,
            c.y + 284.0,
            [0.54, 0.49, 0.43, 0.88],
            sc,
            "Requires exact name match & account password.",
            false,
        );

        // Status line
        if busy {
            let alpha = 0.78 + 0.22 * (t * 4.0).sin();
            self.draw_login_text_centered(
                0,
                0.88,
                center_x,
                lay.status_y,
                [0.94, 0.76, 0.36, alpha],
                sc,
                "Deleting character...",
                false,
            );
        } else if !state.delete_error.is_empty() {
            let err_scale =
                if self.measure_login_text(0, 0.86, &state.delete_error) > lay.inner_w - 16.0 {
                    0.76
                } else {
                    0.86
                };
            self.draw_login_text_centered(
                0,
                err_scale,
                center_x,
                lay.status_y,
                [0.92, 0.38, 0.32, 1.0],
                sc,
                &state.delete_error,
                false,
            );
        } else {
            self.draw_login_text_centered(
                0,
                0.78,
                center_x,
                lay.status_y + 2.0,
                [0.52, 0.47, 0.41, 0.88],
                sc,
                "Esc: Cancel   |   Enter disabled until confirmed",
                false,
            );
        }

        // Action Bar (Cancel LEFT, Delete Permanently RIGHT)
        self.draw_login_iron_btn(
            lay.btn_cancel,
            "Cancel",
            1.00,
            lay.btn_cancel.contains(hx, hy),
            false,
            busy,
            sc,
        );
        self.draw_login_crimson_btn(
            lay.btn_confirm_delete,
            "Delete Permanently",
            0.94,
            lay.btn_confirm_delete.contains(hx, hy),
            !armed,
            sc,
        );
    }

    pub unsafe fn render_login_frame(&mut self, state: &LoginState) {
        self.ensure_login_assets();
        self.verts.clear();
        self.batches.clear();
        self.frame_lights.clear();
        self.in_world_pass = false;

        let log_w = self.log_w as f32;
        let log_h = self.log_h as f32;
        let sc = self.full_viewport_scissor();
        let t = state.opened_at.elapsed().as_secs_f32();

        // 1. Oil-painted dark-fantasy Gothic courtyard backdrop (aspect-cover so 16:9, 21:9 & 4:3 never stretch)
        let vp_aspect = log_w / log_h.max(1.0);
        let img_aspect = 16.0 / 9.0;
        let (u0, u1) = if vp_aspect < img_aspect {
            let frac = vp_aspect / img_aspect;
            let margin = (1.0 - frac) * 0.5;
            (margin, 1.0 - margin)
        } else {
            (0.0, 1.0)
        };
        let px0 = self.map_raw_lx(0.0);
        let py0 = self.map_raw_ly(0.0);
        let px1 = self.map_raw_lx(log_w);
        let py1 = self.map_raw_ly(log_h);

        if self.login_bg.is_some() {
            self.push_quad_px(
                TexKey::LoginBg,
                BlendKind::Opaque,
                sc,
                px0,
                py0,
                px1,
                py1,
                u0,
                0.0,
                u1,
                1.0,
                [0.92, 0.89, 0.85, 1.0],
                [0.0, 0.0, 1.0, 0.0],
            );
        } else {
            self.push_quad_px(
                TexKey::White,
                BlendKind::Opaque,
                sc,
                px0,
                py0,
                px1,
                py1,
                0.0,
                0.0,
                1.0,
                1.0,
                [0.05, 0.045, 0.04, 1.0],
                [0.0, 0.0, 1.0, 0.0],
            );
        }

        // Subtle live flickering torchlight + rising embers
        let map_u = |u: f32| -> f32 { ((u - u0) / (u1 - u0).max(0.001)) * log_w };
        let flick_l = 0.88 + 0.12 * (t * 8.3).sin() + 0.06 * (t * 15.1).cos();
        let flick_r = 0.88 + 0.12 * (t * 7.7 + 1.9).sin() + 0.06 * (t * 13.9).cos();
        for (tu, ty, flick) in [(0.122f32, 0.305f32, flick_l), (0.882f32, 0.305f32, flick_r)] {
            let tx = map_u(tu);
            let ty_px = ty * log_h;
            if tx > -120.0 && tx < log_w + 120.0 {
                let rad = 115.0 * flick;
                self.push_quad_px(
                    TexKey::White,
                    BlendKind::Additive,
                    sc,
                    self.map_raw_lx(tx - rad),
                    self.map_raw_ly(ty_px - rad),
                    self.map_raw_lx(tx + rad),
                    self.map_raw_ly(ty_px + rad),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    [0.95, 0.48, 0.12, 0.24 * flick],
                    [0.65, 2.0, 1.0, 0.0],
                );
                for e in 0..5 {
                    let fe = e as f32;
                    let life = (t * (0.45 + fe * 0.09) + fe * 0.23).fract();
                    let ex = tx + (t * 2.1 + fe * 2.3).sin() * (4.0 + life * 14.0);
                    let ey = ty_px - 8.0 - life * 75.0;
                    let alpha = (1.0 - life) * (life * 4.0).min(1.0) * 0.65;
                    let sz = 1.4 + (1.0 - life) * 1.1;
                    self.push_quad_px(
                        TexKey::White,
                        BlendKind::Additive,
                        sc,
                        self.map_raw_lx(ex - sz),
                        self.map_raw_ly(ey - sz),
                        self.map_raw_lx(ex + sz),
                        self.map_raw_ly(ey + sz),
                        0.0,
                        0.0,
                        1.0,
                        1.0,
                        [1.0, 0.62, 0.18, alpha],
                        [0.9, 2.0, 1.0, 0.0],
                    );
                }
            }
        }

        // 2. Render active mode
        match state.mode {
            LoginMode::Login => self.render_login_card(state, log_w, log_h, t, true, sc),
            LoginMode::CreateCharacter => self.render_create_card(state, log_w, log_h, t, sc),
            LoginMode::DeleteCharacter => {
                self.render_login_card(state, log_w, log_h, t, false, sc);
                self.render_delete_modal(state, log_w, log_h, t, sc);
            }
        }

        // Quiet subtle engine credit in bottom-right corner
        let credit = format!("{}  -  {}", self.backend_name, self.adapter_name);
        let cw = self.measure_login_text(0, 0.78, &credit);
        let cr_ty = self.login_text_vcenter_y(0, 0.78, log_h - 12.0);
        self.draw_login_text(
            0,
            0.78,
            log_w - cw - 12.0,
            cr_ty,
            [0.54, 0.49, 0.42, 0.78],
            sc,
            &credit,
        );

        self.submit_frame();
    }
}
