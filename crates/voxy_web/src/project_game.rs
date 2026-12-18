//! In-memory project package playback for the browser.
use crate::browser::error;
use glam::{Mat4, Vec2, Vec3};
use std::{collections::BTreeMap, rc::Rc, sync::Arc};
use voxy_assets::{AssetId, AssetLocations, PROJECT_PACKAGE_LIMITS, ResourcePackage};
use voxy_gameplay::{
    BACK, BoxCollider, CharacterBody, CollisionLayers, FORWARD, FollowCamera, FollowSmoother,
    GAMEPAD_JUMP, GAMEPAD_X, GAMEPAD_Z, JUMP, LEFT, NavigationRuntime, RIGHT, SupportQueryBudget,
};
use voxy_input::InputMap;
use voxy_model::{ModelAnimation, ModelAsset, ModelRetarget};
use voxy_render::{
    OrbitView, PreparedSkinnedLod, SceneCamera, SceneDepthMode, SceneDraw, SceneGeometry,
    SceneLodHistory, SceneProjection, SceneRenderer, SceneSkinInstance, SceneSkinLodLevel,
    SceneSkinSource, SceneSkinner, SceneTexture, SceneTransform, SkinnedMesh,
};
use voxy_scene::{
    ComponentRegistry, DocumentError, LoadedScene, NodeId, RenderWorldCache, SceneSimulation,
    SimulationLimits,
};
use wasm_bindgen::JsValue;
mod bindings;
mod clip_transition;
mod decal;
mod frame;
mod game_ui;
mod model_upload;
mod navigation;
mod retarget;
mod root_motion;
mod shadows;
mod simulation;
mod sound;
use model_upload::{ProjectLod, load_model, prepare_cpu_morph, prepare_skinned_lod, select_lod};
use retarget::RetargetPlayback;

const DOCUMENT_BYTES: usize = 8 * 1024 * 1024;
const GEOMETRY_BYTES: u64 = 128 * 1024 * 1024;
const DRAW_LIMIT: usize = 16_384;
const SOURCE_BYTES: usize = 16 * 1024 * 1024;
const OBJECTS: usize = 4096;
const ANIMATION_EVENT_LIMIT: usize = 4096;
const STEP: f64 = 1. / 60.;
const PAD_DEAD_ZONE: f32 = 0.15;

#[derive(Debug)]
struct ProjectData {
    package: ResourcePackage,
    assets: AssetLocations,
}

#[derive(Clone, Copy)]
pub(crate) struct Gpu<'a> {
    pub(crate) renderer: &'a SceneRenderer,
    pub(crate) device: &'a wgpu::Device,
    pub(crate) queue: &'a wgpu::Queue,
}

/// Mirror of `voxy_model_runtime::ModelPart` for the `editor.model-part.v1`
/// component codec. `u32::MAX` marks an expanded-hierarchy container; concrete
/// indices select one glTF node from a static model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct ModelPartComponent {
    node: u32,
}

#[derive(Debug)]
pub(crate) struct ProjectGame {
    data: Rc<ProjectData>,
    scene: String,
    ticks: u64,
    pub(crate) transitions: u32,
    interface: game_ui::Interface,
    sound: sound::Sound,
    loaded: LoadedScene,
    simulation: SceneSimulation,
    animation_ticks: u64,
    animation_events: Vec<ProjectAnimationEvent>,
    animation_event_bytes: usize,
    clip_overrides: BTreeMap<NodeId, ClipOverride>,
    follow: Option<FollowView>,
    authored_view: Option<OrbitView>,
    render_worlds: RenderWorldCache,
    registry: ComponentRegistry,
    dynamics: simulation::Dynamics,
    navigation: NavigationRuntime,
    navigation_obstacles: Vec<Option<NodeId>>,
    input: InputMap,
    graphics: ProjectGraphics,
}

#[derive(Debug)]
struct FollowView {
    target: NodeId,
    descriptor: FollowCamera,
    smoother: FollowSmoother,
    view: OrbitView,
}

impl FollowView {
    fn load(loaded: &LoadedScene) -> Result<Option<Self>, JsValue> {
        let mut cameras = loaded.graph.active_components::<FollowCamera>();
        let Some((owner, descriptor)) = cameras.next() else {
            return Ok(None);
        };
        if cameras.next().is_some() || !descriptor.valid() {
            return Err(error("expected a single valid follow camera"));
        }
        let target = loaded
            .resolve(&descriptor.target)
            .ok_or_else(|| error("follow target is not in the loaded scene"))?;
        let mut view = loaded
            .graph
            .component::<OrbitView>(owner)
            .map_err(error)?
            .ok_or_else(|| error("follow camera requires an editor.camera.v1 view"))?
            .clone();
        if !view.valid() {
            return Err(error("invalid follow camera view"));
        }
        let desired = loaded
            .graph
            .world_matrix(target)
            .map_err(error)?
            .w_axis
            .truncate()
            .as_dvec3()
            + Vec3::from_array(descriptor.offset).as_dvec3();
        view.target = desired.as_vec3();
        view.legacy = false;
        if !view.valid() {
            return Err(error("follow camera target exceeds view bounds"));
        }
        Ok(Some(Self {
            target,
            descriptor: descriptor.clone(),
            smoother: FollowSmoother::new(desired).map_err(error)?,
            view,
        }))
    }
}

#[derive(Debug)]
pub(crate) struct ProjectGraphics {
    display: game_ui::Display,
    lighting: shadows::Lighting,
    texture: SceneTexture,
    decal: decal::DecalGraphics,
    models: BTreeMap<AssetId, ProjectModel>,
    /// Static `editor.model-part.v1` node selections keyed by `(asset, node)`.
    /// Whole-model entries live in `models`; selected parts use base node
    /// geometry only (no LOD, animation, skinning or morphing).
    part_models: BTreeMap<(AssetId, u32), ProjectModel>,
    instances: Vec<ProjectInstance>,
    lod_histories: BTreeMap<NodeId, SceneLodHistory>,
    lod_observations: BTreeMap<NodeId, LodObservation>,
    remaining_geometry: u64,
    skinner: Option<SceneSkinner>,
    last_skin_tick: Option<u64>,
    event_sources: Vec<ProjectEventSource>,
}

