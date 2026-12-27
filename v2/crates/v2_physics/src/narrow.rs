//! Contact manifolds between two shapes. Everything is relative to the centre of shape A, so
//! precision does not depend on the distance from the world origin.
use crate::shape::Shape;
use v2_math::Vec3;

/// A face or edge axis has to be this much better to replace the preferred one.
pub const AXIS_TOLERANCE: f32 = 0.005;
/// Cosine of the largest angle at which a capsule still counts as lying on a face.
const LYING: f32 = 0.995;

#[derive(Clone, Copy, Debug, Default)]
pub struct ContactPoint {
    /// Contact position relative to the centre of A, halfway between the two surfaces.
    pub pos: Vec3,
    /// Negative when the shapes overlap.
    pub separation: f32,
}

/// Contact points with a common normal. The solver takes up to four, a cut polygon can have more.
#[derive(Clone, Copy, Debug)]
pub struct Manifold<const N: usize = 4> {
    /// Unit vector from A to B.
    pub normal: Vec3,
    pub points: [ContactPoint; N],
    pub count: usize,
}

impl<const N: usize> Manifold<N> {
    pub fn new(normal: Vec3, points: &[ContactPoint]) -> Self {
        let mut m = Self {
            normal,
            points: [ContactPoint::default(); N],
            count: points.len(),
        };
        m.points[..points.len()].copy_from_slice(points);
        m
    }

    pub fn single(normal: Vec3, pos: Vec3, separation: f32) -> Self {
        Self::new(normal, &[ContactPoint { pos, separation }])
    }

    pub fn found(&self) -> &[ContactPoint] {
        &self.points[..self.count]
    }

    /// The same contact with A and B exchanged. `d` points from the new A to the new B.
    pub fn flipped(mut self, d: Vec3) -> Self {
        self.normal = -self.normal;
        for p in &mut self.points {
            p.pos += d;
        }
        self
    }

    /// The same for a body that stays in the XY plane, or `None` when that cannot give way because
    /// the other one lies before or behind it.
    pub fn leveled(mut self) -> Option<Self> {
        let Vec3 { x, y, z } = self.normal;
        if z != 0.0 {
            self.normal = Vec3::new(x, y, 0.0).normalize_or_zero();
        }
        (z.abs() <= 0.5).then_some(self)
    }

    /// Separation of the deepest point.
    pub fn depth(&self) -> f32 {
        let least = |d: f32, p: &ContactPoint| d.min(p.separation);
        self.found().iter().fold(f32::MAX, least)
    }

    /// Whether a capsule lies along the other shape instead of dipping into it somewhere between
    /// the two points or beyond them.
    fn lies(&self, nearest: f32) -> bool {
        self.count == 2 && self.depth() < nearest + 0.001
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
    pub shape: &'a Shape,
    pub axes: &'a [Vec3; 3],
}

impl Posed<'_> {
    /// A sphere or capsule is everything within a radius of the line from `-u` to `u`.
    fn line(&self) -> (Vec3, f32) {
        match *self.shape {
            Shape::Capsule { half, radius } => (self.axes[1] * half, radius),
            _ => (Vec3::ZERO, self.shape.inner_radius()),
        }
    }
}

/// Points closer than `margin`, with `d` pointing from the centre of A to the centre of B. Meshes
/// have a finder of their own.
pub fn collide(a: Posed, b: Posed, d: Vec3, margin: f32) -> Option<Manifold> {
    match (a.shape, b.shape) {
        (Shape::Mesh { .. }, _) | (_, Shape::Mesh { .. }) => None,
        (&Shape::Box(ha), &Shape::Box(hb)) => box_box(ha, a.axes, hb, b.axes, d, margin),
        (&Shape::Box(h), _) => box_line(h, a.axes, b.line(), d, margin),
        (_, &Shape::Box(h)) => Some(box_line(h, b.axes, a.line(), -d, margin)?.flipped(d)),
        _ => line_line(a.line(), b.line(), d, margin),
    }
}

/// Where the lines from `-ua` to `ua` and, around `d`, from `-ub` to `ub` come closest to each
/// other, as parts of `ua` and `ub`.
pub fn nearest(ua: Vec3, ub: Vec3, d: Vec3) -> (f32, f32) {
    let (aa, bb, ab) = (ua.length_sq(), ub.length_sq(), ua.dot(ub));
    let start = part(ua.dot(d) * bb - ub.dot(d) * ab, aa * bb - ab * ab).clamp(-1.0, 1.0);
    let t = part(ab * start - ub.dot(d), bb).clamp(-1.0, 1.0);
    (part(ua.dot(d) + ab * t, aa).clamp(-1.0, 1.0), t)
}

