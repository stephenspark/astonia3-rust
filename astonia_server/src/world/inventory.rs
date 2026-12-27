//! Inventory, depot, professions, crafting, gathering, world item use, and shop pricing.

use super::*;
impl World {
    pub fn learn_or_raise_prof(
        ch: &mut CharacterRecord,
        prof_id: usize,
        rates: &WorldRates,
        bless_bonus: i16,
    ) -> Result<String, String> {
        let Some(meta) = PROF_TABLE.iter().find(|p| p.id == prof_id) else {
            return Err("Unknown profession.".into());
        };
        if prof_id == P_LIGHT && ch.prof[P_DARK] > 0 {
            return Err("Cannot learn Light while knowing Dark.".into());
        }
        if prof_id == P_DARK && ch.prof[P_LIGHT] > 0 {
            return Err("Cannot learn Dark while knowing Light.".into());
        }
        let cur = ch.prof[prof_id];
        if cur >= meta.max_level {
            return Err(format!("{} is already at max level ({}).", meta.name, meta.max_level));
        }
        let cost = (meta.base_cost as u32) * 100 * (cur as u32 + 1);
        let avail = ch.exp.saturating_sub(ch.exp_used);
        if avail < cost {
            return Err(format!(
                "Need {cost} EXP to train {} (you have {avail} available).",
                meta.name
            ));
        }
        ch.exp_used = ch.exp_used.saturating_add(cost);
        ch.prof[prof_id] = cur + 1;
        Self::recalc_char_stats(ch, rates, bless_bonus);
        Ok(format!("\u{00B0}c2Trained {} to {} (-{cost} EXP).", meta.name, ch.prof[prof_id]))
    }

    pub fn depot_swap(ch: &mut CharacterRecord, slot: usize) -> Result<(), String> {
        if slot >= MAXDEPOT {
            return Err("Invalid depot slot.".into());
        }
        if let Some(ref ci) = ch.citem {
            if (ci.flags & (IF_NODEPOT | IF_MONEY)) != 0 {
                return Err("You cannot store that item in your depot.".into());
            }
        }
        let old = ch.depot[slot].take();
        ch.depot[slot] = ch.citem.take();
        ch.citem = old;
        Ok(())
    }

    pub fn depot_fast_move(ch: &mut CharacterRecord, slot: usize) -> Result<String, String> {
        if slot >= MAXDEPOT {
            return Err("Invalid depot slot.".into());
        }
        if ch.depot[slot].is_some() {
            if let Some(bag_slot) = Self::find_free_bag_slot(ch) {
                let item = ch.depot[slot].take().unwrap();
                let name = item.name.clone();
                ch.inventory[bag_slot] = Some(item);
                return Ok(format!("Withdrew {name} from depot."));
            }
            return Err("Your backpack is full.".into());
        }
        if let Some(ref ci) = ch.citem {
            if (ci.flags & (IF_NODEPOT | IF_MONEY)) != 0 {
                return Err("You cannot store that item in your depot.".into());
            }
            let item = ch.citem.take().unwrap();
            let name = item.name.clone();
            ch.depot[slot] = Some(item);
            return Ok(format!("Stored {name} in depot."));
        }
        Err("Nothing in that depot slot.".into())
    }

    /// Fast-deposit a backpack item (`inv_slot >= BAG_START`) directly into the first free depot slot.
    pub fn depot_fast_deposit(ch: &mut CharacterRecord, inv_slot: usize) -> Result<String, String> {
        if !(BAG_START..INVENTORYSIZE).contains(&inv_slot) {
            return Err("Unequip an item before storing it in your depot.".into());
        }
        let Some(ref item) = ch.inventory[inv_slot] else {
            return Err("No item in that backpack slot.".into());
        };
        if (item.flags & (IF_NODEPOT | IF_MONEY)) != 0 {
            return Err("You cannot store that item in your depot.".into());
        }
        let Some(free_slot) = ch.depot.iter().position(|s| s.is_none()) else {
            return Err("Your depot is full.".into());
        };
        let item = ch.inventory[inv_slot].take().unwrap();
        let name = item.name.clone();
        ch.depot[free_slot] = Some(item);
        Ok(format!("Stored {name} in depot."))
    }

    pub fn swap_item(
        ch: &mut CharacterRecord,
        slot: usize,
        rates: &WorldRates,
        bless_bonus: i16,
    ) -> Result<(), String> {
        if slot >= INVENTORYSIZE {
            return Err("Invalid slot.".into());
        }
        // Reject spells range (12..30)
        if (12..BAG_START).contains(&slot) {
            return Err("Cannot place items in spell slots.".into());
        }
        // Dropping held gold pouch (`IF_MONEY`) onto any backpack slot returns it cleanly to purse.
        if let Some(ref ci) = ch.citem {
            if (ci.flags & IF_MONEY) != 0 {
                if slot < 12 {
                    return Err("You cannot equip gold.".into());
                }
                let pouch = ch.citem.take().unwrap();
                ch.gold = ch.gold.saturating_add(pouch.value);
                return Ok(());
            }
        }
        if slot < 12 {
            if let Some(ref citem) = ch.citem {
                can_equip(citem, slot, &ch.inventory, &ch.base_values, ch.level, ch.class_id)?;
            }
        }
        let old = ch.inventory[slot].take();
        ch.inventory[slot] = ch.citem.take();
        ch.citem = old;
        Self::recalc_char_stats(ch, rates, bless_bonus);
        Ok(())
    }

    pub fn enhance_item_with_orb_prof(
        target: &mut ItemInstance,
        orb: &ItemInstance,
        miner_prof: u8,
    ) -> Result<String, String> {
        if (target.flags & IF_WEAR) == 0 {
            return Err("Orbs can only enhance wearable equipment.".into());
        }
        if (target.flags & IF_NOENHANCE) != 0 {
            return Err("This item resists enhancement.".into());
        }
        if orb.drdata.is_empty() {
            return Err("That orb holds no enchantment.".into());
        }
        let skill_v = orb.drdata[0] as usize;
        if skill_v >= V_MAX {
            return Err("Invalid orb enchantment.".into());
        }
        let amount = orb.drdata.get(1).copied().unwrap_or(3).max(1) as i16;
        let smith_bonus = (miner_prof / 4).min(6) as i16;
        let cap = (if (target.flags & IF_BEYONDMAXMOD) != 0 { 50 } else { 20 }) + smith_bonus;

        // Check existing positive modifier slot for the same skill.
        for (mi, mv) in target.mods.iter_mut() {
            if *mi == skill_v as i16 && *mv > 0 {
                if *mv >= cap && skill_v != V_ARMOR && skill_v != V_WEAPON {
                    return Err(format!(
                        "{} is already at the modifier cap (+{cap}).",
                        SKILL_TABLE[skill_v].name
                    ));
                }
                let next = if skill_v == V_ARMOR || skill_v == V_WEAPON {
                    mv.saturating_add(amount)
                } else {
                    mv.saturating_add(amount).min(cap)
                };
                let added = next - *mv;
                *mv = next;
                return Ok(format!(
                    "\u{00B0}c2Enhanced {}: +{added} {} (total +{next}).",
                    target.name, SKILL_TABLE[skill_v].name
                ));
            }
        }

        let pos_count = target.mods.iter().filter(|&&(mi, mv)| mi >= 0 && mv > 0).count();
        let max_mods = if (target.flags & IF_BEYONDBOUNDS) != 0 { 5 } else { 3 };
        if pos_count >= max_mods {
            return Err("This item cannot hold any more modifiers.".into());
        }
        let Some(slot) = target.mods.iter_mut().find(|s| s.0 == 0 && s.1 == 0) else {
            return Err("This item has no free modifier slots.".into());
        };
        let applied =
            if skill_v == V_ARMOR || skill_v == V_WEAPON { amount } else { amount.min(cap) };
        *slot = (skill_v as i16, applied);
        Ok(format!("\u{00B0}c2Enhanced {}: +{applied} {}!", target.name, SKILL_TABLE[skill_v].name))
    }

    pub fn enhance_item_with_metal_prof(
        target: &mut ItemInstance,
        metal: &ItemInstance,
        miner_prof: u8,
    ) -> Result<String, String> {
        if (target.flags & IF_WEAR) == 0 {
            return Err("Silver and Gold can only enhance wearable equipment.".into());
        }
        if (target.flags & IF_NOENHANCE) != 0 {
            return Err("This item resists enhancement.".into());
        }
        let kind = metal.drdata.first().copied().unwrap_or(1);
        let units = if metal.drdata.len() >= 5 {
            u32::from_le_bytes([metal.drdata[1], metal.drdata[2], metal.drdata[3], metal.drdata[4]])
                .max(1)
        } else {
            1
        };
        let smith_extra = (miner_prof / 5).min(4) as i16;
        let (label, boost) = if kind == 2 {
            ("Gilded", (((units / 25).max(1) * 2).min(8) as i16).saturating_add(smith_extra))
        } else {
            ("Silvered", ((units / 25).clamp(1, 4) as i16).saturating_add(smith_extra / 2))
        };

        let mut applied_desc = String::new();
        for (mi, mv) in target.mods.iter_mut() {
            if *mi == V_WEAPON as i16 && *mv > 0 {
                *mv = mv.saturating_add(boost);
                applied_desc = format!("+{boost} Weapon");
                break;
            }
            if *mi == V_ARMOR as i16 && *mv > 0 {
                let arm_add = boost.saturating_mul(10);
                *mv = mv.saturating_add(arm_add);
                applied_desc = format!("+{:.2} Armor", arm_add as f32 / 20.0);
                break;
            }
        }
        if applied_desc.is_empty() {
            if let Some((mi, mv)) = target.mods.iter_mut().find(|(mi, mv)| *mi >= 0 && *mv > 0) {
                *mv = mv.saturating_add(boost);
                applied_desc = format!("+{boost} {}", SKILL_TABLE[*mi as usize].name);
            } else if let Some(slot) = target.mods.iter_mut().find(|s| s.0 == 0 && s.1 == 0) {
                *slot = (V_HP as i16, boost);
                applied_desc = format!("+{boost} Hitpoints");
            }
        }
        let tag = format!(" ({label})");
        if !target.description.contains(&tag) {
            target.description.push_str(&tag);
        }
        Ok(format!("\u{00B0}c2{label} {} ({applied_desc})!", target.name))
    }

    pub fn brew_potion(
        ch: &mut CharacterRecord,
        recipe: &str,
        templates: &TemplateCatalog,
    ) -> Result<String, String> {
        let kind = match recipe.trim().to_ascii_lowercase().as_str() {
            "heal" | "healing" | "hp" => "healing",
            "mana" | "mp" => "mana",
            "combo" | "both" => "combo",
            "elixir" | "might" | "buff" | "power" => "elixir",
            _ => return Err("Recipes: /brew healing | /brew mana | /brew combo | /brew elixir (needs 1 empty flask + 1 alc_* herb).".into()),
        };
        let flask_slot = ch.inventory.iter().enumerate().find_map(|(i, o)| {
            o.as_ref().and_then(|it| {
                let is_empty_flask = it.template_key.starts_with("empty_potion")
                    || (it.driver == 32 && it.mods.iter().all(|&(mi, mv)| mi < 0 || mv <= 0));
                is_empty_flask.then_some(i)
            })
        });
        let Some(fslot) = flask_slot else {
            return Err("You need an Empty Potion flask in your backpack.".into());
        };
        let citem_is_herb = ch
            .citem
            .as_ref()
            .map(|it| it.template_key.starts_with("alc_") || it.id == 0x0100_0043)
            .unwrap_or(false);
        let ing_slot = if citem_is_herb {
            None
        } else {
            ch.inventory.iter().enumerate().find_map(|(i, o)| {
                o.as_ref().and_then(|it| {
                    (i != fslot && (it.template_key.starts_with("alc_") || it.id == 0x0100_0043))
                        .then_some(i)
                })
            })
        };
        let ing_in_citem = citem_is_herb;
        if ing_slot.is_none() && !ing_in_citem {
            return Err("You need a gathered herb/berry/mushroom (alc_*) to brew.".into());
        }
        let alch = ch.prof[P_ALCHEMIST];
        let tier = if alch >= 15 {
            3
        } else if alch >= 5 {
            2
        } else {
            1
        };
        let potion = if kind == "elixir" {
            let bonus: u8 = match tier {
                1 => 4,
                2 => 8,
                _ => 12,
            };
            let dur_secs: u16 = match tier {
                1 => 120,
                2 => 180,
                _ => 240,
            };
            let [dlo, dhi] = dur_secs.to_le_bytes();
            let title = match tier {
                1 => "Minor Elixir of Might",
                2 => "Elixir of Might",
                _ => "Grand Elixir of Might",
            };
            ItemInstance {
                template_key: format!("stat_elixir{tier}"),
                name: title.into(),
                description: format!(
                    "Boosts core attributes (+{bonus} WIS/INT/AGI/STR) for {dur_secs}s."
                ),
                sprite: 10299 + (tier as u32 - 1),
                flags: IF_TAKE | IF_USE,
                value: 250 * tier as u32,
                driver: 14,
                drdata: vec![tier as u8, bonus, dlo, dhi],
                ..ItemInstance::default()
            }
        } else {
            let out_key = format!("{kind}_potion{tier}");
            let Some(tpl) = templates.items.get(&out_key) else {
                return Err(format!("Potion template '{out_key}' not found."));
            };
            ItemInstance::from_template(tpl)
        };
        let name = potion.name.clone();
        if let Some(islot) = ing_slot {
            ch.inventory[islot] = None;
        } else {
            ch.citem = None;
        }
        ch.inventory[fslot] = Some(potion);
        Ok(format!("\u{00B0}c2Brewed {name} (Tier {tier})!"))
    }

