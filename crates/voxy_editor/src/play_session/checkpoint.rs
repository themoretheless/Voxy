//! Complete PlaySession participant. App audio/resources/UI routing remain outer owners.
use super::*;
use crate::{
    animation_runtime::checkpoint::AnimationRuntimeCheckpoint, camera::ViewportCamera,
    follow_camera::FollowRuntimeCheckpoint,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use voxy_animation::{AnimationClip, PropertyClip};
use voxy_gameplay::{
    AngularMotionCheckpoint, CharacterPhysicsCheckpoint, GameplayCheckpointLimits,
    Scene2dAnimation, Scene2dAnimationCheckpoint, Scene2dPhysics, Scene2dPhysicsCheckpoint,
    Scene3dPhysics, Scene3dPhysicsCheckpoint, SceneDecalsCheckpoint, SceneLiquidCheckpoint,
    SceneLiquidCheckpointLimits, SceneLiquidWireLimits, SceneVideoRuntime, UiActionCheckpoint,
    UiActionCheckpointLimits, UiActionCheckpointRegistry,
};
#[cfg(test)]
use voxy_input::Control;
use voxy_model::ModelAsset;
use voxy_scene::{
    BehaviorCheckpointRegistry, ComponentRegistry, LoadedScene, SceneCheckpointView,
    SceneSimulationCheckpoint,
};
type Error = Box<dyn std::error::Error>;
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlayCheckpointLimits {
    pub core: GameplayCheckpointLimits,
    pub portable_simulation: Option<voxy_scene::SimulationLimits>,
    pub max_angular_motions: usize,
    pub max_optical_materials: usize,
    pub ui: UiActionCheckpointLimits,
    pub liquid: SceneLiquidCheckpointLimits,
    pub liquid_wire: SceneLiquidWireLimits,
}
use voxy_player::desktop::save::{NavigationFollowerCheckpoint, validate_navigation_followers};
use voxy_player::desktop::{DesktopKeys, SavedKeyMapping};

#[allow(dead_code)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlaySessionCheckpoint {
    version: u32,
    compatibility: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    authoring: Option<SceneDocument>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scene: Option<SceneSimulationCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    idle_scene: Option<SceneDocument>,
    animations: AnimationRuntimeCheckpoint,
    angular: Option<AngularMotionCheckpoint>,
    ticks: u64,
    camera: ViewportCamera,
    follow: Option<FollowRuntimeCheckpoint>,
    optics: Vec<Option<[u32; 4]>>,
    liquid: Option<Vec<u8>>,
    physics: Option<CharacterPhysicsCheckpoint>,
    /// Per-follower cursor/speed state for staged `NavAgentElement` followers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    navigation_followers: Vec<NavigationFollowerCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    physics_2d: Option<Scene2dPhysicsCheckpoint>,
    /// Active 2D trigger pairs; absent in legacy checkpoints (empty state).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    triggers_2d: Option<voxy_gameplay::Scene2dTriggerCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    animation_2d: Option<Scene2dAnimationCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    video: Option<voxy_gameplay::SceneVideoRuntimeCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    physics_3d: Option<Scene3dPhysicsCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decals: Option<SceneDecalsCheckpoint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    key_map: Vec<SavedKeyMapping>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    triggers: Vec<[voxy_scene::ObjectId; 2]>,
    input: String,
    ui: Option<UiActionCheckpoint>,
}
fn checkpoint_animation_2d(
    animation: Option<&Scene2dAnimation>,
    identify: impl Fn(voxy_scene::NodeId) -> Option<voxy_scene::ObjectId>,
    max_bytes: usize,
) -> Result<Option<Scene2dAnimationCheckpoint>, voxy_gameplay::GameplayError> {
    animation
        .filter(|animation| !animation.is_empty())
        .map(|animation| animation.checkpoint(identify, max_bytes))
        .transpose()
}

fn checkpoint_video(
    video: Option<&SceneVideoRuntime>,
    identify: impl Fn(voxy_scene::NodeId) -> Option<voxy_scene::ObjectId>,
    max_bytes: usize,
) -> Result<Option<voxy_gameplay::SceneVideoRuntimeCheckpoint>, voxy_gameplay::GameplayError> {
    video
        .filter(|video| !video.is_empty())
        .map(|video| video.checkpoint(identify, max_bytes))
        .transpose()
}

/// One fresh scene and its matching PlaySession. Host must stage all outer owners
/// before moving this unit into App. Dropping a failed candidate does not touch live state.
#[allow(dead_code)]
#[derive(Debug)]
pub(crate) struct PreparedPlaySession {
    pub scene: LoadedScene,
    pub play: PlaySession,
    pub camera: ViewportCamera,
}
#[allow(dead_code)]
impl PlaySession {
    #[expect(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub(crate) fn checkpoint(
        &self,
        scene: &SceneCheckpointView<'_>,
        registry: &ComponentRegistry,
        compatibility: &str,
        camera: &ViewportCamera,
        identify_model: impl Fn(&Arc<ModelAsset>) -> Option<String>,
        identify_clip: impl Fn(&Arc<AnimationClip>, Option<&Arc<PropertyClip>>) -> Option<String>,
        limits: PlayCheckpointLimits,
    ) -> Result<PlaySessionCheckpoint, Error> {
        let Self {
            playing,
            simulation_time: _,
            triggers,
            triggers_2d,
            simulation,
            animations,
            angular_motion,
            simulation_ticks,
            follow_camera,
            liquid_optics,
            liquid,
            physics,
            physics_2d,
            animation_2d,
            video,
            particles: _,
            decals,
            physics_3d,
            player_input,
            key_map,
            ui_actions,
            navigation,
        } = self;
        let bindings = voxy_gameplay::extend_checkpoint_identity_bindings(scene)?;
        let extended = SceneCheckpointView::new(scene.graph, bindings)?;
        let scene = &extended;
        let (version, authoring, saved_scene, idle_scene) = match (playing, simulation) {
            (Some(authoring), Some(simulation)) => (
                1,
                Some(authoring.clone()),
                Some(simulation.checkpoint_view(scene, registry, limits.core.max_bytes)?),
                None,
            ),
            (None, None) => (2, None, None, Some(scene.capture(registry)?)),
            _ => return Err("inconsistent Play lifecycle checkpoint".into()),
        };
        let identify = |node| scene.identity(node).cloned();
        let saved_triggers_2d = triggers_2d
            .as_ref()
            .filter(|tracker| !tracker.is_empty())
            .map(|tracker| tracker.checkpoint(scene))
            .transpose()?;
        let saved_navigation_followers = if playing.is_some() {
            navigation.checkpoint_followers(identify)?
        } else {
            Vec::new()
        };
        let (saved_physics_2d, saved_physics_3d) =
            checkpoint_body_solvers(physics_2d.as_ref(), physics_3d.as_ref(), &identify)?;
        let saved_animation_2d =
            checkpoint_animation_2d(animation_2d.as_ref(), identify, limits.core.max_bytes)?;
        let saved_video = checkpoint_video(video.as_ref(), identify, limits.core.max_bytes)?;
        let saved_decals = if playing.is_some() {
            decals
                .as_ref()
                .map(|decals| {
                    decals.checkpoint(
                        scene.graph,
                        |node| scene.identity(node).cloned(),
                        limits.core.max_bytes,
                    )
                })
                .transpose()?
        } else {
            None
        };
        let saved = PlaySessionCheckpoint {
            version,
            compatibility: compatibility.into(),
            authoring,
            scene: saved_scene,
            idle_scene,
            animations: animations.checkpoint(
                scene.graph,
                identify,
                identify_model,
                identify_clip,
                limits.core.max_bytes,
            )?,
            angular: angular_motion
                .as_ref()
                .map(voxy_gameplay::AngularMotionBatch::checkpoint),
            ticks: *simulation_ticks,
            camera: camera.clone(),
            follow: follow_camera
                .as_ref()
                .map(|follow| follow.checkpoint(camera, identify))
                .transpose()?,
            optics: liquid_optics
                .iter()
                .map(|o| o.map(|v| v.map(f32::to_bits)))
                .collect(),
            liquid: liquid
                .as_ref()
                .map(|liquid| {
                    liquid
                        .checkpoint(scene.graph, identify)?
                        .to_bytes(limits.liquid_wire.max_bytes)
                })
                .transpose()?,
            physics: physics
                .as_ref()
                .map(|physics| physics.checkpoint(scene.graph, identify))
                .transpose()?,
            navigation_followers: saved_navigation_followers,
            physics_2d: saved_physics_2d,
            triggers_2d: saved_triggers_2d,
            animation_2d: saved_animation_2d,
            video: saved_video,
            physics_3d: saved_physics_3d,
            decals: saved_decals,
            key_map: key_map.checkpoint(),
            triggers: triggers
                .as_ref()
                .map(|tracker| tracker.checkpoint(scene))
                .transpose()?
                .unwrap_or_default(),
            input: voxy_gameplay::encode_input_checkpoint(
                &player_input.checkpoint(),
                limits.core.max_bytes,
                limits.core.max_actions,
                limits.core.max_bindings,
            )?,
            ui: ui_actions
                .as_ref()
                .map(|ui| ui.checkpoint(scene.graph, identify, limits.ui))
                .transpose()?,
        };
        saved.to_json(limits.core.max_bytes)?;
        Ok(saved)
    }
}
#[allow(dead_code)]
impl PlaySessionCheckpoint {
    fn validate_envelope(&self) -> Result<(), Error> {
        let valid_mode = matches!(
            (self.version, &self.authoring, &self.scene, &self.idle_scene),
            (1, Some(_), Some(_), None) | (2, None, None, Some(_))
        );
        if !valid_mode
            || self.compatibility.is_empty()
            || self.compatibility.len() > 1024
            || (self.scene.is_none() && !self.triggers.is_empty())
            || self.triggers.len() > voxy_gameplay::MAX_TRIGGER_PAIRS
            || (self.scene.is_none() && self.triggers_2d.is_some())
            || self
                .triggers_2d
                .as_ref()
                .is_some_and(|saved| saved.pairs.len() > voxy_gameplay::MAX_TRIGGER_PAIRS_2D)
            || !self.camera.valid()
            || (self.liquid.is_none() && !self.optics.is_empty())
            || (self.version == 2 && self.decals.is_some())
            || (self.scene.is_none() && !self.navigation_followers.is_empty())
            || validate_navigation_followers(&self.navigation_followers).is_err()
            || self
                .video
                .as_ref()
                .is_some_and(|video| video.validate().is_err())
            || self
                .decals
                .as_ref()
                .is_some_and(|decals| decals.validate().is_err())
        {
            return Err("invalid Play checkpoint envelope".into());
        }
        Ok(())
    }
    pub(crate) fn to_json(&self, max_bytes: usize) -> Result<String, Error> {
        self.validate_envelope()?;
        let json = serde_json::to_string(self)?;
        if json.len() > max_bytes {
            return Err("Play checkpoint byte budget".into());
        }
        Ok(json)
    }
    /// The host also bounds its underlying file read. This prepares no live state.
    pub(crate) fn from_json(json: &str, max_bytes: usize) -> Result<Self, Error> {
        if json.len() > max_bytes {
            return Err("Play checkpoint byte budget".into());
        }
        let saved: Self = serde_json::from_str(json)?;
        saved.validate_envelope()?;
        Ok(saved)
    }
    #[expect(
        clippy::too_many_lines,
        clippy::too_many_arguments,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub(crate) fn prepare(
        &self,
        compatibility: &str,
        registry: &ComponentRegistry,
        behaviors: &BehaviorCheckpointRegistry,
        ui_codecs: &UiActionCheckpointRegistry,
        resolve_model: impl Fn(&str) -> Option<Arc<ModelAsset>>,
        resolve_clip: impl Fn(&str) -> Option<(Arc<AnimationClip>, Option<Arc<PropertyClip>>)>,
        limits: PlayCheckpointLimits,
    ) -> Result<PreparedPlaySession, Error> {
        if self.compatibility != compatibility {
            return Err("incompatible Play checkpoint".into());
        }
        self.to_json(limits.core.max_bytes)?;
        if self.optics.len() > limits.max_optical_materials {
            return Err("Play optical material budget".into());
        }
        // Stop must remain possible after loading, with the same component schemas.
        if let Some(authoring) = &self.authoring {
            authoring.load(registry, limits.core.scene_capacity)?;
        }
        let (mut scene, simulation) = match (&self.scene, &self.idle_scene) {
            (Some(saved), None) => {
                // Only profiles explicitly admitted by the host are eligible.
                // A later editor save retains the exact queue policy on reload.
                let profile = limits
                    .portable_simulation
                    .filter(|portable| portable.max_commands == saved.command_capacity())
                    .unwrap_or(limits.core.simulation);
                let (scene, simulation) = saved.prepare(
                    registry,
                    behaviors,
                    profile,
                    limits.core.scene_capacity,
                    limits.core.max_bytes,
                )?;
                (scene, Some(simulation))
            }
            (None, Some(saved)) => (saved.load(registry, limits.core.scene_capacity)?, None),
            _ => return Err("invalid Play checkpoint lifecycle".into()),
        };
        let resolve = |id: &voxy_scene::ObjectId| scene.resolve(id);
        let animations = self.animations.prepare(
            &scene.graph,
            resolve,
            resolve_model,
            resolve_clip,
            limits.core.max_bytes,
        )?;
        let angular_motion = self
            .angular
            .map(|angular| angular.prepare(&scene.graph, limits.max_angular_motions))
            .transpose()?;
        let follow = self
            .follow
            .as_ref()
            .map(|follow| follow.prepare(&scene.graph, resolve))
            .transpose()?;
        if let Some((_, view)) = &follow
            && serde_json::to_vec(view)? != serde_json::to_vec(&self.camera)?
        {
            return Err("inconsistent saved follow camera".into());
        }
        let liquid = self
            .liquid
            .as_ref()
            .map(|bytes| {
                SceneLiquidCheckpoint::from_bytes(bytes, limits.liquid_wire)?.prepare(
                    &scene.graph,
                    resolve,
                    limits.liquid,
                )
            })
            .transpose()?;
        let optics: Vec<_> = self
            .optics
            .iter()
            .map(|o| o.map(|v| v.map(f32::from_bits)))
            .collect();
        if optics.iter().flatten().any(|v| {
            v.iter().any(|x| !x.is_finite()) || v[..3].iter().any(|x| *x < 0.) || v[3] < 1.
        }) {
            return Err("invalid saved liquid optics".into());
        }
        let physics = self
            .physics
            .as_ref()
            .map(|saved| {
                let mut physics = CharacterPhysics::new(
                    &scene.graph,
                    limits.core.max_bodies,
                    limits.core.max_colliders,
                );
                physics.restore_checkpoint(&scene.graph, saved, resolve)?;
                Ok::<_, voxy_gameplay::PhysicsError>(physics)
            })
            .transpose()?;
        let triggers = if self.triggers.is_empty() {
            None
        } else {
            Some(voxy_gameplay::TriggerTracker::from_checkpoint(
                &scene,
                &self.triggers,
            )?)
        };
        // A running session always restores a tracker: an absent (legacy)
        // 2D checkpoint is the empty pair set, so a currently overlapping
        // pair enters on the first continued tick. Idle sessions stay tracker-
        // free because their graph is replaced before the next Play start.
        let triggers_2d = if self.scene.is_some() {
            let view = scene.checkpoint_view();
            Some(voxy_gameplay::Scene2dTriggerTracker::from_checkpoint(
                &view,
                self.triggers_2d.as_ref(),
                voxy_gameplay::MAX_TRIGGER_PAIRS_2D,
            )?)
        } else {
            None
        };
        let mut player_input = InputMap::new(limits.core.max_actions, limits.core.max_bindings);
        player_input.restore_checkpoint(&voxy_gameplay::decode_input_checkpoint(
            &self.input,
            limits.core.max_bytes,
            limits.core.max_actions,
            limits.core.max_bindings,
        )?)?;
        // Last participant is intentionally fallible; a late codec/reference error
        // drops this entire private candidate instead of publishing a partial load.
        let ui_actions = self
            .ui
            .as_ref()
            .map(|ui| ui_codecs.prepare(&scene.graph, ui, resolve, limits.ui))
            .transpose()?;
        let physics_2d = match &self.physics_2d {
            Some(saved) => {
                let mut physics = Scene2dPhysics::build(&scene.graph, 256)?;
                physics.restore(saved, |id| scene.resolve(id))?;
                physics.validate_scene_positions(&scene.graph)?;
                Some(physics)
            }
            None => None,
        };
        let mut animation_2d = Scene2dAnimation::build(&scene.graph)?;
        if let Some(saved) = &self.animation_2d {
            animation_2d.restore(&scene.graph, saved, |id| scene.resolve(id), 256)?;
        }
        let physics_3d = match &self.physics_3d {
            Some(saved) => {
                let mut physics =
                    Scene3dPhysics::build_with_joints(&scene.graph, 512, |id| scene.resolve(id))?;
                physics.restore(saved, |id| scene.resolve(id))?;
                physics.validate_scene_positions(&scene.graph)?;
                Some(physics)
            }
            None => None,
        };
        let key_map = DesktopKeys::restore(&self.key_map, &player_input)?;
        let decals = match &self.decals {
            Some(saved) => {
                voxy_gameplay::SceneDecals::restore(&scene.graph, saved, |id| scene.resolve(id))?
            }
            None => voxy_gameplay::SceneDecals::build(&scene.graph)?,
        };
        let mut navigation = PlayNavigation::default();
        if self.scene.is_some() {
            navigation.adopt(&scene.graph, |id| scene.resolve(id))?;
            navigation.restore_followers(&self.navigation_followers, |id| scene.resolve(id))?;
        }
        let video_owners: Vec<_> = scene
            .graph
            .nodes()
            .filter_map(|(node, _, _)| {
                scene
                    .identity(node)
                    .cloned()
                    .map(|identity| (identity, node))
            })
            .collect();
        let mut video = SceneVideoRuntime::new(64);
        if let Some(saved) = &self.video {
            video.restore(&mut scene.graph, saved, |id| {
                video_owners
                    .iter()
                    .find_map(|(candidate, node)| (candidate == id).then_some(*node))
            })?;
        }
        Ok(PreparedPlaySession {
            camera: self.camera.clone(),
            play: PlaySession {
                playing: self.authoring.clone(),
                simulation_time: Instant::now(),
                simulation,
                triggers,
                triggers_2d,
                animations,
                angular_motion,
                simulation_ticks: self.ticks,
                follow_camera: follow.map(|(runtime, _)| runtime),
                liquid_optics: optics,
                liquid,
                physics,
                physics_2d,
                animation_2d: Some(animation_2d),
                video: Some(video),
                particles: Some(voxy_gameplay::ParticleSystem::build(&scene.graph, 4096)?),
                decals: Some(decals),
                physics_3d,
                player_input,
                key_map,
                ui_actions,
                navigation,
            },
            scene,
        })
    }
}