#[derive(Debug)]
struct ModelPart {
    matrix: Mat4,
    geometry: PartGeometry,
    texture: Option<Rc<SceneTexture>>,
}

#[derive(Debug)]
struct StaticPart {
    geometry: SceneGeometry,
    bounds: Option<voxy_render::SceneDepthBounds>,
}

#[derive(Debug)]
enum PartGeometry {
    Static(Rc<StaticPart>),
    Skin {
        source: Arc<SceneSkinSource>,
        color: [f32; 4],
    },
    CpuSkin {
        mesh: Arc<SkinnedMesh>,
        color: [f32; 4],
    },
    CpuMorph,
    Lod,
    /// Per-part static certified LOD selected for concrete node `u32`.
    PartLod(u32),
}

#[derive(Debug)]
struct ProjectModel {
    parts: Vec<ModelPart>,
    animation: Option<Arc<ModelAsset>>,
    lod: Option<ProjectLod>,
    /// Per-node static certified LOD bundles keyed by `editor.model-part.v1` node.
    part_lods: BTreeMap<u32, ProjectLod>,
}

#[derive(Debug)]
struct LodObservation {
    desired: usize,
    level_errors_px: Vec<f64>,
}

#[derive(Debug, Default)]
struct SkinnedLodInstance {
    prepared: Option<PreparedSkinnedLod>,
    selected: Option<usize>,
    gpu_levels: BTreeMap<usize, SceneSkinLodLevel>,
    cpu_levels: BTreeMap<usize, (SceneGeometry, u64)>,
}

#[derive(Debug)]
struct ProjectInstance {
    owner: NodeId,
    asset: AssetId,
    /// Concrete `editor.model-part.v1` node index, or None for whole models.
    part: Option<u32>,
    transforms: Vec<SceneTransform>,
    playback: Option<ProjectPlayback>,
    cpu_geometry: Vec<Option<SceneGeometry>>,
    cpu_geometry_bytes: Vec<u64>,
    skinned_lod: Option<SkinnedLodInstance>,
}

#[derive(Debug)]
struct ProjectEventSource {
    owner: NodeId,
    identity: String,
    track: voxy_animation::ClipEvents,
    speed: f64,
}

#[derive(Debug, serde::Serialize)]
struct ProjectAnimationEvent {
    owner: String,
    clip: String,
    name: String,
    phase: f64,
    tick: u64,
    #[serde(skip)]
    fraction: f64,
}

fn animation_phase_at_tick(tick: u64, speed: f64, duration: f64) -> f64 {
    tick as f64 * STEP * speed / duration
}

struct EventBatch {
    events: Vec<ProjectAnimationEvent>,
    bytes: usize,
    remaining: usize,
    remaining_bytes: usize,
}

impl EventBatch {
    fn count_left(&self) -> usize {
        self.remaining - self.events.len()
    }

    fn append(
        &mut self,
        identity: &str,
        clip: &str,
        tick: u64,
        start: f64,
        end: f64,
        occurrences: Vec<voxy_animation::ClipEventOccurrence>,
    ) -> Result<(), String> {
        for event in occurrences {
            // Bound UTF-8 text, JSON escapes, and the fixed fields before cloning.
            self.bytes += 128 + 6 * (identity.len() + clip.len() + event.name.len());
            if self.bytes > self.remaining_bytes {
                return Err("animation event byte budget".into());
            }
            self.events.push(ProjectAnimationEvent {
                owner: identity.to_owned(),
                clip: clip.to_owned(),
                name: event.name.to_string(),
                phase: event.phase,
                tick,
                fraction: (event.phase - start) / (end - start),
            });
        }
        Ok(())
    }

    fn sort(&mut self) {
        self.events.sort_by(|a, b| {
            a.fraction
                .total_cmp(&b.fraction)
                .then_with(|| a.owner.cmp(&b.owner))
        });
    }
}

fn stage_authored_events(
    batch: &mut EventBatch,
    sources: &[ProjectEventSource],
    overrides: &BTreeMap<NodeId, ClipOverride>,
    scene: &voxy_scene::SceneGraph,
    tick: u64,
) -> Result<(), String> {
    for source in sources {
        if overrides.contains_key(&source.owner)
            || !scene
                .active_in_hierarchy(source.owner)
                .map_err(|e| e.to_string())?
        {
            continue;
        }
        let duration = f64::from(source.track.clip().duration());
        let phase = animation_phase_at_tick(tick, source.speed, duration);
        let cycle = phase.floor();
        let start = phase - cycle;
        let next_tick = tick.saturating_add(1);
        let end = animation_phase_at_tick(next_tick, source.speed, duration) - cycle;
        let occurrences = source
            .track
            .collect_loop_interval(start, end, batch.count_left())?;
        batch.append(
            &source.identity,
            source.track.clip().name(),
            next_tick,
            start,
            end,
            occurrences,
        )?;
    }
    Ok(())
}

#[derive(Debug)]
struct ClipOverride {
    model: Arc<ModelAsset>,
    retarget: Option<RetargetPlayback>,
    animator: voxy_animation::Animator,
    settings: ModelAnimation,
    identity: String,
    track: Option<voxy_animation::ClipEvents>,
    pose: SampledProjectPose,
    root_basis: Option<root_motion::RootBasis>,
    root_reference: Option<root_motion::RootReference>,
}

struct StagedClip {
    animator: voxy_animation::Animator,
    pose: SampledProjectPose,
    displacement: Option<(Mat4, Vec3)>,
    trajectory: Option<(root_motion::RootBasis, voxy_animation::RootRigidPath)>,
    fade: Option<root_motion::PreparedFade>,
    reference: Option<root_motion::RootReference>,
}

fn clip_event_track(
    settings: &ModelAnimation,
    clip: &Arc<voxy_animation::AnimationClip>,
) -> Result<voxy_animation::ClipEvents, &'static str> {
    voxy_animation::ClipEvents::new(
        clip.clone(),
        settings
            .events
            .iter()
            .map(|event| voxy_animation::ClipEvent {
                name: Arc::from(event.name.as_str()),
                phase: event.phase,
            })
            .collect(),
    )
}

#[derive(Debug)]
struct ProjectPlayback {
    settings: ModelAnimation,
    retarget: Option<RetargetPlayback>,
    skins: Vec<Option<SceneSkinInstance>>,
    root_basis: Option<root_motion::RootBasis>,
    sampled: Option<SampledProjectPose>,
}

