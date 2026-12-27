//! Bespoke Dark-Fantasy Humanoid 3D Character Studio (`humanoid_kit.py` port).
//!
//! Generates rigged, animated, PBR-shaded dark-fantasy RPG humanoids honoring
//! Astonia 3's silhouettes, postures, clothing cuts, hairstyles/beards, storytelling
//! accessories, grounded animations, and live `c1`/`c2`/`c3` dye channels.

use std::f32::consts::{PI, TAU};

use super::glb::{ExportAnimClip, ExportBone, ExportPrimitive, MaterialSpec};
use super::math::{Mat4, Vec3, deg, v3};
use super::mesh::{ModelBuilder, RawMesh};
use super::rig::{PoseState, RigBuilder};

pub struct BuiltCharacter {
    pub mesh_name: String,
    pub materials: Vec<MaterialSpec>,
    pub primitives: Vec<ExportPrimitive>,
    pub bones: Vec<ExportBone>,
    pub clips: Vec<ExportAnimClip>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Build {
    Normal,
    Feminine,
    Lean,
    Stout,
    Huge,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Style {
    Martial,
    Civilian,
    Caster,
    Zombie,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Beard {
    None,
    Dark,
    LongWhite,
    TrimmedWhite,
}

#[derive(Clone, Debug)]
pub struct HumanoidSpec {
    pub scale: f32,
    pub female: bool,
    pub build: Build,
    pub hunched: f32,
    pub outfit: &'static str,
    pub headgear: &'static str,
    pub cape: bool,
    pub weapon_r: &'static str,
    pub weapon_l: &'static str,
    pub shield: &'static str,
    pub style: Style,
    pub glow_eyes: bool,
    pub beard: Beard,
    pub high_collar: bool,
    pub side_tufts: bool,
    pub accessories: &'static [&'static str],
    pub skin: [f32; 3],
    pub primary: [f32; 3],
    pub secondary: [f32; 3],
    pub tertiary: [f32; 3],
    pub metal: [f32; 3],
    pub accent: [f32; 3],
    pub hair: [f32; 3],
    pub cloak: [f32; 3],
    pub glow: [f32; 3],
    pub dye_primary: u8,
    pub dye_secondary: u8,
    pub dye_tertiary: u8,
    pub dye_hair: u8,
    pub dye_cloak: u8,
}

impl HumanoidSpec {
    pub fn new() -> Self {
        Self {
            scale: 1.0,
            female: false,
            build: Build::Normal,
            hunched: 0.0,
            outfit: "tunic",
            headgear: "hair",
            cape: false,
            weapon_r: "none",
            weapon_l: "none",
            shield: "none",
            style: Style::Martial,
            glow_eyes: false,
            beard: Beard::None,
            high_collar: false,
            side_tufts: false,
            accessories: &[],
            skin: [0.76, 0.58, 0.46],
            primary: [0.28, 0.34, 0.44],
            secondary: [0.18, 0.14, 0.12],
            tertiary: [0.34, 0.34, 0.38],
            metal: [0.58, 0.62, 0.68],
            accent: [0.76, 0.58, 0.22],
            hair: [0.22, 0.14, 0.09],
            cloak: [0.38, 0.10, 0.10],
            glow: [0.25, 0.72, 1.0],
            dye_primary: 0,
            dye_secondary: 0,
            dye_tertiary: 0,
            dye_hair: 0,
            dye_cloak: 0,
        }
    }
}

struct Mats {
    skin: usize,
    primary: usize,
    secondary: usize,
    tertiary: usize,
    metal: usize,
    steel: usize,
    accent: usize,
    hair: usize,
    cloak: usize,
    white: usize,
    stocking: usize,
    leather: usize,
    wood: usize,
    glow: usize,
    eye_dark: usize,
}

fn build_humanoid_rig(scale: f32, slim: f32, hunched: f32) -> RigBuilder {
    let mut rig = RigBuilder::new();
    let s = scale;
    let w = slim;
    let hf = -0.10 * hunched;
    let p = |x: f32, y: f32, z: f32| v3(x * s, y * s, z * s);

    rig.add_bone("pelvis", p(0.0, 0.0, 0.94), p(0.0, 0.0, 1.08), None);
    rig.add_bone("spine", p(0.0, 0.0, 1.08), p(0.0, hf, 1.48), Some("pelvis"));
    rig.add_bone("head", p(0.0, hf - 0.01, 1.50), p(0.0, hf - 0.01, 1.84), Some("spine"));

    let sh_x = 0.22 * w;
    rig.add_bone(
        "upper_arm.R",
        p(-sh_x, hf, 1.44),
        p(-sh_x - 0.12, hf - 0.02, 1.15),
        Some("spine"),
    );
    rig.add_bone(
        "forearm.R",
        p(-sh_x - 0.12, hf - 0.02, 1.15),
        p(-sh_x - 0.17, hf - 0.15, 0.92),
        Some("upper_arm.R"),
    );
    rig.add_bone(
        "weapon.R",
        p(-sh_x - 0.17, hf - 0.15, 0.92),
        p(-sh_x - 0.20, hf - 0.34, 1.00),
        Some("forearm.R"),
    );

    rig.add_bone("upper_arm.L", p(sh_x, hf, 1.44), p(sh_x + 0.12, hf - 0.02, 1.15), Some("spine"));
    rig.add_bone(
        "forearm.L",
        p(sh_x + 0.12, hf - 0.02, 1.15),
        p(sh_x + 0.15, hf - 0.17, 0.95),
        Some("upper_arm.L"),
    );
    rig.add_bone(
        "weapon.L",
        p(sh_x + 0.15, hf - 0.17, 0.95),
        p(sh_x + 0.18, hf - 0.34, 1.02),
        Some("forearm.L"),
    );

    let hip_x = 0.115 * w.min(1.12);
    rig.add_bone("thigh.R", p(-hip_x, 0.0, 0.92), p(-hip_x - 0.02, -0.03, 0.49), Some("pelvis"));
    rig.add_bone(
        "shin.R",
        p(-hip_x - 0.02, -0.03, 0.49),
        p(-hip_x - 0.03, 0.01, 0.07),
        Some("thigh.R"),
    );
    rig.add_bone(
        "foot.R",
        p(-hip_x - 0.03, 0.01, 0.07),
        p(-hip_x - 0.04, -0.15, 0.02),
        Some("shin.R"),
    );

    rig.add_bone("thigh.L", p(hip_x, 0.0, 0.92), p(hip_x + 0.02, -0.03, 0.49), Some("pelvis"));
    rig.add_bone(
        "shin.L",
        p(hip_x + 0.02, -0.03, 0.49),
        p(hip_x + 0.03, 0.01, 0.07),
        Some("thigh.L"),
    );
    rig.add_bone(
        "foot.L",
        p(hip_x + 0.03, 0.01, 0.07),
        p(hip_x + 0.04, -0.15, 0.02),
        Some("shin.L"),
    );
    rig
}

#[allow(clippy::too_many_arguments)]
fn add_weapon(
    mb: &mut ModelBuilder,
    rig: &RigBuilder,
    kind: &str,
    bone_name: &str,
    hand_pos: Vec3,
    mats: &Mats,
    s: f32,
    side: f32,
) {
    if kind == "none" {
        return;
    }
    let bi = rig.bone_idx(bone_name);
    let rot = Mat4::from_euler_xyz((deg(54.0), deg(side * 16.0), deg(-side * 12.0)));
    let base = Mat4::from_translation(hand_pos).mul_mat4(rot);

    match kind {
        "sword" | "greatsword" | "runeblade" | "scimitar" | "rapier" | "dagger" | "hip_dagger" => {
            let (blen, bw) = match kind {
                "greatsword" => (1.18 * s, 0.085 * s),
                "dagger" | "hip_dagger" => (0.42 * s, 0.044 * s),
                "rapier" => (0.96 * s, 0.030 * s),
                _ => (0.86 * s, 0.068 * s),
            };
            let w_base = if kind == "hip_dagger" {
                Mat4::from_translation(hand_pos).mul_mat4(Mat4::from_euler_xyz((
                    deg(152.0),
                    deg(side * 8.0),
                    0.0,
                )))
            } else {
                base
            };
            let blade_mat = if kind == "runeblade" { mats.glow } else { mats.steel };
            let mut bm_b = RawMesh::new();
            bm_b.add_cube_mat(
                w_base
                    .mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.12 * s + blen * 0.5)))
                    .mul_mat4(Mat4::from_scale(v3(bw, 0.018 * s, blen))),
            );
            bm_b.add_cone_mat(
                4,
                bw * 0.72,
                0.002,
                0.18 * s,
                w_base
                    .mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.12 * s + blen + 0.08 * s)))
                    .mul_mat4(Mat4::from_scale(v3(1.0, 0.30, 1.0))),
            );
            mb.add_part(bm_b, blade_mat, bi, false);

            let gw = match kind {
                "greatsword" => 0.30 * s,
                "dagger" | "hip_dagger" => 0.13 * s,
                _ => 0.22 * s,
            };
            let mut bm_h = RawMesh::new();
            bm_h.add_cube_mat(
                w_base
                    .mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.10 * s)))
                    .mul_mat4(Mat4::from_scale(v3(gw, 0.034 * s, 0.034 * s))),
            );
            bm_h.add_uvsphere_mat(
                8,
                6,
                0.034 * s,
                w_base.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, -0.12 * s))),
            );
            mb.add_part(bm_h, mats.accent, bi, true);

            let mut bm_g = RawMesh::new();
            bm_g.add_cone_mat(8, 0.020 * s, 0.022 * s, 0.20 * s, w_base);
            mb.add_part(bm_g, mats.leather, bi, true);
        }
        "staff" | "tri_staff" | "scepter" | "cane" => {
            let slen = match kind {
                "staff" | "tri_staff" => 1.72 * s,
                "cane" => 1.18 * s,
                _ => 1.05 * s,
            };
            let tilt = if kind == "cane" { 14.0 } else { 18.0 };
            let st_base = Mat4::from_translation(hand_pos).mul_mat4(Mat4::from_euler_xyz((
                deg(tilt),
                deg(side * 8.0),
                0.0,
            )));
            let z_shift = if kind == "cane" { -slen * 0.22 } else { slen * 0.20 };
            let mut bm_s = RawMesh::new();
            bm_s.add_cone_mat(
                10,
                0.022 * s,
                0.028 * s,
                slen,
                st_base.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, z_shift))),
            );
            mb.add_part(bm_s, mats.wood, bi, true);

            if kind == "cane" {
                let mut bm_kn = RawMesh::new();
                bm_kn.add_uvsphere_mat(
                    10,
                    7,
                    0.042 * s,
                    st_base.mul_mat4(Mat4::from_translation(v3(
                        0.0,
                        0.0,
                        z_shift + slen * 0.5 + 0.02 * s,
                    ))),
                );
                mb.add_part(bm_kn, mats.accent, bi, true);
            } else if kind == "tri_staff" {
                let top =
                    st_base.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, z_shift + slen * 0.5)));
                let mut bm_tr = RawMesh::new();
                let p_bot = v3(0.0, 0.0, 0.0);
                let p_l = v3(-0.14 * s, 0.0, 0.24 * s);
                let p_r = v3(0.14 * s, 0.0, 0.24 * s);
                for (a, b) in [(p_bot, p_l), (p_bot, p_r), (p_l, p_r)] {
                    bm_tr.add_limb(
                        top.transform_point(a),
                        top.transform_point(b),
                        0.022 * s,
                        0.022 * s,
                        8,
                    );
                }
                mb.add_part(bm_tr, mats.accent, bi, true);
                let mut bm_orb = RawMesh::new();
                bm_orb.add_uvsphere_mat(
                    10,
                    8,
                    0.058 * s,
                    top.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.14 * s))),
                );
                mb.add_part(bm_orb, mats.glow, bi, true);
            } else {
                let top = st_base.mul_mat4(Mat4::from_translation(v3(
                    0.0,
                    0.0,
                    z_shift + slen * 0.5 + 0.06 * s,
                )));
                let mut bm_cr = RawMesh::new();
                bm_cr.add_cone_mat(
                    8,
                    0.070 * s,
                    0.042 * s,
                    0.09 * s,
                    top.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, -0.05 * s))),
                );
                mb.add_part(bm_cr, mats.accent, bi, true);
                let mut bm_orb = RawMesh::new();
                bm_orb.add_uvsphere_mat(
                    12,
                    8,
                    0.080 * s,
                    top.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.05 * s))),
                );
                mb.add_part(bm_orb, mats.glow, bi, true);
            }
        }
        "torch" => {
            let t_base = Mat4::from_translation(hand_pos).mul_mat4(Mat4::from_euler_xyz((
                deg(22.0),
                deg(side * 10.0),
                0.0,
            )));
            let mut bm_t = RawMesh::new();
            bm_t.add_cone_mat(
                8,
                0.022 * s,
                0.036 * s,
                0.58 * s,
                t_base.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.22 * s))),
            );
            mb.add_part(bm_t, mats.wood, bi, true);
            let mut bm_fl = RawMesh::new();
            bm_fl.add_cone_mat(
                10,
                0.068 * s,
                0.012 * s,
                0.22 * s,
                t_base.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.58 * s))),
            );
            mb.add_part(bm_fl, mats.glow, bi, true);
        }
        "halberd" | "spear" => {
            let slen = 1.95 * s;
            let st_base = Mat4::from_translation(hand_pos).mul_mat4(Mat4::from_euler_xyz((
                deg(14.0),
                deg(side * 8.0),
                0.0,
            )));
            let mut bm_p = RawMesh::new();
            bm_p.add_cone_mat(
                8,
                0.022 * s,
                0.024 * s,
                slen,
                st_base.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, slen * 0.22))),
            );
            mb.add_part(bm_p, mats.wood, bi, true);
            let mut bm_hd = RawMesh::new();
            let tip = st_base.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, slen * 0.74)));
            bm_hd.add_cone_mat(
                4,
                0.062 * s,
                0.002,
                0.34 * s,
                tip.mul_mat4(Mat4::from_scale(v3(1.0, 0.35, 1.0))),
            );
            if kind == "halberd" {
                bm_hd.add_cube_mat(
                    tip.mul_mat4(Mat4::from_translation(v3(-0.09 * s, 0.0, -0.08 * s)))
                        .mul_mat4(Mat4::from_scale(v3(0.18 * s, 0.020 * s, 0.26 * s))),
                );
            }
            mb.add_part(bm_hd, mats.steel, bi, false);
        }
        "axe" | "hammer" => {
            let slen = 0.92 * s;
            let mut bm_p = RawMesh::new();
            bm_p.add_cone_mat(
                8,
                0.026 * s,
                0.030 * s,
                slen,
                base.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, slen * 0.42))),
            );
            mb.add_part(bm_p, mats.wood, bi, true);
            let mut bm_hd = RawMesh::new();
            let top = base.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, slen * 0.82)));
            if kind == "axe" {
                bm_hd.add_cube_mat(
                    top.mul_mat4(Mat4::from_translation(v3(0.0, -0.08 * s, 0.0)))
                        .mul_mat4(Mat4::from_scale(v3(0.028 * s, 0.24 * s, 0.26 * s))),
                );
            } else {
                bm_hd.add_cube_mat(top.mul_mat4(Mat4::from_scale(v3(
                    0.16 * s,
                    0.26 * s,
                    0.16 * s,
                ))));
            }
            mb.add_part(bm_hd, mats.steel, bi, false);
        }
        _ => {}
    }
}

