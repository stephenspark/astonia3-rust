//! Cross-platform application entry point, `winit` event loop, CLI parsing,
//! login flow, and globals previously owned by `Astonia_3_Client/moac/main.c`.

use std::ffi::{c_char, CStr};
use std::net::{Ipv4Addr, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{Fullscreen, Window, WindowId};

use crate::audio::{init_sound, sound_exit};
use crate::display::text::dd_set_textfont;
use crate::display::window::{
    dd_cfg, dd_exit, dd_init, dd_stats, dd_toggle_fullscreen, dd_toggle_widescreen, vid_init,
    with_dd_cfg, with_view,
};
use crate::gui::cmd::update_user_keys;
use crate::gui::event_loop::{
    handle_char, handle_key_down, handle_mouse_button, handle_mouse_move, handle_mouse_wheel,
    handle_resize, main_exit, main_init, GameLoop,
};
use crate::gui::state::{with_gui_cfg, VERSION};
use crate::net::{player_state, with_player_state, NET};
use crate::platform;
use crate::util::{load_options, net_exit, net_init, rrandomize, save_options};

// Resource IDs from `resource.h`
const IDC_RES1024: i32 = 116;
const IDC_RES1152: i32 = 117;
const IDC_RES1280: i32 = 119;

/// Application lifecycle and user options previously in `main.c`.
pub struct AppState {
    pub quit: i32,
    pub return_to_login: i32,
    pub quickstart: i32,
    pub opt_res: i32,
    pub reduce_light: i32,
    pub reduce_anim: i32,
    pub shade_walls: i32,
    pub shade_floor: i32,
    pub launcher_server: [u8; 80],
    pub largetext: i32,
    pub vendor: i32,
    pub user_keys: [u8; 10],
    pub save_pwd: i32,
    pub enable_sound: i32,
}

impl AppState {
    pub const fn new() -> Self {
        let mut launcher_server = [0u8; 80];
        let s = b"127.0.0.1:5556";
        let mut i = 0;
        while i < s.len() {
            launcher_server[i] = s[i];
            i += 1;
        }
        Self {
            quit: 0,
            return_to_login: 0,
            quickstart: 0,
            opt_res: 800,
            reduce_light: 0,
            reduce_anim: 0,
            shade_walls: 1,
            shade_floor: 1,
            launcher_server,
            largetext: 0,
            vendor: 1,
            user_keys: *b"QWEASDZXCV",
            save_pwd: 1,
            enable_sound: 1,
        }
    }
}

use std::cell::RefCell;

thread_local! {
    pub static APP: RefCell<AppState> = const { RefCell::new(AppState::new()) };
}

#[cfg(windows)]
unsafe extern "system" {
    fn timeBeginPeriod(u_period: u32) -> u32;
    fn timeEndPeriod(u_period: u32) -> u32;
    fn SetUnhandledExceptionFilter(
        lp_top_level_exception_filter: Option<
            unsafe extern "system" fn(*const std::ffi::c_void) -> i32,
        >,
    ) -> *mut std::ffi::c_void;
}

#[cfg(windows)]
unsafe extern "system" fn moac_crash_filter(_ep: *const std::ffi::c_void) -> i32 {
    use std::fs::OpenOptions;
    use std::io::Write;
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("moac_crash.log") {
        let _ = writeln!(f, "CRASH: unhandled exception in Rust moac.exe");
    }
    0 // EXCEPTION_CONTINUE_SEARCH
}

fn c_bytes_to_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn copy_str_to_buf(dst: &mut [u8], s: &str) {
    dst.fill(0);
    let n = s.len().min(dst.len().saturating_sub(1));
    dst[..n].copy_from_slice(&s.as_bytes()[..n]);
}

fn resolve_ipv4(host: &str) -> Option<u32> {
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return Some(u32::from(ip));
    }
    let addr = format!("{host}:5556");
    addr.to_socket_addrs().ok()?.find_map(|sa| match sa {
        std::net::SocketAddr::V4(v4) => Some(u32::from(*v4.ip())),
        _ => None,
    })
}

