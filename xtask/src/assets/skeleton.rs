//! Procedural Dark-Fantasy Skeleton Warrior (Archetype 8 — `skeleton.py` port).

use std::f32::consts::{PI, TAU};

use super::glb::MaterialSpec;
use super::humanoid::BuiltCharacter;
use super::math::{deg, v3, Mat3, Mat4, Vec3};
use super::mesh::{ModelBuilder, RawMesh};
use super::rig::{PoseState, RigBuilder};

pub fn build_skeleton() -> BuiltCharacter {
    let mut mb = ModelBuilder::new();
    let m_bone = mb.add_material(
        MaterialSpec::new("Mat_AgedBone", [0.76, 0.70, 0.56])
            .with_dark([0.34, 0.28, 0.20])
            .with_pbr(0.0, 0.58),
    );
    let m_dark = mb.add_material(
        MaterialSpec::new("Mat_SocketDark", [0.06, 0.04, 0.04])
            .with_dark([0.02, 0.01, 0.01])
            .with_pbr(0.0, 0.90),
    );
    let m_eye = mb.add_material(
        MaterialSpec::new("Mat_UndeadEye", [1.0, 0.36, 0.08])
            .with_dark([0.9, 0.2, 0.05])
            .with_emission([1.0, 0.40, 0.08], 5.5),
    );
    let m_iron = mb.add_material(
        MaterialSpec::new("Mat_ForgedIron", [0.30, 0.32, 0.36])
            .with_dark([0.11, 0.10, 0.10])
            .with_pbr(0.82, 0.44),
    );
    let m_steel = mb.add_material(
        MaterialSpec::new("Mat_BladeSteel", [0.62, 0.65, 0.70])
            .with_dark([0.24, 0.25, 0.28])
            .with_pbr(0.92, 0.28),
    );
    let m_bronze = mb.add_material(
        MaterialSpec::new("Mat_TarnishedBronze", [0.56, 0.38, 0.18])
            .with_dark([0.20, 0.14, 0.07])
            .with_pbr(0.78, 0.40),
    );
    let m_cloth = mb.add_material(
        MaterialSpec::new("Mat_TatteredCrimson", [0.34, 0.07, 0.07])
            .with_dark([0.11, 0.03, 0.03])
            .with_pbr(0.0, 0.86),
    );
    let m_leather = mb.add_material(
        MaterialSpec::new("Mat_WornLeather", [0.22, 0.13, 0.07])
            .with_dark([0.08, 0.05, 0.03])
            .with_pbr(0.0, 0.74),
    );
    let m_wood = mb.add_material(
        MaterialSpec::new("Mat_ShieldOak", [0.26, 0.16, 0.09])
            .with_dark([0.10, 0.06, 0.03])
            .with_pbr(0.0, 0.78),
    );

    let mut rig = RigBuilder::new();
    let pel_bi = rig.add_bone("pelvis", v3(0.0, 0.0, 0.94), v3(0.0, 0.0, 1.08), None);
    let spine_bi = rig.add_bone("spine", v3(0.0, 0.0, 1.08), v3(0.0, 0.0, 1.48), Some("pelvis"));
    let head_bi = rig.add_bone("head", v3(0.0, -0.01, 1.50), v3(0.0, -0.01, 1.84), Some("spine"));

    rig.add_bone("upper_arm.R", v3(-0.23, 0.0, 1.44), v3(-0.36, -0.02, 1.15), Some("spine"));
    rig.add_bone("forearm.R", v3(-0.36, -0.02, 1.15), v3(-0.42, -0.15, 0.92), Some("upper_arm.R"));
    let wpn_r_bi =
        rig.add_bone("weapon.R", v3(-0.42, -0.15, 0.92), v3(-0.46, -0.35, 1.00), Some("forearm.R"));

    rig.add_bone("upper_arm.L", v3(0.23, 0.0, 1.44), v3(0.35, -0.02, 1.15), Some("spine"));
    let fa_l_bi = rig.add_bone(
        "forearm.L",
        v3(0.35, -0.02, 1.15),
        v3(0.38, -0.17, 0.96),
        Some("upper_arm.L"),
    );

    rig.add_bone("thigh.R", v3(-0.12, 0.0, 0.92), v3(-0.15, -0.03, 0.49), Some("pelvis"));
    rig.add_bone("shin.R", v3(-0.15, -0.03, 0.49), v3(-0.16, 0.01, 0.07), Some("thigh.R"));
    rig.add_bone("foot.R", v3(-0.16, 0.01, 0.07), v3(-0.17, -0.15, 0.02), Some("shin.R"));

    rig.add_bone("thigh.L", v3(0.12, 0.0, 0.92), v3(0.15, -0.03, 0.49), Some("pelvis"));
    rig.add_bone("shin.L", v3(0.15, -0.03, 0.49), v3(0.16, 0.01, 0.07), Some("thigh.L"));
    rig.add_bone("foot.L", v3(0.16, 0.01, 0.07), v3(0.17, -0.15, 0.02), Some("shin.L"));

    // 1. Pelvis, Belt, Buckle, Loincloth
    let mut bm_pel = RawMesh::new();
    bm_pel.add_ellipsoid(v3(0.0, 0.0, 0.95), v3(0.175, 0.105, 0.095), 14, 10, (0.0, 0.0, 0.0));
    bm_pel.add_ellipsoid(v3(-0.11, 0.0, 0.97), v3(0.075, 0.09, 0.085), 12, 8, (0.0, 0.0, 0.0));
    bm_pel.add_ellipsoid(v3(0.11, 0.0, 0.97), v3(0.075, 0.09, 0.085), 12, 8, (0.0, 0.0, 0.0));
    mb.add_part(bm_pel, m_bone, pel_bi, true);

    let mut bm_belt = RawMesh::new();
    bm_belt.add_cone(v3(0.0, 0.0, 1.00), 0.172, 0.146, 0.072, 18, (0.0, 0.0, 0.0));
    mb.add_part(bm_belt, m_leather, pel_bi, true);

    let mut bm_bck = RawMesh::new();
    bm_bck.add_box(v3(0.0, -0.185, 1.01), v3(0.085, 0.032, 0.085), (0.0, 0.0, 0.0));
    mb.add_part(bm_bck, m_bronze, pel_bi, false);

    let mut bm_cloth = RawMesh::new();
    bm_cloth.add_box(v3(0.0, -0.155, 0.74), v3(0.17, 0.025, 0.44), (0.14, 0.0, 0.0));
    bm_cloth.add_box(v3(-0.07, -0.14, 0.78), v3(0.09, 0.024, 0.34), (0.12, 0.0, 0.16));
    bm_cloth.add_box(v3(0.07, -0.14, 0.78), v3(0.09, 0.024, 0.34), (0.12, 0.0, -0.16));
    bm_cloth.add_box(v3(0.0, 0.145, 0.74), v3(0.19, 0.025, 0.42), (-0.14, 0.0, 0.0));
    mb.add_part(bm_cloth, m_cloth, pel_bi, true);

    // 2. Spine, Articulated Ribcage, Sternum, Clavicles
    let mut bm_torso = RawMesh::new();
    for i in 0..7 {
        let z = 1.05 + i as f32 * 0.072;
        bm_torso.add_ellipsoid(v3(0.0, 0.055, z), v3(0.044, 0.046, 0.034), 10, 7, (0.0, 0.0, 0.0));
        bm_torso.add_box(v3(0.0, 0.095, z), v3(0.022, 0.045, 0.022), (0.0, 0.0, 0.0));
    }
    for i in 0..6 {
        let t = i as f32 / 5.0;
        let z = 1.15 + i as f32 * 0.056;
        let rx = 0.15 + 0.055 * (t * PI * 0.85).sin();
        let ry = 0.115 + 0.025 * (t * PI).sin();
        for side in [-1.0f32, 1.0] {
            let mut pts = Vec::with_capacity(7);
            for s in 0..7 {
                let ang = -0.35 + (s as f32 / 6.0) * 2.55;
                pts.push(v3(
                    side * ang.sin() * rx,
                    ang.cos() * ry - 0.01,
                    z - 0.025 * (ang * 0.5).sin(),
                ));
            }
            for w in pts.windows(2) {
                bm_torso.add_limb_bone(w[0], w[1], 0.017, 0.015, 7);
            }
        }
    }
    bm_torso.add_box(v3(0.0, -0.115, 1.33), v3(0.068, 0.028, 0.24), (0.08, 0.0, 0.0));
    bm_torso.add_limb_bone(v3(-0.03, -0.10, 1.46), v3(-0.24, -0.01, 1.45), 0.020, 0.024, 8);
    bm_torso.add_limb_bone(v3(0.03, -0.10, 1.46), v3(0.24, -0.01, 1.45), 0.020, 0.024, 8);
    mb.add_part(bm_torso, m_bone, spine_bi, true);

    // Iron Pauldrons + Gorget + Tattered War-Cape
    let mut bm_armor = RawMesh::new();
    for side in [-1.0f32, 1.0] {
        bm_armor.add_ellipsoid(
            v3(side * 0.255, 0.0, 1.47),
            v3(0.115, 0.125, 0.095),
            14,
            10,
            (0.0, side * 0.32, 0.0),
        );
        bm_armor.add_ellipsoid(
            v3(side * 0.285, 0.0, 1.39),
            v3(0.095, 0.110, 0.060),
            12,
            8,
            (0.0, side * 0.45, 0.0),
        );
        bm_armor.add_cone(
            v3(side * 0.28, 0.0, 1.56),
            0.028,
            0.004,
            0.095,
            8,
            (0.0, side * 0.45, 0.0),
        );
    }
    bm_armor.add_cone(v3(0.0, -0.01, 1.48), 0.15, 0.11, 0.065, 16, (0.0, 0.0, 0.0));
    mb.add_part(bm_armor, m_iron, spine_bi, true);

    let mut bm_cape = RawMesh::new();
    bm_cape.add_box(v3(0.0, 0.145, 1.24), v3(0.34, 0.026, 0.48), (-0.16, 0.0, 0.0));
    bm_cape.add_box(v3(-0.09, 0.195, 0.92), v3(0.16, 0.022, 0.34), (-0.10, 0.0, 0.08));
    bm_cape.add_box(v3(0.08, 0.195, 0.89), v3(0.18, 0.022, 0.38), (-0.12, 0.0, -0.06));
    mb.add_part(bm_cape, m_cloth, spine_bi, true);

    // 3. Sculpted Skull + Sockets + Ember Eyes + Spangenhelm
    let mut bm_skull = RawMesh::new();
    bm_skull.add_ellipsoid(v3(0.0, 0.01, 1.715), v3(0.116, 0.138, 0.126), 18, 12, (0.0, 0.0, 0.0));
    bm_skull.add_ellipsoid(v3(0.0, -0.105, 1.710), v3(0.092, 0.036, 0.024), 12, 8, (0.0, 0.0, 0.0));
    for side in [-1.0f32, 1.0] {
        bm_skull.add_ellipsoid(
            v3(side * 0.068, -0.092, 1.648),
            v3(0.036, 0.038, 0.030),
            10,
            8,
            (0.0, 0.0, 0.0),
        );
    }
    bm_skull.add_box(v3(0.0, -0.098, 1.602), v3(0.082, 0.058, 0.044), (0.0, 0.0, 0.0));
    bm_skull.add_box(v3(0.0, -0.088, 1.548), v3(0.072, 0.066, 0.036), (0.10, 0.0, 0.0));
    for tx in [-0.028f32, -0.014, 0.0, 0.014, 0.028] {
        bm_skull.add_box(v3(tx, -0.126, 1.582), v3(0.010, 0.014, 0.022), (0.0, 0.0, 0.0));
    }
    bm_skull.add_limb_bone(v3(0.0, 0.02, 1.49), v3(0.0, 0.01, 1.61), 0.030, 0.032, 8);
    mb.add_part(bm_skull, m_bone, head_bi, true);

    let mut bm_sock = RawMesh::new();
    for side in [-1.0f32, 1.0] {
        bm_sock.add_ellipsoid(
            v3(side * 0.042, -0.118, 1.676),
            v3(0.030, 0.024, 0.027),
            10,
            8,
            (0.0, 0.0, 0.0),
        );
    }
    bm_sock.add_ellipsoid(v3(0.0, -0.128, 1.636), v3(0.015, 0.020, 0.024), 8, 6, (0.0, 0.0, 0.0));
    mb.add_part(bm_sock, m_dark, head_bi, true);

    let mut bm_eyes = RawMesh::new();
    for side in [-1.0f32, 1.0] {
        bm_eyes.add_ellipsoid(
            v3(side * 0.042, -0.135, 1.676),
            v3(0.013, 0.011, 0.011),
            8,
            6,
            (0.0, 0.0, 0.0),
        );
    }
    mb.add_part(bm_eyes, m_eye, head_bi, true);

    let mut bm_helm = RawMesh::new();
    bm_helm.add_ellipsoid(v3(0.0, 0.015, 1.765), v3(0.128, 0.148, 0.092), 18, 10, (0.0, 0.0, 0.0));
    bm_helm.add_cone(v3(0.0, 0.012, 1.742), 0.136, 0.130, 0.042, 18, (0.0, 0.0, 0.0));
    bm_helm.add_box(v3(0.0, -0.132, 1.702), v3(0.022, 0.024, 0.088), (0.0, 0.0, 0.0));
    bm_helm.add_box(v3(0.0, 0.015, 1.845), v3(0.022, 0.21, 0.036), (0.0, 0.0, 0.0));
    mb.add_part(bm_helm, m_iron, head_bi, true);

    // 4. Arms, Skeletal Hands, Iron Vambraces
    for (tag, ua_p0, ua_p1, fa_p1) in [
        ("R", v3(-0.23, 0.0, 1.44), v3(-0.36, -0.02, 1.15), v3(-0.42, -0.15, 0.92)),
        ("L", v3(0.23, 0.0, 1.44), v3(0.35, -0.02, 1.15), v3(0.38, -0.17, 0.96)),
    ] {
        let mut bm_ua = RawMesh::new();
        bm_ua.add_limb_bone(ua_p0, ua_p1, 0.026, 0.035, 10);
        mb.add_part(bm_ua, m_bone, rig.bone_idx(&format!("upper_arm.{tag}")), true);

        let fa_bi = rig.bone_idx(&format!("forearm.{tag}"));
        let mut bm_fa = RawMesh::new();
        bm_fa.add_limb_bone(ua_p1, fa_p1, 0.022, 0.030, 10);
        bm_fa.add_ellipsoid(
            fa_p1 + v3(0.0, -0.02, -0.02),
            v3(0.040, 0.045, 0.042),
            10,
            7,
            (0.0, 0.0, 0.0),
        );
        mb.add_part(bm_fa, m_bone, fa_bi, true);

        let mut bm_br = RawMesh::new();
        let mid_fa = ua_p1.lerp(fa_p1, 0.62);
        let rot = Mat3::rotation_between(Vec3::Z, (fa_p1 - ua_p1).normalized());
        bm_br.add_cone_mat(12, 0.046, 0.039, 0.13, Mat4::from_mat3_translation(rot, mid_fa));
        mb.add_part(bm_br, m_iron, fa_bi, true);
    }

    // 5. Right-Hand Broadsword
    let sword_base = Mat4::from_translation(v3(-0.42, -0.15, 0.92))
        .mul_mat4(Mat4::from_euler_xyz((deg(52.0), deg(-18.0), deg(14.0))));
    let mut bm_blade = RawMesh::new();
    bm_blade.add_cube_mat(
        sword_base
            .mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.54)))
            .mul_mat4(Mat4::from_scale(v3(0.072, 0.018, 0.84))),
    );
    bm_blade.add_cone_mat(
        4,
        0.050,
        0.002,
        0.18,
        sword_base
            .mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 1.04)))
            .mul_mat4(Mat4::from_scale(v3(1.0, 0.28, 1.0))),
    );
    mb.add_part(bm_blade, m_steel, wpn_r_bi, false);

    let mut bm_hilt = RawMesh::new();
    bm_hilt.add_cube_mat(
        sword_base
            .mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.11)))
            .mul_mat4(Mat4::from_scale(v3(0.26, 0.036, 0.036))),
    );
    bm_hilt.add_uvsphere_mat(
        10,
        8,
        0.038,
        sword_base.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, -0.14))),
    );
    mb.add_part(bm_hilt, m_bronze, wpn_r_bi, true);

    let mut bm_grip = RawMesh::new();
    bm_grip.add_cone_mat(
        10,
        0.022,
        0.024,
        0.22,
        sword_base.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, -0.015))),
    );
    mb.add_part(bm_grip, m_leather, wpn_r_bi, true);

    // 6. Left-Forearm Round Buckler Shield
    let shield_mat = Mat4::from_translation(v3(0.46, -0.18, 1.05))
        .mul_mat4(Mat4::from_euler_xyz((0.0, deg(82.0), deg(-22.0))));
    let mut bm_sw = RawMesh::new();
    bm_sw.add_cone_mat(20, 0.285, 0.285, 0.032, shield_mat);
    mb.add_part(bm_sw, m_wood, fa_l_bi, true);

    let mut bm_sr = RawMesh::new();
    bm_sr.add_cone_mat(
        20,
        0.312,
        0.312,
        0.026,
        shield_mat.mul_mat4(Mat4::from_translation(v3(0.0, 0.0, -0.004))),
    );
    bm_sr.add_uvsphere_mat(
        14,
        10,
        0.092,
        shield_mat
            .mul_mat4(Mat4::from_translation(v3(0.0, 0.0, 0.022)))
            .mul_mat4(Mat4::from_scale(v3(1.0, 1.0, 0.55))),
    );
    mb.add_part(bm_sr, m_iron, fa_l_bi, true);

    // 7. Legs, Greaves, Sabaton Boots
    for (tag, sx) in [("R", -1.0f32), ("L", 1.0)] {
        let hip = v3(sx * 0.12, 0.0, 0.92);
        let knee = v3(sx * 0.15, -0.03, 0.49);
        let ankle = v3(sx * 0.16, 0.01, 0.07);
        let toe = v3(sx * 0.17, -0.15, 0.025);

        let mut bm_th = RawMesh::new();
        bm_th.add_limb_bone(hip, knee, 0.032, 0.044, 10);
        mb.add_part(bm_th, m_bone, rig.bone_idx(&format!("thigh.{tag}")), true);

        let sh_bi = rig.bone_idx(&format!("shin.{tag}"));
        let mut bm_sh = RawMesh::new();
        bm_sh.add_limb_bone(knee, ankle, 0.026, 0.036, 10);
        mb.add_part(bm_sh, m_bone, sh_bi, true);

        let mut bm_gr = RawMesh::new();
        bm_gr.add_ellipsoid(
            knee + v3(0.0, -0.034, 0.0),
            v3(0.058, 0.050, 0.060),
            12,
            8,
            (0.0, 0.0, 0.0),
        );
        bm_gr.add_cone(v3(sx * 0.155, -0.012, 0.27), 0.048, 0.060, 0.29, 12, (0.0, 0.0, 0.0));
        mb.add_part(bm_gr, m_iron, sh_bi, true);

        let mut bm_ft = RawMesh::new();
        bm_ft.add_ellipsoid(
            ankle + v3(0.0, -0.04, -0.025),
            v3(0.058, 0.095, 0.048),
            12,
            8,
            (0.0, 0.0, 0.0),
        );
        bm_ft.add_ellipsoid(
            toe + v3(0.0, 0.02, 0.015),
            v3(0.048, 0.072, 0.036),
            12,
            8,
            (0.0, 0.0, 0.0),
        );
        mb.add_part(bm_ft, m_iron, rig.bone_idx(&format!("foot.{tag}")), true);
    }

    let clips = vec![
        rig.sample_clip("idle", 56, "pelvis", pose_idle),
        rig.sample_clip("walk", 24, "pelvis", pose_walk),
        rig.sample_clip("attack1", 24, "pelvis", pose_attack1),
        rig.sample_clip("cast", 24, "pelvis", pose_cast),
        rig.sample_clip("death", 24, "pelvis", pose_death),
    ];

    let primitives = mb.finalize(2.2);
    BuiltCharacter {
        mesh_name: "SkeletonMesh".to_string(),
        materials: mb.materials,
        primitives,
        bones: rig.to_export_bones(),
        clips,
    }
}

