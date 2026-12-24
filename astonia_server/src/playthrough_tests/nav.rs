//! Intra-zone and cross-zone navigation, door opening, lever pulling, and key hunting.

use super::*;

/// Walk purely tile-by-tile within the current connected component (opening doors we have keys for).
pub(super) fn walk_direct(
    agent: &mut Agent,
    world: &mut World,
    goal: (i32, i32),
    stop_dist: i32,
    quests: &QuestCatalog,
    rates: &WorldRates,
    max_steps: usize,
) -> bool {
    for _ in 0..max_steps {
        let dist = (agent.ch.x - goal.0).abs().max((agent.ch.y - goal.1).abs());
        if dist <= stop_dist {
            return true;
        }
        pick_adjacent_loot(world, &mut agent.ch);
        let next =
            world.map.find_next_step((agent.ch.x, agent.ch.y), goal, stop_dist, 65536, |x, y| {
                if let Some(wi) = world.items.get(&(x, y)) {
                    if (wi.item.flags & IF_MOVEBLOCK) != 0 && !wi.is_door_open {
                        if wi.item.driver == 2 || (wi.item.flags & IF_DOOR) != 0 {
                            if wi.item.drdata.len() >= 5 {
                                let key_id = u32::from_le_bytes([
                                    wi.item.drdata[1],
                                    wi.item.drdata[2],
                                    wi.item.drdata[3],
                                    wi.item.drdata[4],
                                ]);
                                if key_id != 0 && !World::has_key(&agent.ch, key_id) {
                                    return true;
                                }
                            }
                            return false;
                        }
                        return true;
                    }
                }
                if let Some(&idx) = world.npc_pos.get(&(x, y)) {
                    if world.npcs[idx].is_alive() && !world.npcs[idx].is_hostile {
                        return true;
                    }
                }
                false
            });
        let Some((nx, ny)) = next else {
            return false;
        };
        if let Some(wi) = world.items.get(&(nx, ny)) {
            if (wi.item.driver == 2 || (wi.item.flags & IF_DOOR) != 0) && !wi.is_door_open {
                agent.tick += 6;
                let _ = world.use_world_item(&mut agent.ch, nx, ny, rates, agent.tick);
                let opened = world.items.get(&(nx, ny)).map(|w| w.is_door_open).unwrap_or(false);
                if !opened {
                    return false;
                }
            }
        }
        if let Some(&idx) = world.npc_pos.get(&(nx, ny)) {
            if world.npcs[idx].is_alive() && world.npcs[idx].is_hostile {
                let ncn = world.npcs[idx].cn;
                let _ = fight_npc_to_end(agent, world, ncn, quests, rates);
                continue;
            }
        }
        agent.ch.x = nx;
        agent.ch.y = ny;
        agent.tick += 10;
        agent.steps += 1;
    }
    false
}

/// Reachable tile flood-fill within the current zone, respecting locked doors we lack keys for.
pub(super) fn reachable_region(
    world: &World,
    ch: &CharacterRecord,
    start: (i32, i32),
) -> HashSet<(i32, i32)> {
    let mut visited = HashSet::new();
    let mut q = VecDeque::new();
    visited.insert(start);
    q.push_back(start);
    while let Some((x, y)) = q.pop_front() {
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let nx = x + dx;
            let ny = y + dy;
            if nx < 0 || ny < 0 || nx >= 256 || ny >= 256 || visited.contains(&(nx, ny)) {
                continue;
            }
            if world.map.is_blocked(nx, ny) {
                continue;
            }
            if let Some(wi) = world.items.get(&(nx, ny)) {
                if (wi.item.flags & IF_MOVEBLOCK) != 0 && !wi.is_door_open {
                    if wi.item.driver == 2 || (wi.item.flags & IF_DOOR) != 0 {
                        if wi.item.drdata.len() >= 5 {
                            let key_id = u32::from_le_bytes([
                                wi.item.drdata[1],
                                wi.item.drdata[2],
                                wi.item.drdata[3],
                                wi.item.drdata[4],
                            ]);
                            if key_id != 0 && !World::has_key(ch, key_id) {
                                continue;
                            }
                        }
                    } else {
                        continue;
                    }
                }
            }
            visited.insert((nx, ny));
            q.push_back((nx, ny));
        }
    }
    visited
}

