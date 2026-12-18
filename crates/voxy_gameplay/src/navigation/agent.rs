//! Unity NavMeshAgent-like movement profile for waypoint followers.
//!
//! [`NavAgentElement`] (schema `game.nav-agent.v1`) is an opt-in per-owner
//! movement profile for a [`NavigationFollower`](super::NavigationFollower).
//! An effectively active component must share its owner with a `CharacterBody`
//! and an [`NpcDestination`]; inactive nodes are field-validated but ignored by
//! the owner requirement and the active-agent budget. Authoring validation
//! ([`validate_navigation_metadata`](super::validate_navigation_metadata)),
//! route preparation and dynamic refresh enforce that contract;
//! [`SceneNavigationGrid::follower`](super::SceneNavigationGrid::follower) and
//! the stepping loop require a valid descriptor and the existing active
//! `CharacterBody`, as the legacy follower API does not require a destination
//! on the owner.
//!
//! Owners without the component keep the exact legacy waypoint follower: one
//! `CharacterBody::speed * dt` step toward the current waypoint per tick. With
//! the component the follower keeps a per-follower speed state and moves as
//! follows:
//!
//! - `speed` is the maximum planar speed in m/s and replaces
//!   `CharacterBody::speed` for the follower's displacement budget. The
//!   explicit follower displacement is applied by the character solver after
//!   input/gravity and is not clamped by `CharacterBody::speed`; an active
//!   [`NpcRoute`](super::NpcRoute) on the same owner still applies its own
//!   `CharacterBody::speed` steering in the same tick, so do not combine the
//!   two route followers on one owner.
//! - `acceleration` (m/s^2) bounds each tick's speed change to
//!   `acceleration * dt`. Zero means instantaneous speed changes, which is
//!   what the legacy follower does every tick.
//! - `stopping_distance` is the final-goal stop radius in metres. The follower
//!   advances to the nearest point at least this far from the goal and then
//!   finishes; intermediate waypoints are still reached exactly (movement is
//!   clamped to the remaining distance, so it never overshoots a waypoint).
//! - `auto_braking` enables a `sqrt(2 * acceleration * remaining)` speed limit
//!   on the final approach. With it disabled the follower keeps its current
//!   speed until the stopping point is reached and stops there. Braking needs
//!   a positive `acceleration`; with zero acceleration `auto_braking` has no
//!   effect because speeds change instantaneously.
//! - `angular_speed` (degrees per second) turns the owner about the world
//!   `+Y` axis so its local `-Z` forward axis (the engine camera/glTF
//!   convention) faces the tick's movement direction. The turn is limited to
//!   `angular_speed * dt` per tick and is applied as a character-solver
//!   angular displacement (it is collision-swept like any other character
//!   motion). Zero disables facing. An active `AngularMotion` on the same
//!   owner keeps ownership of rotation and `angular_speed` is ignored.
//! - `auto_repath` (default true) gates dynamic route replacement in
//!   [`NavigationRuntime`](super::NavigationRuntime). While it is false an
//!   existing route is kept byte-for-byte (with its follower cursor and speed
//!   state) across environment-only changes — static colliders, voxel cells,
//!   navigation obstacles, links, areas and bounds — and the same destination
//!   is not replanned. The first route is still planned, and an explicit
//!   destination change (goal, region, settings, area filter) still replans.
//!   `auto_repath` is part of the navigation fingerprint, so toggling it
//!   triggers a rebuilding refresh: `true` restores the normal
//!   suffix-preserving replan, while `false` freezes the current route.
//! - `avoidance_mode` selects `positional` (default; legacy per-tick pairwise
//!   separation, see [`separation_displacements`]) or `velocity_obstacle`
//!   (sampled ORCA/RVO-like velocity planning; see [`NavAvoidanceMode`] and
//!   `voxy_navigation::avoidance`). `avoidance_time_horizon` (0.5..=10 s,
//!   default 2), `avoidance_strength` (0..=1, default 1) and
//!   `neighbor_distance` (0.5..=32 m, default 4) configure the velocity
//!   planner and are ignored by `positional`. `avoidance_radius` and
//!   `avoidance_priority` drive both modes; `avoidance_radius` is a runtime
//!   separation radius only (no grid inflation or route-cost change).
//!
//! Velocity avoidance is a bounded one-tick local planner: the preferred
//! velocity comes from the acceleration/stopping/auto-braking aware waypoint
//! plan, up to 31 planar candidates no faster than it are scored for
//! time-to-collision within the horizon against neighbours at their last
//! accepted velocity. Smaller `avoidance_priority` numbers have higher
//! priority and are never yielded to; equal priorities use `followers` slice
//! order as a tie-break (the earlier follower holds its course). The chosen
//! velocity is integrated through the normal character fixed step and facing.
//! Walls are not modelled beyond waypoints and non-follower characters are
//! ignored. Positional avoidance keeps the legacy separation between predicted
//! tick centres (summed in slice order and capped to `speed * dt`); when modes
//! are mixed, positional followers keep that correction while velocity-obstacle
//! followers ignore it. Dense equal-priority crowds can still stall.
//!
//! Movement parameters do not change route cost, so they are intentionally
//! absent from [`NavigationFingerprint`](super::NavigationFingerprint):
//! changing a speed, acceleration or avoidance field never triggers a replan.
//! `auto_repath` is the sole agent field in the fingerprint because it gates
//! whether a refresh may replace the route.
//! At most [`MAX_NAV_AGENTS`] effectively active components are accepted per
//! scene. Malformed descriptors are rejected by
//! [`validate_navigation_metadata`](super::validate_navigation_metadata),
//! which also checks the same-owner requirement for active components.

use super::velocity_avoidance::{
    DEFAULT_NAV_AGENT_AVOIDANCE_STRENGTH, DEFAULT_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
    DEFAULT_NAV_AGENT_NEIGHBOR_DISTANCE, MAX_NAV_AGENT_AVOIDANCE_STRENGTH,
    MAX_NAV_AGENT_AVOIDANCE_TIME_HORIZON, MAX_NAV_AGENT_NEIGHBOR_DISTANCE,
    MIN_NAV_AGENT_AVOIDANCE_STRENGTH, MIN_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
    MIN_NAV_AGENT_NEIGHBOR_DISTANCE, NavAvoidanceMode,
};
use super::{NpcDestination, SceneNavigationError};
use crate::{CharacterBody, PhysicsError};
use glam::{DQuat, DVec2, DVec3};
use voxy_scene::SceneGraph;

