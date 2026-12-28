use super::*;

fn random_test_password() -> String {
    let mut raw = [0u8; 6];
    getrandom::fill(&mut raw).expect("OS CSPRNG unavailable");
    raw.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn sqlite_auth_create_delete_and_rates() {
    let store = SqliteStore::open_in_memory().unwrap();
    let qa_pw = random_test_password();
    let mage_pw = random_test_password();
    let wrong_pw = random_test_password();
    store.seed_qa_accounts(&qa_pw, &mage_pw).unwrap();

    let (acc, ch) = store.authenticate("QAMage", &mage_pw).unwrap().unwrap();
    assert!(!acc.is_admin, "seeded QA accounts must not be admin by default");
    assert_eq!(ch.level, 23);
    assert!(store.authenticate("QAMage", &wrong_pw).unwrap().is_none());

    let rates = store.load_rates().unwrap();
    assert_eq!(rates, WorldRates::default());
    assert_eq!(rates.exp_multiplier, 1);
    assert_eq!(rates.skill_max, 500);
    assert!(rates.auto_vip);

    let mut updated = rates;
    updated.exp_multiplier = 25;
    updated.auto_vip = false;
    store.save_rates(&updated).unwrap();
    assert_eq!(store.load_rates().unwrap(), updated);

    let hero_pw = random_test_password();
    let cid = store.create_character("HeroOne", &hero_pw, "h@local", 1, false).unwrap();
    assert!(cid > 0);
    let (_, mut hero) = store.authenticate("heroone", &hero_pw).unwrap().unwrap();
    hero.base_values[astonia_proto::V_ATTACK] = 17;
    hero.inventory[astonia_proto::WN_RHAND] = Some(ItemInstance {
        template_key: "sword1q1".into(),
        name: "Sword".into(),
        sprite: 10200,
        flags: astonia_proto::IF_TAKE | astonia_proto::IF_WNRHAND,
        ..ItemInstance::default()
    });
    hero.area_id = 3;
    hero.sprite = 88;
    hero.bank_gold = 1234;
    hero.companion_kind = 3;
    hero.companion_stance = 1;
    hero.rest_area = 3;
    hero.rest_x = 128;
    hero.rest_y = 200;
    hero.auto_loot = astonia_proto::AUTO_LOOT_VALUABLES;
    hero.c1 = 0x8000 | (20 << 10) | (10 << 5) | 5;
    hero.c2 = (5 << 10) | (25 << 5) | 12;
    hero.c3 = (15 << 10) | (8 << 5) | 30;
    hero.prof[astonia_proto::P_ATHLETE] = 5;
    hero.shrine_used[0] = 0x05;
    hero.shrine_continuity = 85;
    hero.depot[0] = Some(ItemInstance {
        template_key: "healing_potion1".into(),
        name: "Healing Potion".into(),
        sprite: 10292,
        flags: astonia_proto::IF_TAKE,
        ..ItemInstance::default()
    });
    let stale_snapshot = hero.clone();
    let stale_epoch = next_char_save_epoch(hero.id);
    hero.gold = 9999;
    store.save_character(&hero).unwrap();
    // Stale async autosave from an older epoch must be ignored and never roll back gold!
    assert!(!store.save_character_if_current(&stale_snapshot, stale_epoch).unwrap());
    let (_, reloaded) = store.authenticate("HeroOne", &hero_pw).unwrap().unwrap();
    assert_eq!(reloaded.sprite, 88);
    assert_eq!(reloaded.gold, 9999);
    assert_eq!(reloaded.base_values[astonia_proto::V_ATTACK], 17);
    assert_eq!(reloaded.area_id, 3);
    assert_eq!(reloaded.bank_gold, 1234);
    assert_eq!(reloaded.companion_kind, 3);
    assert_eq!(reloaded.companion_stance, 1);
    assert_eq!((reloaded.rest_area, reloaded.rest_x, reloaded.rest_y), (3, 128, 200));
    assert_eq!(reloaded.auto_loot, astonia_proto::AUTO_LOOT_VALUABLES);
    assert_eq!((reloaded.c1, reloaded.c2, reloaded.c3), (hero.c1, hero.c2, hero.c3));
    assert_eq!(reloaded.prof[astonia_proto::P_ATHLETE], 5);
    assert_eq!(reloaded.shrine_used[0], 0x05);
    assert_eq!(reloaded.shrine_continuity, 85);
    store.set_quest_progress(reloaded.id, "bear_hunt", QuestState::Active, 3).unwrap();
    assert_eq!(
        store.get_quest_progress(reloaded.id, "bear_hunt").unwrap(),
        (QuestState::Active, 3)
    );
    let all_quests = store.load_all_quest_progress(reloaded.id).unwrap();
    assert_eq!(all_quests.get("bear_hunt"), Some(&(QuestState::Active, 3)));

    let clan_id = store.create_clan(reloaded.id, "IronGuard").unwrap();
    assert_eq!(store.get_char_clan_id(reloaded.id).unwrap(), clan_id);
    assert_eq!(store.deposit_clan_vault(reloaded.id, clan_id, 5000).unwrap(), 5000);
    assert_eq!(store.withdraw_clan_vault(reloaded.id, clan_id, 1000).unwrap(), 4000);
    let (jewels, rem) = store.upgrade_clan_jewel(reloaded.id, clan_id, 2500).unwrap();
    assert_eq!((jewels, rem), (1, 1500));
    let cinfo = store.get_clan_info(clan_id).unwrap().unwrap();
    assert_eq!(cinfo.name, "IronGuard");
    assert_eq!(cinfo.vault_gold, 1500);
    assert_eq!(cinfo.jewels, 1);
    assert_eq!(cinfo.members.len(), 1);

    // Uninvited outsiders cannot join; invited rank-0 members cannot withdraw or forge jewels.
    let outsider_pw = random_test_password();
    let outsider = store.create_character("Outsider", &outsider_pw, "o@local", 1, false).unwrap();
    assert!(store.join_clan(outsider, "IronGuard").is_err());
    assert!(store.withdraw_clan_vault(outsider, clan_id, 100).is_err());
    store.invite_to_clan(reloaded.id, clan_id, "Outsider").unwrap();
    assert_eq!(store.join_clan(outsider, "IronGuard").unwrap(), clan_id);
    assert!(store.withdraw_clan_vault(outsider, clan_id, 100).is_err());
    assert!(store.upgrade_clan_jewel(outsider, clan_id, 100).is_err());
    // Promoting to officer unlocks vault permissions.
    store.set_clan_member_rank(reloaded.id, clan_id, "Outsider", 2).unwrap();
    assert_eq!(store.withdraw_clan_vault(outsider, clan_id, 100).unwrap(), 1400);
    store.leave_clan(outsider).unwrap();
    store.leave_clan(reloaded.id).unwrap();
    assert_eq!(store.get_char_clan_id(reloaded.id).unwrap(), 0);

    // Mail requires an existing recipient and enforces length/inbox caps.
    assert!(store.send_mail("Alice", "NoSuchPlayer", "hi").is_err());
    assert!(store.send_mail("Alice", "HeroOne", &"x".repeat(300)).is_err());
    store.send_mail("Alice", "HeroOne", "Meet at Aston!").unwrap();
    let inbox = store.list_mail("heroone").unwrap();
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox[0].content, "Meet at Aston!");
    assert_eq!(store.clear_mail("HeroOne").unwrap(), 1);
    assert!(store.list_mail("HeroOne").unwrap().is_empty());
    assert_eq!(reloaded.depot[0].as_ref().map(|i| i.sprite), Some(10292));
    assert_eq!(reloaded.inventory[astonia_proto::WN_RHAND].as_ref().map(|i| i.sprite), Some(10200));
    assert!(reloaded.has_saved_inventory);
    assert!(store.delete_character("HeroOne", &hero_pw).unwrap());
    assert!(store.authenticate("HeroOne", &hero_pw).unwrap().is_none());
}