/// Distance between two shapes and the direction from A to B in which a plane fits in between.
/// Boxes can be further apart than such planes tell. Negative when the shapes overlap.
pub fn gap(a: Posed, b: Posed, d: Vec3) -> Option<(f32, Vec3)> {
    let flip = |(apart, n): (f32, Vec3)| (apart, -n);
    Some(match (a.shape, b.shape) {
        (Shape::Mesh { .. }, _) | (_, Shape::Mesh { .. }) => return None,
        (&Shape::Box(ha), &Shape::Box(hb)) => {
            let s = planes(ha, a.axes, hb, b.axes, d, f32::INFINITY)?;
            let along = |n: Vec3| n * n.dot(d).signum();
            let mut best = (s.face_a.0, along(a.axes[s.face_a.1]));
            for other in [
                (s.face_b.0, along(b.axes[s.face_b.1])),
                (s.edge.0, along(s.edge.3)),
            ] {
                if other.0 > best.0 {
                    best = other;
                }
            }
            best
        }
        (&Shape::Box(h), _) => {
            let (u, r) = b.line();
            let (dist, n, _) = box_to_line(h, a.axes, u, d);
            (dist - r, mul(a.axes, n))
        }
        (_, &Shape::Box(_)) => flip(gap(b, a, -d)?),
        _ => {
            let ((ua, ra), (ub, rb)) = (a.line(), b.line());
            let (s, t) = nearest(ua, ub, d);
            let offset = d + ub * t - ua * s;
            (offset.length() - ra - rb, offset.normalize_or_zero())
        }
    })
}

/// The part of `way` after which a shape B comes within `margin` of A without turning, and the
/// direction from A to B there.
pub fn cast(a: Posed, b: Posed, from: Vec3, way: Vec3, margin: f32) -> Option<(f32, Vec3)> {
    let mut t = 0.0;
    // Before the plane between the shapes is reached they cannot meet. Then there is another one,
    // or there is none left.
    for _ in 0..32 {
        let (apart, n) = gap(a, b, from + way * t)?;
        if apart <= margin {
            return Some((t, n));
        }
        t += (apart - 0.5 * margin) / -way.dot(n);
        if !(0.0..=1.0).contains(&t) {
            return None;
        }
    }
    None
}

/// Two shapes that are everything within a radius of a line.
pub fn line_line(
    (ua, ra): (Vec3, f32),
    (ub, rb): (Vec3, f32),
    d: Vec3,
    margin: f32,
) -> Option<Manifold> {
    let (aa, bb, ab) = (ua.length_sq(), ub.length_sq(), ua.dot(ub));
    let on_a = |t: f32| part(ua.dot(d) + ab * t, aa).clamp(-1.0, 1.0);
    let on_b = |s: f32| part(ab * s - ub.dot(d), bb).clamp(-1.0, 1.0);
    let (_, t) = nearest(ua, ub, d);
    let offset = d + ub * t - ua * on_a(t);
    let dist = offset.length();
    if dist - ra - rb > margin {
        return None;
    }
    let n = if dist > 1e-6 {
        offset / dist
    } else {
        // The lines cross or both shapes are balls at one point.
        let across = ua.cross(ub).normalize_or_zero();
        if across == Vec3::ZERO {
            Vec3::Y
        } else {
            across
        }
    };
    let point = |t: f32| {
        let p = ua * on_a(t);
        let separation = (d + ub * t - p).dot(n) - ra - rb;
        let pos = p + n * (ra + separation * 0.5);
        ContactPoint { pos, separation }
    };
    // Capsules side by side touch at both ends of the part they share.
    let ends = [on_b(-1.0), on_b(1.0)];
    let side_by_side = aa * bb - ab * ab < 0.01 * aa * bb;
    if side_by_side && (ends[1] - ends[0]).abs() * bb.sqrt() > 0.1 * ra.max(rb) {
        let both = reduce(n, &ends.map(point));
        if both.lies(dist - ra - rb) && both.found().iter().all(|p| p.separation <= margin) {
            return Some(both);
        }
    }
    Some(reduce(n, &[point(t)]))
}

/// `a / b`, or zero for a line without a length.
pub fn part(a: f32, b: f32) -> f32 {
    if b > 1e-12 { a / b } else { 0.0 }
}

