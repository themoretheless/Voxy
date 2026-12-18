//! Bounded deterministic CPU particle emitters for gameplay VFX.

use crate::GameplayError;
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use voxy_scene::{NodeId, SceneGraph, Transform};

mod collision_events;
mod curves;
mod external_forces;
mod helpers;
mod lifecycle;
mod lifetime_speed;
mod module_step;
mod modules;
mod prewarm;
mod random;
mod render_geometry;
mod renderer;
mod shapes;
mod simulation_space;
mod sub_emitter;
mod texture_sheet;
mod trails;
mod trigger;
mod world_collision;
pub use collision_events::{MAX_COLLISION_EVENTS, ParticleCollisionEvent3D};
use curves::EmitterCurves3D;
pub use curves::{ParticleCurve3D, ParticleCurveKey3D, ParticleGradient3D, ParticleGradientKey3D};
pub use external_forces::ParticleExternalForceElement;
use helpers::*;
pub use lifecycle::ParticleBurst3D;
use module_step::ParticleBase3D;
pub use modules::{ParticleModule3D, ParticleModuleSpace3D};
pub use render_geometry::{
    MAX_STRETCHED_BILLBOARD_LENGTH, ParticleRenderQuad, particle_render_quad,
};
pub use renderer::{
    MAX_PARTICLE_RENDERERS, ParticleRenderMode3D, ParticleRenderer3D, validate_particle_renderers,
};
pub use shapes::{ParticleFieldShape3D, ParticleShape3D};
pub use simulation_space::ParticleSimulationSpace3D;
pub use sub_emitter::ParticleSubEmitter3D;
use texture_sheet::valid_particle_texture_key;
pub use texture_sheet::{
    MAX_PARTICLE_TEXTURE_FRAMES_PER_SECOND, MAX_PARTICLE_TEXTURE_KEY_BYTES,
    MAX_PARTICLE_TEXTURE_TILES, MIN_PARTICLE_TEXTURE_FRAMES_PER_SECOND, ParticleTextureSheet3D,
};
use trails::TrailState;
pub use trails::{
    ParticleTrail3D, ParticleTrailQuad3D, ParticleTrailStrip3D, ParticleTrailTexture3D,
    ParticleTrailTextureMode, ParticleTrailVertex3D, particle_trail_strip_quads,
};
pub use trigger::{MAX_TRIGGER_EVENTS, ParticleTriggerEvent3D, ParticleTriggerKind3D};
pub use world_collision::WORLD_COLLISION_QUERY_BUDGET;

/// Validates every `game.particle-external-force.v1` descriptor in `scene`
/// (including inactive nodes) and enforces the enabled/active volume budget.
///
/// This is the scene metadata hook for `validate_common_game_descriptors` and
/// the same check [`ParticleSystem::build`] and [`ParticleSystem::sync`] run.
///
/// # Errors
/// Rejects invalid external-force descriptors and more than
/// [`MAX_EXTERNAL_FORCE_VOLUMES`] enabled, effectively active volumes.
pub fn validate_particle_external_forces(scene: &SceneGraph) -> Result<(), GameplayError> {
    external_forces::validate(scene)
}

/// Largest number of enabled, effectively active external-force volumes
/// sampled in one `ParticleSystem::step`.
pub const MAX_EXTERNAL_FORCE_VOLUMES: usize = 32;

fn default_particle_gravity() -> f32 {
    -9.81
}
fn default_strength_inside() -> f32 {
    1.0
}
fn default_falloff_end() -> f32 {
    1.0
}
fn default_sub_emitter_count() -> u32 {
    1
}
fn default_sub_emitter_max_depth() -> u32 {
    1
}
fn valid_emitter_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= ParticleEmitter3D::MAX_NAME_LEN
}

fn valid_billboard_range(min: f32, max: f32, limit: f32) -> bool {
    min.is_finite() && max.is_finite() && min >= -limit && max <= limit && min <= max
}

