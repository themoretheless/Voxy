//! Bounded static triangle mesh with validation, a deterministic BVH broad
//! phase and closest-point / ray / overlap queries.
use super::{
    MAX_MESH_COORDINATE, MAX_MESH_EXTENT, MAX_MESH_TRIANGLES, MAX_MESH_VERTICES,
    MIN_TRIANGLE_AREA_FACTOR, OrientedTriangle3dError,
};
use crate::math::{add, cross, dot, finite3, norm, scale, sub};
use crate::triangle_3d::{StaticTriangle3D, closest_point_on_triangle};

/// Triangles per BVH leaf.
const LEAF_TRIANGLES: usize = 4;
/// Hard recursion bound for the deterministic median-split BVH; with the mesh
/// capacity the balanced split never approaches it.
const MAX_BVH_DEPTH: usize = 48;
/// Barycentric tolerance for ray-triangle hits.
const RAY_TRIANGLE_EPSILON: f64 = 1e-12;

/// Axis-aligned bounds of one triangle.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TriBounds {
    min: [f64; 3],
    max: [f64; 3],
}

/// One BVH node. Internal nodes store the left/right child indices in
/// `left`/`right` and `count == 0`; leaves store the first triangle in the
/// mesh's deterministic order in `left`, the triangle count in `count` and
/// `right == 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BvhNode {
    min: [f64; 3],
    max: [f64; 3],
    left: u32,
    right: u32,
    count: u32,
}

/// Nearest point on a mesh to a query point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshClosestPoint {
    /// Closest point on the closed triangle surface.
    pub point: [f64; 3],
    /// Euclidean distance from the query point.
    pub distance: f64,
    /// Index of the triangle containing `point` (ties prefer the lower index).
    pub triangle: usize,
}

/// First ray/mesh intersection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshRayHit {
    /// Distance along the normalized ray direction.
    pub distance: f64,
    /// World-space hit point.
    pub point: [f64; 3],
    /// Unit triangle normal oriented to oppose the ray direction.
    pub normal: [f64; 3],
    /// Index of the hit triangle (ties prefer the lower index).
    pub triangle: usize,
}

/// Bounded, validated static triangle mesh with a deterministic BVH.
///
/// Positions and indices are copied into the mesh; the winding of each triangle
/// defines its geometric normal (contact and SAT helpers use the winding
/// normal). Optional precomputed normals are validated to be parallel to the
/// winding normal and are exposed through [`TriangleMesh3D::triangle_normal`]
/// and [`TriangleMesh3D::normals`]; the winding still defines the triangle
/// plane. Degenerate triangles, non-finite or out-of-range coordinates and
/// indices, and meshes over [`MAX_MESH_TRIANGLES`] /
/// [`MAX_MESH_VERTICES`] are rejected.
#[derive(Clone, Debug, PartialEq)]
pub struct TriangleMesh3D {
    positions: Vec<[f64; 3]>,
    indices: Vec<[u32; 3]>,
    normals: Vec<[f64; 3]>,
    triangle_bounds: Vec<TriBounds>,
    /// Deterministic BVH leaf order (triangle indices).
    order: Vec<u32>,
    nodes: Vec<BvhNode>,
    bounds_min: [f64; 3],
    bounds_max: [f64; 3],
    max_triangle_extent: f64,
}

