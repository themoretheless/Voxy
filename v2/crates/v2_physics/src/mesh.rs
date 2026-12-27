//! Triangle meshes as immovable ground: a tree that finds the triangles near a shape, and the
//! contacts with them. A contact on an edge or a corner counts only where the surface ends or
//! folds away from the shape, so that nothing trips over the edges inside a flat floor.
use crate::narrow::{AXIS_TOLERANCE, ContactPoint, Manifold, Posed, UNIT};
use crate::narrow::{against, along, clip, line_line, mul, nearest, part, reduce, side};
use crate::shape::Shape;
use v2_math::Vec3;

/// Triangles in one leaf of the tree.
const LEAF: usize = 4;
/// Triangles near a shape that are passed over at once.
const GROUP: usize = 32;
/// Triangles closer together than this are joined.
const JOINT: f32 = 1e-3;
/// Sine of the largest angle at which a normal still counts as perpendicular to a triangle.
const FLAT: f32 = 0.004;
/// A shape that may get further than this in a step also has contacts with what is only ahead.
const FAST: f32 = 0.04;
/// Cosine of the largest angle between normals that act as one.
pub(crate) const SAME: f32 = 0.9995;

/// Geometry of a `MeshCollider`, shared by all objects that use it.
#[derive(Debug, Default)]
pub struct TriMesh {
    /// Middle of the bounds. The points are relative to it.
    pub(crate) center: Vec3,
    pub(crate) half: Vec3,
    points: Vec<Vec3>,
    /// Corners of the triangles in the order of the leaves.
    triangles: Vec<[u32; 3]>,
    nodes: Vec<Node>,
}

/// Every node is followed by the nodes inside it.
#[derive(Clone, Copy, Debug)]
struct Node {
    min: Vec3,
    max: Vec3,
    /// The node to go on with if this one is out of reach.
    next: u32,
    /// Triangles of a leaf.
    first: u32,
    count: u32,
}

impl PartialEq for TriMesh {
    /// Whether it is the same mesh, not one that looks the same.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl TriMesh {
    /// Takes three indices per triangle, counter-clockwise when seen from the front. Triangles
    /// without an area are left out.
    pub fn new(positions: &[[f32; 3]], indices: &[u32]) -> Result<Self, String> {
        let mut points: Vec<_> = positions
            .iter()
            .map(|&[x, y, z]| Vec3::new(x, y, z))
            .collect();
        let mut triangles = Vec::with_capacity(indices.len() / 3);
        for t in indices.chunks(3) {
            let &[a, b, c] = t else {
                return Err("the last triangle of the mesh has no three corners".into());
            };
            let corner = |i: u32| points.get(i as usize).filter(|p| p.is_finite());
            let (Some(&pa), Some(&pb), Some(&pc)) = (corner(a), corner(b), corner(c)) else {
                return Err(format!("mesh triangle {t:?} has no usable corners"));
            };
            let (u, v) = (pb - pa, pc - pa);
            let longest = u.length_sq().max(v.length_sq()).max((v - u).length_sq());
            if u.cross(v).length_sq() > 1e-8 * longest * longest {
                triangles.push([a, b, c]);
            }
        }
        if triangles.is_empty() {
            return Err("mesh has no triangles to collide with".into());
        }
        let (min, max) = bounds(&points, &triangles);
        let center = (min + max) * 0.5;
        for p in &mut points {
            *p -= center;
        }
        let mut mesh = Self {
            center,
            half: (max - min) * 0.5,
            points,
            triangles: Vec::with_capacity(triangles.len()),
            nodes: Vec::new(),
        };
        mesh.grow(&mut triangles);
        Ok(mesh)
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    fn grow(&mut self, triangles: &mut [[u32; 3]]) {
        let (min, max) = bounds(&self.points, triangles);
        let at = self.nodes.len();
        self.nodes.push(Node {
            min,
            max,
            next: 0,
            first: self.triangles.len() as u32,
            count: 0,
        });
        if triangles.len() <= LEAF {
            self.nodes[at].count = triangles.len() as u32;
            self.triangles.extend_from_slice(triangles);
        } else {
            let size = (max - min).to_array();
            let axis = (1..3).fold(0, |b, i| if size[i] > size[b] { i } else { b });
            let points = &self.points;
            let place = |t: &[u32; 3]| -> f32 {
                t.iter().map(|&i| points[i as usize].to_array()[axis]).sum()
            };
            let middle = triangles.len() / 2;
            triangles.select_nth_unstable_by(middle, |a, b| place(a).total_cmp(&place(b)));
            let (low, high) = triangles.split_at_mut(middle);
            self.grow(low);
            self.grow(high);
        }
        self.nodes[at].next = self.nodes.len() as u32;
    }

    /// Calls `f` with the corners of all triangles in the nodes that `wanted` accepts.
    fn visit(&self, mut wanted: impl FnMut(Vec3, Vec3) -> bool, mut f: impl FnMut([Vec3; 3])) {
        let mut i = 0;
        while let Some(node) = self.nodes.get(i) {
            if !wanted(node.min, node.max) {
                i = node.next as usize;
                continue;
            }
            let first = node.first as usize;
            for t in &self.triangles[first..first + node.count as usize] {
                f(t.map(|k| self.points[k as usize]));
            }
            i += 1;
        }
    }

    /// Collects the triangles that meet a box with the axes `view` and the half size `reach`
    /// around `d + shift`. They are given in a frame with the same axes and its origin at `d`,
    /// which starts at the centre of the mesh.
    pub(crate) fn near(
        &self,
        (scale, axes): (Vec3, &[Vec3; 3]),
        view: &[Vec3; 3],
        (d, shift): (Vec3, Vec3),
        reach: Vec3,
        out: &mut Vec<Tri>,
    ) {
        out.clear();
        // The tree does not know about the scale.
        let at = over(along(d + shift, axes), scale);
        let reach = axes.map(|a| along(a, view).abs().dot(reach));
        let reach = over(Vec3::new(reach[0], reach[1], reach[2]), scale.abs());
        let mirrored = scale.x * scale.y * scale.z < 0.0;
        let (low, high) = (at - reach, at + reach);
        let meets = |min: Vec3, max: Vec3| {
            let gap = (min - high).max(low - max);
            gap.x <= 0.0 && gap.y <= 0.0 && gap.z <= 0.0
        };
        let origin = -along(d, view);
        let x = along(axes[0], view) * scale.x;
        let y = along(axes[1], view) * scale.y;
        let z = along(axes[2], view) * scale.z;
        self.visit(meets, |[a, mut b, mut c]| {
            if mirrored {
                (b, c) = (c, b);
            }
            if meets(a.min(b).min(c), a.max(b).max(c)) {
                let p = [a, b, c].map(|p| origin + x * p.x + y * p.y + z * p.z);
                let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                if n != Vec3::ZERO {
                    out.push(Tri { p, n });
                }
            }
        });
    }

    /// Whether a triangle reaches into a box around `d` from the centre of the mesh.
    pub(crate) fn meets(&self, place: (Vec3, &[Vec3; 3]), d: Vec3, half: Vec3) -> bool {
        let mut near = Vec::new();
        self.near(place, &UNIT, (d, Vec3::ZERO), half, &mut near);
        let sides = UNIT.map(|a| [(a, a.dot(half)), (-a, a.dot(half))]);
        let inside = |t: &Tri| clip(t.n, 0.0, sides.as_flattened(), &t.p, 0.0, f32::MAX);
        near.iter().any(|t| inside(t).is_some())
    }

    /// First triangle on the way from `from` along `dir`, both without the scale: how many times
    /// `dir` it is away and its normal, which does not have the length of one.
    pub(crate) fn raycast(
        &self,
        from: Vec3,
        dir: Vec3,
        max: f32,
        two_sided: bool,
    ) -> Option<(f32, Vec3)> {
        let safe = |x: f32| 1.0 / if x.abs() < 1e-20 { 1e-20 } else { x };
        let inv = Vec3::new(safe(dir.x), safe(dir.y), safe(dir.z));
        let limit = std::cell::Cell::new(max);
        let mut hit = None;
        let meets = |min: Vec3, max: Vec3| {
            let (a, b) = ((min - from) * inv, (max - from) * inv);
            let (enter, leave) = (a.min(b), a.max(b));
            let enter = enter.x.max(enter.y).max(enter.z).max(0.0);
            enter <= leave.x.min(leave.y).min(leave.z).min(limit.get())
        };
        self.visit(meets, |[a, b, c]| {
            let (u, v) = (b - a, c - a);
            let n = u.cross(v);
            let facing = -n.dot(dir);
            if facing == 0.0 || (facing < 0.0 && !two_sided) {
                return;
            }
            let t = (from - a).dot(n) / facing;
            // Barycentric coordinates. A ray must not slip through between two triangles.
            let m = (from - a).cross(dir);
            let (s, w) = (v.dot(m) / facing, u.dot(m) / -facing);
            let least = -1e-5;
            if t >= 0.0 && t <= limit.get() && s >= least && w >= least && s + w <= 1.0 - least {
                limit.set(t);
                hit = Some((t, if facing < 0.0 { -n } else { n }));
            }
        });
        hit
    }
}

fn bounds(points: &[Vec3], triangles: &[[u32; 3]]) -> (Vec3, Vec3) {
    let start = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let corners = triangles.iter().flatten().map(|&i| points[i as usize]);
    corners.fold(start, |(min, max), p| (min.min(p), max.max(p)))
}

/// Component by component.
pub(crate) fn over(v: Vec3, by: Vec3) -> Vec3 {
    Vec3::new(v.x / by.x, v.y / by.y, v.z / by.z)
}

/// A triangle in the frame of the shape that may touch it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tri {
    pub p: [Vec3; 3],
    /// Points to the front, from where the corners run counter-clockwise.
    pub n: Vec3,
}

