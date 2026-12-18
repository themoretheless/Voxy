//! Sampled velocity-obstacle local avoidance for planar agents.
//!
//! This is a deterministic, bounded-work, ORCA/RVO-like neighbour plan for
//! callers that need more control than the legacy
//! [`compute_reciprocal_avoidance_velocity`](crate::compute_reciprocal_avoidance_velocity)
//! half-plane projection: explicit priority responsibility, a time horizon,
//! neighbour range and an avoidance-strength blend. The module is independent
//! of scene ownership; `voxy_gameplay` builds [`VelocityObstacleAgent`] samples
//! from its `NavAgentElement` followers and applies the returned velocity for
//! one fixed tick.
//!
//! # One-tick contract
//!
//! `position`, `velocity` and `preferred_velocity` are the state at the start
//! of the tick. `velocity` is the planar velocity accepted over the previous
//! tick (zero when the agent just started or has finished).
//! `preferred_velocity` is the caller's route plan for this tick and already
//! respects speed, acceleration, stopping distance and auto-braking; all
//! candidates are bounded by its magnitude, so the returned velocity can
//! never exceed that tick's speed/travel budget. The caller integrates the
//! result over one tick. The module keeps no state between calls, so it is
//! deterministic and does not plan beyond the current tick.
//!
//! # Candidate selection
//!
//! For each agent with a responsible neighbour in range, the sampler builds
//! [`MAX_AVOIDANCE_CANDIDATES`] planar velocities: the preferred velocity,
//! rotations of the preferred velocity by ±1..=7 steps of 22.5 degrees at full
//! and half speed, a half-speed preferred velocity and a full stop. No
//! candidate is longer than the preferred velocity.
//!
//! A candidate is scored against every neighbour that outranks the agent:
//! smaller `priority` numbers have higher priority (Unity's convention), and
//! equal priorities are ordered by position in the `agents` slice, with an
//! earlier follower holding its course and later equal-priority followers
//! yielding. That total order is a deterministic caller-controlled tie-break
//! which prevents symmetric equal-priority head-on deadlocks while the
//! candidate set itself stays rotation-symmetric around the preferred
//! direction. Agents never yield to lower-priority neighbours, so a strictly
//! highest-priority agent ignores them and keeps its preferred velocity.
//! Neighbours are predicted to keep their last accepted `velocity` for the
//! tick, the standard velocity-obstacle assumption. A candidate collides when
//! the relative motion
//! `neighbour.velocity - candidate` reaches the combined radius plus
//! [`AVOIDANCE_CLEARANCE_MARGIN`] at any time in `[0, time_horizon]`. The
//! earliest collision time drives an additive penalty: a collision base plus an
//! urgency term that grows as time-to-collision shrinks. A candidate with no
//! predicted collision has zero penalty; if every candidate collides, the
//! sampler keeps the one with the smallest penalty (fewest and latest
//! collisions).
//!
//! Among candidates tied for the lowest penalty (within a small floating-point
//! tolerance) the sampler maximises progress `candidate · preferred_velocity`
//! toward the current waypoint, then minimises the squared distance to the
//! previous accepted `velocity` (continuity against oscillation), then keeps
//! the earlier candidate. The candidate order is symmetric about the preferred
//! direction (positive rotation first). Priority, the slice-position tie-break
//! for equal priorities and the candidate order are the only tie-breaks; no
//! randomness or hashing is used.
//!
//! `strength` blends linearly between the preferred velocity (`0`, avoidance
//! disabled) and the selected collision-avoiding velocity (`1`). Intermediate
//! values trade safety for progress and may still collide. Non-positive
//! `time_horizon` (accepted here, rejected by the gameplay schema) and agents
//! with no responsible neighbour return the preferred velocity exactly.
//!
//! Neighbour range is checked in the X/Z plane: a neighbour must be within
//! `neighbor_distance` of the agent's centre, or within the combined clearance
//! radius when that is larger. Candidates only model agent followers; static
//! geometry is left to the normal character sweep and path waypoints.
//!
//! Complexity per tick is `O(agents * (agents + candidates * neighbours))`
//! with at most [`MAX_AVOIDANCE_AGENTS`] agents and
//! [`MAX_AVOIDANCE_CANDIDATES`] candidates, i.e. bounded work for the
//! gameplay-side cap of 32 agent followers.

