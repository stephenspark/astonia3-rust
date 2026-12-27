//! In-game Companion Party Frame and Summon / Swap / Dismiss / Stance UI.
//! Uses `ui_class_warrior.png`, `ui_class_mage.png`, `ui_class_seyan.png`,
//! `ui_button_iron.png`, `ui_button_crimson.png`, and `ui_bar_frame.png`.

use crate::renderer::*;

pub const COMPANION_PKT_LEN: usize = 20;

pub const COMP_STATE_DISMISSED: u8 = 0;
#[cfg(test)]
pub const COMP_STATE_ALIVE: u8 = 1;
pub const COMP_STATE_RALLYING: u8 = 2;

pub const COMP_TYPE_WARRIOR: u8 = 1;
pub const COMP_TYPE_MAGE: u8 = 2;
pub const COMP_TYPE_SEYAN: u8 = 3;

pub const COMP_STANCE_AGGRESSIVE: u8 = 0;
#[cfg(test)]
pub const COMP_STANCE_DEFENSIVE: u8 = 1;
pub const COMP_STANCE_PASSIVE: u8 = 2;

// HUD action IDs dispatched in `gui/frame.rs`
pub const ACT_COMP_WARRIOR: i32 = 30;
pub const ACT_COMP_MAGE: i32 = 31;
pub const ACT_COMP_AGGRESSIVE: i32 = 32;
pub const ACT_COMP_DEFENSIVE: i32 = 33;
pub const ACT_COMP_PASSIVE: i32 = 34;
pub const ACT_COMP_DISMISS: i32 = 35;
pub const ACT_COMP_SEYAN: i32 = 36;

// Exact 1:1 square upper-head/shoulders UV crops for portrait PNGs
const WARRIOR_UV: [f32; 4] = [0.30, 0.105, 0.72, 0.420];
const MAGE_UV: [f32; 4] = [0.30, 0.100, 0.72, 0.415];
const SEYAN_UV: [f32; 4] = [0.06, 0.04, 0.94, 0.92];

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum CompanionPopover {
    None,
    SummonPicker,
    SwapMenu,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CompanionSnapshot {
    pub state: u8,
    pub kind: u8,
    pub stance: u8,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub mana: u16,
    pub max_mana: u16,
    pub shield: u16,
    pub max_shield: u16,
    pub cn: u16,
    pub respawn_sec: u8,
}

impl Default for CompanionSnapshot {
    fn default() -> Self {
        Self {
            state: COMP_STATE_DISMISSED,
            kind: 0,
            stance: COMP_STANCE_AGGRESSIVE,
            level: 0,
            hp: 0,
            max_hp: 0,
            mana: 0,
            max_mana: 0,
            shield: 0,
            max_shield: 0,
            cn: 0,
            respawn_sec: 0,
        }
    }
}

impl CompanionSnapshot {
    pub fn parse_packet(buf: &[u8]) -> Option<Self> {
        if buf.len() < COMPANION_PKT_LEN {
            return None;
        }
        Some(Self {
            state: buf[1],
            kind: buf[2],
            stance: buf[3].min(COMP_STANCE_PASSIVE),
            level: buf[4],
            hp: u16::from_le_bytes([buf[5], buf[6]]),
            max_hp: u16::from_le_bytes([buf[7], buf[8]]),
            mana: u16::from_le_bytes([buf[9], buf[10]]),
            max_mana: u16::from_le_bytes([buf[11], buf[12]]),
            shield: u16::from_le_bytes([buf[13], buf[14]]),
            max_shield: u16::from_le_bytes([buf[15], buf[16]]),
            cn: u16::from_le_bytes([buf[17], buf[18]]),
            respawn_sec: buf[19],
        })
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.state != COMP_STATE_DISMISSED && self.kind != 0
    }

    #[inline]
    pub fn is_mage(&self) -> bool {
        self.kind == COMP_TYPE_MAGE || self.kind == COMP_TYPE_SEYAN
    }

    #[inline]
    pub fn short_name(&self) -> &'static str {
        match self.kind {
            COMP_TYPE_MAGE => "Mage",
            COMP_TYPE_SEYAN => "Seyan'Du",
            _ => "Knight",
        }
    }
}

pub struct CompanionUiState {
    pub data: CompanionSnapshot,
    pub popover: CompanionPopover,
    pub collapsed: bool,
}

