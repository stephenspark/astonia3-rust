//! Real-time glTF 2.0 (`.glb`) 3D skeletal character loader, animation evaluator,
//! cross-fade blender, and smooth per-entity yaw tracker for Astonia 3's `wgpu` renderer.
//!
//! Character models live on disk at:
//! ```text
//! assets/models/chars/<archetype>/model.glb
//! ```
//! Any archetype with a `.glb` renders in real-time 3D at native monitor refresh rate
//! (60 / 120 / 144 / 240+ FPS) with GPU skeletal skinning and PBR shading, automatically
//! falling back to HD sprite sheets (`assets/gfx_hd/chars/<nr>/`) or legacy `.pak`.

use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use bytemuck::{Pod, Zeroable};

/// Maximum GPU bone matrices per character instance (matches WGSL `MAX_JOINTS_PER_CHAR`).
pub const MAX_JOINTS_PER_CHAR: usize = 64;

/// GPU vertex format for real-time 3D skinned meshes (`vs_mesh3d` / `fs_mesh3d`).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Mesh3DVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub joints: [u32; 4],
    pub weights: [f32; 4],
    pub color: [f32; 4],
}

impl Mesh3DVertex {
    pub const ATTRS: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x2,
        3 => Uint32x4,
        4 => Float32x4,
        5 => Float32x4,
    ];

    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Mesh3DVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRS,
        }
    }
}

/// Per-submesh PBR material properties uploaded as a uniform or pushed per primitive.
#[derive(Clone, Debug)]
pub struct Mesh3DMaterial {
    pub base_color: [f32; 4],
    pub emissive: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    /// Optional Astonia dye channel (`0`=none, `1`=c1 primary, `2`=c2 secondary, `3`=c3 hair/cloak).
    pub dye_channel: u8,
    /// Optional embedded PNG albedo texture index inside the owning `Model3DAsset::textures`.
    pub albedo_tex: Option<usize>,
}

/// A single indexed draw primitive sharing the model's vertex & index buffers.
#[derive(Clone, Debug)]
pub struct Mesh3DPrimitive {
    pub first_index: u32,
    pub index_count: u32,
    pub material: Mesh3DMaterial,
}

/// Decoded RGBA8 embedded texture from a `.glb` file.
#[derive(Clone, Debug)]
pub struct EmbeddedTexture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// TRS (Translation, Rotation quaternion `[x,y,z,w]`, Scale) local node transform.
#[derive(Copy, Clone, Debug)]
pub struct NodeTrs {
    pub t: [f32; 3],
    pub r: [f32; 4],
    pub s: [f32; 3],
}

impl Default for NodeTrs {
    fn default() -> Self {
        Self { t: [0.0, 0.0, 0.0], r: [0.0, 0.0, 0.0, 1.0], s: [1.0, 1.0, 1.0] }
    }
}

#[derive(Clone, Debug)]
pub struct SkeletonNode {
    pub parent: Option<usize>,
    pub rest: NodeTrs,
}

#[derive(Clone, Debug)]
pub struct AnimChannelTrack {
    pub node: usize,
    pub t_times: Vec<f32>,
    pub t_vals: Vec<[f32; 3]>,
    pub r_times: Vec<f32>,
    pub r_vals: Vec<[f32; 4]>,
    pub s_times: Vec<f32>,
    pub s_vals: Vec<[f32; 3]>,
}

#[derive(Clone, Debug)]
pub struct AnimClip {
    pub name: String,
    pub duration: f32,
    pub tracks: Vec<AnimChannelTrack>,
}

/// Fully parsed CPU-side 3D character asset loaded from a `.glb` file.
#[derive(Clone, Debug)]
pub struct Model3DAsset {
    pub archetype: i32,
    pub vertices: Vec<Mesh3DVertex>,
    pub indices: Vec<u32>,
    pub primitives: Vec<Mesh3DPrimitive>,
    pub textures: Vec<EmbeddedTexture>,
    pub nodes: Vec<SkeletonNode>,
    /// Topological evaluation order (parents before children).
    pub topo_order: Vec<usize>,
    /// Joint palette entries: `(node_idx, inverse_bind_matrix)` up to `MAX_JOINTS_PER_CHAR`.
    pub joints: Vec<(usize, Mat4)>,
    pub clips: Vec<AnimClip>,
    /// Maps canonical Astonia action names (`idle`, `walk`, `attack1`, `cast`, `death`) -> clip index.
    pub clip_map: HashMap<String, usize>,
    /// Coordinate + grounding + height-normalization matrix (glTF `+Y up` -> Astonia `+Z up, -Y front`, feet at `Z = 0`).
    pub root_fix: Mat4,
    /// Optional right-hand (`weapon.R` / `forearm.R`) and left-hand (`weapon.L` / `forearm.L`) bone node indices.
    pub socket_r: Option<usize>,
    pub socket_l: Option<usize>,
    /// Logical Astonia pixels per 3D meter (`display_h / ortho_scale`, default ~32.3 px/m).
    pub px_per_meter: f32,
}

/// Column-major 4×4 matrix (`m[col][row]`), byte-compatible with WGSL `mat4x4<f32>`.
pub type Mat4 = [[f32; 4]; 4];

pub const MAT4_IDENTITY: Mat4 =
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

#[inline]
pub fn mat4_mul(a: Mat4, b: Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            out[c][r] =
                a[0][r] * b[c][0] + a[1][r] * b[c][1] + a[2][r] * b[c][2] + a[3][r] * b[c][3];
        }
    }
    out
}

