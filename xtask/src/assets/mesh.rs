//! Pure-Rust procedural 3D dark-fantasy mesh builder (`kit_common.py` port).
//!
//! Provides sculpted lofts, anatomical limbs, pleated cloaks, sculpted heads/boots/hands,
//! ellipsoids, boxes, cones, smooth/flat normals, cubic UV projection, and directional
//! crevice AO vertex patina baking.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use super::glb::{ExportPrimitive, ExportVertex, MaterialSpec};
use super::math::{Mat3, Mat4, Vec3, deg, v3};

/// Raw indexed polygon buffer for a single body part (before normal/UV/patina baking).
pub struct RawMesh {
    pub positions: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

impl RawMesh {
    pub fn new() -> Self {
        Self { positions: Vec::new(), triangles: Vec::new() }
    }

    #[inline]
    pub fn push_vert(&mut self, p: Vec3) -> u32 {
        let idx = self.positions.len() as u32;
        self.positions.push(p);
        idx
    }

    #[inline]
    pub fn push_tri(&mut self, a: u32, b: u32, c: u32) {
        self.triangles.push([a, b, c]);
    }

    #[inline]
    pub fn push_quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.triangles.push([a, b, c]);
        self.triangles.push([a, c, d]);
    }

    /// Unit cube centered at origin with side `1.0`, transformed by `mat`.
    pub fn add_cube_mat(&mut self, mat: Mat4) {
        let h = 0.5;
        let corners = [
            v3(-h, -h, -h),
            v3(h, -h, -h),
            v3(h, h, -h),
            v3(-h, h, -h),
            v3(-h, -h, h),
            v3(h, -h, h),
            v3(h, h, h),
            v3(-h, h, h),
        ];
        let base = self.positions.len() as u32;
        for c in corners {
            self.push_vert(mat.transform_point(c));
        }
        // Outward CCW faces
        let faces = [
            [0, 3, 2, 1], // -Z
            [4, 5, 6, 7], // +Z
            [0, 1, 5, 4], // -Y
            [2, 3, 7, 6], // +Y
            [0, 4, 7, 3], // -X
            [1, 2, 6, 5], // +X
        ];
        for [a, b, c, d] in faces {
            self.push_quad(base + a, base + b, base + c, base + d);
        }
    }

    pub fn add_box(&mut self, center: Vec3, size: Vec3, rot_euler: (f32, f32, f32)) {
        let mat = Mat4::from_translation(center)
            .mul_mat4(Mat4::from_euler_xyz(rot_euler))
            .mul_mat4(Mat4::from_scale(size));
        self.add_cube_mat(mat);
    }

    /// UV sphere of radius `radius`, transformed by `mat` (matches `bmesh.ops.create_uvsphere`).
    pub fn add_uvsphere_mat(&mut self, segs: usize, rings: usize, radius: f32, mat: Mat4) {
        let segs = segs.max(3);
        let rings = rings.max(2);
        let bot = self.push_vert(mat.transform_point(v3(0.0, 0.0, -radius)));
        let mut ring_starts = Vec::with_capacity(rings - 1);
        for r in 1..rings {
            let phi = -PI * 0.5 + PI * (r as f32) / (rings as f32);
            let (sp, cp) = phi.sin_cos();
            let start = self.positions.len() as u32;
            ring_starts.push(start);
            for s in 0..segs {
                let theta = TAU * (s as f32) / (segs as f32);
                let (st, ct) = theta.sin_cos();
                let p = v3(cp * ct * radius, cp * st * radius, sp * radius);
                self.push_vert(mat.transform_point(p));
            }
        }
        let top = self.push_vert(mat.transform_point(v3(0.0, 0.0, radius)));

        let first = ring_starts[0];
        for s in 0..segs {
            let sn = (s + 1) % segs;
            self.push_tri(bot, first + sn as u32, first + s as u32);
        }
        for r in 0..(ring_starts.len() - 1) {
            let r0 = ring_starts[r];
            let r1 = ring_starts[r + 1];
            for s in 0..segs {
                let sn = (s + 1) % segs;
                self.push_quad(r0 + s as u32, r0 + sn as u32, r1 + sn as u32, r1 + s as u32);
            }
        }
        let last = *ring_starts.last().unwrap();
        for s in 0..segs {
            let sn = (s + 1) % segs;
            self.push_tri(top, last + s as u32, last + sn as u32);
        }
    }

