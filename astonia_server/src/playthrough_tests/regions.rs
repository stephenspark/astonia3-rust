//! High-level 10-region quest reachability walkthrough (Zones 15-37).

use super::nav::{
    missing_key_doors, reachable_region, unlock_reachable_keys_and_levers, walk_solving_doors,
};
use super::*;

fn new_region_agent(
    world: &World,
    name: &str,
    class_id: i32,
    area_id: u16,
    entry: (i32, i32),
    level: i32,
) -> Agent {
    let store = SqliteStore::open_in_memory().unwrap();
    let pw = random_test_password();
    let id = store.create_character(name, &pw, "qa@local", class_id, false).unwrap();
    let (_, mut ch) = store.authenticate(name, &pw).unwrap().unwrap();
    ch.id = id;
    ch.class_id = class_id;
    ch.level = level;
    // Match `astonia_proto::exp2level` (`floor(exp^(1/4))`) so `recalc_char_stats` keeps `level`.
    ch.exp = (level.max(1) as u32).saturating_pow(4);
    ch.exp_used = 0;
    ch.gold = 50_000;
    ch.area_id = area_id;
    ch.x = entry.0;
    ch.y = entry.1;
    ch.base_values = default_class_skills(class_id, level);
    ch.inventory = starter_inventory(class_id, &world.templates);
    // Equip era-appropriate gear tier for high-level region checks.
    let tier = (level / 12).clamp(1, 9);
    let wep_key = if class_id == 2 { format!("staff{tier}q2") } else { format!("sword{tier}q2") };
    if let Some(tpl) = world.templates.items.get(&wep_key) {
        ch.inventory[astonia_proto::WN_RHAND] = Some(ItemInstance::from_template(tpl));
    }
    if class_id != 2 {
        for (slot, prefix) in [
            (astonia_proto::WN_BODY, "armor"),
            (astonia_proto::WN_HEAD, "helmet"),
            (astonia_proto::WN_LEGS, "leggings"),
            (astonia_proto::WN_ARMS, "sleeves"),
        ] {
            let key = format!("{prefix}{tier}q2");
            if let Some(tpl) = world.templates.items.get(&key) {
                ch.inventory[slot] = Some(ItemInstance::from_template(tpl));
            }
        }
    }
    if let Some(pot) = world.templates.items.get("healing_potion3") {
        for i in 0..8 {
            if let Some(slot) = World::find_free_bag_slot(&ch) {
                let _ = i;
                ch.inventory[slot] = Some(ItemInstance::from_template(pot));
            }
        }
    }
    World::recalc_char_stats(&mut ch, &WorldRates::default(), 0);
    ch.hp = ch.max_hp;
    ch.mana = ch.max_mana;
    ch.endurance = ch.max_endurance;
    Agent {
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
    }
}

fn zone_entry_point(zones: &ZoneManager, area_id: u16) -> (i32, i32) {
    if let Some(node) = crate::zones::TELEPORT_NODES.iter().find(|n| n.area == area_id) {
        return (node.x, node.y);
    }
    // Below Aston 2 (26): main entry is Aston's `link_vault` stairs (Smugglers wing is separate).
    if area_id == 26 {
        if let Some(z3) = zones.zone(3) {
            if let Some(wi) = z3.items.values().find(|wi| wi.item.template_key == "link_vault") {
                if wi.item.drdata.len() >= 4 {
                    let tx = u16::from_le_bytes([wi.item.drdata[0], wi.item.drdata[1]]) as i32;
                    let ty = u16::from_le_bytes([wi.item.drdata[2], wi.item.drdata[3]]) as i32;
                    if (1..255).contains(&tx) && (1..255).contains(&ty) {
                        return (tx, ty);
                    }
                }
            }
        }
    }
    // Fall back deterministically to the first sorted cross-zone portal targeting `area_id`.
    let mut srcs = zones.loaded_zone_ids();
    srcs.sort_unstable();
    for src in srcs {
        if src == area_id {
            continue;
        }
        if let Some(w) = zones.zone(src) {
            let mut candidates: Vec<(&str, i32, i32)> = Vec::new();
            for wi in w.items.values() {
                if wi.item.driver == 10 && wi.item.drdata.len() >= 6 {
                    let dst = u16::from_le_bytes([wi.item.drdata[4], wi.item.drdata[5]]);
                    if dst == area_id && wi.item.template_key != "link_smugglers" {
                        let tx = u16::from_le_bytes([wi.item.drdata[0], wi.item.drdata[1]]) as i32;
                        let ty = u16::from_le_bytes([wi.item.drdata[2], wi.item.drdata[3]]) as i32;
                        if (1..255).contains(&tx) && (1..255).contains(&ty) {
                            candidates.push((&wi.item.template_key, tx, ty));
                        }
                    }
                }
            }
            candidates.sort_by_key(|c| (c.0, c.1, c.2));
            if let Some(&(_, tx, ty)) = candidates.first() {
                return (tx, ty);
            }
        }
    }
    // Last fallback: first quest NPC or first NPC in zone.
    let w = zones.zone(area_id).unwrap();
    w.npcs.first().map(|n| (n.x, n.y)).unwrap_or((128, 128))
}

