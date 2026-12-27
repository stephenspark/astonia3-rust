use super::*;

const SAMPLE_MANIFEST: &str = r#"
# Skeleton HD character manifest
archetype = 8
name = "Skeleton Warrior"
frame_w = 192
frame_h = 192
display_w = 88.0
display_h = 88.0
foot_x = 0.50
foot_y = 0.80

[anim.idle]
file = "idle.png"
dirs = 8
frames = 16
fps = 12.0
loop = true

[anim.walk]
file = "walk.png"
dirs = 8
frames = 24

[anim.attack1]
file = "attack1.png"
dirs = 8
frames = 16

[anim.cast]
file = "cast.png"
dirs = 4
frames = 16

[anim.death]
file = "death.png"
dirs = 8
frames = 20
"#;

#[test]
fn parses_manifest_with_variable_frame_counts() {
    let m = parse_manifest(SAMPLE_MANIFEST, 99).expect("parse sample manifest");
    assert_eq!(m.archetype, 8);
    assert_eq!(m.name, "Skeleton Warrior");
    assert_eq!(m.frame_w, 192);
    assert_eq!(m.frame_h, 192);
    assert!((m.display_w - 88.0).abs() < 0.001);
    assert!((m.foot_y - 0.80).abs() < 0.001);
    assert_eq!(m.anims["walk"].frames, 24);
    assert_eq!(m.anims["cast"].dirs, 4);
    assert_eq!(m.anims["death"].frames, 20);
    assert!(m.anims["idle"].looping);
}

#[test]
fn resolves_24_frame_walk_with_subtick_alpha() {
    let m = parse_manifest(SAMPLE_MANIFEST, 8).unwrap();
    // Halfway through a 16-tick walk -> frame 12 of 24
    let f = m.resolve_frame(1, 3, 8, 16, 0.0, 0.0, 0).unwrap();
    assert_eq!(f.file, "walk.png");
    assert_eq!(f.row, 3);
    assert_eq!(f.frame, 12);

    // Sub-tick midpoint advances smoothly to frame 12 -> 13
    let f2 = m.resolve_frame(1, 3, 8, 16, 0.75, 0.0, 0).unwrap();
    assert_eq!(f2.frame, 13);
}

#[test]
fn resolves_two_phase_cast_and_4dir_mapping() {
    let m = parse_manifest(SAMPLE_MANIFEST, 8).unwrap();
    // Action 10 = cast start (0..0.5 of 16 frames = 0..7), dir 5 -> 4-dir row 2
    let f_start = m.resolve_frame(10, 5, 0, 16, 0.0, 0.0, 0).unwrap();
    assert_eq!(f_start.file, "cast.png");
    assert_eq!(f_start.row, 2);
    assert_eq!(f_start.frame, 0);

    // Action 11 = cast release (0.5..1.0 of 16 frames = 8..15)
    let f_end = m.resolve_frame(11, 5, 0, 16, 0.0, 0.0, 0).unwrap();
    assert_eq!(f_end.file, "cast.png");
    assert_eq!(f_end.row, 2);
    assert_eq!(f_end.frame, 8);
}

#[test]
fn resolves_fallback_attack_and_clamped_death() {
    let m = parse_manifest(SAMPLE_MANIFEST, 8).unwrap();
    // attack2 falls back to attack1 when absent
    let atk2 = m.resolve_frame(5, 7, 4, 16, 0.0, 0.0, 0).unwrap();
    assert_eq!(atk2.file, "attack1.png");
    assert_eq!(atk2.row, 7);
    assert_eq!(atk2.frame, 4);

    // death at step >= duration clamps cleanly to last frame (19)
    let dead = m.resolve_frame(50, 2, 24, 16, 0.5, 0.0, 0).unwrap();
    assert_eq!(dead.file, "death.png");
    assert_eq!(dead.row, 2);
    assert_eq!(dead.frame, 19);
}

#[test]
fn computes_half_texel_inset_uv_rect() {
    // 16 cols × 8 rows @ 192×192 => 3072 × 1536
    let uv = compute_sheet_uv(2, 5, 192, 192, 3072, 1536);
    assert!((uv[0] - (5.0 * 192.0 + 0.5) / 3072.0).abs() < 1e-6);
    assert!((uv[1] - (2.0 * 192.0 + 0.5) / 1536.0).abs() < 1e-6);
    assert!((uv[2] - (6.0 * 192.0 - 0.5) / 3072.0).abs() < 1e-6);
    assert!((uv[3] - (3.0 * 192.0 - 0.5) / 1536.0).abs() < 1e-6);
}

#[test]
fn tint_respects_darkness_freeze_and_stealth_grid() {
    let bright = compute_char_tint(SpriteShade::neutral(), 0, 0);
    assert!((bright[0] - 1.0).abs() < 0.05);
    assert!((bright[3] - 1.0).abs() < 1e-6);

    let dark_shade = SpriteShade { ml: 2, ..SpriteShade::neutral() };
    let dark = compute_char_tint(dark_shade, 0, 0);
    assert!(dark[0] < bright[0] * 0.4);

    let frozen = compute_char_tint(SpriteShade::neutral(), 6, 0);
    assert!(frozen[2] > frozen[0] * 1.4);

    let stealth = compute_char_tint(SpriteShade::neutral(), 0, 1);
    assert!(stealth[3] < 0.6);
}