fn add_shield(
    mb: &mut ModelBuilder,
    rig: &RigBuilder,
    kind: &str,
    forearm_pos: Vec3,
    mats: &Mats,
    s: f32,
) {
    if kind == "none" {
        return;
    }
    let bi = rig.bone_idx("forearm.L");
    let c = forearm_pos + v3(0.08 * s, -0.02 * s, 0.09 * s);
    let m = Mat4::from_translation(c).mul_mat4(Mat4::from_euler_xyz((0.0, deg(82.0), deg(-20.0))));

    if kind == "orb" {
        let mut bm = RawMesh::new();
        bm.add_uvsphere_mat(
            10,
            8,
            0.072 * s,
            Mat4::from_translation(forearm_pos + v3(0.0, -0.05 * s, 0.02 * s)),
        );
        mb.add_part(bm, mats.glow, bi, true);
        return;
    }

    if kind == "kite" {
        let mut bm_body = RawMesh::new();
        bm_body.add_cube_mat(m.mul_mat4(Mat4::from_scale(v3(0.46 * s, 0.42 * s, 0.036 * s))));
        bm_body.add_cone_mat(
            4,
            0.28 * s,
            0.02 * s,
            0.30 * s,
            m.mul_mat4(Mat4::from_translation(v3(-0.34 * s, 0.0, 0.0)))
                .mul_mat4(Mat4::from_euler_xyz((0.0, deg(90.0), 0.0)))
                .mul_mat4(Mat4::from_scale(v3(0.16, 1.0, 1.0))),
        );
        mb.add_part(bm_body, mats.primary, bi, false);
        let mut bm_rim = RawMesh::new();
        bm_rim.add_uvsphere_mat(
            10,
            8,
            0.08 * s,
            m.mul_mat4(Mat4::from_translation(v3(0.02 * s, 0.0, 0.025 * s)))
                .mul_mat4(Mat4::from_scale(v3(1.0, 1.0, 0.5))),
        );
        mb.add_part(bm_rim, mats.accent, bi, true);
    } else {
        let mut bm_w = RawMesh::new();
        bm_w.add_cone_mat(16, 0.28 * s, 0.28 * s, 0.032 * s, m);
        mb.add_part(bm_w, mats.wood, bi, true);
        let mut bm_r = RawMesh::new();
        bm_r.add_cone_mat(
            16,
            0.308 * s,
            0.308 * s,
            0.026 * s,
            m.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, -0.004 * s))),
        );
        bm_r.add_uvsphere_mat(
            10,
            8,
            0.085 * s,
            m.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.022 * s)))
                .mul_mat4(Mat4::from_scale(v3(1.0, 1.0, 0.55))),
        );
        mb.add_part(bm_r, mats.metal, bi, true);
    }
}

#[allow(clippy::too_many_arguments)]
fn add_accessories(
    mb: &mut ModelBuilder,
    rig: &RigBuilder,
    accessories: &[&str],
    hc: Vec3,
    h_fwd: f32,
    slim: f32,
    s: f32,
    mats: &Mats,
) {
    let head_bi = rig.bone_idx("head");
    let pel_bi = rig.bone_idx("pelvis");
    let spine_bi = rig.bone_idx("spine");

    for &acc in accessories {
        match acc {
            "quill_left_ear" => {
                let q_base = hc + v3(0.118 * s, -0.005 * s, 0.035 * s);
                let q_rot = (deg(-38.0), deg(22.0), deg(10.0));
                let mut bm_q = RawMesh::new();
                bm_q.add_cone(
                    q_base + v3(0.015 * s, 0.045 * s, 0.085 * s),
                    0.010 * s,
                    0.026 * s,
                    0.16 * s,
                    6,
                    q_rot,
                );
                bm_q.add_cone(
                    q_base + v3(0.028 * s, 0.088 * s, 0.165 * s),
                    0.024 * s,
                    0.003 * s,
                    0.08 * s,
                    6,
                    q_rot,
                );
                mb.add_part(bm_q, mats.white, head_bi, true);
                let mut bm_nib = RawMesh::new();
                bm_nib.add_cone(
                    q_base + v3(0.002 * s, -0.012 * s, -0.005 * s),
                    0.007 * s,
                    0.003 * s,
                    0.055 * s,
                    6,
                    q_rot,
                );
                mb.add_part(bm_nib, mats.eye_dark, head_bi, true);
            }
            "coin_pouch" => {
                let mut bm_p = RawMesh::new();
                bm_p.add_ellipsoid(
                    v3(-0.185 * slim * s, -0.04 * s, 0.91 * s),
                    v3(0.062 * s, 0.054 * s, 0.072 * s),
                    10,
                    7,
                    (0.0, 0.0, 0.0),
                );
                mb.add_part(bm_p, mats.leather, pel_bi, true);
                let mut bm_cl = RawMesh::new();
                bm_cl.add_cone(
                    v3(-0.185 * slim * s, -0.04 * s, 0.975 * s),
                    0.036 * s,
                    0.026 * s,
                    0.03 * s,
                    8,
                    (0.0, 0.0, 0.0),
                );
                mb.add_part(bm_cl, mats.accent, pel_bi, true);
            }
            "smith_hammer_belt" => {
                let mut bm_h = RawMesh::new();
                bm_h.add_cone(
                    v3(0.185 * slim * s, -0.05 * s, 0.87 * s),
                    0.015 * s,
                    0.017 * s,
                    0.30 * s,
                    8,
                    (deg(10.0), deg(-14.0), 0.0),
                );
                mb.add_part(bm_h, mats.wood, pel_bi, true);
                let mut bm_hd = RawMesh::new();
                bm_hd.add_box(
                    v3(0.195 * slim * s, -0.05 * s, 1.00 * s),
                    v3(0.065 * s, 0.13 * s, 0.065 * s),
                    (deg(10.0), deg(-14.0), 0.0),
                );
                mb.add_part(bm_hd, mats.steel, pel_bi, false);
            }
            "potion_belt" => {
                let mut bm_v = RawMesh::new();
                bm_v.add_ellipsoid(
                    v3(0.18 * slim * s, -0.06 * s, 0.92 * s),
                    v3(0.042 * s, 0.042 * s, 0.055 * s),
                    10,
                    7,
                    (0.0, 0.0, 0.0),
                );
                mb.add_part(bm_v, mats.glow, pel_bi, true);
                let mut bm_c = RawMesh::new();
                bm_c.add_cone(
                    v3(0.18 * slim * s, -0.06 * s, 0.985 * s),
                    0.018 * s,
                    0.022 * s,
                    0.035 * s,
                    8,
                    (0.0, 0.0, 0.0),
                );
                mb.add_part(bm_c, mats.wood, pel_bi, true);
            }
            "ledger_book" => {
                let mut bm_bk = RawMesh::new();
                bm_bk.add_box(
                    v3(0.195 * slim * s, -0.03 * s, 0.90 * s),
                    v3(0.045 * s, 0.14 * s, 0.18 * s),
                    (deg(6.0), deg(-12.0), 0.0),
                );
                mb.add_part(bm_bk, mats.leather, pel_bi, false);
                let mut bm_pg = RawMesh::new();
                bm_pg.add_box(
                    v3(0.195 * slim * s, -0.03 * s, 0.90 * s),
                    v3(0.034 * s, 0.148 * s, 0.166 * s),
                    (deg(6.0), deg(-12.0), 0.0),
                );
                mb.add_part(bm_pg, mats.white, pel_bi, false);
            }
            "shoulder_sash" => {
                let mut bm_sa = RawMesh::new();
                bm_sa.add_box(
                    v3(0.0, h_fwd - 0.125 * s, 1.24 * s),
                    v3(0.075 * s, 0.024 * s, 0.44 * s),
                    (0.0, deg(36.0), 0.0),
                );
                mb.add_part(bm_sa, mats.accent, spine_bi, true);
            }
            _ => {}
        }
    }
}

