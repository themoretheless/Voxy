//! Conservative analytic occlusion. Only a projected convex union of actual
//! triangles is allowed to cover a target. No previous-frame depth, readback,
//! simplified silhouette or inferred solid volume.
use super::ScreenBounds;
use crate::SceneMesh;
use glam::{Mat4, Vec2, Vec3};
use std::{cmp::Reverse, collections::BinaryHeap};

const MESH_FACES: usize = 12;
const VIEW_FACES: usize = u64::BITS as usize;
// Enough to resolve a typical door frame or two overlapping wall panels.
// Exhausting the budget only increases overdraw.
const MAX_SPLITS: usize = 12;

#[derive(Clone, Copy, Debug)]
pub(super) struct Face([Vec3; 4]);

fn triangle(mesh: &SceneMesh, indices: &[u32]) -> [Vec3; 3] {
    [indices[0], indices[1], indices[2]].map(|i| Vec3::from(mesh.vertices()[i as usize].position))
}

// Join only along an exact, oppositely oriented shared edge. Convexity and
// winding are checked again after projection to reject folds and silhouettes.
fn joined(a: [Vec3; 3], b: [Vec3; 3]) -> Option<Face> {
    for i in 0..3 {
        for j in 0..3 {
            if a[i] == b[(j + 1) % 3] && a[(i + 1) % 3] == b[j] {
                return Some(Face([a[i], b[(j + 2) % 3], a[(i + 1) % 3], a[(i + 2) % 3]]));
            }
        }
    }
    None
}

pub(super) fn faces(mesh: &SceneMesh) -> Box<[Face]> {
    // A fixed-size working set even for a large level mesh. Adjacency in
    // the index stream is an opportunity, never a watertightness assumption.
    let mut best = Vec::new();
    let mut indices = mesh.indices();
    while indices.len() >= 3 {
        let a = triangle(mesh, indices);
        indices = &indices[3..];
        let area = (a[1] - a[0]).cross(a[2] - a[0]).length_squared();
        if !(area > 0. && area.is_finite()) {
            continue;
        }
        let mut face = Face([a[0], a[1], a[2], a[0]]);
        if indices.len() >= 3
            && let Some(pair) = joined(a, triangle(mesh, indices))
        {
            face = pair;
            indices = &indices[3..];
        }
        if best.len() == MESH_FACES {
            let &(_, smallest) = best.last().unwrap();
            if area <= smallest {
                continue;
            }
            best.pop();
        }
        let at = best.partition_point(|&(_, value)| value >= area);
        best.insert(at, (face, area));
    }
    best.into_iter().map(|(face, _)| face).collect()
}

#[derive(Debug)]
struct Cover {
    owner: usize,
    farthest: f32,
    // Inward normalized edge equations in viewport pixel coordinates.
    edges: [Vec3; 4],
    min: Vec2,
    max: Vec2,
}

impl Face {
    fn project(self, owner: usize, mvp: Mat4, size: Vec2, reversed: bool) -> Option<Cover> {
        let count = if self.0[0] == self.0[3] { 3 } else { 4 };
        let mut points = [Vec2::ZERO; 4];
        let mut farthest = 0_f32;
        let mut radius = 1_f32;
        for (dst, p) in points.iter_mut().zip(self.0).take(count) {
            let q = mvp * p.extend(1.);
            let error = mvp.abs() * p.abs().extend(1.) * (16. * f32::EPSILON);
            if !q.is_finite()
                || !error.is_finite()
                || q.w <= error.w + f32::MIN_POSITIVE
                || q.z <= error.z
                || q.z + error.z >= q.w - error.w
            {
                return None;
            }
            let ndc = q.truncate() / q.w;
            let delta = (error.truncate() + ndc.abs() * error.w) / (q.w - error.w);
            *dst = (ndc.truncate() + 1.) * (0.5 * size);
            // Bound raster subpixel rounding and transform cancellation.
            radius = radius.max(1. + (delta.truncate() * size).max_element());
            let depth = if reversed { 1. - ndc.z } else { ndc.z };
            farthest = farthest.max(depth + delta.z + 8. * f32::EPSILON);
            if !dst.is_finite() || dst.abs().max_element() > 1.0e6 || !radius.is_finite() {
                return None;
            }
        }
        let points = &points[..count];
        let min = points.iter().copied().fold(size, Vec2::min).max(Vec2::ZERO);
        let max = points.iter().copied().fold(Vec2::ZERO, Vec2::max).min(size);
        if (max - min).min_element() < 4. * radius {
            return None;
        }
        let winding = (points[1] - points[0])
            .perp_dot(points[2] - points[0])
            .signum();
        let mut edges = [Vec3::ZERO; 4];
        for (i, &a) in points.iter().enumerate() {
            let b = points[(i + 1) % count];
            let inward = (b - a).perp().try_normalize()? * winding;
            // Every non-edge corner must be strictly inside. This also
            // excludes near-degenerate triangles and backfolded pairs.
            for (j, &p) in points.iter().enumerate() {
                if j != i && j != (i + 1) % count && inward.dot(p - a) <= 4. * radius {
                    return None;
                }
            }
            edges[i] = inward.extend(-inward.dot(a) - 2. * radius);
        }
        Some(Cover {
            owner,
            farthest,
            edges,
            min,
            max,
        })
    }
}

