//! Silent hover-tooltip cache, FIFO request tracker, and `SV_TEXT` parser for items.
//! Intercepts `look_item` packets triggered by hovering Bag/Equipment/Shop slots
//! so rich tooltips appear instantly without spamming the chat log.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

use crate::net::protocol::{cmd_look_con, cmd_look_inv};
use crate::net::{CON, WORLD};
use crate::util::ticks_ms;

const SILENT_TTL_MS: u32 = 2000;
const HOVER_DEBOUNCE_MS: u32 = 80;
const SAME_SLOT_COOLDOWN_MS: u32 = 900;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemTipKey {
    Inv(usize), // Equipment (0..12) & Backpack (30..110)
    Con(usize), // Container / Shop (0..110)
}

#[derive(Clone, Debug)]
pub struct EquippedComparison {
    pub slot_label: String,
    pub equipped: ItemTooltipData,
    pub deltas: Vec<(String, f32)>,
}

#[derive(Clone, Debug, Default)]
pub struct ItemTooltipData {
    pub title: String,
    pub desc: Vec<String>,
    pub modifiers: Vec<String>,
    pub requirements: Vec<(String, bool)>, // (line, unmet)
    pub tags: Vec<String>,
    pub price: i32,
    pub tier: u8, // 0=normal, 1=magic/modded, 2=silver/gilded, 3=quest, 4=runed/mythic
    pub equip_slot: Option<usize>,
    pub equipped_compare: Option<Box<EquippedComparison>>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ParseSection {
    Desc,
    Modifiers,
    Requirements,
}

#[derive(Clone, Debug)]
struct ActiveCapture {
    key: ItemTipKey,
    sprite: i32,
    last_line_ms: u32,
    section: ParseSection,
    data: ItemTooltipData,
}

#[derive(Clone, Debug)]
struct PendingReq {
    key: ItemTipKey,
    sprite: i32,
    sent_ms: u32,
}

#[derive(Default)]
struct TooltipState {
    cache: HashMap<(u8, usize), (i32, ItemTooltipData)>,
    pending: VecDeque<PendingReq>,
    hovered_key: Option<(ItemTipKey, i32, i32)>,
    hover_since_ms: u32,
    last_req_key: Option<(ItemTipKey, i32)>,
    last_req_ms: u32,
    capture: Option<ActiveCapture>,
    forced_hover: Option<(ItemTipKey, i32, i32)>,
    manual_look_until_ms: u32,
}

static STATE: OnceLock<Mutex<TooltipState>> = OnceLock::new();

fn st() -> &'static Mutex<TooltipState> {
    STATE.get_or_init(|| Mutex::new(TooltipState::default()))
}

#[inline]
fn map_key(k: &ItemTipKey) -> (u8, usize) {
    match *k {
        ItemTipKey::Inv(i) => (0, i),
        ItemTipKey::Con(i) => (1, i),
    }
}

/// Strip Astonia Latin-1 `0xB0` color escapes (`\xB0cN`) and return `(clean_text, starts_with_c5)`.
pub fn strip_color_codes(raw: &[u8]) -> (String, bool) {
    let starts_c5 = raw.len() >= 3 && raw[0] == 0xB0 && raw[1] == b'c' && raw[2] == b'5';
    let mut i = 0usize;
    let mut out = String::with_capacity(raw.len());
    while i < raw.len() {
        let b = raw[i];
        if b == 0 {
            break;
        }
        if b == 0xB0 && i + 2 < raw.len() && raw[i + 1] == b'c' {
            if raw[i + 2] == b'1' && i > 0 && raw.get(i + 3) == Some(&b'(') {
                break;
            }
            i += 3;
            continue;
        }
        if (32..=126).contains(&b) || b >= 160 {
            out.push(b as char);
        }
        i += 1;
    }
    (out.trim().to_string(), starts_c5)
}

fn is_unmet_req(line: &str) -> bool {
    let Some(pos) = line.find("(you have ") else {
        return false;
    };
    let before = line[..pos].trim();
    let Some(req) = before.split_whitespace().last().and_then(|s| s.parse::<i32>().ok()) else {
        return false;
    };
    let cur_str = line[pos + 10..].trim_end_matches(')').trim();
    let Some(cur) = cur_str.parse::<i32>().ok() else {
        return false;
    };
    cur < req
}

