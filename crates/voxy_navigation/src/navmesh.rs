//! Convex planar navigation mesh with shared-edge A* and explicit links.
//!
//! Polygons are validated once at construction; queries are read-only and bounded
//! by the polygon count. This is a portal graph, not a full geometry/boolean
//! compiler: callers supply convex, coplanar faces with consistent winding.
use crate::NavigationError;
use std::cmp::Ordering as CmpOrdering;
use std::collections::{BTreeMap, BinaryHeap};

mod query;

/// Maximum convex polygon vertices accepted by [`NavPolygon`] and [`NavMesh`].
pub const MAX_POLYGON_VERTICES: usize = 16;
/// Maximum explicit links per polygon accepted by [`NavMesh::add_link`].
pub const MAX_LINKS_PER_POLYGON: usize = 4;
/// Shared coordinate bound for world-space navigation bounds.
pub const MAX_BOUNDS_COORDINATE: f32 = 1_000_000.0;
const EPSILON: f32 = 1e-4;
const BOUNDS_EPSILON: f32 = EPSILON * 10.0;

/// World-space axis-aligned box limiting navigation geometry and queries.
///
/// `min` must be strictly below `max` on every axis, and both corners must be
/// finite and within [`MAX_BOUNDS_COORDINATE`]. Containment checks are inclusive
/// with a small tolerance so boundary points remain routable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavBounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl NavBounds {
    /// Returns whether corners are finite, bounded and strictly ordered on all axes.
    #[must_use]
    pub fn valid(&self) -> bool {
        let bounded = |point: [f32; 3]| {
            point
                .iter()
                .all(|value| value.is_finite() && value.abs() <= MAX_BOUNDS_COORDINATE)
        };
        bounded(self.min) && bounded(self.max) && (0..3).all(|axis| self.min[axis] < self.max[axis])
    }

    /// Inclusive point containment in world space (boundary tolerance included).
    #[must_use]
    pub fn contains(&self, point: [f32; 3]) -> bool {
        self.valid()
            && point.iter().all(|value| value.is_finite())
            && (0..3).all(|axis| {
                point[axis] >= self.min[axis] - BOUNDS_EPSILON
                    && point[axis] <= self.max[axis] + BOUNDS_EPSILON
            })
    }

    /// Inclusive X/Z footprint containment for heightfield grid cells and endpoints.
    #[must_use]
    pub fn contains_xz(&self, x: f64, z: f64) -> bool {
        let tolerance = f64::from(BOUNDS_EPSILON);
        self.valid()
            && x.is_finite()
            && z.is_finite()
            && x >= f64::from(self.min[0]) - tolerance
            && x <= f64::from(self.max[0]) + tolerance
            && z >= f64::from(self.min[2]) - tolerance
            && z <= f64::from(self.max[2]) + tolerance
    }

    /// Clips a convex planar polygon to this box.
    ///
    /// Returns `Ok(None)` when the intersection is empty or degenerate (fewer
    /// than three vertices or zero area). Clipped polygons remain convex planar
    /// polygons; a result that cannot be represented as a valid [`NavPolygon`]
    /// (including more than [`MAX_POLYGON_VERTICES`] vertices) is rejected with
    /// [`NavigationError::Capacity`] or [`NavigationError::InvalidCell`].
    /// # Errors
    /// Rejects invalid bounds, nonfinite vertices and unsupported clipped geometry.
    pub fn clip_polygon(
        &self,
        vertices: &[[f32; 3]],
    ) -> Result<Option<Vec<[f32; 3]>>, NavigationError> {
        clip_polygon_to_bounds(vertices, self)
    }
}

