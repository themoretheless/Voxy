//! Fixed-step standalone game simulation, UI callbacks, scene transitions, and audio mixing.

#[path = "runtime/checkpoint.rs"]
mod checkpoint;
mod prepare;
pub use prepare::SCENE_STACK_BYTES;
pub(crate) use prepare::Upcoming;

use super::loader::{
    LoadedPlayerProject, SCENE_CAPACITY, build_liquid_runtime, store::ResourceStore,
};
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use voxy_audio_device::OutputConnection;
use voxy_gameplay::{
    AngularMotionBatch, BoxCollider, CameraShake, CharacterBody, CharacterPhysics, FollowCamera,
    FollowSmoother, NavigationRuntime, NavigationRuntimeStatus, ParticleSystem, PlatformMotion,
    Scene2dAnimation, Scene2dPhysics, Scene2dTriggerTracker, Scene3dPhysics, SceneAudioRuntime,
    SceneDecals, SceneLiquidRuntime, SceneUiRuntime, SceneUiSnapshot, SupportQueryBudget,
    TriggerEvent, TriggerTracker, UiActionEvent, UiActionHandlers, extract_scene_audio,
    step_kinematic_bodies_with_dynamics, step_scene_physics_joints, validate_and_prepare_routes,
    validate_game_descriptors, validate_game_descriptors_with_liquid_runtime,
};
use voxy_input::InputMap;
use voxy_player::{parse_scene_load_action, register_builtin_ui_handlers};
use voxy_render::OrbitView;
use voxy_scene::{
    ComponentRegistry, LoadedScene, NodeId, RenderWorldCache, SceneSimulation, SimulationLimits,
};
use voxy_text::{FontLimits, TextFont};
use winit::keyboard::KeyCode;

pub const FIXED_DT: f64 = 1.0 / 60.0;
pub const AUDIO_RATE: u32 = voxy_audio_device::DEFAULT_MIXER_RATE;
const FRAMES_PER_STEP: usize = AUDIO_RATE as usize / 60;
/// Bounded backlog of PCM the device queue refused: one full worker queue
/// (`16_384` frames) so a stalled device cannot grow playback latency without limit.
const AUDIO_BACKLOG_FRAMES: usize = 16_384;

/// Consume the accepted prefix and bound the oldest refused PCM without
/// reallocating the shared mix/backlog buffer each tick.
fn retain_audio_backlog(pending: &mut Vec<[f32; 2]>, submitted: usize, cap: usize) -> usize {
    let accepted = submitted.min(pending.len());
    let dropped = (pending.len() - accepted).saturating_sub(cap);
    pending.drain(..accepted + dropped);
    dropped
}

fn select_follow_camera(
    graph: &voxy_scene::SceneGraph,
) -> Result<Option<(voxy_scene::NodeId, FollowCamera)>, String> {
    let mut selected = None;
    let mut count = 0_usize;
    for (owner, descriptor) in graph.active_components::<FollowCamera>() {
        count += 1;
        if !descriptor.valid() {
            return Err("invalid game.follow-camera.v1 descriptor".into());
        }
        let active = graph
            .component::<voxy_gameplay::ActiveCamera>(owner)
            .map_err(|error| error.to_string())?
            .is_some();
        if active {
            if selected.is_some() {
                return Err("multiple active game.active-camera.v1 markers".into());
            }
            selected = Some((owner, descriptor.clone()));
        }
    }
    if count == 0 {
        return Ok(None);
    }
    if let Some(active) = selected {
        return Ok(Some(active));
    }
    if count > 1 {
        return Err("multiple follow cameras require one game.active-camera.v1".into());
    }
    Ok(graph
        .active_components::<FollowCamera>()
        .next()
        .map(|(owner, descriptor)| (owner, descriptor.clone())))
}

fn select_secondary_camera(
    graph: &voxy_scene::SceneGraph,
) -> Result<Option<(voxy_scene::NodeId, FollowCamera)>, String> {
    let mut selected = None;
    for (owner, descriptor) in graph.active_components::<FollowCamera>() {
        if graph
            .component::<voxy_gameplay::SecondaryCamera>(owner)
            .map_err(|error| error.to_string())?
            .is_none()
        {
            continue;
        }
        if selected.is_some() {
            return Err("multiple game.secondary-camera.v1 markers".into());
        }
        if !descriptor.valid() {
            return Err("invalid game.follow-camera.v1 descriptor".into());
        }
        selected = Some((owner, descriptor.clone()));
    }
    Ok(selected)
}

// Rendering and screen rays need the same spatial camera in a fog volume.
// Keep the authored option untouched for round trips through a checkpoint.
fn spatial_view_for_fog(
    view: Option<&OrbitView>,
    graph: &voxy_scene::SceneGraph,
) -> Option<OrbitView> {
    if view.is_none_or(|v| v.legacy)
        && graph
            .active_components::<voxy_scene::FogVolume>()
            .any(|(_, volume)| volume.enabled)
    {
        let mut spatial = view.cloned().unwrap_or_default();
        spatial.legacy = false;
        Some(spatial)
    } else {
        view.cloned()
    }
}

fn apply_zoom(view: &mut OrbitView, factor: f32) {
    if !factor.is_finite() || factor <= 0.0 {
        return;
    }
    let mut next = view.clone();
    next.distance = (next.distance * factor).clamp(0.01, 10_000.0);
    if next.valid() {
        *view = next;
    }
}

fn apply_orbit(view: &mut OrbitView, delta_yaw: f32, delta_pitch: f32) {
    if !delta_yaw.is_finite() || !delta_pitch.is_finite() {
        return;
    }
    let mut next = view.clone();
    next.yaw += delta_yaw;
    next.pitch = (next.pitch + delta_pitch).clamp(-1.5, 1.5);
    if next.valid() {
        *view = next;
    }
}

fn screen_ray_for_view(
    view: &OrbitView,
    cursor: [f32; 2],
    viewport: [f32; 2],
) -> Option<([f64; 3], [f64; 3])> {
    if !cursor
        .iter()
        .chain(viewport.iter())
        .all(|value| value.is_finite())
        || viewport.iter().any(|value| *value <= 0.0)
        || cursor.iter().any(|value| *value < 0.0)
    {
        return None;
    }
    let camera = view
        .scene_camera(Vec2::new(viewport[0], viewport[1]))
        .ok()??;
    let inverse = camera.view_projection().ok()?.inverse();
    let ndc = [
        2.0 * cursor[0] / viewport[0] - 1.0,
        1.0 - 2.0 * cursor[1] / viewport[1],
    ];
    let mut near = inverse * glam::Vec4::new(ndc[0], ndc[1], 0.0, 1.0);
    let mut far = inverse * glam::Vec4::new(ndc[0], ndc[1], 1.0, 1.0);
    if near.w.abs() < 1e-6 || far.w.abs() < 1e-6 {
        return None;
    }
    near /= near.w;
    far /= far.w;
    let direction = (far - near).truncate();
    let length = direction.length();
    if length <= 1e-9 {
        return None;
    }
    Some((
        [f64::from(near.x), f64::from(near.y), f64::from(near.z)],
        [
            f64::from(direction.x / length),
            f64::from(direction.y / length),
            f64::from(direction.z / length),
        ],
    ))
}

#[derive(Debug)]
struct FollowState {
    owner: NodeId,
    target: NodeId,
    descriptor: FollowCamera,
    smoother: FollowSmoother,
    view: OrbitView,
}

impl FollowState {
    fn from_loaded(loaded: &LoadedScene) -> Result<Option<Self>, String> {
        Self::from_loaded_with_marker(loaded, false)
    }

    fn from_loaded_secondary(loaded: &LoadedScene) -> Result<Option<Self>, String> {
        Self::from_loaded_with_marker(loaded, true)
    }

