//! Data-integrity check: every quest references real spawned NPCs and obtainable items.

use super::*;

#[test]
fn all_quests_reference_real_spawned_npcs_and_obtainable_items() {
    let (zones, quests) = load_all_zones_and_quests();
    let loaded = zones.loaded_zone_ids();
    assert!(loaded.len() >= 30, "expected >= 30 zones loaded, got {}", loaded.len());

    let mut spawned_npcs: HashMap<String, Vec<u16>> = HashMap::new();
    let mut spawned_hostiles: HashSet<String> = HashSet::new();
    let mut obtainable_keys: HashSet<String> = HashSet::new();
    let mut obtainable_ids: HashSet<u32> = HashSet::new();
    let mut all_item_keys: HashSet<String> = HashSet::new();

    for &area_id in &loaded {
        let w = zones.zone(area_id).unwrap();
        for k in w.templates.items.keys() {
            all_item_keys.insert(k.to_ascii_lowercase());
        }
        for npc in &w.npcs {
            assert!(
                !npc.name.contains("description="),
                "zone {area_id} NPC '{}' has malformed embedded description=",
                npc.name
            );
            spawned_npcs.entry(npc.name.to_ascii_lowercase()).or_default().push(area_id);
            if npc.is_hostile {
                spawned_hostiles.insert(npc.name.to_ascii_lowercase());
                spawned_hostiles.insert(npc.template_key.to_ascii_lowercase());
                for loot_key in &npc.loot_templates {
                    obtainable_keys.insert(loot_key.to_ascii_lowercase());
                    if let Some(tpl) = w.templates.items.get(loot_key) {
                        if tpl.id != 0 {
                            obtainable_ids.insert(tpl.id);
                        }
                    }
                }
            }
        }
        for wi in w.items.values() {
            if !wi.item.template_key.is_empty() {
                obtainable_keys.insert(wi.item.template_key.to_ascii_lowercase());
                if wi.item.id != 0 {
                    obtainable_ids.insert(wi.item.id);
                }
            }
            if wi.item.driver == 5 {
                if let Some(nr) = wi.chest_nr {
                    let tkey = format!("treasure_{nr}");
                    if let Some(tpl) = w.templates.items.get(&tkey) {
                        obtainable_keys.insert(tkey.to_ascii_lowercase());
                        if tpl.id != 0 {
                            obtainable_ids.insert(tpl.id);
                        }
                    }
                }
            }
            if wi.item.driver == 129 {
                let pkey =
                    wi.item.template_key.strip_suffix("_plant").unwrap_or(&wi.item.template_key);
                if let Some(tpl) = w.templates.items.get(pkey) {
                    obtainable_keys.insert(pkey.to_ascii_lowercase());
                    if tpl.id != 0 {
                        obtainable_ids.insert(tpl.id);
                    }
                }
            }
        }
    }

    for q in &quests.quests {
        for k in q.start_items.iter().chain(q.reward_items.iter()) {
            obtainable_keys.insert(k.to_ascii_lowercase());
        }
    }

    let mut seen_ids = HashSet::new();
    let mut seen_slots: HashMap<usize, String> = HashMap::new();
    let mut issues = Vec::new();

    for q in &quests.quests {
        if !seen_ids.insert(q.id.clone()) {
            issues.push(format!("[{}] duplicate quest id", q.id));
        }
        if let Some(slot) = q.questlog_index {
            if let Some(prev) = seen_slots.insert(slot, q.id.clone()) {
                issues.push(format!("[{}] questlog_index {} collides with [{}]", q.id, slot, prev));
            }
        }
        if !spawned_npcs.contains_key(&q.npc.to_ascii_lowercase()) {
            issues.push(format!("[{}] giver NPC '{}' is NOT spawned in any zone", q.id, q.npc));
        }
        if let Some(ref tnpc) = q.turnin_npc {
            if !spawned_npcs.contains_key(&tnpc.to_ascii_lowercase()) {
                issues.push(format!("[{}] turnin_npc '{}' is NOT spawned in any zone", q.id, tnpc));
            }
        }
        if q.target_kills > 0 {
            let tgt = q.target_npc.as_deref().unwrap_or("");
            let tgt_low = tgt.to_ascii_lowercase();
            let found = spawned_hostiles.iter().any(|h| h.contains(&tgt_low));
            if !found {
                issues.push(format!(
                    "[{}] target_npc '{}' matches NO spawned hostile NPC",
                    q.id, tgt
                ));
            }
        }
        for k in q.start_items.iter().chain(q.reward_items.iter()) {
            if !all_item_keys.contains(&k.to_ascii_lowercase()) {
                issues.push(format!("[{}] item '{}' missing from templates", q.id, k));
            }
        }
        if q.turnin_item.is_some() || q.turnin_item_id.is_some() {
            let by_key = q
                .turnin_item
                .as_deref()
                .map(|k| obtainable_keys.contains(&k.to_ascii_lowercase()))
                .unwrap_or(false);
            let by_id = q.turnin_item_id.map(|id| obtainable_ids.contains(&id)).unwrap_or(false);
            if !by_key && !by_id {
                issues.push(format!(
                    "[{}] turnin item {:?} (id={:?}) is NOT obtainable from any spawned NPC/chest/map",
                    q.id, q.turnin_item, q.turnin_item_id
                ));
            }
        }
    }

    if !issues.is_empty() {
        panic!("Quest integrity failures ({}):\n  - {}", issues.len(), issues.join("\n  - "));
    }
}
