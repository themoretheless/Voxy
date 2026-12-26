//! Read-only Unity NavMesh-style spatial queries for the convex polygon mesh:
//! nearest-point sampling, straight walkability raycasts, closest boundary
//! edges and bounded path status with deterministic partial paths.
//!
//! All queries consider only polygons allowed by the optional allow-list mask
//! (`None` allows every polygon; a slice must have one entry per polygon or the
//! query fails closed). Off-mesh links are traversal shortcuts only: they are
//! never used by `sample_position`, `raycast`, `raycast_3d` or `find_closest_edge`, and a
//! partial `path_status` endpoint is always a point on a polygon. Complete
//! `path_status` results use the same cost/portal rules as `find_path`.

use super::{EPSILON, EdgeKey, NavMesh, QueueEntry, ValidatedPolygon};
use crate::query::{
    MAX_NAV_QUERY_EXPANSIONS, NavClosestEdge, NavPathQuery, NavPathStatus, NavRaycastHit, NavSample,
};
use std::collections::{BTreeMap, BinaryHeap};

/// World-space geometry tolerance, matching the navigation bounds tolerance.
const QUERY_EPSILON: f64 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Vec3d {
    x: f64,
    y: f64,
    z: f64,
}

impl Vec3d {
    fn from_array(point: [f64; 3]) -> Self {
        Self {
            x: point[0],
            y: point[1],
            z: point[2],
        }
    }

    fn to_array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }

    fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }

    fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    fn scale(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
            z: self.z * factor,
        }
    }

    fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    fn normalized(self) -> Option<Self> {
        let length = self.length();
        (length > f64::EPSILON && length.is_finite()).then(|| self.scale(1.0 / length))
    }
}

fn point3(point: [f32; 3]) -> Vec3d {
    Vec3d::from_array(point.map(f64::from))
}

fn edge_of(polygon: &ValidatedPolygon, edge: usize) -> (Vec3d, Vec3d) {
    let count = polygon.vertices.len();
    (
        point3(polygon.vertices[edge]),
        point3(polygon.vertices[(edge + 1) % count]),
    )
}

fn polygon_normal(polygon: &ValidatedPolygon) -> Vec3d {
    point3(polygon.normal).normalized().unwrap_or(Vec3d {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    })
}

/// Winding normal flipped to point upward for horizontal walkable floors.
fn upward_normal(polygon: &ValidatedPolygon) -> [f64; 3] {
    let normal = polygon_normal(polygon);
    if normal.y < 0.0 {
        normal.scale(-1.0).to_array()
    } else {
        normal.to_array()
    }
}

/// Outward unit normal of polygon edge `edge` (away from the polygon interior).
fn outward_edge_normal(polygon: &ValidatedPolygon, edge: usize) -> [f64; 3] {
    let normal = polygon_normal(polygon);
    let (a, b) = edge_of(polygon, edge);
    let outward = b.sub(a).cross(normal);
    outward
        .normalized()
        .map_or_else(|| normal.to_array(), Vec3d::to_array)
}

fn closest_point_on_segment(a: Vec3d, b: Vec3d, point: Vec3d) -> Vec3d {
    let segment = b.sub(a);
    let length_sq = segment.dot(segment);
    if length_sq <= f64::EPSILON {
        return a;
    }
    let t = (point.sub(a).dot(segment) / length_sq).clamp(0.0, 1.0);
    a.add(segment.scale(t))
}

/// Closest point on a convex planar polygon and its 3D distance to `point`.
///
/// The point is projected onto the polygon plane; when the projection lies
/// inside the convex outline (boundary inclusive) that projection is the
/// result. Otherwise the closest point is searched on every boundary edge.
/// Ties keep the first edge in winding order.
fn closest_point_on_polygon(polygon: &ValidatedPolygon, point: Vec3d) -> (Vec3d, f64) {
    let normal = polygon_normal(polygon);
    let count = polygon.vertices.len();
    let first = point3(polygon.vertices[0]);
    let offset = point.sub(first).dot(normal);
    let projected = point.sub(normal.scale(offset));
    let inside = (0..count).all(|edge| {
        let (a, b) = edge_of(polygon, edge);
        let side = b.sub(a).cross(projected.sub(a)).dot(normal);
        side >= 0.0
    });
    if inside {
        return (projected, offset.abs());
    }
    let mut best = first;
    let mut best_sq = f64::INFINITY;
    for edge in 0..count {
        let (a, b) = edge_of(polygon, edge);
        let candidate = closest_point_on_segment(a, b, point);
        let delta = candidate.sub(point);
        let distance_sq = delta.dot(delta);
        if distance_sq < best_sq {
            best_sq = distance_sq;
            best = candidate;
        }
    }
    (best, best_sq.max(0.0).sqrt())
}

