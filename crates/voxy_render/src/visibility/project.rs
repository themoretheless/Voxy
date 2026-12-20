//! Clip-space bounds under the exact transform sent to the vertex shader.
use crate::SceneMesh;
use glam::{Mat4, Vec2, Vec3, Vec4};

/// A local, axis-aligned domain. Include all possible vertices of the current
/// pose and all levels. A bind-pose box alone is unsafe for moving geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneBounds {
    pub min: Vec3,
    pub max: Vec3,
}

/// Screen extent before clipping to the viewport. Use the unclipped extent
/// for detail selection so a large object stays detailed as it exits a view.
#[derive(Clone, Copy, Debug)]
pub struct ScreenBounds {
    pub(crate) min: Vec2,
    pub(crate) max: Vec2,
    pub(super) nearest: f32,
    pub(super) farthest: f32,
}

impl ScreenBounds {
    pub(super) const UNCERTAIN: Self = Self {
        min: Vec2::NEG_INFINITY,
        max: Vec2::INFINITY,
        nearest: f32::NEG_INFINITY,
        farthest: f32::INFINITY,
    };

    /// Conservative depth interval in the same NDC units as the projection.
    #[must_use]
    pub fn depth_range(self) -> [f32; 2] {
        [self.nearest, self.farthest]
    }

    /// Infinity signals a near-plane intersection or unreliable projection.
    #[must_use]
    pub fn extent_px(self) -> Vec2 {
        self.max - self.min
    }

    #[must_use]
    pub fn diameter_px(self) -> f32 {
        self.extent_px().max_element()
    }
}

impl SceneBounds {
    #[must_use]
    pub fn from_mesh(mesh: &SceneMesh) -> Self {
        Self::from_positions(mesh.vertices().iter().map(|v| Vec3::from(v.position)))
    }

    #[must_use]
    pub fn from_positions(points: impl IntoIterator<Item = Vec3>) -> Self {
        let mut result = Self {
            min: Vec3::INFINITY,
            max: Vec3::NEG_INFINITY,
        };
        for p in points {
            if !p.is_finite() {
                return Self {
                    min: Vec3::NEG_INFINITY,
                    max: Vec3::INFINITY,
                };
            }
            result.min = result.min.min(p);
            result.max = result.max.max(p);
        }
        result
    }

    /// None only for a proven rejection by a homogeneous WebGPU clip plane.
    /// Ambiguous transforms and eye-plane crossings retain full detail.
    #[must_use]
    pub fn project(self, mvp: Mat4, viewport: [u32; 2]) -> Option<ScreenBounds> {
        if viewport.contains(&0)
            || !mvp.is_finite()
            || mvp.to_cols_array().iter().any(|v| v.abs() > f32::MAX / 4.)
            || !self.min.is_finite()
            || !self.max.is_finite()
            || self.min.cmpgt(self.max).any()
        {
            return Some(ScreenBounds::UNCERTAIN);
        }
        let magnitude = self.min.abs().max(self.max.abs());
        let scale = mvp.abs() * magnitude.extend(1.);
        // Absolute product sums account for cancellation, including large
        // model translations. The guard covers both FMA and split multiply-add.
        if !scale.is_finite() || scale.max_element() > f32::MAX / 8. {
            return Some(ScreenBounds::UNCERTAIN);
        }
        let error = scale * (16. * f32::EPSILON) + Vec4::splat(f32::MIN_POSITIVE * 16.);
        let half = Vec2::new(viewport[0] as f32, viewport[1] as f32) * 0.5;
        let center = self.min * 0.5 + self.max * 0.5;
        let radius = self.max * 0.5 - self.min * 0.5;
        let c = mvp * center.extend(1.);
        // Evaluate the six support points in local space. Never divide by w
        // until the entire box is in front of the eye. Keep a one-pixel rim.
        let w = mvp.row(3).truncate();
        let pad = (c.w.abs() + w.abs().dot(radius) + error.w) / half;
        let x = mvp.row(0).truncate();
        let y = mvp.row(1).truncate();
        let z = mvp.row(2).truncate();
        let outside =
            |normal: Vec3, offset: f32, guard: f32| offset + normal.abs().dot(radius) < -guard;
        if outside(x + w, c.x + c.w, error.x + error.w + pad.x)
            || outside(w - x, c.w - c.x, error.x + error.w + pad.x)
            || outside(y + w, c.y + c.w, error.y + error.w + pad.y)
            || outside(w - y, c.w - c.y, error.y + error.w + pad.y)
            || outside(z, c.z, error.z)
            || outside(w - z, c.w - c.z, error.z + error.w)
        {
            return None;
        }
        let min_w = c.w - w.abs().dot(radius) - error.w;
        if min_w <= 0. || c.z - z.abs().dot(radius) <= error.z {
            return Some(ScreenBounds::UNCERTAIN);
        }
        let mut lo = Vec3::INFINITY;
        let mut hi = Vec3::NEG_INFINITY;
        // Linear-fractional extrema over a box of strictly positive w are
        // attained at corners. Reuse products across the eight evaluations.
        for x in [self.min.x, self.max.x] {
            let a = mvp.x_axis * x + mvp.w_axis;
            for y in [self.min.y, self.max.y] {
                let b = mvp.y_axis * y + a;
                for z in [self.min.z, self.max.z] {
                    let p = mvp.z_axis * z + b;
                    let q = p.truncate() / p.w;
                    if !q.is_finite() || p.w <= error.w {
                        return Some(ScreenBounds::UNCERTAIN);
                    }
                    lo = lo.min(q);
                    hi = hi.max(q);
                }
            }
        }
        let margin = (error.truncate() + lo.abs().max(hi.abs()) * error.w) / min_w;
        let guard = margin.truncate() * half + Vec2::ONE;
        let depth_guard = margin.z + 8. * f32::EPSILON;
        Some(ScreenBounds {
            min: (lo.truncate() + 1.) * half - guard,
            max: (hi.truncate() + 1.) * half + guard,
            nearest: lo.z - depth_guard,
            farthest: hi.z + depth_guard,
        })
    }
}
