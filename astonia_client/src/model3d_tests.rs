use super::*;
use std::path::Path;

#[test]
fn zdir_yaw_and_shortest_arc_slerp_match_astonia_directions() {
    assert!((zdir_to_yaw(1) - 0.0).abs() < 1e-6); // South = facing camera
    assert!((zdir_to_yaw(0) - PI * 0.25).abs() < 1e-6); // SE = +45 deg
    assert!((zdir_to_yaw(3) - (-PI * 0.5)).abs() < 1e-6); // West = -90 deg
    assert!((zdir_to_yaw(5) - (-PI)).abs() < 1e-6); // North = 180 deg

    // Wrapping across +/-PI takes the short 20-degree arc, not 340 degrees
    let d = angle_diff(PI - 0.17, -PI + 0.17);
    assert!((d - 0.34).abs() < 1e-4);
}

#[test]
fn entity_tracker_smoothly_slews_yaw_and_crossfades_clips() {
    let mut tr = EntityAnimTracker::default();
    let (y0, c0, _, b0) = tr.update(42, 0.0, 0, 0.1, 1.0);
    assert!((y0 - 0.0).abs() < 1e-6);
    assert_eq!(c0, 0);
    assert!(b0.is_none());

    // Switch to walk clip (1) and turn 90 deg after 16ms -> smooth partial turn & active cross-fade
    let (y1, c1, _, b1) = tr.update(42, PI * 0.5, 1, 0.05, 1.016);
    assert!(y1 > 0.1 && y1 < PI * 0.5);
    assert_eq!(c1, 1);
    let (prev_clip, _, weight) = b1.expect("expected active crossfade");
    assert_eq!(prev_clip, 0);
    assert!(weight > 0.9);
}

#[test]
fn loads_real_skeleton_glb_with_skin_and_all_five_clips() {
    let path = Path::new("../assets/models/chars/8/model.glb");
    if !path.is_file() {
        return;
    }
    let asset = load_glb_file(8, path).expect("load Skeleton Warrior model.glb");
    assert!(asset.vertices.len() > 500, "expected detailed 3D mesh");
    assert!(asset.indices.len() > 1000);
    assert!(asset.joints.len() >= 10 && asset.joints.len() <= MAX_JOINTS_PER_CHAR);
    for key in ["idle", "walk", "attack1", "cast", "death"] {
        assert!(asset.clip_map.contains_key(key), "missing clip '{key}' in model.glb");
    }

    // Verify grounded bounding box in Astonia canonical space (+Z up, feet at Z=0, ~1.85m tall)
    let mut palette = [MAT4_IDENTITY; MAX_JOINTS_PER_CHAR];
    let idle_idx = asset.clip_map["idle"];
    asset.eval_blended_palette(idle_idx, 0.25, None, &mut palette);
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;
    for v in &asset.vertices {
        let m = palette[v.joints[0] as usize];
        let p = mat4_transform_point(m, v.pos);
        min_z = min_z.min(p[2]);
        max_z = max_z.max(p[2]);
    }
    assert!(min_z > -0.25 && min_z < 0.25, "feet should rest near Z=0, got min_z={min_z}");
    assert!(max_z > 1.5 && max_z < 2.2, "height should be ~1.85m, got max_z={max_z}");
}

#[test]
fn all_repo_character_glbs_load_with_five_clips_and_patina_colors() {
    let root = Path::new("../assets/models/chars");
    if !root.is_dir() {
        return;
    }
    let paths = scan_model_paths(root);
    assert!(paths.len() >= 50, "expected full character roster, found {}", paths.len());

    for (nr, path) in &paths {
        let asset = load_glb_file(*nr, path)
            .unwrap_or_else(|e| panic!("failed to load archetype {nr} ({}): {e}", path.display()));
        assert!(!asset.vertices.is_empty(), "archetype {nr} has no vertices");
        assert!(!asset.primitives.is_empty(), "archetype {nr} has no primitives");
        assert!(
            !asset.joints.is_empty() && asset.joints.len() <= MAX_JOINTS_PER_CHAR,
            "archetype {nr} has {} joints",
            asset.joints.len()
        );
        for clip in ["idle", "walk", "attack1", "cast", "death"] {
            assert!(asset.clip_map.contains_key(clip), "archetype {nr} missing clip '{clip}'");
        }
        let has_colored_vert = asset
            .vertices
            .iter()
            .any(|v| (v.color[0] - 1.0).abs() > 0.02 || (v.color[1] - 1.0).abs() > 0.02);
        assert!(has_colored_vert, "archetype {nr} missing exported COLOR_0 patina colors");
    }

    assert_eq!(resolve_model_alias(113), 5);
    assert_eq!(resolve_model_alias(77), 76);
    assert_eq!(resolve_model_alias(86), 86);
}