/// A box against a sphere or capsule around `d`.
fn box_line(
    half: Vec3,
    axes: &[Vec3; 3],
    (u, r): (Vec3, f32),
    d: Vec3,
    margin: f32,
) -> Option<Manifold> {
    let (dist, n, (c, u, p)) = box_to_line(half, axes, u, d);
    if dist - r > margin {
        return None;
    }
    let (h, up) = (half.to_array(), n.to_array());
    let i = (1..3).fold(0, |b, i| if up[i].abs() > up[b].abs() { i } else { b });
    let lying = (u != Vec3::ZERO && up[i].abs() > LYING).then(|| {
        let [face, s, t] = [0, 1, 2].map(|k| UNIT[(i + k) % 3]);
        let (hs, ht) = (h[(i + 1) % 3], h[(i + 2) % 3]);
        let sides = [(s, hs), (-s, hs), (t, ht), (-t, ht)];
        clip(
            face * up[i].signum(),
            h[i],
            &sides,
            &[c - u, c + u],
            r,
            margin,
        )
    });
    let lying = lying.flatten().map(|m| reduce(m.normal, m.found()));
    let mut m = match lying {
        Some(m) if m.lies(dist - r) => m,
        _ => Manifold::single(n, p - n * (0.5 * (dist + r)), dist - r),
    };
    m.normal = mul(axes, m.normal);
    for point in &mut m.points[..m.count] {
        point.pos = mul(axes, point.pos);
    }
    Some(m)
}

/// Distance from a box to a line around `d` and its direction, then centre and half length of the
/// line and its nearest point, all in the frame of the box.
#[inline]
fn box_to_line(half: Vec3, axes: &[Vec3; 3], u: Vec3, d: Vec3) -> (f32, Vec3, (Vec3, Vec3, Vec3)) {
    let (c, u) = (along(d, axes), along(u, axes));
    let p = c + u * nearest_to_box(c, u, half);
    let offset = p - p.max(-half).min(half);
    let mut dist = offset.length();
    let mut n = offset * part(1.0, dist);
    if dist < 1e-5 {
        (dist, n) = way_out(c, u, half);
    }
    (dist, n, (c, u, p))
}

pub const UNIT: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

/// Coordinates of a world vector along three axes.
#[inline]
pub fn along(v: Vec3, axes: &[Vec3; 3]) -> Vec3 {
    Vec3::new(v.dot(axes[0]), v.dot(axes[1]), v.dot(axes[2]))
}

/// A matrix, given by its columns, times a vector. For three axes it is the way back from `along`.
#[inline]
pub fn mul(m: &[Vec3; 3], v: Vec3) -> Vec3 {
    m[0] * v.x + m[1] * v.y + m[2] * v.z
}

/// Where between -1 and 1 the line `c + u * t` comes closest to a box around the origin.
fn nearest_to_box(c: Vec3, u: Vec3, half: Vec3) -> f32 {
    // Half the derivative of the squared distance. It never falls and is straight between the
    // places where the line passes the planes of the faces.
    let slope = |t: f32| {
        let p = c + u * t;
        (p - p.max(-half).min(half)).dot(u)
    };
    let (mut lo, mut hi) = (-1.0, 1.0);
    let (c, u, half) = (c.to_array(), u.to_array(), half.to_array());
    for i in 0..3 {
        for side in [-half[i], half[i]] {
            let t = (side - c[i]) / u[i];
            if t > lo && t < hi {
                if slope(t) < 0.0 {
                    lo = t;
                } else {
                    hi = t;
                }
            }
        }
    }
    let (a, b) = (slope(lo), slope(hi));
    if b - a > 1e-12 {
        (lo - a * (hi - lo) / (b - a)).clamp(lo, hi)
    } else {
        (lo + hi) * 0.5
    }
}

/// Shortest way out of a box for a line that enters it: the negative depth and the direction.
fn way_out(c: Vec3, u: Vec3, half: Vec3) -> (f32, Vec3) {
    let depth = |n: Vec3| n.dot(c) - n.dot(u).abs() - n.abs().dot(half);
    let mut best = (f32::MIN, Vec3::Y);
    for axis in UNIT {
        let n = axis * c.dot(axis).signum();
        if depth(n) > best.0 {
            best = (depth(n), n);
        }
    }
    for axis in UNIT {
        let n = u.cross(axis).normalize_or_zero();
        let n = if n.dot(c) < 0.0 { -n } else { n };
        if n != Vec3::ZERO && depth(n) > best.0 + AXIS_TOLERANCE {
            best = (depth(n), n);
        }
    }
    best
}

