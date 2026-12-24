use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn parse_sdk_version(name: &str) -> Option<Vec<u32>> {
    if !name.starts_with("10.") {
        return None;
    }
    name.split('.').map(|part| part.parse::<u32>().ok()).collect()
}

fn find_windows_sdk_rc() -> Option<(PathBuf, Vec<PathBuf>)> {
    let has_rc_on_path = Command::new("where.exe")
        .arg("rc.exe")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if has_rc_on_path {
        return Some((PathBuf::from("rc.exe"), Vec::new()));
    }

    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "x64",
        Ok("aarch64") => "arm64",
        Ok("x86") => "x86",
        _ => "x64",
    };

    let mut best: Option<(Vec<u32>, PathBuf, PathBuf, String)> = None;
    for env_key in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Some(pf) = env::var_os(env_key) else {
            continue;
        };
        let sdk_root = PathBuf::from(pf).join("Windows Kits").join("10");
        let bin_dir = sdk_root.join("bin");
        let Ok(entries) = std::fs::read_dir(&bin_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let ver_name = entry.file_name().to_string_lossy().into_owned();
            let Some(ver_key) = parse_sdk_version(&ver_name) else {
                continue;
            };
            let rc_path = entry.path().join(arch).join("rc.exe");
            if !rc_path.is_file() {
                continue;
            }
            if best.as_ref().is_none_or(|(b, _, _, _)| ver_key > *b) {
                best = Some((ver_key, sdk_root.clone(), rc_path, ver_name));
            }
        }
    }

    let (_, sdk_root, rc_path, ver_name) = best?;
    let inc_root = sdk_root.join("Include").join(ver_name);
    let includes = ["um", "shared", "ucrt"]
        .into_iter()
        .map(|sub| inc_root.join(sub))
        .filter(|p: &PathBuf| Path::new(p).is_dir())
        .collect();
    Some((rc_path, includes))
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let moac_dir = manifest_dir.join("..").join("Astonia_3_Client").join("moac");
    let rc_path = moac_dir.join("resource.rc");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res_path = out_dir.join("resource.res");

    println!("cargo:rerun-if-changed={}", rc_path.display());
    println!("cargo:rerun-if-changed={}", moac_dir.join("resource.h").display());
    println!("cargo:rerun-if-changed={}", moac_dir.join("res").join("moa3.ico").display());

    // Compile Windows resources (app icon + custom game cursors) via rc.exe
    let (rc_exe, sdk_includes) = find_windows_sdk_rc().expect(
        "Failed to find rc.exe on PATH or under Windows Kits\\10\\bin — install Windows 10/11 SDK",
    );
    let mut cmd = Command::new(&rc_exe);
    cmd.arg("/nologo").arg(format!("/I{}", moac_dir.display()));
    for inc in sdk_includes {
        cmd.arg(format!("/I{}", inc.display()));
    }
    let status = cmd
        .arg(format!("/fo{}", res_path.display()))
        .arg(&rc_path)
        .status()
        .unwrap_or_else(|e| panic!("Failed to run {}: {e}", rc_exe.display()));

    assert!(status.success(), "rc.exe failed with status {status}");

    println!("cargo:rustc-link-arg-bins={}", res_path.display());
    println!("cargo:rustc-link-lib=winmm");
    println!("cargo:rustc-link-lib=ws2_32");
    println!("cargo:rustc-link-lib=user32");
    println!("cargo:rustc-link-lib=gdi32");
    println!("cargo:rustc-link-lib=advapi32");
    println!("cargo:rustc-link-lib=shell32");
    println!("cargo:rustc-link-lib=ole32");
    println!("cargo:rustc-link-lib=comctl32");
}