fn checkpoint_body_solvers(
    physics_2d: Option<&Scene2dPhysics>,
    physics_3d: Option<&Scene3dPhysics>,
    identify: &impl Fn(voxy_scene::NodeId) -> Option<voxy_scene::ObjectId>,
) -> Result<
    (
        Option<Scene2dPhysicsCheckpoint>,
        Option<Scene3dPhysicsCheckpoint>,
    ),
    Error,
> {
    Ok((
        physics_2d
            .map(|physics| physics.checkpoint(identify))
            .transpose()?,
        physics_3d
            .map(|physics| physics.checkpoint(identify))
            .transpose()?,
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use voxy_scene::{ObjectId, SceneCommand, Transform};
    use winit::{event::ElementState, keyboard::KeyCode};
    pub(crate) fn limits() -> PlayCheckpointLimits {
        PlayCheckpointLimits {
            portable_simulation: None,
            core: GameplayCheckpointLimits {
                simulation: voxy_scene::SimulationLimits {
                    fixed_step: 1. / 120.,
                    max_steps: 8,
                    max_behaviors: 8,
                    max_commands: 32,
                },
                scene_capacity: 16,
                max_bodies: 8,
                max_colliders: 8,
                max_actions: 128,
                max_bindings: 128,
                max_bytes: 8 * 1024 * 1024,
            },
            max_angular_motions: 8,
            max_optical_materials: 8,
            ui: UiActionCheckpointLimits {
                max_events: 8,
                max_handlers: 8,
                max_commands_per_event: 8,
                max_bytes: 100000,
            },
            liquid: SceneLiquidCheckpointLimits {
                liquid: physics::liquid::LiquidStateCheckpointLimits {
                    core: physics::liquid::LiquidCheckpointLimits {
                        max_particles: 256,
                        max_materials: 4,
                        max_pairs: 200000,
                        max_neighbor_checks: 2000000,
                        max_substeps: 1024,
                    },
                    max_boundary_samples: 128,
                    max_interfaces: 8,
                    max_species: 8,
                    max_name_bytes: 1024,
                    max_reaction_attempts: 4096,
                },
                max_sources: 8,
                max_bodies: 8,
                max_pulses_per_source: 16,
                max_binding_entries: 128,
            },
            liquid_wire: SceneLiquidWireLimits {
                max_bytes: 1000000,
                max_allocation_bytes: 1000000,
                max_values: 1000000,
                liquid: physics::liquid::LiquidWireLimits {
                    max_bytes: 1000000,
                    max_allocation_bytes: 1000000,
                    max_values: 1000000,
                },
            },
        }
    }
    #[derive(Debug, Serialize, Deserialize)]
    struct Counter {
        ticks: u64,
    }
    impl voxy_scene::Behavior for Counter {
        fn checkpoint(
            &self,
        ) -> Result<voxy_scene::BehaviorState, voxy_scene::BehaviorCheckpointError> {
            voxy_scene::BehaviorState::json("play.counter.v1", self)
        }
        fn fixed_update(&mut self, _: &mut SceneGraph, _: voxy_scene::NodeId, _: f64) {
            self.ticks += 1;
        }
    }
    struct Clicks(u64);
    impl voxy_gameplay::UiActionHandler for Clicks {
        fn dispatch(
            &mut self,
            _: &SceneGraph,
            _: &voxy_gameplay::UiActionEvent,
            _: &mut voxy_scene::SceneCommands,
        ) -> Result<(), voxy_gameplay::GameplayError> {
            self.0 += 1;
            Ok(())
        }
        fn checkpoint(
            &self,
            _: &dyn Fn(voxy_scene::NodeId) -> Option<ObjectId>,
        ) -> Result<voxy_gameplay::UiActionState, voxy_gameplay::GameplayError> {
            voxy_gameplay::UiActionState::new(
                "play.clicks.v1".into(),
                self.0.to_le_bytes().to_vec(),
            )
        }
    }
    fn codecs() -> (
        ComponentRegistry,
        BehaviorCheckpointRegistry,
        UiActionCheckpointRegistry,
    ) {
        let mut components = crate::editor_component_registry().unwrap();
        crate::register_game_checkpoint_components(&mut components).unwrap();
        let mut behaviors = BehaviorCheckpointRegistry::default();
        behaviors.register::<Counter>("play.counter.v1").unwrap();
        let mut ui = UiActionCheckpointRegistry::default();
        ui.register("play.clicks.v1", |bytes, _| {
            Ok(Box::new(Clicks(u64::from_le_bytes(
                bytes.try_into().map_err(|_| "invalid clicks")?,
            ))))
        })
        .unwrap();
        (components, behaviors, ui)
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn fixture(registry: &ComponentRegistry) -> (PreparedPlaySession, Arc<ModelAsset>) {
        let mut scene = SceneDocument {
            version: 1,
            objects: Vec::new(),
        }
        .load(registry, 16)
        .unwrap();
        for (name, position) in [
            ("player", [0., 1.5, 0.]),
            ("floor", [0., -0.1, 0.]),
            ("angular", [3., 1., 0.]),
            ("source", [10., 3., 0.]),
            ("button", [0.; 3]),
            ("animated", [4., 0., 0.]),
        ] {
            let node = scene
                .graph
                .spawn(
                    None,
                    Transform {
                        translation: glam::Vec3::from_array(position),
                        ..Default::default()
                    },
                )
                .unwrap();
            scene.identify(node, ObjectId(name.into())).unwrap();
        }
        let player = scene.resolve(&ObjectId("player".into())).unwrap();
        scene
            .graph
            .insert_component(
                player,
                voxy_gameplay::CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 1.,
                    gravity: -9.8,
                    jump_speed: 3.,
                },
            )
            .unwrap();
        let floor = scene.resolve(&ObjectId("floor".into())).unwrap();
        scene
            .graph
            .insert_component(
                floor,
                voxy_gameplay::BoxCollider {
                    half_extents: [5., 0.1, 5.],
                },
            )
            .unwrap();
        let angular = scene.resolve(&ObjectId("angular".into())).unwrap();
        scene
            .graph
            .insert_component(
                angular,
                voxy_gameplay::AngularMotion {
                    axis: [0., 1., 0.],
                    radians_per_second: 0.73,
                },
            )
            .unwrap();
        let source = scene.resolve(&ObjectId("source".into())).unwrap();
        scene
            .graph
            .insert_component(
                source,
                voxy_gameplay::LiquidSource {
                    pulses: vec![voxy_gameplay::LiquidPulse {
                        start_s: 0.,
                        duration_s: 1.,
                        volume_m3: 0.00001,
                        speed_m_s: 1.,
                    }],
                    density_kg_m3: 1000.,
                    particle_volume_m3: 0.00001,
                    nozzle_radius_m: 0.001,
                    direction: [1., 0., 0.],
                    material_asset: "water".into(),
                },
            )
            .unwrap();
        let button = scene.resolve(&ObjectId("button".into())).unwrap();
        scene
            .graph
            .insert_component(
                button,
                voxy_gameplay::UiElement {
                    origin: [0.; 2],
                    size: [1.; 2],
                    color: [1.; 4],
                    layer: 0,
                    enabled: true,
                    action: Some("click".into()),
                    text: None,
                },
            )
            .unwrap();
        let model = Arc::new(
            ModelAsset::parse(
                include_bytes!("../../../voxy_render/examples/assets/root-pivot-turn.glb"),
                &[],
                voxy_model::ModelLimits::default(),
            )
            .unwrap(),
        );
        let animated = scene.resolve(&ObjectId("animated".into())).unwrap();
        scene
            .graph
            .insert_component(
                animated,
                crate::ModelInstance {
                    asset: voxy_assets::AssetId("turn".into()),
                },
            )
            .unwrap();
        scene
            .graph
            .insert_component(
                animated,
                crate::ModelAnimation {
                    root_motion_axes: [false; 3],
                    root_motion_rotation: false,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut simulation = SceneSimulation::new(&scene.graph, limits().core.simulation).unwrap();
        simulation
            .attach(&mut scene.graph, button, Counter { ticks: 0 })
            .unwrap();
        let mut ui = voxy_gameplay::UiActionHandlers::new(&scene.graph, 8, 8, 8);
        ui.register_checkpointable("click".into(), Clicks(0))
            .unwrap();
        let liquid = voxy_gameplay::SceneLiquidRuntime::new(
            &scene.graph,
            vec![("water".into(), physics::liquid::Material::WATER)],
            physics::liquid::Config {
                gravity: [0.; 3],
                max_particles: 256,
                max_pairs: 200000,
                max_neighbor_checks: 2000000,
                max_substeps: 1024,
                ..Default::default()
            },
            8,
        )
        .unwrap();
        let play = PlaySession {
            playing: Some(scene.capture(registry).unwrap()),
            simulation_time: Instant::now(),
            simulation: Some(simulation),
            triggers: None,
            triggers_2d: None,
            animations: Default::default(),
            angular_motion: Some(voxy_gameplay::AngularMotionBatch::new(&scene.graph, 8).unwrap()),
            simulation_ticks: 0,
            follow_camera: None,
            liquid_optics: vec![Some([0.2, 0.1, 0.05, 1.333])],
            liquid: Some(liquid),
            physics: Some(CharacterPhysics::new(&scene.graph, 8, 8)),
            physics_2d: None,
            animation_2d: None,
            video: None,
            particles: None,
            decals: Some(voxy_gameplay::SceneDecals::build(&scene.graph).unwrap()),
            physics_3d: None,
            player_input: voxy_gameplay::player_input().unwrap(),
            key_map: super::default_key_map(),
            ui_actions: Some(ui),
            navigation: Default::default(),
        };
        (
            PreparedPlaySession {
                scene,
                play,
                camera: ViewportCamera::default(),
            },
            model,
        )
    }
    fn advance(game: &mut PreparedPlaySession, model: &Arc<ModelAsset>, dt: f64) {
        let PreparedPlaySession { scene, play, .. } = game;
        let play_simulation = play.simulation.as_mut().unwrap();
        for result in play
            .ui_actions
            .as_mut()
            .unwrap()
            .dispatch(&scene.graph, play_simulation.commands())
            .unwrap()
        {
            result.unwrap();
        }
        play_simulation
            .advance_with(&mut scene.graph, dt, |graph, step| {
                play.angular_motion
                    .as_mut()
                    .unwrap()
                    .fixed_step(graph, step)?;
                play.physics
                    .as_mut()
                    .unwrap()
                    .fixed_step(graph, &mut play.player_input, step)?;
                play.liquid.as_mut().unwrap().tick(graph, step, None)?;
                play.simulation_ticks += 1;
                Ok::<_, Box<dyn std::error::Error>>(())
            })
            .unwrap();
        let models = std::collections::BTreeMap::from([(
            voxy_assets::AssetId("turn".into()),
            model.clone(),
        )]);
        play.animations = play
            .animations
            .prepare_wall(&scene.graph, &models, dt)
            .unwrap();
        play.player_input.finish_frame();
    }
    fn capture(
        game: &PreparedPlaySession,
        model: &Arc<ModelAsset>,
        registry: &ComponentRegistry,
    ) -> PlaySessionCheckpoint {
        let view = game.scene.checkpoint_view();
        game.play
            .checkpoint(
                &view,
                registry,
                "test/project/resources/adapter-v1",
                &game.camera,
                |asset| Arc::ptr_eq(asset, model).then(|| "model-v1".into()),
                |clip, _| {
                    model
                        .animations
                        .iter()
                        .position(|candidate| Arc::ptr_eq(candidate, clip))
                        .map(|i| format!("clip-{i}"))
                },
                limits(),
            )
            .unwrap()
    }
    #[test]
    fn idle_session_checkpoint_restores_without_starting_simulation() {
        let (registry, behaviors, ui) = codecs();
        let (mut original, model) = fixture(&registry);
        original.play.playing = None;
        original.play.simulation = None;
        original.play.key_map.insert(
            winit::keyboard::KeyCode::KeyQ as u32,
            Control {
                device: 0,
                code: 999,
            },
        );
        let saved = capture(&original, &model, &registry);
        let json = saved.to_json(limits().core.max_bytes).unwrap();
        let decoded = PlaySessionCheckpoint::from_json(&json, limits().core.max_bytes).unwrap();
        let (running_game, running_model) = fixture(&registry);
        let running = capture(&running_game, &running_model, &registry);
        for (authoring, scene, idle_scene, version) in [
            (running.authoring.clone(), None, saved.idle_scene.clone(), 2),
            (None, running.scene.clone(), saved.idle_scene.clone(), 2),
            (None, None, None, 2),
            (None, None, saved.idle_scene.clone(), 1),
            (
                running.authoring.clone(),
                running.scene.clone(),
                saved.idle_scene.clone(),
                1,
            ),
        ] {
            let mut invalid = saved.clone();
            invalid.authoring = authoring;
            invalid.scene = scene;
            invalid.idle_scene = idle_scene;
            invalid.version = version;
            assert!(invalid.to_json(limits().core.max_bytes).is_err());
            let malformed = serde_json::to_string(&invalid).unwrap();
            assert!(PlaySessionCheckpoint::from_json(&malformed, limits().core.max_bytes).is_err());
        }
        let restored = decoded
            .prepare(
                "test/project/resources/adapter-v1",
                &registry,
                &behaviors,
                &ui,
                |key| (key == "model-v1").then(|| model.clone()),
                |key| {
                    key.strip_prefix("clip-")
                        .and_then(|n| n.parse::<usize>().ok())
                        .and_then(|n| model.animations.get(n))
                        .map(|clip| (clip.clone(), None))
                },
                limits(),
            )
            .unwrap();
        assert!(restored.play.playing.is_none());
        assert!(restored.play.simulation.is_none());
        assert_eq!(
            restored
                .play
                .key_map
                .bindings()
                .get(&(winit::keyboard::KeyCode::KeyQ as u32))
                .map(|control| control.code),
            Some(999)
        );
        assert_eq!(
            capture(&restored, &model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap(),
            json
        );
    }
    #[test]
    fn play_checkpoint_rebinds_trigger_pairs_without_replaying_enter() {
        use voxy_gameplay::{BoxCollider, BoxTrigger, TriggerPhase, TriggerTracker};

        let (registry, behaviors, ui) = codecs();
        let (mut original, model) = fixture(&registry);
        let a = ObjectId("button".into());
        let b = ObjectId("animated".into());
        let trigger = original.scene.resolve(&a).unwrap();
        let collider = original.scene.resolve(&b).unwrap();
        let scene = &mut original.scene.graph;
        scene
            .set_local(collider, scene.local(trigger).unwrap())
            .unwrap();
        scene
            .insert_component(
                trigger,
                BoxTrigger {
                    half_extents: [0.5; 3],
                },
            )
            .unwrap();
        scene
            .insert_component(
                collider,
                BoxCollider {
                    half_extents: [0.5; 3],
                },
            )
            .unwrap();
        let mut tracker = TriggerTracker::new(scene, voxy_gameplay::MAX_TRIGGER_PAIRS).unwrap();
        assert!(
            tracker
                .sample_tick(scene, None)
                .unwrap()
                .iter()
                .any(|event| { event.collider == collider && event.phase == TriggerPhase::Enter })
        );
        original.play.triggers = Some(tracker);

        let saved = capture(&original, &model, &registry);
        original.scene.graph.remove_subtree(collider).unwrap();
        let retired = capture(&original, &model, &registry);
        let load = |saved: PlaySessionCheckpoint| {
            let json = saved.to_json(limits().core.max_bytes).unwrap();
            let saved = PlaySessionCheckpoint::from_json(&json, limits().core.max_bytes).unwrap();
            saved
                .prepare(
                    "test/project/resources/adapter-v1",
                    &registry,
                    &behaviors,
                    &ui,
                    |key| (key == "model-v1").then(|| model.clone()),
                    |_| None,
                    limits(),
                )
                .unwrap()
        };
        let mut resumed = load(saved);
        let trigger = resumed.scene.resolve(&a).unwrap();
        let collider = resumed.scene.resolve(&b).unwrap();
        let tracker = resumed.play.triggers.as_mut().unwrap();
        assert!(tracker.contains(trigger, collider));
        assert!(
            tracker
                .sample_tick(&resumed.scene.graph, None)
                .unwrap()
                .is_empty()
        );
        resumed.scene.graph.set_active(collider, false).unwrap();
        assert_eq!(
            tracker.sample_tick(&resumed.scene.graph, None).unwrap(),
            [voxy_gameplay::TriggerEvent {
                trigger,
                collider,
                phase: TriggerPhase::Exit
            }]
        );
        let mut resumed = load(retired);
        let trigger = resumed.scene.resolve(&a).unwrap();
        let collider = resumed.scene.reserved_node(&b).unwrap();
        assert!(resumed.scene.resolve(&b).is_none());
        let tracker = resumed.play.triggers.as_mut().unwrap();
        assert_eq!(
            tracker.sample_tick(&resumed.scene.graph, None).unwrap(),
            [voxy_gameplay::TriggerEvent {
                trigger,
                collider,
                phase: TriggerPhase::Exit
            }]
        );
        assert!(
            tracker
                .sample_tick(&resumed.scene.graph, None)
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "2D trigger checkpoint roundtrip covers continuation, legacy absence and tamper rejection"
    )]
    fn play_checkpoint_rebinds_2d_trigger_pairs_without_replaying_enter() {
        use voxy_gameplay::{
            BoxTrigger2D, MAX_TRIGGER_PAIRS_2D, RigidBody2D, Scene2dTriggerCheckpoint,
            Scene2dTriggerTracker, TriggerEvent, TriggerPhase,
        };

        let (registry, behaviors, ui) = codecs();
        let (mut original, model) = fixture(&registry);
        let empty = capture(&original, &model, &registry);
        assert!(
            !empty
                .to_json(limits().core.max_bytes)
                .unwrap()
                .contains("triggers_2d"),
            "empty 2D trigger state must be skipped for legacy byte compatibility"
        );
        let a = ObjectId("button".into());
        let b = ObjectId("animated".into());
        let trigger = original.scene.resolve(&a).unwrap();
        let collider = original.scene.resolve(&b).unwrap();
        let scene = &mut original.scene.graph;
        let mut local = scene.local(collider).unwrap();
        local.translation = glam::Vec3::ZERO;
        scene.set_local(collider, local).unwrap();
        scene
            .insert_component(
                trigger,
                BoxTrigger2D {
                    half_extents: [0.5, 0.5],
                    enabled: true,
                },
            )
            .unwrap();
        scene
            .insert_component(
                collider,
                RigidBody2D {
                    size: [0.5, 0.5],
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.5,
                },
            )
            .unwrap();
        original.play.physics_2d = Some(Scene2dPhysics::build(&original.scene.graph, 256).unwrap());
        let mut tracker =
            Scene2dTriggerTracker::new(&original.scene.graph, MAX_TRIGGER_PAIRS_2D).unwrap();
        let enter_2d = |trigger, collider| TriggerEvent {
            trigger,
            collider,
            phase: TriggerPhase::Enter,
        };
        let exit_2d = |trigger, collider| TriggerEvent {
            trigger,
            collider,
            phase: TriggerPhase::Exit,
        };
        assert_eq!(
            tracker.update(&original.scene.graph).unwrap(),
            [enter_2d(trigger, collider)]
        );
        original.play.triggers_2d = Some(tracker);

        let saved = capture(&original, &model, &registry);
        assert_eq!(
            saved.triggers_2d.as_ref().unwrap().pairs,
            vec![[a.clone(), b.clone()]]
        );
        let json = saved.to_json(limits().core.max_bytes).unwrap();
        assert!(json.contains("\"triggers_2d\""), "{json}");
        let prepare = |saved: &PlaySessionCheckpoint| {
            saved.prepare(
                "test/project/resources/adapter-v1",
                &registry,
                &behaviors,
                &ui,
                |key| (key == "model-v1").then(|| model.clone()),
                |_| None,
                limits(),
            )
        };
        let mut resumed = prepare(&saved).unwrap();
        let trigger = resumed.scene.resolve(&a).unwrap();
        let collider = resumed.scene.resolve(&b).unwrap();
        let tracker = resumed.play.triggers_2d.as_mut().unwrap();
        assert!(tracker.contains(trigger, collider));
        assert!(tracker.update(&resumed.scene.graph).unwrap().is_empty());
        // The restored pair exits exactly once when the body moves away...
        let mut local = resumed.scene.graph.local(collider).unwrap();
        local.translation = glam::Vec3::new(4., 0., 0.);
        resumed.scene.graph.set_local(collider, local).unwrap();
        assert_eq!(
            tracker.update(&resumed.scene.graph).unwrap(),
            [exit_2d(trigger, collider)]
        );
        assert!(tracker.update(&resumed.scene.graph).unwrap().is_empty());
        // ...and re-enters exactly once when it returns to the overlap.
        let mut local = resumed.scene.graph.local(collider).unwrap();
        local.translation = glam::Vec3::ZERO;
        resumed.scene.graph.set_local(collider, local).unwrap();
        assert_eq!(
            tracker.update(&resumed.scene.graph).unwrap(),
            [enter_2d(trigger, collider)]
        );

        // A legacy checkpoint without `triggers_2d` starts from the empty pair
        // state, so the current overlap enters on the next update.
        let mut legacy_value = serde_json::to_value(&saved).unwrap();
        legacy_value.as_object_mut().unwrap().remove("triggers_2d");
        let legacy: PlaySessionCheckpoint = serde_json::from_value(legacy_value).unwrap();
        let mut legacy = prepare(&legacy).unwrap();
        let trigger = legacy.scene.resolve(&a).unwrap();
        let collider = legacy.scene.resolve(&b).unwrap();
        let tracker = legacy.play.triggers_2d.as_mut().unwrap();
        assert!(tracker.is_empty());
        assert_eq!(
            tracker.update(&legacy.scene.graph).unwrap(),
            [enter_2d(trigger, collider)]
        );

        // A participant removed while its pair is live still produces the
        // pending Exit with the old durable handle after checkpoint restore.
        let mut removed = prepare(&saved).unwrap();
        let removed_collider = removed.scene.resolve(&b).unwrap();
        removed
            .scene
            .graph
            .remove_subtree(removed_collider)
            .unwrap();
        removed.play.physics_2d = None;
        let retired = capture(&removed, &model, &registry);
        assert_eq!(
            retired.triggers_2d.as_ref().unwrap().pairs,
            vec![[a.clone(), b.clone()]]
        );
        let mut retired = prepare(&retired).unwrap();
        let trigger = retired.scene.resolve(&a).unwrap();
        let collider = retired.scene.reserved_node(&b).unwrap();
        assert!(retired.scene.resolve(&b).is_none());
        let tracker = retired.play.triggers_2d.as_mut().unwrap();
        assert_eq!(
            tracker.update(&retired.scene.graph).unwrap(),
            [exit_2d(trigger, collider)]
        );

        // Tampered pair data fails either envelope validation (pair capacity)
        // or the tracker's identity/duplicate/self/version restore checks.
        let mut tampered = saved.clone();
        tampered.triggers_2d = Some(Scene2dTriggerCheckpoint {
            version: 1,
            pairs: vec![[ObjectId("ghost".into()), b.clone()]],
        });
        assert!(prepare(&tampered).is_err());
        for bad_pairs in [
            vec![[a.clone(), a.clone()]],
            vec![[a.clone(), b.clone()], [a.clone(), b.clone()]],
        ] {
            let mut tampered = saved.clone();
            tampered.triggers_2d = Some(Scene2dTriggerCheckpoint {
                version: 1,
                pairs: bad_pairs,
            });
            assert!(prepare(&tampered).is_err());
        }
        let mut tampered = saved.clone();
        tampered.triggers_2d.as_mut().unwrap().version = 2;
        assert!(prepare(&tampered).is_err());
        let mut tampered = saved.clone();
        tampered.triggers_2d = Some(Scene2dTriggerCheckpoint {
            version: 1,
            pairs: vec![[a.clone(), b.clone()]; MAX_TRIGGER_PAIRS_2D + 1],
        });
        assert!(tampered.to_json(limits().core.max_bytes).is_err());
        assert!(prepare(&tampered).is_err());
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn full_play_record_rebuilds_scene_and_continues_120_frames_with_late_failure_atomicity() {
        let (registry, behaviors, ui) = codecs();
        let (mut original, model) = fixture(&registry);
        for _ in 0..17 {
            advance(&mut original, &model, 0.019);
        }
        original
            .play
            .player_input
            .event(voxy_gameplay::RIGHT, 0.375)
            .unwrap();
        original
            .play
            .player_input
            .event(voxy_gameplay::JUMP, 1.)
            .unwrap();
        original
            .play
            .player_input
            .event(voxy_gameplay::JUMP, 0.)
            .unwrap();
        let button = original.scene.resolve(&ObjectId("button".into())).unwrap();
        original
            .play
            .ui_actions
            .as_mut()
            .unwrap()
            .enqueue(
                &original.scene.graph,
                voxy_gameplay::UiActionEvent {
                    owner: button,
                    action: "click".into(),
                },
            )
            .unwrap();
        original
            .play
            .simulation
            .as_mut()
            .unwrap()
            .commands()
            .push(SceneCommand::SetActive(button, false))
            .unwrap();
        let saved = capture(&original, &model, &registry);
        let json = saved.to_json(limits().core.max_bytes).unwrap();
        let saved = PlaySessionCheckpoint::from_json(&json, limits().core.max_bytes).unwrap();
        let load = |saved: &PlaySessionCheckpoint, ui: &UiActionCheckpointRegistry| {
            saved.prepare(
                "test/project/resources/adapter-v1",
                &registry,
                &behaviors,
                ui,
                |key| (key == "model-v1").then(|| model.clone()),
                |key| {
                    model
                        .animations
                        .iter()
                        .enumerate()
                        .find(|(i, _)| key == format!("clip-{i}"))
                        .map(|(_, clip)| (clip.clone(), None))
                },
                limits(),
            )
        };
        assert!(load(&saved, &UiActionCheckpointRegistry::default()).is_err());
        assert_eq!(
            capture(&original, &model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap(),
            json
        );
        let mut resumed = load(&saved, &ui).unwrap();
        assert_ne!(
            resumed.scene.graph.identity(),
            original.scene.graph.identity()
        );
        assert_eq!(
            capture(&resumed, &model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap(),
            json
        );
        for i in 0..120 {
            for game in [&mut original, &mut resumed] {
                let button = game.scene.resolve(&ObjectId("button".into())).unwrap();
                game.scene.graph.set_active(button, true).unwrap();
                game.play
                    .ui_actions
                    .as_mut()
                    .unwrap()
                    .enqueue(
                        &game.scene.graph,
                        voxy_gameplay::UiActionEvent {
                            owner: button,
                            action: "click".into(),
                        },
                    )
                    .unwrap();
                if i == 30 {
                    game.play
                        .player_input
                        .event(voxy_gameplay::JUMP, 1.)
                        .unwrap();
                }
                if i == 31 {
                    game.play
                        .player_input
                        .event(voxy_gameplay::JUMP, 0.)
                        .unwrap();
                }
            }
            let dt = [0.003, 0.019, 0.011][i % 3];
            advance(&mut original, &model, dt);
            advance(&mut resumed, &model, dt);
            assert_eq!(
                capture(&original, &model, &registry)
                    .to_json(limits().core.max_bytes)
                    .unwrap(),
                capture(&resumed, &model, &registry)
                    .to_json(limits().core.max_bytes)
                    .unwrap()
            );
        }
        assert!(original.play.simulation_ticks > 120);
        assert!(
            original
                .play
                .liquid
                .as_ref()
                .unwrap()
                .liquid()
                .particles()
                .len()
                > 32
        );
        let mut bad = saved.clone();
        bad.compatibility = "wrong".into();
        assert!(load(&bad, &ui).is_err());
        bad = saved.clone();
        bad.optics[0] = Some([f32::NAN.to_bits(); 4]);
        assert!(load(&bad, &ui).is_err());
        bad = saved.clone();
        bad.liquid.as_mut().unwrap()[0] ^= 1;
        assert!(load(&bad, &ui).is_err());
        assert!(PlaySessionCheckpoint::from_json(&json, json.len() - 1).is_err());
    }
    #[test]
    fn full_play_resources_file_owns_models_and_guards_input_physics_and_command_queues() {
        exercise_full_play_resources(false, AcceptedFrameMode::Previous);
    }
    #[test]
    #[ignore = "requires real GPU; full Play/resource file with accepted GPU frame"]
    fn full_play_resources_gpu_stages_one_runtime_and_original_accepted_frame() {
        exercise_full_play_resources(true, AcceptedFrameMode::Previous);
    }
    #[test]
    #[ignore = "requires real GPU; shared runtime/render frame restored from source-free session"]
    fn full_play_resources_gpu_restores_shared_runtime_frame_identity() {
        exercise_full_play_resources(true, AcceptedFrameMode::Shared);
    }
    #[test]
    #[ignore = "requires real GPU; equal independent runtime/render frames remain distinct"]
    fn full_play_resources_gpu_keeps_equal_independent_frames_distinct() {
        exercise_full_play_resources(true, AcceptedFrameMode::EqualIndependent);
    }
    pub(crate) fn resource_restore_limits() -> crate::app::resource_checkpoint::RestoreLimits {
        use crate::app::resource_checkpoint::RestoreLimits;
        RestoreLimits {
            catalog: crate::import::catalog_checkpoint::Limits {
                assets: Default::default(),
                inputs: voxy_assets::ImportedArchiveLimits {
                    max_inputs: crate::import::MODEL_INPUTS,
                    max_input_bytes: crate::import::MODEL_INPUT_BYTES,
                    max_archive_bytes: 64 * 1024 * 1024,
                },
                max_bytes: 128 * 1024 * 1024,
                max_catalog_assets: 256,
                max_pending: 4,
                max_source_outputs: 256,
                max_source_edges: 8192,
            },
            max_bytes: 256 * 1024 * 1024,
            max_outputs: 128,
            max_queued: 4096,
            max_sources: 257,
            max_file_bytes: crate::import::SOURCE_BYTES,
        }
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn idle_play_origin_tracks_input_preview_state_and_mode_without_starting_a_game() {
        let (registry, _, _) = codecs();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../voxy_render/examples/assets/quad.obj");
        let mut app = crate::App::new(&path, false).unwrap();
        app.tick().unwrap();
        app.begin_model_checkpoint().unwrap();
        let until = Instant::now() + std::time::Duration::from_secs(10);
        while !app.poll_model_checkpoint().unwrap() {
            assert!(Instant::now() < until);
            std::thread::yield_now();
        }
        let view = SceneCheckpointView::new(
            &app.scene,
            app.object_ids
                .iter()
                .cloned()
                .zip(app.instances.iter().copied()),
        )
        .unwrap();
        let origin = app
            .observe_play_restore_origin(
                &view,
                &registry,
                "idle-test",
                resource_restore_limits(),
                limits(),
            )
            .unwrap();
        origin
            .validate(&app, &view, &registry, "idle-test")
            .unwrap();
        app.play.simulation_time += std::time::Duration::from_nanos(1);
        origin
            .validate(&app, &view, &registry, "idle-test")
            .unwrap();
        let token = app.scene.change_token();
        app.play
            .player_input
            .event(voxy_gameplay::RIGHT, 0.5)
            .unwrap();
        assert_eq!(token, app.scene.change_token());
        assert!(
            origin
                .validate(&app, &view, &registry, "idle-test")
                .is_err()
        );
        let origin = app
            .observe_play_restore_origin(
                &view,
                &registry,
                "idle-test",
                resource_restore_limits(),
                limits(),
            )
            .unwrap();
        app.play.physics = Some(CharacterPhysics::new(&app.scene, 8, 8));
        assert!(
            origin
                .validate(&app, &view, &registry, "idle-test")
                .is_err()
        );
        let origin = app
            .observe_play_restore_origin(
                &view,
                &registry,
                "idle-test",
                resource_restore_limits(),
                limits(),
            )
            .unwrap();
        origin
            .validate(&app, &view, &registry, "idle-test")
            .unwrap();
        app.play.physics = Some(app.play.physics.take().unwrap().with_depenetration(true));
        assert!(
            origin
                .validate(&app, &view, &registry, "idle-test")
                .is_err()
        );
        let origin = app
            .observe_play_restore_origin(
                &view,
                &registry,
                "idle-test",
                resource_restore_limits(),
                limits(),
            )
            .unwrap();
        app.play.playing = Some(SceneDocument {
            version: 1,
            objects: vec![],
        });
        assert!(
            origin
                .validate(&app, &view, &registry, "idle-test")
                .is_err()
        );
        assert!(
            app.observe_play_restore_origin(
                &view,
                &registry,
                "idle-test",
                resource_restore_limits(),
                limits()
            )
            .is_err()
        );
        app.play.playing = None;
        assert!(app.play.simulation.is_none());
        assert_eq!(token, app.scene.change_token());
        app.stop_workers().unwrap();
    }
    #[derive(Debug)]
    enum AcceptedFrameMode {
        Previous,
        Shared,
        EqualIndependent,
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn exercise_full_play_resources(with_gpu: bool, frame_mode: AcceptedFrameMode) {
        let shared_frame = matches!(frame_mode, AcceptedFrameMode::Shared);
        let equal_independent = matches!(frame_mode, AcceptedFrameMode::EqualIndependent);
        let (registry, behaviors, ui) = codecs();
        let registry = Arc::new(registry);
        let (mut original, model) = fixture(&registry);
        for _ in 0..17 {
            advance(&mut original, &model, 0.019);
        }
        // The callers run side by side in one process.
        let folder = |name: &str| {
            std::env::temp_dir().join(format!(
                "voxy-play-resource-{name}-{}-{with_gpu}-{frame_mode:?}",
                std::process::id()
            ))
        };
        let (source, target_root) = (folder("source"), folder("target"));
        std::fs::create_dir(&source).unwrap();
        std::fs::create_dir(&target_root).unwrap();
        std::fs::write(
            source.join("quad.obj"),
            include_bytes!("../../../voxy_render/examples/assets/quad.obj"),
        )
        .unwrap();
        let mut app = crate::App::new(&source.join("quad.obj"), false).unwrap();
        app.tick().unwrap();
        app.begin_model_checkpoint().unwrap();
        let until = Instant::now() + std::time::Duration::from_secs(10);
        while !app.poll_model_checkpoint().unwrap() {
            assert!(Instant::now() < until);
            std::thread::yield_now();
        }
        let id = voxy_assets::AssetId("turn".into());
        let value = crate::import::EditorAsset {
            mesh: model
                .scene_meshes_frame(&model.bind_frame().unwrap())
                .unwrap()[0]
                .clone(),
            animated: Some(model.clone()),
            lod: None,
            skinned_lod: None,
            nodes: vec![],
            images: vec![],
            texture: None,
            part_lods: Default::default(),
            part_textures: Default::default(),
        };
        let value = voxy_assets::ImportInputs::new(0, 0)
            .finish(value, |_, _| unreachable!())
            .unwrap();
        let ticket = app.catalog.request(id.clone()).unwrap();
        app.catalog
            .complete_observed(&mut app.sources, &ticket, Ok(value))
            .unwrap();
        app.available.insert(id.clone());
        let resource_limits = resource_restore_limits();
        let bindings: Vec<_> = original
            .scene
            .graph
            .nodes()
            .map(|(node, _, _)| (original.scene.identity(node).unwrap().clone(), node))
            .collect();
        std::mem::swap(&mut app.scene, &mut original.scene.graph);
        std::mem::swap(&mut app.play, &mut original.play);
        std::mem::swap(&mut app.camera, &mut original.camera);
        std::fs::write(
            source.join("tone.wav"),
            crate::audio_session::checkpoint::tests::wav(),
        )
        .unwrap();
        let sound = bindings.iter().find(|(id, _)| id.0 == "button").unwrap().1;
        app.scene
            .insert_component(
                sound,
                voxy_gameplay::AudioSource {
                    asset: "tone.wav".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 0.8,
                    looping: true,
                    spatial: false,
                    near: 1.,
                    far: 5.,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        app.audio.set_play(
            crate::audio_play::AudioPlay::prepare(
                &app.scene,
                &app.authoring.authoring_project,
                None,
            )
            .unwrap(),
        );
        app.audio
            .play_mut()
            .unwrap()
            .advance(&app.scene, 7)
            .unwrap();
        let input_viewport = [128.; 2];
        let input_snapshot =
            voxy_gameplay::extract_scene_ui(&app.scene, input_viewport, 128).unwrap();
        assert!(
            app.game_ui_input
                .admit_presented(&app.scene, input_viewport, Some(&input_snapshot))
                .unwrap()
        );
        app.game_ui_input
            .key(
                &app.scene,
                input_viewport,
                KeyCode::Tab,
                ElementState::Pressed,
                false,
                false,
            )
            .unwrap();
        assert!(
            app.game_ui_input
                .key(
                    &app.scene,
                    input_viewport,
                    KeyCode::Enter,
                    ElementState::Pressed,
                    false,
                    false
                )
                .unwrap()
                .1
                .is_none()
        );
        app.resume_model_checkpoint().unwrap();
        app.begin_restore_barrier(8 * 1024 * 1024).unwrap();
        let until = Instant::now() + std::time::Duration::from_secs(10);
        while !app
            .poll_restore_barrier(|node| {
                bindings
                    .iter()
                    .find(|(_, n)| *n == node)
                    .map(|(id, _)| id.clone())
            })
            .unwrap()
        {
            assert!(Instant::now() < until);
            std::thread::yield_now();
        }
        assert!(app.restore_play_frozen());
        let view = SceneCheckpointView::new(&app.scene, bindings.clone()).unwrap();
        let mut rejected_ui = crate::ui_live::checkpoint::tests::limits();
        rejected_ui.max_bytes = 1;
        let captured_ticks = app.play.simulation_ticks;
        assert!(
            app.coordinated_play_checkpoint(
                &view,
                &registry,
                "play-resource-test-v1",
                resource_limits,
                limits(),
                rejected_ui,
            )
            .is_err()
        );
        assert!(app.restore_play_frozen());
        assert_eq!(app.play.simulation_ticks, captured_ticks);
        let mut coordinated = app
            .coordinated_play_checkpoint(
                &view,
                &registry,
                "play-resource-test-v1",
                resource_limits,
                limits(),
                crate::ui_live::checkpoint::tests::limits(),
            )
            .unwrap();
        let file_limits = crate::app::restore_barrier::file::CoordinatedFileLimits {
            max_bytes: 512 * 1024 * 1024,
            max_game_bytes: resource_limits.max_bytes,
            ui: crate::ui_live::checkpoint::tests::limits(),
            max_audio_bytes: 8 * 1024 * 1024,
            max_input_bytes: 10000,
        };
        let combined_path = target_root.join("game.voxycgr");
        coordinated.save_file(&combined_path, file_limits).unwrap();
        let original_combined = std::fs::read(&combined_path).unwrap();
        coordinated = crate::app::restore_barrier::CoordinatedPlayCheckpoint::read_file(
            &combined_path,
            file_limits,
        )
        .unwrap();
        assert_eq!(
            coordinated.to_bytes(file_limits).unwrap(),
            original_combined
        );
        let mut header_only = file_limits;
        header_only.max_bytes = 71;
        assert!(
            coordinated
                .to_bytes(header_only)
                .unwrap_err()
                .to_string()
                .contains("coordinated file byte budget")
        );
        let mut first_only = file_limits;
        first_only.max_bytes = 72
            + coordinated
                .game
                .to_bytes(resource_limits.max_bytes)
                .unwrap()
                .len();
        assert!(
            coordinated
                .to_bytes(first_only)
                .unwrap_err()
                .to_string()
                .contains("coordinated file byte budget")
        );
        let mut too_small = file_limits;
        too_small.max_bytes = original_combined.len() - 1;
        assert!(coordinated.save_file(&combined_path, too_small).is_err());
        assert_eq!(std::fs::read(&combined_path).unwrap(), original_combined);
        assert!(
            crate::app::restore_barrier::CoordinatedPlayCheckpoint::read_file(
                &combined_path,
                too_small
            )
            .is_err()
        );
        let mut corrupt = original_combined.clone();
        *corrupt.last_mut().unwrap() ^= 1;
        assert!(
            crate::app::restore_barrier::CoordinatedPlayCheckpoint::from_bytes(
                &corrupt,
                file_limits
            )
            .is_err()
        );
        let mut trailing = original_combined.clone();
        trailing.push(0);
        assert!(
            crate::app::restore_barrier::CoordinatedPlayCheckpoint::from_bytes(
                &trailing,
                file_limits
            )
            .is_err()
        );
        let reseal = |bytes: &mut Vec<u8>| {
            let mut hash = blake3::Hasher::new();
            hash.update(&bytes[8..40]);
            hash.update(&bytes[72..]);
            bytes[40..72].copy_from_slice(hash.finalize().as_bytes());
        };
        let mut invalid_length = original_combined.clone();
        invalid_length[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
        reseal(&mut invalid_length);
        assert!(
            crate::app::restore_barrier::CoordinatedPlayCheckpoint::from_bytes(
                &invalid_length,
                file_limits
            )
            .is_err()
        );
        let mut invalid_utf8 = original_combined.clone();
        *invalid_utf8.last_mut().unwrap() = 255;
        reseal(&mut invalid_utf8);
        assert!(
            crate::app::restore_barrier::CoordinatedPlayCheckpoint::from_bytes(
                &invalid_utf8,
                file_limits
            )
            .is_err()
        );
        let mut section_limit = file_limits;
        section_limit.max_game_bytes = coordinated
            .game
            .to_bytes(resource_limits.max_bytes)
            .unwrap()
            .len()
            - 1;
        assert!(
            crate::app::restore_barrier::CoordinatedPlayCheckpoint::from_bytes(
                &original_combined,
                section_limit
            )
            .is_err()
        );
        crate::import::asset_checkpoint::retain_evidence(
            "coordinated-game.voxycgr",
            &original_combined,
        );
        assert_eq!(
            coordinated
                .game
                .to_bytes(resource_limits.max_bytes)
                .unwrap(),
            app.capture_play_resources(
                &view,
                &registry,
                "play-resource-test-v1",
                resource_limits,
                limits()
            )
            .unwrap()
            .to_bytes(resource_limits.max_bytes)
            .unwrap(),
        );
        assert!(
            !coordinated
                .ui
                .to_bytes(crate::ui_live::checkpoint::tests::limits())
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            coordinated.audio.to_json(8 * 1024 * 1024).unwrap(),
            app.restore_barrier_snapshots()
                .unwrap()
                .1
                .to_json(8 * 1024 * 1024)
                .unwrap()
        );
        let options = || crate::app::restore_barrier::CoordinatedPrepare {
            compatibility: "play-resource-test-v1",
            registry: &registry,
            behaviors: &behaviors,
            ui_actions: &ui,
            root: &target_root,
            package: None,
            resources: resource_limits,
            play: limits(),
            ui: crate::ui_live::checkpoint::tests::limits(),
            max_audio_bytes: 8 * 1024 * 1024,
            restored_ui_cache: (0, 0, 0, 0),
        };
        let mut prepared_group = coordinated.prepare(options()).unwrap();
        let prepared_game = prepared_group.game.as_ref().unwrap();
        assert_ne!(
            prepared_game.game.scene.graph.identity(),
            app.scene.identity()
        );
        assert_eq!(
            prepared_game.game.play.simulation_ticks,
            app.play.simulation_ticks
        );
        assert!(prepared_group.ui.is_some() && prepared_group.audio.is_some());
        assert!(prepared_group.project.is_some());
        let target_input = prepared_group.ui_input.as_mut().unwrap();
        assert_eq!(
            target_input
                .checkpoint_historical(&prepared_game.game.scene.checkpoint_view(), 10000)
                .unwrap()
                .to_json(10000)
                .unwrap(),
            coordinated.ui_input.to_json(10000).unwrap()
        );
        let target_snapshot =
            voxy_gameplay::extract_scene_ui(&prepared_game.game.scene.graph, input_viewport, 128)
                .unwrap();
        assert!(
            target_input
                .admit_presented(
                    &prepared_game.game.scene.graph,
                    input_viewport,
                    Some(&target_snapshot)
                )
                .unwrap()
        );
        let release = target_input
            .key(
                &prepared_game.game.scene.graph,
                input_viewport,
                KeyCode::Enter,
                ElementState::Released,
                false,
                false,
            )
            .unwrap()
            .1
            .unwrap();
        assert_eq!(
            release.owner,
            prepared_game
                .game
                .scene
                .resolve(&ObjectId("button".into()))
                .unwrap()
        );
        assert_eq!(release.action, "click");
        assert!(
            target_input
                .key(
                    &prepared_game.game.scene.graph,
                    input_viewport,
                    KeyCode::Enter,
                    ElementState::Released,
                    false,
                    false
                )
                .unwrap()
                .1
                .is_none()
        );

        let source_model = prepared_game.resources.resources.models[0].clone();
        let prepared_capture = capture(&prepared_game.game, &source_model, &registry);
        assert!(
            !prepared_capture
                .to_json(limits().core.max_bytes)
                .unwrap()
                .is_empty()
        );
        for worker in prepared_group.discard() {
            worker.join().unwrap();
        }
        let bad_audio = crate::audio_session::checkpoint::AudioSessionCheckpoint::from_json(
            r#"{"version":2,"play":null}"#,
            1024,
        )
        .unwrap();
        let original_audio = std::mem::replace(&mut coordinated.audio, bad_audio);
        // Audio semantic admission is deliberately last, after model workers
        // and UI owners exist. Failure drops only the detached candidate.
        assert!(coordinated.prepare(options()).is_err());
        coordinated.audio = original_audio;
        let retry = coordinated.prepare(options()).unwrap();
        for worker in retry.discard() {
            worker.join().unwrap();
        }
        assert_eq!(app.play.simulation_ticks, captured_ticks);
        assert!(app.restore_play_frozen());
        let (_, guard) = app
            .observe_play_resources(
                &view,
                &registry,
                "play-resource-test-v1",
                resource_limits,
                limits(),
            )
            .unwrap();
        guard
            .validate(&app, &view, &registry, "play-resource-test-v1")
            .unwrap();
        let scene_change = app.scene.change_token();
        drop(view);
        let coordinated_origin = app
            .observe_coordinated_origin(
                &bindings,
                &registry,
                "play-resource-test-v1",
                resource_limits,
                limits(),
                crate::ui_live::checkpoint::tests::limits(),
            )
            .unwrap();
        let guarded = coordinated
            .prepare_guarded(options(), coordinated_origin)
            .unwrap();
        guarded
            .validate_origin(&mut app, &bindings, &registry, "play-resource-test-v1")
            .unwrap();
        app.game_ui_input.cancel();
        assert!(
            guarded
                .validate_origin(&mut app, &bindings, &registry, "play-resource-test-v1")
                .is_err()
        );
        app.game_ui_input = coordinated
            .ui_input
            .prepare_historical(
                &SceneCheckpointView::new(&app.scene, bindings.clone()).unwrap(),
                128,
                10000,
            )
            .unwrap();
        guarded
            .validate_origin(&mut app, &bindings, &registry, "play-resource-test-v1")
            .unwrap();
        let pending_input = app.play.player_input.checkpoint();
        app.play
            .player_input
            .event(voxy_gameplay::RIGHT, 0.375)
            .unwrap();
        assert!(
            guarded
                .validate_origin(&mut app, &bindings, &registry, "play-resource-test-v1")
                .is_err()
        );
        app.play
            .player_input
            .restore_checkpoint(&pending_input)
            .unwrap();
        guarded
            .validate_origin(&mut app, &bindings, &registry, "play-resource-test-v1")
            .unwrap();
        app.audio
            .set_output_mode(crate::audio_session::AudioOutputMode::Native);
        assert!(
            guarded
                .validate_origin(&mut app, &bindings, &registry, "play-resource-test-v1")
                .is_err()
        );
        app.audio
            .set_output_mode(crate::audio_session::AudioOutputMode::Offline);
        guarded
            .validate_origin(&mut app, &bindings, &registry, "play-resource-test-v1")
            .unwrap();
        for worker in guarded.discard() {
            worker.join().unwrap();
        }
        let frame = app
            .play
            .simulation
            .as_mut()
            .unwrap()
            .advance(&mut app.scene, 1e-9)
            .unwrap();
        assert_eq!(frame.time.steps, 0);
        assert_eq!(scene_change, app.scene.change_token());
        let view = SceneCheckpointView::new(&app.scene, bindings.clone()).unwrap();
        assert!(
            guard
                .validate(&app, &view, &registry, "play-resource-test-v1")
                .is_err()
        );
        let (_, guard) = app
            .observe_play_resources(
                &view,
                &registry,
                "play-resource-test-v1",
                resource_limits,
                limits(),
            )
            .unwrap();
        app.play.simulation_time += std::time::Duration::from_nanos(1);
        assert!(
            guard
                .validate(&app, &view, &registry, "play-resource-test-v1")
                .is_err()
        );
        let (_, guard) = app
            .observe_play_resources(
                &view,
                &registry,
                "play-resource-test-v1",
                resource_limits,
                limits(),
            )
            .unwrap();
        app.play
            .player_input
            .event(voxy_gameplay::RIGHT, 0.375)
            .unwrap();
        assert_eq!(scene_change, app.scene.change_token());
        assert!(
            guard
                .validate(&app, &view, &registry, "play-resource-test-v1")
                .is_err()
        );
        let (_, guard) = app
            .observe_play_resources(
                &view,
                &registry,
                "play-resource-test-v1",
                resource_limits,
                limits(),
            )
            .unwrap();
        app.play.physics = Some(app.play.physics.take().unwrap().with_depenetration(true));
        assert_eq!(scene_change, app.scene.change_token());
        assert!(
            guard
                .validate(&app, &view, &registry, "play-resource-test-v1")
                .is_err()
        );
        let (_, guard) = app
            .observe_play_resources(
                &view,
                &registry,
                "play-resource-test-v1",
                resource_limits,
                limits(),
            )
            .unwrap();
        let button = view.resolve(&ObjectId("button".into())).unwrap();
        app.play
            .ui_actions
            .as_mut()
            .unwrap()
            .enqueue(
                &app.scene,
                voxy_gameplay::UiActionEvent {
                    owner: button,
                    action: "click".into(),
                },
            )
            .unwrap();
        assert!(
            guard
                .validate(&app, &view, &registry, "play-resource-test-v1")
                .is_err()
        );
        let (_, guard) = app
            .observe_play_resources(
                &view,
                &registry,
                "play-resource-test-v1",
                resource_limits,
                limits(),
            )
            .unwrap();
        app.play
            .simulation
            .as_mut()
            .unwrap()
            .commands()
            .push(SceneCommand::SetActive(button, false))
            .unwrap();
        assert!(
            guard
                .validate(&app, &view, &registry, "play-resource-test-v1")
                .is_err()
        );
        let (mut saved, guard) = app
            .observe_play_resources(
                &view,
                &registry,
                "play-resource-test-v1",
                resource_limits,
                limits(),
            )
            .unwrap();
        guard
            .validate(&app, &view, &registry, "play-resource-test-v1")
            .unwrap();
        struct Offscreen {
            device: wgpu::Device,
            queue: wgpu::Queue,
            renderer: voxy_render::SceneRenderer,
            cache: crate::gpu_model::ResidencyCache,
            models: crate::ModelGraphics,
            animated: crate::animated_models::AnimatedModels,
            matrix: glam::Mat4,
            reference: Vec<u8>,
        }
        let gpu_context = if with_gpu {
            let instance = voxy_render::GraphicsOptions::default().create_instance();
            let adapter =
                pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
            assert_ne!(adapter.get_info().device_type, wgpu::DeviceType::Cpu);
            println!("FULL PLAY GPU {:?}", adapter.get_info());
            let (device, queue) =
                pollster::block_on(adapter.request_device(&Default::default())).unwrap();
            let renderer =
                voxy_render::SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
            let mut cache = crate::gpu_model::ResidencyCache::default();
            let publication = app.catalog.snapshot(&id).unwrap();
            let mut models = crate::ModelGraphics::upload_on(
                &renderer,
                &device,
                &queue,
                publication.value(),
                &mut cache,
            )
            .unwrap();
            models.publication = Some(publication.clone());
            let owner = view.resolve(&ObjectId("animated".into())).unwrap();
            let frame = if shared_frame || equal_independent {
                let frame = app.play.animations.frame(owner, &model).unwrap();
                if equal_independent {
                    Arc::new((*frame).clone())
                } else {
                    frame
                }
            } else {
                Arc::new(model.bind_frame().unwrap())
            };
            let mut animated = crate::animated_models::AnimatedModels::new(&renderer).unwrap();
            animated
                .restore_accepted_owner(
                    &renderer,
                    &device,
                    &queue,
                    crate::animated_models::Request {
                        publication: Some(publication.clone()),
                        owner,
                        model: model.clone(),
                        settings: app
                            .scene
                            .component::<crate::ModelAnimation>(owner)
                            .unwrap()
                            .unwrap()
                            .clone(),
                        frame: Some(frame.clone()),
                        lod: None,
                        textures: models.animated_textures.clone(),
                        texture_storage: models._images.clone(),
                    },
                    731,
                    models.geometry_bytes(),
                    cache.geometry_budget,
                )
                .unwrap();
            let mesh = &model.scene_meshes_frame(&frame).unwrap()[0];
            let points: Vec<_> = mesh
                .vertices()
                .iter()
                .map(|v| glam::Vec3::from_array(v.position))
                .collect();
            let indices = mesh.indices();
            let edge = (points[indices[1] as usize] - points[indices[0] as usize]).normalize();
            let normal = edge
                .cross(points[indices[2] as usize] - points[indices[0] as usize])
                .normalize();
            let basis = glam::Mat4::from_mat3(
                glam::Mat3::from_cols(edge, normal.cross(edge), normal).transpose(),
            );
            let mut min = glam::Vec3::splat(f32::INFINITY);
            let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
            for point in points {
                let p = basis.transform_point3(point);
                min = min.min(p);
                max = max.max(p);
            }
            let matrix = glam::Mat4::from_translation(glam::Vec3::new(0., 0., 0.5))
                * glam::Mat4::from_scale(glam::Vec3::splat(1.4 / (max - min).max_element()))
                * glam::Mat4::from_translation(-(min + max) * 0.5)
                * basis;
            let reference = crate::animated_models::tests::pixels(
                &renderer,
                &device,
                &queue,
                animated.geometries(owner).unwrap().collect(),
                matrix,
            );
            assert!(
                reference
                    .chunks_exact(4)
                    .any(|p| p[..3].iter().any(|v| *v != 0))
            );
            let gpu_sources = crate::app::resource_checkpoint::play::PlayGpuSources {
                shared_frames: app.shared_render_frame_roles(&animated, &view).unwrap(),
                preview_shared_gpu_owner: app
                    .preview_render_frame_role(&animated, |node| view.identity(node).cloned())
                    .unwrap(),
                live: crate::gpu_source_bindings::LiveSources {
                    models: vec![(id.clone(), publication)],
                    owners: animated.source_publication_owners().unwrap(),
                },
                accepted: animated
                    .checkpoint_accepted_frames(
                        |node| view.identity(node).cloned(),
                        limits().core.max_bytes,
                    )
                    .unwrap(),
            };
            assert_eq!(gpu_sources.shared_frames.len(), usize::from(shared_frame));
            saved = app
                .capture_play_resources_with_gpu(
                    &view,
                    &registry,
                    "play-resource-test-v1",
                    resource_limits,
                    limits(),
                    Some(gpu_sources),
                )
                .unwrap();
            Some(Offscreen {
                device,
                queue,
                renderer,
                cache,
                models,
                animated,
                matrix,
                reference,
            })
        } else {
            None
        };
        let current_group = crate::app::restore_barrier::CoordinatedPlayCheckpoint {
            game: saved,
            ui: app.ui_live.checkpoint(&view, file_limits.ui).unwrap(),
            audio: app.restore_barrier_snapshots().unwrap().1.clone(),
            ui_input: app
                .game_ui_input
                .checkpoint_historical(&view, file_limits.max_input_bytes)
                .unwrap(),
        };
        let current_path = target_root.join("accepted-game.voxycgr");
        current_group.save_file(&current_path, file_limits).unwrap();
        crate::import::asset_checkpoint::retain_evidence(
            "coordinated-accepted-game.voxycgr",
            &std::fs::read(&current_path).unwrap(),
        );
        let saved = current_group.game;
        let bytes = saved.to_bytes(resource_limits.max_bytes).unwrap();
        crate::import::asset_checkpoint::retain_evidence("full-play-resources.voxypgr", &bytes);
        let file = target_root.join("state.voxypgr");
        std::fs::write(&file, &bytes).unwrap();
        std::fs::remove_dir_all(&source).unwrap();
        // No source model/manifest reread: the entire group prepares against an
        // empty target root after the source project directory is gone.
        let source_free_checkpoint =
            crate::app::restore_barrier::CoordinatedPlayCheckpoint::read_file(
                &current_path,
                file_limits,
            )
            .unwrap();
        if with_gpu {
            for roles in [
                serde_json::json!([["animated", "animated"], ["animated", "animated"]]),
                serde_json::json!([["missing-runtime", "animated"]]),
                serde_json::json!([["animated", "missing-gpu"]]),
            ] {
                let mut malformed =
                    crate::app::restore_barrier::CoordinatedPlayCheckpoint::read_file(
                        &current_path,
                        file_limits,
                    )
                    .unwrap();
                let mut value = serde_json::to_value(&malformed.game).unwrap();
                value["shared_frames"] = roles;
                malformed.game = serde_json::from_value(value).unwrap();
                assert!(
                    malformed.prepare(options()).is_err(),
                    "invalid shared-frame roles were admitted"
                );
            }
            if matches!(frame_mode, AcceptedFrameMode::Previous) {
                let mut malformed =
                    crate::app::restore_barrier::CoordinatedPlayCheckpoint::read_file(
                        &current_path,
                        file_limits,
                    )
                    .unwrap();
                let mut value = serde_json::to_value(&malformed.game).unwrap();
                value["shared_frames"] = serde_json::json!([["animated", "animated"]]);
                malformed.game = serde_json::from_value(value).unwrap();
                assert!(
                    malformed.prepare(options()).is_err(),
                    "different accepted states were joined"
                );
            }
        }
        let mut source_free_group = source_free_checkpoint.prepare(options()).unwrap();
        assert_eq!(
            source_free_group.game.as_ref().unwrap().gpu.is_some(),
            with_gpu
        );
        assert_eq!(
            source_free_group
                .game
                .as_ref()
                .unwrap()
                .game
                .play
                .simulation_ticks,
            captured_ticks
        );
        let source_audio_json = source_free_checkpoint
            .audio
            .to_json(file_limits.max_audio_bytes)
            .unwrap();
        assert!(
            serde_json::from_str::<serde_json::Value>(&source_audio_json).unwrap()["play"]
                .is_object()
        );
        let mut restored_audio = crate::audio_session::AudioSession::default();
        restored_audio.checkpoint_publication().unwrap().publish(
            match source_free_group.audio.take().unwrap() {
                crate::app::restore_barrier::PreparedCoordinatedAudio::Offline(audio) => *audio,
                crate::app::restore_barrier::PreparedCoordinatedAudio::Native(_) => {
                    panic!("offline fixture")
                }
            },
        );
        let restored_scene = &source_free_group.game.as_ref().unwrap().game.scene;
        assert_eq!(
            restored_audio.play().unwrap().frames,
            app.audio.play().unwrap().frames
        );
        // Advance independent native owners after the source project is removed.
        for step in 0..120 {
            let ticks = [0, 1, 2, 5][step % 4];
            app.audio
                .play_mut()
                .unwrap()
                .advance(&app.scene, ticks)
                .unwrap();
            restored_audio
                .play_mut()
                .unwrap()
                .advance(&restored_scene.graph, ticks)
                .unwrap();
            assert_eq!(
                restored_audio.play().unwrap().frames,
                app.audio.play().unwrap().frames
            );
            assert_eq!(
                restored_audio.play().unwrap().peak.to_bits(),
                app.audio.play().unwrap().peak.to_bits()
            );
        }
        restored_audio.request_checkpoint().unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(10);
        let restored_audio_state = loop {
            if let Some(saved) = restored_audio
                .poll_checkpoint(
                    |node| restored_scene.identity(node).cloned(),
                    file_limits.max_audio_bytes,
                )
                .unwrap()
            {
                break saved;
            }
            restored_audio
                .play_mut()
                .unwrap()
                .poll_reload(&restored_scene.graph)
                .unwrap();
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        };
        let original_audio_state = app
            .audio
            .poll_checkpoint(
                |node| {
                    bindings
                        .iter()
                        .find(|(_, n)| *n == node)
                        .map(|(id, _)| id.clone())
                },
                file_limits.max_audio_bytes,
            )
            .unwrap()
            .unwrap();
        assert_eq!(
            serde_json::to_value(restored_audio_state).unwrap()["play"]["playback"],
            serde_json::to_value(original_audio_state).unwrap()["play"]["playback"]
        );
        restored_audio.close_play_audio();
        assert!(restored_audio.join_workers().is_empty());
        for worker in source_free_group.discard() {
            worker.join().unwrap();
        }

        let saved = crate::app::restore_barrier::CoordinatedPlayCheckpoint::read_file(
            &current_path,
            file_limits,
        )
        .unwrap()
        .game;
        assert_eq!(
            saved.to_bytes(resource_limits.max_bytes).unwrap(),
            std::fs::read(&file).unwrap()
        );
        assert!(
            saved
                .prepare(
                    "play-resource-test-v1",
                    &registry,
                    &behaviors,
                    &UiActionCheckpointRegistry::default(),
                    &target_root,
                    resource_limits,
                    limits()
                )
                .is_err()
        );
        let mut resumed = saved
            .prepare(
                "play-resource-test-v1",
                &registry,
                &behaviors,
                &ui,
                &target_root,
                resource_limits,
                limits(),
            )
            .unwrap();
        let restored_model = resumed
            .resources
            .resources
            .catalog
            .snapshot(&id)
            .unwrap()
            .value()
            .animated
            .as_ref()
            .unwrap()
            .clone();
        assert!(!Arc::ptr_eq(&restored_model, &model));
        assert!(Arc::ptr_eq(
            &restored_model,
            &resumed.resources.resources.models[0]
        ));
        assert!(Arc::ptr_eq(
            &restored_model,
            &resumed.game.play.animations.checkpoint_model_roots()[0]
        ));
        assert_ne!(resumed.game.scene.graph.identity(), app.scene.identity());
        let mut staged_gpu = None;
        if let Some(context) = &gpu_context {
            let live = context.models.geometry_bytes() + context.animated.allocation_bytes();
            let target_gpu = || crate::gpu_model::batch::UploadTarget {
                renderer: &context.renderer,
                device: &context.device,
                queue: &context.queue,
                cache: &context.cache,
                live_geometry: live,
                replaced_geometry: live,
            };
            let outer = context
                .device
                .push_error_scope(wgpu::ErrorFilter::Validation);
            let source_before = app
                .capture_play_resources(
                    &view,
                    &registry,
                    "play-resource-test-v1",
                    resource_limits,
                    limits(),
                )
                .unwrap()
                .to_bytes(resource_limits.max_bytes)
                .unwrap();
            let cache_before = context.cache.state();
            let mut constrained = context.cache.fork_for_upload();
            constrained.geometry_budget = live;
            let rejected = saved
                .prepare(
                    "play-resource-test-v1",
                    &registry,
                    &behaviors,
                    &ui,
                    &target_root,
                    resource_limits,
                    limits(),
                )
                .unwrap();
            let (_, rejected_origin) = app
                .observe_play_resources(
                    &view,
                    &registry,
                    "play-resource-test-v1",
                    resource_limits,
                    limits(),
                )
                .unwrap();
            assert!(
                rejected
                    .stage_gpu(
                        crate::gpu_model::batch::UploadTarget {
                            cache: &constrained,
                            ..target_gpu()
                        },
                        rejected_origin
                    )
                    .is_err()
            );
            let cancelled = saved
                .prepare(
                    "play-resource-test-v1",
                    &registry,
                    &behaviors,
                    &ui,
                    &target_root,
                    resource_limits,
                    limits(),
                )
                .unwrap();
            let (_, cancelled_origin) = app
                .observe_play_resources(
                    &view,
                    &registry,
                    "play-resource-test-v1",
                    resource_limits,
                    limits(),
                )
                .unwrap();
            drop(cancelled.stage_gpu(target_gpu(), cancelled_origin).unwrap());
            assert_eq!(context.cache.state(), cache_before);
            assert_eq!(
                source_before,
                app.capture_play_resources(
                    &view,
                    &registry,
                    "play-resource-test-v1",
                    resource_limits,
                    limits()
                )
                .unwrap()
                .to_bytes(resource_limits.max_bytes)
                .unwrap()
            );
            drop(view);
            let coordinated = crate::app::restore_barrier::CoordinatedPlayCheckpoint::read_file(
                &current_path,
                file_limits,
            )
            .unwrap();
            for incomplete in [false, true] {
                let origin = app
                    .observe_coordinated_origin(
                        &bindings,
                        &registry,
                        "play-resource-test-v1",
                        resource_limits,
                        limits(),
                        file_limits.ui,
                    )
                    .unwrap();
                let mut candidate = coordinated.prepare_guarded(options(), origin).unwrap();
                if incomplete {
                    candidate.ui_input = None;
                    assert!(candidate.stage_gpu(target_gpu()).is_err());
                } else {
                    for worker in candidate.stage_gpu(target_gpu()).unwrap().discard() {
                        worker.join().unwrap();
                    }
                }
                assert_eq!(context.cache.state(), cache_before);
            }
            let origin = app
                .observe_coordinated_origin(
                    &bindings,
                    &registry,
                    "play-resource-test-v1",
                    resource_limits,
                    limits(),
                    file_limits.ui,
                )
                .unwrap();
            let unguarded = coordinated.prepare(options()).unwrap();
            assert!(unguarded.stage_gpu(target_gpu()).is_err());
            let candidate = coordinated.prepare_guarded(options(), origin).unwrap();
            let pending_group = candidate.stage_gpu(target_gpu()).unwrap();
            let ready_group = pollster::block_on(pending_group.validate()).unwrap();
            assert!(ready_group.outer.game.is_none());
            assert!(ready_group.outer.project.is_some());
            assert!(ready_group.outer.ui.is_some());
            assert!(ready_group.outer.audio.is_some());
            assert!(ready_group.outer.ui_input.is_some());
            let group_owner = ready_group
                .game
                .game
                .scene
                .resolve(&ObjectId("animated".into()))
                .unwrap();
            let group_pixels = crate::animated_models::tests::pixels(
                &context.renderer,
                &context.device,
                &context.queue,
                ready_group
                    .game
                    .gpu
                    .animated
                    .geometries(group_owner)
                    .unwrap()
                    .collect(),
                context.matrix,
            );
            assert_eq!(context.reference, group_pixels);
            let (group_model, group_accepted) = ready_group
                .game
                .gpu
                .animated
                .accepted_frame(group_owner)
                .unwrap();
            let group_runtime = ready_group
                .game
                .game
                .play
                .animations
                .frame(group_owner, group_model)
                .unwrap();
            assert_eq!(Arc::ptr_eq(group_accepted, &group_runtime), shared_frame);

            ready_group
                .validate_origin(
                    &mut app,
                    &bindings,
                    &registry,
                    "play-resource-test-v1",
                    &target_gpu(),
                )
                .unwrap();
            app.audio
                .set_output_mode(crate::audio_session::AudioOutputMode::Native);
            assert!(
                ready_group
                    .validate_origin(
                        &mut app,
                        &bindings,
                        &registry,
                        "play-resource-test-v1",
                        &target_gpu(),
                    )
                    .is_err()
            );
            app.audio
                .set_output_mode(crate::audio_session::AudioOutputMode::Offline);
            ready_group
                .validate_origin(
                    &mut app,
                    &bindings,
                    &registry,
                    "play-resource-test-v1",
                    &target_gpu(),
                )
                .unwrap();
            let original_input = app.play.player_input.checkpoint();
            app.play
                .player_input
                .event(voxy_gameplay::RIGHT, 0.625)
                .unwrap();
            assert!(
                ready_group
                    .validate_origin(
                        &mut app,
                        &bindings,
                        &registry,
                        "play-resource-test-v1",
                        &target_gpu(),
                    )
                    .is_err()
            );
            app.play
                .player_input
                .restore_checkpoint(&original_input)
                .unwrap();
            ready_group
                .validate_origin(
                    &mut app,
                    &bindings,
                    &registry,
                    "play-resource-test-v1",
                    &target_gpu(),
                )
                .unwrap();
            for worker in ready_group.discard() {
                worker.join().unwrap();
            }
            assert_eq!(context.cache.state(), cache_before);
            let view = SceneCheckpointView::new(&app.scene, bindings.clone()).unwrap();
            let pending = resumed.stage_gpu(target_gpu(), guard).unwrap();
            let ready = pollster::block_on(pending.validate()).unwrap();
            ready
                .validate_origin(
                    &app,
                    &view,
                    &registry,
                    "play-resource-test-v1",
                    &target_gpu(),
                )
                .unwrap();
            let owner = ready
                .game
                .scene
                .resolve(&ObjectId("animated".into()))
                .unwrap();
            assert_eq!(ready.gpu.scene, ready.game.scene.graph.identity());
            let accepted = ready.gpu.animated.accepted_frame(owner).unwrap().1;
            let simulated = ready
                .game
                .play
                .animations
                .frame(owner, &restored_model)
                .unwrap();
            if shared_frame {
                assert!(
                    Arc::ptr_eq(accepted, &simulated),
                    "shared runtime/render frame lost Arc identity"
                );
            } else {
                if equal_independent {
                    assert_eq!(accepted.skin_matrices, simulated.skin_matrices);
                } else {
                    assert_ne!(accepted.skin_matrices, simulated.skin_matrices);
                }
                assert!(!Arc::ptr_eq(accepted, &simulated));
            }
            let actual = crate::animated_models::tests::pixels(
                &context.renderer,
                &context.device,
                &context.queue,
                ready.gpu.animated.geometries(owner).unwrap().collect(),
                context.matrix,
            );
            assert_eq!(context.reference, actual);
            let accepted_checkpoint = ready
                .gpu
                .animated
                .checkpoint_accepted_frames(
                    |node| ready.game.scene.identity(node).cloned(),
                    limits().core.max_bytes,
                )
                .unwrap();
            assert_eq!(
                serde_json::to_value(accepted_checkpoint).unwrap()["owners"][0]["ticks"],
                731
            );

            crate::import::asset_checkpoint::retain_evidence(
                "full-play-reference.rgba",
                &context.reference,
            );
            crate::import::asset_checkpoint::retain_evidence("full-play-restored.rgba", &actual);
            let input = app.play.player_input.checkpoint();
            app.play
                .player_input
                .event(voxy_gameplay::RIGHT, 0.25)
                .unwrap();
            assert!(
                ready
                    .validate_origin(
                        &app,
                        &view,
                        &registry,
                        "play-resource-test-v1",
                        &target_gpu()
                    )
                    .is_err()
            );
            app.play.player_input.restore_checkpoint(&input).unwrap();
            ready
                .validate_origin(
                    &app,
                    &view,
                    &registry,
                    "play-resource-test-v1",
                    &target_gpu(),
                )
                .unwrap();
            // Restore the parked editor source, then load the same game from idle.
            drop(view);
            std::mem::swap(&mut app.scene, &mut original.scene.graph);
            std::mem::swap(&mut app.play, &mut original.play);
            std::mem::swap(&mut app.camera, &mut original.camera);
            assert!(app.play.playing.is_none() && app.play.simulation.is_none());
            let idle_view = SceneCheckpointView::new(
                &app.scene,
                app.object_ids
                    .iter()
                    .cloned()
                    .zip(app.instances.iter().copied()),
            )
            .unwrap();
            let idle_origin = app
                .observe_play_restore_origin(
                    &idle_view,
                    &registry,
                    "play-resource-test-v1",
                    resource_limits,
                    limits(),
                )
                .unwrap();
            idle_origin
                .validate(&app, &idle_view, &registry, "play-resource-test-v1")
                .unwrap();
            let idle_candidate = saved
                .prepare(
                    "play-resource-test-v1",
                    &registry,
                    &behaviors,
                    &ui,
                    &target_root,
                    resource_limits,
                    limits(),
                )
                .unwrap();
            let candidate_geometry = ready
                .gpu
                .models
                .values()
                .map(crate::ModelGraphics::geometry_bytes)
                .sum::<u64>()
                + ready.gpu.animated.allocation_bytes();
            let idle_target = || crate::gpu_model::batch::UploadTarget {
                live_geometry: live + candidate_geometry,
                ..target_gpu()
            };
            let idle_pending = idle_candidate
                .stage_gpu(idle_target(), idle_origin)
                .unwrap();
            let mut idle_ready = pollster::block_on(idle_pending.validate()).unwrap();
            idle_ready
                .validate_origin(
                    &app,
                    &idle_view,
                    &registry,
                    "play-resource-test-v1",
                    &idle_target(),
                )
                .unwrap();
            let idle_owner = idle_ready
                .game
                .scene
                .resolve(&ObjectId("animated".into()))
                .unwrap();
            let idle_pixels = crate::animated_models::tests::pixels(
                &context.renderer,
                &context.device,
                &context.queue,
                idle_ready
                    .gpu
                    .animated
                    .geometries(idle_owner)
                    .unwrap()
                    .collect(),
                context.matrix,
            );
            assert_eq!(context.reference, idle_pixels);
            crate::import::asset_checkpoint::retain_evidence(
                "full-play-idle-restored.rgba",
                &idle_pixels,
            );
            app.play.simulation_time += std::time::Duration::from_nanos(1);
            idle_ready
                .validate_origin(
                    &app,
                    &idle_view,
                    &registry,
                    "play-resource-test-v1",
                    &idle_target(),
                )
                .unwrap();
            let old_input = app.play.player_input.checkpoint();
            app.play
                .player_input
                .event(voxy_gameplay::RIGHT, 0.125)
                .unwrap();
            assert!(
                idle_ready
                    .validate_origin(
                        &app,
                        &idle_view,
                        &registry,
                        "play-resource-test-v1",
                        &idle_target()
                    )
                    .is_err()
            );
            app.play
                .player_input
                .restore_checkpoint(&old_input)
                .unwrap();
            idle_ready
                .validate_origin(
                    &app,
                    &idle_view,
                    &registry,
                    "play-resource-test-v1",
                    &idle_target(),
                )
                .unwrap();
            app.play.playing = Some(SceneDocument {
                version: 1,
                objects: vec![],
            });
            assert!(
                idle_ready
                    .validate_origin(
                        &app,
                        &idle_view,
                        &registry,
                        "play-resource-test-v1",
                        &idle_target()
                    )
                    .is_err()
            );
            app.play.playing = None;
            idle_ready
                .validate_origin(
                    &app,
                    &idle_view,
                    &registry,
                    "play-resource-test-v1",
                    &idle_target(),
                )
                .unwrap();
            assert!(app.play.simulation.is_none());
            idle_ready
                .resources
                .imports
                .take()
                .unwrap()
                .close()
                .join()
                .unwrap();
            idle_ready
                .resources
                .watcher
                .take()
                .unwrap()
                .close()
                .join()
                .unwrap();
            drop(idle_ready);
            drop(idle_view);
            std::mem::swap(&mut app.scene, &mut original.scene.graph);
            std::mem::swap(&mut app.play, &mut original.play);
            std::mem::swap(&mut app.camera, &mut original.camera);
            resumed = crate::app::resource_checkpoint::play::PreparedPlayResources {
                resources: ready.resources,
                game: ready.game,
                gpu: None,
                accepted_frames: None,
            };
            staged_gpu = Some(ready.gpu);
            assert!(pollster::block_on(outer.pop()).is_none());
        }
        let final_origin = app
            .observe_coordinated_origin(
                &bindings,
                &registry,
                "play-resource-test-v1",
                resource_limits,
                limits(),
                crate::ui_live::checkpoint::tests::limits(),
            )
            .unwrap();
        let until = Instant::now() + std::time::Duration::from_secs(10);
        while !app.resume_restore_barrier().unwrap() {
            assert!(Instant::now() < until);
            std::thread::yield_now();
        }

        assert!(
            final_origin
                .validate(&mut app, &bindings, &registry, "play-resource-test-v1")
                .is_err()
        );
        app.begin_restore_barrier(8 * 1024 * 1024).unwrap();
        while !app
            .poll_restore_barrier(|node| {
                bindings
                    .iter()
                    .find(|(_, n)| *n == node)
                    .map(|(id, _)| id.clone())
            })
            .unwrap()
        {
            assert!(Instant::now() < until);
            std::thread::yield_now();
        }
        assert!(
            final_origin
                .validate(&mut app, &bindings, &registry, "play-resource-test-v1")
                .is_err()
        );
        while !app.resume_restore_barrier().unwrap() {
            assert!(Instant::now() < until);
            std::thread::yield_now();
        }

        std::mem::swap(&mut app.scene, &mut original.scene.graph);
        std::mem::swap(&mut app.play, &mut original.play);
        std::mem::swap(&mut app.camera, &mut original.camera);
        assert_eq!(
            capture(&original, &model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap(),
            capture(&resumed.game, &restored_model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap()
        );
        for i in 0..120 {
            let dt = [0.003, 0.019, 0.011][i % 3];
            advance(&mut original, &model, dt);
            advance(&mut resumed.game, &restored_model, dt);
            assert_eq!(
                capture(&original, &model, &registry)
                    .to_json(limits().core.max_bytes)
                    .unwrap(),
                capture(&resumed.game, &restored_model, &registry)
                    .to_json(limits().core.max_bytes)
                    .unwrap()
            );
        }
        if let Some(gpu) = &staged_gpu {
            let owner = resumed
                .game
                .scene
                .resolve(&ObjectId("animated".into()))
                .unwrap();
            assert!(gpu.animated.accepted_frame(owner).is_some());
        }
        resumed
            .resources
            .imports
            .take()
            .unwrap()
            .close()
            .join()
            .unwrap();
        resumed
            .resources
            .watcher
            .take()
            .unwrap()
            .close()
            .join()
            .unwrap();
        app.stop_workers().unwrap();
        std::fs::remove_dir_all(target_root).unwrap();
    }
    #[test]
    fn animation_2d_checkpoint_round_trips_through_editor_helper() {
        use voxy_gameplay::{Scene2dAnimation, Sprite2D, SpriteAnimation2D, SpriteFrame2D};

        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                Sprite2D {
                    texture: "atlas".into(),
                    size: [1.0; 2],
                    pivot: [0.5; 2],
                    uv_min: [0.0; 2],
                    uv_max: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    order: 0,
                    flip_x: false,
                    flip_y: false,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                SpriteAnimation2D {
                    frames: (0..3)
                        .map(|index| SpriteFrame2D {
                            uv_min: [index as f32 / 3.0, 0.0],
                            uv_max: [(index + 1) as f32 / 3.0, 1.0],
                        })
                        .collect(),
                    fps: 4.0,
                    speed: 1.0,
                    looping: true,
                    playing: true,
                    events: Vec::new(),
                },
            )
            .unwrap();
        let mut animation = Scene2dAnimation::build(&scene).unwrap();
        animation.step(&mut scene, 0.5).unwrap();
        let saved = checkpoint_animation_2d(
            Some(&animation),
            |node| (node == owner).then(|| ObjectId("sprite".into())),
            65536,
        )
        .unwrap()
        .unwrap();
        let mut restored = Scene2dAnimation::build(&scene).unwrap();
        restored
            .restore(&scene, &saved, |id| (id.0 == "sprite").then_some(owner), 8)
            .unwrap();
        assert_eq!(restored.frame_index(owner), Some(2));
    }

    fn video_fixture(registry: &ComponentRegistry) -> (PreparedPlaySession, Arc<ModelAsset>) {
        let (mut game, model) = fixture(registry);
        let owner = game.scene.graph.spawn(None, Transform::default()).unwrap();
        game.scene
            .identify(owner, ObjectId("video".into()))
            .unwrap();
        game.scene
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        game.scene
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiImage {
                    texture: "v/f0".into(),
                    uv_min: [0.0; 2],
                    uv_max: [1.0; 2],
                    borders: [0.0; 4],
                    tint: [1.0; 4],
                    ..Default::default()
                },
            )
            .unwrap();
        game.scene
            .graph
            .insert_component(
                owner,
                voxy_gameplay::VideoPlayerElement {
                    frames: vec!["v/f0".into(), "v/f1".into(), "v/f2".into(), "v/f3".into()],
                    frames_per_second: 4.0,
                    playback_speed: 2.0,
                    time_update_mode: voxy_gameplay::VideoTimeUpdateMode::GameTime,
                    render_mode: voxy_gameplay::VideoRenderMode::MaterialOverride,
                    time_reference: voxy_gameplay::VideoTimeReference::ExternalTime,
                    wait_for_first_frame: true,
                    skip_on_drop: false,
                    audio_output_mode: voxy_gameplay::VideoAudioOutputMode::Direct,
                    audio_track_count: 2,
                    controlled_audio_track_count: 2,
                    controlled_audio_tracks: vec![1, 0],
                    mute: true,
                    volume: 0.25,
                    looping: true,
                    autoplay: true,
                    start_frame: 0,
                    aspect_ratio: voxy_gameplay::VideoAspectRatio::NoScaling,
                    source_size: None,
                    name: None,
                    sheet: None,
                },
            )
            .unwrap();
        let mut video = voxy_gameplay::SceneVideoRuntime::build(&mut game.scene.graph, 64).unwrap();
        video.step(&mut game.scene.graph, 0.3).unwrap();
        game.play.video = Some(video);
        game.play.playing = Some(game.scene.capture(registry).unwrap());
        (game, model)
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers video checkpoint state, continuation equality and legacy absence"
    )]
    fn video_checkpoint_round_trips_playback_through_editor_helper() {
        let (registry, behaviors, ui) = codecs();
        let (mut original, model) = video_fixture(&registry);
        let original_owner = original.scene.resolve(&ObjectId("video".into())).unwrap();
        let before = original
            .play
            .video
            .as_ref()
            .unwrap()
            .state(original_owner)
            .unwrap();
        assert!(before.frame > 0);
        assert_eq!(before.playback_speed, 2.0);
        assert_eq!(
            before.render_mode,
            voxy_gameplay::VideoRenderMode::MaterialOverride
        );
        assert_eq!(
            before.time_reference,
            voxy_gameplay::VideoTimeReference::ExternalTime
        );
        assert!(before.wait_for_first_frame);
        assert!(!before.skip_on_drop);
        assert_eq!(
            before.audio_output_mode,
            voxy_gameplay::VideoAudioOutputMode::Direct
        );
        assert_eq!(before.audio_track_count, 2);
        assert_eq!(before.controlled_audio_track_count, 2);
        assert_eq!(before.controlled_audio_tracks, vec![1, 0]);
        assert!(before.mute);
        assert_eq!(before.volume, 0.25);
        close_time(before.time, 0.6);

        let saved = capture(&original, &model, &registry);
        assert!(saved.video.as_ref().is_some_and(|video| !video.is_empty()));
        let saved_video = serde_json::to_value(saved.video.as_ref().unwrap()).unwrap();
        for key in [
            "render_mode",
            "time_reference",
            "wait_for_first_frame",
            "skip_on_drop",
            "audio_output_mode",
            "audio_track_count",
            "controlled_audio_track_count",
            "controlled_audio_tracks",
            "mute",
            "volume",
        ] {
            assert!(
                saved_video["entries"][0].get(key).is_none(),
                "video checkpoint must not serialize {key}"
            );
        }
        let json = saved.to_json(limits().core.max_bytes).unwrap();
        let decoded = PlaySessionCheckpoint::from_json(&json, limits().core.max_bytes).unwrap();
        let mut resumed = decoded
            .prepare(
                "test/project/resources/adapter-v1",
                &registry,
                &behaviors,
                &ui,
                |key| (key == "model-v1").then(|| model.clone()),
                |_| None,
                limits(),
            )
            .unwrap();
        let resumed_owner = resumed.scene.resolve(&ObjectId("video".into())).unwrap();
        let restored = resumed
            .play
            .video
            .as_ref()
            .expect("video runtime restored")
            .state(resumed_owner)
            .unwrap();
        assert_eq!(restored.frame, before.frame);
        assert_eq!(restored.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(restored.time.to_bits(), before.time.to_bits());
        assert_eq!(restored.playback_speed, 2.0);
        assert_eq!(restored.render_mode, before.render_mode);
        assert_eq!(restored.time_reference, before.time_reference);
        assert_eq!(restored.wait_for_first_frame, before.wait_for_first_frame);
        assert_eq!(restored.skip_on_drop, before.skip_on_drop);
        assert_eq!(restored.audio_output_mode, before.audio_output_mode);
        assert_eq!(restored.audio_track_count, before.audio_track_count);
        assert_eq!(
            restored.controlled_audio_track_count,
            before.controlled_audio_track_count
        );
        assert_eq!(
            restored.controlled_audio_tracks,
            before.controlled_audio_tracks
        );
        assert_eq!(restored.mute, before.mute);
        assert_eq!(restored.volume, before.volume);
        assert_eq!(
            resumed
                .scene
                .graph
                .component::<voxy_gameplay::UiImage>(resumed_owner)
                .unwrap()
                .unwrap()
                .texture,
            format!("v/f{}", before.frame)
        );

        // Both sides continue bit-identically after the restore.
        for dt in [0.05, 0.11, 0.23] {
            original
                .play
                .video
                .as_mut()
                .unwrap()
                .step(&mut original.scene.graph, dt)
                .unwrap();
            resumed
                .play
                .video
                .as_mut()
                .unwrap()
                .step(&mut resumed.scene.graph, dt)
                .unwrap();
            let original_state = original
                .play
                .video
                .as_ref()
                .unwrap()
                .state(original_owner)
                .unwrap();
            let resumed_state = resumed
                .play
                .video
                .as_ref()
                .unwrap()
                .state(resumed_owner)
                .unwrap();
            assert_eq!(original_state.frame, resumed_state.frame);
            assert_eq!(
                original_state.elapsed.to_bits(),
                resumed_state.elapsed.to_bits()
            );
            assert_eq!(original_state.time.to_bits(), resumed_state.time.to_bits());
            assert_eq!(original_state.playback_speed, resumed_state.playback_speed);
            assert_eq!(
                original
                    .scene
                    .graph
                    .component::<voxy_gameplay::UiImage>(original_owner)
                    .unwrap()
                    .unwrap()
                    .texture,
                resumed
                    .scene
                    .graph
                    .component::<voxy_gameplay::UiImage>(resumed_owner)
                    .unwrap()
                    .unwrap()
                    .texture
            );
        }
        assert_eq!(
            capture(&original, &model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap(),
            capture(&resumed, &model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap()
        );

        // A legacy checkpoint with no video field loads a fresh runtime that
        // discovers the authored video player on its next sync.
        let mut legacy_json: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy_json
            .as_object_mut()
            .unwrap()
            .remove("video")
            .unwrap();
        let legacy = PlaySessionCheckpoint::from_json(
            &serde_json::to_string(&legacy_json).unwrap(),
            limits().core.max_bytes,
        )
        .unwrap();
        assert!(legacy.video.is_none());
        let mut legacy_game = legacy
            .prepare(
                "test/project/resources/adapter-v1",
                &registry,
                &behaviors,
                &ui,
                |key| (key == "model-v1").then(|| model.clone()),
                |_| None,
                limits(),
            )
            .unwrap();
        assert!(legacy_game.play.video.as_ref().unwrap().is_empty());
        let legacy_owner = legacy_game
            .scene
            .resolve(&ObjectId("video".into()))
            .unwrap();
        legacy_game
            .play
            .video
            .as_mut()
            .unwrap()
            .step(&mut legacy_game.scene.graph, 0.0)
            .unwrap();
        let discovered = legacy_game
            .play
            .video
            .as_ref()
            .unwrap()
            .state(legacy_owner)
            .unwrap();
        assert_eq!(discovered.frame, 0);
        assert_eq!(discovered.playback_speed, 2.0);
        assert_eq!(discovered.audio_output_mode, before.audio_output_mode);
        assert_eq!(discovered.audio_track_count, before.audio_track_count);
        assert_eq!(
            discovered.controlled_audio_tracks,
            before.controlled_audio_tracks
        );
        assert_eq!(discovered.mute, before.mute);
        assert_eq!(discovered.volume, before.volume);
        assert_eq!(
            discovered.status,
            voxy_gameplay::VideoPlaybackStatus::Playing
        );
        assert_eq!(
            legacy_game
                .scene
                .graph
                .component::<voxy_gameplay::UiImage>(legacy_owner)
                .unwrap()
                .unwrap()
                .texture,
            "v/f0"
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers sheet checkpoint state, continuation equality and UV re-derivation"
    )]
    fn video_sheet_checkpoint_round_trips_through_editor_helper() {
        let (registry, behaviors, ui) = codecs();
        let (mut original, model) = video_fixture(&registry);
        let original_owner = original.scene.resolve(&ObjectId("video".into())).unwrap();
        let mut descriptor = original
            .scene
            .graph
            .component::<voxy_gameplay::VideoPlayerElement>(original_owner)
            .unwrap()
            .unwrap()
            .clone();
        descriptor.frames.clear();
        descriptor.sheet = Some(voxy_gameplay::VideoSpriteSheet {
            texture: "v/atlas".into(),
            columns: 2,
            rows: 2,
            frame_count: 4,
        });
        original
            .scene
            .graph
            .insert_component(original_owner, descriptor)
            .unwrap();
        original
            .play
            .video
            .as_mut()
            .unwrap()
            .step(&mut original.scene.graph, 0.0)
            .unwrap();
        let before = original
            .play
            .video
            .as_ref()
            .unwrap()
            .state(original_owner)
            .unwrap();
        let before_image = original
            .scene
            .graph
            .component::<voxy_gameplay::UiImage>(original_owner)
            .unwrap()
            .unwrap()
            .clone();
        assert_eq!(before_image.texture, "v/atlas");
        assert_eq!(before_image.uv_min, [0.0, 0.5]);
        assert_eq!(before_image.uv_max, [0.5, 1.0]);

        let saved = capture(&original, &model, &registry);
        let json = saved.to_json(limits().core.max_bytes).unwrap();
        let decoded = PlaySessionCheckpoint::from_json(&json, limits().core.max_bytes).unwrap();
        let mut resumed = decoded
            .prepare(
                "test/project/resources/adapter-v1",
                &registry,
                &behaviors,
                &ui,
                |key| (key == "model-v1").then(|| model.clone()),
                |_| None,
                limits(),
            )
            .unwrap();
        let resumed_owner = resumed.scene.resolve(&ObjectId("video".into())).unwrap();
        let restored = resumed
            .play
            .video
            .as_ref()
            .expect("video runtime restored")
            .state(resumed_owner)
            .unwrap();
        assert_eq!(restored.frame, before.frame);
        assert_eq!(restored.elapsed.to_bits(), before.elapsed.to_bits());
        let resumed_image = resumed
            .scene
            .graph
            .component::<voxy_gameplay::UiImage>(resumed_owner)
            .unwrap()
            .unwrap()
            .clone();
        assert_eq!(resumed_image.texture, "v/atlas");
        assert_eq!(resumed_image.uv_min, before_image.uv_min);
        assert_eq!(resumed_image.uv_max, before_image.uv_max);

        for dt in [0.05, 0.11, 0.23] {
            original
                .play
                .video
                .as_mut()
                .unwrap()
                .step(&mut original.scene.graph, dt)
                .unwrap();
            resumed
                .play
                .video
                .as_mut()
                .unwrap()
                .step(&mut resumed.scene.graph, dt)
                .unwrap();
            let a = original
                .play
                .video
                .as_ref()
                .unwrap()
                .state(original_owner)
                .unwrap();
            let b = resumed
                .play
                .video
                .as_ref()
                .unwrap()
                .state(resumed_owner)
                .unwrap();
            assert_eq!(a.frame, b.frame);
            assert_eq!(a.elapsed.to_bits(), b.elapsed.to_bits());
            let ai = original
                .scene
                .graph
                .component::<voxy_gameplay::UiImage>(original_owner)
                .unwrap()
                .unwrap();
            let bi = resumed
                .scene
                .graph
                .component::<voxy_gameplay::UiImage>(resumed_owner)
                .unwrap()
                .unwrap();
            assert_eq!(ai.texture, bi.texture);
            assert_eq!(ai.uv_min, bi.uv_min);
            assert_eq!(ai.uv_max, bi.uv_max);
        }
        assert_eq!(
            capture(&original, &model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap(),
            capture(&resumed, &model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap()
        );
    }

    fn close_time(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-6,
            "expected {expected}, got {actual}"
        );
    }

    fn decal_fixture(registry: &ComponentRegistry) -> (PreparedPlaySession, Arc<ModelAsset>) {
        let (mut original, model) = fixture(registry);
        let button = original.scene.resolve(&ObjectId("button".into())).unwrap();
        let source = original.scene.resolve(&ObjectId("source".into())).unwrap();
        original
            .scene
            .graph
            .insert_component(
                button,
                voxy_gameplay::Decal3D {
                    texture: Some("decals/burn".into()),
                    size: [1.0, 1.0],
                    color: [1.0; 4],
                    lifetime: Some(2.0),
                    fade: true,
                },
            )
            .unwrap();
        original
            .scene
            .graph
            .insert_component(
                source,
                voxy_gameplay::TriggerDecal3D {
                    decal: voxy_gameplay::Decal3D {
                        texture: Some("decals/ember".into()),
                        size: [1.0, 1.0],
                        color: [0.5; 4],
                        lifetime: Some(1.0),
                        fade: true,
                    },
                    despawn_on_exit: true,
                },
            )
            .unwrap();
        original.play.playing = Some(original.scene.capture(registry).unwrap());
        let mut decals = voxy_gameplay::SceneDecals::build(&original.scene.graph).unwrap();
        decals.step(0.5);
        let runtime = decals
            .spawn_triggered(
                &mut original.scene.graph,
                source,
                Transform::default(),
                voxy_gameplay::Decal3D {
                    texture: Some("decals/ember".into()),
                    size: [1.0, 1.0],
                    color: [1.0; 4],
                    lifetime: Some(1.0),
                    fade: true,
                },
            )
            .unwrap();
        assert!(original.scene.identity(runtime).is_none());
        original.play.decals = Some(decals);
        (original, model)
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers mid-fade timers, runtime trigger decal identity, expiry and revival"
    )]
    fn play_checkpoint_preserves_decal_timers_and_runtime_trigger_bindings() {
        let (registry, behaviors, ui) = codecs();
        let (mut original, model) = decal_fixture(&registry);
        let saved = capture(&original, &model, &registry);
        let json = saved.to_json(limits().core.max_bytes).unwrap();
        let decoded = PlaySessionCheckpoint::from_json(&json, limits().core.max_bytes).unwrap();
        let mut resumed = decoded
            .prepare(
                "test/project/resources/adapter-v1",
                &registry,
                &behaviors,
                &ui,
                |key| (key == "model-v1").then(|| model.clone()),
                |_| None,
                limits(),
            )
            .unwrap();
        let resumed_button = resumed.scene.resolve(&ObjectId("button".into())).unwrap();
        let resumed_source = resumed.scene.resolve(&ObjectId("source".into())).unwrap();
        let resumed_runtime = resumed
            .scene
            .resolve(&ObjectId("runtime-decal-000000".into()))
            .unwrap();
        assert_eq!(
            resumed
                .scene
                .graph
                .component::<voxy_gameplay::Decal3D>(resumed_button)
                .unwrap()
                .unwrap()
                .texture
                .as_deref(),
            Some("decals/burn")
        );
        assert_eq!(
            resumed
                .scene
                .graph
                .component::<voxy_gameplay::Decal3D>(resumed_runtime)
                .unwrap()
                .unwrap()
                .texture
                .as_deref(),
            Some("decals/ember")
        );
        let restored = resumed.play.decals.as_ref().unwrap();
        assert_eq!(restored.len(), 2);
        assert!((restored.remaining(resumed_button).unwrap() - 1.5).abs() < 1e-6);
        assert!((restored.remaining(resumed_runtime).unwrap() - 1.0).abs() < 1e-6);
        assert!((restored.alpha(resumed_button) - 0.75).abs() < 1e-6);
        assert_eq!(
            capture(&original, &model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap(),
            capture(&resumed, &model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap()
        );
        for game in [&mut original, &mut resumed] {
            let decals = game.play.decals.as_mut().unwrap();
            decals.step(0.6);
            decals.sync(&game.scene.graph).unwrap();
        }
        let resumed_decals = resumed.play.decals.as_ref().unwrap();
        assert!((resumed_decals.remaining(resumed_button).unwrap() - 0.9).abs() < 1e-6);
        assert!((resumed_decals.remaining(resumed_runtime).unwrap() - 0.4).abs() < 1e-6);
        assert_eq!(
            capture(&original, &model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap(),
            capture(&resumed, &model, &registry)
                .to_json(limits().core.max_bytes)
                .unwrap()
        );
        // The rebuilt trigger binding still despawns the restored runtime decal.
        let original_source = original.scene.resolve(&ObjectId("source".into())).unwrap();
        assert_eq!(
            original
                .play
                .decals
                .as_mut()
                .unwrap()
                .remove_triggered(&mut original.scene.graph, original_source)
                .unwrap(),
            1
        );
        assert_eq!(
            resumed
                .play
                .decals
                .as_mut()
                .unwrap()
                .remove_triggered(&mut resumed.scene.graph, resumed_source)
                .unwrap(),
            1
        );
        assert!(
            resumed
                .scene
                .graph
                .component::<voxy_gameplay::Decal3D>(resumed_runtime)
                .is_err()
        );
        for game in [&mut original, &mut resumed] {
            let decals = game.play.decals.as_mut().unwrap();
            decals.step(1.0);
            decals.sync(&game.scene.graph).unwrap();
            assert!(decals.is_empty());
        }
        // A descriptor replacement revives the suppressed decal after restore.
        resumed
            .scene
            .graph
            .insert_component(
                resumed_button,
                voxy_gameplay::Decal3D {
                    texture: None,
                    size: [2.0, 2.0],
                    color: [0.25; 4],
                    lifetime: Some(3.0),
                    fade: true,
                },
            )
            .unwrap();
        let decals = resumed.play.decals.as_mut().unwrap();
        decals.sync(&resumed.scene.graph).unwrap();
        assert_eq!(decals.len(), 1);
        assert_eq!(decals.remaining(resumed_button), Some(3.0));
    }

    #[test]
    fn legacy_play_checkpoint_without_decals_rebuilds_descriptors() {
        let (registry, behaviors, ui) = codecs();
        let (original, model) = decal_fixture(&registry);
        let saved = capture(&original, &model, &registry);
        let json = saved.to_json(limits().core.max_bytes).unwrap();
        let mut legacy_json: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy_json
            .as_object_mut()
            .unwrap()
            .remove("decals")
            .unwrap();
        let legacy = PlaySessionCheckpoint::from_json(
            &serde_json::to_string(&legacy_json).unwrap(),
            limits().core.max_bytes,
        )
        .unwrap();
        let mut resumed = legacy
            .prepare(
                "test/project/resources/adapter-v1",
                &registry,
                &behaviors,
                &ui,
                |key| (key == "model-v1").then(|| model.clone()),
                |_| None,
                limits(),
            )
            .unwrap();
        let button = resumed.scene.resolve(&ObjectId("button".into())).unwrap();
        let source = resumed.scene.resolve(&ObjectId("source".into())).unwrap();
        let runtime = resumed
            .scene
            .resolve(&ObjectId("runtime-decal-000000".into()))
            .unwrap();
        assert_eq!(
            resumed
                .scene
                .graph
                .component::<voxy_gameplay::Decal3D>(button)
                .unwrap()
                .unwrap()
                .texture
                .as_deref(),
            Some("decals/burn")
        );
        assert_eq!(
            resumed
                .scene
                .graph
                .component::<voxy_gameplay::Decal3D>(runtime)
                .unwrap()
                .unwrap()
                .texture
                .as_deref(),
            Some("decals/ember")
        );
        let decals = resumed.play.decals.as_mut().unwrap();
        assert_eq!(decals.remaining(button), Some(2.0));
        assert_eq!(decals.remaining(runtime), Some(1.0));
        assert_eq!(
            decals
                .remove_triggered(&mut resumed.scene.graph, source)
                .unwrap(),
            0
        );
    }

    #[test]
    fn play_checkpoint_after_trigger_exit_despawn_does_not_resurrect_runtime_decal() {
        let (registry, behaviors, ui) = codecs();
        let (mut original, model) = decal_fixture(&registry);
        let source = original.scene.resolve(&ObjectId("source".into())).unwrap();
        assert_eq!(
            original
                .scene
                .graph
                .components::<voxy_gameplay::Decal3D>()
                .count(),
            2
        );
        assert_eq!(
            original
                .play
                .decals
                .as_mut()
                .unwrap()
                .remove_triggered(&mut original.scene.graph, source)
                .unwrap(),
            1
        );
        assert_eq!(
            original
                .scene
                .graph
                .components::<voxy_gameplay::Decal3D>()
                .count(),
            1
        );
        let saved = capture(&original, &model, &registry);
        let json = saved.to_json(limits().core.max_bytes).unwrap();
        let decoded = PlaySessionCheckpoint::from_json(&json, limits().core.max_bytes).unwrap();
        let mut resumed = decoded
            .prepare(
                "test/project/resources/adapter-v1",
                &registry,
                &behaviors,
                &ui,
                |key| (key == "model-v1").then(|| model.clone()),
                |_| None,
                limits(),
            )
            .unwrap();
        assert!(
            resumed
                .scene
                .resolve(&ObjectId("runtime-decal-000000".into()))
                .is_none(),
            "despawned runtime decal node resurrected on restore"
        );
        let resumed_source = resumed.scene.resolve(&ObjectId("source".into())).unwrap();
        let resumed_button = resumed.scene.resolve(&ObjectId("button".into())).unwrap();
        let decals = resumed.play.decals.as_mut().unwrap();
        assert_eq!(decals.len(), 1);
        assert_eq!(decals.remaining(resumed_button), Some(1.5));
        assert_eq!(
            decals
                .remove_triggered(&mut resumed.scene.graph, resumed_source)
                .unwrap(),
            0,
            "trigger binding resurrected after exit despawn"
        );
        for game in [&mut original, &mut resumed] {
            let button = game.scene.resolve(&ObjectId("button".into())).unwrap();
            let decals = game.play.decals.as_mut().unwrap();
            decals.step(0.4);
            decals.sync(&game.scene.graph).unwrap();
            assert_eq!(decals.len(), 1);
            assert_eq!(decals.remaining(button), Some(1.1));
        }
    }

    fn navigation_fixture(
        registry: &ComponentRegistry,
        agent: bool,
    ) -> Result<PreparedPlaySession, Error> {
        navigation_fixture_with_acceleration(registry, agent.then_some(0.0))
    }

    fn navigation_fixture_with_acceleration(
        registry: &ComponentRegistry,
        acceleration: Option<f32>,
    ) -> Result<PreparedPlaySession, Error> {
        let mut components = serde_json::json!({
            "game.character.v1": {
                "half_extents": [0.1, 0.1, 0.1], "speed": 2.0,
                "gravity": -9.8, "jump_speed": 3.0
            },
            "game.npc-destination.v1": {
                "origin": [0, 0], "cells": [5, 1], "cell_size": 1.0,
                "floor_y": [-0.1, 0.2], "max_step_height": 0.02,
                "max_slope_tan": 0.6, "min_clearance": 0.4, "goal": [4.5, 0.5]
            }
        });
        if let Some(acceleration) = acceleration {
            components["game.nav-agent.v1"] = serde_json::json!({
                "speed": 3.0, "acceleration": acceleration, "angular_speed": 0.0
            });
        }
        let document = voxy_scene::SceneDocument::from_json(
            &serde_json::json!({
                "version": 1,
                "objects": [
                    {
                        "id": "floor", "parent": null, "name": "floor", "active": true,
                        "translation": [2.5, -0.25, 0.5], "rotation": [0, 0, 0, 1],
                        "scale": [1, 1, 1],
                        "components": { "game.box.v1": { "half_extents": [2.5, 0.25, 0.5] } }
                    },
                    {
                        "id": "body", "parent": null, "name": "body", "active": true,
                        "translation": [0.5, 0.1, 0.5], "rotation": [0, 0, 0, 1],
                        "scale": [1, 1, 1], "components": components
                    }
                ]
            })
            .to_string(),
        )?;
        let mut scene = document.load(registry, 16)?;
        let routes = voxy_gameplay::prepare_npc_routes_with_resolver(
            &scene.graph,
            128,
            &mut voxy_gameplay::SupportQueryBudget::new(65_536)?,
            |_| None,
        )?;
        for (owner, route) in routes {
            scene.graph.insert_component(owner, route)?;
        }
        let bindings: Vec<_> = scene
            .graph
            .nodes()
            .filter_map(|(node, _, _)| scene.identity(node).cloned().map(|id| (id, node)))
            .collect();
        let resolve = |id: &ObjectId| {
            bindings
                .iter()
                .find_map(|(candidate, node)| (candidate == id).then_some(*node))
        };
        let mut navigation = crate::play_session::PlayNavigation::default();
        navigation.adopt(&scene.graph, resolve)?;
        let play = PlaySession {
            playing: Some(document),
            simulation_time: Instant::now(),
            triggers: None,
            triggers_2d: None,
            simulation: Some(SceneSimulation::new(
                &scene.graph,
                limits().core.simulation,
            )?),
            animations: Default::default(),
            angular_motion: Some(voxy_gameplay::AngularMotionBatch::new(&scene.graph, 8)?),
            simulation_ticks: 0,
            follow_camera: None,
            liquid_optics: Vec::new(),
            liquid: None,
            physics: Some(CharacterPhysics::new(&scene.graph, 8, 8).with_depenetration(true)),
            physics_2d: None,
            animation_2d: None,
            video: None,
            particles: None,
            decals: None,
            physics_3d: None,
            player_input: voxy_gameplay::player_input()?,
            key_map: super::default_key_map(),
            ui_actions: None,
            navigation,
        };
        Ok(PreparedPlaySession {
            scene,
            play,
            camera: ViewportCamera::default(),
        })
    }

    fn advance_navigation(game: &mut PreparedPlaySession, dt: f64) -> Result<(), Error> {
        let PreparedPlaySession { scene, play, .. } = game;
        let bindings: Vec<_> = scene
            .graph
            .nodes()
            .filter_map(|(node, _, _)| scene.identity(node).cloned().map(|id| (id, node)))
            .collect();
        let resolve = |id: &ObjectId| {
            bindings
                .iter()
                .find_map(|(candidate, node)| (candidate == id).then_some(*node))
        };
        if let Some(physics) = &mut play.physics {
            if play.navigation.has_agent_followers() {
                play.navigation
                    .begin_follower_tick(physics, &scene.graph, dt)?;
                physics.fixed_step(&mut scene.graph, &mut play.player_input, dt)?;
                play.navigation.commit_follower_tick(physics, dt)?;
            } else {
                physics.fixed_step(&mut scene.graph, &mut play.player_input, dt)?;
            }
        }
        play.navigation
            .refresh(&mut scene.graph, resolve, play.physics.as_mut())?;
        play.player_input.finish_frame();
        play.simulation_ticks += 1;
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "Play checkpoint roundtrip compares uninterrupted and restored dynamic route progress"
    )]
    #[test]
    fn play_checkpoint_restores_navigation_runtime_and_continues_route_progress()
    -> Result<(), Error> {
        let (registry, behaviors, ui) = codecs();
        let mut original = navigation_fixture(&registry, false)?;
        for _ in 0..20 {
            advance_navigation(&mut original, 1. / 60.)?;
        }
        let original_owner = original.scene.resolve(&ObjectId("body".into())).unwrap();
        let original_route = original
            .scene
            .graph
            .component::<voxy_gameplay::NpcRoute>(original_owner)?
            .expect("original route")
            .clone();
        let progressed = original.scene.graph.local(original_owner)?.translation;
        let original_diagnostics = original
            .play
            .navigation
            .diagnostics()
            .expect("original navigation diagnostics");
        assert_eq!(original_diagnostics.revision, 0);
        assert_eq!(
            original_diagnostics.last_state,
            Some(voxy_gameplay::NavigationRefreshState::Unchanged)
        );
        assert_eq!(original_diagnostics.route_count, 1);

        let view = original.scene.checkpoint_view();
        let saved = original.play.checkpoint(
            &view,
            &registry,
            "navigation-play-test",
            &original.camera,
            |_: &Arc<ModelAsset>| None,
            |_: &Arc<AnimationClip>, _: Option<&Arc<PropertyClip>>| None,
            limits(),
        )?;
        let json = saved.to_json(limits().core.max_bytes)?;
        assert!(
            !serde_json::from_str::<serde_json::Value>(&json)?
                .as_object()
                .expect("checkpoint object")
                .contains_key("navigation_followers"),
            "a checkpoint without staged followers must not add bytes"
        );
        let decoded = PlaySessionCheckpoint::from_json(&json, limits().core.max_bytes)?;
        let mut restored = decoded.prepare(
            "navigation-play-test",
            &registry,
            &behaviors,
            &ui,
            |_: &str| None,
            |_: &str| None,
            limits(),
        )?;
        let restored_owner = restored.scene.resolve(&ObjectId("body".into())).unwrap();
        let restored_diagnostics = restored
            .play
            .navigation
            .diagnostics()
            .expect("restored navigation diagnostics");
        assert_eq!(restored_diagnostics.route_count, 1);
        assert_eq!(restored_diagnostics.revision, 0);
        assert_eq!(restored_diagnostics.last_state, None);
        assert_eq!(
            restored
                .scene
                .graph
                .component::<voxy_gameplay::NpcRoute>(restored_owner)?
                .expect("restored route"),
            &original_route
        );
        assert_eq!(
            restored.scene.graph.local(restored_owner)?.translation,
            progressed
        );

        advance_navigation(&mut original, 1. / 60.)?;
        advance_navigation(&mut restored, 1. / 60.)?;
        assert_eq!(
            restored.play.navigation.diagnostics().unwrap().last_state,
            Some(voxy_gameplay::NavigationRefreshState::Unchanged)
        );
        let original_position = original.scene.graph.local(original_owner)?.translation;
        let restored_position = restored.scene.graph.local(restored_owner)?.translation;
        assert!((original_position - restored_position).length() < 1e-4);

        for game in [&mut original, &mut restored] {
            let obstacle = game.scene.graph.spawn(
                None,
                Transform {
                    translation: glam::Vec3::new(0.5, 1.0, 0.5),
                    ..Default::default()
                },
            )?;
            game.scene.graph.insert_component(
                obstacle,
                voxy_gameplay::BoxCollider {
                    half_extents: [0.4, 1.0, 0.4],
                },
            )?;
        }
        advance_navigation(&mut original, 1. / 60.)?;
        advance_navigation(&mut restored, 1. / 60.)?;
        for game in [&original, &restored] {
            let diagnostics = game.play.navigation.diagnostics().unwrap();
            assert_eq!(diagnostics.revision, 1);
            assert_eq!(
                diagnostics.last_state,
                Some(voxy_gameplay::NavigationRefreshState::Rebuilt)
            );
            assert_eq!(diagnostics.preserved_routes, 1);
            assert_eq!(diagnostics.recomputed_routes, 0);
            assert_eq!(diagnostics.rejected_refreshes, 0);
        }
        assert_eq!(
            restored
                .scene
                .graph
                .component::<voxy_gameplay::NpcRoute>(restored_owner)?
                .expect("preserved restored route"),
            &original_route
        );
        for _ in 0..20 {
            advance_navigation(&mut original, 1. / 60.)?;
            advance_navigation(&mut restored, 1. / 60.)?;
        }
        let original_end = original.scene.graph.local(original_owner)?.translation;
        let restored_end = restored.scene.graph.local(restored_owner)?.translation;
        assert!((original_end - restored_end).length() < 1e-4);
        assert!(restored_end.x > progressed.x + 0.2);
        Ok(())
    }

    #[test]
    fn play_checkpoint_restores_nav_agent_follower_and_continues_route_progress()
    -> Result<(), Error> {
        let (registry, behaviors, ui) = codecs();
        let mut original = navigation_fixture(&registry, true)?;
        assert!(original.play.navigation.has_agent_followers());
        for _ in 0..20 {
            advance_navigation(&mut original, 1. / 60.)?;
        }
        let original_owner = original.scene.resolve(&ObjectId("body".into())).unwrap();
        let progressed = original.scene.graph.local(original_owner)?.translation;
        assert!(
            progressed.x > 1.4,
            "NavAgent follower speed must drive the fixture: {progressed:?}"
        );

        let view = original.scene.checkpoint_view();
        let saved = original.play.checkpoint(
            &view,
            &registry,
            "navigation-agent-play-test",
            &original.camera,
            |_: &Arc<ModelAsset>| None,
            |_: &Arc<AnimationClip>, _: Option<&Arc<PropertyClip>>| None,
            limits(),
        )?;
        let json = saved.to_json(limits().core.max_bytes)?;
        let decoded = PlaySessionCheckpoint::from_json(&json, limits().core.max_bytes)?;
        let mut restored = decoded.prepare(
            "navigation-agent-play-test",
            &registry,
            &behaviors,
            &ui,
            |_: &str| None,
            |_: &str| None,
            limits(),
        )?;
        let restored_owner = restored.scene.resolve(&ObjectId("body".into())).unwrap();
        assert!(restored.play.navigation.has_agent_followers());
        assert_eq!(
            restored.scene.graph.local(restored_owner)?.translation,
            progressed
        );

        for _ in 0..80 {
            advance_navigation(&mut original, 1. / 60.)?;
            advance_navigation(&mut restored, 1. / 60.)?;
            let original_position = original.scene.graph.local(original_owner)?.translation;
            let restored_position = restored.scene.graph.local(restored_owner)?.translation;
            assert!(
                (original_position - restored_position).length() < 1e-4,
                "restored follower diverged: {original_position:?} vs {restored_position:?}"
            );
        }
        let restored_end = restored.scene.graph.local(restored_owner)?.translation;
        assert!(
            (restored_end.x - 4.5).abs() < 0.05 && (restored_end.z - 0.5).abs() < 0.05,
            "restored NavAgent follower did not finish its route: {restored_end:?}"
        );
        Ok(())
    }

    fn navigation_checkpoint_roundtrip(
        game: &PreparedPlaySession,
        registry: &ComponentRegistry,
        behaviors: &BehaviorCheckpointRegistry,
        ui: &UiActionCheckpointRegistry,
        compatibility: &str,
    ) -> Result<(String, PreparedPlaySession), Error> {
        let view = game.scene.checkpoint_view();
        let saved = game.play.checkpoint(
            &view,
            registry,
            compatibility,
            &game.camera,
            |_: &Arc<ModelAsset>| None,
            |_: &Arc<AnimationClip>, _: Option<&Arc<PropertyClip>>| None,
            limits(),
        )?;
        let json = saved.to_json(limits().core.max_bytes)?;
        let decoded = PlaySessionCheckpoint::from_json(&json, limits().core.max_bytes)?;
        let restored = decoded.prepare(
            compatibility,
            registry,
            behaviors,
            ui,
            |_: &str| None,
            |_: &str| None,
            limits(),
        )?;
        Ok((json, restored))
    }

    #[test]
    fn play_checkpoint_restores_nav_agent_acceleration_tick_for_tick() -> Result<(), Error> {
        let (registry, behaviors, ui) = codecs();
        let mut original = navigation_fixture_with_acceleration(&registry, Some(6.0))?;
        assert!(original.play.navigation.has_agent_followers());
        let owner_id = ObjectId("body".into());
        let original_owner = original.scene.resolve(&owner_id).unwrap();
        for _ in 0..12 {
            advance_navigation(&mut original, 1. / 60.)?;
        }
        let before = original
            .play
            .navigation
            .follower_progress(original_owner)
            .ok_or("missing original follower progress")?;
        assert!(
            before.current_speed > 0.5 && before.current_speed < 3.0,
            "acceleration must still be in flight at capture: {before:?}"
        );
        assert!(
            before.current_velocity[0] > 0.5
                && (before.current_velocity[0] - before.current_speed).abs() < 1e-3,
            "velocity must track the in-flight speed: {before:?}"
        );
        assert!(!before.route_completed);
        let position_before = original.scene.graph.local(original_owner)?.translation;

        let (json, mut restored) =
            navigation_checkpoint_roundtrip(&original, &registry, &behaviors, &ui, "nav-accel")?;
        let value: serde_json::Value = serde_json::from_str(&json)?;
        assert_eq!(
            value["navigation_followers"].as_array().map(Vec::len),
            Some(1),
            "checkpoint must persist per-follower state"
        );
        let mut out_of_range = value.clone();
        out_of_range["navigation_followers"][0]["cursor"] = serde_json::json!(10_000);
        assert!(
            PlaySessionCheckpoint::from_json(
                &serde_json::to_string(&out_of_range)?,
                limits().core.max_bytes
            )
            .is_err(),
            "invalid follower checkpoint state must be rejected"
        );
        let restored_owner = restored.scene.resolve(&owner_id).unwrap();
        let restored_before = restored
            .play
            .navigation
            .follower_progress(restored_owner)
            .ok_or("missing restored follower progress")?;
        assert_eq!(
            restored_before, before,
            "cursor, speed and velocity must restore bit-exactly"
        );
        assert_eq!(
            restored.scene.graph.local(restored_owner)?.translation,
            position_before
        );

        for tick in 0..200 {
            advance_navigation(&mut original, 1. / 60.)?;
            advance_navigation(&mut restored, 1. / 60.)?;
            let a = original.scene.graph.local(original_owner)?.translation;
            let b = restored.scene.graph.local(restored_owner)?.translation;
            assert_eq!(a, b, "tick {tick} diverged: {a:?} vs {b:?}");
            let pa = original.play.navigation.follower_progress(original_owner);
            let pb = restored.play.navigation.follower_progress(restored_owner);
            assert_eq!(pa, pb, "follower state diverged at tick {tick}");
            let completed_a = original
                .play
                .physics
                .as_ref()
                .unwrap()
                .npc_route_completed(&original.scene.graph, original_owner)?;
            let completed_b = restored
                .play
                .physics
                .as_ref()
                .unwrap()
                .npc_route_completed(&restored.scene.graph, restored_owner)?;
            assert_eq!(
                completed_a, completed_b,
                "completion diverged at tick {tick}"
            );
        }
        let end = restored.scene.graph.local(restored_owner)?.translation;
        assert!(
            (end.x - 4.5).abs() < 0.05 && (end.z - 0.5).abs() < 0.05,
            "restored accelerated follower did not finish: {end:?}"
        );
        assert!(
            restored
                .play
                .physics
                .as_ref()
                .unwrap()
                .npc_route_completed(&restored.scene.graph, restored_owner)?
        );
        Ok(())
    }

    #[test]
    fn legacy_agent_checkpoint_without_follower_state_starts_from_rest() -> Result<(), Error> {
        let (registry, behaviors, ui) = codecs();
        let mut original = navigation_fixture_with_acceleration(&registry, Some(6.0))?;
        let owner_id = ObjectId("body".into());
        let original_owner = original.scene.resolve(&owner_id).unwrap();
        for _ in 0..12 {
            advance_navigation(&mut original, 1. / 60.)?;
        }
        assert!(
            original
                .play
                .navigation
                .follower_progress(original_owner)
                .is_some_and(|progress| progress.current_speed > 0.0)
        );
        let (json, _restored) =
            navigation_checkpoint_roundtrip(&original, &registry, &behaviors, &ui, "nav-legacy")?;
        let mut value: serde_json::Value = serde_json::from_str(&json)?;
        value
            .as_object_mut()
            .unwrap()
            .remove("navigation_followers");
        let legacy_json = serde_json::to_string(&value)?;
        let legacy = PlaySessionCheckpoint::from_json(&legacy_json, limits().core.max_bytes)?;
        let restored = legacy.prepare(
            "nav-legacy",
            &registry,
            &behaviors,
            &ui,
            |_: &str| None,
            |_: &str| None,
            limits(),
        )?;
        let restored_owner = restored.scene.resolve(&owner_id).unwrap();
        let progress = restored
            .play
            .navigation
            .follower_progress(restored_owner)
            .ok_or("missing legacy restored follower")?;
        assert_eq!(
            (progress.current_speed, progress.current_velocity),
            (0.0, [0.0; 2]),
            "legacy bytes restart follower state at rest"
        );
        assert!(
            progress.cursor > 0,
            "legacy restore still infers the cursor from position: {progress:?}"
        );
        Ok(())
    }

    fn navigation_bake_fixture(registry: &ComponentRegistry) -> Result<PreparedPlaySession, Error> {
        let document = voxy_scene::SceneDocument::from_json(
            &serde_json::json!({
                "version": 1,
                "objects": [
                    {
                        "id": "floor", "parent": null, "name": "floor", "active": true,
                        "translation": [2.5, -0.25, 0.5], "rotation": [0, 0, 0, 1],
                        "scale": [1, 1, 1],
                        "components": { "game.box.v1": { "half_extents": [2.5, 0.25, 0.5] } }
                    },
                    {
                        "id": "body", "parent": null, "name": "body", "active": true,
                        "translation": [0.5, 0.1, 0.5], "rotation": [0, 0, 0, 1],
                        "scale": [1, 1, 1],
                        "components": {
                            "game.character.v1": {
                                "half_extents": [0.1, 0.1, 0.1], "speed": 2.0,
                                "gravity": -9.8, "jump_speed": 3.0
                            },
                            "game.npc-nav-mesh-destination.v1": { "goal": [4.5, 0.1, 0.5] }
                        }
                    },
                    {
                        "id": "bake", "parent": null, "name": "bake", "active": true,
                        "translation": [0, 0, 0], "rotation": [0, 0, 0, 1],
                        "scale": [1, 1, 1],
                        "components": {
                            "game.nav-mesh-bake.v1": {
                                "navigation": {
                                    "origin": [0.0, 0.0], "width": 5, "depth": 1,
                                    "cell_size": 1.0, "floor_y": [-0.1, 0.2],
                                    "max_step_height": 0.02, "max_slope_tan": 0.6,
                                    "min_clearance": 0.4
                                }
                            }
                        }
                    }
                ]
            })
            .to_string(),
        )?;
        let mut scene = document.load(registry, 16)?;
        let routes = voxy_gameplay::prepare_npc_routes_with_resolver(
            &scene.graph,
            128,
            &mut voxy_gameplay::SupportQueryBudget::new(65_536)?,
            |_| None,
        )?;
        for (owner, route) in routes {
            scene.graph.insert_component(owner, route)?;
        }
        let bindings: Vec<_> = scene
            .graph
            .nodes()
            .filter_map(|(node, _, _)| scene.identity(node).cloned().map(|id| (id, node)))
            .collect();
        let resolve = |id: &ObjectId| {
            bindings
                .iter()
                .find_map(|(candidate, node)| (candidate == id).then_some(*node))
        };
        let mut navigation = crate::play_session::PlayNavigation::default();
        navigation.adopt(&scene.graph, resolve)?;
        let play = PlaySession {
            playing: Some(document),
            simulation_time: Instant::now(),
            triggers: None,
            triggers_2d: None,
            simulation: Some(SceneSimulation::new(
                &scene.graph,
                limits().core.simulation,
            )?),
            animations: Default::default(),
            angular_motion: Some(voxy_gameplay::AngularMotionBatch::new(&scene.graph, 8)?),
            simulation_ticks: 0,
            follow_camera: None,
            liquid_optics: Vec::new(),
            liquid: None,
            physics: Some(CharacterPhysics::new(&scene.graph, 8, 8).with_depenetration(true)),
            physics_2d: None,
            animation_2d: None,
            video: None,
            particles: None,
            decals: None,
            physics_3d: None,
            player_input: voxy_gameplay::player_input()?,
            key_map: super::default_key_map(),
            ui_actions: None,
            navigation,
        };
        Ok(PreparedPlaySession {
            scene,
            play,
            camera: ViewportCamera::default(),
        })
    }

    #[expect(
        clippy::too_many_lines,
        reason = "baked checkpoint roundtrip compares restore, progress and post-restore rebake parity"
    )]
    #[test]
    fn play_checkpoint_restores_baked_navigation_runtime_and_retains_bake() -> Result<(), Error> {
        let (registry, behaviors, ui) = codecs();
        let mut original = navigation_bake_fixture(&registry)?;
        let initial = original
            .play
            .navigation
            .diagnostics()
            .expect("baked diagnostics");
        assert!(initial.navmesh_is_baked);
        assert!(initial.bake_metadata.is_some());
        assert_eq!(initial.route_count, 1);
        assert_eq!(initial.grid_count, 0);
        for _ in 0..12 {
            advance_navigation(&mut original, 1. / 60.)?;
        }
        let owner = original.scene.resolve(&ObjectId("body".into())).unwrap();
        let route = original
            .scene
            .graph
            .component::<voxy_gameplay::NpcRoute>(owner)?
            .expect("baked route")
            .clone();
        let progressed = original.scene.graph.local(owner)?.translation;
        assert!(
            progressed.x > 0.5,
            "baked route did not advance: {progressed:?}"
        );

        let (json, mut restored) =
            navigation_checkpoint_roundtrip(&original, &registry, &behaviors, &ui, "baked-nav")?;
        assert!(json.contains("game.nav-mesh-bake.v1"));
        assert!(
            restored
                .scene
                .graph
                .active_components::<voxy_gameplay::NavMeshBakeElement>()
                .next()
                .is_some(),
            "restored graph must keep the bake element"
        );
        let restored_diagnostics = restored
            .play
            .navigation
            .diagnostics()
            .expect("restored baked diagnostics");
        assert!(restored_diagnostics.navmesh_is_baked);
        assert!(restored_diagnostics.bake_metadata.is_some());
        assert_eq!(restored_diagnostics.route_count, 1);
        assert_eq!(restored_diagnostics.last_state, None);
        let restored_owner = restored.scene.resolve(&ObjectId("body".into())).unwrap();
        assert_eq!(
            restored
                .scene
                .graph
                .component::<voxy_gameplay::NpcRoute>(restored_owner)?
                .expect("restored route"),
            &route
        );
        assert_eq!(
            restored.scene.graph.local(restored_owner)?.translation,
            progressed
        );

        for _ in 0..12 {
            advance_navigation(&mut original, 1. / 60.)?;
            advance_navigation(&mut restored, 1. / 60.)?;
        }
        let original_position = original.scene.graph.local(owner)?.translation;
        let restored_position = restored.scene.graph.local(restored_owner)?.translation;
        assert!((original_position - restored_position).length() < 1e-4);
        for game in [&original, &restored] {
            let diagnostics = game.play.navigation.diagnostics().expect("diagnostics");
            assert!(diagnostics.navmesh_is_baked);
            assert_eq!(
                diagnostics.last_state,
                Some(voxy_gameplay::NavigationRefreshState::Unchanged)
            );
            assert_eq!(diagnostics.revision, 0);
        }

        // A static collider edit re-bakes; it must not fall back to authored routing.
        for game in [&mut original, &mut restored] {
            let obstacle = game.scene.graph.spawn(
                None,
                Transform {
                    translation: glam::Vec3::new(2.5, 5.0, 0.5),
                    ..Default::default()
                },
            )?;
            game.scene.graph.insert_component(
                obstacle,
                voxy_gameplay::BoxCollider {
                    half_extents: [0.2, 0.2, 0.2],
                },
            )?;
        }
        advance_navigation(&mut original, 1. / 60.)?;
        advance_navigation(&mut restored, 1. / 60.)?;
        for game in [&original, &restored] {
            let diagnostics = game
                .play
                .navigation
                .diagnostics()
                .expect("bake retained diagnostics");
            assert_eq!(
                diagnostics.last_state,
                Some(voxy_gameplay::NavigationRefreshState::Rebuilt)
            );
            assert_eq!(diagnostics.revision, 1);
            assert!(diagnostics.navmesh_is_baked);
            assert!(diagnostics.bake_metadata.is_some());
            assert_eq!(diagnostics.rejected_refreshes, 0);
            assert_eq!(diagnostics.route_count, 1);
        }
        assert_eq!(
            original
                .scene
                .graph
                .component::<voxy_gameplay::NpcRoute>(owner)?
                .expect("rebuilt route"),
            restored
                .scene
                .graph
                .component::<voxy_gameplay::NpcRoute>(restored_owner)?
                .expect("rebuilt route")
        );
        Ok(())
    }
}
