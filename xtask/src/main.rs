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

#[cfg(windows)]
fn find_vcvars64() -> Option<PathBuf> {
    let pf86 = env::var_os("ProgramFiles(x86)")?;
    let vswhere = PathBuf::from(pf86)
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("vswhere.exe");
    if !vswhere.is_file() {
        return None;
    }
    let out = Command::new(vswhere)
        .args([
            "-latest",
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
            "-property",
            "installationPath",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let install = String::from_utf8_lossy(&out.stdout).lines().next()?.trim().to_string();
    if install.is_empty() {
        return None;
    }
    let vcvars = PathBuf::from(install)
        .join("VC")
        .join("Auxiliary")
        .join("Build")
        .join("vcvars64.bat");
    vcvars.is_file().then_some(vcvars)
}

#[cfg(windows)]
fn run_cargo(args: &[String]) -> bool {
    // If rc.exe is already on PATH (e.g. inside a VS Developer shell), run cargo directly.
    let has_rc = Command::new("where.exe").arg("rc.exe").output().map(|o| o.status.success()).unwrap_or(false);
    if has_rc {
        return Command::new("cargo").args(args).status().map(|s| s.success()).unwrap_or(false);
    }
    let Some(vcvars) = find_vcvars64() else {
        eprintln!("error: Visual Studio Build Tools with C++ workload not found (needed for rc.exe).");
        return false;
    };
    use std::os::windows::process::CommandExt;
    let mut line = format!("\"call \"{}\" >nul && cargo", vcvars.display());
    for a in args {
        if a.contains(' ') {
            line.push_str(&format!(" \"{a}\""));
        } else {
            line.push(' ');
            line.push_str(a);
        }
    }
    line.push('"');
    Command::new("cmd").args(["/C"]).raw_arg(&line).status().map(|s| s.success()).unwrap_or(false)
}

#[cfg(not(windows))]
fn run_cargo(args: &[String]) -> bool {
    Command::new("cargo").args(args).status().map(|s| s.success()).unwrap_or(false)
}

fn cmd_build(root: &Path) -> bool {
    let manifest = manifest_path(root);
    let args = vec![
        "build".to_string(),
        "--release".to_string(),
        "--manifest-path".to_string(),
        manifest.display().to_string(),
    ];
    println!("Building pure Rust Astonia 3 client...");
    if !run_cargo(&args) {
        return false;
    }
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let built = root
        .join("Astonia_3_Client")
        .join("render_rs")
        .join("target")
        .join("release")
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
    println!("\nBuild complete: {}", dst_root.display());
    println!("           and: {}", dst_moac.display());
    true
}

fn cmd_test(root: &Path) -> bool {
    let manifest = manifest_path(root);
    let args = vec![
        "test".to_string(),
        "--release".to_string(),
        "--manifest-path".to_string(),
        manifest.display().to_string(),
        "--lib".to_string(),
        "--".to_string(),
        "--test-threads=1".to_string(),
    ];
    println!("Running Astonia 3 Rust client unit tests...");
    run_cargo(&args)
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
    let script = if let Some(shot) = extra.first() {
        format!("wait 2000; shot {shot}; stats; quit")
    } else {
        "wait 2000; stats; quit".to_string()
    };
    let ok = Command::new(exe)
        .env("MOAC_HIDDEN", "1")
        .env("MOAC_AUTOTEST", script)
        .args(["-u", "QATest", "-p", "qatest"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let log_path = root.join("Astonia_3_Client").join("moac").join("autotest.log");
    if let Ok(log) = fs::read_to_string(&log_path) {
        print!("{log}");
        let _ = fs::remove_file(&log_path);
    }
    ok
}

fn run_cargo_plain(args: &[String]) -> bool {
    Command::new("cargo").args(args).status().map(|s| s.success()).unwrap_or(false)
}

fn cmd_server_rs(root: &Path, extra: &[String]) -> bool {
    let manifest = root.join("astonia_server").join("Cargo.toml");
    let build_args = vec![
        "build".to_string(),
        "--release".to_string(),
        "--manifest-path".to_string(),
        manifest.display().to_string(),
    ];
    println!("Building pure Rust Astonia 3 server (SQLite)...");
    if !run_cargo_plain(&build_args) {
        return false;
    }
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let exe = root
        .join("astonia_server")
        .join("target")
        .join("release")
        .join(format!("astonia_server{ext}"));
    Command::new(exe)
        .current_dir(root)
        .args(extra)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn cmd_test_server(root: &Path) -> bool {
    let proto_manifest = root.join("astonia_proto").join("Cargo.toml");
    let srv_manifest = root.join("astonia_server").join("Cargo.toml");
    println!("Running astonia_proto unit tests...");
    let ok1 = run_cargo_plain(&["test".into(), "--manifest-path".into(), proto_manifest.display().to_string()]);
    if !ok1 {
        return false;
    }
    println!("Running astonia_server unit tests...");
    run_cargo_plain(&["test".into(), "--manifest-path".into(), srv_manifest.display().to_string()])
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
    println!("  build              Build release client (Astonia3 + moac)");
    println!("  test               Run client unit tests (--release --lib --test-threads=1)");
    println!("  play [args...]     Launch Astonia3");
    println!("  qa [shot.png]      Run silent headless QA check as QATest");
    println!("  server [--legacy]  Start pure-Rust Docker server (or legacy C + MariaDB stack)");
    println!("  server-rs [args]   Build and run pure-Rust server (SQLite, no Docker)");
    println!("  test-server        Run astonia_proto and astonia_server unit tests");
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
        "build" => cmd_build(&root),
        "test" => cmd_test(&root),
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
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
