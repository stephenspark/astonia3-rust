//! Melee combat, NPC kills/respawns, loot, and hostile AI ticks.

use super::*;
impl World {
    /// Whether an NPC qualifies as a Boss / Elite encounter for bonus payouts & guaranteed loot.
    pub fn is_boss_npc(name: &str, template_key: &str, level: i32) -> bool {
        if level >= 50
            || template_key == "arena_challenger"
            || template_key.starts_with("pent_boss")
        {
            return true;
        }
        let n = name.to_ascii_lowercase();
        let k = template_key.to_ascii_lowercase();
        const TERMS: &[&str] = &[
            "lord",
            "dragon",
            "king",
            "queen",
            "boss",
            "archmage",
            "emperor",
            "fire_demon",
            "islena",
            "baron",
            "huge_baddy",
            "moony_elite",
            "madhermit",
        ];
        TERMS.iter().any(|t| n.contains(t) || k.contains(t))
    }

    /// Roll 1 (normal) or 2 (boss) classic Astonia magic stat bonuses onto a dropped wearable item.
    pub fn roll_magic_enchantment(&mut self, inst: &mut ItemInstance, mob_lvl: i32, is_boss: bool) {
        if (inst.flags & IF_WEAR) == 0 || (inst.flags & (IF_NOENHANCE | IF_QUEST)) != 0 {
            return;
        }
        const STATS: &[usize] = &[
            V_ATTACK,
            V_PARRY,
            V_HP,
            V_MANA,
            V_ENDURANCE,
            V_IMMUNITY,
            V_FLASH,
            V_FIREBALL,
            V_BLESS,
            V_TACTICS,
            V_SPEEDSKILL,
        ];
        let rolls = if is_boss { 2 } else { 1 };
        let base_mag = ((mob_lvl / 6).clamp(1, 8) + if is_boss { 2 } else { 0 }).min(12) as i16;
        let mut applied = false;
        for _ in 0..rolls {
            let stat = STATS[(self.next_rand() as usize) % STATS.len()] as i16;
            let mag = (base_mag + (self.next_rand() % 3) as i16).min(12);
            if let Some((_, mv)) = inst.mods.iter_mut().find(|(mi, mv)| *mi == stat && *mv > 0) {
                *mv = (*mv + mag).min(20);
                applied = true;
            } else if let Some(slot) = inst.mods.iter_mut().find(|(mi, mv)| *mi == 0 && *mv == 0) {
                *slot = (stat, mag);
                applied = true;
            }
        }
        if applied {
            let prefix = if is_boss && mob_lvl >= 40 {
                "Mythic"
            } else if is_boss {
                "Runed"
            } else if mob_lvl >= 20 {
                "Enchanted"
            } else {
                "Fine"
            };
            if !inst.name.starts_with(prefix) {
                inst.name = format!("{prefix} {}", inst.name);
            }
        }
    }

