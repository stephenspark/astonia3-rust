//! Opt-in headless/scripted autotest harness controlled by `MOAC_AUTOTEST`.
//!
//! Example:
//!   MOAC_HIDDEN=1
//!   MOAC_AUTOTEST="wait 2000; move -8 0; wait 2500; move 8 0; wait 2500; shot ../shot.png; stats; quit"
//!
//! Commands (semicolon-separated):
//!   - `wait <ms>`        Wait `ms` milliseconds while pumping ticks & frames
//!   - `move <dx> <dy>`   Walk relative to current `(originx, originy)`
//!   - `zoom <f32>`       Set `RENDER_CFG.zoom` (clamped `0.75..=2.0`)
//!   - `say <text>`       Send chat/slash command via `cmd_text`
//!   - `shot <path.png>`  Capture the next rendered frame to PNG
//!   - `stats`            Write current state metrics to stdout and `autotest.log`
//!   - `quit`             Exit cleanly

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::app::APP;
use crate::net::protocol::{cmd_move, cmd_text};
use crate::net::{NET, PLAYER_STATE};
use crate::RENDER_CFG;

#[derive(Debug, PartialEq)]
enum Step {
    Wait(u64),
    Move(i32, i32),
    Zoom(f32),
    Say(String),
    Shot(String),
    Stats,
    Drawer(i32),
    Menu(i32),
    Help(i32),
    Quest(i32),
    Alt(bool),
    Ctrl(bool),
    Trace(u64),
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
    if let Ok(spec) = std::env::var("MOAC_AUTOTEST") {
        let steps = parse_script(&spec);
        if !steps.is_empty() {
            st.enabled = true;
            st.steps = steps;
            let _ = std::fs::remove_file("autotest.log");
            log_line(&format!("autotest: loaded {} steps (hidden={})", st.steps.len(), st.hidden));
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

pub fn record_cam_sample(wx: f32, wy: f32, alpha: f32, tick: i32, step: u8, dur: u8, ox: i32, oy: i32) {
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

pub fn tick() {
    let Ok(mut st) = state().lock() else {
        return;
    };
    unsafe {
        if !st.enabled || APP.quit != 0 {
            return;
        }
        // Wait until the client is actually in-game before executing script steps.
        if NET.sockstate != 4 {
            return;
        }
        if !st.logged_in_seen {
            st.logged_in_seen = true;
            let ox = PLAYER_STATE.originx;
            let oy = PLAYER_STATE.originy;
            let z = RENDER_CFG.zoom;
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
                    let tx = PLAYER_STATE.originx + dx;
                    let ty = PLAYER_STATE.originy + dy;
                    log_line(&format!("autotest: move ({dx}, {dy}) -> ({tx}, {ty})"));
                    cmd_move(tx, ty);
                }
                Step::Zoom(z) => {
                    RENDER_CFG.zoom = z;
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
                    let ox = PLAYER_STATE.originx;
                    let oy = PLAYER_STATE.originy;
                    let z = RENDER_CFG.zoom;
                    let dlused = crate::game::display_list::DL_BUF.dlused;
                    let dist = crate::net::server_map::DIST;
                    log_line(&format!(
                        "autotest: stats pos=({ox}, {oy}) zoom={z:.2} dist={dist} dlused={dlused}"
                    ));
                }
                Step::Drawer(m) => {
                    RENDER_CFG.drawer_mode = m;
                    log_line(&format!("autotest: drawer {m}"));
                }
                Step::Menu(m) => {
                    RENDER_CFG.show_overlay = m;
                    log_line(&format!("autotest: menu {m}"));
                }
                Step::Help(m) => {
                    crate::gui::state::GUI_PANEL.display_help = m;
                    log_line(&format!("autotest: help {m}"));
                }
                Step::Quest(m) => {
                    crate::gui::state::GUI_PANEL.display_quest = m;
                    log_line(&format!("autotest: quest {m}"));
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
                Step::Quit => {
                    log_line("autotest: quit");
                    APP.quit = 1;
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "autotest_tests.rs"]
mod tests;