    pub fn add_ellipsoid(
        &mut self,
        center: Vec3,
        radii: Vec3,
        segs: usize,
        rings: usize,
        rot_euler: (f32, f32, f32),
    ) {
        let mat = Mat4::from_translation(center)
            .mul_mat4(Mat4::from_euler_xyz(rot_euler))
            .mul_mat4(Mat4::from_scale(radii));
        self.add_uvsphere_mat(segs, rings, 1.0, mat);
    }

    /// Capped frustum/cone along local `Z` from `-depth/2` (`r1`) to `+depth/2` (`r2`).
    pub fn add_cone_mat(&mut self, segs: usize, r1: f32, r2: f32, depth: f32, mat: Mat4) {
        let segs = segs.max(3);
        let hz = depth * 0.5;
        let b_start = self.positions.len() as u32;
        for s in 0..segs {
            let a = TAU * (s as f32) / (segs as f32);
            self.push_vert(mat.transform_point(v3(a.cos() * r1, a.sin() * r1, -hz)));
        }
        let t_start = self.positions.len() as u32;
        for s in 0..segs {
            let a = TAU * (s as f32) / (segs as f32);
            self.push_vert(mat.transform_point(v3(a.cos() * r2, a.sin() * r2, hz)));
        }
        let c_bot = self.push_vert(mat.transform_point(v3(0.0, 0.0, -hz)));
        let c_top = self.push_vert(mat.transform_point(v3(0.0, 0.0, hz)));

        for s in 0..segs {
            let sn = (s + 1) % segs;
            let b0 = b_start + s as u32;
            let b1 = b_start + sn as u32;
            let t0 = t_start + s as u32;
            let t1 = t_start + sn as u32;
            self.push_quad(b0, b1, t1, t0);
            self.push_tri(c_bot, b1, b0);
            self.push_tri(c_top, t0, t1);
        }
    }

    pub fn add_cone(
        &mut self,
        center: Vec3,
        r1: f32,
        r2: f32,
        depth: f32,
        segs: usize,
        rot_euler: (f32, f32, f32),
    ) {
        let mat = Mat4::from_translation(center).mul_mat4(Mat4::from_euler_xyz(rot_euler));
        self.add_cone_mat(segs, r1, r2, depth, mat);
    }

    /// Sculpted multi-ring quad loft from `(cx, cy, cz, rx, ry)` rings.
    #[allow(clippy::too_many_arguments)]
    pub fn add_loft(
        &mut self,
        rings: &[(f32, f32, f32, f32, f32)],
        segs: usize,
        cap_bottom: bool,
        cap_top: bool,
        fold_freq: usize,
        fold_amp: f32,
        front_pinch: f32,
    ) {
        if rings.is_empty() {
            return;
        }
        let n_rings = rings.len();
        let mut ring_starts = Vec::with_capacity(n_rings);
        for (ri, &(cx, cy, cz, rx, ry)) in rings.iter().enumerate() {
            let t_v = (ri as f32) / (n_rings.saturating_sub(1).max(1) as f32);
            let fold_scale = if fold_amp > 0.0 { 1.0 - t_v * 0.78 } else { 0.0 };
            let start = self.positions.len() as u32;
            ring_starts.push(start);
            for si in 0..segs {
                let ang = (si as f32 / segs as f32) * TAU;
                let (sa, ca) = ang.sin_cos();
                let mut r_mod = 1.0;
                if fold_freq > 0 && fold_amp > 0.0 {
                    r_mod += fold_amp * fold_scale * (ang * fold_freq as f32).cos();
                }
                let mut y_push = 0.0;
                if front_pinch != 0.0 && sa < 0.0 {
                    y_push = -front_pinch * (-sa).powf(1.6) * (0.65 + 0.35 * (ang * 2.0).cos());
                }
                self.push_vert(v3(cx + ca * rx * r_mod, cy + sa * ry * r_mod + y_push, cz));
            }
        }

        for ri in 0..(n_rings - 1) {
            let r0 = ring_starts[ri];
            let r1 = ring_starts[ri + 1];
            for si in 0..segs {
                let sn = (si + 1) % segs;
                self.push_quad(r0 + si as u32, r0 + sn as u32, r1 + sn as u32, r1 + si as u32);
            }
        }
        if cap_bottom {
            let r0 = ring_starts[0];
            let (cx, cy, cz, _, _) = rings[0];
            let c_bot = self.push_vert(v3(cx, cy, cz));
            for si in 0..segs {
                let sn = (si + 1) % segs;
                self.push_tri(c_bot, r0 + sn as u32, r0 + si as u32);
            }
        }
        if cap_top {
            let rt = ring_starts[n_rings - 1];
            let (cx, cy, cz, _, _) = rings[n_rings - 1];
            let c_top = self.push_vert(v3(cx, cy, cz));
            for si in 0..segs {
                let sn = (si + 1) % segs;
                self.push_tri(c_top, rt + si as u32, rt + sn as u32);
            }
        }
    }

