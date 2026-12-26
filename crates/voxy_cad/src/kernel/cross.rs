//! Where two triangles meet.

use super::int::Int;
use super::point::{Grid, Plane, Point, turn_grid};
use std::cmp::Ordering;

#[expect(
    clippy::large_enum_variant,
    reason = "lives only until the points are stored"
)]
pub(super) enum Meeting {
    Apart,
    /// They touch in a point, or share a stretch of a line.
    Line(Point, Option<Point>),
    Flat,
}

/// The one or two ends of the cut of a triangle by a plane. The triangle is
/// not in the plane but reaches it.
fn ends(corners: [Grid; 3], from: [i128; 3]) -> (Point, Option<Point>) {
    let mut ends = (0..3).filter_map(|i| {
        let next = (i + 1) % 3;
        if from[i] == 0 {
            Some(Point::grid(corners[i]))
        } else {
            (from[i].signum() * from[next].signum() < 0)
                .then(|| Point::on_edge([corners[i], corners[next]], [from[i], from[next]]))
        }
    });
    let first = ends.next().expect("the triangle reaches the plane");
    (first, ends.next())
}

pub(super) fn meet(first: ([Grid; 3], &Plane), second: ([Grid; 3], &Plane)) -> Meeting {
    let apart = |from: [i128; 3]| from.iter().all(|d| *d > 0) || from.iter().all(|d| *d < 0);
    let from_first = second.0.map(|corner| first.1.distance(corner));
    if from_first == [0; 3] {
        return Meeting::Flat;
    }
    if apart(from_first) {
        return Meeting::Apart;
    }
    let from_second = first.0.map(|corner| second.1.distance(corner));
    if apart(from_second) {
        return Meeting::Apart;
    }
    let axis = along(first.1, second.1);
    let sorted = |(a, b): (Point, Option<Point>)| match b {
        Some(b) if a.order(&b, axis) == Ordering::Greater => [b, a],
        Some(b) => [a, b],
        None => [a.clone(), a],
    };
    let [low_a, high_a] = sorted(ends(first.0, from_second));
    let [low_b, high_b] = sorted(ends(second.0, from_first));
    let low = if low_a.order(&low_b, axis).is_lt() {
        low_b
    } else {
        low_a
    };
    let high = if high_a.order(&high_b, axis).is_gt() {
        high_b
    } else {
        high_a
    };
    match low.order(&high, axis) {
        Ordering::Greater => Meeting::Apart,
        Ordering::Equal => Meeting::Line(low, None),
        Ordering::Less => Meeting::Line(low, Some(high)),
    }
}

/// An axis along which the common line of two planes advances.
fn along(a: &Plane, b: &Plane) -> usize {
    let part = |i: usize| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        [[a.normal[j], b.normal[k]], [a.normal[k], b.normal[j]]]
    };
    let size = |i: usize| {
        let [x, y] = part(i).map(|[p, q]| p as f64 * q as f64);
        (x - y).abs()
    };
    let best = (0..3)
        .max_by(|i, j| size(*i).total_cmp(&size(*j)))
        .unwrap_or(0);
    if size(best) > a.size * b.size * 1e-12 {
        return best;
    }
    (0..3)
        .find(|i| {
            let [x, y] = part(*i).map(|[p, q]| Int::from(p) * Int::from(q));
            (x - y).sign() != 0
        })
        .unwrap_or(0)
}

/// The part of an edge in the plane of a triangle that is in the triangle.
pub(super) fn clip(corners: [Grid; 3], view: [usize; 2], [a, b]: [Grid; 2]) -> Vec<Point> {
    let side = |i: usize, p: Grid| turn_grid(view, corners[i], corners[(i + 1) % 3], p);
    let mut ends: Vec<Point> = Vec::with_capacity(2);
    for end in [a, b] {
        if (0..3).all(|i| side(i, end) >= 0) {
            ends.push(Point::grid(end));
        }
    }
    let of_corner = corners.map(|corner| turn_grid(view, a, b, corner));
    let axis = usize::from(a[view[0]] == b[view[0]]);
    let axis = view[axis];
    let between = |p: Grid| a[axis].min(b[axis]) < p[axis] && p[axis] < a[axis].max(b[axis]);
    for i in 0..3 {
        let next = (i + 1) % 3;
        if of_corner[i] == 0 && between(corners[i]) {
            ends.push(Point::grid(corners[i]));
        }
        let (from_a, from_b) = (side(i, a), side(i, b));
        if of_corner[i].signum() * of_corner[next].signum() < 0
            && from_a.signum() * from_b.signum() < 0
        {
            ends.push(Point::on_edge([a, b], [from_a, from_b]));
        }
    }
    ends
}
