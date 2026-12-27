use super::*;

fn plate(is_self: bool, is_friendly: bool, vitals: [f32; 4], flags: [bool; 3]) -> WorldUnitPlate {
    let [hp_pct, shield_pct, mana_pct, cast_pct] = vitals;
    let [is_hovered, is_locked, highlight_all] = flags;
    WorldUnitPlate {
        lx: 100.0,
        ly: 100.0,
        name: "Unit".to_string(),
        level: 23,
        clan: 0,
        pk_sign: String::new(),
        hp_pct,
        shield_pct,
        mana_pct,
        cast_pct,
        is_self,
        is_friendly,
        is_companion: false,
        is_hovered,
        is_locked,
        highlight_all,
    }
}

#[test]
fn idle_friendly_npc_shows_clean_name_while_hostile_shows_hp_bar() {
    let friendly = plate(false, true, [1.0, 0.0, 1.0, 0.0], [false, false, false]);
    assert_eq!(WgpuRenderer::unit_plate_visibility(&friendly), (true, false, false, false, false));
    let mut comp = plate(false, true, [1.0, 0.0, 1.0, 0.0], [false, false, false]);
    comp.is_companion = true;
    assert_eq!(WgpuRenderer::unit_plate_visibility(&comp), (true, false, true, false, false));
    let hostile = plate(false, false, [1.0, 0.0, 0.0, 0.0], [false, false, false]);
    assert_eq!(WgpuRenderer::unit_plate_visibility(&hostile), (true, false, true, false, false));
}

#[test]
fn idle_self_hides_plate_until_active_or_alt() {
    let idle = plate(true, true, [1.0, 0.0, 1.0, 0.0], [false, false, false]);
    assert_eq!(WgpuRenderer::unit_plate_visibility(&idle), (false, false, false, false, false));
    let shielded = plate(true, true, [1.0, 0.65, 1.0, 0.0], [false, false, false]);
    assert_eq!(WgpuRenderer::unit_plate_visibility(&shielded), (true, true, true, false, false));
    let casting = plate(true, true, [1.0, 0.0, 0.5, 0.4], [false, false, false]);
    assert_eq!(WgpuRenderer::unit_plate_visibility(&casting), (true, true, false, true, true));
    let alt = plate(true, true, [1.0, 0.0, 1.0, 0.0], [false, false, true]);
    assert_eq!(WgpuRenderer::unit_plate_visibility(&alt), (true, true, true, false, false));
}

#[test]
fn damaged_hovered_and_locked_units_show_full_context() {
    let dmg = plate(false, false, [0.5, 0.0, 0.0, 0.0], [false, false, false]);
    assert_eq!(WgpuRenderer::unit_plate_visibility(&dmg), (true, true, true, false, false));
    let hov = plate(false, false, [1.0, 0.0, 0.8, 0.0], [true, false, false]);
    assert_eq!(WgpuRenderer::unit_plate_visibility(&hov), (true, true, true, true, false));
    let lock = plate(false, false, [1.0, 0.0, 1.0, 0.0], [false, true, false]);
    assert_eq!(WgpuRenderer::unit_plate_visibility(&lock), (true, true, true, true, false));
}

#[test]
fn spell_bar_slots_stay_centered_above_action_bar_without_overlap() {
    let action_bar = [400.0, 513.0, 324.0, 66.0];
    assert!(WgpuRenderer::spell_bar_slot_rects(action_bar, 0).is_empty());
    let rects = WgpuRenderer::spell_bar_slot_rects(action_bar, 8);
    assert_eq!(rects.len(), 8);
    for w in rects.windows(2) {
        assert!(w[0][0] + w[0][2] < w[1][0], "spell slots must not overlap");
    }
    for r in &rects {
        assert!(r[1] + r[3] <= action_bar[1] - 20.0, "must clear top rail of action bar");
    }
}

#[test]
fn cast_bar_maps_protocol_ac_actions_and_ignores_melee_or_death() {
    use crate::game::overlays::classify_cast_action;
    assert_eq!(classify_cast_action(16).map(|(n, i, _)| (n, i)), Some(("Bless", Some(0))));
    assert_eq!(classify_cast_action(19).map(|(n, i, _)| (n, i)), Some(("Heal", Some(1))));
    assert_eq!(classify_cast_action(10).map(|(n, i, _)| (n, i)), Some(("Fireball", Some(3))));
    assert_eq!(classify_cast_action(14).map(|(n, i, _)| (n, i)), Some(("Magic Shield", Some(2))));
    assert_eq!(classify_cast_action(23).map(|(n, i, _)| (n, i)), Some(("Warcry", Some(7))));
    assert_eq!(classify_cast_action(27).map(|(n, i, _)| (n, i)), Some(("Pulse", Some(8))));
    assert!(classify_cast_action(0).is_none()); // AC_IDLE
    assert!(classify_cast_action(6).is_none()); // AC_ATTACK3 (melee)
    assert!(classify_cast_action(7).is_none()); // AC_USE
    assert!(classify_cast_action(50).is_none()); // AC_DIE
}

#[test]
fn speech_bubble_claims_only_one_matching_enemy_nearest_or_engaged() {
    let mut far_idle = plate(false, false, [1.0, 0.0, 0.0, 0.0], [false, false, false]);
    far_idle.name = "Skeleton".into();
    far_idle.lx = 120.0;
    far_idle.ly = 100.0;

    let mut near_idle = plate(false, false, [1.0, 0.0, 0.0, 0.0], [false, false, false]);
    near_idle.name = "Skeleton".into();
    near_idle.lx = 500.0;
    near_idle.ly = 300.0;

    let mut damaged_mid = plate(false, false, [0.6, 0.0, 0.0, 0.0], [false, false, false]);
    damaged_mid.name = "Skeleton".into();
    damaged_mid.lx = 360.0;
    damaged_mid.ly = 240.0;

    let bubbles = vec![SpeechBubble {
        speaker: "Skeleton".into(),
        text: "Your bones will join ours!".into(),
        start_ms: 0,
        dur_ms: 5000,
    }];

    // Damaged/engaged Skeleton wins over idle Skeletons, and ONLY ONE Skeleton gets the bubble.
    let owners = WgpuRenderer::assign_speech_bubbles(
        &[far_idle.clone(), near_idle.clone(), damaged_mid],
        &bubbles,
        512.0,
        300.0,
    );
    assert_eq!(owners, vec![Some(2)]);

    // When all matching Skeletons are full HP, the one closest to the player at screen center wins.
    let owners_nearest =
        WgpuRenderer::assign_speech_bubbles(&[far_idle, near_idle], &bubbles, 512.0, 300.0);
    assert_eq!(owners_nearest, vec![Some(1)]);
}
