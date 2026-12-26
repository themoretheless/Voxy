//! Unity NavMesh-style read-only spatial query results and bounded heightfield
//! path-status queries.
//!
//! Result types use plain `f64` world-space coordinates so the sampled
//! heightfield grid (`SceneNavigationGrid`) and the convex polygon mesh
//! (`SceneNavMesh`) share one vocabulary. Queries never mutate navigation
//! state, never read scene state, and are deterministic: ties are broken by
//! element index in the order documented on each API.
//!
//! The grid query methods that need world-space origin/cell size live on
//! `SceneNavigationGrid` in `voxy_gameplay`; this module provides the shared
//! result types, the single-step traversal predicate and the cell-space
//! `HeightfieldNavGrid::path_status` search used by that wrapper.

use crate::{Cell, HeightfieldNavGrid, QueueEntry};
use std::collections::BinaryHeap;

/// Inclusive cap applied to `max_expanded` by navigation path-status queries.
///
/// Payloads are bounded by the grid cell count / mesh polygon count as well;
/// this cap keeps pathological repeated expansions deterministic and bounded
/// when callers pass a very large budget.
pub const MAX_NAV_QUERY_EXPANSIONS: usize = 4096;

/// Nearest walkable surface point returned by `sample_position`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavSample {
    /// Nearest walkable point in world space.
    pub position: [f64; 3],
    /// Unit surface normal. Heightfield samples always report `[0, 1, 0]`;
    /// polygon samples report the winding normal oriented upward when its `Y`
    /// component is negative, so horizontal floors always report `+Y`.
    pub normal: [f64; 3],
    /// 3D Euclidean distance from the query point to `position`.
    pub distance: f64,
}

/// Result of a straight walkability raycast (`raycast`).
///
/// `hit == true` means the segment is obstructed: `point` is the first
/// obstruction point, `distance` its 3D distance from the ray start and
/// `normal` an outward obstruction normal (zero when the start itself is not
/// on walkable geometry). `hit == false` means the whole segment is walkable:
/// `point` equals the target, `distance` is the full segment length and
/// `normal` is zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavRaycastHit {
    pub hit: bool,
    pub point: [f64; 3],
    pub normal: [f64; 3],
    pub distance: f64,
}

/// Nearest boundary point of a walkable region returned by `find_closest_edge`.
///
/// `normal` is the outward boundary normal (pointing away from the walkable
/// region; horizontal for sampled-grid edges) and `distance` is the 3D
/// distance from the query point to `point`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavClosestEdge {
    pub point: [f64; 3],
    pub normal: [f64; 3],
    pub distance: f64,
}

/// Outcome of a bounded path-status query.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NavPathStatus {
    /// A complete start-to-goal path was found within the expansion budget.
    Complete,
    /// The start is valid and a path was found, but the goal was not reached:
    /// the goal is unreachable or the expansion budget ran out. Waypoints end
    /// at the reachable point closest to the goal (deterministically chosen).
    Partial,
    /// The query is invalid: non-finite input, out-of-range/blocked start or
    /// goal, or malformed cost/mask arguments. Waypoints are empty.
    Invalid,
}

/// World-space result of `path_status`: status, waypoints and budget usage.
///
/// `waypoints` includes the requested start point; it ends at the goal for
/// [`NavPathStatus::Complete`] or at the selected reachable endpoint for
/// [`NavPathStatus::Partial`]. `expanded` is the number of search expansions
/// performed (never above the effective budget); it is `0` for
/// [`NavPathStatus::Invalid`].
#[derive(Clone, Debug, PartialEq)]
pub struct NavPathQuery {
    pub status: NavPathStatus,
    pub waypoints: Vec<[f64; 3]>,
    pub expanded: usize,
}

