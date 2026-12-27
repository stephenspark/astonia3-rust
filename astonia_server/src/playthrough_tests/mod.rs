//! End-to-end quest integrity validation & Lv.1 Warrior/Mage no-teleport walkthrough.

mod cameron_aston;
mod integrity;
mod nav;
mod regions;

use nav::walk_with_portals;

pub(super) use std::collections::{HashMap, HashSet, VecDeque};
pub(super) use std::path::PathBuf;

pub(super) use astonia_proto::{
    WorldRates, IF_DOOR, IF_MONEY, IF_MOVEBLOCK, IF_TAKE, V_ATTACK, V_BLESS, V_FIREBALL, V_FLASH,
    V_HEAL, V_HP, V_MAGICSHIELD, V_MANA, V_PARRY, V_SWORD, V_TACTICS,
};

pub(super) use crate::db::{CharacterRecord, QuestState, SqliteStore, Store};
pub(super) use crate::items::{default_class_skills, starter_inventory, ItemInstance};
pub(super) use crate::quests::{QuestCatalog, QuestOutcome};
pub(super) use crate::world::{SpellCast, World, WorldUseOutcome, SPAWN_X, SPAWN_Y};
pub(super) use crate::zones::ZoneManager;

pub(super) fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

pub(super) fn load_all_zones_and_quests() -> (ZoneManager, QuestCatalog) {
    let root = repo_root();
    let zones_root = root.join("data").join("zones");
    let primary_map = zones_root.join("1").join("zone.toml");
    let mut zones = ZoneManager::new(zones_root.clone(), primary_map);
    for entry in std::fs::read_dir(&zones_root).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if let Ok(area_id) = name.parse::<u16>() {
            let _ = zones.ensure_zone(area_id);
        }
    }
    let quests = QuestCatalog::load_dir(root.join("data").join("quests")).unwrap();
    (zones, quests)
}

pub(super) struct Agent {
    ch: CharacterRecord,
    store: SqliteStore,
    flags: HashSet<String>,
    rage: i32,
    bless: Option<(u32, i16)>,
    tick: u32,
    steps: usize,
    kills: usize,
    deaths: usize,
    portals_used: usize,
    completed: Vec<String>,
    blockers: Vec<String>,
}

pub(super) fn random_test_password() -> String {
    let mut raw = [0u8; 6];
    getrandom::fill(&mut raw).expect("OS CSPRNG unavailable");
    raw.iter().map(|b| format!("{b:02x}")).collect()
}

pub(super) fn new_lv1_char(
    store: &SqliteStore,
    name: &str,
    class_id: i32,
    world: &World,
) -> CharacterRecord {
    let pw = random_test_password();
    let id = store.create_character(name, &pw, "qa@local", class_id, false).unwrap();
    let (_, mut ch) = store.authenticate(name, &pw).unwrap().unwrap();
    ch.id = id;
    ch.class_id = class_id;
    ch.level = 1;
    ch.exp = 0;
    ch.exp_used = 0;
    ch.gold = 0;
    ch.area_id = 1;
    ch.x = SPAWN_X;
    ch.y = SPAWN_Y;
    ch.base_values = default_class_skills(class_id, 1);
    ch.inventory = starter_inventory(class_id, &world.templates);
    ch.citem = None;
    World::recalc_char_stats(&mut ch, &WorldRates::default(), 0);
    ch.hp = ch.max_hp;
    ch.mana = ch.max_mana;
    ch.endurance = ch.max_endurance;
    ch
}

pub(super) fn raise_affordable_skills(ch: &mut CharacterRecord, rates: &WorldRates) {
    let order: &[usize] = if ch.class_id == 2 {
        &[V_FIREBALL, V_FLASH, V_HEAL, V_BLESS, V_MAGICSHIELD, V_MANA, V_HP]
    } else {
        &[V_ATTACK, V_PARRY, V_SWORD, V_TACTICS, V_HP]
    };
    for _ in 0..50 {
        let mut raised = false;
        for &v in order {
            if World::raise_skill(ch, v, rates, 0).is_ok() {
                raised = true;
            }
        }
        if !raised {
            break;
        }
    }
}

pub(super) fn player_has_item(ch: &CharacterRecord, want_key: &str, want_id: u32) -> bool {
    let matches = |it: &ItemInstance| {
        (want_id != 0 && it.id == want_id) || it.template_key.eq_ignore_ascii_case(want_key)
    };
    ch.citem.as_ref().map(matches).unwrap_or(false) || ch.inventory.iter().flatten().any(matches)
}

