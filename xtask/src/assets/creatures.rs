//! Quadruped, Arachnid, Monster Biped, Floating Orb, and Dragon of Death 3D builders
//! (`beast_kit.py` & `monster_kit.py` pure-Rust port).

use std::f32::consts::{PI, TAU};

use super::glb::MaterialSpec;
use super::humanoid::BuiltCharacter;
use super::math::{deg, v3};
use super::mesh::{ModelBuilder, RawMesh};
use super::rig::RigBuilder;

#[derive(Clone, Debug)]
pub struct QuadrupedSpec {
    pub name: &'static str,
    pub is_bear: bool,
    pub scale: f32,
    pub fur: [f32; 3],
    pub ruff: [f32; 3],
    pub eye: [f32; 3],
}

pub fn build_quadruped(spec: &QuadrupedSpec) -> BuiltCharacter {
    let s = spec.scale;
    let is_bear = spec.is_bear;

    let mut mb = ModelBuilder::new();
    let m_fur = mb.add_material(MaterialSpec::new("Mat_Fur", spec.fur).with_pbr(0.0, 0.86));
    let m_ruff = mb.add_material(MaterialSpec::new("Mat_Ruff", spec.ruff).with_pbr(0.0, 0.82));
    let m_dark =
        mb.add_material(MaterialSpec::new("Mat_NoseClaw", [0.08, 0.07, 0.07]).with_pbr(0.0, 0.55));
    let m_eye = mb.add_material(
        MaterialSpec::new("Mat_Eye", spec.eye).with_dark(spec.eye).with_emission(spec.eye, 4.5),
    );

    let body_z = (if is_bear { 0.76 } else { 0.66 }) * s;
    let body_l = (if is_bear { 0.58 } else { 0.54 }) * s;
    let leg_x = (if is_bear { 0.24 } else { 0.17 }) * s;

    let mut rig = RigBuilder::new();
    let root_bi = rig.add_bone("root", v3(0.0, 0.0, body_z), v3(0.0, -0.20 * s, body_z), None);
    let chest_bi = rig.add_bone(
        "chest",
        v3(0.0, -0.18 * s, body_z),
        v3(0.0, -body_l, body_z + 0.06 * s),
        Some("root"),
    );
    let head_bi = rig.add_bone(
        "head",
        v3(0.0, -body_l, body_z + 0.08 * s),
        v3(0.0, -body_l - 0.36 * s, body_z + 0.18 * s),
        Some("chest"),
    );
    let tail_bi = rig.add_bone(
        "tail",
        v3(0.0, body_l * 0.85, body_z),
        v3(0.0, body_l * 1.45, body_z - 0.10 * s),
        Some("root"),
    );
    for (tag, sx) in [("R", -1.0f32), ("L", 1.0)] {
        rig.add_bone(
            &format!("leg_f.{tag}"),
            v3(sx * leg_x, -body_l * 0.62, body_z - 0.04 * s),
            v3(sx * leg_x, -body_l * 0.62, 0.04 * s),
            Some("chest"),
        );
        rig.add_bone(
            &format!("leg_b.{tag}"),
            v3(sx * leg_x, body_l * 0.62, body_z - 0.04 * s),
            v3(sx * leg_x, body_l * 0.62, 0.04 * s),
            Some("root"),
        );
    }

    let mut bm_b = RawMesh::new();
    bm_b.add_ellipsoid(
        v3(0.0, 0.12 * s, body_z),
        v3(
            (if is_bear { 0.27 } else { 0.19 }) * s,
            0.44 * s,
            (if is_bear { 0.26 } else { 0.20 }) * s,
        ),
        12,
        8,
        (0.0, 0.0, 0.0),
    );
    mb.add_part(bm_b, m_fur, root_bi, true);

    let mut bm_c = RawMesh::new();
    bm_c.add_ellipsoid(
        v3(0.0, -0.32 * s, body_z + 0.06 * s),
        v3(
            (if is_bear { 0.31 } else { 0.22 }) * s,
            0.34 * s,
            (if is_bear { 0.30 } else { 0.23 }) * s,
        ),
        12,
        8,
        (0.0, 0.0, 0.0),
    );
    mb.add_part(bm_c, m_ruff, chest_bi, true);

    let hc = v3(0.0, -body_l - 0.14 * s, body_z + 0.16 * s);
    let mut bm_h = RawMesh::new();
    bm_h.add_ellipsoid(
        hc,
        v3(
            (if is_bear { 0.20 } else { 0.15 }) * s,
            0.18 * s,
            (if is_bear { 0.18 } else { 0.14 }) * s,
        ),
        12,
        8,
        (0.0, 0.0, 0.0),
    );
    bm_h.add_cone(
        hc + v3(0.0, -0.20 * s, -0.04 * s),
        (if is_bear { 0.11 } else { 0.09 }) * s,
        0.045 * s,
        0.24 * s,
        10,
        (deg(92.0), 0.0, 0.0),
    );
    for sx in [-1.0f32, 1.0] {
        if is_bear {
            bm_h.add_ellipsoid(
                hc + v3(sx * 0.14 * s, 0.02 * s, 0.14 * s),
                v3(0.055 * s, 0.045 * s, 0.055 * s),
                8,
                6,
                (0.0, 0.0, 0.0),
            );
        } else {
            bm_h.add_cone(
                hc + v3(sx * 0.10 * s, 0.03 * s, 0.16 * s),
                0.048 * s,
                0.008 * s,
                0.16 * s,
                6,
                (deg(-10.0), sx * deg(14.0), 0.0),
            );
        }
    }
    mb.add_part(bm_h, m_fur, head_bi, true);

    let mut bm_n = RawMesh::new();
    bm_n.add_ellipsoid(
        hc + v3(0.0, -0.31 * s, -0.03 * s),
        v3(0.045 * s, 0.038 * s, 0.034 * s),
        8,
        6,
        (0.0, 0.0, 0.0),
    );
    mb.add_part(bm_n, m_dark, head_bi, true);

    let mut bm_e = RawMesh::new();
    for sx in [-1.0f32, 1.0] {
        bm_e.add_ellipsoid(
            hc + v3(sx * 0.075 * s, -0.14 * s, 0.04 * s),
            v3(0.022 * s, 0.018 * s, 0.018 * s),
            8,
            6,
            (0.0, 0.0, 0.0),
        );
    }
    mb.add_part(bm_e, m_eye, head_bi, true);

    let mut bm_t = RawMesh::new();
    if is_bear {
        bm_t.add_ellipsoid(
            v3(0.0, body_l * 0.95, body_z - 0.02 * s),
            v3(0.08 * s, 0.09 * s, 0.08 * s),
            8,
            6,
            (0.0, 0.0, 0.0),
        );
    } else {
        bm_t.add_limb(
            v3(0.0, body_l * 0.80, body_z),
            v3(0.0, body_l * 1.48, body_z - 0.14 * s),
            0.075 * s,
            0.045 * s,
            8,
        );
    }
    mb.add_part(bm_t, m_ruff, tail_bi, true);

    let r_leg = (if is_bear { 0.105 } else { 0.068 }) * s;
    for (tag, sx) in [("R", -1.0f32), ("L", 1.0)] {
        for (py, bname) in
            [(-body_l * 0.62, format!("leg_f.{tag}")), (body_l * 0.62, format!("leg_b.{tag}"))]
        {
            let mut bm_l = RawMesh::new();
            bm_l.add_limb(
                v3(sx * leg_x, py, body_z - 0.04 * s),
                v3(sx * leg_x, py, 0.07 * s),
                r_leg,
                r_leg * 0.72,
                8,
            );
            bm_l.add_ellipsoid(
                v3(sx * leg_x, py - 0.05 * s, 0.05 * s),
                v3(r_leg * 0.95, r_leg * 1.25, 0.055 * s),
                8,
                6,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_l, m_fur, rig.bone_idx(&bname), true);
        }
    }

    let clips = vec![
        rig.sample_clip("idle", 52, "root", |b, t| {
            let w = (t * TAU).sin();
            let w2 = (t * TAU).cos();
            b.set_loc("root", 0.0, 0.0, 0.0);
            b.set_rot("chest", deg(2.0 * w), 0.0, 0.0);
            b.set_rot("head", deg(-4.0 * w), 0.0, deg(12.0 * w2));
            b.set_rot("tail", deg(6.0 * w), 0.0, deg(18.0 * w2));
        }),
        rig.sample_clip("walk", 20, "root", |b, t| {
            let ph = t * TAU;
            let sw = ph.sin();
            b.set_loc("root", 0.0, 0.0, -0.03 * sw.abs() * s);
            b.set_rot("chest", deg(4.0 * ph.cos()), 0.0, deg(6.0 * sw));
            b.set_rot("head", deg(-5.0 * ph.cos()), 0.0, deg(-4.0 * sw));
            b.set_rot("tail", 0.0, 0.0, deg(14.0 * sw));
            b.set_rot("leg_f.R", deg(32.0 * sw), 0.0, 0.0);
            b.set_rot("leg_b.L", deg(30.0 * sw), 0.0, 0.0);
            b.set_rot("leg_f.L", deg(-32.0 * sw), 0.0, 0.0);
            b.set_rot("leg_b.R", deg(-30.0 * sw), 0.0, 0.0);
        }),
        rig.sample_clip("attack1", 20, "root", |b, t| {
            let lunge = (t * PI).sin();
            b.set_loc("root", 0.0, -0.18 * lunge * s, 0.04 * lunge * s);
            b.set_rot("chest", deg(-26.0 * lunge), 0.0, 0.0);
            b.set_rot("head", deg(18.0 * lunge), 0.0, 0.0);
            b.set_rot("leg_f.R", deg(-52.0 * lunge), 0.0, 0.0);
            b.set_rot("leg_f.L", deg(-42.0 * lunge), 0.0, 0.0);
        }),
        rig.sample_clip("cast", 20, "root", |b, t| {
            let lunge = (t * PI).sin();
            b.set_loc("root", 0.0, -0.18 * lunge * s, 0.04 * lunge * s);
            b.set_rot("chest", deg(-26.0 * lunge), 0.0, 0.0);
            b.set_rot("head", deg(18.0 * lunge), 0.0, 0.0);
            b.set_rot("leg_f.R", deg(-52.0 * lunge), 0.0, 0.0);
            b.set_rot("leg_f.L", deg(-42.0 * lunge), 0.0, 0.0);
        }),
        rig.sample_clip("death", 22, "root", |b, t| {
            b.set_loc("root", 0.0, 0.0, -body_z * 0.65 * t);
            b.set_rot("root", 0.0, deg(84.0 * t), deg(15.0 * t));
            b.set_rot("head", deg(20.0 * t), 0.0, 0.0);
        }),
    ];

    let primitives = mb.finalize(2.2);
    BuiltCharacter {
        mesh_name: "QuadMesh".to_string(),
        materials: mb.materials,
        primitives,
        bones: rig.to_export_bones(),
        clips,
    }
}

