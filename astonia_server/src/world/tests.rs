use super::*;
use crate::templates::ItemTemplate;
use astonia_proto::{IF_USE, IF_WNRHAND, V_SWORD};

fn test_world() -> World {
    let mut tpl = TemplateCatalog::default();
    tpl.items.insert(
        "sword1q1".into(),
        ItemTemplate {
            key: "sword1q1".into(),
            name: "Sword".into(),
            sprite: 10200,
            value: 100,
            flags: IF_TAKE | IF_WNRHAND,
            mods: [(V_WEAPON as i16, 12), (-(V_SWORD as i16), 1), (0, 0), (0, 0), (0, 0)],
            ..ItemTemplate::default()
        },
    );
    tpl.items.insert(
        "healing_potion1".into(),
        ItemTemplate {
            key: "healing_potion1".into(),
            name: "Healing Potion".into(),
            sprite: 10292,
            value: 100,
            flags: IF_TAKE | IF_USE,
            driver: 1,
            drdata: vec![1, 8, 0, 0],
            ..ItemTemplate::default()
        },
    );
    tpl.items.insert(
        "empty_potion1".into(),
        ItemTemplate {
            key: "empty_potion1".into(),
            name: "Empty Potion".into(),
            sprite: 10290,
            value: 25,
            flags: IF_TAKE | IF_USE,
            ..ItemTemplate::default()
        },
    );
    tpl.items.insert(
        "door".into(),
        ItemTemplate {
            key: "door".into(),
            name: "Wood Door".into(),
            sprite: 20038,
            flags: IF_MOVEBLOCK | IF_SIGHTBLOCK | IF_USE | IF_DOOR,
            driver: 2,
            ..ItemTemplate::default()
        },
    );
    let mut bear = CharTemplate {
        key: "baby_bear".into(),
        name: "Baby Bear".into(),
        sprite: 20,
        flags: astonia_proto::CF_ALIVE | astonia_proto::CF_RESPAWN,
        arg: "aggressive=1;chardist=8;stopdist=18;".into(),
        ..CharTemplate::default()
    };
    bear.base_values[V_HP] = 10;
    bear.base_values[V_ATTACK] = 1;
    bear.base_values[V_PARRY] = 1;
    tpl.chars.insert("baby_bear".into(), bear);

    let mut map = WorldMap::empty(64, 64);
    map.item_spawns.push(crate::map::MapItemSpawn { x: 10, y: 10, template: "door".into() });
    World::from_map_and_templates(map, tpl)
}

#[test]
fn stat_recalc_and_skill_raise_work() {
    let world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 1);
    world.ensure_starter_gear(&mut ch);
    World::recalc_char_stats(&mut ch, &rates, 0);
    assert_eq!(ch.eff_values[V_WEAPON], 12);

    let msg = World::raise_skill(&mut ch, V_ATTACK, &rates, 0).unwrap();
    assert!(msg.contains("Raised Attack to 2"));
    assert!(ch.exp_used > 0);
}

#[test]
fn melee_combat_kills_and_respawns_npc() {
    let mut world = test_world();
    let rates = WorldRates { exp_multiplier: 2, gold_multiplier: 3, ..WorldRates::default() };
    let cn = world.spawn_npc("baby_bear", 15, 15).unwrap();
    let mut ch = make_test_char(1, 10);
    ch.x = 14;
    ch.y = 15;
    ch.exp = 0;
    ch.gold = 0;
    World::recalc_char_stats(&mut ch, &rates, 0);

    let mut killed = false;
    let mut rage = 0i32;
    for t in 1..40 {
        let (msgs, _, ks) = world.player_melee_attack(&mut ch, 100, cn, &mut rage, &rates, t);
        if !ks.is_empty() || msgs.iter().any(|m| m.contains("defeated")) {
            killed = true;
            break;
        }
    }
    assert!(killed);
    assert!(ch.exp > 0);
    assert!(ch.gold > 0);

    let idx = world.npc_idx_by_cn(cn).unwrap();
    let dead_until = world.npcs[idx].dead_until_tick.unwrap();
    world.tick_npcs(dead_until + 1, &[]);
    assert!(world.npcs[idx].is_alive());
}

