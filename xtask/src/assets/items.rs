//! Standalone Modular 3D Equipment Prop Exporter (`export_all_items.py` port).
//!
//! Exports all 11 rigid hand-socketed 3D weapons, staves, shields, arcane orbs,
//! and lit/unlit handheld torches into `assets/models/items/<equip_id>/model.glb`.

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use super::glb::{MaterialSpec, write_glb};
use super::math::{Mat4, deg, v3};
use super::mesh::{ModelBuilder, RawMesh};

struct ItemMats {
    steel: usize,
    iron: usize,
    gold: usize,
    leather: usize,
    wood: usize,
    char_mat: usize,
    crest: usize,
    glow: usize,
}

fn add_common_mats(mb: &mut ModelBuilder, glow_col: [f32; 3]) -> ItemMats {
    ItemMats {
        steel: mb.add_material(
            MaterialSpec::new("Item_Steel", [0.76, 0.80, 0.86])
                .with_dark([0.30, 0.32, 0.38])
                .with_pbr(0.92, 0.22),
        ),
        iron: mb.add_material(
            MaterialSpec::new("Item_Iron", [0.34, 0.36, 0.40])
                .with_dark([0.14, 0.15, 0.18])
                .with_pbr(0.84, 0.40),
        ),
        gold: mb.add_material(
            MaterialSpec::new("Item_Gold", [0.86, 0.68, 0.24])
                .with_dark([0.38, 0.26, 0.08])
                .with_pbr(0.86, 0.28),
        ),
        leather: mb.add_material(
            MaterialSpec::new("Item_Leather", [0.28, 0.16, 0.08])
                .with_dark([0.10, 0.05, 0.03])
                .with_pbr(0.0, 0.72),
        ),
        wood: mb.add_material(
            MaterialSpec::new("Item_Wood", [0.32, 0.20, 0.10])
                .with_dark([0.12, 0.07, 0.03])
                .with_pbr(0.0, 0.78),
        ),
        char_mat: mb.add_material(
            MaterialSpec::new("Item_Char", [0.14, 0.11, 0.09])
                .with_dark([0.05, 0.04, 0.03])
                .with_pbr(0.0, 0.92),
        ),
        crest: mb.add_material(
            MaterialSpec::new("Item_Crest", [0.18, 0.28, 0.52])
                .with_dark([0.08, 0.12, 0.24])
                .with_pbr(0.10, 0.62),
        ),
        glow: mb.add_material(
            MaterialSpec::new("Item_Glow", glow_col)
                .with_dark(glow_col)
                .with_emission(glow_col, 6.2),
        ),
    }
}

fn build_blade(blen: f32, bw: f32, gw: f32, tilt_deg: f32) -> ModelBuilder {
    let mut mb = ModelBuilder::new();
    let m = add_common_mats(&mut mb, [1.0, 0.56, 0.14]);
    let rot = Mat4::from_euler_xyz((deg(tilt_deg), 0.0, 0.0));

    let mut bm_g = RawMesh::new();
    bm_g.add_cone_mat(8, 0.020, 0.022, 0.20, rot);
    mb.add_part(bm_g, m.leather, 0, true);

    let mut bm_h = RawMesh::new();
    bm_h.add_cube_mat(
        rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.10)))
            .mul_mat4(Mat4::from_scale(v3(gw, 0.036, 0.036))),
    );
    bm_h.add_uvsphere_mat(8, 6, 0.034, rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, -0.12))));
    mb.add_part(bm_h, m.gold, 0, true);

    let mut bm_b = RawMesh::new();
    bm_b.add_cube_mat(
        rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.12 + blen * 0.5)))
            .mul_mat4(Mat4::from_scale(v3(bw, 0.018, blen))),
    );
    bm_b.add_cone_mat(
        4,
        bw * 0.72,
        0.002,
        0.18,
        rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.12 + blen + 0.08)))
            .mul_mat4(Mat4::from_scale(v3(1.0, 0.30, 1.0))),
    );
    mb.add_part(bm_b, m.steel, 0, false);
    mb
}

