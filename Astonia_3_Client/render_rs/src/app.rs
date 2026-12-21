//! Application entry point, Win32 window creation, CLI parsing, GPU login loop,
//! crash filter, and globals previously owned by `Astonia_3_Client/moac/main.c`.

use std::ffi::{c_char, c_void, CStr, CString};
use std::fs::OpenOptions;
use std::io::Write;
use std::net::{Ipv4Addr, ToSocketAddrs};
use std::ptr;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, RECT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleA;
use windows_sys::Win32::System::Threading::Sleep;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRect, CreateWindowExA, DestroyWindow, DispatchMessageA, GetForegroundWindow,
    GetSystemMetrics, LoadIconA, MessageBoxA, PeekMessageA, RegisterClassA,
    SetForegroundWindow, ShowWindow, SystemParametersInfoA, TranslateMessage, UnregisterClassA,
    CS_HREDRAW, CS_VREDRAW, MB_APPLMODAL, MB_ICONSTOP, MB_OK, MSG, PM_REMOVE, SM_CXSCREEN,
    SM_CYSCREEN, SPI_GETWORKAREA, SW_SHOW, WM_QUIT, WNDCLASSA, WS_OVERLAPPEDWINDOW, WS_POPUP,
};

use crate::audio::{init_sound, sound_exit};
use crate::display::text::dd_set_textfont;
use crate::display::window::{dd_exit, dd_init, dd_toggle_fullscreen, dd_toggle_widescreen, vid_init, DD_CFG, DD_STATS, VIEW};
use crate::game::overlays::UI_STATE;
use crate::gui::cmd::update_user_keys;
use crate::gui::event_loop::{main_exit, main_init, main_loop, main_wnd_proc};
use crate::gui::state::{VERSION, GUI_CFG};
use crate::util::{load_options, net_exit, net_init, rrandomize, save_options};
use crate::net::{NET, PLAYER_STATE};

// Resource IDs from `resource.h`
const IDC_RES1024: i32 = 116;
const IDC_RES1152: i32 = 117;
const IDC_RES1280: i32 = 119;

/// Application lifecycle, window handles, and user options previously in `main.c`.
pub struct AppState {
    pub quit: i32,
    pub quickstart: i32,
    pub mainwnd: HWND,
    pub instance: HINSTANCE,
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
    lastwnd: HWND,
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
            quickstart: 0,
            mainwnd: ptr::null_mut(),
            instance: ptr::null_mut(),
            opt_res: 800,
            reduce_light: 0,
            reduce_anim: 0,
            shade_walls: 1,
            shade_floor: 1,
            launcher_server,
            largetext: 0,
            vendor: 1,
            user_keys: [b'Q', b'W', b'E', b'A', b'S', b'D', b'Z', b'X', b'C', b'V'],
            save_pwd: 1,
            enable_sound: 1,
            lastwnd: ptr::null_mut(),
        }
    }
}

pub static mut APP: AppState = AppState::new();

extern "system" {
    fn timeBeginPeriod(u_period: u32) -> u32;
    fn timeEndPeriod(u_period: u32) -> u32;
    fn UpdateWindow(hwnd: HWND) -> i32;
    fn SetUnhandledExceptionFilter(
        lp_top_level_exception_filter: Option<unsafe extern "system" fn(*const c_void) -> i32>,
    ) -> *mut c_void;
}