unsafe fn parse_args() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if !a.starts_with('-') {
            return -2;
        }
        let flag = &a[1..];
        let lower = flag.to_ascii_lowercase();
        if lower == "ultrawide" || lower == "wide" {
            crate::with_render_cfg(|c| c.widescreen = 1);
            with_dd_cfg(|c| c.windowed = 1);
        } else if lower == "server" {
            if let Some(val) = args.get(i + 1) {
                APP.with_borrow_mut(|app| copy_str_to_buf(&mut app.launcher_server, val));
                i += 1;
            }
        } else if lower == "w" {
            with_dd_cfg(|c| c.windowed = 1);
        } else if lower == "s" {
            with_dd_cfg(|c| c.usesysmem = 1);
        } else if lower == "2" {
            with_dd_cfg(|c| c.scale = 2);
        } else if lower == "b" {
            NET.with_borrow_mut(|n| n.backup_server = 1);
        } else if lower == "c" {
            NET.with_borrow_mut(|n| n.backup_server = 2);
        } else if lower == "x" {
            // Legacy updater flag ignored in pure Rust client
        } else if lower == "u" {
            if let Some(val) = args.get(i + 1) {
                with_player_state(|p| copy_str_to_buf(&mut p.username, val));
                APP.with_borrow_mut(|app| app.quickstart = 1);
                i += 1;
            }
        } else if lower.starts_with('u') && flag.len() > 1 {
            with_player_state(|p| copy_str_to_buf(&mut p.username, &flag[1..]));
            APP.with_borrow_mut(|app| app.quickstart = 1);
        } else if lower == "p" {
            if let Some(val) = args.get(i + 1) {
                with_player_state(|p| copy_str_to_buf(&mut p.password, val));
                i += 1;
            }
        } else if lower.starts_with('p') && flag.len() > 1 {
            with_player_state(|p| copy_str_to_buf(&mut p.password, &flag[1..]));
        } else if lower.starts_with('t') {
            let rest = if flag.len() > 1 {
                &flag[1..]
            } else {
                i += 1;
                args.get(i).map(|s| s.as_str()).unwrap_or("0")
            };
            if let Ok(v) = rest.parse::<i32>() {
                crate::display::window::with_dd_cfg(|c| c.maxtile = v);
            }
        } else if lower.starts_with('d') {
            let rest = if flag.len() > 1 {
                &flag[1..]
            } else {
                i += 1;
                args.get(i).map(|s| s.as_str()).unwrap_or("0")
            };
            let v = rest.parse::<i32>().unwrap_or(0);
            NET.with_borrow_mut(|n| n.developer_server = if v == 554433 { v } else { 0 });
        } else if lower == "y" {
            if let Some(val) = args.get(i + 1) {
                if let Some(ip) = resolve_ipv4(val) {
                    NET.with_borrow_mut(|n| n.sock_server = crate::util::validate_intra(ip));
                }
                i += 1;
            }
        } else if lower == "z" {
            if let Some(val) = args.get(i + 1) {
                if let Ok(p) = val.parse::<u16>() {
                    NET.with_borrow_mut(|n| n.sock_port = p);
                }
                i += 1;
            }
        } else if lower == "h" {
            if let Some(val) = args.get(i + 1) {
                NET.with_borrow_mut(|n| copy_str_to_buf(&mut n.sock_user, val));
                i += 1;
            }
        } else if lower == "g" || lower == "f" || lower == "e" || lower == "a" {
            // Ignored legacy developer/editor flags
        } else {
            return -1;
        }
        i += 1;
    }
    0
}

enum ClientPhase {
    Init,
    Login,
    Game(GameLoop),
    Done,
}

struct ClientApp {
    title: String,
    width: i32,
    height: i32,
    login_shot: Option<String>,
    phase: ClientPhase,
    window: Option<Arc<Window>>,
    dd_initialized: bool,
    game_initialized: bool,
    next_login_ms: Instant,
}

impl ClientApp {
    fn begin_game(&mut self, mut srv_host: String, mut srv_port: i32) -> bool {
        if srv_host.is_empty() {
            let ls = APP.with_borrow(|app| c_bytes_to_string(&app.launcher_server));
            if let Some((h, p)) = ls.rsplit_once(':') {
                if !h.is_empty() {
                    srv_host = h.to_string();
                }
                if let Ok(pv) = p.parse::<i32>() {
                    if pv > 0 {
                        srv_port = pv;
                    }
                }
            } else if !ls.is_empty() {
                srv_host = ls;
            } else {
                srv_host = String::from("127.0.0.1");
            }
        }

        if let Some(ip) = resolve_ipv4(&srv_host) {
            NET.with_borrow_mut(|n| {
                n.base_server = ip as i32;
                n.target_server = ip as i32;
            });
        }
        let (ts, tp) = NET.with_borrow_mut(|n| {
            n.target_port = srv_port;
            (n.target_server as u32, n.target_port)
        });
        crate::log_note!(
            "Launcher target server: {}.{}.{}.{}:{} ({})",
            (ts >> 24) & 255,
            (ts >> 16) & 255,
            (ts >> 8) & 255,
            ts & 255,
            tp,
            srv_host
        );

        let enable_sound = APP.with_borrow(|app| app.enable_sound != 0);
        if !crate::autotest::is_hidden() && enable_sound {
            init_sound(std::ptr::null_mut());
        }
        vid_init();

        if APP.with_borrow(|app| app.largetext != 0) {
            dd_set_textfont(1);
        }

        if main_init() == -1 {
            eprintln!("ERROR: Can't Initialize Program");
            return false;
        }
        update_user_keys();
        self.game_initialized = true;
        self.phase = ClientPhase::Game(GameLoop::new());
        true
    }