fn pose_idle(b: &mut PoseState, t: f32) {
    let w = (t * TAU).sin();
    let w2 = (t * TAU).cos();
    b.set_loc("pelvis", 0.0, 0.0, 0.0);
    b.set_rot("pelvis", deg(2.0), 0.0, deg(-8.0));
    b.set_rot("spine", deg(5.0 + 3.2 * w), deg(1.5 * w2), deg(8.0 + 2.5 * w2));
    b.set_rot("head", deg(-3.0 - 2.2 * w), deg(-w2), deg(2.0 + 9.0 * w2));
    b.set_rot("upper_arm.R", deg(-14.0 + 3.5 * w), deg(14.0 + 1.5 * w2), deg(-12.0));
    b.set_rot("forearm.R", deg(-28.0 - 4.0 * w), deg(-8.0), 0.0);
    b.set_rot("weapon.R", deg(-16.0 + 3.0 * w2), deg(-8.0), 0.0);
    b.set_rot("upper_arm.L", deg(-22.0 - 2.8 * w), deg(-10.0), deg(10.0));
    b.set_rot("forearm.L", deg(-32.0 + 3.2 * w), deg(10.0), deg(10.0));
    b.set_rot("thigh.R", deg(-8.0), deg(-5.0), 0.0);
    b.set_rot("shin.R", deg(12.0), 0.0, 0.0);
    b.set_rot("foot.R", deg(-4.0), 0.0, 0.0);
    b.set_rot("thigh.L", deg(6.0), deg(5.0), 0.0);
    b.set_rot("shin.L", deg(8.0), 0.0, 0.0);
    b.set_rot("foot.L", deg(-14.0), 0.0, 0.0);
}