impl Cover {
    fn covers(&self, target: ScreenBounds) -> bool {
        if target.nearest <= self.farthest
            || self.min.cmpgt(target.min).any()
            || self.max.cmplt(target.max).any()
        {
            return false;
        }
        self.edges.iter().all(|edge| {
            // Minimum signed distance over the *whole* rectangle.
            let n = edge.truncate();
            let p = Vec2::select(n.cmpge(Vec2::ZERO), target.min, target.max);
            n.dot(p) + edge.z >= 0.
        })
    }
}

#[derive(Debug, Default)]
pub(crate) struct Occluders {
    faces: Vec<Cover>,
    // Positive finite screen areas sort by their unsigned bit patterns.
    areas: BinaryHeap<Reverse<(u32, usize)>>,
}

impl Occluders {
    pub(super) fn add(&mut self, owner: usize, faces: &[Face], mvp: Mat4, viewport: [u32; 2]) {
        let size = Vec2::new(viewport[0] as f32, viewport[1] as f32);
        for &face in faces {
            if let Some(cover) = face.project(owner, mvp, size, false) {
                self.insert(cover);
            }
        }
    }

    /// Reverse-Z voxel draws supply an actual opaque, front-facing quad.
    /// Small patches rarely hide another chunk and cost per-view tests.
    pub(crate) fn add_reverse_quad(
        &mut self,
        owner: usize,
        points: [Vec3; 4],
        mvp: Mat4,
        size: Vec2,
    ) -> bool {
        if let Some(cover) = Face(points).project(owner, mvp, size, true)
            && (cover.max - cover.min).min_element() >= (size.min_element() * 0.06).max(16.)
        {
            self.insert(cover);
            return true;
        }
        false
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    pub(crate) fn hidden_reversed(&self, owner: usize, rect: ScreenBounds, size: Vec2) -> bool {
        if !rect.nearest.is_finite() || !rect.farthest.is_finite() {
            return false;
        }
        // Clip the target to the viewport. Keep this separate from the
        // unclipped footprint used for detail selection.
        let target = ScreenBounds {
            min: rect.min.max(Vec2::ZERO),
            max: rect.max.min(size),
            nearest: 1. - rect.farthest,
            farthest: 1. - rect.nearest,
        };
        target.min.cmplt(target.max).all() && self.hidden(owner, target, true)
    }

    fn insert(&mut self, cover: Cover) {
        let area = (cover.max - cover.min).element_product().to_bits();
        let index = if self.faces.len() < VIEW_FACES {
            self.faces.push(cover);
            self.faces.len() - 1
        } else {
            let &Reverse((smallest, index)) = self.areas.peek().unwrap();
            if area <= smallest {
                return;
            }
            self.areas.pop();
            self.faces[index] = cover;
            index
        };
        self.areas.push(Reverse((area, index)));
    }

    pub(super) fn hidden(&self, index: usize, rect: ScreenBounds, all_opaque: bool) -> bool {
        let mut possible = 0u64;
        for (i, f) in self.faces.iter().enumerate() {
            if f.farthest >= rect.nearest || f.owner == index || (!all_opaque && f.owner > index) {
                continue;
            }
            if f.covers(rect) {
                return true;
            }
            if f.min.cmplt(rect.max).all() && f.max.cmpgt(rect.min).all() {
                possible |= 1 << i;
            }
        }
        if possible.count_ones() < 2 {
            return false;
        }
        // A corner test alone would miss a window or an uncovered seam.
        // Use it only for early rejection, then prove coverage of every cell.
        for x in [rect.min.x, rect.max.x] {
            for y in [rect.min.y, rect.max.y] {
                let p = Vec2::new(x, y);
                let sample = ScreenBounds {
                    min: p,
                    max: p,
                    ..rect
                };
                let mut bits = possible;
                while bits != 0 {
                    let i = bits.trailing_zeros() as usize;
                    if self.faces[i].covers(sample) {
                        break;
                    }
                    bits &= bits - 1;
                }
                if bits == 0 {
                    return false;
                }
            }
        }
        let mut budget = MAX_SPLITS;
        self.covered(rect, possible, &mut budget)
    }

    // Recursively cover two closed subrectangles. Each accepted leaf
    // belongs to one exact opaque face with a strict depth margin. The
    // shared boundary is checked twice, never rounded to a tile centre.
    fn covered(&self, rect: ScreenBounds, mut candidates: u64, budget: &mut usize) -> bool {
        let mut intersecting = 0u64;
        while candidates != 0 {
            let i = candidates.trailing_zeros() as usize;
            let f = &self.faces[i];
            if f.covers(rect) {
                return true;
            }
            if f.min.cmplt(rect.max).all() && f.max.cmpgt(rect.min).all() {
                intersecting |= 1 << i;
            }
            candidates &= candidates - 1;
        }
        if intersecting.count_ones() < 2 || *budget == 0 {
            return false;
        }
        *budget -= 1;
        let axis = usize::from(rect.extent_px().y > rect.extent_px().x);
        let middle = (rect.min[axis] + rect.max[axis]) * 0.5;
        let (mut a, mut b) = (rect, rect);
        a.max[axis] = middle;
        b.min[axis] = middle;
        self.covered(a, intersecting, budget) && self.covered(b, intersecting, budget)
    }
}
