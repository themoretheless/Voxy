use super::*;

/// Immutable welded topology shared by all poses. Compute the angle-weighted
/// normal only for the feature touched by the query, using that pose's faces.
#[derive(Clone, Debug)]
pub(super) struct FeatureNormals {
    vertices: Vec<[usize; 3]>,
    edges: Vec<[usize; 3]>,
    representatives: Vec<usize>,
    // Compressed vertex fans. Each entry is 3 * face + local corner.
    offsets: Vec<usize>,
    corners: Vec<usize>,
    edge_faces: Vec<[usize; 2]>,
}

impl FeatureNormals {
    pub(super) fn new(triangles: &[Triangle]) -> Result<Self, &'static str> {
        let mut welded = HashMap::new();
        let mut representatives = Vec::new();
        let mut vertices = Vec::with_capacity(triangles.len());
        let mut edges = Vec::with_capacity(triangles.len());
        let mut edge_map: HashMap<[usize; 2], (usize, usize, i32)> = HashMap::new();
        for triangle in triangles {
            let ids = std::array::from_fn(|corner| {
                // Signed zero is the same geometric coordinate.
                let key = triangle.p[corner].map(|x| if x == 0. { 0 } else { x.to_bits() });
                *welded.entry(key).or_insert_with(|| {
                    let id = representatives.len();
                    representatives.push(triangle.ids[corner]);
                    id
                })
            });
            let edge_ids = std::array::from_fn(|corner| {
                let (a, b) = (ids[corner], ids[(corner + 1) % 3]);
                let key = [a.min(b), a.max(b)];
                let next = edge_map.len();
                let entry = edge_map.entry(key).or_insert((next, 0, 0));
                entry.1 += 1;
                entry.2 += if a < b { 1 } else { -1 };
                entry.0
            });
            vertices.push(ids);
            edges.push(edge_ids);
        }
        if edge_map
            .values()
            .any(|&(_, count, winding)| count != 2 || winding != 0)
        {
            return Err("feature normals require closed consistently oriented edges");
        }
        // Closed edges can still join disconnected face fans at a welded vertex.
        // Such a vertex has no single manifold pseudonormal (e.g. touching shells).
        let mut edge_faces = vec![[usize::MAX; 2]; edge_map.len()];
        let mut first_face = vec![usize::MAX; representatives.len()];
        let mut incident_count = vec![0usize; representatives.len()];
        for (face, ids) in vertices.iter().enumerate() {
            for &vertex in ids {
                first_face[vertex] = face;
                incident_count[vertex] += 1;
            }
            for &edge in &edges[face] {
                let slot = usize::from(edge_faces[edge][0] != usize::MAX);
                edge_faces[edge][slot] = face;
            }
        }
        let mut visited = vec![usize::MAX; triangles.len()];
        let mut pending = Vec::new();
        for vertex in 0..representatives.len() {
            pending.push(first_face[vertex]);
            let mut count = 0;
            while let Some(face) = pending.pop() {
                if visited[face] == vertex {
                    continue;
                }
                visited[face] = vertex;
                count += 1;
                for corner in 0..3 {
                    if vertices[face][corner] == vertex
                        || vertices[face][(corner + 1) % 3] == vertex
                    {
                        let adjacent = edge_faces[edges[face][corner]];
                        pending.push(if adjacent[0] == face {
                            adjacent[1]
                        } else {
                            adjacent[0]
                        });
                    }
                }
            }
            if count != incident_count[vertex] {
                return Err("feature normals require manifold vertex fans");
            }
        }
        // Preserve the face/corner summation order of the full mesh pass.
        let mut offsets = Vec::with_capacity(incident_count.len() + 1);
        offsets.push(0);
        for count in incident_count {
            offsets.push(offsets.last().unwrap() + count);
        }
        let mut next = offsets[..representatives.len()].to_vec();
        let mut corners = vec![0; 3 * triangles.len()];
        for (corner, &vertex) in vertices.iter().flatten().enumerate() {
            corners[next[vertex]] = corner;
            next[vertex] += 1;
        }
        Ok(Self {
            vertices,
            edges,
            representatives,
            offsets,
            corners,
            edge_faces,
        })
    }

    pub(super) fn validate_refit(&self, triangles: &[Triangle], positions: &[V]) -> bool {
        triangles.iter().enumerate().all(|(face, triangle)| {
            let points = triangle.ids.map(|i| positions[i]);
            let area_normal = cross(sub(points[1], points[0]), sub(points[2], points[0]));
            finite(area_normal)
                && len(area_normal) >= 1e-14
                && (0..3).all(|corner| {
                    positions[triangle.ids[corner]]
                        == positions[self.representatives[self.vertices[face][corner]]]
                })
        })
    }

    pub(super) fn normal(&self, triangles: &[Triangle], face: usize, feature: ClosestFeature) -> V {
        let fallback = triangles[face].normal;
        let normal = match feature {
            ClosestFeature::Face => fallback,
            ClosestFeature::Vertex(corner) => {
                let id = self.vertices[face][corner];
                let mut normal = [0.; 3];
                for &index in &self.corners[self.offsets[id]..self.offsets[id + 1]] {
                    let triangle = &triangles[index / 3];
                    let c = index % 3;
                    let a = sub(triangle.p[(c + 1) % 3], triangle.p[c]);
                    let b = sub(triangle.p[(c + 2) % 3], triangle.p[c]);
                    let angle = len(cross(a, b)).atan2(dot(a, b));
                    normal = add(normal, mul(triangle.normal, angle));
                }
                normal
            }
            ClosestFeature::Edge(a, b) => {
                let corner = match (a, b) {
                    (0, 1) => 0,
                    (1, 2) => 1,
                    (0, 2) => 2,
                    _ => unreachable!(),
                };
                let [left, right] = self.edge_faces[self.edges[face][corner]];
                add(
                    add([0.; 3], triangles[left].normal),
                    triangles[right].normal,
                )
            }
        };
        if len(normal) > 1e-14 {
            unit(normal)
        } else {
            fallback
        }
    }
}
