use super::*;

#[test]
fn replacement_hd_png_preserves_rgba_when_unmodified() {
    let src = vec![200, 40, 60, 255, 0, 0, 0, 0];
    let out = apply_replacement_hd_png(&src, 2, 1, 0, 0, 0, 0);
    assert_eq!(out, src);
}

#[test]
fn replacement_hd_png_applies_freeze_and_grid_masks() {
    let src = vec![
        200, 100, 100, 255,
        200, 100, 100, 255,
        200, 100, 100, 255,
        200, 100, 100, 255,
    ];
    let out = apply_replacement_hd_png(&src, 2, 2, DDFX_LEFTGRID, 16, 0, 0);
    // (0,0) kept & chilled (blue rises, red drops)
    assert_eq!(out[3], 255);
    assert!(out[0] < 200);
    assert!(out[2] > 100);
    // (1,0) masked out by LEFTGRID
    assert_eq!(out[4 + 3], 0);
    // (0,1) masked out by LEFTGRID
    assert_eq!(out[8 + 3], 0);
    // (1,1) kept
    assert_eq!(out[12 + 3], 255);
}
