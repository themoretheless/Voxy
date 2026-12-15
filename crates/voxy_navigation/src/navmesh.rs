//! Convex planar navigation mesh with shared-edge A* and explicit links.
//!
//! Polygons are validated once at construction; queries are read-only and bounded
//! by the polygon count. This is a portal graph, not a full geometry/boolean
//! compiler: callers supply convex, coplanar faces with consistent winding.
use crate::NavigationError;
use std::cmp::Ordering as CmpOrdering;
use std::collections::{BTreeMap, BinaryHeap};

/// Maximum convex polygon vertices accepted by [`NavPolygon`] and [`NavMesh`].
pub const MAX_POLYGON_VERTICES: usize = 16;
/// Maximum explicit links per polygon accepted by [`NavMesh::add_link`].
pub const MAX_LINKS_PER_POLYGON: usize = 4;
const EPSILON: f32 = 1e-4;

#[derive(Clone, Debug, PartialEq)]
pub struct NavPolygon {
    pub vertices: Vec<[f32; 3]>,
}

impl NavPolygon {
    /// Validates vertex count, finiteness, convexity, planarity and winding once.
    /// # Errors
    /// Rejects polygons outside 3..=16 vertices or non-convex/non-coplanar/degenerate faces.
    pub fn new(vertices: Vec<[f32; 3]>) -> Result<Self, NavigationError> {
        let validated = validate_polygon(Self { vertices })?;
        Ok(Self {
            vertices: validated.vertices,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavMeshLink {
    pub from: usize,
    pub to: usize,
    pub midpoint: [f32; 3],
    pub cost: f32,
    pub bidirectional: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavPath {
    pub polygons: Vec<usize>,
    pub points: Vec<[f32; 3]>,
}

#[derive(Debug)]
struct ValidatedPolygon {
    vertices: Vec<[f32; 3]>,
    normal: [f32; 3],
    centroid: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
struct Portal {
    to: usize,
    midpoint: [f32; 3],
    cost: f32,
}

#[derive(Debug)]
pub struct NavMesh {
    polygons: Vec<ValidatedPolygon>,
    adjacency: Vec<Vec<Portal>>,
    links: Vec<NavMeshLink>,
}

impl NavMesh {
    /// # Errors
    /// Rejects empty/oversized polygon lists, non-convex/non-coplanar/degenerate
    /// faces and malformed winding.
    pub fn new(polygons: Vec<NavPolygon>, max_polygons: usize) -> Result<Self, NavigationError> {
        if polygons.is_empty() || polygons.len() > max_polygons {
            return Err(NavigationError::Capacity);
        }
        let mut validated = Vec::with_capacity(polygons.len());
        for polygon in polygons {
            validated.push(validate_polygon(polygon)?);
        }
        let mut edges: BTreeMap<EdgeKey, (usize, [f32; 3])> = BTreeMap::new();
        let mut adjacency = vec![Vec::new(); validated.len()];
        for (index, polygon) in validated.iter().enumerate() {
            let count = polygon.vertices.len();
            for edge in 0..count {
                let a = polygon.vertices[edge];
                let b = polygon.vertices[(edge + 1) % count];
                let key = EdgeKey::new(a, b);
                if let Some((other, _)) = edges.get(&key) {
                    let midpoint = midpoint(a, b);
                    let cost = distance(polygon.centroid, validated[*other].centroid);
                    adjacency[index].push(Portal {
                        to: *other,
                        midpoint,
                        cost,
                    });
                    adjacency[*other].push(Portal {
                        to: index,
                        midpoint,
                        cost,
                    });
                } else {
                    edges.insert(key, (index, midpoint(a, b)));
                }
            }
        }
        Ok(Self {
            polygons: validated,
            adjacency,
            links: Vec::new(),
        })
    }

    #[must_use]
    pub fn polygon_count(&self) -> usize {
        self.polygons.len()
    }

    #[must_use]
    pub fn link_count(&self) -> usize {
        self.links.len()
    }

    /// Adds a bidirectional or one-way off-mesh connection.
    /// # Errors
    /// Rejects invalid polygon indices, nonfinite midpoints/costs or capacity.
    pub fn add_link(&mut self, link: NavMeshLink) -> Result<(), NavigationError> {
        if link.from >= self.polygons.len()
            || link.to >= self.polygons.len()
            || link.from == link.to
            || !link.midpoint.iter().all(|value| value.is_finite())
            || !link.cost.is_finite()
            || link.cost < 0.0
        {
            return Err(NavigationError::InvalidLink);
        }
        if self.links.len() >= self.polygons.len().saturating_mul(MAX_LINKS_PER_POLYGON) {
            return Err(NavigationError::Capacity);
        }
        self.links.push(link);
        self.adjacency[link.from].push(Portal {
            to: link.to,
            midpoint: link.midpoint,
            cost: link.cost,
        });
        if link.bidirectional {
            self.adjacency[link.to].push(Portal {
                to: link.from,
                midpoint: link.midpoint,
                cost: link.cost,
            });
        }
        Ok(())
    }

    /// Finds the polygon containing `point`, allowing boundary tolerance.
    #[must_use]
    pub fn polygon_at(&self, point: [f32; 3]) -> Option<usize> {
        self.polygons
            .iter()
            .position(|polygon| contains(polygon, point))
    }

    /// A* over shared edges and explicit links. The returned points are the
    /// requested endpoints plus each crossed portal midpoint.
    /// # Errors
    /// Rejects nonfinite/outside endpoints, budget exhaustion and unreachable goals.
    pub fn find_path(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
    ) -> Result<NavPath, NavigationError> {
        if !start.iter().all(|value| value.is_finite())
            || !goal.iter().all(|value| value.is_finite())
        {
            return Err(NavigationError::InvalidCell);
        }
        let start_polygon = self
            .polygon_at(start)
            .ok_or(NavigationError::BlockedEndpoint)?;
        let goal_polygon = self
            .polygon_at(goal)
            .ok_or(NavigationError::BlockedEndpoint)?;
        if start_polygon == goal_polygon {
            return Ok(NavPath {
                polygons: vec![start_polygon],
                points: vec![start, goal],
            });
        }
        let mut dist = vec![f32::INFINITY; self.polygons.len()];
        let mut parents = vec![usize::MAX; self.polygons.len()];
        let mut portals = vec![None; self.polygons.len()];
        let mut queue = BinaryHeap::new();
        dist[start_polygon] = 0.0;
        parents[start_polygon] = start_polygon;
        queue.push(QueueEntry {
            estimated: distance(start, self.polygons[goal_polygon].centroid),
            cost: 0.0,
            index: start_polygon,
        });
        let mut expanded = 0_usize;
        while let Some(entry) = queue.pop() {
            if entry.cost > dist[entry.index] + EPSILON {
                continue;
            }
            if entry.index == goal_polygon {
                let (polygons, mut points) =
                    self.reconstruct(&parents, &portals, start_polygon, goal_polygon);
                points.insert(0, start);
                points.push(goal);
                return Ok(NavPath { polygons, points });
            }
            if expanded >= max_expanded {
                return Err(NavigationError::BudgetExceeded);
            }
            expanded += 1;
            for portal in &self.adjacency[entry.index] {
                let next = entry.cost + portal.cost;
                if next + EPSILON < dist[portal.to] {
                    dist[portal.to] = next;
                    parents[portal.to] = entry.index;
                    portals[portal.to] = Some(portal.midpoint);
                    queue.push(QueueEntry {
                        estimated: next + distance(portal.midpoint, goal),
                        cost: next,
                        index: portal.to,
                    });
                }
            }
        }
        Err(NavigationError::Unreachable)
    }

    fn reconstruct(
        &self,
        parents: &[usize],
        portals: &[Option<[f32; 3]>],
        start: usize,
        goal: usize,
    ) -> (Vec<usize>, Vec<[f32; 3]>) {
        let mut polygons = vec![goal];
        let mut points = Vec::new();
        let mut current = goal;
        while current != start {
            if let Some(midpoint) = portals[current] {
                points.push(midpoint);
            }
            current = parents[current];
            polygons.push(current);
        }
        polygons.reverse();
        points.reverse();
        (polygons, points)
    }
}

#[derive(Clone, Copy, Debug)]
struct QueueEntry {
    estimated: f32,
    cost: f32,
    index: usize,
}
impl PartialEq for QueueEntry {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && self.cost == other.cost && self.estimated == other.estimated
    }
}
impl Eq for QueueEntry {}
impl Ord for QueueEntry {
    fn cmp(&self, other: &Self) -> CmpOrdering {
        other
            .estimated
            .total_cmp(&self.estimated)
            .then_with(|| other.cost.total_cmp(&self.cost))
            .then_with(|| self.index.cmp(&other.index))
    }
}
impl PartialOrd for QueueEntry {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct EdgeKey {
    a: [i64; 3],
    b: [i64; 3],
}
impl EdgeKey {
    fn new(a: [f32; 3], b: [f32; 3]) -> Self {
        let a = quantize(a);
        let b = quantize(b);
        if a <= b {
            Self { a, b }
        } else {
            Self { a: b, b: a }
        }
    }
}

fn quantize(point: [f32; 3]) -> [i64; 3] {
    point.map(|value| (f64::from(value) / f64::from(EPSILON)).round() as i64)
}

fn validate_polygon(polygon: NavPolygon) -> Result<ValidatedPolygon, NavigationError> {
    if polygon.vertices.len() < 3
        || polygon.vertices.len() > MAX_POLYGON_VERTICES
        || polygon
            .vertices
            .iter()
            .any(|vertex| !vertex.iter().all(|value| value.is_finite()))
    {
        return Err(NavigationError::InvalidCell);
    }
    let a = polygon.vertices[0];
    let Some(normal) = (1..polygon.vertices.len() - 1).find_map(|index| {
        normalize(cross(
            sub(polygon.vertices[index], a),
            sub(polygon.vertices[index + 1], a),
        ))
    }) else {
        return Err(NavigationError::InvalidCell);
    };
    let centroid = polygon.vertices.iter().fold([0.0_f64; 3], |sum, vertex| {
        [
            sum[0] + f64::from(vertex[0]),
            sum[1] + f64::from(vertex[1]),
            sum[2] + f64::from(vertex[2]),
        ]
    });
    let count = polygon.vertices.len() as f64;
    let centroid = [
        (centroid[0] / count) as f32,
        (centroid[1] / count) as f32,
        (centroid[2] / count) as f32,
    ];
    let plane_offset = dot(normal, a);
    for index in 0..polygon.vertices.len() {
        let current = polygon.vertices[index];
        if (dot(normal, current) - plane_offset).abs() > EPSILON * 10.0 {
            return Err(NavigationError::InvalidCell);
        }
        let next = polygon.vertices[(index + 1) % polygon.vertices.len()];
        let previous =
            polygon.vertices[(index + polygon.vertices.len() - 1) % polygon.vertices.len()];
        let incoming = sub(current, previous);
        let outgoing = sub(next, current);
        if dot(cross(incoming, outgoing), normal) < -EPSILON {
            return Err(NavigationError::InvalidCell);
        }
    }
    Ok(ValidatedPolygon {
        vertices: polygon.vertices,
        normal,
        centroid,
    })
}

fn contains(polygon: &ValidatedPolygon, point: [f32; 3]) -> bool {
    if (dot(polygon.normal, point) - dot(polygon.normal, polygon.vertices[0])).abs()
        > EPSILON * 10.0
    {
        return false;
    }
    let count = polygon.vertices.len();
    (0..count).all(|index| {
        let a = polygon.vertices[index];
        let b = polygon.vertices[(index + 1) % count];
        dot(cross(sub(b, a), sub(point, a)), polygon.normal) >= -EPSILON * 10.0
    })
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn normalize(value: [f32; 3]) -> Option<[f32; 3]> {
    let length = dot(value, value).sqrt();
    (length > EPSILON && length.is_finite()).then(|| value.map(|x| x / length))
}
fn midpoint(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        (a[0] + b[0]) * 0.5,
        (a[1] + b[1]) * 0.5,
        (a[2] + b[2]) * 0.5,
    ]
}
fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    dot(sub(a, b), sub(a, b)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(min: [f32; 3], max: [f32; 3]) -> NavPolygon {
        NavPolygon {
            vertices: vec![
                [min[0], min[1], min[2]],
                [max[0], min[1], min[2]],
                [max[0], min[1], max[2]],
                [min[0], min[1], max[2]],
            ],
        }
    }

    #[test]
    fn adjacent_polygons_share_a_portal_and_path() {
        let mesh = NavMesh::new(
            vec![
                quad([0.0, 0.0, 0.0], [1.0, 0.0, 1.0]),
                quad([1.0, 0.0, 0.0], [2.0, 0.0, 1.0]),
            ],
            4,
        )
        .unwrap();
        assert_eq!(mesh.polygon_count(), 2);
        let path = mesh.find_path([0.5, 0.0, 0.5], [1.5, 0.0, 0.5], 8).unwrap();
        assert_eq!(path.polygons, vec![0, 1]);
        assert_eq!(path.points.len(), 3);
        assert_eq!(path.points[1], [1.0, 0.0, 0.5]);
        assert_eq!(
            mesh.find_path([0.5, 1.0, 0.5], [1.5, 0.0, 0.5], 8),
            Err(NavigationError::BlockedEndpoint)
        );
    }

    #[test]
    fn disconnected_polygons_need_a_link() {
        let mut mesh = NavMesh::new(
            vec![
                quad([0.0, 0.0, 0.0], [1.0, 0.0, 1.0]),
                quad([3.0, 0.0, 0.0], [4.0, 0.0, 1.0]),
            ],
            4,
        )
        .unwrap();
        assert_eq!(
            mesh.find_path([0.5, 0.0, 0.5], [3.5, 0.0, 0.5], 8),
            Err(NavigationError::Unreachable)
        );
        mesh.add_link(NavMeshLink {
            from: 0,
            to: 1,
            midpoint: [2.0, 0.0, 0.5],
            cost: 2.0,
            bidirectional: true,
        })
        .unwrap();
        let path = mesh.find_path([0.5, 0.0, 0.5], [3.5, 0.0, 0.5], 8).unwrap();
        assert_eq!(path.polygons, vec![0, 1]);
        assert_eq!(path.points[1], [2.0, 0.0, 0.5]);
        assert_eq!(mesh.link_count(), 1);
    }

    #[test]
    fn invalid_polygons_and_links_are_rejected() {
        assert!(NavMesh::new(Vec::new(), 4).is_err());
        let mut bad = quad([0.0, 0.0, 0.0], [1.0, 0.0, 1.0]);
        bad.vertices[2][1] = 1.0;
        assert!(NavMesh::new(vec![bad], 4).is_err());
        let mut mesh = NavMesh::new(vec![quad([0.0, 0.0, 0.0], [1.0, 0.0, 1.0])], 4).unwrap();
        assert!(
            mesh.add_link(NavMeshLink {
                from: 0,
                to: 1,
                midpoint: [0.0; 3],
                cost: 1.0,
                bidirectional: false,
            })
            .is_err()
        );
    }

    #[test]
    fn polygon_constructor_exposes_shared_geometry_validation() {
        let quad = quad([0.0, 0.0, 0.0], [1.0, 0.0, 1.0]);
        assert_eq!(NavPolygon::new(quad.vertices.clone()).unwrap(), quad);
        let mut concave = quad.clone();
        concave.vertices[2] = [0.25, 0.0, 0.25];
        assert_eq!(
            NavPolygon::new(concave.vertices),
            Err(NavigationError::InvalidCell)
        );
        let mut too_many = quad.clone();
        too_many.vertices = (0..=MAX_POLYGON_VERTICES)
            .map(|index| [index as f32, 0.0, 0.0])
            .collect();
        assert_eq!(
            NavPolygon::new(too_many.vertices),
            Err(NavigationError::InvalidCell)
        );
        let mut non_coplanar = quad.vertices;
        non_coplanar[2][1] = 1.0;
        assert_eq!(
            NavPolygon::new(non_coplanar),
            Err(NavigationError::InvalidCell)
        );
    }
}
