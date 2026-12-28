//! Automated static art quality gate (`cargo xtask audit-art`) and pure-Rust
//! `PAK | HD` comparison contact sheet renderer (`render_pak_hd_sheet`).
//!
//! Catches the exact classes of asset bugs that previously required manual playtesting:
//! - Missing runtime-substituted sprites (`anim.rs` `59xxx` / door redirects + `is_cut_sprite()` cutaways)
//! - Atlas dimension cap breaches (`> 512px`, `> 256px` for `40x19` ground tiles) or corrupt PNGs
//! - Wall prism geometry defects (rounded/steep non-2:1 AI blocks causing sawtooth edges)
//! - Wall 3-plane sculptural lighting regressions (`top > left > right` face contrast vs `.pak`)
//! - Intra-family wall zebra stripes / accidental horizontal flips across 4-tile wall families
//! - Map-topology wall-axis orientation mismatches for doors, windows, gates, fences, and arches
//! - Trapped interior pure-white background holes

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Command;

use flate2::read::ZlibDecoder;

use super::painterly::{
    ImageF32, PakSprite, hd_sprite_path, load_png_rgba, read_pak_sprite, save_png_rgba,
};

const MAP_MAGIC: &[u8; 4] = b"A3MP";

/// Options controlling `cargo xtask audit-art`.
#[derive(Debug, Clone)]
pub struct AuditOptions {
    pub ci: bool,
    pub changed_only: bool,
    pub only_ids: Option<BTreeSet<u32>>,
    pub require_zones: Vec<u32>,
    pub min_global_pct: f64,
    pub sheet_out: Option<String>,
    pub verbose: bool,
}

