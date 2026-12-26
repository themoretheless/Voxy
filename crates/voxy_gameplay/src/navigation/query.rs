//! Unity NavMesh-style spatial queries over the baked [`SceneNavigationGrid`].
//!
//! The grid is a cell abstraction: `sample_position` snaps to the nearest
//! walkable cell centre at its sampled floor elevation (matching `waypoints`
//! endpoints), `find_closest_edge` returns a point on the boundary between a
//! walkable cell and a non-walkable neighbour or the field edge, and `raycast`
//! walks the cell grid with a deterministic Amanatides-Woo DDA using the same
//! step rules as `find_path_3d`. All queries are read-only, bounded by the
//! grid cell count and finite-input validated; they never mutate obstacles,
//! routes or navigation state.
//!
//! Blocked cells, low-clearance cells, cells outside active bounds and cells
//! excluded by an area filter are already baked into `walkable_elevation` and
//! therefore never sampled, crossed or treated as connected. Area costs do
//! not affect distance queries; `path_status` uses them exactly like
//! `waypoints`.
use super::SceneNavigationGrid;
use glam::DVec3;
use voxy_navigation::Cell;
use voxy_navigation::query::{
    GridPathQuery, NavClosestEdge, NavPathQuery, NavPathStatus, NavRaycastHit, NavSample,
};

const SIDE_ORDER: [(i64, i64, [f64; 3]); 4] = [
    (-1, 0, [-1.0, 0.0, 0.0]),
    (1, 0, [1.0, 0.0, 0.0]),
    (0, -1, [0.0, 0.0, -1.0]),
    (0, 1, [0.0, 0.0, 1.0]),
];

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

fn invalid_path_query() -> NavPathQuery {
    NavPathQuery {
        status: NavPathStatus::Invalid,
        waypoints: Vec::new(),
        expanded: 0,
    }
}

impl SceneNavigationGrid {
    /// Nearest walkable cell centre within `max_distance` (3D Euclidean).
    ///
    /// Each standable cell contributes its centre XZ at the cell's sampled
    /// floor elevation (the value `waypoints` uses). The candidate with the
    /// smallest 3D distance to `point` wins; exact ties keep the row-major
    /// first cell (`z` outer, `x` inner, i.e. the lowest linear cell index).
    /// Blocked, low-clearance and area-filtered cells are never candidates.
    /// No pathing is performed: the nearest walkable cell is returned even if
    /// blocked cells separate it from the query point, which is the standard
    /// "snap a position to the navmesh" meaning.
    ///
    /// Sampling is cell-granular (cell centres, not the closest point on a
    /// cell square). Use [`Self::find_closest_edge`] for the walkable-region
    /// boundary. Non-finite `point`/`max_distance` or a negative
    /// `max_distance` returns `None`. `normal` is `[0, 1, 0]`.
    #[must_use]
    pub fn sample_position(&self, point: DVec3, max_distance: f64) -> Option<NavSample> {
        if !point.is_finite() || !max_distance.is_finite() || max_distance < 0.0 {
            return None;
        }
        let max_sq = max_distance * max_distance;
        let mut best: Option<(f64, [f64; 3])> = None;
        for z in 0..self.settings.depth {
            for x in 0..self.settings.width {
                let cell = Cell { x, y: z };
                let Some(position) = self.cell_center_point(cell) else {
                    continue;
                };
                let delta = DVec3::from_array(position) - point;
                let distance_sq = delta.length_squared();
                if !distance_sq.is_finite() || distance_sq > max_sq {
                    continue;
                }
                if best.is_none_or(|(best_sq, _)| distance_sq < best_sq) {
                    best = Some((distance_sq, position));
                }
            }
        }
        best.map(|(distance_sq, position)| NavSample {
            position,
            normal: [0.0, 1.0, 0.0],
            distance: distance_sq.sqrt(),
        })
    }

