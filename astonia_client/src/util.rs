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

unsafe extern "C" {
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
    load_modern_settings();
}

/// Customizable Action-Keys keybindings stored in `astonia_settings.ini`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Keybinds {
    pub interact: i32,
    pub loot: i32,
    pub bag: i32,
    pub skills: i32,
    pub actions: i32,
    pub map: i32,
    pub quick1: i32,
    pub quick2: i32,
    pub quick3: i32,
    pub quick4: i32,
}

pub const KEYBIND_COUNT: usize = 10;
pub const KEYBIND_LABELS: [&str; KEYBIND_COUNT] = [
    "Interact",
    "Quick Loot",
    "Bag / Gear",
    "Skills",
    "Actions",
    "Zone Map",
    "Quick Slot 1",
    "Quick Slot 2",
    "Quick Slot 3",
    "Quick Slot 4",
];

impl Default for Keybinds {
    fn default() -> Self {
        Self::new()
    }
}

impl Keybinds {
    pub const fn new() -> Self {
        Self {
            interact: b'E' as i32,
            loot: b'G' as i32,
            bag: b'I' as i32,
            skills: b'K' as i32,
            actions: b'C' as i32,
            map: b'M' as i32,
            quick1: b'1' as i32,
            quick2: b'2' as i32,
            quick3: b'3' as i32,
            quick4: b'4' as i32,
        }
    }

    pub const fn get(&self, idx: usize) -> i32 {
        match idx {
            0 => self.interact,
            1 => self.loot,
            2 => self.bag,
            3 => self.skills,
            4 => self.actions,
            5 => self.map,
            6 => self.quick1,
            7 => self.quick2,
            8 => self.quick3,
            9 => self.quick4,
            _ => 0,
        }
    }

    /// Assign a new key to action slot `idx`, swapping with any other slot that already uses `vk`.
    pub fn set(&mut self, idx: usize, vk: i32) {
        if idx >= KEYBIND_COUNT || !is_rebindable_vk(vk) {
            return;
        }
        let prev = self.get(idx);
        for other in 0..KEYBIND_COUNT {
            if other != idx && self.get(other) == vk {
                self.set_raw(other, prev);
            }
        }
        self.set_raw(idx, vk);
    }

    fn set_raw(&mut self, idx: usize, vk: i32) {
        match idx {
            0 => self.interact = vk,
            1 => self.loot = vk,
            2 => self.bag = vk,
            3 => self.skills = vk,
            4 => self.actions = vk,
            5 => self.map = vk,
            6 => self.quick1 = vk,
            7 => self.quick2 = vk,
            8 => self.quick3 = vk,
            9 => self.quick4 = vk,
            _ => {}
        }
    }
}

/// Keys eligible for Action-Key remapping (A-Z, 0-9, Space, F1-F8).
pub fn is_rebindable_vk(vk: i32) -> bool {
    (b'A' as i32..=b'Z' as i32).contains(&vk)
        || (b'0' as i32..=b'9' as i32).contains(&vk)
        || vk == crate::platform::VK_SPACE
        || (crate::platform::VK_F1..=crate::platform::VK_F8).contains(&vk)
}

pub fn vk_display_name(vk: i32) -> String {
    if (b'A' as i32..=b'Z' as i32).contains(&vk) || (b'0' as i32..=b'9' as i32).contains(&vk) {
        return (vk as u8 as char).to_string();
    }
    if vk == crate::platform::VK_SPACE {
        return "Space".to_string();
    }
    if (crate::platform::VK_F1..=crate::platform::VK_F12).contains(&vk) {
        return format!("F{}", vk - crate::platform::VK_F1 + 1);
    }
    format!("#{vk}")
}