impl Tri {
    /// Planes through the edges that face outwards.
    pub fn sides(&self) -> [(Vec3, f32); 3] {
        [0, 1, 2].map(|i| {
            let out = (self.p[(i + 1) % 3] - self.p[i]).cross(self.n);
            let out = out.normalize_or_zero();
            (out, out.dot(self.p[i]))
        })
    }

    fn height(&self, at: Vec3) -> f32 {
        self.n.dot(at - self.p[0])
    }

    /// Whether `n` leads away from the front. Nothing is ever pushed through to the back.
    fn faces(&self, n: Vec3) -> bool {
        self.n.dot(n) > -FLAT
    }

    fn nearest(&self, at: Vec3) -> Vec3 {
        let mut best = None;
        for i in 0..3 {
            let (start, edge) = (self.p[i], self.p[(i + 1) % 3] - self.p[i]);
            let from = at - start;
            if edge.cross(self.n).dot(from) > 0.0 {
                let t = part(from.dot(edge), edge.length_sq()).clamp(0.0, 1.0);
                let dist = (from - edge * t).length_sq();
                if best.is_none_or(|(least, _)| dist < least) {
                    best = Some((dist, start + edge * t));
                }
            }
        }
        best.map_or(at - self.n * self.height(at), |(_, p)| p)
    }
}

/// Whether `n` is a direction in which the surface can push at the point `at` of an edge or
/// corner of triangle `i`. It is not if another triangle goes on from there to above the plane
/// through `at`.
fn exposed(near: Near, i: usize, at: Vec3, n: Vec3) -> bool {
    let below = |t: &Tri| {
        let low = |p: &Vec3| (*p - at).dot(n) < FLAT * (*p - at).length() + 1e-5;
        t.height(at).abs() > JOINT
            || t.p.iter().all(low)
            || (t.nearest(at) - at).length_sq() > JOINT * JOINT
    };
    // What goes through a triangle far from its edge does not know the one behind the edge.
    let out = at.abs() - near.size;
    if out.x.max(out.y).max(out.z) > 0.0 {
        return (near.around)(at).iter().all(below);
    }
    let away = |(min, max): (Vec3, Vec3)| {
        let gap = (min - at).max(at - max);
        gap.x.max(gap.y).max(gap.z) > JOINT
    };
    let below = |k: usize| {
        near.all
            .chunks(GROUP)
            .nth(k)
            .is_none_or(|part| part.iter().all(below))
    };
    // Neighbours are close to each other in the tree.
    let own = i / GROUP;
    let mut others = near.groups.iter().enumerate().filter(|(k, _)| *k != own);
    below(own) && others.all(|(k, group)| away(*group) || below(k))
}

/// Triangles near a shape, and the bounds of every `GROUP` of them.
#[derive(Clone, Copy)]
struct Near<'a> {
    all: &'a [Tri],
    groups: &'a [(Vec3, Vec3)],
    /// Half size of the box that they were searched in at least.
    size: Vec3,
    /// Finds those at a point outside of it.
    around: &'a dyn Fn(Vec3) -> Vec<Tri>,
}

/// A sphere, capsule or box: everything within `round` of a box of half size `half`, of which a
/// sphere keeps only the centre and a capsule a line along Y.
#[derive(Clone, Copy)]
struct Core {
    half: Vec3,
    round: f32,
    /// Way that the shape goes in this step if nothing stops it.
    motion: Vec3,
    margin: f32,
}