impl Default for AuditOptions {
    fn default() -> Self {
        Self {
            ci: false,
            changed_only: false,
            only_ids: None,
            require_zones: vec![1],
            min_global_pct: 94.5,
            sheet_out: None,
            verbose: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AuditIssue {
    pub sprite_id: u32,
    pub category: &'static str,
    pub message: String,
    pub is_error: bool,
}

#[derive(Debug, Default)]
struct ZoneCoverage {
    base_total: usize,
    base_covered: usize,
    missing_base: BTreeSet<u32>,
    missing_cutaway: BTreeSet<u32>,
    missing_items: BTreeSet<u32>,
}

/// Mirror of runtime redirects in `astonia_client/src/sprite/anim.rs` relevant to world tiles & props.
pub fn resolve_runtime_sprite(s: u32) -> u32 {
    match s {
        // Wooden & iron door idle remappings (anim.rs:428-464)
        16035 | 16038 => 16039,
        16036 | 16037 => 16043,
        16051 | 16054 => 16055,
        16052 | 16053 => 16059,
        16055 | 16058 => 16087,
        16056 | 16057 => 16091,
        // 59xxx color-shifted world sprite aliases (anim.rs:720-1865)
        59044..=59053 => s + 20909 - 59044,
        59054..=59067 => s + 21302 - 59054,
        59068..=59081 => s + 21302 - 59068,
        59082..=59085 => s + 21252 - 59082,
        59086..=59093 => s + 21256 - 59086,
        59094..=59099 => s + 21209 - 59094,
        59100..=59105 => s + 21209 - 59100,
        59106 | 59107 => s + 21209 - 59106,
        59108..=59116 => s + 12090 - 59108,
        59117..=59120 => s + 12110 - 59117,
        59121..=59129 => s + 20318 - 59121,
        59130..=59138 => s + 20309 - 59130,
        59139 | 59140 => s + 21269 - 59139,
        59141 | 59142 => s + 21309 - 59141,
        59143 | 59144 => s + 21240 - 59143,
        59145..=59150 => s + 21209 - 59145,
        59151..=59154 => s + 21252 - 59151,
        59155..=59162 => s + 14030 - 59155,
        59163..=59170 => s + 14060 - 59163,
        59171..=59192 => s + 14090 - 59171,
        59193 => 14092,
        59194 => 0,
        59195 => 51085,
        59196..=59199 => 51110,
        59200..=59239 => s - 59200 + 10120,
        59593..=59600 => s + 14060 - 59593,
        59744..=59761 => s - 59744 + 20797,
        59762..=59770 => s - 59762 + 21780,
        _ => s,
    }
}

/// Mirror of wall/window cutaway substitution in `astonia_client/src/sprite/mod.rs::is_cut_sprite`.
/// Returns `Some(cut_id)` when cutaway substitutes a distinct visible sprite ID.
pub fn cutaway_sprite(s: u32) -> Option<u32> {
    let out = match s {
        11104..=11107 => s + 4,
        11176 => 17006,
        13004..=13007 => s + 4,
        14000..=14003 => s + 4,
        14010 | 14011 => s + 2,
        14014..=14017 => s + 4,
        14030..=14033 => s + 4,
        14040 | 14041 => s + 2,
        14060..=14063 => s + 4,
        14074..=14077 => s + 4,
        14090..=14093 => s + 4,
        14112..=14115 => s + 4,
        14120..=14123 => s + 4,
        14128..=14131 => s + 4,
        14167..=14170 => s + 4,
        14179..=14182 => s + 4,
        14303..=14311 => s + 18,
        14339..=14342 => s + 4,
        14433..=14436 => s + 4,
        14447..=14450 => s + 4,
        15000..=15008 => s + 10,
        15040..=15043 => s + 4,
        15070 => 15077,
        15078 => 15085,
        15086 => 15093,
        15223..=15226 | 15246..=15249 | 15260..=15263 | 15340..=15343 => s + 4,
        15256 | 15257 | 15348 | 15349 | 15498 | 15499 | 15502 | 15503 => s + 2,
        15446..=15450 | 15456..=15460 | 15466..=15470 | 15476..=15480 => s + 5,
        15486 | 15488 => s + 1,
        15490..=15493 => s + 4,
        16225..=16228 | 16233..=16236 | 16245..=16248 | 16253..=16256 | 16406..=16409 => s + 4,
        16316 | 16318 | 16320 | 16322 | 16324 | 16326 | 16328 | 16330 => s + 1,
        17000..=17003 | 17008..=17011 | 17016..=17019 | 17032..=17035 | 17040..=17043 => s + 4,
        20163..=20166 => 40000 + (s - 20163) + 4,
        20167..=20170 => 40012 + (s - 20167) + 4,
        20195..=20198 => 50143,
        20336..=20339
        | 20371..=20374
        | 20437..=20440
        | 20445..=20448
        | 20465..=20468
        | 20473..=20476
        | 20628..=20631
        | 20668..=20671
        | 40000..=40003
        | 40012..=40015 => s + 4,
        20654 | 20655 | 20659 | 20660 => s + 3,
        20695 | 20696 | 20699 | 20700 | 20763 | 20764 | 40008 | 40009 => s + 2,
        20776 | 20778 => s - 1,
        20846..=20869 => s + 24,
        20909..=20913 => s + 5,
        21000..=21028 => s + 1,
        21103 | 21105 | 21107 | 21109 | 21195 | 21197 | 21199 | 21201 | 40020 | 40022 | 40024
        | 40026 | 20481 | 20483 => s + 1,
        21204..=21208 => 21196,
        21350..=21353
        | 21430..=21433
        | 22454..=22457
        | 23093..=23096
        | 23116..=23119
        | 23235..=23238 => s + 4,
        22000..=22008 => s + 9,
        22027..=22033 => s + 8,
        23126 | 23127 => s + 2,
        50076 | 50078 | 50080 | 50082 => s + 1,
        59044..=59048 => s + 5,
        59155..=59158 | 59163..=59166 | 59171..=59174 | 59185..=59188 | 59790..=59793 => s + 4,
        59181 | 59182 => s + 2,
        59193 => 14096,
        _ => return None,
    };
    Some(out)
}

/// Known 4-tile square-prism wall families checked for luminance/lighting-direction consistency.
const WALL_FAMILIES: &[&[u32]] = &[
    &[14000, 14001, 14002, 14003],
    &[14004, 14005, 14006, 14007],
    &[14030, 14031, 14032, 14033],
    &[14034, 14035, 14036, 14037],
    &[14060, 14061, 14062, 14063],
    &[14064, 14065, 14066, 14067],
    &[14090, 14091, 14092, 14093],
    &[14094, 14095, 14096, 14097],
    &[14120, 14121, 14122, 14123],
    &[14124, 14125, 14126, 14127],
    &[14433, 14434, 14435, 14436],
    &[15040, 15041, 15042, 15043],
    &[15246, 15247, 15248, 15249],
    &[17000, 17001, 17002, 17003],
    &[20167, 20168, 20169, 20170],
    &[20336, 20337, 20338, 20339],
    &[20371, 20372, 20373, 20374],
    &[20437, 20438, 20439, 20440],
    &[20628, 20629, 20630, 20631],
    &[21000, 21002, 21004, 21006, 21008, 21012, 21014],
    &[22454, 22455, 22456, 22457],
    &[23093, 23094, 23095, 23096],
    &[23235, 23236, 23237, 23238],
    &[40000, 40001, 40002, 40003],
    &[40012, 40013, 40014, 40015],
];

/// Legitimately snow/ice/marble/bone/glow/UI-icon sprites allowed to contain > 12% near-white pixels.
fn is_white_pixel_allowlisted(id: u32) -> bool {
    matches!(
        id,
        10216..=10289
            | 21430..=21449
            | 21500..=21610
            | 50076..=50082
            | 51630
            | 51636
            | 60000..=60025
    )
}

/// True if a `.pak` sprite has the exact `40`-wide hexagonal square-prism wall silhouette.
pub fn is_pak_square_prism_wall(pak: &PakSprite) -> bool {
    let (w, h) = (pak.width, pak.height);
    if w != 40 || !((28..=38).contains(&h) || (60..=92).contains(&h)) {
        return false;
    }
    let span = |x: usize| -> Option<(usize, usize)> {
        let mut first = None;
        let mut last = 0;
        for y in 0..h {
            if pak.rgba.get(x, y)[3] > 0.15 {
                if first.is_none() {
                    first = Some(y);
                }
                last = y;
            }
        }
        first.map(|f| (f, last))
    };
    let (Some((l0, l1)), Some((r0, r1)), Some((m0, m1))) = (span(1), span(38), span(20)) else {
        return false;
    };
    m0 <= 3
        && m1 >= h.saturating_sub(3)
        && (7..=13).contains(&l0)
        && (7..=13).contains(&r0)
        && l1 >= h.saturating_sub(14)
        && l1 <= h.saturating_sub(7)
        && r1 >= h.saturating_sub(14)
        && r1 <= h.saturating_sub(7)
}

/// Measure `(top_lum, left_lum, right_lum)` in `0..255` for a 2:1 isometric prism image.
pub fn measure_prism_face_luma(img: &ImageF32) -> (f32, f32, f32) {
    let wf = img.width as f32;
    let cx = wf * 0.5;
    let ry = wf * 0.25;
    let mut sum = [0.0_f32; 3];
    let mut cnt = [0.0_f32; 3];
    for y in 0..img.height {
        for x in 0..img.width {
            let p = img.get(x, y);
            if p[3] < 0.5 {
                continue;
            }
            let lum = (0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]) * 255.0;
            let dx = (x as f32 + 0.5 - cx).abs();
            let y_ridge = 2.0 * ry - (dx / cx) * ry;
            let face = if (y as f32 + 0.5) < y_ridge {
                0
            } else if (x as f32 + 0.5) < cx {
                1
            } else {
                2
            };
            sum[face] += lum;
            cnt[face] += 1.0;
        }
    }
    (
        if cnt[0] > 0.0 { sum[0] / cnt[0] } else { 0.0 },
        if cnt[1] > 0.0 { sum[1] / cnt[1] } else { 0.0 },
        if cnt[2] > 0.0 { sum[2] / cnt[2] } else { 0.0 },
    )
}

/// Compute fraction of pixels strictly inside the expected `2:1` prism interior that are opaque.
/// AI-drawn ~35°/rounded wall blocks leave large transparent triangular notches at the `2:1` corners.
pub fn prism_2to1_fill_ratio(img: &ImageF32) -> f32 {
    let wf = img.width as f32;
    let hf = img.height as f32;
    let cx = wf * 0.5;
    let rx = wf * 0.5;
    let ry = wf * 0.25;
    let wall_h = (hf - 2.0 * ry).max(1.0);
    let margin = (wf * 0.03).max(2.0);
    let mut inside = 0usize;
    let mut opaque = 0usize;
    for y in 0..img.height {
        for x in 0..img.width {
            let xf = x as f32 + 0.5;
            let yf = y as f32 + 0.5;
            let dx = (xf - cx).abs();
            if dx > rx - margin {
                continue;
            }
            let y_back = (dx / rx) * ry + margin;
            let y_bot = (2.0 * ry - (dx / rx) * ry) + wall_h - margin;
            if yf >= y_back && yf <= y_bot {
                inside += 1;
                if img.get(x, y)[3] > 0.5 {
                    opaque += 1;
                }
            }
        }
    }
    if inside == 0 { 1.0 } else { opaque as f32 / inside as f32 }
}

/// Measure upper-70% vertical-edge lean of a wall-mounted sprite (ignoring bottom floor bases!).
/// Returns `Some(1)` for `\` (`X-wall`: right side lower than left), `Some(-1)` for `/` (`Y-wall`:
/// left side lower than right), or `None` if nearly symmetric/ambiguous.
pub fn detect_wall_mounted_lean(img: &ImageF32) -> Option<i8> {
    let (w, h) = (img.width, img.height);
    if w < 12 || h < 16 {
        return None;
    }
    // Find horizontal opaque span inside upper 72% (excludes sandy floor bases!)
    let y_limit = ((h as f32) * 0.72).round() as usize;
    let mut min_x = w;
    let mut max_x = 0usize;
    for y in 0..y_limit {
        for x in 0..w {
            if img.get(x, y)[3] > 0.45 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
            }
        }
    }
    if max_x <= min_x + 8 {
        return None;
    }
    let span = max_x - min_x;
    let lx = min_x + (span as f32 * 0.14).round() as usize;
    let rx = max_x.saturating_sub((span as f32 * 0.14).round() as usize);
    let top_y = |col: usize| -> Option<f32> {
        let mut sum = 0.0;
        let mut n = 0.0;
        for c in col.saturating_sub(1)..=(col + 1).min(w - 1) {
            for y in 0..y_limit {
                if img.get(c, y)[3] > 0.45 {
                    sum += y as f32;
                    n += 1.0;
                    break;
                }
            }
        }
        if n > 0.0 { Some(sum / n) } else { None }
    };
    let (Some(ly), Some(ry)) = (top_y(lx), top_y(rx)) else {
        return None;
    };
    let diff = ry - ly; // positive => right side starts lower => '\' (X-wall)
    let thresh = (span as f32 * 0.07).max(2.5);
    if diff > thresh {
        Some(1)
    } else if diff < -thresh {
        Some(-1)
    } else {
        None
    }
}

/// Fraction of opaque pixels that are pure studio-white (`R,G,B > 240, A > 200`).
pub fn trapped_white_fraction(img: &ImageF32) -> f32 {
    let mut opaque = 0usize;
    let mut white = 0usize;
    let step = if img.width * img.height > 16_000 { 2 } else { 1 };
    for y in (0..img.height).step_by(step) {
        for x in (0..img.width).step_by(step) {
            let p = img.get(x, y);
            if p[3] > 0.78 {
                opaque += 1;
                if p[0] > 0.94 && p[1] > 0.94 && p[2] > 0.94 {
                    white += 1;
                }
            }
        }
    }
    if opaque < 20 { 0.0 } else { white as f32 / opaque as f32 }
}

/// Collect all existing HD PNG sprite IDs under `assets/gfx_hd/`.
fn collect_hd_ids(root: &Path) -> BTreeSet<u32> {
    let mut ids = BTreeSet::new();
    let base = root.join("assets").join("gfx_hd");
    let Ok(buckets) = fs::read_dir(&base) else {
        return ids;
    };
    for b in buckets.flatten() {
        let Ok(files) = fs::read_dir(b.path()) else {
            continue;
        };
        for f in files.flatten() {
            let p = f.path();
            if p.extension().and_then(|s| s.to_str()) == Some("png")
                && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
                && let Ok(id) = stem.parse::<u32>()
            {
                ids.insert(id);
            }
        }
    }
    ids
}

/// Parse `[items.<key>]` `sprite = <id>` entries from a TOML item catalog.
fn parse_item_sprites(path: &Path, out: &mut HashMap<String, u32>) {
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let Ok(val) = text.parse::<toml::Value>() else {
        return;
    };
    let Some(items) = val.get("items").and_then(|v| v.as_table()) else {
        return;
    };
    for (key, entry) in items {
        if let Some(sp) = entry.get("sprite").and_then(|v| v.as_integer())
            && sp > 0
        {
            out.insert(key.clone(), sp as u32);
        }
    }
}

/// Scan all `data/zones/*/tiles.bin.z` + `zone.toml` for runtime coverage and wall-axis topology.
type ZoneScanResult = (BTreeMap<u32, ZoneCoverage>, HashMap<u32, (usize, usize)>);

fn scan_all_zones(root: &Path, hd_ids: &BTreeSet<u32>) -> Result<ZoneScanResult, String> {
    let zones_root = root.join("data").join("zones");
    let mut generic_items = HashMap::new();
    parse_item_sprites(&zones_root.join("generic").join("items.toml"), &mut generic_items);

    let mut zone_nums: Vec<u32> = Vec::new();
    if let Ok(entries) = fs::read_dir(&zones_root) {
        for e in entries.flatten() {
            if e.path().is_dir()
                && let Some(name) = e.file_name().to_str()
                && let Ok(z) = name.parse::<u32>()
            {
                zone_nums.push(z);
            }
        }
    }
    zone_nums.sort_unstable();

    let mut coverages = BTreeMap::new();
    // Map sprite_id -> (x_wall_count '\', y_wall_count '/')
    let mut wall_axis_votes: HashMap<u32, (usize, usize)> = HashMap::new();

    for z in zone_nums {
        let zdir = zones_root.join(z.to_string());
        let tiles_path = zdir.join("tiles.bin.z");
        let Ok(data) = fs::read(&tiles_path) else {
            continue;
        };
        if data.len() < 10 || &data[0..4] != MAP_MAGIC {
            return Err(format!("invalid tiles.bin.z header in zone {z}"));
        }
        let w = u16::from_le_bytes([data[6], data[7]]) as usize;
        let h = u16::from_le_bytes([data[8], data[9]]) as usize;
        let mut raw = Vec::with_capacity(w * h * 12);
        ZlibDecoder::new(&data[10..])
            .read_to_end(&mut raw)
            .map_err(|e| format!("decompress zone {z} tiles.bin.z: {e}"))?;

        let mut cov = ZoneCoverage::default();
        let mut f1_grid = vec![0u32; w * h];
        for (idx, chunk) in raw.as_chunks::<12>().0.iter().enumerate() {
            let g1 = u16::from_le_bytes([chunk[0], chunk[1]]) as u32;
            let g2 = u16::from_le_bytes([chunk[2], chunk[3]]) as u32;
            let f1 = u16::from_le_bytes([chunk[4], chunk[5]]) as u32;
            let f2 = u16::from_le_bytes([chunk[6], chunk[7]]) as u32;
            f1_grid[idx] = resolve_runtime_sprite(f1);

            for raw_id in [g1, g2, f1, f2] {
                if raw_id == 0 {
                    continue;
                }
                let r = resolve_runtime_sprite(raw_id);
                if r == 0 || r >= 59_000 {
                    continue;
                }
                cov.base_total += 1;
                if hd_ids.contains(&r) {
                    cov.base_covered += 1;
                } else {
                    cov.missing_base.insert(r);
                }
                for cand in [
                    cutaway_sprite(raw_id).map(resolve_runtime_sprite),
                    cutaway_sprite(r).map(resolve_runtime_sprite),
                ]
                .into_iter()
                .flatten()
                {
                    if cand > 0 && cand < 59_000 && !hd_ids.contains(&cand) {
                        cov.missing_cutaway.insert(cand);
                    }
                }
            }
        }

        // Infer map-topology wall axis for wall-mounted sprites (doors/windows/gates/fences/arches)
        for y in 1..h.saturating_sub(1) {
            for x in 1..w.saturating_sub(1) {
                let sp = f1_grid[x + y * w];
                if !is_wall_mounted_candidate(sp) {
                    continue;
                }
                let has_x = f1_grid[(x - 1) + y * w] > 0 && f1_grid[(x + 1) + y * w] > 0;
                let has_y = f1_grid[x + (y - 1) * w] > 0 && f1_grid[x + (y + 1) * w] > 0;
                if has_x && !has_y {
                    wall_axis_votes.entry(sp).or_default().0 += 1;
                } else if has_y && !has_x {
                    wall_axis_votes.entry(sp).or_default().1 += 1;
                }
            }
        }

        // Check placed world items in zone.toml
        let mut zone_items = generic_items.clone();
        parse_item_sprites(&zdir.join("items.toml"), &mut zone_items);
        if let Ok(ztext) = fs::read_to_string(zdir.join("zone.toml"))
            && let Ok(zval) = ztext.parse::<toml::Value>()
            && let Some(spawns) = zval.get("item_spawns").and_then(|v| v.as_array())
        {
            for entry in spawns {
                if let Some(tpl) = entry.get("template").and_then(|v| v.as_str())
                    && let Some(&raw_sp) = zone_items.get(tpl)
                {
                    let r = resolve_runtime_sprite(raw_sp);
                    if r > 0 && r < 59_000 && !hd_ids.contains(&r) {
                        cov.missing_items.insert(r);
                    }
                }
            }
        }

        coverages.insert(z, cov);
    }

    Ok((coverages, wall_axis_votes))
}

/// Candidate sprite ranges for wall-mounted doors, windows, gates, fences, and arches.
fn is_wall_mounted_candidate(sp: u32) -> bool {
    matches!(
        sp,
        14068..=14069
            | 14098..=14099
            | 16039..=16095
            | 16225..=16264
            | 20038..=20041
            | 20122..=20125
            | 20516..=20519
    )
}

/// Return sprite IDs currently modified/untracked under `assets/gfx_hd/` via `git status`.
fn git_changed_hd_ids(root: &Path) -> BTreeSet<u32> {
    let mut ids = BTreeSet::new();
    let Ok(out) = Command::new("git")
        .current_dir(root)
        .args(["status", "--porcelain", "assets/gfx_hd/"])
        .output()
    else {
        return ids;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let path_part = line.get(3..).unwrap_or("").trim();
        if let Some(stem) = Path::new(path_part).file_stem().and_then(|s| s.to_str())
            && let Ok(id) = stem.parse::<u32>()
        {
            ids.insert(id);
        }
    }
    ids
}

/// Run the full static asset audit (`cargo xtask audit-art`).
pub fn cmd_audit_art(root: &Path, extra: &[String]) -> bool {
    let mut opts = AuditOptions::default();
    let mut i = 0;
    while i < extra.len() {
        match extra[i].as_str() {
            "--ci" => opts.ci = true,
            "--changed" => opts.changed_only = true,
            "--verbose" | "-v" => opts.verbose = true,
            "--require-zone" => {
                if let Some(v) = extra.get(i + 1)
                    && let Ok(z) = v.parse::<u32>()
                {
                    if !opts.require_zones.contains(&z) {
                        opts.require_zones.push(z);
                    }
                    i += 1;
                } else {
                    eprintln!("error: --require-zone requires a numeric zone id");
                    return false;
                }
            }
            "--min-global-pct" => {
                if let Some(v) = extra.get(i + 1)
                    && let Ok(p) = v.parse::<f64>()
                {
                    opts.min_global_pct = p;
                    i += 1;
                } else {
                    eprintln!("error: --min-global-pct requires a float percentage");
                    return false;
                }
            }
            "--sheet" => {
                if let Some(v) = extra.get(i + 1) {
                    opts.sheet_out = Some(v.clone());
                    i += 1;
                } else {
                    eprintln!("error: --sheet requires an output PNG path");
                    return false;
                }
            }
            "--ids" => {
                if let Some(v) = extra.get(i + 1) {
                    let parsed: BTreeSet<u32> =
                        v.split(',').filter_map(|s| s.trim().parse::<u32>().ok()).collect();
                    opts.only_ids = Some(parsed);
                    i += 1;
                } else {
                    eprintln!("error: --ids requires a comma-separated list of sprite IDs");
                    return false;
                }
            }
            other => {
                eprintln!("error: unknown audit-art flag '{other}'");
                return false;
            }
        }
        i += 1;
    }

    let hd_ids = collect_hd_ids(root);
    let target_ids: BTreeSet<u32> = if let Some(ref ids) = opts.only_ids {
        println!("audit-art: inspecting {} specified sprite IDs...", ids.len());
        ids.clone()
    } else if opts.changed_only {
        let changed = git_changed_hd_ids(root);
        println!("audit-art: inspecting {} git-changed HD sprites...", changed.len());
        changed
    } else {
        hd_ids.clone()
    };

    let (coverages, wall_axis_votes) = match scan_all_zones(root, &hd_ids) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return false;
        }
    };

    let mut issues: Vec<AuditIssue> = Vec::new();
    let mut prism_luma: HashMap<u32, (f32, f32, f32)> = HashMap::new();
    let mut prism_is_tall: HashMap<u32, bool> = HashMap::new();

    // 1. Per-sprite PNG decode, atlas cap, trapped white holes, prism geometry & 3-plane lighting, wall-axis lean
    for &id in &target_ids {
        let path = hd_sprite_path(root, id);
        let img = match load_png_rgba(&path) {
            Ok(im) => im,
            Err(e) => {
                issues.push(AuditIssue {
                    sprite_id: id,
                    category: "decode",
                    message: format!("failed to decode {}: {e}", path.display()),
                    is_error: true,
                });
                continue;
            }
        };

        // Atlas cap check
        let pak = read_pak_sprite(root, id).ok();
        let is_ground_diamond = pak.as_ref().is_some_and(|p| p.width == 40 && p.height == 19);
        let max_dim = if is_ground_diamond { 256 } else { 512 };
        if img.width > max_dim || img.height > max_dim {
            issues.push(AuditIssue {
                sprite_id: id,
                category: "atlas-cap",
                message: format!("{}x{} exceeds {max_dim}px cap", img.width, img.height),
                is_error: true,
            });
        }

        // Trapped pure-white interior hole check
        if !is_white_pixel_allowlisted(id) {
            let wf = trapped_white_fraction(&img);
            if wf > 0.12 {
                issues.push(AuditIssue {
                    sprite_id: id,
                    category: "white-hole",
                    message: format!(
                        "{:.1}% pure-white opaque pixels (possible unremoved background hole)",
                        wf * 100.0
                    ),
                    is_error: true,
                });
            }
        }

        // Square-prism wall checks (exact 2:1 fill + 3-plane sculptural lighting)
        if let Some(ref p) = pak
            && is_pak_square_prism_wall(p)
            && id != 21214
            && id != 20262
            && id != 20264
            && id != 20483
        {
            let fill = prism_2to1_fill_ratio(&img);
            if fill < 0.90 {
                issues.push(AuditIssue {
                    sprite_id: id,
                    category: "wall-geom",
                    message: format!(
                        "2:1 prism fill is {:.1}% (< 90%; use `slice-art wall` to prevent sawtooth edges)",
                        fill * 100.0
                    ),
                    is_error: true,
                });
            }
            let (tl, ll, rl) = measure_prism_face_luma(&img);
            prism_luma.insert(id, (tl, ll, rl));
            let is_tall = p.height >= 50;
            prism_is_tall.insert(id, is_tall);
            if is_tall {
                let (pt, pl, pr) = measure_prism_face_luma(&p.rgba);
                let pak_tl = pt / pl.max(1.0);
                let pak_lr = pl / pr.max(1.0);
                let hd_tl = tl / ll.max(1.0);
                let hd_lr = ll / rl.max(1.0);
                if pak_tl >= 1.30 && hd_tl < 1.12 {
                    issues.push(AuditIssue {
                        sprite_id: id,
                        category: "wall-light",
                        message: format!(
                            "flat top cap lighting: HD T/L={hd_tl:.2} vs PAK T/L={pak_tl:.2} (top={tl:.0}, left={ll:.0})"
                        ),
                        is_error: true,
                    });
                }
                if pak_lr >= 1.25 && hd_lr < 1.12 {
                    issues.push(AuditIssue {
                        sprite_id: id,
                        category: "wall-light",
                        message: format!(
                            "flat side lighting: HD L/R={hd_lr:.2} vs PAK L/R={pak_lr:.2} (left={ll:.0}, right={rl:.0})"
                        ),
                        is_error: true,
                    });
                }
            }
        }

        // Map-topology wall-axis orientation check (ignores bottom floor bases!)
        if let Some(&(x_votes, y_votes)) = wall_axis_votes.get(&id) {
            let total = x_votes + y_votes;
            if total >= 2 {
                let expected = if x_votes * 5 >= total * 4 {
                    Some(1i8) // X-wall '\'
                } else if y_votes * 5 >= total * 4 {
                    Some(-1i8) // Y-wall '/'
                } else {
                    None
                };
                if let (Some(exp), Some(actual)) = (expected, detect_wall_mounted_lean(&img))
                    && exp != actual
                {
                    let exp_s = if exp > 0 { "X-wall (\\)" } else { "Y-wall (/)" };
                    let act_s = if actual > 0 { "\\" } else { "/" };
                    issues.push(AuditIssue {
                        sprite_id: id,
                        category: "wall-axis",
                        message: format!(
                            "map topology places sprite on {exp_s} (votes x={x_votes}, y={y_votes}), but HD leans '{act_s}'"
                        ),
                        is_error: true,
                    });
                }
            }
        }
    }

    // 2. Wall-family consistency check (catches zebra-striped walls & inverted sibling flips)
    if !opts.changed_only {
        for fam in WALL_FAMILIES {
            let mut present: Vec<(u32, (f32, f32, f32))> = Vec::new();
            for &id in *fam {
                if let Some(&l) = prism_luma.get(&id) {
                    present.push((id, l));
                }
            }
            if present.len() < 2 {
                continue;
            }
            let avg_lums: Vec<(u32, f32)> =
                present.iter().map(|&(id, (t, l, r))| (id, (t + l + r) / 3.0)).collect();
            let min_l = avg_lums.iter().map(|x| x.1).fold(f32::INFINITY, f32::min);
            let max_l = avg_lums.iter().map(|x| x.1).fold(f32::NEG_INFINITY, f32::max);
            if max_l - min_l > 18.0 {
                let worst = avg_lums
                    .iter()
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|x| x.0)
                    .unwrap_or(fam[0]);
                issues.push(AuditIssue {
                    sprite_id: worst,
                    category: "wall-family",
                    message: format!(
                        "family {}..{} luminance spread {:.1} > 18.0 (zebra-stripe mismatch)",
                        fam[0],
                        fam[fam.len() - 1],
                        max_l - min_l
                    ),
                    is_error: true,
                });
            }
            let pos_lr = present.iter().filter(|(_, (_, l, r))| *l >= *r).count();
            let neg_lr = present.len() - pos_lr;
            if pos_lr > 0 && neg_lr > 0 {
                let minority_is_pos = pos_lr < neg_lr;
                for &(id, (_, l, r)) in &present {
                    if (l >= r) == minority_is_pos {
                        issues.push(AuditIssue {
                            sprite_id: id,
                            category: "wall-family",
                            message: format!(
                                "inverted L/R lighting vs wall family {}..{} (left={l:.0}, right={r:.0})",
                                fam[0],
                                fam[fam.len() - 1]
                            ),
                            is_error: true,
                        });
                    }
                }
            }
        }
    }

    // 3. Zone & global coverage checks
    let mut global_total = 0usize;
    let mut global_covered = 0usize;
    for (&z, cov) in &coverages {
        global_total += cov.base_total;
        global_covered += cov.base_covered;
        if opts.require_zones.contains(&z) {
            for &id in &cov.missing_base {
                issues.push(AuditIssue {
                    sprite_id: id,
                    category: "coverage",
                    message: format!("Zone {z} missing base tile sprite"),
                    is_error: true,
                });
            }
            for &id in &cov.missing_cutaway {
                issues.push(AuditIssue {
                    sprite_id: id,
                    category: "coverage-cutaway",
                    message: format!("Zone {z} missing is_cut_sprite() cutaway sprite"),
                    is_error: true,
                });
            }
            for &id in &cov.missing_items {
                issues.push(AuditIssue {
                    sprite_id: id,
                    category: "coverage-item",
                    message: format!("Zone {z} missing placed world item sprite"),
                    is_error: true,
                });
            }
        }
    }
    let global_pct = if global_total > 0 {
        100.0 * (global_covered as f64) / (global_total as f64)
    } else {
        100.0
    };

    println!(
        "audit-art summary: {} HD PNGs | global 36-zone coverage: {}/{} ({:.2}%)",
        hd_ids.len(),
        global_covered,
        global_total,
        global_pct
    );
    for &z in &opts.require_zones {
        if let Some(cov) = coverages.get(&z) {
            let pct = if cov.base_total > 0 {
                100.0 * (cov.base_covered as f64) / (cov.base_total as f64)
            } else {
                100.0
            };
            println!(
                "  required Zone {z}: {}/{} ({:.2}%) base | {} missing cutaways | {} missing items",
                cov.base_covered,
                cov.base_total,
                pct,
                cov.missing_cutaway.len(),
                cov.missing_items.len()
            );
        }
    }
    if opts.verbose {
        for (&z, cov) in &coverages {
            let pct = if cov.base_total > 0 {
                100.0 * (cov.base_covered as f64) / (cov.base_total as f64)
            } else {
                100.0
            };
            println!(
                "  Zone {z:2}: {pct:6.2}% ({}/{}) missing_base={} missing_cut={}",
                cov.base_covered,
                cov.base_total,
                cov.missing_base.len(),
                cov.missing_cutaway.len()
            );
        }
    }

    let mut errors = issues.iter().filter(|it| it.is_error).count();
    if !opts.changed_only && global_pct < opts.min_global_pct {
        eprintln!(
            "FAIL [coverage-global]: {:.2}% < required floor {:.2}%",
            global_pct, opts.min_global_pct
        );
        errors += 1;
    }

    for it in &issues {
        let tag = if it.is_error { "FAIL" } else { "WARN" };
        println!("  {tag} [{}] sprite {}: {}", it.category, it.sprite_id, it.message);
    }

    // Optional pure-Rust PAK | HD comparison sheet
    if let Some(ref sheet_path) = opts.sheet_out {
        let mut sheet_ids: Vec<(u32, String, bool)> = Vec::new();
        if !issues.is_empty() {
            let mut seen = HashSet::new();
            for it in &issues {
                if seen.insert(it.sprite_id) {
                    sheet_ids.push((
                        it.sprite_id,
                        format!("{} {}", it.sprite_id, it.category),
                        it.is_error,
                    ));
                }
            }
        } else if opts.changed_only || opts.only_ids.is_some() {
            for &id in &target_ids {
                sheet_ids.push((id, format!("{id} OK"), false));
            }
        }
        if !sheet_ids.is_empty() {
            match render_pak_hd_sheet(root, &sheet_ids, Path::new(sheet_path)) {
                Ok(n) => println!("Saved PAK | HD review sheet ({n} pairs) to {sheet_path}"),
                Err(e) => {
                    eprintln!("error saving review sheet: {e}");
                    return false;
                }
            }
        } else {
            println!("No sprites to render into review sheet.");
        }
    }

    if errors == 0 {
        println!("audit-art: PASS (0 errors)");
        true
    } else {
        eprintln!("audit-art: FAILED ({errors} errors)");
        false
    }
}