pub(super) fn take_item_for_give(ch: &mut CharacterRecord, want_key: &str, want_id: u32) -> bool {
    let matches = |it: &ItemInstance| {
        (want_id != 0 && it.id == want_id) || it.template_key.eq_ignore_ascii_case(want_key)
    };
    if ch.citem.as_ref().map(matches).unwrap_or(false) {
        return true;
    }
    for slot in 0..ch.inventory.len() {
        if ch.inventory[slot].as_ref().map(matches).unwrap_or(false) {
            let item = ch.inventory[slot].take().unwrap();
            if let Some(prev) = ch.citem.replace(item) {
                if let Some(free) = World::find_free_bag_slot(ch) {
                    ch.inventory[free] = Some(prev);
                }
            }
            return true;
        }
    }
    false
}

pub(super) fn drink_potion_if_low(ch: &mut CharacterRecord, world: &World) {
    if ch.hp * 2 < ch.max_hp {
        let pot_slot = ch.inventory.iter().enumerate().find_map(|(i, o)| {
            o.as_ref().and_then(|it| it.template_key.starts_with("healing_potion").then_some(i))
        });
        if let Some(slot) = pot_slot {
            let _ = World::use_inventory_item(ch, slot, &world.templates);
        }
    }
    if ch.class_id == 2 && ch.mana * 3 < ch.max_mana {
        let pot_slot = ch.inventory.iter().enumerate().find_map(|(i, o)| {
            o.as_ref().and_then(|it| it.template_key.starts_with("mana_potion").then_some(i))
        });
        if let Some(slot) = pot_slot {
            let _ = World::use_inventory_item(ch, slot, &world.templates);
        }
    }
}

pub(super) fn pick_adjacent_loot(world: &mut World, ch: &mut CharacterRecord) {
    // Only auto-loot useful items (quest items, keys, gold, potions) so bag stays tidy like a real player.
    let mut coords = Vec::new();
    for dy in -2..=2 {
        for dx in -2..=2 {
            let x = ch.x + dx;
            let y = ch.y + dy;
            if let Some(wi) = world.items.get(&(x, y)) {
                let is_useful = (wi.item.flags & (astonia_proto::IF_QUEST | IF_MONEY)) != 0
                    || wi.item.template_key.starts_with("healing_potion")
                    || wi.item.template_key.starts_with("mana_potion")
                    || wi.item.template_key.contains("key")
                    || wi.item.template_key.contains("skull")
                    || wi.item.template_key.contains("note")
                    || wi.item.template_key.contains("cap")
                    || wi.item.template_key.contains("tooth");
                if is_useful && (wi.item.flags & (IF_TAKE | IF_MONEY)) != 0 {
                    coords.push((x, y));
                }
            }
        }
    }
    for (x, y) in coords {
        let _ = world.player_take_item(ch, x, y);
        if let Some(ci) = ch.citem.take() {
            if let Some(slot) = World::find_free_bag_slot(ch) {
                ch.inventory[slot] = Some(ci);
            } else {
                ch.citem = Some(ci);
            }
        }
    }
}

pub(super) fn fight_npc_to_end(
    agent: &mut Agent,
    world: &mut World,
    target_cn: u16,
    quests: &QuestCatalog,
    rates: &WorldRates,
) -> bool {
    let mut died = false;
    for _ in 0..120 {
        if !world.npc_by_cn(target_cn).map(|n| n.is_alive()).unwrap_or(false) {
            break;
        }
        agent.tick += 16;
        drink_potion_if_low(&mut agent.ch, world);
        let mut kills = Vec::new();

        if agent.ch.class_id == 2 {
            if agent.bless.is_none() && agent.ch.mana >= 2 {
                let _ = world.cast_spell(
                    &mut agent.ch,
                    100,
                    SpellCast::Bless,
                    rates,
                    agent.tick,
                    &mut agent.bless,
                );
            }
            if agent.ch.hp * 2 < agent.ch.max_hp && agent.ch.mana >= 2 {
                let _ = world.cast_spell(
                    &mut agent.ch,
                    100,
                    SpellCast::Heal,
                    rates,
                    agent.tick,
                    &mut agent.bless,
                );
            } else if agent.ch.mana >= 3 {
                let sp = if (agent.tick / 16).is_multiple_of(2) {
                    SpellCast::Fireball { x: 0, y: 0, target_cn: Some(target_cn) }
                } else {
                    SpellCast::Ball { x: 0, y: 0, target_cn: Some(target_cn) }
                };
                let (_, _, ks) =
                    world.cast_spell(&mut agent.ch, 100, sp, rates, agent.tick, &mut agent.bless);
                kills.extend(ks);
            } else {
                let (_, _, ks) = world.player_melee_attack(
                    &mut agent.ch,
                    100,
                    target_cn,
                    &mut agent.rage,
                    rates,
                    agent.tick,
                );
                kills.extend(ks);
            }
        } else {
            let (_, _, ks) = world.player_melee_attack(
                &mut agent.ch,
                100,
                target_cn,
                &mut agent.rage,
                rates,
                agent.tick,
            );
            kills.extend(ks);
        }

        let evs = world.tick_npcs(agent.tick, &[(100, agent.ch.x, agent.ch.y)]);
        for ev in evs {
            if ev.player_cn == 100 {
                let _ = World::apply_npc_attack(&mut agent.ch, ev.dmg);
                if agent.ch.hp == 0 {
                    died = true;
                    agent.deaths += 1;
                    agent.ch.hp = agent.ch.max_hp;
                    agent.ch.mana = agent.ch.max_mana;
                    agent.ch.endurance = agent.ch.max_endurance;
                    break;
                }
            }
        }
        for (kname, ktpl) in kills {
            agent.kills += 1;
            let cid = agent.ch.id;
            for (qid, _, np, _, _) in quests.on_npc_killed(&kname, &ktpl, |id| {
                agent.store.get_quest_progress(cid, id).unwrap_or((QuestState::NotStarted, 0))
            }) {
                let _ = agent.store.set_quest_progress(cid, &qid, QuestState::Active, np);
            }
        }
        if died {
            break;
        }
        // Rest/regen between exchanges.
        agent.ch.hp = (agent.ch.hp + 3).min(agent.ch.max_hp);
        agent.ch.mana = (agent.ch.mana + 3).min(agent.ch.max_mana);
    }
    pick_adjacent_loot(world, &mut agent.ch);
    raise_affordable_skills(&mut agent.ch, rates);
    !died
}

