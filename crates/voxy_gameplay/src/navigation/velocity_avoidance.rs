//! Configuration and schema bounds for `NavAgentElement` local avoidance.
//!
//! [`NavAvoidanceMode::Positional`] is the default and keeps the legacy
//! per-tick pairwise separation (`separation_displacements` in
//! `navigation::agent`). [`NavAvoidanceMode::VelocityObstacle`] enables sampled
//! velocity-obstacle planning (ORCA/RVO-like): each follower plans a
//! collision-free planar velocity for the tick from its preferred waypoint
//! velocity, time horizon, strength, neighbour range and priority. Smaller
//! `avoidance_priority` numbers have higher priority; equal priorities use
//! `followers` slice order as a deterministic tie-break (the earlier follower
//! holds its course and later followers yield).
//!
//! The heavy lifting lives in [`voxy_navigation::avoidance`]; this module owns
//! the gameplay-facing enum, defaults and validated field ranges. All fields
//! are validated regardless of the selected mode, so a value is always safe
//! to switch to `velocity_obstacle` later.
//!
//! | field | range | default |
//! | --- | --- | --- |
//! | `avoidance_mode` | `positional` / `velocity_obstacle` | `positional` |
//! | `avoidance_time_horizon` | `0.5..=10` s | `2.0` |
//! | `avoidance_strength` | `0..=1` | `1.0` |
//! | `neighbor_distance` | `0.5..=32` m | `4.0` |
//!
//! Movement parameters never affect route costs or
//! [`NavigationFingerprint`](super::NavigationFingerprint), so changing any
//! avoidance field never triggers a replan.

/// How [`NavAgentElement`](super::NavAgentElement) followers avoid each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavAvoidanceMode {
    /// Legacy deterministic per-tick positional separation (default).
    #[default]
    Positional,
    /// Sampled velocity-obstacle (ORCA/RVO-like) local avoidance.
    VelocityObstacle,
}