fn build_axe() -> ModelBuilder {
    let mut mb = ModelBuilder::new();
    let m = add_common_mats(&mut mb, [1.0, 0.56, 0.14]);
    let rot = Mat4::from_euler_xyz((deg(-18.0), 0.0, 0.0));

    let mut bm_p = RawMesh::new();
    bm_p.add_cone_mat(
        8,
        0.024,
        0.028,
        0.92,
        rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.36))),
    );
    mb.add_part(bm_p, m.wood, 0, true);

    let mut bm_hd = RawMesh::new();
    let top = rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.76)));
    bm_hd.add_cube_mat(
        top.mul_mat4(Mat4::from_translation(v3(0.0, -0.09, 0.0)))
            .mul_mat4(Mat4::from_scale(v3(0.028, 0.26, 0.28))),
    );
    bm_hd.add_cube_mat(
        top.mul_mat4(Mat4::from_translation(v3(0.0, 0.06, 0.0)))
            .mul_mat4(Mat4::from_scale(v3(0.055, 0.10, 0.12))),
    );
    mb.add_part(bm_hd, m.steel, 0, false);
    mb
}

fn build_staff() -> ModelBuilder {
    let mut mb = ModelBuilder::new();
    let m = add_common_mats(&mut mb, [0.30, 0.80, 1.0]);
    let rot = Mat4::from_euler_xyz((deg(42.0), 0.0, 0.0));
    let slen = 1.72;

    let mut bm_s = RawMesh::new();
    bm_s.add_cone_mat(
        10,
        0.022,
        0.028,
        slen,
        rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.34))),
    );
    mb.add_part(bm_s, m.wood, 0, true);

    let top = rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.34 + slen * 0.5)));
    let mut bm_tr = RawMesh::new();
    let p_bot = v3(0.0, 0.0, 0.0);
    let p_l = v3(-0.14, 0.0, 0.24);
    let p_r = v3(0.14, 0.0, 0.24);
    for (a, b) in [(p_bot, p_l), (p_bot, p_r), (p_l, p_r)] {
        bm_tr.add_limb(top.transform_point(a), top.transform_point(b), 0.022, 0.022, 8);
    }
    mb.add_part(bm_tr, m.gold, 0, true);

    let mut bm_orb = RawMesh::new();
    bm_orb.add_uvsphere_mat(10, 8, 0.062, top.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.14))));
    mb.add_part(bm_orb, m.glow, 0, true);
    mb
}

fn build_torch(lit: bool, flame_col: [f32; 3]) -> ModelBuilder {
    let mut mb = ModelBuilder::new();
    let m = add_common_mats(&mut mb, flame_col);
    let rot = Mat4::from_euler_xyz((deg(46.0), 0.0, 0.0));

    let mut bm_h = RawMesh::new();
    bm_h.add_cone_mat(
        8,
        0.022,
        0.036,
        0.58,
        rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.22))),
    );
    mb.add_part(bm_h, m.wood, 0, true);

    let mut bm_c = RawMesh::new();
    bm_c.add_cone_mat(
        10,
        0.044,
        0.056,
        0.09,
        rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.48))),
    );
    mb.add_part(bm_c, m.iron, 0, true);

    let mut bm_t = RawMesh::new();
    bm_t.add_uvsphere_mat(8, 6, 0.048, rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.54))));
    mb.add_part(bm_t, m.char_mat, 0, true);

    if lit {
        let mut bm_fl = RawMesh::new();
        bm_fl.add_cone_mat(
            10,
            0.072,
            0.010,
            0.25,
            rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.66))),
        );
        bm_fl.add_uvsphere_mat(
            8,
            6,
            0.064,
            rot.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.57))),
        );
        mb.add_part(bm_fl, m.glow, 0, true);
    }
    mb
}