/// Maximum number of effectively active [`NavAgentElement`] components per scene.
///
/// Inactive components are still field-validated but do not consume this budget.
pub const MAX_NAV_AGENTS: usize = 32;
/// Inclusive minimum agent `speed` in metres per second.
pub const MIN_NAV_AGENT_SPEED: f32 = 0.1;
/// Inclusive maximum agent `speed` in metres per second.
pub const MAX_NAV_AGENT_SPEED: f32 = 100.0;
/// Inclusive maximum agent `acceleration` in metres per second squared.
pub const MAX_NAV_AGENT_ACCELERATION: f32 = 1000.0;
/// Inclusive maximum agent `angular_speed` in degrees per second.
pub const MAX_NAV_AGENT_ANGULAR_SPEED: f32 = 3600.0;
/// Inclusive maximum final-goal `stopping_distance` in metres.
pub const MAX_NAV_AGENT_STOPPING_DISTANCE: f32 = 100.0;
/// Inclusive maximum `avoidance_priority`; lower numbers have higher priority.
pub const MAX_NAV_AGENT_AVOIDANCE_PRIORITY: u16 = 256;
/// Inclusive minimum `avoidance_radius` in metres.
pub const MIN_NAV_AGENT_AVOIDANCE_RADIUS: f32 = 0.1;
/// Inclusive maximum `avoidance_radius` in metres.
pub const MAX_NAV_AGENT_AVOIDANCE_RADIUS: f32 = 20.0;

/// Tangential share of a pairwise separation step. Keeps approaching agents
/// from stalling head-on while the radial term restores the combined radius.
const AVOIDANCE_LATERAL: f64 = 0.5;

/// Unity-style movement profile for one character waypoint follower.
///
/// All fields are optional in JSON (`#[serde(default)]`) and default to the
/// Unity NavMeshAgent-like values returned by [`Default`]; unknown fields are
/// rejected. Every field is finite and bounded, see [`Self::valid`].
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NavAgentElement {
    /// Maximum planar speed in m/s (`0.1..=100`, default 3.5).
    pub speed: f32,
    /// Maximum acceleration/deceleration in m/s^2 (`0..=1000`, default 8).
    ///
    /// Zero means instantaneous speed changes (legacy-like).
    pub acceleration: f32,
    /// Maximum yaw turn rate in degrees per second (`0..=3600`, default 120).
    ///
    /// Zero disables facing toward the movement direction.
    pub angular_speed: f32,
    /// Final-goal stop radius in metres (`0..=100`, default 0).
    pub stopping_distance: f32,
    /// Brake automatically on the final approach (`default true`).
    pub auto_braking: bool,
    /// Automatically replace the route when navigation content changes
    /// (`default true`). `false` keeps the current route, cursor and agent
    /// speed state across environment-only refreshes; see the module docs.
    pub auto_repath: bool,
    /// Avoidance priority (`0..=256`, default 50); smaller numbers have
    /// higher priority (Unity convention), so larger numbers yield more.
    pub avoidance_priority: u16,
    /// Avoidance radius in metres (`0.1..=20`, default 0.5). Two agents
    /// separate once their planar centres are within the sum of their radii.
    pub avoidance_radius: f32,
    /// Local avoidance algorithm (`default positional`).
    ///
    /// `positional` keeps the legacy per-tick separation; `velocity_obstacle`
    /// enables sampled velocity-obstacle planning using the three fields
    /// below.
    pub avoidance_mode: NavAvoidanceMode,
    /// Velocity-obstacle look-ahead in seconds (`0.5..=10`, default 2).
    ///
    /// Ignored by positional avoidance. Zero is rejected by [`Self::valid`].
    pub avoidance_time_horizon: f32,
    /// Velocity-obstacle blend in `0..=1` (default 1).
    ///
    /// `0` disables velocity-obstacle avoidance (the preferred velocity is
    /// kept); `1` fully applies the selected collision-avoiding velocity.
    /// Ignored by positional avoidance.
    pub avoidance_strength: f32,
    /// Velocity-obstacle neighbour search radius in metres (`0.5..=32`,
    /// default 4). Ignored by positional avoidance.
    pub neighbor_distance: f32,
}

impl Default for NavAgentElement {
    fn default() -> Self {
        Self {
            speed: 3.5,
            acceleration: 8.0,
            angular_speed: 120.0,
            stopping_distance: 0.0,
            auto_braking: true,
            auto_repath: true,
            avoidance_priority: 50,
            avoidance_radius: 0.5,
            avoidance_mode: NavAvoidanceMode::Positional,
            avoidance_time_horizon: DEFAULT_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
            avoidance_strength: DEFAULT_NAV_AGENT_AVOIDANCE_STRENGTH,
            neighbor_distance: DEFAULT_NAV_AGENT_NEIGHBOR_DISTANCE,
        }
    }
}

impl NavAgentElement {
    /// Validates the finite bounded field ranges accepted by the schema.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.speed.is_finite()
            && (MIN_NAV_AGENT_SPEED..=MAX_NAV_AGENT_SPEED).contains(&self.speed)
            && self.acceleration.is_finite()
            && (0.0..=MAX_NAV_AGENT_ACCELERATION).contains(&self.acceleration)
            && self.angular_speed.is_finite()
            && (0.0..=MAX_NAV_AGENT_ANGULAR_SPEED).contains(&self.angular_speed)
            && self.stopping_distance.is_finite()
            && (0.0..=MAX_NAV_AGENT_STOPPING_DISTANCE).contains(&self.stopping_distance)
            && self.avoidance_priority <= MAX_NAV_AGENT_AVOIDANCE_PRIORITY
            && self.avoidance_radius.is_finite()
            && (MIN_NAV_AGENT_AVOIDANCE_RADIUS..=MAX_NAV_AGENT_AVOIDANCE_RADIUS)
                .contains(&self.avoidance_radius)
            && self.avoidance_time_horizon.is_finite()
            && (MIN_NAV_AGENT_AVOIDANCE_TIME_HORIZON..=MAX_NAV_AGENT_AVOIDANCE_TIME_HORIZON)
                .contains(&self.avoidance_time_horizon)
            && self.avoidance_strength.is_finite()
            && (MIN_NAV_AGENT_AVOIDANCE_STRENGTH..=MAX_NAV_AGENT_AVOIDANCE_STRENGTH)
                .contains(&self.avoidance_strength)
            && self.neighbor_distance.is_finite()
            && (MIN_NAV_AGENT_NEIGHBOR_DISTANCE..=MAX_NAV_AGENT_NEIGHBOR_DISTANCE)
                .contains(&self.neighbor_distance)
    }
}

/// Validates every authored agent descriptor, including inactive nodes.
///
/// Rejects malformed field ranges, scenes with more than [`MAX_NAV_AGENTS`]
/// effectively active components, and effectively active agents whose owner
/// lacks a `CharacterBody` or an [`NpcDestination`] on the same node.
pub(super) fn validate_descriptors(scene: &SceneGraph) -> Result<(), SceneNavigationError> {
    let mut active = 0_usize;
    for (node, agent) in scene.components::<NavAgentElement>() {
        if !agent.valid() {
            return Err(SceneNavigationError::AuthoredNavAgent);
        }
        if !scene
            .active_in_hierarchy(node)
            .map_err(PhysicsError::from)?
        {
            continue;
        }
        active = active.saturating_add(1);
        if active > MAX_NAV_AGENTS {
            return Err(SceneNavigationError::AuthoredNavAgent);
        }
        let has_body = scene
            .component::<CharacterBody>(node)
            .map_err(PhysicsError::from)?
            .is_some();
        let has_destination = scene
            .component::<NpcDestination>(node)
            .map_err(PhysicsError::from)?
            .is_some();
        if !has_body || !has_destination {
            return Err(SceneNavigationError::NavAgentOwner);
        }
    }
    Ok(())
}