    /// Straight walkability raycast across the sampled grid.
    ///
    /// The XZ projection of the segment is traversed with a deterministic
    /// Amanatides-Woo DDA. A cell is walkable only when it has a sampled floor
    /// elevation (not blocked / low clearance / excluded); off-grid and
    /// non-walkable cells obstruct. Moving into the next cell additionally
    /// requires the same legal step as pathfinding (`step_between`: step
    /// height and slope limits, and for exact grid-corner ties both orthogonal
    /// neighbours must be legal), so a cliff or steep cell boundary hits even
    /// when both cells are individually standable. Exact corner ties also
    /// refuse to cut a blocked corner.
    ///
    /// The query is a footprint test: vertical offsets of the query segment do
    /// not themselves obstruct; terrain matters through the per-cell step
    /// rules. `point` is the point on the query segment at the first
    /// obstruction parameter, `distance` is its 3D distance from `from` and
    /// `normal` is the horizontal outward boundary normal pointing back toward
    /// the last walkable cell (zero for an immediate hit at a non-walkable or
    /// off-grid start). A fully walkable segment returns `hit = false`,
    /// `point = to`, zero normal and the full segment length. If the segment
    /// starts outside the walkable grid it is obstructed at `from` with
    /// `distance = 0`. Non-finite endpoints are obstructed at `from` (or the
    /// origin when `from` itself is non-finite) with a zero normal.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "bounded grid DDA keeps corner, axis-step and obstruction handling in one deterministic loop"
    )]
    pub fn raycast(&self, from: DVec3, to: DVec3) -> NavRaycastHit {
        let from_valid = from.is_finite();
        if !from_valid || !to.is_finite() {
            return blocked_raycast(if from_valid {
                from.to_array()
            } else {
                [0.0; 3]
            });
        }
        let origin = self.settings.origin;
        let cs = f64::from(self.settings.cell_size);
        let width = self.settings.width as i64;
        let depth = self.settings.depth as i64;
        let from_local_x = (from.x - origin.x) / cs;
        let from_local_z = (from.z - origin.y) / cs;
        let to_local_x = (to.x - origin.x) / cs;
        let to_local_z = (to.z - origin.y) / cs;
        let mut cx = from_local_x.floor() as i64;
        let mut cz = from_local_z.floor() as i64;
        if cx < 0 || cz < 0 || cx >= width || cz >= depth {
            return blocked_raycast(from.to_array());
        }
        let start_cell = Cell {
            x: cx as usize,
            y: cz as usize,
        };
        if self.cell_center_point(start_cell).is_none() {
            return blocked_raycast(from.to_array());
        }
        let to_cx = to_local_x.floor() as i64;
        let to_cz = to_local_z.floor() as i64;
        let total_length = from.distance(to);
        if to_cx == cx && to_cz == cz {
            return clear_raycast(to.to_array(), total_length);
        }
        let dx = to_local_x - from_local_x;
        let dz = to_local_z - from_local_z;
        let step_x = if dx > 0.0 {
            1_i64
        } else if dx < 0.0 {
            -1_i64
        } else {
            0_i64
        };
        let step_z = if dz > 0.0 {
            1_i64
        } else if dz < 0.0 {
            -1_i64
        } else {
            0_i64
        };
        let delta_x = if step_x == 0 {
            f64::INFINITY
        } else {
            1.0 / dx.abs()
        };
        let delta_z = if step_z == 0 {
            f64::INFINITY
        } else {
            1.0 / dz.abs()
        };
        let mut t_max_x = match step_x {
            1 => ((cx + 1) as f64 - from_local_x) / dx,
            -1 => (cx as f64 - from_local_x) / dx,
            _ => f64::INFINITY,
        };
        let mut t_max_z = match step_z {
            1 => ((cz + 1) as f64 - from_local_z) / dz,
            -1 => (cz as f64 - from_local_z) / dz,
            _ => f64::INFINITY,
        };
        loop {
            if cx == to_cx && cz == to_cz {
                return clear_raycast(to.to_array(), total_length);
            }
            let mut t_next = t_max_x.min(t_max_z);
            if t_next > 1.0 {
                // Only reachable through boundary rounding; entering the
                // endpoint's cell at t = 1 still validates that cell.
                t_next = 1.0;
            }
            let current = Cell {
                x: cx as usize,
                y: cz as usize,
            };
            let corner_tie = t_max_x.is_finite()
                && t_max_z.is_finite()
                && (t_max_x - t_max_z).abs() <= 1e-12 * (1.0 + t_max_x.abs().max(t_max_z.abs()));
            if corner_tie {
                let new_cx = cx + step_x;
                let new_cz = cz + step_z;
                let ortho_x = Cell {
                    x: new_cx as usize,
                    y: cz as usize,
                };
                let ortho_z = Cell {
                    x: cx as usize,
                    y: new_cz as usize,
                };
                let diagonal = Cell {
                    x: new_cx as usize,
                    y: new_cz as usize,
                };
                let ok_x = self.grid.step_between(current, ortho_x);
                let ok_z = self.grid.step_between(current, ortho_z);
                let ok_diagonal = self.grid.step_between(current, diagonal);
                if !ok_x || !ok_z || !ok_diagonal {
                    let diagonal_back = std::f64::consts::FRAC_1_SQRT_2;
                    let diagonal_normal = [
                        -(step_x as f64) * diagonal_back,
                        0.0,
                        -(step_z as f64) * diagonal_back,
                    ];
                    let normal = if !ok_x && !ok_z {
                        diagonal_normal
                    } else if !ok_x {
                        [-(step_x as f64), 0.0, 0.0]
                    } else if !ok_z {
                        [0.0, 0.0, -(step_z as f64)]
                    } else {
                        diagonal_normal
                    };
                    let hit = from + (to - from) * t_next;
                    return NavRaycastHit {
                        hit: true,
                        point: hit.to_array(),
                        normal,
                        distance: t_next * total_length,
                    };
                }
                cx = new_cx;
                cz = new_cz;
                t_max_x += delta_x;
                t_max_z += delta_z;
            } else if t_max_x < t_max_z {
                let next = Cell {
                    x: (cx + step_x) as usize,
                    y: cz as usize,
                };
                if !self.grid.step_between(current, next) {
                    let hit = from + (to - from) * t_next;
                    return NavRaycastHit {
                        hit: true,
                        point: hit.to_array(),
                        normal: [-(step_x as f64), 0.0, 0.0],
                        distance: t_next * total_length,
                    };
                }
                cx += step_x;
                t_max_x += delta_x;
            } else {
                let next = Cell {
                    x: cx as usize,
                    y: (cz + step_z) as usize,
                };
                if !self.grid.step_between(current, next) {
                    let hit = from + (to - from) * t_next;
                    return NavRaycastHit {
                        hit: true,
                        point: hit.to_array(),
                        normal: [0.0, 0.0, -(step_z as f64)],
                        distance: t_next * total_length,
                    };
                }
                cz += step_z;
                t_max_z += delta_z;
            }
        }
    }

    /// Nearest boundary of the walkable grid region within `max_distance`.
    ///
    /// A cell side is a boundary when the adjacent cell is off-grid, not
    /// standable (blocked / low clearance / excluded), or not legally
    /// reachable in one step (step height or slope exceeds the grid limits).
    /// Every such side edge is tested; the closest point on the edge wins and
    /// ties keep the row-major first cell then side order `-X, +X, -Z, +Z`.
    /// `normal` is the outward horizontal unit normal (away from the walkable
    /// cell); `distance` is the 3D distance from `point` to the boundary point,
    /// whose Y is the walkable cell's sampled floor elevation. The query point
    /// may be anywhere (inside, blocked or off-grid); `None` when no boundary
    /// point lies within `max_distance` or inputs are non-finite/negative.
    #[must_use]
    pub fn find_closest_edge(&self, point: DVec3, max_distance: f64) -> Option<NavClosestEdge> {
        if !point.is_finite() || !max_distance.is_finite() || max_distance < 0.0 {
            return None;
        }
        let origin = self.settings.origin;
        let cs = f64::from(self.settings.cell_size);
        let mut best: Option<(f64, [f64; 3], [f64; 3])> = None;
        for z in 0..self.settings.depth {
            for x in 0..self.settings.width {
                let cell = Cell { x, y: z };
                let Some(center) = self.cell_center_point(cell) else {
                    continue;
                };
                let elevation = center[1];
                let min_x = origin.x + x as f64 * cs;
                let min_z = origin.y + z as f64 * cs;
                let max_x = min_x + cs;
                let max_z = min_z + cs;
                for (dx, dz, normal) in SIDE_ORDER {
                    let neighbor = Cell {
                        x: (x as i64 + dx) as usize,
                        y: (z as i64 + dz) as usize,
                    };
                    if self.grid.step_between(cell, neighbor) {
                        continue;
                    }
                    let (x0, x1, z0, z1) = if dx < 0 {
                        (min_x, min_x, min_z, max_z)
                    } else if dx > 0 {
                        (max_x, max_x, min_z, max_z)
                    } else if dz < 0 {
                        (min_x, max_x, min_z, min_z)
                    } else {
                        (min_x, max_x, max_z, max_z)
                    };
                    let candidate =
                        DVec3::new(point.x.clamp(x0, x1), elevation, point.z.clamp(z0, z1));
                    let distance = candidate.distance(point);
                    if !distance.is_finite() || distance > max_distance {
                        continue;
                    }
                    if best.is_none_or(|(best_distance, ..)| distance < best_distance) {
                        best = Some((distance, candidate.to_array(), normal));
                    }
                }
            }
        }
        best.map(|(distance, position, normal)| NavClosestEdge {
            point: position,
            normal,
            distance,
        })
    }

    /// Bounded path status with a deterministic partial path, in cell space.
    ///
    /// See [`voxy_navigation::HeightfieldNavGrid::path_status`] for the exact
    /// [`NavPathStatus`] and partial-endpoint semantics; this wrapper maps the
    /// cell route to world-space `waypoints` (cell centre at the cell's sampled
    /// floor elevation, exactly like [`Self::waypoints`]). Complete routes
    /// include the requested endpoints as cell centres; partial routes end at
    /// the centre of the selected reachable cell. `expanded` is the number of
    /// popped non-goal cells within the effective budget
    /// (`max_expanded.min(MAX_NAV_QUERY_EXPANSIONS)`).
    #[must_use]
    pub fn path_status_cells(&self, start: Cell, goal: Cell, max_expanded: usize) -> NavPathQuery {
        self.local_path_query(self.grid.path_status(start, goal, max_expanded))
    }

    /// Bounded path status from world-space `start` to `goal`.
    ///
    /// World points are mapped with the same half-open cell rule as grid
    /// construction (`floor` of the local cell coordinate): a point outside
    /// the grid, non-finite, or in a blocked / excluded cell makes the query
    /// [`NavPathStatus::Invalid`]. Both endpoints are cell centres of their
    /// cells, so moving the query point within one cell yields the same route.
    /// Complete results match [`Self::waypoints`] for the same cells and
    /// budget; `max_expanded` is capped at
    /// [`voxy_navigation::query::MAX_NAV_QUERY_EXPANSIONS`].
    #[must_use]
    pub fn path_status(&self, start: DVec3, goal: DVec3, max_expanded: usize) -> NavPathQuery {
        let Some(start_cell) = self.query_cell_at(start) else {
            return invalid_path_query();
        };
        let Some(goal_cell) = self.query_cell_at(goal) else {
            return invalid_path_query();
        };
        self.path_status_cells(start_cell, goal_cell, max_expanded)
    }

    fn query_cell_at(&self, point: DVec3) -> Option<Cell> {
        if !point.is_finite() {
            return None;
        }
        let cs = f64::from(self.settings.cell_size);
        let x = (point.x - self.settings.origin.x) / cs;
        let z = (point.z - self.settings.origin.y) / cs;
        if !x.is_finite()
            || !z.is_finite()
            || x < 0.0
            || z < 0.0
            || x >= self.settings.width as f64
            || z >= self.settings.depth as f64
        {
            return None;
        }
        Some(Cell {
            x: x.floor() as usize,
            y: z.floor() as usize,
        })
    }

    fn cell_center_point(&self, cell: Cell) -> Option<[f64; 3]> {
        let elevation = self.grid.walkable_elevation(cell).ok().flatten()?;
        let center = self.center(cell);
        Some([center.x, f64::from(elevation), center.y])
    }

    fn local_path_query(&self, outcome: GridPathQuery) -> NavPathQuery {
        if outcome.status == NavPathStatus::Invalid {
            return invalid_path_query();
        }
        let mut waypoints = Vec::with_capacity(outcome.cells.len());
        for cell in outcome.cells {
            let Some(position) = self.cell_center_point(cell) else {
                return invalid_path_query();
            };
            waypoints.push(position);
        }
        NavPathQuery {
            status: outcome.status,
            waypoints,
            expanded: outcome.expanded,
        }
    }
}

#[cfg(test)]
mod tests;