type Patch = Manifold<8>;

const FACE: usize = 0;
const EDGE: usize = 4;

/// Directions from a triangle to a shape that push it out at the front.
struct Ways {
    /// Separation, direction, and which features meet: the triangle and a corner, a side of the
    /// shape from 1 on, or two edges from `EDGE` on.
    axes: [(f32, Vec3, usize); 13],
    count: usize,
    /// The largest separation, also of the ways that lead to the back.
    shortest: f32,
}

/// What a triangle has to say about a shape.
enum Touch {
    /// The shape rests on the triangle.
    Face(Patch),
    /// The shape touches an edge or corner that sticks out, and may be above the triangle.
    Edge(Patch, Option<Patch>),
    /// The shape is above this triangle, but closer to another one.
    Shared(Patch),
}

/// Buffers that are kept between calls.
#[derive(Debug, Default)]
pub(crate) struct Finder {
    near: Vec<Tri>,
    groups: Vec<(Vec3, Vec3)>,
    own: Vec<Patch>,
    edges: Vec<Patch>,
    /// With the number of the triangle in `near`.
    shared: Vec<(usize, Patch)>,
    points: Vec<ContactPoint>,
    found: Vec<Manifold>,
}

impl Finder {
    /// Contacts between a mesh with the given axes and a shape at `d` from its centre that goes
    /// `motion` in this step, give or take `margin`. Points are relative to the centre of the
    /// shape, normals point from the mesh to the shape.
    pub fn touch(
        &mut self,
        ground: Posed,
        shape: Posed,
        d: Vec3,
        motion: Vec3,
        margin: f32,
    ) -> &mut [Manifold] {
        self.found.clear();
        let (half, round) = match *shape.shape {
            Shape::Box(half) => (half, 0.0),
            Shape::Sphere(radius) => (Vec3::ZERO, radius),
            Shape::Capsule { half, radius } => (Vec3::new(0.0, half, 0.0), radius),
            Shape::Mesh { .. } => return &mut [],
        };
        let Shape::Mesh {
            mesh,
            scale,
            two_sided,
        } = ground.shape
        else {
            return &mut [];
        };
        let core = Core {
            half,
            round,
            motion: along(motion, shape.axes),
            margin,
        };
        let reach = half + core.motion.abs() * 0.5 + Vec3::splat(round + margin + JOINT);
        let at = (d, motion * 0.5);
        mesh.near((*scale, ground.axes), shape.axes, at, reach, &mut self.near);
        for t in self.near.iter_mut().filter(|_| *two_sided) {
            if t.height(Vec3::ZERO) < 0.0 {
                t.p.swap(1, 2);
                t.n = -t.n;
            }
        }
        self.groups.clear();
        self.groups.extend(self.near.chunks(GROUP).map(|part| {
            let start = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            let corners = part.iter().flat_map(|t| t.p);
            corners.fold(start, |(min, max), p| (min.min(p), max.max(p)))
        }));
        let near = Near {
            all: &self.near,
            groups: &self.groups,
            size: half + Vec3::splat(round + margin + JOINT),
            around: &|p| {
                let (at, mut found) = ((d, mul(shape.axes, p)), Vec::new());
                let place = (*scale, ground.axes);
                mesh.near(place, shape.axes, at, Vec3::splat(JOINT), &mut found);
                found
            },
        };
        self.own.clear();
        self.shared.clear();
        let way = margin + motion.length();
        let fast = way > FAST && round == 0.0;
        for i in 0..self.near.len() {
            match core.touch(near, i) {
                Some(Touch::Face(m)) => self.own.push(m),
                Some(Touch::Edge(m, above)) => {
                    self.edges.push(m);
                    self.shared.extend(above.filter(|_| fast).map(|m| (i, m)));
                }
                Some(Touch::Shared(m)) => self.shared.push((i, m)),
                None => {}
            }
        }
        // Edges give in to faces with almost the same normal.
        self.own.append(&mut self.edges);
        self.leave_far_sides();
        let count = self.own.len();
        if count == 0 {
            // Of planes that no triangle has for its own only the one that the whole shape is out
            // of first is a way out, and that of a triangle beside the shape is none.
            let meets = |t: &Tri| core.ways(t).is_some_and(|ways| ways.shortest < 0.0);
            self.shared
                .retain(|(i, m)| m.depth() >= 0.0 || round > 0.0 || meets(&self.near[*i]));
            let deep = self.shared.iter().filter(|(_, m)| m.depth() < 0.0);
            let depths = deep.map(|(i, _)| core.lowest(&self.near[*i]));
            let least = depths.fold(f32::MIN, f32::max) - 2.0 * AXIS_TOLERANCE;
            for (i, m) in self.shared.drain(..) {
                if m.depth() >= 0.0 || core.lowest(&self.near[i]) >= least {
                    self.own.push(m);
                }
            }
        }
        // A triangle that none of the others frees the shape from holds it as well.
        for (i, m) in &mut self.shared {
            let t = &self.near[*i];
            let deep = |shift: Vec3| {
                let p = t.p.map(|p| p - shift);
                let ways = core.ways(&Tri { p, n: t.n });
                ways.is_some_and(|ways| ways.shortest < -AXIS_TOLERANCE)
            };
            let frees = |m: &Patch| !deep(m.normal * (JOINT - m.depth()).max(0.0));
            if round == 0.0 && deep(Vec3::ZERO) && !self.own[..count].iter().any(frees) {
                self.own.push(*m);
                m.count = 0;
            }
        }
        for i in 0..self.own.len() {
            if self.own[i].count == 0 {
                continue;
            }
            let n = self.own[i].normal;
            let plane = |m: &Patch| m.points[0].pos.dot(n) - 0.5 * m.points[0].separation;
            let height = plane(&self.own[i]);
            let flush = |m: &&mut Patch| (plane(m) - height).abs() < AXIS_TOLERANCE;
            let shared = self.shared.iter_mut().map(|(_, m)| m).filter(flush);
            self.points.clear();
            for m in self.own[i..].iter_mut().chain(shared) {
                if m.count > 0 && m.normal.dot(n) > SAME {
                    self.points.extend_from_slice(m.found());
                    m.count = 0;
                }
            }
            core.simplify(n, &mut self.points);
            self.found.push(reduce(n, &self.points));
        }
        if fast {
            self.look_ahead(half, way);
        }
        for m in &mut self.found {
            m.normal = mul(shape.axes, m.normal);
            for p in &mut m.points[..m.count] {
                p.pos = mul(shape.axes, p.pos);
            }
        }
        &mut self.found
    }

