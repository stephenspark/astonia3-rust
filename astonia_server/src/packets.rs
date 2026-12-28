//! Client packet dispatch and per-tick player intent execution.

use std::path::PathBuf;

use crate::commands::handle_command;
use crate::db::{QuestState, SqliteStore};
use crate::items::format_item_look;
use crate::quests::{QuestCatalog, QuestOutcome};
use crate::security::MAX_CMDS_PER_TICK;
use crate::session::*;
use crate::wire::{
    SFX_BUFF, SFX_CHIME, SFX_CLASH1, SFX_CLASH2, SFX_DEATH_MALE, SFX_DOOR_CLOSE, SFX_DOOR_OPEN,
    SFX_FIREBALL, SFX_FREEZE, SFX_HIT, SFX_LIGHTNING, SFX_PARRY, SFX_PICKUP1, SFX_POTION1,
    SFX_SWITCH, SFX_TELEPORT, SFX_WARCRY, sound_vol_pan,
};
use crate::world::{
    PlayerIntent, SPAWN_X, SPAWN_Y, SpellCast, StepActionOutcome, World, WorldUseOutcome,
    open_depot_window, open_merchant_store,
};
use crate::zones::{TELEPORT_NODES, ZoneManager, teleport_unlock_mask};
use astonia_proto::{
    AC_IDLE, AC_WALK, CL_BALL, CL_BLESS, CL_CLIENTINFO, CL_CONTAINER, CL_CONTAINER_FAST, CL_DROP,
    CL_DROP_GOLD, CL_FASTSELL, CL_FIGHTMODE, CL_FIREBALL, CL_FLASH, CL_FREEZE, CL_GETQUESTLOG,
    CL_GIVE, CL_HEAL, CL_JUNK_ITEM, CL_KILL, CL_LOG, CL_LOOK_CHAR, CL_LOOK_CONTAINER, CL_LOOK_INV,
    CL_LOOK_ITEM, CL_LOOK_MAP, CL_MAGICSHIELD, CL_MOVE, CL_NOP, CL_PING, CL_PULSE, CL_RAISE,
    CL_REOPENQUEST, CL_SPEED, CL_STOP, CL_SWAP, CL_TAKE, CL_TAKE_GOLD, CL_TELEPORT, CL_TEXT,
    CL_TICKER, CL_USE, CL_USE_INV, CL_WARCRY, CLIENT_INFO_SIZE, IF_NODROP, IF_NOJUNK, IF_QUEST,
    INVENTORYSIZE, P_ATHLETE, P_TRADER, TICKS, V_SPEED, WorldRates, dir_from_delta, read_cstr,
    ticks_from_legacy,
};

pub(crate) type LocalSpeech = (u16, i32, i32, String, String);

fn combat_cooldown_ticks(ch: &crate::db::CharacterRecord, base_legacy_ticks: u32) -> u32 {
    let speed_stat = ch.eff_values[V_SPEED].max(0) as u32;
    let athlete = ch.prof[P_ATHLETE] as u32;
    let reduction = (speed_stat / 10 + athlete / 6).min(12);
    ticks_from_legacy(base_legacy_ticks).saturating_sub(reduction).max(ticks_from_legacy(8))
}

/// Maximum Chebyshev tile distance to open and trade with a merchant (reaches across
/// shop counters, stalls, and railings without requiring adjacency or a path behind the counter).
pub(crate) const MERCHANT_INTERACT_RANGE: i32 = 6;

/// Maximum Chebyshev tile distance to hand a quest item to an NPC (reaches across desks/counters).
const GIVE_NPC_RANGE: i32 = 3;

