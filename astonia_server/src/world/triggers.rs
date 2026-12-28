//! Door switches, step actions, ball traps, world item expiry, and key checks.

use super::*;
impl World {
    pub fn open_door_at(&mut self, tx: i32, ty: i32, tick: u32) -> bool {
        let Some(wi) = self.items.get_mut(&(tx, ty)) else {
            return false;
        };
        let is_doorlike = matches!(
            wi.item.driver,
            2 | 9
                | 31
                | 38
                | 41
                | 47
                | 58
                | 62
                | 70
                | 79
                | 81
                | 92
                | 119
                | 122
                | 125
                | 134
                | 137
                | 144
                | 187
                | 188
                | 190
        ) || (wi.item.flags & IF_DOOR) != 0
            || ((wi.item.flags & IF_MOVEBLOCK) != 0 && (wi.item.flags & IF_TAKE) == 0);
        if !is_doorlike {
            return false;
        }
        if wi.is_door_open && (wi.item.flags & IF_MOVEBLOCK) == 0 {
            return false;
        }
        wi.is_door_open = true;
        wi.item.sprite = wi.closed_sprite.saturating_add(1);
        wi.item.flags &= !(IF_MOVEBLOCK | IF_SIGHTBLOCK);
        wi.auto_close_at_tick = Some(tick + 20 * TICKS);
        self.mark_items_dirty();
        true
    }

    pub(super) fn open_nearest_closed_door(
        &mut self,
        cx: i32,
        cy: i32,
        radius: i32,
        tick: u32,
    ) -> bool {
        let target = self
            .items
            .iter()
            .filter(|&(&(ix, iy), wi)| {
                (ix != cx || iy != cy)
                    && (ix - cx).abs().max((iy - cy).abs()) <= radius
                    && !wi.is_door_open
                    && (matches!(
                        wi.item.driver,
                        2 | 9
                            | 31
                            | 38
                            | 41
                            | 47
                            | 58
                            | 62
                            | 70
                            | 79
                            | 81
                            | 92
                            | 122
                            | 125
                            | 134
                            | 137
                            | 144
                            | 187
                            | 188
                            | 190
                    ) || (wi.item.flags & IF_DOOR) != 0)
            })
            .min_by_key(|&(&(ix, iy), _)| (ix - cx).abs().max((iy - cy).abs()))
            .map(|(&pos, _)| pos);
        if let Some((tx, ty)) = target { self.open_door_at(tx, ty, tick) } else { false }
    }

    /// Returns whether this zone contains any `driver == 30` Pentagram Quest items.
    pub fn has_pentagrams(&self) -> bool {
        self.items.values().any(|wi| wi.item.driver == 30)
    }

    /// Find the pentagram `floor_id` nearest to `(x, y)` (for initial HUD sync on zone entry).
    pub fn nearest_pent_floor(&self, x: i32, y: i32) -> Option<u8> {
        self.items
            .iter()
            .filter(|(_, wi)| wi.item.driver == 30)
            .min_by_key(|&(&(ix, iy), _)| (ix - x).abs().max((iy - y).abs()))
            .map(|(_, wi)| wi.item.drdata.first().copied().unwrap_or(1))
    }

    /// Build client `SV_TEXT` lines (`#3..#4` with leading color digit) for `display_pents()`.
    pub fn pent_hud_lines(&self, floor_id: u8, char_id: i64) -> Vec<String> {
        let total = self
            .items
            .values()
            .filter(|wi| {
                wi.item.driver == 30 && wi.item.drdata.first().copied().unwrap_or(1) == floor_id
            })
            .count() as u32;
        if total == 0 {
            return vec!["#3".into()];
        }
        let tier = (floor_id.saturating_sub(1) % 16) as u32 + 1;
        let (active, target, mine, solved) = if let Some(st) = self.pent_floors.get(&floor_id) {
            (
                st.active_count,
                st.target_count.max(1),
                st.player_touches.get(&char_id).copied().unwrap_or(0),
                st.solved_count,
            )
        } else {
            (0, total.clamp(1, 12), 0, 0)
        };
        vec![
            format!("#32Pentagram Lv.{tier}: {active}/{target}"),
            format!("#40Your Touches: {mine}  Solved: {solved}"),
        ]
    }

