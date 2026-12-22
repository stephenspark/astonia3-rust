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
