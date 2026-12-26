//! Native authoring viewport; IO/decoding is asynchronous, publication/upload is owner-only.
pub mod model_lod_certify;
pub mod project;
#[cfg(test)]
mod project_prefab_tests;
mod system_clipboard;
mod app {
    mod add_model;
    mod audio_control;
    mod authoring;
    pub(crate) mod authoring_checkpoint;
    pub(crate) mod decals;
    mod focus_bounds;
    mod game_ui;
    mod hud_area;
    mod inspector;
    #[cfg(feature = "project-browser")]
    mod model_graph;
    mod model_notice;
    pub(crate) mod model_relink;
    pub(crate) mod model_reload;
    mod navmesh_overlay;
    pub(crate) mod part_sizes;
    mod picking_drag;
    mod play_debug;
    mod play_mode;
    mod project_tools;
    pub(crate) mod rebind;
    mod residency;
    pub(crate) mod resource_checkpoint;
    pub(crate) mod restore_barrier;
    pub(crate) mod restore_guard;
    mod scene_transition;
    pub(crate) mod screenshot;
    mod selection_clipboard;
    pub(crate) mod snapshot_commands;
    pub(crate) mod textures;
    pub(crate) mod ui_scrollbar;
    mod ui_text_caret;
    mod viewport;
    pub(crate) mod window_events;
}
pub(crate) use app::window_events::panic_message;
mod error;
pub use error::EditorError;
mod accessibility_bridge;
mod animation_preview;
use voxy_model_runtime::animation_sources;
mod asset_checkpoint_wire;
mod audio_play;
mod audio_reload;
mod audio_session;
mod audio_settings;
mod authoring_session;
mod authoring_validate;
mod autosave;
mod camera;
mod camera_authoring;
#[cfg(test)]
mod camera_authoring_tests;
mod checkpoint_bytes;
mod fog_fields;
mod fog_preview;
mod joint_authoring;
#[cfg(test)]
mod joint_authoring_tests;
mod lighting_fields;
mod navigation_authoring;
mod viewport_grid;
use camera_authoring::PickPurpose;
mod component_collections;
mod component_fields;
mod directional_draw;
mod fog_draw;
mod follow_camera;
#[cfg(test)]
mod follow_camera_tests;
mod frame_attribution;
pub use frame_attribution::{DomainTimingUs, FrameAttributionWindow, FrameDomainAttribution};
mod frame_pacing;
mod live_pacing;
pub use live_pacing::PresentationSnapshot;
mod frame_styles;
mod game_host;
mod headless_game;
mod ui_action_codecs;
pub use headless_game::{AnimationSnapshot, CharacterReplicationSnapshot, HeadlessGame};
#[cfg(test)]
mod game_host_tests;
mod graph_binding;
mod liquid_draw;
mod live_bridge;
use voxy_model_runtime::locomotion;
#[cfg(test)]
mod locomotion_tests;
pub mod mcp;
mod motion_file;
pub use voxy_model::{GraphParameter, ModelAnimationGraph};
pub mod opencli;
pub use locomotion::ModelLocomotion;
mod lod_smoke;
pub use lod_smoke::lod_transition_with_hysteresis;
mod package_export;
mod package_models;
mod packaged_game;
mod play_session;
mod prefab_apply;
mod profiler_panel;
pub use profiler_panel::ProfilerSnapshot;
mod universal_inspector;
mod viewport_runner;
pub use game_host::{
    BehaviorSetup, GameHost, GameHostFactory, run_editor_with_host_factory, run_project_with_host,
};
pub use package_export::{
    export_game_package, export_project_package, export_project_package_with_components,
    export_project_package_with_host,
};
mod desktop_bundle;
pub use desktop_bundle::{bundle_host_package, bundle_package};
mod editor_build;
#[cfg(feature = "project-browser")]
mod project_browser;
mod project_runtime;
#[cfg(feature = "project-browser")]
pub use project_browser::{run_animation_graph, run_project_browser, run_rust_game_workspace};
pub use project_runtime::{
    run_project, run_project_with_components, run_project_with_package_player,
};
#[cfg(test)]
pub(crate) use viewport_runner::configured_app_with_registry;
pub(crate) use viewport_runner::{configured_app, run_model_viewport_configured_registry};
pub use viewport_runner::{
    run_model_viewport, run_model_viewport_with_components, run_model_viewport_with_scene,
    run_model_viewport_with_ui_actions, run_project_editor,
};
mod prefab_authoring;
mod prefab_fields;
mod scene_revision;
mod view_layout;
pub use packaged_game::{
    bundled_game_package, run_packaged_game, run_packaged_game_with_components,
    run_packaged_game_with_host, run_packaged_game_with_ui_actions,
};
pub use view_layout::compute_split_pane_rects;
mod prefab_smoke;
pub use camera::ViewportCamera as EditorCamera;
#[cfg(test)]
#[path = "foot_placement/tests.rs"]
mod animation_foot_tests;
#[cfg(test)]
#[path = "animation_runtime/tests.rs"]
mod animation_play_tests;
#[cfg(test)]
#[path = "animation_runtime/rotation_tests.rs"]
mod animation_rotation_tests;
use voxy_model_runtime::animation_runtime;
use voxy_model_runtime::foot_placement;
mod gameplay_smoke;
mod gizmo;
mod gpu_model;
mod gpu_source_bindings;
use voxy_model_runtime::model_playback;
mod retarget_authoring;
mod retarget_profile;
pub use foot_placement::{
    FootBinding, FootContactKey, FootOrientation, FootPivotKey, FootRuntime, FootSupportGeometry,
    ModelFootPlacement,
};
pub use retarget_profile::{ModelRetarget, RetargetJointProfile};
mod animated_models;
mod animation_smoke;
mod scene_limits;
pub use model_playback::{ModelAnimation, ModelAnimationEvent};
mod import;
mod scene3d_smoke;
#[cfg(test)]
mod scene3d_tests;
#[cfg(test)]
mod selection_focus_tests;
mod shadow_authoring;
pub use shadow_authoring::{DirectionalShadow, DirectionalShadowFilter, OpaqueShadowCaster};
pub use voxy_scene::{DirectionalLight, SceneMaterial};
mod game_ui_input;
mod panel_focus;
mod panels;
mod ui_design;
mod ui_draw;
mod ui_live;
mod ui_probe;
mod ui_text;
mod view_return;
pub use follow_camera::follow_camera_spring_step;
use gizmo::DragAxis;
pub use gizmo::{
    GizmoMode, GizmoSnapConfig, GizmoSnapSpace, rotation_gizmo, scale_gizmo, snap_angle_radians,
    snap_scale_factor, snap_translation_to_grid, translation_gizmo,
};
mod picking;
mod selection;
pub use selection::selection_outline;

