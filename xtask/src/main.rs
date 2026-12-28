mod assets;
mod tour;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn repo_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().expect("xtask must live under repo root").to_path_buf()
}

fn run_cargo(args: &[String]) -> bool {
    Command::new("cargo").args(args).status().map(|s| s.success()).unwrap_or(false)
}

fn cmd_build(root: &Path, extra: &[String]) -> bool {
    let dev = extra.iter().any(|a| a == "--dev");
    let mut args = vec!["build".to_string(), "-p".to_string(), "astonia_client".to_string()];
    if !dev {
        args.push("--release".to_string());
    }
    let profile = if dev { "debug" } else { "release" };
    println!("Building pure Rust Astonia 3 client ({profile})...");
    if !run_cargo(&args) {
        return false;
    }
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let built = root.join("target").join(profile).join(format!("Astonia3{ext}"));
    let dst_root = root.join(format!("Astonia3{ext}"));
    if let Err(e) = fs::copy(&built, &dst_root) {
        eprintln!("error: failed to copy to {}: {e}", dst_root.display());
        return false;
    }
    println!("\nBuild complete ({profile}): {}", dst_root.display());
    true
}

fn cmd_test(root: &Path, extra: &[String]) -> bool {
    let _ = root;
    let release = extra.iter().any(|a| a == "--release");
    let filters: Vec<&String> = extra.iter().filter(|a| *a != "--release").collect();
    let mut args = vec!["test".to_string(), "-p".to_string(), "astonia_client".to_string()];
    if release {
        args.push("--release".to_string());
    }
    args.push("--lib".to_string());
    if !filters.is_empty() {
        args.push("--".to_string());
        for f in filters {
            args.push(f.clone());
        }
    }
    let profile = if release { "release" } else { "dev" };
    println!("Running Astonia 3 Rust client unit tests ({profile})...");
    run_cargo(&args)
}

