//! Server-to-client scalar state packet handlers (`sv_*`).
//! All handlers validate slice bounds before reading to prevent OOB memory access.

use crate::audio::{play_pak_sound, sound_set_area_music};
use crate::gui::popups::POPUP_STATE;
use crate::gui::state::with_gui_panel;
use crate::net::{
    CON, LOOK, NET, SYNC, WORLD, bzero_client, vitals, with_player_state, with_vitals,
};
use crate::questlog::{CQuest, CShrinePpd};
use crate::skill::{P_MAX, V_MAX, V_PROFBASE};
use crate::{hd_record_rpg_gain, hd_spawn_popup, hd_trigger_shake, render_cfg};
use astonia_proto::{INVENTORYSIZE, MAXQUEST, V_PROFESSION};
use std::ffi::CString;

const CONTAINERSIZE: usize = 110;

#[inline]
fn read_i16(buf: &[u8], off: usize) -> Option<i32> {
    let b = buf.get(off..off + 2)?;
    Some(i16::from_le_bytes([b[0], b[1]]) as i32)
}

#[inline]
fn read_u16(buf: &[u8], off: usize) -> Option<i32> {
    let b = buf.get(off..off + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]) as i32)
}

#[inline]
fn read_u32(buf: &[u8], off: usize) -> Option<u32> {
    let b = buf.get(off..off + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

#[inline]
fn spawn_popup(text: &str, r: u8, g: u8, b: u8, x: i32, y: i32) {
    if let Ok(cs) = CString::new(text) {
        // SAFETY: `cs` is a valid NUL-terminated CString alive for the duration of the call.
        unsafe { hd_spawn_popup(cs.as_ptr(), r, g, b, x, y) };
    }
}

#[inline]
fn copy_cstr(dst: &mut [u8], src: &[u8]) {
    if dst.is_empty() {
        return;
    }
    let n = src.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&src[..n]);
    dst[n] = 0;
}

pub fn sv_setval(buf: &[u8], nr: i32) -> Option<usize> {
    if !(0..=1).contains(&nr) {
        return None;
    }
    let n = *buf.get(1)? as usize;
    let v = read_i16(buf, 2)?;
    if n < V_MAX {
        if !(nr == 0 && n == V_PROFESSION) {
            WORLD.with_borrow_mut(|w| w.value[nr as usize][n] = v);
        }
        with_gui_panel(|p| p.update_skltab = 1);
    }
    Some(4)
}

pub fn sv_sethp(buf: &[u8]) -> Option<usize> {
    let new_hp = read_i16(buf, 1)?;
    let old_hp = vitals().hp;
    if old_hp > 0 && new_hp != old_hp {
        let diff = new_hp - old_hp;
        let px = 400 + render_cfg().widescreen_dx / 2;
        let py = 252 + render_cfg().widescreen_dy / 2;
        if diff < 0 {
            spawn_popup(&format!("{diff} HP"), 255, 90, 90, px, py);
            if new_hp > 0 && diff <= -8 {
                hd_trigger_shake(if diff <= -25 { 1.3 } else { 0.7 });
            }
        } else if diff >= 5 {
            spawn_popup(&format!("+{diff} HP"), 100, 255, 130, px, py);
        }
    }
    with_vitals(|v| v.hp = new_hp);
    Some(3)
}

pub fn sv_endurance(buf: &[u8]) -> Option<usize> {
    let val = read_i16(buf, 1)?;
    with_vitals(|v| v.endurance = val);
    Some(3)
}

pub fn sv_lifeshield(buf: &[u8]) -> Option<usize> {
    let val = read_i16(buf, 1)?;
    with_vitals(|v| v.lifeshield = val);
    Some(3)
}

pub fn sv_setmana(buf: &[u8]) -> Option<usize> {
    let val = read_i16(buf, 1)?;
    with_vitals(|v| v.mana = val);
    Some(3)
}

pub fn sv_setrage(buf: &[u8]) -> Option<usize> {
    let val = read_i16(buf, 1)?;
    with_vitals(|v| v.rage = val);
    Some(3)
}

pub fn sv_setitem(buf: &[u8]) -> Option<usize> {
    let n = *buf.get(1)? as usize;
    let item = read_u32(buf, 2)? as i32;
    let flags = read_u32(buf, 6)? as i32;
    if n < INVENTORYSIZE {
        WORLD.with_borrow_mut(|w| {
            w.item[n] = item;
            w.item_flags[n] = flags;
        });
        crate::gui::tooltip::invalidate_inv(n);
    }
    Some(10)
}

pub fn sv_setorigin(buf: &[u8]) -> Option<usize> {
    let ox = read_u16(buf, 1)?;
    let oy = read_u16(buf, 3)?;
    let mut walked = false;
    with_player_state(|p| {
        if p.originx != 0 || p.originy != 0 {
            let d = (ox - p.originx).abs() + (oy - p.originy).abs();
            walked = (1..=2).contains(&d);
        }
        p.originx = ox;
        p.originy = oy;
    });
    if walked {
        crate::audio::play_footstep();
    }
    Some(5)
}

pub fn sv_settick(buf: &[u8]) -> Option<usize> {
    let t = read_u32(buf, 1)? as i32;
    SYNC.with_borrow_mut(|s| s.tick = t);
    Some(5)
}

pub fn sv_tickrate(buf: &[u8]) -> Option<usize> {
    let hz = (*buf.get(1)? as i32).clamp(12, 120);
    SYNC.with_borrow_mut(|s| s.tickrate = hz);
    Some(2)
}

pub fn sv_mirror(buf: &[u8]) -> Option<usize> {
    let m = read_u32(buf, 1)? as i32;
    SYNC.with_borrow_mut(|s| {
        s.mirror = m;
        s.newmirror = m;
    });
    POPUP_STATE.with_borrow_mut(|p| p.teleporter = 0);
    if m > 0 {
        sound_set_area_music(m);
    }
    Some(5)
}

pub fn sv_realtime(buf: &[u8]) -> Option<usize> {
    let rt = read_u32(buf, 1)? as i32;
    SYNC.with_borrow_mut(|s| s.realtime = rt);
    Some(5)
}

pub fn sv_speedmode(buf: &[u8]) -> Option<usize> {
    let v = *buf.get(1)? as i32;
    with_player_state(|p| p.pspeed = v);
    Some(2)
}

pub fn sv_fightmode(buf: &[u8]) -> Option<usize> {
    let v = *buf.get(1)? as i32;
    with_player_state(|p| p.pcombat = v);
    Some(2)
}

pub fn sv_setcitem(buf: &[u8]) -> Option<usize> {
    let cs = read_u32(buf, 1)?;
    let cf = read_u32(buf, 5)?;
    with_player_state(|p| {
        p.csprite = cs;
        p.cflags = cf;
    });
    Some(9)
}

pub fn sv_container(buf: &[u8]) -> Option<usize> {
    let nr = *buf.get(1)? as usize;
    let item = read_u32(buf, 2)? as i32;
    if nr >= CONTAINERSIZE {
        crate::log_note!("illegal nr {nr} in sv_container!");
        return None;
    }
    CON.with_borrow_mut(|c| c.items[nr] = item);
    crate::gui::tooltip::invalidate_con(nr);
    Some(6)
}

pub fn sv_price(buf: &[u8]) -> Option<usize> {
    let nr = *buf.get(1)? as usize;
    let pr = read_u32(buf, 2)? as i32;
    if nr >= CONTAINERSIZE {
        crate::log_note!("illegal nr {nr} in sv_price!");
        return None;
    }
    CON.with_borrow_mut(|c| c.price[nr] = pr);
    Some(6)
}

pub fn sv_itemprice(buf: &[u8]) -> Option<usize> {
    let nr = *buf.get(1)? as usize;
    let pr = read_u32(buf, 2)? as i32;
    if nr >= CONTAINERSIZE {
        crate::log_note!("illegal nr {nr} in sv_itemprice!");
        return None;
    }
    CON.with_borrow_mut(|c| c.itemprice[nr] = pr);
    Some(6)
}

pub fn sv_cprice(buf: &[u8]) -> Option<usize> {
    let pr = read_u32(buf, 1)? as i32;
    CON.with_borrow_mut(|c| c.cprice = pr);
    Some(5)
}

pub fn sv_gold(buf: &[u8]) -> Option<usize> {
    let new_gold = read_u32(buf, 1)?;
    let old_gold = vitals().gold as u32;
    if old_gold > 0 && new_gold > old_gold {
        let delta = new_gold - old_gold;
        let label = if delta >= 100 {
            format!("+{}.{:02}G", delta / 100, delta % 100)
        } else {
            format!("+{delta}s")
        };
        spawn_popup(
            &label,
            255,
            215,
            70,
            400 + render_cfg().widescreen_dx / 2,
            242 + render_cfg().widescreen_dy / 2,
        );
        hd_record_rpg_gain(0, delta as i32);
    }
    with_vitals(|v| v.gold = new_gold as i32);
    Some(5)
}

pub fn sv_concnt(buf: &[u8]) -> Option<usize> {
    let nr = *buf.get(1)? as usize;
    if nr > CONTAINERSIZE {
        crate::log_note!("illegal nr {nr} in sv_concnt!");
        return None;
    }
    if nr > 0 {
        crate::hd_close_info_card();
    }
    CON.with_borrow_mut(|c| {
        c.cnt = nr as i32;
        if nr == 0 {
            c.kind = 0;
            c.cprice = 0;
        }
    });
    Some(2)
}

pub fn sv_contype(buf: &[u8]) -> Option<usize> {
    let k = *buf.get(1)? as i32;
    CON.with_borrow_mut(|c| c.kind = k);
    Some(2)
}

pub fn sv_exp(buf: &[u8]) -> Option<usize> {
    let new_exp = read_u32(buf, 1)?;
    let old_exp = vitals().experience as u32;
    if old_exp > 0 && new_exp > old_exp {
        let delta = new_exp - old_exp;
        spawn_popup(
            &format!("+{delta} XP"),
            110,
            235,
            255,
            400 + render_cfg().widescreen_dx / 2,
            214 + render_cfg().widescreen_dy / 2,
        );
        hd_record_rpg_gain(delta as i32, 0);
    }
    with_vitals(|v| v.experience = new_exp as i32);
    with_gui_panel(|p| p.update_skltab = 1);
    Some(5)
}

pub fn sv_exp_used(buf: &[u8]) -> Option<usize> {
    let val = read_u32(buf, 1)? as i32;
    with_vitals(|v| v.experience_used = val);
    with_gui_panel(|p| p.update_skltab = 1);
    Some(5)
}

pub fn sv_mil_exp(buf: &[u8]) -> Option<usize> {
    let val = read_u32(buf, 1)? as i32;
    with_vitals(|v| v.mil_exp = val);
    Some(5)
}

pub fn sv_cycles(buf: &[u8]) -> Option<usize> {
    let c = read_u32(buf, 1)? as i32;
    SYNC.with_borrow_mut(|s| {
        s.server_cycles = (s.server_cycles as f64 * 0.99 + c as f64 * 0.01) as i32;
    });
    Some(5)
}

pub fn sv_lookinv(buf: &[u8]) -> Option<usize> {
    const LEN: usize = 17 + 12 * 4;
    if buf.len() < LEN {
        return None;
    }
    let sprite = read_u32(buf, 1)? as i32;
    let c1 = read_u32(buf, 5)? as i32;
    let c2 = read_u32(buf, 9)? as i32;
    let c3 = read_u32(buf, 13)? as i32;
    let mut inv = [0i32; 12];
    for (n, slot) in inv.iter_mut().enumerate() {
        *slot = read_u32(buf, 17 + n * 4)? as i32;
    }
    LOOK.with_borrow_mut(|l| {
        l.sprite = sprite;
        l.c1 = c1;
        l.c2 = c2;
        l.c3 = c3;
        l.inv = inv;
    });
    with_gui_panel(|p| p.show_look = 1);
    Some(LEN)
}

pub fn sv_logindone() {
    NET.with_borrow_mut(|n| n.login_done = 1);
    bzero_client(1);
    crate::gui::tooltip::clear_hover();
}

pub fn sv_act(buf: &[u8]) -> Option<usize> {
    let act = read_u16(buf, 1)?;
    let ax = read_u16(buf, 3)?;
    let ay = read_u16(buf, 5)?;
    with_player_state(|p| {
        p.act = act;
        p.actx = ax;
        p.acty = ay;
    });
    if act != 0 {
        POPUP_STATE.with_borrow_mut(|p| p.teleporter = 0);
    }
    Some(7)
}

pub fn sv_text(buf: &[u8]) -> Option<usize> {
    let len = read_u16(buf, 1)? as usize;
    let total = 3usize.checked_add(len)?;
    let line = buf.get(3..total)?;
    if len < 1000 {
        if len > 0 && line[0] == b'#' {
            let tag = line.get(1).copied().unwrap_or(0);
            if tag == b'A' {
                crate::hd_set_is_admin(line.get(2) == Some(&b'1'));
            } else if tag == b'L' {
                let mode = line.get(2).and_then(|&b| b.checked_sub(b'0')).unwrap_or(0).min(3);
                crate::hd_set_auto_loot_mode(mode);
            } else if tag == b'B' || tag == b'C' || tag == b'S' {
                let payload = std::str::from_utf8(line.get(2..).unwrap_or(&[])).unwrap_or("");
                let parsed = match tag {
                    b'B' => crate::renderer::ui::cards::parse_bank_card(payload)
                        .map(crate::renderer::ui::cards::InfoCard::Bank),
                    b'C' => crate::renderer::ui::cards::parse_clan_card(payload)
                        .map(crate::renderer::ui::cards::InfoCard::Clan),
                    _ => crate::renderer::ui::cards::parse_stats_card(payload)
                        .map(crate::renderer::ui::cards::InfoCard::Stats),
                };
                if let Some(card) = parsed {
                    crate::hd_set_info_card(card);
                }
            } else if !tag.is_ascii_digit() {
                POPUP_STATE.with_borrow_mut(|p| p.show_tutor = 0);
            } else {
                let payload = if len >= 2 { &line[2..] } else { &[] };
                match tag {
                    b'1' => LOOK.with_borrow_mut(|l| copy_cstr(&mut l.name, payload)),
                    b'2' => LOOK.with_borrow_mut(|l| copy_cstr(&mut l.desc, payload)),
                    b'3' => WORLD.with_borrow_mut(|w| {
                        copy_cstr(&mut w.pent_str[0], payload);
                        for row in w.pent_str.iter_mut().skip(1) {
                            row[0] = 0;
                        }
                    }),
                    b'4'..=b'9' => WORLD.with_borrow_mut(|w| {
                        let idx = (tag - b'3') as usize;
                        if let Some(row) = w.pent_str.get_mut(idx) {
                            copy_cstr(row, payload);
                        }
                    }),
                    _ => {}
                }
            }
        } else {
            // Pass raw Latin-1 bytes directly so 0xB0 (DDT_BYTE) color escapes are preserved.
            if !crate::gui::tooltip::intercept_sv_text(line) {
                let (clean, _) = crate::gui::tooltip::strip_color_codes(line);
                let cx = 400 + render_cfg().widescreen_dx / 2;
                let cy = 192 + render_cfg().widescreen_dy / 2;
                if clean.starts_with("BOSS DEFEATED!") {
                    spawn_popup("BOSS DEFEATED!", 255, 215, 70, cx, cy - 28);
                    hd_trigger_shake(0.45);
                } else if clean.starts_with("AMBUSH!") {
                    spawn_popup("AMBUSH!", 255, 175, 65, cx, cy - 16);
                    hd_trigger_shake(0.28);
                } else if clean.starts_with("CRITICAL!") {
                    spawn_popup("CRITICAL!", 255, 230, 85, cx, cy - 16);
                } else if clean.starts_with("Promoted!") {
                    spawn_popup("RANK PROMOTED!", 140, 240, 255, cx, cy - 24);
                } else if clean.contains("Auto-Loot: Rare") {
                    crate::hd_set_auto_loot_mode(3);
                } else if clean.contains("Auto-Loot: Valuables") {
                    crate::hd_set_auto_loot_mode(2);
                } else if clean.starts_with("Auto-Loot ENABLED")
                    || clean.contains("Auto-Loot: All")
                    || clean.contains("Auto-Loot: ON")
                {
                    crate::hd_set_auto_loot_mode(1);
                } else if clean.starts_with("Auto-Loot DISABLED")
                    || clean.contains("Auto-Loot: OFF")
                    || clean.contains("Auto-Loot: Off")
                {
                    crate::hd_set_auto_loot_mode(0);
                }
                if let Some((speaker, quote)) = parse_speech_line(&clean) {
                    crate::hd_push_speech_bubble(speaker, quote);
                }
                if crate::display::text::dd_text_init_done() != 0 {
                    crate::display::text::dd_add_text_bytes(line);
                }
            }
        }
    }
    Some(total)
}

/// Extracts `(speaker_name, spoken_text)` from standard NPC/companion speech lines
/// (`"<Speaker> says: \"<Quote>\""` or `"<Speaker> says: <Quote>"`).
pub(crate) fn parse_speech_line(clean: &str) -> Option<(&str, &str)> {
    let (speaker, rest) = clean.split_once(" says: ")?;
    let speaker = speaker.trim();
    if speaker.is_empty() || speaker.len() > 40 || speaker.starts_with('[') {
        return None;
    }
    let quote = rest.trim().trim_matches('"').trim();
    if quote.is_empty() {
        return None;
    }
    Some((speaker, quote))
}

pub fn sv_conname(buf: &[u8]) -> Option<usize> {
    let len = *buf.get(1)? as usize;
    let total = 2usize.checked_add(len)?;
    let src = buf.get(2..total)?;
    if len < 80 {
        CON.with_borrow_mut(|c| copy_cstr(&mut c.name, src));
    }
    Some(total)
}

pub fn sv_exit(buf: &[u8]) -> Option<usize> {
    let len = *buf.get(1)? as usize;
    let total = 2usize.checked_add(len)?;
    let src = buf.get(2..total)?;
    if len <= 200 {
        crate::log_addline!("Server demands exit: {}", String::from_utf8_lossy(src));
    }
    NET.with_borrow_mut(|n| {
        n.kicked_out = 1;
        copy_cstr(&mut n.disconnect_reason, src);
    });
    Some(total)
}

pub fn sv_special(buf: &[u8]) -> Option<usize> {
    let ty = read_u32(buf, 1)?;
    let opt1 = read_u32(buf, 5)? as i32;
    let opt2 = read_u32(buf, 9)? as i32;
    if ty == 0 {
        let tick = SYNC.with_borrow(|s| s.tick);
        with_player_state(|p| {
            p.display_gfx = opt1;
            p.display_time = tick;
        });
    } else if ty < 1000 {
        play_pak_sound(ty as i32, opt1, opt2);
    }
    Some(13)
}

pub fn sv_teleport(buf: &[u8]) -> Option<usize> {
    let mask = buf.get(1..13)?;
    WORLD.with_borrow_mut(|w| {
        for (n, slot) in w.may_teleport.iter_mut().enumerate().take(64 + 32) {
            let byte = mask[n / 8];
            let bit = 1u8 << (n & 7);
            *slot = if (byte & bit) != 0 { 1 } else { 0 };
        }
    });
    crate::hd_close_info_card();
    crate::hd_close_zone_map();
    crate::with_render_cfg(|c| c.drawer_mode = 0);
    with_gui_panel(|p| {
        p.display_help = 0;
        p.display_quest = 0;
    });
    POPUP_STATE.with_borrow_mut(|p| {
        p.show_color = 0;
        p.show_tutor = 0;
        p.teleporter = 1;
    });
    SYNC.with_borrow_mut(|s| s.newmirror = s.mirror);
    Some(13)
}

pub fn sv_prof(buf: &[u8]) -> Option<usize> {
    let vals = buf.get(1..1 + P_MAX)?;
    WORLD.with_borrow_mut(|w| {
        let mut cnt = 0i32;
        for (n, &byte) in vals.iter().enumerate() {
            let v = byte as i32;
            w.value[1][n + V_PROFBASE] = v;
            cnt += v;
        }
        w.value[0][V_PROFESSION] = cnt;
    });
    with_gui_panel(|p| p.update_skltab = 1);
    Some(1 + P_MAX)
}

pub fn sv_questlog(buf: &[u8]) -> Option<usize> {
    let qsize = std::mem::size_of::<[CQuest; MAXQUEST]>();
    let ssize = std::mem::size_of::<CShrinePpd>();
    let total = 1 + qsize + ssize;
    let payload = buf.get(1..total)?;
    WORLD.with_borrow_mut(|w| {
        // SAFETY: `CQuest` (1 byte) and `CShrinePpd` (`[u32; 8]` + `i32`, repr(C)) are plain POD
        // structs and `payload` length is verified to equal `qsize + ssize`.
        unsafe {
            std::ptr::copy_nonoverlapping(payload.as_ptr(), w.quest.as_mut_ptr() as *mut u8, qsize);
            std::ptr::copy_nonoverlapping(
                payload.as_ptr().add(qsize),
                &mut w.shrine as *mut CShrinePpd as *mut u8,
                ssize,
            );
        }
    });
    Some(total)
}

#[inline]
const fn ipv4(a: u32, b: u32, c: u32, d: u32) -> u32 {
    (a << 24) | (b << 16) | (c << 8) | d
}

pub fn sv_server(buf: &[u8]) -> Option<usize> {
    let raw_id = read_u32(buf, 1)?;
    let port = read_u16(buf, 5)?;
    let base_server = NET.with_borrow_mut(|n| {
        n.change_area = 1;
        n.target_port = port;
        n.base_server as u32
    });
    if (5556..=5599).contains(&port) {
        sound_set_area_music(port - 5555);
    }
    let server_id = raw_id.wrapping_sub(ipv4(212, 202, 240, 67));
    let translated = base_server.wrapping_add(server_id);
    crate::log_note!(
        "serverID={}, would translate to: {}.{}.{}.{}",
        server_id as i32,
        (translated >> 24) & 255,
        (translated >> 16) & 255,
        (translated >> 8) & 255,
        translated & 255,
    );
    Some(7)
}

pub fn sv_companion(buf: &[u8]) -> Option<usize> {
    let slice = buf.get(..20)?;
    crate::hd_set_companion_packet(slice);
    Some(20)
}

pub fn sv_equip(buf: &[u8]) -> Option<usize> {
    let cn = read_u16(buf, 1)? as usize;
    let rhand = *buf.get(3)?;
    let lhand = *buf.get(4)?;
    if cn < 2048 {
        WORLD.with_borrow_mut(|w| {
            w.player[cn].rhand_equip = rhand;
            w.player[cn].lhand_equip = lhand;
        });
    }
    Some(5)
}

#[cfg(test)]
#[path = "server_state_tests.rs"]
mod tests;
