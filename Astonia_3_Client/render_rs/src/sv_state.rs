//! Server-to-client scalar state packet handlers (`sv_*`).
//! Direct ABI-compatible port of the scalar state handlers in `Astonia_3_Client/moac/client.c`.

use std::ffi::CString;

use crate::audio::sound_set_area_music;
use crate::questlog::{CQuest, CShrinePpd};
use crate::skill::{P_MAX, V_MAX, V_PROFBASE};
use crate::{
    hd_record_rpg_gain, hd_spawn_popup, hd_trigger_shake, hd_widescreen_dx, hd_widescreen_dy,
};

const V_PROFESSION: usize = 42;
const INVENTORYSIZE: usize = 110;
const CONTAINERSIZE: usize = 110;
const MAXQUEST: usize = 100;

extern "C" {
    static mut value: [[i32; V_MAX]; 2];
    static mut update_skltab: i32;
    static mut hp: i32;
    static mut endurance: i32;
    static mut lifeshield: i32;
    static mut mana: i32;
    static mut rage: i32;
    static mut item: [i32; INVENTORYSIZE];
    static mut item_flags: [i32; INVENTORYSIZE];
    static mut originx: i32;
    static mut originy: i32;
    static mut tick: i32;
    static mut mirror: i32;
    static mut newmirror: i32;
    static mut realtime: i32;
    static mut pspeed: i32;
    static mut pcombat: i32;
    static mut csprite: u32;
    static mut cflags: u32;
    static mut container: [i32; CONTAINERSIZE];
    static mut price: [i32; CONTAINERSIZE];
    static mut itemprice: [i32; CONTAINERSIZE];
    static mut cprice: i32;
    static mut gold: i32;
    static mut con_cnt: i32;
    static mut con_type: i32;
    static mut experience: i32;
    static mut experience_used: i32;
    static mut mil_exp: i32;
    static mut server_cycles: i32;
    static mut looksprite: i32;
    static mut lookc1: i32;
    static mut lookc2: i32;
    static mut lookc3: i32;
    static mut lookinv: [i32; 12];
    static mut show_look: i32;
    static mut login_done: i32;
    static mut act: i32;
    static mut actx: i32;
    static mut acty: i32;
    static mut teleporter: i32;
    static mut show_tutor: i32;
    static mut look_name: [u8; 80];
    static mut look_desc: [u8; 1024];
    static mut pent_str: [[u8; 80]; 7];
    static mut con_name: [u8; 80];
    static mut kicked_out: i32;
    static mut display_gfx: i32;
    static mut display_time: i32;
    static mut may_teleport: [i32; 64 + 32];
    static mut quest: [CQuest; MAXQUEST];
    static mut shrine: CShrinePpd;
    static mut change_area: i32;
    static mut developer_server: i32;
    static mut backup_server: i32;
    static mut target_server: i32;
    static mut target_port: i32;
    static base_server: i32;

    fn bzero_client(part: i32);
    fn play_pak_sound(nr: i32, opt1: i32, opt2: i32);
}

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
    u32::from_le_bytes([
        *buf.add(off),
        *buf.add(off + 1),
        *buf.add(off + 2),
        *buf.add(off + 3),
    ])
}

#[inline]
unsafe fn spawn_popup(text: &str, r: u8, g: u8, b: u8, x: i32, y: i32) {
    if let Ok(cs) = CString::new(text) {
        hd_spawn_popup(cs.as_ptr(), r, g, b, x, y);
    }
}

#[no_mangle]
pub extern "C" fn sv_setval(buf: *const u8, nr: i32) {
    if buf.is_null() || !(0..=1).contains(&nr) {
        return;
    }
    unsafe {
        let n = *buf.add(1) as usize;
        if n >= V_MAX {
            return;
        }
        if !(nr == 0 && n == V_PROFESSION) {
            value[nr as usize][n] = read_i16(buf, 2);
        }
        update_skltab = 1;
    }
}

