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
    let (msg, _) = World::use_inventory_item(&mut ch, 31, &world.templates).unwrap();
    assert!(msg.contains("Healing Potion"));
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
    assert!(World::enhance_item_with_orb(&mut sword, &orb).unwrap().contains("+5 Attack"));
    assert!(sword.mods.iter().any(|&(m, v)| m == V_ATTACK as i16 && v == 5));
    let mut cursed = sword.clone();
    cursed.flags |= IF_NOENHANCE;
    assert!(World::enhance_item_with_orb(&mut cursed, &orb).is_err());

    // Silver/Gold metal enhancement
    let gold_bar = ItemInstance {
        name: "Gold".into(),
        driver: 61,
        drdata: vec![2, 100, 0, 0, 0],
        ..ItemInstance::default()
    };
    assert!(World::enhance_item_with_metal(&mut sword, &gold_bar).unwrap().contains("Gilded"));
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
                driver: 112,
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

    // Flash orbiting orb must live 8 full seconds (not 0.75s).
    world.cast_spell(&mut mage, 100, SpellCast::Flash, &rates, t0, &mut bless);
    let flash = world.effects.iter().find(|e| e.words[1] == CEF_FLASH).unwrap();
    assert_eq!(flash.expires_at_tick, t0 + 8 * TICKS);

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
    // ally steps toward player 105 while other stays put.
    let ally_start_x = world.npcs[a_idx].x;
    let other_start = (world.npcs[o_idx].x, world.npcs[o_idx].y);
    world.tick_npcs(10, &[(105, 14, 15)]);
    assert!(world.npcs[a_idx].x < ally_start_x, "alerted ally should chase player 105");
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

    // Once the wall is cleared and player is within startdist (6 <= 20), NPC chases.
    world.map.tiles[13 + 10 * w].flags &= !astonia_proto::MF_SIGHTBLOCK;
    world.tick_npcs(101, &[(101, 16, 10)]);
    assert!(world.npcs[idx].x > 10, "NPC should chase player inside LOS and startdist");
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