/// Persisted modern client preferences stored in `astonia_settings.ini`.
#[derive(Clone, Debug, PartialEq)]
pub struct ModernSettings {
    pub sfx_vol: i32,
    pub music_vol: i32,
    pub reverb_pct: i32,
    pub zoom: f32,
    pub shader_mode: i32,
    pub action_keys: i32,
    pub sprites_enabled: i32,
    pub interp_enabled: i32,
    pub show_fps: i32,
    pub widescreen: i32,
    pub view_scale: f32,
    pub show_minimap: bool,
    pub native_unit_bars: bool,
    pub rtgi_enabled: bool,
    pub sun_shadows: bool,
    pub water_fx: bool,
    pub water_reflections: bool,
    pub particles_enabled: bool,
    pub shadows_enabled: bool,
    pub distortion_fx: bool,
    pub audio_occlusion: bool,
    pub hdr_output: bool,
    pub weather_mode: u32,
    pub weather_intensity: f32,
    pub light_strength: f32,
    pub normal_strength: f32,
    pub fog_strength: f32,
    pub night_tint: f32,
    pub dof_strength: f32,
    pub bloom_intensity: f32,
    pub cas_sharpness: f32,
    pub keybinds: Keybinds,
}

impl Default for ModernSettings {
    fn default() -> Self {
        Self {
            sfx_vol: 100,
            music_vol: 55,
            reverb_pct: 45,
            zoom: 0.75,
            shader_mode: 2,
            action_keys: 1,
            sprites_enabled: 1,
            interp_enabled: 1,
            show_fps: 1,
            widescreen: 1,
            view_scale: 1.0,
            show_minimap: true,
            native_unit_bars: true,
            rtgi_enabled: true,
            sun_shadows: true,
            water_fx: true,
            water_reflections: true,
            particles_enabled: true,
            shadows_enabled: true,
            distortion_fx: true,
            audio_occlusion: true,
            hdr_output: false,
            weather_mode: 0,
            weather_intensity: 0.75,
            light_strength: 1.0,
            normal_strength: 0.62,
            fog_strength: 0.38,
            night_tint: 0.65,
            dof_strength: 0.48,
            bloom_intensity: 0.28,
            cas_sharpness: 0.48,
            keybinds: Keybinds::new(),
        }
    }
}

pub fn format_modern_settings(s: &ModernSettings) -> String {
    format!(
        "sfx_vol={}\nmusic_vol={}\nreverb_pct={}\nzoom={:.3}\nshader_mode={}\naction_keys={}\nsprites_enabled={}\ninterp_enabled={}\nshow_fps={}\nwidescreen={}\nview_scale={:.3}\nshow_minimap={}\nnative_unit_bars={}\nrtgi_enabled={}\nsun_shadows={}\nwater_fx={}\nwater_reflections={}\nparticles_enabled={}\nshadows_enabled={}\ndistortion_fx={}\naudio_occlusion={}\nhdr_output={}\nweather_mode={}\nweather_intensity={:.3}\nlight_strength={:.3}\nnormal_strength={:.3}\nfog_strength={:.3}\nnight_tint={:.3}\ndof_strength={:.3}\nbloom_intensity={:.3}\ncas_sharpness={:.3}\nkey_interact={}\nkey_loot={}\nkey_bag={}\nkey_skills={}\nkey_actions={}\nkey_map={}\nkey_quick1={}\nkey_quick2={}\nkey_quick3={}\nkey_quick4={}\n",
        s.sfx_vol.clamp(0, 100),
        s.music_vol.clamp(0, 100),
        s.reverb_pct.clamp(0, 100),
        s.zoom.clamp(0.75, 2.0),
        s.shader_mode.clamp(0, 2),
        if s.action_keys != 0 { 1 } else { 0 },
        if s.sprites_enabled != 0 { 1 } else { 0 },
        if s.interp_enabled != 0 { 1 } else { 0 },
        if s.show_fps != 0 { 1 } else { 0 },
        s.widescreen.clamp(0, 3),
        s.view_scale.clamp(1.0, 2.0),
        if s.show_minimap { 1 } else { 0 },
        if s.native_unit_bars { 1 } else { 0 },
        if s.rtgi_enabled { 1 } else { 0 },
        if s.sun_shadows { 1 } else { 0 },
        if s.water_fx { 1 } else { 0 },
        if s.water_reflections { 1 } else { 0 },
        if s.particles_enabled { 1 } else { 0 },
        if s.shadows_enabled { 1 } else { 0 },
        if s.distortion_fx { 1 } else { 0 },
        if s.audio_occlusion { 1 } else { 0 },
        if s.hdr_output { 1 } else { 0 },
        s.weather_mode.min(3),
        s.weather_intensity.clamp(0.0, 1.0),
        s.light_strength.clamp(0.0, 2.0),
        s.normal_strength.clamp(0.0, 1.0),
        s.fog_strength.clamp(0.0, 1.0),
        s.night_tint.clamp(0.0, 1.0),
        s.dof_strength.clamp(0.0, 1.0),
        s.bloom_intensity.clamp(0.0, 1.0),
        s.cas_sharpness.clamp(0.0, 1.0),
        s.keybinds.interact,
        s.keybinds.loot,
        s.keybinds.bag,
        s.keybinds.skills,
        s.keybinds.actions,
        s.keybinds.map,
        s.keybinds.quick1,
        s.keybinds.quick2,
        s.keybinds.quick3,
        s.keybinds.quick4,
    )
}