/// Clips a convex planar polygon to a world-space box while preserving winding and convexity.
///
/// Returns `Ok(None)` when the polygon lies outside or intersects the box only in a
/// degenerate (<3 vertices or zero-area) region. Collinear and duplicate vertices
/// introduced by clipping are removed. A clipped result with more than
/// [`MAX_POLYGON_VERTICES`] vertices is rejected with [`NavigationError::Capacity`].
/// # Errors
/// Rejects invalid bounds, nonfinite vertices and unsupported clipped geometry.
pub fn clip_polygon_to_bounds(
    vertices: &[[f32; 3]],
    bounds: &NavBounds,
) -> Result<Option<Vec<[f32; 3]>>, NavigationError> {
    if !bounds.valid()
        || vertices
            .iter()
            .any(|vertex| vertex.iter().any(|value| !value.is_finite()))
    {
        return Err(NavigationError::InvalidCell);
    }
    let mut polygon: Vec<[f64; 3]> = vertices
        .iter()
        .map(|vertex| {
            [
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            ]
        })
        .collect();
    for axis in 0..3 {
        polygon = clip_halfspace(&polygon, axis, f64::from(bounds.min[axis]), true);
        if polygon.is_empty() {
            return Ok(None);
        }
        polygon = clip_halfspace(&polygon, axis, f64::from(bounds.max[axis]), false);
        if polygon.is_empty() {
            return Ok(None);
        }
    }
    let mut clipped: Vec<[f32; 3]> = polygon
        .into_iter()
        .map(|vertex| [vertex[0] as f32, vertex[1] as f32, vertex[2] as f32])
        .collect();
    simplify_clipped_vertices(&mut clipped);
    if clipped.len() < 3 {
        return Ok(None);
    }
    if clipped.len() > MAX_POLYGON_VERTICES {
        return Err(NavigationError::Capacity);
    }
    validate_polygon(NavPolygon {
        vertices: clipped.clone(),
    })?;
    Ok(Some(clipped))
}

fn clip_halfspace(
    polygon: &[[f64; 3]],
    axis: usize,
    boundary: f64,
    keep_greater: bool,
) -> Vec<[f64; 3]> {
    let inside = |point: &[f64; 3]| {
        if keep_greater {
            point[axis] >= boundary
        } else {
            point[axis] <= boundary
        }
    };
    let mut output = Vec::with_capacity(polygon.len().saturating_add(1));
    for index in 0..polygon.len() {
        let current = polygon[index];
        let next = polygon[(index + 1) % polygon.len()];
        let current_inside = inside(&current);
        let next_inside = inside(&next);
        if current_inside && next_inside {
            output.push(next);
        } else if current_inside {
            output.push(edge_intersection(current, next, axis, boundary));
        } else if next_inside {
            output.push(edge_intersection(current, next, axis, boundary));
            output.push(next);
        }
    }
    output
}

fn edge_intersection(a: [f64; 3], b: [f64; 3], axis: usize, boundary: f64) -> [f64; 3] {
    let delta = b[axis] - a[axis];
    let t = if delta.abs() <= f64::EPSILON {
        0.0
    } else {
        ((boundary - a[axis]) / delta).clamp(0.0, 1.0)
    };
    let mut point = [0.0_f64; 3];
    for (value, (start, end)) in point.iter_mut().zip(a.into_iter().zip(b)) {
        *value = start + (end - start) * t;
    }
    point[axis] = boundary;
    point
}

fn simplify_clipped_vertices(vertices: &mut Vec<[f32; 3]>) {
    const DUPLICATE_EPSILON: f64 = 1e-5;
    const COLLINEAR_EPSILON: f64 = 1e-6;
    loop {
        let mut deduped: Vec<[f32; 3]> = Vec::with_capacity(vertices.len());
        for &vertex in vertices.iter() {
            if deduped.last().is_none_or(|previous| {
                distance_sq_f64(*previous, vertex) > DUPLICATE_EPSILON * DUPLICATE_EPSILON
            }) {
                deduped.push(vertex);
            }
        }
        while deduped.len() > 1
            && distance_sq_f64(deduped[0], *deduped.last().expect("nonempty"))
                <= DUPLICATE_EPSILON * DUPLICATE_EPSILON
        {
            deduped.pop();
        }
        let mut simplified = Vec::with_capacity(deduped.len());
        let count = deduped.len();
        for index in 0..count {
            let previous = deduped[(index + count - 1) % count];
            let current = deduped[index];
            let next = deduped[(index + 1) % count];
            let incoming = [
                f64::from(current[0]) - f64::from(previous[0]),
                f64::from(current[1]) - f64::from(previous[1]),
                f64::from(current[2]) - f64::from(previous[2]),
            ];
            let outgoing = [
                f64::from(next[0]) - f64::from(current[0]),
                f64::from(next[1]) - f64::from(current[1]),
                f64::from(next[2]) - f64::from(current[2]),
            ];
            let cross = cross_f64(incoming, outgoing);
            let cross_length = dot_f64(cross, cross).sqrt();
            let scale = dot_f64(incoming, incoming).sqrt() * dot_f64(outgoing, outgoing).sqrt();
            if scale > 0.0 && cross_length <= COLLINEAR_EPSILON * scale {
                continue;
            }
            simplified.push(current);
        }
        let changed = simplified.len() != vertices.len();
        *vertices = simplified;
        if !changed || vertices.len() < 3 {
            break;
        }
    }
}

