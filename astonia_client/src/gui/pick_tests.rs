use super::*;
use crate::display::window::with_view;
use crate::gui::layout::{CBut, CDot, gui_update_top_layout};
use crate::gui::panels::CSklTab;
use crate::gui::state::with_gui_panel;
use crate::with_render_cfg;

fn setup_test_gui_layout(xres: i32, yres: i32) {
    let x_offset = (xres - 800) / 2;
    let y_offset = (yres - 600) / 2;
    with_view(|v| {
        v.XRES = xres;
        v.YRES = yres;
        v.x_offset = x_offset;
        v.y_offset = y_offset;
    });
    GUI_BUFS.with_borrow_mut(|b| {
        b.dot_vec.clear();
        let mut dot: CDot = unsafe { std::mem::zeroed() };
        dot.x = 800;
        dot.y = 600;
        b.dot_vec.resize(32, dot);
        b.but_vec.clear();
        let mut empty_but: CBut = unsafe { std::mem::zeroed() };
        empty_but.x = -9999;
        empty_but.y = -9999;
        b.but_vec.resize(MAX_BUT, empty_but);
        b.skltab_vec.clear();
        for i in 0..16 {
            let mut row: CSklTab = unsafe { std::mem::zeroed() };
            row.v = i;
            row.button = 1;
            row.barsize = 20;
            b.skltab_vec.push(row);
        }
    });
    with_gui_panel(|p| {
        p.skltab_cnt = 16;
        p.skltab_max = 16;
        p.skloff = 0;
        p.max_skloff = 4;
        p.invoff = 0;
        p.max_invoff = 6;
        p.display_help = 0;
        p.display_quest = 0;
    });
    CON.with_borrow_mut(|c| c.cnt = 0);
    gui_update_top_layout();
}

#[test]
fn bag_drawer_hits_all_16_slots_across_resolutions_without_hidden_skills_bleed() {
    for &(xres, yres) in &[(960, 540), (1360, 570), (1920, 1080)] {
        setup_test_gui_layout(xres, yres);
        with_render_cfg(|c| c.drawer_mode = 1); // Bag open, Skills CLOSED

        for idx in 0..16 {
            let b = BUT_INV_BEG + idx;
            let (bx, by) = GUI_BUFS.with_borrow(|bufs| (bufs.but_vec[b].x, bufs.but_vec[b].y));
            // Center and near-corner of every 4x4 slot must resolve to that exact inventory slot,
            // never to a hidden Skills row and never clipped by legacy y >= 600 bounds.
            assert_eq!(
                get_near_button(bx, by),
                b as i32,
                "inv slot {idx} center failed at {xres}x{yres} ({bx},{by})"
            );
            assert_eq!(
                get_near_button(bx + 15, by + 15),
                b as i32,
                "inv slot {idx} corner failed at {xres}x{yres}"
            );
            // Right-clicking an inventory slot must never trigger a hidden skill description.
            assert_eq!(
                get_skl_look(bx, by),
                -1,
                "hidden skills leaked into get_skl_look over inv slot {idx} at {xres}x{yres}"
            );
        }

        // All 12 paperdoll slots must also resolve cleanly.
        for idx in 0..12 {
            let b = BUT_WEA_BEG + idx;
            let (bx, by) = GUI_BUFS.with_borrow(|bufs| (bufs.but_vec[b].x, bufs.but_vec[b].y));
            assert_eq!(
                get_near_button(bx, by),
                b as i32,
                "wear slot {idx} failed at {xres}x{yres}"
            );
        }

        // Gold & Junk footer buttons must work even on 1080p where y > 600.
        let (gx, gy, jx, jy) = GUI_BUFS.with_borrow(|bufs| {
            (bufs.but_vec[67].x, bufs.but_vec[67].y, bufs.but_vec[68].x, bufs.but_vec[68].y)
        });
        assert_eq!(get_near_button(gx, gy), 67, "Gold button failed at {xres}x{yres}");
        assert_eq!(get_near_button(jx, jy), 68, "Junk button failed at {xres}x{yres}");
    }
}