fn pose_grounded_idle(b: &mut PoseState, t: f32, style: Style) {
    let w = (t * TAU).sin();
    let w2 = (t * TAU).cos();
    let w_half = (t * TAU + 0.6).sin();
    let sway_x = 0.011 * w2;

    b.set_loc("pelvis", sway_x, 0.0, 0.007 * w);
    match style {
        Style::Civilian => {
            b.set_rot("pelvis", deg(1.5), deg(-1.4 * w2), deg(-5.5 + 1.8 * w2));
            b.set_rot("spine", deg(3.0 + 2.6 * w), deg(1.8 * w2), deg(5.5 - 2.2 * w2));
            b.set_rot("head", deg(-2.0 - 1.6 * w), deg(-w2), deg(3.5 + 7.5 * w_half));
            b.set_rot("upper_arm.R", deg(6.0 + 2.5 * w), deg(11.0), deg(-7.0));
            b.set_rot("forearm.R", deg(-19.0 - 2.5 * w), 0.0, 0.0);
            b.set_rot("upper_arm.L", deg(5.0 - 2.2 * w), deg(-11.0), deg(7.0));
            b.set_rot("forearm.L", deg(-17.0 + 2.5 * w), 0.0, 0.0);
        }
        Style::Caster => {
            // Poised arcane stance: chest open, staff angled ready, off-hand subtly channeling
            b.set_rot("pelvis", deg(2.2), deg(-1.3 * w2), deg(-10.0));
            b.set_rot("spine", deg(3.2 + 3.2 * w), deg(1.6 * w2), deg(10.0 + 2.6 * w2));
            b.set_rot("head", deg(-2.2 - 2.0 * w), deg(-1.2 * w2), deg(2.5 + 6.0 * w_half));
            b.set_rot("upper_arm.R", deg(-22.0 + 3.2 * w), deg(14.0), deg(-10.0));
            b.set_rot("forearm.R", deg(-36.0 - 3.6 * w), deg(-7.0), 0.0);
            b.set_rot("weapon.R", deg(-12.0 + 2.8 * w2), 0.0, 0.0);
            b.set_rot("upper_arm.L", deg(-28.0 - 3.8 * w), deg(-15.0), deg(11.0));
            b.set_rot("forearm.L", deg(-46.0 + 4.8 * w), deg(10.0), 0.0);
        }
        Style::Zombie => {
            b.set_rot("pelvis", deg(4.0), deg(4.0 * w2), deg(4.0 * w));
            b.set_rot("spine", deg(22.0 + 4.5 * w), deg(6.0 * w2), deg(7.0 * w));
            b.set_rot("head", deg(-10.0), deg(16.0 + 3.0 * w), deg(11.0 * w2));
            b.set_rot("upper_arm.R", deg(-64.0 + 8.0 * w), deg(8.0), deg(-5.0));
            b.set_rot("forearm.R", deg(-24.0 + 7.0 * w2), 0.0, 0.0);
            b.set_rot("upper_arm.L", deg(-56.0 - 8.0 * w), deg(-8.0), deg(5.0));
            b.set_rot("forearm.L", deg(-28.0 - 7.0 * w2), 0.0, 0.0);
        }
        Style::Martial => {
            // Heroic combat-ready silhouette: angled shoulders, weapon hand poised, shield guard up
            b.set_rot("pelvis", deg(2.8), deg(-1.6 * w2), deg(-14.0));
            b.set_rot("spine", deg(5.2 + 3.4 * w), deg(1.8 * w2), deg(14.0 + 2.4 * w2));
            b.set_rot("head", deg(-3.2 - 2.2 * w), deg(-1.2 * w2), deg(2.0 + 6.5 * w_half));
            b.set_rot("upper_arm.R", deg(-20.0 + 4.0 * w), deg(20.0 + 1.6 * w2), deg(-15.0));
            b.set_rot("forearm.R", deg(-38.0 - 4.2 * w), deg(-11.0), 0.0);
            b.set_rot("weapon.R", deg(-18.0 + 3.2 * w2), deg(-6.0), 0.0);
            b.set_rot("upper_arm.L", deg(-28.0 - 3.0 * w), deg(-14.0), deg(16.0));
            b.set_rot("forearm.L", deg(-42.0 + 3.4 * w), deg(13.0), deg(14.0));
        }
    }

    b.set_rot("thigh.R", deg(-9.0), deg(-5.5), 0.0);
    b.set_rot("shin.R", deg(13.0), 0.0, 0.0);
    b.set_rot("foot.R", deg(-4.0), 0.0, 0.0);
    b.set_rot("thigh.L", deg(8.0), deg(5.5), 0.0);
    b.set_rot("shin.L", deg(10.0), 0.0, 0.0);
    b.set_rot("foot.L", deg(-18.0), 0.0, 0.0);
}

fn pose_grounded_walk(b: &mut PoseState, t: f32, style: Style) {
    let ph = t * TAU;
    let s = ph.sin();
    let c = ph.cos();
    let bob = -0.052 * (1.0 - c.abs());
    let sway_x = 0.028 * s;

    b.set_loc("pelvis", sway_x, 0.0, bob);
    b.set_rot("pelvis", deg(5.0 + 2.0 * s.abs()), deg(4.2 * s), deg(11.0 * s));
    let base_lean = if style == Style::Zombie { 18.0 } else { 10.0 };
    b.set_rot("spine", deg(base_lean + 2.8 * c.abs()), deg(-4.0 * s), deg(-15.0 * s));
    b.set_rot("head", deg(-7.0 - 1.5 * c.abs()), deg(1.5 * s), deg(6.0 * s));

    let stride = if style == Style::Zombie { 28.0 } else { 36.0 };
    let r_hip = -stride * s;
    let r_knee = (56.0 * (ph - 0.72).sin()).max(0.0) + 6.0;
    let r_ankle = -0.35 * r_hip - 0.28 * r_knee + 10.0 * (ph + 0.5).sin();
    b.set_rot("thigh.R", deg(r_hip), deg(-2.0), 0.0);
    b.set_rot("shin.R", deg(r_knee), 0.0, 0.0);
    b.set_rot("foot.R", deg(r_ankle), 0.0, 0.0);

    let l_hip = stride * s;
    let l_knee = (56.0 * (ph + PI - 0.72).sin()).max(0.0) + 6.0;
    let l_ankle = -0.35 * l_hip - 0.28 * l_knee + 10.0 * (ph + PI + 0.5).sin();
    b.set_rot("thigh.L", deg(l_hip), deg(2.0), 0.0);
    b.set_rot("shin.L", deg(l_knee), 0.0, 0.0);
    b.set_rot("foot.L", deg(l_ankle), 0.0, 0.0);

    if style == Style::Zombie {
        b.set_rot("upper_arm.R", deg(-66.0 + 14.0 * s), deg(8.0), 0.0);
        b.set_rot("forearm.R", deg(-20.0 + 6.0 * c), 0.0, 0.0);
        b.set_rot("upper_arm.L", deg(-60.0 - 14.0 * s), deg(-8.0), 0.0);
        b.set_rot("forearm.L", deg(-24.0 - 6.0 * c), 0.0, 0.0);
    } else {
        b.set_rot("upper_arm.R", deg(-10.0 + 28.0 * s), deg(14.0), deg(-10.0));
        b.set_rot("forearm.R", deg(-28.0 + 14.0 * (ph - 0.45).sin()), deg(-6.0), 0.0);
        b.set_rot("weapon.R", deg(-12.0 + 7.0 * s), 0.0, 0.0);
        b.set_rot("upper_arm.L", deg(-18.0 - 26.0 * s), deg(-10.0), deg(10.0));
        b.set_rot("forearm.L", deg(-32.0 - 12.0 * (ph - 0.45).sin()), deg(10.0), deg(10.0));
    }
}

fn pose_attack(b: &mut PoseState, t: f32) {
    // Crisp 3-beat melee strike: weighty coil (0..0.28) -> explosive snap slash (0.28..0.48) -> follow-through recovery
    let (twist, lean, arm_x, arm_y, fore_x, wpn_x, sh_x, step_l, lunge_y) = if t < 0.28 {
        let u = t / 0.28;
        let e = u * u * (3.0 - 2.0 * u);
        (
            -58.0 * e,
            -16.0 * e,
            -20.0 - 134.0 * e,
            16.0 - 38.0 * e,
            -36.0 - 30.0 * e,
            -16.0 - 34.0 * e,
            -26.0 + 24.0 * e,
            -16.0 * e,
            0.05 * e,
        )
    } else if t < 0.48 {
        let u = (t - 0.28) / 0.20;
        let e = 1.0 - (1.0 - u).powi(4);
        (
            -58.0 + 124.0 * e,
            -16.0 + 42.0 * e,
            -154.0 + 180.0 * e,
            -22.0 + 68.0 * e,
            -66.0 + 54.0 * e,
            -50.0 + 102.0 * e,
            -2.0 - 52.0 * e,
            -16.0 + 44.0 * e,
            0.05 - 0.17 * e,
        )
    } else {
        let u = (t - 0.48) / 0.52;
        let e = u * u * (3.0 - 2.0 * u);
        (
            66.0 * (1.0 - e),
            26.0 * (1.0 - e) + 5.2 * e,
            26.0 * (1.0 - e) - 20.0 * e,
            46.0 * (1.0 - e) + 20.0 * e,
            -12.0 * (1.0 - e) - 38.0 * e,
            52.0 * (1.0 - e) - 18.0 * e,
            -54.0 * (1.0 - e) - 28.0 * e,
            28.0 * (1.0 - e),
            -0.12 * (1.0 - e),
        )
    };

    b.set_loc("pelvis", 0.0, lunge_y, -0.062 * (t * PI).sin());
    b.set_rot("pelvis", deg(3.2 + lean * 0.26), 0.0, deg(twist * 0.40));
    b.set_rot("spine", deg(lean), 0.0, deg(twist * 0.64));
    b.set_rot("head", deg(-lean * 0.42), 0.0, deg(-twist * 0.50));
    b.set_rot("upper_arm.R", deg(arm_x), deg(arm_y), deg(-14.0));
    b.set_rot("forearm.R", deg(fore_x), 0.0, 0.0);
    b.set_rot("weapon.R", deg(wpn_x), 0.0, 0.0);
    b.set_rot("upper_arm.L", deg(sh_x), deg(-15.0), deg(16.0));
    b.set_rot("forearm.L", deg(-44.0), deg(14.0), deg(16.0));

    b.set_rot("thigh.L", deg(-step_l), deg(5.5), 0.0);
    b.set_rot("shin.L", deg((step_l * 1.48).max(8.0)), 0.0, 0.0);
    b.set_rot("foot.L", deg(-(step_l * 0.45).min(12.0)), 0.0, 0.0);
    b.set_rot("thigh.R", deg(step_l * 0.68), deg(-5.5), 0.0);
    b.set_rot("shin.R", deg(15.0), 0.0, 0.0);
}

