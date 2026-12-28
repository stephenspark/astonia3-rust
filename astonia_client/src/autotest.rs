//! Opt-in headless/scripted autotest harness controlled by `MOAC_AUTOTEST`
//! and/or an interactive localhost TCP control channel via `MOAC_AUTOTEST_ADDR`.
//!
//! Example:
//!   MOAC_HIDDEN=1
//!   MOAC_AUTOTEST="wait 2000; move -8 0; wait 2500; move 8 0; wait 2500; shot ../shot.png; stats; quit"
//!
//! Interactive mode:
//!   MOAC_HIDDEN=1 MOAC_AUTOTEST_ADDR=127.0.0.1:0
//!   Logs `autotest: listening on 127.0.0.1:<port>` to stdout and `autotest.log`.
//!   Send newline-delimited commands (`state`, `ping`, or any command verb below).
//!
//! Commands (semicolon-separated in `MOAC_AUTOTEST`, or newline-delimited on TCP):
//!   - `wait <ms>`        Wait `ms` milliseconds while pumping ticks & frames
//!   - `move <dx> <dy>`   Walk relative to current `(originx, originy)`
//!   - `attack <x> <y>`   Send `CL_KILL` for the character at world tile `(x, y)`
//!   - `take <x> <y>`     Send `CL_TAKE` for world tile `(x, y)`
//!   - `use <x> <y>`      Send `CL_USE` for world tile `(x, y)`
//!   - `give <x> <y>`     Send `CL_GIVE` (cursor item) to the character at `(x, y)`
//!   - `inv_use <slot>`   Send `CL_USE_INV` for inventory slot `slot`
//!   - `swap <slot>`      Send `CL_SWAP` for inventory slot `slot`
//!   - `zoom <f32>`       Set `render_cfg().zoom` (clamped `0.75..=2.0`)
//!   - `say <text>`       Send chat/slash command via `cmd_text`
//!   - `shot <path.png>`  Capture the next rendered frame to PNG
//!   - `stats`            Write current state metrics to stdout and `autotest.log`
//!   - `quit`             Exit cleanly

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::app::APP;
use crate::display::window::{dd_logical_to_window, view};
use crate::gui::event_loop::{
    handle_char, handle_key_down, handle_mouse_button, handle_mouse_move, handle_mouse_wheel,
    handle_resize,
};
use crate::gui::layout::gui_get_modern_drawer_rects;
use crate::gui::math::mtos;
use crate::gui::state::{gui_panel, sel, set_cmd_states};
use crate::net::protocol::{
    CL_BLESS, CL_FIREBALL, CL_FLASH, CL_FREEZE, CL_HEAL, CL_MAGICSHIELD, CL_WARCRY,
    cmd_getquestlog, cmd_give, cmd_kill, cmd_move, cmd_raise, cmd_some_spell, cmd_swap, cmd_take,
    cmd_text, cmd_use, cmd_use_inv,
};
use crate::net::server_map::{DIST, MAPDX, MAPDY};
use crate::net::{CON, NET, SYNC, WORLD, player_state};
use crate::platform::{
    VK_BACK, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6,
    VK_F7, VK_F8, VK_F9, VK_F10, VK_F11, VK_F12, VK_HOME, VK_INSERT, VK_LEFT, VK_NEXT, VK_PRIOR,
    VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};
use crate::{render_cfg, with_render_cfg};

static FORCE_SHIFT: AtomicBool = AtomicBool::new(false);
static FORCE_CTRL: AtomicBool = AtomicBool::new(false);
static FORCE_ALT: AtomicBool = AtomicBool::new(false);

#[derive(Debug, PartialEq)]
enum Step {
    Wait(u64),
    Move(i32, i32),
    Attack(i32, i32),
    Take(i32, i32),
    Use(i32, i32),
    Give(i32, i32),
    InvUse(i32),
    Swap(i32),
    Zoom(f32),
    Say(String),
    Shot(String),
    Stats,
    Drawer(i32),
    Menu(i32),
    Help(i32),
    Quest(i32),
    GetQuestLog,
    Shift(bool),
    Alt(bool),
    Ctrl(bool),
    Mouse(i32, i32),
    Click(i32, i32),
    RClick(i32, i32),
    LDown(i32, i32),
    LUp(i32, i32),
    RDown(i32, i32),
    RUp(i32, i32),
    Drag(i32, i32, i32, i32),
    Wheel(i32, i32, i32),
    Key(i32),
    TypeText(String),
    Resize(i32, i32),
    Trace(u64),
    Popup(String),
    Hover(String),
    F12Tab(i32),
    Cast(String, i32, i32),
    Raise(i32),
    ReloadHd,
    Hd(bool),
    Quit,
}

struct AutoTestState {
    initialized: bool,
    enabled: bool,
    hidden: bool,
    steps: VecDeque<Step>,
    wait_until: Option<Instant>,
    logged_in_seen: bool,
    trace_until: Option<Instant>,
    trace_lines: Vec<String>,
    listener: Option<TcpListener>,
    client: Option<TcpStream>,
    rx_buf: Vec<u8>,
}

impl AutoTestState {
    const fn new() -> Self {
        Self {
            initialized: false,
            enabled: false,
            hidden: false,
            steps: VecDeque::new(),
            wait_until: None,
            logged_in_seen: false,
            trace_until: None,
            trace_lines: Vec::new(),
            listener: None,
            client: None,
            rx_buf: Vec::new(),
        }
    }
}