/// Per-follower runtime state owned by a [`NavigationFollower`](super::NavigationFollower).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FollowerAgentState {
    /// Acceleration-ramped scalar speed state along the route (m/s).
    pub(super) speed: f64,
    /// Planar velocity accepted over the last tick (m/s), including avoidance.
    pub(super) velocity: [f64; 2],
}

/// Result of planning one agent follower's waypoint step before avoidance.
pub(super) struct AgentStep {
    /// Cursor index that was targeted this tick (`waypoints.len()` if arrived).
    pub(super) next: usize,
    /// Planar displacement toward the active waypoint, or `None` when finished.
    pub(super) displacement: Option<DVec3>,
    /// Speed state after the acceleration/deceleration update.
    pub(super) state: FollowerAgentState,
}

/// Plans one acceleration-limited, braking-aware waypoint step.
///
/// The returned displacement points exactly at the current waypoint and is
/// clamped to the remaining distance so it cannot overshoot. When the final
/// waypoint is already within `stopping_distance` the follower is reported as
/// finished with zero state.
pub(super) fn plan_agent_step(
    position: DVec3,
    waypoints: &[DVec3],
    next: usize,
    tolerance: f64,
    agent: &NavAgentElement,
    state: FollowerAgentState,
    dt: f64,
) -> AgentStep {
    let finished = AgentStep {
        next: waypoints.len(),
        displacement: None,
        state: FollowerAgentState::default(),
    };
    let Some(&target) = waypoints.get(next) else {
        return finished;
    };
    let delta = super::planar_delta(target, position);
    let distance = delta.length();
    let final_waypoint = next + 1 == waypoints.len();
    let stopping = if final_waypoint {
        f64::from(agent.stopping_distance)
    } else {
        0.0
    };
    if final_waypoint && distance <= stopping + tolerance {
        return finished;
    }
    let remaining = (distance - stopping).max(0.0);
    let acceleration = f64::from(agent.acceleration);
    let mut desired = f64::from(agent.speed);
    if final_waypoint && agent.auto_braking && acceleration > 0.0 {
        desired = desired.min((2.0 * acceleration * remaining).sqrt());
    }
    let speed = advance_speed(state.speed, desired, acceleration, dt);
    let travel = (speed * dt).min(remaining);
    AgentStep {
        next,
        displacement: Some(delta.clamp_length_max(travel)),
        state: FollowerAgentState {
            speed,
            velocity: state.velocity,
        },
    }
}

/// Advances a scalar speed toward `desired`, changing it by at most
/// `acceleration * dt` per tick. Zero acceleration switches instantly.
pub(super) fn advance_speed(current: f64, desired: f64, acceleration: f64, dt: f64) -> f64 {
    if acceleration <= 0.0 {
        return desired;
    }
    let change = acceleration * dt;
    if current < desired {
        (current + change).min(desired)
    } else {
        (current - change).max(desired)
    }
}

/// One follower's planar position and avoidance parameters for a single tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AvoidanceSample {
    /// Predicted planar centre after this tick's waypoint displacement.
    pub(super) position: [f64; 2],
    /// `avoidance_priority`; smaller numbers have higher priority.
    pub(super) priority: u16,
    /// `avoidance_radius`; pairs separate within the sum of two radii.
    pub(super) radius: f64,
}

/// Share of a pairwise correction taken by `priority` against `other`.
///
/// Numeric priority follows Unity: smaller numbers have higher priority, so a
/// larger numeric priority yields a larger share (and the highest priority
/// agent yields nothing). Equal priorities split the correction evenly.
fn yield_share(priority: u16, other: u16) -> f64 {
    let total = u32::from(priority) + u32::from(other);
    if total == 0 {
        0.5
    } else {
        f64::from(priority) / f64::from(total)
    }
}

/// Computes deterministic pairwise separation displacements for `samples`.
///
/// Two samples whose predicted planar centres are within the sum of their
/// `radius` values receive opposite displacements with total length equal to
/// the overlap (`radius_a + radius_b - distance`). Each sample's share is
/// `priority / (priority + other priority)`, so lower-priority (larger number)
/// agents yield more and the highest-priority agent yields nothing; equal
/// priorities split the overlap evenly. A fixed tangential component
/// (`AVOIDANCE_LATERAL` of the radial share, on opposite sides for the pair)
/// makes head-on agents slide past each other instead of stalling; coincident
/// centres use a fixed `+X`/`+Z` tie-break. Samples are summed in slice order,
/// which is the deterministic ordering used by the caller. Results are finite
/// and are capped by the caller to the agent's `speed * dt` travel budget.
#[must_use]
pub(super) fn separation_displacements(samples: &[AvoidanceSample]) -> Vec<[f64; 2]> {
    let mut displacements = vec![[0.0; 2]; samples.len()];
    for index in 0..samples.len() {
        let first = &samples[index];
        for second_index in (index + 1)..samples.len() {
            let second = &samples[second_index];
            let combined = first.radius + second.radius;
            let dx = first.position[0] - second.position[0];
            let dz = first.position[1] - second.position[1];
            let distance_squared = dx * dx + dz * dz;
            if !combined.is_finite()
                || combined <= 0.0
                || !distance_squared.is_finite()
                || distance_squared >= combined * combined
            {
                continue;
            }
            let distance = distance_squared.sqrt();
            let (rx, rz) = if distance > 1e-9 {
                (dx / distance, dz / distance)
            } else {
                (1.0, 0.0)
            };
            let overlap = combined - distance;
            let first_share = yield_share(first.priority, second.priority);
            let second_share = 1.0 - first_share;
            // Rotate the radial direction by 90 degrees in the X/Z plane.
            let (tx, tz) = (-rz * AVOIDANCE_LATERAL, rx * AVOIDANCE_LATERAL);
            let (ux, uz) = ((rx + tx) * overlap, (rz + tz) * overlap);
            displacements[index][0] += ux * first_share;
            displacements[index][1] += uz * first_share;
            // The second sample's radial direction is the negation of the
            // first's, so subtracting `u` also negates its tangent share.
            displacements[second_index][0] -= ux * second_share;
            displacements[second_index][1] -= uz * second_share;
        }
    }
    displacements
}

