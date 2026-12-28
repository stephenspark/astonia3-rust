use super::*;
use flate2::{Decompress, FlushDecompress};

#[test]
fn zlib_roundtrip_matches_client_window_bits() {
    let mut enc = FrameEncoder::new();
    let mut dec = Decompress::new(true);
    let payload = vec![SV_LOGINDONE; 200];
    let mut out = vec![0u8; 512];
    let before = enc.zlib.total_out();
    enc.zlib.compress(&payload, &mut out, FlushCompress::Sync).unwrap();
    let comp_len = (enc.zlib.total_out() - before) as usize;

    let mut decoded = vec![0u8; 512];
    let db = dec.total_out();
    dec.decompress(&out[..comp_len], &mut decoded, FlushDecompress::Sync).unwrap();
    let dlen = (dec.total_out() - db) as usize;
    assert_eq!(&decoded[..dlen], payload.as_slice());
}

#[test]
fn sv_ping_is_5_bytes() {
    let mut enc = FrameEncoder::new();
    enc.push_ping(0x1234_5678);
    assert_eq!(enc.pending_bytes(), &[SV_PING, 0x78, 0x56, 0x34, 0x12]);
}

#[test]
fn viewport_scroll_shifts_cells_and_emits_clear() {
    let mut vp = ClientViewport::new();
    let mut enc = FrameEncoder::new();
    vp.sync_origin_and_scroll(&mut enc, 100, 100);
    let center = DIST + DIST * MAPDX;
    vp.cells[center].cn = 42;
    vp.sync_origin_and_scroll(&mut enc, 101, 100);
    assert_eq!(vp.cells[center - 1].cn, 42);
    assert_eq!(enc.pending_bytes()[0], SV_SETORIGIN);
    assert!(enc.pending_bytes().contains(&SV_SCROLL_RIGHT));

    let mut enc2 = FrameEncoder::new();
    enc2.push_tile_char_clear(center - 1);
    assert_eq!(enc2.pending_bytes()[0], SV_MAP10 | SV_MAPPOS | 8);
    assert_eq!(enc2.pending_bytes().len(), 3);
}

#[test]
fn clear_cells_emits_zero_diffs_and_char_clears() {
    let mut vp = ClientViewport::new();
    let mut enc = FrameEncoder::new();
    let cell = DIST + DIST * MAPDX;
    vp.cells[cell].cn = 77;
    vp.clear_cells(&mut enc);
    assert_eq!(vp.cells[cell].cn, 0);
    assert_eq!(enc.pending_bytes(), &[SV_MAP10 | SV_MAPPOS | 8, cell as u8, (cell >> 8) as u8]);
}

#[test]
fn phase3_packet_lengths_match_client() {
    let mut enc = FrameEncoder::new();
    enc.push_teleport(&[0x05; 12]);
    assert_eq!(enc.pending_bytes().len(), 13);

    let mut enc = FrameEncoder::new();
    enc.push_questlog(&[0u8; MAXQUEST], &[0u32; 8], 0);
    assert_eq!(enc.pending_bytes().len(), 137);

    let mut enc = FrameEncoder::new();
    enc.push_companion(&[0u8; COMPANION_PKT_LEN]);
    assert_eq!(enc.pending_bytes().len(), 20);

    let mut enc = FrameEncoder::new();
    enc.push_ueffect(0b101);
    assert_eq!(enc.pending_bytes().len(), 9);

    let mut enc = FrameEncoder::new();
    enc.push_ceffect(0, &[1, 10, 100, 50]);
    assert_eq!(enc.pending_bytes().len(), 2 + 16);

    let mut enc = FrameEncoder::new();
    enc.push_tile_ef0(1234, 7);
    assert_eq!(enc.pending_bytes().len(), 7);

    let mut enc = FrameEncoder::new();
    enc.push_prof(&[0u8; P_MAX]);
    assert_eq!(enc.pending_bytes().len(), 21);

    let mut enc = FrameEncoder::new();
    enc.push_lookinv(76, 0, 0, 0, &[0u32; 12]);
    assert_eq!(enc.pending_bytes().len(), 65);

    let mut enc = FrameEncoder::new();
    enc.push_tickrate(astonia_proto::TICKS as u8);
    assert_eq!(enc.pending_bytes(), &[SV_TICKRATE, 60]);

    let mut enc = FrameEncoder::new();
    enc.push_sound(SFX_CLASH1, -450, 760);
    assert_eq!(enc.pending_bytes().len(), 13);
    assert_eq!(enc.pending_bytes()[0], astonia_proto::SV_SPECIAL);
    assert_eq!(u32::from_le_bytes(enc.pending_bytes()[1..5].try_into().unwrap()), SFX_CLASH1);
    assert_eq!(i32::from_le_bytes(enc.pending_bytes()[5..9].try_into().unwrap()), -450);
    assert_eq!(i32::from_le_bytes(enc.pending_bytes()[9..13].try_into().unwrap()), 760);
}