static AUTOTEST: OnceLock<Mutex<AutoTestState>> = OnceLock::new();

fn state() -> &'static Mutex<AutoTestState> {
    AUTOTEST.get_or_init(|| Mutex::new(AutoTestState::new()))
}

fn parse_script(spec: &str) -> VecDeque<Step> {
    let mut out = VecDeque::new();
    for raw in spec.split(';') {
        let cmd = raw.trim();
        if cmd.is_empty() {
            continue;
        }
        let mut parts = cmd.splitn(2, char::is_whitespace);
        let verb = parts.next().unwrap_or("").to_ascii_lowercase();
        let rest = parts.next().unwrap_or("").trim();
        match verb.as_str() {
            "wait" => {
                if let Ok(ms) = rest.parse::<u64>() {
                    out.push_back(Step::Wait(ms));
                }
            }
            "move" => {
                let mut coords = rest.split_whitespace();
                if let (Some(dx), Some(dy)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::Move(dx, dy));
                }
            }
            "attack" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x), Some(y)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::Attack(x, y));
                }
            }
            "take" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x), Some(y)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::Take(x, y));
                }
            }
            "use" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x), Some(y)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::Use(x, y));
                }
            }
            "give" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x), Some(y)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::Give(x, y));
                }
            }
            "inv_use" => {
                if let Ok(slot) = rest.parse::<i32>() {
                    out.push_back(Step::InvUse(slot));
                }
            }
            "swap" => {
                if let Ok(slot) = rest.parse::<i32>() {
                    out.push_back(Step::Swap(slot));
                }
            }
            "zoom" => {
                if let Ok(z) = rest.parse::<f32>() {
                    out.push_back(Step::Zoom(z.clamp(0.75, 2.0)));
                }
            }
            "say" => {
                if !rest.is_empty() {
                    out.push_back(Step::Say(rest.to_string()));
                }
            }
            "shot" => {
                if !rest.is_empty() {
                    out.push_back(Step::Shot(rest.to_string()));
                }
            }
            "stats" => out.push_back(Step::Stats),
            "drawer" => {
                if let Ok(v) = rest.parse::<i32>() {
                    out.push_back(Step::Drawer(v));
                }
            }
            "menu" => {
                if let Ok(v) = rest.parse::<i32>() {
                    out.push_back(Step::Menu(v));
                }
            }
            "help" => {
                if let Ok(v) = rest.parse::<i32>() {
                    out.push_back(Step::Help(v));
                }
            }
            "quest" => {
                if let Ok(v) = rest.parse::<i32>() {
                    out.push_back(Step::Quest(v));
                }
            }
            "getquestlog" => out.push_back(Step::GetQuestLog),
            "shift" => {
                if let Ok(v) = rest.parse::<i32>() {
                    out.push_back(Step::Shift(v != 0));
                }
            }
            "alt" => {
                if let Ok(v) = rest.parse::<i32>() {
                    out.push_back(Step::Alt(v != 0));
                }
            }
            "ctrl" => {
                if let Ok(v) = rest.parse::<i32>() {
                    out.push_back(Step::Ctrl(v != 0));
                }
            }
            "mouse" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x), Some(y)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::Mouse(x, y));
                }
            }
            "click" | "lclick" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x), Some(y)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::Click(x, y));
                }
            }
            "rclick" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x), Some(y)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::RClick(x, y));
                }
            }
            "ldown" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x), Some(y)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::LDown(x, y));
                }
            }
            "lup" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x), Some(y)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::LUp(x, y));
                }
            }
            "rdown" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x), Some(y)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::RDown(x, y));
                }
            }
            "rup" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x), Some(y)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::RUp(x, y));
                }
            }
            "drag" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x1), Some(y1), Some(x2), Some(y2)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::Drag(x1, y1, x2, y2));
                }
            }
            "wheel" => {
                let mut coords = rest.split_whitespace();
                if let (Some(x), Some(y), Some(d)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::Wheel(x, y, d));
                }
            }
            "key" => {
                if let Some(vk) = parse_key_name(rest) {
                    out.push_back(Step::Key(vk));
                } else {
                    log_line(&format!("autotest: unknown key '{rest}'"));
                }
            }
            "type" => {
                if !rest.is_empty() {
                    out.push_back(Step::TypeText(rest.to_string()));
                }
            }
            "resize" => {
                let mut coords = rest.split_whitespace();
                if let (Some(w), Some(h)) = (
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                    coords.next().and_then(|s| s.parse::<i32>().ok()),
                ) {
                    out.push_back(Step::Resize(w.max(320), h.max(240)));
                }
            }
            "trace" => {
                if let Ok(ms) = rest.parse::<u64>() {
                    out.push_back(Step::Trace(ms));
                }
            }
            "popup" => {
                if !rest.is_empty() {
                    out.push_back(Step::Popup(rest.to_string()));
                }
            }
            "hover" => {
                if !rest.is_empty() {
                    out.push_back(Step::Hover(rest.to_string()));
                }
            }
            "f12tab" => {
                if let Ok(v) = rest.parse::<i32>() {
                    out.push_back(Step::F12Tab(v.clamp(0, 3)));
                }
            }
            "cast" => {
                let mut parts = rest.split_whitespace();
                if let Some(spell) = parts.next() {
                    let dx = parts.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
                    let dy = parts.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
                    out.push_back(Step::Cast(spell.to_ascii_lowercase(), dx, dy));
                }
            }
            "raise" => {
                if let Ok(v) = rest.parse::<i32>() {
                    out.push_back(Step::Raise(v));
                }
            }
            "reload_hd" => out.push_back(Step::ReloadHd),
            "hd" => {
                let on = matches!(rest.to_ascii_lowercase().as_str(), "on" | "1" | "true");
                out.push_back(Step::Hd(on));
            }
            "quit" => out.push_back(Step::Quit),
            _ => log_line(&format!("autotest: ignoring unknown command '{cmd}'")),
        }
    }
    out
}

