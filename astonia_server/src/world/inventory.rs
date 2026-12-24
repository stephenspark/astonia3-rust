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
            if (ci.flags & IF_NODEPOT) != 0 {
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
            if (ci.flags & IF_NODEPOT) != 0 {
                return Err("You cannot store that item in your depot.".into());
            }
            let item = ch.citem.take().unwrap();
            let name = item.name.clone();
            ch.depot[slot] = Some(item);
            return Ok(format!("Stored {name} in depot."));
        }
        Err("Nothing in that depot slot.".into())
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

    pub fn enhance_item_with_orb(
        target: &mut ItemInstance,
        orb: &ItemInstance,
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
        let cap = if (target.flags & IF_BEYONDMAXMOD) != 0 { 50 } else { 20 };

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

    pub fn enhance_item_with_metal(
        target: &mut ItemInstance,
        metal: &ItemInstance,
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
        let (label, boost) = if kind == 2 {
            ("Gilded", ((units / 25).max(1) * 2).min(8) as i16)
        } else {
            ("Silvered", (units / 25).clamp(1, 4) as i16)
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
            _ => return Err("Recipes: /brew healing | /brew mana | /brew combo (needs 1 empty flask + 1 alc_* herb).".into()),
        };
        let flask_slot = ch.inventory.iter().enumerate().find_map(|(i, o)| {
            o.as_ref().and_then(|it| {
                (it.driver == 32 || it.template_key.starts_with("empty_potion")).then_some(i)
            })
        });
        let Some(fslot) = flask_slot else {
            return Err("You need an Empty Potion flask in your backpack.".into());
        };
        let ing_slot = ch.inventory.iter().enumerate().find_map(|(i, o)| {
            o.as_ref().and_then(|it| {
                (i != fslot && (it.template_key.starts_with("alc_") || it.id == 0x0100_0043))
                    .then_some(i)
            })
        });
        let ing_in_citem = ing_slot.is_none()
            && ch
                .citem
                .as_ref()
                .map(|it| it.template_key.starts_with("alc_") || it.id == 0x0100_0043)
                .unwrap_or(false);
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
        let out_key = format!("{kind}_potion{tier}");
        let Some(tpl) = templates.items.get(&out_key) else {
            return Err(format!("Potion template '{out_key}' not found."));
        };
        let potion = ItemInstance::from_template(tpl);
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
    ) -> Result<(String, bool), String> {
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
            match Self::enhance_item_with_orb(&mut target, &item) {
                Ok(msg) => {
                    ch.citem = Some(target);
                    ch.inventory[slot] = None;
                    return Ok((msg, false));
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
            match Self::enhance_item_with_metal(&mut target, &item) {
                Ok(msg) => {
                    ch.citem = Some(target);
                    ch.inventory[slot] = None;
                    return Ok((msg, false));
                }
                Err(e) => {
                    ch.citem = Some(target);
                    return Err(e);
                }
            }
        }
        // Interactive alchemy brewing: use empty flask while holding an alc_* ingredient.
        if item.driver == 32 {
            if let Some(ref ing) = ch.citem {
                if ing.template_key.starts_with("alc_") || ing.id == 0x0100_0043 {
                    let recipe = if ing.template_key.contains("mushroom") {
                        "healing"
                    } else if ing.template_key.contains("berry") {
                        "combo"
                    } else {
                        "mana"
                    };
                    return Self::brew_potion(ch, recipe, templates).map(|m| (m, false));
                }
            }
            return Err("Hold an herb/berry/mushroom or use /brew healing|mana|combo.".into());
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
            let empty_key = format!("empty_potion{}", size.clamp(1, 3));
            ch.inventory[slot] = templates.items.get(&empty_key).map(ItemInstance::from_template);
            return Ok((format!("\u{00B0}c2You drink the {}.", item.name), false));
        }
        // Recall scrolls (name contains "Recall")
        if item.name.to_ascii_lowercase().contains("recall") {
            ch.x = SPAWN_X;
            ch.y = SPAWN_Y;
            ch.inventory[slot] = None;
            return Ok(("\u{00B0}c5A warm light carries you back to the courtyard.".into(), true));
        }
        Err(format!("You cannot use {}.", item.name))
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
            ch.gold = ch.gold.saturating_add(val);
            return Ok(format!("\u{00B0}c2Picked up {} gold.", removed.item.value));
        }
        if ch.citem.is_none() {
            let removed = self.items.remove(&(x, y)).unwrap();
            let name = removed.item.name.clone();
            ch.citem = Some(removed.item);
            return Ok(format!("Picked up {name}."));
        }
        if let Some(slot) = Self::find_free_bag_slot(ch) {
            let removed = self.items.remove(&(x, y)).unwrap();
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
        if (item.flags & IF_QUEST) != 0 {
            return Err("You cannot drop a quest item.".into());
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
        Ok(format!("Dropped {name}."))
    }

    /// Interact with a world item (doors, chests, teleporters, depots, transport pads, signs).
    pub fn use_world_item(
        &mut self,
        ch: &mut CharacterRecord,
        x: i32,
        y: i32,
        rates: &WorldRates,
        tick: u32,
    ) -> WorldUseOutcome {
        let Some(wi) = self.items.get_mut(&(x, y)) else {
            return WorldUseOutcome::None;
        };
        // Depot storage box (IF_DEPOT)
        if (wi.item.flags & IF_DEPOT) != 0 {
            return WorldUseOutcome::OpenDepot;
        }
        // Teleport Network pad (driver == 18)
        if wi.item.driver == 18 {
            return WorldUseOutcome::OpenTeleportMap;
        }
        // World Shrines (driver == 112 or name contains "shrine")
        if wi.item.driver == 112 || wi.item.name.to_ascii_lowercase().contains("shrine") {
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
        // Doors (driver == 2 or IF_DOOR) with optional key ID check & auto-close timer.
        if wi.item.driver == 2 || (wi.item.flags & IF_DOOR) != 0 {
            if !wi.is_door_open && wi.item.drdata.len() >= 5 {
                let key_id = u32::from_le_bytes([
                    wi.item.drdata[1],
                    wi.item.drdata[2],
                    wi.item.drdata[3],
                    wi.item.drdata[4],
                ]);
                if key_id != 0 && !Self::has_key(ch, key_id) {
                    return WorldUseOutcome::Messages(vec![
                        "The door is locked. You need the matching key.".into(),
                    ]);
                }
            }
            wi.is_door_open = !wi.is_door_open;
            if wi.is_door_open {
                wi.item.sprite = wi.closed_sprite.saturating_add(1);
                wi.item.flags &= !(IF_MOVEBLOCK | IF_SIGHTBLOCK);
                if wi.item.drdata.get(5).copied().unwrap_or(0) != 0 {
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
                    return WorldUseOutcome::Messages(vec![
                        "The chest is locked. You need the matching key.".into(),
                    ]);
                }
            }
            let nr = wi.chest_nr.unwrap_or(0);
            if let Some(&ready) = self.chest_cooldowns.get(&(ch.id, nr)) {
                if tick < ready {
                    return WorldUseOutcome::Messages(vec!["The chest is empty.".into()]);
                }
            }
            self.chest_cooldowns.insert((ch.id, nr), tick + 5 * 60 * TICKS);
            let treasure_key = format!("treasure_{nr}");
            if let Some(tpl) = self.templates.items.get(&treasure_key) {
                let inst = ItemInstance::from_template(tpl);
                let name = inst.name.clone();
                if let Some(slot) = Self::find_free_bag_slot(ch) {
                    ch.inventory[slot] = Some(inst);
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c2You found {name} inside the chest!"
                    )]);
                } else if ch.citem.is_none() {
                    ch.citem = Some(inst);
                    return WorldUseOutcome::Messages(vec![format!(
                        "\u{00B0}c2You found {name} inside the chest!"
                    )]);
                }
            }
            let gold = 25u32.saturating_mul(rates.gold_multiplier);
            ch.gold = ch.gold.saturating_add(gold);
            return WorldUseOutcome::Messages(vec![format!(
                "\u{00B0}c2You found {gold} gold in the chest!"
            )]);
        }
        // Intra-zone & cross-zone teleporter (driver == 10, drdata = [x_lo, x_hi, y_lo, y_hi, area_lo, area_hi])
        if wi.item.driver == 10 && wi.item.drdata.len() >= 4 {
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
        // Wall switch / lever (`driver == 6`) that opens a linked door at `(drdata[0], drdata[1])`.
        if wi.item.driver == 6 && wi.item.drdata.len() >= 2 {
            let tx = wi.item.drdata[0] as i32;
            let ty = wi.item.drdata[1] as i32;
            if self.open_door_at(tx, ty, tick) {
                return WorldUseOutcome::Messages(vec![
                    "You pull the lever and hear a door unlock nearby.".into(),
                ]);
            }
            return WorldUseOutcome::Messages(vec![
                "The lever clicks, but nothing seems to happen.".into(),
            ]);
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
}
