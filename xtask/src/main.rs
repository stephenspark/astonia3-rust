use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn repo_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().expect("xtask must live under repo root").to_path_buf()
}

fn manifest_path(root: &Path) -> PathBuf {
    root.join("Astonia_3_Client").join("render_rs").join("Cargo.toml")
}

fn run_cargo(args: &[String]) -> bool {
    Command::new("cargo").args(args).status().map(|s| s.success()).unwrap_or(false)
}

fn cmd_build(root: &Path, extra: &[String]) -> bool {
    let dev = extra.iter().any(|a| a == "--dev");
    let manifest = manifest_path(root);
    let mut args = vec!["build".to_string()];
    if !dev {
        args.push("--release".to_string());
    }
    args.push("--manifest-path".to_string());
    args.push(manifest.display().to_string());
    let profile = if dev { "debug" } else { "release" };
    println!("Building pure Rust Astonia 3 client ({profile})...");
    if !run_cargo(&args) {
        return false;
    }
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let built = root
        .join("Astonia_3_Client")
        .join("render_rs")
        .join("target")
        .join(profile)
        .join(format!("moac{ext}"));
    let dst_moac = root.join("Astonia_3_Client").join("moac").join(format!("moac{ext}"));
    let dst_root = root.join(format!("Astonia3{ext}"));
    if let Err(e) = fs::copy(&built, &dst_moac) {
        eprintln!("error: failed to copy to {}: {e}", dst_moac.display());
        return false;
    }
    if let Err(e) = fs::copy(&built, &dst_root) {
        eprintln!("error: failed to copy to {}: {e}", dst_root.display());
        return false;
    }
    println!("\nBuild complete ({profile}): {}", dst_root.display());
    println!("           and: {}", dst_moac.display());
    true
}

fn cmd_test(root: &Path, extra: &[String]) -> bool {
    let release = extra.iter().any(|a| a == "--release");
    let filters: Vec<&String> = extra.iter().filter(|a| *a != "--release").collect();
    let manifest = manifest_path(root);
    let mut args = vec!["test".to_string()];
    if release {
        args.push("--release".to_string());
    }
    args.push("--manifest-path".to_string());
    args.push(manifest.display().to_string());
    args.push("--lib".to_string());
    args.push("--".to_string());
    args.push("--test-threads=1".to_string());
    for f in filters {
        args.push(f.clone());
    }
    let profile = if release { "release" } else { "dev" };
    println!("Running Astonia 3 Rust client unit tests ({profile})...");
    run_cargo(&args)
}

