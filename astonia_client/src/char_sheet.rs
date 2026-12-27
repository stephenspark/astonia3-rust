//! Variable-frame HD 3D-baked character sprite sheet manifests, async PNG loader,
//! and action/direction/sub-tick frame resolver.
//!
//! Layout on disk:
//! ```text
//! assets/gfx_hd/chars/<archetype>/
//!   manifest.toml
//!   idle.png       # dirs rows × frames cols
//!   walk.png
//!   attack1.png
//!   cast.png
//!   death.png
//! ```

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::upscale::{self, SpriteShade, DDFX_MAX_FREEZE};

/// Metadata for a single animation sprite sheet (rows = directions, cols = frames).
#[derive(Clone, Debug, PartialEq)]
pub struct CharAnimSpec {
    pub file: String,
    pub dirs: u32,
    pub frames: u32,
    pub fps: f32,
    pub looping: bool,
}

impl Default for CharAnimSpec {
    fn default() -> Self {
        Self { file: String::new(), dirs: 8, frames: 16, fps: 12.0, looping: false }
    }
}

/// Per-archetype manifest loaded from `assets/gfx_hd/chars/<nr>/manifest.toml`.
#[derive(Clone, Debug, PartialEq)]
pub struct CharSheetManifest {
    pub archetype: i32,
    pub name: String,
    pub frame_w: u32,
    pub frame_h: u32,
    pub display_w: f32,
    pub display_h: f32,
    pub foot_x: f32,
    pub foot_y: f32,
    pub anims: HashMap<String, CharAnimSpec>,
}

/// Resolved animation sheet file, row, and frame index for one draw call.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedFrame<'a> {
    pub file: &'a str,
    pub row: u32,
    pub frame: u32,
    pub frame_w: u32,
    pub frame_h: u32,
}

/// Character draw payload carried on `CDl` when an entity is eligible for HD sheet rendering.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct CharHdDraw {
    pub raw_cspr: i32,
    pub archetype: i32,
    pub entity_id: u32,
    pub dir: u8,
    pub action: u8,
    pub step: u16,
    pub duration: u16,
    pub seed: u16,
    pub c1: u16,
    pub c2: u16,
    pub c3: u16,
    pub rhand_equip: u8,
    pub lhand_equip: u8,
    pub health: u8,
}

/// Parse a lightweight `manifest.toml` without pulling external TOML/serde crates into `astonia_client`.
pub fn parse_manifest(text: &str, fallback_archetype: i32) -> Result<CharSheetManifest, String> {
    let mut m = CharSheetManifest {
        archetype: fallback_archetype,
        name: format!("Archetype {fallback_archetype}"),
        frame_w: 192,
        frame_h: 192,
        display_w: 88.0,
        display_h: 88.0,
        foot_x: 0.50,
        foot_y: 0.80,
        anims: HashMap::new(),
    };

    let mut cur_anim: Option<String> = None;

    for (line_no, raw_line) in text.lines().enumerate() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = line[1..line.len() - 1].trim();
            if let Some(anim_name) = section.strip_prefix("anim.") {
                let key = anim_name.trim().to_string();
                if key.is_empty() {
                    return Err(format!("line {}: empty [anim.] section", line_no + 1));
                }
                let entry = m.anims.entry(key.clone()).or_insert_with(|| CharAnimSpec {
                    looping: key == "idle",
                    ..CharAnimSpec::default()
                });
                if key == "idle" {
                    entry.looping = true;
                }
                cur_anim = Some(key);
            } else {
                cur_anim = None;
            }
            continue;
        }

        let Some((k_raw, v_raw)) = line.split_once('=') else {
            return Err(format!("line {}: expected key = value", line_no + 1));
        };
        let key = k_raw.trim();
        let val = v_raw.trim();

        if let Some(ref anim_key) = cur_anim {
            let spec = m.anims.entry(anim_key.clone()).or_default();
            match key {
                "file" => spec.file = unquote(val),
                "dirs" => {
                    spec.dirs = val
                        .parse::<u32>()
                        .map_err(|_| format!("line {}: bad dirs '{val}'", line_no + 1))?
                        .max(1);
                }
                "frames" => {
                    spec.frames = val
                        .parse::<u32>()
                        .map_err(|_| format!("line {}: bad frames '{val}'", line_no + 1))?
                        .max(1);
                }
                "fps" => {
                    spec.fps = val
                        .parse::<f32>()
                        .map_err(|_| format!("line {}: bad fps '{val}'", line_no + 1))?
                        .max(0.1);
                }
                "loop" | "looping" => {
                    spec.looping = matches!(val, "true" | "1");
                }
                _ => {}
            }
        } else {
            match key {
                "archetype" => {
                    m.archetype = val
                        .parse::<i32>()
                        .map_err(|_| format!("line {}: bad archetype '{val}'", line_no + 1))?;
                }
                "name" => m.name = unquote(val),
                "frame_w" => {
                    m.frame_w = val
                        .parse::<u32>()
                        .map_err(|_| format!("line {}: bad frame_w '{val}'", line_no + 1))?
                        .max(1);
                }
                "frame_h" => {
                    m.frame_h = val
                        .parse::<u32>()
                        .map_err(|_| format!("line {}: bad frame_h '{val}'", line_no + 1))?
                        .max(1);
                }
                "display_w" => {
                    m.display_w = val
                        .parse::<f32>()
                        .map_err(|_| format!("line {}: bad display_w '{val}'", line_no + 1))?
                        .max(1.0);
                }
                "display_h" => {
                    m.display_h = val
                        .parse::<f32>()
                        .map_err(|_| format!("line {}: bad display_h '{val}'", line_no + 1))?
                        .max(1.0);
                }
                "foot_x" => {
                    m.foot_x = val
                        .parse::<f32>()
                        .map_err(|_| format!("line {}: bad foot_x '{val}'", line_no + 1))?
                        .clamp(0.0, 1.0);
                }
                "foot_y" => {
                    m.foot_y = val
                        .parse::<f32>()
                        .map_err(|_| format!("line {}: bad foot_y '{val}'", line_no + 1))?
                        .clamp(0.0, 1.0);
                }
                _ => {}
            }
        }
    }

    m.anims.retain(|_, v| !v.file.is_empty());
    if m.anims.is_empty() {
        return Err("manifest has no valid [anim.*] entries".to_string());
    }
    Ok(m)
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    for (i, ch) in line.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..i],
            _ => {}
        }
    }
    line
}