#[test]
fn sound_vol_pan_attenuates_pans_isometrically_and_culls_far_sources() {
    assert_eq!(sound_vol_pan(100, 100, 100, 100), Some((0, 0)));
    let (v_right, p_right) = sound_vol_pan(100, 100, 105, 95).unwrap();
    assert!(v_right < 0 && p_right > 0);
    let (v_left, p_left) = sound_vol_pan(100, 100, 95, 105).unwrap();
    assert_eq!(v_left, v_right);
    assert_eq!(p_left, -p_right);
    assert_eq!(sound_vol_pan(100, 100, 130, 100), None);
}

#[test]
fn flush_tick_emits_empty_heartbeat_and_single_frame() {
    use std::io::Read;
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let mut client = TcpStream::connect(addr).unwrap();
    client.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
    let (mut server, _) = listener.accept().unwrap();

    let mut enc = FrameEncoder::new();
    enc.flush_tick(&mut server).unwrap();
    let mut b = [0u8; 1];
    client.read_exact(&mut b).unwrap();
    assert_eq!(b[0], 0x40);

    enc.push_origin(10, 20);
    enc.flush_tick(&mut server).unwrap();
    let mut hdr = [0u8; 1];
    client.read_exact(&mut hdr).unwrap();
    assert_eq!(hdr[0] & 0xC0, 0x40);
    let len = (hdr[0] & 0x3F) as usize;
    let mut body = vec![0u8; len];
    client.read_exact(&mut body).unwrap();
    assert_eq!(body[0], SV_SETORIGIN);
}

#[test]
fn viewport_fast_path_skips_unchanged_static_scan_and_tracks_char_moves() {
    use crate::map::WorldMap;
    use crate::templates::TemplateCatalog;

    let world = World::from_map_and_templates(WorldMap::empty(32, 32), TemplateCatalog::default());
    let mut vp = ClientViewport::new();
    let mut enc = FrameEncoder::new();

    let c1 = VisibleChar {
        cn: 100,
        x: 10,
        y: 10,
        sprite: 86,
        action: 0,
        duration: 1,
        step: 0,
        dir: 2,
        hp_pct: 100,
        mana_pct: 100,
        shield_pct: 0,
        level: 1,
        name: "Hero".into(),
        c1: 0,
        c2: 0,
        c3: 0,
        clan: 0,
        pk_status: 0,
        rhand_equip: astonia_proto::EQUIP_SWORD,
        lhand_equip: astonia_proto::EQUIP_TORCH_LIT,
    };

    // Initial full sync emits tiles and character.
    vp.sync_viewport(
        &mut enc,
        &world,
        ViewportParams {
            ox: 10,
            oy: 10,
            radius: 4,
            player_light: 0,
            outdoor_dim: 0,
            no_fog_of_war: true,
            chars: std::slice::from_ref(&c1),
        },
    );
    assert!(!enc.pending_bytes().is_empty());

    // Steady tick with identical state uses fast path and emits 0 bytes.
    let mut enc2 = FrameEncoder::new();
    vp.sync_viewport(
        &mut enc2,
        &world,
        ViewportParams {
            ox: 10,
            oy: 10,
            radius: 4,
            player_light: 0,
            outdoor_dim: 0,
            no_fog_of_war: true,
            chars: std::slice::from_ref(&c1),
        },
    );
    assert!(enc2.pending_bytes().is_empty());

    // Moving a character on the fast path still emits clear + new tile updates.
    let mut c2 = c1.clone();
    c2.x = 11;
    let mut enc3 = FrameEncoder::new();
    vp.sync_viewport(
        &mut enc3,
        &world,
        ViewportParams {
            ox: 10,
            oy: 10,
            radius: 4,
            player_light: 0,
            outdoor_dim: 0,
            no_fog_of_war: true,
            chars: std::slice::from_ref(&c2),
        },
    );
    assert!(!enc3.pending_bytes().is_empty());
}

