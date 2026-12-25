//! Server-to-client scalar state packet handlers (`sv_*`).
//! Direct ABI-compatible port of the scalar state handlers in `Astonia_3_Client/moac/client.c`.

use crate::audio::play_pak_sound;
use crate::gui::popups::POPUP_STATE;
use crate::gui::state::with_gui_panel;
use crate::net::{
    bzero_client, vitals, with_player_state, with_vitals, CON, LOOK, NET, SYNC, WORLD,
};
use std::ffi::CString;

use crate::audio::sound_set_area_music;
use crate::questlog::{CQuest, CShrinePpd};
use crate::skill::{P_MAX, V_MAX, V_PROFBASE};
use crate::{hd_record_rpg_gain, hd_spawn_popup, hd_trigger_shake, render_cfg};

const V_PROFESSION: usize = 42;
const INVENTORYSIZE: usize = 110;
const CONTAINERSIZE: usize = 110;
const MAXQUEST: usize = 100;

#[inline]
unsafe fn read_i16(buf: *const u8, off: usize) -> i32 {
    i16::from_le_bytes([*buf.add(off), *buf.add(off + 1)]) as i32
}

#[inline]
unsafe fn read_u16(buf: *const u8, off: usize) -> i32 {
    u16::from_le_bytes([*buf.add(off), *buf.add(off + 1)]) as i32
}

#[inline]
unsafe fn read_u32(buf: *const u8, off: usize) -> u32 {
    u32::from_le_bytes([*buf.add(off), *buf.add(off + 1), *buf.add(off + 2), *buf.add(off + 3)])
}

#[inline]
unsafe fn spawn_popup(text: &str, r: u8, g: u8, b: u8, x: i32, y: i32) {
    if let Ok(cs) = CString::new(text) {
        hd_spawn_popup(cs.as_ptr(), r, g, b, x, y);
    }
}

pub fn sv_setval(buf: *const u8, nr: i32) {
    if buf.is_null() || !(0..=1).contains(&nr) {
        return;
    }
    unsafe {
        let n = *buf.add(1) as usize;
        if n >= V_MAX {
            return;
        }
        if !(nr == 0 && n == V_PROFESSION) {
            let v = read_i16(buf, 2);
            WORLD.with_borrow_mut(|w| w.value[nr as usize][n] = v);
        }
        with_gui_panel(|p| p.update_skltab = 1);
    }
}

pub fn sv_sethp(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let new_hp = read_i16(buf, 1);
        let old_hp = vitals().hp;
        if old_hp > 0 && new_hp != old_hp {
            let diff = new_hp - old_hp;
            let px = 400 + render_cfg().widescreen_dx / 2;
            let py = 252 + render_cfg().widescreen_dy / 2;
            if diff < 0 {
                spawn_popup(&format!("{diff} HP"), 255, 90, 90, px, py);
                if diff <= -4 {
                    hd_trigger_shake(if diff <= -25 { 6.0 } else { 3.0 });
                }
            } else if diff >= 5 {
                spawn_popup(&format!("+{diff} HP"), 100, 255, 130, px, py);
            }
        }
        with_vitals(|v| v.hp = new_hp);
    }
}

pub fn sv_endurance(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let val = unsafe { read_i16(buf, 1) };
    with_vitals(|v| v.endurance = val);
}

pub fn sv_lifeshield(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let val = unsafe { read_i16(buf, 1) };
    with_vitals(|v| v.lifeshield = val);
}

pub fn sv_setmana(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let val = unsafe { read_i16(buf, 1) };
    with_vitals(|v| v.mana = val);
}

pub fn sv_setrage(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let val = unsafe { read_i16(buf, 1) };
    with_vitals(|v| v.rage = val);
}

pub fn sv_setitem(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let n = *buf.add(1) as usize;
        if n >= INVENTORYSIZE {
            return;
        }
        let item = read_u32(buf, 2) as i32;
        let flags = read_u32(buf, 6) as i32;
        WORLD.with_borrow_mut(|w| {
            w.item[n] = item;
            w.item_flags[n] = flags;
        });
        crate::gui::tooltip::invalidate_inv(n);
    }
}

pub fn sv_setorigin(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let ox = read_u16(buf, 1);
        let oy = read_u16(buf, 3);
        with_player_state(|p| {
            p.originx = ox;
            p.originy = oy;
        });
    }
}

pub fn sv_settick(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let t = unsafe { read_u32(buf, 1) as i32 };
    SYNC.with_borrow_mut(|s| s.tick = t);
}

