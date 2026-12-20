//! Local-space clip planes shared by mesh clusters and voxel layers.
//! Reuse their coefficients for all boxes with the same view transform.
use super::SceneBounds;
use glam::{Mat4, Vec4};

pub(crate) struct Planes {
    equations: [Vec4; 6],
    error: Vec4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Clip {
    Inside,
    Outside,
    Partial,
}

impl Planes {
    pub(crate) fn new(m: Mat4) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|i| m.row(i));
        let error = x.abs().max(y.abs()).max(z.abs()).max(w.abs()) * (64. * f32::EPSILON);
        Self {
            equations: [w + x, w - x, w + y, w - y, z, w - z],
            error,
        }
    }

    pub(crate) fn classify(&self, b: SceneBounds) -> Clip {
        if !b.min.is_finite() || !b.max.is_finite() {
            return Clip::Partial;
        }
        let c = (b.min * 0.5 + b.max * 0.5).extend(1.);
        let half = (b.max * 0.5 - b.min * 0.5).extend(0.);
        let error =
            self.error.dot(b.min.abs().max(b.max.abs()).extend(1.)) + f32::MIN_POSITIVE * 64.;
        if !error.is_finite() || error > f32::MAX * f32::EPSILON {
            return Clip::Partial;
        }
        let mut inside = true;
        for &plane in &self.equations {
            let offset = plane.dot(c);
            let radius = plane.abs().dot(half) + error;
            if offset < -radius {
                return Clip::Outside;
            }
            inside &= offset >= radius;
        }
        if inside { Clip::Inside } else { Clip::Partial }
    }
}