pub fn parse_modern_settings(text: &str) -> ModernSettings {
    let mut s = ModernSettings::default();
    for line in text.lines() {
        let line = line.trim();
        let Some((k, v)) = line.split_once('=') else { continue };
        let k = k.trim();
        let v = v.trim();
        match k {
            "sfx_vol" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.sfx_vol = n.clamp(0, 100);
                }
            }
            "music_vol" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.music_vol = n.clamp(0, 100);
                }
            }
            "reverb_pct" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.reverb_pct = n.clamp(0, 100);
                }
            }
            "zoom" => {
                if let Ok(n) = v.parse::<f32>()
                    && n.is_finite()
                {
                    s.zoom = n.clamp(0.75, 2.0);
                }
            }
            "shader_mode" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.shader_mode = n.clamp(0, 2);
                }
            }
            "action_keys" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.action_keys = if n != 0 { 1 } else { 0 };
                }
            }
            "sprites_enabled" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.sprites_enabled = if n != 0 { 1 } else { 0 };
                }
            }
            "interp_enabled" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.interp_enabled = if n != 0 { 1 } else { 0 };
                }
            }
            "show_fps" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.show_fps = if n != 0 { 1 } else { 0 };
                }
            }
            "widescreen" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.widescreen = n.clamp(0, 3);
                }
            }
            "view_scale" => {
                if let Ok(n) = v.parse::<f32>()
                    && n.is_finite()
                {
                    s.view_scale = n.clamp(1.0, 2.0);
                }
            }
            "show_minimap" => s.show_minimap = v != "0",
            "native_unit_bars" => s.native_unit_bars = v != "0",
            "rtgi_enabled" => s.rtgi_enabled = v != "0",
            "sun_shadows" => s.sun_shadows = v != "0",
            "water_fx" => s.water_fx = v != "0",
            "water_reflections" => s.water_reflections = v != "0",
            "particles_enabled" => s.particles_enabled = v != "0",
            "shadows_enabled" => s.shadows_enabled = v != "0",
            "distortion_fx" => s.distortion_fx = v != "0",
            "audio_occlusion" => s.audio_occlusion = v != "0",
            "hdr_output" => s.hdr_output = v != "0",
            "weather_mode" => {
                if let Ok(n) = v.parse::<u32>() {
                    s.weather_mode = n.min(3);
                }
            }
            "weather_intensity" => {
                if let Ok(n) = v.parse::<f32>()
                    && n.is_finite()
                {
                    s.weather_intensity = n.clamp(0.0, 1.0);
                }
            }
            "light_strength" => {
                if let Ok(n) = v.parse::<f32>()
                    && n.is_finite()
                {
                    s.light_strength = n.clamp(0.0, 2.0);
                }
            }
            "normal_strength" => {
                if let Ok(n) = v.parse::<f32>()
                    && n.is_finite()
                {
                    s.normal_strength = n.clamp(0.0, 1.0);
                }
            }
            "fog_strength" => {
                if let Ok(n) = v.parse::<f32>()
                    && n.is_finite()
                {
                    s.fog_strength = n.clamp(0.0, 1.0);
                }
            }
            "night_tint" => {
                if let Ok(n) = v.parse::<f32>()
                    && n.is_finite()
                {
                    s.night_tint = n.clamp(0.0, 1.0);
                }
            }
            "dof_strength" => {
                if let Ok(n) = v.parse::<f32>()
                    && n.is_finite()
                {
                    s.dof_strength = n.clamp(0.0, 1.0);
                }
            }
            "bloom_intensity" => {
                if let Ok(n) = v.parse::<f32>()
                    && n.is_finite()
                {
                    s.bloom_intensity = n.clamp(0.0, 1.0);
                }
            }
            "cas_sharpness" => {
                if let Ok(n) = v.parse::<f32>()
                    && n.is_finite()
                {
                    s.cas_sharpness = n.clamp(0.0, 1.0);
                }
            }
            "key_interact" => {
                if let Ok(n) = v.parse::<i32>()
                    && is_rebindable_vk(n)
                {
                    s.keybinds.interact = n;
                }
            }
            "key_loot" => {
                if let Ok(n) = v.parse::<i32>()
                    && is_rebindable_vk(n)
                {
                    s.keybinds.loot = n;
                }
            }
            "key_bag" => {
                if let Ok(n) = v.parse::<i32>()
                    && is_rebindable_vk(n)
                {
                    s.keybinds.bag = n;
                }
            }
            "key_skills" => {
                if let Ok(n) = v.parse::<i32>()
                    && is_rebindable_vk(n)
                {
                    s.keybinds.skills = n;
                }
            }
            "key_actions" => {
                if let Ok(n) = v.parse::<i32>()
                    && is_rebindable_vk(n)
                {
                    s.keybinds.actions = n;
                }
            }
            "key_map" => {
                if let Ok(n) = v.parse::<i32>()
                    && is_rebindable_vk(n)
                {
                    s.keybinds.map = n;
                }
            }
            "key_quick1" => {
                if let Ok(n) = v.parse::<i32>()
                    && is_rebindable_vk(n)
                {
                    s.keybinds.quick1 = n;
                }
            }
            "key_quick2" => {
                if let Ok(n) = v.parse::<i32>()
                    && is_rebindable_vk(n)
                {
                    s.keybinds.quick2 = n;
                }
            }
            "key_quick3" => {
                if let Ok(n) = v.parse::<i32>()
                    && is_rebindable_vk(n)
                {
                    s.keybinds.quick3 = n;
                }
            }
            "key_quick4" => {
                if let Ok(n) = v.parse::<i32>()
                    && is_rebindable_vk(n)
                {
                    s.keybinds.quick4 = n;
                }
            }
            _ => {}
        }
    }
    s
}