pub fn sv_tickrate(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let hz = unsafe { (*buf.add(1) as i32).clamp(12, 120) };
    SYNC.with_borrow_mut(|s| s.tickrate = hz);
}

pub fn sv_mirror(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let m = unsafe { read_u32(buf, 1) as i32 };
    SYNC.with_borrow_mut(|s| {
        s.mirror = m;
        s.newmirror = m;
    });
    if m > 0 {
        sound_set_area_music(m);
    }
}

pub fn sv_realtime(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let rt = unsafe { read_u32(buf, 1) as i32 };
    SYNC.with_borrow_mut(|s| s.realtime = rt);
}

pub fn sv_speedmode(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let v = unsafe { *buf.add(1) as i32 };
    with_player_state(|p| p.pspeed = v);
}

pub fn sv_fightmode(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let v = unsafe { *buf.add(1) as i32 };
    with_player_state(|p| p.pcombat = v);
}

pub fn sv_setcitem(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let cs = read_u32(buf, 1);
        let cf = read_u32(buf, 5);
        with_player_state(|p| {
            p.csprite = cs;
            p.cflags = cf;
        });
    }
}

pub fn sv_container(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let nr = *buf.add(1) as usize;
        if nr >= CONTAINERSIZE {
            eprintln!("illegal nr {nr} in sv_container!");
            std::process::exit(-1);
        }
        let item = read_u32(buf, 2) as i32;
        CON.with_borrow_mut(|c| c.items[nr] = item);
        crate::gui::tooltip::invalidate_con(nr);
    }
}

pub fn sv_price(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let nr = *buf.add(1) as usize;
        if nr >= CONTAINERSIZE {
            eprintln!("illegal nr {nr} in sv_price!");
            std::process::exit(-1);
        }
        let pr = read_u32(buf, 2) as i32;
        CON.with_borrow_mut(|c| c.price[nr] = pr);
    }
}

pub fn sv_itemprice(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let nr = *buf.add(1) as usize;
        if nr >= CONTAINERSIZE {
            eprintln!("illegal nr {nr} in sv_itemprice!");
            std::process::exit(-1);
        }
        let pr = read_u32(buf, 2) as i32;
        CON.with_borrow_mut(|c| c.itemprice[nr] = pr);
    }
}

pub fn sv_cprice(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let pr = unsafe { read_u32(buf, 1) as i32 };
    CON.with_borrow_mut(|c| c.cprice = pr);
}

pub fn sv_gold(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let new_gold = read_u32(buf, 1);
        let old_gold = vitals().gold as u32;
        if old_gold > 0 && new_gold > old_gold {
            let delta = new_gold - old_gold;
            spawn_popup(
                &format!("+{delta}g"),
                255,
                215,
                70,
                400 + render_cfg().widescreen_dx / 2,
                235 + render_cfg().widescreen_dy / 2,
            );
            hd_record_rpg_gain(0, delta as i32);
        }
        with_vitals(|v| v.gold = new_gold as i32);
    }
}

pub fn sv_concnt(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let nr = *buf.add(1) as usize;
        if nr > CONTAINERSIZE {
            eprintln!("illegal nr {nr} in sv_contcnt!");
            std::process::exit(-1);
        }
        CON.with_borrow_mut(|c| c.cnt = nr as i32);
    }
}

pub fn sv_contype(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let k = unsafe { *buf.add(1) as i32 };
    CON.with_borrow_mut(|c| c.kind = k);
}

pub fn sv_exp(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let new_exp = read_u32(buf, 1);
        let old_exp = vitals().experience as u32;
        if old_exp > 0 && new_exp > old_exp {
            let delta = new_exp - old_exp;
            spawn_popup(
                &format!("+{delta} XP"),
                110,
                235,
                255,
                400 + render_cfg().widescreen_dx / 2,
                218 + render_cfg().widescreen_dy / 2,
            );
            hd_record_rpg_gain(delta as i32, 0);
        }
        with_vitals(|v| v.experience = new_exp as i32);
        with_gui_panel(|p| p.update_skltab = 1);
    }
}

pub fn sv_exp_used(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let val = unsafe { read_u32(buf, 1) as i32 };
    with_vitals(|v| v.experience_used = val);
    with_gui_panel(|p| p.update_skltab = 1);
}

pub fn sv_mil_exp(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let val = unsafe { read_u32(buf, 1) as i32 };
    with_vitals(|v| v.mil_exp = val);
}