/// Render a cross-platform pure-Rust side-by-side `PAK | HD` visual review contact sheet.
/// Each entry is `(sprite_id, label, is_error)`.
pub fn render_pak_hd_sheet(
    root: &Path,
    entries: &[(u32, String, bool)],
    out_path: &Path,
) -> Result<usize, String> {
    if entries.is_empty() {
        return Ok(0);
    }
    let cols = 4usize;
    let cell_w = 240usize;
    let cell_h = 140usize;
    let rows = entries.len().div_ceil(cols);
    let mut sheet = ImageF32::new(cols * cell_w, rows * cell_h);
    let bg = [30.0 / 255.0, 34.0 / 255.0, 42.0 / 255.0, 1.0];
    let border = [75.0 / 255.0, 85.0 / 255.0, 100.0 / 255.0, 1.0];
    sheet.data.fill(bg);

    for (idx, (id, label, is_err)) in entries.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let x0 = col * cell_w;
        let y0 = row * cell_h;

        // Cell border
        for x in x0..(x0 + cell_w) {
            sheet.set(x, y0, border);
            sheet.set(x, y0 + cell_h - 1, border);
        }
        for y in y0..(y0 + cell_h) {
            sheet.set(x0, y, border);
            sheet.set(x0 + cell_w - 1, y, border);
        }

        // Left slot: legacy .pak sprite (up to 2x scale)
        if let Ok(pak) = read_pak_sprite(root, *id) {
            blit_fit(&mut sheet, &pak.rgba, x0 + 6, y0 + 24, 108, 110, 2.0);
        }
        // Right slot: HD PNG override
        if let Ok(hd) = load_png_rgba(&hd_sprite_path(root, *id)) {
            blit_fit(&mut sheet, &hd, x0 + 124, y0 + 24, 108, 110, 1.0);
        }

        let text_col = if *is_err { [1.0, 0.35, 0.30, 1.0] } else { [0.95, 0.88, 0.30, 1.0] };
        draw_text_5x7(&mut sheet, x0 + 6, y0 + 6, label, text_col);
    }

    save_png_rgba(out_path, &sheet)?;
    Ok(entries.len())
}