fn pose_cast(b: &mut PoseState, t: f32) {
    // Dramatic arcane gather (raise & spread) -> crisp forward release thrust -> poised settle
    let (lean, arm_x, sh_x, spread, fore, wpn_x) = if t < 0.44 {
        let u = t / 0.44;
        let e = u * u * (3.0 - 2.0 * u);
        (
            -20.0 * e,
            -22.0 - 112.0 * e,
            -28.0 - 100.0 * e,
            36.0 * e,
            -28.0 - 20.0 * e,
            -12.0 - 24.0 * e,
        )
    } else if t < 0.68 {
        let u = (t - 0.44) / 0.24;
        let e = 1.0 - (1.0 - u).powi(4);
        (
            -20.0 + 44.0 * e,
            -134.0 + 68.0 * e,
            -128.0 + 60.0 * e,
            36.0 * (1.0 - e),
            -48.0 + 40.0 * e,
            -36.0 + 66.0 * e,
        )
    } else {
        let u = (t - 0.68) / 0.32;
        let e = u * u * (3.0 - 2.0 * u);
        (
            24.0 * (1.0 - e) + 3.2 * e,
            -66.0 * (1.0 - e) - 22.0 * e,
            -68.0 * (1.0 - e) - 28.0 * e,
            0.0,
            -8.0 * (1.0 - e) - 36.0 * e,
            30.0 * (1.0 - e) - 12.0 * e,
        )
    };

    b.set_loc("pelvis", 0.0, -0.06 * (t * PI).sin(), -0.028 * (t * PI).sin());
    b.set_rot("spine", deg(lean), 0.0, 0.0);
    b.set_rot("head", deg(lean * 0.55), 0.0, 0.0);
    b.set_rot("upper_arm.R", deg(arm_x), deg(14.0 + spread), deg(-12.0));
    b.set_rot("forearm.R", deg(fore), 0.0, 0.0);
    b.set_rot("weapon.R", deg(wpn_x), 0.0, 0.0);
    b.set_rot("upper_arm.L", deg(sh_x), deg(-15.0 - spread), deg(12.0));
    b.set_rot("forearm.L", deg(fore), deg(10.0), deg(10.0));
    b.set_rot("thigh.R", deg(-11.0), deg(-5.5), 0.0);
    b.set_rot("shin.R", deg(15.0), 0.0, 0.0);
    b.set_rot("thigh.L", deg(9.0), deg(5.5), 0.0);
    b.set_rot("shin.L", deg(11.0), 0.0, 0.0);
}

fn pose_death(b: &mut PoseState, t: f32) {
    let (drop_z, pelvis_x, spine_x, knee, arm_r, arm_l) = if t < 0.32 {
        let u = t / 0.32;
        let e = u * u * (3.0 - 2.0 * u);
        (-0.24 * e, -24.0 * e, -20.0 * e, 12.0 + 62.0 * e, -18.0 - 52.0 * e, -22.0 - 46.0 * e)
    } else {
        let u = ((t - 0.32) / 0.56).min(1.0);
        let e = 1.0 - (1.0 - u).powi(3);
        (
            -0.24 - 0.60 * e,
            -24.0 - 66.0 * e,
            -20.0 + 18.0 * e,
            74.0 * (1.0 - 0.76 * e),
            -70.0 + 52.0 * e,
            -68.0 + 56.0 * e,
        )
    };

    b.set_loc("pelvis", 0.0, 0.38 * t, drop_z);
    b.set_rot("pelvis", deg(pelvis_x), deg(14.0 * t), deg(20.0 * t));
    b.set_rot("spine", deg(spine_x), deg(-10.0 * t), 0.0);
    b.set_rot("head", deg(-16.0 * t), deg(22.0 * t), deg(-14.0 * t));
    b.set_rot("upper_arm.R", deg(arm_r), deg(38.0 * t), deg(-24.0 * t));
    b.set_rot("forearm.R", deg(-16.0), 0.0, 0.0);
    b.set_rot("upper_arm.L", deg(arm_l), deg(-42.0 * t), deg(24.0 * t));
    b.set_rot("forearm.L", deg(-18.0), deg(10.0), deg(12.0));
    b.set_rot("thigh.R", deg(-14.0 * t), deg(-10.0 * t), 0.0);
    b.set_rot("shin.R", deg(knee), 0.0, 0.0);
    b.set_rot("thigh.L", deg(-8.0 * t), deg(14.0 * t), 0.0);
    b.set_rot("shin.L", deg(knee * 0.85), 0.0, 0.0);
}