use std::f64::consts::FRAC_PI_8;

/// Maximum number of candidate velocities sampled per agent and tick.
pub const MAX_AVOIDANCE_CANDIDATES: usize = 31;
/// Maximum number of agents the caller may pass (gameplay's active-agent cap).
pub const MAX_AVOIDANCE_AGENTS: usize = 32;
/// Extra planar clearance in metres added to the sum of two agent radii when
/// predicting a collision.
pub const AVOIDANCE_CLEARANCE_MARGIN: f64 = 0.05;

/// Penalty of a predicted collision, before the urgency term.
const AVOIDANCE_COLLISION_PENALTY: f64 = 1_000.0;
/// Additional penalty for an earlier collision (`1 - ttc / horizon` scaled).
const AVOIDANCE_URGENCY_PENALTY: f64 = 100.0;
/// Angular step between candidate rotations: 22.5 degrees.
const AVOIDANCE_ANGLE_STEP: f64 = FRAC_PI_8;
/// Number of angular steps on either side of the preferred direction.
const AVOIDANCE_ANGLE_STEPS: usize = 7;
/// Half-speed fraction for the sampled braking candidates.
const AVOIDANCE_HALF_SPEED: f64 = 0.5;
/// Absolute tolerance when comparing collision penalties.
const AVOIDANCE_PENALTY_EPSILON: f64 = 1e-6;
/// Relative tolerance when comparing progress values.
const AVOIDANCE_PROGRESS_EPSILON: f64 = 1e-9;
/// Relative tolerance when comparing continuity distances.
const AVOIDANCE_CONTINUITY_EPSILON: f64 = 1e-9;

/// Planar agent state and avoidance parameters for one sampled-velocity tick.
///
/// All vectors use planar world X/Z metres and metres per second. The caller
/// owns validation of the gameplay field ranges; see
/// [`VelocityObstacleAgent::valid`] for the finite/positive requirements this
/// module itself relies on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VelocityObstacleAgent {
    /// Planar centre at the start of the tick.
    pub position: [f64; 2],
    /// Planar velocity accepted over the previous tick (m/s). Neighbours are
    /// predicted to keep this velocity for the coming tick.
    pub velocity: [f64; 2],
    /// This tick's route-plan velocity (m/s). It is the preferred velocity and
    /// the speed bound for every sampled candidate.
    pub preferred_velocity: [f64; 2],
    /// Avoidance radius in metres; must be finite and positive.
    pub radius: f64,
    /// Avoidance priority; smaller numbers have higher priority. An agent
    /// ignores neighbours with a larger priority number. Equal priorities are
    /// ordered by slice position: earlier entries outrank later ones.
    pub priority: u16,
    /// Look-ahead time for collision prediction in seconds. A non-positive or
    /// non-finite value disables velocity-obstacle avoidance.
    pub time_horizon: f64,
    /// Blend in `0..=1` between preferred velocity (`0`) and the selected
    /// collision-avoiding velocity (`1`).
    pub strength: f64,
    /// Maximum planar centre distance for considering a neighbour, in metres.
    /// The combined clearance radius is always considered even when larger.
    pub neighbor_distance: f64,
}

impl VelocityObstacleAgent {
    /// Whether every input is finite and usable by the sampler.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.position.iter().all(|value| value.is_finite())
            && self.velocity.iter().all(|value| value.is_finite())
            && self
                .preferred_velocity
                .iter()
                .all(|value| value.is_finite())
            && self.radius.is_finite()
            && self.radius > 0.0
            && self.time_horizon.is_finite()
            && self.time_horizon >= 0.0
            && self.strength.is_finite()
            && (0.0..=1.0).contains(&self.strength)
            && self.neighbor_distance.is_finite()
            && self.neighbor_distance >= 0.0
    }
}