/// Body-local angular displacement (radians) to turn toward `direction`.
///
/// Uses the engine's local `-Z` forward convention and turns about world `+Y`.
/// The turn magnitude is limited to `angular_speed` degrees per second times
/// `dt`. Returns zero for already-aligned, degenerate or non-finite input.
pub(super) fn facing_angular_displacement(
    orientation: DQuat,
    direction: DVec2,
    angular_speed: f32,
    dt: f64,
) -> DVec3 {
    let angular_speed = f64::from(angular_speed);
    if !angular_speed.is_finite() || angular_speed <= 0.0 || !dt.is_finite() || dt <= 0.0 {
        return DVec3::ZERO;
    }
    let direction_length = direction.length();
    if !direction_length.is_finite() || direction_length <= 1e-9 {
        return DVec3::ZERO;
    }
    let forward = orientation * DVec3::NEG_Z;
    let forward_length = forward.x.hypot(forward.z);
    if !forward_length.is_finite() || forward_length <= 1e-9 {
        return DVec3::ZERO;
    }
    let (fx, fz) = (forward.x / forward_length, forward.z / forward_length);
    let (dx, dz) = (
        direction.x / direction_length,
        direction.y / direction_length,
    );
    // Rotation about +Y maps (fx, fz) to (fx cos + fz sin, -fx sin + fz cos).
    let sine = fz * dx - fx * dz;
    let cosine = fx * dx + fz * dz;
    let max_turn = angular_speed.to_radians() * dt;
    let angle = sine.atan2(cosine).clamp(-max_turn, max_turn);
    if !angle.is_finite() || angle == 0.0 {
        return DVec3::ZERO;
    }
    (orientation.conjugate() * DVec3::Y) * angle
}

#[cfg(test)]
mod tests {
    use super::super::{
        NavigationFollower, SceneNavigationGrid, SceneNavigationSettings,
        step_navigation_followers, validate_navigation_metadata,
    };
    use super::*;
    use crate::{BoxCollider, CharacterBody, CharacterPhysics, SupportQueryBudget};
    use glam::Vec3;
    use voxy_navigation::Cell;
    use voxy_scene::{NodeId, Transform};

    const DT: f64 = 1.0 / 60.0;

    fn destination(cells: usize, goal: [f64; 2]) -> NpcDestination {
        NpcDestination {
            origin: [0.0, 0.0],
            cells: [cells, 1],
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
            goal,
            group: None,
            area_filter: None,
            cost_overrides: Default::default(),
        }
    }

