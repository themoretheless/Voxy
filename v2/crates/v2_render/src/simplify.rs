//! Coarser versions of a mesh for when it is small in the picture. They use the vertices of the
//! mesh itself, so only triangles are added. How far they are off is an estimate for the eye;
//! colliders always have all triangles.

use v2_math::{Vec2, Vec3};

const TRIANGLES: std::ops::RangeInclusive<usize> = 256..=196_608;
const MAX_VERTICES: usize = 131_072;
const MAX_LEVELS: usize = 5;
const MAX_PASSES: usize = 16;
/// Neighbours that a vertex may have to be taken out.
const MIN_RING: usize = 4;
const MAX_RING: usize = 12;

/// What the levels of a mesh depend on. All lists but `positions` and `indices` may be empty.
pub(crate) struct Surface<'a> {
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub uvs: &'a [[f32; 2]],
    pub colors: &'a [[f32; 4]],
    pub indices: &'a [u32],
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Level {
    /// How far it may be off, in units of the mesh.
    pub error: f32,
    pub indices: Vec<u32>,
}

/// Levels from fine to coarse without the mesh itself. None if it is small or not fit for it.
pub(crate) fn simplify(surface: &Surface) -> Vec<Level> {
    let mut levels: Vec<Level> = Vec::new();
    let Some(mut work) = Work::new(surface) else {
        return levels;
    };
    let mut last = work.triangles.len();
    for _ in 0..MAX_PASSES {
        let removed = work.pass();
        let now = work.triangles.len();
        if removed == 0 || now < 16 {
            break;
        }
        if now * 4 <= last * 3 {
            // Nothing changes near the camera, not even where all is flat.
            let least = (2 << levels.len()) as f32 / 768.0;
            let worst = work.errors.iter().fold(least, |a, &b| a.max(b)) * work.diameter;
            let before = levels.last().map_or(0.0, |l| l.error);
            levels.push(Level {
                error: worst.max(before),
                indices: work.triangles.as_flattened().to_vec(),
            });
            last = now;
        }
        if levels.len() == MAX_LEVELS || removed * 200 < now {
            break;
        }
    }
    levels
}

/// Edge of a triangle opposite of a vertex, in the direction in which it goes around.
#[derive(Clone, Copy, Default)]
struct Edge {
    from: u32,
    to: u32,
    triangle: u32,
}

/// What lies around a vertex, against the clock and relative to it.
struct Ring {
    count: usize,
    ids: [u32; MAX_RING],
    points: [Vec3; MAX_RING],
    uvs: [Vec2; MAX_RING],
    normal: Vec3,
    /// How far the surface may move when the vertex goes.
    shift: f32,
    /// Side to which the uvs turn, 0 if they are all the same.
    turn: f32,
}

struct Work<'a> {
    surface: &'a Surface<'a>,
    /// In units of the diameter, from the middle of the mesh.
    positions: Vec<Vec3>,
    diameter: f32,
    triangles: Vec<[u32; 3]>,
    /// How far each triangle is off by now.
    errors: Vec<f32>,
    /// Edges around vertex `v` are those from `first[v]` to `first[v + 1]`.
    first: Vec<u32>,
    edges: Vec<Edge>,
    /// Vertices that are left, mixed up so that a grid gets no stripes.
    order: Vec<u32>,
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

fn unit(v: Vec3) -> Option<Vec3> {
    let length = v.length();
    (length > 0.0 && length.is_finite()).then(|| v / length)
}

impl<'a> Work<'a> {
    fn new(surface: &'a Surface) -> Option<Self> {
        let (points, count) = (surface.positions, surface.indices.len() / 3);
        let is_seen_through = surface.colors.iter().any(|c| c[3] < 1.0);
        let is_known = |&i: &u32| (i as usize) < points.len();
        if !TRIANGLES.contains(&count)
            || points.len() > MAX_VERTICES.min(2 * count)
            || is_seen_through
            || !surface.indices.iter().all(is_known)
        {
            return None;
        }
        let ends = |pick: fn(f32, f32) -> f32| {
            let all = points.iter().copied();
            Vec3::from(
                all.reduce(|a, b| [0, 1, 2].map(|i| pick(a[i], b[i])))
                    .unwrap_or_default(),
            )
        };
        let (min, max) = (ends(f32::min), ends(f32::max));
        let diameter = (max - min).length();
        let is_finite = points.iter().flatten().all(|v| v.is_finite());
        if !is_finite || !diameter.is_finite() || diameter <= 0.0 {
            return None;
        }
        let middle = (min + max) * 0.5;
        let place = |&p: &[f32; 3]| (Vec3::from(p) - middle) / diameter;
        let mut order: Vec<u32> = (0..points.len() as u32).collect();
        order.sort_unstable_by_key(|v| v.wrapping_mul(0x9E37_79B1));
        Some(Self {
            surface,
            positions: points.iter().map(place).collect(),
            diameter,
            triangles: surface.indices.as_chunks().0.to_vec(),
            errors: vec![0.0; count],
            first: Vec::new(),
            edges: Vec::new(),
            order,
        })
    }