fn unquote(val: &str) -> String {
    let trimmed = val.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

impl CharSheetManifest {
    /// Resolve Astonia protocol `(action, dir, step, duration)` + sub-tick interpolation
    /// into the exact sprite sheet file, direction row, and frame column.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_frame(
        &self,
        action: i32,
        dir_idx: i32,
        step: i32,
        duration: i32,
        subtick_alpha: f32,
        time_sec: f32,
        phase_seed: u32,
    ) -> Option<ResolvedFrame<'_>> {
        let (spec, range_start, range_end, is_idle) = self.pick_anim(action)?;

        let zdir = dir_idx.clamp(0, 7) as u32;
        let row = match spec.dirs {
            8 => zdir,
            4 => zdir / 2,
            n => ((zdir * n) / 8).min(n.saturating_sub(1)),
        };

        let frames = spec.frames.max(1);
        let frame = if is_idle || duration <= 0 {
            if frames <= 1 {
                0
            } else {
                let seed_sec = (phase_seed % 997) as f32 * 0.013;
                let t = (time_sec + seed_sec).max(0.0) * spec.fps.max(0.1);
                (t.floor() as u32) % frames
            }
        } else {
            let fstep = (step as f32 + subtick_alpha.clamp(0.0, 1.0)).max(0.0);
            let raw_prog = (fstep / duration as f32).clamp(0.0, 0.9999);
            let prog = (range_start + raw_prog * (range_end - range_start)).clamp(0.0, 0.9999);
            ((prog * frames as f32).floor() as u32).min(frames - 1)
        };

        Some(ResolvedFrame {
            file: &spec.file,
            row,
            frame,
            frame_w: self.frame_w,
            frame_h: self.frame_h,
        })
    }

    fn pick_anim(&self, action: i32) -> Option<(&CharAnimSpec, f32, f32, bool)> {
        let get = |k: &str| self.anims.get(k);
        match action {
            0 | 60 => get("idle").map(|s| (s, 0.0, 1.0, true)),
            1 => get("walk").or_else(|| get("idle")).map(|s| (s, 0.0, 1.0, false)),
            2 | 3 => get("take")
                .or_else(|| get("use"))
                .or_else(|| get("idle"))
                .map(|s| (s, 0.0, 1.0, false)),
            4 => get("attack1").or_else(|| get("idle")).map(|s| (s, 0.0, 1.0, false)),
            5 => get("attack2")
                .or_else(|| get("attack1"))
                .or_else(|| get("idle"))
                .map(|s| (s, 0.0, 1.0, false)),
            6 => get("attack3")
                .or_else(|| get("attack1"))
                .or_else(|| get("idle"))
                .map(|s| (s, 0.0, 1.0, false)),
            7 | 24 => get("use")
                .or_else(|| get("attack1"))
                .or_else(|| get("idle"))
                .map(|s| (s, 0.0, 1.0, false)),
            10 | 12 | 17 | 20 => {
                if let Some(s) = get("cast_start") {
                    Some((s, 0.0, 1.0, false))
                } else if let Some(s) = get("cast") {
                    Some((s, 0.0, 0.5, false))
                } else {
                    get("attack1").or_else(|| get("idle")).map(|s| (s, 0.0, 1.0, false))
                }
            }
            11 | 13 | 18 | 21 => {
                if let Some(s) = get("cast_end") {
                    Some((s, 0.0, 1.0, false))
                } else if let Some(s) = get("cast") {
                    Some((s, 0.5, 1.0, false))
                } else {
                    get("attack1").or_else(|| get("idle")).map(|s| (s, 0.0, 1.0, false))
                }
            }
            14..=16 | 19 | 22 | 23 | 25..=28 => get("cast_self")
                .or_else(|| get("cast"))
                .or_else(|| get("attack1"))
                .or_else(|| get("idle"))
                .map(|s| (s, 0.0, 1.0, false)),
            50 => get("death").or_else(|| get("idle")).map(|s| (s, 0.0, 1.0, false)),
            _ => get("idle").map(|s| (s, 0.0, 1.0, true)),
        }
    }
}