/// Bounded radial particle emitter anchored to an active scene node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleEmitter3D {
    pub rate: f32,
    pub lifetime: f32,
    pub speed: f32,
    #[serde(default)]
    pub spread: f32,
    #[serde(default = "default_particle_gravity")]
    pub gravity: f32,
    #[serde(default = "default_color")]
    pub color: [f32; 4],
    #[serde(default = "default_size")]
    pub size: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_end: Option<[f32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_end: Option<f32>,
    /// Optional Unity-style multiplier gradient sampled at normalised age
    /// (`progress = age / lifetime`); see [`ParticleGradient3D`] and the
    /// `curves` module documentation. The sampled RGBA multiplies the
    /// particle's spawn colour (after `color_jitter`) and replaces the legacy
    /// linear `color -> color_end` ramp; `color_end` is ignored while this is
    /// set. The host renderers' `(1 - progress)` alpha fade still applies, so
    /// rendered alpha is `spawn_alpha * gradient_alpha * (1 - progress)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_over_lifetime: Option<ParticleGradient3D>,
    /// Optional over-lifetime multiplier on the particle's spawn size, sampled
    /// at `age / lifetime` and bounded to `0..=16`. Replaces the legacy linear
    /// `size -> size_end` ramp (`size_end` is ignored) and composes with
    /// `SizeBySpeed`; the hosts' existing `0.5` minimum sprite size still
    /// applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_over_lifetime: Option<ParticleCurve3D>,
    /// Optional over-lifetime multiplier on the billboard angular velocity
    /// (radians/second), sampled at `age / lifetime` and bounded to `0..=16`.
    /// The effective rate is `(spawn_angular_velocity + RotationBySpeed) *
    /// curve(progress)`; `rotation` integrates that rate. Absent keeps the
    /// legacy constant angular velocity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_over_lifetime: Option<ParticleCurve3D>,
    #[serde(default)]
    pub shape: ParticleShape3D,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cone_angle: Option<f32>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub initial_burst: u32,
    /// Emission duration in seconds after `start_delay`; `0.0` keeps the
    /// legacy infinite lifetime and ignores `looping`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub duration: f32,
    /// Restart the `start_delay + duration` cycle after a finite `duration`.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub looping: bool,
    /// Delay in seconds before every emission window.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub start_delay: f32,
    /// Unity-style prewarm: on first activation (`build`, `spawn`, `sync`
    /// admission or reactivation, `clear`) simulate one full emission window
    /// (`start_delay + duration` of simulation time) before normal ticking so
    /// particles start aged. Requires a finite non-zero `duration` with
    /// `start_delay + duration <= MAX_PREWARM_SECONDS`; `valid()` rejects
    /// `prewarm` when `duration == 0`. The pass uses the fixed
    /// `PREWARM_STEP_SECONDS` simulation step (at most `MAX_PREWARM_STEPS`
    /// steps) and the system capacity. It runs once per activation, not on
    /// every tick, plain `sync` or `set_emitter`; `clear`, deactivate/reactivate
    /// and remove/re-add re-arm it. A descriptor with `simulation_speed == 0.0`
    /// skips prewarm without deferring it because its simulation time cannot
    /// advance.
    #[serde(default, skip_serializing_if = "is_false")]
    pub prewarm: bool,
    /// Per-emitter simulation-time multiplier in `0.0..=16.0` (default `1.0`).
    /// Scales this emitter's lifecycle clock, rate/burst accumulation, particle
    /// age/lifetime, velocity integration (modules, gravity, damping, curves,
    /// trails) and inherited emitter velocity. `InheritVelocity` derives the
    /// emitter velocity from the origin delta over the scaled step, so inherited
    /// children follow the emitter's real-space displacement at every speed.
    /// Live particles use their owning emitter's current value.
    /// `0.0` freezes the emitter's simulation time: no continuous or timed
    /// emission and no particle aging, while immediate `initial_burst` /
    /// `burst()` spawns still happen at age zero. `rate_over_distance` is per
    /// world distance and is not scaled, but is suppressed at `0.0`.
    #[serde(default = "default_simulation_speed", skip_serializing_if = "is_one")]
    pub simulation_speed: f32,
    /// Unity-style simulation space: `World` (default, legacy behavior) keeps
    /// particles at their world positions when the emitter moves; `Local`
    /// simulates particles in the emitter node's local frame so they follow
    /// its translation, rotation and scale after birth. `Local` applies the
    /// emitter's per-step world-transform delta to existing particles (and
    /// trails), spawns local offsets/directions transformed to world, and
    /// keeps world gravity/forces/collisions/triggers unchanged. See the
    /// `simulation_space` module documentation for the exact semantics,
    /// world-stage interactions and tracking lifecycle. Serialized only when
    /// not `World`, so legacy descriptors and goldens stay byte-identical.
    #[serde(default, skip_serializing_if = "simulation_space::is_world")]
    pub simulation_space: ParticleSimulationSpace3D,
    /// Extra continuous emission proportional to world distance travelled.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rate_over_distance: f32,
    /// Timed bursts, replayed every emission cycle.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bursts: Vec<ParticleBurst3D>,
    #[serde(default)]
    pub damping: f32,
    #[serde(default)]
    pub color_jitter: f32,
    #[serde(default)]
    pub size_jitter: f32,
    /// Post-spawn modules for this emitter: force fields, noise, colliders and
    /// the Unity-style lifetime modules (velocity/force/limit/inherit velocity,
    /// external scene forces, lifetime-by-emitter-speed and speed-driven
    /// colour/size/rotation). At most
    /// [`ParticleModule3D::MAX_PER_EMITTER`] entries; evaluation order is
    /// documented on [`ParticleModule3D`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<ParticleModule3D>,
    /// Optional unique label among active emitters; sub-emitters target it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Minimum initial billboard rotation in radians (counter-clockwise).
    #[serde(default)]
    pub rotation_min: f32,
    /// Maximum initial billboard rotation in radians, at least `rotation_min`.
    #[serde(default)]
    pub rotation_max: f32,
    /// Minimum billboard angular velocity in radians per second.
    #[serde(default)]
    pub angular_velocity_min: f32,
    /// Maximum billboard angular velocity in radians per second.
    #[serde(default)]
    pub angular_velocity_max: f32,
    /// Child emitters spawned on parent particle birth and/or death.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sub_emitters: Vec<ParticleSubEmitter3D>,
    /// Optional trailing ribbon settings; absent keeps the legacy sprite-only behavior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trail: Option<ParticleTrail3D>,
    /// Optional logical project asset key / path of the billboard texture.
    /// Non-empty, at most [`MAX_PARTICLE_TEXTURE_KEY_BYTES`] UTF-8 bytes and
    /// free of control characters (the same constraints as UI image texture
    /// keys). Absent keeps the legacy untextured white billboard path; hosts
    /// fall back to the same white quad when the key cannot be resolved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
    /// Optional UV-atlas grid and playback for [`Self::texture`]; absent draws
    /// the whole texture (`[0, 0, 1, 1]`). Present requires `texture` to be
    /// set. See [`ParticleTextureSheet3D`] for frame selection semantics.
    /// Hosts read the selected rectangle through [`ParticleSystem::sprite_frame`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_sheet: Option<ParticleTextureSheet3D>,
}