fn looks_like_item_body(line: &str) -> bool {
    line.starts_with("Slot:")
        || line.starts_with("Minimum Level:")
        || line.starts_with("Maximum Level:")
        || line.starts_with("Only usable by")
        || line.starts_with("This item")
        || line.starts_with("This is ")
        || line.starts_with("Duration:")
        || line.starts_with("The item has been ")
        || line.contains("(you have ")
}

/// Map a `"Slot: ..."` tooltip tag to a canonical Astonia worn slot index (`0..12`).
pub fn parse_equip_slot_line(line: &str) -> Option<usize> {
    let label = line.strip_prefix("Slot:")?.trim();
    match label {
        "Head" | "Helmet" => Some(0),
        "Neck" | "Necklace" => Some(1),
        "Body" | "Armor" => Some(2),
        "Arms" | "Gloves" => Some(3),
        "Belt" => Some(4),
        "Legs" | "Leggings" => Some(5),
        "Feet" | "Boots" => Some(6),
        "Left Hand" | "Off-Hand / Shield" => Some(7),
        "Right Hand" | "Weapon" | "Two-Handed" | "Two-Handed Weapon" => Some(8),
        "Cloak" => Some(9),
        "Left Ring" | "Ring" => Some(10),
        "Right Ring" => Some(11),
        _ => None,
    }
}

/// Map `WORLD.item_flags[slot]` wear bits (`IF_WN*`) to a worn slot index (`0..12`).
pub fn equip_slot_from_flags(flags: i32) -> Option<usize> {
    use astonia_proto::{
        IF_WNARMS, IF_WNBELT, IF_WNBODY, IF_WNCLOAK, IF_WNFEET, IF_WNHEAD, IF_WNLEGS, IF_WNLHAND,
        IF_WNLRING, IF_WNNECK, IF_WNRHAND, IF_WNRRING,
    };
    let f = (flags as u32) as u64;
    if (f & IF_WNHEAD) != 0 {
        Some(0)
    } else if (f & IF_WNNECK) != 0 {
        Some(1)
    } else if (f & IF_WNBODY) != 0 {
        Some(2)
    } else if (f & IF_WNARMS) != 0 {
        Some(3)
    } else if (f & IF_WNBELT) != 0 {
        Some(4)
    } else if (f & IF_WNLEGS) != 0 {
        Some(5)
    } else if (f & IF_WNFEET) != 0 {
        Some(6)
    } else if (f & IF_WNLHAND) != 0 {
        Some(7)
    } else if (f & IF_WNRHAND) != 0 {
        Some(8)
    } else if (f & IF_WNCLOAK) != 0 {
        Some(9)
    } else if (f & IF_WNLRING) != 0 {
        Some(10)
    } else if (f & IF_WNRRING) != 0 {
        Some(11)
    } else {
        None
    }
}

pub fn worn_slot_label(slot: usize) -> &'static str {
    match slot {
        0 => "Head",
        1 => "Neck",
        2 => "Body",
        3 => "Arms",
        4 => "Belt",
        5 => "Legs",
        6 => "Feet",
        7 => "Left Hand",
        8 => "Right Hand",
        9 => "Cloak",
        10 => "Left Ring",
        11 => "Right Ring",
        _ => "Gear",
    }
}

/// Parse a modifier line like `"Armor +4.00"` or `"Sword +5"` into `(stat_name, signed_value)`.
pub fn parse_modifier_stat(line: &str) -> Option<(String, f32)> {
    let trimmed = line.trim();
    let split_pos = trimmed.rfind(" +").or_else(|| trimmed.rfind(" -"))?;
    let name = trimmed[..split_pos].trim();
    if name.is_empty() {
        return None;
    }
    let val_str = trimmed[split_pos + 1..].trim();
    let val = val_str.parse::<f32>().ok()?;
    if !val.is_finite() {
        return None;
    }
    Some((name.to_string(), val))
}

