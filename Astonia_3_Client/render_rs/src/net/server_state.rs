//! Server-to-client scalar state packet handlers (`sv_*`).
//! Direct ABI-compatible port of the scalar state handlers in `Astonia_3_Client/moac/client.c`.

use crate::audio::play_pak_sound;
use crate::gui::popups::POPUP_STATE;
use crate::gui::state::GUI_PANEL;
use crate::net::{bzero_client, CON, LOOK, NET, PLAYER_STATE, SYNC, VITALS, WORLD};
use std::ffi::CString;

use crate::audio::sound_set_area_music;
use crate::questlog::{CQuest, CShrinePpd};
use crate::skill::{P_MAX, V_MAX, V_PROFBASE};
use crate::{hd_record_rpg_gain, hd_spawn_popup, hd_trigger_shake, RENDER_CFG};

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
            WORLD.value[nr as usize][n] = read_i16(buf, 2);
        }
        GUI_PANEL.update_skltab = 1;
    }
}

pub fn sv_sethp(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let new_hp = read_i16(buf, 1);
        if VITALS.hp > 0 && new_hp != VITALS.hp {
            let diff = new_hp - VITALS.hp;
            let px = 400 + RENDER_CFG.widescreen_dx / 2;
            let py = 252 + RENDER_CFG.widescreen_dy / 2;
            if diff < 0 {
                spawn_popup(&format!("{diff} HP"), 255, 90, 90, px, py);
                if diff <= -4 {
                    hd_trigger_shake(if diff <= -25 { 6.0 } else { 3.0 });
                }
            } else if diff >= 5 {
                spawn_popup(&format!("+{diff} HP"), 100, 255, 130, px, py);
            }
        }
        VITALS.hp = new_hp;
    }
}

pub fn sv_endurance(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { VITALS.endurance = read_i16(buf, 1) };
}

pub fn sv_lifeshield(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { VITALS.lifeshield = read_i16(buf, 1) };
}

pub fn sv_setmana(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { VITALS.mana = read_i16(buf, 1) };
}

pub fn sv_setrage(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { VITALS.rage = read_i16(buf, 1) };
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
        WORLD.item[n] = read_u32(buf, 2) as i32;
        WORLD.item_flags[n] = read_u32(buf, 6) as i32;
        crate::gui::tooltip::invalidate_inv(n);
    }
}

pub fn sv_setorigin(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        PLAYER_STATE.originx = read_u16(buf, 1);
        PLAYER_STATE.originy = read_u16(buf, 3);
    }
}

pub fn sv_settick(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { SYNC.tick = read_u32(buf, 1) as i32 };
}

pub fn sv_tickrate(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let hz = (*buf.add(1) as i32).clamp(12, 120);
        SYNC.tickrate = hz;
    }
}

pub fn sv_mirror(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let m = read_u32(buf, 1) as i32;
        SYNC.mirror = m;
        SYNC.newmirror = m;
    }
}

pub fn sv_realtime(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { SYNC.realtime = read_u32(buf, 1) as i32 };
}

pub fn sv_speedmode(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { PLAYER_STATE.pspeed = *buf.add(1) as i32 };
}

pub fn sv_fightmode(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { PLAYER_STATE.pcombat = *buf.add(1) as i32 };
}

pub fn sv_setcitem(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        PLAYER_STATE.csprite = read_u32(buf, 1);
        PLAYER_STATE.cflags = read_u32(buf, 5);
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
        CON.items[nr] = read_u32(buf, 2) as i32;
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
        CON.price[nr] = read_u32(buf, 2) as i32;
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
        CON.itemprice[nr] = read_u32(buf, 2) as i32;
    }
}

pub fn sv_cprice(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { CON.cprice = read_u32(buf, 1) as i32 };
}

pub fn sv_gold(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let new_gold = read_u32(buf, 1);
        let old_gold = VITALS.gold as u32;
        if old_gold > 0 && new_gold > old_gold {
            let delta = new_gold - old_gold;
            spawn_popup(
                &format!("+{delta}g"),
                255,
                215,
                70,
                400 + RENDER_CFG.widescreen_dx / 2,
                235 + RENDER_CFG.widescreen_dy / 2,
            );
            hd_record_rpg_gain(0, delta as i32);
        }
        VITALS.gold = new_gold as i32;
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
        CON.cnt = nr as i32;
    }
}

pub fn sv_contype(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { CON.kind = *buf.add(1) as i32 };
}

pub fn sv_exp(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let new_exp = read_u32(buf, 1);
        let old_exp = VITALS.experience as u32;
        if old_exp > 0 && new_exp > old_exp {
            let delta = new_exp - old_exp;
            spawn_popup(
                &format!("+{delta} XP"),
                110,
                235,
                255,
                400 + RENDER_CFG.widescreen_dx / 2,
                218 + RENDER_CFG.widescreen_dy / 2,
            );
            hd_record_rpg_gain(delta as i32, 0);
        }
        VITALS.experience = new_exp as i32;
        GUI_PANEL.update_skltab = 1;
    }
}