/// Cell-space outcome of [`HeightfieldNavGrid::path_status`].
///
/// `cells` follows the same path convention as `GridPath` for complete paths;
/// for partial paths it ends at the reachable cell selected by the bounded
/// search. Use `SceneNavigationGrid::path_status` for world-space waypoints.
#[derive(Clone, Debug, PartialEq)]
pub struct GridPathQuery {
    pub status: NavPathStatus,
    pub cells: Vec<Cell>,
    pub expanded: usize,
}

impl HeightfieldNavGrid {
    /// Whether one grid step from `from` to `to` is legal under the same rules
    /// as `find_path_3d`: both cells must be standable, step height and slope
    /// must be within the configured limits, and diagonal steps additionally
    /// require both orthogonal neighbours to be legal from `from`.
    ///
    /// Returns `false` for out-of-range cells and non-adjacent inputs (Chebyshev
    /// distance above one). A same-cell query reports whether the cell is
    /// standable.
    #[must_use]
    pub fn step_between(&self, from: Cell, to: Cell) -> bool {
        let (Ok(from_idx), Ok(to_idx)) = (self.index(from), self.index(to)) else {
            return false;
        };
        let dx = from.x.abs_diff(to.x);
        let dy = from.y.abs_diff(to.y);
        if dx > 1 || dy > 1 || !self.can_step(from_idx, to_idx) {
            return false;
        }
        if dx == 1 && dy == 1 {
            let ortho_x = Cell { x: to.x, y: from.y };
            let ortho_y = Cell { x: from.x, y: to.y };
            let (Ok(ortho_x), Ok(ortho_y)) = (self.index(ortho_x), self.index(ortho_y)) else {
                return false;
            };
            self.can_step(from_idx, ortho_x) && self.can_step(from_idx, ortho_y)
        } else {
            true
        }
    }

