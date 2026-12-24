use super::*;

#[test]
fn compute_dst_rect_letterboxes_and_pillarboxes() {
    let exact = compute_dst_rect(1600, 1200, 800, 600);
    assert_eq!((exact.x, exact.y, exact.w, exact.h), (0, 0, 1600, 1200));

    // Wider window -> pillarbox (left/right bars)
    let wide = compute_dst_rect(1600, 600, 800, 600);
    assert_eq!((wide.x, wide.y, wide.w, wide.h), (400, 0, 800, 600));

    // Taller window -> letterbox (top/bottom bars)
    let tall = compute_dst_rect(800, 1200, 800, 600);
    assert_eq!((tall.x, tall.y, tall.w, tall.h), (0, 300, 800, 600));
}

#[test]
fn compute_viewport_size_clamps_and_keeps_even_dimensions() {
    // Classic 4:3 disables dynamic expansion
    assert_eq!(compute_viewport_size(1920, 1080, false, 1.0, true), (800, 600));

    // Ultrawide 2752x1152 clamps width to 1360 and keeps height >= 540
    let (uw, uh) = compute_viewport_size(2752, 1152, true, 1.0, true);
    assert_eq!(uw % 2, 0);
    assert_eq!(uh % 2, 0);
    assert!((800..=1360).contains(&uw));
    assert!((540..=670).contains(&uh));

    // Classic HUD enforces min height 600
    let (cw, ch) = compute_viewport_size(2752, 1152, true, 1.0, false);
    assert!((800..=1360).contains(&cw));
    assert!((600..=670).contains(&ch));
}