/// Plans one collision-aware velocity per agent for the current tick.
///
/// The returned vector has the same length and order as `agents`; each entry
/// is at most as long as that agent's `preferred_velocity`. Agents with no
/// responsible neighbour in range, zero strength, a non-positive horizon or an
/// invalid sample receive their preferred velocity unchanged (or zero when the
/// preferred velocity itself is not finite). Candidate order and floating-point
/// tie-breaks are symmetric about the preferred direction; equal priorities
/// are broken deterministically by slice position, with earlier agents holding
/// their course and later agents yielding.
///
/// The caller must cap the slice at [`MAX_AVOIDANCE_AGENTS`] to keep the
/// documented bounded-work envelope; larger slices still work in `O(n^2)`.
#[must_use]
pub fn sampled_velocity_obstacle_velocities(agents: &[VelocityObstacleAgent]) -> Vec<[f64; 2]> {
    agents
        .iter()
        .enumerate()
        .map(|(index, agent)| plan_agent_velocity(agents, index, agent))
        .collect()
}

fn plan_agent_velocity(
    agents: &[VelocityObstacleAgent],
    index: usize,
    agent: &VelocityObstacleAgent,
) -> [f64; 2] {
    if !agent.valid() {
        return finite_or_zero(agent.preferred_velocity);
    }
    let preferred = agent.preferred_velocity;
    let speed = preferred[0].hypot(preferred[1]);
    if agent.strength <= 0.0 || agent.time_horizon <= 0.0 || speed <= 1e-12 {
        return preferred;
    }
    let neighbours: Vec<&VelocityObstacleAgent> = agents
        .iter()
        .enumerate()
        .filter_map(|(other_index, other)| {
            (other_index != index && eligible_neighbour(agent, index, other, other_index))
                .then_some(other)
        })
        .collect();
    if neighbours.is_empty() {
        return preferred;
    }

    let candidates = candidate_velocities(preferred);
    let penalties: Vec<f64> = candidates
        .iter()
        .map(|candidate| collision_penalty(agent, &neighbours, *candidate))
        .collect();
    let chosen_index = select_candidate(agent, &candidates, &penalties, speed);
    let chosen = candidates[chosen_index];
    let strength = agent.strength;
    if strength >= 1.0 {
        chosen
    } else {
        [
            preferred[0] + (chosen[0] - preferred[0]) * strength,
            preferred[1] + (chosen[1] - preferred[1]) * strength,
        ]
    }
}

/// Whether `other` outranks `agent` for this tick's avoidance.
///
/// Smaller priority numbers have higher priority. Equal priorities are
/// ordered by slice position: an earlier follower outranks a later one, so
/// equal-priority pairs have a deterministic winner instead of stalling
/// symmetrically. An agent ignores every neighbour that does not outrank it.
fn eligible_neighbour(
    agent: &VelocityObstacleAgent,
    agent_index: usize,
    other: &VelocityObstacleAgent,
    other_index: usize,
) -> bool {
    if !other.valid()
        || !(other.priority < agent.priority
            || (other.priority == agent.priority && other_index < agent_index))
    {
        return false;
    }
    let dx = other.position[0] - agent.position[0];
    let dz = other.position[1] - agent.position[1];
    let combined = agent.radius + other.radius + AVOIDANCE_CLEARANCE_MARGIN;
    let limit = agent.neighbor_distance.max(combined);
    dx * dx + dz * dz <= limit * limit
}

/// Deterministic candidate set, bounded by the preferred velocity magnitude.
fn candidate_velocities(preferred: [f64; 2]) -> Vec<[f64; 2]> {
    let mut candidates = Vec::with_capacity(MAX_AVOIDANCE_CANDIDATES);
    candidates.push(preferred);
    let [px, pz] = preferred;
    for step in 1..=AVOIDANCE_ANGLE_STEPS {
        let angle = AVOIDANCE_ANGLE_STEP * step as f64;
        let (sin, cos) = angle.sin_cos();
        let plus = [px * cos - pz * sin, px * sin + pz * cos];
        let minus = [px * cos + pz * sin, -px * sin + pz * cos];
        candidates.push(plus);
        candidates.push(minus);
        candidates.push([
            plus[0] * AVOIDANCE_HALF_SPEED,
            plus[1] * AVOIDANCE_HALF_SPEED,
        ]);
        candidates.push([
            minus[0] * AVOIDANCE_HALF_SPEED,
            minus[1] * AVOIDANCE_HALF_SPEED,
        ]);
    }
    candidates.push([px * AVOIDANCE_HALF_SPEED, pz * AVOIDANCE_HALF_SPEED]);
    candidates.push([0.0, 0.0]);
    debug_assert_eq!(candidates.len(), MAX_AVOIDANCE_CANDIDATES);
    candidates
}