/// Walk to `(goal, stop_dist)` inside the current zone using ONLY real walking and intra-zone
/// `driver = 10` portals (stairs/holes/doors). Never teleports arbitrarily!
pub(super) fn walk_with_portals(
    agent: &mut Agent,
    world: &mut World,
    goal: (i32, i32),
    stop_dist: i32,
    quests: &QuestCatalog,
    rates: &WorldRates,
) -> bool {
    // Fast path: if direct A* can already reach `goal`, skip the full-map flood fill.
    if walk_direct(agent, world, goal, stop_dist, quests, rates, 1200) {
        return true;
    }
    let area = agent.ch.area_id;
    let start = (agent.ch.x, agent.ch.y);
    let r0 = reachable_region(world, &agent.ch, start);
    if r0.iter().any(|&(x, y)| (x - goal.0).abs().max((y - goal.1).abs()) <= stop_dist) {
        return false;
    }

    // Collect intra-zone portals (driver == 10 leading to same area or area == 0).
    let portals: Vec<((i32, i32), (i32, i32))> = world
        .items
        .iter()
        .filter_map(|(&pos, wi)| {
            if wi.item.driver == 10 && wi.item.drdata.len() >= 4 {
                let tx = u16::from_le_bytes([wi.item.drdata[0], wi.item.drdata[1]]) as i32;
                let ty = u16::from_le_bytes([wi.item.drdata[2], wi.item.drdata[3]]) as i32;
                let dst_area = if wi.item.drdata.len() >= 6 {
                    u16::from_le_bytes([wi.item.drdata[4], wi.item.drdata[5]])
                } else {
                    0
                };
                if (dst_area == 0 || dst_area == area)
                    && (1..255).contains(&tx)
                    && (1..255).contains(&ty)
                {
                    return Some((pos, (tx, ty)));
                }
            }
            None
        })
        .collect();

    // BFS over portal hops: each state is (entry_pos, path_of_portal_clicks).
    let mut seen_regions: Vec<HashSet<(i32, i32)>> = vec![r0.clone()];
    type PortalState = (HashSet<(i32, i32)>, Vec<(i32, i32)>);
    let mut queue: VecDeque<PortalState> = VecDeque::new();
    queue.push_back((r0, Vec::new()));

    let mut found_path: Option<Vec<(i32, i32)>> = None;
    while let Some((region, path)) = queue.pop_front() {
        if path.len() >= 6 {
            continue;
        }
        for &(ppos, dst) in &portals {
            // Can we stand adjacent to or on ppos?
            let can_use = [(-1, 0), (1, 0), (0, -1), (0, 1), (0, 0)]
                .iter()
                .any(|&(dx, dy)| region.contains(&(ppos.0 + dx, ppos.1 + dy)));
            if !can_use {
                continue;
            }
            if seen_regions.iter().any(|sr| sr.contains(&dst)) {
                continue;
            }
            let next_region = reachable_region(world, &agent.ch, dst);
            let mut next_path = path.clone();
            next_path.push(ppos);
            if next_region
                .iter()
                .any(|&(x, y)| (x - goal.0).abs().max((y - goal.1).abs()) <= stop_dist)
            {
                found_path = Some(next_path);
                break;
            }
            seen_regions.push(next_region.clone());
            queue.push_back((next_region, next_path));
        }
        if found_path.is_some() {
            break;
        }
    }

    let Some(hops) = found_path else {
        return false;
    };
    for ppos in hops {
        if !walk_direct(agent, world, ppos, 1, quests, rates, 1200) {
            return false;
        }
        agent.tick += 6;
        match world.use_world_item(&mut agent.ch, ppos.0, ppos.1, rates, agent.tick) {
            WorldUseOutcome::Teleport { x, y, .. } => {
                agent.ch.x = x;
                agent.ch.y = y;
                agent.portals_used += 1;
            }
            _ => match world.trigger_step_action(ppos.0, ppos.1, agent.tick) {
                Some(crate::world::StepActionOutcome::Teleport { x, y, .. }) => {
                    agent.ch.x = x;
                    agent.ch.y = y;
                    agent.portals_used += 1;
                }
                _ => return false,
            },
        }
    }
    walk_direct(agent, world, goal, stop_dist, quests, rates, 1200)
}