/// Parameter interval `[lo, hi]` inside `[0, 1]` where the segment lies on the
/// polygon plane (within [`QUERY_EPSILON`]) and inside the convex outline
/// (edges inclusive). `None` when the segment misses the polygon completely.
fn segment_polygon_interval(
    polygon: &ValidatedPolygon,
    from: Vec3d,
    to: Vec3d,
) -> Option<(f64, f64)> {
    let normal = polygon_normal(polygon);
    let count = polygon.vertices.len();
    let first = point3(polygon.vertices[0]);
    let from_offset = from.sub(first).dot(normal);
    let to_offset = to.sub(first).dot(normal);
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let offset_delta = to_offset - from_offset;
    if offset_delta.abs() <= f64::EPSILON {
        if from_offset.abs() > QUERY_EPSILON {
            return None;
        }
    } else {
        let entry = (-QUERY_EPSILON - from_offset) / offset_delta;
        let exit = (QUERY_EPSILON - from_offset) / offset_delta;
        lo = lo.max(entry.min(exit));
        hi = hi.min(entry.max(exit));
        if lo > hi + f64::EPSILON {
            return None;
        }
    }
    let direction = to.sub(from);
    for edge in 0..count {
        let (a, b) = edge_of(polygon, edge);
        let edge_vector = b.sub(a);
        let edge_length = edge_vector.length();
        if edge_length <= f64::EPSILON {
            continue;
        }
        let inward = normal.cross(edge_vector);
        let start_side = from.sub(a).dot(inward);
        let side_rate = direction.dot(inward);
        let bound = 0.0_f64;
        if side_rate > f64::EPSILON {
            lo = lo.max((bound - start_side) / side_rate);
        } else if side_rate < -f64::EPSILON {
            hi = hi.min((bound - start_side) / side_rate);
        } else if start_side < bound {
            return None;
        }
        if lo > hi + f64::EPSILON {
            return None;
        }
    }
    if hi < lo {
        let middle = (lo + hi) * 0.5;
        return Some((middle, middle));
    }
    Some((lo, hi))
}

/// Parameter interval `[lo, hi]` in `[0, 1]` where the XZ projection of the
/// segment lies inside the convex XZ outline of `polygon` (edges inclusive).
/// Height is ignored: this is the horizontal footprint of the segment.
fn segment_polygon_xz_interval(
    polygon: &ValidatedPolygon,
    from: Vec3d,
    to: Vec3d,
) -> Option<(f64, f64)> {
    let count = polygon.vertices.len();
    if count < 3 {
        return None;
    }
    let mut mid_x = 0.0;
    let mut mid_z = 0.0;
    for vertex in &polygon.vertices {
        mid_x += f64::from(vertex[0]);
        mid_z += f64::from(vertex[2]);
    }
    let count_f = count as f64;
    mid_x /= count_f;
    mid_z /= count_f;
    let dx = to.x - from.x;
    let dz = to.z - from.z;
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    for edge in 0..count {
        let (a, b) = edge_of(polygon, edge);
        let ex = b.x - a.x;
        let ez = b.z - a.z;
        if (ex * ex + ez * ez).sqrt() <= f64::EPSILON {
            continue;
        }
        let mid_cross = ex * (mid_z - a.z) - ez * (mid_x - a.x);
        if mid_cross.abs() <= f64::EPSILON {
            continue;
        }
        let sign = if mid_cross > 0.0 { 1.0 } else { -1.0 };
        let start_val = sign * (ex * (from.z - a.z) - ez * (from.x - a.x));
        let rate = sign * (ex * dz - ez * dx);
        if rate > f64::EPSILON {
            lo = lo.max(-start_val / rate);
        } else if rate < -f64::EPSILON {
            hi = hi.min(-start_val / rate);
        } else if start_val < 0.0 {
            return None;
        }
        if lo > hi + f64::EPSILON {
            return None;
        }
    }
    if hi < lo {
        let middle = (lo + hi) * 0.5;
        return Some((middle, middle));
    }
    Some((lo, hi))
}