/// Selects the candidate with the lowest penalty, then most progress, then
/// the smallest squared distance to the previous accepted velocity, then the
/// earliest candidate. The comparisons are tolerant of floating-point noise so
/// mathematically tied candidates keep the deterministic candidate order
/// instead of flipping on rounding differences.
fn select_candidate(
    agent: &VelocityObstacleAgent,
    candidates: &[[f64; 2]],
    penalties: &[f64],
    speed: f64,
) -> usize {
    let preferred = agent.preferred_velocity;
    let progress: Vec<f64> = candidates
        .iter()
        .map(|candidate| candidate[0] * preferred[0] + candidate[1] * preferred[1])
        .collect();
    let continuity: Vec<f64> = candidates
        .iter()
        .map(|candidate| {
            let dx = candidate[0] - agent.velocity[0];
            let dz = candidate[1] - agent.velocity[1];
            dx * dx + dz * dz
        })
        .collect();

    let minimum_penalty = penalties.iter().copied().fold(f64::INFINITY, f64::min);
    let eligible = |index: usize| penalties[index] <= minimum_penalty + AVOIDANCE_PENALTY_EPSILON;
    let maximum_progress = (0..candidates.len())
        .filter(|index| eligible(*index))
        .map(|index| progress[index])
        .fold(f64::NEG_INFINITY, f64::max);
    let progress_epsilon = AVOIDANCE_PROGRESS_EPSILON * (speed * speed).max(1.0);
    let tie =
        |index: usize| eligible(index) && progress[index] >= maximum_progress - progress_epsilon;
    let minimum_continuity = (0..candidates.len())
        .filter(|index| tie(*index))
        .map(|index| continuity[index])
        .fold(f64::INFINITY, f64::min);
    let continuity_epsilon = AVOIDANCE_CONTINUITY_EPSILON
        * (1.0 + agent.velocity[0].powi(2) + agent.velocity[1].powi(2));
    (0..candidates.len())
        .find(|index| tie(*index) && continuity[*index] <= minimum_continuity + continuity_epsilon)
        .unwrap_or(0)
}

/// Adds the collision penalty of one candidate against every responsible
/// neighbour. A candidate with no predicted collision costs zero.
fn collision_penalty(
    agent: &VelocityObstacleAgent,
    neighbours: &[&VelocityObstacleAgent],
    candidate: [f64; 2],
) -> f64 {
    let mut penalty = 0.0;
    for other in neighbours {
        let relative_position = [
            other.position[0] - agent.position[0],
            other.position[1] - agent.position[1],
        ];
        let relative_velocity = [
            other.velocity[0] - candidate[0],
            other.velocity[1] - candidate[1],
        ];
        let combined_radius = agent.radius + other.radius + AVOIDANCE_CLEARANCE_MARGIN;
        let Some(time_to_collision) =
            time_to_collision(relative_position, relative_velocity, combined_radius)
        else {
            continue;
        };
        if time_to_collision <= agent.time_horizon {
            let urgency = 1.0 - (time_to_collision / agent.time_horizon).clamp(0.0, 1.0);
            penalty += AVOIDANCE_COLLISION_PENALTY + AVOIDANCE_URGENCY_PENALTY * urgency;
        }
    }
    penalty
}

/// Earliest time (`>= 0`) at which the two radii overlap, if any.
///
/// `relative_position` is neighbour minus agent and `relative_velocity` is
/// neighbour minus candidate. `None` means the pair is separating, never
/// reaches the radius, or is already overlapping while separating.
fn time_to_collision(
    relative_position: [f64; 2],
    relative_velocity: [f64; 2],
    combined_radius: f64,
) -> Option<f64> {
    let a = relative_velocity[0].powi(2) + relative_velocity[1].powi(2);
    let b =
        relative_position[0] * relative_velocity[0] + relative_position[1] * relative_velocity[1];
    let c = relative_position[0].powi(2) + relative_position[1].powi(2)
        - combined_radius * combined_radius;
    if c <= 0.0 {
        // If already overlapping, only candidates that are still closing are
        // treated as colliding; this lets an overlap escape a bad state.
        return (b < 0.0).then_some(0.0);
    }
    if a <= 1e-18 || b >= 0.0 {
        return None;
    }
    let discriminant = b * b - a * c;
    if discriminant < 0.0 {
        return None;
    }
    let time = (-b - discriminant.sqrt()) / a;
    (time >= 0.0).then_some(time)
}