#[test]
fn viewport_fog_of_war_shows_full_wall_face_and_hides_behind_wall() {
    use crate::map::WorldMap;
    use crate::templates::TemplateCatalog;

    let mut map = WorldMap::empty(24, 24);
    for x in 4..=18 {
        map.tiles[x + 10 * 24].flags |= astonia_proto::MF_SIGHTBLOCK;
    }
    let world = World::from_map_and_templates(map, TemplateCatalog::default());

    let mut vp = ClientViewport::new();
    let mut enc = FrameEncoder::new();
    vp.sync_viewport(
        &mut enc,
        &world,
        ViewportParams {
            ox: 11,
            oy: 11,
            radius: 6,
            player_light: 0,
            outdoor_dim: 0,
            no_fog_of_war: false,
            chars: &[],
        },
    );

    // Every wall tile directly across from the player (y=10, x=6..=16) must be CMF_VISIBLE,
    // while tiles behind the wall (y=9, x=6..=16) must remain hidden.
    for dx in -5i32..=5 {
        let wall_cell = (DIST as i32 + dx) as usize + (DIST as i32 - 1) as usize * MAPDX;
        assert!(
            (vp.cells[wall_cell].flags & CMF_VISIBLE) != 0,
            "wall at dx={dx}, dy=-1 should be visible in fog of war"
        );
        let behind_cell = (DIST as i32 + dx) as usize + (DIST as i32 - 2) as usize * MAPDX;
        assert_eq!(
            vp.cells[behind_cell].flags & CMF_VISIBLE,
            0,
            "tile at dx={dx}, dy=-2 behind wall should stay hidden in fog of war"
        );
    }
}

#[test]
fn viewport_light_boost_grid_stamps_and_clears_across_steps() {
    use crate::map::WorldMap;
    use crate::templates::TemplateCatalog;

    let map = WorldMap::empty(32, 32);
    let mut world = World::from_map_and_templates(map, TemplateCatalog::default());
    // Place a bright torch at (15, 10) inside an otherwise dark outdoor night.
    world.light_sources.push((15, 10, 120));

    let mut vp = ClientViewport::new();
    let mut enc = FrameEncoder::new();
    vp.sync_viewport(
        &mut enc,
        &world,
        ViewportParams {
            ox: 10,
            oy: 10,
            radius: 8,
            player_light: 0,
            outdoor_dim: 4,
            no_fog_of_war: true,
            chars: &[],
        },
    );

    let torch_cell = (DIST as i32 + 5) as usize + DIST * MAPDX;
    let dark_cell = (DIST as i32 - 5) as usize + DIST * MAPDX;
    let torch_light = vp.cells[torch_cell].flags & CMF_LIGHT;
    let dark_light = vp.cells[dark_cell].flags & CMF_LIGHT;
    assert!(
        torch_light < dark_light,
        "torch tile (light={torch_light}) should be brighter than dark tile (light={dark_light})"
    );
    assert!(
        vp.light_boost_grid.iter().all(|&b| b == 0),
        "light_boost_grid must be sparsely cleared back to zero after sync_viewport"
    );

    // Step far enough away that the torch is outside the radius; the previously lit relative cell
    // must now match the symmetric dark side with no stale boost residue.
    vp.sync_viewport(
        &mut enc,
        &world,
        ViewportParams {
            ox: 5,
            oy: 10,
            radius: 4,
            player_light: 0,
            outdoor_dim: 4,
            no_fog_of_war: true,
            chars: &[],
        },
    );
    let rel_pos_3 = (DIST as i32 + 3) as usize + DIST * MAPDX;
    let rel_neg_3 = (DIST as i32 - 3) as usize + DIST * MAPDX;
    assert_eq!(vp.cells[rel_pos_3].flags & CMF_LIGHT, vp.cells[rel_neg_3].flags & CMF_LIGHT);
}