/// Compute `(stat_name, hovered - equipped)` deltas across two modifier lists.
pub fn compute_stat_deltas(hovered: &[String], equipped: &[String]) -> Vec<(String, f32)> {
    let mut order: Vec<String> = Vec::new();
    let mut hov_map: HashMap<String, f32> = HashMap::new();
    let mut eq_map: HashMap<String, f32> = HashMap::new();

    for line in hovered {
        if let Some((name, val)) = parse_modifier_stat(line) {
            if !hov_map.contains_key(&name) && !eq_map.contains_key(&name) {
                order.push(name.clone());
            }
            *hov_map.entry(name).or_insert(0.0) += val;
        }
    }
    for line in equipped {
        if let Some((name, val)) = parse_modifier_stat(line) {
            if !hov_map.contains_key(&name) && !eq_map.contains_key(&name) {
                order.push(name.clone());
            }
            *eq_map.entry(name).or_insert(0.0) += val;
        }
    }

    let mut deltas = Vec::new();
    for name in order {
        let hv = hov_map.get(&name).copied().unwrap_or(0.0);
        let ev = eq_map.get(&name).copied().unwrap_or(0.0);
        let diff = hv - ev;
        if diff.abs() > 0.004 {
            deltas.push((name, diff));
        }
    }
    deltas
}

pub fn format_stat_delta(name: &str, diff: f32) -> String {
    if (diff - diff.round()).abs() < 0.01 {
        format!("{name} {:+}", diff.round() as i32)
    } else {
        format!("{name} {diff:+.2}")
    }
}

fn looks_like_modifier(line: &str) -> bool {
    line.contains(" +") || line.contains(" -")
}

fn commit_capture(s: &mut TooltipState) {
    if let Some(finished) = s.capture.take()
        && !finished.data.title.is_empty()
    {
        s.cache.insert(map_key(&finished.key), (finished.sprite, finished.data));
    }
}

fn prune_expired(s: &mut TooltipState, now: u32) {
    while let Some(front) = s.pending.front() {
        if now.wrapping_sub(front.sent_ms) > SILENT_TTL_MS {
            s.pending.pop_front();
        } else {
            break;
        }
    }
    if let Some(cap) = s.capture.as_ref()
        && now.wrapping_sub(cap.last_line_ms) > 350
    {
        commit_capture(s);
    }
}

/// Mark that the player manually right-clicked to look, so the next response prints in chat.
#[cfg(test)]
pub fn mark_manual_look() {
    if let Ok(mut s) = st().lock() {
        s.manual_look_until_ms = ticks_ms().wrapping_add(1200);
    }
}

/// Mark manual look for `key`; returns `true` if an identical silent hover request is already
/// in-flight on the wire (popped from `pending` so its reply prints to chat once without needing
/// a duplicate packet).
pub fn mark_manual_look_for(key: ItemTipKey) -> bool {
    if let Ok(mut s) = st().lock() {
        let now = ticks_ms();
        prune_expired(&mut s, now);
        s.manual_look_until_ms = now.wrapping_add(1200);
        if let Some(idx) = s.pending.iter().position(|r| r.key == key) {
            s.pending.remove(idx);
            return true;
        }
    }
    false
}

pub fn invalidate_inv(slot: usize) {
    if let Ok(mut s) = st().lock() {
        s.cache.remove(&(0, slot));
    }
}

pub fn invalidate_con(slot: usize) {
    if let Ok(mut s) = st().lock() {
        s.cache.remove(&(1, slot));
    }
}

pub fn clear_hover() {
    if let Ok(mut s) = st().lock() {
        s.cache.clear();
        s.pending.clear();
        s.capture = None;
        s.hovered_key = None;
        s.forced_hover = None;
    }
}

pub fn set_forced_hover(key: Option<ItemTipKey>) {
    if let Ok(mut s) = st().lock() {
        s.forced_hover = key.and_then(|k| match k {
            ItemTipKey::Inv(idx) if idx < 110 && WORLD.with_borrow(|w| w.item[idx] != 0) => {
                let price = CON
                    .with_borrow(|c| if c.cnt != 0 && c.kind == 2 { c.itemprice[idx] } else { 0 });
                Some((ItemTipKey::Inv(idx), WORLD.with_borrow(|w| w.item[idx]), price))
            }
            ItemTipKey::Con(idx) if idx < 110 && CON.with_borrow(|c| c.items[idx] != 0) => CON
                .with_borrow(|c| {
                    let price = if c.kind == 2 { c.price[idx] } else { 0 };
                    Some((ItemTipKey::Con(idx), c.items[idx], price))
                }),
            _ => None,
        });
    }
}

