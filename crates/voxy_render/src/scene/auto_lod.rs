//! Bounded, deterministic simplification for opaque static models. All
//! levels address the original vertex streams. This is a visual approximation,
//! separate from verified .vmodel certificates and never used for collisions.
mod chart;
use super::SceneMesh;
use crate::{LodLevel, SceneBounds};
use glam::{DVec3, Vec3};

const MIN_FACES: usize = 256;
const MAX_FACES: usize = 196_608;
const MAX_VERTICES: usize = 131_072;
const MAX_RING: usize = 12;
const MAX_LEVELS: usize = 5;
const MAX_PASSES: usize = 16;

#[derive(Debug)]
pub(super) struct Generated {
    pub(super) metadata: Vec<LodLevel>,
    pub(super) indices: Vec<Vec<u32>>,
}

// Triangle (centre, a, b), with the maximum accumulated displacement
// estimate of the patch represented by this triangle.
#[derive(Clone, Copy, Default)]
struct Corner {
    a: u32,
    b: u32,
    face: u32,
}

#[derive(Clone, Copy)]
struct Triangle {
    vertices: [u32; 3],
    error: f64,
}

// Reuse one compact corner array for every pass. The reverse scatter
// retains original triangle order within a ring, without allocating or
// growing one list per vertex on the scene-loading thread.
struct Adjacency {
    offsets: Vec<u32>,
    links: Vec<Corner>,
}

impl Adjacency {
    fn new(vertices: usize, faces: usize) -> Self {
        Self {
            offsets: vec![0; vertices + 1],
            links: vec![Corner::default(); faces * 3],
        }
    }
    fn rebuild(&mut self, triangles: &[Triangle]) {
        self.offsets.fill(0);
        for face in triangles {
            for vertex in face.vertices {
                self.offsets[vertex as usize] += 1;
            }
        }
        let mut end = 0;
        for offset in &mut self.offsets {
            end += *offset;
            *offset = end;
        }
        for (i, t) in triangles.iter().enumerate().rev() {
            let [a, b, c] = t.vertices;
            for (v, a, b) in [(a, b, c), (b, c, a), (c, a, b)] {
                let offset = &mut self.offsets[v as usize];
                *offset -= 1;
                self.links[*offset as usize] = Corner {
                    a,
                    b,
                    face: i as u32,
                };
            }
        }
    }
}

impl std::ops::Index<usize> for Adjacency {
    type Output = [Corner];
    #[inline]
    fn index(&self, i: usize) -> &Self::Output {
        &self.links[self.offsets[i] as usize..self.offsets[i + 1] as usize]
    }
}

struct Reduction<'a> {
    source: &'a SceneMesh,
    positions: Vec<DVec3>,
    faces: Vec<Triangle>,
    adjacency: Adjacency,
    order: Vec<usize>,
    // One round removes independent centres. Targets are never themselves
    // removed in that round, so each triangle has at most one edited corner.
    target: Vec<u32>,
    touched: Vec<bool>,
    diameter: f64,
}

impl<'a> Reduction<'a> {
    fn new(source: &'a SceneMesh) -> Option<Self> {
        let count = source.indices().len() / 3;
        let n = source.vertices().len();
        if !(MIN_FACES..=MAX_FACES).contains(&count)
            || n > MAX_VERTICES
            || n > 2 * count
            || source.vertices().iter().any(|v| v.color[3] < 1.)
        {
            return None;
        }
        let bounds = SceneBounds::from_mesh(source);
        let diameter = (bounds.max.as_dvec3() - bounds.min.as_dvec3()).length();
        if !(diameter.is_finite() && diameter > 0.) {
            return None;
        }
        let positions = source
            .vertices()
            .iter()
            .map(|v| Vec3::from(v.position).as_dvec3())
            .collect();
        let faces = source
            .indices()
            .chunks_exact(3)
            .map(|t| Triangle {
                vertices: [t[0], t[1], t[2]],
                error: 0.,
            })
            .collect();
        // Avoid long rows of diagonals on regularly indexed grids.
        let mut order: Vec<_> = (0..n).collect();
        order.sort_unstable_by_key(|&v| (v as u32).wrapping_mul(0x9e37_79b9));
        Some(Self {
            source,
            positions,
            faces,
            order,
            diameter,
            adjacency: Adjacency::new(n, count),
            target: (0..n as u32).collect(),
            touched: vec![false; n],
        })
    }