fn pose_walk(b: &mut PoseState, t: f32) {
    let ph = t * TAU;
    let s = ph.sin();
    let c = ph.cos();
    b.set_loc("pelvis", 0.0, 0.0, -0.042 * s.abs());
    b.set_rot("pelvis", deg(5.0), deg(3.0 * s), deg(10.0 * s));
    b.set_rot("spine", deg(10.0 + 2.5 * c.abs()), deg(-3.0 * s), deg(-14.0 * s));
    b.set_rot("head", deg(-8.0), 0.0, deg(6.0 * s));

    let r_hip = -34.0 * s;
    let r_knee = (52.0 * (ph - 0.65).sin()).max(0.0) + 6.0;
    b.set_rot("thigh.R", deg(r_hip), 0.0, 0.0);
    b.set_rot("shin.R", deg(r_knee), 0.0, 0.0);
    b.set_rot("foot.R", deg(-0.35 * r_hip - 0.25 * r_knee), 0.0, 0.0);

    let l_hip = 34.0 * s;
    let l_knee = (52.0 * (ph + PI - 0.65).sin()).max(0.0) + 6.0;
    b.set_rot("thigh.L", deg(l_hip), 0.0, 0.0);
    b.set_rot("shin.L", deg(l_knee), 0.0, 0.0);
    b.set_rot("foot.L", deg(-0.35 * l_hip - 0.25 * l_knee), 0.0, 0.0);

    b.set_rot("upper_arm.R", deg(-10.0 + 22.0 * s), deg(14.0), deg(-10.0));
    b.set_rot("forearm.R", deg(-24.0 + 10.0 * c), deg(-6.0), 0.0);
    b.set_rot("weapon.R", deg(-12.0 + 6.0 * s), deg(-6.0), 0.0);
    b.set_rot("upper_arm.L", deg(-20.0 - 18.0 * s), deg(-8.0), deg(8.0));
    b.set_rot("forearm.L", deg(-32.0 - 8.0 * c), deg(8.0), deg(10.0));
}