fn run_region_check(
    zones: &mut ZoneManager,
    quests: &QuestCatalog,
    rates: &WorldRates,
    area_id: u16,
    level: i32,
    class_id: i32,
    label: &str,
) -> (usize, usize, usize, usize, usize, Vec<String>) {
    let entry = zone_entry_point(zones, area_id);
    // Below Aston 2 (26): Smugglers wing is entered from Aston's `link_smugglers` hole!
    let smuggler_entry: Option<(i32, i32)> = if area_id == 26 {
        zones.zone(3).and_then(|z3| {
            z3.items.values().find(|wi| wi.item.template_key == "link_smugglers").and_then(|wi| {
                (wi.item.drdata.len() >= 4).then(|| {
                    (
                        u16::from_le_bytes([wi.item.drdata[0], wi.item.drdata[1]]) as i32,
                        u16::from_le_bytes([wi.item.drdata[2], wi.item.drdata[3]]) as i32,
                    )
                })
            })
        })
    } else {
        None
    };
    let w = zones.ensure_zone(area_id).unwrap();
    let mut agent =
        new_region_agent(w, &format!("Reg{area_id}C{class_id}"), class_id, area_id, entry, level);

    // Gather every quest whose giver NPC spawns in this zone.
    let zone_npc_names: HashSet<String> =
        w.npcs.iter().map(|n| n.name.to_ascii_lowercase()).collect();
    let mut zone_quests: Vec<_> = quests
        .quests
        .iter()
        .filter(|q| zone_npc_names.contains(&q.npc.to_ascii_lowercase()))
        .filter(|q| q.requires_level >= 10)
        .cloned()
        .collect();
    zone_quests.sort_by_key(|q| q.requires_level);

    let mut tested = 0usize;
    let mut reachable_givers = 0usize;
    let mut blockers = Vec::new();

    for q in &zone_quests {
        // `finding_arkhata` is a Brannington (Zone 29) quest whose generic giver name "Guard"
        // also matches sealed fortress guards in Arkhata (Zone 37).
        if q.id == "finding_arkhata" && area_id != 29 {
            continue;
        }
        // Avoid cross-zone Aston quests when scanning Zone 37/etc. by matching only quests
        // whose target/item exists inside THIS zone.
        if let Some(ref tgt) = q.target_npc {
            let tlow = tgt.to_ascii_lowercase();
            let here = w.npcs.iter().any(|n| {
                n.is_hostile
                    && (n.name.to_ascii_lowercase().contains(&tlow)
                        || n.template_key.to_ascii_lowercase().contains(&tlow))
            });
            if !here {
                continue;
            }
        }
        if let Some(ref ikey) = q.turnin_item {
            let ilow = ikey.to_ascii_lowercase();
            let here = w.npcs.iter().any(|n| {
                n.is_hostile && n.loot_templates.iter().any(|l| l.eq_ignore_ascii_case(&ilow))
            }) || w.items.values().any(|wi| {
                wi.item.template_key.eq_ignore_ascii_case(&ilow)
                    || (wi.item.driver == 129
                        && wi
                            .item
                            .template_key
                            .strip_suffix("_plant")
                            .map(|p| p.eq_ignore_ascii_case(&ilow))
                            .unwrap_or(false))
                    || (wi.item.driver == 5
                        && wi
                            .chest_nr
                            .map(|nr| format!("treasure_{nr}").eq_ignore_ascii_case(&ilow))
                            .unwrap_or(false))
            });
            if !here {
                continue;
            }
        }
        tested += 1;

        if area_id == 26
            && matches!(q.id.as_str(), "smuggler_book" | "contraband" | "smuggler_leader")
        {
            if let Some((sx, sy)) = smuggler_entry {
                agent.ch.x = sx;
                agent.ch.y = sy;
            }
        } else if area_id == 26 {
            agent.ch.x = entry.0;
            agent.ch.y = entry.1;
        }
        let Some(gp) = find_npc_pos(w, &q.npc) else {
            blockers.push(format!("[{label}] {}: giver {} missing", q.id, q.npc));
            continue;
        };
        if !walk_solving_doors(&mut agent, w, gp, 2, quests, rates)
            && !walk_solving_doors(&mut agent, w, gp, 5, quests, rates)
        {
            let r = reachable_region(w, &agent.ch, (agent.ch.x, agent.ch.y));
            let locks = missing_key_doors(w, &agent.ch, &r);
            blockers.push(format!(
                "[{label}] {}: cannot walk from ({},{}) to giver {} at {gp:?} (locks={locks:?})",
                q.id, agent.ch.x, agent.ch.y, q.npc
            ));
            continue;
        }
        reachable_givers += 1;

        // Unlock prereq flags purely so we can verify each quest independently in isolation.
        for f in &q.requires_flags {
            agent.flags.insert(f.clone());
        }
        let trig = q.trigger_words.first().map(String::as_str).unwrap_or("hello");
        let _ = say_quest(&mut agent, w, quests, rates, trig);

        // Verify berry plant gathering (`driver == 129`) or treasure chests (`driver == 5`).
        if let Some(ref ikey) = q.turnin_item {
            if let Some((&ppos, _)) = w.items.iter().find(|(_, wi)| {
                wi.item.driver == 129
                    && wi
                        .item
                        .template_key
                        .strip_suffix("_plant")
                        .map(|p| p.eq_ignore_ascii_case(ikey))
                        .unwrap_or(false)
            }) {
                if walk_solving_doors(&mut agent, w, ppos, 2, quests, rates) {
                    agent.tick += 10;
                    let _ = w.use_world_item(&mut agent.ch, ppos.0, ppos.1, rates, agent.tick);
                } else {
                    blockers.push(format!("[{label}] {}: cannot reach plant {ppos:?}", q.id));
                }
            }
            let wid = q.turnin_item_id.unwrap_or(0);
            if !player_has_item(&agent.ch, ikey, wid) {
                let chests: Vec<((i32, i32), u32)> = w
                    .items
                    .iter()
                    .filter_map(|(&pos, wi)| {
                        if wi.item.driver == 5
                            && wi
                                .chest_nr
                                .map(|nr| format!("treasure_{nr}").eq_ignore_ascii_case(ikey))
                                .unwrap_or(false)
                        {
                            let kid = if wi.item.drdata.len() >= 5 {
                                u32::from_le_bytes([
                                    wi.item.drdata[1],
                                    wi.item.drdata[2],
                                    wi.item.drdata[3],
                                    wi.item.drdata[4],
                                ])
                            } else {
                                0
                            };
                            Some((pos, kid))
                        } else {
                            None
                        }
                    })
                    .collect();
                for (cpos, kid) in chests {
                    if kid != 0 && !World::has_key(&agent.ch, kid) {
                        let key_name = w
                            .templates
                            .items
                            .iter()
                            .find(|(_, tpl)| tpl.id == kid)
                            .map(|(k, _)| k.clone());
                        if let Some(kname) = key_name {
                            let _ = hunt_item_from_npc(&mut agent, w, &kname, kid, quests, rates);
                        }
                        if !World::has_key(&agent.ch, kid) {
                            let _ = unlock_reachable_keys_and_levers(&mut agent, w, quests, rates);
                        }
                    }
                    if walk_solving_doors(&mut agent, w, cpos, 2, quests, rates) {
                        agent.tick += 10;
                        let _ = w.use_world_item(&mut agent.ch, cpos.0, cpos.1, rates, agent.tick);
                        if player_has_item(&agent.ch, ikey, wid) {
                            break;
                        }
                    }
                }
            }
            if !player_has_item(&agent.ch, ikey, wid) {
                let _ = unlock_reachable_keys_and_levers(&mut agent, w, quests, rates);
                if !hunt_item_from_npc(&mut agent, w, ikey, wid, quests, rates) {
                    let r = reachable_region(w, &agent.ch, (agent.ch.x, agent.ch.y));
                    let locks = missing_key_doors(w, &agent.ch, &r);
                    blockers
                        .push(format!("[{label}] {}: cannot loot {ikey} (locks={locks:?})", q.id));
                    continue;
                }
            }
            let tnpc = q.turnin_npc.as_deref().unwrap_or(&q.npc);
            if let Some(tp) = find_npc_pos(w, tnpc) {
                if walk_solving_doors(&mut agent, w, tp, 5, quests, rates) {
                    let _ = give_quest_item(&mut agent, w, tnpc, ikey, wid, quests, rates);
                } else {
                    blockers.push(format!("[{label}] {}: cannot walk to turnin {tnpc}", q.id));
                }
            }
        } else if q.target_kills > 0 {
            let tgt = q.target_npc.as_deref().unwrap_or("").to_ascii_lowercase();
            let mob_cn = w
                .npcs
                .iter()
                .find(|n| {
                    n.is_alive()
                        && n.is_hostile
                        && (n.name.to_ascii_lowercase().contains(&tgt)
                            || n.template_key.to_ascii_lowercase().contains(&tgt))
                })
                .map(|n| (n.cn, n.x, n.y));
            if let Some((cn, mx, my)) = mob_cn {
                if !walk_solving_doors(&mut agent, w, (mx, my), 1, quests, rates) {
                    let r = reachable_region(w, &agent.ch, (agent.ch.x, agent.ch.y));
                    let locks = missing_key_doors(w, &agent.ch, &r);
                    blockers.push(format!(
                        "[{label}] {}: cannot reach target '{tgt}' at ({mx},{my}) (locks={locks:?})",
                        q.id
                    ));
                } else {
                    let _ = fight_npc_to_end(&mut agent, w, cn, quests, rates);
                }
            }
        } else if let Some(cw) = q.complete_words.first() {
            let _ = say_quest(&mut agent, w, quests, rates, cw);
        }
    }

    (tested, reachable_givers, agent.steps, agent.kills, agent.deaths, blockers)
}

