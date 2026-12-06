//! Fixed-step standalone game simulation, UI callbacks, scene transitions, and audio mixing.

#[path = "runtime/checkpoint.rs"]
mod checkpoint;

use super::loader::{
    LoadedPlayerProject, SCENE_CAPACITY, build_liquid_runtime, load_scene_audio_clips,
};
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use voxy_audio_device::OutputConnection;
use voxy_gameplay::{
    AngularMotionBatch, BACK, BoxCollider, CharacterBody, CharacterPhysics, FORWARD, FollowCamera,
    FollowSmoother, JUMP, LEFT, PlatformMotion, RIGHT, Scene2dPhysics, SceneAudioRuntime,
    SceneLiquidRuntime, SceneUiRuntime, SupportQueryBudget, TriggerEvent, TriggerTracker,
    UiActionEvent, UiActionHandlers, extract_scene_audio, prepare_npc_routes,
    step_kinematic_bodies_with_dynamics, step_scene_physics_joints, validate_game_descriptors,
    validate_game_descriptors_with_liquid_runtime, validate_physics_joints,
};
use voxy_input::InputMap;
use voxy_player::{parse_scene_load_action, register_builtin_ui_handlers};
use voxy_render::OrbitView;
use voxy_scene::{
    ComponentRegistry, LoadedScene, NodeId, RenderWorldCache, SceneSimulation, SimulationLimits,
};
use winit::keyboard::KeyCode;

pub const FIXED_DT: f64 = 1.0 / 60.0;
pub const AUDIO_RATE: u32 = 48_000;
const FRAMES_PER_STEP: usize = 800; // 48_000 / 60
/// Bounded backlog of PCM the device queue refused: one full worker queue
/// (`16_384` frames) so a stalled device cannot grow playback latency without limit.
const AUDIO_BACKLOG_FRAMES: usize = 16_384;

/// Appends refused PCM to the backlog and returns how many oldest frames were dropped
/// to respect `cap`. Dropping the oldest keeps playback close to the live timeline.
fn push_audio_backlog(pending: &mut Vec<[f32; 2]>, unsent: &[[f32; 2]], cap: usize) -> usize {
    pending.extend_from_slice(unsent);
    let excess = pending.len().saturating_sub(cap);
    if excess > 0 {
        pending.drain(..excess);
    }
    excess
}

#[derive(Debug)]
struct FollowState {
    target: NodeId,
    descriptor: FollowCamera,
    smoother: FollowSmoother,
    view: OrbitView,
}

impl FollowState {
    fn from_loaded(loaded: &LoadedScene) -> Result<Option<Self>, String> {
        let mut cameras = loaded.graph.active_components::<FollowCamera>();
        let Some((owner, descriptor)) = cameras.next() else {
            return Ok(None);
        };
        if cameras.next().is_some() || !descriptor.valid() {
            return Err("expected at most one valid game.follow-camera.v1".into());
        }
        let target = loaded
            .resolve(&descriptor.target)
            .ok_or_else(|| "follow camera target not found".to_owned())?;
        let mut view = loaded
            .graph
            .component::<OrbitView>(owner)
            .map_err(|e| e.to_string())?
            .cloned()
            .unwrap_or_default();
        let desired = loaded
            .graph
            .world_matrix(target)
            .map_err(|e| e.to_string())?
            .w_axis
            .truncate()
            .as_dvec3()
            + Vec3::from_array(descriptor.offset).as_dvec3();
        view.target = desired.as_vec3();
        view.legacy = false;
        if !view.valid() {
            return Err("follow camera target exceeds OrbitView bounds".into());
        }
        Ok(Some(Self {
            target,
            descriptor: descriptor.clone(),
            smoother: FollowSmoother::new(desired).map_err(|e| e.to_string())?,
            view,
        }))
    }

