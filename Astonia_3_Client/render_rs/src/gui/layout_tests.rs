use super::*;

#[test]
fn modern_drawer_rects_fit_above_mp_globe_960x540() {
    let (bag, con, _skl) = compute_modern_drawer_rects(960, 540, 80, -30);
    // Bag width 358, height 244
    assert_eq!(bag[2] - bag[0], 358);
    assert_eq!(bag[3] - bag[1], 244);
    // Container width 198, height 244, docked 4px left of bag
    assert_eq!(con[2] - con[0], 198);
    assert_eq!(con[3] - con[1], 244);
    assert_eq!(bag[0] - con[2], 4);
    // Must stay clear above MP globe (screen_y = by1 + y_offset <= yres - 116)
    let bag_bottom_screen = bag[3] + (-30);
    assert!(bag_bottom_screen <= 540 - 116);
    assert!(bag[1] + (-30) >= 46);
}

#[test]
fn modern_drawer_rects_fit_1360x570_and_800x600() {
    let (bag_w, con_w, _) = compute_modern_drawer_rects(1360, 570, 280, -15);
    assert_eq!(bag_w[2] - bag_w[0], 358);
    assert_eq!(con_w[2] - con_w[0], 198);
    assert!(bag_w[3] + (-15) <= 570 - 116);

    let (bag_s, con_s, _) = compute_modern_drawer_rects(800, 600, 0, 0);
    assert_eq!(bag_s[2], 786);
    assert_eq!(bag_s[0], 428);
    assert_eq!(con_s[2], 424);
    assert_eq!(con_s[0], 226);
    assert!(bag_s[3] <= 600 - 116);
}

#[test]
fn skills_drawer_stays_in_right_zone_clear_of_companion() {
    let (_, _, skl_960) = compute_modern_drawer_rects(960, 540, 80, -30);
    let skl_960_screen_x0 = skl_960[0] + 80;
    let skl_960_screen_y1 = skl_960[3] - 30;
    // Companion occupies left x=12..212; Skills must sit cleanly in the right zone!
    assert!(skl_960_screen_x0 > 220, "Skills must not overlap Companion on left");
    assert!(skl_960_screen_y1 <= 540 - 116, "Skills must clear bottom dock");

    let (_, _, skl_w) = compute_modern_drawer_rects(1360, 570, 280, -15);
    assert!(skl_w[0] + 280 > 220);
    assert_eq!(skl_w[2] + 280, 1360 - 14);
}

#[test]
fn paperdoll_slots_and_footer_buttons_stay_inside_bag_canvas() {
    let (bag, _, _) = compute_modern_drawer_rects(960, 540, 80, -30);
    let inner_l = bag[0] + 13;
    let inner_r = bag[2] - 13;
    let inner_t = bag[1] + 35;
    let inner_b = bag[3] - 13;

    let mut seen = std::collections::HashSet::new();
    for i in 0..12 {
        let (x, y) = modern_paperdoll_slot_pos(bag[0], bag[1], i);
        assert!(seen.insert((x, y)), "slot {i} overlapped another slot");
        assert!(x - 18 >= inner_l && x + 18 <= inner_r, "slot {i} x out of bounds");
        assert!(y - 18 >= inner_t && y + 18 <= inner_b, "slot {i} y out of bounds");
        // Equipment stays strictly left of center divider at bx0 + 148
        assert!(x + 18 <= bag[0] + 148, "slot {i} crossed divider");
    }

    let gld = modern_gold_rect(bag[0], bag[1]);
    let jnk = modern_junk_rect(bag[0], bag[1]);
    assert!(gld[0] >= bag[0] + 152 && gld[2] < jnk[0]);
    assert!(jnk[2] <= inner_r && jnk[3] <= inner_b);
}

#[test]
fn help_quest_rect_clears_minimap_and_dock_across_resolutions() {
    for (w, h, ox, oy) in
        [(800, 600, 0, 0), (960, 540, 80, -30), (1360, 570, 280, -15), (1280, 720, 240, 60)]
    {
        let [x0, y0, x1, y1] = compute_modern_help_quest_rect(w, h, ox, oy);
        assert_eq!(x1 - x0, 332);
        assert!(y1 - y0 >= 220 && y1 - y0 <= 376, "res {w}x{h} height={}", y1 - y0);
        assert!(x1 + ox <= w - 14);
        assert!(y0 + oy >= 188, "res {w}x{h} top={} must clear minimap", y0 + oy);
        assert!(y1 + oy <= h - 50, "res {w}x{h} bottom={} must clear nav strip", y1 + oy);
    }
}