/// Compute UV sub-rectangle for `(row, frame)` inside a `(sheet_w, sheet_h)` sheet,
/// inset by half a texel to guarantee zero edge bleeding between adjacent cells.
pub fn compute_sheet_uv(
    row: u32,
    frame: u32,
    frame_w: u32,
    frame_h: u32,
    sheet_w: u32,
    sheet_h: u32,
) -> [f32; 4] {
    let sw = sheet_w.max(1) as f32;
    let sh = sheet_h.max(1) as f32;
    let x0 = (frame * frame_w) as f32;
    let y0 = (row * frame_h) as f32;
    let x1 = ((frame + 1) * frame_w).min(sheet_w) as f32;
    let y1 = ((row + 1) * frame_h).min(sheet_h) as f32;
    let u0 = (x0 + 0.5) / sw;
    let v0 = (y0 + 0.5) / sh;
    let u1 = (x1 - 0.5).max(x0 + 0.5) / sw;
    let v1 = (y1 - 0.5).max(y0 + 0.5) / sh;
    [u0, v0, u1, v1]
}

/// Compute GPU quad vertex color multiplier from Astonia's tile light, colorbalance
/// (fire/ice/cursed/underwater/infrared variants), freeze, and stealth grid flags.
pub fn compute_char_tint(shade: SpriteShade, freeze: i32, grid: i32) -> [f32; 4] {
    let l_scale = upscale::hd_light_scale(shade.ml, shade.gamma);

    let cr_f = (shade.cr as f32 * 0.75).trunc() / 255.0;
    let cg_f = ((shade.cg as f32 * 0.75).trunc() * 0.75).trunc() / 255.0;
    let cb_f = shade.cb as f32 / 255.0;
    let cl_f = shade.clight as f32 / 255.0;

    let mut r = (1.0 + cl_f + cr_f - cg_f * 0.5 - cb_f * 0.5).clamp(0.15, 1.85);
    let mut g = (1.0 + cl_f + cg_f - cr_f * 0.5 - cb_f * 0.5).clamp(0.15, 1.85);
    let mut b = (1.0 + cl_f + cb_f - cr_f * 0.5 - cg_f * 0.5).clamp(0.15, 1.85);

    if shade.sat != 0 {
        let sat_t = (shade.sat as f32 / 20.0).clamp(-1.0, 1.0);
        let grey = (r + g + b) / 3.0;
        r = r * (1.0 - sat_t) + grey * sat_t;
        g = g * (1.0 - sat_t) + grey * sat_t;
        b = b * (1.0 - sat_t) + grey * sat_t;
    }

    r *= l_scale;
    g *= l_scale;
    b *= l_scale;

    if freeze > 0 {
        let t = (freeze as f32 / DDFX_MAX_FREEZE as f32).clamp(0.0, 0.75);
        r *= 1.0 - t * 0.48;
        g *= 1.0 - t * 0.16;
        b *= 1.0 + t * 0.35;
    }

    let alpha = if grid != 0 { 0.48 } else { 1.0 };
    [r.max(0.0), g.max(0.0), b.max(0.0), alpha]
}

type SheetKey = (i32, String);
type DecodeMsg = (SheetKey, Option<(u32, u32, Vec<u8>)>);

