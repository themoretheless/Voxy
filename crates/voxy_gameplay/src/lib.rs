//! Owner-side integration of named input and the existing swept character solver.
//! Authoring descriptors live in the scene; velocity/grounding are runtime-only.
//! Characters collide with active static boxes, not with each other. Physics owns
//! translations during ticks. A character may rotate; its scale and ancestor
//! rotation/scale must be identity. Static boxes support affine transforms.

mod accessibility;
mod angular_sweep;
mod audio_assets;
mod audio_runtime;
mod audio_scene;
mod axis_rotation;
mod behaviors;
mod body_bindings;
mod body_checkpoint;
mod body_ownership;
mod character_checkpoint;
mod character_physics;
mod character_world;
mod convex;
mod error;
mod extension_sandbox;
mod extension_wasm;
mod extensions;
mod follow_camera;
mod foot_contact;
pub mod foot_placement;
mod gameplay_checkpoint;
mod input_checkpoint;
mod joints;
mod kinematic;
mod liquid_body;
mod liquid_runtime;
mod liquid_source;
mod localization;
mod navigation;
mod physics_2d;
mod physics_3d;
mod point_loads;
mod rigid_frame;
mod scene_2d;
mod scene_resources;
pub use scene_resources::{
    SceneClips, SceneFonts, load_clip, load_scene_clips, load_scene_clips_with, load_scene_fonts,
    load_scene_liquid, scene_font_ids,
};
mod scene_streaming;
mod scene_switch;
mod scene_voxels;
mod staged_tick;
mod support;
mod ui_actions;
mod ui_input_hints;
mod ui_layout;
mod ui_runtime;
mod ui_scene;
mod ui_scrollbar;
mod ui_text;

