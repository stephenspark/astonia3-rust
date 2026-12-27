//! Lightweight 3D linear algebra and Blender Z-up -> glTF 2.0 Y-up coordinate math.

use std::ops::{Add, Div, Mul, Neg, Sub};

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };
    pub const X: Self = Self { x: 1.0, y: 0.0, z: 0.0 };
    pub const Y: Self = Self { x: 0.0, y: 1.0, z: 0.0 };
    pub const Z: Self = Self { x: 0.0, y: 0.0, z: 1.0 };

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub const fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    #[inline]
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    #[inline]
    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    #[inline]
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    #[inline]
    pub fn normalized(self) -> Self {
        let l = self.length();
        if l > 1e-8 {
            self / l
        } else {
            Self::Z
        }
    }

    #[inline]
    pub fn lerp(self, o: Self, t: f32) -> Self {
        self + (o - self) * t
    }
}

impl Add for Vec3 {
    type Output = Self;
    #[inline]
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;
    #[inline]
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Neg for Vec3 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    #[inline]
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
}

impl Div<f32> for Vec3 {
    type Output = Self;
    #[inline]
    fn div(self, s: f32) -> Self {
        Self::new(self.x / s, self.y / s, self.z / s)
    }
}

#[inline]
pub const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

#[inline]
pub fn deg(d: f32) -> f32 {
    d.to_radians()
}

/// Column-major 3×3 matrix (`cols[0]`, `cols[1]`, `cols[2]`).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Mat3 {
    pub cols: [Vec3; 3],
}

impl Mat3 {
    pub const IDENTITY: Self = Self { cols: [Vec3::X, Vec3::Y, Vec3::Z] };

    /// Converts Blender Z-up (`-Y` front) to glTF Y-up (`+Z` front): `(x, y, z) -> (x, z, -y)`.
    pub const ZUP_TO_GLTF: Self = Self {
        cols: [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.0, 1.0, 0.0)],
    };

    #[inline]
    pub const fn from_cols(c0: Vec3, c1: Vec3, c2: Vec3) -> Self {
        Self { cols: [c0, c1, c2] }
    }

    #[inline]
    pub fn from_scale(s: Vec3) -> Self {
        Self::from_cols(v3(s.x, 0.0, 0.0), v3(0.0, s.y, 0.0), v3(0.0, 0.0, s.z))
    }

    #[inline]
    pub fn transpose(self) -> Self {
        let [c0, c1, c2] = self.cols;
        Self::from_cols(v3(c0.x, c1.x, c2.x), v3(c0.y, c1.y, c2.y), v3(c0.z, c1.z, c2.z))
    }

    #[inline]
    pub fn mul_vec3(self, v: Vec3) -> Vec3 {
        self.cols[0] * v.x + self.cols[1] * v.y + self.cols[2] * v.z
    }

    #[inline]
    pub fn mul_mat3(self, o: Self) -> Self {
        Self::from_cols(
            self.mul_vec3(o.cols[0]),
            self.mul_vec3(o.cols[1]),
            self.mul_vec3(o.cols[2]),
        )
    }

    /// Blender `Euler((rx, ry, rz), "XYZ").to_matrix()` = `Rz(rz) * Ry(ry) * Rx(rx)`.
    pub fn from_euler_xyz(e: (f32, f32, f32)) -> Self {
        let (sx, cx) = e.0.sin_cos();
        let (sy, cy) = e.1.sin_cos();
        let (sz, cz) = e.2.sin_cos();

        let rx = Self::from_cols(v3(1.0, 0.0, 0.0), v3(0.0, cx, sx), v3(0.0, -sx, cx));
        let ry = Self::from_cols(v3(cy, 0.0, -sy), v3(0.0, 1.0, 0.0), v3(sy, 0.0, cy));
        let rz = Self::from_cols(v3(cz, sz, 0.0), v3(-sz, cz, 0.0), v3(0.0, 0.0, 1.0));
        rz.mul_mat3(ry).mul_mat3(rx)
    }

    /// Shortest-arc rotation matrix rotating unit vector `from` to unit vector `to`.
    pub fn rotation_between(from: Vec3, to: Vec3) -> Self {
        let f = from.normalized();
        let t = to.normalized();
        let dot = f.dot(t).clamp(-1.0, 1.0);
        if dot > 0.99999 {
            return Self::IDENTITY;
        }
        if dot < -0.99999 {
            let ortho = if f.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
            let axis = f.cross(ortho).normalized();
            return Quat::from_axis_angle(axis, std::f32::consts::PI).to_mat3();
        }
        let axis = f.cross(t);
        let q = Quat::new(axis.x, axis.y, axis.z, 1.0 + dot).normalized();
        q.to_mat3()
    }

    /// Exact port of Blender's `vec_roll_to_mat3_normalized(nor, roll = 0.0)`.
    /// Maps bone local `+Y` to `nor` (head -> tail) in Blender Z-up armature space.
    pub fn blender_vec_roll_zero(nor: Vec3) -> Self {
        let n = nor.normalized();
        let theta = 1.0 + n.y;
        if theta > 1e-4 {
            let nx = n.x;
            let nz = n.z;
            let c0 = v3(1.0 - nx * nx / theta, -nx, -nx * nz / theta);
            let c1 = n;
            let c2 = v3(-nx * nz / theta, -nz, 1.0 - nz * nz / theta);
            Self::from_cols(c0, c1, c2)
        } else {
            // Special case when bone points straight along -Y: 180° around Z.
            Self::from_cols(v3(-1.0, 0.0, 0.0), v3(0.0, -1.0, 0.0), v3(0.0, 0.0, 1.0))
        }
    }
}

