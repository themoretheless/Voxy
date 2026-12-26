//! Exact closest-point queries for static triangle colliders.
//!
//! The closed-form triangle closest-point routine is from the standard
//! barycentric Voronoi-region algorithm; it is used by scene collision solvers.

/// Triangle in world space. Vertices are finite; winding defines its normal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticTriangle3D {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub c: [f64; 3],
}

impl StaticTriangle3D {
    /// # Errors
    /// Rejects nonfinite vertices.
    pub fn new(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Result<Self, &'static str> {
        if a.iter()
            .chain(b.iter())
            .chain(c.iter())
            .all(|value| value.is_finite())
        {
            Ok(Self { a, b, c })
        } else {
            Err("non-finite triangle")
        }
    }

    #[must_use]
    pub fn closest_point(&self, point: [f64; 3]) -> [f64; 3] {
        closest_point_on_triangle(point, self.a, self.b, self.c)
    }

    #[must_use]
    pub fn normal(&self) -> [f64; 3] {
        let ab = sub(self.b, self.a);
        let ac = sub(self.c, self.a);
        normalize(cross(ab, ac)).unwrap_or([0.0, 1.0, 0.0])
    }
}

/// Closest point on the closed triangle to `point`. Degenerate triangles return
/// the closest point on their longest edge.
#[must_use]
pub fn closest_point_on_triangle(
    point: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
) -> [f64; 3] {
    let ab = sub(b, a);
    let ac = sub(c, a);
    let axis = cross(ab, ac);
    if dot(axis, axis) == 0. {
        let edges = [(a, b), (b, c), (c, a)];
        let (start, end) = edges
            .into_iter()
            .max_by(|&(p, q), &(r, s)| {
                let u = sub(p, q);
                let v = sub(r, s);
                dot(u, u).total_cmp(&dot(v, v))
            })
            .expect("three edges");
        return closest_point_on_segment(start, end, point);
    }
    let ap = sub(point, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(point, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return add(a, scale(ab, v));
    }
    let cp = sub(point, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return add(a, scale(ac, w));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return add(b, scale(sub(c, b), w));
    }
    let denominator = 1.0 / (va + vb + vc);
    let v = vb * denominator;
    let w = vc * denominator;
    add(a, add(scale(ab, v), scale(ac, w)))
}

/// Axis-aligned box vs triangle separating-axis penetration.
///
/// Tests the box axes, the triangle normal and the nine edge cross products.
/// Returns a unit normal pointing from the triangle toward the box centre and
/// the minimum overlap, or `None` when the shapes are separated.
#[must_use]
pub fn box_triangle_penetration(
    center: [f64; 3],
    half: [f64; 3],
    triangle: &StaticTriangle3D,
) -> Option<([f64; 3], f64)> {
    let edges = [
        sub(triangle.b, triangle.a),
        sub(triangle.c, triangle.a),
        sub(triangle.c, triangle.b),
    ];
    let box_axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let mut axes = Vec::with_capacity(13);
    axes.extend(box_axes);
    if let Some(normal) = normalize(cross(edges[0], edges[1])) {
        axes.push(normal);
    }
    for box_axis in box_axes {
        for edge in edges {
            if let Some(axis) = normalize(cross(box_axis, edge)) {
                axes.push(axis);
            }
        }
    }
    let centroid = scale(add(add(triangle.a, triangle.b), triangle.c), 1.0 / 3.0);
    let to_box = sub(center, centroid);
    let mut best: Option<([f64; 3], f64)> = None;
    for axis in axes {
        let box_projection = dot(center, axis);
        let radius = half[0] * axis[0].abs() + half[1] * axis[1].abs() + half[2] * axis[2].abs();
        let projections = [
            dot(triangle.a, axis),
            dot(triangle.b, axis),
            dot(triangle.c, axis),
        ];
        let min = projections.iter().copied().fold(f64::INFINITY, f64::min);
        let max = projections
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let triangle_center = (min + max) * 0.5;
        let triangle_half = (max - min) * 0.5;
        let distance = (box_projection - triangle_center).abs();
        let overlap = radius + triangle_half - distance;
        if overlap <= 0.0 {
            return None;
        }
        if best.is_none_or(|(_, best_overlap)| overlap < best_overlap) {
            let mut normal = axis;
            if dot(normal, to_box) < 0.0 {
                normal = scale(normal, -1.0);
            }
            best = Some((normal, overlap));
        }
    }
    best
}

pub(crate) fn in_face(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3], axis: [f64; 3]) -> bool {
    [(a, b), (b, c), (c, a)]
        .into_iter()
        .all(|(s, t)| dot(cross(sub(t, s), sub(p, s)), axis) >= 0.)
}