pub use audio_assets::{
    AudioImportConfig, AudioImportSettings, decode_audio_observed, decode_wav_observed,
    import_audio_asset, import_audio_cached, import_audio_with_inputs, import_wav_asset,
    import_wav_cached, import_wav_with_inputs, synchronize_audio_assets,
    synchronize_audio_assets_at,
};
pub use audio_runtime::{SceneAudioCheckpoint, SceneAudioCheckpointLimits, SceneAudioRuntime};
pub use audio_scene::microphone::*;
pub use audio_scene::sample_provider::*;
pub use audio_scene::{
    AUDIO_CONE_DEFAULT_INNER_DEGREES, AUDIO_CONE_DEFAULT_OUTER_DEGREES,
    AUDIO_CONE_DEFAULT_OUTER_GAIN, AUDIO_HRTF_MAX_AZIMUTH_DEGREES, AUDIO_HRTF_MAX_DIRECTIONS,
    AUDIO_HRTF_MAX_ELEVATION_DEGREES, AUDIO_LOWPASS_CUTOFF_CURVE_MAX_ANCHORS,
    AUDIO_MIXER_MAX_DUCK_SECONDS, AUDIO_MIXER_MAX_DUCKS, AUDIO_MIXER_MAX_GROUP_DEPTH,
    AUDIO_MIXER_MAX_GROUPS, AUDIO_MIXER_MAX_NAME_LEN, AUDIO_MIXER_MAX_SNAPSHOT_GROUP_GAINS,
    AUDIO_MIXER_MAX_SNAPSHOTS, AUDIO_MIXER_MAX_TRANSITION_SECONDS,
    AUDIO_RANDOM_CONTAINER_MAX_ASSET_BYTES, AUDIO_RANDOM_CONTAINER_MAX_ASSETS,
    AUDIO_REVERB_MAX_ABSORPTION, AUDIO_REVERB_MAX_FALLOFF_M, AUDIO_REVERB_MAX_ROOM_M,
    AUDIO_REVERB_MIN_ABSORPTION, AUDIO_REVERB_MIN_ROOM_M, AUDIO_ROLLOFF_CUSTOM_CURVE_MAX_ANCHORS,
    AUDIO_SOURCE_DOPPLER_LEVEL_MAX, AUDIO_SOURCE_DOPPLER_LEVEL_MIN, AUDIO_SOURCE_PAN_STEREO_MAX,
    AUDIO_SOURCE_PAN_STEREO_MIN, AUDIO_SOURCE_PITCH_MAX, AUDIO_SOURCE_PITCH_MIN,
    AUDIO_SOURCE_PRIORITY_DEFAULT, AUDIO_SOURCE_PRIORITY_MAX, AUDIO_SOURCE_ROLLOFF_FACTOR_MAX,
    AUDIO_SOURCE_ROLLOFF_FACTOR_MIN, AUDIO_SOURCE_SPATIAL_BLEND_MAX,
    AUDIO_SOURCE_SPATIAL_BLEND_MIN, AUDIO_SOURCE_SPREAD_MAX, AUDIO_SOURCE_SPREAD_MIN, AudioBus,
    AudioChorusFilter, AudioCone, AudioDistortionFilter, AudioEchoFilter, AudioHighPassFilter,
    AudioHrtfCue, AudioHrtfProfileElement, AudioListener, AudioListenerSnapshot,
    AudioLowPassFilter, AudioMixerDuckElement, AudioMixerDuckSnapshot, AudioMixerGroupElement,
    AudioMixerGroupSnapshot, AudioMixerSnapshotDefinition, AudioMixerSnapshotElement,
    AudioMixerSnapshotSelection, AudioMixerSnapshotSelector, AudioRandomContainerElement,
    AudioRandomPlaybackMode, AudioRange, AudioReverb, AudioReverbFilter, AudioReverbPreset,
    AudioRolloffMode, AudioSource, AudioSourceSnapshot, AudioVelocityUpdateMode,
    EXTERNAL_VOXEL_CACHE_ENTRIES, ExternalVoxelCacheStats, ExternalVoxelOcclusionCache,
    HrtfDirection, HrtfDirectionBlend, PinnaCue, SceneAudioSnapshot,
    VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL, VOXEL_OCCLUSION_MAX_STEPS, VOXEL_SNAPSHOT_CACHE_ENTRIES,
    VoxelSnapshotCacheStats, atmospheric_speed_of_sound_m_s, blend_hrtf_raw_taps, blend_hrtf_taps,
    compute_doppler_pitch_shift, extract_scene_audio, extract_scene_audio_with_voxel_world,
    extract_scene_audio_with_voxel_world_cached, head_shadow_strength_for_azimuth,
    hrtf_angular_distance_degrees, inverse_distance_windowed_attenuation,
    rolloff_custom_curve_valid, select_hrtf_direction, select_hrtf_direction_blend,
    source_azimuth_radians, source_head_shadow_strength, source_hrtf_cue,
    source_hrtf_direction_degrees, source_itd_seconds, source_pinna_cue, source_pinna_cutoff_hz,
    valid_container_asset_key, voxel_snapshot_cache_stats, voxel_world_occlusion_gain,
};
pub use behaviors::{
    AngularMotion, AngularMotionBatch, AngularMotionCheckpoint, GameplayFixedError,
    bind_authored_behaviors, gameplay_schedule, validate_behavior_descriptors,
};
pub use camera_shake::CameraShake;
pub use character_checkpoint::{CharacterCheckpointError, CharacterPhysicsCheckpoint};
pub use character_physics::{
    AppliedCharacterMotion, AppliedCharacterTrajectoryMotion, CharacterCertifiedFadeMotion,
    CharacterMotion, CharacterPhysics, CharacterRigidTrajectoryMotion, CharacterTrajectoryMotion,
    CharacterTranslationTrace, MAX_CHARACTER_TRAJECTORY_SPANS, rigid_source_coordinate_axis,
};
pub(crate) use character_world::{
    RuntimeBody, StaticBox, StaticWorld, affine_box, center_of, precise_center, static_world,
    validate_body, validate_extents, validate_static_collider,
};
pub use decal_3d::{
    Decal3D, MAX_DECAL_TEXTURE_DIMENSION, MAX_DECAL_TEXTURE_KEY_BYTES,
    MAX_DECAL_TEXTURE_PIXEL_BYTES, MAX_DECAL_TEXTURE_SOURCE_BYTES, MAX_DECAL_TEXTURES, SceneDecals,
    SceneDecalsCheckpoint, TriggerDecal3D, checkpoint_identity_bindings,
    extend_checkpoint_bindings, extend_checkpoint_identity_bindings,
};
pub use dynamics::{SceneDynamics, synchronize_rigid_bodies};
pub use error::GameplayError;
pub use extension_sandbox::{ProcessSandbox, ProcessSandboxConfig};
pub use extension_wasm::{
    MAX_WASM_BYTES, MAX_WASM_CODE_BYTES, MAX_WASM_EXPORTS, MAX_WASM_FUNCTIONS, MAX_WASM_GLOBALS,
    MAX_WASM_MEMORY_PAGES, WasmExtension, WasmExtensionAdapter, WasmExtensionConfig, WasmFrame,
    WasmModuleSummary, validate_wasm_module,
};
pub use extensions::{
    EXTENSION_API_VERSION, Extension, ExtensionCommand, ExtensionContext, ExtensionDiagnostic,
    ExtensionError, ExtensionHost, ExtensionManifest, ExtensionStatus, validate_manifest,
};
pub use follow_camera::{
    ActiveCamera, FollowCamera, FollowSmoother, FollowSmootherCheckpoint, SecondaryCamera,
};
pub use foot_contact::{
    FootContactCandidate, FootContactCheckpoint, FootContactCheckpointError, FootContactInput,
    FootContactSettings, FootContactState, FootContactStatus, FootPivotTransfer,
    elastic_support_rebound_velocity,
};
pub use foot_placement::{
    FootBinding, FootContactKey, FootOrientation, FootPivotKey, FootRuntime, FootSupportGeometry,
    ModelFootPlacement, SourceContactInterval,
};
pub use gameplay_checkpoint::{
    GameplayCheckpoint, GameplayCheckpointError, GameplayCheckpointLimits,
    PreparedGameplayCheckpoint,
};
pub use input_checkpoint::{
    InputCheckpointCodecError, decode_input_checkpoint, encode_input_checkpoint,
};
pub use joints::{
    PhysicsJoint, PhysicsJointKind, collect_physics_joints, solve_distance_spring_position,
    step_physics_joints, step_scene_physics_joints, validate_physics_joints,
};
pub use kinematic::{
    KinematicBody, KinematicRotation, PlatformMotion, step_kinematic_bodies,
    step_kinematic_bodies_with_dynamics,
};
pub use liquid_body::{LiquidBody, LiquidMassDistribution, LiquidMassPart};
pub use liquid_runtime::{
    SceneLiquidCheckpoint, SceneLiquidCheckpointLimits, SceneLiquidRuntime, SceneLiquidStep,
    SceneLiquidWireLimits, SceneSupportReactions, SceneSupportedLiquidStep,
};
pub use liquid_source::{LiquidPulse, LiquidSource};
pub use navigation::{
    DEFAULT_NAV_AGENT_AVOIDANCE_STRENGTH, DEFAULT_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
    DEFAULT_NAV_AGENT_NEIGHBOR_DISTANCE, DEFAULT_NAV_AREA_COST, DEFAULT_NAV_GROUP_TILE_SIZE,
    DEFAULT_NAV_GROUP_VOXEL_SIZE, GridPathQuery, MAX_DYNAMIC_ROUTES, MAX_NAV_AGENT_ACCELERATION,
    MAX_NAV_AGENT_ANGULAR_SPEED, MAX_NAV_AGENT_AVOIDANCE_PRIORITY, MAX_NAV_AGENT_AVOIDANCE_RADIUS,
    MAX_NAV_AGENT_AVOIDANCE_STRENGTH, MAX_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
    MAX_NAV_AGENT_NEIGHBOR_DISTANCE, MAX_NAV_AGENT_SPEED, MAX_NAV_AGENT_STOPPING_DISTANCE,
    MAX_NAV_AGENTS, MAX_NAV_AREA_COST, MAX_NAV_AREAS, MAX_NAV_GROUP_CLIMB_HEIGHT,
    MAX_NAV_GROUP_HEIGHT, MAX_NAV_GROUP_JOB_WORKERS, MAX_NAV_GROUP_LEDGE_DROP_HEIGHT,
    MAX_NAV_GROUP_MAX_JUMP_ACROSS_DISTANCE, MAX_NAV_GROUP_NAME_LEN, MAX_NAV_GROUP_RADIUS,
    MAX_NAV_GROUP_REGION_AREA, MAX_NAV_GROUP_SLOPE_DEGREES, MAX_NAV_GROUP_TILE_SIZE,
    MAX_NAV_GROUP_VOXEL_SIZE, MAX_NAV_GROUPS, MAX_NAV_LINK_WIDTH, MAX_NAV_OBSTACLE_EXTENT,
    MAX_NAV_OBSTACLES, MAX_NAV_QUERY_EXPANSIONS, MIN_NAV_AGENT_AVOIDANCE_RADIUS,
    MIN_NAV_AGENT_AVOIDANCE_STRENGTH, MIN_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
    MIN_NAV_AGENT_NEIGHBOR_DISTANCE, MIN_NAV_AGENT_SPEED, MIN_NAV_AREA_COST, MIN_NAV_GROUP_HEIGHT,
    MIN_NAV_GROUP_LEDGE_DROP_HEIGHT, MIN_NAV_GROUP_MAX_JUMP_ACROSS_DISTANCE,
    MIN_NAV_GROUP_REGION_AREA, MIN_NAV_GROUP_SLOPE_DEGREES, MIN_NAV_GROUP_TILE_SIZE,
    MIN_NAV_GROUP_VOXEL_SIZE, MIN_NAV_LINK_WIDTH, NavAgentElement, NavAreaElement,
    NavAvoidanceMode, NavBoundsElement, NavClosestEdge, NavGroupElement, NavLinkElement,
    NavMeshBakeElement, NavMeshBakeMetadata, NavMeshBakeSettings, NavMeshLinkElement,
    NavObstacleElement, NavPathQuery, NavPathStatus, NavPolygonElement, NavRaycastHit, NavSample,
    NavigationFingerprint, NavigationFollower, NavigationRefresh, NavigationRefreshState,
    NavigationRouteUpdate, NavigationRuntime, NavigationRuntimeError, NavigationRuntimeStatus,
    NpcDestination, NpcNavMeshDestination, NpcRoute, SceneNavMesh, SceneNavigationError,
    SceneNavigationGrid, SceneNavigationSettings, prepare_npc_routes,
    prepare_npc_routes_with_resolver, step_navigation_followers, validate_navigation_metadata,
};
pub use particles_3d::{
    MAX_COLLISION_EVENTS, MAX_EXTERNAL_FORCE_VOLUMES, MAX_PARTICLE_LIGHTS,
    MAX_PARTICLE_MESH_RENDERERS, MAX_PARTICLE_MESH_TRIANGLES, MAX_PARTICLE_MESH_VERTEX_LENGTH,
    MAX_PARTICLE_MESH_VERTICES, MAX_PARTICLE_RENDERERS, MAX_PARTICLE_TEXTURE_FRAMES_PER_SECOND,
    MAX_PARTICLE_TEXTURE_KEY_BYTES, MAX_PARTICLE_TEXTURE_TILES, MAX_STRETCHED_BILLBOARD_LENGTH,
    MAX_TRIGGER_EVENTS, MIN_PARTICLE_MESH_TRIANGLE_AREA, MIN_PARTICLE_MESH_VERTICES,
    MIN_PARTICLE_TEXTURE_FRAMES_PER_SECOND, Particle3D, ParticleBurst3D, ParticleCollisionEvent3D,
    ParticleCurve3D, ParticleCurveKey3D, ParticleCustomData3D, ParticleEmitParams3D,
    ParticleEmitter3D, ParticleExternalForceElement, ParticleFieldShape3D, ParticleGradient3D,
    ParticleGradientKey3D, ParticleLight3D, ParticleMesh3D, ParticleMeshRenderer3D,
    ParticleModule3D, ParticleModuleSpace3D, ParticlePlayState, ParticleRenderMode3D,
    ParticleRenderQuad, ParticleRenderer3D, ParticleShape3D, ParticleSimulationSpace3D,
    ParticleSortItem, ParticleSortMode3D, ParticleSubEmitter3D, ParticleSystem,
    ParticleTextureSheet3D, ParticleTrail3D, ParticleTrailQuad3D, ParticleTrailStrip3D,
    ParticleTrailTexture3D, ParticleTrailTextureMode, ParticleTrailVertex3D,
    ParticleTriggerEvent3D, ParticleTriggerKind3D, WORLD_COLLISION_QUERY_BUDGET,
    particle_render_color, particle_render_quad, particle_trail_strip_quads,
    project_particle_point, sort_particle_items, sort_particles, validate_particle_external_forces,
    validate_particle_mesh_renderers, validate_particle_renderers,
};
pub use physics_2d::{
    BoxTrigger2D, Cast2dHit, MAX_TRIGGER_PAIRS_2D, MAX_TRIGGERS_2D, Overlap2dHit, Ray2dTarget,
    Raycast2dHit, RigidBody2D, Scene2dBodyCheckpoint, Scene2dPhysics, Scene2dPhysicsCheckpoint,
    Scene2dTriggerCheckpoint, Scene2dTriggerTracker, StaticBody2D, body_transform_2d,
    body_transform_2d_oriented, validate_box_triggers_2d,
};
pub use physics_3d::cross::{OverlapHit, RaycastHit, RaycastTarget};
pub use physics_3d::{
    CompositeCollider3D, CompositePart3D, CompositePartShape3D, MAX_RIGID_DAMPING_3D,
    MAX_RIGID_GRAVITY_SCALE_3D, MIN_RIGID_GRAVITY_SCALE_3D, RigidBody3D, RigidCapsule3D,
    RigidComposite3D, RigidDamping3D, RigidGravityScale3D, RigidSphere3D, Scene3dBodyCheckpoint,
    Scene3dCapsuleCheckpoint, Scene3dPhysics, Scene3dPhysicsCheckpoint, Scene3dSphereCheckpoint,
    StaticBody3D, StaticCapsule3D, StaticSphere3D, TriangleMesh3D, body_transform_3d,
};
pub use point_loads::{RigidPointForce, RigidPointLoads};
pub use rigid_frame::{PreparedRigidPose, RigidBodyFrame, RigidPoseEdit, publish_rigid_poses};
pub use scene_2d::{
    Scene2dAnimation, Scene2dAnimationCheckpoint, Scene2dOptions, Scene2dSnapshot, Sprite2D,
    SpriteAnimation2D, SpriteFrame2D, SpriteQuad, Tile2D, TileMap2D, extract_scene_2d,
    sprite_transform_2d,
};
pub use scene_streaming::{
    MAX_STREAM_DISTANCE, MAX_STREAM_GROUPS, MAX_STREAM_ZONES, SceneStreamViewer, SceneStreamZone,
};
pub use scene_switch::{SCENE_SWITCH_ACTION, SceneGroup, SceneSwitch};
pub use scene_voxels::{SceneVoxels, VOXEL_EDIT_ACTION, VoxelCell, VoxelEdit, VoxelEditResult};
pub use staged_tick::{AcceptedCharacterPose, CharacterTickError, CharacterTickPreview};
pub use support::{
    AngularBoxHit, BoxSweepHit, RayHit, RayQuery, SceneQueries, SupportAnchor,
    SupportAnchorCheckpoint, SupportContact, SupportProbe, SupportQueryBudget, SupportWorld,
    slope_traction_acceleration_scale,
};
pub use voxy_audio::ReverbSettings;
mod camera_shake;
mod decal_3d;
mod dynamics;
mod particles_3d;
mod triggers;
pub use localization::{
    AUDIO_LOCALIZED_CLIP_SCHEMA, AudioLocalizedClip, LOCALIZATION_ASSET_TABLE_SCHEMA,
    LOCALIZATION_LOCALE_SCHEMA, LOCALIZATION_TABLE_SCHEMA, LocalizationAssetEntry,
    LocalizationAssetTable, LocalizationChange, LocalizationEntry, LocalizationLocale,
    LocalizationTable, MAX_LOCALIZATION_ARGUMENT_KEY_BYTES, MAX_LOCALIZATION_ARGUMENT_VALUE_BYTES,
    MAX_LOCALIZATION_ARGUMENTS, MAX_LOCALIZATION_ASSET_KEY_BYTES,
    MAX_LOCALIZATION_DATE_PATTERN_BYTES, MAX_LOCALIZATION_DROPDOWN_OPTIONS,
    MAX_LOCALIZATION_ENTRIES, MAX_LOCALIZATION_FALLBACK_LOCALES, MAX_LOCALIZATION_FORMAT_DEPTH,
    MAX_LOCALIZATION_FORMATTED_BYTES, MAX_LOCALIZATION_KEY_BYTES, MAX_LOCALIZATION_LOCALE_BYTES,
    MAX_LOCALIZATION_LOCALE_CHAIN, MAX_LOCALIZATION_LOCALES, MAX_LOCALIZATION_TABLE_NAME_BYTES,
    MAX_LOCALIZATION_TABLE_TEXT_BYTES, MAX_LOCALIZATION_TEXT_BYTES, MAX_LOCALIZATION_TRANSLATIONS,
    PluralCategory, UI_LOCALIZED_DROPDOWN_OPTIONS_SCHEMA, UI_LOCALIZED_FONT_SCHEMA,
    UI_LOCALIZED_IMAGE_SCHEMA, UI_LOCALIZED_INPUT_HINTS_SCHEMA, UI_LOCALIZED_TEXT_SCHEMA,
    UI_LOCALIZED_TOOLTIP_SCHEMA, UiLocalizedDropdownOptions, UiLocalizedFont, UiLocalizedImage,
    UiLocalizedInputHints, UiLocalizedText, UiLocalizedTooltip, cardinal_plural_category,
    default_currency_code, format_localized_text, format_localized_text_for_locale,
    match_scene_locale, ordinal_plural_category, pseudo_localize_text,
    resolve_scene_localized_asset, scene_locale_chain, switch_loaded_scene_locale_for_tag,
    switch_loaded_scene_locale_for_tag_event, switch_scene_locale, switch_scene_locale_event,
    switch_scene_locale_for_tag, switch_scene_locale_for_tag_event, validate_localization_metadata,
};
pub use triggers::{
    BoxTrigger, MAX_PAIRS as MAX_TRIGGER_PAIRS, TriggerEvent, TriggerPhase, TriggerTracker,
};
pub use ui_actions::{
    UiActionCheckpoint, UiActionCheckpointLimits, UiActionCheckpointRegistry, UiActionHandler,
    UiActionHandlers, UiActionRestoreContext, UiActionSetup, UiActionState,
};
pub use ui_input_hints::{UiHintSource, UiInputHints};
pub use ui_layout::{
    UiLayoutAlign, UiLayoutChild, UiLayoutDirection, UiLayoutGroup, UiLayoutJustify,
};
pub use ui_runtime::video::{
    MAX_VIDEO_AUDIO_TRACKS, MAX_VIDEO_EVENTS, MAX_VIDEO_FPS, MAX_VIDEO_FRAME_KEY_BYTES,
    MAX_VIDEO_FRAMES, MAX_VIDEO_NAME_BYTES, MAX_VIDEO_PLAYBACK_SPEED, MAX_VIDEO_PLAYERS,
    MAX_VIDEO_SHEET_AXIS, MAX_VIDEO_SOURCE_DIMENSION, MAX_VIDEO_VOLUME, MIN_VIDEO_FPS,
    MIN_VIDEO_PLAYBACK_SPEED, MIN_VIDEO_SOURCE_DIMENSION, MIN_VIDEO_VOLUME, SceneVideoRuntime,
    SceneVideoRuntimeCheckpoint, VIDEO_CHECKPOINT_VERSION, VIDEO_PLAYER_SCHEMA, VideoAspectRatio,
    VideoAudioOutputMode, VideoEventKind, VideoPlaybackStatus, VideoPlayerElement,
    VideoPlayerEvent, VideoPlayerState, VideoRenderMode, VideoSpriteSheet, VideoTimeReference,
    VideoTimeUpdateMode, validate_video_player_descriptors,
};
pub use ui_runtime::{
    FocusDirection, MultilineCaretRects, SceneUiCheckpoint, SceneUiRuntime,
    SceneUiSnapshotCheckpoint, TextCaretLayout, TextCaretLine, UiActionEvent, UiControlEvent,
};
pub use ui_runtime::{TextCursorMove, UiTextEvent};
pub use ui_scene::canvas_group::{MAX_UI_CANVAS_GROUPS, UI_CANVAS_GROUP_SCHEMA};
pub use ui_scene::{
    DEFAULT_UI_ASPECT_RATIO, DEFAULT_UI_TEXT_BEST_FIT_MAX_SIZE, DEFAULT_UI_TEXT_BEST_FIT_MIN_SIZE,
    DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR, DEFAULT_UI_TEXT_OVERFLOW_MAX_LINES,
    MAX_UI_ASPECT_FIT_EXTENT, MAX_UI_ASPECT_RATIO, MAX_UI_IMAGE_ASPECT_RATIO, MAX_UI_IMAGE_BORDER,
    MAX_UI_IMAGE_PATCHES, MAX_UI_IMAGE_SOURCE_DIMENSION, MAX_UI_IMAGE_TEXTURE_KEY_BYTES,
    MAX_UI_IMAGE_TILE, MAX_UI_SPRITE_NAME_BYTES, MAX_UI_SPRITE_PIXELS_PER_UNIT, MAX_UI_SPRITES,
    MAX_UI_TEXT_BEST_FIT_SIZE, MAX_UI_TEXT_CHARACTER_SPACING, MAX_UI_TEXT_INPUT_CHARACTER_LIMIT,
    MAX_UI_TEXT_LINE_SPACING, MAX_UI_TEXT_OUTLINE_DISTANCE, MAX_UI_TEXT_OVERFLOW_MAX_LINES,
    MAX_UI_TEXT_SHADOW_OFFSET, MAX_UI_TEXT_WORD_SPACING, MIN_UI_ASPECT_RATIO,
    MIN_UI_IMAGE_ASPECT_RATIO, MIN_UI_IMAGE_TILE, MIN_UI_TEXT_BEST_FIT_SIZE,
    MIN_UI_TEXT_CHARACTER_SPACING, MIN_UI_TEXT_LINE_SPACING, MIN_UI_TEXT_OUTLINE_DISTANCE,
    MIN_UI_TEXT_OVERFLOW_MAX_LINES, MIN_UI_TEXT_WORD_SPACING, ParsedUiRichText,
    SceneUiLocalizedExtras, SceneUiSnapshot, UI_ASPECT_RATIO_FITTER_SCHEMA,
    UI_BUTTON_TRANSITION_SCHEMA, UI_IMAGE_SCHEMA, UI_RICH_TEXT_BOLD_OFFSET,
    UI_RICH_TEXT_ITALIC_SLANT, UI_RICH_TEXT_MAX_THICKNESS, UI_RICH_TEXT_MIN_THICKNESS,
    UI_RICH_TEXT_MIN_UNDERLINE_OFFSET, UI_RICH_TEXT_SCHEMA, UI_RICH_TEXT_THICKNESS_RATIO,
    UI_RICH_TEXT_UNDERLINE_RATIO, UI_SCROLL_DEFAULT_DECELERATION_RATE, UI_SCROLL_MAX_OVERSCROLL,
    UI_SPRITE_IMAGE_SCHEMA, UI_SPRITE_SCHEMA, UI_SPRITE_TRANSITION_SCHEMA, UI_TEXT_BEST_FIT_SCHEMA,
    UI_TEXT_ELLIPSIS, UI_TEXT_INPUT_PASSWORD_MASK, UI_TEXT_OUTLINE_DIRECTIONS,
    UI_TEXT_OUTLINE_SCHEMA, UI_TEXT_OVERFLOW_SCHEMA, UI_TEXT_SHADOW_SCHEMA, UI_TEXT_SPACING_SCHEMA,
    UiAccessibility, UiAccessibilityNode, UiAspectMode, UiAspectRatioFitter, UiButtonTransition,
    UiButtonVisualState, UiCanvasGroup, UiCaretOverlay, UiControl, UiControlDirection,
    UiControlKind, UiDropdown, UiDropdownOption, UiElement, UiElementSnapshot, UiImage,
    UiImageAspectFit, UiImageFillMethod, UiImageMode, UiImagePatch, UiRichText,
    UiRichTextDecoration, UiRichTextDecorationKind, UiRichTextSpan, UiRichTextStyle, UiRole,
    UiScroll, UiSpriteElement, UiSpriteImage, UiSpriteTransition, UiTabPage, UiText, UiTextAlign,
    UiTextAlignment, UiTextBestFit, UiTextEffectPass, UiTextInput, UiTextInputContentType,
    UiTextInputLineType, UiTextOutline, UiTextOverflow, UiTextScale, UiTextShadow, UiTextSpacing,
    UiTextVAlign, UiTooltip, UiTooltipView, append_focus_ring, control_overlay_rects,
    element_overlay_rects, extract_scene_ui, extract_scene_ui_with_localization, hud_focus_rects,
    parse_ui_rich_text, resolve_all_scene_ui_localized_font_keys,
    resolve_all_scene_ui_localized_image_keys, rich_text_spans_valid, rich_text_tag_len,
    rich_text_valid, ui_image_patches, ui_rich_text_italic_shift, ui_rich_text_thickness,
    ui_rich_text_underline_offset,
};
pub use ui_scrollbar::{scrollbar_input_rects, scrollbar_rects};
pub use ui_text::{
    PreparedUiText, decode_ui_font_observed, prepare_ui_text, prepare_ui_text_at_cursor,
    prepare_ui_text_with_fallbacks,
};