pub(super) fn cross_zone_portal(
    agent: &mut Agent,
    zones: &mut ZoneManager,
    from_area: u16,
    to_area: u16,
    quests: &QuestCatalog,
    rates: &WorldRates,
) -> bool {
    let portals: Vec<(i32, i32)> = {
        let w = zones.zone(from_area).unwrap();
        w.items
            .iter()
            .filter(|(_, wi)| {
                wi.item.driver == 10
                    && wi.item.drdata.len() >= 6
                    && u16::from_le_bytes([wi.item.drdata[4], wi.item.drdata[5]]) == to_area
            })
            .map(|(&pos, _)| pos)
            .collect()
    };
    if portals.is_empty() {
        agent.blockers.push(format!("missing portal {from_area}->{to_area}"));
        return false;
    }
    let w = zones.zone_mut(from_area).unwrap();
    for ppos in portals {
        if !walk_with_portals(agent, w, ppos, 1, quests, rates) {
            continue;
        }
        agent.tick += 6;
        let out = w.use_world_item(&mut agent.ch, ppos.0, ppos.1, rates, agent.tick);
        if let WorldUseOutcome::Teleport { area, x, y, .. } = out {
            if area == to_area {
                agent.ch.area_id = area;
                agent.ch.x = x;
                agent.ch.y = y;
                agent.portals_used += 1;
                return true;
            }
        }
    }
    agent.blockers.push(format!("cannot reach any portal {from_area}->{to_area}"));
    false
}

pub(super) fn use_named_portal(
    agent: &mut Agent,
    zones: &mut ZoneManager,
    from_area: u16,
    portal_template: &str,
    to_area: u16,
    quests: &QuestCatalog,
    rates: &WorldRates,
) -> bool {
    let ppos = {
        let w = zones.zone(from_area).unwrap();
        w.items.iter().find(|(_, wi)| wi.item.template_key == portal_template).map(|(&pos, _)| pos)
    };
    let Some(pos) = ppos else {
        agent.blockers.push(format!("missing portal {portal_template} in zone {from_area}"));
        return false;
    };
    let w = zones.zone_mut(from_area).unwrap();
    if !walk_with_portals(agent, w, pos, 1, quests, rates) {
        agent.blockers.push(format!("cannot walk to {portal_template} at {pos:?}"));
        return false;
    }
    agent.tick += 6;
    match w.use_world_item(&mut agent.ch, pos.0, pos.1, rates, agent.tick) {
        WorldUseOutcome::Teleport { area, x, y, .. } if area == to_area => {
            agent.ch.area_id = area;
            agent.ch.x = x;
            agent.ch.y = y;
            agent.portals_used += 1;
            true
        }
        other => {
            agent.blockers.push(format!("portal {portal_template} returned {other:?}"));
            false
        }
    }
}

