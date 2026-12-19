//! Owns runtime play state independently of the authoring document.
use std::time::Instant;
use voxy_gameplay::CharacterPhysics;
use voxy_input::InputMap;
use voxy_scene::{SceneDocument, SceneGraph, SceneSimulation};
mod navigation;
pub(crate) use navigation::{PlayNavigation, PlayNavigationDiagnostics};
#[derive(Debug)]
pub(super) struct PlaySession {
    pub(super) playing: Option<SceneDocument>,
    pub(super) simulation_time: Instant,
    pub(super) triggers: Option<voxy_gameplay::TriggerTracker>,
    pub(super) triggers_2d: Option<voxy_gameplay::Scene2dTriggerTracker>,
    pub(super) simulation: Option<SceneSimulation>,
    pub(super) animations: crate::animation_runtime::AnimationRuntime,
    pub(super) angular_motion: Option<voxy_gameplay::AngularMotionBatch>,
    pub(super) simulation_ticks: u64,
    pub(super) follow_camera: Option<crate::follow_camera::FollowRuntime>,
    pub(super) liquid_optics: Vec<Option<[f32; 4]>>,
    pub(super) liquid: Option<voxy_gameplay::SceneLiquidRuntime>,
    pub(super) physics: Option<CharacterPhysics>,
    pub(super) physics_2d: Option<voxy_gameplay::Scene2dPhysics>,
    pub(super) animation_2d: Option<voxy_gameplay::Scene2dAnimation>,
    pub(super) video: Option<voxy_gameplay::SceneVideoRuntime>,
    pub(super) particles: Option<voxy_gameplay::ParticleSystem>,
    pub(super) decals: Option<voxy_gameplay::SceneDecals>,
    pub(super) physics_3d: Option<voxy_gameplay::Scene3dPhysics>,
    pub(super) player_input: InputMap,
    pub(super) key_map: voxy_player::desktop::DesktopKeys,
    pub(super) ui_actions: Option<voxy_gameplay::UiActionHandlers>,
    pub(super) navigation: PlayNavigation,
}

impl PlaySession {
    pub(super) fn stop_simulation(
        &mut self,
        scene: &mut SceneGraph,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(mut simulation) = self.simulation.take() {
            simulation.stop(scene)?;
        }
        self.navigation.reset();
        Ok(())
    }
    pub(super) fn stop(
        &mut self,
        scene: &mut SceneGraph,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let stopped = self.stop_simulation(scene);
        self.playing = None;
        self.simulation_ticks = 0;
        self.follow_camera = None;
        self.physics = None;
        self.physics_2d = None;
        self.animation_2d = None;
        self.video = None;
        self.particles = None;
        self.decals = None;
        self.physics_3d = None;
        self.triggers = None;
        self.triggers_2d = None;
        self.liquid = None;
        self.liquid_optics.clear();
        self.animations.clear();
        self.angular_motion = None;
        self.ui_actions = None;
        self.navigation.reset();
        self.player_input = voxy_gameplay::player_input_with_gamepad()?;
        self.key_map = default_key_map();
        stopped
    }
}

pub(super) use voxy_player::desktop::default_key_map;

pub(crate) mod checkpoint;
