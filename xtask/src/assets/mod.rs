//! Pure-Rust 3D character/item GLB exporters and 2D painterly HD sprite pipeline.
//! Replaces all Python & Blender asset scripts under `tools/`.

pub mod creatures;
pub mod glb;
pub mod humanoid;
pub mod items;
pub mod math;
pub mod mesh;
pub mod painterly;
pub mod rig;
pub mod roster;
pub mod skeleton;

use std::collections::HashSet;
use std::path::Path;
use std::time::Instant;

use glb::write_glb;
use painterly::{
    extract_white_bg_rgba, fit_rgba_to_pak_sprite, load_embedded_textures, load_png_rgba,
    read_pak_sprite, save_png_rgba, slice_ground_3x3, slice_wall_prism, split_grid_cells,
};
use roster::all_character_jobs;

/// `cargo xtask export-chars [--only 86,76,8]`
pub fn cmd_export_chars(root: &Path, extra: &[String]) -> bool {
    let mut only: Option<HashSet<i32>> = None;
    let mut i = 0;
    while i < extra.len() {
        if extra[i] == "--only" {
            let Some(val) = extra.get(i + 1) else {
                eprintln!("error: --only requires a comma-separated list of archetype IDs");
                return false;
            };
            let set: HashSet<i32> =
                val.split(',').filter_map(|s| s.trim().parse::<i32>().ok()).collect();
            only = Some(set);
            i += 1;
        } else {
            eprintln!("error: unknown export-chars argument '{}'", extra[i]);
            return false;
        }
        i += 1;
    }

    let t0 = Instant::now();
    let tex_cache = load_embedded_textures(root);
    let mut jobs = all_character_jobs();
    if let Some(ref set) = only {
        jobs.retain(|j| set.contains(&j.archetype));
    }

    let mut total_bytes = 0usize;
    for (idx, job) in jobs.iter().enumerate() {
        let built = job.build();
        let out_path = root
            .join("assets")
            .join("models")
            .join("chars")
            .join(job.archetype.to_string())
            .join("model.glb");
        match write_glb(
            &out_path,
            &built.mesh_name,
            &built.materials,
            &built.primitives,
            &built.bones,
            &built.clips,
            &tex_cache,
        ) {
            Ok(n) => {
                total_bytes += n;
                println!(
                    "[{:02}/{:02}] archetype={:3} ({:<30}) -> {:6.1} KiB",
                    idx + 1,
                    jobs.len(),
                    job.archetype,
                    job.name,
                    n as f64 / 1024.0
                );
            }
            Err(e) => {
                eprintln!("error exporting archetype {}: {e}", job.archetype);
                return false;
            }
        }
    }
    println!(
        "[export_chars] Exported {} real-time 3D models ({:.2} MiB total) in {:.2}s",
        jobs.len(),
        total_bytes as f64 / (1024.0 * 1024.0),
        t0.elapsed().as_secs_f64()
    );
    true
}

/// `cargo xtask export-items`
pub fn cmd_export_items(root: &Path) -> bool {
    match items::export_all_items(root) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("error: {e}");
            false
        }
    }
}

