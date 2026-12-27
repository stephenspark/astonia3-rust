//! Pure-Rust glTF 2.0 binary (`.glb`) writer for Astonia 3 real-time 3D characters & items.
//!
//! Produces compact, spec-compliant `.glb` files with:
//! - Multi-primitive indexed triangle meshes (`POSITION`, `NORMAL`, `TEXCOORD_0`, `COLOR_0`,
//!   plus `JOINTS_0` / `WEIGHTS_0` when skinned)
//! - PBR Metallic-Roughness materials with `_dye1`/`_dye2`/`_dye3` naming, optional
//!   deduplicated embedded 128×128 PNG textures, alpha blending, and `KHR_materials_emissive_strength`
//! - Skeletal hierarchy, `inverseBindMatrices`, and keyframed `translation` / `rotation` animations

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use super::math::{zup_to_gltf, Mat4, Quat, Vec3};

#[derive(Clone, Debug)]
pub struct MaterialSpec {
    pub name: String,
    pub base_color: [f32; 3],
    pub dark_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub emission_color: Option<[f32; 3]>,
    pub emission_strength: f32,
    pub alpha: f32,
    pub dye_channel: u8,
    pub tex_name: Option<String>,
}

impl MaterialSpec {
    pub fn new(name: &str, base_color: [f32; 3]) -> Self {
        let dark_color = [base_color[0] * 0.42, base_color[1] * 0.42, base_color[2] * 0.42];
        Self {
            name: name.to_string(),
            base_color,
            dark_color,
            metallic: 0.0,
            roughness: 0.62,
            emission_color: None,
            emission_strength: 0.0,
            alpha: 1.0,
            dye_channel: 0,
            tex_name: None,
        }
    }

    pub fn with_dark(mut self, dark: [f32; 3]) -> Self {
        self.dark_color = dark;
        self
    }

    pub fn with_pbr(mut self, metallic: f32, roughness: f32) -> Self {
        self.metallic = metallic;
        self.roughness = roughness;
        self
    }

    pub fn with_emission(mut self, color: [f32; 3], strength: f32) -> Self {
        self.emission_color = Some(color);
        self.emission_strength = strength;
        self
    }

