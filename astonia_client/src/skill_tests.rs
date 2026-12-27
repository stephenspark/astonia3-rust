use super::*;

#[test]
fn skill_and_desc_tables_have_matching_length_and_names() {
    assert_eq!(V_MAX, 63);
    assert_eq!(skill.len(), V_MAX);
    assert_eq!(skilldesc.len(), V_MAX);
    assert_eq!(skill[0].name.iter().position(|&b| b == 0).unwrap(), "Hitpoints".len());
    assert!(!skilldesc[0].is_empty());
}

#[test]
fn raise_cost_out_of_bounds_returns_one() {
    assert_eq!(raise_cost(-1, 10), 1);
    assert_eq!(raise_cost(V_MAX as i32, 10), 1);
}

#[test]
fn raise_cost_standard_and_seyan_scaling() {
    WORLD.with_borrow_mut(|w| {
        w.value[0][V_ATTACK] = 10;
        w.value[0][V_BLESS] = 10; // gear-boosted effective stats only
        w.value[1][V_ATTACK] = 10;
        w.value[1][V_BLESS] = 0; // Warrior base stats -> NOT Seyan'Du!
    });
    let std_cost = raise_cost(0, 10);
    // nr = 10 - 10 + 1 + 5 = 6; base = 6^3 * 3 = 648; std = 648 / 10 = 64
    assert_eq!(std_cost, 64);

    WORLD.with_borrow_mut(|w| {
        w.value[1][V_ATTACK] = 10;
        w.value[1][V_BLESS] = 10; // True Seyan'Du base stats
    });
    let seyan_cost = raise_cost(0, 10);
    // seyan = (648 * 4) / 30 = 86
    assert_eq!(seyan_cost, 86);
    assert!(seyan_cost > std_cost);
}