    pub fn use_inventory_item(
        ch: &mut CharacterRecord,
        slot: usize,
        templates: &TemplateCatalog,
    ) -> Result<InvUseOutcome, String> {
        let plain = |msg: String| InvUseOutcome {
            msg,
            teleported: false,
            cured_afflictions: false,
            potion_buff: None,
        };
        if slot >= INVENTORYSIZE {
            return Err("Invalid slot.".into());
        }
        let Some(item) = ch.inventory[slot].clone() else {
            return Err("No item in that slot.".into());
        };
        // Interactive orb / metal enhancement: bag orb/metal + held wearable on cursor.
        if item.driver == 83 {
            let Some(mut target) = ch.citem.take() else {
                return Err("Hold a piece of equipment on your cursor, then use the orb.".into());
            };
            match Self::enhance_item_with_orb_prof(&mut target, &item, ch.prof[P_MINER]) {
                Ok(msg) => {
                    ch.citem = Some(target);
                    ch.inventory[slot] = None;
                    return Ok(plain(msg));
                }
                Err(e) => {
                    ch.citem = Some(target);
                    return Err(e);
                }
            }
        }
        if item.driver == 61 {
            let Some(mut target) = ch.citem.take() else {
                return Err("Hold a piece of equipment on your cursor, then use the metal.".into());
            };
            match Self::enhance_item_with_metal_prof(&mut target, &item, ch.prof[P_MINER]) {
                Ok(msg) => {
                    ch.citem = Some(target);
                    ch.inventory[slot] = None;
                    return Ok(plain(msg));
                }
                Err(e) => {
                    ch.citem = Some(target);
                    return Err(e);
                }
            }
        }
        // Alchemy Flasks & Buff Potions (`driver == 32`, `IDR_FLASK`):
        // - Empty flasks (`empty_potion1..3`): interactive herb brewing on cursor, else `/brew` hint.
        // - Filled alchemy potions (`Ambrosia API22/LMI22`, `flash*`, `immunity*`, etc.): drink for
        //   a timed attribute buff and leave behind the matching empty flask.
        if item.driver == 32 {
            let is_empty = item.template_key.starts_with("empty_potion")
                || item.mods.iter().all(|&(mi, mv)| mi < 0 || mv <= 0);
            if is_empty {
                if let Some(ref ing) = ch.citem {
                    if ing.template_key.starts_with("alc_") || ing.id == 0x0100_0043 {
                        let recipe = if ing.template_key.contains("mushroom") {
                            "healing"
                        } else if ing.template_key.contains("berry") {
                            "combo"
                        } else {
                            "mana"
                        };
                        return Self::brew_potion(ch, recipe, templates).map(plain);
                    }
                }
                return Err(
                    "Hold an herb/berry/mushroom or use /brew healing|mana|combo|elixir.".into()
                );
            }
            let size = item.drdata.first().copied().unwrap_or(1).clamp(1, 3);
            let max_mod = item
                .mods
                .iter()
                .filter(|&&(mi, mv)| mi >= 0 && mv > 0)
                .map(|&(_, mv)| mv)
                .max()
                .unwrap_or(12);
            let bonus = (max_mod / 2).clamp(4, 20);
            ch.hp = (ch.hp + 15).min(ch.max_hp);
            ch.mana = (ch.mana + 15).min(ch.max_mana);
            let empty_key = format!("empty_potion{size}");
            ch.inventory[slot] = templates.items.get(&empty_key).map(ItemInstance::from_template);
            return Ok(InvUseOutcome {
                msg: format!(
                    "\u{00B0}c2You drink the {}! (+{bonus} to attributes for 180s)",
                    item.name
                ),
                teleported: false,
                cured_afflictions: false,
                potion_buff: Some((bonus, 180)),
            });
        }
        // Stat-buff elixirs (driver == 14): drdata = [tier, bonus, dur_secs_lo, dur_secs_hi]
        if item.driver == 14 {
            let tier = item.drdata.first().copied().unwrap_or(1).clamp(1, 3);
            let bonus = item.drdata.get(1).copied().unwrap_or(4).max(1) as i16;
            let dur_secs = if item.drdata.len() >= 4 {
                u16::from_le_bytes([item.drdata[2], item.drdata[3]]).max(30) as u32
            } else {
                120
            };
            let empty_key = format!("empty_potion{tier}");
            ch.inventory[slot] = templates.items.get(&empty_key).map(ItemInstance::from_template);
            return Ok(InvUseOutcome {
                msg: format!(
                    "\u{00B0}c2You drink the {}! (+{bonus} to attributes for {dur_secs}s)",
                    item.name
                ),
                teleported: false,
                cured_afflictions: false,
                potion_buff: Some((bonus, dur_secs)),
            });
        }
        // Potions (driver == 1): drdata = [size, hp, mana, endurance]
        if item.driver == 1 && item.drdata.len() >= 4 {
            let size = item.drdata[0];
            let d_hp = item.drdata[1] as i32;
            let d_mana = item.drdata[2] as i32;
            let d_end = item.drdata[3] as i32;
            ch.hp = (ch.hp + d_hp).min(ch.max_hp);
            ch.mana = (ch.mana + d_mana).min(ch.max_mana);
            ch.endurance = (ch.endurance + d_end).min(ch.max_endurance);
            let mod_bonus =
                item.mods.iter().filter(|&&(mi, mv)| mi >= 0 && mv > 0).map(|&(_, mv)| mv).max();
            let empty_key = format!("empty_potion{}", size.clamp(1, 3));
            ch.inventory[slot] = templates.items.get(&empty_key).map(ItemInstance::from_template);
            return Ok(InvUseOutcome {
                msg: format!("\u{00B0}c2You drink the {}.", item.name),
                teleported: false,
                cured_afflictions: false,
                potion_buff: mod_bonus.map(|b| (b, 120)),
            });
        }
        // Cure Poison & specialty drinks (driver == 88):
        // arg 0x08..=0x0e are tavern drinks (mild invigorating buff); arg 0x00..=0x04 cure poison/burn.
        if item.driver == 88 {
            let code = item.drdata.first().copied().unwrap_or(0);
            let heal = 6.min((ch.max_hp - ch.hp).max(0));
            ch.hp = (ch.hp + heal).min(ch.max_hp);
            ch.inventory[slot] =
                templates.items.get("empty_potion1").map(ItemInstance::from_template);
            if (0x08..=0x0e).contains(&code) {
                return Ok(InvUseOutcome {
                    msg: format!(
                        "\u{00B0}c2You drink the {} and feel invigorated (+2 attributes for 60s).",
                        item.name
                    ),
                    teleported: false,
                    cured_afflictions: false,
                    potion_buff: Some((2, 60)),
                });
            }
            return Ok(InvUseOutcome {
                msg: format!("\u{00B0}c2You drink the {} and feel the toxins clear.", item.name),
                teleported: false,
                cured_afflictions: true,
                potion_buff: None,
            });
        }
        // Underwater Breathing Potion (`driver == 128`, e.g. `lizard_underwater_potion`)
        if item.driver == 128 {
            ch.hp = (ch.hp + 20).min(ch.max_hp);
            ch.endurance = (ch.endurance + 20).min(ch.max_endurance);
            ch.inventory[slot] =
                templates.items.get("empty_potion1").map(ItemInstance::from_template);
            return Ok(InvUseOutcome {
                msg: "\u{00B0}c2You drink the Underwater Potion and can breathe freely beneath the waves! (+3 attributes for 180s)".into(),
                teleported: false,
                cured_afflictions: false,
                potion_buff: Some((3, 180)),
            });
        }
        // Picked Regional Flowers (`driver == 130`, e.g. Horentia / Immani / Jamana)
        if item.driver == 130 {
            ch.hp = (ch.hp + 10).min(ch.max_hp);
            ch.mana = (ch.mana + 10).min(ch.max_mana);
            ch.inventory[slot] = None;
            return Ok(plain(format!(
                "\u{00B0}c2You crush the fragrant {} petals, restoring +10 HP and +10 Mana.",
                item.name
            )));
        }
        // Activatable Skirmish/Battle/War Rings (`driver == 132`, `mis_ring1..12`)
        if item.driver == 132 {
            let mut ring = item;
            if ring.drdata.len() < 3 {
                ring.drdata.resize(3, 0);
            }
            let boost = (ring.drdata[2] as i16).clamp(4, 20);
            let activating = ring.drdata[0] == 0;
            ring.drdata[0] = if activating { 1 } else { 0 };
            let target_val = if activating { boost } else { 1 };
            for (mi, mv) in ring.mods.iter_mut() {
                if *mi >= 0 && *mv > 0 {
                    *mv = target_val;
                }
            }
            let rname = ring.name.clone();
            ch.inventory[slot] = Some(ring);
            return Ok(plain(if activating {
                format!("\u{00B0}c2Activated {rname}! Combat enchantments surge (+{boost})!")
            } else {
                format!("Deactivated {rname}.")
            }));
        }
        // Mission Potions of Offense & Defense (`driver == 133`, `mis_pot1..12`)
        if item.driver == 133 {
            if item.min_level > 0 && ch.level < item.min_level as i32 && !ch.is_admin {
                return Err(format!("Requires level {} to drink {}.", item.min_level, item.name));
            }
            let max_mod = item
                .mods
                .iter()
                .filter(|&&(mi, mv)| mi >= 0 && mv > 0)
                .map(|&(_, mv)| mv)
                .max()
                .unwrap_or(30);
            let bonus = (max_mod / 4).clamp(6, 16);
            ch.inventory[slot] =
                templates.items.get("empty_potion1").map(ItemInstance::from_template);
            return Ok(InvUseOutcome {
                msg: format!(
                    "\u{00B0}c2You drink {}! (+{bonus} to attributes for 180s)",
                    item.name
                ),
                teleported: false,
                cured_afflictions: false,
                potion_buff: Some((bonus, 180)),
            });
        }
        // Sweet Lollipop (`driver == 64`, `xmaspop`)
        if item.driver == 64 {
            ch.hp = (ch.hp + 15).min(ch.max_hp);
            ch.mana = (ch.mana + 15).min(ch.max_mana);
            ch.endurance = (ch.endurance + 15).min(ch.max_endurance);
            ch.inventory[slot] = None;
            return Ok(InvUseOutcome {
                msg: format!("\u{00B0}c2You enjoy the {}! (+2 attributes for 90s)", item.name),
                teleported: false,
                cured_afflictions: false,
                potion_buff: Some((2, 90)),
            });
        }
        // Arena / Casino Chips (`driver == 136`): redeem Bronze/Silver/Gold Chips directly for Gold.
        if item.driver == 136 {
            let count = if item.drdata.len() >= 4 {
                u32::from_le_bytes([item.drdata[0], item.drdata[1], item.drdata[2], item.drdata[3]])
                    .max(1)
            } else {
                1
            };
            let unit_val = match item.id {
                0x0100_00ae => 10_000,
                0x0100_00ad => 1_000,
                _ => 100,
            };
            let payout = item.value.max(count.saturating_mul(unit_val));
            ch.gold = ch.gold.saturating_add(payout);
            ch.inventory[slot] = None;
            return Ok(plain(format!("\u{00B0}c2Redeemed {} for {payout} Gold!", item.name)));
        }
        // Torches (`driver == 12`, e.g. `torch`, `blue_torch`, `green_torch`): toggle lit/unlit.
        // In classic `gfx.pak` + `sprite/anim.rs`, unlit torch sprites are odd (`50023`, `59799`,
        // `59801`) and lit animated torch sprites are `unlit - 1` (`50022`, `59798`, `59800`).
        // (`50024` is an apple!) Also self-heal any legacy saved torch stuck at `50024`.
        if item.driver == 12 {
            let mut torch = item;
            if torch.drdata.is_empty() {
                torch.drdata.push(0);
            }
            let lighting = torch.drdata[0] == 0;
            torch.drdata[0] = if lighting { 1 } else { 0 };
            if torch.sprite == 50024 {
                torch.sprite = if lighting { 50022 } else { 50023 };
            } else if lighting {
                torch.sprite = torch.sprite.saturating_sub(1);
            } else {
                torch.sprite = torch.sprite.saturating_add(1);
            }
            let light_val: i16 = if lighting { 200 } else { 1 };
            let mut found_light = false;
            for (mi, mv) in torch.mods.iter_mut() {
                if *mi == astonia_proto::V_LIGHT as i16 {
                    *mv = light_val;
                    found_light = true;
                    break;
                }
            }
            if !found_light {
                torch.mods[0] = (astonia_proto::V_LIGHT as i16, light_val);
            }
            let tname = torch.name.clone();
            ch.inventory[slot] = Some(torch);
            return Ok(plain(if lighting {
                format!("\u{00B0}c2You light the {tname}.")
            } else {
                format!("You extinguish the {tname}.")
            }));
        }
        // Readable books & notes in inventory (`driver == 16`, `driver == 85`, `driver == 94`, `driver == 192`, `driver == 197`).
        if matches!(item.driver, 16 | 85 | 94 | 192 | 197) {
            return Ok(plain(Self::format_book_text(&item)));
        }
        // Nomad Bone Dice (`driver == 95`): classic 3d6 roll announced to chat.
        if item.driver == 95 {
            let seed = (ch.exp ^ (ch.x as u32).wrapping_mul(31) ^ (ch.y as u32).wrapping_mul(97))
                .wrapping_add(slot as u32 * 13);
            let d1 = (seed % 6) + 1;
            let d2 = ((seed / 7) % 6) + 1;
            let d3 = ((seed / 43) % 6) + 1;
            let sum = d1 + d2 + d3;
            return Ok(plain(format!(
                "\u{00B0}c5You toss the {}: \u{00B0}c2[{d1}] [{d2}] [{d3}] = {sum}!",
                item.name
            )));
        }
        // Nomad Salt (`driver == 96`): prized trade good.
        if item.driver == 96 {
            return Ok(plain(format!(
                "\u{00B0}c5{}: \u{00B0}c0{} (Valuable trade salt — sell to any merchant for silver.)",
                item.name, item.description
            )));
        }
        // Ice Palace Key Parts (`driver == 59`): combine all 6 parts (`palace_key_part1..6`) into `palace_key_full`.
        if item.driver == 59 {
            if item.template_key.eq_ignore_ascii_case("palace_key_full") {
                return Ok(plain(
                    "\u{00B0}c5Palace Key: \u{00B0}c0Unlocks the sealed gates of the Ice Palace."
                        .into(),
                ));
            }
            let needed = [
                "palace_key_part1",
                "palace_key_part2",
                "palace_key_part3",
                "palace_key_part4",
                "palace_key_part5",
                "palace_key_part6",
            ];
            let mut found_slots: Vec<usize> = Vec::new();
            for key in needed {
                if let Some(idx) = ch
                    .inventory
                    .iter()
                    .enumerate()
                    .find(|(_, o)| o.as_ref().is_some_and(|it| it.template_key == key))
                    .map(|(i, _)| i)
                {
                    found_slots.push(idx);
                }
            }
            if found_slots.len() == needed.len() {
                if let Some(tpl) = templates.items.get("palace_key_full") {
                    for idx in found_slots {
                        ch.inventory[idx] = None;
                    }
                    ch.inventory[slot] = Some(ItemInstance::from_template(tpl));
                    return Ok(plain(
                        "\u{00B0}c2All six key shards fuse into the complete Palace Key!".into(),
                    ));
                }
            }
            return Ok(plain(format!(
                "\u{00B0}c5Palace Key Part ({}/6 collected): \u{00B0}c0Gather all 6 parts and use one to forge the Palace Key.",
                found_slots.len()
            )));
        }
        // Caligar Golem Key Parts (`driver == 146`): combine all 3 orange parts into `key11_13` (`Knoger Key 1`).
        if item.driver == 146 {
            let needed = ["Golem_key_part1", "Golem_key_part2", "Golem_key_part3"];
            let mut found_slots: Vec<usize> = Vec::new();
            for key in needed {
                if let Some(idx) = ch
                    .inventory
                    .iter()
                    .enumerate()
                    .find(|(_, o)| {
                        o.as_ref().is_some_and(|it| it.template_key.eq_ignore_ascii_case(key))
                    })
                    .map(|(i, _)| i)
                {
                    found_slots.push(idx);
                }
            }
            if found_slots.len() == needed.len() {
                if let Some(tpl) = templates.items.get("key11_13") {
                    for idx in found_slots {
                        ch.inventory[idx] = None;
                    }
                    ch.inventory[slot] = Some(ItemInstance::from_template(tpl));
                    return Ok(plain(
                        "\u{00B0}c2The three orange shards click together into Knoger Key 1!"
                            .into(),
                    ));
                }
            }
            return Ok(plain(format!(
                "\u{00B0}c5Golem Key Part ({}/3 collected): \u{00B0}c0Collect all 3 orange key parts to assemble the finished key.",
                found_slots.len()
            )));
        }
        // Shrike Amulet 3-part bitmask combiner (`driver == 118`: `shrike_amulet1..3`, bits 0x01|0x02|0x04)
        if item.driver == 118 {
            let cur_mask = item.drdata.first().copied().unwrap_or(0);
            if cur_mask == 0x07 {
                return Ok(plain(
                    "\u{00B0}c5Shrike's Amulet: \u{00B0}c0The completed silver amulet shimmers with moonlight."
                        .into(),
                ));
            }
            let mut mask = cur_mask;
            let mut consume_slots: Vec<usize> = Vec::new();
            for (i, o) in ch.inventory.iter().enumerate() {
                if i == slot {
                    continue;
                }
                if let Some(it) = o {
                    if it.driver == 118 {
                        let b = it.drdata.first().copied().unwrap_or(0);
                        if (mask | b) != mask {
                            mask |= b;
                            consume_slots.push(i);
                        }
                    }
                }
            }
            if mask == 0x07 {
                for idx in consume_slots {
                    ch.inventory[idx] = None;
                }
                let mut completed = item;
                completed.name = "Shrike's Amulet".into();
                completed.description =
                    "The completed Amulet of Shrike, glowing with silver moonlight.".into();
                completed.drdata = vec![0x07];
                completed.flags |= astonia_proto::IF_WNNECK;
                completed.mods[0] = (V_WIS as i16, 3);
                completed.mods[1] = (V_INT as i16, 3);
                ch.inventory[slot] = Some(completed);
                return Ok(plain(
                    "\u{00B0}c2The Crystal, Silver Chain, and Crescent Charm fuse into Shrike's Amulet (+3 WIS, +3 INT)!"
                        .into(),
                ));
            }
            return Ok(plain(format!(
                "\u{00B0}c5Shrike Amulet Piece ({}/3 parts): \u{00B0}c0Find the Crystal, Silver Chain, and Crescent Charm to assemble Shrike's Amulet.",
                mask.count_ones()
            )));
        }
        // Mine Gateway Key 4-part bitmask combiner (`driver == 126`: `mine_gateway_key_part1..4`, bits 0x0F)
        if item.driver == 126 {
            let cur_mask = item.drdata.first().copied().unwrap_or(0);
            if cur_mask == 0x0F {
                return Ok(plain(
                    "\u{00B0}c5Mine Gateway Key: \u{00B0}c0Unlocks the Mine Gateway.".into(),
                ));
            }
            let mut mask = cur_mask;
            let mut consume_slots: Vec<usize> = Vec::new();
            for (i, o) in ch.inventory.iter().enumerate() {
                if i == slot {
                    continue;
                }
                if let Some(it) = o {
                    if it.driver == 126 {
                        let b = it.drdata.first().copied().unwrap_or(0);
                        if (mask | b) != mask {
                            mask |= b;
                            consume_slots.push(i);
                        }
                    }
                }
            }
            if mask == 0x0F {
                for idx in consume_slots {
                    ch.inventory[idx] = None;
                }
                let mut key = item;
                key.name = "Mine Gateway Key".into();
                key.description = "The assembled four-part Mine Gateway Key.".into();
                key.drdata = vec![0x0F];
                key.id = 0x0100_0052;
                ch.inventory[slot] = Some(key);
                return Ok(plain(
                    "\u{00B0}c2All four fragments lock together into the Mine Gateway Key!".into(),
                ));
            }
            return Ok(plain(format!(
                "\u{00B0}c5Mine Gateway Key Part ({}/4 parts): \u{00B0}c0Collect all 4 parts to assemble the Mine Gateway Key.",
                mask.count_ones()
            )));
        }
        // Ice Palace Teleport Scroll (`driver == 55`, `ice_scroll`): recalls safely to bound rest square.
        if item.driver == 55 {
            ch.x = ch.rest_x.clamp(1, 254);
            ch.y = ch.rest_y.clamp(1, 254);
            ch.inventory[slot] = None;
            return Ok(InvUseOutcome {
                msg: "\u{00B0}c5Frosty light swirls around you, carrying you back to safety!"
                    .into(),
                teleported: true,
                cured_afflictions: true,
                potion_buff: None,
            });
        }
        // Spade (`driver == 77`, Zones 16 & 29): dig the earth at your feet for buried silver/clues.
        if item.driver == 77 {
            let h = ((ch.x as u32).wrapping_mul(73) ^ (ch.y as u32).wrapping_mul(137)) % 10;
            if h < 3 {
                let silver = 15 + h * 10;
                ch.gold = ch.gold.saturating_add(silver);
                return Ok(plain(format!(
                    "\u{00B0}c2You dig into the soil with your Spade and unearth {silver} silver!"
                )));
            }
            return Ok(plain(
                "You dig around with your Spade, turning up only roots and pebbles.".into(),
            ));
        }
        // Melting Ice Key (`driver == 52`) & Bone Bridge Bone (`driver == 89`)
        if item.driver == 52 {
            return Ok(plain(
                "\u{00B0}c5Ice Key: \u{00B0}c0A chilling key carved of solid ice — hurry to the Ice Palace gates before it melts!"
                    .into(),
            ));
        }
        if item.driver == 89 {
            return Ok(plain(
                "\u{00B0}c5Bone: \u{00B0}c0An ancient bleached bone. Place it on a Bone Bridge pedestal to unseal the walls."
                    .into(),
            ));
        }
        // Labyrinth Brownberry (`driver == 193`): restores HP/Endurance and grants a hardy buff.
        if item.driver == 193 {
            ch.hp = (ch.hp + 25).min(ch.max_hp);
            ch.endurance = (ch.endurance + 25).min(ch.max_endurance);
            ch.inventory[slot] = None;
            return Ok(InvUseOutcome {
                msg: format!(
                    "\u{00B0}c2You eat the {} (+25 HP/End, +3 attributes for 90s).",
                    item.name
                ),
                teleported: false,
                cured_afflictions: false,
                potion_buff: Some((3, 90)),
            });
        }
        // Combinable quest parts (driver == 29): combine matching pieces via cursor or 3 Sun Amulet parts in bag.
        if item.driver == 29 {
            if let Some(ref held) = ch.citem {
                if held.driver == 29 && held.template_key != item.template_key {
                    let target_key = if item.name.to_ascii_lowercase().contains("sun amulet")
                        || item.template_key.starts_with("sun_amulet")
                    {
                        "sun_amulet123"
                    } else {
                        item.template_key.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_')
                    };
                    if let Some(tpl) = templates.items.get(target_key) {
                        let combined = ItemInstance::from_template(tpl);
                        let cname = combined.name.clone();
                        ch.citem = Some(combined);
                        ch.inventory[slot] = None;
                        return Ok(plain(format!("\u{00B0}c2You join the pieces into {cname}!")));
                    }
                }
            }
            if item.name.to_ascii_lowercase().contains("sun amulet") {
                let sun_slots: Vec<usize> = ch
                    .inventory
                    .iter()
                    .enumerate()
                    .filter_map(|(i, o)| {
                        o.as_ref().and_then(|it| {
                            (it.driver == 29 && it.name.to_ascii_lowercase().contains("sun amulet"))
                                .then_some(i)
                        })
                    })
                    .take(3)
                    .collect();
                if sun_slots.len() >= 3 {
                    if let Some(tpl) = templates.items.get("sun_amulet123") {
                        for idx in sun_slots {
                            ch.inventory[idx] = None;
                        }
                        ch.inventory[slot] = Some(ItemInstance::from_template(tpl));
                        return Ok(plain(
                            "\u{00B0}c2You assemble the three pieces into the Sun Amulet!".into(),
                        ));
                    }
                }
            }
            return Ok(plain(format!(
                "\u{00B0}c5{}: \u{00B0}c0{} (Gather the matching parts to combine or turn in.)",
                item.name, item.description
            )));
        }
        // Scrolls of Recall (driver == 13): drdata[0] is the canonical max level cap.
        if item.driver == 13 || item.name.to_ascii_lowercase().contains("recall") {
            let max_lvl = item.drdata.first().copied().unwrap_or(0) as i32;
            if item.driver == 13 && max_lvl > 0 && ch.level > max_lvl {
                return Err(format!(
                    "You are too experienced for this recall scroll (max Lv.{max_lvl})."
                ));
            }
            ch.x = ch.rest_x.clamp(1, 254);
            ch.y = ch.rest_y.clamp(1, 254);
            ch.inventory[slot] = None;
            return Ok(InvUseOutcome {
                msg: "\u{00B0}c5A warm light carries you back to your bound rest square.".into(),
                teleported: true,
                cured_afflictions: false,
                potion_buff: None,
            });
        }
        // Edible Apples (`village_apple` / fruit food items).
        if item.template_key == "village_apple" || item.name.eq_ignore_ascii_case("apple") {
            ch.hp = (ch.hp + 10).min(ch.max_hp);
            ch.endurance = (ch.endurance + 10).min(ch.max_endurance);
            ch.inventory[slot] = None;
            return Ok(plain(format!(
                "\u{00B0}c2You eat the {}, restoring +10 HP and +10 Endurance.",
                item.name
            )));
        }
        Err(format!("You cannot use {}.", item.name))
    }

