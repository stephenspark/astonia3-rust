//! Full Lv.1 Warrior & Mage no-teleport walkthrough covering Cameron (Zone 1) and Aston (Zone 3).

use super::nav::{cross_zone_portal, use_named_portal, walk_with_portals};
use super::*;

fn run_class_playthrough(name: &str, class_id: i32) -> Agent {
    let root = repo_root();
    let zones_root = root.join("data").join("zones");
    let primary_map = zones_root.join("1").join("zone.toml");
    let mut zones = ZoneManager::new(zones_root, primary_map);
    let quests = QuestCatalog::load_dir(root.join("data").join("quests")).unwrap();
    let store = SqliteStore::open_in_memory().unwrap();
    let rates = WorldRates::default();

    let ch = new_lv1_char(&store, name, class_id, zones.ensure_zone(1).unwrap());
    let mut agent = Agent {
        ch,
        store,
        flags: HashSet::new(),
        rage: 0,
        bless: None,
        tick: 100,
        steps: 0,
        kills: 0,
        deaths: 0,
        portals_used: 0,
        completed: Vec::new(),
        blockers: Vec::new(),
    };

    // ===== ZONE 1: CAMERON (all 13 quests!) =====
    {
        let z1 = zones.ensure_zone(1).unwrap();
        // Starter orientation + scout report at James
        if let Some(james) = find_npc_pos(z1, "James") {
            if walk_with_portals(&mut agent, z1, james, 4, &quests, &rates) {
                let _ = say_quest(&mut agent, z1, &quests, &rates, "hello");
                let _ = say_quest(&mut agent, z1, &quests, &rates, "report");
                let _ = say_quest(&mut agent, z1, &quests, &rates, "walls");
                let _ = say_quest(&mut agent, z1, &quests, &rates, "secure");
            }
        }
        // Lydia's Potion (James -> wood_key2 -> wood_chest11 -> Lydia)
        do_turnin_quest(
            &mut agent,
            z1,
            "lydias_potion",
            "James",
            "lydia",
            "Lydia",
            "treasure_11",
            0x0100_000D,
            &[("wood_key2", 0x0100_000C)],
            Some((76, 150)),
            &quests,
            &rates,
        );
        // Bear Hunt (Yoakin -> wood_big_tooth -> Yoakin)
        do_turnin_quest(
            &mut agent,
            z1,
            "bear_hunt",
            "Yoakin",
            "bear",
            "Yoakin",
            "wood_big_tooth",
            0x0100_0001,
            &[],
            None,
            &quests,
            &rates,
        );
        // A Fool's Request (Nook -> robber_key1 -> fool_cap -> Nook)
        do_turnin_quest(
            &mut agent,
            z1,
            "fools_request",
            "Nook",
            "cap",
            "Nook",
            "fool_cap",
            0x0100_004C,
            &[("robber_key1", 0x0100_000E)],
            None,
            &quests,
            &rates,
        );
        // Gwendylon Skull 1 (skel_key -> skel_key2 -> skel_key3 -> skel_skull)
        do_turnin_quest(
            &mut agent,
            z1,
            "find_magic_item",
            "Gwendylon",
            "skull",
            "Gwendylon",
            "skel_skull",
            0x0100_0005,
            &[("skel_key", 0x0100_0002), ("skel_key2", 0x0100_0003), ("skel_key3", 0x0100_0004)],
            None,
            &quests,
            &rates,
        );
        // Gwendylon Skull 2 (wood_key -> wood_skull)
        do_turnin_quest(
            &mut agent,
            z1,
            "the_second_skull",
            "Gwendylon",
            "second",
            "Gwendylon",
            "wood_skull",
            0x0100_0007,
            &[("wood_key", 0x0100_0006)],
            None,
            &quests,
            &rates,
        );
        // Gwendylon Skull 3 (mage_skull)
        do_turnin_quest(
            &mut agent,
            z1,
            "the_third_skull",
            "Gwendylon",
            "third",
            "Gwendylon",
            "mage_skull",
            0x0100_0008,
            &[],
            None,
            &quests,
            &rates,
        );
        // Gwendylon Skull 4 (warlock_skull)
        do_turnin_quest(
            &mut agent,
            z1,
            "kill_foul_magician",
            "Gwendylon",
            "magician",
            "Gwendylon",
            "warlock_skull",
            0x0100_0009,
            &[],
            None,
            &quests,
            &rates,
        );
        // Guiwynn: Mages Gone Berserk (gives mad_key1 -> mad_potion)
        do_turnin_quest(
            &mut agent,
            z1,
            "mages_gone_berserk",
            "Guiwynn",
            "berserk",
            "Guiwynn",
            "mad_potion",
            0x0100_001C,
            &[],
            None,
            &quests,
            &rates,
        );
        // Guiwynn: Recipe for Happiness (mad_key2..5 -> mad_note)
        do_turnin_quest(
            &mut agent,
            z1,
            "recipe_for_happiness",
            "Guiwynn",
            "recipe",
            "Guiwynn",
            "mad_note",
            0x0100_001D,
            &[
                ("mad_key2", 0x0100_0018),
                ("mad_key3", 0x0100_0019),
                ("mad_key4", 0x0100_001A),
                ("mad_key5", 0x0100_001B),
            ],
            None,
            &quests,
            &rates,
        );
        // Logain: Knightly Troubles (gives mad_key6 -> mad_key7..8 -> mad_note2, rewards mad_key9)
        do_turnin_quest(
            &mut agent,
            z1,
            "knightly_troubles",
            "Logain",
            "troubles",
            "Logain",
            "mad_note2",
            0x0100_0022,
            &[("mad_key7", 0x0100_0020), ("mad_key8", 0x0100_0021)],
            None,
            &quests,
            &rates,
        );
        // Reskin: The Unwanted Tenants (guild_key1 -> kill Guild Master -> report)
        if let Some(reskin) = find_npc_pos(z1, "Reskin") {
            if walk_with_portals(&mut agent, z1, reskin, 1, &quests, &rates)
                || walk_with_portals(&mut agent, z1, reskin, 2, &quests, &rates)
            {
                let _ = say_quest(&mut agent, z1, &quests, &rates, "tenants");
            }
            let _ = hunt_item_from_npc(&mut agent, z1, "guild_key1", 0x0100_0016, &quests, &rates);
            if let Some((gcn, gx, gy)) =
                z1.npcs.iter().find(|n| n.name == "Guild Master").map(|n| (n.cn, n.x, n.y))
            {
                if walk_with_portals(&mut agent, z1, (gx, gy), 1, &quests, &rates) {
                    let _ = fight_npc_to_end(&mut agent, z1, gcn, &quests, &rates);
                } else {
                    agent.blockers.push("unwanted_tenants: cannot reach Guild Master".into());
                }
            }
            if walk_with_portals(&mut agent, z1, reskin, 1, &quests, &rates)
                || walk_with_portals(&mut agent, z1, reskin, 2, &quests, &rates)
            {
                let _ = say_quest(&mut agent, z1, &quests, &rates, "report");
            }
        }
    }

    // ===== VISIT ASTON (Zone 3): talk to quest givers & buy affordable gear upgrades from real merchants =====
    let _ = zones.ensure_zone(3);
    if cross_zone_portal(&mut agent, &mut zones, 1, 3, &quests, &rates) {
        let z3 = zones.zone_mut(3).unwrap();
        // Buy a realistic weapon upgrade from an Aston merchant using real earned gold.
        let merchants: Vec<(i32, i32, Vec<ItemInstance>)> = z3
            .npcs
            .iter()
            .filter(|n| n.is_merchant && !n.wares.is_empty())
            .map(|n| (n.x, n.y, n.wares.clone()))
            .collect();
        if agent.ch.class_id != 2 {
            // Upgrade weapon, body armor, and stock up on healing potions from real Aston merchants.
            for &(slot, flag) in &[
                (astonia_proto::WN_RHAND, astonia_proto::IF_SWORD),
                (astonia_proto::WN_BODY, astonia_proto::IF_WNBODY),
            ] {
                for (mx, my, wares) in &merchants {
                    let best = wares
                        .iter()
                        .filter(|it| (it.flags & flag) != 0)
                        .filter(|it| {
                            let price = World::shop_buy_price(
                                it,
                                agent.ch.eff_values[astonia_proto::V_BARTER],
                                0,
                            );
                            price <= agent.ch.gold
                                && crate::items::can_equip(
                                    it,
                                    slot,
                                    &agent.ch.inventory,
                                    &agent.ch.base_values,
                                    agent.ch.level,
                                    agent.ch.class_id,
                                )
                                .is_ok()
                        })
                        .max_by_key(|it| it.value)
                        .cloned();
                    if let Some(gear) = best {
                        let price = World::shop_buy_price(
                            &gear,
                            agent.ch.eff_values[astonia_proto::V_BARTER],
                            0,
                        );
                        if walk_with_portals(&mut agent, z3, (*mx, *my), 4, &quests, &rates) {
                            agent.ch.gold -= price;
                            agent.ch.inventory[slot] = Some(gear);
                            World::recalc_char_stats(&mut agent.ch, &rates, 0);
                            break;
                        }
                    }
                }
            }
            for (mx, my, wares) in &merchants {
                if let Some(pot) =
                    wares.iter().find(|it| it.template_key == "healing_potion2").cloned()
                {
                    let price = World::shop_buy_price(
                        &pot,
                        agent.ch.eff_values[astonia_proto::V_BARTER],
                        0,
                    );
                    if agent.ch.gold >= price * 5
                        && walk_with_portals(&mut agent, z3, (*mx, *my), 4, &quests, &rates)
                    {
                        for _ in 0..5 {
                            if let Some(free) = World::find_free_bag_slot(&agent.ch) {
                                agent.ch.gold -= price;
                                agent.ch.inventory[free] = Some(pot.clone());
                            }
                        }
                        break;
                    }
                }
            }
        }
        if let Some(sey) = find_npc_pos(z3, "Seymour") {
            if walk_with_portals(&mut agent, z3, sey, 4, &quests, &rates) {
                let _ = say_quest(&mut agent, z3, &quests, &rates, "loisan");
            }
        }
        if let Some(ger) = find_npc_pos(z3, "Gerassimo") {
            if walk_with_portals(&mut agent, z3, ger, 4, &quests, &rates) {
                let _ = say_quest(&mut agent, z3, &quests, &rates, "notes");
            }
        }
    }

    // ===== WALK INTO EACH REAL UNDER-ASTON (Zone 2) WING VIA ITS OWN ASTON ENTRANCE =====
    let _ = zones.ensure_zone(2);
    if agent.ch.area_id == 3 {
        // Wing 1: Loisan's dungeon (`link_loisan_below`) -> zombie_key1..5, zombie_skull1, zombie_skull2, loisan_chest5
        if use_named_portal(&mut agent, &mut zones, 3, "link_loisan_below", 2, &quests, &rates) {
            let z2 = zones.zone_mut(2).unwrap();
            let mut zkeys: Vec<(&str, u32)> = vec![
                ("zombie_key1", 0x0100_002D),
                ("zombie_key2", 0x0100_0030),
                ("zombie_key3", 0x0100_0031),
                ("zombie_key4", 0x0100_0032),
                ("zombie_key5", 0x0100_0033),
            ];
            for _ in 0..=zkeys.len() {
                let before = zkeys.len();
                zkeys
                    .retain(|&(k, id)| !hunt_item_from_npc(&mut agent, z2, k, id, &quests, &rates));
                if zkeys.is_empty() || zkeys.len() == before {
                    break;
                }
            }
            let _ =
                hunt_item_from_npc(&mut agent, z2, "zombie_skull1", 0x0100_0025, &quests, &rates);
            let _ =
                hunt_item_from_npc(&mut agent, z2, "zombie_skull2", 0x0100_0026, &quests, &rates);
            if walk_with_portals(&mut agent, z2, (118, 66), 2, &quests, &rates) {
                agent.tick += 10;
                let _ = z2.use_world_item(&mut agent.ch, 118, 66, &rates, agent.tick);
            } else {
                agent.blockers.push("find_loisan: cannot reach loisan_chest5 (118, 66)".into());
            }
            let _ = cross_zone_portal(&mut agent, &mut zones, 2, 3, &quests, &rates);
        }
        // Wing 2: Creeper tunnels (`link_creeper_below`) -> creeper_head
        if agent.ch.area_id == 3
            && use_named_portal(&mut agent, &mut zones, 3, "link_creeper_below", 2, &quests, &rates)
        {
            let z2 = zones.zone_mut(2).unwrap();
            let _ =
                hunt_item_from_npc(&mut agent, z2, "creeper_head", 0x0100_0036, &quests, &rates);
            let _ = cross_zone_portal(&mut agent, &mut zones, 2, 3, &quests, &rates);
        }
        // Wing 3: Astronomer's Moon Garden (`link_moony_below`) -> astro_note
        if agent.ch.area_id == 3
            && use_named_portal(&mut agent, &mut zones, 3, "link_moony_below", 2, &quests, &rates)
        {
            let z2 = zones.zone_mut(2).unwrap();
            let _ = hunt_item_from_npc(&mut agent, z2, "astro_note", 0x0100_0038, &quests, &rates);
            let _ = cross_zone_portal(&mut agent, &mut zones, 2, 3, &quests, &rates);
        }
        // Turn in all 5 Aston/Under-Aston quests back in Aston (Zone 3)!
        if agent.ch.area_id == 3 {
            let z3 = zones.zone_mut(3).unwrap();
            if let Some(sey) = find_npc_pos(z3, "Seymour") {
                if walk_with_portals(&mut agent, z3, sey, 4, &quests, &rates) {
                    if !give_quest_item(
                        &mut agent,
                        z3,
                        "Seymour",
                        "zombie_skull1",
                        0x0100_0025,
                        &quests,
                        &rates,
                    ) {
                        agent.blockers.push("loisans_house: turnin failed".into());
                    }
                    let _ = say_quest(&mut agent, z3, &quests, &rates, "silver");
                    if !give_quest_item(
                        &mut agent,
                        z3,
                        "Seymour",
                        "zombie_skull2",
                        0x0100_0026,
                        &quests,
                        &rates,
                    ) {
                        agent.blockers.push("the_silver_skull: turnin failed".into());
                    }
                    let _ = say_quest(&mut agent, z3, &quests, &rates, "find");
                    if !give_quest_item(
                        &mut agent,
                        z3,
                        "Seymour",
                        "treasure_24",
                        0x0100_0028,
                        &quests,
                        &rates,
                    ) {
                        agent.blockers.push("find_loisan: turnin failed".into());
                    }
                }
            }
            if let Some(kel) = find_npc_pos(z3, "Kelly") {
                if walk_with_portals(&mut agent, z3, kel, 4, &quests, &rates) {
                    let _ = say_quest(&mut agent, z3, &quests, &rates, "jeepers");
                    if !give_quest_item(
                        &mut agent,
                        z3,
                        "Kelly",
                        "creeper_head",
                        0x0100_0036,
                        &quests,
                        &rates,
                    ) {
                        agent.blockers.push("jeepers_creepers: turnin failed".into());
                    }
                }
            }
            if let Some(ger) = find_npc_pos(z3, "Gerassimo") {
                if walk_with_portals(&mut agent, z3, ger, 4, &quests, &rates)
                    && !give_quest_item(
                        &mut agent,
                        z3,
                        "Gerassimo",
                        "astro_note",
                        0x0100_0038,
                        &quests,
                        &rates,
                    )
                {
                    agent.blockers.push("astronomers_notes: turnin failed".into());
                }
            }
        }
    }

    agent
}