fn default_true() -> bool {
    true
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_true(value: &bool) -> bool {
    *value
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

fn default_color() -> [f32; 4] {
    [1.0, 0.8, 0.3, 1.0]
}
fn default_size() -> f32 {
    2.0
}
fn default_simulation_speed() -> f32 {
    1.0
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_false(value: &bool) -> bool {
    !*value
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_one(value: &f32) -> bool {
    *value == 1.0
}

impl Default for ParticleEmitter3D {
    fn default() -> Self {
        Self {
            rate: 0.0,
            lifetime: 1.0,
            speed: 0.0,
            spread: 0.0,
            gravity: default_particle_gravity(),
            color: default_color(),
            size: default_size(),
            color_end: None,
            size_end: None,
            color_over_lifetime: None,
            size_over_lifetime: None,
            rotation_over_lifetime: None,
            shape: ParticleShape3D::default(),
            direction: None,
            cone_angle: None,
            enabled: true,
            initial_burst: 0,
            duration: 0.0,
            looping: true,
            start_delay: 0.0,
            prewarm: false,
            simulation_speed: 1.0,
            simulation_space: ParticleSimulationSpace3D::World,
            rate_over_distance: 0.0,
            bursts: Vec::new(),
            damping: 0.0,
            color_jitter: 0.0,
            size_jitter: 0.0,
            modules: Vec::new(),
            name: None,
            rotation_min: 0.0,
            rotation_max: 0.0,
            angular_velocity_min: 0.0,
            angular_velocity_max: 0.0,
            sub_emitters: Vec::new(),
            trail: None,
            texture: None,
            texture_sheet: None,
        }
    }
}

impl ParticleEmitter3D {
    /// Smallest accepted authored particle lifetime in seconds; also the lower
    /// clamp for a `LifetimeByEmitterSpeed`-scaled spawn lifetime.
    pub const MIN_LIFETIME: f32 = 0.01;
    /// Largest accepted authored particle lifetime in seconds.
    pub const MAX_LIFETIME: f32 = 60.0;
    /// Largest absolute authored billboard rotation in radians.
    pub const MAX_ROTATION: f32 = 1_000.0;
    /// Largest absolute authored billboard angular velocity in radians/second.
    pub const MAX_ANGULAR_VELOCITY: f32 = 1_000.0;
    /// Maximum name / sub-emitter target byte length.
    pub const MAX_NAME_LEN: usize = 64;

    #[must_use]
    pub fn valid(&self) -> bool {
        self.rate.is_finite()
            && (0.0..=1000.0).contains(&self.rate)
            && self.lifetime.is_finite()
            && (Self::MIN_LIFETIME..=Self::MAX_LIFETIME).contains(&self.lifetime)
            && self.speed.is_finite()
            && (0.0..=100.0).contains(&self.speed)
            && self.spread.is_finite()
            && (0.0..=1.0).contains(&self.spread)
            && self.gravity.is_finite()
            && self.gravity.abs() <= 1000.0
            && self
                .color
                .iter()
                .all(|channel| channel.is_finite() && (0.0..=1.0).contains(channel))
            && self.size.is_finite()
            && (0.1..=64.0).contains(&self.size)
            && self.color_end.is_none_or(|color| {
                color
                    .iter()
                    .all(|channel| channel.is_finite() && (0.0..=1.0).contains(channel))
            })
            && self
                .size_end
                .is_none_or(|size| size.is_finite() && (0.0..=64.0).contains(&size))
            && self
                .color_over_lifetime
                .as_ref()
                .is_none_or(ParticleGradient3D::valid)
            && self
                .size_over_lifetime
                .as_ref()
                .is_none_or(ParticleCurve3D::valid)
            && self
                .rotation_over_lifetime
                .as_ref()
                .is_none_or(ParticleCurve3D::valid)
            && self.shape.valid()
            && self.direction.is_none_or(|direction| {
                direction.iter().all(|value| value.is_finite())
                    && direction.iter().any(|value| value.abs() > 1e-6)
            })
            && self
                .cone_angle
                .is_none_or(|angle| angle.is_finite() && (0.0..=180.0).contains(&angle))
            && self.initial_burst <= 4096
            && self.valid_lifecycle()
            && self.damping.is_finite()
            && (0.0..=100.0).contains(&self.damping)
            && self.color_jitter.is_finite()
            && (0.0..=1.0).contains(&self.color_jitter)
            && self.size_jitter.is_finite()
            && (0.0..=1.0).contains(&self.size_jitter)
            && self.modules.len() <= ParticleModule3D::MAX_PER_EMITTER
            && self.modules.iter().all(ParticleModule3D::valid)
            && self.name.as_deref().is_none_or(valid_emitter_name)
            && valid_billboard_range(self.rotation_min, self.rotation_max, Self::MAX_ROTATION)
            && valid_billboard_range(
                self.angular_velocity_min,
                self.angular_velocity_max,
                Self::MAX_ANGULAR_VELOCITY,
            )
            && self.sub_emitters.len() <= ParticleSubEmitter3D::MAX_PER_EMITTER
            && self.sub_emitters.iter().all(ParticleSubEmitter3D::valid)
            && self.trail.as_ref().is_none_or(ParticleTrail3D::valid)
            && self
                .texture
                .as_deref()
                .is_none_or(valid_particle_texture_key)
            && self
                .texture_sheet
                .as_ref()
                .is_none_or(|sheet| self.texture.is_some() && sheet.valid())
    }
}

/// One live particle. Positions/velocities are world-space; `Local` simulation
/// space keeps them in the emitter frame by applying the emitter's per-step
/// transform delta to these fields (see `simulation_space`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle3D {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub age: f32,
    pub lifetime: f32,
    pub color: [f32; 4],
    pub end_color: [f32; 4],
    pub size: f32,
    pub end_size: f32,
    pub damping: f32,
    /// Billboard rotation in radians around the view axis (counter-clockwise).
    pub rotation: f32,
    /// Billboard angular velocity in radians per second.
    pub angular_velocity: f32,
}

struct EmitterState {
    owner: NodeId,
    id: u32,
    active: bool,
    /// Last observed world transform, retained while live particles still need
    /// this emitter's modules after its node leaves the active scene.
    world: Mat4,
    /// Emitter world transform last followed by the `Local` simulation-space
    /// delta. Seeded at activation and advanced by every processed step.
    local_world: Mat4,
    emitter: ParticleEmitter3D,
    /// Same-owner `game.particle-renderer-3d.v1`, or the legacy billboard.
    renderer: ParticleRenderer3D,
    accumulator: f32,
    /// Seconds since this emitter became active (including start delays).
    clock: f64,
    /// World-space origin at the previous step, for `rate_over_distance`.
    last_origin: Vec3,
    /// World-space emitter velocity measured from the origin delta of the
    /// previous step, used by `InheritVelocity`. Zero before the first step.
    velocity: Vec3,
    /// Fractional particle carry for `rate_over_distance`.
    distance_accumulator: f32,
}

impl EmitterState {
    fn new(owner: NodeId, id: u32, world: Mat4, emitter: ParticleEmitter3D) -> Self {
        Self {
            owner,
            id,
            active: true,
            world,
            local_world: world,
            emitter,
            renderer: ParticleRenderer3D::default(),
            accumulator: 0.0,
            clock: 0.0,
            last_origin: world.w_axis.truncate(),
            velocity: Vec3::ZERO,
            distance_accumulator: 0.0,
        }
    }

    /// Restarts the emission lifecycle from clock zero at the current origin.
    fn reset_emission(&mut self) {
        self.accumulator = 0.0;
        self.clock = 0.0;
        self.last_origin = self.world.w_axis.truncate();
        self.velocity = Vec3::ZERO;
        self.distance_accumulator = 0.0;
    }
}

/// Deterministic particle simulation sampled from active emitters.
pub struct ParticleSystem {
    emitters: Vec<EmitterState>,
    particles: Vec<Particle3D>,
    /// Emitter id owning each live particle, parallel to `particles`.
    particle_emitters: Vec<u32>,
    /// Sub-emitter recursion depth of each live particle, parallel to `particles`.
    particle_depths: Vec<u32>,
    /// Trail history of each live particle, parallel to `particles`.
    particle_trails: Vec<Option<Box<TrailState>>>,
    /// Spawn-time values used by the speed-driven modules, parallel to
    /// `particles`. Not part of the public [`Particle3D`] layout.
    particle_bases: Vec<ParticleBase3D>,
    /// Dedicated per-particle sprite-frame keys, parallel to `particles`.
    /// Only read by `random_start` texture-sheet selection; never part of the
    /// legacy RNG stream.
    particle_sprite_keys: Vec<u32>,
    /// Trigger-volume containment bitmask per live particle, parallel to
    /// `particles`: bit `i` is set while the `Trigger` module at index `i` of
    /// the particle's emitter currently contains it.
    particle_triggers: Vec<u32>,
    /// Bounded log of the latest particle trigger `Enter`/`Exit` transitions.
    trigger_events: Vec<ParticleTriggerEvent3D>,
    /// Bounded log of the latest `WorldCollision` contacts.
    collision_events: Vec<ParticleCollisionEvent3D>,
    next_emitter_id: u32,
    /// Separate from the legacy RNG stream: deterministic per-particle keys
    /// for `randomized` `ForceOverLifetime`.
    next_particle_random: u32,
    /// Separate from the legacy RNG stream: deterministic per-particle keys
    /// for `random_start` texture-sheet frames.
    next_sprite_random: u32,
    capacity: usize,
    seed: u32,
    paused: bool,
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "RNG state is intentionally not part of the debug view"
)]
impl std::fmt::Debug for ParticleSystem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ParticleSystem")
            .field("emitters", &self.emitters.len())
            .field("particles", &self.particles.len())
            .field("capacity", &self.capacity)
            .finish()
    }
}