pub fn load_modern_settings() {
    let Ok(text) = std::fs::read_to_string("astonia_settings.ini") else {
        return;
    };
    let s = parse_modern_settings(&text);
    crate::audio::set_sfx_vol(s.sfx_vol);
    crate::audio::set_music_vol(s.music_vol);
    crate::audio::set_reverb_pct(s.reverb_pct);
    crate::with_render_cfg(|c| {
        c.zoom = s.zoom;
        c.shader_mode = s.shader_mode;
        c.action_keys = s.action_keys;
        c.sprites_enabled = s.sprites_enabled;
        c.interp_enabled = s.interp_enabled;
        if c.interp_enabled == 0 {
            c.subtick_alpha = 0.0;
        }
        c.show_fps = s.show_fps;
        c.widescreen = s.widescreen;
        c.view_scale = s.view_scale;
        c.keybinds = s.keybinds;
        c.viewport_dirty = 1;
    });
    crate::hd_apply_modern_settings(&s);
}

pub fn build_base_modern_settings() -> ModernSettings {
    let rcfg = crate::render_cfg();
    ModernSettings {
        sfx_vol: crate::audio::get_sfx_vol(),
        music_vol: crate::audio::get_music_vol(),
        reverb_pct: crate::audio::get_reverb_pct(),
        zoom: rcfg.zoom,
        shader_mode: rcfg.shader_mode,
        action_keys: rcfg.action_keys,
        sprites_enabled: rcfg.sprites_enabled,
        interp_enabled: rcfg.interp_enabled,
        show_fps: rcfg.show_fps,
        widescreen: rcfg.widescreen,
        view_scale: rcfg.view_scale,
        keybinds: rcfg.keybinds,
        ..ModernSettings::default()
    }
}