pub fn forced_hover_anchor() -> Option<(f32, f32)> {
    let k = st().lock().ok()?.forced_hover.as_ref()?.0.clone();
    {
        let ([bx0, by0, _, _], [cx0, cy0, _, _], _) =
            crate::gui::layout::compute_modern_drawer_rects(
                crate::display::window::view().XRES,
                crate::display::window::view().YRES,
                crate::display::window::view().x_offset,
                crate::display::window::view().y_offset,
            );
        let (x, y) = match k {
            ItemTipKey::Inv(slot) => {
                if let Some(wi) = crate::gui::state::weatab.iter().position(|&w| w as usize == slot)
                {
                    crate::gui::layout::modern_paperdoll_slot_pos(bx0, by0, wi)
                } else {
                    let rel = slot.saturating_sub(30) % 16;
                    (bx0 + 172 + (rel % 4) as i32 * 40, by0 + 68 + (rel / 4) as i32 * 38)
                }
            }
            ItemTipKey::Con(slot) => {
                let rel = slot % 16;
                (cx0 + 34 + (rel % 4) as i32 * 38, cy0 + 68 + (rel / 4) as i32 * 38)
            }
        };
        Some((
            (x + crate::display::window::view().x_offset) as f32,
            (y + crate::display::window::view().y_offset) as f32,
        ))
    }
}

/// Silently intercept `SV_TEXT` lines belonging to in-flight hover `look_item` requests.
/// Returns `true` if suppressed from chat.
pub fn intercept_sv_text(raw: &[u8]) -> bool {
    let now = ticks_ms();
    let Ok(mut s) = st().lock() else {
        return false;
    };
    prune_expired(&mut s, now);

    // Respect explicit manual right-click looks
    if s.manual_look_until_ms != 0 && now.wrapping_sub(s.manual_look_until_ms) > 0x8000_0000 {
        return false;
    }
    if s.pending.is_empty() && s.capture.is_none() {
        return false;
    }

    let (clean, is_c5) = strip_color_codes(raw);
    if clean.is_empty() {
        return false;
    }

    // Section switches inside an active item capture
    if is_c5 && clean == "Modifiers:" {
        if let Some(cap) = s.capture.as_mut() {
            cap.section = ParseSection::Modifiers;
            cap.last_line_ms = now;
            return true;
        }
        return false;
    }
    if is_c5 && clean == "Requirements:" {
        if let Some(cap) = s.capture.as_mut() {
            cap.section = ParseSection::Requirements;
            cap.last_line_ms = now;
            return true;
        }
        return false;
    }

    // New item header (`\xB0c5<Name>:`) -> commit any prior capture and pop FIFO req
    if is_c5 && clean.ends_with(':') {
        commit_capture(&mut s);
        let Some(req) = s.pending.pop_front() else {
            return false;
        };
        let title = clean.trim_end_matches(':').trim().to_string();
        let init_tier = if title.starts_with("Mythic ") || title.starts_with("Runed ") {
            4
        } else if title.starts_with("Enchanted ") || title.starts_with("Fine ") {
            1
        } else {
            0
        };
        s.capture = Some(ActiveCapture {
            key: req.key,
            sprite: req.sprite,
            last_line_ms: now,
            section: ParseSection::Desc,
            data: ItemTooltipData { title, tier: init_tier, ..ItemTooltipData::default() },
        });
        return true;
    }

    let Some(cap) = s.capture.as_mut() else {
        return false;
    };

    // Never swallow player chat lines
    if clean.contains(" says:") || clean.contains(" tells ") || clean.starts_with('[') {
        return false;
    }

    if let Some(slot) = parse_equip_slot_line(&clean) {
        cap.data.equip_slot = Some(slot);
    }

    match cap.section {
        ParseSection::Modifiers => {
            if looks_like_modifier(&clean) {
                cap.data.modifiers.push(clean);
                if cap.data.tier < 1 {
                    cap.data.tier = 1;
                }
                cap.last_line_ms = now;
                true
            } else if looks_like_item_body(&clean) {
                if clean.contains("gilded") || clean.contains("silvered") {
                    if cap.data.tier < 2 {
                        cap.data.tier = 2;
                    }
                } else if clean.contains("quest item") {
                    cap.data.tier = 3;
                }
                cap.data.tags.push(clean);
                cap.last_line_ms = now;
                true
            } else {
                false
            }
        }
        ParseSection::Requirements => {
            if looks_like_item_body(&clean) {
                if clean.contains("gilded") || clean.contains("silvered") {
                    if cap.data.tier < 2 {
                        cap.data.tier = 2;
                    }
                } else if clean.contains("quest item") {
                    cap.data.tier = 3;
                }
                if clean.starts_with("This ")
                    || clean.starts_with("Duration:")
                    || clean.starts_with("The item ")
                {
                    cap.data.tags.push(clean);
                } else {
                    let unmet = is_unmet_req(&clean);
                    cap.data.requirements.push((clean, unmet));
                }
                cap.last_line_ms = now;
                true
            } else {
                false
            }
        }
        ParseSection::Desc => {
            if looks_like_item_body(&clean) {
                if clean.contains("gilded") || clean.contains("silvered") {
                    if cap.data.tier < 2 {
                        cap.data.tier = 2;
                    }
                } else if clean.contains("quest item") {
                    cap.data.tier = 3;
                }
                if clean.starts_with("Minimum Level:")
                    || clean.starts_with("Maximum Level:")
                    || clean.starts_with("Only usable by")
                {
                    cap.data.requirements.push((clean, false));
                } else {
                    cap.data.tags.push(clean);
                }
                cap.last_line_ms = now;
                true
            } else if cap.data.desc.len() < 4 {
                cap.data.desc.push(clean);
                cap.last_line_ms = now;
                true
            } else {
                false
            }
        }
    }
}