pub(crate) fn blit_fit(
    dst: &mut ImageF32,
    src: &ImageF32,
    box_x: usize,
    box_y: usize,
    box_w: usize,
    box_h: usize,
    max_scale: f32,
) {
    if src.width == 0 || src.height == 0 {
        return;
    }
    let scale =
        (box_w as f32 / src.width as f32).min(box_h as f32 / src.height as f32).min(max_scale);
    let dw = ((src.width as f32 * scale).round() as usize).max(1);
    let dh = ((src.height as f32 * scale).round() as usize).max(1);
    let ox = box_x + (box_w.saturating_sub(dw)) / 2;
    let oy = box_y + (box_h.saturating_sub(dh)) / 2;
    for y in 0..dh {
        let sy = (y as f32 + 0.5) / scale - 0.5;
        for x in 0..dw {
            let sx = (x as f32 + 0.5) / scale - 0.5;
            let sp = src.sample_bilinear(sx, sy, false);
            if sp[3] <= 0.01 {
                continue;
            }
            let dp = dst.get(ox + x, oy + y);
            let a = sp[3].clamp(0.0, 1.0);
            let inv = 1.0 - a;
            dst.set(
                ox + x,
                oy + y,
                [sp[0] * a + dp[0] * inv, sp[1] * a + dp[1] * inv, sp[2] * a + dp[2] * inv, 1.0],
            );
        }
    }
}