    /// Of the two sides of something thin only the one that is closer to the middle of the shape
    /// lets it out.
    fn leave_far_sides(&mut self) {
        let behind = |m: &Patch| m.points[0].pos.dot(m.normal) - 0.5 * m.points[0].separation;
        let far = |own: &[Patch], shared: &[(usize, Patch)], m: &Patch| {
            let (n, depth) = (m.normal, behind(m));
            let closer = |m: &Patch| m.normal.dot(n) < -0.7 && behind(m).abs() <= depth;
            depth > 0.0 && (own.iter().any(closer) || shared.iter().any(|(_, m)| closer(m)))
        };
        for i in (0..self.own.len()).rev() {
            if far(&self.own, &self.shared, &self.own[i]) {
                self.own.remove(i);
            }
        }
        for i in (0..self.shared.len()).rev() {
            if far(&self.own, &self.shared, &self.shared[i].1) {
                self.shared.remove(i);
            }
        }
    }

    /// While one corner of a box touches down another one may already be on its way, and thin boxes
    /// would be too deep in the next step. Adds what is ahead of the corners that have no contact.
    fn look_ahead(&mut self, half: Vec3, way: f32) {
        let (held, mut taken) = (self.found.len(), [usize::MAX; 8]);
        for i in 0..8 {
            let side = |bit: usize| (i >> bit & 1) as f32 * 2.0 - 1.0;
            let corner = Vec3::new(half.x * side(0), half.y * side(1), half.z * side(2));
            let mut best = (f32::MAX, usize::MAX);
            for (k, (_, m)) in self.shared.iter().enumerate() {
                for p in m.found().iter().filter(|p| p.separation > 0.0) {
                    let away = (p.pos - corner).length_sq();
                    if away < best.0 {
                        best = (away, k);
                    }
                }
            }
            if best.1 == usize::MAX || taken.contains(&best.1) {
                continue;
            }
            taken[i] = best.1;
            // What is as close to a contact as the box goes in this step can still pass the edge
            // that it is on.
            let mut m = self.shared[best.1].1;
            let known = self.found[..held].iter().flat_map(Manifold::found);
            m.retain(|p| {
                let close = |q: &ContactPoint| (q.pos - p.pos).length_sq() < way * way;
                p.separation > 0.0 && !known.clone().any(close)
            });
            if m.count > 0 {
                self.found.push(reduce(m.normal, m.found()));
            }
        }
    }
}

impl Core {
    /// How far a surface with the normal `n` may be away and still be met in this step.
    fn reach(&self, n: Vec3) -> f32 {
        self.margin + (-n.dot(self.motion)).max(0.0)
    }

    /// Height of the lowest point of the shape over the plane of a triangle.
    fn lowest(&self, t: &Tri) -> f32 {
        t.height(Vec3::ZERO) - t.n.abs().dot(self.half) - self.round
    }

    fn touch(&self, near: Near, i: usize) -> Option<Touch> {
        let t = &near.all[i];
        if self.lowest(t) > self.reach(t.n) {
            return None;
        }
        if self.round == 0.0 {
            return self.overlap(near, i);
        }
        let ends = [t.height(-self.half), t.height(self.half)];
        if ends[0].min(ends[1]) < -0.5 * self.round && ends[0].max(ends[1]) > 0.0 {
            let through = self.half * ((ends[0] + ends[1]) / (ends[0] - ends[1]));
            if (t.nearest(through) - through).length() < JOINT {
                return self.overlap(near, i);
            }
        }
        // A line that passes the plane beside the triangle and goes on behind it is not on it.
        let above = self.above(t).filter(|m| m.depth() > -1.5 * self.round);
        let furthest = self.margin + self.motion.length();
        let mut best: Option<Patch> = None;
        for j in 0..3 {
            let (a, b) = (t.p[j], t.p[(j + 1) % 3]);
            let (middle, edge) = ((a + b) * 0.5, (b - a) * 0.5);
            let found = line_line((edge, 0.0), (self.half, self.round), -middle, furthest);
            if let Some(m) = found
                && t.faces(m.normal)
                && best.is_none_or(|b| m.depth() < b.depth())
            {
                let mut m = Patch::new(m.normal, m.found());
                m.points.iter_mut().for_each(|p| p.pos += middle);
                best = Some(m);
            }
        }
        // Right above the triangle the way to an edge is never the shortest.
        let nearer = |m: &Patch| above.is_none_or(|a| m.depth() < a.depth() - 1e-5);
        match best.filter(nearer) {
            None => above.map(Touch::Face),
            Some(mut m) => {
                self.keep_exposed(&mut m, near, i);
                if m.count > 0 {
                    return Some(Touch::Edge(m, above));
                }
                above.map(Touch::Shared)
            }
        }
    }

    /// Leaves the points at which triangle `i` can push and that are close enough.
    fn keep_exposed(&self, m: &mut Patch, near: Near, i: usize) {
        let (n, reach) = (m.normal, self.reach(m.normal));
        m.retain(|c| {
            let at = c.pos - n * (c.separation * 0.5);
            c.separation <= reach && exposed(near, i, at, n)
        });
    }

    /// Corners of the side that the shape turns to a surface with the normal `n`.
    fn corners(&self, n: Vec3) -> ([Vec3; 4], usize) {
        if self.round > 0.0 {
            let count = if self.half == Vec3::ZERO { 1 } else { 2 };
            return ([-self.half, self.half, Vec3::ZERO, Vec3::ZERO], count);
        }
        (side(self.half.to_array(), &UNIT, Vec3::ZERO, n), 4)
    }

    /// The part of the shape right above a triangle.
    fn above(&self, t: &Tri) -> Option<Patch> {
        self.within(t, &t.sides())
    }

    fn within(&self, t: &Tri, sides: &[(Vec3, f32)]) -> Option<Patch> {
        let (corners, count) = self.corners(t.n);
        let (offset, margin) = (t.n.dot(t.p[0]), self.reach(t.n));
        clip(t.n, offset, sides, &corners[..count], self.round, margin)
    }

