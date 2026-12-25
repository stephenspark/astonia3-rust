use super::*;

#[test]
fn parse_companion_packet_reads_all_fields() {
    let mut pkt = [0u8; COMPANION_PKT_LEN];
    pkt[0] = 53; // SV_COMPANION
    pkt[1] = COMP_STATE_ALIVE;
    pkt[2] = COMP_TYPE_MAGE;
    pkt[3] = COMP_STANCE_DEFENSIVE;
    pkt[4] = 24;
    pkt[5..7].copy_from_slice(&210u16.to_le_bytes());
    pkt[7..9].copy_from_slice(&251u16.to_le_bytes());
    pkt[9..11].copy_from_slice(&340u16.to_le_bytes());
    pkt[11..13].copy_from_slice(&396u16.to_le_bytes());
    pkt[13..15].copy_from_slice(&80u16.to_le_bytes());
    pkt[15..17].copy_from_slice(&120u16.to_le_bytes());
    pkt[17..19].copy_from_slice(&42u16.to_le_bytes());
    pkt[19] = 0;

    let snap = CompanionSnapshot::parse_packet(&pkt).expect("valid packet");
    assert_eq!(snap.state, COMP_STATE_ALIVE);
    assert_eq!(snap.kind, COMP_TYPE_MAGE);
    assert_eq!(snap.stance, COMP_STANCE_DEFENSIVE);
    assert_eq!(snap.level, 24);
    assert_eq!((snap.hp, snap.max_hp), (210, 251));
    assert_eq!((snap.mana, snap.max_mana), (340, 396));
    assert_eq!((snap.shield, snap.max_shield), (80, 120));
    assert_eq!(snap.cn, 42);
    assert!(snap.is_active());
    assert!(snap.is_mage());
    assert_eq!(snap.short_name(), "Mage");

    assert!(CompanionSnapshot::parse_packet(&pkt[..10]).is_none());
}

#[test]
fn companion_state_transitions_and_layout_clearance() {
    let mut ui = CompanionUiState::default();
    assert!(!ui.data.is_active());
    let dr = ui.rects();
    assert_eq!(dr.frame, [12.0, 46.0, 200.0, 26.0]);
    assert!(dr.popover.is_none());

    // Open summon picker (3 rows: Knight, Mage, Seyan'Du)
    ui.popover = CompanionPopover::SummonPicker;
    let pr = ui.rects().popover.expect("picker open");
    assert_eq!(pr, [12.0, 76.0, 200.0, 161.0]);
    assert!(pr[1] + pr[3] < 370.0);

    // Summoning Knight closes picker automatically
    ui.apply_snapshot(CompanionSnapshot {
        state: COMP_STATE_ALIVE,
        kind: COMP_TYPE_WARRIOR,
        level: 10,
        hp: 185,
        max_hp: 185,
        ..Default::default()
    });
    assert_eq!(ui.popover, CompanionPopover::None);
    let kr = ui.rects();
    assert_eq!(kr.frame, [12.0, 46.0, 200.0, 80.0]);
    assert!(kr.mp_bar.is_none());
    // Clear of target frame visual left (258) at 800x600
    assert!(kr.frame[0] + kr.frame[2] < 258.0);

    // Mage adds MP bar and stays well above chat box (370) at 960x540
    ui.apply_snapshot(CompanionSnapshot {
        state: COMP_STATE_ALIVE,
        kind: COMP_TYPE_MAGE,
        level: 10,
        hp: 125,
        max_hp: 125,
        mana: 200,
        max_mana: 200,
        ..Default::default()
    });
    ui.popover = CompanionPopover::SwapMenu;
    let mr = ui.rects();
    assert_eq!(mr.frame, [12.0, 46.0, 200.0, 86.0]);
    assert!(mr.mp_bar.is_some());
    let pop = mr.popover.expect("swap menu open");
    assert!(pop[1] + pop[3] < 370.0);

    // Dismissing resets popover & collapse
    ui.collapsed = true;
    ui.apply_snapshot(CompanionSnapshot::default());
    assert_eq!(ui.popover, CompanionPopover::None);
    assert!(!ui.collapsed);
}