    fn format_book_text(item: &ItemInstance) -> String {
        let code = item.drdata.first().copied().unwrap_or(0);
        let lore = match code {
            0x2a => "A hurried note from the Cameron thieves: 'Meet Sanoa in market street. Keep the keys hidden from the guards.'",
            0x18 => "The heavy tome chronicles the Founding of Astonia, the Five Pentagrams, and the Pact of Ishtar.",
            0x1f => "Ancient runes describe elemental resonance: Fire consumes, Lightning arcs through nearby foes, and Freeze stills the boldest warrior.",
            _ if item.template_key.contains("palace") => {
                "Royal Ice Palace records speak of three amulet shards guarded within the frozen halls."
            }
            _ if item.template_key.contains("runes") => {
                "Arcane glyphs glow softly along the parchment, hinting at hidden levers in the labyrinth."
            }
            _ if !item.description.is_empty() => item.description.as_str(),
            _ => "The weathered pages are filled with faded Astonian script.",
        };
        let title = if item.name.is_empty() { "Tome" } else { item.name.as_str() };
        format!("\u{00B0}c5[{title}]: \u{00B0}c0{lore}")
    }

    pub fn player_take_item(
        &mut self,
        ch: &mut CharacterRecord,
        x: i32,
        y: i32,
    ) -> Result<String, String> {
        let Some(wi) = self.items.get(&(x, y)) else {
            return Err("Nothing to take there.".into());
        };
        if (wi.item.flags & IF_TAKE) == 0 && (wi.item.flags & IF_MONEY) == 0 {
            return Err("You cannot pick that up.".into());
        }
        if (wi.item.flags & IF_MONEY) != 0 {
            let val = wi.item.value;
            let removed = self.items.remove(&(x, y)).unwrap();
            self.mark_items_dirty();
            ch.gold = ch.gold.saturating_add(val);
            return Ok(format!("\u{00B0}c2Picked up {} gold.", removed.item.value));
        }
        if ch.citem.is_none() {
            let removed = self.items.remove(&(x, y)).unwrap();
            self.mark_items_dirty();
            let name = removed.item.name.clone();
            ch.citem = Some(removed.item);
            return Ok(format!("Picked up {name}."));
        }
        if let Some(slot) = Self::find_free_bag_slot(ch) {
            let removed = self.items.remove(&(x, y)).unwrap();
            self.mark_items_dirty();
            let name = removed.item.name.clone();
            ch.inventory[slot] = Some(removed.item);
            return Ok(format!("Picked up {name}."));
        }
        Err("Your backpack is full.".into())
    }

    pub fn player_drop_item(
        &mut self,
        ch: &mut CharacterRecord,
        x: i32,
        y: i32,
        tick: u32,
    ) -> Result<String, String> {
        let Some(item) = ch.citem.clone() else {
            return Err("You are not holding an item.".into());
        };
        if (item.flags & (IF_QUEST | astonia_proto::IF_NODROP)) != 0 {
            return Err("You cannot drop that item.".into());
        }
        if self.map.is_blocked(x, y) || self.items.contains_key(&(x, y)) {
            return Err("You cannot drop that here.".into());
        }
        ch.citem = None;
        let name = item.name.clone();
        self.items.insert(
            (x, y),
            WorldItem {
                closed_sprite: item.sprite,
                item,
                is_door_open: false,
                decay_at_tick: Some(tick + 5 * 60 * TICKS),
                chest_nr: None,
                auto_close_at_tick: None,
                respawn_at_tick: None,
            },
        );
        self.mark_items_dirty();
        Ok(format!("Dropped {name}."))
    }