/// Height on the polygon plane at horizontal coordinates `(x, z)`.
/// Returns `None` for near-vertical polygons or non-finite heights.
fn polygon_plane_y_at_xz(polygon: &ValidatedPolygon, x: f64, z: f64) -> Option<f64> {
    let normal = polygon_normal(polygon);
    if normal.y.abs() <= 1e-6 {
        return None;
    }
    let first = point3(polygon.vertices[0]);
    let y = first.y - (normal.x * (x - first.x) + normal.z * (z - first.z)) / normal.y;
    y.is_finite().then_some(y)
}

/// Sub-interval of `[lo, hi]` (global segment parameter) on which the linear
/// height difference `d(t)` (with values `d_lo`, `d_hi` at the endpoints) stays
/// within `[-tolerance, tolerance]`. Exact for linear functions of `t`.
fn linear_band_subinterval(
    lo: f64,
    hi: f64,
    d_lo: f64,
    d_hi: f64,
    tolerance: f64,
) -> Option<(f64, f64)> {
    let span = hi - lo;
    if span <= f64::EPSILON {
        return (d_lo.abs() <= tolerance).then_some((lo, hi));
    }
    let slope = (d_hi - d_lo) / span;
    let mut a = lo;
    let mut b = hi;
    if slope > f64::EPSILON {
        a = a.max(lo + (-tolerance - d_lo) / slope);
        b = b.min(lo + (tolerance - d_lo) / slope);
    } else if slope < -f64::EPSILON {
        b = b.min(lo + (-tolerance - d_lo) / slope);
        a = a.max(lo + (tolerance - d_lo) / slope);
    } else if d_lo.abs() > tolerance {
        return None;
    }
    if b >= a - f64::EPSILON {
        Some((a.max(lo), b.min(hi)))
    } else {
        None
    }
}

/// Outward normal at an XZ footprint exit point `(x, z)` (or upward surface
/// normal when the exit came from the height band rather than a boundary edge).
fn raycast_xz_exit_normal(polygon: &ValidatedPolygon, x: f64, z: f64) -> [f64; 3] {
    let count = polygon.vertices.len();
    let mut mid_x = 0.0;
    let mut mid_z = 0.0;
    for vertex in &polygon.vertices {
        mid_x += f64::from(vertex[0]);
        mid_z += f64::from(vertex[2]);
    }
    let count_f = count as f64;
    mid_x /= count_f;
    mid_z /= count_f;
    let mut best: Option<(f64, [f64; 3])> = None;
    for edge in 0..count {
        let (a, b) = edge_of(polygon, edge);
        let ex = b.x - a.x;
        let ez = b.z - a.z;
        let edge_len = (ex * ex + ez * ez).sqrt();
        if edge_len <= f64::EPSILON {
            continue;
        }
        let mid_cross = ex * (mid_z - a.z) - ez * (mid_x - a.x);
        if mid_cross.abs() <= f64::EPSILON {
            continue;
        }
        let sign = if mid_cross > 0.0 { 1.0 } else { -1.0 };
        let distance = (sign * (ex * (z - a.z) - ez * (x - a.x))).abs() / edge_len;
        if distance <= QUERY_EPSILON
            && best.is_none_or(|(best_distance, _)| distance < best_distance)
        {
            let outward = [sign * ez / edge_len, 0.0, -sign * ex / edge_len];
            best = Some((distance, outward));
        }
    }
    best.map_or_else(|| upward_normal(polygon), |(_, normal)| normal)
}

fn blocked_raycast(point: [f64; 3]) -> NavRaycastHit {
    NavRaycastHit {
        hit: true,
        point,
        normal: [0.0; 3],
        distance: 0.0,
    }
}

fn clear_raycast(to: [f64; 3], distance: f64) -> NavRaycastHit {
    NavRaycastHit {
        hit: false,
        point: to,
        normal: [0.0; 3],
        distance,
    }
}