#[test]
#[ignore = "full regional quest walkthrough across Zones 15-37; run with --ignored"]
fn all_regions_quest_walkthrough() {
    let root = repo_root();
    let zones_root = root.join("data").join("zones");
    let primary_map = zones_root.join("1").join("zone.toml");
    let quests = QuestCatalog::load_dir(root.join("data").join("quests")).unwrap();
    let rates = WorldRates::default();

    let regions = [
        (15, 28, "Swamp"),
        (16, 28, "Forest"),
        (17, 36, "Exkordon"),
        (19, 80, "NomadPlains"),
        (26, 30, "BelowAston2"),
        (28, 42, "BranForest"),
        (29, 45, "Brannington"),
        (31, 110, "Grimroot"),
        (36, 62, "Caligar"),
        (37, 62, "Arkhata"),
    ];

    let mut all_blockers = Vec::new();
    for (area_id, level, label) in regions {
        for (class_id, cname) in [(1, "War"), (2, "Mage")] {
            // Fresh zone state per class so Warrior kills/chests don't pollute Mage's run.
            let mut zones = ZoneManager::new(zones_root.clone(), primary_map.clone());
            let _ = zones.ensure_zone(3);
            let _ = zones.ensure_zone(area_id);
            let (tested, reached, steps, kills, deaths, blockers) =
                run_region_check(&mut zones, &quests, &rates, area_id, level, class_id, label);
            eprintln!(
                "[{label:11} {cname:4}] quests={tested} givers_reached={reached}/{tested} steps={steps} kills={kills} deaths={deaths} blockers={}",
                blockers.len()
            );
            for b in &blockers {
                eprintln!("   ! {b}");
            }
            all_blockers.extend(blockers);
        }
    }
    eprintln!("TOTAL REGIONAL BLOCKERS: {}", all_blockers.len());
    assert!(
        all_blockers.is_empty(),
        "Regional walkthrough reported {} blockers:\n  - {}",
        all_blockers.len(),
        all_blockers.join("\n  - ")
    );
}