fn build_shield() -> ModelBuilder {
    let mut mb = ModelBuilder::new();
    let m = add_common_mats(&mut mb, [1.0, 0.56, 0.14]);
    let mat = Mat4::from_translation(v3(0.08, -0.02, 0.02)).mul_mat4(Mat4::from_euler_xyz((
        0.0,
        deg(82.0),
        0.0,
    )));

    let mut bm_body = RawMesh::new();
    bm_body.add_cube_mat(mat.mul_mat4(Mat4::from_scale(v3(0.44, 0.40, 0.036))));
    bm_body.add_cone_mat(
        4,
        0.26,
        0.02,
        0.28,
        mat.mul_mat4(Mat4::from_translation(v3(-0.32, 0.0, 0.0)))
            .mul_mat4(Mat4::from_euler_xyz((0.0, deg(90.0), 0.0)))
            .mul_mat4(Mat4::from_scale(v3(0.16, 1.0, 1.0))),
    );
    mb.add_part(bm_body, m.crest, 0, false);

    let mut bm_rim = RawMesh::new();
    bm_rim.add_uvsphere_mat(
        10,
        8,
        0.075,
        mat.mul_mat4(Mat4::from_translation(v3(0.02, 0.0, 0.024)))
            .mul_mat4(Mat4::from_scale(v3(1.0, 1.0, 0.5))),
    );
    mb.add_part(bm_rim, m.gold, 0, true);
    mb
}

fn build_orb() -> ModelBuilder {
    let mut mb = ModelBuilder::new();
    let m = add_common_mats(&mut mb, [0.35, 0.84, 1.0]);
    let mut bm = RawMesh::new();
    bm.add_uvsphere_mat(12, 8, 0.082, Mat4::from_translation(v3(0.0, -0.06, 0.08)));
    mb.add_part(bm, m.glow, 0, true);
    mb
}

type ItemEntry = (u8, &'static str, fn() -> ModelBuilder);

pub fn export_all_items(root: &Path) -> Result<(), String> {
    let t0 = Instant::now();
    let empty_tex = HashMap::new();
    let items: [ItemEntry; 11] = [
        (1, "Dagger", || build_blade(0.44, 0.046, 0.14, -18.0)),
        (2, "Sword", || build_blade(0.88, 0.068, 0.22, -18.0)),
        (3, "Two-Handed Sword", || build_blade(1.24, 0.088, 0.30, -18.0)),
        (4, "Battle Axe", build_axe),
        (5, "Arcane Staff", build_staff),
        (6, "Unlit Torch", || build_torch(false, [1.0, 0.56, 0.14])),
        (7, "Lit Warm Torch", || build_torch(true, [1.0, 0.58, 0.14])),
        (8, "Knight Shield", build_shield),
        (9, "Arcane Orb", build_orb),
        (10, "Emerald Torch", || build_torch(true, [0.24, 0.98, 0.40])),
        (11, "Sapphire Torch", || build_torch(true, [0.30, 0.68, 1.0])),
    ];

    let mut total_bytes = 0usize;
    for (idx, (eid, name, builder_fn)) in items.iter().enumerate() {
        let mb = builder_fn();
        let prims = mb.finalize(2.2);
        let out_path = root
            .join("assets")
            .join("models")
            .join("items")
            .join(eid.to_string())
            .join("model.glb");
        let n = write_glb(&out_path, name, &mb.materials, &prims, &[], &[], &empty_tex)?;
        total_bytes += n;
        println!(
            "[{:02}/{:02}] item={eid:2} ({name:<20}) -> {:5.1} KiB",
            idx + 1,
            items.len(),
            n as f64 / 1024.0
        );
    }
    println!(
        "[export_items] Exported {} modular 3D props ({:.1} KiB) in {:.2}s",
        items.len(),
        total_bytes as f64 / 1024.0,
        t0.elapsed().as_secs_f64()
    );
    Ok(())
}