#[no_mangle]
pub extern "C" fn sv_sethp(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let new_hp = read_i16(buf, 1);
        if hp > 0 && new_hp != hp {
            let diff = new_hp - hp;
            let px = 400 + hd_widescreen_dx / 2;
            let py = 252 + hd_widescreen_dy / 2;
            if diff < 0 {
                spawn_popup(&format!("{} HP", diff), 255, 90, 90, px, py);
                if diff <= -4 {
                    hd_trigger_shake(if diff <= -25 { 6.0 } else { 3.0 });
                }
            } else if diff >= 5 {
                spawn_popup(&format!("+{} HP", diff), 100, 255, 130, px, py);
            }
        }
        hp = new_hp;
    }
}

#[no_mangle]
pub extern "C" fn sv_endurance(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { endurance = read_i16(buf, 1) };
}

#[no_mangle]
pub extern "C" fn sv_lifeshield(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { lifeshield = read_i16(buf, 1) };
}

#[no_mangle]
pub extern "C" fn sv_setmana(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { mana = read_i16(buf, 1) };
}

#[no_mangle]
pub extern "C" fn sv_setrage(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { rage = read_i16(buf, 1) };
}

#[no_mangle]
pub extern "C" fn sv_setitem(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let n = *buf.add(1) as usize;
        if n >= INVENTORYSIZE {
            return;
        }
        item[n] = read_u32(buf, 2) as i32;
        item_flags[n] = read_u32(buf, 6) as i32;
    }
}

#[no_mangle]
pub extern "C" fn sv_setorigin(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        originx = read_u16(buf, 1);
        originy = read_u16(buf, 3);
    }
}

#[no_mangle]
pub extern "C" fn sv_settick(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { tick = read_u32(buf, 1) as i32 };
}

#[no_mangle]
pub extern "C" fn sv_mirror(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let m = read_u32(buf, 1) as i32;
        mirror = m;
        newmirror = m;
    }
}

#[no_mangle]
pub extern "C" fn sv_realtime(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { realtime = read_u32(buf, 1) as i32 };
}

#[no_mangle]
pub extern "C" fn sv_speedmode(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { pspeed = *buf.add(1) as i32 };
}

#[no_mangle]
pub extern "C" fn sv_fightmode(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { pcombat = *buf.add(1) as i32 };
}

#[no_mangle]
pub extern "C" fn sv_setcitem(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        csprite = read_u32(buf, 1);
        cflags = read_u32(buf, 5);
    }
}

#[no_mangle]
pub extern "C" fn sv_container(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let nr = *buf.add(1) as usize;
        if nr >= CONTAINERSIZE {
            eprintln!("illegal nr {} in sv_container!", nr);
            std::process::exit(-1);
        }
        container[nr] = read_u32(buf, 2) as i32;
    }
}

#[no_mangle]
pub extern "C" fn sv_price(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let nr = *buf.add(1) as usize;
        if nr >= CONTAINERSIZE {
            eprintln!("illegal nr {} in sv_price!", nr);
            std::process::exit(-1);
        }
        price[nr] = read_u32(buf, 2) as i32;
    }
}

#[no_mangle]
pub extern "C" fn sv_itemprice(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let nr = *buf.add(1) as usize;
        if nr >= CONTAINERSIZE {
            eprintln!("illegal nr {} in sv_itemprice!", nr);
            std::process::exit(-1);
        }
        itemprice[nr] = read_u32(buf, 2) as i32;
    }
}

#[no_mangle]
pub extern "C" fn sv_cprice(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { cprice = read_u32(buf, 1) as i32 };
}

#[no_mangle]
pub extern "C" fn sv_gold(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let new_gold = read_u32(buf, 1);
        let old_gold = gold as u32;
        if old_gold > 0 && new_gold > old_gold {
            let delta = new_gold - old_gold;
            spawn_popup(
                &format!("+{}g", delta),
                255,
                215,
                70,
                400 + hd_widescreen_dx / 2,
                235 + hd_widescreen_dy / 2,
            );
            hd_record_rpg_gain(0, delta as i32);
        }
        gold = new_gold as i32;
    }
}