impl Default for CompanionUiState {
    fn default() -> Self {
        Self {
            data: CompanionSnapshot::default(),
            popover: CompanionPopover::None,
            collapsed: false,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct CompanionRects {
    pub frame: [f32; 4],
    pub popover: Option<[f32; 4]>,
    pub portrait: [f32; 4],
    pub swap_toggle: [f32; 4],
    pub collapse_toggle: [f32; 4],
    pub hp_bar: [f32; 4],
    pub mp_bar: Option<[f32; 4]>,
    pub stance_btns: [[f32; 4]; 3],
    pub pick_knight: [f32; 4],
    pub pick_mage: [f32; 4],
    pub pick_seyan: [f32; 4],
    pub swap_opts: [([f32; 4], u8); 2],
    pub dismiss_btn: [f32; 4],
}

impl CompanionUiState {
    pub fn rects(&self) -> CompanionRects {
        let x = 12.0f32;
        let y = 46.0f32;
        let w = 200.0f32;
        let zero = [0.0; 4];

        if !self.data.is_active() {
            let pop = if self.popover == CompanionPopover::SummonPicker {
                Some([x, y + 30.0, w, 161.0])
            } else {
                None
            };
            return CompanionRects {
                frame: [x, y, w, 26.0],
                popover: pop,
                portrait: zero,
                swap_toggle: zero,
                collapse_toggle: zero,
                hp_bar: zero,
                mp_bar: None,
                stance_btns: [zero; 3],
                pick_knight: [x + 6.0, y + 54.0, w - 12.0, 40.0],
                pick_mage: [x + 6.0, y + 99.0, w - 12.0, 40.0],
                pick_seyan: [x + 6.0, y + 144.0, w - 12.0, 40.0],
                swap_opts: [(zero, 0); 2],
                dismiss_btn: zero,
            };
        }

        if self.collapsed {
            return CompanionRects {
                frame: [x, y, w, 26.0],
                popover: None,
                portrait: [x + 5.0, y + 4.0, 18.0, 18.0],
                swap_toggle: zero,
                collapse_toggle: [x + w - 25.0, y + 5.0, 16.0, 16.0],
                hp_bar: zero,
                mp_bar: None,
                stance_btns: [zero; 3],
                pick_knight: zero,
                pick_mage: zero,
                pick_seyan: zero,
                swap_opts: [(zero, 0); 2],
                dismiss_btn: zero,
            };
        }

        let is_mage = self.data.is_mage();
        let h = if is_mage { 86.0 } else { 80.0 };
        let sy = if is_mage { y + 60.0 } else { y + 54.0 };
        let pop_y = y + h + 4.0;
        let pop = if self.popover == CompanionPopover::SwapMenu {
            Some([x, pop_y, w, 102.0])
        } else {
            None
        };
        let other_kinds: [u8; 2] = match self.data.kind {
            COMP_TYPE_MAGE => [1, COMP_TYPE_SEYAN],
            COMP_TYPE_SEYAN => [1, COMP_TYPE_MAGE],
            _ => [COMP_TYPE_MAGE, COMP_TYPE_SEYAN],
        };

        CompanionRects {
            frame: [x, y, w, h],
            popover: pop,
            portrait: [x + 7.0, if is_mage { y + 9.0 } else { y + 7.0 }, 40.0, 40.0],
            swap_toggle: [x + 156.0, if is_mage { y + 5.0 } else { y + 6.0 }, 16.0, 15.0],
            collapse_toggle: [x + 175.0, if is_mage { y + 5.0 } else { y + 6.0 }, 16.0, 15.0],
            hp_bar: [
                x + 56.0,
                if is_mage { y + 22.0 } else { y + 26.0 },
                132.0,
                if is_mage { 13.0 } else { 14.0 },
            ],
            mp_bar: if is_mage { Some([x + 56.0, y + 38.0, 132.0, 12.0]) } else { None },
            stance_btns: [
                [x + 7.0, sy, 59.0, 19.0],
                [x + 70.5, sy, 59.0, 19.0],
                [x + 134.0, sy, 59.0, 19.0],
            ],
            pick_knight: zero,
            pick_mage: zero,
            pick_seyan: zero,
            swap_opts: [
                ([x + 7.0, pop_y + 8.0, 186.0, 26.0], other_kinds[0]),
                ([x + 7.0, pop_y + 38.0, 186.0, 26.0], other_kinds[1]),
            ],
            dismiss_btn: [x + 7.0, pop_y + 69.0, 186.0, 25.0],
        }
    }

    pub fn apply_snapshot(&mut self, snap: CompanionSnapshot) {
        let was_active = self.data.is_active();
        let prev_kind = self.data.kind;
        self.data = snap;
        if !snap.is_active() {
            self.popover = CompanionPopover::None;
            self.collapsed = false;
        } else if !was_active || prev_kind != snap.kind {
            self.popover = CompanionPopover::None;
        }
    }
}

impl WgpuRenderer {
    pub fn set_companion_state(&mut self, snap: CompanionSnapshot) {
        self.companion.apply_snapshot(snap);
    }

    pub(super) fn companion_captures_point(&self, lx: f32, ly: f32) -> bool {
        let r = self.companion.rects();
        if Self::point_in_rect(lx, ly, r.frame) {
            return true;
        }
        if let Some(pop) = r.popover {
            if Self::point_in_rect(lx, ly, pop) {
                return true;
            }
        }
        false
    }

    pub(super) fn handle_companion_mouse(&mut self, lx: f32, ly: f32, event: i32) -> bool {
        let r = self.companion.rects();
        let in_frame = Self::point_in_rect(lx, ly, r.frame);
        let in_pop = r.popover.is_some_and(|p| Self::point_in_rect(lx, ly, p));

        if !in_frame && !in_pop {
            if event == 1 && self.companion.popover != CompanionPopover::None {
                self.companion.popover = CompanionPopover::None;
            }
            return false;
        }

        if event != 1 {
            return true;
        }

        self.hud_mouse_captured = true;

        if !self.companion.data.is_active() {
            if in_pop {
                if Self::point_in_rect(lx, ly, r.pick_knight) {
                    self.hud_pending_action = ACT_COMP_WARRIOR;
                    self.companion.popover = CompanionPopover::None;
                } else if Self::point_in_rect(lx, ly, r.pick_mage) {
                    self.hud_pending_action = ACT_COMP_MAGE;
                    self.companion.popover = CompanionPopover::None;
                } else if Self::point_in_rect(lx, ly, r.pick_seyan) {
                    self.hud_pending_action = ACT_COMP_SEYAN;
                    self.companion.popover = CompanionPopover::None;
                }
            } else if in_frame {
                self.companion.popover = if self.companion.popover == CompanionPopover::SummonPicker
                {
                    CompanionPopover::None
                } else {
                    CompanionPopover::SummonPicker
                };
            }
            return true;
        }

        if self.companion.collapsed {
            if Self::point_in_rect(lx, ly, r.collapse_toggle) || in_frame {
                self.companion.collapsed = false;
            }
            return true;
        }

        if in_pop {
            for (sr, kind) in r.swap_opts {
                if Self::point_in_rect(lx, ly, sr) {
                    self.hud_pending_action = match kind {
                        COMP_TYPE_MAGE => ACT_COMP_MAGE,
                        COMP_TYPE_SEYAN => ACT_COMP_SEYAN,
                        _ => ACT_COMP_WARRIOR,
                    };
                    self.companion.popover = CompanionPopover::None;
                    return true;
                }
            }
            if Self::point_in_rect(lx, ly, r.dismiss_btn) {
                self.hud_pending_action = ACT_COMP_DISMISS;
                self.companion.popover = CompanionPopover::None;
            }
            return true;
        }

        if Self::point_in_rect(lx, ly, r.collapse_toggle) {
            self.companion.collapsed = true;
            self.companion.popover = CompanionPopover::None;
            return true;
        }
        if Self::point_in_rect(lx, ly, r.portrait) || Self::point_in_rect(lx, ly, r.swap_toggle) {
            self.companion.popover = if self.companion.popover == CompanionPopover::SwapMenu {
                CompanionPopover::None
            } else {
                CompanionPopover::SwapMenu
            };
            return true;
        }
        let stance_acts = [ACT_COMP_AGGRESSIVE, ACT_COMP_DEFENSIVE, ACT_COMP_PASSIVE];
        for (i, sr) in r.stance_btns.iter().enumerate() {
            if Self::point_in_rect(lx, ly, *sr) {
                self.hud_pending_action = stance_acts[i];
                return true;
            }
        }
        true
    }

    pub(super) unsafe fn draw_companion_portrait(
        &mut self,
        r: [f32; 4],
        kind: u8,
        tint: [f32; 4],
        sc: [u32; 4],
    ) {
        let (tex_key, uv, has_tex) = match kind {
            COMP_TYPE_SEYAN => (TexKey::UiClassSeyan, SEYAN_UV, self.ui_class_seyan.is_some()),
            COMP_TYPE_MAGE => (TexKey::UiClassMage, MAGE_UV, self.ui_class_mage.is_some()),
            _ => (TexKey::UiClassWarrior, WARRIOR_UV, self.ui_class_warrior.is_some()),
        };
        if has_tex {
            self.push_quad_px(
                tex_key,
                BlendKind::Opaque,
                sc,
                self.map_raw_lx(r[0]),
                self.map_raw_ly(r[1]),
                self.map_raw_lx(r[0] + r[2]),
                self.map_raw_ly(r[1] + r[3]),
                uv[0],
                uv[1],
                uv[2],
                uv[3],
                tint,
                [0.0, 0.0, 1.0, 0.0],
            );
        } else {
            self.draw_hud_fill(
                r[0],
                r[1],
                r[2],
                r[3],
                match kind {
                    COMP_TYPE_SEYAN => [0.16, 0.11, 0.24, 0.96],
                    COMP_TYPE_MAGE => [0.10, 0.16, 0.28, 0.96],
                    _ => [0.22, 0.11, 0.10, 0.96],
                },
                sc,
            );
        }
    }

    pub(super) unsafe fn render_companion_frame(&mut self, sc: [u32; 4]) {
        if self.tuning.photo_mode || self.world_batch_end == 0 {
            self.companion.popover = CompanionPopover::None;
            return;
        }
        self.ensure_login_assets();

        let r = self.companion.rects();
        let data = self.companion.data;
        let pop_kind = self.companion.popover;
        let collapsed = self.companion.collapsed;
        let hx = self.hover_mx;
        let hy = self.hover_my;
        let t = self.start_time.elapsed().as_secs_f32();
        let mut tip: Option<(String, f32, f32)> = None;

        // 1. Dismissed Pill + Optional Summon Picker (matching Top Strip carved-stone finish!)
        if !data.is_active() {
            let hov = Self::point_in_rect(hx, hy, r.frame);
            let bdr = if hov || pop_kind == CompanionPopover::SummonPicker {
                [0.86, 0.70, 0.36, 0.92]
            } else {
                [0.54, 0.45, 0.31, 0.74]
            };
            if self.ui_top_strip.is_some() {
                let tint = if hov || pop_kind == CompanionPopover::SummonPicker {
                    [1.12, 1.04, 0.92, 0.99]
                } else {
                    [0.96, 0.94, 0.92, 0.97]
                };
                self.draw_horiz_three_slice(
                    TexKey::UiTopStrip,
                    r.frame[0] - 8.0,
                    r.frame[1] - 3.0,
                    r.frame[2] + 16.0,
                    r.frame[3] + 6.0,
                    64.0 / 1024.0,
                    64.0 / 165.0,
                    tint,
                    sc,
                );
            } else {
                self.draw_ornate_frame(
                    [r.frame[0], r.frame[1], r.frame[2], r.frame[3]],
                    [0.032, 0.029, 0.032, 0.88],
                    bdr,
                    sc,
                );
            }
            // Painted Companion Crest seated cleanly in a wrought-iron `ui_slot_well.png` socket
            let crest_tex = self.hud_icons[HUD_ICON_COMPANION]
                .as_ref()
                .map(|_| TexKey::HudIcon(HUD_ICON_COMPANION));
            self.draw_icon_socket(
                [r.frame[0] + 4.0, r.frame[1] + 3.0, 20.0, 20.0],
                crest_tex,
                1.0,
                if hov { [1.24, 1.18, 1.06, 1.0] } else { [1.14, 1.10, 1.00, 1.0] },
                None,
                sc,
            );
            if crest_tex.is_none() {
                let c_plus = [0.95, 0.82, 0.48, 1.0];
                let pcx = r.frame[0] + 14.0;
                let pcy = r.frame[1] + 13.0;
                self.draw_hud_fill(pcx - 3.5, pcy - 0.75, 7.0, 1.5, c_plus, sc);
                self.draw_hud_fill(pcx - 0.75, pcy - 3.5, 1.5, 7.0, c_plus, sc);
            }
            let pill_ty = self.text_vcenter_y(1, r.frame[1] + r.frame[3] * 0.5);
            self.draw_overlay_text(
                1,
                r.frame[0] + 28.0,
                pill_ty,
                if hov { [1.0, 0.94, 0.76, 1.0] } else { [0.92, 0.85, 0.70, 0.98] },
                sc,
                "Summon Companion",
            );
            let ch_up = pop_kind == CompanionPopover::SummonPicker;
            let ccx = r.frame[0] + r.frame[2] - 13.0;
            let ccy = r.frame[1] + 13.0;
            let ccol = [0.78, 0.70, 0.54, 0.95];
            let (y0, y1, y2) = if ch_up { (1.5, 0.0, -1.5) } else { (-2.0, -0.5, 1.0) };
            self.draw_hud_fill(ccx - 3.0, ccy + y0, 6.0, 1.2, ccol, sc);
            self.draw_hud_fill(ccx - 2.0, ccy + y1, 4.0, 1.2, ccol, sc);
            self.draw_hud_fill(ccx - 1.0, ccy + y2, 2.0, 1.2, ccol, sc);
            if hov && pop_kind == CompanionPopover::None {
                tip = Some((
                    "Summon a Knight, Mage, or Seyan'Du companion".to_string(),
                    r.frame[0] + r.frame[2] * 0.5,
                    r.frame[1] + r.frame[3] + 6.0,
                ));
            }

            if let Some(pop) = r.popover {
                self.draw_ornate_frame(
                    [pop[0], pop[1], pop[2], pop[3]],
                    [0.036, 0.030, 0.027, 0.96],
                    [0.72, 0.58, 0.34, 0.90],
                    sc,
                );
                let pop_ty = self.text_vcenter_y(1, pop[1] + 10.5);
                self.draw_overlay_text_centered(
                    1,
                    pop[0] + pop[2] * 0.5,
                    pop_ty,
                    [0.96, 0.84, 0.52, 1.0],
                    sc,
                    "Choose Companion",
                );
                self.draw_hud_fill(
                    pop[0] + 10.0,
                    pop[1] + 19.5,
                    pop[2] - 20.0,
                    1.0,
                    [0.68, 0.55, 0.32, 0.46],
                    sc,
                );
                self.draw_hud_fill(
                    pop[0] + pop[2] * 0.5 - 1.5,
                    pop[1] + 18.5,
                    3.0,
                    3.0,
                    [0.92, 0.76, 0.38, 0.92],
                    sc,
                );

                for (cr, kind, title, role, badge_col) in [
                    (
                        r.pick_knight,
                        COMP_TYPE_WARRIOR,
                        "Companion Knight",
                        "Vanguard  |  Melee & Warcry",
                        [0.88, 0.42, 0.34, 0.95],
                    ),
                    (
                        r.pick_mage,
                        COMP_TYPE_MAGE,
                        "Companion Mage",
                        "Arcanist  |  Heal & Freeze",
                        [0.44, 0.78, 0.98, 0.95],
                    ),
                    (
                        r.pick_seyan,
                        COMP_TYPE_SEYAN,
                        "Companion Seyan'Du",
                        "Spellblade  |  Blade & Magic",
                        [0.78, 0.56, 0.98, 0.95],
                    ),
                ] {
                    let chov = Self::point_in_rect(hx, hy, cr);
                    self.draw_ornate_frame(
                        [cr[0], cr[1], cr[2], cr[3]],
                        if chov { [0.13, 0.105, 0.080, 0.96] } else { [0.056, 0.048, 0.044, 0.94] },
                        if chov { [0.92, 0.74, 0.38, 0.94] } else { [0.46, 0.38, 0.26, 0.76] },
                        sc,
                    );
                    let av = [cr[0] + 4.0, cr[1] + 4.0, 32.0, 32.0];
                    self.draw_companion_portrait(
                        av,
                        kind,
                        if chov { [1.06, 1.02, 0.96, 1.0] } else { [0.94, 0.92, 0.90, 0.98] },
                        sc,
                    );
                    self.draw_forged_frame(
                        av[0] - 1.0,
                        av[1] - 1.0,
                        av[2] + 2.0,
                        av[3] + 2.0,
                        [0.0, 0.0, 0.0, 0.0],
                        if chov { [0.92, 0.74, 0.38, 0.96] } else { badge_col },
                        [0.20, 0.16, 0.12, 0.90],
                        false,
                        sc,
                    );
                    self.draw_overlay_text(
                        1,
                        cr[0] + 43.0,
                        cr[1] + 7.0,
                        if chov { [1.0, 0.94, 0.76, 1.0] } else { [0.94, 0.89, 0.76, 1.0] },
                        sc,
                        title,
                    );
                    self.draw_overlay_text(
                        3,
                        cr[0] + 43.0,
                        cr[1] + 23.0,
                        [0.74, 0.68, 0.58, 0.92],
                        sc,
                        role,
                    );
                }
            }
        } else if collapsed {
            // 2. Collapsed Active/Rallying Pill (matching Top Strip carved-stone rail!)
            let rallying = data.state == COMP_STATE_RALLYING;
            let hov = Self::point_in_rect(hx, hy, r.frame);
            if self.ui_top_strip.is_some() {
                self.draw_horiz_three_slice(
                    TexKey::UiTopStrip,
                    r.frame[0] - 8.0,
                    r.frame[1] - 3.0,
                    r.frame[2] + 16.0,
                    r.frame[3] + 6.0,
                    64.0 / 1024.0,
                    64.0 / 165.0,
                    if hov { [1.10, 1.04, 0.92, 0.99] } else { [0.96, 0.94, 0.92, 0.97] },
                    sc,
                );
            } else {
                self.draw_ornate_frame(
                    [r.frame[0], r.frame[1], r.frame[2], r.frame[3]],
                    [0.032, 0.029, 0.032, 0.88],
                    if hov { [0.82, 0.68, 0.36, 0.90] } else { [0.54, 0.45, 0.31, 0.74] },
                    sc,
                );
            }
            self.draw_companion_portrait(
                r.portrait,
                data.kind,
                if rallying { [0.46, 0.43, 0.40, 0.92] } else { [1.0, 1.0, 1.0, 1.0] },
                sc,
            );
            let hp_pct = ((data.hp as f32 / data.max_hp.max(1) as f32) * 100.0).round() as i32;
            let lbl = if rallying {
                format!("{} Lv.{}  Rally {}s", data.short_name(), data.level, data.respawn_sec)
            } else {
                format!("{} Lv.{}  {}%", data.short_name(), data.level, hp_pct.clamp(0, 100))
            };
            let coll_ty = self.text_vcenter_y(0, r.frame[1] + 10.5);
            self.draw_overlay_text(
                0,
                r.frame[0] + 29.0,
                coll_ty,
                if rallying { [0.94, 0.74, 0.36, 1.0] } else { [0.96, 0.91, 0.80, 1.0] },
                sc,
                &lbl,
            );
            let bar_frac = if rallying {
                (data.respawn_sec as f32 / 8.0).clamp(0.0, 1.0)
            } else {
                (data.hp as f32 / data.max_hp.max(1) as f32).clamp(0.0, 1.0)
            };
            let bar_col =
                if rallying { [0.92, 0.62, 0.18, 0.94] } else { [0.82, 0.15, 0.18, 0.96] };
            self.draw_hud_fill(
                r.frame[0] + 29.0,
                r.frame[1] + 20.0,
                138.0,
                2.0,
                [0.10, 0.06, 0.06, 0.90],
                sc,
            );
            self.draw_hud_fill(
                r.frame[0] + 29.0,
                r.frame[1] + 20.0,
                138.0 * bar_frac,
                2.0,
                bar_col,
                sc,
            );

            let ehov = Self::point_in_rect(hx, hy, r.collapse_toggle);
            self.draw_icon_socket(
                r.collapse_toggle,
                None,
                0.0,
                [1.0, 1.0, 1.0, 1.0],
                if ehov { Some([0.90, 0.74, 0.38, 0.94]) } else { None },
                sc,
            );
            let pcx = r.collapse_toggle[0] + 8.0;
            let pcy = r.collapse_toggle[1] + 7.5;
            let pcol = [0.92, 0.86, 0.72, 1.0];
            self.draw_hud_fill(pcx - 3.5, pcy - 0.75, 7.0, 1.5, pcol, sc);
            self.draw_hud_fill(pcx - 0.75, pcy - 3.5, 1.5, 7.0, pcol, sc);
            if hov {
                tip = Some((
                    "Expand companion frame".to_string(),
                    r.frame[0] + r.frame[2] * 0.5,
                    r.frame[1] + r.frame[3] + 6.0,
                ));
            }
        } else {
            // 3. Expanded Active or Rallying Party Frame
            let rallying = data.state == COMP_STATE_RALLYING;
            let is_mage = data.is_mage();
            let f = r.frame;

            self.draw_ornate_frame(
                [f[0], f[1], f[2], f[3]],
                [0.032, 0.029, 0.032, 0.88],
                [0.54, 0.45, 0.31, 0.74],
                sc,
            );

            // Portrait + bevel + optional rallying scrim
            let pr = r.portrait;
            let phov = Self::point_in_rect(hx, hy, pr);
            self.draw_companion_portrait(
                pr,
                data.kind,
                if rallying {
                    [0.45, 0.42, 0.40, 0.92]
                } else if phov {
                    [1.06, 1.02, 0.96, 1.0]
                } else {
                    [1.0, 1.0, 1.0, 1.0]
                },
                sc,
            );
            if rallying {
                self.draw_hud_fill(pr[0], pr[1], pr[2], pr[3], [0.04, 0.03, 0.02, 0.50], sc);
                let cd = format!("{}s", data.respawn_sec);
                let cd_ty = self.text_vcenter_y(1, pr[1] + pr[3] * 0.5);
                self.draw_overlay_text_centered(
                    1,
                    pr[0] + pr[2] * 0.5,
                    cd_ty,
                    [0.96, 0.76, 0.34, 1.0],
                    sc,
                    &cd,
                );
            }
            self.draw_forged_frame(
                pr[0] - 1.0,
                pr[1] - 1.0,
                pr[2] + 2.0,
                pr[3] + 2.0,
                [0.0, 0.0, 0.0, 0.0],
                if phov || pop_kind == CompanionPopover::SwapMenu {
                    [0.92, 0.74, 0.38, 0.96]
                } else {
                    [0.76, 0.62, 0.36, 0.88]
                },
                [0.22, 0.18, 0.13, 0.90],
                false,
                sc,
            );
            if phov {
                self.draw_ui_box(
                    [pr[0] + pr[2] - 12.0, pr[1] + pr[3] - 12.0, 12.0, 12.0],
                    [0.04, 0.035, 0.03, 0.90],
                    [0.86, 0.70, 0.36, 0.88],
                    sc,
                );
                self.draw_overlay_text_centered(
                    0,
                    pr[0] + pr[2] - 6.0,
                    pr[1] + pr[3] - 11.5,
                    [0.96, 0.86, 0.58, 1.0],
                    sc,
                    if pop_kind == CompanionPopover::SwapMenu { "^" } else { "v" },
                );
                tip = Some((
                    "Click to swap class or dismiss".to_string(),
                    f[0] + f[2] * 0.5,
                    f[1] + f[3] + 6.0,
                ));
            }

            // Header row: Bold serif Name + Antique-Gold Lv badge + Swap/Collapse tiny buttons
            let name_y = if is_mage { f[1] + 5.5 } else { f[1] + 7.5 };
            self.draw_overlay_text(
                1,
                f[0] + 54.0,
                name_y,
                [0.98, 0.92, 0.78, 1.0],
                sc,
                data.short_name(),
            );
            let name_w = self.measure_ttf_text(1, data.short_name());
            let lv_s = format!("Lv.{}", data.level);
            self.draw_overlay_text(
                3,
                f[0] + 54.0 + name_w + 6.0,
                name_y + 1.2,
                [0.92, 0.78, 0.46, 0.98],
                sc,
                &lv_s,
            );

            let sw_hov = Self::point_in_rect(hx, hy, r.swap_toggle);
            self.draw_icon_socket(
                r.swap_toggle,
                None,
                0.0,
                [1.0, 1.0, 1.0, 1.0],
                if sw_hov || pop_kind == CompanionPopover::SwapMenu {
                    Some([0.90, 0.74, 0.38, 0.96])
                } else {
                    None
                },
                sc,
            );
            let scx = r.swap_toggle[0] + 8.0;
            let scy = r.swap_toggle[1] + 7.5;
            let scol = [0.92, 0.84, 0.66, 1.0];
            let (sy0, sy1, sy2) = if pop_kind == CompanionPopover::SwapMenu {
                (1.5, 0.0, -1.5)
            } else {
                (-2.0, -0.5, 1.0)
            };
            self.draw_hud_fill(scx - 3.0, scy + sy0, 6.0, 1.2, scol, sc);
            self.draw_hud_fill(scx - 2.0, scy + sy1, 4.0, 1.2, scol, sc);
            self.draw_hud_fill(scx - 1.0, scy + sy2, 2.0, 1.2, scol, sc);
            if sw_hov {
                tip = Some((
                    "Click to swap class or dismiss".to_string(),
                    f[0] + f[2] * 0.5,
                    f[1] + f[3] + 6.0,
                ));
            }

            let col_hov = Self::point_in_rect(hx, hy, r.collapse_toggle);
            self.draw_icon_socket(
                r.collapse_toggle,
                None,
                0.0,
                [1.0, 1.0, 1.0, 1.0],
                if col_hov { Some([0.90, 0.74, 0.38, 0.96]) } else { None },
                sc,
            );
            let mcx = r.collapse_toggle[0] + 8.0;
            let mcy = r.collapse_toggle[1] + 7.5;
            self.draw_hud_fill(mcx - 3.5, mcy - 0.75, 7.0, 1.5, [0.90, 0.84, 0.72, 1.0], sc);
            if col_hov {
                tip = Some((
                    "Collapse companion frame".to_string(),
                    f[0] + f[2] * 0.5,
                    f[1] + f[3] + 6.0,
                ));
            }

            // Vital Bars
            let hb = r.hp_bar;
            if rallying {
                let pulse = 0.76 + 0.24 * (t * 4.5).sin();
                let frac = (data.respawn_sec as f32 / 8.0).clamp(0.0, 1.0);
                let lbl = format!("Rallying... {}s", data.respawn_sec);
                self.draw_vital_bar(
                    hb[0],
                    hb[1],
                    hb[2],
                    hb[3],
                    frac,
                    0.0,
                    [0.07, 0.05, 0.025, 0.94],
                    [0.92 * pulse, 0.60 * pulse, 0.16, 0.95],
                    [0.86, 0.62, 0.28, 0.85],
                    &lbl,
                    sc,
                );
                if Self::point_in_rect(hx, hy, hb) {
                    tip = Some((
                        format!("Defeated - Rallying in {}s", data.respawn_sec),
                        f[0] + f[2] * 0.5,
                        f[1] + f[3] + 6.0,
                    ));
                }
            } else {
                let hp_frac = (data.hp as f32 / data.max_hp.max(1) as f32).clamp(0.0, 1.0);
                let sh_frac = if is_mage && data.max_shield > 0 {
                    (data.shield as f32 / data.max_shield.max(1) as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let hp_lbl = format!("{} / {}", data.hp, data.max_hp);
                self.draw_vital_bar(
                    hb[0],
                    hb[1],
                    hb[2],
                    hb[3],
                    hp_frac,
                    sh_frac,
                    [0.08, 0.035, 0.038, 0.95],
                    [0.82, 0.15, 0.18, 0.96],
                    [0.68, 0.32, 0.28, 0.85],
                    &hp_lbl,
                    sc,
                );
                if Self::point_in_rect(hx, hy, hb) {
                    let s = if data.kind == COMP_TYPE_SEYAN {
                        if data.max_shield > 0 && data.shield > 0 {
                            format!(
                                "Companion Seyan'Du | HP {}/{} | Shield {}/{}",
                                data.hp, data.max_hp, data.shield, data.max_shield
                            )
                        } else {
                            format!(
                                "Companion Seyan'Du | HP {}/{} (Spellblade)",
                                data.hp, data.max_hp
                            )
                        }
                    } else if !is_mage {
                        format!("Companion Knight | HP {}/{} (Vanguard)", data.hp, data.max_hp)
                    } else if data.max_shield > 0 && data.shield > 0 {
                        format!(
                            "Companion Mage | HP {}/{} | Shield {}/{}",
                            data.hp, data.max_hp, data.shield, data.max_shield
                        )
                    } else {
                        format!("Companion Mage | HP {}/{} (Arcanist)", data.hp, data.max_hp)
                    };
                    tip = Some((s, f[0] + f[2] * 0.5, f[1] + f[3] + 6.0));
                }
            }

            if let Some(mb) = r.mp_bar {
                let mn_frac = if rallying {
                    0.0
                } else {
                    (data.mana as f32 / data.max_mana.max(1) as f32).clamp(0.0, 1.0)
                };
                let mn_lbl = if rallying {
                    String::new()
                } else {
                    format!("{} / {}", data.mana, data.max_mana)
                };
                self.draw_vital_bar(
                    mb[0],
                    mb[1],
                    mb[2],
                    mb[3],
                    mn_frac,
                    0.0,
                    [0.032, 0.052, 0.095, if rallying { 0.40 } else { 0.95 }],
                    [0.16, 0.48, 0.92, 0.96],
                    [0.38, 0.58, 0.84, if rallying { 0.40 } else { 0.82 }],
                    &mn_lbl,
                    sc,
                );
                if Self::point_in_rect(hx, hy, mb) && !rallying {
                    tip = Some((
                        format!("Mana {}/{} - Auto-heals & blesses", data.mana, data.max_mana),
                        f[0] + f[2] * 0.5,
                        f[1] + f[3] + 6.0,
                    ));
                }
            }

            // Divider + 3-way Stance Segmented Bar
            let div_y = if is_mage { f[1] + 55.0 } else { f[1] + 49.0 };
            self.draw_hud_fill(f[0] + 7.0, div_y, 186.0, 1.0, [0.64, 0.54, 0.36, 0.28], sc);

            let stances: [(&str, [f32; 4], &str); 3] = [
                (
                    "ATK",
                    [0.90, 0.30, 0.26, 0.96],
                    "Aggressive - Attacks nearby monsters (10 tiles)",
                ),
                ("DEF", [0.92, 0.74, 0.28, 0.96], "Defensive - Defends & assists you"),
                ("PAS", [0.42, 0.78, 0.94, 0.96], "Passive - Follows & supports only"),
            ];
            for (i, (lbl, pip_col, desc)) in stances.iter().enumerate() {
                let sr = r.stance_btns[i];
                let active = data.stance as usize == i;
                self.draw_ornate_button(
                    sr[0],
                    sr[1],
                    sr[2],
                    sr[3],
                    active,
                    *pip_col,
                    Some(*pip_col),
                    lbl,
                    sc,
                );
                if Self::point_in_rect(hx, hy, sr) {
                    tip = Some((desc.to_string(), f[0] + f[2] * 0.5, f[1] + f[3] + 6.0));
                }
            }

            // Swap / Dismiss Popover
            if let Some(pop) = r.popover {
                self.draw_ornate_frame(
                    [pop[0], pop[1], pop[2], pop[3]],
                    [0.030, 0.027, 0.030, 0.94],
                    [0.64, 0.53, 0.35, 0.84],
                    sc,
                );

                for (sw, kind) in r.swap_opts {
                    let swh = Self::point_in_rect(hx, hy, sw);
                    self.draw_ornate_frame(
                        [sw[0], sw[1], sw[2], sw[3]],
                        if swh { [0.14, 0.115, 0.088, 0.96] } else { [0.06, 0.052, 0.048, 0.94] },
                        if swh { [0.90, 0.72, 0.36, 0.95] } else { [0.48, 0.39, 0.28, 0.78] },
                        sc,
                    );
                    self.draw_companion_portrait(
                        [sw[0] + 5.0, sw[1] + 4.0, 18.0, 18.0],
                        kind,
                        [1.0, 1.0, 1.0, 1.0],
                        sc,
                    );
                    let sw_lbl = match kind {
                        COMP_TYPE_MAGE => "Swap to Mage",
                        COMP_TYPE_SEYAN => "Swap to Seyan'Du",
                        _ => "Swap to Knight",
                    };
                    self.draw_overlay_text(
                        1,
                        sw[0] + 30.0,
                        sw[1] + 7.5,
                        if swh { [1.0, 0.95, 0.78, 1.0] } else { [0.94, 0.89, 0.76, 1.0] },
                        sc,
                        sw_lbl,
                    );
                }

                let db = r.dismiss_btn;
                let dbh = Self::point_in_rect(hx, hy, db);
                self.draw_crimson_button(db[0], db[1], db[2], db[3], 0, "Dismiss Companion", sc);
                if dbh {
                    tip = Some((
                        "Dismiss your companion (no penalty)".to_string(),
                        pop[0] + pop[2] * 0.5,
                        pop[1] + pop[3] + 6.0,
                    ));
                }
            }
        }

        if let Some((txt, anchor_cx, anchor_y)) = tip {
            let tw = self.measure_ttf_text(0, &txt) + 22.0;
            let tx =
                (anchor_cx - tw * 0.5).clamp(8.0, (self.log_w as f32 - tw - 8.0).max(8.0)).floor();
            let ty = anchor_y.clamp(8.0, (self.log_h as f32 - 26.0).max(8.0)).floor();
            self.draw_hud_fill(tx + 1.0, ty + 2.0, tw, 19.0, [0.0, 0.0, 0.0, 0.52], sc);
            self.draw_ornate_frame(
                [tx, ty, tw, 19.0],
                [0.036, 0.031, 0.028, 0.96],
                [0.74, 0.60, 0.34, 0.90],
                sc,
            );
            self.draw_overlay_text_centered(
                0,
                tx + tw * 0.5,
                ty + 4.0,
                [0.97, 0.91, 0.76, 1.0],
                sc,
                &txt,
            );
        }
    }
}

#[cfg(test)]
#[path = "companion_tests.rs"]
mod tests;
