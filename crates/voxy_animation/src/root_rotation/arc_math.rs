//! The receipt version selects one evaluation for compilation, subdivision
//! and sampling. A mismatching receipt never falls back to another version.
use super::{DQuat, DVec3, Knot, RootRotationCurve, Shape};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub(crate) enum ArcMath {
    Native = 1,
    Portable = 2,
}

impl ArcMath {
    pub(crate) fn from_version(version: u32) -> Option<Self> {
        match version {
            1 => Some(Self::Native),
            2 => Some(Self::Portable),
            _ => None,
        }
    }

    pub(super) fn log(self, q: DQuat) -> DVec3 {
        let mut q = q.normalize();
        if q.w < 0. {
            q = -q;
        }
        let vector = DVec3::new(q.x, q.y, q.z);
        let length = vector.length();
        if length == 0. {
            return DVec3::ZERO;
        }
        let half = match self {
            Self::Native => length.atan2(q.w),
            Self::Portable => libm::atan2(length, q.w),
        };
        vector * (2. * half / length)
    }

    pub(super) fn rotation(self, axis: DVec3) -> DQuat {
        if self == Self::Native {
            return DQuat::from_scaled_axis(axis);
        }
        let angle = axis.length();
        if angle == 0. {
            return DQuat::IDENTITY;
        }
        let (s, c) = libm::sincos(0.5 * angle);
        let v = axis / angle * s;
        DQuat::from_xyzw(v.x, v.y, v.z, c)
    }
}

impl RootRotationCurve {
    pub(crate) fn set_arc_math(&mut self, math: ArcMath) {
        self.1 = math;
    }

    // The clip's version-1 cache and its storage budget remain unchanged.
    // Evaluate only the arcs actually visited in this interval from the
    // original normalized keys, before subdivision rounds the endpoints.
    pub(super) fn interval(&self, from: &Knot, to: &Knot) -> Shape {
        if self.1 == ArcMath::Portable && matches!(from.shape, Shape::Arc { .. }) {
            Shape::Arc {
                from: from.value,
                axis: self.1.log(from.value.conjugate() * to.value),
                math: self.1,
            }
        } else {
            from.shape.clone()
        }
    }
}
