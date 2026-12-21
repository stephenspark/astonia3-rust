//! RNG, file I/O, validation helpers, and `conflict.dat`/`vendor.dat` options persistence.
//! Direct replacement for the utility helpers previously in `Astonia_3_Client/moac/main.c`.

use crate::hd_launcher_load_prefs;
use crate::display::window::{DD_CFG};
use crate::app::{APP};
use crate::net::NET;
use std::ffi::c_char;
use std::fs::File;
use std::io::{Read, Write};

const RAND_MAX: i64 = 0x7FFF;

extern "C" {
    fn srand(seed: u32);
    fn rand() -> i32;
}

/// Monotonic millisecond counter replacing Win32 `GetTickCount()` on all platforms.
pub fn ticks_ms() -> u32 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u32
}

pub fn unix_time() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn c_rand() -> i32 {
    unsafe { rand() }
}

// --- RNG ---

pub fn rrandomize() {
    unsafe {
        srand(unix_time() as u32);
    }
}

pub fn rrand(range: i32) -> i32 {
    unsafe {
        let r = rand() as i64;
        ((range as i64 * r) / (RAND_MAX + 1)) as i32
    }
}

// --- Network init stubs (`net.rs` uses pure Rust `std::net::TcpStream`) ---

pub fn net_init() -> i32 {
    0
}

pub fn net_exit() -> i32 {
    0
}

// --- Misc helpers ---

pub fn validate_intra(ip: u32) -> u32 {
    if (ip & 0xff00_0000) == 0x7f00_0000
        || (ip & 0xff00_0000) == 0x0a00_0000
        || (ip & 0xffff_0000) == 0xac10_0000
        || (ip & 0xffff_0000) == 0xc0a8_0000
    {
        ip
    } else {
        0
    }
}

// --- Options persistence (`conflict.dat` + `vendor.dat` + `astonia_launcher.ini`) ---

#[inline]
fn write_i32(f: &mut File, v: i32) {
    let _ = f.write_all(&v.to_le_bytes());
}

#[inline]
fn read_i32(f: &mut File, dst: &mut i32) {
    let mut b = [0u8; 4];
    if f.read_exact(&mut b).is_ok() {
        *dst = i32::from_le_bytes(b);
    }
}

pub fn save_options() {
    unsafe {
        let Ok(mut f) = File::create("conflict.dat") else {
            return;
        };
        write_i32(&mut f, DD_CFG.usealpha);
        write_i32(&mut f, DD_CFG.usesysmem);
        write_i32(&mut f, DD_CFG.maxtile);
        let _ = f.write_all(&*(&raw const crate::net::PLAYER_STATE.username));
        if APP.save_pwd != 0 {
            let _ = f.write_all(&*(&raw const crate::net::PLAYER_STATE.password));
        } else {
            let _ = f.write_all(&[0u8; 16]);
        }
        write_i32(&mut f, APP.save_pwd);
        write_i32(&mut f, APP.opt_res);
        write_i32(&mut f, APP.reduce_light);
        write_i32(&mut f, APP.reduce_anim);
        write_i32(&mut f, APP.shade_walls);
        write_i32(&mut f, APP.shade_floor);
        write_i32(&mut f, APP.largetext);
        write_i32(&mut f, APP.enable_sound);
        let _ = f.write_all(&*(&raw const APP.user_keys));
        write_i32(&mut f, NET.backup_server);
        write_i32(&mut f, DD_CFG.newlight);
    }
}

pub fn load_options() {
    unsafe {
        if let Ok(mut vf) = File::open("APP.vendor.dat") {
            let mut s = String::new();
            if vf.read_to_string(&mut s).is_ok() {
                APP.vendor = s.trim().parse::<i32>().unwrap_or(0);
            }
        }

        // Enforce modern engine quality defaults
        DD_CFG.usealpha = 1;
        APP.reduce_light = 0;
        APP.reduce_anim = 0;
        APP.shade_walls = 1;
        APP.shade_floor = 1;
        APP.largetext = 0;
        DD_CFG.newlight = 1;

        if let Ok(mut f) = File::open("conflict.dat") {
            let mut v = 0i32;
            read_i32(&mut f, &mut v); DD_CFG.usealpha = v;
            read_i32(&mut f, &mut v); DD_CFG.usesysmem = v;
            read_i32(&mut f, &mut v); DD_CFG.maxtile = v;
            let _ = f.read_exact(&mut *(&raw mut crate::net::PLAYER_STATE.username));
            let _ = f.read_exact(&mut *(&raw mut crate::net::PLAYER_STATE.password));
            read_i32(&mut f, &mut v); APP.save_pwd = v;
            read_i32(&mut f, &mut v); APP.opt_res = v;
            read_i32(&mut f, &mut v); APP.reduce_light = v;
            read_i32(&mut f, &mut v); APP.reduce_anim = v;
            read_i32(&mut f, &mut v); APP.shade_walls = v;
            read_i32(&mut f, &mut v); APP.shade_floor = v;
            read_i32(&mut f, &mut v); APP.largetext = v;
            read_i32(&mut f, &mut v); APP.enable_sound = v;
            let _ = f.read_exact(&mut *(&raw mut APP.user_keys));
            read_i32(&mut f, &mut v); NET.backup_server = 0;
            read_i32(&mut f, &mut v); DD_CFG.newlight = v;

            DD_CFG.usealpha = 1;
            APP.reduce_light = 0;
            APP.reduce_anim = 0;
            APP.shade_walls = 1;
            APP.shade_floor = 1;
            APP.largetext = 0;
            DD_CFG.newlight = 1;
        }

        hd_launcher_load_prefs(
            (*(&raw mut crate::net::PLAYER_STATE.username)).as_mut_ptr() as *mut c_char,
            40,
            (*(&raw mut crate::net::PLAYER_STATE.password)).as_mut_ptr() as *mut c_char,
            16,
            (*(&raw mut APP.launcher_server)).as_mut_ptr() as *mut c_char,
            80,
            &raw mut DD_CFG.windowed,
            &raw mut crate::RENDER_CFG.widescreen,
            &raw mut APP.enable_sound,
            &raw mut APP.save_pwd,
        );
    }
}