    /// Returns `true` if `item` is a door that can open/close.
    pub fn is_door_item(item: &ItemInstance) -> bool {
        matches!(
            item.driver,
            2 | 31 | 38 | 41 | 47 | 58 | 62 | 70 | 79 | 81 | 125 | 134 | 137 | 187 | 188
        ) || (item.flags & IF_DOOR) != 0
    }

    /// Returns `true` if `(x, y)` holds a closed door that `ch` can automatically open while
    /// walking along a path (unlocked standard doors, keyed doors for which `ch` carries the
    /// key or has sufficient Thief lockpicking skill, and non-puzzle toggle doors).
    pub fn can_auto_open_door(&self, ch: &CharacterRecord, x: i32, y: i32) -> bool {
        let Some(wi) = self.items.get(&(x, y)) else {
            return false;
        };
        if wi.is_door_open {
            return false;
        }
        if wi.item.driver == 2 {
            if wi.item.drdata.len() >= 5 {
                let key_id = u32::from_le_bytes([
                    wi.item.drdata[1],
                    wi.item.drdata[2],
                    wi.item.drdata[3],
                    wi.item.drdata[4],
                ]);
                if key_id != 0 && !Self::has_key(ch, key_id) {
                    let can_pick = ch.prof[P_THIEF] >= 5
                        && (key_id & 0xFF) > 0
                        && (key_id & 0xFF) <= (ch.prof[P_THIEF] as u32 * 2);
                    return can_pick;
                }
            }
            return true;
        }
        if matches!(
            wi.item.driver,
            31 | 38 | 41 | 47 | 58 | 62 | 70 | 79 | 81 | 125 | 134 | 137 | 187 | 188
        ) {
            return true;
        }
        wi.item.driver == 0 && (wi.item.flags & IF_DOOR) != 0
    }

    /// Interact with a world item (doors, chests, mines, pentagrams, puzzle torches/levers, teleporters, depots, shrines, signs).
    pub fn use_world_item(
        &mut self,
        ch: &mut CharacterRecord,
        x: i32,
        y: i32,
        rates: &WorldRates,
        tick: u32,
    ) -> WorldUseOutcome {
        let out = self.use_world_item_inner(ch, x, y, rates, tick);
        // Any world-item interaction (door toggle, lever, switch, chest, herb harvest) may
        // mutate item sprite/flags/open-state; bump `items_gen` so viewport caches resync cleanly.
        self.mark_items_dirty();
        out
    }