/// Outward obstruction normal for the edge of `polygon` where coverage ended
/// at segment parameter `t`. Falls back to the upward surface normal when the
/// segment left the polygon plane instead of crossing an edge.
fn raycast_exit_normal(
    polygon: &ValidatedPolygon,
    from: Vec3d,
    direction: Vec3d,
    t: f64,
) -> [f64; 3] {
    let point = from.add(direction.scale(t));
    let normal = polygon_normal(polygon);
    let count = polygon.vertices.len();
    let mut best: Option<(f64, usize)> = None;
    for edge in 0..count {
        let (a, b) = edge_of(polygon, edge);
        let edge_vector = b.sub(a);
        let edge_length = edge_vector.length();
        if edge_length <= f64::EPSILON {
            continue;
        }
        let inward = normal.cross(edge_vector).scale(1.0 / edge_length);
        let signed = point.sub(a).dot(inward);
        let leaving = direction.dot(inward) < 0.0;
        if leaving && signed.abs() <= QUERY_EPSILON * 2.0 {
            let candidate = signed.abs();
            if best.is_none_or(|(best_signed, _)| candidate < best_signed) {
                best = Some((candidate, edge));
            }
        }
    }
    best.map_or_else(
        || upward_normal(polygon),
        |(_, edge)| outward_edge_normal(polygon, edge),
    )
}

impl NavMesh {
    fn mask_valid(&self, allowed: Option<&[bool]>) -> bool {
        allowed.is_none_or(|mask| mask.len() == self.polygons.len())
    }

    fn mask_allows(&self, allowed: Option<&[bool]>, index: usize) -> bool {
        allowed.is_none_or(|mask| mask.get(index).copied().unwrap_or(false))
    }

    /// Nearest point on an allowed polygon within `max_distance` (3D Euclidean).
    ///
    /// Every allowed polygon contributes its closest point (plane projection
    /// when inside the convex outline, otherwise the closest boundary point).
    /// The smallest distance wins; ties keep the lowest polygon index. Points
    /// above/below a floor are measured in 3D, so the vertical offset counts.
    /// `allowed` must have one entry per polygon when present; a malformed mask,
    /// non-finite point or non-finite/negative `max_distance` returns `None`.
    /// Obstacle/bounds semantics belong to the `SceneNavMesh` wrapper, which
    /// supplies the same allow-list mask as pathfinding.
    #[must_use]
    pub fn sample_position(
        &self,
        point: [f32; 3],
        max_distance: f32,
        allowed: Option<&[bool]>,
    ) -> Option<NavSample> {
        if !point.iter().all(|value| value.is_finite())
            || !max_distance.is_finite()
            || max_distance < 0.0
            || !self.mask_valid(allowed)
        {
            return None;
        }
        let point = point3(point);
        let max_distance = f64::from(max_distance);
        let mut best: Option<(f64, [f64; 3], [f64; 3])> = None;
        for (index, polygon) in self.polygons.iter().enumerate() {
            if !self.mask_allows(allowed, index) {
                continue;
            }
            let (position, distance) = closest_point_on_polygon(polygon, point);
            if !distance.is_finite() || distance > max_distance {
                continue;
            }
            if best.is_none_or(|(best_distance, ..)| distance < best_distance) {
                best = Some((distance, position.to_array(), upward_normal(polygon)));
            }
        }
        best.map(|(distance, position, normal)| NavSample {
            position,
            normal,
            distance,
        })
    }