#[derive(Clone, Debug)]
struct SampledProjectPose {
    tick: u64,
    mesh_matrix: Mat4,
    joints: Vec<Mat4>,
    weights: Vec<Vec<f32>>,
    frame: voxy_animation::AnimatorFrame,
}

impl SampledProjectPose {
    fn from_frame(
        model: &ModelAsset,
        frame: voxy_animation::AnimatorFrame,
        tick: u64,
    ) -> Result<Self, voxy_model::ModelError> {
        let mesh_matrix = model.mesh_transform(&frame.pose)?;
        if !mesh_matrix.is_finite() {
            return Err(voxy_model::ModelError(
                "nonfinite project animation transform".into(),
            ));
        }
        let joints = frame.skin_matrices.clone();
        let weights = model.frame_weights(&frame)?;
        Ok(Self {
            tick,
            mesh_matrix,
            joints,
            weights,
            frame,
        })
    }
}

impl ProjectPlayback {
    fn sample(
        model: &ModelAsset,
        settings: &ModelAnimation,
        ticks: u64,
        retarget: Option<&RetargetPlayback>,
    ) -> Result<voxy_animation::AnimatorFrame, JsValue> {
        let source = retarget.map_or(model, |retarget| retarget.source.as_ref());
        let phase = settings.clip.map_or(0.0, |index| {
            let duration = f64::from(source.animations[index].duration());
            animation_phase_at_tick(ticks, f64::from(settings.speed), duration).fract()
        });
        let mut frame = source
            .sample_frame_phase(settings.clip, phase)
            .map_err(error)?;
        if settings.root_motion_rotation || settings.root_motion_axes.into_iter().any(|axis| axis) {
            frame.root_motion_joint = settings.resolve_motion_joint(source).map_err(error)?;
        }
        (frame, _) =
            root_motion::display_frame(frame, source, settings, retarget).map_err(error)?;
        settings
            .apply_morph_weights(model, &mut frame)
            .map_err(error)?;
        Ok(frame)
    }

    fn update_pose(&mut self, model: &ModelAsset, tick: u64) -> Result<(), JsValue> {
        if self.sampled.as_ref().is_none_or(|pose| pose.tick != tick) {
            let frame = Self::sample(model, &self.settings, tick, self.retarget.as_ref())?;
            self.sampled = Some(SampledProjectPose::from_frame(model, frame, tick).map_err(error)?);
        }
        Ok(())
    }
}

fn project_registry() -> Result<ComponentRegistry, JsValue> {
    // Only register codecs with a corresponding browser runtime owner.
    let mut registry = ComponentRegistry::default();
    registry
        .register::<String>("editor.model.v1")
        .map_err(error)?;
    registry
        .register::<ModelPartComponent>("editor.model-part.v1")
        .map_err(document_error)?;
    registry
        .register::<voxy_gameplay::AngularMotion>("game.angular-motion.v1")
        .map_err(document_error)?;
    registry
        .register::<CharacterBody>("game.character.v1")
        .map_err(document_error)?;
    registry
        .register::<BoxCollider>("game.box.v1")
        .map_err(document_error)?;
    registry
        .register::<CollisionLayers>("game.collision-layers.v1")
        .map_err(document_error)?;
    registry
        .register::<OrbitView>("editor.camera.v1")
        .map_err(document_error)?;
    registry
        .register::<voxy_scene::SceneMaterial>("editor.material.v1")
        .map_err(document_error)?;
    registry
        .register::<voxy_scene::FogVolume>("scene.fog.v1")
        .map_err(document_error)?;
    registry
        .register::<voxy_scene::DirectionalLight>("editor.light.v1")
        .map_err(document_error)?;
    registry
        .register::<voxy_render::DirectionalShadowCamera>("editor.directional-shadow.v1")
        .map_err(document_error)?;
    registry
        .register::<voxy_render::OpaqueShadowCaster>("editor.opaque-shadow-caster.v1")
        .map_err(document_error)?;
    voxy_gameplay::register_liquid_and_voxels(&mut registry).map_err(document_error)?;
    voxy_gameplay::register_routes_and_triggers(&mut registry).map_err(document_error)?;
    voxy_gameplay::register_scene_presentation(&mut registry).map_err(document_error)?;
    voxy_gameplay::register_follow_camera(&mut registry).map_err(document_error)?;
    voxy_gameplay::register_physics_joint(&mut registry).map_err(document_error)?;
    voxy_gameplay::register_rigid_bodies(&mut registry).map_err(document_error)?;
    registry
        .register::<voxy_gameplay::Decal3D>("game.decal-3d.v1")
        .map_err(document_error)?;
    registry
        .register::<voxy_gameplay::TriggerDecal3D>("game.trigger-decal-3d.v1")
        .map_err(document_error)?;
    registry
        .register::<voxy_gameplay::ParticleEmitter3D>("game.particle-emitter-3d.v1")
        .map_err(document_error)?;
    registry
        .register::<voxy_gameplay::ParticleExternalForceElement>("game.particle-external-force.v1")
        .map_err(document_error)?;
    registry
        .register::<ModelAnimation>("editor.model-animation.v1")
        .map_err(document_error)?;
    registry
        .register::<ModelRetarget>("editor.model-retarget.v1")
        .map_err(document_error)?;
    Ok(registry)
}

/// Applies the browser's preferred language to a freshly opened scene before
/// UI fonts, audio clips and graphics are preloaded.
///
/// An authored active `LocalizationLocale` selection wins. Only a scene
/// without an active selector consults `navigator.language`, which is matched
/// against the declared text/asset table locales with the shared case-
/// insensitive BCP 47 prefix and fallback preference chain. A missing, empty
/// or unmatched browser language leaves the graph unchanged.
fn apply_startup_locale(loaded: &mut LoadedScene) -> Result<(), JsValue> {
    let language = web_sys::window().and_then(|window| window.navigator().language());
    crate::startup_locale::apply_startup_locale(loaded, language.as_deref())
        .map(|_| ())
        .map_err(error)
}

