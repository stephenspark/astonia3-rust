use super::*;

static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn strip_color_codes_parses_c5_header_and_strips_god_suffix() {
    let raw = b"\xB0c5Silver Dagger:";
    let (txt, is_c5) = strip_color_codes(raw);
    assert!(is_c5);
    assert_eq!(txt, "Silver Dagger:");

    let mod_god = b"Dagger +2 \xB0c1(0: 25+2)";
    let (mtxt, mc5) = strip_color_codes(mod_god);
    assert!(!mc5);
    assert_eq!(mtxt, "Dagger +2");
}

#[test]
fn fifo_pending_parses_full_item_modifiers_and_preserves_chat() {
    let _g = TEST_LOCK.lock().unwrap();
    {
        let mut s = st().lock().unwrap();
        s.cache.clear();
        s.pending.clear();
        s.capture = None;
        s.manual_look_until_ms = 0;
        let now = ticks_ms();
        s.pending.push_back(PendingReq { key: ItemTipKey::Inv(9), sprite: 12345, sent_ms: now });
        s.pending.push_back(PendingReq { key: ItemTipKey::Inv(32), sprite: 22222, sent_ms: now });
    }

    assert!(intercept_sv_text(b"\xB0c5Ring of Minor Shield:"));
    assert!(intercept_sv_text(b"A golden ring of minor shield."));
    assert!(intercept_sv_text(b"\xB0c5Modifiers:"));
    assert!(intercept_sv_text(b"Magic Shield +2"));
    assert!(intercept_sv_text(b"\xB0c5Requirements:"));
    assert!(intercept_sv_text(b"Magic Shield 10 (you have 6)"));
    assert!(intercept_sv_text(b"The item has been silvered."));
    assert!(!intercept_sv_text(b"Bob says: hello!"));

    // Next FIFO item rolls over cleanly & commits Ring of Minor Shield!
    assert!(intercept_sv_text(b"\xB0c5Mythic Steel Armor:"));
    assert!(intercept_sv_text(b"Heavy plate armor."));
    assert!(intercept_sv_text(b"\xB0c5Modifiers:"));
    assert!(intercept_sv_text(b"Attack +8"));

    let s = st().lock().unwrap();
    let ring = &s.cache.get(&(0, 9)).unwrap().1;
    assert_eq!(ring.title, "Ring of Minor Shield");
    assert_eq!(ring.modifiers, vec!["Magic Shield +2"]);
    assert_eq!(ring.requirements, vec![("Magic Shield 10 (you have 6)".to_string(), true)]);
    assert_eq!(ring.tags, vec!["The item has been silvered."]);
    assert_eq!(ring.tier, 2);

    let cap = s.capture.as_ref().unwrap();
    assert_eq!(cap.key, ItemTipKey::Inv(32));
    assert_eq!(cap.data.title, "Mythic Steel Armor");
    assert_eq!(cap.data.tier, 4);
}

#[test]
fn manual_look_allows_chat_output() {
    let _g = TEST_LOCK.lock().unwrap();
    {
        let mut s = st().lock().unwrap();
        s.pending.clear();
        s.capture = None;
        s.manual_look_until_ms = 0;
        s.pending.push_back(PendingReq {
            key: ItemTipKey::Inv(2),
            sprite: 111,
            sent_ms: ticks_ms(),
        });
    }
    mark_manual_look();
    assert!(!intercept_sv_text(b"\xB0c5Cape:"));
}

#[test]
fn manual_look_for_consumes_inflight_hover_to_prevent_duplicate_chat() {
    let _g = TEST_LOCK.lock().unwrap();
    {
        let mut s = st().lock().unwrap();
        s.pending.clear();
        s.capture = None;
        s.manual_look_until_ms = 0;
        s.pending.push_back(PendingReq {
            key: ItemTipKey::Con(0),
            sprite: 222,
            sent_ms: ticks_ms(),
        });
    }
    assert!(
        mark_manual_look_for(ItemTipKey::Con(0)),
        "matching in-flight hover should be consumed without resending"
    );
    assert!(
        !mark_manual_look_for(ItemTipKey::Con(0)),
        "second manual look after consumption should send a fresh request"
    );
}

#[test]
fn equip_slot_parsing_and_stat_deltas_work_for_comparisons() {
    assert_eq!(parse_equip_slot_line("Slot: Weapon"), Some(8));
    assert_eq!(parse_equip_slot_line("Slot: Two-Handed Weapon"), Some(8));
    assert_eq!(parse_equip_slot_line("Slot: Off-Hand / Shield"), Some(7));
    assert_eq!(parse_equip_slot_line("Slot: Helmet"), Some(0));
    assert_eq!(parse_equip_slot_line("Slot: Necklace"), Some(1));
    assert_eq!(parse_equip_slot_line("Slot: Armor"), Some(2));
    assert_eq!(parse_equip_slot_line("Slot: Gloves"), Some(3));
    assert_eq!(parse_equip_slot_line("Slot: Belt"), Some(4));
    assert_eq!(parse_equip_slot_line("Slot: Leggings"), Some(5));
    assert_eq!(parse_equip_slot_line("Slot: Boots"), Some(6));
    assert_eq!(parse_equip_slot_line("Slot: Cloak"), Some(9));
    assert_eq!(parse_equip_slot_line("Slot: Ring"), Some(10));
    assert_eq!(parse_equip_slot_line("Unrelated line"), None);

    let hovered = vec!["Armor +6.50".to_string(), "Sword +5".to_string(), "Speed +2".to_string()];
    let equipped = vec!["Armor +4.00".to_string(), "Sword +5".to_string(), "Parry +3".to_string()];
    let deltas = compute_stat_deltas(&hovered, &equipped);
    assert_eq!(deltas.len(), 3);
    assert_eq!(deltas[0].0, "Armor");
    assert!((deltas[0].1 - 2.50).abs() < 0.01);
    assert_eq!(format_stat_delta(&deltas[0].0, deltas[0].1), "Armor +2.50");
    assert_eq!(deltas[1].0, "Speed");
    assert_eq!(format_stat_delta(&deltas[1].0, deltas[1].1), "Speed +2");
    assert_eq!(deltas[2].0, "Parry");
    assert_eq!(format_stat_delta(&deltas[2].0, deltas[2].1), "Parry -3");
}
