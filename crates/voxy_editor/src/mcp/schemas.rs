//! Catalog and codec verification of the built-in scene and gameplay schemas.
mod rigid;
mod scene;
mod ui;

use glam::DVec2;
use serde::Serialize;
use serde_json::{Value, json};
use voxy_gameplay::{
    AngularMotion, AudioBus, AudioChorusFilter, AudioCone, AudioDistortionFilter, AudioEchoFilter,
    AudioHighPassFilter, AudioHrtfProfileElement, AudioListener, AudioLocalizedClip,
    AudioLowPassFilter, AudioMicrophoneElement, AudioMixerDuckElement, AudioMixerGroupElement,
    AudioMixerSnapshotElement, AudioMixerSnapshotSelector, AudioRandomContainerElement,
    AudioRandomPlaybackMode, AudioRange, AudioReverb, AudioRolloffMode, AudioSampleProviderElement,
    AudioSampleWaveform, AudioSource, BoxCollider, BoxTrigger, BoxTrigger2D, CharacterBody,
    CollisionLayers, FollowCamera, HrtfDirection, KinematicBody, LiquidBody,
    LiquidMassDistribution, LiquidMassPart, LiquidSource, NavAgentElement, NavAreaElement,
    NavMeshBakeElement, NavMeshLinkElement, NavObstacleElement, NavPolygonElement, NpcDestination,
    NpcNavMeshDestination, NpcRoute, PhysicsJoint, PhysicsJointKind, RigidPointForce,
    RigidPointLoads, SceneNavigationSettings, UiElement,
};
use voxy_scene::ObjectId;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SchemaEntry {
    pub schema: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
    pub sample: Value,
}

pub(crate) fn all_schemas() -> Vec<SchemaEntry> {
    let mut entries = editor_and_scene_schemas();
    entries.extend(physics_and_liquid_schemas());
    entries.extend(gameplay_motion_and_nav_schemas());
    entries.extend(audio_and_ui_schemas());
    entries.extend(rigid::entries());
    entries.extend(scene::entries());
    entries.extend(ui::entries());
    entries
}

pub(crate) fn find_schema(name: &str) -> Option<SchemaEntry> {
    all_schemas().into_iter().find(|s| s.schema == name)
}

pub(crate) fn filter_schemas(category: Option<&str>, query: Option<&str>) -> Vec<SchemaEntry> {
    all_schemas()
        .into_iter()
        .filter(|e| category.is_none_or(|c| e.category.eq_ignore_ascii_case(c)))
        .filter(|e| {
            query.is_none_or(|q| {
                let ql = q.to_ascii_lowercase();
                e.schema.to_ascii_lowercase().contains(&ql)
                    || e.summary.to_ascii_lowercase().contains(&ql)
            })
        })
        .collect()
}

fn entry<T: Serialize>(
    schema: &'static str,
    category: &'static str,
    summary: &'static str,
    sample: &T,
) -> SchemaEntry {
    SchemaEntry {
        schema,
        category,
        summary,
        sample: serde_json::to_value(sample).expect("component sample serializes"),
    }
}

fn editor_and_scene_schemas() -> Vec<SchemaEntry> {
    vec![
        entry(
            "editor.model.v1",
            "editor",
            "Logical model asset ID string.",
            &"model".to_owned(),
        ),
        entry(
            "editor.model-part.v1",
            "editor",
            "Imported mesh sub-node index within a model asset.",
            &crate::ModelPart { node: 0 },
        ),
        entry(
            "editor.model-animation.v1",
            "editor",
            "Skeletal playback clip, speed, looping, morph weights, and animation events.",
            &crate::ModelAnimation::default(),
        ),
        entry(
            "editor.model-locomotion.v1",
            "editor",
            "Automatic idle/move/rise/fall animation state machine clips.",
            &crate::ModelLocomotion {
                idle: "idle".into(),
                moving: "walk".into(),
                rising: "jump".into(),
                falling: "fall".into(),
                speed_threshold: 0.1,
                transition_seconds: 0.15,
            },
        ),
        SchemaEntry {
            schema: "editor.foot-placement.v1",
            category: "editor",
            summary: "Two-bone foot IK contact bindings.",
            sample: json!({ "feet": [] }),
        },
        SchemaEntry {
            schema: "editor.model-retarget.v1",
            category: "editor",
            summary: "Skeleton retargeting source model, joint mappings and optional explicit morph shape mappings.",
            sample: json!({
                "source": "walk.glb",
                "joints": [{ "source": "hip", "target": "pelvis" }],
                "morphs": [{ "source": "smile", "target": "face_smile", "scale": 1.0, "offset": 0.0 }]
            }),
        },
        entry(
            "editor.material.v1",
            "render",
            "Surface base RGBA tint and lit shading toggle.",
            &crate::SceneMaterial::default(),
        ),
        entry(
            "editor.light.v1",
            "render",
            "Scene directional light direction, color, and intensity.",
            &crate::DirectionalLight::default(),
        ),
        entry(
            "editor.directional-shadow.v1",
            "render",
            "Orthographic shadow frustum, resolution, bias, and PCF filter.",
            &crate::DirectionalShadow::default(),
        ),
        entry(
            "editor.opaque-shadow-caster.v1",
            "render",
            "Marks an opaque object as a directional shadow caster.",
            &crate::OpaqueShadowCaster::default(),
        ),
        entry(
            "scene.fog.v1",
            "scene",
            "Uniform volumetric fog box with extinction, albedo, and anisotropy.",
            &voxy_scene::FogVolume::default(),
        ),
        entry(
            "editor.camera.v1",
            "editor",
            "Orbit viewport camera target, distance, yaw/pitch, and projection.",
            &crate::EditorCamera::default(),
        ),
    ]
}

#[expect(
    clippy::too_many_lines,
    reason = "one built-in catalog function lists physics and liquid schemas"
)]
fn physics_and_liquid_schemas() -> Vec<SchemaEntry> {
    let target = ObjectId("target".into());
    vec![
        entry(
            "game.follow-camera.v1",
            "gameplay",
            "Smoothed presentation camera following a target ObjectId.",
            &FollowCamera {
                target: target.clone(),
                offset: [0.0, 1.5, 4.0],
                half_life: 0.15,
            },
        ),
        entry(
            "game.physics-joint.v1",
            "physics",
            "Fixed, hinge, or distance-spring constraint linking owner to target ObjectId.",
            &PhysicsJoint {
                target,
                target_anchor: [0.0, 0.0, 0.0],
                local_anchor: [0.0, 0.0, 0.0],
                kind: PhysicsJointKind::Fixed {
                    relative_rotation: [0.0, 0.0, 0.0, 1.0],
                },
            },
        ),
        entry(
            "game.rigid-point-loads.v1",
            "physics",
            "Material-point world forces and force rates applied to a rigid body.",
            &RigidPointLoads {
                points: vec![RigidPointForce {
                    root_point_m: [0.0, 0.0, 0.0],
                    world_force_n: [0.0, 0.0, 0.0],
                    world_force_rate_n_s: [0.0, 0.0, 0.0],
                }],
            },
        ),
        entry(
            "game.liquid-body.v1",
            "physics",
            "Coupled fluid/rigid-body mass and initial linear velocity.",
            &LiquidBody {
                mass_kg: 10.0,
                initial_velocity_m_s: [0.0, 0.0, 0.0],
            },
        ),
        entry(
            "game.liquid-mass.v1",
            "physics",
            "Explicit cuboid inertial constituent boxes for a coupled liquid body.",
            &LiquidMassDistribution {
                parts: vec![LiquidMassPart {
                    mass_kg: 10.0,
                    center_m: [0.0, 0.0, 0.0],
                    half_edges_m: [[0.5, 0.0, 0.0], [0.0, 0.5, 0.0], [0.0, 0.0, 0.5]],
                }],
            },
        ),
        entry(
            "game.liquid-source.v1",
            "physics",
            "Fluid nozzle emitter with pulse schedule and material asset reference.",
            &LiquidSource {
                pulses: Vec::new(),
                density_kg_m3: 1000.0,
                particle_volume_m3: 1e-4,
                nozzle_radius_m: 0.02,
                direction: [0.0, -1.0, 0.0],
                material_asset: "water-material".into(),
            },
        ),
        entry(
            "game.box.v1",
            "physics",
            "Axis-aligned static or body-attached box collider half-extents.",
            &BoxCollider::default(),
        ),
        entry(
            "game.collision-layers.v1",
            "physics",
            "Collision layer membership and interaction bitmasks.",
            &CollisionLayers::default(),
        ),
        entry(
            "game.box-trigger.v1",
            "physics",
            "Axis-aligned trigger volume half-extents.",
            &BoxTrigger {
                half_extents: [0.5, 0.5, 0.5],
            },
        ),
        entry(
            "game.box-trigger-2d.v1",
            "physics",
            "Oriented 2D trigger rectangle on a root node: X/Y scale multiplies half_extents and the Z rotation is the counter-clockwise angle in radians; enabled defaults true. Exact four-axis SAT against active RigidBody2D dynamic body boxes only (static bodies excluded); touching counts as overlap; root-only transform; same-owner 2D bodies are rejected; validated even when inactive or disabled.",
            &BoxTrigger2D {
                half_extents: [0.5, 0.5],
                enabled: true,
            },
        ),
    ]
}

#[expect(
    clippy::too_many_lines,
    reason = "one built-in catalog function lists motion and navigation schemas"
)]
fn gameplay_motion_and_nav_schemas() -> Vec<SchemaEntry> {
    let target = ObjectId("target".into());
    vec![
        entry(
            "game.kinematic-body.v1",
            "physics",
            "Constant-velocity kinematic solid root.",
            &KinematicBody {
                velocity_m_s: [0.0, 0.0, 0.0],
            },
        ),
        entry(
            "game.character.v1",
            "gameplay",
            "Character controller box half-extents, speed, gravity, and jump speed.",
            &CharacterBody::default(),
        ),
        SchemaEntry {
            schema: "game.npc-route.v1",
            category: "gameplay",
            summary: "Fixed world-space waypoint sequence for NPC navigation.",
            sample: serde_json::to_value(
                NpcRoute::new(vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]).expect("valid sample route"),
            )
            .expect("route serializes"),
        },
        entry(
            "game.npc-destination.v1",
            "gameplay",
            "Navmesh grid bounds, clearance, and goal coordinates for NPC navigation.",
            &NpcDestination {
                origin: [-2.0, -2.0],
                cells: [8, 8],
                cell_size: 0.5,
                floor_y: [0.0, 0.0],
                max_step_height: 0.3,
                max_slope_tan: 1.0,
                min_clearance: 0.4,
                goal: [1.0, 1.0],
                group: None,
                area_filter: None,
                cost_overrides: Default::default(),
            },
        ),
        entry(
            "game.nav-polygon.v1",
            "navigation",
            "World-space convex planar navigation polygon with 3 to 16 vertices.",
            &NavPolygonElement {
                vertices: vec![
                    [0.0, 0.0, 0.0],
                    [1.0, 0.0, 0.0],
                    [1.0, 0.0, 1.0],
                    [0.0, 0.0, 1.0],
                ],
            },
        ),
        entry(
            "game.nav-mesh-link.v1",
            "navigation",
            "Off-mesh connection between two navigation polygon ObjectIds.",
            &NavMeshLinkElement {
                from: target,
                to: ObjectId("owner".into()),
                midpoint: [2.0, 0.0, 0.5],
                cost: 1.0,
                bidirectional: true,
            },
        ),
        entry(
            "game.npc-nav-mesh-destination.v1",
            "gameplay",
            "World-space destination inside the scene polygon navigation mesh for a CharacterBody owner.",
            &NpcNavMeshDestination {
                goal: [1.0, 0.0, 1.0],
                area_filter: None,
                cost_overrides: Default::default(),
            },
        ),
        entry(
            "game.nav-mesh-bake.v1",
            "navigation",
            "Scene-scoped opt-in for auto-baked polygon navigation: one active component bakes the navmesh from static colliders using its sampled region/floor band, agent radius 0.05..10 m (default 0.5), agent height 0.5..10 m (default 2.0, also sampled headroom), polygon budget 1..256 (default 256) and an optional active NavGroup name whose agent profile overrides the agent fields; active world-space NavLinkElement off-mesh links resolve onto baked polygons (authored NavMeshLinkElement links stay ignored); inactive/no component keeps legacy authored routing, and a second active component is rejected.",
            &NavMeshBakeElement {
                navigation: SceneNavigationSettings {
                    origin: DVec2::new(-2.0, -2.0),
                    width: 8,
                    depth: 8,
                    cell_size: 0.5,
                    floor_y: [-0.5, 1.0],
                    max_step_height: 0.3,
                    max_slope_tan: 1.0,
                    min_clearance: 0.4,
                },
                agent_radius: 0.5,
                agent_height: 2.0,
                max_polygons: 256,
                agent_group: None,
            },
        ),
        entry(
            "game.nav-area.v1",
            "navigation",
            "Named world-space axis-aligned navigation area with a traversal cost multiplier.",
            &NavAreaElement {
                name: "road".into(),
                cost: 0.5,
                min: [-4.0, -1.0, -4.0],
                max: [4.0, 3.0, 4.0],
            },
        ),
        entry(
            "game.nav-obstacle.v1",
            "navigation",
            "World-space box or cylinder navigation obstacle centred on the node world translation (rotation/scale ignored); carves grid cell centres whose floor_y band overlaps its Y interval and polygon navmesh polygons whose centroid lies inside.",
            &NavObstacleElement::Box {
                half_extents: [0.5, 1.0, 0.5],
            },
        ),
        entry(
            "game.nav-agent.v1",
            "navigation",
            "Unity NavMeshAgent-like movement profile for a CharacterBody + NpcDestination follower: acceleration-limited speed, stopping distance, auto braking, facing, and deterministic avoidance (positional legacy or sampled velocity-obstacle with avoidance_time_horizon 0.5..10 s, avoidance_strength 0..1, neighbor_distance 0.5..32 m).",
            &NavAgentElement::default(),
        ),
        entry(
            "game.angular-motion.v1",
            "gameplay",
            "Continuous fixed-step rotation around a local axis.",
            &AngularMotion {
                axis: [0.0, 1.0, 0.0],
                radians_per_second: 1.0,
            },
        ),
    ]
}