    pub fn kill_npc(
        &mut self,
        idx: usize,
        ch: &mut CharacterRecord,
        rates: &WorldRates,
        tick: u32,
    ) -> (Vec<String>, String, String) {
        let mut msgs = Vec::new();
        self.clear_npc_walk_dest(idx);
        let (x, y, name, tpl_key, lvl, respawn, loot_list, npc_sprite, npc_dir) = {
            let npc = &mut self.npcs[idx];
            npc.hp = 0;
            npc.dead_until_tick = Some(tick + npc.respawn_ticks);
            npc.target_player_cn = None;
            npc.aggro_ready_tick = 0;
            npc.burn_until_tick = 0;
            npc.action = AC_IDLE;
            npc.step = 0;
            let lk = npc.loot_templates.clone();
            (
                npc.x,
                npc.y,
                npc.name.clone(),
                npc.template_key.clone(),
                npc.level,
                npc.respawn_ticks,
                lk,
                npc.sprite,
                npc.dir,
            )
        };
        self.npc_pos.remove(&(x, y));
        let _ = respawn;
        self.spawn_corpse(x, y, &name, npc_sprite, npc_dir, tick);

        let is_boss = Self::is_boss_npc(&name, &tpl_key, lvl);
        let boss_mult = if is_boss { 2u32 } else { 1u32 };
        let base_exp = (lvl as u32).max(1) * 35 * boss_mult;
        let exp_gain = base_exp.saturating_mul(rates.exp_multiplier);
        let base_gold = (lvl as u32).max(1) * 6 * boss_mult;
        let gold_gain = base_gold.saturating_mul(rates.gold_multiplier);

        let old_lvl = ch.level;
        ch.exp = ch.exp.saturating_add(exp_gain);
        ch.gold = ch.gold.saturating_add(gold_gain);
        // Preserve active Bless/Elixir/Clan bonuses in `eff_values`; only advance level here.
        ch.level = exp2level(ch.exp);

        let coin_txt = Self::format_currency(gold_gain);
        if is_boss {
            msgs.push(format!(
                "\u{00B0}c5BOSS DEFEATED! You slew {name}! +{exp_gain} EXP, +{coin_txt}."
            ));
        } else {
            msgs.push(format!("\u{00B0}c2You defeated {name}! +{exp_gain} EXP, +{coin_txt}."));
        }
        if ch.level > old_lvl {
            msgs.push(format!("\u{00B0}c5Congratulations! You reached level {}!", ch.level));
        }

        let mut drop_keys = loot_list;
        if is_boss && (drop_keys.is_empty() || lvl >= 25) {
            let boss_pool: &[&str] = if lvl >= 40 {
                &[
                    "goldchip",
                    "gold1000",
                    "fireball_orb5",
                    "flash_orb5",
                    "immunity_orb5",
                    "mis_pot6",
                    "mis_pot9",
                    "mis_ring7",
                    "armor6q2",
                    "armor7q2",
                    "dagger4q1",
                ]
            } else {
                &[
                    "silverchip",
                    "gold100",
                    "hitpoint_orb5",
                    "attack_orb5",
                    "parry_orb5",
                    "bless_orb5",
                    "mis_pot1",
                    "mis_pot4",
                    "armor4q2",
                    "dagger3q2",
                ]
            };
            let pick = (self.next_rand() as usize) % boss_pool.len();
            drop_keys.push(boss_pool[pick].to_string());
        } else if drop_keys.is_empty() && (self.next_rand() % 100) < 35 {
            let pool: &[&str] = if lvl <= 5 {
                &["healing_potion1", "mana_potion1", "combo_potion1", "silver"]
            } else if lvl <= 15 {
                &[
                    "healing_potion2",
                    "mana_potion2",
                    "silver100",
                    "sword2q2",
                    "armor2q2",
                    "hitpoint_orb5",
                    "attack_orb5",
                ]
            } else if lvl < 30 {
                &[
                    "healing_potion3",
                    "mana_potion3",
                    "gold100",
                    "bless_orb5",
                    "parry_orb5",
                    "tactics_orb5",
                ]
            } else {
                &[
                    "healing_potion3",
                    "mana_potion3",
                    "gold1000",
                    "silverchip",
                    "fireball_orb5",
                    "flash_orb5",
                    "immunity_orb5",
                    "mis_pot4",
                ]
            };
            let pick = (self.next_rand() as usize) % pool.len();
            drop_keys.push(pool[pick].to_string());
        }
        for lk in drop_keys {
            let Some(tpl) = self.templates.items.get(&lk) else { continue };
            let mut inst = ItemInstance::from_template(tpl);
            if (inst.flags & IF_TAKE) == 0 {
                continue;
            }
            if is_boss || (lvl >= 10 && (self.next_rand() % 100) < 35) {
                self.roll_magic_enchantment(&mut inst, lvl, is_boss);
            }
            let Some(drop_pos) = self.find_free_drop_tile_for(x, y, true) else { continue };
            msgs.push(format!("{} dropped {}.", name, inst.name));
            self.items.insert(
                drop_pos,
                WorldItem {
                    closed_sprite: inst.sprite,
                    item: inst,
                    is_door_open: false,
                    decay_at_tick: Some(tick + 5 * 60 * TICKS),
                    chest_nr: None,
                    auto_close_at_tick: None,
                    respawn_at_tick: None,
                },
            );
            self.mark_items_dirty();
        }
        (msgs, name, tpl_key)
    }