#[no_mangle]
pub extern "C" fn sv_concnt(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let nr = *buf.add(1) as usize;
        if nr > CONTAINERSIZE {
            eprintln!("illegal nr {} in sv_contcnt!", nr);
            std::process::exit(-1);
        }
        con_cnt = nr as i32;
    }
}

#[no_mangle]
pub extern "C" fn sv_contype(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { con_type = *buf.add(1) as i32 };
}

#[no_mangle]
pub extern "C" fn sv_exp(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let new_exp = read_u32(buf, 1);
        let old_exp = experience as u32;
        if old_exp > 0 && new_exp > old_exp {
            let delta = new_exp - old_exp;
            spawn_popup(
                &format!("+{} XP", delta),
                110,
                235,
                255,
                400 + hd_widescreen_dx / 2,
                218 + hd_widescreen_dy / 2,
            );
            hd_record_rpg_gain(delta as i32, 0);
        }
        experience = new_exp as i32;
        update_skltab = 1;
    }
}

#[no_mangle]
pub extern "C" fn sv_exp_used(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        experience_used = read_u32(buf, 1) as i32;
        update_skltab = 1;
    }
}

#[no_mangle]
pub extern "C" fn sv_mil_exp(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe { mil_exp = read_u32(buf, 1) as i32 };
}

#[no_mangle]
pub extern "C" fn sv_cycles(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let c = read_u32(buf, 1) as i32;
        server_cycles = (server_cycles as f64 * 0.99 + c as f64 * 0.01) as i32;
    }
}

#[no_mangle]
pub extern "C" fn sv_lookinv(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        looksprite = read_u32(buf, 1) as i32;
        lookc1 = read_u32(buf, 5) as i32;
        lookc2 = read_u32(buf, 9) as i32;
        lookc3 = read_u32(buf, 13) as i32;
        for n in 0..12 {
            lookinv[n] = read_u32(buf, 17 + n * 4) as i32;
        }
        show_look = 1;
    }
}

#[no_mangle]
pub extern "C" fn sv_logindone() {
    unsafe {
        login_done = 1;
        bzero_client(1);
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

#[no_mangle]
pub extern "C" fn sv_act(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        act = read_u16(buf, 1);
        actx = read_u16(buf, 3);
        acty = read_u16(buf, 5);
        if act != 0 {
            teleporter = 0;
        }
    }
}

#[no_mangle]
pub extern "C" fn sv_text(buf: *const u8) -> i32 {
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
                    show_tutor = 0;
                } else {
                    let payload = if len >= 2 { &line[2..] } else { &[] };
                    match tag {
                        b'1' => copy_raw_nul(&raw mut look_name as *mut u8, 80, payload),
                        b'2' => copy_raw_nul(&raw mut look_desc as *mut u8, 1024, payload),
                        b'3' => {
                            copy_raw_nul(&raw mut pent_str[0] as *mut u8, 80, payload);
                            for i in 1..7 {
                                pent_str[i][0] = 0;
                            }
                        }
                        b'4'..=b'9' => {
                            let idx = (tag - b'3') as usize;
                            copy_raw_nul(&raw mut pent_str[idx] as *mut u8, 80, payload);
                        }
                        _ => {}
                    }
                }
            } else {
                let mut nul = Vec::with_capacity(len + 1);
                nul.extend_from_slice(line);
                nul.push(0);
                let raw_s = std::ffi::CStr::from_ptr(nul.as_ptr() as *const std::ffi::c_char);
                crate::log::addline_str(&raw_s.to_string_lossy());
            }
        }
        len as i32 + 3
    }
}