    /// Trigger an `IF_STEPACTION` floor item when a player steps onto `(x, y)`.
    pub fn trigger_step_action(&mut self, x: i32, y: i32, tick: u32) -> Option<StepActionOutcome> {
        let (flags, driver, drdata) = {
            let wi = self.items.get(&(x, y))?;
            (wi.item.flags, wi.item.driver, wi.item.drdata.clone())
        };
        if (flags & IF_STEPACTION) == 0 {
            return None;
        }
        if driver == 6 && drdata.len() >= 2 {
            let tx = drdata[0] as i32;
            let ty = drdata[1] as i32;
            let opened = if tx == 0 && ty == 0 {
                self.open_nearest_closed_door(x, y, 8, tick)
            } else {
                self.open_door_at(tx, ty, tick)
            };
            if opened {
                return Some(StepActionOutcome::Message(
                    "You hear a heavy mechanism click open nearby.".into(),
                ));
            }
            if (1..255).contains(&tx) && (1..255).contains(&ty) && !self.map.is_blocked(tx, ty) {
                return Some(StepActionOutcome::Teleport { area: 0, x: tx, y: ty });
            }
            return None;
        }
        // Below Aston 2 Floor Spike Traps (`driver == 121`, `drdata[2]` = power)
        if driver == 121 {
            let power = drdata.get(2).copied().unwrap_or(20) as i32;
            let dmg = (power / 2).clamp(6, 40);
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                wi.item.sprite = wi.closed_sprite.saturating_add(1);
                wi.respawn_at_tick = Some(tick + TICKS);
                self.mark_items_dirty();
            }
            return Some(StepActionOutcome::Damage {
                dmg,
                msg: "Razor spikes spring from the floor!".into(),
            });
        }
        // Exkordon color-tile step puzzle (`driver == 86`): pulses and opens nearby sealed doors.
        if driver == 86 {
            self.spawn_tile_effect(x, y, &[CEF_PULSE, tick as i32], tick + TICKS / 2);
            if self.open_nearest_closed_door(x, y, 12, tick) {
                return Some(StepActionOutcome::Message(
                    "The colored floor tile chimes and a nearby seal slides open!".into(),
                ));
            }
            return None;
        }
        // Ice Palace Freak Doors (`driver == 58`) & Yendor Trapdoors (`driver == 70`)
        if driver == 58 || driver == 70 {
            if self.open_door_at(x, y, tick) {
                let msg = if driver == 70 {
                    "The concealed trapdoor creaks open beneath your boots!"
                } else {
                    "The enchanted ice gate swings open before you."
                };
                return Some(StepActionOutcome::Message(msg.into()));
            }
            return None;
        }
        // Labyrinth Demon Traps (`driver == 195`, `drdata[0] == 1` warn, `2` lethal flare)
        if driver == 195 {
            let mode = drdata.first().copied().unwrap_or(1);
            self.spawn_tile_effect(x, y, &[CEF_EXPLODE, tick as i32, 50450], tick + TICKS / 2);
            if mode >= 2 {
                return Some(StepActionOutcome::Damage {
                    dmg: 35,
                    msg: "A demonic rune erupts in hellfire beneath your feet!".into(),
                });
            }
            return Some(StepActionOutcome::Message(
                "\u{00B0}c3Warning: demonic runes flicker underfoot — tread carefully!".into(),
            ));
        }
        if driver == 10 && drdata.len() >= 4 {
            let tx = u16::from_le_bytes([drdata[0], drdata[1]]) as i32;
            let ty = u16::from_le_bytes([drdata[2], drdata[3]]) as i32;
            let area =
                if drdata.len() >= 6 { u16::from_le_bytes([drdata[4], drdata[5]]) } else { 0 };
            if (1..255).contains(&tx) && (1..255).contains(&ty) {
                return Some(StepActionOutcome::Teleport { area, x: tx, y: ty });
            }
        }
        None
    }

    /// Periodically fire `driver == 3` ball traps, `driver == 15` fireball traps, and
    /// `driver == 145` Caligar gargoyle flame heads at players standing along their firing line.
    /// Returns `(player_cn, damage)` pairs for hits.
    pub fn tick_balltraps(&mut self, tick: u32, targets: &[(u16, i32, i32)]) -> Vec<(u16, i32)> {
        if targets.is_empty() {
            return Vec::new();
        }
        self.ensure_item_indices();
        if self.balltrap_positions.is_empty() {
            return Vec::new();
        }
        let mut trap_hits: Vec<(u16, i32, i32, i32)> = Vec::new();
        for &(ix, iy) in &self.balltrap_positions {
            let Some(wi) = self.items.get(&(ix, iy)) else {
                continue;
            };
            if matches!(wi.item.driver, 15 | 145) {
                let range = if wi.item.driver == 145 { 5 } else { 6 };
                let power = if wi.item.driver == 145 { 28 } else { 22 };
                for &(cn, px, py) in targets {
                    let adx = (px - ix).abs();
                    let ady = (py - iy).abs();
                    if (adx == 0 || ady == 0) && adx.max(ady) > 0 && adx.max(ady) <= range {
                        trap_hits.push((cn, px, py, power));
                        break;
                    }
                }
                continue;
            }
            if wi.item.driver != 3 || wi.item.drdata.len() < 3 {
                continue;
            }
            let dx = wi.item.drdata[0] as i32 - 128;
            let dy = wi.item.drdata[1] as i32 - 128;
            if dx == 0 && dy == 0 {
                continue;
            }
            let power = (wi.item.drdata[2] as i32).max(12);
            let ex = ix + dx;
            let ey = iy + dy;
            let min_x = ix.min(ex) - 1;
            let max_x = ix.max(ex) + 1;
            let min_y = iy.min(ey) - 1;
            let max_y = iy.max(ey) + 1;
            let seg_len_sq = (dx * dx + dy * dy) as f32;

            for &(cn, px, py) in targets {
                if px < min_x || px > max_x || py < min_y || py > max_y {
                    continue;
                }
                let t = (((px - ix) * dx + (py - iy) * dy) as f32 / seg_len_sq).clamp(0.0, 1.0);
                let proj_x = ix as f32 + t * dx as f32;
                let proj_y = iy as f32 + t * dy as f32;
                let dist_sq = (px as f32 - proj_x).powi(2) + (py as f32 - proj_y).powi(2);
                if dist_sq <= 1.25 {
                    let dmg = (power / 2).clamp(8, 120);
                    trap_hits.push((cn, px, py, dmg));
                    break;
                }
            }
        }
        let mut out = Vec::with_capacity(trap_hits.len());
        for (cn, px, py, dmg) in trap_hits {
            self.spawn_tile_effect(px, py, &[CEF_EXPLODE, tick as i32, 50450], tick + TICKS / 2);
            out.push((cn, dmg));
        }
        out
    }

    /// Auto-close expired doors and regrow harvested herbs/berries/mushrooms.
    pub fn tick_world_items(&mut self, tick: u32) {
        let _ = self.tick_world_items_with_occupied(tick, &[]);
    }

    /// Remove expired dropped items/corpses using the compact `timed_items` index.
    pub fn decay_expired_items(&mut self, tick: u32) {
        self.ensure_item_indices();
        if self.timed_items.is_empty() {
            return;
        }
        let expired: Vec<(i32, i32)> = self
            .timed_items
            .iter()
            .copied()
            .filter(|pos| {
                self.items.get(pos).and_then(|wi| wi.decay_at_tick).is_some_and(|at| tick >= at)
            })
            .collect();
        if !expired.is_empty() {
            for pos in expired {
                self.items.remove(&pos);
            }
            self.mark_items_dirty();
        }
    }

    /// Auto-close expired doors (deferring if a player or live NPC stands on the doorway)
    /// and regrow harvested herbs/berries/mushrooms. Returns the `(x, y)` coordinates of
    /// doors that closed on this tick so callers can emit spatial close sounds.
    pub fn tick_world_items_with_occupied(
        &mut self,
        tick: u32,
        players: &[(u16, i32, i32)],
    ) -> Vec<(i32, i32)> {
        self.ensure_item_indices();
        if self.timed_items.is_empty() {
            return Vec::new();
        }
        let mut changed = false;
        let mut closed_doors = Vec::new();
        let positions: Vec<(i32, i32)> = self.timed_items.iter().copied().collect();
        let npc_pos = &self.npc_pos;
        for (ix, iy) in positions {
            let Some(wi) = self.items.get_mut(&(ix, iy)) else {
                continue;
            };
            if let Some(close_at) = wi.auto_close_at_tick
                && tick >= close_at
                && wi.is_door_open
            {
                let occupied = players.iter().any(|&(_, px, py)| px == ix && py == iy)
                    || npc_pos.contains_key(&(ix, iy));
                if occupied {
                    wi.auto_close_at_tick = Some(tick + 2 * TICKS);
                } else {
                    wi.is_door_open = false;
                    wi.item.sprite = wi.closed_sprite;
                    wi.item.flags |= IF_MOVEBLOCK | IF_SIGHTBLOCK;
                    wi.auto_close_at_tick = None;
                    closed_doors.push((ix, iy));
                    changed = true;
                }
            }
            if let Some(respawn_at) = wi.respawn_at_tick
                && tick >= respawn_at
            {
                wi.item.sprite = wi.closed_sprite;
                wi.respawn_at_tick = None;
                changed = true;
            }
        }
        if changed {
            self.mark_items_dirty();
        }
        closed_doors
    }

    pub fn has_key(ch: &CharacterRecord, key_id: u32) -> bool {
        if key_id == 0 {
            return true;
        }
        let has_exact = |id: u32| {
            ch.citem.as_ref().map(|i| i.id == id).unwrap_or(false)
                || ch.inventory.iter().any(|o| o.as_ref().map(|i| i.id == id).unwrap_or(false))
        };
        if has_exact(key_id) {
            return true;
        }
        // Canonical 3-part combined keys (Brannington blue/green/red + Arkhata Golem key).
        let parts: Option<&[&str]> = match key_id {
            0x0600_0010 => Some(&["warr_bluekey1", "warr_bluekey2", "warr_bluekey3"]),
            0x0600_0017 => Some(&["warr_greenkey1", "warr_greenkey2", "warr_greenkey3"]),
            0x0600_001E => Some(&["warr_redkey1", "warr_redkey2", "warr_redkey3"]),
            0x1300_0089 => Some(&["Golem_key_part1", "Golem_key_part2", "Golem_key_part3"]),
            _ => None,
        };
        if let Some(req) = parts {
            let has_name = |want: &str| {
                ch.citem
                    .as_ref()
                    .map(|i| i.template_key.eq_ignore_ascii_case(want))
                    .unwrap_or(false)
                    || ch.inventory.iter().any(|o| {
                        o.as_ref()
                            .map(|i| i.template_key.eq_ignore_ascii_case(want))
                            .unwrap_or(false)
                    })
            };
            return req.iter().all(|k| has_name(k));
        }
        false
    }
}