fn pose_attack1(b: &mut PoseState, t: f32) {
    let (twist, lean, arm_x, arm_y, fore_x, wpn_x, sh_x, step_l) = if t < 0.34 {
        let u = t / 0.34;
        let e = u * u * (3.0 - 2.0 * u);
        (
            -46.0 * e,
            -12.0 * e,
            -22.0 - 118.0 * e,
            -10.0 - 26.0 * e,
            -38.0 - 18.0 * e,
            10.0 - 28.0 * e,
            -28.0 + 18.0 * e,
            -14.0 * e,
        )
    } else if t < 0.62 {
        let u = (t - 0.34) / 0.28;
        let e = 1.0 - (1.0 - u).powi(3);
        (
            -46.0 + 96.0 * e,
            -12.0 + 34.0 * e,
            -140.0 + 148.0 * e,
            -36.0 + 62.0 * e,
            -56.0 + 44.0 * e,
            -18.0 + 66.0 * e,
            -10.0 - 38.0 * e,
            -14.0 + 34.0 * e,
        )
    } else {
        let u = (t - 0.62) / 0.38;
        let e = u * u * (3.0 - 2.0 * u);
        (
            50.0 * (1.0 - e),
            22.0 * (1.0 - e) + 6.0 * e,
            8.0 * (1.0 - e) - 22.0 * e,
            26.0 * (1.0 - e) - 10.0 * e,
            -12.0 * (1.0 - e) - 38.0 * e,
            48.0 * (1.0 - e) + 10.0 * e,
            -48.0 * (1.0 - e) - 28.0 * e,
            20.0 * (1.0 - e),
        )
    };
    b.set_loc("pelvis", 0.0, -0.05 * (t * PI).sin(), -0.04 * (t * PI).sin());
    b.set_rot("pelvis", deg(4.0 + lean * 0.25), 0.0, deg(twist * 0.4));
    b.set_rot("spine", deg(lean), 0.0, deg(twist * 0.65));
    b.set_rot("head", deg(-lean * 0.4), 0.0, deg(-twist * 0.45));
    b.set_rot("upper_arm.R", deg(arm_x), deg(arm_y), deg(14.0));
    b.set_rot("forearm.R", deg(fore_x), 0.0, 0.0);
    b.set_rot("weapon.R", deg(wpn_x), 0.0, 0.0);
    b.set_rot("upper_arm.L", deg(sh_x), deg(18.0), deg(-18.0));
    b.set_rot("forearm.L", deg(-44.0), deg(16.0), deg(20.0));
    b.set_rot("thigh.L", deg(-step_l), deg(5.0), 0.0);
    b.set_rot("shin.L", deg((step_l * 1.4).max(6.0)), 0.0, 0.0);
    b.set_rot("thigh.R", deg(step_l * 0.7), deg(-5.0), 0.0);
    b.set_rot("shin.R", deg(12.0), 0.0, 0.0);
}

