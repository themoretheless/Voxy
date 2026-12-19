//! Durable scene audio descriptors and immutable extraction for the audio owner.
//! Extraction also evaluates bounded occlusion for active spatial sources:
//! scene-static raycasts against active colliders and characters, combined by
//! minimum with voxel DDA attenuation through an available voxel world (the
//! scene's authored [`crate::VoxelCell`] world by default, or an explicit
//! `voxy_world::World` supplied by a host with a larger terrain world). It also
//! derives normalized source forward axes (local `-Z`, matching the engine
//! camera/glTF convention) plus optional directional cone configuration. Reverb
//! extraction selects the smallest-volume active axis-aligned zone whose bounds
//! contain the active listener; when none contains it, zones with `falloff > 0`
//! contribute an outside-distance smoothstep wet blend. An optional Unity
//! `AudioReverbPreset` overrides every raw zone field (validation, bounds,
//! volume, falloff and settings) through [`AudioReverb::effective`]; the
//! per-voice [`AudioReverbFilter`] accepts the same enum through its
//! [`AudioReverbFilter::effective`] resolution.
//! Listener atmosphere (temperature/humidity/pressure) travels in the snapshot
//! and parameterizes ISO 9613 air absorption and the Doppler speed of sound.
//! Spatial sources with an active listener also derive a signed Woodworth
//! interaural time delay and a head-shadow strength from the listener's right
//! axis and the source delta; center/front/back geometry is an exact
//! zero-delay, zero-shadow legacy path. Listener orientation (`forward` local
//! `-Z`, `up` local `+Y`) additionally derives a bounded front/back + elevation
//! pinna low-pass cutoff; level front-hemisphere, side, center/coincident,
//! non-spatial and listenerless geometry stays the exact pinna bypass. Authored
//! voxel snapshots are cached per thread by a structural fingerprint of all
//! `VoxelCell` owners, so unchanged scenes reuse the built world across ticks
//! while any cell edit/activation/insertion/removal invalidates it; external
//! hosts can use the bounded [`voxel_world_occlusion_gain`] adapter.
//! Optional authored Unity-style filter components (`game.audio-lowpass.v1`,
//! `game.audio-highpass.v1`, `game.audio-distortion.v1`, `game.audio-echo.v1`,
//! `game.audio-chorus.v1`, `game.audio-reverb-filter.v1`) are validated for
//! every owner (an orphan on a node without an `AudioSource` is rejected),
//! converted to bounded [`voxy_audio::AudioFilterSettings`] and carried in
//! [`AudioSourceSnapshot::filters`]. Missing components keep the exact default
//! bypass; the fixed processing order is distortion → low-pass → high-pass →
//! chorus → echo → per-voice reverb filter, before the spatial propagation
//! chain. The reverb filter descriptor defaults to a dry bypass.
//! Its optional `preset` resolves the documented I3DL2-derived filter row
//! before validation and extraction.
//! Unity-style mixer routing is authored with `game.audio-mixer-group.v1`
//! descriptors: a bounded, acyclic group hierarchy (unique names, roots own an
//! output `bus` in `0..16`, children inherit it) whose gains multiply down the
//! chain. [`AudioSource::mixer_group`] opts a source into that chain, replacing
//! its legacy `gain`/`bus` routing with
//! `gain × product(effective group gains)` / root bus; sources without it keep
//! the exact legacy path. `game.audio-mixer-snapshot.v1` overrides named active
//! groups' gains and a single active `game.audio-mixer-snapshot-selector.v1`
//! picks the snapshot; extraction carries the resolved groups, snapshot
//! definitions, selection and per-source `mixer_gain` / `output_bus`, and the
//! runtime ramps gain changes over the selected snapshot's bounded
//! `transition_seconds` while re-applying bus routing without restarting voices.
//! `game.audio-mixer-duck.v1` adds sidechain ducking between two active groups
//! (linear attack/release envelopes advanced by elapsed synchronize time);
//! extraction carries active enabled ducks in `mixer_ducks`.
//! Authored [`AudioSource`] parity fields (`pitch` 0.01..=3, `mute`,
//! `rolloff_mode` Legacy/Linear/Logarithmic/Custom, `rolloff_factor` 0.1..=10,
//! `rolloff_custom_curve` up to 32 anchors, `spatialize` and
//! `spatialize_post_effects` metadata flags, `min_volume`/`max_volume` 0..=1,
//! `velocity_update_mode` auto/fixed_update/dynamic_update, `priority` 0..=256,
//! effect-filter `bypass`, `pan_stereo` -1..=1, `spatial_blend` optional 0..=1,
//! `spread` 0..=360, `doppler_level` 0..=1) and [`AudioListener`] `volume`
//! (0..=1) / `pause`
//! travel in the descriptor and snapshot with serde defaults preserving legacy
//! scenes (`pitch 1`, `mute false`, `Legacy` rolloff, `rolloff_factor 1`,
//! `rolloff_custom_curve []`, `spatialize false`, `spatialize_post_effects
//! false`, `min_volume 0`, `max_volume 1`, `velocity_update_mode auto`,
//! `priority 128`, `bypass false`, `pan_stereo 0`, `spatial_blend None`,
//! `spread 0`, `doppler_level 1`, listener `volume 1`, `pause false`).
//! `rolloff_factor` raises the mode's base distance attenuation to a
//! power-law exponent (`base^rolloff_factor`; `1` is bit-identical legacy);
//! `min_volume` and `max_volume` clamp that distance stage before spread,
//! cone, occlusion, elevation ILD, `spatial_blend` and pan (cone/occlusion can
//! multiply below `min_volume`; gain/mute are separate). `rolloff_mode: Custom`
//! samples `rolloff_custom_curve` (1..=32 finite anchors in `0..=1`,
//! required non-empty) linearly over
//! `t = clamp((distance - near) / (far - near), 0, 1)` with uniform anchors,
//! held endpoints and a single constant anchor; the sample is the base
//! attenuation. `spatialize` / `spatialize_post_effects` are metadata only:
//! Voxy applies its analytic spatializer for a nonzero spatial weight unless
//! an enabled same-owner `game.audio-hrtf-profile.v1` on the active listener
//! selects an FIR HRTF cue (below); there is no plug-in/dynamic HRTF or
//! post-effect spatial stage. `velocity_update_mode`
//! is validated metadata only: Voxy derives Doppler velocity from synchronized positions
//! identically for every mode. `spatial_blend` is an opt-in continuous
//! 2D↔3D weight: `None` keeps the legacy boolean `spatial` semantics
//! bit-exactly, while `Some(b)` (with `spatial == true`) blends the spatial
//! route by `b`. Snapshot pinna/occlusion geometry is derived only for an
//! effective weight above zero, so `spatial_blend: Some(0.0)` extracts like a
//! non-spatial source. `spread` is a stereo-power approximation of Unity's
//! 3D source spread: zero is the exact legacy pan/gain route, while positive
//! angles power-average the equal-power stereo pair over virtual azimuths
//! spanning the authored arc (widening toward equal levels at 360°); it is
//! ignored on the 2D route and leaves the actual-azimuth ITD, head shadow and
//! pinna cues unchanged. Per-source reverb control: the effective send is
//! `reverb_send * reverb_zone_mix` clamped to `0..=1` (`reverb_zone_mix`
//! default `1.0`), zeroed by `bypass_reverb_zones` or the
//! `bypass_listener_effects` umbrella (which also implies
//! `ignore_listener_pause` / `ignore_listener_volume`); `bypass` stays the
//! source filter-chain bypass (`bypass_effects` is accepted as its alias).
//! `AudioListener.velocity_update_mode` is metadata only, mirroring the
//! source field.
//!
//! Optional measured-style HRTF: a same-owner `game.audio-hrtf-profile.v1`
//! (`AudioHrtfProfileElement`) on the active listener carries `1..=64`
//! directions { azimuth_deg -180..=180 (0 ahead, +90 right, ±180 behind),
//! elevation_deg -90..=90, left_taps/right_taps 1..=32 finite |tap| <= 8 FIR
//! taps }. Every descriptor is validated even when disabled/inactive and must
//! have a same-owner `AudioListener`; `enabled` defaults true and the
//! metadata-only `spatialize` flag does not gate the profile. For each active
//! `spatial` source the nearest direction by great-circle angle is selected
//! (lowest index breaks ties; no interpolation) into `AudioSourceSnapshot::hrtf`.
//! The runtime crossfades those taps toward identity by `spatial_blend`
//! (`w * tap`, first tap += `1 - w`) and, for any weight above zero, replaces
//! the analytic azimuth equal-power pair, elevation ILD, spread, ITD,
//! head-shadow and pinna/notch cues with a uniform distance × cone × occlusion
//! gain and the mono `(L+R)/2` → stereo FIR. `spatial_blend: Some(0.0)` stays
//! the exact legacy 2D route; scenes without a profile are bit-identical.
//! `pan_stereo`, gain/bus, reverb send, Doppler and the spatial low-pass
//! compose unchanged.
//!
//! `game.audio-random-container.v1` (`AudioRandomContainerElement`) on the same
//! owner as an `AudioSource` supplies `1..=32` unique clip-variant asset keys
//! (`playback_mode` random default / sequential, `avoid_repeating`,
//! `start_index`, seeded). The authored `AudioSource.asset` stays required and
//! validated; extraction snapshots the ordered `playback_assets` list (and the
//! validated `random_container`) so `import_recipes` plans every variant and
//! hosts decode all of them. Runtime selection — per-source seeded RNG or
//! sequential order, avoid-repeating, and exact loop-wrap handoff — is owned by
//! `SceneAudioRuntime` and happens only at a new playback start or loop wrap.
//! `AudioLocalizedClip` still localizes only `descriptor.asset`; container
//! variant keys are used verbatim and are not localized.
use crate::localization::{AudioLocalizedClip, validate_localization_metadata};
use crate::support::{MAX_COLLIDERS, MAX_QUERIES};
use crate::{
    AngularMotion, BoxCollider, CharacterBody, GameplayError, KinematicBody, LiquidBody,
    PhysicsError, RayQuery, RigidBody3D, SceneQueries, SceneVoxels, SupportQueryBudget, VoxelCell,
};
use glam::{DVec3, Vec3};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use voxy_audio::{
    AIR_ABSORPTION_REFERENCE_TEMP_C, ATMOSPHERE_MAX_TEMPERATURE_C, ATMOSPHERE_MIN_TEMPERATURE_C,
    AudioFilterSettings, ReverbSettings, atmosphere_valid, trace_voxel_occlusion_gain,
};
use voxy_core::VoxelPos;
use voxy_scene::{NodeId, SceneGraph};
use voxy_world::{CollisionShape, Sample, VoxelView, World};

mod components;
#[cfg(test)]
mod custom_rolloff_tests;
mod external_cache;
mod filters;
mod hrtf;
mod mixer;
mod pinna;
mod random_container;
mod range;
pub(crate) mod sample_provider;
pub use components::{
    AudioBus, AudioCone, AudioListener, AudioReverb, AudioReverbPreset, AudioRolloffMode,
    AudioSource, AudioVelocityUpdateMode, rolloff_custom_curve_valid,
};
pub use external_cache::{
    EXTERNAL_VOXEL_CACHE_ENTRIES, ExternalVoxelCacheStats, ExternalVoxelOcclusionCache,
};
pub use filters::{
    AUDIO_LOWPASS_CUTOFF_CURVE_MAX_ANCHORS, AudioChorusFilter, AudioDistortionFilter,
    AudioEchoFilter, AudioHighPassFilter, AudioLowPassFilter, AudioReverbFilter,
};
pub use hrtf::{
    AUDIO_HRTF_MAX_AZIMUTH_DEGREES, AUDIO_HRTF_MAX_DIRECTIONS, AUDIO_HRTF_MAX_ELEVATION_DEGREES,
    AudioHrtfCue, AudioHrtfProfileElement, HrtfDirection, blend_hrtf_raw_taps, blend_hrtf_taps,
    hrtf_angular_distance_degrees, select_hrtf_direction, source_hrtf_cue,
    source_hrtf_direction_degrees,
};
pub use mixer::{
    AUDIO_MIXER_MAX_DUCK_SECONDS, AUDIO_MIXER_MAX_DUCKS, AUDIO_MIXER_MAX_GROUP_DEPTH,
    AUDIO_MIXER_MAX_GROUPS, AUDIO_MIXER_MAX_NAME_LEN, AUDIO_MIXER_MAX_SNAPSHOT_GROUP_GAINS,
    AUDIO_MIXER_MAX_SNAPSHOTS, AUDIO_MIXER_MAX_TRANSITION_SECONDS, AudioMixerDuckElement,
    AudioMixerDuckSnapshot, AudioMixerGroupElement, AudioMixerGroupSnapshot,
    AudioMixerSnapshotDefinition, AudioMixerSnapshotElement, AudioMixerSnapshotSelection,
    AudioMixerSnapshotSelector,
};
pub(crate) use mixer::{valid_mixer_name, validate_snapshot_mixer};
pub use pinna::{PinnaCue, source_azimuth_radians, source_pinna_cue, source_pinna_cutoff_hz};
pub use random_container::{
    AUDIO_RANDOM_CONTAINER_MAX_ASSET_BYTES, AUDIO_RANDOM_CONTAINER_MAX_ASSETS,
    AudioRandomContainerElement, AudioRandomPlaybackMode, valid_container_asset_key,
};
pub use range::AudioRange;
pub use sample_provider::*;

/// Gain multiplier applied for each blocking collider surface along the segment.
const OCCLUSION_GAIN_PER_SURFACE: f32 = 0.5;
/// Maximum blocking surfaces counted; the gain floors at `0.5^4 = 0.0625`.
const MAX_OCCLUSION_SURFACES: usize = 4;
/// Maximum genuine blocking hits accepted for one occlusion segment before
/// saturation. Own-owner and endpoint-containing colliders are excluded before
/// this ceiling counts, so surrounding geometry does not consume it.
const MAX_OCCLUSION_HITS: usize = 64;
/// Endpoint margin (meters) trimmed from both ends of the occlusion segment.
const OCCLUSION_ENDPOINT_EPSILON: f64 = 1.0e-3;
/// Attenuation per solid voxel on the voxel DDA segment, in dB. One 1 m solid
/// voxel is about `10^(-18/20) = 0.126` linear gain, stronger than one
/// scene-static collider surface (`0.5`), so voxel occlusion is not masked by
/// the `min` combination when both models see the same authored wall.
pub const VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL: f32 = 18.0;
/// Maximum voxel DDA steps per source/listener segment; longer segments stop
/// after this bound and only count solid voxels visited within it.
pub const VOXEL_OCCLUSION_MAX_STEPS: u32 = 32;
/// Maximum cached authored `SceneVoxels` worlds retained per thread.
pub const VOXEL_SNAPSHOT_CACHE_ENTRIES: usize = 4;

/// Observable counters for the thread-local authored-voxel snapshot cache.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoxelSnapshotCacheStats {
    /// Successful `SceneVoxels::snapshot` builds (cache misses).
    pub builds: u64,
    /// Extractions that reused a cached world with an unchanged voxel key.
    pub reuses: u64,
    /// Cached worlds evicted because the per-thread entry cap was reached.
    pub evictions: u64,
    /// Current number of cached worlds.
    pub entries: usize,
}

/// Everything `SceneVoxels::snapshot` reads from a `VoxelCell` owner. Transform
/// and component bits are included so moving/activating a cell, changing its
/// collider or adding a component that makes the cell invalid all invalidate
/// the cached world; unrelated scene transforms do not.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct VoxelCellKey {
    node: NodeId,
    translation: [u32; 3],
    rotation: [u32; 4],
    scale: [u32; 3],
    active: bool,
    box_collider: Option<[u32; 3]>,
    forbidden_components: u8,
}

impl VoxelCellKey {
    fn capture(scene: &SceneGraph, node: NodeId) -> Option<Self> {
        let local = scene.local(node).ok()?;
        let parent = scene.parent(node).ok()?;
        let box_collider = scene
            .component::<BoxCollider>(node)
            .ok()
            .flatten()
            .map(|collider| collider.half_extents.map(f32::to_bits));
        let forbidden = |present: bool, bit: u8| if present { bit } else { 0 };
        let forbidden_components = forbidden(parent.is_some(), 1)
            | forbidden(
                scene
                    .component::<CharacterBody>(node)
                    .ok()
                    .flatten()
                    .is_some(),
                2,
            )
            | forbidden(
                scene
                    .component::<KinematicBody>(node)
                    .ok()
                    .flatten()
                    .is_some(),
                4,
            )
            | forbidden(
                scene.component::<LiquidBody>(node).ok().flatten().is_some(),
                8,
            )
            | forbidden(
                scene
                    .component::<AngularMotion>(node)
                    .ok()
                    .flatten()
                    .is_some(),
                16,
            )
            | forbidden(
                scene
                    .component::<RigidBody3D>(node)
                    .ok()
                    .flatten()
                    .is_some(),
                32,
            );
        Some(Self {
            node,
            translation: local.translation.to_array().map(f32::to_bits),
            rotation: local.rotation.to_array().map(f32::to_bits),
            scale: local.scale.to_array().map(f32::to_bits),
            active: scene.active_self(node).ok()?,
            box_collider,
            forbidden_components,
        })
    }
}
fn voxel_cell_key(scene: &SceneGraph) -> Option<Vec<VoxelCellKey>> {
    let mut cells = Vec::new();
    for (node, _) in scene.components::<VoxelCell>() {
        cells.push(VoxelCellKey::capture(scene, node)?);
    }
    (!cells.is_empty()).then_some(cells)
}

struct VoxelSnapshotCache {
    entries: HashMap<Vec<VoxelCellKey>, Arc<SceneVoxels>>,
    order: VecDeque<Vec<VoxelCellKey>>,
    stats: VoxelSnapshotCacheStats,
}

impl VoxelSnapshotCache {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            stats: VoxelSnapshotCacheStats::default(),
        }
    }
    fn insert(&mut self, key: Vec<VoxelCellKey>, value: Arc<SceneVoxels>) {
        while self.entries.len() >= VOXEL_SNAPSHOT_CACHE_ENTRIES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if self.entries.remove(&oldest).is_some() {
                self.stats.evictions = self.stats.evictions.saturating_add(1);
            }
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, value);
        self.stats.builds = self.stats.builds.saturating_add(1);
        self.stats.entries = self.entries.len();
    }
    fn stats(&self) -> VoxelSnapshotCacheStats {
        VoxelSnapshotCacheStats {
            entries: self.entries.len(),
            ..self.stats
        }
    }
}

thread_local! {
    static VOXEL_SNAPSHOT_CACHE: RefCell<VoxelSnapshotCache> =
        RefCell::new(VoxelSnapshotCache::new());
}

/// Returns thread-local authored-voxel snapshot cache counters. The cache is
/// keyed by a structural fingerprint of every `VoxelCell` owner (identity,
/// transform, activity, collider and invalidating components), so an unchanged
/// scene reuses the built world across extractions while any voxel-cell edit,
/// activation, insertion, removal or checkpoint-restored state invalidates it.
#[must_use]
pub fn voxel_snapshot_cache_stats() -> VoxelSnapshotCacheStats {
    VOXEL_SNAPSHOT_CACHE.with(|cache| cache.borrow().stats())
}

#[cfg(test)]
pub(crate) fn reset_voxel_snapshot_cache() {
    VOXEL_SNAPSHOT_CACHE.with(|cache| {
        *cache.borrow_mut() = VoxelSnapshotCache::new();
    });
}
fn scene_voxel_snapshot(scene: &SceneGraph) -> Option<Arc<SceneVoxels>> {
    let key = voxel_cell_key(scene)?;
    let hit = VOXEL_SNAPSHOT_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(found) = cache.entries.get(&key) {
            let found = Arc::clone(found);
            cache.stats.reuses = cache.stats.reuses.saturating_add(1);
            Some(found)
        } else {
            None
        }
    });
    if let Some(found) = hit {
        return Some(found);
    }
    let snapshot = Arc::new(SceneVoxels::snapshot(scene).ok()?);
    VOXEL_SNAPSHOT_CACHE.with(|cache| cache.borrow_mut().insert(key, Arc::clone(&snapshot)));
    Some(snapshot)
}