    /// Leaves out what triangles that share a plane only have because they are cut apart.
    fn simplify(&self, n: Vec3, points: &mut Vec<ContactPoint>) {
        let offset = points[0].pos.dot(n) - 0.5 * points[0].separation;
        let known = |points: &[ContactPoint], at: Vec3| {
            points
                .iter()
                .any(|p| (p.pos - at).length_sq() < JOINT * JOINT)
        };
        let (corners, count) = self.corners(n);
        let corners = corners.map(|c| {
            let separation = c.dot(n) - offset - self.round;
            let pos = c - n * (self.round + 0.5 * separation);
            ContactPoint { pos, separation }
        });
        let reach = self.reach(n);
        let reached = corners[..count].iter().filter(|c| c.separation <= reach);
        if reached.clone().all(|c| known(points, c.pos)) && reached.clone().next().is_some() {
            points.clear();
            points.extend(reached);
            return;
        }
        // Of points at the same depth the outermost one tells the most about the outline.
        let least = points.iter().fold(f32::MAX, |d, p| d.min(p.separation));
        let outer = |p: &ContactPoint| match p.separation < least + 1e-4 {
            true => p.pos.length_sq(),
            false => 0.0,
        };
        let first = (1..points.len()).fold(0, |b, k| match outer(&points[k]) > outer(&points[b]) {
            true => k,
            false => b,
        });
        points.swap(0, first);
        let mut k = 0;
        while points.len() <= 4 && k < points.len() {
            if known(&points[..k], points[k].pos) {
                points.remove(k);
            } else {
                k += 1;
            }
        }
    }

    /// The ways out of a triangle, or nothing if there is a gap that is wider than the shape goes.
    fn ways(&self, t: &Tri) -> Option<Ways> {
        let apart = |gap: f32, n: Vec3| gap - self.round > self.reach(n);
        let half = self.half.to_array();
        let boxed = self.round == 0.0;
        // Separation, direction from the triangle to the shape, and which features meet.
        let mut axes = [(f32::MIN, Vec3::ZERO, FACE); 13];
        axes[0] = (t.height(Vec3::ZERO) - t.n.abs().dot(self.half), t.n, FACE);
        let mut count = 1;
        let mut shortest = axes[0].0;
        for (k, axis) in UNIT.into_iter().enumerate().filter(|_| boxed) {
            let at = t.p.map(|p| p.dot(axis));
            let below = -half[k] - at[0].max(at[1]).max(at[2]);
            let above = at[0].min(at[1]).min(at[2]) - half[k];
            if apart(below, axis) || apart(above, -axis) {
                return None;
            }
            shortest = shortest.max(below).max(above);
            axes[count] = if t.faces(axis) && (below > above || !t.faces(-axis)) {
                (below, axis, 1 + k)
            } else {
                (above, -axis, 1 + k)
            };
            count += 1;
        }
        for j in 0..3 {
            let (a, opposite) = (t.p[j], t.p[(j + 2) % 3]);
            let edge = t.p[(j + 1) % 3] - a;
            for (k, axis) in UNIT.into_iter().enumerate() {
                let across = axis.cross(edge);
                let length_sq = across.length_sq();
                if (k != 1 && !boxed) || length_sq < 1e-6 * edge.length_sq() {
                    continue;
                }
                let mut n = across / length_sq.sqrt();
                if n.dot(opposite - a) > 0.0 {
                    n = -n;
                }
                let extent = n.abs().dot(self.half);
                let separation = -n.dot(a) - extent;
                if apart(separation, n) || apart(n.dot(opposite) - extent, -n) {
                    return None;
                }
                shortest = shortest.max(separation);
                if t.faces(n) {
                    axes[count] = (separation, n, EDGE + 3 * j + k);
                    count += 1;
                }
            }
        }
        Some(Ways {
            axes,
            count,
            shortest,
        })
    }

    /// Contact along the axis on which the shapes overlap the least and which the surface around
    /// the triangle allows.
    fn overlap(&self, near: Near, i: usize) -> Option<Touch> {
        let t = &near.all[i];
        let Ways {
            mut axes,
            count,
            shortest,
        } = self.ways(t)?;
        // What hardly overlaps on one axis is not deep in the triangle on another one.
        let least = match shortest > 0.0 {
            true => (shortest - AXIS_TOLERANCE).max(-JOINT),
            false => 2.0 * shortest - JOINT,
        };
        // The surface itself goes before a side of the shape that lies almost flat on it.
        let bonus = |n: Vec3, kind: usize| match kind {
            FACE => AXIS_TOLERANCE,
            EDGE.. => 0.0,
            _ => AXIS_TOLERANCE * (1.0 - n.dot(t.n).abs()),
        };
        let above = self.above(t);
        let rank = |a: &(f32, Vec3, usize)| a.0 + bonus(a.1, a.2);
        axes[..count].sort_by(|a, b| rank(a).total_cmp(&rank(b)));
        let axes = axes[..count].iter().rev().filter(|a| a.0 >= least);
        for &(separation, n, kind) in axes {
            let found = match kind {
                // Only the deepest corner of the shape has its contact with a face.
                FACE => above.filter(|m| m.depth() < separation - self.round + AXIS_TOLERANCE),
                EDGE.. => self.cross(t, (kind - EDGE) / 3, (kind - EDGE) % 3, n),
                _ => self.against(&t.p, n),
            };
            if let Some(mut m) = found {
                if kind == FACE {
                    return Some(Touch::Face(m));
                }
                self.keep_exposed(&mut m, near, i);
                if m.count > 0 {
                    return Some(Touch::Edge(m, above));
                }
            }
        }
        // What goes through a small triangle may have its end over another one.
        let through = || self.within(t, &[]).filter(|_| shortest < -AXIS_TOLERANCE);
        above.or_else(through).map(Touch::Shared)
    }

    /// Where edge `j` of the triangle crosses an edge of the shape that runs along axis `i`.
    fn cross(&self, t: &Tri, j: usize, i: usize, n: Vec3) -> Option<Patch> {
        let (half, side) = (self.half.to_array(), n.to_array());
        let mut corner = Vec3::ZERO;
        for k in (0..3).filter(|&k| k != i) {
            corner -= UNIT[k] * (half[k] * side[k].signum());
        }
        let (a, b) = (t.p[j], t.p[(j + 1) % 3]);
        let (middle, edge) = ((a + b) * 0.5, (b - a) * 0.5);
        let own = UNIT[i] * half[i];
        let (s, r) = nearest(own, edge, middle - corner);
        let at = middle + edge * r;
        let gap = corner + own * s - at;
        let separation = gap.dot(n);
        let aside = gap - n * separation;
        let separation = separation - self.round;
        // Edges that pass each other do not touch.
        if aside.length_sq() >= AXIS_TOLERANCE * AXIS_TOLERANCE {
            return None;
        }
        let along = self.against(&[a, b], n);
        let along = along.filter(|m| m.depth() < separation + AXIS_TOLERANCE);
        Some(along.unwrap_or(Patch::single(n, at + n * (separation * 0.5), separation)))
    }

