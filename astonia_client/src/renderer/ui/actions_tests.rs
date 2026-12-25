use super::*;

#[test]
fn actions_drawer_buttons_stay_inside_panel_across_all_tabs() {
    for is_admin in [false, true] {
        let max_tab = if is_admin { 4 } else { 3 };
        for (lw, lh) in [(1280.0f32, 720.0f32), (960.0, 540.0), (1440.0, 600.0)] {
            for tab in 0..max_tab {
                let lay = compute_actions_drawer_layout(lw, lh, tab, is_admin);
                assert_eq!(lay.tabs.len(), max_tab);
                let [px, py, pw, ph] = lay.panel;
                assert!(px >= 0.0 && px + pw <= lw, "panel out of X bounds at {lw}x{lh}");
                assert!(
                    py >= 40.0 && py + ph <= lh - 40.0,
                    "panel overlaps HUD chrome at {lw}x{lh}"
                );
                assert!(!lay.buttons.is_empty());
                for (r, spec) in &lay.buttons {
                    assert!(
                        r[0] >= px + 12.0 && r[0] + r[2] <= px + pw - 12.0,
                        "button '{}' overflows X in tab {tab} (admin={is_admin})",
                        spec.label
                    );
                    assert!(
                        r[1] >= py + 36.0 && r[1] + r[3] <= py + ph - 12.0,
                        "button '{}' overflows Y in tab {tab} (admin={is_admin})",
                        spec.label
                    );
                }
            }
        }
    }
    // Non-admin must never receive Admin tab sections even if tab index 3 is requested.
    let non_admin = sections_for_tab(3, false);
    assert!(non_admin.iter().all(|s| !s.heading.contains("Server Control")));
    let admin = sections_for_tab(3, true);
    assert!(admin.iter().any(|s| s.heading.contains("Server Control")));
}
