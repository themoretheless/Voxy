//! Scene-bound solvers survive a renderer swap. Only opening a scene rebinds
//! durable joint targets, liquid sources and trigger ownership.
use super::{OBJECTS, ProjectData, error, root_motion};
use voxy_gameplay::{AngularMotionBatch, BoxCollider, CharacterBody, CharacterPhysics};
use voxy_input::InputMap;
use voxy_scene::{BehaviorRunner, LoadedScene, NodeId, SceneGraph};
use wasm_bindgen::JsValue;

/// Mirrors the native player's particle capacity so authored scenes simulate
/// the same bounded set in the browser.
const PARTICLE_CAPACITY: usize = 4096;

#[derive(Debug)]
pub(super) struct Dynamics {
    angular: AngularMotionBatch,
    /// Durable joint targets resolved once at load; the scene graph is borrowed during the tick.
    joint_targets: Vec<(voxy_scene::ObjectId, NodeId)>,
    physics: Option<CharacterPhysics>,
    physics_2d: voxy_gameplay::Scene2dPhysics,
    physics_3d: voxy_gameplay::Scene3dPhysics,
    triggers: voxy_gameplay::TriggerTracker,
    triggers_2d: voxy_gameplay::Scene2dTriggerTracker,
    liquid: Option<voxy_gameplay::SceneLiquidRuntime>,
    decals: voxy_gameplay::SceneDecals,
    particles: voxy_gameplay::ParticleSystem,
    video: voxy_gameplay::SceneVideoRuntime,
}

impl Dynamics {
    pub(super) fn build(data: &ProjectData, loaded: &LoadedScene) -> Result<Self, JsValue> {
        let ProjectData { package, assets } = data;
        let triggers =
            voxy_gameplay::TriggerTracker::new(&loaded.graph, voxy_gameplay::MAX_TRIGGER_PAIRS)
                .map_err(error)?;
        let triggers_2d = voxy_gameplay::Scene2dTriggerTracker::new(
            &loaded.graph,
            voxy_gameplay::MAX_TRIGGER_PAIRS_2D,
        )
        .map_err(error)?;
        let liquid = voxy_gameplay::load_scene_liquid(assets, &loaded.graph, |id, limit| {
            package.read(id, limit)
        })
        .map_err(error)?;
        if let Some(runtime) = &liquid {
            voxy_gameplay::validate_game_descriptors_with_liquid_runtime(
                &loaded.graph,
                OBJECTS,
                runtime,
            )
        } else {
            voxy_gameplay::validate_game_descriptors(&loaded.graph, OBJECTS)
        }
        .map_err(error)?;
        let decals = voxy_gameplay::SceneDecals::build(&loaded.graph).map_err(error)?;
        let particles = voxy_gameplay::ParticleSystem::build(&loaded.graph, PARTICLE_CAPACITY)
            .map_err(error)?;
        let physics_2d = voxy_gameplay::Scene2dPhysics::build(&loaded.graph, 256).map_err(error)?;
        let physics_3d =
            voxy_gameplay::Scene3dPhysics::build_with_joints(&loaded.graph, 512, |id| {
                loaded.resolve(id)
            })
            .map_err(error)?;
        let angular = AngularMotionBatch::new(&loaded.graph, OBJECTS).map_err(error)?;
        let joint_targets = loaded
            .graph
            .components::<voxy_gameplay::PhysicsJoint>()
            .filter_map(|(_, joint)| Some((joint.target.clone(), loaded.resolve(&joint.target)?)))
            .collect();
        let graph = &loaded.graph;
        let physics = if graph.components::<CharacterBody>().next().is_some()
            || graph.components::<BoxCollider>().next().is_some()
        {
            let physics = CharacterPhysics::new(graph, 128, 128).with_depenetration(true);
            physics.validate_start(graph).map_err(error)?;
            Some(physics)
        } else {
            None
        };
        Ok(Self {
            angular,
            joint_targets,
            physics,
            physics_2d,
            physics_3d,
            triggers,
            triggers_2d,
            liquid,
            decals,
            particles,
            video: voxy_gameplay::SceneVideoRuntime::new(64),
        })
    }

    pub(super) fn decals(&self) -> &voxy_gameplay::SceneDecals {
        &self.decals
    }

    pub(super) fn particles(&self) -> &voxy_gameplay::ParticleSystem {
        &self.particles
    }

    pub(super) fn sync_character(&mut self, scene: &SceneGraph) -> Result<(), JsValue> {
        if let Some(physics) = &mut self.physics {
            physics.synchronize(scene).map_err(error)?;
        }
        Ok(())
    }