/// Minimum authored reverb room extent per axis in meters.
pub const AUDIO_REVERB_MIN_ROOM_M: f32 = 1.0;
/// Maximum authored reverb room extent per axis in meters.
pub const AUDIO_REVERB_MAX_ROOM_M: f32 = 20.0;
/// Minimum authored mean absorption coefficient for a reverb room.
pub const AUDIO_REVERB_MIN_ABSORPTION: f32 = 0.1;
/// Maximum authored mean absorption coefficient for a reverb room.
pub const AUDIO_REVERB_MAX_ABSORPTION: f32 = 0.9;
/// Maximum authored reverb-zone falloff distance in meters.
pub const AUDIO_REVERB_MAX_FALLOFF_M: f32 = 100.0;
/// Default inner cone angle in degrees.
pub const AUDIO_CONE_DEFAULT_INNER_DEGREES: f32 = 90.0;
/// Default outer cone angle in degrees.
pub const AUDIO_CONE_DEFAULT_OUTER_DEGREES: f32 = 180.0;
/// Default gain beyond the outer cone.
pub const AUDIO_CONE_DEFAULT_OUTER_GAIN: f32 = 0.5;
/// Minimum authored [`AudioSource::pitch`] (Unity-like playback speed range).
pub const AUDIO_SOURCE_PITCH_MIN: f32 = 0.01;
/// Maximum authored [`AudioSource::pitch`].
pub const AUDIO_SOURCE_PITCH_MAX: f32 = 3.0;
/// Default authored [`AudioSource::priority`] (`0` = highest priority, `256` =
/// lowest; Unity's default is `128`).
pub const AUDIO_SOURCE_PRIORITY_DEFAULT: u16 = 128;
/// Lowest-priority authored [`AudioSource::priority`] value (inclusive).
pub const AUDIO_SOURCE_PRIORITY_MAX: u16 = 256;
/// Minimum authored [`AudioSource::pan_stereo`] (`-1.0` = full left).
pub const AUDIO_SOURCE_PAN_STEREO_MIN: f32 = -1.0;
/// Maximum authored [`AudioSource::pan_stereo`] (`1.0` = full right).
pub const AUDIO_SOURCE_PAN_STEREO_MAX: f32 = 1.0;
/// Lower bound (inclusive) of an authored [`AudioSource::spatial_blend`] weight.
pub const AUDIO_SOURCE_SPATIAL_BLEND_MIN: f32 = 0.0;
/// Upper bound (inclusive) of an authored [`AudioSource::spatial_blend`] weight.
pub const AUDIO_SOURCE_SPATIAL_BLEND_MAX: f32 = 1.0;
/// Minimum authored [`AudioSource::spread`] in degrees (`0.0` = point source).
pub const AUDIO_SOURCE_SPREAD_MIN: f32 = 0.0;
/// Maximum authored [`AudioSource::spread`] in degrees (`360.0` = equal-level
/// diffuse stereo image).
pub const AUDIO_SOURCE_SPREAD_MAX: f32 = 360.0;
/// Minimum authored [`AudioSource::doppler_level`] (`0.0` = Doppler disabled).
pub const AUDIO_SOURCE_DOPPLER_LEVEL_MIN: f32 = 0.0;
/// Maximum authored [`AudioSource::doppler_level`] (`1.0` = full acoustic shift).
pub const AUDIO_SOURCE_DOPPLER_LEVEL_MAX: f32 = 1.0;
/// Minimum authored [`AudioSource::rolloff_factor`] power-law exponent (`0.1`
/// = a very slow fade; `1.0` is the exact legacy curve).
pub const AUDIO_SOURCE_ROLLOFF_FACTOR_MIN: f32 = 0.1;
/// Maximum authored [`AudioSource::rolloff_factor`] power-law exponent (`10.0`
/// = a very steep fade).
pub const AUDIO_SOURCE_ROLLOFF_FACTOR_MAX: f32 = 10.0;
/// Maximum number of uniformly spaced anchors in an authored
/// [`AudioSource::rolloff_custom_curve`] (`32`).
pub const AUDIO_ROLLOFF_CUSTOM_CURVE_MAX_ANCHORS: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct AudioSourceSnapshot {
    pub owner: NodeId,
    pub descriptor: AudioSource,
    pub active: bool,
    pub position: [f32; 3],
    /// Normalized world-space forward axis (source local `-Z`) after the source
    /// node's world transform, or `None` when the forward vector is degenerate
    /// (for example zero scale) or nonfinite. Runtime cone gain stays `1.0` when
    /// this is `None`.
    pub forward: Option<[f32; 3]>,
    /// Directional cone on the same owner, or `None` for a full sphere.
    pub cone: Option<AudioCone>,
    /// Combined occlusion gain in `[0, 1]` from scene-static raycasts and the
    /// optional voxel-world DDA, taking the minimum of the two models. `1.0` for
    /// clear line of sight, non-spatial or inactive sources, a missing listener,
    /// degenerate zero-distance, or a fallback. Active spatial sources with a
    /// listener multiply the static gain by `0.5` per blocking collider surface
    /// (four-surface `0.0625` floor) and combine it by minimum with the voxel
    /// gain (`10^(-18 * solid_voxels / 20)` for up to 32 DDA steps) when a voxel
    /// world is available. The runtime also derives its occlusion muffle
    /// low-pass cutoff from this combined gain.
    pub occlusion_gain: f32,
    /// Derived front/back + elevation pinna cutoff in Hz, or `None` for the
    /// exact level front-hemisphere/center/non-spatial/listenerless bypass.
    pub pinna_cutoff_hz: Option<f32>,
    /// Front/back spectral-notch mix depth in `[0, 0.9]` (`0.0` = bypass).
    pub pinna_notch_depth: f32,
    /// Signed elevation ITD offset in seconds (`±0.00012`), added to the
    /// horizontal Woodworth ITD; `0.0` for level/bypass geometry.
    pub pinna_elevation_itd_seconds: f32,
    /// Signed elevation ILD magnitude in dB (`±1.5`); positive attenuates the
    /// far ear, negative the near ear; `0.0` for level/bypass geometry.
    pub pinna_elevation_ild_db: f32,
    /// Per-source post-mix reverb send echoed from the descriptor.
    pub reverb_send: f32,
    /// Effective per-source post-mix reverb send applied by the runtime
    /// (`descriptor.effective_reverb_send()`): `reverb_send * reverb_zone_mix`,
    /// or `0.0` when `bypass_reverb_zones` / `bypass_listener_effects` is set.
    pub effective_reverb_send: f32,
    /// Product of the effective mixer group gains along this source's chain
    /// (including the selected snapshot's overrides), or `1.0` for legacy
    /// sources without [`AudioSource::mixer_group`]. The effective linear
    /// source gain is `descriptor.gain * mixer_gain`; muting still drives the
    /// runtime voice gain to zero without changing this product.
    pub mixer_gain: f32,
    /// Effective output bus for runtime routing: the root mixer group's `bus`
    /// when `descriptor.mixer_group` is set, otherwise the descriptor's legacy
    /// `bus`. Both the authored `descriptor.bus` and this routed bus are
    /// validated against the runtime bus count.
    pub output_bus: u16,
    /// Optional playable sub-range (`game.audio-range.v1`) attached to this
    /// source owner, in absolute clip seconds; `None` for legacy full-clip
    /// playback. Descriptor validity (finite, ordered, bounded) is enforced at
    /// extraction; the runtime additionally checks it against the resolved clip
    /// duration and clamps with the same frame-rounding rules as the mixer.
    pub range: Option<AudioRange>,
    /// Authored Unity-style source filter chain on the same owner, processed
    /// before the spatial propagation chain in the fixed order distortion →
    /// low-pass → high-pass → chorus → echo → per-voice reverb filter. Default
    /// (all `None`) is the exact legacy bypass for sources without filter
    /// components. A non-empty low-pass `custom_cutoff_curve` travels here as
    /// authored anchors with `applied_cutoff_hz: None`; the runtime resolves
    /// the distance-dependent cutoff on every synchronize.
    pub filters: AudioFilterSettings,
    /// Ordered playback asset keys. Legacy sources without a container carry
    /// exactly `[descriptor.asset]`; a same-owner
    /// `game.audio-random-container.v1` carries its authored variant list
    /// (all of which hosts must decode). Selection replaces the descriptor
    /// asset at playback time, so `descriptor.asset` is not necessarily part
    /// of this list for a container source; a provider source carries none.
    pub playback_assets: Vec<String>,
    /// Validated snapshot of the same-owner `game.audio-random-container.v1`
    /// descriptor, or `None` for legacy single-asset playback.
    pub random_container: Option<AudioRandomContainerElement>,
    /// Validated same-owner `game.audio-sample-provider.v1`, which overrides the asset.
    pub sample_provider: Option<AudioSampleProviderElement>,
    /// Nearest-direction HRTF selection from the active listener's enabled
    /// profile (`game.audio-hrtf-profile.v1`), with the authored (unblended)
    /// per-ear taps; `None` when no listener profile matches. The runtime
    /// installs `blend_hrtf_taps(cue, spatial_weight)` only for effective
    /// spatial weight `> 0`; weight `1` uses the taps unchanged.
    pub hrtf: Option<AudioHrtfCue>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioListenerSnapshot {
    pub position: [f32; 3],
    /// Normalized listener right axis (local `+X`).
    pub right: [f32; 3],
    /// Normalized listener forward axis (local `-Z`, matching camera/glTF).
    pub forward: [f32; 3],
    /// Normalized listener up axis (local `+Y`).
    pub up: [f32; 3],
    pub temperature_c: f32,
    pub humidity_percent: f32,
    pub pressure_kpa: f32,
    /// Authored master listener volume in `[0, 1]` (default/legacy `1.0`).
    pub volume: f32,
    /// Authored listener pause (default/legacy `false`): the runtime freezes
    /// playback without losing cursors or filter/timeline state.
    pub pause: bool,
    /// Authored metadata-only listener `velocity_update_mode` (default `Auto`).
    pub velocity_update_mode: AudioVelocityUpdateMode,
}
impl AudioListenerSnapshot {
    /// Whether the carried atmosphere and listener volume are finite and
    /// within authored bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        atmosphere_valid(self.temperature_c, self.humidity_percent, self.pressure_kpa)
            && self.volume.is_finite()
            && (0.0..=1.0).contains(&self.volume)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct SceneAudioSnapshot {
    pub listener: Option<AudioListenerSnapshot>,
    pub buses: Vec<AudioBus>,
    /// Reverb configuration selected from the active [`AudioReverb`] zone with
    /// the smallest volume containing the active listener, or `None` when no
    /// listener or no active zone contains it. Shared by spatial and non-spatial
    /// sources.
    pub reverb: Option<ReverbSettings>,
    pub sources: Vec<AudioSourceSnapshot>,
    /// Active, validated mixer groups in parent-before-child order (empty for
    /// legacy scenes without `game.audio-mixer-group.v1`).
    pub mixer_groups: Vec<AudioMixerGroupSnapshot>,
    /// Active mixer snapshot definitions sorted by name.
    pub mixer_snapshots: Vec<AudioMixerSnapshotDefinition>,
    /// Active mixer snapshot selection, if any.
    pub mixer_selection: Option<AudioMixerSnapshotSelection>,
    /// Active, enabled sidechain duck definitions sorted by name (empty for
    /// legacy scenes without `game.audio-mixer-duck.v1`).
    pub mixer_ducks: Vec<AudioMixerDuckSnapshot>,
    /// Validated, enabled HRTF profile of the active listener, if any.
    pub hrtf_profile: Option<AudioHrtfProfileElement>,
}
impl SceneAudioSnapshot {
    /// Shared desktop limit for all distinct resident clips at the mixer rate.
    pub const MAX_CLIP_FRAMES: usize = 480_000;

    /// Plans imports before decoding, including inactive owners that may resume.
    /// Every entry of [`AudioSourceSnapshot::playback_assets`] is planned (all
    /// random-container variants, or the legacy single authored asset), so
    /// hosts decode every clip selection can reach.
    /// # Errors
    /// Rejects unsupported desktop buses and inconsistent settings for a shared clip.
    pub fn import_recipes(
        &self,
    ) -> Result<std::collections::BTreeMap<voxy_assets::AssetId, Option<String>>, GameplayError>
    {
        let mut recipes = std::collections::BTreeMap::new();
        for source in &self.sources {
            let descriptor = &source.descriptor;
            if source.output_bus >= 16 {
                return Err("play audio bus must be below 16".into());
            }
            if source.sample_provider.is_some() {
                continue;
            }
            // Plan every playback variant (random-container assets or the
            // legacy authored asset) so hosts decode all of them up front.
            let playback_assets: &[String] = if source.playback_assets.is_empty() {
                std::slice::from_ref(&descriptor.asset)
            } else {
                &source.playback_assets
            };
            for asset in playback_assets {
                if recipes
                    .insert(
                        voxy_assets::AssetId(asset.clone()),
                        descriptor.import_settings.clone(),
                    )
                    .is_some_and(|previous| previous != descriptor.import_settings)
                {
                    return Err("conflicting audio settings for one logical asset".into());
                }
            }
        }
        Ok(recipes)
    }
}

struct ReverbZone {
    owner: NodeId,
    descriptor: AudioReverb,
    center: [f32; 3],
    volume: f64,
}

/// Validates every authored reverb descriptor and collects active zones with
/// finite world geometry. Inactive zones are ignored after descriptor
/// validation; zone bounds are axis-aligned world-space `room_size` boxes
/// centered on each owner's world translation (rotation and scale are ignored).
fn active_reverb_zones(scene: &SceneGraph) -> Result<Vec<ReverbZone>, GameplayError> {
    let mut zones = Vec::new();
    for (owner, descriptor) in scene.components::<AudioReverb>() {
        if !descriptor.valid() {
            return Err("invalid game.audio-reverb.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        let world = scene.world_matrix(owner)?;
        let center = world.transform_point3(Vec3::ZERO);
        if !world.is_finite() || !center.is_finite() {
            return Err("invalid audio reverb zone geometry".into());
        }
        // `preset` overrides every raw field: zone bounds, volume and selected
        // settings all come from the effective descriptor.
        let descriptor = descriptor.effective();
        let volume = f64::from(descriptor.room_size[0])
            * f64::from(descriptor.room_size[1])
            * f64::from(descriptor.room_size[2]);
        zones.push(ReverbZone {
            owner,
            descriptor,
            center: center.to_array(),
            volume,
        });
    }
    Ok(zones)
}

/// Selects reverb for the active listener. Containing zones win unchanged
/// (smallest volume, then lower owner [`NodeId`]). If none contains the
/// listener, zones with `falloff > 0` whose expanded AABB admits the listener
/// compete by smallest normalized outside distance `d / falloff` (ties: smaller
/// volume, then lower owner); the selected zone's wet is blended by
/// `1 - smoothstep(t)` and anything with `t >= 1` is dry (`None`).
fn select_reverb_zone(
    zones: &[ReverbZone],
    listener_position: Option<[f32; 3]>,
) -> Result<Option<ReverbSettings>, GameplayError> {
    let Some(listener_position) = listener_position else {
        return Ok(None);
    };
    let listener = listener_position.map(f64::from);
    let mut selected: Option<(f64, NodeId, &ReverbZone)> = None;
    for zone in zones {
        let center = zone.center.map(f64::from);
        let half = zone.descriptor.room_size.map(|size| f64::from(size) * 0.5);
        let inside = (0..3).all(|axis| (listener[axis] - center[axis]).abs() <= half[axis]);
        if !inside {
            continue;
        }
        let take = match selected {
            None => true,
            Some((best_volume, best_owner, _)) => match zone.volume.total_cmp(&best_volume) {
                std::cmp::Ordering::Less => true,
                std::cmp::Ordering::Equal => zone.owner < best_owner,
                std::cmp::Ordering::Greater => false,
            },
        };
        if take {
            selected = Some((zone.volume, zone.owner, zone));
        }
    }
    if let Some((_, _, zone)) = selected {
        return Ok(Some(zone.descriptor.settings()?));
    }
    // No zone contains the listener; consider falloff-expanded AABBs. Candidate
    // selection is by normalized outside distance, then volume, then owner.
    let mut falloff_selected: Option<(f64, f64, NodeId, &ReverbZone)> = None;
    for zone in zones {
        let falloff = f64::from(zone.descriptor.falloff);
        if falloff <= 0.0 {
            continue;
        }
        let center = zone.center.map(f64::from);
        let half = zone.descriptor.room_size.map(|size| f64::from(size) * 0.5);
        let expanded =
            (0..3).all(|axis| (listener[axis] - center[axis]).abs() <= half[axis] + falloff);
        if !expanded {
            continue;
        }
        let outside_sq: f64 = (0..3)
            .map(|axis| {
                ((listener[axis] - center[axis]).abs() - half[axis])
                    .max(0.0)
                    .powi(2)
            })
            .sum();
        let distance = outside_sq.sqrt();
        if !distance.is_finite() {
            continue;
        }
        let normalized = distance / falloff;
        let take = match falloff_selected {
            None => true,
            Some((best_normalized, best_volume, best_owner, _)) => {
                match normalized.total_cmp(&best_normalized) {
                    std::cmp::Ordering::Less => true,
                    std::cmp::Ordering::Equal => match zone.volume.total_cmp(&best_volume) {
                        std::cmp::Ordering::Less => true,
                        std::cmp::Ordering::Equal => zone.owner < best_owner,
                        std::cmp::Ordering::Greater => false,
                    },
                    std::cmp::Ordering::Greater => false,
                }
            }
        };
        if take {
            falloff_selected = Some((normalized, zone.volume, zone.owner, zone));
        }
    }
    let Some((normalized, _, _, zone)) = falloff_selected else {
        return Ok(None);
    };
    // Candidate AABBs include expanded-box corners whose Euclidean outside
    // distance exceeds falloff; those are dry at/after `t == 1`.
    if normalized >= 1.0 {
        return Ok(None);
    }
    let smoothstep = normalized * normalized * (3.0 - 2.0 * normalized);
    let weight = 1.0 - smoothstep;
    let effective_wet = (f64::from(zone.descriptor.wet) * weight) as f32;
    if !effective_wet.is_finite() || effective_wet <= 0.0 {
        return Ok(None);
    }
    Ok(Some(zone.descriptor.settings_with_wet(effective_wet)?))
}

/// Extracts owned data without keeping references to the live graph. Inactive
/// sources remain present so an audio owner can pause rather than restart them.
/// Sources are ordered by owner ID so occlusion work and results are deterministic.
///
/// Occlusion policy:
/// - Only active spatial sources with an active listener are cast; everything
///   else keeps `occlusion_gain == 1.0`.
/// - The listener-to-source segment trims `1 mm` from both ends, so separations
///   at or below that are treated as clear. Rays use `solid = false` and the
///   shared bounded snapshot (`MAX_COLLIDERS` active `BoxCollider` and
///   `CharacterBody` owners at authored scene poses; accepted solver poses are
///   not consulted, and `MAX_QUERIES` collider scans are shared across the
///   extraction).
/// - Colliders owned by the listener or source, and colliders whose box contains
///   either endpoint point, are excluded before hit counting, so the per-ray hit
///   ceiling counts only genuine blockers. `started_inside` and endpoint-distance
///   checks remain as defensive filters. Colliders outside the open segment
///   (behind either endpoint or beyond the source) never hit.
/// - Each remaining blocking collider multiplies the gain by `0.5`, capped at
///   four surfaces. More than `MAX_OCCLUSION_HITS` genuine hits saturates at the
///   floor.
/// - If the query snapshot cannot be built (malformed colliders/characters,
///   collider capacity, unsupported coordinates), or a ray fails for budget or
///   geometry reasons, the affected sources keep gain `1.0` instead of failing
///   audio extraction.
/// - Voxel occlusion then runs for the same active spatial sources whenever a
///   voxel world is available: `trace_voxel_occlusion_gain` marches the
///   listener-to-source voxel DDA for at most [`VOXEL_OCCLUSION_MAX_STEPS`]
///   steps and counts loaded solid (`CollisionShape::FullCube`) cells, excluding
///   the listener/source endpoint cells to mirror the static policy. Each solid
///   voxel adds [`VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL`] dB. Unloaded/unavailable
///   cells are treated as non-solid, and DDA/coordinate failures fall back to
///   gain `1.0`. The voxel gain is combined with the scene-static gain by
///   minimum, so whichever model reports stronger occlusion wins without
///   double-attenuating the same wall; the pass still runs when the static
///   query failed. [`extract_scene_audio`] automatically uses the scene's
///   authored [`crate::VoxelCell`] world when any cell exists (falling back to
///   the static result if that world cannot be built); hosts with a larger
///   external `voxy_world::World` can pass it to
///   [`extract_scene_audio_with_voxel_world`]. An explicit world takes
///   precedence over authored cells. Voxel work is bounded by the 128-cell/
///   8-chunk [`crate::SceneVoxels`] budget, the per-source step cap and the
///   source capacity.
/// - Each active spatial source with an active listener also carries a
///   front/back + elevation pinna cutoff (`pinna_cutoff_hz`) derived from
///   [`source_pinna_cutoff_hz`]; front-hemisphere/side/center geometry,
///   non-spatial sources and listenerless scenes carry `None` (exact bypass).
///   Authored voxel worlds are reused from a bounded thread-local cache keyed
///   by node identity, local transform bits, activity, collider extents and
///   invalidating components; explicit worlds bypass the cache.
/// # Errors
/// Rejects invalid descriptors, capacity, competing active listeners or invalid
/// world geometry. Missing listeners are explicit rather than a guessed camera.
/// Every active [`AudioReverb`] owner is a zone centered at its world translation
/// with axis-aligned `room_size` bounds in world meters (owner rotation and scale
/// do not transform the bounds; parent translation still moves the center). The
/// active listener selects the smallest-volume active zone containing it, with
/// ties broken by lower owner [`NodeId`]; outside all zones, `falloff > 0` zones
/// whose expanded bounds admit the listener contribute wet attenuated by
/// `1 - smoothstep(d / falloff)`, and beyond falloff (or without an active
/// listener) the snapshot has no reverb. Inactive zones are ignored, invalid zone
/// descriptors fail extraction consistently, and active zone owners must have
/// finite world geometry. A zone's optional `preset` overrides all raw fields
/// (including validation) before bounds, volume, falloff and settings are
/// resolved through [`AudioReverb::effective`].
/// [`AudioCone`] descriptors are validated for every owner, but only cones on an
/// [`AudioSource`] owner are copied into that source's snapshot. A source whose
/// world-space forward is degenerate or nonfinite keeps `forward == None`, which
/// the runtime treats as a full sphere rather than failing extraction.
/// [`AudioRange`] descriptors (`game.audio-range.v1`) are validated for every
/// owner; malformed descriptors and ranges on owners without an [`AudioSource`]
/// fail extraction (and therefore shared authoring validation). Valid ranges on
/// source owners are copied into [`AudioSourceSnapshot::range`]; the runtime
/// additionally checks them against the resolved clip duration.
///
/// [`AudioLocalizedClip`] descriptors (`game.audio-localized-clip.v1`) are
/// validated for every owner, including inactive ones: the key must be a valid
/// localization key and the owner must also carry an [`AudioSource`]. When an
/// active [`crate::LocalizationAssetTable`] exists, the key is resolved through
/// the active [`crate::LocalizationLocale`] → fallback → default chain and the
/// resolved clip asset replaces only the snapshot copy of
/// [`AudioSourceSnapshot::descriptor`]. Missing keys, translations or an
/// inactive asset table keep the authored asset, and the authored scene is
/// never mutated. The asset table is scene-wide: [`crate::LocalizationLocale::table`]
/// selects only text tables and `pseudo` never rewrites clip asset keys (the
/// selector's `locale` and `fallback_locales` still drive asset lookup).
///
/// `max_sources` caps the number of authored [`AudioSource`] owners in the
/// snapshot (an error when exceeded); it is not the runtime voice capacity.
/// Hosts using `SceneAudioRuntime` priority admission may pass a limit at
/// least the authored source count (the shared host budget is `128`) while
/// constructing the runtime with a smaller `capacity`, so an over-capacity
/// snapshot is resolved by stealing/deferral instead of failing extraction.
/// No separate authored-cap extraction entry point is required: `max_sources`
/// already separates the authored snapshot ceiling from the mixer voice seats.
pub fn extract_scene_audio(
    scene: &SceneGraph,
    max_sources: usize,
) -> Result<SceneAudioSnapshot, GameplayError> {
    extract_scene_audio_impl(scene, max_sources, None, None)
}

/// Like [`extract_scene_audio`], but a host with an external voxel world (for
/// example terrain chunks outside the scene graph) may supply it for occlusion.
/// `Some(world)` takes precedence over authored [`crate::VoxelCell`] geometry;
/// `None` auto-detects the scene's authored voxel cells. Missing or malformed
/// worlds fall back to the scene-static occlusion result.
/// # Errors
/// Same as [`extract_scene_audio`]; voxel world failures never fail extraction.
pub fn extract_scene_audio_with_voxel_world(
    scene: &SceneGraph,
    max_sources: usize,
    voxel_world: Option<&World>,
) -> Result<SceneAudioSnapshot, GameplayError> {
    extract_scene_audio_impl(scene, max_sources, voxel_world, None)
}

/// Like [`extract_scene_audio_with_voxel_world`], but reuses a bounded
/// per-host external-world occlusion cache across ticks.
///
/// `world_revision` is a host-provided monotonic content revision: the cache
/// clears all entries when it changes (the next extraction re-runs every DDA
/// for that world) and reuses a cached listener→source gain while the revision
/// and both exact positions are unchanged. The host must bump the revision for
/// every world mutation (block edits, explosions, water/streaming residency
/// changes, world replacement); otherwise stale gains may be reused. Authoring
/// `VoxelCell` scenes never touch this cache. Scene-static occlusion still runs
/// first and combines by minimum, so the cache stores only the external DDA
/// gain.
pub fn extract_scene_audio_with_voxel_world_cached(
    scene: &SceneGraph,
    max_sources: usize,
    world: &World,
    world_revision: u64,
    cache: &mut ExternalVoxelOcclusionCache,
) -> Result<SceneAudioSnapshot, GameplayError> {
    extract_scene_audio_impl(
        scene,
        max_sources,
        Some(world),
        Some((cache, world_revision)),
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "one extraction pass validates descriptors, atmosphere, cone, pinna, reverb and combined static/voxel occlusion"
)]
fn extract_scene_audio_impl(
    scene: &SceneGraph,
    max_sources: usize,
    voxel_world: Option<&World>,
    external_cache: Option<(&mut ExternalVoxelOcclusionCache, u64)>,
) -> Result<SceneAudioSnapshot, GameplayError> {
    validate_localization_metadata(scene)?;
    let mut buses = Vec::new();
    for (owner, descriptor) in scene.components::<AudioBus>() {
        if !descriptor.valid() {
            return Err("invalid scene audio bus".into());
        }
        if scene.active_in_hierarchy(owner)? {
            if buses.iter().any(|old: &AudioBus| old.bus == descriptor.bus) {
                return Err("multiple active owners of audio bus".into());
            }
            buses.push(*descriptor);
        }
    }
    let zones = active_reverb_zones(scene)?;
    for (owner, descriptor) in scene.components::<AudioCone>() {
        if !descriptor.valid() {
            return Err(format!("invalid game.audio-cone.v1 descriptor on {owner:?}").into());
        }
    }
    for (owner, descriptor) in scene.components::<AudioRange>() {
        if !descriptor.valid() {
            return Err(format!("invalid game.audio-range.v1 descriptor on {owner:?}").into());
        }
        if scene.component::<AudioSource>(owner)?.is_none() {
            return Err(format!(
                "game.audio-range.v1 requires a game.audio-source.v1 owner ({owner:?})"
            )
            .into());
        }
    }
    for (owner, descriptor) in scene.components::<AudioRandomContainerElement>() {
        if !descriptor.valid() {
            return Err(
                format!("invalid game.audio-random-container.v1 descriptor on {owner:?}").into(),
            );
        }
        if scene.component::<AudioSource>(owner)?.is_none() {
            return Err(format!(
                "game.audio-random-container.v1 requires a same-owner game.audio-source.v1 ({owner:?})"
            )
            .into());
        }
    }
    let sample_providers = sample_provider::validate_sample_providers(scene)?;
    hrtf::validate_hrtf_descriptors(scene)?;
    filters::validate_filter_descriptors(scene)?;
    validate_listener_descriptors(scene)?;
    let mut listeners = scene.active_components::<AudioListener>();
    let mut listener_owner = None;
    let listener = listeners
        .next()
        .map(
            |(owner, descriptor)| -> Result<AudioListenerSnapshot, GameplayError> {
                listener_owner = Some(owner);
                let world = scene.world_matrix(owner)?;
                let position = world.transform_point3(Vec3::ZERO);
                let right = world.transform_vector3(Vec3::X);
                let forward = world.transform_vector3(Vec3::NEG_Z);
                let up = world.transform_vector3(Vec3::Y);
                if !position.is_finite()
                    || !right.is_finite()
                    || !right.length_squared().is_finite()
                    || right.length_squared() <= 1e-12
                    || !forward.is_finite()
                    || !forward.length_squared().is_finite()
                    || forward.length_squared() <= 1e-12
                    || !up.is_finite()
                    || !up.length_squared().is_finite()
                    || up.length_squared() <= 1e-12
                {
                    return Err("invalid audio listener geometry".into());
                }
                Ok(AudioListenerSnapshot {
                    position: position.to_array(),
                    right: right.normalize().to_array(),
                    forward: forward.normalize().to_array(),
                    up: up.normalize().to_array(),
                    temperature_c: descriptor.temperature_c,
                    humidity_percent: descriptor.humidity_percent,
                    pressure_kpa: descriptor.pressure_kpa,
                    volume: descriptor.volume,
                    pause: descriptor.pause,
                    velocity_update_mode: descriptor.velocity_update_mode,
                })
            },
        )
        .transpose()?;
    if listeners.next().is_some() {
        return Err("multiple active audio listeners".into());
    }
    let hrtf_profile = match listener_owner {
        Some(owner) => scene
            .component::<AudioHrtfProfileElement>(owner)?
            .filter(|profile| profile.enabled)
            .cloned(),
        None => None,
    };
    let reverb = select_reverb_zone(&zones, listener.map(|listener| listener.position))?;
    let mixer = mixer::resolve_mixer(scene)?;
    let mut sources = Vec::new();
    for (owner, descriptor) in scene.components::<AudioSource>() {
        if sources.len() >= max_sources {
            return Err("scene audio source capacity exceeded".into());
        }
        let sample_provider = sample_providers.get(&owner).copied();
        if !descriptor.valid_with_sample_provider(sample_provider.is_some()) {
            return Err(format!("invalid audio source {owner:?} (game.audio-source.v1)").into());
        }
        if descriptor.mixer_group.is_some() && descriptor.bus >= 16 {
            return Err(
                format!("invalid audio source bus {owner:?} (game.audio-source.v1)").into(),
            );
        }
        let mut snapshot_descriptor = descriptor.clone();
        if let Some(localized) = scene.component::<AudioLocalizedClip>(owner)?
            && let Some(asset) =
                crate::localization::resolve_scene_localized_asset(scene, &localized.key)
        {
            asset.clone_into(&mut snapshot_descriptor.asset);
        }
        let (mixer_gain, output_bus) =
            mixer.source_routing(descriptor.mixer_group.as_deref(), descriptor.bus)?;
        let world = scene.world_matrix(owner)?;
        let position = world.transform_point3(Vec3::ZERO);
        if !position.is_finite() {
            return Err("invalid audio source geometry".into());
        }
        let forward = world.transform_vector3(Vec3::NEG_Z);
        let forward = (forward.is_finite() && forward.length_squared() > 1.0e-12)
            .then(|| forward.normalize())
            .filter(|forward| forward.is_finite())
            .map(|forward| forward.to_array());
        let cone = scene.component::<AudioCone>(owner)?.copied();
        let range = scene.component::<AudioRange>(owner)?.copied();
        let random_container = scene
            .component::<AudioRandomContainerElement>(owner)?
            .cloned();
        // Provider clips are synthesized at sync; containers replace the asset at selection.
        let playback_assets = sample_provider::source_playback_assets(
            random_container.as_ref(),
            sample_provider.as_ref(),
            &snapshot_descriptor.asset,
        );
        let filters = filters::source_filter_settings(scene, owner)?;
        let position_array = position.to_array();
        let active = scene.active_in_hierarchy(owner)?;
        let pinna_cue = (descriptor.spatial_weight() > 0.0 && active)
            .then(|| {
                listener.and_then(|listener| {
                    source_pinna_cue(
                        listener.position,
                        listener.right,
                        listener.forward,
                        listener.up,
                        position_array,
                    )
                })
            })
            .flatten();
        let pinna_cutoff_hz = pinna_cue.map(|cue| cue.cutoff_hz);
        let hrtf = if descriptor.spatial {
            source_hrtf_cue(listener, hrtf_profile.as_ref(), position_array)
        } else {
            None
        };
        sources.push(AudioSourceSnapshot {
            owner,
            descriptor: snapshot_descriptor,
            active,
            position: position_array,
            forward,
            cone,
            occlusion_gain: 1.0,
            pinna_cutoff_hz,
            pinna_notch_depth: pinna_cue.map_or(0.0, |cue| cue.notch_depth),
            pinna_elevation_itd_seconds: pinna_cue.map_or(0.0, |cue| cue.elevation_itd_seconds),
            pinna_elevation_ild_db: pinna_cue.map_or(0.0, |cue| cue.elevation_ild_db),
            reverb_send: descriptor.reverb_send,
            effective_reverb_send: descriptor.effective_reverb_send(),
            mixer_gain,
            output_bus,
            range,
            filters,
            playback_assets,
            random_container,
            sample_provider,
            hrtf,
        });
    }
    sources.sort_by_key(|source| source.owner);
    apply_occlusion_passes(
        scene,
        listener,
        listener_owner,
        voxel_world,
        external_cache,
        &mut sources,
    );
    Ok(SceneAudioSnapshot {
        listener,
        buses,
        reverb,
        sources,
        mixer_groups: mixer.groups,
        mixer_snapshots: mixer.snapshots,
        mixer_selection: mixer.selection,
        mixer_ducks: mixer.ducks,
        hrtf_profile,
    })
}
fn occlusion_gain_for(blockers: usize) -> f32 {
    let mut gain = 1.0_f32;
    for _ in 0..blockers.min(MAX_OCCLUSION_SURFACES) {
        gain *= OCCLUSION_GAIN_PER_SURFACE;
    }
    gain
}
fn validate_listener_descriptors(scene: &SceneGraph) -> Result<(), GameplayError> {
    for (owner, descriptor) in scene.components::<AudioListener>() {
        if !descriptor.valid() {
            return Err(
                format!("invalid audio listener {owner:?} (game.audio-listener.v1)").into(),
            );
        }
    }
    Ok(())
}
fn occlusion_gain(
    queries: &SceneQueries<'_>,
    budget: &mut SupportQueryBudget,
    contains_point: impl Fn(NodeId, DVec3) -> bool,
    listener: DVec3,
    listener_owner: NodeId,
    source: DVec3,
    source_owner: NodeId,
) -> f32 {
    let delta = source - listener;
    let distance = delta.length();
    if !distance.is_finite() || distance <= OCCLUSION_ENDPOINT_EPSILON {
        return 1.0;
    }
    let max_distance = distance - OCCLUSION_ENDPOINT_EPSILON;
    let direction = delta / distance;
    if max_distance <= 0.0 || !direction.is_finite() {
        return 1.0;
    }
    let ray = RayQuery {
        origin: listener,
        direction,
        max_distance,
        solid: false,
    };
    // Own and endpoint-containing colliders are filtered before hit-cap counting
    // so surrounding geometry cannot exhaust the ceiling or trigger saturation.
    let accept = |owner: NodeId| {
        owner != listener_owner
            && owner != source_owner
            && !contains_point(owner, listener)
            && !contains_point(owner, source)
    };
    let hits = match queries.intersect_ray(ray, budget, MAX_OCCLUSION_HITS, accept) {
        Ok(hits) => hits,
        Err(PhysicsError::Capacity) => return occlusion_gain_for(MAX_OCCLUSION_SURFACES),
        Err(_) => return 1.0,
    };
    let mut blockers = 0_usize;
    for hit in hits {
        // Defensive mirrors of the accept predicate for any accepted hit.
        if hit.started_inside
            || hit.distance <= OCCLUSION_ENDPOINT_EPSILON
            || contains_point(hit.owner, listener)
            || contains_point(hit.owner, source)
        {
            continue;
        }
        blockers += 1;
        if blockers == MAX_OCCLUSION_SURFACES {
            break;
        }
    }
    occlusion_gain_for(blockers)
}
fn apply_occlusion(
    scene: &SceneGraph,
    listener: AudioListenerSnapshot,
    listener_owner: NodeId,
    sources: &mut [AudioSourceSnapshot],
) {
    let Ok(queries) = SceneQueries::from_scene(scene, MAX_COLLIDERS) else {
        return;
    };
    let Ok(mut budget) = SupportQueryBudget::new(MAX_QUERIES) else {
        return;
    };
    let listener_position = DVec3::from_array(listener.position.map(f64::from));
    // Lookup once from the bounded snapshot so per-hit endpoint containment is O(1).
    let collider_boxes: std::collections::HashMap<_, _> = queries.collider_boxes().collect();
    for source in sources {
        if !source.active || source.descriptor.spatial_weight() == 0.0 {
            continue;
        }
        let source_position = DVec3::from_array(source.position.map(f64::from));
        source.occlusion_gain = occlusion_gain(
            &queries,
            &mut budget,
            |owner, point| {
                collider_boxes
                    .get(&owner)
                    .is_some_and(|shape| shape.affine_overlap(point, [DVec3::ZERO; 3]).is_some())
            },
            listener_position,
            listener_owner,
            source_position,
            source.owner,
        );
    }
}
fn voxel_cell(position: [f32; 3]) -> Option<[i32; 3]> {
    const MIN: f64 = -2_147_483_648.0;
    const MAX: f64 = 2_147_483_647.0;
    let mut cell = [0_i32; 3];
    for (index, value) in position.into_iter().enumerate() {
        if !value.is_finite() {
            return None;
        }
        let floored = f64::from(value).floor();
        if !(MIN..=MAX).contains(&floored) {
            return None;
        }
        cell[index] = floored as i32;
    }
    Some(cell)
}
fn voxel_solid(world: &World, cell: [i32; 3]) -> bool {
    let position = VoxelPos {
        x: i64::from(cell[0]),
        y: i64::from(cell[1]),
        z: i64::from(cell[2]),
    };
    matches!(
        world.sample(position),
        Sample::Loaded(block)
            if world
                .registry()
                .get(block)
                .is_some_and(|definition| definition.collision == CollisionShape::FullCube)
    )
}
fn voxel_occlusion_gain(world: &World, listener: [f32; 3], source: [f32; 3]) -> f32 {
    let (Some(listener_cell), Some(source_cell)) = (voxel_cell(listener), voxel_cell(source))
    else {
        return 1.0;
    };
    trace_voxel_occlusion_gain(
        listener,
        source,
        VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL,
        VOXEL_OCCLUSION_MAX_STEPS,
        |cell| cell != listener_cell && cell != source_cell && voxel_solid(world, cell),
    )
    .unwrap_or(1.0)
}
fn apply_voxel_occlusion(
    listener: AudioListenerSnapshot,
    world: &World,
    sources: &mut [AudioSourceSnapshot],
) {
    for source in sources {
        if !source.active || source.descriptor.spatial_weight() == 0.0 {
            continue;
        }
        let gain = voxel_occlusion_gain(world, listener.position, source.position);
        if gain < source.occlusion_gain {
            source.occlusion_gain = gain;
        }
    }
}
fn apply_occlusion_passes(
    scene: &SceneGraph,
    listener: Option<AudioListenerSnapshot>,
    listener_owner: Option<NodeId>,
    voxel_world: Option<&World>,
    mut external_cache: Option<(&mut ExternalVoxelOcclusionCache, u64)>,
    sources: &mut [AudioSourceSnapshot],
) {
    let occludable = listener.is_some()
        && sources
            .iter()
            .any(|source| source.active && source.descriptor.spatial_weight() > 0.0);
    if let (Some(listener), Some(listener_owner)) = (listener, listener_owner)
        && occludable
    {
        apply_occlusion(scene, listener, listener_owner, sources);
    }
    // Build the authored voxel world only when needed: no explicit world, an
    // active spatial source, an active listener and at least one VoxelCell.
    let authored_voxels = if voxel_world.is_none()
        && occludable
        && scene.components::<VoxelCell>().next().is_some()
    {
        scene_voxel_snapshot(scene)
    } else {
        None
    };
    if let Some(listener) = listener {
        if let Some(world) = voxel_world {
            if let Some((cache, revision)) = external_cache.as_mut() {
                apply_voxel_occlusion_cached(listener, world, *revision, cache, sources);
            } else {
                apply_voxel_occlusion(listener, world, sources);
            }
        } else if let Some(world) = authored_voxels.as_deref().map(SceneVoxels::world) {
            apply_voxel_occlusion(listener, world, sources);
        }
    }
}
fn apply_voxel_occlusion_cached(
    listener: AudioListenerSnapshot,
    world: &World,
    revision: u64,
    cache: &mut ExternalVoxelOcclusionCache,
    sources: &mut [AudioSourceSnapshot],
) {
    for source in sources {
        if !source.active || source.descriptor.spatial_weight() == 0.0 {
            continue;
        }
        let gain = cache.occlusion_gain(world, revision, listener.position, source.position);
        if gain < source.occlusion_gain {
            source.occlusion_gain = gain;
        }
    }
}

/// Bounded adapter for a host-owned `voxy_world::World` (for example terrain
/// chunks): computes one listener→source voxel-occlusion gain with at most
/// [`VOXEL_OCCLUSION_MAX_STEPS`] lazily sampled DDA cells and
/// [`VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL`] dB per loaded `FullCube` cell.
/// Endpoint cells are excluded like the scene-static policy; unloaded/
/// unavailable cells and DDA/coordinate failures fall back to `1.0`. Hosts can
/// also pass the same world to [`extract_scene_audio_with_voxel_world`] to apply
/// it to every active spatial source; no terrain-world host in this repository
/// currently mixes audio, so this adapter is the tested integration point for
/// such a host (the browser voxel-terrain demo has no audio runtime).
#[must_use]
pub fn voxel_world_occlusion_gain(world: &World, listener: [f32; 3], source: [f32; 3]) -> f32 {
    voxel_occlusion_gain(world, listener, source)
}

/// Computes the acoustic Doppler pitch multiplier for a source and listener moving in 3D space.
/// Clamps radial speeds to `0.9 * speed_of_sound` and pitch shift to `[0.25, 4.0]` to avoid
/// sonic-boom singularities.
#[must_use]
pub fn compute_doppler_pitch_shift(
    source_pos: [f32; 3],
    source_vel: [f32; 3],
    listener_pos: [f32; 3],
    listener_vel: [f32; 3],
    speed_of_sound: f32,
) -> f32 {
    if !speed_of_sound.is_finite() || speed_of_sound <= 1.0 {
        return 1.0;
    }
    let dir = Vec3::from_array(listener_pos) - Vec3::from_array(source_pos);
    let dist_sq = dir.length_squared();
    if !dist_sq.is_finite() || dist_sq <= 1e-8 {
        return 1.0;
    }
    let unit_to_listener = dir / dist_sq.sqrt();
    let v_s = Vec3::from_array(source_vel).dot(unit_to_listener);
    let v_l = Vec3::from_array(listener_vel).dot(unit_to_listener);
    if !v_s.is_finite() || !v_l.is_finite() {
        return 1.0;
    }
    let max_radial = 0.9 * speed_of_sound;
    let clamped_vs = v_s.clamp(-max_radial, max_radial);
    let clamped_vl = v_l.clamp(-max_radial, max_radial);
    ((speed_of_sound - clamped_vl) / (speed_of_sound - clamped_vs)).clamp(0.25, 4.0)
}

/// Speed of sound in air from listener temperature, anchored at the historical
/// default so 20 °C reproduces the legacy 343 m/s Doppler path bit-exactly:
///
/// `c(T) = 343.0 + 0.606 * (T - 20.0)` m/s
///
/// (`0.606 m/s/K` is the standard linear sound-speed slope; authored `-50..=60 °C`
/// maps to `300.58..=367.24 m/s`). Nonfinite input falls back to `343.0` and valid
/// temperatures are clamped to the authored atmosphere bounds.
#[must_use]
pub fn atmospheric_speed_of_sound_m_s(temperature_c: f32) -> f32 {
    if !temperature_c.is_finite() {
        return 343.0;
    }
    let temperature_c =
        temperature_c.clamp(ATMOSPHERE_MIN_TEMPERATURE_C, ATMOSPHERE_MAX_TEMPERATURE_C);
    343.0 + 0.606 * (temperature_c - AIR_ABSORPTION_REFERENCE_TEMP_C)
}

/// Signed Woodworth ITD in seconds for a source relative to a listener.
///
/// Calls [`voxy_audio::woodworth_itd_seconds`] with the standard
/// [`voxy_audio::WOODWORTH_HEAD_RADIUS_M`] (`0.0875 m`) and the speed of sound
/// derived from the listener temperature. Positive ITD means the source is on
/// the listener's right, so the right ear leads and the left ear is delayed;
/// centered/front/back/coincident sources return exact `0.0`.
#[must_use]
pub fn source_itd_seconds(
    listener_position: [f32; 3],
    listener_right: [f32; 3],
    source_position: [f32; 3],
    temperature_c: f32,
) -> f32 {
    let azimuth = source_azimuth_radians(listener_position, listener_right, source_position);
    let itd = voxy_audio::woodworth_itd_seconds(
        azimuth,
        voxy_audio::WOODWORTH_HEAD_RADIUS_M,
        atmospheric_speed_of_sound_m_s(temperature_c),
    );
    if itd == 0.0 { 0.0 } else { itd }
}

/// Head-shadow strength from a signed azimuth: `|azimuth| / (pi/2)`, clamped to
/// `[0, 1]` — `0` at center/front/back, `1` at ±90° — with nonfinite input
/// falling back to `0`. The far ear is the ear opposite the azimuth sign (left
/// for positive/rightward azimuth, right for negative); the near ear is
/// unshadowed. The one-pole far-ear cutoff falls from 20 kHz at strength 0 to
/// 1.5 kHz at strength 1.
#[must_use]
pub fn head_shadow_strength_for_azimuth(azimuth_rad: f32) -> f32 {
    if !azimuth_rad.is_finite() {
        return 0.0;
    }
    let strength = (azimuth_rad.abs() / std::f32::consts::FRAC_PI_2)
        .clamp(0.0, voxy_audio::MAX_HEAD_SHADOW_STRENGTH);
    if strength == 0.0 { 0.0 } else { strength }
}

/// Head-shadow strength for a source relative to a listener, derived from
/// [`source_azimuth_radians`]. Degenerate/nonfinite geometry returns `0`.
#[must_use]
pub fn source_head_shadow_strength(
    listener_position: [f32; 3],
    listener_right: [f32; 3],
    source_position: [f32; 3],
) -> f32 {
    head_shadow_strength_for_azimuth(source_azimuth_radians(
        listener_position,
        listener_right,
        source_position,
    ))
}

/// Evaluates inverse-distance spatial audio gain attenuation with a smooth $C^1$ window
/// that reaches exact `0.0` at `max_distance` and stays `1.0` inside `ref_distance`.
#[must_use]
pub fn inverse_distance_windowed_attenuation(
    distance: f32,
    ref_distance: f32,
    max_distance: f32,
    rolloff_factor: f32,
) -> f32 {
    if !distance.is_finite()
        || !ref_distance.is_finite()
        || !max_distance.is_finite()
        || !rolloff_factor.is_finite()
        || ref_distance <= 0.0
        || max_distance <= ref_distance
        || rolloff_factor < 0.0
    {
        return 0.0;
    }
    if distance <= ref_distance {
        return 1.0;
    }
    if distance >= max_distance {
        return 0.0;
    }
    let inv = ref_distance / (ref_distance + rolloff_factor * (distance - ref_distance));
    let u = ((distance - ref_distance) / (max_distance - ref_distance)).clamp(0.0, 1.0);
    let window = (1.0 - u * u).powi(2);
    (inv * window).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BoxCollider;
    use crate::localization::{
        LocalizationAssetEntry, LocalizationAssetTable, LocalizationLocale, switch_scene_locale,
        validate_localization_metadata,
    };
    use voxy_audio::{REVERB_MAX_RT60_SECONDS, REVERB_MIN_RT60_SECONDS, sabine_eyring_rt60};
    use voxy_scene::{ComponentRegistry, ObjectId, SceneDocument, SceneObject, Transform};
    fn audio_source(spatial: bool) -> AudioSource {
        AudioSource {
            asset: "sound".into(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping: true,
            spatial,
            near: 1.0,
            far: 10.0,
            reverb_send: 1.0,
            ..Default::default()
        }
    }
    fn occlusion_for(
        listener_position: Vec3,
        source_position: Vec3,
        spatial: bool,
        walls: &[(Vec3, [f32; 3])],
    ) -> f32 {
        let mut scene = SceneGraph::new(walls.len() + 2);
        let listener = scene
            .spawn(
                None,
                Transform {
                    translation: listener_position,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let source = scene
            .spawn(
                None,
                Transform {
                    translation: source_position,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(source, audio_source(spatial))
            .unwrap();
        for &(position, half_extents) in walls {
            let wall = scene
                .spawn(
                    None,
                    Transform {
                        translation: position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(wall, BoxCollider { half_extents })
                .unwrap();
        }
        extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain
    }
    fn voxel_cell(scene: &mut SceneGraph, cell: [i32; 3]) -> NodeId {
        let node = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(
                        cell[0] as f32 + 0.5,
                        cell[1] as f32 + 0.5,
                        cell[2] as f32 + 0.5,
                    ),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(node, VoxelCell {}).unwrap();
        scene
            .insert_component(
                node,
                BoxCollider {
                    half_extents: [0.5; 3],
                },
            )
            .unwrap();
        node
    }
    fn voxel_world_scene(cells: &[[i32; 3]]) -> SceneGraph {
        let mut scene = SceneGraph::new(cells.len());
        for &cell in cells {
            voxel_cell(&mut scene, cell);
        }
        scene
    }
    fn audio_pair(listener: [f32; 3], source: [f32; 3]) -> (SceneGraph, NodeId, NodeId) {
        let mut scene = SceneGraph::new(8);
        let listener = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::from_array(listener),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let source = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::from_array(source),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(source, audio_source(true)).unwrap();
        (scene, listener, source)
    }
    #[test]
    fn invalid_sources_and_competing_listeners_reject_without_mutation() {
        let mut scene = SceneGraph::new(3);
        let first = scene.spawn(None, Transform::default()).unwrap();
        let second = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(first, AudioListener::default())
            .unwrap();
        scene
            .insert_component(second, AudioListener::default())
            .unwrap();
        assert!(
            extract_scene_audio(&scene, 2)
                .unwrap_err()
                .to_string()
                .contains("multiple")
        );
        scene.set_active(second, false).unwrap();
        assert!(extract_scene_audio(&scene, 2).unwrap().listener.is_some());
        scene
            .insert_component(
                second,
                AudioSource {
                    import_settings: None,
                    asset: "sound".into(),
                    bus: 0,
                    gain: f32::NAN,
                    looping: false,
                    spatial: true,
                    near: 1.,
                    far: 5.,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(extract_scene_audio(&scene, 2).is_err());
        assert!(
            scene
                .component::<AudioSource>(second)
                .unwrap()
                .unwrap()
                .gain
                .is_nan()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers reverb_send/atmosphere defaults, bounds, invalid/inactive/multiple listeners and speed of sound"
    )]
    fn reverb_send_and_listener_atmosphere_defaults_bounds_and_extraction() {
        let mut scene = SceneGraph::new(4);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        let source = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        let descriptor = AudioSource {
            asset: "sound".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: true,
            near: 1.0,
            far: 10.0,
            reverb_send: 0.4,
            ..Default::default()
        };
        scene.insert_component(source, descriptor.clone()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        let listener_snapshot = snapshot.listener.unwrap();
        assert_eq!(listener_snapshot.temperature_c, 20.0);
        assert_eq!(listener_snapshot.humidity_percent, 50.0);
        assert_eq!(listener_snapshot.pressure_kpa, 101.325);
        assert_eq!(snapshot.sources[0].reverb_send, 0.4);
        // Legacy JSON missing reverb_send/atmosphere restores full send and defaults.
        let legacy_source: AudioSource = serde_json::from_str(
            r#"{"asset":"a","bus":0,"gain":1.0,"looping":false,"spatial":false,"near":1.0,"far":5.0}"#,
        )
        .unwrap();
        assert_eq!(legacy_source.reverb_send, 1.0);
        assert_eq!(AudioSource::default().reverb_send, 1.0);
        let legacy_listener: AudioListener = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy_listener, AudioListener::default());
        // Custom atmosphere is carried through extraction.
        let custom = AudioListener {
            temperature_c: 35.0,
            humidity_percent: 20.0,
            pressure_kpa: 80.0,
            ..Default::default()
        };
        scene.insert_component(listener, custom).unwrap();
        let listener_snapshot = extract_scene_audio(&scene, 2).unwrap().listener.unwrap();
        assert_eq!(listener_snapshot.temperature_c, 35.0);
        assert_eq!(listener_snapshot.humidity_percent, 20.0);
        assert_eq!(listener_snapshot.pressure_kpa, 80.0);
        assert!(listener_snapshot.valid());
        for invalid in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
            let mut bad = descriptor.clone();
            bad.reverb_send = invalid;
            assert!(!bad.valid());
            scene.insert_component(source, bad).unwrap();
            assert!(extract_scene_audio(&scene, 2).is_err());
        }
        scene.insert_component(source, descriptor).unwrap();
        for invalid in [
            AudioListener {
                temperature_c: -51.0,
                ..custom
            },
            AudioListener {
                temperature_c: 61.0,
                ..custom
            },
            AudioListener {
                humidity_percent: -1.0,
                ..custom
            },
            AudioListener {
                humidity_percent: 101.0,
                ..custom
            },
            AudioListener {
                pressure_kpa: 49.9,
                ..custom
            },
            AudioListener {
                pressure_kpa: 110.1,
                ..custom
            },
            AudioListener {
                temperature_c: f32::NAN,
                ..custom
            },
        ] {
            assert!(!invalid.valid());
            scene.insert_component(listener, invalid).unwrap();
            assert!(extract_scene_audio(&scene, 2).is_err());
        }
        // Descriptor validation covers inactive listeners too; inactive valid
        // listeners are ignored for selection and multiple active still reject.
        scene.insert_component(listener, custom).unwrap();
        scene.set_active(listener, false).unwrap();
        assert!(extract_scene_audio(&scene, 2).unwrap().listener.is_none());
        scene
            .insert_component(
                listener,
                AudioListener {
                    temperature_c: 61.0,
                    ..custom
                },
            )
            .unwrap();
        assert!(extract_scene_audio(&scene, 2).is_err());
        scene.insert_component(listener, custom).unwrap();
        let second = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(second, AudioListener::default())
            .unwrap();
        let selected = extract_scene_audio(&scene, 2).unwrap().listener.unwrap();
        assert_eq!(selected.temperature_c, 20.0);
        scene.set_active(listener, true).unwrap();
        assert!(
            extract_scene_audio(&scene, 2)
                .unwrap_err()
                .to_string()
                .contains("multiple")
        );
        // Atmosphere bounds extremes are valid; sound speed is anchored at 343 m/s
        // for 20 °C and scales by 0.606 m/s/K.
        assert!(
            AudioListener {
                temperature_c: -50.0,
                humidity_percent: 0.0,
                pressure_kpa: 50.0,
                ..Default::default()
            }
            .valid()
        );
        assert!(
            AudioListener {
                temperature_c: 60.0,
                humidity_percent: 100.0,
                pressure_kpa: 110.0,
                ..Default::default()
            }
            .valid()
        );
        assert_eq!(
            atmospheric_speed_of_sound_m_s(20.0).to_bits(),
            343.0_f32.to_bits()
        );
        assert_eq!(atmospheric_speed_of_sound_m_s(f32::NAN), 343.0);
        assert!((atmospheric_speed_of_sound_m_s(40.0) - 355.12).abs() < 1e-4);
        assert!((atmospheric_speed_of_sound_m_s(0.0) - 330.88).abs() < 1e-4);
        assert!(atmospheric_speed_of_sound_m_s(-50.0) < 343.0);
        assert!(atmospheric_speed_of_sound_m_s(60.0) > 343.0);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers legacy serde defaults, bounds, bypass_effects alias, effective send composition and extraction"
    )]
    fn audio_source_reverb_zone_mix_and_bypass_flags_default_validate_and_extract() {
        let legacy: AudioSource = serde_json::from_str(
            r#"{"asset":"a","bus":0,"gain":1.0,"looping":false,"spatial":false,"near":1.0,"far":5.0}"#,
        )
        .unwrap();
        assert_eq!(legacy.reverb_send, 1.0);
        assert_eq!(legacy.reverb_zone_mix, 1.0);
        assert!(!legacy.bypass_reverb_zones);
        assert!(!legacy.bypass_listener_effects);
        assert!(legacy.valid());
        assert_eq!(legacy.effective_reverb_send(), 1.0);
        assert!(!legacy.ignores_listener_pause());
        assert!(!legacy.ignores_listener_volume());
        let legacy_json = serde_json::to_string(&legacy).unwrap();
        for field in [
            "reverb_zone_mix",
            "bypass_reverb_zones",
            "bypass_listener_effects",
        ] {
            assert!(!legacy_json.contains(field), "{field}: {legacy_json}");
        }
        let defaults = AudioSource::default();
        assert_eq!(defaults.reverb_zone_mix, 1.0);
        assert!(!defaults.bypass_reverb_zones && !defaults.bypass_listener_effects);
        let default_json = serde_json::to_value(&defaults).unwrap();
        for field in [
            "reverb_zone_mix",
            "bypass_reverb_zones",
            "bypass_listener_effects",
        ] {
            assert!(default_json.get(field).is_none(), "{field}: {default_json}");
        }

        let mut source = legacy.clone();
        for mix in [0.0_f32, 0.25, 0.5, 1.0] {
            source.reverb_zone_mix = mix;
            assert!(source.valid(), "mix {mix}");
        }
        for invalid in [-0.01_f32, 1.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            source.reverb_zone_mix = invalid;
            assert!(!source.valid(), "mix {invalid}");
        }
        source.reverb_zone_mix = 1.0;
        let parsed: AudioSource = serde_json::from_str(
            r#"{"asset":"a","bus":0,"gain":1.0,"looping":false,"spatial":false,"near":1.0,"far":5.0,"reverb_zone_mix":0.25}"#,
        )
        .unwrap();
        assert_eq!(parsed.reverb_zone_mix, 0.25);
        let out_of_range: AudioSource = serde_json::from_str(
            r#"{"asset":"a","bus":0,"gain":1.0,"looping":false,"spatial":false,"near":1.0,"far":5.0,"reverb_zone_mix":1.5}"#,
        )
        .unwrap();
        assert!(!out_of_range.valid());
        // Unity's bypassEffects spelling is accepted as a deserialization alias.
        let aliased: AudioSource = serde_json::from_str(
            r#"{"asset":"a","bus":0,"gain":1.0,"looping":false,"spatial":false,"near":1.0,"far":5.0,"bypass_effects":true}"#,
        )
        .unwrap();
        assert!(aliased.bypass);
        let alias_json = serde_json::to_value(&aliased).unwrap();
        assert_eq!(alias_json["bypass"], serde_json::json!(true));
        assert!(alias_json.get("bypass_effects").is_none());

        let mut send = legacy.clone();
        send.reverb_send = 0.4;
        send.reverb_zone_mix = 0.5;
        assert_eq!(send.effective_reverb_send(), 0.2);
        send.reverb_zone_mix = 0.0;
        assert_eq!(send.effective_reverb_send(), 0.0);
        send.reverb_zone_mix = 1.0;
        assert_eq!(send.effective_reverb_send(), 0.4);
        send.bypass_reverb_zones = true;
        assert_eq!(send.effective_reverb_send(), 0.0);
        send.bypass_reverb_zones = false;
        send.bypass_listener_effects = true;
        assert_eq!(send.effective_reverb_send(), 0.0);
        assert!(send.ignores_listener_pause());
        assert!(send.ignores_listener_volume());
        send.bypass_listener_effects = false;
        assert!(!send.ignores_listener_pause());
        assert!(!send.ignores_listener_volume());
        send.ignore_listener_pause = true;
        send.ignore_listener_volume = true;
        assert!(send.ignores_listener_pause());
        assert!(send.ignores_listener_volume());

        let mut configured = legacy.clone();
        configured.reverb_send = 0.6;
        configured.reverb_zone_mix = 0.25;
        configured.bypass_reverb_zones = true;
        configured.bypass_listener_effects = true;
        let json = serde_json::to_string(&configured).unwrap();
        for expected in [
            r#""reverb_zone_mix":0.25"#,
            r#""bypass_reverb_zones":true"#,
            r#""bypass_listener_effects":true"#,
        ] {
            assert!(json.contains(expected), "{expected}: {json}");
        }
        assert_eq!(
            serde_json::from_str::<AudioSource>(&json).unwrap(),
            configured
        );

        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut descriptor = audio_source(false);
        descriptor.reverb_send = 0.8;
        descriptor.reverb_zone_mix = 0.25;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.sources[0].reverb_send, 0.8);
        assert_eq!(snapshot.sources[0].effective_reverb_send, 0.2);
        assert_eq!(snapshot.sources[0].descriptor, descriptor);
        descriptor.bypass_reverb_zones = true;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.sources[0].reverb_send, 0.8);
        assert_eq!(snapshot.sources[0].effective_reverb_send, 0.0);
        descriptor.bypass_reverb_zones = false;
        descriptor.bypass_listener_effects = true;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.sources[0].effective_reverb_send, 0.0);
        assert!(snapshot.sources[0].descriptor.bypass_listener_effects);
        descriptor.bypass_listener_effects = false;
        descriptor.reverb_zone_mix = 1.5;
        scene.insert_component(owner, descriptor).unwrap();
        assert!(extract_scene_audio(&scene, 1).is_err());
    }

    #[test]
    fn audio_listener_velocity_update_mode_defaults_validate_and_extract() {
        let legacy: AudioListener = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy, AudioListener::default());
        assert_eq!(legacy.velocity_update_mode, AudioVelocityUpdateMode::Auto);
        assert!(legacy.valid());
        let value = serde_json::to_value(legacy).unwrap();
        assert!(value.get("velocity_update_mode").is_none());
        for (name, mode) in [
            ("auto", AudioVelocityUpdateMode::Auto),
            ("fixed_update", AudioVelocityUpdateMode::FixedUpdate),
            ("dynamic_update", AudioVelocityUpdateMode::DynamicUpdate),
            ("fixed", AudioVelocityUpdateMode::FixedUpdate),
            ("dynamic", AudioVelocityUpdateMode::DynamicUpdate),
        ] {
            let json = format!(r#"{{"velocity_update_mode":"{name}"}}"#);
            let parsed: AudioListener = serde_json::from_str(&json).unwrap();
            assert_eq!(parsed.velocity_update_mode, mode, "{name}");
            assert!(parsed.valid(), "{name}");
        }
        assert!(
            serde_json::from_str::<AudioListener>(r#"{"velocity_update_mode":"fast"}"#).is_err()
        );
        assert!(serde_json::from_str::<AudioListener>(r#"{"velocity_update_mode":1}"#).is_err());
        let configured = AudioListener {
            velocity_update_mode: AudioVelocityUpdateMode::FixedUpdate,
            ..Default::default()
        };
        let json = serde_json::to_string(&configured).unwrap();
        assert!(
            json.contains(r#""velocity_update_mode":"fixed_update""#),
            "{json}"
        );
        assert_eq!(
            serde_json::from_str::<AudioListener>(&json).unwrap(),
            configured
        );

        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(listener, configured).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(
            snapshot.listener.unwrap().velocity_update_mode,
            AudioVelocityUpdateMode::FixedUpdate
        );
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1)
                .unwrap()
                .listener
                .unwrap()
                .velocity_update_mode,
            AudioVelocityUpdateMode::Auto
        );
        scene
            .insert_component(
                listener,
                AudioListener {
                    velocity_update_mode: AudioVelocityUpdateMode::DynamicUpdate,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1)
                .unwrap()
                .listener
                .unwrap()
                .velocity_update_mode,
            AudioVelocityUpdateMode::DynamicUpdate
        );
    }

    #[test]
    fn source_azimuth_and_itd_geometry_signs_and_temperature() {
        let origin = [0.0; 3];
        let right = [1.0, 0.0, 0.0];
        let quarter = std::f32::consts::FRAC_PI_2;
        let eighth = std::f32::consts::FRAC_PI_4;
        assert!((source_azimuth_radians(origin, right, [5.0, 0.0, 0.0]) - quarter).abs() < 1e-6);
        assert!((source_azimuth_radians(origin, right, [-5.0, 0.0, 0.0]) + quarter).abs() < 1e-6);
        assert!((source_azimuth_radians(origin, right, [5.0, 0.0, -5.0]) - eighth).abs() < 1e-6);
        // Front, back, coincident and pure elevation have zero lateral azimuth.
        for position in [[0.0, 0.0, -5.0], [0.0, 0.0, 5.0], [0.0; 3], [0.0, 5.0, 0.0]] {
            assert_eq!(source_azimuth_radians(origin, right, position), 0.0);
            assert_eq!(source_itd_seconds(origin, right, position, 20.0), 0.0);
            assert_eq!(
                source_itd_seconds(origin, right, position, 20.0).to_bits(),
                0.0_f32.to_bits()
            );
        }
        let itd_right = source_itd_seconds(origin, right, [5.0, 0.0, 0.0], 20.0);
        let expected_right = voxy_audio::woodworth_itd_seconds(quarter, 0.0875, 343.0);
        assert_eq!(itd_right.to_bits(), expected_right.to_bits());
        assert!(itd_right > 0.0);
        let itd_left = source_itd_seconds(origin, right, [-5.0, 0.0, 0.0], 20.0);
        let expected_left = voxy_audio::woodworth_itd_seconds(-quarter, 0.0875, 343.0);
        assert_eq!(itd_left.to_bits(), expected_left.to_bits());
        assert!(itd_left < 0.0);
        // Woodworth uses the listener-temperature speed of sound: hot shrinks
        // magnitude, cold grows it; the maximum cold head-radius delay stays
        // below the mixer's +/-0.001 s bound.
        let itd_hot = source_itd_seconds(origin, right, [5.0, 0.0, 0.0], 40.0);
        let itd_cold = source_itd_seconds(origin, right, [5.0, 0.0, 0.0], -20.0);
        let itd_min = source_itd_seconds(origin, right, [5.0, 0.0, 0.0], -50.0);
        assert!(itd_hot > 0.0 && itd_hot < itd_right);
        assert!(itd_cold > itd_right);
        assert!(itd_min > itd_cold);
        assert!(itd_min <= voxy_audio::MAX_INTERAURAL_DELAY_SECONDS);
        assert_eq!(
            itd_hot.to_bits(),
            voxy_audio::woodworth_itd_seconds(
                quarter,
                0.0875,
                atmospheric_speed_of_sound_m_s(40.0),
            )
            .to_bits()
        );
        assert_eq!(
            itd_min.to_bits(),
            voxy_audio::woodworth_itd_seconds(
                quarter,
                0.0875,
                atmospheric_speed_of_sound_m_s(-50.0),
            )
            .to_bits()
        );
        // Listener offset and rotated right axis use delta/right, not world axes.
        let listener = [2.0, 0.0, 0.0];
        let rotated_right = [0.0, 0.0, 1.0];
        assert_eq!(
            source_itd_seconds(listener, rotated_right, [2.0, 0.0, 5.0], 20.0).to_bits(),
            itd_right.to_bits()
        );
        assert_eq!(
            source_itd_seconds(listener, rotated_right, [2.0, 0.0, -5.0], 20.0).to_bits(),
            itd_left.to_bits()
        );
        // Non-unit right vectors are normalized; degenerate/nonfinite inputs
        // fall back to zero ITD.
        assert!(
            (source_azimuth_radians(origin, [3.0, 0.0, 0.0], [5.0, 0.0, -5.0]) - eighth).abs()
                < 1e-6
        );
        assert_eq!(
            source_azimuth_radians(origin, [0.0; 3], [5.0, 0.0, 0.0]),
            0.0
        );
        assert_eq!(
            source_azimuth_radians([f32::NAN, 0.0, 0.0], right, [5.0, 0.0, 0.0]),
            0.0
        );
        assert_eq!(
            source_itd_seconds(origin, right, [f32::INFINITY, 0.0, 0.0], 20.0),
            0.0
        );
    }

    #[test]
    fn head_shadow_strength_maps_absolute_azimuth_and_degenerate_geometry() {
        let origin = [0.0; 3];
        let right = [1.0, 0.0, 0.0];
        // Symmetric: +right and -left both reach strength 1 (far ear differs).
        assert_eq!(
            source_head_shadow_strength(origin, right, [5.0, 0.0, 0.0]),
            1.0
        );
        assert_eq!(
            source_head_shadow_strength(origin, right, [-5.0, 0.0, 0.0]),
            1.0
        );
        assert_eq!(
            source_head_shadow_strength(origin, right, [5.0, 0.0, -5.0]),
            0.5
        );
        assert_eq!(
            source_head_shadow_strength(origin, right, [-5.0, 0.0, -5.0]),
            0.5
        );
        // Center, front, back and vertical-only geometry have no lateral shadow.
        for position in [[0.0; 3], [0.0, 0.0, -5.0], [0.0, 0.0, 5.0], [0.0, 5.0, 0.0]] {
            assert_eq!(source_head_shadow_strength(origin, right, position), 0.0);
            assert_eq!(
                head_shadow_strength_for_azimuth(source_azimuth_radians(origin, right, position)),
                0.0
            );
        }
        // Monotonic in |azimuth| between the front/back and lateral axes.
        let mut previous = 0.0_f32;
        for degrees in [10.0_f32, 30.0, 45.0, 60.0, 80.0, 90.0] {
            let radians = degrees.to_radians();
            let position = [radians.sin() * 5.0, 0.0, -radians.cos() * 5.0];
            let strength = source_head_shadow_strength(origin, right, position);
            assert!(
                strength >= previous,
                "{degrees} deg strength {strength} < {previous}"
            );
            assert!((strength - degrees / 90.0).abs() < 1e-5);
            previous = strength;
        }
        // Listener offset/rotated right axis use delta/right like ITD.
        let listener = [2.0, 0.0, 0.0];
        let rotated_right = [0.0, 0.0, 1.0];
        assert_eq!(
            source_head_shadow_strength(listener, rotated_right, [2.0, 0.0, 5.0]),
            1.0
        );
        assert_eq!(
            source_head_shadow_strength(listener, rotated_right, [4.0, 0.0, 2.0]),
            0.5
        );
        assert_eq!(
            source_head_shadow_strength(listener, [3.0, 0.0, 0.0], [2.0, 0.0, -5.0]),
            0.0
        );
        // Degenerate/nonfinite inputs fall back to zero strength.
        assert_eq!(
            source_head_shadow_strength(origin, [0.0; 3], [5.0, 0.0, 0.0]),
            0.0
        );
        assert_eq!(
            source_head_shadow_strength([f32::NAN, 0.0, 0.0], right, [5.0, 0.0, 0.0]),
            0.0
        );
        assert_eq!(
            source_head_shadow_strength(origin, right, [f32::INFINITY, 0.0, 0.0]),
            0.0
        );
        assert_eq!(head_shadow_strength_for_azimuth(f32::NAN), 0.0);
        assert_eq!(
            head_shadow_strength_for_azimuth(-std::f32::consts::FRAC_PI_2),
            1.0
        );
        assert_eq!(head_shadow_strength_for_azimuth(10.0), 1.0);
    }

    #[test]
    fn saved_audio_extracts_parent_motion_activity_and_generation_without_graph_borrow() {
        let mut registry = ComponentRegistry::default();
        crate::register_components(&mut registry).unwrap();
        let mut scene = SceneGraph::new(4);
        let parent = scene.spawn(None, Transform::default()).unwrap();
        let source = scene.spawn(Some(parent), Transform::default()).unwrap();
        scene
            .insert_component(parent, AudioListener::default())
            .unwrap();
        let descriptor = AudioSource {
            import_settings: None,
            asset: "sound".into(),
            bus: 0,
            gain: 0.5,
            looping: true,
            spatial: true,
            near: 1.,
            far: 5.,
            reverb_send: 1.0,
            ..Default::default()
        };
        let document = SceneDocument {
            version: 1,
            objects: vec![SceneObject {
                id: ObjectId("source".into()),
                parent: None,
                name: "Sound".into(),
                active: true,
                translation: [0.; 3],
                precise_translation_bits: None,
                rotation: [0., 0., 0., 1.],
                scale: [1.; 3],
                components: [(
                    "game.audio-source.v1".into(),
                    serde_json::to_value(&descriptor).unwrap(),
                )]
                .into(),
            }],
        };
        let loaded = document.load(&registry, 1).unwrap();
        assert_eq!(
            loaded.graph.components::<AudioSource>().next().unwrap().1,
            &descriptor
        );
        scene.insert_component(source, descriptor).unwrap();
        let old = extract_scene_audio(&scene, 1).unwrap();
        scene
            .set_local(
                parent,
                Transform {
                    translation: Vec3::X,
                    ..Transform::default()
                },
            )
            .unwrap();
        let moved = extract_scene_audio(&scene, 1).unwrap();
        assert!(Vec3::from_array(old.sources[0].position).length() < 1e-6);
        assert!((Vec3::from_array(moved.sources[0].position) - Vec3::X).length() < 1e-6);
        scene.set_active(parent, false).unwrap();
        let paused = extract_scene_audio(&scene, 1).unwrap();
        assert!(!paused.sources[0].active && paused.listener.is_none());
        scene.remove_subtree(parent).unwrap();
        assert!(extract_scene_audio(&scene, 1).unwrap().sources.is_empty());
        assert_ne!(scene.spawn(None, Transform::default()).unwrap(), source);
        assert!(extract_scene_audio(&loaded.graph, 0).is_err());
    }
    #[test]
    fn doppler_pitch_shift_increases_on_approach_and_clamps_extremes() {
        let approaching = compute_doppler_pitch_shift(
            [0.0, 0.0, 0.0],
            [34.3, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            343.0,
        );
        assert!(approaching > 1.1 && approaching < 1.12);
        let receding = compute_doppler_pitch_shift(
            [0.0, 0.0, 0.0],
            [-34.3, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            343.0,
        );
        assert!(receding < 0.92 && receding > 0.90);
        let supersonic = compute_doppler_pitch_shift(
            [0.0, 0.0, 0.0],
            [5000.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [-5000.0, 0.0, 0.0],
            343.0,
        );
        assert!((supersonic - 4.0).abs() < 1e-6);
        assert_eq!(
            inverse_distance_windowed_attenuation(1.0, 2.0, 20.0, 1.0),
            1.0
        );
        assert_eq!(
            inverse_distance_windowed_attenuation(20.0, 2.0, 20.0, 1.0),
            0.0
        );
        let mid = inverse_distance_windowed_attenuation(6.0, 2.0, 20.0, 1.0);
        assert!(mid > 0.0 && mid < 1.0);
    }
    #[test]
    fn scene_voxel_cells_combine_by_min_with_static_occlusion() {
        let mut scene = SceneGraph::new(8);
        let listener = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.5, 0.5, 0.5),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let source = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(4.5, 0.5, 0.5),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(source, audio_source(true)).unwrap();
        let first = voxel_cell(&mut scene, [2, 0, 0]);
        let second = voxel_cell(&mut scene, [3, 0, 0]);
        scene.set_active(second, false).unwrap();
        let one_voxel = 10.0_f32.powf(-VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL / 20.0);
        let two_voxels = 10.0_f32.powf(-2.0 * VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL / 20.0);
        // One solid voxel: static sees one 0.5 collider surface; voxel DDA sees
        // about 0.126; min keeps the stronger voxel result.
        let gain = extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain;
        assert!((gain - one_voxel).abs() < 1e-5, "{gain} vs {one_voxel}");
        assert!(gain < 0.5);
        // Two solid voxels: static floors at 0.25, voxel at ~0.016; min again
        // follows the voxel result rather than adding the two models.
        scene.set_active(second, true).unwrap();
        let gain = extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain;
        assert!((gain - two_voxels).abs() < 1e-5, "{gain} vs {two_voxels}");
        assert!(gain < 0.25);
        // Deactivating one cell makes it air in the authored world and removes
        // its static collider: only the remaining voxel (0.126) applies.
        scene.set_active(second, false).unwrap();
        let gain = extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain;
        assert!((gain - one_voxel).abs() < 1e-5, "{gain} vs {one_voxel}");
        // All cells inactive: neither static nor voxel blocks -> unity gain.
        scene.set_active(first, false).unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain,
            1.0
        );
    }
    #[test]
    fn explicit_voxel_world_excludes_endpoints_bounds_steps_and_takes_precedence() {
        // Listener cell [0,0,0], wall [2,0,0], source cell [4,0,0].
        let world_scene = voxel_world_scene(&[[0, 0, 0], [2, 0, 0], [4, 0, 0]]);
        let voxels = SceneVoxels::snapshot(&world_scene).unwrap();
        let (mut scene, listener_node, source_node) = audio_pair([0.5, 0.5, 0.5], [4.5, 0.5, 0.5]);
        let one_voxel = 10.0_f32.powf(-VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL / 20.0);
        // No authored cells and no explicit world: static-only unity.
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain,
            1.0
        );
        // Explicit world: endpoint cells [0,0,0] and [4,0,0] are excluded, so
        // only the wall at [2,0,0] counts.
        let gain = extract_scene_audio_with_voxel_world(&scene, 1, Some(voxels.world()))
            .unwrap()
            .sources[0]
            .occlusion_gain;
        assert!((gain - one_voxel).abs() < 1e-5, "{gain} vs {one_voxel}");
        // The bounded external-world adapter returns the same per-segment gain
        // for hosts that want to query occlusion directly (≤32 DDA steps).
        let adapter = voxel_world_occlusion_gain(voxels.world(), [0.5, 0.5, 0.5], [4.5, 0.5, 0.5]);
        assert!((adapter - one_voxel).abs() < 1e-5, "adapter {adapter}");
        // Voxel occlusion only applies to active spatial sources with an active
        // listener, matching the scene-static policy.
        scene
            .insert_component(source_node, audio_source(false))
            .unwrap();
        assert_eq!(
            extract_scene_audio_with_voxel_world(&scene, 1, Some(voxels.world()))
                .unwrap()
                .sources[0]
                .occlusion_gain,
            1.0
        );
        scene
            .insert_component(source_node, audio_source(true))
            .unwrap();
        scene.set_active(source_node, false).unwrap();
        assert_eq!(
            extract_scene_audio_with_voxel_world(&scene, 1, Some(voxels.world()))
                .unwrap()
                .sources[0]
                .occlusion_gain,
            1.0
        );
        scene.set_active(source_node, true).unwrap();
        scene.set_active(listener_node, false).unwrap();
        assert_eq!(
            extract_scene_audio_with_voxel_world(&scene, 1, Some(voxels.world()))
                .unwrap()
                .sources[0]
                .occlusion_gain,
            1.0
        );
        // Bounded DDA: a wall only beyond VOXEL_OCCLUSION_MAX_STEPS is not
        // reached, so the voxel gain falls back to unity.
        let source_cell = i32::try_from(VOXEL_OCCLUSION_MAX_STEPS).unwrap() + 40;
        let far_scene = voxel_world_scene(&[
            [0, 0, 0],
            [VOXEL_OCCLUSION_MAX_STEPS as i32 + 8, 0, 0],
            [source_cell, 0, 0],
        ]);
        let far_world = SceneVoxels::snapshot(&far_scene).unwrap();
        let far_source = source_cell as f32 + 0.5;
        let (far_audio, _, _) = audio_pair([0.5, 0.5, 0.5], [far_source, 0.5, 0.5]);
        assert_eq!(
            extract_scene_audio_with_voxel_world(&far_audio, 1, Some(far_world.world()))
                .unwrap()
                .sources[0]
                .occlusion_gain,
            1.0
        );
        // A wall within the step bound still counts on the long segment.
        let within_scene = voxel_world_scene(&[
            [0, 0, 0],
            [2, 0, 0],
            [VOXEL_OCCLUSION_MAX_STEPS as i32 + 8, 0, 0],
            [source_cell, 0, 0],
        ]);
        let within_world = SceneVoxels::snapshot(&within_scene).unwrap();
        let gain = extract_scene_audio_with_voxel_world(&far_audio, 1, Some(within_world.world()))
            .unwrap()
            .sources[0]
            .occlusion_gain;
        assert!((gain - one_voxel).abs() < 1e-5, "{gain} vs {one_voxel}");
        // Explicit world takes precedence over authored cells: the scene has
        // one authored cell at [2,0,0], while the explicit world has two walls
        // ([1,0,0] and [3,0,0]) between the endpoints.
        let (mut authored_scene, _, _) = audio_pair([0.5, 0.5, 0.5], [4.5, 0.5, 0.5]);
        voxel_cell(&mut authored_scene, [2, 0, 0]);
        let explicit_scene = voxel_world_scene(&[[0, 0, 0], [1, 0, 0], [3, 0, 0], [4, 0, 0]]);
        let explicit = SceneVoxels::snapshot(&explicit_scene).unwrap();
        let two_voxels = 10.0_f32.powf(-2.0 * VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL / 20.0);
        let auto_gain = extract_scene_audio(&authored_scene, 1).unwrap().sources[0].occlusion_gain;
        assert!((auto_gain - one_voxel).abs() < 1e-5, "{auto_gain}");
        let explicit_gain =
            extract_scene_audio_with_voxel_world(&authored_scene, 1, Some(explicit.world()))
                .unwrap()
                .sources[0]
                .occlusion_gain;
        assert!(
            (explicit_gain - two_voxels).abs() < 1e-5,
            "{explicit_gain} vs {two_voxels}"
        );
        assert!(explicit_gain < auto_gain);
    }
    #[test]
    fn malformed_voxels_fall_back_to_static_and_inactive_sources_skip_voxels() {
        let (mut scene, listener, source) = audio_pair([0.5, 0.5, 0.5], [4.5, 0.5, 0.5]);
        // Valid static wall independent of the malformed voxel cell.
        let wall = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(2.5, 0.5, 0.5),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                wall,
                BoxCollider {
                    half_extents: [0.5; 3],
                },
            )
            .unwrap();
        // A far, off-grid VoxelCell makes SceneVoxels::snapshot fail; extraction
        // must keep the static 0.5 occlusion and still succeed.
        let malformed = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(100.25, 100.5, 100.5),
                    scale: Vec3::splat(2.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(malformed, VoxelCell {}).unwrap();
        scene
            .insert_component(
                malformed,
                BoxCollider {
                    half_extents: [0.5; 3],
                },
            )
            .unwrap();
        assert!(SceneVoxels::snapshot(&scene).is_err());
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.sources[0].occlusion_gain, 0.5);
        // Non-spatial, inactive and listenerless cases keep unity even though
        // the voxel cell/wall exist.
        scene.insert_component(source, audio_source(false)).unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain,
            1.0
        );
        scene.insert_component(source, audio_source(true)).unwrap();
        scene.set_active(source, false).unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain,
            1.0
        );
        scene.set_active(source, true).unwrap();
        scene.set_active(listener, false).unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain,
            1.0
        );
    }
    #[test]
    fn authored_voxel_snapshot_cache_reuses_and_invalidates_on_cell_changes() {
        reset_voxel_snapshot_cache();
        let (mut scene, listener, _source) = audio_pair([0.5, 0.5, 0.5], [4.5, 0.5, 0.5]);
        let first = voxel_cell(&mut scene, [2, 0, 0]);
        let second = voxel_cell(&mut scene, [3, 0, 0]);
        scene.set_active(second, false).unwrap();
        let one_voxel = 10.0_f32.powf(-VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL / 20.0);
        let two_voxels = 10.0_f32.powf(-2.0 * VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL / 20.0);
        let stats = || voxel_snapshot_cache_stats();
        let gain = extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain;
        assert!((gain - one_voxel).abs() < 1e-5);
        assert_eq!(stats().builds, 1, "first extraction builds the voxel world");
        assert_eq!(stats().reuses, 0);
        // Unchanged scene: the next extraction reuses the cached world.
        let gain = extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain;
        assert!((gain - one_voxel).abs() < 1e-5);
        assert_eq!(stats().builds, 1);
        assert_eq!(stats().reuses, 1);
        // Activation changes the cell key and rebuilds.
        scene.set_active(first, false).unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain,
            1.0
        );
        assert_eq!(stats().builds, 2);
        assert_eq!(stats().reuses, 1);
        // Returning to the original cell state hits the retained entry again.
        scene.set_active(first, true).unwrap();
        let gain = extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain;
        assert!((gain - one_voxel).abs() < 1e-5);
        assert_eq!(stats().builds, 2);
        assert_eq!(stats().reuses, 2);
        // Activating the second cell invalidates via the fingerprint; two
        // solids then use two-voxel attenuation.
        scene.set_active(second, true).unwrap();
        let gain = extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain;
        assert!((gain - two_voxels).abs() < 1e-5);
        assert_eq!(stats().builds, 3);
        // Removing a VoxelCell component changes the key; with one cell left
        // the cache is bypassed rather than serving stale occupancy.
        scene.remove_component::<VoxelCell>(first).unwrap();
        let gain = extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain;
        assert!((gain - one_voxel).abs() < 1e-5);
        assert_eq!(stats().builds, 4);
        // A different scene identity (fresh NodeIds) never aliases the cache,
        // and the per-thread entry cap evicts oldest worlds.
        for _ in 0..VOXEL_SNAPSHOT_CACHE_ENTRIES {
            let (fresh, _, _) = audio_pair([0.5, 0.5, 0.5], [4.5, 0.5, 0.5]);
            let mut fresh = fresh;
            voxel_cell(&mut fresh, [2, 0, 0]);
            let gain = extract_scene_audio(&fresh, 1).unwrap().sources[0].occlusion_gain;
            assert!((gain - one_voxel).abs() < 1e-5);
        }
        let stats = voxel_snapshot_cache_stats();
        assert_eq!(stats.entries, VOXEL_SNAPSHOT_CACHE_ENTRIES);
        assert!(stats.evictions >= 1);
        assert!(stats.builds >= 5);
        let _ = listener;
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers external-world cache reuse, revision invalidation, world replacement, movement and FIFO bound"
    )]
    fn external_world_cache_reuses_invalidates_and_bounds_entries() {
        let wall_scene = voxel_world_scene(&[[0, 0, 0], [2, 0, 0], [4, 0, 0]]);
        let wall_voxels = SceneVoxels::snapshot(&wall_scene).unwrap();
        let clear_scene = voxel_world_scene(&[[0, 0, 0], [4, 0, 0]]);
        let clear_voxels = SceneVoxels::snapshot(&clear_scene).unwrap();
        let (mut audio, listener, source) = audio_pair([0.5, 0.5, 0.5], [4.5, 0.5, 0.5]);
        let one_voxel = 10.0_f32.powf(-VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL / 20.0);
        let mut cache = ExternalVoxelOcclusionCache::new();
        let gain = |audio: &SceneGraph,
                    cache: &mut ExternalVoxelOcclusionCache,
                    world: &World,
                    revision: u64| {
            extract_scene_audio_with_voxel_world_cached(audio, 1, world, revision, cache)
                .unwrap()
                .sources[0]
                .occlusion_gain
        };
        // First extraction builds; unchanged revision+positions reuses.
        let first = gain(&audio, &mut cache, wall_voxels.world(), 1);
        assert!((first - one_voxel).abs() < 1e-5);
        assert_eq!(
            extract_scene_audio_with_voxel_world(&audio, 1, Some(wall_voxels.world()))
                .unwrap()
                .sources[0]
                .occlusion_gain
                .to_bits(),
            first.to_bits()
        );
        let mut stats = cache.stats();
        assert_eq!((stats.builds, stats.reuses, stats.entries), (1, 0, 1));
        assert_eq!(stats.revision, 1);
        let second = gain(&audio, &mut cache, wall_voxels.world(), 1);
        assert_eq!(second.to_bits(), first.to_bits());
        stats = cache.stats();
        assert_eq!((stats.builds, stats.reuses, stats.entries), (1, 1, 1));
        // Revision change clears the cache even for identical geometry.
        let third = gain(&audio, &mut cache, wall_voxels.world(), 2);
        assert_eq!(third.to_bits(), first.to_bits());
        stats = cache.stats();
        assert_eq!(
            (
                stats.builds,
                stats.reuses,
                stats.invalidations,
                stats.entries
            ),
            (2, 1, 1, 1)
        );
        assert_eq!(stats.revision, 2);
        // Replacing the world content (wall removed) with a bumped revision
        // recomputes and changes the gain; stale reuse would have kept 0.1259.
        let cleared = gain(&audio, &mut cache, clear_voxels.world(), 3);
        assert_eq!(cleared, 1.0);
        stats = cache.stats();
        assert_eq!(
            (
                stats.builds,
                stats.reuses,
                stats.invalidations,
                stats.entries
            ),
            (3, 1, 2, 1)
        );
        // Active spatial movement at the same revision misses and adds entries.
        audio
            .set_local(
                source,
                Transform {
                    translation: Vec3::new(6.5, 0.5, 0.5),
                    ..Transform::default()
                },
            )
            .unwrap();
        let moved = gain(&audio, &mut cache, clear_voxels.world(), 3);
        // The remaining solid at [4,0,0] is now an intermediate cell rather
        // than the excluded source endpoint, so it counts as one voxel.
        assert!((moved - one_voxel).abs() < 1e-5, "moved {moved}");
        stats = cache.stats();
        assert_eq!((stats.builds, stats.reuses, stats.entries), (4, 1, 2));
        audio
            .set_local(
                source,
                Transform {
                    translation: Vec3::new(4.5, 0.5, 0.5),
                    ..Transform::default()
                },
            )
            .unwrap();
        // Non-spatial/inactive sources skip the external DDA cache entirely.
        audio.insert_component(source, audio_source(false)).unwrap();
        let before = cache.stats();
        let _ = gain(&audio, &mut cache, clear_voxels.world(), 3);
        assert_eq!(cache.stats(), before);
        audio.insert_component(source, audio_source(true)).unwrap();
        audio.set_active(source, false).unwrap();
        let _ = gain(&audio, &mut cache, clear_voxels.world(), 3);
        assert_eq!(cache.stats(), before);
        audio.set_active(source, true).unwrap();
        // Bounded FIFO capacity: distinct positions at one revision evict.
        for step in 0..EXTERNAL_VOXEL_CACHE_ENTRIES + 2 {
            let x = 10.0 + step as f32;
            audio
                .set_local(
                    source,
                    Transform {
                        translation: Vec3::new(x, 0.5, 0.5),
                        ..Transform::default()
                    },
                )
                .unwrap();
            let _ = gain(&audio, &mut cache, clear_voxels.world(), 3);
        }
        stats = cache.stats();
        assert_eq!(stats.entries, EXTERNAL_VOXEL_CACHE_ENTRIES);
        assert!(stats.evictions >= 2);
        let _ = listener;
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers front/back/elevation/rotated-listener/non-spatial/listenerless pinna geometry in one fixture"
    )]
    fn pinna_cue_geometry_distinguishes_front_back_elevation_and_rotated_listener() {
        let pinna_for = |listener: [f32; 3], source: [f32; 3]| -> Option<f32> {
            let (scene, _, _) = audio_pair(listener, source);
            extract_scene_audio(&scene, 1).unwrap().sources[0].pinna_cutoff_hz
        };
        // Level front hemisphere (front and side) and coincident/center keep
        // the exact bit-identical pinna bypass.
        assert_eq!(pinna_for([0.0; 3], [0.0, 0.0, -5.0]), None);
        assert_eq!(pinna_for([0.0; 3], [5.0, 0.0, 0.0]), None);
        assert_eq!(pinna_for([0.0; 3], [0.0; 3]), None);
        // Rear and elevation map to bounded distinct cutoffs.
        assert_eq!(
            pinna_for([0.0; 3], [0.0, 0.0, 5.0]),
            Some(voxy_audio::PINNA_REAR_CUTOFF_HZ)
        );
        assert_eq!(
            pinna_for([0.0; 3], [0.0, 5.0, 0.0]),
            Some(voxy_audio::PINNA_ELEVATION_ABOVE_CUTOFF_HZ)
        );
        assert_eq!(
            pinna_for([0.0; 3], [0.0, -5.0, 0.0]),
            Some(voxy_audio::PINNA_ELEVATION_BELOW_CUTOFF_HZ)
        );
        let diagonal = std::f32::consts::FRAC_1_SQRT_2;
        let front_up = pinna_for([0.0; 3], [0.0, 5.0, -5.0]).unwrap();
        assert!(
            (front_up
                - (voxy_audio::PINNA_MAX_CUTOFF_HZ
                    + (voxy_audio::PINNA_ELEVATION_ABOVE_CUTOFF_HZ
                        - voxy_audio::PINNA_MAX_CUTOFF_HZ)
                        * diagonal))
                .abs()
                < 1e-2,
            "{front_up}"
        );
        let front_down = pinna_for([0.0; 3], [0.0, -5.0, -5.0]).unwrap();
        assert!(
            (front_down
                - (voxy_audio::PINNA_MAX_CUTOFF_HZ
                    + (voxy_audio::PINNA_ELEVATION_BELOW_CUTOFF_HZ
                        - voxy_audio::PINNA_MAX_CUTOFF_HZ)
                        * diagonal))
                .abs()
                < 1e-2,
            "{front_down}"
        );
        // Rear+elevated combines by the lower (stronger) cutoff.
        let rear_up = pinna_for([0.0; 3], [0.0, 5.0, 5.0]).unwrap();
        let expected_rear = voxy_audio::PINNA_MAX_CUTOFF_HZ
            + (voxy_audio::PINNA_REAR_CUTOFF_HZ - voxy_audio::PINNA_MAX_CUTOFF_HZ) * diagonal;
        assert!((rear_up - expected_rear).abs() < 1e-2, "{rear_up}");
        // Listener yaw +90° maps world -X to forward, so [-5,0,0] is front and
        // [+5,0,0] is behind.
        let rotated = |source: [f32; 3]| -> Option<f32> {
            let mut scene = SceneGraph::new(3);
            let listener = scene
                .spawn(
                    None,
                    Transform {
                        rotation: glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::from_array(source),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene.insert_component(owner, audio_source(true)).unwrap();
            extract_scene_audio(&scene, 1).unwrap().sources[0].pinna_cutoff_hz
        };
        assert_eq!(rotated([-5.0, 0.0, 0.0]), None);
        assert_eq!(
            rotated([5.0, 0.0, 0.0]),
            Some(voxy_audio::PINNA_REAR_CUTOFF_HZ)
        );
        // Non-spatial and listenerless sources bypass the cue.
        let (mut scene, _, source) = audio_pair([0.0; 3], [0.0, 0.0, 5.0]);
        assert!(
            extract_scene_audio(&scene, 1).unwrap().sources[0]
                .pinna_cutoff_hz
                .is_some()
        );
        scene.insert_component(source, audio_source(false)).unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].pinna_cutoff_hz,
            None
        );
        let (mut scene, listener, _) = audio_pair([0.0; 3], [0.0, 0.0, 5.0]);
        scene.set_active(listener, false).unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].pinna_cutoff_hz,
            None
        );
        // Direct helper degenerate/nonfinite fallbacks.
        assert_eq!(
            source_pinna_cutoff_hz([0.0; 3], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 5.0]),
            None
        );
        assert_eq!(
            source_pinna_cutoff_hz(
                [f32::NAN, 0.0, 0.0],
                [0.0, 0.0, -1.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 5.0]
            ),
            None
        );
    }
    #[test]
    fn pinna_cue_maps_notch_elevation_itd_ild_and_lateral_gating() {
        let listener = [0.0_f32; 3];
        let forward = [0.0, 0.0, -1.0];
        let up = [0.0, 1.0, 0.0];
        let right = [1.0, 0.0, 0.0];
        let cue_for = |source: [f32; 3]| source_pinna_cue(listener, right, forward, up, source);
        // Level front/side/coincident bypass every component.
        assert_eq!(cue_for([0.0, 0.0, -5.0]), None);
        assert_eq!(cue_for([5.0, 0.0, 0.0]), None);
        assert_eq!(cue_for([0.0; 3]), None);
        // Level rear: cutoff 5 kHz plus full rear notch; no elevation terms.
        let rear = cue_for([0.0, 0.0, 5.0]).unwrap();
        assert_eq!(rear.cutoff_hz, voxy_audio::PINNA_REAR_CUTOFF_HZ);
        assert_eq!(rear.notch_depth, voxy_audio::PINNA_NOTCH_MAX_DEPTH);
        assert_eq!(rear.elevation_itd_seconds, 0.0);
        assert_eq!(rear.elevation_ild_db, 0.0);
        // Overhead/underfoot: elevation cutoff + signed ITD; center lateral
        // keeps ILD at zero; no rear notch.
        let above = cue_for([0.0, 5.0, 0.0]).unwrap();
        assert_eq!(above.cutoff_hz, voxy_audio::PINNA_ELEVATION_ABOVE_CUTOFF_HZ);
        assert_eq!(above.notch_depth, 0.0);
        assert_eq!(
            above.elevation_itd_seconds,
            voxy_audio::PINNA_ELEVATION_ITD_MAX_SECONDS
        );
        assert_eq!(above.elevation_ild_db, 0.0);
        let below = cue_for([0.0, -5.0, 0.0]).unwrap();
        assert_eq!(below.cutoff_hz, voxy_audio::PINNA_ELEVATION_BELOW_CUTOFF_HZ);
        assert_eq!(
            below.elevation_itd_seconds,
            -voxy_audio::PINNA_ELEVATION_ITD_MAX_SECONDS
        );
        assert_eq!(below.elevation_ild_db, 0.0);
        // Diagonal above-right/front: elevation + lateral ILD; no notch.
        // Equal |x|, |y|, |z| = 5 components: rear = elevation = lateral = 1/sqrt(3).
        let diagonal = 1.0 / 3.0_f32.sqrt();
        let above_right = cue_for([5.0, 5.0, -5.0]).unwrap();
        assert_eq!(above_right.notch_depth, 0.0);
        assert!(
            (above_right.elevation_itd_seconds
                - voxy_audio::PINNA_ELEVATION_ITD_MAX_SECONDS * diagonal)
                .abs()
                < 1e-7
        );
        assert!(
            (above_right.elevation_ild_db - voxy_audio::PINNA_ELEVATION_ILD_MAX_DB * diagonal)
                .abs()
                < 1e-4
        );
        // Mirror side shares the signed above/below ILD magnitude; the runtime
        // selects near/far from the azimuth sign.
        let above_left = cue_for([-5.0, 5.0, -5.0]).unwrap();
        assert_eq!(above_right.elevation_ild_db, above_left.elevation_ild_db);
        let below_right = cue_for([5.0, -5.0, -5.0]).unwrap();
        assert!(
            (below_right.elevation_ild_db + voxy_audio::PINNA_ELEVATION_ILD_MAX_DB * diagonal)
                .abs()
                < 1e-4
        );
        // Rear+above+right combines min cutoff, rear notch, positive elevation
        // ITD and ILD.
        let combined = cue_for([5.0, 5.0, 5.0]).unwrap();
        let rear_component = voxy_audio::PINNA_MAX_CUTOFF_HZ
            + (voxy_audio::PINNA_REAR_CUTOFF_HZ - voxy_audio::PINNA_MAX_CUTOFF_HZ) * diagonal;
        assert!((combined.cutoff_hz - rear_component).abs() < 1e-2);
        assert!((combined.notch_depth - voxy_audio::PINNA_NOTCH_MAX_DEPTH * diagonal).abs() < 1e-4);
        assert!(
            (combined.elevation_itd_seconds
                - voxy_audio::PINNA_ELEVATION_ITD_MAX_SECONDS * diagonal)
                .abs()
                < 1e-7
        );
        assert!(
            (combined.elevation_ild_db - voxy_audio::PINNA_ELEVATION_ILD_MAX_DB * diagonal).abs()
                < 1e-4
        );
        // Degenerate right disables only ILD; the other components survive.
        let no_right = source_pinna_cue(listener, [0.0; 3], forward, up, [5.0, 5.0, -5.0]).unwrap();
        assert_eq!(no_right.elevation_ild_db, 0.0);
        assert!(no_right.elevation_itd_seconds > 0.0);
        // Snapshot extraction exposes the same components for an active source.
        let (scene, _, _) = audio_pair([0.0; 3], [5.0, 5.0, 5.0]);
        let extracted = &extract_scene_audio(&scene, 1).unwrap().sources[0];
        assert_eq!(
            Some(extracted.pinna_notch_depth),
            Some(combined.notch_depth)
        );
        assert_eq!(
            Some(extracted.pinna_elevation_itd_seconds),
            Some(combined.elevation_itd_seconds)
        );
        assert_eq!(
            Some(extracted.pinna_elevation_ild_db),
            Some(combined.elevation_ild_db)
        );
    }
    #[test]
    fn clear_path_and_walls_outside_segment_keep_unity_occlusion() {
        let source = Vec3::new(4.0, 0.0, 0.0);
        let wall = |x: f32, y: f32| (Vec3::new(x, y, 0.0), [0.1, 1.0, 1.0]);
        assert_eq!(occlusion_for(Vec3::ZERO, source, true, &[]), 1.0);
        // Beyond the source, behind the listener, or off the segment: no hit.
        assert_eq!(
            occlusion_for(Vec3::ZERO, source, true, &[wall(6.0, 0.0)]),
            1.0
        );
        assert_eq!(
            occlusion_for(Vec3::ZERO, source, true, &[wall(-2.0, 0.0)]),
            1.0
        );
        assert_eq!(
            occlusion_for(Vec3::ZERO, source, true, &[wall(2.0, 5.0)]),
            1.0
        );
        // Degenerate zero-distance pairs never cast a ray.
        assert_eq!(occlusion_for(source, source, true, &[wall(2.0, 0.0)]), 1.0);
    }
    #[test]
    fn blocking_surfaces_attenuate_half_per_surface_and_cap() {
        let source = Vec3::new(6.0, 0.0, 0.0);
        let wall = |x: f32| (Vec3::new(x, 0.0, 0.0), [0.1, 1.0, 1.0]);
        let one = occlusion_for(Vec3::ZERO, source, true, &[wall(2.0)]);
        let two = occlusion_for(Vec3::ZERO, source, true, &[wall(2.0), wall(4.0)]);
        let capped = occlusion_for(
            Vec3::ZERO,
            source,
            true,
            &[wall(1.0), wall(2.0), wall(3.0), wall(4.0), wall(5.0)],
        );
        assert_eq!(one, 0.5);
        assert_eq!(two, 0.25);
        assert!(two < one && capped < two);
        assert_eq!(capped, 0.0625);
        assert!(one.is_finite() && (0.0..=1.0).contains(&one));
    }
    #[test]
    fn own_colliders_and_contained_endpoints_are_ignored() {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        scene
            .insert_component(
                listener,
                BoxCollider {
                    half_extents: [1.0; 3],
                },
            )
            .unwrap();
        let source = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 4.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(source, audio_source(true)).unwrap();
        scene
            .insert_component(
                source,
                BoxCollider {
                    half_extents: [0.5; 3],
                },
            )
            .unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain,
            1.0
        );
        // Third-party colliders enclosing either endpoint do not occlude.
        assert_eq!(
            occlusion_for(Vec3::ZERO, Vec3::X * 4.0, true, &[(Vec3::ZERO, [1.0; 3])]),
            1.0
        );
        assert_eq!(
            occlusion_for(
                Vec3::ZERO,
                Vec3::X * 4.0,
                true,
                &[(Vec3::X * 4.0, [1.0; 3])]
            ),
            1.0
        );
    }
    #[test]
    fn listener_enclosing_colliders_do_not_count_toward_hit_cap() {
        let walls: Vec<(Vec3, [f32; 3])> = (0..65)
            .map(|index| (Vec3::ZERO, [0.5 + index as f32 * 0.01, 1.0, 1.0]))
            .collect();
        assert_eq!(occlusion_for(Vec3::ZERO, Vec3::X * 4.0, true, &walls), 1.0);
    }
    #[test]
    fn source_enclosing_colliders_do_not_count_toward_hit_cap() {
        let mut walls: Vec<(Vec3, [f32; 3])> = Vec::with_capacity(65);
        walls.push((Vec3::X * 4.0, [0.1, 1.0, 1.0]));
        for index in 0..64 {
            walls.push((Vec3::X * 8.0, [0.5 + index as f32 * 0.01, 1.0, 1.0]));
        }
        assert_eq!(occlusion_for(Vec3::ZERO, Vec3::X * 8.0, true, &walls), 0.5);
    }
    #[test]
    fn non_spatial_missing_listener_and_inactive_sources_keep_unity_occlusion() {
        let wall = (Vec3::X * 2.0, [0.1, 1.0, 1.0]);
        assert_eq!(
            occlusion_for(Vec3::ZERO, Vec3::X * 4.0, false, &[wall]),
            1.0
        );
        let mut scene = SceneGraph::new(3);
        let source = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 4.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(source, audio_source(true)).unwrap();
        let wall_node = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                wall_node,
                BoxCollider {
                    half_extents: [0.1, 1.0, 1.0],
                },
            )
            .unwrap();
        // Missing listener falls back to unity occlusion.
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain,
            1.0
        );
        let listener = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::ZERO,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        // Inactive spatial sources are not cast; activating them applies occlusion.
        scene.set_active(source, false).unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain,
            1.0
        );
        scene.set_active(source, true).unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain,
            0.5
        );
    }
    #[test]
    fn malformed_colliders_fall_back_to_unity_occlusion() {
        let source = Vec3::new(4.0, 0.0, 0.0);
        let wall = Vec3::new(2.0, 0.0, 0.0);
        assert_eq!(
            occlusion_for(Vec3::ZERO, source, true, &[(wall, [0.0, 1.0, 1.0])]),
            1.0
        );
        assert_eq!(
            occlusion_for(Vec3::ZERO, source, true, &[(wall, [f32::NAN, 1.0, 1.0])]),
            1.0
        );
    }
    #[test]
    fn character_bodies_occlude_like_static_colliders() {
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let source = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 4.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(source, audio_source(true)).unwrap();
        let body = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                body,
                crate::CharacterBody {
                    half_extents: [0.1, 1.0, 1.0],
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            extract_scene_audio(&scene, 1).unwrap().sources[0].occlusion_gain,
            0.5
        );
    }
    #[test]
    fn occlusion_hit_ceiling_saturates_at_the_floor() {
        let walls: Vec<(Vec3, [f32; 3])> = (0..65)
            .map(|index| {
                (
                    Vec3::new(1.0 + index as f32 * 0.08, 0.0, 0.0),
                    [0.02, 1.0, 1.0],
                )
            })
            .collect();
        assert_eq!(
            occlusion_for(Vec3::ZERO, Vec3::X * 8.0, true, &walls),
            0.0625
        );
    }
    #[test]
    fn occlusion_is_deterministic_and_sources_are_ordered_by_owner() {
        let mut scene = SceneGraph::new(8);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        for position in [
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(-4.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 4.0),
        ] {
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene.insert_component(owner, audio_source(true)).unwrap();
        }
        for position in [Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 2.0)] {
            let wall = scene
                .spawn(
                    None,
                    Transform {
                        translation: position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    wall,
                    BoxCollider {
                        half_extents: [0.1, 1.0, 1.0],
                    },
                )
                .unwrap();
        }
        let first = extract_scene_audio(&scene, 3).unwrap();
        let second = extract_scene_audio(&scene, 3).unwrap();
        assert_eq!(first, second);
        assert!(
            first
                .sources
                .windows(2)
                .all(|pair| pair[0].owner < pair[1].owner)
        );
        let gain = |position: Vec3| {
            first
                .sources
                .iter()
                .find(|source| source.position == position.to_array())
                .unwrap()
                .occlusion_gain
        };
        assert_eq!(gain(Vec3::new(4.0, 0.0, 0.0)), 0.5);
        assert_eq!(gain(Vec3::new(-4.0, 0.0, 0.0)), 1.0);
        assert_eq!(gain(Vec3::new(0.0, 0.0, 4.0)), 0.5);
    }
    #[test]
    fn occlusion_query_budget_is_bounded_and_falls_back_in_owner_order() {
        const COLLIDERS: usize = 512;
        const SOURCES: usize = 129;
        let mut scene = SceneGraph::new(COLLIDERS + SOURCES + 1);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        for _ in 0..SOURCES {
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::X * 4.0,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene.insert_component(owner, audio_source(true)).unwrap();
        }
        let wall = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                wall,
                BoxCollider {
                    half_extents: [0.1, 1.0, 1.0],
                },
            )
            .unwrap();
        for index in 1..COLLIDERS {
            let decoy = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(0.0, 10.0 + index as f32 * 0.01, 0.0),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    decoy,
                    BoxCollider {
                        half_extents: [0.01; 3],
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_audio(&scene, SOURCES).unwrap();
        assert_eq!(snapshot.sources.len(), SOURCES);
        assert!(
            snapshot
                .sources
                .iter()
                .all(|source| source.occlusion_gain.is_finite()
                    && (0.0..=1.0).contains(&source.occlusion_gain))
        );
        // 65536 collider scans / 512 colliders = 128 full rays; the 129th falls back.
        assert_eq!(
            snapshot
                .sources
                .iter()
                .filter(|source| source.occlusion_gain == 0.5)
                .count(),
            128
        );
        assert!(
            snapshot.sources[..128]
                .iter()
                .all(|source| source.occlusion_gain == 0.5)
        );
        assert_eq!(snapshot.sources[128].occlusion_gain, 1.0);
        assert!(
            snapshot
                .sources
                .windows(2)
                .all(|pair| pair[0].owner < pair[1].owner)
        );
    }

    #[test]
    fn reverb_descriptor_derives_bounded_snapshot_settings() {
        let mut scene = SceneGraph::new(5);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let non_spatial = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(non_spatial, audio_source(false))
            .unwrap();
        let spatial = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 3.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(spatial, audio_source(true)).unwrap();
        let reverb = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(reverb, AudioReverb::default())
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        let expected = sabine_eyring_rt60(240.0, 268.0, 0.3).unwrap();
        let settings = snapshot.reverb.expect("scene reverb");
        assert!((settings.rt60_seconds - expected).abs() < 1e-6);
        assert_eq!(settings.wet, 0.25);
        assert_eq!(settings.damping, 0.25);
        assert_eq!(settings.pre_delay, 0.02);
        assert_eq!(snapshot.sources.len(), 2);
        assert!(
            snapshot
                .sources
                .iter()
                .any(|source| !source.descriptor.spatial)
        );
        assert!(
            snapshot
                .sources
                .iter()
                .any(|source| source.descriptor.spatial)
        );
        let custom = AudioReverb {
            preset: None,
            room_size: [4.0, 3.0, 5.0],
            absorption: 0.5,
            wet: 0.8,
            damping: 0.75,
            pre_delay: 0.01,
            falloff: 1.5,
        };
        scene.insert_component(reverb, custom).unwrap();
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        let settings = snapshot.reverb.unwrap();
        assert!(
            (settings.rt60_seconds - sabine_eyring_rt60(60.0, 94.0, 0.5).unwrap()).abs() < 1e-6
        );
        assert_eq!(settings.wet, 0.8);
        assert_eq!(settings.damping, 0.75);
        assert_eq!(settings.pre_delay, 0.01);
        assert_eq!(AudioReverb::default().room_size, [8.0, 3.0, 10.0]);
        assert_eq!(AudioReverb::default().damping, 0.25);
        assert_eq!(AudioReverb::default().pre_delay, 0.02);
        assert_eq!(AudioReverb::default().falloff, 2.0);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers descriptor bounds, legacy zero defaults and invalid damping/pre-delay/falloff extraction"
    )]
    fn reverb_descriptor_validation_and_bounds_are_enforced() {
        assert_eq!(AudioReverb::default().damping, 0.25);
        assert_eq!(AudioReverb::default().pre_delay, 0.02);
        assert_eq!(AudioReverb::default().falloff, 2.0);
        let legacy: AudioReverb =
            serde_json::from_str(r#"{"room_size":[8.0,3.0,10.0],"absorption":0.3,"wet":0.25}"#)
                .unwrap();
        assert_eq!(legacy.damping, 0.0);
        assert_eq!(legacy.pre_delay, 0.0);
        assert_eq!(legacy.falloff, 0.0);
        assert!(legacy.valid());
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let zone = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(zone, AudioReverb::default())
            .unwrap();
        assert!(extract_scene_audio(&scene, 4).unwrap().reverb.is_some());
        let invalid_geometry = [
            AudioReverb {
                room_size: [0.5, 3.0, 10.0],
                ..AudioReverb::default()
            },
            AudioReverb {
                room_size: [8.0, 21.0, 10.0],
                ..AudioReverb::default()
            },
            AudioReverb {
                room_size: [8.0, 3.0, f32::NAN],
                ..AudioReverb::default()
            },
            AudioReverb {
                absorption: 0.05,
                ..AudioReverb::default()
            },
            AudioReverb {
                absorption: 0.95,
                ..AudioReverb::default()
            },
            AudioReverb {
                absorption: f32::NAN,
                ..AudioReverb::default()
            },
        ];
        for descriptor in invalid_geometry {
            assert!(!descriptor.valid());
            assert!(descriptor.rt60_seconds().is_err());
            assert!(descriptor.settings().is_err());
            scene.insert_component(zone, descriptor).unwrap();
            scene.set_active(zone, true).unwrap();
            let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
            assert!(error.contains("audio-reverb"), "{error}");
        }
        for wet in [-0.1, 1.1, f32::NAN] {
            let descriptor = AudioReverb {
                wet,
                ..AudioReverb::default()
            };
            assert!(!descriptor.valid());
            assert!(descriptor.settings().is_err());
            scene.insert_component(zone, descriptor).unwrap();
            scene.set_active(zone, false).unwrap();
            let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
            assert!(error.contains("audio-reverb"), "{error}");
        }
        for room in [[1.0, 1.0, 1.0], [20.0, 20.0, 20.0]] {
            for absorption in [0.1, 0.9] {
                let descriptor = AudioReverb {
                    preset: None,
                    room_size: room,
                    absorption,
                    wet: 0.5,
                    damping: 0.5,
                    pre_delay: 0.0,
                    falloff: 0.0,
                };
                assert!(descriptor.valid());
                let rt60 = descriptor.rt60_seconds().unwrap();
                assert!(
                    (REVERB_MIN_RT60_SECONDS..=REVERB_MAX_RT60_SECONDS).contains(&rt60),
                    "{rt60}"
                );
            }
        }
        for damping in [-0.1, 1.1, f32::NAN] {
            let descriptor = AudioReverb {
                damping,
                ..AudioReverb::default()
            };
            assert!(!descriptor.valid());
            assert!(descriptor.settings().is_err());
            scene.insert_component(zone, descriptor).unwrap();
            scene.set_active(zone, true).unwrap();
            let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
            assert!(error.contains("audio-reverb"), "{error}");
        }
        for pre_delay in [-0.1, 0.26, f32::NAN] {
            let descriptor = AudioReverb {
                pre_delay,
                ..AudioReverb::default()
            };
            assert!(!descriptor.valid());
            assert!(descriptor.settings().is_err());
            scene.insert_component(zone, descriptor).unwrap();
            scene.set_active(zone, true).unwrap();
            let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
            assert!(error.contains("audio-reverb"), "{error}");
        }
        for falloff in [-1.0, 101.0, f32::NAN] {
            let descriptor = AudioReverb {
                falloff,
                ..AudioReverb::default()
            };
            assert!(!descriptor.valid());
            assert!(descriptor.settings().is_err());
            scene.insert_component(zone, descriptor).unwrap();
            scene.set_active(zone, true).unwrap();
            let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
            assert!(error.contains("audio-reverb"), "{error}");
        }
        for pre_delay in [0.0, 0.25] {
            for falloff in [0.0, 100.0] {
                let descriptor = AudioReverb {
                    pre_delay,
                    falloff,
                    ..AudioReverb::default()
                };
                assert!(descriptor.valid());
                assert_eq!(descriptor.settings().unwrap().pre_delay, pre_delay);
            }
        }
    }

    #[test]
    fn reverb_zones_select_smallest_containing_zone_with_inclusive_bounds() {
        fn move_node(scene: &mut SceneGraph, node: NodeId, translation: Vec3) {
            scene
                .set_local(
                    node,
                    Transform {
                        translation,
                        ..Transform::default()
                    },
                )
                .unwrap();
        }
        let mut scene = SceneGraph::new(8);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let zone_a = scene.spawn(None, Transform::default()).unwrap();
        let a = AudioReverb {
            preset: None,
            room_size: [8.0, 3.0, 10.0],
            absorption: 0.3,
            wet: 0.25,
            damping: 0.0,
            pre_delay: 0.0,
            falloff: 0.0,
        };
        scene.insert_component(zone_a, a).unwrap();
        let zone_b = scene.spawn(None, Transform::default()).unwrap();
        let b = AudioReverb {
            preset: None,
            room_size: [4.0, 3.0, 5.0],
            absorption: 0.5,
            wet: 0.75,
            damping: 0.5,
            pre_delay: 0.0,
            falloff: 0.0,
        };
        scene.insert_component(zone_b, b).unwrap();
        let zone_c = scene.spawn(None, Transform::default()).unwrap();
        let c = AudioReverb {
            preset: None,
            room_size: [5.0, 4.0, 3.0],
            absorption: 0.4,
            wet: 0.35,
            damping: 0.9,
            pre_delay: 0.0,
            falloff: 0.0,
        };
        scene.insert_component(zone_c, c).unwrap();
        let selected = |scene: &SceneGraph| extract_scene_audio(scene, 2).unwrap().reverb;
        // Overlap: B is smaller than A; B and C tie at 60 m³ and B has the lower owner id.
        assert_eq!(selected(&scene), Some(b.settings().unwrap()));
        // Inside A only (x=3.5 is beyond B/C half extents).
        move_node(&mut scene, listener, Vec3::new(3.5, 0.0, 0.0));
        assert_eq!(selected(&scene), Some(a.settings().unwrap()));
        // Exactly on A's boundary is inclusive.
        move_node(&mut scene, listener, Vec3::new(4.0, 1.5, 5.0));
        assert_eq!(selected(&scene), Some(a.settings().unwrap()));
        // Exactly on B's boundary (and inside A): B is the smaller zone.
        move_node(&mut scene, listener, Vec3::new(2.0, 1.5, 2.5));
        assert_eq!(selected(&scene), Some(b.settings().unwrap()));
        // Just outside A on x leaves no containing zone.
        move_node(&mut scene, listener, Vec3::new(4.001, 0.0, 0.0));
        assert_eq!(selected(&scene), None);
        // Inactive zones are ignored: C becomes the smallest active, then A, then none.
        move_node(&mut scene, listener, Vec3::ZERO);
        scene.set_active(zone_b, false).unwrap();
        assert_eq!(selected(&scene), Some(c.settings().unwrap()));
        scene.set_active(zone_c, false).unwrap();
        assert_eq!(selected(&scene), Some(a.settings().unwrap()));
        scene.set_active(zone_a, false).unwrap();
        assert_eq!(selected(&scene), None);
        scene.set_active(zone_b, true).unwrap();
        assert_eq!(selected(&scene), Some(b.settings().unwrap()));
        // Moving C's owner translation moves its zone.
        scene.set_active(zone_a, true).unwrap();
        scene.set_active(zone_b, true).unwrap();
        scene.set_active(zone_c, true).unwrap();
        move_node(&mut scene, listener, Vec3::new(10.0, 0.0, 0.0));
        assert_eq!(selected(&scene), None);
        move_node(&mut scene, zone_c, Vec3::new(10.0, 0.0, 0.0));
        assert_eq!(selected(&scene), Some(c.settings().unwrap()));
        // Moving B away from A/C lets a listener inside B alone select B.
        move_node(&mut scene, zone_b, Vec3::new(20.0, 0.0, 0.0));
        move_node(&mut scene, listener, Vec3::new(20.0, 0.0, 0.0));
        assert_eq!(selected(&scene), Some(b.settings().unwrap()));
        // No active listener selects no zone.
        scene.set_active(listener, false).unwrap();
        assert_eq!(selected(&scene), None);
    }

    #[test]
    fn reverb_falloff_blends_outside_zones_by_outside_distance() {
        fn move_node(scene: &mut SceneGraph, node: NodeId, translation: Vec3) {
            scene
                .set_local(
                    node,
                    Transform {
                        translation,
                        ..Transform::default()
                    },
                )
                .unwrap();
        }
        let mut scene = SceneGraph::new(4);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let zone = scene.spawn(None, Transform::default()).unwrap();
        let base = AudioReverb {
            preset: None,
            room_size: [8.0, 3.0, 10.0],
            absorption: 0.4,
            wet: 0.8,
            damping: 0.5,
            pre_delay: 0.01,
            falloff: 2.0,
        };
        scene.insert_component(zone, base).unwrap();
        let selected = |scene: &SceneGraph| extract_scene_audio(scene, 2).unwrap().reverb;
        let inside = selected(&scene).unwrap();
        assert_eq!(inside.wet, 0.8);
        assert_eq!(inside.pre_delay, 0.01);
        assert_eq!(inside.damping, 0.5);
        let rt60 = base.rt60_seconds().unwrap();
        assert!((inside.rt60_seconds - rt60).abs() < 1e-6);
        // Just outside the room: x=4.5, outside=0.5, t=0.25.
        move_node(&mut scene, listener, Vec3::new(4.5, 0.0, 0.0));
        let blend = selected(&scene).unwrap();
        let t = 0.25_f64;
        let expected = (f64::from(base.wet) * (1.0 - (3.0 * t * t - 2.0 * t * t * t))) as f32;
        assert!((blend.wet - expected).abs() < 1e-6, "{blend:?}");
        assert_eq!(blend.pre_delay, 0.01);
        assert_eq!(blend.damping, 0.5);
        assert!((blend.rt60_seconds - rt60).abs() < 1e-6);
        // Half falloff: x=5, outside=1, t=0.5, smoothstep=0.5 => wet=0.4.
        move_node(&mut scene, listener, Vec3::new(5.0, 0.0, 0.0));
        let half = selected(&scene).unwrap();
        assert!((half.wet - 0.4).abs() < 1e-6, "{half:?}");
        // At falloff boundary x=6, t=1 => dry None.
        move_node(&mut scene, listener, Vec3::new(6.0, 0.0, 0.0));
        assert_eq!(selected(&scene), None);
        move_node(&mut scene, listener, Vec3::new(6.1, 0.0, 0.0));
        assert_eq!(selected(&scene), None);
        // Expanded AABB corner with Euclidean outside distance > falloff is dry.
        move_node(&mut scene, listener, Vec3::new(5.9, 3.4, 0.0));
        assert_eq!(selected(&scene), None);
        // Expanded AABB corner still within Euclidean falloff blends.
        move_node(&mut scene, listener, Vec3::new(5.5, 2.5, 0.0));
        let corner = selected(&scene).unwrap();
        let t = (1.5_f64.powi(2) + 1.0_f64.powi(2)).sqrt() / 2.0;
        let expected = (f64::from(base.wet) * (1.0 - (3.0 * t * t - 2.0 * t * t * t))) as f32;
        assert!((corner.wet - expected).abs() < 1e-6, "{corner:?}");
        // Room boundary remains inside with full wet.
        move_node(&mut scene, listener, Vec3::new(4.0, 1.5, 5.0));
        assert_eq!(selected(&scene), Some(inside));
        // falloff=0 preserves historical inside-only behavior.
        scene
            .insert_component(
                zone,
                AudioReverb {
                    falloff: 0.0,
                    ..base
                },
            )
            .unwrap();
        move_node(&mut scene, listener, Vec3::new(5.0, 0.0, 0.0));
        assert_eq!(selected(&scene), None);
        // Inactive zones are ignored even inside their falloff.
        scene.insert_component(zone, base).unwrap();
        scene.set_active(zone, false).unwrap();
        assert_eq!(selected(&scene), None);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers normalized-distance selection and volume/NodeId tie breaks across three scenes"
    )]
    fn reverb_falloff_selects_nearest_normalized_zone_and_breaks_ties() {
        fn move_node(scene: &mut SceneGraph, node: NodeId, translation: Vec3) {
            scene
                .set_local(
                    node,
                    Transform {
                        translation,
                        ..Transform::default()
                    },
                )
                .unwrap();
        }
        // Candidate A has the larger absolute outside distance (4 m) but smaller
        // normalized distance 4/10=0.4 than B's 2/4=0.5; A wins.
        let mut scene = SceneGraph::new(4);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        move_node(&mut scene, listener, Vec3::new(5.0, 0.0, 0.0));
        let zone_a = scene.spawn(None, Transform::default()).unwrap();
        let a = AudioReverb {
            preset: None,
            room_size: [2.0, 2.0, 2.0],
            absorption: 0.3,
            wet: 0.8,
            damping: 0.0,
            pre_delay: 0.01,
            falloff: 10.0,
        };
        scene.insert_component(zone_a, a).unwrap();
        let zone_b = scene.spawn(None, Transform::default()).unwrap();
        let b = AudioReverb {
            preset: None,
            room_size: [6.0, 6.0, 6.0],
            absorption: 0.3,
            wet: 0.4,
            damping: 0.0,
            pre_delay: 0.02,
            falloff: 4.0,
        };
        scene.insert_component(zone_b, b).unwrap();
        let selected = |scene: &SceneGraph| extract_scene_audio(scene, 2).unwrap().reverb;
        let blended = selected(&scene).unwrap();
        let t = 0.4_f64;
        let expected = (f64::from(a.wet) * (1.0 - (3.0 * t * t - 2.0 * t * t * t))) as f32;
        assert!((blended.wet - expected).abs() < 1e-6, "{blended:?}");
        assert_eq!(blended.pre_delay, 0.01);
        // Equal normalized distance 0.5: smaller volume wins (C volume 8 < D 64).
        let mut scene = SceneGraph::new(4);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        move_node(&mut scene, listener, Vec3::new(3.0, 0.0, 0.0));
        let zone_c = scene.spawn(None, Transform::default()).unwrap();
        let c = AudioReverb {
            preset: None,
            room_size: [2.0, 2.0, 2.0],
            absorption: 0.3,
            wet: 0.8,
            damping: 0.0,
            pre_delay: 0.0,
            falloff: 4.0,
        };
        scene.insert_component(zone_c, c).unwrap();
        let zone_d = scene.spawn(None, Transform::default()).unwrap();
        let d = AudioReverb {
            preset: None,
            room_size: [4.0, 4.0, 4.0],
            absorption: 0.3,
            wet: 0.4,
            damping: 0.0,
            pre_delay: 0.0,
            falloff: 2.0,
        };
        scene.insert_component(zone_d, d).unwrap();
        let selected = |scene: &SceneGraph| extract_scene_audio(scene, 2).unwrap().reverb;
        let blended = selected(&scene).unwrap();
        assert!((blended.wet - 0.4).abs() < 1e-6, "{blended:?}");
        // Equal normalized distance and volume: lower owner NodeId wins.
        let mut scene = SceneGraph::new(4);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        move_node(&mut scene, listener, Vec3::new(3.0, 0.0, 0.0));
        let zone_e = scene.spawn(None, Transform::default()).unwrap();
        let e = AudioReverb {
            preset: None,
            room_size: [4.0, 4.0, 4.0],
            absorption: 0.3,
            wet: 0.8,
            damping: 0.0,
            pre_delay: 0.0,
            falloff: 2.0,
        };
        scene.insert_component(zone_e, e).unwrap();
        let zone_f = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(6.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let f = AudioReverb {
            preset: None,
            room_size: [4.0, 4.0, 4.0],
            absorption: 0.3,
            wet: 0.4,
            damping: 0.0,
            pre_delay: 0.0,
            falloff: 2.0,
        };
        scene.insert_component(zone_f, f).unwrap();
        let blended = extract_scene_audio(&scene, 2).unwrap().reverb.unwrap();
        assert!((blended.wet - 0.4).abs() < 1e-6, "{blended:?}");
    }

    #[test]
    fn reverb_containing_zone_wins_over_falloff_candidates() {
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let containing = scene.spawn(None, Transform::default()).unwrap();
        let a = AudioReverb {
            preset: None,
            room_size: [8.0, 3.0, 10.0],
            absorption: 0.3,
            wet: 0.25,
            damping: 0.0,
            pre_delay: 0.0,
            falloff: 0.0,
        };
        scene.insert_component(containing, a).unwrap();
        let far = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(20.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let b = AudioReverb {
            preset: None,
            room_size: [4.0, 4.0, 4.0],
            absorption: 0.3,
            wet: 0.9,
            damping: 0.0,
            pre_delay: 0.0,
            falloff: 20.0,
        };
        scene.insert_component(far, b).unwrap();
        let selected = |scene: &SceneGraph| extract_scene_audio(scene, 2).unwrap().reverb;
        // Listener at origin is inside A (volume 240) and within B's falloff
        // candidate expanded AABB (d=18, t=0.9); containment wins regardless.
        assert_eq!(selected(&scene), Some(a.settings().unwrap()));
        // Deactivating A leaves B's falloff blend, whose effective wet is small
        // because t=0.9 (smoothstep 0.972 => wet 0.9*0.028).
        scene.set_active(containing, false).unwrap();
        let t = 0.9_f64;
        let expected = (f64::from(b.wet) * (1.0 - (3.0 * t * t - 2.0 * t * t * t))) as f32;
        let blended = selected(&scene).unwrap();
        assert!((blended.wet - expected).abs() < 1e-6, "{blended:?}");
    }

    #[test]
    fn reverb_zone_center_is_owner_world_translation_and_bounds_ignore_rotation_scale() {
        fn move_node(scene: &mut SceneGraph, node: NodeId, translation: Vec3) {
            scene
                .set_local(
                    node,
                    Transform {
                        translation,
                        ..Transform::default()
                    },
                )
                .unwrap();
        }
        let mut scene = SceneGraph::new(6);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let parent = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(10.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let zone = scene
            .spawn(
                Some(parent),
                Transform {
                    rotation: glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                    scale: Vec3::new(2.0, 2.0, 2.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let descriptor = AudioReverb {
            preset: None,
            room_size: [4.0, 3.0, 5.0],
            absorption: 0.5,
            wet: 0.75,
            damping: 0.6,
            pre_delay: 0.0,
            falloff: 0.0,
        };
        scene.insert_component(zone, descriptor).unwrap();
        let selected = |scene: &SceneGraph| extract_scene_audio(scene, 1).unwrap().reverb;
        // Center comes from the parent world translation (10, 0, 0).
        move_node(&mut scene, listener, Vec3::new(10.0, 0.0, 0.0));
        assert_eq!(selected(&scene), Some(descriptor.settings().unwrap()));
        // Bounds are world-unit room_size [4,3,5] => half x = 2; rotation/scale ignored.
        move_node(&mut scene, listener, Vec3::new(12.0, 0.0, 0.0));
        assert_eq!(selected(&scene), Some(descriptor.settings().unwrap()));
        // A rotated or scaled box would contain x=12.1 or x=13; this policy does not.
        move_node(&mut scene, listener, Vec3::new(12.1, 0.0, 0.0));
        assert_eq!(selected(&scene), None);
        move_node(&mut scene, listener, Vec3::new(13.0, 0.0, 0.0));
        assert_eq!(selected(&scene), None);
        // The child's local origin is not the zone center; world translation is.
        move_node(&mut scene, listener, Vec3::ZERO);
        assert_eq!(selected(&scene), None);
    }

    #[test]
    fn reverb_zone_rejects_nonfinite_owner_world_geometry() {
        // Overflowing world matrices surface as geometry errors from extraction
        // (SceneGraph reports WorldOverflow on the world lookup); extraction also
        // keeps a defensive finite check for any future nonfinite zone geometry.
        let mut scene = SceneGraph::new(4);
        let parent = scene
            .spawn(
                None,
                Transform {
                    scale: Vec3::splat(1.0e38),
                    ..Transform::default()
                },
            )
            .unwrap();
        let zone = scene
            .spawn(
                Some(parent),
                Transform {
                    translation: Vec3::splat(1.0e38),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(zone, AudioReverb::default())
            .unwrap();
        let error = extract_scene_audio(&scene, 1).unwrap_err().to_string();
        assert!(
            error.contains("WorldOverflow") || error.contains("reverb zone geometry"),
            "{error}"
        );
    }

    #[test]
    fn audio_reverb_presets_map_deterministically_and_validate() {
        let names = [
            "default",
            "generic",
            "padded_cell",
            "room",
            "bathroom",
            "livingroom",
            "stoneroom",
            "auditorium",
            "concerthall",
            "cave",
            "arena",
            "hangar",
            "carpeted_hallway",
            "hallway",
            "stone_corridor",
            "alley",
            "forest",
            "city",
            "mountains",
            "quarry",
            "plain",
            "parking_lot",
            "sewer_pipe",
            "underwater",
        ];
        assert_eq!(AudioReverbPreset::ALL.len(), names.len());
        assert_eq!(AudioReverbPreset::default(), AudioReverbPreset::Default);
        let mut seen = std::collections::BTreeSet::new();
        for (preset, name) in AudioReverbPreset::ALL.into_iter().zip(names) {
            assert_eq!(
                serde_json::to_string(&preset).unwrap(),
                format!("\"{name}\"")
            );
            assert_eq!(
                serde_json::from_str::<AudioReverbPreset>(&format!("\"{name}\"")).unwrap(),
                preset
            );
            assert!(seen.insert(name), "duplicate preset name {name}");
            let descriptor = AudioReverb::from_preset(preset);
            assert_eq!(descriptor.preset, Some(preset));
            assert!(descriptor.valid(), "{name}");
            let effective = descriptor.effective();
            assert_eq!(effective.preset, None);
            assert_eq!(descriptor.resolved(), effective);
            assert_eq!(
                descriptor.settings().unwrap(),
                effective.settings().unwrap()
            );
            assert!(
                descriptor
                    .room_size
                    .iter()
                    .all(|size| size.is_finite() && (1.0..=20.0).contains(size)),
                "{name}"
            );
            assert!((0.1..=0.9).contains(&descriptor.absorption), "{name}");
            assert!((0.0..=1.0).contains(&descriptor.wet), "{name}");
            assert!((0.0..=1.0).contains(&descriptor.damping), "{name}");
            assert!((0.0..=0.25).contains(&descriptor.pre_delay), "{name}");
            assert!((0.0..=100.0).contains(&descriptor.falloff), "{name}");
            let rt60 = descriptor.rt60_seconds().unwrap();
            assert_eq!(rt60, effective.rt60_seconds().unwrap());
            assert!(rt60.is_finite());
            assert!(
                (REVERB_MIN_RT60_SECONDS..=REVERB_MAX_RT60_SECONDS).contains(&rt60),
                "{name}: {rt60}"
            );
            let json = serde_json::to_value(descriptor).unwrap();
            assert_eq!(json["preset"], serde_json::json!(name));
            let roundtrip: AudioReverb = serde_json::from_value(json).unwrap();
            assert_eq!(roundtrip, descriptor);
            let preset_only: AudioReverb =
                serde_json::from_str(&format!(r#"{{"preset":"{name}"}}"#)).unwrap();
            assert_eq!(preset_only, descriptor);
            assert_eq!(preset_only.effective(), effective);
        }
        assert_eq!(
            AudioReverb::from_preset(AudioReverbPreset::Default).effective(),
            AudioReverb::default()
        );
        let cave = AudioReverb::from_preset(AudioReverbPreset::Cave);
        assert_eq!(cave.room_size, [11.4; 3]);
        assert_eq!(cave.absorption, 0.1);
        assert_eq!(cave.wet, 0.141);
        assert_eq!(cave.damping, 0.0);
        assert_eq!(cave.pre_delay, 0.037);
        assert_eq!(cave.falloff, 5.0);
        assert!((cave.rt60_seconds().unwrap() - 2.91).abs() < 0.02);
        let padded = AudioReverb::from_preset(AudioReverbPreset::PaddedCell);
        assert_eq!(padded.damping, 0.9);
        assert!((padded.rt60_seconds().unwrap() - 0.17).abs() < 0.01);
        for preset in [AudioReverbPreset::Arena, AudioReverbPreset::Hangar] {
            let saturated = AudioReverb::from_preset(preset).rt60_seconds().unwrap();
            assert!((saturated - 5.09).abs() < 0.02, "{preset:?}: {saturated}");
        }
    }

    #[test]
    fn audio_reverb_preset_precedence_overrides_raw_fields_and_rejects_invalid_names() {
        let expected = AudioReverb::from_preset(AudioReverbPreset::Cave).effective();
        let expected_settings = expected.settings().unwrap();
        let overridden = AudioReverb {
            preset: Some(AudioReverbPreset::Cave),
            room_size: [1.0; 3],
            absorption: 0.9,
            wet: 0.99,
            damping: 0.99,
            pre_delay: 0.2,
            falloff: 0.0,
        };
        assert!(overridden.valid());
        assert_eq!(overridden.effective(), expected);
        assert_eq!(overridden.resolved(), expected);
        assert_eq!(overridden.settings().unwrap(), expected_settings);
        assert_eq!(
            overridden.rt60_seconds().unwrap(),
            expected.rt60_seconds().unwrap()
        );
        let parsed: AudioReverb = serde_json::from_str(
            r#"{"preset":"cave","room_size":[1.0,1.0,1.0],"absorption":0.9,"wet":0.99,"damping":0.99,"pre_delay":0.2,"falloff":0.0}"#,
        )
        .unwrap();
        assert_eq!(parsed, overridden);
        assert_eq!(parsed.settings().unwrap(), expected_settings);
        // Out-of-range raw fields are ignored while a preset is active.
        let ignored: AudioReverb = serde_json::from_str(
            r#"{"preset":"cave","room_size":[0.0,0.0,0.0],"absorption":5.0,"wet":5.0,"damping":5.0,"pre_delay":5.0,"falloff":-1.0}"#,
        )
        .unwrap();
        assert!(ignored.valid());
        assert_eq!(ignored.effective(), expected);
        assert_eq!(ignored.settings().unwrap(), expected_settings);
        // Legacy (preset-less) documents keep the exact required fields, zero
        // legacy defaults and raw-field validation.
        let legacy: AudioReverb =
            serde_json::from_str(r#"{"room_size":[8.0,3.0,10.0],"absorption":0.3,"wet":0.25}"#)
                .unwrap();
        assert_eq!(legacy.preset, None);
        assert_eq!(legacy.damping, 0.0);
        assert_eq!(legacy.pre_delay, 0.0);
        assert_eq!(legacy.falloff, 0.0);
        assert_eq!(legacy.effective(), legacy);
        assert_eq!(legacy.resolved(), legacy);
        assert!(
            serde_json::to_value(legacy)
                .unwrap()
                .get("preset")
                .is_none()
        );
        assert!(serde_json::from_str::<AudioReverb>(r#"{"absorption":0.3,"wet":0.25}"#).is_err());
        assert!(
            serde_json::from_str::<AudioReverb>(r#"{"room_size":[8,3,10],"wet":0.25}"#).is_err()
        );
        assert!(
            serde_json::from_str::<AudioReverb>(r#"{"room_size":[8,3,10],"absorption":0.3}"#)
                .is_err()
        );
        assert!(serde_json::from_str::<AudioReverb>(r#"{"preset":"cathedral"}"#).is_err());
        assert!(serde_json::from_str::<AudioReverbPreset>(r#""Cave""#).is_err());
        assert!(
            serde_json::from_str::<AudioReverb>(r#"{"preset":"cave","unexpected":1}"#).is_err()
        );
        let invalid = AudioReverb {
            preset: None,
            wet: 1.5,
            ..AudioReverb::default()
        };
        assert!(!invalid.valid());
        assert!(invalid.settings().is_err());
    }

    #[test]
    fn reverb_preset_zone_selection_uses_effective_room_volume_and_bounds() {
        let mut scene = SceneGraph::new(8);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        // PaddedCell is a 3.9 m cube; its raw 20 m box / 0.01 wet / zero
        // falloff are deliberately misleading authored leftovers.
        let padded_zone = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                padded_zone,
                AudioReverb {
                    preset: Some(AudioReverbPreset::PaddedCell),
                    room_size: [20.0; 3],
                    absorption: 0.3,
                    wet: 0.01,
                    damping: 0.0,
                    pre_delay: 0.0,
                    falloff: 0.0,
                },
            )
            .unwrap();
        // Bathroom is an 18.6 m cube; its raw 1 m box would win by raw volume.
        let bathroom_zone = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                bathroom_zone,
                AudioReverb {
                    preset: Some(AudioReverbPreset::Bathroom),
                    room_size: [1.0; 3],
                    ..AudioReverb::default()
                },
            )
            .unwrap();
        let padded = AudioReverb::from_preset(AudioReverbPreset::PaddedCell)
            .settings()
            .unwrap();
        let bathroom = AudioReverb::from_preset(AudioReverbPreset::Bathroom)
            .settings()
            .unwrap();
        let selected = |scene: &SceneGraph| extract_scene_audio(scene, 4).unwrap().reverb;
        // Both effective rooms contain the listener: the smaller effective
        // volume (PaddedCell) wins over the inverted raw volumes.
        assert_eq!(selected(&scene), Some(padded));
        let move_listener = |scene: &mut SceneGraph, x: f32| {
            scene
                .set_local(
                    listener,
                    Transform {
                        translation: Vec3::new(x, 0.0, 0.0),
                        ..Transform::default()
                    },
                )
                .unwrap();
        };
        // x=3 is outside PaddedCell's effective 3.9 m bounds (half 1.95) but
        // inside its raw 20 m box and inside Bathroom's 18.6 m bounds.
        move_listener(&mut scene, 3.0);
        assert_eq!(selected(&scene), Some(bathroom));
        // x=9.5 is just outside Bathroom's half extent 9.3 and inside its
        // 5 m preset falloff (raw falloff is 0.0): blended wet, preset damping.
        move_listener(&mut scene, 9.5);
        let blended = selected(&scene).expect("Bathroom falloff blend");
        let t = 0.2_f64 / 5.0;
        let expected = (f64::from(bathroom.wet) * (1.0 - (3.0 * t * t - 2.0 * t * t * t))) as f32;
        assert!((blended.wet - expected).abs() < 1e-6, "{blended:?}");
        assert_eq!(blended.damping, bathroom.damping);
        assert_eq!(blended.pre_delay, bathroom.pre_delay);
        assert!((blended.rt60_seconds - bathroom.rt60_seconds).abs() < 1e-6);
        // x=15 is beyond both preset rooms plus their 5 m falloff.
        move_listener(&mut scene, 15.0);
        assert_eq!(selected(&scene), None);
    }

    #[test]
    fn audio_cone_defaults_validation_and_extraction_rejection() {
        let defaults = AudioCone::default();
        assert_eq!(
            defaults,
            AudioCone {
                inner_cone_degrees: 90.0,
                outer_cone_degrees: 180.0,
                outer_gain: 0.5,
            }
        );
        assert!(defaults.valid());
        for valid in [
            AudioCone {
                inner_cone_degrees: 0.0,
                outer_cone_degrees: 0.0,
                outer_gain: 0.0,
            },
            AudioCone {
                inner_cone_degrees: 0.0,
                outer_cone_degrees: 360.0,
                outer_gain: 0.0,
            },
            AudioCone {
                inner_cone_degrees: 360.0,
                outer_cone_degrees: 360.0,
                outer_gain: 1.0,
            },
            AudioCone {
                inner_cone_degrees: 180.0,
                outer_cone_degrees: 180.0,
                outer_gain: 0.5,
            },
        ] {
            assert!(valid.valid(), "{valid:?}");
        }
        for invalid in [
            AudioCone {
                inner_cone_degrees: -0.1,
                ..defaults
            },
            AudioCone {
                inner_cone_degrees: 361.0,
                ..defaults
            },
            AudioCone {
                inner_cone_degrees: 181.0,
                outer_cone_degrees: 180.0,
                outer_gain: 0.5,
            },
            AudioCone {
                outer_cone_degrees: 361.0,
                ..defaults
            },
            AudioCone {
                outer_gain: -0.1,
                ..defaults
            },
            AudioCone {
                outer_gain: 1.1,
                ..defaults
            },
            AudioCone {
                inner_cone_degrees: f32::NAN,
                ..defaults
            },
            AudioCone {
                outer_cone_degrees: f32::INFINITY,
                ..defaults
            },
            AudioCone {
                outer_gain: f32::NAN,
                ..defaults
            },
        ] {
            assert!(!invalid.valid(), "{invalid:?}");
            let mut orphan = SceneGraph::new(2);
            let node = orphan.spawn(None, Transform::default()).unwrap();
            orphan.insert_component(node, invalid).unwrap();
            let error = extract_scene_audio(&orphan, 2).unwrap_err().to_string();
            assert!(error.contains("audio-cone"), "{error}");
            let mut attached = SceneGraph::new(2);
            let node = attached.spawn(None, Transform::default()).unwrap();
            attached.insert_component(node, audio_source(true)).unwrap();
            attached.insert_component(node, invalid).unwrap();
            assert!(extract_scene_audio(&attached, 2).is_err());
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers identity, rotation, parent propagation and degenerate forward extraction"
    )]
    fn audio_cone_extraction_derives_forward_and_copies_owner_cone() {
        fn assert_forward(actual: Option<[f32; 3]>, expected: [f32; 3]) {
            let actual = actual.expect("source forward");
            for axis in 0..3 {
                assert!(
                    (actual[axis] - expected[axis]).abs() < 1e-6,
                    "{actual:?} != {expected:?}"
                );
            }
        }
        let mut scene = SceneGraph::new(6);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let source = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(10.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(source, audio_source(true)).unwrap();
        let custom = AudioCone {
            inner_cone_degrees: 30.0,
            outer_cone_degrees: 120.0,
            outer_gain: 0.25,
        };
        scene.insert_component(source, custom).unwrap();
        let quiet = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(quiet, audio_source(false)).unwrap();
        let orphan = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(orphan, AudioCone::default())
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 4).unwrap();
        assert_eq!(snapshot.sources.len(), 2);
        let first = snapshot
            .sources
            .iter()
            .find(|entry| entry.owner == source)
            .unwrap();
        assert_eq!(first.cone, Some(custom));
        assert_eq!(first.position, [10.0, 0.0, 0.0]);
        assert_forward(first.forward, [0.0, 0.0, -1.0]);
        let second = snapshot
            .sources
            .iter()
            .find(|entry| entry.owner == quiet)
            .unwrap();
        assert_eq!(second.cone, None);
        assert_forward(second.forward, [0.0, 0.0, -1.0]);
        // Local -Z rotated +90° around +Y points along world -X.
        scene
            .set_local(
                source,
                Transform {
                    translation: Vec3::new(10.0, 0.0, 0.0),
                    rotation: glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                    scale: Vec3::ONE,
                },
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 4).unwrap();
        let first = snapshot
            .sources
            .iter()
            .find(|entry| entry.owner == source)
            .unwrap();
        assert_forward(first.forward, [-1.0, 0.0, 0.0]);
        assert_eq!(first.cone, Some(custom));
        // Parent rotation propagates and non-uniform scale still normalizes forward.
        let parent = scene
            .spawn(
                None,
                Transform {
                    rotation: glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                    scale: Vec3::new(2.0, 3.0, 4.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let child = scene.spawn(Some(parent), Transform::default()).unwrap();
        scene.insert_component(child, audio_source(true)).unwrap();
        let snapshot = extract_scene_audio(&scene, 4).unwrap();
        let child_snapshot = snapshot
            .sources
            .iter()
            .find(|entry| entry.owner == child)
            .unwrap();
        assert_forward(child_snapshot.forward, [-1.0, 0.0, 0.0]);
        assert_eq!(child_snapshot.cone, None);
        // Zero scale collapses forward: absent normalized axis, no extraction error.
        scene
            .set_local(
                child,
                Transform {
                    scale: Vec3::ZERO,
                    ..Transform::default()
                },
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 4).unwrap();
        let child_snapshot = snapshot
            .sources
            .iter()
            .find(|entry| entry.owner == child)
            .unwrap();
        assert_eq!(child_snapshot.forward, None);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers per-source extraction, malformed/orphan rejection and authoring validation"
    )]
    fn audio_range_extracts_per_source_and_rejects_malformed_or_orphan_components() {
        let mut scene = SceneGraph::new(6);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let ranged = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(ranged, audio_source(true)).unwrap();
        let range = AudioRange {
            start_seconds: 0.25,
            end_seconds: 0.75,
        };
        scene.insert_component(ranged, range).unwrap();
        let legacy = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::Y * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(legacy, audio_source(true)).unwrap();
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        assert_eq!(snapshot.sources.len(), 2);
        assert_eq!(
            snapshot
                .sources
                .iter()
                .find(|source| source.owner == ranged)
                .unwrap()
                .range,
            Some(range)
        );
        assert_eq!(
            snapshot
                .sources
                .iter()
                .find(|source| source.owner == legacy)
                .unwrap()
                .range,
            None
        );
        // Inactive sources keep their validated range in the snapshot.
        scene.set_active(ranged, false).unwrap();
        let paused = extract_scene_audio(&scene, 2).unwrap();
        assert_eq!(
            paused
                .sources
                .iter()
                .find(|source| source.owner == ranged)
                .unwrap()
                .range,
            Some(range)
        );
        scene.set_active(ranged, true).unwrap();
        // Malformed range descriptors reject extraction on source owners.
        for bad in [
            AudioRange {
                start_seconds: -0.1,
                end_seconds: 0.5,
            },
            AudioRange {
                start_seconds: 0.5,
                end_seconds: 0.5,
            },
            AudioRange {
                start_seconds: 0.8,
                end_seconds: 0.5,
            },
            AudioRange {
                start_seconds: f32::NAN,
                end_seconds: 0.5,
            },
            AudioRange {
                start_seconds: 0.0,
                end_seconds: f32::INFINITY,
            },
            AudioRange {
                start_seconds: 0.0,
                end_seconds: AudioRange::MAX_SECONDS + 1.0,
            },
        ] {
            scene.insert_component(ranged, bad).unwrap();
            let error = extract_scene_audio(&scene, 2).unwrap_err();
            assert!(
                error.to_string().contains("game.audio-range.v1"),
                "{bad:?}: {error}"
            );
        }
        scene.insert_component(ranged, range).unwrap();
        // A range on an owner without an AudioSource is rejected even when the
        // descriptor itself is valid or malformed.
        let orphan = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(orphan, range).unwrap();
        let error = extract_scene_audio(&scene, 2).unwrap_err();
        assert!(error.to_string().contains("game.audio-range.v1"), "{error}");
        scene
            .insert_component(
                orphan,
                AudioRange {
                    start_seconds: 1.0,
                    end_seconds: 0.5,
                },
            )
            .unwrap();
        assert!(extract_scene_audio(&scene, 2).is_err());
        assert_eq!(
            scene.remove_component::<AudioRange>(orphan).unwrap(),
            Some(AudioRange {
                start_seconds: 1.0,
                end_seconds: 0.5,
            })
        );
        assert_eq!(
            extract_scene_audio(&scene, 2)
                .unwrap()
                .sources
                .iter()
                .find(|source| source.owner == ranged)
                .unwrap()
                .range,
            Some(range)
        );
        // Authoring validation goes through the same extraction checks.
        scene
            .insert_component(
                legacy,
                AudioRange {
                    start_seconds: f32::NAN,
                    end_seconds: 1.0,
                },
            )
            .unwrap();
        let error = crate::validate_game_descriptors(&scene, 4).unwrap_err();
        assert!(error.to_string().contains("game.audio-range.v1"), "{error}");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers extraction, serde shape, validation and orphan rejection for five filter components"
    )]
    fn authored_filter_components_validate_extract_and_reject_orphans() {
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let source = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(source, audio_source(false)).unwrap();
        let low_pass = AudioLowPassFilter {
            cutoff_hz: 1_200.0,
            resonance: 2.0,
            ..AudioLowPassFilter::default()
        };
        let high_pass = AudioHighPassFilter {
            cutoff_hz: 200.0,
            resonance: 1.0,
        };
        let distortion = AudioDistortionFilter {
            distortion_level: 0.4,
        };
        let echo = AudioEchoFilter {
            delay_ms: 25.0,
            decay_ratio: 0.3,
            wet_mix: 0.6,
            dry_mix: 0.8,
        };
        let chorus = AudioChorusFilter {
            delay_ms: 12.0,
            rate_hz: 1.2,
            depth: 0.2,
            wet_mix: 0.4,
            dry_mix: 0.9,
            spread_degrees: 60.0,
            ..Default::default()
        };
        scene.insert_component(source, low_pass.clone()).unwrap();
        scene.insert_component(source, high_pass).unwrap();
        scene.insert_component(source, distortion).unwrap();
        scene.insert_component(source, echo).unwrap();
        scene.insert_component(source, chorus).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let filters = snapshot.sources[0].filters.clone();
        assert_eq!(filters.low_pass, Some(low_pass.settings()));
        assert_eq!(filters.high_pass, Some(high_pass.settings()));
        assert_eq!(filters.distortion, Some(distortion.settings()));
        assert_eq!(filters.echo, Some(echo.settings()));
        assert_eq!(filters.chorus, Some(chorus.settings()));
        let value = serde_json::to_value(chorus).unwrap();
        assert_eq!(value["delay_ms"], 12.0);
        assert_eq!(value["spread_degrees"], 60.0);
        let omitted_spread: AudioChorusFilter = serde_json::from_str(
            r#"{"delay_ms":12,"rate_hz":1.2,"depth":0.2,"wet_mix":0.4,"dry_mix":0.9}"#,
        )
        .unwrap();
        assert_eq!(omitted_spread.spread_degrees, 0.0);
        // Undeclared fields are rejected like for every other audio component.
        assert!(
            serde_json::from_str::<AudioLowPassFilter>(
                r#"{"cutoff_hz":1000,"resonance":1,"extra":true}"#
            )
            .is_err()
        );

        // Removing every filter component restores the legacy bypass exactly.
        scene
            .remove_component::<AudioLowPassFilter>(source)
            .unwrap();
        scene
            .remove_component::<AudioHighPassFilter>(source)
            .unwrap();
        scene
            .remove_component::<AudioDistortionFilter>(source)
            .unwrap();
        scene.remove_component::<AudioEchoFilter>(source).unwrap();
        scene.remove_component::<AudioChorusFilter>(source).unwrap();
        assert!(
            extract_scene_audio(&scene, 1).unwrap().sources[0]
                .filters
                .is_bypass()
        );

        // Invalid descriptors are rejected by both extraction and authoring
        // validation, not silently clamped or dropped.
        scene
            .insert_component(
                source,
                AudioLowPassFilter {
                    cutoff_hz: f32::NAN,
                    resonance: 1.0,
                    ..AudioLowPassFilter::default()
                },
            )
            .unwrap();
        let error = extract_scene_audio(&scene, 1).unwrap_err();
        assert!(
            error.to_string().contains("game.audio-lowpass.v1"),
            "{error}"
        );
        let error = crate::validate_game_descriptors(&scene, 4).unwrap_err();
        assert!(
            error.to_string().contains("game.audio-lowpass.v1"),
            "{error}"
        );
        scene
            .remove_component::<AudioLowPassFilter>(source)
            .unwrap();
        for bad in [
            AudioEchoFilter {
                delay_ms: 5_001.0,
                ..AudioEchoFilter::default()
            },
            AudioEchoFilter {
                decay_ratio: 0.995,
                ..AudioEchoFilter::default()
            },
            AudioEchoFilter {
                wet_mix: -0.1,
                ..AudioEchoFilter::default()
            },
        ] {
            scene.insert_component(source, bad).unwrap();
            assert!(extract_scene_audio(&scene, 1).is_err(), "{bad:?}");
            scene.remove_component::<AudioEchoFilter>(source).unwrap();
        }
        for bad in [
            AudioChorusFilter {
                delay_ms: 5.0,
                rate_hz: 0.5,
                depth: f32::INFINITY,
                ..AudioChorusFilter::default()
            },
            AudioChorusFilter {
                spread_degrees: 181.0,
                ..AudioChorusFilter::default()
            },
        ] {
            scene.insert_component(source, bad).unwrap();
            assert!(extract_scene_audio(&scene, 1).is_err(), "{bad:?}");
            scene.remove_component::<AudioChorusFilter>(source).unwrap();
        }
        for bad in [
            AudioDistortionFilter {
                distortion_level: 1.5,
            },
            AudioDistortionFilter {
                distortion_level: f32::NAN,
            },
        ] {
            scene.insert_component(source, bad).unwrap();
            assert!(extract_scene_audio(&scene, 1).is_err(), "{bad:?}");
            scene
                .remove_component::<AudioDistortionFilter>(source)
                .unwrap();
        }
        scene
            .insert_component(
                source,
                AudioHighPassFilter {
                    cutoff_hz: 5.0,
                    resonance: 1.0,
                },
            )
            .unwrap();
        let error = crate::validate_game_descriptors(&scene, 4).unwrap_err();
        assert!(
            error.to_string().contains("game.audio-highpass.v1"),
            "{error}"
        );
        scene
            .remove_component::<AudioHighPassFilter>(source)
            .unwrap();

        // An orphan filter without a same-owner AudioSource is rejected even
        // when the descriptor itself is valid or malformed.
        let orphan = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(orphan, echo).unwrap();
        let error = extract_scene_audio(&scene, 2).unwrap_err();
        assert!(error.to_string().contains("game.audio-echo.v1"), "{error}");
        let error = crate::validate_game_descriptors(&scene, 4).unwrap_err();
        assert!(error.to_string().contains("game.audio-echo.v1"), "{error}");
        scene
            .insert_component(
                orphan,
                AudioDistortionFilter {
                    distortion_level: 0.3,
                },
            )
            .unwrap();
        assert!(extract_scene_audio(&scene, 2).is_err());
        scene.remove_component::<AudioEchoFilter>(orphan).unwrap();
        scene
            .remove_component::<AudioDistortionFilter>(orphan)
            .unwrap();
        // Restoring a valid filter on the real source extracts it again.
        scene.insert_component(source, echo).unwrap();
        let extracted = extract_scene_audio(&scene, 2).unwrap();
        let source = extracted
            .sources
            .iter()
            .find(|snapshot| snapshot.owner == source)
            .unwrap();
        assert_eq!(source.filters.echo, Some(echo.settings()));
        assert!(source.filters.low_pass.is_none());
    }

    #[test]
    fn lowpass_curve_extracts_and_rejects_invalid_descriptors() {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let source = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(source, audio_source(true)).unwrap();
        let filter = AudioLowPassFilter {
            cutoff_hz: 1_000.0,
            resonance: 2.0,
            custom_cutoff_curve: vec![1.0, 0.6, 0.2],
        };
        scene.insert_component(source, filter.clone()).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let low_pass = snapshot.sources[0].filters.low_pass.as_ref().unwrap();
        assert_eq!(low_pass, &filter.settings());
        assert_eq!(low_pass.custom_cutoff_curve, vec![1.0, 0.6, 0.2]);
        assert_eq!(low_pass.applied_cutoff_hz, None);

        for bad in [
            AudioLowPassFilter {
                custom_cutoff_curve: vec![-0.01],
                ..filter.clone()
            },
            AudioLowPassFilter {
                custom_cutoff_curve: vec![1.01],
                ..filter.clone()
            },
            AudioLowPassFilter {
                custom_cutoff_curve: vec![f32::NAN],
                ..filter.clone()
            },
            AudioLowPassFilter {
                custom_cutoff_curve: vec![f32::INFINITY],
                ..filter.clone()
            },
            AudioLowPassFilter {
                custom_cutoff_curve: vec![0.5; AUDIO_LOWPASS_CUTOFF_CURVE_MAX_ANCHORS + 1],
                ..filter.clone()
            },
        ] {
            *scene
                .component_mut::<AudioLowPassFilter>(source)
                .unwrap()
                .unwrap() = bad;
            let error = extract_scene_audio(&scene, 1).unwrap_err();
            assert!(
                error.to_string().contains("game.audio-lowpass.v1"),
                "{error}"
            );
            assert!(crate::validate_game_descriptors(&scene, 4).is_err());
        }
    }

    #[test]
    fn reverb_filter_component_extracts_validates_and_rejects_orphans() {
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let source = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(source, audio_source(false)).unwrap();
        let reverb = AudioReverbFilter {
            preset: None,
            dry_level: 0.9,
            room: 0.6,
            room_hf: 0.2,
            decay_time: 1.2,
            decay_hf_ratio: 0.7,
            reflections_level: 0.35,
            reflections_delay: 0.02,
            reverb_level: 0.45,
            reverb_delay: 0.03,
            diffusion: 0.8,
            density: 75.0,
            hf_reference: 4_000.0,
            lf_reference: 200.0,
        };
        scene.insert_component(source, reverb).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let filters = snapshot.sources[0].filters.clone();
        assert_eq!(filters.reverb_filter, Some(reverb.settings()));
        assert!(!filters.is_bypass());

        // A default (dry) descriptor extracts to the absent-component bypass.
        scene
            .insert_component(source, AudioReverbFilter::default())
            .unwrap();
        let default_snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert!(default_snapshot.sources[0].filters.is_bypass());
        assert!(default_snapshot.sources[0].filters.reverb_filter.is_none());

        for bad in [
            AudioReverbFilter {
                decay_time: f32::NAN,
                ..reverb
            },
            AudioReverbFilter {
                room: 1.5,
                ..reverb
            },
            AudioReverbFilter {
                density: 101.0,
                ..reverb
            },
            AudioReverbFilter {
                hf_reference: 500.0,
                ..reverb
            },
        ] {
            scene.insert_component(source, bad).unwrap();
            let error = extract_scene_audio(&scene, 1).unwrap_err();
            assert!(
                error.to_string().contains("game.audio-reverb-filter.v1"),
                "{error}"
            );
            let error = crate::validate_game_descriptors(&scene, 4).unwrap_err();
            assert!(
                error.to_string().contains("game.audio-reverb-filter.v1"),
                "{error}"
            );
        }

        // An orphan reverb filter without a same-owner AudioSource is rejected.
        scene.insert_component(source, reverb).unwrap();
        let orphan = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(orphan, reverb).unwrap();
        let error = extract_scene_audio(&scene, 2).unwrap_err();
        assert!(
            error.to_string().contains("game.audio-reverb-filter.v1"),
            "{error}"
        );
        let error = crate::validate_game_descriptors(&scene, 4).unwrap_err();
        assert!(
            error.to_string().contains("game.audio-reverb-filter.v1"),
            "{error}"
        );
        scene.remove_component::<AudioReverbFilter>(orphan).unwrap();
        assert!(extract_scene_audio(&scene, 2).is_ok());

        // Removing the component restores the legacy full bypass.
        scene.remove_component::<AudioReverbFilter>(source).unwrap();
        assert!(
            extract_scene_audio(&scene, 1).unwrap().sources[0]
                .filters
                .is_bypass()
        );
    }

    #[test]
    fn reverb_filter_preset_extracts_effective_settings_and_ignores_invalid_raw() {
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let source = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(source, audio_source(false)).unwrap();

        let cave = AudioReverbFilter::from_preset(AudioReverbPreset::Cave);
        let cave_settings = cave.settings();
        // Deliberately misleading/out-of-range raw fields: the preset row is
        // the only source of truth for validation and extraction.
        let misleading = AudioReverbFilter {
            dry_level: 5.0,
            room: -2.0,
            decay_time: 0.0,
            reflections_level: 9.0,
            reverb_level: 0.0,
            ..cave
        };
        assert_eq!(misleading.preset, Some(AudioReverbPreset::Cave));
        assert!(misleading.valid());
        scene.insert_component(source, misleading).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(
            snapshot.sources[0].filters.reverb_filter,
            Some(cave_settings)
        );
        assert!(!snapshot.sources[0].filters.is_bypass());
        crate::validate_game_descriptors(&scene, 4).unwrap();

        // Switching the preset changes the extracted effective settings.
        let padded = AudioReverbFilter::from_preset(AudioReverbPreset::PaddedCell);
        scene.insert_component(source, padded).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(
            snapshot.sources[0].filters.reverb_filter,
            Some(padded.settings())
        );
        assert!(!snapshot.sources[0].filters.is_bypass());

        // Preset `default` is the legacy dry bypass and extracts as absent.
        scene
            .insert_component(
                source,
                AudioReverbFilter::from_preset(AudioReverbPreset::Default),
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert!(snapshot.sources[0].filters.is_bypass());
        assert!(snapshot.sources[0].filters.reverb_filter.is_none());

        // The resolved raw descriptor (preset cleared) extracts identically.
        let resolved_raw = AudioReverbFilter::from_preset(AudioReverbPreset::Cave).effective();
        assert_eq!(resolved_raw.preset, None);
        assert_eq!(resolved_raw.settings(), cave_settings);
        scene.insert_component(source, resolved_raw).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(
            snapshot.sources[0].filters.reverb_filter,
            Some(cave_settings)
        );

        // Without a preset, an invalid raw field is still rejected.
        let invalid_raw = AudioReverbFilter {
            preset: None,
            decay_time: 0.0,
            ..resolved_raw
        };
        assert!(!invalid_raw.valid());
        scene.insert_component(source, invalid_raw).unwrap();
        let error = extract_scene_audio(&scene, 1).unwrap_err();
        assert!(
            error.to_string().contains("game.audio-reverb-filter.v1"),
            "{error}"
        );
        assert!(crate::validate_game_descriptors(&scene, 4).is_err());
    }

    #[test]
    fn audio_source_parity_fields_defaults_validate_and_rolloff_formulas_match() {
        let legacy: AudioSource = serde_json::from_str(
            r#"{"asset":"a","bus":0,"gain":1.0,"looping":false,"spatial":true,"near":1.0,"far":10.0}"#,
        )
        .unwrap();
        assert_eq!(legacy.pitch, 1.0);
        assert!(!legacy.mute);
        assert_eq!(legacy.rolloff_mode, AudioRolloffMode::Legacy);
        assert_eq!(legacy.priority, 128);
        assert!(!legacy.bypass);
        assert!(legacy.valid());
        assert_eq!(
            serde_json::from_str::<AudioRolloffMode>(r#""windowed""#).unwrap(),
            AudioRolloffMode::Legacy
        );
        for (name, mode) in [
            ("legacy", AudioRolloffMode::Legacy),
            ("linear", AudioRolloffMode::Linear),
            ("logarithmic", AudioRolloffMode::Logarithmic),
            ("custom", AudioRolloffMode::Custom),
        ] {
            let json = format!(r#""{name}""#);
            assert_eq!(
                serde_json::from_str::<AudioRolloffMode>(&json).unwrap(),
                mode
            );
        }
        assert!(serde_json::from_str::<AudioRolloffMode>(r#""custom""#).is_ok());
        assert_eq!(AudioRolloffMode::default(), AudioRolloffMode::Legacy);
        assert_eq!(AudioSource::default().pitch, 1.0);
        assert_eq!(AudioSource::default().priority, 128);
        assert_eq!(
            AudioSource::default().rolloff_mode,
            AudioRolloffMode::Legacy
        );

        let mut source = legacy.clone();
        for pitch in [0.01, 0.25, 1.0, 3.0] {
            source.pitch = pitch;
            assert!(source.valid(), "pitch {pitch}");
        }
        for pitch in [0.0, 0.009, 3.001, f32::NAN, f32::INFINITY] {
            source.pitch = pitch;
            assert!(!source.valid(), "pitch {pitch}");
        }
        source.pitch = 1.0;
        for priority in [0, 128, 256] {
            source.priority = priority;
            assert!(source.valid(), "priority {priority}");
        }
        source.priority = 257;
        assert!(!source.valid());
        // Serde rejects unknown fields and wrong types for the new fields.
        assert!(
            serde_json::from_str::<AudioSource>(r#"{"asset":"a","rolloff_mode":"bogus"}"#).is_err()
        );
        assert!(serde_json::from_str::<AudioSource>(r#"{"asset":"a","pitch":"fast"}"#).is_err());

        let (near, far) = (8.0_f32, 20.0_f32);
        for (distance, linear) in [
            (4.0, 1.0),
            (8.0, 1.0),
            (16.0, 4.0 / 12.0),
            (20.0, 0.0),
            (25.0, 0.0),
        ] {
            assert!(
                (AudioRolloffMode::Linear.attenuation(distance, near, far) - linear).abs() < 1e-12
            );
            assert_eq!(
                AudioRolloffMode::Legacy
                    .attenuation(distance, near, far)
                    .to_bits(),
                AudioRolloffMode::Linear
                    .attenuation(distance, near, far)
                    .to_bits()
            );
        }
        for (distance, logarithmic) in [
            (0.0, 1.0),
            (4.0, 1.0),
            (16.0, 0.5),
            (25.0, 0.32),
            (80.0, 0.1),
        ] {
            assert!(
                (AudioRolloffMode::Logarithmic.attenuation(distance, near, far) - logarithmic)
                    .abs()
                    < 1e-12
            );
        }
        assert_eq!(
            AudioRolloffMode::Logarithmic.attenuation(1.0, 0.0, 20.0),
            0.0
        );
        assert_eq!(
            AudioRolloffMode::Logarithmic.attenuation(0.0, 0.0, 20.0),
            1.0
        );
        assert_eq!(
            AudioRolloffMode::Linear.attenuation(f64::NAN, near, far),
            0.0
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers pan/blend/doppler serde defaults, bounds, weight semantics and extraction gating"
    )]
    fn audio_source_pan_blend_doppler_defaults_validate_and_extract() {
        let legacy: AudioSource = serde_json::from_str(
            r#"{"asset":"a","bus":0,"gain":1.0,"looping":false,"spatial":true,"near":1.0,"far":10.0}"#,
        )
        .unwrap();
        assert_eq!(legacy.pan_stereo, 0.0);
        assert_eq!(legacy.spatial_blend, None);
        assert_eq!(legacy.doppler_level, 1.0);
        assert_eq!(legacy.spatial_weight(), 1.0);
        assert!(legacy.valid());
        let defaults = AudioSource::default();
        assert_eq!(defaults.pan_stereo, 0.0);
        assert_eq!(defaults.spatial_blend, None);
        assert_eq!(defaults.doppler_level, 1.0);
        assert_eq!(defaults.spatial_weight(), 1.0);
        let default_json = serde_json::to_value(&defaults).unwrap();
        assert_eq!(default_json["pan_stereo"], serde_json::json!(0.0));
        assert_eq!(default_json["doppler_level"], serde_json::json!(1.0));
        assert!(default_json.get("spatial_blend").is_none());

        let mut source = legacy.clone();
        for pan in [-1.0, -0.25, 0.0, 0.5, 1.0] {
            source.pan_stereo = pan;
            assert!(source.valid(), "pan {pan}");
        }
        for pan in [-1.001, 1.001, f32::NAN, f32::INFINITY] {
            source.pan_stereo = pan;
            assert!(!source.valid(), "pan {pan}");
        }
        source.pan_stereo = 0.0;
        for blend in [None, Some(0.0), Some(0.25), Some(1.0)] {
            source.spatial_blend = blend;
            assert!(source.valid(), "blend {blend:?}");
        }
        for blend in [
            Some(-0.001),
            Some(1.001),
            Some(f32::NAN),
            Some(f32::INFINITY),
        ] {
            source.spatial_blend = blend;
            assert!(!source.valid(), "blend {blend:?}");
        }
        source.spatial_blend = None;
        for level in [0.0, 0.5, 1.0] {
            source.doppler_level = level;
            assert!(source.valid(), "doppler {level}");
        }
        for level in [-0.001, 1.001, f32::NAN, f32::INFINITY] {
            source.doppler_level = level;
            assert!(!source.valid(), "doppler {level}");
        }
        source.doppler_level = 1.0;

        // `spatial` stays the legacy master gate; `Some(0)` is 2D-equivalent
        // and `Some(1)` is the legacy full-3D weight.
        let mut weighted = audio_source(true);
        assert_eq!(weighted.spatial_weight(), 1.0);
        weighted.spatial_blend = Some(0.25);
        assert_eq!(weighted.spatial_weight(), 0.25);
        weighted.spatial = false;
        assert_eq!(weighted.spatial_weight(), 0.0);
        weighted.spatial = true;
        weighted.spatial_blend = Some(0.0);
        assert_eq!(weighted.spatial_weight(), 0.0);
        weighted.spatial_blend = Some(1.0);
        assert_eq!(weighted.spatial_weight(), 1.0);
        weighted.spatial = false;
        weighted.spatial_blend = None;
        assert_eq!(weighted.spatial_weight(), 0.0);

        // Serde rejects wrong types for the new fields.
        assert!(
            serde_json::from_str::<AudioSource>(r#"{"asset":"a","pan_stereo":"left"}"#).is_err()
        );
        assert!(
            serde_json::from_str::<AudioSource>(r#"{"asset":"a","spatial_blend":"full"}"#).is_err()
        );
        assert!(
            serde_json::from_str::<AudioSource>(r#"{"asset":"a","doppler_level":"fast"}"#).is_err()
        );

        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, 2.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let mut descriptor = audio_source(true);
        descriptor.pan_stereo = -0.5;
        descriptor.spatial_blend = Some(0.4);
        descriptor.doppler_level = 0.5;
        let json = serde_json::to_string(&descriptor).unwrap();
        assert!(json.contains(r#""pan_stereo":-0.5"#), "{json}");
        assert!(json.contains(r#""spatial_blend":0.4"#), "{json}");
        assert!(json.contains(r#""doppler_level":0.5"#), "{json}");
        assert_eq!(
            serde_json::from_str::<AudioSource>(&json).unwrap(),
            descriptor
        );
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.sources[0].descriptor, descriptor);
        assert_eq!(snapshot.sources[0].descriptor.pan_stereo, -0.5);
        assert_eq!(snapshot.sources[0].descriptor.spatial_blend, Some(0.4));
        assert_eq!(snapshot.sources[0].descriptor.doppler_level, 0.5);
        // Behind-the-listener geometry derives an extended pinna cue.
        assert!(snapshot.sources[0].pinna_cutoff_hz.is_some());
        assert!(snapshot.sources[0].pinna_notch_depth > 0.0);
        // `spatial_blend: Some(0.0)` is the 2D-equivalent route: no pinna
        // geometry is extracted for it.
        descriptor.spatial_blend = Some(0.0);
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.sources[0].pinna_cutoff_hz, None);
        assert_eq!(snapshot.sources[0].pinna_notch_depth, 0.0);
        // Legacy `None` keeps the geometry-derived cue and the 3D extraction.
        descriptor.spatial_blend = None;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        assert!(
            extract_scene_audio(&scene, 1).unwrap().sources[0]
                .pinna_cutoff_hz
                .is_some()
        );

        // Invalid authored values fail shared validation/extraction.
        for (pan, blend, level) in [
            (f32::NAN, None, 1.0),
            (1.5, None, 1.0),
            (0.0, Some(1.5), 1.0),
            (0.0, None, -0.1),
            (0.0, None, f32::NAN),
        ] {
            let mut bad = descriptor.clone();
            bad.pan_stereo = pan;
            bad.spatial_blend = blend;
            bad.doppler_level = level;
            scene.insert_component(owner, bad).unwrap();
            assert!(
                extract_scene_audio(&scene, 1).is_err(),
                "pan {pan} blend {blend:?} level {level}"
            );
        }
        scene.insert_component(owner, descriptor).unwrap();
        assert!(extract_scene_audio(&scene, 1).is_ok());
    }

    #[test]
    fn audio_source_spread_defaults_validates_serializes_and_extracts() {
        let legacy: AudioSource = serde_json::from_str(
            r#"{"asset":"a","bus":0,"gain":1.0,"looping":false,"spatial":true,"near":1.0,"far":10.0}"#,
        )
        .unwrap();
        assert_eq!(legacy.spread, 0.0);
        assert!(legacy.valid());
        assert_eq!(AudioSource::default().spread, 0.0);
        let default_json = serde_json::to_value(AudioSource::default()).unwrap();
        assert_eq!(default_json["spread"], serde_json::json!(0.0));
        assert_eq!(AUDIO_SOURCE_SPREAD_MIN, 0.0);
        assert_eq!(AUDIO_SOURCE_SPREAD_MAX, 360.0);

        let mut source = legacy.clone();
        for spread in [0.0, 45.0, 180.0, 360.0] {
            source.spread = spread;
            assert!(source.valid(), "spread {spread}");
        }
        for spread in [-0.001, 360.001, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            source.spread = spread;
            assert!(!source.valid(), "spread {spread}");
        }
        source.spread = 180.0;
        assert!(serde_json::from_str::<AudioSource>(r#"{"asset":"a","spread":"wide"}"#).is_err());
        let json = serde_json::to_string(&source).unwrap();
        assert!(json.contains(r#""spread":180.0"#), "{json}");
        assert_eq!(
            serde_json::from_str::<AudioSource>(&json).unwrap().spread,
            180.0
        );

        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, 2.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let mut descriptor = audio_source(true);
        descriptor.spread = 270.0;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.sources[0].descriptor.spread, 270.0);
        assert_eq!(snapshot.sources[0].descriptor, descriptor);
        let encoded = serde_json::to_string(&snapshot.sources[0].descriptor).unwrap();
        assert!(encoded.contains(r#""spread":270.0"#), "{encoded}");
        for bad in [-1.0, 360.5, f32::NAN, f32::INFINITY] {
            descriptor.spread = bad;
            scene.insert_component(owner, descriptor.clone()).unwrap();
            assert!(extract_scene_audio(&scene, 1).is_err(), "spread {bad}");
        }
        descriptor.spread = 0.0;
        scene.insert_component(owner, descriptor).unwrap();
        assert!(extract_scene_audio(&scene, 1).is_ok());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers listener volume/pause extraction and chorus extension defaults, bounds and conversion"
    )]
    fn audio_listener_volume_pause_and_chorus_extensions_extract_and_validate() {
        let legacy_listener: AudioListener = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy_listener.volume, 1.0);
        assert!(!legacy_listener.pause);
        assert!(legacy_listener.valid());
        for volume in [0.0, 0.25, 1.0] {
            let listener = AudioListener {
                volume,
                pause: true,
                ..AudioListener::default()
            };
            assert!(listener.valid());
        }
        for volume in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
            let listener = AudioListener {
                volume,
                ..AudioListener::default()
            };
            assert!(!listener.valid(), "volume {volume}");
        }

        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        let source = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                listener,
                AudioListener {
                    volume: 0.4,
                    pause: true,
                    ..AudioListener::default()
                },
            )
            .unwrap();
        let mut descriptor = audio_source(false);
        descriptor.pitch = 2.0;
        descriptor.mute = true;
        descriptor.rolloff_mode = AudioRolloffMode::Logarithmic;
        descriptor.priority = 12;
        descriptor.bypass = true;
        scene.insert_component(source, descriptor).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let listener_snapshot = snapshot.listener.unwrap();
        assert_eq!(listener_snapshot.volume, 0.4);
        assert!(listener_snapshot.pause);
        assert!(listener_snapshot.valid());
        let source_snapshot = &snapshot.sources[0];
        assert_eq!(source_snapshot.descriptor.pitch, 2.0);
        assert!(source_snapshot.descriptor.mute);
        assert_eq!(
            source_snapshot.descriptor.rolloff_mode,
            AudioRolloffMode::Logarithmic
        );
        assert_eq!(source_snapshot.descriptor.priority, 12);
        assert!(source_snapshot.descriptor.bypass);
        let mut invalid_snapshot = listener_snapshot;
        invalid_snapshot.volume = 1.5;
        assert!(!invalid_snapshot.valid());
        scene
            .insert_component(
                listener,
                AudioListener {
                    volume: 1.5,
                    ..AudioListener::default()
                },
            )
            .unwrap();
        assert!(extract_scene_audio(&scene, 1).is_err());
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        for pitch in [0.0, 3.5, f32::NAN] {
            let mut bad = source_snapshot.descriptor.clone();
            bad.pitch = pitch;
            scene.insert_component(source, bad).unwrap();
            assert!(extract_scene_audio(&scene, 1).is_err(), "pitch {pitch}");
        }
        let mut bad_priority = source_snapshot.descriptor.clone();
        bad_priority.priority = 257;
        scene.insert_component(source, bad_priority).unwrap();
        assert!(extract_scene_audio(&scene, 1).is_err());
        scene
            .insert_component(source, source_snapshot.descriptor.clone())
            .unwrap();

        let legacy_chorus: AudioChorusFilter = serde_json::from_str(
            r#"{"delay_ms":40,"rate_hz":0.8,"depth":0.03,"wet_mix":0.5,"dry_mix":0.5}"#,
        )
        .unwrap();
        assert_eq!(legacy_chorus.feedback, 0.0);
        assert_eq!(legacy_chorus.wet_mix_2, 0.0);
        assert_eq!(legacy_chorus.wet_mix_3, 0.0);
        assert!(legacy_chorus.valid());
        let chorus = AudioChorusFilter {
            feedback: 0.95,
            wet_mix_2: 0.4,
            wet_mix_3: 1.0,
            ..legacy_chorus
        };
        assert!(chorus.valid());
        let settings = chorus.settings();
        assert_eq!(settings.feedback, 0.95);
        assert_eq!(settings.wet_mix_2, 0.4);
        assert_eq!(settings.wet_mix_3, 1.0);
        for bad in [
            AudioChorusFilter {
                feedback: -0.01,
                ..chorus
            },
            AudioChorusFilter {
                feedback: 0.96,
                ..chorus
            },
            AudioChorusFilter {
                feedback: f32::NAN,
                ..chorus
            },
            AudioChorusFilter {
                wet_mix_2: 1.01,
                ..chorus
            },
            AudioChorusFilter {
                wet_mix_3: -0.1,
                ..chorus
            },
            AudioChorusFilter {
                wet_mix_3: f32::INFINITY,
                ..chorus
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
        }
        let echo = AudioEchoFilter {
            delay_ms: 5000.0,
            ..AudioEchoFilter::default()
        };
        assert!(echo.valid());
        assert!(
            !AudioEchoFilter {
                delay_ms: 5000.1,
                ..echo
            }
            .valid()
        );
    }

    fn localized_audio_table() -> LocalizationAssetTable {
        fn entry(key: &str, pairs: &[(&str, &str)]) -> LocalizationAssetEntry {
            LocalizationAssetEntry {
                key: key.into(),
                translations: pairs
                    .iter()
                    .map(|(locale, asset)| ((*locale).into(), (*asset).into()))
                    .collect(),
            }
        }
        LocalizationAssetTable {
            default_locale: "en".into(),
            fallback_locale: Some("fr".into()),
            locales: vec!["en".into(), "fr".into(), "de".into(), "ja".into()],
            entries: vec![
                entry(
                    "hero",
                    &[
                        ("en", "audio/hero-en.wav"),
                        ("fr", "audio/hero-fr.wav"),
                        ("de", "audio/hero-de.wav"),
                    ],
                ),
                entry(
                    "both",
                    &[("en", "audio/both-en.wav"), ("fr", "audio/both-fr.wav")],
                ),
                entry("default_only", &[("en", "audio/default-only.wav")]),
                entry("fallback_only", &[("fr", "audio/fallback-only.wav")]),
                entry("ja_only", &[("ja", "audio/ja-only.wav")]),
            ],
        }
    }

    fn localized_source(scene: &mut SceneGraph, key: &str) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut source = audio_source(false);
        source.asset = format!("audio/authored-{key}.wav");
        scene.insert_component(owner, source).unwrap();
        scene
            .insert_component(owner, AudioLocalizedClip { key: key.into() })
            .unwrap();
        owner
    }

    fn snapshot_asset(snapshot: &SceneAudioSnapshot, owner: NodeId) -> String {
        snapshot
            .sources
            .iter()
            .find(|source| source.owner == owner)
            .unwrap()
            .descriptor
            .asset
            .clone()
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scene covers asset-table fallback, locale switches, missing keys and authored preservation"
    )]
    fn audio_localized_clip_resolves_snapshot_asset_through_locale_chain() {
        let mut scene = SceneGraph::new(24);
        let hero = localized_source(&mut scene, "hero");
        let both = localized_source(&mut scene, "both");
        let default_only = localized_source(&mut scene, "default_only");
        let fallback_only = localized_source(&mut scene, "fallback_only");
        let ja_only = localized_source(&mut scene, "ja_only");
        let missing = localized_source(&mut scene, "missing");
        let authored = scene
            .component::<AudioSource>(hero)
            .unwrap()
            .unwrap()
            .clone();
        assert_eq!(authored.asset, "audio/authored-hero.wav");

        let legacy = extract_scene_audio(&scene, 8).unwrap();
        for (owner, key) in [
            (hero, "hero"),
            (both, "both"),
            (default_only, "default_only"),
            (fallback_only, "fallback_only"),
            (ja_only, "ja_only"),
            (missing, "missing"),
        ] {
            assert_eq!(
                snapshot_asset(&legacy, owner),
                format!("audio/authored-{key}.wav")
            );
        }

        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(table_owner, localized_audio_table())
            .unwrap();
        let english = extract_scene_audio(&scene, 8).unwrap();
        for (owner, expected) in [
            (hero, "audio/hero-en.wav"),
            (both, "audio/both-en.wav"),
            (default_only, "audio/default-only.wav"),
            (fallback_only, "audio/fallback-only.wav"),
            (ja_only, "audio/authored-ja_only.wav"),
            (missing, "audio/authored-missing.wav"),
        ] {
            assert_eq!(snapshot_asset(&english, owner), expected);
        }

        // Only the snapshot copy changes; the authored descriptor, localized
        // key and all non-asset fields stay untouched.
        let snapshot_descriptor = &english
            .sources
            .iter()
            .find(|source| source.owner == hero)
            .unwrap()
            .descriptor;
        assert_eq!(snapshot_descriptor.asset, "audio/hero-en.wav");
        assert_eq!(snapshot_descriptor.gain, authored.gain);
        assert_eq!(snapshot_descriptor.bus, authored.bus);
        assert_eq!(
            scene.component::<AudioSource>(hero).unwrap().unwrap(),
            &authored
        );
        assert_eq!(
            scene
                .component::<AudioLocalizedClip>(hero)
                .unwrap()
                .unwrap()
                .key,
            "hero"
        );
        // Host import recipes consume the resolved snapshot asset.
        let recipes = english.import_recipes().unwrap();
        assert!(recipes.contains_key(&voxy_assets::AssetId("audio/hero-en.wav".into())));
        assert!(!recipes.contains_key(&voxy_assets::AssetId("audio/authored-hero.wav".into())));

        // Inactive sources are still resolved (they can resume without a rebuild).
        scene.set_active(hero, false).unwrap();
        let hidden = extract_scene_audio(&scene, 8).unwrap();
        assert!(
            !hidden
                .sources
                .iter()
                .find(|s| s.owner == hero)
                .unwrap()
                .active
        );
        assert_eq!(snapshot_asset(&hidden, hero), "audio/hero-en.wav");
        scene.set_active(hero, true).unwrap();

        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "de".into(),
                    fallback_locales: Vec::new(),
                    ..Default::default()
                },
            )
            .unwrap();
        let german = extract_scene_audio(&scene, 8).unwrap();
        for (owner, expected) in [
            (hero, "audio/hero-de.wav"),
            (both, "audio/both-fr.wav"),
            (default_only, "audio/default-only.wav"),
            (fallback_only, "audio/fallback-only.wav"),
            (ja_only, "audio/authored-ja_only.wav"),
            (missing, "audio/authored-missing.wav"),
        ] {
            assert_eq!(snapshot_asset(&german, owner), expected, "de");
        }

        // Pseudo-localization is a display-text transform only: audio clip
        // asset keys stay exact, and switch_scene_locale preserves the flag.
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .pseudo = true;
        assert_eq!(extract_scene_audio(&scene, 8).unwrap(), german);

        switch_scene_locale(&mut scene, "ja").unwrap();
        assert!(
            scene
                .active_components::<LocalizationLocale>()
                .next()
                .unwrap()
                .1
                .pseudo
        );
        let japanese = extract_scene_audio(&scene, 8).unwrap();
        for (owner, expected) in [
            (hero, "audio/hero-fr.wav"),
            (both, "audio/both-fr.wav"),
            (default_only, "audio/default-only.wav"),
            (fallback_only, "audio/fallback-only.wav"),
            (ja_only, "audio/ja-only.wav"),
            (missing, "audio/authored-missing.wav"),
        ] {
            assert_eq!(snapshot_asset(&japanese, owner), expected, "ja");
        }

        switch_scene_locale(&mut scene, "fr").unwrap();
        let french = extract_scene_audio(&scene, 8).unwrap();
        assert_eq!(snapshot_asset(&french, hero), "audio/hero-fr.wav");
        assert_eq!(snapshot_asset(&french, both), "audio/both-fr.wav");
        assert_eq!(
            snapshot_asset(&french, ja_only),
            "audio/authored-ja_only.wav"
        );

        switch_scene_locale(&mut scene, "en").unwrap();
        let back = extract_scene_audio(&scene, 8).unwrap();
        assert_eq!(snapshot_asset(&back, hero), "audio/hero-en.wav");
        assert_eq!(snapshot_asset(&back, both), "audio/both-en.wav");
        assert_eq!(back, english, "locale switch refresh is deterministic");

        // An inactive locale selection falls back to the table default.
        scene.set_active(locale_owner, false).unwrap();
        assert_eq!(extract_scene_audio(&scene, 8).unwrap(), english);

        // An inactive asset table never participates in lookup.
        scene.set_active(table_owner, false).unwrap();
        assert_eq!(extract_scene_audio(&scene, 8).unwrap(), legacy);
        scene.set_active(table_owner, true).unwrap();

        // A missing translation restores the authored asset even though the
        // owner still carries a valid localized key.
        scene
            .component_mut::<LocalizationAssetTable>(table_owner)
            .unwrap()
            .unwrap()
            .entries
            .retain(|entry| entry.key != "hero");
        let no_hero = extract_scene_audio(&scene, 8).unwrap();
        assert_eq!(snapshot_asset(&no_hero, hero), "audio/authored-hero.wav");
        assert_eq!(snapshot_asset(&no_hero, both), "audio/both-en.wav");
        assert_eq!(
            scene.component::<AudioSource>(hero).unwrap().unwrap(),
            &authored
        );
    }

    #[test]
    fn audio_localized_clip_uses_selector_fallback_locales_before_legacy_fallback() {
        let mut scene = SceneGraph::new(16);
        let mut table = localized_audio_table();
        table.locales.push("ru".into());
        for item in &mut table.entries {
            match item.key.as_str() {
                "both" => {
                    item.translations
                        .insert("ja".into(), "audio/both-ja.wav".into());
                    item.translations
                        .insert("ru".into(), "audio/both-ru.wav".into());
                }
                "fallback_only" => {
                    item.translations
                        .insert("ru".into(), "audio/fallback-only-ru.wav".into());
                }
                _ => {}
            }
        }
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(table_owner, table).unwrap();
        let hero = localized_source(&mut scene, "hero");
        let both = localized_source(&mut scene, "both");
        let default_only = localized_source(&mut scene, "default_only");
        let fallback_only = localized_source(&mut scene, "fallback_only");
        let ja_only = localized_source(&mut scene, "ja_only");

        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "de".into(),
                    fallback_locales: vec!["ru".into()],
                    ..Default::default()
                },
            )
            .unwrap();
        let russian_fallback = extract_scene_audio(&scene, 8).unwrap();
        for (owner, expected) in [
            (hero, "audio/hero-de.wav"),
            (both, "audio/both-ru.wav"),
            (default_only, "audio/default-only.wav"),
            (fallback_only, "audio/fallback-only-ru.wav"),
            (ja_only, "audio/authored-ja_only.wav"),
        ] {
            assert_eq!(snapshot_asset(&russian_fallback, owner), expected);
        }

        // A missing (but valid) fallback tag is skipped without failing lookup.
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .fallback_locales = vec!["es".into(), "ru".into()];
        let missing_first = extract_scene_audio(&scene, 8).unwrap();
        assert_eq!(snapshot_asset(&missing_first, both), "audio/both-ru.wav");
        assert_eq!(
            snapshot_asset(&missing_first, fallback_only),
            "audio/fallback-only-ru.wav"
        );

        // Fallback order: Japanese wins for "both" when placed before Russian.
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .fallback_locales = vec!["ja".into(), "ru".into()];
        let japanese_first = extract_scene_audio(&scene, 8).unwrap();
        assert_eq!(snapshot_asset(&japanese_first, both), "audio/both-ja.wav");
        assert_eq!(
            snapshot_asset(&japanese_first, ja_only),
            "audio/ja-only.wav"
        );
        assert_eq!(
            snapshot_asset(&japanese_first, fallback_only),
            "audio/fallback-only-ru.wav"
        );

        // Without a matching selector fallback, legacy fallback still resolves.
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .fallback_locales = vec!["es".into()];
        let legacy = extract_scene_audio(&scene, 8).unwrap();
        assert_eq!(snapshot_asset(&legacy, both), "audio/both-fr.wav");
        assert_eq!(
            snapshot_asset(&legacy, fallback_only),
            "audio/fallback-only.wav"
        );
        assert_eq!(
            snapshot_asset(&legacy, ja_only),
            "audio/authored-ja_only.wav"
        );
    }

    #[test]
    fn audio_localized_clip_validation_covers_orphans_inactive_owners_and_keys() {
        let mut scene = SceneGraph::new(8);
        let orphan = scene.spawn(None, Transform::default()).unwrap();
        scene.set_active(orphan, false).unwrap();
        scene
            .insert_component(orphan, AudioLocalizedClip { key: "hero".into() })
            .unwrap();
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(
            error.contains(
                "game.audio-localized-clip.v1 requires a same-owner game.audio-source.v1"
            ),
            "{error}"
        );
        assert!(validate_localization_metadata(&scene).is_err());
        scene
            .remove_component::<AudioLocalizedClip>(orphan)
            .unwrap()
            .unwrap();
        assert!(extract_scene_audio(&scene, 4).is_ok());

        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, audio_source(false)).unwrap();
        scene
            .insert_component(owner, AudioLocalizedClip { key: "hero".into() })
            .unwrap();
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(table_owner, localized_audio_table())
            .unwrap();
        assert!(extract_scene_audio(&scene, 4).is_ok());

        // A conflicting active asset table is rejected by audio extraction too.
        let second = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(second, localized_audio_table())
            .unwrap();
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(
            error.contains("multiple active game.localization-asset-table.v1"),
            "{error}"
        );
        scene.set_active(second, false).unwrap();

        // Inactive owners are still validated and still resolve.
        scene.set_active(owner, false).unwrap();
        let hidden = extract_scene_audio(&scene, 4).unwrap();
        assert_eq!(hidden.sources[0].descriptor.asset, "audio/hero-en.wav");
        assert!(!hidden.sources[0].active);

        for bad in [
            String::new(),
            "  ".into(),
            "bad\nkey".into(),
            "k".repeat(crate::localization::MAX_LOCALIZATION_KEY_BYTES + 1),
        ] {
            scene
                .component_mut::<AudioLocalizedClip>(owner)
                .unwrap()
                .unwrap()
                .key = bad;
            let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
            assert!(
                error.contains("invalid game.audio-localized-clip.v1 descriptor"),
                "{error}"
            );
            assert!(validate_localization_metadata(&scene).is_err());
        }
        scene
            .component_mut::<AudioLocalizedClip>(owner)
            .unwrap()
            .unwrap()
            .key = "hero".into();
        assert!(extract_scene_audio(&scene, 4).is_ok());
    }

    fn sequential_container(assets: &[&str], start_index: u16) -> AudioRandomContainerElement {
        AudioRandomContainerElement {
            assets: assets.iter().map(|asset| (*asset).into()).collect(),
            playback_mode: AudioRandomPlaybackMode::Sequential,
            avoid_repeating: false,
            start_index,
            seed: 0,
        }
    }

    #[test]
    fn random_container_extracts_variants_and_plans_every_import_recipe() {
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut source = audio_source(false);
        source.asset = "authored".into();
        source.import_settings = Some("audio.settings".into());
        scene.insert_component(owner, source).unwrap();
        let container = AudioRandomContainerElement {
            assets: vec!["clip-a".into(), "clip-b".into(), "clip-c".into()],
            playback_mode: AudioRandomPlaybackMode::Sequential,
            avoid_repeating: true,
            start_index: 1,
            seed: 7,
        };
        scene.insert_component(owner, container.clone()).unwrap();
        let legacy = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(legacy, audio_source(false)).unwrap();
        let snapshot = extract_scene_audio(&scene, 4).unwrap();
        let container_source = snapshot
            .sources
            .iter()
            .find(|source| source.owner == owner)
            .unwrap();
        assert_eq!(container_source.descriptor.asset, "authored");
        assert_eq!(container_source.playback_assets, container.assets);
        assert_eq!(container_source.random_container.as_ref(), Some(&container));
        let legacy_source = snapshot
            .sources
            .iter()
            .find(|source| source.owner == legacy)
            .unwrap();
        assert_eq!(legacy_source.playback_assets, vec!["sound".to_owned()]);
        assert_eq!(legacy_source.random_container, None);

        let recipes = snapshot.import_recipes().unwrap();
        assert_eq!(
            recipes.keys().map(|id| id.0.as_str()).collect::<Vec<_>>(),
            ["clip-a", "clip-b", "clip-c", "sound"]
        );
        for key in ["clip-a", "clip-b", "clip-c"] {
            assert_eq!(
                recipes[&voxy_assets::AssetId(key.into())].as_deref(),
                Some("audio.settings")
            );
        }
        assert_eq!(recipes[&voxy_assets::AssetId("sound".into())], None);

        // Removing the container returns the source to legacy single-asset
        // planning: the authored (not a variant) asset is loaded again.
        scene
            .remove_component::<AudioRandomContainerElement>(owner)
            .unwrap();
        let legacy_snapshot = extract_scene_audio(&scene, 4).unwrap();
        let reverted = legacy_snapshot
            .sources
            .iter()
            .find(|source| source.owner == owner)
            .unwrap();
        assert_eq!(reverted.playback_assets, vec!["authored".to_owned()]);
        assert_eq!(reverted.random_container, None);
        assert_eq!(reverted.descriptor.asset, "authored");
        assert_eq!(legacy_snapshot.import_recipes().unwrap().len(), 2);
    }

    #[test]
    fn random_container_validation_rejects_orphans_malformed_and_conflicting_recipes() {
        let mut scene = SceneGraph::new(8);
        let orphan = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(orphan, sequential_container(&["clip-a"], 0))
            .unwrap();
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(
            error.contains(
                "game.audio-random-container.v1 requires a same-owner game.audio-source.v1"
            ),
            "{error}"
        );
        scene
            .remove_component::<AudioRandomContainerElement>(orphan)
            .unwrap();

        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, audio_source(false)).unwrap();
        let valid = sequential_container(&["clip-a", "clip-b"], 1);
        scene.insert_component(owner, valid.clone()).unwrap();
        assert!(extract_scene_audio(&scene, 4).is_ok());
        let too_many: Vec<String> = (0..=AUDIO_RANDOM_CONTAINER_MAX_ASSETS)
            .map(|index| format!("clip-{index}"))
            .collect();
        let mut bad_descriptors = vec![
            AudioRandomContainerElement::default(),
            sequential_container(&["clip-a", "clip-a"], 0),
            AudioRandomContainerElement {
                assets: too_many,
                ..Default::default()
            },
            sequential_container(&[""], 0),
            sequential_container(&["bad\nkey"], 0),
            AudioRandomContainerElement {
                assets: vec!["x".repeat(AUDIO_RANDOM_CONTAINER_MAX_ASSET_BYTES + 1)],
                ..Default::default()
            },
            sequential_container(&["clip-a", "clip-b"], 2),
        ];
        for bad in bad_descriptors.drain(..) {
            scene.insert_component(owner, bad).unwrap();
            let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
            assert!(
                error.contains("invalid game.audio-random-container.v1 descriptor"),
                "{error}"
            );
            assert!(
                crate::validate_game_descriptors(&scene, 4)
                    .unwrap_err()
                    .to_string()
                    .contains("game.audio-random-container.v1")
            );
        }
        // Valid containers on inactive sources still extract (and keep their
        // variants) while malformed ones are validated regardless of activity.
        scene.insert_component(owner, valid.clone()).unwrap();
        scene.set_active(owner, false).unwrap();
        let paused = extract_scene_audio(&scene, 4).unwrap();
        let paused_source = paused
            .sources
            .iter()
            .find(|source| source.owner == owner)
            .unwrap();
        assert!(!paused_source.active);
        assert_eq!(paused_source.playback_assets, ["clip-a", "clip-b"]);
        scene
            .insert_component(owner, sequential_container(&[], 0))
            .unwrap();
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(
            error.contains("invalid game.audio-random-container.v1 descriptor"),
            "{error}"
        );
        scene.insert_component(owner, valid).unwrap();
        scene.set_active(owner, true).unwrap();

        // A variant shared with another source that declares different import
        // settings is a conflicting logical asset recipe, like any legacy asset.
        let mut other = audio_source(false);
        other.asset = "clip-a".into();
        other.import_settings = Some("other.settings".into());
        let other_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(other_owner, other).unwrap();
        let snapshot = extract_scene_audio(&scene, 4).unwrap();
        let error = snapshot.import_recipes().unwrap_err().to_string();
        assert!(
            error.contains("conflicting audio settings for one logical asset"),
            "{error}"
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers serde defaults, bounds, velocity enum names and extraction validation"
    )]
    fn audio_source_rolloff_factor_volume_bounds_and_velocity_mode_defaults_validate() {
        let legacy: AudioSource = serde_json::from_str(
            r#"{"asset":"a","bus":0,"gain":1.0,"looping":false,"spatial":true,"near":1.0,"far":10.0}"#,
        )
        .unwrap();
        assert_eq!(legacy.rolloff_factor, 1.0);
        assert_eq!(legacy.min_volume, 0.0);
        assert_eq!(legacy.max_volume, 1.0);
        assert_eq!(legacy.velocity_update_mode, AudioVelocityUpdateMode::Auto);
        assert!(legacy.valid());

        let defaults = AudioSource::default();
        assert_eq!(defaults.rolloff_factor, 1.0);
        assert_eq!(defaults.min_volume, 0.0);
        assert_eq!(defaults.max_volume, 1.0);
        assert_eq!(defaults.velocity_update_mode, AudioVelocityUpdateMode::Auto);
        let default_json = serde_json::to_value(&defaults).unwrap();
        for field in [
            "rolloff_factor",
            "min_volume",
            "max_volume",
            "velocity_update_mode",
        ] {
            assert!(
                default_json.get(field).is_none(),
                "{field} must be omitted at its legacy default: {default_json}"
            );
        }

        for (name, mode) in [
            ("auto", AudioVelocityUpdateMode::Auto),
            ("fixed_update", AudioVelocityUpdateMode::FixedUpdate),
            ("dynamic_update", AudioVelocityUpdateMode::DynamicUpdate),
            ("fixed", AudioVelocityUpdateMode::FixedUpdate),
            ("dynamic", AudioVelocityUpdateMode::DynamicUpdate),
        ] {
            let json = format!(r#""{name}""#);
            assert_eq!(
                serde_json::from_str::<AudioVelocityUpdateMode>(&json).unwrap(),
                mode,
                "{name}"
            );
        }
        assert!(serde_json::from_str::<AudioVelocityUpdateMode>(r#""bogus""#).is_err());
        assert_eq!(
            serde_json::to_string(&AudioVelocityUpdateMode::FixedUpdate).unwrap(),
            r#""fixed_update""#
        );
        assert_eq!(
            serde_json::to_string(&AudioVelocityUpdateMode::Auto).unwrap(),
            r#""auto""#
        );
        assert!(
            serde_json::from_str::<AudioSource>(r#"{"asset":"a","velocity_update_mode":"fast"}"#)
                .is_err()
        );

        let mut source = legacy.clone();
        for factor in [0.1, 0.25, 1.0, 2.5, 10.0] {
            source.rolloff_factor = factor;
            assert!(source.valid(), "rolloff_factor {factor}");
        }
        for factor in [0.0, 0.09, 10.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            source.rolloff_factor = factor;
            assert!(!source.valid(), "rolloff_factor {factor}");
        }
        source.rolloff_factor = 1.0;
        for (min_volume, max_volume) in
            [(0.0, 1.0), (0.25, 0.25), (0.0, 0.0), (1.0, 1.0), (0.4, 0.6)]
        {
            source.min_volume = min_volume;
            source.max_volume = max_volume;
            assert!(source.valid(), "volumes {min_volume} {max_volume}");
        }
        for (min_volume, max_volume) in [
            (0.6, 0.4),
            (-0.01, 1.0),
            (0.0, 1.01),
            (f32::NAN, 1.0),
            (0.0, f32::NAN),
            (f32::INFINITY, 1.0),
        ] {
            source.min_volume = min_volume;
            source.max_volume = max_volume;
            assert!(!source.valid(), "volumes {min_volume} {max_volume}");
        }
        assert_eq!(AUDIO_SOURCE_ROLLOFF_FACTOR_MIN, 0.1);
        assert_eq!(AUDIO_SOURCE_ROLLOFF_FACTOR_MAX, 10.0);

        source.rolloff_factor = 2.5;
        source.min_volume = 0.2;
        source.max_volume = 0.7;
        source.velocity_update_mode = AudioVelocityUpdateMode::FixedUpdate;
        let json = serde_json::to_string(&source).unwrap();
        assert!(json.contains(r#""rolloff_factor":2.5"#), "{json}");
        assert!(json.contains(r#""min_volume":0.2"#), "{json}");
        assert!(json.contains(r#""max_volume":0.7"#), "{json}");
        assert!(
            json.contains(r#""velocity_update_mode":"fixed_update""#),
            "{json}"
        );
        assert_eq!(serde_json::from_str::<AudioSource>(&json).unwrap(), source);

        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(2.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let mut descriptor = audio_source(true);
        descriptor.rolloff_factor = 2.0;
        descriptor.min_volume = 0.2;
        descriptor.max_volume = 0.8;
        descriptor.velocity_update_mode = AudioVelocityUpdateMode::DynamicUpdate;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.sources[0].descriptor, descriptor);
        for (factor, min_volume, max_volume) in [
            (0.05, 0.0, 1.0),
            (10.5, 0.0, 1.0),
            (1.0, -0.1, 1.0),
            (1.0, 0.0, 1.1),
            (1.0, 0.7, 0.6),
        ] {
            let mut bad = descriptor.clone();
            bad.rolloff_factor = factor;
            bad.min_volume = min_volume;
            bad.max_volume = max_volume;
            scene.insert_component(owner, bad).unwrap();
            assert!(
                extract_scene_audio(&scene, 1).is_err(),
                "factor {factor} volumes {min_volume}/{max_volume}"
            );
        }
        scene.insert_component(owner, descriptor).unwrap();
        assert!(extract_scene_audio(&scene, 1).is_ok());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers power-law curves for all rolloff modes plus distance-stage min/max clamping"
    )]
    fn audio_source_distance_attenuation_rolls_off_and_clamps_volume_bounds() {
        let (near, far) = (8.0_f32, 20.0_f32);
        let mut source = audio_source(true);
        source.near = near;
        source.far = far;
        source.rolloff_mode = AudioRolloffMode::Linear;
        let base = AudioRolloffMode::Linear.attenuation(16.0, near, far);
        assert!((base - 1.0 / 3.0).abs() < 1e-12);
        assert_eq!(source.distance_attenuation(16.0), base);
        for factor in [0.25_f32, 0.5, 1.0, 2.0, 4.0] {
            source.rolloff_factor = factor;
            let expected = base.powf(f64::from(factor));
            let actual = source.distance_attenuation(16.0);
            assert!(
                (actual - expected).abs() < 1e-12,
                "linear factor {factor}: {actual} vs {expected}"
            );
            assert_eq!(
                actual,
                AudioRolloffMode::Linear.attenuation_with_rolloff_factor(16.0, near, far, factor)
            );
            assert!(
                source.distance_attenuation(10.0) > source.distance_attenuation(16.0),
                "linear monotonic factor {factor}"
            );
            assert_eq!(source.distance_attenuation(f64::from(near)), 1.0);
            assert_eq!(source.distance_attenuation(f64::from(far)), 0.0);
        }
        source.rolloff_factor = 1.0;
        assert_eq!(
            source.rolloff_mode,
            AudioRolloffMode::Linear,
            "linear baseline"
        );
        source.rolloff_mode = AudioRolloffMode::Legacy;
        assert_eq!(source.distance_attenuation(16.0), base);
        source.rolloff_factor = 2.0;
        assert!(
            (source.distance_attenuation(16.0) - base * base).abs() < 1e-12,
            "legacy shares the linear base curve"
        );

        source.rolloff_mode = AudioRolloffMode::Logarithmic;
        source.rolloff_factor = 1.0;
        assert_eq!(source.distance_attenuation(16.0), 0.5);
        for factor in [0.25_f32, 0.5, 1.0, 2.0, 4.0] {
            source.rolloff_factor = factor;
            let expected = 0.5_f64.powf(f64::from(factor));
            let actual = source.distance_attenuation(16.0);
            assert!(
                (actual - expected).abs() < 1e-12,
                "logarithmic factor {factor}: {actual} vs {expected}"
            );
            assert_eq!(
                actual,
                AudioRolloffMode::Logarithmic
                    .attenuation_with_rolloff_factor(16.0, near, far, factor)
            );
            assert!(source.distance_attenuation(10.0) > source.distance_attenuation(16.0));
            assert_eq!(source.distance_attenuation(f64::from(near)), 1.0);
            assert!(
                (source.distance_attenuation(32.0) - 0.25_f64.powf(f64::from(factor))).abs()
                    < 1e-12
            );
        }
        source.rolloff_mode = AudioRolloffMode::Linear;
        source.rolloff_factor = 1.0;

        // Distance-stage clamping runs after the curve; defaults are exact.
        source.min_volume = 0.5;
        source.max_volume = 0.5;
        for distance in [near, 16.0, far, 25.0] {
            assert_eq!(source.distance_attenuation(f64::from(distance)), 0.5);
        }
        source.min_volume = 0.4;
        source.max_volume = 1.0;
        assert!((source.distance_attenuation(16.0) - f64::from(0.4_f32)).abs() < 1e-12);
        assert_eq!(source.distance_attenuation(f64::from(near)), 1.0);
        source.min_volume = 0.0;
        source.max_volume = 0.25;
        assert_eq!(source.distance_attenuation(16.0), 0.25);
        assert_eq!(source.distance_attenuation(f64::from(near)), 0.25);
        source.max_volume = 0.8;
        assert!((source.distance_attenuation(f64::from(near)) - f64::from(0.8_f32)).abs() < 1e-12);
        source.min_volume = 0.0;
        source.max_volume = 1.0;
        source.rolloff_mode = AudioRolloffMode::Logarithmic;
        source.min_volume = 0.3;
        assert!((source.distance_attenuation(80.0) - f64::from(0.3_f32)).abs() < 1e-12);
        assert_eq!(source.distance_attenuation(16.0), 0.5);
        source.min_volume = 0.0;
        source.max_volume = 0.75;
        assert_eq!(source.distance_attenuation(4.0), 0.75);

        for factor in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                AudioRolloffMode::Linear.attenuation_with_rolloff_factor(16.0, near, far, factor),
                0.0,
                "factor {factor}"
            );
        }
        assert_eq!(
            AudioRolloffMode::Linear.attenuation_with_rolloff_factor(16.0, near, far, 1.0),
            base
        );
        assert_eq!(
            AudioRolloffMode::Linear.attenuation_with_rolloff_factor(f64::NAN, near, far, 2.0),
            0.0
        );
    }
}