use glam::{Mat4, Vec2, Vec3};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
    time::{Duration, Instant},
};
#[cfg(test)]
use voxy_assets::AssetLocations;
use voxy_assets::{
    AssetCatalog, AssetError, AssetId, AssetImportWorker, FileInputs, ImportedAsset,
    PublicationError, SourceDependencies, SourcePath, SourcePollWorker,
};
use voxy_gameplay::{BoxCollider, CharacterBody, CharacterPhysics};
pub use voxy_model_runtime::{ModelInstance, ModelPart};
use voxy_render::{
    DrawTransform, RenderOutcome, SceneDraw, SceneGeometry, SceneRenderer, SceneSurface,
    SceneTexture, SceneTransform,
};
#[cfg(test)]
use voxy_render::{ObjAsset, ObjLimits};
use voxy_scene::{
    Behavior, ComponentRegistry, NodeId, ObjectId, SceneDocument, SceneEdit, SceneExtraction,
    SceneGraph, SceneHistory, SceneObject, SceneSimulation, Transform, save_scene_file,
};
#[cfg(test)]
use voxy_scene::{PickBounds, PickViewport};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};
fn game_control(key: KeyCode) -> Option<voxy_input::Control> {
    match key {
        KeyCode::ArrowLeft | KeyCode::KeyA => Some(voxy_gameplay::LEFT),
        KeyCode::ArrowRight | KeyCode::KeyD => Some(voxy_gameplay::RIGHT),
        KeyCode::KeyW | KeyCode::ArrowUp => Some(voxy_gameplay::FORWARD),
        KeyCode::KeyS | KeyCode::ArrowDown => Some(voxy_gameplay::BACK),
        KeyCode::Space => Some(voxy_gameplay::JUMP),
        _ => None,
    }
}
fn model_registry() -> Result<ComponentRegistry, voxy_scene::DocumentError> {
    let mut registry = ComponentRegistry::default();
    registry.register::<String>("editor.model.v1")?;
    registry.register::<ModelPart>("editor.model-part.v1")?;
    registry.register::<ModelAnimation>("editor.model-animation.v1")?;
    registry.register::<ModelAnimationGraph>(ModelAnimationGraph::CODEC)?;
    registry.register::<ModelLocomotion>("editor.model-locomotion.v1")?;
    registry.register::<ModelFootPlacement>("editor.foot-placement.v1")?;
    registry.register::<ModelRetarget>("editor.model-retarget.v1")?;
    registry.register::<SceneMaterial>("editor.material.v1")?;
    registry.register::<DirectionalLight>("editor.light.v1")?;
    registry.register::<DirectionalShadow>("editor.directional-shadow.v1")?;
    registry.register::<OpaqueShadowCaster>("editor.opaque-shadow-caster.v1")?;
    registry.register::<voxy_scene::FogVolume>("scene.fog.v1")?;
    registry.register::<EditorCamera>("editor.camera.v1")?;
    voxy_gameplay::register_components(&mut registry)?;
    universal_inspector::seed_builtin_schema_defaults(&mut registry)?;
    Ok(registry)
}
#[derive(Debug)]
struct Graphics {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    host: Option<SceneSurface>,
    fog: Option<fog_draw::FogDraw>,
    directional: directional_draw::DirectionalDraw,
    renderer: SceneRenderer,
    models: BTreeMap<AssetId, ModelGraphics>,
    animated_models: animated_models::AnimatedModels,
    residency_cache: gpu_model::ResidencyCache,
    residency_errors: BTreeMap<AssetId, gpu_model::DeferredUpload>,
    optical_liquids: BTreeMap<u8, voxy_render::ScreenSpaceFluidRenderer>,
    liquid_revision: Option<(voxy_scene::SceneId, u64)>,
    liquid_geometry: Option<SceneGeometry>,
    liquid_transforms: BTreeMap<u8, SceneTransform>,
    grids: BTreeMap<u8, viewport_grid::Grid>,
    gizmo_geometry: SceneGeometry,
    rotate_gizmo_geometry: Option<SceneGeometry>,
    scale_gizmo_geometry: Option<SceneGeometry>,
    gizmo_transforms: BTreeMap<u8, SceneTransform>,
    trigger_outline: Option<SceneGeometry>,
    trigger_transforms: BTreeMap<u8, SceneTransform>,
    texture: SceneTexture,
    transforms: HashMap<(u8, NodeId), DrawTransform>,
    whole_part_transforms: HashMap<(u8, NodeId, u32), DrawTransform>,
    lod_history: HashMap<(u8, NodeId), voxy_render::SceneLodHistory>,
    lod_pending: BTreeSet<(AssetId, usize)>,
    panel_geometry: Option<SceneGeometry>,
    panel_texture: Option<SceneTexture>,
    panel_transform: SceneTransform,
    hud_transform: Option<(Mat4, SceneTransform)>,
    ui_draws: Vec<ui_live::GpuDraw>,
    ui_focus: Vec<ui_live::GpuDraw>,
    ui_runtime_frame: Vec<ui_live::GpuDraw>,
    ui_runtime_frame_key: Option<ui_live::RuntimeFrame>,
    ui_tooltip: Vec<ui_live::GpuDraw>,
    ui_tooltip_key: Option<ui_live::TooltipFrame>,
    ui_focus_key: Option<ui_draw::FocusRing>,
    rebind_geometry: Option<SceneGeometry>,
    ui_focus_deferred: Option<(ui_draw::FocusRing, (u64, u64, u64, u64))>,
    ui_presented: bool,
    particle_batches: Vec<app::textures::UploadedParticleBatch>,
    particle_textures: app::textures::ProjectTextures,
    decals: BTreeMap<u8, voxy_presentation::DecalPass>,
    decal_textures: app::textures::ProjectTextures,
    navmesh_geometry: Option<SceneGeometry>,
    navmesh_transforms: BTreeMap<u8, SceneTransform>,
}
impl Graphics {
    fn new(
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
        mut renderer: SceneRenderer,
        host: Option<SceneSurface>,
        panel_texture: Option<SceneTexture>,
        budgets: (u64, u64),
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let (image_budget, geometry_budget) = budgets;
        pollster::block_on(renderer.reload_shader(&device, voxy_render::LAMBERT_SCENE_SHADER))?;
        let texture = renderer.upload_texture(&device, &queue, 1, 1, &[255; 4])?;
        let gizmo_geometry = renderer.upload_mesh(&device, &translation_gizmo()?)?;
        let gizmo_transform = renderer.create_transform(&device, Mat4::IDENTITY)?;
        let panel_transform = renderer.create_transform(&device, Mat4::IDENTITY)?;
        let animated_models = animated_models::AnimatedModels::new(&renderer)?;
        let mut graphics = Self {
            animated_models,
            adapter,
            device,
            queue,
            host,
            fog: None,
            directional: Default::default(),
            renderer,
            models: BTreeMap::new(),
            residency_cache: gpu_model::ResidencyCache::with_budget(image_budget),
            residency_errors: BTreeMap::new(),
            optical_liquids: BTreeMap::new(),
            liquid_revision: None,
            liquid_geometry: None,
            liquid_transforms: BTreeMap::new(),
            grids: BTreeMap::new(),
            gizmo_geometry,
            rotate_gizmo_geometry: None,
            scale_gizmo_geometry: None,
            gizmo_transforms: BTreeMap::from([(0, gizmo_transform)]),
            trigger_outline: None,
            trigger_transforms: BTreeMap::new(),
            texture,
            transforms: HashMap::new(),
            whole_part_transforms: HashMap::new(),
            lod_history: HashMap::new(),
            lod_pending: BTreeSet::new(),
            panel_geometry: None,
            panel_texture,
            panel_transform,
            hud_transform: None,
            ui_draws: Vec::new(),
            ui_focus: Vec::new(),
            ui_runtime_frame: Vec::new(),
            ui_runtime_frame_key: None,
            ui_tooltip: Vec::new(),
            ui_tooltip_key: None,
            ui_focus_key: None,
            rebind_geometry: None,
            ui_focus_deferred: None,
            ui_presented: false,
            particle_batches: Vec::new(),
            particle_textures: app::textures::ProjectTextures::new("particle"),
            decals: BTreeMap::new(),
            decal_textures: app::textures::ProjectTextures::new("decal"),
            navmesh_geometry: None,
            navmesh_transforms: BTreeMap::new(),
        };
        graphics.residency_cache.geometry_budget = geometry_budget;
        Ok(graphics)
    }
    fn geometry_bytes(&self) -> u64 {
        self.models
            .values()
            .map(ModelGraphics::geometry_bytes)
            .sum::<u64>()
            + self.animated_models.allocation_bytes()
            + self.directional.allocation_bytes()
            + self
                .fog
                .as_ref()
                .map_or(0, fog_draw::FogDraw::allocation_bytes)
            + self
                .grids
                .values()
                .map(|g| g.geometry.allocation_bytes())
                .sum::<u64>()
            + self.gizmo_geometry.allocation_bytes()
            + self
                .rotate_gizmo_geometry
                .as_ref()
                .map_or(0, SceneGeometry::allocation_bytes)
            + self
                .scale_gizmo_geometry
                .as_ref()
                .map_or(0, SceneGeometry::allocation_bytes)
            + self
                .trigger_outline
                .as_ref()
                .map_or(0, SceneGeometry::allocation_bytes)
            + self
                .optical_liquids
                .values()
                .map(voxy_render::ScreenSpaceFluidRenderer::allocation_bytes)
                .sum::<u64>()
            + self
                .liquid_geometry
                .as_ref()
                .map_or(0, SceneGeometry::allocation_bytes)
            + self
                .panel_geometry
                .as_ref()
                .map_or(0, SceneGeometry::allocation_bytes)
            + self
                .ui_draws
                .iter()
                .chain(self.ui_focus.iter())
                .chain(self.ui_runtime_frame.iter())
                .chain(self.ui_tooltip.iter())
                .map(|draw| draw.geometry.allocation_bytes())
                .sum::<u64>()
            + self
                .navmesh_geometry
                .as_ref()
                .map_or(0, SceneGeometry::allocation_bytes)
    }
}
#[derive(Debug)]
struct ModelGraphics {
    publication: Option<Arc<ImportedAsset<import::EditorAsset>>>,
    geometry: gpu_model::ModelGeometry,
    outline: Option<SceneGeometry>,
    parts: BTreeMap<u32, PartGraphics>,
    /// Whole-model certified-LOD texture binding shared by all levels.
    whole_texture: Option<Arc<SceneTexture>>,
    /// Per-node textured whole draws for raw static glTF/GLB models.
    whole_parts: Vec<WholePartGraphics>,
    /// Eagerly resident per-part static certified LOD bundles.
    part_lods: BTreeMap<u32, PartLodGraphics>,
    animated_textures: Vec<Option<Arc<SceneTexture>>>,
    animated_preview: Vec<SceneGeometry>,
    animated_model: Option<Arc<voxy_model::ModelAsset>>,
    animated_lod: Option<Arc<voxy_render::SkinnedLodMesh>>,
    _images: Vec<Arc<SceneTexture>>,
}
#[derive(Debug)]
struct PartGraphics {
    geometry: Arc<SceneGeometry>,
    outline: Option<Arc<SceneGeometry>>,
    texture: Option<Arc<SceneTexture>>,
}
#[derive(Debug)]
struct WholePartGraphics {
    node: u32,
    local: Mat4,
}
#[derive(Debug)]
struct PartLodGraphics {
    bundle: voxy_render::SceneLodGeometry,
    min: Vec3,
    max: Vec3,
}
impl PartLodGraphics {
    /// Selects one certified part level with the same policy/hysteresis as the
    /// whole-model editor LOD path, falling back to the base part geometry.
    fn for_view<'g>(
        &'g self,
        camera: Option<voxy_render::SceneCamera>,
        world: Mat4,
        viewport: [u32; 2],
        history: &mut voxy_render::SceneLodHistory,
    ) -> &'g SceneGeometry {
        if let Some(camera) = camera
            && let Ok(bounds) = camera.lod_bounds(world, self.min, self.max)
            && let Ok((_, geometry)) = self.bundle.select_with_history(
                camera,
                bounds,
                viewport,
                voxy_render::LodPolicy {
                    target_pixels: 1.0,
                    hysteresis: 0.15,
                },
                history,
            )
        {
            return geometry;
        }
        history.reset();
        self.bundle.level(0).expect("validated part LOD base")
    }
}
impl ModelGraphics {
    fn part(
        &self,
        index: Option<u32>,
    ) -> Option<(
        &SceneGeometry,
        Option<&SceneGeometry>,
        Option<&SceneTexture>,
    )> {
        match index {
            None => Some((
                self.geometry.base(),
                self.outline.as_ref(),
                self.whole_texture.as_deref().or_else(|| {
                    (self.animated_textures.len() == 1)
                        .then(|| self.animated_textures[0].as_deref())
                        .flatten()
                }),
            )),
            Some(index) => self.parts.get(&index).map(|part| {
                (
                    part.geometry.as_ref(),
                    part.outline.as_deref(),
                    part.texture.as_deref(),
                )
            }),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum InputRecipe {
    Direct,
    Manifest(AssetId),
}

impl InputRecipe {
    fn spawn_worker(
        &self,
        root: &std::path::Path,
    ) -> std::io::Result<AssetImportWorker<import::EditorAsset>> {
        let recipe = self.clone();
        AssetImportWorker::new(
            FileInputs::new(root)?,
            import::MODEL_INPUTS,
            import::MODEL_INPUT_BYTES,
            move |asset, provider, inputs| recipe.load(asset, provider, inputs),
        )
    }
    fn spawn_package_worker(
        &self,
        package: Arc<voxy_assets::ResourcePackage>,
    ) -> std::io::Result<AssetImportWorker<import::EditorAsset>> {
        let recipe = self.clone();
        AssetImportWorker::new_with_source_provider(
            voxy_assets::AssetSourceProvider::from_package(package),
            import::MODEL_INPUTS,
            import::MODEL_INPUT_BYTES,
            move |asset, provider, inputs| {
                recipe.load_from(
                    asset,
                    &|id, limit| provider.read_optional(id, limit),
                    inputs,
                )
            },
        )
    }

    fn load(
        &self,
        asset: &AssetId,
        provider: &FileInputs,
        inputs: &mut voxy_assets::ImportInputs,
    ) -> Result<import::EditorAsset, String> {
        self.load_from(
            asset,
            &|id, limit| provider.read_optional(id, limit),
            inputs,
        )
    }

    fn load_from(
        &self,
        asset: &AssetId,
        read: &impl Fn(&AssetId, usize) -> Result<Option<Vec<u8>>, String>,
        inputs: &mut voxy_assets::ImportInputs,
    ) -> Result<import::EditorAsset, String> {
        let source_path = match self {
            InputRecipe::Direct => SourcePath::new(asset.0.clone()).map_err(|e| e.to_string())?,
            InputRecipe::Manifest(manifest) => {
                let snapshot = inputs
                    .read(manifest.clone(), |id, limit| {
                        read(id, limit.min(import::MANIFEST_BYTES))?
                            .ok_or_else(|| format!("missing manifest {}", id.0))
                    })
                    .map_err(|e| format!("{e:?}"))?;
                let locations =
                    import::manifest_locations(&snapshot.bytes).map_err(|e| e.to_string())?;
                locations
                    .source(asset)
                    .cloned()
                    .ok_or("logical resource not found in manifest")?
            }
        };
        import::load_from(&source_path, read, inputs).map_err(|e| e.to_string())
    }
}
#[derive(Debug)]
struct ModelDrag {
    node: NodeId,
    origin: Vec2,
    viewport: Vec2,
    viewport_origin: Vec2,
    original: Transform,
    world_origin: Vec3,
    axis: DragAxis,
    mode: gizmo::GizmoMode,
    companions: Vec<(NodeId, Transform, Vec3)>,
    edit: SceneEdit,
}
#[derive(Debug)]
struct InputTrace {
    enabled: bool,
    pending: bool,
    last_outcome: Option<RenderOutcome>,
}
use audio_session::AudioOutputMode;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum InspectorMode {
    GameUi,
    Transform,
    Physics,
    Material,
    Lighting,
    Behavior,
    Audio,
    Mixer,
    ImportSettings,
    PartSizes(usize),
    Components(usize),
    Collections(usize, usize),
    Registry(usize),
    Profiler,
}
#[derive(Debug, PartialEq)]
struct PanelRevisionKey {
    scene_id: voxy_scene::SceneId,
    scene_token: Option<voxy_scene::SceneChangeToken>,
    history_doc_ptr: usize,
    retarget_draft: bool,
    bone_picker_page: Option<(usize, usize)>,
    preview_phase_bits: Option<u64>,
    deleted_page: usize,
    focused: Option<voxy_ui::WidgetId>,
    hovered: Option<voxy_ui::WidgetId>,
    selected: usize,
    extra_selected: BTreeSet<usize>,
    size_bits: [u32; 2],
    playing: bool,
    inspector: InspectorMode,
    profiler_refresh: Option<Instant>,
    texture_has_image: bool,
    resource_notice: Option<panels::ResourceNotice>,
    prefab_choice: Option<AssetId>,
    import_config: Option<audio_settings::ActiveImportConfig>,
    part: Option<app::part_sizes::View>,
    field: Option<(usize, String)>,
    scroll: usize,
    parenting: bool,
    follow_pick: Option<[u8; 32]>,
}
#[derive(Debug)]
struct SmokePlay {
    started: Instant,
    first_frame: u64,
    stop_frame: Option<u64>,
}
#[derive(Debug)]
struct App {
    authoring: authoring_session::AuthoringSession,
    play: play_session::PlaySession,
    // A debugger is local to the authoring window, independent of save files.
    play_paused: bool,
    gamepad: Option<voxy_gamepad::GamepadAdapter>,
    accessibility: Option<accessibility_bridge::AccessibilityBridge>,
    rebind: Option<app::rebind::EditorRebind>,
    game_ui_drag: bool,
    touch_scroll: Option<Vec2>,
    touch_points: BTreeMap<u64, Vec2>,
    touch_pan_last: Option<Vec2>,
    touch_pinch_last: Option<f32>,
    audio: audio_session::AudioSession,
    scene: SceneGraph,
    extraction: SceneExtraction<ModelInstance>,
    frame_styles: Option<frame_styles::FrameStyles>,
    object_ids: Vec<ObjectId>,
    instances: Vec<NodeId>,
    selected: usize,
    extra_selected: BTreeSet<usize>,
    cursor: Option<Vec2>,
    camera: camera::ViewportCamera,
    secondary_camera: Option<camera::ViewportCamera>,
    active_view: u8,
    msaa4: bool,
    camera_drag: Option<(MouseButton, Vec2)>,
    grid_visible: bool,
    navmesh_visible: bool,
    navmesh_overlay_key: Option<(voxy_scene::SceneChangeToken, Option<NodeId>, bool)>,
    navmesh_overlay_builds: u64,
    gizmo_mode: gizmo::GizmoMode,
    gizmo_snap: gizmo::GizmoSnapConfig,
    drag: Option<ModelDrag>,
    ui_drag: Option<ui_design::Drag>,
    ui_field: Option<ui_design::FieldEdit>,
    ui_live: ui_live::UiLive,
    game_ui_input: game_ui_input::GameUiInput,
    ui_action_setup: Option<voxy_gameplay::UiActionSetup>,
    behavior_setup: Option<BehaviorSetup>,
    behavior_checkpoints: Arc<voxy_scene::BehaviorCheckpointRegistry>,
    ui_action_checkpoints: Arc<voxy_gameplay::UiActionCheckpointRegistry>,
    retired_ui_workers: Vec<std::thread::JoinHandle<()>>,
    startup_scene_rel: Option<SourcePath>,
    portable: Option<headless_game::portable_play::Transfer>,
    active_play_scene: Option<SourcePath>,
    pending_play_scene_transition: Option<SourcePath>,
    standalone: bool,
    keyboard_device: Option<winit::event::DeviceId>,
    play_inspector_return: Option<InspectorMode>,
    edit_view: Option<view_return::EditView>,
    inspected_node: Option<voxy_scene::NodeId>,
    play_tree_scroll: usize,
    inspector: InspectorMode,
    smoke_play: Option<SmokePlay>,
    gameplay_smoke: Option<gameplay_smoke::Smoke>,
    scene3d_smoke: Option<scene3d_smoke::Smoke>,
    lod_smoke: Option<lod_smoke::Smoke>,
    animation_smoke: Option<animation_smoke::Smoke>,
    prefab_smoke: Option<prefab_smoke::Smoke>,
    panels: Option<panels::Panels>,
    panel_cache: Option<PanelRevisionKey>,
    build: editor_build::Build,
    modifiers: winit::keyboard::ModifiersState,
    text_clipboard: String,
    system_clipboard: Option<system_clipboard::SystemClipboard>,
    field: Option<(usize, String)>,
    component_edit: Option<component_fields::BoundComponentField>,
    retarget_draft: Option<retarget_authoring::Draft>,
    retarget_picker: Option<retarget_authoring::BonePicker>,
    tree_scroll: usize,
    parenting: Option<NodeId>,
    follow_pick: Option<camera_authoring::FollowPick>,
    follow_pick_epoch: u64,
    id: Option<AssetId>,
    catalog: AssetCatalog<ImportedAsset<import::EditorAsset>>,
    import_recipe: InputRecipe,
    model_package: Option<Arc<voxy_assets::ResourcePackage>>,
    pending_model: Option<app::model_reload::Pending>,
    gpu_budget_retries: BTreeMap<AssetId, app::model_reload::BudgetRetry>,
    model_import_error: Option<String>,
    model_relink: Option<app::model_relink::Pending>,
    model_relink_draft: Option<app::model_relink::Draft>,
    retired_model_relink: Option<std::thread::JoinHandle<()>>,
    model_relink_error: Option<(AssetId, String)>,
    resource_checkpoint: Option<app::resource_checkpoint::Barrier>,
    restore_barrier: Option<app::restore_barrier::RestoreBarrier>,
    editor_save: Option<app::restore_barrier::save::PendingEditorSave>,
    editor_load: Option<app::restore_barrier::load::PendingEditorLoad>,
    snapshot_draft: Option<app::snapshot_commands::SnapshotDraft>,
    snapshot_error: Option<String>,
    edit_error: Option<String>,
    standalone_snapshot_identity: Option<String>,
    standalone_snapshot_smoke: Option<(voxy_scene::SceneId, bool)>,
    sources: SourceDependencies,
    imports: Option<AssetImportWorker<import::EditorAsset>>,
    watcher: Option<SourcePollWorker>,
    window: Option<Arc<Window>>,
    screenshot_pending: bool,
    jump_was_pressed: bool,
    ui_pointer_hover: bool,
    window_occluded: bool,
    live_bridge: live_bridge::LiveBridge,
    unattended_capture: bool,
    presentation: frame_pacing::Presentation,
    live_pacing: live_pacing::LivePacing,
    frame_attribution: frame_attribution::FrameAttributionWindow,
    pending_step_timing: frame_attribution::DomainTimingUs,
    graphics: Option<Graphics>,
    reload: BTreeSet<AssetId>,
    available: BTreeSet<AssetId>,
    scan_active: bool,
    last_scan: Instant,
    last_publication: Option<Instant>,
    reload_frame_sample: Option<Instant>,
    reload_display: Option<frame_pacing::ReloadDisplay>,
    frames: u64,
    trace: InputTrace,
    failed_at: Option<u64>,
    recovered: bool,
    smoke_deadline: Option<Instant>,
    /// A native replay drives the simulation explicitly, like the offscreen host.
    replay_viewport: Option<[u32; 2]>,
    error: Option<String>,
}
impl App {
    fn new(path: &std::path::Path, smoke: bool) -> Result<Self, Box<dyn std::error::Error>> {
        let path = path.canonicalize()?;
        let root = path.parent().ok_or("missing source root")?;
        let id = AssetId(
            path.file_name()
                .and_then(|s| s.to_str())
                .ok_or("source name must be UTF-8")?
                .into(),
        );
        SourcePath::new(id.0.clone())?;
        let recipe = InputRecipe::Direct;
        Self::create(root, id, recipe, smoke)
    }

    fn from_manifest(
        path: &std::path::Path,
        asset: AssetId,
        smoke: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let path = path.canonicalize()?;
        let root = path.parent().ok_or("missing manifest root")?;
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("manifest name must be UTF-8")?;
        Self::create(
            root,
            asset,
            InputRecipe::Manifest(SourcePath::new(name)?.observation_id()),
            smoke,
        )
    }

    fn create(
        root: &std::path::Path,
        id: AssetId,
        recipe: InputRecipe,
        smoke: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::create_with_registry(root, id, recipe, smoke, Arc::new(model_registry()?))
    }

    fn create_with_registry(
        root: &std::path::Path,
        id: AssetId,
        recipe: InputRecipe,
        smoke: bool,
        registry: Arc<ComponentRegistry>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::create_session(root, Some(id), recipe, smoke, registry, None)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn create_session(
        root: &std::path::Path,
        id: Option<AssetId>,
        recipe: InputRecipe,
        smoke: bool,
        registry: Arc<ComponentRegistry>,
        model_package: Option<Arc<voxy_assets::ResourcePackage>>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let available: std::collections::BTreeSet<AssetId> = match &recipe {
            InputRecipe::Direct => id.iter().cloned().collect(),
            InputRecipe::Manifest(manifest) => {
                let bytes = if let Some(package) = &model_package {
                    package.read(manifest, import::MANIFEST_BYTES)?
                } else {
                    FileInputs::new(root)?.read(manifest, import::MANIFEST_BYTES)?
                };
                import::model_inventory(&bytes)?
            }
        };
        if id.as_ref().is_some_and(|id| !available.contains(id)) {
            return Err("unknown initial model resource".into());
        }
        let authoring_project = prefab_authoring::AuthoringProject::with_package(
            root,
            &recipe,
            registry,
            model_package.clone(),
        )?;
        let reload = id.iter().cloned().collect();
        let import_recipe = recipe.clone();
        let (imports, watcher) = if let Some(package) = &model_package {
            (recipe.spawn_package_worker(package.clone())?, None)
        } else {
            (
                recipe.spawn_worker(root)?,
                Some(SourcePollWorker::new(
                    FileInputs::new(root)?,
                    257,
                    import::SOURCE_BYTES,
                )?),
            )
        };
        let mut scene = SceneGraph::new(scene_limits::OBJECTS);
        let mut instances = Vec::new();
        let mut object_ids = Vec::new();
        if let Some(id) = &id {
            let model_node = scene.spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, 0.5),
                    ..Transform::default()
                },
            )?;
            scene.set_name(model_node, "Model 1")?;
            scene.insert_component(model_node, ModelInstance { asset: id.clone() })?;
            instances.push(model_node);
            object_ids.push(ObjectId("model-0".into()));
        }
        // Only command-driven captures opt out of desktop input. A regular
        // interactive session can publish its live status and still be edited.
        let unattended_capture = std::env::var_os("VOXY_UNATTENDED_WINDOW").as_deref()
            == Some(std::ffi::OsStr::new("1"))
            && std::env::var_os("VOXY_EDITOR_LIVE_DIR").is_some_and(|path| !path.is_empty());
        let mut app = Self {
            unattended_capture,
            screenshot_pending: false,
            jump_was_pressed: false,
            ui_pointer_hover: false,
            authoring: authoring_session::AuthoringSession {
                preview_seek: None,
                animation_preview: None,
                history: None,
                clipboard: None,
                paste_serial: 0,
                settings_written: BTreeMap::new(),
                parts: Default::default(),
                scene_path: None,
                scene_revision: None,
                prefab_assets: authoring_project.prefabs()?,
                prefab_choice: 0,
                authoring_source: None,
                next_object_id: 1,
                autosave: autosave::AutosaveState::from_env(),
                authoring_project,
            },
            gamepad: if unattended_capture {
                None
            } else {
                match voxy_gamepad::GamepadAdapter::new() {
                    Ok(adapter) => Some(adapter),
                    Err(error) => {
                        eprintln!("GAME INPUT: no gamepad backend: {error}");
                        None
                    }
                }
            },
            accessibility: None,
            rebind: None,
            game_ui_drag: false,
            touch_scroll: None,
            touch_points: BTreeMap::new(),
            touch_pan_last: None,
            touch_pinch_last: None,
            play_paused: false,
            play: play_session::PlaySession {
                key_map: play_session::default_key_map(),
                playing: None,
                simulation_time: Instant::now(),
                triggers: None,
                triggers_2d: None,
                simulation: None,
                angular_motion: None,
                animations: Default::default(),
                simulation_ticks: 0,
                follow_camera: None,
                physics: None,
                physics_2d: None,
                animation_2d: None,
                video: None,
                particles: None,
                decals: None,
                physics_3d: None,
                liquid: None,
                liquid_optics: Vec::new(),
                player_input: voxy_gameplay::player_input_with_gamepad()?,
                ui_actions: None,
                navigation: Default::default(),
            },
            scene,
            extraction: SceneExtraction::new(scene_limits::OBJECTS),
            frame_styles: None,
            object_ids,
            instances,
            selected: 0,
            extra_selected: BTreeSet::new(),
            cursor: None,
            camera: camera::ViewportCamera::default(),
            secondary_camera: None,
            active_view: 0,
            msaa4: false,
            camera_drag: None,
            grid_visible: true,
            navmesh_visible: false,
            navmesh_overlay_key: None,
            navmesh_overlay_builds: 0,
            gizmo_mode: gizmo::GizmoMode::default(),
            gizmo_snap: gizmo::GizmoSnapConfig::default(),
            drag: None,
            ui_drag: None,
            ui_field: None,
            audio: audio_session::AudioSession::default(),
            ui_live: ui_live::UiLive::default(),
            game_ui_input: game_ui_input::GameUiInput::new(),
            ui_action_setup: None,
            behavior_setup: None,
            behavior_checkpoints: Default::default(),
            ui_action_checkpoints: Arc::new(ui_action_codecs::registry()),
            retired_ui_workers: Vec::new(),
            startup_scene_rel: None,
            portable: None,
            active_play_scene: None,
            pending_play_scene_transition: None,
            standalone: false,
            keyboard_device: None,
            inspector: InspectorMode::Transform,
            play_inspector_return: None,
            edit_view: None,
            inspected_node: None,
            play_tree_scroll: 0,
            smoke_play: None,
            gameplay_smoke: None,
            scene3d_smoke: None,
            lod_smoke: None,
            animation_smoke: None,
            prefab_smoke: None,
            panels: None,
            panel_cache: None,
            build: Default::default(),
            modifiers: winit::keyboard::ModifiersState::empty(),
            text_clipboard: String::new(),
            system_clipboard: None,
            field: None,
            component_edit: None,
            retarget_draft: None,
            retarget_picker: None,
            tree_scroll: 0,
            parenting: None,
            follow_pick: None,
            follow_pick_epoch: 0,
            id,
            catalog: AssetCatalog::new(128, 1)?,
            sources: SourceDependencies::new(128, 512),
            imports: Some(imports),
            watcher,
            import_recipe,
            model_package,
            pending_model: None,
            gpu_budget_retries: BTreeMap::new(),
            model_import_error: None,
            model_relink: None,
            model_relink_draft: None,
            retired_model_relink: None,
            model_relink_error: None,
            resource_checkpoint: None,
            restore_barrier: None,
            editor_save: None,
            editor_load: None,
            snapshot_draft: None,
            snapshot_error: None,
            edit_error: None,
            standalone_snapshot_identity: None,
            standalone_snapshot_smoke: None,
            window: None,
            window_occluded: false,
            live_bridge: live_bridge::LiveBridge::default(),
            presentation: frame_pacing::Presentation::from_environment()?,
            live_pacing: live_pacing::LivePacing::default(),
            frame_attribution: frame_attribution::FrameAttributionWindow::default(),
            pending_step_timing: frame_attribution::DomainTimingUs::default(),
            graphics: None,
            reload,
            available,
            scan_active: false,
            last_scan: Instant::now(),
            last_publication: None,
            reload_frame_sample: std::env::var_os("VOXY_EDITOR_TRACE_RELOAD_FRAMES")
                .map(|_| Instant::now()),
            reload_display: None,
            frames: 0,
            trace: InputTrace {
                enabled: std::env::var_os("VOXY_EDITOR_TRACE_INPUT").is_some(),
                pending: true,
                last_outcome: None,
            },
            failed_at: None,
            recovered: false,
            smoke_deadline: smoke.then(|| Instant::now() + Duration::from_secs(15)),
            replay_viewport: None,
            error: None,
        };
        app.authoring.history = Some(SceneHistory::new(
            app.authoring_document()?,
            &app.authoring.authoring_project.registry,
            scene_limits::OBJECTS,
            64,
            scene_limits::HISTORY_BYTES,
        )?);
        Ok(app)
    }

    #[cfg(test)]
    fn from_project(path: &std::path::Path) -> Result<Self, Box<dyn std::error::Error>> {
        Self::from_project_with_registry(path, model_registry()?)
    }

    #[cfg(test)]
    fn from_project_with_registry(
        path: &std::path::Path,
        registry: ComponentRegistry,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::from_project_with_model_package(path, registry, None)
    }

    fn from_project_with_model_package(
        path: &std::path::Path,
        registry: ComponentRegistry,
        model_package: Option<Arc<voxy_assets::ResourcePackage>>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let registry = Arc::new(registry);
        let opened = project::open_for_editor(path, &registry)?;
        Self::from_open_project_with_model_package(&opened, registry, model_package)
    }

    fn from_open_project(
        opened: &project::OpenProject,
        registry: Arc<ComponentRegistry>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::from_open_project_with_model_package(opened, registry, None)
    }

    fn from_open_project_with_model_package(
        opened: &project::OpenProject,
        registry: Arc<ComponentRegistry>,
        model_package: Option<Arc<voxy_assets::ResourcePackage>>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let manifest = opened
            .descriptor
            .asset_manifest
            .to_str()
            .ok_or("manifest path must be UTF-8")?;
        let recipe = InputRecipe::Manifest(SourcePath::new(manifest)?.observation_id());
        let mut app =
            Self::create_session(&opened.root, None, recipe, false, registry, model_package)?;
        if let Err(error) =
            app.configure_scene_for_editor(&opened.root.join(&opened.descriptor.startup_scene))
        {
            app.stop_workers()?;
            return Err(error);
        }
        if std::env::var_os("VOXY_GAME_SAVE_FILE").is_some() {
            let identity = (|| -> Result<String, Box<dyn std::error::Error>> {
                let manifest = voxy_assets::FileInputs::new(&opened.root)?
                    .fingerprint(&voxy_assets::AssetId(manifest.into()), import::SOURCE_BYTES)?;
                app.project_snapshot_identity(&opened.descriptor, manifest)
            })();
            match identity {
                Ok(identity) => app.standalone_snapshot_identity = Some(identity),
                Err(error) => {
                    app.stop_workers()?;
                    return Err(error);
                }
            }
        }
        app.build.project = Some((
            opened.descriptor_path.clone(),
            opened.root.join(&opened.descriptor.startup_scene),
        ));
        Ok(app)
    }

    fn from_packaged_project(
        path: &std::path::Path,
        registry: ComponentRegistry,
        archive: Arc<voxy_assets::ResourcePackage>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let path = path.canonicalize()?;
        let root = path.parent().ok_or("package parent missing")?;
        let registry = Arc::new(registry);
        let project = voxy_player::InMemoryPackagedProject::from_package_with_scene_limit(
            archive,
            &registry,
            scene_limits::DOCUMENT_BYTES,
            true,
        )?;
        let manifest = SourcePath::new(
            project
                .descriptor
                .asset_manifest
                .to_str()
                .ok_or("manifest path must be UTF-8")?,
        )?
        .observation_id();
        let recipe = InputRecipe::Manifest(manifest.clone());
        let mut app =
            Self::create_session(root, None, recipe, false, registry, Some(project.package))?;
        app.startup_scene_rel = project
            .descriptor
            .startup_scene
            .to_str()
            .and_then(|s| SourcePath::new(s).ok());
        let setup = (|| -> Result<(), Box<dyn std::error::Error>> {
            app.install_authored_scene(
                project.document,
                Some(project.authoring),
                None,
                Some(project.loaded),
                true,
            )?;
            app.reset_authoring_history()?;
            if std::env::var_os("VOXY_GAME_SAVE_FILE").is_some() {
                let digest = project
                    .provider
                    .fingerprint(&manifest, import::SOURCE_BYTES)?;
                app.standalone_snapshot_identity =
                    Some(app.project_snapshot_identity(&project.descriptor, digest)?);
            }
            Ok(())
        })();
        if let Err(error) = setup {
            app.stop_workers()?;
            return Err(error);
        }
        Ok(app)
    }

    fn project_snapshot_identity(
        &self,
        descriptor: &voxy_assets::ProjectDescriptor,
        manifest: [u8; 32],
    ) -> Result<String, Box<dyn std::error::Error>> {
        let bytes = serde_json::to_vec(&(descriptor, manifest, self.authoring_document()?))?;
        Ok(format!(
            "voxy-standalone-v1-{}",
            blake3::hash(&bytes).to_hex()
        ))
    }

    fn window_attributes(&self, events: &ActiveEventLoop) -> winit::window::WindowAttributes {
        let attrs = Window::default_attributes()
            .with_visible(false)
            .with_window_level(
                if (self.smoke_deadline.is_some()
                    || self.replay_viewport.is_some()
                    || self.unattended_capture)
                    && std::env::var_os("VOXY_GAME_SMOKE_KEEP_VISIBLE").is_some()
                {
                    winit::window::WindowLevel::AlwaysOnTop
                } else {
                    winit::window::WindowLevel::Normal
                },
            )
            .with_title(if self.standalone {
                "Voxy Game"
            } else {
                "Voxy model viewport"
            });
        let physical = self
            .replay_viewport
            .or_else(|| self.reload_display.as_ref().map(|_| [1920, 1080]));
        if let Some([width, height]) = physical {
            // Replay and reload benchmarks use physical pixels, including pointer coordinates.
            let size = winit::dpi::PhysicalSize::new(width, height);
            attrs
                .with_inner_size(size)
                .with_min_inner_size(size)
                .with_max_inner_size(size)
                .with_resizable(false)
        } else if !self.standalone && self.smoke_deadline.is_none() {
            let desktop = events
                .primary_monitor()
                .or_else(|| events.available_monitors().next())
                .map_or(winit::dpi::LogicalSize::new(1440., 900.), |monitor| {
                    monitor.size().to_logical::<f64>(monitor.scale_factor())
                });
            let width = (desktop.width - 72.).clamp(480., 1280.);
            let height = (desktop.height - 88.).clamp(680., 800.);
            attrs
                .with_inner_size(winit::dpi::LogicalSize::new(width, height))
                .with_min_inner_size(winit::dpi::LogicalSize::new(480., 680.))
        } else {
            let height = if self.standalone { 480.0 } else { 680.0 };
            attrs
                .with_inner_size(winit::dpi::LogicalSize::new(640.0, height))
                .with_min_inner_size(winit::dpi::LogicalSize::new(480.0, height))
        }
    }

    fn initialize(&mut self, events: &ActiveEventLoop) -> Result<(), Box<dyn std::error::Error>> {
        if self.window.is_some() {
            return Ok(());
        }
        let attrs = self.window_attributes(events);
        let window = Arc::new(events.create_window(attrs)?);
        voxy_player::desktop::placement::place_hidden(&window)?;
        self.accessibility = Some(crate::accessibility_bridge::AccessibilityBridge::new(
            events,
            window.as_ref(),
        ));
        let size = window.inner_size();
        let mut host = pollster::block_on(SceneSurface::new(
            Arc::clone(&window),
            size.width,
            size.height,
        ))?;
        self.presentation.apply(&mut host)?;
        // Attribute GPU buffer acquisition separately on ordinary editor frames too.
        host.measure_surface_acquire();
        self.live_pacing = live_pacing::LivePacing::default();
        if let Some(trace) = &mut self.reload_display {
            trace.attach(&host);
        }
        if self.msaa4 {
            host.enable_msaa4()?;
        }
        let renderer = host.create_scene_renderer();
        let panel_texture = if !self.standalone
            && (self.smoke_deadline.is_none()
                || self.prefab_smoke.is_some()
                || std::env::var_os("VOXY_RETARGET_ROTATION_SMOKE").is_some())
        {
            let panels =
                panels::Panels::with_registry(self.authoring.authoring_project.registry.clone())?;
            let texture = panels.upload(&renderer, host.device(), host.queue())?;
            self.panels = Some(panels);
            Some(texture)
        } else {
            None
        };
        let budgets = (
            std::env::var("VOXY_GPU_IMAGE_BUDGET_BYTES")
                .map_or(Ok(256 * 1024 * 1024), |value| value.parse::<u64>())?,
            std::env::var("VOXY_GPU_GEOMETRY_BUDGET_BYTES")
                .map_or(Ok(256 * 1024 * 1024), |value| value.parse::<u64>())?,
        );
        self.graphics = Some(Graphics::new(
            host.adapter().clone(),
            host.device().clone(),
            host.queue().clone(),
            renderer,
            Some(host),
            panel_texture,
            budgets,
        )?);
        #[cfg(target_os = "macos")]
        if self.unattended_capture {
            window.set_cursor_hittest(false)?;
        }
        if voxy_player::desktop::placement::show(&window)? && !self.unattended_capture {
            window.focus_window();
        }
        window.request_redraw();
        self.window = Some(window);
        if self.smoke_deadline.is_some() {
            self.smoke_deadline = Some(Instant::now() + Duration::from_secs(15));
        }
        Ok(())
    }

    fn tick(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.play.simulation.is_some() && !self.play_paused {
            if let Some(gamepad) = &mut self.gamepad
                && let Err(error) = gamepad.poll(&mut self.play.player_input)
            {
                eprintln!("GAME INPUT: gamepad failed: {error}");
                self.gamepad = None;
            }
            let focus_before = self.game_ui_input.focused_owner();
            if let Some(event) = self.game_ui_input.poll_gamepad_ui(&self.play.player_input) {
                if let Some(gamepad) = &mut self.gamepad {
                    let _ = gamepad.rumble(0.15, 40);
                }
                self.activate_game_ui(event)?;
            }
            if self.game_ui_input.focused_owner() != focus_before {
                let _ = self.game_ui_input.ensure_focus_visible(&mut self.scene);
            }
        } else if let Some(gamepad) = &mut self.gamepad {
            gamepad.drain();
        }
        self.poll_model_relink();
        // Portable playback advances its immutable mixer on simulation ticks.
        // Polling the live catalog here would restart voices on every redraw.
        if self.portable.is_none() && !self.restore_audio_frozen() {
            self.poll_audio_device()?;
            if let Some(audio) = self.audio.play_mut() {
                audio.poll_reload(&self.scene)?;
            }
        }
        self.queue_retarget_draft_source();
        for asset in self.required_cpu_model_assets() {
            if self.catalog.status(&asset).is_none() {
                self.reload.insert(asset);
            }
        }
        // Apply known invalidations before accepting any ready import completion.
        self.poll_sources()?;
        self.poll_pending_model()?;
        if self.pending_model.is_some() {
            return Ok(());
        }
        let Some(imports) = &mut self.imports else {
            return Ok(());
        };
        if let Some(mut completion) = imports.try_result()? {
            if let Ok(candidate) = &completion.result
                && let Err(error) =
                    self.validate_reload_candidate(completion.ticket.asset(), candidate.value())
            {
                completion.result = completion
                    .result
                    .and_then(|candidate| Err(candidate.into_failed(error.to_string())));
            }
            self.stage_or_complete_reload(completion.ticket, completion.result)?;
        }

        self.queue_gpu_budget_retries();
        let imports = self
            .imports
            .as_mut()
            .ok_or("import worker disappeared during completion")?;
        if self.resource_checkpoint.is_none()
            && self.pending_model.is_none()
            && !imports.is_busy()
            && let Some(id) = self.reload.first().cloned()
        {
            let ticket = self.catalog.request(id.clone())?;
            match imports.submit(&ticket) {
                Ok(()) => {
                    self.reload.remove(&id);
                }
                Err(voxy_assets::ImportWorkerError::Busy) => {}
                Err(error) => return Err(error.into()),
            }
        }
        if self.pending_model.is_none() && !self.restore_play_frozen() {
            self.synchronize_gpu_residency();
        }
        self.poll_autosave();
        Ok(())
    }
}
/// Selects the stable resource opened by the native model viewport.
#[derive(Clone, Debug)]
pub enum ModelSource {
    File(std::path::PathBuf),
    Manifest {
        path: std::path::PathBuf,
        asset: AssetId,
    },
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewportMode {
    Interactive,
    Game,
    GameCheck,
    GameSmoke,
    Smoke,
    GameplaySmoke,
    Scene3DSmoke,
    LodSmoke,
    AnimationSmoke,
    PrefabSmoke,
}
/// Returns the editor's built-in codecs. Register application components and
/// collection declarations on this value before passing it to the viewport.
/// # Errors
/// Reports invalid built-in component registration.
pub fn editor_component_registry() -> Result<ComponentRegistry, voxy_scene::DocumentError> {
    model_registry()
}

/// Opt into logical runtime model bindings in a game-checkpoint registry.
/// Resource revisions and animation state remain owned by their save participants.
/// Authoring scenes continue to use their existing model descriptor projection.
/// # Errors
/// Rejects a duplicate component type or schema; does not replace an existing codec.
pub fn register_game_checkpoint_components(
    registry: &mut ComponentRegistry,
) -> Result<(), voxy_scene::DocumentError> {
    registry.register::<ModelInstance>("runtime.model-instance.v1")
}

#[cfg(test)]
mod tests;

#[cfg(test)]
use voxy_scene::SimulationLimits;