impl ProjectGame {
    pub(crate) fn load(
        bytes: &[u8],
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Self, JsValue> {
        let package = ResourcePackage::from_bytes(bytes, PROJECT_PACKAGE_LIMITS).map_err(error)?;
        let (_, descriptor, assets) = voxy_player::read_packaged_project_manifest(
            &package,
            PROJECT_PACKAGE_LIMITS.max_entries,
            DOCUMENT_BYTES,
            PROJECT_PACKAGE_LIMITS.max_payload_bytes,
        )
        .map_err(error)?;
        let path = descriptor
            .startup_scene
            .to_str()
            .ok_or_else(|| error("invalid startup scene"))?;
        Self::open_scene(
            Rc::new(ProjectData { package, assets }),
            path.to_owned(),
            Gpu {
                renderer,
                device,
                queue,
            },
        )
    }

    fn open_scene(data: Rc<ProjectData>, scene: String, gpu: Gpu<'_>) -> Result<Self, JsValue> {
        let registry = project_registry()?;
        let source = voxy_assets::SourcePath::new(scene.clone()).map_err(error)?;
        let ProjectData { package, assets } = data.as_ref();
        let mut loaded = voxy_player::read_packaged_scene_at(package, &source, assets, &registry)
            .map_err(error)?;
        voxy_gameplay::validate_and_prepare_routes(&mut loaded).map_err(error)?;
        let mut navigation_budget = SupportQueryBudget::new(65_536).map_err(error)?;
        let navigation = NavigationRuntime::from_scene(
            &loaded.graph,
            |id| loaded.resolve(id),
            &mut navigation_budget,
        )
        .map_err(error)?;
        shadows::validate(&loaded.graph)?;
        apply_startup_locale(&mut loaded)?;
        let dynamics = simulation::Dynamics::build(&data, &loaded)?;
        if loaded
            .graph
            .components::<voxy_scene::DirectionalLight>()
            .any(|(_, light)| !light.valid())
            || loaded
                .graph
                .components::<voxy_scene::SceneMaterial>()
                .any(|(_, material)| !material.valid())
        {
            return Err(error("invalid authored material or directional light"));
        }
        let graph = &loaded.graph;
        let authored_view = graph
            .active_components::<OrbitView>()
            .next()
            .map(|(_, view)| view.clone());
        if authored_view.as_ref().is_some_and(|view| !view.valid()) {
            return Err(error("invalid authored camera"));
        }
        let follow = FollowView::load(&loaded)?;
        let simulation = SceneSimulation::new(
            graph,
            SimulationLimits {
                fixed_step: STEP,
                max_steps: 8,
                max_behaviors: 0,
                max_commands: 4096,
            },
        )
        .map_err(error)?;
        let interface = game_ui::Interface::new(package, assets, graph, dynamics.particles())?;
        let sound = sound::Sound::new(package, assets, graph)?;
        let graphics = ProjectGraphics::build(
            package,
            assets,
            &loaded,
            gpu.renderer,
            gpu.device,
            gpu.queue,
        )?;
        let clip_overrides = Self::authored_root_playbacks(&loaded, &graphics)?;
        Ok(Self {
            loaded,
            simulation,
            animation_ticks: 0,
            animation_events: Vec::new(),
            animation_event_bytes: 0,
            clip_overrides,
            follow,
            authored_view,
            render_worlds: RenderWorldCache::default(),
            registry,
            dynamics,
            navigation,
            navigation_obstacles: Vec::new(),
            input: voxy_gameplay::player_input_with_gamepad().map_err(error)?,
            data,
            scene,
            ticks: 0,
            transitions: 0,
            interface,
            sound,
            graphics,
        })
    }

    pub(crate) fn rebuild_graphics(
        &self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<ProjectGraphics, JsValue> {
        ProjectGraphics::build(
            &self.data.package,
            &self.data.assets,
            &self.loaded,
            renderer,
            device,
            queue,
        )
    }

    pub(crate) fn install_graphics(&mut self, graphics: ProjectGraphics) {
        self.graphics = graphics;
    }

    pub(crate) fn touch_buttons(&mut self, visible: bool) {
        self.interface.touch_buttons = visible;
    }

    pub(crate) fn click(&mut self, pos: [f32; 2]) -> Result<bool, JsValue> {
        self.interface.click(&mut self.loaded.graph, pos)
    }

    pub(crate) fn pointer_move(&mut self, pos: [f32; 2]) -> bool {
        self.interface.pointer_move(pos)
    }

    pub(crate) fn pointer_leave(&mut self) {
        self.interface.pointer_leave();
    }

    pub(crate) fn pointer_down(&mut self, pos: [f32; 2], shift: bool) -> Result<bool, JsValue> {
        self.interface
            .pointer_down(&mut self.loaded.graph, pos, shift)
    }

    pub(crate) fn pointer_up(&mut self, pos: [f32; 2]) -> Result<bool, JsValue> {
        self.interface.pointer_up(&mut self.loaded.graph, pos)
    }

    pub(crate) fn pointer_cancel(&mut self) {
        self.interface.pointer_cancel();
    }

    pub(crate) fn take_audio(&mut self) -> Option<js_sys::Float32Array> {
        self.sound.take()
    }

    /// Observable host audio status (RMS/peak/samples, selected reverb zone,
    /// listener position and per-source Doppler/occlusion/pinna/low-pass/ITD
    /// state) for browser E2E and diagnostics.
    pub(crate) fn audio_status(&self) -> Result<String, JsValue> {
        self.sound.status(&self.loaded.graph)
    }

    pub(crate) fn observe(&self, tape: &[u8], step: u32) -> Result<String, JsValue> {
        let replay = voxy_player::replay::Replay::parse(tape).map_err(error)?;
        let doc = self
            .loaded
            .capture(&self.registry)
            .map_err(document_error)?;
        let row = replay
            .sample_document(step, self.ticks, self.scene.clone(), doc)
            .map_err(error)?;
        serde_json::to_string(&serde_json::to_value(&row).map_err(error)?).map_err(error)
    }

    pub(crate) fn key(
        &mut self,
        code: &str,
        pressed: bool,
        reverse: bool,
    ) -> Result<bool, JsValue> {
        let consumed = self
            .interface
            .key(&self.loaded.graph, code, pressed, reverse)?;
        if consumed && pressed {
            return Ok(true);
        }
        let control = match code {
            "KeyA" => LEFT,
            "KeyD" => RIGHT,
            "KeyW" => FORWARD,
            "KeyS" => BACK,
            "Space" => JUMP,
            _ => return Ok(consumed),
        };
        self.input
            .event(control, f32::from(pressed))
            .map_err(error)?;
        Ok(true)
    }

    pub(crate) fn gamepad(&mut self, x: f32, z: f32, jump: bool) -> Result<(), JsValue> {
        if !x.is_finite() || !z.is_finite() || x.abs() > 1.0 || z.abs() > 1.0 {
            return Err(error("invalid gamepad axes"));
        }
        let axis = Vec2::new(x, z);
        let length = axis.length();
        let movement = if length <= PAD_DEAD_ZONE {
            Vec2::ZERO
        } else {
            axis / length * ((length.min(1.0) - PAD_DEAD_ZONE) / (1.0 - PAD_DEAD_ZONE))
        };
        self.input.event(GAMEPAD_X, movement.x).map_err(error)?;
        self.input.event(GAMEPAD_Z, movement.y).map_err(error)?;
        self.input
            .event(GAMEPAD_JUMP, f32::from(jump))
            .map_err(error)
    }

    pub(crate) fn focus(&mut self, focused: bool) {
        if !focused {
            self.interface.blur();
        }
        self.input.set_focused(focused);
    }

    pub(crate) fn step(&mut self, ticks: u32, gpu: Gpu<'_>) -> Result<(), JsValue> {
        if ticks > 120 {
            return Err(error("project step exceeds 120 ticks"));
        }
        for _ in 0..ticks {
            self.advance(STEP, gpu)?;
        }
        Ok(())
    }

    pub(crate) fn advance(&mut self, elapsed: f64, gpu: Gpu<'_>) -> Result<u32, JsValue> {
        self.interface
            .dispatch(&self.loaded.graph, &mut self.simulation)?;
        self.dynamics.sync_character(&self.loaded.graph)?;
        let steps = self.step_simulation(elapsed)?;
        self.refresh_navigation()?;
        self.ticks = self.ticks.saturating_add(u64::from(steps));
        if steps > 0 {
            self.sound.mix(&self.loaded.graph, steps)?;
        }
        if let Some(path) = self.interface.pending.take() {
            // Stage all CPU and device resources before moving held input and
            // publishing. The archive remains shared through device recovery.
            let mut next = Self::open_scene(Rc::clone(&self.data), path, gpu)?;
            std::mem::swap(&mut next.input, &mut self.input);
            next.ticks = self.ticks;
            next.transitions = self.transitions.saturating_add(1);
            next.sound.continue_from(&mut self.sound);
            next.interface.viewport = self.interface.viewport;
            next.interface.touch_buttons = self.interface.touch_buttons;
            *self = next;
        }
        Ok(steps)
    }

    /// Rebuilds routes when navigation-relevant scene content changed. Rejected
    /// refreshes preserve the previous published grid/routes; route updates are
    /// published into the detached runtime graph before the next tick.
    fn refresh_navigation(&mut self) -> Result<(), JsValue> {
        let mut budget = SupportQueryBudget::new(65_536).map_err(error)?;
        if let Ok(refresh) = self.navigation.refresh(
            &self.loaded.graph,
            |id| self.loaded.resolve(id),
            &mut budget,
        ) {
            refresh
                .apply_to_scene(&mut self.loaded.graph)
                .map_err(error)?;
        }
        Ok(())
    }

    /// Promotes trigger-spawned runtime decal nodes to deterministic durable
    /// identities before any scene capture or state observation.
    fn identify_runtime_decals(&mut self) -> Result<(), JsValue> {
        let unmapped: Vec<NodeId> = self
            .loaded
            .graph
            .nodes()
            .filter_map(|(node, _, _)| {
                let is_decal = matches!(
                    self.loaded.graph.component::<voxy_gameplay::Decal3D>(node),
                    Ok(Some(_))
                );
                (is_decal && self.loaded.identity(node).is_none()).then_some(node)
            })
            .collect();
        for node in unmapped {
            let mut index = 0usize;
            let id = loop {
                let candidate = voxy_scene::ObjectId(format!("runtime-decal-{index:06}"));
                if self.loaded.reserved_node(&candidate).is_none() {
                    break candidate;
                }
                index = index
                    .checked_add(1)
                    .ok_or_else(|| error("runtime decal identity exhausted"))?;
            };
            self.loaded.identify(node, id).map_err(document_error)?;
        }
        Ok(())
    }

    pub(crate) fn navigation_status(&self) -> serde_json::Value {
        let status = self.navigation.status();
        serde_json::json!({
            "revision": status.revision,
            "last_state": status.last_state,
            "refresh_attempts": status.refresh_attempts,
            "rejected_refreshes": status.rejected_refreshes,
            "route_count": status.route_count,
            "grid_count": status.grid_count,
            "has_navmesh": status.has_navmesh,
            "preserved_routes": status.preserved_routes,
            "recomputed_routes": status.recomputed_routes,
            "removed_routes": status.removed_routes,
            "unreachable_routes": status.unreachable_routes,
            "last_error": status.last_error,
        })
    }

    fn step_simulation(&mut self, elapsed: f64) -> Result<u32, JsValue> {
        let frame = self
            .simulation
            .advance_with_delivery(&mut self.loaded.graph, elapsed, |scene, behaviors, dt| {
                let mut batch = EventBatch {
                    events: Vec::new(),
                    bytes: 0,
                    remaining: ANIMATION_EVENT_LIMIT - self.animation_events.len(),
                    remaining_bytes: DOCUMENT_BYTES - self.animation_event_bytes,
                };
                stage_authored_events(
                    &mut batch,
                    &self.graphics.event_sources,
                    &self.clip_overrides,
                    scene,
                    self.animation_ticks,
                )?;
                let next_tick = self.animation_ticks.saturating_add(1);
                let mut overrides = Vec::with_capacity(self.clip_overrides.len());
                for (&owner, state) in &self.clip_overrides {
                    if scene
                        .active_in_hierarchy(owner)
                        .map_err(|error| error.to_string())?
                    {
                        overrides.push((owner, state.stage_tick(&mut batch, next_tick, dt)?));
                    }
                }
                self.dynamics.tick(
                    scene,
                    behaviors,
                    &mut self.input,
                    dt,
                    root_motion::TickAnimations {
                        staged: &mut overrides,
                        owners: &self.clip_overrides,
                        batch: &mut batch,
                        tick: next_tick,
                    },
                )?;
                batch.sort();
                for (owner, staged) in overrides {
                    let state = self
                        .clip_overrides
                        .get_mut(&owner)
                        .expect("staged clip override");
                    state.animator = staged.animator;
                    state.pose = staged.pose;
                    state.root_reference = staged.reference;
                }
                self.animation_events.extend(batch.events);
                self.animation_event_bytes += batch.bytes;
                self.animation_ticks = next_tick;
                Ok::<(), String>(())
            })
            .map_err(error)?;
        for cmd in frame.commands {
            cmd.map_err(error)?;
        }
        self.identify_runtime_decals()?;
        self.render_worlds.clear();
        self.dynamics.sync(&self.loaded.graph)?;
        if let Some(follow) = &mut self.follow {
            let desired = self
                .simulation
                .render_world_cached(&self.loaded.graph, &mut self.render_worlds, follow.target)
                .map_err(error)?
                .w_axis
                .truncate()
                .as_dvec3()
                + Vec3::from_array(follow.descriptor.offset).as_dvec3();
            let mut smoother = follow.smoother.clone();
            let target = smoother
                .advance(desired, follow.descriptor.half_life, elapsed)
                .map_err(error)?
                .as_vec3();
            let mut view = follow.view.clone();
            view.target = target;
            if !view.valid() {
                return Err(error("follow camera target exceeds view bounds"));
            }
            follow.view = view;
            follow.smoother = smoother;
        }
        Ok(frame.time.steps as u32)
    }

    fn current_view(&self) -> Option<&OrbitView> {
        self.follow
            .as_ref()
            .map(|follow| &follow.view)
            .or(self.authored_view.as_ref())
    }

    pub(crate) fn take_animation_events(&mut self) -> Result<Option<String>, JsValue> {
        if self.animation_events.is_empty() {
            return Ok(None);
        }
        let events = serde_json::to_string(&self.animation_events).map_err(error)?;
        self.animation_events.clear();
        self.animation_event_bytes = 0;
        Ok(Some(events))
    }

    pub(crate) fn camera_target(&self) -> Vec<f32> {
        self.current_view()
            .map_or(Vec3::ZERO, |view| view.target)
            .to_array()
            .to_vec()
    }

    #[expect(
        clippy::too_many_lines,
        reason = "state serialization, LOD telemetry and selection rows share one coherent pass"
    )]
    pub(crate) fn state(&self) -> Result<String, JsValue> {
        let document = self
            .loaded
            .capture(&self.registry)
            .map_err(document_error)?
            .to_json()
            .map_err(document_error)?;
        // Preserve the exact state bytes for all non-LOD projects. Static
        // certified LOD scenes additionally expose their last selection pass
        // so browser qualification can assert candidate levels and errors.
        let has_lod = self
            .graphics
            .instances
            .iter()
            .any(|instance| match instance.part {
                None => self
                    .graphics
                    .models
                    .get(&instance.asset)
                    .is_some_and(|model| model.lod.is_some()),
                Some(node) => self
                    .graphics
                    .part_models
                    .get(&(instance.asset.clone(), node))
                    .is_some_and(|model| model.part_lods.contains_key(&node)),
            });
        if !has_lod {
            return Ok(document);
        }
        let mut value: serde_json::Value = serde_json::from_str(&document).map_err(error)?;
        let (target_pixels, hysteresis) = ProjectLod::policy();
        let mut instances = Vec::new();
        for instance in &self.graphics.instances {
            let model = match instance.part {
                None => self.graphics.models.get(&instance.asset),
                Some(node) => self
                    .graphics
                    .part_models
                    .get(&(instance.asset.clone(), node)),
            };
            let Some(model) = model else {
                continue;
            };
            let lod = match instance.part {
                None => model.lod.as_ref(),
                Some(node) => model.part_lods.get(&node),
            };
            let Some(lod) = lod else {
                continue;
            };
            let observation = self.graphics.lod_observations.get(&instance.owner);
            let (selected, resident): (Option<usize>, Vec<bool>) = match lod {
                ProjectLod::Static { bundle, .. } => (
                    self.graphics
                        .lod_histories
                        .get(&instance.owner)
                        .and_then(SceneLodHistory::previous),
                    (0..bundle.level_count())
                        .map(|index| bundle.level(index).is_some())
                        .collect(),
                ),
                ProjectLod::Skinned { source, .. } => {
                    let state = instance.skinned_lod.as_ref();
                    let level_count = (0..8_usize)
                        .take_while(|index| source.indices(*index).is_some())
                        .count();
                    (
                        state.and_then(|state| state.selected),
                        (0..level_count)
                            .map(|index| {
                                index == 0
                                    || state.is_some_and(|state| {
                                        state.gpu_levels.contains_key(&index)
                                            || state.cpu_levels.contains_key(&index)
                                    })
                            })
                            .collect(),
                    )
                }
            };
            let mut entry = serde_json::json!({
                "object": self.loaded.identity(instance.owner).map(|id| id.0.clone()),
                "asset": instance.asset.0,
                "desired": observation.map(|observation| observation.desired),
                "selected": selected,
                "level_errors_px": observation
                    .map(|observation| observation.level_errors_px.clone())
                    .unwrap_or_default(),
                "resident": resident,
            });
            if let Some(part) = instance.part {
                entry["part"] = part.into();
            }
            instances.push(entry);
        }
        instances.sort_by(|left, right| left["object"].as_str().cmp(&right["object"].as_str()));
        value
            .as_object_mut()
            .ok_or_else(|| error("scene document is not an object"))?
            .insert(
                "lod".into(),
                serde_json::json!({
                    "policy": {
                        "target_pixels": target_pixels,
                        "hysteresis": hysteresis,
                    },
                    "instances": instances,
                }),
            );
        serde_json::to_string(&value).map_err(error)
    }