    /// Leave a classic Astonia 3 decaying corpse (`action 50` lying-dead frame, `100_000 + sprite * 1000 + 335`)
    /// where an NPC was slain so defeated enemies don't vanish into thin air.
    pub(crate) fn spawn_corpse(
        &mut self,
        x: i32,
        y: i32,
        name: &str,
        npc_sprite: u32,
        npc_dir: u8,
        tick: u32,
    ) {
        if npc_sprite == 0 {
            return;
        }
        let Some(pos) = self.find_free_drop_tile_for(x, y, false) else {
            return;
        };
        let dir_quadrant = (((npc_dir.saturating_sub(1)) as u32) / 2) % 4;
        let corpse_sprite = 100_000 + npc_sprite * 1000 + 335 + dir_quadrant * 8;
        let inst = ItemInstance {
            template_key: "dead_body".into(),
            name: format!("Dead {name}"),
            description: format!("The slain remains of {name}."),
            sprite: corpse_sprite,
            flags: IF_USE,
            ..ItemInstance::default()
        };
        self.items.insert(
            pos,
            WorldItem {
                closed_sprite: corpse_sprite,
                item: inst,
                is_door_open: false,
                decay_at_tick: Some(tick + 90 * TICKS),
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        self.mark_items_dirty();
    }

    /// Find a free drop tile reachable from `(cx, cy)` via walkable, non-closed-door tiles
    /// so loot and corpses can never spill through walls or locked doors into unreachable rooms.
    /// When `allow_corpse_fallback` is true (e.g. quest/mob loot in a tight corridor full of
    /// corpses), falls back to replacing a decaying `dead_body` tile rather than losing the drop.
    pub(crate) fn find_free_drop_tile_for(
        &self,
        cx: i32,
        cy: i32,
        allow_corpse_fallback: bool,
    ) -> Option<(i32, i32)> {
        let mut queue = std::collections::VecDeque::new();
        let mut visited = std::collections::HashSet::new();
        let mut corpse_fallback: Option<(i32, i32)> = None;
        queue.push_back((cx, cy, 0i32));
        visited.insert((cx, cy));

        while let Some((tx, ty, dist)) = queue.pop_front() {
            if tx < 0 || ty < 0 || tx >= 256 || ty >= 256 {
                continue;
            }
            if !self.map.is_blocked(tx, ty) {
                match self.items.get(&(tx, ty)) {
                    None => return Some((tx, ty)),
                    Some(wi) => {
                        if allow_corpse_fallback
                            && corpse_fallback.is_none()
                            && wi.item.template_key == "dead_body"
                        {
                            corpse_fallback = Some((tx, ty));
                        }
                    }
                }
            }
            if dist >= 3 {
                continue;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let nx = tx + dx;
                let ny = ty + dy;
                if nx < 0 || ny < 0 || nx >= 256 || ny >= 256 || visited.contains(&(nx, ny)) {
                    continue;
                }
                if self.map.is_blocked(nx, ny) {
                    continue;
                }
                if let Some(wi) = self.items.get(&(nx, ny)) {
                    if (wi.item.flags & IF_MOVEBLOCK) != 0 && !wi.is_door_open {
                        continue;
                    }
                }
                visited.insert((nx, ny));
                queue.push_back((nx, ny, dist + 1));
            }
        }
        corpse_fallback
    }

    /// Resolve an incoming NPC attack against player `ch`, rolling `V_PARRY` + `fight_mode`
    /// evasion on melee strikes before applying `V_ARMOR` and `lifeshield`.
    /// Returns `None` if the player parried the melee blow, or `Some(mitigated_dmg)` on hit.
    pub fn resolve_npc_attack(
        &mut self,
        ch: &mut CharacterRecord,
        ev: &NpcAttackEvent,
    ) -> Option<i32> {
        if ev.is_melee {
            let base_parry =
                ch.eff_values[V_PARRY].max(0) as i32 + ch.eff_values[V_TACTICS].max(0) as i32 / 3;
            let stance_mod = match ch.fight_mode {
                1 => -(base_parry * 10 / 100).max(4), // Aggressive: -10% parry
                2 => (base_parry * 18 / 100).max(6),  // Defensive: +18% parry
                _ => 0,
            };
            let def = (base_parry + stance_mod).max(0);
            let hit_chance = (55 + (ev.attack_skill - def) * 3).clamp(15, 95);
            let roll = (self.next_rand() % 100) as i32;
            if roll >= hit_chance {
                return None;
            }
        }
        Some(Self::apply_npc_attack(ch, ev.dmg))
    }

    /// Apply incoming NPC attack damage honoring player `V_ARMOR` mitigation and `lifeshield`.
    /// Returns the post-armor damage value for combat log display.
    pub fn apply_npc_attack(ch: &mut CharacterRecord, raw_dmg: i32) -> i32 {
        let armor = ch.eff_values[V_ARMOR].max(0) as i32;
        let mitigated = (raw_dmg - armor / 40).max(1);
        let mut rem = mitigated;
        if ch.lifeshield > 0 {
            let absorb = ch.lifeshield.min(rem);
            ch.lifeshield -= absorb;
            rem -= absorb;
        }
        if rem > 0 {
            ch.hp = (ch.hp - rem).max(0);
        }
        mitigated
    }

    /// Compute effective weapon skill bonus from equipped weapon flags.
    pub fn weapon_skill_value(ch: &CharacterRecord) -> i32 {
        let flags =
            ch.inventory.get(WN_RHAND).and_then(|o| o.as_ref()).map(|i| i.flags).unwrap_or(0);
        if (flags & IF_DAGGER) != 0 {
            ch.eff_values[V_DAGGER] as i32
        } else if (flags & IF_STAFF) != 0 {
            ch.eff_values[V_STAFF] as i32
        } else if (flags & (IF_SWORD | IF_AXE)) != 0 {
            ch.eff_values[V_SWORD] as i32
        } else if (flags & IF_TWOHAND) != 0 {
            ch.eff_values[V_TWOHAND] as i32
        } else {
            ch.eff_values[V_HAND] as i32
        }
    }

    /// Melee attack from player `ch` against NPC with `target_cn`.
    /// Integrates weapon-type skill, `V_TACTICS`, `V_BODYCONTROL`, `V_SURROUND` cleave,
    /// `V_RAGE` bonus, and `P_ASSASSIN` backstab bonus.
    pub fn player_melee_attack(
        &mut self,
        ch: &mut CharacterRecord,
        attacker_cn: u16,
        target_cn: u16,
        rage: &mut i32,
        rates: &WorldRates,
        tick: u32,
    ) -> (Vec<String>, u8, Vec<(String, String)>) {
        let Some(idx) = self.npc_idx_by_cn(target_cn) else {
            return (vec![], AC_IDLE, vec![]);
        };
        if !self.npcs[idx].is_alive() || self.npcs[idx].is_friendly() {
            return (vec!["You cannot attack that.".into()], AC_IDLE, vec![]);
        }
        if (self.map.get(ch.x, ch.y).flags & astonia_proto::MF_PEACE) != 0 {
            return (
                vec!["\u{00B0}c3You cannot attack inside a peaceful sanctuary.".into()],
                AC_IDLE,
                vec![],
            );
        }
        let (nx, ny) = (self.npcs[idx].x, self.npcs[idx].y);
        ch.dir = dir_from_delta(nx - ch.x, ny - ch.y);
        let attack_anim = if (tick & 1) == 0 { AC_ATTACK1 } else { AC_ATTACK2 };

        let wep_skill = Self::weapon_skill_value(ch);
        let tactics = ch.eff_values[V_TACTICS] as i32 / 3;
        let rage_bonus = if ch.eff_values[V_RAGE] > 0 { (*rage / 10).min(20) } else { 0 };
        let assassin_bonus = ch.prof[P_ASSASSIN] as i32 * 2;
        let base_atk =
            ch.eff_values[V_ATTACK] as i32 + wep_skill / 2 + tactics + rage_bonus + assassin_bonus;
        let atk_bonus = match ch.fight_mode {
            1 => (base_atk * 12 / 100).max(4), // aggressive: +12%
            2 => -(base_atk * 9 / 100).max(3), // defensive: -9%
            _ => 0,
        };
        let atk = base_atk + atk_bonus;
        let def = self.npcs[idx].parry_skill;
        let is_ambush = ch.speed_mode == 2 && self.npcs[idx].target_player_cn != Some(attacker_cn);
        let roll = (self.next_rand() % 100) as i32;
        let hit_chance = if is_ambush { 100 } else { (60 + (atk - def) * 3).clamp(15, 95) };
        let mut msgs = Vec::new();
        let mut kills = Vec::new();

        if roll < hit_chance {
            let body_bonus = ch.eff_values[V_BODYCONTROL] as i32 / 4;
            let nlow = self.npcs[idx].name.to_ascii_lowercase();
            let klow = self.npcs[idx].template_key.to_ascii_lowercase();
            let is_demon_foe = nlow.contains("demon")
                || nlow.contains("imp")
                || klow.contains("demon")
                || klow.starts_with("pent_boss");
            let demon_bonus = if is_demon_foe { ch.prof[P_DEMON] as i32 * 2 } else { 0 };
            let dmg_raw = 3
                + ch.eff_values[V_WEAPON] as i32 / 2
                + ch.eff_values[V_STR] as i32 / 5
                + body_bonus
                + rage_bonus / 2
                + demon_bonus;
            // Astonia stores `V_ARMOR` scaled up (~20x display value), so divide by 80 for
            // fair flat mitigation that never crushes equal-tier melee weapons down to 1 dmg.
            let mitigated = (dmg_raw - self.npcs[idx].armor / 80).max(1);
            let crit_chance =
                (5 + ch.eff_values[V_TACTICS] as i32 / 3 + ch.prof[P_ASSASSIN] as i32 / 2)
                    .clamp(5, 35);
            let is_crit = !is_ambush && ((self.next_rand() % 100) as i32) < crit_chance;
            let dmg = if is_ambush {
                ch.speed_mode = 0; // Break stealth back to Normal speed on ambush strike
                let pct = 150 + (ch.prof[P_ASSASSIN] as i32 * 2).min(50);
                ((mitigated * pct) / 100).max(mitigated + 1)
            } else if is_crit {
                ((mitigated * 3) / 2).max(mitigated + 1)
            } else {
                mitigated
            };
            self.npcs[idx].hp = (self.npcs[idx].hp - dmg).max(0);
            self.alert_npc_and_allies(idx, attacker_cn, tick);

            let npc_name = self.npcs[idx].name.clone();
            if is_ambush {
                msgs.push(format!(
                    "\u{00B0}c5AMBUSH! You strike {npc_name} from the shadows for {dmg} damage!"
                ));
            } else if is_crit {
                msgs.push(format!("\u{00B0}c5CRITICAL! You strike {npc_name} for {dmg} damage!"));
            } else {
                msgs.push(format!("You hit {npc_name} for {dmg} damage."));
            }
            if self.npcs[idx].hp <= 0 {
                let (kmsgs, kname, ktpl) = self.kill_npc(idx, ch, rates, tick);
                msgs.extend(kmsgs);
                kills.push((kname, ktpl));
            }

            // Build Rage in combat when the player knows `V_RAGE`.
            if ch.eff_values[V_RAGE] > 0 {
                *rage = (*rage + 8).min(ch.eff_values[V_RAGE] as i32 * 4).min(120);
            }
        }

        // Surround Hit cleave against adjacent hostile enemies to the sides.
        let surround_skill = ch.eff_values[V_SURROUND] as i32;
        if surround_skill > 0 {
            let cleave_dmg = (2 + surround_skill / 4 + ch.eff_values[V_WEAPON] as i32 / 4).max(1);
            let adj_hostiles: Vec<usize> = self
                .npcs
                .iter()
                .enumerate()
                .filter(|(i, n)| {
                    *i != idx
                        && n.is_alive()
                        && n.is_hostile
                        && (n.x - ch.x).abs().max((n.y - ch.y).abs()) <= 1
                })
                .take(2)
                .map(|(i, _)| i)
                .collect();
            for sidx in adj_hostiles {
                let (smsgs, sk) = self.damage_npc_magic_by(
                    sidx,
                    Some(attacker_cn),
                    ch,
                    cleave_dmg,
                    "Surround Hit",
                    rates,
                    tick,
                );
                msgs.extend(smsgs);
                if let Some(k) = sk {
                    kills.push(k);
                }
            }
        }

        (msgs, attack_anim, kills)
    }

    /// Alert `idx` and any same-faction / helper allies within 5 tiles that have clear LOS
    /// so melee, spells, Surround Hit, and Companion attacks always provoke retaliation.
    pub fn alert_npc_and_allies(&mut self, idx: usize, attacker_cn: u16, tick: u32) {
        if idx >= self.npcs.len() || !self.npcs[idx].is_hostile {
            return;
        }
        let (nx, ny) = (self.npcs[idx].x, self.npcs[idx].y);
        if self.npcs[idx].target_player_cn.is_none() && tick >= self.npcs[idx].last_aggro_sfx_tick {
            self.pending_aggro_sfx.push((nx, ny));
            self.npcs[idx].last_aggro_sfx_tick = tick + 8 * TICKS;
        }
        self.npcs[idx].target_player_cn = Some(attacker_cn);
        self.npcs[idx].aggro_ready_tick = 0;

        let victim_group = self.npcs[idx].group;
        if self.npcs[idx].is_helper || victim_group > 0 {
            let allies: Vec<usize> = self
                .npcs
                .iter()
                .enumerate()
                .filter_map(|(i, other)| {
                    let same_faction = victim_group == 0 || other.group == victim_group;
                    if i != idx
                        && other.is_alive()
                        && other.is_hostile
                        && same_faction
                        && (other.x - nx).abs().max((other.y - ny).abs()) <= 5
                        && self.map.has_los(nx, ny, other.x, other.y, |bx, by| {
                            self.tile_blocks_sight(bx, by)
                        })
                    {
                        Some(i)
                    } else {
                        None
                    }
                })
                .collect();
            for aidx in allies {
                let other = &mut self.npcs[aidx];
                if other.target_player_cn.is_none() && tick >= other.last_aggro_sfx_tick {
                    self.pending_aggro_sfx.push((other.x, other.y));
                    other.last_aggro_sfx_tick = tick + 8 * TICKS;
                }
                other.target_player_cn = Some(attacker_cn);
                other.aggro_ready_tick = 0;
            }
        }
    }

    pub fn damage_npc_magic(
        &mut self,
        idx: usize,
        ch: &mut CharacterRecord,
        dmg: i32,
        spell_name: &str,
        rates: &WorldRates,
        tick: u32,
    ) -> (Vec<String>, Option<(String, String)>) {
        self.damage_npc_magic_by(idx, None, ch, dmg, spell_name, rates, tick)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn damage_npc_magic_by(
        &mut self,
        idx: usize,
        attacker_cn: Option<u16>,
        ch: &mut CharacterRecord,
        dmg: i32,
        spell_name: &str,
        rates: &WorldRates,
        tick: u32,
    ) -> (Vec<String>, Option<(String, String)>) {
        let name = self.npcs[idx].name.clone();
        let imm = self.npcs[idx].immunity.max(0);
        let base_d = ((dmg.max(1) * 100) / (100 + imm * 2)).max(1);
        let is_direct = spell_name != "Burn";
        let crit_chance =
            (4 + (ch.eff_values[V_INT] as i32 + ch.eff_values[V_WIS] as i32) / 10).clamp(4, 28);
        let is_crit = is_direct && ((self.next_rand() % 100) as i32) < crit_chance;
        let d = if is_crit { ((base_d * 3) / 2).max(base_d + 1) } else { base_d };
        self.npcs[idx].hp = (self.npcs[idx].hp - d).max(0);
        if let Some(acn) = attacker_cn {
            if self.npcs[idx].hp > 0 {
                self.alert_npc_and_allies(idx, acn, tick);
            }
        }
        let mut msgs = if is_crit {
            vec![format!("\u{00B0}c5CRITICAL! Your {spell_name} blasts {name} for {d} damage!")]
        } else {
            vec![format!("\u{00B0}c5Your {spell_name} hits {name} for {d} damage.")]
        };
        if self.npcs[idx].hp <= 0 {
            let (kmsgs, kname, ktpl) = self.kill_npc(idx, ch, rates, tick);
            msgs.extend(kmsgs);
            (msgs, Some((kname, ktpl)))
        } else {
            (msgs, None)
        }
    }

    /// Determine whether an NPC with `npc_percept` spots a player at Chebyshev `dist`
    /// with effective `player_stealth` (`0` when not sneaking).
    pub fn can_npc_detect_player(dist: i32, npc_percept: i32, player_stealth: i32) -> bool {
        if player_stealth <= 0 || dist <= 1 {
            return true;
        }
        if dist <= 4 && npc_percept + 10 >= player_stealth {
            return true;
        }
        npc_percept + 20 >= player_stealth + dist * 4
    }

    pub fn npc_inflicts_poison(name: &str, template_key: &str) -> bool {
        let n = name.to_ascii_lowercase();
        let k = template_key.to_ascii_lowercase();
        const TERMS: &[&str] = &[
            "spider", "snake", "viper", "cobra", "scorpion", "poison", "venom", "toxic",
            "assassin", "wasp",
        ];
        TERMS.iter().any(|t| n.contains(t) || k.contains(t))
    }

    pub fn npc_inflicts_burn(name: &str, template_key: &str, fireball_skill: i32) -> bool {
        if fireball_skill > 0 {
            return true;
        }
        let n = name.to_ascii_lowercase();
        let k = template_key.to_ascii_lowercase();
        const TERMS: &[&str] = &["fire", "flame", "lava", "inferno", "magma", "demon"];
        TERMS.iter().any(|t| n.contains(t) || k.contains(t))
    }

    /// Test convenience wrapper for `tick_npcs_with_stealth` assuming zero player stealth.
    #[cfg(test)]
    pub fn tick_npcs(
        &mut self,
        tick: u32,
        players: &[(u16, i32, i32)], // (session_cn, x, y)
    ) -> Vec<NpcAttackEvent> {
        let with_stealth: Vec<(u16, i32, i32, i32)> =
            players.iter().map(|&(cn, x, y)| (cn, x, y, 0)).collect();
        self.tick_npcs_with_stealth(tick, &with_stealth)
    }

    /// Stealth-aware NPC tick: `players` carries `(session_cn, x, y, player_stealth_eff)`.
    pub fn tick_npcs_with_stealth(
        &mut self,
        tick: u32,
        players: &[(u16, i32, i32, i32)],
    ) -> Vec<NpcAttackEvent> {
        let mut attacks = Vec::new();
        let player_positions: std::collections::HashSet<(i32, i32)> =
            players.iter().map(|&(_, px, py, _)| (px, py)).collect();

        for idx in 0..self.npcs.len() {
            // Respawn dead NPCs
            if let Some(dead_until) = self.npcs[idx].dead_until_tick {
                if tick >= dead_until {
                    let (hx, hy) = (self.npcs[idx].home_x, self.npcs[idx].home_y);
                    if !self.npc_pos.contains_key(&(hx, hy))
                        && !player_positions.contains(&(hx, hy))
                    {
                        self.npcs[idx].dead_until_tick = None;
                        self.npcs[idx].x = hx;
                        self.npcs[idx].y = hy;
                        self.npcs[idx].hp = self.npcs[idx].max_hp;
                        self.npcs[idx].mana = self.npcs[idx].max_mana;
                        self.npcs[idx].burn_until_tick = 0;
                        self.npcs[idx].action = AC_IDLE;
                        self.npcs[idx].duration = 1;
                        self.npcs[idx].step = 0;
                        self.npcs[idx].walk_dest = None;
                        self.npcs[idx].target_player_cn = None;
                        self.npcs[idx].aggro_ready_tick = 0;
                        self.npc_pos.insert((hx, hy), idx);
                    }
                }
                continue;
            }

            if self.npcs[idx].action != AC_IDLE {
                if tick >= self.npcs[idx].action_end_tick {
                    if let Some((dx, dy)) = self.npcs[idx].walk_dest.take() {
                        let (ox, oy) = (self.npcs[idx].x, self.npcs[idx].y);
                        if (ox, oy) != (dx, dy) {
                            self.npc_pos.remove(&(ox, oy));
                        }
                        self.npcs[idx].x = dx;
                        self.npcs[idx].y = dy;
                        self.npc_pos.insert((dx, dy), idx);
                    }
                    self.npcs[idx].action = AC_IDLE;
                    self.npcs[idx].duration = 1;
                    self.npcs[idx].step = 0;
                } else {
                    let dur = self.npcs[idx].duration.max(1) as u32;
                    let rem = self.npcs[idx].action_end_tick.saturating_sub(tick);
                    let elapsed = dur.saturating_sub(rem);
                    self.npcs[idx].step = elapsed.min(dur.saturating_sub(1)) as u8;
                }
            }
            if self.npcs[idx].max_mana > 0
                && self.npcs[idx].mana < self.npcs[idx].max_mana
                && tick.is_multiple_of(TICKS * 2)
            {
                self.npcs[idx].mana += 1;
            }

            if !self.npcs[idx].is_hostile {
                continue;
            }
            if self.npcs[idx].action == AC_WALK {
                continue;
            }
            if tick < self.npcs[idx].frozen_until_tick || tick < self.npcs[idx].stunned_until_tick {
                continue;
            }
            if tick < self.npcs[idx].cooldown_until_tick {
                continue;
            }

            let (nx, ny) = (self.npcs[idx].x, self.npcs[idx].y);
            let (hx, hy) = (self.npcs[idx].home_x, self.npcs[idx].home_y);
            let aggro = self.npcs[idx].aggro_dist;
            let stop_d = self.npcs[idx].stop_dist;
            let npc_percept = self.npcs[idx].percept;

            // Prefer an explicitly alerted target (`target_player_cn`) within leash range,
            // otherwise fall back to the closest detected player within `aggro_dist`.
            // Players standing on `MF_PEACE` sanctuary tiles are untargetable.
            let alerted = self.npcs[idx].target_player_cn.and_then(|tcn| {
                players.iter().find_map(|&(pcn, px, py, _)| {
                    if pcn != tcn || (self.map.get(px, py).flags & astonia_proto::MF_PEACE) != 0 {
                        return None;
                    }
                    let dist = (px - nx).abs().max((py - ny).abs());
                    let leash = (px - hx).abs().max((py - hy).abs());
                    if leash <= stop_d {
                        Some((dist, pcn, px, py))
                    } else {
                        None
                    }
                })
            });
            if alerted.is_none() && self.npcs[idx].target_player_cn.is_some() {
                self.npcs[idx].target_player_cn = None;
                self.npcs[idx].aggro_ready_tick = 0;
            }
            let target = if let Some(t) = alerted {
                if tick < self.npcs[idx].aggro_ready_tick {
                    self.npcs[idx].dir = dir_from_delta(t.2 - nx, t.3 - ny);
                    continue;
                }
                Some(t)
            } else {
                let spotted = players
                    .iter()
                    .filter_map(|&(pcn, px, py, pstealth)| {
                        if (self.map.get(px, py).flags & astonia_proto::MF_PEACE) != 0 {
                            return None;
                        }
                        let dist = (px - nx).abs().max((py - ny).abs());
                        let leash = (px - hx).abs().max((py - hy).abs());
                        if dist <= aggro
                            && leash <= stop_d
                            && Self::can_npc_detect_player(dist, npc_percept, pstealth)
                            && self
                                .map
                                .has_los(nx, ny, px, py, |bx, by| self.tile_blocks_sight(bx, by))
                        {
                            Some((dist, pcn, px, py))
                        } else {
                            None
                        }
                    })
                    .min_by_key(|t| t.0);
                if let Some((_dist, pcn, px, py)) = spotted {
                    // Natural aggro notice beat (~0.6-0.9s) + classic aggro grunt/snore SFX
                    // before charging, so mobs don't react instantaneously on frame 1.
                    self.npcs[idx].target_player_cn = Some(pcn);
                    self.npcs[idx].dir = dir_from_delta(px - nx, py - ny);
                    let delay = ticks_from_legacy(14 + (self.npcs[idx].cn as u32 % 8));
                    self.npcs[idx].aggro_ready_tick = tick + delay;
                    if tick >= self.npcs[idx].last_aggro_sfx_tick {
                        self.pending_aggro_sfx.push((nx, ny));
                        self.npcs[idx].last_aggro_sfx_tick = tick + 8 * TICKS;
                    }
                    continue;
                }
                None
            };

            if let Some((dist, pcn, px, py)) = target {
                self.npcs[idx].dir = dir_from_delta(px - nx, py - ny);
                let has_los =
                    self.map.has_los(nx, ny, px, py, |bx, by| self.tile_blocks_sight(bx, by));
                let npc_cn = self.npcs[idx].cn;
                // Caster monster AI: heal when wounded, or cast Fireball/Lightning at range.
                if self.npcs[idx].heal_skill > 0
                    && self.npcs[idx].mana >= 3
                    && self.npcs[idx].hp * 100 < self.npcs[idx].max_hp * 45
                {
                    let heal = (4 + self.npcs[idx].heal_skill / 2)
                        .min(self.npcs[idx].max_hp - self.npcs[idx].hp);
                    self.npcs[idx].hp += heal;
                    self.npcs[idx].mana -= 3;
                    let d = ticks_from_legacy(12);
                    self.npcs[idx].action = AC_HEAL_SELF;
                    self.npcs[idx].duration = d as u8;
                    self.npcs[idx].action_end_tick = tick + d;
                    self.npcs[idx].cooldown_until_tick = tick + ticks_from_legacy(36);
                    let ncn = npc_cn as i32;
                    self.spawn_char_effect(
                        CEF_HEAL,
                        &[ncn, tick as i32],
                        tick + ticks_from_legacy(24),
                    );
                    continue;
                }
                // Boss & elite caster AI: Warcry stun, Freeze lock, FireRing burst, or ranged Fireball/Lightning.
                if has_los && self.npcs[idx].warcry_skill > 0 && dist <= 2 && tick.is_multiple_of(5)
                {
                    let dmg = (2 + self.npcs[idx].warcry_skill / 4).max(2);
                    let d = ticks_from_legacy(12);
                    self.npcs[idx].action = AC_WARCRY;
                    self.npcs[idx].duration = d as u8;
                    self.npcs[idx].action_end_tick = tick + d;
                    self.npcs[idx].cooldown_until_tick = tick + ticks_from_legacy(48);
                    let ncn = npc_cn as i32;
                    let until = tick + 2 * TICKS;
                    self.spawn_char_effect(CEF_WARCRY, &[ncn, until as i32], until);
                    attacks.push(NpcAttackEvent {
                        player_cn: pcn,
                        npc_cn,
                        npc_name: self.npcs[idx].name.clone(),
                        dmg,
                        attack_skill: self.npcs[idx].attack_skill,
                        is_melee: false,
                        inflict_poison: false,
                        inflict_burn: false,
                        inflict_freeze: false,
                        inflict_stun: true,
                    });
                    continue;
                }
                if has_los
                    && self.npcs[idx].freeze_skill > 0
                    && self.npcs[idx].mana >= 2
                    && dist <= 3
                    && tick.is_multiple_of(7)
                {
                    self.npcs[idx].mana -= 2;
                    let dmg = (2 + self.npcs[idx].freeze_skill / 5).max(1);
                    let d = ticks_from_legacy(12);
                    self.npcs[idx].action = AC_FREEZE;
                    self.npcs[idx].duration = d as u8;
                    self.npcs[idx].action_end_tick = tick + d;
                    self.npcs[idx].cooldown_until_tick = tick + ticks_from_legacy(44);
                    let until = tick + 2 * TICKS;
                    self.spawn_char_effect(
                        CEF_FREEZE,
                        &[pcn as i32, tick as i32, until as i32],
                        until,
                    );
                    attacks.push(NpcAttackEvent {
                        player_cn: pcn,
                        npc_cn,
                        npc_name: self.npcs[idx].name.clone(),
                        dmg,
                        attack_skill: self.npcs[idx].attack_skill,
                        is_melee: false,
                        inflict_poison: false,
                        inflict_burn: false,
                        inflict_freeze: true,
                        inflict_stun: false,
                    });
                    continue;
                }
                if has_los
                    && self.npcs[idx].fireball_skill >= 25
                    && self.npcs[idx].mana >= 4
                    && dist <= 2
                    && tick.is_multiple_of(3)
                {
                    let dmg = (4 + self.npcs[idx].fireball_skill / 3).max(4);
                    self.npcs[idx].mana -= 4;
                    let d = ticks_from_legacy(12);
                    self.npcs[idx].action = AC_ATTACK1;
                    self.npcs[idx].duration = d as u8;
                    self.npcs[idx].action_end_tick = tick + d;
                    self.npcs[idx].cooldown_until_tick = tick + ticks_from_legacy(38);
                    let ncn = npc_cn as i32;
                    self.spawn_char_effect(
                        CEF_FIRERING,
                        &[ncn, tick as i32],
                        tick + ticks_from_legacy(14),
                    );
                    attacks.push(NpcAttackEvent {
                        player_cn: pcn,
                        npc_cn,
                        npc_name: self.npcs[idx].name.clone(),
                        dmg,
                        attack_skill: self.npcs[idx].attack_skill,
                        is_melee: false,
                        inflict_poison: false,
                        inflict_burn: true,
                        inflict_freeze: false,
                        inflict_stun: false,
                    });
                    continue;
                }
                if has_los
                    && (self.npcs[idx].fireball_skill > 0 || self.npcs[idx].flash_skill > 0)
                    && self.npcs[idx].mana >= 3
                    && (2..=5).contains(&dist)
                {
                    let use_fire = self.npcs[idx].fireball_skill >= self.npcs[idx].flash_skill;
                    let skill_val = if use_fire {
                        self.npcs[idx].fireball_skill
                    } else {
                        self.npcs[idx].flash_skill
                    };
                    let dmg = (3 + skill_val / 3).max(2);
                    self.npcs[idx].mana -= 3;
                    let d = ticks_from_legacy(12);
                    self.npcs[idx].action = if use_fire { AC_ATTACK1 } else { AC_FLASH };
                    self.npcs[idx].duration = d as u8;
                    self.npcs[idx].action_end_tick = tick + d;
                    self.npcs[idx].cooldown_until_tick = tick + ticks_from_legacy(34);
                    if use_fire {
                        self.spawn_tile_effect(
                            px,
                            py,
                            &[CEF_EXPLODE, tick as i32, 59000],
                            tick + ticks_from_legacy(18),
                        );
                    } else {
                        // `CEF_STRIKE` payload is `[target_cn, src_x, src_y]`.
                        self.spawn_char_effect(
                            CEF_STRIKE,
                            &[pcn as i32, nx, ny],
                            tick + ticks_from_legacy(14),
                        );
                    }
                    attacks.push(NpcAttackEvent {
                        player_cn: pcn,
                        npc_cn,
                        npc_name: self.npcs[idx].name.clone(),
                        dmg,
                        attack_skill: self.npcs[idx].attack_skill,
                        is_melee: false,
                        inflict_poison: false,
                        inflict_burn: use_fire,
                        inflict_freeze: false,
                        inflict_stun: false,
                    });
                    continue;
                }
                if has_los && dist <= 1 {
                    let dmg = (2 + self.npcs[idx].weapon_dmg / 3 + self.npcs[idx].level / 3).max(1);
                    let d = ticks_from_legacy(12);
                    self.npcs[idx].action = AC_ATTACK1;
                    self.npcs[idx].duration = d as u8;
                    self.npcs[idx].action_end_tick = tick + d;
                    self.npcs[idx].cooldown_until_tick = tick + ticks_from_legacy(24);
                    let inf_poison = Self::npc_inflicts_poison(
                        &self.npcs[idx].name,
                        &self.npcs[idx].template_key,
                    );
                    let inf_burn = Self::npc_inflicts_burn(
                        &self.npcs[idx].name,
                        &self.npcs[idx].template_key,
                        self.npcs[idx].fireball_skill,
                    );
                    attacks.push(NpcAttackEvent {
                        player_cn: pcn,
                        npc_cn,
                        npc_name: self.npcs[idx].name.clone(),
                        dmg,
                        attack_skill: self.npcs[idx].attack_skill,
                        is_melee: true,
                        inflict_poison: inf_poison,
                        inflict_burn: inf_burn,
                        inflict_freeze: false,
                        inflict_stun: false,
                    });
                } else {
                    let dx = (px - nx).signum();
                    let dy = (py - ny).signum();
                    // Try direct step, then cardinal slide candidates so mobs respect closed
                    // doors (`IF_MOVEBLOCK`) and smoothly navigate around 1-tile corners.
                    let candidates = [(nx + dx, ny + dy), (nx + dx, ny), (nx, ny + dy)];
                    if let Some((tx, ty)) = candidates.into_iter().find(|&(cx, cy)| {
                        (cx != nx || cy != ny)
                            && self.can_npc_step_from(nx, ny, cx, cy, &player_positions)
                    }) {
                        self.begin_npc_walk(
                            idx,
                            tx,
                            ty,
                            ticks_from_legacy(10),
                            ticks_from_legacy(14),
                            tick,
                        );
                    } else if !has_los {
                        // Target is behind a closed door or solid wall with no walkable step:
                        // drop aggro cleanly instead of staring through the barrier.
                        self.npcs[idx].target_player_cn = None;
                        self.npcs[idx].aggro_ready_tick = 0;
                    }
                }
            } else if (nx, ny) != (hx, hy) {
                // Walk gently back home, respecting closed doors and sliding around corners.
                let dx = (hx - nx).signum();
                let dy = (hy - ny).signum();
                let candidates = [(nx + dx, ny + dy), (nx + dx, ny), (nx, ny + dy)];
                if let Some((tx, ty)) = candidates.into_iter().find(|&(cx, cy)| {
                    (cx != nx || cy != ny)
                        && self.can_npc_step_from(nx, ny, cx, cy, &player_positions)
                }) {
                    self.begin_npc_walk(
                        idx,
                        tx,
                        ty,
                        ticks_from_legacy(12),
                        ticks_from_legacy(16),
                        tick,
                    );
                }
            }
        }

        // Decay dropped player items
        let before = self.items.len();
        self.items.retain(|_, wi| match wi.decay_at_tick {
            Some(at) => tick < at,
            None => true,
        });
        if self.items.len() != before {
            self.mark_items_dirty();
        }

        attacks
    }
}