impl ParticleSystem {
    /// Samples active root emitters.
    /// # Errors
    /// Rejects invalid descriptors, capacity outside `1..=4096`, invalid scene
    /// world matrices, more than 64 emitters or an invalid/over-budget
    /// `game.particle-external-force.v1` volume set.
    pub fn build(scene: &SceneGraph, capacity: usize) -> Result<Self, GameplayError> {
        if capacity == 0 || capacity > 4096 {
            return Err("invalid particle capacity".into());
        }
        validate_particle_external_forces(scene)?;
        validate_particle_renderers(scene)?;
        validate_particle_emitter_links(
            scene
                .active_components::<ParticleEmitter3D>()
                .map(|(_, emitter)| emitter),
        )?;
        let mut emitters = Vec::new();
        let mut next_emitter_id = 0_u32;
        for (owner, emitter) in scene.active_components::<ParticleEmitter3D>() {
            if !emitter.valid() {
                return Err("invalid game.particle-emitter-3d.v1 descriptor".into());
            }
            if emitters.len() >= 64 {
                return Err("particle emitter capacity".into());
            }
            let world = scene.world_matrix(owner)?;
            if !world.is_finite() {
                return Err("invalid particle emitter transform".into());
            }
            let mut state = EmitterState::new(owner, next_emitter_id, world, emitter.clone());
            state.renderer = renderer::renderer_for(scene, owner)?;
            emitters.push(state);
            next_emitter_id = next_emitter_id
                .checked_add(1)
                .ok_or("particle emitter identity exhausted")?;
        }
        let mut system = Self {
            emitters,
            particles: Vec::new(),
            particle_emitters: Vec::new(),
            particle_depths: Vec::new(),
            particle_trails: Vec::new(),
            particle_bases: Vec::new(),
            particle_sprite_keys: Vec::new(),
            particle_triggers: Vec::new(),
            trigger_events: Vec::new(),
            collision_events: Vec::new(),
            next_emitter_id,
            next_particle_random: 0x243f_6a88,
            next_sprite_random: 0x85eb_ca6b,
            capacity,
            seed: 0x9e37_79b9,
            paused: false,
        };
        let initial: Vec<(NodeId, u32)> = system
            .emitters
            .iter()
            .filter(|state| state.emitter.initial_burst > 0)
            .map(|state| (state.owner, state.emitter.initial_burst))
            .collect();
        for (owner, count) in initial {
            system.burst(scene, owner, count as usize)?;
        }
        let prewarm_ids: Vec<u32> = system
            .emitters
            .iter()
            .filter(|state| state.emitter.prewarm)
            .map(|state| state.id)
            .collect();
        system.prewarm_activated(&prewarm_ids, Some(scene))?;
        Ok(system)
    }

    /// Reconciles with authored components so behavior-spawned emitters are tracked.
    /// # Errors
    /// Rejects invalid descriptors, nonfinite transforms, more than 64 emitters
    /// or an invalid/over-budget `game.particle-external-force.v1` volume set.
    pub fn sync(&mut self, scene: &SceneGraph) -> Result<(), GameplayError> {
        validate_particle_external_forces(scene)?;
        validate_particle_renderers(scene)?;
        validate_particle_emitter_links(
            scene
                .active_components::<ParticleEmitter3D>()
                .map(|(_, emitter)| emitter),
        )?;
        let mut seen = std::collections::BTreeSet::new();
        let mut bursts = Vec::new();
        let mut prewarm_ids = Vec::new();
        let mut trigger_resets = Vec::new();
        let mut active_count = 0_usize;
        for (owner, emitter) in scene.active_components::<ParticleEmitter3D>() {
            if !emitter.valid() {
                return Err("invalid game.particle-emitter-3d.v1 descriptor".into());
            }
            let world = scene.world_matrix(owner)?;
            if !world.is_finite() {
                return Err("invalid particle emitter transform".into());
            }
            let renderer = renderer::renderer_for(scene, owner)?;
            seen.insert(owner);
            if let Some(state) = self.emitters.iter_mut().find(|state| state.owner == owner) {
                let was_active = state.active;
                state.active = true;
                state.world = world;
                let trigger_changed = state.emitter.modules != emitter.modules;
                let space_changed = state.emitter.simulation_space != emitter.simulation_space;
                state.emitter = emitter.clone();
                state.renderer = renderer;
                if space_changed {
                    // Rebasing the local frame at the current transform avoids
                    // a retroactive follow jump when the space mode changes.
                    state.local_world = world;
                }
                if trigger_changed {
                    trigger_resets.push(state.id);
                }
                if !was_active {
                    state.reset_emission();
                    if emitter.prewarm {
                        prewarm_ids.push(state.id);
                    }
                }
                active_count += 1;
                if !was_active && emitter.initial_burst > 0 {
                    bursts.push((
                        state.id,
                        world.w_axis.truncate(),
                        emitter.clone(),
                        emitter.initial_burst as usize,
                    ));
                }
            } else {
                if active_count >= 64 {
                    return Err("particle emitter capacity".into());
                }
                let id = self.next_emitter_id;
                self.next_emitter_id = self
                    .next_emitter_id
                    .checked_add(1)
                    .ok_or("particle emitter identity exhausted")?;
                let mut state = EmitterState::new(owner, id, world, emitter.clone());
                state.renderer = renderer;
                self.emitters.push(state);
                active_count += 1;
                if emitter.prewarm {
                    prewarm_ids.push(id);
                }
                if emitter.initial_burst > 0 {
                    bursts.push((
                        id,
                        world.w_axis.truncate(),
                        emitter.clone(),
                        emitter.initial_burst as usize,
                    ));
                }
            }
        }
        for state in &mut self.emitters {
            if !seen.contains(&state.owner) {
                state.active = false;
                state.accumulator = 0.0;
            }
        }
        let referenced: std::collections::BTreeSet<u32> =
            self.particle_emitters.iter().copied().collect();
        self.emitters
            .retain(|state| state.active || referenced.contains(&state.id));
        for id in trigger_resets {
            self.reset_trigger_states(id);
        }
        // A newly admitted emitter (including one re-entering a streamed group)
        // delivers its initial burst once on activation.
        for (id, origin, emitter, count) in bursts {
            self.spawn_particles(origin, id, &emitter, count, 0, Vec3::ZERO);
        }
        self.prewarm_activated(&prewarm_ids, Some(scene))?;
        Ok(())
    }