    /// Bounded path-status query over the heightfield graph in cell space.
    ///
    /// * [`NavPathStatus::Invalid`]: `start` or `goal` is out of range or not
    ///   standable (blocked, low headroom); `cells` is empty and `expanded` is
    ///   `0`.
    /// * [`NavPathStatus::Complete`]: the goal was popped within
    ///   `max_expanded.min(MAX_NAV_QUERY_EXPANSIONS)` expansions. `cells` is
    ///   the same route `find_path_3d` returns for the same budget and
    ///   `expanded` is its expansion count.
    /// * [`NavPathStatus::Partial`]: the start is valid and walkable but the
    ///   goal was not reached before the budget ran out or the reachable
    ///   component was exhausted. `cells` is a valid route from `start` to the
    ///   popped reachable cell whose centre elevation point is closest
    ///   (3D Euclidean) to the goal cell's centre elevation point; ties prefer
    ///   the lower path cost and then the lower row-major cell index. With a
    ///   zero budget and `start != goal`, `cells == [start]`.
    ///
    /// `expanded` counts popped non-goal cells, exactly like `GridPath.expanded`
    /// for complete routes. The search is otherwise identical to
    /// `find_path_3d` (same cost multipliers, off-mesh links, diagonal corner
    /// rule, deterministic queue tie-breaking), so legacy pathfinding is
    /// untouched.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "bounded A* copy mirrors find_path_3d while tracking the deterministic partial endpoint"
    )]
    pub fn path_status(&self, start: Cell, goal: Cell, max_expanded: usize) -> GridPathQuery {
        let invalid = GridPathQuery {
            status: NavPathStatus::Invalid,
            cells: Vec::new(),
            expanded: 0,
        };
        let (Ok(start_idx), Ok(goal_idx)) = (self.index(start), self.index(goal)) else {
            return invalid;
        };
        if !self.is_standable(start_idx) || !self.is_standable(goal_idx) {
            return invalid;
        }
        let max_expanded = max_expanded.min(MAX_NAV_QUERY_EXPANSIONS);
        if start_idx == goal_idx {
            return GridPathQuery {
                status: NavPathStatus::Complete,
                cells: vec![start],
                expanded: 0,
            };
        }
        let min_cost = self
            .cost_multipliers
            .iter()
            .copied()
            .fold(f32::INFINITY, f32::min);
        let mut dist = vec![f32::INFINITY; self.blocked.len()];
        let mut parents = vec![usize::MAX; self.blocked.len()];
        let mut queue = BinaryHeap::new();
        dist[start_idx] = 0.0;
        parents[start_idx] = start_idx;
        queue.push(QueueEntry {
            estimated: self.heuristic(start, goal, start) * min_cost,
            cost: 0.0,
            index: start_idx,
        });
        let mut expanded = 0_usize;
        let mut best: Option<(f64, f32, usize)> = None;
        while let Some(entry) = queue.pop() {
            if entry.cost > dist[entry.index] + 1e-5 {
                continue;
            }
            if entry.index == goal_idx {
                return GridPathQuery {
                    status: NavPathStatus::Complete,
                    cells: self.reconstruct(&parents, start_idx, goal_idx),
                    expanded,
                };
            }
            let score = self.goal_distance_sq(entry.index, goal_idx);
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
                    return invalid;
                };
                return GridPathQuery {
                    status: NavPathStatus::Partial,
                    cells: self.reconstruct(&parents, start_idx, best_index),
                    expanded,
                };
            }
            expanded += 1;
            let current = self.cell(entry.index);
            self.relax_links(
                current,
                entry.cost,
                &mut dist,
                &mut parents,
                &mut queue,
                goal,
                min_cost,
            );
            let directions = [
                (-1_i32, 0_i32, 1.0_f32),
                (1, 0, 1.0),
                (0, -1, 1.0),
                (0, 1, 1.0),
                (-1, -1, std::f32::consts::SQRT_2),
                (-1, 1, std::f32::consts::SQRT_2),
                (1, -1, std::f32::consts::SQRT_2),
                (1, 1, std::f32::consts::SQRT_2),
            ];
            for (dx, dy, step) in directions {
                let nx = current.x as i32 + dx;
                let ny = current.y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= self.width as i32 || ny >= self.height as i32 {
                    continue;
                }
                let next = Cell {
                    x: nx as usize,
                    y: ny as usize,
                };
                let next_idx = next.y * self.width + next.x;
                if !self.can_step(entry.index, next_idx) {
                    continue;
                }
                if dx != 0 && dy != 0 {
                    let ortho_x = current.y * self.width + next.x;
                    let ortho_y = next.y * self.width + current.x;
                    if !self.can_step(entry.index, ortho_x) || !self.can_step(entry.index, ortho_y)
                    {
                        continue;
                    }
                }
                let cost = entry.cost + step * self.cost_multipliers[next_idx];
                if cost + 1e-5 < dist[next_idx] {
                    dist[next_idx] = cost;
                    parents[next_idx] = entry.index;
                    queue.push(QueueEntry {
                        estimated: cost + self.heuristic(next, goal, start) * min_cost,
                        cost,
                        index: next_idx,
                    });
                }
            }
        }
        let Some((_, _, best_index)) = best else {
            return invalid;
        };
        GridPathQuery {
            status: NavPathStatus::Partial,
            cells: self.reconstruct(&parents, start_idx, best_index),
            expanded,
        }
    }

    /// Squared 3D distance between the centre elevation points of two cells
    /// (grid-local metres). Used only as the deterministic partial-goal score.
    fn goal_distance_sq(&self, index: usize, goal_index: usize) -> f64 {
        let cell = self.cell(index);
        let goal = self.cell(goal_index);
        let scale = f64::from(self.cell_size);
        let dx = (cell.x as f64 - goal.x as f64) * scale;
        let dz = (cell.y as f64 - goal.y as f64) * scale;
        let dy = f64::from(self.elevations[index]) - f64::from(self.elevations[goal_index]);
        dx * dx + dy * dy + dz * dz
    }
}

#[cfg(test)]
mod tests;
