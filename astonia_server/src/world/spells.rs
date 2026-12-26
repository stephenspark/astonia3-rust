//! Player spell casting across all 10 Astonia 3 spells.

use super::*;
impl World {
    pub fn cast_spell(
        &mut self,
        ch: &mut CharacterRecord,
        caster_cn: u16,
        spell: SpellCast,
        rates: &WorldRates,
        tick: u32,
        bless_state: &mut Option<(u32, i16)>,
    ) -> (Vec<String>, u8, Vec<(String, String)>) {
        let mut msgs = Vec::new();
        let mut kills = Vec::new();
        let tile_flags = self.map.get(ch.x, ch.y).flags;
        let is_offensive = matches!(
            spell,
            SpellCast::Fireball { .. }
                | SpellCast::Ball { .. }
                | SpellCast::Flash
                | SpellCast::Freeze
                | SpellCast::Warcry
                | SpellCast::Pulse
                | SpellCast::FireRing
        );
        if !matches!(spell, SpellCast::Warcry) && (tile_flags & astonia_proto::MF_NOMAGIC) != 0 {
            return (vec!["\u{00B0}c3Magic is suppressed in this area.".into()], AC_IDLE, kills);
        }
        if is_offensive && (tile_flags & astonia_proto::MF_PEACE) != 0 {
            return (
                vec!["\u{00B0}c3You cannot cast offensive spells in a peaceful sanctuary.".into()],
                AC_IDLE,
                kills,
            );
        }
        // Casting an offensive spell breaks Stealth back to normal speed.
        if is_offensive && ch.speed_mode == 2 {
            ch.speed_mode = 0;
        }
        match spell {
            SpellCast::Heal => {
                if ch.eff_values[V_HEAL] <= 0 {
                    return (vec!["You do not know the Heal spell.".into()], AC_IDLE, kills);
                }
                let missing = (ch.max_hp - ch.hp).max(0);
                if missing == 0 {
                    return (vec!["You are already at full health.".into()], AC_IDLE, kills);
                }
                if ch.mana < 2 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                let heal = (ch.eff_values[V_HEAL] as i32 * 2).max(2).min(missing);
                let cost = (heal / 4).max(2).min(ch.mana);
                ch.mana -= cost;
                ch.hp = (ch.hp + heal).min(ch.max_hp);
                self.spawn_char_effect(
                    CEF_HEAL,
                    &[caster_cn as i32, tick as i32],
                    tick + ticks_from_legacy(12),
                );
                msgs.push(format!("\u{00B0}c2Heal restores +{heal} HP (-{cost} mana)."));
                (msgs, AC_HEAL_SELF, kills)
            }
            SpellCast::Bless => {
                if ch.eff_values[V_BLESS] <= 0 {
                    return (vec!["You do not know the Bless spell.".into()], AC_IDLE, kills);
                }
                if ch.mana < 2 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                ch.mana -= 2;
                let bonus = (ch.eff_values[V_BLESS] / 4).max(2);
                let dur_secs = (120 + ch.eff_values[V_DURATION].max(0) as u32 * 3).min(300);
                let until = tick + dur_secs * TICKS;
                *bless_state = Some((until, bonus));
                Self::recalc_char_stats(ch, rates, bonus);
                self.spawn_char_effect(
                    CEF_BLESS,
                    &[caster_cn as i32, tick as i32, until as i32, bonus as i32],
                    until,
                );
                msgs.push(format!("\u{00B0}c2Blessed! +{bonus} to attributes for {dur_secs}s."));
                (msgs, AC_BLESS_SELF, kills)
            }
            SpellCast::MagicShield => {
                if ch.eff_values[V_MAGICSHIELD] <= 0 {
                    return (vec!["You do not know Magic Shield.".into()], AC_IDLE, kills);
                }
                let max_ls = ch.eff_values[V_MAGICSHIELD] as i32 * 2;
                let need = (max_ls - ch.lifeshield).max(0);
                if need == 0 || ch.mana < 1 {
                    return (
                        vec!["Magic Shield is already full or out of mana.".into()],
                        AC_IDLE,
                        kills,
                    );
                }
                let mana_cost = ((need + 1) / 2).min(ch.mana);
                let gain = (mana_cost * 2).min(need);
                ch.mana -= mana_cost;
                ch.lifeshield += gain;
                self.spawn_char_effect(
                    CEF_SHIELD,
                    &[caster_cn as i32, tick as i32],
                    tick + ticks_from_legacy(18),
                );
                msgs.push(format!("\u{00B0}c2Magic Shield raised by +{gain} (-{mana_cost} mana)."));
                (msgs, AC_MAGICSHIELD, kills)
            }
            SpellCast::Fireball { x, y, target_cn } => {
                if ch.eff_values[V_FIREBALL] <= 0 {
                    return (vec!["You do not know Fire.".into()], AC_IDLE, kills);
                }
                if ch.mana < 3 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                let (raw_tx, raw_ty) = if let Some(cn) = target_cn {
                    let Some(npc) = self.npc_by_cn(cn) else {
                        return (vec!["Invalid target.".into()], AC_IDLE, kills);
                    };
                    (npc.x, npc.y)
                } else {
                    (x, y)
                };
                // Clamp projectile range to 16 tiles and trace ray so Fireball never passes through walls.
                let tx = raw_tx.clamp(ch.x - 16, ch.x + 16);
                let ty = raw_ty.clamp(ch.y - 16, ch.y + 16);
                let (ix, iy, hit_wall) =
                    self.map.trace_ray_until_blocked(ch.x, ch.y, tx, ty, |bx, by| {
                        self.tile_blocks_sight(bx, by)
                    });
                ch.mana -= 3;
                if (ix, iy) != (ch.x, ch.y) {
                    let dist = (ix - ch.x).abs().max((iy - ch.y).abs()) as u32;
                    let flight = ticks_from_legacy(dist.clamp(2, 16));
                    self.spawn_char_effect(
                        CEF_FIREBALL,
                        &[tick as i32, ch.x, ch.y, ix, iy],
                        tick + flight,
                    );
                }
                self.spawn_tile_effect(
                    ix,
                    iy,
                    &[CEF_EXPLODE, tick as i32, 50450],
                    tick + ticks_from_legacy(10),
                );
                let dmg = 6 + ch.eff_values[V_FIREBALL] as i32;
                let targets: Vec<usize> = self
                    .npcs
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        n.is_alive()
                            && !n.is_friendly()
                            && (n.x - ix).abs().max((n.y - iy).abs()) <= 2
                            && self
                                .map
                                .has_los(ix, iy, n.x, n.y, |bx, by| self.tile_blocks_sight(bx, by))
                    })
                    .map(|(i, _)| i)
                    .collect();
                let burn_dmg = (2 + ch.eff_values[V_FIREBALL] as i32 / 4).max(2);
                let burn_dur = (4 + ch.eff_values[V_DURATION].max(0) as u32 / 6).min(8) * TICKS;
                for idx in targets {
                    let ncn = self.npcs[idx].cn;
                    let (dmsgs, k) = self.damage_npc_magic_by(
                        idx,
                        Some(caster_cn),
                        ch,
                        dmg,
                        "Fireball",
                        rates,
                        tick,
                    );
                    msgs.extend(dmsgs);
                    if let Some(ki) = k {
                        kills.push(ki);
                    } else if self.npcs[idx].is_alive() {
                        self.ignite_npc(idx, caster_cn, ncn, tick, burn_dmg, burn_dur);
                    }
                }
                if msgs.is_empty() {
                    if hit_wall {
                        msgs.push("Your Fireball slams into a wall.".into());
                    } else {
                        msgs.push("Your Fireball erupts harmlessly.".into());
                    }
                }
                (msgs, AC_ATTACK1, kills)
            }
            SpellCast::Ball { x, y, target_cn } => {
                if ch.eff_values[V_FLASH] <= 0 {
                    return (vec!["You do not know Lightning.".into()], AC_IDLE, kills);
                }
                if ch.mana < 3 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                let (raw_tx, raw_ty) = if let Some(cn) = target_cn {
                    let Some(npc) = self.npc_by_cn(cn) else {
                        return (vec!["Invalid target.".into()], AC_IDLE, kills);
                    };
                    (npc.x, npc.y)
                } else {
                    (x, y)
                };
                let tx = raw_tx.clamp(ch.x - 16, ch.x + 16);
                let ty = raw_ty.clamp(ch.y - 16, ch.y + 16);
                let (ix, iy, hit_wall) =
                    self.map.trace_ray_until_blocked(ch.x, ch.y, tx, ty, |bx, by| {
                        self.tile_blocks_sight(bx, by)
                    });
                ch.mana -= 3;
                let dmg = 5 + ch.eff_values[V_FLASH] as i32;
                if (ix, iy) != (ch.x, ch.y) {
                    let dist = (ix - ch.x).abs().max((iy - ch.y).abs()) as u32;
                    // Client `trans_x/trans_y` advances `CEF_BALL` at `step = 128` (1/8 tile per
                    // legacy 24 Hz tick), so full travel takes `dist * 8` legacy ticks.
                    let flight = ticks_from_legacy((dist * 8).clamp(8, 128));
                    self.spawn_char_effect(
                        CEF_BALL,
                        &[tick as i32, ch.x, ch.y, ix, iy],
                        tick + flight,
                    );
                    self.spell_fields.push(ActiveSpellField {
                        owner_cn: caster_cn,
                        kind: SpellFieldKind::MovingBall {
                            start_x: ch.x,
                            start_y: ch.y,
                            end_x: ix,
                            end_y: iy,
                            start_tick: tick,
                            flight,
                            power: (dmg / 2).max(2),
                        },
                        next_tick: tick + ticks_from_legacy(4),
                        expires_at_tick: tick + flight,
                    });
                    if hit_wall {
                        msgs.push("You hurl a crackling Lightning Ball toward the wall!".into());
                    } else {
                        msgs.push("You hurl a crackling Lightning Ball!".into());
                    }
                } else {
                    let targets: Vec<(usize, u16, i32, i32)> = self
                        .npcs
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| {
                            n.is_alive()
                                && !n.is_friendly()
                                && (n.x - ix).abs().max((n.y - iy).abs()) <= 3
                                && self.map.has_los(ix, iy, n.x, n.y, |bx, by| {
                                    self.tile_blocks_sight(bx, by)
                                })
                        })
                        .map(|(i, n)| (i, n.cn, n.x, n.y))
                        .collect();
                    for (idx, ncn, nx, ny) in targets {
                        let (dmsgs, k) = self.damage_npc_magic_by(
                            idx,
                            Some(caster_cn),
                            ch,
                            dmg,
                            "Lightning Ball",
                            rates,
                            tick,
                        );
                        self.spawn_lightning_strike(
                            idx,
                            ncn,
                            (nx, ny),
                            ix,
                            iy,
                            tick,
                            ticks_from_legacy(14),
                        );
                        msgs.extend(dmsgs);
                        if let Some(ki) = k {
                            kills.push(ki);
                        }
                    }
                    if msgs.is_empty() {
                        msgs.push("Your Lightning Ball dissipates.".into());
                    }
                }
                (msgs, AC_FLASH, kills)
            }
            SpellCast::Flash => {
                if ch.eff_values[V_FLASH] <= 0 {
                    return (vec!["You do not know Lightning.".into()], AC_IDLE, kills);
                }
                if ch.mana < 3 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                ch.mana -= 3;
                let flash_secs = (4 + ch.eff_values[V_DURATION].max(0) as u32 / 8).min(8);
                let flash_until = tick + flash_secs * TICKS;
                // Refresh any existing orbiting Flash orb on this caster instead of stacking.
                self.effects.retain(|e| {
                    !(e.tile.is_none() && e.words[1] == CEF_FLASH && e.words[2] == caster_cn as i32)
                });
                self.spawn_char_effect(CEF_FLASH, &[caster_cn as i32], flash_until);
                let dmg = 5 + ch.eff_values[V_FLASH] as i32;
                self.spell_fields.retain(|f| {
                    !(f.owner_cn == caster_cn && matches!(f.kind, SpellFieldKind::FlashAura { .. }))
                });
                self.spell_fields.push(ActiveSpellField {
                    owner_cn: caster_cn,
                    kind: SpellFieldKind::FlashAura { power: (dmg / 2).max(2) },
                    next_tick: tick + ticks_from_legacy(10),
                    expires_at_tick: flash_until,
                });
                let targets: Vec<(usize, u16, i32, i32)> = self
                    .npcs
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        n.is_alive()
                            && !n.is_friendly()
                            && (n.x - ch.x).abs().max((n.y - ch.y).abs()) <= 3
                            && self.map.has_los(ch.x, ch.y, n.x, n.y, |bx, by| {
                                self.tile_blocks_sight(bx, by)
                            })
                    })
                    .map(|(i, n)| (i, n.cn, n.x, n.y))
                    .collect();
                for (idx, ncn, nx, ny) in targets {
                    let (dmsgs, k) = self.damage_npc_magic_by(
                        idx,
                        Some(caster_cn),
                        ch,
                        dmg,
                        "Lightning",
                        rates,
                        tick,
                    );
                    self.spawn_lightning_strike(
                        idx,
                        ncn,
                        (nx, ny),
                        ch.x,
                        ch.y,
                        tick,
                        ticks_from_legacy(14),
                    );
                    msgs.extend(dmsgs);
                    if let Some(ki) = k {
                        kills.push(ki);
                    }
                }
                if msgs.is_empty() {
                    msgs.push("Lightning crackles around you.".into());
                }
                (msgs, AC_FLASH, kills)
            }
            SpellCast::Freeze => {
                if ch.eff_values[V_FREEZE] <= 0 {
                    return (vec!["You do not know Freeze.".into()], AC_IDLE, kills);
                }
                if ch.mana < 2 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                ch.mana -= 2;
                let caster_skill = ch.eff_values[V_FREEZE] as i32;
                let freeze_secs = (6 + ch.eff_values[V_DURATION].max(0) as u32 / 4).min(14);
                let mut frozen_cns: Vec<(usize, u16, u32)> = Vec::new();
                let mut resisted = 0usize;
                for idx in 0..self.npcs.len() {
                    let (alive, friendly, nx, ny, imm, ncn) = {
                        let npc = &self.npcs[idx];
                        (npc.is_alive(), npc.is_friendly(), npc.x, npc.y, npc.immunity, npc.cn)
                    };
                    if alive && !friendly && (nx - ch.x).abs().max((ny - ch.y).abs()) <= 3 {
                        let los = self
                            .map
                            .has_los(ch.x, ch.y, nx, ny, |bx, by| self.tile_blocks_sight(bx, by));
                        if los {
                            self.alert_npc_and_allies(idx, caster_cn, tick);
                            if imm >= caster_skill + 25 {
                                resisted += 1;
                                continue;
                            }
                            let eff_secs = if imm > caster_skill {
                                (freeze_secs / 2).max(1)
                            } else {
                                freeze_secs
                            };
                            let until = tick + eff_secs * TICKS;
                            self.npcs[idx].frozen_until_tick = until;
                            frozen_cns.push((idx, ncn, until));
                        }
                    }
                }
                let count = frozen_cns.len();
                for (_idx, ncn, until) in frozen_cns {
                    self.spawn_char_effect(
                        CEF_FREEZE,
                        &[ncn as i32, tick as i32, until as i32],
                        until,
                    );
                }
                if resisted > 0 && count == 0 {
                    msgs.push(format!("\u{00B0}c3{resisted} enemy(s) resisted your Freeze!"));
                } else {
                    msgs.push(format!("\u{00B0}c5Freeze locks {count} nearby enemy(s) in ice!"));
                }
                (msgs, AC_FREEZE, kills)
            }
            SpellCast::Warcry => {
                if ch.eff_values[V_WARCRY] <= 0 {
                    return (vec!["You do not know Warcry.".into()], AC_IDLE, kills);
                }
                if ch.endurance < 4 {
                    return (vec!["Not enough endurance.".into()], AC_IDLE, kills);
                }
                ch.endurance -= 4;
                let caster_skill = ch.eff_values[V_WARCRY] as i32;
                let warcry_secs = (3 + ch.eff_values[V_DURATION].max(0) as u32 / 6).min(6);
                let self_until = tick + warcry_secs * TICKS;
                self.spawn_char_effect(
                    CEF_WARCRY,
                    &[caster_cn as i32, self_until as i32],
                    self_until,
                );
                let mut stunned_cns: Vec<(u16, u32)> = Vec::new();
                let mut resisted = 0usize;
                for idx in 0..self.npcs.len() {
                    let (alive, friendly, nx, ny, imm, ncn) = {
                        let npc = &self.npcs[idx];
                        (npc.is_alive(), npc.is_friendly(), npc.x, npc.y, npc.immunity, npc.cn)
                    };
                    if alive && !friendly && (nx - ch.x).abs().max((ny - ch.y).abs()) <= 2 {
                        let los = self
                            .map
                            .has_los(ch.x, ch.y, nx, ny, |bx, by| self.tile_blocks_sight(bx, by));
                        if los {
                            self.alert_npc_and_allies(idx, caster_cn, tick);
                            if imm >= caster_skill + 25 {
                                resisted += 1;
                                continue;
                            }
                            let eff_secs = if imm > caster_skill {
                                (warcry_secs / 2).max(1)
                            } else {
                                warcry_secs
                            };
                            let until = tick + eff_secs * TICKS;
                            self.npcs[idx].stunned_until_tick = until;
                            stunned_cns.push((ncn, until));
                        }
                    }
                }
                let count = stunned_cns.len();
                for (ncn, until) in stunned_cns {
                    self.spawn_char_effect(CEF_WARCRY, &[ncn as i32, until as i32], until);
                }
                if resisted > 0 && count == 0 {
                    msgs.push(format!("\u{00B0}c3{resisted} enemy(s) resisted your Warcry!"));
                } else {
                    msgs.push(format!("\u{00B0}c5You roar a Warcry! {count} enemy(s) stunned."));
                }
                (msgs, AC_WARCRY, kills)
            }
            SpellCast::Pulse => {
                if ch.eff_values[V_PULSE] <= 0 {
                    return (vec!["You do not know Pulse.".into()], AC_IDLE, kills);
                }
                if ch.mana < 4 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                ch.mana -= 4;
                self.spawn_tile_effect(
                    ch.x,
                    ch.y,
                    &[CEF_PULSE, tick as i32],
                    tick + ticks_from_legacy(20),
                );
                let dmg = 4 + ch.eff_values[V_PULSE] as i32;
                self.spell_fields.retain(|f| {
                    !(f.owner_cn == caster_cn && matches!(f.kind, SpellFieldKind::PulseAura { .. }))
                });
                self.spell_fields.push(ActiveSpellField {
                    owner_cn: caster_cn,
                    kind: SpellFieldKind::PulseAura { power: (dmg / 2).max(2) },
                    next_tick: tick + TICKS,
                    expires_at_tick: tick + 3 * TICKS,
                });
                let targets: Vec<(usize, u16)> = self
                    .npcs
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        n.is_alive()
                            && !n.is_friendly()
                            && (n.x - ch.x).abs().max((n.y - ch.y).abs()) <= 4
                            && self.map.has_los(ch.x, ch.y, n.x, n.y, |bx, by| {
                                self.tile_blocks_sight(bx, by)
                            })
                    })
                    .map(|(i, n)| (i, n.cn))
                    .collect();
                let mut gained = 0i32;
                for (idx, ncn) in targets {
                    self.spawn_char_effect(
                        CEF_PULSEBACK,
                        &[ncn as i32, ch.x, ch.y],
                        tick + ticks_from_legacy(14),
                    );
                    if gained < 3 {
                        gained += 1;
                    }
                    let (dmsgs, k) = self.damage_npc_magic_by(
                        idx,
                        Some(caster_cn),
                        ch,
                        dmg,
                        "Pulse",
                        rates,
                        tick,
                    );
                    msgs.extend(dmsgs);
                    if let Some(ki) = k {
                        kills.push(ki);
                    }
                }
                if gained > 0 {
                    ch.mana = (ch.mana + gained).min(ch.max_mana);
                    msgs.push(format!("\u{00B0}c2Pulse drains +{gained} mana!"));
                } else {
                    msgs.push("An arcane pulse ripples outward.".into());
                }
                (msgs, AC_PULSE, kills)
            }
            SpellCast::FireRing => {
                if ch.eff_values[V_FIREBALL] <= 0 {
                    return (vec!["You do not know Fire.".into()], AC_IDLE, kills);
                }
                if ch.mana < 4 {
                    return (vec!["Not enough mana.".into()], AC_IDLE, kills);
                }
                ch.mana -= 4;
                self.spawn_char_effect(
                    CEF_FIRERING,
                    &[caster_cn as i32, tick as i32],
                    tick + ticks_from_legacy(14),
                );
                let dmg = 5 + ch.eff_values[V_FIREBALL] as i32;
                let targets: Vec<usize> = self
                    .npcs
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        n.is_alive()
                            && !n.is_friendly()
                            && (n.x - ch.x).abs().max((n.y - ch.y).abs()) <= 2
                            && self.map.has_los(ch.x, ch.y, n.x, n.y, |bx, by| {
                                self.tile_blocks_sight(bx, by)
                            })
                    })
                    .map(|(i, _)| i)
                    .collect();
                let burn_dmg = (2 + ch.eff_values[V_FIREBALL] as i32 / 4).max(2);
                let burn_dur = (4 + ch.eff_values[V_DURATION].max(0) as u32 / 6).min(8) * TICKS;
                for idx in targets {
                    let ncn = self.npcs[idx].cn;
                    let (dmsgs, k) = self.damage_npc_magic_by(
                        idx,
                        Some(caster_cn),
                        ch,
                        dmg,
                        "Fire Ring",
                        rates,
                        tick,
                    );
                    msgs.extend(dmsgs);
                    if let Some(ki) = k {
                        kills.push(ki);
                    } else if self.npcs[idx].is_alive() {
                        self.ignite_npc(idx, caster_cn, ncn, tick, burn_dmg, burn_dur);
                    }
                }
                if msgs.is_empty() {
                    msgs.push("A ring of fire erupts around you!".into());
                }
                (msgs, AC_ATTACK1, kills)
            }
        }
    }

    /// Tick active periodic spells (`FlashAura`, `MovingBall`, `PulseAura`) owned by `owner_cn`.
    /// Returns `(chat_messages, killed_npcs, optional_sound_id)`.
    pub fn tick_spell_fields_for_player(
        &mut self,
        ch: &mut CharacterRecord,
        owner_cn: u16,
        rates: &WorldRates,
        tick: u32,
    ) -> (Vec<String>, Vec<(String, String)>, Option<u32>) {
        let mut msgs = Vec::new();
        let mut kills = Vec::new();
        let mut sfx = None;
        if self.spell_fields.is_empty() {
            return (msgs, kills, sfx);
        }

        let mut i = 0;
        while i < self.spell_fields.len() {
            if self.spell_fields[i].owner_cn != owner_cn {
                i += 1;
                continue;
            }
            let expired = tick >= self.spell_fields[i].expires_at_tick;
            if expired {
                // Before expiring a `MovingBall`, run one final impact zap at `(end_x, end_y)`
                // so targets right at the destination tile always get arced!
                if let SpellFieldKind::MovingBall { end_x, end_y, power, .. } =
                    self.spell_fields[i].kind
                {
                    let targets: Vec<(usize, u16, i32, i32)> = self
                        .npcs
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| {
                            n.is_alive()
                                && !n.is_friendly()
                                && (n.x - end_x).abs().max((n.y - end_y).abs()) <= 3
                                && self.map.has_los(end_x, end_y, n.x, n.y, |tx, ty| {
                                    self.tile_blocks_sight(tx, ty)
                                })
                        })
                        .take(2)
                        .map(|(idx, n)| (idx, n.cn, n.x, n.y))
                        .collect();
                    if !targets.is_empty() {
                        sfx = Some(crate::wire::SFX_LIGHTNING);
                    }
                    for (idx, ncn, nx, ny) in targets {
                        let (dmsgs, k) = self.damage_npc_magic_by(
                            idx,
                            Some(owner_cn),
                            ch,
                            power,
                            "Lightning Ball",
                            rates,
                            tick,
                        );
                        self.spawn_lightning_strike(
                            idx,
                            ncn,
                            (nx, ny),
                            end_x,
                            end_y,
                            tick,
                            ticks_from_legacy(12),
                        );
                        msgs.extend(dmsgs);
                        if let Some(ki) = k {
                            kills.push(ki);
                        }
                    }
                }
                self.spell_fields.swap_remove(i);
                continue;
            }
            if tick < self.spell_fields[i].next_tick {
                i += 1;
                continue;
            }
            let player_flags = self.map.get(ch.x, ch.y).flags;
            let in_safe_or_nomagic =
                (player_flags & (astonia_proto::MF_PEACE | astonia_proto::MF_NOMAGIC)) != 0;
            let kind = self.spell_fields[i].kind.clone();
            match kind {
                SpellFieldKind::FlashAura { power } => {
                    self.spell_fields[i].next_tick = tick + ticks_from_legacy(10);
                    if in_safe_or_nomagic {
                        i += 1;
                        continue;
                    }
                    let targets: Vec<(usize, u16, i32, i32)> = self
                        .npcs
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| {
                            n.is_alive()
                                && !n.is_friendly()
                                && (n.x - ch.x).abs().max((n.y - ch.y).abs()) <= 3
                                && self.map.has_los(ch.x, ch.y, n.x, n.y, |bx, by| {
                                    self.tile_blocks_sight(bx, by)
                                })
                        })
                        .take(2)
                        .map(|(idx, n)| (idx, n.cn, n.x, n.y))
                        .collect();
                    if !targets.is_empty() {
                        sfx = Some(crate::wire::SFX_LIGHTNING);
                    }
                    for (idx, ncn, nx, ny) in targets {
                        let (dmsgs, k) = self.damage_npc_magic_by(
                            idx,
                            Some(owner_cn),
                            ch,
                            power,
                            "Lightning",
                            rates,
                            tick,
                        );
                        self.spawn_lightning_strike(
                            idx,
                            ncn,
                            (nx, ny),
                            ch.x,
                            ch.y,
                            tick,
                            ticks_from_legacy(12),
                        );
                        msgs.extend(dmsgs);
                        if let Some(ki) = k {
                            kills.push(ki);
                        }
                    }
                }
                SpellFieldKind::MovingBall {
                    start_x,
                    start_y,
                    end_x,
                    end_y,
                    start_tick,
                    flight,
                    power,
                } => {
                    self.spell_fields[i].next_tick = tick + ticks_from_legacy(6);
                    let frac = (tick.saturating_sub(start_tick) as f32 / flight.max(1) as f32)
                        .clamp(0.0, 1.0);
                    let bx = start_x + ((end_x - start_x) as f32 * frac).round() as i32;
                    let by = start_y + ((end_y - start_y) as f32 * frac).round() as i32;
                    let targets: Vec<(usize, u16, i32, i32)> = self
                        .npcs
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| {
                            n.is_alive()
                                && !n.is_friendly()
                                && (n.x - bx).abs().max((n.y - by).abs()) <= 3
                                && self.map.has_los(bx, by, n.x, n.y, |tx, ty| {
                                    self.tile_blocks_sight(tx, ty)
                                })
                        })
                        .take(2)
                        .map(|(idx, n)| (idx, n.cn, n.x, n.y))
                        .collect();
                    if !targets.is_empty() {
                        sfx = Some(crate::wire::SFX_LIGHTNING);
                    }
                    for (idx, ncn, nx, ny) in targets {
                        let (dmsgs, k) = self.damage_npc_magic_by(
                            idx,
                            Some(owner_cn),
                            ch,
                            power,
                            "Lightning Ball",
                            rates,
                            tick,
                        );
                        self.spawn_lightning_strike(
                            idx,
                            ncn,
                            (nx, ny),
                            bx,
                            by,
                            tick,
                            ticks_from_legacy(12),
                        );
                        msgs.extend(dmsgs);
                        if let Some(ki) = k {
                            kills.push(ki);
                        }
                    }
                }
                SpellFieldKind::PulseAura { power } => {
                    self.spell_fields[i].next_tick = tick + TICKS;
                    if in_safe_or_nomagic {
                        i += 1;
                        continue;
                    }
                    self.spawn_tile_effect(
                        ch.x,
                        ch.y,
                        &[CEF_PULSE, tick as i32],
                        tick + ticks_from_legacy(16),
                    );
                    let targets: Vec<(usize, u16)> = self
                        .npcs
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| {
                            n.is_alive()
                                && !n.is_friendly()
                                && (n.x - ch.x).abs().max((n.y - ch.y).abs()) <= 4
                                && self.map.has_los(ch.x, ch.y, n.x, n.y, |tx, ty| {
                                    self.tile_blocks_sight(tx, ty)
                                })
                        })
                        .map(|(idx, n)| (idx, n.cn))
                        .collect();
                    let mut gained = 0i32;
                    for (idx, ncn) in targets {
                        self.spawn_char_effect(
                            CEF_PULSEBACK,
                            &[ncn as i32, ch.x, ch.y],
                            tick + ticks_from_legacy(12),
                        );
                        if gained < 2 {
                            gained += 1;
                        }
                        let (dmsgs, k) = self.damage_npc_magic_by(
                            idx,
                            Some(owner_cn),
                            ch,
                            power,
                            "Pulse",
                            rates,
                            tick,
                        );
                        msgs.extend(dmsgs);
                        if let Some(ki) = k {
                            kills.push(ki);
                        }
                    }
                    if gained > 0 {
                        ch.mana = (ch.mana + gained).min(ch.max_mana);
                        sfx.get_or_insert(crate::wire::SFX_BUFF);
                    }
                }
                SpellFieldKind::BurnDot { target_cn, power } => {
                    self.spell_fields[i].next_tick = tick + TICKS;
                    if let Some(idx) = self.npc_idx_by_cn(target_cn) {
                        if self.npcs[idx].is_alive() {
                            let (dmsgs, k) = self.damage_npc_magic_by(
                                idx,
                                Some(owner_cn),
                                ch,
                                power,
                                "Burn",
                                rates,
                                tick,
                            );
                            msgs.extend(dmsgs);
                            if let Some(ki) = k {
                                kills.push(ki);
                                self.spell_fields.swap_remove(i);
                                continue;
                            }
                        } else {
                            self.spell_fields.swap_remove(i);
                            continue;
                        }
                    } else {
                        self.spell_fields.swap_remove(i);
                        continue;
                    }
                }
            }
            i += 1;
        }
        (msgs, kills, sfx)
    }

    /// Spawn a `CEF_STRIKE` lightning arc from `(src_x, src_y)` to `target_idx`.
    /// Attaches to the live enemy `cn` if it survived (so the arc tracks movement), or anchors
    /// to the slain enemy's tile `(nx, ny)` if that hit killed it so the bolt never vanishes!
    #[allow(clippy::too_many_arguments)]
    fn spawn_lightning_strike(
        &mut self,
        target_idx: usize,
        target_cn: u16,
        target_pos: (i32, i32),
        src_x: i32,
        src_y: i32,
        tick: u32,
        dur_ticks: u32,
    ) {
        self.effects.retain(|e| !(e.words[1] == CEF_STRIKE && e.words[2] == target_cn as i32));
        if self.npcs[target_idx].is_alive() {
            self.spawn_char_effect(CEF_STRIKE, &[target_cn as i32, src_x, src_y], tick + dur_ticks);
        } else {
            self.spawn_tile_effect(
                target_pos.0,
                target_pos.1,
                &[CEF_STRIKE, 0, src_x, src_y],
                tick + dur_ticks,
            );
        }
    }

    /// Ignite an NPC with `CEF_BURN` and attach a ticking `BurnDot` field attributed to `owner_cn`.
    pub(crate) fn ignite_npc(
        &mut self,
        idx: usize,
        owner_cn: u16,
        target_cn: u16,
        tick: u32,
        power: i32,
        dur_ticks: u32,
    ) {
        let until = tick + dur_ticks;
        self.npcs[idx].burn_until_tick = until;
        self.spawn_char_effect(CEF_BURN, &[target_cn as i32, tick as i32], until);
        self.spell_fields.retain(
            |f| !matches!(f.kind, SpellFieldKind::BurnDot { target_cn: t, .. } if t == target_cn),
        );
        self.spell_fields.push(ActiveSpellField {
            owner_cn,
            kind: SpellFieldKind::BurnDot { target_cn, power: power.max(1) },
            next_tick: tick + TICKS,
            expires_at_tick: until,
        });
    }
}