/// `cargo xtask slice-art ground <src.png> <id1,id2,...> [--axis-aligned]`
/// `cargo xtask slice-art prop <src.png> <sprite_id> [--flip-x] [--stretch]`
/// `cargo xtask slice-art sheet <src.png> <rows> <cols> <id1,id2,...> [--flip-x]`
pub fn cmd_slice_art(root: &Path, extra: &[String]) -> bool {
    let Some(mode) = extra.first().map(|s| s.as_str()) else {
        eprintln!("Usage:");
        eprintln!("  cargo xtask slice-art ground <src.png> <id1,id2,...> [--axis-aligned]");
        eprintln!("  cargo xtask slice-art prop <src.png> <sprite_id> [--flip-x] [--stretch]");
        eprintln!("  cargo xtask slice-art sheet <src.png> <rows> <cols> <id1,id2,...> [--flip-x]");
        return false;
    };
    match mode {
        "ground" => {
            let (Some(src), Some(ids_str)) = (extra.get(1), extra.get(2)) else {
                eprintln!("error: slice-art ground requires <src.png> <id1,id2,...>");
                return false;
            };
            let ids: Vec<u32> = ids_str.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            let axis = extra.iter().any(|a| a == "--axis-aligned");
            match slice_ground_3x3(root, Path::new(src), &ids, axis) {
                Ok(n) => {
                    println!("Sliced {n} HD ground tiles into assets/gfx_hd/");
                    true
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    false
                }
            }
        }
        "wall" => {
            let (Some(src), Some(ids_str)) = (extra.get(1), extra.get(2)) else {
                eprintln!("error: slice-art wall requires <src.png> <id1,id2,...> [--dark]");
                return false;
            };
            let ids: Vec<u32> = ids_str.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            let tint =
                if extra.iter().any(|a| a == "--dark") { [0.68, 0.70, 0.74] } else { [1.0; 3] };
            match slice_wall_prism(root, Path::new(src), &ids, tint) {
                Ok(n) => {
                    println!("Projected {n} exact 2:1 isometric HD wall tiles into assets/gfx_hd/");
                    true
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    false
                }
            }
        }
        "prop" => {
            let (Some(src), Some(id_str)) = (extra.get(1), extra.get(2)) else {
                eprintln!("error: slice-art prop requires <src.png> <sprite_id>");
                return false;
            };
            let Ok(spr_id) = id_str.parse::<u32>() else {
                eprintln!("error: invalid sprite_id '{id_str}'");
                return false;
            };
            let flip_x = extra.iter().any(|a| a == "--flip-x");
            let stretch = extra.iter().any(|a| a == "--stretch");
            let Ok(img) = load_png_rgba(Path::new(src)) else {
                eprintln!("error: failed to load PNG '{src}'");
                return false;
            };
            let cut = extract_white_bg_rgba(&img, true);
            match fit_rgba_to_pak_sprite(root, &cut, spr_id, flip_x, stretch) {
                Ok(_) => {
                    println!("Installed HD prop sprite {spr_id}");
                    true
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    false
                }
            }
        }
        "sheet" => {
            let (Some(src), Some(r_s), Some(c_s), Some(ids_str)) =
                (extra.get(1), extra.get(2), extra.get(3), extra.get(4))
            else {
                eprintln!("error: slice-art sheet requires <src.png> <rows> <cols> <id1,id2,...>");
                return false;
            };
            let (Ok(rows), Ok(cols)) = (r_s.parse::<usize>(), c_s.parse::<usize>()) else {
                eprintln!("error: invalid rows/cols");
                return false;
            };
            let ids: Vec<u32> = ids_str.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            let flip_x = extra.iter().any(|a| a == "--flip-x");
            let img = match load_png_rgba(Path::new(src)) {
                Ok(i) => i,
                Err(e) => {
                    eprintln!("error: {e}");
                    return false;
                }
            };
            let cells = split_grid_cells(&img, rows, cols, 8);
            for (cell, &spr_id) in cells.iter().zip(ids.iter()) {
                let cut = extract_white_bg_rgba(cell, true);
                if let Err(e) = fit_rgba_to_pak_sprite(root, &cut, spr_id, flip_x, false) {
                    eprintln!("error fitting sprite {spr_id}: {e}");
                    return false;
                }
            }
            println!("Installed {} HD sheet sprites", cells.len().min(ids.len()));
            true
        }
        "dump" => {
            let (Some(ids_str), Some(out_dir)) = (extra.get(1), extra.get(2)) else {
                eprintln!("error: slice-art dump requires <id1,id2,...> <out_dir>");
                return false;
            };
            let out_path = Path::new(out_dir);
            let ids: Vec<u32> = ids_str.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            for &spr_id in &ids {
                match read_pak_sprite(root, spr_id) {
                    Ok(pak) => {
                        let dst = out_path.join(format!("{spr_id}.png"));
                        if let Err(e) = save_png_rgba(&dst, &pak.rgba) {
                            eprintln!("error saving {spr_id}: {e}");
                            return false;
                        }
                        println!("dumped {spr_id} ({}x{})", pak.width, pak.height);
                    }
                    Err(e) => eprintln!("skip {spr_id}: {e}"),
                }
            }
            true
        }
        other => {
            eprintln!("error: unknown slice-art mode '{other}'");
            false
        }
    }
}
