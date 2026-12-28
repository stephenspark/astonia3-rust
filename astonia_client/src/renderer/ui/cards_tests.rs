use super::*;

#[test]
fn parses_bank_clan_and_stats_sync_payloads() {
    let b = parse_bank_card("12500|340").expect("bank payload");
    assert_eq!(b.bank_gold, 12500);
    assert_eq!(b.carried_gold, 340);
    assert_eq!(format_gold_coins(b.bank_gold), "125.00G");
    assert_eq!(format_gold_coins(42), "42s");

    let c = parse_clan_card("1|Iron Guard|5000|3|2250|Alice, Bob").expect("clan payload");
    assert!(c.in_clan);
    assert_eq!(c.name, "Iron Guard");
    assert_eq!(c.vault_gold, 5000);
    assert_eq!(c.jewels, 3);
    assert_eq!(c.jewel_cost, 2250);
    assert_eq!(c.members, "Alice, Bob");

    let s = parse_stats_card(
        "QAMage|Mage|23|45/45|80/80|30/30|12|500|1200|100/200|8|14|7|4|0|3|0|Companion Aria (Lv.23)|1,126,178|1",
    )
    .expect("stats payload");
    assert_eq!(s.name, "QAMage");
    assert_eq!(s.class_name, "Mage");
    assert_eq!(s.level, 23);
    assert_eq!(s.spell_crit, 14);
    assert_eq!(s.auto_loot, 1);
}

#[test]
fn info_card_buttons_stay_within_panel_across_all_variants() {
    let variants = [
        InfoCard::Bank(BankCardData { bank_gold: 1000, carried_gold: 250 }),
        InfoCard::Clan(ClanCardData {
            in_clan: true,
            name: "Vanguard".into(),
            vault_gold: 3000,
            jewels: 2,
            jewel_cost: 2500,
            members: "QATest".into(),
        }),
        InfoCard::Clan(ClanCardData {
            in_clan: false,
            name: String::new(),
            vault_gold: 0,
            jewels: 0,
            jewel_cost: 2500,
            members: String::new(),
        }),
        InfoCard::Stats(StatsCardData {
            name: "Hero".into(),
            class_name: "Warrior".into(),
            level: 10,
            hp: "30/30".into(),
            mp: "0/0".into(),
            en: "20/20".into(),
            lifeshield: 0,
            gold: 250,
            bank_gold: 1000,
            exp: "0/100".into(),
            melee_crit: 10,
            spell_crit: 4,
            total_buff: 0,
            bless_v: 0,
            elixir_v: 0,
            clan_v: 0,
            prof_v: 0,
            companion: "None".into(),
            rest_point: "1,126,178".into(),
            auto_loot: 0,
        }),
    ];
    for card in &variants {
        for (w, h) in [(800.0f32, 600.0), (1360.0, 570.0)] {
            let lay = compute_info_card_layout(w, h, card);
            let [px, py, pw, ph] = lay.panel;
            assert!(px >= 0.0 && py >= 0.0 && px + pw <= w && py + ph <= h);
            for b in &lay.buttons {
                assert!(b.rect[0] >= px && b.rect[0] + b.rect[2] <= px + pw);
                assert!(b.rect[1] >= py && b.rect[1] + b.rect[3] <= py + ph);
            }
        }
    }
}