    /// Straight walkability raycast over the allowed convex polygons.
    ///
    /// Every allowed polygon contributes the segment parameter interval that
    /// lies on its plane (within [`QUERY_EPSILON`] world units) and inside its
    /// convex outline (edges inclusive); the union of those intervals must
    /// cover the whole segment. Gaps up to [`QUERY_EPSILON`] world units
    /// between intervals (including a start just outside coverage) are treated
    /// as continuous shared-edge float tolerance. The first uncovered parameter
    /// is the reported obstruction: `point` is on the query segment,
    /// `distance = t * |to - from|` and `normal` is the outward edge normal of
    /// the polygon whose coverage ends there (the upward surface normal when
    /// the segment leaves the polygon plane instead of crossing an edge).
    ///
    /// A segment whose start is farther than the tolerance from allowed
    /// coverage is obstructed immediately (`hit = true`, `point = from`, zero
    /// normal, `distance = 0`). A fully covered segment returns `hit = false`
    /// with `point = to`, `normal = [0, 0, 0]` and the full segment length in
    /// `distance`. Off-mesh links are not part of the straight-segment
    /// coverage test.
    #[must_use]
    pub fn raycast(&self, from: [f32; 3], to: [f32; 3], allowed: Option<&[bool]>) -> NavRaycastHit {
        let from_valid = from.iter().all(|value| value.is_finite());
        let to_valid = to.iter().all(|value| value.is_finite());
        if !from_valid || !to_valid {
            let start = if from_valid {
                from.map(f64::from)
            } else {
                [0.0; 3]
            };
            return blocked_raycast(start);
        }
        let from = point3(from);
        let to = point3(to);
        if !self.mask_valid(allowed) {
            return blocked_raycast(from.to_array());
        }
        let direction = to.sub(from);
        let length = direction.length();
        let mut intervals: Vec<(f64, f64, usize)> = Vec::new();
        for (index, polygon) in self.polygons.iter().enumerate() {
            if !self.mask_allows(allowed, index) {
                continue;
            }
            if let Some((lo, hi)) = segment_polygon_interval(polygon, from, to) {
                intervals.push((lo, hi, index));
            }
        }
        intervals.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then_with(|| b.1.total_cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        let gap_tolerance = if length > f64::EPSILON {
            QUERY_EPSILON / length
        } else {
            1.0
        };
        let mut covered = 0.0_f64;
        let mut cover_polygon: Option<usize> = None;
        let mut reached_end = false;
        for &(lo, hi, index) in &intervals {
            if hi < covered - gap_tolerance - f64::EPSILON {
                continue;
            }
            if lo > covered + gap_tolerance {
                break;
            }
            if hi > covered {
                covered = hi;
                cover_polygon = Some(index);
            }
            if covered >= 1.0 - gap_tolerance {
                reached_end = true;
                break;
            }
        }
        if reached_end || covered >= 1.0 - gap_tolerance {
            return clear_raycast(to.to_array(), length);
        }
        let t = covered.clamp(0.0, 1.0);
        let point = from.add(direction.scale(t)).to_array();
        let normal = cover_polygon.map_or([0.0; 3], |index| {
            raycast_exit_normal(&self.polygons[index], from, direction, t)
        });
        NavRaycastHit {
            hit: true,
            point,
            normal,
            distance: t * length,
        }
    }

    /// Straight 3D surface raycast with vertical height tolerance (Unity-style
    /// non-planar `NavMesh.Raycast` over sloped, stepped or offset surfaces).
    ///
    /// Unlike [`Self::raycast`] (which only accepts segments lying in polygon
    /// planes), the XZ footprint of `from`..`to` is intersected with each
    /// allowed convex polygon outline, and a candidate interval contributes
    /// only where the query segment height stays within `max_height_delta`
    /// (plus plane tolerance is not added) of the polygon plane height. Both
    /// bounds are linear in `t`, so interval endpoints are exact. Intervals are
    /// sorted deterministically and merged across gaps up to
    /// [`QUERY_EPSILON`] world units. A fully covered segment returns `hit =
    /// false` with `point = to` and `distance = |to - from|`. Otherwise `hit =
    /// true`, `point` is the first uncovered point on the segment, `distance`
    /// its 3D distance from `from` and `normal` is the crossed XZ boundary
    /// normal (or upward surface normal when leaving a height band). Off-mesh
    /// links are not part of coverage. Non-finite arguments, negative
    /// `max_height_delta` or a malformed `allowed` mask fail closed (`hit =
    /// true` at `from` with zero distance and normal).
    #[must_use]
    pub fn raycast_3d(
        &self,
        from: [f32; 3],
        to: [f32; 3],
        max_height_delta: f32,
        allowed: Option<&[bool]>,
    ) -> NavRaycastHit {
        let start_point = if from.iter().all(|value| value.is_finite()) {
            point3(from)
        } else {
            Vec3d {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            }
        };
        if !from.iter().all(|value| value.is_finite())
            || !to.iter().all(|value| value.is_finite())
            || !max_height_delta.is_finite()
            || max_height_delta < 0.0
            || !self.mask_valid(allowed)
        {
            return blocked_raycast(start_point.to_array());
        }
        let from = point3(from);
        let to = point3(to);
        let direction = to.sub(from);
        let length = direction.length();
        let tolerance = f64::from(max_height_delta);
        let mut intervals: Vec<(f64, f64, usize)> = Vec::new();
        for (index, polygon) in self.polygons.iter().enumerate() {
            if !self.mask_allows(allowed, index) {
                continue;
            }
            let Some((lo, hi)) = segment_polygon_xz_interval(polygon, from, to) else {
                continue;
            };
            let lo_x = from.x + direction.x * lo;
            let lo_z = from.z + direction.z * lo;
            let hi_x = from.x + direction.x * hi;
            let hi_z = from.z + direction.z * hi;
            let (Some(y_lo), Some(y_hi)) = (
                polygon_plane_y_at_xz(polygon, lo_x, lo_z),
                polygon_plane_y_at_xz(polygon, hi_x, hi_z),
            ) else {
                continue;
            };
            let d_lo = from.y + direction.y * lo - y_lo;
            let d_hi = from.y + direction.y * hi - y_hi;
            if let Some((a, b)) = linear_band_subinterval(lo, hi, d_lo, d_hi, tolerance) {
                intervals.push((a, b, index));
            }
        }
        intervals.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then_with(|| b.1.total_cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        let horizontal = (direction.x * direction.x + direction.z * direction.z).sqrt();
        let gap_tolerance = if horizontal > f64::EPSILON {
            QUERY_EPSILON / horizontal
        } else {
            1.0
        };
        let mut covered = 0.0_f64;
        let mut cover_polygon: Option<usize> = None;
        let mut reached_end = false;
        for &(lo, hi, index) in &intervals {
            if hi < covered - gap_tolerance - f64::EPSILON {
                continue;
            }
            if lo > covered + gap_tolerance {
                break;
            }
            if hi > covered {
                covered = hi;
                cover_polygon = Some(index);
            }
            if covered >= 1.0 - gap_tolerance {
                reached_end = true;
                break;
            }
        }
        if reached_end || covered >= 1.0 - gap_tolerance {
            return clear_raycast(to.to_array(), length);
        }
        let t = covered.clamp(0.0, 1.0);
        let point = from.add(direction.scale(t));
        let normal = cover_polygon.map_or([0.0; 3], |index| {
            raycast_xz_exit_normal(&self.polygons[index], point.x, point.z)
        });
        NavRaycastHit {
            hit: true,
            point: point.to_array(),
            normal,
            distance: t * length,
        }
    }

    /// Nearest boundary edge of the allowed polygon region within
    /// `max_distance` (3D Euclidean).
    ///
    /// An edge is a boundary when no *other* allowed polygon shares it (edges
    /// shared with disallowed/obstacle-blocked polygons and outer mesh edges
    /// count). Every boundary edge is tested; the closest point on the edge
    /// wins and ties keep the lowest polygon index then lowest edge index in
    /// winding order. `normal` is the outward unit edge normal (away from the
    /// polygon interior); `distance` is the 3D distance from `point`.
    /// Non-finite/negative input or a malformed mask returns `None`.
    #[must_use]
    pub fn find_closest_edge(
        &self,
        point: [f32; 3],
        max_distance: f32,
        allowed: Option<&[bool]>,
    ) -> Option<NavClosestEdge> {
        if !point.iter().all(|value| value.is_finite())
            || !max_distance.is_finite()
            || max_distance < 0.0
            || !self.mask_valid(allowed)
        {
            return None;
        }
        let point = point3(point);
        let max_distance = f64::from(max_distance);
        let mut owners: BTreeMap<EdgeKey, Vec<usize>> = BTreeMap::new();
        for (index, polygon) in self.polygons.iter().enumerate() {
            if !self.mask_allows(allowed, index) {
                continue;
            }
            for edge in 0..polygon.vertices.len() {
                let key = EdgeKey::new(
                    polygon.vertices[edge],
                    polygon.vertices[(edge + 1) % polygon.vertices.len()],
                );
                owners.entry(key).or_default().push(index);
            }
        }
        let mut best: Option<(f64, Vec3d, [f64; 3])> = None;
        for (index, polygon) in self.polygons.iter().enumerate() {
            if !self.mask_allows(allowed, index) {
                continue;
            }
            for edge in 0..polygon.vertices.len() {
                let (a, b) = edge_of(polygon, edge);
                let key = EdgeKey::new(
                    polygon.vertices[edge],
                    polygon.vertices[(edge + 1) % polygon.vertices.len()],
                );
                let boundary = owners
                    .get(&key)
                    .is_some_and(|polygons| polygons.iter().all(|owner| *owner == index));
                if !boundary {
                    continue;
                }
                let position = closest_point_on_segment(a, b, point);
                let delta = position.sub(point);
                let distance = delta.length();
                if !distance.is_finite() || distance > max_distance {
                    continue;
                }
                if best.is_none_or(|(best_distance, ..)| distance < best_distance) {
                    best = Some((distance, position, outward_edge_normal(polygon, edge)));
                }
            }
        }
        best.map(|(distance, position, normal)| NavClosestEdge {
            point: position.to_array(),
            normal,
            distance,
        })
    }

    /// Bounded path status with deterministic partial paths (all costs `1.0`,
    /// every polygon allowed). Equivalent to
    /// [`Self::path_status_with_costs`] with unit costs and no mask.
    #[must_use]
    pub fn path_status(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
    ) -> NavPathQuery {
        let costs = vec![1.0_f32; self.polygons.len()];
        self.path_status_with_costs(start, goal, max_expanded, &costs, None)
    }

    /// Bounded path status over the portal graph with per-polygon traversal
    /// costs and an optional allow-list mask (same semantics as
    /// [`Self::find_path_with_costs`]).
    ///
    /// * [`NavPathStatus::Invalid`]: non-finite endpoint, endpoint outside every
    ///   allowed polygon, malformed cost slice (must be one finite positive
    ///   value per polygon) or malformed mask. Waypoints are empty, expanded 0.
    /// * [`NavPathStatus::Complete`]: the goal polygon was popped within
    ///   `max_expanded.min(MAX_NAV_QUERY_EXPANSIONS)` expansions. Waypoints are
    ///   `start`, every crossed portal/link midpoint and `goal`, identical to
    ///   `find_path_with_costs` for the same inputs and budget; `expanded`
    ///   counts popped non-goal polygons.
    /// * [`NavPathStatus::Partial`]: the start is valid and walkable but the
    ///   goal was not reached (unreachable or budget exhausted). Among popped
    ///   reachable polygons the search keeps the one closest to `goal` (3D
    ///   point-to-polygon distance; ties prefer lower path cost then lower
    ///   polygon index). Waypoints run from `start` through the crossing
    ///   midpoints of that polygon and end at its closest point to `goal`.
    ///   With a zero budget and distinct start/goal polygons the waypoints are
    ///   `[start, closest point on the start polygon]` and `expanded == 0`.
    ///
    /// Off-mesh links are relaxed exactly like `find_path_with_costs` for
    /// complete paths; a partial endpoint is always a point on a polygon.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "bounded portal A* mirrors find_path_with_costs while tracking the deterministic partial endpoint"
    )]
    pub fn path_status_with_costs(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
        polygon_costs: &[f32],
        allowed: Option<&[bool]>,
    ) -> NavPathQuery {
        let invalid = || NavPathQuery {
            status: NavPathStatus::Invalid,
            waypoints: Vec::new(),
            expanded: 0,
        };
        let count = self.polygons.len();
        if !start.iter().all(|value| value.is_finite())
            || !goal.iter().all(|value| value.is_finite())
            || polygon_costs.len() != count
            || polygon_costs
                .iter()
                .any(|cost| !cost.is_finite() || *cost <= 0.0)
            || !self.mask_valid(allowed)
        {
            return invalid();
        }
        let is_allowed = |index: usize| allowed.is_none_or(|mask| mask[index]);
        let Some(start_polygon) = self.polygon_at(start).filter(|index| is_allowed(*index)) else {
            return invalid();
        };
        let Some(goal_polygon) = self.polygon_at(goal).filter(|index| is_allowed(*index)) else {
            return invalid();
        };
        if start_polygon == goal_polygon {
            return NavPathQuery {
                status: NavPathStatus::Complete,
                waypoints: vec![point3(start).to_array(), point3(goal).to_array()],
                expanded: 0,
            };
        }
        let max_expanded = max_expanded.min(MAX_NAV_QUERY_EXPANSIONS);
        let legacy_costs = polygon_costs.iter().all(|cost| *cost == 1.0);
        let legacy_allowed = allowed.is_none_or(|mask| mask.iter().all(|value| *value));
        let heuristic = legacy_costs && legacy_allowed;
        let cost_of = |index: usize| polygon_costs[index];
        let mut dist = vec![f32::INFINITY; count];
        let mut parents = vec![usize::MAX; count];
        let mut portals: Vec<Option<[f32; 3]>> = vec![None; count];
        let mut queue = BinaryHeap::new();
        dist[start_polygon] = 0.0;
        parents[start_polygon] = start_polygon;
        queue.push(QueueEntry {
            estimated: if heuristic {
                super::distance(start, self.polygons[goal_polygon].centroid)
            } else {
                0.0
            },
            cost: 0.0,
            index: start_polygon,
        });
        let goal_point = point3(goal);
        let mut expanded = 0_usize;
        let mut best: Option<(f64, f32, usize)> = None;
        while let Some(entry) = queue.pop() {
            if entry.cost > dist[entry.index] + EPSILON {
                continue;
            }
            if entry.index == goal_polygon {
                let (_, mut points) =
                    self.reconstruct(&parents, &portals, start_polygon, goal_polygon);
                points.insert(0, start);
                points.push(goal);
                return NavPathQuery {
                    status: NavPathStatus::Complete,
                    waypoints: points
                        .into_iter()
                        .map(|point| point.map(f64::from))
                        .collect(),
                    expanded,
                };
            }
            let (_, distance) = closest_point_on_polygon(&self.polygons[entry.index], goal_point);
            let score = distance * distance;
            let improved = best.is_none_or(|(best_score, best_cost, best_index)| {
                score
                    .total_cmp(&best_score)
                    .then_with(|| entry.cost.total_cmp(&best_cost))
                    .then_with(|| entry.index.cmp(&best_index))
                    .is_lt()
            });
            if improved {
                best = Some((score, entry.cost, entry.index));
            }
            if expanded >= max_expanded {
                let Some((_, _, best_index)) = best else {
                    return invalid();
                };
                return self.partial_path(
                    start,
                    start_polygon,
                    goal,
                    best_index,
                    &parents,
                    &portals,
                    expanded,
                );
            }
            expanded += 1;
            for portal in &self.adjacency[entry.index] {
                if !is_allowed(portal.to) {
                    continue;
                }
                let next = entry.cost + portal.cost * cost_of(portal.to);
                if next + EPSILON < dist[portal.to] {
                    dist[portal.to] = next;
                    parents[portal.to] = entry.index;
                    portals[portal.to] = Some(portal.midpoint);
                    queue.push(QueueEntry {
                        estimated: if heuristic {
                            next + super::distance(portal.midpoint, goal)
                        } else {
                            next
                        },
                        cost: next,
                        index: portal.to,
                    });
                }
            }
        }
        let Some((_, _, best_index)) = best else {
            return invalid();
        };
        self.partial_path(
            start,
            start_polygon,
            goal,
            best_index,
            &parents,
            &portals,
            expanded,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "partial path reconstruction shares the search scratch without allocating"
    )]
    fn partial_path(
        &self,
        start: [f32; 3],
        start_polygon: usize,
        goal: [f32; 3],
        best_polygon: usize,
        parents: &[usize],
        portals: &[Option<[f32; 3]>],
        expanded: usize,
    ) -> NavPathQuery {
        let (_, midpoints) = self.reconstruct(parents, portals, start_polygon, best_polygon);
        let (endpoint, _) = closest_point_on_polygon(&self.polygons[best_polygon], point3(goal));
        let mut waypoints = Vec::with_capacity(midpoints.len() + 2);
        waypoints.push(point3(start).to_array());
        waypoints.extend(midpoints.into_iter().map(|point| point.map(f64::from)));
        waypoints.push(endpoint.to_array());
        NavPathQuery {
            status: NavPathStatus::Partial,
            waypoints,
            expanded,
        }
    }
}

#[cfg(test)]
mod tests;
