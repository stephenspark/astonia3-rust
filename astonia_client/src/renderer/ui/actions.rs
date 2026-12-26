//! Native 3-tab Modern HUD Adventurer Actions drawer (`drawer_mode == 3`, hotkey `C`).
//! Converts common player slash commands (`/brew`, `/enhance`, `/sortbag`, `/autoloot`, `/depot`,
//! `/teleport`, `/stats`, `/prof`, `/military`, `/seyan`, `/bank`, `/deposit`, `/withdraw`,
//! `/arena`, `/party`, `/clan`, `/duel`, `/mail`, `/who`) into 1-click GUI buttons.

use crate::renderer::*;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ActionBtnSpec {
    pub label: &'static str,
    pub cmd: &'static str,
    /// When `true`, pre-fills the chat box and focuses it so the player only types the target name.
    pub prefill: bool,
    /// Highlight with gilded accent (e.g. primary craft/enhance action or active Auto-Loot state).
    pub accent: bool,
    /// Span both columns in the 2-column button grid.
    pub full_width: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct ActionSectionSpec {
    pub heading: &'static str,
    pub buttons: &'static [ActionBtnSpec],
}

pub const ACTIONS_TAB_LABELS: [&str; 3] = ["Craft & Gear", "Hero & Town", "Social & Clan"];
pub const ACTIONS_TAB_LABELS_ADMIN: [&str; 4] = ["Craft", "Hero", "Social", "Admin"];

const OPEN_RATES_SENTINEL: &str = "__open_f12_rates__";

const CRAFT_SECTIONS: &[ActionSectionSpec] = &[
    ActionSectionSpec {
        heading: "Alchemy Brewing (1 Flask + 1 Herb)",
        buttons: &[
            ActionBtnSpec {
                label: "Brew Healing",
                cmd: "/brew healing",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Brew Mana",
                cmd: "/brew mana",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Brew Combo",
                cmd: "/brew combo",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Brew Elixir",
                cmd: "/brew elixir",
                prefill: false,
                accent: true,
                full_width: false,
            },
        ],
    },
    ActionSectionSpec {
        heading: "Equipment & Quick Utilities",
        buttons: &[
            ActionBtnSpec {
                label: "Enhance Held Gear (Orb / Ore)",
                cmd: "/enhance",
                prefill: false,
                accent: true,
                full_width: true,
            },
            ActionBtnSpec {
                label: "Sort Bag",
                cmd: "/sortbag",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Auto-Loot",
                cmd: "/autoloot",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Open Depot",
                cmd: "/depot",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Teleport Map",
                cmd: "/teleport",
                prefill: false,
                accent: false,
                full_width: false,
            },
        ],
    },
];

const HERO_SECTIONS: &[ActionSectionSpec] = &[
    ActionSectionSpec {
        heading: "Character & Progression",
        buttons: &[
            ActionBtnSpec {
                label: "Full Stats",
                cmd: "/stats",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Professions",
                cmd: "/prof",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Military Rank",
                cmd: "/military",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Promote Seyan'Du",
                cmd: "/seyan",
                prefill: false,
                accent: true,
                full_width: false,
            },
        ],
    },
    ActionSectionSpec {
        heading: "Bank Vault & Arena",
        buttons: &[
            ActionBtnSpec {
                label: "Bank Balance",
                cmd: "/bank",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Deposit All",
                cmd: "/deposit all",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Deposit 10G",
                cmd: "/deposit 1000",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Withdraw 10G",
                cmd: "/withdraw 1000",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Withdraw All",
                cmd: "/withdraw all",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Arena Trial",
                cmd: "/arena",
                prefill: false,
                accent: true,
                full_width: false,
            },
        ],
    },
];

const SOCIAL_SECTIONS: &[ActionSectionSpec] = &[
    ActionSectionSpec {
        heading: "Party & Duels",
        buttons: &[
            ActionBtnSpec {
                label: "Party Status",
                cmd: "/party status",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Invite Player...",
                cmd: "/party invite ",
                prefill: true,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Accept Party",
                cmd: "/party accept",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Leave Party",
                cmd: "/party leave",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Duel Player...",
                cmd: "/duel ",
                prefill: true,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Accept Duel",
                cmd: "/duel accept",
                prefill: false,
                accent: false,
                full_width: false,
            },
        ],
    },
    ActionSectionSpec {
        heading: "Clan, Mail & Online",
        buttons: &[
            ActionBtnSpec {
                label: "Clan Info",
                cmd: "/clan",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Forge Jewel",
                cmd: "/clan upgrade",
                prefill: false,
                accent: true,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Create Clan...",
                cmd: "/clan create ",
                prefill: true,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Join Clan...",
                cmd: "/clan join ",
                prefill: true,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Check Mail",
                cmd: "/mail",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Who's Online",
                cmd: "/who",
                prefill: false,
                accent: false,
                full_width: false,
            },
        ],
    },
];

const ADMIN_SECTIONS: &[ActionSectionSpec] = &[
    ActionSectionSpec {
        heading: "Character & Spawning",
        buttons: &[
            ActionBtnSpec {
                label: "Full Heal",
                cmd: "/heal",
                prefill: false,
                accent: true,
                full_width: false,
            },
            ActionBtnSpec {
                label: "+10k EXP",
                cmd: "/givexp 10000",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "+100k EXP",
                cmd: "/givexp 100000",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "+50G Gold",
                cmd: "/givegold 5000",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Give Item...",
                cmd: "/giveitem ",
                prefill: true,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Spawn NPC...",
                cmd: "/spawn ",
                prefill: true,
                accent: false,
                full_width: false,
            },
        ],
    },
    ActionSectionSpec {
        heading: "World & Server Control",
        buttons: &[
            ActionBtnSpec {
                label: "Goto Zone...",
                cmd: "/zone ",
                prefill: true,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Teleport XY...",
                cmd: "/tp ",
                prefill: true,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Reload Quests",
                cmd: "/reloadquests",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Backup DB",
                cmd: "/backup",
                prefill: false,
                accent: false,
                full_width: false,
            },
            ActionBtnSpec {
                label: "World Rates (F12)",
                cmd: OPEN_RATES_SENTINEL,
                prefill: false,
                accent: true,
                full_width: false,
            },
            ActionBtnSpec {
                label: "Shutdown...",
                cmd: "/shutdown",
                prefill: true,
                accent: false,
                full_width: false,
            },
        ],
    },
];

pub fn sections_for_tab(tab: usize, is_admin: bool) -> &'static [ActionSectionSpec] {
    match tab {
        1 => HERO_SECTIONS,
        2 => SOCIAL_SECTIONS,
        3 if is_admin => ADMIN_SECTIONS,
        _ => CRAFT_SECTIONS,
    }
}