#[inline]
pub fn mat4_transform_point(m: Mat4, p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[1][0] * p[1] + m[2][0] * p[2] + m[3][0],
        m[0][1] * p[0] + m[1][1] * p[1] + m[2][1] * p[2] + m[3][1],
        m[0][2] * p[0] + m[1][2] * p[1] + m[2][2] * p[2] + m[3][2],
    ]
}

#[inline]
pub fn quat_normalize(q: [f32; 4]) -> [f32; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len > 1e-8 {
        [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

#[inline]
pub fn quat_slerp(a: [f32; 4], mut b: [f32; 4], t: f32) -> [f32; 4] {
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        dot = -dot;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    if dot > 0.9995 {
        return quat_normalize([
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
            a[3] + (b[3] - a[3]) * t,
        ]);
    }
    let theta_0 = dot.clamp(-1.0, 1.0).acos();
    let sin_0 = theta_0.sin();
    let s0 = ((1.0 - t) * theta_0).sin() / sin_0;
    let s1 = (t * theta_0).sin() / sin_0;
    quat_normalize([
        a[0] * s0 + b[0] * s1,
        a[1] * s0 + b[1] * s1,
        a[2] * s0 + b[2] * s1,
        a[3] * s0 + b[3] * s1,
    ])
}

#[inline]
pub fn trs_to_mat4(trs: NodeTrs) -> Mat4 {
    let [x, y, z, w] = quat_normalize(trs.r);
    let [sx, sy, sz] = trs.s;
    let [tx, ty, tz] = trs.t;

    let xx = x * x;
    let yy = y * y;
    let zz = z * z;
    let xy = x * y;
    let xz = x * z;
    let yz = y * z;
    let wx = w * x;
    let wy = w * y;
    let wz = w * z;

    [
        [(1.0 - 2.0 * (yy + zz)) * sx, (2.0 * (xy + wz)) * sx, (2.0 * (xz - wy)) * sx, 0.0],
        [(2.0 * (xy - wz)) * sy, (1.0 - 2.0 * (xx + zz)) * sy, (2.0 * (yz + wx)) * sy, 0.0],
        [(2.0 * (xz + wy)) * sz, (2.0 * (yz - wx)) * sz, (1.0 - 2.0 * (xx + yy)) * sz, 0.0],
        [tx, ty, tz, 1.0],
    ]
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Convert glTF 2.0 (`+Y` up, `+Z` front) to Astonia canonical space (`+Z` up, `-Y` front).
pub const GLTF_TO_ASTONIA: Mat4 =
    [[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, -1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// Exact Astonia 3 `zdir` (0..7) -> yaw radians around `+Z` (matching `DIRXADD`/`DIRYADD`).
#[inline]
pub fn zdir_to_yaw(zdir: i32) -> f32 {
    ((1 - zdir.clamp(0, 7)) as f32) * (PI * 0.25)
}

/// Shortest signed angular delta `target - current` in `(-PI, PI]`.
#[inline]
pub fn angle_diff(current: f32, target: f32) -> f32 {
    let mut d = (target - current) % TAU;
    if d > PI {
        d -= TAU;
    } else if d < -PI {
        d += TAU;
    }
    d
}

/// Load a self-contained `.glb` character model from disk.
pub fn load_glb_file(archetype: i32, path: &Path) -> Result<Model3DAsset, String> {
    let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    load_glb_bytes(archetype, &bytes)
}

/// Load a standalone rigid `.glb` weapon/shield/torch prop authored in local hand-socket space
/// (keeps origin at `(0,0,0)` with zero grounding offset so it locks directly onto `weapon.R`/`weapon.L`).
pub fn load_item_glb_file(equip_kind: u8, path: &Path) -> Result<Model3DAsset, String> {
    let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let mut asset = load_glb_bytes(equip_kind as i32, &bytes)?;
    asset.root_fix = MAT4_IDENTITY;
    Ok(asset)
}

/// Parse a `.glb` byte buffer into a GPU-ready `Model3DAsset`.
pub fn load_glb_bytes(archetype: i32, bytes: &[u8]) -> Result<Model3DAsset, String> {
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| format!("gltf parse: {e}"))?;
    let blob = gltf.blob.as_deref().ok_or("GLB missing embedded binary chunk")?;
    let doc = &gltf.document;

    // 1. Decode embedded PNG textures (if any)
    let mut textures = Vec::new();
    let mut image_to_tex: HashMap<usize, usize> = HashMap::new();
    for img in doc.images() {
        if let gltf::image::Source::View { view, .. } = img.source() {
            let start = view.offset();
            let end = start + view.length();
            if end <= blob.len() {
                if let Some(decoded) = decode_png_bytes(&blob[start..end]) {
                    let idx = textures.len();
                    textures.push(decoded);
                    image_to_tex.insert(img.index(), idx);
                }
            }
        }
    }

    // 2. Build node hierarchy, detect hand equipment sockets, & build topological order
    let node_count = doc.nodes().len();
    let mut nodes: Vec<SkeletonNode> = Vec::with_capacity(node_count);
    let mut socket_r: Option<usize> = None;
    let mut socket_l: Option<usize> = None;
    let mut fallback_r: Option<usize> = None;
    let mut fallback_l: Option<usize> = None;
    for node in doc.nodes() {
        let (t, r, s) = node.transform().decomposed();
        if let Some(name) = node.name() {
            let low = name.to_ascii_lowercase();
            if low == "weapon.r" || low == "hand.r" || low == "mixamorig:righthand" {
                socket_r = Some(node.index());
            } else if low == "weapon.l" || low == "hand.l" || low == "mixamorig:lefthand" {
                socket_l = Some(node.index());
            } else if low == "forearm.r" {
                fallback_r = Some(node.index());
            } else if low == "forearm.l" {
                fallback_l = Some(node.index());
            }
        }
        nodes.push(SkeletonNode { parent: None, rest: NodeTrs { t, r, s } });
    }
    let socket_r = socket_r.or(fallback_r);
    let socket_l = socket_l.or(fallback_l);
    for node in doc.nodes() {
        let p = node.index();
        for child in node.children() {
            if let Some(slot) = nodes.get_mut(child.index()) {
                slot.parent = Some(p);
            }
        }
    }
    let topo_order = build_topo_order(&nodes);

    // 3. Collect primary skin joints + inverse bind matrices
    let mut joints: Vec<(usize, Mat4)> = Vec::new();
    let mut skin_joint_remap: HashMap<(usize, usize), u32> = HashMap::new();
    for skin in doc.skins() {
        let reader = skin.reader(|_| Some(blob));
        let ibms: Vec<Mat4> = reader
            .read_inverse_bind_matrices()
            .map(|it| it.collect())
            .unwrap_or_else(|| vec![MAT4_IDENTITY; skin.joints().len()]);
        for (local_j, joint_node) in skin.joints().enumerate() {
            let ibm = ibms.get(local_j).copied().unwrap_or(MAT4_IDENTITY);
            let global_j = if let Some(pos) =
                joints.iter().position(|(ni, m)| *ni == joint_node.index() && *m == ibm)
            {
                pos as u32
            } else if joints.len() < MAX_JOINTS_PER_CHAR {
                let idx = joints.len() as u32;
                joints.push((joint_node.index(), ibm));
                idx
            } else {
                0
            };
            skin_joint_remap.insert((skin.index(), local_j), global_j);
        }
    }
    if joints.is_empty() && !nodes.is_empty() {
        joints.push((0, MAT4_IDENTITY));
    }

    // 4. Extract all mesh primitives (skinned or rigid-attached to owning node)
    let mut vertices: Vec<Mesh3DVertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut primitives: Vec<Mesh3DPrimitive> = Vec::new();

    for node in doc.nodes() {
        let Some(mesh) = node.mesh() else {
            continue;
        };
        let skin_opt = node.skin().map(|s| s.index());
        // Rigid fallback joint if mesh has no skin
        let rigid_joint = if skin_opt.is_none() {
            if let Some(pos) =
                joints.iter().position(|(ni, m)| *ni == node.index() && *m == MAT4_IDENTITY)
            {
                pos as u32
            } else if joints.len() < MAX_JOINTS_PER_CHAR {
                let idx = joints.len() as u32;
                joints.push((node.index(), MAT4_IDENTITY));
                idx
            } else {
                0
            }
        } else {
            0
        };

        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = prim.reader(|_| Some(blob));
            let Some(pos_it) = reader.read_positions() else {
                continue;
            };
            let positions: Vec<[f32; 3]> = pos_it.collect();
            let vcount = positions.len();
            if vcount == 0 {
                continue;
            }
            let normals: Vec<[f32; 3]> = reader
                .read_normals()
                .map(|it| it.collect())
                .unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; vcount]);
            let uvs: Vec<[f32; 2]> = reader
                .read_tex_coords(0)
                .map(|tc| tc.into_f32().collect())
                .unwrap_or_else(|| vec![[0.0, 0.0]; vcount]);
            let colors: Vec<[f32; 4]> = reader
                .read_colors(0)
                .map(|c| c.into_rgba_f32().collect())
                .unwrap_or_else(|| vec![[1.0, 1.0, 1.0, 1.0]; vcount]);
            let raw_joints: Vec<[u16; 4]> = reader
                .read_joints(0)
                .map(|j| j.into_u16().collect())
                .unwrap_or_else(|| vec![[0, 0, 0, 0]; vcount]);
            let raw_weights: Vec<[f32; 4]> = reader
                .read_weights(0)
                .map(|w| w.into_f32().collect())
                .unwrap_or_else(|| vec![[1.0, 0.0, 0.0, 0.0]; vcount]);

            let base_vert = vertices.len() as u32;
            for (i, &pos) in positions.iter().enumerate() {
                let (j4, w4) = if let Some(sidx) = skin_opt {
                    let rj = raw_joints.get(i).copied().unwrap_or([0; 4]);
                    let rw = raw_weights.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 0.0]);
                    let sum = (rw[0] + rw[1] + rw[2] + rw[3]).max(1e-6);
                    let map_j = |lj: u16| -> u32 {
                        *skin_joint_remap.get(&(sidx, lj as usize)).unwrap_or(&0)
                    };
                    (
                        [map_j(rj[0]), map_j(rj[1]), map_j(rj[2]), map_j(rj[3])],
                        [rw[0] / sum, rw[1] / sum, rw[2] / sum, rw[3] / sum],
                    )
                } else {
                    ([rigid_joint, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])
                };

                vertices.push(Mesh3DVertex {
                    pos,
                    normal: normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]),
                    uv: uvs.get(i).copied().unwrap_or([0.0, 0.0]),
                    joints: j4,
                    weights: w4,
                    color: colors.get(i).copied().unwrap_or([1.0, 1.0, 1.0, 1.0]),
                });
            }

            let first_index = indices.len() as u32;
            if let Some(ind_reader) = reader.read_indices() {
                for idx in ind_reader.into_u32() {
                    indices.push(base_vert + idx);
                }
            } else {
                for i in 0..(vcount as u32) {
                    indices.push(base_vert + i);
                }
            }
            let index_count = (indices.len() as u32) - first_index;
            if index_count == 0 {
                continue;
            }

            let mat = prim.material();
            let pbr = mat.pbr_metallic_roughness();
            let albedo_tex = pbr
                .base_color_texture()
                .and_then(|info| image_to_tex.get(&info.texture().source().index()).copied());
            let mut emissive = mat.emissive_factor();
            if let Some(strength) = mat.emissive_strength() {
                emissive = [emissive[0] * strength, emissive[1] * strength, emissive[2] * strength];
            }
            let mat_name = mat.name().unwrap_or("");
            let dye_channel = if mat_name.contains("_dye1") {
                1
            } else if mat_name.contains("_dye2") {
                2
            } else if mat_name.contains("_dye3") {
                3
            } else {
                0
            };
            primitives.push(Mesh3DPrimitive {
                first_index,
                index_count,
                material: Mesh3DMaterial {
                    base_color: pbr.base_color_factor(),
                    emissive,
                    metallic: pbr.metallic_factor(),
                    roughness: pbr.roughness_factor().clamp(0.08, 1.0),
                    dye_channel,
                    albedo_tex,
                },
            });
        }
    }

    if primitives.is_empty() {
        return Err("GLB contained no renderable triangle primitives".to_string());
    }

    // 5. Extract skeletal animations
    let mut clips = Vec::new();
    for anim in doc.animations() {
        let mut by_node: HashMap<usize, AnimChannelTrack> = HashMap::new();
        let mut duration = 0.0f32;
        for ch in anim.channels() {
            let target_node = ch.target().node().index();
            let reader = ch.reader(|_| Some(blob));
            let Some(times_it) = reader.read_inputs() else {
                continue;
            };
            let times: Vec<f32> = times_it.collect();
            if let Some(&last_t) = times.last() {
                duration = duration.max(last_t);
            }
            let Some(outputs) = reader.read_outputs() else {
                continue;
            };
            let track = by_node.entry(target_node).or_insert_with(|| AnimChannelTrack {
                node: target_node,
                t_times: Vec::new(),
                t_vals: Vec::new(),
                r_times: Vec::new(),
                r_vals: Vec::new(),
                s_times: Vec::new(),
                s_vals: Vec::new(),
            });
            match outputs {
                gltf::animation::util::ReadOutputs::Translations(it) => {
                    track.t_times = times;
                    track.t_vals = it.collect();
                }
                gltf::animation::util::ReadOutputs::Rotations(it) => {
                    track.r_times = times;
                    track.r_vals = it.into_f32().map(quat_normalize).collect();
                }
                gltf::animation::util::ReadOutputs::Scales(it) => {
                    track.s_times = times;
                    track.s_vals = it.collect();
                }
                gltf::animation::util::ReadOutputs::MorphTargetWeights(_) => {}
            }
        }
        let name = anim.name().unwrap_or("clip").to_string();
        clips.push(AnimClip {
            name,
            duration: duration.max(0.001),
            tracks: by_node.into_values().collect(),
        });
    }
    let clip_map = build_clip_map(&clips);

    // 6. Compute rest-pose bounds in Astonia canonical space (+Z up) to auto-ground feet to Z=0
    //    and normalize arbitrary external models to ~1.85m humanoid height.
    let mut asset = Model3DAsset {
        archetype,
        vertices,
        indices,
        primitives,
        textures,
        nodes,
        topo_order,
        joints,
        clips,
        clip_map,
        root_fix: GLTF_TO_ASTONIA,
        socket_r,
        socket_l,
        px_per_meter: 32.3,
    };
    asset.root_fix = compute_grounded_root_fix(&asset, 1.85);
    Ok(asset)
}