fn log_path() -> String {
    std::env::var("MOAC_AUTOTEST_LOG")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "autotest.log".to_string())
}

fn log_line(msg: &str) {
    println!("{msg}");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path()) {
        let _ = writeln!(f, "{msg}");
    }
}

pub fn init_from_env() {
    let Ok(mut st) = state().lock() else {
        return;
    };
    if st.initialized {
        return;
    }
    st.initialized = true;
    st.hidden = std::env::var("MOAC_HIDDEN")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let lp = log_path();
    let mut cleared_log = false;
    if let Ok(spec) = std::env::var("MOAC_AUTOTEST") {
        let steps = parse_script(&spec);
        if !steps.is_empty() {
            st.enabled = true;
            st.steps = steps;
            let _ = std::fs::remove_file(&lp);
            cleared_log = true;
            log_line(&format!("autotest: loaded {} steps (hidden={})", st.steps.len(), st.hidden));
        }
    }
    if let Ok(addr) = std::env::var("MOAC_AUTOTEST_ADDR") {
        let trimmed = addr.trim();
        if !trimmed.is_empty() {
            if !cleared_log {
                let _ = std::fs::remove_file(&lp);
            }
            match TcpListener::bind(trimmed) {
                Ok(listener) => {
                    let _ = listener.set_nonblocking(true);
                    let bound = listener
                        .local_addr()
                        .map(|a| a.to_string())
                        .unwrap_or_else(|_| trimmed.to_string());
                    st.listener = Some(listener);
                    st.enabled = true;
                    log_line(&format!("autotest: listening on {bound} (hidden={})", st.hidden));
                }
                Err(e) => {
                    log_line(&format!("autotest: failed to bind '{trimmed}': {e}"));
                }
            }
        }
    }
}

pub fn is_enabled() -> bool {
    init_from_env();
    state().lock().map(|st| st.enabled).unwrap_or(false)
}

pub fn is_hidden() -> bool {
    init_from_env();
    state().lock().map(|st| st.hidden).unwrap_or(false)
}

pub fn force_shift() -> bool {
    FORCE_SHIFT.load(Ordering::Relaxed)
}

pub fn force_alt() -> bool {
    FORCE_ALT.load(Ordering::Relaxed)
}

pub fn force_ctrl() -> bool {
    FORCE_CTRL.load(Ordering::Relaxed)
}

fn parse_key_name(raw: &str) -> Option<i32> {
    let k = raw.trim().to_ascii_lowercase();
    match k.as_str() {
        "esc" | "escape" => Some(VK_ESCAPE),
        "tab" => Some(VK_TAB),
        "enter" | "return" => Some(VK_RETURN),
        "space" => Some(VK_SPACE),
        "backspace" | "bs" => Some(VK_BACK),
        "delete" | "del" => Some(VK_DELETE),
        "home" => Some(VK_HOME),
        "end" => Some(VK_END),
        "ins" | "insert" => Some(VK_INSERT),
        "left" => Some(VK_LEFT),
        "right" => Some(VK_RIGHT),
        "up" => Some(VK_UP),
        "down" => Some(VK_DOWN),
        "pgup" | "pageup" => Some(VK_PRIOR),
        "pgdn" | "pagedown" => Some(VK_NEXT),
        "f1" => Some(VK_F1),
        "f2" => Some(VK_F2),
        "f3" => Some(VK_F3),
        "f4" => Some(VK_F4),
        "f5" => Some(VK_F5),
        "f6" => Some(VK_F6),
        "f7" => Some(VK_F7),
        "f8" => Some(VK_F8),
        "f9" => Some(VK_F9),
        "f10" => Some(VK_F10),
        "f11" => Some(VK_F11),
        "f12" => Some(VK_F12),
        _ => {
            if k.len() == 1 {
                let b = k.as_bytes()[0];
                if b.is_ascii_lowercase() {
                    return Some((b - b'a' + b'A') as i32);
                }
                if b.is_ascii_digit() {
                    return Some(b as i32);
                }
            }
            k.parse::<i32>().ok()
        }
    }
}

fn synthetic_mouse_move_logical(lx: i32, ly: i32) {
    let (mut sx, mut sy) = (lx, ly);
    dd_logical_to_window(lx, ly, &mut sx, &mut sy);
    handle_mouse_move(sx, sy);
    unsafe {
        set_cmd_states();
    }
}