    pub fn with_alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }

    pub fn with_dye(mut self, ch: u8) -> Self {
        self.dye_channel = ch;
        if (1..=3).contains(&ch) {
            let tag = format!("_dye{ch}");
            if !self.name.to_ascii_lowercase().contains(&tag) {
                self.name.push_str(&tag);
            }
        }
        self
    }

    pub fn with_tex(mut self, tex: &str) -> Self {
        self.tex_name = Some(tex.to_string());
        self
    }

    pub fn is_emissive(&self) -> bool {
        self.emission_color.is_some() && self.emission_strength > 0.0
    }

    /// Returns `(patina_base, patina_dark)` matching `kit_common.py`'s `make_mat` rules.
    pub fn patina_palette(&self, has_tex: bool) -> ([f32; 3], [f32; 3]) {
        if (1..=3).contains(&self.dye_channel) {
            ([1.0, 1.0, 1.0], [0.56, 0.56, 0.56])
        } else if has_tex {
            (
                self.base_color,
                [self.base_color[0] * 0.64, self.base_color[1] * 0.64, self.base_color[2] * 0.64],
            )
        } else {
            (self.base_color, self.dark_color)
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct ExportVertex {
    pub pos: Vec3,
    pub normal: Vec3,
    pub uv: [f32; 2],
    pub color: [u8; 4],
    pub joint: u16,
}

#[derive(Clone, Debug)]
pub struct ExportPrimitive {
    pub material_idx: usize,
    pub vertices: Vec<ExportVertex>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct ExportBone {
    pub name: String,
    pub parent: Option<usize>,
    pub rest_t: Vec3,
    pub rest_r: Quat,
    pub ibm: Mat4,
}

#[derive(Clone, Debug)]
pub struct AnimTrack {
    pub bone_idx: usize,
    pub times: Vec<f32>,
    pub translations: Option<Vec<[f32; 3]>>,
    pub rotations: Option<Vec<[f32; 4]>>,
}

#[derive(Clone, Debug)]
pub struct ExportAnimClip {
    pub name: String,
    pub tracks: Vec<AnimTrack>,
}

struct BinBuilder {
    data: Vec<u8>,
    buffer_views: Vec<Value>,
    accessors: Vec<Value>,
}

impl BinBuilder {
    fn new() -> Self {
        Self {
            data: Vec::with_capacity(64 * 1024),
            buffer_views: Vec::new(),
            accessors: Vec::new(),
        }
    }

    fn pad4(&mut self) {
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
    }

    fn push_view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        self.pad4();
        let offset = self.data.len();
        self.data.extend_from_slice(bytes);
        let idx = self.buffer_views.len();
        let mut bv = json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": bytes.len(),
        });
        if let Some(t) = target {
            bv["target"] = json!(t);
        }
        self.buffer_views.push(bv);
        idx
    }

    fn push_vec3_accessor(
        &mut self,
        vals: &[[f32; 3]],
        target: Option<u32>,
        with_minmax: bool,
    ) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 12);
        let mut min_v = [f32::INFINITY; 3];
        let mut max_v = [f32::NEG_INFINITY; 3];
        for v in vals {
            for k in 0..3 {
                raw.extend_from_slice(&v[k].to_le_bytes());
                min_v[k] = min_v[k].min(v[k]);
                max_v[k] = max_v[k].max(v[k]);
            }
        }
        let bv = self.push_view(&raw, target);
        let idx = self.accessors.len();
        let mut acc = json!({
            "bufferView": bv,
            "componentType": 5126, // FLOAT
            "count": vals.len(),
            "type": "VEC3",
        });
        if with_minmax && !vals.is_empty() {
            acc["min"] = json!(min_v);
            acc["max"] = json!(max_v);
        }
        self.accessors.push(acc);
        idx
    }

    fn push_vec2_accessor(&mut self, vals: &[[f32; 2]], target: Option<u32>) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 8);
        for v in vals {
            raw.extend_from_slice(&v[0].to_le_bytes());
            raw.extend_from_slice(&v[1].to_le_bytes());
        }
        let bv = self.push_view(&raw, target);
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "VEC2",
        }));
        idx
    }

    fn push_vec4_f32_accessor(&mut self, vals: &[[f32; 4]], target: Option<u32>) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 16);
        for v in vals {
            for c in v {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_view(&raw, target);
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "VEC4",
        }));
        idx
    }

    fn push_vec4_u8_norm_accessor(&mut self, vals: &[[u8; 4]], target: Option<u32>) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 4);
        for v in vals {
            raw.extend_from_slice(v);
        }
        let bv = self.push_view(&raw, target);
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5121, // UNSIGNED_BYTE
            "normalized": true,
            "count": vals.len(),
            "type": "VEC4",
        }));
        idx
    }

    fn push_joints_u8_accessor(&mut self, vals: &[[u8; 4]], target: Option<u32>) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 4);
        for v in vals {
            raw.extend_from_slice(v);
        }
        let bv = self.push_view(&raw, target);
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5121, // UNSIGNED_BYTE
            "count": vals.len(),
            "type": "VEC4",
        }));
        idx
    }

    fn push_scalar_f32_accessor(&mut self, vals: &[f32], with_minmax: bool) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 4);
        let mut min_v = f32::INFINITY;
        let mut max_v = f32::NEG_INFINITY;
        for &v in vals {
            raw.extend_from_slice(&v.to_le_bytes());
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
        let bv = self.push_view(&raw, None);
        let idx = self.accessors.len();
        let mut acc = json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "SCALAR",
        });
        if with_minmax && !vals.is_empty() {
            acc["min"] = json!([min_v]);
            acc["max"] = json!([max_v]);
        }
        self.accessors.push(acc);
        idx
    }

    fn push_indices_accessor(&mut self, indices: &[u32]) -> usize {
        let max_idx = indices.iter().copied().max().unwrap_or(0);
        if max_idx <= u16::MAX as u32 {
            let mut raw = Vec::with_capacity(indices.len() * 2);
            for &i in indices {
                raw.extend_from_slice(&(i as u16).to_le_bytes());
            }
            let bv = self.push_view(&raw, Some(34963)); // ELEMENT_ARRAY_BUFFER
            let idx = self.accessors.len();
            self.accessors.push(json!({
                "bufferView": bv,
                "componentType": 5123, // UNSIGNED_SHORT
                "count": indices.len(),
                "type": "SCALAR",
            }));
            idx
        } else {
            let mut raw = Vec::with_capacity(indices.len() * 4);
            for &i in indices {
                raw.extend_from_slice(&i.to_le_bytes());
            }
            let bv = self.push_view(&raw, Some(34963));
            let idx = self.accessors.len();
            self.accessors.push(json!({
                "bufferView": bv,
                "componentType": 5125, // UNSIGNED_INT
                "count": indices.len(),
                "type": "SCALAR",
            }));
            idx
        }
    }

    fn push_mat4_accessor(&mut self, mats: &[Mat4]) -> usize {
        let mut raw = Vec::with_capacity(mats.len() * 64);
        for m in mats {
            for f in m.to_flat_array() {
                raw.extend_from_slice(&f.to_le_bytes());
            }
        }
        let bv = self.push_view(&raw, None);
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": mats.len(),
            "type": "MAT4",
        }));
        idx
    }
}