#[test]
#[ignore = "full Lv.1 Warrior/Mage no-teleport walkthrough (~55s); run with --ignored"]
fn lv1_warrior_and_mage_no_teleport_walkthrough() {
    let w = run_class_playthrough("WalkWarrior", 1);
    let m = run_class_playthrough("WalkMage", 2);
    eprintln!(
        "WARRIOR: lv={} steps={} kills={} deaths={} portals={} completed({})={:?}\n  blockers={:?}",
        w.ch.level,
        w.steps,
        w.kills,
        w.deaths,
        w.portals_used,
        w.completed.len(),
        w.completed,
        w.blockers
    );
    eprintln!(
        "MAGE:    lv={} steps={} kills={} deaths={} portals={} completed({})={:?}\n  blockers={:?}",
        m.ch.level,
        m.steps,
        m.kills,
        m.deaths,
        m.portals_used,
        m.completed.len(),
        m.completed,
        m.blockers
    );
    assert!(w.blockers.is_empty(), "Warrior blockers: {:?}", w.blockers);
    assert!(m.blockers.is_empty(), "Mage blockers: {:?}", m.blockers);
    assert_eq!(w.completed.len(), 18, "expected all 18 Cameron+Aston quests completed by Warrior");
    assert_eq!(m.completed.len(), 18, "expected all 18 Cameron+Aston quests completed by Mage");
}