    fn advance(
        &mut self,
        simulation: &SceneSimulation,
        scene: &voxy_scene::SceneGraph,
        cache: &mut RenderWorldCache,
        elapsed: f64,
    ) -> Result<(), String> {
        let desired = simulation
            .render_world_cached(scene, cache, self.target)
            .map_err(|e| e.to_string())?
            .w_axis
            .truncate()
            .as_dvec3()
            + Vec3::from_array(self.descriptor.offset).as_dvec3();
        let next = self
            .smoother
            .advance(desired, self.descriptor.half_life, elapsed)
            .map_err(|e| e.to_string())?
            .as_vec3();
        let mut view = self.view.clone();
        view.target = next;
        if view.valid() {
            self.view = view;
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct StandaloneRuntime {
    pub registry: ComponentRegistry,
    pub project: LoadedPlayerProject,
    /// Original launch target, kept so a slot can be restored in a running window.
    pub target: PathBuf,
    resource_revision: Option<[u8; 32]>,
    pub simulation: SceneSimulation,
    pub physics: Option<CharacterPhysics>,
    pub physics_2d: Scene2dPhysics,
    pub angular: AngularMotionBatch,
    pub liquid: Option<SceneLiquidRuntime>,
    pub triggers: TriggerTracker,
    pub trigger_events: Vec<TriggerEvent>,
    pub ui: SceneUiRuntime,
    pub ui_actions: UiActionHandlers,
    pub pending_scene_load: Option<String>,
    pub input: InputMap,
    pub audio_clips: BTreeMap<String, voxy_audio::Clip>,
    pub audio_runtime: SceneAudioRuntime,
    pub audio_rms: f64,
    pub audio_samples: u64,
    /// Rendered PCM that the device queue refused. `OutputSender::submit_frames`
    /// documents that the caller retains the unsent suffix, so the player keeps it
    /// bounded instead of dropping it silently on every full queue.
    pending_pcm: Vec<[f32; 2]>,
    backlog_warned: bool,
    pub ticks: u64,
    pub scene_transitions: u64,
    pub render_worlds: RenderWorldCache,
    follow: Option<FollowState>,
    authored_view: Option<OrbitView>,
    joint_targets: Vec<(voxy_scene::ObjectId, NodeId)>,
}

fn simulation_limits() -> SimulationLimits {
    SimulationLimits {
        fixed_step: FIXED_DT,
        max_steps: 8,
        max_behaviors: 128,
        max_commands: 256,
    }
}

impl StandaloneRuntime {
    pub fn start(
        registry: ComponentRegistry,
        project: LoadedPlayerProject,
        enable_slots: bool,
    ) -> Result<Self, String> {
        let mut runtime = Self::build_for_loaded(registry, project, enable_slots)?;
        runtime.sync_and_mix_audio(1, None)?;
        Ok(runtime)
    }

    /// Re-opens the launch target and returns a runtime restored from `slot` at a
    /// completed frame. The caller swaps it in together with rebuilt render and
    /// audio resources, so a failed rebuild cannot leave mismatched state.
    pub fn reloaded_slot(&self, slot: &Path) -> Result<Self, String> {
        if self.target.as_os_str().is_empty() {
            return Err("player target path is not set".into());
        }
        let registry = self.registry.clone();
        let project = LoadedPlayerProject::open(&self.target, &registry)?;
        let mut reloaded = Self::load(slot, project, registry).map_err(|e| e.to_string())?;
        reloaded.target.clone_from(&self.target);
        Ok(reloaded)
    }

    /// Same reload contract as [`Self::reloaded_slot`] for bytes already read
    /// from a named save slot.
    pub fn reloaded_slot_bytes(&self, bytes: &[u8]) -> Result<Self, String> {
        if self.target.as_os_str().is_empty() {
            return Err("player target path is not set".into());
        }
        let registry = self.registry.clone();
        let project = LoadedPlayerProject::open(&self.target, &registry)?;
        let mut reloaded = Self::load_bytes(bytes, project, registry).map_err(|e| e.to_string())?;
        reloaded.target.clone_from(&self.target);
        Ok(reloaded)
    }

    fn build_for_loaded(
        registry: ComponentRegistry,
        mut project: LoadedPlayerProject,
        enable_slots: bool,
    ) -> Result<Self, String> {
        let resource_revision = enable_slots
            .then(|| checkpoint::project_key(&project, &project.active_scene_path))
            .transpose()
            .map_err(|e| e.to_string())?;
        validate_and_prepare_routes(&mut project.loaded)?;
        let liquid =
            build_liquid_runtime(&project.provider, &project.assets, &project.loaded.graph)?;
        if let Some(liq) = &liquid {
            validate_game_descriptors_with_liquid_runtime(&project.loaded.graph, 128, liq)
                .map_err(|e| e.to_string())?;
        } else {
            validate_game_descriptors(&project.loaded.graph, 128).map_err(|e| e.to_string())?;
        }
        let physics = init_character_physics(&project.loaded.graph)?;
        let physics_2d =
            Scene2dPhysics::build(&project.loaded.graph, 256).map_err(|e| e.to_string())?;
        let angular = AngularMotionBatch::new(&project.loaded.graph, SCENE_CAPACITY)
            .map_err(|e| e.to_string())?;
        let triggers = TriggerTracker::new(&project.loaded.graph, voxy_gameplay::MAX_TRIGGER_PAIRS)
            .map_err(|e| e.to_string())?;
        let joint_targets = collect_joint_targets(&project.loaded);
        let mut ui_actions = UiActionHandlers::new(&project.loaded.graph, 128, 128, 128);
        register_builtin_ui_handlers(&mut ui_actions).map_err(|e| e.to_string())?;
        let mut ui = SceneUiRuntime::new(128);
        ui.refresh(&project.loaded.graph, [1280.0, 720.0])
            .map_err(|e| e.to_string())?;
        let follow = FollowState::from_loaded(&project.loaded)?;
        let authored_view = project
            .loaded
            .graph
            .active_components::<OrbitView>()
            .next()
            .map(|(_, cam)| cam.clone());
        let simulation = SceneSimulation::new(&project.loaded.graph, simulation_limits())
            .map_err(|e| e.to_string())?;
        let audio_clips = load_scene_audio_clips(
            &project.provider,
            &project.assets,
            &project.loaded.graph,
            AUDIO_RATE,
        )?;
        let audio_runtime =
            SceneAudioRuntime::new(AUDIO_RATE, 128, 16).map_err(|e| e.to_string())?;
        Ok(Self {
            registry,
            project,
            target: PathBuf::new(),
            resource_revision,
            simulation,
            physics,
            physics_2d,
            angular,
            liquid,
            triggers,
            trigger_events: Vec::new(),
            ui,
            ui_actions,
            pending_scene_load: None,
            input: voxy_gameplay::player_input_with_gamepad().map_err(|e| e.to_string())?,
            audio_clips,
            audio_runtime,
            audio_rms: 0.0,
            audio_samples: 0,
            pending_pcm: Vec::new(),
            backlog_warned: false,
            ticks: 0,
            scene_transitions: 0,
            render_worlds: RenderWorldCache::default(),
            follow,
            authored_view,
            joint_targets,
        })
    }

    pub fn active_view(&self) -> Option<&OrbitView> {
        self.follow
            .as_ref()
            .map(|f| &f.view)
            .or(self.authored_view.as_ref())
    }

    pub fn set_key(&mut self, key: KeyCode, pressed: bool) -> Result<bool, String> {
        let control = match key {
            KeyCode::ArrowLeft | KeyCode::KeyA => LEFT,
            KeyCode::ArrowRight | KeyCode::KeyD => RIGHT,
            KeyCode::ArrowUp | KeyCode::KeyW => FORWARD,
            KeyCode::ArrowDown | KeyCode::KeyS => BACK,
            KeyCode::Space => JUMP,
            _ => return Ok(false),
        };
        self.input
            .event(control, if pressed { 1.0 } else { 0.0 })
            .map_err(|e| e.to_string())?;
        Ok(true)
    }

    pub fn trigger_ui_action(&mut self, event: UiActionEvent) -> Result<(), String> {
        if let Some(target) = parse_scene_load_action(&event.action) {
            self.pending_scene_load = Some(target.to_owned());
            return Ok(());
        }
        self.ui_actions
            .enqueue(&self.project.loaded.graph, event)
            .map_err(|e| e.to_string())
    }

    pub fn click_ui_at(&mut self, pos: [f32; 2], viewport: [f32; 2]) -> Result<bool, String> {
        self.ui
            .refresh(&self.project.loaded.graph, viewport)
            .map_err(|e| e.to_string())?;
        self.ui.pointer_move(Some(pos));
        let consumed = self.ui.pointer_press().map_err(|e| e.to_string())?;
        let (_, maybe_event) = self.ui.pointer_release();
        if let Some(event) = maybe_event {
            self.trigger_ui_action(event)?;
            return Ok(true);
        }
        Ok(consumed)
    }

    pub fn advance(
        &mut self,
        elapsed: f64,
        viewport: Vec2,
        audio_out: Option<&OutputConnection>,
    ) -> Result<u32, String> {
        for res in self
            .ui_actions
            .dispatch(&self.project.loaded.graph, self.simulation.commands())
            .map_err(|e| e.to_string())?
        {
            res.map_err(|e| e.to_string())?;
        }
        if let Some(physics) = &mut self.physics {
            physics
                .synchronize(&self.project.loaded.graph)
                .map_err(|e| e.to_string())?;
        }
        let stepped = self.step_simulation(elapsed)?;
        if stepped > 0 {
            self.sync_and_mix_audio(stepped, audio_out)?;
        }
        self.render_worlds.clear();
        if let Some(follow) = &mut self.follow {
            follow.advance(
                &self.simulation,
                &self.project.loaded.graph,
                &mut self.render_worlds,
                elapsed,
            )?;
        }
        let vp = [viewport.x.max(1.0), viewport.y.max(1.0)];
        self.ui
            .refresh(&self.project.loaded.graph, vp)
            .map_err(|e| e.to_string())?;
        if let Some(target_scene) = self.pending_scene_load.take() {
            self.transition_to_scene(&target_scene)?;
        }
        Ok(stepped)
    }

    fn step_simulation(&mut self, elapsed: f64) -> Result<u32, String> {
        let joint_targets = &self.joint_targets;
        let angular = &mut self.angular;
        let physics = &mut self.physics;
        let physics_2d = &mut self.physics_2d;
        let liquid = &mut self.liquid;
        let input = &mut self.input;
        let triggers = &mut self.triggers;
        let trigger_events = &mut self.trigger_events;

        let frame = self
            .simulation
            .advance_with_delivery(
                &mut self.project.loaded.graph,
                elapsed,
                |scene, behaviors, dt| {
                    angular.fixed_step(scene, dt).map_err(|e| e.to_string())?;
                    physics_2d
                        .step(scene, [0.0, -9.81], dt, 8)
                        .map_err(|e| e.to_string())?;
                    let couple = liquid
                        .as_ref()
                        .is_some_and(SceneLiquidRuntime::couples_kinematic_boundaries);
                    let mut platform: PlatformMotion =
                        step_kinematic_bodies_with_dynamics(scene, physics.as_ref(), dt, couple)
                            .map_err(|e| e.to_string())?;
                    step_scene_physics_joints(
                        scene,
                        |id| {
                            joint_targets
                                .iter()
                                .find_map(|(cand, node)| (cand == id).then_some(*node))
                        },
                        dt as f32,
                        &mut platform,
                    )?;
                    if let Some(liq) = liquid.as_mut() {
                        liq.resolve_platform_tick(scene, physics.as_ref(), dt, &mut platform)
                            .map_err(|e| e.to_string())?;
                    }
                    if let Some(phys) = physics.as_mut() {
                        let res = phys.with_platform_motion(&mut platform, |phys| {
                            phys.fixed_step(scene, input, dt)
                        });
                        if res.is_err() {
                            let _ = platform.rollback(scene);
                        }
                        res.map_err(|e| e.to_string())?;
                    } else {
                        input.finish_frame();
                    }
                    if let Some(liq) = liquid.as_mut() {
                        liq.publish_body_pose(scene).map_err(|e| e.to_string())?;
                    }
                    let sampled = if let Some(phys) = physics.as_mut() {
                        triggers.sample_character_tick(scene, phys)
                    } else {
                        triggers.sample_tick(scene, None)
                    }
                    .map_err(|e| e.to_string())?;
                    for ev in sampled {
                        if trigger_events.len() < 1024 {
                            trigger_events.push(ev);
                        }
                        behaviors.trigger_event(scene, ev);
                    }
                    Ok::<(), String>(())
                },
            )
            .map_err(|e| format!("{e:?}"))?;
        for cmd in frame.commands {
            cmd.map_err(|e| e.to_string())?;
        }
        if let Some(phys) = &mut self.physics {
            phys.synchronize(&self.project.loaded.graph)
                .map_err(|e| e.to_string())?;
        }
        let steps = frame.time.steps as u32;
        self.ticks = self.ticks.saturating_add(u64::from(steps));
        Ok(steps)
    }

    fn sync_and_mix_audio(
        &mut self,
        steps: u32,
        audio_out: Option<&OutputConnection>,
    ) -> Result<(), String> {
        let snapshot =
            extract_scene_audio(&self.project.loaded.graph, 128).map_err(|e| e.to_string())?;
        let clips = &self.audio_clips;
        self.audio_runtime
            .synchronize(&snapshot, |asset| {
                clips
                    .get(asset)
                    .cloned()
                    .ok_or_else(|| format!("missing loaded clip {asset}").into())
            })
            .map_err(|e| e.to_string())?;
        let frame_count = (steps as usize).saturating_mul(FRAMES_PER_STEP).max(1);
        let mut pcm = vec![[0.0_f32; 2]; frame_count];
        self.audio_runtime.render(&mut pcm);
        let mut energy = 0.0_f64;
        for sample in &pcm {
            energy += f64::from(sample[0]) * f64::from(sample[0])
                + f64::from(sample[1]) * f64::from(sample[1]);
        }
        let count = (pcm.len() * 2) as u64;
        let prev_energy = self.audio_rms * self.audio_rms * (self.audio_samples as f64);
        self.audio_samples = self.audio_samples.saturating_add(count);
        if self.audio_samples > 0 {
            self.audio_rms = ((prev_energy + energy) / (self.audio_samples as f64)).sqrt();
        }
        if let Some(conn) = audio_out {
            let mut frames = std::mem::take(&mut self.pending_pcm);
            frames.extend_from_slice(&pcm);
            let report = conn.sender().submit_frames(&frames);
            let unsent = &frames[report.submitted.min(frames.len())..];
            let dropped = push_audio_backlog(&mut self.pending_pcm, unsent, AUDIO_BACKLOG_FRAMES);
            if dropped > 0 && !self.backlog_warned {
                self.backlog_warned = true;
                eprintln!(
                    "voxy_player: audio output is behind; dropped {dropped} oldest PCM frames \
                     (queue {:?}, device made no space)",
                    report.stop
                );
            }
        } else {
            // No device connection: keep no stale PCM for a future device timeline.
            self.pending_pcm.clear();
        }
        Ok(())
    }

    pub fn transition_to_scene(&mut self, scene_rel: &str) -> Result<(), String> {
        let loaded = self.project.load_scene(scene_rel, &self.registry)?;
        // Session state owned by the launch target and the player, not by the scene:
        // a transition must not drop them, or F9 (`reloaded_slot`) loses its target and
        // held controls freeze until the next physical key edge.
        let prev_target = self.target.clone();
        let prev_input = self.input.checkpoint();
        let prev_ticks = self.ticks;
        let prev_transitions = self.scene_transitions;
        let prev_rms = self.audio_rms;
        let prev_samples = self.audio_samples;
        let next_project = LoadedPlayerProject {
            descriptor: self.project.descriptor.clone(),
            assets: self.project.assets.clone(),
            provider: self.project.provider.clone(),
            packaged: None,
            active_scene_path: scene_rel.to_owned(),
            loaded,
        };
        let mut rebuilt = Self::build_for_loaded(
            self.registry.clone(),
            next_project,
            self.resource_revision.is_some(),
        )?;
        rebuilt.ticks = prev_ticks;
        rebuilt.scene_transitions = prev_transitions.saturating_add(1);
        rebuilt.audio_rms = prev_rms;
        rebuilt.audio_samples = prev_samples;
        rebuilt.target = prev_target;
        rebuilt
            .input
            .restore_checkpoint(&prev_input)
            .map_err(|e| e.to_string())?;
        rebuilt.sync_and_mix_audio(1, None)?;
        rebuilt.project.packaged = self.project.packaged.take();
        *self = rebuilt;
        Ok(())
    }
}

fn validate_and_prepare_routes(loaded: &mut LoadedScene) -> Result<(), String> {
    validate_physics_joints(&loaded.graph, |id| loaded.resolve(id))?;
    let mut budget = SupportQueryBudget::new(65_536).map_err(|e| e.to_string())?;
    let routes = prepare_npc_routes(&loaded.graph, 128, &mut budget).map_err(|e| e.to_string())?;
    for (owner, route) in routes {
        loaded
            .graph
            .insert_component(owner, route)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn init_character_physics(
    graph: &voxy_scene::SceneGraph,
) -> Result<Option<CharacterPhysics>, String> {
    if graph.components::<CharacterBody>().next().is_none()
        && graph.components::<BoxCollider>().next().is_none()
    {
        return Ok(None);
    }
    let physics = CharacterPhysics::new(graph, 128, 128).with_depenetration(true);
    physics.validate_start(graph).map_err(|e| e.to_string())?;
    Ok(Some(physics))
}

fn collect_joint_targets(loaded: &LoadedScene) -> Vec<(voxy_scene::ObjectId, NodeId)> {
    loaded
        .graph
        .components::<voxy_gameplay::PhysicsJoint>()
        .filter_map(|(_, joint)| Some((joint.target.clone(), loaded.resolve(&joint.target)?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refused_pcm_is_retained_as_a_bounded_backlog() {
        let mut pending: Vec<[f32; 2]> = Vec::new();
        let unsent = [[0.1, 0.2], [0.3, 0.4], [0.5, 0.6]];
        // Everything the queue refused is kept, in order, and nothing is dropped.
        assert_eq!(push_audio_backlog(&mut pending, &unsent, 8), 0);
        assert_eq!(pending, unsent);
        // A later submission that still leaves a suffix keeps the earlier backlog ahead of it.
        let next = [[0.7, 0.8]];
        assert_eq!(push_audio_backlog(&mut pending, &next, 8), 0);
        assert_eq!(pending.len(), 4);
        assert_eq!(pending[0], unsent[0]);
        assert_eq!(pending[3], next[0]);
        // Sustained backpressure drops the oldest frames and respects the cap.
        let more = [[0.9, 1.0]; 6];
        assert_eq!(push_audio_backlog(&mut pending, &more, 4), 6);
        assert_eq!(pending.len(), 4);
        assert_eq!(pending[3], [0.9, 1.0]);
        // A cap of zero never accumulates.
        let mut empty: Vec<[f32; 2]> = Vec::new();
        assert_eq!(push_audio_backlog(&mut empty, &unsent, 0), 3);
        assert!(empty.is_empty());
    }
}