/// Non-blocking manifest index + background PNG sheet decoder for `assets/gfx_hd/chars/`.
pub struct CharSheetCache {
    manifests: HashMap<i32, CharSheetManifest>,
    /// Maps `(archetype, file)` -> `Some((tex_idx, w, h))` once uploaded, or `None` if missing/failed.
    uploaded: HashMap<SheetKey, Option<(usize, u32, u32)>>,
    pending: HashSet<SheetKey>,
    req_tx: Option<Sender<(SheetKey, String)>>,
    resp_rx: Option<Receiver<DecodeMsg>>,
    initialized: bool,
}

impl CharSheetCache {
    pub fn new() -> Self {
        Self {
            manifests: HashMap::new(),
            uploaded: HashMap::new(),
            pending: HashSet::new(),
            req_tx: None,
            resp_rx: None,
            initialized: false,
        }
    }

    /// Scan `assets/gfx_hd/chars/*/manifest.toml` once (fast, <1 ms) and start background decoder.
    pub fn ensure_initialized(&mut self) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        self.scan_manifests(Path::new("assets/gfx_hd/chars"));

        if self.manifests.is_empty() {
            return;
        }
        let (req_tx, req_rx) = mpsc::channel::<(SheetKey, String)>();
        let (resp_tx, resp_rx) = mpsc::channel::<DecodeMsg>();
        if thread::Builder::new()
            .name("hd-char-sheet-decode".into())
            .spawn(move || {
                while let Ok((key, path)) = req_rx.recv() {
                    let decoded = upscale::load_rgba_png(&path);
                    if resp_tx.send((key, decoded)).is_err() {
                        break;
                    }
                }
            })
            .is_ok()
        {
            self.req_tx = Some(req_tx);
            self.resp_rx = Some(resp_rx);
        }
    }

    /// Clear cached sheets & rescan `assets/gfx_hd/chars/` (called on Ctrl+R hot-reload).
    pub fn reset(&mut self) {
        self.manifests.clear();
        self.uploaded.clear();
        self.pending.clear();
        self.req_tx = None;
        self.resp_rx = None;
        self.initialized = false;
    }

    fn scan_manifests(&mut self, root: &Path) {
        let Ok(entries) = fs::read_dir(root) else {
            return;
        };
        for entry in entries.flatten() {
            let dir_path = entry.path();
            if !dir_path.is_dir() {
                continue;
            }
            let Some(folder_nr) =
                dir_path.file_name().and_then(|s| s.to_str()).and_then(|s| s.parse::<i32>().ok())
            else {
                continue;
            };
            let manifest_path = dir_path.join("manifest.toml");
            let Ok(text) = fs::read_to_string(&manifest_path) else {
                continue;
            };
            match parse_manifest(&text, folder_nr) {
                Ok(manifest) => {
                    self.manifests.insert(manifest.archetype, manifest);
                }
                Err(err) => {
                    crate::log_note!("char_sheet: skipping {}: {}", manifest_path.display(), err);
                }
            }
        }
    }

    pub fn manifest(&mut self, archetype: i32) -> Option<&CharSheetManifest> {
        self.ensure_initialized();
        self.manifests.get(&archetype)
    }

    /// Drain any background-decoded sprite sheets, calling `upload_fn(w, h, rgba) -> tex_idx`.
    pub fn drain_ready<F>(&mut self, mut upload_fn: F)
    where
        F: FnMut(u32, u32, &[u8]) -> usize,
    {
        let Some(rx) = self.resp_rx.as_ref() else {
            return;
        };
        while let Ok((key, decoded)) = rx.try_recv() {
            self.pending.remove(&key);
            if let Some((w, h, rgba)) = decoded {
                let idx = upload_fn(w, h, &rgba);
                self.uploaded.insert(key, Some((idx, w, h)));
            } else {
                self.uploaded.insert(key, None);
            }
        }
    }

    /// Look up an uploaded GPU texture slot for `(archetype, file)`, or queue an async decode.
    pub fn get_or_request(&mut self, archetype: i32, file: &str) -> Option<(usize, u32, u32)> {
        let key = (archetype, file.to_string());
        if let Some(entry) = self.uploaded.get(&key) {
            return *entry;
        }
        if !self.pending.contains(&key) {
            if let Some(tx) = self.req_tx.as_ref() {
                let path = format!("assets/gfx_hd/chars/{archetype}/{file}");
                if tx.send((key.clone(), path)).is_ok() {
                    self.pending.insert(key);
                }
            }
        }
        None
    }
}

impl Default for CharSheetCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "char_sheet_tests.rs"]
mod tests;