#[test]
fn skills_drawer_hits_and_looks_only_when_skills_drawer_is_active() {
    setup_test_gui_layout(1360, 570);
    let (sx, sy) =
        GUI_BUFS.with_borrow(|b| (b.but_vec[BUT_SKL_BEG + 2].x, b.but_vec[BUT_SKL_BEG + 2].y));

    // Drawer closed -> no button, no skill look
    with_render_cfg(|c| c.drawer_mode = 0);
    assert_eq!(get_near_button(sx + 60, sy), -1);
    assert_eq!(get_skl_look(sx + 60, sy), -1);

    // Skills open -> hits skill row and returns skill index on right-click look
    with_render_cfg(|c| c.drawer_mode = 2);
    assert_eq!(get_near_button(sx + 60, sy), (BUT_SKL_BEG + 2) as i32);
    assert_eq!(get_skl_look(sx + 60, sy), 2);

    // Help or Quest open -> Skills drawer hidden and non-interactive
    with_gui_panel(|p| p.display_help = 1);
    assert_eq!(get_near_button(sx + 60, sy), -1);
    assert_eq!(get_skl_look(sx + 60, sy), -1);
    with_gui_panel(|p| p.display_help = 0);

    // Shop/Container open -> Skills hidden even if drawer_mode == 2
    CON.with_borrow_mut(|c| c.cnt = 10);
    assert_eq!(get_skl_look(sx + 60, sy), -1);
    CON.with_borrow_mut(|c| c.cnt = 0);
}

#[test]
fn active_gui_panels_enforces_mutual_exclusion() {
    assert_eq!(active_gui_panels(0, false, false), (false, false, false));
    assert_eq!(active_gui_panels(1, false, false), (true, false, false));
    assert_eq!(active_gui_panels(2, false, false), (false, false, true));
    assert_eq!(active_gui_panels(3, false, false), (false, false, false));
    // Shop/Container opens Bag + Container and hides Skills
    assert_eq!(active_gui_panels(2, true, false), (true, true, false));
    // Help/Quest hides Bag, Container, and Skills cleanly
    assert_eq!(active_gui_panels(1, true, true), (false, false, false));
    assert_eq!(active_gui_panels(2, false, true), (false, false, false));
}

#[test]
fn help_or_quest_open_does_not_shift_world_picking_and_edge_sink_is_safe() {
    setup_test_gui_layout(1360, 570);
    crate::gui::math::set_mapoff(400, 270, 0, 0);
    with_gui_panel(|p| {
        p.display_help = 0;
        p.display_quest = 0;
    });
    let base = get_near_ground(400, 270);
    with_gui_panel(|p| p.display_help = 1);
    assert_eq!(get_near_ground(400, 270), base, "opening Help must not shift world mouse picking");
    with_gui_panel(|p| {
        p.display_help = 0;
        p.display_quest = 1;
    });
    assert_eq!(
        get_near_ground(400, 270),
        base,
        "opening Quest Log must not shift world mouse picking"
    );
    with_gui_panel(|p| p.display_quest = 0);

    // `get_sink` at all 4 map corners with axis-aligned movement must never underflow/OOB.
    let zero_cell: crate::net::server_map::CMap = unsafe { std::mem::zeroed() };
    let mut cmap = vec![zero_cell; MAPDX * MAPDY];
    for &(mn, dx, dy) in &[
        (0usize, 10i8, 0i8),
        (MAPDX - 1, 10, 0),
        (0, 0, -10),
        (MAPDX * MAPDY - 1, -10, 0),
        (MAPDX * MAPDY - 1, 0, 10),
    ] {
        cmap[mn].xadd = dx;
        cmap[mn].yadd = dy;
        let _ = crate::game::map::get_sink(mn as i32, cmap.as_ptr());
    }

    // `trans_x`/`trans_y` with identical start and end tile must return screen coords, not fixed-point.
    let tx = crate::game::overlays::trans_x(100, 100, 100, 100, 128, 0);
    let ty = crate::game::overlays::trans_y(100, 100, 100, 100, 128, 0);
    assert!(tx.abs() < 50_000 && ty.abs() < 50_000, "trans_x/y leaked fixed-point ({tx},{ty})");
}

#[test]
fn chaos_fixes_teleport_labels_match_server() {
    use crate::gui::layout::modern_teleport_world_label;
    assert_eq!(modern_teleport_world_label(3), Some("Isara"));
    assert_eq!(modern_teleport_world_label(8), Some("Zalina"));
    assert_eq!(modern_teleport_world_label(20), Some("Forest"));
    assert_eq!(modern_teleport_world_label(21), Some("Exkordon"));
    assert_eq!(modern_teleport_world_label(25), Some("Arkhata"));
}