unsafe extern "system" fn moac_crash_filter(_ep: *const c_void) -> i32 {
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

fn show_error_box(hwnd: HWND, text: &str) {
    let msg = CString::new(text).unwrap_or_else(|_| CString::new("Error").unwrap());
    unsafe {
        MessageBoxA(
            hwnd,
            msg.as_ptr() as *const u8,
            b"Error\0".as_ptr(),
            MB_APPLMODAL | MB_OK | MB_ICONSTOP,
        );
    }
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
            crate::RENDER_CFG.widescreen = 1;
            DD_CFG.windowed = 1;
        } else if lower == "w" {
            DD_CFG.windowed = 1;
        } else if lower == "s" {
            DD_CFG.usesysmem = 1;
        } else if lower == "2" {
            DD_CFG.scale = 2;
        } else if lower == "b" {
            NET.backup_server = 1;
        } else if lower == "c" {
            NET.backup_server = 2;
        } else if lower == "x" {
            // Legacy updater flag ignored in pure Rust client
        } else if lower == "u" {
            if let Some(val) = args.get(i + 1) {
                copy_str_to_buf(&mut *(&raw mut PLAYER_STATE.username), val);
                APP.quickstart = 1;
                i += 1;
            }
        } else if lower.starts_with('u') && flag.len() > 1 {
            copy_str_to_buf(&mut *(&raw mut PLAYER_STATE.username), &flag[1..]);
            APP.quickstart = 1;
        } else if lower == "p" {
            if let Some(val) = args.get(i + 1) {
                copy_str_to_buf(&mut *(&raw mut PLAYER_STATE.password), val);
                i += 1;
            }
        } else if lower.starts_with('p') && flag.len() > 1 {
            copy_str_to_buf(&mut *(&raw mut PLAYER_STATE.password), &flag[1..]);
        } else if lower.starts_with('t') {
            let rest = if flag.len() > 1 {
                &flag[1..]
            } else {
                i += 1;
                args.get(i).map(|s| s.as_str()).unwrap_or("0")
            };
            if let Ok(v) = rest.parse::<i32>() {
                crate::display::window::DD_CFG.maxtile = v;
            }
        } else if lower.starts_with('d') {
            let rest = if flag.len() > 1 {
                &flag[1..]
            } else {
                i += 1;
                args.get(i).map(|s| s.as_str()).unwrap_or("0")
            };
            let v = rest.parse::<i32>().unwrap_or(0);
            NET.developer_server = if v == 554433 { v } else { 0 };
        } else if lower == "y" {
            if let Some(val) = args.get(i + 1) {
                if let Some(ip) = resolve_ipv4(val) {
                    NET.sock_server = crate::util::validate_intra(ip);
                }
                i += 1;
            }
        } else if lower == "z" {
            if let Some(val) = args.get(i + 1) {
                if let Ok(p) = val.parse::<u16>() {
                    NET.sock_port = p;
                }
                i += 1;
            }
        } else if lower == "h" {
            if let Some(val) = args.get(i + 1) {
                copy_str_to_buf(&mut *(&raw mut NET.sock_user), val);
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

unsafe fn win_init(title: &str, width: i32, height: i32) -> i32 {
    APP.lastwnd = GetForegroundWindow();

    let class_name = b"MAINWNDMOAC\0";
    let wc = WNDCLASSA {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(main_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: APP.instance,
        hIcon: LoadIconA(APP.instance, 1 as *const u8),
        hCursor: ptr::null_mut(),
        hbrBackground: ptr::null_mut(),
        lpszMenuName: ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };
    RegisterClassA(&wc);

    let title_c = CString::new(title).unwrap_or_else(|_| CString::new("Astonia 3").unwrap());
    let wnd = if DD_CFG.windowed != 0 {
        let style = WS_OVERLAPPEDWINDOW;
        let mut wa = RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXSCREEN),
            bottom: GetSystemMetrics(SM_CYSCREEN),
        };
        SystemParametersInfoA(SPI_GETWORKAREA, 0, &mut wa as *mut RECT as *mut c_void, 0);

        let (winw, winh) = if crate::RENDER_CFG.widescreen != 0 {
            let waw = wa.right - wa.left;
            let wah = wa.bottom - wa.top;
            let mut w = (waw * 4) / 5;
            let mut h = (wah * 4) / 5;
            if w < 1066 {
                w = waw.min(1066);
            }
            if h < 640 {
                h = wah.min(640);
            }
            (w, h)
        } else {
            let mut r = RECT {
                left: 0,
                top: 0,
                right: width * DD_CFG.scale,
                bottom: height * DD_CFG.scale,
            };
            AdjustWindowRect(&mut r, style, 0);
            (r.right - r.left, r.bottom - r.top)
        };
        let posx = (wa.left + ((wa.right - wa.left) - winw) / 2).max(wa.left);
        let posy = (wa.top + ((wa.bottom - wa.top) - winh) / 2).max(wa.top);

        CreateWindowExA(
            0,
            class_name.as_ptr(),
            title_c.as_ptr() as *const u8,
            style,
            posx,
            posy,
            winw,
            winh,
            ptr::null_mut(),
            ptr::null_mut(),
            APP.instance,
            ptr::null(),
        )
    } else {
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        CreateWindowExA(
            0,
            class_name.as_ptr(),
            title_c.as_ptr() as *const u8,
            WS_POPUP,
            0,
            0,
            sw,
            sh,
            ptr::null_mut(),
            ptr::null_mut(),
            APP.instance,
            ptr::null(),
        )
    };

    if wnd.is_null() {
        return -1;
    }
    APP.mainwnd = wnd;
    if !crate::autotest::is_hidden() {
        SetFocus(wnd);
        ShowWindow(wnd, SW_SHOW);
        UpdateWindow(wnd);
    }
    0
}

unsafe fn win_exit() {
    if !APP.mainwnd.is_null() {
        DestroyWindow(APP.mainwnd);
    }
    UnregisterClassA(b"MAINWNDMOAC\0".as_ptr(), APP.instance);
    if DD_CFG.windowed == 0 && !APP.lastwnd.is_null() {
        SetForegroundWindow(APP.lastwnd);
    }
}

pub fn run_client() {
    unsafe {
        SetUnhandledExceptionFilter(Some(moac_crash_filter));
        APP.instance = GetModuleHandleA(ptr::null());

        load_options();
        let ret = parse_args();
        if ret != 0 {
            crate::log_fail!("ill command ({})", ret);
            return;
        }

        if PLAYER_STATE.username[0] == 0 || PLAYER_STATE.password[0] == 0 {
            APP.quickstart = 0;
        }

        if net_init() == -1 {
            show_error_box(ptr::null_mut(), "Can't Initialize Windows Networking Libraries.");
            return;
        }

        let (width, height) = match APP.opt_res {
            IDC_RES1024 => {
                VIEW.x_offset = (1024 - 800) / 2;
                VIEW.y_offset = (768 - 600) / 2;
                (1024, 768)
            }
            IDC_RES1152 => {
                VIEW.x_offset = (1152 - 800) / 2;
                VIEW.y_offset = (864 - 600) / 2;
                (1152, 864)
            }
            IDC_RES1280 => {
                VIEW.x_offset = (1280 - 800) / 2;
                VIEW.y_offset = (1024 - 600) / 2;
                (1280, 1024)
            }
            _ => {
                VIEW.x_offset = 0;
                VIEW.y_offset = 0;
                (800, 600)
            }
        };
        VIEW.x_max = VIEW.x_offset + 800;
        VIEW.y_max = VIEW.y_offset + 600;
        APP.shade_walls = 1;
        APP.shade_floor = 1;
        crate::display::window::DD_CFG.usealpha = 1;
        APP.reduce_light = 0;
        APP.reduce_anim = 0;
        GUI_CFG.lightquality = 3;

        rrandomize();

        let title = format!(
            "Astonia 3 v{}.{}.{}",
            (VERSION >> 16) & 255,
            (VERSION >> 8) & 255,
            VERSION & 255
        );
        if win_init(&title, width, height) == -1 {
            win_exit();
            show_error_box(ptr::null_mut(), "Can't Create a Window.");
            return;
        }

        if dd_init(width, height) == -1 {
            dd_exit();
            let err_s = c_bytes_to_string(&*(&raw const DD_STATS.dderr));
            show_error_box(
                APP.mainwnd,
                &format!("Can't Initialize Rust/wgpu Renderer\n{err_s}"),
            );
            win_exit();
            net_exit();
            return;
        }

        let mut srv_host = String::from("127.0.0.1");
        let mut srv_port = 5556i32;

        if crate::autotest::is_enabled() {
            APP.quickstart = 1;
        }
        if APP.quickstart == 0 {
            crate::hd_login_open(
                (&raw const PLAYER_STATE.username) as *const c_char,
                (&raw const PLAYER_STATE.password) as *const c_char,
                (&raw const APP.launcher_server) as *const c_char,
                APP.save_pwd,
                DD_CFG.windowed,
                crate::RENDER_CFG.widescreen,
                APP.enable_sound,
            );
            let mut lmsg: MSG = std::mem::zeroed();
            let mut tog_fs = 0i32;
            let mut tog_wide = 0i32;
            while crate::hd_login_active() != 0 && APP.quit == 0 {
                while PeekMessageA(&mut lmsg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if lmsg.message == WM_QUIT {
                        APP.quit = 1;
                        break;
                    }
                    TranslateMessage(&lmsg);
                    DispatchMessageA(&lmsg);
                }
                if APP.quit != 0 || crate::hd_login_active() == 0 {
                    break;
                }
                crate::hd_login_poll_actions(&mut tog_fs, &mut tog_wide);
                if tog_fs != 0 {
                    dd_toggle_fullscreen();
                    crate::hd_login_sync_display(DD_CFG.windowed, crate::RENDER_CFG.widescreen);
                }
                if tog_wide != 0 {
                    dd_toggle_widescreen();
                    crate::hd_login_sync_display(DD_CFG.windowed, crate::RENDER_CFG.widescreen);
                }
                crate::hd_login_render_frame();
                Sleep(14);
            }

            if APP.quit != 0 || crate::hd_login_result() != 1 {
                dd_exit();
                win_exit();
                net_exit();
                return;
            }

            let mut host_buf = [0u8; 80];
            let mut login_wide = if crate::RENDER_CFG.widescreen != 0 { 1 } else { 0 };
            crate::hd_login_get_result(
                (&raw mut PLAYER_STATE.username) as *mut c_char,
                40,
                (&raw mut PLAYER_STATE.password) as *mut c_char,
                16,
                host_buf.as_mut_ptr() as *mut c_char,
                80,
                &mut srv_port,
                &raw mut APP.save_pwd,
                &raw mut DD_CFG.windowed,
                &mut login_wide,
                &raw mut APP.enable_sound,
            );
            if login_wide == 0 {
                crate::RENDER_CFG.widescreen = 0;
            } else if crate::RENDER_CFG.widescreen == 0 {
                crate::RENDER_CFG.widescreen = 1;
            }
            srv_host = CStr::from_ptr(host_buf.as_ptr() as *const c_char)
                .to_string_lossy()
                .into_owned();
            let ls = format!("{srv_host}:{srv_port}");
            copy_str_to_buf(&mut *(&raw mut APP.launcher_server), &ls);
            save_options();
            VIEW.x_max = VIEW.x_offset + 800;
            VIEW.y_max = VIEW.y_offset + 600;
        } else {
            let ls = c_bytes_to_string(&*(&raw const APP.launcher_server));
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
            }
        }

        if let Some(ip) = resolve_ipv4(&srv_host) {
            NET.base_server = ip as i32;
            NET.target_server = ip as i32;
        }
        NET.target_port = srv_port;
        let ts = NET.target_server as u32;
        let tp = NET.target_port;
        crate::log_note!(
            "Launcher target server: {}.{}.{}.{}:{} ({})",
            (ts >> 24) & 255,
            (ts >> 16) & 255,
            (ts >> 8) & 255,
            ts & 255,
            tp,
            srv_host
        );

        if !crate::autotest::is_hidden() {
            init_sound(APP.mainwnd as *mut c_void);
        }
        vid_init();

        if APP.largetext != 0 {
            UI_STATE.namesize = 0;
            dd_set_textfont(1);
        }

        if main_init() == -1 {
            dd_exit();
            win_exit();
            net_exit();
            show_error_box(ptr::null_mut(), "Can't Initialize Program");
            return;
        }
        update_user_keys();

        timeBeginPeriod(1);
        main_loop();
        timeEndPeriod(1);

        main_exit();
        sound_exit();
        dd_exit();
        win_exit();
        net_exit();
    }
}