#[test]
fn help_quest_hit_test_covers_both_columns_tabs_and_reopen() {
    let sz = (332, 376);
    let (pw, ph) = sz;
    assert_eq!(hit_test_modern_help_quest((pw - 24, 22), sz, 1, 0, 0, 1), HelpQuestHit::Close);
    assert_eq!(hit_test_modern_help_quest((pw - 90, ph - 20), sz, 1, 0, 0, 1), HelpQuestHit::Prev);
    assert_eq!(hit_test_modern_help_quest((pw - 40, ph - 20), sz, 1, 0, 0, 1), HelpQuestHit::Next);
    // Left column topic 0 (Accounts -> page 2) and Right column topic 12 (Leaving -> page 14)
    assert_eq!(hit_test_modern_help_quest((40, 152), sz, 1, 0, 0, 1), HelpQuestHit::HelpTopic(2));
    assert_eq!(hit_test_modern_help_quest((200, 152), sz, 1, 0, 0, 1), HelpQuestHit::HelpTopic(14));
    assert_eq!(
        hit_test_modern_help_quest((200, 152 + 10 * 15), sz, 1, 0, 0, 1),
        HelpQuestHit::HelpTopic(24)
    );
    // Back pill on topic page
    assert_eq!(hit_test_modern_help_quest((40, 48), sz, 5, 0, 0, 1), HelpQuestHit::BackToIndex);
    // Quest tabs & Re-Open chip
    assert_eq!(hit_test_modern_help_quest((50, 48), sz, 0, 10, 0, 1), HelpQuestHit::TabQuests);
    assert_eq!(hit_test_modern_help_quest((150, 48), sz, 0, 1, 0, 1), HelpQuestHit::TabShrines);
    assert_eq!(
        hit_test_modern_help_quest((pw - 50, 82), sz, 0, 1, 0b1, 1),
        HelpQuestHit::QuestReopen(0)
    );
    assert_eq!(hit_test_modern_help_quest((pw - 50, 82), sz, 0, 1, 0, 1), HelpQuestHit::Inside);
    // Every help topic 2..=24 has content
    assert_eq!(crate::game::help::HELP_TOPIC_TITLES.len(), 23);
    for pg in 2..=24 {
        assert!(!crate::game::help::help_page_sections(pg).is_empty(), "help page {pg} empty");
    }
}

#[test]
fn modern_popups_fit_and_hit_test_cleanly_across_resolutions() {
    for (w, h) in [(800, 600), (960, 540), (1360, 570), (1280, 720)] {
        let cr = compute_modern_color_rect(w, h);
        assert_eq!(cr[2] - cr[0], 316);
        assert_eq!(cr[3] - cr[1], 252);
        assert!(cr[0] >= 0 && cr[2] <= w && cr[1] >= 46 && cr[3] <= h);

        let tr = compute_modern_teleport_rect(w, h);
        assert_eq!(tr[2] - tr[0], 548);
        assert_eq!(tr[3] - tr[1], 398);
        assert!(tr[0] >= 0 && tr[2] <= w && tr[1] >= 8 && tr[3] <= h);

        let tut = compute_modern_tutor_rect(w, h, false, 2);
        assert!(tut[0] >= 8 && tut[2] <= w - 8 && tut[1] == 44);
        assert!(tut[3] - tut[1] >= 46 && tut[3] - tut[1] <= 112);
    }

    let cr = compute_modern_color_rect(1280, 720);
    assert_eq!(hit_test_modern_color(cr[0] + 30, cr[1] + 52, cr), (1, 0)); // Shirt
    assert_eq!(hit_test_modern_color(cr[0] + 85, cr[1] + 52, cr), (2, 0)); // Pants
    assert_eq!(hit_test_modern_color(cr[0] + 138, cr[1] + 52, cr), (3, 0)); // Hair
    assert_eq!(hit_test_modern_color(cr[0] + 34, cr[1] + 88, cr), (4, 1)); // R=1
    assert_eq!(hit_test_modern_color(cr[0] + 150, cr[1] + 88, cr), (4, 31)); // R=31
    assert_eq!(hit_test_modern_color(cr[0] + 40, cr[3] - 24, cr), (7, 0)); // Cancel
    assert_eq!(hit_test_modern_color(cr[2] - 40, cr[3] - 24, cr), (8, 0)); // Apply
    assert_eq!(hit_test_modern_color(cr[0] - 5, cr[1] - 5, cr), (-1, 0));

    let tut = compute_modern_tutor_rect(1280, 720, true, 3);
    assert_eq!(tut[1], 62);
    assert_eq!(hit_test_modern_tutor(tut[2] - 10, tut[1] + 10, tut), 1);
    assert_eq!(hit_test_modern_tutor(tut[0] + 20, tut[1] + 20, tut), 0);
    assert_eq!(hit_test_modern_tutor(tut[0] - 5, tut[1] + 20, tut), -1);

    let tr = compute_modern_teleport_rect(1280, 720);
    assert_eq!(hit_test_modern_teleport_frame(tr[2] - 24, tr[1] + 22, tr), 1); // Close
    assert_eq!(hit_test_modern_teleport_frame(tr[2] - 80, tr[1] + 22, tr), 2); // Clan toggle
    assert_eq!(hit_test_modern_teleport_frame(tr[0] + 50, tr[1] + 100, tr), 0);
    assert_eq!(hit_test_modern_teleport_frame(tr[0] - 5, tr[1] + 100, tr), -1);
}

#[test]
fn teleport_pin_positions_stay_in_bounds_and_distinct() {
    let mut seen = std::collections::HashSet::new();
    for idx in [0, 2, 3, 4, 5, 6, 7, 8, 9, 12, 13, 14, 15, 16, 17, 20, 21, 22, 23, 24, 25] {
        let (x, y) = modern_teleport_pin_pos(0, idx).expect("world pin missing");
        assert!(
            (10..=510).contains(&x) && (10..=310).contains(&y),
            "world pin {idx} out of bounds: ({x},{y})"
        );
        assert!(seen.insert((x, y)), "world pin {idx} overlaps another pin");
    }
    for idx in 0..16 {
        let (x, y) = modern_teleport_pin_pos(1, idx).expect("clan pin missing");
        assert!(
            (325..=510).contains(&x) && (28..=145).contains(&y),
            "clan pin {idx} out of bounds"
        );
        assert!(seen.insert((x, y)), "clan pin {idx} overlaps");
    }
    for idx in 0..26 {
        let (x, y) = modern_teleport_pin_pos(2, idx).expect("mirror pin missing");
        assert!(
            (325..=510).contains(&x) && (248..=312).contains(&y),
            "mirror pin {idx} out of bounds"
        );
        assert!(seen.insert((x, y)), "mirror pin {idx} overlaps");
    }
}
