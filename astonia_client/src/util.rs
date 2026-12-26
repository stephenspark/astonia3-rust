//! RNG, file I/O, validation helpers, and `conflict.dat`/`vendor.dat` options persistence.
//! Direct replacement for the utility helpers previously in `Astonia_3_Client/moac/main.c`.

use crate::app::APP;
use crate::display::window::{dd_cfg, with_dd_cfg};
use crate::hd_launcher_load_prefs;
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
    let Ok(mut f) = File::create("conflict.dat") else {
        return;
    };
    let cfg = dd_cfg();
    write_i32(&mut f, cfg.usealpha);
    write_i32(&mut f, cfg.usesysmem);
    write_i32(&mut f, cfg.maxtile);
    let ps = crate::net::player_state();
    let _ = f.write_all(&ps.username);
    APP.with_borrow(|app| {
        // Never persist account passwords in plaintext on disk.
        let _ = f.write_all(&[0u8; 16]);
        write_i32(&mut f, app.save_pwd);
        write_i32(&mut f, app.opt_res);
        write_i32(&mut f, app.reduce_light);
        write_i32(&mut f, app.reduce_anim);
        write_i32(&mut f, app.shade_walls);
        write_i32(&mut f, app.shade_floor);
        write_i32(&mut f, app.largetext);
        write_i32(&mut f, app.enable_sound);
        let _ = f.write_all(&app.user_keys);
    });
    write_i32(&mut f, NET.with_borrow(|n| n.backup_server));
    write_i32(&mut f, dd_cfg().newlight);
}

pub fn load_options() {
    unsafe {
        APP.with_borrow_mut(|app| {
            if let Ok(mut vf) = File::open("vendor.dat") {
                let mut s = String::new();
                if vf.read_to_string(&mut s).is_ok() {
                    app.vendor = s.trim().parse::<i32>().unwrap_or(0);
                }
            }

            // Enforce modern engine quality defaults
            with_dd_cfg(|c| {
                c.usealpha = 1;
                c.newlight = 1;
            });
            app.reduce_light = 0;
            app.reduce_anim = 0;
            app.shade_walls = 1;
            app.shade_floor = 1;
            app.largetext = 0;

            if let Ok(mut f) = File::open("conflict.dat") {
                let mut v = 0i32;
                read_i32(&mut f, &mut v);
                with_dd_cfg(|c| c.usealpha = v);
                read_i32(&mut f, &mut v);
                with_dd_cfg(|c| c.usesysmem = v);
                read_i32(&mut f, &mut v);
                with_dd_cfg(|c| c.maxtile = v);
                crate::net::with_player_state(|p| {
                    let _ = f.read_exact(&mut p.username);
                    let mut ignored_pwd = [0u8; 16];
                    let _ = f.read_exact(&mut ignored_pwd);
                    p.password.fill(0);
                });
                read_i32(&mut f, &mut v);
                app.save_pwd = v;
                read_i32(&mut f, &mut v);
                app.opt_res = v;
                read_i32(&mut f, &mut v);
                app.reduce_light = v;
                read_i32(&mut f, &mut v);
                app.reduce_anim = v;
                read_i32(&mut f, &mut v);
                app.shade_walls = v;
                read_i32(&mut f, &mut v);
                app.shade_floor = v;
                read_i32(&mut f, &mut v);
                app.largetext = v;
                read_i32(&mut f, &mut v);
                app.enable_sound = v;
                let _ = f.read_exact(&mut app.user_keys);
                read_i32(&mut f, &mut v);
                NET.with_borrow_mut(|n| n.backup_server = 0);
                read_i32(&mut f, &mut v);
                with_dd_cfg(|c| {
                    c.newlight = v;
                    c.usealpha = 1;
                    c.newlight = 1;
                });
                app.reduce_light = 0;
                app.reduce_anim = 0;
                app.shade_walls = 1;
                app.shade_floor = 1;
                app.largetext = 0;
            }

            let mut ws = crate::render_cfg().widescreen;
            let mut windowed = dd_cfg().windowed;
            crate::net::with_player_state(|p| {
                hd_launcher_load_prefs(
                    p.username.as_mut_ptr() as *mut c_char,
                    40,
                    p.password.as_mut_ptr() as *mut c_char,
                    16,
                    app.launcher_server.as_mut_ptr() as *mut c_char,
                    80,
                    &mut windowed,
                    &mut ws,
                    &mut app.enable_sound,
                    &mut app.save_pwd,
                );
            });
            with_dd_cfg(|c| c.windowed = windowed);
            crate::with_render_cfg(|c| c.widescreen = ws);
        });
    }
}