    pub(crate) fn commit_draws(&mut self) {
        self.graphics.last_skin_tick = Some(self.animation_ticks);
    }

    fn scene_camera(&self, size: Vec2, fog: bool) -> Result<Option<SceneCamera>, JsValue> {
        Ok(if fog {
            let mut spatial = self.current_view().cloned().unwrap_or_default();
            spatial.legacy = false;
            spatial.scene_camera(size).map_err(error)?
        } else if let Some(view) = self.current_view() {
            view.scene_camera(size).map_err(error)?
        } else {
            Some(SceneCamera {
                eye: Vec3::new(1.8, 1.4, 3.),
                target: Vec3::ZERO,
                up: Vec3::Y,
                projection: SceneProjection::Perspective {
                    vertical_fov: 55_f32.to_radians(),
                    aspect: size.x / size.y,
                    near: 0.1,
                    far: 1000.,
                },
            })
        })
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one frame encodes world prepass, LOD admission, shadows, fog and overlays"
    )]
    pub(crate) fn encode(
        &mut self,
        gpu: Gpu<'_>,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        size: Vec2,
    ) -> Result<(), JsValue> {
        let graph = &self.loaded.graph;
        let fog = voxy_scene::FogVolume::active_single(graph).map_err(error)?;
        self.graphics.lighting.refresh(gpu, graph, fog.is_some())?;
        let shadow = self.graphics.lighting.shadow.as_ref();
        self.graphics.display.update(
            gpu,
            &mut self.interface,
            &self.loaded.graph,
            size,
            self.dynamics.particles(),
        )?;
        let queue = gpu.queue;
        let camera = self.scene_camera(size, fog.is_some())?;
        // Build the particle overlay before world draws borrow `graphics`
        // mutably for this frame. Billboard projection uses the resolved scene
        // camera before the opaque-depth fit, matching native/editor.
        let particle_draws =
            game_ui::particle_overlay(gpu, self.dynamics.particles(), camera, size)?;
        let viewport = [size.x.max(1.0) as u32, size.y.max(1.0) as u32];
        let mut worlds = Vec::with_capacity(self.graphics.instances.len());
        for instance in &self.graphics.instances {
            if !self
                .loaded
                .graph
                .active_in_hierarchy(instance.owner)
                .map_err(error)?
            {
                worlds.push(None);
                continue;
            }
            worlds.push(Some(
                self.simulation
                    .render_world_cached(
                        &self.loaded.graph,
                        &mut self.render_worlds,
                        instance.owner,
                    )
                    .map_err(error)?,
            ));
        }
        select_lod(
            gpu.renderer,
            gpu.device,
            &mut self.graphics.models,
            &mut self.graphics.part_models,
            &self.graphics.instances,
            &worlds,
            &mut self.graphics.lod_histories,
            &mut self.graphics.lod_observations,
            &mut self.graphics.remaining_geometry,
            camera,
            viewport,
        )?;
        let update_skins = self.graphics.last_skin_tick != Some(self.animation_ticks);
        prepare_cpu_morph(
            gpu.renderer,
            gpu.device,
            &self.graphics.models,
            &mut self.graphics.instances,
            &worlds,
            &self.clip_overrides,
            self.animation_ticks,
            update_skins,
            &mut self.graphics.remaining_geometry,
        )?;
        prepare_skinned_lod(
            gpu.renderer,
            gpu.device,
            &self.graphics.models,
            &mut self.graphics.instances,
            &worlds,
            &self.clip_overrides,
            self.animation_ticks,
            update_skins,
            self.graphics.skinner.as_ref(),
            &mut self.graphics.lod_observations,
            &mut self.graphics.remaining_geometry,
            camera,
            viewport,
        )?;
        let light = voxy_scene::DirectionalLight::active(&self.loaded.graph).map(|(_, l)| l);
        let mut batch = frame::Batch::default();
        let mut frame = frame::World {
            graph,
            light,
            shadow,
            fallback: &self.graphics.texture,
            tick: self.animation_ticks,
            overrides: &self.clip_overrides,
            skinner: self.graphics.skinner.as_ref(),
            update_skins,
            camera,
            viewport,
            lod_histories: &mut self.graphics.lod_histories,
        };
        let models = &self.graphics.models;
        let part_models = &self.graphics.part_models;
        for (index, instance) in self.graphics.instances.iter_mut().enumerate() {
            let Some(world) = worlds[index] else {
                continue;
            };
            let model = match instance.part {
                None => &models[&instance.asset],
                Some(part) => &part_models[&(instance.asset.clone(), part)],
            };
            frame.add(&mut batch, instance, model, world, queue, encoder)?;
        }
        let decal_eye = camera.map(|camera| camera.eye);
        let decal_groups = decal::build_meshes(graph, self.dynamics.decals(), decal_eye)?;
        let mut decal_geometries = Vec::with_capacity(decal_groups.len());
        let mut decal_transforms = Vec::with_capacity(decal_groups.len());
        for group in decal_groups {
            let mut geometry = gpu
                .renderer
                .upload_mesh(gpu.device, &group.mesh)
                .map_err(error)?;
            geometry.set_depth_mode(SceneDepthMode::Transparent);
            let transform = gpu
                .renderer
                .create_transform(gpu.device, Mat4::IDENTITY)
                .map_err(error)?;
            decal_geometries.push((group.texture, geometry));
            decal_transforms.push(transform);
        }
        let (camera, mut draws) = batch.prepare(camera, shadow, queue, encoder)?;
        let decal_vp = camera
            .map_or(Ok(Mat4::IDENTITY), SceneCamera::view_projection)
            .map_err(error)?;
        for transform in &decal_transforms {
            transform.update(queue, decal_vp).map_err(error)?;
        }
        for ((texture, geometry), transform) in decal_geometries.iter().zip(&decal_transforms) {
            draws.push(SceneDraw {
                geometry,
                texture: self
                    .graphics
                    .decal
                    .texture(texture.as_deref(), &self.graphics.texture),
                transform,
                overlay: false,
            });
        }
        let world_count = draws.len();
        self.graphics
            .display
            .append(&self.graphics.texture, &particle_draws, &mut draws);
        if let Some((owner, volume)) = fog {
            let world = self
                .simulation
                .render_world_cached(graph, &mut self.render_worlds, owner)
                .map_err(error)?;
            let bounds = volume.world_bounds(world).map_err(error)?;
            let (objects, overlays) = draws.split_at(world_count);
            let pass = self
                .graphics
                .lighting
                .fog
                .as_mut()
                .ok_or_else(|| error("missing fog pipeline"))?;
            pass.encode(
                encoder,
                view,
                depth,
                voxy_render::scene_fog::RasterFogView {
                    camera: camera.ok_or_else(|| error("missing fog camera"))?,
                    draws: objects,
                    grid: voxy_render::ExtinctionGridView {
                        origin: bounds.origin,
                        spacing: bounds.extent,
                        shape: [1; 3],
                        extinction_m_inverse: &[volume.extinction_m_inverse],
                    },
                    scattering: light.map(|sun| voxy_render::DirectionalScatteringOptions {
                        direction_to_light: sun.direction,
                        irradiance_rgb: sun.irradiance(),
                        albedo: volume.single_scattering_albedo,
                        asymmetry: volume.asymmetry,
                        samples: volume.samples,
                    }),
                },
            )
            .map_err(error)?;
            if !overlays.is_empty() {
                gpu.renderer.encode_overlays(encoder, view, depth, overlays);
            }
        } else {
            self.graphics
                .lighting
                .direct
                .as_deref()
                .unwrap_or(gpu.renderer)
                .encode(encoder, view, depth, wgpu::Color::BLACK, &draws);
        }
        Ok(())
    }
}