fn all_crates(root: &Path) -> [(&'static str, PathBuf); 4] {
    [
        ("astonia_proto", root.join("astonia_proto").join("Cargo.toml")),
        ("astonia_server", root.join("astonia_server").join("Cargo.toml")),
        ("astonia_render", manifest_path(root)),
        ("xtask", root.join("xtask").join("Cargo.toml")),
    ]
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

fn cmd_check(root: &Path) -> bool {
    for (name, manifest) in all_crates(root) {
        println!("Checking {name}...");
        let args = vec![
            "check".to_string(),
            "--all-targets".to_string(),
            "--manifest-path".to_string(),
            manifest.display().to_string(),
        ];
        if !run_cargo(&args) {
            return false;
        }
    }
    true
}

fn cmd_fmt(root: &Path, extra: &[String]) -> bool {
    let check_only = extra.iter().any(|a| a == "--check");
    for (name, manifest) in all_crates(root) {
        println!("{} {name}...", if check_only { "Checking formatting of" } else { "Formatting" });
        let mut args =
            vec!["fmt".to_string(), "--manifest-path".to_string(), manifest.display().to_string()];
        if check_only {
            args.push("--".to_string());
            args.push("--check".to_string());
        }
        if !run_cargo(&args) {
            return false;
        }
    }
    if has_tool("taplo", "--version") {
        let mut cmd = Command::new("taplo");
        cmd.current_dir(root).arg("fmt");
        if check_only {
            cmd.arg("--check");
        }
        println!("{} TOML files with taplo...", if check_only { "Checking" } else { "Formatting" });
        if !cmd.status().map(|s| s.success()).unwrap_or(false) {
            return false;
        }
    } else {
        println!("note: `taplo` not found on PATH — skipping TOML formatting (install via `cargo install taplo-cli --locked`)");
    }
    true
}

fn cmd_lint(root: &Path) -> bool {
    for (name, manifest) in all_crates(root) {
        println!("Linting {name} (clippy -D warnings)...");
        let args = vec![
            "clippy".to_string(),
            "--manifest-path".to_string(),
            manifest.display().to_string(),
            "--all-targets".to_string(),
            "--".to_string(),
            "-D".to_string(),
            "warnings".to_string(),
        ];
        if !run_cargo(&args) {
            return false;
        }
    }
    if has_tool("taplo", "--version") {
        println!("Validating TOML files with taplo...");
        if !Command::new("taplo")
            .current_dir(root)
            .arg("check")
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return false;
        }
    } else {
        println!("note: `taplo` not found on PATH — skipping TOML validation (install via `cargo install taplo-cli --locked`)");
    }
    true
}

fn cmd_deny(root: &Path) -> bool {
    if !has_tool("cargo-deny", "--version") {
        eprintln!(
            "error: `cargo-deny` not found — install via `cargo install cargo-deny --locked`."
        );
        return false;
    }
    let deny_cfg = root.join("deny.toml").display().to_string();
    for (name, manifest) in all_crates(root) {
        println!("Auditing {name} with cargo-deny...");
        let args = vec![
            "deny".to_string(),
            "--manifest-path".to_string(),
            manifest.display().to_string(),
            "--config".to_string(),
            deny_cfg.clone(),
            "check".to_string(),
            "--hide-inclusion-graph".to_string(),
        ];
        if !run_cargo(&args) {
            return false;
        }
    }
    true
}

fn cmd_verify(root: &Path, extra: &[String]) -> bool {
    cmd_fmt(root, &["--check".to_string()])
        && cmd_lint(root)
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
    let log_path = root.join("Astonia_3_Client").join("moac").join("autotest.log");
    if let Ok(log) = fs::read_to_string(&log_path) {
        print!("{log}");
        let _ = fs::remove_file(&log_path);
    }
    ok
}

fn cmd_server_rs(root: &Path, extra: &[String]) -> bool {
    let dev = extra.iter().any(|a| a == "--dev");
    let srv_args: Vec<&String> = extra.iter().filter(|a| *a != "--dev").collect();
    let manifest = root.join("astonia_server").join("Cargo.toml");
    let mut build_args = vec!["build".to_string()];
    if !dev {
        build_args.push("--release".to_string());
    }
    build_args.push("--manifest-path".to_string());
    build_args.push(manifest.display().to_string());
    let profile = if dev { "debug" } else { "release" };
    println!("Building pure Rust Astonia 3 server ({profile}, SQLite)...");
    if !run_cargo(&build_args) {
        return false;
    }
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let exe = root
        .join("astonia_server")
        .join("target")
        .join(profile)
        .join(format!("astonia_server{ext}"));
    Command::new(exe)
        .current_dir(root)
        .args(srv_args)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn cmd_test_server(root: &Path) -> bool {
    let proto_manifest = root.join("astonia_proto").join("Cargo.toml");
    let srv_manifest = root.join("astonia_server").join("Cargo.toml");
    println!("Running astonia_proto unit tests...");
    let ok1 =
        run_cargo(&["test".into(), "--manifest-path".into(), proto_manifest.display().to_string()]);
    if !ok1 {
        return false;
    }
    println!("Running astonia_server unit tests...");
    run_cargo(&["test".into(), "--manifest-path".into(), srv_manifest.display().to_string()])
}

fn cmd_server(root: &Path, extra: &[String]) -> bool {
    let legacy = extra.iter().any(|a| a == "--legacy");
    let args: &[&str] = if legacy {
        &["compose", "--profile", "legacy", "up", "-d", "--build"]
    } else {
        &["compose", "up", "-d", "--build"]
    };
    Command::new("docker")
        .current_dir(root)
        .args(args)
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
    println!("  test [--release] [filter]  Run client unit tests (dev profile, --test-threads=1)");
    println!("  test-server                Run astonia_proto and astonia_server unit tests");
    println!("  verify [--release]         Run fmt --check, lint, server tests, and client tests");
    println!("  play [args...]             Launch Astonia3");
    println!("  qa [opts] [shot.png]       Run silent headless QA (--mage, --server h:p, --wait ms, --script s)");
    println!(
        "  server [--legacy]          Start pure-Rust Docker server (or legacy C + MariaDB stack)"
    );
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
        "test" => cmd_test(&root, rest),
        "verify" => cmd_verify(&root, rest),
        "play" => cmd_play(&root, rest),
        "qa" => cmd_qa(&root, rest),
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
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