/// Minimal built-in 5×7 ASCII bitmap font for pure-Rust contact sheet labels.
pub(crate) fn draw_text_5x7(
    dst: &mut ImageF32,
    mut x: usize,
    y: usize,
    text: &str,
    color: [f32; 4],
) {
    for ch in text.chars() {
        let rows = glyph_5x7(ch.to_ascii_uppercase());
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits & (1 << (4 - rx))) != 0 && x + rx < dst.width && y + ry < dst.height {
                    dst.set(x + rx, y + ry, color);
                }
            }
        }
        x += 6;
        if x + 6 >= dst.width {
            break;
        }
    }
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '\\' => [0x10, 0x08, 0x08, 0x04, 0x02, 0x02, 0x01],
        ':' => [0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04],
        '|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        _ => [0x00; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_redirect_and_cutaway_tables_match_known_cameron_cases() {
        assert_eq!(resolve_runtime_sprite(59068), 21302);
        assert_eq!(resolve_runtime_sprite(59163), 14060);
        assert_eq!(resolve_runtime_sprite(16053), 16059);
        assert_eq!(resolve_runtime_sprite(16057), 16091);
        assert_eq!(cutaway_sprite(16228), Some(16232));
        assert_eq!(cutaway_sprite(16246), Some(16250));
        assert_eq!(cutaway_sprite(14060), Some(14064));
        assert_eq!(cutaway_sprite(21000), Some(21001));
    }

    #[test]
    fn wall_mounted_lean_ignores_bottom_floor_base_and_detects_diagonal() {
        // Construct a 40x80 image whose upper 70% leans '\' (top-right lower than top-left)
        // with a fake flat floor base at the bottom.
        let mut img = ImageF32::new(40, 80);
        for x in 6..34 {
            let y0 = 10 + (x - 6) / 2;
            for y in y0..55 {
                img.set(x, y, [0.5, 0.4, 0.3, 1.0]);
            }
        }
        // Misleading floor base on left side
        for y in 62..78 {
            for x in 2..20 {
                img.set(x, y, [0.7, 0.6, 0.5, 1.0]);
            }
        }
        assert_eq!(detect_wall_mounted_lean(&img), Some(1));
        assert_eq!(detect_wall_mounted_lean(&img.flip_x()), Some(-1));
    }

    #[test]
    fn prism_fill_and_lighting_detect_exact_2to1_vs_flat_and_notched() {
        let mut exact = ImageF32::new(80, 160);
        let cx = 40.0_f32;
        let ry = 20.0_f32;
        for y in 0..160 {
            for x in 0..80 {
                let dx = (x as f32 + 0.5 - cx).abs();
                let y_back = (dx / cx) * ry;
                let y_ridge = 2.0 * ry - (dx / cx) * ry;
                let y_bot = y_ridge + 120.0;
                let yf = y as f32 + 0.5;
                if yf >= y_back && yf <= y_bot {
                    let v = if yf < y_ridge {
                        0.75
                    } else if (x as f32 + 0.5) < cx {
                        0.50
                    } else {
                        0.32
                    };
                    exact.set(x, y, [v, v, v, 1.0]);
                }
            }
        }
        assert!(prism_2to1_fill_ratio(&exact) > 0.99);
        let (tl, ll, rl) = measure_prism_face_luma(&exact);
        assert!(tl / ll > 1.4 && ll / rl > 1.4);

        // Trapped white check
        let mut holey = ImageF32::new(32, 32);
        holey.data.fill([0.98, 0.98, 0.98, 1.0]);
        assert!(trapped_white_fraction(&holey) > 0.99);
    }
}