fn project_tile_logical(mx: i32, my: i32, y_lift: f32) -> (i32, i32) {
    let (mut scrx, mut scry) = (0, 0);
    mtos(mx, my, &mut scrx, &mut scry);
    let v = view();
    let z = render_cfg().zoom;
    let bx = (scrx + v.x_offset) as f32;
    let by = (scry + v.y_offset) as f32 - y_lift;
    let px = 400.0 + v.x_offset as f32;
    let py = 270.0 + v.y_offset as f32 * 0.5;
    let lx = (px + (bx - px) * z).round() as i32;
    let ly = (py + (by - py) * z).round() as i32;
    (lx, ly)
}

pub fn record_cam_sample(
    wpos: (f32, f32),
    alpha: f32,
    tick: i32,
    step: u8,
    dur: u8,
    origin: (i32, i32),
) {
    let (wx, wy) = wpos;
    let (ox, oy) = origin;
    let Ok(mut st) = state().lock() else {
        return;
    };
    let Some(until) = st.trace_until else {
        return;
    };
    if Instant::now() >= until {
        let lines = std::mem::take(&mut st.trace_lines);
        st.trace_until = None;
        for l in lines {
            log_line(&l);
        }
        return;
    }
    if st.trace_lines.len() < 240 {
        st.trace_lines.push(format!(
            "trace: tick={tick} ox={ox} oy={oy} step={step}/{dur} a={alpha:.2} wx={wx:.2} wy={wy:.2}"
        ));
    }
}

fn world_cn_at(wx: i32, wy: i32) -> i32 {
    let ps = player_state();
    let mx = wx - (ps.originx - DIST as i32);
    let my = wy - (ps.originy - DIST as i32);
    if mx < 0 || my < 0 || mx >= MAPDX as i32 || my >= MAPDY as i32 {
        return 0;
    }
    let idx = my as usize * MAPDX + mx as usize;
    WORLD.with_borrow(|w| w.map[idx].cn as i32)
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn cstr_bytes_to_latin1(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    buf[..end].iter().map(|&b| b as char).collect()
}

pub(crate) fn build_state_json() -> String {
    let (sockstate, target_port, change_area) =
        NET.with_borrow(|n| (n.sockstate, n.target_port, n.change_area));
    let mirror = SYNC.with_borrow(|s| s.mirror);
    let tickrate = crate::net::current_tickrate();
    let tick = SYNC.with_borrow(|s| s.tick);
    let ps = player_state();
    let v = crate::net::vitals();
    let in_game = sockstate == 4;
    let area = (target_port - 5555).max(0);
    let z = render_cfg().zoom;

    let mut inv_entries = Vec::new();
    let mut qlog = String::with_capacity(200);
    let mut vis_chars = Vec::new();
    let mut vis_items = Vec::new();

    WORLD.with_borrow(|w| {
        for slot in 0..w.item.len() {
            if w.item[slot] != 0 || w.item_flags[slot] != 0 {
                inv_entries.push(format!(
                    "{{\"slot\":{slot},\"sprite\":{},\"flags\":{}}}",
                    w.item[slot], w.item_flags[slot]
                ));
            }
        }
        for (i, q) in w.quest.iter().enumerate() {
            if i > 0 {
                qlog.push(',');
            }
            qlog.push_str(&q.bits.to_string());
        }
        if in_game {
            let ox0 = ps.originx - DIST as i32;
            let oy0 = ps.originy - DIST as i32;
            for my in 0..MAPDY {
                let wy = oy0 + my as i32;
                for mx in 0..MAPDX {
                    let wx = ox0 + mx as i32;
                    let cell = &w.map[my * MAPDX + mx];
                    if cell.cn != 0 {
                        let ci = cell.cn as usize;
                        let (name, level, pk_status) = if ci < w.player.len() {
                            let pl = &w.player[ci];
                            (cstr_bytes_to_latin1(&pl.name), pl.level, pl.pk_status)
                        } else {
                            (String::new(), 0, 0)
                        };
                        let (lx, ly) = project_tile_logical(mx as i32, my as i32, 18.0);
                        vis_chars.push(format!(
                            "{{\"cn\":{},\"x\":{wx},\"y\":{wy},\"lx\":{lx},\"ly\":{ly},\"name\":\"{}\",\"sprite\":{},\"level\":{level},\"hp_pct\":{},\"pk_status\":{pk_status}}}",
                            cell.cn,
                            json_escape(&name),
                            cell.csprite,
                            cell.health
                        ));
                    }
                    if cell.isprite != 0
                        && (wx - ps.originx).abs() <= 25
                        && (wy - ps.originy).abs() <= 25
                    {
                        let (lx, ly) = project_tile_logical(mx as i32, my as i32, 4.0);
                        vis_items.push(format!(
                            "{{\"x\":{wx},\"y\":{wy},\"lx\":{lx},\"ly\":{ly},\"sprite\":{},\"flags\":{}}}",
                            cell.isprite, cell.flags
                        ));
                    }
                }
            }
        }
    });

    let chat_entries: Vec<String> = crate::display::text::recent_chat_lines(32)
        .into_iter()
        .map(|(text, colors)| {
            let cs = colors.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",");
            format!("{{\"colors\":[{cs}],\"text\":\"{}\"}}", json_escape(&text))
        })
        .collect();

    let vinfo = view();
    let rc = render_cfg();
    let gp = gui_panel();
    let sl = sel();
    let (con_kind, con_cnt) = CON.with_borrow(|c| (c.kind, c.cnt));
    let kicked_out = NET.with_borrow(|n| n.kicked_out);
    let (mut bx0, mut by0, mut bx1, mut by1) = (0, 0, 0, 0);
    let (mut cx0, mut cy0, mut cx1, mut cy1) = (0, 0, 0, 0);
    let (mut sx0, mut sy0, mut sx1, mut sy1) = (0, 0, 0, 0);
    gui_get_modern_drawer_rects(
        &mut bx0, &mut by0, &mut bx1, &mut by1, &mut cx0, &mut cy0, &mut cx1, &mut cy1, &mut sx0,
        &mut sy0, &mut sx1, &mut sy1,
    );
    let xo = vinfo.x_offset;
    let yo = vinfo.y_offset;

    let (hd_hits, hd_pending, pak_fallbacks) = crate::hd_art_stats();
    let hd_enabled = rc.sprites_enabled != 0;
    let fallback_ids_json: String =
        pak_fallbacks.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(",");

    format!(
        "{{\"in_game\":{in_game},\"sockstate\":{sockstate},\"kicked_out\":{kicked_out},\"area\":{area},\"mirror\":{mirror},\"change_area\":{change_area},\"tick\":{tick},\"tickrate\":{tickrate},\"x\":{},\"y\":{},\"zoom\":{z:.2},\"hd_enabled\":{hd_enabled},\"hd_hits\":{hd_hits},\"hd_pending\":{hd_pending},\"pak_fallbacks\":[{fallback_ids_json}],\"view\":{{\"xres\":{},\"yres\":{},\"x_offset\":{xo},\"y_offset\":{yo}}},\"ui\":{{\"drawer_mode\":{},\"show_overlay\":{},\"display_help\":{},\"display_quest\":{},\"show_look\":{},\"chat_focused\":{},\"con_kind\":{con_kind},\"con_cnt\":{con_cnt},\"capbut\":{},\"butsel\":{},\"lcmd\":{},\"rcmd\":{},\"invoff\":{},\"conoff\":{},\"skloff\":{}}},\"drawer_rects\":{{\"bag\":[{},{},{},{}],\"con\":[{},{},{},{}],\"skl\":[{},{},{},{}]}},\"hp\":{},\"mana\":{},\"endurance\":{},\"lifeshield\":{},\"rage\":{},\"exp\":{},\"exp_used\":{},\"mil_exp\":{},\"gold\":{},\"citem\":{{\"sprite\":{},\"flags\":{}}},\"inventory\":[{}],\"questlog\":[{qlog}],\"visible_chars\":[{}],\"visible_items\":[{}],\"chat\":[{}]}}",
        ps.originx,
        ps.originy,
        vinfo.XRES,
        vinfo.YRES,
        rc.drawer_mode,
        rc.show_overlay,
        gp.display_help,
        gp.display_quest,
        gp.show_look,
        rc.chat_focused,
        sl.capbut,
        sl.butsel,
        sl.lcmd,
        sl.rcmd,
        gp.invoff,
        gp.conoff,
        gp.skloff,
        bx0 + xo,
        by0 + yo,
        bx1 + xo,
        by1 + yo,
        cx0 + xo,
        cy0 + yo,
        cx1 + xo,
        cy1 + yo,
        sx0 + xo,
        sy0 + yo,
        sx1 + xo,
        sy1 + yo,
        v.hp,
        v.mana,
        v.endurance,
        v.lifeshield,
        v.rage,
        v.experience,
        v.experience_used,
        v.mil_exp,
        v.gold,
        ps.csprite,
        ps.cflags,
        inv_entries.join(","),
        vis_chars.join(","),
        vis_items.join(","),
        chat_entries.join(","),
    )
}