/// The planes that keep two boxes furthest apart: along a face of A, a face of B and two edges.
struct Planes {
    face_a: (f32, usize),
    face_b: (f32, usize),
    edge: (f32, usize, usize, Vec3),
    /// Every axis of A against every axis of B.
    r: [[f32; 3]; 3],
}

/// Nothing if the boxes are more than `margin` apart.
#[inline]
fn planes(
    ha: Vec3,
    a: &[Vec3; 3],
    hb: Vec3,
    b: &[Vec3; 3],
    d: Vec3,
    margin: f32,
) -> Option<Planes> {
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
    Some(Planes {
        face_a,
        face_b,
        edge,
        r,
    })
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
    let Planes {
        face_a,
        face_b,
        edge,
        r,
    } = planes(ha, a, hb, b, d, margin)?;
    let forward = |axis: Vec3| if axis.dot(d) < 0.0 { -axis } else { axis };
    if edge.0 > face_a.0.max(face_b.0) + AXIS_TOLERANCE {
        let (separation, i, j, axis) = edge;
        let n = forward(axis);
        let around = against(ea, a, n, &side(eb, b, d, n), margin);
        // Edges that pass each other do not cross on these sides.
        if let Some(m) = around.filter(|m| m.depth() < separation + AXIS_TOLERANCE) {
            return Some(reduce(n, m.found()));
        }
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
        // Unlike `clamp` this does not panic when a game has set a negative size.
        let s = ((wa - c * wb) / denom).max(-ea[i]).min(ea[i]);
        let t = ((c * wa - wb) / denom).max(-eb[j]).min(eb[j]);
        let pos = (pa + a[i] * s + pb + b[j] * t) * 0.5;
        return Some(Manifold::single(n, pos, separation));
    }

    if face_b.0 > face_a.0 + AXIS_TOLERANCE {
        let n = -forward(b[face_b.1]);
        let m = against(eb, b, n, &side(ea, a, -d, n), margin)?;
        Some(reduce(n, m.found()).flipped(d))
    } else {
        let n = forward(a[face_a.1]);
        let m = against(ea, a, n, &side(eb, b, d, n), margin)?;
        Some(reduce(n, m.found()))
    }
}

/// The side of a box around `d` that is the most opposed to `n`.
pub fn side(half: [f32; 3], axes: &[Vec3; 3], d: Vec3, n: Vec3) -> [Vec3; 4] {
    let facing = axes.map(|x| x.dot(n));
    let k = (1..3).fold(0, |best, i| {
        if facing[i].abs() > facing[best].abs() + 1e-4 {
            i
        } else {
            best
        }
    });
    let (k1, k2) = ((k + 1) % 3, (k + 2) % 3);
    let center = d - axes[k] * (half[k] * facing[k].signum());
    let (u, v) = (axes[k1] * half[k1], axes[k2] * half[k2]);
    [
        center + u + v,
        center - u + v,
        center - u - v,
        center + u - v,
    ]
}

/// The part of a polygon that lies along `n` from a box around the origin, in front of the side
/// that looks there the most. Distances are along `n` as well, so for edges that cross at a small
/// angle the points around them count too. One point alone would let long bodies rock on them.
pub fn against(
    half: [f32; 3],
    axes: &[Vec3; 3],
    n: Vec3,
    poly: &[Vec3],
    margin: f32,
) -> Option<Manifold<8>> {
    let along = axes.map(|x| x.dot(n));
    let steeper = |b: usize, i: usize| {
        if along[i].abs() > along[b].abs() {
            i
        } else {
            b
        }
    };
    let k = (1..3).fold(0, steeper);
    let (face, slope) = (axes[k] * along[k].signum(), along[k].abs());
    // Planes through the edges of the side and along `n`.
    let border = |i: usize, sign: f32| {
        let tilt = sign * along[i] / slope;
        (axes[i] * sign - face * tilt, half[i] - half[k] * tilt)
    };
    let (s, t) = ((k + 1) % 3, (k + 2) % 3);
    let sides = [
        border(s, 1.0),
        border(s, -1.0),
        border(t, 1.0),
        border(t, -1.0),
    ];
    let mut m = clip(face, half[k], &sides, poly, 0.0, margin)?;
    for p in &mut m.points[..m.count] {
        let separation = p.separation / slope;
        p.pos += face * (0.5 * p.separation) - n * (0.5 * separation);
        p.separation = separation;
    }
    m.normal = n;
    m.retain(|p| p.separation <= margin);
    (m.count > 0).then_some(m)
}