    /// Takes out vertices that are no neighbours of each other, and returns how many.
    fn pass(&mut self) -> usize {
        self.find_edges();
        let mut is_fixed = vec![false; self.positions.len()];
        let mut goes_to: Vec<u32> = (0..self.positions.len() as u32).collect();
        let mut removed = 0;
        for &v in &self.order {
            let Some((to, error)) = self.collapse(v, &is_fixed) else {
                continue;
            };
            goes_to[v as usize] = to;
            for edge in around(&self.first, &self.edges, v) {
                is_fixed[edge.from as usize] = true;
                self.errors[edge.triangle as usize] = error;
            }
            removed += 1;
        }
        self.order.retain(|&v| goes_to[v as usize] == v);
        let mut left = 0;
        for i in 0..self.triangles.len() {
            let [a, b, c] = self.triangles[i].map(|v| goes_to[v as usize]);
            let is_flat = a == b || b == c || c == a;
            if !is_flat || self.triangles[i] == [a, b, c] {
                self.triangles[left] = [a, b, c];
                self.errors[left] = self.errors[i];
                left += 1;
            }
        }
        self.triangles.truncate(left);
        self.errors.truncate(left);
        removed
    }

    fn find_edges(&mut self) {
        let corners = self.triangles.as_flattened();
        self.first.clear();
        self.first.resize(self.positions.len() + 1, 0);
        for &v in corners {
            self.first[v as usize + 1] += 1;
        }
        for v in 1..self.first.len() {
            self.first[v] += self.first[v - 1];
        }
        let mut next = self.first.clone();
        self.edges.clear();
        self.edges.resize(corners.len(), Edge::default());
        for (i, t) in self.triangles.iter().enumerate() {
            for k in 0..3 {
                let at = &mut next[t[k] as usize];
                self.edges[*at as usize] = Edge {
                    from: t[(k + 1) % 3],
                    to: t[(k + 2) % 3],
                    triangle: i as u32,
                };
                *at += 1;
            }
        }
    }

    /// The neighbour that a vertex can be moved onto with the least harm to the triangles around
    /// it, and how far they are off then.
    fn collapse(&self, v: u32, is_fixed: &[bool]) -> Option<(u32, f32)> {
        let edges = around(&self.first, &self.edges, v);
        if is_fixed[v as usize] || !(MIN_RING..=MAX_RING).contains(&edges.len()) {
            return None;
        }
        let ring = self.ring(v, edges)?;
        let errors = edges.iter().map(|e| self.errors[e.triangle as usize]);
        let before = errors.fold(0.0, f32::max);
        let (mut best, mut found) = (0.0, None);
        for (i, &to) in ring.ids[..ring.count].iter().enumerate() {
            let there = around(&self.first, &self.edges, to);
            if is_fixed[to as usize] || there.len() > 2 * MAX_RING {
                continue;
            }
            let length = ring.points[i].length();
            let score = ring.shape_after(i) / length;
            // A new edge that is one already would glue two sides of something thin together.
            let is_glued = |k: usize| {
                let id = ring.ids[(i + k) % ring.count];
                there.iter().any(|e| e.from == id || e.to == id)
            };
            if score <= best || (2..ring.count - 1).any(is_glued) {
                continue;
            }
            let error = before + ring.shift.max(0.05 * length);
            if error <= 0.18 {
                (best, found) = (score, Some((to, error)));
            }
        }
        found
    }