fn poll_control_channel(st: &mut AutoTestState) {
    if let Some(ref listener) = st.listener
        && let Ok((stream, _addr)) = listener.accept()
    {
        let _ = stream.set_nonblocking(true);
        let _ = stream.set_nodelay(true);
        st.client = Some(stream);
        st.rx_buf.clear();
    }

    let mut lines = Vec::new();
    let mut disconnected = false;
    if let Some(ref mut stream) = st.client {
        let mut tmp = [0u8; 4096];
        loop {
            match stream.read(&mut tmp) {
                Ok(0) => {
                    disconnected = true;
                    break;
                }
                Ok(n) => st.rx_buf.extend_from_slice(&tmp[..n]),
                Err(ref e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(_) => {
                    disconnected = true;
                    break;
                }
            }
        }
        while let Some(pos) = st.rx_buf.iter().position(|&b| b == b'\n') {
            let raw = st.rx_buf.drain(..=pos).collect::<Vec<u8>>();
            if let Ok(s) = std::str::from_utf8(&raw) {
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    lines.push(trimmed.to_string());
                }
            }
        }
    }
    if disconnected {
        st.client = None;
        st.rx_buf.clear();
    }

    for line in lines {
        let reply = if line.eq_ignore_ascii_case("state") {
            build_state_json()
        } else if line.eq_ignore_ascii_case("ping") {
            "{\"ok\":true,\"pong\":true}".to_string()
        } else {
            let parsed = parse_script(&line);
            let count = parsed.len();
            for s in parsed {
                st.steps.push_back(s);
            }
            format!("{{\"ok\":true,\"queued\":{count}}}")
        };
        if let Some(ref mut stream) = st.client {
            let _ = writeln!(stream, "{reply}");
            let _ = stream.flush();
        }
    }
}