pub fn write_modern_settings(s: &ModernSettings) {
    let _ = std::fs::write("astonia_settings.ini", format_modern_settings(s));
}

pub fn save_modern_settings() {
    let mut s = build_base_modern_settings();
    crate::hd_collect_modern_settings(&mut s);
    write_modern_settings(&s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modern_settings_roundtrip_and_clamping() {
        let s = ModernSettings {
            sfx_vol: 72,
            music_vol: 34,
            reverb_pct: 60,
            zoom: 1.25,
            shader_mode: 1,
            action_keys: 0,
            sprites_enabled: 1,
            interp_enabled: 0,
            show_fps: 0,
            widescreen: 2,
            view_scale: 1.5,
            show_minimap: false,
            native_unit_bars: false,
            rtgi_enabled: false,
            sun_shadows: true,
            water_fx: false,
            water_reflections: false,
            particles_enabled: false,
            shadows_enabled: true,
            distortion_fx: false,
            audio_occlusion: false,
            hdr_output: true,
            weather_mode: 2,
            weather_intensity: 0.35,
            light_strength: 1.45,
            normal_strength: 0.42,
            fog_strength: 0.15,
            night_tint: 0.80,
            dof_strength: 0.25,
            bloom_intensity: 0.40,
            cas_sharpness: 0.65,
            keybinds: Keybinds {
                interact: b'F' as i32,
                loot: b'R' as i32,
                bag: b'B' as i32,
                skills: b'P' as i32,
                actions: b'V' as i32,
                map: b'N' as i32,
                quick1: b'5' as i32,
                quick2: b'6' as i32,
                quick3: b'7' as i32,
                quick4: b'8' as i32,
            },
        };
        let encoded = format_modern_settings(&s);
        let decoded = parse_modern_settings(&encoded);
        assert_eq!(decoded, s);

        let mut kb = Keybinds::new();
        assert_eq!(kb.interact, b'E' as i32);
        assert_eq!(kb.bag, b'I' as i32);
        kb.set(0, b'I' as i32); // swaps interact <-> bag cleanly
        assert_eq!(kb.interact, b'I' as i32);
        assert_eq!(kb.bag, b'E' as i32);

        let clamped = parse_modern_settings(
            "sfx_vol=999\nmusic_vol=-5\nzoom=9.0\nshader_mode=7\nweather_mode=99\n",
        );
        assert_eq!(clamped.sfx_vol, 100);
        assert_eq!(clamped.music_vol, 0);
        assert_eq!(clamped.zoom, 2.0);
        assert_eq!(clamped.shader_mode, 2);
        assert_eq!(clamped.weather_mode, 3);
    }
}
