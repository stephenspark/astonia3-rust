//! Native Bank Vault, Clan Hall, and Character Stats modal cards synced via
//! hidden `#B`, `#C`, and `#S` server lines.

use crate::renderer::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InfoCard {
    Bank(BankCardData),
    Clan(ClanCardData),
    Stats(StatsCardData),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankCardData {
    pub bank_gold: u32,
    pub carried_gold: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanCardData {
    pub in_clan: bool,
    pub name: String,
    pub vault_gold: u32,
    pub jewels: u32,
    pub jewel_cost: u32,
    pub members: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatsCardData {
    pub name: String,
    pub class_name: String,
    pub level: i32,
    pub hp: String,
    pub mp: String,
    pub en: String,
    pub lifeshield: i32,
    pub gold: u32,
    pub bank_gold: u32,
    pub exp: String,
    pub melee_crit: i32,
    pub spell_crit: i32,
    pub total_buff: i32,
    pub bless_v: i32,
    pub elixir_v: i32,
    pub clan_v: i32,
    pub prof_v: i32,
    pub companion: String,
    pub rest_point: String,
    pub auto_loot: u8,
}

#[derive(Clone, Debug)]
pub(crate) struct CardButton {
    pub rect: [f32; 4],
    pub label: String,
    pub cmd: String,
    pub prefill: bool,
    pub accent: bool,
    pub close_on_click: bool,
    pub open_skills: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct InfoCardLayout {
    pub panel: [f32; 4],
    pub close_btn: [f32; 4],
    pub buttons: Vec<CardButton>,
}

pub fn format_gold_coins(copper: u32) -> String {
    if copper >= 100 {
        format!("{}.{:02}G", copper / 100, copper % 100)
    } else {
        format!("{copper}s")
    }
}

pub fn parse_bank_card(payload: &str) -> Option<BankCardData> {
    let mut it = payload.split('|');
    let bank_gold = it.next()?.trim().parse::<u32>().ok()?;
    let carried_gold = it.next()?.trim().parse::<u32>().ok()?;
    Some(BankCardData { bank_gold, carried_gold })
}

pub fn parse_clan_card(payload: &str) -> Option<ClanCardData> {
    let parts: Vec<&str> = payload.split('|').collect();
    if parts.len() < 6 {
        return None;
    }
    let in_clan = parts[0].trim() == "1";
    let name = parts[1].trim().to_string();
    let vault_gold = parts[2].trim().parse::<u32>().unwrap_or(0);
    let jewels = parts[3].trim().parse::<u32>().unwrap_or(0);
    let jewel_cost = parts[4].trim().parse::<u32>().unwrap_or(2500);
    let members = parts[5..].join(", ").trim().to_string();
    Some(ClanCardData { in_clan, name, vault_gold, jewels, jewel_cost, members })
}

pub fn parse_stats_card(payload: &str) -> Option<StatsCardData> {
    let p: Vec<&str> = payload.split('|').collect();
    if p.len() < 19 {
        return None;
    }
    Some(StatsCardData {
        name: p[0].to_string(),
        class_name: p[1].to_string(),
        level: p[2].parse().unwrap_or(1),
        hp: p[3].to_string(),
        mp: p[4].to_string(),
        en: p[5].to_string(),
        lifeshield: p[6].parse().unwrap_or(0),
        gold: p[7].parse().unwrap_or(0),
        bank_gold: p[8].parse().unwrap_or(0),
        exp: p[9].to_string(),
        melee_crit: p[10].parse().unwrap_or(5),
        spell_crit: p[11].parse().unwrap_or(4),
        total_buff: p[12].parse().unwrap_or(0),
        bless_v: p[13].parse().unwrap_or(0),
        elixir_v: p[14].parse().unwrap_or(0),
        clan_v: p[15].parse().unwrap_or(0),
        prof_v: p[16].parse().unwrap_or(0),
        companion: p[17].to_string(),
        rest_point: p[18].to_string(),
        auto_loot: p.get(19).and_then(|v| v.trim().parse::<u8>().ok()).unwrap_or(0).min(3),
    })
}

pub(crate) fn compute_info_card_layout(log_w: f32, log_h: f32, card: &InfoCard) -> InfoCardLayout {
    let (pw, ph) = match card {
        InfoCard::Bank(_) => (336.0f32, 224.0f32),
        InfoCard::Clan(c) if c.in_clan => (368.0f32, 272.0f32),
        InfoCard::Clan(_) => (336.0f32, 198.0f32),
        InfoCard::Stats(_) => (396.0f32, 286.0f32),
    };
    let pw = pw.min((log_w - 28.0).max(280.0));
    let ph = ph.min((log_h - 40.0).max(180.0));
    let px = ((log_w - pw) * 0.5).floor();
    let py = ((log_h - ph) * 0.42).clamp(24.0, 68.0).floor();
    let panel = [px, py, pw, ph];
    let close_btn = [px + pw - 34.0, py + 16.0, 18.0, 18.0];
    let inner_x = px + 22.0;
    let inner_w = pw - 44.0;
    let mut buttons = Vec::new();

    match card {
        InfoCard::Bank(_) => {
            let gap = 6.0;
            let bw = (inner_w - gap * 2.0) / 3.0;
            let bh = 22.0;
            let r1_y = py + 106.0;
            let r2_y = py + 134.0;
            let row1 = [
                ("Dep 1G", "/deposit 100"),
                ("Dep 10G", "/deposit 1000"),
                ("Dep All", "/deposit all"),
            ];
            let row2 = [
                ("With 1G", "/withdraw 100"),
                ("With 10G", "/withdraw 1000"),
                ("With All", "/withdraw all"),
            ];
            for (i, (lbl, cmd)) in row1.iter().enumerate() {
                buttons.push(CardButton {
                    rect: [inner_x + i as f32 * (bw + gap), r1_y, bw, bh],
                    label: (*lbl).into(),
                    cmd: (*cmd).into(),
                    prefill: false,
                    accent: i == 2,
                    close_on_click: false,
                    open_skills: false,
                });
            }
            for (i, (lbl, cmd)) in row2.iter().enumerate() {
                buttons.push(CardButton {
                    rect: [inner_x + i as f32 * (bw + gap), r2_y, bw, bh],
                    label: (*lbl).into(),
                    cmd: (*cmd).into(),
                    prefill: false,
                    accent: false,
                    close_on_click: false,
                    open_skills: false,
                });
            }
            buttons.push(CardButton {
                rect: [inner_x, py + ph - 44.0, inner_w, 22.0],
                label: "Open 80-Slot Item Depot".into(),
                cmd: "/depot".into(),
                prefill: false,
                accent: true,
                close_on_click: true,
                open_skills: false,
            });
        }
        InfoCard::Clan(c) if c.in_clan => {
            let gap = 6.0;
            let bw3 = (inner_w - gap * 2.0) / 3.0;
            let bw2 = (inner_w - gap) * 0.5;
            let bh = 22.0;
            let r1_y = py + 162.0;
            let r2_y = py + 190.0;
            let r3_y = py + ph - 44.0;
            for (i, (lbl, cmd)) in [
                ("Dep 10G", "/clan deposit 1000"),
                ("Dep All", "/clan deposit all"),
                ("With 10G", "/clan withdraw 1000"),
            ]
            .iter()
            .enumerate()
            {
                buttons.push(CardButton {
                    rect: [inner_x + i as f32 * (bw3 + gap), r1_y, bw3, bh],
                    label: (*lbl).into(),
                    cmd: (*cmd).into(),
                    prefill: false,
                    accent: false,
                    close_on_click: false,
                    open_skills: false,
                });
            }
            let forge_lbl = if c.jewels >= 10 {
                "Max Jewels Reached (10/10)".to_string()
            } else {
                format!("Forge Clan Jewel (-{})", format_gold_coins(c.jewel_cost))
            };
            buttons.push(CardButton {
                rect: [inner_x, r2_y, inner_w, bh],
                label: forge_lbl,
                cmd: "/clan upgrade".into(),
                prefill: false,
                accent: c.jewels < 10 && c.vault_gold >= c.jewel_cost,
                close_on_click: false,
                open_skills: false,
            });
            buttons.push(CardButton {
                rect: [inner_x, r3_y, bw2, bh],
                label: "Clan Chat...".into(),
                cmd: "/clan say ".into(),
                prefill: true,
                accent: false,
                close_on_click: true,
                open_skills: false,
            });
            buttons.push(CardButton {
                rect: [inner_x + bw2 + gap, r3_y, bw2, bh],
                label: "Leave Clan".into(),
                cmd: "/clan leave".into(),
                prefill: false,
                accent: false,
                close_on_click: false,
                open_skills: false,
            });
        }
        InfoCard::Clan(_) => {
            let gap = 8.0;
            let bw2 = (inner_w - gap) * 0.5;
            let y = py + ph - 46.0;
            buttons.push(CardButton {
                rect: [inner_x, y, bw2, 24.0],
                label: "Found Clan...".into(),
                cmd: "/clan create ".into(),
                prefill: true,
                accent: true,
                close_on_click: true,
                open_skills: false,
            });
            buttons.push(CardButton {
                rect: [inner_x + bw2 + gap, y, bw2, 24.0],
                label: "Join Clan...".into(),
                cmd: "/clan join ".into(),
                prefill: true,
                accent: false,
                close_on_click: true,
                open_skills: false,
            });
        }
        InfoCard::Stats(_) => {
            let gap = 6.0;
            let bw3 = (inner_w - gap * 2.0) / 3.0;
            let y = py + ph - 44.0;
            buttons.push(CardButton {
                rect: [inner_x, y, bw3, 22.0],
                label: "Bank Vault".into(),
                cmd: "/bank".into(),
                prefill: false,
                accent: false,
                close_on_click: false,
                open_skills: false,
            });
            buttons.push(CardButton {
                rect: [inner_x + bw3 + gap, y, bw3, 22.0],
                label: "Clan Hall".into(),
                cmd: "/clan".into(),
                prefill: false,
                accent: false,
                close_on_click: false,
                open_skills: false,
            });
            buttons.push(CardButton {
                rect: [inner_x + (bw3 + gap) * 2.0, y, bw3, 22.0],
                label: "Skills [K]".into(),
                cmd: String::new(),
                prefill: false,
                accent: true,
                close_on_click: true,
                open_skills: true,
            });
        }
    }

    InfoCardLayout { panel, close_btn, buttons }
}

impl WgpuRenderer {
    pub fn set_info_card(&mut self, card: InfoCard) {
        crate::gui::popups::POPUP_STATE.with_borrow_mut(|p| {
            p.teleporter = 0;
            p.show_color = 0;
        });
        self.zone_map_open = false;
        self.info_card = Some(card);
    }

    pub fn close_info_card(&mut self) -> bool {
        self.info_card.take().is_some()
    }

    pub(in crate::renderer) fn info_card_captures_point(&self, lx: f32, ly: f32) -> bool {
        let Some(ref card) = self.info_card else {
            return false;
        };
        let lay = compute_info_card_layout(self.log_w as f32, self.log_h as f32, card);
        Self::point_in_rect(lx, ly, lay.panel)
    }

    pub(in crate::renderer) fn handle_info_card_mouse(
        &mut self,
        lx: f32,
        ly: f32,
        event: i32,
    ) -> bool {
        let Some(ref card) = self.info_card else {
            return false;
        };
        let lay = compute_info_card_layout(self.log_w as f32, self.log_h as f32, card);
        if !Self::point_in_rect(lx, ly, lay.panel) {
            return false;
        }
        if event != 1 {
            return true;
        }
        if Self::point_in_rect(lx, ly, lay.close_btn) {
            self.info_card = None;
            return true;
        }
        for b in &lay.buttons {
            if Self::point_in_rect(lx, ly, b.rect) {
                if b.open_skills {
                    self.hud_pending_action = 12;
                } else if !b.cmd.is_empty() {
                    self.pending_slash_cmd = Some((b.cmd.clone(), b.prefill));
                }
                if b.close_on_click {
                    self.info_card = None;
                }
                return true;
            }
        }
        true
    }

    pub(in crate::renderer) unsafe fn render_info_card(&mut self, sc: [u32; 4]) {
        let Some(card) = self.info_card.clone() else {
            return;
        };
        if self.tuning.photo_mode || self.world_batch_end == 0 {
            return;
        }
        let lay = compute_info_card_layout(self.log_w as f32, self.log_h as f32, &card);
        let [px, py, pw, ph] = lay.panel;
        if self.ui_drawer_panel.is_some() {
            self.draw_drawer_nine_slice(px, py, pw, ph, sc);
        } else {
            self.draw_ornate_frame(
                lay.panel,
                [0.045, 0.040, 0.038, 0.96],
                [0.78, 0.62, 0.34, 0.94],
                sc,
            );
        }

        let title = match &card {
            InfoCard::Bank(_) => "Imperial Bank Vault".to_string(),
            InfoCard::Clan(c) if c.in_clan => format!("Clan {}", c.name),
            InfoCard::Clan(_) => "Clan Hall".to_string(),
            InfoCard::Stats(s) => format!("{}  -  Lv.{} {}", s.name, s.level, s.class_name),
        };
        self.draw_hud_fill(px + 13.0, py + 13.5, pw - 26.0, 23.0, [0.055, 0.048, 0.042, 0.90], sc);
        self.draw_hud_fill(px + 13.0, py + 36.5, pw - 26.0, 1.0, [0.76, 0.61, 0.34, 0.72], sc);
        let title_ty = self.text_vcenter_y(2, py + 25.0);
        self.draw_overlay_text_centered(
            2,
            px + pw * 0.5 - 8.0,
            title_ty,
            [0.98, 0.89, 0.62, 1.0],
            sc,
            &title,
        );

        self.draw_close_button(lay.close_btn, sc);

        let ix = px + 22.0;
        let iw = pw - 44.0;
        let gold_col = [0.98, 0.86, 0.46, 1.0];
        let lbl_col = [0.74, 0.70, 0.62, 0.94];
        let val_col = [0.95, 0.92, 0.86, 0.98];

        match &card {
            InfoCard::Bank(b) => {
                let half = (iw - 8.0) * 0.5;
                let lbl_ty = self.text_vcenter_y(3, py + 61.0);
                let val_ty = self.text_vcenter_y(2, py + 79.0);
                self.draw_ornate_frame(
                    [ix, py + 48.0, half, 46.0],
                    [0.032, 0.030, 0.028, 0.94],
                    [0.64, 0.52, 0.30, 0.80],
                    sc,
                );
                self.draw_overlay_text_centered(
                    3,
                    ix + half * 0.5,
                    lbl_ty,
                    lbl_col,
                    sc,
                    "VAULT BALANCE",
                );
                self.draw_overlay_text_centered(
                    2,
                    ix + half * 0.5,
                    val_ty,
                    gold_col,
                    sc,
                    &format_gold_coins(b.bank_gold),
                );

                let rx = ix + half + 8.0;
                self.draw_ornate_frame(
                    [rx, py + 48.0, half, 46.0],
                    [0.032, 0.030, 0.028, 0.94],
                    [0.46, 0.40, 0.32, 0.72],
                    sc,
                );
                self.draw_overlay_text_centered(
                    3,
                    rx + half * 0.5,
                    lbl_ty,
                    lbl_col,
                    sc,
                    "CARRYING",
                );
                self.draw_overlay_text_centered(
                    2,
                    rx + half * 0.5,
                    val_ty,
                    val_col,
                    sc,
                    &format_gold_coins(b.carried_gold),
                );
            }
            InfoCard::Clan(c) if c.in_clan => {
                let half = (iw - 8.0) * 0.5;
                self.draw_ui_box(
                    [ix, py + 48.0, half, 44.0],
                    [0.032, 0.030, 0.028, 0.94],
                    [0.64, 0.52, 0.30, 0.80],
                    sc,
                );
                self.draw_overlay_text_centered(
                    3,
                    ix + half * 0.5,
                    py + 54.0,
                    lbl_col,
                    sc,
                    "CLAN VAULT",
                );
                self.draw_overlay_text_centered(
                    1,
                    ix + half * 0.5,
                    py + 69.0,
                    gold_col,
                    sc,
                    &format_gold_coins(c.vault_gold),
                );

                let rx = ix + half + 8.0;
                self.draw_ui_box(
                    [rx, py + 48.0, half, 44.0],
                    [0.032, 0.030, 0.034, 0.94],
                    [0.44, 0.66, 0.86, 0.80],
                    sc,
                );
                self.draw_overlay_text_centered(
                    3,
                    rx + half * 0.5,
                    py + 54.0,
                    lbl_col,
                    sc,
                    "CLAN JEWELS",
                );
                self.draw_overlay_text_centered(
                    1,
                    rx + half * 0.5,
                    py + 69.0,
                    [0.56, 0.86, 1.0, 1.0],
                    sc,
                    &format!("{}/10  (+{} Stats)", c.jewels, c.jewels),
                );

                // Jewel progress bar (unified 3-sliced `ui_bar_frame.png`)
                let bar_y = py + 100.0;
                self.draw_hud_fill(ix, bar_y, iw, 9.0, [0.024, 0.026, 0.032, 0.94], sc);
                let frac = (c.jewels as f32 / 10.0).clamp(0.0, 1.0);
                if frac > 0.01 {
                    self.draw_hud_fill(
                        ix + 1.5,
                        bar_y + 1.5,
                        (iw - 3.0) * frac,
                        6.0,
                        [0.34, 0.72, 0.96, 0.96],
                        sc,
                    );
                }
                if self.ui_bar_frame.is_some() {
                    self.draw_bar_frame_three_slice(
                        ix - 3.0,
                        bar_y - 1.5,
                        iw + 6.0,
                        12.0,
                        [0.90, 0.98, 1.12, 0.98],
                        sc,
                    );
                } else {
                    self.draw_ui_box(
                        [ix, bar_y, iw, 9.0],
                        [0.0, 0.0, 0.0, 0.0],
                        [0.40, 0.54, 0.72, 0.72],
                        sc,
                    );
                }

                // Members box
                self.draw_ui_box(
                    [ix, py + 116.0, iw, 36.0],
                    [0.028, 0.026, 0.028, 0.88],
                    [0.40, 0.36, 0.30, 0.60],
                    sc,
                );
                self.draw_overlay_text(3, ix + 8.0, py + 121.0, lbl_col, sc, "MEMBERS");
                let mtext = if c.members.is_empty() {
                    "(none)".to_string()
                } else if c.members.len() > 46 {
                    format!("{}..", &c.members[..44])
                } else {
                    c.members.clone()
                };
                self.draw_overlay_text(0, ix + 8.0, py + 134.0, val_col, sc, &mtext);
            }
            InfoCard::Clan(_) => {
                self.draw_overlay_text_centered(
                    0,
                    px + pw * 0.5,
                    py + 64.0,
                    val_col,
                    sc,
                    "You are not currently in a clan.",
                );
                self.draw_overlay_text_centered(
                    3,
                    px + pw * 0.5,
                    py + 88.0,
                    lbl_col,
                    sc,
                    "Pool gold into a shared Clan Vault and forge up to",
                );
                self.draw_overlay_text_centered(
                    3,
                    px + pw * 0.5,
                    py + 102.0,
                    gold_col,
                    sc,
                    "10 Clan Jewels (+10 all attributes for every member).",
                );
            }
            InfoCard::Stats(s) => {
                let half = (iw - 10.0) * 0.5;
                let left_x = ix;
                let right_x = ix + half + 10.0;
                self.draw_ui_box(
                    [left_x, py + 46.0, half, 178.0],
                    [0.028, 0.026, 0.028, 0.90],
                    [0.48, 0.40, 0.28, 0.66],
                    sc,
                );
                self.draw_ui_box(
                    [right_x, py + 46.0, half, 178.0],
                    [0.028, 0.026, 0.028, 0.90],
                    [0.48, 0.40, 0.28, 0.66],
                    sc,
                );
                self.draw_overlay_text(3, left_x + 8.0, py + 52.0, gold_col, sc, "VITALS & WEALTH");
                self.draw_overlay_text(
                    3,
                    right_x + 8.0,
                    py + 52.0,
                    gold_col,
                    sc,
                    "COMBAT & BONUSES",
                );

                let left_rows = [
                    ("HP", s.hp.clone()),
                    ("Mana", s.mp.clone()),
                    ("Endurance", s.en.clone()),
                    ("Lifeshield", format!("{}", s.lifeshield)),
                    ("Gold", format_gold_coins(s.gold)),
                    ("Bank Vault", format_gold_coins(s.bank_gold)),
                    ("EXP", s.exp.clone()),
                ];
                for (i, (k, v)) in left_rows.iter().enumerate() {
                    let ry = py + 70.0 + i as f32 * 21.0;
                    self.draw_overlay_text(3, left_x + 8.0, ry, lbl_col, sc, k);
                    self.draw_overlay_text_right(3, left_x + half - 8.0, ry, val_col, sc, v);
                }

                let right_rows = [
                    ("Melee Crit", format!("{}%", s.melee_crit)),
                    ("Spell Crit", format!("{}%", s.spell_crit)),
                    ("Total Buff", format!("+{}", s.total_buff)),
                    ("Bless / Elixir", format!("+{} / +{}", s.bless_v, s.elixir_v)),
                    ("Clan / Prof", format!("+{} / +{}", s.clan_v, s.prof_v)),
                    (
                        "Companion",
                        if s.companion.len() > 16 {
                            format!("{}..", &s.companion[..14])
                        } else {
                            s.companion.clone()
                        },
                    ),
                    (
                        "Auto-Loot",
                        match s.auto_loot {
                            1 => "All".into(),
                            2 => "Valuables".into(),
                            3 => "Rare+".into(),
                            _ => "Off".into(),
                        },
                    ),
                ];
                for (i, (k, v)) in right_rows.iter().enumerate() {
                    let ry = py + 70.0 + i as f32 * 21.0;
                    self.draw_overlay_text(3, right_x + 8.0, ry, lbl_col, sc, k);
                    self.draw_overlay_text_right(3, right_x + half - 8.0, ry, val_col, sc, v);
                }
                let rest_fmt = {
                    let mut it = s.rest_point.split(',');
                    match (it.next(), it.next(), it.next()) {
                        (Some(z), Some(rx), Some(ry)) => format!("Zone {z} ({rx}, {ry})"),
                        _ => format!("Zone {}", s.rest_point),
                    }
                };
                self.draw_overlay_text_centered(
                    3,
                    px + pw * 0.5,
                    py + 229.0,
                    lbl_col,
                    sc,
                    &format!("Rest Checkpoint: {rest_fmt}"),
                );
            }
        }

        for b in &lay.buttons {
            let accent = if b.accent { [0.86, 0.68, 0.34, 0.94] } else { [0.52, 0.46, 0.36, 0.80] };
            self.draw_ornate_button(
                b.rect[0], b.rect[1], b.rect[2], b.rect[3], b.accent, accent, None, &b.label, sc,
            );
        }
    }
}

#[cfg(test)]
#[path = "cards_tests.rs"]
mod tests;