fn triangle_geometry(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Option<([f64; 3], f64)> {
    let e0 = sub(b, a);
    let e1 = sub(c, a);
    let area2 = norm(cross(e0, e1));
    let longest = norm(e0).max(norm(sub(c, b))).max(norm(sub(a, c)));
    if !area2.is_finite() || !longest.is_finite() || longest <= 0.0 {
        return None;
    }
    if area2 <= MIN_TRIANGLE_AREA_FACTOR * longest * longest {
        return None;
    }
    let normal = scale(cross(e0, e1), area2.recip());
    if !finite3(normal) {
        return None;
    }
    Some((normal, longest))
}

fn tri_bounds(points: [[f64; 3]; 3]) -> TriBounds {
    let mut bounds = TriBounds {
        min: [f64::INFINITY; 3],
        max: [f64::NEG_INFINITY; 3],
    };
    for point in points {
        for axis in 0..3 {
            bounds.min[axis] = bounds.min[axis].min(point[axis]);
            bounds.max[axis] = bounds.max[axis].max(point[axis]);
        }
    }
    bounds
}

fn centroid_of(points: [[f64; 3]; 3]) -> [f64; 3] {
    scale(add(add(points[0], points[1]), points[2]), 1.0 / 3.0)
}

fn bounds_overlap(a_min: [f64; 3], a_max: [f64; 3], b_min: [f64; 3], b_max: [f64; 3]) -> bool {
    (0..3).all(|axis| a_max[axis] >= b_min[axis] && b_max[axis] >= a_min[axis])
}

/// Squared distance from a point to an axis-aligned box (`0` inside).
pub(super) fn point_aabb_distance_squared(point: [f64; 3], min: [f64; 3], max: [f64; 3]) -> f64 {
    let mut squared = 0.0;
    for axis in 0..3 {
        let delta = if point[axis] < min[axis] {
            min[axis] - point[axis]
        } else if point[axis] > max[axis] {
            point[axis] - max[axis]
        } else {
            0.0
        };
        squared += delta * delta;
    }
    squared
}

fn ray_aabb_slab(
    origin: [f64; 3],
    direction: [f64; 3],
    min: [f64; 3],
    max: [f64; 3],
    limit: f64,
) -> Option<(f64, f64)> {
    let mut enter = 0.0_f64;
    let mut exit = limit;
    for axis in 0..3 {
        let direction_axis = direction[axis];
        let origin_axis = origin[axis];
        if direction_axis == 0.0 {
            if origin_axis < min[axis] || origin_axis > max[axis] {
                return None;
            }
            continue;
        }
        let first = (min[axis] - origin_axis) / direction_axis;
        let second = (max[axis] - origin_axis) / direction_axis;
        let (near, far) = if first <= second {
            (first, second)
        } else {
            (second, first)
        };
        if near > enter {
            enter = near;
        }
        if far < exit {
            exit = far;
        }
        if enter > exit {
            return None;
        }
    }
    Some((enter, exit))
}

fn ray_triangle_distance(
    origin: [f64; 3],
    direction: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
) -> Option<f64> {
    let edge1 = sub(b, a);
    let edge2 = sub(c, a);
    let p = cross(direction, edge2);
    let determinant = dot(edge1, p);
    if determinant.abs() <= 1e-15 {
        return None;
    }
    let inverse = determinant.recip();
    let tvec = sub(origin, a);
    let u = dot(tvec, p) * inverse;
    if u < -RAY_TRIANGLE_EPSILON || u > 1.0 + RAY_TRIANGLE_EPSILON {
        return None;
    }
    let q = cross(tvec, edge1);
    let v = dot(direction, q) * inverse;
    if v < -RAY_TRIANGLE_EPSILON || u + v > 1.0 + RAY_TRIANGLE_EPSILON {
        return None;
    }
    let t = dot(edge2, q) * inverse;
    (t >= 0.0 && t.is_finite()).then_some(t)
}

impl TriangleMesh3D {
    /// Builds a mesh from positions and triangle indices; triangle normals are
    /// derived from winding.
    ///
    /// # Errors
    /// [`OrientedTriangle3dError::Capacity`] when the mesh exceeds
    /// [`MAX_MESH_TRIANGLES`] or [`MAX_MESH_VERTICES`];
    /// [`OrientedTriangle3dError::InvalidMesh`] for non-finite or out-of-range
    /// vertices, out-of-range indices, degenerate triangles or excessive
    /// extents.
    pub fn new(
        positions: Vec<[f64; 3]>,
        indices: Vec<[u32; 3]>,
    ) -> Result<Self, OrientedTriangle3dError> {
        Self::with_normals(positions, indices, None)
    }

    /// Builds a mesh from an unindexed triangle list.
    ///
    /// # Errors
    /// Same validation as [`TriangleMesh3D::new`].
    pub fn from_triangles(triangles: &[[[f64; 3]; 3]]) -> Result<Self, OrientedTriangle3dError> {
        if triangles.len() > MAX_MESH_TRIANGLES || triangles.len() * 3 > MAX_MESH_VERTICES {
            return Err(OrientedTriangle3dError::Capacity);
        }
        let mut positions = Vec::with_capacity(triangles.len() * 3);
        let mut indices = Vec::with_capacity(triangles.len());
        for (index, triangle) in triangles.iter().enumerate() {
            let base = (index * 3) as u32;
            positions.extend_from_slice(triangle);
            indices.push([base, base + 1, base + 2]);
        }
        Self::new(positions, indices)
    }

    /// Builds a mesh from `f32` positions and indices, widening to `f64`.
    ///
    /// # Errors
    /// Same validation as [`TriangleMesh3D::new`].
    pub fn from_f32(
        positions: &[[f32; 3]],
        indices: &[[u32; 3]],
    ) -> Result<Self, OrientedTriangle3dError> {
        if positions.len() > MAX_MESH_VERTICES || indices.len() > MAX_MESH_TRIANGLES {
            return Err(OrientedTriangle3dError::Capacity);
        }
        let positions = positions
            .iter()
            .map(|point| {
                [
                    f64::from(point[0]),
                    f64::from(point[1]),
                    f64::from(point[2]),
                ]
            })
            .collect();
        Self::new(positions, indices.to_vec())
    }

    /// Builds a mesh with optional precomputed per-triangle normals.
    ///
    /// When `normals` is `Some`, it must have one finite non-zero normal per
    /// triangle, parallel to the winding normal (both directions accepted):
    /// the check is `|dot(unit, winding_normal)| >= 1 - 1e-6`, i.e. within
    /// about `1.4e-3` radians (`sqrt(2e-6)`) of the triangle plane normal.
    /// Supplied normals are normalized and stored, and the winding still
    /// defines the triangle plane used by contact geometry.
    ///
    /// # Errors
    /// Same validation as [`TriangleMesh3D::new`] plus normal validation.
    pub fn with_normals(
        positions: Vec<[f64; 3]>,
        indices: Vec<[u32; 3]>,
        normals: Option<Vec<[f64; 3]>>,
    ) -> Result<Self, OrientedTriangle3dError> {
        if indices.len() > MAX_MESH_TRIANGLES || positions.len() > MAX_MESH_VERTICES {
            return Err(OrientedTriangle3dError::Capacity);
        }
        if positions.iter().any(|point| {
            !finite3(*point) || point.iter().any(|value| value.abs() > MAX_MESH_COORDINATE)
        }) {
            return Err(OrientedTriangle3dError::InvalidMesh);
        }
        if let Some(supplied) = &normals
            && supplied.len() != indices.len()
        {
            return Err(OrientedTriangle3dError::InvalidMesh);
        }
        let mut bounds_min = [f64::INFINITY; 3];
        let mut bounds_max = [f64::NEG_INFINITY; 3];
        for point in &positions {
            for axis in 0..3 {
                bounds_min[axis] = bounds_min[axis].min(point[axis]);
                bounds_max[axis] = bounds_max[axis].max(point[axis]);
            }
        }
        if positions.is_empty() {
            bounds_min = [0.0; 3];
            bounds_max = [0.0; 3];
        } else if (0..3).any(|axis| bounds_max[axis] - bounds_min[axis] > MAX_MESH_EXTENT) {
            return Err(OrientedTriangle3dError::InvalidMesh);
        }

        let mut stored_normals = Vec::with_capacity(indices.len());
        let mut triangle_bounds = Vec::with_capacity(indices.len());
        let mut max_triangle_extent = 0.0_f64;
        for (index, &[ia, ib, ic]) in indices.iter().enumerate() {
            let (vertex_a, vertex_b, vertex_c) = (ia as usize, ib as usize, ic as usize);
            if vertex_a >= positions.len()
                || vertex_b >= positions.len()
                || vertex_c >= positions.len()
            {
                return Err(OrientedTriangle3dError::InvalidMesh);
            }
            let a = positions[vertex_a];
            let b = positions[vertex_b];
            let c = positions[vertex_c];
            let Some((geometric, longest)) = triangle_geometry(a, b, c) else {
                return Err(OrientedTriangle3dError::InvalidMesh);
            };
            max_triangle_extent = max_triangle_extent.max(longest);
            let stored = if let Some(supplied) = &normals {
                let raw = supplied[index];
                if !finite3(raw) {
                    return Err(OrientedTriangle3dError::InvalidMesh);
                }
                let length = norm(raw);
                if length <= 0.0 || !length.is_finite() {
                    return Err(OrientedTriangle3dError::InvalidMesh);
                }
                let unit = scale(raw, length.recip());
                if dot(unit, geometric).abs() < 1.0 - 1e-6 {
                    return Err(OrientedTriangle3dError::InvalidMesh);
                }
                unit
            } else {
                geometric
            };
            stored_normals.push(stored);
            triangle_bounds.push(tri_bounds([a, b, c]));
        }

        let triangle_count = indices.len();
        let mut order: Vec<u32> = (0..triangle_count as u32).collect();
        let centroids: Vec<[f64; 3]> = indices
            .iter()
            .map(|&[ia, ib, ic]| {
                centroid_of([
                    positions[ia as usize],
                    positions[ib as usize],
                    positions[ic as usize],
                ])
            })
            .collect();
        let mut nodes = Vec::with_capacity(triangle_count.saturating_mul(2));
        if triangle_count > 0 {
            build_bvh(
                &mut nodes,
                &mut order,
                &triangle_bounds,
                &centroids,
                0,
                triangle_count,
                0,
            );
        }
        Ok(Self {
            positions,
            indices,
            normals: stored_normals,
            triangle_bounds,
            order,
            nodes,
            bounds_min,
            bounds_max,
            max_triangle_extent,
        })
    }

    /// Number of triangles.
    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.indices.len()
    }

    /// Number of vertices.
    #[must_use]
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// True when the mesh has no triangles.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// World-space vertex positions.
    #[must_use]
    pub fn positions(&self) -> &[[f64; 3]] {
        &self.positions
    }

    /// Triangle vertex indices.
    #[must_use]
    pub fn indices(&self) -> &[[u32; 3]] {
        &self.indices
    }

    /// Stored per-triangle normals (precomputed when supplied, otherwise the
    /// winding normals).
    #[must_use]
    pub fn normals(&self) -> &[[f64; 3]] {
        &self.normals
    }

    /// Axis-aligned bounds of the whole mesh as `(min, max)`.
    #[must_use]
    pub fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        (self.bounds_min, self.bounds_max)
    }

    /// Largest triangle edge length in the mesh (`0` for an empty mesh).
    #[must_use]
    pub fn max_triangle_extent(&self) -> f64 {
        self.max_triangle_extent
    }

    /// Triangle at `index`.
    ///
    /// # Panics
    /// Panics when `index >= triangle_count()`.
    #[must_use]
    pub fn triangle(&self, index: usize) -> StaticTriangle3D {
        let [ia, ib, ic] = self.indices[index];
        StaticTriangle3D {
            a: self.positions[ia as usize],
            b: self.positions[ib as usize],
            c: self.positions[ic as usize],
        }
    }

    /// Stored normal of triangle `index`.
    ///
    /// # Panics
    /// Panics when `index >= triangle_count()`.
    #[must_use]
    pub fn triangle_normal(&self, index: usize) -> [f64; 3] {
        self.normals[index]
    }

    /// Axis-aligned bounds of triangle `index` as `(min, max)`.
    ///
    /// # Panics
    /// Panics when `index >= triangle_count()`.
    #[must_use]
    pub fn triangle_bounds(&self, index: usize) -> ([f64; 3], [f64; 3]) {
        let bounds = self.triangle_bounds[index];
        (bounds.min, bounds.max)
    }

    /// Triangle indices whose bounds overlap `[min, max]`, in ascending
    /// triangle-index order (the deterministic broad-phase order).
    #[must_use]
    pub fn triangles_in_aabb(&self, min: [f64; 3], max: [f64; 3]) -> Vec<usize> {
        let mut out = Vec::new();
        self.query_aabb_raw(min, max, &mut out);
        out.into_iter().map(|index| index as usize).collect()
    }

    /// True when any triangle bound overlaps `[min, max]`.
    #[must_use]
    pub fn overlaps_aabb(&self, min: [f64; 3], max: [f64; 3]) -> bool {
        if self.nodes.is_empty() || !finite3(min) || !finite3(max) {
            return false;
        }
        if (0..3).any(|axis| min[axis] > max[axis]) {
            return false;
        }
        let mut stack = [0u32; MAX_BVH_DEPTH + 2];
        let mut depth = 1usize;
        stack[0] = 0;
        while depth > 0 {
            depth -= 1;
            let node = self.nodes[stack[depth] as usize];
            if !bounds_overlap(node.min, node.max, min, max) {
                continue;
            }
            if node.count > 0 {
                for slot in 0..node.count {
                    let tri = self.order[(node.left + slot) as usize] as usize;
                    let bounds = self.triangle_bounds[tri];
                    if bounds_overlap(bounds.min, bounds.max, min, max) {
                        return true;
                    }
                }
                continue;
            }
            if depth + 2 <= stack.len() {
                stack[depth] = node.left;
                stack[depth + 1] = node.right;
                depth += 2;
            }
        }
        false
    }

    /// Appends triangle indices whose bounds overlap `[min, max]` to `out`,
    /// sorted ascending by triangle index. Used by the solver and mesh-contact
    /// queries; the caller controls the buffer.
    pub(crate) fn query_aabb_raw(&self, min: [f64; 3], max: [f64; 3], out: &mut Vec<u32>) {
        out.clear();
        if self.nodes.is_empty() || !finite3(min) || !finite3(max) {
            return;
        }
        if (0..3).any(|axis| min[axis] > max[axis]) {
            return;
        }
        let mut stack = [0u32; MAX_BVH_DEPTH + 2];
        let mut depth = 1usize;
        stack[0] = 0;
        while depth > 0 {
            depth -= 1;
            let node = self.nodes[stack[depth] as usize];
            if !bounds_overlap(node.min, node.max, min, max) {
                continue;
            }
            if node.count > 0 {
                for slot in 0..node.count {
                    let tri = self.order[(node.left + slot) as usize];
                    let bounds = self.triangle_bounds[tri as usize];
                    if bounds_overlap(bounds.min, bounds.max, min, max) {
                        out.push(tri);
                    }
                }
                continue;
            }
            if depth + 2 <= stack.len() {
                stack[depth] = node.left;
                stack[depth + 1] = node.right;
                depth += 2;
            }
        }
        out.sort_unstable();
    }

    /// Closest point on the mesh to `point`, or `None` for an empty mesh.
    ///
    /// Ties prefer the lower triangle index.
    #[must_use]
    pub fn closest_point(&self, point: [f64; 3]) -> Option<MeshClosestPoint> {
        if self.nodes.is_empty() || !finite3(point) {
            return None;
        }
        let mut best: Option<MeshClosestPoint> = None;
        let mut best_squared = f64::INFINITY;
        let mut stack = [0u32; MAX_BVH_DEPTH + 2];
        let mut depth = 1usize;
        stack[0] = 0;
        while depth > 0 {
            depth -= 1;
            let node = self.nodes[stack[depth] as usize];
            let lower = point_aabb_distance_squared(point, node.min, node.max);
            if let Some(best_value) = best
                && lower > best_value.distance * best_value.distance
            {
                continue;
            }
            if node.count > 0 {
                for slot in 0..node.count {
                    let tri = self.order[(node.left + slot) as usize] as usize;
                    let bounds = self.triangle_bounds[tri];
                    if point_aabb_distance_squared(point, bounds.min, bounds.max) > best_squared {
                        continue;
                    }
                    let triangle = self.triangle(tri);
                    let closest =
                        closest_point_on_triangle(point, triangle.a, triangle.b, triangle.c);
                    let delta = sub(closest, point);
                    let squared = dot(delta, delta);
                    if squared < best_squared
                        || (squared == best_squared
                            && best.is_some_and(|current| tri < current.triangle))
                    {
                        best_squared = squared;
                        best = Some(MeshClosestPoint {
                            point: closest,
                            distance: squared.sqrt(),
                            triangle: tri,
                        });
                    }
                }
                continue;
            }
            if depth + 2 <= stack.len() {
                let left = self.nodes[node.left as usize];
                let right = self.nodes[node.right as usize];
                let left_lower = point_aabb_distance_squared(point, left.min, left.max);
                let right_lower = point_aabb_distance_squared(point, right.min, right.max);
                // Push the farther child first so the nearer one is popped first.
                if left_lower <= right_lower {
                    stack[depth] = node.right;
                    stack[depth + 1] = node.left;
                } else {
                    stack[depth] = node.left;
                    stack[depth + 1] = node.right;
                }
                depth += 2;
            }
        }
        best
    }

    /// First ray/mesh intersection along `direction` within `max_distance`.
    ///
    /// `direction` is normalized internally; zero or non-finite directions
    /// return `None`. Hits are double-sided; the returned normal is oriented to
    /// oppose the ray direction (`normal . direction <= 0`). Ties in distance
    /// prefer the lower triangle index.
    #[must_use]
    pub fn raycast(
        &self,
        origin: [f64; 3],
        direction: [f64; 3],
        max_distance: f64,
    ) -> Option<MeshRayHit> {
        if self.nodes.is_empty()
            || !finite3(origin)
            || !finite3(direction)
            || !max_distance.is_finite()
            || max_distance < 0.0
        {
            return None;
        }
        let length = norm(direction);
        if length <= 0.0 || !length.is_finite() {
            return None;
        }
        let unit = scale(direction, length.recip());
        let mut best: Option<MeshRayHit> = None;
        let mut best_distance = f64::INFINITY;
        let mut stack = [0u32; MAX_BVH_DEPTH + 2];
        let mut depth = 1usize;
        stack[0] = 0;
        while depth > 0 {
            depth -= 1;
            let node = self.nodes[stack[depth] as usize];
            let limit = best_distance.min(max_distance);
            let Some((enter, _)) = ray_aabb_slab(origin, unit, node.min, node.max, limit) else {
                continue;
            };
            if enter > limit {
                continue;
            }
            if node.count > 0 {
                for slot in 0..node.count {
                    let tri = self.order[(node.left + slot) as usize] as usize;
                    let bounds = self.triangle_bounds[tri];
                    let limit = best_distance.min(max_distance);
                    if ray_aabb_slab(origin, unit, bounds.min, bounds.max, limit).is_none() {
                        continue;
                    }
                    let triangle = self.triangle(tri);
                    if let Some(distance) =
                        ray_triangle_distance(origin, unit, triangle.a, triangle.b, triangle.c)
                        && distance <= max_distance
                        && (distance < best_distance
                            || (distance == best_distance
                                && best.is_some_and(|current| tri < current.triangle)))
                    {
                        let point = add(origin, scale(unit, distance));
                        let mut normal = self.normals[tri];
                        if dot(normal, unit) > 0.0 {
                            normal = scale(normal, -1.0);
                        }
                        best_distance = distance;
                        best = Some(MeshRayHit {
                            distance,
                            point,
                            normal,
                            triangle: tri,
                        });
                    }
                }
                continue;
            }
            if depth + 2 <= stack.len() {
                stack[depth] = node.left;
                stack[depth + 1] = node.right;
                depth += 2;
            }
        }
        best
    }

    /// Minimum of `gap_at(triangle_index, triangle)` over every triangle in the
    /// mesh, using `lower_bound(node_min, node_max)` as a conservative lower
    /// bound on the gap of any triangle inside a BVH node.
    ///
    /// Returns `(gap, triangle_index)`; ties prefer the lower triangle index,
    /// and an empty mesh returns `(f64::INFINITY, None)`. The lower bound must
    /// satisfy `lower_bound(node) <= gap_at(triangle)` for every triangle in
    /// that node.
    pub(super) fn search_min_gap<L, G>(&self, lower_bound: L, gap_at: G) -> (f64, Option<usize>)
    where
        L: Fn([f64; 3], [f64; 3]) -> f64,
        G: Fn(usize, &StaticTriangle3D) -> f64,
    {
        if self.nodes.is_empty() {
            return (f64::INFINITY, None);
        }
        let mut best = f64::INFINITY;
        let mut best_triangle: Option<usize> = None;
        let mut stack = [0u32; MAX_BVH_DEPTH + 2];
        let mut depth = 1usize;
        stack[0] = 0;
        while depth > 0 {
            depth -= 1;
            let node = self.nodes[stack[depth] as usize];
            let lower = lower_bound(node.min, node.max);
            if lower > best {
                continue;
            }
            if node.count > 0 {
                for slot in 0..node.count {
                    let tri = self.order[(node.left + slot) as usize] as usize;
                    let bounds = self.triangle_bounds[tri];
                    if lower_bound(bounds.min, bounds.max) > best {
                        continue;
                    }
                    let triangle = self.triangle(tri);
                    let gap = gap_at(tri, &triangle);
                    if gap < best
                        || (gap == best && best_triangle.is_none_or(|current| tri < current))
                    {
                        best = gap;
                        best_triangle = Some(tri);
                    }
                }
                continue;
            }
            if depth + 2 <= stack.len() {
                stack[depth] = node.left;
                stack[depth + 1] = node.right;
                depth += 2;
            }
        }
        (best, best_triangle)
    }
}

