//! Built-in GPU dark-fantasy login screen asset loading and rendering.

use crate::renderer::*;

impl WgpuRenderer {
    pub(super) fn ensure_login_assets(&mut self) {
        if self.login_assets_ready {
            return;
        }
        // Serif medieval typography (Georgia) for classic dark-fantasy CRPG login screen
        let specs = [(24, false, 10.5f32), (28, true, 12.5f32)];
        for (i, (px, bold, lh)) in specs.into_iter().enumerate() {
            let data = font::rasterize_ttf_atlas_face("Georgia", px, bold, lh);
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
                glyphs: data.glyphs,
            };
        }

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/login_bg.png")) {
            self.login_bg = Some(Self::upload_rgba_tex(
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

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/login_banner.png")) {
            self.login_banner = Some(Self::upload_rgba_tex(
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

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/ui_action_bar.png")) {
            self.ui_action_bar = Some(Self::upload_rgba_tex(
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

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/ui_login_panel.png")) {
            self.ui_login_panel = Some(Self::upload_rgba_tex(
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

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/ui_crest_astonia.png")) {
            self.ui_crest_astonia = Some(Self::upload_rgba_tex(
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

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/ui_radar_frame.png")) {
            self.ui_radar_frame = Some(Self::upload_rgba_tex(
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

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/ui_top_strip.png")) {
            self.ui_top_strip = Some(Self::upload_rgba_tex(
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

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/ui_chat_frame.png")) {
            self.ui_chat_frame = Some(Self::upload_rgba_tex(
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

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/ui_button_crimson.png")) {
            self.ui_button_crimson = Some(Self::upload_rgba_tex(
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

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/ui_button_iron.png")) {
            self.ui_button_iron = Some(Self::upload_rgba_tex(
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

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/ui_bar_frame.png")) {
            self.ui_bar_frame = Some(Self::upload_rgba_tex(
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

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/ui_drawer_panel.png")) {
            self.ui_drawer_panel = Some(Self::upload_rgba_tex(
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

        if let Some((w, h, rgba)) = Self::decode_embedded_png(include_bytes!("../../../../moac/res/ui_globe_frame.png")) {
            self.ui_globe_frame = Some(Self::upload_rgba_tex(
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

        self.login_assets_ready = true;
    }

    pub unsafe fn render_login_frame(&mut self, state: &crate::login::LoginState) {
        use crate::login::{LoginField, LoginLayout, Rect};

        self.ensure_login_assets();
        self.verts.clear();
        self.batches.clear();
        self.frame_lights.clear();
        self.in_world_pass = false;

        let log_w = self.log_w as f32;
        let log_h = self.log_h as f32;
        let sc = self.full_viewport_scissor();
        let t = state.opened_at.elapsed().as_secs_f32();
        let lay = LoginLayout::compute(log_w, log_h);

        // 1. Oil-painted dark-fantasy Gothic courtyard backdrop (aspect-cover so 16:9 & 4:3 never stretch)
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

        // Subtle live flickering torchlight anchored directly over the two wrought-iron wall torches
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
                // Tiny rising embers drifting up from each torch flame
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

        // 2. Centered Illustrated Gothic Carved-Stone & Gold-Filigree Panel (9-slice with unstretched crest)
        if self.ui_login_panel.is_some() {
            self.draw_login_panel_nine_slice(lay.card.x, lay.card.y, lay.card.w, lay.card.h, sc);
        } else {
            self.draw_ornate_frame(
                lay.card.x,
                lay.card.y,
                lay.card.w,
                lay.card.h,
                [0.042, 0.039, 0.038, 0.90],
                [0.52, 0.44, 0.32, 0.78],
                sc,
            );
        }

        // 3. Hand-painted chiseled antique-gold "ASTONIA III" title crest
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
            // Soft top/bottom/side fade so the banner melts into the dark obsidian card
            self.draw_hud_fill(b.x, b.y, b.w, 6.0, [0.04, 0.038, 0.036, 0.55], sc);
            self.draw_hud_fill(b.x, b.y + b.h - 10.0, b.w, 10.0, [0.04, 0.038, 0.036, 0.78], sc);
            self.draw_hud_fill(b.x, b.y, 18.0, b.h, [0.04, 0.038, 0.036, 0.45], sc);
            self.draw_hud_fill(b.x + b.w - 18.0, b.y, 18.0, b.h, [0.04, 0.038, 0.036, 0.45], sc);
            self.draw_hud_fill(b.x, b.y + b.h - 1.0, b.w, 1.0, [0.52, 0.44, 0.30, 0.55], sc);
        } else {
            let tw = self.measure_login_text(1, 1.75, "ASTONIA III");
            self.draw_login_text(1, 1.75, b.x + (b.w - tw) * 0.5, b.y + 14.0, [0.90, 0.85, 0.76, 1.0], sc, "ASTONIA III");
        }

        // 4. Saved Character Pills (full names, active amber underline)
        let (pills, new_btn) = lay.profile_rects(state.profiles.len());
        for (idx, (pill, del)) in pills.iter().enumerate() {
            if let Some(p) = state.profiles.get(idx) {
                let selected = state.username.eq_ignore_ascii_case(&p.name);
                let hovered = pill.contains(state.hover_x, state.hover_y);
                let bg = if selected {
                    [0.16, 0.13, 0.09, 0.96]
                } else if hovered {
                    [0.12, 0.105, 0.09, 0.92]
                } else {
                    [0.075, 0.070, 0.066, 0.88]
                };
                let bdr = if selected {
                    [0.74, 0.58, 0.32, 0.88]
                } else if hovered {
                    [0.44, 0.38, 0.30, 0.75]
                } else {
                    [0.28, 0.24, 0.20, 0.58]
                };
                if self.ui_button_iron.is_some() {
                    let tint = if selected {
                        [1.16, 1.06, 0.86, 1.0]
                    } else if hovered {
                        [1.10, 1.04, 0.96, 1.0]
                    } else {
                        [0.88, 0.86, 0.82, 0.96]
                    };
                    self.push_quad_px(
                        TexKey::UiButtonIron,
                        BlendKind::Alpha,
                        sc,
                        self.map_raw_lx(pill.x),
                        self.map_raw_ly(pill.y),
                        self.map_raw_lx(pill.x + pill.w),
                        self.map_raw_ly(pill.y + pill.h),
                        0.0,
                        0.0,
                        1.0,
                        1.0,
                        tint,
                        [0.0, 0.0, 0.0, 0.0],
                    );
                    if selected {
                        self.draw_hud_fill(pill.x + 6.0, pill.y + pill.h - 2.0, pill.w - 12.0, 1.5, [0.95, 0.74, 0.32, 0.96], sc);
                    }
                } else {
                    self.draw_ui_box(pill.x, pill.y, pill.w, pill.h, bg, bdr, sc);
                    if selected {
                        self.draw_hud_fill(pill.x + 4.0, pill.y + pill.h - 2.0, pill.w - 8.0, 1.5, [0.92, 0.72, 0.32, 0.95], sc);
                    }
                }

                let short_name: String = p.name.chars().take(14).collect();
                let tc = if selected {
                    [0.97, 0.92, 0.80, 1.0]
                } else {
                    [0.76, 0.71, 0.64, 1.0]
                };
                self.draw_login_text(0, 0.90, pill.x + 8.0, pill.y + 5.0, tc, sc, &short_name);

                let del_col = if del.contains(state.hover_x, state.hover_y) {
                    [0.92, 0.36, 0.30, 1.0]
                } else {
                    [0.46, 0.41, 0.36, 0.80]
                };
                self.draw_login_text(0, 0.85, del.x + 4.0, pill.y + 5.0, del_col, sc, "x");
            }
        }
        let new_hov = new_btn.contains(state.hover_x, state.hover_y);
        if self.ui_button_iron.is_some() {
            let tint = if new_hov { [1.14, 1.08, 0.96, 1.0] } else { [0.90, 0.88, 0.84, 0.96] };
            self.push_quad_px(
                TexKey::UiButtonIron,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(new_btn.x),
                self.map_raw_ly(new_btn.y),
                self.map_raw_lx(new_btn.x + new_btn.w),
                self.map_raw_ly(new_btn.y + new_btn.h),
                0.0,
                0.0,
                1.0,
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ui_box(
                new_btn.x,
                new_btn.y,
                new_btn.w,
                new_btn.h,
                if new_hov { [0.14, 0.12, 0.10, 0.94] } else { [0.075, 0.070, 0.066, 0.86] },
                if new_hov { [0.52, 0.44, 0.32, 0.82] } else { [0.28, 0.24, 0.20, 0.58] },
                sc,
            );
        }
        self.draw_login_text(0, 0.88, new_btn.x + 9.0, new_btn.y + 5.0, [0.80, 0.74, 0.64, 1.0], sc, "+ New");

        // 5. Recessed Obsidian Input Wells
        let blink_on = ((t * 2.0) as i32) % 2 == 0;
        let masked_pass: String = "*".repeat(state.password.len());
        let pass_display = if state.show_password {
            state.password.as_str()
        } else {
            masked_pass.as_str()
        };

        let fields: [(&str, Rect, &str, &str, LoginField); 3] = [
            ("Character Name", lay.user_box, state.username.as_str(), "Enter character name", LoginField::Username),
            ("Account Password", lay.pass_box, pass_display, "Enter password", LoginField::Password),
            ("Realm Server", lay.server_box, state.server.as_str(), "127.0.0.1:5556", LoginField::Server),
        ];

        for (label, r, val, placeholder, kind) in fields {
            let focused = state.focus == kind;
            let lbl_col = if focused {
                [0.88, 0.75, 0.50, 1.0]
            } else {
                [0.68, 0.61, 0.51, 0.96]
            };
            self.draw_login_text(0, 0.90, r.x, r.y - 14.0, lbl_col, sc, label);

            let bg = if focused {
                [0.055, 0.048, 0.040, 0.98]
            } else {
                [0.038, 0.033, 0.028, 0.96]
            };
            // Inset well bevel (dark top/left, lighter bottom/right) — lights up warm bronze on focus
            let (top_b, bot_b) = if focused {
                ([0.76, 0.58, 0.32, 0.98], [0.54, 0.41, 0.23, 0.95])
            } else if r.contains(state.hover_x, state.hover_y) {
                ([0.34, 0.28, 0.21, 0.92], [0.46, 0.37, 0.26, 0.92])
            } else {
                ([0.16, 0.13, 0.10, 0.95], [0.36, 0.29, 0.21, 0.88])
            };
            self.draw_forged_frame(r.x, r.y, r.w, r.h, bg, top_b, bot_b, false, sc);

            let end_x = if val.is_empty() {
                self.draw_login_text(0, 0.96, r.x + 9.0, r.y + 7.5, [0.40, 0.36, 0.30, 0.88], sc, placeholder);
                r.x + 9.0
            } else {
                self.draw_login_text(0, 1.02, r.x + 9.0, r.y + 7.0, [0.92, 0.87, 0.77, 1.0], sc, val)
            };

            if focused && blink_on {
                let cx = (end_x + 1.5).min(r.x + r.w - 6.0);
                self.push_quad_px(
                    TexKey::White,
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(cx),
                    self.map_raw_ly(r.y + 6.0),
                    self.map_raw_lx(cx + 1.5),
                    self.map_raw_ly(r.y + r.h - 6.0),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    [0.90, 0.76, 0.48, 0.98],
                    [0.0, 0.0, 1.0, 0.0],
                );
            }
        }

        // Show/Hide password iron button
        let sp = lay.show_pass_btn;
        let sp_hov = sp.contains(state.hover_x, state.hover_y);
        if self.ui_button_iron.is_some() {
            let tint = if sp_hov { [1.14, 1.08, 0.96, 1.0] } else { [0.94, 0.90, 0.86, 0.98] };
            self.push_quad_px(
                TexKey::UiButtonIron,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(sp.x),
                self.map_raw_ly(sp.y),
                self.map_raw_lx(sp.x + sp.w),
                self.map_raw_ly(sp.y + sp.h),
                0.0,
                0.0,
                1.0,
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_forged_frame(
                sp.x,
                sp.y,
                sp.w,
                sp.h,
                if sp_hov { [0.18, 0.14, 0.11, 0.96] } else { [0.11, 0.09, 0.075, 0.94] },
                [0.44, 0.35, 0.24, 0.88],
                [0.08, 0.06, 0.05, 0.95],
                false,
                sc,
            );
        }
        let sp_lbl = if state.show_password { "Hide" } else { "Show" };
        let sp_tw = self.measure_login_text(0, 0.92, sp_lbl);
        self.draw_login_text(0, 0.92, sp.x + (sp.w - sp_tw) * 0.5, sp.y + 7.5, [0.82, 0.75, 0.64, 1.0], sc, sp_lbl);

        // 6. Grounded Medieval Iron-Framed Checkboxes (2x2 — zero neon!)
        let toggles: [(Rect, &str, bool); 4] = [
            (
                lay.btn_windowed,
                if state.windowed { "Windowed Mode" } else { "Borderless Fullscreen" },
                state.windowed,
            ),
            (lay.btn_widescreen, "Dynamic Native", state.widescreen),
            (lay.btn_sound, "Sound & Music", state.enable_sound),
            (lay.btn_save_pwd, "Remember Login", state.save_pwd),
        ];

        for (r, txt, on) in toggles {
            let hov = r.contains(state.hover_x, state.hover_y);
            if hov {
                self.draw_hud_fill(r.x, r.y, r.w, r.h, [1.0, 0.96, 0.88, 0.04], sc);
            }
            // Minimal hairline checkbox square
            let bx = r.x + 4.0;
            let by = r.y + 7.0;
            let bsz = 11.0;
            self.draw_ui_box(
                bx,
                by,
                bsz,
                bsz,
                [0.03, 0.028, 0.026, 0.96],
                if on { [0.74, 0.58, 0.30, 0.92] } else { [0.36, 0.31, 0.26, 0.78] },
                sc,
            );
            if on {
                self.push_quad_px(
                    TexKey::White,
                    BlendKind::Alpha,
                    sc,
                    self.map_raw_lx(bx + 2.5),
                    self.map_raw_ly(by + 2.5),
                    self.map_raw_lx(bx + bsz - 2.5),
                    self.map_raw_ly(by + bsz - 2.5),
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    [0.86, 0.66, 0.30, 0.96],
                    [0.0, 0.0, 1.0, 0.0],
                );
            }
            let tc = if on || hov { [0.90, 0.85, 0.76, 1.0] } else { [0.62, 0.57, 0.50, 1.0] };
            self.draw_login_text(0, 0.90, r.x + 22.0, r.y + 6.5, tc, sc, txt);
        }

        // 7. Error message or quiet keybind hint
        if !state.error_msg.is_empty() {
            let ew = self.measure_login_text(0, 0.92, &state.error_msg);
            self.draw_login_text(
                0,
                0.92,
                lay.ix + (lay.inner_w - ew) * 0.5,
                lay.status_y,
                [0.92, 0.38, 0.32, 1.0],
                sc,
                &state.error_msg,
            );
        } else {
            let hint = "Enter: Play   |   Tab: Next Field   |   F11: Fullscreen   |   F12: Menu";
            let hw = self.measure_login_text(0, 0.82, hint);
            self.draw_login_text(
                0,
                0.82,
                lay.ix + (lay.inner_w - hw) * 0.5,
                lay.status_y + 2.0,
                [0.52, 0.47, 0.41, 0.88],
                sc,
                hint,
            );
        }

        // 8. Illustrated Crimson "Enter World" Plate + Hammered-Iron "Quit" Plate
        let pb = lay.btn_play;
        let pb_hov = pb.contains(state.hover_x, state.hover_y);
        if self.ui_button_crimson.is_some() {
            let tint = if pb_hov { [1.18, 1.10, 1.04, 1.0] } else { [1.0, 1.0, 1.0, 1.0] };
            self.push_quad_px(
                TexKey::UiButtonCrimson,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(pb.x - 2.0),
                self.map_raw_ly(pb.y - 4.0),
                self.map_raw_lx(pb.x + pb.w + 2.0),
                self.map_raw_ly(pb.y + pb.h + 4.0),
                0.0,
                0.0,
                1.0,
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_hud_fill(pb.x + 1.0, pb.y + 2.0, pb.w, pb.h, [0.0, 0.0, 0.0, 0.42], sc);
            self.draw_ui_box(
                pb.x,
                pb.y,
                pb.w,
                pb.h,
                if pb_hov { [0.34, 0.095, 0.075, 0.98] } else { [0.26, 0.075, 0.060, 0.96] },
                if pb_hov { [0.88, 0.68, 0.36, 0.95] } else { [0.68, 0.52, 0.28, 0.86] },
                sc,
            );
            // Subtle vertical gradient sheen
            self.draw_hud_fill(
                pb.x + 1.0,
                pb.y + 1.0,
                pb.w - 2.0,
                pb.h * 0.48,
                if pb_hov { [0.68, 0.22, 0.14, 0.40] } else { [0.56, 0.17, 0.11, 0.32] },
                sc,
            );
            self.draw_hud_fill(pb.x + 1.0, pb.y + 1.0, pb.w - 2.0, 1.0, [1.0, 0.88, 0.68, 0.22], sc);
        }
        let play_txt = "Enter World";
        let ptw = self.measure_login_text(1, 1.15, play_txt);
        self.draw_login_text(
            1,
            1.15,
            pb.x + (pb.w - ptw) * 0.5 + 1.0,
            pb.y + 12.0,
            [0.04, 0.02, 0.01, 0.92],
            sc,
            play_txt,
        );
        self.draw_login_text(
            1,
            1.15,
            pb.x + (pb.w - ptw) * 0.5,
            pb.y + 11.0,
            [0.98, 0.92, 0.78, 1.0],
            sc,
            play_txt,
        );

        let qbtn = lay.btn_quit;
        let q_hov = qbtn.contains(state.hover_x, state.hover_y);
        if self.ui_button_iron.is_some() {
            let tint = if q_hov { [1.16, 1.08, 0.96, 1.0] } else { [0.96, 0.92, 0.88, 1.0] };
            self.push_quad_px(
                TexKey::UiButtonIron,
                BlendKind::Alpha,
                sc,
                self.map_raw_lx(qbtn.x),
                self.map_raw_ly(qbtn.y),
                self.map_raw_lx(qbtn.x + qbtn.w),
                self.map_raw_ly(qbtn.y + qbtn.h),
                0.0,
                0.0,
                1.0,
                1.0,
                tint,
                [0.0, 0.0, 0.0, 0.0],
            );
        } else {
            self.draw_ui_box(
                qbtn.x,
                qbtn.y,
                qbtn.w,
                qbtn.h,
                if q_hov { [0.15, 0.13, 0.11, 0.95] } else { [0.078, 0.072, 0.068, 0.90] },
                if q_hov { [0.52, 0.44, 0.32, 0.86] } else { [0.32, 0.28, 0.22, 0.64] },
                sc,
            );
        }
        let q_lbl = "Quit";
        let qbw = self.measure_login_text(1, 1.02, q_lbl);
        self.draw_login_text(
            1,
            1.02,
            qbtn.x + (qbtn.w - qbw) * 0.5,
            qbtn.y + 12.0,
            [0.82, 0.77, 0.68, 1.0],
            sc,
            q_lbl,
        );

        // Quiet subtle engine credit in bottom-right corner
        let credit = format!("{}  -  {}", self.backend_name, self.adapter_name);
        let cw = self.measure_login_text(0, 0.80, &credit);
        self.draw_login_text(
            0,
            0.80,
            log_w - cw - 10.0,
            log_h - 16.0,
            [0.52, 0.47, 0.40, 0.75],
            sc,
            &credit,
        );

        self.submit_frame();
    }
}