fn has_tool(name: &str, arg: &str) -> bool {
    Command::new(name)
        .arg(arg)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn missing_tool_error(name: &str, install_cmd: &str) -> String {
    format!("error: `{name}` not found — install via `{install_cmd}`.")
}

fn require_tool(name: &str, arg: &str, install_cmd: &str) -> bool {
    if has_tool(name, arg) {
        return true;
    }
    eprintln!("{}", missing_tool_error(name, install_cmd));
    false
}

fn cmd_check(_root: &Path) -> bool {
    println!("Checking workspace...");
    run_cargo(&["check".into(), "--workspace".into(), "--all-targets".into()])
}

fn cmd_fmt(root: &Path, extra: &[String]) -> bool {
    let check_only = extra.iter().any(|a| a == "--check");
    println!("{} workspace...", if check_only { "Checking formatting of" } else { "Formatting" });
    let mut args = vec!["fmt".to_string(), "--all".to_string()];
    if check_only {
        args.push("--".to_string());
        args.push("--check".to_string());
    }
    if !run_cargo(&args) {
        return false;
    }
    if !require_tool("taplo", "--version", "cargo install taplo-cli --locked") {
        return false;
    }
    let mut cmd = Command::new("taplo");
    cmd.current_dir(root).arg("fmt");
    if check_only {
        cmd.arg("--check");
    }
    println!("{} TOML files with taplo...", if check_only { "Checking" } else { "Formatting" });
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

fn cmd_lint(root: &Path) -> bool {
    println!("Linting workspace (clippy -D warnings)...");
    if !run_cargo(&[
        "clippy".into(),
        "--workspace".into(),
        "--all-targets".into(),
        "--".into(),
        "-D".into(),
        "warnings".into(),
    ]) {
        return false;
    }
    if !require_tool("taplo", "--version", "cargo install taplo-cli --locked") {
        return false;
    }
    println!("Validating TOML files with taplo...");
    Command::new("taplo")
        .current_dir(root)
        .arg("check")
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn cmd_deny(root: &Path) -> bool {
    if !require_tool("cargo-deny", "--version", "cargo install cargo-deny --locked") {
        return false;
    }
    let deny_cfg = root.join("deny.toml").display().to_string();
    println!("Auditing workspace with cargo-deny...");
    run_cargo(&[
        "deny".into(),
        "--config".into(),
        deny_cfg,
        "check".into(),
        "--hide-inclusion-graph".into(),
    ])
}

fn cmd_install_hooks(root: &Path) -> bool {
    if !has_tool("lefthook", "version") {
        eprintln!(
            "error: `lefthook` not found on PATH — install it first (e.g. `winget install evilmartians.lefthook`, `brew install lefthook`, `go install github.com/evilmartians/lefthook@latest`, or `npm install -g lefthook`)."
        );
        return false;
    }
    println!("Installing Git hooks with lefthook...");
    Command::new("lefthook")
        .current_dir(root)
        .arg("install")
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn cmd_test_xtask(_root: &Path) -> bool {
    println!("Running xtask unit tests...");
    run_cargo(&["test".into(), "-p".into(), "xtask".into()])
}

fn cmd_verify(root: &Path, extra: &[String]) -> bool {
    cmd_fmt(root, &["--check".to_string()])
        && cmd_lint(root)
        && cmd_deny(root)
        && cmd_test_xtask(root)
        && assets::audit::cmd_audit_art(root, &["--ci".to_string()])
        && cmd_test_server(root)
        && cmd_test(root, extra)
}

fn cmd_play(root: &Path, extra: &[String]) -> bool {
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let exe = root.join(format!("Astonia3{ext}"));
    if !exe.is_file() {
        eprintln!("error: {} not found — run `cargo xtask build` first.", exe.display());
        return false;
    }
    Command::new(exe).args(extra).status().map(|s| s.success()).unwrap_or(false)
}

fn cmd_qa(root: &Path, extra: &[String]) -> bool {
    if extra.iter().any(|a| a == "--tour") {
        let mut zone_filter: Option<u16> = None;
        let mut ab_compare = false;
        let mut dev = false;
        let mut out_dir = std::env::temp_dir().join("astonia_qa_tour_out");
        let mut i = 0;
        while i < extra.len() {
            match extra[i].as_str() {
                "--tour" => {}
                "--ab" => ab_compare = true,
                "--dev" => dev = true,
                "--zone" => {
                    let Some(val) = extra.get(i + 1).and_then(|s| s.parse::<u16>().ok()) else {
                        eprintln!("error: --zone requires a numeric zone id");
                        return false;
                    };
                    zone_filter = Some(val);
                    i += 1;
                }
                "--out" => {
                    let Some(val) = extra.get(i + 1) else {
                        eprintln!("error: --out requires an output directory path");
                        return false;
                    };
                    out_dir = PathBuf::from(val);
                    i += 1;
                }
                other => {
                    eprintln!("error: unexpected qa --tour argument '{other}'");
                    return false;
                }
            }
            i += 1;
        }
        return tour::run_qa_tour(
            root,
            &tour::TourOptions { zone_filter, ab_compare, out_dir, dev },
        );
    }

    let ext = if cfg!(windows) { ".exe" } else { "" };
    let exe = root.join(format!("Astonia3{ext}"));
    if !exe.is_file() {
        eprintln!("error: {} not found — run `cargo xtask build` first.", exe.display());
        return false;
    }
    let mut mage = false;
    let mut server: Option<&str> = None;
    let mut wait_ms: &str = "2000";
    let mut custom_script: Option<&str> = None;
    let mut shot: Option<&str> = None;

    let mut i = 0;
    while i < extra.len() {
        match extra[i].as_str() {
            "--mage" => mage = true,
            "--server" => {
                let Some(val) = extra.get(i + 1) else {
                    eprintln!("error: --server requires an address (e.g. 127.0.0.1:5557)");
                    return false;
                };
                server = Some(val.as_str());
                i += 1;
            }
            "--wait" => {
                let Some(val) = extra.get(i + 1) else {
                    eprintln!("error: --wait requires milliseconds");
                    return false;
                };
                wait_ms = val.as_str();
                i += 1;
            }
            "--script" => {
                let Some(val) = extra.get(i + 1) else {
                    eprintln!("error: --script requires an autotest script string");
                    return false;
                };
                custom_script = Some(val.as_str());
                i += 1;
            }
            arg if shot.is_none() => shot = Some(arg),
            other => {
                eprintln!("error: unexpected qa argument '{other}'");
                return false;
            }
        }
        i += 1;
    }

    let script = if let Some(s) = custom_script {
        s.to_string()
    } else if let Some(path) = shot {
        format!("wait {wait_ms}; shot {path}; stats; quit")
    } else {
        format!("wait {wait_ms}; stats; quit")
    };

    let mut cmd = Command::new(exe);
    cmd.env("MOAC_HIDDEN", "1").env("MOAC_AUTOTEST", script);
    if mage {
        cmd.args(["-u", "QAMage", "-p", "qamage"]);
    } else {
        cmd.args(["-u", "QATest", "-p", "qatest"]);
    }
    if let Some(addr) = server {
        cmd.args(["-server", addr]);
    }
    let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
    let log_path = root.join("autotest.log");
    if let Ok(log) = fs::read_to_string(&log_path) {
        print!("{log}");
        let _ = fs::remove_file(&log_path);
    }
    ok
}

fn cmd_server_rs(root: &Path, extra: &[String]) -> bool {
    let dev = extra.iter().any(|a| a == "--dev");
    let srv_args: Vec<&String> = extra.iter().filter(|a| *a != "--dev").collect();
    let mut build_args = vec!["build".to_string(), "-p".to_string(), "astonia_server".to_string()];
    if !dev {
        build_args.push("--release".to_string());
    }
    let profile = if dev { "debug" } else { "release" };
    println!("Building pure Rust Astonia 3 server ({profile}, SQLite)...");
    if !run_cargo(&build_args) {
        return false;
    }
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let exe = root.join("target").join(profile).join(format!("astonia_server{ext}"));
    Command::new(exe)
        .current_dir(root)
        .args(srv_args)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn cmd_test_server(_root: &Path) -> bool {
    println!("Running astonia_proto and astonia_server unit tests...");
    run_cargo(&[
        "test".into(),
        "-p".into(),
        "astonia_proto".into(),
        "-p".into(),
        "astonia_server".into(),
    ])
}

fn cmd_server(root: &Path, _extra: &[String]) -> bool {
    Command::new("docker")
        .current_dir(root)
        .args(["compose", "up", "-d", "--build"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn print_help() {
    println!("Astonia 3 cross-platform Rust task runner");
    println!();
    println!("Usage: cargo xtask <command>");
    println!();
    println!("Commands:");
    println!(
        "  build [--dev]              Build client (release by default; --dev for fast iteration)"
    );
    println!("  check                      Run cargo check --all-targets across all 4 crates");
    println!("  fmt [--check]              Format (or check) Rust crates and TOML files");
    println!("  lint                       Run clippy --all-targets -- -D warnings + taplo check");
    println!("  deny                       Run cargo-deny audit across all 4 crates");
    println!("  install-hooks              Install local Git hooks via lefthook");
    println!("  test [--release] [filter]  Run client unit tests (dev profile)");
    println!("  test-server                Run astonia_proto and astonia_server unit tests");
    println!(
        "  verify [--release]         Run fmt --check, lint, deny, xtask tests, audit-art --ci, server & client tests"
    );
    println!("  play [args...]             Launch Astonia3");
    println!(
        "  qa [opts] [shot.png]       Run silent headless QA (--mage, --server h:p, --wait ms, --script s, --tour)"
    );
    println!(
        "  audit-art [opts]           Static HD sprite coverage, wall-axis, lighting & hygiene gate (--ci, --changed, --sheet)"
    );
    println!("  export-chars [--only ids]  Export all 77 real-time 3D character GLBs (pure Rust)");
    println!("  export-items               Export all 11 rigid 3D equipment prop GLBs (pure Rust)");
    println!(
        "  slice-art <mode> [args]    Slice 2D painterly HD ground/prop PNG sprites (pure Rust)"
    );
    println!("  server                     Start pure-Rust Docker server (port 5556)");
    println!("  server-rs [--dev] [args]   Build and run pure-Rust server (SQLite, no Docker)");
}

fn main() -> ExitCode {
    let root = repo_root();
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        print_help();
        return ExitCode::SUCCESS;
    };
    let rest = &args[1..];
    let ok = match cmd {
        "build" => cmd_build(&root, rest),
        "check" => cmd_check(&root),
        "fmt" => cmd_fmt(&root, rest),
        "lint" => cmd_lint(&root),
        "deny" => cmd_deny(&root),
        "install-hooks" | "hooks" => cmd_install_hooks(&root),
        "test" => cmd_test(&root, rest),
        "verify" => cmd_verify(&root, rest),
        "play" => cmd_play(&root, rest),
        "qa" => cmd_qa(&root, rest),
        "export-chars" => assets::cmd_export_chars(&root, rest),
        "export-items" => assets::cmd_export_items(&root),
        "slice-art" => assets::cmd_slice_art(&root, rest),
        "audit-art" => assets::audit::cmd_audit_art(&root, rest),
        "server" => cmd_server(&root, rest),
        "server-rs" => cmd_server_rs(&root, rest),
        "test-server" => cmd_test_server(&root),
        "-h" | "--help" | "help" => {
            print_help();
            true
        }
        other => {
            eprintln!("error: unknown xtask command '{other}'");
            print_help();
            false
        }
    };
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_tool_returns_false_for_missing_binary() {
        assert!(!require_tool(
            "__astonia3_nonexistent_tool__",
            "--version",
            "cargo install taplo-cli --locked",
        ));
    }

    #[test]
    fn require_tool_returns_true_for_available_binary() {
        assert!(require_tool("cargo", "--version", "https://rustup.rs"));
    }

    #[test]
    fn missing_tool_error_includes_tool_and_install_command() {
        let msg = missing_tool_error("taplo", "cargo install taplo-cli --locked");
        assert_eq!(
            msg,
            "error: `taplo` not found — install via `cargo install taplo-cli --locked`."
        );
    }
}