    /// Spawns a node carrying a validated emitter and performs its initial burst.
    /// # Errors
    /// Rejects invalid descriptors, capacity overflow or invalid scene transforms.
    pub fn spawn(
        &mut self,
        scene: &mut SceneGraph,
        parent: Option<NodeId>,
        transform: Transform,
        emitter: ParticleEmitter3D,
    ) -> Result<NodeId, GameplayError> {
        if !emitter.valid() {
            return Err("invalid particle emitter descriptor".into());
        }
        if self.emitters.iter().filter(|state| state.active).count() >= 64 {
            return Err("particle emitter capacity".into());
        }
        validate_particle_emitter_links(
            self.emitters
                .iter()
                .filter(|state| state.active)
                .map(|state| &state.emitter)
                .chain(std::iter::once(&emitter)),
        )?;
        let owner = scene.spawn(parent, transform)?;
        scene.insert_component(owner, emitter.clone())?;
        let world = scene.world_matrix(owner)?;
        if !world.is_finite() {
            return Err("invalid particle emitter transform".into());
        }
        let id = self.next_emitter_id;
        self.next_emitter_id = self
            .next_emitter_id
            .checked_add(1)
            .ok_or("particle emitter identity exhausted")?;
        let prewarm = emitter.prewarm;
        self.emitters
            .push(EmitterState::new(owner, id, world, emitter));
        let initial_burst = self
            .emitters
            .last()
            .map_or(0, |state| state.emitter.initial_burst);
        if initial_burst > 0 {
            self.burst(scene, owner, initial_burst as usize)?;
        }
        if prewarm {
            self.prewarm_activated(&[id], Some(&*scene))?;
        }
        Ok(owner)
    }

    /// Removes one emitter node and its runtime state; live particles remain.
    /// # Errors
    /// Rejects scene removal failures.
    pub fn remove(&mut self, scene: &mut SceneGraph, owner: NodeId) -> Result<bool, GameplayError> {
        let Some(index) = self
            .emitters
            .iter()
            .position(|state| state.owner == owner && state.active)
        else {
            return Ok(false);
        };
        let id = self.emitters[index].id;
        scene.remove_subtree(owner)?;
        self.emitters[index].active = false;
        self.emitters[index].reset_emission();
        if !self.particle_emitters.contains(&id) {
            self.emitters.retain(|state| state.id != id);
        }
        Ok(true)
    }

    /// Advances emitter clocks, spawns particles and integrates existing ones.
    /// # Errors
    /// Rejects nonfinite/negative `dt` or invalid scene transforms.
    /// Pauses or resumes particle simulation while preserving live particles.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    #[must_use]
    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn step(&mut self, scene: &SceneGraph, dt: f32) -> Result<(), GameplayError> {
        if !dt.is_finite() || dt < 0.0 || dt > 1.0 {
            return Err("invalid particle delta".into());
        }
        if self.paused {
            return Ok(());
        }
        for state in &mut self.emitters {
            if state.active {
                let matrix = scene.world_matrix(state.owner)?;
                if !matrix.is_finite() {
                    return Err("invalid particle emitter transform".into());
                }
                state.world = matrix;
            }
        }
        self.advance(dt, None, Some(scene))?;
        Ok(())
    }