/// Cuts a polygon to the `sides` of a face and keeps the corners within `margin` of its plane.
/// Two points stand for a line whose surface is `round` below it.
pub fn clip(
    n: Vec3,
    offset: f32,
    sides: &[(Vec3, f32)],
    poly: &[Vec3],
    round: f32,
    margin: f32,
) -> Option<Manifold<8>> {
    let mut points = [Vec3::ZERO; 8];
    let mut len = poly.len();
    points[..len].copy_from_slice(poly);
    for &(dir, limit) in sides {
        let mut out = [Vec3::ZERO; 8];
        let mut out_len = 0;
        for i in 0..len {
            let (p, q) = (points[i], points[(i + 1) % len]);
            let (dp, dq) = (p.dot(dir) - limit, q.dot(dir) - limit);
            if dp <= 0.0 && out_len < 8 {
                out[out_len] = p;
                out_len += 1;
            }
            let closed = poly.len() > 2 || i == 0;
            if closed && (dp <= 0.0) != (dq <= 0.0) && out_len < 8 {
                out[out_len] = p + (q - p) * (dp / (dp - dq));
                out_len += 1;
            }
        }
        (points, len) = (out, out_len);
    }

    let mut found = [ContactPoint::default(); 8];
    let mut count = 0;
    for &p in &points[..len] {
        let separation = p.dot(n) - offset - round;
        if separation <= margin {
            // Halfway between the two surfaces.
            let pos = p - n * (round + separation * 0.5);
            found[count] = ContactPoint { pos, separation };
            count += 1;
        }
    }
    (count > 0).then(|| Manifold::new(n, &found[..count]))
}