fn pose_cast(b: &mut PoseState, t: f32) {
    let (lean, arm_x, sh_x, spread) = if t < 0.50 {
        let u = t / 0.50;
        let e = u * u * (3.0 - 2.0 * u);
        (-16.0 * e, -24.0 - 96.0 * e, -28.0 - 82.0 * e, 28.0 * e)
    } else if t < 0.75 {
        let u = (t - 0.50) / 0.25;
        let e = 1.0 - (1.0 - u).powi(3);
        (-16.0 + 36.0 * e, -120.0 + 50.0 * e, -110.0 + 35.0 * e, 28.0 * (1.0 - e))
    } else {
        let u = (t - 0.75) / 0.25;
        let e = u * u * (3.0 - 2.0 * u);
        (
            20.0 * (1.0 - e) + 6.0 * e,
            -70.0 * (1.0 - e) - 22.0 * e,
            -75.0 * (1.0 - e) - 28.0 * e,
            0.0,
        )
    };
    b.set_loc("pelvis", 0.0, 0.0, -0.015 * (t * PI).sin());
    b.set_rot("spine", deg(lean), 0.0, 0.0);
    b.set_rot("head", deg(lean * 0.6), 0.0, 0.0);
    b.set_rot("upper_arm.R", deg(arm_x), deg(-12.0 - spread), deg(12.0));
    b.set_rot("forearm.R", deg(-24.0), 0.0, 0.0);
    b.set_rot("weapon.R", deg(25.0), 0.0, 0.0);
    b.set_rot("upper_arm.L", deg(sh_x), deg(12.0 + spread), deg(-12.0));
    b.set_rot("forearm.L", deg(-26.0), deg(10.0), deg(12.0));
    b.set_rot("thigh.R", deg(-10.0), deg(-5.0), 0.0);
    b.set_rot("shin.R", deg(14.0), 0.0, 0.0);
    b.set_rot("thigh.L", deg(8.0), deg(5.0), 0.0);
    b.set_rot("shin.L", deg(10.0), 0.0, 0.0);
}