impl ProjectGraphics {
    #[expect(
        clippy::too_many_lines,
        reason = "one build pass imports models, binds owners, allocates GPU resources and budgets"
    )]
    fn build(
        package: &ResourcePackage,
        assets: &AssetLocations,
        loaded: &LoadedScene,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Self, JsValue> {
        let graph = &loaded.graph;
        let lighting = shadows::Lighting::new(
            Gpu {
                renderer,
                device,
                queue,
            },
            graph,
        )?;
        let mut budget = model_upload::UploadBudget::new();
        let mut skinner = None;
        let mut remaining_draws = DRAW_LIMIT;
        let mut models = BTreeMap::new();
        let mut part_models = BTreeMap::new();
        let mut instances = Vec::new();
        for (owner, _) in graph.components::<ModelAnimation>() {
            if graph.component::<String>(owner).map_err(error)?.is_none() {
                return Err(error("model animation requires a model binding"));
            }
            if graph
                .component::<ModelPartComponent>(owner)
                .map_err(error)?
                .is_some_and(|part| part.node != u32::MAX)
            {
                return Err(error("animated models require a whole-model owner"));
            }
        }
        for (owner, _) in graph.components::<ModelRetarget>() {
            if graph.component::<String>(owner).map_err(error)?.is_none() {
                return Err(error("retarget profile requires a model binding"));
            }
            if graph
                .component::<ModelPartComponent>(owner)
                .map_err(error)?
                .is_some_and(|part| part.node != u32::MAX)
            {
                return Err(error("retarget profile requires a whole-model owner"));
            }
        }
        for (owner, model) in graph.components::<String>() {
            let asset = AssetId(model.clone());
            let part = graph
                .component::<ModelPartComponent>(owner)
                .map_err(error)?
                .map(|part| part.node);
            // Expanded-hierarchy containers (`u32::MAX`) draw nothing; children
            // carry concrete part indices and render imported node meshes.
            if part == Some(u32::MAX) {
                continue;
            }
            if part.is_none() {
                if models.contains_key(&asset) {
                    continue;
                }
                let source = assets
                    .source(&asset)
                    .ok_or_else(|| error(format!("missing model {model}")))?;
                let parts = load_model(
                    package,
                    source,
                    None,
                    renderer,
                    device,
                    queue,
                    &mut budget,
                    &mut skinner,
                )?;
                models.insert(asset.clone(), parts);
            } else {
                let node = part.unwrap_or_default();
                if part_models.contains_key(&(asset.clone(), node)) {
                    continue;
                }
                let source = assets
                    .source(&asset)
                    .ok_or_else(|| error(format!("missing model {model}")))?;
                let parts = load_model(
                    package,
                    source,
                    Some(node),
                    renderer,
                    device,
                    queue,
                    &mut budget,
                    &mut skinner,
                )?;
                part_models.insert((asset, node), parts);
            }
        }
        let mut bindings = bindings::Bindings {
            loaded,
            package,
            assets,
            models: &models,
            renderer,
            skinner: skinner.as_ref(),
            remaining_geometry: budget.geometry,
            animation_sources: BTreeMap::new(),
            event_sources: Vec::new(),
        };
        for (owner, model) in graph.components::<String>() {
            let asset = AssetId(model.clone());
            let part = graph
                .component::<ModelPartComponent>(owner)
                .map_err(error)?
                .map(|part| part.node);
            if part == Some(u32::MAX) {
                continue;
            }
            let model = match part {
                None => &models[&asset],
                Some(node) => &part_models[&(asset.clone(), node)],
            };
            let playback = bindings.attach(owner, model)?;
            let count = model.parts.len();
            remaining_draws = remaining_draws
                .checked_sub(count)
                .ok_or_else(|| error("browser project draw budget exceeded"))?;
            let transforms = (0..count)
                .map(|_| {
                    renderer
                        .create_transform(device, Mat4::IDENTITY)
                        .map_err(error)
                })
                .collect::<Result<Vec<_>, _>>()?;
            instances.push(ProjectInstance {
                owner,
                asset,
                part,
                transforms,
                playback,
                cpu_geometry: vec![None; count],
                cpu_geometry_bytes: vec![0; count],
                skinned_lod: model
                    .lod
                    .as_ref()
                    .is_some_and(ProjectLod::is_skinned)
                    .then(SkinnedLodInstance::default),
            });
        }
        let remaining_geometry = bindings.remaining_geometry;
        let event_sources = bindings.event_sources;
        let decal = decal::DecalGraphics::build(package, assets, graph, renderer, device, queue)?;
        Ok(Self {
            display: game_ui::Display::new(Gpu {
                renderer,
                device,
                queue,
            })?,
            texture: renderer
                .upload_texture(device, queue, 1, 1, &[255; 4])
                .map_err(error)?,
            decal,
            models,
            part_models,
            instances,
            lod_histories: BTreeMap::new(),
            lod_observations: BTreeMap::new(),
            remaining_geometry,
            skinner,
            last_skin_tick: None,
            lighting,
            event_sources,
        })
    }
}

fn document_error(value: DocumentError) -> JsValue {
    error(format!("{value:?}"))
}