    pub fn add_sculpted_limb(
        &mut self,
        p0: Vec3,
        p1: Vec3,
        profile: &[(f32, f32, f32)],
        segs: usize,
    ) {
        let vec = p1 - p0;
        if vec.length() < 1e-4 || profile.is_empty() {
            return;
        }
        let z_axis = vec.normalized();
        let up_ref = if z_axis.y.abs() < 0.92 { Vec3::Y } else { Vec3::X };
        let x_axis = up_ref.cross(z_axis).normalized();
        let y_axis = z_axis.cross(x_axis).normalized();

        let mut ring_starts = Vec::with_capacity(profile.len());
        for &(t, rx, ry) in profile {
            let center = p0 + vec * t;
            let start = self.positions.len() as u32;
            ring_starts.push(start);
            for si in 0..segs {
                let ang = (si as f32 / segs as f32) * TAU;
                let pt = center + x_axis * (ang.cos() * rx) + y_axis * (ang.sin() * ry);
                self.push_vert(pt);
            }
        }

        for ri in 0..(ring_starts.len() - 1) {
            let r0 = ring_starts[ri];
            let r1 = ring_starts[ri + 1];
            for si in 0..segs {
                let sn = (si + 1) % segs;
                self.push_quad(r0 + si as u32, r0 + sn as u32, r1 + sn as u32, r1 + si as u32);
            }
        }

        let c0 = self.push_vert(p0 - z_axis * (profile[0].1 * 0.45));
        let c1 = self.push_vert(p1 + z_axis * (profile[profile.len() - 1].1 * 0.45));
        let first = ring_starts[0];
        let last = ring_starts[ring_starts.len() - 1];
        for si in 0..segs {
            let sn = (si + 1) % segs;
            self.push_tri(c0, first + sn as u32, first + si as u32);
            self.push_tri(c1, last + si as u32, last + sn as u32);
        }
    }

    pub fn add_limb(&mut self, p0: Vec3, p1: Vec3, r0: f32, r1: f32, segs: usize) {
        let r_mid = r0.max(r1) * 1.07;
        let r_low = (r0 * 0.35 + r1 * 0.65) * 1.02;
        let profile = [
            (0.00, r0 * 0.96, r0 * 0.96),
            (0.28, r_mid, r_mid * 1.04),
            (0.68, r_low, r_low),
            (1.00, r1 * 0.96, r1 * 0.96),
        ];
        self.add_sculpted_limb(p0, p1, &profile, segs);
    }