#[test]
fn decode_irgb_dye_handles_undyed_and_vivid_channels() {
    assert_eq!(decode_irgb_dye(0), None);
    let blue = decode_irgb_dye(0x001F).expect("cobalt blue");
    assert!(blue[2] > 0.95 && blue[0] < 0.05 && blue[1] < 0.05);
    let gold = decode_irgb_dye(0x730C).expect("golden blonde");
    assert!(gold[0] > gold[1] && gold[1] > gold[2]);
}

#[test]
fn walk_animation_stays_continuous_across_tile_boundaries_and_brief_idle_gaps() {
    let mut tr = EntityAnimTracker::default();
    // Walking step 1
    let (_, c0, t0, _) = tr.update_full(99, 0.0, 1, 0.1, 0.75, true, false, 10.00);
    assert_eq!(c0, 1);
    // Walking step 2 (server resets raw clip_time to 0.0 on new tile — phase must keep advancing!)
    let (_, c1, t1, _) = tr.update_full(99, 0.0, 1, 0.0, 0.75, true, false, 10.05);
    assert_eq!(c1, 1);
    assert!(t1 > t0, "continuous walk phase should advance past tile reset ({t0} -> {t1})");
    // Brief 30ms idle gap between tile steps -> grace window keeps walk clip active (no hitch!)
    let (_, c2, t2, _) = tr.update_full(99, 0.0, 0, 0.0, 0.75, false, true, 10.08);
    assert_eq!(c2, 1, "brief 1-tick idle gap should hold walk clip");
    assert!(t2 > t1);
    // Sustained idle after grace window -> transitions cleanly to idle clip 0
    let (_, c3, _, b3) = tr.update_full(99, 0.0, 0, 0.2, 2.0, false, true, 10.22);
    assert_eq!(c3, 0);
    assert!(b3.is_some(), "should cross-fade smoothly from walk into idle");
}

#[test]
fn player_models_expose_hand_sockets_and_item_props_load() {
    for nr in [86, 76, 85] {
        let p = Path::new("../assets/models/chars").join(nr.to_string()).join("model.glb");
        if !p.is_file() {
            continue;
        }
        let asset = load_glb_file(nr, &p).expect("load player glb");
        assert!(asset.socket_r.is_some(), "player {nr} missing weapon.R socket");
        assert!(asset.socket_l.is_some(), "player {nr} missing weapon.L socket");
        let mut pal = [MAT4_IDENTITY; MAX_JOINTS_PER_CHAR];
        let (sr, sl) = asset.eval_blended_palette_with_sockets(0, 0.0, None, &mut pal);
        let pr = mat4_transform_point(sr.expect("socket_r mat"), [0.0, 0.0, 0.0]);
        let pl = mat4_transform_point(sl.expect("socket_l mat"), [0.0, 0.0, 0.0]);
        assert!(pr[2] > 0.5 && pr[2] < 1.4, "socket_r height out of range: {pr:?}");
        assert!(pl[2] > 0.5 && pl[2] < 1.4, "socket_l height out of range: {pl:?}");
    }
    let items_dir = Path::new("../assets/models/items");
    if items_dir.is_dir() {
        for eid in 1u8..=11u8 {
            let p = items_dir.join(eid.to_string()).join("model.glb");
            let item = load_item_glb_file(eid, &p)
                .unwrap_or_else(|e| panic!("failed to load item {eid}: {e}"));
            assert!(!item.vertices.is_empty(), "item {eid} has no vertices");
            assert_eq!(item.root_fix, MAT4_IDENTITY);
        }
    }
}
