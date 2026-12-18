//! Fixed-step follower movement: route planning, local avoidance, facing and commit.
//!
//! [`step_navigation_followers`] is re-exported from [`super`] and is the only
//! public entry point. Planning, avoidance and facing are computed from the
//! tick-start state before any follower is moved; if any validation or physics
//! step fails, the call returns an error and leaves every follower's cursor and
//! agent state unchanged.

use super::agent;
use super::velocity_avoidance::NavAvoidanceMode;
use super::{NavAgentElement, NavigationFollower, planar_delta};
use crate::{CharacterBody, CharacterPhysics, PhysicsError};
use glam::{DQuat, DVec2, DVec3, Vec3};
use std::collections::HashSet;
use voxy_input::InputMap;
use voxy_navigation::avoidance::{VelocityObstacleAgent, sampled_velocity_obstacle_velocities};
use voxy_scene::{NodeId, SceneGraph};

/// Advances one shared physics tick and commits all route cursors after collision resolution.
/// Use a neutral input map for autonomous-only simulation. An input map with active
/// player actions applies the solver's normal input in addition to the route motion.
///
/// Owners without a [`NavAgentElement`] keep the legacy waypoint follower: one
/// `CharacterBody::speed * dt` step toward the current waypoint. Owners with an
/// active element use its acceleration-limited speed state, final-goal
/// `stopping_distance` / `auto_braking` behaviour, `angular_speed` facing and
/// deterministic local avoidance (see [`NavAgentElement`]). `avoidance_mode`
/// selects the legacy positional separation described in `navigation::agent`
/// (`positional`, the default) or a sampled velocity-obstacle plan
/// (`velocity_obstacle`): the planned waypoint velocity is the preferred
/// velocity, candidates are bounded by it, neighbours that outrank the agent
/// (smaller `avoidance_priority`, or equal priority earlier in the `followers`
/// slice) and lie within `neighbor_distance` are predicted at their last
/// accepted velocity for `avoidance_time_horizon`, and the selected velocity
/// is integrated for this tick only. Equal-priority pairs therefore use
/// `followers` slice order as a deterministic tie-break: the earlier follower
/// holds its course and the later one yields. `avoidance_strength` blends
/// preferred (`0`) to selected (`1`). Avoidance considers only agent followers
/// in this slice, ignores legacy followers and other characters, and leaves
/// static geometry to the character sweep. Positional pairs are summed in
/// `followers` slice order; velocity candidates, ties and neighbour sums use
/// the same caller order. When modes are mixed, positional followers still
/// separate against all agent followers and velocity-obstacle followers ignore
/// the positional correction.
///
/// # Errors
/// Rejects duplicate or foreign followers, inactive or detached characters,
/// malformed agent descriptors and physics failures. Rejected physics ticks
/// preserve route cursors and per-follower agent state.
#[expect(
    clippy::too_many_lines,
    reason = "one staged tick validates, plans acceleration/avoidance/facing and commits all followers atomically"
)]
pub fn step_navigation_followers(
    physics: &mut CharacterPhysics,
    scene: &mut SceneGraph,
    input: &mut InputMap,
    dt: f64,
    followers: &mut [NavigationFollower],
) -> Result<(), PhysicsError> {
    if !dt.is_finite() || dt <= 0. {
        return Err(PhysicsError::InvalidStep);
    }
    if followers.len() > physics.max_bodies {
        return Err(PhysicsError::InvalidMotion);
    }
    let mut owners = HashSet::with_capacity(followers.len());
    let mut positions = Vec::with_capacity(followers.len());
    let mut orientations = Vec::with_capacity(followers.len());
    let mut cursors = Vec::with_capacity(followers.len());
    let mut agents = Vec::with_capacity(followers.len());
    let mut states = Vec::with_capacity(followers.len());
    let mut displacements = Vec::with_capacity(followers.len());
    let mut samples = Vec::new();
    let mut sample_of = Vec::with_capacity(followers.len());
    for follower in followers.iter() {
        let owner = follower.owner;
        if follower.scene != scene.identity()
            || !owners.insert(owner)
            || !scene.active_in_hierarchy(owner)?
        {
            return Err(PhysicsError::InvalidMotion);
        }
        let body = scene
            .component::<CharacterBody>(owner)?
            .ok_or(PhysicsError::InvalidMotion)?;
        let (position, orientation) = match physics.accepted_pose(scene, owner)? {
            Some(pose) => (pose.physical_center, pose.physical_rotation),
            None => {
                let rotation = scene.local(owner)?.rotation;
                (
                    crate::character_world::translation(scene, owner)?.as_dvec3(),
                    DQuat::from_array(rotation.to_array().map(f64::from)).normalize(),
                )
            }
        };
        positions.push(position);
        orientations.push(orientation);
        let mut cursor = follower.cursor_at(follower.next, position);
        let agent = scene
            .component::<NavAgentElement>(owner)
            .map_err(PhysicsError::from)?
            .copied();
        let mut displacement = None;
        let mut state = None;
        let mut sample_index = None;
        if let Some(agent) = agent {
            if !agent.valid() {
                return Err(PhysicsError::InvalidMotion);
            }
            let step = agent::plan_agent_step(
                position,
                &follower.waypoints,
                cursor,
                follower.tolerance,
                &agent,
                follower.agent.unwrap_or_default(),
                dt,
            );
            cursor = step.next;
            displacement = step.displacement;
            state = Some(step.state);
            sample_index = Some(samples.len());
            let predicted = displacement.unwrap_or(DVec3::ZERO);
            samples.push(agent::AvoidanceSample {
                position: [position.x + predicted.x, position.z + predicted.z],
                priority: agent.avoidance_priority,
                radius: f64::from(agent.avoidance_radius),
            });
        } else if let Some(target) = follower.waypoints.get(cursor) {
            let max_distance = body.speed * dt;
            if !max_distance.is_finite() || max_distance < 0. {
                return Err(PhysicsError::InvalidMotion);
            }
            displacement = Some(planar_delta(*target, position).clamp_length_max(max_distance));
        }
        agents.push(agent);
        states.push(state);
        displacements.push(displacement);
        sample_of.push(sample_index);
        cursors.push(cursor);
    }

    // Snapshot the tick-start state and planned (pre-positional) displacement
    // for the sampled velocity-obstacle view. Every agent follower is a
    // neighbour; only velocity-obstacle followers consume a chosen velocity.
    let mut velocity_agents = Vec::with_capacity(followers.len());
    let mut velocity_of = vec![None; followers.len()];
    let mut any_velocity_avoidance = false;
    for index in 0..followers.len() {
        let Some(agent) = agents[index] else {
            continue;
        };
        velocity_of[index] = Some(velocity_agents.len());
        any_velocity_avoidance |= agent.avoidance_mode == NavAvoidanceMode::VelocityObstacle;
        velocity_agents.push(VelocityObstacleAgent {
            position: [positions[index].x, positions[index].z],
            velocity: states[index].map_or([0.0; 2], |state| state.velocity),
            preferred_velocity: displacements[index].map_or([0.0; 2], |displacement| {
                [displacement.x / dt, displacement.z / dt]
            }),
            radius: f64::from(agent.avoidance_radius),
            priority: agent.avoidance_priority,
            time_horizon: f64::from(agent.avoidance_time_horizon),
            strength: f64::from(agent.avoidance_strength),
            neighbor_distance: f64::from(agent.neighbor_distance),
        });
    }
    let velocity_choices = if any_velocity_avoidance {
        sampled_velocity_obstacle_velocities(&velocity_agents)
    } else {
        Vec::new()
    };

    let separation = agent::separation_displacements(&samples);
    for (index, sample_index) in sample_of.iter().enumerate() {
        let (Some(sample_index), Some(displacement), Some(agent)) =
            (sample_index, displacements[index], agents[index])
        else {
            continue;
        };
        if agent.avoidance_mode != NavAvoidanceMode::Positional {
            continue;
        }
        let separation = separation[*sample_index];
        if separation == [0.0, 0.0] {
            continue;
        }
        let max_step = f64::from(agent.speed) * dt;
        let combined = DVec3::new(
            displacement.x + separation[0],
            0.0,
            displacement.z + separation[1],
        );
        displacements[index] = Some(combined.clamp_length_max(max_step));
    }

    for index in 0..followers.len() {
        let (Some(agent), Some(velocity_index), Some(displacement)) =
            (agents[index], velocity_of[index], displacements[index])
        else {
            continue;
        };
        if agent.avoidance_mode != NavAvoidanceMode::VelocityObstacle {
            continue;
        }
        let chosen = velocity_choices[velocity_index];
        // Preserve the exact planned displacement when the sampler keeps the
        // preferred velocity (single agent, zero strength, no neighbour, ...).
        if chosen == [displacement.x / dt, displacement.z / dt] {
            continue;
        }
        let limit = displacement.length();
        displacements[index] =
            Some(DVec3::new(chosen[0] * dt, 0.0, chosen[1] * dt).clamp_length_max(limit));
    }

    let mut rotations = vec![Vec3::ZERO; followers.len()];
    let mut any_rotation = false;
    for index in 0..followers.len() {
        let (Some(agent), Some(displacement)) = (agents[index], displacements[index]) else {
            continue;
        };
        if agent.angular_speed <= 0.0 {
            continue;
        }
        let direction = DVec2::new(displacement.x, displacement.z);
        if direction.length_squared() <= 1e-18 {
            continue;
        }
        if scene
            .component::<crate::AngularMotion>(followers[index].owner)
            .map_err(PhysicsError::from)?
            .is_some()
        {
            continue;
        }
        let angular = agent::facing_angular_displacement(
            orientations[index],
            direction,
            agent.angular_speed,
            dt,
        );
        if angular != DVec3::ZERO {
            rotations[index] = angular.as_vec3();
            any_rotation = true;
        }
    }

    if any_rotation {
        let motions: Vec<crate::CharacterMotion> = (0..followers.len())
            .filter_map(|index| {
                displacements[index].map(|displacement| crate::CharacterMotion {
                    owner: followers[index].owner,
                    displacement: displacement.as_vec3(),
                    angular_displacement: rotations[index],
                })
            })
            .collect();
        physics.fixed_step_with_rigid_motion(scene, input, dt, &motions)?;
    } else {
        let motions: Vec<(NodeId, Vec3)> = (0..followers.len())
            .filter_map(|index| {
                displacements[index]
                    .map(|displacement| (followers[index].owner, displacement.as_vec3()))
            })
            .collect();
        physics.fixed_step_with_motion(scene, input, dt, &motions)?;
    }

    for (index, follower) in followers.iter_mut().enumerate() {
        let position_after = physics
            .states
            .get(&follower.owner)
            .map_or(positions[index], |body| {
                crate::precise_center(body.state.body)
            });
        let mut next = follower.cursor_at(cursors[index], position_after);
        let state = if let (Some(agent), Some(mut state)) = (agents[index], states[index]) {
            if next + 1 == follower.waypoints.len()
                && planar_delta(follower.waypoints[next], position_after).length()
                    <= f64::from(agent.stopping_distance) + follower.tolerance
            {
                next = follower.waypoints.len();
            }
            if next == follower.waypoints.len() {
                None
            } else {
                let delta = planar_delta(position_after, positions[index]);
                state.velocity = [delta.x / dt, delta.z / dt];
                Some(state)
            }
        } else {
            None
        };
        follower.next = next;
        follower.agent = state;
    }
    Ok(())
}
