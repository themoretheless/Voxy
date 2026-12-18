//! Fixed-step follower movement: route planning, local avoidance, facing and commit.
//!
//! [`step_navigation_followers`] is re-exported from [`super`] and is the public
//! autonomous entry point. Hosts that own the surrounding fixed-step
//! transaction (the editor Play loop runs navigation in the animation-aware
//! character tick) split the same calculation with
//! [`CharacterPhysics::begin_navigation_followers`] and
//! [`CharacterPhysics::commit_navigation_followers`], aborting a rejected tick
//! through [`CharacterPhysics::abort_navigation_followers`]. Planning,
//! avoidance and facing are computed from the tick-start state before any
//! follower is moved; if any validation or physics step fails, the call
//! returns an error and leaves every follower's cursor and agent state
//! unchanged.

use super::agent;
use super::velocity_avoidance::NavAvoidanceMode;
use super::{NavAgentElement, NavigationFollower, planar_delta};
use crate::{CharacterBody, CharacterMotion, CharacterPhysics, PhysicsError};
use glam::{DQuat, DVec2, DVec3, Vec3};
use std::collections::HashSet;
use voxy_input::InputMap;
use voxy_navigation::avoidance::{VelocityObstacleAgent, sampled_velocity_obstacle_velocities};
use voxy_scene::{NodeId, SceneGraph};

/// Explicit follower motions and navigation-driven owners staged for one tick.
#[derive(Debug)]
pub(crate) struct NavigationFollowerStaging {
    /// Every follower owner; these bodies skip legacy route steering and the
    /// shared player input for the staged tick so they move exactly once.
    pub(crate) owners: Vec<NodeId>,
    /// Planned explicit motions (only followers with a displacement/rotation).
    pub(crate) motions: Vec<CharacterMotion>,
}

/// Planned follower tick retained between staging and its post-step commit.
#[derive(Debug)]
pub(crate) struct NavigationFollowerTick {
    motions: Vec<CharacterMotion>,
    positions: Vec<DVec3>,
    cursors: Vec<usize>,
    agents: Vec<Option<NavAgentElement>>,
    states: Vec<Option<agent::FollowerAgentState>>,
    pub(crate) staging: Option<NavigationFollowerStaging>,
    pub(crate) applied: bool,
}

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
pub fn step_navigation_followers(
    physics: &mut CharacterPhysics,
    scene: &mut SceneGraph,
    input: &mut InputMap,
    dt: f64,
    followers: &mut [NavigationFollower],
) -> Result<(), PhysicsError> {
    let tick = plan_follower_tick(physics, scene, dt, followers)?;
    physics.fixed_step_with_rigid_motion(scene, input, dt, &tick.motions)?;
    commit_follower_tick(physics, dt, followers, tick);
    Ok(())
}

impl CharacterPhysics {
    /// Plans `followers` for this fixed tick from tick-start state and stages
    /// their explicit motions for the next `fixed_step`-family call.
    ///
    /// The engine's animation-aware fixed step consumes the staging whether it
    /// succeeds or fails. On success the host calls
    /// [`Self::commit_navigation_followers`] before the next tick; after a
    /// rejected tick it calls [`Self::abort_navigation_followers`]. Staged
    /// follower owners skip legacy `NpcRoute` steering and the shared player
    /// input for that tick, so the planned displacement (and facing) applies
    /// exactly once, together with any animation root motion. A rejected tick
    /// leaves follower cursors and agent state unchanged.
    ///
    /// # Errors
    /// Rejects duplicate or foreign followers, inactive or detached characters,
    /// malformed agent descriptors and invalid timesteps, with the same
    /// admission as [`step_navigation_followers`].
    pub fn begin_navigation_followers(
        &mut self,
        scene: &SceneGraph,
        dt: f64,
        followers: &mut [NavigationFollower],
    ) -> Result<(), PhysicsError> {
        self.navigation_tick = None;
        let mut tick = plan_follower_tick(self, scene, dt, followers)?;
        tick.staging = Some(NavigationFollowerStaging {
            owners: followers.iter().map(NavigationFollower::owner).collect(),
            motions: tick.motions.clone(),
        });
        self.navigation_tick = Some(tick);
        Ok(())
    }

    /// Commits follower cursors and accepted acceleration state after a
    /// successful fixed step that consumed the staged navigation motions. For
    /// `NavAgentElement` owners the committed cursor is also written to the
    /// controller's accepted route cursor, so
    /// [`CharacterPhysics::npc_route_completed`] reports staged follower
    /// completion; a route change invalidates that cursor by signature.
    ///
    /// # Errors
    /// Rejects a missing, aborted or not-yet-consumed staged tick.
    pub fn commit_navigation_followers(
        &mut self,
        dt: f64,
        followers: &mut [NavigationFollower],
    ) -> Result<(), PhysicsError> {
        let Some(tick) = self.navigation_tick.take() else {
            return Err(PhysicsError::InvalidMotion);
        };
        if !tick.applied {
            return Err(PhysicsError::InvalidMotion);
        }
        commit_follower_tick(self, dt, followers, tick);
        Ok(())
    }

    /// Discards the staged follower tick without committing cursor or agent
    /// state; calling it when nothing is staged is a no-op.
    pub fn abort_navigation_followers(&mut self) {
        self.navigation_tick = None;
    }
}

/// Plans one follower tick from tick-start accepted state without mutating it.
#[expect(
    clippy::too_many_lines,
    reason = "one staged tick validates, plans acceleration/avoidance/facing before any follower is moved"
)]
fn plan_follower_tick(
    physics: &CharacterPhysics,
    scene: &SceneGraph,
    dt: f64,
    followers: &mut [NavigationFollower],
) -> Result<NavigationFollowerTick, PhysicsError> {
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
        }
    }

    let motions = (0..followers.len())
        .filter_map(|index| {
            displacements[index].map(|displacement| CharacterMotion {
                owner: followers[index].owner,
                displacement: displacement.as_vec3(),
                angular_displacement: rotations[index],
            })
        })
        .collect();
    Ok(NavigationFollowerTick {
        motions,
        positions,
        cursors,
        agents,
        states,
        staging: None,
        applied: false,
    })
}

/// Commits cursors and accepted per-agent state after the tick succeeded.
fn commit_follower_tick(
    physics: &mut CharacterPhysics,
    dt: f64,
    followers: &mut [NavigationFollower],
    tick: NavigationFollowerTick,
) {
    for (index, follower) in followers.iter_mut().enumerate() {
        let position_after = physics
            .states
            .get(&follower.owner)
            .map_or(tick.positions[index], |body| {
                crate::precise_center(body.state.body)
            });
        let mut next = follower.cursor_at(tick.cursors[index], position_after);
        let state = if let (Some(agent), Some(mut state)) = (tick.agents[index], tick.states[index])
        {
            if next + 1 == follower.waypoints.len()
                && planar_delta(follower.waypoints[next], position_after).length()
                    <= f64::from(agent.stopping_distance) + follower.tolerance
            {
                next = follower.waypoints.len();
            }
            if next == follower.waypoints.len() {
                None
            } else {
                let delta = planar_delta(position_after, tick.positions[index]);
                state.velocity = [delta.x / dt, delta.z / dt];
                Some(state)
            }
        } else {
            None
        };
        follower.next = next;
        follower.agent = state;
        if tick.agents[index].is_some()
            && let Some(runtime) = physics.states.get_mut(&follower.owner)
        {
            // The signature guard keeps the legacy completion check safe when
            // the route changes before the next committed follower tick.
            runtime.navigation = Some(super::RouteCursor {
                signature: follower.signature,
                next,
            });
        }
    }
}
