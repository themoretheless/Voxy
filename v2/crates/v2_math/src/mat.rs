use crate::{Quat, Vec3, Vec4};
use std::ops::Mul;

/// Column-major 3x3 matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat3 {
    pub cols: [[f32; 3]; 3],
}

impl Mat3 {
    pub const IDENTITY: Self = Self {
        cols: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };

    #[inline]
    pub fn from_quat(q: Quat) -> Self {
        let q = q.normalize();
        let (x, y, z, w) = (q.x, q.y, q.z, q.w);
        let xx = x * x;
        let yy = y * y;
        let zz = z * z;
        let xy = x * y;
        let xz = x * z;
        let yz = y * z;
        let wx = w * x;
        let wy = w * y;
        let wz = w * z;
        Self {
            cols: [
                [1.0 - 2.0 * (yy + zz), 2.0 * (xy + wz), 2.0 * (xz - wy)],
                [2.0 * (xy - wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz + wx)],
                [2.0 * (xz + wy), 2.0 * (yz - wx), 1.0 - 2.0 * (xx + yy)],
            ],
        }
    }
}

/// Column-major 4x4 matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4 {
    pub cols: [[f32; 4]; 4],
}

impl Default for Mat4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Self = Self {
        cols: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };

    #[inline]
    pub const fn from_cols(cols: [[f32; 4]; 4]) -> Self {
        Self { cols }
    }

    #[inline]
    pub const fn from_translation(t: Vec3) -> Self {
        Self {
            cols: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [t.x, t.y, t.z, 1.0],
            ],
        }
    }

    #[inline]
    pub const fn from_scale(s: Vec3) -> Self {
        Self {
            cols: [
                [s.x, 0.0, 0.0, 0.0],
                [0.0, s.y, 0.0, 0.0],
                [0.0, 0.0, s.z, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    #[inline]
    pub fn from_quat(q: Quat) -> Self {
        let r = Mat3::from_quat(q);
        Self {
            cols: [
                [r.cols[0][0], r.cols[0][1], r.cols[0][2], 0.0],
                [r.cols[1][0], r.cols[1][1], r.cols[1][2], 0.0],
                [r.cols[2][0], r.cols[2][1], r.cols[2][2], 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    #[inline]
    pub fn from_trs(translation: Vec3, rotation: Quat, scale: Vec3) -> Self {
        let r = Mat3::from_quat(rotation);
        Self {
            cols: [
                [
                    r.cols[0][0] * scale.x,
                    r.cols[0][1] * scale.x,
                    r.cols[0][2] * scale.x,
                    0.0,
                ],
                [
                    r.cols[1][0] * scale.y,
                    r.cols[1][1] * scale.y,
                    r.cols[1][2] * scale.y,
                    0.0,
                ],
                [
                    r.cols[2][0] * scale.z,
                    r.cols[2][1] * scale.z,
                    r.cols[2][2] * scale.z,
                    0.0,
                ],
                [translation.x, translation.y, translation.z, 1.0],
            ],
        }
    }

    /// Right-handed Y-up perspective matrix mapping depth to `[0, 1]` (wgpu convention).
    pub fn perspective_rh_z01(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> Self {
        let f = 1.0 / (fov_y_rad * 0.5).tan();
        let inv = 1.0 / (near - far);
        Self {
            cols: [
                [f / aspect.max(1e-4), 0.0, 0.0, 0.0],
                [0.0, f, 0.0, 0.0],
                [0.0, 0.0, far * inv, -1.0],
                [0.0, 0.0, far * near * inv, 0.0],
            ],
        }
    }

    /// Right-handed orthographic projection mapping depth to `[0, 1]` (wgpu convention).
    pub fn orthographic_rh_z01(
        left: f32,
        right: f32,
        bottom: f32,
        top: f32,
        near: f32,
        far: f32,
    ) -> Self {
        let rml = right - left;
        let tmb = top - bottom;
        let fmn = far - near;
        Self {
            cols: [
                [2.0 / rml, 0.0, 0.0, 0.0],
                [0.0, 2.0 / tmb, 0.0, 0.0],
                [0.0, 0.0, -1.0 / fmn, 0.0],
                [
                    -(right + left) / rml,
                    -(top + bottom) / tmb,
                    -near / fmn,
                    1.0,
                ],
            ],
        }
    }

    /// Right-handed look-at view matrix.
    pub fn look_at_rh(eye: Vec3, target: Vec3, up: Vec3) -> Self {
        let f = (target - eye).normalize_or_zero();
        let s = f.cross(up).normalize_or_zero();
        let u = s.cross(f);
        Self {
            cols: [
                [s.x, u.x, -f.x, 0.0],
                [s.y, u.y, -f.y, 0.0],
                [s.z, u.z, -f.z, 0.0],
                [-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0],
            ],
        }
    }

    #[inline]
    pub fn mul_vec4(self, v: Vec4) -> Vec4 {
        Vec4::new(
            self.cols[0][0] * v.x
                + self.cols[1][0] * v.y
                + self.cols[2][0] * v.z
                + self.cols[3][0] * v.w,
            self.cols[0][1] * v.x
                + self.cols[1][1] * v.y
                + self.cols[2][1] * v.z
                + self.cols[3][1] * v.w,
            self.cols[0][2] * v.x
                + self.cols[1][2] * v.y
                + self.cols[2][2] * v.z
                + self.cols[3][2] * v.w,
            self.cols[0][3] * v.x
                + self.cols[1][3] * v.y
                + self.cols[2][3] * v.z
                + self.cols[3][3] * v.w,
        )
    }

    #[inline]
    pub fn transform_point(self, p: Vec3) -> Vec3 {
        self.mul_vec4(p.extend(1.0)).truncate()
    }

    #[inline]
    pub fn project_point(self, p: Vec3) -> Vec3 {
        let v = self.mul_vec4(p.extend(1.0));
        if v.w.abs() > 1e-8 {
            v.truncate() / v.w
        } else {
            v.truncate()
        }
    }

    /// Gauss-Jordan inverse for general 4x4 matrices (returns `IDENTITY` if singular).
    pub fn inverse(self) -> Self {
        let mut a = [[0.0f64; 8]; 4];
        for (r, row) in a.iter_mut().enumerate() {
            for (c, col) in self.cols.iter().enumerate() {
                row[c] = col[r] as f64;
            }
            row[4 + r] = 1.0;
        }
        for i in 0..4 {
            let mut pivot = i;
            let mut max_val = a[i][i].abs();
            for (r, row) in a.iter().enumerate().skip(i + 1) {
                if row[i].abs() > max_val {
                    max_val = row[i].abs();
                    pivot = r;
                }
            }
            if max_val < 1e-12 {
                return Self::IDENTITY;
            }
            a.swap(i, pivot);
            let div = a[i][i];
            for v in &mut a[i] {
                *v /= div;
            }
            for r in 0..4 {
                if r == i {
                    continue;
                }
                let factor = a[r][i];
                let pivot_row = a[i];
                for c in 0..8 {
                    a[r][c] -= factor * pivot_row[c];
                }
            }
        }
        let mut out = [[0.0f32; 4]; 4];
        for (c, col) in out.iter_mut().enumerate() {
            for (r, v) in col.iter_mut().enumerate() {
                *v = a[r][4 + c] as f32;
            }
        }
        Self { cols: out }
    }

    #[inline]
    pub fn to_cols_array(self) -> [f32; 16] {
        let mut out = [0.0; 16];
        for c in 0..4 {
            for r in 0..4 {
                out[c * 4 + r] = self.cols[c][r];
            }
        }
        out
    }
}

impl Mul for Mat4 {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Self) -> Self {
        let mut cols = [[0.0; 4]; 4];
        for (c, col) in cols.iter_mut().enumerate() {
            let v = self.mul_vec4(Vec4::new(
                rhs.cols[c][0],
                rhs.cols[c][1],
                rhs.cols[c][2],
                rhs.cols[c][3],
            ));
            *col = v.to_array();
        }
        Self { cols }
    }
}