#[expect(
    clippy::too_many_lines,
    reason = "one built-in catalog function lists audio and UI schemas"
)]
fn audio_and_ui_schemas() -> Vec<SchemaEntry> {
    vec![
        entry(
            "game.audio-bus.v1",
            "audio",
            "Audio mixer bus index (0..16) and linear gain [0..1].",
            &AudioBus { bus: 0, gain: 0.8 },
        ),
        entry(
            "game.audio-listener.v1",
            "audio",
            "Spatial audio listener attached to an object transform; authored atmosphere temperature (-50..60 °C), humidity (0..100 %), pressure (50..110 kPa), master volume (0..1 default 1), pause (default false) and velocity_update_mode auto|fixed_update|dynamic_update (default auto, omitted from JSON; aliases fixed/dynamic; metadata only, Doppler velocity derivation is unchanged); atmosphere drives ISO 9613 absorption and Doppler; defaults 20 °C / 50 % / 101.325 kPa.",
            &AudioListener::default(),
        ),
        entry(
            "game.audio-hrtf-profile.v1",
            "audio",
            "Optional measured-style HRTF profile on a same-owner AudioListener: 1..=64 directions { azimuth_deg -180..=180 (0 ahead, +90 right, +-180 behind), elevation_deg -90..=90, left_taps/right_taps 1..=32 finite |tap|<=8 FIR coefficients applied verbatim (no normalization) }, enabled default true (disabled profiles are validated but ignored; a same-owner AudioListener is required even when disabled), interpolate default false (omitted from JSON when false). interpolate false selects the single nearest direction by great-circle angular distance (lowest index breaks ties, no interpolation), identical to round 46; interpolate true blends the two nearest directions by linear angular proximity: with great-circle distances dn <= ds in degrees, w_near = ds / (dn + ds) and w_far = 1 - w_near (equal distances 0.5/0.5; an exact hit, a single-direction profile or two zero-distance directions uses the lowest-index nearest direction alone at weight 1; candidates are ordered by distance then index so ties are deterministic); per-ear taps are zero-padded to the longer direction's per-ear length and blended componentwise, then treated as the raw taps. For spatial sources the selected/blended raw taps convolve the mono (L+R)/2 mix and replace the analytic ITD/head-shadow/pinna/notch cues, crossfaded toward identity by spatial_blend (weight 0 keeps the exact legacy 2D route; partial weight uses w*tap and adds 1-w to the first tap).",
            &AudioHrtfProfileElement {
                directions: vec![
                    HrtfDirection {
                        azimuth_deg: 0.0,
                        elevation_deg: 0.0,
                        left_taps: vec![1.0],
                        right_taps: vec![1.0],
                    },
                    HrtfDirection {
                        azimuth_deg: 90.0,
                        elevation_deg: 0.0,
                        left_taps: vec![0.25, 0.0],
                        right_taps: vec![1.0],
                    },
                ],
                enabled: true,
                interpolate: true,
            },
        ),
        entry(
            "game.audio-source.v1",
            "audio",
            "WAV audio asset emitter with bus, gain, pitch, mute, loop, rolloff_mode legacy|linear|logarithmic|custom (default legacy, omitted from JSON; custom samples rolloff_custom_curve), rolloff_factor 0.1..10 (default 1 = exact legacy curve; distance attenuation is the rolloff-mode base curve raised to rolloff_factor), rolloff_custom_curve (default empty, omitted from JSON; 1..=32 finite uniform anchors 0..1, required non-empty for custom, linearly sampled at t=clamp((distance-near)/(far-near),0,1) with held endpoints and 1 anchor constant; the sample is the distance-stage base attenuation before rolloff_factor and min/max clamping; non-custom modes ignore it), min_volume/max_volume 0..1 (defaults 0/1, min<=max) clamping the distance-attenuation stage before spread/cone/occlusion/spatial_blend/pan (defaults omitted from JSON), velocity_update_mode auto|fixed_update|dynamic_update (default auto, omitted from JSON; aliases fixed/dynamic; metadata only, Doppler velocity derivation is unchanged), pan_stereo -1..1 (default 0), optional spatial_blend 0..1 (absent = legacy spatial bool), spatialize and spatialize_post_effects (both default false, omitted from JSON; metadata only: Voxy always applies its analytic spatializer for nonzero spatial weight, loads no plug-in HRTF and has no post-effect spatial stage), doppler_level 0..1 (default 1), spread 0..360 degrees (default 0 = legacy point source; stereo power-spread widening, 360 = equal-level diffuse pair at same total power), priority, bypass (source filter-chain bypass; deserialization alias bypass_effects), optional mixer_group routing, per-source reverb send (reverb_send 0..1, default 1 = full legacy send), reverb_zone_mix 0..1 (default 1, omitted from JSON; effective mixer send = reverb_send * reverb_zone_mix, clamped), bypass_reverb_zones and bypass_listener_effects (both default false, omitted from JSON; bypass_reverb_zones zeroes only the wet send; bypass_listener_effects is the listener-level umbrella for listener pause, listener volume and shared reverb wet, without bypassing source filters or spatial cues), play_on_awake (default true, omitted from JSON; false keeps the source silent until an explicit Play), and ignore_listener_pause / ignore_listener_volume (both default false, omitted from JSON; true keeps the source advancing while AudioListener.pause is set / exempts its contribution from AudioListener.volume attenuation).",
            &AudioSource {
                asset: "sound".into(),
                import_settings: None,
                bus: 0,
                gain: 1.0,
                looping: false,
                spatial: true,
                spatialize: true,
                spatialize_post_effects: true,
                near: 1.0,
                far: 20.0,
                reverb_send: 1.0,
                rolloff_mode: AudioRolloffMode::Custom,
                rolloff_custom_curve: vec![1.0, 0.5, 0.0],
                ..Default::default()
            },
        ),
        entry(
            "game.audio-sample-provider.v1",
            "audio",
            "Procedural waveform source on a same-owner AudioSource: synthesizes a deterministic stereo clip (identical L/R) that overrides AudioSource.asset, which may be empty (a non-empty asset is validated but ignored; neither asset nor provider stays the legacy game.audio-source.v1 error). waveform sine (default)|square|triangle|saw (sawtooth alias); frequency_hz 1..=20000 default 440; duration_seconds 0.01..=60 default 1.0; sample_rate_hz 8000..=48000 default 48000; amplitude 0..=1 default 1. Sample i has phase p=frac(i*frequency_hz/sample_rate_hz) starting at 0: sine=sin(2*pi*p), square=+1 for p<0.5 else -1 (naive, not band-limited), triangle=4p for p<0.25, 2-4p for p<0.75 else 4p-4, saw=2p-1; output=amplitude*unit. No anti-aliasing or discontinuity smoothing. Frame count is round(sample_rate_hz*duration_seconds) at sample_rate_hz, bounded by the shared 480000-frame clip budget; another mixer rate uses filtered resampling. All descriptors are validated on active and inactive owners and require the same-owner AudioSource; a provider cannot share an owner with game.audio-random-container.v1. Any field change restarts playback like a changed asset publication; normal AudioSource looping, gain, pitch, seek, range, spatial, reverb, priority, playOnAwake and play_source behavior applies, and checkpoints add an optional sample_provider wire (legacy wires omit it).",
            &AudioSampleProviderElement {
                waveform: AudioSampleWaveform::Triangle,
                frequency_hz: 440.0,
                duration_seconds: 0.5,
                sample_rate_hz: 48_000,
                amplitude: 0.5,
            },
        ),
        entry(
            "game.audio-microphone.v1",
            "audio",
            "Host-injected microphone PCM stream on a same-owner AudioSource: overrides AudioSource.asset, which may be empty (a non-empty asset is validated but ignored; neither asset nor microphone stays the legacy game.audio-source.v1 error) and emits no import recipe. No device capture backend is wired: device is an optional opaque host identifier (omitted when absent; non-empty, at most 1024 bytes, no control characters) and host apps push captured mono PCM with SceneAudioRuntime::push_microphone_pcm(owner, &[f32]). sample_rate_hz 8000..=48000 default 48000; buffer_seconds 0.05..=2.0 default 0.25; loop (JSON name; Rust field looping) bool default true is the effective looping flag for microphone playback and overrides AudioSource.looping, which stays validated and checkpointed but is ignored for microphone playback. The per-owner ring capacity is floor(buffer_seconds*sample_rate_hz) frames (400..=96000). push validates every sample finite and in [-1,1], rejects the whole push atomically on an invalid sample, treats an empty push as an accepted no-op, keeps only the newest capacity frames when a push overflows, and returns a strict error for an unknown or non-microphone owner. Every accepted non-empty push advances the stream revision. On synchronize the whole ring (oldest to newest, mono duplicated to L/R at sample_rate_hz, filtered-resampled when the mixer rate differs) becomes the clip; no samples means no clip, no voice and silence. A changed stream restarts the voice at the ring start on the next synchronize (a new publication, not gapless); an unchanged buffer keeps the cursor and loop; loop=false plays the clip once per publication and stops. Playback uses the normal AudioSource voice path (gain, mute, pitch/Doppler, spatial, pan, reverb, filters, priority, seek, range, play_source and stop). The PCM ring buffer and stream revision are transient and not checkpointed: a checkpoint carries an optional per-source microphone descriptor, omits live microphone voices and restores a silent source with an empty buffer (restored sources start with no clip or voice); legacy checkpoint JSON omits the field. All descriptors are validated on active and inactive owners and require the same-owner AudioSource; a microphone cannot share an owner with game.audio-sample-provider.v1 or game.audio-random-container.v1.",
            &AudioMicrophoneElement {
                device: Some("host-microphone-0".into()),
                sample_rate_hz: 48_000,
                buffer_seconds: 0.25,
                looping: true,
            },
        ),
        entry(
            "game.audio-reverb.v1",
            "audio",
            "Scene reverb zone: room size (m), absorption, wet mix, HF damping, wet pre-delay (0..0.25 s) and outside falloff (0..100 m); RT60 is derived with Sabine/Eyring; the listener selects the innermost containing zone or nearest normalized falloff candidate. Optional Unity AudioReverbZone preset (default|generic|padded_cell|room|bathroom|livingroom|stoneroom|auditorium|concerthall|cave|arena|hangar|carpeted_hallway|hallway|stone_corridor|alley|forest|city|mountains|quarry|plain|parking_lot|sewer_pipe|underwater) overrides every raw field and its validation; values are a documented Voxy approximation (default = legacy Voxy descriptor, other presets solve room/absorption from I3DL2-style decay anchors and use 5 m falloff; Arena/Hangar RT60 saturates at 5.09 s). Omit or null preset for legacy raw-field authoring; a preset-only object such as {\"preset\":\"cave\"} is valid.",
            &AudioReverb::default(),
        ),
        entry(
            "game.audio-cone.v1",
            "audio",
            "Directional source cone: inner/outer angles (degrees) and outer gain; forward is the source local -Z axis.",
            &AudioCone::default(),
        ),
        entry(
            "game.audio-range.v1",
            "audio",
            "Playable sub-range of an AudioSource clip in absolute clip seconds (finite 0 <= start < end <= clip duration at runtime); requires a same-owner game.audio-source.v1 and follows its looping flag.",
            &AudioRange {
                start_seconds: 0.0,
                end_seconds: 1.0,
            },
        ),
        entry(
            "game.audio-mixer-group.v1",
            "audio",
            "Named AudioMixer group with optional parent, gain 0..1 and root bus (root requires bus 0..16; children inherit and must omit bus); sources reference the group through AudioSource.mixer_group.",
            &AudioMixerGroupElement {
                name: "master".into(),
                parent: None,
                gain: 1.0,
                bus: Some(0),
            },
        ),
        entry(
            "game.audio-mixer-snapshot.v1",
            "audio",
            "Named AudioMixer snapshot: absolute gain overrides for active groups and optional linear transition 0..5 seconds; selected by one active AudioMixerSnapshotSelector.",
            &AudioMixerSnapshotElement {
                name: "combat".into(),
                group_gains: std::collections::BTreeMap::from([("music".into(), 0.375)]),
                transition_seconds: Some(1.0),
            },
        ),
        entry(
            "game.audio-mixer-snapshot-selector.v1",
            "audio",
            "Active mixer snapshot selector; only one active selector is allowed and it must name an active snapshot.",
            &AudioMixerSnapshotSelector {
                snapshot: "combat".into(),
            },
        ),
        entry(
            "game.audio-mixer-duck.v1",
            "audio",
            "Sidechain ducking rule between two distinct active AudioMixer groups: while source_group has at least one audible voice (live, unpaused, unmuted source routed to source_group or a descendant), target_group's effective gain is multiplied by 1-amount through a linear attack; an inactive source group releases the factor linearly back to 1.0. amount 0..=1 (default 0.5), attack_seconds/release_seconds 0..=5 (defaults 0.1/0.3), enabled default true (disabled descriptors are validated but not applied). The factor is multiplied into the target group's effective gain after authored gain, snapshot override and runtime trim and is inherited by target descendants through the chain product (source group/ancestors unaffected); multiple ducks on one target combine multiplicatively; at most 64 unique names; both groups must be active and distinct, even for inactive/disabled descriptors.",
            &AudioMixerDuckElement {
                name: "voice-duck-music".into(),
                source_group: "voice".into(),
                target_group: "music".into(),
                amount: 0.5,
                attack_seconds: 0.1,
                release_seconds: 0.3,
                enabled: true,
            },
        ),
        entry(
            "game.audio-random-container.v1",
            "audio",
            "AudioRandomContainer playlist on a same-owner AudioSource: 1..=32 unique nonempty <=1024-byte clip variant asset keys; playback_mode random (default) or sequential, avoid_repeating (default false), start_index (default 0, addresses assets), seed (default 0). Variants replace AudioSource.asset at playback selection; selection happens only at playback start and loop wrap, with wraps following AudioSource.looping.",
            &AudioRandomContainerElement {
                assets: vec!["sound-a".into(), "sound-b".into()],
                playback_mode: AudioRandomPlaybackMode::Sequential,
                avoid_repeating: true,
                start_index: 0,
                seed: 0,
            },
        ),
        entry(
            "game.audio-localized-clip.v1",
            "audio",
            "Localizes snapshot AudioSourceSnapshot.descriptor.asset on a same-owner AudioSource via the active asset table (selected locale -> fallback -> default); missing key/translation keeps the authored asset and the authored scene stays untouched.",
            &AudioLocalizedClip {
                key: "audio.clip.intro".into(),
            },
        ),
        entry(
            "game.audio-lowpass.v1",
            "audio",
            "Authored source low-pass biquad: cutoff 10..20000 Hz and resonance Q 1..5; optional custom_cutoff_curve holds 0..=32 uniform normalized-distance (0 at near, 1 at far) 0..=1 cutoff multipliers sampled as cutoff_hz * curve(t) (empty/omitted = legacy constant cutoff) and applied before the spatial low-pass min-combines it with air absorption and occlusion; processed after distortion and before high-pass/chorus/echo and the spatial chain.",
            &AudioLowPassFilter {
                cutoff_hz: 5_000.0,
                resonance: 1.0,
                custom_cutoff_curve: vec![1.0, 0.5, 0.2],
            },
        ),
        entry(
            "game.audio-highpass.v1",
            "audio",
            "Authored source high-pass biquad: cutoff 10..20000 Hz and resonance Q 1..5.",
            &AudioHighPassFilter::default(),
        ),
        entry(
            "game.audio-distortion.v1",
            "audio",
            "Memoryless normalized tanh distortion mixed by distortion_level 0..1 (0 is bypass).",
            &AudioDistortionFilter::default(),
        ),
        entry(
            "game.audio-echo.v1",
            "audio",
            "Bounded feedback echo: delay_ms 10..5000, decay_ratio 0..0.99, wet_mix/dry_mix 0..1; non-looping voices drain a bounded <=4 s echo tail.",
            &AudioEchoFilter::default(),
        ),
        entry(
            "game.audio-chorus.v1",
            "audio",
            "Bounded modulated delay chorus: delay_ms 5..100, rate_hz 0..20, depth 0..1, wet/dry/wet_mix_2/wet_mix_3 0..1, feedback 0..0.95, spread_degrees 0..180 (omitted JSON defaults to 0).",
            &AudioChorusFilter::default(),
        ),
        SchemaEntry {
            schema: "game.audio-reverb-filter.v1",
            category: "audio",
            summary: "Per-voice Unity-style reverb filter: dry_level/room/room_hf/reflections_level/reverb_level 0..1, decay_time 0.1..20 s, decay_hf_ratio 0.1..2, reflections_delay/reverb_delay 0..0.5 s, diffusion 0..1, density 0..100, hf_reference 1000..20000 Hz, lf_reference 20..1000 Hz; early taps + bounded stereo comb/all-pass late reverb after echo and before spatialization; default is a dry bypass. Optional Unity AudioReverbFilter preset (default|generic|padded_cell|room|bathroom|livingroom|stoneroom|auditorium|concerthall|cave|arena|hangar|carpeted_hallway|hallway|stone_corridor|alley|forest|city|mountains|quarry|plain|parking_lot|sewer_pipe|underwater) overrides every raw field and its validation; values are a documented Voxy approximation of I3DL2/EAX anchors (default = legacy dry bypass, room from log-compressed decayTime, room_hf from roomHF, levels from reflection/reverb mB, diffusion/density direct). Omit or null preset for legacy raw-field authoring; a preset-only object such as {\"preset\":\"cave\"} is valid.",
            sample: json!({ "preset": "cave" }),
        },
        entry(
            "game.ui-element.v1",
            "ui",
            "UI rectangle relative to its parent or the game viewport. Origin and size are fractions. Optional text and action ID.",
            &UiElement {
                origin: [0.05, 0.05],
                size: [0.2, 0.08],
                color: [0.2, 0.4, 0.8, 1.0],
                layer: 0,
                enabled: true,
                action: None,
                text: None,
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use voxy_gameplay::AudioReverbFilter;
    use voxy_scene::{SceneDocument, SceneObject};

    #[test]
    fn catalog_covers_and_roundtrips_every_registered_schema() {
        let registry = crate::editor_component_registry().unwrap();
        let schemas = all_schemas();
        let mut names = schemas.iter().map(|entry| entry.schema).collect::<Vec<_>>();
        names.sort_unstable();
        let mut registered = registry.schemas().collect::<Vec<_>>();
        registered.sort_unstable();
        let missing = registered
            .iter()
            .filter(|name| !names.contains(name))
            .collect::<Vec<_>>();
        assert!(missing.is_empty(), "missing built-ins {missing:?}");
        assert_eq!(names, registered);
        assert_eq!(schemas.len(), 127);
        for entry in schemas {
            let obj_target = SceneObject {
                id: ObjectId("target".into()),
                parent: None,
                name: "target".into(),
                active: true,
                translation: [0.0, 0.0, 0.0],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0, 1.0, 1.0],
                components: BTreeMap::new(),
            };
            let mut components = BTreeMap::new();
            components.insert(entry.schema.to_owned(), entry.sample.clone());
            let obj_owner = SceneObject {
                id: ObjectId("owner".into()),
                parent: None,
                name: "owner".into(),
                active: true,
                translation: [1.0, 0.0, 0.0],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0, 1.0, 1.0],
                components,
            };
            let doc = SceneDocument {
                version: 1,
                objects: vec![obj_target, obj_owner],
            };
            let loaded = doc
                .load(&registry, 8)
                .unwrap_or_else(|e| panic!("schema {} failed codec roundtrip: {e}", entry.schema));
            if entry.schema == "game.ui-element.v1" {
                let layout = voxy_gameplay::extract_scene_ui(&loaded.graph, [1280., 720.], 128)
                    .expect("UI catalog defaults must also be usable in Play");
                let rect = layout.elements[0].rect;
                assert_eq!(layout.elements[0].clip, Some(rect));
                assert!(rect[2] >= 100. && rect[3] >= 32.);
            }
            let saved = loaded.capture(&registry).unwrap();
            let owner = saved
                .objects
                .iter()
                .find(|o| o.id.0 == "owner")
                .expect("owner object captured");
            assert!(
                owner.components.contains_key(entry.schema),
                "schema {} did not survive capture()",
                entry.schema
            );
        }
    }

    #[test]
    fn box_trigger_2d_schema_documents_transform_and_overlap_semantics() {
        let schema = find_schema("game.box-trigger-2d.v1").expect("2d trigger schema");
        assert_eq!(schema.category, "physics");
        for needle in [
            "half_extents",
            "enabled",
            "root",
            "scale",
            "Z rotation",
            "RigidBody2D",
            "static",
            "SAT",
            "touching",
        ] {
            assert!(
                schema.summary.contains(needle),
                "{needle}: {}",
                schema.summary
            );
        }
        let sample: BoxTrigger2D =
            serde_json::from_value(schema.sample.clone()).expect("trigger sample parses");
        assert!(sample.valid());
        assert!(sample.enabled);
        assert_eq!(sample.half_extents, [0.5, 0.5]);
        assert_eq!(schema.sample, serde_json::to_value(sample).unwrap());
        let defaulted: BoxTrigger2D =
            serde_json::from_str(r#"{"half_extents":[1.0,2.0]}"#).expect("enabled default");
        assert!(defaulted.enabled);
        assert!(defaulted.valid());
        let unknown_field = r#"{"half_extents":[1.0,2.0],"extra":true}"#;
        assert!(serde_json::from_str::<BoxTrigger2D>(unknown_field).is_err());
        let invalid: BoxTrigger2D = serde_json::from_str(r#"{"half_extents":[0.0,2.0]}"#).unwrap();
        assert!(!invalid.valid());
        let text = serde_json::to_string(&schema.sample).unwrap();
        assert!(text.contains("half_extents") && text.contains("enabled"));
    }

    #[test]
    fn audio_mixer_duck_schema_exposes_defaults_bounds_and_roundtrips() {
        let registry = crate::editor_component_registry().unwrap();
        let schema = find_schema("game.audio-mixer-duck.v1").expect("duck schema");
        assert_eq!(schema.category, "audio");
        for needle in [
            "source_group",
            "target_group",
            "amount",
            "attack_seconds",
            "release_seconds",
            "enabled",
            "64",
            "multiplicatively",
        ] {
            assert!(
                schema.summary.contains(needle),
                "{needle}: {}",
                schema.summary
            );
        }
        let sample: AudioMixerDuckElement =
            serde_json::from_value(schema.sample.clone()).expect("duck sample parses");
        assert!(sample.valid());
        assert_eq!(sample.name, "voice-duck-music");
        assert_eq!(sample.amount, 0.5);
        assert_eq!(sample.attack_seconds, 0.1);
        assert_eq!(sample.release_seconds, 0.3);
        assert!(sample.enabled);
        assert_eq!(schema.sample, serde_json::to_value(&sample).unwrap());
        let defaults: AudioMixerDuckElement = serde_json::from_str(
            r#"{"name":"duck","source_group":"voice","target_group":"music"}"#,
        )
        .expect("duck serde defaults");
        assert_eq!(defaults.amount, 0.5);
        assert_eq!(defaults.attack_seconds, 0.1);
        assert_eq!(defaults.release_seconds, 0.3);
        assert!(defaults.enabled);
        assert!(defaults.valid());
        assert!(
            serde_json::from_str::<AudioMixerDuckElement>(
                r#"{"name":"duck","source_group":"voice","target_group":"music","extra":1}"#,
            )
            .is_err()
        );
        let object = |id: &str, components: BTreeMap<String, Value>| SceneObject {
            id: ObjectId(id.into()),
            parent: None,
            name: id.into(),
            active: true,
            translation: [0.0; 3],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            components,
        };
        let doc = SceneDocument {
            version: 1,
            objects: vec![
                object(
                    "voice",
                    BTreeMap::from([(
                        "game.audio-mixer-group.v1".into(),
                        json!({"name": "voice", "bus": 0}),
                    )]),
                ),
                object(
                    "music",
                    BTreeMap::from([(
                        "game.audio-mixer-group.v1".into(),
                        json!({"name": "music", "bus": 1}),
                    )]),
                ),
                object(
                    "duck",
                    BTreeMap::from([(schema.schema.into(), schema.sample.clone())]),
                ),
            ],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        assert_eq!(snapshot.mixer_ducks.len(), 1);
        assert_eq!(snapshot.mixer_ducks[0].name, "voice-duck-music");
        assert_eq!(snapshot.mixer_ducks[0].source_group, "voice");
        assert_eq!(snapshot.mixer_ducks[0].target_group, "music");
        assert_eq!(snapshot.mixer_ducks[0].amount, 0.5);
    }

    #[test]
    fn audio_sample_provider_schema_documents_formulas_defaults_and_bounds() {
        let schema = find_schema("game.audio-sample-provider.v1").expect("provider schema");
        assert_eq!(schema.category, "audio");
        for needle in [
            "same-owner AudioSource",
            "waveform",
            "sine",
            "square",
            "triangle",
            "saw",
            "frequency_hz",
            "1..=20000",
            "duration_seconds",
            "0.01..=60",
            "sample_rate_hz",
            "8000..=48000",
            "amplitude",
            "phase",
            "round(sample_rate_hz*duration_seconds)",
            "480000",
            "game.audio-random-container.v1",
            "sample_provider",
            "legacy",
        ] {
            assert!(
                schema.summary.contains(needle),
                "{needle}: {}",
                schema.summary
            );
        }
        let sample: AudioSampleProviderElement =
            serde_json::from_value(schema.sample.clone()).expect("provider sample parses");
        assert_eq!(sample.waveform, AudioSampleWaveform::Triangle);
        assert_eq!(sample.frequency_hz, 440.0);
        assert_eq!(sample.duration_seconds, 0.5);
        assert_eq!(sample.sample_rate_hz, 48_000);
        assert_eq!(sample.amplitude, 0.5);
        assert!(sample.valid() && sample.valid_for_clip());
        assert_eq!(schema.sample, serde_json::to_value(sample).unwrap());

        let defaults: AudioSampleProviderElement =
            serde_json::from_str("{}").expect("provider serde defaults");
        assert_eq!(defaults.waveform, AudioSampleWaveform::Sine);
        assert_eq!(defaults.frequency_hz, 440.0);
        assert_eq!(defaults.duration_seconds, 1.0);
        assert_eq!(defaults.sample_rate_hz, 48_000);
        assert_eq!(defaults.amplitude, 1.0);
        assert!(defaults.valid() && defaults.valid_for_clip());
        assert!(
            serde_json::from_str::<AudioSampleProviderElement>(
                r#"{"frequency_hz":440.0,"extra":1}"#,
            )
            .is_err()
        );
        for bad in [
            r#"{"frequency_hz":0.0}"#,
            r#"{"frequency_hz":20000.1}"#,
            r#"{"duration_seconds":0.0}"#,
            r#"{"duration_seconds":60.1}"#,
            r#"{"sample_rate_hz":7999}"#,
            r#"{"sample_rate_hz":48001}"#,
            r#"{"amplitude":-0.1}"#,
            r#"{"amplitude":1.1}"#,
        ] {
            let value: AudioSampleProviderElement = serde_json::from_str(bad).unwrap();
            assert!(!value.valid(), "{bad}");
        }
        let too_long: AudioSampleProviderElement =
            serde_json::from_str(r#"{"duration_seconds":60.0}"#).unwrap();
        assert!(too_long.valid());
        assert!(!too_long.valid_for_clip());

        // The schema sample is usable on a same-owner AudioSource whose asset
        // is empty (the provider overrides the asset).
        let mut scene = voxy_scene::SceneGraph::new(4);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: String::new(),
                    spatial: false,
                    ..Default::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, sample).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&scene, 4).unwrap();
        assert_eq!(snapshot.sources[0].sample_provider, Some(sample));
        assert!(snapshot.sources[0].playback_assets.is_empty());
        assert!(snapshot.import_recipes().unwrap().is_empty());
    }

    #[test]
    fn audio_microphone_schema_documents_fields_semantics_and_bounds() {
        let schema = find_schema("game.audio-microphone.v1").expect("microphone schema");
        assert_eq!(schema.category, "audio");
        for needle in [
            "same-owner AudioSource",
            "device",
            "sample_rate_hz",
            "8000..=48000",
            "buffer_seconds",
            "0.05..=2.0",
            "loop",
            "push_microphone_pcm",
            "mono",
            "[-1,1]",
            "ring",
            "transient",
            "checkpoint",
            "restored",
            "legacy",
            "game.audio-sample-provider.v1",
            "game.audio-random-container.v1",
            "No device capture backend is wired",
            "oldest to newest",
            "not gapless",
            "loop=false",
        ] {
            assert!(
                schema.summary.contains(needle),
                "{needle}: {}",
                schema.summary
            );
        }
        let sample: AudioMicrophoneElement =
            serde_json::from_value(schema.sample.clone()).expect("microphone sample parses");
        assert_eq!(sample.device.as_deref(), Some("host-microphone-0"));
        assert_eq!(sample.sample_rate_hz, 48_000);
        assert_eq!(sample.buffer_seconds, 0.25);
        assert!(sample.looping);
        assert!(sample.valid());
        assert_eq!(schema.sample, serde_json::to_value(&sample).unwrap());

        let defaults: AudioMicrophoneElement =
            serde_json::from_str("{}").expect("microphone serde defaults");
        assert_eq!(defaults, AudioMicrophoneElement::default());
        assert_eq!(defaults.device, None);
        assert_eq!(defaults.sample_rate_hz, 48_000);
        assert_eq!(defaults.buffer_seconds, 0.25);
        assert!(defaults.looping);
        assert!(defaults.valid());
        assert!(
            !serde_json::from_str::<AudioMicrophoneElement>(r#"{"loop":false}"#)
                .unwrap()
                .looping
        );
        assert!(
            serde_json::from_str::<AudioMicrophoneElement>(r#"{"loop":false,"extra":1}"#).is_err()
        );
        for bad in [
            r#"{"sample_rate_hz":7999}"#,
            r#"{"sample_rate_hz":48001}"#,
            r#"{"buffer_seconds":0.049}"#,
            r#"{"buffer_seconds":2.01}"#,
            r#"{"device":""}"#,
            r#"{"device":"bad\u0000device"}"#,
        ] {
            let value: AudioMicrophoneElement = serde_json::from_str(bad).unwrap();
            assert!(!value.valid(), "{bad}");
        }

        // The schema sample is usable on a same-owner AudioSource whose asset
        // is empty (the microphone overrides the asset).
        let mut scene = voxy_scene::SceneGraph::new(4);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: String::new(),
                    spatial: false,
                    ..Default::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, sample.clone()).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&scene, 4).unwrap();
        assert_eq!(snapshot.sources[0].microphone, Some(sample));
        assert!(snapshot.sources[0].playback_assets.is_empty());
        assert!(snapshot.import_recipes().unwrap().is_empty());
    }

    #[test]
    fn audio_hrtf_profile_schema_documents_interpolation_and_roundtrips() {
        let schema = find_schema("game.audio-hrtf-profile.v1").expect("hrtf schema");
        assert_eq!(schema.category, "audio");
        for needle in [
            "interpolate default false",
            "identical to round 46",
            "w_near = ds / (dn + ds)",
            "0.5/0.5",
            "zero-padded",
            "lowest-index",
            "1..=64",
        ] {
            assert!(
                schema.summary.contains(needle),
                "{needle}: {}",
                schema.summary
            );
        }
        let sample: AudioHrtfProfileElement =
            serde_json::from_value(schema.sample.clone()).expect("hrtf sample parses");
        assert!(sample.valid());
        assert!(sample.enabled);
        assert!(sample.interpolate);
        assert_eq!(schema.sample["interpolate"], serde_json::json!(true));
        assert_eq!(schema.sample, serde_json::to_value(&sample).unwrap());

        // Legacy/default JSON omits interpolate and deserializes as false, and
        // the updated sample stays usable on a real same-owner listener.
        let legacy: AudioHrtfProfileElement = serde_json::from_str(
            r#"{"directions":[{"azimuth_deg":0.0,"elevation_deg":0.0,"left_taps":[1.0],"right_taps":[1.0]}]}"#,
        )
        .unwrap();
        assert!(!legacy.interpolate);
        assert!(
            !serde_json::to_string(&legacy)
                .unwrap()
                .contains("interpolate")
        );
        let mut scene = voxy_scene::SceneGraph::new(4);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(owner, AudioListener::default())
            .unwrap();
        scene.insert_component(owner, sample.clone()).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&scene, 2).unwrap();
        assert_eq!(snapshot.hrtf_profile, Some(sample));
    }

    #[test]
    fn text_effect_schemas_expose_defaults_and_roundtrip_on_same_owner_element() {
        let registry = crate::editor_component_registry().unwrap();
        let shadow = find_schema("game.ui-text-shadow.v1").unwrap();
        let outline = find_schema("game.ui-text-outline.v1").unwrap();
        for entry in [&shadow, &outline] {
            assert_eq!(entry.category, "ui");
            assert_eq!(
                registry.default_component_json(entry.schema),
                Some(entry.sample.clone()),
                "{} schema default mismatch",
                entry.schema
            );
        }
        assert_eq!(
            shadow.sample,
            serde_json::to_value(voxy_gameplay::UiTextShadow::default()).unwrap()
        );
        assert_eq!(
            outline.sample,
            serde_json::to_value(voxy_gameplay::UiTextOutline::default()).unwrap()
        );
        let mut element = find_schema("game.ui-element.v1").unwrap().sample;
        element["text"] = json!({
            "font": "interface",
            "content": "PLAY",
            "size": 20.0,
            "color": [1.0, 1.0, 1.0, 1.0]
        });
        let doc = SceneDocument {
            version: 1,
            objects: vec![SceneObject {
                id: ObjectId("menu".into()),
                parent: None,
                name: "Menu".into(),
                active: true,
                translation: [0.0; 3],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                components: BTreeMap::from([
                    ("game.ui-element.v1".into(), element),
                    (shadow.schema.into(), shadow.sample.clone()),
                    (outline.schema.into(), outline.sample.clone()),
                ]),
            }],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&loaded.graph, [100.0; 2], 8).unwrap();
        assert_eq!(
            snapshot.elements[0].text_shadow,
            Some(voxy_gameplay::UiTextShadow::default())
        );
        assert_eq!(
            snapshot.elements[0].text_outline,
            Some(voxy_gameplay::UiTextOutline::default())
        );
        assert_eq!(loaded.capture(&registry).unwrap(), doc);
    }

    #[test]
    fn text_spacing_schema_exposes_bounds_and_roundtrips_on_same_owner_element() {
        let registry = crate::editor_component_registry().unwrap();
        let entry = find_schema("game.ui-text-spacing.v1").unwrap();
        assert_eq!(entry.category, "ui");
        assert_eq!(entry.sample["line_spacing"], json!(1.25));
        assert_eq!(entry.sample["character_spacing"], json!(2.0));
        assert_eq!(entry.sample["word_spacing"], json!(1.0));
        assert!(entry.summary.contains("line_spacing"));
        assert!(entry.summary.contains("character_spacing"));
        assert!(entry.summary.contains("word_spacing"));
        assert_eq!(
            registry.default_component_json(entry.schema),
            Some(entry.sample.clone())
        );
        let spacing: voxy_gameplay::UiTextSpacing =
            serde_json::from_value(entry.sample.clone()).unwrap();
        assert!(spacing.valid());
        assert_eq!(spacing.line_spacing, 1.25);
        assert_eq!(spacing.character_spacing, 2.0);
        assert_eq!(spacing.word_spacing, 1.0);

        let mut element = find_schema("game.ui-element.v1").unwrap().sample;
        element["text"] = json!({
            "font": "interface",
            "content": "PLAY",
            "size": 20.0,
            "color": [1.0, 1.0, 1.0, 1.0]
        });
        let doc = SceneDocument {
            version: 1,
            objects: vec![SceneObject {
                id: ObjectId("menu".into()),
                parent: None,
                name: "Menu".into(),
                active: true,
                translation: [0.0; 3],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                components: BTreeMap::from([
                    ("game.ui-element.v1".into(), element),
                    (entry.schema.into(), entry.sample.clone()),
                ]),
            }],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&loaded.graph, [100.0; 2], 8).unwrap();
        assert_eq!(snapshot.elements[0].text_spacing, Some(spacing));
        assert_eq!(snapshot.elements[0].text_line_height(), 20.0 * 1.2 * 1.25);
        assert_eq!(loaded.capture(&registry).unwrap(), doc);
    }

    #[test]
    fn text_overflow_schema_exposes_defaults_and_roundtrips_on_same_owner_element() {
        let registry = crate::editor_component_registry().unwrap();
        let entry = find_schema("game.ui-text-overflow.v1").unwrap();
        assert_eq!(entry.category, "ui");
        assert_eq!(entry.sample["max_lines"], json!(2));
        assert_eq!(entry.sample["ellipsis"], json!(true));
        assert!(entry.summary.contains("max_lines"));
        assert!(entry.summary.contains("ellipsis"));
        assert!(entry.summary.contains("U+2026"));
        assert_eq!(
            registry.default_component_json(entry.schema),
            Some(entry.sample.clone())
        );
        let overflow: voxy_gameplay::UiTextOverflow =
            serde_json::from_value(entry.sample.clone()).unwrap();
        assert_eq!(overflow.max_lines, 2);
        assert!(overflow.ellipsis);
        assert!(overflow.valid());
        assert_eq!(
            voxy_gameplay::UiTextOverflow::default(),
            voxy_gameplay::UiTextOverflow {
                max_lines: 1,
                ellipsis: true
            }
        );
        let default_json = serde_json::to_value(voxy_gameplay::UiTextOverflow::default()).unwrap();
        assert_eq!(default_json, json!({"max_lines": 1, "ellipsis": true}));

        let mut element = find_schema("game.ui-element.v1").unwrap().sample;
        element["text"] = json!({
            "font": "interface",
            "content": "PLAY",
            "size": 20.0,
            "color": [1.0, 1.0, 1.0, 1.0]
        });
        let doc = SceneDocument {
            version: 1,
            objects: vec![SceneObject {
                id: ObjectId("menu".into()),
                parent: None,
                name: "Menu".into(),
                active: true,
                translation: [0.0; 3],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                components: BTreeMap::from([
                    ("game.ui-element.v1".into(), element),
                    (entry.schema.into(), entry.sample.clone()),
                ]),
            }],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&loaded.graph, [100.0; 2], 8).unwrap();
        assert_eq!(snapshot.elements[0].text_overflow, Some(overflow));
        assert_eq!(
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "PLAY"
        );
        assert_eq!(loaded.capture(&registry).unwrap(), doc);

        let mut invalid = doc.clone();
        invalid.objects[0]
            .components
            .get_mut("game.ui-text-overflow.v1")
            .unwrap()["max_lines"] = json!(17);
        let invalid = invalid.load(&registry, 8).unwrap();
        assert!(
            voxy_gameplay::extract_scene_ui(&invalid.graph, [100.0; 2], 8).is_err(),
            "max_lines 17 must reject during extraction"
        );
        let mut unknown = entry.sample.clone();
        unknown["enabled"] = json!(true);
        assert!(serde_json::from_value::<voxy_gameplay::UiTextOverflow>(unknown).is_err());
    }

    #[test]
    fn aspect_ratio_fitter_schema_exposes_defaults_and_roundtrips_on_same_owner_element() {
        let registry = crate::editor_component_registry().unwrap();
        let entry = find_schema("game.ui-aspect-ratio-fitter.v1").unwrap();
        assert_eq!(entry.category, "ui");
        let ratio = entry.sample["aspect_ratio"].as_f64().expect("aspect ratio");
        assert!((ratio - 16.0 / 9.0).abs() < 1e-5, "{ratio}");
        assert_eq!(entry.sample["mode"], json!("fit_in_parent"));
        assert!(entry.summary.contains("AspectRatioFitter"));
        assert!(entry.summary.contains("width_controls_height"));
        assert!(entry.summary.contains("height_controls_width"));
        assert!(entry.summary.contains("envelope_parent"));
        assert!(entry.summary.contains("layout groups"));
        assert_eq!(
            registry.default_component_json(entry.schema),
            Some(entry.sample.clone())
        );
        let fitter: voxy_gameplay::UiAspectRatioFitter =
            serde_json::from_value(entry.sample.clone()).unwrap();
        assert_eq!(fitter.aspect_ratio, 1.777_777_8);
        assert_eq!(fitter.mode, voxy_gameplay::UiAspectMode::FitInParent);
        assert!(fitter.valid());
        assert_eq!(
            voxy_gameplay::UiAspectRatioFitter::default(),
            voxy_gameplay::UiAspectRatioFitter {
                aspect_ratio: 1.0,
                mode: voxy_gameplay::UiAspectMode::WidthControlsHeight,
            }
        );
        assert_eq!(
            serde_json::to_value(voxy_gameplay::UiAspectRatioFitter::default()).unwrap(),
            json!({"aspect_ratio": 1.0, "mode": "width_controls_height"})
        );

        let mut element = find_schema("game.ui-element.v1").unwrap().sample;
        element["origin"] = json!([0.0, 0.0]);
        element["size"] = json!([0.25, 0.5]);
        let doc = SceneDocument {
            version: 1,
            objects: vec![SceneObject {
                id: ObjectId("menu".into()),
                parent: None,
                name: "Menu".into(),
                active: true,
                translation: [0.0; 3],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                components: BTreeMap::from([
                    ("game.ui-element.v1".into(), element),
                    (entry.schema.into(), entry.sample.clone()),
                ]),
            }],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&loaded.graph, [1000.0, 800.0], 8).unwrap();
        assert_eq!(snapshot.elements[0].aspect_ratio_fitter, Some(fitter));
        assert_eq!(snapshot.elements[0].rect, [0.0, 118.75, 1000.0, 562.5]);
        assert_eq!(
            snapshot.elements[0].clip,
            Some([0.0, 118.75, 1000.0, 562.5])
        );
        assert_eq!(loaded.capture(&registry).unwrap(), doc);

        let mut invalid = doc.clone();
        invalid.objects[0]
            .components
            .get_mut("game.ui-aspect-ratio-fitter.v1")
            .unwrap()["aspect_ratio"] = json!(0.0);
        let invalid = invalid.load(&registry, 8).unwrap();
        assert!(
            voxy_gameplay::extract_scene_ui(&invalid.graph, [1000.0, 800.0], 8).is_err(),
            "aspect_ratio 0 must reject during extraction"
        );
        let mut unknown = entry.sample.clone();
        unknown["enabled"] = json!(true);
        assert!(serde_json::from_value::<voxy_gameplay::UiAspectRatioFitter>(unknown).is_err());
    }

    #[test]
    fn text_best_fit_schema_exposes_defaults_and_roundtrips_on_same_owner_element() {
        let registry = crate::editor_component_registry().unwrap();
        let entry = find_schema("game.ui-text-best-fit.v1").unwrap();
        assert_eq!(entry.category, "ui");
        assert_eq!(entry.sample["min_size"], json!(8.0));
        assert_eq!(entry.sample["max_size"], json!(32.0));
        assert!(entry.summary.contains("resizeTextForBestFit"));
        assert!(entry.summary.contains("min_size"));
        assert!(entry.summary.contains("max_size"));
        assert_eq!(
            registry.default_component_json(entry.schema),
            Some(entry.sample.clone())
        );
        let best_fit: voxy_gameplay::UiTextBestFit =
            serde_json::from_value(entry.sample.clone()).unwrap();
        assert_eq!(best_fit, voxy_gameplay::UiTextBestFit::default());
        assert!(best_fit.valid());
        assert_eq!(
            best_fit.candidate_sizes().first(),
            Some(&32.0),
            "the default sample must expose its max size"
        );

        let mut element = find_schema("game.ui-element.v1").unwrap().sample;
        element["text"] = json!({
            "font": "interface",
            "content": "PLAY",
            "size": 20.0,
            "color": [1.0, 1.0, 1.0, 1.0]
        });
        let doc = SceneDocument {
            version: 1,
            objects: vec![SceneObject {
                id: ObjectId("menu".into()),
                parent: None,
                name: "Menu".into(),
                active: true,
                translation: [0.0; 3],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                components: BTreeMap::from([
                    ("game.ui-element.v1".into(), element.clone()),
                    (entry.schema.into(), entry.sample.clone()),
                ]),
            }],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&loaded.graph, [100.0; 2], 8).unwrap();
        assert_eq!(snapshot.elements[0].text_best_fit, Some(best_fit));
        assert_eq!(
            snapshot.elements[0].descriptor.text.as_ref().unwrap().size,
            20.0
        );
        assert_eq!(loaded.capture(&registry).unwrap(), doc);

        let mut invalid = doc.clone();
        invalid.objects[0]
            .components
            .get_mut("game.ui-text-best-fit.v1")
            .unwrap()["min_size"] = json!(40.0);
        let invalid = invalid.load(&registry, 8).unwrap();
        assert!(
            voxy_gameplay::extract_scene_ui(&invalid.graph, [100.0; 2], 8).is_err(),
            "min_size > max_size must reject during extraction"
        );
        let mut unknown = entry.sample.clone();
        unknown["enabled"] = json!(true);
        assert!(serde_json::from_value::<voxy_gameplay::UiTextBestFit>(unknown).is_err());
    }

    #[test]
    fn sprite_transition_schema_lists_state_sprites_and_applies_on_same_owner_image() {
        let registry = crate::editor_component_registry().unwrap();
        let entry = find_schema("game.ui-sprite-transition.v1").unwrap();
        assert_eq!(entry.category, "ui");
        assert_eq!(entry.sample["normal"], json!("button"));
        assert_eq!(entry.sample["hover"], json!("button_hover"));
        assert_eq!(entry.sample["pressed"], json!("button_pressed"));
        assert_eq!(entry.sample["disabled"], json!("button_disabled"));
        assert!(entry.summary.contains("sprite"));
        let transition: voxy_gameplay::UiSpriteTransition =
            serde_json::from_value(entry.sample.clone()).unwrap();
        assert!(transition.valid());

        let sprite_sample = find_schema("game.ui-sprite.v1").unwrap().sample;
        let mut element = find_schema("game.ui-element.v1").unwrap().sample;
        element["origin"] = json!([0.0, 0.0]);
        element["size"] = json!([1.0, 1.0]);
        element["action"] = json!("play");
        let mut objects = Vec::new();
        for (index, name) in [
            "button",
            "button_hover",
            "button_pressed",
            "button_disabled",
        ]
        .into_iter()
        .enumerate()
        {
            let mut sprite = sprite_sample.clone();
            sprite["name"] = json!(name);
            sprite["uv_min"] = json!([index as f32 * 0.25, 0.0]);
            sprite["uv_max"] = json!([(index as f32 + 1.0) * 0.25, 1.0]);
            objects.push(SceneObject {
                id: ObjectId(format!("sprite_{index}")),
                parent: None,
                name: name.into(),
                active: true,
                translation: [0.0; 3],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                components: BTreeMap::from([("game.ui-sprite.v1".into(), sprite)]),
            });
        }
        objects.push(SceneObject {
            id: ObjectId("menu".into()),
            parent: None,
            name: "Menu".into(),
            active: true,
            translation: [0.0; 3],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            components: BTreeMap::from([
                ("game.ui-element.v1".into(), element),
                (
                    "game.ui-image.v1".into(),
                    find_schema("game.ui-image.v1").unwrap().sample,
                ),
                (entry.schema.into(), entry.sample.clone()),
            ]),
        });
        objects.sort_by(|left, right| left.id.0.cmp(&right.id.0));
        let doc = SceneDocument {
            version: 1,
            objects,
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let mut ui = voxy_gameplay::SceneUiRuntime::new(8);
        ui.refresh(&loaded.graph, [100.0; 2]).unwrap();
        let authored_texture = ui.snapshot().unwrap().elements[0]
            .image
            .as_ref()
            .unwrap()
            .texture
            .clone();
        ui.pointer_move(Some([50.0; 2]));
        let image = ui.snapshot().unwrap().elements[0].image.as_ref().unwrap();
        assert_eq!(image.uv_max, [0.5, 1.0]);
        assert_eq!(image.borders, [8.0; 4]);
        assert_eq!(image.source_size, Some([64.0, 64.0]));
        assert_eq!(image.texture, authored_texture);
        let owner = ui.snapshot().unwrap().elements[0].owner;
        assert_eq!(ui.sprite_transition_sprite(owner), Some("button_hover"));
        assert_eq!(loaded.capture(&registry).unwrap(), doc);
    }

    #[test]
    fn ui_text_input_schema_documents_placeholder_read_only_content_type_and_character_limit() {
        let schema = find_schema("game.ui-text-input.v1").expect("text input schema");
        assert_eq!(schema.category, "ui");
        assert_eq!(schema.sample["text"], json!(""));
        assert_eq!(schema.sample["max_bytes"], json!(256));
        assert_eq!(schema.sample["placeholder"], json!("Enter amount"));
        assert_eq!(schema.sample["content_type"], json!("integer_number"));
        assert_eq!(schema.sample["character_limit"], json!(8));
        let placeholder_color = schema.sample["placeholder_color"].as_array().unwrap();
        assert_eq!(placeholder_color.len(), 4);
        for (value, expected) in placeholder_color.iter().zip([0.72, 0.76, 0.82, 0.65]) {
            assert!(
                (value.as_f64().unwrap() - expected).abs() < 1e-6,
                "{placeholder_color:?}"
            );
        }
        assert!(
            schema.sample.get("read_only").is_none(),
            "default read_only stays omitted from the sample"
        );
        assert!(schema.summary.contains("placeholder"));
        assert!(schema.summary.contains("read_only"));
        assert!(schema.summary.contains("content_type"));
        assert!(schema.summary.contains("character_limit"));
        assert!(schema.summary.contains("line_type"));
        assert!(schema.summary.contains("multi_line_newline"));
        assert!(schema.summary.contains("multi_line_submit"));
        assert!(schema.summary.contains("Unicode scalars"));
        assert!(schema.summary.contains("4096"));
        for content_type in [
            "standard",
            "password",
            "integer_number",
            "decimal_number",
            "alphanumeric",
            "email_address",
        ] {
            assert!(
                schema.summary.contains(content_type),
                "summary must document content_type {content_type}"
            );
        }
        let legacy: voxy_gameplay::UiTextInput =
            serde_json::from_str(r#"{"text":"Pilot","max_bytes":64}"#).unwrap();
        assert!(legacy.valid());
        assert_eq!(
            legacy.content_type,
            voxy_gameplay::UiTextInputContentType::Standard
        );
        assert_eq!(
            serde_json::to_string(&legacy).unwrap(),
            r#"{"text":"Pilot","max_bytes":64}"#
        );
        let roundtrip: voxy_gameplay::UiTextInput =
            serde_json::from_value(schema.sample.clone()).unwrap();
        assert_eq!(roundtrip.placeholder.as_deref(), Some("Enter amount"));
        assert_eq!(
            roundtrip.content_type,
            voxy_gameplay::UiTextInputContentType::IntegerNumber
        );
        assert_eq!(roundtrip.character_limit, Some(8));
        assert_eq!(
            roundtrip.line_type,
            voxy_gameplay::UiTextInputLineType::MultiLineNewline
        );
        assert!(!roundtrip.read_only);
        assert_eq!(roundtrip.placeholder_color, [0.72, 0.76, 0.82, 0.65]);
        assert!(roundtrip.valid());
        for invalid in [0, 4097] {
            let mut tampered = schema.sample.clone();
            tampered["character_limit"] = json!(invalid);
            let parsed: voxy_gameplay::UiTextInput =
                serde_json::from_value(tampered).expect("bounds are semantic validation");
            assert!(
                !parsed.valid(),
                "character_limit={invalid} must be rejected by valid()"
            );
        }
        assert!(
            serde_json::from_value::<voxy_gameplay::UiTextInput>(json!({
                "text": "",
                "max_bytes": 16,
                "content_type": "not_a_content_type"
            }))
            .is_err(),
            "invalid content_type is rejected by the serde codec"
        );
    }

    #[test]
    fn ui_scroll_schema_documents_inertia_and_elasticity_with_legacy_defaults() {
        let schema = find_schema("game.ui-scroll.v1").expect("ui scroll schema");
        assert_eq!(schema.category, "ui");
        assert_eq!(schema.sample["inertia"], json!(true));
        assert_eq!(schema.sample["deceleration_rate"], json!(0.5));
        assert_eq!(schema.sample["elasticity"], json!(0.5));
        assert!(schema.summary.contains("inertia"));
        assert!(schema.summary.contains("deceleration_rate"));
        assert!(schema.summary.contains("elasticity"));
        assert!(schema.summary.contains("100 logical px"));
        let roundtrip: voxy_gameplay::UiScroll =
            serde_json::from_value(schema.sample.clone()).unwrap();
        assert!(roundtrip.valid());
        assert!(roundtrip.inertia);
        assert_eq!(roundtrip.deceleration_rate, 0.5);
        assert_eq!(roundtrip.elasticity, 0.5);

        // Legacy payloads without the opt-in fields keep the instant-stop
        // behavior and serialize back unchanged.
        let legacy: voxy_gameplay::UiScroll =
            serde_json::from_str(r#"{"offset":[1.0,2.0],"zoom":1.5}"#).unwrap();
        assert_eq!(
            legacy,
            voxy_gameplay::UiScroll {
                offset: [1.0, 2.0],
                zoom: 1.5,
                ..Default::default()
            }
        );
        assert!(!legacy.inertia);
        assert_eq!(
            legacy.deceleration_rate,
            voxy_gameplay::UI_SCROLL_DEFAULT_DECELERATION_RATE
        );
        assert_eq!(legacy.elasticity, 0.0);
        assert_eq!(
            serde_json::to_string(&legacy).unwrap(),
            r#"{"offset":[1.0,2.0],"zoom":1.5}"#
        );
        let elastic: voxy_gameplay::UiScroll =
            serde_json::from_str(r#"{"elasticity":0.25}"#).unwrap();
        assert_eq!(elastic.elasticity, 0.25);
        assert_eq!(
            serde_json::to_string(&elastic).unwrap(),
            r#"{"offset":[0.0,0.0],"zoom":1.0,"elasticity":0.25}"#
        );
        assert_eq!(
            voxy_gameplay::UI_SCROLL_MAX_OVERSCROLL,
            100.0,
            "schema summary documents the 100 logical px overscroll cap"
        );
        let mut invalid = schema.sample.clone();
        invalid["deceleration_rate"] = json!(1.5);
        assert!(
            !serde_json::from_value::<voxy_gameplay::UiScroll>(invalid)
                .unwrap()
                .valid()
        );
        for elasticity in [-0.01, 1.01] {
            let mut invalid = schema.sample.clone();
            invalid["elasticity"] = json!(elasticity);
            assert!(
                !serde_json::from_value::<voxy_gameplay::UiScroll>(invalid)
                    .unwrap()
                    .valid(),
                "elasticity={elasticity} must be rejected"
            );
        }
        for elasticity in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let invalid = voxy_gameplay::UiScroll {
                elasticity,
                ..Default::default()
            };
            assert!(!invalid.valid(), "elasticity={elasticity} must be rejected");
        }
    }

    #[test]
    fn ui_image_and_video_schemas_expose_aspect_fit_fields() {
        let image = find_schema("game.ui-image.v1").expect("ui image schema");
        assert_eq!(image.sample["aspect_fit"], json!("fit_inside"));
        let ratio = image.sample["aspect_ratio"].as_f64().expect("aspect ratio");
        assert!((ratio - 16.0 / 9.0).abs() < 1e-5, "{ratio}");
        assert!(image.summary.contains("aspect_fit"));
        assert!(image.summary.contains("aspect_ratio"));
        let parsed: voxy_gameplay::UiImage = serde_json::from_value(image.sample).unwrap();
        assert!(parsed.valid());
        assert_eq!(
            parsed.aspect_fit,
            Some(voxy_gameplay::UiImageAspectFit::FitInside)
        );

        let video = find_schema("game.video-player.v1").expect("video player schema");
        assert_eq!(video.sample["aspect_ratio"], json!("fit_inside"));
        assert_eq!(video.sample["source_size"], json!([1280.0, 720.0]));
        assert!(video.summary.contains("aspect_ratio"));
        assert!(video.summary.contains("source_size"));
        let parsed: voxy_gameplay::VideoPlayerElement =
            serde_json::from_value(video.sample).unwrap();
        assert!(parsed.valid());
        assert_eq!(
            parsed.aspect_ratio,
            voxy_gameplay::VideoAspectRatio::FitInside
        );
        assert_eq!(parsed.source_size, Some([1280.0, 720.0]));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers every authored video metadata field and both sample shapes"
    )]
    fn video_player_schema_documents_metadata_and_keeps_legacy_sample() {
        let schema = find_schema("game.video-player.v1").expect("video player schema");
        for token in [
            "render_mode",
            "time_reference",
            "wait_for_first_frame",
            "skip_on_drop",
            "api_only",
            "render_texture",
            "material_override",
            "camera_far_plane",
            "camera_near_plane",
            "freerun",
            "internal_time",
            "external_time",
            "audio_output_mode",
            "audio_source",
            "direct",
            "audio_track_count",
            "controlled_audio_track_count",
            "controlled_audio_tracks",
            "mute",
            "volume",
        ] {
            assert!(
                schema.summary.contains(token),
                "video schema summary misses {token}"
            );
        }
        // The shipped sample stays the legacy descriptor shape: default
        // metadata is omitted and the parsed sample re-serializes unchanged.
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
                schema.sample.get(key).is_none(),
                "video sample must omit default {key}"
            );
        }
        let parsed: voxy_gameplay::VideoPlayerElement =
            serde_json::from_value(schema.sample.clone()).unwrap();
        assert!(parsed.valid());
        assert_eq!(parsed.render_mode, voxy_gameplay::VideoRenderMode::ApiOnly);
        assert_eq!(
            parsed.time_reference,
            voxy_gameplay::VideoTimeReference::Freerun
        );
        assert!(!parsed.wait_for_first_frame);
        assert!(parsed.skip_on_drop);
        assert_eq!(
            parsed.audio_output_mode,
            voxy_gameplay::VideoAudioOutputMode::None
        );
        assert_eq!(parsed.audio_track_count, 0);
        assert_eq!(parsed.controlled_audio_track_count, 0);
        assert!(parsed.controlled_audio_tracks.is_empty());
        assert!(!parsed.mute);
        assert_eq!(parsed.volume, 1.0);
        assert_eq!(serde_json::to_value(&parsed).unwrap(), schema.sample);

        // Non-default metadata is valid descriptor JSON for the schema.
        let mut metadata = schema.sample.clone();
        metadata["render_mode"] = json!("camera_near_plane");
        metadata["time_reference"] = json!("external_time");
        metadata["wait_for_first_frame"] = json!(true);
        metadata["skip_on_drop"] = json!(false);
        metadata["audio_output_mode"] = json!("direct");
        metadata["audio_track_count"] = json!(2);
        metadata["controlled_audio_track_count"] = json!(2);
        metadata["controlled_audio_tracks"] = json!([1, 0]);
        metadata["mute"] = json!(true);
        metadata["volume"] = json!(0.75);
        let parsed: voxy_gameplay::VideoPlayerElement =
            serde_json::from_value(metadata.clone()).unwrap();
        assert!(parsed.valid());
        assert_eq!(
            parsed.render_mode,
            voxy_gameplay::VideoRenderMode::CameraNearPlane
        );
        assert_eq!(
            parsed.time_reference,
            voxy_gameplay::VideoTimeReference::ExternalTime
        );
        assert!(parsed.wait_for_first_frame);
        assert!(!parsed.skip_on_drop);
        assert_eq!(
            parsed.audio_output_mode,
            voxy_gameplay::VideoAudioOutputMode::Direct
        );
        assert_eq!(parsed.audio_track_count, 2);
        assert_eq!(parsed.controlled_audio_track_count, 2);
        assert_eq!(parsed.controlled_audio_tracks, vec![1, 0]);
        assert!(parsed.mute);
        assert_eq!(parsed.volume, 0.75);
        assert_eq!(
            serde_json::to_value(&parsed).unwrap(),
            metadata,
            "non-default metadata must round-trip through the schema sample"
        );
    }

    #[test]
    fn video_sprite_sheet_schema_roundtrips_without_frames() {
        let schema = find_schema("game.video-player.v1").expect("video player schema");
        assert!(schema.summary.contains("sheet"));
        assert!(schema.summary.contains("columns"));
        assert!(schema.summary.contains("uv_min"));
        // The catalog's shipped sample stays the legacy frame list.
        assert!(schema.sample.get("sheet").is_none());
        assert!(schema.sample["frames"].is_array());

        let mut sample = schema.sample.clone();
        sample.as_object_mut().unwrap().remove("frames");
        sample["sheet"] = json!({
            "texture": "ui/atlas",
            "columns": 4,
            "rows": 2,
            "frame_count": 7,
        });
        let parsed: voxy_gameplay::VideoPlayerElement =
            serde_json::from_value(sample.clone()).expect("sheet sample parses");
        assert!(parsed.valid());
        assert!(parsed.frames.is_empty());
        assert_eq!(parsed.frame_count(), 7);
        assert_eq!(
            parsed.sheet.as_ref().unwrap().frame_uv(6),
            Some([[0.5, 0.5], [0.75, 1.0]])
        );
        let encoded = serde_json::to_value(&parsed).unwrap();
        assert!(encoded.get("frames").is_none());
        assert_eq!(encoded["sheet"], sample["sheet"]);
        assert_eq!(
            serde_json::from_value::<voxy_gameplay::VideoPlayerElement>(encoded.clone()).unwrap(),
            parsed
        );

        // The registered scene codec round-trips the sheet descriptor and
        // drops the omitted (ignored) frame list.
        let registry = crate::editor_component_registry().unwrap();
        let mut components = BTreeMap::new();
        components.insert("game.video-player.v1".to_owned(), encoded);
        let doc = SceneDocument {
            version: 1,
            objects: vec![
                SceneObject {
                    id: ObjectId("target".into()),
                    parent: None,
                    name: "target".into(),
                    active: true,
                    translation: [0.0, 0.0, 0.0],
                    precise_translation_bits: None,
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0, 1.0, 1.0],
                    components: BTreeMap::new(),
                },
                SceneObject {
                    id: ObjectId("owner".into()),
                    parent: None,
                    name: "owner".into(),
                    active: true,
                    translation: [1.0, 0.0, 0.0],
                    precise_translation_bits: None,
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0, 1.0, 1.0],
                    components,
                },
            ],
        };
        let loaded = doc
            .load(&registry, 8)
            .expect("sheet sample codec roundtrip");
        let captured = loaded.capture(&registry).unwrap();
        let owner = captured
            .objects
            .iter()
            .find(|object| object.id.0 == "owner")
            .expect("owner object captured");
        let video = &owner.components["game.video-player.v1"];
        assert!(video.get("frames").is_none());
        assert_eq!(video["sheet"], sample["sheet"]);
    }

    #[test]
    fn video_schema_documents_the_gif_auto_grid_atlas_workflow() {
        let schema = find_schema("game.video-player.v1").expect("video player schema");
        for token in [
            "GIF",
            "auto grid",
            "ceil(sqrt",
            "1 -> 1x1",
            "5 -> 3x2",
            "7 -> 3x3",
            "ui/clip.gif",
            "delays",
            "240",
            "frame_width",
            "average rate",
        ] {
            assert!(
                schema.summary.contains(token),
                "video schema summary misses GIF workflow token {token}"
            );
        }
        // A 5-frame GIF auto grid is 3x2; its sheet descriptor is valid and
        // uses the same row-major row/UV mapping as any other sheet.
        let mut sample = schema.sample.clone();
        sample.as_object_mut().unwrap().remove("frames");
        sample["frames_per_second"] = json!(20.0);
        sample["source_size"] = json!([2.0, 2.0]);
        sample["sheet"] = json!({
            "texture": "ui/clip.gif",
            "columns": 3,
            "rows": 2,
            "frame_count": 5,
        });
        let parsed: voxy_gameplay::VideoPlayerElement =
            serde_json::from_value(sample).expect("GIF sheet sample parses");
        assert!(parsed.valid());
        assert!(parsed.frames.is_empty());
        assert_eq!(parsed.frame_count(), 5);
        assert_eq!(
            parsed.sheet.as_ref().unwrap().frame_uv(4),
            Some([[1.0 / 3.0, 0.5], [2.0 / 3.0, 1.0]])
        );
        assert_eq!(parsed.source_size, Some([2.0, 2.0]));
    }

    #[test]
    fn navmesh_schemas_expose_defaults_and_validate_references_and_geometry() {
        let registry = crate::editor_component_registry().unwrap();
        let polygon = find_schema("game.nav-polygon.v1").unwrap();
        let link = find_schema("game.nav-mesh-link.v1").unwrap();
        let destination = find_schema("game.npc-nav-mesh-destination.v1").unwrap();
        for entry in [&polygon, &link, &destination] {
            assert_eq!(
                registry.default_component_json(entry.schema),
                Some(entry.sample.clone()),
                "{} schema default mismatch",
                entry.schema
            );
        }
        let object = |id: &str, components: BTreeMap<String, Value>| SceneObject {
            id: ObjectId(id.into()),
            parent: None,
            name: id.into(),
            active: true,
            translation: [0.0, 0.0, 0.0],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
            components,
        };
        let mut target_components = BTreeMap::new();
        target_components.insert(polygon.schema.into(), polygon.sample.clone());
        let mut owner_components = BTreeMap::new();
        owner_components.insert(polygon.schema.into(), polygon.sample.clone());
        owner_components.insert(link.schema.into(), link.sample.clone());
        owner_components.insert(destination.schema.into(), destination.sample.clone());
        let doc = SceneDocument {
            version: 1,
            objects: vec![
                object("target", target_components.clone()),
                object("owner", owner_components.clone()),
            ],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap();
        let mesh =
            voxy_gameplay::SceneNavMesh::build(&loaded.graph, |id| loaded.resolve(id)).unwrap();
        assert_eq!(mesh.polygon_count(), 2);
        assert_eq!(mesh.link_count(), 1);
        let fields = crate::component_fields::fields(&doc.objects[1]).unwrap();
        for path in [
            "/goal/0",
            "/goal/1",
            "/goal/2",
            "/from",
            "/to",
            "/midpoint/0",
            "/cost",
            "/bidirectional",
            "/vertices/0/0",
        ] {
            assert!(
                fields.iter().any(|field| field.path == path),
                "generic Components inspector misses {path}"
            );
        }

        let mut missing_target_link = link.sample.clone();
        missing_target_link["to"] = json!("ghost");
        let mut broken_owner = owner_components;
        broken_owner.insert(link.schema.into(), missing_target_link);
        let broken = SceneDocument {
            version: 1,
            objects: vec![
                object("target", target_components),
                object("owner", broken_owner),
            ],
        };
        let error = broken.load(&registry, 8).unwrap_err();
        assert!(error.to_string().contains("ghost"), "{error}");

        let mut concave = polygon.sample.clone();
        concave["vertices"][2] = json!([0.25, 0.0, 0.25]);
        let mut invalid_components = BTreeMap::new();
        invalid_components.insert(polygon.schema.into(), concave);
        let invalid = SceneDocument {
            version: 1,
            objects: vec![object("owner", invalid_components)],
        };
        let loaded = invalid.load(&registry, 8).unwrap();
        let error = voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap_err();
        assert!(error.to_string().contains("game.nav-polygon.v1"), "{error}");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers schema default/legacy/roundtrip plus wet/damping/pre-delay/falloff validation"
    )]
    fn audio_reverb_schema_defaults_validate_and_roundtrip() {
        let registry = crate::editor_component_registry().unwrap();
        let schema = find_schema("game.audio-reverb.v1").expect("reverb schema");
        assert_eq!(schema.category, "audio");
        let descriptor = AudioReverb::default();
        assert_eq!(schema.sample, serde_json::to_value(descriptor).unwrap());
        assert_eq!(
            registry.default_component_json(schema.schema),
            Some(schema.sample.clone())
        );
        let object = |components: BTreeMap<String, Value>| SceneObject {
            id: ObjectId("owner".into()),
            parent: None,
            name: "owner".into(),
            active: true,
            translation: [0.0, 0.0, 0.0],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
            components,
        };
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), schema.sample.clone());
        components.insert("game.audio-listener.v1".into(), json!({}));
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        let settings = snapshot.reverb.expect("reverb extracted");
        assert_eq!(settings.wet, descriptor.wet);
        assert_eq!(settings.damping, descriptor.damping);
        assert_eq!(settings.pre_delay, descriptor.pre_delay);
        assert!(settings.rt60_seconds > 0.0);
        let mut invalid = schema.sample.clone();
        invalid["wet"] = json!(1.5);
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), invalid);
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let error = voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap_err();
        assert!(
            error.to_string().contains("game.audio-reverb.v1"),
            "{error}"
        );
        let mut invalid = schema.sample.clone();
        invalid["damping"] = json!(1.5);
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), invalid);
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let error = voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap_err();
        assert!(
            error.to_string().contains("game.audio-reverb.v1"),
            "{error}"
        );
        let mut invalid = schema.sample.clone();
        invalid["pre_delay"] = json!(0.26);
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), invalid);
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let error = voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap_err();
        assert!(
            error.to_string().contains("game.audio-reverb.v1"),
            "{error}"
        );
        let mut invalid = schema.sample.clone();
        invalid["falloff"] = json!(101.0);
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), invalid);
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let error = voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap_err();
        assert!(
            error.to_string().contains("game.audio-reverb.v1"),
            "{error}"
        );
        // Legacy scenes without damping/pre-delay/falloff deserialize as 0.0.
        let mut legacy_sample = schema.sample;
        {
            let fields = legacy_sample.as_object_mut().unwrap();
            fields.remove("damping");
            fields.remove("pre_delay");
            fields.remove("falloff");
        }
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), legacy_sample);
        components.insert("game.audio-listener.v1".into(), json!({}));
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        let settings = snapshot.reverb.expect("legacy reverb extracted");
        assert_eq!(settings.damping, 0.0);
        assert_eq!(settings.pre_delay, 0.0);
        assert_eq!(settings.wet, descriptor.wet);
    }

    #[test]
    fn audio_reverb_preset_schema_accepts_preset_only_overrides_and_roundtrips() {
        let registry = crate::editor_component_registry().unwrap();
        let schema = find_schema("game.audio-reverb.v1").expect("reverb schema");
        assert!(schema.summary.contains("AudioReverbZone preset"));
        assert!(schema.summary.contains("overrides every raw field"));
        assert!(schema.summary.contains("padded_cell"));
        assert!(schema.summary.contains("{\"preset\":\"cave\"}"));
        assert!(schema.sample.get("preset").is_none());
        let object = |components: BTreeMap<String, Value>| SceneObject {
            id: ObjectId("owner".into()),
            parent: None,
            name: "owner".into(),
            active: true,
            translation: [0.0, 0.0, 0.0],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
            components,
        };
        let expected = AudioReverb::from_preset(voxy_gameplay::AudioReverbPreset::Cave)
            .settings()
            .unwrap();
        // Preset-only object: omitted raw fields are filled from the preset row.
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), json!({"preset": "cave"}));
        components.insert("game.audio-listener.v1".into(), json!({}));
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        assert_eq!(snapshot.reverb, Some(expected));
        assert_eq!(snapshot.reverb.unwrap().wet, 0.141);
        let saved = loaded.capture(&registry).unwrap();
        assert_eq!(
            saved.objects[0].components[schema.schema]["preset"],
            json!("cave")
        );
        assert_eq!(
            saved.objects[0].components[schema.schema]["room_size"],
            serde_json::to_value([11.4_f32; 3]).unwrap()
        );
        let reloaded = saved.load(&registry, 8).unwrap();
        let restored = voxy_gameplay::extract_scene_audio(&reloaded.graph, 8).unwrap();
        assert_eq!(restored.reverb, Some(expected));
        // A preset overrides even out-of-range raw fields, including validation.
        let mut components = BTreeMap::new();
        components.insert(
            schema.schema.into(),
            json!({"preset": "cave", "wet": 1.5, "room_size": [0.5, 0.5, 0.5]}),
        );
        components.insert("game.audio-listener.v1".into(), json!({}));
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        assert_eq!(snapshot.reverb, Some(expected));
        // Unknown preset names are rejected at decode time.
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), json!({"preset": "cathedral"}));
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let error = doc.load(&registry, 8).unwrap_err().to_string();
        assert!(
            error.contains("unknown variant") || error.contains("preset"),
            "{error}"
        );
    }

    #[test]
    fn audio_reverb_filter_preset_schema_accepts_preset_only_overrides_and_roundtrips() {
        let registry = crate::editor_component_registry().unwrap();
        let schema = find_schema("game.audio-reverb-filter.v1").expect("reverb filter schema");
        assert_eq!(schema.category, "audio");
        assert!(schema.summary.contains("AudioReverbFilter preset"));
        assert!(schema.summary.contains("overrides every raw field"));
        assert!(schema.summary.contains("padded_cell"));
        assert!(schema.summary.contains("{\"preset\":\"cave\"}"));
        assert_eq!(schema.sample, json!({ "preset": "cave" }));
        assert_eq!(
            registry.default_component_json(schema.schema),
            Some(schema.sample.clone())
        );
        let object = |components: BTreeMap<String, Value>| SceneObject {
            id: ObjectId("owner".into()),
            parent: None,
            name: "owner".into(),
            active: true,
            translation: [0.0, 0.0, 0.0],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
            components,
        };
        let source_sample = find_schema("game.audio-source.v1").unwrap().sample;
        let expected =
            AudioReverbFilter::from_preset(voxy_gameplay::AudioReverbPreset::Cave).settings();
        let build = |filter: Value| SceneDocument {
            version: 1,
            objects: vec![object(BTreeMap::from([
                (schema.schema.into(), filter),
                ("game.audio-source.v1".into(), source_sample.clone()),
                ("game.audio-listener.v1".into(), json!({})),
            ]))],
        };
        // The preset-only catalog sample loads, validates and extracts the
        // documented Cave effective row.
        let doc = build(schema.sample.clone());
        let loaded = doc.load(&registry, 8).unwrap();
        voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        assert_eq!(snapshot.sources[0].filters.reverb_filter, Some(expected));
        assert!(!snapshot.sources[0].filters.is_bypass());
        let saved = loaded.capture(&registry).unwrap();
        let saved_filter = &saved.objects[0].components[schema.schema];
        assert_eq!(saved_filter["preset"], json!("cave"));
        assert_eq!(
            saved_filter["decay_time"],
            serde_json::to_value(expected.decay_time).unwrap()
        );
        assert_eq!(
            saved_filter["reverb_level"],
            serde_json::to_value(expected.reverb_level).unwrap()
        );
        let reloaded = saved.load(&registry, 8).unwrap();
        assert_eq!(
            voxy_gameplay::extract_scene_audio(&reloaded.graph, 8)
                .unwrap()
                .sources[0]
                .filters
                .reverb_filter,
            Some(expected)
        );
        // A preset overrides even out-of-range raw fields, including validation.
        let overridden = build(json!({
            "preset": "cave",
            "decay_time": 0.0,
            "room": 5.0,
            "density": 101.0
        }));
        let loaded = overridden.load(&registry, 8).unwrap();
        voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap();
        assert_eq!(
            voxy_gameplay::extract_scene_audio(&loaded.graph, 8)
                .unwrap()
                .sources[0]
                .filters
                .reverb_filter,
            Some(expected)
        );
        // Unknown preset names are rejected at decode time.
        let error = build(json!({"preset": "cathedral"}))
            .load(&registry, 8)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("unknown variant") || error.contains("preset"),
            "{error}"
        );
        // Legacy raw documents still require every field.
        let error = build(json!({"dry_level": 1.0}))
            .load(&registry, 8)
            .unwrap_err()
            .to_string();
        assert!(error.contains("missing field"), "{error}");
    }

    #[test]
    fn audio_listener_schema_defaults_validate_atmosphere_and_roundtrip() {
        let registry = crate::editor_component_registry().unwrap();
        let schema = find_schema("game.audio-listener.v1").expect("listener schema");
        assert_eq!(schema.category, "audio");
        assert!(schema.summary.contains("temperature"));
        assert!(schema.summary.contains("humidity"));
        assert!(schema.summary.contains("pressure"));
        assert!(schema.summary.contains("velocity_update_mode"));
        assert!(schema.sample.get("velocity_update_mode").is_none());
        let descriptor = AudioListener::default();
        assert_eq!(schema.sample, serde_json::to_value(descriptor).unwrap());
        assert_eq!(
            registry.default_component_json(schema.schema),
            Some(schema.sample.clone())
        );
        let object = |components: BTreeMap<String, Value>| SceneObject {
            id: ObjectId("owner".into()),
            parent: None,
            name: "owner".into(),
            active: true,
            translation: [0.0, 0.0, 0.0],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
            components,
        };
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), schema.sample.clone());
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        let listener = snapshot.listener.expect("listener extracted");
        assert_eq!(listener.temperature_c, 20.0);
        assert_eq!(listener.humidity_percent, 50.0);
        assert_eq!(listener.pressure_kpa, 101.325);
        // Legacy empty listener object restores the same defaults.
        let mut components = BTreeMap::new();
        components.insert("game.audio-listener.v1".into(), json!({}));
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        let legacy = snapshot.listener.expect("legacy listener extracted");
        assert_eq!(legacy.temperature_c, 20.0);
        assert_eq!(legacy.humidity_percent, 50.0);
        assert_eq!(legacy.pressure_kpa, 101.325);
        assert_eq!(
            legacy.velocity_update_mode,
            voxy_gameplay::AudioVelocityUpdateMode::Auto
        );
        let mut fixed_sample = schema.sample.clone();
        fixed_sample["velocity_update_mode"] = json!("fixed_update");
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), fixed_sample);
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        assert_eq!(
            snapshot.listener.unwrap().velocity_update_mode,
            voxy_gameplay::AudioVelocityUpdateMode::FixedUpdate
        );
        for (field, invalid) in [
            ("temperature_c", json!(-51.0)),
            ("temperature_c", json!(61.0)),
            ("humidity_percent", json!(-1.0)),
            ("humidity_percent", json!(101.0)),
            ("pressure_kpa", json!(49.0)),
            ("pressure_kpa", json!(111.0)),
        ] {
            let mut bad = schema.sample.clone();
            bad[field] = invalid;
            let mut components = BTreeMap::new();
            components.insert(schema.schema.into(), bad);
            let doc = SceneDocument {
                version: 1,
                objects: vec![object(components)],
            };
            let loaded = doc.load(&registry, 8).unwrap();
            let error = voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap_err();
            assert!(
                error.to_string().contains("game.audio-listener.v1"),
                "{field}: {error}"
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers source schema sample defaults, roundtrip and validation"
    )]
    fn audio_source_schema_defaults_validate_reverb_send_and_roundtrip() {
        let registry = crate::editor_component_registry().unwrap();
        let schema = find_schema("game.audio-source.v1").expect("source schema");
        assert_eq!(schema.category, "audio");
        assert!(schema.summary.contains("reverb send"));
        assert!(schema.summary.contains("bypass_effects"));
        for field in [
            "rolloff_factor",
            "min_volume",
            "max_volume",
            "velocity_update_mode",
            "reverb_zone_mix",
            "bypass_reverb_zones",
            "bypass_listener_effects",
        ] {
            assert!(
                schema.summary.contains(field),
                "{field}: {}",
                schema.summary
            );
            assert!(schema.sample.get(field).is_none(), "{field}");
        }
        for field in [
            "rolloff_mode",
            "rolloff_custom_curve",
            "spatialize",
            "spatialize_post_effects",
        ] {
            assert!(
                schema.summary.contains(field),
                "{field}: {}",
                schema.summary
            );
            assert!(schema.sample.get(field).is_some(), "{field}");
        }
        assert_eq!(schema.sample["rolloff_mode"], json!("custom"));
        assert_eq!(
            schema.sample["rolloff_custom_curve"],
            json!([1.0, 0.5, 0.0])
        );
        assert_eq!(schema.sample["spatialize"], json!(true));
        assert_eq!(schema.sample["spatialize_post_effects"], json!(true));
        assert_eq!(
            schema.sample,
            serde_json::to_value(AudioSource {
                asset: "sound".into(),
                import_settings: None,
                bus: 0,
                gain: 1.0,
                looping: false,
                spatial: true,
                spatialize: true,
                spatialize_post_effects: true,
                near: 1.0,
                far: 20.0,
                reverb_send: 1.0,
                rolloff_mode: AudioRolloffMode::Custom,
                rolloff_custom_curve: vec![1.0, 0.5, 0.0],
                ..Default::default()
            })
            .unwrap()
        );
        let object = |components: BTreeMap<String, Value>| SceneObject {
            id: ObjectId("owner".into()),
            parent: None,
            name: "owner".into(),
            active: true,
            translation: [0.0, 0.0, 0.0],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
            components,
        };
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), schema.sample.clone());
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        assert_eq!(snapshot.sources[0].reverb_send, 1.0);
        assert_eq!(
            snapshot.sources[0].descriptor.rolloff_mode,
            AudioRolloffMode::Custom
        );
        assert_eq!(
            snapshot.sources[0].descriptor.rolloff_custom_curve,
            vec![1.0, 0.5, 0.0]
        );
        assert!(snapshot.sources[0].descriptor.spatialize);
        assert!(snapshot.sources[0].descriptor.spatialize_post_effects);
        // Legacy source without reverb_send restores the full legacy send.
        let mut legacy_sample = schema.sample.clone();
        legacy_sample.as_object_mut().unwrap().remove("reverb_send");
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), legacy_sample.clone());
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        assert_eq!(snapshot.sources[0].reverb_send, 1.0);
        // play_on_awake defaults to true and is omitted from legacy samples.
        assert!(schema.summary.contains("play_on_awake"));
        assert!(schema.sample.get("play_on_awake").is_none());
        assert!(snapshot.sources[0].descriptor.play_on_awake);
        let mut sleeping_sample = schema.sample.clone();
        sleeping_sample["play_on_awake"] = json!(false);
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), sleeping_sample);
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        assert!(!snapshot.sources[0].descriptor.play_on_awake);
        // ignore_listener_pause / ignore_listener_volume default to false and
        // are omitted from legacy JSON; true is extracted into the descriptor.
        assert!(schema.summary.contains("ignore_listener_pause"));
        assert!(schema.summary.contains("ignore_listener_volume"));
        assert!(schema.sample.get("ignore_listener_pause").is_none());
        assert!(schema.sample.get("ignore_listener_volume").is_none());
        let mut ignoring_sample = schema.sample.clone();
        ignoring_sample["ignore_listener_pause"] = json!(true);
        ignoring_sample["ignore_listener_volume"] = json!(true);
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), ignoring_sample);
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        assert!(snapshot.sources[0].descriptor.ignore_listener_pause);
        assert!(snapshot.sources[0].descriptor.ignore_listener_volume);
        // Reverb zone mix and bypass flags default to 1.0 / false / false,
        // are omitted from legacy JSON and extract into descriptor + snapshot.
        assert_eq!(snapshot.sources[0].descriptor.reverb_zone_mix, 1.0);
        assert!(!snapshot.sources[0].descriptor.bypass_reverb_zones);
        assert!(!snapshot.sources[0].descriptor.bypass_listener_effects);
        assert_eq!(snapshot.sources[0].effective_reverb_send, 1.0);
        let mut reverb_sample = schema.sample.clone();
        reverb_sample["reverb_zone_mix"] = json!(0.5);
        reverb_sample["bypass_reverb_zones"] = json!(true);
        reverb_sample["bypass_listener_effects"] = json!(true);
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), reverb_sample);
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        assert_eq!(snapshot.sources[0].descriptor.reverb_zone_mix, 0.5);
        assert!(snapshot.sources[0].descriptor.bypass_reverb_zones);
        assert!(snapshot.sources[0].descriptor.bypass_listener_effects);
        assert_eq!(snapshot.sources[0].effective_reverb_send, 0.0);
        for invalid in [json!(-0.1), json!(1.1)] {
            let mut bad = schema.sample.clone();
            bad["reverb_send"] = invalid;
            let mut components = BTreeMap::new();
            components.insert(schema.schema.into(), bad);
            let doc = SceneDocument {
                version: 1,
                objects: vec![object(components)],
            };
            let loaded = doc.load(&registry, 8).unwrap();
            let error = voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap_err();
            assert!(
                error.to_string().contains("game.audio-source.v1"),
                "{error}"
            );
        }
        for invalid in [json!(-0.1), json!(1.1)] {
            let mut bad = schema.sample.clone();
            bad["reverb_zone_mix"] = invalid;
            let mut components = BTreeMap::new();
            components.insert(schema.schema.into(), bad);
            let doc = SceneDocument {
                version: 1,
                objects: vec![object(components)],
            };
            let loaded = doc.load(&registry, 8).unwrap();
            let error = voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap_err();
            assert!(
                error.to_string().contains("game.audio-source.v1"),
                "{error}"
            );
        }

        // Custom rolloff requires 1..=32 finite anchors in 0..=1 through the
        // authored schema; extraction reports the game.audio-source.v1 error.
        let mut missing_curve = schema.sample.clone();
        missing_curve
            .as_object_mut()
            .unwrap()
            .remove("rolloff_custom_curve");
        let mut empty_curve = schema.sample.clone();
        empty_curve["rolloff_custom_curve"] = json!([]);
        let mut too_many = schema.sample.clone();
        too_many["rolloff_custom_curve"] = json!(vec![0.5_f32; 33]);
        let mut above_one = schema.sample.clone();
        above_one["rolloff_custom_curve"] = json!([1.0, 1.1, 0.0]);
        let mut below_zero = schema.sample.clone();
        below_zero["rolloff_custom_curve"] = json!([1.0, -0.1, 0.0]);
        for (name, bad) in [
            ("missing", missing_curve),
            ("empty", empty_curve),
            ("too many", too_many),
            ("above one", above_one),
            ("below zero", below_zero),
        ] {
            let mut components = BTreeMap::new();
            components.insert(schema.schema.into(), bad);
            let doc = SceneDocument {
                version: 1,
                objects: vec![object(components)],
            };
            let loaded = doc.load(&registry, 8).unwrap();
            let error = voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap_err();
            assert!(
                error.to_string().contains("game.audio-source.v1"),
                "{name}: {error}"
            );
        }

        // Legacy scene JSON missing all new fields keeps the legacy defaults.
        let mut legacy = schema.sample.clone();
        for field in [
            "rolloff_mode",
            "rolloff_custom_curve",
            "spatialize",
            "spatialize_post_effects",
        ] {
            legacy.as_object_mut().unwrap().remove(field);
        }
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), legacy);
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        assert_eq!(
            snapshot.sources[0].descriptor.rolloff_mode,
            AudioRolloffMode::Legacy
        );
        assert!(
            snapshot.sources[0]
                .descriptor
                .rolloff_custom_curve
                .is_empty()
        );
        assert!(!snapshot.sources[0].descriptor.spatialize);
        assert!(!snapshot.sources[0].descriptor.spatialize_post_effects);
    }

    #[test]
    fn audio_cone_schema_defaults_validate_and_roundtrip() {
        let registry = crate::editor_component_registry().unwrap();
        let schema = find_schema("game.audio-cone.v1").expect("cone schema");
        assert_eq!(schema.category, "audio");
        let descriptor = AudioCone::default();
        assert_eq!(schema.sample, serde_json::to_value(descriptor).unwrap());
        assert_eq!(
            registry.default_component_json(schema.schema),
            Some(schema.sample.clone())
        );
        let object = |components: BTreeMap<String, Value>| SceneObject {
            id: ObjectId("owner".into()),
            parent: None,
            name: "owner".into(),
            active: true,
            translation: [0.0, 0.0, 0.0],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
            components,
        };
        let source = serde_json::to_value(voxy_gameplay::AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping: false,
            spatial: true,
            near: 1.0,
            far: 20.0,
            reverb_send: 1.0,
            ..Default::default()
        })
        .unwrap();
        let mut components = BTreeMap::new();
        components.insert("game.audio-source.v1".into(), source);
        components.insert(schema.schema.into(), schema.sample.clone());
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = voxy_gameplay::extract_scene_audio(&loaded.graph, 8).unwrap();
        assert_eq!(snapshot.sources[0].cone, Some(descriptor));
        assert_eq!(snapshot.sources[0].forward, Some([0.0, 0.0, -1.0]));
        let mut invalid = schema.sample;
        invalid["inner_cone_degrees"] = json!(200.0);
        let mut components = BTreeMap::new();
        components.insert(schema.schema.into(), invalid);
        let doc = SceneDocument {
            version: 1,
            objects: vec![object(components)],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let error = voxy_gameplay::validate_game_descriptors(&loaded.graph, 8).unwrap_err();
        assert!(error.to_string().contains("game.audio-cone.v1"), "{error}");
    }

    #[test]
    fn retarget_schema_exposes_explicit_morph_mapping_and_defaults() {
        let entry = find_schema("editor.model-retarget.v1").unwrap();
        let sample = entry.sample;
        let morphs = sample["morphs"].as_array().unwrap();
        assert_eq!(morphs.len(), 1);
        assert_eq!(morphs[0]["source"], "smile");
        assert_eq!(morphs[0]["target"], "face_smile");
        let profile: crate::ModelRetarget = serde_json::from_value(sample.clone()).unwrap();
        profile.validate().unwrap();
        let mut invalid = sample.clone();
        invalid["morphs"][0]["scale"] = json!(-1.0);
        let invalid = serde_json::from_value::<crate::ModelRetarget>(invalid).unwrap();
        assert!(invalid.validate().is_err());
        let mut unknown = sample.clone();
        unknown["morphs"][0]["unknown"] = json!(1);
        assert!(serde_json::from_value::<crate::ModelRetarget>(unknown).is_err());
        let mut wrong_type = sample.clone();
        wrong_type["morphs"] = json!("smile");
        assert!(serde_json::from_value::<crate::ModelRetarget>(wrong_type).is_err());
        let mut defaults = sample;
        defaults["morphs"] = json!([{"source": "smile", "target": "face_smile"}]);
        let parsed: crate::ModelRetarget = serde_json::from_value(defaults).unwrap();
        assert_eq!(parsed.morphs[0].scale, 1.0);
        assert_eq!(parsed.morphs[0].offset, 0.0);
        parsed.validate().unwrap();
    }

    #[test]
    fn audio_lowpass_schema_documents_custom_cutoff_curve() {
        let entry = find_schema("game.audio-lowpass.v1").expect("lowpass schema");
        assert_eq!(entry.category, "audio");
        assert!(
            entry.summary.contains("custom_cutoff_curve"),
            "{}",
            entry.summary
        );
        assert!(entry.summary.contains("0..=32"), "{}", entry.summary);
        let sample: AudioLowPassFilter = serde_json::from_value(entry.sample.clone()).unwrap();
        assert!(sample.valid());
        assert_eq!(sample.custom_cutoff_curve, vec![1.0, 0.5, 0.2]);
        assert_eq!(sample.cutoff_hz, 5_000.0);
        assert_eq!(sample.resonance, 1.0);
        // The authored default (empty curve) keeps omitting the field.
        let default_json = serde_json::to_string(&AudioLowPassFilter::default()).unwrap();
        assert!(
            !default_json.contains("custom_cutoff_curve"),
            "{default_json}"
        );
    }

    #[test]
    fn ui_control_schema_documents_direction_with_bottom_to_top_sample() {
        let entry = find_schema("game.ui-control.v1").expect("ui-control schema");
        assert_eq!(entry.category, "ui");
        for term in [
            "direction",
            "left_to_right",
            "right_to_left",
            "bottom_to_top",
            "top_to_bottom",
        ] {
            assert!(
                entry.summary.contains(term),
                "missing {term}: {}",
                entry.summary
            );
        }
        assert_eq!(entry.sample["kind"], json!("slider"));
        assert_eq!(entry.sample["direction"], json!("bottom_to_top"));
        let control: voxy_gameplay::UiControl =
            serde_json::from_value(entry.sample.clone()).unwrap();
        assert_eq!(
            control.direction,
            voxy_gameplay::UiControlDirection::BottomToTop
        );
        assert!(control.valid());
        let registry = crate::editor_component_registry().unwrap();
        assert_eq!(
            registry.default_component_json("game.ui-control.v1"),
            Some(entry.sample.clone())
        );
    }
}