use glam::Vec3;
use serde::{Deserialize, Serialize};
use voxy_input::{Binding, Control, InputMap};
use voxy_scene::{ComponentRegistry, DocumentError, SceneGraph, SceneGraphError};

/// Symmetric collision filtering. A pair interacts only when each mask
/// accepts at least one bit of the other participant's membership.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CollisionLayers {
    pub membership: u32,
    pub mask: u32,
}

impl Default for CollisionLayers {
    fn default() -> Self {
        Self {
            membership: 1,
            mask: u32::MAX,
        }
    }
}

impl CollisionLayers {
    #[must_use]
    pub const fn interacts(self, other: Self) -> bool {
        self.mask & other.membership != 0 && other.mask & self.membership != 0
    }

    pub(crate) fn on(scene: &SceneGraph, owner: voxy_scene::NodeId) -> Self {
        scene
            .component::<Self>(owner)
            .ok()
            .flatten()
            .copied()
            .unwrap_or_default()
    }
}

/// Validated fixed-tick ownership order shared by the editor and headless game.
/// Synchronization observes behavior edits before physics owns translation writes.
/// Execution remains serial; the scoped runner enforces scene access only.
/// # Errors
/// Returns a validation error if the built-in phase specification is invalid.
pub fn character_schedule() -> Result<&'static voxy_scene::SchedulePlan, voxy_scene::ScheduleError>
{
    static PLAN: std::sync::OnceLock<Result<voxy_scene::SchedulePlan, voxy_scene::ScheduleError>> =
        std::sync::OnceLock::new();
    PLAN.get_or_init(|| {
        use voxy_scene::{SystemAccess, SystemSpec};
        voxy_scene::SchedulePlan::build(
            &[
                SystemSpec {
                    name: "character.synchronize".into(),
                    phase: 0,
                    after: vec![],
                    access: vec![
                        SystemAccess {
                            resource: "scene".into(),
                            write: false,
                        },
                        SystemAccess {
                            resource: "character.physics".into(),
                            write: true,
                        },
                    ],
                },
                SystemSpec {
                    name: "character.step".into(),
                    phase: 1,
                    after: vec!["character.synchronize".into()],
                    access: vec![
                        SystemAccess {
                            resource: "scene".into(),
                            write: true,
                        },
                        SystemAccess {
                            resource: "character.physics".into(),
                            write: true,
                        },
                        SystemAccess {
                            resource: "player.input".into(),
                            write: true,
                        },
                    ],
                },
            ],
            2,
        )
    })
    .as_ref()
    .map_err(Clone::clone)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterBody {
    pub half_extents: [f32; 3],
    pub speed: f64,
    pub gravity: f64,
    pub jump_speed: f64,
}
impl Default for CharacterBody {
    fn default() -> Self {
        Self {
            half_extents: [0.05; 3],
            speed: 0.6,
            gravity: -2.4,
            jump_speed: 0.9,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoxCollider {
    pub half_extents: [f32; 3],
}
impl Default for BoxCollider {
    fn default() -> Self {
        Self {
            half_extents: [0.05; 3],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhysicsError {
    Scene(SceneGraphError),
    Capacity,
    InvalidBody,
    UnsupportedTransform,
    UnsupportedDynamicParent,
    InitialOverlap,
    CoordinateRange,
    InvalidStep,
    InvalidMotion,
    SweepBudget,
    ContactWitness,
    Solver,
    UnknownSystem,
    AccessDenied,
}
impl From<SceneGraphError> for PhysicsError {
    fn from(error: SceneGraphError) -> Self {
        Self::Scene(error)
    }
}
impl std::fmt::Display for PhysicsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "scene physics error: {self:?}")
    }
}
impl std::error::Error for PhysicsError {}

/// Registers the follow descriptor and remaps prefab-local target identities.
/// # Errors
/// Rejects duplicate schema names or component types.
pub fn register_follow_camera(registry: &mut ComponentRegistry) -> Result<(), DocumentError> {
    registry.register::<ActiveCamera>("game.active-camera.v1")?;
    registry.register::<SecondaryCamera>("game.secondary-camera.v1")?;
    registry.register_with_reference_remap::<FollowCamera>(
        "game.follow-camera.v1",
        |camera| vec![camera.target.clone()],
        |camera, ids| {
            if let Some(target) = ids.get(&camera.target) {
                camera.target = target.clone();
            }
        },
    )
}

/// Registers the `PhysicsJoint` descriptor and remaps prefab-local target identities.
/// # Errors
/// Rejects duplicate schema names or component types.
pub fn register_physics_joint(registry: &mut ComponentRegistry) -> Result<(), DocumentError> {
    registry.register_with_reference_remap::<PhysicsJoint>(
        "game.physics-joint.v1",
        |joint| vec![joint.target.clone()],
        |joint, ids| {
            if let Some(target) = ids.get(&joint.target) {
                joint.target = target.clone();
            }
        },
    )
}

/// Validate joint targets before staging all NPC routes from the same scene.
/// # Errors
/// Rejects invalid links, failed path searches and exhausted query budgets.
pub fn validate_and_prepare_routes(loaded: &mut voxy_scene::LoadedScene) -> Result<(), String> {
    validate_physics_joints(&loaded.graph, |id| loaded.resolve(id))?;
    let mut budget = SupportQueryBudget::new(65_536).map_err(|e| e.to_string())?;
    let routes =
        prepare_npc_routes_with_resolver(&loaded.graph, 128, &mut budget, |id| loaded.resolve(id))
            .map_err(|e| e.to_string())?;
    for (owner, route) in routes {
        loaded
            .graph
            .insert_component(owner, route)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Register route planning, navmesh authoring, serialized NPC progress and contact triggers.
/// # Errors
/// Returns an error if a name or component type already has a codec.
pub fn register_routes_and_triggers(registry: &mut ComponentRegistry) -> Result<(), DocumentError> {
    registry.register::<NpcRoute>("game.npc-route.v1")?;
    registry.register::<NpcDestination>("game.npc-destination.v1")?;
    registry.register::<NavPolygonElement>("game.nav-polygon.v1")?;
    registry.register_with_reference_remap::<NavMeshLinkElement>(
        "game.nav-mesh-link.v1",
        |link| vec![link.from.clone(), link.to.clone()],
        |link, ids| {
            if let Some(from) = ids.get(&link.from) {
                link.from = from.clone();
            }
            if let Some(to) = ids.get(&link.to) {
                link.to = to.clone();
            }
        },
    )?;
    registry.register::<NpcNavMeshDestination>("game.npc-nav-mesh-destination.v1")?;
    registry.register::<NavMeshBakeElement>("game.nav-mesh-bake.v1")?;
    registry.register::<NavGroupElement>("game.nav-group.v1")?;
    registry.register::<NavBoundsElement>("game.nav-bounds.v1")?;
    registry.register::<NavAreaElement>("game.nav-area.v1")?;
    registry.register::<NavObstacleElement>("game.nav-obstacle.v1")?;
    registry.register::<NavAgentElement>("game.nav-agent.v1")?;
    registry.register::<BoxTrigger>("game.box-trigger.v1")?;
    registry.register::<BoxTrigger2D>("game.box-trigger-2d.v1")?;
    Ok(())
}

/// Register scene switches, audio and labeled panels for interactive games.
/// # Errors
/// Reports a conflicting type or component name.
pub fn register_scene_presentation(registry: &mut ComponentRegistry) -> Result<(), DocumentError> {
    registry.register::<SceneGroup>("game.group.v1")?;
    registry.register::<SceneSwitch>("game.switch.v1")?;
    registry.register::<SceneStreamViewer>("game.scene-stream-viewer.v1")?;
    registry.register::<SceneStreamZone>("game.scene-stream-zone.v1")?;
    registry.register::<AudioBus>("game.audio-bus.v1")?;
    registry.register::<AudioListener>("game.audio-listener.v1")?;
    registry.register::<AudioHrtfProfileElement>("game.audio-hrtf-profile.v1")?;
    registry.register::<AudioSource>("game.audio-source.v1")?;
    registry.register::<AudioCone>("game.audio-cone.v1")?;
    registry.register::<AudioReverb>("game.audio-reverb.v1")?;
    registry.register::<AudioRange>("game.audio-range.v1")?;
    registry.register::<AudioRandomContainerElement>("game.audio-random-container.v1")?;
    registry.register::<AudioSampleProviderElement>("game.audio-sample-provider.v1")?;
    registry.register::<AudioMicrophoneElement>("game.audio-microphone.v1")?;
    registry.register::<AudioLocalizedClip>("game.audio-localized-clip.v1")?;
    registry.register::<AudioMixerGroupElement>("game.audio-mixer-group.v1")?;
    registry.register::<AudioMixerSnapshotElement>("game.audio-mixer-snapshot.v1")?;
    registry.register::<AudioMixerSnapshotSelector>("game.audio-mixer-snapshot-selector.v1")?;
    registry.register::<AudioMixerDuckElement>("game.audio-mixer-duck.v1")?;
    registry.register::<AudioLowPassFilter>("game.audio-lowpass.v1")?;
    registry.register::<AudioHighPassFilter>("game.audio-highpass.v1")?;
    registry.register::<AudioDistortionFilter>("game.audio-distortion.v1")?;
    registry.register::<AudioEchoFilter>("game.audio-echo.v1")?;
    registry.register::<AudioChorusFilter>("game.audio-chorus.v1")?;
    registry.register::<AudioReverbFilter>("game.audio-reverb-filter.v1")?;
    registry.register::<UiElement>("game.ui-element.v1")?;
    registry.register::<UiImage>(UI_IMAGE_SCHEMA)?;
    registry.register::<UiSpriteElement>(UI_SPRITE_SCHEMA)?;
    registry.register::<UiSpriteImage>(UI_SPRITE_IMAGE_SCHEMA)?;
    registry.register::<UiCanvasGroup>(UI_CANVAS_GROUP_SCHEMA)?;
    registry.register::<VideoPlayerElement>(VIDEO_PLAYER_SCHEMA)?;
    registry.register::<UiTextAlignment>("game.ui-text-alignment.v1")?;
    registry.register::<UiInputHints>("game.ui-input-hints.v1")?;
    registry.register::<UiTextScale>("game.ui-text-scale.v1")?;
    registry.register::<UiTextShadow>(UI_TEXT_SHADOW_SCHEMA)?;
    registry.register::<UiTextOutline>(UI_TEXT_OUTLINE_SCHEMA)?;
    registry.register::<UiTextSpacing>(UI_TEXT_SPACING_SCHEMA)?;
    registry.register::<UiTextBestFit>(UI_TEXT_BEST_FIT_SCHEMA)?;
    registry.register::<UiTextOverflow>(UI_TEXT_OVERFLOW_SCHEMA)?;
    registry.register::<UiAspectRatioFitter>(UI_ASPECT_RATIO_FITTER_SCHEMA)?;
    registry.register::<UiRichText>(UI_RICH_TEXT_SCHEMA)?;
    registry.register::<LocalizationTable>("game.localization-table.v1")?;
    registry.register::<LocalizationAssetTable>("game.localization-asset-table.v1")?;
    registry.register::<LocalizationLocale>("game.localization-locale.v1")?;
    registry.register::<UiLocalizedText>("game.ui-localized-text.v1")?;
    registry.register::<UiButtonTransition>(UI_BUTTON_TRANSITION_SCHEMA)?;
    registry.register::<UiSpriteTransition>(UI_SPRITE_TRANSITION_SCHEMA)?;
    registry.register::<UiLocalizedImage>("game.ui-localized-image.v1")?;
    registry.register::<UiLocalizedFont>("game.ui-localized-font.v1")?;
    registry.register::<UiLocalizedTooltip>("game.ui-localized-tooltip.v1")?;
    registry.register::<UiLocalizedDropdownOptions>("game.ui-localized-dropdown-options.v1")?;
    registry.register::<UiLocalizedInputHints>("game.ui-localized-input-hints.v1")?;
    Ok(())
}

/// Register liquid attachments and voxel edit descriptors with their runtime owners.
/// # Errors
/// Reports a conflicting type or component name.
pub fn register_liquid_and_voxels(registry: &mut ComponentRegistry) -> Result<(), DocumentError> {
    registry.register::<LiquidBody>("game.liquid-body.v1")?;
    registry.register::<LiquidMassDistribution>("game.liquid-mass.v1")?;
    registry.register::<LiquidSource>("game.liquid-source.v1")?;
    registry.register::<VoxelCell>("game.voxel-cell.v1")?;
    registry.register::<VoxelEdit>("game.voxel-edit.v1")?;
    Ok(())
}

/// Adds authoring descriptors; controller velocity/grounding use separate runtime checkpoints.
/// # Errors
/// Rejects duplicate schema names/types.
pub fn register_components(registry: &mut ComponentRegistry) -> Result<(), DocumentError> {
    register_follow_camera(registry)?;
    register_physics_joint(registry)?;
    registry.register::<RigidPointLoads>("game.rigid-point-loads.v1")?;
    register_liquid_and_voxels(registry)?;
    registry.register::<CharacterBody>("game.character.v1")?;
    register_routes_and_triggers(registry)?;
    registry.register::<BoxCollider>("game.box.v1")?;
    registry.register::<CollisionLayers>("game.collision-layers.v1")?;

    register_scene_presentation(registry)?;
    registry.register::<AngularMotion>("game.angular-motion.v1")?;
    registry.register::<UiControl>("game.ui-control.v1")?;
    registry.register::<UiAccessibility>("game.ui-accessibility.v1")?;
    registry.register::<UiTextInput>("game.ui-text-input.v1")?;
    registry.register::<UiScroll>("game.ui-scroll.v1")?;
    registry.register::<UiDropdown>("game.ui-dropdown.v1")?;
    registry.register::<UiDropdownOption>("game.ui-dropdown-option.v1")?;
    registry.register::<UiTabPage>("game.ui-tab-page.v1")?;
    registry.register::<UiTooltip>("game.ui-tooltip.v1")?;
    registry.register::<UiLayoutGroup>("game.ui-layout-group.v1")?;
    registry.register::<UiLayoutChild>("game.ui-layout-child.v1")?;
    registry.register::<ParticleEmitter3D>("game.particle-emitter-3d.v1")?;
    registry.register::<ParticleRenderer3D>("game.particle-renderer-3d.v1")?;
    registry.register::<ParticleMeshRenderer3D>("game.particle-mesh-renderer-3d.v1")?;
    registry.register::<ParticleExternalForceElement>("game.particle-external-force.v1")?;
    registry.register::<Decal3D>("game.decal-3d.v1")?;
    registry.register::<TriggerDecal3D>("game.trigger-decal-3d.v1")?;
    registry.register::<NavLinkElement>("game.nav-link.v1")?;
    registry.register::<Sprite2D>("game.sprite-2d.v1")?;
    registry.register::<SpriteAnimation2D>("game.sprite-animation-2d.v1")?;
    registry.register::<TileMap2D>("game.tilemap-2d.v1")?;
    register_rigid_bodies(registry)
}

/// Register the bounded rigid solvers and kinematic platforms for native and
/// browser hosts. Joint identity remapping is registered separately.
/// # Errors
/// Rejects duplicate schema names or types.
pub fn register_rigid_bodies(registry: &mut ComponentRegistry) -> Result<(), DocumentError> {
    registry.register::<KinematicBody>("game.kinematic-body.v1")?;
    registry.register::<KinematicRotation>("game.kinematic-rotation.v1")?;
    registry.register::<RigidBody2D>("game.rigid-body-2d.v1")?;
    registry.register::<RigidBody3D>("game.rigid-body-3d.v1")?;
    registry.register::<StaticBody2D>("game.static-body-2d.v1")?;
    registry.register::<StaticBody3D>("game.static-body-3d.v1")?;
    registry.register::<RigidSphere3D>("game.rigid-sphere-3d.v1")?;
    registry.register::<StaticSphere3D>("game.static-sphere-3d.v1")?;
    registry.register::<RigidCapsule3D>("game.rigid-capsule-3d.v1")?;
    registry.register::<StaticCapsule3D>("game.static-capsule-3d.v1")?;
    registry.register::<CompositeCollider3D>("game.composite-collider-3d.v1")?;
    registry.register::<RigidComposite3D>("game.rigid-composite-3d.v1")?;
    registry.register::<TriangleMesh3D>("game.triangle-mesh-3d.v1")?;
    registry.register::<RigidDamping3D>("game.rigid-damping-3d.v1")?;
    registry.register::<RigidGravityScale3D>("game.rigid-gravity-scale-3d.v1")?;
    Ok(())
}

/// Common authoring/play preflight for behavior, audio and screen UI descriptors.
/// Physics-specific shape/ownership checks remain with the physics owner.
/// # Errors
/// Rejects invalid descriptor values or extraction budgets without changing scene.
pub fn validate_game_descriptors(scene: &SceneGraph, capacity: usize) -> Result<(), GameplayError> {
    if scene.components::<RigidPointLoads>().next().is_some() {
        return Err("rigid point loads require a point-load contact runtime".into());
    }
    validate_liquid_source_descriptors(scene)?;
    if scene.components::<LiquidSource>().next().is_some()
        || scene.components::<LiquidBody>().next().is_some()
        || scene
            .components::<LiquidMassDistribution>()
            .next()
            .is_some()
    {
        return Err("game.liquid-source.v1 requires an attached scene liquid runtime".into());
    }
    validate_common_game_descriptors(scene, capacity)
}

/// Authoring preflight for MCP/CLI/editor scene documents.
///
/// Validates static liquid source descriptors and every shared descriptor while
/// leaving runtime attachment requirements (liquid/point-load owners) to
/// [`validate_game_descriptors`].
/// # Errors
/// Rejects invalid descriptor values or extraction budgets without changing scene.
pub fn validate_authoring_game_descriptors(
    scene: &SceneGraph,
    capacity: usize,
) -> Result<(), GameplayError> {
    validate_liquid_source_descriptors(scene)?;
    validate_common_game_descriptors(scene, capacity)
}

fn validate_liquid_source_descriptors(scene: &SceneGraph) -> Result<(), GameplayError> {
    for (_, source) in scene.components::<LiquidSource>() {
        source
            .prepare([0.; 3], 0)
            .map_err(|e| format!("invalid game.liquid-source.v1: {e:?}"))?;
    }
    Ok(())
}

/// Preflight for hosts that attach and tick the admitted liquid owner.
/// # Errors
/// Invalid shared descriptors, foreign runtime or changed liquid source bindings.
pub fn validate_game_descriptors_with_liquid_runtime(
    scene: &SceneGraph,
    capacity: usize,
    runtime: &SceneLiquidRuntime,
) -> Result<(), GameplayError> {
    runtime.validate_bindings(scene)?;
    validate_common_game_descriptors(scene, capacity)
}

/// Validates authored navmesh link endpoints for authoring tools without
/// constructing a runtime navigation owner.
///
/// Mirrors route-preparation admission: scenes with no active polygon, link or
/// destination components are left untouched, while active navmesh data is
/// resolved through `resolve` and must form a valid mesh.
///
/// With one active `game.nav-mesh-bake.v1` the authored polygon and
/// `NavMeshLinkElement` mesh is ignored (matching route preparation and the
/// runtime) and the auto-baked mesh is validated instead whenever an active
/// `NpcNavMeshDestination` needs it; active world-space `NavLinkElement` links
/// participate in the baked mesh. No active bake element keeps the exact legacy
/// authored-mesh validation.
/// # Errors
/// Rejects malformed descriptors, missing/non-polygon/inactive link targets,
/// duplicate links, invalid/conflicting bake descriptors, unknown bake groups,
/// empty/over-capacity baked geometry and empty active authored geometry.
pub fn validate_authoring_navmesh(
    scene: &SceneGraph,
    resolve: impl Fn(&voxy_scene::ObjectId) -> Option<voxy_scene::NodeId>,
) -> Result<(), SceneNavigationError> {
    navigation::validate_navigation_metadata(scene)?;
    let has_destination = scene
        .active_components::<NpcNavMeshDestination>()
        .next()
        .is_some();
    if let Some(element) = NavMeshBakeElement::active(scene)? {
        // No navmesh destination means there is nothing to route, so an
        // all-blocked region is not an authoring error (round-40 semantics).
        if !has_destination {
            return Ok(());
        }
        let mut budget = SupportQueryBudget::new(65_536)?;
        element.bake_mesh(scene, 128, &mut budget).map(|_| ())
    } else if !has_destination
        && scene
            .active_components::<NavPolygonElement>()
            .next()
            .is_none()
        && scene
            .active_components::<NavMeshLinkElement>()
            .next()
            .is_none()
    {
        Ok(())
    } else {
        SceneNavMesh::build(scene, resolve).map(|_| ())
    }
}

fn validate_physics_3d_descriptors(scene: &SceneGraph) -> Result<(), GameplayError> {
    body_ownership::validate(scene)?;
    physics_3d::validate_rigid_damping_descriptors(scene)?;
    physics_3d::validate_rigid_gravity_scale_descriptors(scene)?;
    if scene
        .components::<RigidBody3D>()
        .any(|(_, body)| !body.valid())
    {
        return Err("invalid game.rigid-body-3d.v1 descriptor".into());
    }
    if scene
        .components::<StaticBody3D>()
        .any(|(_, body)| !body.valid())
    {
        return Err("invalid game.static-body-3d.v1 descriptor".into());
    }
    if scene
        .components::<RigidSphere3D>()
        .any(|(_, body)| !body.valid())
    {
        return Err("invalid game.rigid-sphere-3d.v1 descriptor".into());
    }
    if scene
        .components::<StaticSphere3D>()
        .any(|(_, body)| !body.valid())
    {
        return Err("invalid game.static-sphere-3d.v1 descriptor".into());
    }
    if scene
        .components::<RigidCapsule3D>()
        .any(|(_, body)| !body.valid())
    {
        return Err("invalid game.rigid-capsule-3d.v1 descriptor".into());
    }
    if scene
        .components::<StaticCapsule3D>()
        .any(|(_, body)| !body.valid())
    {
        return Err("invalid game.static-capsule-3d.v1 descriptor".into());
    }
    if scene
        .components::<RigidComposite3D>()
        .any(|(_, body)| !body.valid())
    {
        return Err("invalid game.rigid-composite-3d.v1 descriptor".into());
    }
    if scene
        .components::<CompositeCollider3D>()
        .any(|(_, body)| !body.valid())
    {
        return Err("invalid game.composite-collider-3d.v1 descriptor".into());
    }
    if scene
        .components::<TriangleMesh3D>()
        .any(|(_, mesh)| !mesh.valid())
    {
        return Err("invalid game.triangle-mesh-3d.v1 descriptor".into());
    }
    Ok(())
}

fn validate_navmesh_descriptors(scene: &SceneGraph) -> Result<(), GameplayError> {
    navigation::validate_navigation_metadata(scene).map_err(|error| error.to_string())?;
    if scene
        .components::<NavPolygonElement>()
        .any(|(_, polygon)| !polygon.valid())
    {
        return Err("invalid game.nav-polygon.v1 descriptor".into());
    }
    if scene
        .components::<NavMeshLinkElement>()
        .any(|(_, link)| !link.valid())
    {
        return Err("invalid game.nav-mesh-link.v1 descriptor".into());
    }
    if scene
        .components::<NpcNavMeshDestination>()
        .any(|(_, destination)| !destination.valid())
    {
        return Err("invalid game.npc-nav-mesh-destination.v1 descriptor".into());
    }
    if scene.components::<NpcDestination>().any(|(owner, _)| {
        scene
            .component::<NpcNavMeshDestination>(owner)
            .ok()
            .flatten()
            .is_some()
    }) {
        return Err(
            "conflicting game.npc-destination.v1 and game.npc-nav-mesh-destination.v1 descriptors"
                .into(),
        );
    }
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "common descriptor validation covers all gameplay component families in one pass"
)]
fn validate_common_game_descriptors(
    scene: &SceneGraph,
    capacity: usize,
) -> Result<(), GameplayError> {
    scene_voxels::validate(scene, capacity)?;
    scene_switch::validate(scene)?;
    scene_streaming::validate(scene)?;
    if scene
        .components::<ParticleEmitter3D>()
        .any(|(_, emitter)| !emitter.valid())
    {
        return Err("invalid game.particle-emitter-3d.v1 descriptor".into());
    }
    validate_particle_external_forces(scene)?;
    validate_particle_renderers(scene)?;
    validate_particle_mesh_renderers(scene)?;
    if scene
        .components::<Decal3D>()
        .any(|(_, decal)| !decal.valid())
    {
        return Err("invalid game.decal-3d.v1 descriptor".into());
    }
    if scene
        .components::<TriggerDecal3D>()
        .any(|(_, trigger)| !trigger.valid())
    {
        return Err("invalid game.trigger-decal-3d.v1 descriptor".into());
    }
    if scene
        .components::<FollowCamera>()
        .any(|(_, camera)| !camera.valid())
    {
        return Err("invalid game.follow-camera.v1 descriptor".into());
    }
    if scene
        .components::<UiControl>()
        .any(|(_, control)| !control.valid())
    {
        return Err("invalid game.ui-control.v1 descriptor".into());
    }
    if scene
        .components::<UiAccessibility>()
        .any(|(_, semantics)| !semantics.valid())
    {
        return Err("invalid game.ui-accessibility.v1 descriptor".into());
    }
    if scene
        .components::<UiTextInput>()
        .any(|(_, input)| !input.valid())
    {
        return Err("invalid game.ui-text-input.v1 descriptor".into());
    }
    if scene
        .components::<UiScroll>()
        .any(|(_, scroll)| !scroll.valid())
    {
        return Err("invalid game.ui-scroll.v1 descriptor".into());
    }
    if scene
        .components::<UiDropdown>()
        .any(|(_, dropdown)| !dropdown.valid())
    {
        return Err("invalid game.ui-dropdown.v1 descriptor".into());
    }
    if scene
        .components::<UiDropdownOption>()
        .any(|(_, option)| !option.valid())
    {
        return Err("invalid game.ui-dropdown-option.v1 descriptor".into());
    }
    if scene
        .components::<NavLinkElement>()
        .any(|(_, link)| !link.valid())
    {
        return Err("invalid game.nav-link.v1 descriptor".into());
    }
    validate_navmesh_descriptors(scene)?;
    if scene
        .components::<RigidBody2D>()
        .any(|(_, body)| !body.valid())
    {
        return Err("invalid game.rigid-body-2d.v1 descriptor".into());
    }
    validate_box_triggers_2d(scene)?;
    validate_physics_3d_descriptors(scene)?;
    if scene
        .components::<PhysicsJoint>()
        .any(|(_, joint)| !joint.valid())
    {
        return Err("invalid game.physics-joint.v1 descriptor".into());
    }
    validate_behavior_descriptors(scene)?;
    kinematic::validate_kinematic_bodies(scene)?;
    triggers::validate_triggers(scene, capacity)
        .map_err(|error| format!("invalid game.box-trigger.v1 descriptor: {error}"))?;
    extract_scene_audio(scene, capacity)?;
    validate_localization_metadata(scene)?;
    validate_video_player_descriptors(scene)?;
    extract_scene_ui(scene, [1.0, 1.0], capacity)?;
    extract_scene_2d(
        scene,
        Scene2dOptions {
            camera: [-1_000_000.0, -1_000_000.0, 1_000_000.0, 1_000_000.0],
            max_quads: capacity.max(1),
            pixels_per_unit: 0.0,
        },
    )?;
    Ok(())
}

pub const LEFT: Control = Control { device: 0, code: 1 };
pub const RIGHT: Control = Control { device: 0, code: 2 };
pub const FORWARD: Control = Control { device: 0, code: 3 };
pub const BACK: Control = Control { device: 0, code: 4 };
pub const JUMP: Control = Control { device: 0, code: 5 };

pub const GAMEPAD_X: Control = Control { device: 1, code: 1 };
pub const GAMEPAD_Z: Control = Control { device: 1, code: 2 };
pub const GAMEPAD_JUMP: Control = Control { device: 1, code: 3 };
pub const GAMEPAD_LOOK_X: Control = Control { device: 1, code: 4 };
pub const GAMEPAD_LOOK_Y: Control = Control { device: 1, code: 5 };
pub const GAMEPAD_START: Control = Control {
    device: 1,
    code: 16,
};
pub const GAMEPAD_UI_UP: Control = Control {
    device: 1,
    code: 17,
};
pub const GAMEPAD_UI_DOWN: Control = Control {
    device: 1,
    code: 18,
};
pub const GAMEPAD_UI_LEFT: Control = Control {
    device: 1,
    code: 19,
};
pub const GAMEPAD_UI_RIGHT: Control = Control {
    device: 1,
    code: 20,
};

/// Platform adapters translate physical controls into these named actions.
/// Clear edges with `finish_frame` only after a successful fixed tick, never on a
/// render-only frame. This retains quick taps and consumes them once in catch-up.
/// # Errors
/// Propagates binding admission failures.
pub fn player_input() -> Result<InputMap, voxy_input::InputError> {
    build_player_input(false)
}

/// Adds independent signed movement axes and a jump button to the standard actions.
/// # Errors
/// Propagates binding admission failures.
pub fn player_input_with_gamepad() -> Result<InputMap, voxy_input::InputError> {
    build_player_input(true)
}

fn build_player_input(gamepad: bool) -> Result<InputMap, voxy_input::InputError> {
    // The desktop layout already uses sixteen bindings before the player opens
    // F2. Reserve room for additional keys within the replication wire limit.
    let mut input = InputMap::new(131, if gamepad { 64 } else { 5 });
    let mut move_x = vec![
        Binding {
            control: LEFT,
            scale: -1.0,
        },
        Binding {
            control: RIGHT,
            scale: 1.0,
        },
    ];
    let mut move_z = vec![
        Binding {
            control: FORWARD,
            scale: -1.0,
        },
        Binding {
            control: BACK,
            scale: 1.0,
        },
    ];
    let mut jump_bindings = vec![Binding {
        control: JUMP,
        scale: 1.0,
    }];
    if gamepad {
        move_x.push(Binding {
            control: GAMEPAD_X,
            scale: 1.0,
        });
        move_z.push(Binding {
            control: GAMEPAD_Z,
            scale: 1.0,
        });
        jump_bindings.push(Binding {
            control: GAMEPAD_JUMP,
            scale: 1.0,
        });
        input.bind(
            "look_x",
            vec![Binding {
                control: GAMEPAD_LOOK_X,
                scale: 1.0,
            }],
        )?;
        input.bind(
            "look_y",
            vec![Binding {
                control: GAMEPAD_LOOK_Y,
                scale: 1.0,
            }],
        )?;
        for (name, control) in [
            ("ui_up", GAMEPAD_UI_UP),
            ("ui_down", GAMEPAD_UI_DOWN),
            ("ui_left", GAMEPAD_UI_LEFT),
            ("ui_right", GAMEPAD_UI_RIGHT),
            ("ui_activate", GAMEPAD_JUMP),
            ("ui_toggle_nav", GAMEPAD_START),
        ] {
            input.bind(
                name,
                vec![Binding {
                    control,
                    scale: 1.0,
                }],
            )?;
        }
    }
    input.bind("move_x", move_x)?;
    input.bind("move_z", move_z)?;
    input.bind("jump", jump_bindings)?;
    Ok(input)
}

/// Evaluates a normalized logistic utility response curve in `[0.0, 1.0]` for AI decision scoring.
#[must_use]
pub fn utility_response_curve(input: f32, slope: f32, midpoint: f32) -> f32 {
    if !input.is_finite() || !slope.is_finite() || !midpoint.is_finite() {
        return 0.0;
    }
    let x = input.clamp(0.0, 1.0);
    let m = midpoint.clamp(0.0, 1.0);
    let k = slope.clamp(-50.0, 50.0);
    (1.0 / (1.0 + (-k * (x - m)).exp())).clamp(0.0, 1.0)
}

/// Computes an AI sensory perception visibility factor in `[0.0, 1.0]` based on distance and vision cone angle.
#[must_use]
pub fn perception_cone_visibility(
    eye: [f32; 3],
    forward: [f32; 3],
    target: [f32; 3],
    max_range: f32,
    half_fov_cos: f32,
) -> f32 {
    if !max_range.is_finite() || max_range <= 0.0 || !half_fov_cos.is_finite() {
        return 0.0;
    }
    let eye_v = Vec3::from_array(eye);
    let Some(fwd_v) = Vec3::from_array(forward).try_normalize() else {
        return 0.0;
    };
    let delta = Vec3::from_array(target) - eye_v;
    let dist = delta.length();
    if !dist.is_finite() || dist > max_range {
        return 0.0;
    }
    if dist <= 1e-5 {
        return 1.0;
    }
    let dir = delta / dist;
    let cos_theta = fwd_v.dot(dir);
    let min_cos = half_fov_cos.clamp(-1.0, 0.9999);
    if cos_theta < min_cos {
        return 0.0;
    }
    let angular = ((cos_theta - min_cos) / (1.0 - min_cos)).clamp(0.0, 1.0);
    let radial = (1.0 - dist / max_range).clamp(0.0, 1.0);
    (angular * radial).clamp(0.0, 1.0)
}

#[cfg(test)]
mod n8_gameplay_ai_tests {
    use super::*;

    #[test]
    fn utility_curve_and_perception_cone_score_targets_monotonically() {
        let low = utility_response_curve(0.1, 10.0, 0.5);
        let mid = utility_response_curve(0.5, 10.0, 0.5);
        let high = utility_response_curve(0.9, 10.0, 0.5);
        assert!(low < mid && mid < high);
        assert!((mid - 0.5).abs() < 1e-6);

        let vis_center = perception_cone_visibility(
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 5.0],
            10.0,
            0.5,
        );
        let vis_behind = perception_cone_visibility(
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -5.0],
            10.0,
            0.5,
        );
        assert!((vis_center - 0.5).abs() < 1e-5);
        assert_eq!(vis_behind, 0.0);
    }

    #[test]
    fn gamepad_input_map_exposes_ui_navigation_actions() {
        let mut input = player_input_with_gamepad().unwrap();
        input.event(GAMEPAD_UI_RIGHT, 1.0).unwrap();
        input.event(GAMEPAD_JUMP, 1.0).unwrap();
        assert!(input.state("ui_right").unwrap().pressed);
        assert!(input.state("ui_activate").unwrap().pressed);
        input.event(GAMEPAD_START, 1.0).unwrap();
        assert!(input.state("ui_toggle_nav").unwrap().pressed);
        input.event(GAMEPAD_LOOK_X, 0.7).unwrap();
        assert!((input.state("look_x").unwrap().value - 0.7).abs() < 1e-6);
        assert!(input.state("jump").unwrap().pressed);
        input.finish_frame();
        input.event(GAMEPAD_UI_RIGHT, 0.0).unwrap();
        input.event(GAMEPAD_JUMP, 0.0).unwrap();
        input.finish_frame();
        assert!(!input.state("ui_right").unwrap().pressed);
        assert!(!input.state("ui_right").unwrap().held);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers liquid/point-load authoring admission, Play runtime rejection and shared descriptor bounds"
    )]
    fn authoring_validation_admits_liquid_and_point_loads_while_play_requires_runtime() {
        use voxy_scene::Transform;
        let source = LiquidSource {
            pulses: vec![LiquidPulse {
                start_s: 0.0,
                duration_s: 1.0,
                volume_m3: 0.001,
                speed_m_s: 2.0,
            }],
            density_kg_m3: 1000.0,
            particle_volume_m3: 0.0001,
            nozzle_radius_m: 0.0,
            direction: [1.0, 0.0, 0.0],
            material_asset: "liquids/water".into(),
        };
        let mut scene = SceneGraph::new(4);
        let source_node = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(source_node, source).unwrap();
        let body = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                body,
                LiquidBody {
                    mass_kg: 1.0,
                    initial_velocity_m_s: [0.0; 3],
                },
            )
            .unwrap();
        scene
            .insert_component(
                body,
                LiquidMassDistribution {
                    parts: vec![LiquidMassPart {
                        mass_kg: 1.0,
                        center_m: [0.0; 3],
                        half_edges_m: [[0.5; 3]; 3],
                    }],
                },
            )
            .unwrap();
        validate_authoring_game_descriptors(&scene, 128).unwrap();
        assert_eq!(
            validate_game_descriptors(&scene, 128)
                .unwrap_err()
                .to_string(),
            "game.liquid-source.v1 requires an attached scene liquid runtime"
        );
        let loads = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                loads,
                RigidPointLoads {
                    points: vec![RigidPointForce {
                        root_point_m: [0.0; 3],
                        world_force_n: [0.0, -1.0, 0.0],
                        world_force_rate_n_s: [0.0; 3],
                    }],
                },
            )
            .unwrap();
        validate_authoring_game_descriptors(&scene, 128).unwrap();
        assert_eq!(
            validate_game_descriptors(&scene, 128)
                .unwrap_err()
                .to_string(),
            "rigid point loads require a point-load contact runtime"
        );
        // Shared and navmesh descriptor bounds still reject invalid authoring data.
        scene
            .insert_component(
                body,
                Decal3D {
                    texture: None,
                    size: [0.0, 1.0],
                    color: [1.0; 4],
                    lifetime: Some(1.0),
                    fade: true,
                },
            )
            .unwrap();
        assert_eq!(
            validate_authoring_game_descriptors(&scene, 128)
                .unwrap_err()
                .to_string(),
            "invalid game.decal-3d.v1 descriptor"
        );
        scene.remove_component::<Decal3D>(body).unwrap();
        scene
            .insert_component(
                body,
                TriggerDecal3D {
                    decal: Decal3D {
                        texture: None,
                        size: [1.0, 1.0],
                        color: [2.0, 1.0, 1.0, 1.0],
                        lifetime: None,
                        fade: true,
                    },
                    despawn_on_exit: true,
                },
            )
            .unwrap();
        assert_eq!(
            validate_authoring_game_descriptors(&scene, 128)
                .unwrap_err()
                .to_string(),
            "invalid game.trigger-decal-3d.v1 descriptor"
        );
        scene.remove_component::<TriggerDecal3D>(body).unwrap();
        scene
            .insert_component(
                loads,
                NavPolygonElement {
                    vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
                },
            )
            .unwrap();
        assert_eq!(
            validate_authoring_game_descriptors(&scene, 128)
                .unwrap_err()
                .to_string(),
            "invalid game.nav-polygon.v1 descriptor"
        );
    }

    #[test]
    fn authoring_navmesh_validation_rejects_non_polygon_and_inactive_targets() {
        use voxy_scene::{ObjectId, Transform};
        let polygon = || NavPolygonElement {
            vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        };
        let link = |from: &str, to: &str| NavMeshLinkElement {
            from: ObjectId(from.into()),
            to: ObjectId(to.into()),
            midpoint: [0.5, 0.0, 0.5],
            cost: 1.0,
            bidirectional: true,
        };
        let mut scene = SceneGraph::new(8);
        validate_authoring_navmesh(&scene, |_| None).unwrap();
        let poly_a = scene.spawn(None, Transform::default()).unwrap();
        let poly_b = scene.spawn(None, Transform::default()).unwrap();
        let prop = scene.spawn(None, Transform::default()).unwrap();
        let link_node = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(poly_a, polygon()).unwrap();
        scene.insert_component(poly_b, polygon()).unwrap();
        let ids = [
            (ObjectId("a".into()), poly_a),
            (ObjectId("b".into()), poly_b),
            (ObjectId("prop".into()), prop),
        ];
        let resolve = |id: &ObjectId| {
            ids.iter()
                .find(|(candidate, _)| candidate == id)
                .map(|(_, node)| *node)
        };
        scene.insert_component(link_node, link("a", "b")).unwrap();
        validate_authoring_navmesh(&scene, resolve).unwrap();
        scene
            .insert_component(link_node, link("a", "prop"))
            .unwrap();
        assert!(matches!(
            validate_authoring_navmesh(&scene, resolve),
            Err(SceneNavigationError::MissingNavMeshLinkTarget)
        ));
        scene.insert_component(link_node, link("a", "b")).unwrap();
        scene.set_active(poly_b, false).unwrap();
        assert!(matches!(
            validate_authoring_navmesh(&scene, resolve),
            Err(SceneNavigationError::InactiveNavMeshLinkTarget)
        ));
        scene.set_active(poly_b, true).unwrap();
        validate_authoring_navmesh(&scene, resolve).unwrap();
        // Inactive links are ignored, matching route-preparation admission.
        scene.set_active(link_node, false).unwrap();
        validate_authoring_navmesh(&scene, resolve).unwrap();
    }
}
