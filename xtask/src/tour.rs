//! Ephemeral multi-zone landmark visual QA tour runner (`cargo xtask qa --tour`).
//!
//! Spawns an isolated local `astonia_server --seed-qa --qa-commands` bound to a free
//! localhost port with a temporary SQLite DB and pinned Ed25519 pubkey (`ASTONIA_SERVER_PUBKEY`),
//! drives `Astonia3` silently via `MOAC_HIDDEN=1` + `MOAC_AUTOTEST_ADDR` TCP control channel,
//! verifies on-screen `pak_fallbacks <= max_pak_fallbacks` at every stop, captures day/night
//! (and optional `--ab` Legacy vs HD) PNGs, and stitches a labeled `tour_sheet.png`.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use crate::assets::audit::{blit_fit, draw_text_5x7};
use crate::assets::painterly::{ImageF32, load_png_rgba, save_png_rgba};

#[derive(Debug, Deserialize)]
pub struct TourManifest {
    pub stop: Vec<TourStop>,
}

#[derive(Debug, Deserialize)]
pub struct TourStop {
    pub name: String,
    pub zone: u16,
    pub x: i32,
    pub y: i32,
    #[serde(default = "default_times")]
    pub times: Vec<String>,
    #[serde(default)]
    pub max_pak_fallbacks: usize,
}

fn default_times() -> Vec<String> {
    vec!["day".to_string()]
}

pub struct TourOptions {
    pub zone_filter: Option<u16>,
    pub ab_compare: bool,
    pub out_dir: PathBuf,
    pub dev: bool,
}

struct ChildGuard(Option<Child>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut c) = self.0.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn load_manifest(root: &Path) -> Result<TourManifest, String> {
    let path = root.join("xtask").join("qa_tour.toml");
    let text =
        fs::read_to_string(&path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    toml::from_str::<TourManifest>(&text)
        .map_err(|e| format!("failed to parse {}: {e}", path.display()))
}

fn pick_free_port() -> Result<u16, String> {
    let listener =
        TcpListener::bind("127.0.0.1:0").map_err(|e| format!("failed to pick free port: {e}"))?;
    let port = listener.local_addr().map_err(|e| format!("local_addr: {e}"))?.port();
    drop(listener);
    Ok(port)
}

fn runtime_ephemeral_token() -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let pid = std::process::id() as u128;
    let mixed = nanos ^ (pid.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    format!("{:012x}", (mixed as u64) & 0xFFFF_FFFF_FFFF)
}

fn resolve_server_exe(root: &Path, dev: bool) -> Result<PathBuf, String> {
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let profile = if dev { "debug" } else { "release" };
    let exe = root.join("target").join(profile).join(format!("astonia_server{ext}"));
    if exe.is_file() {
        return Ok(exe);
    }
    // Check alternate profile before building
    let alt_profile = if dev { "release" } else { "debug" };
    let alt = root.join("target").join(alt_profile).join(format!("astonia_server{ext}"));
    if alt.is_file() {
        return Ok(alt);
    }
    println!("qa --tour: building astonia_server ({profile})...");
    let mut args = vec!["build", "-p", "astonia_server"];
    if !dev {
        args.push("--release");
    }
    let ok = Command::new("cargo")
        .current_dir(root)
        .args(&args)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok || !exe.is_file() {
        return Err("failed to build astonia_server".to_string());
    }
    Ok(exe)
}

const MAX_CTRL_LINE_BYTES: usize = 128 * 1024;

#[derive(Debug, Default, PartialEq, Eq)]
struct CtrlState {
    in_game: bool,
    x: i32,
    y: i32,
    hd_hits: u64,
    hd_pending: u64,
    pak_fallbacks: Vec<i64>,
}

fn find_json_field_value<'a>(raw: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\":");
    let start = raw.find(&needle)? + needle.len();
    Some(raw[start..].trim_start())
}

fn parse_bool_field(raw: &str, key: &str) -> Option<bool> {
    let rest = find_json_field_value(raw, key)?;
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn parse_i64_field(raw: &str, key: &str) -> Option<i64> {
    let rest = find_json_field_value(raw, key)?;
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '-')).unwrap_or(rest.len());
    rest[..end].parse::<i64>().ok()
}