pub(super) fn missing_key_doors(
    world: &World,
    ch: &CharacterRecord,
    region: &HashSet<(i32, i32)>,
) -> Vec<String> {
    let mut out = Vec::new();
    for (&(x, y), wi) in &world.items {
        if (wi.item.driver == 2 || (wi.item.flags & IF_DOOR) != 0)
            && !wi.is_door_open
            && wi.item.drdata.len() >= 5
        {
            let adj = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                .iter()
                .any(|&(dx, dy)| region.contains(&(x + dx, y + dy)));
            if !adj {
                continue;
            }
            let key_id = u32::from_le_bytes([
                wi.item.drdata[1],
                wi.item.drdata[2],
                wi.item.drdata[3],
                wi.item.drdata[4],
            ]);
            if key_id != 0 && !World::has_key(ch, key_id) {
                out.push(format!("{}@({x},{y})=0x{key_id:08x}", wi.item.template_key));
            }
        }
    }
    out.sort();
    out.truncate(4);
    out
}

pub(super) fn region_locked_key_ids(
    world: &World,
    ch: &CharacterRecord,
    region: &HashSet<(i32, i32)>,
) -> HashSet<u32> {
    let mut keys = HashSet::new();
    for (&(x, y), wi) in &world.items {
        let is_locked_door = (wi.item.driver == 2 || (wi.item.flags & IF_DOOR) != 0)
            && !wi.is_door_open
            && wi.item.drdata.len() >= 5;
        let is_locked_chest = wi.item.driver == 5 && wi.item.drdata.len() >= 5;
        if is_locked_door || is_locked_chest {
            let adj = [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)]
                .iter()
                .any(|&(dx, dy)| region.contains(&(x + dx, y + dy)));
            if !adj {
                continue;
            }
            let key_id = u32::from_le_bytes([
                wi.item.drdata[1],
                wi.item.drdata[2],
                wi.item.drdata[3],
                wi.item.drdata[4],
            ]);
            if key_id != 0 && !World::has_key(ch, key_id) {
                keys.insert(key_id);
            }
        }
    }
    keys
}