/// The closest pair is a face crossing, an endpoint projected onto the
/// triangle, a vertex on the segment, or an interior edge pair.
#[must_use]
pub fn closest_point_segment_triangle(
    a: [f64; 3],
    b: [f64; 3],
    triangle: &StaticTriangle3D,
) -> ([f64; 3], [f64; 3]) {
    let u = sub(b, a);
    let [x, y, z] = [triangle.a, triangle.b, triangle.c];
    let axis = cross(sub(y, x), sub(z, x));
    let denominator = dot(axis, u);
    if denominator != 0. {
        let t = dot(axis, sub(x, a)) / denominator;
        if (0.0..=1.0).contains(&t) {
            let p = add(a, scale(u, t));
            if in_face(p, x, y, z, axis) {
                return (p, p);
            }
        }
    }
    let mut best = (a, triangle.closest_point(a));
    let delta = sub(best.0, best.1);
    let mut distance = dot(delta, delta);
    let mut check = |p, q| {
        let diff = sub(p, q);
        let d = dot(diff, diff);
        if d < distance {
            best = (p, q);
            distance = d;
        }
    };
    check(b, triangle.closest_point(b));
    for (s, t) in [(x, y), (y, z), (z, x)] {
        check(closest_point_on_segment(a, b, s), s);
        let v = sub(t, s);
        let n = cross(u, v);
        let square = dot(n, n);
        if square == 0. {
            continue;
        }
        let w = sub(s, a);
        let along = dot(cross(w, v), n) / square;
        let edge = dot(cross(w, u), n) / square;
        if (0.0..=1.0).contains(&along) && (0.0..=1.0).contains(&edge) {
            check(add(a, scale(u, along)), add(s, scale(v, edge)));
        }
    }
    best
}

fn closest_point_on_segment(a: [f64; 3], b: [f64; 3], point: [f64; 3]) -> [f64; 3] {
    let ab = sub(b, a);
    let ap = sub(point, a);
    let denominator = dot(ab, ab);
    if denominator == 0. {
        return a;
    }
    let t = (dot(ap, ab) / denominator).clamp(0.0, 1.0);
    add(a, scale(ab, t))
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normalize(v: [f64; 3]) -> Option<[f64; 3]> {
    let length = dot(v, v).sqrt();
    (length > 1e-12).then(|| [v[0] / length, v[1] / length, v[2] / length])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_point_covers_face_edges_and_vertices() {
        let a = [0.0, 0.0, 0.0];
        let b = [1.0, 0.0, 0.0];
        let c = [0.0, 1.0, 0.0];
        let face = closest_point_on_triangle([0.2, 0.2, 1.0], a, b, c);
        assert!((face[0] - 0.2).abs() < 1e-12);
        assert!((face[1] - 0.2).abs() < 1e-12);
        assert!(face[2].abs() < 1e-12);
        assert_eq!(closest_point_on_triangle([-1.0, -1.0, 0.0], a, b, c), a);
        assert_eq!(closest_point_on_triangle([2.0, 0.0, 0.0], a, b, c), b);
        assert_eq!(closest_point_on_triangle([-1.0, 2.0, 0.0], a, b, c), c);
        let edge = closest_point_on_triangle([0.5, -1.0, 0.0], a, b, c);
        assert!((edge[0] - 0.5).abs() < 1e-12 && edge[1].abs() < 1e-12);
        let normal = StaticTriangle3D::new(a, b, c).unwrap().normal();
        assert!((normal[2] - 1.0).abs() < 1e-12);
    }

    #[test]
    fn box_triangle_sat_detects_intersection_and_separation() {
        let triangle =
            StaticTriangle3D::new([-1.0, 0.0, -1.0], [1.0, 0.0, -1.0], [-1.0, 0.0, 1.0]).unwrap();
        let (normal, depth) =
            box_triangle_penetration([0.0, 0.25, 0.0], [0.5; 3], &triangle).unwrap();
        assert!((normal[1] - 1.0).abs() < 1e-9);
        assert!((depth - 0.25).abs() < 1e-6);
        assert!(box_triangle_penetration([0.0, 2.0, 0.0], [0.5; 3], &triangle).is_none());
    }

    #[test]
    fn segment_triangle_closest_pair_hits_the_plane_closest_point() {
        let triangle =
            StaticTriangle3D::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).unwrap();
        let (segment, plane) =
            closest_point_segment_triangle([0.2, 0.2, 1.0], [0.2, 0.2, 2.0], &triangle);
        assert!((segment[2] - 1.0).abs() < 1e-9 || (segment[2] - 2.0).abs() < 1e-9);
        assert!(plane[2].abs() < 1e-9);
        assert!((plane[0] - 0.2).abs() < 1e-6 && (plane[1] - 0.2).abs() < 1e-6);
    }

    #[test]
    fn shallow_segment_crosses_the_face_near_one_end() {
        let triangle = StaticTriangle3D::new([-3., 0., -3.], [3., 0., -3.], [0., 0., 3.]).unwrap();
        let (p, q) =
            closest_point_segment_triangle([-1., 0.0001, 0.], [1., -0.0009, 0.], &triangle);
        assert!(
            (p[0] + 0.8).abs() < 1e-12 && p[1].abs() < 1e-14 && p == q,
            "{p:?} {q:?}"
        );
    }

    #[test]
    fn a_repeated_vertex_behaves_like_a_closed_segment() {
        let a = [0.; 3];
        let c = [1., 0., 0.];
        assert_eq!(
            closest_point_on_triangle([0.5, 1., 0.], a, a, c),
            [0.5, 0., 0.]
        );
    }

    #[test]
    fn invalid_triangles_are_rejected() {
        assert!(StaticTriangle3D::new([0.0; 3], [f64::NAN, 0.0, 0.0], [0.0, 1.0, 0.0]).is_err());
    }
}