/// Default `avoidance_time_horizon` in seconds.
pub const DEFAULT_NAV_AGENT_AVOIDANCE_TIME_HORIZON: f32 = 2.0;
/// Inclusive minimum `avoidance_time_horizon` in seconds.
pub const MIN_NAV_AGENT_AVOIDANCE_TIME_HORIZON: f32 = 0.5;
/// Inclusive maximum `avoidance_time_horizon` in seconds.
pub const MAX_NAV_AGENT_AVOIDANCE_TIME_HORIZON: f32 = 10.0;
/// Default `avoidance_strength` (`0` disables, `1` fully applies avoidance).
pub const DEFAULT_NAV_AGENT_AVOIDANCE_STRENGTH: f32 = 1.0;
/// Inclusive minimum `avoidance_strength`.
pub const MIN_NAV_AGENT_AVOIDANCE_STRENGTH: f32 = 0.0;
/// Inclusive maximum `avoidance_strength`.
pub const MAX_NAV_AGENT_AVOIDANCE_STRENGTH: f32 = 1.0;
/// Default `neighbor_distance` in metres.
pub const DEFAULT_NAV_AGENT_NEIGHBOR_DISTANCE: f32 = 4.0;
/// Inclusive minimum `neighbor_distance` in metres.
pub const MIN_NAV_AGENT_NEIGHBOR_DISTANCE: f32 = 0.5;
/// Inclusive maximum `neighbor_distance` in metres.
pub const MAX_NAV_AGENT_NEIGHBOR_DISTANCE: f32 = 32.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navigation::{
        Cell, NavAgentElement, NavigationFollower, NpcDestination, SceneNavigationGrid,
        SceneNavigationSettings, step_navigation_followers, validate_navigation_metadata,
    };
    use crate::{BoxCollider, CharacterBody, CharacterPhysics, SupportQueryBudget};
    use glam::{DVec2, DVec3, Vec3};
    use voxy_scene::{NodeId, SceneGraph, Transform};

    const DT: f64 = 1.0 / 60.0;
    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn destination(cells: [usize; 2], goal: [f64; 2]) -> NpcDestination {
        NpcDestination {
            origin: [0.0; 2],
            cells,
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

    fn open_floor_scene(
        width: usize,
        depth: usize,
    ) -> Result<SceneGraph, Box<dyn std::error::Error>> {
        open_floor_scene_centered(width, depth, [width as f32 / 2.0, depth as f32 / 2.0])
    }

    fn open_floor_scene_centered(
        width: usize,
        depth: usize,
        center: [f32; 2],
    ) -> Result<SceneGraph, Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(width * depth + 64);
        let floor = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(center[0], -0.25, center[1]),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            floor,
            BoxCollider {
                half_extents: [width as f32 / 2.0, 0.25, depth as f32 / 2.0],
            },
        )?;
        Ok(scene)
    }

    fn spawn_owner(
        scene: &mut SceneGraph,
        position: [f32; 2],
        cells: [usize; 2],
        goal: [f64; 2],
    ) -> Result<NodeId, Box<dyn std::error::Error>> {
        let owner = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(position[0], 0.1, position[1]),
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

    fn open_grid(
        scene: &SceneGraph,
        width: usize,
        depth: usize,
    ) -> Result<SceneNavigationGrid, Box<dyn std::error::Error>> {
        let settings = SceneNavigationSettings {
            origin: DVec2::ZERO,
            width,
            depth,
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
        };
        let mut budget = SupportQueryBudget::new(65_536)?;
        Ok(SceneNavigationGrid::build(
            scene,
            settings,
            width * depth,
            64,
            &mut budget,
        )?)
    }

    fn velocity_agent(
        priority: u16,
        radius: f32,
        neighbor_distance: f32,
        horizon: f32,
        strength: f32,
        acceleration: f32,
        stopping_distance: f32,
    ) -> NavAgentElement {
        NavAgentElement {
            speed: 3.0,
            acceleration,
            angular_speed: 0.0,
            stopping_distance,
            auto_braking: acceleration > 0.0,
            avoidance_priority: priority,
            avoidance_radius: radius,
            avoidance_mode: NavAvoidanceMode::VelocityObstacle,
            avoidance_time_horizon: horizon,
            avoidance_strength: strength,
            neighbor_distance,
            ..Default::default()
        }
    }

    #[derive(Debug)]
    struct PassResult {
        ticks: usize,
        min_distance: f64,
        deviations: [f64; 2],
        finished: [bool; 2],
        final_positions: [DVec3; 2],
        max_step: f64,
        max_speed: f64,
        final_goal_distance: [f64; 2],
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "test matrix keeps the mode, priority, radius, distance, horizon, strength, acceleration and stopping knobs explicit"
    )]
    fn run_head_on(
        mode: NavAvoidanceMode,
        priorities: (u16, u16),
        radius: f32,
        neighbor_distance: f32,
        horizon: f32,
        strength: f32,
        acceleration: f32,
        stopping_distance: f32,
    ) -> Result<PassResult, Box<dyn std::error::Error>> {
        const CELLS: usize = 8;
        // The grid path is one cell deep, but give the followers room to
        // sidestep without leaving the floor slab.
        let mut scene = open_floor_scene_centered(CELLS, 4, [CELLS as f32 / 2.0, 0.5])?;
        let first = spawn_owner(&mut scene, [0.5, 0.5], [CELLS, 1], [7.5, 0.5])?;
        let second = spawn_owner(&mut scene, [7.5, 0.5], [CELLS, 1], [0.5, 0.5])?;
        let element = velocity_agent(
            50,
            radius,
            neighbor_distance,
            horizon,
            strength,
            acceleration,
            stopping_distance,
        );
        scene.insert_component(
            first,
            NavAgentElement {
                avoidance_mode: mode,
                avoidance_priority: priorities.0,
                ..element
            },
        )?;
        scene.insert_component(
            second,
            NavAgentElement {
                avoidance_mode: mode,
                avoidance_priority: priorities.1,
                ..element
            },
        )?;
        let grid = open_grid(&scene, CELLS, 1)?;
        let mut physics = CharacterPhysics::new(&scene, 2, 16);
        let mut input = crate::player_input()?;
        let mut followers = [
            grid.follower(
                &scene,
                first,
                Cell { x: 0, y: 0 },
                Cell { x: CELLS - 1, y: 0 },
                256,
            )?,
            grid.follower(
                &scene,
                second,
                Cell { x: CELLS - 1, y: 0 },
                Cell { x: 0, y: 0 },
                256,
            )?,
        ];
        let mut previous = [
            scene.local_translation_f64(first)?,
            scene.local_translation_f64(second)?,
        ];
        let mut min_distance = f64::INFINITY;
        let mut deviations = [0.0_f64; 2];
        let mut max_step = 0.0_f64;
        let mut max_speed = 0.0_f64;
        let mut ticks = 0;
        while ticks < 4000 && !followers.iter().all(NavigationFollower::is_finished) {
            step_navigation_followers(&mut physics, &mut scene, &mut input, DT, &mut followers)?;
            let positions = [
                scene.local_translation_f64(first)?,
                scene.local_translation_f64(second)?,
            ];
            for (index, position) in positions.iter().enumerate() {
                let step = (position.x - previous[index].x).hypot(position.z - previous[index].z);
                max_step = max_step.max(step);
                deviations[index] = deviations[index].max((position.z - 0.5).abs());
                max_speed = max_speed.max(followers[index].current_speed());
            }
            previous = positions;
            min_distance = min_distance
                .min((positions[0].x - positions[1].x).hypot(positions[0].z - positions[1].z));
            ticks += 1;
        }
        let final_positions = previous;
        Ok(PassResult {
            ticks,
            min_distance,
            deviations,
            finished: [followers[0].is_finished(), followers[1].is_finished()],
            final_positions,
            max_step,
            max_speed,
            final_goal_distance: [
                (final_positions[0].x - 7.5).hypot(final_positions[0].z - 0.5),
                (final_positions[1].x - 0.5).hypot(final_positions[1].z - 0.5),
            ],
        })
    }

    #[derive(Debug)]
    struct CrossingResult {
        ticks: usize,
        min_distance: f64,
        deviations: [f64; 2],
        finished: [bool; 2],
        max_step: f64,
    }

    fn run_crossing(
        priorities: (u16, u16),
        neighbor_distance: f32,
        horizon: f32,
    ) -> Result<CrossingResult, Box<dyn std::error::Error>> {
        const SIZE: usize = 8;
        let mut scene = open_floor_scene(SIZE, SIZE)?;
        let first = spawn_owner(&mut scene, [0.5, 3.5], [SIZE, SIZE], [7.5, 3.5])?;
        let second = spawn_owner(&mut scene, [3.5, 0.5], [SIZE, SIZE], [3.5, 7.5])?;
        for (owner, priority) in [(first, priorities.0), (second, priorities.1)] {
            scene.insert_component(
                owner,
                velocity_agent(priority, 0.5, neighbor_distance, horizon, 1.0, 0.0, 0.0),
            )?;
        }
        let grid = open_grid(&scene, SIZE, SIZE)?;
        let mut physics = CharacterPhysics::new(&scene, 2, 16);
        let mut input = crate::player_input()?;
        let mut followers = [
            grid.follower(
                &scene,
                first,
                Cell { x: 0, y: 3 },
                Cell { x: SIZE - 1, y: 3 },
                256,
            )?,
            grid.follower(
                &scene,
                second,
                Cell { x: 3, y: 0 },
                Cell { x: 3, y: SIZE - 1 },
                256,
            )?,
        ];
        let mut previous = [
            scene.local_translation_f64(first)?,
            scene.local_translation_f64(second)?,
        ];
        let mut min_distance = f64::INFINITY;
        let mut deviations = [0.0_f64; 2];
        let mut max_step = 0.0_f64;
        let mut ticks = 0;
        while ticks < 4000 && !followers.iter().all(NavigationFollower::is_finished) {
            step_navigation_followers(&mut physics, &mut scene, &mut input, DT, &mut followers)?;
            let positions = [
                scene.local_translation_f64(first)?,
                scene.local_translation_f64(second)?,
            ];
            deviations[0] = deviations[0].max((positions[0].z - 3.5).abs());
            deviations[1] = deviations[1].max((positions[1].x - 3.5).abs());
            for (index, position) in positions.iter().enumerate() {
                max_step = max_step
                    .max((position.x - previous[index].x).hypot(position.z - previous[index].z));
            }
            previous = positions;
            min_distance = min_distance
                .min((positions[0].x - positions[1].x).hypot(positions[0].z - positions[1].z));
            ticks += 1;
        }
        Ok(CrossingResult {
            ticks,
            min_distance,
            deviations,
            finished: [followers[0].is_finished(), followers[1].is_finished()],
            max_step,
        })
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one table-driven test checks legacy JSON, enum serde, all new field bounds and metadata rejection"
    )]
    fn defaults_validation_and_serde_keep_positional_defaults() -> TestResult {
        let default = NavAgentElement::default();
        assert_eq!(default.avoidance_mode, NavAvoidanceMode::Positional);
        assert_eq!(
            default.avoidance_time_horizon,
            DEFAULT_NAV_AGENT_AVOIDANCE_TIME_HORIZON
        );
        assert_eq!(
            default.avoidance_strength,
            DEFAULT_NAV_AGENT_AVOIDANCE_STRENGTH
        );
        assert_eq!(
            default.neighbor_distance,
            DEFAULT_NAV_AGENT_NEIGHBOR_DISTANCE
        );
        assert!(default.valid());

        let legacy: NavAgentElement = serde_json::from_value(serde_json::json!({
            "speed": 3.5,
            "acceleration": 8.0,
            "angular_speed": 120.0,
            "stopping_distance": 0.0,
            "auto_braking": true,
            "auto_repath": true,
            "avoidance_priority": 50,
            "avoidance_radius": 0.5
        }))?;
        assert_eq!(
            legacy, default,
            "old JSON payloads keep positional defaults"
        );

        let velocity: NavAgentElement = serde_json::from_value(serde_json::json!({
            "avoidance_mode": "velocity_obstacle",
            "avoidance_time_horizon": 3.0,
            "avoidance_strength": 0.5,
            "neighbor_distance": 6.0
        }))?;
        assert_eq!(velocity.avoidance_mode, NavAvoidanceMode::VelocityObstacle);
        assert_eq!(velocity.avoidance_time_horizon, 3.0);
        assert_eq!(velocity.avoidance_strength, 0.5);
        assert_eq!(velocity.neighbor_distance, 6.0);
        assert!(velocity.valid());
        assert_eq!(
            serde_json::to_value(velocity)?["avoidance_mode"],
            "velocity_obstacle"
        );
        assert_eq!(
            serde_json::from_value::<NavAgentElement>(serde_json::to_value(velocity)?)?,
            velocity
        );
        assert!(
            serde_json::from_value::<NavAgentElement>(
                serde_json::json!({"avoidance_mode": "bogus"})
            )
            .is_err()
        );

        let minimum = NavAgentElement {
            avoidance_time_horizon: MIN_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
            avoidance_strength: MIN_NAV_AGENT_AVOIDANCE_STRENGTH,
            neighbor_distance: MIN_NAV_AGENT_NEIGHBOR_DISTANCE,
            ..default
        };
        let maximum = NavAgentElement {
            avoidance_time_horizon: MAX_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
            avoidance_strength: MAX_NAV_AGENT_AVOIDANCE_STRENGTH,
            neighbor_distance: MAX_NAV_AGENT_NEIGHBOR_DISTANCE,
            ..default
        };
        assert!(minimum.valid());
        assert!(maximum.valid());
        for invalid in [
            NavAgentElement {
                avoidance_time_horizon: 0.0,
                ..default
            },
            NavAgentElement {
                avoidance_time_horizon: 0.49,
                ..default
            },
            NavAgentElement {
                avoidance_time_horizon: 10.01,
                ..default
            },
            NavAgentElement {
                avoidance_time_horizon: f32::NAN,
                ..default
            },
            NavAgentElement {
                avoidance_strength: -0.01,
                ..default
            },
            NavAgentElement {
                avoidance_strength: 1.01,
                ..default
            },
            NavAgentElement {
                avoidance_strength: f32::NAN,
                ..default
            },
            NavAgentElement {
                neighbor_distance: 0.49,
                ..default
            },
            NavAgentElement {
                neighbor_distance: 32.01,
                ..default
            },
            NavAgentElement {
                neighbor_distance: f32::NAN,
                ..default
            },
        ] {
            assert!(!invalid.valid(), "{invalid:?}");
        }

        let mut scene = open_floor_scene(8, 1)?;
        let owner = spawn_owner(&mut scene, [0.5, 0.5], [8, 1], [7.5, 0.5])?;
        scene.insert_component(
            owner,
            NavAgentElement {
                avoidance_time_horizon: 0.0,
                ..default
            },
        )?;
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(crate::navigation::SceneNavigationError::AuthoredNavAgent)
        ));
        Ok(())
    }

    #[test]
    fn single_agent_velocity_obstacle_matches_positional_tick_for_tick() -> TestResult {
        fn run(
            mode: Option<NavAvoidanceMode>,
        ) -> Result<Vec<(f64, [f64; 2], f64)>, Box<dyn std::error::Error>> {
            const CELLS: usize = 12;
            let mut scene = open_floor_scene(CELLS, 1)?;
            let owner = spawn_owner(&mut scene, [0.5, 0.5], [CELLS, 1], [11.5, 0.5])?;
            let mut agent = NavAgentElement {
                speed: 3.0,
                acceleration: 6.0,
                angular_speed: 0.0,
                stopping_distance: 0.5,
                auto_braking: true,
                ..Default::default()
            };
            if let Some(mode) = mode {
                agent.avoidance_mode = mode;
            }
            scene.insert_component(owner, agent)?;
            let grid = open_grid(&scene, CELLS, 1)?;
            let mut physics = CharacterPhysics::new(&scene, 1, 16);
            let mut input = crate::player_input()?;
            let mut followers = [grid.follower(
                &scene,
                owner,
                Cell { x: 0, y: 0 },
                Cell { x: CELLS - 1, y: 0 },
                256,
            )?];
            let mut trace = Vec::new();
            let mut ticks = 0;
            while !followers[0].is_finished() && ticks < 2000 {
                step_navigation_followers(
                    &mut physics,
                    &mut scene,
                    &mut input,
                    DT,
                    &mut followers,
                )?;
                trace.push((
                    followers[0].current_speed(),
                    followers[0].current_velocity(),
                    scene.local(owner)?.translation.x as f64,
                ));
                ticks += 1;
            }
            assert!(followers[0].is_finished(), "single agent never finished");
            assert!(ticks < 2000);
            Ok(trace)
        }
        let positional = run(None)?;
        let explicit_positional = run(Some(NavAvoidanceMode::Positional))?;
        let velocity = run(Some(NavAvoidanceMode::VelocityObstacle))?;
        assert_eq!(positional, explicit_positional);
        assert_eq!(
            positional, velocity,
            "a lone velocity-obstacle agent must follow the unchanged route plan"
        );
        Ok(())
    }

    #[test]
    fn equal_priority_head_on_uses_slice_order_tie_break_and_finishes() -> TestResult {
        let result = run_head_on(
            NavAvoidanceMode::VelocityObstacle,
            (50, 50),
            0.5,
            8.0,
            2.0,
            1.0,
            0.0,
            0.0,
        )?;
        assert!(
            result.finished.iter().all(|finished| *finished),
            "{result:?}"
        );
        assert!(result.min_distance > 1.0, "{result:?}");
        assert!(
            result.deviations[0] < 1e-6,
            "the earlier equal-priority follower holds its course: {result:?}"
        );
        assert!(
            result.deviations[1] > 0.05,
            "the later equal-priority follower yields: {result:?}"
        );
        assert!(
            result.max_step <= 3.0 * DT + 1e-4,
            "step exceeded speed*dt budget: {result:?}"
        );
        assert!(result.max_speed <= 3.0 + 1e-9, "{result:?}");
        assert!(result.ticks < 4000);

        let repeat = run_head_on(
            NavAvoidanceMode::VelocityObstacle,
            (50, 50),
            0.5,
            8.0,
            2.0,
            1.0,
            0.0,
            0.0,
        )?;
        assert_eq!(result.final_positions, repeat.final_positions);
        assert_eq!(result.min_distance, repeat.min_distance);
        assert_eq!(result.ticks, repeat.ticks);
        Ok(())
    }

    #[test]
    fn priority_controls_who_yields_in_head_on_pass() -> TestResult {
        let first = run_head_on(
            NavAvoidanceMode::VelocityObstacle,
            (0, 100),
            0.5,
            8.0,
            2.0,
            1.0,
            0.0,
            0.0,
        )?;
        assert!(first.finished.iter().all(|finished| *finished), "{first:?}");
        assert!(first.min_distance > 1.0, "{first:?}");
        assert!(
            first.deviations[0] < 1e-6,
            "highest priority must hold its course: {first:?}"
        );
        assert!(first.deviations[1] > 0.05, "{first:?}");

        let mirrored = run_head_on(
            NavAvoidanceMode::VelocityObstacle,
            (100, 0),
            0.5,
            8.0,
            2.0,
            1.0,
            0.0,
            0.0,
        )?;
        assert!(mirrored.finished.iter().all(|finished| *finished));
        assert!(mirrored.deviations[1] < 1e-6, "{mirrored:?}");
        assert!(mirrored.deviations[0] > 0.05, "{mirrored:?}");
        assert!(mirrored.min_distance > 1.0, "{mirrored:?}");
        Ok(())
    }

    #[test]
    fn crossing_agents_avoid_with_equal_and_weighted_priorities() -> TestResult {
        let equal = run_crossing((50, 50), 8.0, 2.0)?;
        assert!(equal.finished.iter().all(|finished| *finished), "{equal:?}");
        assert!(equal.min_distance > 1.0, "{equal:?}");
        assert!(
            equal.deviations[0] < 1e-6 && equal.deviations[1] > 0.05,
            "the slice-order tie-break gives the first follower right of way: {equal:?}"
        );
        assert!(equal.max_step <= 3.0 * DT + 1e-4, "{equal:?}");

        let repeat = run_crossing((50, 50), 8.0, 2.0)?;
        assert_eq!(equal.ticks, repeat.ticks);
        assert_eq!(equal.min_distance, repeat.min_distance);
        assert_eq!(equal.deviations, repeat.deviations);

        let weighted = run_crossing((0, 100), 8.0, 2.0)?;
        assert!(
            weighted.finished.iter().all(|finished| *finished),
            "{weighted:?}"
        );
        assert!(weighted.min_distance > 1.0, "{weighted:?}");
        assert!(
            weighted.deviations[0] < 1e-6,
            "highest priority crossing agent must hold its course: {weighted:?}"
        );
        assert!(weighted.deviations[1] > 0.05, "{weighted:?}");

        let reversed = run_crossing((100, 0), 8.0, 2.0)?;
        assert!(
            reversed.finished.iter().all(|finished| *finished),
            "{reversed:?}"
        );
        assert!(reversed.min_distance > 1.0, "{reversed:?}");
        assert!(
            reversed.deviations[1] < 1e-6,
            "the highest priority crossing agent must hold its course: {reversed:?}"
        );
        assert!(reversed.deviations[0] > 0.05, "{reversed:?}");

        let defaults = run_crossing(
            (50, 50),
            DEFAULT_NAV_AGENT_NEIGHBOR_DISTANCE,
            DEFAULT_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
        )?;
        assert!(
            defaults.finished.iter().all(|finished| *finished),
            "{defaults:?}"
        );
        assert!(defaults.min_distance > 1.0, "{defaults:?}");
        Ok(())
    }

    #[test]
    fn mode_toggle_and_strength_trade_progress_for_avoidance() -> TestResult {
        let positional = run_head_on(
            NavAvoidanceMode::Positional,
            (50, 50),
            0.5,
            8.0,
            2.0,
            1.0,
            0.0,
            0.0,
        )?;
        assert!(positional.finished.iter().all(|finished| *finished));
        assert!(
            positional.min_distance > 0.8,
            "legacy positional separation is preserved: {positional:?}"
        );

        let avoided = run_head_on(
            NavAvoidanceMode::VelocityObstacle,
            (50, 50),
            0.5,
            8.0,
            2.0,
            1.0,
            0.0,
            0.0,
        )?;
        assert!(avoided.finished.iter().all(|finished| *finished));
        assert!(
            avoided.min_distance > positional.min_distance,
            "velocity mode should give more clearance than positional: avoided {avoided:?}, positional {positional:?}"
        );
        assert!(
            avoided.deviations[0] < 1e-6 && avoided.deviations[1] > 0.05,
            "slice order gives the first equal-priority follower right of way: {avoided:?}"
        );

        let disabled = run_head_on(
            NavAvoidanceMode::VelocityObstacle,
            (50, 50),
            0.5,
            8.0,
            2.0,
            0.0,
            0.0,
            0.0,
        )?;
        assert!(disabled.finished.iter().all(|finished| *finished));
        assert!(
            disabled
                .deviations
                .iter()
                .all(|deviation| *deviation < 1e-9),
            "strength 0 must keep the preferred straight path: {disabled:?}"
        );
        assert!(disabled.min_distance < 0.5, "{disabled:?}");

        let half = run_head_on(
            NavAvoidanceMode::VelocityObstacle,
            (50, 50),
            0.5,
            8.0,
            2.0,
            0.5,
            0.0,
            0.0,
        )?;
        assert!(half.finished.iter().all(|finished| *finished));
        assert!(
            half.deviations[0] < 1e-6 && half.deviations[1] > 0.01,
            "half strength should still deviate: {half:?}"
        );
        assert!(
            half.deviations[1] < avoided.deviations[1] - 1e-9,
            "half strength must deviate less than full strength: half {half:?}, full {avoided:?}"
        );
        Ok(())
    }

    #[test]
    fn zero_horizon_is_rejected_and_minimum_horizon_still_avoids() -> TestResult {
        let invalid = NavAgentElement {
            avoidance_time_horizon: 0.0,
            avoidance_mode: NavAvoidanceMode::VelocityObstacle,
            ..Default::default()
        };
        assert!(!invalid.valid());
        let mut scene = open_floor_scene(8, 1)?;
        let owner = spawn_owner(&mut scene, [0.5, 0.5], [8, 1], [7.5, 0.5])?;
        scene.insert_component(owner, invalid)?;
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(crate::navigation::SceneNavigationError::AuthoredNavAgent)
        ));

        let minimum = run_head_on(
            NavAvoidanceMode::VelocityObstacle,
            (50, 50),
            0.5,
            8.0,
            MIN_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
            1.0,
            0.0,
            0.0,
        )?;
        assert!(
            minimum.finished.iter().all(|finished| *finished),
            "{minimum:?}"
        );
        assert!(minimum.min_distance > 1.0, "{minimum:?}");
        assert!(
            minimum.deviations[0] < 1e-6 && minimum.deviations[1] > 0.05,
            "{minimum:?}"
        );
        Ok(())
    }

    #[test]
    fn default_horizon_strength_and_neighbor_distance_avoid_head_on() -> TestResult {
        let result = run_head_on(
            NavAvoidanceMode::VelocityObstacle,
            (50, 50),
            0.5,
            DEFAULT_NAV_AGENT_NEIGHBOR_DISTANCE,
            DEFAULT_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
            DEFAULT_NAV_AGENT_AVOIDANCE_STRENGTH,
            0.0,
            0.0,
        )?;
        assert!(
            result.finished.iter().all(|finished| *finished),
            "{result:?}"
        );
        assert!(result.min_distance > 1.0, "{result:?}");
        assert!(
            result.deviations[0] < 1e-6 && result.deviations[1] > 0.05,
            "{result:?}"
        );
        assert!(result.max_step <= 3.0 * DT + 1e-4, "{result:?}");
        Ok(())
    }

    #[test]
    fn velocity_obstacle_keeps_acceleration_stopping_and_speed_bounds() -> TestResult {
        let result = run_head_on(
            NavAvoidanceMode::VelocityObstacle,
            (50, 50),
            0.5,
            8.0,
            2.0,
            1.0,
            8.0,
            0.5,
        )?;
        assert!(
            result.finished.iter().all(|finished| *finished),
            "{result:?}"
        );
        assert!(result.min_distance > 1.0, "{result:?}");
        assert!(
            result.deviations[0] < 1e-6 && result.deviations[1] > 0.05,
            "{result:?}"
        );
        assert!(
            result.max_step <= 3.0 * DT + 1e-4,
            "step exceeded speed*dt budget: {result:?}"
        );
        assert!(result.max_speed <= 3.0 + 1e-9, "{result:?}");
        for distance in result.final_goal_distance {
            assert!(
                (distance - 0.5).abs() < 0.01,
                "final approach must stop at stopping_distance: {result:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn thirty_two_velocity_agents_flow_with_bounded_steps() -> TestResult {
        const COLS: usize = 8;
        const ROWS: usize = 4;
        const WIDTH: usize = 20;
        const DEPTH: usize = 4;
        let mut scene =
            open_floor_scene_centered(WIDTH, DEPTH, [WIDTH as f32 / 2.0, DEPTH as f32 / 2.0])?;
        let mut owners = Vec::new();
        let mut cells = Vec::new();
        for row in 0..ROWS {
            for col in 0..COLS {
                let owner = spawn_owner(
                    &mut scene,
                    [0.5 + col as f32, 0.5 + row as f32],
                    [WIDTH, DEPTH],
                    [12.5 + col as f64, 0.5 + row as f64],
                )?;
                // Spacing 1 m > clearance 0.85 m: the flow is collision-free
                // without interactions, so this test exercises the 32-agent
                // bounded-work path rather than crowd deadlock recovery.
                scene.insert_component(owner, velocity_agent(50, 0.4, 0.5, 2.0, 1.0, 0.0, 0.0))?;
                owners.push(owner);
                cells.push((
                    Cell { x: col, y: row },
                    Cell {
                        x: 12 + col,
                        y: row,
                    },
                ));
            }
        }
        let grid = open_grid(&scene, WIDTH, DEPTH)?;
        let mut followers = Vec::with_capacity(owners.len());
        for (owner, (start, goal)) in owners.iter().zip(cells.iter()) {
            followers.push(grid.follower(&scene, *owner, *start, *goal, 256)?);
        }
        let mut physics = CharacterPhysics::new(&scene, 64, 64);
        let mut input = crate::player_input()?;
        let mut previous = Vec::with_capacity(owners.len());
        for owner in &owners {
            previous.push(scene.local_translation_f64(*owner)?);
        }
        let mut max_step = 0.0_f64;
        let mut ticks = 0;
        while ticks < 600 && !followers.iter().all(NavigationFollower::is_finished) {
            step_navigation_followers(&mut physics, &mut scene, &mut input, DT, &mut followers)?;
            for (index, owner) in owners.iter().enumerate() {
                let position = scene.local_translation_f64(*owner)?;
                max_step = max_step
                    .max((position.x - previous[index].x).hypot(position.z - previous[index].z));
                assert!(
                    (position.z - previous[index].z).abs() < 1e-6,
                    "lane {index} drifted sideways: {position:?}"
                );
                previous[index] = position;
            }
            ticks += 1;
        }
        assert!(
            followers.iter().all(NavigationFollower::is_finished),
            "32-agent flow did not finish within {ticks} ticks"
        );
        assert!(ticks < 600);
        assert!(
            max_step <= 3.0 * DT + 1e-4,
            "step exceeded speed*dt budget: {max_step}"
        );
        for (index, owner) in owners.iter().enumerate() {
            let position = scene.local_translation_f64(*owner)?;
            let column = index % COLS;
            let row = index / COLS;
            assert!(
                (position.x - (12.5 + column as f64)).abs() < 1e-4,
                "agent {index} goal x mismatch: {position:?}"
            );
            assert!(
                (position.z - (0.5 + row as f64)).abs() < 1e-4,
                "agent {index} goal z mismatch: {position:?}"
            );
        }
        Ok(())
    }
}