pub(super) fn find_npc_pos(world: &World, name: &str) -> Option<(i32, i32)> {
    world
        .npcs
        .iter()
        .find(|n| !n.is_hostile && n.name.eq_ignore_ascii_case(name))
        .or_else(|| world.npcs.iter().find(|n| n.name.eq_ignore_ascii_case(name)))
        .map(|n| (n.x, n.y))
}

pub(super) fn say_quest(
    agent: &mut Agent,
    world: &World,
    quests: &QuestCatalog,
    rates: &WorldRates,
    text: &str,
) -> Option<QuestOutcome> {
    let cid = agent.ch.id;
    let out = quests.handle_speech(
        text,
        agent.ch.level,
        &agent.flags,
        rates,
        |npc| world.find_nearby_quest_npc(agent.ch.x, agent.ch.y, npc, 10),
        |qid| agent.store.get_quest_progress(cid, qid).unwrap_or((QuestState::NotStarted, 0)),
    )?;
    match &out {
        QuestOutcome::Started { quest_id, start_items, .. } => {
            let _ = agent.store.set_quest_progress(cid, quest_id, QuestState::Active, 0);
            for k in start_items {
                if !player_has_item(&agent.ch, k, 0) {
                    if let Some(tpl) = world.templates.items.get(k) {
                        if let Some(slot) = World::find_free_bag_slot(&agent.ch) {
                            agent.ch.inventory[slot] = Some(ItemInstance::from_template(tpl));
                        }
                    }
                }
            }
        }
        QuestOutcome::Completed {
            quest_id,
            exp_awarded,
            gold_awarded,
            grants_flags,
            reward_items,
            ..
        } => {
            let _ = agent.store.set_quest_state(cid, quest_id, QuestState::Completed);
            for f in grants_flags {
                agent.flags.insert(f.clone());
            }
            agent.ch.exp = agent.ch.exp.saturating_add(*exp_awarded);
            agent.ch.gold = agent.ch.gold.saturating_add(*gold_awarded);
            for k in reward_items {
                if let Some(tpl) = world.templates.items.get(k) {
                    if let Some(slot) = World::find_free_bag_slot(&agent.ch) {
                        agent.ch.inventory[slot] = Some(ItemInstance::from_template(tpl));
                    }
                }
            }
            World::recalc_char_stats(&mut agent.ch, rates, 0);
            raise_affordable_skills(&mut agent.ch, rates);
            agent.completed.push(quest_id.clone());
        }
        _ => {}
    }
    Some(out)
}

pub(super) fn give_quest_item(
    agent: &mut Agent,
    world: &World,
    npc_name: &str,
    want_key: &str,
    want_id: u32,
    quests: &QuestCatalog,
    rates: &WorldRates,
) -> bool {
    if !take_item_for_give(&mut agent.ch, want_key, want_id) {
        return false;
    }
    let Some(item) = agent.ch.citem.clone() else { return false };
    let cid = agent.ch.id;
    let Some(QuestOutcome::Completed {
        quest_id,
        exp_awarded,
        gold_awarded,
        grants_flags,
        reward_items,
        ..
    }) = quests.handle_item_turnin(npc_name, &item, rates, |qid| {
        agent.store.get_quest_state(cid, qid).unwrap_or(QuestState::NotStarted)
    })
    else {
        return false;
    };
    agent.ch.citem = None;
    let _ = agent.store.set_quest_state(cid, &quest_id, QuestState::Completed);
    for f in grants_flags {
        agent.flags.insert(f);
    }
    agent.ch.exp = agent.ch.exp.saturating_add(exp_awarded);
    agent.ch.gold = agent.ch.gold.saturating_add(gold_awarded);
    for k in reward_items {
        if let Some(tpl) = world.templates.items.get(&k) {
            if let Some(slot) = World::find_free_bag_slot(&agent.ch) {
                agent.ch.inventory[slot] = Some(ItemInstance::from_template(tpl));
            }
        }
    }
    World::recalc_char_stats(&mut agent.ch, rates, 0);
    raise_affordable_skills(&mut agent.ch, rates);
    agent.completed.push(quest_id);
    true
}