    pub fn add_limb_bone(&mut self, p0: Vec3, p1: Vec3, r_mid: f32, r_end: f32, segs: usize) {
        let vec = p1 - p0;
        let length = vec.length();
        if length < 1e-4 {
            return;
        }
        let rot = Mat3::rotation_between(Vec3::Z, vec.normalized());
        let mid = (p0 + p1) * 0.5;
        let shaft_mat = Mat4::from_mat3_translation(rot, mid);
        self.add_cone_mat(segs, r_mid * 1.15, r_mid * 1.05, length * 0.88, shaft_mat);
        for end_pt in [p0, p1] {
            for sx in [-1.0f32, 1.0] {
                let off = rot.mul_vec3(v3(sx * r_end * 0.45, 0.0, 0.0));
                self.add_ellipsoid(
                    end_pt + off,
                    v3(r_end * 0.78, r_end * 0.85, r_end * 0.78),
                    10,
                    7,
                    (0.0, 0.0, 0.0),
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_sculpted_cape(
        &mut self,
        y_back: f32,
        z_top: f32,
        width_top: f32,
        width_bot: f32,
        length: f32,
        thickness: f32,
        cols: usize,
        rows: usize,
    ) {
        let mut front_grid = Vec::with_capacity(rows);
        let mut back_grid = Vec::with_capacity(rows);
        for ri in 0..rows {
            let tv = ri as f32 / (rows - 1) as f32;
            let z = z_top - tv * length;
            let w = width_top + (width_bot - width_top) * tv.powf(0.85);
            let y_sweep = y_back + 0.04 * tv + 0.10 * tv.powf(1.5);
            let mut f_row = Vec::with_capacity(cols);
            let mut b_row = Vec::with_capacity(cols);
            for ci in 0..cols {
                let tu = (ci as f32 / (cols - 1) as f32) * 2.0 - 1.0;
                let x = tu * w * 0.5;
                let shoulder_wrap = -0.09 * (1.0 - tv) * (tu * tu);
                let fold = 0.024 * tv * (tu * PI * 2.5).cos();
                let z_hem = z - 0.028 * tv * (1.0 - tu * tu);
                let y = y_sweep + shoulder_wrap + fold;
                f_row.push(self.push_vert(v3(x, y - thickness * 0.5, z_hem)));
                b_row.push(self.push_vert(v3(x, y + thickness * 0.5, z_hem)));
            }
            front_grid.push(f_row);
            back_grid.push(b_row);
        }

        for ri in 0..(rows - 1) {
            for ci in 0..(cols - 1) {
                self.push_quad(
                    back_grid[ri][ci],
                    back_grid[ri + 1][ci],
                    back_grid[ri + 1][ci + 1],
                    back_grid[ri][ci + 1],
                );
                self.push_quad(
                    front_grid[ri][ci],
                    front_grid[ri][ci + 1],
                    front_grid[ri + 1][ci + 1],
                    front_grid[ri + 1][ci],
                );
            }
        }
        for ri in 0..(rows - 1) {
            self.push_quad(
                front_grid[ri][0],
                front_grid[ri + 1][0],
                back_grid[ri + 1][0],
                back_grid[ri][0],
            );
            self.push_quad(
                back_grid[ri][cols - 1],
                back_grid[ri + 1][cols - 1],
                front_grid[ri + 1][cols - 1],
                front_grid[ri][cols - 1],
            );
        }
        for ci in 0..(cols - 1) {
            self.push_quad(
                front_grid[0][ci],
                back_grid[0][ci],
                back_grid[0][ci + 1],
                front_grid[0][ci + 1],
            );
            self.push_quad(
                back_grid[rows - 1][ci],
                front_grid[rows - 1][ci],
                front_grid[rows - 1][ci + 1],
                back_grid[rows - 1][ci + 1],
            );
        }
    }

    pub fn add_sculpted_head(&mut self, hc: Vec3, s: f32, feminine: bool) {
        let w = if feminine { 0.92 } else { 1.0 };
        let rings = [
            (hc.x, hc.y + 0.010 * s, hc.z - 0.195 * s, 0.056 * w * s, 0.054 * s),
            (hc.x, hc.y + 0.006 * s, hc.z - 0.132 * s, 0.048 * w * s, 0.048 * s),
            (hc.x, hc.y - 0.022 * s, hc.z - 0.105 * s, 0.064 * w * s, 0.088 * s),
            (hc.x, hc.y - 0.010 * s, hc.z - 0.058 * s, 0.094 * w * s, 0.114 * s),
            (hc.x, hc.y - 0.008 * s, hc.z - 0.008 * s, 0.112 * w * s, 0.126 * s),
            (hc.x, hc.y - 0.014 * s, hc.z + 0.036 * s, 0.110 * w * s, 0.130 * s),
            (hc.x, hc.y + 0.002 * s, hc.z + 0.088 * s, 0.108 * w * s, 0.124 * s),
            (hc.x, hc.y + 0.010 * s, hc.z + 0.130 * s, 0.072 * w * s, 0.086 * s),
        ];
        self.add_loft(&rings, 16, true, true, 0, 0.0, 0.0);
        self.add_cone(
            hc + v3(0.0, -0.128 * s, -0.008 * s),
            0.024 * s,
            0.009 * s,
            0.052 * s,
            5,
            (deg(-14.0), 0.0, 0.0),
        );
        for sx in [-1.0f32, 1.0] {
            self.add_ellipsoid(
                hc + v3(sx * 0.108 * w * s, 0.004 * s, -0.008 * s),
                v3(0.018 * s, 0.026 * s, 0.036 * s),
                7,
                5,
                (0.0, 0.0, 0.0),
            );
        }
    }

    pub fn add_sculpted_boot(&mut self, ankle: Vec3, toe: Vec3, s: f32, armored: bool) {
        let cuff_r = (if armored { 0.066 } else { 0.060 }) * s;
        let rings = [
            (ankle.x, ankle.y, ankle.z + 0.005 * s, cuff_r * 0.90, cuff_r * 0.92),
            (ankle.x, ankle.y, ankle.z + 0.12 * s, cuff_r * 1.04, cuff_r * 1.06),
            (ankle.x, ankle.y, ankle.z + 0.19 * s, cuff_r * 1.12, cuff_r * 1.12),
            (ankle.x, ankle.y, ankle.z + 0.23 * s, cuff_r * 0.96, cuff_r * 0.96),
        ];
        self.add_loft(&rings, 12, true, true, 0, 0.0, 0.0);
        self.add_box(
            v3(ankle.x, ankle.y - 0.055 * s, 0.022 * s),
            v3(0.098 * s, 0.210 * s, 0.044 * s),
            (0.0, 0.0, 0.0),
        );
        self.add_ellipsoid(
            v3(ankle.x, ankle.y - 0.045 * s, 0.062 * s),
            v3(0.054 * s, 0.092 * s, 0.048 * s),
            10,
            7,
            (0.0, 0.0, 0.0),
        );
        self.add_ellipsoid(
            v3(toe.x, toe.y + 0.025 * s, 0.042 * s),
            v3(0.050 * s, 0.078 * s, 0.036 * s),
            10,
            7,
            (0.0, 0.0, 0.0),
        );
    }

    pub fn add_sculpted_hand(&mut self, wrist: Vec3, sx: f32, s: f32, armored: bool) {
        let cuff = (if armored { 0.052 } else { 0.044 }) * s;
        self.add_cone(
            wrist + v3(0.0, 0.01 * s, 0.045 * s),
            cuff * 0.85,
            cuff * 1.18,
            0.085 * s,
            10,
            (0.0, 0.0, 0.0),
        );
        self.add_box(
            wrist + v3(0.0, -0.025 * s, -0.022 * s),
            v3(0.058 * s, 0.064 * s, 0.068 * s),
            (deg(12.0), 0.0, 0.0),
        );
        self.add_ellipsoid(
            wrist + v3(-sx * 0.032 * s, -0.045 * s, -0.012 * s),
            v3(0.018 * s, 0.028 * s, 0.018 * s),
            6,
            5,
            (0.0, 0.0, 0.0),
        );
    }
}

/// Accumulates parts grouped by material index, computes normals, cubic UVs, and vertex patina.
pub struct ModelBuilder {
    pub materials: Vec<MaterialSpec>,
    parts_by_mat: HashMap<usize, Vec<(RawMesh, u16, bool)>>,
}

impl ModelBuilder {
    pub fn new() -> Self {
        Self { materials: Vec::new(), parts_by_mat: HashMap::new() }
    }

    pub fn add_material(&mut self, spec: MaterialSpec) -> usize {
        let idx = self.materials.len();
        self.materials.push(spec);
        idx
    }

    pub fn add_part(&mut self, mesh: RawMesh, mat_idx: usize, bone_idx: usize, smooth: bool) {
        self.parts_by_mat.entry(mat_idx).or_default().push((mesh, bone_idx as u16, smooth));
    }

    pub fn finalize(&self, uv_scale: f32) -> Vec<ExportPrimitive> {
        let key_dir = v3(-0.42, -0.52, 0.74).normalized();
        let mut prims = Vec::new();

        for mat_idx in 0..self.materials.len() {
            let Some(parts) = self.parts_by_mat.get(&mat_idx) else {
                continue;
            };
            let mat = &self.materials[mat_idx];
            let has_tex = mat.tex_name.is_some();
            let (base_col, dark_col) = mat.patina_palette(has_tex);
            let is_emissive = mat.is_emissive();

            let mut vertices = Vec::<ExportVertex>::new();
            let mut indices = Vec::<u32>::new();

            for (raw, joint, smooth) in parts {
                if raw.positions.is_empty() || raw.triangles.is_empty() {
                    continue;
                }
                let mut z_min = f32::INFINITY;
                let mut z_max = f32::NEG_INFINITY;
                for p in &raw.positions {
                    z_min = z_min.min(p.z);
                    z_max = z_max.max(p.z);
                }
                let z_span = (z_max - z_min).max(1e-3);

                let compute_color = |p: Vec3, n: Vec3| -> [u8; 4] {
                    if is_emissive {
                        return [255, 255, 255, 255];
                    }
                    let soft = 0.5
                        + 0.25 * (p.x * 7.3 + p.y * 5.1 + p.z * 9.7).sin()
                        + 0.25 * (p.x * 13.1 - p.z * 6.3 + p.y * 8.9).cos();
                    let z_norm = ((p.z - z_min) / z_span).clamp(0.0, 1.0);
                    let z_grad = 0.58 + 0.42 * z_norm.powf(0.72);
                    let ndotl = n.dot(key_dir).clamp(-1.0, 1.0);
                    let hemi = 0.56 + 0.44 * (0.5 + 0.5 * ndotl);
                    let up_rim = 0.88 + 0.18 * n.z.max(0.0);
                    let t = ((0.82 + 0.18 * soft) * z_grad * hemi * up_rim).clamp(0.16, 1.0);
                    let r = (dark_col[0] + (base_col[0] - dark_col[0]) * t).clamp(0.0, 1.0);
                    let g = (dark_col[1] + (base_col[1] - dark_col[1]) * t).clamp(0.0, 1.0);
                    let b = (dark_col[2] + (base_col[2] - dark_col[2]) * t).clamp(0.0, 1.0);
                    [
                        (r * 255.0).round() as u8,
                        (g * 255.0).round() as u8,
                        (b * 255.0).round() as u8,
                        255,
                    ]
                };

                let box_uv = |p: Vec3, n: Vec3| -> [f32; 2] {
                    let (ax, ay, az) = (n.x.abs(), n.y.abs(), n.z.abs());
                    if az >= ax && az >= ay {
                        [p.x * uv_scale, p.y * uv_scale]
                    } else if ax >= ay {
                        [p.y * uv_scale, p.z * uv_scale]
                    } else {
                        [p.x * uv_scale, p.z * uv_scale]
                    }
                };

                if *smooth {
                    let mut smooth_n = vec![Vec3::ZERO; raw.positions.len()];
                    for &[i0, i1, i2] in &raw.triangles {
                        let p0 = raw.positions[i0 as usize];
                        let p1 = raw.positions[i1 as usize];
                        let p2 = raw.positions[i2 as usize];
                        let fnrm = (p1 - p0).cross(p2 - p0);
                        smooth_n[i0 as usize] = smooth_n[i0 as usize] + fnrm;
                        smooth_n[i1 as usize] = smooth_n[i1 as usize] + fnrm;
                        smooth_n[i2 as usize] = smooth_n[i2 as usize] + fnrm;
                    }
                    let base_v = vertices.len() as u32;
                    for (vi, &p) in raw.positions.iter().enumerate() {
                        let n = smooth_n[vi].normalized();
                        vertices.push(ExportVertex {
                            pos: p,
                            normal: n,
                            uv: box_uv(p, n),
                            color: compute_color(p, n),
                            joint: *joint,
                        });
                    }
                    for &[i0, i1, i2] in &raw.triangles {
                        indices.push(base_v + i0);
                        indices.push(base_v + i1);
                        indices.push(base_v + i2);
                    }
                } else {
                    for &[i0, i1, i2] in &raw.triangles {
                        let p0 = raw.positions[i0 as usize];
                        let p1 = raw.positions[i1 as usize];
                        let p2 = raw.positions[i2 as usize];
                        let n = (p1 - p0).cross(p2 - p0).normalized();
                        let base_v = vertices.len() as u32;
                        for p in [p0, p1, p2] {
                            vertices.push(ExportVertex {
                                pos: p,
                                normal: n,
                                uv: box_uv(p, n),
                                color: compute_color(p, n),
                                joint: *joint,
                            });
                        }
                        indices.push(base_v);
                        indices.push(base_v + 1);
                        indices.push(base_v + 2);
                    }
                }
            }

            if !vertices.is_empty() && !indices.is_empty() {
                prims.push(ExportPrimitive { material_idx: mat_idx, vertices, indices });
            }
        }
        prims
    }
}