fn build_topo_order(nodes: &[SkeletonNode]) -> Vec<usize> {
    let mut visited = vec![false; nodes.len()];
    let mut order = Vec::with_capacity(nodes.len());
    fn visit(i: usize, nodes: &[SkeletonNode], visited: &mut [bool], order: &mut Vec<usize>) {
        if visited[i] {
            return;
        }
        visited[i] = true;
        if let Some(p) = nodes[i].parent {
            if p < nodes.len() {
                visit(p, nodes, visited, order);
            }
        }
        order.push(i);
    }
    for i in 0..nodes.len() {
        visit(i, nodes, &mut visited, &mut order);
    }
    order
}

fn build_clip_map(clips: &[AnimClip]) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    let synonyms: &[(&str, &[&str])] = &[
        ("idle", &["idle", "stand", "breath"]),
        ("walk", &["walk", "run", "march", "move"]),
        ("attack1", &["attack1", "attack", "slash", "swing", "strike", "melee"]),
        ("attack2", &["attack2", "cleave", "heavy"]),
        ("attack3", &["attack3", "stab", "thrust"]),
        ("cast", &["cast", "spell", "magic"]),
        ("death", &["death", "die", "fall"]),
        ("use", &["use", "interact", "take"]),
    ];
    for &(canonical, hints) in synonyms {
        if let Some(idx) = clips.iter().position(|c| c.name.eq_ignore_ascii_case(canonical)) {
            map.insert(canonical.to_string(), idx);
            continue;
        }
        if let Some(idx) = clips.iter().position(|c| {
            let low = c.name.to_ascii_lowercase();
            hints.iter().any(|h| low.contains(h))
        }) {
            map.insert(canonical.to_string(), idx);
        }
    }
    if !map.contains_key("idle") && !clips.is_empty() {
        map.insert("idle".to_string(), 0);
    }
    map
}