    /// Advances one normal step (`prewarm == None`) or one prewarm substep for
    /// a single emitter (`prewarm == Some(id)`).
    ///
    /// A normal step scales each emitter's simulation time by its own
    /// `simulation_speed`. A prewarm substep advances only the selected emitter
    /// (and sub-emitter children spawned during the pass) by the supplied
    /// simulation-time `dt`, ignoring `simulation_speed` because prewarm
    /// measures simulation time directly. `scene` supplies the world-collision
    /// and external-force snapshots and is `None` only for the scene-less
    /// `clear()` re-prewarm.
    #[expect(
        clippy::too_many_lines,
        reason = "ordered spawn, module and collider integration stays in one deterministic step"
    )]
    fn advance(
        &mut self,
        dt: f32,
        prewarm: Option<u32>,
        scene: Option<&SceneGraph>,
    ) -> Result<(), GameplayError> {
        // Resolve the scene's external-force volumes once per step, and only
        // when some tracked emitter actually carries the module. A module-free
        // system never scans for or samples force volumes.
        let wants_external_forces = self.emitters.iter().any(|state| {
            state
                .emitter
                .modules
                .iter()
                .any(|module| matches!(module, ParticleModule3D::ExternalForces { .. }))
        });
        let external_forces = match scene {
            Some(scene) if wants_external_forces => external_forces::collect(scene)?,
            _ => Vec::new(),
        };
        let mut spawn_jobs: Vec<(u32, Vec3, ParticleEmitter3D, usize)> = Vec::new();
        let mut follow_deltas: Vec<Option<Mat4>> = vec![None; self.emitters.len()];
        for (index, state) in self.emitters.iter_mut().enumerate() {
            if !state.active || prewarm.is_some_and(|id| state.id != id) {
                continue;
            }
            let origin = state.world.w_axis.truncate();
            let delta = origin - state.last_origin;
            let distance = delta.length();
            let effective_dt = if prewarm.is_some() {
                dt
            } else {
                dt * state.emitter.simulation_speed
            };
            state.velocity = module_step::emitter_velocity(delta, effective_dt);
            state.last_origin = origin;
            if state.emitter.simulation_space == ParticleSimulationSpace3D::Local {
                follow_deltas[index] =
                    simulation_space::follow_delta(state.local_world, state.world);
                state.local_world = state.world;
            }
            let old_clock = state.clock;
            let new_clock = old_clock + f64::from(effective_dt);
            state.clock = new_clock;
            if !state.emitter.enabled {
                continue;
            }
            let (emitting_seconds, burst_spawn) =
                state
                    .emitter
                    .emission_due(old_clock, new_clock, effective_dt);
            let window_open = emitting_seconds > 0.0
                || state.emitter.emission_window_open(old_clock)
                || state.emitter.emission_window_open(new_clock);
            if emitting_seconds > 0.0 {
                state.accumulator += state.emitter.rate * emitting_seconds;
                let spawn = state.accumulator.floor().max(0.0) as usize;
                state.accumulator -= spawn as f32;
                if spawn > 0 {
                    spawn_jobs.push((state.id, origin, state.emitter.clone(), spawn));
                }
            }
            if state.emitter.rate_over_distance > 0.0 {
                // Distance emission follows unscaled world distance, but a
                // frozen emitter (speed 0) must not emit at all. A legacy zero
                // dt step at a positive speed still emits by distance.
                if window_open && state.emitter.simulation_speed > 0.0 {
                    let due =
                        state.distance_accumulator + distance * state.emitter.rate_over_distance;
                    let spawn = if due.is_finite() {
                        due.floor().max(0.0) as usize
                    } else {
                        usize::MAX
                    };
                    state.distance_accumulator = if due.is_finite() {
                        due - spawn as f32
                    } else {
                        0.0
                    };
                    if spawn > 0 {
                        spawn_jobs.push((state.id, origin, state.emitter.clone(), spawn));
                    }
                } else {
                    state.distance_accumulator = 0.0;
                }
            }
            if burst_spawn > 0 {
                spawn_jobs.push((state.id, origin, state.emitter.clone(), burst_spawn));
            }
        }
        // Particles appended from here on were born during a prewarm substep
        // (including sub-emitter children owned by another emitter) and are
        // advanced even when their owning emitter was not the prewarm target.
        let warm_start = self.particles.len();
        for (emitter_id, origin, emitter, spawn) in spawn_jobs {
            self.spawn_particles(origin, emitter_id, &emitter, spawn, 0, Vec3::ZERO);
        }
        let mut lookup = std::collections::BTreeMap::new();
        let mut worlds = Vec::with_capacity(self.emitters.len());
        let mut inverses = Vec::with_capacity(self.emitters.len());
        for (index, state) in self.emitters.iter().enumerate() {
            lookup.insert(state.id, index);
            worlds.push(state.world);
            inverses.push(state.world.inverse());
        }
        let has_sub_emitters = self
            .emitters
            .iter()
            .any(|state| !state.emitter.sub_emitters.is_empty());
        let mut world_step = world_collision::for_emitters(&self.emitters, scene);
        let mut trigger_emits = Vec::new();
        let Self {
            emitters,
            particles,
            particle_emitters,
            particle_depths,
            particle_trails,
            particle_bases,
            particle_sprite_keys,
            particle_triggers,
            trigger_events,
            collision_events,
            ..
        } = self;
        for (index, particle) in particles.iter_mut().enumerate() {
            if prewarm.is_some_and(|id| particle_emitters[index] != id && index < warm_start) {
                continue;
            }
            let emitter_index = lookup.get(&particle_emitters[index]).copied();
            let mut collision_step =
                emitter_index.map(|emitter_index| collision_events::CollisionEventStep {
                    events: &mut *collision_events,
                    owner: emitters[emitter_index].owner,
                    emitter: particle_emitters[index],
                    particle: index as u32,
                });
            let mut trigger_step = emitter_index.map(|emitter_index| trigger::TriggerStep {
                state: &mut particle_triggers[index],
                events: &mut *trigger_events,
                emits: &mut trigger_emits,
                emitter_id: particle_emitters[index],
                owner: emitters[emitter_index].owner,
                particle: index as u32,
                depth: particle_depths[index],
            });
            let (modules, world, inverse, gravity, curves, particle_dt) = match emitter_index {
                Some(emitter_index) => {
                    let emitter = &emitters[emitter_index].emitter;
                    let particle_dt = if prewarm.is_some() {
                        dt
                    } else {
                        dt * emitter.simulation_speed
                    };
                    (
                        emitter.modules.as_slice(),
                        worlds[emitter_index],
                        inverses[emitter_index],
                        emitter.gravity,
                        EmitterCurves3D::from_emitter(emitter),
                        particle_dt,
                    )
                }
                None => (
                    &[][..],
                    Mat4::IDENTITY,
                    Mat4::IDENTITY,
                    0.0,
                    EmitterCurves3D::default(),
                    dt,
                ),
            };
            // `Local` simulation space: existing particles follow the emitter's
            // transform delta before this step's world-space integration. New
            // particles spawned above are already in the current world frame.
            if index < warm_start
                && let Some(delta) =
                    emitter_index.and_then(|emitter_index| follow_deltas[emitter_index])
                && simulation_space::apply_follow_delta(particle, delta)
                && let Some(trail) = particle_trails[index].as_mut()
            {
                trail.transform(delta);
            }
            module_step::integrate_particle(
                particle,
                modules,
                world,
                inverse,
                gravity,
                curves,
                particle_bases[index],
                particle_dt,
                world_step.as_mut(),
                trigger_step.as_mut(),
                collision_step.as_mut(),
                &external_forces,
            );
            if let Some(trail) = particle_trails[index].as_mut() {
                trail.sample(particle.position, particle.age);
            }
        }
        let mut write = 0;
        let mut dying: Vec<(Particle3D, u32, u32)> = Vec::new();
        for read in 0..particles.len() {
            let eligible =
                prewarm.is_none_or(|id| particle_emitters[read] == id || read >= warm_start);
            if !eligible || particles[read].age < particles[read].lifetime {
                if write != read {
                    particles[write] = particles[read];
                    particle_emitters[write] = particle_emitters[read];
                    particle_depths[write] = particle_depths[read];
                    particle_trails.swap(write, read);
                    particle_bases[write] = particle_bases[read];
                    particle_sprite_keys[write] = particle_sprite_keys[read];
                    particle_triggers[write] = particle_triggers[read];
                }
                write += 1;
            } else if has_sub_emitters {
                dying.push((
                    particles[read],
                    particle_emitters[read],
                    particle_depths[read],
                ));
            }
        }
        particles.truncate(write);
        particle_emitters.truncate(write);
        particle_depths.truncate(write);
        particle_trails.truncate(write);
        particle_bases.truncate(write);
        particle_sprite_keys.truncate(write);
        particle_triggers.truncate(write);
        self.process_trigger_emits(trigger_emits);
        for (particle, emitter_id, depth) in dying {
            self.trigger_sub_emitters(&particle, emitter_id, depth, SubEmitterEvent::Death);
        }
        Ok(())
    }

    /// Emits an immediate burst from one existing emitter. Returns the number
    /// of particles actually spawned (bounded by capacity), including any
    /// sub-emitter children triggered by the burst's births.
    /// # Errors
    /// Rejects invalid scene transforms or unknown emitters.
    pub fn burst(
        &mut self,
        scene: &SceneGraph,
        owner: NodeId,
        count: usize,
    ) -> Result<usize, GameplayError> {
        let Some(index) = self
            .emitters
            .iter()
            .position(|state| state.owner == owner && state.active)
        else {
            return Ok(0);
        };
        let emitter = self.emitters[index].emitter.clone();
        let emitter_id = self.emitters[index].id;
        let matrix = scene.world_matrix(owner)?;
        if !matrix.is_finite() {
            return Err("invalid particle emitter transform".into());
        }
        if count > 0 && emitter.simulation_space == ParticleSimulationSpace3D::Local {
            // A burst can run between ticks after the node moved: catch existing
            // local particles up to this transform before spawning new ones.
            self.follow_local_emitter_now(index, matrix);
        }
        let before = self.particles.len();
        self.spawn_particles(
            matrix.w_axis.truncate(),
            emitter_id,
            &emitter,
            count,
            0,
            Vec3::ZERO,
        );
        Ok(self.particles.len() - before)
    }

    /// Replaces one emitter's authored parameters after validation.
    /// # Errors
    /// Rejects invalid emitter descriptors.
    pub fn set_emitter(
        &mut self,
        owner: NodeId,
        emitter: ParticleEmitter3D,
    ) -> Result<bool, GameplayError> {
        if !emitter.valid() {
            return Err("invalid particle emitter descriptor".into());
        }
        validate_particle_emitter_links(
            self.emitters
                .iter()
                .filter(|state| state.active && state.owner != owner)
                .map(|state| &state.emitter)
                .chain(std::iter::once(&emitter)),
        )?;
        let Some(state) = self
            .emitters
            .iter_mut()
            .find(|state| state.owner == owner && state.active)
        else {
            return Ok(false);
        };
        let emitter_id = state.id;
        let space_changed = state.emitter.simulation_space != emitter.simulation_space;
        state.emitter = emitter;
        if space_changed {
            state.local_world = state.world;
        }
        self.reset_trigger_states(emitter_id);
        Ok(true)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "spawn loop keeps the legacy RNG draw order and spawn-time module application explicit"
    )]
    fn spawn_particles(
        &mut self,
        origin: Vec3,
        emitter_id: u32,
        emitter: &ParticleEmitter3D,
        mut count: usize,
        depth: u32,
        inherited_velocity: Vec3,
    ) {
        // Emitter velocity is the previous step's origin delta; before the
        // first step initial/burst spawns inherit zero. Module multipliers sum.
        let state_index = self
            .emitters
            .iter()
            .position(|state| state.id == emitter_id);
        let state = state_index.map(|index| &self.emitters[index]);
        let emitter_velocity = state.map_or(Vec3::ZERO, |state| state.velocity);
        // `LifetimeByEmitterSpeed` reads the same measured emitter velocity and
        // only scales the spawn lifetime; existing particles keep theirs.
        let lifetime = lifetime_speed::spawn_lifetime(emitter, emitter_velocity);
        let (world, trigger_inverse) = state.map_or((Mat4::IDENTITY, Mat4::IDENTITY), |state| {
            (state.world, state.world.inverse())
        });
        if emitter.simulation_space == ParticleSimulationSpace3D::Local
            && let Some(index) = state_index
            && self.emitters[index].local_world != world
        {
            // Catch up an emitter with a pending follow delta before spawning
            // (a reactivation burst, or a prewarm sub-emitter target this pass
            // did not advance). Otherwise the next step's delta would also
            // move the freshly born particles.
            self.follow_local_emitter_now(index, world);
        }
        let inherit_multiplier: f32 = emitter
            .modules
            .iter()
            .filter_map(|module| match module {
                ParticleModule3D::InheritVelocity { multiplier } => Some(*multiplier),
                _ => None,
            })
            .sum();
        let inherited_emitter_velocity = emitter_velocity * inherit_multiplier;
        let curves = EmitterCurves3D::from_emitter(emitter);
        while count > 0 && self.particles.len() < self.capacity {
            let direction = self.random_emitter_direction(emitter);
            let jitter = self.random_shape_point(emitter.shape);
            let mut velocity = direction * emitter.speed + jitter;
            // `Local` spawns sample the legacy local offset/direction and then
            // transform them into world with the emitter's current matrix.
            if emitter.simulation_space == ParticleSimulationSpace3D::Local {
                velocity = world.transform_vector3(velocity);
            }
            if inherited_velocity != Vec3::ZERO {
                velocity += inherited_velocity;
            }
            if inherited_emitter_velocity != Vec3::ZERO {
                velocity += inherited_emitter_velocity;
            }
            let mut color = emitter.color;
            if emitter.color_jitter > 0.0 {
                for channel in 0..3 {
                    color[channel] = (color[channel]
                        + self.random_signed() * emitter.color_jitter * 0.25)
                        .clamp(0.0, 1.0);
                }
            }
            let size = if emitter.size_jitter > 0.0 {
                (emitter.size * (1.0 + self.random_signed() * emitter.size_jitter * 0.5)).max(0.1)
            } else {
                emitter.size
            };
            // Rotation draws happen after every legacy draw so zero ranges keep
            // the pre-rotation RNG stream bit-for-bit compatible.
            let rotation = self.random_range(emitter.rotation_min, emitter.rotation_max);
            let angular_velocity =
                self.random_range(emitter.angular_velocity_min, emitter.angular_velocity_max);
            let position = if emitter.simulation_space == ParticleSimulationSpace3D::Local {
                (origin + world.transform_vector3(jitter)).to_array()
            } else {
                (origin + jitter).to_array()
            };
            let trigger_mask = trigger::spawn_mask(&emitter.modules, trigger_inverse, position);
            let end_color = emitter.color_end.unwrap_or(color);
            let end_size = emitter.size_end.unwrap_or(size);
            // A separate counter (not the particle RNG) keeps the legacy RNG
            // stream identical when new modules are present.
            let random_key = self.next_particle_random;
            self.next_particle_random = self.next_particle_random.wrapping_add(0x9e37_79b9);
            // Dedicated sprite-frame key: consumed for every particle so the
            // value never depends on whether `texture_sheet.random_start` is
            // set, and separate from both the legacy RNG and module keys.
            let sprite_key = self.next_sprite_random;
            self.next_sprite_random = self.next_sprite_random.wrapping_add(0x9e37_79b9);
            // Over-lifetime curves are sampled at normalised age zero at birth
            // so an initial burst already renders the curves' first value.
            // With no curves this is a no-op and the legacy fields stay
            // bit-for-bit identical.
            let mut visible_color = color;
            let mut visible_end_color = end_color;
            let mut visible_size = size;
            let mut visible_end_size = end_size;
            let mut visible_angular_velocity = angular_velocity;
            curves.apply(
                0.0,
                lifetime,
                &mut visible_color,
                &mut visible_end_color,
                &mut visible_size,
                &mut visible_end_size,
                &mut visible_angular_velocity,
            );
            self.particles.push(Particle3D {
                position,
                velocity: velocity.to_array(),
                age: 0.0,
                lifetime,
                color: visible_color,
                end_color: visible_end_color,
                size: visible_size,
                end_size: visible_end_size,
                damping: emitter.damping,
                rotation,
                angular_velocity: visible_angular_velocity,
            });
            self.particle_emitters.push(emitter_id);
            self.particle_depths.push(depth);
            self.particle_bases.push(ParticleBase3D {
                color,
                end_color,
                size,
                end_size,
                angular_velocity,
                random: random_key,
            });
            self.particle_sprite_keys.push(sprite_key);
            self.particle_triggers.push(trigger_mask);
            self.particle_trails.push(
                emitter
                    .trail
                    .as_ref()
                    .filter(|trail| trail.enabled)
                    .map(|trail| Box::new(TrailState::new(trail.clone(), position))),
            );
            count -= 1;
            if !emitter.sub_emitters.is_empty()
                && let Some(&born) = self.particles.last()
            {
                self.trigger_sub_emitters(&born, emitter_id, depth, SubEmitterEvent::Birth);
            }
        }
    }

    /// Resets all particles, trail histories, emitter accumulators and the
    /// trigger/collision event logs.
    ///
    /// The lifecycle clock restarts, so a `prewarm`-enabled active emitter
    /// immediately runs its prewarm pass again (using its last observed world
    /// transform). `clear` does not reseed the RNG: the re-prewarm continues
    /// the existing deterministic stream. To keep an empty state after `clear`,
    /// deactivate the emitter or set `prewarm = false` first.
    /// `Local` simulation-space tracking restarts at each emitter's last
    /// observed world transform, so clearing never leaves a pending jump.
    pub fn clear(&mut self) {
        self.particles.clear();
        self.particle_emitters.clear();
        self.particle_depths.clear();
        self.particle_trails.clear();
        self.particle_bases.clear();
        self.particle_sprite_keys.clear();
        self.particle_triggers.clear();
        self.trigger_events.clear();
        self.collision_events.clear();
        for state in &mut self.emitters {
            state.reset_emission();
            state.local_world = state.world;
        }
        let prewarm_ids: Vec<u32> = self
            .emitters
            .iter()
            .filter(|state| state.active && state.emitter.prewarm)
            .map(|state| state.id)
            .collect();
        // A scene-less re-prewarm cannot sample `ExternalForces` volumes (or
        // `WorldCollision`), so it cannot fail on them; every other prewarm
        // path has a scene and propagates the error.
        let _ = self.prewarm_activated(&prewarm_ids, None);
    }

    #[must_use]
    pub fn particles(&self) -> &[Particle3D] {
        &self.particles
    }

    /// Per-particle UV selector for host renderers.
    ///
    /// Returns the `[u_min, v_min, u_max, v_max]` atlas rectangle that the
    /// live particle at `index` should sample, or `None` when its emitter is
    /// untextured (or the index is out of range), in which case hosts must
    /// keep their legacy untextured/white billboard path. An emitter with
    /// `texture: Some` and no `texture_sheet` returns the full `[0, 0, 1, 1]`
    /// rectangle. The frame is derived from the particle's `age`/`lifetime`
    /// and the emitter's current sheet on every call; selection never mutates
    /// the simulation and never consumes a random number. A missing or
    /// undecodable texture is resolved by the host, which samples its white
    /// fallback with these UVs, giving the legacy white quad.
    #[must_use]
    pub fn sprite_frame(&self, index: usize) -> Option<[f32; 4]> {
        let particle = self.particles.get(index)?;
        let emitter = self.emitter_for_particle(index)?;
        emitter.texture.as_deref()?;
        match emitter.texture_sheet.as_ref() {
            Some(sheet) => sheet.uv_at(
                particle.age,
                particle.lifetime,
                self.particle_sprite_keys.get(index).copied().unwrap_or(0),
            ),
            None => Some([0.0, 0.0, 1.0, 1.0]),
        }
    }

    /// Logical texture key for the live particle at `index`, or `None` when
    /// the particle is untextured (or `index` is out of range). Hosts resolve
    /// the key through their asset texture cache and keep the white fallback
    /// when the key is missing or undecodable.
    #[must_use]
    pub fn particle_texture(&self, index: usize) -> Option<&str> {
        self.emitter_for_particle(index)?.texture.as_deref()
    }

    /// Whether any live particle's emitter carries a texture. Hosts use this
    /// as the cheap switch between the new textured billboard path and the
    /// legacy untextured path (whose geometry is left bit-for-bit unchanged).
    #[must_use]
    pub fn has_textured_particles(&self) -> bool {
        let textured: std::collections::BTreeSet<u32> = self
            .emitters
            .iter()
            .filter(|state| state.emitter.texture.is_some())
            .map(|state| state.id)
            .collect();
        !textured.is_empty()
            && self
                .particle_emitters
                .iter()
                .any(|emitter| textured.contains(emitter))
    }

    /// Every texture key referenced by an emitter tracked by this system
    /// (active emitters plus retired emitters still holding live particles),
    /// including both billboard textures ([`ParticleEmitter3D::texture`]) and
    /// trail textures ([`ParticleTrail3D::texture`]). Hosts use this to
    /// refresh their particle texture cache before building textured billboard
    /// and trail batches. Trail keys captured at birth are included as well,
    /// so replacing an emitter cannot drop a texture a live trail still uses.
    #[must_use]
    pub fn particle_texture_keys(&self) -> std::collections::BTreeSet<&str> {
        self.emitters
            .iter()
            .flat_map(|state| {
                state.emitter.texture.as_deref().into_iter().chain(
                    state
                        .emitter
                        .trail
                        .as_ref()
                        .and_then(|trail| trail.texture.as_deref()),
                )
            })
            .chain(
                self.particle_trails
                    .iter()
                    .filter_map(|trail| trail.as_deref().and_then(TrailState::texture)),
            )
            .collect()
    }

    /// Whether any live particle's captured trail settings carry a texture.
    /// Hosts use this as the switch for the textured trail path; `false` keeps
    /// the legacy untextured trail geometry bit-for-bit unchanged.
    #[must_use]
    pub fn has_textured_trails(&self) -> bool {
        self.particle_trails.iter().any(|trail| {
            trail
                .as_deref()
                .is_some_and(|trail| trail.texture().is_some())
        })
    }

    /// Every trail texture key referenced by a live trail history (captured at
    /// the particle's birth). Hosts that need to distinguish trail textures
    /// (for example to preload or bind them) can use this subset of
    /// [`Self::particle_texture_keys`].
    #[must_use]
    pub fn trail_texture_keys(&self) -> std::collections::BTreeSet<&str> {
        self.particle_trails
            .iter()
            .filter_map(|trail| trail.as_deref().and_then(TrailState::texture))
            .collect()
    }

    /// Logical trail texture key for the live particle at `index`, or `None`
    /// when the particle has no trail, its captured trail is untextured, or
    /// the index is out of range.
    #[must_use]
    pub fn trail_texture(&self, particle_index: usize) -> Option<&str> {
        self.particle_trails
            .get(particle_index)?
            .as_deref()?
            .texture()
    }

    /// Captured trail texture settings for the live particle at `index`, or
    /// `None` when it has no trail, its trail is untextured, or the index is
    /// out of range. The settings come from the trail config captured when the
    /// particle was born (like its width and alpha), so changing an emitter's
    /// trail with [`Self::set_emitter`] only affects particles spawned after.
    #[must_use]
    pub fn trail_texture_settings(&self, particle_index: usize) -> Option<ParticleTrailTexture3D> {
        self.particle_trails
            .get(particle_index)?
            .as_deref()?
            .texture_settings()
    }

    fn emitter_for_particle(&self, index: usize) -> Option<&ParticleEmitter3D> {
        let emitter_id = *self.particle_emitters.get(index)?;
        self.emitters
            .iter()
            .find(|state| state.id == emitter_id)
            .map(|state| &state.emitter)
    }

    /// World-space snapshots of the live particle trails, oldest/tail vertex
    /// first. Strips are ordered by particle index and each is bounded by its
    /// emitter's `max_points`. A freshly born particle has a single-vertex strip
    /// (renderers skip strips with fewer than two vertices). Empty when no
    /// particle has an enabled trail; pausing leaves the snapshots unchanged.
    #[must_use]
    pub fn trail_strips(&self) -> Vec<ParticleTrailStrip3D> {
        self.particle_trails
            .iter()
            .enumerate()
            .filter_map(|(index, trail)| {
                let trail = trail.as_deref()?;
                let particle = self.particles.get(index)?;
                Some(trail.snapshot(index, particle))
            })
            .collect()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.particles.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }

    #[must_use]
    pub fn emitter_count(&self) -> usize {
        self.emitters.iter().filter(|state| state.active).count()
    }

    /// Enables or disables continuous emission for one emitter. Existing
    /// particles continue to integrate.
    /// # Errors
    /// Rejects unknown emitters.
    pub fn set_enabled(&mut self, owner: NodeId, enabled: bool) -> Result<bool, GameplayError> {
        let Some(state) = self
            .emitters
            .iter_mut()
            .find(|state| state.owner == owner && state.active)
        else {
            return Ok(false);
        };
        state.emitter.enabled = enabled;
        Ok(true)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod lifecycle_tests;

#[cfg(test)]
mod prewarm_speed_tests;