/// Pack a glTF 2.0 JSON object + binary buffer into a valid `.glb` byte stream.
fn pack_glb(root_json: &Value, bin: &[u8]) -> Vec<u8> {
    let mut json_bytes = serde_json::to_vec(root_json).expect("serialize glTF JSON");
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }
    let mut bin_padded = bin.to_vec();
    while !bin_padded.len().is_multiple_of(4) {
        bin_padded.push(0);
    }

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin_padded.len();
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total_len as u32).to_le_bytes());

    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F534Au32.to_le_bytes()); // "JSON"
    out.extend_from_slice(&json_bytes);

    out.extend_from_slice(&(bin_padded.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E4942u32.to_le_bytes()); // "BIN\0"
    out.extend_from_slice(&bin_padded);
    out
}

/// Export either a skinned animated character (`bones` non-empty) or a rigid prop (`bones` empty).
pub fn write_glb(
    out_path: &Path,
    mesh_name: &str,
    materials: &[MaterialSpec],
    primitives: &[ExportPrimitive],
    bones: &[ExportBone],
    clips: &[ExportAnimClip],
    tex_cache: &HashMap<String, Vec<u8>>,
) -> Result<usize, String> {
    let mut bin = BinBuilder::new();
    let mut used_emissive_strength = false;

    // 1. Deduplicated embedded PNG textures + glTF materials
    let mut images = Vec::<Value>::new();
    let mut textures = Vec::<Value>::new();
    let mut tex_name_to_idx: HashMap<String, usize> = HashMap::new();
    let mut gltf_materials = Vec::<Value>::with_capacity(materials.len());

    for mat in materials {
        let tex_idx = mat.tex_name.as_ref().and_then(|tname| {
            if let Some(&existing) = tex_name_to_idx.get(tname) {
                return Some(existing);
            }
            let png_bytes = tex_cache.get(tname)?;
            let bv = bin.push_view(png_bytes, None);
            let img_idx = images.len();
            images.push(json!({
                "bufferView": bv,
                "mimeType": "image/png",
                "name": tname,
            }));
            let ti = textures.len();
            textures.push(json!({ "source": img_idx }));
            tex_name_to_idx.insert(tname.clone(), ti);
            Some(ti)
        });

        let mut pbr = json!({
            "metallicFactor": mat.metallic,
            "roughnessFactor": mat.roughness,
        });
        if mat.is_emissive() || (1..=3).contains(&mat.dye_channel) {
            pbr["baseColorFactor"] =
                json!([mat.base_color[0], mat.base_color[1], mat.base_color[2], mat.alpha]);
        } else if mat.alpha < 0.999 {
            pbr["baseColorFactor"] = json!([1.0, 1.0, 1.0, mat.alpha]);
        }
        if let Some(ti) = tex_idx {
            pbr["baseColorTexture"] = json!({ "index": ti });
        }

        let mut m_obj = json!({
            "name": mat.name,
            "doubleSided": true,
            "pbrMetallicRoughness": pbr,
        });
        if mat.alpha < 0.999 {
            m_obj["alphaMode"] = json!("BLEND");
        }
        if let Some(ec) = mat.emission_color {
            if mat.emission_strength > 0.0 {
                m_obj["emissiveFactor"] = json!(ec);
                if (mat.emission_strength - 1.0).abs() > 1e-3 {
                    used_emissive_strength = true;
                    m_obj["extensions"] = json!({
                        "KHR_materials_emissive_strength": {
                            "emissiveStrength": mat.emission_strength,
                        }
                    });
                }
            }
        }
        gltf_materials.push(m_obj);
    }

    // 2. Mesh primitives (converting Blender Z-up vertices/normals -> glTF Y-up)
    let is_skinned = !bones.is_empty();
    let mut gltf_primitives = Vec::new();
    for prim in primitives {
        if prim.vertices.is_empty() || prim.indices.is_empty() {
            continue;
        }
        let positions: Vec<[f32; 3]> =
            prim.vertices.iter().map(|v| zup_to_gltf(v.pos).to_array()).collect();
        let normals: Vec<[f32; 3]> =
            prim.vertices.iter().map(|v| zup_to_gltf(v.normal).normalized().to_array()).collect();
        let uvs: Vec<[f32; 2]> = prim.vertices.iter().map(|v| v.uv).collect();
        let colors: Vec<[u8; 4]> = prim.vertices.iter().map(|v| v.color).collect();

        let pos_acc = bin.push_vec3_accessor(&positions, Some(34962), true);
        let nrm_acc = bin.push_vec3_accessor(&normals, Some(34962), false);
        let uv_acc = bin.push_vec2_accessor(&uvs, Some(34962));
        let col_acc = bin.push_vec4_u8_norm_accessor(&colors, Some(34962));
        let idx_acc = bin.push_indices_accessor(&prim.indices);

        let mut attrs = json!({
            "POSITION": pos_acc,
            "NORMAL": nrm_acc,
            "TEXCOORD_0": uv_acc,
            "COLOR_0": col_acc,
        });
        if is_skinned {
            let joints: Vec<[u8; 4]> =
                prim.vertices.iter().map(|v| [v.joint as u8, 0, 0, 0]).collect();
            let weights: Vec<[f32; 4]> = vec![[1.0, 0.0, 0.0, 0.0]; prim.vertices.len()];
            let j_acc = bin.push_joints_u8_accessor(&joints, Some(34962));
            let w_acc = bin.push_vec4_f32_accessor(&weights, Some(34962));
            attrs["JOINTS_0"] = json!(j_acc);
            attrs["WEIGHTS_0"] = json!(w_acc);
        }

        gltf_primitives.push(json!({
            "attributes": attrs,
            "indices": idx_acc,
            "material": prim.material_idx,
            "mode": 4,
        }));
    }

    // 3. Nodes, skin, and animations
    let mut nodes = Vec::<Value>::new();
    let mut scene_roots = Vec::<usize>::new();
    let mut skins = Vec::<Value>::new();
    let mut animations = Vec::<Value>::new();

    if is_skinned {
        // Bone nodes occupy indices 0..bones.len()
        let mut children_map: Vec<Vec<usize>> = vec![Vec::new(); bones.len()];
        let mut root_bones = Vec::new();
        for (i, b) in bones.iter().enumerate() {
            if let Some(p) = b.parent {
                children_map[p].push(i);
            } else {
                root_bones.push(i);
            }
        }
        for (i, b) in bones.iter().enumerate() {
            let mut n = json!({
                "name": b.name,
                "translation": b.rest_t.to_array(),
                "rotation": b.rest_r.to_array(),
            });
            if !children_map[i].is_empty() {
                n["children"] = json!(children_map[i]);
            }
            nodes.push(n);
        }
        let mesh_node_idx = nodes.len();
        nodes.push(json!({
            "name": mesh_name,
            "mesh": 0,
            "skin": 0,
        }));
        scene_roots.extend(root_bones);
        scene_roots.push(mesh_node_idx);

        let ibms: Vec<Mat4> = bones.iter().map(|b| b.ibm).collect();
        let ibm_acc = bin.push_mat4_accessor(&ibms);
        let joint_indices: Vec<usize> = (0..bones.len()).collect();
        skins.push(json!({
            "inverseBindMatrices": ibm_acc,
            "joints": joint_indices,
            "name": "Rig",
        }));

        for clip in clips {
            let mut samplers = Vec::<Value>::new();
            let mut channels = Vec::<Value>::new();
            for tr in &clip.tracks {
                if tr.times.is_empty() {
                    continue;
                }
                let time_acc = bin.push_scalar_f32_accessor(&tr.times, true);
                if let Some(ref trans) = tr.translations {
                    let out_acc = bin.push_vec3_accessor(trans, None, false);
                    let samp_idx = samplers.len();
                    samplers.push(json!({
                        "input": time_acc,
                        "interpolation": "LINEAR",
                        "output": out_acc,
                    }));
                    channels.push(json!({
                        "sampler": samp_idx,
                        "target": { "node": tr.bone_idx, "path": "translation" },
                    }));
                }
                if let Some(ref rots) = tr.rotations {
                    let out_acc = bin.push_vec4_f32_accessor(rots, None);
                    let samp_idx = samplers.len();
                    samplers.push(json!({
                        "input": time_acc,
                        "interpolation": "LINEAR",
                        "output": out_acc,
                    }));
                    channels.push(json!({
                        "sampler": samp_idx,
                        "target": { "node": tr.bone_idx, "path": "rotation" },
                    }));
                }
            }
            if !channels.is_empty() {
                animations.push(json!({
                    "name": clip.name,
                    "channels": channels,
                    "samplers": samplers,
                }));
            }
        }
    } else {
        nodes.push(json!({
            "name": mesh_name,
            "mesh": 0,
        }));
        scene_roots.push(0);
    }

    bin.pad4();
    let mut doc = json!({
        "asset": {
            "version": "2.0",
            "generator": "astonia3-xtask-rust",
        },
        "scene": 0,
        "scenes": [{ "nodes": scene_roots }],
        "nodes": nodes,
        "meshes": [{ "name": mesh_name, "primitives": gltf_primitives }],
        "materials": gltf_materials,
        "buffers": [{ "byteLength": bin.data.len() }],
        "bufferViews": bin.buffer_views,
        "accessors": bin.accessors,
    });
    if !images.is_empty() {
        doc["images"] = json!(images);
        doc["textures"] = json!(textures);
    }
    if !skins.is_empty() {
        doc["skins"] = json!(skins);
    }
    if !animations.is_empty() {
        doc["animations"] = json!(animations);
    }
    if used_emissive_strength {
        doc["extensionsUsed"] = json!(["KHR_materials_emissive_strength"]);
    }

    let glb_bytes = pack_glb(&doc, &bin.data);
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::write(out_path, &glb_bytes).map_err(|e| format!("write {}: {e}", out_path.display()))?;
    Ok(glb_bytes.len())
}