fn compute_grounded_root_fix(asset: &Model3DAsset, target_height: f32) -> Mat4 {
    let palette = asset.eval_rest_palette();
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for v in &asset.vertices {
        let mut p = [0.0f32; 3];
        for k in 0..4 {
            let w = v.weights[k];
            if w <= 0.0 {
                continue;
            }
            let m = palette[v.joints[k] as usize % palette.len()];
            let tp = mat4_transform_point(m, v.pos);
            p[0] += tp[0] * w;
            p[1] += tp[1] * w;
            p[2] += tp[2] * w;
        }
        min_x = min_x.min(p[0]);
        max_x = max_x.max(p[0]);
        min_y = min_y.min(p[1]);
        max_y = max_y.max(p[1]);
        min_z = min_z.min(p[2]);
        max_z = max_z.max(p[2]);
    }

    let height = max_z - min_z;
    if !height.is_finite() || height < 1e-4 {
        return GLTF_TO_ASTONIA;
    }
    // Preserve intentional metric heights from Blender (1.0m cubs/imps .. 2.8m dragons);
    // only rescale out-of-range external imports (e.g. centimeter-scale FBX/Mixamo models).
    let scale = if !(0.45..=4.5).contains(&height) { target_height / height } else { 1.0 };
    let cx = 0.5 * (min_x + max_x);
    let cy = 0.5 * (min_y + max_y);
    let norm_mat: Mat4 = [
        [scale, 0.0, 0.0, 0.0],
        [0.0, scale, 0.0, 0.0],
        [0.0, 0.0, scale, 0.0],
        [-cx * scale, -cy * scale, -min_z * scale, 1.0],
    ];
    mat4_mul(norm_mat, GLTF_TO_ASTONIA)
}