pub fn tick() {
    {
        let Ok(mut st) = state().lock() else {
            return;
        };
        if !st.enabled || APP.with_borrow(|app| app.quit != 0) {
            return;
        }
        poll_control_channel(&mut st);
        // Wait until the client is in-game (or cleanly disconnected/kicked) before executing steps.
        if NET.with_borrow(|n| n.sockstate != 4 && n.kicked_out == 0) {
            return;
        }
        if !st.logged_in_seen {
            st.logged_in_seen = true;
            let ox = player_state().originx;
            let oy = player_state().originy;
            let z = render_cfg().zoom;
            log_line(&format!("autotest: in-game at ({ox}, {oy}) zoom={z:.2}"));
        }
        if let Some(until) = st.wait_until {
            if Instant::now() < until {
                return;
            }
            st.wait_until = None;
        }
    }

    loop {
        let step = {
            let Ok(mut st) = state().lock() else {
                return;
            };
            st.steps.pop_front()
        };
        let Some(step) = step else {
            return;
        };
        match step {
            Step::Wait(ms) => {
                if let Ok(mut st) = state().lock() {
                    st.wait_until = Some(Instant::now() + Duration::from_millis(ms));
                }
                return;
            }
            Step::Move(dx, dy) => {
                let tx = player_state().originx + dx;
                let ty = player_state().originy + dy;
                log_line(&format!("autotest: move ({dx}, {dy}) -> ({tx}, {ty})"));
                cmd_move(tx, ty);
            }
            Step::Attack(x, y) => {
                let cn = world_cn_at(x, y);
                if cn != 0 {
                    log_line(&format!("autotest: attack ({x}, {y}) cn={cn}"));
                    cmd_kill(cn);
                } else {
                    log_line(&format!("autotest: attack ({x}, {y}) -> no char at tile"));
                }
            }
            Step::Take(x, y) => {
                log_line(&format!("autotest: take ({x}, {y})"));
                cmd_take(x, y);
            }
            Step::Use(x, y) => {
                log_line(&format!("autotest: use ({x}, {y})"));
                cmd_use(x, y);
            }
            Step::Give(x, y) => {
                let cn = world_cn_at(x, y);
                if cn != 0 {
                    log_line(&format!("autotest: give ({x}, {y}) cn={cn}"));
                    cmd_give(cn);
                } else {
                    log_line(&format!("autotest: give ({x}, {y}) -> no char at tile"));
                }
            }
            Step::InvUse(slot) => {
                log_line(&format!("autotest: inv_use {slot}"));
                cmd_use_inv(slot);
            }
            Step::Swap(slot) => {
                log_line(&format!("autotest: swap {slot}"));
                cmd_swap(slot);
            }
            Step::Zoom(z) => {
                with_render_cfg(|c| c.zoom = z);
                log_line(&format!("autotest: zoom {z:.2}"));
            }
            Step::Say(msg) => {
                log_line(&format!("autotest: say {msg}"));
                if let Ok(cstr) = std::ffi::CString::new(msg) {
                    cmd_text(cstr.as_ptr() as *mut std::ffi::c_char);
                }
            }
            Step::Shot(path) => {
                log_line(&format!("autotest: shot {path}"));
                crate::hd_request_screenshot(&path);
                // Wait one frame for present() to flush the PNG before quitting/moving on.
                if let Ok(mut st) = state().lock() {
                    st.wait_until = Some(Instant::now() + Duration::from_millis(120));
                }
                return;
            }
            Step::Stats => {
                let ox = player_state().originx;
                let oy = player_state().originy;
                let z = render_cfg().zoom;
                let dlused = crate::game::display_list::DL_BUF.with_borrow(|b| b.dlused);
                let dist = crate::net::server_map::DIST;
                let v = crate::net::vitals();
                let hp = v.hp;
                let mp = v.mana;
                let ls = v.lifeshield;
                let exp = v.experience;
                let exp_u = v.experience_used;
                let gold = v.gold;
                let (hd_hits, hd_pending, pak_fallbacks) = crate::hd_art_stats();
                let fb_str: String =
                    pak_fallbacks.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(",");
                log_line(&format!(
                    "autotest: stats pos=({ox}, {oy}) zoom={z:.2} dist={dist} dlused={dlused} hp={hp} mp={mp} ls={ls} exp={exp}/{exp_u} gold={gold} hd_hits={hd_hits} hd_pending={hd_pending} pak_fallbacks={} fallback_ids=[{fb_str}]",
                    pak_fallbacks.len()
                ));
            }
            Step::Drawer(m) => {
                with_render_cfg(|c| c.drawer_mode = m);
                log_line(&format!("autotest: drawer {m}"));
            }
            Step::Menu(m) => {
                with_render_cfg(|c| c.show_overlay = m);
                log_line(&format!("autotest: menu {m}"));
            }
            Step::Help(m) => {
                crate::gui::state::with_gui_panel(|p| p.display_help = m);
                log_line(&format!("autotest: help {m}"));
            }
            Step::Quest(m) => {
                if m != 0 {
                    cmd_getquestlog();
                }
                crate::gui::state::with_gui_panel(|p| p.display_quest = m);
                log_line(&format!("autotest: quest {m}"));
            }
            Step::GetQuestLog => {
                cmd_getquestlog();
                log_line("autotest: getquestlog");
            }
            Step::Shift(on) => {
                FORCE_SHIFT.store(on, Ordering::Relaxed);
                log_line(&format!("autotest: shift {on}"));
            }
            Step::Alt(on) => {
                FORCE_ALT.store(on, Ordering::Relaxed);
                log_line(&format!("autotest: alt {on}"));
            }
            Step::Ctrl(on) => {
                FORCE_CTRL.store(on, Ordering::Relaxed);
                log_line(&format!("autotest: ctrl {on}"));
            }
            Step::Mouse(lx, ly) => {
                synthetic_mouse_move_logical(lx, ly);
                log_line(&format!("autotest: mouse ({lx}, {ly})"));
            }
            Step::Click(lx, ly) => {
                synthetic_mouse_move_logical(lx, ly);
                handle_mouse_button(0, true);
                unsafe {
                    set_cmd_states();
                }
                handle_mouse_button(0, false);
                log_line(&format!("autotest: click ({lx}, {ly})"));
            }
            Step::RClick(lx, ly) => {
                synthetic_mouse_move_logical(lx, ly);
                handle_mouse_button(1, true);
                unsafe {
                    set_cmd_states();
                }
                handle_mouse_button(1, false);
                log_line(&format!("autotest: rclick ({lx}, {ly})"));
            }
            Step::LDown(lx, ly) => {
                synthetic_mouse_move_logical(lx, ly);
                handle_mouse_button(0, true);
                log_line(&format!("autotest: ldown ({lx}, {ly})"));
            }
            Step::LUp(lx, ly) => {
                synthetic_mouse_move_logical(lx, ly);
                handle_mouse_button(0, false);
                log_line(&format!("autotest: lup ({lx}, {ly})"));
            }
            Step::RDown(lx, ly) => {
                synthetic_mouse_move_logical(lx, ly);
                handle_mouse_button(1, true);
                log_line(&format!("autotest: rdown ({lx}, {ly})"));
            }
            Step::RUp(lx, ly) => {
                synthetic_mouse_move_logical(lx, ly);
                handle_mouse_button(1, false);
                log_line(&format!("autotest: rup ({lx}, {ly})"));
            }
            Step::Drag(x1, y1, x2, y2) => {
                synthetic_mouse_move_logical(x1, y1);
                handle_mouse_button(0, true);
                let steps = 5i32;
                if sel().capbut != -1 {
                    let ax = view().XRES / 2;
                    let ay = view().YRES / 2;
                    let mut acc_x = 0;
                    let mut acc_y = 0;
                    for i in 1..=steps {
                        let tx = (x2 - x1) * i / steps;
                        let ty = (y2 - y1) * i / steps;
                        let dx = tx - acc_x;
                        let dy = ty - acc_y;
                        acc_x = tx;
                        acc_y = ty;
                        synthetic_mouse_move_logical(ax + dx, ay + dy);
                    }
                } else {
                    for i in 1..=steps {
                        let mx = x1 + (x2 - x1) * i / steps;
                        let my = y1 + (y2 - y1) * i / steps;
                        synthetic_mouse_move_logical(mx, my);
                    }
                }
                handle_mouse_button(0, false);
                log_line(&format!("autotest: drag ({x1}, {y1}) -> ({x2}, {y2})"));
            }
            Step::Wheel(lx, ly, delta) => {
                synthetic_mouse_move_logical(lx, ly);
                handle_mouse_wheel(delta);
                log_line(&format!("autotest: wheel ({lx}, {ly}) {delta}"));
            }
            Step::Key(vk) => {
                handle_key_down(vk);
                log_line(&format!("autotest: key {vk}"));
            }
            Step::TypeText(ref txt) => {
                for ch in txt.chars() {
                    handle_char(ch);
                }
                log_line(&format!("autotest: type {txt}"));
            }
            Step::Resize(w, h) => {
                crate::platform::set_inner_size(w, h);
                handle_resize(w, h);
                log_line(&format!("autotest: resize {w}x{h}"));
            }
            Step::Trace(ms) => {
                if let Ok(mut st) = state().lock() {
                    st.trace_lines.clear();
                    st.trace_until = Some(Instant::now() + Duration::from_millis(ms));
                }
                log_line(&format!("autotest: trace {ms}ms"));
            }
            Step::Popup(kind) => {
                crate::gui::popups::POPUP_STATE.with_borrow_mut(|pop| match kind.as_str() {
                        "color" => {
                            pop.show_color = 1;
                            pop.show_cur = 0;
                            pop.show_color_c = [
                                (20 << 10) | (6 << 5) | 6,
                                (6 << 10) | (10 << 5) | 18,
                                (24 << 10) | (18 << 5) | 8,
                            ];
                        }
                        "tutor" => {
                            let msg = b"Welcome to Astonia!$Use LEFT-CLICK to walk and SHIFT+LEFT-CLICK to loot chests or speak with NPCs nearby.\0";
                            pop.tutor_text[..msg.len()].copy_from_slice(msg);
                            pop.show_tutor = 1;
                        }
                        "tele" => {
                            crate::net::WORLD.with_borrow_mut(|w| {
                                w.may_teleport[0] = 1;
                                w.may_teleport[2] = 1;
                                w.may_teleport[17] = 1;
                                w.may_teleport[64] = 1;
                            });
                            crate::net::SYNC.with_borrow_mut(|s| s.newmirror = 1);
                            pop.teleporter = 1;
                        }
                        "look" => {
                            crate::net::LOOK.with_borrow_mut(|lk| {
                                let name = b"James the Guide\0";
                                let desc = b"A weathered knight stationed in Cameron's courtyard. Speak with him to begin your first quest and recover Lydia's stolen potion.\0";
                                lk.name[..name.len()].copy_from_slice(name);
                                lk.desc[..desc.len()].copy_from_slice(desc);
                                let map_mid = (crate::net::server_map::DIST * 2 + 1)
                                    * (crate::net::server_map::DIST * 2 + 1)
                                    / 2;
                                lk.sprite =
                                    crate::net::WORLD.with_borrow(|w| w.map[map_mid].csprite as i32);
                                if lk.sprite == 0 {
                                    lk.sprite = 1;
                                }
                            });
                            crate::gui::state::with_gui_panel(|p| p.show_look = 1);
                        }
                        "quests" => {
                            crate::net::WORLD.with_borrow_mut(|w| {
                                w.quest[0].bits = 1 | (1 << 6); // Open, 1 done
                                w.quest[1].bits = 2 | (2 << 6); // Done, 2 done (Re-Open)
                                w.quest[2].bits = 1 | (2 << 6); // Done, 1 done
                            });
                            with_render_cfg(|c| c.drawer_mode = 0);
                            crate::gui::state::with_gui_panel(|p| {
                                p.display_help = 0;
                                p.display_quest = 1;
                            });
                        }
                        "shop" => {
                            crate::net::CON.with_borrow_mut(|con| {
                                con.kind = 2;
                                con.cnt = 6;
                                let cname = b"Gwendylon\0";
                                con.name[..cname.len()].copy_from_slice(cname);
                                let sample = [10100, 10200, 10300, 10400, 10110, 10210];
                                for (i, &spr) in sample.iter().enumerate() {
                                    con.items[i] = spr;
                                    con.price[i] = (i as i32 + 1) * 150;
                                }
                            });
                            with_render_cfg(|c| c.drawer_mode = 1);
                        }
                        "clear" => {
                            pop.show_color = 0;
                            pop.show_tutor = 0;
                            pop.teleporter = 0;
                            crate::gui::state::with_gui_panel(|p| {
                                p.show_look = 0;
                                p.display_help = 0;
                                p.display_quest = 0;
                            });
                            crate::net::CON.with_borrow_mut(|con| {
                                con.cnt = 0;
                                con.kind = 0;
                            });
                            with_render_cfg(|c| c.drawer_mode = 0);
                        }
                        _ => {}
                    });
                log_line(&format!("autotest: popup {kind}"));
            }
            Step::Hover(spec) => {
                let mut parts = spec.split_whitespace();
                let kind = parts.next().unwrap_or("");
                let idx = parts.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
                match kind {
                    "inv" => crate::gui::tooltip::set_forced_hover(Some(
                        crate::gui::tooltip::ItemTipKey::Inv(idx),
                    )),
                    "con" => crate::gui::tooltip::set_forced_hover(Some(
                        crate::gui::tooltip::ItemTipKey::Con(idx),
                    )),
                    _ => crate::gui::tooltip::set_forced_hover(None),
                }
                log_line(&format!("autotest: hover {spec}"));
            }
            Step::F12Tab(t) => {
                with_render_cfg(|c| {
                    c.show_overlay = 1;
                    c.f12_tab_req = t;
                });
                log_line(&format!("autotest: f12tab {t}"));
            }
            Step::Cast(ref spell, dx, dy) => {
                let tx = player_state().originx + dx;
                let ty = player_state().originy + dy;
                match spell.as_str() {
                    "bless" => {
                        let cn = if dx != 0 || dy != 0 { world_cn_at(tx, ty) } else { 0 };
                        cmd_some_spell(CL_BLESS as i32, 0, 0, cn);
                    }
                    "heal" => {
                        let cn = if dx != 0 || dy != 0 { world_cn_at(tx, ty) } else { 0 };
                        cmd_some_spell(CL_HEAL as i32, 0, 0, cn);
                    }
                    "shield" | "magicshield" => cmd_some_spell(CL_MAGICSHIELD as i32, 0, 0, 0),
                    "fireball" | "fire" => cmd_some_spell(CL_FIREBALL as i32, tx, ty, 0),
                    "freeze" => cmd_some_spell(CL_FREEZE as i32, 0, 0, 0),
                    "flash" => cmd_some_spell(CL_FLASH as i32, 0, 0, 0),
                    "warcry" => cmd_some_spell(CL_WARCRY as i32, 0, 0, 0),
                    other => log_line(&format!("autotest: unknown spell '{other}'")),
                }
                log_line(&format!("autotest: cast {spell} ({dx}, {dy})"));
            }
            Step::Raise(vn) => {
                cmd_raise(vn);
                log_line(&format!("autotest: raise {vn}"));
            }
            Step::ReloadHd => {
                let count = crate::hd_reload_art();
                log_line(&format!("autotest: reload_hd count={count}"));
            }
            Step::Hd(on) => {
                crate::hd_set_sprites_enabled(on);
                log_line(&format!("autotest: hd {}", if on { "on" } else { "off" }));
            }
            Step::Quit => {
                log_line("autotest: quit");
                APP.with_borrow_mut(|app| app.quit = 1);
                return;
            }
        }
    }
}

#[cfg(test)]
#[path = "autotest_tests.rs"]
mod tests;