    fn return_to_login_screen(&mut self) {
        crate::util::save_modern_settings();
        if let ClientPhase::Game(ref mut gl) = self.phase {
            gl.shutdown();
        }
        if self.game_initialized {
            main_exit();
            sound_exit();
            self.game_initialized = false;
        }
        crate::hd_clear_disconnect_overlay();
        crate::net::bzero_client(1);
        crate::with_render_cfg(|c| {
            c.show_overlay = 0;
            c.drawer_mode = 0;
            c.chat_focused = 0;
        });
        NET.with_borrow_mut(|n| {
            n.kicked_out = 0;
            n.sockstate = 0;
            n.socktime = 0;
            n.login_done = 0;
            n.disconnect_reason.fill(0);
        });
        with_player_state(|p| {
            p.originx = 0;
            p.originy = 0;
        });
        APP.with_borrow_mut(|app| app.return_to_login = 0);
        let (launcher_server, save_pwd, enable_sound) =
            APP.with_borrow(|app| (app.launcher_server, app.save_pwd, app.enable_sound));
        let ps = player_state();
        unsafe {
            crate::hd_login_open(
                ps.username.as_ptr() as *const c_char,
                ps.password.as_ptr() as *const c_char,
                launcher_server.as_ptr() as *const c_char,
                save_pwd,
                dd_cfg().windowed,
                crate::render_cfg().widescreen,
                enable_sound,
            );
        }
        self.phase = ClientPhase::Login;
        self.next_login_ms = Instant::now();
    }

    fn cleanup(&mut self) {
        crate::util::save_modern_settings();
        if let ClientPhase::Game(ref mut gl) = self.phase {
            gl.shutdown();
        }
        if self.game_initialized {
            main_exit();
            sound_exit();
            self.game_initialized = false;
        }
        if self.dd_initialized {
            dd_exit();
            self.dd_initialized = false;
        }
        platform::clear_window();
        self.window = None;
        self.phase = ClientPhase::Done;
    }
}