#[test]
fn spells_potions_and_doors_work() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(2, 10);
    world.ensure_starter_gear(&mut ch);
    World::recalc_char_stats(&mut ch, &rates, 0);
    ch.hp = 5;
    ch.mana = 20;

    let mut bless = None;
    let (heal_msgs, _, _) = world.cast_spell(&mut ch, 100, SpellCast::Heal, &rates, 10, &mut bless);
    assert!(heal_msgs[0].contains("Heal restores"));
    assert!(ch.hp > 5);
    assert!(!world.effects.is_empty());

    let (bless_msgs, _, _) =
        world.cast_spell(&mut ch, 100, SpellCast::Bless, &rates, 10, &mut bless);
    assert!(bless_msgs[0].contains("Blessed"));
    assert!(bless.is_some());

    let (ms_msgs, _, _) =
        world.cast_spell(&mut ch, 100, SpellCast::MagicShield, &rates, 10, &mut bless);
    assert!(ms_msgs[0].contains("Magic Shield"));
    assert!(ch.lifeshield > 0);

    // Effect expiry
    world.tick_effects(100);
    assert!(world.effects.iter().any(|e| e.words[1] == CEF_BLESS));

    // Door toggle
    assert!(world.is_tile_blocked(10, 10, None));
    assert_eq!(world.use_world_item(&mut ch, 10, 10, &rates, 10), WorldUseOutcome::None);
    assert!(!world.is_tile_blocked(10, 10, None));
    world.use_world_item(&mut ch, 10, 10, &rates, 11);
    assert!(world.is_tile_blocked(10, 10, None));

    // Potion drinking turns healing_potion1 -> empty_potion1
    ch.hp = 1;
    let out = World::use_inventory_item(&mut ch, 31, &world.templates).unwrap();
    assert!(out.msg.contains("Healing Potion"));
    assert_eq!(ch.hp, 9);
    assert_eq!(ch.inventory[31].as_ref().map(|i| i.template_key.as_str()), Some("empty_potion1"));

    // Cross-zone portal, Transport pad, and Depot swap/fast-move
    world.items.insert(
        (12, 12),
        WorldItem {
            item: ItemInstance {
                driver: 10,
                drdata: vec![129, 0, 201, 0, 3, 0],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 0,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    assert_eq!(
        world.use_world_item(&mut ch, 12, 12, &rates, 12),
        WorldUseOutcome::Teleport {
            area: 3,
            x: 129,
            y: 201,
            msg: "\u{00B0}c5You step through the passage.".into(),
        }
    );

    world.items.insert(
        (13, 13),
        WorldItem {
            item: ItemInstance { driver: 18, ..ItemInstance::default() },
            is_door_open: false,
            closed_sprite: 0,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    assert_eq!(world.use_world_item(&mut ch, 13, 13, &rates, 13), WorldUseOutcome::OpenTeleportMap);

    world.items.insert(
        (14, 14),
        WorldItem {
            item: ItemInstance { flags: IF_DEPOT, ..ItemInstance::default() },
            is_door_open: false,
            closed_sprite: 0,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    assert_eq!(world.use_world_item(&mut ch, 14, 14, &rates, 14), WorldUseOutcome::OpenDepot);

    ch.citem = Some(ItemInstance {
        name: "Gem".into(),
        sprite: 50000,
        flags: IF_TAKE,
        ..ItemInstance::default()
    });
    World::depot_swap(&mut ch, 0).unwrap();
    assert!(ch.citem.is_none());
    assert_eq!(ch.depot[0].as_ref().map(|i| i.name.as_str()), Some("Gem"));
    assert!(World::depot_fast_move(&mut ch, 0).unwrap().contains("Withdrew Gem"));
    assert!(ch.depot[0].is_none());
}

#[test]
fn locked_door_gathering_and_professions_work() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 10);
    ch.exp = 50_000;
    let key_id: u32 = 0x0100_0002;
    world.items.insert(
        (20, 20),
        WorldItem {
            item: ItemInstance {
                sprite: 20038,
                flags: IF_MOVEBLOCK | IF_SIGHTBLOCK | IF_USE | IF_DOOR,
                driver: 2,
                drdata: vec![0, 0x02, 0x00, 0x00, 0x01, 1],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 20038,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    // Locked without key
    let res = world.use_world_item(&mut ch, 20, 20, &rates, 10);
    assert!(matches!(res, WorldUseOutcome::Messages(_)));
    assert!(world.is_tile_blocked(20, 20, None));
    // Unlocks with key & auto-closes after timer
    ch.inventory[30] = Some(ItemInstance {
        name: "Skel-Key-1".into(),
        id: key_id,
        flags: IF_TAKE,
        ..ItemInstance::default()
    });
    world.use_world_item(&mut ch, 20, 20, &rates, 10);
    assert!(!world.is_tile_blocked(20, 20, None));
    world.tick_world_items(10 + 16 * TICKS);
    assert!(world.is_tile_blocked(20, 20, None));

    // Profession training + Light/Dark mutual exclusion + Athlete speed bonus
    let base_spd = ch.eff_values[V_SPEED];
    assert!(World::learn_or_raise_prof(&mut ch, P_ATHLETE, &rates, 0).is_ok());
    assert!(ch.eff_values[V_SPEED] > base_spd);
    assert!(World::learn_or_raise_prof(&mut ch, P_LIGHT, &rates, 0).is_ok());
    assert!(World::learn_or_raise_prof(&mut ch, P_DARK, &rates, 0).is_err());

    // Herbalist flower gathering
    world.items.insert(
        (22, 22),
        WorldItem {
            item: ItemInstance {
                template_key: "crt_flower1".into(),
                name: "Adygalah".into(),
                sprite: 50192,
                flags: IF_USE,
                driver: 33,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 50192,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let picked = world.use_world_item(&mut ch, 22, 22, &rates, 20);
    assert!(matches!(picked, WorldUseOutcome::Messages(ref m) if m[0].contains("picked Adygalah")));
    let picked_again = world.use_world_item(&mut ch, 22, 22, &rates, 21);
    assert!(
        matches!(picked_again, WorldUseOutcome::Messages(ref m) if m[0].contains("Nothing left"))
    );
}

#[test]
fn orbs_metals_alchemy_and_shrines_work() {
    let mut world = test_world();
    world.templates.items.insert(
        "mana_potion1".into(),
        ItemTemplate {
            key: "mana_potion1".into(),
            name: "Mana Potion".into(),
            sprite: 10291,
            flags: IF_TAKE | IF_USE,
            ..ItemTemplate::default()
        },
    );
    world.templates.items.insert(
        "healing_potion2".into(),
        ItemTemplate {
            key: "healing_potion2".into(),
            name: "Healing Potion II".into(),
            sprite: 10296,
            flags: IF_TAKE | IF_USE,
            ..ItemTemplate::default()
        },
    );
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 10);

    // Orb enhancement + IF_NOENHANCE check
    let mut sword = ItemInstance {
        name: "Iron Sword".into(),
        flags: IF_TAKE | IF_WNRHAND,
        mods: [(V_WEAPON as i16, 10), (0, 0), (0, 0), (0, 0), (0, 0)],
        ..ItemInstance::default()
    };
    let orb = ItemInstance {
        name: "Orb of 5 Attack".into(),
        driver: 83,
        drdata: vec![V_ATTACK as u8, 5],
        ..ItemInstance::default()
    };
    assert!(World::enhance_item_with_orb_prof(&mut sword, &orb, 0).unwrap().contains("+5 Attack"));
    assert!(sword.mods.iter().any(|&(m, v)| m == V_ATTACK as i16 && v == 5));
    let mut cursed = sword.clone();
    cursed.flags |= IF_NOENHANCE;
    assert!(World::enhance_item_with_orb_prof(&mut cursed, &orb, 0).is_err());

    // Silver/Gold metal enhancement
    let gold_bar = ItemInstance {
        name: "Gold".into(),
        driver: 61,
        drdata: vec![2, 100, 0, 0, 0],
        ..ItemInstance::default()
    };
    assert!(
        World::enhance_item_with_metal_prof(&mut sword, &gold_bar, 0).unwrap().contains("Gilded")
    );
    assert_eq!(sword.mods[0].1, 18); // 10 + 8

    // Alchemy brewing with Alchemist tier scaling
    ch.prof[P_ALCHEMIST] = 5;
    ch.inventory[30] = Some(ItemInstance {
        template_key: "empty_potion1".into(),
        driver: 32,
        ..ItemInstance::default()
    });
    ch.inventory[31] = Some(ItemInstance {
        template_key: "alc_flower1".into(),
        id: 0x0100_0043,
        ..ItemInstance::default()
    });
    let brewed = World::brew_potion(&mut ch, "healing", &world.templates).unwrap();
    assert!(brewed.contains("Tier 2"));
    assert_eq!(ch.inventory[30].as_ref().map(|i| i.template_key.as_str()), Some("healing_potion2"));

    // World Shrine blessing & duplicate guard
    world.items.insert(
        (30, 30),
        WorldItem {
            item: ItemInstance {
                name: "Ancient Shrine".into(),
                driver: 23,
                drdata: vec![3],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 0,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let s1 = world.use_world_item(&mut ch, 30, 30, &rates, 10);
    assert!(matches!(s1, WorldUseOutcome::ShrineUsed(_)));
    assert_ne!(ch.shrine_used[0] & (1 << 3), 0);
    let s2 = world.use_world_item(&mut ch, 30, 30, &rates, 11);
    assert!(matches!(s2, WorldUseOutcome::Messages(ref m) if m[0].contains("already received")));
}

#[test]
fn step_action_and_balltrap_mechanics() {
    let mut world =
        World::from_map_and_templates(WorldMap::empty(64, 64), TemplateCatalog::default());
    world.items.insert(
        (12, 10),
        WorldItem {
            item: ItemInstance {
                name: "Castle Door".into(),
                driver: 2,
                flags: IF_DOOR | IF_MOVEBLOCK | IF_SIGHTBLOCK,
                sprite: 100,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 100,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    world.items.insert(
        (10, 10),
        WorldItem {
            item: ItemInstance {
                name: "opentrap".into(),
                driver: 6,
                flags: IF_STEPACTION,
                drdata: vec![12, 10],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 0,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    assert!(world.tile_blocks_sight(12, 10));
    let out = world.trigger_step_action(10, 10, 100);
    assert!(matches!(out, Some(StepActionOutcome::Message(_))));
    assert!(!world.tile_blocks_sight(12, 10));
    assert!(world.items.get(&(12, 10)).unwrap().is_door_open);

    // Step teleporter (driver 10)
    world.items.insert(
        (15, 15),
        WorldItem {
            item: ItemInstance {
                name: "city_exit".into(),
                driver: 10,
                flags: IF_STEPACTION,
                drdata: vec![50, 0, 60, 0, 2, 0],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 0,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    assert_eq!(
        world.trigger_step_action(15, 15, 100),
        Some(StepActionOutcome::Teleport { area: 2, x: 50, y: 60 })
    );

    // Ball trap (driver 3) firing +6 east with power 40
    world.items.insert(
        (20, 20),
        WorldItem {
            item: ItemInstance {
                name: "balltrap".into(),
                driver: 3,
                drdata: vec![128 + 6, 128, 40],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 0,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let misses = world.tick_balltraps(200, &[(100, 20, 25)]);
    assert!(misses.is_empty());
    let hits = world.tick_balltraps(200, &[(100, 23, 20)]);
    assert_eq!(hits, vec![(100, 20)]);
}

#[test]
fn spells_blocked_by_walls_and_cover_all_ten() {
    let mut map = WorldMap::empty(32, 32);
    // Solid wall along x = 12 blocking sight and movement
    for y in 0..32 {
        map.tiles[12 + y * 32].flags |= astonia_proto::MF_SIGHTBLOCK | astonia_proto::MF_MOVEBLOCK;
    }
    let mut tpl = TemplateCatalog::default();
    tpl.chars.insert(
        "skel".into(),
        CharTemplate {
            key: "skel".into(),
            name: "Skeleton".into(),
            flags: CF_HASNAME,
            base_values: {
                let mut bv = [0i16; astonia_proto::V_MAX];
                bv[astonia_proto::V_HP] = 50;
                bv
            },
            ..CharTemplate::default()
        },
    );
    let mut world = World::from_map_and_templates(map, tpl);
    world.spawn_npc("skel", 13, 10);
    let mut ch = make_test_char(2, 20);
    ch.x = 10;
    ch.y = 10;
    ch.mana = 100;
    ch.max_mana = 100;
    ch.endurance = 50;
    ch.max_endurance = 50;
    ch.base_values[V_FIREBALL] = 10;
    ch.base_values[V_FLASH] = 10;
    ch.base_values[V_FREEZE] = 10;
    ch.base_values[V_PULSE] = 10;
    let rates = WorldRates::default();
    World::recalc_char_stats(&mut ch, &rates, 0);
    let mut bless = None;

    // Fireball, Ball, Flash, Freeze, Pulse, and FireRing must not hit enemy behind wall.
    for spell in [
        SpellCast::Fireball { x: 13, y: 10, target_cn: None },
        SpellCast::Ball { x: 13, y: 10, target_cn: None },
        SpellCast::Flash,
        SpellCast::Freeze,
        SpellCast::Pulse,
        SpellCast::FireRing,
    ] {
        world.cast_spell(&mut ch, 100, spell, &rates, 100, &mut bless);
    }
    assert_eq!(world.npcs[0].hp, world.npcs[0].max_hp);
    assert_eq!(world.npcs[0].frozen_until_tick, 0);
    assert!(world.effects.iter().any(|e| e.words[1] == CEF_FIREBALL));
    assert!(world.effects.iter().any(|e| e.words[1] == CEF_BALL));
    assert!(world.effects.iter().any(|e| e.words[1] == CEF_FLASH));
    assert!(world.effects.iter().any(|e| e.words[1] == CEF_PULSE));
    assert!(world.effects.iter().any(|e| e.words[1] == CEF_FIRERING));
}

#[test]
fn spell_effect_durations_match_60hz_and_projectile_speed() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut bless = None;

    let mut mage = make_test_char(2, 10);
    mage.x = 10;
    mage.y = 10;
    World::recalc_char_stats(&mut mage, &rates, 0);
    mage.mana = mage.max_mana;
    let t0 = 1000u32;

    // Ball traveling 10 tiles at step=128 (8 legacy ticks/tile) must live 80 legacy ticks = 200 @ 60 Hz.
    world.cast_spell(
        &mut mage,
        100,
        SpellCast::Ball { x: 20, y: 10, target_cn: None },
        &rates,
        t0,
        &mut bless,
    );
    let ball = world.effects.iter().find(|e| e.words[1] == CEF_BALL).unwrap();
    assert_eq!(ball.expires_at_tick, t0 + ticks_from_legacy(80));

    // Flash orbiting orb lives 4-8 seconds (scales gently with V_DURATION) and deduplicates on recast.
    world.cast_spell(&mut mage, 100, SpellCast::Flash, &rates, t0, &mut bless);
    let flash = world.effects.iter().find(|e| e.words[1] == CEF_FLASH).unwrap();
    let expected_flash = (4 + mage.eff_values[V_DURATION].max(0) as u32 / 8).min(8);
    assert_eq!(flash.expires_at_tick, t0 + expected_flash * TICKS);
    world.cast_spell(&mut mage, 100, SpellCast::Flash, &rates, t0 + 10, &mut bless);
    assert_eq!(
        world.effects.iter().filter(|e| e.words[1] == CEF_FLASH).count(),
        1,
        "recasting Flash must refresh instead of stacking orbs"
    );
    world.tick_effects(t0 + 10 + expected_flash * TICKS);
    assert!(
        world.effects.iter().all(|e| e.words[1] != CEF_FLASH),
        "Flash orb must cleanly expire at expires_at_tick"
    );

    // Warcry graphic must match its 3s stun duration.
    let mut war = make_test_char(1, 10);
    war.x = 10;
    war.y = 10;
    World::recalc_char_stats(&mut war, &rates, 0);
    war.endurance = war.max_endurance;
    world.cast_spell(&mut war, 101, SpellCast::Warcry, &rates, t0, &mut bless);
    let wc = world.effects.iter().find(|e| e.words[1] == CEF_WARCRY).unwrap();
    assert_eq!(wc.expires_at_tick, t0 + 3 * TICKS);
}

#[test]
fn npc_ambient_ai_greets_faces_paces_and_respects_cooldowns() {
    let mut world = test_world();
    let quests = crate::quests::QuestCatalog {
        quests: vec![crate::quests::QuestDef {
            id: "test_q".into(),
            title: "Courtyard Watch".into(),
            description: "".into(),
            npc: "James".into(),
            trigger_words: vec!["hello".into()],
            complete_words: vec![],
            requires_level: 1,
            requires_flags: vec![],
            grants_flags: vec![],
            reward_exp: 0,
            reward_gold: 0,
            start_items: vec![],
            reward_items: vec![],
            target_npc: None,
            target_kills: 0,
            turnin_npc: None,
            turnin_item: None,
            turnin_item_id: None,
            start_text: "".into(),
            complete_text: "".into(),
            already_done_text: "".into(),
            questlog_index: None,
        }],
    };

    let james_tpl = CharTemplate {
        key: "james".into(),
        name: "James".into(),
        flags: astonia_proto::CF_NOATTACK | astonia_proto::CF_IMMORTAL | CF_HASNAME,
        driver: 12,
        ..CharTemplate::default()
    };
    let jcn = world.spawn_npc_from_template(&james_tpl, 20, 20);
    let jidx = world.npc_idx_by_cn(jcn).unwrap();

    // Player walks up to James -> James faces player and greets with 'hello' once.
    let sp1 = world.tick_npc_ambient(100, &[(101, 22, 20)], &quests);
    assert_eq!(sp1.len(), 1);
    assert_eq!(sp1[0].npc_name, "James");
    assert!(sp1[0].text.contains("hello"));
    assert_eq!(world.npcs[jidx].dir, dir_from_delta(2, 0));

    // Subsequent tick must not re-greet (90s cooldown).
    let sp2 = world.tick_npc_ambient(110, &[(101, 22, 20)], &quests);
    assert!(sp2.is_empty());

    // After cooldown expires, James greets again.
    let sp3 = world.tick_npc_ambient(100 + 91 * TICKS, &[(101, 22, 20)], &quests);
    assert_eq!(sp3.len(), 1);

    // Merchant stays at post and greets approaching player.
    let merch_tpl = CharTemplate {
        key: "dolf".into(),
        name: "Dolf".into(),
        flags: astonia_proto::CF_NOATTACK | astonia_proto::CF_IMMORTAL | CF_HASNAME,
        driver: 6,
        ..CharTemplate::default()
    };
    let mcn = world.spawn_npc_from_template(&merch_tpl, 30, 30);
    let midx = world.npc_idx_by_cn(mcn).unwrap();
    let msp = world.tick_npc_ambient(100, &[(101, 32, 30)], &quests);
    assert_eq!(msp.len(), 1);
    assert_eq!(msp[0].npc_name, "Dolf");
    assert_eq!((world.npcs[midx].x, world.npcs[midx].y), (30, 30));

    // Idle hostile bandit paces within 2 tiles of home when player is outside aggro range.
    let bandit_tpl = CharTemplate {
        key: "robber".into(),
        name: "Robber".into(),
        flags: astonia_proto::CF_RESPAWN,
        driver: 7,
        arg: "aggressive=1;startdist=5;chardist=0;stopdist=20;".into(),
        ..CharTemplate::default()
    };
    let bcn = world.spawn_npc_from_template(&bandit_tpl, 45, 45);
    let bidx = world.npc_idx_by_cn(bcn).unwrap();
    world.npcs[bidx].next_ambient_tick = 100;
    for t in (100..2500).step_by(60) {
        let _ = world.tick_npc_ambient(t, &[(101, 55, 45)], &quests);
        assert!(
            (world.npcs[bidx].x - 45).abs().max((world.npcs[bidx].y - 45).abs()) <= 2,
            "idle bandit must stay within 2 tiles of home"
        );
    }

    // Alerted humanoid bandit emits an aggro bark once per cooldown.
    world.npcs[bidx].target_player_cn = Some(101);
    let bsp1 = world.tick_npc_ambient(3000, &[(101, 47, 45)], &quests);
    assert_eq!(bsp1.len(), 1);
    assert_eq!(bsp1[0].npc_name, "Robber");
    let bsp2 = world.tick_npc_ambient(3010, &[(101, 47, 45)], &quests);
    assert!(bsp2.is_empty());
}

#[test]
fn steel_doors_randchests_books_recall_cure_and_combinables_work() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 10);
    World::recalc_char_stats(&mut ch, &rates, 0);

    // 1. Steel door (driver == 31) opens & clears MOVEBLOCK/SIGHTBLOCK
    let steel = ItemInstance {
        template_key: "clan_door_100a".into(),
        name: "Steel Door".into(),
        sprite: 20124,
        flags: IF_MOVEBLOCK | IF_SIGHTBLOCK | IF_USE,
        driver: 31,
        drdata: vec![0, 0x64, 0, 0, 0, 0, 1],
        ..ItemInstance::default()
    };
    world.items.insert(
        (25, 25),
        WorldItem {
            closed_sprite: 20124,
            item: steel,
            is_door_open: false,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    world.use_world_item(&mut ch, 25, 25, &rates, 100);
    assert!(world.items[&(25, 25)].is_door_open);
    assert_eq!(world.items[&(25, 25)].item.flags & IF_MOVEBLOCK, 0);

    // 2. Random loot chest (driver == 34) grants silver + cooldown
    let rchest = ItemInstance {
        template_key: "randchest1to10".into(),
        name: "Chest".into(),
        flags: IF_USE | IF_MOVEBLOCK,
        driver: 34,
        drdata: vec![20, 1],
        ..ItemInstance::default()
    };
    world.items.insert(
        (26, 25),
        WorldItem {
            closed_sprite: 20088,
            item: rchest,
            is_door_open: false,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let gold_before = ch.gold;
    let out1 = world.use_world_item(&mut ch, 26, 25, &rates, 100);
    assert!(ch.gold > gold_before, "random chest must grant silver: {out1:?}");
    let out2 = world.use_world_item(&mut ch, 26, 25, &rates, 105);
    assert!(matches!(out2, WorldUseOutcome::Messages(m) if m[0].contains("empty")));

    // 3. Readable book (driver == 16)
    let book = ItemInstance {
        template_key: "runes_book1".into(),
        name: "Book".into(),
        flags: IF_USE,
        driver: 16,
        drdata: vec![0x1f],
        ..ItemInstance::default()
    };
    world.items.insert(
        (27, 25),
        WorldItem {
            closed_sprite: 50118,
            item: book,
            is_door_open: false,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let bout = world.use_world_item(&mut ch, 27, 25, &rates, 100);
    assert!(matches!(bout, WorldUseOutcome::Messages(m) if m[0].contains("Ancient runes")));

    // 4. Recall scroll (driver == 13) enforces max level cap
    ch.level = 10;
    ch.inventory[BAG_START] = Some(ItemInstance {
        template_key: "recall_5".into(),
        name: "Recall Scroll".into(),
        flags: IF_TAKE | IF_USE,
        driver: 13,
        drdata: vec![5],
        ..ItemInstance::default()
    });
    assert!(World::use_inventory_item(&mut ch, BAG_START, &world.templates).is_err());
    ch.level = 4;
    let tp_out = World::use_inventory_item(&mut ch, BAG_START, &world.templates).unwrap();
    assert!(tp_out.teleported);
    assert!(ch.inventory[BAG_START].is_none());

    // 5. Cure Poison (driver == 88) heals, flags cured_afflictions, and returns empty flask
    ch.hp = 5;
    ch.inventory[BAG_START] = Some(ItemInstance {
        template_key: "cure_poison1".into(),
        name: "Cure Poison".into(),
        flags: IF_TAKE | IF_USE,
        driver: 88,
        drdata: vec![0],
        ..ItemInstance::default()
    });
    let cure_out = World::use_inventory_item(&mut ch, BAG_START, &world.templates).unwrap();
    assert!(cure_out.msg.contains("toxins clear"));
    assert!(cure_out.cured_afflictions);
    assert!(ch.hp > 5);
}

#[test]
fn ticking_spells_immunity_and_duration_scaling_work() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut bless = None;

    let mut mob_tpl = CharTemplate {
        key: "immune_mob".into(),
        name: "Golem".into(),
        flags: astonia_proto::CF_RESPAWN,
        driver: 7,
        arg: "aggressive=1;startdist=8;chardist=0;stopdist=20;".into(),
        ..CharTemplate::default()
    };
    mob_tpl.base_values[V_HP] = 200;
    mob_tpl.base_values[V_IMMUNITY] = 50; // 50% mitigation (100 / (100 + 100))
    let cn = world.spawn_npc_from_template(&mob_tpl, 12, 10);
    let idx = world.npc_idx_by_cn(cn).unwrap();

    let mut mage = make_test_char(2, 10);
    mage.x = 10;
    mage.y = 10;
    mage.base_values[V_DURATION] = 10;
    World::recalc_char_stats(&mut mage, &rates, 0);
    mage.mana = mage.max_mana;

    // Flash duration scales with V_DURATION (4..=8s) and ticks periodically.
    let t0 = 500u32;
    let expected_secs = (4 + mage.eff_values[V_DURATION].max(0) as u32 / 8).min(8);
    assert!(expected_secs > 4, "raised V_DURATION must extend Flash beyond 4s base");
    world.cast_spell(&mut mage, 100, SpellCast::Flash, &rates, t0, &mut bless);
    let flash = world.effects.iter().find(|e| e.words[1] == CEF_FLASH).unwrap();
    assert_eq!(flash.expires_at_tick, t0 + expected_secs * TICKS);
    let hp_after_cast = world.npcs[idx].hp;
    let (fmsgs, _, fsfx) = world.tick_spell_fields_for_player(&mut mage, 100, &rates, t0 + TICKS);
    assert!(!fmsgs.is_empty(), "Flash aura must zap periodically");
    assert_eq!(fsfx, Some(crate::wire::SFX_LIGHTNING));
    assert!(world.npcs[idx].hp < hp_after_cast);

    // High immunity reduces magic damage relative to raw input.
    let hp_before = world.npcs[idx].hp;
    let _ = world.damage_npc_magic(idx, &mut mage, 20, "TestSpell", &rates, t0 + TICKS + 1);
    assert_eq!(hp_before - world.npcs[idx].hp, 10);
}

#[test]
fn guard_engages_nearby_hostile_and_lore_npcs_respond() {
    let mut world = test_world();
    let quests = crate::quests::QuestCatalog::default();

    let mut guard_tpl = CharTemplate {
        key: "city_guard".into(),
        name: "Newbie Guard".into(),
        flags: astonia_proto::CF_NOATTACK | astonia_proto::CF_IMMORTAL | CF_HASNAME,
        driver: 62,
        ..CharTemplate::default()
    };
    guard_tpl.base_values[V_HP] = 100;
    let _gcn = world.spawn_npc_from_template(&guard_tpl, 20, 20);

    let mut mob_tpl = CharTemplate {
        key: "skel".into(),
        name: "Skeleton".into(),
        flags: astonia_proto::CF_RESPAWN,
        driver: 7,
        arg: "aggressive=1;startdist=8;chardist=0;stopdist=20;".into(),
        ..CharTemplate::default()
    };
    mob_tpl.base_values[V_HP] = 20;
    let mcn = world.spawn_npc_from_template(&mob_tpl, 21, 20);
    let midx = world.npc_idx_by_cn(mcn).unwrap();

    // Guard attacks adjacent hostile mob and barks.
    let sp = world.tick_npc_ambient(200, &[(101, 22, 20)], &quests);
    assert!(world.npcs[midx].hp < 20, "Guard must strike nearby hostile mob");
    assert!(sp.iter().any(|s| s.npc_name == "Newbie Guard" && s.text.contains("To arms")));

    // James heals low-level players and answers lore questions.
    let mut ch = make_test_char(1, 3);
    ch.x = 123;
    ch.y = 183;
    let (npc, reply, healed) = world.handle_npc_lore_speech(&ch, "heal me", "Recruit").unwrap();
    assert_eq!(npc, "James");
    assert!(healed);
    assert!(reply.contains("mended"));

    let (_, lore, healed2) =
        world.handle_npc_lore_speech(&ch, "tell me about cameron", "Recruit").unwrap();
    assert!(!healed2);
    assert!(lore.contains("Cameron"));
}

#[test]
fn class_restrictions_block_mage_warcry_and_warrior_spells() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut bless = None;

    let mut mage = make_test_char(2, 10);
    World::recalc_char_stats(&mut mage, &rates, 0);
    mage.endurance = mage.max_endurance;
    let mage_end_before = mage.endurance;
    assert_eq!(mage.eff_values[V_WARCRY], 0);
    let (msgs, anim, _) =
        world.cast_spell(&mut mage, 100, SpellCast::Warcry, &rates, 100, &mut bless);
    assert_eq!(anim, AC_IDLE);
    assert_eq!(mage.endurance, mage_end_before);
    assert!(msgs[0].contains("do not know Warcry"));

    let mut war = make_test_char(1, 10);
    World::recalc_char_stats(&mut war, &rates, 0);
    war.mana = 20;
    war.max_mana = 20;
    war.endurance = war.max_endurance;
    let war_end_before = war.endurance;
    for spell in [
        SpellCast::Fireball { x: 12, y: 12, target_cn: None },
        SpellCast::Ball { x: 12, y: 12, target_cn: None },
        SpellCast::Flash,
        SpellCast::Freeze,
        SpellCast::Heal,
        SpellCast::Bless,
        SpellCast::MagicShield,
        SpellCast::Pulse,
        SpellCast::FireRing,
    ] {
        let (_, anim, _) = world.cast_spell(&mut war, 101, spell, &rates, 101, &mut bless);
        assert_eq!(anim, AC_IDLE, "Warrior must not cast {spell:?}");
    }
    let (_, anim, _) = world.cast_spell(&mut war, 101, SpellCast::Warcry, &rates, 102, &mut bless);
    assert_eq!(anim, AC_WARCRY);
    assert_eq!(war.endurance, war_end_before - 4);
}

#[test]
fn faction_group_helper_aggro_and_target_tracking() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 10);
    ch.x = 14;
    ch.y = 15;
    ch.base_values[V_ATTACK] = 100; // guarantee hit on first swing
    World::recalc_char_stats(&mut ch, &rates, 0);

    let victim_cn = world.spawn_npc("baby_bear", 15, 15).unwrap();
    let ally_cn = world.spawn_npc("baby_bear", 18, 15).unwrap();
    let other_cn = world.spawn_npc("baby_bear", 17, 16).unwrap();

    // Put victim + ally in faction 3 with short aggro_dist (so ally wouldn't aggro normally),
    // and other in faction 4.
    let v_idx = world.npc_idx_by_cn(victim_cn).unwrap();
    let a_idx = world.npc_idx_by_cn(ally_cn).unwrap();
    let o_idx = world.npc_idx_by_cn(other_cn).unwrap();
    world.npcs[v_idx].group = 3;
    world.npcs[v_idx].is_helper = true;
    world.npcs[v_idx].hp = 200;
    world.npcs[v_idx].max_hp = 200;
    world.npcs[a_idx].group = 3;
    world.npcs[a_idx].aggro_dist = 1;
    world.npcs[a_idx].stop_dist = 10;
    world.npcs[o_idx].group = 4;
    world.npcs[o_idx].aggro_dist = 1;
    world.npcs[o_idx].stop_dist = 10;

    let mut rage = 0i32;
    world.player_melee_attack(&mut ch, 105, victim_cn, &mut rage, &rates, 1);

    assert_eq!(world.npcs[v_idx].target_player_cn, Some(105));
    assert_eq!(world.npcs[a_idx].target_player_cn, Some(105));
    assert_eq!(world.npcs[o_idx].target_player_cn, None);

    // Tick NPCs with player 105 outside ally's aggro_dist (4 tiles > 1) but inside stop_dist (10):
    // ally begins smooth AC_WALK (keeping origin x during animation) and commits dest at end tick.
    let ally_start_x = world.npcs[a_idx].x;
    let other_start = (world.npcs[o_idx].x, world.npcs[o_idx].y);
    world.tick_npcs(10, &[(105, 14, 15)]);
    assert_eq!(world.npcs[a_idx].action, AC_WALK, "alerted ally should start walking");
    assert_eq!(world.npcs[a_idx].x, ally_start_x, "origin x held during AC_WALK (no rubberband)");
    let end_t = world.npcs[a_idx].action_end_tick;
    world.tick_npcs(end_t, &[(105, 14, 15)]);
    assert!(
        world.npcs[a_idx].x < ally_start_x,
        "alerted ally should commit step toward player 105"
    );
    assert_eq!((world.npcs[o_idx].x, world.npcs[o_idx].y), other_start);
}

#[test]
fn kill_npc_drops_all_loot_templates_and_armor_mitigates() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let cn = world.spawn_npc("baby_bear", 15, 15).unwrap();
    let idx = world.npc_idx_by_cn(cn).unwrap();
    world.npcs[idx].loot_templates = vec!["healing_potion1".into(), "empty_potion1".into()];

    let mut ch = make_test_char(1, 10);
    World::recalc_char_stats(&mut ch, &rates, 0);
    let _ = world.kill_npc(idx, &mut ch, &rates, 1);

    let dropped_keys: Vec<String> =
        world.items.values().map(|wi| wi.item.template_key.clone()).collect();
    assert!(dropped_keys.contains(&"healing_potion1".into()));
    assert!(dropped_keys.contains(&"empty_potion1".into()));

    ch.hp = 50;
    ch.lifeshield = 0;
    ch.eff_values[V_ARMOR] = 200; // reduces raw dmg by 5
    let dealt = World::apply_npc_attack(&mut ch, 12);
    assert_eq!(dealt, 7);
    assert_eq!(ch.hp, 43);

    ch.eff_values[V_ARMOR] = 1000;
    ch.lifeshield = 1;
    let clamped = World::apply_npc_attack(&mut ch, 3);
    assert_eq!(clamped, 1);
    assert_eq!(ch.lifeshield, 0);
    assert_eq!(ch.hp, 43);
}

#[test]
fn driver_26_zombie_is_hostile_and_driver_129_berry_plant_gathers() {
    let mut world = test_world();
    world.templates.items.insert(
        "lizard_brown_berry".into(),
        ItemTemplate {
            key: "lizard_brown_berry".into(),
            name: "Brown berry".into(),
            flags: IF_TAKE | IF_QUEST,
            ..ItemTemplate::default()
        },
    );
    world.templates.items.insert(
        "lizard_brown_berry_plant".into(),
        ItemTemplate {
            key: "lizard_brown_berry_plant".into(),
            name: "Brown berry plant".into(),
            flags: IF_USE,
            driver: 129,
            ..ItemTemplate::default()
        },
    );
    let mut z = CharTemplate {
        key: "huge_baddy1".into(),
        name: "Superior Zombie".into(),
        flags: astonia_proto::CF_RESPAWN,
        driver: 26,
        arg: "1".into(),
        ..CharTemplate::default()
    };
    z.base_values[V_HP] = 15;
    let cn = world.spawn_npc_from_template(&z, 12, 12);
    assert!(world.npc_by_cn(cn).unwrap().is_hostile);

    let plant =
        ItemInstance::from_template(world.templates.items.get("lizard_brown_berry_plant").unwrap());
    world.items.insert(
        (20, 20),
        WorldItem {
            closed_sprite: plant.sprite,
            item: plant,
            is_door_open: false,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let mut ch = make_test_char(1, 10);
    let rates = WorldRates::default();
    let out = world.use_world_item(&mut ch, 20, 20, &rates, 100);
    assert!(matches!(out, WorldUseOutcome::Messages(m) if m[0].contains("Brown berry")));
    assert!(ch.inventory.iter().flatten().any(|it| it.template_key == "lizard_brown_berry"));
}

#[test]
fn hostile_npc_aggros_within_los_and_not_through_walls() {
    let mut world = test_world();
    let mut tpl = CharTemplate {
        key: "wood_thief_test".into(),
        name: "Thief".into(),
        flags: astonia_proto::CF_RESPAWN,
        driver: 7,
        arg: "aggressive=1;helper=1;startdist=20;chardist=0;stopdist=50;".into(),
        ..CharTemplate::default()
    };
    tpl.base_values[V_HP] = 10;
    let cn = world.spawn_npc_from_template(&tpl, 10, 10);
    let idx = world.npc_idx_by_cn(cn).unwrap();
    assert_eq!(world.npcs[idx].aggro_dist, 20);

    // Solid wall between NPC (10,10) and player (16,10) blocks aggro.
    let w = world.map.width;
    world.map.tiles[13 + 10 * w].flags |= astonia_proto::MF_SIGHTBLOCK;
    world.tick_npcs(100, &[(101, 16, 10)]);
    assert_eq!(world.npcs[idx].x, 10, "NPC must not aggro through sight-blocking wall");

    // Once the wall is cleared and player is within startdist (6 <= 20), NPC notices with a
    // brief reaction beat + emits aggro SFX, then chases once aggro_ready_tick elapses.
    world.map.tiles[13 + 10 * w].flags &= !astonia_proto::MF_SIGHTBLOCK;
    world.tick_npcs(101, &[(101, 16, 10)]);
    assert_eq!(world.npcs[idx].target_player_cn, Some(101), "NPC should lock onto spotted player");
    assert_eq!(
        world.npcs[idx].x, 10,
        "NPC pauses briefly on first notice instead of instant charge"
    );
    assert!(!world.take_aggro_sounds().is_empty(), "passive aggro must emit SFX_AGGRO position");
    let ready_t = world.npcs[idx].aggro_ready_tick;
    world.tick_npcs(ready_t, &[(101, 16, 10)]);
    assert_eq!(world.npcs[idx].action, AC_WALK, "NPC should chase after notice beat");
    let end_t = world.npcs[idx].action_end_tick;
    world.tick_npcs(end_t, &[(101, 16, 10)]);
    assert!(world.npcs[idx].x > 10, "NPC should advance toward player inside LOS and startdist");
}

#[test]
fn has_key_combines_canonical_three_part_keys() {
    let mut ch = make_test_char(1, 30);
    assert!(!World::has_key(&ch, 0x0600_0010));
    for (slot, k) in [(30, "warr_bluekey1"), (31, "warr_bluekey2"), (32, "warr_bluekey3")] {
        ch.inventory[slot] = Some(ItemInstance {
            template_key: k.into(),
            name: k.into(),
            ..ItemInstance::default()
        });
    }
    assert!(World::has_key(&ch, 0x0600_0010));
    assert!(!World::has_key(&ch, 0x1300_0089));
    for (slot, k) in [(33, "Golem_key_part1"), (34, "Golem_key_part2"), (35, "Golem_key_part3")] {
        ch.inventory[slot] = Some(ItemInstance {
            template_key: k.into(),
            name: k.into(),
            ..ItemInstance::default()
        });
    }
    assert!(World::has_key(&ch, 0x1300_0089));
}

#[test]
fn burn_dot_poison_flags_and_stat_buff_elixirs_work() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut bless = None;

    // 1. Fireball ignites surviving NPC with CEF_BURN and BurnDot ticks HP down
    let mut mage = make_test_char(2, 15);
    mage.x = 12;
    mage.y = 12;
    World::recalc_char_stats(&mut mage, &rates, 0);
    mage.mana = mage.max_mana;
    let skel_cn = world.spawn_npc("baby_bear", 14, 12).unwrap();
    let sidx = world.npc_idx_by_cn(skel_cn).unwrap();
    world.npcs[sidx].hp = 120;
    world.npcs[sidx].max_hp = 120;

    let (_, _, kills) = world.cast_spell(
        &mut mage,
        100,
        SpellCast::Fireball { x: 14, y: 12, target_cn: Some(skel_cn) },
        &rates,
        10,
        &mut bless,
    );
    assert!(kills.is_empty());
    let hp_after_hit = world.npcs[sidx].hp;
    assert!(world.npcs[sidx].burn_until_tick > 10);
    assert!(world.effects.iter().any(|e| e.words[1] == CEF_BURN && e.words[2] == skel_cn as i32));

    let (bmsgs, _, _) = world.tick_spell_fields_for_player(&mut mage, 100, &rates, 10 + TICKS);
    assert!(bmsgs.iter().any(|m| m.contains("Burn")), "Burn DoT should tick on NPC");
    assert!(world.npcs[sidx].hp < hp_after_hit);

    // 2. Poisonous & fire mobs flag inflict_poison / inflict_burn on NpcAttackEvent
    assert!(World::npc_inflicts_poison("Cave Spider", "cave_spider"));
    assert!(World::npc_inflicts_poison("Shadow Assassin", "thief_assassin"));
    assert!(!World::npc_inflicts_poison("Skeleton", "skeleton"));
    assert!(World::npc_inflicts_burn("Fire Skeleton", "fire_skeleton", 0));
    assert!(World::npc_inflicts_burn("Mage", "dark_mage", 15));

    // 3. Brewing `/brew elixir` yields a driver 14 stat-buff elixir that returns potion_buff
    mage.inventory[BAG_START] = Some(ItemInstance {
        template_key: "empty_potion1".into(),
        name: "Empty Potion".into(),
        flags: IF_TAKE | IF_USE,
        driver: 32,
        ..ItemInstance::default()
    });
    mage.inventory[BAG_START + 1] = Some(ItemInstance {
        template_key: "alc_flower".into(),
        name: "Flower".into(),
        flags: IF_TAKE,
        ..ItemInstance::default()
    });
    let brew_msg = World::brew_potion(&mut mage, "elixir", &world.templates).unwrap();
    assert!(brew_msg.contains("Elixir of Might"));
    let use_out = World::use_inventory_item(&mut mage, BAG_START, &world.templates).unwrap();
    let (bonus, dur) = use_out.potion_buff.expect("elixir should return potion_buff");
    assert!(bonus >= 4);
    assert!(dur >= 120);
}

#[test]
fn stealth_vs_perception_controls_npc_aggro() {
    assert!(!World::can_npc_detect_player(4, 5, 30), "high stealth evades low percept at dist 4");
    assert!(World::can_npc_detect_player(1, 5, 30), "adjacent player is always spotted");
    assert!(
        World::can_npc_detect_player(4, 25, 30),
        "high-perception guard spots sneaking player at dist 4"
    );
    assert!(World::can_npc_detect_player(6, 1, 0), "non-sneaking player is always visible");

    let mut world = test_world();
    let cn = world.spawn_npc("baby_bear", 10, 10).unwrap();
    let idx = world.npc_idx_by_cn(cn).unwrap();
    world.npcs[idx].aggro_dist = 8;
    world.npcs[idx].percept = 5;

    // Sneaking player with high stealth at distance 4 avoids aggro.
    world.tick_npcs_with_stealth(100, &[(101, 14, 10, 40)]);
    assert_eq!(world.npcs[idx].x, 10, "low-percept mob should not spot stealth 40 at dist 4");

    // Same mob with high perception spots the sneaking player, pauses briefly, then moves toward them.
    world.npcs[idx].percept = 35;
    world.tick_npcs_with_stealth(101, &[(101, 14, 10, 40)]);
    assert_eq!(
        world.npcs[idx].target_player_cn,
        Some(101),
        "high-percept mob should spot sneaking player"
    );
    let ready_t = world.npcs[idx].aggro_ready_tick;
    world.tick_npcs_with_stealth(ready_t, &[(101, 14, 10, 40)]);
    let end_t = world.npcs[idx].action_end_tick;
    world.tick_npcs_with_stealth(end_t, &[(101, 14, 10, 40)]);
    assert!(
        world.npcs[idx].x > 10,
        "high-percept mob should chase sneaking player after notice beat"
    );
}

#[test]
fn seyan_promotion_unlocks_hybrid_skills_gear_and_raise_cost() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 5); // Lv.5 Warrior
    ch.is_admin = false;
    World::recalc_char_stats(&mut ch, &rates, 0);

    // Too low level for non-admin
    assert!(World::promote_to_seyan(&mut ch, &rates, 0).is_err());

    // Reach Lv.10 and promote to Seyan'Du
    ch.level = 10;
    ch.exp = 100_000;
    let msg = World::promote_to_seyan(&mut ch, &rates, 0).unwrap();
    assert!(msg.contains("Seyan'Du"));
    assert_eq!(ch.class_id, 3);
    assert!(ch.base_values[V_ATTACK] > 0 && ch.base_values[V_BLESS] > 0);
    assert!(ch.base_values[V_FIREBALL] > 0 && ch.base_values[V_WARCRY] > 0);
    assert!(ch.max_mana >= 10);

    // Can equip both Warrior-only (needs_class=1) and Mage-only (needs_class=2) gear
    let warrior_helm = ItemInstance {
        name: "Knight Helm".into(),
        flags: astonia_proto::IF_WNHEAD,
        needs_class: 1,
        ..ItemInstance::default()
    };
    let mage_hat = ItemInstance {
        name: "Wizard Hat".into(),
        flags: astonia_proto::IF_WNHEAD,
        needs_class: 2,
        ..ItemInstance::default()
    };
    assert!(
        can_equip(
            &warrior_helm,
            astonia_proto::WN_HEAD,
            &ch.inventory,
            &ch.base_values,
            ch.level,
            3
        )
        .is_ok()
    );
    assert!(
        can_equip(&mage_hat, astonia_proto::WN_HEAD, &ch.inventory, &ch.base_values, ch.level, 3)
            .is_ok()
    );
    assert!(
        can_equip(&mage_hat, astonia_proto::WN_HEAD, &ch.inventory, &ch.base_values, ch.level, 1)
            .is_err()
    );

    // Seyan'Du can cast both Fireball and Warcry
    let mut bless = None;
    let (fx, fy) = (ch.x + 2, ch.y);
    let (fb_msgs, fb_anim, _) = world.cast_spell(
        &mut ch,
        100,
        SpellCast::Fireball { x: fx, y: fy, target_cn: None },
        &rates,
        50,
        &mut bless,
    );
    assert_ne!(fb_anim, AC_IDLE, "Seyan'Du should cast Fireball: {fb_msgs:?}");
    let (wc_msgs, wc_anim, _) =
        world.cast_spell(&mut ch, 100, SpellCast::Warcry, &rates, 60, &mut bless);
    assert_ne!(wc_anim, AC_IDLE, "Seyan'Du should cast Warcry: {wc_msgs:?}");

    // Raising a skill uses Seyan'Du 1.5x cost
    let base_v = ch.base_values[V_ATTACK] as i32;
    let before_used = ch.exp_used;
    World::raise_skill(&mut ch, V_ATTACK, &rates, 0).unwrap();
    let spent = ch.exp_used - before_used;
    assert_eq!(spent, skill_raise_cost(V_ATTACK, base_v, true));
}

#[test]
fn mining_veins_stack_silver_and_gold_and_toggle_paired_mine_doors() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 20);
    ch.prof[P_MINER] = 15;
    World::recalc_char_stats(&mut ch, &rates, 0);
    ch.endurance = ch.max_endurance;

    // Two silver veins (driver == 60) + one deep gold vein (`mine_wall90g`)
    for (vx, vy, key, arg) in [
        (20, 20, "mine_wall", vec![3, 0, 1]),
        (21, 20, "mine_wall2", vec![3, 0, 2]),
        (22, 20, "mine_wall90g", vec![27, 16, 21]),
    ] {
        world.items.insert(
            (vx, vy),
            WorldItem {
                item: ItemInstance {
                    template_key: key.into(),
                    sprite: 15070,
                    flags: IF_MOVEBLOCK | IF_SIGHTBLOCK | IF_USE,
                    driver: 60,
                    drdata: arg,
                    ..ItemInstance::default()
                },
                is_door_open: false,
                closed_sprite: 15070,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
    }

    let m1 = world.use_world_item(&mut ch, 20, 20, &rates, 100);
    assert!(matches!(m1, WorldUseOutcome::Messages(m) if m[0].contains("Silver")));
    assert!(!world.is_tile_blocked(20, 20, None), "mined vein should clear movement");

    let silver_count_before: u32 = ch
        .inventory
        .iter()
        .flatten()
        .find(|i| i.driver == 61 && i.drdata.first() == Some(&1))
        .map(|i| u32::from_le_bytes([i.drdata[1], i.drdata[2], i.drdata[3], i.drdata[4]]))
        .unwrap();

    // Mining second silver vein stacks onto the same Silver pile
    let m2 = world.use_world_item(&mut ch, 21, 20, &rates, 110);
    assert!(matches!(m2, WorldUseOutcome::Messages(m) if m[0].contains("Silver")));
    let silver_piles = ch
        .inventory
        .iter()
        .flatten()
        .filter(|i| i.driver == 61 && i.drdata.first() == Some(&1))
        .count();
    assert_eq!(silver_piles, 1, "silver ore should stack into one backpack slot");
    let silver_count_after: u32 = ch
        .inventory
        .iter()
        .flatten()
        .find(|i| i.driver == 61 && i.drdata.first() == Some(&1))
        .map(|i| u32::from_le_bytes([i.drdata[1], i.drdata[2], i.drdata[3], i.drdata[4]]))
        .unwrap();
    assert!(silver_count_after > silver_count_before);

    // Mining deep gold vein (`mine_wall90g`) yields Gold ore (kind == 2)
    let mg = world.use_world_item(&mut ch, 22, 20, &rates, 120);
    assert!(matches!(mg, WorldUseOutcome::Messages(m) if m[0].contains("Gold")));
    assert!(ch.inventory.iter().flatten().any(|i| i.driver == 61 && i.drdata.first() == Some(&2)));

    // Vein regrows after 90s
    world.tick_world_items(100 + 91 * TICKS);
    assert!(world.is_tile_blocked(20, 20, None), "mined vein should regenerate");

    // Paired mine doors (driver == 62, same drdata[0]) toggle together
    for &(dx, dy) in &[(30, 30), (31, 30)] {
        world.items.insert(
            (dx, dy),
            WorldItem {
                item: ItemInstance {
                    template_key: "mine_door10t".into(),
                    sprite: 20124,
                    flags: IF_MOVEBLOCK | IF_SIGHTBLOCK | IF_USE,
                    driver: 62,
                    drdata: vec![0x0a, 1, 3, 1],
                    ..ItemInstance::default()
                },
                is_door_open: false,
                closed_sprite: 20124,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
    }
    assert_eq!(world.use_world_item(&mut ch, 30, 30, &rates, 200), WorldUseOutcome::None);
    assert!(!world.is_tile_blocked(30, 30, None));
    assert!(!world.is_tile_blocked(31, 30, None), "paired mine door should also open");
}

#[test]
fn pentagram_quest_tracks_touches_solves_floor_and_emits_hud_lines() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(2, 15);
    World::recalc_char_stats(&mut ch, &rates, 0);

    // Place 3 pentagrams on floor 2 (`driver == 30`, `drdata = [2]`) so target == 3
    for px in 15..18 {
        world.items.insert(
            (px, 15),
            WorldItem {
                item: ItemInstance {
                    template_key: "pentlvl2c".into(),
                    sprite: 22050,
                    flags: IF_USE,
                    driver: 30,
                    drdata: vec![2],
                    ..ItemInstance::default()
                },
                is_door_open: false,
                closed_sprite: 22050,
                decay_at_tick: None,
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
    }
    assert!(world.has_pentagrams());
    assert_eq!(world.nearest_pent_floor(15, 15), Some(2));

    let exp0 = ch.exp;
    let r1 = world.use_world_item(&mut ch, 15, 15, &rates, 100);
    assert!(matches!(r1, WorldUseOutcome::PentagramUpdated { floor_id: 2, solved: false, .. }));
    assert!(ch.exp > exp0);
    let hud = world.pent_hud_lines(2, ch.id);
    assert!(hud[0].starts_with("#32Pentagram Lv.2: 1/3"), "got {:?}", hud);
    assert!(hud[1].starts_with("#40Your Touches: 1"), "got {:?}", hud);

    // Re-touching an already-lit pentagram does not double-count
    let _ = world.use_world_item(&mut ch, 15, 15, &rates, 105);
    assert_eq!(world.pent_floors.get(&2).unwrap().active_count, 1);

    let _ = world.use_world_item(&mut ch, 16, 15, &rates, 110);
    let r3 = world.use_world_item(&mut ch, 17, 15, &rates, 120);
    assert!(
        matches!(r3, WorldUseOutcome::PentagramUpdated { floor_id: 2, solved: true, .. }),
        "3rd touch should solve the floor"
    );
    let st = world.pent_floors.get(&2).unwrap();
    assert_eq!(st.solved_count, 1);
    assert_eq!(st.active_count, 0, "solved floor should reset active count");
    assert!(
        world.items.get(&(15, 15)).unwrap().respawn_at_tick.is_none(),
        "solved floor should reset pentagram sprites for next round"
    );
}

#[test]
fn dungeon_torch_light_puzzle_and_switch_pad_work() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 10);
    World::recalc_char_stats(&mut ch, &rates, 0);

    // Two puzzle torches (one lit, one unlit) + sealed palace_door (driver == 9)
    world.items.insert(
        (20, 20),
        WorldItem {
            item: ItemInstance {
                template_key: "onoff_torch1".into(),
                sprite: 20044,
                flags: IF_USE,
                driver: 17,
                drdata: vec![1, 100],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 20044,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    world.items.insert(
        (22, 20),
        WorldItem {
            item: ItemInstance {
                template_key: "onoff_torch2".into(),
                sprite: 20055,
                flags: IF_USE,
                driver: 17,
                drdata: vec![0, 100],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 20054,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    world.items.insert(
        (25, 20),
        WorldItem {
            item: ItemInstance {
                template_key: "palace_door".into(),
                sprite: 20038,
                flags: IF_MOVEBLOCK | IF_SIGHTBLOCK | IF_DOOR,
                driver: 9,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 20038,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );

    // Sealed door refuses to open while torch 2 is unlit
    let sealed = world.use_world_item(&mut ch, 25, 20, &rates, 50);
    assert!(matches!(sealed, WorldUseOutcome::Messages(m) if m[0].contains("sealed")));
    assert!(world.is_tile_blocked(25, 20, None));

    // Igniting torch 2 satisfies all torches -> automatically opens palace_door!
    let lit = world.use_world_item(&mut ch, 22, 20, &rates, 60);
    assert!(matches!(lit, WorldUseOutcome::Messages(m) if m[0].contains("grinds open")));
    assert!(!world.is_tile_blocked(25, 20, None));

    // Caligar driver == 6 teleport puzzle pad shifts player to destination tile
    world.items.insert(
        (30, 20),
        WorldItem {
            item: ItemInstance {
                template_key: "caligar_pl2_1".into(),
                name: "Teleport".into(),
                description: "It's a teleport... or is it?".into(),
                sprite: 11127,
                flags: IF_USE | IF_MOVEBLOCK,
                driver: 6,
                drdata: vec![40, 42],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 11127,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let tp = world.use_world_item(&mut ch, 30, 20, &rates, 70);
    assert!(matches!(tp, WorldUseOutcome::Teleport { x: 40, y: 42, .. }));
}

#[test]
fn boss_multi_spell_ai_arena_challenger_and_chip_redemption_work() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 50);
    World::recalc_char_stats(&mut ch, &rates, 0);

    // 1. Arena challenger spawns scaled for Lv.50 with Warcry, Fireball, Freeze, and Gold Chip loot
    let (acn, aname, alvl) = world.spawn_arena_challenger(50, 20, 20).unwrap();
    assert_eq!(alvl, 50);
    assert!(aname.contains("Grand Arena Champion"));
    let aidx = world.npc_idx_by_cn(acn).unwrap();
    assert!(world.npcs[aidx].warcry_skill > 0);
    assert!(world.npcs[aidx].freeze_skill > 0);
    assert!(world.npcs[aidx].fireball_skill >= 25);
    assert_eq!(world.npcs[aidx].loot_templates, vec!["goldchip".to_string()]);

    // 2. Boss AI fires Warcry (tick % 5 == 0), Freeze (tick % 7 == 0), and FireRing (tick % 3 == 0)
    // Pre-engage boss so we test its combat spell rotation directly (past initial notice beat).
    world.npcs[aidx].target_player_cn = Some(101);
    world.npcs[aidx].aggro_ready_tick = 0;
    let (bx, by) = (world.npcs[aidx].x, world.npcs[aidx].y);
    let evs_wc = world.tick_npcs(100, &[(101, bx + 1, by)]);
    assert_eq!(evs_wc.len(), 1);
    assert!(evs_wc[0].inflict_stun, "boss should Warcry stun on tick % 5 == 0");

    world.npcs[aidx].cooldown_until_tick = 0;
    let evs_fr = world.tick_npcs(105, &[(101, bx + 3, by)]);
    assert_eq!(evs_fr.len(), 1);
    assert!(evs_fr[0].inflict_freeze, "boss should Freeze at dist 3 on tick % 7 == 0");

    world.npcs[aidx].cooldown_until_tick = 0;
    let evs_ring = world.tick_npcs(102, &[(101, bx + 1, by)]);
    assert_eq!(evs_ring.len(), 1);
    assert!(evs_ring[0].inflict_burn, "high-fireball boss should FireRing on tick % 3 == 0");

    // 3. Arena/Casino chip redemption (driver == 136) pays out full Gold value
    let before_gold = ch.gold;
    ch.inventory[BAG_START] = Some(ItemInstance {
        template_key: "silverchip10".into(),
        name: "Silver Chip".into(),
        flags: IF_TAKE | IF_USE,
        value: 10_000,
        driver: 136,
        drdata: vec![10, 0, 0, 0],
        id: 0x0100_00ad,
        ..ItemInstance::default()
    });
    let out = World::use_inventory_item(&mut ch, BAG_START, &world.templates).unwrap();
    assert!(out.msg.contains("Redeemed"));
    assert_eq!(ch.gold, before_gold + 10_000);
    assert!(ch.inventory[BAG_START].is_none());
}

#[test]
fn regional_drivers_and_level_gated_spawner_doors_work() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 20);
    ch.is_admin = false;
    World::recalc_char_stats(&mut ch, &rates, 0);

    // 1. Activatable ring (driver == 132) toggles mods between +1 and +12
    ch.inventory[BAG_START] = Some(ItemInstance {
        template_key: "mis_ring7".into(),
        name: "Arcazor's Ring of Skirmish".into(),
        flags: IF_TAKE | IF_USE,
        driver: 132,
        drdata: vec![0, 1, 12, 0, 0, 0x96, 0],
        mods: [(V_ATTACK as i16, 1), (V_PARRY as i16, 1), (0, 0), (0, 0), (0, 0)],
        ..ItemInstance::default()
    });
    let act = World::use_inventory_item(&mut ch, BAG_START, &world.templates).unwrap();
    assert!(act.msg.contains("Activated"));
    assert_eq!(ch.inventory[BAG_START].as_ref().unwrap().mods[0], (V_ATTACK as i16, 12));
    let deact = World::use_inventory_item(&mut ch, BAG_START, &world.templates).unwrap();
    assert!(deact.msg.contains("Deactivated"));
    assert_eq!(ch.inventory[BAG_START].as_ref().unwrap().mods[0], (V_ATTACK as i16, 1));

    // 2. Mission Potion (driver == 133) enforces min_level and grants CEF_POTION buff
    ch.inventory[BAG_START] = Some(ItemInstance {
        template_key: "mis_pot6".into(),
        name: "Geracas' Potion of Offense".into(),
        flags: IF_TAKE | IF_USE,
        min_level: 25,
        driver: 133,
        mods: [(V_ATTACK as i16, 50), (0, 0), (0, 0), (0, 0), (0, 0)],
        ..ItemInstance::default()
    });
    assert!(World::use_inventory_item(&mut ch, BAG_START, &world.templates).is_err());
    ch.level = 25;
    let pot = World::use_inventory_item(&mut ch, BAG_START, &world.templates).unwrap();
    assert!(pot.potion_buff.is_some());

    // 3. Underwater potion (driver == 128) and picked flower (driver == 130)
    ch.hp = 5;
    ch.inventory[BAG_START] = Some(ItemInstance {
        template_key: "lizard_underwater_potion".into(),
        name: "Underwater Potion".into(),
        flags: IF_TAKE | IF_USE,
        driver: 128,
        ..ItemInstance::default()
    });
    let uw = World::use_inventory_item(&mut ch, BAG_START, &world.templates).unwrap();
    assert_eq!(uw.potion_buff, Some((3, 180)));
    assert!(ch.hp > 5);

    ch.inventory[BAG_START] = Some(ItemInstance {
        template_key: "picked_flower_h".into(),
        name: "Horentia".into(),
        flags: IF_TAKE | IF_USE,
        driver: 130,
        ..ItemInstance::default()
    });
    let fl = World::use_inventory_item(&mut ch, BAG_START, &world.templates).unwrap();
    assert!(fl.msg.contains("Horentia"));

    // 4. Level-gated clan spawner door (driver == 10, max_level = 15) blocks Lv.25 non-admin
    world.items.insert(
        (28, 28),
        WorldItem {
            item: ItemInstance {
                template_key: "clan_teleport_in_15".into(),
                name: "Clan Spawner Door".into(),
                flags: IF_USE | IF_MOVEBLOCK,
                max_level: 15,
                driver: 10,
                drdata: vec![0x8c, 0, 0x10, 0, 0x1e, 0],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 20122,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let blocked = world.use_world_item(&mut ch, 28, 28, &rates, 100);
    assert!(matches!(blocked, WorldUseOutcome::Messages(m) if m[0].contains("restricted")));
    ch.level = 12;
    let allowed = world.use_world_item(&mut ch, 28, 28, &rates, 101);
    assert!(matches!(allowed, WorldUseOutcome::Teleport { area: 30, .. }));
}

#[test]
fn endgame_demons_teachers_clan_hall_and_dungeon_drivers_work() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(2, 30);
    World::recalc_char_stats(&mut ch, &rates, 0);

    // 1. Fire Demon (driver 46) & Ice Lord (driver 47) are hostile even without `aggressive=1`
    let fd_tpl = CharTemplate {
        key: "fire_demon".into(),
        name: "Fire Demon".into(),
        driver: 46,
        flags: astonia_proto::CF_ALIVE,
        ..CharTemplate::default()
    };
    let il_tpl = CharTemplate {
        key: "ice_lord".into(),
        name: "Ice Lord".into(),
        driver: 47,
        arg: "scream=1;".into(),
        flags: astonia_proto::CF_ALIVE,
        ..CharTemplate::default()
    };
    let teach_tpl = CharTemplate {
        key: "teach2".into(),
        name: "Teacher".into(),
        driver: 55,
        arg: "nr=2;quest=0;option=400;cost=50;".into(),
        flags: CF_NOATTACK | CF_IMMORTAL,
        ..CharTemplate::default()
    };
    let fd_cn = world.spawn_npc_from_template(&fd_tpl, 12, 12);
    let il_cn = world.spawn_npc_from_template(&il_tpl, 14, 12);
    let tc_cn = world.spawn_npc_from_template(&teach_tpl, 16, 12);
    assert!(world.npc_by_cn(fd_cn).unwrap().is_hostile);
    assert!(world.npc_by_cn(il_cn).unwrap().is_hostile);
    assert_eq!(world.npc_by_cn(tc_cn).unwrap().teacher_prof, Some(P_MINER));

    // 2. Physical Clan Vault (driver 22) & Clan Spawner (driver 20)
    world.items.insert(
        (20, 20),
        WorldItem {
            item: ItemInstance {
                template_key: "clan_vault1".into(),
                name: "Clan Vault".into(),
                flags: IF_USE | IF_MOVEBLOCK,
                driver: 22,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 50130,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    assert_eq!(
        world.use_world_item(&mut ch, 20, 20, &rates, 10),
        WorldUseOutcome::InspectClanVault
    );

    // 3. Ice Palace pedestal spawner (driver 53) grants `ice_amulet1`
    world.templates.items.insert(
        "ice_amulet1".into(),
        ItemTemplate {
            key: "ice_amulet1".into(),
            name: "Ice Amulet".into(),
            sprite: 50508,
            flags: IF_TAKE | IF_QUEST,
            ..ItemTemplate::default()
        },
    );
    world.items.insert(
        (22, 20),
        WorldItem {
            item: ItemInstance {
                template_key: "ice_amulet1_spawn".into(),
                sprite: 50508,
                flags: IF_USE,
                driver: 53,
                drdata: vec![5],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 50508,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let ped = world.use_world_item(&mut ch, 22, 20, &rates, 20);
    assert!(matches!(ped, WorldUseOutcome::Messages(m) if m[0].contains("Ice Amulet")));
    assert!(ch.inventory.iter().flatten().any(|i| i.template_key == "ice_amulet1"));

    // 4. Caligar weight puzzle (driver 144): pressing weight opens sealed door
    world.items.insert(
        (30, 30),
        WorldItem {
            item: ItemInstance {
                template_key: "caligar_dungeon3_weight1".into(),
                name: "Weight".into(),
                flags: IF_USE | IF_MOVEBLOCK,
                driver: 144,
                drdata: vec![2],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 21203,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    world.items.insert(
        (33, 30),
        WorldItem {
            item: ItemInstance {
                template_key: "caligar_dungeon3_door".into(),
                name: "a door".into(),
                flags: IF_USE | IF_MOVEBLOCK | IF_SIGHTBLOCK | IF_DOOR,
                driver: 144,
                drdata: vec![3],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 20664,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let sealed = world.use_world_item(&mut ch, 33, 30, &rates, 30);
    assert!(matches!(sealed, WorldUseOutcome::Messages(m) if m[0].contains("sealed")));
    let pressed = world.use_world_item(&mut ch, 30, 30, &rates, 35);
    assert!(matches!(pressed, WorldUseOutcome::Messages(m) if m[0].contains("grinds open")));
    assert!(!world.is_tile_blocked(33, 30, None));

    // 5. Labyrinth chest (driver 190) & brownberry plant/fruit (driver 193)
    world.items.insert(
        (40, 40),
        WorldItem {
            item: ItemInstance {
                template_key: "lab5_chestbox1".into(),
                name: "Chest".into(),
                flags: IF_USE | IF_MOVEBLOCK,
                driver: 190,
                drdata: vec![3, 1],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 11147,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let g0 = ch.gold;
    let lc = world.use_world_item(&mut ch, 40, 40, &rates, 40);
    assert!(matches!(lc, WorldUseOutcome::Messages(m) if m[0].contains("Labyrinth chest")));
    assert!(ch.gold > g0);

    world.items.insert(
        (42, 40),
        WorldItem {
            item: ItemInstance {
                template_key: "lab3_brownberry_plant1".into(),
                name: "Brownberryplant".into(),
                flags: IF_USE | IF_MOVEBLOCK,
                driver: 193,
                drdata: vec![3, 2, 2],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 11093,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let pick = world.use_world_item(&mut ch, 42, 40, &rates, 45);
    assert!(matches!(pick, WorldUseOutcome::Messages(m) if m[0].contains("Brownberry")));
    let bslot = ch
        .inventory
        .iter()
        .position(|o| o.as_ref().map(|i| i.template_key == "lab3_brownberry").unwrap_or(false))
        .unwrap();
    let eat = World::use_inventory_item(&mut ch, bslot, &world.templates).unwrap();
    assert_eq!(eat.potion_buff, Some((3, 90)));
}

#[test]
fn torches_orb_spawners_spike_traps_and_endgame_objects_work() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(2, 30);
    ch.is_admin = false;
    World::recalc_char_stats(&mut ch, &rates, 0);

    // 1. Torch (driver == 12) toggles lit/unlit sprite and V_LIGHT
    ch.inventory[BAG_START] = Some(ItemInstance {
        template_key: "torch".into(),
        name: "Torch".into(),
        sprite: 50023,
        flags: IF_TAKE | IF_USE,
        mods: [(astonia_proto::V_LIGHT as i16, 1), (0, 0), (0, 0), (0, 0), (0, 0)],
        driver: 12,
        drdata: vec![0, 0, 0x78, 0x78],
        ..ItemInstance::default()
    });
    let lit = World::use_inventory_item(&mut ch, BAG_START, &world.templates).unwrap();
    assert!(lit.msg.contains("light"));
    assert_eq!(ch.inventory[BAG_START].as_ref().unwrap().sprite, 50022);
    assert_eq!(ch.inventory[BAG_START].as_ref().unwrap().mods[0].1, 200);
    let ext = World::use_inventory_item(&mut ch, BAG_START, &world.templates).unwrap();
    assert!(ext.msg.contains("extinguish"));
    assert_eq!(ch.inventory[BAG_START].as_ref().unwrap().sprite, 50023);
    assert_eq!(ch.inventory[BAG_START].as_ref().unwrap().mods[0].1, 1);
    // Legacy save self-heal: a torch previously stuck on 50024 (apple) heals back to 50022/50023.
    ch.inventory[BAG_START].as_mut().unwrap().sprite = 50024;
    let _ = World::use_inventory_item(&mut ch, BAG_START, &world.templates).unwrap();
    assert_eq!(ch.inventory[BAG_START].as_ref().unwrap().sprite, 50022);

    // 2. Orb Spawner (driver == 84) respects min_level and grants an orb
    world.items.insert(
        (20, 20),
        WorldItem {
            item: ItemInstance {
                template_key: "orb_creator40".into(),
                name: "Orb Spawner".into(),
                sprite: 51085,
                flags: IF_USE | IF_MOVEBLOCK,
                min_level: 40,
                driver: 84,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 51085,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let too_low = world.use_world_item(&mut ch, 20, 20, &rates, 100);
    assert!(matches!(too_low, WorldUseOutcome::Messages(m) if m[0].contains("requires level 40")));
    ch.level = 45;
    let orb_out = world.use_world_item(&mut ch, 20, 20, &rates, 110);
    assert!(matches!(orb_out, WorldUseOutcome::Messages(m) if m[0].contains("materializes")));
    assert!(ch.inventory.iter().flatten().any(|i| i.driver == 83));

    // 3. Floor Spike Trap (driver == 121) deals StepActionOutcome::Damage
    world.items.insert(
        (25, 25),
        WorldItem {
            item: ItemInstance {
                template_key: "spiketrap3".into(),
                sprite: 20743,
                flags: IF_STEPACTION,
                driver: 121,
                drdata: vec![1, 0, 0x40],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 20743,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let trap = world.trigger_step_action(25, 25, 200);
    assert!(matches!(trap, Some(StepActionOutcome::Damage { dmg, .. }) if dmg == 32));

    // 4. Labyrinth Altar (driver == 196) restores vitals & Platinum Mine (driver == 105) awards Gold
    ch.hp = 5;
    ch.mana = 2;
    world.items.insert(
        (30, 30),
        WorldItem {
            item: ItemInstance {
                template_key: "lab_altar".into(),
                name: "Altar".into(),
                flags: IF_USE | IF_MOVEBLOCK,
                driver: 196,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 11008,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let _ = world.use_world_item(&mut ch, 30, 30, &rates, 300);
    assert_eq!(ch.hp, ch.max_hp);
    assert_eq!(ch.mana, ch.max_mana);

    world.items.insert(
        (32, 30),
        WorldItem {
            item: ItemInstance {
                template_key: "plat_mine".into(),
                name: "Platinum Mine".into(),
                flags: IF_USE | IF_MOVEBLOCK,
                driver: 105,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 15137,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let g0 = ch.gold;
    let pm = world.use_world_item(&mut ch, 32, 30, &rates, 310);
    assert!(matches!(pm, WorldUseOutcome::Messages(m) if m[0].contains("platinum")));
    assert!(ch.gold > g0);
}

#[test]
fn kill_npc_preserves_active_buffs_and_bosses_drop_bonus_loot() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(2, 30);
    // Apply +12 Bless/Elixir/Clan bonus before combat kill
    World::recalc_char_stats(&mut ch, &rates, 12);
    let buffed_str = ch.eff_values[V_STR];

    // Add a boss loot template to catalog so boss drop spawns on the ground
    for k in [
        "goldchip",
        "gold1000",
        "fireball_orb5",
        "flash_orb5",
        "immunity_orb5",
        "mis_pot6",
        "mis_pot9",
        "mis_ring7",
    ] {
        world.templates.items.insert(
            k.into(),
            ItemTemplate {
                key: k.into(),
                name: k.into(),
                flags: IF_TAKE | IF_USE,
                ..ItemTemplate::default()
            },
        );
    }

    let boss_tpl = CharTemplate {
        key: "pent_boss12".into(),
        name: "Demon Lord".into(),
        driver: 64,
        flags: astonia_proto::CF_ALIVE,
        ..CharTemplate::default()
    };
    let bcn = world.spawn_npc_from_template(&boss_tpl, 18, 18);
    let bidx = world.npc_idx_by_cn(bcn).unwrap();
    world.npcs[bidx].level = 55;
    assert!(World::is_boss_npc("Demon Lord", "pent_boss12", 55));

    let items_before = world.items.len();
    let (msgs, _, _) = world.kill_npc(bidx, &mut ch, &rates, 100);
    assert!(msgs.iter().any(|m| m.contains("BOSS DEFEATED")));
    assert_eq!(
        ch.eff_values[V_STR], buffed_str,
        "killing an NPC must not wipe active Bless/Elixir/Clan buffs"
    );
    assert!(world.items.len() > items_before, "boss kill must drop guaranteed loot");
}

#[test]
fn wave10_pruning_npcs_potions_shrines_combiners_and_dungeons() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(2, 30);
    ch.hp = 10;
    ch.mana = 10;
    ch.max_hp = 60;
    ch.max_mana = 60;

    let wi = |item: ItemInstance| WorldItem {
        closed_sprite: item.sprite,
        item,
        is_door_open: false,
        decay_at_tick: None,
        chest_nr: None,
        auto_close_at_tick: None,
        respawn_at_tick: None,
    };

    // 1. Gatekeeper (driver 40) is NOT a healer; Military Advisor (driver 43) IS military;
    //    Trader (driver 72) is a merchant stocked with default supplies.
    assert!(!is_healer_npc("Gatekeeper", 40));
    assert!(is_healer_npc("Town Healer", 0));
    assert!(is_military_npc("Advisor", 43));

    for k in ["healing_potion1", "empty_potion1", "empty_potion3"] {
        world.templates.items.insert(
            k.into(),
            ItemTemplate {
                key: k.into(),
                name: k.into(),
                flags: IF_TAKE | IF_USE,
                driver: if k.starts_with("empty_") { 32 } else { 1 },
                ..ItemTemplate::default()
            },
        );
    }
    let trader_tpl = CharTemplate {
        key: "trader".into(),
        name: "Trader".into(),
        driver: 72,
        flags: astonia_proto::CF_NOATTACK | astonia_proto::CF_IMMORTAL | astonia_proto::CF_ALIVE,
        ..CharTemplate::default()
    };
    let tcn = world.spawn_npc_from_template(&trader_tpl, 12, 12);
    let trader = world.npc_by_cn(tcn).unwrap();
    assert!(trader.is_merchant);
    assert!(!trader.wares.is_empty(), "driver 72 Trader should carry baseline stock");

    // 2. Alchemy Flask / Buff Potion (driver 32) applies buff and returns empty flask.
    let mut ambrosia = ItemInstance::from_template(&ItemTemplate {
        key: "api22_potion".into(),
        name: "Ambrosia API22".into(),
        flags: IF_TAKE | IF_USE,
        driver: 32,
        drdata: vec![3],
        ..ItemTemplate::default()
    });
    ambrosia.mods[0] = (V_ATTACK as i16, 22);
    ch.inventory[0] = Some(ambrosia);
    let pot_res = World::use_inventory_item(&mut ch, 0, &world.templates).expect("drink api22");
    assert_eq!(pot_res.potion_buff, Some((11, 180)));
    assert_eq!(ch.inventory[0].as_ref().map(|i| i.template_key.as_str()), Some("empty_potion3"));
    let empty_err = World::use_inventory_item(&mut ch, 0, &world.templates)
        .expect_err("empty flask needs herb");
    assert!(empty_err.contains("/brew"));

    // 3. Caligar Golem Key Parts (driver 146) combine all 3 into `key11_13`.
    world.templates.items.insert(
        "key11_13".into(),
        ItemTemplate {
            key: "key11_13".into(),
            name: "Knoger Key 1".into(),
            id: 0x1300_0089,
            flags: IF_TAKE,
            ..ItemTemplate::default()
        },
    );
    for (slot, key) in [(1, "Golem_key_part1"), (2, "Golem_key_part2"), (3, "Golem_key_part3")] {
        ch.inventory[slot] = Some(ItemInstance::from_template(&ItemTemplate {
            key: key.into(),
            name: "Key part".into(),
            flags: IF_TAKE | IF_USE,
            driver: 146,
            ..ItemTemplate::default()
        }));
    }
    let key_res = World::use_inventory_item(&mut ch, 1, &world.templates).expect("combine golem");
    assert!(key_res.msg.contains("Knoger Key 1"));
    assert_eq!(ch.inventory[1].as_ref().map(|i| i.id), Some(0x1300_0089));
    assert!(ch.inventory[2].is_none() && ch.inventory[3].is_none());

    // 4. Shrine of Spell Change (driver 97) resets Flash & Fireball and refunds EXP.
    ch.base_values[V_FLASH] = 5;
    ch.base_values[V_FIREBALL] = 4;
    ch.exp_used = 50_000;
    world.items.insert(
        (16, 16),
        wi(ItemInstance::from_template(&ItemTemplate {
            key: "lfreduct".into(),
            name: "Shrine of Spell Change".into(),
            flags: IF_USE,
            driver: 97,
            ..ItemTemplate::default()
        })),
    );
    match world.use_world_item(&mut ch, 16, 16, &rates, 200) {
        WorldUseOutcome::ShrineUsed(m) => assert!(m.contains("refunds")),
        other => panic!("expected ShrineUsed from driver 97, got {other:?}"),
    }
    assert_eq!(ch.base_values[V_FLASH], 1);
    assert_eq!(ch.base_values[V_FIREBALL], 1);
    assert!(ch.exp_used < 50_000);

    // 5. Warped World Return Shape (driver 112) teleports (NOT a shrine!) & Half Sphere (driver 115) gives key.
    world.templates.items.insert(
        "warped_teleport_key2".into(),
        ItemTemplate {
            key: "warped_teleport_key2".into(),
            name: "Half Sphere".into(),
            flags: IF_TAKE | IF_USE,
            ..ItemTemplate::default()
        },
    );
    world.items.insert(
        (17, 16),
        wi(ItemInstance::from_template(&ItemTemplate {
            key: "warped_return1".into(),
            name: "Shape".into(),
            flags: IF_USE | IF_MOVEBLOCK,
            driver: 112,
            ..ItemTemplate::default()
        })),
    );
    assert!(matches!(
        world.use_world_item(&mut ch, 17, 16, &rates, 210),
        WorldUseOutcome::Teleport { .. }
    ));
    world.items.insert(
        (18, 16),
        wi(ItemInstance::from_template(&ItemTemplate {
            key: "warped_teleport_keyspawn2".into(),
            name: "Half Sphere".into(),
            flags: IF_USE | IF_MOVEBLOCK,
            driver: 115,
            drdata: vec![2],
            ..ItemTemplate::default()
        })),
    );
    let _ = world.use_world_item(&mut ch, 18, 16, &rates, 220);
    assert!(ch.inventory.iter().flatten().any(|i| i.template_key == "warped_teleport_key2"));

    // 6. Bone Bridge Holder (driver 91) opens sealed Bone Wall (driver 92).
    world.items.insert(
        (20, 16),
        wi(ItemInstance::from_template(&ItemTemplate {
            key: "holder1".into(),
            flags: IF_USE | IF_MOVEBLOCK,
            driver: 91,
            ..ItemTemplate::default()
        })),
    );
    world.items.insert(
        (22, 16),
        wi(ItemInstance::from_template(&ItemTemplate {
            key: "bone_wall".into(),
            flags: IF_USE | IF_MOVEBLOCK | IF_SIGHTBLOCK,
            driver: 92,
            ..ItemTemplate::default()
        })),
    );
    let _ = world.use_world_item(&mut ch, 20, 16, &rates, 230);
    assert!(world.items.get(&(22, 16)).unwrap().is_door_open);
}

#[test]
fn wave11_islena_boss_shrike_mine_combiners_campfires_and_traps() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 30);
    ch.hp = 10;
    ch.max_hp = 80;

    let wi = |item: ItemInstance| WorldItem {
        closed_sprite: item.sprite,
        item,
        is_door_open: false,
        decay_at_tick: None,
        chest_nr: None,
        auto_close_at_tick: None,
        respawn_at_tick: None,
    };

    // 1. Islena (driver 57) spawns hostile and qualifies as a Boss; Exkordon Guild Master (driver 67) stays friendly.
    let islena_tpl = CharTemplate {
        key: "islena".into(),
        name: "Islena".into(),
        driver: 57,
        flags: astonia_proto::CF_ALIVE | astonia_proto::CF_FEMALE,
        ..CharTemplate::default()
    };
    let icn = world.spawn_npc_from_template(&islena_tpl, 14, 14);
    assert!(world.npc_by_cn(icn).unwrap().is_hostile);
    assert!(World::is_boss_npc("Islena", "islena", 30));

    let gm_tpl = CharTemplate {
        key: "thiefmaster".into(),
        name: "Guild Master".into(),
        driver: 67,
        flags: astonia_proto::CF_ALIVE,
        ..CharTemplate::default()
    };
    let gmcn = world.spawn_npc_from_template(&gm_tpl, 15, 14);
    assert!(!world.npc_by_cn(gmcn).unwrap().is_hostile);

    // 2. Shrike Landmarks (driver 119) drop shrike_amulet1..3 and driver 118 merges them into Shrike's Amulet.
    for (k, bit) in [("shrike_amulet1", 1u8), ("shrike_amulet2", 2u8), ("shrike_amulet3", 4u8)] {
        world.templates.items.insert(
            k.into(),
            ItemTemplate {
                key: k.into(),
                name: k.into(),
                flags: IF_TAKE | IF_USE,
                driver: 118,
                drdata: vec![bit],
                ..ItemTemplate::default()
            },
        );
    }
    for (x, kind) in [(10, 6u8), (11, 1u8), (12, 2u8)] {
        world.items.insert(
            (x, 10),
            wi(ItemInstance::from_template(&ItemTemplate {
                key: format!("shrike_{kind}"),
                flags: IF_USE | IF_MOVEBLOCK,
                driver: 119,
                drdata: vec![kind],
                ..ItemTemplate::default()
            })),
        );
        let _ = world.use_world_item(&mut ch, x, 10, &rates, 100);
    }
    let first_slot = ch
        .inventory
        .iter()
        .position(|o| o.as_ref().is_some_and(|i| i.driver == 118))
        .expect("recovered shrike pieces");
    let shrike_res =
        World::use_inventory_item(&mut ch, first_slot, &world.templates).expect("merge shrike");
    assert!(shrike_res.msg.contains("Shrike's Amulet"));
    assert_eq!(ch.inventory[first_slot].as_ref().map(|i| i.name.as_str()), Some("Shrike's Amulet"));

    // 3. Mine Gateway Key 4-part combiner (driver 126).
    for (idx, bit) in [(10, 1u8), (11, 2), (12, 4), (13, 8)] {
        ch.inventory[idx] = Some(ItemInstance::from_template(&ItemTemplate {
            key: format!("mine_gateway_key_part{bit}"),
            name: "Mine gateway key part".into(),
            flags: IF_TAKE | IF_USE,
            driver: 126,
            drdata: vec![bit],
            ..ItemTemplate::default()
        }));
    }
    let mg_res = World::use_inventory_item(&mut ch, 10, &world.templates).expect("merge mine key");
    assert!(mg_res.msg.contains("Mine Gateway Key"));
    assert_eq!(ch.inventory[10].as_ref().map(|i| i.id), Some(0x0100_0052));
    assert!(ch.inventory[11].is_none() && ch.inventory[12].is_none() && ch.inventory[13].is_none());

    // 4. Camp Fire (driver 54) restores vitals; Labyrinth Demon Trap (driver 195) warns & damages;
    //    Caligar Gargoyle Flame Head (driver 145) fires along cardinal lines.
    world.items.insert(
        (20, 20),
        wi(ItemInstance::from_template(&ItemTemplate {
            key: "warmfire".into(),
            name: "Camp Fire".into(),
            flags: IF_USE | IF_MOVEBLOCK,
            driver: 54,
            ..ItemTemplate::default()
        })),
    );
    let _ = world.use_world_item(&mut ch, 20, 20, &rates, 150);
    assert_eq!(ch.hp, ch.max_hp);

    world.items.insert(
        (21, 20),
        wi(ItemInstance::from_template(&ItemTemplate {
            key: "lab2_deamon_trap_kill".into(),
            flags: astonia_proto::IF_STEPACTION,
            driver: 195,
            drdata: vec![2],
            ..ItemTemplate::default()
        })),
    );
    assert!(matches!(
        world.trigger_step_action(21, 20, 160),
        Some(StepActionOutcome::Damage { dmg: 35, .. })
    ));

    world.items.insert(
        (25, 20),
        wi(ItemInstance::from_template(&ItemTemplate {
            key: "flame_throw1_step".into(),
            flags: IF_MOVEBLOCK,
            driver: 145,
            ..ItemTemplate::default()
        })),
    );
    let hits = world.tick_balltraps(170, &[(1, 28, 20)]);
    assert_eq!(hits, vec![(1, 28)]);
}

#[test]
fn wave12_professions_day_night_magic_loot_and_bag_sort() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 30);

    // 1. P_THIEF boosts V_STEALTH and lockpicks matching low-tier locked doors.
    World::recalc_char_stats(&mut ch, &rates, 0);
    let base_stealth = ch.eff_values[V_STEALTH];
    ch.prof[P_THIEF] = 10;
    World::recalc_char_stats(&mut ch, &rates, 0);
    assert_eq!(ch.eff_values[V_STEALTH], base_stealth + 20);

    world.items.insert(
        (15, 15),
        WorldItem {
            item: ItemInstance::from_template(&ItemTemplate {
                key: "locked_door".into(),
                flags: IF_DOOR | IF_USE | IF_MOVEBLOCK | IF_SIGHTBLOCK,
                driver: 2,
                drdata: vec![0, 12, 0, 0, 0], // key_id = 12 <= P_THIEF(10) * 2
                ..ItemTemplate::default()
            }),
            is_door_open: false,
            closed_sprite: 100,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let pick_out = world.use_world_item(&mut ch, 15, 15, &rates, 50);
    assert!(matches!(pick_out, WorldUseOutcome::Messages(ref m) if m[0].contains("pick")));
    assert!(world.items.get(&(15, 15)).unwrap().is_door_open);

    // 2. P_LIGHT (daytime), P_DARK (nighttime), P_CLAN (in clan), and outdoor night dimming.
    ch.clan_id = 1;
    ch.prof[P_LIGHT] = 12; // +4 daytime
    ch.prof[P_DARK] = 15; // +5 nighttime
    ch.prof[P_CLAN] = 10; // +2 in clan
    assert_eq!(World::passive_prof_attr_bonus(&ch, true), 6);
    assert_eq!(World::passive_prof_attr_bonus(&ch, false), 7);
    assert_eq!(World::outdoor_night_dim(12 * 300), 0); // noon
    assert_eq!(World::outdoor_night_dim(7 * 300), 1); // dawn
    assert_eq!(World::outdoor_night_dim(22 * 300), 3); // night

    // 3. P_MINER smithing boost raises orb cap above +20.
    let mut sword = ItemInstance {
        name: "Fine Sword".into(),
        flags: IF_WEAR | IF_WNRHAND,
        mods: [(V_ATTACK as i16, 20), (0, 0), (0, 0), (0, 0), (0, 0)],
        ..ItemInstance::default()
    };
    let orb = ItemInstance {
        name: "Orb of Attack".into(),
        driver: 83,
        drdata: vec![V_ATTACK as u8, 5],
        ..ItemInstance::default()
    };
    assert!(World::enhance_item_with_orb_prof(&mut sword, &orb, 0).is_err());
    assert!(World::enhance_item_with_orb_prof(&mut sword, &orb, 20).is_ok());
    assert_eq!(sword.mods[0].1, 25);

    // 4. Enchanted boss loot roll adds magic mods & Mythic/Runed prefix.
    let mut drop_gear = ItemInstance {
        name: "Steel Armor".into(),
        flags: IF_WEAR | IF_TAKE,
        mods: [(V_ARMOR as i16, 200), (0, 0), (0, 0), (0, 0), (0, 0)],
        ..ItemInstance::default()
    };
    world.roll_magic_enchantment(&mut drop_gear, 50, true);
    assert!(drop_gear.name.starts_with("Mythic "));
    assert!(drop_gear.mods[1].1 > 0);

    // 5. Backpack sort keeps F1-F4 intact and sorts slots 34..70 by category & name.
    ch.inventory[BAG_START] =
        Some(ItemInstance { name: "F1 Quickslot".into(), ..ItemInstance::default() });
    ch.inventory[BAG_START + 6] =
        Some(ItemInstance { name: "Iron Sword".into(), flags: IF_WEAR, ..ItemInstance::default() });
    ch.inventory[BAG_START + 9] =
        Some(ItemInstance { name: "Healing Potion".into(), driver: 1, ..ItemInstance::default() });
    let sorted = World::sort_backpack(&mut ch, false);
    assert_eq!(sorted, 2);
    assert_eq!(ch.inventory[BAG_START].as_ref().map(|i| i.name.as_str()), Some("F1 Quickslot"));
    assert_eq!(
        ch.inventory[BAG_START + 4].as_ref().map(|i| i.name.as_str()),
        Some("Healing Potion")
    );
    assert_eq!(ch.inventory[BAG_START + 5].as_ref().map(|i| i.name.as_str()), Some("Iron Sword"));
}

#[test]
fn wave13_stealth_ambush_and_auto_loot_work() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 20);
    ch.x = 20;
    ch.y = 20;
    ch.speed_mode = 2; // Stealth
    ch.prof[P_ASSASSIN] = 15;
    World::recalc_char_stats(&mut ch, &rates, 0);

    let mob_tpl = CharTemplate {
        key: "goblin".into(),
        name: "Goblin".into(),
        flags: astonia_proto::CF_ALIVE,
        ..CharTemplate::default()
    };
    let mcn = world.spawn_npc_from_template(&mob_tpl, 21, 20);
    let midx = world.npc_idx_by_cn(mcn).unwrap();
    world.npcs[midx].is_hostile = true;
    world.npcs[midx].hp = 500;
    world.npcs[midx].max_hp = 500;

    let mut rage = 0;
    let (msgs, _, _) = world.player_melee_attack(&mut ch, 1, mcn, &mut rage, &rates, 100);
    assert!(
        msgs.iter().any(|m| m.contains("AMBUSH!")),
        "attacking unaware foe from Stealth must trigger AMBUSH! got: {msgs:?}"
    );
    assert_eq!(ch.speed_mode, 0, "ambush must break Stealth back to Normal");

    // Auto-loot picks up decayed mob drops (and silver coins) while ignoring permanent zone fixtures.
    world.items.insert(
        (21, 20),
        WorldItem {
            item: ItemInstance {
                name: "Runed Dagger".into(),
                flags: IF_TAKE | IF_WEAR,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 1,
            decay_at_tick: Some(5000),
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    world.items.insert(
        (20, 21),
        WorldItem {
            item: ItemInstance {
                name: "Permanent Sign".into(),
                flags: IF_TAKE,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 2,
            decay_at_tick: None, // permanent fixture -> never auto-looted
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let loot_msgs = world.auto_loot_nearby(&mut ch, 3);
    assert!(loot_msgs.iter().any(|m| m.contains("Runed Dagger")));
    assert!(ch.inventory.iter().flatten().any(|i| i.name == "Runed Dagger"));
    assert!(world.items.contains_key(&(20, 21)), "permanent fixture must not be auto-looted");
}

#[test]
fn wave14_sell_junk_protects_quickslots_potions_and_magic_gear() {
    let mut ch = make_test_char(1, 20);
    ch.gold = 0;
    // F1 quickslot — must be protected even if common
    ch.inventory[BAG_START] = Some(ItemInstance {
        name: "Rusty Dagger".into(),
        value: 50,
        flags: IF_TAKE | IF_WEAR,
        ..ItemInstance::default()
    });
    // Slot 34: common iron dagger -> SHOULD be sold
    ch.inventory[BAG_START + 4] = Some(ItemInstance {
        name: "Iron Dagger".into(),
        value: 100,
        flags: IF_TAKE | IF_WEAR,
        ..ItemInstance::default()
    });
    // Slot 35: Mythic sword -> MUST be protected
    ch.inventory[BAG_START + 5] = Some(ItemInstance {
        name: "Mythic Steel Sword".into(),
        value: 500,
        flags: IF_TAKE | IF_WEAR,
        ..ItemInstance::default()
    });
    // Slot 36: Healing Potion (driver 1) -> MUST be protected
    ch.inventory[BAG_START + 6] = Some(ItemInstance {
        name: "Healing Potion".into(),
        value: 80,
        driver: 1,
        flags: IF_TAKE | IF_USE,
        ..ItemInstance::default()
    });

    let (sold, gold) = World::sell_junk_items(&mut ch);
    assert_eq!(sold, 1);
    assert!(gold >= 40);
    assert!(ch.inventory[BAG_START].is_some(), "F1 quickslot must be preserved");
    assert!(ch.inventory[BAG_START + 4].is_none(), "common junk item should be sold");
    assert!(ch.inventory[BAG_START + 5].is_some(), "Mythic item must be preserved");
    assert!(ch.inventory[BAG_START + 6].is_some(), "Potion must be preserved");
}

#[test]
fn p0_no_ghost_james_in_populated_zone_and_driver_classifications_fixed() {
    let mut map = WorldMap::empty(32, 32);
    map.char_spawns.push(crate::map::MapCharSpawn { template: "thief_guard".into(), x: 10, y: 10 });
    let mut tpl = TemplateCatalog::default();
    tpl.chars.insert(
        "thief_guard".into(),
        CharTemplate {
            key: "thief_guard".into(),
            name: "Thief Guard".into(),
            flags: astonia_proto::CF_ALIVE,
            driver: 7,
            arg: "helpid=3;".into(),
            ..CharTemplate::default()
        },
    );
    let world = World::from_map_and_templates(map, tpl);
    assert!(
        !world.npcs.iter().any(|n| n.name.eq_ignore_ascii_case("James")),
        "populated non-Cameron zones must not spawn a ghost James"
    );
    assert!(world.npcs[0].is_hostile, "driver 7 non-immortal mobs must be hostile");
    assert!(!is_banker_npc("Clanmaster", 27), "driver 27 Clanmaster must not be a banker");
    assert!(!npc_ai::is_guard_npc("Arena Fighter", 49));
}

#[test]
fn p0_parry_stances_door_chase_spells_depot_and_apple() {
    let mut tpl = TemplateCatalog::default();
    let mut boss = CharTemplate {
        key: "immune_boss".into(),
        name: "Ancient Boss".into(),
        flags: astonia_proto::CF_ALIVE,
        driver: 7,
        arg: "aggressive=1;chardist=10;".into(),
        ..CharTemplate::default()
    };
    boss.base_values[V_HP] = 200;
    boss.base_values[V_IMMUNITY] = 80;
    tpl.chars.insert("immune_boss".into(), boss);
    let mut world = World::from_map_and_templates(WorldMap::empty(32, 32), tpl);

    // 1. Parry + fight_mode stances govern incoming melee hit rate.
    let mut ch = make_test_char(1, 20);
    ch.eff_values[V_PARRY] = 40;
    ch.hp = 5000;
    ch.max_hp = 5000;
    let ev = NpcAttackEvent {
        player_cn: 1,
        npc_cn: 2001,
        npc_name: "Goblin".into(),
        dmg: 10,
        attack_skill: 25,
        is_melee: true,
        inflict_poison: false,
        inflict_burn: false,
        inflict_freeze: false,
        inflict_stun: false,
    };
    ch.fight_mode = 2; // Defensive
    let mut def_parries = 0;
    for _ in 0..80 {
        if world.resolve_npc_attack(&mut ch, &ev).is_none() {
            def_parries += 1;
        }
    }
    ch.fight_mode = 1; // Aggressive
    let mut agg_parries = 0;
    for _ in 0..80 {
        if world.resolve_npc_attack(&mut ch, &ev).is_none() {
            agg_parries += 1;
        }
    }
    assert!(
        def_parries > agg_parries,
        "defensive stance ({def_parries} parries) must outperform aggressive ({agg_parries})"
    );

    // 2. Hostile chase respects closed IF_MOVEBLOCK doors and slides around 1-tile corners.
    let mob_cn = world.spawn_npc("immune_boss", 10, 10).unwrap();
    let mob_idx = world.npc_idx_by_cn(mob_cn).unwrap();
    world.npcs[mob_idx].target_player_cn = Some(1);
    world.npcs[mob_idx].aggro_ready_tick = 0;
    world.items.insert(
        (11, 10),
        WorldItem {
            item: ItemInstance {
                name: "Closed Door".into(),
                flags: IF_DOOR | IF_MOVEBLOCK,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 1,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    world.tick_npcs_with_stealth(100, &[(1, 13, 10, 0)]);
    assert_ne!(
        world.npcs[mob_idx].walk_dest,
        Some((11, 10)),
        "hostile mob must not step through a closed door"
    );

    // 3. Spell fixes: Ball single-hit (travels via MovingBall, no instant AoE double-hit),
    // Pulse costs 4 MP & never nets mana, Freeze/Warcry resisted by high-immunity bosses,
    // and MF_PEACE blocks offensive spells.
    let mut mage = make_test_char(2, 10);
    mage.x = 10;
    mage.y = 12;
    mage.eff_values[V_FLASH] = 10;
    mage.eff_values[V_PULSE] = 10;
    mage.eff_values[V_FREEZE] = 10;
    mage.mana = 20;
    mage.max_mana = 20;
    let rates = WorldRates::default();
    let mut bless = None;

    let hp_before = world.npcs[mob_idx].hp;
    let (bmsgs, _, _) = world.cast_spell(
        &mut mage,
        1,
        SpellCast::Ball { x: 10, y: 10, target_cn: None },
        &rates,
        200,
        &mut bless,
    );
    assert!(bmsgs.iter().any(|m| m.contains("Lightning Ball")));
    assert_eq!(
        world.npcs[mob_idx].hp, hp_before,
        "Ball must travel via MovingBall rather than double-hitting instantly on tick 0"
    );

    let mp_before_pulse = mage.mana;
    let _ = world.cast_spell(&mut mage, 1, SpellCast::Pulse, &rates, 210, &mut bless);
    assert!(
        mage.mana < mp_before_pulse,
        "Pulse (4 MP cost, capped refund) must never be mana-positive"
    );

    let (fmsgs, _, _) = world.cast_spell(&mut mage, 1, SpellCast::Freeze, &rates, 220, &mut bless);
    assert!(
        fmsgs.iter().any(|m| m.contains("resisted")),
        "high-immunity boss must resist Lv.10 Freeze: {fmsgs:?}"
    );
    assert!(world.npcs[mob_idx].frozen_until_tick <= 220);

    let tile_idx = mage.y as usize * world.map.width + mage.x as usize;
    world.map.tiles[tile_idx].flags |= astonia_proto::MF_PEACE;
    let (pmsgs, panim, _) =
        world.cast_spell(&mut mage, 1, SpellCast::Flash, &rates, 230, &mut bless);
    assert_eq!(panim, AC_IDLE);
    assert!(pmsgs.iter().any(|m| m.contains("peaceful")));

    // 4. Depot fast-deposit + edible village_apple.
    ch.hp = 10;
    ch.max_hp = 30;
    ch.endurance = 2;
    ch.max_endurance = 12;
    ch.inventory[BAG_START] = Some(ItemInstance {
        template_key: "village_apple".into(),
        name: "Apple".into(),
        flags: IF_TAKE | IF_USE,
        ..ItemInstance::default()
    });
    let apple_out = World::use_inventory_item(&mut ch, BAG_START, &world.templates).unwrap();
    assert!(apple_out.msg.contains("eat the Apple"));
    assert_eq!(ch.hp, 20);
    assert_eq!(ch.endurance, 12);
    assert!(ch.inventory[BAG_START].is_none());

    ch.inventory[BAG_START] = Some(ItemInstance {
        name: "Steel Shield".into(),
        flags: IF_TAKE | IF_WEAR,
        ..ItemInstance::default()
    });
    let dep_msg = World::depot_fast_deposit(&mut ch, BAG_START).unwrap();
    assert!(dep_msg.contains("Stored Steel Shield"));
    assert!(ch.inventory[BAG_START].is_none());
    assert_eq!(ch.depot[0].as_ref().unwrap().name, "Steel Shield");
}

#[test]
fn corpses_spawn_on_death_doors_sync_and_autoclose_and_lightning_arcs() {
    let mut tpl = TemplateCatalog::default();
    let mut skel = CharTemplate {
        key: "test_skel".into(),
        name: "Skeleton".into(),
        sprite: 8,
        flags: astonia_proto::CF_ALIVE,
        driver: 7,
        arg: "aggressive=1;chardist=8;".into(),
        ..CharTemplate::default()
    };
    skel.base_values[V_HP] = 10;
    tpl.chars.insert("test_skel".into(), skel);
    let mut world = World::from_map_and_templates(WorldMap::empty(32, 32), tpl);
    let rates = WorldRates::default();

    // 1. Slaying an enemy spawns a walkable `dead_body` corpse with action-50 corpse sprite.
    let scn = world.spawn_npc("test_skel", 14, 10).unwrap();
    let sidx = world.npc_idx_by_cn(scn).unwrap();
    let mut mage = make_test_char(2, 10);
    mage.x = 12;
    mage.y = 10;
    mage.eff_values[V_FLASH] = 20;
    mage.mana = 30;
    mage.max_mana = 30;

    // Cast Flash on an enemy within 3 tiles that dies on the hit:
    // corpse spawns AND tile-anchored CEF_STRIKE arcs onto the slain tile!
    let mut bless = None;
    let (_msgs, _anim, kills) =
        world.cast_spell(&mut mage, 1, SpellCast::Flash, &rates, 100, &mut bless);
    assert_eq!(kills.len(), 1);
    let corpse = world.items.get(&(14, 10)).expect("dead body must spawn on slain tile");
    assert_eq!(corpse.item.template_key, "dead_body");
    assert!(corpse.item.sprite >= 100_000 + 8 * 1000 + 328);
    assert_eq!(corpse.item.flags & IF_MOVEBLOCK, 0);
    assert!(
        world.effects.iter().any(|e| e.words[1] == CEF_STRIKE && e.tile == Some((14, 10))),
        "killing Flash hit must emit a tile-anchored CEF_STRIKE arc to the slain tile"
    );
    let _ = sidx;

    // Casting Flash with NO enemies in range spawns CEF_FLASH but zero CEF_STRIKE hits.
    world.effects.clear();
    let (_fmsgs, _fanim, fkills) =
        world.cast_spell(&mut mage, 1, SpellCast::Flash, &rates, 200, &mut bless);
    assert!(fkills.is_empty());
    assert!(world.effects.iter().any(|e| e.words[1] == CEF_FLASH));
    assert!(
        world.effects.iter().all(|e| e.words[1] != CEF_STRIKE),
        "empty Flash cast must not spawn a strike hit"
    );

    // 2. Doors bump `items_gen` on open & manual close, auto-close after 20s, and defer if occupied.
    world.items.insert(
        (20, 20),
        WorldItem {
            item: ItemInstance {
                template_key: "walldoor".into(),
                name: "".into(),
                sprite: 59193,
                flags: IF_MOVEBLOCK | IF_SIGHTBLOCK | IF_DOOR | IF_USE,
                driver: 2,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 59193,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let gen0 = world.items_gen;
    let _ = world.use_world_item(&mut mage, 20, 20, &rates, 300);
    assert!(world.items[&(20, 20)].is_door_open);
    assert!(world.items_gen > gen0, "opening a door must bump items_gen");
    let close_at =
        world.items[&(20, 20)].auto_close_at_tick.expect("unlocked door should auto-close");

    // Standing on the doorway defers auto-close; stepping off lets it close cleanly and reports coords.
    let closed_deferred = world.tick_world_items_with_occupied(close_at, &[(1, 20, 20)]);
    assert!(closed_deferred.is_empty(), "deferred door must not report close sound");
    assert!(world.items[&(20, 20)].is_door_open, "door must not close on a standing player");
    let deferred_at = world.items[&(20, 20)].auto_close_at_tick.unwrap();
    let closed_now = world.tick_world_items_with_occupied(deferred_at, &[(1, 19, 20)]);
    assert_eq!(closed_now, vec![(20, 20)], "auto-closed door must emit its coords for SFX");
    assert!(!world.items[&(20, 20)].is_door_open, "door must close once doorway is clear");
    assert_eq!(world.items[&(20, 20)].item.sprite, 59193);

    // 3. MovingBall arcs onto a nearby enemy during flight and at destination.
    world.effects.clear();
    world.spell_fields.clear();
    let scn2 = world.spawn_npc("test_skel", 16, 10).unwrap();
    let sidx2 = world.npc_idx_by_cn(scn2).unwrap();
    world.npcs[sidx2].hp = 100;
    world.npcs[sidx2].max_hp = 100;
    let _ = world.cast_spell(
        &mut mage,
        1,
        SpellCast::Ball { x: 16, y: 10, target_cn: None },
        &rates,
        500,
        &mut bless,
    );
    let (_bmsgs, _bkills, bsfx) =
        world.tick_spell_fields_for_player(&mut mage, 1, &rates, 500 + ticks_from_legacy(6));
    assert_eq!(bsfx, Some(crate::wire::SFX_LIGHTNING));
    assert!(
        world.effects.iter().any(|e| e.words[1] == CEF_STRIKE && e.words[2] == scn2 as i32),
        "MovingBall must arc CEF_STRIKE onto live enemy in range"
    );
}

#[test]
fn wall_los_blocks_helper_aggro_and_ranged_spells_and_doors_auto_path() {
    use crate::templates::CharTemplate;
    let mut tpl = TemplateCatalog::default();
    let mut caster = CharTemplate {
        name: "Wall Mage".into(),
        sprite: 301,
        group: 7,
        arg: "aggressive=1;helper=1;startdist=8;stopdist=16;".into(),
        ..CharTemplate::default()
    };
    caster.base_values[V_HP] = 100;
    caster.base_values[V_MANA] = 40;
    caster.base_values[V_FIREBALL] = 20;
    tpl.chars.insert("wall_mage".into(), caster);

    let mut map = WorldMap::empty(32, 32);
    // Solid north-south wall along x = 12 dividing room A (x < 12) and room B (x > 12).
    for y in 4..=20 {
        map.tiles[12 + y * 32].flags |= astonia_proto::MF_MOVEBLOCK | astonia_proto::MF_SIGHTBLOCK;
    }
    let mut world = World::from_map_and_templates(map, tpl);
    let rates = WorldRates::default();

    // 1. Helper aggro must NOT alert a same-faction ally behind the solid wall.
    let v_cn = world.spawn_npc("wall_mage", 11, 10).unwrap();
    let behind_wall_cn = world.spawn_npc("wall_mage", 14, 10).unwrap();
    let mut ch = make_test_char(1, 20);
    ch.x = 10;
    ch.y = 10;
    let mut rage = 0;
    let _ = world.player_melee_attack(&mut ch, 1, v_cn, &mut rage, &rates, 100);
    let b_idx = world.npc_idx_by_cn(behind_wall_cn).unwrap();
    assert_eq!(
        world.npcs[b_idx].target_player_cn, None,
        "ally behind solid wall must not aggro from helper call"
    );

    // 2. Even if previously alerted, a caster behind a wall cannot cast Fireball through it.
    world.npcs[b_idx].target_player_cn = Some(1);
    world.npcs[b_idx].aggro_ready_tick = 0;
    let atks = world.tick_npcs(200, &[(1, 10, 10)]);
    assert!(
        atks.iter().all(|a| a.npc_cn != behind_wall_cn),
        "NPC behind wall must not fire spells through the wall"
    );

    // 3. Melee attack events include `npc_cn` so idle players can auto-retaliate.
    let v_idx = world.npc_idx_by_cn(v_cn).unwrap();
    world.npcs[v_idx].target_player_cn = Some(1);
    world.npcs[v_idx].aggro_ready_tick = 0;
    world.npcs[v_idx].cooldown_until_tick = 0;
    world.npcs[v_idx].action = AC_IDLE;
    let melee_atks = world.tick_npcs(300, &[(1, 10, 10)]);
    assert!(
        melee_atks.iter().any(|a| a.is_melee && a.npc_cn == v_cn),
        "melee NpcAttackEvent must carry attacker npc_cn"
    );

    // 4. `can_auto_open_door` allows pathing through unlocked/keyed doors and blocks locked ones.
    // Carve a doorway at (12, 15) and place an unlocked door there.
    world.map.tiles[12 + 15 * 32].flags = 0;
    world.items.insert(
        (12, 15),
        WorldItem {
            item: ItemInstance {
                template_key: "walldoor".into(),
                name: "Wood Door".into(),
                sprite: 59193,
                flags: IF_MOVEBLOCK | IF_SIGHTBLOCK | IF_DOOR | IF_USE,
                driver: 2,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 59193,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    assert!(world.can_auto_open_door(&ch, 12, 15));
    let path = world.map.find_path((10, 15), (14, 15), 0, 800, |x, y| {
        world
            .items
            .get(&(x, y))
            .map(|wi| {
                (wi.item.flags & IF_MOVEBLOCK) != 0
                    && !wi.is_door_open
                    && !world.can_auto_open_door(&ch, x, y)
            })
            .unwrap_or(false)
    });
    assert!(path.is_some(), "player must be able to path through an unlocked closed door");
    assert!(path.unwrap().contains(&(12, 15)));

    // Lock the door with a key the player lacks -> cannot auto-open.
    world.items.get_mut(&(12, 15)).unwrap().item.drdata = vec![0, 0x77, 0x00, 0x00, 0x01];
    assert!(!world.can_auto_open_door(&ch, 12, 15));
    // Give player the matching key -> can auto-open again!
    ch.inventory[BAG_START] =
        Some(ItemInstance { id: 0x0100_0077, name: "Key".into(), ..ItemInstance::default() });
    assert!(world.can_auto_open_door(&ch, 12, 15));
}

#[test]
fn bug_hunt_fixes_regressions() {
    use crate::templates::CharTemplate;
    let mut tpl = TemplateCatalog::default();
    let mut mob = CharTemplate {
        name: "Sniped Mob".into(),
        sprite: 301,
        arg: "aggressive=1;startdist=3;stopdist=16;".into(),
        ..CharTemplate::default()
    };
    mob.base_values[V_HP] = 200;
    tpl.chars.insert("sniped_mob".into(), mob);

    let mut world = World::from_map_and_templates(WorldMap::empty(32, 32), tpl);
    let rates = WorldRates::default();

    // 1. V_SPEED derives from AGI/STR + V_SPEEDSKILL on vanilla rates, and V_MAGICSHIELD clamps down.
    let mut ch = make_test_char(1, 20);
    ch.base_values[astonia_proto::V_AGI] = 20;
    ch.base_values[astonia_proto::V_STR] = 15;
    ch.base_values[astonia_proto::V_SPEEDSKILL] = 10;
    ch.base_values[astonia_proto::V_MAGICSHIELD] = 10;
    ch.lifeshield = 500;
    World::recalc_char_stats(&mut ch, &rates, 0);
    assert!(ch.eff_values[V_SPEED] >= 20, "V_SPEED must reflect AGI/STR + V_SPEEDSKILL");
    assert_eq!(ch.lifeshield, ch.eff_values[astonia_proto::V_MAGICSHIELD] as i32 * 2);

    // 2. Offensive spells break Stealth and aggro hit enemies even beyond aggro_dist.
    let mcn = world.spawn_npc("sniped_mob", 18, 10).unwrap();
    let midx = world.npc_idx_by_cn(mcn).unwrap();
    ch.x = 10;
    ch.y = 10;
    ch.speed_mode = 2; // Stealth
    ch.eff_values[V_FIREBALL] = 12;
    ch.mana = 40;
    ch.max_mana = 40;
    let mut bless = None;
    let _ = world.cast_spell(
        &mut ch,
        101,
        SpellCast::Fireball { x: 18, y: 10, target_cn: Some(mcn) },
        &rates,
        100,
        &mut bless,
    );
    assert_eq!(ch.speed_mode, 0, "offensive spell must break Stealth");
    assert_eq!(world.npcs[midx].target_player_cn, Some(101), "Fireball must aggro target NPC");

    // 3. SpellCast::Heal charges mana from `heal` rather than full `missing`.
    ch.max_hp = 200;
    ch.hp = 100; // missing = 100
    ch.eff_values[V_HEAL] = 4; // max heal = 8 -> cost = 2 (NOT 25!)
    ch.mana = 30;
    let _ = world.cast_spell(&mut ch, 101, SpellCast::Heal, &rates, 110, &mut bless);
    assert_eq!(ch.mana, 28, "low-skill Heal should cost 2 mana, not missing/4");
    assert_eq!(ch.hp, 108);

    // 4. tick_spell_fields_for_player does not expire another player's MovingBall.
    world.spell_fields.push(ActiveSpellField {
        owner_cn: 102,
        kind: SpellFieldKind::MovingBall {
            start_x: 10,
            start_y: 10,
            end_x: 15,
            end_y: 10,
            start_tick: 100,
            flight: 20,
            power: 10,
        },
        next_tick: 104,
        expires_at_tick: 120,
    });
    let _ = world.tick_spell_fields_for_player(&mut ch, 101, &rates, 125);
    assert_eq!(
        world.spell_fields.iter().filter(|f| f.owner_cn == 102).count(),
        1,
        "player 101 must not delete player 102's expiring MovingBall"
    );

    // 5. clear_player_state purges spell_fields, effects, and NPC aggro for that cn.
    world.clear_player_state(101);
    assert_eq!(world.npcs[midx].target_player_cn, None);

    // 6. brew_potion refuses to overwrite filled Alchemy buff potions (`driver == 32` with mods).
    let mut alch = make_test_char(2, 10);
    alch.inventory[BAG_START] = Some(ItemInstance {
        template_key: "ambrosia".into(),
        name: "Ambrosia".into(),
        driver: 32,
        mods: [(V_STR as i16, 12), (-1, 0), (-1, 0), (-1, 0), (-1, 0)],
        ..ItemInstance::default()
    });
    alch.inventory[BAG_START + 1] = Some(ItemInstance {
        template_key: "alc_flower1".into(),
        name: "Herb".into(),
        ..ItemInstance::default()
    });
    assert!(
        World::brew_potion(&mut alch, "healing", &world.templates).is_err(),
        "brew_potion must not destroy a filled alchemy buff potion"
    );

    // 7. MF_PEACE protects players from hostile NPC targeting.
    let p_idx = 10 + 10 * world.map.width;
    world.map.tiles[p_idx].flags |= astonia_proto::MF_PEACE;
    world.npcs[midx].x = 11;
    world.npcs[midx].y = 10;
    world.npcs[midx].target_player_cn = Some(101);
    let atks = world.tick_npcs(300, &[(101, 10, 10)]);
    assert!(atks.is_empty(), "hostile NPC must not attack player standing on MF_PEACE");
    assert_eq!(world.npcs[midx].target_player_cn, None);

    // 8. IF_MONEY pouch returns to gold purse on bag swap and is rejected by depot_swap.
    ch.gold = 50;
    ch.citem = Some(ItemInstance {
        name: "100 Silver".into(),
        value: 100,
        flags: IF_TAKE | IF_MONEY | astonia_proto::IF_NOJUNK | IF_NODEPOT,
        ..ItemInstance::default()
    });
    assert!(World::depot_swap(&mut ch, 0).is_err());
    World::swap_item(&mut ch, BAG_START, &rates, 0).unwrap();
    assert_eq!(ch.gold, 150);
    assert!(ch.citem.is_none());
    assert!(ch.inventory[BAG_START].is_none());
}

#[test]
fn chaos_qa_fixes_currency_spawn_avoidance_and_quest_wall_los() {
    assert_eq!(World::format_currency(0), "0s");
    assert_eq!(World::format_currency(11), "11s");
    assert_eq!(World::format_currency(100), "1.00G");
    assert_eq!(World::format_currency(250), "2.50G");

    let mut map = WorldMap::empty(32, 32);
    // Solid sight-blocking wall at x=12, y=8..=14
    for y in 8..=14 {
        let idx = 12 + y * map.width;
        map.tiles[idx].flags |= astonia_proto::MF_MOVEBLOCK | astonia_proto::MF_SIGHTBLOCK;
    }
    let mut tpl = TemplateCatalog::default();
    tpl.chars.insert(
        "gwendylon".into(),
        CharTemplate {
            key: "gwendylon".into(),
            name: "Gwendylon".into(),
            ..CharTemplate::default()
        },
    );
    let mut world = World::from_map_and_templates(map, tpl);
    world.spawn_npc("gwendylon", 14, 10).unwrap();

    // Player on other side of wall at (10, 10): distance 4 <= 10, but blocked by wall LOS!
    assert_eq!(world.nearby_quest_npc_dist(10, 10, "Gwendylon", 10), None);
    // Player on same side of wall at (16, 10): clear LOS, distance 2.
    assert_eq!(world.nearby_quest_npc_dist(16, 10, "Gwendylon", 10), Some(2));

    // Co-spawn / co-teleport tile avoidance picks an open neighbor instead of stacking.
    let p2 = world.find_open_tile_avoiding(16, 10, &[(16, 10)]);
    assert_ne!(p2, (16, 10));
    assert!(!world.map.is_blocked(p2.0, p2.1));
}

#[test]
fn decorative_wall_torches_and_braziers_toggle_on_and_off_with_light() {
    let mut world = test_world();
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 5);
    World::recalc_char_stats(&mut ch, &rates, 0);

    // Lit decorative wall torch (`driver == 0`, sprite 20044) + lit brazier (sprite 20026)
    world.items.insert(
        (10, 10),
        WorldItem {
            item: ItemInstance {
                template_key: "mr_walltorch_on_ds".into(),
                name: "Wall Torch".into(),
                sprite: 20044,
                flags: IF_MOVEBLOCK | IF_USE,
                driver: 0,
                mods: [(astonia_proto::V_LIGHT as i16, 200), (0, 0), (0, 0), (0, 0), (0, 0)],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 20044,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    world.items.insert(
        (12, 10),
        WorldItem {
            item: ItemInstance {
                template_key: "nightlight".into(),
                name: "Brazier".into(),
                sprite: 20026,
                flags: IF_MOVEBLOCK | IF_USE,
                driver: 11,
                mods: [(astonia_proto::V_LIGHT as i16, 200), (0, 0), (0, 0), (0, 0), (0, 0)],
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 20026,
            decay_at_tick: None,
            chest_nr: None,
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    world.rebuild_light_sources();
    assert_eq!(world.light_sources.len(), 2);

    // Snuff out wall torch -> sprite 20043 and removes its light source
    let off = world.use_world_item(&mut ch, 10, 10, &rates, 10);
    assert!(matches!(off, WorldUseOutcome::Messages(m) if m[0].contains("snuff out")));
    assert_eq!(world.items.get(&(10, 10)).unwrap().item.sprite, 20043);
    assert_eq!(world.light_sources.len(), 1);

    // Re-ignite wall torch -> sprite 20044 and restores its light source
    let on = world.use_world_item(&mut ch, 10, 10, &rates, 20);
    assert!(matches!(on, WorldUseOutcome::Messages(m) if m[0].contains("ignite")));
    assert_eq!(world.items.get(&(10, 10)).unwrap().item.sprite, 20044);
    assert_eq!(world.light_sources.len(), 2);

    // Extinguish brazier -> sprite 20025 and removes its light source
    let boff = world.use_world_item(&mut ch, 12, 10, &rates, 30);
    assert!(matches!(boff, WorldUseOutcome::Messages(m) if m[0].contains("snuff out")));
    assert_eq!(world.items.get(&(12, 10)).unwrap().item.sprite, 20025);
    assert_eq!(world.light_sources.len(), 1);
}

#[test]
fn drop_tile_bfs_never_spills_through_walls_and_replaces_corpse_in_tight_corridor() {
    let mut map = WorldMap::empty(16, 16);
    // Sealed 1-tile alcove at (5, 5) surrounded by walls on all 4 sides, while (6, 5) is open
    // on the other side of a solid wall at (6, 5)? Put walls at (4,5),(6,5),(5,4),(5,6), open at (7,5).
    for (wx, wy) in [(4, 5), (6, 5), (5, 4), (5, 6)] {
        let idx = wx + wy * map.width;
        map.tiles[idx].flags |= astonia_proto::MF_MOVEBLOCK | astonia_proto::MF_SIGHTBLOCK;
    }
    let mut world = World::from_map_and_templates(map, TemplateCatalog::default());
    // Place a decaying corpse on (5, 5)
    world.spawn_corpse(5, 5, "Skeleton", 8, 1, 100);
    assert_eq!(world.items.get(&(5, 5)).unwrap().item.template_key, "dead_body");

    // Without corpse fallback, no reachable tile exists (must NOT jump wall to (7, 5)!).
    assert_eq!(world.find_free_drop_tile_for(5, 5, false), None);
    // With corpse fallback (quest/mob loot), reuses (5, 5) rather than losing the drop or jumping walls.
    assert_eq!(world.find_free_drop_tile_for(5, 5, true), Some((5, 5)));
}

#[test]
fn coin_chest_credits_gold_directly_instead_of_bag_item() {
    let mut tpl = TemplateCatalog::default();
    tpl.items.insert(
        "treasure_9".into(),
        ItemTemplate {
            key: "treasure_9".into(),
            name: "Pile of Coins".into(),
            sprite: 103,
            flags: IF_TAKE | IF_MONEY,
            value: 250,
            ..ItemTemplate::default()
        },
    );
    let mut world = World::from_map_and_templates(WorldMap::empty(16, 16), tpl);
    world.items.insert(
        (6, 5),
        WorldItem {
            item: ItemInstance {
                template_key: "wood_chest9".into(),
                name: "Chest".into(),
                sprite: 10000,
                flags: IF_MOVEBLOCK | IF_USE,
                driver: 5,
                ..ItemInstance::default()
            },
            is_door_open: false,
            closed_sprite: 10000,
            decay_at_tick: None,
            chest_nr: Some(9),
            auto_close_at_tick: None,
            respawn_at_tick: None,
        },
    );
    let rates = WorldRates::default();
    let mut ch = make_test_char(1, 5);
    ch.x = 5;
    ch.y = 5;
    ch.gold = 10;
    let out = world.use_world_item(&mut ch, 6, 5, &rates, 100);
    assert!(matches!(out, WorldUseOutcome::Messages(m) if m[0].contains("2.50G")));
    assert_eq!(ch.gold, 260);
    assert!(ch.inventory[BAG_START..].iter().all(|o| o.is_none()));
}

#[test]
fn spatial_npc_radius_deduplicates_walking_npc_occupying_two_tiles() {
    let mut tpl = TemplateCatalog::default();
    tpl.chars.insert(
        "goblin".into(),
        CharTemplate {
            key: "goblin".into(),
            name: "Goblin".into(),
            sprite: 20,
            flags: astonia_proto::CF_ALIVE,
            ..CharTemplate::default()
        },
    );
    let mut world = World::from_map_and_templates(WorldMap::empty(24, 24), tpl);
    let cn = world.spawn_npc("goblin", 10, 10).unwrap();
    let idx = world.npc_idx_by_cn(cn).unwrap();
    // Simulate mid-walk dual-tile reservation in npc_pos (origin + destination).
    world.npc_pos.insert((11, 10), idx);
    let found = world.collect_npcs_in_radius(10, 10, 4);
    assert_eq!(found, vec![idx], "walking NPC must be visited exactly once");
}

#[test]
fn auto_loot_filter_modes_and_enhanced_sell_junk_protection_work() {
    use astonia_proto::{
        AUTO_LOOT_ALL, AUTO_LOOT_OFF, AUTO_LOOT_RARE, AUTO_LOOT_VALUABLES, IF_WNRHAND,
    };

    let mut world =
        World::from_map_and_templates(WorldMap::empty(16, 16), TemplateCatalog::default());
    let mk_wi = |item: ItemInstance| WorldItem {
        closed_sprite: item.sprite,
        item,
        is_door_open: false,
        decay_at_tick: Some(9999),
        chest_nr: None,
        auto_close_at_tick: None,
        respawn_at_tick: None,
    };

    let junk = ItemInstance {
        name: "Rusty Dagger".into(),
        sprite: 100,
        flags: IF_TAKE | IF_WNRHAND,
        value: 20,
        ..ItemInstance::default()
    };
    let potion = ItemInstance {
        name: "Healing Potion".into(),
        sprite: 101,
        flags: IF_TAKE | IF_USE,
        driver: 12,
        value: 50,
        ..ItemInstance::default()
    };
    let enhanced = ItemInstance {
        name: "Fine Sword".into(),
        sprite: 102,
        flags: IF_TAKE | IF_WNRHAND,
        value: 150,
        mods: [(V_WEAPON as i16, 10), (V_SWORD as i16, 2), (0, 0), (0, 0), (0, 0)],
        ..ItemInstance::default()
    };

    world.items.insert((6, 5), mk_wi(junk.clone()));
    world.items.insert((5, 6), mk_wi(potion.clone()));
    world.items.insert((4, 5), mk_wi(enhanced.clone()));
    world.mark_items_dirty();

    let mut ch = make_test_char(1, 5);
    ch.x = 5;
    ch.y = 5;
    ch.inventory.fill(None);
    // Reserve the 4 F1-F4 quickslots so auto-looted items land in regular bag slots (`BAG_START + 4..`).
    for slot in ch.inventory.iter_mut().skip(BAG_START).take(4) {
        *slot = Some(potion.clone());
    }

    // Off picks up nothing
    assert!(world.auto_loot_nearby_with_filter(&mut ch, 2, AUTO_LOOT_OFF).is_empty());
    assert_eq!(world.items.len(), 3);

    // Rare+ picks up ONLY enhanced gear, leaving potion and common junk
    let rare_msgs = world.auto_loot_nearby_with_filter(&mut ch, 2, AUTO_LOOT_RARE);
    assert_eq!(rare_msgs.len(), 1);
    assert!(!world.items.contains_key(&(4, 5)));
    assert!(world.items.contains_key(&(5, 6)));
    assert!(world.items.contains_key(&(6, 5)));

    // Valuables picks up the potion, still leaving common junk
    let val_msgs = world.auto_loot_nearby_with_filter(&mut ch, 2, AUTO_LOOT_VALUABLES);
    assert_eq!(val_msgs.len(), 1);
    assert!(!world.items.contains_key(&(5, 6)));
    assert!(world.items.contains_key(&(6, 5)));

    // All picks up remaining common junk
    let all_msgs = world.auto_loot_nearby_with_filter(&mut ch, 2, AUTO_LOOT_ALL);
    assert_eq!(all_msgs.len(), 1);
    assert!(world.items.is_empty());

    // sell_junk_items_recording sells ONLY the common Rusty Dagger, protecting potion & enhanced sword,
    // and returns the sold item for merchant buyback!
    let (sold_cnt, _earned, sold_list) = World::sell_junk_items_recording(&mut ch);
    assert_eq!(sold_cnt, 1);
    assert_eq!(sold_list.len(), 1);
    assert_eq!(sold_list[0].0.name, "Rusty Dagger");
    // Enhanced sword & potion remain in backpack
    let remaining: Vec<&str> = ch.inventory[BAG_START..]
        .iter()
        .filter_map(|o| o.as_ref().map(|i| i.name.as_str()))
        .collect();
    assert!(remaining.contains(&"Fine Sword"));
    assert!(remaining.contains(&"Healing Potion"));
}