    fn from_loaded_with_marker(
        loaded: &LoadedScene,
        secondary: bool,
    ) -> Result<Option<Self>, String> {
        let selected = if secondary {
            select_secondary_camera(&loaded.graph)?
        } else {
            select_follow_camera(&loaded.graph)?
        };
        let Some((owner, descriptor)) = selected else {
            return Ok(None);
        };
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
            owner,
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
    pub animation_time: f32,
    pub physics: Option<CharacterPhysics>,
    pub physics_2d: Scene2dPhysics,
    pub animation_2d: Scene2dAnimation,
    pub video: voxy_gameplay::SceneVideoRuntime,
    pub animations: voxy_model_runtime::AnimationRuntime,
    pub(super) models: super::loader::models::ModelResources,
    /// Decoded inputs kept for later scenes of the same project.
    resources: ResourceStore,
    preparation: prepare::Preparation,
    pub particles: ParticleSystem,
    pub decals: SceneDecals,
    pub camera_shake: CameraShake,
    pub physics_3d: Scene3dPhysics,
    pub angular: AngularMotionBatch,
    pub liquid: Option<SceneLiquidRuntime>,
    pub triggers: TriggerTracker,
    pub triggers_2d: Scene2dTriggerTracker,
    pub trigger_events: Vec<TriggerEvent>,
    pub ui: SceneUiRuntime,
    pub activation_keys: u8,
    pub rebind_overlay: Option<SceneUiSnapshot>,
    pub ui_fonts: BTreeMap<String, TextFont>,
    pub(super) controls_font: TextFont,
    pub ui_actions: UiActionHandlers,
    pub pending_scene_load: Option<String>,
    pub input: InputMap,
    pub key_map: voxy_player::desktop::DesktopKeys,
    pub audio_clips: BTreeMap<String, voxy_audio::Clip>,
    pub audio_runtime: SceneAudioRuntime,
    pub audio_rms: f64,
    pub audio_samples: u64,
    /// Remaining frames of the reconnect fade-in ramp.
    pub audio_fade_in: u32,
    /// Rendered PCM that the device queue refused. `OutputSender::submit_frames`
    /// documents that the caller retains the unsent suffix, so the player keeps it
    /// bounded instead of dropping it silently on every full queue.
    pending_pcm: Vec<[f32; 2]>,
    backlog_warned: bool,
    pub ticks: u64,
    pub scene_transitions: u64,
    pub render_worlds: RenderWorldCache,
    follow: Option<FollowState>,
    secondary_follow: Option<FollowState>,
    authored_view: Option<OrbitView>,
    joint_targets: Vec<(voxy_scene::ObjectId, NodeId)>,
    navigation: NavigationRuntime,
}

/// This identifier only has meaning inside our render-only controls snapshot.
/// A project may legitimately declare the same asset id with its own bytes.
pub const OVERLAY_FONT: &str = "voxy-controls";

fn load_ui_fonts(project: &LoadedPlayerProject) -> Result<voxy_gameplay::SceneFonts, String> {
    voxy_gameplay::load_scene_fonts(&project.assets, &project.loaded.graph, |id, limit| {
        project.provider.read(id, limit)
    })
}

/// Normalizes a POSIX locale value (`ru_RU.UTF-8`, `sr_RS@latin`) to a BCP
/// 47-like tag (`ru-RU`, `sr-RS`) for the shared scene locale matcher.
///
/// The encoding and modifier suffix is dropped and `_` becomes `-`. The
/// locale-neutral `C` and `POSIX` settings and malformed values yield `None`.
fn normalize_host_locale(value: &str) -> Option<String> {
    let base = value.split(['.', '@']).next().unwrap_or_default().trim();
    if base.is_empty() || base.eq_ignore_ascii_case("C") || base.eq_ignore_ascii_case("POSIX") {
        return None;
    }
    let tag = base.replace('_', "-");
    if !tag.is_ascii() {
        return None;
    }
    let mut parts = tag.split('-');
    let language = parts.next()?;
    if !(2..=8).contains(&language.len())
        || !language.bytes().all(|byte| byte.is_ascii_alphabetic())
        || parts
            .any(|part| part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    {
        return None;
    }
    Some(tag)
}

/// Picks the POSIX message locale (`LC_ALL` over `LANG`) and converts it to a
/// BCP 47-like tag. An explicitly set `LC_ALL` wins even when it names an
/// unmatchable locale such as `C`; an empty value falls through to `LANG`.
fn host_locale_tag_from_values(lc_all: Option<&str>, lang: Option<&str>) -> Option<String> {
    for value in [lc_all, lang].into_iter().flatten() {
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        return normalize_host_locale(value);
    }
    None
}

fn host_locale_tag_from_env() -> Option<String> {
    let lc_all = std::env::var("LC_ALL").ok();
    let lang = std::env::var("LANG").ok();
    host_locale_tag_from_values(lc_all.as_deref(), lang.as_deref())
}

/// Applies a requested host tag only to scenes without an active authored
/// `LocalizationLocale`. Returns the matched declared locale, if any.
fn apply_startup_locale_tag(
    loaded: &mut LoadedScene,
    requested_tag: Option<&str>,
) -> Result<Option<String>, String> {
    if loaded
        .graph
        .active_components::<voxy_gameplay::LocalizationLocale>()
        .next()
        .is_some()
    {
        return Ok(None);
    }
    let Some(tag) = requested_tag.map(str::trim).filter(|tag| !tag.is_empty()) else {
        return Ok(None);
    };
    voxy_gameplay::switch_loaded_scene_locale_for_tag(loaded, tag)
        .map_err(|error| error.to_string())
}

/// Fresh native scene builds (launch and in-session scene transitions) consult
/// the process locale when the scene does not author an active selection.
/// Checkpoint restores do not call this helper and preserve the saved locale.
fn apply_host_startup_locale(loaded: &mut LoadedScene) -> Result<(), String> {
    apply_startup_locale_tag(loaded, host_locale_tag_from_env().as_deref()).map(|_| ())
}

pub(super) fn load_controls_font() -> Result<TextFont, String> {
    TextFont::parse(
        include_bytes!("../../../examples/reference-3d-action/fonts/axis.ttf"),
        FontLimits {
            max_font_bytes: 128 * 1024,
            max_glyph_pixels: 16384,
            max_size: 128.,
        },
    )
    .map_err(|e| format!("built-in controls font: {e}"))
}

use voxy_player::desktop::default_key_map;

fn simulation_limits() -> SimulationLimits {
    voxy_player::desktop::save::SIMULATION
}

impl StandaloneRuntime {
    /// Resolve an authored or overlay font without changing the project registry.
    #[must_use]
    pub fn display_font(&self, id: &str) -> Option<&TextFont> {
        if self.rebind_overlay.is_some() {
            (id == OVERLAY_FONT).then_some(&self.controls_font)
        } else {
            self.ui_fonts.get(id)
        }
    }

    pub fn start(
        registry: ComponentRegistry,
        project: LoadedPlayerProject,
        enable_slots: bool,
    ) -> Result<Self, String> {
        let mut resources = ResourceStore::default();
        let mut runtime = Self::build_for_loaded(registry, project, enable_slots, &mut resources)?;
        runtime.resources = resources;
        runtime.sync_and_mix_audio(0, None)?;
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
        reloaded.preparation.enable_like(&self.preparation);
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
        reloaded.preparation.enable_like(&self.preparation);
        Ok(reloaded)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "player runtime construction composes all bounded subsystems and navigation state"
    )]
    fn build_for_loaded(
        registry: ComponentRegistry,
        mut project: LoadedPlayerProject,
        enable_slots: bool,
        resources: &mut ResourceStore,
    ) -> Result<Self, String> {
        resources.begin_scene();
        let resource_revision = enable_slots
            .then(|| {
                let scene = &project.active_scene_path;
                resources.project_key(&project.provider, scene, || {
                    checkpoint::project_key(&project, scene).map_err(|e| e.to_string())
                })
            })
            .transpose()?;
        validate_and_prepare_routes(&mut project.loaded)?;
        let mut navigation_budget = SupportQueryBudget::new(65_536).map_err(|e| e.to_string())?;
        let navigation = NavigationRuntime::from_scene_with_active_bake(
            &project.loaded.graph,
            |id| project.loaded.resolve(id),
            &mut navigation_budget,
        )
        .map_err(|e| e.to_string())?;
        let liquid =
            build_liquid_runtime(&project.provider, &project.assets, &project.loaded.graph)?;
        if let Some(liq) = &liquid {
            validate_game_descriptors_with_liquid_runtime(&project.loaded.graph, 128, liq)
                .map_err(|e| e.to_string())?;
        } else {
            validate_game_descriptors(&project.loaded.graph, 128).map_err(|e| e.to_string())?;
        }
        apply_host_startup_locale(&mut project.loaded)?;
        let models = super::loader::models::ModelResources::load(&mut project, resources)?;
        let physics = init_character_physics(&project.loaded.graph)?;
        let physics_2d =
            Scene2dPhysics::build(&project.loaded.graph, 256).map_err(|e| e.to_string())?;
        let animation_2d =
            Scene2dAnimation::build(&project.loaded.graph).map_err(|e| e.to_string())?;
        let particles =
            ParticleSystem::build(&project.loaded.graph, 4096).map_err(|e| e.to_string())?;
        let decals = SceneDecals::build(&project.loaded.graph).map_err(|e| e.to_string())?;
        let physics_3d = Scene3dPhysics::build_with_joints(&project.loaded.graph, 512, |id| {
            project.loaded.reserved_node(id)
        })
        .map_err(|e| e.to_string())?;
        let angular = AngularMotionBatch::new(&project.loaded.graph, SCENE_CAPACITY)
            .map_err(|e| e.to_string())?;
        let triggers = TriggerTracker::new(&project.loaded.graph, voxy_gameplay::MAX_TRIGGER_PAIRS)
            .map_err(|e| e.to_string())?;
        let triggers_2d =
            Scene2dTriggerTracker::new(&project.loaded.graph, voxy_gameplay::MAX_TRIGGER_PAIRS_2D)
                .map_err(|e| e.to_string())?;
        let joint_targets = collect_joint_targets(&project.loaded);
        let ui_fonts = load_ui_fonts(&project)?;
        let mut ui_actions = UiActionHandlers::new(&project.loaded.graph, 128, 128, 128);
        register_builtin_ui_handlers(&mut ui_actions).map_err(|e| e.to_string())?;
        let mut ui = SceneUiRuntime::new(128);
        ui.refresh(&project.loaded.graph, [1280.0, 720.0])
            .map_err(|e| e.to_string())?;
        let follow = FollowState::from_loaded(&project.loaded)?;
        let secondary_follow = FollowState::from_loaded_secondary(&project.loaded)?;
        let authored_view = project
            .loaded
            .graph
            .active_components::<OrbitView>()
            .next()
            .map(|(_, cam)| cam.clone());
        let simulation = SceneSimulation::new(&project.loaded.graph, simulation_limits())
            .map_err(|e| e.to_string())?;
        let audio_clips = resources.scene_clips(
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
            animation_time: 0.0,
            animations: Default::default(),
            models,
            resources: ResourceStore::default(),
            preparation: Default::default(),
            physics,
            physics_2d,
            animation_2d,
            video: voxy_gameplay::SceneVideoRuntime::new(64),
            particles,
            decals,
            camera_shake: CameraShake::default(),
            physics_3d,
            angular,
            liquid,
            triggers,
            triggers_2d,
            trigger_events: Vec::new(),
            ui,
            activation_keys: 0,
            rebind_overlay: None,
            ui_fonts,
            controls_font: load_controls_font()?,
            ui_actions,
            pending_scene_load: None,
            input: voxy_gameplay::player_input_with_gamepad().map_err(|e| e.to_string())?,
            key_map: default_key_map(),
            audio_clips,
            audio_runtime,
            audio_rms: 0.0,
            audio_samples: 0,
            audio_fade_in: 0,
            pending_pcm: Vec::new(),
            backlog_warned: false,
            ticks: 0,
            scene_transitions: 0,
            render_worlds: RenderWorldCache::default(),
            follow,
            secondary_follow,
            authored_view,
            joint_targets,
            navigation,
        })
    }

    /// Dynamic navigation runtime diagnostics for the current scene.
    #[must_use]
    pub fn navigation_status(&self) -> NavigationRuntimeStatus {
        self.navigation.status()
    }

    pub fn active_view(&self) -> Option<&OrbitView> {
        self.follow
            .as_ref()
            .map(|f| &f.view)
            .or(self.authored_view.as_ref())
    }

    /// Active view with the current deterministic camera-shake offset applied.
    #[must_use]
    pub fn shaken_view(&self) -> Option<OrbitView> {
        let mut view = spatial_view_for_fog(self.active_view(), &self.project.loaded.graph)?;
        let offset = self.camera_shake.sample();
        view.target += glam::Vec3::new(offset[0], offset[1], offset[2]);
        let angles = self.camera_shake.sample_angles();
        view.yaw += angles[0];
        view.pitch = (view.pitch + angles[1]).clamp(-1.5, 1.5);
        Some(view)
    }

    /// Orbits the active follow camera by the given yaw/pitch deltas.
    pub fn orbit_camera(&mut self, delta_yaw: f32, delta_pitch: f32) {
        if let Some(follow) = &mut self.follow {
            apply_orbit(&mut follow.view, delta_yaw, delta_pitch);
        } else if let Some(view) = &mut self.authored_view {
            apply_orbit(view, delta_yaw, delta_pitch);
        }
    }

    /// Scales the active camera distance, clamped to the valid `OrbitView` range.
    pub fn zoom_camera(&mut self, factor: f32) {
        if let Some(follow) = &mut self.follow {
            apply_zoom(&mut follow.view, factor);
        } else if let Some(view) = &mut self.authored_view {
            apply_zoom(view, factor);
        }
    }

    pub fn secondary_view(&self) -> Option<&OrbitView> {
        self.secondary_follow.as_ref().map(|follow| &follow.view)
    }

    /// Unprojects a viewport cursor into a world-space ray from the active camera.
    pub fn screen_ray(&self, cursor: [f32; 2], viewport: [f32; 2]) -> Option<([f64; 3], [f64; 3])> {
        let view = self.shaken_view()?;
        screen_ray_for_view(&view, cursor, viewport)
    }

    /// Picks the closest scene-3D shape under the cursor.
    /// # Errors
    /// Propagates invalid ray/query configuration.
    pub fn pick_at(
        &self,
        cursor: [f32; 2],
        viewport: [f32; 2],
    ) -> Result<Option<voxy_gameplay::RaycastHit>, String> {
        let Some((origin, direction)) = self.screen_ray(cursor, viewport) else {
            return Ok(None);
        };
        self.physics_3d
            .raycast(origin, direction, 10_000.0)
            .map_err(|error| error.to_string())
    }

    pub fn set_key(&mut self, key: KeyCode, pressed: bool) -> Result<bool, String> {
        self.key_map
            .event(&mut self.input, key, pressed)
            .map_err(|e| e.to_string())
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
            .map_err(|error| error.to_string())?;
        let caret = self.ui_text_caret_layout(pos);
        let (consumed, maybe_event) = voxy_player::scene_input::click_with_caret(
            &mut self.ui,
            &mut self.project.loaded.graph,
            pos,
            viewport,
            caret,
        )
        .map_err(|e| e.to_string())?;
        if let Some(event) = maybe_event {
            self.trigger_ui_action(event)?;
            return Ok(true);
        }
        Ok(consumed)
    }

    pub fn ui_page_scroll(&mut self, direction: i32) -> Result<bool, String> {
        self.ui
            .scroll_focused_page(&mut self.project.loaded.graph, direction)
            .map_err(|error| error.to_string())
    }

    pub fn ui_pointer_press_at(
        &mut self,
        pos: [f32; 2],
        viewport: [f32; 2],
    ) -> Result<bool, String> {
        self.ui_pointer_press_with_shift_at(pos, viewport, false)
    }

    /// Pointer press with Shift-click semantics for editable text selection.
    /// Plain presses delegate here with `shift = false`; desktop window input
    /// forwards its keyboard Shift state so Shift+click extends the selection
    /// from the current anchor/caret while plain clicks still collapse it.
    pub fn ui_pointer_press_with_shift_at(
        &mut self,
        pos: [f32; 2],
        viewport: [f32; 2],
        shift: bool,
    ) -> Result<bool, String> {
        self.ui
            .refresh(&self.project.loaded.graph, viewport)
            .map_err(|e| e.to_string())?;
        if self
            .ui
            .begin_scrollbar_drag(&self.project.loaded.graph, pos)
        {
            return Ok(true);
        }
        if self
            .ui
            .scrollbar_track_click(&mut self.project.loaded.graph, pos)
            .map_err(|error| error.to_string())?
        {
            return Ok(true);
        }
        if let Some((owner, layout)) = self.ui_text_caret_layout(pos) {
            self.ui.set_text_caret_layout(owner, layout);
        }
        self.ui.pointer_move(Some(pos));
        self.ui
            .pointer_press_with_shift(shift)
            .map_err(|e| e.to_string())
    }