/// Column-major affine 4×4 matrix (`cols[col][row]`) matching glTF 2.0 memory layout.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Mat4 {
    pub cols: [[f32; 4]; 4],
}

impl Mat4 {
    #[inline]
    pub fn from_mat3_translation(m: Mat3, t: Vec3) -> Self {
        let [c0, c1, c2] = m.cols;
        Self {
            cols: [
                [c0.x, c0.y, c0.z, 0.0],
                [c1.x, c1.y, c1.z, 0.0],
                [c2.x, c2.y, c2.z, 0.0],
                [t.x, t.y, t.z, 1.0],
            ],
        }
    }

    #[inline]
    pub fn from_translation(t: Vec3) -> Self {
        Self::from_mat3_translation(Mat3::IDENTITY, t)
    }

    #[inline]
    pub fn from_scale(s: Vec3) -> Self {
        Self::from_mat3_translation(Mat3::from_scale(s), Vec3::ZERO)
    }

    #[inline]
    pub fn from_euler_xyz(e: (f32, f32, f32)) -> Self {
        Self::from_mat3_translation(Mat3::from_euler_xyz(e), Vec3::ZERO)
    }

    #[inline]
    pub fn mul_mat4(self, b: Self) -> Self {
        let mut out = [[0.0f32; 4]; 4];
        for c in 0..4 {
            for r in 0..4 {
                out[c][r] = self.cols[0][r] * b.cols[c][0]
                    + self.cols[1][r] * b.cols[c][1]
                    + self.cols[2][r] * b.cols[c][2]
                    + self.cols[3][r] * b.cols[c][3];
            }
        }
        Self { cols: out }
    }

    #[inline]
    pub fn transform_point(self, p: Vec3) -> Vec3 {
        v3(
            self.cols[0][0] * p.x + self.cols[1][0] * p.y + self.cols[2][0] * p.z + self.cols[3][0],
            self.cols[0][1] * p.x + self.cols[1][1] * p.y + self.cols[2][1] * p.z + self.cols[3][1],
            self.cols[0][2] * p.x + self.cols[1][2] * p.y + self.cols[2][2] * p.z + self.cols[3][2],
        )
    }

    /// Exact inverse for a rigid-body transform (orthonormal rotation + translation).
    #[inline]
    pub fn inverse_rigid(rot: Mat3, t: Vec3) -> Self {
        let inv_r = rot.transpose();
        let inv_t = -inv_r.mul_vec3(t);
        Self::from_mat3_translation(inv_r, inv_t)
    }

    #[inline]
    pub fn to_flat_array(self) -> [f32; 16] {
        [
            self.cols[0][0],
            self.cols[0][1],
            self.cols[0][2],
            self.cols[0][3],
            self.cols[1][0],
            self.cols[1][1],
            self.cols[1][2],
            self.cols[1][3],
            self.cols[2][0],
            self.cols[2][1],
            self.cols[2][2],
            self.cols[2][3],
            self.cols[3][0],
            self.cols[3][1],
            self.cols[3][2],
            self.cols[3][3],
        ]
    }
}

