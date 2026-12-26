use super::*;

#[test]
fn replacement_hd_png_preserves_rgba_when_unmodified() {
    let src = vec![200, 40, 60, 255, 0, 0, 0, 0];
    let out = apply_replacement_hd_png(&src, 2, 1, 0, 0, 0, 0, SpriteShade::neutral());
    assert_eq!(out, src);
}

#[test]
fn replacement_hd_png_applies_freeze_and_grid_masks() {
    let src = vec![200, 100, 100, 255, 200, 100, 100, 255, 200, 100, 100, 255, 200, 100, 100, 255];
    let out = apply_replacement_hd_png(&src, 2, 2, DDFX_LEFTGRID, 16, 0, 0, SpriteShade::neutral());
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

#[test]
fn replacement_hd_png_darkens_in_dim_light_and_inherits_underwater_tint() {
    let src = vec![200, 200, 200, 255];
    // Dark dungeon tile (ml = 2 -> LIGHTMULTI[2] = 4, very dim)
    let dark = SpriteShade { ml: 2, ll: 2, rl: 2, ul: 2, dl: 2, ..SpriteShade::neutral() };
    let out_dark = apply_replacement_hd_png(&src, 1, 1, 0, 0, 0, 0, dark);
    assert!(
        out_dark[0] < 60 && out_dark[1] < 60 && out_dark[2] < 60,
        "dark tile must dim HD PNG, got: {out_dark:?}"
    );
    assert_eq!(out_dark[3], 255);

    // Underwater blue tint (cb = 40) boosts blue and lowers red/green
    let uw = SpriteShade { cb: 40, ..SpriteShade::neutral() };
    let out_uw = apply_replacement_hd_png(&src, 1, 1, 0, 0, 0, 0, uw);
    assert!(
        out_uw[2] > out_uw[0] && out_uw[2] > out_uw[1],
        "underwater tint must shift HD PNG blue, got: {out_uw:?}"
    );
}