    fn line_scene(cells: usize) -> Result<(SceneGraph, NodeId), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(64);
        let floor = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(cells as f32 / 2.0, -0.25, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            floor,
            BoxCollider {
                half_extents: [cells as f32 / 2.0, 0.25, 0.5],
            },
        )?;
        let owner = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 0.6,
                ..Default::default()
            },
        )?;
        scene.insert_component(owner, destination(cells, [cells as f64 - 0.5, 0.5]))?;
        Ok((scene, owner))
    }

    fn line_grid(
        scene: &SceneGraph,
        cells: usize,
    ) -> Result<SceneNavigationGrid, Box<dyn std::error::Error>> {
        let settings = SceneNavigationSettings {
            origin: DVec2::ZERO,
            width: cells,
            depth: 1,
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
        };
        let mut budget = SupportQueryBudget::new(8192)?;
        Ok(SceneNavigationGrid::build(
            scene,
            settings,
            64,
            32,
            &mut budget,
        )?)
    }

    fn add_second_owner(
        scene: &mut SceneGraph,
        cells: usize,
        x: f32,
        goal: [f64; 2],
    ) -> Result<NodeId, Box<dyn std::error::Error>> {
        let owner = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(x, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 0.6,
                ..Default::default()
            },
        )?;
        scene.insert_component(owner, destination(cells, goal))?;
        Ok(owner)
    }

    fn grid_follower(
        grid: &SceneNavigationGrid,
        scene: &SceneGraph,
        owner: NodeId,
        start: Cell,
        goal: Cell,
    ) -> Result<NavigationFollower, Box<dyn std::error::Error>> {
        Ok(grid.follower(scene, owner, start, goal, 64)?)
    }

    #[test]
    fn defaults_and_bounds_are_finite_and_validated() {
        let default = NavAgentElement::default();
        assert!(default.valid());
        assert_eq!(default.speed, 3.5);
        assert_eq!(default.acceleration, 8.0);
        assert_eq!(default.angular_speed, 120.0);
        assert_eq!(default.stopping_distance, 0.0);
        assert!(default.auto_braking);
        assert!(default.auto_repath);
        assert_eq!(default.avoidance_priority, 50);
        assert_eq!(default.avoidance_radius, 0.5);

        let minimum = NavAgentElement {
            speed: MIN_NAV_AGENT_SPEED,
            acceleration: 0.0,
            angular_speed: 0.0,
            stopping_distance: 0.0,
            avoidance_priority: 0,
            avoidance_radius: MIN_NAV_AGENT_AVOIDANCE_RADIUS,
            ..default
        };
        let maximum = NavAgentElement {
            speed: MAX_NAV_AGENT_SPEED,
            acceleration: MAX_NAV_AGENT_ACCELERATION,
            angular_speed: MAX_NAV_AGENT_ANGULAR_SPEED,
            stopping_distance: MAX_NAV_AGENT_STOPPING_DISTANCE,
            avoidance_priority: MAX_NAV_AGENT_AVOIDANCE_PRIORITY,
            avoidance_radius: MAX_NAV_AGENT_AVOIDANCE_RADIUS,
            ..default
        };
        assert!(minimum.valid());
        assert!(maximum.valid());

        for invalid in [
            NavAgentElement {
                speed: 0.0,
                ..default
            },
            NavAgentElement {
                speed: 100.01,
                ..default
            },
            NavAgentElement {
                speed: f32::NAN,
                ..default
            },
            NavAgentElement {
                acceleration: -0.01,
                ..default
            },
            NavAgentElement {
                acceleration: 1000.01,
                ..default
            },
            NavAgentElement {
                acceleration: f32::INFINITY,
                ..default
            },
            NavAgentElement {
                angular_speed: -0.01,
                ..default
            },
            NavAgentElement {
                angular_speed: 3600.01,
                ..default
            },
            NavAgentElement {
                stopping_distance: -0.01,
                ..default
            },
            NavAgentElement {
                stopping_distance: 100.01,
                ..default
            },
            NavAgentElement {
                avoidance_priority: 257,
                ..default
            },
            NavAgentElement {
                avoidance_radius: 0.09,
                ..default
            },
            NavAgentElement {
                avoidance_radius: 20.01,
                ..default
            },
            NavAgentElement {
                avoidance_radius: f32::NAN,
                ..default
            },
        ] {
            assert!(!invalid.valid(), "{invalid:?}");
        }
    }

    #[test]
    fn serde_defaults_partial_fields_roundtrip_and_unknown_fields()
    -> Result<(), Box<dyn std::error::Error>> {
        let default = NavAgentElement::default();
        assert_eq!(
            serde_json::from_value::<NavAgentElement>(serde_json::json!({}))?,
            default
        );
        assert_eq!(
            serde_json::to_value(default)?,
            serde_json::json!({
                "speed": 3.5,
                "acceleration": 8.0,
                "angular_speed": 120.0,
                "stopping_distance": 0.0,
                "auto_braking": true,
                "auto_repath": true,
                "avoidance_priority": 50,
                "avoidance_radius": 0.5,
                "avoidance_mode": "positional",
                "avoidance_time_horizon": 2.0,
                "avoidance_strength": 1.0,
                "neighbor_distance": 4.0
            })
        );
        let partial: NavAgentElement = serde_json::from_value(serde_json::json!({
            "speed": 4.0,
            "acceleration": 2.0,
            "stopping_distance": 1.5,
            "avoidance_priority": 7
        }))?;
        assert_eq!(partial.speed, 4.0);
        assert_eq!(partial.acceleration, 2.0);
        assert_eq!(partial.stopping_distance, 1.5);
        assert_eq!(partial.avoidance_priority, 7);
        assert_eq!(partial.angular_speed, default.angular_speed);
        assert!(partial.auto_braking);
        assert!(partial.auto_repath);
        assert_eq!(partial.avoidance_radius, default.avoidance_radius);

        let encoded = serde_json::to_value(partial)?;
        assert_eq!(encoded["speed"], 4.0);
        assert_eq!(encoded["avoidance_priority"], 7);
        assert_eq!(encoded["auto_braking"], true);
        assert_eq!(serde_json::from_value::<NavAgentElement>(encoded)?, partial);

        assert!(
            serde_json::from_value::<NavAgentElement>(serde_json::json!({"bogus": 1})).is_err()
        );
        assert!(
            serde_json::from_value::<NavAgentElement>(serde_json::json!({"speed": "fast"}))
                .is_err()
        );
        assert!(
            serde_json::from_value::<NavAgentElement>(
                serde_json::json!({"avoidance_priority": -1})
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<NavAgentElement>(
                serde_json::json!({"avoidance_priority": 257})
            )
            .is_ok_and(|agent| !agent.valid())
        );
        Ok(())
    }

    #[test]
    fn metadata_enforces_same_owner_requirements_inactive_and_active_budget()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(64);
        let node = scene.spawn(None, Transform::default())?;
        scene.insert_component(node, NavAgentElement::default())?;
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::NavAgentOwner)
        ));
        scene.insert_component(
            node,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 1.0,
                ..Default::default()
            },
        )?;
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::NavAgentOwner)
        ));
        scene.insert_component(node, destination(2, [1.5, 0.5]))?;
        assert!(validate_navigation_metadata(&scene).is_ok());

        let mut missing_body = SceneGraph::new(16);
        let node = missing_body.spawn(None, Transform::default())?;
        missing_body.insert_component(node, NavAgentElement::default())?;
        missing_body.insert_component(node, destination(2, [1.5, 0.5]))?;
        assert!(matches!(
            validate_navigation_metadata(&missing_body),
            Err(SceneNavigationError::NavAgentOwner)
        ));

        let mut inactive = SceneGraph::new(16);
        let node = inactive.spawn(None, Transform::default())?;
        inactive.insert_component(node, NavAgentElement::default())?;
        inactive.set_active(node, false)?;
        assert!(validate_navigation_metadata(&inactive).is_ok());
        let invalid = NavAgentElement {
            speed: 0.0,
            ..Default::default()
        };
        inactive.insert_component(node, invalid)?;
        assert!(matches!(
            validate_navigation_metadata(&inactive),
            Err(SceneNavigationError::AuthoredNavAgent)
        ));

        let mut budget = SceneGraph::new(128);
        let mut owners = Vec::new();
        for index in 0..=MAX_NAV_AGENTS {
            let node = budget.spawn(
                None,
                Transform {
                    translation: Vec3::new(index as f32, 0.0, 0.0),
                    ..Default::default()
                },
            )?;
            budget.insert_component(
                node,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 1.0,
                    ..Default::default()
                },
            )?;
            budget.insert_component(node, destination(2, [1.5, 0.5]))?;
            budget.insert_component(node, NavAgentElement::default())?;
            owners.push(node);
        }
        assert!(matches!(
            validate_navigation_metadata(&budget),
            Err(SceneNavigationError::AuthoredNavAgent)
        ));
        budget.set_active(owners[MAX_NAV_AGENTS], false)?;
        assert!(validate_navigation_metadata(&budget).is_ok());
        // Inactive agents do not need the owner requirements.
        budget.remove_component::<CharacterBody>(owners[MAX_NAV_AGENTS])?;
        budget.remove_component::<NpcDestination>(owners[MAX_NAV_AGENTS])?;
        assert!(validate_navigation_metadata(&budget).is_ok());
        // Re-activating without restocking to the budget exposes the owner error.
        budget.remove_component::<NavAgentElement>(owners[0])?;
        budget.set_active(owners[MAX_NAV_AGENTS], true)?;
        assert!(matches!(
            validate_navigation_metadata(&budget),
            Err(SceneNavigationError::NavAgentOwner)
        ));
        budget.insert_component(
            owners[MAX_NAV_AGENTS],
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 1.0,
                ..Default::default()
            },
        )?;
        budget.insert_component(owners[MAX_NAV_AGENTS], destination(2, [1.5, 0.5]))?;
        assert!(validate_navigation_metadata(&budget).is_ok());
        Ok(())
    }

    #[test]
    fn route_preparation_and_dynamic_refresh_reject_invalid_agent_configuration()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut scene, owner) = line_scene(4)?;
        scene.insert_component(owner, NavAgentElement::default())?;
        let mut budget = SupportQueryBudget::new(8192)?;
        assert_eq!(
            super::super::prepare_npc_routes(&scene, 16, &mut budget)?.len(),
            1
        );

        scene.remove_component::<NpcDestination>(owner)?;
        let mut budget = SupportQueryBudget::new(8192)?;
        assert!(matches!(
            super::super::prepare_npc_routes(&scene, 16, &mut budget),
            Err(SceneNavigationError::NavAgentOwner)
        ));
        let mut budget = SupportQueryBudget::new(8192)?;
        assert!(matches!(
            super::super::dynamic::NavigationRuntime::from_scene(&scene, |_| None, &mut budget),
            Err(super::super::dynamic::NavigationRuntimeError::Scene(
                SceneNavigationError::NavAgentOwner
            ))
        ));

        scene.insert_component(owner, destination(4, [3.5, 0.5]))?;
        scene.insert_component(
            owner,
            NavAgentElement {
                speed: 0.0,
                ..Default::default()
            },
        )?;
        let mut budget = SupportQueryBudget::new(8192)?;
        assert!(matches!(
            super::super::prepare_npc_routes(&scene, 16, &mut budget),
            Err(SceneNavigationError::AuthoredNavAgent)
        ));
        let mut budget = SupportQueryBudget::new(8192)?;
        assert!(matches!(
            super::super::dynamic::NavigationRuntime::from_scene(&scene, |_| None, &mut budget),
            Err(super::super::dynamic::NavigationRuntimeError::Scene(
                SceneNavigationError::AuthoredNavAgent
            ))
        ));
        let mut budget = SupportQueryBudget::new(8192)?;
        assert!(matches!(
            destination(4, [3.5, 0.5]).plan_route(&scene, owner, 16, &mut budget),
            Err(SceneNavigationError::AuthoredNavAgent)
        ));
        Ok(())
    }

    #[test]
    fn acceleration_ramps_auto_braking_stops_and_never_overshoots()
    -> Result<(), Box<dyn std::error::Error>> {
        const CELLS: usize = 12;
        let (mut scene, owner) = line_scene(CELLS)?;
        scene.insert_component(
            owner,
            NavAgentElement {
                speed: 3.0,
                acceleration: 6.0,
                angular_speed: 0.0,
                stopping_distance: 0.5,
                auto_braking: true,
                ..Default::default()
            },
        )?;
        let grid = line_grid(&scene, CELLS)?;
        let mut physics = CharacterPhysics::new(&scene, 1, 16);
        let mut input = crate::player_input()?;
        let mut followers = [grid_follower(
            &grid,
            &scene,
            owner,
            Cell { x: 0, y: 0 },
            Cell { x: CELLS - 1, y: 0 },
        )?];
        let mut speeds = Vec::new();
        let mut xs = Vec::new();
        let mut ticks = 0;
        while !followers[0].is_finished() && ticks < 2000 {
            step_navigation_followers(&mut physics, &mut scene, &mut input, DT, &mut followers)?;
            speeds.push(followers[0].current_speed());
            xs.push(scene.local(owner)?.translation.x as f64);
            ticks += 1;
        }
        assert!(followers[0].is_finished(), "agent did not reach its goal");
        assert!(ticks < 2000);
        // Ticks 1..=30 accelerate by acceleration * dt = 0.1 m/s per tick.
        for (tick, speed) in speeds.iter().take(30).enumerate() {
            let expected = 0.1 * (tick + 1) as f64;
            assert!(
                (speed - expected).abs() < 1e-9,
                "tick {tick}: {speed} != {expected}"
            );
        }
        let max_speed = speeds.iter().copied().fold(0.0_f64, f64::max);
        assert!((max_speed - 3.0).abs() < 1e-9, "max speed {max_speed}");
        assert!(speeds.iter().all(|speed| *speed <= 3.0 + 1e-9));
        assert!(
            speeds
                .windows(2)
                .any(|pair| pair[0] == 3.0 && pair[1] < 3.0),
            "auto braking must decelerate before the goal: {speeds:?}"
        );
        // CharacterBody.speed (0.6) is overridden by the agent speed.
        assert!(speeds[29] > 0.6);
        assert!(xs[29] - 0.5 > 0.6 * 30.0 * DT);
        // The follower stops at stopping_distance and never crosses the goal.
        let goal = CELLS as f64 - 0.5;
        assert!(
            xs.iter().all(|x| *x <= goal - 0.5 + 1e-3),
            "overshoot: {xs:?}"
        );
        let final_x = *xs.last().expect("a tick");
        assert!((goal - final_x - 0.5).abs() < 1e-4, "final x {final_x}");
        assert_eq!(followers[0].current_speed(), 0.0);
        assert_eq!(followers[0].current_velocity(), [0.0, 0.0]);
        // Further steps do not move or un-finish the follower.
        let stopped = scene.local(owner)?.translation;
        for _ in 0..5 {
            step_navigation_followers(&mut physics, &mut scene, &mut input, DT, &mut followers)?;
        }
        assert_eq!(scene.local(owner)?.translation, stopped);
        assert!(followers[0].is_finished());
        Ok(())
    }

    #[test]
    fn disabled_auto_braking_keeps_full_speed_until_the_stopping_distance()
    -> Result<(), Box<dyn std::error::Error>> {
        const CELLS: usize = 12;
        let (mut scene, owner) = line_scene(CELLS)?;
        scene.insert_component(
            owner,
            NavAgentElement {
                speed: 3.0,
                acceleration: 6.0,
                angular_speed: 0.0,
                stopping_distance: 1.0,
                auto_braking: false,
                ..Default::default()
            },
        )?;
        let grid = line_grid(&scene, CELLS)?;
        let mut physics = CharacterPhysics::new(&scene, 1, 16);
        let mut input = crate::player_input()?;
        let mut followers = [grid_follower(
            &grid,
            &scene,
            owner,
            Cell { x: 0, y: 0 },
            Cell { x: CELLS - 1, y: 0 },
        )?];
        let mut speeds = Vec::new();
        let mut xs = Vec::new();
        let mut ticks = 0;
        while !followers[0].is_finished() && ticks < 2000 {
            step_navigation_followers(&mut physics, &mut scene, &mut input, DT, &mut followers)?;
            speeds.push(followers[0].current_speed());
            xs.push(scene.local(owner)?.translation.x as f64);
            ticks += 1;
        }
        assert!(followers[0].is_finished());
        let driven: Vec<f64> = speeds.iter().copied().filter(|s| *s > 0.0).collect();
        assert!((driven[0] - 0.1).abs() < 1e-9, "{driven:?}");
        assert!(
            driven.windows(2).all(|pair| pair[1] >= pair[0] - 1e-9),
            "auto_braking=false must not decelerate: {driven:?}"
        );
        assert!((*driven.last().expect("driven speed") - 3.0).abs() < 1e-9);
        let goal = CELLS as f64 - 0.5;
        let final_x = *xs.last().expect("a tick");
        assert!((goal - final_x - 1.0).abs() < 1e-4, "final x {final_x}");
        assert!(
            xs.iter().all(|x| *x <= goal - 1.0 + 1e-3),
            "overshoot: {xs:?}"
        );
        assert_eq!(followers[0].current_speed(), 0.0);
        Ok(())
    }

    #[test]
    fn legacy_follower_is_unchanged_and_instant_agent_matches_it()
    -> Result<(), Box<dyn std::error::Error>> {
        const CELLS: usize = 8;
        let (mut legacy_scene, legacy_owner) = line_scene(CELLS)?;
        legacy_scene.insert_component(
            legacy_owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )?;
        let (mut agent_scene, agent_owner) = line_scene(CELLS)?;
        agent_scene.insert_component(
            agent_owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )?;
        agent_scene.insert_component(
            agent_owner,
            NavAgentElement {
                speed: 3.0,
                acceleration: 0.0,
                angular_speed: 0.0,
                stopping_distance: 0.0,
                auto_braking: false,
                ..Default::default()
            },
        )?;
        let legacy_grid = line_grid(&legacy_scene, CELLS)?;
        let agent_grid = line_grid(&agent_scene, CELLS)?;
        let mut legacy_physics = CharacterPhysics::new(&legacy_scene, 1, 16);
        let mut agent_physics = CharacterPhysics::new(&agent_scene, 1, 16);
        let mut input = crate::player_input()?;
        let mut legacy = [grid_follower(
            &legacy_grid,
            &legacy_scene,
            legacy_owner,
            Cell { x: 0, y: 0 },
            Cell { x: CELLS - 1, y: 0 },
        )?];
        let mut agent = [grid_follower(
            &agent_grid,
            &agent_scene,
            agent_owner,
            Cell { x: 0, y: 0 },
            Cell { x: CELLS - 1, y: 0 },
        )?];
        let start = legacy_scene.local_translation_f64(legacy_owner)?;
        let mut ticks = 0;
        loop {
            step_navigation_followers(
                &mut legacy_physics,
                &mut legacy_scene,
                &mut input,
                DT,
                &mut legacy,
            )?;
            step_navigation_followers(
                &mut agent_physics,
                &mut agent_scene,
                &mut input,
                DT,
                &mut agent,
            )?;
            let legacy_position = legacy_scene.local_translation_f64(legacy_owner)?;
            let agent_position = agent_scene.local_translation_f64(agent_owner)?;
            assert!(
                (legacy_position - agent_position).length() < 1e-6,
                "legacy {legacy_position:?} != agent {agent_position:?}"
            );
            assert_eq!(legacy[0].is_finished(), agent[0].is_finished());
            if ticks == 0 {
                // The legacy follower still uses CharacterBody.speed exactly.
                assert!((legacy_position.x - start.x - 3.0 * DT).abs() < 1e-5);
                assert!((legacy_position.z - start.z).abs() < 1e-9);
                assert_eq!(legacy[0].current_speed(), 0.0);
                assert_eq!(legacy[0].current_velocity(), [0.0, 0.0]);
                assert!((agent[0].current_speed() - 3.0).abs() < 1e-9);
                assert!((agent[0].current_velocity()[0] - 3.0).abs() < 1e-6);
            }
            ticks += 1;
            if legacy[0].is_finished() {
                assert!(agent[0].is_finished());
                break;
            }
            assert!(ticks < 1000, "legacy follower never finished");
        }
        Ok(())
    }

    #[test]
    fn follower_state_resets_on_construction_and_component_removal()
    -> Result<(), Box<dyn std::error::Error>> {
        const CELLS: usize = 12;
        let (mut scene, owner) = line_scene(CELLS)?;
        let element = NavAgentElement {
            speed: 3.0,
            acceleration: 6.0,
            angular_speed: 0.0,
            ..Default::default()
        };
        scene.insert_component(owner, element)?;
        let grid = line_grid(&scene, CELLS)?;
        let mut physics = CharacterPhysics::new(&scene, 1, 16);
        let mut input = crate::player_input()?;
        let start = Cell { x: 0, y: 0 };
        let goal = Cell { x: CELLS - 1, y: 0 };
        let mut followers = [grid_follower(&grid, &scene, owner, start, goal)?];
        for _ in 0..10 {
            step_navigation_followers(&mut physics, &mut scene, &mut input, DT, &mut followers)?;
        }
        assert!((followers[0].current_speed() - 1.0).abs() < 1e-9);
        drop(followers);
        let mut followers = [grid_follower(&grid, &scene, owner, start, goal)?];
        assert_eq!(followers[0].current_speed(), 0.0);
        assert_eq!(followers[0].current_velocity(), [0.0, 0.0]);
        step_navigation_followers(&mut physics, &mut scene, &mut input, DT, &mut followers)?;
        assert!((followers[0].current_speed() - 0.1).abs() < 1e-9);

        scene.remove_component::<NavAgentElement>(owner)?;
        let before = scene.local_translation_f64(owner)?;
        step_navigation_followers(&mut physics, &mut scene, &mut input, DT, &mut followers)?;
        let after = scene.local_translation_f64(owner)?;
        // A fresh follower restarts at the first waypoint, so the legacy step
        // (which now targets waypoint 0) may move either direction.
        let legacy_step = (after.x - before.x).abs();
        assert!(
            (legacy_step - 0.6 * DT).abs() < 1e-4,
            "before {before:?} after {after:?}"
        );
        assert!((after.z - before.z).abs() < 1e-9);
        assert_eq!(followers[0].current_speed(), 0.0);
        assert_eq!(followers[0].current_velocity(), [0.0, 0.0]);

        scene.insert_component(owner, element)?;
        step_navigation_followers(&mut physics, &mut scene, &mut input, DT, &mut followers)?;
        assert!(
            (followers[0].current_speed() - 0.1).abs() < 1e-9,
            "state must restart at zero"
        );
        Ok(())
    }

    #[test]
    fn angular_speed_turns_forward_axis_toward_movement() -> Result<(), Box<dyn std::error::Error>>
    {
        const CELLS: usize = 10;
        let (mut scene, owner) = line_scene(CELLS)?;
        scene.insert_component(
            owner,
            NavAgentElement {
                speed: 3.0,
                acceleration: 0.0,
                angular_speed: 90.0,
                stopping_distance: 0.0,
                auto_braking: false,
                ..Default::default()
            },
        )?;
        let grid = line_grid(&scene, CELLS)?;
        let mut physics = CharacterPhysics::new(&scene, 1, 16);
        let mut input = crate::player_input()?;
        let mut followers = [grid_follower(
            &grid,
            &scene,
            owner,
            Cell { x: 0, y: 0 },
            Cell { x: CELLS - 1, y: 0 },
        )?];
        let yaw = |scene: &SceneGraph| -> Result<f64, Box<dyn std::error::Error>> {
            let rotation = scene.local(owner)?.rotation;
            let forward = rotation * Vec3::NEG_Z;
            Ok(f64::from(forward.z).atan2(f64::from(forward.x)) + std::f64::consts::FRAC_PI_2)
        };
        assert!(yaw(&scene)?.abs() < 1e-6);
        let mut previous = yaw(&scene)?;
        for tick in 0..60 {
            step_navigation_followers(&mut physics, &mut scene, &mut input, DT, &mut followers)?;
            let current = yaw(&scene)?;
            let turn = (current - previous + std::f64::consts::PI)
                .rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI;
            assert!(
                turn <= 1.5_f64.to_radians() + 1e-3,
                "tick {tick} turned {turn}"
            );
            assert!(
                turn >= -1.5_f64.to_radians() - 1e-3,
                "tick {tick} turned {turn}"
            );
            previous = current;
        }
        let rotation = scene.local(owner)?.rotation;
        let forward = rotation * Vec3::NEG_Z;
        assert!(forward.x > 0.999, "forward {forward:?}");
        assert!(forward.z.abs() < 0.01, "forward {forward:?}");
        assert!(!followers[0].is_finished());
        Ok(())
    }

    #[derive(Debug)]
    struct PassResult {
        ticks: usize,
        min_distance: f64,
        deviations: [f64; 2],
        finished: [bool; 2],
        final_positions: [DVec3; 2],
    }

    fn run_avoidance_pass(
        priorities: (u16, u16),
        radius: f32,
    ) -> Result<PassResult, Box<dyn std::error::Error>> {
        const CELLS: usize = 8;
        let (mut scene, first) = line_scene(CELLS)?;
        let second = add_second_owner(&mut scene, CELLS, CELLS as f32 - 0.5, [0.5, 0.5])?;
        let element = NavAgentElement {
            speed: 3.0,
            acceleration: 0.0,
            angular_speed: 0.0,
            stopping_distance: 0.0,
            auto_braking: false,
            avoidance_radius: radius,
            ..Default::default()
        };
        scene.insert_component(
            first,
            NavAgentElement {
                avoidance_priority: priorities.0,
                ..element
            },
        )?;
        scene.insert_component(
            second,
            NavAgentElement {
                avoidance_priority: priorities.1,
                ..element
            },
        )?;
        let grid = line_grid(&scene, CELLS)?;
        let mut physics = CharacterPhysics::new(&scene, 2, 16);
        let mut input = crate::player_input()?;
        let mut followers = [
            grid_follower(
                &grid,
                &scene,
                first,
                Cell { x: 0, y: 0 },
                Cell { x: CELLS - 1, y: 0 },
            )?,
            grid_follower(
                &grid,
                &scene,
                second,
                Cell { x: CELLS - 1, y: 0 },
                Cell { x: 0, y: 0 },
            )?,
        ];
        let mut min_distance = f64::INFINITY;
        let mut deviations = [0.0_f64; 2];
        let mut previous = [
            scene.local_translation_f64(first)?,
            scene.local_translation_f64(second)?,
        ];
        let mut ticks = 0;
        while ticks < 4000 && !followers.iter().all(NavigationFollower::is_finished) {
            step_navigation_followers(&mut physics, &mut scene, &mut input, DT, &mut followers)?;
            let a = scene.local_translation_f64(first)?;
            let b = scene.local_translation_f64(second)?;
            for (index, position) in [a, b].into_iter().enumerate() {
                let step = (position.x - previous[index].x).hypot(position.z - previous[index].z);
                assert!(
                    step <= 3.0 * DT + 1e-4,
                    "avoidance exceeded the speed*dt budget: {step}"
                );
            }
            previous = [a, b];
            min_distance = min_distance.min((a.x - b.x).hypot(a.z - b.z));
            deviations[0] = deviations[0].max((a.z - 0.5).abs());
            deviations[1] = deviations[1].max((b.z - 0.5).abs());
            ticks += 1;
        }
        Ok(PassResult {
            ticks,
            min_distance,
            deviations,
            finished: [followers[0].is_finished(), followers[1].is_finished()],
            final_positions: [
                scene.local_translation_f64(first)?,
                scene.local_translation_f64(second)?,
            ],
        })
    }

    #[test]
    fn two_approaching_agents_separate_symmetrically_and_finish()
    -> Result<(), Box<dyn std::error::Error>> {
        let with_avoidance = run_avoidance_pass((50, 50), 0.5)?;
        assert!(
            with_avoidance.finished.iter().all(|finished| *finished),
            "{with_avoidance:?}"
        );
        assert!(with_avoidance.min_distance > 0.8, "{with_avoidance:?}");
        let control = run_avoidance_pass((50, 50), 0.1)?;
        assert!(control.finished.iter().all(|finished| *finished));
        assert!(control.min_distance < 0.4, "{control:?}");
        assert!(with_avoidance.min_distance > control.min_distance + 0.3);
        assert!(
            with_avoidance
                .deviations
                .iter()
                .all(|deviation| *deviation > 0.05),
            "both agents must slide aside: {with_avoidance:?}"
        );
        assert!(
            (with_avoidance.deviations[0] - with_avoidance.deviations[1]).abs() < 1e-4,
            "equal priorities must be symmetric: {with_avoidance:?}"
        );
        let repeat = run_avoidance_pass((50, 50), 0.5)?;
        assert_eq!(with_avoidance.final_positions, repeat.final_positions);
        assert_eq!(with_avoidance.min_distance, repeat.min_distance);
        assert_eq!(with_avoidance.ticks, repeat.ticks);
        Ok(())
    }

    #[test]
    fn lower_priority_agent_yields_to_a_higher_priority_agent()
    -> Result<(), Box<dyn std::error::Error>> {
        let result = run_avoidance_pass((0, 100), 0.5)?;
        assert!(
            result.finished.iter().all(|finished| *finished),
            "{result:?}"
        );
        assert!(result.min_distance > 0.8, "{result:?}");
        assert!(
            result.deviations[0] < 1e-6,
            "highest priority agent must not yield: {result:?}"
        );
        assert!(
            result.deviations[1] > 0.05,
            "lowest priority agent must yield: {result:?}"
        );
        let mirrored = run_avoidance_pass((100, 0), 0.5)?;
        assert!(mirrored.finished.iter().all(|finished| *finished));
        assert!(mirrored.deviations[1] < 1e-6, "{mirrored:?}");
        assert!(mirrored.deviations[0] > 0.05, "{mirrored:?}");
        Ok(())
    }

    #[test]
    fn separation_is_symmetric_priority_weighted_and_handles_coincident_centres() {
        let equal = [
            AvoidanceSample {
                position: [0.0, 0.0],
                priority: 50,
                radius: 0.5,
            },
            AvoidanceSample {
                position: [0.5, 0.0],
                priority: 50,
                radius: 0.5,
            },
        ];
        let separation = separation_displacements(&equal);
        assert!(separation[0][0] < 0.0 && separation[1][0] > 0.0);
        assert_eq!(separation[0][0], -separation[1][0]);
        assert_eq!(separation[0][1], -separation[1][1]);
        assert_ne!(separation[0][1], 0.0, "head-on agents need a lateral share");
        let after = [
            equal[0].position[0] + separation[0][0],
            equal[1].position[0] + separation[1][0],
        ];
        let after_z = [
            equal[0].position[1] + separation[0][1],
            equal[1].position[1] + separation[1][1],
        ];
        assert!((after[0] - after[1]).hypot(after_z[0] - after_z[1]) >= 1.0 - 1e-9);

        let weighted = [
            AvoidanceSample {
                position: [0.0, 0.0],
                priority: 0,
                radius: 0.5,
            },
            AvoidanceSample {
                position: [0.4, 0.0],
                priority: 100,
                radius: 0.5,
            },
        ];
        let separation = separation_displacements(&weighted);
        assert_eq!(separation[0], [0.0, 0.0]);
        assert!(separation[1][0] > 0.0);

        let coincident = [
            AvoidanceSample {
                position: [1.0, 2.0],
                priority: 50,
                radius: 0.5,
            },
            AvoidanceSample {
                position: [1.0, 2.0],
                priority: 50,
                radius: 0.5,
            },
        ];
        let separation = separation_displacements(&coincident);
        assert!(separation.iter().flatten().all(|value| value.is_finite()));
        assert!(separation[0][0] > 0.0 && separation[1][0] < 0.0);
        assert_eq!(separation[0][0], -separation[1][0]);

        let far = [
            AvoidanceSample {
                position: [0.0, 0.0],
                priority: 50,
                radius: 0.5,
            },
            AvoidanceSample {
                position: [5.0, 0.0],
                priority: 50,
                radius: 0.5,
            },
        ];
        assert_eq!(separation_displacements(&far), vec![[0.0; 2]; 2]);
        assert!(separation_displacements(&[]).is_empty());
    }
}