    fn topology(&mut self) {
        self.adjacency.rebuild(&self.faces);
        self.touched.fill(false);
        for (i, target) in self.target.iter_mut().enumerate() {
            *target = i as u32;
        }
    }

    // A single oriented, closed one-ring. Boundary vertices, non-manifold
    // fans and split attribute seams cannot pass this check.
    fn ring(&self, centre: usize, storage: &mut [u32; MAX_RING]) -> bool {
        let links = &self.adjacency[centre];
        let mut current = links[0].a;
        let color = self.source.vertices()[centre].color;
        for i in 0..links.len() {
            if current as usize == centre
                || storage[..i].contains(&current)
                || self.source.vertices()[current as usize].color != color
            {
                return false;
            }
            storage[i] = current;
            let Some(edge) = links.iter().find(|edge| edge.a == current) else {
                return false;
            };
            current = edge.b;
        }
        current == storage[0]
    }

    fn fan(&self, vertex: usize, ring: &[u32]) -> Option<Fan> {
        let mut fan = Fan::default();
        let p = self.positions[vertex];
        let mut axis = DVec3::ZERO;
        let mut normals = [DVec3::ZERO; MAX_RING];
        for (i, &v) in ring.iter().enumerate() {
            let a = self.positions[v as usize] - p;
            let b = self.positions[ring[(i + 1) % ring.len()] as usize] - p;
            fan.points[i] = a;
            let n = a.cross(b);
            axis += n;
            normals[i] = n.try_normalize()?;
        }
        fan.axis = axis.try_normalize()?;
        let (mut low, mut high) = (0_f64, 0_f64);
        for (i, &v) in ring.iter().enumerate() {
            // A symmetric crease can be almost parallel to the average on
            // each side while its two incident faces are far apart.
            if normals[i].dot(fan.axis) < 0.93
                || normals[i].dot(normals[(i + 1) % ring.len()]) < 0.90
            {
                return None;
            }
            if let Some(stream) = self.source.authored_normals() {
                let a = Vec3::from(stream[vertex]).try_normalize();
                let b = Vec3::from(stream[v as usize]).try_normalize();
                match (a, b) {
                    (Some(a), Some(b)) if a.dot(b) >= 0.90 => {}
                    (None, None) => {}
                    _ => return None,
                }
            }
            let h = fan.axis.dot(fan.points[i]);
            low = low.min(h);
            high = high.max(h);
        }
        // Both fans cover the same projected boundary. Use the thickness
        // along the average normal, with a floor to retain fine shading
        // structure in flat patches. This is not a certified error.
        fan.thickness = high - low;
        Some(fan)
    }