    pub(super) fn sync(&mut self, scene: &SceneGraph) -> Result<(), JsValue> {
        let resolve_joint = |id: &voxy_scene::ObjectId| {
            self.joint_targets
                .iter()
                .find_map(|(target, node)| (target == id).then_some(*node))
        };
        voxy_gameplay::synchronize_rigid_bodies(
            scene,
            Some(&mut self.physics_2d),
            Some(&mut self.physics_3d),
            resolve_joint,
        )
        .map_err(error)?;
        self.sync_character(scene)
    }

    pub(super) fn tick(
        &mut self,
        scene: &mut SceneGraph,
        behaviors: &mut BehaviorRunner,
        input: &mut InputMap,
        dt: f64,
        animations: root_motion::TickAnimations<'_>,
    ) -> Result<(), String> {
        let resolve_joint = |id: &voxy_scene::ObjectId| {
            self.joint_targets
                .iter()
                .find_map(|(target, node)| (target == id).then_some(*node))
        };
        self.angular
            .fixed_step(scene, dt)
            .map_err(|failure| failure.to_string())?;
        let couple = self
            .liquid
            .as_ref()
            .is_some_and(voxy_gameplay::SceneLiquidRuntime::couples_kinematic_boundaries);
        let mut platform = voxy_gameplay::step_kinematic_bodies_with_dynamics(
            scene,
            self.physics.as_ref(),
            dt,
            couple,
        )
        .map_err(|e| e.to_string())?;
        voxy_gameplay::SceneDynamics {
            particles: Some(&mut self.particles),
            decals: Some(&mut self.decals),
            physics_2d: Some(&mut self.physics_2d),
            physics_3d: Some(&mut self.physics_3d),
            ..Default::default()
        }
        .step(scene, behaviors, &mut platform, dt, resolve_joint)
        .map_err(|e| e.to_string())?;
        self.video
            .step(scene, dt as f32)
            .map_err(|e| e.to_string())?;
        voxy_gameplay::step_scene_physics_joints(scene, resolve_joint, dt as f32, &mut platform)?;
        if let Some(liquid) = &mut self.liquid {
            liquid
                .resolve_platform_tick(scene, self.physics.as_ref(), dt, &mut platform)
                .map_err(|e| e.to_string())?;
        }
        if let Some(physics) = &mut self.physics {
            let result = physics.with_platform_motion(&mut platform, |physics| {
                root_motion::apply_character_motion(physics, scene, input, dt, animations)
            });
            if result.is_err() {
                let _ = platform.rollback(scene);
            }
            result?;
        } else {
            input.finish_frame();
        }
        if let Some(liquid) = &mut self.liquid {
            liquid.publish_body_pose(scene).map_err(|e| e.to_string())?;
        }
        let events = match self.physics.as_mut() {
            Some(phys) => self.triggers.sample_character_tick(scene, phys),
            None => self.triggers.sample_tick(scene, None),
        }
        .map_err(|e| e.to_string())?;
        // `SceneDynamics::step` above already ran this step's 2D solver and
        // published the body poses sampled here.
        let events_2d = self.triggers_2d.update(scene).map_err(|e| e.to_string())?;
        // Deterministic delivery order: the unchanged 3D tracker sequence
        // first, then the 2D tracker's exits-before-enters `(trigger, collider)`
        // order. Every event is dispatched once.
        for event in events.into_iter().chain(events_2d) {
            voxy_gameplay::SceneSwitch::trigger(scene, event).map_err(|e| e.to_string())?;
            behaviors.trigger_event(scene, event);
            let trigger_decal = scene
                .component::<voxy_gameplay::TriggerDecal3D>(event.trigger)
                .map_err(|e| e.to_string())?
                .cloned();
            if event.phase == voxy_scene::TriggerPhase::Enter
                && let Some(trigger_decal) = trigger_decal.as_ref()
                && let Ok(world) = scene.world_matrix(event.trigger)
            {
                let (scale, rotation, translation) = world.to_scale_rotation_translation();
                self.decals
                    .spawn_triggered(
                        scene,
                        event.trigger,
                        voxy_scene::Transform {
                            translation,
                            rotation,
                            scale,
                        },
                        trigger_decal.decal.clone(),
                    )
                    .map_err(|e| e.to_string())?;
            }
            if event.phase == voxy_scene::TriggerPhase::Exit
                && let Some(trigger_decal) = trigger_decal.as_ref()
                && trigger_decal.despawn_on_exit
            {
                self.decals
                    .remove_triggered(scene, event.trigger)
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
}