    /// None at a border, at a seam, where the surface bends or where more than one meets.
    fn ring(&self, v: u32, edges: &[Edge]) -> Option<Ring> {
        let of = |id: u32| id as usize;
        let count = edges.len();
        let color = |id: u32| self.surface.colors.get(of(id));
        let uv = |id: u32| {
            let uv = self.surface.uvs.get(of(id)).copied().unwrap_or_default();
            Vec2::new(uv[0], uv[1])
        };
        let mut ring = Ring {
            count,
            ids: [0; MAX_RING],
            points: [Vec3::ZERO; MAX_RING],
            uvs: [Vec2::ZERO; MAX_RING],
            normal: Vec3::ZERO,
            shift: 0.0,
            turn: 0.0,
        };
        let mut id = edges[0].from;
        for i in 0..count {
            if id == v || ring.ids[..i].contains(&id) || color(id) != color(v) {
                return None;
            }
            ring.ids[i] = id;
            ring.points[i] = self.positions[of(id)] - self.positions[of(v)];
            ring.uvs[i] = uv(id) - uv(v);
            id = edges.iter().find(|e| e.from == id)?.to;
        }
        if id != ring.ids[0] {
            return None;
        }

        let mut faces = [Vec3::ZERO; MAX_RING];
        let mut sum = Vec3::ZERO;
        for (i, face) in faces[..count].iter_mut().enumerate() {
            let n = ring.points[i].cross(ring.points[(i + 1) % count]);
            sum += n;
            *face = unit(n)?;
        }
        ring.normal = unit(sum)?;
        let normal_at = |id: u32| {
            let n = self.surface.normals.get(of(id)).copied();
            unit(n.unwrap_or_default().into())
        };
        let own = normal_at(v);
        let (mut low, mut high) = (0.0f32, 0.0f32);
        for i in 0..count {
            let is_smooth = match (own, normal_at(ring.ids[i])) {
                (Some(a), Some(b)) => a.dot(b) >= 0.90,
                (a, b) => a.is_none() && b.is_none(),
            };
            let bends = faces[i].dot(faces[(i + 1) % count]) < 0.90;
            if faces[i].dot(ring.normal) < 0.93 || bends || !is_smooth {
                return None;
            }
            let height = ring.normal.dot(ring.points[i]);
            (low, high) = (low.min(height), high.max(height));
        }
        ring.shift = (high - low).max(ring.read_uvs()?);
        Some(ring)
    }
}

fn around<'a>(first: &[u32], edges: &'a [Edge], v: u32) -> &'a [Edge] {
    &edges[first[v as usize] as usize..first[v as usize + 1] as usize]
}

impl Ring {
    /// Whether the uvs lie around that of the vertex as the points do. Tells how far a spot of the
    /// picture may move on the surface: the places are compared with those that the uvs would give
    /// if the picture were stretched evenly.
    fn read_uvs(&mut self) -> Option<f32> {
        let uvs = &self.uvs[..self.count];
        let (mut uu, mut vv, mut uv) = (0.0, 0.0, 0.0);
        let (mut pu, mut pv) = (Vec3::ZERO, Vec3::ZERO);
        for (&d, &p) in uvs.iter().zip(&self.points) {
            uu += d.x * d.x;
            vv += d.y * d.y;
            uv += d.x * d.y;
            pu += p * d.x;
            pv += p * d.y;
        }
        if uu + vv == 0.0 {
            return Some(0.0);
        }
        let det = uu * vv - uv * uv;
        if det.is_nan() || det <= 1e-6 * (uu + vv) * (uu + vv) {
            return None;
        }
        let turn = cross(uvs[0], uvs[1]).signum();
        let mut rounds = 0;
        for (i, &a) in uvs.iter().enumerate() {
            let b = uvs[(i + 1) % uvs.len()];
            if !keeps_side(turn, a, b) {
                return None;
            }
            rounds += u32::from(a.y <= 0.0 && b.y > 0.0);
        }
        if rounds != 1 {
            return None;
        }
        self.turn = turn;
        let (along_u, along_v) = ((pu * vv - pv * uv) / det, (pv * uu - pu * uv) / det);
        let (mut low, mut high) = (Vec3::ZERO, Vec3::ZERO);
        for (d, &p) in uvs.iter().zip(&self.points) {
            let off = p - along_u * d.x - along_v * d.y;
            (low, high) = (low.min(off), high.max(off));
        }
        Some((high - low).length())
    }

