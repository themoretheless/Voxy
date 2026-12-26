//! Protect a continuous texture chart when retriangulating a one-ring.
//! UVs, like positions, must form a single fan. Keep seams and folded charts.
use super::{Fan, MAX_RING, SceneMesh};
use glam::{DVec2, DVec3, Vec2};

pub(super) struct Chart {
    points: [DVec2; MAX_RING],
    sign: f64,
    pub(super) deviation: f64,
}

impl Chart {
    pub(super) fn new(mesh: &SceneMesh, center: usize, ids: &[u32], fan: &Fan) -> Option<Self> {
        let uv = |i: usize| Vec2::from(mesh.vertices()[i].uv).as_dvec2();
        let origin = uv(center);
        let mut points = [DVec2::ZERO; MAX_RING];
        let (mut uu, mut vv, mut uv_sum) = (0., 0., 0.);
        let (mut pu, mut pv) = (DVec3::ZERO, DVec3::ZERO);
        for (i, &id) in ids.iter().enumerate() {
            let d = uv(id as usize) - origin;
            points[i] = d;
            uu += d.x * d.x;
            vv += d.y * d.y;
            uv_sum += d.x * d.y;
            pu += fan.points[i] * d.x;
            pv += fan.points[i] * d.y;
        }

        // A constant patch, including a missing UV stream, stays constant.
        if uu + vv == 0. {
            return Some(Self {
                points,
                sign: 0.,
                deviation: 0.,
            });
        }
        let det = uu * vv - uv_sum * uv_sum;
        if det <= 1e-10 * (uu + vv).powi(2) {
            return None;
        }
        let sign = points[0].perp_dot(points[1]).signum();
        let mut crossings = 0;
        for i in 0..ids.len() {
            let a = points[i];
            let b = points[(i + 1) % ids.len()];
            if sign * a.perp_dot(b) <= 1e-7 * (a.length_squared() + b.length_squared()) {
                return None;
            }
            if a.y <= 0. && b.y > 0. {
                crossings += 1;
            }
        }
        if crossings != 1 {
            return None;
        }

        // Fit position as a function of UV. For any texel the affine term
        // is identical before and after the collapse. Both residuals are
        // convex combinations in this box, including the zero at the centre.
        // Its diagonal measures possible drift in object units, independent
        // of atlas resolution, translation and uniform UV scaling.
        let du = (pu * vv - pv * uv_sum) / det;
        let dv = (pv * uu - pu * uv_sum) / det;
        let mut low = DVec3::ZERO;
        let mut high = DVec3::ZERO;
        for (p, d) in fan.points.iter().zip(&points).take(ids.len()) {
            let r = *p - du * d.x - dv * d.y;
            low = low.min(r);
            high = high.max(r);
        }
        Some(Self {
            points,
            sign,
            deviation: (high - low).length(),
        })
    }

    pub(super) fn preserves(&self, destination: usize, len: usize) -> bool {
        if self.sign == 0. {
            return true;
        }
        let p = self.points[destination];
        (1..len - 1).all(|offset| {
            let a = self.points[(destination + offset) % len] - p;
            let b = self.points[(destination + offset + 1) % len] - p;
            self.sign * a.perp_dot(b) > 1e-7 * (a.length_squared() + b.length_squared())
        })
    }
}
