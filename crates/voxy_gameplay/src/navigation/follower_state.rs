//! Follower progress diagnostics and durable checkpoint state restore.
//!
//! Inherent methods live in this child module to keep the main navigation
//! module within the workspace file-size budget.

use super::{NavigationFollower, agent, planar_delta};
use crate::PhysicsError;

impl NavigationFollower {
    /// Whether the follower reached the end of its current route (final goal or
    /// its `stopping_distance` point for an agent).
    #[must_use]
    pub fn route_completed(&self) -> bool {
        self.next == self.waypoints.len()
    }

    /// Index of the next waypoint in the current route; equal to the route's
    /// waypoint count when [`Self::route_completed`].
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.next
    }

    /// Planar length of the remaining waypoint chain from the cursor to the goal.
    ///
    /// This excludes the partial leg from the follower's last accepted position
    /// to the cursor waypoint. Completed followers report `0`.
    #[must_use]
    pub fn remaining_route_distance(&self) -> f64 {
        self.waypoints.get(self.next..).map_or(0.0, |points| {
            points
                .windows(2)
                .map(|pair| planar_delta(pair[1], pair[0]).length())
                .sum()
        })
    }

    /// Restores checkpointed cursor and acceleration state after the follower
    /// was adopted from its route component.
    ///
    /// Only agent followers have saved speed state; legacy followers keep their
    /// `CharacterBody::speed` route stepping and start with no agent state.
    ///
    /// # Errors
    /// Rejects a cursor beyond the current route, negative/nonfinite speed,
    /// speed above [`super::MAX_NAV_AGENT_SPEED`] or nonfinite/excessive
    /// velocity without changing the follower.
    pub fn restore_checkpoint_state(
        &mut self,
        cursor: usize,
        current_speed: f64,
        current_velocity: [f64; 2],
    ) -> Result<(), PhysicsError> {
        if cursor > self.waypoints.len()
            || !current_speed.is_finite()
            || current_speed < 0.0
            || current_speed > f64::from(super::MAX_NAV_AGENT_SPEED)
            || current_velocity
                .iter()
                .any(|value| !value.is_finite() || value.abs() > 1_000_000.0)
        {
            return Err(PhysicsError::InvalidMotion);
        }
        self.next = cursor;
        self.agent = (cursor < self.waypoints.len()).then_some(agent::FollowerAgentState {
            speed: current_speed,
            velocity: current_velocity,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BoxCollider, CharacterBody, CharacterPhysics, NpcRoute};
    use voxy_scene::{SceneGraph, Transform};

    fn follower() -> Result<NavigationFollower, Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(8);
        let owner = scene.spawn(None, Transform::default())?;
        scene.insert_component(owner, CharacterBody::default())?;
        let route = NpcRoute::new(vec![[0., 0., 0.], [1., 0., 0.], [1., 0., 2.]])?;
        Ok(NavigationFollower::from_route(&scene, owner, &route)?)
    }

    #[test]
    fn progress_diagnostics_and_checkpoint_restore_are_bounded()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut follower = follower()?;
        assert_eq!(follower.cursor(), 1);
        assert!(!follower.route_completed());
        assert!((follower.remaining_route_distance() - 2.0).abs() < 1e-12);
        follower.restore_checkpoint_state(2, 1.5, [0.25, -0.5])?;
        assert_eq!(follower.cursor(), 2);
        assert_eq!(follower.current_speed(), 1.5);
        assert_eq!(follower.current_velocity(), [0.25, -0.5]);
        assert_eq!(follower.remaining_route_distance(), 0.0);
        follower.restore_checkpoint_state(3, 0.0, [0.0; 2])?;
        assert!(follower.route_completed());
        assert_eq!(follower.current_speed(), 0.0);
        for (cursor, speed, velocity) in [
            (4, 0.0, [0.0; 2]),
            (1, f64::NAN, [0.0; 2]),
            (1, -1.0, [0.0; 2]),
            (1, 100.5, [0.0; 2]),
            (1, 0.0, [f64::INFINITY, 0.0]),
        ] {
            assert!(
                follower
                    .restore_checkpoint_state(cursor, speed, velocity)
                    .is_err()
            );
        }
        assert_eq!(follower.cursor(), 3);
        Ok(())
    }

    fn completion_scene(
        agent: bool,
    ) -> Result<(SceneGraph, voxy_scene::NodeId, NpcRoute), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(8);
        let floor = scene.spawn(
            None,
            Transform {
                translation: glam::Vec3::new(1.5, -0.25, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            floor,
            BoxCollider {
                half_extents: [1.5, 0.25, 0.5],
            },
        )?;
        let owner = scene.spawn(
            None,
            Transform {
                translation: glam::Vec3::new(0.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )?;
        if agent {
            scene.insert_component(
                owner,
                crate::NavAgentElement {
                    speed: 3.0,
                    acceleration: 0.0,
                    angular_speed: 0.0,
                    ..Default::default()
                },
            )?;
        }
        let route = NpcRoute::new(vec![[0.5, 0.0, 0.5], [1.5, 0.0, 0.5]])?;
        scene.insert_component(owner, route.clone())?;
        Ok((scene, owner, route))
    }

    #[test]
    fn staged_agent_completion_reaches_npc_route_completed_and_replan_clears_it()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut scene, owner, route) = completion_scene(true)?;
        let mut followers = [NavigationFollower::from_route(&scene, owner, &route)?];
        let mut physics = CharacterPhysics::new(&scene, 1, 8);
        let mut input = crate::player_input()?;
        let dt = 1.0 / 60.0;
        assert!(!physics.npc_route_completed(&scene, owner)?);
        let mut ticks = 0;
        while !followers[0].route_completed() && ticks < 600 {
            physics.begin_navigation_followers(&scene, dt, &mut followers)?;
            physics.fixed_step(&mut scene, &mut input, dt)?;
            physics.commit_navigation_followers(dt, &mut followers)?;
            ticks += 1;
        }
        assert!(followers[0].route_completed());
        assert!(physics.npc_route_completed(&scene, owner)?);

        let replanned = NpcRoute::new(vec![[1.5, 0.0, 0.5], [1.5, 0.0, 1.5], [2.5, 0.0, 1.5]])?;
        scene.insert_component(owner, replanned.clone())?;
        assert!(
            !physics.npc_route_completed(&scene, owner)?,
            "a new route signature must invalidate the old completed cursor"
        );
        assert!(!followers[0].rebind_route(&scene, &replanned)?);
        assert!(!followers[0].route_completed());
        for _ in 0..600 {
            physics.begin_navigation_followers(&scene, dt, &mut followers)?;
            physics.fixed_step(&mut scene, &mut input, dt)?;
            physics.commit_navigation_followers(dt, &mut followers)?;
            if followers[0].route_completed() {
                break;
            }
        }
        assert!(followers[0].route_completed());
        assert!(physics.npc_route_completed(&scene, owner)?);
        Ok(())
    }

    #[test]
    fn legacy_route_steering_completion_is_unchanged() -> Result<(), Box<dyn std::error::Error>> {
        let (mut scene, owner, _route) = completion_scene(false)?;
        let mut physics = CharacterPhysics::new(&scene, 1, 8);
        let mut input = crate::player_input()?;
        let dt = 1.0 / 60.0;
        assert!(!physics.npc_route_completed(&scene, owner)?);
        let mut ticks = 0;
        while !physics.npc_route_completed(&scene, owner)? && ticks < 600 {
            physics.fixed_step(&mut scene, &mut input, dt)?;
            ticks += 1;
        }
        assert!(physics.npc_route_completed(&scene, owner)?);
        let end = scene.local(owner)?.translation;
        assert!(
            (end.x - 1.5).abs() < 1e-4 && (end.z - 0.5).abs() < 1e-4,
            "{end:?}"
        );
        Ok(())
    }
}