#[derive(Clone, Debug)]
pub struct ArachnidSpec {
    pub name: &'static str,
    pub kind: &'static str, // "spider" | "crab" | "mantis"
    pub scale: f32,
    pub shell: [f32; 3],
    pub accent: [f32; 3],
    pub eye: [f32; 3],
}

pub fn build_arachnid(spec: &ArachnidSpec) -> BuiltCharacter {
    let kind = spec.kind;
    let s = spec.scale;

    let mut mb = ModelBuilder::new();
    let m_shell = mb.add_material(MaterialSpec::new("Mat_Shell", spec.shell).with_pbr(0.22, 0.36));
    let m_acc = mb.add_material(MaterialSpec::new("Mat_Acc", spec.accent).with_pbr(0.15, 0.45));
    let m_eye = mb.add_material(
        MaterialSpec::new("Mat_Eye", spec.eye).with_dark(spec.eye).with_emission(spec.eye, 4.5),
    );

    let body_z = (if kind == "mantis" { 0.72 } else { 0.44 }) * s;
    let mut rig = RigBuilder::new();
    let root_bi = rig.add_bone("root", v3(0.0, 0.0, body_z), v3(0.0, -0.25 * s, body_z), None);
    let la_bi = rig.add_bone(
        "legs_a",
        v3(0.0, 0.0, body_z),
        v3(0.0, -0.1 * s, body_z - 0.1 * s),
        Some("root"),
    );
    let lb_bi = rig.add_bone(
        "legs_b",
        v3(0.0, 0.0, body_z),
        v3(0.0, 0.1 * s, body_z - 0.1 * s),
        Some("root"),
    );
    let cl_bi =
        rig.add_bone("claws", v3(0.0, -0.25 * s, body_z), v3(0.0, -0.60 * s, body_z), Some("root"));

    let mut bm_body = RawMesh::new();
    match kind {
        "mantis" => {
            bm_body.add_ellipsoid(
                v3(0.0, 0.25 * s, body_z),
                v3(0.18 * s, 0.42 * s, 0.18 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            bm_body.add_limb(
                v3(0.0, -0.05 * s, body_z + 0.04 * s),
                v3(0.0, -0.28 * s, body_z + 0.52 * s),
                0.10 * s,
                0.08 * s,
                10,
            );
            bm_body.add_ellipsoid(
                v3(0.0, -0.34 * s, body_z + 0.62 * s),
                v3(0.14 * s, 0.11 * s, 0.11 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
        }
        "crab" => {
            bm_body.add_ellipsoid(
                v3(0.0, 0.05 * s, body_z),
                v3(0.48 * s, 0.36 * s, 0.22 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
        }
        _ => {
            bm_body.add_ellipsoid(
                v3(0.0, -0.18 * s, body_z),
                v3(0.24 * s, 0.26 * s, 0.18 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            bm_body.add_ellipsoid(
                v3(0.0, 0.38 * s, body_z + 0.10 * s),
                v3(0.36 * s, 0.44 * s, 0.30 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
        }
    }
    mb.add_part(bm_body, m_shell, root_bi, true);

    let mut bm_mark = RawMesh::new();
    match kind {
        "spider" => bm_mark.add_ellipsoid(
            v3(0.0, 0.40 * s, body_z + 0.38 * s),
            v3(0.12 * s, 0.16 * s, 0.05 * s),
            8,
            6,
            (0.0, 0.0, 0.0),
        ),
        "crab" => bm_mark.add_ellipsoid(
            v3(0.0, 0.05 * s, body_z + 0.18 * s),
            v3(0.30 * s, 0.22 * s, 0.08 * s),
            10,
            6,
            (0.0, 0.0, 0.0),
        ),
        _ => bm_mark.add_box(
            v3(0.0, 0.28 * s, body_z + 0.14 * s),
            v3(0.26 * s, 0.56 * s, 0.04 * s),
            (0.0, 0.0, 0.0),
        ),
    }
    mb.add_part(bm_mark, m_acc, root_bi, true);

    let mut bm_e = RawMesh::new();
    let ez = if kind == "mantis" { body_z + 0.64 * s } else { body_z + 0.08 * s };
    let ey = if kind == "mantis" {
        -0.42 * s
    } else if kind == "spider" {
        -0.40 * s
    } else {
        -0.32 * s
    };
    for sx in [-1.0f32, 1.0] {
        bm_e.add_ellipsoid(
            v3(sx * 0.08 * s, ey, ez),
            v3(0.032 * s, 0.025 * s, 0.028 * s),
            8,
            6,
            (0.0, 0.0, 0.0),
        );
        if kind == "spider" {
            bm_e.add_ellipsoid(
                v3(sx * 0.14 * s, ey + 0.05 * s, ez - 0.02 * s),
                v3(0.022 * s, 0.020 * s, 0.020 * s),
                6,
                5,
                (0.0, 0.0, 0.0),
            );
        }
    }
    mb.add_part(bm_e, m_eye, root_bi, true);

    let mut bm_cl = RawMesh::new();
    for sx in [-1.0f32, 1.0] {
        match kind {
            "crab" => {
                let p0 = v3(sx * 0.34 * s, -0.24 * s, body_z);
                let p1 = v3(sx * 0.52 * s, -0.58 * s, body_z + 0.08 * s);
                bm_cl.add_limb(p0, p1, 0.075 * s, 0.095 * s, 8);
                bm_cl.add_ellipsoid(
                    p1 + v3(-sx * 0.06 * s, -0.14 * s, 0.02 * s),
                    v3(0.12 * s, 0.18 * s, 0.09 * s),
                    12,
                    8,
                    (0.0, 0.0, 0.0),
                );
            }
            "mantis" => {
                let p0 = v3(sx * 0.14 * s, -0.24 * s, body_z + 0.42 * s);
                let p1 = v3(sx * 0.26 * s, -0.58 * s, body_z + 0.14 * s);
                let p2 = v3(sx * 0.16 * s, -0.78 * s, body_z - 0.10 * s);
                bm_cl.add_limb(p0, p1, 0.045 * s, 0.038 * s, 8);
                bm_cl.add_limb(p1, p2, 0.045 * s, 0.014 * s, 6);
            }
            _ => {
                let p0 = v3(sx * 0.11 * s, -0.36 * s, body_z - 0.02 * s);
                let p1 = v3(sx * 0.16 * s, -0.56 * s, body_z - 0.14 * s);
                bm_cl.add_limb(p0, p1, 0.048 * s, 0.015 * s, 6);
            }
        }
    }
    mb.add_part(bm_cl, m_acc, cl_bi, true);

    let n_pairs = if kind == "mantis" { 3 } else { 4 };
    let mut bm_la = RawMesh::new();
    let mut bm_lb = RawMesh::new();
    for i in 0..n_pairs {
        let y_off = (-0.20 + i as f32 * (0.48 / (n_pairs - 1).max(1) as f32)) * s;
        let span_x = (if kind == "spider" { 0.72 } else { 0.62 }) * s;
        let knee_z = body_z + 0.24 * s;
        for sx in [-1.0f32, 1.0] {
            let target = if i % 2 == 0 { &mut bm_la } else { &mut bm_lb };
            let p0 = v3(sx * 0.18 * s, y_off, body_z);
            let p1 = v3(sx * span_x * 0.68, y_off * 1.35, knee_z);
            let p2 = v3(sx * span_x, y_off * 1.65, 0.02 * s);
            target.add_limb(p0, p1, 0.038 * s, 0.028 * s, 6);
            target.add_limb(p1, p2, 0.028 * s, 0.014 * s, 6);
        }
    }
    mb.add_part(bm_la, m_shell, la_bi, true);
    mb.add_part(bm_lb, m_shell, lb_bi, true);

    let clips = vec![
        rig.sample_clip("idle", 48, "root", |b, t| {
            let w = (t * TAU).sin();
            b.set_loc("root", 0.0, 0.0, 0.0);
            b.set_rot("claws", deg(8.0 * w), 0.0, 0.0);
        }),
        rig.sample_clip("walk", 18, "root", |b, t| {
            let sw = (t * TAU).sin();
            b.set_loc("root", 0.0, 0.0, -0.02 * sw.abs() * s);
            b.set_rot("legs_a", deg(12.0 * sw), 0.0, deg(10.0 * sw));
            b.set_rot("legs_b", deg(-12.0 * sw), 0.0, deg(-10.0 * sw));
            b.set_rot("claws", deg(6.0 * sw), 0.0, 0.0);
        }),
        rig.sample_clip("attack1", 20, "root", |b, t| {
            let l = (t * PI).sin();
            b.set_loc("root", 0.0, -0.15 * l * s, 0.0);
            b.set_rot("claws", deg(-42.0 * l), 0.0, 0.0);
        }),
        rig.sample_clip("cast", 20, "root", |b, t| {
            let l = (t * PI).sin();
            b.set_loc("root", 0.0, -0.15 * l * s, 0.0);
            b.set_rot("claws", deg(-42.0 * l), 0.0, 0.0);
        }),
        rig.sample_clip("death", 22, "root", |b, t| {
            b.set_loc("root", 0.0, 0.0, -body_z * 0.6 * t);
            b.set_rot("root", deg(180.0 * t), 0.0, 0.0);
        }),
    ];

    let primitives = mb.finalize(2.2);
    BuiltCharacter {
        mesh_name: "ArachMesh".to_string(),
        materials: mb.materials,
        primitives,
        bones: rig.to_export_bones(),
        clips,
    }
}

#[derive(Clone, Debug)]
pub struct MonsterBipedSpec {
    pub scale: f32,
    pub bulky: f32,
    pub wings: bool,
    pub horns: bool,
    pub spikes: bool,
    pub snout: bool,
    pub pointed_ears: bool,
    pub tail: bool,
    pub core_glow: bool,
    pub weapon: &'static str,
    pub body: [f32; 3],
    pub armor: [f32; 3],
    pub eye: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
}

impl MonsterBipedSpec {
    pub fn new() -> Self {
        Self {
            scale: 1.0,
            bulky: 1.15,
            wings: false,
            horns: false,
            spikes: false,
            snout: false,
            pointed_ears: false,
            tail: false,
            core_glow: false,
            weapon: "claws",
            body: [0.28, 0.34, 0.42],
            armor: [0.18, 0.20, 0.24],
            eye: [0.30, 0.90, 1.0],
            metallic: 0.0,
            roughness: 0.65,
        }
    }
}

pub fn build_monster_biped(spec: &MonsterBipedSpec) -> BuiltCharacter {
    let s = spec.scale;
    let bulky = spec.bulky;
    let wings = spec.wings;

    let mut mb = ModelBuilder::new();
    let m_body = mb.add_material(
        MaterialSpec::new("Mat_MBody", spec.body).with_pbr(spec.metallic, spec.roughness),
    );
    let m_armor = mb.add_material(
        MaterialSpec::new("Mat_MArmor", spec.armor)
            .with_pbr(if spec.metallic < 0.5 { 0.65 } else { spec.metallic }, 0.45),
    );
    let m_steel =
        mb.add_material(MaterialSpec::new("Mat_MSteel", [0.62, 0.66, 0.72]).with_pbr(0.88, 0.30));
    let m_wood =
        mb.add_material(MaterialSpec::new("Mat_MWood", [0.28, 0.16, 0.08]).with_pbr(0.0, 0.80));
    let m_eye = mb.add_material(
        MaterialSpec::new("Mat_MEye", spec.eye).with_dark(spec.eye).with_emission(spec.eye, 5.2),
    );

    let p = |x: f32, y: f32, z: f32| v3(x * s, y * s, z * s);
    let mut rig = RigBuilder::new();
    let pel_bi = rig.add_bone("pelvis", p(0.0, 0.0, 0.90), p(0.0, 0.0, 1.06), None);
    let spine_bi = rig.add_bone("spine", p(0.0, 0.0, 1.06), p(0.0, -0.04, 1.50), Some("pelvis"));
    let head_bi = rig.add_bone("head", p(0.0, -0.05, 1.52), p(0.0, -0.06, 1.84), Some("spine"));

    let sh_x = 0.25 * bulky;
    let arm_r_bi =
        rig.add_bone("arm.R", p(-sh_x, -0.02, 1.44), p(-sh_x - 0.18, -0.14, 0.88), Some("spine"));
    rig.add_bone("arm.L", p(sh_x, -0.02, 1.44), p(sh_x + 0.18, -0.14, 0.88), Some("spine"));
    if wings {
        rig.add_bone("wing.R", p(-0.14, 0.14, 1.42), p(-0.72, 0.36, 1.66), Some("spine"));
        rig.add_bone("wing.L", p(0.14, 0.14, 1.42), p(0.72, 0.36, 1.66), Some("spine"));
    }
    let hip_x = 0.13 * bulky;
    rig.add_bone("thigh.R", p(-hip_x, 0.0, 0.88), p(-hip_x - 0.02, -0.03, 0.46), Some("pelvis"));
    rig.add_bone(
        "shin.R",
        p(-hip_x - 0.02, -0.03, 0.46),
        p(-hip_x - 0.03, 0.0, 0.05),
        Some("thigh.R"),
    );
    rig.add_bone("thigh.L", p(hip_x, 0.0, 0.88), p(hip_x + 0.02, -0.03, 0.46), Some("pelvis"));
    rig.add_bone(
        "shin.L",
        p(hip_x + 0.02, -0.03, 0.46),
        p(hip_x + 0.03, 0.0, 0.05),
        Some("thigh.L"),
    );

    let mut bm_p = RawMesh::new();
    bm_p.add_ellipsoid(
        v3(0.0, 0.0, 0.92 * s),
        v3(0.19 * bulky * s, 0.14 * s, 0.13 * s),
        12,
        8,
        (0.0, 0.0, 0.0),
    );
    if spec.tail {
        bm_p.add_limb(
            v3(0.0, 0.12 * s, 0.88 * s),
            v3(0.0, 0.56 * s, 0.62 * s),
            0.05 * s,
            0.015 * s,
            7,
        );
    }
    mb.add_part(bm_p, m_body, pel_bi, true);

    let mut bm_belt = RawMesh::new();
    bm_belt.add_cone(
        v3(0.0, 0.0, 0.96 * s),
        0.21 * bulky * s,
        0.18 * bulky * s,
        0.10 * s,
        12,
        (0.0, 0.0, 0.0),
    );
    bm_belt.add_box(
        v3(0.0, -0.16 * s, 0.72 * s),
        v3(0.18 * s, 0.03 * s, 0.36 * s),
        (0.10, 0.0, 0.0),
    );
    mb.add_part(bm_belt, m_armor, pel_bi, true);

    let mut bm_t = RawMesh::new();
    bm_t.add_cone(
        v3(0.0, -0.02 * s, 1.28 * s),
        0.17 * bulky * s,
        0.25 * bulky * s,
        0.48 * s,
        12,
        (0.0, 0.0, 0.0),
    );
    bm_t.add_ellipsoid(
        v3(0.0, -0.03 * s, 1.42 * s),
        v3(0.26 * bulky * s, 0.17 * s, 0.15 * s),
        12,
        8,
        (0.0, 0.0, 0.0),
    );
    mb.add_part(bm_t, m_body, spine_bi, true);

    if spec.spikes || bulky >= 1.15 {
        let mut bm_sp = RawMesh::new();
        for sx in [-1.0f32, 1.0] {
            bm_sp.add_ellipsoid(
                v3(sx * sh_x * s, -0.01 * s, 1.48 * s),
                v3(0.14 * s, 0.15 * s, 0.11 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            if spec.spikes {
                bm_sp.add_cone(
                    v3(sx * (sh_x + 0.08) * s, 0.02 * s, 1.66 * s),
                    0.055 * s,
                    0.005 * s,
                    0.28 * s,
                    6,
                    (deg(-10.0), sx * deg(36.0), 0.0),
                );
            }
        }
        mb.add_part(bm_sp, m_armor, spine_bi, true);
    }

    if spec.core_glow {
        let mut bm_co = RawMesh::new();
        bm_co.add_ellipsoid(
            v3(0.0, -0.17 * s, 1.32 * s),
            v3(0.085 * s, 0.055 * s, 0.105 * s),
            10,
            7,
            (0.0, 0.0, 0.0),
        );
        mb.add_part(bm_co, m_eye, spine_bi, true);
    }

    let hc = v3(0.0, -0.06 * s, 1.69 * s);
    let mut bm_h = RawMesh::new();
    bm_h.add_ellipsoid(hc, v3(0.135 * s, 0.148 * s, 0.145 * s), 12, 8, (0.0, 0.0, 0.0));
    if spec.snout {
        bm_h.add_cone(
            hc + v3(0.0, -0.18 * s, -0.04 * s),
            0.085 * s,
            0.042 * s,
            0.22 * s,
            8,
            (deg(95.0), 0.0, 0.0),
        );
    }
    if spec.pointed_ears {
        for sx in [-1.0f32, 1.0] {
            bm_h.add_cone(
                hc + v3(sx * 0.18 * s, 0.02 * s, 0.05 * s),
                0.042 * s,
                0.005 * s,
                0.22 * s,
                6,
                (0.0, sx * deg(78.0), 0.0),
            );
        }
    }
    mb.add_part(bm_h, m_body, head_bi, true);

    if spec.horns {
        let mut bm_hn = RawMesh::new();
        for sx in [-1.0f32, 1.0] {
            bm_hn.add_cone(
                hc + v3(sx * 0.16 * s, 0.02 * s, 0.18 * s),
                0.045 * s,
                0.006 * s,
                0.30 * s,
                8,
                (deg(-24.0), sx * deg(40.0), 0.0),
            );
        }
        mb.add_part(bm_hn, m_armor, head_bi, true);
    }

    let mut bm_e = RawMesh::new();
    for sx in [-1.0f32, 1.0] {
        bm_e.add_ellipsoid(
            hc + v3(sx * 0.052 * s, -0.138 * s, 0.02 * s),
            v3(0.020 * s, 0.016 * s, 0.016 * s),
            8,
            6,
            (0.0, 0.0, 0.0),
        );
    }
    mb.add_part(bm_e, m_eye, head_bi, true);

    if wings {
        for (tag, sx) in [("R", -1.0f32), ("L", 1.0)] {
            let mut bm_w = RawMesh::new();
            let p0 = v3(sx * 0.14 * s, 0.14 * s, 1.42 * s);
            let p1 = v3(sx * 0.56 * s, 0.32 * s, 1.72 * s);
            let p2 = v3(sx * 0.82 * s, 0.38 * s, 1.24 * s);
            bm_w.add_limb(p0, p1, 0.036 * s, 0.026 * s, 6);
            bm_w.add_limb(p1, p2, 0.026 * s, 0.014 * s, 6);
            bm_w.add_box(
                (p0 + p1 + p2) / 3.0,
                v3(0.58 * s, 0.024 * s, 0.44 * s),
                (deg(12.0), sx * deg(-18.0), sx * deg(-22.0)),
            );
            mb.add_part(bm_w, m_armor, rig.bone_idx(&format!("wing.{tag}")), true);
        }
    }

    for (tag, sx) in [("R", -1.0f32), ("L", 1.0)] {
        let p0 = v3(sx * sh_x * s, -0.02 * s, 1.44 * s);
        let p1 = v3(sx * (sh_x + 0.14) * s, -0.08 * s, 1.12 * s);
        let p2 = v3(sx * (sh_x + 0.18) * s, -0.18 * s, 0.86 * s);
        let mut bm_a = RawMesh::new();
        bm_a.add_limb(p0, p1, 0.075 * bulky * s, 0.062 * bulky * s, 8);
        bm_a.add_limb(p1, p2, 0.065 * bulky * s, 0.055 * bulky * s, 8);
        bm_a.add_ellipsoid(p2, v3(0.075 * s, 0.082 * s, 0.075 * s), 8, 6, (0.0, 0.0, 0.0));
        mb.add_part(bm_a, m_body, rig.bone_idx(&format!("arm.{tag}")), true);
    }

    if spec.weapon != "claws" {
        let hr = v3(-(sh_x + 0.18) * s, -0.18 * s, 0.86 * s);
        let mut bm_w = RawMesh::new();
        match spec.weapon {
            "axe" => {
                bm_w.add_cone(
                    hr + v3(0.0, -0.14 * s, 0.26 * s),
                    0.032 * s,
                    0.036 * s,
                    1.15 * s,
                    8,
                    (deg(45.0), 0.0, 0.0),
                );
                bm_w.add_box(
                    hr + v3(0.0, -0.46 * s, 0.56 * s),
                    v3(0.036 * s, 0.34 * s, 0.36 * s),
                    (deg(45.0), 0.0, 0.0),
                );
                mb.add_part(bm_w, m_steel, arm_r_bi, false);
            }
            "club" => {
                bm_w.add_cone(
                    hr + v3(0.0, -0.26 * s, 0.32 * s),
                    0.032 * s,
                    0.11 * s,
                    1.05 * s,
                    8,
                    (deg(52.0), 0.0, 0.0),
                );
                mb.add_part(bm_w, m_wood, arm_r_bi, true);
            }
            "hammer" => {
                bm_w.add_cone(
                    hr + v3(0.0, -0.18 * s, 0.24 * s),
                    0.032 * s,
                    0.034 * s,
                    1.05 * s,
                    8,
                    (deg(48.0), 0.0, 0.0),
                );
                bm_w.add_box(
                    hr + v3(0.0, -0.44 * s, 0.50 * s),
                    v3(0.24 * s, 0.34 * s, 0.24 * s),
                    (deg(48.0), 0.0, 0.0),
                );
                mb.add_part(bm_w, m_armor, arm_r_bi, false);
            }
            _ => {
                bm_w.add_box(
                    hr + v3(0.0, -0.34 * s, 0.38 * s),
                    v3(0.08 * s, 0.025 * s, 1.10 * s),
                    (deg(52.0), 0.0, 0.0),
                );
                mb.add_part(bm_w, m_steel, arm_r_bi, false);
            }
        }
    }

    for (tag, sx) in [("R", -1.0f32), ("L", 1.0)] {
        let hip = v3(sx * hip_x * s, 0.0, 0.88 * s);
        let knee = v3(sx * (hip_x + 0.02) * s, -0.03 * s, 0.46 * s);
        let foot = v3(sx * (hip_x + 0.03) * s, 0.0, 0.05 * s);
        let mut bm_th = RawMesh::new();
        bm_th.add_limb(hip, knee, 0.095 * bulky * s, 0.075 * bulky * s, 8);
        mb.add_part(bm_th, m_body, rig.bone_idx(&format!("thigh.{tag}")), true);
        let mut bm_sh = RawMesh::new();
        bm_sh.add_limb(knee, foot, 0.075 * bulky * s, 0.062 * bulky * s, 8);
        bm_sh.add_ellipsoid(
            foot + v3(0.0, -0.06 * s, 0.02 * s),
            v3(0.08 * s, 0.13 * s, 0.055 * s),
            8,
            6,
            (0.0, 0.0, 0.0),
        );
        mb.add_part(bm_sh, m_armor, rig.bone_idx(&format!("shin.{tag}")), true);
    }

    let clips = vec![
        rig.sample_clip("idle", 56, "pelvis", |b, t| {
            let w = (t * TAU).sin();
            let w2 = (t * TAU).cos();
            b.set_loc("pelvis", 0.0, 0.0, 0.0);
            b.set_rot("spine", deg(6.0 + 3.5 * w), 0.0, deg(3.0 * w2));
            b.set_rot("head", deg(-4.0 - 2.0 * w), 0.0, deg(8.0 * w2));
            b.set_rot("arm.R", deg(-12.0 + 5.0 * w), deg(8.0), 0.0);
            b.set_rot("arm.L", deg(-12.0 - 5.0 * w), deg(-8.0), 0.0);
            if wings {
                b.set_rot("wing.R", 0.0, deg(10.0 * w), deg(12.0 * w));
                b.set_rot("wing.L", 0.0, deg(-10.0 * w), deg(-12.0 * w));
            }
        }),
        rig.sample_clip("walk", 24, "pelvis", |b, t| {
            let ph = t * TAU;
            let sw = ph.sin();
            b.set_loc("pelvis", 0.0, 0.0, -0.045 * sw.abs() * s);
            b.set_rot("spine", deg(10.0), deg(-4.0 * sw), deg(-10.0 * sw));
            b.set_rot("thigh.R", deg(-30.0 * sw), 0.0, 0.0);
            b.set_rot("shin.R", deg((42.0 * (ph - 0.6).sin()).max(0.0) + 6.0), 0.0, 0.0);
            b.set_rot("thigh.L", deg(30.0 * sw), 0.0, 0.0);
            b.set_rot("shin.L", deg((42.0 * (ph + PI - 0.6).sin()).max(0.0) + 6.0), 0.0, 0.0);
            b.set_rot("arm.R", deg(-10.0 + 26.0 * sw), deg(10.0), 0.0);
            b.set_rot("arm.L", deg(-10.0 - 26.0 * sw), deg(-10.0), 0.0);
            if wings {
                b.set_rot("wing.R", 0.0, deg(16.0 * sw), deg(18.0 * sw));
                b.set_rot("wing.L", 0.0, deg(-16.0 * sw), deg(-18.0 * sw));
            }
        }),
        rig.sample_clip("attack1", 24, "pelvis", |b, t| {
            let (ax, sp) = if t < 0.35 {
                let e = (t / 0.35).powi(2);
                (-110.0 * e, -14.0 * e)
            } else if t < 0.65 {
                let e = (t - 0.35) / 0.30;
                (-110.0 + 130.0 * e, -14.0 + 36.0 * e)
            } else {
                let e = (t - 0.65) / 0.35;
                (20.0 * (1.0 - e) - 12.0 * e, 22.0 * (1.0 - e) + 6.0 * e)
            };
            b.set_loc("pelvis", 0.0, -0.05 * (t * PI).sin() * s, -0.04 * (t * PI).sin() * s);
            b.set_rot("spine", deg(sp), 0.0, deg(30.0 * (t * TAU).sin()));
            b.set_rot("arm.R", deg(ax), deg(12.0), 0.0);
            b.set_rot("arm.L", deg(ax * 0.6), deg(-12.0), 0.0);
        }),
        rig.sample_clip("cast", 24, "pelvis", |b, t| {
            let (ax, sp) = if t < 0.35 {
                let e = (t / 0.35).powi(2);
                (-110.0 * e, -14.0 * e)
            } else if t < 0.65 {
                let e = (t - 0.35) / 0.30;
                (-110.0 + 130.0 * e, -14.0 + 36.0 * e)
            } else {
                let e = (t - 0.65) / 0.35;
                (20.0 * (1.0 - e) - 12.0 * e, 22.0 * (1.0 - e) + 6.0 * e)
            };
            b.set_loc("pelvis", 0.0, -0.05 * (t * PI).sin() * s, -0.04 * (t * PI).sin() * s);
            b.set_rot("spine", deg(sp), 0.0, deg(30.0 * (t * TAU).sin()));
            b.set_rot("arm.R", deg(ax), deg(12.0), 0.0);
            b.set_rot("arm.L", deg(ax * 0.6), deg(-12.0), 0.0);
        }),
        rig.sample_clip("death", 24, "pelvis", |b, t| {
            b.set_loc("pelvis", 0.0, 0.35 * t * s, -0.82 * t * s);
            b.set_rot("pelvis", deg(-86.0 * t), deg(12.0 * t), deg(16.0 * t));
            b.set_rot("arm.R", deg(-35.0 * t), deg(38.0 * t), 0.0);
            b.set_rot("arm.L", deg(-35.0 * t), deg(-38.0 * t), 0.0);
        }),
    ];

    let primitives = mb.finalize(2.2);
    BuiltCharacter {
        mesh_name: "MonsterMesh".to_string(),
        materials: mb.materials,
        primitives,
        bones: rig.to_export_bones(),
        clips,
    }
}

#[derive(Clone, Debug)]
pub struct OrbSpec {
    pub shell: [f32; 3],
    pub core: [f32; 3],
}

pub fn build_floating_orb(spec: &OrbSpec) -> BuiltCharacter {
    let mut mb = ModelBuilder::new();
    let m_shell =
        mb.add_material(MaterialSpec::new("Mat_OrbShell", spec.shell).with_pbr(0.65, 0.22));
    let m_core = mb.add_material(
        MaterialSpec::new("Mat_OrbCore", spec.core)
            .with_dark(spec.core)
            .with_emission(spec.core, 5.5),
    );

    let mut rig = RigBuilder::new();
    let root_bi = rig.add_bone("root", v3(0.0, 0.0, 1.05), v3(0.0, 0.0, 1.45), None);
    let ring_bi = rig.add_bone("ring", v3(0.0, 0.0, 1.05), v3(0.0, 0.0, 1.35), Some("root"));

    let mut bm_s = RawMesh::new();
    bm_s.add_ellipsoid(v3(0.0, 0.0, 1.10), v3(0.28, 0.28, 0.30), 14, 10, (0.0, 0.0, 0.0));
    mb.add_part(bm_s, m_shell, root_bi, true);

    let mut bm_c = RawMesh::new();
    bm_c.add_ellipsoid(v3(0.0, -0.25, 1.10), v3(0.14, 0.08, 0.14), 10, 8, (0.0, 0.0, 0.0));
    mb.add_part(bm_c, m_core, root_bi, true);

    let mut bm_r = RawMesh::new();
    for i in 0..4 {
        let ang = i as f32 * (PI * 0.5);
        bm_r.add_cone(
            v3(ang.cos() * 0.44, ang.sin() * 0.44, 1.10),
            0.065,
            0.005,
            0.26,
            4,
            (0.0, 0.0, 0.0),
        );
    }
    mb.add_part(bm_r, m_core, ring_bi, false);

    let clips = vec![
        rig.sample_clip("idle", 48, "root", |b, t| {
            b.set_loc("root", 0.0, 0.0, 0.07 * (t * TAU).sin());
            b.set_rot("ring", deg(15.0 * (t * TAU).sin()), 0.0, t * TAU);
        }),
        rig.sample_clip("walk", 24, "root", |b, t| {
            b.set_loc("root", 0.0, 0.0, 0.07 * (t * TAU).sin());
            b.set_rot("ring", deg(15.0 * (t * TAU).sin()), 0.0, t * TAU);
        }),
        rig.sample_clip("attack1", 20, "root", |b, t| {
            let l = (t * PI).sin();
            b.set_loc("root", 0.0, -0.22 * l, 0.05 * l);
            b.set_rot("ring", 0.0, 0.0, t * TAU * 2.0);
        }),
        rig.sample_clip("cast", 20, "root", |b, t| {
            let l = (t * PI).sin();
            b.set_loc("root", 0.0, -0.22 * l, 0.05 * l);
            b.set_rot("ring", 0.0, 0.0, t * TAU * 2.0);
        }),
        rig.sample_clip("death", 22, "root", |b, t| {
            b.set_loc("root", 0.0, 0.0, -0.88 * t);
            b.set_rot("ring", deg(90.0 * t), 0.0, t * TAU);
        }),
    ];

    let primitives = mb.finalize(2.2);
    BuiltCharacter {
        mesh_name: "OrbMesh".to_string(),
        materials: mb.materials,
        primitives,
        bones: rig.to_export_bones(),
        clips,
    }
}

pub fn build_dragon() -> BuiltCharacter {
    let mut mb = ModelBuilder::new();
    let m_scale = mb.add_material(
        MaterialSpec::new("Mat_DragScale", [0.16, 0.14, 0.20])
            .with_dark([0.05, 0.04, 0.07])
            .with_pbr(0.35, 0.42),
    );
    let m_wing = mb.add_material(
        MaterialSpec::new("Mat_DragWing", [0.30, 0.08, 0.14])
            .with_dark([0.10, 0.03, 0.05])
            .with_pbr(0.0, 0.72),
    );
    let m_bone =
        mb.add_material(MaterialSpec::new("Mat_DragBone", [0.72, 0.66, 0.54]).with_pbr(0.0, 0.55));
    let m_eye = mb.add_material(
        MaterialSpec::new("Mat_DragEye", [1.0, 0.22, 0.45])
            .with_dark([1.0, 0.22, 0.45])
            .with_emission([1.0, 0.22, 0.45], 6.0),
    );

    let mut rig = RigBuilder::new();
    let root_bi = rig.add_bone("root", v3(0.0, 0.0, 1.05), v3(0.0, -0.40, 1.15), None);
    let neck_bi = rig.add_bone("neck", v3(0.0, -0.45, 1.25), v3(0.0, -0.82, 1.95), Some("root"));
    let head_bi = rig.add_bone("head", v3(0.0, -0.82, 1.95), v3(0.0, -1.25, 1.95), Some("neck"));
    let tail_bi = rig.add_bone("tail", v3(0.0, 0.55, 1.02), v3(0.0, 1.55, 0.72), Some("root"));
    rig.add_bone("wing.R", v3(-0.28, -0.10, 1.38), v3(-1.45, 0.35, 2.05), Some("root"));
    rig.add_bone("wing.L", v3(0.28, -0.10, 1.38), v3(1.45, 0.35, 2.05), Some("root"));
    for (tag, sx) in [("R", -1.0f32), ("L", 1.0)] {
        rig.add_bone(
            &format!("leg_f.{tag}"),
            v3(sx * 0.34, -0.35, 0.92),
            v3(sx * 0.36, -0.38, 0.04),
            Some("root"),
        );
        rig.add_bone(
            &format!("leg_b.{tag}"),
            v3(sx * 0.36, 0.42, 0.92),
            v3(sx * 0.38, 0.42, 0.04),
            Some("root"),
        );
    }

    let mut bm_b = RawMesh::new();
    bm_b.add_ellipsoid(v3(0.0, 0.0, 1.10), v3(0.38, 0.68, 0.36), 14, 10, (0.0, 0.0, 0.0));
    mb.add_part(bm_b, m_scale, root_bi, true);

    let mut bm_sp = RawMesh::new();
    for i in 0..5 {
        bm_sp.add_cone(
            v3(0.0, -0.35 + i as f32 * 0.20, 1.48),
            0.05,
            0.006,
            0.22,
            5,
            (0.0, 0.0, 0.0),
        );
    }
    mb.add_part(bm_sp, m_bone, root_bi, true);

    let mut bm_n = RawMesh::new();
    bm_n.add_limb(v3(0.0, -0.45, 1.25), v3(0.0, -0.82, 1.95), 0.20, 0.14, 10);
    mb.add_part(bm_n, m_scale, neck_bi, true);

    let hc = v3(0.0, -0.92, 1.98);
    let mut bm_h = RawMesh::new();
    bm_h.add_ellipsoid(hc, v3(0.20, 0.26, 0.18), 12, 8, (0.0, 0.0, 0.0));
    bm_h.add_cone(hc + v3(0.0, -0.34, -0.04), 0.14, 0.06, 0.42, 8, (deg(92.0), 0.0, 0.0));
    mb.add_part(bm_h, m_scale, head_bi, true);

    let mut bm_hn = RawMesh::new();
    for sx in [-1.0f32, 1.0] {
        bm_hn.add_cone(
            hc + v3(sx * 0.20, 0.16, 0.20),
            0.055,
            0.008,
            0.44,
            6,
            (deg(-42.0), sx * deg(28.0), 0.0),
        );
    }
    mb.add_part(bm_hn, m_bone, head_bi, true);

    let mut bm_e = RawMesh::new();
    for sx in [-1.0f32, 1.0] {
        bm_e.add_ellipsoid(
            hc + v3(sx * 0.11, -0.20, 0.05),
            v3(0.032, 0.024, 0.024),
            8,
            6,
            (0.0, 0.0, 0.0),
        );
    }
    mb.add_part(bm_e, m_eye, head_bi, true);

    let mut bm_tl = RawMesh::new();
    bm_tl.add_limb(v3(0.0, 0.55, 1.02), v3(0.0, 1.55, 0.65), 0.16, 0.04, 8);
    mb.add_part(bm_tl, m_scale, tail_bi, true);

    for (tag, sx) in [("R", -1.0f32), ("L", 1.0)] {
        let w_bi = rig.bone_idx(&format!("wing.{tag}"));
        let (p0, p1, p2) =
            (v3(sx * 0.28, -0.10, 1.38), v3(sx * 0.96, 0.18, 2.08), v3(sx * 1.48, 0.42, 1.35));
        let mut bm_wf = RawMesh::new();
        bm_wf.add_limb(p0, p1, 0.055, 0.040, 7);
        bm_wf.add_limb(p1, p2, 0.040, 0.020, 6);
        mb.add_part(bm_wf, m_scale, w_bi, true);
        let mut bm_wm = RawMesh::new();
        bm_wm.add_box(
            (p0 + p1 + p2) / 3.0,
            v3(1.15, 0.03, 0.78),
            (deg(14.0), sx * deg(-16.0), sx * deg(-18.0)),
        );
        mb.add_part(bm_wm, m_wing, w_bi, true);
    }

    for (tag, sx) in [("R", -1.0f32), ("L", 1.0)] {
        for (py, bname) in [(-0.35f32, format!("leg_f.{tag}")), (0.42, format!("leg_b.{tag}"))] {
            let mut bm_l = RawMesh::new();
            bm_l.add_limb(v3(sx * 0.35, py, 0.92), v3(sx * 0.37, py, 0.06), 0.13, 0.09, 8);
            bm_l.add_ellipsoid(
                v3(sx * 0.37, py - 0.08, 0.06),
                v3(0.12, 0.17, 0.065),
                8,
                6,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_l, m_scale, rig.bone_idx(&bname), true);
        }
    }

    let clips = vec![
        rig.sample_clip("idle", 56, "root", |b, t| {
            let w = (t * TAU).sin();
            b.set_loc("root", 0.0, 0.0, 0.0);
            b.set_rot("neck", deg(5.0 * w), 0.0, deg(6.0 * (t * TAU).cos()));
            b.set_rot("wing.R", 0.0, deg(12.0 * w), deg(10.0 * w));
            b.set_rot("wing.L", 0.0, deg(-12.0 * w), deg(-10.0 * w));
            b.set_rot("tail", 0.0, 0.0, deg(14.0 * (t * TAU).cos()));
        }),
        rig.sample_clip("walk", 24, "root", |b, t| {
            let sw = (t * TAU).sin();
            b.set_loc("root", 0.0, 0.0, -0.04 * sw.abs());
            b.set_rot("leg_f.R", deg(26.0 * sw), 0.0, 0.0);
            b.set_rot("leg_b.L", deg(24.0 * sw), 0.0, 0.0);
            b.set_rot("leg_f.L", deg(-26.0 * sw), 0.0, 0.0);
            b.set_rot("leg_b.R", deg(-24.0 * sw), 0.0, 0.0);
            b.set_rot("wing.R", 0.0, deg(18.0 * sw), 0.0);
            b.set_rot("wing.L", 0.0, deg(-18.0 * sw), 0.0);
        }),
        rig.sample_clip("attack1", 24, "root", |b, t| {
            let l = (t * PI).sin();
            b.set_rot("neck", deg(28.0 * l), 0.0, 0.0);
            b.set_rot("head", deg(-15.0 * l), 0.0, 0.0);
            b.set_rot("wing.R", 0.0, deg(28.0 * l), deg(-20.0 * l));
            b.set_rot("wing.L", 0.0, deg(-28.0 * l), deg(20.0 * l));
        }),
        rig.sample_clip("cast", 24, "root", |b, t| {
            let l = (t * PI).sin();
            b.set_rot("neck", deg(28.0 * l), 0.0, 0.0);
            b.set_rot("head", deg(-15.0 * l), 0.0, 0.0);
            b.set_rot("wing.R", 0.0, deg(28.0 * l), deg(-20.0 * l));
            b.set_rot("wing.L", 0.0, deg(-28.0 * l), deg(20.0 * l));
        }),
        rig.sample_clip("death", 24, "root", |b, t| {
            b.set_loc("root", 0.0, 0.0, -0.85 * t);
            b.set_rot("root", 0.0, deg(82.0 * t), 0.0);
        }),
    ];

    let primitives = mb.finalize(2.2);
    BuiltCharacter {
        mesh_name: "DragonMesh".to_string(),
        materials: mb.materials,
        primitives,
        bones: rig.to_export_bones(),
        clips,
    }
}
