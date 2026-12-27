use crate::{Mat3, Mat4, Quat, Vec3};
use std::ops::Mul;

/// Three rows of a matrix whose fourth one is 0 0 0 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub rows: [[f32; 4]; 3],
}

impl Default for Affine {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl From<&Mat4> for Affine {
    fn from(m: &Mat4) -> Self {
        let row = |r: usize| std::array::from_fn(|c| m.cols[c][r]);
        Self {
            rows: std::array::from_fn(row),
        }
    }
}

impl Affine {
    pub const IDENTITY: Self = Self {
        rows: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ],
    };

    #[inline]
    pub fn from_trs(t: Vec3, rotation: Quat, s: Vec3) -> Self {
        let [x, y, z] = Mat3::from_quat(rotation).cols;
        Self {
            rows: [
                [x[0] * s.x, y[0] * s.y, z[0] * s.z, t.x],
                [x[1] * s.x, y[1] * s.y, z[1] * s.z, t.y],
                [x[2] * s.x, y[2] * s.y, z[2] * s.z, t.z],
            ],
        }
    }

    #[inline]
    pub fn point(&self, p: Vec3) -> Vec3 {
        self.vector(p) + self.origin()
    }

    /// Turns and scales without moving.
    #[inline]
    pub fn vector(&self, v: Vec3) -> Vec3 {
        let row = |r: [f32; 4]| r[0] * v.x + r[1] * v.y + r[2] * v.z;
        Vec3::new(row(self.rows[0]), row(self.rows[1]), row(self.rows[2]))
    }

    #[inline]
    pub fn origin(&self) -> Vec3 {
        Vec3::new(self.rows[0][3], self.rows[1][3], self.rows[2][3])
    }

    /// Where the unit vector of an axis ends up.
    #[inline]
    pub fn axis(&self, i: usize) -> Vec3 {
        Vec3::new(self.rows[0][i], self.rows[1][i], self.rows[2][i])
    }

    /// Below 0 when it mirrors, 0 when it leaves nothing of a volume.
    pub fn determinant(&self) -> f32 {
        self.axis(0).cross(self.axis(1)).dot(self.axis(2))
    }

    pub fn inverse(&self) -> Self {
        let [x, y, z] = [0, 1, 2].map(|i| self.axis(i));
        let scale = 1.0 / self.determinant();
        let rows = [y.cross(z), z.cross(x), x.cross(y)].map(|r| r * scale);
        let origin = self.origin();
        Self {
            rows: rows.map(|r| [r.x, r.y, r.z, -r.dot(origin)]),
        }
    }

    pub fn is_finite(&self) -> bool {
        self.rows.iter().flatten().all(|v| v.is_finite())
    }
}

impl Mul for Affine {
    type Output = Self;
    #[inline]
    fn mul(self, r: Self) -> Self {
        let row = |a: [f32; 4]| {
            let mut out: [f32; 4] = std::array::from_fn(|k| {
                a[0] * r.rows[0][k] + a[1] * r.rows[1][k] + a[2] * r.rows[2][k]
            });
            out[3] += a[3];
            out
        };
        Self {
            rows: self.rows.map(row),
        }
    }
}