fn pose_death(b: &mut PoseState, t: f32) {
    let (drop_z, pelvis_x, spine_x, knee, arm_r, arm_l) = if t < 0.35 {
        let u = t / 0.35;
        let e = u * u * (3.0 - 2.0 * u);
        (-0.22 * e, -22.0 * e, -18.0 * e, 10.0 + 55.0 * e, -20.0 - 45.0 * e, -25.0 - 40.0 * e)
    } else {
        let u = ((t - 0.35) / 0.55).min(1.0);
        let e = 1.0 - (1.0 - u).powi(2);
        (
            -0.22 - 0.62 * e,
            -22.0 - 66.0 * e,
            -18.0 + 14.0 * e,
            65.0 * (1.0 - 0.72 * e),
            -65.0 + 45.0 * e,
            -65.0 + 50.0 * e,
        )
    };
    b.set_loc("pelvis", 0.0, 0.38 * t, drop_z);
    b.set_rot("pelvis", deg(pelvis_x), deg(12.0 * t), deg(18.0 * t));
    b.set_rot("spine", deg(spine_x), deg(-8.0 * t), 0.0);
    b.set_rot("head", deg(-18.0 * t), deg(22.0 * t), deg(-16.0 * t));
    b.set_rot("upper_arm.R", deg(arm_r), deg(-38.0 * t), deg(24.0 * t));
    b.set_rot("forearm.R", deg(-18.0), 0.0, 0.0);
    b.set_rot("weapon.R", deg(35.0 * t), deg(25.0 * t), 0.0);
    b.set_rot("upper_arm.L", deg(arm_l), deg(42.0 * t), deg(-24.0 * t));
    b.set_rot("forearm.L", deg(-22.0), deg(12.0), deg(15.0));
    b.set_rot("thigh.R", deg(-18.0 * t), deg(-10.0 * t), 0.0);
    b.set_rot("shin.R", deg(knee), 0.0, 0.0);
    b.set_rot("thigh.L", deg(-10.0 * t), deg(14.0 * t), 0.0);
    b.set_rot("shin.L", deg(knee * 0.85), 0.0, 0.0);
}