impl ApplicationHandler for ClientApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let hidden = crate::autotest::is_hidden();
        let windowed = dd_cfg().windowed != 0;
        let widescreen = crate::render_cfg().widescreen != 0;
        let scale = dd_cfg().scale.max(1);

        let (init_w, init_h) = if widescreen {
            if let Some(mon) = event_loop.primary_monitor() {
                let sz = mon.size();
                let sf = mon.scale_factor();
                let lw = (sz.width as f64 / sf) as i32;
                let lh = (sz.height as f64 / sf) as i32;
                (((lw * 4) / 5).max(1066), ((lh * 4) / 5).max(640))
            } else {
                (1280, 720)
            }
        } else {
            (self.width * scale, self.height * scale)
        };

        let mut attrs = Window::default_attributes()
            .with_title(&self.title)
            .with_visible(!hidden)
            .with_inner_size(LogicalSize::new(init_w as f64, init_h as f64))
            .with_window_icon(platform::load_app_icon());
        if !windowed && !hidden {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }

        let win = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("ERROR: Can't Create a Window: {e}");
                APP.with_borrow_mut(|app| app.quit = 1);
                event_loop.exit();
                return;
            }
        };

        platform::set_window(win.clone(), !windowed && !hidden);
        platform::init_custom_cursors(event_loop);
        self.window = Some(win);

        if dd_init(self.width, self.height) == -1 {
            let err_s = c_bytes_to_string(&dd_stats().dderr);
            eprintln!("ERROR: Can't Initialize Rust/wgpu Renderer\n{err_s}");
            APP.with_borrow_mut(|app| app.quit = 1);
            self.cleanup();
            event_loop.exit();
            return;
        }
        self.dd_initialized = true;
        crate::util::load_modern_settings();

        unsafe {
            if self.login_shot.is_some() {
                APP.with_borrow_mut(|app| app.quickstart = 0);
            } else if crate::autotest::is_enabled() {
                APP.with_borrow_mut(|app| app.quickstart = 1);
            }

            let (quickstart, launcher_server, save_pwd, enable_sound) = APP.with_borrow(|app| {
                (app.quickstart, app.launcher_server, app.save_pwd, app.enable_sound)
            });
            if quickstart == 0 {
                let ps = player_state();
                crate::hd_login_open(
                    ps.username.as_ptr() as *const c_char,
                    ps.password.as_ptr() as *const c_char,
                    launcher_server.as_ptr() as *const c_char,
                    save_pwd,
                    dd_cfg().windowed,
                    crate::render_cfg().widescreen,
                    enable_sound,
                );
                if let Some(shot_path) = self.login_shot.take() {
                    if let Ok(mode) = std::env::var("MOAC_LOGIN_SHOT_MODE") {
                        crate::hd_login_set_shot_mode(mode.trim());
                    }
                    crate::hd_login_render_frame();
                    crate::hd_request_screenshot(&shot_path);
                    crate::hd_login_render_frame();
                    self.cleanup();
                    event_loop.exit();
                    return;
                }
                self.phase = ClientPhase::Login;
                self.next_login_ms = Instant::now();
            } else if !self.begin_game(String::new(), 5556) {
                APP.with_borrow_mut(|app| app.quit = 1);
                self.cleanup();
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                APP.with_borrow_mut(|app| app.quit = 1);
                self.cleanup();
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                handle_resize(size.width as i32, size.height as i32);
            }
            WindowEvent::Focused(focused) => {
                platform::set_focused(focused);
            }
            WindowEvent::ModifiersChanged(mods) => {
                let s = mods.state();
                platform::set_modifiers(s.shift_key(), s.control_key(), s.alt_key());
            }
            WindowEvent::CursorMoved { position, .. } => {
                handle_mouse_move(position.x as i32, position.y as i32);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let btn = match button {
                    MouseButton::Left => Some(0),
                    MouseButton::Right => Some(1),
                    MouseButton::Middle => Some(2),
                    _ => None,
                };
                if let Some(b) = btn {
                    handle_mouse_button(b, state == ElementState::Pressed);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let units = match delta {
                    MouseScrollDelta::LineDelta(_, y) => (y * 120.0) as i32,
                    MouseScrollDelta::PixelDelta(pos) => (pos.y * 4.0) as i32,
                };
                handle_mouse_wheel(units);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    let mut consumed = false;
                    if let PhysicalKey::Code(code) = event.physical_key {
                        if let Some(vk) = platform::keycode_to_vk(code) {
                            consumed = handle_key_down(vk);
                        }
                    }
                    if !event.repeat && !consumed && !platform::alt_down() && !platform::ctrl_down()
                    {
                        if let Some(text) = event.text {
                            for ch in text.chars() {
                                handle_char(ch);
                            }
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if matches!(self.phase, ClientPhase::Login) {
                    crate::hd_login_render_frame();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if APP.with_borrow(|app| app.quit != 0) {
            self.cleanup();
            event_loop.exit();
            return;
        }

        match &mut self.phase {
            ClientPhase::Login => unsafe {
                if crate::hd_login_active() == 0 {
                    if crate::hd_login_result() != 1 {
                        self.cleanup();
                        event_loop.exit();
                        return;
                    }
                    let mut host_buf = [0u8; 80];
                    let mut srv_port = 5556i32;
                    let mut login_wide = if crate::render_cfg().widescreen != 0 { 1 } else { 0 };
                    let mut win_flag = dd_cfg().windowed;
                    APP.with_borrow_mut(|app| {
                        with_player_state(|p| {
                            crate::hd_login_get_result(
                                p.username.as_mut_ptr() as *mut c_char,
                                40,
                                p.password.as_mut_ptr() as *mut c_char,
                                16,
                                host_buf.as_mut_ptr() as *mut c_char,
                                80,
                                &mut srv_port,
                                &mut app.save_pwd,
                                &mut win_flag,
                                &mut login_wide,
                                &mut app.enable_sound,
                            );
                        });
                    });
                    with_dd_cfg(|c| c.windowed = win_flag);
                    if login_wide == 0 {
                        crate::with_render_cfg(|c| c.widescreen = 0);
                    } else if crate::render_cfg().widescreen == 0 {
                        crate::with_render_cfg(|c| c.widescreen = 1);
                    }
                    let srv_host = CStr::from_ptr(host_buf.as_ptr() as *const c_char)
                        .to_string_lossy()
                        .into_owned();
                    let ls = format!("{srv_host}:{srv_port}");
                    APP.with_borrow_mut(|app| copy_str_to_buf(&mut app.launcher_server, &ls));
                    save_options();
                    with_view(|v| {
                        v.x_max = v.x_offset + 800;
                        v.y_max = v.y_offset + 600;
                    });

                    if !self.begin_game(srv_host, srv_port) {
                        APP.with_borrow_mut(|app| app.quit = 1);
                        self.cleanup();
                        event_loop.exit();
                    } else {
                        event_loop.set_control_flow(ControlFlow::Poll);
                    }
                    return;
                }

                let mut tog_fs = 0i32;
                let mut tog_wide = 0i32;
                crate::hd_login_poll_actions(&mut tog_fs, &mut tog_wide);
                if tog_fs != 0 {
                    dd_toggle_fullscreen();
                    crate::hd_login_sync_display(dd_cfg().windowed, crate::render_cfg().widescreen);
                }
                if tog_wide != 0 {
                    dd_toggle_widescreen();
                    crate::hd_login_sync_display(dd_cfg().windowed, crate::render_cfg().widescreen);
                }

                let now = Instant::now();
                if now >= self.next_login_ms {
                    crate::hd_login_render_frame();
                    self.next_login_ms = now + Duration::from_millis(14);
                }
                event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_login_ms));
            },
            ClientPhase::Game(gl) => {
                let wake = gl.step();
                if APP.with_borrow(|app| app.quit != 0) {
                    self.cleanup();
                    event_loop.exit();
                    return;
                }
                if APP.with_borrow(|app| app.return_to_login != 0) {
                    self.return_to_login_screen();
                    event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_login_ms));
                    return;
                }
                event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
            }
            ClientPhase::Init | ClientPhase::Done => {}
        }
    }
}