fn build_bvh(
    nodes: &mut Vec<BvhNode>,
    order: &mut [u32],
    bounds: &[TriBounds],
    centroids: &[[f64; 3]],
    start: usize,
    end: usize,
    depth: usize,
) -> u32 {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for &tri in &order[start..end] {
        let tri_bounds = bounds[tri as usize];
        for axis in 0..3 {
            min[axis] = min[axis].min(tri_bounds.min[axis]);
            max[axis] = max[axis].max(tri_bounds.max[axis]);
        }
    }
    let index = nodes.len() as u32;
    nodes.push(BvhNode {
        min,
        max,
        left: 0,
        right: 0,
        count: 0,
    });
    let count = end - start;
    if count <= LEAF_TRIANGLES || depth >= MAX_BVH_DEPTH {
        nodes[index as usize] = BvhNode {
            min,
            max,
            left: start as u32,
            right: 0,
            count: count as u32,
        };
        return index;
    }
    let mut centroid_min = [f64::INFINITY; 3];
    let mut centroid_max = [f64::NEG_INFINITY; 3];
    for &tri in &order[start..end] {
        let centroid = centroids[tri as usize];
        for axis in 0..3 {
            centroid_min[axis] = centroid_min[axis].min(centroid[axis]);
            centroid_max[axis] = centroid_max[axis].max(centroid[axis]);
        }
    }
    let mut split_axis = 0usize;
    let mut spread = centroid_max[0] - centroid_min[0];
    for axis in 1..3 {
        let candidate = centroid_max[axis] - centroid_min[axis];
        if candidate > spread {
            spread = candidate;
            split_axis = axis;
        }
    }
    order[start..end].sort_by(|&left, &right| {
        centroids[left as usize][split_axis]
            .total_cmp(&centroids[right as usize][split_axis])
            .then_with(|| left.cmp(&right))
    });
    let middle = start + count / 2;
    let left = build_bvh(nodes, order, bounds, centroids, start, middle, depth + 1);
    let right = build_bvh(nodes, order, bounds, centroids, middle, end, depth + 1);
    nodes[index as usize] = BvhNode {
        min,
        max,
        left,
        right,
        count: 0,
    };
    index
}