fn decode_png_bytes(data: &[u8]) -> Option<EmbeddedTexture> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let w = info.width;
    let h = info.height;
    let src = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => src.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for c in src.as_chunks::<3>().0 {
                out.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for c in src.as_chunks::<2>().0 {
                out.extend_from_slice(&[c[0], c[0], c[0], c[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for &g in src {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        _ => return None,
    };
    Some(EmbeddedTexture { width: w, height: h, rgba })
}

fn sample_vec3(times: &[f32], vals: &[[f32; 3]], t: f32) -> Option<[f32; 3]> {
    if times.is_empty() || vals.is_empty() {
        return None;
    }
    if times.len() == 1 || t <= times[0] {
        return Some(vals[0]);
    }
    let last = times.len() - 1;
    if t >= times[last] {
        return Some(vals[last.min(vals.len() - 1)]);
    }
    let idx = times.partition_point(|&kt| kt <= t).saturating_sub(1).min(last - 1);
    let span = (times[idx + 1] - times[idx]).max(1e-6);
    let frac = ((t - times[idx]) / span).clamp(0.0, 1.0);
    Some(lerp3(vals[idx], vals[(idx + 1).min(vals.len() - 1)], frac))
}

fn sample_quat(times: &[f32], vals: &[[f32; 4]], t: f32) -> Option<[f32; 4]> {
    if times.is_empty() || vals.is_empty() {
        return None;
    }
    if times.len() == 1 || t <= times[0] {
        return Some(vals[0]);
    }
    let last = times.len() - 1;
    if t >= times[last] {
        return Some(vals[last.min(vals.len() - 1)]);
    }
    let idx = times.partition_point(|&kt| kt <= t).saturating_sub(1).min(last - 1);
    let span = (times[idx + 1] - times[idx]).max(1e-6);
    let frac = ((t - times[idx]) / span).clamp(0.0, 1.0);
    Some(quat_slerp(vals[idx], vals[(idx + 1).min(vals.len() - 1)], frac))
}

impl Model3DAsset {
    /// Resolve Astonia protocol `action` -> `(clip_idx, range_start, range_end, is_idle)`.
    pub fn pick_clip(&self, action: i32) -> Option<(usize, f32, f32, bool)> {
        let get = |k: &str| self.clip_map.get(k).copied();
        match action {
            0 | 60 => get("idle").map(|i| (i, 0.0, 1.0, true)),
            1 => get("walk").or_else(|| get("idle")).map(|i| (i, 0.0, 1.0, false)),
            2 | 3 => get("use").or_else(|| get("idle")).map(|i| (i, 0.0, 1.0, false)),
            4 => get("attack1").or_else(|| get("idle")).map(|i| (i, 0.0, 1.0, false)),
            5 => get("attack2")
                .or_else(|| get("attack1"))
                .or_else(|| get("idle"))
                .map(|i| (i, 0.0, 1.0, false)),
            6 => get("attack3")
                .or_else(|| get("attack1"))
                .or_else(|| get("idle"))
                .map(|i| (i, 0.0, 1.0, false)),
            7 | 24 => get("use")
                .or_else(|| get("attack1"))
                .or_else(|| get("idle"))
                .map(|i| (i, 0.0, 1.0, false)),
            10 | 12 | 17 | 20 => get("cast")
                .map(|i| (i, 0.0, 0.5, false))
                .or_else(|| get("attack1").or_else(|| get("idle")).map(|i| (i, 0.0, 1.0, false))),
            11 | 13 | 18 | 21 => get("cast")
                .map(|i| (i, 0.5, 1.0, false))
                .or_else(|| get("attack1").or_else(|| get("idle")).map(|i| (i, 0.0, 1.0, false))),
            14..=16 | 19 | 22 | 23 | 25..=28 => get("cast")
                .or_else(|| get("attack1"))
                .or_else(|| get("idle"))
                .map(|i| (i, 0.0, 1.0, false)),
            50 => get("death").or_else(|| get("idle")).map(|i| (i, 0.0, 1.0, false)),
            _ => get("idle").map(|i| (i, 0.0, 1.0, true)),
        }
    }

    pub fn eval_rest_palette(&self) -> Vec<Mat4> {
        let mut globals = vec![MAT4_IDENTITY; self.nodes.len()];
        for &ni in &self.topo_order {
            let local = trs_to_mat4(self.nodes[ni].rest);
            globals[ni] = match self.nodes[ni].parent {
                Some(p) => mat4_mul(globals[p], local),
                None => local,
            };
        }
        self.joints
            .iter()
            .map(|&(ni, ibm)| mat4_mul(self.root_fix, mat4_mul(globals[ni], ibm)))
            .collect()
    }

    /// Evaluate blended skeletal joint matrices (`root_fix * global[joint] * IBM`) at full
    /// floating-point precision with zero heap allocations on standard rigs (<= 64 nodes).
    pub fn eval_blended_palette(
        &self,
        clip_a: usize,
        time_a: f32,
        blend_prev: Option<(usize, f32, f32)>,
        out: &mut [Mat4; MAX_JOINTS_PER_CHAR],
    ) {
        let _ = self.eval_blended_palette_with_sockets(clip_a, time_a, blend_prev, out);
    }

    /// Evaluate blended skeletal joint matrices AND return live animated right/left hand socket
    /// matrices (`root_fix * global[weapon.R/L]`) in Astonia canonical character space.
    pub fn eval_blended_palette_with_sockets(
        &self,
        clip_a: usize,
        time_a: f32,
        blend_prev: Option<(usize, f32, f32)>,
        out: &mut [Mat4; MAX_JOINTS_PER_CHAR],
    ) -> (Option<Mat4>, Option<Mat4>) {
        let n_nodes = self.nodes.len();
        if n_nodes <= MAX_JOINTS_PER_CHAR {
            let mut locals = [NodeTrs::default(); MAX_JOINTS_PER_CHAR];
            for (i, node) in self.nodes.iter().enumerate() {
                locals[i] = node.rest;
            }
            if let Some(ca) = self.clips.get(clip_a) {
                for tr in &ca.tracks {
                    if tr.node >= n_nodes {
                        continue;
                    }
                    if let Some(v) = sample_vec3(&tr.t_times, &tr.t_vals, time_a) {
                        locals[tr.node].t = v;
                    }
                    if let Some(q) = sample_quat(&tr.r_times, &tr.r_vals, time_a) {
                        locals[tr.node].r = q;
                    }
                    if let Some(s) = sample_vec3(&tr.s_times, &tr.s_vals, time_a) {
                        locals[tr.node].s = s;
                    }
                }
            }
            if let Some((clip_b, time_b, prev_weight)) = blend_prev {
                if prev_weight > 0.001 {
                    if let Some(cb) = self.clips.get(clip_b) {
                        let mut prev_locals = [NodeTrs::default(); MAX_JOINTS_PER_CHAR];
                        for (i, node) in self.nodes.iter().enumerate() {
                            prev_locals[i] = node.rest;
                        }
                        for tr in &cb.tracks {
                            if tr.node >= n_nodes {
                                continue;
                            }
                            if let Some(v) = sample_vec3(&tr.t_times, &tr.t_vals, time_b) {
                                prev_locals[tr.node].t = v;
                            }
                            if let Some(q) = sample_quat(&tr.r_times, &tr.r_vals, time_b) {
                                prev_locals[tr.node].r = q;
                            }
                            if let Some(s) = sample_vec3(&tr.s_times, &tr.s_vals, time_b) {
                                prev_locals[tr.node].s = s;
                            }
                        }
                        let w = prev_weight.clamp(0.0, 1.0);
                        for i in 0..n_nodes {
                            locals[i].t = lerp3(locals[i].t, prev_locals[i].t, w);
                            locals[i].r = quat_slerp(locals[i].r, prev_locals[i].r, w);
                            locals[i].s = lerp3(locals[i].s, prev_locals[i].s, w);
                        }
                    }
                }
            }
            let mut globals = [MAT4_IDENTITY; MAX_JOINTS_PER_CHAR];
            for &ni in &self.topo_order {
                let local = trs_to_mat4(locals[ni]);
                globals[ni] = match self.nodes[ni].parent {
                    Some(p) => mat4_mul(globals[p], local),
                    None => local,
                };
            }
            for (slot, &(ni, ibm)) in self.joints.iter().enumerate().take(MAX_JOINTS_PER_CHAR) {
                out[slot] = mat4_mul(self.root_fix, mat4_mul(globals[ni], ibm));
            }
            let sr =
                self.socket_r.filter(|&i| i < n_nodes).map(|i| mat4_mul(self.root_fix, globals[i]));
            let sl =
                self.socket_l.filter(|&i| i < n_nodes).map(|i| mat4_mul(self.root_fix, globals[i]));
            return (sr, sl);
        }

        // Fallback for oversized external rigs (> 64 nodes)
        let mut locals: Vec<NodeTrs> = self.nodes.iter().map(|n| n.rest).collect();
        if let Some(ca) = self.clips.get(clip_a) {
            for tr in &ca.tracks {
                if tr.node >= locals.len() {
                    continue;
                }
                if let Some(v) = sample_vec3(&tr.t_times, &tr.t_vals, time_a) {
                    locals[tr.node].t = v;
                }
                if let Some(q) = sample_quat(&tr.r_times, &tr.r_vals, time_a) {
                    locals[tr.node].r = q;
                }
                if let Some(s) = sample_vec3(&tr.s_times, &tr.s_vals, time_a) {
                    locals[tr.node].s = s;
                }
            }
        }
        let mut globals = vec![MAT4_IDENTITY; self.nodes.len()];
        for &ni in &self.topo_order {
            let local = trs_to_mat4(locals[ni]);
            globals[ni] = match self.nodes[ni].parent {
                Some(p) => mat4_mul(globals[p], local),
                None => local,
            };
        }
        for (slot, &(ni, ibm)) in self.joints.iter().enumerate().take(MAX_JOINTS_PER_CHAR) {
            out[slot] = mat4_mul(self.root_fix, mat4_mul(globals[ni], ibm));
        }
        let sr = self
            .socket_r
            .filter(|&i| i < globals.len())
            .map(|i| mat4_mul(self.root_fix, globals[i]));
        let sl = self
            .socket_l
            .filter(|&i| i < globals.len())
            .map(|i| mat4_mul(self.root_fix, globals[i]));
        (sr, sl)
    }
}

/// Convert a 15-bit Astonia IRGB dye value (`c1`/`c2`/`c3`) into a normalized linear-ish RGB
/// tint (returns `None` when the channel is `0` / undyed).
#[inline]
pub fn decode_irgb_dye(irgb: u16) -> Option<[f32; 3]> {
    if irgb == 0 {
        return None;
    }
    let ch = |v: u16| -> f32 { ((v as f32 / 31.0).powf(1.45)).clamp(0.03, 1.0) };
    Some([ch((irgb >> 10) & 0x1F), ch((irgb >> 5) & 0x1F), ch(irgb & 0x1F)])
}

/// Per-entity live animation smoothing state (smooth 360° yaw rotation, continuous walk phase,
/// and cross-fade between actions).
#[derive(Copy, Clone, Debug)]
pub struct EntityAnimState {
    pub cur_yaw: f32,
    pub cur_clip: usize,
    pub cur_time: f32,
    pub prev_clip: usize,
    pub prev_time: f32,
    pub blend_rem: f32,
    pub walk_phase: f32,
    pub last_walk_sec: f32,
    pub last_seen_sec: f32,
}

/// Tracks smooth yaw interpolation, continuous stride cycles & action cross-fades across frames.
#[derive(Default)]
pub struct EntityAnimTracker {
    states: HashMap<u32, EntityAnimState>,
}

impl EntityAnimTracker {
    const BLEND_DUR_SEC: f32 = 0.10;
    const YAW_SPEED_RAD_PER_SEC: f32 = 16.0;
    /// Hold walk animation across tiny 1-tick server gaps between consecutive tile steps.
    const WALK_GRACE_SEC: f32 = 0.085;

    /// Advance an entity's live 3D animation state and return `(yaw_rad, clip_idx, clip_time, optional_prev_blend)`.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        entity_key: u32,
        target_yaw: f32,
        clip_idx: usize,
        clip_time: f32,
        now_sec: f32,
    ) -> (f32, usize, f32, Option<(usize, f32, f32)>) {
        self.update_full(entity_key, target_yaw, clip_idx, clip_time, 1.0, false, false, now_sec)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_full(
        &mut self,
        entity_key: u32,
        target_yaw: f32,
        mut clip_idx: usize,
        mut clip_time: f32,
        clip_dur: f32,
        is_walk: bool,
        is_idle: bool,
        now_sec: f32,
    ) -> (f32, usize, f32, Option<(usize, f32, f32)>) {
        let st = self.states.entry(entity_key).or_insert(EntityAnimState {
            cur_yaw: target_yaw,
            cur_clip: clip_idx,
            cur_time: clip_time,
            prev_clip: clip_idx,
            prev_time: clip_time,
            blend_rem: 0.0,
            walk_phase: clip_time,
            last_walk_sec: -10.0,
            last_seen_sec: now_sec,
        });

        let dt = (now_sec - st.last_seen_sec).clamp(0.0, 0.10);
        st.last_seen_sec = now_sec;

        // Smooth shortest-arc 360° yaw slew
        let d_yaw = angle_diff(st.cur_yaw, target_yaw);
        let max_step = Self::YAW_SPEED_RAD_PER_SEC * dt;
        if d_yaw.abs() <= max_step {
            st.cur_yaw = target_yaw;
        } else {
            st.cur_yaw += d_yaw.signum() * max_step;
        }

        // Continuous stride phase while walking + grace window across 1-tick tile-boundary gaps
        let dur = clip_dur.max(0.001);
        if is_walk {
            st.walk_phase = (st.walk_phase + dt * 2.15).rem_euclid(dur);
            st.last_walk_sec = now_sec;
            clip_time = st.walk_phase;
        } else if is_idle && (now_sec - st.last_walk_sec) < Self::WALK_GRACE_SEC {
            // Keep smooth stride across the single server tick between adjacent path tiles
            st.walk_phase = (st.walk_phase + dt * 2.15).rem_euclid(dur);
            clip_idx = st.cur_clip;
            clip_time = st.walk_phase;
        }

        // Cross-fade smoothly when switching clips (e.g. walk -> attack1 -> idle)
        if st.cur_clip != clip_idx {
            st.prev_clip = st.cur_clip;
            st.prev_time = st.cur_time;
            st.cur_clip = clip_idx;
            st.blend_rem = Self::BLEND_DUR_SEC;
        } else if st.blend_rem > 0.0 {
            st.blend_rem = (st.blend_rem - dt).max(0.0);
        }
        st.cur_time = clip_time;

        let prev_blend = if st.blend_rem > 0.001 {
            Some((st.prev_clip, st.prev_time, (st.blend_rem / Self::BLEND_DUR_SEC).clamp(0.0, 1.0)))
        } else {
            None
        };
        (st.cur_yaw, st.cur_clip, st.cur_time, prev_blend)
    }

    /// Garbage-collect entities not seen for >5 seconds.
    pub fn prune(&mut self, now_sec: f32) {
        self.states.retain(|_, st| now_sec - st.last_seen_sec < 5.0);
    }

    pub fn clear(&mut self) {
        self.states.clear();
    }
}

/// Non-blocking background `.glb` disk parser so encountering new character archetypes while
/// walking never stalls the render thread.
pub struct Model3DAsyncLoader {
    pending: HashSet<i32>,
    req_tx: Option<Sender<(i32, PathBuf)>>,
    resp_rx: Option<Receiver<(i32, Result<Model3DAsset, String>)>>,
}

impl Default for Model3DAsyncLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl Model3DAsyncLoader {
    pub fn new() -> Self {
        Self { pending: HashSet::new(), req_tx: None, resp_rx: None }
    }

    fn ensure_worker(&mut self) {
        if self.req_tx.is_some() {
            return;
        }
        let (req_tx, req_rx) = mpsc::channel::<(i32, PathBuf)>();
        let (resp_tx, resp_rx) = mpsc::channel::<(i32, Result<Model3DAsset, String>)>();
        if thread::Builder::new()
            .name("model3d-glb-load".into())
            .spawn(move || {
                while let Ok((nr, path)) = req_rx.recv() {
                    let res = load_glb_file(nr, &path);
                    if resp_tx.send((nr, res)).is_err() {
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

    pub fn request(&mut self, nr: i32, path: PathBuf) {
        if self.pending.contains(&nr) {
            return;
        }
        self.ensure_worker();
        if let Some(tx) = self.req_tx.as_ref() {
            if tx.send((nr, path)).is_ok() {
                self.pending.insert(nr);
            }
        }
    }

    pub fn drain_ready<F>(&mut self, mut on_ready: F)
    where
        F: FnMut(i32, Result<Model3DAsset, String>),
    {
        let Some(rx) = self.resp_rx.as_ref() else {
            return;
        };
        while let Ok((nr, res)) = rx.try_recv() {
            self.pending.remove(&nr);
            on_ready(nr, res);
        }
    }

    pub fn reset(&mut self) {
        self.pending.clear();
        self.req_tx = None;
        self.resp_rx = None;
    }
}

/// Map secondary guard/trainer/player-tier archetypes onto their canonical 3D model when
/// no dedicated `assets/models/chars/<nr>/model.glb` exists for the exact ID.
pub fn resolve_model_alias(archetype: i32) -> i32 {
    match archetype {
        // City / Vault / Bridge / Apprentice guards & officers -> Guard (5)
        66 | 81 | 100 | 101 | 106 | 110 | 113 => 5,
        // Shanra the Mage & Mage player tiers -> Mage (76)
        60..=79 => 76,
        // Seyan'Du tiers -> Seyan'Du (85)
        80..=85 | 95..=99 => 85,
        // Warrior player tiers -> Warrior (86)
        86..=94 | 103..=105 | 107..=109 | 114..=119 => 86,
        // Trainers / Teachers / Glori -> Guild Master (49) / Townsfolk (1)
        102 | 111 => 49,
        112 => 1,
        // Misc NPCs
        18 => 4,
        56 => 55,
        other => other,
    }
}

/// Scan `assets/models/chars/<archetype>/model.glb` and return discovered `(archetype, path)` pairs.
pub fn scan_model_paths(root: &Path) -> HashMap<i32, std::path::PathBuf> {
    let mut out = HashMap::new();
    let Ok(entries) = fs::read_dir(root) else {
        return out;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Some(nr) = dir.file_name().and_then(|s| s.to_str()).and_then(|s| s.parse::<i32>().ok())
        else {
            continue;
        };
        let glb = dir.join("model.glb");
        if glb.is_file() {
            out.insert(nr, glb);
        }
    }
    out
}

#[cfg(test)]
#[path = "model3d_tests.rs"]
mod tests;