/// Keeps the deepest point and the three that span the largest area with it. Of points that are
/// almost as good the first one counts. If bodies at rest got other points with every step, the
/// impulses of the last one would be of no use and they would not calm down.
pub fn reduce(normal: Vec3, found: &[ContactPoint]) -> Manifold {
    if found.len() <= 4 {
        return Manifold::new(normal, found);
    }
    let best = |score: &dyn Fn(&ContactPoint) -> f32| {
        let most = found.iter().fold(f32::MIN, |m, p| m.max(score(p)));
        *found
            .iter()
            .find(|p| score(p) >= 0.98 * most)
            .unwrap_or(&found[0])
    };
    let least = found.iter().fold(f32::MAX, |m, p| m.min(p.separation));
    let middle = found.iter().fold(Vec3::ZERO, |sum, p| sum + p.pos) / found.len() as f32;
    // Outer points hold a body better than those in between that lie as deep.
    let deepest = best(&|p| match p.separation < least + 0.002 {
        true => (p.pos - middle).length_sq(),
        false => 0.0,
    });
    let far = best(&|p| (p.pos - deepest.pos).length_sq());
    let side = normal.cross(far.pos - deepest.pos);
    let left = best(&|p| (p.pos - deepest.pos).dot(side));
    let right = best(&|p| -(p.pos - deepest.pos).dot(side));
    let mut m = Manifold::new(normal, &[]);
    for p in [deepest, far, left, right] {
        let known = |q: &ContactPoint| (q.pos - p.pos).length_sq() <= 1e-10;
        if !m.found().iter().any(known) {
            m.points[m.count] = p;
            m.count += 1;
        }
    }
    if let [a, b, c] = *m.found() {
        // In a long patch the furthest point may be on the same side as the others. Then the one
        // that is missing lies outside of these three.
        let ends = [(a.pos, b.pos), (b.pos, c.pos), (c.pos, a.pos)];
        let turn = (b.pos - a.pos).cross(c.pos - a.pos).dot(normal).signum();
        let outside = |p: &ContactPoint| {
            let ways = ends.map(|(a, b)| (b - a).cross(normal).dot(p.pos - a) * turn);
            ways[0].max(ways[1]).max(ways[2])
        };
        let last = best(&outside);
        if outside(&last) > 1e-6 {
            m.points[3] = last;
            m.count = 4;
        }
    }
    m
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::shape::axes_of;
    use v2_math::Quat;

    const UNIT: Shape = Shape::Box(Vec3::new(0.5, 0.5, 0.5));

    fn hit(sa: &Shape, qa: Quat, sb: &Shape, qb: Quat, d: Vec3, margin: f32) -> Option<Manifold> {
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
        let m = hit(&UNIT, id, &UNIT, id, Vec3::new(0.2, 0.99, 0.0), 0.0).unwrap();
        assert_eq!(m.count, 4);
        assert!((m.normal - Vec3::Y).length() < 1e-5);
        for p in &m.points {
            assert!((p.separation + 0.01).abs() < 1e-5);
            assert!((-0.301..=0.501).contains(&p.pos.x), "{p:?}");
        }
        // A box turned by 45 degrees gives an octagon, which is reduced to four points.
        let turned = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
        let m = hit(&UNIT, id, &UNIT, turned, Vec3::new(0.0, 0.99, 0.0), 0.0).unwrap();
        assert_eq!(m.count, 4);
    }

    #[test]
    fn a_body_at_rest_keeps_its_points() {
        let mut rnd = random();
        for turn in [0.3, std::f32::consts::FRAC_PI_4] {
            let mut resting = || {
                let sway = Quat::from_axis_angle(Vec3::new(rnd(), rnd(), rnd()), 1e-4);
                let turn = sway * Quat::from_rotation_y(turn);
                let d = Vec3::new(1e-4 * rnd(), 0.996 + 1e-4 * rnd(), 1e-4 * rnd());
                hit(&UNIT, Quat::IDENTITY, &UNIT, turn, d, 0.02).unwrap()
            };
            let first = resting();
            for _ in 0..200 {
                let m = resting();
                let known = |p: &ContactPoint| {
                    let near = |q: &ContactPoint| (q.pos - p.pos).length() < 0.01;
                    first.found().iter().any(near)
                };
                assert!(m.count == 4 && m.found().iter().all(known), "{turn}: {m:?}");
            }
        }
    }

    #[test]
    fn crossed_edges_touch_in_one_point() {
        let q = std::f32::consts::FRAC_PI_4;
        let half = 0.5f32.sqrt();
        let d = Vec3::new(0.1, 2.0 * half - 0.01, 0.2);
        let (a, b) = (Quat::from_rotation_x(q), Quat::from_rotation_z(q));
        let m = hit(&UNIT, a, &UNIT, b, d, 0.0).unwrap();
        assert_eq!(m.count, 1);
        assert!((m.normal - Vec3::Y).length() < 1e-4);
        assert!((m.points[0].separation + 0.01).abs() < 1e-4);
        let expected = Vec3::new(0.1, half - 0.005, 0.0);
        assert!((m.points[0].pos - expected).length() < 1e-3, "{m:?}");
    }

    #[test]
    fn a_contact_of_edges_stops_all_that_would_meet() {
        let mut rnd = random();
        let mut met = 0;
        for _ in 0..40_000 {
            let mut vec = || Vec3::new(rnd(), rnd(), rnd());
            let half = [(); 2].map(|()| vec().abs() + Vec3::splat(0.05));
            let turn = [(); 2].map(|()| Quat::from_axis_angle(vec(), vec().x * 3.0));
            let axes = turn.map(axes_of);
            let (d, way) = (vec() * 2.5, vec());
            let apart = |d: Vec3, margin| planes(half[0], &axes[0], half[1], &axes[1], d, margin);
            let by_edges = |p: &Planes| p.edge.0 > p.face_a.0.max(p.face_b.0) + AXIS_TOLERANCE;
            if !apart(d, 1.0).is_some_and(|p| p.edge.0 > 0.0 && by_edges(&p)) {
                continue;
            }
            let overlap = |k: i32| apart(d + way * (k as f32 / 20.0), -0.01).is_some();
            if (1..=20).any(overlap) {
                let [a, b] = half.map(Shape::Box);
                let m = hit(&a, turn[0], &b, turn[1], d, 1.0).unwrap();
                assert!(-way.dot(m.normal) > m.depth(), "{m:?}");
                met += 1;
            }
        }
        assert!(met > 500, "{met}");
    }

    /// Numbers between -1 and 1 that are the same in every run.
    pub fn random() -> impl FnMut() -> f32 {
        let mut seed = 7u32;
        move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
        }
    }

    #[test]
    fn order_of_shapes_only_flips_the_contact() {
        let mut rnd = random();
        let mut touching = [0; 9];
        for i in 0..9000 {
            let mut vec = || Vec3::new(rnd(), rnd(), rnd());
            let mut shape = |kind: usize| {
                let h = vec().abs() + Vec3::splat(0.1);
                match kind {
                    0 => Shape::Box(h),
                    1 => Shape::Sphere(h.x),
                    _ => Shape::Capsule {
                        half: h.y,
                        radius: h.x * 0.5,
                    },
                }
            };
            let (a, b) = (shape(i % 3), shape(i / 3 % 3));
            let qa = Quat::from_axis_angle(vec(), vec().x * 3.0);
            let qb = Quat::from_axis_angle(vec(), vec().x * 3.0);
            let d = vec() * 1.5;
            let ab = hit(&a, qa, &b, qb, d, 0.02);
            let ba = hit(&b, qb, &a, qa, -d, 0.02);
            assert_eq!(ab.is_some(), ba.is_some());
            let (Some(ab), Some(ba)) = (ab, ba) else {
                continue;
            };
            touching[i % 9] += 1;
            assert!((ab.depth() - ba.depth()).abs() < 0.02, "{ab:?} {ba:?}");
            // Moving B out along the normal by the depth must separate the shapes.
            let out = d + ab.normal * (0.001 - ab.depth());
            let left = hit(&a, qa, &b, qb, out, 0.0);
            assert!(left.is_none_or(|m| m.depth() > -0.002), "{ab:?} {left:?}");
        }
        assert!(touching.iter().all(|&n| n > 200), "{touching:?}");
    }

    #[test]
    fn capsule_finds_the_nearest_point_of_a_box() {
        let mut rnd = random();
        for _ in 0..3000 {
            let mut vec = || Vec3::new(rnd(), rnd(), rnd());
            let half = vec().abs() + Vec3::splat(0.05);
            let turn = Quat::from_axis_angle(vec(), vec().x * 3.0);
            let (d, len) = (vec() * 3.0, vec().x.abs());
            let along = turn.rotate_vec3(Vec3::Y);
            let gap = |t: f32| {
                let p = d + along * t;
                (p - p.max(-half).min(half)).length()
            };
            let steps = (0..=400).map(|i| (i as f32 / 200.0 - 1.0) * len);
            let nearest = steps.map(gap).fold(f32::MAX, f32::min);
            let shape = Shape::Capsule {
                half: len,
                radius: 0.1,
            };
            let m = hit(&Shape::Box(half), Quat::IDENTITY, &shape, turn, d, 10.0).unwrap();
            if nearest > 0.01 {
                let got = m.depth() + 0.1;
                assert!((got - nearest).abs() < 0.004, "{got} {nearest} {m:?}");
            } else {
                assert!(m.depth() < -0.08, "{m:?}");
            }
        }
    }

    #[test]
    fn a_line_leaves_a_box_the_shortest_way() {
        let mut rnd = random();
        let mut slanted = 0;
        for i in 0..400 {
            let mut vec = || Vec3::new(rnd(), rnd(), rnd());
            let half = vec().abs() + Vec3::splat(0.2);
            let (c, u) = (vec() * half, vec() * 1.5);
            let (depth, n) = way_out(c, u, half);
            // The line that has gone this way touches the box from outside.
            let gone = |n: Vec3| n.dot(c) - n.dot(u).abs() - n.abs().dot(half);
            assert!((n.length() - 1.0).abs() < 1e-4 && (gone(n) - depth).abs() < 1e-4);
            slanted += super::UNIT.iter().all(|a| n.dot(*a).abs() < 0.99) as i32;
            for k in 0..4000 {
                // Evenly spread over all directions.
                let y = 1.0 - (k as f32 + 0.5) / 2000.0;
                let (sin, cos) = (k as f32 * 2.399_963).sin_cos();
                let r = (1.0 - y * y).sqrt();
                let other = gone(Vec3::new(r * cos, y, r * sin));
                assert!(other < depth + 2.0 * AXIS_TOLERANCE, "{i}: {other} {depth}");
            }
        }
        assert!(slanted > 50, "{slanted}");
    }

    #[test]
    fn lying_capsule_has_two_points() {
        let lying = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let capsule = Shape::Capsule {
            half: 1.0,
            radius: 0.2,
        };
        let floor = Shape::Box(Vec3::new(5.0, 0.5, 0.6));
        let id = Quat::IDENTITY;
        let ends = |m: Manifold| {
            assert_eq!(m.count, 2, "{m:?}");
            assert!((m.normal - Vec3::Y).length() < 1e-5, "{m:?}");
            let mut x = [m.points[0].pos.x, m.points[1].pos.x];
            x.sort_by(f32::total_cmp);
            x
        };
        // The box ends at x = 5, in the middle of the capsule.
        let m = hit(&floor, id, &capsule, lying, Vec3::new(4.8, 0.69, 0.0), 0.0).unwrap();
        assert!((ends(m)[0] - 3.8).abs() < 1e-4 && (ends(m)[1] - 5.0).abs() < 1e-4);
        // Side by side with another one, along the part they share.
        let side_by_side = Vec3::new(0.5, 0.39, 0.0);
        let m = hit(&capsule, lying, &capsule, lying, side_by_side, 0.0).unwrap();
        assert!((ends(m)[0] + 0.5).abs() < 1e-4 && (ends(m)[1] - 1.0).abs() < 1e-4);
        // Crossed or standing capsules touch in one point.
        for turn in [Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), id] {
            let y = if turn == id { 1.39 } else { 0.39 };
            let m = hit(&capsule, lying, &capsule, turn, Vec3::new(0.5, y, 0.0), 0.0).unwrap();
            assert_eq!(m.count, 1);
            assert!((m.depth() + 0.01).abs() < 1e-4, "{m:?}");
        }
    }

    /// Two shapes of any kind with their axes.
    fn pair(rnd: &mut impl FnMut() -> f32) -> [(Shape, [Vec3; 3]); 2] {
        [(); 2].map(|()| {
            let h = Vec3::new(1.2 + rnd(), 1.2 + rnd(), 1.2 + rnd()) * 0.5;
            let shape = match (rnd() * 1.5 + 1.5) as usize {
                0 => Shape::Box(h),
                1 => Shape::Sphere(h.x),
                _ => Shape::Capsule {
                    half: h.y,
                    radius: 0.5 * h.x,
                },
            };
            let axis = Vec3::new(rnd(), rnd(), rnd()).normalize();
            (shape, axes_of(Quat::from_axis_angle(axis, 3.0 * rnd())))
        })
    }

    #[test]
    fn gap_agrees_with_the_contact() {
        let mut rnd = random();
        let mut seen = [0; 2];
        for i in 0..20_000 {
            let [(sa, qa), (sb, qb)] = &pair(&mut rnd);
            let (a, b) = (
                Posed {
                    shape: sa,
                    axes: qa,
                },
                Posed {
                    shape: sb,
                    axes: qb,
                },
            );
            let d = Vec3::new(rnd(), rnd(), rnd()) * 2.0;
            let (apart, n) = gap(a, b, d).unwrap();
            seen[(apart > 0.0) as usize] += 1;
            assert!(collide(a, b, d, apart - 0.001).is_none(), "{i}: {apart}");
            // Boxes can be further apart than the planes between them.
            let boxes = matches!((sa, sb), (Shape::Box(_), Shape::Box(_)));
            let margin = if boxes { 0.0 } else { apart + 0.001 };
            assert!(
                apart > margin || collide(a, b, d, margin).is_some(),
                "{i}: {apart}"
            );
            if apart > 0.01 {
                assert!((n.length() - 1.0).abs() < 1e-3, "{i}: {n:?}");
                // Once it has gone that way they touch.
                let (rest, _) = gap(a, b, d - n * apart).unwrap();
                assert!(rest < 1e-3 || boxes, "{i}: {rest}");
                // And in the other direction they never do.
                assert!(cast(a, b, d, n * 50.0, 1e-3).is_none(), "{i}");
            }
        }
        assert!(seen[0] > 3000 && seen[1] > 3000, "{seen:?}");
    }

    #[test]
    fn a_way_is_checked_like_many_small_steps() {
        let mut rnd = random();
        let mut seen = [0; 3];
        for i in 0..6000 {
            let [(sa, qa), (sb, qb)] = &pair(&mut rnd);
            let (a, b) = (
                Posed {
                    shape: sa,
                    axes: qa,
                },
                Posed {
                    shape: sb,
                    axes: qb,
                },
            );
            let from = Vec3::new(rnd(), rnd(), rnd()).normalize() * 6.0;
            let way = Vec3::new(rnd(), rnd(), rnd()) * 3.0 - from * (1.0 + rnd());
            let steps = (0..=1000).map(|k| gap(a, b, from + way * (k as f32 * 0.001)).unwrap().0);
            let nearest = steps.fold(f32::MAX, f32::min);
            let met = cast(a, b, from, way, 1e-3);
            let found = met.is_some();
            if let Some((t, n)) = met {
                let (apart, side) = gap(a, b, from + way * t).unwrap();
                assert!(apart > 0.0 && apart <= 1e-3 && side == n, "{i}: {apart}");
            }
            // A step is up to 15 mm long.
            if nearest <= 1e-3 {
                assert!(found, "{i}: {nearest}");
                seen[0] += 1;
            } else if nearest > 0.01 {
                assert!(!found, "{i}: {nearest}");
                seen[1] += 1;
            } else {
                seen[2] += 1;
            }
        }
        assert!(
            seen[0] > 1000 && seen[1] > 1000 && seen[2] < 100,
            "{seen:?}"
        );
    }
}