fn distance_sq_f64(a: [f32; 3], b: [f32; 3]) -> f64 {
    (0..3)
        .map(|axis| {
            let delta = f64::from(a[axis]) - f64::from(b[axis]);
            delta * delta
        })
        .sum()
}

fn cross_f64(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot_f64(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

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

    /// World-space vertices of polygon `index`, if in range.
    #[must_use]
    pub fn polygon_vertices(&self, index: usize) -> Option<&[[f32; 3]]> {
        self.polygons
            .get(index)
            .map(|polygon| polygon.vertices.as_slice())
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

    /// Adds a directed traversal portal in the polygon graph without creating
    /// an authored off-mesh [`NavMeshLink`] entry (so [`Self::link_count`] and
    /// off-mesh link quotas are unaffected). `waypoint` must lie inside polygon
    /// `to` and is the portal point emitted into [`NavPath::points`], keeping
    /// routes on mesh geometry rather than in mid-air between ledges/gaps.
    ///
    /// # Errors
    /// Rejects invalid/self polygon indices, nonfinite `waypoint`/`cost`,
    /// negative `cost` or a waypoint outside polygon `to`
    /// ([`NavigationError::InvalidLink`]).
    pub fn add_directed_portal(
        &mut self,
        from: usize,
        to: usize,
        waypoint: [f32; 3],
        cost: f32,
    ) -> Result<(), NavigationError> {
        if from >= self.polygons.len()
            || to >= self.polygons.len()
            || from == to
            || !waypoint.iter().all(|value| value.is_finite())
            || !cost.is_finite()
            || cost < 0.0
            || !contains(&self.polygons[to], waypoint)
        {
            return Err(NavigationError::InvalidLink);
        }
        self.adjacency[from].push(Portal {
            to,
            midpoint: waypoint,
            cost,
        });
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
        self.search(start, goal, max_expanded, &[], None, true)
    }

    /// Finds a path with per-polygon traversal cost multipliers and an
    /// optional allow-list mask.
    ///
    /// `polygon_costs` must have one finite positive multiplier per polygon;
    /// `allowed`, when present, must have one boolean per polygon and `false`
    /// excludes that polygon from endpoints and traversal. Traversing a shared
    /// portal or an off-mesh link is multiplied by the destination polygon's
    /// cost multiplier. When every cost is `1.0` and no polygon is excluded the
    /// query is exactly [`Self::find_path`]. Costed queries order expansion by
    /// cost (Dijkstra) because the portal-centroid heuristic is not admissible
    /// for arbitrary multipliers.
    /// # Errors
    /// Rejects malformed cost/mask slices, nonfinite/outside/excluded endpoints,
    /// budget exhaustion and unreachable goals.
    pub fn find_path_with_costs(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
        polygon_costs: &[f32],
        allowed: Option<&[bool]>,
    ) -> Result<NavPath, NavigationError> {
        let count = self.polygons.len();
        if polygon_costs.len() != count
            || polygon_costs
                .iter()
                .any(|cost| !cost.is_finite() || *cost <= 0.0)
            || allowed.is_some_and(|mask| mask.len() != count)
        {
            return Err(NavigationError::InvalidCell);
        }
        let legacy_costs = polygon_costs.iter().all(|cost| *cost == 1.0);
        let legacy_allowed = allowed.is_none_or(|mask| mask.iter().all(|allowed| *allowed));
        if legacy_costs && legacy_allowed {
            return self.search(start, goal, max_expanded, &[], None, true);
        }
        self.search(start, goal, max_expanded, polygon_costs, allowed, false)
    }

    fn search(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
        polygon_costs: &[f32],
        allowed: Option<&[bool]>,
        heuristic: bool,
    ) -> Result<NavPath, NavigationError> {
        if !start.iter().all(|value| value.is_finite())
            || !goal.iter().all(|value| value.is_finite())
        {
            return Err(NavigationError::InvalidCell);
        }
        let is_allowed = |index: usize| allowed.is_none_or(|mask| mask[index]);
        let cost_of = |index: usize| polygon_costs.get(index).copied().unwrap_or(1.0);
        let start_polygon = self
            .polygon_at(start)
            .filter(|index| is_allowed(*index))
            .ok_or(NavigationError::BlockedEndpoint)?;
        let goal_polygon = self
            .polygon_at(goal)
            .filter(|index| is_allowed(*index))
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
            estimated: if heuristic {
                distance(start, self.polygons[goal_polygon].centroid)
            } else {
                0.0
            },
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
                            next + distance(portal.midpoint, goal)
                        } else {
                            next
                        },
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

    #[test]
    fn bounds_validate_containment_and_boundary_points() {
        let bounds = NavBounds {
            min: [0.0, 0.0, 0.0],
            max: [2.0, 1.0, 3.0],
        };
        assert!(bounds.valid());
        assert!(bounds.contains([1.0, 0.5, 1.5]));
        assert!(bounds.contains([0.0, 0.0, 0.0]));
        assert!(bounds.contains([2.0, 1.0, 3.0]));
        assert!(bounds.contains([2.0 + 1e-5, 0.5, 1.5]));
        assert!(!bounds.contains([2.01, 0.5, 1.5]));
        assert!(!bounds.contains([f32::NAN, 0.5, 1.5]));
        assert!(bounds.contains_xz(0.0, 3.0));
        assert!(bounds.contains_xz(2.0 + 1e-5, 1.0));
        assert!(!bounds.contains_xz(-0.01, 1.0));

        for invalid in [
            NavBounds {
                min: [0.0, 0.0, 0.0],
                max: [0.0, 1.0, 1.0],
            },
            NavBounds {
                min: [1.0, 0.0, 0.0],
                max: [0.0, 1.0, 0.0],
            },
            NavBounds {
                min: [0.0, f32::NAN, 0.0],
                max: [1.0, 1.0, 1.0],
            },
            NavBounds {
                min: [-2.0e6, 0.0, 0.0],
                max: [1.0, 1.0, 1.0],
            },
            NavBounds {
                min: [0.0, 0.0, 0.0],
                max: [f32::INFINITY, 1.0, 1.0],
            },
        ] {
            assert!(!invalid.valid());
            assert!(!invalid.contains([0.5, 0.5, 0.5]));
            assert!(!invalid.contains_xz(0.5, 0.5));
        }
    }

    #[test]
    fn bounds_clip_convex_polygons_and_skip_outside_or_degenerate_results() {
        let base = quad([0.0, 0.0, 0.0], [2.0, 0.0, 2.0]);
        let bounds = NavBounds {
            min: [0.5, -1.0, 0.5],
            max: [1.5, 1.0, 1.5],
        };
        let clipped = bounds.clip_polygon(&base.vertices).unwrap().unwrap();
        assert_eq!(clipped.len(), 4);
        for expected in [
            [0.5, 0.0, 0.5],
            [1.5, 0.0, 0.5],
            [1.5, 0.0, 1.5],
            [0.5, 0.0, 1.5],
        ] {
            assert!(clipped.contains(&expected), "missing {expected:?}");
        }
        assert!(NavPolygon::new(clipped).is_ok());

        // Boundary-only intersection is degenerate and omitted.
        let touching = NavBounds {
            min: [2.0, -1.0, -1.0],
            max: [3.0, 1.0, 3.0],
        };
        assert_eq!(touching.clip_polygon(&base.vertices).unwrap(), None);
        // Outside geometry is omitted.
        let outside = NavBounds {
            min: [5.0, 5.0, 5.0],
            max: [6.0, 6.0, 6.0],
        };
        assert_eq!(outside.clip_polygon(&base.vertices).unwrap(), None);
        // Polygon lying on the minimum height boundary remains valid.
        let on_plane = NavBounds {
            min: [-1.0, 0.0, -1.0],
            max: [3.0, 1.0, 3.0],
        };
        let clipped_plane = on_plane.clip_polygon(&base.vertices).unwrap();
        let clipped_plane = clipped_plane.expect("polygon on boundary plane is kept");
        assert_eq!(clipped_plane.len(), base.vertices.len());
        for vertex in &base.vertices {
            assert!(clipped_plane.contains(vertex));
        }
        assert!(NavPolygon::new(clipped_plane).is_ok());

        // Clipping adjacent polygons keeps their shared clipped portal.
        let left = quad([0.0, 0.0, 0.0], [1.0, 0.0, 1.0]);
        let right = quad([1.0, 0.0, 0.0], [2.0, 0.0, 1.0]);
        let strip = NavBounds {
            min: [0.25, -0.5, 0.25],
            max: [1.75, 0.5, 0.75],
        };
        let clipped_left = strip.clip_polygon(&left.vertices).unwrap().unwrap();
        let clipped_right = strip.clip_polygon(&right.vertices).unwrap().unwrap();
        let mesh = NavMesh::new(
            vec![
                NavPolygon::new(clipped_left).unwrap(),
                NavPolygon::new(clipped_right).unwrap(),
            ],
            4,
        )
        .unwrap();
        let path = mesh.find_path([0.5, 0.0, 0.5], [1.5, 0.0, 0.5], 8).unwrap();
        assert_eq!(path.polygons, vec![0, 1]);
        assert_eq!(path.points[1], [1.0, 0.0, 0.5]);

        assert_eq!(
            bounds.clip_polygon(&[[f32::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]),
            Err(NavigationError::InvalidCell)
        );
    }

    #[test]
    fn clipping_rejects_results_exceeding_polygon_vertex_capacity() {
        // A 16-gon centered at the origin clipped to a box that bevels all four
        // cardinal corners keeps 20 vertices, exceeding the 16-vertex limit.
        let vertices: Vec<[f32; 3]> = (0..MAX_POLYGON_VERTICES)
            .map(|index| {
                let angle = std::f32::consts::TAU * index as f32 / MAX_POLYGON_VERTICES as f32;
                [angle.cos() * 4.0, 0.0, angle.sin() * 4.0]
            })
            .collect();
        let bounds = NavBounds {
            min: [-3.9, -1.0, -3.9],
            max: [3.9, 1.0, 3.9],
        };
        assert_eq!(
            bounds.clip_polygon(&vertices),
            Err(NavigationError::Capacity)
        );
    }

    fn two_row_mesh() -> NavMesh {
        NavMesh::new(
            vec![
                quad([0.0, 0.0, 0.0], [1.0, 0.0, 1.0]),
                quad([1.0, 0.0, 0.0], [2.0, 0.0, 1.0]),
                quad([2.0, 0.0, 0.0], [3.0, 0.0, 1.0]),
                quad([0.0, 0.0, 1.0], [1.0, 0.0, 2.0]),
                quad([1.0, 0.0, 1.0], [2.0, 0.0, 2.0]),
                quad([2.0, 0.0, 1.0], [3.0, 0.0, 2.0]),
            ],
            8,
        )
        .unwrap()
    }

    #[test]
    fn cost_weighted_search_prefers_cheaper_detour_and_honors_allowlist() {
        let mesh = two_row_mesh();
        let start = [0.5, 0.0, 0.5];
        let goal = [2.5, 0.0, 0.5];
        let plain = mesh.find_path(start, goal, 64).unwrap();
        assert_eq!(plain.polygons, vec![0, 1, 2]);

        let all_ones = [1.0_f32; 6];
        assert_eq!(
            mesh.find_path_with_costs(start, goal, 64, &all_ones, None)
                .unwrap(),
            plain
        );

        let mut costs = all_ones;
        costs[1] = 50.0;
        let detour = mesh
            .find_path_with_costs(start, goal, 64, &costs, None)
            .unwrap();
        assert_eq!(detour.polygons, vec![0, 3, 4, 5, 2]);
        assert_eq!(detour.points.len(), 6);

        let allowed = [true, true, true, true, false, true];
        let forced_through_b = mesh
            .find_path_with_costs(start, goal, 64, &all_ones, Some(&allowed))
            .unwrap();
        assert_eq!(forced_through_b.polygons, vec![0, 1, 2]);

        let blocked_middle = [true, false, true, true, false, true];
        assert_eq!(
            mesh.find_path_with_costs(start, goal, 64, &all_ones, Some(&blocked_middle)),
            Err(NavigationError::Unreachable)
        );
        let blocked_start = [false, true, true, true, true, true];
        assert_eq!(
            mesh.find_path_with_costs(start, goal, 64, &all_ones, Some(&blocked_start)),
            Err(NavigationError::BlockedEndpoint)
        );
        let blocked_goal = [true, true, false, true, true, true];
        assert_eq!(
            mesh.find_path_with_costs(start, goal, 64, &all_ones, Some(&blocked_goal)),
            Err(NavigationError::BlockedEndpoint)
        );
        assert_eq!(
            mesh.find_path_with_costs(start, goal, 64, &[1.0; 5], None),
            Err(NavigationError::InvalidCell)
        );
        let mut invalid_costs = all_ones;
        invalid_costs[2] = 0.0;
        assert_eq!(
            mesh.find_path_with_costs(start, goal, 64, &invalid_costs, None),
            Err(NavigationError::InvalidCell)
        );
        assert_eq!(
            mesh.find_path_with_costs(start, goal, 64, &all_ones, Some(&[true; 5])),
            Err(NavigationError::InvalidCell)
        );
    }

    #[test]
    fn directed_portal_routes_one_way_without_off_mesh_links() {
        let upper = quad([0., 1., 0.], [2., 1., 2.]);
        let lower = quad([3., 0., 0.], [5., 0., 2.]);
        let mut mesh = NavMesh::new(vec![upper, lower], 8).unwrap();
        assert_eq!(
            mesh.find_path([0.5, 1., 1.], [4., 0., 1.], 16),
            Err(NavigationError::Unreachable)
        );

        let waypoint = [3.2, 0., 1.];
        mesh.add_directed_portal(0, 1, waypoint, 2.5).unwrap();
        assert_eq!(mesh.link_count(), 0);
        let path = mesh.find_path([0.5, 1., 1.], [4., 0., 1.], 16).unwrap();
        assert_eq!(path.polygons, vec![0, 1]);
        assert!(path.points.contains(&waypoint));
        assert_eq!(
            mesh.find_path([4., 0., 1.], [0.5, 1., 1.], 16),
            Err(NavigationError::Unreachable)
        );
        assert_eq!(
            mesh.find_path_with_costs(
                [0.5, 1., 1.],
                [4., 0., 1.],
                16,
                &[1.0, 1.0],
                Some(&[false, true])
            ),
            Err(NavigationError::BlockedEndpoint)
        );
        assert_eq!(
            mesh.find_path_with_costs(
                [0.5, 1., 1.],
                [4., 0., 1.],
                16,
                &[1.0, 1.0],
                Some(&[true, false])
            ),
            Err(NavigationError::BlockedEndpoint)
        );
        assert!(
            mesh.find_path_with_costs(
                [0.5, 1., 1.],
                [4., 0., 1.],
                16,
                &[1.0, 1.0],
                Some(&[true, true])
            )
            .is_ok()
        );
    }

    #[test]
    fn directed_portal_rejects_invalid_inputs_without_mutating_graph() {
        let left = quad([0., 0., 0.], [2., 0., 2.]);
        let right = quad([2., 0., 0.], [4., 0., 2.]);
        let mut mesh = NavMesh::new(vec![left, right], 8).unwrap();
        let baseline = mesh.find_path([3.5, 0., 1.], [0.5, 0., 1.], 16).unwrap();

        let invalid = [
            (0, 0, [3.5, 0., 1.], 1.0),
            (0, 9, [3.5, 0., 1.], 1.0),
            (0, 1, [3.5, 0., 1.], -0.5),
            (0, 1, [3.5, 0., 1.], f32::NAN),
            (0, 1, [f32::NAN, 0., 1.], 1.0),
            (0, 1, [1.5, 0., 1.], 1.0),
        ];
        for (from, to, waypoint, cost) in invalid {
            assert_eq!(
                mesh.add_directed_portal(from, to, waypoint, cost),
                Err(NavigationError::InvalidLink)
            );
        }
        assert_eq!(mesh.link_count(), 0);
        assert_eq!(
            mesh.find_path([3.5, 0., 1.], [0.5, 0., 1.], 16),
            Ok(baseline)
        );
    }
}