    /// Publish exact glyph caret boundaries for a press on an editable field
    /// using the player's prepared UI fonts; non-text targets need no layout.
    fn ui_text_caret_layout(
        &self,
        pos: [f32; 2],
    ) -> Option<(NodeId, voxy_gameplay::TextCaretLayout)> {
        let (owner, enabled) = self.ui.pointer_target(pos)?;
        if !enabled {
            return None;
        }
        let snapshot = self.ui.snapshot_with_text()?;
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)?;
        element.text_input.as_ref()?;
        let runs = voxy_gameplay::prepare_ui_text_at_cursor(
            &snapshot,
            |id| self.display_font(id),
            self.ui.focused_text_display_cursor(),
        )
        .ok()?;
        let label = runs.iter().find(|label| label.owner == owner)?;
        Some((owner, voxy_gameplay::TextCaretLayout::from_prepared(label)?))
    }

    pub fn ui_pinch_at(
        &mut self,
        pos: [f32; 2],
        viewport: [f32; 2],
        ratio: f32,
    ) -> Result<bool, String> {
        self.ui
            .refresh(&self.project.loaded.graph, viewport)
            .map_err(|e| e.to_string())?;
        self.ui
            .pinch_at(&mut self.project.loaded.graph, pos, ratio)
            .map_err(|e| e.to_string())
    }

    pub fn ui_drag_at(&mut self, pos: [f32; 2], viewport: [f32; 2]) -> Result<bool, String> {
        self.ui
            .refresh(&self.project.loaded.graph, viewport)
            .map_err(|e| e.to_string())?;
        if self.ui.scrollbar_dragging() {
            return self
                .ui
                .drag_scrollbar(&mut self.project.loaded.graph, pos)
                .map_err(|e| e.to_string());
        }
        self.ui.pointer_move(Some(pos));
        self.ui
            .drag_scroll(&mut self.project.loaded.graph)
            .map_err(|e| e.to_string())
    }

    pub fn ui_pointer_release_at(
        &mut self,
        pos: [f32; 2],
        viewport: [f32; 2],
    ) -> Result<(bool, Option<voxy_gameplay::UiActionEvent>), String> {
        self.ui
            .refresh(&self.project.loaded.graph, viewport)
            .map_err(|e| e.to_string())?;
        self.ui.end_scrollbar_drag();
        self.ui.pointer_move(Some(pos));
        let (mut consumed, mut event) = self.ui.pointer_release();
        if self
            .ui
            .click_dropdown(&mut self.project.loaded.graph, viewport, pos)
            .map_err(|e| e.to_string())?
        {
            consumed = true;
        }
        if event.is_none()
            && let Some(control) = self.ui.take_control_event()
            && let Some(action) = control.action
        {
            event = Some(voxy_gameplay::UiActionEvent {
                owner: control.owner,
                action,
            });
        }
        Ok((consumed, event))
    }

    pub fn ui_key_at(
        &mut self,
        edge: voxy_player::desktop::KeyEdge,
        viewport: [f32; 2],
    ) -> Result<(bool, Option<voxy_gameplay::UiActionEvent>), String> {
        voxy_player::desktop::ui_key(
            &mut self.ui,
            &mut self.activation_keys,
            &self.project.loaded.graph,
            viewport,
            edge,
        )
        .map_err(|e| e.to_string())
    }

    pub fn set_focused(&mut self, focused: bool) {
        self.input.set_focused(focused);
        if !focused {
            self.key_map.clear_held();
            self.ui.cancel();
            self.activation_keys = 0;
        }
    }

    pub fn scroll_ui_at(
        &mut self,
        pos: [f32; 2],
        viewport: [f32; 2],
        delta: [f32; 2],
    ) -> Result<bool, String> {
        self.ui
            .refresh(&self.project.loaded.graph, viewport)
            .map_err(|e| e.to_string())?;
        self.ui
            .scroll_at(&mut self.project.loaded.graph, pos, delta)
            .map_err(|e| e.to_string())
    }

    fn refresh_follow_camera(&mut self) -> Result<(), String> {
        let Some((owner, descriptor)) = select_follow_camera(&self.project.loaded.graph)? else {
            self.follow = None;
            return Ok(());
        };
        if self
            .follow
            .as_ref()
            .is_some_and(|follow| follow.owner == owner && follow.descriptor == descriptor)
        {
            return Ok(());
        }
        self.follow = FollowState::from_loaded(&self.project.loaded)?;
        self.secondary_follow = FollowState::from_loaded_secondary(&self.project.loaded)?;
        Ok(())
    }

    pub fn advance(
        &mut self,
        elapsed: f64,
        viewport: Vec2,
        audio_out: Option<&OutputConnection>,
    ) -> Result<u32, String> {
        prepare::Preparation::update(self);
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
        let look_x = self.input.state("look_x").map_or(0.0, |state| state.value);
        let look_y = self.input.state("look_y").map_or(0.0, |state| state.value);
        if look_x != 0.0 || look_y != 0.0 {
            self.orbit_camera(
                look_x * elapsed as f32 * 2.5,
                -look_y * elapsed as f32 * 2.0,
            );
        }
        self.animation_time = (self.animation_time + elapsed as f32).min(86_400.0);
        let stepped = self.step_simulation(elapsed)?;
        self.refresh_navigation()?;
        self.camera_shake.update(elapsed as f32);
        if stepped > 0 {
            self.sync_and_mix_audio(stepped, audio_out)?;
        }
        self.render_worlds.clear();
        self.refresh_follow_camera()?;
        if let Some(follow) = &mut self.follow {
            follow.advance(
                &self.simulation,
                &self.project.loaded.graph,
                &mut self.render_worlds,
                elapsed,
            )?;
        }
        if let Some(follow) = &mut self.secondary_follow {
            follow.advance(
                &self.simulation,
                &self.project.loaded.graph,
                &mut self.render_worlds,
                elapsed,
            )?;
        }
        let vp = [viewport.x.max(1.0), viewport.y.max(1.0)];
        // Advance opt-in scroll inertia before the refresh so the accepted
        // snapshot (hover, scrollbars, text overlay) sees this tick's offset.
        self.ui
            .advance_scroll_inertia(&mut self.project.loaded.graph, elapsed as f32)
            .map_err(|e| e.to_string())?;
        self.ui
            .refresh(&self.project.loaded.graph, vp)
            .map_err(|e| e.to_string())?;
        self.ui
            .update_hover(&self.project.loaded.graph, elapsed as f32)
            .map_err(|e| e.to_string())?;
        if let Some(target_scene) = self.pending_scene_load.take() {
            self.transition_to_scene(&target_scene)?;
        }
        Ok(stepped)
    }

    /// Rebuilds navigation routes when navigation-relevant scene content changed.
    ///
    /// Budget/admission/validation rejections preserve the previous published
    /// routes and are exposed through [`Self::navigation_status`]; unreachable
    /// destinations drop their stale route safely rather than steering through
    /// new obstacles.
    fn refresh_navigation(&mut self) -> Result<(), String> {
        let mut budget = SupportQueryBudget::new(65_536).map_err(|e| e.to_string())?;
        match self.navigation.refresh(
            &self.project.loaded.graph,
            |id| self.project.loaded.resolve(id),
            &mut budget,
        ) {
            Ok(refresh) => {
                if refresh.route_updates.is_empty() {
                    return Ok(());
                }
                refresh
                    .apply_to_scene(&mut self.project.loaded.graph)
                    .map_err(|e| e.to_string())?;
                if let Some(physics) = &mut self.physics {
                    physics
                        .synchronize(&self.project.loaded.graph)
                        .map_err(|e| e.to_string())?;
                }
            }
            Err(error) => {
                if std::env::var_os("VOXY_NAVMESH_TRACE").is_some() {
                    eprintln!("NAVMESH DYNAMIC rejected: {error}");
                }
            }
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "fixed-step system composition is one ordered closure"
    )]
    fn step_simulation(&mut self, elapsed: f64) -> Result<u32, String> {
        let joint_targets = &self.joint_targets;
        let angular = &mut self.angular;
        let physics = &mut self.physics;
        let physics_2d = &mut self.physics_2d;
        let animation_2d = &mut self.animation_2d;
        let video = &mut self.video;
        let models = &self.models;
        let animations = &mut self.animations;
        let has_playback = !models.revisions.is_empty();
        if has_playback {
            animations
                .synchronize(&self.project.loaded.graph)
                .map_err(|e| e.to_string())?;
        }
        let particles = &mut self.particles;
        let decals = &mut self.decals;
        let physics_3d = &mut self.physics_3d;
        let liquid = &mut self.liquid;
        let input = &mut self.input;
        let triggers = &mut self.triggers;
        let triggers_2d = &mut self.triggers_2d;
        let trigger_events = &mut self.trigger_events;

        let resolve_joint = |id: &voxy_scene::ObjectId| {
            joint_targets
                .iter()
                .find_map(|(cand, node)| (cand == id).then_some(*node))
        };
        let frame = self
            .simulation
            .advance_with_delivery(
                &mut self.project.loaded.graph,
                elapsed,
                |scene, behaviors, dt| {
                    angular.fixed_step(scene, dt).map_err(|e| e.to_string())?;
                    let couple = liquid
                        .as_ref()
                        .is_some_and(SceneLiquidRuntime::couples_kinematic_boundaries);
                    let mut platform: PlatformMotion =
                        step_kinematic_bodies_with_dynamics(scene, physics.as_ref(), dt, couple)
                            .map_err(|e| e.to_string())?;
                    voxy_gameplay::SceneDynamics {
                        animation: Some(animation_2d),
                        particles: Some(particles),
                        decals: Some(decals),
                        physics_2d: Some(physics_2d),
                        physics_3d: Some(physics_3d),
                    }
                    .step(scene, behaviors, &mut platform, dt, resolve_joint)
                    .map_err(|e| e.to_string())?;
                    video.step(scene, dt as f32).map_err(|e| e.to_string())?;
                    step_scene_physics_joints(scene, resolve_joint, dt as f32, &mut platform)?;
                    let graphs = models.prepare(scene, dt)?;
                    // A rejected animation/character tick must not consume
                    // time in any participating liquid or animation owner.
                    let mut staged_liquid = has_playback.then(|| liquid.clone());
                    let participating = staged_liquid.as_mut().unwrap_or(liquid);
                    if let Some(liq) = participating.as_mut() {
                        liq.resolve_platform_tick(scene, physics.as_ref(), dt, &mut platform)
                            .map_err(|e| e.to_string())?;
                    }
                    let next = if let Some(phys) = physics.as_mut() {
                        let res = phys.with_platform_motion(&mut platform, |phys| {
                            if !has_playback {
                                return phys
                                    .fixed_step(scene, input, dt)
                                    .map(|()| None)
                                    .map_err(|e| e.to_string());
                            }
                            voxy_model_runtime::locomotion::fixed_step(
                                animations,
                                scene,
                                &models.revisions,
                                phys,
                                input,
                                dt,
                            )
                            .map(Some)
                            .map_err(|e| match e {
                                voxy_gameplay::CharacterTickError::Physics(e) => e.to_string(),
                                voxy_gameplay::CharacterTickError::Preparation(e) => e.to_string(),
                            })
                        });
                        if res.is_err() {
                            platform.rollback(scene).map_err(|e| e.to_string())?;
                        }
                        res?
                    } else {
                        let next = has_playback
                            .then(|| animations.prepare_wall(scene, &models.revisions, dt))
                            .transpose()
                            .map_err(|e| e.to_string())?;
                        if next.as_ref().is_some_and(|candidate| {
                            candidate.requires_pose_preparation()
                                || !candidate.motions().is_empty()
                                || !candidate.trajectories().is_empty()
                        }) {
                            return Err("root motion requires a physics runtime".into());
                        }
                        input.finish_frame();
                        next
                    };
                    if let Some(liq) = participating.as_mut() {
                        liq.publish_body_pose(scene).map_err(|e| e.to_string())?;
                    }
                    graphs.publish(scene)?;
                    if let Some(candidate) = next {
                        *animations = candidate;
                    }
                    if let Some(candidate) = staged_liquid {
                        *liquid = candidate;
                    }
                    let sampled = if let Some(phys) = physics.as_mut() {
                        triggers.sample_character_tick(scene, phys)
                    } else {
                        triggers.sample_tick(scene, None)
                    }
                    .map_err(|e| e.to_string())?;
                    // `SceneDynamics::step` above already ran this step's 2D
                    // solver and published the body poses sampled here.
                    let sampled_2d = triggers_2d.update(scene).map_err(|e| e.to_string())?;
                    if has_playback {
                        for (owner, event) in animations.take_events() {
                            behaviors.animation_event(scene, owner, &event.name, event.phase);
                        }
                    }
                    // Deterministic delivery order: the unchanged 3D tracker
                    // sequence first, then the 2D tracker's exits-before-enters
                    // `(trigger, collider)` order. Every event is dispatched once.
                    for ev in sampled.into_iter().chain(sampled_2d) {
                        if trigger_events.len() < 1024 {
                            trigger_events.push(ev);
                        }
                        voxy_gameplay::SceneSwitch::trigger(scene, ev)
                            .map_err(|e| e.to_string())?;
                        behaviors.trigger_event(scene, ev);
                        if ev.phase == voxy_scene::TriggerPhase::Enter
                            && let Some(trigger_decal) = scene
                                .component::<voxy_gameplay::TriggerDecal3D>(ev.trigger)
                                .map_err(|e| e.to_string())?
                            && let Ok(world) = scene.world_matrix(ev.trigger)
                        {
                            let (scale, rotation, translation) =
                                world.to_scale_rotation_translation();
                            decals
                                .spawn_triggered(
                                    scene,
                                    ev.trigger,
                                    voxy_scene::Transform {
                                        translation,
                                        rotation,
                                        scale,
                                    },
                                    trigger_decal.decal.clone(),
                                )
                                .map_err(|e| e.to_string())?;
                        }
                        if ev.phase == voxy_scene::TriggerPhase::Exit
                            && let Some(trigger_decal) = scene
                                .component::<voxy_gameplay::TriggerDecal3D>(ev.trigger)
                                .map_err(|e| e.to_string())?
                            && trigger_decal.despawn_on_exit
                        {
                            decals
                                .remove_triggered(scene, ev.trigger)
                                .map_err(|e| e.to_string())?;
                        }
                    }
                    Ok::<(), String>(())
                },
            )
            .map_err(|e| format!("{e:?}"))?;
        for cmd in frame.commands {
            cmd.map_err(|e| e.to_string())?;
        }
        voxy_gameplay::synchronize_rigid_bodies(
            &self.project.loaded.graph,
            Some(physics_2d),
            Some(physics_3d),
            resolve_joint,
        )
        .map_err(|e| e.to_string())?;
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
        let resolve = |asset: &str| {
            clips
                .get(asset)
                .cloned()
                .ok_or_else(|| format!("missing loaded clip {asset}").into())
        };
        let synchronized = if steps == 0 {
            // Admission/transition establishes the position baseline; no audio
            // frames are mixed and no elapsed time has passed.
            self.audio_runtime.synchronize(&snapshot, resolve)
        } else {
            self.audio_runtime
                .synchronize_at(&snapshot, f64::from(steps) * FIXED_DT, resolve)
        };
        synchronized.map_err(|e| e.to_string())?;
        // Bind voices at scene admission without consuming an inaudible tick.
        if steps == 0 {
            return Ok(());
        }
        let frame_count = steps as usize * FRAMES_PER_STEP;
        let prefix = self.pending_pcm.len();
        self.pending_pcm.resize(prefix + frame_count, [0.; 2]);
        let pcm = &mut self.pending_pcm[prefix..];
        self.audio_runtime.render(pcm);
        fade_in(pcm, &mut self.audio_fade_in);
        let mut energy = 0.0_f64;
        for sample in pcm.iter() {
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
            let report = conn.sender().submit_frames(&self.pending_pcm);
            let dropped = retain_audio_backlog(
                &mut self.pending_pcm,
                report.submitted,
                AUDIO_BACKLOG_FRAMES,
            );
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

    /// Build and upload the scenes this one names on other threads, so that
    /// entering them fits into a frame. For hosts that present frames.
    /// Simulation does not depend on it.
    pub fn prepare_ahead(&mut self) {
        self.preparation.enable();
    }

    /// Scenes that finished preparing while this one runs.
    pub(crate) fn upcoming(&self) -> impl Iterator<Item = &std::sync::Arc<Upcoming>> {
        self.preparation.upcoming()
    }

    #[cfg(test)]
    pub(crate) fn finish_preparation(&mut self) {
        prepare::Preparation::finish(self);
    }

    pub fn transition_to_scene(&mut self, scene_rel: &str) -> Result<(), String> {
        let prepared = self.preparation.take(scene_rel, &mut self.resources);
        // Session state owned by the launch target and the player, not by the scene:
        // a transition must not drop them, or F9 (`reloaded_slot`) loses its target and
        // held controls freeze until the next physical key edge.
        let prev_target = self.target.clone();
        let prev_input = self.input.checkpoint();
        let prev_ticks = self.ticks;
        let prev_transitions = self.scene_transitions;
        let prev_rms = self.audio_rms;
        let prev_samples = self.audio_samples;
        let built = match prepared {
            Some(runtime) => Ok(runtime),
            None => Self::build_for_loaded(
                self.registry.clone(),
                self.project.source().open(scene_rel, &self.registry)?,
                self.resource_revision.is_some(),
                &mut self.resources,
            ),
        };
        self.resources.trim();
        let mut rebuilt = built?;
        rebuilt.ticks = prev_ticks;
        rebuilt.scene_transitions = prev_transitions.saturating_add(1);
        rebuilt.audio_rms = prev_rms;
        rebuilt.audio_samples = prev_samples;
        rebuilt.target = prev_target;
        rebuilt.key_map.clone_from(&self.key_map);
        rebuilt
            .input
            .restore_checkpoint(&prev_input)
            .map_err(|e| e.to_string())?;
        rebuilt.sync_and_mix_audio(0, None)?;
        rebuilt.resources = std::mem::take(&mut self.resources);
        rebuilt.preparation = std::mem::take(&mut self.preparation);
        *self = rebuilt;
        Ok(())
    }
}

fn fade_in(frames: &mut [[f32; 2]], remaining: &mut u32) {
    if *remaining == 0 {
        return;
    }
    let total = *remaining;
    for (index, frame) in frames.iter_mut().enumerate() {
        let step = u32::try_from(index).unwrap_or(u32::MAX);
        if step >= total {
            break;
        }
        let gain = (step + 1) as f32 / total as f32;
        frame[0] *= gain;
        frame[1] *= gain;
    }
    *remaining = remaining.saturating_sub(u32::try_from(frames.len()).unwrap_or(u32::MAX));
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
    use serde_json::json;
    use voxy_gameplay::{LocalizationLocale, LocalizationTable};
    use voxy_scene::{ComponentRegistry, SceneDocument};

    fn locale_registry() -> ComponentRegistry {
        let mut registry = ComponentRegistry::default();
        registry
            .register::<LocalizationTable>("game.localization-table.v1")
            .unwrap();
        registry
            .register::<LocalizationLocale>("game.localization-locale.v1")
            .unwrap();
        registry
    }

    fn localization_scene(selector: Option<&str>) -> LoadedScene {
        let mut objects = vec![json!({
            "id": "loc-table",
            "parent": null,
            "name": "LocTable",
            "active": true,
            "translation": [0.0, 0.0, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {
                "game.localization-table.v1": {
                    "default_locale": "en",
                    "fallback_locale": "en",
                    "locales": ["en", "ru", "zh-Hans"],
                    "entries": [{
                        "key": "greeting",
                        "translations": {"en": "Hello", "ru": "Привет", "zh-Hans": "你好"}
                    }]
                }
            }
        })];
        if let Some(locale) = selector {
            objects.push(json!({
                "id": "loc-selector",
                "parent": null,
                "name": "LocSelector",
                "active": true,
                "translation": [0.0, 0.0, 0.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {"game.localization-locale.v1": {"locale": locale}}
            }));
        }
        let document =
            SceneDocument::from_json(&json!({"version": 1, "objects": objects}).to_string())
                .unwrap();
        document.load(&locale_registry(), 8).unwrap()
    }

    fn empty_locale_scene() -> LoadedScene {
        let document = SceneDocument::from_json(r#"{"version":1,"objects":[]}"#).unwrap();
        document.load(&locale_registry(), 8).unwrap()
    }

    fn selected_locale(scene: &LoadedScene) -> Option<String> {
        scene
            .graph
            .active_components::<LocalizationLocale>()
            .next()
            .map(|(_, locale)| locale.locale.clone())
    }

    fn selector_owner(scene: &LoadedScene) -> NodeId {
        scene
            .graph
            .active_components::<LocalizationLocale>()
            .next()
            .map(|(owner, _)| owner)
            .unwrap()
    }

    #[test]
    fn posix_locale_values_normalize_to_bcp47_tags() {
        assert_eq!(
            normalize_host_locale("ru_RU.UTF-8").as_deref(),
            Some("ru-RU")
        );
        assert_eq!(
            normalize_host_locale("en_US.utf8").as_deref(),
            Some("en-US")
        );
        assert_eq!(
            normalize_host_locale("de_DE@euro").as_deref(),
            Some("de-DE")
        );
        assert_eq!(
            normalize_host_locale("sr_RS.UTF-8@latin").as_deref(),
            Some("sr-RS")
        );
        assert_eq!(
            normalize_host_locale("  zh-Hans-CN  ").as_deref(),
            Some("zh-Hans-CN")
        );
        for invalid in ["", " ", "C", "C.UTF-8", "POSIX", "e", "en--US", "123"] {
            assert_eq!(normalize_host_locale(invalid), None, "{invalid:?}");
        }
    }

    #[test]
    fn host_locale_env_prefers_lc_all_and_falls_through_empty_values() {
        assert_eq!(
            host_locale_tag_from_values(Some("ru_RU.UTF-8"), Some("en_US.UTF-8")).as_deref(),
            Some("ru-RU")
        );
        assert_eq!(
            host_locale_tag_from_values(Some(""), Some("de_DE.UTF-8")).as_deref(),
            Some("de-DE")
        );
        assert_eq!(
            host_locale_tag_from_values(None, Some("fr_FR.UTF-8")).as_deref(),
            Some("fr-FR")
        );
        // A non-empty LC_ALL owns the message locale even when it names C.
        assert_eq!(
            host_locale_tag_from_values(Some("C"), Some("ru_RU.UTF-8")),
            None
        );
        assert_eq!(host_locale_tag_from_values(Some("  "), Some("  ")), None);
        assert_eq!(host_locale_tag_from_values(None, None), None);
    }

    #[test]
    fn startup_locale_tag_switches_only_selectorless_scenes() {
        let mut scene = localization_scene(None);
        assert_eq!(
            apply_startup_locale_tag(&mut scene, Some("ru-RU"))
                .unwrap()
                .as_deref(),
            Some("ru")
        );
        assert_eq!(selected_locale(&scene).as_deref(), Some("ru"));
        assert_eq!(
            scene
                .identity(selector_owner(&scene))
                .map(|id| id.0.as_str()),
            Some("runtime-locale-000000"),
            "the spawned selector must be capturable"
        );
        scene.capture(&locale_registry()).unwrap();

        let mut authored = localization_scene(Some("zh-Hans"));
        let authored_owner = selector_owner(&authored);
        assert_eq!(
            apply_startup_locale_tag(&mut authored, Some("ru-RU")).unwrap(),
            None
        );
        assert_eq!(selected_locale(&authored).as_deref(), Some("zh-Hans"));
        assert_eq!(
            authored.identity(authored_owner).map(|id| id.0.as_str()),
            Some("loc-selector")
        );

        let mut unmatched = localization_scene(None);
        assert_eq!(
            apply_startup_locale_tag(&mut unmatched, Some("ja-JP")).unwrap(),
            None
        );
        assert_eq!(selected_locale(&unmatched), None);
        assert_eq!(unmatched.graph.nodes().count(), 1);

        let mut empty_table = empty_locale_scene();
        assert_eq!(
            apply_startup_locale_tag(&mut empty_table, Some("ru-RU")).unwrap(),
            None
        );
        assert_eq!(empty_table.graph.nodes().count(), 0);
    }

    #[test]
    fn startup_locale_tag_matches_declared_prefix_case_insensitively() {
        let mut scene = localization_scene(None);
        assert_eq!(
            apply_startup_locale_tag(&mut scene, Some("ZH-HANS-CN"))
                .unwrap()
                .as_deref(),
            Some("zh-Hans")
        );
        assert_eq!(selected_locale(&scene).as_deref(), Some("zh-Hans"));
    }

    #[test]
    fn reconnect_fade_in_is_bounded_and_consumes_ramp() {
        let mut frames = [[1.0, 1.0]; 4];
        let mut remaining = 3;
        fade_in(&mut frames, &mut remaining);
        assert_eq!(remaining, 0);
        assert!(frames[0][0] < frames[1][0]);
        assert!(frames[1][0] < frames[2][0]);
        assert_eq!(frames[3], [1.0, 1.0]);
        let mut frames = [[1.0, 1.0]; 2];
        let mut remaining = 480;
        fade_in(&mut frames, &mut remaining);
        assert_eq!(remaining, 478);
        assert!(frames[0][0] < frames[1][0]);
    }

    #[test]
    fn audio_clock_advances_only_for_simulated_ticks_across_scene_changes() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        assert_eq!(runtime.audio_samples, 0);
        let viewport = Vec2::new(960., 540.);
        runtime.advance(FIXED_DT, viewport, None).unwrap();
        assert_eq!(runtime.audio_samples, 2 * FRAMES_PER_STEP as u64);
        runtime.transition_to_scene("victory.scene.json").unwrap();
        assert_eq!(runtime.audio_samples, 2 * FRAMES_PER_STEP as u64);
        runtime.advance(FIXED_DT, viewport, None).unwrap();
        assert_eq!(
            runtime.audio_samples,
            2 * runtime.ticks * FRAMES_PER_STEP as u64
        );
    }
    #[test]
    fn audio_doppler_host_wiring_derives_motion_from_elapsed_steps() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        let source_owner = runtime
            .project
            .loaded
            .graph
            .components::<voxy_gameplay::AudioSource>()
            .next()
            .map(|(owner, _)| owner)
            .expect("reference audio source");
        let snapshot0 = extract_scene_audio(&runtime.project.loaded.graph, 128).unwrap();
        let listener_before = snapshot0.listener.expect("reference listener").position;
        let source_before = snapshot0
            .sources
            .iter()
            .find(|source| source.owner == source_owner)
            .expect("audio source snapshot")
            .position;
        assert_eq!(
            runtime.audio_runtime.source_doppler_pitch(source_owner),
            Some(1.0)
        );
        // Move the spatial source 0.5 m toward the listener between frames; the
        // elapsed-time sync inside `advance` must derive ~30 m/s source velocity.
        let toward =
            (Vec3::from_array(listener_before) - Vec3::from_array(source_before)).normalize();
        let mut local = runtime.project.loaded.graph.local(source_owner).unwrap();
        local.translation += toward * 0.5;
        runtime
            .project
            .loaded
            .graph
            .set_local(source_owner, local)
            .unwrap();
        runtime
            .advance(FIXED_DT, Vec2::new(960.0, 540.0), None)
            .unwrap();
        let velocity = runtime
            .audio_runtime
            .source_velocity(source_owner)
            .expect("derived source velocity");
        let expected_velocity = toward * (0.5 / FIXED_DT) as f32;
        assert!(
            (Vec3::from_array(velocity) - expected_velocity).length() < 0.05,
            "host-derived velocity {velocity:?} vs {expected_velocity:?}"
        );
        let doppler = runtime
            .audio_runtime
            .source_doppler_pitch(source_owner)
            .unwrap();
        assert!(
            doppler > 1.0,
            "approaching source should raise pitch: {doppler}"
        );
        let after = extract_scene_audio(&runtime.project.loaded.graph, 128).unwrap();
        let listener_after = after.listener.expect("listener after").position;
        let source_after = after
            .sources
            .iter()
            .find(|source| source.owner == source_owner)
            .unwrap()
            .position;
        let listener_velocity = runtime
            .audio_runtime
            .listener_velocity()
            .expect("derived listener velocity");
        let expected_doppler = voxy_gameplay::compute_doppler_pitch_shift(
            source_after,
            velocity,
            listener_after,
            listener_velocity,
            343.0,
        );
        assert!((doppler - expected_doppler).abs() < 1e-5);
        assert_eq!(
            runtime.audio_runtime.source_pitch(source_owner),
            Some(doppler.clamp(0.25, 4.0))
        );
        assert!(runtime.audio_runtime.source_time(source_owner).is_some());
        assert!(runtime.audio_samples > 0);
    }

    fn advance_source_toward_listener(runtime: &mut StandaloneRuntime) -> NodeId {
        let owner = runtime
            .project
            .loaded
            .graph
            .components::<voxy_gameplay::AudioSource>()
            .next()
            .map(|(owner, _)| owner)
            .expect("reference audio source");
        let snapshot = extract_scene_audio(&runtime.project.loaded.graph, 128).unwrap();
        let listener = Vec3::from_array(snapshot.listener.expect("listener").position);
        let source = snapshot
            .sources
            .iter()
            .find(|source| source.owner == owner)
            .expect("audio source snapshot");
        let position = Vec3::from_array(source.position);
        let direction = (listener - position).normalize();
        let mut local = runtime.project.loaded.graph.local(owner).unwrap();
        local.translation += direction * 0.5;
        runtime
            .project
            .loaded
            .graph
            .set_local(owner, local)
            .unwrap();
        runtime
            .advance(FIXED_DT, Vec2::new(960.0, 540.0), None)
            .unwrap();
        owner
    }

    #[test]
    fn audio_doppler_checkpoint_continuation_matches_uninterrupted() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut original = StandaloneRuntime::start(registry.clone(), project, true).unwrap();
        original
            .advance(FIXED_DT, Vec2::new(960.0, 540.0), None)
            .unwrap();
        for _ in 0..3 {
            let owner = advance_source_toward_listener(&mut original);
            assert!(
                original.audio_runtime.source_doppler_pitch(owner).unwrap() > 1.0,
                "approaching source must raise native Doppler pitch"
            );
        }
        let owner = original
            .project
            .loaded
            .graph
            .components::<voxy_gameplay::AudioSource>()
            .next()
            .unwrap()
            .0;
        let saved_pitch = original.audio_runtime.source_doppler_pitch(owner).unwrap();
        let saved_rms = original.audio_rms;
        let saved_samples = original.audio_samples;
        let bytes = original.save_bytes().unwrap();
        let restored_project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut restored =
            StandaloneRuntime::load_bytes(&bytes, restored_project, registry.clone()).unwrap();
        let restored_owner = restored
            .project
            .loaded
            .graph
            .components::<voxy_gameplay::AudioSource>()
            .next()
            .unwrap()
            .0;
        assert_eq!(
            restored.audio_runtime.source_doppler_pitch(restored_owner),
            Some(saved_pitch)
        );
        assert_eq!(restored.audio_rms.to_bits(), saved_rms.to_bits());
        assert_eq!(restored.audio_samples, saved_samples);
        for step in 0..5 {
            let a_owner = advance_source_toward_listener(&mut original);
            let b_owner = advance_source_toward_listener(&mut restored);
            let a = original
                .audio_runtime
                .source_doppler_pitch(a_owner)
                .unwrap();
            let b = restored
                .audio_runtime
                .source_doppler_pitch(b_owner)
                .unwrap();
            assert_eq!(a.to_bits(), b.to_bits(), "native continuation pitch {step}");
            assert_eq!(
                original.audio_rms.to_bits(),
                restored.audio_rms.to_bits(),
                "native continuation RMS {step}"
            );
            assert_eq!(original.audio_samples, restored.audio_samples);
            assert_eq!(
                original.audio_runtime.source_time(a_owner),
                restored.audio_runtime.source_time(b_owner)
            );
        }
        assert_eq!(
            original.save_bytes().unwrap(),
            restored.save_bytes().unwrap()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "native 2D trigger tick, checkpoint continuation and legacy absence share one fixture"
    )]
    fn native_tick_dispatches_2d_trigger_events_and_checkpoint_restores_pairs()
    -> Result<(), Box<dyn std::error::Error>> {
        use voxy_gameplay::{BoxTrigger2D, RigidBody2D, TriggerEvent, TriggerPhase};
        use voxy_scene::ObjectId;

        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry()?;
        let mut project = LoadedPlayerProject::open(&target, &registry)?;
        let trigger = project.loaded.graph.spawn(
            None,
            voxy_scene::Transform {
                translation: Vec3::new(100., 10., 0.),
                ..Default::default()
            },
        )?;
        project
            .loaded
            .identify(trigger, ObjectId("test-2d-trigger".into()))?;
        let body = project.loaded.graph.spawn(
            None,
            voxy_scene::Transform {
                translation: Vec3::new(100., 11.5, 0.),
                ..Default::default()
            },
        )?;
        project
            .loaded
            .identify(body, ObjectId("test-2d-body".into()))?;
        project.loaded.graph.insert_component(
            trigger,
            BoxTrigger2D {
                half_extents: [0.5, 0.5],
                enabled: true,
            },
        )?;
        project.loaded.graph.insert_component(
            body,
            RigidBody2D {
                size: [0.5, 0.5],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )?;
        let mut runtime = StandaloneRuntime::start(registry.clone(), project, true)?;
        runtime.target = target.clone();
        let pair_events = |runtime: &StandaloneRuntime, trigger: NodeId, body: NodeId| {
            runtime
                .trigger_events
                .iter()
                .filter(|event| event.trigger == trigger && event.collider == body)
                .copied()
                .collect::<Vec<_>>()
        };
        let viewport = Vec2::new(960., 540.);
        let mut entered = false;
        for _ in 0..120 {
            runtime.advance(FIXED_DT, viewport, None)?;
            if pair_events(&runtime, trigger, body)
                .iter()
                .any(|event| event.phase == TriggerPhase::Enter)
            {
                entered = true;
                break;
            }
        }
        assert!(entered, "falling 2D body never entered its trigger");
        assert_eq!(
            pair_events(&runtime, trigger, body),
            [TriggerEvent {
                trigger,
                collider: body,
                phase: TriggerPhase::Enter,
            }]
        );
        assert!(runtime.triggers_2d.contains(trigger, body));
        let bytes = runtime.save_bytes()?;

        // Restore mid-overlap: the checkpointed pair suppresses a duplicate
        // Enter, and the following exit is delivered exactly once.
        let mut restored = runtime.reloaded_slot_bytes(&bytes)?;
        let restored_trigger = restored
            .project
            .loaded
            .resolve(&ObjectId("test-2d-trigger".into()))
            .ok_or("missing restored 2D trigger")?;
        let restored_body = restored
            .project
            .loaded
            .resolve(&ObjectId("test-2d-body".into()))
            .ok_or("missing restored 2D body")?;
        assert!(
            restored
                .triggers_2d
                .contains(restored_trigger, restored_body)
        );
        assert_eq!(
            pair_events(&restored, restored_trigger, restored_body).len(),
            1
        );
        runtime.advance(FIXED_DT, viewport, None)?;
        restored.advance(FIXED_DT, viewport, None)?;
        assert_eq!(
            pair_events(&runtime, trigger, body).len(),
            1,
            "duplicate Enter after tick"
        );
        assert_eq!(
            pair_events(&restored, restored_trigger, restored_body).len(),
            1,
            "duplicate Enter after restore"
        );
        let mut exited = false;
        for _ in 0..120 {
            runtime.advance(FIXED_DT, viewport, None)?;
            restored.advance(FIXED_DT, viewport, None)?;
            if pair_events(&runtime, trigger, body).len() == 2
                && pair_events(&restored, restored_trigger, restored_body).len() == 2
            {
                exited = true;
                break;
            }
        }
        assert!(exited, "2D body never exited the trigger after restore");
        assert_eq!(
            pair_events(&runtime, trigger, body),
            [TriggerPhase::Enter, TriggerPhase::Exit].map(|phase| TriggerEvent {
                trigger,
                collider: body,
                phase,
            })
        );
        assert_eq!(
            pair_events(&restored, restored_trigger, restored_body)
                .iter()
                .map(|event| event.phase)
                .collect::<Vec<_>>(),
            pair_events(&runtime, trigger, body)
                .iter()
                .map(|event| event.phase)
                .collect::<Vec<_>>()
        );
        assert_eq!(runtime.save_bytes()?, restored.save_bytes()?);

        // A legacy slot without `triggers_2d` restores the empty pair set and
        // reports the still-overlapping body as Enter on the next update.
        let mut legacy_value = serde_json::to_value(
            voxy_player::desktop::save::Slot::<OrbitView>::decode(&bytes)?,
        )?;
        legacy_value
            .as_object_mut()
            .ok_or("slot must be an object")?
            .remove("triggers_2d");
        let legacy_bytes =
            serde_json::from_value::<voxy_player::desktop::save::Slot<OrbitView>>(legacy_value)?
                .encode()?;
        let mut legacy = runtime.reloaded_slot_bytes(&legacy_bytes)?;
        let legacy_trigger = legacy
            .project
            .loaded
            .resolve(&ObjectId("test-2d-trigger".into()))
            .ok_or("missing legacy 2D trigger")?;
        let legacy_body = legacy
            .project
            .loaded
            .resolve(&ObjectId("test-2d-body".into()))
            .ok_or("missing legacy 2D body")?;
        assert!(legacy.triggers_2d.is_empty());
        legacy.advance(FIXED_DT, viewport, None)?;
        assert_eq!(
            pair_events(&legacy, legacy_trigger, legacy_body).last(),
            Some(&TriggerEvent {
                trigger: legacy_trigger,
                collider: legacy_body,
                phase: TriggerPhase::Enter,
            })
        );
        assert!(legacy.triggers_2d.contains(legacy_trigger, legacy_body));

        // Tampered pair identities are rejected before publishing a runtime.
        let mut tampered = serde_json::to_value(
            voxy_player::desktop::save::Slot::<OrbitView>::decode(&bytes)?,
        )?;
        tampered["triggers_2d"]["pairs"] = serde_json::json!([["ghost", "test-2d-body"]]);
        let tampered_bytes =
            serde_json::from_value::<voxy_player::desktop::save::Slot<OrbitView>>(tampered)?
                .encode()?;
        assert!(runtime.reloaded_slot_bytes(&tampered_bytes).is_err());
        Ok(())
    }

    #[test]
    fn audio_voxel_occlusion_host_wiring_uses_scene_voxel_world() {
        let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-voxel-destruction");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        let owner = runtime
            .project
            .loaded
            .graph
            .components::<voxy_gameplay::AudioSource>()
            .next()
            .map(|(owner, _)| owner)
            .expect("reference audio source");
        let snapshot = extract_scene_audio(&runtime.project.loaded.graph, 128).unwrap();
        let expected = snapshot
            .sources
            .iter()
            .find(|source| source.owner == owner)
            .unwrap()
            .occlusion_gain;
        let occlusion = runtime.audio_runtime.source_occlusion(owner).unwrap();
        assert_eq!(occlusion.to_bits(), expected.to_bits());
        assert!(
            occlusion < 0.5,
            "voxel wall occlusion must apply in the native host: {occlusion}"
        );
        assert!(runtime.audio_runtime.source_lowpass(owner).is_some());
        // Unchanged authored cells reuse the cross-tick voxel snapshot.
        let cache_before = voxy_gameplay::voxel_snapshot_cache_stats();
        let cached = extract_scene_audio(&runtime.project.loaded.graph, 128).unwrap();
        let cache_after = voxy_gameplay::voxel_snapshot_cache_stats();
        assert_eq!(cache_after.builds, cache_before.builds);
        assert!(cache_after.reuses > cache_before.reuses);
        assert_eq!(
            cached
                .sources
                .iter()
                .find(|source| source.owner == owner)
                .unwrap()
                .occlusion_gain
                .to_bits(),
            occlusion.to_bits()
        );
        let voxel_nodes: Vec<_> = runtime
            .project
            .loaded
            .graph
            .components::<voxy_gameplay::VoxelCell>()
            .map(|(node, _)| node)
            .collect();
        for node in voxel_nodes {
            runtime
                .project
                .loaded
                .graph
                .remove_component::<voxy_gameplay::VoxelCell>(node)
                .unwrap();
        }
        let static_only = extract_scene_audio(&runtime.project.loaded.graph, 128)
            .unwrap()
            .sources
            .into_iter()
            .find(|source| source.owner == owner)
            .unwrap()
            .occlusion_gain;
        println!(
            "NATIVE VOXEL OCCLUSION combined={occlusion} static_only={static_only} voxel_expected={expected}"
        );
        assert!(
            static_only > occlusion,
            "voxel DDA must contribute beyond scene-static occlusion: combined={occlusion} static={static_only}"
        );
    }

    fn inject_text_field(
        runtime: &mut StandaloneRuntime,
        text: &str,
        origin: [f32; 2],
        size: [f32; 2],
    ) -> NodeId {
        inject_text_field_with_font(runtime, text, "interface", origin, size)
    }

    fn inject_text_field_with_font(
        runtime: &mut StandaloneRuntime,
        text: &str,
        font: &str,
        origin: [f32; 2],
        size: [f32; 2],
    ) -> NodeId {
        let owner = runtime
            .project
            .loaded
            .graph
            .spawn(None, voxy_scene::Transform::default())
            .unwrap();
        runtime
            .project
            .loaded
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiElement {
                    origin,
                    size,
                    color: [0.0; 4],
                    layer: 50,
                    enabled: true,
                    action: None,
                    text: Some(voxy_gameplay::UiText {
                        font: font.into(),
                        content: text.into(),
                        size: 24.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        runtime
            .project
            .loaded
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiTextInput {
                    text: text.into(),
                    max_bytes: 64,
                    ..Default::default()
                },
            )
            .unwrap();
        runtime
            .project
            .loaded
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiTextAlignment {
                    align: voxy_gameplay::UiTextAlign::Start,
                    vertical: voxy_gameplay::UiTextVAlign::Center,
                },
            )
            .unwrap();
        owner
    }

    #[test]
    fn ui_click_places_text_caret_from_prepared_glyphs() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        let viewport = [1280.0, 720.0];
        let owner = inject_text_field(&mut runtime, "ABCD", [0.3, 0.75], [0.4, 0.08]);
        runtime
            .ui
            .refresh(&runtime.project.loaded.graph, viewport)
            .unwrap();
        let snapshot = runtime.ui.snapshot_with_text().unwrap();
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap();
        let center_y = element.rect[1] + element.rect[3] * 0.5;
        let runs = voxy_gameplay::prepare_ui_text_at_cursor(
            &snapshot,
            |id| runtime.display_font(id),
            runtime.ui.focused_text_display_cursor(),
        )
        .unwrap();
        let label = runs.iter().find(|label| label.owner == owner).unwrap();
        let layout = voxy_gameplay::TextCaretLayout::from_prepared(label).unwrap();
        let boundary = layout
            .boundaries
            .iter()
            .find(|(byte, _)| *byte == 2)
            .unwrap()
            .1;
        let point = [boundary, center_y];
        assert!(runtime.ui_pointer_press_at(point, viewport).unwrap());
        let _ = runtime.ui_pointer_release_at(point, viewport).unwrap();
        assert_eq!(runtime.ui.text_cursor(owner), Some(2));
        assert_eq!(runtime.ui.text_selection(owner), None);
        runtime.ui.insert_text("x").unwrap();
        assert_eq!(runtime.ui.text_value(owner), Some("ABxCD"));
    }

    #[test]
    fn replay_ui_click_places_text_caret_from_prepared_glyphs() {
        use voxy_player::replay::{Action, ReplayHost};

        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        let viewport = [1280.0, 720.0];
        let owner = inject_text_field(&mut runtime, "ABCD", [0.2, 0.5], [0.5, 0.2]);
        runtime
            .ui
            .refresh(&runtime.project.loaded.graph, viewport)
            .unwrap();
        let snapshot = runtime.ui.snapshot_with_text().unwrap();
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap();
        let center_y = element.rect[1] + element.rect[3] * 0.5;
        let runs = voxy_gameplay::prepare_ui_text_at_cursor(
            &snapshot,
            |id| runtime.display_font(id),
            runtime.ui.focused_text_display_cursor(),
        )
        .unwrap();
        let label = runs.iter().find(|label| label.owner == owner).unwrap();
        let layout = voxy_gameplay::TextCaretLayout::from_prepared(label).unwrap();
        let boundary = layout
            .boundaries
            .iter()
            .find(|(byte, _)| *byte == 1)
            .unwrap()
            .1;
        // Integer replay click where exact glyph boundaries choose byte 1 while
        // the equal-advance fallback would choose byte 2.
        let click_x = (boundary + 6.0).round();
        assert_eq!(
            layout.caret_byte(click_x, "ABCD"),
            Some(1),
            "boundary={boundary} click_x={click_x}"
        );
        // Replay Action::Click carries no Shift modifier and therefore uses
        // plain-click semantics: it collapses an existing selection.
        assert!(runtime.ui.set_text_selection(owner, 0, 4));
        assert_eq!(runtime.ui.text_selection(owner), Some((0, 4)));
        runtime
            .input(
                Action::Click([click_x as u32, center_y.round() as u32]),
                [1280, 720],
            )
            .unwrap();
        assert_eq!(runtime.ui.text_cursor(owner), Some(1));
        assert_eq!(runtime.ui.text_selection(owner), None);
        runtime.ui.insert_text("x").unwrap();
        assert_eq!(runtime.ui.text_value(owner), Some("AxBCD"));
    }

    #[test]
    fn replay_rtl_omitted_space_clicks_match_exact_layout() {
        use voxy_player::replay::{Action, ReplayHost};

        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok());
        let Some(bytes) = bytes else {
            eprintln!("skipping native RTL space replay test: no Unicode system font");
            return;
        };
        let font = TextFont::parse(
            &bytes,
            FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .unwrap();
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        runtime.ui_fonts.insert("rtl".into(), font);
        let viewport = [1280.0, 720.0];
        let text = "אבג אבג";
        let owner = inject_text_field_with_font(&mut runtime, text, "rtl", [0.2, 0.5], [0.5, 0.2]);
        runtime
            .ui
            .refresh(&runtime.project.loaded.graph, viewport)
            .unwrap();
        let snapshot = runtime.ui.snapshot_with_text().unwrap();
        let runs = voxy_gameplay::prepare_ui_text_at_cursor(
            &snapshot,
            |id| runtime.display_font(id),
            runtime.ui.focused_text_display_cursor(),
        )
        .unwrap();
        let label = runs.iter().find(|label| label.owner == owner).unwrap();
        let origin_x = label.origin[0];
        let exact = label
            .run
            .caret_positions(text)
            .unwrap()
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        let layout = voxy_gameplay::TextCaretLayout::from_prepared(label).unwrap();
        assert!(
            layout
                .boundaries
                .iter()
                .any(|(byte, x)| *byte == 7 && (*x - (origin_x + exact[&7])).abs() < 0.01),
            "space-end click boundary must match exact layout: {:?}",
            layout.boundaries
        );
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap();
        let center_y = (element.rect[1] + element.rect[3] * 0.5).round() as u32;
        let x6 = (origin_x + exact[&6]).round() as u32;
        let x7 = (origin_x + exact[&7]).round() as u32;
        // Integer click near the space start selects byte 6; the old
        // neighbour-edge layout mapped this point to byte 7.
        runtime
            .input(Action::Click([x6, center_y]), [1280, 720])
            .unwrap();
        assert_eq!(runtime.ui.text_cursor(owner), Some(6));
        assert_eq!(runtime.ui.text_selection(owner), None);
        runtime
            .input(Action::Click([x7, center_y]), [1280, 720])
            .unwrap();
        assert_eq!(runtime.ui.text_cursor(owner), Some(7));
    }

    #[test]
    fn ui_shift_pointer_click_extends_selection_and_plain_click_collapses() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        let viewport = [1280.0, 720.0];
        let owner = inject_text_field(&mut runtime, "ABCD", [0.2, 0.5], [0.5, 0.2]);
        runtime
            .ui
            .refresh(&runtime.project.loaded.graph, viewport)
            .unwrap();
        let snapshot = runtime.ui.snapshot_with_text().unwrap();
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap();
        let center_y = element.rect[1] + element.rect[3] * 0.5;
        let runs = voxy_gameplay::prepare_ui_text_at_cursor(
            &snapshot,
            |id| runtime.display_font(id),
            runtime.ui.focused_text_display_cursor(),
        )
        .unwrap();
        let label = runs.iter().find(|label| label.owner == owner).unwrap();
        let layout = voxy_gameplay::TextCaretLayout::from_prepared(label).unwrap();
        let point = |byte: usize| {
            let x = layout
                .boundaries
                .iter()
                .find(|(at, _)| *at == byte)
                .unwrap()
                .1;
            [x, center_y]
        };
        // Plain click at byte 1 places the caret and clears selection.
        let first = point(1);
        assert!(runtime.ui_pointer_press_at(first, viewport).unwrap());
        let _ = runtime.ui_pointer_release_at(first, viewport).unwrap();
        assert_eq!(runtime.ui.text_cursor(owner), Some(1));
        assert_eq!(runtime.ui.text_selection(owner), None);
        // Shift+click at byte 3 extends from anchor 1.
        let third = point(3);
        assert!(
            runtime
                .ui_pointer_press_with_shift_at(third, viewport, true)
                .unwrap()
        );
        let _ = runtime.ui_pointer_release_at(third, viewport).unwrap();
        assert_eq!(runtime.ui.text_cursor(owner), Some(3));
        assert_eq!(runtime.ui.text_selection(owner), Some((1, 3)));
        // The plain press path (used by touch/mobile/replay) collapses it.
        let second = point(2);
        assert!(runtime.ui_pointer_press_at(second, viewport).unwrap());
        let _ = runtime.ui_pointer_release_at(second, viewport).unwrap();
        assert_eq!(runtime.ui.text_cursor(owner), Some(2));
        assert_eq!(runtime.ui.text_selection(owner), None);
    }

    #[test]
    fn shared_prepared_caret_layout_matches_runtime_exact_layout() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        let viewport = [1280.0, 720.0];
        let owner = inject_text_field(&mut runtime, "ABCD", [0.2, 0.5], [0.5, 0.2]);
        runtime
            .ui
            .refresh(&runtime.project.loaded.graph, viewport)
            .unwrap();
        let snapshot = runtime.ui.snapshot_with_text().unwrap();
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap();
        let point = [
            element.rect[0] + element.rect[2] * 0.5,
            element.rect[1] + element.rect[3] * 0.5,
        ];
        let prepared = voxy_gameplay::prepare_ui_text_at_cursor(
            &snapshot,
            |id| runtime.display_font(id),
            runtime.ui.focused_text_display_cursor(),
        )
        .unwrap();
        let shared =
            voxy_player::scene_input::caret_layout_from_prepared(&runtime.ui, point, &prepared)
                .unwrap();
        let runtime_layout = runtime.ui_text_caret_layout(point).unwrap();
        assert_eq!(shared.0, runtime_layout.0);
        assert_eq!(shared.1, runtime_layout.1);
    }

    #[test]
    fn audio_refused_pcm_is_retained_as_a_bounded_backlog() {
        let mut pending: Vec<[f32; 2]> = Vec::new();
        let unsent = [[0.1, 0.2], [0.3, 0.4], [0.5, 0.6]];
        // Everything the queue refused is kept, in order, and nothing is dropped.
        pending.extend_from_slice(&unsent);
        assert_eq!(retain_audio_backlog(&mut pending, 0, 8), 0);
        assert_eq!(pending, unsent);
        // A later submission that still leaves a suffix keeps the earlier backlog ahead of it.
        let next = [[0.7, 0.8]];
        pending.extend_from_slice(&next);
        assert_eq!(retain_audio_backlog(&mut pending, 0, 8), 0);
        assert_eq!(pending.len(), 4);
        assert_eq!(pending[0], unsent[0]);
        assert_eq!(pending[3], next[0]);
        // Sustained backpressure drops the oldest frames and respects the cap.
        let more = [[0.9, 1.0]; 6];
        pending.extend_from_slice(&more);
        let capacity = pending.capacity();
        assert_eq!(retain_audio_backlog(&mut pending, 2, 4), 4);
        assert_eq!(pending.capacity(), capacity);
        assert_eq!(pending.len(), 4);
        assert_eq!(pending[3], [0.9, 1.0]);
        // A cap of zero never accumulates.
        let mut empty: Vec<[f32; 2]> = Vec::new();
        empty.extend_from_slice(&unsent);
        assert_eq!(retain_audio_backlog(&mut empty, 0, 0), 3);
        assert!(empty.is_empty());
    }
    #[test]
    fn fog_resolves_the_legacy_view_for_presentation_and_picking_only() {
        let mut graph = voxy_scene::SceneGraph::new(1);
        let node = graph.spawn(None, voxy_scene::Transform::default()).unwrap();
        assert!(spatial_view_for_fog(None, &graph).is_none());
        let view = OrbitView {
            distance: 3.,
            ..Default::default()
        };
        assert!(spatial_view_for_fog(Some(&view), &graph).unwrap().legacy);
        graph
            .insert_component(node, voxy_scene::FogVolume::default())
            .unwrap();
        let active = spatial_view_for_fog(Some(&view), &graph).unwrap();
        assert!(!active.legacy);
        assert_eq!(active.distance.to_bits(), 3_f32.to_bits());
        assert!(screen_ray_for_view(&active, [32., 24.], [64., 48.]).is_some());
        assert!(!spatial_view_for_fog(None, &graph).unwrap().legacy);
        assert!(view.legacy);
        graph.set_active(node, false).unwrap();
        assert!(spatial_view_for_fog(None, &graph).is_none());
    }

    #[test]
    fn active_camera_marker_selects_one_of_multiple_follow_cameras() {
        let mut graph = voxy_scene::SceneGraph::new(4);
        let first = graph.spawn(None, voxy_scene::Transform::default()).unwrap();
        let second = graph.spawn(None, voxy_scene::Transform::default()).unwrap();
        let camera = |target: &str| FollowCamera {
            target: voxy_scene::ObjectId(target.into()),
            offset: [0.0, 1.0, 0.0],
            half_life: 0.1,
        };
        graph.insert_component(first, camera("first")).unwrap();
        graph.insert_component(second, camera("second")).unwrap();
        assert!(select_follow_camera(&graph).is_err());
        graph
            .insert_component(second, voxy_gameplay::ActiveCamera)
            .unwrap();
        let selected = select_follow_camera(&graph).unwrap().unwrap();
        assert_eq!(selected.0, second);
        assert_eq!(selected.1.target.0, "second");
        graph
            .insert_component(first, voxy_gameplay::ActiveCamera)
            .unwrap();
        assert!(select_follow_camera(&graph).is_err());
    }

    #[test]
    fn runtime_refreshes_follow_camera_when_active_marker_moves() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        let initial = runtime
            .follow
            .as_ref()
            .expect("initial follow camera")
            .owner;
        let graph = &mut runtime.project.loaded.graph;
        let second = graph.spawn(None, voxy_scene::Transform::default()).unwrap();
        graph
            .insert_component(
                second,
                FollowCamera {
                    target: voxy_scene::ObjectId("hero".into()),
                    offset: [0.0, 1.0, 0.0],
                    half_life: 0.1,
                },
            )
            .unwrap();
        graph
            .insert_component(second, voxy_gameplay::ActiveCamera)
            .unwrap();
        runtime.refresh_follow_camera().unwrap();
        assert_eq!(
            runtime.follow.as_ref().map(|follow| follow.owner),
            Some(second)
        );
        runtime
            .project
            .loaded
            .graph
            .remove_component::<voxy_gameplay::ActiveCamera>(second)
            .unwrap();
        runtime
            .project
            .loaded
            .graph
            .insert_component(initial, voxy_gameplay::ActiveCamera)
            .unwrap();
        runtime.refresh_follow_camera().unwrap();
        assert_eq!(
            runtime.follow.as_ref().map(|follow| follow.owner),
            Some(initial)
        );
    }
    #[test]
    fn secondary_camera_marker_selects_split_view_camera() {
        let mut graph = voxy_scene::SceneGraph::new(4);
        let first = graph.spawn(None, voxy_scene::Transform::default()).unwrap();
        let second = graph.spawn(None, voxy_scene::Transform::default()).unwrap();
        let camera = |target: &str| FollowCamera {
            target: voxy_scene::ObjectId(target.into()),
            offset: [0.0, 1.0, 0.0],
            half_life: 0.1,
        };
        graph.insert_component(first, camera("first")).unwrap();
        graph.insert_component(second, camera("second")).unwrap();
        assert!(select_secondary_camera(&graph).unwrap().is_none());
        graph
            .insert_component(second, voxy_gameplay::SecondaryCamera)
            .unwrap();
        let selected = select_secondary_camera(&graph).unwrap().unwrap();
        assert_eq!(selected.0, second);
        graph
            .insert_component(first, voxy_gameplay::SecondaryCamera)
            .unwrap();
        assert!(select_secondary_camera(&graph).is_err());
    }
    #[test]
    fn screen_ray_unprojects_center_and_right_edge() {
        let mut view = OrbitView {
            legacy: false,
            perspective: true,
            target: Vec3::ZERO,
            distance: 2.0,
            yaw: 0.0,
            pitch: 0.0,
        };
        assert!(view.valid());
        let (origin, direction) =
            screen_ray_for_view(&view, [50.0, 50.0], [100.0, 100.0]).expect("center ray");
        assert!(origin[2] > 1.0);
        assert!(direction[2] < -0.9, "direction={direction:?}");
        let (_, right) =
            screen_ray_for_view(&view, [100.0, 50.0], [100.0, 100.0]).expect("right ray");
        assert!(right[0] > 0.0);
        view.legacy = true;
        assert!(screen_ray_for_view(&view, [50.0, 50.0], [100.0, 100.0]).is_none());
    }
    #[test]
    fn orbit_updates_yaw_and_clamps_pitch() {
        let mut view = OrbitView {
            legacy: false,
            perspective: true,
            target: Vec3::ZERO,
            distance: 2.0,
            yaw: 0.0,
            pitch: 0.0,
        };
        apply_orbit(&mut view, 0.5, 2.0);
        assert!((view.yaw - 0.5).abs() < 1e-6);
        assert!((view.pitch - 1.5).abs() < 1e-6);
        apply_orbit(&mut view, f32::NAN, 0.0);
        assert!((view.yaw - 0.5).abs() < 1e-6);
    }
    #[test]
    fn zoom_scales_distance_and_rejects_bad_factors() {
        let mut view = OrbitView {
            legacy: false,
            perspective: true,
            target: Vec3::ZERO,
            distance: 2.0,
            yaw: 0.0,
            pitch: 0.0,
        };
        apply_zoom(&mut view, 2.0);
        assert!((view.distance - 4.0).abs() < 1e-6);
        apply_zoom(&mut view, -1.0);
        apply_zoom(&mut view, 0.0);
        assert!((view.distance - 4.0).abs() < 1e-6);
    }

    #[test]
    fn per_tick_navigation_refresh_replans_after_static_obstacle_edits() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        let viewport = Vec2::new(960., 540.);
        let owner = runtime
            .project
            .loaded
            .graph
            .active_components::<voxy_gameplay::NpcDestination>()
            .next()
            .map(|(owner, _)| owner)
            .expect("authored NPC destination");
        let initial_status = runtime.navigation_status();
        assert_eq!(initial_status.revision, 0);
        assert!(initial_status.route_count >= 1);
        let initial_route = runtime
            .project
            .loaded
            .graph
            .component::<voxy_gameplay::NpcRoute>(owner)
            .unwrap()
            .expect("prepared route")
            .clone();
        runtime.advance(FIXED_DT, viewport, None).unwrap();
        assert_eq!(runtime.navigation_status().revision, 0);

        let obstacle = runtime
            .project
            .loaded
            .graph
            .spawn(
                None,
                voxy_scene::Transform {
                    translation: Vec3::new(2.0, 1.0, 3.0),
                    ..Default::default()
                },
            )
            .unwrap();
        runtime
            .project
            .loaded
            .graph
            .insert_component(
                obstacle,
                BoxCollider {
                    half_extents: [0.45, 1.0, 0.45],
                },
            )
            .unwrap();
        runtime.advance(FIXED_DT, viewport, None).unwrap();
        let blocked = runtime.navigation_status();
        assert_eq!(blocked.revision, 1);
        assert_eq!(blocked.rejected_refreshes, 0);
        assert_eq!(blocked.recomputed_routes, 1);
        let updated = runtime
            .project
            .loaded
            .graph
            .component::<voxy_gameplay::NpcRoute>(owner)
            .unwrap()
            .expect("updated route")
            .clone();
        assert_ne!(updated, initial_route);
        assert!(updated.waypoints().iter().all(|point| {
            !(point[0] > 1.55 && point[0] < 2.45 && point[2] > 2.55 && point[2] < 3.45)
        }));

        runtime
            .project
            .loaded
            .graph
            .remove_component::<BoxCollider>(obstacle)
            .unwrap();
        runtime.advance(FIXED_DT, viewport, None).unwrap();
        let cleared = runtime.navigation_status();
        assert_eq!(cleared.revision, 2);
        assert_eq!(cleared.rejected_refreshes, 0);
        assert_eq!(
            runtime
                .project
                .loaded
                .graph
                .component::<voxy_gameplay::NpcRoute>(owner)
                .unwrap()
                .expect("replanned route")
                .goal(),
            initial_route.goal()
        );
    }

    #[expect(
        clippy::too_many_lines,
        reason = "checkpoint roundtrip compares uninterrupted and restored dynamic route progress"
    )]
    #[test]
    fn checkpoint_restores_navigation_runtime_and_continues_route_progress() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry.clone(), project, true).unwrap();
        let viewport = Vec2::new(960., 540.);
        let owner = runtime
            .project
            .loaded
            .graph
            .active_components::<voxy_gameplay::NpcDestination>()
            .next()
            .map(|(owner, _)| owner)
            .expect("authored NPC destination");
        for _ in 0..12 {
            runtime.advance(FIXED_DT, viewport, None).unwrap();
        }
        let progressed = runtime
            .project
            .loaded
            .graph
            .local(owner)
            .unwrap()
            .translation;
        assert!(progressed.x > 1.5, "NPC should be past the start cell");
        let bytes = runtime.save_bytes().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut restored = StandaloneRuntime::load_bytes(&bytes, project, registry).unwrap();
        assert_eq!(
            restored.navigation_status().route_count,
            runtime.navigation_status().route_count
        );
        let restored_owner = restored
            .project
            .loaded
            .graph
            .active_components::<voxy_gameplay::NpcDestination>()
            .next()
            .map(|(owner, _)| owner)
            .expect("restored NPC destination");
        assert!(
            restored
                .project
                .loaded
                .graph
                .component::<voxy_gameplay::NpcRoute>(restored_owner)
                .unwrap()
                .is_some()
        );

        for (runtime, owner) in [(&mut runtime, owner), (&mut restored, restored_owner)] {
            let obstacle = runtime
                .project
                .loaded
                .graph
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: Vec3::new(1.0, 1.0, 3.0),
                        ..Default::default()
                    },
                )
                .unwrap();
            runtime
                .project
                .loaded
                .graph
                .insert_component(
                    obstacle,
                    BoxCollider {
                        half_extents: [0.45, 1.0, 0.45],
                    },
                )
                .unwrap();
            runtime.advance(FIXED_DT, viewport, None).unwrap();
            let status = runtime.navigation_status();
            assert_eq!(status.preserved_routes, 1);
            assert_eq!(status.rejected_refreshes, 0);
            let position = runtime
                .project
                .loaded
                .graph
                .local(owner)
                .unwrap()
                .translation;
            assert!(position.x > progressed.x - 0.1);
        }
        for _ in 0..15 {
            runtime.advance(FIXED_DT, viewport, None).unwrap();
            restored.advance(FIXED_DT, viewport, None).unwrap();
        }
        let original_position = runtime
            .project
            .loaded
            .graph
            .local(owner)
            .unwrap()
            .translation;
        let restored_position = restored
            .project
            .loaded
            .graph
            .local(restored_owner)
            .unwrap()
            .translation;
        assert!(
            (original_position - restored_position).length() < 1e-4,
            "restored route progress must match uninterrupted playback"
        );
        assert!(restored_position.x > progressed.x);
    }

    #[test]
    fn checkpoint_restore_accepts_owner_outside_destination_region() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry.clone(), project, true).unwrap();
        let viewport = Vec2::new(960., 540.);
        let owner = runtime
            .project
            .loaded
            .graph
            .active_components::<voxy_gameplay::NpcDestination>()
            .next()
            .map(|(owner, _)| owner)
            .expect("authored NPC destination");
        runtime.advance(FIXED_DT, viewport, None).unwrap();
        runtime
            .project
            .loaded
            .graph
            .set_local(
                owner,
                voxy_scene::Transform {
                    translation: Vec3::new(7.5, 0.51, 3.0),
                    ..Default::default()
                },
            )
            .unwrap();
        let bytes = runtime.save_bytes().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut restored = StandaloneRuntime::load_bytes(&bytes, project, registry).unwrap();
        let restored_owner = restored
            .project
            .loaded
            .graph
            .active_components::<voxy_gameplay::NpcDestination>()
            .next()
            .map(|(owner, _)| owner)
            .expect("restored NPC destination");
        assert_eq!(restored.navigation_status().route_count, 1);
        assert!(
            restored
                .project
                .loaded
                .graph
                .component::<voxy_gameplay::NpcRoute>(restored_owner)
                .unwrap()
                .is_some()
        );
        restored.advance(FIXED_DT, viewport, None).unwrap();
        let status = restored.navigation_status();
        assert_eq!(status.rejected_refreshes, 0);
        assert_eq!(status.unreachable_routes, 1);
        assert_eq!(status.removed_routes, 1);
        assert_eq!(status.route_count, 0);
        assert!(
            restored
                .project
                .loaded
                .graph
                .component::<voxy_gameplay::NpcRoute>(restored_owner)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn native_tick_advances_scroll_inertia_after_drag_release() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        let viewport = [1280.0, 720.0];
        let owner = runtime
            .project
            .loaded
            .graph
            .spawn(None, voxy_scene::Transform::default())
            .unwrap();
        runtime
            .project
            .loaded
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiElement {
                    origin: [0.0; 2],
                    size: [0.5, 1.0],
                    color: [0.0; 4],
                    layer: i16::MAX,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        runtime
            .project
            .loaded
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    inertia: true,
                    deceleration_rate: 0.135,
                    elasticity: 0.0,
                },
            )
            .unwrap();
        let offset = |runtime: &StandaloneRuntime| {
            runtime
                .project
                .loaded
                .graph
                .component::<voxy_gameplay::UiScroll>(owner)
                .unwrap()
                .unwrap()
                .offset[1]
        };
        let press = [200.0, 400.0];
        let drag = [200.0, 200.0];
        assert!(runtime.ui_pointer_press_at(press, viewport).unwrap());
        assert!(runtime.ui_drag_at(drag, viewport).unwrap());
        assert_eq!(offset(&runtime), 200.0);
        // One native tick samples the 200 px drag over 1/60 s.
        runtime
            .advance(FIXED_DT, Vec2::new(viewport[0], viewport[1]), None)
            .unwrap();
        assert_eq!(offset(&runtime), 200.0);
        let _ = runtime.ui_pointer_release_at(drag, viewport).unwrap();
        runtime
            .advance(FIXED_DT, Vec2::new(viewport[0], viewport[1]), None)
            .unwrap();
        let coasted = offset(&runtime);
        assert!(
            coasted > 200.0,
            "native tick must coast after release: {coasted}"
        );
        runtime
            .advance(FIXED_DT, Vec2::new(viewport[0], viewport[1]), None)
            .unwrap();
        assert!(offset(&runtime) > coasted);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one native session covers drag and wheel overscroll plus springback ticks"
    )]
    fn native_tick_springs_back_after_elastic_overscroll() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        let viewport = [1280.0, 720.0];
        let owner = runtime
            .project
            .loaded
            .graph
            .spawn(None, voxy_scene::Transform::default())
            .unwrap();
        runtime
            .project
            .loaded
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiElement {
                    origin: [0.0; 2],
                    size: [1.0, 1.0],
                    color: [0.0; 4],
                    layer: i16::MAX,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        runtime
            .project
            .loaded
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    inertia: false,
                    deceleration_rate: 0.135,
                    elasticity: 0.25,
                },
            )
            .unwrap();
        let content = runtime
            .project
            .loaded
            .graph
            .spawn(Some(owner), voxy_scene::Transform::default())
            .unwrap();
        runtime
            .project
            .loaded
            .graph
            .insert_component(
                content,
                voxy_gameplay::UiElement {
                    origin: [0.0; 2],
                    size: [1.0, 2.0],
                    color: [0.0; 4],
                    layer: i16::MAX,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        runtime
            .project
            .loaded
            .graph
            .insert_component(
                content,
                voxy_gameplay::UiCanvasGroup {
                    blocks_raycasts: false,
                    ..Default::default()
                },
            )
            .unwrap();
        let offset = |runtime: &StandaloneRuntime| {
            runtime
                .project
                .loaded
                .graph
                .component::<voxy_gameplay::UiScroll>(owner)
                .unwrap()
                .unwrap()
                .offset[1]
        };
        let press = [200.0, 400.0];
        let drag = [200.0, -500.0];
        assert!(runtime.ui_pointer_press_at(press, viewport).unwrap());
        assert!(runtime.ui_drag_at(drag, viewport).unwrap());
        // 900 px up: 180 px beyond the 720 px content bound at elasticity .25
        // -> 720 + 180 * 0.25 = 765.
        assert_eq!(offset(&runtime), 765.0);
        let _ = runtime.ui_pointer_release_at(drag, viewport).unwrap();

        // The next native tick springs the overscrolled offset toward 720.
        runtime
            .advance(FIXED_DT, Vec2::new(viewport[0], viewport[1]), None)
            .unwrap();
        let springing = offset(&runtime);
        assert!(
            springing > 720.0 && springing < 765.0,
            "springing={springing}"
        );
        let mut steps = 1_u32;
        loop {
            let before = offset(&runtime);
            runtime
                .advance(FIXED_DT, Vec2::new(viewport[0], viewport[1]), None)
                .unwrap();
            let after = offset(&runtime);
            if after == before {
                break;
            }
            steps += 1;
            assert!(
                after <= before + 1e-4 && after >= 720.0,
                "spring must approach the bound monotonically: {before} -> {after}"
            );
            assert!(steps < 120, "spring must settle");
        }
        assert!(steps >= 3, "springback must run over several native ticks");
        assert_eq!(offset(&runtime), 720.0);
        runtime
            .advance(FIXED_DT, Vec2::new(viewport[0], viewport[1]), None)
            .unwrap();
        assert_eq!(offset(&runtime), 720.0);

        // Wheel overscroll through the same native tick path also springs back.
        assert!(
            runtime
                .scroll_ui_at([200.0, 400.0], viewport, [0.0, 100.0])
                .unwrap()
        );
        assert_eq!(offset(&runtime), 745.0);
        runtime
            .advance(FIXED_DT, Vec2::new(viewport[0], viewport[1]), None)
            .unwrap();
        let wheel_spring = offset(&runtime);
        assert!(
            wheel_spring > 720.0 && wheel_spring < 745.0,
            "wheel_spring={wheel_spring}"
        );
        for _ in 0..120 {
            runtime
                .advance(FIXED_DT, Vec2::new(viewport[0], viewport[1]), None)
                .unwrap();
            if offset(&runtime) == 720.0 {
                break;
            }
        }
        assert_eq!(offset(&runtime), 720.0);
    }

    fn baked_reference_project(registry: &ComponentRegistry) -> LoadedPlayerProject {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let mut project =
            LoadedPlayerProject::open(&target, registry).expect("open reference-3d-action");
        let scout = project
            .loaded
            .resolve(&voxy_scene::ObjectId("arena-scout".into()))
            .expect("arena-scout node");
        project
            .loaded
            .graph
            .remove_component::<voxy_gameplay::NpcDestination>(scout)
            .unwrap();
        project
            .loaded
            .graph
            .insert_component(
                scout,
                voxy_gameplay::NpcNavMeshDestination {
                    goal: [3.0, 0.5, 3.0],
                    area_filter: None,
                    cost_overrides: Default::default(),
                },
            )
            .unwrap();
        let bake = project
            .loaded
            .graph
            .spawn(None, voxy_scene::Transform::default())
            .unwrap();
        project
            .loaded
            .identify(bake, voxy_scene::ObjectId("nav-mesh-bake".into()))
            .unwrap();
        project
            .loaded
            .graph
            .insert_component(
                bake,
                voxy_gameplay::NavMeshBakeElement {
                    navigation: voxy_gameplay::SceneNavigationSettings {
                        origin: glam::DVec2::new(0.75, 2.75),
                        width: 5,
                        depth: 3,
                        cell_size: 0.5,
                        floor_y: [-0.1, 0.15],
                        max_step_height: 0.05,
                        max_slope_tan: 0.6,
                        min_clearance: 0.4,
                    },
                    agent_radius: 0.5,
                    agent_height: 2.0,
                    max_polygons: 256,
                    agent_group: None,
                },
            )
            .unwrap();
        project
    }

    #[expect(
        clippy::too_many_lines,
        reason = "standalone start and checkpoint restore compare baked status, routes and progress"
    )]
    #[test]
    fn standalone_auto_bakes_navmesh_component_and_checkpoint_restores_baked_routes() {
        let registry = crate::loader::build_player_registry().unwrap();
        let mut runtime =
            StandaloneRuntime::start(registry.clone(), baked_reference_project(&registry), true)
                .unwrap();
        let status = runtime.navigation_status();
        assert!(status.navmesh_is_baked);
        assert!(status.bake_metadata.is_some());
        assert_eq!(status.route_count, 1);
        let owner = runtime
            .project
            .loaded
            .graph
            .active_components::<voxy_gameplay::NpcNavMeshDestination>()
            .next()
            .map(|(owner, _)| owner)
            .expect("baked navmesh destination");
        let route = runtime
            .project
            .loaded
            .graph
            .component::<voxy_gameplay::NpcRoute>(owner)
            .unwrap()
            .expect("baked route")
            .clone();
        assert!(route.waypoints().len() >= 2);
        let last = *route.waypoints().last().unwrap();
        assert!((last[0] - 3.0).abs() < 1e-3, "{last:?}");
        assert!(last[1].abs() < 1e-3, "{last:?}");

        let viewport = Vec2::new(960., 540.);
        for _ in 0..12 {
            runtime.advance(FIXED_DT, viewport, None).unwrap();
        }
        let progressed = runtime
            .project
            .loaded
            .graph
            .local(owner)
            .unwrap()
            .translation;
        assert!(
            progressed.x > 1.0,
            "baked route must move the scout from x=1.0: {progressed:?}"
        );

        let bytes = runtime.save_bytes().unwrap();
        let mut restored =
            StandaloneRuntime::load_bytes(&bytes, baked_reference_project(&registry), registry)
                .unwrap();
        let restored_status = restored.navigation_status();
        assert!(restored_status.navmesh_is_baked);
        assert!(restored_status.bake_metadata.is_some());
        assert_eq!(
            restored_status.route_count,
            runtime.navigation_status().route_count
        );
        let restored_owner = restored
            .project
            .loaded
            .graph
            .active_components::<voxy_gameplay::NpcNavMeshDestination>()
            .next()
            .map(|(owner, _)| owner)
            .expect("restored baked navmesh destination");
        assert_eq!(
            restored
                .project
                .loaded
                .graph
                .component::<voxy_gameplay::NpcRoute>(restored_owner)
                .unwrap()
                .expect("restored baked route"),
            &route
        );
        assert_eq!(
            restored
                .project
                .loaded
                .graph
                .local(restored_owner)
                .unwrap()
                .translation,
            progressed
        );

        for _ in 0..12 {
            runtime.advance(FIXED_DT, viewport, None).unwrap();
            restored.advance(FIXED_DT, viewport, None).unwrap();
        }
        let original_position = runtime
            .project
            .loaded
            .graph
            .local(owner)
            .unwrap()
            .translation;
        let restored_position = restored
            .project
            .loaded
            .graph
            .local(restored_owner)
            .unwrap()
            .translation;
        assert!(
            (original_position - restored_position).length() < 1e-4,
            "restored baked route diverged: {original_position:?} vs {restored_position:?}"
        );
        for status in [runtime.navigation_status(), restored.navigation_status()] {
            assert!(status.navmesh_is_baked);
            assert!(status.bake_metadata.is_some());
            assert_eq!(status.rejected_refreshes, 0);
            assert_eq!(status.route_count, 1);
        }
    }
}