/// Explore the zone organically like a real player: pull reachable levers (`driver == 6`)
/// and defeat reachable hostile key-bearers for any closed door blocking further progress.
pub(super) fn unlock_reachable_keys_and_levers(
    agent: &mut Agent,
    world: &mut World,
    quests: &QuestCatalog,
    rates: &WorldRates,
) -> usize {
    let mut progress = 0usize;
    let mut pulled_levers = HashSet::new();
    for _ in 0..8 {
        let mut round_gain = 0usize;
        let region = reachable_region(world, &agent.ch, (agent.ch.x, agent.ch.y));

        // 1. Pull any reachable unpulled levers (`driver == 6`).
        let levers: Vec<(i32, i32)> = world
            .items
            .iter()
            .filter_map(|(&pos, wi)| {
                if wi.item.driver == 6
                    && !pulled_levers.contains(&pos)
                    && [(-1, 0), (1, 0), (0, -1), (0, 1), (0, 0)]
                        .iter()
                        .any(|&(dx, dy)| region.contains(&(pos.0 + dx, pos.1 + dy)))
                {
                    Some(pos)
                } else {
                    None
                }
            })
            .collect();
        for lpos in levers {
            if walk_direct(agent, world, lpos, 1, quests, rates, 1200) {
                agent.tick += 6;
                let _ = world.use_world_item(&mut agent.ch, lpos.0, lpos.1, rates, agent.tick);
                pulled_levers.insert(lpos);
                round_gain += 1;
            }
        }

        // 2. Defeat any reachable hostile NPC carrying a key needed by a nearby locked door
        // (including across intra-zone portals such as trap rooms / dungeons and 3-part key pieces).
        let portals: Vec<((i32, i32), (i32, i32))> = world
            .items
            .iter()
            .filter_map(|(&pos, wi)| {
                if wi.item.driver == 10 && wi.item.drdata.len() >= 4 {
                    let tx = u16::from_le_bytes([wi.item.drdata[0], wi.item.drdata[1]]) as i32;
                    let ty = u16::from_le_bytes([wi.item.drdata[2], wi.item.drdata[3]]) as i32;
                    let dst = if wi.item.drdata.len() >= 6 {
                        u16::from_le_bytes([wi.item.drdata[4], wi.item.drdata[5]])
                    } else {
                        0
                    };
                    if (dst == 0 || dst == agent.ch.area_id)
                        && (1..255).contains(&tx)
                        && (1..255).contains(&ty)
                    {
                        return Some((pos, (tx, ty)));
                    }
                }
                None
            })
            .collect();
        let mut portal_union = region.clone();
        let mut q_regions: VecDeque<HashSet<(i32, i32)>> = VecDeque::new();
        q_regions.push_back(region.clone());
        let mut depth = 0usize;
        while let Some(r) = q_regions.pop_front() {
            if depth >= 24 {
                break;
            }
            depth += 1;
            for &(ppos, dst) in &portals {
                let adj = [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)]
                    .iter()
                    .any(|&(dx, dy)| r.contains(&(ppos.0 + dx, ppos.1 + dy)));
                if !adj || portal_union.contains(&dst) {
                    continue;
                }
                let nr = reachable_region(world, &agent.ch, dst);
                portal_union.extend(&nr);
                q_regions.push_back(nr);
            }
        }
        let needed_keys = region_locked_key_ids(world, &agent.ch, &portal_union);
        let mut needed_names: HashSet<String> = HashSet::new();
        for &kid in &needed_keys {
            let parts: &[&str] = match kid {
                0x0600_0010 => &["warr_bluekey1", "warr_bluekey2", "warr_bluekey3"],
                0x0600_0017 => &["warr_greenkey1", "warr_greenkey2", "warr_greenkey3"],
                0x0600_001E => &["warr_redkey1", "warr_redkey2", "warr_redkey3"],
                0x1300_0089 => &["Golem_key_part1", "Golem_key_part2", "Golem_key_part3"],
                _ => &[],
            };
            for &p in parts {
                needed_names.insert(p.to_ascii_lowercase());
            }
        }
        let key_mobs: Vec<(u16, i32, i32, u32, bool)> = world
            .npcs
            .iter()
            .filter(|n| n.is_alive() && n.is_hostile)
            .filter_map(|n| {
                let in_region = region.contains(&(n.x, n.y));
                let in_portal_zone = portal_union.contains(&(n.x, n.y));
                for lk in &n.loot_templates {
                    if let Some(tpl) = world.templates.items.get(lk) {
                        if tpl.id == 0 || player_has_item(&agent.ch, lk, tpl.id) {
                            continue;
                        }
                        let is_piece = needed_names.contains(&lk.to_ascii_lowercase());
                        if is_piece
                            || (in_portal_zone && needed_keys.contains(&tpl.id))
                            || (in_region && lk.to_ascii_lowercase().contains("key"))
                        {
                            return Some((n.cn, n.x, n.y, tpl.id, !in_region));
                        }
                    }
                }
                None
            })
            .collect();
        for (cn, mx, my, kid, via_portal) in key_mobs {
            if player_has_item(&agent.ch, "", kid) {
                continue;
            }
            let reached = if via_portal {
                walk_with_portals(agent, world, (mx, my), 1, quests, rates)
            } else {
                walk_direct(agent, world, (mx, my), 1, quests, rates, 1200)
            };
            if reached {
                let _ = fight_npc_to_end(agent, world, cn, quests, rates);
                if player_has_item(&agent.ch, "", kid) {
                    round_gain += 1;
                }
            }
        }

        progress += round_gain;
        if round_gain == 0 {
            break;
        }
    }
    progress
}

pub(super) fn walk_solving_doors(
    agent: &mut Agent,
    world: &mut World,
    goal: (i32, i32),
    stop_dist: i32,
    quests: &QuestCatalog,
    rates: &WorldRates,
) -> bool {
    if walk_with_portals(agent, world, goal, stop_dist, quests, rates) {
        return true;
    }
    for _ in 0..4 {
        let gained = unlock_reachable_keys_and_levers(agent, world, quests, rates);
        if walk_with_portals(agent, world, goal, stop_dist, quests, rates) {
            return true;
        }
        if gained == 0 {
            break;
        }
    }
    false
}