fn finite_or_zero(vector: [f64; 2]) -> [f64; 2] {
    if vector.iter().all(|value| value.is_finite()) {
        vector
    } else {
        [0.0, 0.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 60.0;

    fn agent(position: [f64; 2], preferred: [f64; 2], priority: u16) -> VelocityObstacleAgent {
        VelocityObstacleAgent {
            position,
            velocity: [0.0, 0.0],
            preferred_velocity: preferred,
            radius: 0.5,
            priority,
            time_horizon: 2.0,
            strength: 1.0,
            neighbor_distance: 8.0,
        }
    }

    fn distance(first: [f64; 2], second: [f64; 2]) -> f64 {
        (first[0] - second[0]).hypot(first[1] - second[1])
    }

    #[test]
    fn candidate_set_is_bounded_and_never_exceeds_preferred_speed() {
        let preferred = [3.0, -4.0];
        let candidates = candidate_velocities(preferred);
        assert_eq!(candidates.len(), MAX_AVOIDANCE_CANDIDATES);
        assert!(candidates.len() <= 32, "bounded candidate sample");
        assert_eq!(candidates[0], preferred);
        assert!(candidates.contains(&[0.0, 0.0]));
        let speed = preferred[0].hypot(preferred[1]);
        for candidate in candidates {
            assert!(candidate[0].hypot(candidate[1]) <= speed + 1e-12);
        }
    }

    #[test]
    fn single_agent_zero_strength_and_zero_horizon_keep_preferred_velocity() {
        let alone = [agent([0.0, 0.0], [3.0, 0.0], 50)];
        assert_eq!(
            sampled_velocity_obstacle_velocities(&alone),
            vec![[3.0, 0.0]]
        );

        let mut pair = [
            agent([0.0, 0.0], [3.0, 0.0], 50),
            agent([2.0, 0.0], [-3.0, 0.0], 50),
        ];
        pair[0].strength = 0.0;
        let zero_strength = sampled_velocity_obstacle_velocities(&pair);
        assert_eq!(zero_strength[0], [3.0, 0.0]);
        assert_ne!(zero_strength[1], [-3.0, 0.0]);

        pair[0].strength = 1.0;
        pair[0].time_horizon = 0.0;
        pair[1].time_horizon = 0.0;
        assert_eq!(
            sampled_velocity_obstacle_velocities(&pair),
            vec![[3.0, 0.0], [-3.0, 0.0]]
        );
    }

    #[test]
    fn far_neighbours_outside_distance_or_horizon_are_ignored() {
        let mut pair = [
            agent([0.0, 0.0], [3.0, 0.0], 100),
            agent([8.0, 0.0], [-3.0, 0.0], 0),
        ];
        pair[0].velocity = [3.0, 0.0];
        pair[1].velocity = [-3.0, 0.0];
        // Head-on closing speed 6 m/s reaches the 1.05 m clearance at ~1.16 s.
        pair[1].time_horizon = 0.5;
        pair[0].time_horizon = 0.5;
        let short_horizon = sampled_velocity_obstacle_velocities(&pair);
        assert_eq!(short_horizon[0], [3.0, 0.0]);
        assert_eq!(short_horizon[1], [-3.0, 0.0]);

        pair[0].time_horizon = 2.0;
        pair[1].time_horizon = 2.0;
        let long_horizon = sampled_velocity_obstacle_velocities(&pair);
        assert_ne!(long_horizon[0], [3.0, 0.0]);
        assert_eq!(
            long_horizon[1],
            [-3.0, 0.0],
            "the higher-priority agent ignores the lower-priority one"
        );

        pair[0].neighbor_distance = 4.0;
        pair[1].neighbor_distance = 4.0;
        assert_eq!(
            sampled_velocity_obstacle_velocities(&pair),
            vec![[3.0, 0.0], [-3.0, 0.0]]
        );
    }

    #[test]
    fn strength_blends_preferred_with_the_avoided_velocity() {
        let pair = [
            agent([0.0, 0.0], [3.0, 0.0], 100),
            agent([2.0, 0.0], [-3.0, 0.0], 0),
        ];
        let full = sampled_velocity_obstacle_velocities(&pair)[0];
        assert_ne!(full, [3.0, 0.0]);
        let mut half = pair;
        half[0].strength = 0.5;
        let blended = sampled_velocity_obstacle_velocities(&half)[0];
        for axis in 0..2 {
            let expected = [3.0, 0.0][axis] + (full[axis] - [3.0, 0.0][axis]) * 0.5;
            assert!(
                (blended[axis] - expected).abs() < 1e-9,
                "{blended:?} != midpoint of preferred and {full:?}"
            );
        }
        let length = blended[0].hypot(blended[1]);
        assert!(length <= 3.0 + 1e-12);
    }

    #[test]
    fn equal_priority_crossing_pair_avoids_and_finishes() {
        let mut positions = [[0.0, 0.0], [4.0, -4.0]];
        let goals = [[8.0, 0.0], [4.0, 4.0]];
        let mut velocities = [[0.0, 0.0]; 2];
        let mut minimum = f64::INFINITY;
        let mut ticks = 0;
        while ticks < 500
            && positions
                .iter()
                .zip(goals.iter())
                .any(|(p, g)| distance(*p, *g) > 1e-6)
        {
            let mut samples = Vec::new();
            for index in 0..2 {
                let delta = [
                    goals[index][0] - positions[index][0],
                    goals[index][1] - positions[index][1],
                ];
                let remaining = delta[0].hypot(delta[1]);
                let speed = 3.0_f64.min(remaining / DT);
                let preferred = if remaining > 1e-9 {
                    [delta[0] / remaining * speed, delta[1] / remaining * speed]
                } else {
                    [0.0, 0.0]
                };
                let mut sample = agent(positions[index], preferred, 50);
                sample.velocity = velocities[index];
                samples.push(sample);
            }
            let chosen = sampled_velocity_obstacle_velocities(&samples);
            for index in 0..2 {
                assert!(chosen[index][0].hypot(chosen[index][1]) <= 3.0 + 1e-9);
                velocities[index] = chosen[index];
                positions[index][0] += chosen[index][0] * DT;
                positions[index][1] += chosen[index][1] * DT;
            }
            minimum = minimum.min(distance(positions[0], positions[1]));
            ticks += 1;
        }
        assert!(ticks < 500, "crossing pair did not finish");
        assert!(minimum > 1.0, "crossing pair passed at {minimum}");
    }

    #[test]
    fn equal_priority_uses_slice_order_tie_break_and_finishes() {
        let run = || {
            let mut positions = [[-3.5, 0.0], [3.5, 0.0]];
            let goals = [[3.5, 0.0], [-3.5, 0.0]];
            let mut velocities = [[0.0, 0.0]; 2];
            let mut minimum = f64::INFINITY;
            let mut deviations = [0.0_f64; 2];
            let mut ticks = 0;
            while ticks < 500
                && positions
                    .iter()
                    .zip(goals.iter())
                    .any(|(p, g)| distance(*p, *g) > 1e-6)
            {
                let mut samples = Vec::new();
                for index in 0..2 {
                    let delta = [
                        goals[index][0] - positions[index][0],
                        goals[index][1] - positions[index][1],
                    ];
                    let remaining = delta[0].hypot(delta[1]);
                    let speed = 3.0_f64.min(remaining / DT);
                    let preferred = [delta[0] / remaining * speed, delta[1] / remaining * speed];
                    let mut sample = agent(positions[index], preferred, 50);
                    sample.velocity = velocities[index];
                    samples.push(sample);
                }
                let chosen = sampled_velocity_obstacle_velocities(&samples);
                for index in 0..2 {
                    assert!(chosen[index][0].hypot(chosen[index][1]) <= 3.0 + 1e-9);
                    velocities[index] = chosen[index];
                    positions[index][0] += chosen[index][0] * DT;
                    positions[index][1] += chosen[index][1] * DT;
                    deviations[index] = deviations[index].max(positions[index][1].abs());
                }
                minimum = minimum.min(distance(positions[0], positions[1]));
                ticks += 1;
            }
            (ticks, minimum, deviations, positions)
        };
        let (ticks, minimum, deviations, positions) = run();
        assert!(ticks < 500, "head-on pair did not finish");
        assert!(minimum > 1.0, "head-on pair passed at {minimum}");
        assert!(
            deviations[0] < 1e-9,
            "earlier equal-priority agent holds its course: {deviations:?}"
        );
        assert!(
            deviations[1] > 0.05,
            "later equal-priority agent yields: {deviations:?}"
        );
        assert!((positions[0][0] - 3.5).abs() < 1e-6);
        assert!((positions[1][0] + 3.5).abs() < 1e-6);
        let repeat = run();
        assert_eq!(ticks, repeat.0);
        assert_eq!(minimum, repeat.1);
        assert_eq!(deviations, repeat.2);
        assert_eq!(positions, repeat.3);
    }

    #[test]
    fn lower_priority_number_holds_course_and_larger_number_yields() {
        for (first_priority, second_priority, yielding) in [(0, 100, 1_usize), (100, 0, 0)] {
            let mut positions = [[-3.5, 0.0], [3.5, 0.0]];
            let goals = [[3.5, 0.0], [-3.5, 0.0]];
            let priorities = [first_priority, second_priority];
            let mut velocities = [[0.0, 0.0]; 2];
            let mut deviations = [0.0_f64; 2];
            let mut minimum = f64::INFINITY;
            let mut ticks = 0;
            while ticks < 500
                && positions
                    .iter()
                    .zip(goals.iter())
                    .any(|(p, g)| distance(*p, *g) > 1e-6)
            {
                let mut samples = Vec::new();
                for index in 0..2 {
                    let delta = [
                        goals[index][0] - positions[index][0],
                        goals[index][1] - positions[index][1],
                    ];
                    let remaining = delta[0].hypot(delta[1]);
                    let speed = 3.0_f64.min(remaining / DT);
                    let preferred = [delta[0] / remaining * speed, delta[1] / remaining * speed];
                    let mut sample = agent(positions[index], preferred, priorities[index]);
                    sample.velocity = velocities[index];
                    samples.push(sample);
                }
                let chosen = sampled_velocity_obstacle_velocities(&samples);
                for index in 0..2 {
                    velocities[index] = chosen[index];
                    positions[index][0] += chosen[index][0] * DT;
                    positions[index][1] += chosen[index][1] * DT;
                    deviations[index] = deviations[index].max(positions[index][1].abs());
                }
                minimum = minimum.min(distance(positions[0], positions[1]));
                ticks += 1;
            }
            assert!(ticks < 500);
            assert!(minimum > 1.0, "priority pass at {minimum}");
            assert!(deviations[yielding] > 0.05, "{deviations:?}");
            assert!(
                deviations[1 - yielding] < 1e-9,
                "highest-priority agent must not yield: {deviations:?}"
            );
        }
    }

    #[test]
    fn thirty_two_agents_are_bounded_and_deterministic() {
        let mut agents = Vec::new();
        for row in 0..4 {
            for column in 0..8 {
                let mut sample = agent([column as f64, row as f64 * 1.2], [3.0, 0.0], 50);
                sample.velocity = [3.0, 0.0];
                agents.push(sample);
            }
        }
        assert_eq!(agents.len(), MAX_AVOIDANCE_AGENTS);
        let first = sampled_velocity_obstacle_velocities(&agents);
        assert_eq!(first.len(), agents.len());
        assert!(first.iter().all(|velocity| *velocity == [3.0, 0.0]));
        assert!(
            first
                .iter()
                .all(|velocity| velocity[0].hypot(velocity[1]) <= 3.0 + 1e-12)
        );
        assert_eq!(first, sampled_velocity_obstacle_velocities(&agents));
    }
}