pub fn run_client() {
    unsafe {
        #[cfg(windows)]
        SetUnhandledExceptionFilter(Some(moac_crash_filter));

        // Self-locate assets/ relative to the executable when launched from any directory.
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if dir.join("assets").is_dir() {
                    let _ = std::env::set_current_dir(dir);
                }
            }
        }
        with_dd_cfg(|c| c.usesysmem = 1);

        load_options();
        let ret = parse_args();
        if ret != 0 {
            crate::log_fail!("ill command ({})", ret);
            return;
        }

        if player_state().username[0] == 0 || player_state().password[0] == 0 {
            APP.with_borrow_mut(|app| app.quickstart = 0);
        }

        if net_init() == -1 {
            eprintln!("ERROR: Can't Initialize Networking Libraries.");
            return;
        }

        let opt_res = APP.with_borrow(|app| app.opt_res);
        let (width, height) = match opt_res {
            IDC_RES1024 => {
                with_view(|v| {
                    v.x_offset = (1024 - 800) / 2;
                    v.y_offset = (768 - 600) / 2;
                });
                (1024, 768)
            }
            IDC_RES1152 => {
                with_view(|v| {
                    v.x_offset = (1152 - 800) / 2;
                    v.y_offset = (864 - 600) / 2;
                });
                (1152, 864)
            }
            IDC_RES1280 => {
                with_view(|v| {
                    v.x_offset = (1280 - 800) / 2;
                    v.y_offset = (1024 - 600) / 2;
                });
                (1280, 1024)
            }
            _ => {
                with_view(|v| {
                    v.x_offset = 0;
                    v.y_offset = 0;
                });
                (800, 600)
            }
        };
        with_view(|v| {
            v.x_max = v.x_offset + 800;
            v.y_max = v.y_offset + 600;
        });
        APP.with_borrow_mut(|app| {
            app.shade_walls = 1;
            app.shade_floor = 1;
            app.reduce_light = 0;
            app.reduce_anim = 0;
        });
        crate::display::window::with_dd_cfg(|c| c.usealpha = 1);
        with_gui_cfg(|c| c.lightquality = 3);

        rrandomize();

        let title = format!(
            "Astonia 3 v{}.{}.{}",
            (VERSION >> 16) & 255,
            (VERSION >> 8) & 255,
            VERSION & 255
        );
        let login_shot = std::env::var("MOAC_LOGIN_SHOT").ok().filter(|v| !v.is_empty());

        let event_loop = match EventLoop::new() {
            Ok(el) => el,
            Err(e) => {
                eprintln!("ERROR: Failed to create winit event loop: {e}");
                net_exit();
                return;
            }
        };

        #[cfg(windows)]
        timeBeginPeriod(1);

        let mut app = ClientApp {
            title,
            width,
            height,
            login_shot,
            phase: ClientPhase::Init,
            window: None,
            dd_initialized: false,
            game_initialized: false,
            next_login_ms: Instant::now(),
        };
        let _ = event_loop.run_app(&mut app);
        app.cleanup();

        #[cfg(windows)]
        timeEndPeriod(1);

        net_exit();
    }
}
