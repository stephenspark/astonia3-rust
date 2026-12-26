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
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::app::APP;
use crate::net::protocol::{
    cmd_getquestlog, cmd_give, cmd_kill, cmd_move, cmd_raise, cmd_some_spell, cmd_swap, cmd_take,
    cmd_text, cmd_use, cmd_use_inv, CL_BLESS, CL_FIREBALL, CL_FLASH, CL_FREEZE, CL_HEAL,
    CL_MAGICSHIELD, CL_WARCRY,
};
use crate::net::server_map::{DIST, MAPDX, MAPDY};
use crate::net::{player_state, NET, SYNC, WORLD};
use crate::{render_cfg, with_render_cfg};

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
    Alt(bool),
    Ctrl(bool),
    Trace(u64),
    Popup(String),
    Hover(String),
    F12Tab(i32),
    Cast(String, i32, i32),
    Raise(i32),
    Quit,
}

struct AutoTestState {
    initialized: bool,
    enabled: bool,
    hidden: bool,
    steps: VecDeque<Step>,
    wait_until: Option<Instant>,
    logged_in_seen: bool,
    force_alt: bool,
    force_ctrl: bool,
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
            force_alt: false,
            force_ctrl: false,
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
            "quit" => out.push_back(Step::Quit),
            _ => log_line(&format!("autotest: ignoring unknown command '{cmd}'")),
        }
    }
    out
}

fn log_line(msg: &str) {
    println!("{msg}");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("autotest.log") {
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
    let mut cleared_log = false;
    if let Ok(spec) = std::env::var("MOAC_AUTOTEST") {
        let steps = parse_script(&spec);
        if !steps.is_empty() {
            st.enabled = true;
            st.steps = steps;
            let _ = std::fs::remove_file("autotest.log");
            cleared_log = true;
            log_line(&format!("autotest: loaded {} steps (hidden={})", st.steps.len(), st.hidden));
        }
    }
    if let Ok(addr) = std::env::var("MOAC_AUTOTEST_ADDR") {
        let trimmed = addr.trim();
        if !trimmed.is_empty() {
            if !cleared_log {
                let _ = std::fs::remove_file("autotest.log");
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

pub fn force_alt() -> bool {
    state().lock().map(|st| st.enabled && st.force_alt).unwrap_or(false)
}

pub fn force_ctrl() -> bool {
    state().lock().map(|st| st.enabled && st.force_ctrl).unwrap_or(false)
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
                        vis_chars.push(format!(
                            "{{\"cn\":{},\"x\":{wx},\"y\":{wy},\"name\":\"{}\",\"sprite\":{},\"level\":{level},\"hp_pct\":{},\"pk_status\":{pk_status}}}",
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
                        vis_items.push(format!(
                            "{{\"x\":{wx},\"y\":{wy},\"sprite\":{},\"flags\":{}}}",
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

    format!(
        "{{\"in_game\":{in_game},\"sockstate\":{sockstate},\"area\":{area},\"mirror\":{mirror},\"change_area\":{change_area},\"tick\":{tick},\"tickrate\":{tickrate},\"x\":{},\"y\":{},\"zoom\":{z:.2},\"hp\":{},\"mana\":{},\"endurance\":{},\"lifeshield\":{},\"rage\":{},\"exp\":{},\"exp_used\":{},\"mil_exp\":{},\"gold\":{},\"citem\":{{\"sprite\":{},\"flags\":{}}},\"inventory\":[{}],\"questlog\":[{qlog}],\"visible_chars\":[{}],\"visible_items\":[{}],\"chat\":[{}]}}",
        ps.originx,
        ps.originy,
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
    if let Some(ref listener) = st.listener {
        if let Ok((stream, _addr)) = listener.accept() {
            let _ = stream.set_nonblocking(true);
            let _ = stream.set_nodelay(true);
            st.client = Some(stream);
            st.rx_buf.clear();
        }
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

    while let Some(step) = st.steps.pop_front() {
        match step {
            Step::Wait(ms) => {
                st.wait_until = Some(Instant::now() + Duration::from_millis(ms));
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
                st.wait_until = Some(Instant::now() + Duration::from_millis(120));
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
                log_line(&format!(
                        "autotest: stats pos=({ox}, {oy}) zoom={z:.2} dist={dist} dlused={dlused} hp={hp} mp={mp} ls={ls} exp={exp}/{exp_u} gold={gold}"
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
            Step::Alt(on) => {
                st.force_alt = on;
                log_line(&format!("autotest: alt {on}"));
            }
            Step::Ctrl(on) => {
                st.force_ctrl = on;
                log_line(&format!("autotest: ctrl {on}"));
            }
            Step::Trace(ms) => {
                st.trace_lines.clear();
                st.trace_until = Some(Instant::now() + Duration::from_millis(ms));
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
                    "bless" => cmd_some_spell(CL_BLESS as i32, 0, 0, 0),
                    "heal" => cmd_some_spell(CL_HEAL as i32, 0, 0, 0),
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