pub(super) fn hunt_item_from_npc(
    agent: &mut Agent,
    world: &mut World,
    item_key: &str,
    item_id: u32,
    quests: &QuestCatalog,
    rates: &WorldRates,
) -> bool {
    if player_has_item(&agent.ch, item_key, item_id) {
        return true;
    }
    let candidates: Vec<(u16, i32, i32)> = world
        .npcs
        .iter()
        .filter(|n| n.loot_templates.iter().any(|l| l.eq_ignore_ascii_case(item_key)))
        .map(|n| (n.cn, n.x, n.y))
        .collect();
    for (cn, nx, ny) in candidates {
        // Respawn NPC if it was killed in an earlier step and hasn't come back yet.
        if let Some(idx) = world.npc_idx_by_cn(cn) {
            if !world.npcs[idx].is_alive() {
                continue;
            }
        }
        if walk_with_portals(agent, world, (nx, ny), 1, quests, rates) {
            for _ in 0..3 {
                if !world.npc_by_cn(cn).map(|n| n.is_alive()).unwrap_or(false) {
                    break;
                }
                let _ = fight_npc_to_end(agent, world, cn, quests, rates);
            }
            if player_has_item(&agent.ch, item_key, item_id) {
                return true;
            }
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
pub(super) fn do_turnin_quest(
    agent: &mut Agent,
    world: &mut World,
    quest_id: &str,
    giver: &str,
    trigger: &str,
    turnin_npc: &str,
    item_key: &str,
    item_id: u32,
    prereq_loot: &[(&str, u32)],
    chest_pos: Option<(i32, i32)>,
    quests: &QuestCatalog,
    rates: &WorldRates,
) {
    let Some(gp) = find_npc_pos(world, giver) else {
        agent.blockers.push(format!("{quest_id}: giver {giver} missing"));
        return;
    };
    if !walk_with_portals(agent, world, gp, 1, quests, rates)
        && !walk_with_portals(agent, world, gp, 2, quests, rates)
    {
        agent.blockers.push(format!("{quest_id}: cannot walk to giver {giver}"));
        return;
    }
    let _ = say_quest(agent, world, quests, rates, trigger);

    // Retry prerequisite keys in passes so dungeon key order (e.g. key1 -> key3 -> key2) works organically.
    let mut pending: Vec<(&str, u32)> = prereq_loot.to_vec();
    for _ in 0..=pending.len() {
        let before = pending.len();
        pending.retain(|&(pkey, pid)| !hunt_item_from_npc(agent, world, pkey, pid, quests, rates));
        if pending.is_empty() || pending.len() == before {
            break;
        }
    }
    for (pkey, _) in pending {
        agent.blockers.push(format!("{quest_id}: failed to loot prerequisite key {pkey}"));
    }
    if let Some(cpos) = chest_pos {
        if walk_with_portals(agent, world, cpos, 2, quests, rates) {
            agent.tick += 10;
            let _ = world.use_world_item(&mut agent.ch, cpos.0, cpos.1, rates, agent.tick);
        } else {
            agent.blockers.push(format!("{quest_id}: cannot reach chest {cpos:?}"));
            return;
        }
    } else if !hunt_item_from_npc(agent, world, item_key, item_id, quests, rates) {
        agent.blockers.push(format!("{quest_id}: cannot loot {item_key}"));
        return;
    }

    let Some(tp) = find_npc_pos(world, turnin_npc) else {
        agent.blockers.push(format!("{quest_id}: turnin {turnin_npc} missing"));
        return;
    };
    if !walk_with_portals(agent, world, tp, 1, quests, rates)
        && !walk_with_portals(agent, world, tp, 2, quests, rates)
    {
        agent.blockers.push(format!("{quest_id}: cannot walk to turnin {turnin_npc}"));
        return;
    }
    if !give_quest_item(agent, world, turnin_npc, item_key, item_id, quests, rates) {
        agent.blockers.push(format!("{quest_id}: turnin of {item_key} to {turnin_npc} failed"));
    }
}