    /// How well shaped the worst triangle is when all start at neighbour `to`, 0 if one is too
    /// thin, tilted or turned over, also in the picture.
    fn shape_after(&self, to: usize) -> f32 {
        let mut worst = 1.0f32;
        for k in 1..self.count - 1 {
            let [i, j] = [to + k, to + k + 1].map(|i| i % self.count);
            let (a, b) = (
                self.points[i] - self.points[to],
                self.points[j] - self.points[to],
            );
            let normal = a.cross(b);
            let area = normal.dot(self.normal);
            let sides = a.length_sq() + b.length_sq() + (a - b).length_sq();
            let is_turned = self.turn != 0.0
                && !keeps_side(
                    self.turn,
                    self.uvs[i] - self.uvs[to],
                    self.uvs[j] - self.uvs[to],
                );
            if area <= 0.07 * sides || area < 0.9 * normal.length() || is_turned {
                return 0.0;
            }
            worst = worst.min(area / sides);
        }
        worst
    }
}

fn keeps_side(turn: f32, a: Vec2, b: Vec2) -> bool {
    turn * cross(a, b) > 1e-5 * (a.length_sq() + b.length_sq())
}

/// The coarsest of the levels with these errors that is less than a pixel off, where `scale` is the
/// number of pixels per unit of the mesh. `before` keeps it from going back and forth. It may be
/// from another mesh, which had more of them.
pub(crate) fn choose_level(errors: &[f32], scale: f32, before: Option<usize>) -> usize {
    choose(errors, scale, before, 1.0, 0.15)
}

fn choose(errors: &[f32], scale: f32, before: Option<usize>, target: f32, dead: f32) -> usize {
    let limit = before.map_or(target, |_| target * (1.0 - dead));
    let fits = |&i: &usize| errors[i] * scale <= limit;
    let level = (0..errors.len()).rev().find(fits).unwrap_or(0);
    match before {
        Some(old)
            if old > level
                && errors
                    .get(old)
                    .is_some_and(|e| e * scale <= target * (1.0 + dead)) =>
        {
            old
        }
        _ => level,
    }
}