pub fn sv_cycles(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let c = unsafe { read_u32(buf, 1) as i32 };
    SYNC.with_borrow_mut(|s| {
        s.server_cycles = (s.server_cycles as f64 * 0.99 + c as f64 * 0.01) as i32;
    });
}

pub fn sv_lookinv(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        LOOK.with_borrow_mut(|l| {
            l.sprite = read_u32(buf, 1) as i32;
            l.c1 = read_u32(buf, 5) as i32;
            l.c2 = read_u32(buf, 9) as i32;
            l.c3 = read_u32(buf, 13) as i32;
            for (n, slot) in l.inv.iter_mut().enumerate() {
                *slot = read_u32(buf, 17 + n * 4) as i32;
            }
        });
        with_gui_panel(|p| p.show_look = 1);
    }
}

pub fn sv_logindone() {
    NET.with_borrow_mut(|n| n.login_done = 1);
    bzero_client(1);
    crate::gui::tooltip::clear_hover();
}

#[inline]
unsafe fn copy_raw_nul(dst: *mut u8, cap: usize, src: &[u8]) {
    if dst.is_null() || cap == 0 {
        return;
    }
    let n = src.len().min(cap - 1);
    std::ptr::copy_nonoverlapping(src.as_ptr(), dst, n);
    *dst.add(n) = 0;
}

pub fn sv_act(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let act = read_u16(buf, 1);
        let ax = read_u16(buf, 3);
        let ay = read_u16(buf, 5);
        with_player_state(|p| {
            p.act = act;
            p.actx = ax;
            p.acty = ay;
        });
        if act != 0 {
            POPUP_STATE.with_borrow_mut(|p| p.teleporter = 0);
        }
    }
}

pub fn sv_text(buf: *const u8) -> i32 {
    if buf.is_null() {
        return 3;
    }
    unsafe {
        let len = read_u16(buf, 1) as usize;
        if len < 1000 {
            let line = std::slice::from_raw_parts(buf.add(3), len);
            if len > 0 && line[0] == b'#' {
                let tag = line.get(1).copied().unwrap_or(0);
                if tag == b'A' {
                    crate::hd_set_is_admin(line.get(2) == Some(&b'1'));
                } else if tag == b'L' {
                    crate::hd_set_auto_loot_enabled(line.get(2) == Some(&b'1'));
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
                    // Tutorial popups disabled
                    POPUP_STATE.with_borrow_mut(|p| p.show_tutor = 0);
                } else {
                    let payload = if len >= 2 { &line[2..] } else { &[] };
                    match tag {
                        b'1' => LOOK.with_borrow_mut(|l| {
                            copy_raw_nul(l.name.as_mut_ptr(), 80, payload);
                        }),
                        b'2' => LOOK.with_borrow_mut(|l| {
                            copy_raw_nul(l.desc.as_mut_ptr(), 1024, payload);
                        }),
                        b'3' => WORLD.with_borrow_mut(|w| {
                            copy_raw_nul(w.pent_str[0].as_mut_ptr(), 80, payload);
                            for row in w.pent_str.iter_mut().skip(1) {
                                row[0] = 0;
                            }
                        }),
                        b'4'..=b'9' => WORLD.with_borrow_mut(|w| {
                            let idx = (tag - b'3') as usize;
                            copy_raw_nul(w.pent_str[idx].as_mut_ptr(), 80, payload);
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
                        spawn_popup("BOSS DEFEATED!", 255, 215, 70, cx - 55, cy - 28);
                        hd_trigger_shake(0.45);
                    } else if clean.starts_with("AMBUSH!") {
                        spawn_popup("AMBUSH!", 255, 175, 65, cx - 32, cy - 16);
                        hd_trigger_shake(0.28);
                    } else if clean.starts_with("CRITICAL!") {
                        spawn_popup("CRITICAL!", 255, 230, 85, cx - 34, cy - 16);
                    } else if clean.starts_with("Promoted!") {
                        spawn_popup("RANK PROMOTED!", 140, 240, 255, cx - 56, cy - 24);
                    } else if clean.starts_with("Auto-Loot ENABLED") {
                        crate::hd_set_auto_loot_enabled(true);
                    } else if clean.starts_with("Auto-Loot DISABLED") {
                        crate::hd_set_auto_loot_enabled(false);
                    } else if clean.contains("Auto-Loot: ON") {
                        crate::hd_set_auto_loot_enabled(true);
                    } else if clean.contains("Auto-Loot: OFF") {
                        crate::hd_set_auto_loot_enabled(false);
                    }
                    if crate::display::text::dd_text_init_done() != 0 {
                        crate::display::text::dd_add_text_bytes(line);
                    }
                }
            }
        }
        len as i32 + 3
    }
}

pub fn sv_conname(buf: *const u8) -> i32 {
    if buf.is_null() {
        return 2;
    }
    unsafe {
        let len = *buf.add(1) as usize;
        if len < 80 {
            let src = std::slice::from_raw_parts(buf.add(2), len);
            CON.with_borrow_mut(|c| copy_raw_nul(c.name.as_mut_ptr(), 80, src));
        }
        len as i32 + 2
    }
}

pub fn sv_exit(buf: *const u8) -> i32 {
    if buf.is_null() {
        return 2;
    }
    unsafe {
        let len = *buf.add(1) as usize;
        if len <= 200 {
            let src = std::slice::from_raw_parts(buf.add(2), len);
            let mut nul = Vec::with_capacity(len + 1);
            nul.extend_from_slice(src);
            nul.push(0);
            crate::log_addline!("Server demands exit: {}", String::from_utf8_lossy(src));
        }
        NET.with_borrow_mut(|n| n.kicked_out = 1);
        len as i32 + 2
    }
}

pub fn sv_special(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let ty = read_u32(buf, 1);
        let opt1 = read_u32(buf, 5) as i32;
        let opt2 = read_u32(buf, 9) as i32;
        if ty == 0 {
            let tick = SYNC.with_borrow(|s| s.tick);
            with_player_state(|p| {
                p.display_gfx = opt1;
                p.display_time = tick;
            });
        } else if ty < 1000 {
            play_pak_sound(ty as i32, opt1, opt2);
        }
    }
}

pub fn sv_teleport(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        WORLD.with_borrow_mut(|w| {
            for (n, slot) in w.may_teleport.iter_mut().enumerate().take(64 + 32) {
                let byte = *buf.add(n / 8 + 1);
                let bit = 1u8 << (n & 7);
                *slot = if (byte & bit) != 0 { 1 } else { 0 };
            }
        });
        POPUP_STATE.with_borrow_mut(|p| p.teleporter = 1);
        SYNC.with_borrow_mut(|s| s.newmirror = s.mirror);
    }
}