    fn use_world_item_inner(
        &mut self,
        ch: &mut CharacterRecord,
        x: i32,
        y: i32,
        rates: &WorldRates,
        tick: u32,
    ) -> WorldUseOutcome {
        let Some((driver, flags, drdata, tpl_key, item_name, item_desc, is_open, resp_at)) =
            self.items.get(&(x, y)).map(|wi| {
                (
                    wi.item.driver,
                    wi.item.flags,
                    wi.item.drdata.clone(),
                    wi.item.template_key.clone(),
                    wi.item.name.clone(),
                    wi.item.description.clone(),
                    wi.is_door_open,
                    wi.respawn_at_tick,
                )
            })
        else {
            return WorldUseOutcome::None;
        };

        if tpl_key == "dead_body" {
            return WorldUseOutcome::Messages(vec![format!(
                "You search {item_name}, but find nothing else."
            )]);
        }

        // Mining ore veins (`driver == 60`, Zone 12 Aston Mines & Zone 31 Deep Mines)
        if driver == 60 {
            if is_open {
                return WorldUseOutcome::Messages(vec![
                    "This rock vein has already been mined out.".into(),
                ]);
            }
            if ch.endurance < 2 {
                return WorldUseOutcome::Messages(vec![
                    "You are too exhausted to swing your pickaxe.".into(),
                ]);
            }
            ch.endurance -= 2;
            let difficulty = drdata.first().copied().unwrap_or(3) as i32;
            let grade = drdata.get(1).copied().unwrap_or(0) as i32;
            let mine_lvl = drdata.get(2).copied().unwrap_or(1).max(1) as u32;
            let miner_prof = ch.prof[P_MINER] as i32;
            let str_v = ch.eff_values[V_STR] as i32;
            let roll = (self.next_rand() % 18) as i32;
            let power = miner_prof * 3 + str_v / 2 + roll;
            if power + 6 < difficulty {
                return WorldUseOutcome::Messages(vec![
                    "You chip away at the dense rock face. (Train /prof train miner or raise Strength for deeper veins.)".into(),
                ]);
            }
            let is_gold = tpl_key.ends_with('g') || grade >= 10;
            let base_units =
                2 + (mine_lvl / 2) + (miner_prof.max(0) as u32 / 2) + (self.next_rand() % 4);
            let units = base_units.saturating_mul(rates.gold_multiplier).max(1);
            let exp_gain = (12 + mine_lvl * 4).saturating_mul(rates.exp_multiplier);

            let metal_kind: u8 = if is_gold { 2 } else { 1 };
            let metal_name = if is_gold { "Gold" } else { "Silver" };
            let unit_val: u32 = if is_gold { 25 } else { 10 };

            // Stack onto an existing driver==61 Silver/Gold pile in backpack if present.
            let mut stacked = false;
            for slot_opt in ch.inventory.iter_mut().take(INVENTORYSIZE).skip(BAG_START) {
                if let Some(it) = slot_opt.as_mut() {
                    if it.driver == 61 && it.drdata.first().copied() == Some(metal_kind) {
                        let cur = if it.drdata.len() >= 5 {
                            u32::from_le_bytes([
                                it.drdata[1],
                                it.drdata[2],
                                it.drdata[3],
                                it.drdata[4],
                            ])
                        } else {
                            1
                        };
                        let total = cur.saturating_add(units);
                        let [b0, b1, b2, b3] = total.to_le_bytes();
                        it.drdata = vec![metal_kind, b0, b1, b2, b3];
                        it.value = total.saturating_mul(unit_val);
                        it.description = format!("{total} units of {metal_name}");
                        stacked = true;
                        break;
                    }
                }
            }
            if !stacked {
                let [b0, b1, b2, b3] = units.to_le_bytes();
                let ore = ItemInstance {
                    template_key: if is_gold { "gold".into() } else { "silver".into() },
                    name: metal_name.into(),
                    description: format!("{units} units of {metal_name}"),
                    sprite: if is_gold { 51053 } else { 51054 },
                    flags: IF_TAKE | IF_USE,
                    value: units.saturating_mul(unit_val),
                    driver: 61,
                    drdata: vec![metal_kind, b0, b1, b2, b3],
                    ..ItemInstance::default()
                };
                if let Some(slot) = Self::find_free_bag_slot(ch) {
                    ch.inventory[slot] = Some(ore);
                } else if ch.citem.is_none() {
                    ch.citem = Some(ore);
                } else {
                    return WorldUseOutcome::Messages(vec!["Your backpack is full.".into()]);
                }
            }

            // Award EXP only after the ore fits into inventory so a full bag cannot farm infinite EXP.
            ch.exp = ch.exp.saturating_add(exp_gain);
            ch.level = exp2level(ch.exp);

            if let Some(wi) = self.items.get_mut(&(x, y)) {
                wi.is_door_open = true;
                wi.item.flags &= !(IF_MOVEBLOCK | IF_SIGHTBLOCK);
                wi.item.sprite = wi.closed_sprite.saturating_add(1);
                wi.auto_close_at_tick = Some(tick + 90 * TICKS);
            }
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c2You mine {units} units of {metal_name}! (+{exp_gain} EXP)"
            )]);
        }

        // Mine doors (`driver == 62`): toggle this door and any paired `drdata[0]` mine door within 6 tiles.
        if driver == 62 {
            let door_id = drdata.first().copied().unwrap_or(0);
            let new_open = !is_open;
            let paired: Vec<(i32, i32)> = self
                .items
                .iter()
                .filter(|&(&(ix, iy), wi)| {
                    wi.item.driver == 62
                        && wi.item.drdata.first().copied().unwrap_or(0) == door_id
                        && (ix - x).abs().max((iy - y).abs()) <= 6
                })
                .map(|(&pos, _)| pos)
                .collect();
            for pos in paired {
                if let Some(wi) = self.items.get_mut(&pos) {
                    wi.is_door_open = new_open;
                    if new_open {
                        wi.item.sprite = wi.closed_sprite.saturating_add(1);
                        wi.item.flags &= !(IF_MOVEBLOCK | IF_SIGHTBLOCK);
                        wi.auto_close_at_tick = Some(tick + 20 * TICKS);
                    } else {
                        wi.item.sprite = wi.closed_sprite;
                        wi.item.flags |= IF_MOVEBLOCK | IF_SIGHTBLOCK;
                        wi.auto_close_at_tick = None;
                    }
                }
            }
            return WorldUseOutcome::None;
        }

        // Pentagram Quest (`driver == 30`, Zone 4 Aston Pents / Zone 9 Ice & Fire Pents / Zone 25)
        if driver == 30 {
            let floor_id = drdata.first().copied().unwrap_or(1);
            if resp_at.is_some() {
                return WorldUseOutcome::PentagramUpdated {
                    msgs: vec!["This pentagram already glows with arcane fire.".into()],
                    floor_id,
                    solved: false,
                };
            }
            let total_on_floor = self
                .items
                .values()
                .filter(|wi| {
                    wi.item.driver == 30 && wi.item.drdata.first().copied().unwrap_or(1) == floor_id
                })
                .count() as u32;
            let rand_target = 10 + (self.next_rand() % 9);
            let default_target = rand_target.min(total_on_floor.max(1)).max(total_on_floor.min(3));

            if let Some(wi) = self.items.get_mut(&(x, y)) {
                wi.item.sprite = wi.closed_sprite.saturating_add(1);
                wi.respawn_at_tick = Some(tick + 180 * TICKS);
            }
            self.spawn_tile_effect(x, y, &[CEF_PULSE, tick as i32], tick + TICKS);

            let tier = (floor_id.saturating_sub(1) % 16) as u32 + 1;
            let touch_exp = (25 + tier * 15).saturating_mul(rates.exp_multiplier);
            ch.exp = ch.exp.saturating_add(touch_exp);
            ch.level = exp2level(ch.exp);

            let (active, target, solved_now, my_touches) = {
                let st = self.pent_floors.entry(floor_id).or_insert_with(|| PentFloorState {
                    target_count: default_target,
                    active_count: 0,
                    solved_count: 0,
                    player_touches: HashMap::new(),
                });
                if st.target_count == 0 {
                    st.target_count = default_target;
                }
                st.active_count += 1;
                let mine = st.player_touches.entry(ch.id).or_insert(0);
                *mine += 1;
                let solved = st.active_count >= st.target_count;
                (st.active_count, st.target_count, solved, *mine)
            };

            if solved_now {
                let solve_exp =
                    (250 + my_touches * 80 + tier * 120).saturating_mul(rates.exp_multiplier);
                let solve_gold = (50 + tier * 25).saturating_mul(rates.gold_multiplier);
                ch.exp = ch.exp.saturating_add(solve_exp);
                ch.gold = ch.gold.saturating_add(solve_gold);
                ch.level = exp2level(ch.exp);

                // Reset all pentagrams on this floor for the next round.
                for wi in self.items.values_mut() {
                    if wi.item.driver == 30
                        && wi.item.drdata.first().copied().unwrap_or(1) == floor_id
                    {
                        wi.item.sprite = wi.closed_sprite;
                        wi.respawn_at_tick = None;
                    }
                }
                let next_target = (10 + (self.next_rand() % 9))
                    .min(total_on_floor.max(1))
                    .max(total_on_floor.min(3));
                if let Some(st) = self.pent_floors.get_mut(&floor_id) {
                    st.active_count = 0;
                    st.player_touches.clear();
                    st.solved_count += 1;
                    st.target_count = next_target;
                }
                return WorldUseOutcome::PentagramUpdated {
                    msgs: vec![format!(
                        "\u{00B0}c5PENTAGRAM SOLVED! Level {tier} complete! +{solve_exp} EXP, +{solve_gold} Gold!"
                    )],
                    floor_id,
                    solved: true,
                };
            }

            // 30% chance to summon a guarding Demon if fewer than 2 live hostiles are nearby.
            let nearby_hostiles = self
                .npcs
                .iter()
                .filter(|n| {
                    n.is_alive() && n.is_hostile && (n.x - x).abs().max((n.y - y).abs()) <= 6
                })
                .count();
            let mut msgs = vec![format!(
                "\u{00B0}c2Pentagram activated ({active}/{target})! +{touch_exp} EXP."
            )];
            if nearby_hostiles < 2 && (self.next_rand() % 100) < 30 {
                let boss_key = format!("pent_boss{tier}");
                let demon_key = if self.templates.chars.contains_key(&boss_key) {
                    Some(boss_key)
                } else {
                    self.templates
                        .chars
                        .iter()
                        .find(|(_, c)| c.name.to_ascii_lowercase().contains("demon"))
                        .map(|(k, _)| k.clone())
                };
                if let Some(dkey) = demon_key {
                    let spawn_pos =
                        [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().find_map(|&(dx, dy)| {
                            let (sx, sy) = (x + dx, y + dy);
                            (!self.map.is_blocked(sx, sy)
                                && !self.npc_pos.contains_key(&(sx, sy))
                                && (sx, sy) != (ch.x, ch.y))
                                .then_some((sx, sy))
                        });
                    if let Some((sx, sy)) = spawn_pos {
                        self.spawn_npc(&dkey, sx, sy);
                        msgs.push("\u{00B0}c3A Demon materializes from the pentagram!".into());
                    }
                }
            }
            return WorldUseOutcome::PentagramUpdated { msgs, floor_id, solved: false };
        }

        // Orb Spawners (`driver == 84`, `orb_creator10..90`): grants a stat enhancement orb (5m cd).
        if driver == 84 {
            let min_lvl = self.items.get(&(x, y)).map(|wi| wi.item.min_level).unwrap_or(10) as i32;
            if min_lvl > 0 && ch.level < min_lvl && !ch.is_admin {
                return WorldUseOutcome::Messages(vec![format!(
                    "\u{00B0}c3This Orb Spawner requires level {min_lvl} (you are Lv.{}).",
                    ch.level
                )]);
            }
            let cd_key = 250u8.wrapping_add((x as u8 ^ y as u8) % 5);
            if let Some(&ready) = self.chest_cooldowns.get(&(ch.id, cd_key)) {
                if tick < ready {
                    return WorldUseOutcome::Messages(vec![
                        "The Orb Spawner is recharging its arcane matrix.".into(),
                    ]);
                }
            }
            if Self::find_free_bag_slot(ch).is_none() && ch.citem.is_none() {
                return WorldUseOutcome::Messages(vec![
                    "Your backpack is full. Free a slot before using the Orb Spawner.".into(),
                ]);
            }
            self.chest_cooldowns.insert((ch.id, cd_key), tick + 5 * 60 * TICKS);
            self.spawn_tile_effect(x, y, &[CEF_PULSE, tick as i32], tick + TICKS);
            let pool = [
                "hitpoint_orb5",
                "attack_orb5",
                "parry_orb5",
                "tactics_orb5",
                "bless_orb5",
                "fireball_orb5",
                "flash_orb5",
                "immunity_orb5",
            ];
            let pick = pool[(self.next_rand() as usize) % pool.len()];
            let orb =
                self.templates.items.get(pick).map(ItemInstance::from_template).unwrap_or_else(
                    || ItemInstance {
                        template_key: "hitpoint_orb5".into(),
                        name: "Orb of Hitpoints".into(),
                        description: "A glowing orb, used to enhance items (+5 Hitpoints).".into(),
                        sprite: 51086,
                        flags: IF_TAKE | IF_USE,
                        value: 500,
                        driver: 83,
                        drdata: vec![V_HP as u8, 5],
                        ..ItemInstance::default()
                    },
                );
            let oname = orb.name.clone();
            if let Some(slot) = Self::find_free_bag_slot(ch) {
                ch.inventory[slot] = Some(orb);
                return WorldUseOutcome::Messages(vec![format!(
                    "\u{00B0}c2The Orb Spawner materializes {oname}!"
                )]);
            } else if ch.citem.is_none() {
                ch.citem = Some(orb);
                return WorldUseOutcome::Messages(vec![format!(
                    "\u{00B0}c2The Orb Spawner materializes {oname}!"
                )]);
            }
            return WorldUseOutcome::Messages(vec!["Your backpack is full.".into()]);
        }

        // Zone 23/24 Platinum Mine (`driver == 105`): mine scaled gold + Miner EXP (45s cd).
        if driver == 105 {
            if resp_at.is_some() {
                return WorldUseOutcome::Messages(vec![
                    "This platinum seam needs time to replenish.".into(),
                ]);
            }
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                wi.respawn_at_tick = Some(tick + 45 * TICKS);
            }
            let miner_bonus = ch.prof[P_MINER] as u32 * 10;
            let gold = (80 + miner_bonus).saturating_mul(rates.gold_multiplier);
            let exp_gain = (40 + ch.prof[P_MINER] as u32 * 5).saturating_mul(rates.exp_multiplier);
            ch.gold = ch.gold.saturating_add(gold);
            ch.exp = ch.exp.saturating_add(exp_gain);
            ch.level = exp2level(ch.exp);
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c2You extract platinum ore worth {gold} Gold! (+{exp_gain} EXP)"
            )]);
        }

        // Zone 23/24 Temporary Gold Storage / Depot (`driver == 106 | 108`)
        if driver == 106 || driver == 108 {
            return WorldUseOutcome::OpenDepot;
        }

        // Labyrinth Ceremony Altars (`driver == 196`): restore vitals and bless the traveler.
        if driver == 196 {
            ch.hp = ch.max_hp;
            ch.mana = ch.max_mana;
            ch.endurance = ch.max_endurance;
            self.spawn_tile_effect(x, y, &[CEF_PULSE, tick as i32], tick + TICKS);
            return WorldUseOutcome::Messages(vec![
                "\u{00B0}c2You kneel before Ishtar's altar. Cool light restores your body and spirit!".into(),
            ]);
        }

        // Floating Spell Books (`driver == 35`, Zone 8): arcane lore + mana restore + EXP (5m cd).
        if driver == 35 {
            let min_lvl = self.items.get(&(x, y)).map(|wi| wi.item.min_level).unwrap_or(0) as i32;
            if min_lvl > 0 && ch.level < min_lvl && !ch.is_admin {
                return WorldUseOutcome::Messages(vec![format!(
                    "\u{00B0}c3The arcane script is too complex (requires Lv.{min_lvl})."
                )]);
            }
            ch.mana = ch.max_mana;
            let cd_key = 240u8.wrapping_add((x as u8 ^ y as u8) % 9);
            if self.chest_cooldowns.get(&(ch.id, cd_key)).map(|&r| tick < r).unwrap_or(false) {
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c5The floating tome hums softly, restoring your Mana.".into(),
                ]);
            }
            self.chest_cooldowns.insert((ch.id, cd_key), tick + 5 * 60 * TICKS);
            let gain = 200u32.saturating_mul(rates.exp_multiplier);
            ch.exp = ch.exp.saturating_add(gain);
            ch.level = exp2level(ch.exp);
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c2You study the floating spellbook! +{gain} EXP and Mana restored."
            )]);
        }

        // Glowing Runes (`driver == 93`): pulses and unlocks nearby sealed doors.
        if driver == 93 {
            self.spawn_tile_effect(x, y, &[CEF_PULSE, tick as i32], tick + TICKS);
            if self.open_nearest_closed_door(x, y, 12, tick) {
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c2The rune flares brightly and unseals a nearby door!".into(),
                ]);
            }
            return WorldUseOutcome::Messages(vec![
                "\u{00B0}c5The ancient rune glows faintly beneath your fingers.".into(),
            ]);
        }

        // Clan Vault chest (`driver == 22`): report/manage clan treasury directly.
        if driver == 22 {
            return WorldUseOutcome::InspectClanVault;
        }

        // Clan Spawner (`driver == 20`): summon a scaled spawner-room guardian (60s cooldown).
        if driver == 20 {
            if resp_at.is_some() {
                return WorldUseOutcome::Messages(vec![
                    "The Clan Spawner is recharging its arcane crystal.".into(),
                ]);
            }
            let req_lvl =
                drdata.first().copied().filter(|&v| v > 0).map(i32::from).unwrap_or(ch.level);
            match self.spawn_arena_challenger(req_lvl, x, y) {
                Ok((_, gname, lvl)) => {
                    if let Some(wi) = self.items.get_mut(&(x, y)) {
                        wi.respawn_at_tick = Some(tick + 60 * TICKS);
                    }
                    self.spawn_tile_effect(x, y, &[CEF_PULSE, tick as i32], tick + TICKS);
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c5The Clan Spawner activates! {gname} (Lv.{lvl}) emerges!"
                    )]);
                }
                Err(e) => return WorldUseOutcome::Messages(vec![e]),
            }
        }

        // Earth Demon Crystal Cannon (`driver == 36`): fires a blast at nearby hostiles (10s cd).
        if driver == 36 {
            if resp_at.is_some() {
                return WorldUseOutcome::Messages(vec!["The crystal cannon is recharging.".into()]);
            }
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                wi.respawn_at_tick = Some(tick + 10 * TICKS);
            }
            self.spawn_tile_effect(x, y, &[CEF_EXPLODE, tick as i32, 50450], tick + TICKS / 2);
            let targets: Vec<usize> = self
                .npcs
                .iter()
                .enumerate()
                .filter(|(_, n)| {
                    n.is_alive() && n.is_hostile && (n.x - x).abs().max((n.y - y).abs()) <= 6
                })
                .map(|(i, _)| i)
                .collect();
            let mut msgs =
                vec!["\u{00B0}c5The Earth Demon cannon unleashes a crystal blast!".into()];
            let dmg = 25 + ch.level * 2;
            for idx in targets {
                let (dmsgs, _) = self.damage_npc_magic(idx, ch, dmg, "Crystal Cannon", rates, tick);
                msgs.extend(dmsgs);
            }
            return WorldUseOutcome::Messages(msgs);
        }

        // Fire Demon Crystal Loader (`driver == 45`): charges crystal, restores mana, opens nearby gate.
        if driver == 45 {
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                if wi.is_door_open {
                    let occupied = (ch.x == x && ch.y == y) || self.npc_pos.contains_key(&(x, y));
                    if occupied {
                        return WorldUseOutcome::Messages(vec![
                            "Something is blocking the doorway.".into(),
                        ]);
                    }
                }
                wi.is_door_open = !wi.is_door_open;
                wi.item.sprite = if wi.is_door_open {
                    wi.closed_sprite.saturating_add(1)
                } else {
                    wi.closed_sprite
                };
            }
            self.spawn_tile_effect(x, y, &[CEF_PULSE, tick as i32], tick + TICKS);
            if ch.max_mana > 0 {
                ch.mana = (ch.mana + 15).min(ch.max_mana);
            }
            if self.open_nearest_closed_door(x, y, 12, tick) {
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c2Crystal energy surges through the loader — a nearby gate slides open!".into(),
                ]);
            }
            return WorldUseOutcome::Messages(vec![
                "\u{00B0}c2You channel crystal energy into the loader (+15 Mana).".into(),
            ]);
        }

        // Ice Palace Pedestal Spawner (`driver == 53`, e.g. `ice_amulet1_spawn` -> `ice_amulet1`).
        if driver == 53 {
            if resp_at.is_some() {
                return WorldUseOutcome::Messages(vec![
                    "The frost pedestal is empty for now.".into()
                ]);
            }
            let target_key = tpl_key.strip_suffix("_spawn").unwrap_or(&tpl_key);
            let Some(tpl) = self.templates.items.get(target_key) else {
                return WorldUseOutcome::Messages(vec![
                    "Ancient frost shimmers across the pedestal.".into(),
                ]);
            };
            let already = ch
                .inventory
                .iter()
                .flatten()
                .any(|i| i.template_key.eq_ignore_ascii_case(target_key))
                || ch
                    .citem
                    .as_ref()
                    .map(|i| i.template_key.eq_ignore_ascii_case(target_key))
                    .unwrap_or(false);
            if already {
                return WorldUseOutcome::Messages(vec![format!("You already carry {}.", tpl.name)]);
            }
            let inst = ItemInstance::from_template(tpl);
            let nm = inst.name.clone();
            if let Some(slot) = Self::find_free_bag_slot(ch) {
                ch.inventory[slot] = Some(inst);
            } else if ch.citem.is_none() {
                ch.citem = Some(inst);
            } else {
                return WorldUseOutcome::Messages(vec!["Your backpack is full.".into()]);
            }
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                wi.respawn_at_tick = Some(tick + 60 * TICKS);
            }
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c2You claim {nm} from the frozen pedestal!"
            )]);
        }

        // Evil Worker Spawner (`driver == 107`, Zone 24): disrupt spawner for EXP & open gate.
        if driver == 107 {
            if resp_at.is_some() {
                return WorldUseOutcome::Messages(vec![
                    "This spawner has already been disrupted.".into()
                ]);
            }
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                wi.respawn_at_tick = Some(tick + 45 * TICKS);
            }
            let gain = 150u32.saturating_mul(rates.exp_multiplier);
            ch.exp = ch.exp.saturating_add(gain);
            ch.level = exp2level(ch.exp);
            let opened = self.open_nearest_closed_door(x, y, 12, tick);
            let suffix = if opened { " A nearby barrier unlocks!" } else { "" };
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c2You sabotage the Evil Spawner! (+{gain} EXP){suffix}"
            )]);
        }

        // Caligar Dungeon 3 Weight Puzzle (`driver == 144`, `drdata[0] == 2` weights, `3` door).
        if driver == 144 {
            let kind = drdata.first().copied().unwrap_or(0);
            if kind == 2 {
                let pressed = {
                    let wi = self.items.get_mut(&(x, y)).unwrap();
                    if wi.is_door_open {
                        let occupied =
                            (ch.x == x && ch.y == y) || self.npc_pos.contains_key(&(x, y));
                        if occupied {
                            return WorldUseOutcome::Messages(vec![
                                "Something is blocking the doorway.".into(),
                            ]);
                        }
                    }
                    wi.is_door_open = !wi.is_door_open;
                    wi.item.sprite = if wi.is_door_open {
                        wi.closed_sprite.saturating_add(1)
                    } else {
                        wi.closed_sprite
                    };
                    wi.is_door_open
                };
                if pressed {
                    let all_pressed = self
                        .items
                        .iter()
                        .filter(|&(&(ix, iy), wi)| {
                            wi.item.driver == 144
                                && wi.item.drdata.first().copied() == Some(2)
                                && (ix - x).abs().max((iy - y).abs()) <= 16
                        })
                        .all(|(_, wi)| wi.is_door_open);
                    if all_pressed {
                        let doors: Vec<(i32, i32)> = self
                            .items
                            .iter()
                            .filter(|&(&(ix, iy), wi)| {
                                wi.item.driver == 144
                                    && wi.item.drdata.first().copied() == Some(3)
                                    && (ix - x).abs().max((iy - y).abs()) <= 24
                            })
                            .map(|(&pos, _)| pos)
                            .collect();
                        let mut opened = false;
                        for (dx, dy) in doors {
                            if self.open_door_at(dx, dy, tick) {
                                opened = true;
                            }
                        }
                        if opened {
                            return WorldUseOutcome::Messages(vec![
                                "\u{00B0}c2The weight locks into place — the heavy dungeon door grinds open!".into(),
                            ]);
                        }
                    }
                    return WorldUseOutcome::Messages(vec![
                        "You press the heavy dungeon weight into place.".into(),
                    ]);
                }
                return WorldUseOutcome::Messages(vec!["You release the dungeon weight.".into()]);
            }
            if kind == 3 {
                if is_open {
                    return WorldUseOutcome::None;
                }
                let weights = self
                    .items
                    .iter()
                    .filter(|&(&(ix, iy), wi)| {
                        wi.item.driver == 144
                            && wi.item.drdata.first().copied() == Some(2)
                            && (ix - x).abs().max((iy - y).abs()) <= 24
                    })
                    .count();
                let all_pressed = self
                    .items
                    .iter()
                    .filter(|&(&(ix, iy), wi)| {
                        wi.item.driver == 144
                            && wi.item.drdata.first().copied() == Some(2)
                            && (ix - x).abs().max((iy - y).abs()) <= 24
                    })
                    .all(|(_, wi)| wi.is_door_open);
                if weights == 0 || all_pressed {
                    self.open_door_at(x, y, tick);
                    return WorldUseOutcome::Messages(vec![
                        "\u{00B0}c2The Caligar dungeon door grinds open!".into(),
                    ]);
                }
                return WorldUseOutcome::Messages(vec![
                    "The door is sealed — press all nearby dungeon weights!".into(),
                ]);
            }
        }

        // Labyrinth Chests & Steel Doors (`driver == 190`, Zone 22)
        if driver == 190 {
            let is_chest =
                drdata.first().copied() == Some(3) || item_name.eq_ignore_ascii_case("Chest");
            if is_chest {
                let cd_key = 200u8.saturating_add(((x as u8).wrapping_mul(13) ^ (y as u8)) % 50);
                if let Some(&ready) = self.chest_cooldowns.get(&(ch.id, cd_key)) {
                    if tick < ready {
                        return WorldUseOutcome::Messages(vec![
                            "This Labyrinth chest is empty.".into()
                        ]);
                    }
                }
                self.chest_cooldowns.insert((ch.id, cd_key), tick + 5 * 60 * TICKS);
                let gold = (120 + (self.next_rand() % 180)).saturating_mul(rates.gold_multiplier);
                ch.gold = ch.gold.saturating_add(gold);
                let loot_key = match drdata.get(1).copied().unwrap_or(1) {
                    3 => "dagger3q2",
                    4 => "sword3q2",
                    5 => "twohanded3q2",
                    6 => "mana_potion3",
                    _ => "combo_potion3",
                };
                if let Some(tpl) = self.templates.items.get(loot_key) {
                    let inst = ItemInstance::from_template(tpl);
                    let nm = inst.name.clone();
                    if let Some(slot) = Self::find_free_bag_slot(ch) {
                        ch.inventory[slot] = Some(inst);
                        return WorldUseOutcome::Messages(vec![format!(
                            "\u{00B0}c2You plunder {gold} Gold and {nm} from the Labyrinth chest!"
                        )]);
                    }
                }
                return WorldUseOutcome::Messages(vec![format!(
                    "\u{00B0}c2You plunder {gold} Gold from the Labyrinth chest!"
                )]);
            }
            // Labyrinth steel door
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                if wi.is_door_open {
                    let occupied = (ch.x == x && ch.y == y) || self.npc_pos.contains_key(&(x, y));
                    if occupied {
                        return WorldUseOutcome::Messages(vec![
                            "Something is blocking the doorway.".into(),
                        ]);
                    }
                }
                wi.is_door_open = !wi.is_door_open;
                if wi.is_door_open {
                    wi.item.sprite = wi.closed_sprite.saturating_add(1);
                    wi.item.flags &= !(IF_MOVEBLOCK | IF_SIGHTBLOCK);
                    wi.auto_close_at_tick = Some(tick + 15 * TICKS);
                } else {
                    wi.item.sprite = wi.closed_sprite;
                    wi.item.flags |= IF_MOVEBLOCK | IF_SIGHTBLOCK;
                    wi.auto_close_at_tick = None;
                }
            }
            return WorldUseOutcome::None;
        }

        // Labyrinth Brownberry Plant (`driver == 193`): harvest `lab3_brownberry`.
        if driver == 193 {
            if resp_at.is_some() {
                return WorldUseOutcome::Messages(vec![
                    "No ripe brownberries left on this plant yet.".into(),
                ]);
            }
            let picked = self
                .templates
                .items
                .get("lab3_brownberry")
                .map(ItemInstance::from_template)
                .unwrap_or_else(|| ItemInstance {
                    template_key: "lab3_brownberry".into(),
                    name: "Brownberry".into(),
                    description: "A tough, nourishing Labyrinth berry.".into(),
                    sprite: 11094,
                    flags: IF_TAKE | IF_USE,
                    driver: 193,
                    ..ItemInstance::default()
                });
            let nm = picked.name.clone();
            if let Some(slot) = Self::find_free_bag_slot(ch) {
                ch.inventory[slot] = Some(picked);
            } else if ch.citem.is_none() {
                ch.citem = Some(picked);
            } else {
                return WorldUseOutcome::Messages(vec!["Your backpack is full.".into()]);
            }
            let herb_lvl = ch.prof[P_HERBALIST] as u32;
            let cd_secs = 60u32.saturating_sub(herb_lvl * 2).max(15);
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                wi.respawn_at_tick = Some(tick + cd_secs * TICKS);
            }
            return WorldUseOutcome::Messages(vec![format!("\u{00B0}c2You picked a {nm}!")]);
        }

        // Decorative wall torches (20043/20044, 20053/20054, 20063/20064, 20073/20074) and
        // standing courtyard braziers (20025/20026, including `driver == 11` `nightlight` & `117`):
        // toggle lit/unlit sprite and V_LIGHT emission.
        if matches!(driver, 0 | 11 | 117) {
            let toggle_info = self.items.get(&(x, y)).and_then(|wi| match wi.item.sprite {
                20026 => Some((20025u32, false, "brazier")),
                20025 => Some((20026u32, true, "brazier")),
                20044 | 20054 | 20064 | 20074 => Some((wi.item.sprite - 1, false, "wall torch")),
                20043 | 20053 | 20063 | 20073 => Some((wi.item.sprite + 1, true, "wall torch")),
                _ => None,
            });
            if let Some((next_sprite, lighting, kind)) = toggle_info {
                if let Some(wi) = self.items.get_mut(&(x, y)) {
                    wi.item.sprite = next_sprite;
                    let light_val: i16 = if lighting { 200 } else { 0 };
                    let mut found = false;
                    for (mi, mv) in wi.item.mods.iter_mut() {
                        if *mi == astonia_proto::V_LIGHT as i16 {
                            *mv = light_val;
                            found = true;
                            break;
                        }
                    }
                    if !found && lighting {
                        wi.item.mods[0] = (astonia_proto::V_LIGHT as i16, light_val);
                    }
                }
                return WorldUseOutcome::Messages(vec![if lighting {
                    format!("You ignite the {kind}.")
                } else {
                    format!("You snuff out the {kind}.")
                }]);
            }
        }

        // Toggleable puzzle torches (`driver == 17` Aston Palace, `driver == 199` Labyrinth)
        if driver == 17 || driver == 199 {
            let now_lit = {
                let wi = self.items.get_mut(&(x, y)).unwrap();
                if wi.item.drdata.is_empty() {
                    wi.item.drdata.push(1);
                }
                let lit = wi.item.drdata[0] == 0;
                wi.item.drdata[0] = if lit { 1 } else { 0 };
                wi.item.sprite =
                    if lit { wi.closed_sprite } else { wi.closed_sprite.saturating_add(1) };
                let light_val: i16 = if lit { 200 } else { 0 };
                let mut found = false;
                for (mi, mv) in wi.item.mods.iter_mut() {
                    if *mi == astonia_proto::V_LIGHT as i16 {
                        *mv = light_val;
                        found = true;
                        break;
                    }
                }
                if !found && lit {
                    wi.item.mods[0] = (astonia_proto::V_LIGHT as i16, light_val);
                }
                lit
            };
            if now_lit {
                let all_lit = self
                    .items
                    .iter()
                    .filter(|&(&(ix, iy), wi)| {
                        wi.item.driver == driver && (ix - x).abs().max((iy - y).abs()) <= 16
                    })
                    .all(|(_, wi)| wi.item.drdata.first().copied().unwrap_or(0) != 0);
                if all_lit {
                    let doors: Vec<(i32, i32)> = self
                        .items
                        .iter()
                        .filter(|&(&(ix, iy), wi)| {
                            wi.item.driver == 9 && (ix - x).abs().max((iy - y).abs()) <= 24
                        })
                        .map(|(&pos, _)| pos)
                        .collect();
                    let mut opened_any = false;
                    for (dx, dy) in doors {
                        if self.open_door_at(dx, dy, tick) {
                            opened_any = true;
                        }
                    }
                    if !opened_any && driver == 199 {
                        opened_any = self.open_nearest_closed_door(x, y, 20, tick);
                    }
                    if opened_any {
                        return WorldUseOutcome::Messages(vec![
                            "\u{00B0}c2You ignite the torch. All torches blaze with light — a sealed stone door grinds open!".into(),
                        ]);
                    }
                }
                return WorldUseOutcome::Messages(vec!["You ignite the wall torch.".into()]);
            }
            return WorldUseOutcome::Messages(vec!["You snuff out the wall torch.".into()]);
        }

        // Earth Demon Orange Crystal Loaders (`driver == 39`) & Energy Tubes (`driver == 43`, Zone 6)
        if driver == 39 || driver == 43 {
            self.spawn_tile_effect(x, y, &[CEF_PULSE, tick as i32], tick + TICKS / 2);
            if self.open_nearest_closed_door(x, y, 20, tick) {
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c2Energy surges through the demonic conduit and unseals a nearby gate!"
                        .into(),
                ]);
            }
            return WorldUseOutcome::Messages(vec![
                "The crystal conduit hums softly with orange light.".into(),
            ]);
        }

        // Bone Bridge Holders (`driver == 91`) & Sealed Bone Walls (`driver == 92`, Zone 18)
        if driver == 91 {
            self.spawn_tile_effect(x, y, &[CEF_PULSE, tick as i32], tick + TICKS / 2);
            let wall = self
                .items
                .iter()
                .filter(|&(&(ix, iy), wi)| {
                    wi.item.driver == 92
                        && !wi.is_door_open
                        && (ix - x).abs().max((iy - y).abs()) <= 16
                })
                .min_by_key(|&(&(ix, iy), _)| (ix - x).abs().max((iy - y).abs()))
                .map(|(&pos, _)| pos);
            if let Some((wx, wy)) = wall {
                self.open_door_at(wx, wy, tick);
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c2The skeletal holder clicks into place — a nearby bone wall parts!"
                        .into(),
                ]);
            }
            if self.open_nearest_closed_door(x, y, 16, tick) {
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c2The holder triggers a hidden seal nearby!".into(),
                ]);
            }
            return WorldUseOutcome::Messages(vec!["You turn the bone holder mechanism.".into()]);
        }
        if driver == 92 {
            if !is_open {
                self.open_door_at(x, y, tick);
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c2The brittle bone barrier crumbles aside, opening the passage!"
                        .into(),
                ]);
            }
            return WorldUseOutcome::None;
        }

        // Warped World Return Shapes (`driver == 112`) & Half Sphere Key Spawners (`driver == 115`, Zone 25)
        if driver == 112 {
            let (dest_x, dest_y) = self
                .map
                .tiles
                .iter()
                .enumerate()
                .find(|(_, t)| {
                    (t.flags & MF_RESTAREA) != 0 && (t.flags & astonia_proto::MF_MOVEBLOCK) == 0
                })
                .map(|(i, _)| ((i % self.map.width) as i32, (i / self.map.width) as i32))
                .unwrap_or((ch.rest_x.clamp(1, 254), ch.rest_y.clamp(1, 254)));
            return WorldUseOutcome::Teleport {
                area: ch.area_id,
                x: dest_x,
                y: dest_y,
                msg: "\u{00B0}c5The glowing geometric shape warps you back to the central hub!"
                    .into(),
            };
        }
        if driver == 115 {
            let idx = drdata.first().copied().unwrap_or(1).clamp(1, 5);
            let key_tpl = format!("warped_teleport_key{idx}");
            let already = ch
                .inventory
                .iter()
                .flatten()
                .any(|i| i.template_key.eq_ignore_ascii_case(&key_tpl));
            if already {
                return WorldUseOutcome::Messages(vec![
                    "You already carry this glowing Half Sphere.".into(),
                ]);
            }
            if let Some(tpl) = self.templates.items.get(&key_tpl) {
                let inst = ItemInstance::from_template(tpl);
                let iname = inst.name.clone();
                if let Some(slot) = Self::find_free_bag_slot(ch) {
                    ch.inventory[slot] = Some(inst);
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c2You lift the glowing {iname} from the pedestal!"
                    )]);
                }
                return WorldUseOutcome::Messages(vec!["Your backpack is full.".into()]);
            }
            return WorldUseOutcome::Messages(vec![
                "The half sphere pulses warmly on its stand.".into()
            ]);
        }

        // Sewer Grates (`driver == 111`, Zone 5): pry open grate or reveal hidden tunnel door.
        if driver == 111 {
            if self.open_nearest_closed_door(x, y, 10, tick) {
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c2You wrench the rusted sewer grate open, unsealing a nearby passage!"
                        .into(),
                ]);
            }
            let reward = self.items.get_mut(&(x, y)).and_then(|wi| {
                if wi.respawn_at_tick.is_some() {
                    None
                } else {
                    wi.respawn_at_tick = Some(tick + 90 * TICKS);
                    Some(25u32.saturating_mul(rates.gold_multiplier))
                }
            });
            if let Some(gold) = reward {
                ch.gold = ch.gold.saturating_add(gold);
                return WorldUseOutcome::Messages(vec![format!(
                    "\u{00B0}c2You reach under the sewer grate and fish out {gold} silver!"
                )]);
            }
            return WorldUseOutcome::Messages(vec![
                "Only dark sewer water trickles beneath the iron grate.".into(),
            ]);
        }

        // Two Cities Skeleton Raiser Chairs (`driver == 87`, Zone 17)
        if driver == 87 {
            let ready = self.items.get(&(x, y)).is_some_and(|wi| wi.respawn_at_tick.is_none());
            if !ready {
                return WorldUseOutcome::Messages(vec![
                    "You have already searched here recently.".into()
                ]);
            }
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                wi.respawn_at_tick = Some(tick + 120 * TICKS);
            }
            let exp_gain = 150u32.saturating_mul(rates.exp_multiplier);
            ch.exp = ch.exp.saturating_add(exp_gain);
            ch.level = exp2level(ch.exp);
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c5The ancient shackles rattle ominously as dark magic dissipates! (+{exp_gain} EXP)"
            )]);
        }

        // Zone 1 Shrike Amulet Landmarks (`driver == 119`):
        // 01 = Dead Tree (`shrike_amulet2`), 02 = Rock (`shrike_amulet3`), 06 = Crystal Pedestal (`shrike_amulet1`),
        // 03 = Steel Door (`shrike_teleport_door`), 04 = Pool of the Moon, 05 = Stone Cube.
        if driver == 119 {
            let kind = drdata.first().copied().unwrap_or(0);
            if kind == 3 {
                self.open_door_at(x, y, tick);
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c2The peculiar steel door swings open with a hollow chime.".into(),
                ]);
            }
            if kind == 4 {
                ch.hp = ch.max_hp;
                ch.mana = ch.max_mana;
                ch.endurance = ch.max_endurance;
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c2You touch the Pool of the Moon. Silver light restores your vitals!"
                        .into(),
                ]);
            }
            let piece_key = match kind {
                1 => Some("shrike_amulet2"),
                2 => Some("shrike_amulet3"),
                6 => Some("shrike_amulet1"),
                _ => None,
            };
            if let Some(pk) = piece_key {
                let already = ch.inventory.iter().flatten().any(|i| {
                    i.template_key.eq_ignore_ascii_case(pk)
                        || (i.driver == 118 && i.drdata.first().copied() == Some(0x07))
                });
                if already {
                    return WorldUseOutcome::Messages(vec![
                        "You already retrieved this piece of Shrike's Amulet.".into(),
                    ]);
                }
                if let Some(tpl) = self.templates.items.get(pk) {
                    let inst = ItemInstance::from_template(tpl);
                    let iname = inst.name.clone();
                    if let Some(slot) = Self::find_free_bag_slot(ch) {
                        ch.inventory[slot] = Some(inst);
                        return WorldUseOutcome::Messages(vec![format!(
                            "\u{00B0}c2You recover the {iname}!"
                        )]);
                    }
                    return WorldUseOutcome::Messages(vec!["Your backpack is full.".into()]);
                }
            }
            let ready = self.items.get(&(x, y)).is_some_and(|wi| wi.respawn_at_tick.is_none());
            if !ready {
                return WorldUseOutcome::Messages(vec![
                    "You have already inspected this Shrike relic recently.".into(),
                ]);
            }
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                wi.respawn_at_tick = Some(tick + 120 * TICKS);
            }
            let exp_gain = 150u32.saturating_mul(rates.exp_multiplier);
            ch.exp = ch.exp.saturating_add(exp_gain);
            ch.level = exp2level(ch.exp);
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c2You study the rune-etched Shrike Cube! (+{exp_gain} EXP)"
            )]);
        }

        // Ice Army / Ice Palace Camp Fires (`driver == 54`, `warmfire`): warms & restores vitals.
        if driver == 54 {
            ch.hp = ch.max_hp;
            ch.mana = ch.max_mana;
            ch.endurance = ch.max_endurance;
            return WorldUseOutcome::Messages(vec![
                "\u{00B0}c2You warm yourself by the crackling campfire. Your vitals are restored!"
                    .into(),
            ]);
        }

        // Fire Demon Cannons (`driver == 46`, Zone 8): blast nearby hostiles (10s cd).
        if driver == 46 {
            let ready = self.items.get(&(x, y)).is_some_and(|wi| wi.respawn_at_tick.is_none());
            if !ready {
                return WorldUseOutcome::Messages(vec![
                    "The demonic cannon is still cooling down.".into(),
                ]);
            }
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                wi.respawn_at_tick = Some(tick + 10 * TICKS);
            }
            self.spawn_tile_effect(x, y, &[CEF_EXPLODE, tick as i32, 50450], tick + TICKS / 2);
            let mut hits = 0u32;
            for n in &mut self.npcs {
                if n.is_alive() && n.is_hostile && (n.x - x).abs().max((n.y - y).abs()) <= 7 {
                    n.hp = (n.hp - 50).max(1);
                    hits += 1;
                }
            }
            return WorldUseOutcome::Messages(vec![if hits > 0 {
                format!("\u{00B0}c2The Fire Demon cannon roars, scorching {hits} nearby foes!")
            } else {
                "The Fire Demon cannon blasts an empty corridor.".into()
            }]);
        }

        // Fire Demon Farms (`driver == 49`, Zone 8) & Fire/Hell Rat Nests (`driver == 140`, Zone 34)
        if driver == 49 || driver == 140 {
            let ready = self.items.get(&(x, y)).is_some_and(|wi| wi.respawn_at_tick.is_none());
            if !ready {
                return WorldUseOutcome::Messages(vec![
                    "This lair has already been disrupted recently.".into(),
                ]);
            }
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                wi.respawn_at_tick = Some(tick + 60 * TICKS);
            }
            let exp_gain = 180u32.saturating_mul(rates.exp_multiplier);
            let gold_gain = 35u32.saturating_mul(rates.gold_multiplier);
            ch.exp = ch.exp.saturating_add(exp_gain);
            ch.gold = ch.gold.saturating_add(gold_gain);
            ch.level = exp2level(ch.exp);
            let _ = self.open_nearest_closed_door(x, y, 16, tick);
            let msg = if driver == 49 {
                format!(
                    "\u{00B0}c2You sabotage the Fire Demon farm! (+{exp_gain} EXP, +{gold_gain} silver)"
                )
            } else {
                format!(
                    "\u{00B0}c2You smash the fiery rat nest! (+{exp_gain} EXP, +{gold_gain} silver)"
                )
            };
            return WorldUseOutcome::Messages(vec![msg]);
        }

        // Bone Bridge Pedestal (`driver == 89`, `basis`): place a bone or pulse to unseal nearby Bone Wall.
        if driver == 89 {
            if let Some(bslot) = ch
                .inventory
                .iter()
                .enumerate()
                .find(|(_, o)| o.as_ref().is_some_and(|i| i.driver == 89))
                .map(|(i, _)| i)
            {
                ch.inventory[bslot] = None;
            }
            self.spawn_tile_effect(x, y, &[CEF_PULSE, tick as i32], tick + TICKS / 2);
            if self.open_nearest_closed_door(x, y, 16, tick) {
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c2The skeletal pedestal resonates and parts a nearby barrier!".into(),
                ]);
            }
            return WorldUseOutcome::Messages(vec!["You activate the bone pedestal.".into()]);
        }

        // Bone Bridge Ladders (`driver == 90`)
        if driver == 90 {
            let _ = self.open_nearest_closed_door(x, y, 8, tick);
            return WorldUseOutcome::Messages(vec![
                "\u{00B0}c5You climb the skeletal ladder along the Bone Bridge.".into(),
            ]);
        }

        // Grimroot Grimoire of Animation / Moving Pillar / Secret Mine Wall (`driver == 122`, Zone 29)
        if driver == 122 {
            let is_grimoire = self
                .items
                .get(&(x, y))
                .is_some_and(|wi| wi.item.name.to_ascii_lowercase().contains("grimoire"));
            if is_grimoire {
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c5Grimoire of Animation: \u{00B0}c0Dense runes describe how ancient mages bound spirits into stone pillars and bone guardians.".into(),
                ]);
            }
            if !is_open {
                self.open_door_at(x, y, tick);
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c2The heavy stone slides aside, revealing a hidden passage!".into(),
                ]);
            }
            return WorldUseOutcome::None;
        }

        // Light-puzzle sealed doors (`driver == 9`, e.g. `palace_door`)
        if driver == 9 {
            if is_open {
                return WorldUseOutcome::None;
            }
            let torches_nearby = self
                .items
                .iter()
                .filter(|&(&(ix, iy), wi)| {
                    wi.item.driver == 17 && (ix - x).abs().max((iy - y).abs()) <= 24
                })
                .count();
            let all_lit = self
                .items
                .iter()
                .filter(|&(&(ix, iy), wi)| {
                    wi.item.driver == 17 && (ix - x).abs().max((iy - y).abs()) <= 24
                })
                .all(|(_, wi)| wi.item.drdata.first().copied().unwrap_or(0) != 0);
            if torches_nearby == 0 || all_lit {
                self.open_door_at(x, y, tick);
                return WorldUseOutcome::Messages(vec![
                    "\u{00B0}c2The ancient stone door grinds open!".into(),
                ]);
            }
            return WorldUseOutcome::Messages(vec![
                "The door is sealed by an ancient light mechanism — ignite all nearby torches!"
                    .into(),
            ]);
        }

        // Wall switch / lever / puzzle pad (`driver == 6`)
        if driver == 6 {
            if let Some(wi) = self.items.get_mut(&(x, y)) {
                if wi.is_door_open {
                    let occupied = (ch.x == x && ch.y == y) || self.npc_pos.contains_key(&(x, y));
                    if occupied {
                        return WorldUseOutcome::Messages(vec![
                            "Something is blocking the doorway.".into(),
                        ]);
                    }
                }
                wi.is_door_open = !wi.is_door_open;
                wi.item.sprite = if wi.is_door_open {
                    wi.closed_sprite.saturating_add(1)
                } else {
                    wi.closed_sprite
                };
            }
            let (tx, ty) =
                if drdata.len() >= 2 { (drdata[0] as i32, drdata[1] as i32) } else { (0, 0) };
            let opened = if tx == 0 && ty == 0 {
                self.open_nearest_closed_door(x, y, 8, tick)
            } else {
                self.open_door_at(tx, ty, tick)
            };
            if opened {
                return WorldUseOutcome::Messages(vec![
                    "You pull the lever and hear a door unlock nearby.".into(),
                ]);
            }
            if (1..255).contains(&tx)
                && (1..255).contains(&ty)
                && !self.map.is_blocked(tx, ty)
                && (item_name.to_ascii_lowercase().contains("teleport")
                    || item_desc.to_ascii_lowercase().contains("teleport")
                    || !self.items.contains_key(&(tx, ty)))
            {
                return WorldUseOutcome::Teleport {
                    area: ch.area_id,
                    x: tx,
                    y: ty,
                    msg: "\u{00B0}c5A hidden rune flashes and shifts you across the chamber!"
                        .into(),
                };
            }
            return WorldUseOutcome::Messages(vec![
                "The lever clicks, but nothing seems to happen.".into(),
            ]);
        }

        let Some(wi) = self.items.get_mut(&(x, y)) else {
            return WorldUseOutcome::None;
        };
        // Depot storage box (IF_DEPOT)
        if (flags & IF_DEPOT) != 0 {
            return WorldUseOutcome::OpenDepot;
        }
        // Teleport Network pad (driver == 18)
        if driver == 18 {
            return WorldUseOutcome::OpenTeleportMap;
        }
        // Shrine of Spell Change (`driver == 97`, Zone 3 `lfreduct`): reset Flash & Fireball and refund EXP.
        if wi.item.driver == 97 {
            let seyan = ch.class_id == 3;
            let mut refund = 0u32;
            for v in [V_FLASH, V_FIREBALL] {
                while ch.base_values[v] > 1 {
                    ch.base_values[v] -= 1;
                    refund =
                        refund.saturating_add(skill_raise_cost(v, ch.base_values[v] as i32, seyan));
                }
            }
            if refund == 0 {
                return WorldUseOutcome::Messages(vec![
                    "Neither Flash nor Fireball has raised points to refund.".into(),
                ]);
            }
            ch.exp_used = ch.exp_used.saturating_sub(refund);
            Self::recalc_char_stats(ch, rates, 0);
            return WorldUseOutcome::ShrineUsed(format!(
                "\u{00B0}c2The Shrine of Spell Change resets Flash & Fireball and refunds {refund} EXP!"
            ));
        }
        // World Shrines (`driver == 14 | 23 | 69 | 198` or name contains "shrine")
        if matches!(wi.item.driver, 14 | 23 | 69 | 198)
            || wi.item.name.to_ascii_lowercase().contains("shrine")
        {
            let nr = wi.item.drdata.first().copied().unwrap_or(((x.abs() + y.abs()) % 64) as u8)
                as usize;
            let word = (nr / 32).min(7);
            let bit = 1u32 << (nr & 31);
            if (ch.shrine_used[word] & bit) != 0 {
                return WorldUseOutcome::Messages(vec![
                    "You have already received this shrine's blessing.".into(),
                ]);
            }
            ch.shrine_used[word] |= bit;
            let exp_gain = 250u32.saturating_mul(rates.exp_multiplier);
            ch.exp = ch.exp.saturating_add(exp_gain);
            if ch.class_id == 2 {
                ch.base_values[V_MANA] = ch.base_values[V_MANA].saturating_add(1);
            } else {
                ch.base_values[V_HP] = ch.base_values[V_HP].saturating_add(1);
            }
            Self::recalc_char_stats(ch, rates, 0);
            ch.hp = ch.max_hp;
            ch.mana = ch.max_mana;
            ch.endurance = ch.max_endurance;
            return WorldUseOutcome::ShrineUsed(format!(
                "\u{00B0}c2The shrine blesses you! +{exp_gain} EXP, +1 base power, vitals restored."
            ));
        }
        // Doors (driver == 2, 31 steel, 38 Earth Demon gate, 41 Earth Demon, 47 Fire Demon Gate,
        // 58 Ice Palace Freak, 70 Trapdoor, 79 Pickable, 81 Pentagram boss, 125 Mine Judgement,
        // 134 Creeper, 137 Fire Rat steel, 187 Nomad Monk, 188 Saltmine, or IF_DOOR)
        if matches!(
            wi.item.driver,
            2 | 31 | 38 | 41 | 47 | 58 | 70 | 79 | 81 | 125 | 134 | 137 | 187 | 188
        ) || (wi.item.flags & IF_DOOR) != 0
        {
            if wi.item.driver == 2 && !wi.is_door_open && wi.item.drdata.len() >= 5 {
                let key_id = u32::from_le_bytes([
                    wi.item.drdata[1],
                    wi.item.drdata[2],
                    wi.item.drdata[3],
                    wi.item.drdata[4],
                ]);
                if key_id != 0 && !Self::has_key(ch, key_id) {
                    let can_pick = ch.prof[P_THIEF] >= 5
                        && (key_id & 0xFF) > 0
                        && (key_id & 0xFF) <= (ch.prof[P_THIEF] as u32 * 2);
                    if !can_pick {
                        return WorldUseOutcome::Messages(vec![
                            "The door is locked. You need the matching key.".into(),
                        ]);
                    }
                    wi.is_door_open = true;
                    wi.item.sprite = wi.closed_sprite.saturating_add(1);
                    wi.item.flags &= !(IF_MOVEBLOCK | IF_SIGHTBLOCK);
                    wi.auto_close_at_tick = Some(tick + 15 * TICKS);
                    return WorldUseOutcome::Messages(vec![
                        "\u{00B0}c2You deftly pick the door's lock!".into(),
                    ]);
                }
            }
            if wi.is_door_open {
                let occupied = (ch.x == x && ch.y == y) || self.npc_pos.contains_key(&(x, y));
                if occupied {
                    return WorldUseOutcome::Messages(vec![
                        "Something is blocking the doorway.".into()
                    ]);
                }
            }
            wi.is_door_open = !wi.is_door_open;
            if wi.is_door_open {
                wi.item.sprite = wi.closed_sprite.saturating_add(1);
                wi.item.flags &= !(IF_MOVEBLOCK | IF_SIGHTBLOCK);
                let auto_close = if matches!(
                    wi.item.driver,
                    31 | 38 | 41 | 47 | 58 | 70 | 79 | 81 | 125 | 134 | 137 | 187 | 188
                ) {
                    wi.item.drdata.get(6).copied().unwrap_or(1) != 0
                } else {
                    // Default standard doors (including `walldoor` with empty `arg`) to auto-close
                    // after 15s unless explicitly disabled via `drdata[5] == 0`.
                    wi.item.drdata.get(5).copied().unwrap_or(1) != 0
                };
                if auto_close {
                    wi.auto_close_at_tick = Some(tick + 15 * TICKS);
                }
            } else {
                wi.item.sprite = wi.closed_sprite;
                wi.item.flags |= IF_MOVEBLOCK | IF_SIGHTBLOCK;
                wi.auto_close_at_tick = None;
            }
            return WorldUseOutcome::None;
        }
        // Herbalist gathering: flowers, berries, mushrooms (`driver == 33` `crt_*` -> `alc_*`,
        // `driver == 129` `*_plant` -> `*` e.g. `lizard_brown_berry_plant` -> `lizard_brown_berry`).
        if wi.item.driver == 33 || wi.item.driver == 129 {
            if wi.respawn_at_tick.is_some() {
                return WorldUseOutcome::Messages(vec!["Nothing left to pick here yet.".into()]);
            }
            let picked_key = if wi.item.driver == 129 {
                wi.item.template_key.strip_suffix("_plant").unwrap_or(&wi.item.template_key).into()
            } else {
                wi.item.template_key.replacen("crt_", "alc_", 1)
            };
            let picked = self
                .templates
                .items
                .get(&picked_key)
                .map(ItemInstance::from_template)
                .unwrap_or_else(|| {
                    let mut c = wi.item.clone();
                    c.flags |= IF_TAKE;
                    c
                });
            let name = picked.name.clone();
            if let Some(slot) = Self::find_free_bag_slot(ch) {
                ch.inventory[slot] = Some(picked);
            } else if ch.citem.is_none() {
                ch.citem = Some(picked);
            } else {
                return WorldUseOutcome::Messages(vec!["Your backpack is full.".into()]);
            }
            let herb_lvl = ch.prof[P_HERBALIST] as u32;
            let cd_secs = 60u32.saturating_sub(herb_lvl * 2).max(15);
            wi.respawn_at_tick = Some(tick + cd_secs * TICKS);
            return WorldUseOutcome::Messages(vec![format!("\u{00B0}c2You picked {name}!")]);
        }
        // Chests (driver == 5) with optional key ID check.
        if wi.item.driver == 5 {
            if wi.item.drdata.len() >= 5 {
                let key_id = u32::from_le_bytes([
                    wi.item.drdata[1],
                    wi.item.drdata[2],
                    wi.item.drdata[3],
                    wi.item.drdata[4],
                ]);
                if key_id != 0 && !Self::has_key(ch, key_id) {
                    let can_pick = ch.prof[P_THIEF] >= 5
                        && (key_id & 0xFF) > 0
                        && (key_id & 0xFF) <= (ch.prof[P_THIEF] as u32 * 2);
                    if !can_pick {
                        return WorldUseOutcome::Messages(vec![
                            "The chest is locked. You need the matching key.".into(),
                        ]);
                    }
                }
            }
            let nr = wi.chest_nr.unwrap_or(0);
            if let Some(&ready) = self.chest_cooldowns.get(&(ch.id, nr)) {
                if tick < ready {
                    return WorldUseOutcome::Messages(vec!["The chest is empty.".into()]);
                }
            }
            let treasure_key = format!("treasure_{nr}");
            if let Some(tpl) = self.templates.items.get(&treasure_key) {
                let inst = ItemInstance::from_template(tpl);
                if (inst.flags & IF_MONEY) != 0 {
                    let payout = inst.value.max(1).saturating_mul(rates.gold_multiplier);
                    self.chest_cooldowns.insert((ch.id, nr), tick + 5 * 60 * TICKS);
                    ch.gold = ch.gold.saturating_add(payout);
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c2You found {} inside the chest!",
                        Self::format_currency(payout)
                    )]);
                }
                let name = inst.name.clone();
                if let Some(slot) = Self::find_free_bag_slot(ch) {
                    self.chest_cooldowns.insert((ch.id, nr), tick + 5 * 60 * TICKS);
                    ch.inventory[slot] = Some(inst);
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c2You found {name} inside the chest!"
                    )]);
                } else if ch.citem.is_none() {
                    self.chest_cooldowns.insert((ch.id, nr), tick + 5 * 60 * TICKS);
                    ch.citem = Some(inst);
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c2You found {name} inside the chest!"
                    )]);
                } else {
                    return WorldUseOutcome::Messages(vec![
                        "Your backpack is full. Free a slot before opening this chest.".into(),
                    ]);
                }
            }
            self.chest_cooldowns.insert((ch.id, nr), tick + 5 * 60 * TICKS);
            let gold = 25u32.saturating_mul(rates.gold_multiplier);
            ch.gold = ch.gold.saturating_add(gold);
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c2You found {} in the chest!",
                Self::format_currency(gold)
            )]);
        }
        // Random loot chests (driver == 34): drdata = [scale_lvl, tier]
        if wi.item.driver == 34 {
            let tier = wi.item.drdata.get(1).copied().unwrap_or(1).clamp(1, 3);
            let cd_key = 128u8.saturating_add(((x as u8).wrapping_mul(17) ^ (y as u8)) % 120);
            if let Some(&ready) = self.chest_cooldowns.get(&(ch.id, cd_key)) {
                if tick < ready {
                    return WorldUseOutcome::Messages(vec!["The chest is empty.".into()]);
                }
            }
            self.chest_cooldowns.insert((ch.id, cd_key), tick + 5 * 60 * TICKS);
            let roll = self.next_rand();
            let gold = (tier as u32 * 40 + (roll % 45)).saturating_mul(rates.gold_multiplier);
            ch.gold = ch.gold.saturating_add(gold);
            let loot_key = match roll % 4 {
                0 => format!("healing_potion{tier}"),
                1 => format!("mana_potion{tier}"),
                2 => format!("combo_potion{tier}"),
                _ => {
                    if ch.class_id == 2 {
                        format!("staff{tier}q1")
                    } else {
                        format!("sword{tier}q1")
                    }
                }
            };
            if let Some(tpl) = self.templates.items.get(&loot_key) {
                let inst = ItemInstance::from_template(tpl);
                let name = inst.name.clone();
                if let Some(slot) = Self::find_free_bag_slot(ch) {
                    ch.inventory[slot] = Some(inst);
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c2You found {gold} silver and {name} in the chest!"
                    )]);
                } else if ch.citem.is_none() {
                    ch.citem = Some(inst);
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c2You found {gold} silver and {name} in the chest!"
                    )]);
                }
            }
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c2You found {gold} silver in the chest!"
            )]);
        }
        // Readable world books, bookcases, drawers, notes & lore plaques (`driver == 16 | 80 | 85 | 94 | 192 | 197`)
        if matches!(wi.item.driver, 16 | 80 | 85 | 94 | 192 | 197) {
            return WorldUseOutcome::Messages(vec![Self::format_book_text(&wi.item)]);
        }
        // Holiday Tree (`driver == 142`) and Lollipop Chest (`driver == 143`)
        if wi.item.driver == 142 {
            ch.hp = ch.max_hp;
            ch.mana = ch.max_mana;
            ch.endurance = ch.max_endurance;
            return WorldUseOutcome::Messages(vec![
                "\u{00B0}c2Warm festive light radiates from the tree, restoring your vitals!"
                    .into(),
            ]);
        }
        if wi.item.driver == 143 {
            let already = ch
                .inventory
                .iter()
                .flatten()
                .any(|i| i.template_key.eq_ignore_ascii_case("xmaspop"));
            if already {
                return WorldUseOutcome::Messages(vec![
                    "You already have a festive Lollipop in your backpack.".into(),
                ]);
            }
            if let Some(tpl) = self.templates.items.get("xmaspop") {
                let pop = ItemInstance::from_template(tpl);
                if let Some(slot) = Self::find_free_bag_slot(ch) {
                    ch.inventory[slot] = Some(pop);
                    return WorldUseOutcome::Messages(vec![
                        "\u{00B0}c2You take a sweet Lollipop from the festive chest!".into(),
                    ]);
                }
            }
            return WorldUseOutcome::Messages(vec!["Your backpack is full.".into()]);
        }
        // Intra-zone & cross-zone teleporter (driver == 10, drdata = [x_lo, x_hi, y_lo, y_hi, area_lo, area_hi])
        if wi.item.driver == 10 && wi.item.drdata.len() >= 4 {
            if !ch.is_admin {
                if wi.item.min_level > 0 && ch.level < wi.item.min_level as i32 {
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c3This passage requires level {} (you are Lv.{}).",
                        wi.item.min_level, ch.level
                    )]);
                }
                if wi.item.max_level > 0 && ch.level > wi.item.max_level as i32 {
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c3This passage is restricted to level {} and below (you are Lv.{}).",
                        wi.item.max_level, ch.level
                    )]);
                }
            }
            let tx = u16::from_le_bytes([wi.item.drdata[0], wi.item.drdata[1]]) as i32;
            let ty = u16::from_le_bytes([wi.item.drdata[2], wi.item.drdata[3]]) as i32;
            let area = if wi.item.drdata.len() >= 6 {
                u16::from_le_bytes([wi.item.drdata[4], wi.item.drdata[5]])
            } else {
                0
            };
            if (1..255).contains(&tx) && (1..255).contains(&ty) {
                let target_area = if area == 0 { ch.area_id } else { area };
                return WorldUseOutcome::Teleport {
                    area: target_area,
                    x: tx,
                    y: ty,
                    msg: "\u{00B0}c5You step through the passage.".into(),
                };
            }
            return WorldUseOutcome::Messages(vec!["That passage appears sealed.".into()]);
        }
        // Ball trap (`driver == 3`) manual inspection.
        if wi.item.driver == 3 {
            return WorldUseOutcome::Messages(vec![
                "An ancient magical trap hums with volatile energy.".into(),
            ]);
        }
        // Signs / generic readable objects
        if !wi.item.description.is_empty() {
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c5{}: \u{00B0}c0{}",
                wi.item.name, wi.item.description
            )]);
        }
        WorldUseOutcome::None
    }

    pub fn shop_buy_price(item: &ItemInstance, barter: i16, trader_prof: u8) -> u32 {
        let base = item.value.max(10) as f32;
        let discount = (barter.max(0) as f32 * 0.005 + trader_prof as f32 * 0.01).min(0.45);
        (base * (1.2 - discount)).round().max(1.0) as u32
    }

    pub fn shop_sell_price(item: &ItemInstance, barter: i16, trader_prof: u8) -> u32 {
        let base = item.value as f32;
        let bonus = (barter.max(0) as f32 * 0.004 + trader_prof as f32 * 0.01).min(0.35);
        (base * (0.4 + bonus)).round().max(1.0) as u32
    }

    /// Auto-collect recently dropped (`decay_at_tick.is_some()`) ground loot within `radius` tiles
    /// directly into the player's purse (`IF_MONEY`) or free backpack slots.
    pub fn auto_loot_nearby(&mut self, ch: &mut CharacterRecord, radius: i32) -> Vec<String> {
        let coords: Vec<(i32, i32)> = self
            .items
            .iter()
            .filter(|&(&(ix, iy), wi)| {
                wi.decay_at_tick.is_some()
                    && (wi.item.flags & IF_TAKE) != 0
                    && (ix - ch.x).abs().max((iy - ch.y).abs()) <= radius
            })
            .map(|(&pos, _)| pos)
            .collect();
        let mut msgs = Vec::new();
        let mut changed = false;
        for pos in coords {
            let Some(wi) = self.items.remove(&pos) else { continue };
            let it = wi.item;
            if (it.flags & IF_MONEY) != 0 {
                let amt = it.value.max(1);
                ch.gold = ch.gold.saturating_add(amt);
                msgs.push(format!("\u{00B0}c2[Auto-Loot] Picked up {amt} silver."));
                changed = true;
            } else if let Some(slot) = Self::find_free_bag_slot(ch) {
                let iname = it.name.clone();
                ch.inventory[slot] = Some(it);
                msgs.push(format!("\u{00B0}c2[Auto-Loot] Picked up {iname}."));
                changed = true;
            } else {
                // Bag full — leave item on the ground.
                self.items.insert(pos, WorldItem { item: it, ..wi });
            }
        }
        if changed {
            self.mark_items_dirty();
        }
        msgs
    }

    /// Sell all common, unenchanted, non-quest items in backpack slots `BAG_START + 4..INVENTORYSIZE`
    /// (sparing F1-F4 quickslots, potions, orbs, keys, scrolls, and Fine/Enchanted/Runed/Mythic gear).
    /// Returns `(count_sold, total_gold)`.
    pub fn sell_junk_items(ch: &mut CharacterRecord) -> (usize, u32) {
        let barter = ch.eff_values[V_BARTER];
        let trader_prof = ch.prof[P_TRADER];
        let mut count = 0usize;
        let mut total = 0u32;
        for slot_ref in &mut ch.inventory[(BAG_START + 4)..INVENTORYSIZE] {
            let is_junk = slot_ref.as_ref().is_some_and(|it| {
                if it.value == 0
                    || (it.flags & (IF_QUEST | IF_BEYONDMAXMOD | IF_NODEPOT | IF_MONEY)) != 0
                {
                    return false;
                }
                if matches!(
                    it.driver,
                    1 | 12
                        | 13
                        | 14
                        | 16
                        | 29
                        | 32
                        | 52
                        | 55
                        | 59
                        | 61
                        | 64
                        | 77
                        | 83
                        | 85
                        | 88
                        | 89
                        | 93
                        | 94
                        | 95
                        | 118
                        | 126
                        | 128
                        | 130
                        | 132
                        | 133
                        | 136
                        | 146
                        | 192
                        | 193
                        | 197
                ) {
                    return false;
                }
                if it.name.starts_with("Fine ")
                    || it.name.starts_with("Enchanted ")
                    || it.name.starts_with("Runed ")
                    || it.name.starts_with("Mythic ")
                    || it.description.contains("(Gilded)")
                    || it.description.contains("(Silvered)")
                {
                    return false;
                }
                true
            });
            if is_junk {
                if let Some(it) = slot_ref.take() {
                    total = total.saturating_add(Self::shop_sell_price(&it, barter, trader_prof));
                    count += 1;
                }
            }
        }
        ch.gold = ch.gold.saturating_add(total);
        (count, total)
    }
}