/// Pixels per metre at a box whose corners are given relative to the camera. `pixels` is the
/// height of the picture for a distance of one metre. None if the box comes too near.
pub(crate) fn pixels_per_metre(
    corners: &[Vec3; 8],
    forward: Vec3,
    near: f32,
    pixels: f32,
) -> Option<f32> {
    let (mut depth, mut aside) = (f32::MAX, 0.0f32);
    for &p in corners {
        let d = p.dot(forward);
        depth = depth.min(d);
        aside = aside.max((p - forward * d).length());
    }
    (depth > near).then(|| pixels / depth * 1.0f32.hypot(aside / depth))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[derive(Clone, Default)]
    struct Mesh {
        positions: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        uvs: Vec<[f32; 2]>,
        colors: Vec<[f32; 4]>,
        indices: Vec<u32>,
    }

    impl Mesh {
        fn levels(&self) -> Vec<Level> {
            simplify(&Surface {
                positions: &self.positions,
                normals: &self.normals,
                uvs: &self.uvs,
                colors: &self.colors,
                indices: &self.indices,
            })
        }
    }

    /// `size` by `size` squares from 0 to 1 with a gentle wave.
    fn sheet(size: u32) -> Mesh {
        let mut mesh = Mesh::default();
        for y in 0..=size {
            for x in 0..=size {
                let [u, v] = [x, y].map(|i| i as f32 / size as f32);
                let height = 0.02 * (u * 5.0).sin() * (v * 4.0).cos();
                mesh.positions.push([u, height, 1.0 - v]);
                mesh.uvs.push([u, v]);
                if x < size && y < size {
                    let a = y * (size + 1) + x;
                    let b = a + size + 1;
                    mesh.indices.extend([a, a + 1, b + 1, a, b + 1, b]);
                }
            }
        }
        mesh
    }

    fn normal(mesh: &Mesh, t: &[u32]) -> Vec3 {
        let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(mesh.positions[t[i] as usize]));
        (b - a).cross(c - a)
    }

    /// Edges with a triangle on one side only.
    fn border(indices: &[u32]) -> HashSet<(u32, u32)> {
        let mut edges = HashSet::new();
        for t in indices.chunks(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                assert!(edges.insert((a, b)), "two triangles on one side of an edge");
            }
        }
        let is_open = |&(a, b): &(u32, u32)| !edges.contains(&(b, a));
        edges.iter().copied().filter(is_open).collect()
    }

    #[test]
    fn simplified_levels_keep_borders_seams_and_winding() {
        // Half of it is red: the border between the colours is a seam as well.
        let size = 40;
        let mut mesh = sheet(size);
        let red = |p: &[f32; 3]| match p[0] < 0.5 {
            true => [1.0, 0.0, 0.0, 1.0],
            false => [1.0; 4],
        };
        mesh.colors = mesh.positions.iter().map(red).collect();
        let levels = mesh.levels();
        assert!(levels.len() >= 3, "{}", levels.len());
        let edge = border(&mesh.indices);
        assert_eq!(edge.len(), 4 * size as usize);
        let mut before = (0.0, mesh.indices.len());
        for level in &levels {
            assert!(level.error > before.0 && level.indices.len() * 4 <= before.1 * 3);
            before = (level.error, level.indices.len());
            assert_eq!(border(&level.indices), edge, "a hole or a torn border");
            let mut area = 0.0;
            for t in level.indices.chunks(3) {
                let n = normal(&mesh, t);
                assert!(n.y > 0.0, "turned over");
                area += n.y * 0.5;
                // Colours meet where they did: no triangle reaches over the first red column.
                let mut reds = t.iter().filter(|&&i| mesh.colors[i as usize][1] == 0.0);
                let is_mixed = reds.next().is_some() && reds.count() < 2;
                let xs = t.iter().map(|&i| mesh.positions[i as usize][0]);
                let near = |x: f32| (0.47..0.51).contains(&x);
                assert!(!is_mixed || xs.into_iter().all(near), "a smeared colour");
            }
            assert!((area - 1.0).abs() < 1e-3, "{area}");
        }
        let last = levels.last().unwrap();
        // The other half collapses all the same.
        assert!(last.indices.len() * 5 < mesh.indices.len());
    }

    #[test]
    fn levels_stay_as_near_as_they_say() {
        let mesh = sheet(48);
        for level in mesh.levels() {
            for (p, _) in mesh.positions.iter().zip(0..).step_by(7) {
                // Height of the coarse sheet above the same spot.
                let height = level.indices.chunks(3).find_map(|t| {
                    let corner = |i: usize| mesh.positions[t[i] as usize];
                    let flat = |q: [f32; 3]| Vec2::new(q[0], -q[2]);
                    let (a, b, c) = (flat(corner(0)), flat(corner(1)), flat(corner(2)));
                    let at = flat(*p);
                    let all = cross(b - a, c - a);
                    let shares = [
                        cross(b - at, c - at) / all,
                        cross(c - at, a - at) / all,
                        cross(a - at, b - at) / all,
                    ];
                    let inside = shares.iter().all(|&s| s > -1e-4);
                    inside.then(|| (0..3).map(|i| shares[i] * corner(i)[1]).sum::<f32>())
                });
                let off = (height.unwrap() - p[1]).abs();
                assert!(off <= level.error, "{off} at an error of {}", level.error);
            }
        }
    }

    #[test]
    fn simplify_is_deterministic() {
        let levels = sheet(32).levels();
        assert!(!levels.is_empty());
        assert_eq!(levels, sheet(32).levels());
    }

    #[test]
    fn small_and_broken_meshes_stay_whole() {
        assert!(!sheet(12).levels().is_empty());
        assert!(sheet(11).levels().is_empty(), "242 triangles");
        let broken = |change: &dyn Fn(&mut Mesh)| {
            let mut mesh = sheet(16);
            change(&mut mesh);
            mesh.levels()
        };
        assert!(broken(&|m| m.positions[40][1] = f32::NAN).is_empty());
        assert!(broken(&|m| m.positions.fill([1.0; 3])).is_empty());
        assert!(broken(&|m| m.indices[7] = 1_000_000).is_empty());
        assert!(broken(&|m| m.colors = vec![[1.0, 1.0, 1.0, 0.5]; m.positions.len()]).is_empty());
        // Triangles that share no vertices have nothing but borders.
        let soup = broken(&|m| {
            m.positions = m.indices.iter().map(|&i| m.positions[i as usize]).collect();
            m.uvs.clear();
            m.indices = (0..m.indices.len() as u32).collect();
        });
        assert!(soup.is_empty());
        // Two sheets that share one vertex, three that share an edge.
        let count = |indices: &[u32], v: u32| indices.iter().filter(|&&i| i == v).count();
        let fan = broken(&|m| {
            let (points, triangles) = (m.positions.len() as u32, m.indices.clone());
            let up = |p: &[f32; 3]| [p[0], p[1] + 0.3, p[2]];
            m.positions.extend(m.positions.clone().iter().map(up));
            m.uvs.extend(m.uvs.clone());
            let middle = points / 2;
            let other = |i: u32| if i == middle { i } else { i + points };
            m.indices.extend(triangles.iter().map(|&i| other(i)));
        });
        let middle = 17 * 17 / 2;
        assert!(!fan.is_empty());
        assert!(fan.iter().all(|l| count(&l.indices, middle) > 0));
    }

    #[test]
    fn creases_and_torn_pictures_are_left_alone() {
        let size = 24u32;
        let ridge = |indices: &[u32]| {
            let all: HashSet<u32> = indices.iter().copied().collect();
            all.into_iter()
                .filter(|v| v % (size + 1) == size / 2)
                .count()
        };
        let whole = size as usize + 1;
        // A roof: whatever lies on its ridge stays there.
        for slope in [45.0f32, 25.0, 15.0].map(|deg| deg.to_radians().tan()) {
            let mut roof = sheet(size);
            for p in &mut roof.positions {
                p[1] = -slope * (p[0] - 0.5).abs();
            }
            let levels = roof.levels();
            assert!(!levels.is_empty());
            assert!(levels.iter().all(|l| ridge(&l.indices) == whole));
        }
        // Mirrored in the middle: its uvs fold there.
        let mut folded = sheet(size);
        for uv in &mut folded.uvs {
            uv[0] = (uv[0] - 0.5).abs();
        }
        let levels = folded.levels();
        assert!(!levels.is_empty());
        assert!(levels.iter().all(|l| ridge(&l.indices) == whole));
        // Normals that differ make an edge, too.
        let mut bent = sheet(size);
        let normal = |p: &[f32; 3]| match p[0] < 0.5 {
            true => [-0.6, 0.8, 0.0],
            false => [0.6, 0.8, 0.0],
        };
        bent.normals = bent.positions.iter().map(normal).collect();
        assert!(bent.levels().iter().all(|l| ridge(&l.indices) == whole));
    }

    #[test]
    fn random_meshes_come_through_in_one_piece() {
        let mut seed = 11u32;
        let mut random = move |end: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % end
        };
        for round in 0..60 {
            let mut mesh = sheet(20 + random(12));
            let points = mesh.positions.len() as u32;
            let bump = random(30) as f32 * 2e-4;
            for p in &mut mesh.positions {
                p[1] += random(100) as f32 * 0.01 * bump;
            }
            if round % 2 == 0 {
                mesh.normals = vec![[0.0, 1.0, 0.0]; points as usize];
                let edge = border(&mesh.indices);
                for level in mesh.levels() {
                    assert_eq!(border(&level.indices), edge);
                }
                continue;
            }
            // Nonsense of all kinds is taken or left, but never stops the game.
            for _ in 0..random(200) {
                let at = random(mesh.indices.len() as u32) as usize;
                mesh.indices[at] = random(points);
            }
            let odd = [f32::NAN, f32::INFINITY, 0.0, 1e38];
            for _ in 0..random(20) {
                let odd = odd[random(4) as usize];
                mesh.uvs[random(points) as usize] = [odd, 1.0];
                mesh.normals.resize(points as usize - 5, [0.0, 1.0, 0.0]);
                mesh.normals[random(points - 5) as usize] = [odd, odd, 0.0];
            }
            for level in mesh.levels() {
                assert!(level.error.is_finite() && level.indices.len() < mesh.indices.len());
                assert!(level.indices.iter().all(|&i| i < points));
            }
        }
    }

    /// The mesh with more triangles beside it, and the number of the first new vertex.
    fn with_more(points: &[[f32; 3]], triangles: &[[u32; 3]]) -> (Mesh, u32) {
        let mut mesh = sheet(16);
        mesh.uvs.clear();
        let first = mesh.positions.len() as u32;
        mesh.positions.extend(points);
        mesh.indices
            .extend(triangles.as_flattened().iter().map(|i| first + i));
        (mesh, first)
    }

    fn collapse(mesh: &Mesh, v: u32) -> Option<u32> {
        let surface = Surface {
            positions: &mesh.positions,
            normals: &[],
            uvs: &[],
            colors: &[],
            indices: &mesh.indices,
        };
        let mut work = Work::new(&surface).unwrap();
        work.find_edges();
        let is_fixed = vec![false; mesh.positions.len()];
        work.collapse(v, &is_fixed).map(|c| c.0)
    }

    #[test]
    fn an_edge_is_not_made_twice() {
        // A flat hexagon with a low roof. The middle is nearest to a corner from which the
        // underside is cut into triangles.
        let mut points = vec![[0.1, 0.0, 0.004]];
        points.extend((0..6).map(|i| {
            let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
            [0.2 * cos, 0.2 * sin, 0.0]
        }));
        let roof = [0, 1, 2, 3, 4, 5].map(|i| [0, i + 1, (i + 1) % 6 + 1]);
        let (open, v) = with_more(&points, &roof);
        assert_eq!(collapse(&open, v), Some(v + 1));
        let underside = [[1, 3, 2], [1, 4, 3], [1, 5, 4], [1, 6, 5]];
        let (closed, v) = with_more(&points, &[&roof[..], &underside].concat());
        let to = collapse(&closed, v);
        assert!(to.is_some() && to != Some(v + 1), "{to:?}");
        // Around this one there is no closed ring: two triangles end at the second corner.
        let mut torn = roof;
        torn[5] = [0, 6, 2];
        let (torn, v) = with_more(&points, &torn);
        assert_eq!(collapse(&torn, v), None);
    }

    #[test]
    fn errors_add_up_until_they_are_too_large() {
        // A flat hexagon, whose sides are as long as the ways to its middle.
        let mut points = vec![[0.0; 3]];
        points.extend((0..6).map(|i| {
            let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
            [0.2 * cos, 0.2 * sin, 0.0]
        }));
        let fan = [0, 1, 2, 3, 4, 5].map(|i| [0, i + 1, (i + 1) % 6 + 1]);
        let (mesh, v) = with_more(&points, &fan);
        let error = |before: f32, middle: Option<[f32; 2]>| {
            let mut uvs: Vec<_> = mesh.positions.iter().map(|p| [p[0], p[1]]).collect();
            uvs[v as usize] = middle.unwrap_or_default();
            let surface = Surface {
                positions: &mesh.positions,
                normals: &[],
                uvs: if middle.is_some() { &uvs } else { &[] },
                colors: &[],
                indices: &mesh.indices,
            };
            let mut work = Work::new(&surface).unwrap();
            work.errors.fill(before);
            work.find_edges();
            let found = work.collapse(v, &vec![false; mesh.positions.len()]);
            found.map(|c| c.1 * work.diameter)
        };
        let near = |a: Option<f32>, b: f32| (a.unwrap() - b).abs() < 1e-3 * b;
        // Of all of it: 1.2 by 0.35 by 1.
        let diameter = 1.6;
        // At least a twentieth of the way, on top of what was there before.
        assert!(near(error(0.0, None), 0.01));
        assert!(near(error(0.1, None), 0.1 * diameter + 0.01));
        assert!(error(0.17, None).is_some());
        assert_eq!(error(0.179, None), None);
        // A picture that fits costs nothing more, one that is pulled aside does.
        assert!(near(error(0.0, Some([0.0; 2])), 0.01));
        let pulled = error(0.0, Some([0.05, 0.0])).unwrap();
        assert!((0.03..0.2).contains(&pulled), "{pulled}");
    }

    #[test]
    fn even_a_flat_mesh_stays_whole_nearby() {
        let mut flat = sheet(48);
        for p in &mut flat.positions {
            p[1] = 0.0;
        }
        let levels = flat.levels();
        assert!(!levels.is_empty());
        for (i, level) in levels.iter().enumerate() {
            let least = 2.0f32.sqrt() * (2 << i) as f32 / 768.0;
            assert!(level.error >= 0.999 * least, "{} at {i}", level.error);
        }
        // Many small triangles are off by less than that, so it is what counts for the first.
        let first = 2.0f32.sqrt() * 2.0 / 768.0;
        let mut fine = sheet(200);
        for p in &mut fine.positions {
            p[1] = 0.0;
        }
        let error = fine.levels()[0].error;
        assert!((error - first).abs() < 1e-3 * first, "{error}");
    }

    #[test]
    fn a_thin_plate_is_not_glued_together() {
        // Front and back of a disc share the rim.
        let (rings, segments) = (8u32, 24u32);
        let mut disc = Mesh::default();
        let mut ids: HashMap<(u32, u32, bool), u32> = HashMap::new();
        for back in [false, true] {
            for r in 0..=rings {
                for s in 0..if r == 0 { 1 } else { segments } {
                    if back && r == rings {
                        let front = ids[&(r, s, false)];
                        ids.insert((r, s, back), front);
                        continue;
                    }
                    let (sin, cos) = (s as f32 / segments as f32 * std::f32::consts::TAU).sin_cos();
                    let (radius, z) = (r as f32, if back { -0.05 } else { 0.05 });
                    ids.insert((r, s, back), disc.positions.len() as u32);
                    let z = if r == rings { 0.0 } else { z };
                    disc.positions.push([radius * cos, radius * sin, z]);
                }
            }
            for r in 0..rings {
                for s in 0..segments {
                    let id = |r: u32, s: u32| {
                        let s = if r == 0 { 0 } else { s % segments };
                        ids[&(r, s, back)]
                    };
                    let (a, b, c, d) = (id(r, s), id(r + 1, s), id(r + 1, s + 1), id(r, s + 1));
                    for [p, q, o] in [[a, b, c], [a, c, d]] {
                        if p != o {
                            disc.indices
                                .extend(if back { [p, o, q] } else { [p, q, o] });
                        }
                    }
                }
            }
        }
        assert!(border(&disc.indices).is_empty());
        let levels = disc.levels();
        assert!(!levels.is_empty());
        for level in levels {
            assert!(border(&level.indices).is_empty(), "no longer closed");
        }
    }

    #[test]
    fn lod_selection_table() {
        let errors = [0.0, 0.01, 0.1];
        let table = [
            (10.0, None, 2),
            (20.0, None, 2),
            (20.1, None, 1),
            (200.0, None, 1),
            (201.0, None, 0),
            // From a coarser level it waits for 2.4 pixels, to one for 1.6.
            (24.0, Some(2), 2),
            (24.1, Some(2), 1),
            (16.1, Some(1), 1),
            (16.0, Some(1), 2),
            (239.0, Some(1), 1),
            (241.0, Some(1), 0),
            (161.0, Some(0), 0),
            (159.0, Some(0), 1),
            (0.0, Some(0), 2),
        ];
        for (scale, before, wanted) in table {
            let got = choose(&errors, scale, before, 2.0, 0.2);
            assert_eq!(got, wanted, "{scale} from {before:?}");
        }
        assert_eq!(choose_level(&errors, 100.0, None), 1);
        assert_eq!(choose_level(&errors, 101.0, None), 0);
        assert_eq!(choose_level(&errors, 114.0, Some(1)), 1);
        assert_eq!(choose_level(&errors, 86.0, Some(0)), 0);
    }

    #[test]
    fn pixels_grow_nearer_and_to_the_side() {
        let boxed = |at: Vec3, half: f32| {
            let corner = |i: u32| {
                let side = |bit: u32| if i >> bit & 1 == 0 { -half } else { half };
                at + Vec3::new(side(0), side(1), side(2))
            };
            pixels_per_metre(
                &[0, 1, 2, 3, 4, 5, 6, 7].map(corner),
                Vec3::NEG_Z,
                0.1,
                720.0,
            )
        };
        let near = |a: Option<f32>, b: f32| (a.unwrap() - b).abs() < 1e-3 * b;
        assert!(near(boxed(Vec3::new(0.0, 0.0, -10.0), 0.0), 72.0));
        assert!(near(boxed(Vec3::new(0.0, 0.0, -5.0), 0.0), 144.0));
        let aside = 72.0 * 2.0f32.sqrt();
        assert!(near(boxed(Vec3::new(10.0, 0.0, -10.0), 0.0), aside));
        // The nearest corner counts.
        let wide = 720.0 / 9.0 * (1.0 + 2.0 / 81.0f32).sqrt();
        assert!(near(boxed(Vec3::new(0.0, 0.0, -10.0), 1.0), wide));
        assert_eq!(boxed(Vec3::new(0.0, 0.0, -1.0), 0.95), None);
        assert_eq!(boxed(Vec3::new(0.0, 0.0, 10.0), 1.0), None);
    }
}