pub fn build_humanoid(spec: &HumanoidSpec) -> BuiltCharacter {
    let s = spec.scale;
    let body_build =
        if spec.female && spec.build == Build::Normal { Build::Feminine } else { spec.build };
    let slim = match body_build {
        Build::Feminine => 0.86,
        Build::Lean => 0.90,
        Build::Normal => 1.0,
        Build::Stout => 1.15,
        Build::Huge => 1.28,
    };
    let belly = match body_build {
        Build::Stout => 1.24,
        Build::Huge => 1.16,
        _ => 1.0,
    };

    let outfit = spec.outfit;
    let alpha = if outfit == "ghost" { 0.72 } else { 1.0 };
    let is_plate_pri = outfit == "plate";

    let mut mb = ModelBuilder::new();
    let mats = Mats {
        skin: mb.add_material(
            MaterialSpec::new("Mat_Skin", spec.skin).with_pbr(0.0, 0.68).with_alpha(alpha),
        ),
        primary: mb.add_material(
            MaterialSpec::new("Mat_Primary", spec.primary)
                .with_pbr(
                    if is_plate_pri { 0.72 } else { 0.0 },
                    if is_plate_pri { 0.36 } else { 0.80 },
                )
                .with_alpha(alpha)
                .with_dye(spec.dye_primary)
                .with_tex(if is_plate_pri { "steel_light.png" } else { "cloth_weave_light.png" }),
        ),
        secondary: mb.add_material(
            MaterialSpec::new("Mat_Secondary", spec.secondary)
                .with_pbr(0.0, 0.82)
                .with_alpha(alpha)
                .with_dye(spec.dye_secondary)
                .with_tex("cloth_weave_light.png"),
        ),
        tertiary: mb.add_material(
            MaterialSpec::new("Mat_Tertiary", spec.tertiary)
                .with_pbr(0.0, 0.80)
                .with_alpha(alpha)
                .with_dye(spec.dye_tertiary)
                .with_tex("cloth_weave_light.png"),
        ),
        metal: mb.add_material(
            MaterialSpec::new("Mat_Metal", spec.metal)
                .with_pbr(0.88, 0.32)
                .with_alpha(alpha)
                .with_tex("steel_light.png"),
        ),
        steel: mb.add_material(
            MaterialSpec::new("Mat_Steel", [0.72, 0.76, 0.82])
                .with_dark([0.28, 0.30, 0.35])
                .with_pbr(0.92, 0.24)
                .with_tex("steel_light.png"),
        ),
        accent: mb.add_material(
            MaterialSpec::new("Mat_Accent", spec.accent).with_pbr(0.80, 0.34).with_alpha(alpha),
        ),
        hair: mb.add_material(
            MaterialSpec::new("Mat_Hair", spec.hair).with_pbr(0.0, 0.74).with_dye(spec.dye_hair),
        ),
        cloak: mb.add_material(
            MaterialSpec::new("Mat_Cloak", spec.cloak)
                .with_pbr(0.0, 0.84)
                .with_alpha(alpha)
                .with_dye(spec.dye_cloak)
                .with_tex("cloth_weave_light.png"),
        ),
        white: mb.add_material(
            MaterialSpec::new("Mat_WhiteCloth", [0.86, 0.85, 0.82])
                .with_dark([0.44, 0.44, 0.42])
                .with_pbr(0.0, 0.80)
                .with_tex("cloth_weave_light.png"),
        ),
        stocking: mb.add_material(
            MaterialSpec::new("Mat_Stocking", [0.64, 0.64, 0.68])
                .with_dark([0.30, 0.30, 0.34])
                .with_pbr(0.0, 0.80),
        ),
        leather: mb.add_material(
            MaterialSpec::new("Mat_Leather", [0.88, 0.82, 0.76])
                .with_dark([0.50, 0.44, 0.38])
                .with_pbr(0.0, 0.72)
                .with_tex("saddle_leather.png"),
        ),
        wood: mb.add_material(
            MaterialSpec::new("Mat_Wood", [0.88, 0.84, 0.78])
                .with_dark([0.50, 0.46, 0.42])
                .with_pbr(0.0, 0.78)
                .with_tex("aged_oak.png"),
        ),
        glow: mb.add_material(
            MaterialSpec::new("Mat_Glow", spec.glow)
                .with_dark(spec.glow)
                .with_emission(spec.glow, 4.8),
        ),
        eye_dark: mb.add_material(
            MaterialSpec::new("Mat_EyeDark", [0.04, 0.03, 0.03])
                .with_dark([0.01, 0.01, 0.01])
                .with_pbr(0.0, 0.90),
        ),
    };

    let rig = build_humanoid_rig(s, slim, spec.hunched);
    let h_fwd = -0.10 * spec.hunched * s;
    let pel_bi = rig.bone_idx("pelvis");
    let spine_bi = rig.bone_idx("spine");
    let head_bi = rig.bone_idx("head");

    // 1. Pelvis / Skirt / Apron / Kilt / Belt
    let mut bm_pel = RawMesh::new();
    bm_pel.add_ellipsoid(
        v3(0.0, 0.0, 0.96 * s),
        v3(0.175 * slim * s, 0.13 * belly * s, 0.115 * s),
        12,
        8,
        (0.0, 0.0, 0.0),
    );
    match outfit {
        "ballgown" => {
            bm_pel.add_cone(
                v3(0.0, 0.0, 0.48 * s),
                0.44 * s,
                0.16 * slim * s,
                0.88 * s,
                18,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_pel, mats.primary, pel_bi, true);
            let mut bm_lace = RawMesh::new();
            bm_lace.add_cone(
                v3(0.0, 0.0, 0.08 * s),
                0.455 * s,
                0.43 * s,
                0.10 * s,
                18,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_lace, mats.white, pel_bi, true);
        }
        "open_elder_robe" => {
            let mut bm_in = RawMesh::new();
            bm_in.add_cone(
                v3(0.0, -0.015 * s, 0.49 * s),
                0.23 * s,
                0.145 * slim * s,
                0.88 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_in, mats.white, pel_bi, true);
            bm_pel.add_cone(
                v3(0.0, 0.025 * s, 0.49 * s),
                0.29 * s,
                0.175 * slim * s,
                0.87 * s,
                16,
                (0.0, 0.0, 0.0),
            );
            for sx in [-1.0f32, 1.0] {
                bm_pel.add_box(
                    v3(sx * 0.135 * s, -0.135 * s, 0.50 * s),
                    v3(0.125 * s, 0.045 * s, 0.84 * s),
                    (0.04, 0.0, sx * -0.22),
                );
            }
            mb.add_part(bm_pel, mats.primary, pel_bi, true);
        }
        "mage_robe" => {
            // Deep-fluted arcane robe skirt with flowing folds + sculpted front/back tabard panels
            bm_pel.add_loft(
                &[
                    (0.0, 0.0, 0.06 * s, 0.34 * s, 0.32 * s),
                    (0.0, 0.0, 0.26 * s, 0.28 * s, 0.26 * s),
                    (0.0, 0.0, 0.56 * s, 0.225 * s, 0.195 * s),
                    (0.0, 0.0, 0.84 * s, 0.185 * slim * s, 0.145 * s),
                    (0.0, 0.0, 0.99 * s, 0.165 * slim * s, 0.130 * s),
                ],
                20,
                true,
                true,
                8,
                0.085,
                0.0,
            );
            mb.add_part(bm_pel, mats.secondary, pel_bi, true);

            // Layered front & back arcane stole/sash hanging from the belt
            let mut bm_stole = RawMesh::new();
            bm_stole.add_box(
                v3(0.0, -0.22 * s, 0.54 * s),
                v3(0.145 * slim * s, 0.028 * s, 0.78 * s),
                (0.15, 0.0, 0.0),
            );
            bm_stole.add_box(
                v3(0.0, 0.21 * s, 0.56 * s),
                v3(0.165 * slim * s, 0.028 * s, 0.74 * s),
                (-0.14, 0.0, 0.0),
            );
            mb.add_part(bm_stole, mats.primary, pel_bi, true);

            // Embroidered antique-gold hem band & vertical stole borders
            let mut bm_trim = RawMesh::new();
            bm_trim.add_loft(
                &[
                    (0.0, 0.0, 0.055 * s, 0.352 * s, 0.332 * s),
                    (0.0, 0.0, 0.125 * s, 0.332 * s, 0.312 * s),
                ],
                20,
                true,
                true,
                8,
                0.08,
                0.0,
            );
            for sx in [-1.0f32, 1.0] {
                bm_trim.add_box(
                    v3(sx * 0.072 * slim * s, -0.232 * s, 0.54 * s),
                    v3(0.018 * s, 0.022 * s, 0.76 * s),
                    (0.15, 0.0, 0.0),
                );
            }
            mb.add_part(bm_trim, mats.accent, pel_bi, true);
        }
        "robe" | "gown" | "ghost" | "archmage_staff" => {
            bm_pel.add_loft(
                &[
                    (0.0, 0.0, 0.08 * s, 0.30 * s, 0.28 * s),
                    (0.0, 0.0, 0.34 * s, 0.25 * s, 0.22 * s),
                    (0.0, 0.0, 0.66 * s, 0.20 * s, 0.17 * s),
                    (0.0, 0.0, 0.98 * s, 0.165 * slim * s, 0.132 * s),
                ],
                18,
                true,
                true,
                7,
                0.06,
                0.0,
            );
            mb.add_part(bm_pel, mats.primary, pel_bi, true);
        }
        "apron_keeper" => {
            mb.add_part(bm_pel, mats.leather, pel_bi, true);
            let mut bm_ap = RawMesh::new();
            bm_ap.add_box(
                v3(0.0, -0.155 * belly * s, 0.62 * s),
                v3(0.29 * slim * s, 0.036 * s, 0.72 * s),
                (0.05, 0.0, 0.0),
            );
            bm_ap.add_cone(
                v3(0.0, -0.02 * s, 0.62 * s),
                0.21 * slim * s,
                0.185 * slim * s,
                0.66 * s,
                12,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_ap, mats.secondary, pel_bi, true);
        }
        "guild_surcoat" => {
            bm_pel.add_cone(
                v3(0.0, 0.0, 0.74 * s),
                0.22 * slim * s,
                0.165 * slim * s,
                0.44 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_pel, mats.secondary, pel_bi, true);
        }
        "townsman_tunic" => {
            bm_pel.add_cone(
                v3(0.0, 0.0, 0.75 * s),
                0.225 * slim * s,
                0.17 * slim * s,
                0.44 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_pel, mats.primary, pel_bi, true);
            let mut bm_hm = RawMesh::new();
            bm_hm.add_cone(
                v3(0.0, 0.0, 0.54 * s),
                0.232 * slim * s,
                0.226 * slim * s,
                0.045 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_hm, mats.white, pel_bi, true);
        }
        "yoakin_bulky" | "seymour_tunic" => {
            mb.add_part(bm_pel, mats.secondary, pel_bi, true);
            let mut bm_kl = RawMesh::new();
            bm_kl.add_cone(
                v3(0.0, 0.0, 0.81 * s),
                0.205 * slim * s,
                0.18 * slim * s,
                0.30 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(
                bm_kl,
                if outfit == "yoakin_bulky" { mats.leather } else { mats.tertiary },
                pel_bi,
                true,
            );
        }
        "warrior_armor" => {
            mb.add_part(bm_pel, mats.secondary, pel_bi, true);
            // Layered armored tassets + central war-tabard for bold combat silhouette
            let mut bm_tab = RawMesh::new();
            bm_tab.add_box(
                v3(0.0, -0.152 * s, 0.74 * s),
                v3(0.145 * slim * s, 0.026 * s, 0.38 * s),
                (0.10, 0.0, 0.0),
            );
            bm_tab.add_box(
                v3(0.0, 0.146 * s, 0.76 * s),
                v3(0.165 * slim * s, 0.026 * s, 0.34 * s),
                (-0.10, 0.0, 0.0),
            );
            mb.add_part(bm_tab, mats.primary, pel_bi, true);

            let mut bm_ts = RawMesh::new();
            let mut bm_ts_trim = RawMesh::new();
            for sx in [-1.0f32, 1.0] {
                bm_ts.add_box(
                    v3(sx * 0.155 * slim * s, -0.055 * s, 0.81 * s),
                    v3(0.118 * s, 0.16 * s, 0.27 * s),
                    (0.04, sx * 0.18, 0.0),
                );
                bm_ts_trim.add_box(
                    v3(sx * 0.168 * slim * s, -0.058 * s, 0.69 * s),
                    v3(0.122 * s, 0.166 * s, 0.032 * s),
                    (0.04, sx * 0.18, 0.0),
                );
            }
            mb.add_part(bm_ts, mats.metal, pel_bi, true);
            mb.add_part(bm_ts_trim, mats.accent, pel_bi, true);
        }
        _ => {
            let pel_mat = if outfit == "fitted_lady" { mats.tertiary } else { mats.secondary };
            mb.add_part(bm_pel, pel_mat, pel_bi, true);
            if matches!(outfit, "plate" | "brigandine" | "tunic") {
                let mut bm_tab = RawMesh::new();
                bm_tab.add_box(
                    v3(0.0, -0.145 * s, 0.72 * s),
                    v3(0.17 * slim * s, 0.025 * s, 0.40 * s),
                    (0.12, 0.0, 0.0),
                );
                bm_tab.add_box(
                    v3(0.0, 0.140 * s, 0.74 * s),
                    v3(0.19 * slim * s, 0.025 * s, 0.36 * s),
                    (-0.12, 0.0, 0.0),
                );
                mb.add_part(
                    bm_tab,
                    if outfit == "plate" { mats.cloak } else { mats.primary },
                    pel_bi,
                    true,
                );
            }
        }
    }

    // Belt & Buckle
    let mut bm_belt = RawMesh::new();
    bm_belt.add_cone(
        v3(0.0, 0.0, 1.00 * s),
        0.18 * slim * s,
        0.165 * slim * s,
        0.072 * s,
        14,
        (0.0, 0.0, 0.0),
    );
    let belt_mat = match outfit {
        "townsman_tunic" => mats.white,
        "open_elder_robe" => mats.stocking,
        _ => mats.leather,
    };
    mb.add_part(bm_belt, belt_mat, pel_bi, true);
    let mut bm_bck = RawMesh::new();
    bm_bck.add_box(
        v3(0.0, -0.172 * belly * s, 1.00 * s),
        v3(0.075 * s, 0.03 * s, 0.070 * s),
        (0.0, 0.0, 0.0),
    );
    mb.add_part(bm_bck, mats.accent, pel_bi, false);

    // 2. Torso / Cuirass / Vest / Robe / Pauldrons / Cape
    let chest_w = (if spec.female { 0.172 } else { 0.215 }) * slim * s;
    let mut bm_tor = RawMesh::new();
    match outfit {
        "warrior_armor" => {
            bm_tor.add_loft(
                &[
                    (0.0, h_fwd * 0.2, 1.02 * s, 0.162 * slim * s, 0.125 * s),
                    (0.0, h_fwd * 0.5, 1.18 * s, 0.175 * slim * s, 0.135 * s),
                    (0.0, h_fwd * 0.8, 1.38 * s, chest_w * 0.98, 0.145 * s),
                    (0.0, h_fwd, 1.49 * s, 0.135 * slim * s, 0.115 * s),
                ],
                16,
                true,
                true,
                0,
                0.0,
                0.0,
            );
            mb.add_part(bm_tor, mats.primary, spine_bi, true);

            let mut bm_cu = RawMesh::new();
            bm_cu.add_loft(
                &[
                    (0.0, h_fwd * 0.3 - 0.005 * s, 1.05 * s, 0.174 * slim * s, 0.138 * s),
                    (0.0, h_fwd * 0.5 - 0.010 * s, 1.17 * s, 0.168 * slim * s, 0.136 * s),
                    (0.0, h_fwd * 0.7 - 0.016 * s, 1.32 * s, chest_w * 1.08, 0.162 * s),
                    (0.0, h_fwd - 0.014 * s, 1.43 * s, chest_w * 1.10, 0.155 * s),
                    (0.0, h_fwd - 0.006 * s, 1.50 * s, 0.145 * slim * s, 0.122 * s),
                ],
                16,
                true,
                true,
                0,
                0.0,
                0.028 * s,
            );
            bm_cu.add_loft(
                &[
                    (0.0, h_fwd - 0.010 * s, 1.47 * s, 0.165 * s, 0.140 * s),
                    (0.0, h_fwd - 0.008 * s, 1.54 * s, 0.118 * s, 0.105 * s),
                ],
                14,
                true,
                true,
                0,
                0.0,
                0.0,
            );
            let sh_x = 0.24 * slim * s;
            for sx in [-1.0f32, 1.0] {
                bm_cu.add_ellipsoid(
                    v3(sx * sh_x, h_fwd, 1.47 * s),
                    v3(0.135 * s, 0.148 * s, 0.102 * s),
                    14,
                    9,
                    (0.0, sx * 0.30, 0.0),
                );
                bm_cu.add_ellipsoid(
                    v3(sx * (sh_x + 0.032 * s), h_fwd, 1.38 * s),
                    v3(0.112 * s, 0.122 * s, 0.062 * s),
                    12,
                    8,
                    (0.0, sx * 0.44, 0.0),
                );
                bm_cu.add_ellipsoid(
                    v3(sx * (sh_x + 0.050 * s), h_fwd, 1.31 * s),
                    v3(0.095 * s, 0.105 * s, 0.048 * s),
                    10,
                    6,
                    (0.0, sx * 0.52, 0.0),
                );
            }
            mb.add_part(bm_cu, mats.metal, spine_bi, true);

            let mut bm_tr = RawMesh::new();
            bm_tr.add_loft(
                &[
                    (0.0, h_fwd - 0.012 * s, 1.48 * s, 0.174 * s, 0.148 * s),
                    (0.0, h_fwd - 0.010 * s, 1.515 * s, 0.152 * s, 0.130 * s),
                ],
                14,
                true,
                true,
                0,
                0.0,
                0.0,
            );
            // Gold pauldron rim bands & central cuirass breastplate crest
            for sx in [-1.0f32, 1.0] {
                bm_tr.add_ellipsoid(
                    v3(sx * (sh_x + 0.015 * s), h_fwd, 1.435 * s),
                    v3(0.142 * s, 0.154 * s, 0.026 * s),
                    12,
                    6,
                    (0.0, sx * 0.34, 0.0),
                );
            }
            bm_tr.add_box(
                v3(0.0, h_fwd - 0.168 * s, 1.33 * s),
                v3(0.032 * s, 0.028 * s, 0.24 * s),
                (0.06, 0.0, 0.0),
            );
            mb.add_part(bm_tr, mats.accent, spine_bi, true);
        }
        "mage_robe" => {
            // Sculpted layered mage robe bodice with flared shoulder mantle & antique-gold clasp
            bm_tor.add_loft(
                &[
                    (0.0, h_fwd * 0.2, 1.02 * s, 0.158 * slim * s, 0.124 * s),
                    (0.0, h_fwd * 0.5, 1.19 * s, 0.168 * slim * s, 0.136 * s),
                    (0.0, h_fwd * 0.8, 1.37 * s, chest_w * 1.04, 0.150 * s),
                    (0.0, h_fwd, 1.49 * s, 0.136 * slim * s, 0.114 * s),
                ],
                16,
                true,
                true,
                0,
                0.0,
                if spec.female { 0.014 * s } else { 0.018 * s },
            );
            if spec.female {
                for sx in [-1.0f32, 1.0] {
                    bm_tor.add_ellipsoid(
                        v3(sx * 0.062 * s, h_fwd - 0.095 * s, 1.32 * s),
                        v3(0.062 * s, 0.060 * s, 0.056 * s),
                        10,
                        7,
                        (0.0, 0.0, 0.0),
                    );
                }
            }
            mb.add_part(bm_tor, mats.secondary, spine_bi, true);

            // Layered arcane vest & draped shoulder mantle / hood-collar
            let mut bm_v = RawMesh::new();
            bm_v.add_box(
                v3(0.0, h_fwd - 0.132 * s, 1.26 * s),
                v3(0.155 * slim * s, 0.042 * s, 0.40 * s),
                (0.06, 0.0, 0.0),
            );
            bm_v.add_loft(
                &[
                    (0.0, h_fwd + 0.01 * s, 1.36 * s, 0.275 * slim * s, 0.215 * s),
                    (0.0, h_fwd, 1.46 * s, 0.235 * slim * s, 0.185 * s),
                    (0.0, h_fwd - 0.01 * s, 1.53 * s, 0.135 * s, 0.120 * s),
                ],
                16,
                true,
                true,
                6,
                0.055,
                0.0,
            );
            for sx in [-1.0f32, 1.0] {
                bm_v.add_ellipsoid(
                    v3(sx * 0.22 * slim * s, h_fwd, 1.44 * s),
                    v3(0.105 * s, 0.125 * s, 0.072 * s),
                    12,
                    8,
                    (0.0, sx * 0.30, 0.0),
                );
            }
            mb.add_part(bm_v, mats.primary, spine_bi, true);

            // Antique-gold mantle trim & arcane brooch clasp
            let mut bm_mt = RawMesh::new();
            bm_mt.add_loft(
                &[
                    (0.0, h_fwd + 0.01 * s, 1.35 * s, 0.284 * slim * s, 0.224 * s),
                    (0.0, h_fwd + 0.005 * s, 1.38 * s, 0.270 * slim * s, 0.212 * s),
                ],
                16,
                true,
                true,
                6,
                0.055,
                0.0,
            );
            bm_mt.add_ellipsoid(
                v3(0.0, h_fwd - 0.156 * s, 1.42 * s),
                v3(0.036 * s, 0.020 * s, 0.036 * s),
                10,
                7,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_mt, mats.accent, spine_bi, true);
        }
        "open_elder_robe" => {
            bm_tor.add_cone(
                v3(0.0, h_fwd * 0.5, 1.27 * s),
                0.152 * slim * s,
                chest_w * 0.94,
                0.44 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_tor, mats.white, spine_bi, true);
            let mut bm_rb = RawMesh::new();
            bm_rb.add_cone(
                v3(0.0, h_fwd * 0.5 + 0.022 * s, 1.28 * s),
                0.168 * slim * s,
                chest_w * 1.06,
                0.44 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            for sx in [-1.0f32, 1.0] {
                bm_rb.add_box(
                    v3(sx * 0.118 * slim * s, h_fwd - 0.112 * s, 1.28 * s),
                    v3(0.095 * s, 0.055 * s, 0.42 * s),
                    (0.04, 0.0, sx * -0.18),
                );
                bm_rb.add_ellipsoid(
                    v3(sx * 0.20 * slim * s, h_fwd, 1.44 * s),
                    v3(0.105 * s, 0.12 * s, 0.095 * s),
                    12,
                    8,
                    (0.0, 0.0, 0.0),
                );
            }
            mb.add_part(bm_rb, mats.primary, spine_bi, true);
        }
        "yoakin_bulky" => {
            bm_tor.add_cone(
                v3(0.0, h_fwd * 0.5, 1.28 * s),
                0.185 * slim * s,
                chest_w * 1.12,
                0.48 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            bm_tor.add_ellipsoid(
                v3(0.0, h_fwd - 0.02 * s, 1.43 * s),
                v3(chest_w * 1.18, 0.18 * s, 0.14 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            for sx in [-1.0f32, 1.0] {
                bm_tor.add_ellipsoid(
                    v3(sx * 0.25 * slim * s, h_fwd, 1.46 * s),
                    v3(0.135 * s, 0.145 * s, 0.105 * s),
                    12,
                    8,
                    (0.0, sx * 0.25, 0.0),
                );
            }
            mb.add_part(bm_tor, mats.white, spine_bi, true);
            let mut bm_st = RawMesh::new();
            for sx in [-1.0f32, 1.0] {
                bm_st.add_box(
                    v3(sx * 0.12 * slim * s, h_fwd - 0.16 * s, 1.28 * s),
                    v3(0.04 * s, 0.03 * s, 0.44 * s),
                    (0.0, 0.0, 0.0),
                );
            }
            mb.add_part(bm_st, mats.leather, spine_bi, true);
        }
        "seymour_tunic" => {
            bm_tor.add_cone(
                v3(0.0, h_fwd * 0.5, 1.27 * s),
                0.16 * slim * s,
                chest_w * 1.04,
                0.44 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            bm_tor.add_ellipsoid(
                v3(0.0, h_fwd - 0.01 * s, 1.41 * s),
                v3(chest_w * 1.05, 0.145 * s, 0.12 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_tor, mats.white, spine_bi, true);
        }
        "merchant_vest" => {
            bm_tor.add_cone(
                v3(0.0, h_fwd * 0.5 - 0.01 * s, 1.26 * s),
                0.175 * slim * s,
                chest_w * 0.98,
                0.45 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            bm_tor.add_ellipsoid(
                v3(0.0, h_fwd - 0.03 * s, 1.15 * s),
                v3(0.195 * slim * s, 0.175 * belly * s, 0.16 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_tor, mats.secondary, spine_bi, true);
            let mut bm_vs = RawMesh::new();
            bm_vs.add_cone(
                v3(0.0, h_fwd * 0.5 + 0.018 * s, 1.28 * s),
                0.185 * slim * s,
                chest_w * 1.06,
                0.44 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            for sx in [-1.0f32, 1.0] {
                bm_vs.add_box(
                    v3(sx * 0.125 * slim * s, h_fwd - 0.135 * belly * s, 1.26 * s),
                    v3(0.105 * slim * s, 0.055 * s, 0.42 * s),
                    (0.04, 0.0, sx * -0.15),
                );
                bm_vs.add_ellipsoid(
                    v3(sx * 0.21 * slim * s, h_fwd, 1.43 * s),
                    v3(0.095 * s, 0.11 * s, 0.09 * s),
                    12,
                    8,
                    (0.0, 0.0, 0.0),
                );
            }
            mb.add_part(bm_vs, mats.primary, spine_bi, true);
        }
        "apron_keeper" => {
            bm_tor.add_cone(
                v3(0.0, h_fwd * 0.5, 1.27 * s),
                0.165 * slim * s,
                chest_w * 1.02,
                0.44 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            bm_tor.add_ellipsoid(
                v3(0.0, h_fwd - 0.01 * s, 1.41 * s),
                v3(chest_w * 1.04, 0.15 * belly * s, 0.12 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_tor, mats.primary, spine_bi, true);
            let mut bm_bib = RawMesh::new();
            bm_bib.add_box(
                v3(0.0, h_fwd - 0.145 * belly * s, 1.23 * s),
                v3(0.24 * slim * s, 0.042 * s, 0.38 * s),
                (0.05, 0.0, 0.0),
            );
            for sx in [-1.0f32, 1.0] {
                bm_bib.add_box(
                    v3(sx * 0.09 * slim * s, h_fwd - 0.11 * s, 1.43 * s),
                    v3(0.032 * s, 0.032 * s, 0.12 * s),
                    (0.0, 0.0, 0.0),
                );
            }
            mb.add_part(bm_bib, mats.secondary, spine_bi, true);
        }
        "clerk_waistcoat" => {
            bm_tor.add_cone(
                v3(0.0, h_fwd * 0.5, 1.27 * s),
                0.155 * slim * s,
                chest_w,
                0.44 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            bm_tor.add_ellipsoid(
                v3(0.0, h_fwd - 0.01 * s, 1.41 * s),
                v3(chest_w * 1.02, 0.132 * s, 0.11 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_tor, mats.primary, spine_bi, true);
            let mut bm_cr = RawMesh::new();
            bm_cr.add_cone(
                v3(0.0, h_fwd - 0.03 * s, 1.44 * s),
                0.08 * s,
                0.105 * s,
                0.10 * s,
                10,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_cr, mats.white, spine_bi, true);
        }
        "statesman_doublet" => {
            bm_tor.add_cone(
                v3(0.0, h_fwd * 0.5, 1.27 * s),
                0.165 * slim * s,
                chest_w * 1.04,
                0.45 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            bm_tor.add_ellipsoid(
                v3(0.0, h_fwd - 0.01 * s, 1.41 * s),
                v3(chest_w * 1.05, 0.145 * s, 0.12 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_tor, mats.primary, spine_bi, true);
            let mut bm_bt = RawMesh::new();
            for zi in [1.16f32, 1.26, 1.36] {
                for sx in [-0.045f32, 0.045] {
                    bm_bt.add_ellipsoid(
                        v3(sx * s, h_fwd - 0.145 * s, zi * s),
                        v3(0.014 * s, 0.012 * s, 0.014 * s),
                        6,
                        5,
                        (0.0, 0.0, 0.0),
                    );
                }
            }
            mb.add_part(bm_bt, mats.accent, spine_bi, true);
            let mut bm_wc = RawMesh::new();
            bm_wc.add_cone(
                v3(0.0, h_fwd - 0.01 * s, 1.48 * s),
                0.135 * s,
                0.105 * s,
                0.06 * s,
                12,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_wc, mats.white, spine_bi, true);
        }
        "guild_surcoat" => {
            bm_tor.add_cone(
                v3(0.0, h_fwd * 0.5, 1.24 * s),
                0.155 * slim * s,
                chest_w * 0.96,
                0.40 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_tor, mats.secondary, spine_bi, true);
            let mut bm_jk = RawMesh::new();
            bm_jk.add_ellipsoid(
                v3(0.0, h_fwd - 0.005 * s, 1.41 * s),
                v3(chest_w * 1.08, 0.145 * s, 0.12 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            for sx in [-1.0f32, 1.0] {
                bm_jk.add_ellipsoid(
                    v3(sx * 0.20 * slim * s, h_fwd, 1.43 * s),
                    v3(0.095 * s, 0.11 * s, 0.09 * s),
                    12,
                    8,
                    (0.0, 0.0, 0.0),
                );
                bm_jk.add_box(
                    v3(sx * 0.11 * slim * s, h_fwd - 0.115 * s, 1.28 * s),
                    v3(0.08 * s, 0.04 * s, 0.34 * s),
                    (0.0, 0.0, 0.0),
                );
            }
            mb.add_part(bm_jk, mats.primary, spine_bi, true);
        }
        "archmage_staff" => {
            bm_tor.add_cone(
                v3(0.0, h_fwd * 0.5, 1.27 * s),
                0.16 * slim * s,
                chest_w,
                0.44 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_tor, mats.secondary, spine_bi, true);
            let mut bm_mt = RawMesh::new();
            bm_mt.add_cone(
                v3(0.0, h_fwd, 1.46 * s),
                0.24 * slim * s,
                0.13 * s,
                0.11 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_mt, mats.primary, spine_bi, true);
        }
        _ => {
            bm_tor.add_loft(
                &[
                    (0.0, h_fwd * 0.2, 1.02 * s, 0.158 * slim * s, 0.124 * belly * s),
                    (0.0, h_fwd * 0.5, 1.18 * s, 0.166 * slim * s, 0.134 * belly * s),
                    (0.0, h_fwd * 0.8, 1.36 * s, chest_w * 1.06, 0.148 * s),
                    (0.0, h_fwd, 1.46 * s, chest_w * 1.02, 0.136 * s),
                    (0.0, h_fwd, 1.51 * s, 0.128 * slim * s, 0.108 * s),
                ],
                16,
                true,
                true,
                0,
                0.0,
                if spec.female { 0.012 * s } else { 0.020 * s },
            );
            if spec.female {
                for sx in [-1.0f32, 1.0] {
                    bm_tor.add_ellipsoid(
                        v3(sx * 0.066 * s, h_fwd - 0.10 * s, 1.32 * s),
                        v3(0.066 * s, 0.066 * s, 0.060 * s),
                        10,
                        7,
                        (0.0, 0.0, 0.0),
                    );
                }
            }
            if outfit == "plate" {
                let sh_x = 0.235 * slim * s;
                for sx in [-1.0f32, 1.0] {
                    bm_tor.add_ellipsoid(
                        v3(sx * sh_x, h_fwd, 1.46 * s),
                        v3(0.125 * s, 0.138 * s, 0.092 * s),
                        12,
                        8,
                        (0.0, sx * 0.28, 0.0),
                    );
                    bm_tor.add_ellipsoid(
                        v3(sx * (sh_x + 0.028 * s), h_fwd, 1.38 * s),
                        v3(0.102 * s, 0.114 * s, 0.056 * s),
                        10,
                        6,
                        (0.0, sx * 0.42, 0.0),
                    );
                }
            }
            mb.add_part(bm_tor, mats.primary, spine_bi, true);
        }
    }

    if spec.high_collar {
        let mut bm_hc = RawMesh::new();
        bm_hc.add_cone(
            v3(0.0, h_fwd + 0.025 * s, 1.54 * s),
            0.12 * s,
            0.21 * s,
            0.14 * s,
            12,
            (deg(-16.0), 0.0, 0.0),
        );
        mb.add_part(
            bm_hc,
            if outfit == "robe" { mats.cloak } else { mats.primary },
            spine_bi,
            true,
        );
    }

    if matches!(outfit, "plate" | "brigandine" | "leather") {
        let mut bm_sh = RawMesh::new();
        let sh_x = 0.23 * slim * s;
        for sx in [-1.0f32, 1.0] {
            bm_sh.add_ellipsoid(
                v3(sx * sh_x, h_fwd, 1.46 * s),
                v3(0.115 * s, 0.125 * s, 0.092 * s),
                12,
                8,
                (0.0, sx * 0.28, 0.0),
            );
            if outfit == "plate" {
                bm_sh.add_ellipsoid(
                    v3(sx * (sh_x + 0.03 * s), h_fwd, 1.38 * s),
                    v3(0.095 * s, 0.105 * s, 0.055 * s),
                    12,
                    8,
                    (0.0, sx * 0.42, 0.0),
                );
            }
        }
        bm_sh.add_cone(
            v3(0.0, h_fwd - 0.01 * s, 1.48 * s),
            0.145 * s,
            0.11 * s,
            0.06 * s,
            14,
            (0.0, 0.0, 0.0),
        );
        mb.add_part(
            bm_sh,
            if outfit == "leather" { mats.leather } else { mats.metal },
            spine_bi,
            true,
        );
    } else if matches!(outfit, "robe" | "gown" | "ghost") {
        let mut bm_col = RawMesh::new();
        bm_col.add_cone(
            v3(0.0, h_fwd, 1.48 * s),
            0.23 * slim * s,
            0.13 * s,
            0.10 * s,
            14,
            (0.0, 0.0, 0.0),
        );
        mb.add_part(
            bm_col,
            if outfit == "robe" { mats.accent } else { mats.cloak },
            spine_bi,
            true,
        );
    }

    if spec.cape {
        let mut bm_cp = RawMesh::new();
        bm_cp.add_sculpted_cape(
            h_fwd + 0.145 * s,
            1.49 * s,
            0.44 * slim * s,
            0.60 * slim * s,
            1.08 * s,
            0.024 * s,
            11,
            7,
        );
        mb.add_part(bm_cp, mats.cloak, spine_bi, true);
    }

    // 3. Head, Face, Eyes, Beard, Headgear
    let hc = v3(0.0, h_fwd - 0.01 * s, 1.69 * s);
    let mut bm_hd = RawMesh::new();
    bm_hd.add_sculpted_head(hc, s, spec.female);
    mb.add_part(bm_hd, mats.skin, head_bi, true);

    let mut bm_ey = RawMesh::new();
    for sx in [-1.0f32, 1.0] {
        bm_ey.add_ellipsoid(
            hc + v3(sx * 0.042 * s, -0.122 * s, 0.018 * s),
            v3(0.015 * s, 0.012 * s, 0.012 * s),
            8,
            6,
            (0.0, 0.0, 0.0),
        );
    }
    mb.add_part(bm_ey, if spec.glow_eyes { mats.glow } else { mats.eye_dark }, head_bi, true);

    if spec.beard != Beard::None {
        let mut bm_bd = RawMesh::new();
        let bd_mat = match spec.beard {
            Beard::LongWhite => {
                bm_bd.add_cone(
                    hc + v3(0.0, -0.105 * s, -0.18 * s),
                    0.032 * s,
                    0.095 * s,
                    0.30 * s,
                    10,
                    (deg(-10.0), 0.0, 0.0),
                );
                bm_bd.add_ellipsoid(
                    hc + v3(0.0, -0.115 * s, -0.055 * s),
                    v3(0.075 * s, 0.035 * s, 0.032 * s),
                    8,
                    6,
                    (0.0, 0.0, 0.0),
                );
                mats.white
            }
            Beard::TrimmedWhite => {
                bm_bd.add_cone(
                    hc + v3(0.0, -0.095 * s, -0.11 * s),
                    0.035 * s,
                    0.088 * s,
                    0.15 * s,
                    10,
                    (deg(-12.0), 0.0, 0.0),
                );
                mats.white
            }
            Beard::Dark => {
                bm_bd.add_cone(
                    hc + v3(0.0, -0.095 * s, -0.12 * s),
                    0.028 * s,
                    0.088 * s,
                    0.18 * s,
                    10,
                    (deg(-12.0), 0.0, 0.0),
                );
                mats.hair
            }
            Beard::None => unreachable!(),
        };
        mb.add_part(bm_bd, bd_mat, head_bi, true);
    }

    match spec.headgear {
        "hair" | "long_hair" | "crown" | "bob_hair" => {
            let mut bm_hr = RawMesh::new();
            bm_hr.add_loft(
                &[
                    (hc.x, hc.y + 0.030 * s, hc.z + 0.005 * s, 0.124 * s, 0.130 * s),
                    (hc.x, hc.y + 0.018 * s, hc.z + 0.068 * s, 0.132 * s, 0.144 * s),
                    (hc.x, hc.y + 0.015 * s, hc.z + 0.126 * s, 0.110 * s, 0.124 * s),
                    (hc.x, hc.y + 0.015 * s, hc.z + 0.152 * s, 0.056 * s, 0.068 * s),
                ],
                16,
                true,
                true,
                8,
                0.055,
                0.0,
            );
            bm_hr.add_ellipsoid(
                hc + v3(0.0, -0.095 * s, 0.088 * s),
                v3(0.105 * s, 0.058 * s, 0.052 * s),
                10,
                6,
                (deg(18.0), 0.0, 0.0),
            );
            for sx in [-1.0f32, 1.0] {
                bm_hr.add_cone(
                    hc + v3(sx * 0.108 * s, -0.012 * s, -0.025 * s),
                    0.022 * s,
                    0.044 * s,
                    0.115 * s,
                    7,
                    (deg(8.0), sx * deg(8.0), 0.0),
                );
            }
            if spec.headgear == "long_hair" || spec.female {
                bm_hr.add_loft(
                    &[
                        (hc.x, hc.y + 0.112 * s, hc.z - 0.255 * s, 0.138 * s, 0.055 * s),
                        (hc.x, hc.y + 0.098 * s, hc.z - 0.115 * s, 0.132 * s, 0.068 * s),
                        (hc.x, hc.y + 0.072 * s, hc.z + 0.020 * s, 0.122 * s, 0.082 * s),
                    ],
                    14,
                    true,
                    true,
                    6,
                    0.09,
                    0.0,
                );
                for sx in [-1.0f32, 1.0] {
                    bm_hr.add_cone(
                        hc + v3(sx * 0.110 * s, 0.008 * s, -0.105 * s),
                        0.026 * s,
                        0.052 * s,
                        0.22 * s,
                        8,
                        (deg(-6.0), sx * deg(6.0), 0.0),
                    );
                }
            } else if spec.headgear == "bob_hair" {
                for sx in [-1.0f32, 1.0] {
                    bm_hr.add_ellipsoid(
                        hc + v3(sx * 0.114 * s, 0.015 * s, -0.03 * s),
                        v3(0.048 * s, 0.075 * s, 0.102 * s),
                        8,
                        6,
                        (0.0, 0.0, 0.0),
                    );
                }
            }
            mb.add_part(bm_hr, mats.hair, head_bi, true);
            if spec.headgear == "crown" {
                let mut bm_cr = RawMesh::new();
                bm_cr.add_cone(
                    hc + v3(0.0, 0.0, 0.125 * s),
                    0.122 * s,
                    0.136 * s,
                    0.075 * s,
                    12,
                    (0.0, 0.0, 0.0),
                );
                mb.add_part(bm_cr, mats.accent, head_bi, true);
            }
        }
        "bald_fringe" => {
            let mut bm_fr = RawMesh::new();
            for sx in [-1.0f32, 1.0] {
                bm_fr.add_ellipsoid(
                    hc + v3(sx * 0.106 * s, 0.02 * s, 0.015 * s),
                    v3(0.036 * s, 0.078 * s, 0.052 * s),
                    8,
                    6,
                    (0.0, 0.0, 0.0),
                );
            }
            bm_fr.add_ellipsoid(
                hc + v3(0.0, 0.092 * s, 0.01 * s),
                v3(0.108 * s, 0.052 * s, 0.062 * s),
                10,
                6,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_fr, mats.white, head_bi, true);
        }
        "bald_lean" => {
            if spec.side_tufts {
                let mut bm_tf = RawMesh::new();
                for sx in [-1.0f32, 1.0] {
                    bm_tf.add_ellipsoid(
                        hc + v3(sx * 0.104 * s, 0.025 * s, 0.01 * s),
                        v3(0.026 * s, 0.055 * s, 0.035 * s),
                        7,
                        5,
                        (0.0, 0.0, 0.0),
                    );
                }
                mb.add_part(bm_tf, mats.hair, head_bi, true);
            }
        }
        "white_cap" => {
            let mut bm_wc = RawMesh::new();
            bm_wc.add_ellipsoid(
                hc + v3(0.0, 0.015 * s, 0.062 * s),
                v3(0.132 * s, 0.145 * s, 0.105 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            for sx in [-1.0f32, 1.0] {
                bm_wc.add_ellipsoid(
                    hc + v3(sx * 0.108 * s, 0.01 * s, 0.005 * s),
                    v3(0.042 * s, 0.068 * s, 0.065 * s),
                    8,
                    6,
                    (0.0, 0.0, 0.0),
                );
            }
            mb.add_part(bm_wc, mats.white, head_bi, true);
        }
        "maid_cap" => {
            let mut bm_hr = RawMesh::new();
            bm_hr.add_ellipsoid(
                hc + v3(0.0, 0.02 * s, 0.04 * s),
                v3(0.122 * s, 0.132 * s, 0.10 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_hr, mats.hair, head_bi, true);
            let mut bm_mc = RawMesh::new();
            bm_mc.add_cone(
                hc + v3(0.0, 0.02 * s, 0.135 * s),
                0.145 * s,
                0.095 * s,
                0.09 * s,
                12,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_mc, mats.white, head_bi, true);
        }
        "hood" => {
            let mut bm_ho = RawMesh::new();
            bm_ho.add_loft(
                &[
                    (hc.x, hc.y + 0.010 * s, hc.z - 0.145 * s, 0.168 * s, 0.172 * s),
                    (hc.x, hc.y + 0.012 * s, hc.z - 0.010 * s, 0.156 * s, 0.178 * s),
                    (hc.x, hc.y + 0.022 * s, hc.z + 0.105 * s, 0.148 * s, 0.174 * s),
                    (hc.x, hc.y + 0.045 * s, hc.z + 0.172 * s, 0.095 * s, 0.125 * s),
                ],
                16,
                true,
                true,
                6,
                0.045,
                0.0,
            );
            bm_ho.add_cone(
                hc + v3(0.0, 0.18 * s, 0.075 * s),
                0.115 * s,
                0.022 * s,
                0.24 * s,
                10,
                (deg(68.0), 0.0, 0.0),
            );
            mb.add_part(bm_ho, mats.cloak, head_bi, true);
        }
        "hat" => {
            let mut bm_ht = RawMesh::new();
            bm_ht.add_cone(
                hc + v3(0.0, 0.0, 0.10 * s),
                0.22 * s,
                0.22 * s,
                0.024 * s,
                14,
                (0.0, 0.0, 0.0),
            );
            bm_ht.add_cone(
                hc + v3(0.0, 0.01 * s, 0.20 * s),
                0.12 * s,
                0.05 * s,
                0.19 * s,
                12,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_ht, mats.cloak, head_bi, true);
        }
        "turban" => {
            let mut bm_tb = RawMesh::new();
            bm_tb.add_ellipsoid(
                hc + v3(0.0, 0.01 * s, 0.08 * s),
                v3(0.155 * s, 0.165 * s, 0.115 * s),
                14,
                9,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_tb, mats.cloak, head_bi, true);
        }
        "headband" => {
            let mut bm_hr = RawMesh::new();
            bm_hr.add_ellipsoid(
                hc + v3(0.0, 0.02 * s, 0.055 * s),
                v3(0.126 * s, 0.138 * s, 0.095 * s),
                12,
                8,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_hr, mats.hair, head_bi, true);
        }
        "knight_helm" | "open_helm" | "kettle_helm" | "horned_helm" | "winged_helm" => {
            let mut bm_hm = RawMesh::new();
            bm_hm.add_loft(
                &[
                    (hc.x, hc.y + 0.028 * s, hc.z - 0.075 * s, 0.138 * s, 0.156 * s),
                    (hc.x, hc.y + 0.008 * s, hc.z + 0.022 * s, 0.136 * s, 0.154 * s),
                    (hc.x, hc.y + 0.006 * s, hc.z + 0.105 * s, 0.128 * s, 0.144 * s),
                    (hc.x, hc.y + 0.010 * s, hc.z + 0.162 * s, 0.078 * s, 0.095 * s),
                ],
                16,
                true,
                true,
                0,
                0.0,
                0.022 * s,
            );
            if spec.headgear == "kettle_helm" {
                bm_hm.add_cone(
                    hc + v3(0.0, 0.0, 0.068 * s),
                    0.225 * s,
                    0.142 * s,
                    0.065 * s,
                    16,
                    (0.0, 0.0, 0.0),
                );
            } else if spec.headgear == "open_helm" {
                for sx in [-1.0f32, 1.0] {
                    bm_hm.add_box(
                        hc + v3(sx * 0.118 * s, -0.022 * s, -0.035 * s),
                        v3(0.036 * s, 0.105 * s, 0.135 * s),
                        (0.0, 0.0, 0.0),
                    );
                }
                bm_hm.add_box(
                    hc + v3(0.0, 0.01 * s, 0.175 * s),
                    v3(0.028 * s, 0.22 * s, 0.055 * s),
                    (0.0, 0.0, 0.0),
                );
            } else {
                bm_hm.add_box(
                    hc + v3(0.0, -0.142 * s, -0.012 * s),
                    v3(0.030 * s, 0.034 * s, 0.128 * s),
                    (0.0, 0.0, 0.0),
                );
                bm_hm.add_box(
                    hc + v3(0.0, -0.128 * s, 0.048 * s),
                    v3(0.205 * s, 0.048 * s, 0.034 * s),
                    (deg(12.0), 0.0, 0.0),
                );
                bm_hm.add_box(
                    hc + v3(0.0, 0.01 * s, 0.185 * s),
                    v3(0.030 * s, 0.24 * s, 0.062 * s),
                    (0.0, 0.0, 0.0),
                );
            }
            if spec.headgear == "horned_helm" {
                for sx in [-1.0f32, 1.0] {
                    bm_hm.add_cone(
                        hc + v3(sx * 0.185 * s, -0.02 * s, 0.16 * s),
                        0.040 * s,
                        0.006 * s,
                        0.26 * s,
                        8,
                        (deg(-18.0), sx * deg(44.0), 0.0),
                    );
                }
            } else if spec.headgear == "winged_helm" {
                for sx in [-1.0f32, 1.0] {
                    bm_hm.add_box(
                        hc + v3(sx * 0.165 * s, 0.03 * s, 0.15 * s),
                        v3(0.032 * s, 0.18 * s, 0.20 * s),
                        (deg(22.0), sx * deg(25.0), 0.0),
                    );
                }
            }
            mb.add_part(bm_hm, mats.metal, head_bi, true);
        }
        _ => {}
    }

    add_accessories(&mut mb, &rig, spec.accessories, hc, h_fwd, slim, s, &mats);

    // 4. Arms, Sleeves & Hands
    let sh_x = 0.22 * slim * s;
    let (ua_mat, fa_mat) = match outfit {
        "merchant_vest" | "townsman_tunic" => (mats.primary, mats.white),
        "clerk_waistcoat" => (mats.tertiary, mats.tertiary),
        "statesman_doublet" | "mage_robe" => (mats.secondary, mats.secondary),
        "open_elder_robe" | "fitted_lady" => (mats.primary, mats.primary),
        "yoakin_bulky" => (mats.skin, mats.metal),
        "seymour_tunic" => (mats.white, mats.skin),
        "warrior_armor" | "guild_surcoat" => (mats.primary, mats.metal),
        "plate" => (mats.metal, mats.metal),
        _ => (mats.primary, mats.secondary),
    };
    let puffed =
        matches!(outfit, "statesman_doublet" | "ballgown" | "mage_robe" | "open_elder_robe");
    let is_armored_hand = matches!(outfit, "plate" | "warrior_armor");

    for (tag, sx) in [("R", -1.0f32), ("L", 1.0)] {
        let p0 = v3(sx * sh_x, h_fwd, 1.44 * s);
        let p1 = v3(sx * (sh_x + 0.12 * s), h_fwd - 0.02 * s, 1.15 * s);
        let p2 = v3(
            sx * (sh_x + (if tag == "R" { 0.17 } else { 0.15 }) * s),
            h_fwd - (if tag == "R" { 0.15 } else { 0.17 }) * s,
            (if tag == "R" { 0.92 } else { 0.95 }) * s,
        );

        let mut bm_ua = RawMesh::new();
        let r_top = (if puffed { 0.072 } else { 0.056 }) * slim.min(1.15) * s;
        let r_elb = (if puffed { 0.062 } else { 0.048 }) * slim.min(1.15) * s;
        bm_ua.add_limb(p0, p1, r_top, r_elb, 10);
        mb.add_part(bm_ua, ua_mat, rig.bone_idx(&format!("upper_arm.{tag}")), true);

        let mut bm_fa = RawMesh::new();
        let r_wr = (if matches!(outfit, "mage_robe" | "open_elder_robe") { 0.068 } else { 0.038 })
            * slim.min(1.12)
            * s;
        bm_fa.add_limb(p1, p2, r_elb * 0.92, r_wr, 10);
        let fa_bi = rig.bone_idx(&format!("forearm.{tag}"));
        mb.add_part(bm_fa, fa_mat, fa_bi, true);

        // Embroidered gold arcane bell-cuffs for mage robes / elbow couters for armored knights
        if outfit == "mage_robe" {
            let mut bm_cuff = RawMesh::new();
            let cuff_a = p1.lerp(p2, 0.78);
            bm_cuff.add_limb(cuff_a, p2, r_wr * 0.98, r_wr * 1.12, 10);
            mb.add_part(bm_cuff, mats.accent, fa_bi, true);
        } else if is_armored_hand {
            let mut bm_couter = RawMesh::new();
            bm_couter.add_ellipsoid(p1, v3(0.062 * s, 0.062 * s, 0.052 * s), 8, 6, (0.0, 0.0, 0.0));
            mb.add_part(bm_couter, mats.accent, fa_bi, true);
        }

        let mut bm_h = RawMesh::new();
        bm_h.add_sculpted_hand(p2, sx, s, is_armored_hand);
        mb.add_part(bm_h, if is_armored_hand { mats.metal } else { mats.skin }, fa_bi, true);
    }

    // 5. Weapons & Shield
    let hand_r = v3(-(sh_x + 0.17 * s), h_fwd - 0.15 * s, 0.92 * s);
    let hand_l = v3(sh_x + 0.15 * s, h_fwd - 0.17 * s, 0.95 * s);
    add_weapon(&mut mb, &rig, spec.weapon_r, "weapon.R", hand_r, &mats, s, -1.0);
    add_weapon(&mut mb, &rig, spec.weapon_l, "weapon.L", hand_l, &mats, s, 1.0);
    add_shield(&mut mb, &rig, spec.shield, hand_l, &mats, s);

    // 6. Legs, Breeches, Stockings & Boots
    let hip_x = 0.115 * slim.min(1.12) * s;
    let (th_mat, sh_mat, ft_mat) = match outfit {
        "merchant_vest" => (mats.leather, mats.stocking, mats.primary),
        "clerk_waistcoat" => (mats.secondary, mats.white, mats.leather),
        "statesman_doublet" | "guild_surcoat" => (mats.stocking, mats.stocking, mats.leather),
        "townsman_tunic" | "fitted_lady" => (mats.tertiary, mats.tertiary, mats.leather),
        "plate" => (mats.metal, mats.metal, mats.metal),
        _ => (mats.secondary, mats.leather, mats.leather),
    };

    for (tag, sx) in [("R", -1.0f32), ("L", 1.0)] {
        let hip = v3(sx * hip_x, 0.0, 0.92 * s);
        let knee = v3(sx * (hip_x + 0.02 * s), -0.03 * s, 0.49 * s);
        let ankle = v3(sx * (hip_x + 0.03 * s), 0.01 * s, 0.07 * s);
        let toe = v3(sx * (hip_x + 0.04 * s), -0.15 * s, 0.025 * s);

        let mut bm_th = RawMesh::new();
        bm_th.add_limb(hip, knee, 0.076 * slim.min(1.14) * s, 0.058 * slim.min(1.12) * s, 10);
        mb.add_part(bm_th, th_mat, rig.bone_idx(&format!("thigh.{tag}")), true);

        let mut bm_sh = RawMesh::new();
        bm_sh.add_limb(knee, ankle, 0.058 * slim.min(1.12) * s, 0.046 * s, 10);
        let sh_bi = rig.bone_idx(&format!("shin.{tag}"));
        mb.add_part(bm_sh, sh_mat, sh_bi, true);

        if matches!(outfit, "plate" | "warrior_armor") {
            let mut bm_kn = RawMesh::new();
            bm_kn.add_ellipsoid(
                knee + v3(0.0, -0.045 * s, 0.01 * s),
                v3(0.062 * s, 0.048 * s, 0.064 * s),
                8,
                6,
                (0.0, 0.0, 0.0),
            );
            mb.add_part(bm_kn, mats.metal, sh_bi, true);
        }

        let mut bm_ft = RawMesh::new();
        bm_ft.add_sculpted_boot(ankle, toe, s, matches!(outfit, "plate" | "warrior_armor"));
        mb.add_part(bm_ft, ft_mat, rig.bone_idx(&format!("foot.{tag}")), true);
    }

    let style = spec.style;
    let clips = vec![
        rig.sample_clip("idle", 56, "pelvis", |b, t| pose_grounded_idle(b, t, style)),
        rig.sample_clip("walk", 24, "pelvis", |b, t| pose_grounded_walk(b, t, style)),
        rig.sample_clip("attack1", 24, "pelvis", pose_attack),
        rig.sample_clip("cast", 24, "pelvis", pose_cast),
        rig.sample_clip("death", 24, "pelvis", pose_death),
    ];

    let primitives = mb.finalize(2.2);
    BuiltCharacter {
        mesh_name: "HumanoidMesh".to_string(),
        materials: mb.materials,
        primitives,
        bones: rig.to_export_bones(),
        clips,
    }
}