#[test]
fn password_hashes_use_salted_argon2id_and_upgrade_legacy_hashes() {
    let pw = random_test_password();
    let other_pw = random_test_password();
    let h1 = hash_password(&pw).unwrap();
    let h2 = hash_password(&pw).unwrap();
    assert!(h1.starts_with("$argon2id$"));
    assert_ne!(h1, h2, "each hash must have a unique random salt");
    assert_eq!(verify_password("Alice", &pw, &h1), (true, false));
    assert_eq!(verify_password("Alice", &other_pw, &h1), (false, false));

    // Legacy hash verifies in constant time and signals transparent rehash.
    let legacy = legacy_hash_password("Alice", &pw);
    assert_eq!(verify_password("Alice", &pw, &legacy), (true, true));
    assert_eq!(verify_password("Alice", &other_pw, &legacy), (false, false));
}

#[test]
fn warrior_starts_with_zero_mana_and_persists_gender() {
    let store = SqliteStore::open_in_memory().unwrap();
    let pw = random_test_password();
    store.create_character("Valkyrie", &pw, "v@local", 1, true).unwrap();
    store.create_character("Paladin", &pw, "p@local", 1, false).unwrap();

    let (_, fch) = store.authenticate("Valkyrie", &pw).unwrap().unwrap();
    assert_eq!(fch.mana, 0);
    assert_eq!(fch.max_mana, 0);
    assert!(fch.is_female);

    let (_, mch) = store.authenticate("Paladin", &pw).unwrap().unwrap();
    assert_eq!(mch.mana, 0);
    assert_eq!(mch.max_mana, 0);
    assert!(!mch.is_female);
}

#[test]
fn clan_ids_above_250_do_not_collide_with_clan_250() {
    let store = SqliteStore::open_in_memory().unwrap();
    let pw = random_test_password();
    let leader_250 = store.create_character("Leader250", &pw, "l250@local", 1, false).unwrap();
    let leader_251 = store.create_character("Leader251", &pw, "l251@local", 1, false).unwrap();

    // Advance SQLite autoincrement sequence so newly created clans receive IDs 250 and 251.
    store
        .conn
        .execute(
            "INSERT INTO clans (id, name, leader_id, created_at) VALUES (249, 'Seed249', ?1, 0)",
            params![leader_250],
        )
        .unwrap();

    let cid250 = store.create_clan(leader_250, "ClanTwoFifty").unwrap();
    let cid251 = store.create_clan(leader_251, "ClanTwoFiftyOne").unwrap();
    assert_eq!(cid250, 250);
    assert_eq!(cid251, 251);
    assert_eq!(store.get_char_clan_id(leader_250).unwrap(), 250);
    assert_eq!(store.get_char_clan_id(leader_251).unwrap(), 251);

    // Officer auth & vault operations must remain completely isolated between clan 250 and 251.
    assert!(store.deposit_clan_vault(leader_251, cid250, 100).is_err());
    assert_eq!(store.deposit_clan_vault(leader_251, cid251, 500).unwrap(), 500);
    assert_eq!(store.get_clan_info(cid250).unwrap().unwrap().vault_gold, 0);
    assert_eq!(store.get_clan_info(cid251).unwrap().unwrap().vault_gold, 500);
}