#[derive(Clone, Debug)]
pub struct ActionsDrawerLayout {
    pub panel: [f32; 4],
    pub close_btn: [f32; 4],
    pub tabs: Vec<([f32; 4], &'static str)>,
    pub sections: Vec<(&'static str, f32)>,
    pub buttons: Vec<([f32; 4], ActionBtnSpec)>,
}

/// Pure, resolution-independent geometry for the 3-tab (or 4-tab Admin) Actions drawer.
pub fn compute_actions_drawer_layout(
    log_w: f32,
    log_h: f32,
    tab: usize,
    is_admin: bool,
) -> ActionsDrawerLayout {
    let base_w = if is_admin { 316.0f32 } else { 296.0f32 };
    let pw = base_w.min((log_w - 28.0).max(240.0));
    let ph = 286.0f32;
    let px = (log_w - pw - 14.0).max(8.0).floor();
    let mp_right_est = (log_w * 0.5) + 278.0;
    let bottom_pad = if px < mp_right_est + 8.0 { 116.0 } else { 48.0 };
    let py = (log_h - bottom_pad - ph).max(46.0).floor();
    let panel = [px, py, pw, ph];
    let close_btn = [px + pw - 34.0, py + 15.0, 18.0, 17.0];

    let inner_x = px + 18.0;
    let inner_w = pw - 36.0;
    let tab_gap = 4.0f32;
    let tab_y = py + 41.0;
    let tab_h = 20.0f32;
    let labels: &[&'static str] =
        if is_admin { &ACTIONS_TAB_LABELS_ADMIN } else { &ACTIONS_TAB_LABELS };
    let n_tabs = labels.len();
    let tab_w = ((inner_w - tab_gap * (n_tabs - 1) as f32) / n_tabs as f32).floor();
    let mut tabs = Vec::with_capacity(n_tabs);
    for (i, &lbl) in labels.iter().enumerate() {
        let tx = inner_x + (tab_w + tab_gap) * i as f32;
        let tw = if i + 1 == n_tabs { inner_w - (tx - inner_x) } else { tab_w };
        tabs.push(([tx, tab_y, tw, tab_h], lbl));
    }

    let mut y = tab_y + tab_h + 10.0;
    let btn_gap_x = 6.0f32;
    let btn_gap_y = 5.0f32;
    let btn_h = 22.0f32;
    let half_w = ((inner_w - btn_gap_x) * 0.5).floor();

    let mut sections = Vec::new();
    let mut buttons = Vec::new();
    for sec in sections_for_tab(tab, is_admin) {
        sections.push((sec.heading, y));
        y += 14.0;
        let mut col = 0usize;
        for &b in sec.buttons {
            if b.full_width {
                if col == 1 {
                    y += btn_h + btn_gap_y;
                    col = 0;
                }
                buttons.push(([inner_x, y, inner_w, btn_h], b));
                y += btn_h + btn_gap_y;
            } else {
                let bx = if col == 0 { inner_x } else { inner_x + half_w + btn_gap_x };
                let bw = if col == 0 { half_w } else { inner_w - half_w - btn_gap_x };
                buttons.push(([bx, y, bw, btn_h], b));
                if col == 1 {
                    y += btn_h + btn_gap_y;
                    col = 0;
                } else {
                    col = 1;
                }
            }
        }
        if col == 1 {
            y += btn_h + btn_gap_y;
        }
        y += 7.0;
    }

    ActionsDrawerLayout { panel, close_btn, tabs, sections, buttons }
}

impl WgpuRenderer {
    pub(in crate::renderer) fn actions_drawer_open(&self) -> bool {
        let gp = crate::gui::state::gui_panel();
        !self.tuning.photo_mode
            && self.in_game_frame
            && crate::render_cfg().drawer_mode == 3
            && self.hud_state.con_cnt == 0
            && gp.display_help == 0
            && gp.display_quest == 0
    }

    pub(in crate::renderer) fn actions_captures_point(&self, lx: f32, ly: f32) -> bool {
        if !self.actions_drawer_open() {
            return false;
        }
        let lay = compute_actions_drawer_layout(
            self.log_w as f32,
            self.log_h as f32,
            self.actions_tab,
            self.is_admin,
        );
        Self::point_in_rect(lx, ly, lay.panel)
    }

    pub(in crate::renderer) fn handle_actions_mouse(
        &mut self,
        lx: f32,
        ly: f32,
        event: i32,
    ) -> bool {
        if !self.actions_drawer_open() {
            return false;
        }
        let lay = compute_actions_drawer_layout(
            self.log_w as f32,
            self.log_h as f32,
            self.actions_tab,
            self.is_admin,
        );
        if !Self::point_in_rect(lx, ly, lay.panel) {
            return false;
        }
        if event != 1 {
            return true;
        }
        if Self::point_in_rect(lx, ly, lay.close_btn) {
            crate::with_render_cfg(|c| c.drawer_mode = 0);
            return true;
        }
        for (i, (r, _)) in lay.tabs.iter().enumerate() {
            if Self::point_in_rect(lx, ly, *r) {
                self.actions_tab = i;
                return true;
            }
        }
        for (r, spec) in &lay.buttons {
            if Self::point_in_rect(lx, ly, *r) {
                if spec.cmd == OPEN_RATES_SENTINEL {
                    self.tuning.f12_tab = 3;
                    crate::with_render_cfg(|c| {
                        c.drawer_mode = 0;
                        c.show_overlay = 1;
                    });
                } else {
                    self.pending_slash_cmd = Some((spec.cmd.to_string(), spec.prefill));
                }
                return true;
            }
        }
        true
    }

    pub(in crate::renderer) unsafe fn render_actions_drawer(&mut self, sc: [u32; 4]) {
        if !self.actions_drawer_open() {
            return;
        }
        self.ensure_fonts();
        self.ensure_login_assets();
        let lay = compute_actions_drawer_layout(
            self.log_w as f32,
            self.log_h as f32,
            self.actions_tab,
            self.is_admin,
        );
        let [px, py, pw, ph] = lay.panel;
        self.draw_frosted_panel_hud(
            [px as i32, py as i32, (px + pw) as i32, (py + ph) as i32],
            "Adventurer Actions",
            [0, 0],
        );

        // Close [X] button
        let [bx, by, bw, bh] = lay.close_btn;
        let chov = Self::point_in_rect(self.hover_mx, self.hover_my, lay.close_btn);
        self.draw_ui_box(
            [bx, by, bw, bh],
            if chov { [0.34, 0.14, 0.12, 0.94] } else { [0.09, 0.08, 0.075, 0.85] },
            if chov { [0.88, 0.56, 0.42, 0.96] } else { [0.44, 0.36, 0.24, 0.72] },
            sc,
        );
        self.draw_overlay_text_centered(
            3,
            bx + bw * 0.5,
            by + 4.0,
            if chov { [1.0, 0.92, 0.84, 1.0] } else { [0.86, 0.78, 0.62, 0.96] },
            sc,
            "X",
        );

        // Tab Pills (3 for players, 4 with crimson-gold Admin tab for admins)
        for (i, (r, lbl)) in lay.tabs.iter().enumerate() {
            let active = self.actions_tab == i;
            let hov = Self::point_in_rect(self.hover_mx, self.hover_my, *r);
            let is_admin_tab = i == 3;
            let bdr = if is_admin_tab {
                if active {
                    [0.96, 0.42, 0.36, 0.98]
                } else {
                    [0.76, 0.36, 0.32, 0.82]
                }
            } else if active {
                [0.92, 0.75, 0.38, 0.96]
            } else {
                [0.54, 0.46, 0.32, 0.74]
            };
            self.draw_ornate_button(r[0], r[1], r[2], r[3], active || hov, bdr, None, lbl, sc);
        }

        // Section Headings
        for (heading, sy) in &lay.sections {
            self.draw_overlay_text(3, px + 19.0, *sy + 1.0, [0.86, 0.76, 0.54, 0.94], sc, heading);
        }

        // Action Buttons
        for (r, spec) in &lay.buttons {
            let is_auto_loot = spec.cmd == "/autoloot";
            let lit = spec.accent || (is_auto_loot && self.auto_loot_enabled);
            let hov = Self::point_in_rect(self.hover_mx, self.hover_my, *r);
            let label_owned;
            let label = if is_auto_loot {
                label_owned = if self.auto_loot_enabled {
                    "Auto-Loot: ON".to_string()
                } else {
                    "Auto-Loot: OFF".to_string()
                };
                label_owned.as_str()
            } else {
                spec.label
            };
            self.draw_ornate_button(
                r[0],
                r[1],
                r[2],
                r[3],
                lit || hov,
                if lit { [0.90, 0.72, 0.34, 0.94] } else { [0.56, 0.48, 0.34, 0.78] },
                None,
                label,
                sc,
            );
        }
    }
}

#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
