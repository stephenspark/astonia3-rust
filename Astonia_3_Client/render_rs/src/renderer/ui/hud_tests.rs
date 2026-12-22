use super::*;

fn plate(
    is_self: bool,
    is_friendly: bool,
    hp_pct: f32,
    shield_pct: f32,
    mana_pct: f32,
    cast_pct: f32,
    is_hovered: bool,
    is_locked: bool,
    highlight_all: bool,
) -> WorldUnitPlate {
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
fn idle_friendly_npc_hides_bars_but_keeps_name() {
    let p = plate(false, true, 1.0, 0.0, 1.0, 0.0, false, false, false);
    assert_eq!(
        WgpuRenderer::unit_plate_visibility(&p),
        (true, false, false, false, false)
    );
}

#[test]
fn idle_self_hides_plate_until_active_or_alt() {
    let idle = plate(true, true, 1.0, 0.0, 1.0, 0.0, false, false, false);
    assert_eq!(
        WgpuRenderer::unit_plate_visibility(&idle),
        (false, false, false, false, false)
    );
    let shielded = plate(true, true, 1.0, 0.65, 1.0, 0.0, false, false, false);
    assert_eq!(
        WgpuRenderer::unit_plate_visibility(&shielded),
        (true, true, true, false, false)
    );
    let casting = plate(true, true, 1.0, 0.0, 0.5, 0.4, false, false, false);
    assert_eq!(
        WgpuRenderer::unit_plate_visibility(&casting),
        (true, true, false, true, true)
    );
    let alt = plate(true, true, 1.0, 0.0, 1.0, 0.0, false, false, true);
    assert_eq!(
        WgpuRenderer::unit_plate_visibility(&alt),
        (true, true, true, false, false)
    );
}

#[test]
fn damaged_hovered_and_locked_units_show_full_context() {
    let dmg = plate(false, false, 0.5, 0.0, 0.0, 0.0, false, false, false);
    assert_eq!(
        WgpuRenderer::unit_plate_visibility(&dmg),
        (true, true, true, false, false)
    );
    let hov = plate(false, false, 1.0, 0.0, 0.8, 0.0, true, false, false);
    assert_eq!(
        WgpuRenderer::unit_plate_visibility(&hov),
        (true, true, true, true, false)
    );
    let lock = plate(false, false, 1.0, 0.0, 1.0, 0.0, false, true, false);
    assert_eq!(
        WgpuRenderer::unit_plate_visibility(&lock),
        (true, true, true, true, false)
    );
}