fn parse_i64_array_field(raw: &str, key: &str) -> Option<Vec<i64>> {
    let rest = find_json_field_value(raw, key)?.strip_prefix('[')?;
    let end = rest.find(']')?;
    let inner = rest[..end].trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    for tok in inner.split(',') {
        let v = tok.trim().parse::<i64>().ok()?;
        out.push(v);
    }
    Some(out)
}

/// Strictly parse only the scalar/integer-list fields needed from the localhost autotest
/// control channel without passing untrusted network bytes through a general deserializer.
fn parse_ctrl_state(raw: &str) -> Result<CtrlState, String> {
    let s = raw.trim();
    if !(s.starts_with('{') && s.ends_with('}')) {
        return Err(format!("malformed control reply (expected JSON object): {s}"));
    }
    Ok(CtrlState {
        in_game: parse_bool_field(s, "in_game").unwrap_or(false),
        x: parse_i64_field(s, "x").unwrap_or(0) as i32,
        y: parse_i64_field(s, "y").unwrap_or(0) as i32,
        hd_hits: parse_i64_field(s, "hd_hits").unwrap_or(0).max(0) as u64,
        hd_pending: parse_i64_field(s, "hd_pending").unwrap_or(0).max(0) as u64,
        pak_fallbacks: parse_i64_array_field(s, "pak_fallbacks").unwrap_or_default(),
    })
}

fn send_ctrl(
    reader: &mut BufReader<TcpStream>,
    writer: &mut TcpStream,
    cmd: &str,
) -> Result<CtrlState, String> {
    writeln!(writer, "{cmd}").map_err(|e| format!("ctrl write '{cmd}': {e}"))?;
    writer.flush().map_err(|e| format!("ctrl flush '{cmd}': {e}"))?;
    let mut line = String::new();
    let n = reader
        .take(MAX_CTRL_LINE_BYTES as u64)
        .read_line(&mut line)
        .map_err(|e| format!("ctrl read '{cmd}': {e}"))?;
    if n == 0 {
        return Err(format!("ctrl EOF after '{cmd}'"));
    }
    if n >= MAX_CTRL_LINE_BYTES && !line.ends_with('\n') {
        return Err(format!("ctrl reply exceeded {MAX_CTRL_LINE_BYTES} bytes after '{cmd}'"));
    }
    parse_ctrl_state(&line)
}

fn wait_for_file(path: &Path, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Ok(meta) = fs::metadata(path)
            && meta.len() > 256
        {
            // Brief settle to ensure PNG flush finished
            thread::sleep(Duration::from_millis(80));
            return true;
        }
        thread::sleep(Duration::from_millis(40));
    }
    false
}

fn stitch_tour_sheet(captures: &[(PathBuf, String, bool)], out_path: &Path) -> Result<(), String> {
    if captures.is_empty() {
        return Ok(());
    }
    let cols = 2usize.min(captures.len());
    let rows = captures.len().div_ceil(cols);
    let cell_w = 640usize;
    let cell_h = 390usize;
    let label_h = 26usize;
    let mut sheet = ImageF32::new(cols * cell_w, rows * cell_h);
    sheet.data.fill([0.08, 0.09, 0.11, 1.0]);

    for (idx, (path, label, failed)) in captures.iter().enumerate() {
        let r = idx / cols;
        let c = idx % cols;
        let x0 = c * cell_w;
        let y0 = r * cell_h;
        // Subtle 1px cell border
        let border = if *failed { [0.85, 0.25, 0.25, 1.0] } else { [0.22, 0.25, 0.30, 1.0] };
        for x in x0..x0 + cell_w {
            sheet.set(x, y0, border);
            sheet.set(x, y0 + cell_h - 1, border);
        }
        for y in y0..y0 + cell_h {
            sheet.set(x0, y, border);
            sheet.set(x0 + cell_w - 1, y, border);
        }
        let color = if *failed { [1.0, 0.38, 0.38, 1.0] } else { [0.95, 0.88, 0.55, 1.0] };
        draw_text_5x7(&mut sheet, x0 + 8, y0 + 9, label, color);

        if let Ok(img) = load_png_rgba(path) {
            blit_fit(&mut sheet, &img, x0 + 4, y0 + label_h, cell_w - 8, cell_h - label_h - 4, 1.0);
        }
    }

    save_png_rgba(out_path, &sheet)
}