#[no_mangle]
pub extern "C" fn sv_conname(buf: *const u8) -> i32 {
    if buf.is_null() {
        return 2;
    }
    unsafe {
        let len = *buf.add(1) as usize;
        if len < 80 {
            let src = std::slice::from_raw_parts(buf.add(2), len);
            copy_raw_nul(&raw mut con_name as *mut u8, 80, src);
        }
        len as i32 + 2
    }
}

#[no_mangle]
pub extern "C" fn sv_exit(buf: *const u8) -> i32 {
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
        kicked_out = 1;
        len as i32 + 2
    }
}

#[no_mangle]
pub extern "C" fn sv_special(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let ty = read_u32(buf, 1);
        let opt1 = read_u32(buf, 5) as i32;
        let opt2 = read_u32(buf, 9) as i32;
        if ty == 0 {
            display_gfx = opt1;
            display_time = tick;
        } else if ty < 1000 {
            play_pak_sound(ty as i32, opt1, opt2);
        }
    }
}

#[no_mangle]
pub extern "C" fn sv_teleport(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        for n in 0..(64 + 32) {
            let byte = *buf.add(n / 8 + 1);
            let bit = 1u8 << (n & 7);
            may_teleport[n] = if (byte & bit) != 0 { 1 } else { 0 };
        }
        teleporter = 1;
        newmirror = mirror;
    }
}

#[no_mangle]
pub extern "C" fn sv_prof(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let mut cnt = 0i32;
        for n in 0..P_MAX {
            let v = *buf.add(n + 1) as i32;
            value[1][n + V_PROFBASE] = v;
            cnt += v;
        }
        value[0][V_PROFESSION] = cnt;
        update_skltab = 1;
    }
}

#[no_mangle]
pub extern "C" fn sv_questlog(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let qsize = std::mem::size_of::<[CQuest; MAXQUEST]>();
        let ssize = std::mem::size_of::<CShrinePpd>();
        std::ptr::copy_nonoverlapping(buf.add(1), &raw mut quest as *mut u8, qsize);
        std::ptr::copy_nonoverlapping(buf.add(1 + qsize), &raw mut shrine as *mut u8, ssize);
    }
}

#[inline]
const fn ipv4(a: u32, b: u32, c: u32, d: u32) -> u32 {
    (a << 24) | (b << 16) | (c << 8) | d
}

#[no_mangle]
pub extern "C" fn sv_server_old(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        change_area = 1;
        if developer_server == 0 {
            target_server = read_u32(buf, 1) as i32;
        }
        target_port = read_u16(buf, 5);

        let ts = target_server as u32;
        if backup_server == 0 {
            target_server = match ts {
                x if x == ipv4(212, 202, 240, 67) => ipv4(195, 90, 31, 34) as i32,
                x if x == ipv4(212, 202, 240, 68) => ipv4(195, 90, 31, 35) as i32,
                x if x == ipv4(212, 202, 240, 69) => ipv4(195, 90, 31, 36) as i32,
                x if x == ipv4(212, 202, 240, 70) => ipv4(195, 90, 31, 37) as i32,
                _ => target_server,
            };
        } else if backup_server == 1 {
            target_server = match ts {
                x if x == ipv4(212, 202, 240, 67) => ipv4(195, 50, 166, 1) as i32,
                x if x == ipv4(212, 202, 240, 68) => ipv4(195, 50, 166, 2) as i32,
                x if x == ipv4(212, 202, 240, 69) => ipv4(195, 50, 166, 3) as i32,
                x if x == ipv4(212, 202, 240, 70) => ipv4(195, 50, 166, 4) as i32,
                _ => target_server,
            };
        }
    }
}

#[no_mangle]
pub extern "C" fn sv_server(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        change_area = 1;
        let port = read_u16(buf, 5);
        target_port = port;
        if (5556..=5599).contains(&port) {
            sound_set_area_music(port - 5555);
        }
        let server_id = read_u32(buf, 1).wrapping_sub(ipv4(212, 202, 240, 67));
        let translated = (base_server as u32).wrapping_add(server_id);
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
