//! Built-in Rust wgpu GPU Login & Launcher Screen for Astonia 3.
//! Supports saved character profiles, custom server host:port, live
//! Windowed/Fullscreen and Dynamic Native toggles, INI persistence
//! (`astonia_launcher.ini`), and native server-backed Character Creation
//! and Character Deletion over the realm socket (`0xA3 0x01` prefix).

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

const LAUNCHER_INI_PATH: &str = "astonia_launcher.ini";
const MAX_PROFILES: usize = 5;

pub const ACCT_REQ_MAGIC: [u8; 2] = [0xA3, 0x01];
pub const ACCT_RESP_MAGIC: [u8; 2] = [0xA3, 0xAC];
pub const ACCT_OP_CREATE: u8 = 1;
pub const ACCT_OP_DELETE: u8 = 2;
pub const CREATE_PKT_LEN: usize = 140;
pub const DELETE_PKT_LEN: usize = 60;

#[derive(Clone, Debug)]
pub struct SavedProfile {
    pub name: String,
    pub password: String,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum LoginMode {
    Login,
    CreateCharacter,
    DeleteCharacter,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum CharClass {
    Warrior,
    Mage,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum CharGender {
    Male,
    Female,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum LoginField {
    Username,
    Password,
    Server,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum CreateField {
    Name,
    Password,
    Email,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum DeleteField {
    Name,
    Password,
    ConfirmName,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PendingAction {
    None,
    Creating,
    Deleting,
}

#[derive(Copy, Clone, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    #[inline]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

pub struct LoginLayout {
    pub card: Rect,
    pub banner: Rect,
    pub ix: f32,
    pub inner_w: f32,
    pub profiles_y: f32,
    pub user_box: Rect,
    pub pass_box: Rect,
    pub show_pass_btn: Rect,
    pub server_box: Rect,
    pub btn_windowed: Rect,
    pub btn_widescreen: Rect,
    pub btn_sound: Rect,
    pub btn_save_pwd: Rect,
    pub status_y: f32,
    pub btn_play: Rect,
    pub btn_quit: Rect,
    pub util_div_y: f32,
    pub btn_open_create: Rect,
    pub btn_open_delete: Rect,
}

impl LoginLayout {
    pub fn compute(log_w: f32, log_h: f32) -> Self {
        let card_w = 438.0f32.min(log_w - 84.0);
        let card_h = 452.0f32.min(log_h - 96.0);
        let cx = ((log_w - card_w) * 0.5).floor();
        let cy = ((log_h - card_h) * 0.5).floor();
        let pad = 26.0;
        let ix = cx + pad;
        let inner_w = card_w - pad * 2.0;
        let half_w = (inner_w - 14.0) * 0.5;
        let util_half = (inner_w - 14.0) * 0.5;

        Self {
            card: Rect { x: cx, y: cy, w: card_w, h: card_h },
            banner: Rect { x: cx + 18.0, y: cy + 16.0, w: card_w - 36.0, h: 62.0 },
            ix,
            inner_w,
            profiles_y: cy + 88.0,
            user_box: Rect { x: ix, y: cy + 136.0, w: inner_w, h: 28.0 },
            pass_box: Rect { x: ix, y: cy + 184.0, w: inner_w - 66.0, h: 28.0 },
            show_pass_btn: Rect { x: ix + inner_w - 58.0, y: cy + 184.0, w: 58.0, h: 28.0 },
            server_box: Rect { x: ix, y: cy + 232.0, w: inner_w, h: 28.0 },
            btn_windowed: Rect { x: ix, y: cy + 276.0, w: half_w, h: 24.0 },
            btn_widescreen: Rect { x: ix + half_w + 14.0, y: cy + 276.0, w: half_w, h: 24.0 },
            btn_sound: Rect { x: ix, y: cy + 304.0, w: half_w, h: 24.0 },
            btn_save_pwd: Rect { x: ix + half_w + 14.0, y: cy + 304.0, w: half_w, h: 24.0 },
            status_y: cy + 338.0,
            btn_play: Rect { x: ix, y: cy + 358.0, w: inner_w - 114.0, h: 40.0 },
            btn_quit: Rect { x: ix + inner_w - 100.0, y: cy + 358.0, w: 100.0, h: 40.0 },
            util_div_y: cy + 408.0,
            btn_open_create: Rect { x: ix, y: cy + 414.0, w: util_half, h: 22.0 },
            btn_open_delete: Rect {
                x: ix + util_half + 14.0,
                y: cy + 414.0,
                w: util_half,
                h: 22.0,
            },
        }
    }

    pub fn profile_rects(&self, count: usize) -> (Vec<(Rect, Rect)>, Rect) {
        let mut pills = Vec::with_capacity(count);
        let y = self.profiles_y;
        let h = 24.0;
        let pill_w = 128.0;
        let new_w = 62.0;
        let gap = 8.0;
        let max_fit = ((self.inner_w - new_w) / (pill_w + gap)).floor().max(0.0) as usize;
        let n = count.min(max_fit);
        let total_w = (n as f32) * (pill_w + gap) + new_w;
        let mut x = self.ix + ((self.inner_w - total_w) * 0.5).max(0.0);
        for _ in 0..n {
            let pill = Rect { x, y, w: pill_w, h };
            let del = Rect { x: x + pill_w - 17.0, y: y + 2.0, w: 15.0, h: h - 4.0 };
            pills.push((pill, del));
            x += pill_w + gap;
        }
        let new_btn = Rect { x, y, w: new_w, h };
        (pills, new_btn)
    }
}

pub struct CreateLayout {
    pub card: Rect,
    pub ix: f32,
    pub inner_w: f32,
    pub col_div_x: f32,
    pub rx: f32,
    pub rw: f32,
    pub card_warrior: Rect,
    pub card_mage: Rect,
    pub btn_male: Rect,
    pub btn_female: Rect,
    pub name_box: Rect,
    pub pass_box: Rect,
    pub show_pass_btn: Rect,
    pub email_box: Rect,
    pub realm_pill: Rect,
    pub status_y: f32,
    pub btn_create: Rect,
    pub btn_back: Rect,
}

impl CreateLayout {
    pub fn compute(log_w: f32, log_h: f32) -> Self {
        let card_w = 560.0f32.min(log_w - 84.0);
        let card_h = 486.0f32.min(log_h - 96.0);
        let cx = ((log_w - card_w) * 0.5).floor();
        let cy = ((log_h - card_h) * 0.5).floor();
        let pad = 28.0;
        let ix = cx + pad;
        let inner_w = card_w - pad * 2.0;
        let rx = ix + 236.0;
        let rw = inner_w - 236.0;

        Self {
            card: Rect { x: cx, y: cy, w: card_w, h: card_h },
            ix,
            inner_w,
            col_div_x: ix + 226.0,
            rx,
            rw,
            card_warrior: Rect { x: ix, y: cy + 98.0, w: 102.0, h: 136.0 },
            card_mage: Rect { x: ix + 114.0, y: cy + 98.0, w: 102.0, h: 136.0 },
            btn_male: Rect { x: ix, y: cy + 304.0, w: 102.0, h: 30.0 },
            btn_female: Rect { x: ix + 114.0, y: cy + 304.0, w: 102.0, h: 30.0 },
            name_box: Rect { x: rx, y: cy + 98.0, w: rw, h: 28.0 },
            pass_box: Rect { x: rx, y: cy + 174.0, w: rw - 64.0, h: 28.0 },
            show_pass_btn: Rect { x: rx + rw - 58.0, y: cy + 174.0, w: 58.0, h: 28.0 },
            email_box: Rect { x: rx, y: cy + 250.0, w: rw, h: 28.0 },
            realm_pill: Rect { x: rx, y: cy + 322.0, w: rw, h: 26.0 },
            status_y: cy + 390.0,
            btn_create: Rect { x: ix, y: cy + 418.0, w: inner_w - 136.0, h: 40.0 },
            btn_back: Rect { x: ix + inner_w - 120.0, y: cy + 418.0, w: 120.0, h: 40.0 },
        }
    }
}

pub struct DeleteLayout {
    pub card: Rect,
    pub ix: f32,
    pub inner_w: f32,
    pub emblem: Rect,
    pub name_box: Rect,
    pub pass_box: Rect,
    pub show_pass_btn: Rect,
    pub confirm_box: Rect,
    pub status_y: f32,
    pub btn_cancel: Rect,
    pub btn_confirm_delete: Rect,
}

impl DeleteLayout {
    pub fn compute(log_w: f32, log_h: f32) -> Self {
        let card_w = 432.0f32.min(log_w - 84.0);
        let card_h = 408.0f32.min(log_h - 96.0);
        let cx = ((log_w - card_w) * 0.5).floor();
        let cy = ((log_h - card_h) * 0.5).floor();
        let pad = 26.0;
        let ix = cx + pad;
        let inner_w = card_w - pad * 2.0;

        Self {
            card: Rect { x: cx, y: cy, w: card_w, h: card_h },
            ix,
            inner_w,
            emblem: Rect { x: cx + (card_w - 48.0) * 0.5, y: cy + 14.0, w: 48.0, h: 48.0 },
            name_box: Rect { x: ix, y: cy + 148.0, w: inner_w, h: 28.0 },
            pass_box: Rect { x: ix, y: cy + 198.0, w: inner_w - 64.0, h: 28.0 },
            show_pass_btn: Rect { x: ix + inner_w - 58.0, y: cy + 198.0, w: 58.0, h: 28.0 },
            confirm_box: Rect { x: ix, y: cy + 250.0, w: inner_w, h: 28.0 },
            status_y: cy + 310.0,
            btn_cancel: Rect { x: ix, y: cy + 340.0, w: 116.0, h: 40.0 },
            btn_confirm_delete: Rect { x: ix + 128.0, y: cy + 340.0, w: inner_w - 128.0, h: 40.0 },
        }
    }
}

pub struct LauncherConfig {
    pub server: String,
    pub windowed: bool,
    pub widescreen: bool,
    pub enable_sound: bool,
    pub save_pwd: bool,
    pub username: String,
    pub password: String,
    pub profiles: Vec<SavedProfile>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            server: "127.0.0.1:5556".to_string(),
            windowed: true,
            widescreen: true,
            enable_sound: true,
            save_pwd: true,
            username: String::new(),
            password: String::new(),
            profiles: Vec::new(),
        }
    }
}

pub fn encode_create_packet(
    name: &str,
    password: &str,
    email: &str,
    class: CharClass,
    gender: CharGender,
) -> [u8; CREATE_PKT_LEN] {
    let mut pkt = [0u8; CREATE_PKT_LEN];
    pkt[0] = ACCT_REQ_MAGIC[0];
    pkt[1] = ACCT_REQ_MAGIC[1];
    pkt[2] = ACCT_OP_CREATE;
    let gc = (if gender == CharGender::Female { 1u8 } else { 0u8 })
        | (if class == CharClass::Mage { 2u8 } else { 0u8 });
    pkt[3] = gc;

    let nb = name.as_bytes();
    let nlen = nb.len().min(39);
    pkt[4..4 + nlen].copy_from_slice(&nb[..nlen]);

    let mut pw = [0u8; 16];
    let pb = password.as_bytes();
    let plen = pb.len().min(15);
    pw[..plen].copy_from_slice(&pb[..plen]);
    crate::net::protocol::decrypt(
        pkt[4..44].as_ptr() as *const std::ffi::c_char,
        pw.as_mut_ptr() as *mut std::ffi::c_char,
    );
    pkt[44..60].copy_from_slice(&pw);

    let eb = email.as_bytes();
    let elen = eb.len().min(79);
    pkt[60..60 + elen].copy_from_slice(&eb[..elen]);
    pkt
}

pub fn encode_delete_packet(name: &str, password: &str) -> [u8; DELETE_PKT_LEN] {
    let mut pkt = [0u8; DELETE_PKT_LEN];
    pkt[0] = ACCT_REQ_MAGIC[0];
    pkt[1] = ACCT_REQ_MAGIC[1];
    pkt[2] = ACCT_OP_DELETE;
    pkt[3] = 0;

    let nb = name.as_bytes();
    let nlen = nb.len().min(39);
    pkt[4..4 + nlen].copy_from_slice(&nb[..nlen]);

    let mut pw = [0u8; 16];
    let pb = password.as_bytes();
    let plen = pb.len().min(15);
    pw[..plen].copy_from_slice(&pb[..plen]);
    crate::net::protocol::decrypt(
        pkt[4..44].as_ptr() as *const std::ffi::c_char,
        pw.as_mut_ptr() as *mut std::ffi::c_char,
    );
    pkt[44..60].copy_from_slice(&pw);
    pkt
}

/// Scans an incoming byte buffer (skipping any initial `SV_REALTIME` header)
/// for the `[0xA3, 0xAC, status, msg_len, msg...]` account API response.
pub fn parse_account_response(buf: &[u8]) -> Option<(u8, String)> {
    let pos = buf.windows(2).position(|w| w == ACCT_RESP_MAGIC)?;
    if buf.len() < pos + 4 {
        return None;
    }
    let status = buf[pos + 2];
    let mlen = buf[pos + 3] as usize;
    if buf.len() < pos + 4 + mlen {
        return None;
    }
    let msg = String::from_utf8_lossy(&buf[pos + 4..pos + 4 + mlen]).into_owned();
    Some((status, msg))
}

fn send_account_request(host: String, port: i32, packet: Vec<u8>) -> (bool, String) {
    let addr_str = format!("{host}:{port}");
    let Ok(mut addrs) = addr_str.to_socket_addrs() else {
        return (false, format!("Could not resolve realm address {addr_str}."));
    };
    let Some(addr) = addrs.next() else {
        return (false, format!("Could not resolve realm address {addr_str}."));
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_secs(4)) else {
        return (false, "Could not connect to realm server.".to_string());
    };
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(6)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(4)));
    if stream.write_all(&packet).is_err() {
        return (false, "Failed sending request to realm server.".to_string());
    }

    let mut acc = Vec::with_capacity(256);
    let mut chunk = [0u8; 256];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                acc.extend_from_slice(&chunk[..n]);
                if let Some((status, msg)) = parse_account_response(&acc) {
                    return (status == 0, msg);
                }
                if acc.len() > 2048 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    if let Some((status, msg)) = parse_account_response(&acc) {
        return (status == 0, msg);
    }
    (false, "Server did not respond. Is the realm updated?".to_string())
}

pub fn load_launcher_ini() -> Option<LauncherConfig> {
    let text = fs::read_to_string(Path::new(LAUNCHER_INI_PATH)).ok()?;
    let mut cfg = LauncherConfig::default();
    let mut last_char = String::new();

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        match k {
            "server" if !v.is_empty() => cfg.server = v.to_string(),
            "windowed" => cfg.windowed = v != "0",
            "widescreen" => cfg.widescreen = v != "0",
            "sound" => cfg.enable_sound = v != "0",
            "save_pwd" => cfg.save_pwd = v != "0",
            "last_char" => last_char = v.to_string(),
            "profile" => {
                let (name, pwd) = v.split_once('|').unwrap_or((v, ""));
                let name = name.trim();
                if !name.is_empty()
                    && cfg.profiles.len() < MAX_PROFILES
                    && !cfg.profiles.iter().any(|p| p.name.eq_ignore_ascii_case(name))
                {
                    cfg.profiles.push(SavedProfile {
                        name: name.to_string(),
                        password: pwd.trim().to_string(),
                    });
                }
            }
            _ => {}
        }
    }

    if !last_char.is_empty() {
        if let Some(p) = cfg.profiles.iter().find(|p| p.name.eq_ignore_ascii_case(&last_char)) {
            cfg.username = p.name.clone();
            if cfg.save_pwd {
                cfg.password = p.password.clone();
            }
        } else {
            cfg.username = last_char;
        }
    } else if let Some(first) = cfg.profiles.first() {
        cfg.username = first.name.clone();
        if cfg.save_pwd {
            cfg.password = first.password.clone();
        }
    }

    Some(cfg)
}

pub fn save_launcher_ini(cfg: &LauncherConfig) {
    let mut out = String::with_capacity(512);
    out.push_str("# Astonia 3 Remastered Launcher Configuration\n");
    out.push_str(&format!("server={}\n", cfg.server.trim()));
    out.push_str(&format!("windowed={}\n", if cfg.windowed { 1 } else { 0 }));
    out.push_str(&format!("widescreen={}\n", if cfg.widescreen { 1 } else { 0 }));
    out.push_str(&format!("sound={}\n", if cfg.enable_sound { 1 } else { 0 }));
    out.push_str(&format!("save_pwd={}\n", if cfg.save_pwd { 1 } else { 0 }));
    out.push_str(&format!("last_char={}\n", cfg.username.trim()));
    for p in &cfg.profiles {
        let pwd = if cfg.save_pwd { p.password.as_str() } else { "" };
        out.push_str(&format!("profile={}|{}\n", p.name, pwd));
    }
    let _ = fs::write(Path::new(LAUNCHER_INI_PATH), out);
}

pub struct LoginState {
    pub active: bool,
    pub result: i32, // 0 = active/open, 1 = play, -1 = quit
    pub mode: LoginMode,
    pub pending: PendingAction,
    pending_rx: Option<Receiver<(bool, String)>>,

    // Login screen fields
    pub username: String,
    pub password: String,
    pub server: String,
    pub profiles: Vec<SavedProfile>,
    pub focus: LoginField,
    pub show_password: bool,
    pub save_pwd: bool,
    pub windowed: bool,
    pub widescreen: bool,
    pub enable_sound: bool,
    pub pending_toggle_fullscreen: bool,
    pub pending_toggle_widescreen: bool,
    pub error_msg: String,
    pub notice_msg: String,

    // Create Character fields
    pub create_name: String,
    pub create_password: String,
    pub create_email: String,
    pub create_class: CharClass,
    pub create_gender: CharGender,
    pub create_focus: CreateField,
    pub show_create_password: bool,
    pub create_error: String,
    pub create_error_field: Option<CreateField>,

    // Delete Character fields
    pub delete_name: String,
    pub delete_password: String,
    pub delete_confirm: String,
    pub delete_focus: DeleteField,
    pub show_delete_password: bool,
    pub delete_error: String,

    pub hover_x: f32,
    pub hover_y: f32,
    pub opened_at: Instant,
}

impl Default for LoginState {
    fn default() -> Self {
        Self {
            active: false,
            result: 0,
            mode: LoginMode::Login,
            pending: PendingAction::None,
            pending_rx: None,
            username: String::new(),
            password: String::new(),
            server: "127.0.0.1:5556".to_string(),
            profiles: Vec::new(),
            focus: LoginField::Username,
            show_password: false,
            save_pwd: true,
            windowed: true,
            widescreen: true,
            enable_sound: true,
            pending_toggle_fullscreen: false,
            pending_toggle_widescreen: false,
            error_msg: String::new(),
            notice_msg: String::new(),
            create_name: String::new(),
            create_password: String::new(),
            create_email: String::new(),
            create_class: CharClass::Warrior,
            create_gender: CharGender::Male,
            create_focus: CreateField::Name,
            show_create_password: false,
            create_error: String::new(),
            create_error_field: None,
            delete_name: String::new(),
            delete_password: String::new(),
            delete_confirm: String::new(),
            delete_focus: DeleteField::Name,
            show_delete_password: false,
            delete_error: String::new(),
            hover_x: -1.0,
            hover_y: -1.0,
            opened_at: Instant::now(),
        }
    }
}

impl LoginState {
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        &mut self,
        init_user: &str,
        init_pass: &str,
        init_server: &str,
        save_pwd: bool,
        windowed: bool,
        widescreen: bool,
        enable_sound: bool,
    ) {
        let ini = load_launcher_ini();
        if let Some(cfg) = ini {
            self.profiles = cfg.profiles;
            self.username =
                if !init_user.is_empty() { init_user.to_string() } else { cfg.username };
            self.password =
                if !init_pass.is_empty() { init_pass.to_string() } else { cfg.password };
            self.server =
                if !init_server.is_empty() { init_server.to_string() } else { cfg.server };
        } else {
            self.profiles.clear();
            self.username = init_user.to_string();
            self.password = init_pass.to_string();
            self.server = if !init_server.is_empty() {
                init_server.to_string()
            } else {
                "127.0.0.1:5556".to_string()
            };
            if !self.username.is_empty() {
                self.profiles.push(SavedProfile {
                    name: self.username.clone(),
                    password: if save_pwd { self.password.clone() } else { String::new() },
                });
            }
        }

        self.mode = LoginMode::Login;
        self.pending = PendingAction::None;
        self.pending_rx = None;
        self.save_pwd = save_pwd;
        self.windowed = windowed;
        self.widescreen = widescreen;
        self.enable_sound = enable_sound;
        self.show_password = false;
        self.pending_toggle_fullscreen = false;
        self.pending_toggle_widescreen = false;
        self.error_msg.clear();
        self.notice_msg.clear();
        self.result = 0;
        self.active = true;
        self.opened_at = Instant::now();

        if self.username.is_empty() {
            self.focus = LoginField::Username;
        } else if self.password.is_empty() {
            self.focus = LoginField::Password;
        } else {
            self.focus = LoginField::Username;
        }

        // Optional QA shortcut to capture Create/Delete screens headlessly
        if let Ok(m) = std::env::var("MOAC_LOGIN_MODE") {
            match m.trim().to_ascii_lowercase().as_str() {
                "create" => self.open_create_mode(),
                "delete" => self.open_delete_mode(),
                _ => {}
            }
        }
    }

    pub fn open_create_mode(&mut self) {
        self.mode = LoginMode::CreateCharacter;
        self.create_error.clear();
        self.create_error_field = None;
        self.create_focus = CreateField::Name;
        self.show_create_password = false;
        self.create_class = CharClass::Warrior;
        self.create_gender = CharGender::Male;
        self.notice_msg.clear();
    }

    pub fn open_delete_mode(&mut self) {
        self.mode = LoginMode::DeleteCharacter;
        self.delete_name = self.username.trim().to_string();
        self.delete_password = self.password.clone();
        self.delete_confirm.clear();
        self.show_delete_password = false;
        self.delete_error.clear();
        self.notice_msg.clear();
        self.delete_focus = if self.delete_name.is_empty() {
            DeleteField::Name
        } else if self.delete_password.is_empty() {
            DeleteField::Password
        } else {
            DeleteField::ConfirmName
        };
    }

    pub fn is_delete_armed(&self) -> bool {
        let target = self.delete_name.trim();
        let conf = self.delete_confirm.trim();
        !target.is_empty()
            && !self.delete_password.is_empty()
            && conf == target
            && self.pending == PendingAction::None
    }

    pub fn poll_pending(&mut self) -> bool {
        let Some(rx) = self.pending_rx.as_ref() else {
            return false;
        };
        let Ok((ok, msg)) = rx.try_recv() else {
            return false;
        };
        let action = self.pending;
        self.pending = PendingAction::None;
        self.pending_rx = None;

        match action {
            PendingAction::Creating => {
                if ok {
                    let name = self.create_name.trim().to_string();
                    let pass = self.create_password.clone();
                    self.username = name.clone();
                    self.password = pass.clone();
                    self.upsert_profile(&name, &pass);
                    self.persist_quick();
                    self.create_error.clear();
                    self.error_msg.clear();
                    self.result = 1;
                    self.active = false;
                } else {
                    self.create_error = if msg.is_empty() {
                        "Failed to create character.".to_string()
                    } else {
                        msg
                    };
                }
            }
            PendingAction::Deleting => {
                if ok {
                    let target = self.delete_name.trim().to_string();
                    self.profiles.retain(|p| !p.name.eq_ignore_ascii_case(&target));
                    if self.username.eq_ignore_ascii_case(&target) {
                        self.username.clear();
                        self.password.clear();
                    }
                    self.persist_quick();
                    self.delete_name.clear();
                    self.delete_password.clear();
                    self.delete_confirm.clear();
                    self.delete_error.clear();
                    self.error_msg.clear();
                    self.notice_msg = format!("Character '{target}' deleted.");
                    self.mode = LoginMode::Login;
                } else {
                    self.delete_error = if msg.is_empty() {
                        "Failed to delete character.".to_string()
                    } else {
                        msg
                    };
                }
            }
            PendingAction::None => {}
        }
        true
    }

    fn upsert_profile(&mut self, name: &str, pass: &str) {
        self.profiles.retain(|p| !p.name.eq_ignore_ascii_case(name));
        self.profiles.insert(
            0,
            SavedProfile {
                name: name.to_string(),
                password: if self.save_pwd { pass.to_string() } else { String::new() },
            },
        );
        self.profiles.truncate(MAX_PROFILES);
    }

    pub fn try_submit(&mut self) {
        let user = self.username.trim().to_string();
        let pass = self.password.trim().to_string();
        let srv = self.server.trim().to_string();

        if user.is_empty() {
            self.error_msg = "Please enter your character name.".to_string();
            self.notice_msg.clear();
            self.focus = LoginField::Username;
            return;
        }
        if !user.chars().all(|c| c.is_ascii_alphabetic()) {
            self.error_msg = "Character names must use letters only (A-Z, a-z).".to_string();
            self.notice_msg.clear();
            self.focus = LoginField::Username;
            return;
        }
        if pass.is_empty() {
            self.error_msg = "Please enter your account password.".to_string();
            self.notice_msg.clear();
            self.focus = LoginField::Password;
            return;
        }
        if srv.is_empty() {
            self.error_msg = "Please enter a server address (e.g. 127.0.0.1:5556).".to_string();
            self.notice_msg.clear();
            self.focus = LoginField::Server;
            return;
        }

        self.username = user.clone();
        self.password = pass.clone();
        self.server = srv;
        self.upsert_profile(&user, &pass);
        self.persist_quick();

        self.error_msg.clear();
        self.notice_msg.clear();
        self.result = 1;
        self.active = false;
    }

    pub fn try_create(&mut self) {
        if self.pending != PendingAction::None {
            return;
        }
        let name = self.create_name.trim().to_string();
        let pass = self.create_password.clone();
        let email = self.create_email.trim().to_string();

        if name.len() < 3 || name.len() > 39 || !name.bytes().all(|b| b.is_ascii_alphabetic()) {
            self.create_error = "Name must be 3-39 letters (A-Z, a-z).".to_string();
            self.create_error_field = Some(CreateField::Name);
            self.create_focus = CreateField::Name;
            return;
        }
        if pass.is_empty() || pass.len() > 15 {
            self.create_error = "Password must be 1-15 characters.".to_string();
            self.create_error_field = Some(CreateField::Password);
            self.create_focus = CreateField::Password;
            return;
        }
        if email.len() > 79 || email.chars().any(|c| c.is_whitespace()) {
            self.create_error = "Email must be <= 79 chars with no spaces.".to_string();
            self.create_error_field = Some(CreateField::Email);
            self.create_focus = CreateField::Email;
            return;
        }

        self.create_error.clear();
        self.create_error_field = None;
        let (host, port) = self.split_server();
        let pkt = encode_create_packet(&name, &pass, &email, self.create_class, self.create_gender)
            .to_vec();
        let (tx, rx) = mpsc::channel();
        self.pending = PendingAction::Creating;
        self.pending_rx = Some(rx);
        thread::spawn(move || {
            let res = send_account_request(host, port, pkt);
            let _ = tx.send(res);
        });
    }

    pub fn try_delete(&mut self) {
        if !self.is_delete_armed() {
            return;
        }
        let name = self.delete_name.trim().to_string();
        let pass = self.delete_password.clone();
        if !name.bytes().all(|b| b.is_ascii_alphabetic()) {
            self.delete_error = "Name must contain letters only (A-Z, a-z).".to_string();
            self.delete_focus = DeleteField::Name;
            return;
        }

        self.delete_error.clear();
        let (host, port) = self.split_server();
        let pkt = encode_delete_packet(&name, &pass).to_vec();
        let (tx, rx) = mpsc::channel();
        self.pending = PendingAction::Deleting;
        self.pending_rx = Some(rx);
        thread::spawn(move || {
            let res = send_account_request(host, port, pkt);
            let _ = tx.send(res);
        });
    }

    pub fn cancel(&mut self) {
        self.result = -1;
        self.active = false;
    }

    pub fn handle_mouse(&mut self, lx: f32, ly: f32, event: i32, log_w: f32, log_h: f32) {
        self.hover_x = lx;
        self.hover_y = ly;
        if event != 1 || self.pending != PendingAction::None {
            return;
        }

        match self.mode {
            LoginMode::Login => self.handle_mouse_login(lx, ly, log_w, log_h),
            LoginMode::CreateCharacter => self.handle_mouse_create(lx, ly, log_w, log_h),
            LoginMode::DeleteCharacter => self.handle_mouse_delete(lx, ly, log_w, log_h),
        }
    }

    fn handle_mouse_login(&mut self, lx: f32, ly: f32, log_w: f32, log_h: f32) {
        let lay = LoginLayout::compute(log_w, log_h);

        let (pills, new_btn) = lay.profile_rects(self.profiles.len());
        for (idx, (pill, del)) in pills.iter().enumerate() {
            if del.contains(lx, ly) {
                if idx < self.profiles.len() {
                    let removed = self.profiles.remove(idx);
                    if self.username.eq_ignore_ascii_case(&removed.name) {
                        self.username.clear();
                        self.password.clear();
                    }
                    self.persist_quick();
                }
                return;
            }
            if pill.contains(lx, ly) {
                if let Some(p) = self.profiles.get(idx).cloned() {
                    self.username = p.name;
                    self.password = p.password;
                    self.error_msg.clear();
                    self.notice_msg.clear();
                    self.focus = if self.password.is_empty() {
                        LoginField::Password
                    } else {
                        LoginField::Username
                    };
                }
                return;
            }
        }
        if new_btn.contains(lx, ly) {
            self.username.clear();
            self.password.clear();
            self.error_msg.clear();
            self.notice_msg.clear();
            self.focus = LoginField::Username;
            return;
        }

        if lay.user_box.contains(lx, ly) {
            self.focus = LoginField::Username;
            return;
        }
        if lay.pass_box.contains(lx, ly) {
            self.focus = LoginField::Password;
            return;
        }
        if lay.show_pass_btn.contains(lx, ly) {
            self.show_password = !self.show_password;
            return;
        }
        if lay.server_box.contains(lx, ly) {
            self.focus = LoginField::Server;
            return;
        }

        if lay.btn_windowed.contains(lx, ly) {
            self.windowed = !self.windowed;
            self.pending_toggle_fullscreen = true;
            return;
        }
        if lay.btn_widescreen.contains(lx, ly) {
            self.widescreen = !self.widescreen;
            self.pending_toggle_widescreen = true;
            return;
        }
        if lay.btn_sound.contains(lx, ly) {
            self.enable_sound = !self.enable_sound;
            return;
        }
        if lay.btn_save_pwd.contains(lx, ly) {
            self.save_pwd = !self.save_pwd;
            return;
        }

        if lay.btn_play.contains(lx, ly) {
            self.try_submit();
            return;
        }
        if lay.btn_quit.contains(lx, ly) {
            self.cancel();
            return;
        }
        if lay.btn_open_create.contains(lx, ly) {
            self.open_create_mode();
            return;
        }
        if lay.btn_open_delete.contains(lx, ly) {
            self.open_delete_mode();
        }
    }

    fn handle_mouse_create(&mut self, lx: f32, ly: f32, log_w: f32, log_h: f32) {
        let lay = CreateLayout::compute(log_w, log_h);
        if lay.card_warrior.contains(lx, ly) {
            self.create_class = CharClass::Warrior;
            return;
        }
        if lay.card_mage.contains(lx, ly) {
            self.create_class = CharClass::Mage;
            return;
        }
        if lay.btn_male.contains(lx, ly) {
            self.create_gender = CharGender::Male;
            return;
        }
        if lay.btn_female.contains(lx, ly) {
            self.create_gender = CharGender::Female;
            return;
        }
        if lay.name_box.contains(lx, ly) {
            self.create_focus = CreateField::Name;
            return;
        }
        if lay.pass_box.contains(lx, ly) {
            self.create_focus = CreateField::Password;
            return;
        }
        if lay.show_pass_btn.contains(lx, ly) {
            self.show_create_password = !self.show_create_password;
            return;
        }
        if lay.email_box.contains(lx, ly) {
            self.create_focus = CreateField::Email;
            return;
        }
        if lay.btn_create.contains(lx, ly) {
            self.try_create();
            return;
        }
        if lay.btn_back.contains(lx, ly) {
            self.mode = LoginMode::Login;
        }
    }

    fn handle_mouse_delete(&mut self, lx: f32, ly: f32, log_w: f32, log_h: f32) {
        let lay = DeleteLayout::compute(log_w, log_h);
        if !lay.card.contains(lx, ly) {
            self.mode = LoginMode::Login;
            return;
        }
        if lay.name_box.contains(lx, ly) {
            self.delete_focus = DeleteField::Name;
            return;
        }
        if lay.pass_box.contains(lx, ly) {
            self.delete_focus = DeleteField::Password;
            return;
        }
        if lay.show_pass_btn.contains(lx, ly) {
            self.show_delete_password = !self.show_delete_password;
            return;
        }
        if lay.confirm_box.contains(lx, ly) {
            self.delete_focus = DeleteField::ConfirmName;
            return;
        }
        if lay.btn_cancel.contains(lx, ly) {
            self.mode = LoginMode::Login;
            return;
        }
        if lay.btn_confirm_delete.contains(lx, ly) && self.is_delete_armed() {
            self.try_delete();
        }
    }

    fn persist_quick(&self) {
        save_launcher_ini(&LauncherConfig {
            server: self.server.clone(),
            windowed: self.windowed,
            widescreen: self.widescreen,
            enable_sound: self.enable_sound,
            save_pwd: self.save_pwd,
            username: self.username.clone(),
            password: self.password.clone(),
            profiles: self.profiles.clone(),
        });
    }

    pub fn handle_key(&mut self, vk: u32, shift: bool, ctrl: bool) -> bool {
        if self.pending != PendingAction::None {
            return true;
        }
        const VK_BACK: u32 = 0x08;
        const VK_TAB: u32 = 0x09;
        const VK_RETURN: u32 = 0x0D;
        const VK_ESCAPE: u32 = 0x1B;
        const VK_LEFT: u32 = 0x25;
        const VK_UP: u32 = 0x26;
        const VK_RIGHT: u32 = 0x27;
        const VK_DOWN: u32 = 0x28;
        const VK_DELETE: u32 = 0x2E;

        match self.mode {
            LoginMode::Login => match vk {
                VK_RETURN => {
                    self.try_submit();
                    true
                }
                VK_ESCAPE => {
                    self.cancel();
                    true
                }
                VK_TAB => {
                    self.focus = if shift {
                        match self.focus {
                            LoginField::Username => LoginField::Server,
                            LoginField::Password => LoginField::Username,
                            LoginField::Server => LoginField::Password,
                        }
                    } else {
                        match self.focus {
                            LoginField::Username => LoginField::Password,
                            LoginField::Password => LoginField::Server,
                            LoginField::Server => LoginField::Username,
                        }
                    };
                    true
                }
                VK_BACK => {
                    self.error_msg.clear();
                    let (s, _) = self.active_login_field_mut();
                    if ctrl {
                        s.clear();
                    } else {
                        s.pop();
                    }
                    true
                }
                VK_DELETE => {
                    self.error_msg.clear();
                    let (s, _) = self.active_login_field_mut();
                    s.clear();
                    true
                }
                0x56 if ctrl => {
                    if let Some(clip) = crate::platform::read_clipboard_text() {
                        self.error_msg.clear();
                        let (s, cap) = self.active_login_field_mut();
                        for ch in clip.chars() {
                            if s.len() >= cap {
                                break;
                            }
                            if ch.is_ascii_graphic() {
                                s.push(ch);
                            }
                        }
                    }
                    true
                }
                _ => false,
            },
            LoginMode::CreateCharacter => match vk {
                VK_RETURN => {
                    self.try_create();
                    true
                }
                VK_ESCAPE => {
                    self.mode = LoginMode::Login;
                    true
                }
                VK_LEFT | VK_RIGHT => {
                    self.create_class = if self.create_class == CharClass::Warrior {
                        CharClass::Mage
                    } else {
                        CharClass::Warrior
                    };
                    true
                }
                VK_UP | VK_DOWN => {
                    self.create_gender = if self.create_gender == CharGender::Male {
                        CharGender::Female
                    } else {
                        CharGender::Male
                    };
                    true
                }
                VK_TAB => {
                    self.create_focus = if shift {
                        match self.create_focus {
                            CreateField::Name => CreateField::Email,
                            CreateField::Password => CreateField::Name,
                            CreateField::Email => CreateField::Password,
                        }
                    } else {
                        match self.create_focus {
                            CreateField::Name => CreateField::Password,
                            CreateField::Password => CreateField::Email,
                            CreateField::Email => CreateField::Name,
                        }
                    };
                    true
                }
                VK_BACK => {
                    self.create_error.clear();
                    self.create_error_field = None;
                    let (s, _, _) = self.active_create_field_mut();
                    if ctrl {
                        s.clear();
                    } else {
                        s.pop();
                    }
                    true
                }
                VK_DELETE => {
                    self.create_error.clear();
                    self.create_error_field = None;
                    let (s, _, _) = self.active_create_field_mut();
                    s.clear();
                    true
                }
                0x56 if ctrl => {
                    if let Some(clip) = crate::platform::read_clipboard_text() {
                        self.create_error.clear();
                        self.create_error_field = None;
                        let (s, cap, letters_only) = self.active_create_field_mut();
                        for ch in clip.chars() {
                            if s.len() >= cap {
                                break;
                            }
                            let ok = if letters_only {
                                ch.is_ascii_alphabetic()
                            } else {
                                ch.is_ascii_graphic()
                            };
                            if ok {
                                s.push(ch);
                            }
                        }
                    }
                    true
                }
                _ => false,
            },
            LoginMode::DeleteCharacter => match vk {
                VK_RETURN => {
                    if self.is_delete_armed() {
                        self.try_delete();
                    }
                    true
                }
                VK_ESCAPE => {
                    self.mode = LoginMode::Login;
                    true
                }
                VK_TAB => {
                    self.delete_focus = if shift {
                        match self.delete_focus {
                            DeleteField::Name => DeleteField::ConfirmName,
                            DeleteField::Password => DeleteField::Name,
                            DeleteField::ConfirmName => DeleteField::Password,
                        }
                    } else {
                        match self.delete_focus {
                            DeleteField::Name => DeleteField::Password,
                            DeleteField::Password => DeleteField::ConfirmName,
                            DeleteField::ConfirmName => DeleteField::Name,
                        }
                    };
                    true
                }
                VK_BACK => {
                    self.delete_error.clear();
                    let (s, _, _) = self.active_delete_field_mut();
                    if ctrl {
                        s.clear();
                    } else {
                        s.pop();
                    }
                    true
                }
                VK_DELETE => {
                    self.delete_error.clear();
                    let (s, _, _) = self.active_delete_field_mut();
                    s.clear();
                    true
                }
                0x56 if ctrl => {
                    if let Some(clip) = crate::platform::read_clipboard_text() {
                        self.delete_error.clear();
                        let (s, cap, letters_only) = self.active_delete_field_mut();
                        for ch in clip.chars() {
                            if s.len() >= cap {
                                break;
                            }
                            let ok = if letters_only {
                                ch.is_ascii_alphabetic()
                            } else {
                                ch.is_ascii_graphic()
                            };
                            if ok {
                                s.push(ch);
                            }
                        }
                    }
                    true
                }
                _ => false,
            },
        }
    }

    fn active_login_field_mut(&mut self) -> (&mut String, usize) {
        match self.focus {
            LoginField::Username => (&mut self.username, 39),
            LoginField::Password => (&mut self.password, 15),
            LoginField::Server => (&mut self.server, 63),
        }
    }

    fn active_create_field_mut(&mut self) -> (&mut String, usize, bool) {
        match self.create_focus {
            CreateField::Name => (&mut self.create_name, 39, true),
            CreateField::Password => (&mut self.create_password, 15, false),
            CreateField::Email => (&mut self.create_email, 79, false),
        }
    }

    fn active_delete_field_mut(&mut self) -> (&mut String, usize, bool) {
        match self.delete_focus {
            DeleteField::Name => (&mut self.delete_name, 39, true),
            DeleteField::Password => (&mut self.delete_password, 15, false),
            DeleteField::ConfirmName => (&mut self.delete_confirm, 39, true),
        }
    }

    pub fn handle_char(&mut self, ch: u32) {
        if self.pending != PendingAction::None || !(32..=126).contains(&ch) {
            return;
        }
        let c = ch as u8 as char;
        if c == ' ' {
            return;
        }

        match self.mode {
            LoginMode::Login => {
                self.error_msg.clear();
                let (s, cap) = self.active_login_field_mut();
                if s.len() < cap {
                    s.push(c);
                }
            }
            LoginMode::CreateCharacter => {
                self.create_error.clear();
                self.create_error_field = None;
                let (s, cap, letters_only) = self.active_create_field_mut();
                if letters_only && !c.is_ascii_alphabetic() {
                    return;
                }
                if s.len() < cap {
                    s.push(c);
                }
            }
            LoginMode::DeleteCharacter => {
                self.delete_error.clear();
                let (s, cap, letters_only) = self.active_delete_field_mut();
                if letters_only && !c.is_ascii_alphabetic() {
                    return;
                }
                if s.len() < cap {
                    s.push(c);
                }
            }
        }
    }

    pub fn split_server(&self) -> (String, i32) {
        let trimmed = self.server.trim();
        if let Some((host, port_str)) = trimmed.rsplit_once(':') {
            if let Ok(port) = port_str.parse::<i32>() {
                if (1..=65535).contains(&port) {
                    return (host.trim().to_string(), port);
                }
            }
        }
        let host = if trimmed.is_empty() { "127.0.0.1".to_string() } else { trimmed.to_string() };
        (host, 5556)
    }
}

#[cfg(test)]
#[path = "login_tests.rs"]
mod tests;