pub fn run_qa_tour(root: &Path, opts: &TourOptions) -> bool {
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let client_exe = root.join(format!("Astonia3{ext}"));
    if !client_exe.is_file() {
        eprintln!("error: {} not found — run `cargo xtask build` first.", client_exe.display());
        return false;
    }

    let manifest = match load_manifest(root) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return false;
        }
    };
    let stops: Vec<&TourStop> =
        manifest.stop.iter().filter(|s| opts.zone_filter.is_none_or(|z| s.zone == z)).collect();
    if stops.is_empty() {
        eprintln!("error: no stops matched in xtask/qa_tour.toml");
        return false;
    }

    let server_exe = match resolve_server_exe(root, opts.dev) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return false;
        }
    };

    if let Err(e) = fs::create_dir_all(&opts.out_dir) {
        eprintln!("error: create_dir_all {}: {e}", opts.out_dir.display());
        return false;
    }

    let port = match pick_free_port() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return false;
        }
    };
    let run_token = runtime_ephemeral_token();
    let tmp_dir =
        std::env::temp_dir().join(format!("astonia_qa_tour_{}_{run_token}", std::process::id()));
    if let Err(e) = fs::create_dir_all(&tmp_dir) {
        eprintln!("error: create temp dir {}: {e}", tmp_dir.display());
        return false;
    }
    let _tmp_guard = TempDirGuard(tmp_dir.clone());
    let db_path = tmp_dir.join("qa_tour.db");
    let log_path = tmp_dir.join("autotest.log");
    let qa_pw = runtime_ephemeral_token();

    println!(
        "qa --tour: starting ephemeral server on 127.0.0.1:{port} ({} stop(s), out={})",
        stops.len(),
        opts.out_dir.display()
    );
    let mut server_child = match Command::new(&server_exe)
        .current_dir(root)
        .args([
            "--seed-qa",
            "--qa-commands",
            "--port",
            &port.to_string(),
            "--db",
            &db_path.to_string_lossy(),
        ])
        .env("ASTONIA_QA_PASSWORD", &qa_pw)
        .env("ASTONIA_QA_MAGE_PASSWORD", &qa_pw)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: failed to spawn astonia_server: {e}");
            return false;
        }
    };

    let srv_stdout = server_child.stdout.take().expect("server stdout piped");
    let (srv_tx, srv_rx) = mpsc::channel::<String>();
    thread::spawn(move || {
        let reader = BufReader::new(srv_stdout);
        for line in reader.lines().map_while(Result::ok) {
            if srv_tx.send(line).is_err() {
                break;
            }
        }
    });
    let _server_guard = ChildGuard(Some(server_child));

    // Wait for ephemeral server Ed25519 pubkey & Listening banner
    let mut server_pubkey: Option<String> = None;
    let mut listening = false;
    let srv_deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < srv_deadline && !(server_pubkey.is_some() && listening) {
        match srv_rx.recv_timeout(Duration::from_millis(100)) {
            Ok(line) => {
                if let Some(rest) = line.trim().strip_prefix("pubkey :")
                    && let Some(hex) = rest.split_whitespace().next()
                {
                    server_pubkey = Some(hex.to_string());
                }
                if line.contains("Listening on") {
                    listening = true;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    let Some(pubkey_hex) = server_pubkey.filter(|_| listening) else {
        eprintln!("error: ephemeral server failed to start or print pubkey within 20s");
        return false;
    };

    // Launch Astonia3 in silent headless TCP control mode with pinned ephemeral pubkey
    let client_child = match Command::new(&client_exe)
        .current_dir(root)
        .args(["-u", "QATest", "-p", &qa_pw, "-server", &format!("127.0.0.1:{port}")])
        .env("MOAC_HIDDEN", "1")
        .env("MOAC_AUTOTEST_ADDR", "127.0.0.1:0")
        .env("MOAC_AUTOTEST_LOG", &log_path)
        .env("ASTONIA_SERVER_PUBKEY", &pubkey_hex)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: failed to spawn Astonia3: {e}");
            return false;
        }
    };
    let mut client_guard = ChildGuard(Some(client_child));

    // Discover autotest TCP address from temp autotest.log
    let mut ctrl_addr: Option<String> = None;
    let ctrl_deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < ctrl_deadline && ctrl_addr.is_none() {
        if let Ok(log) = fs::read_to_string(&log_path) {
            for line in log.lines() {
                if let Some(rest) = line.trim().strip_prefix("autotest: listening on ")
                    && let Some(addr) = rest.split_whitespace().next()
                {
                    ctrl_addr = Some(addr.to_string());
                    break;
                }
            }
        }
        if ctrl_addr.is_none() {
            thread::sleep(Duration::from_millis(50));
        }
    }
    let Some(ctrl_addr) = ctrl_addr else {
        eprintln!("error: client did not open autotest TCP channel within 20s");
        return false;
    };

    let mut ctrl_w = match TcpStream::connect(&ctrl_addr) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: connect autotest {ctrl_addr}: {e}");
            return false;
        }
    };
    let _ = ctrl_w.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = ctrl_w.set_write_timeout(Some(Duration::from_secs(5)));
    let ctrl_r_stream = match ctrl_w.try_clone() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: clone ctrl stream: {e}");
            return false;
        }
    };
    let mut ctrl_r = BufReader::new(ctrl_r_stream);

    // Wait until client finishes login and enters world
    let mut in_game = false;
    let login_deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < login_deadline {
        if let Ok(st) = send_ctrl(&mut ctrl_r, &mut ctrl_w, "state")
            && st.in_game
        {
            in_game = true;
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    if !in_game {
        eprintln!("error: client failed to enter game within 20s");
        return false;
    }

    let mut captures: Vec<(PathBuf, String, bool)> = Vec::new();
    let mut failures = 0usize;
    let mut cur_zone: u16 = 1;

    for stop in &stops {
        let warp_cmd = if cur_zone == stop.zone {
            format!("say /tp {} {}", stop.x, stop.y)
        } else {
            format!("say /zone {} {} {}", stop.zone, stop.x, stop.y)
        };
        if let Err(e) = send_ctrl(&mut ctrl_r, &mut ctrl_w, &warp_cmd) {
            eprintln!("error: {e}");
            failures += 1;
            continue;
        }
        cur_zone = stop.zone;

        // Wait until player arrives at target coords and async HD PNG decode finishes
        let arrive_deadline = Instant::now() + Duration::from_secs(8);
        let mut settled_state: Option<CtrlState> = None;
        while Instant::now() < arrive_deadline {
            thread::sleep(Duration::from_millis(120));
            if let Ok(st) = send_ctrl(&mut ctrl_r, &mut ctrl_w, "state")
                && (st.x - stop.x).abs() <= 2
                && (st.y - stop.y).abs() <= 2
                && st.hd_pending == 0
                && (st.hd_hits > 0 || !st.pak_fallbacks.is_empty())
            {
                settled_state = Some(st);
                break;
            }
        }
        if settled_state.is_none() {
            eprintln!(
                "  WARN [{}] did not confirm arrival at ({}, {}) within 8s — capturing anyway",
                stop.name, stop.x, stop.y
            );
        }

        for time in &stop.times {
            let _ = send_ctrl(&mut ctrl_r, &mut ctrl_w, &format!("say /time {time}"));
            thread::sleep(Duration::from_millis(350));

            // Re-poll state after lighting change to get exact on-screen fallback count
            let st = send_ctrl(&mut ctrl_r, &mut ctrl_w, "state").unwrap_or_default();
            let hd_hits = st.hd_hits;
            let fallbacks = st.pak_fallbacks;

            let fb_failed = fallbacks.len() > stop.max_pak_fallbacks;
            if fb_failed {
                failures += 1;
            }
            let status = if fb_failed { "FAIL" } else { "PASS" };
            println!(
                "  [{status}] {:<20} z={:<2} ({:3},{:3}) {:<5} | hd_hits={:<4} pak_fallbacks={:<2}/{} {:?}",
                stop.name,
                stop.zone,
                stop.x,
                stop.y,
                time,
                hd_hits,
                fallbacks.len(),
                stop.max_pak_fallbacks,
                fallbacks
            );

            let shot_path = opts.out_dir.join(format!("{}_{}_hd.png", stop.name, time));
            let _ = fs::remove_file(&shot_path);
            let _ = send_ctrl(
                &mut ctrl_r,
                &mut ctrl_w,
                &format!("shot {}", shot_path.to_string_lossy()),
            );
            if !wait_for_file(&shot_path, Duration::from_secs(5)) {
                eprintln!("  FAIL [{}] timed out waiting for {}", stop.name, shot_path.display());
                failures += 1;
            } else {
                let lbl = format!(
                    "{} Z{} {} HD FB:{}",
                    stop.name.to_ascii_uppercase(),
                    stop.zone,
                    time.to_ascii_uppercase(),
                    fallbacks.len()
                );
                captures.push((shot_path, lbl, fb_failed));
            }

            if opts.ab_compare {
                let _ = send_ctrl(&mut ctrl_r, &mut ctrl_w, "hd off");
                thread::sleep(Duration::from_millis(350));
                let pak_shot = opts.out_dir.join(format!("{}_{}_pak.png", stop.name, time));
                let _ = fs::remove_file(&pak_shot);
                let _ = send_ctrl(
                    &mut ctrl_r,
                    &mut ctrl_w,
                    &format!("shot {}", pak_shot.to_string_lossy()),
                );
                if wait_for_file(&pak_shot, Duration::from_secs(5)) {
                    let lbl = format!(
                        "{} Z{} {} LEGACY PAK",
                        stop.name.to_ascii_uppercase(),
                        stop.zone,
                        time.to_ascii_uppercase()
                    );
                    captures.push((pak_shot, lbl, false));
                }
                let _ = send_ctrl(&mut ctrl_r, &mut ctrl_w, "hd on");
                thread::sleep(Duration::from_millis(350));
            }
        }
    }

    let _ = send_ctrl(&mut ctrl_r, &mut ctrl_w, "quit");
    if let Some(mut c) = client_guard.0.take() {
        let quit_deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < quit_deadline {
            if let Ok(Some(_)) = c.try_wait() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = c.kill();
        let _ = c.wait();
    }

    let sheet_path = opts.out_dir.join("tour_sheet.png");
    if let Err(e) = stitch_tour_sheet(&captures, &sheet_path) {
        eprintln!("warning: failed to stitch tour sheet: {e}");
    } else {
        println!(
            "qa --tour: stitched overview sheet ({} captures) -> {}",
            captures.len(),
            sheet_path.display()
        );
    }

    if failures == 0 {
        println!("qa --tour: PASS (0 failures across {} stop(s))", stops.len());
        true
    } else {
        eprintln!("qa --tour: FAILED ({failures} error(s))");
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qa_tour_manifest_parses_and_enforces_zero_cameron_fallbacks() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
        let manifest = load_manifest(&root).expect("xtask/qa_tour.toml must parse cleanly");
        assert!(manifest.stop.len() >= 8, "expected multi-zone tour stops");
        let cameron: Vec<&TourStop> = manifest.stop.iter().filter(|s| s.zone == 1).collect();
        assert!(!cameron.is_empty(), "expected Cameron stops in qa_tour.toml");
        for s in cameron {
            assert_eq!(
                s.max_pak_fallbacks, 0,
                "Cameron stop '{}' must enforce max_pak_fallbacks = 0",
                s.name
            );
            assert!(!s.times.is_empty(), "stop '{}' must list at least one time", s.name);
        }
    }

    #[test]
    fn parse_ctrl_state_extracts_fields_without_general_deserializer() {
        let sample = r#"{"in_game":true,"x":132,"y":124,"zoom":1.00,"hd_enabled":true,"hd_hits":7026,"hd_pending":0,"pak_fallbacks":[21087, 16243],"chat":[]}"#;
        let st = parse_ctrl_state(sample).expect("valid state json");
        assert!(st.in_game);
        assert_eq!((st.x, st.y), (132, 124));
        assert_eq!(st.hd_hits, 7026);
        assert_eq!(st.hd_pending, 0);
        assert_eq!(st.pak_fallbacks, vec![21087, 16243]);

        let empty_fb =
            r#"{"in_game":false,"x":0,"y":0,"hd_hits":0,"hd_pending":2,"pak_fallbacks":[]}"#;
        let st2 = parse_ctrl_state(empty_fb).expect("empty fallbacks json");
        assert!(!st2.in_game);
        assert_eq!(st2.hd_pending, 2);
        assert!(st2.pak_fallbacks.is_empty());

        let ack = parse_ctrl_state(r#"{"ok":true,"queued":1}"#).expect("ack json");
        assert!(!ack.in_game);

        assert!(parse_ctrl_state("not json").is_err());
    }
}
