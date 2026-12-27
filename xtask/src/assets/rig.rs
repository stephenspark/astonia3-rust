//! Skeletal rig & animation clip builder matching Blender's exact bone-space math.

use std::collections::HashMap;

use super::glb::{AnimTrack, ExportAnimClip, ExportBone};
use super::math::{zup_to_gltf, Mat3, Mat4, Quat, Vec3};

pub struct RigBoneDef {
    pub name: String,
    pub head: Vec3,
    pub parent: Option<usize>,
    /// Rest orientation in Blender Z-up armature space (`vec_roll_to_mat3(nor, 0)`).
    pub r_arm: Mat3,
    /// Rest local rotation in glTF Y-up space.
    pub rest_r_local: Mat3,
    /// Rest local translation in glTF Y-up space.
    pub rest_t_local: Vec3,
    /// Inverse bind matrix in glTF Y-up space.
    pub ibm: Mat4,
}

pub struct RigBuilder {
    bones: Vec<RigBoneDef>,
    by_name: HashMap<String, usize>,
}

impl RigBuilder {
    pub fn new() -> Self {
        Self { bones: Vec::new(), by_name: HashMap::new() }
    }

    pub fn add_bone(&mut self, name: &str, head: Vec3, tail: Vec3, parent: Option<&str>) -> usize {
        let parent_idx = parent
            .map(|p| *self.by_name.get(p).unwrap_or_else(|| panic!("missing parent bone {p}")));
        let dir = (tail - head).normalized();
        let r_arm = Mat3::blender_vec_roll_zero(dir);

        // Global rest transform in glTF Y-up space:
        // R_global_gltf = ZUP_TO_GLTF * r_arm, T_global_gltf = zup_to_gltf(head).
        let r_global_gltf = Mat3::ZUP_TO_GLTF.mul_mat3(r_arm);
        let t_global_gltf = zup_to_gltf(head);
        let ibm = Mat4::inverse_rigid(r_global_gltf, t_global_gltf);

        let (rest_r_local, rest_t_local) = if let Some(pi) = parent_idx {
            let p = &self.bones[pi];
            // ZUP_TO_GLTF cancels out in relative parent->child transform!
            let p_inv_r = p.r_arm.transpose();
            (p_inv_r.mul_mat3(r_arm), p_inv_r.mul_vec3(head - p.head))
        } else {
            (r_global_gltf, t_global_gltf)
        };

        let idx = self.bones.len();
        self.bones.push(RigBoneDef {
            name: name.to_string(),
            head,
            parent: parent_idx,
            r_arm,
            rest_r_local,
            rest_t_local,
            ibm,
        });
        self.by_name.insert(name.to_string(), idx);
        idx
    }

    pub fn bone_idx(&self, name: &str) -> usize {
        *self.by_name.get(name).unwrap_or_else(|| panic!("unknown bone '{name}'"))
    }

    pub fn to_export_bones(&self) -> Vec<ExportBone> {
        self.bones
            .iter()
            .map(|b| ExportBone {
                name: b.name.clone(),
                parent: b.parent,
                rest_t: b.rest_t_local,
                rest_r: Quat::from_mat3(b.rest_r_local),
                ibm: b.ibm,
            })
            .collect()
    }

    /// Sample an animation clip at 24 FPS (matching Blender's `scene.render.fps = 24`).
    pub fn sample_clip<F>(
        &self,
        name: &str,
        frame_count: usize,
        root_bone: &str,
        mut pose_fn: F,
    ) -> ExportAnimClip
    where
        F: FnMut(&mut PoseState, f32),
    {
        let fps = 24.0f32;
        let root_idx = self.bone_idx(root_bone);
        let n_keys = frame_count + 1;
        let times: Vec<f32> = (0..n_keys).map(|i| (i as f32) / fps).collect();

        let mut rots_per_bone: Vec<Vec<[f32; 4]>> =
            vec![Vec::with_capacity(n_keys); self.bones.len()];
        let mut root_trans: Vec<[f32; 3]> = Vec::with_capacity(n_keys);

        let mut state = PoseState::new(&self.by_name, self.bones.len());
        for i in 0..n_keys {
            let t = (i as f32) / (frame_count as f32);
            state.clear();
            pose_fn(&mut state, t);

            for (bi, b) in self.bones.iter().enumerate() {
                let euler = state.rotations[bi];
                let q_rest = Quat::from_mat3(b.rest_r_local);
                let q_pose = Quat::from_euler_xyz(euler);
                let mut q_final = q_rest.mul(q_pose).normalized();
                // Keep quaternion sign continuous with previous keyframe for clean SLERP!
                if let Some(prev) = rots_per_bone[bi].last() {
                    let dot = prev[0] * q_final.x
                        + prev[1] * q_final.y
                        + prev[2] * q_final.z
                        + prev[3] * q_final.w;
                    if dot < 0.0 {
                        q_final = Quat::new(-q_final.x, -q_final.y, -q_final.z, -q_final.w);
                    }
                }
                rots_per_bone[bi].push(q_final.to_array());

                if bi == root_idx {
                    let loc = state.locations[bi];
                    let t_final = b.rest_t_local + b.rest_r_local.mul_vec3(loc);
                    root_trans.push(t_final.to_array());
                }
            }
        }

        let mut tracks = Vec::with_capacity(self.bones.len());
        for (bi, rots) in rots_per_bone.into_iter().enumerate() {
            tracks.push(AnimTrack {
                bone_idx: bi,
                times: times.clone(),
                translations: if bi == root_idx { Some(root_trans.clone()) } else { None },
                rotations: Some(rots),
            });
        }
        ExportAnimClip { name: name.to_string(), tracks }
    }
}

pub struct PoseState<'a> {
    by_name: &'a HashMap<String, usize>,
    locations: Vec<Vec3>,
    rotations: Vec<(f32, f32, f32)>,
}

impl<'a> PoseState<'a> {
    fn new(by_name: &'a HashMap<String, usize>, count: usize) -> Self {
        Self {
            by_name,
            locations: vec![Vec3::ZERO; count],
            rotations: vec![(0.0, 0.0, 0.0); count],
        }
    }

    fn clear(&mut self) {
        self.locations.fill(Vec3::ZERO);
        self.rotations.fill((0.0, 0.0, 0.0));
    }

    #[inline]
    pub fn set_loc(&mut self, bone: &str, x: f32, y: f32, z: f32) {
        if let Some(&idx) = self.by_name.get(bone) {
            self.locations[idx] = Vec3::new(x, y, z);
        }
    }

    #[inline]
    pub fn set_rot(&mut self, bone: &str, rx: f32, ry: f32, rz: f32) {
        if let Some(&idx) = self.by_name.get(bone) {
            self.rotations[idx] = (rx, ry, rz);
        }
    }
}