    fn collapse(&self, vertex: usize) -> Option<(u32, f64)> {
        let links = &self.adjacency[vertex];
        if self.touched[vertex] || !(4..=MAX_RING).contains(&links.len()) {
            return None;
        }
        let mut ids = [0; MAX_RING];
        if !self.ring(vertex, &mut ids) {
            return None;
        }
        let ring = &ids[..links.len()];
        let fan = self.fan(vertex, ring)?;
        let chart = chart::Chart::new(self.source, vertex, ring, &fan)?;
        let displacement = fan.thickness.max(chart.deviation);
        let mut best = 0_f64;
        let mut destination = None;
        let previous = links
            .iter()
            .map(|c| self.faces[c.face as usize].error)
            .fold(0., f64::max);
        for (i, &id) in ring.iter().enumerate() {
            let to = id as usize;
            if self.touched[to] || self.adjacency[to].len() > 2 * MAX_RING {
                continue;
            }
            let length = fan.points[i].length();
            let Some(quality) = fan.quality(i, ring.len()) else {
                continue;
            };
            let score = quality / length;
            if score <= best || !chart.preserves(i, ring.len()) {
                continue;
            }
            // Link condition. A chord already in another face could glue
            // opposite sides of a thin feature or create a duplicate face.
            if (2..ring.len() - 1).any(|j| {
                let other = ring[(i + j) % ring.len()];
                self.adjacency[to]
                    .iter()
                    .any(|edge| edge.a == other || edge.b == other)
            }) {
                continue;
            }
            let error = previous + displacement.max(length * 0.05);
            if error <= self.diameter * 0.18 {
                best = score;
                destination = Some((id, error));
            }
        }
        destination
    }

    fn pass(&mut self) -> usize {
        self.topology();
        let mut removed = 0;
        for step in 0..self.order.len() {
            let v = self.order[step];
            if let Some((destination, error)) = self.collapse(v) {
                self.target[v] = destination;
                for link in &self.adjacency[v] {
                    self.touched[link.a as usize] = true;
                    self.faces[link.face as usize].error = error;
                }
                removed += 1;
            }
        }
        if removed > 0 {
            self.order.retain(|&v| self.target[v] == v as u32);
            self.faces.retain_mut(|face| {
                let [a, b, c] = face.vertices.map(|i| self.target[i as usize]);
                if face.vertices == [a, b, c] {
                    return true;
                }
                face.vertices = [a, b, c];
                a != b && b != c && c != a
            });
        }
        removed
    }
}

#[derive(Default)]
struct Fan {
    points: [DVec3; MAX_RING],
    axis: DVec3,
    thickness: f64,
}

impl Fan {
    fn quality(&self, destination: usize, count: usize) -> Option<f64> {
        let p = self.points[destination];
        let mut min = 1_f64;
        for i in 1..count - 1 {
            let a = self.points[(destination + i) % count] - p;
            let b = self.points[(destination + i + 1) % count] - p;
            let n = a.cross(b);
            let area = n.dot(self.axis);
            let sum = a.length_squared() + b.length_squared() + (a - b).length_squared();
            // Strict positive orientation, bounded aspect and normal change.
            if area <= 0.07 * sum || area < 0.9 * n.length() {
                return None;
            }
            min = min.min(area / sum);
        }
        Some(min)
    }
}

pub(super) fn generate(mesh: &SceneMesh) -> Option<Generated> {
    let mut r = Reduction::new(mesh)?;
    let mut indices = Vec::new();
    let mut metadata = vec![LodLevel {
        object_error: 0.,
        index_count: mesh.indices().len() as u32,
    }];
    let mut last = r.faces.len();
    for _ in 0..MAX_PASSES {
        let removed = r.pass();
        if removed == 0 || r.faces.len() < 16 {
            break;
        }
        if r.faces.len() * 4 <= last * 3 {
            let peak = r.faces.iter().map(|face| face.error).fold(0., f64::max);
            // Suppress near-camera changes even on mathematically flat meshes.
            let level = indices.len() + 1;
            let floor = r.diameter * (1 << level) as f64 / 768.;
            let error = peak.max(floor).max(metadata.last()?.object_error);
            metadata.push(LodLevel {
                object_error: error,
                index_count: r.faces.len() as u32 * 3,
            });
            indices.push(r.faces.iter().flat_map(|face| face.vertices).collect());
            last = r.faces.len();
        }
        if indices.len() == MAX_LEVELS || removed * 200 < r.faces.len() {
            break;
        }
    }
    (!indices.is_empty()).then_some(Generated { metadata, indices })
}

#[cfg(test)]
mod tests;