/// Unit quaternion `[x, y, z, w]` matching glTF 2.0 convention.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Quat {
    pub const IDENTITY: Self = Self { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }

    #[inline]
    pub const fn to_array(self) -> [f32; 4] {
        [self.x, self.y, self.z, self.w]
    }

    #[inline]
    pub fn normalized(self) -> Self {
        let len = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt();
        if len > 1e-8 {
            Self::new(self.x / len, self.y / len, self.z / len, self.w / len)
        } else {
            Self::IDENTITY
        }
    }

    pub fn from_axis_angle(axis: Vec3, angle: f32) -> Self {
        let a = axis.normalized();
        let (s, c) = (angle * 0.5).sin_cos();
        Self::new(a.x * s, a.y * s, a.z * s, c).normalized()
    }

    #[inline]
    pub fn mul(self, o: Self) -> Self {
        Self::new(
            self.w * o.x + self.x * o.w + self.y * o.z - self.z * o.y,
            self.w * o.y - self.x * o.z + self.y * o.w + self.z * o.x,
            self.w * o.z + self.x * o.y - self.y * o.x + self.z * o.w,
            self.w * o.w - self.x * o.x - self.y * o.y - self.z * o.z,
        )
    }

    /// Convert a proper 3×3 rotation matrix (column-major) into a unit quaternion.
    pub fn from_mat3(m: Mat3) -> Self {
        let [c0, c1, c2] = m.cols;
        let m00 = c0.x;
        let m11 = c1.y;
        let m22 = c2.z;
        let trace = m00 + m11 + m22;
        let q = if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            Self::new((c1.z - c2.y) / s, (c2.x - c0.z) / s, (c0.y - c1.x) / s, 0.25 * s)
        } else if m00 > m11 && m00 > m22 {
            let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
            Self::new(0.25 * s, (c1.x + c0.y) / s, (c2.x + c0.z) / s, (c1.z - c2.y) / s)
        } else if m11 > m22 {
            let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
            Self::new((c1.x + c0.y) / s, 0.25 * s, (c2.y + c1.z) / s, (c2.x - c0.z) / s)
        } else {
            let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
            Self::new((c2.x + c0.z) / s, (c2.y + c1.z) / s, 0.25 * s, (c0.y - c1.x) / s)
        };
        q.normalized()
    }

    pub fn from_euler_xyz(e: (f32, f32, f32)) -> Self {
        Self::from_mat3(Mat3::from_euler_xyz(e))
    }

    pub fn to_mat3(self) -> Mat3 {
        let q = self.normalized();
        let xx = q.x * q.x;
        let yy = q.y * q.y;
        let zz = q.z * q.z;
        let xy = q.x * q.y;
        let xz = q.x * q.z;
        let yz = q.y * q.z;
        let wx = q.w * q.x;
        let wy = q.w * q.y;
        let wz = q.w * q.z;
        Mat3::from_cols(
            v3(1.0 - 2.0 * (yy + zz), 2.0 * (xy + wz), 2.0 * (xz - wy)),
            v3(2.0 * (xy - wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz + wx)),
            v3(2.0 * (xz + wy), 2.0 * (yz - wx), 1.0 - 2.0 * (xx + yy)),
        )
    }
}

/// Convert a Blender Z-up point or normal `(x, y, z)` to glTF Y-up `(x, z, -y)`.
#[inline]
pub const fn zup_to_gltf(p: Vec3) -> Vec3 {
    Vec3::new(p.x, p.z, -p.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pelvis_bone_maps_to_identity_in_gltf() {
        let r_arm = Mat3::blender_vec_roll_zero(Vec3::Z);
        let r_gltf = Mat3::ZUP_TO_GLTF.mul_mat3(r_arm);
        let q = Quat::from_mat3(r_gltf);
        assert!(
            q.x.abs() < 1e-5
                && q.y.abs() < 1e-5
                && q.z.abs() < 1e-5
                && (q.w.abs() - 1.0).abs() < 1e-5
        );
    }

    #[test]
    fn wolf_minus_y_root_matches_blender_gltf() {
        let r_arm = Mat3::blender_vec_roll_zero(v3(0.0, -1.0, 0.0));
        let r_gltf = Mat3::ZUP_TO_GLTF.mul_mat3(r_arm);
        let q = Quat::from_mat3(r_gltf);
        let expected = 0.5_f32.sqrt();
        assert!(q.x.abs() < 1e-5);
        assert!((q.y.abs() - expected).abs() < 1e-4);
        assert!((q.z.abs() - expected).abs() < 1e-4);
        assert!(q.w.abs() < 1e-5);
    }
}
