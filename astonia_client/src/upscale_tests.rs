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

#[test]
fn png_disk_cache_tracks_world_fallbacks_and_ignores_ui_or_alias_ids() {
    let mut cache = PngDiskCache::new();
    cache.available_ids.insert(14060);
    cache.available_ids.insert(14061);

    cache.begin_world_pass();
    cache.record_world_sprite(14060, true, true); // HD hit
    cache.record_world_sprite(14061, false, true); // available on disk, pending decode
    cache.record_world_sprite(16243, false, true); // missing -> pak fallback
    cache.record_world_sprite(16243, false, true); // deduplicated
    cache.record_world_sprite(104, false, true); // UI/overlay < 10_000 -> ignored
    cache.record_world_sprite(59200, false, true); // alias >= 59_000 -> ignored
    cache.end_world_pass();

    let (hits, pending, fallbacks) = cache.hd_stats_snapshot();
    assert_eq!(hits, 1);
    assert_eq!(pending, 1);
    assert_eq!(fallbacks, vec![16243]);

    // When HD mode is disabled, even available sprites report as pak fallbacks
    cache.begin_world_pass();
    cache.record_world_sprite(14060, false, false);
    cache.end_world_pass();
    let (hits2, pending2, fallbacks2) = cache.hd_stats_snapshot();
    assert_eq!(hits2, 0);
    assert_eq!(pending2, 0);
    assert_eq!(fallbacks2, vec![14060]);
}

#[test]
fn png_disk_cache_reload_rescans_dir_and_bumps_static_generation() {
    let tmp = std::env::temp_dir().join(format!("astonia_hd_reload_test_{}", std::process::id()));
    let bucket = tmp.join("00014000");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&bucket).unwrap();

    let mut cache = PngDiskCache::new();
    assert_eq!(cache.reload_in_dir(&tmp), 0);

    // Add a valid 1x1 PNG on disk and reload
    let png_path = bucket.join("00014060.png");
    let file = File::create(&png_path).unwrap();
    let mut enc = png::Encoder::new(file, 1, 1);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(&[12, 34, 56, 255]).unwrap();
    drop(writer);

    let count = cache.reload_in_dir(&tmp);
    assert_eq!(count, 1);
    assert!(cache.available_ids.contains(&14060));

    let gen_before = crate::net::server_map::map_static_generation();
    crate::hd_reload_art();
    assert!(crate::net::server_map::map_static_generation() > gen_before);

    let gen_before_toggle = crate::net::server_map::map_static_generation();
    crate::hd_set_sprites_enabled(false);
    assert!(crate::net::server_map::map_static_generation() > gen_before_toggle);
    crate::hd_set_sprites_enabled(true);

    let _ = fs::remove_dir_all(&tmp);
}
