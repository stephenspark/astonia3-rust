//! Slash command handler (/rates, /quests, /teleport, /depot, /bank, /clan, /mail, etc.).

use std::path::PathBuf;

use crate::companion::CompanionState;
use crate::db::{QuestState, SqliteStore, Store};
use crate::items::ItemInstance;
use crate::quests::{QuestCatalog, QuestOutcome};
use crate::session::*;
use crate::world::{PlayerIntent, World, open_depot_window};
use crate::zones::{TELEPORT_NODES, ZoneManager, teleport_unlock_mask};
use astonia_proto::{
    COMP_STANCE_AGGRESSIVE, COMP_STANCE_DEFENSIVE, COMP_STANCE_PASSIVE, COMP_TYPE_MAGE,
    COMP_TYPE_SEYAN, COMP_TYPE_WARRIOR, P_MERCENARY, PROF_TABLE, WorldRates, find_prof_by_name,
};

#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_command(
    sess: &mut ClientSession,
    text: &str,
    store: &SqliteStore,
    zones: &mut ZoneManager,
    rates: &mut WorldRates,
    quests: &mut QuestCatalog,
    quest_dir: &PathBuf,
    online_names: &[String],
    social: &mut Vec<SocialEvent>,
) -> Option<(String, String)> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(cmd) = trimmed.strip_prefix('/') {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        let verb = parts.first().copied().unwrap_or("").to_ascii_lowercase();
        let is_admin = sess.char_rec.as_ref().map(|c| c.is_admin).unwrap_or(false);
        let can_qa = sess.can_use_qa_commands();
        let bless = sess.bless_bonus();
        let cur_area = sess.area_id();
        match verb.as_str() {
            "help" => {
                sess.enc.push_text("\u{00B0}c5Commands: \u{00B0}c0/rates, /quests, /prof, /brew, /enhance, /sortbag, /selljunk, /autoloot, /seyan, /arena, /duel, /party, /p, /pay, /military, /clan, /mail, /teleport, /depot, /bank, /deposit, /withdraw, /companion, /tell, /shout, /ignore, /pos, /stats, /who");
                if is_admin {
                    sess.enc.push_text("\u{00B0}c5Admin: \u{00B0}c0/rates set|reset, /reloadquests, /zone <id> [x y], /tp <x> <y>, /time <day|dusk|night|auto>, /heal, /givexp <n>, /givegold <n>, /giveitem <key>, /spawn <npc>, /backup, /shutdown");
                }
            }
            "arena" => {
                if let (Some(ch), Some(world)) = (sess.char_rec.as_ref(), zones.zone_mut(cur_area))
                {
                    let near_arena = is_admin
                        || world.find_nearby_quest_npc(ch.x, ch.y, "Arenamaster", 16)
                        || world.find_nearby_quest_npc(ch.x, ch.y, "Arenamanager", 16);
                    if !near_arena {
                        sess.enc.push_text("\u{00B0}c3Visit the Aston Arena (Arenamaster / Arenamanager) to summon a challenger.");
                    } else {
                        let req_lvl =
                            parts.get(1).and_then(|s| s.parse::<i32>().ok()).unwrap_or(ch.level);
                        match world.spawn_arena_challenger(req_lvl, ch.x, ch.y) {
                            Ok((_, name, lvl)) => {
                                sess.enc.push_sound(crate::wire::SFX_WARCRY, -200, 0);
                                sess.enc.push_text(&format!(
                                    "\u{00B0}c5Arena Trial: \u{00B0}c0{name} (Lv.{lvl}) steps onto the sands! Defeat them to claim Arena Chips."
                                ));
                            }
                            Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                        }
                    }
                }
            }
            "duel" => {
                let sub = parts.get(1).copied().unwrap_or("");
                if sub.is_empty() {
                    sess.enc.push_text("Usage: /duel <player> | /duel accept | /duel forfeit");
                } else if sub.eq_ignore_ascii_case("accept") {
                    social.push(SocialEvent::DuelAccept { accepter_cn: sess.cn });
                } else if sub.eq_ignore_ascii_case("forfeit") || sub.eq_ignore_ascii_case("cancel")
                {
                    social.push(SocialEvent::DuelForfeit { player_cn: sess.cn });
                } else {
                    social.push(SocialEvent::DuelInvite {
                        from_cn: sess.cn,
                        target_name: sub.to_string(),
                    });
                }
            }
            "party" => {
                let sub = parts.get(1).copied().unwrap_or("status").to_ascii_lowercase();
                match sub.as_str() {
                    "invite" if parts.len() >= 3 => {
                        social.push(SocialEvent::PartyInvite {
                            from_cn: sess.cn,
                            target_name: parts[2].to_string(),
                        });
                    }
                    "accept" | "join" => {
                        social.push(SocialEvent::PartyAccept { member_cn: sess.cn });
                    }
                    "leave" | "quit" => {
                        social.push(SocialEvent::PartyLeave { member_cn: sess.cn });
                    }
                    "kick" if parts.len() >= 3 => {
                        social.push(SocialEvent::PartyKick {
                            leader_cn: sess.cn,
                            target_name: parts[2].to_string(),
                        });
                    }
                    "say" if parts.len() >= 3 => {
                        social.push(SocialEvent::PartySay {
                            sender_cn: sess.cn,
                            msg: parts[2..].join(" "),
                        });
                    }
                    _ => {
                        social.push(SocialEvent::PartyStatus { viewer_cn: sess.cn });
                    }
                }
            }
            "p" if parts.len() >= 2 => {
                social
                    .push(SocialEvent::PartySay { sender_cn: sess.cn, msg: parts[1..].join(" ") });
            }
            "pay" | "trade" if parts.len() >= 3 => {
                if let Ok(amount) = parts[2].parse::<u32>() {
                    if amount == 0 {
                        sess.enc.push_text("\u{00B0}c3Amount must be greater than zero.");
                    } else {
                        social.push(SocialEvent::PayGold {
                            from_cn: sess.cn,
                            target_name: parts[1].to_string(),
                            amount,
                        });
                    }
                } else {
                    sess.enc.push_text("Usage: /pay <player> <amount>");
                }
            }
            "seyan" | "seyandu" => {
                if let Some(ch) = sess.char_rec.as_mut() {
                    match World::promote_to_seyan(ch, rates, bless) {
                        Ok(msg) => {
                            crate::db::save_character_async_or_sync(store, ch);
                            sess.enc.push_sound(crate::wire::SFX_CHIME, -150, 0);
                            sess.enc.push_text(&msg);
                        }
                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                    }
                }
            }
            "military" | "mil" | "rank" => {
                if let Some(ch) = sess.char_rec.as_ref() {
                    sess.enc.push_text(&format!(
                        "\u{00B0}c5Military Rank:\u{00B0}c0 {} ({} pts, {}x rate, Mercenary +{:.0}%)",
                        military_rank_name(ch.mil_exp),
                        ch.mil_exp,
                        rates.military_multiplier,
                        ch.prof[P_MERCENARY] as f32 * 2.0
                    ));
                }
            }
            "clan" => {
                let sub = parts.get(1).copied().unwrap_or("info").to_ascii_lowercase();
                match sub.as_str() {
                    "create" if parts.len() >= 3 => {
                        let nm = parts[2..].join(" ");
                        if let Some(ch) = sess.char_rec.as_mut() {
                            if crate::security::is_clan_create_on_cooldown(ch.account_id, ch.id) {
                                sess.enc.push_text(
                                    "\u{00B0}c3Please wait before creating another clan.",
                                );
                                return None;
                            }
                            match store.create_clan(ch.id, &nm) {
                                Ok(cid) => {
                                    crate::security::record_clan_created(ch.account_id, ch.id);
                                    ch.clan_id = cid;
                                    sess.enc.push_text(&format!(
                                        "\u{00B0}c2Founded clan '{nm}' (id={cid})!"
                                    ));
                                    push_clan_card_sync(&mut sess.enc, store, ch);
                                }
                                Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                            }
                        }
                    }
                    "invite" if parts.len() >= 3 => {
                        let target = parts[2];
                        if let Some(ch) = sess.char_rec.as_ref() {
                            if ch.clan_id == 0 {
                                sess.enc.push_text("\u{00B0}c3You are not in a clan.");
                            } else {
                                match store.invite_to_clan(ch.id, ch.clan_id, target) {
                                    Ok(canonical) => sess.enc.push_text(&format!(
                                        "\u{00B0}c2Invited {canonical} to your clan. They can now run /clan join <clan>."
                                    )),
                                    Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                                }
                            }
                        }
                    }
                    "kick" if parts.len() >= 3 => {
                        let target = parts[2];
                        if let Some(ch) = sess.char_rec.as_ref() {
                            if ch.clan_id == 0 {
                                sess.enc.push_text("\u{00B0}c3You are not in a clan.");
                            } else {
                                match store.kick_clan_member(ch.id, ch.clan_id, target) {
                                    Ok((kicked_id, canonical)) => {
                                        social.push(SocialEvent::ClanKicked { char_id: kicked_id });
                                        sess.enc.push_text(&format!(
                                            "\u{00B0}c2Removed {canonical} from your clan."
                                        ));
                                        push_clan_card_sync(&mut sess.enc, store, ch);
                                    }
                                    Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                                }
                            }
                        }
                    }
                    "promote" | "demote" if parts.len() >= 3 => {
                        let target = parts[2];
                        let new_rank = if sub == "promote" { 2 } else { 0 };
                        if let Some(ch) = sess.char_rec.as_ref() {
                            if ch.clan_id == 0 {
                                sess.enc.push_text("\u{00B0}c3You are not in a clan.");
                            } else {
                                match store
                                    .set_clan_member_rank(ch.id, ch.clan_id, target, new_rank)
                                {
                                    Ok(canonical) => {
                                        let label =
                                            if new_rank >= 2 { "Officer" } else { "Member" };
                                        sess.enc.push_text(&format!(
                                            "\u{00B0}c2Set {canonical}'s clan rank to {label}."
                                        ));
                                        push_clan_card_sync(&mut sess.enc, store, ch);
                                    }
                                    Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                                }
                            }
                        }
                    }
                    "join" if parts.len() >= 3 => {
                        let nm = parts[2..].join(" ");
                        if let Some(ch) = sess.char_rec.as_mut() {
                            match store.join_clan(ch.id, &nm) {
                                Ok(cid) => {
                                    ch.clan_id = cid;
                                    let bonus = store
                                        .get_clan_info(cid)
                                        .ok()
                                        .flatten()
                                        .map(|i| i.jewels as i16)
                                        .unwrap_or(0);
                                    sess.clan_bonus = bonus;
                                    let total = sess.bless_bonus();
                                    let ch = sess.char_rec.as_mut()?;
                                    World::recalc_char_stats(ch, rates, total);
                                    sess.enc.push_text(&format!(
                                        "\u{00B0}c2Joined clan '{nm}'! (Clan Jewel bonus: +{bonus})"
                                    ));
                                    push_clan_card_sync(&mut sess.enc, store, ch);
                                }
                                Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                            }
                        }
                    }
                    "leave" => {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            let _ = store.leave_clan(ch.id);
                            ch.clan_id = 0;
                            sess.clan_bonus = 0;
                            let total = sess.bless_bonus();
                            let ch = sess.char_rec.as_mut()?;
                            World::recalc_char_stats(ch, rates, total);
                            sess.enc.push_text("You have left your clan.");
                            push_clan_card_sync(&mut sess.enc, store, ch);
                        }
                    }
                    "deposit" if parts.len() >= 3 => {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            if ch.clan_id == 0 {
                                sess.enc.push_text("\u{00B0}c3You are not in a clan.");
                            } else {
                                let amt = if parts[2].eq_ignore_ascii_case("all") {
                                    ch.gold
                                } else {
                                    parts[2].parse::<u32>().unwrap_or(0).min(ch.gold)
                                };
                                if amt == 0 {
                                    sess.enc.push_text("\u{00B0}c3Nothing to deposit.");
                                } else {
                                    match store.deposit_clan_vault(ch.id, ch.clan_id, amt) {
                                        Ok(bal) => {
                                            ch.gold -= amt;
                                            crate::db::save_character_async_or_sync(store, ch);
                                            sess.enc.push_text(&format!(
                                                "\u{00B0}c2Deposited {} into Clan Vault (balance: {}).",
                                                World::format_currency(amt),
                                                World::format_currency(bal)
                                            ));
                                            push_clan_card_sync(&mut sess.enc, store, ch);
                                        }
                                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                                    }
                                }
                            }
                        }
                    }
                    "withdraw" if parts.len() >= 3 => {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            if ch.clan_id == 0 {
                                sess.enc.push_text("\u{00B0}c3You are not in a clan.");
                            } else if let Ok(amt) = parts[2].parse::<u32>() {
                                if amt == 0 {
                                    sess.enc.push_text("\u{00B0}c3Amount must be positive.");
                                } else {
                                    match store.withdraw_clan_vault(ch.id, ch.clan_id, amt) {
                                        Ok(bal) => {
                                            ch.gold = ch.gold.saturating_add(amt);
                                            crate::db::save_character_async_or_sync(store, ch);
                                            sess.enc.push_text(&format!(
                                                "\u{00B0}c2Withdrew {} from Clan Vault (balance: {}).",
                                                World::format_currency(amt),
                                                World::format_currency(bal)
                                            ));
                                            push_clan_card_sync(&mut sess.enc, store, ch);
                                        }
                                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                                    }
                                }
                            } else {
                                sess.enc
                                    .push_text("\u{00B0}c3Usage: /clan withdraw <positive amount>");
                            }
                        }
                    }
                    "upgrade" | "jewel" | "bonus" => {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            if ch.clan_id == 0 {
                                sess.enc.push_text("\u{00B0}c3You are not in a clan.");
                            } else {
                                const BASE_JEWEL_COST: u32 = 2500;
                                let clan_prof = ch.prof[astonia_proto::P_CLAN] as u32;
                                let disc_pct = (clan_prof * 2).min(40);
                                let jewel_cost = BASE_JEWEL_COST * (100 - disc_pct) / 100;
                                match store.upgrade_clan_jewel(ch.id, ch.clan_id, jewel_cost) {
                                    Ok((jewels, rem_vault)) => {
                                        let clan_id = ch.clan_id;
                                        sess.clan_bonus = jewels as i16;
                                        let total = sess.bless_bonus();
                                        let ch = sess.char_rec.as_mut()?;
                                        World::recalc_char_stats(ch, rates, total);
                                        social.push(SocialEvent::ClanJewelUpdated {
                                            clan_id,
                                            jewels: jewels as i16,
                                        });
                                        sess.enc.push_sound(crate::wire::SFX_CHIME, -150, 0);
                                        sess.enc.push_text(&format!(
                                            "\u{00B0}c2Forged Clan Jewel #{jewels}/10 (-{})! All clan members gain +{jewels} attributes (Vault: {}).",
                                            World::format_currency(jewel_cost),
                                            World::format_currency(rem_vault)
                                        ));
                                        push_clan_card_sync(&mut sess.enc, store, ch);
                                    }
                                    Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                                }
                            }
                        }
                    }
                    "say" if parts.len() >= 3 => {
                        if let Some(ch) = sess.char_rec.as_ref() {
                            if ch.clan_id == 0 {
                                sess.enc.push_text("\u{00B0}c3You are not in a clan.");
                            } else {
                                social.push(SocialEvent::ClanSay {
                                    clan_id: ch.clan_id,
                                    speaker: ch.name.clone(),
                                    msg: parts[2..].join(" "),
                                });
                            }
                        }
                    }
                    _ => {
                        if let Some(ch) = sess.char_rec.as_ref() {
                            push_clan_card_sync(&mut sess.enc, store, ch);
                            if ch.clan_id == 0 {
                                sess.enc.push_text("You are not in a clan. Use /clan create <name> or /clan join <name>.");
                            } else if let Ok(Some(info)) = store.get_clan_info(ch.clan_id) {
                                let members: Vec<String> =
                                    info.members.iter().map(|(n, _)| n.clone()).collect();
                                sess.enc.push_text(&format!(
                                    "\u{00B0}c5Clan {} (id={}, Vault {} Gold, Jewels {}/10 [+{j} stats]): \u{00B0}c0{}",
                                    info.name,
                                    info.id,
                                    info.vault_gold,
                                    info.jewels,
                                    members.join(", "),
                                    j = info.jewels
                                ));
                                sess.enc.push_text("  Commands: /clan invite <p>, /clan promote <p>, /clan kick <p>, /clan deposit <n>, /clan withdraw <n>, /clan upgrade, /clan say <msg>, /clan leave");
                            }
                        }
                    }
                }
            }
            "mail" => {
                let sub = parts.get(1).copied().unwrap_or("list").to_ascii_lowercase();
                match sub.as_str() {
                    "send" if parts.len() >= 4 => {
                        let (acct_id, char_id, from) =
                            sess.char_rec.as_ref().map(|c| (c.account_id, c.id, c.name.clone()))?;
                        if crate::security::is_mail_on_cooldown(acct_id, char_id) {
                            sess.enc.push_text(
                                "\u{00B0}c3Please wait a few seconds before sending more mail.",
                            );
                            return None;
                        }
                        let to = parts[2];
                        let body = parts[3..].join(" ");
                        match store.send_mail(&from, to, &body) {
                            Ok(()) => {
                                crate::security::record_mail_sent(acct_id, char_id);
                                sess.enc.push_text(&format!("\u{00B0}c2Sent mail to {to}."));
                            }
                            Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                        }
                    }
                    "clear" => {
                        if let Some(ch) = sess.char_rec.as_ref() {
                            let n = store.clear_mail(&ch.name).unwrap_or(0);
                            sess.enc.push_text(&format!("Cleared {n} mail message(s)."));
                        }
                    }
                    _ => {
                        if let Some(ch) = sess.char_rec.as_ref() {
                            let inbox = store.list_mail(&ch.name).unwrap_or_default();
                            if inbox.is_empty() {
                                sess.enc
                                    .push_text("No mail. Send with /mail send <player> <message>.");
                            } else {
                                sess.enc.push_text(&format!("\u{00B0}c5Mail ({}):", inbox.len()));
                                for m in inbox.iter().take(10) {
                                    sess.enc
                                        .push_text(&format!("  From {}: {}", m.sender, m.content));
                                }
                            }
                        }
                    }
                }
            }
            "brew" => {
                let recipe = parts.get(1).copied().unwrap_or("");
                if let (Some(ch), Some(world)) = (sess.char_rec.as_mut(), zones.zone(cur_area)) {
                    match World::brew_potion(ch, recipe, &world.templates) {
                        Ok(msg) => {
                            crate::db::save_character_async_or_sync(store, ch);
                            sess.enc.push_text(&msg);
                        }
                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                    }
                }
            }
            "enhance" | "craft" => {
                if let Some(ch) = sess.char_rec.as_mut() {
                    let mat_slot = ch.inventory.iter().enumerate().find_map(|(i, o)| {
                        o.as_ref().and_then(|it| (it.driver == 83 || it.driver == 61).then_some(i))
                    });
                    if let (Some(mslot), Some(mut target)) = (mat_slot, ch.citem.take()) {
                        let mat = ch.inventory[mslot].clone().unwrap();
                        let miner = ch.prof[astonia_proto::P_MINER];
                        let res = if mat.driver == 83 {
                            World::enhance_item_with_orb_prof(&mut target, &mat, miner)
                        } else {
                            World::enhance_item_with_metal_prof(&mut target, &mat, miner)
                        };
                        match res {
                            Ok(msg) => {
                                ch.citem = Some(target);
                                ch.inventory[mslot] = None;
                                World::recalc_char_stats(ch, rates, bless);
                                crate::db::save_character_async_or_sync(store, ch);
                                sess.enc.push_text(&msg);
                            }
                            Err(e) => {
                                ch.citem = Some(target);
                                sess.enc.push_text(&format!("\u{00B0}c3{e}"));
                            }
                        }
                    } else {
                        sess.enc.push_text("\u{00B0}c3Hold a piece of gear on your cursor and keep an orb or silver/gold in your bag.");
                    }
                }
            }
            "sortbag" | "sort" => {
                let include_quick = parts.get(1).is_some_and(|p| p.eq_ignore_ascii_case("all"));
                if let Some(ch) = sess.char_rec.as_mut() {
                    let n = World::sort_backpack(ch, include_quick);
                    crate::db::save_character_async_or_sync(store, ch);
                    if matches!(sess.container, OpenContainer::Merchant(_)) {
                        let barter = ch.eff_values[astonia_proto::V_BARTER];
                        let trader = ch.prof[astonia_proto::P_TRADER];
                        for (slot, item_opt) in ch
                            .inventory
                            .iter()
                            .enumerate()
                            .take(astonia_proto::INVENTORYSIZE)
                            .skip(astonia_proto::BAG_START)
                        {
                            let sp = item_opt
                                .as_ref()
                                .filter(|it| {
                                    (it.flags
                                        & (astonia_proto::IF_QUEST | astonia_proto::IF_NODROP))
                                        == 0
                                        && it.value > 0
                                })
                                .map(|it| World::shop_sell_price(it, barter, trader))
                                .unwrap_or(0);
                            sess.enc.push_itemprice(slot as u8, sp);
                        }
                    }
                    sess.enc.push_sound(crate::wire::SFX_CHIME, -250, 0);
                    sess.enc.push_text(&format!(
                        "\u{00B0}c2Sorted {n} backpack item(s){}.",
                        if include_quick { " (including F1-F4)" } else { " (F1-F4 kept in place)" }
                    ));
                }
            }
            "autoloot" => {
                let next_mode = match parts.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
                    Some("off" | "0" | "none") => astonia_proto::AUTO_LOOT_OFF,
                    Some("all" | "1" | "on") => astonia_proto::AUTO_LOOT_ALL,
                    Some("valuables" | "val" | "2" | "nojunk") => {
                        astonia_proto::AUTO_LOOT_VALUABLES
                    }
                    Some("rare" | "rare+" | "3" | "magic") => astonia_proto::AUTO_LOOT_RARE,
                    _ => (sess.auto_loot + 1) % 4,
                };
                sess.auto_loot = next_mode;
                if let Some(ch) = sess.char_rec.as_mut() {
                    ch.auto_loot = sess.auto_loot;
                    crate::db::save_character_async_or_sync(store, ch);
                }
                sess.enc.push_text(&format!("#L{}", sess.auto_loot));
                let desc = match sess.auto_loot {
                    astonia_proto::AUTO_LOOT_ALL => {
                        "\u{00B0}c2Auto-Loot: ALL — collects every dropped item into free bag slots."
                    }
                    astonia_proto::AUTO_LOOT_VALUABLES => {
                        "\u{00B0}c2Auto-Loot: VALUABLES — collects gold, quests, potions, orbs, keys & magic gear (skips common junk)."
                    }
                    astonia_proto::AUTO_LOOT_RARE => {
                        "\u{00B0}c2Auto-Loot: RARE+ — collects gold, quests & rare/enhanced gear only."
                    }
                    _ => {
                        "Auto-Loot: OFF — dropped loot stays on the ground (press G to quick-loot)."
                    }
                };
                sess.enc.push_text(desc);
            }
            "selljunk" => {
                let near_merchant = matches!(sess.container, OpenContainer::Merchant(_))
                    || sess.char_rec.as_ref().zip(zones.zone(cur_area)).is_some_and(|(c, w)| {
                        w.npcs.iter().any(|n| {
                            n.is_alive()
                                && n.is_merchant
                                && (n.x - c.x).abs().max((n.y - c.y).abs()) <= 8
                        })
                    });
                if !near_merchant {
                    sess.enc.push_text(
                        "\u{00B0}c3Stand near a Merchant or Trader (or open a shop) to sell junk.",
                    );
                } else if let Some(ch) = sess.char_rec.as_mut() {
                    let (count, total, sold_items) = World::sell_junk_items_recording(ch);
                    if count == 0 {
                        sess.enc.push_text(
                            "No common junk items found in backpack slots (F1-F4, potions, orbs, quests, and magic/modded gear are protected).",
                        );
                    } else {
                        for (it, price) in sold_items {
                            sess.record_buyback(it, price);
                        }
                        if let Some(ch) = sess.char_rec.as_ref() {
                            crate::db::save_character_async_or_sync(store, ch);
                            if matches!(sess.container, OpenContainer::Merchant(_)) {
                                let barter = ch.eff_values[astonia_proto::V_BARTER];
                                let trader = ch.prof[astonia_proto::P_TRADER];
                                for (slot, item_opt) in ch
                                    .inventory
                                    .iter()
                                    .enumerate()
                                    .take(astonia_proto::INVENTORYSIZE)
                                    .skip(astonia_proto::BAG_START)
                                {
                                    let sp = item_opt
                                        .as_ref()
                                        .filter(|it| {
                                            (it.flags
                                                & (astonia_proto::IF_QUEST
                                                    | astonia_proto::IF_NODROP))
                                                == 0
                                                && it.value > 0
                                        })
                                        .map(|it| World::shop_sell_price(it, barter, trader))
                                        .unwrap_or(0);
                                    sess.enc.push_itemprice(slot as u8, sp);
                                }
                            }
                        }
                        sess.enc.push_sound(crate::wire::SFX_CHIME, -180, 0);
                        sess.enc.push_text(&format!(
                            "\u{00B0}c2Sold {count} common item(s) for {total} silver! (Use /buyback to recover.)"
                        ));
                    }
                }
            }
            "buyback" => {
                let near_merchant = matches!(sess.container, OpenContainer::Merchant(_))
                    || sess.char_rec.as_ref().zip(zones.zone(cur_area)).is_some_and(|(c, w)| {
                        w.npcs.iter().any(|n| {
                            n.is_alive()
                                && n.is_merchant
                                && (n.x - c.x).abs().max((n.y - c.y).abs()) <= 8
                        })
                    });
                if !near_merchant {
                    sess.enc.push_text(
                        "\u{00B0}c3Stand near a Merchant or open a shop to buy back sold items.",
                    );
                } else if sess.buyback.is_empty() {
                    sess.enc
                        .push_text("No recently sold items available for buyback this session.");
                } else if matches!(
                    parts.get(1).map(|s| s.to_ascii_lowercase()).as_deref(),
                    Some("list")
                ) {
                    sess.enc.push_text("\u{00B0}c5--- Merchant Buyback (newest first) ---");
                    for (i, (it, price)) in sess.buyback.iter().enumerate() {
                        sess.enc.push_text(&format!(
                            "  #{}: {} ({})",
                            i + 1,
                            it.name,
                            World::format_currency(*price)
                        ));
                    }
                    sess.enc.push_text("Type /buyback [number] to recover an item (default #1).");
                } else {
                    let pick_idx = parts
                        .get(1)
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(1)
                        .saturating_sub(1);
                    if pick_idx >= sess.buyback.len() {
                        sess.enc.push_text(&format!(
                            "\u{00B0}c3Invalid buyback slot #{} (1..={}). Try /buyback list.",
                            pick_idx + 1,
                            sess.buyback.len()
                        ));
                    } else if let Some(ch) = sess.char_rec.as_mut() {
                        let price = sess.buyback[pick_idx].1;
                        if ch.gold < price {
                            sess.enc.push_text(&format!(
                                "\u{00B0}c3You need {} to buy back {}.",
                                World::format_currency(price),
                                sess.buyback[pick_idx].0.name
                            ));
                        } else if let Some(bag_slot) = World::find_free_bag_slot(ch) {
                            let (item, cost) = sess.buyback.remove(pick_idx).unwrap();
                            let name = item.name.clone();
                            ch.gold -= cost;
                            ch.inventory[bag_slot] = Some(item);
                            crate::db::save_character_async_or_sync(store, ch);
                            sess.enc.push_sound(crate::wire::SFX_CHIME, -180, 0);
                            sess.enc.push_text(&format!(
                                "\u{00B0}c2Bought back {name} for {}!",
                                World::format_currency(cost)
                            ));
                        } else {
                            sess.enc.push_text("\u{00B0}c3Your backpack is full.");
                        }
                    }
                }
            }
            "tell" | "msg" | "whisper" if parts.len() >= 3 => {
                let target = parts[1].to_string();
                let msg = parts[2..].join(" ");
                let from = sess.char_rec.as_ref().map(|c| c.name.clone()).unwrap_or_default();
                social.push(SocialEvent::Tell { from, to: target, msg });
            }
            "shout" | "yell" if parts.len() >= 2 => {
                let msg = parts[1..].join(" ");
                let speaker = sess.char_rec.as_ref().map(|c| c.name.clone()).unwrap_or_default();
                social.push(SocialEvent::Shout { speaker, msg });
            }
            "ignore" if parts.len() >= 2 => {
                let name = parts[1].to_ascii_lowercase();
                if sess.ignored.contains(&name) {
                    sess.ignored.remove(&name);
                    sess.enc.push_text(&format!("Unignored {}.", parts[1]));
                } else {
                    sess.ignored.insert(name);
                    sess.enc.push_text(&format!("Ignored {}.", parts[1]));
                }
            }
            "backup" => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else {
                    social.push(SocialEvent::BackupNow);
                    sess.enc.push_text("\u{00B0}c2SQLite backup requested.");
                }
            }
            "shutdown" => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else {
                    social.push(SocialEvent::ShutdownNow);
                    sess.enc.push_text("\u{00B0}c5Server shutting down gracefully...");
                }
            }
            "prof" => {
                if parts.len() >= 3 && parts[1].eq_ignore_ascii_case("train") {
                    if let Some(meta) = find_prof_by_name(parts[2]) {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            match World::learn_or_raise_prof(ch, meta.id, rates, bless) {
                                Ok(msg) => {
                                    crate::db::save_character_async_or_sync(store, ch);
                                    sess.enc.push_text(&msg);
                                }
                                Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                            }
                        }
                    } else {
                        sess.enc
                            .push_text(&format!("\u{00B0}c3Unknown profession '{}'.", parts[2]));
                    }
                } else if let Some(ch) = sess.char_rec.as_ref() {
                    sess.enc.push_text("\u{00B0}c5Professions (use /prof train <name>):");
                    let list: Vec<String> = PROF_TABLE
                        .iter()
                        .map(|p| format!("{} {}/{}", p.name, ch.prof[p.id], p.max_level))
                        .collect();
                    sess.enc.push_text(&format!("  {}", list.join("  ")));
                }
            }
            "pos" => {
                if let Some(ch) = sess.char_rec.as_ref() {
                    sess.enc
                        .push_text(&format!("Zone {} Position: ({}, {})", ch.area_id, ch.x, ch.y));
                }
            }
            "who" => {
                sess.enc.push_text(&format!(
                    "\u{00B0}c5Online ({}): \u{00B0}c0{}",
                    online_names.len(),
                    online_names.join(", ")
                ));
            }
            "stats" => {
                let total_buff = sess.bless_bonus();
                let bless_v = sess.bless.map(|(_, b)| b).unwrap_or(0);
                let pot_v = sess.potion_buff.map(|(_, b)| b).unwrap_or(0);
                let clan_v = sess.clan_bonus;
                let comp_str = sess
                    .companion
                    .as_ref()
                    .map(|c| format!("{} (Lv.{})", c.display_name(), c.level))
                    .unwrap_or_else(|| "None".into());
                if let Some(ch) = sess.char_rec.as_ref() {
                    let cls = match ch.class_id {
                        2 => "Mage",
                        3 => "Seyan'Du",
                        _ => "Warrior",
                    };
                    let crit = (5
                        + ch.eff_values[astonia_proto::V_TACTICS] as i32 / 3
                        + ch.prof[astonia_proto::P_ASSASSIN] as i32 / 2)
                        .clamp(5, 35);
                    let spell_crit = (4
                        + (ch.eff_values[astonia_proto::V_INT] as i32
                            + ch.eff_values[astonia_proto::V_WIS] as i32)
                            / 10)
                        .clamp(4, 28);
                    let is_day = World::is_daytime(crate::session::unix_now_u32());
                    let prof_v = World::passive_prof_attr_bonus(ch, is_day);
                    sess.enc.push_text(&format!(
                        "\u{00B0}c5{} \u{00B0}c0({cls} Lv.{})  HP {}/{}  MP {}/{}  End {}/{}  LS {}",
                        ch.name,
                        ch.level,
                        ch.hp,
                        ch.max_hp,
                        ch.mana,
                        ch.max_mana,
                        ch.endurance,
                        ch.max_endurance,
                        ch.lifeshield
                    ));
                    sess.enc.push_text(&format!(
                        "Coin: {} (Bank: {})  |  EXP: {}/{}  |  Melee Crit: {crit}%  Spell Crit: {spell_crit}%",
                        World::format_currency(ch.gold),
                        World::format_currency(ch.bank_gold),
                        ch.exp_used,
                        ch.exp
                    ));
                    sess.enc.push_text(&format!(
                        "Active Buffs: +{total_buff} (Bless +{bless_v}, Elixir +{pot_v}, Clan +{clan_v}, Prof +{prof_v})  |  Companion: {comp_str}"
                    ));
                    sess.enc.push_text(&format!(
                        "Rest Checkpoint: Zone {} ({}, {})  |  Auto-Loot: {}",
                        ch.rest_area,
                        ch.rest_x,
                        ch.rest_y,
                        match sess.auto_loot {
                            astonia_proto::AUTO_LOOT_ALL => "ALL",
                            astonia_proto::AUTO_LOOT_VALUABLES => "VALUABLES",
                            astonia_proto::AUTO_LOOT_RARE => "RARE+",
                            _ => "OFF",
                        }
                    ));
                    sess.enc.push_text(&format!(
                        "#S{}|{cls}|{}|{}/{}|{}/{}|{}/{}|{}|{}|{}|{}/{}|{}|{}|{}|{}|{}|{}|{}|{}|{},{},{}|{}",
                        ch.name.replace('|', " "),
                        ch.level,
                        ch.hp,
                        ch.max_hp,
                        ch.mana,
                        ch.max_mana,
                        ch.endurance,
                        ch.max_endurance,
                        ch.lifeshield,
                        ch.gold,
                        ch.bank_gold,
                        ch.exp_used,
                        ch.exp,
                        crit,
                        spell_crit,
                        total_buff,
                        bless_v,
                        pot_v,
                        clan_v,
                        prof_v,
                        comp_str.replace('|', " "),
                        ch.rest_area,
                        ch.rest_x,
                        ch.rest_y,
                        sess.auto_loot
                    ));
                }
            }
            "teleport" => {
                let mask = teleport_unlock_mask();
                sess.teleporter_open = true;
                sess.enc.push_teleport(&mask);
            }
            "zone" if parts.len() >= 2 => {
                if !can_qa {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let Ok(area_id) = parts[1].parse::<u16>() {
                    let (tx, ty) = if parts.len() >= 4 {
                        (
                            parts[2].parse::<i32>().unwrap_or(128),
                            parts[3].parse::<i32>().unwrap_or(128),
                        )
                    } else if let Some(node) = TELEPORT_NODES.iter().find(|n| n.area == area_id) {
                        (node.x, node.y)
                    } else {
                        (128, 128)
                    };
                    transition_player_zone(
                        sess,
                        zones,
                        store,
                        area_id,
                        tx,
                        ty,
                        Some(&format!("\u{00B0}c5Entered zone {area_id} at ({tx}, {ty}).")),
                    );
                }
            }
            "depot" => {
                if let Some(ch) = sess.char_rec.as_ref() {
                    sess.container = OpenContainer::Depot;
                    open_depot_window(&mut sess.enc, ch);
                    sess.enc.push_text("\u{00B0}c5Opened Your Depot (80 slots).");
                }
            }
            "bank" => {
                if let Some(ch) = sess.char_rec.as_ref() {
                    sess.enc.push_text(&format!("#B{}|{}", ch.bank_gold, ch.gold));
                    sess.enc.push_text(&format!(
                        "\u{00B0}c5Bank Balance:\u{00B0}c0 {} (carrying {}). Use /deposit <n|all> or /withdraw <n|all>.",
                        World::format_currency(ch.bank_gold),
                        World::format_currency(ch.gold)
                    ));
                }
            }
            "deposit" if parts.len() >= 2 => {
                if let Some(ch) = sess.char_rec.as_mut() {
                    let amt = if parts[1].eq_ignore_ascii_case("all") {
                        ch.gold
                    } else {
                        parts[1].parse::<u32>().unwrap_or(0).min(ch.gold)
                    };
                    if amt == 0 {
                        sess.enc.push_text("\u{00B0}c3Nothing to deposit.");
                    } else {
                        ch.gold -= amt;
                        ch.bank_gold = ch.bank_gold.saturating_add(amt);
                        crate::db::save_character_async_or_sync(store, ch);
                        sess.enc.push_text(&format!("#B{}|{}", ch.bank_gold, ch.gold));
                        sess.enc.push_text(&format!(
                            "\u{00B0}c2Deposited {}. Bank balance: {}.",
                            World::format_currency(amt),
                            World::format_currency(ch.bank_gold)
                        ));
                    }
                }
            }
            "withdraw" if parts.len() >= 2 => {
                if let Some(ch) = sess.char_rec.as_mut() {
                    let amt = if parts[1].eq_ignore_ascii_case("all") {
                        ch.bank_gold
                    } else {
                        parts[1].parse::<u32>().unwrap_or(0).min(ch.bank_gold)
                    };
                    if amt == 0 {
                        sess.enc.push_text("\u{00B0}c3Nothing to withdraw.");
                    } else {
                        ch.bank_gold -= amt;
                        ch.gold = ch.gold.saturating_add(amt);
                        crate::db::save_character_async_or_sync(store, ch);
                        sess.enc.push_text(&format!("#B{}|{}", ch.bank_gold, ch.gold));
                        sess.enc.push_text(&format!(
                            "\u{00B0}c2Withdrew {}. Bank balance: {}.",
                            World::format_currency(amt),
                            World::format_currency(ch.bank_gold)
                        ));
                    }
                }
            }
            "companion" => {
                let sub = parts.get(1).copied().unwrap_or("").to_ascii_lowercase();
                let area_id = sess.area_id();
                match sub.as_str() {
                    "warrior" | "knight" => {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            let c = CompanionState::summon_in_world(
                                ch,
                                sess.companion_cn,
                                COMP_TYPE_WARRIOR,
                                zones.zone(area_id),
                            );
                            ch.companion_kind = COMP_TYPE_WARRIOR;
                            ch.companion_stance = c.stance;
                            crate::db::save_character_async_or_sync(store, ch);
                            sess.enc
                                .push_text(&format!("\u{00B0}c2Summoned {}.", c.display_name()));
                            sess.enc.push_text(&c.summon_greeting());
                            sess.companion = Some(c);
                        }
                    }
                    "mage" => {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            let c = CompanionState::summon_in_world(
                                ch,
                                sess.companion_cn,
                                COMP_TYPE_MAGE,
                                zones.zone(area_id),
                            );
                            ch.companion_kind = COMP_TYPE_MAGE;
                            ch.companion_stance = c.stance;
                            crate::db::save_character_async_or_sync(store, ch);
                            sess.enc
                                .push_text(&format!("\u{00B0}c2Summoned {}.", c.display_name()));
                            sess.enc.push_text(&c.summon_greeting());
                            sess.companion = Some(c);
                        }
                    }
                    "seyan" | "seyandu" => {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            let c = CompanionState::summon_in_world(
                                ch,
                                sess.companion_cn,
                                COMP_TYPE_SEYAN,
                                zones.zone(area_id),
                            );
                            ch.companion_kind = COMP_TYPE_SEYAN;
                            ch.companion_stance = c.stance;
                            crate::db::save_character_async_or_sync(store, ch);
                            sess.enc
                                .push_text(&format!("\u{00B0}c2Summoned {}.", c.display_name()));
                            sess.enc.push_text(&c.summon_greeting());
                            sess.companion = Some(c);
                        }
                    }
                    "aggressive" => {
                        if let Some(c) = sess.companion.as_mut() {
                            c.stance = COMP_STANCE_AGGRESSIVE;
                            if let Some(ch) = sess.char_rec.as_mut() {
                                ch.companion_stance = COMP_STANCE_AGGRESSIVE;
                                crate::db::save_character_async_or_sync(store, ch);
                            }
                            sess.enc.push_text("Companion stance: Aggressive.");
                            sess.enc.push_text(&c.stance_ack());
                        }
                    }
                    "defensive" => {
                        if let Some(c) = sess.companion.as_mut() {
                            c.stance = COMP_STANCE_DEFENSIVE;
                            if let Some(ch) = sess.char_rec.as_mut() {
                                ch.companion_stance = COMP_STANCE_DEFENSIVE;
                                crate::db::save_character_async_or_sync(store, ch);
                            }
                            sess.enc.push_text("Companion stance: Defensive.");
                            sess.enc.push_text(&c.stance_ack());
                        }
                    }
                    "passive" => {
                        if let Some(c) = sess.companion.as_mut() {
                            c.stance = COMP_STANCE_PASSIVE;
                            if let Some(ch) = sess.char_rec.as_mut() {
                                ch.companion_stance = COMP_STANCE_PASSIVE;
                                crate::db::save_character_async_or_sync(store, ch);
                            }
                            sess.enc.push_text("Companion stance: Passive.");
                            sess.enc.push_text(&c.stance_ack());
                        }
                    }
                    "dismiss" => {
                        sess.companion = None;
                        if let Some(ch) = sess.char_rec.as_mut() {
                            ch.companion_kind = 0;
                            crate::db::save_character_async_or_sync(store, ch);
                        }
                        sess.vp.sync_companion(&mut sess.enc, CompanionState::dismissed_packet());
                        sess.enc.push_text("Companion dismissed.");
                    }
                    _ => {
                        sess.enc.push_text(
                            "Usage: /companion warrior|mage|seyan|aggressive|defensive|passive|dismiss",
                        );
                    }
                }
            }
            "tp" if parts.len() >= 3 => {
                if !can_qa {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let (Ok(tx), Ok(ty)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>())
                    && (1..255).contains(&tx)
                    && (1..255).contains(&ty)
                {
                    transition_player_zone(
                        sess,
                        zones,
                        store,
                        cur_area,
                        tx,
                        ty,
                        Some(&format!("\u{00B0}c5Teleported to ({tx}, {ty}).")),
                    );
                }
            }
            "time" => {
                if !can_qa {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else {
                    let arg = parts.get(1).copied().unwrap_or("").to_ascii_lowercase();
                    match arg.as_str() {
                        "day" | "noon" => {
                            set_world_time_override(Some(12 * 300));
                            social.push(SocialEvent::TimeChanged(effective_world_time_u32()));
                            sess.enc.push_text("\u{00B0}c5World time set to DAY (12:00).");
                        }
                        "dusk" | "dawn" => {
                            set_world_time_override(Some(19 * 300));
                            social.push(SocialEvent::TimeChanged(effective_world_time_u32()));
                            sess.enc.push_text("\u{00B0}c5World time set to DUSK (19:00).");
                        }
                        "night" | "midnight" => {
                            set_world_time_override(Some(23 * 300));
                            social.push(SocialEvent::TimeChanged(effective_world_time_u32()));
                            sess.enc.push_text("\u{00B0}c5World time set to NIGHT (23:00).");
                        }
                        "auto" | "live" | "reset" => {
                            set_world_time_override(None);
                            social.push(SocialEvent::TimeChanged(effective_world_time_u32()));
                            sess.enc.push_text("\u{00B0}c5World time reset to LIVE cycle.");
                        }
                        _ => {
                            let h = World::game_hour(effective_world_time_u32());
                            sess.enc.push_text(&format!(
                                "\u{00B0}c5Current world hour: {h:02}:00. Usage: /time <day|dusk|night|auto>"
                            ));
                        }
                    }
                }
            }
            "heal" => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let Some(ch) = sess.char_rec.as_mut() {
                    ch.hp = ch.max_hp;
                    ch.mana = ch.max_mana;
                    ch.endurance = ch.max_endurance;
                    sess.poison = None;
                    sess.burn = None;
                    sess.frozen_until_tick = 0;
                    if let Some(w) = zones.zone_mut(cur_area) {
                        w.clear_char_debuffs(sess.cn);
                    }
                    sess.enc.push_text("\u{00B0}c2Fully restored.");
                }
            }
            "spawn" if parts.len() >= 2 => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let (Some(ch), Some(world)) =
                    (sess.char_rec.as_ref(), zones.zone_mut(cur_area))
                {
                    if let Some(cn) = world.spawn_npc(parts[1], ch.x + 1, ch.y) {
                        sess.enc.push_text(&format!("\u{00B0}c2Spawned '{}' (cn={cn}).", parts[1]));
                    } else {
                        sess.enc
                            .push_text(&format!("\u{00B0}c3Unknown NPC template '{}'.", parts[1]));
                    }
                }
            }
            "giveitem" if parts.len() >= 2 => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let (Some(ch), Some(world)) =
                    (sess.char_rec.as_mut(), zones.zone(cur_area))
                {
                    if let Some(tpl) = world.templates.items.get(parts[1]) {
                        let inst = ItemInstance::from_template(tpl);
                        let name = inst.name.clone();
                        if let Some(slot) = World::find_free_bag_slot(ch) {
                            ch.inventory[slot] = Some(inst);
                            sess.enc.push_text(&format!("\u{00B0}c2Received {name}."));
                        } else if ch.citem.is_none() {
                            ch.citem = Some(inst);
                            sess.enc.push_text(&format!("\u{00B0}c2Received {name}."));
                        } else {
                            sess.enc.push_text("\u{00B0}c3Backpack is full.");
                        }
                    } else {
                        sess.enc
                            .push_text(&format!("\u{00B0}c3Unknown item template '{}'.", parts[1]));
                    }
                }
            }
            "rates" => {
                if parts.len() == 1 {
                    push_rates_summary(&mut sess.enc, rates);
                } else if parts[1].eq_ignore_ascii_case("reset") {
                    if !is_admin {
                        sess.enc.push_text(
                            "\u{00B0}c3Admin permission required to change world rates.",
                        );
                    } else {
                        *rates = WorldRates::default();
                        let _ = store.save_rates(rates);
                        if let Some(ch) = sess.char_rec.as_mut() {
                            World::recalc_char_stats(ch, rates, bless);
                        }
                        social.push(SocialEvent::RatesChanged);
                        push_rates_summary(&mut sess.enc, rates);
                    }
                } else if parts[1].eq_ignore_ascii_case("set") && parts.len() >= 4 {
                    if !is_admin {
                        sess.enc.push_text(
                            "\u{00B0}c3Admin permission required to change world rates.",
                        );
                    } else {
                        match rates.set_field(parts[2], parts[3]) {
                            Ok(()) => {
                                let _ = store.save_rates(rates);
                                if let Some(ch) = sess.char_rec.as_mut() {
                                    World::recalc_char_stats(ch, rates, bless);
                                }
                                social.push(SocialEvent::RatesChanged);
                                push_rates_summary(&mut sess.enc, rates);
                            }
                            Err(e) => sess.enc.push_text(&format!("\u{00B0}c3Rate error: {e}")),
                        }
                    }
                } else {
                    sess.enc.push_text("Usage: /rates | /rates set <exp|gold|military|speed|skill_max|auto_vip> <val> | /rates reset");
                }
            }
            "reloadquests" => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else {
                    match QuestCatalog::load_dir(quest_dir) {
                        Ok(cat) => {
                            let n = cat.quests.len();
                            *quests = cat;
                            sess.enc.push_text(&format!(
                                "\u{00B0}c2Reloaded {n} TOML quest(s) from {}.",
                                quest_dir.display()
                            ));
                        }
                        Err(e) => {
                            sess.enc.push_text(&format!("\u{00B0}c3Quest reload failed: {e}"))
                        }
                    }
                }
            }
            "quests" => {
                sess.enc.push_text("\u{00B0}c5Active / Available Quests:");
                for q in &quests.quests {
                    let (st, prog) = sess.quest_progress_of(&q.id);
                    let tag = match st {
                        QuestState::NotStarted => "New".to_string(),
                        QuestState::Active if q.target_kills > 0 => {
                            format!("Active {prog}/{}", q.target_kills)
                        }
                        QuestState::Active if q.turnin_item.is_some() => "Give Item".to_string(),
                        QuestState::Active => "Active".to_string(),
                        QuestState::Completed => "Done".to_string(),
                    };
                    sess.enc.push_text(&format!(
                        "  [{tag}] {} ({}) - {}",
                        q.title, q.npc, q.description
                    ));
                }
            }
            "givexp" if parts.len() >= 2 => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let (Ok(raw), Some(ch)) =
                    (parts[1].parse::<u32>(), sess.char_rec.as_mut())
                {
                    let gain = raw.saturating_mul(rates.exp_multiplier);
                    ch.exp = ch.exp.saturating_add(gain);
                    World::recalc_char_stats(ch, rates, bless);
                    crate::db::save_character_async_or_sync(store, ch);
                    sess.enc
                        .push_text(&format!("\u{00B0}c2+{gain} EXP ({}x)", rates.exp_multiplier));
                }
            }
            "givegold" if parts.len() >= 2 => {
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required.");
                } else if let (Ok(raw), Some(ch)) =
                    (parts[1].parse::<u32>(), sess.char_rec.as_mut())
                {
                    let gain = raw.saturating_mul(rates.gold_multiplier);
                    ch.gold = ch.gold.saturating_add(gain);
                    crate::db::save_character_async_or_sync(store, ch);
                    sess.enc
                        .push_text(&format!("\u{00B0}c2+{gain} Gold ({}x)", rates.gold_multiplier));
                }
            }
            "col1" | "col2" | "col3" => {
                let r = parts.get(1).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0).min(63);
                let g = parts.get(2).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0).min(31);
                let b = parts.get(3).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0).min(31);
                let glossy = if r > 31 { 0x8000u16 } else { 0 };
                let packed = glossy | ((r & 31) << 10) | ((g & 31) << 5) | (b & 31);
                match verb.as_str() {
                    "col1" => sess.c1 = packed,
                    "col2" => sess.c2 = packed,
                    _ => sess.c3 = packed,
                }
                if let Some(ch) = sess.char_rec.as_mut() {
                    ch.c1 = sess.c1;
                    ch.c2 = sess.c2;
                    ch.c3 = sess.c3;
                    crate::db::save_character_async_or_sync(store, ch);
                    let level = ch.level.clamp(1, 255) as u8;
                    let name = ch.name.clone();
                    let clan = if ch.clan_id <= 0 { 0 } else { 1 + ((ch.clan_id - 1) % 250) as u8 };
                    let pk_status = if sess.duel_opponent.is_some() { 0 } else { 6 };
                    sess.enc.push_name(
                        sess.cn, level, &name, sess.c1, sess.c2, sess.c3, clan, pk_status,
                    );
                }
                sess.enc.push_text(&format!(
                    "\u{00B0}c2Updated outfit dye ({verb}: R={r} G={g} B={b}{}).",
                    if glossy != 0 { ", glossy" } else { "" }
                ));
            }
            _ => {
                sess.enc.push_text(&format!("Unknown command '/{verb}'. Try /help."));
            }
        }
        return None;
    }

    // Plain speech -> evaluate declarative TOML quests near each quest's closest visible NPC.
    let (speaker, outcome) = {
        let ch = sess.char_rec.as_ref()?;
        let out = if let Some(w) = zones.zone(ch.area_id) {
            quests.handle_speech_ranked(
                trimmed,
                ch.level,
                &sess.flags,
                rates,
                |npc_name| w.nearby_quest_npc_dist(ch.x, ch.y, npc_name, 10),
                |qid| sess.quest_progress_of(qid),
            )
        } else {
            None
        };
        (ch.name.clone(), out)
    };
    if let Some(o) = outcome {
        match o {
            QuestOutcome::Started { quest_id, npc, text, start_items } => {
                let area_id = sess.area_id();
                let mut got_names = Vec::new();
                sess.set_quest_progress_cached(store, &quest_id, QuestState::Active, 0);
                if let Some(ch) = sess.char_rec.as_mut()
                    && !start_items.is_empty()
                    && let Some(world) = zones.zone(area_id)
                {
                    for key in &start_items {
                        let already_has = ch
                            .inventory
                            .iter()
                            .flatten()
                            .any(|it| it.template_key.eq_ignore_ascii_case(key))
                            || ch
                                .citem
                                .as_ref()
                                .map(|it| it.template_key.eq_ignore_ascii_case(key))
                                .unwrap_or(false);
                        if already_has {
                            continue;
                        }
                        if let Some(tpl) = world.templates.items.get(key) {
                            let inst = ItemInstance::from_template(tpl);
                            let nm = inst.name.clone();
                            if let Some(slot) = World::find_free_bag_slot(ch) {
                                ch.inventory[slot] = Some(inst);
                                got_names.push(nm);
                            } else if ch.citem.is_none() {
                                ch.citem = Some(inst);
                                got_names.push(nm);
                            } else if let Some(dslot) = ch.depot.iter().position(|s| s.is_none()) {
                                ch.depot[dslot] = Some(inst);
                                got_names.push(format!("{nm} (sent to Depot)"));
                            } else {
                                sess.enc.push_text(&format!(
                                            "\u{00B0}c3Warning: backpack & depot full — could not store {nm}."
                                        ));
                            }
                        }
                    }
                    if !got_names.is_empty() {
                        crate::db::save_character_async_or_sync(store, ch);
                    }
                }
                sess.enc.push_text(&format!("\u{00B0}c5{npc} says: \u{00B0}c0\"{text}\""));
                if !got_names.is_empty() {
                    sess.enc.push_text(&format!("\u{00B0}c2Received {}.", got_names.join(", ")));
                }
                send_questlog(sess, store, quests);
            }
            QuestOutcome::Progress { npc, text } => {
                sess.enc.push_text(&format!("\u{00B0}c5{npc} says: \u{00B0}c0\"{text}\""));
            }
            QuestOutcome::Completed {
                quest_id,
                npc,
                text,
                exp_awarded,
                gold_awarded,
                grants_flags,
                reward_items,
            } => {
                let area_id = sess.area_id();
                if let Some(world) = zones.zone(area_id) {
                    complete_quest_rewards(
                        sess,
                        store,
                        quests,
                        rates,
                        world,
                        QuestReward {
                            quest_id,
                            npc,
                            text,
                            exp_awarded,
                            gold_awarded,
                            grants_flags,
                            reward_items,
                        },
                    );
                }
            }
            QuestOutcome::AlreadyDone { npc, text } => {
                sess.enc.push_text(&format!("\u{00B0}c5{npc} says: \u{00B0}c0\"{text}\""));
            }
        }
    } else {
        // Greeting/trade speech next to a merchant opens their shop cleanly (so `E` Smart Interact
        // or typing "hi"/"trade"/"buy" next to Fred/merchants opens their wares).
        let lower_speech = trimmed.to_ascii_lowercase();
        if matches!(lower_speech.as_str(), "hi" | "hello" | "trade" | "buy" | "sell" | "wares") {
            let near_merchant = sess.char_rec.as_ref().and_then(|ch| {
                let w = zones.zone(ch.area_id)?;
                w.npcs
                    .iter()
                    .filter(|n| {
                        n.is_alive()
                            && n.is_merchant
                            && (n.x - ch.x).abs().max((n.y - ch.y).abs())
                                <= crate::packets::MERCHANT_INTERACT_RANGE
                            && w.map
                                .has_los(ch.x, ch.y, n.x, n.y, |bx, by| w.tile_blocks_sight(bx, by))
                    })
                    .min_by_key(|n| (n.x - ch.x).abs() + (n.y - ch.y).abs())
                    .map(|n| (n.cn, n.name.clone()))
            });
            if let Some((mcn, mname)) = near_merchant {
                sess.enc.push_text(&format!(
                    "\u{00B0}c5{mname} says: \u{00B0}c0\"Welcome! Browse my wares or sell your loot.\""
                ));
                sess.intent = PlayerIntent::OpenMerchant(mcn);
                return Some((speaker, trimmed.to_string()));
            }
        }
        // Check Seyan'Du promotion speech near James, Gwendylon, or Carlos.
        let seyan_npc = if lower_speech.contains("seyan") {
            sess.char_rec.as_ref().and_then(|ch| {
                let w = zones.zone(ch.area_id)?;
                ["James", "Gwendylon", "Carlos"]
                    .iter()
                    .find(|&&name| w.find_nearby_quest_npc(ch.x, ch.y, name, 6))
                    .copied()
            })
        } else {
            None
        };
        // Check Arena challenge speech near Arenamaster / Arenamanager.
        let arena_npc = if lower_speech.contains("fight") || lower_speech.contains("challenge") {
            sess.char_rec.as_ref().and_then(|ch| {
                let w = zones.zone(ch.area_id)?;
                ["Arenamaster", "Arenamanager"]
                    .iter()
                    .find(|&&name| w.find_nearby_quest_npc(ch.x, ch.y, name, 8))
                    .copied()
            })
        } else {
            None
        };
        // Check in-world Profession Teacher (`driver == 55`) speech within 6 tiles.
        let nearby_teacher = sess.char_rec.as_ref().and_then(|ch| {
            let w = zones.zone(ch.area_id)?;
            w.npcs
                .iter()
                .filter(|n| {
                    n.is_alive()
                        && n.teacher_prof.is_some()
                        && (n.x - ch.x).abs().max((n.y - ch.y).abs()) <= 6
                })
                .min_by_key(|n| (n.x - ch.x).abs().max((n.y - ch.y).abs()))
                .and_then(|n| Some((n.name.clone(), n.teacher_prof?)))
        });
        let wants_teacher = nearby_teacher.as_ref().map(|(_, pid)| {
            let pname = PROF_TABLE
                .iter()
                .find(|p| p.id == *pid)
                .map(|p| p.name.to_ascii_lowercase())
                .unwrap_or_default();
            lower_speech.contains("train")
                || lower_speech.contains("learn")
                || lower_speech.contains("teach")
                || (!pname.is_empty() && lower_speech.contains(&pname))
        });
        if let Some(mentor) = seyan_npc {
            let bless = sess.bless_bonus();
            if let Some(ch) = sess.char_rec.as_mut() {
                match World::promote_to_seyan(ch, rates, bless) {
                    Ok(msg) => {
                        crate::db::save_character_async_or_sync(store, ch);
                        sess.enc.push_sound(crate::wire::SFX_CHIME, -150, 0);
                        sess.enc.push_text(&format!(
                            "\u{00B0}c5{mentor} says: \u{00B0}c0\"Then rise as a Seyan'Du — master of both steel and sorcery!\""
                        ));
                        sess.enc.push_text(&msg);
                    }
                    Err(e) => {
                        sess.enc.push_text(&format!("\u{00B0}c5{mentor} says: \u{00B0}c0\"{e}\""));
                    }
                }
            }
        } else if let (Some((tname, prof_id)), Some(true)) = (nearby_teacher, wants_teacher) {
            let bless = sess.bless_bonus();
            if let Some(ch) = sess.char_rec.as_mut() {
                match World::learn_or_raise_prof(ch, prof_id, rates, bless) {
                    Ok(msg) => {
                        crate::db::save_character_async_or_sync(store, ch);
                        sess.enc.push_sound(crate::wire::SFX_CHIME, -150, 0);
                        sess.enc.push_text(&format!(
                            "\u{00B0}c5{tname} says: \u{00B0}c0\"Well done! Keep practicing your craft.\""
                        ));
                        sess.enc.push_text(&msg);
                    }
                    Err(e) => {
                        sess.enc.push_text(&format!("\u{00B0}c5{tname} says: \u{00B0}c0\"{e}\""));
                    }
                }
            }
        } else if let Some(host) = arena_npc {
            let area_id = sess.area_id();
            if let (Some(ch), Some(world)) = (sess.char_rec.as_ref(), zones.zone_mut(area_id)) {
                match world.spawn_arena_challenger(ch.level, ch.x, ch.y) {
                    Ok((_, cname, lvl)) => {
                        sess.enc.push_sound(crate::wire::SFX_WARCRY, -200, 0);
                        sess.enc.push_text(&format!(
                            "\u{00B0}c5{host} says: \u{00B0}c0\"Let the match begin! Face {cname} (Lv.{lvl})!\""
                        ));
                    }
                    Err(e) => {
                        sess.enc.push_text(&format!("\u{00B0}c5{host} says: \u{00B0}c0\"{e}\""));
                    }
                }
            }
        } else {
            // No quest matched: let nearby service/lore NPCs respond naturally.
            let lore_reply = sess.char_rec.as_ref().and_then(|ch| {
                let w = zones.zone(ch.area_id)?;
                w.handle_npc_lore_speech(ch, trimmed, military_rank_name(ch.mil_exp))
            });
            if let Some((npc, reply, heal_player)) = lore_reply {
                if heal_player {
                    sess.poison = None;
                    sess.burn = None;
                    sess.frozen_until_tick = 0;
                    let area_id = sess.area_id();
                    if let Some(w) = zones.zone_mut(area_id) {
                        w.clear_char_debuffs(sess.cn);
                    }
                    if let Some(ch) = sess.char_rec.as_mut() {
                        ch.hp = ch.max_hp;
                        ch.mana = ch.max_mana;
                        ch.endurance = ch.max_endurance;
                        sess.enc.push_sound(crate::wire::SFX_CHIME, -150, 0);
                    }
                }
                sess.enc.push_text(&format!("\u{00B0}c5{npc} says: \u{00B0}c0\"{reply}\""));
            }
        }
    }
    Some((speaker, trimmed.to_string()))
}

pub(crate) fn push_clan_card_sync(
    enc: &mut crate::wire::FrameEncoder,
    store: &crate::db::SqliteStore,
    ch: &crate::db::CharacterRecord,
) {
    const BASE_JEWEL_COST: u32 = 2500;
    let clan_prof = ch.prof[astonia_proto::P_CLAN] as u32;
    let disc_pct = (clan_prof * 2).min(40);
    let jewel_cost = BASE_JEWEL_COST * (100 - disc_pct) / 100;
    if ch.clan_id == 0 {
        enc.push_text(&format!("#C0||0|0|{jewel_cost}|"));
    } else if let Ok(Some(info)) = store.get_clan_info(ch.clan_id) {
        let members: Vec<String> = info.members.iter().map(|(n, _)| n.replace('|', " ")).collect();
        enc.push_text(&format!(
            "#C1|{}|{}|{}|{}|{}",
            info.name.replace('|', " "),
            info.vault_gold,
            info.jewels,
            jewel_cost,
            members.join(", ")
        ));
    }
}