pub fn sv_prof(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        WORLD.with_borrow_mut(|w| {
            let mut cnt = 0i32;
            for n in 0..P_MAX {
                let v = *buf.add(n + 1) as i32;
                w.value[1][n + V_PROFBASE] = v;
                cnt += v;
            }
            w.value[0][V_PROFESSION] = cnt;
        });
        with_gui_panel(|p| p.update_skltab = 1);
    }
}

pub fn sv_questlog(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let qsize = std::mem::size_of::<[CQuest; MAXQUEST]>();
        let ssize = std::mem::size_of::<CShrinePpd>();
        WORLD.with_borrow_mut(|w| {
            std::ptr::copy_nonoverlapping(buf.add(1), w.quest.as_mut_ptr() as *mut u8, qsize);
            std::ptr::copy_nonoverlapping(
                buf.add(1 + qsize),
                &mut w.shrine as *mut CShrinePpd as *mut u8,
                ssize,
            );
        });
    }
}

#[inline]
const fn ipv4(a: u32, b: u32, c: u32, d: u32) -> u32 {
    (a << 24) | (b << 16) | (c << 8) | d
}

pub fn sv_server(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let port = read_u16(buf, 5);
        let base_server = NET.with_borrow_mut(|n| {
            n.change_area = 1;
            n.target_port = port;
            n.base_server as u32
        });
        if (5556..=5599).contains(&port) {
            sound_set_area_music(port - 5555);
        }
        let server_id = read_u32(buf, 1).wrapping_sub(ipv4(212, 202, 240, 67));
        let translated = base_server.wrapping_add(server_id);
        crate::log_note!(
            "serverID={}, would translate to: {}.{}.{}.{}",
            server_id as i32,
            (translated >> 24) & 255,
            (translated >> 16) & 255,
            (translated >> 8) & 255,
            translated & 255,
        );
    }
}

pub fn sv_companion(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    let slice = unsafe { std::slice::from_raw_parts(buf, 20) };
    crate::hd_set_companion_packet(slice);
}

#[cfg(test)]
#[path = "server_state_tests.rs"]
mod tests;