/// Update hovered item slot each frame, dispatch a throttled silent `look_item` if uncached,
/// and return the tooltip snapshot to render if available.
pub fn poll_active_tooltip() -> Option<ItemTooltipData> {
    if crate::gui::state::input().vk_item != 0 {
        return None;
    }
    let now = ticks_ms();
    let current: Option<(ItemTipKey, i32, i32)> = if let Ok(s) = st().lock() {
        if let Some(f) = s.forced_hover.clone() {
            Some(f)
        } else {
            drop(s);
            let sel = crate::gui::state::sel();
            if sel.weasel != -1 && (0..12).contains(&sel.weasel) {
                let slot = crate::gui::state::weatab[sel.weasel as usize] as usize;
                let spr = WORLD.with_borrow(|w| w.item[slot]);
                if spr != 0 {
                    let price = CON.with_borrow(|c| {
                        if c.cnt != 0 && c.kind == 2 { c.itemprice[slot] } else { 0 }
                    });
                    Some((ItemTipKey::Inv(slot), spr, price))
                } else {
                    None
                }
            } else if sel.invsel != -1 && (0..110).contains(&sel.invsel) {
                let slot = sel.invsel as usize;
                let spr = WORLD.with_borrow(|w| w.item[slot]);
                if spr != 0 {
                    let price = CON.with_borrow(|c| {
                        if c.cnt != 0 && c.kind == 2 { c.itemprice[slot] } else { 0 }
                    });
                    Some((ItemTipKey::Inv(slot), spr, price))
                } else {
                    None
                }
            } else if sel.consel != -1
                && CON.with_borrow(|c| c.cnt != 0)
                && (0..110).contains(&sel.consel)
            {
                let slot = sel.consel as usize;
                CON.with_borrow(|c| {
                    let spr = c.items[slot];
                    if spr != 0 {
                        let price = if c.kind == 2 { c.price[slot] } else { 0 };
                        Some((ItemTipKey::Con(slot), spr, price))
                    } else {
                        None
                    }
                })
            } else {
                None
            }
        }
    } else {
        None
    };

    let Ok(mut s) = st().lock() else {
        return None;
    };
    prune_expired(&mut s, now);

    let Some((key, sprite, price)) = current else {
        s.hovered_key = None;
        return None;
    };

    let changed = match &s.hovered_key {
        Some((pk, ps, _)) => pk != &key || *ps != sprite,
        None => true,
    };
    if changed {
        s.hovered_key = Some((key.clone(), sprite, price));
        s.hover_since_ms = now;
    }

    let mut ready_out: Option<ItemTooltipData> = if let Some((cached_spr, cached_data)) =
        s.cache.get(&map_key(&key))
        && *cached_spr == sprite
    {
        let mut out = cached_data.clone();
        out.price = price;
        Some(out)
    } else if let Some(cap) = s.capture.as_ref()
        && cap.key == key
        && cap.sprite == sprite
        && !cap.data.title.is_empty()
    {
        let mut out = cap.data.clone();
        out.price = price;
        Some(out)
    } else {
        None
    };

    if let Some(mut out) = ready_out.take() {
        // Attach side-by-side equipped gear comparison for backpack (30..110) and container/shop items.
        let is_unequipped = match key {
            ItemTipKey::Inv(slot) => slot >= 30,
            ItemTipKey::Con(_) => true,
        };
        if is_unequipped {
            let candidate_slot = out.equip_slot.or_else(|| match key {
                ItemTipKey::Inv(slot) if slot < 110 => {
                    WORLD.with_borrow(|w| equip_slot_from_flags(w.item_flags[slot]))
                }
                _ => None,
            });
            if let Some(base_ws) = candidate_slot {
                // For rings, prefer whichever ring finger currently holds an equipped ring.
                let (worn_slot, worn_spr) = WORLD.with_borrow(|w| {
                    if base_ws == 10 && w.item[10] == 0 && w.item[11] != 0 {
                        (11usize, w.item[11])
                    } else {
                        (base_ws, w.item[base_ws])
                    }
                });
                if worn_spr != 0 {
                    let worn_key = ItemTipKey::Inv(worn_slot);
                    if let Some((cspr, eq_data)) = s.cache.get(&(0, worn_slot))
                        && *cspr == worn_spr
                    {
                        let deltas = compute_stat_deltas(&out.modifiers, &eq_data.modifiers);
                        out.equipped_compare = Some(Box::new(EquippedComparison {
                            slot_label: worn_slot_label(worn_slot).to_string(),
                            equipped: eq_data.clone(),
                            deltas,
                        }));
                    } else {
                        let manual_active = s.manual_look_until_ms != 0
                            && now.wrapping_sub(s.manual_look_until_ms) > 0x8000_0000;
                        let already_pending =
                            s.pending.iter().any(|r| r.key == worn_key && r.sprite == worn_spr);
                        if !manual_active && !already_pending && s.pending.len() < 4 {
                            s.pending.push_back(PendingReq {
                                key: worn_key,
                                sprite: worn_spr,
                                sent_ms: now,
                            });
                            drop(s);
                            cmd_look_inv(worn_slot as i32);
                            return Some(out);
                        }
                    }
                }
            }
        }
        return Some(out);
    }

    let manual_active =
        s.manual_look_until_ms != 0 && now.wrapping_sub(s.manual_look_until_ms) > 0x8000_0000;
    let hovered_ms = now.wrapping_sub(s.hover_since_ms);
    let already_pending = s.pending.iter().any(|r| r.key == key && r.sprite == sprite);
    let recently_req = s.last_req_key.as_ref().is_some_and(|(lk, ls)| {
        lk == &key && *ls == sprite && now.wrapping_sub(s.last_req_ms) < SAME_SLOT_COOLDOWN_MS
    });
    if !manual_active
        && hovered_ms >= HOVER_DEBOUNCE_MS
        && !already_pending
        && !recently_req
        && s.pending.len() < 4
    {
        s.last_req_key = Some((key.clone(), sprite));
        s.last_req_ms = now;
        s.pending.push_back(PendingReq { key: key.clone(), sprite, sent_ms: now });
        drop(s);
        match key {
            ItemTipKey::Inv(slot) => cmd_look_inv(slot as i32),
            ItemTipKey::Con(slot) => cmd_look_con(slot as i32),
        }
    }

    None
}

#[cfg(test)]
#[path = "tooltip_tests.rs"]
mod tests;
