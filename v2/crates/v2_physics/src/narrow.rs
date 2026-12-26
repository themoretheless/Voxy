//! Contact manifolds between two shapes. Everything is relative to the centre of shape A, so
//! precision does not depend on the distance from the world origin.
use crate::shape::Shape;
use v2_math::Vec3;

/// A face or edge axis has to be this much better to replace the preferred one.
const AXIS_TOLERANCE: f32 = 0.005;

#[derive(Clone, Copy, Debug, Default)]
pub struct ContactPoint {
    /// Contact position relative to the centre of A.
    pub pos: Vec3,
    /// Negative when the shapes overlap.
    pub separation: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Manifold {
    /// Unit vector from A to B.
    pub normal: Vec3,
    pub points: [ContactPoint; 4],
    pub count: usize,
}

impl Manifold {
    fn single(normal: Vec3, pos: Vec3, separation: f32) -> Self {
        let mut m = Self {
            normal,
            count: 1,
            ..Self::default()
        };
        m.points[0] = ContactPoint { pos, separation };
        m
    }

    pub fn retain(&mut self, mut keep: impl FnMut(ContactPoint) -> bool) {
        let mut n = 0;
        for i in 0..self.count {
            if keep(self.points[i]) {
                self.points[n] = self.points[i];
                n += 1;
            }
        }
        self.count = n;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Posed<'a> {
    pub shape: Shape,
    pub axes: &'a [Vec3; 3],
}

/// Points closer than `margin`, with `d` pointing from the centre of A to the centre of B.
pub fn collide(a: Posed, b: Posed, d: Vec3, margin: f32) -> Option<Manifold> {
    match (a.shape, b.shape) {
        (Shape::Sphere(ra), Shape::Sphere(rb)) => {
            let dist = d.length();
            let separation = dist - ra - rb;
            if separation > margin {
                return None;
            }
            let n = if dist > 1e-6 { d / dist } else { Vec3::Y };
            Some(Manifold::single(n, n * (ra + separation * 0.5), separation))
        }
        (Shape::Box(h), Shape::Sphere(r)) => box_sphere(h, a.axes, d, r, margin),
        (Shape::Sphere(r), Shape::Box(h)) => {
            let mut m = box_sphere(h, b.axes, -d, r, margin)?;
            m.normal = -m.normal;
            m.points[0].pos += d;
            Some(m)
        }
        (Shape::Box(ha), Shape::Box(hb)) => box_box(ha, a.axes, hb, b.axes, d, margin),
    }
}

fn box_sphere(h: Vec3, axes: &[Vec3; 3], d: Vec3, r: f32, margin: f32) -> Option<Manifold> {
    let half = h.to_array();
    let local = [d.dot(axes[0]), d.dot(axes[1]), d.dot(axes[2])];
    let mut closest = Vec3::ZERO;
    for i in 0..3 {
        closest += axes[i] * local[i].clamp(-half[i], half[i]);
    }
    let offset = d - closest;
    let dist = offset.length();
    if dist > 1e-5 {
        let separation = dist - r;
        return (separation <= margin)
            .then(|| Manifold::single(offset / dist, closest, separation));
    }
    // The centre is inside the box: leave through the nearest face.
    let depth = |i: usize| half[i] - local[i].abs();
    let i = (1..3).fold(0, |best, i| if depth(i) < depth(best) { i } else { best });
    let n = axes[i] * local[i].signum();
    Some(Manifold::single(n, d + n * depth(i), -depth(i) - r))
}

fn box_box(
    ha: Vec3,
    a: &[Vec3; 3],
    hb: Vec3,
    b: &[Vec3; 3],
    d: Vec3,
    margin: f32,
) -> Option<Manifold> {
    let (ea, eb) = (ha.to_array(), hb.to_array());
    let r = a.map(|x| b.map(|y| x.dot(y)));
    let da = a.map(|x| d.dot(x));
    let db = b.map(|x| d.dot(x));

    let mut face_a = (f32::MIN, 0);
    let mut face_b = (f32::MIN, 0);
    for i in 0..3 {
        let reach_a: f32 = ea[i] + (0..3).map(|j| eb[j] * r[i][j].abs()).sum::<f32>();
        let reach_b: f32 = eb[i] + (0..3).map(|j| ea[j] * r[j][i].abs()).sum::<f32>();
        let (sa, sb) = (da[i].abs() - reach_a, db[i].abs() - reach_b);
        if sa > margin || sb > margin {
            return None;
        }
        if sa > face_a.0 {
            face_a = (sa, i);
        }
        if sb > face_b.0 {
            face_b = (sb, i);
        }
    }

    let mut edge = (f32::MIN, 0, 0, Vec3::ZERO);
    for i in 0..3 {
        let (i1, i2) = ((i + 1) % 3, (i + 2) % 3);
        for j in 0..3 {
            let sin_sq = 1.0 - r[i][j] * r[i][j];
            // Nearly parallel edges are covered by the face axes.
            if sin_sq < 1e-4 {
                continue;
            }
            let (j1, j2) = ((j + 1) % 3, (j + 2) % 3);
            let inv = 1.0 / sin_sq.sqrt();
            let dist = (da[i2] * r[i1][j] - da[i1] * r[i2][j]).abs();
            let reach = ea[i1] * r[i2][j].abs()
                + ea[i2] * r[i1][j].abs()
                + eb[j1] * r[i][j2].abs()
                + eb[j2] * r[i][j1].abs();
            let s = (dist - reach) * inv;
            if s > margin {
                return None;
            }
            if s > edge.0 {
                edge = (s, i, j, a[i].cross(b[j]) * inv);
            }
        }
    }

    if edge.0 > face_a.0.max(face_b.0) + AXIS_TOLERANCE {
        let (separation, i, j, axis) = edge;
        let n = if axis.dot(d) < 0.0 { -axis } else { axis };
        let mut pa = Vec3::ZERO;
        let mut pb = d;
        for k in 0..3 {
            if k != i {
                pa += a[k] * (ea[k] * a[k].dot(n).signum());
            }
            if k != j {
                pb -= b[k] * (eb[k] * b[k].dot(n).signum());
            }
        }
        // Closest points of the two supporting edges.
        let (c, w) = (r[i][j], pb - pa);
        let (wa, wb) = (w.dot(a[i]), w.dot(b[j]));
        let denom = 1.0 - c * c;
        let s = ((wa - c * wb) / denom).clamp(-ea[i], ea[i]);
        let t = ((c * wa - wb) / denom).clamp(-eb[j], eb[j]);
        let pos = (pa + a[i] * s + pb + b[j] * t) * 0.5;
        return Some(Manifold::single(n, pos, separation));
    }

    if face_b.0 > face_a.0 + AXIS_TOLERANCE {
        let mut m = face_manifold(eb, b, face_b.1, ea, a, -d, margin)?;
        m.normal = -m.normal;
        for p in &mut m.points {
            p.pos += d;
        }
        Some(m)
    } else {
        face_manifold(ea, a, face_a.1, eb, b, d, margin)
    }
}

/// Clips the most opposed face of the incident box against face `axis` of the reference box,
/// which is centred at the origin.
fn face_manifold(
    ref_half: [f32; 3],
    ref_axes: &[Vec3; 3],
    axis: usize,
    inc_half: [f32; 3],
    inc_axes: &[Vec3; 3],
    d: Vec3,
    margin: f32,
) -> Option<Manifold> {
    let sign = if d.dot(ref_axes[axis]) < 0.0 {
        -1.0
    } else {
        1.0
    };
    let n = ref_axes[axis] * sign;

    let facing = inc_axes.map(|x| x.dot(n));
    let k = (1..3).fold(0, |best, i| {
        if facing[i].abs() > facing[best].abs() + 1e-4 {
            i
        } else {
            best
        }
    });
    let (k1, k2) = ((k + 1) % 3, (k + 2) % 3);
    let center = d - inc_axes[k] * (inc_half[k] * facing[k].signum());
    let (u, v) = (inc_axes[k1] * inc_half[k1], inc_axes[k2] * inc_half[k2]);
    let mut poly = [Vec3::ZERO; 8];
    poly[..4].copy_from_slice(&[
        center + u + v,
        center - u + v,
        center - u - v,
        center + u - v,
    ]);
    let mut len = 4;
    for side in [(axis + 1) % 3, (axis + 2) % 3] {
        for dir in [ref_axes[side], -ref_axes[side]] {
            let mut out = [Vec3::ZERO; 8];
            let mut out_len = 0;
            for i in 0..len {
                let (p, q) = (poly[i], poly[(i + 1) % len]);
                let (dp, dq) = (p.dot(dir) - ref_half[side], q.dot(dir) - ref_half[side]);
                if dp <= 0.0 && out_len < 8 {
                    out[out_len] = p;
                    out_len += 1;
                }
                if (dp <= 0.0) != (dq <= 0.0) && out_len < 8 {
                    out[out_len] = p + (q - p) * (dp / (dp - dq));
                    out_len += 1;
                }
            }
            (poly, len) = (out, out_len);
        }
    }

    let mut found = [ContactPoint::default(); 8];
    let mut count = 0;
    for &p in &poly[..len] {
        let separation = p.dot(n) - ref_half[axis];
        if separation <= margin {
            // Halfway between the two surfaces.
            found[count] = ContactPoint {
                pos: p - n * (separation * 0.5),
                separation,
            };
            count += 1;
        }
    }
    (count > 0).then(|| reduce(n, &found[..count]))
}

/// Keeps the deepest point and the three that span the largest area with it.
fn reduce(normal: Vec3, found: &[ContactPoint]) -> Manifold {
    let mut m = Manifold {
        normal,
        ..Manifold::default()
    };
    if found.len() <= 4 {
        m.points[..found.len()].copy_from_slice(found);
        m.count = found.len();
        return m;
    }
    let best = |score: &dyn Fn(Vec3) -> f32| {
        let mut best = found[0];
        for &p in &found[1..] {
            if score(p.pos) > score(best.pos) + 1e-6 {
                best = p;
            }
        }
        best
    };
    let deepest = found.iter().fold(found[0], |best, &p| {
        if p.separation < best.separation - 1e-4 {
            p
        } else {
            best
        }
    });
    let far = best(&|p| (p - deepest.pos).length_sq());
    let side = normal.cross(far.pos - deepest.pos);
    let left = best(&|p| (p - deepest.pos).dot(side));
    let right = best(&|p| -(p - deepest.pos).dot(side));
    for p in [deepest, far, left, right] {
        if m.points[..m.count]
            .iter()
            .all(|q| (q.pos - p.pos).length_sq() > 1e-10)
        {
            m.points[m.count] = p;
            m.count += 1;
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::axes_of;
    use v2_math::Quat;

    const UNIT: Shape = Shape::Box(Vec3::new(0.5, 0.5, 0.5));

    fn hit(sa: Shape, qa: Quat, sb: Shape, qb: Quat, d: Vec3, margin: f32) -> Option<Manifold> {
        let (xa, xb) = (axes_of(qa), axes_of(qb));
        let a = Posed {
            shape: sa,
            axes: &xa,
        };
        let b = Posed {
            shape: sb,
            axes: &xb,
        };
        collide(a, b, d, margin)
    }

    #[test]
    fn face_contact_has_four_corners() {
        let id = Quat::IDENTITY;
        let m = hit(UNIT, id, UNIT, id, Vec3::new(0.2, 0.99, 0.0), 0.0).unwrap();
        assert_eq!(m.count, 4);
        assert!((m.normal - Vec3::Y).length() < 1e-5);
        for p in &m.points {
            assert!((p.separation + 0.01).abs() < 1e-5);
            assert!((-0.301..=0.501).contains(&p.pos.x), "{p:?}");
        }
        // A box turned by 45 degrees gives an octagon, which is reduced to four points.
        let turned = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
        let m = hit(UNIT, id, UNIT, turned, Vec3::new(0.0, 0.99, 0.0), 0.0).unwrap();
        assert_eq!(m.count, 4);
    }

    #[test]
    fn crossed_edges_touch_in_one_point() {
        let q = std::f32::consts::FRAC_PI_4;
        let half = 0.5f32.sqrt();
        let d = Vec3::new(0.1, 2.0 * half - 0.01, 0.2);
        let (a, b) = (Quat::from_rotation_x(q), Quat::from_rotation_z(q));
        let m = hit(UNIT, a, UNIT, b, d, 0.0).unwrap();
        assert_eq!(m.count, 1);
        assert!((m.normal - Vec3::Y).length() < 1e-4);
        assert!((m.points[0].separation + 0.01).abs() < 1e-4);
        let expected = Vec3::new(0.1, half - 0.005, 0.0);
        assert!((m.points[0].pos - expected).length() < 1e-3, "{m:?}");
    }

    #[test]
    fn order_of_shapes_only_flips_the_contact() {
        let mut seed = 7u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
        };
        let mut touching = 0;
        for i in 0..4000 {
            let mut vec = || Vec3::new(rnd(), rnd(), rnd());
            let (ha, hb) = (
                vec().abs() + Vec3::splat(0.1),
                vec().abs() + Vec3::splat(0.1),
            );
            let qa = Quat::from_axis_angle(vec(), vec().x * 3.0);
            let qb = Quat::from_axis_angle(vec(), vec().x * 3.0);
            let d = vec() * 1.5;
            let other = if i % 2 == 0 {
                Shape::Box(hb)
            } else {
                Shape::Sphere(hb.x)
            };
            let ab = hit(Shape::Box(ha), qa, other, qb, d, 0.02);
            let ba = hit(other, qb, Shape::Box(ha), qa, -d, 0.02);
            assert_eq!(ab.is_some(), ba.is_some());
            let (Some(ab), Some(ba)) = (ab, ba) else {
                continue;
            };
            touching += 1;
            let depth = |m: &Manifold| {
                m.points[..m.count]
                    .iter()
                    .fold(f32::MAX, |s, p| s.min(p.separation))
            };
            assert!((depth(&ab) - depth(&ba)).abs() < 0.02, "{ab:?} {ba:?}");
            // Moving B out along the normal by the depth must separate the shapes.
            let out = d + ab.normal * (0.001 - depth(&ab));
            let left = hit(Shape::Box(ha), qa, other, qb, out, 0.0);
            assert!(left.is_none_or(|m| depth(&m) > -0.001), "{ab:?} {left:?}");
        }
        assert!(touching > 500);
    }
}