    /// Where a part of the mesh lies against the side of the shape that `n` comes to.
    fn against(&self, part: &[Vec3], n: Vec3) -> Option<Patch> {
        let m = against(self.half.to_array(), &UNIT, -n, part, self.reach(n))?;
        Some(m.flipped(Vec3::ZERO))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::narrow::collide;
    use crate::narrow::tests::random;
    use crate::shape::axes_of;
    use std::sync::Arc;
    use v2_math::Quat;

    /// Flat square of `2 * n` by `2 * n` uneven cells of about `size`, facing up.
    fn floor(n: i32, size: f32, rnd: &mut impl FnMut() -> f32) -> TriMesh {
        let row = 2 * n + 1;
        let mut points = Vec::new();
        for i in 0..row * row {
            let (x, z) = (i % row - n, i / row - n);
            // The border stays straight.
            let mut off = |c: i32| if c.abs() == n { 0.0 } else { rnd() * 0.3 };
            points.push([(x as f32 + off(x)) * size, 0.0, (z as f32 + off(z)) * size]);
        }
        let mut indices = Vec::new();
        for i in (0..row * (row - 1)).filter(|i| (i + 1) % row != 0) {
            let [a, b, c, d] = [i, i + row, i + row + 1, i + 1].map(|k| k as u32);
            indices.extend(if rnd() > 0.0 {
                [a, b, c, a, c, d]
            } else {
                [a, b, d, b, c, d]
            });
        }
        TriMesh::new(&points, &indices).unwrap()
    }

    fn posed<'a>(shape: &'a Shape, axes: &'a [Vec3; 3]) -> Posed<'a> {
        Posed { shape, axes }
    }

    fn any_shape(kind: usize, h: Vec3) -> Shape {
        match kind {
            0 => Shape::Box(h),
            1 => Shape::Sphere(h.x),
            _ => Shape::Capsule {
                half: h.y,
                radius: h.x * 0.5,
            },
        }
    }

    /// How far the points of a contact reach to 16 sides.
    fn outline(m: &Manifold, shift: Vec3) -> [f32; 16] {
        std::array::from_fn(|i| {
            let (z, x) = (i as f32 * std::f32::consts::PI / 8.0).sin_cos();
            let points = m.points[..m.count].iter();
            let along = points.map(|p| (p.pos + shift).dot(Vec3::new(x, 0.0, z)));
            along.fold(f32::MIN, f32::max)
        })
    }

    #[test]
    fn tree_finds_what_a_full_search_finds() {
        let mut rnd = random();
        let mut vec = |size: f32| Vec3::new(rnd(), rnd(), rnd()) * size;
        let mut points = Vec::new();
        for _ in 0..700 {
            let at = vec(6.0);
            points.extend([0; 3].map(|_| (at + vec(0.7)).to_array()));
        }
        let mut indices: Vec<u32> = (0..2100).collect();
        // Without an area, so they are not even counted.
        indices.extend([5, 5, 9, 7, 7, 7]);
        let mesh = TriMesh::new(&points, &indices).unwrap();
        assert_eq!(mesh.triangle_count(), 700);
        let all: Vec<[Vec3; 3]> = mesh
            .triangles
            .iter()
            .map(|t| t.map(|i| mesh.points[i as usize]))
            .collect();
        let (mut hits, mut seen) = (0, 0);
        let mut near = Vec::new();
        for i in 0..2000 {
            let (from, dir) = (vec(9.0), vec(1.0));
            let two_sided = i % 2 == 0;
            let got = mesh.raycast(from, dir, 8.0, two_sided).map(|h| h.0);
            let one = |[a, b, c]: [Vec3; 3]| {
                let n = (b - a).cross(c - a);
                let t = (a - from).dot(n) / dir.dot(n);
                let p = from + dir * t;
                let inside = [(a, b), (b, c), (c, a)].map(|(a, b)| (b - a).cross(p - a).dot(n));
                let faces = two_sided || dir.dot(n) < 0.0;
                (faces && (0.0..=8.0).contains(&t) && inside.iter().all(|&x| x >= 0.0)).then_some(t)
            };
            let wanted = all.iter().filter_map(|&t| one(t)).min_by(f32::total_cmp);
            hits += wanted.is_some() as i32;
            assert_eq!(got.is_some(), wanted.is_some(), "{i}");
            assert!(
                (got.unwrap_or(0.0) - wanted.unwrap_or(0.0)).abs() < 1e-3,
                "{i}"
            );

            let scale = vec(1.0).abs() + Vec3::splat(0.3);
            let turn = |v: Vec3| axes_of(Quat::from_axis_angle(v, v.x * 3.0));
            let (axes, view) = (turn(vec(1.0)), turn(vec(1.0)));
            let (d, reach) = (vec(5.0), vec(1.0).abs());
            mesh.near((scale, &axes), &view, (d, Vec3::ZERO), reach, &mut near);
            let world = |p: Vec3| {
                axes[0] * (p.x * scale.x) + axes[1] * (p.y * scale.y) + axes[2] * (p.z * scale.z)
            };
            // A triangle with a point in the box must be there, seen from the box.
            for t in &all {
                let p = t.map(|p| along(world(p) - d, &view));
                let weights = [
                    (1.0, 0.0),
                    (0.0, 1.0),
                    (0.0, 0.0),
                    (0.3, 0.3),
                    (0.5, 0.5),
                    (0.5, 0.0),
                    (0.0, 0.5),
                ];
                let within = weights.iter().any(|&(u, v)| {
                    let q = p[0] * u + p[1] * v + p[2] * (1.0 - u - v);
                    let gap = q.abs() - reach;
                    gap.x < 0.0 && gap.y < 0.0 && gap.z < 0.0
                });
                if within {
                    seen += 1;
                    let same = |t: &Tri| t.p.iter().zip(p).all(|(a, b)| (*a - b).length() < 1e-4);
                    let found = near.iter().find(|t| same(t)).expect("triangle is missing");
                    let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
                    assert!((found.n - n).length() < 1e-3);
                }
            }
        }
        assert!(hits > 100 && seen > 2000, "{hits} {seen}");
        for (points, indices) in [
            (vec![[0.0; 3]; 3], vec![0, 1, 2]),
            (vec![[f32::NAN; 3]; 3], vec![0, 1, 2]),
            (vec![[0.0, 1.0, 0.0]; 3], vec![0, 1, 3]),
            (vec![[0.0, 1.0, 0.0]; 3], vec![0, 1]),
            (vec![], vec![]),
        ] {
            assert!(TriMesh::new(&points, &indices).is_err());
        }
    }

    #[test]
    fn flat_mesh_acts_like_the_top_of_a_box() {
        let mut rnd = random();
        let mut finder = Finder::default();
        for i in 0..20 {
            let size = 0.1 + 0.03 * i as f32;
            let mesh = Arc::new(floor(((3.0 / size) as i32).min(12), size, &mut rnd));
            let wide = mesh.half.x;
            for k in 0..300 {
                let mut vec = || Vec3::new(rnd(), rnd(), rnd());
                let shape = any_shape(k % 3, vec().abs() * 0.4 + Vec3::splat(0.1));
                let axes = axes_of(match k % 2 {
                    0 => Quat::from_rotation_y(vec().x),
                    _ => Quat::from_axis_angle(vec(), vec().x * 3.0),
                });
                let height = shape.extents(&axes).y + 0.01;
                let height = height - 0.3 * shape.inner_radius() * vec().y.abs();
                let d = vec() * (0.4 * wide);
                let d = Vec3::new(d.x, height, d.z);
                let body = posed(&shape, &axes);
                let slab = Shape::Box(Vec3::new(wide, 50.0, wide));
                let below = Vec3::Y * 50.0;
                let solid = collide(posed(&slab, &UNIT), body, d + below, 0.02).unwrap();
                let ground = Shape::Mesh {
                    mesh: mesh.clone(),
                    scale: Vec3::ONE,
                    two_sided: k % 4 < 2,
                };
                let got = finder.touch(posed(&ground, &UNIT), body, d, Vec3::ZERO, 0.02);
                let [got] = got else {
                    panic!("{i} {k}: {got:?} {solid:?}");
                };
                let same = got.count == solid.count
                    && (got.normal - Vec3::Y).length() < 0.01
                    && (got.depth() - solid.depth()).abs() < 1e-3;
                assert!(same, "{i} {k}: {got:?} {solid:?}");
                for p in &got.points[..got.count] {
                    // Halfway between the ground and the shape.
                    let height = (p.pos + d).y - 0.5 * p.separation;
                    assert!(height.abs() < 1e-3, "{i} {k}: {got:?}");
                }
                let (mine, wanted) = (outline(got, d), outline(&solid, below));
                let wide = mine.iter().zip(wanted).all(|(a, b)| *a > b - 0.01);
                assert!(wide, "{i} {k}: {got:?} {solid:?}");
            }
        }
    }

    /// Cube from -1 to 1 with `n` by `n` uneven cells on every side.
    fn cube(n: i32, rnd: &mut impl FnMut() -> f32) -> TriMesh {
        let (mut points, mut indices) = (Vec::new(), Vec::new());
        for side in 0..6 {
            let (k, sign) = (side % 3, if side < 3 { 1.0 } else { -1.0 });
            let mut cuts = [0, 1].map(|_| {
                let cut = |i: i32, r: f32| {
                    let r = if i == 0 || i == n { 0.0 } else { r * 0.3 };
                    (i as f32 + r) * 2.0 / n as f32 - 1.0
                };
                (0..=n).map(|i| cut(i, rnd())).collect::<Vec<_>>()
            });
            if sign < 0.0 {
                cuts[0].reverse();
            }
            let start = points.len() as i32;
            for i in 0..(n + 1) * (n + 1) {
                let (u, v) = (
                    cuts[0][(i % (n + 1)) as usize],
                    cuts[1][(i / (n + 1)) as usize],
                );
                let p = UNIT[k] * sign + UNIT[(k + 1) % 3] * u + UNIT[(k + 2) % 3] * v;
                points.push(p.to_array());
            }
            for i in (0..(n + 1) * n).filter(|i| (i + 1) % (n + 1) != 0) {
                let [a, b, c, d] = [i, i + 1, i + n + 2, i + n + 1].map(|k| (start + k) as u32);
                indices.extend(if rnd() > 0.0 {
                    [a, b, c, a, c, d]
                } else {
                    [a, b, d, b, c, d]
                });
            }
        }
        TriMesh::new(&points, &indices).unwrap()
    }

    #[test]
    fn closed_mesh_acts_like_the_solid() {
        let mut rnd = random();
        let mut finder = Finder::default();
        let meshes: Vec<_> = (1..=6).map(|n| Arc::new(cube(n, &mut rnd))).collect();
        let mut hits = 0;
        for i in 0..30000 {
            let mut vec = || Vec3::new(rnd(), rnd(), rnd());
            let half = vec().abs() * 0.8 + Vec3::splat(0.3);
            let shape = any_shape(i % 3, vec().abs() * 0.4 + Vec3::splat(0.1));
            let mut turn = || axes_of(Quat::from_axis_angle(vec(), vec().x * 3.0));
            let (xa, xb) = (turn(), turn());
            let solid = Shape::Box(half);
            let (solid, body) = (posed(&solid, &xa), posed(&shape, &xb));
            // Brings the body to where it just touches or sinks in.
            let d = vec() * 2.0;
            let Some(away) = collide(solid, body, d, 10.0) else {
                continue;
            };
            let sunk = 0.9 * vec().x.abs();
            let sink = 0.02 - sunk * shape.inner_radius();
            let d = d + away.normal * (sink - away.depth());
            let depth = collide(solid, body, d, 0.02).map_or(0.02, |m| m.depth());
            let ground = Shape::Mesh {
                mesh: meshes[i % 6].clone(),
                scale: half,
                two_sided: false,
            };
            let got = finder.touch(posed(&ground, &xa), body, d, Vec3::ZERO, 0.02);
            if depth < 0.0 {
                hits += 1;
                // Which way is the shortest from deep inside only the whole solid can tell.
                let same = |m: &Manifold| (m.depth() - depth).abs() < 0.012;
                assert!(sunk > 0.4 || got.iter().any(same), "{i}: {depth} {got:?}");
            } else {
                let apart = |m: &Manifold| m.depth() > -AXIS_TOLERANCE;
                assert!(got.iter().all(apart), "{i}: {depth} {got:?}");
            }
            // Each contact alone must be a way out.
            for m in got {
                let out = d + m.normal * (0.001 - m.depth());
                let left = collide(solid, body, out, 0.0);
                assert!(left.is_none_or(|m| m.depth() > -0.012), "{i}: {m:?}");
            }
        }
        assert!(hits > 10000, "{hits}");
    }

    #[test]
    fn a_rod_through_a_thin_plate_leaves_on_the_side_of_its_middle() {
        let mut rnd = random();
        let mut finder = Finder::default();
        // With large triangles and with some that are much smaller than the rods.
        let meshes = [1, 48].map(|n| Arc::new(cube(n, &mut rnd)));
        let scale = Vec3::new(0.05, 9.0, 9.0);
        let mut hits = 0;
        for i in 0..16000 {
            let mut vec = || Vec3::new(rnd(), rnd(), rnd());
            let half = Vec3::new(0.03, 0.6, 0.03) * (1.0 + 0.5 * vec().x);
            let shape = any_shape(i % 2 * 2, half);
            let axes = axes_of(Quat::from_axis_angle(vec(), vec().x * 3.0));
            // Close to where the large triangles of a side meet, each of which is under one end.
            let (from, side) = (vec() * 0.4, if i % 4 < 2 { 6.0 } else { -6.0 });
            let d = from + Vec3::new(0.0, side, 6.0) * vec().x;
            let ground = Shape::Mesh {
                mesh: meshes[i / 4 % 2].clone(),
                scale,
                two_sided: false,
            };
            let body = posed(&shape, &axes);
            let wanted = collide(posed(&Shape::Box(scale), &UNIT), body, d, 0.0);
            let got = finder.touch(posed(&ground, &UNIT), body, d, Vec3::ZERO, 0.02);
            let back = |m: &Manifold| m.depth() < 0.0 && m.normal.x * d.x < 0.0;
            assert!(d.x.abs() < 0.01 || !got.iter().any(back), "{i}: {got:?}");
            if let Some(wanted) = wanted.filter(|m| m.depth() < -0.02 && d.x.abs() > 0.05) {
                hits += 1;
                // Over small triangles it goes a part of the way at a time.
                assert!(got.iter().any(|m| m.depth() < -0.005), "{i}: {wanted:?}");
            }
        }
        assert!(hits > 5000, "{hits}");
    }

    #[test]
    fn a_capsule_stuck_in_a_solid_takes_the_shortest_way_out() {
        let mut finder = Finder::default();
        let mesh = Arc::new(cube(1, &mut random()));
        let ground = Shape::Mesh {
            mesh,
            scale: Vec3::ONE,
            two_sided: false,
        };
        let (solid, shape) = (
            Shape::Box(Vec3::ONE),
            Shape::Capsule {
                half: 0.8,
                radius: 0.2,
            },
        );
        // It lies with one end in the right side of the cube, up to 0.5 below the top.
        let axes = axes_of(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
        let body = posed(&shape, &axes);
        for i in 0..8 * 6 * 5 {
            let [x, y, z] = [i % 8, i / 8 % 6, i / 48].map(|k| k as f32 * 0.1);
            let d = Vec3::new(0.95 + x, 1.0 - y, z);
            let wanted = collide(posed(&solid, &UNIT), body, d, 0.0).unwrap();
            let got = finder.touch(posed(&ground, &UNIT), body, d, Vec3::ZERO, 0.02);
            let same = |m: &Manifold| {
                m.normal.dot(wanted.normal) > 0.999 && (m.depth() - wanted.depth()).abs() < 1e-3
            };
            assert!(got.iter().any(same), "{d:?}: {wanted:?} {got:?}");
        }
    }

    #[test]
    fn what_only_just_touches_rough_ground_is_not_deep_in_it() {
        let mut rnd = random();
        let mut finder = Finder::default();
        for i in 0..3800 {
            let mut vec = || Vec3::new(rnd(), rnd(), rnd());
            let shape = any_shape(i % 3, vec().abs() * 0.3 + Vec3::splat(0.15));
            let axes = axes_of(Quat::from_axis_angle(vec(), vec().x * 3.0));
            let points: Vec<_> = (0..25)
                .map(|k| {
                    [
                        (k % 5 - 2) as f32 * 0.4,
                        vec().y * 0.4,
                        (k / 5 - 2) as f32 * 0.4,
                    ]
                })
                .collect();
            let cells = (0..20).filter(|k| k % 5 != 4);
            let indices: Vec<u32> = cells
                .flat_map(|k| [k, k + 5, k + 6, k, k + 6, k + 1])
                .collect();
            let ground = Shape::Mesh {
                mesh: Arc::new(TriMesh::new(&points, &indices).unwrap()),
                scale: Vec3::ONE,
                two_sided: false,
            };
            // It comes down until it touches, in small steps at the end.
            let at = vec() * 0.4;
            let mut from = 1.4;
            for step in [0.05, 0.002] {
                let below = |k: i32| from - k as f32 * step - ground.center().y;
                let mut touch = |k: i32| {
                    let d = Vec3::new(at.x, below(k), at.z);
                    let body = posed(&shape, &axes);
                    let got = finder.touch(posed(&ground, &UNIT), body, d, Vec3::ZERO, 0.02);
                    let depths = got.iter().map(Manifold::depth);
                    depths.fold(0.0, f32::min)
                };
                let k = (1..).find(|&k| touch(k) < -0.001).unwrap();
                let deepest = touch(k);
                assert!(step > 0.01 || deepest > -0.02, "{i}: {shape:?} {deepest}");
                from -= (k - 1) as f32 * step;
            }
        }
    }

    #[test]
    fn nothing_over_a_mesh_is_missed() {
        let mut rnd = random();
        let mut finder = Finder::default();
        let mesh = Arc::new(floor(2, 0.5, &mut rnd));
        let sheet = Shape::Box(mesh.half + Vec3::Y * 1e-4);
        let ground = Shape::Mesh {
            mesh,
            scale: Vec3::ONE,
            two_sided: false,
        };
        let mut seen = [0; 2];
        for i in 0..30000 {
            let mut vec = || Vec3::new(rnd(), rnd(), rnd());
            let shape = any_shape(i % 3, vec().abs() * 0.4 + Vec3::splat(0.1));
            let axes = axes_of(Quat::from_axis_angle(vec(), vec().x * 3.0));
            let body = posed(&shape, &axes);
            // Some are beyond the border of the mesh.
            let d = vec() * Vec3::new(1.4, 0.5, 1.4);
            let motion = vec() * 0.3;
            let touches = collide(posed(&sheet, &UNIT), body, d, 0.0).is_some();
            let is_above = d.y > 0.0 && d.x.abs().max(d.z.abs()) < 1.0;
            let got = finder.touch(posed(&ground, &UNIT), body, d, motion, 0.02);
            if touches && is_above {
                seen[0] += 1;
                assert!(!got.is_empty(), "{i}: {shape:?} {d:?}");
            }
            for m in got {
                seen[1] += 1;
                // Only what can be reached in this step.
                let reach = 0.02 + (-m.normal.dot(motion)).max(0.0);
                let near = m.found().iter().all(|p| p.separation < reach + 1e-4);
                assert!(near, "{i}: {reach} {m:?}");
            }
        }
        assert!(seen[0] > 5000 && seen[1] > 5000, "{seen:?}");
    }
}