#[allow(clippy::too_many_arguments)]
pub(crate) fn consume_client_commands(
    sess: &mut ClientSession,
    store: &SqliteStore,
    zones: &mut ZoneManager,
    rates: &mut WorldRates,
    quests: &mut QuestCatalog,
    quest_dir: &PathBuf,
    tick: u32,
    online_names: &[String],
    broadcasts: &mut Vec<LocalSpeech>,
    social: &mut Vec<SocialEvent>,
) {
    let mut processed = 0usize;
    while processed < MAX_CMDS_PER_TICK {
        if sess.inbuf.is_empty() {
            break;
        }
        let op = sess.inbuf[0];
        let needed = match op {
            CL_NOP | CL_MAGICSHIELD | CL_FLASH | CL_WARCRY | CL_FREEZE | CL_PULSE | CL_STOP
            | CL_DROP_GOLD | CL_JUNK_ITEM | CL_GETQUESTLOG => 1,
            CL_SWAP | CL_CONTAINER | CL_CONTAINER_FAST | CL_LOOK_CONTAINER | CL_USE_INV
            | CL_FASTSELL | CL_LOOK_INV | CL_SPEED | CL_FIGHTMODE | CL_REOPENQUEST => 2,
            CL_KILL | CL_BLESS | CL_HEAL | CL_RAISE | CL_LOOK_CHAR | CL_GIVE | CL_TELEPORT => 3,
            CL_MOVE | CL_TAKE | CL_DROP | CL_USE | CL_LOOK_MAP | CL_LOOK_ITEM | CL_FIREBALL
            | CL_BALL | CL_TAKE_GOLD | CL_TICKER | CL_PING => 5,
            CL_TEXT | CL_LOG => {
                if sess.inbuf.len() < 2 {
                    break;
                }
                2 + sess.inbuf[1] as usize
            }
            CL_CLIENTINFO => 1 + CLIENT_INFO_SIZE,
            _ => {
                sess.inbuf.clear();
                break;
            }
        };
        if sess.inbuf.len() < needed {
            break;
        }
        let pkt: Vec<u8> = sess.inbuf.drain(..needed).collect();
        processed += 1;
        if op != CL_TICKER {
            sess.last_cmd_tick = tick;
        }

        let bless_bonus = sess.bless_bonus();
        let cur_area = sess.area_id();
        let sess_cn = sess.cn;
        match op {
            CL_MOVE => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                if let Some(world) = zones.zone(cur_area)
                    && (0..world.map.width as i32).contains(&x)
                    && (0..world.map.height as i32).contains(&y)
                {
                    sess.teleporter_open = false;
                    if let Some(npc) = world
                        .npc_pos
                        .get(&(x, y))
                        .and_then(|&idx| world.npcs.get(idx))
                        .filter(|n| n.is_alive() && n.is_merchant)
                    {
                        sess.intent = PlayerIntent::OpenMerchant(npc.cn);
                    } else {
                        sess.intent = PlayerIntent::MoveTo(x, y);
                    }
                }
            }
            CL_STOP => {
                sess.intent = PlayerIntent::Idle;
                sess.teleporter_open = false;
                sess.clear_cached_path();
                sess.close_container();
            }
            CL_TAKE => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                if let Some(world) = zones.zone(cur_area)
                    && (0..world.map.width as i32).contains(&x)
                    && (0..world.map.height as i32).contains(&y)
                {
                    sess.intent = PlayerIntent::TakeItem(x, y);
                }
            }
            CL_DROP => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                let blocked_drop = sess
                    .char_rec
                    .as_ref()
                    .and_then(|c| c.citem.as_ref())
                    .map(|it| (it.flags & IF_NODROP) != 0)
                    .unwrap_or(false);
                if blocked_drop {
                    sess.enc.push_text("\u{00B0}c3You cannot drop that item.");
                } else if let Some(world) = zones.zone(cur_area)
                    && (0..world.map.width as i32).contains(&x)
                    && (0..world.map.height as i32).contains(&y)
                {
                    sess.intent = PlayerIntent::DropItem(x, y);
                }
            }
            CL_USE => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                if let Some(world) = zones.zone(cur_area)
                    && (0..world.map.width as i32).contains(&x)
                    && (0..world.map.height as i32).contains(&y)
                {
                    sess.intent = PlayerIntent::UseItem(x, y);
                }
            }
            CL_KILL => {
                let cn = u16::from_le_bytes([pkt[1], pkt[2]]);
                if sess.duel_opponent == Some(cn)
                    && sess.combat_cooldown == 0
                    && tick >= sess.frozen_until_tick
                {
                    if let Some(ch) = sess.char_rec.as_ref() {
                        let raw_dmg = (4
                            + ch.eff_values[astonia_proto::V_WEAPON] as i32 / 2
                            + ch.eff_values[astonia_proto::V_STR] as i32 / 4
                            + ch.eff_values[astonia_proto::V_FIREBALL] as i32 / 3)
                            .max(3);
                        sess.walk_to = None;
                        social.push(SocialEvent::DuelStrike {
                            attacker_cn: sess_cn,
                            target_cn: cn,
                            raw_dmg,
                        });
                    }
                } else {
                    sess.intent = PlayerIntent::AttackNpc(cn);
                }
            }
            CL_GIVE => {
                let cn = u16::from_le_bytes([pkt[1], pkt[2]]);
                let has_citem = sess.char_rec.as_ref().and_then(|c| c.citem.as_ref()).is_some();
                if has_citem && (PLAYER_CN_BASE..COMP_CN_BASE).contains(&cn) && cn != sess_cn {
                    social.push(SocialEvent::GivePlayer { from_cn: sess_cn, target_cn: cn });
                } else if has_citem {
                    sess.intent = PlayerIntent::GiveNpc(cn);
                } else if zones
                    .zone(cur_area)
                    .and_then(|w| w.npc_by_cn(cn))
                    .map(|n| n.is_merchant)
                    .unwrap_or(false)
                {
                    sess.intent = PlayerIntent::OpenMerchant(cn);
                }
            }
            CL_SWAP => {
                let slot = pkt[1] as usize;
                if let Some(ch) = sess.char_rec.as_mut() {
                    if let Err(e) = World::swap_item(ch, slot, rates, bless_bonus) {
                        sess.enc.push_text(&format!("\u{00B0}c3{e}"));
                    } else if matches!(sess.container, OpenContainer::Merchant(_)) {
                        let barter = ch.eff_values[astonia_proto::V_BARTER];
                        let trader = ch.prof[P_TRADER];
                        let sp = ch
                            .inventory
                            .get(slot)
                            .and_then(|o| o.as_ref())
                            .filter(|i| (i.flags & (IF_QUEST | IF_NODROP)) == 0 && i.value > 0)
                            .map(|i| World::shop_sell_price(i, barter, trader))
                            .unwrap_or(0);
                        sess.enc.push_itemprice(slot as u8, sp);
                        let cp = ch
                            .citem
                            .as_ref()
                            .filter(|i| (i.flags & (IF_QUEST | IF_NODROP)) == 0 && i.value > 0)
                            .map(|i| World::shop_sell_price(i, barter, trader))
                            .unwrap_or(0);
                        sess.enc.push_cprice(cp);
                    }
                }
            }
            CL_USE_INV => {
                let slot = pkt[1] as usize;
                let mut pending_potion: Option<(i16, u32)> = None;
                let mut pending_cured = false;
                let mut pending_teleported = false;
                if let (Some(ch), Some(world)) = (sess.char_rec.as_mut(), zones.zone(cur_area)) {
                    let drv = ch.inventory.get(slot).and_then(|o| o.as_ref()).map(|it| it.driver);
                    match World::use_inventory_item(ch, slot, &world.templates) {
                        Ok(out) => {
                            sess.enc.push_text(&out.msg);
                            match drv {
                                Some(1) | Some(14) | Some(32) | Some(64) | Some(88) | Some(128)
                                | Some(133) | Some(193) => {
                                    sess.enc.push_sound(SFX_POTION1 + (tick % 3), -180, 0);
                                }
                                Some(61) | Some(83) | Some(130) | Some(132) => {
                                    sess.enc.push_sound(SFX_BUFF, -150, 0);
                                }
                                Some(136) => {
                                    sess.enc.push_sound(SFX_CHIME, -180, 0);
                                }
                                _ => {}
                            }
                            if drv == Some(128) {
                                sess.underwater_until_tick = tick + 180 * TICKS;
                            }
                            if matches!(drv, Some(12) | Some(132)) {
                                World::recalc_char_stats(ch, rates, bless_bonus);
                            }
                            if out.cured_afflictions {
                                sess.poison = None;
                                sess.burn = None;
                                sess.frozen_until_tick = 0;
                                pending_cured = true;
                            }
                            pending_potion = out.potion_buff;
                            pending_teleported = out.teleported;
                        }
                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                    }
                }
                if pending_cured && let Some(world) = zones.zone_mut(cur_area) {
                    world.clear_char_debuffs(sess_cn);
                }
                if let Some((bonus, dur_secs)) = pending_potion {
                    let until = tick + dur_secs * TICKS;
                    sess.potion_buff = Some((until, bonus));
                    let total_bonus = sess.bless_bonus();
                    if let Some(ch) = sess.char_rec.as_mut() {
                        World::recalc_char_stats(ch, rates, total_bonus);
                    }
                    if let Some(world) = zones.zone_mut(cur_area) {
                        world.spawn_char_effect(
                            astonia_proto::CEF_POTION,
                            &[sess_cn as i32, tick as i32, until as i32, bonus as i32],
                            until,
                        );
                    }
                }
                if pending_teleported {
                    let (ra, rx, ry) = sess
                        .char_rec
                        .as_ref()
                        .map(|c| {
                            (c.rest_area.max(1), c.rest_x.clamp(1, 254), c.rest_y.clamp(1, 254))
                        })
                        .unwrap_or((1, SPAWN_X, SPAWN_Y));
                    transition_player_zone(sess, zones, store, ra, rx, ry, None);
                }
            }
            CL_TAKE_GOLD => {
                let amount = u32::from_le_bytes([pkt[1], pkt[2], pkt[3], pkt[4]]);
                if let Some(ch) = sess.char_rec.as_mut() {
                    if ch.citem.is_some() {
                        sess.enc.push_text("\u{00B0}c3Your hands are already full.");
                    } else if amount == 0 || amount > ch.gold {
                        sess.enc.push_text("\u{00B0}c3You do not have that much gold.");
                    } else {
                        ch.gold -= amount;
                        // Authentic coin-pile sprites matching client `SPR_GOLD_BEG..=SPR_GOLD_END` (100..=109).
                        let sprite = if amount >= 10_000 {
                            109
                        } else if amount >= 1_000 {
                            107
                        } else if amount >= 100 {
                            105
                        } else if amount >= 25 {
                            103
                        } else {
                            101
                        };
                        let label = World::format_currency(amount);
                        ch.citem = Some(crate::items::ItemInstance {
                            template_key: "money".into(),
                            name: label.clone(),
                            description: format!("A pouch containing {label}."),
                            value: amount,
                            sprite,
                            flags: astonia_proto::IF_TAKE
                                | astonia_proto::IF_MONEY
                                | astonia_proto::IF_NOJUNK
                                | astonia_proto::IF_NODEPOT,
                            ..crate::items::ItemInstance::default()
                        });
                        sess.enc.push_cprice(amount);
                        sess.enc.push_sound(SFX_PICKUP1 + (tick % 3), -300, 0);
                    }
                }
            }
            CL_DROP_GOLD => {
                if let Some(ch) = sess.char_rec.as_mut()
                    && let Some(it) = ch.citem.take()
                {
                    if (it.flags & astonia_proto::IF_MONEY) != 0 {
                        ch.gold = ch.gold.saturating_add(it.value);
                        sess.enc.push_sound(SFX_PICKUP1 + (tick % 3), -300, 0);
                    } else {
                        ch.citem = Some(it);
                    }
                }
            }
            CL_JUNK_ITEM => {
                if let Some(ch) = sess.char_rec.as_mut()
                    && let Some(it) = ch.citem.clone()
                {
                    if (it.flags & (IF_QUEST | IF_NOJUNK | astonia_proto::IF_MONEY)) != 0 {
                        sess.enc.push_text("\u{00B0}c3Cannot junk that item.");
                    } else {
                        ch.citem = None;
                        sess.enc.push_text(&format!("Destroyed {}.", it.name));
                    }
                }
            }
            CL_RAISE => {
                let vn = u16::from_le_bytes([pkt[1], pkt[2]]) as usize;
                if let Some(ch) = sess.char_rec.as_mut() {
                    match World::raise_skill(ch, vn, rates, bless_bonus) {
                        Ok(msg) => sess.enc.push_text(&msg),
                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                    }
                }
            }
            CL_SPEED => {
                let mode = pkt[1].min(2);
                if let Some(ch) = sess.char_rec.as_mut() {
                    ch.speed_mode = mode;
                    sess.enc.push_modes(ch.speed_mode, ch.fight_mode);
                }
            }
            CL_FIGHTMODE => {
                let mode = pkt[1].min(2);
                if let Some(ch) = sess.char_rec.as_mut() {
                    ch.fight_mode = mode;
                    sess.enc.push_modes(ch.speed_mode, ch.fight_mode);
                }
            }
            CL_TELEPORT => {
                let nr = pkt[1] as usize;
                let is_admin = sess.char_rec.as_ref().map(|c| c.is_admin).unwrap_or(false);
                let mask = teleport_unlock_mask();
                let unlocked = nr < mask.len() * 8 && (mask[nr / 8] & (1u8 << (nr & 7))) != 0;
                if !is_admin && !sess.teleporter_open {
                    sess.enc.push_text("\u{00B0}c3You must be at an active teleporter to travel.");
                } else if unlocked
                    && let Some(node) = TELEPORT_NODES.get(nr)
                    && node.area > 0
                {
                    sess.teleporter_open = false;
                    transition_player_zone(
                        sess,
                        zones,
                        store,
                        node.area,
                        node.x,
                        node.y,
                        Some(&format!("\u{00B0}c5Arrived in {}.", node.name)),
                    );
                }
            }
            CL_CONTAINER | CL_CONTAINER_FAST => {
                let slot = pkt[1] as usize;
                match sess.container {
                    OpenContainer::Depot => {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            if op == CL_CONTAINER_FAST {
                                match World::depot_fast_move(ch, slot) {
                                    Ok(m) => sess.enc.push_text(&m),
                                    Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                                }
                            } else if let Err(e) = World::depot_swap(ch, slot) {
                                sess.enc.push_text(&format!("\u{00B0}c3{e}"));
                            }
                            open_depot_window(&mut sess.enc, ch);
                            crate::db::save_character_async_or_sync(store, ch);
                        }
                    }
                    OpenContainer::Merchant(mcn) => {
                        let mut out_of_range = false;
                        if let (Some(ch), Some(world)) =
                            (sess.char_rec.as_mut(), zones.zone(cur_area))
                        {
                            let near_npc = world.npc_by_cn(mcn).filter(|npc| {
                                npc.is_alive()
                                    && npc.is_merchant
                                    && (npc.x - ch.x).abs().max((npc.y - ch.y).abs())
                                        <= MERCHANT_INTERACT_RANGE
                            });
                            if let Some(npc) = near_npc {
                                // Clicking any merchant slot while holding a cursor item sells it.
                                if op == CL_CONTAINER && ch.citem.is_some() {
                                    let held = ch.citem.as_ref().unwrap();
                                    if (held.flags
                                        & (IF_QUEST | IF_NODROP | astonia_proto::IF_MONEY))
                                        != 0
                                    {
                                        sess.enc.push_text("\u{00B0}c3You cannot sell that item.");
                                    } else if held.value == 0 {
                                        sess.enc
                                            .push_text("\u{00B0}c3That item has no resale value.");
                                    } else {
                                        let item = ch.citem.take().unwrap();
                                        let price = World::shop_sell_price(
                                            &item,
                                            ch.eff_values[astonia_proto::V_BARTER],
                                            ch.prof[P_TRADER],
                                        );
                                        let sold_name = item.name.clone();
                                        ch.gold = ch.gold.saturating_add(price);
                                        sess.record_buyback(item, price);
                                        sess.enc.push_cprice(0);
                                        sess.enc.push_text(&format!(
                                            "\u{00B0}c2Sold {sold_name} for {}. (Use /buyback to undo.)",
                                            World::format_currency(price)
                                        ));
                                    }
                                } else if let Some(ware) = npc.wares.get(slot).cloned() {
                                    let price = World::shop_buy_price(
                                        &ware,
                                        ch.eff_values[astonia_proto::V_BARTER],
                                        ch.prof[P_TRADER],
                                    );
                                    if ch.gold < price {
                                        sess.enc.push_text(&format!(
                                            "\u{00B0}c3You need {} to buy {}.",
                                            World::format_currency(price),
                                            ware.name
                                        ));
                                    } else if op == CL_CONTAINER_FAST {
                                        if let Some(bag_slot) = World::find_free_bag_slot(ch) {
                                            ch.gold -= price;
                                            let name = ware.name.clone();
                                            let sp = World::shop_sell_price(
                                                &ware,
                                                ch.eff_values[astonia_proto::V_BARTER],
                                                ch.prof[P_TRADER],
                                            );
                                            ch.inventory[bag_slot] = Some(ware);
                                            sess.enc.push_itemprice(bag_slot as u8, sp);
                                            sess.enc.push_text(&format!(
                                                "\u{00B0}c2Bought {name} for {}.",
                                                World::format_currency(price)
                                            ));
                                        } else {
                                            sess.enc.push_text("\u{00B0}c3Your backpack is full.");
                                        }
                                    } else if ch.citem.is_none() {
                                        ch.gold -= price;
                                        let name = ware.name.clone();
                                        let cp = World::shop_sell_price(
                                            &ware,
                                            ch.eff_values[astonia_proto::V_BARTER],
                                            ch.prof[P_TRADER],
                                        );
                                        ch.citem = Some(ware);
                                        sess.enc.push_cprice(cp);
                                        sess.enc.push_text(&format!(
                                            "\u{00B0}c2Bought {name} for {}.",
                                            World::format_currency(price)
                                        ));
                                    } else {
                                        sess.enc.push_text(
                                            "\u{00B0}c3Empty your cursor before buying.",
                                        );
                                    }
                                }
                            } else {
                                out_of_range = true;
                            }
                        }
                        if out_of_range {
                            sess.close_container();
                            sess.enc.push_text("\u{00B0}c3You are too far from that merchant.");
                        }
                    }
                    OpenContainer::None => {}
                }
            }
            CL_FASTSELL => {
                let slot = pkt[1] as usize;
                match sess.container {
                    OpenContainer::Depot => {
                        if let Some(ch) = sess.char_rec.as_mut() {
                            match World::depot_fast_deposit(ch, slot) {
                                Ok(m) => {
                                    sess.enc.push_text(&m);
                                    open_depot_window(&mut sess.enc, ch);
                                    crate::db::save_character_async_or_sync(store, ch);
                                }
                                Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                            }
                        }
                    }
                    OpenContainer::Merchant(mcn) => {
                        if !(12..INVENTORYSIZE).contains(&slot) {
                            sess.enc.push_text("\u{00B0}c3Unequip an item before selling it.");
                        } else {
                            let mut out_of_range = false;
                            if let (Some(ch), Some(world)) =
                                (sess.char_rec.as_mut(), zones.zone(cur_area))
                            {
                                let near_merchant = world
                                    .npc_by_cn(mcn)
                                    .map(|npc| {
                                        npc.is_alive()
                                            && npc.is_merchant
                                            && (npc.x - ch.x).abs().max((npc.y - ch.y).abs())
                                                <= MERCHANT_INTERACT_RANGE
                                    })
                                    .unwrap_or(false);
                                if !near_merchant {
                                    out_of_range = true;
                                } else if let Some(item) =
                                    ch.inventory.get(slot).and_then(|o| o.clone())
                                {
                                    if (item.flags
                                        & (IF_QUEST | IF_NODROP | astonia_proto::IF_MONEY))
                                        != 0
                                    {
                                        sess.enc.push_text("\u{00B0}c3You cannot sell that item.");
                                    } else if item.value == 0 {
                                        sess.enc
                                            .push_text("\u{00B0}c3That item has no resale value.");
                                    } else {
                                        let price = World::shop_sell_price(
                                            &item,
                                            ch.eff_values[astonia_proto::V_BARTER],
                                            ch.prof[P_TRADER],
                                        );
                                        let sold_name = item.name.clone();
                                        ch.inventory[slot] = None;
                                        ch.gold = ch.gold.saturating_add(price);
                                        sess.record_buyback(item, price);
                                        sess.enc.push_itemprice(slot as u8, 0);
                                        sess.enc.push_text(&format!(
                                            "\u{00B0}c2Sold {sold_name} for {}. (Use /buyback to undo.)",
                                            World::format_currency(price)
                                        ));
                                    }
                                }
                            }
                            if out_of_range {
                                sess.close_container();
                                sess.enc.push_text("\u{00B0}c3You are too far from that merchant.");
                            }
                        }
                    }
                    OpenContainer::None => {}
                }
            }
            CL_HEAL | CL_BLESS | CL_MAGICSHIELD | CL_FIREBALL | CL_BALL | CL_FLASH | CL_FREEZE
            | CL_WARCRY | CL_PULSE => {
                if tick < sess.frozen_until_tick || sess.combat_cooldown > 0 {
                    continue;
                }
                // Ally targeting for Heal & Bless (Companion or another online player).
                if matches!(op, CL_HEAL | CL_BLESS) {
                    let target_cn = u16::from_le_bytes([pkt[1], pkt[2]]);
                    if target_cn != 0 && target_cn != sess_cn {
                        let in_nomagic =
                            sess.char_rec.as_ref().zip(zones.zone(cur_area)).is_some_and(
                                |(c, w)| {
                                    (w.map.get(c.x, c.y).flags & astonia_proto::MF_NOMAGIC) != 0
                                },
                            );
                        if in_nomagic {
                            sess.enc.push_text("\u{00B0}c3Magic is suppressed in this area.");
                            continue;
                        }
                        let is_comp = sess
                            .companion
                            .as_ref()
                            .map(|c| c.cn == target_cn && c.hp > 0)
                            .unwrap_or(false);
                        if is_comp {
                            if let (Some(ch), Some(comp), Some(world)) = (
                                sess.char_rec.as_mut(),
                                sess.companion.as_mut(),
                                zones.zone_mut(cur_area),
                            ) {
                                let mut cast_anim = AC_IDLE;
                                if op == CL_HEAL {
                                    if ch.eff_values[astonia_proto::V_HEAL] <= 0 {
                                        sess.enc.push_text("You do not know the Heal spell.");
                                    } else if ch.mana < 2 {
                                        sess.enc.push_text("Not enough mana.");
                                    } else {
                                        let missing = (comp.max_hp - comp.hp).max(0);
                                        if missing == 0 {
                                            sess.enc.push_text(
                                                "Your companion is already at full health.",
                                            );
                                        } else {
                                            let heal =
                                                (ch.eff_values[astonia_proto::V_HEAL] as i32 * 2)
                                                    .max(2)
                                                    .min(missing);
                                            ch.mana -= 2;
                                            comp.hp = (comp.hp + heal).min(comp.max_hp);
                                            world.spawn_char_effect(
                                                astonia_proto::CEF_HEAL,
                                                &[comp.cn as i32, tick as i32],
                                                tick + ticks_from_legacy(12),
                                            );
                                            sess.enc.push_sound(SFX_CHIME, -150, 0);
                                            sess.enc.push_text(&format!(
                                                "\u{00B0}c2You heal {} for +{heal} HP (-2 mana).",
                                                comp.display_name()
                                            ));
                                            cast_anim = astonia_proto::AC_HEAL_SELF;
                                        }
                                    }
                                } else if ch.eff_values[astonia_proto::V_BLESS] <= 0 {
                                    sess.enc.push_text("You do not know the Bless spell.");
                                } else if ch.mana < 2 {
                                    sess.enc.push_text("Not enough mana.");
                                } else {
                                    ch.mana -= 2;
                                    let bonus = (ch.eff_values[astonia_proto::V_BLESS] / 4).max(2);
                                    let dur_secs = (120
                                        + ch.eff_values[astonia_proto::V_DURATION].max(0) as u32
                                            * 3)
                                    .min(300);
                                    let until = tick + dur_secs * TICKS;
                                    comp.hp = (comp.hp + bonus as i32 * 2).min(comp.max_hp);
                                    world.spawn_char_effect(
                                        astonia_proto::CEF_BLESS,
                                        &[comp.cn as i32, tick as i32, until as i32, bonus as i32],
                                        until,
                                    );
                                    sess.enc.push_sound(SFX_BUFF, -150, 0);
                                    sess.enc.push_text(&format!(
                                        "\u{00B0}c2You bless {} (+{bonus} power for {dur_secs}s).",
                                        comp.display_name()
                                    ));
                                    cast_anim = astonia_proto::AC_BLESS_SELF;
                                }
                                if cast_anim != AC_IDLE {
                                    let d = ticks_from_legacy(10);
                                    sess.action = cast_anim;
                                    sess.duration = d as u8;
                                    sess.step = 0;
                                    sess.walk_to = None;
                                    sess.combat_cooldown = combat_cooldown_ticks(ch, 16);
                                }
                                continue;
                            }
                        } else if (PLAYER_CN_BASE..COMP_CN_BASE).contains(&target_cn)
                            && let Some(ch) = sess.char_rec.as_ref()
                        {
                            if op == CL_HEAL {
                                if ch.eff_values[astonia_proto::V_HEAL] <= 0 {
                                    sess.enc.push_text("You do not know the Heal spell.");
                                } else if ch.mana < 2 {
                                    sess.enc.push_text("Not enough mana.");
                                } else {
                                    let power =
                                        (ch.eff_values[astonia_proto::V_HEAL] as i32 * 2).max(2);
                                    // Defer mana deduction, cooldown & SFX to SocialEvent delivery
                                    // so invalid/out-of-range/full-HP targets never burn mana.
                                    social.push(SocialEvent::HealPlayer {
                                        caster_cn: sess_cn,
                                        target_cn,
                                        heal_power: power,
                                    });
                                }
                            } else if ch.eff_values[astonia_proto::V_BLESS] <= 0 {
                                sess.enc.push_text("You do not know the Bless spell.");
                            } else if ch.mana < 2 {
                                sess.enc.push_text("Not enough mana.");
                            } else {
                                let bonus = (ch.eff_values[astonia_proto::V_BLESS] / 4).max(2);
                                let dur_secs = (120
                                    + ch.eff_values[astonia_proto::V_DURATION].max(0) as u32 * 3)
                                    .min(300);
                                social.push(SocialEvent::BlessPlayer {
                                    caster_cn: sess_cn,
                                    target_cn,
                                    bonus,
                                    dur_secs,
                                });
                            }
                            continue;
                        }
                    }
                }
                let spell = match op {
                    CL_HEAL => SpellCast::Heal,
                    CL_BLESS => SpellCast::Bless,
                    CL_MAGICSHIELD => SpellCast::MagicShield,
                    CL_FIREBALL => {
                        let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                        let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                        let target_cn = (x == 0 && y > 0).then_some(y as u16);
                        let (px, py) = sess.char_rec.as_ref().map(|c| (c.x, c.y)).unwrap_or((0, 0));
                        if target_cn == Some(sess_cn) || (x == px && y == py) {
                            SpellCast::FireRing
                        } else {
                            SpellCast::Fireball { x, y, target_cn }
                        }
                    }
                    CL_BALL => {
                        let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                        let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                        let target_cn = (x == 0 && y > 0).then_some(y as u16);
                        SpellCast::Ball { x, y, target_cn }
                    }
                    CL_FLASH => SpellCast::Flash,
                    CL_FREEZE => SpellCast::Freeze,
                    CL_WARCRY => SpellCast::Warcry,
                    _ => SpellCast::Pulse,
                };
                let spell_kills = if let (Some(ch), Some(world)) =
                    (sess.char_rec.as_mut(), zones.zone_mut(cur_area))
                {
                    let strikes_before = world
                        .effects
                        .iter()
                        .filter(|e| e.words[1] == astonia_proto::CEF_STRIKE)
                        .count();
                    let prev_speed = ch.speed_mode;
                    let (msgs, anim, ks) =
                        world.cast_spell(ch, sess_cn, spell, rates, tick, &mut sess.bless);
                    if ch.speed_mode != prev_speed {
                        sess.enc.push_modes(ch.speed_mode, ch.fight_mode);
                    }
                    let strike_hit = !ks.is_empty()
                        || world
                            .effects
                            .iter()
                            .filter(|e| e.words[1] == astonia_proto::CEF_STRIKE)
                            .count()
                            > strikes_before;
                    if op == CL_BLESS && anim != AC_IDLE {
                        let combined = sess
                            .bless
                            .map(|(_, b)| b)
                            .unwrap_or(0)
                            .saturating_add(sess.potion_buff.map(|(_, b)| b).unwrap_or(0))
                            .saturating_add(sess.clan_bonus)
                            .saturating_add(World::passive_prof_attr_bonus(
                                ch,
                                World::is_daytime(crate::session::unix_now_u32()),
                            ));
                        World::recalc_char_stats(ch, rates, combined);
                        if let Some(comp) = sess.companion.as_mut()
                            && comp.area_id == ch.area_id
                            && comp.hp > 0
                        {
                            let bonus_hp = (comp.max_hp / 5).max(8);
                            comp.hp = (comp.hp + bonus_hp).min(comp.max_hp);
                            sess.enc.push_text(&format!(
                                "\u{00B0}c2Your Bless also invigorates {}!",
                                comp.display_name()
                            ));
                        }
                    } else if op == CL_HEAL
                        && anim != AC_IDLE
                        && let Some(comp) = sess.companion.as_mut()
                        && comp.area_id == ch.area_id
                        && comp.hp > 0
                        && comp.hp < comp.max_hp
                    {
                        let cheal = (ch.eff_values[astonia_proto::V_HEAL] as i32 * 2).max(10);
                        let before = comp.hp;
                        comp.hp = (comp.hp + cheal).min(comp.max_hp);
                        let gained = comp.hp - before;
                        if gained > 0 {
                            sess.enc.push_text(&format!(
                                "\u{00B0}c2Your Heal also mends {} (+{gained} HP)!",
                                comp.display_name()
                            ));
                        }
                    }
                    for m in msgs {
                        sess.enc.push_text(&m);
                    }
                    if anim != AC_IDLE {
                        let sid = match op {
                            CL_HEAL => Some(SFX_CHIME),
                            CL_BLESS | CL_MAGICSHIELD | CL_PULSE => Some(SFX_BUFF),
                            CL_FIREBALL => Some(SFX_FIREBALL),
                            // Flash & Ball only emit the lightning damage zap when they strike a target.
                            CL_BALL | CL_FLASH => strike_hit.then_some(SFX_LIGHTNING),
                            CL_FREEZE => Some(SFX_FREEZE),
                            CL_WARCRY => Some(SFX_WARCRY),
                            _ => Some(SFX_BUFF),
                        };
                        if let Some(s) = sid {
                            sess.enc.push_sound(s, -150, 0);
                        }
                        let d = ticks_from_legacy(10);
                        sess.action = anim;
                        sess.duration = d as u8;
                        sess.step = 0;
                        sess.walk_to = None;
                        sess.combat_cooldown = combat_cooldown_ticks(ch, 14);
                    }
                    ks
                } else {
                    Vec::new()
                };
                record_npc_kills(sess, store, quests, rates, &spell_kills);
                emit_party_kill_share(sess, &spell_kills, rates, social);
                if sess.auto_loot != astonia_proto::AUTO_LOOT_OFF
                    && !spell_kills.is_empty()
                    && let (Some(ch), Some(world)) =
                        (sess.char_rec.as_mut(), zones.zone_mut(cur_area))
                {
                    let mode = sess.auto_loot;
                    for m in world.auto_loot_nearby_with_filter(ch, 8, mode) {
                        sess.enc.push_text(&m);
                    }
                }
            }
            CL_LOOK_INV => {
                let slot = pkt[1] as usize;
                if let Some(ch) = sess.char_rec.as_ref()
                    && let Some(item) = ch.inventory.get(slot).and_then(|o| o.as_ref())
                {
                    for line in format_item_look(item, &ch.base_values, ch.is_admin) {
                        sess.enc.push_text(&line);
                    }
                }
            }
            CL_LOOK_CONTAINER => {
                let slot = pkt[1] as usize;
                match sess.container {
                    OpenContainer::Depot => {
                        if let Some(ch) = sess.char_rec.as_ref()
                            && let Some(item) = ch.depot.get(slot).and_then(|o| o.as_ref())
                        {
                            for line in format_item_look(item, &ch.base_values, ch.is_admin) {
                                sess.enc.push_text(&line);
                            }
                        }
                    }
                    OpenContainer::Merchant(mcn) => {
                        if let (Some(ch), Some(world)) =
                            (sess.char_rec.as_ref(), zones.zone(cur_area))
                            && let Some(ware) = world.npc_by_cn(mcn).and_then(|n| n.wares.get(slot))
                        {
                            for line in format_item_look(ware, &ch.base_values, ch.is_admin) {
                                sess.enc.push_text(&line);
                            }
                        }
                    }
                    OpenContainer::None => {}
                }
            }
            CL_LOOK_ITEM => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                if let (Some(ch), Some(world)) = (sess.char_rec.as_ref(), zones.zone(cur_area))
                    && let Some(wi) = world.items.get(&(x, y))
                {
                    for line in format_item_look(&wi.item, &ch.base_values, ch.is_admin) {
                        sess.enc.push_text(&line);
                    }
                }
            }
            CL_LOOK_CHAR => {
                let cn = u16::from_le_bytes([pkt[1], pkt[2]]);
                if (PLAYER_CN_BASE..COMP_CN_BASE).contains(&cn) {
                    social.push(SocialEvent::InspectPlayer { viewer_cn: sess_cn, target_cn: cn });
                } else if let Some(npc) =
                    zones.zone(cur_area).and_then(|w| w.npc_by_cn(cn)).cloned()
                {
                    handle_look_npc(sess, &npc, quests);
                }
            }
            CL_LOOK_MAP => {
                let x = u16::from_le_bytes([pkt[1], pkt[2]]) as i32;
                let y = u16::from_le_bytes([pkt[3], pkt[4]]) as i32;
                // Allow plain right-click on an NPC tile to look at the NPC / open a merchant shop,
                // matching merchants' own "Right-click me to browse my wares" prompt.
                let npc_at_tile = zones.zone(cur_area).and_then(|w| {
                    w.npc_pos.get(&(x, y)).and_then(|&idx| w.npcs.get(idx)).filter(|n| n.is_alive())
                });
                if let Some(npc) = npc_at_tile.cloned() {
                    handle_look_npc(sess, &npc, quests);
                } else if let Some(wi) = zones.zone(cur_area).and_then(|w| w.items.get(&(x, y))) {
                    sess.enc.push_text(&format!("{}: {}", wi.item.name, wi.item.description));
                }
            }
            CL_TEXT => {
                let text = read_cstr(&pkt[2..]);
                if let Some((speaker, msg)) = handle_command(
                    sess,
                    &text,
                    store,
                    zones,
                    rates,
                    quests,
                    quest_dir,
                    online_names,
                    social,
                ) {
                    let (area, sx, sy) = sess
                        .char_rec
                        .as_ref()
                        .map(|c| (c.area_id, c.x, c.y))
                        .unwrap_or((cur_area, 0, 0));
                    broadcasts.push((area, sx, sy, speaker, msg));
                }
            }
            CL_PING => {
                let ts = u32::from_le_bytes([pkt[1], pkt[2], pkt[3], pkt[4]]);
                sess.enc.push_ping(ts);
            }
            CL_GETQUESTLOG => {
                send_questlog(sess, store, quests);
            }
            CL_REOPENQUEST => {
                let is_admin = sess.char_rec.as_ref().map(|c| c.is_admin).unwrap_or(false);
                if !is_admin {
                    sess.enc.push_text("\u{00B0}c3Admin permission required to reopen quests.");
                } else {
                    let slot = pkt[1] as usize;
                    if let Some(qid) = quests.quest_id_by_slot(slot).map(str::to_string) {
                        sess.set_quest_progress_cached(store, &qid, QuestState::NotStarted, 0);
                        sess.enc.push_text("\u{00B0}c5Quest reopened.");
                    }
                    send_questlog(sess, store, quests);
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn step_player_intent(
    sess: &mut ClientSession,
    zones: &mut ZoneManager,
    store: &SqliteStore,
    quests: &QuestCatalog,
    rates: &WorldRates,
    tick: u32,
    social: &mut Vec<SocialEvent>,
) {
    if let Some((until, _)) = sess.bless
        && tick >= until
    {
        sess.bless = None;
        let rem_bonus = sess.bless_bonus();
        if let Some(ch) = sess.char_rec.as_mut() {
            World::recalc_char_stats(ch, rates, rem_bonus);
            sess.enc.push_text("Your Bless has worn off.");
        }
    }
    if let Some((until, _)) = sess.potion_buff
        && tick >= until
    {
        sess.potion_buff = None;
        let rem_bonus = sess.bless_bonus();
        if let Some(ch) = sess.char_rec.as_mut() {
            World::recalc_char_stats(ch, rates, rem_bonus);
            sess.enc.push_text("Your elixir effect has worn off.");
        }
    }
    if tick < sess.frozen_until_tick {
        return;
    }

    let cur_area = sess.area_id();
    if let (OpenContainer::Merchant(mcn), Some(ch)) = (sess.container, sess.char_rec.as_ref()) {
        let too_far = zones
            .zone(cur_area)
            .and_then(|w| w.npc_by_cn(mcn))
            .map(|n| (n.x - ch.x).abs().max((n.y - ch.y).abs()) > MERCHANT_INTERACT_RANGE)
            .unwrap_or(true);
        if too_far {
            sess.close_container();
        }
    }

    if sess.combat_cooldown > 0 {
        sess.combat_cooldown -= 1;
    }

    let mut pending_tp: Option<(u16, i32, i32, String)> = None;
    let mut pending_kills: Vec<(String, String)> = Vec::new();
    let mut pending_turnin: Option<QuestOutcome> = None;
    let mut pending_shrine_refresh = false;

    // Advance active animation/walk step first (true Astonia `act_walk` step-then-move).
    if sess.action != AC_IDLE {
        sess.step = sess.step.saturating_add(1);
        if sess.step < sess.duration {
            return;
        }
        if let Some((nx, ny)) = sess.walk_to.take() {
            let mut died_on_step: Option<u32> = None;
            if let (Some(ch), Some(world)) = (sess.char_rec.as_mut(), zones.zone_mut(cur_area)) {
                // Re-verify walk destination before committing so a closing door or an NPC
                // stepping onto `(nx, ny)` mid-animation never overlaps and hides the player.
                let dest_blocked = world.map.is_blocked(nx, ny)
                    || world
                        .items
                        .get(&(nx, ny))
                        .map(|wi| {
                            (wi.item.flags & astonia_proto::IF_MOVEBLOCK) != 0 && !wi.is_door_open
                        })
                        .unwrap_or(false)
                    || world
                        .npc_pos
                        .get(&(nx, ny))
                        .map(|&idx| world.npcs[idx].is_alive())
                        .unwrap_or(false);
                if dest_blocked {
                    sess.clear_cached_path();
                } else {
                    ch.x = nx;
                    ch.y = ny;
                    if (world.map.get(ch.x, ch.y).flags & astonia_proto::MF_RESTAREA) != 0 {
                        let moved_far = ch.rest_area != ch.area_id
                            || (ch.rest_x - ch.x).abs().max((ch.rest_y - ch.y).abs()) > 6;
                        if moved_far {
                            ch.rest_area = ch.area_id;
                            ch.rest_x = ch.x;
                            ch.rest_y = ch.y;
                            crate::db::save_character_async_or_sync(store, ch);
                            sess.enc
                                .push_text("\u{00B0}c5Checkpoint bound to this blue rest square.");
                        }
                    }
                    if let Some(step_out) = world.trigger_step_action(ch.x, ch.y, tick) {
                        match step_out {
                            StepActionOutcome::Message(msg) => {
                                sess.enc.push_text(&format!("\u{00B0}c5{msg}"));
                            }
                            StepActionOutcome::Teleport { area, x, y } => {
                                let target_area = if area == 0 { ch.area_id } else { area };
                                pending_tp = Some((
                                    target_area,
                                    x,
                                    y,
                                    "\u{00B0}c5You step through the passage.".into(),
                                ));
                            }
                            StepActionOutcome::Damage { dmg, msg } => {
                                let dealt = World::apply_npc_attack(ch, dmg);
                                sess.enc.push_text(&format!("\u{00B0}c3{msg} (-{dealt} HP)"));
                                sess.enc.push_sound(SFX_HIT, -180, 0);
                                if ch.hp <= 0 {
                                    died_on_step = Some(if ch.is_female {
                                        crate::wire::SFX_DEATH_FEMALE
                                    } else {
                                        SFX_DEATH_MALE
                                    });
                                }
                            }
                        }
                    }
                }
            }
            if let Some(death_sid) = died_on_step {
                crate::session::respawn_player_at_rest(sess, zones, store, death_sid);
                return;
            }
        }
        sess.action = AC_IDLE;
        sess.duration = 1;
        sess.step = 0;
    }

    let intent = sess.intent;

    if pending_tp.is_none() {
        let Some(ch) = sess.char_rec.as_mut() else { return };
        let Some(world) = zones.zone_mut(cur_area) else { return };

        let (goal, stop_dist): ((i32, i32), i32) = match intent {
            PlayerIntent::Idle => {
                if tick.wrapping_sub(sess.last_cmd_tick) >= 4 * TICKS
                    && tick.wrapping_sub(sess.last_regen_tick) >= TICKS
                {
                    let is_day = World::is_daytime(crate::session::unix_now_u32());
                    world.passive_regen_at_time(ch, is_day);
                    sess.last_regen_tick = tick;
                }
                return;
            }
            PlayerIntent::MoveTo(x, y) => ((x, y), 0),
            PlayerIntent::TakeItem(x, y)
            | PlayerIntent::UseItem(x, y)
            | PlayerIntent::DropItem(x, y) => ((x, y), 1),
            PlayerIntent::AttackNpc(cn) => {
                let Some(npc) = world.npc_by_cn(cn).filter(|n| n.is_alive()) else {
                    sess.intent = PlayerIntent::Idle;
                    return;
                };
                ((npc.x, npc.y), 1)
            }
            PlayerIntent::OpenMerchant(cn) => {
                let Some(npc) = world.npc_by_cn(cn).filter(|n| n.is_alive()) else {
                    sess.intent = PlayerIntent::Idle;
                    return;
                };
                ((npc.x, npc.y), MERCHANT_INTERACT_RANGE)
            }
            PlayerIntent::GiveNpc(cn) => {
                let Some(npc) = world.npc_by_cn(cn).filter(|n| n.is_alive()) else {
                    sess.intent = PlayerIntent::Idle;
                    return;
                };
                ((npc.x, npc.y), GIVE_NPC_RANGE)
            }
        };

        let dist = (goal.0 - ch.x).abs().max((goal.1 - ch.y).abs());
        if dist <= stop_dist {
            match intent {
                PlayerIntent::MoveTo(_, _) => {
                    sess.intent = PlayerIntent::Idle;
                }
                PlayerIntent::TakeItem(x, y) => {
                    match world.player_take_item(ch, x, y) {
                        Ok(m) => {
                            sess.enc.push_text(&m);
                            if let Some((v, p)) = sound_vol_pan(ch.x, ch.y, x, y) {
                                sess.enc.push_sound(
                                    SFX_PICKUP1 + (tick % 3),
                                    (v - 350).max(-3200),
                                    p,
                                );
                            }
                        }
                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                    }
                    sess.intent = PlayerIntent::Idle;
                }
                PlayerIntent::DropItem(x, y) => {
                    match world.player_drop_item(ch, x, y, tick) {
                        Ok(m) => sess.enc.push_text(&m),
                        Err(e) => sess.enc.push_text(&format!("\u{00B0}c3{e}")),
                    }
                    sess.intent = PlayerIntent::Idle;
                }
                PlayerIntent::UseItem(x, y) => {
                    let prev_item_meta = world.items.get(&(x, y)).map(|wi| {
                        (
                            wi.item.driver,
                            (wi.item.flags & astonia_proto::IF_DOOR) != 0,
                            wi.is_door_open,
                        )
                    });
                    match world.use_world_item(ch, x, y, rates, tick) {
                        WorldUseOutcome::None => {
                            if let Some((drv, is_door, was_open)) = prev_item_meta
                                && (matches!(drv, 2 | 9 | 31 | 41 | 62 | 81 | 144 | 190) || is_door)
                            {
                                let now_open = world
                                    .items
                                    .get(&(x, y))
                                    .map(|wi| wi.is_door_open)
                                    .unwrap_or(was_open);
                                if now_open != was_open {
                                    let sid = if now_open { SFX_DOOR_OPEN } else { SFX_DOOR_CLOSE };
                                    if let Some((v, p)) = sound_vol_pan(ch.x, ch.y, x, y) {
                                        sess.enc.push_sound(sid, v, p);
                                    }
                                }
                            }
                        }
                        WorldUseOutcome::Messages(msgs) => {
                            if let Some((drv, _, _)) = prev_item_meta {
                                let sid = match drv {
                                    6 | 17 | 45 | 93 | 144 => Some(SFX_SWITCH),
                                    5 | 9 | 34 | 53 | 190 => Some(SFX_DOOR_OPEN),
                                    20 | 107 => Some(SFX_WARCRY),
                                    36 => Some(crate::wire::SFX_EXPLODE),
                                    60 | 105 => Some(SFX_HIT),
                                    35 | 84 | 196 => Some(SFX_CHIME),
                                    _ => None,
                                };
                                if let (Some(id), Some((v, p))) =
                                    (sid, sound_vol_pan(ch.x, ch.y, x, y))
                                {
                                    sess.enc.push_sound(id, v, p);
                                }
                            }
                            for m in msgs {
                                sess.enc.push_text(&m);
                            }
                        }
                        WorldUseOutcome::Teleport { area, x, y, msg } => {
                            pending_tp = Some((area, x, y, msg));
                        }
                        WorldUseOutcome::OpenTeleportMap => {
                            sess.enc.push_sound(SFX_TELEPORT, -350, 0);
                            let mask = teleport_unlock_mask();
                            sess.teleporter_open = true;
                            sess.enc.push_teleport(&mask);
                        }
                        WorldUseOutcome::OpenDepot => {
                            sess.enc.push_sound(SFX_DOOR_OPEN, -250, 0);
                            sess.container = OpenContainer::Depot;
                            open_depot_window(&mut sess.enc, ch);
                        }
                        WorldUseOutcome::InspectClanVault => {
                            sess.enc.push_sound(SFX_DOOR_OPEN, -250, 0);
                            if ch.clan_id == 0 {
                                sess.enc.push_text(
                                    "\u{00B0}c3You are not in a clan. Use /clan create <name> or /clan join <name>.",
                                );
                            } else if let Ok(Some(info)) = store.get_clan_info(ch.clan_id) {
                                sess.enc.push_text(&format!(
                                    "\u{00B0}c5Clan Vault [{}]: \u{00B0}c0{} Gold, Jewels {}/10 (+{} stats). Use /clan deposit <n>, /clan withdraw <n>, or /clan upgrade.",
                                    info.name, info.vault_gold, info.jewels, info.jewels
                                ));
                            }
                        }
                        WorldUseOutcome::ShrineUsed(msg) => {
                            let attr_bonus = sess
                                .bless
                                .map(|(_, b)| b)
                                .unwrap_or(0)
                                .saturating_add(sess.potion_buff.map(|(_, b)| b).unwrap_or(0))
                                .saturating_add(sess.clan_bonus)
                                .saturating_add(World::passive_prof_attr_bonus(
                                    ch,
                                    World::is_daytime(crate::session::unix_now_u32()),
                                ));
                            World::recalc_char_stats(ch, rates, attr_bonus);
                            ch.hp = ch.max_hp;
                            ch.mana = ch.max_mana;
                            ch.endurance = ch.max_endurance;
                            sess.enc.push_sound(SFX_BUFF, -150, 0);
                            sess.enc.push_text(&msg);
                            crate::db::save_character_async_or_sync(store, ch);
                            pending_shrine_refresh = true;
                        }
                        WorldUseOutcome::PentagramUpdated { msgs, floor_id, solved } => {
                            let sid = if solved { SFX_CHIME } else { SFX_BUFF };
                            sess.enc.push_sound(sid, -150, 0);
                            for m in msgs {
                                sess.enc.push_text(&m);
                            }
                            for line in world.pent_hud_lines(floor_id, ch.id) {
                                sess.enc.push_text(&line);
                            }
                            if solved {
                                crate::db::save_character_async_or_sync(store, ch);
                            }
                        }
                    }
                    let d = ticks_from_legacy(6);
                    sess.action = World::npc_action_anim(true);
                    sess.duration = d as u8;
                    sess.step = 0;
                    sess.walk_to = None;
                    sess.intent = PlayerIntent::Idle;
                }
                PlayerIntent::AttackNpc(cn) => {
                    if sess.combat_cooldown == 0 {
                        let tpos = world.npc_by_cn(cn).map(|n| (n.x, n.y)).unwrap_or((ch.x, ch.y));
                        let prev_speed = ch.speed_mode;
                        let (msgs, anim, killed) =
                            world.player_melee_attack(ch, sess.cn, cn, &mut sess.rage, rates, tick);
                        if ch.speed_mode != prev_speed {
                            sess.enc.push_modes(ch.speed_mode, ch.fight_mode);
                        }
                        if anim != AC_IDLE {
                            let (v, p) =
                                sound_vol_pan(ch.x, ch.y, tpos.0, tpos.1).unwrap_or((-200, 0));
                            if !killed.is_empty() {
                                sess.enc.push_sound(SFX_HIT, v, p);
                                sess.enc.push_sound(SFX_DEATH_MALE, (v - 150).max(-3200), p);
                            } else if !msgs.is_empty() {
                                sess.enc.push_sound(SFX_HIT, v, p);
                            } else {
                                let sid = match tick % 3 {
                                    0 => SFX_PARRY,
                                    1 => SFX_CLASH1,
                                    _ => SFX_CLASH2,
                                };
                                sess.enc.push_sound(sid, v, p);
                            }
                        }
                        for m in msgs {
                            sess.enc.push_text(&m);
                        }
                        pending_kills.extend(killed);
                        let d = ticks_from_legacy(10);
                        sess.action = anim;
                        sess.duration = d as u8;
                        sess.step = 0;
                        sess.walk_to = None;
                        sess.combat_cooldown = combat_cooldown_ticks(ch, 16);
                    }
                }
                PlayerIntent::GiveNpc(cn) => {
                    if let (Some(npc), Some(item)) = (world.npc_by_cn(cn), ch.citem.clone()) {
                        if let Some(o) = quests.handle_item_turnin(&npc.name, &item, rates, |qid| {
                            sess.quest_progress
                                .get(qid)
                                .map(|(st, _)| *st)
                                .unwrap_or(QuestState::NotStarted)
                        }) {
                            ch.citem = None;
                            pending_turnin = Some(o);
                        } else {
                            sess.enc.push_text(&format!(
                                "{} doesn't seem to want {}.",
                                npc.name, item.name
                            ));
                        }
                    }
                    sess.intent = PlayerIntent::Idle;
                }
                PlayerIntent::OpenMerchant(cn) => {
                    if let Some(npc) = world.npc_by_cn(cn)
                        && npc.is_merchant
                    {
                        sess.container = OpenContainer::Merchant(cn);
                        open_merchant_store(&mut sess.enc, npc, ch);
                    }
                    sess.intent = PlayerIntent::Idle;
                }
                PlayerIntent::Idle => {}
            }
        } else {
            let extra_blocked = |x: i32, y: i32| {
                if let Some(wi) = world.items.get(&(x, y))
                    && (wi.item.flags & astonia_proto::IF_MOVEBLOCK) != 0
                    && !wi.is_door_open
                    && !world.can_auto_open_door(ch, x, y)
                {
                    return true;
                }
                if let Some(&idx) = world.npc_pos.get(&(x, y))
                    && world.npcs[idx].is_alive()
                {
                    return true;
                }
                false
            };
            let goal_key = (goal.0, goal.1, stop_dist);
            let mut next_step = None;
            if sess.cached_path_goal == Some(goal_key)
                && let Some(&(cx, cy)) = sess.cached_path.front()
            {
                let adj = (cx - ch.x).abs().max((cy - ch.y).abs()) == 1;
                if adj && !world.map.is_blocked(cx, cy) && !extra_blocked(cx, cy) {
                    next_step = sess.cached_path.pop_front();
                }
            }
            if next_step.is_none() {
                sess.cached_path.clear();
                sess.cached_path_goal = Some(goal_key);
                if let Some(mut path) =
                    world.map.find_path((ch.x, ch.y), goal, stop_dist, 800, extra_blocked)
                {
                    next_step = path.pop_front();
                    sess.cached_path = path;
                }
            }
            if let Some((nx, ny)) = next_step {
                if world.can_auto_open_door(ch, nx, ny) {
                    ch.dir = dir_from_delta(nx - ch.x, ny - ch.y);
                    let outcome = world.use_world_item(ch, nx, ny, rates, tick);
                    let opened =
                        world.items.get(&(nx, ny)).map(|wi| wi.is_door_open).unwrap_or(false);
                    if let WorldUseOutcome::Messages(msgs) = outcome {
                        for m in msgs {
                            sess.enc.push_text(&m);
                        }
                    }
                    if opened {
                        if let Some((v, p)) = sound_vol_pan(ch.x, ch.y, nx, ny) {
                            sess.enc.push_sound(SFX_DOOR_OPEN, v, p);
                        }
                        // Keep the doorway tile queued so the player walks right through
                        // on the very next beat after swinging it open.
                        sess.cached_path.push_front((nx, ny));
                        let d = ticks_from_legacy(4);
                        sess.action = World::npc_action_anim(true);
                        sess.duration = d as u8;
                        sess.step = 0;
                        sess.walk_to = None;
                    } else {
                        sess.clear_cached_path();
                        sess.intent = PlayerIntent::Idle;
                    }
                } else {
                    let dx = nx - ch.x;
                    let dy = ny - ch.y;
                    ch.dir = dir_from_delta(dx, dy);
                    let bonus_ticks = (rates.player_speed_bonus / 60).min(8);
                    let stat_speed_bonus = ((ch.eff_values[V_SPEED].max(0) as u32 / 12)
                        + (ch.prof[P_ATHLETE] as u32 / 8))
                        .min(5);
                    let speed_mode_bonus = if ch.speed_mode == 1 && ch.endurance > 0 {
                        ch.endurance = (ch.endurance - 1).max(0);
                        2
                    } else {
                        0
                    };
                    let stealth_slow = if ch.speed_mode == 2 { 2 } else { 0 };
                    let dur = ticks_from_legacy(6)
                        .saturating_sub(bonus_ticks)
                        .saturating_sub(stat_speed_bonus)
                        .saturating_sub(speed_mode_bonus)
                        .saturating_add(stealth_slow)
                        .clamp(5, 22);
                    // Begin AC_WALK from the current tile; ch.x/ch.y commit when step reaches dur.
                    sess.walk_to = Some((nx, ny));
                    sess.action = AC_WALK;
                    sess.duration = dur as u8;
                    sess.step = 0;
                }
            } else {
                if matches!(intent, PlayerIntent::OpenMerchant(_)) {
                    sess.enc.push_text("\u{00B0}c3You are too far from that merchant.");
                }
                sess.clear_cached_path();
                sess.intent = PlayerIntent::Idle;
            }
        }
    }

    if let Some((area, tx, ty, msg)) = pending_tp {
        transition_player_zone(sess, zones, store, area, tx, ty, Some(&msg));
    }
    if pending_shrine_refresh {
        send_questlog(sess, store, quests);
    }
    record_npc_kills(sess, store, quests, rates, &pending_kills);
    emit_party_kill_share(sess, &pending_kills, rates, social);
    if sess.auto_loot != astonia_proto::AUTO_LOOT_OFF
        && !pending_kills.is_empty()
        && let (Some(ch), Some(world)) = (sess.char_rec.as_mut(), zones.zone_mut(cur_area))
    {
        let mode = sess.auto_loot;
        for m in world.auto_loot_nearby_with_filter(ch, 3, mode) {
            sess.enc.push_text(&m);
        }
    }
    if let Some(QuestOutcome::Completed {
        quest_id,
        npc,
        text,
        exp_awarded,
        gold_awarded,
        grants_flags,
        reward_items,
    }) = pending_turnin
        && let Some(world) = zones.zone(cur_area)
    {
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

fn handle_look_npc(sess: &mut ClientSession, npc: &crate::world::WorldNpc, quests: &QuestCatalog) {
    sess.enc.push_text(&format!("\u{00B0}c5{} (Lv.{}):", npc.name, npc.level));
    if !npc.description.is_empty() {
        sess.enc.push_text(&npc.description);
    }
    if npc.is_merchant {
        sess.enc.push_text(&format!(
            "\u{00B0}c5{} says: \u{00B0}c0\"Care to browse my wares?\"",
            npc.name
        ));
        sess.intent = PlayerIntent::OpenMerchant(npc.cn);
    } else if let Some(hint) = quests.greeting_for_npc_progress(
        &npc.name,
        sess.char_rec.as_ref().map(|c| c.level).unwrap_or(1),
        &sess.flags,
        |qid| sess.quest_progress.get(qid).copied().unwrap_or((QuestState::NotStarted, 0)),
    ) {
        sess.enc.push_text(&format!("\u{00B0}c5{} says: \u{00B0}c0\"{hint}\"", npc.name));
    } else if let Some(prof_id) = npc.teacher_prof {
        if let Some(meta) = astonia_proto::PROF_TABLE.iter().find(|p| p.id == prof_id) {
            let cur = sess.char_rec.as_ref().map(|c| c.prof[prof_id]).unwrap_or(0);
            sess.enc.push_text(&format!(
                "\u{00B0}c5{} says: \u{00B0}c0\"I teach {} ({}/{}). Say 'train' to learn from me!\"",
                npc.name, meta.name, cur, meta.max_level
            ));
        }
    } else if crate::world::is_banker_npc(&npc.name, npc.driver) {
        let bal = sess.char_rec.as_ref().map(|c| c.bank_gold).unwrap_or(0);
        sess.enc.push_text(&format!(
            "\u{00B0}c5{} says: \u{00B0}c0\"Your vault holds {}. Use /deposit <n> or /withdraw <n>.\"",
            npc.name,
            World::format_currency(bal)
        ));
    } else if crate::world::is_clan_clerk_npc(&npc.name, npc.driver) {
        sess.enc.push_text(&format!(
            "\u{00B0}c5{} says: \u{00B0}c0\"Need clan services? Use /clan create, /clan join, or /clan say.\"",
            npc.name
        ));
    } else if crate::world::is_military_npc(&npc.name, npc.driver) {
        let rank =
            sess.char_rec.as_ref().map(|c| military_rank_name(c.mil_exp)).unwrap_or("Recruit");
        sess.enc.push_text(&format!(
            "\u{00B0}c5{} says: \u{00B0}c0\"At ease, {rank}! Say 'rank' for your military standing.\"",
            npc.name
        ));
    } else if crate::world::is_healer_npc(&npc.name, npc.driver) {
        sess.enc.push_text(&format!(
            "\u{00B0}c5{} says: \u{00B0}c0\"Wounded, traveler? Say 'heal' and I will mend you.\"",
            npc.name
        ));
    } else if npc.driver == 108 {
        sess.enc.push_text(&format!(
            "\u{00B0}c5{} says: \u{00B0}c0\"Strike the ore veins along these tunnels! Say 'mine' for tips.\"",
            npc.name
        ));
    } else if npc.driver == 116 {
        sess.enc.push_text(&format!(
            "\u{00B0}c5{} says: \u{00B0}c0\"Hunting Fire Rats? Say 'hunt' for the rundown.\"",
            npc.name
        ));
    }
}

#[cfg(test)]
#[path = "packets_tests.rs"]
mod tests;