pub fn sv_exp_used(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        VITALS.experience_used = read_u32(buf, 1) as i32;
        GUI_PANEL.update_skltab = 1;
    }
}

pub fn sv_mil_exp(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { VITALS.mil_exp = read_u32(buf, 1) as i32 };
}

pub fn sv_cycles(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let c = read_u32(buf, 1) as i32;
        SYNC.server_cycles = (SYNC.server_cycles as f64 * 0.99 + c as f64 * 0.01) as i32;
    }
}

pub fn sv_lookinv(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        LOOK.sprite = read_u32(buf, 1) as i32;
        LOOK.c1 = read_u32(buf, 5) as i32;
        LOOK.c2 = read_u32(buf, 9) as i32;
        LOOK.c3 = read_u32(buf, 13) as i32;
        let linv = &mut *(&raw mut LOOK.inv);
        for (n, slot) in linv.iter_mut().enumerate() {
            *slot = read_u32(buf, 17 + n * 4) as i32;
        }
        GUI_PANEL.show_look = 1;
    }
}

pub fn sv_logindone() {
    unsafe {
        NET.login_done = 1;
        bzero_client(1);
        crate::gui::tooltip::clear_hover();
    }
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
        PLAYER_STATE.act = read_u16(buf, 1);
        PLAYER_STATE.actx = read_u16(buf, 3);
        PLAYER_STATE.acty = read_u16(buf, 5);
        if PLAYER_STATE.act != 0 {
            POPUP_STATE.teleporter = 0;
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
                if !tag.is_ascii_digit() {
                    // Tutorial popups disabled
                    POPUP_STATE.show_tutor = 0;
                } else {
                    let payload = if len >= 2 { &line[2..] } else { &[] };
                    match tag {
                        b'1' => copy_raw_nul(&raw mut LOOK.name as *mut u8, 80, payload),
                        b'2' => copy_raw_nul(&raw mut LOOK.desc as *mut u8, 1024, payload),
                        b'3' => {
                            copy_raw_nul(&raw mut WORLD.pent_str[0] as *mut u8, 80, payload);
                            let pent = &mut *(&raw mut WORLD.pent_str);
                            for row in pent.iter_mut().skip(1) {
                                row[0] = 0;
                            }
                        }
                        b'4'..=b'9' => {
                            let idx = (tag - b'3') as usize;
                            copy_raw_nul(&raw mut WORLD.pent_str[idx] as *mut u8, 80, payload);
                        }
                        _ => {}
                    }
                }
            } else {
                // Pass raw Latin-1 bytes directly so 0xB0 (DDT_BYTE) color escapes are preserved.
                if !crate::gui::tooltip::intercept_sv_text(line)
                    && crate::display::text::dd_text_init_done() != 0
                {
                    crate::display::text::dd_add_text_bytes(line);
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
            copy_raw_nul(&raw mut CON.name as *mut u8, 80, src);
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
        NET.kicked_out = 1;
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
            PLAYER_STATE.display_gfx = opt1;
            PLAYER_STATE.display_time = SYNC.tick;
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
        let tele = &mut *(&raw mut WORLD.may_teleport);
        for (n, slot) in tele.iter_mut().enumerate().take(64 + 32) {
            let byte = *buf.add(n / 8 + 1);
            let bit = 1u8 << (n & 7);
            *slot = if (byte & bit) != 0 { 1 } else { 0 };
        }
        POPUP_STATE.teleporter = 1;
        SYNC.newmirror = SYNC.mirror;
    }
}

pub fn sv_prof(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let mut cnt = 0i32;
        for n in 0..P_MAX {
            let v = *buf.add(n + 1) as i32;
            WORLD.value[1][n + V_PROFBASE] = v;
            cnt += v;
        }
        WORLD.value[0][V_PROFESSION] = cnt;
        GUI_PANEL.update_skltab = 1;
    }
}

pub fn sv_questlog(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let qsize = std::mem::size_of::<[CQuest; MAXQUEST]>();
        let ssize = std::mem::size_of::<CShrinePpd>();
        std::ptr::copy_nonoverlapping(buf.add(1), &raw mut WORLD.quest as *mut u8, qsize);
        std::ptr::copy_nonoverlapping(buf.add(1 + qsize), &raw mut WORLD.shrine as *mut u8, ssize);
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
        NET.change_area = 1;
        let port = read_u16(buf, 5);
        NET.target_port = port;
        if (5556..=5599).contains(&port) {
            sound_set_area_music(port - 5555);
        }
        let server_id = read_u32(buf, 1).wrapping_sub(ipv4(212, 202, 240, 67));
        let translated = (NET.base_server as u32).wrapping_add(server_id);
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
