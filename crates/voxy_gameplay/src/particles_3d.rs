//! Bounded deterministic CPU particle emitters for gameplay VFX.

use crate::GameplayError;
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use voxy_scene::{NodeId, SceneGraph, Transform};

mod helpers;
mod lifecycle;
mod shapes;
mod trails;
use helpers::*;
pub use lifecycle::ParticleBurst3D;
pub use shapes::ParticleShape3D;
use trails::TrailState;
pub use trails::{ParticleTrail3D, ParticleTrailStrip3D, ParticleTrailVertex3D};

/// Bounding shape shared by particle force fields and colliders.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParticleFieldShape3D {
    Sphere {
        radius: f32,
    },
    Box {
        half_extents: [f32; 3],
    },
    Cylinder {
        radius: f32,
        half_height: f32,
    },
    Torus {
        major_radius: f32,
        minor_radius: f32,
    },
}

impl ParticleFieldShape3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        match self {
            Self::Sphere { radius } => radius.is_finite() && (0.001..=1000.0).contains(radius),
            Self::Box { half_extents } => half_extents
                .iter()
                .all(|extent| extent.is_finite() && (0.001..=1000.0).contains(extent)),
            Self::Cylinder {
                radius,
                half_height,
            } => {
                radius.is_finite()
                    && (0.001..=1000.0).contains(radius)
                    && half_height.is_finite()
                    && (0.001..=1000.0).contains(half_height)
            }
            Self::Torus {
                major_radius,
                minor_radius,
            } => {
                major_radius.is_finite()
                    && (0.001..=1000.0).contains(major_radius)
                    && minor_radius.is_finite()
                    && (0.001..=1000.0).contains(minor_radius)
                    && major_radius > minor_radius
            }
        }
    }
}

fn default_particle_gravity() -> f32 {
    -9.81
}
fn default_strength_inside() -> f32 {
    1.0
}
fn default_falloff_end() -> f32 {
    1.0
}
fn default_one() -> f32 {
    1.0
}
fn default_noise_frequency() -> f32 {
    1.0
}
fn default_noise_octaves() -> u8 {
    1
}
fn default_sub_emitter_count() -> u32 {
    1
}
fn default_sub_emitter_max_depth() -> u32 {
    1
}

/// One post-spawn behaviour owned by an emitter (Stride-style particle updater).
///
/// Shapes are expressed in the emitter's local space around `offset`; the
/// emitter transform position, rotation and scale therefore move the module.
/// `fixed` is a world-space vector that ignores emitter orientation and scale.
/// `Noise` is also sampled in emitter-local space and its acceleration is
/// rotated back into world space, so a moving or rotating emitter carries the
/// turbulence field with it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParticleModule3D {
    ForceField {
        shape: ParticleFieldShape3D,
        #[serde(default)]
        offset: [f32; 3],
        #[serde(default = "default_strength_inside")]
        strength_inside: f32,
        #[serde(default)]
        strength_outside: f32,
        #[serde(default)]
        falloff_start: f32,
        #[serde(default = "default_falloff_end")]
        falloff_end: f32,
        #[serde(default)]
        directed: f32,
        #[serde(default)]
        vortex: f32,
        #[serde(default)]
        repulsive: f32,
        #[serde(default)]
        fixed: [f32; 3],
        #[serde(default = "default_one")]
        energy_conservation: f32,
    },
    Collider {
        shape: ParticleFieldShape3D,
        #[serde(default)]
        offset: [f32; 3],
        #[serde(default)]
        hollow: bool,
        #[serde(default)]
        kill: bool,
        #[serde(default = "default_one")]
        restitution: f32,
        #[serde(default)]
        friction: f32,
    },
    /// Deterministic, time-independent 3D value noise sampled in the emitter's
    /// local space. The resulting vector has length at most one and is applied
    /// as an acceleration of at most `strength` world units per second squared.
    Noise {
        /// Maximum acceleration magnitude; `0.0` bypasses the module entirely.
        #[serde(default = "default_one")]
        strength: f32,
        /// Spatial frequency multiplier in emitter-local space per world unit.
        #[serde(default = "default_noise_frequency")]
        frequency: f32,
        /// Constant local-space translation of the noise lookup position.
        #[serde(default)]
        scroll: [f32; 3],
        /// Integer hash seed selecting the noise pattern.
        #[serde(default)]
        seed: u32,
        /// Fractal octave count in `1..=MAX_NOISE_OCTAVES`.
        #[serde(default = "default_noise_octaves")]
        octaves: u8,
    },
}

fn finite_bounded(values: impl IntoIterator<Item = f32>, limit: f32) -> bool {
    values
        .into_iter()
        .all(|value| value.is_finite() && value.abs() <= limit)
}

impl ParticleModule3D {
    /// Maximum modules accepted on one emitter.
    pub const MAX_PER_EMITTER: usize = 16;
    /// Largest accepted noise octave count.
    pub const MAX_NOISE_OCTAVES: u8 = 8;
    /// Largest accepted noise frequency multiplier.
    pub const MAX_NOISE_FREQUENCY: f32 = 1_000.0;

    #[must_use]
    pub fn valid(&self) -> bool {
        match self {
            Self::ForceField {
                shape,
                offset,
                strength_inside,
                strength_outside,
                falloff_start,
                falloff_end,
                directed,
                vortex,
                repulsive,
                fixed,
                energy_conservation,
            } => {
                shape.valid()
                    && finite_bounded(offset.iter().copied(), 1000.0)
                    && finite_bounded([*strength_inside, *strength_outside], 10_000.0)
                    && falloff_start.is_finite()
                    && falloff_end.is_finite()
                    && *falloff_start >= 0.0
                    && *falloff_end > *falloff_start
                    && *falloff_end <= 10.0
                    && finite_bounded([*directed, *vortex, *repulsive], 10_000.0)
                    && finite_bounded(fixed.iter().copied(), 10_000.0)
                    && energy_conservation.is_finite()
                    && (0.0..=1.0).contains(energy_conservation)
            }
            Self::Collider {
                shape,
                offset,
                hollow: _,
                kill: _,
                restitution,
                friction,
            } => {
                shape.valid()
                    && finite_bounded(offset.iter().copied(), 1000.0)
                    && restitution.is_finite()
                    && (0.0..=1.0).contains(restitution)
                    && friction.is_finite()
                    && (0.0..=1.0).contains(friction)
            }
            Self::Noise {
                strength,
                frequency,
                scroll,
                seed: _,
                octaves,
            } => {
                strength.is_finite()
                    && strength.abs() <= 10_000.0
                    && frequency.is_finite()
                    && (0.0..=Self::MAX_NOISE_FREQUENCY).contains(frequency)
                    && finite_bounded(scroll.iter().copied(), 10_000.0)
                    && (1..=Self::MAX_NOISE_OCTAVES).contains(octaves)
            }
        }
    }
}

fn valid_emitter_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= ParticleEmitter3D::MAX_NAME_LEN
}

fn valid_billboard_range(min: f32, max: f32, limit: f32) -> bool {
    min.is_finite() && max.is_finite() && min >= -limit && max <= limit && min <= max
}

/// One child-emitter rule triggered by a parent particle's birth or death.
///
/// `target` names an active emitter in the same scene (`ParticleEmitter3D.name`).
/// Child particles use the target emitter's descriptor and modules, spawn at
/// the parent particle's position, and carry the parent's recursion depth plus
/// one. A rule fires only while `parent_depth < max_depth`, so cycles terminate
/// after at most [`ParticleSubEmitter3D::MAX_DEPTH`] generations. `count` is
/// bounded per trigger and the system-wide particle `capacity` caps all output.
/// Sub-emitter spawning is triggered emission: unlike continuous `rate`, it
/// ignores the target's `enabled` flag but requires the target to be active.
/// `inherit_velocity` adds `parent_velocity * inherit_velocity` to each child.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleSubEmitter3D {
    /// Unique `name` of an active emitter whose descriptor spawns the children.
    pub target: String,
    /// Fire when a parent particle is spawned.
    #[serde(default)]
    pub on_birth: bool,
    /// Fire when a parent particle expires or is killed by a collider.
    #[serde(default)]
    pub on_death: bool,
    /// Children spawned per firing parent particle (bounded by capacity).
    #[serde(default = "default_sub_emitter_count")]
    pub count: u32,
    /// Children may be spawned while parent depth is below this value.
    #[serde(default = "default_sub_emitter_max_depth")]
    pub max_depth: u32,
    /// Fraction of the parent's velocity added to each child's velocity.
    #[serde(default)]
    pub inherit_velocity: f32,
}

impl ParticleSubEmitter3D {
    /// Maximum sub-emitter rules accepted on one emitter.
    pub const MAX_PER_EMITTER: usize = 16;
    /// Maximum children spawned by one trigger.
    pub const MAX_COUNT: u32 = 64;
    /// Hard recursion limit: children may not exceed this depth.
    pub const MAX_DEPTH: u32 = 8;

    #[must_use]
    pub fn valid(&self) -> bool {
        valid_emitter_name(&self.target)
            && (self.on_birth || self.on_death)
            && (1..=Self::MAX_COUNT).contains(&self.count)
            && (1..=Self::MAX_DEPTH).contains(&self.max_depth)
            && self.inherit_velocity.is_finite()
            && (0.0..=1.0).contains(&self.inherit_velocity)
    }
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
    /// Ordered post-spawn modules (force fields and colliders) for this emitter.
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
            shape: ParticleShape3D::default(),
            direction: None,
            cone_angle: None,
            enabled: true,
            initial_burst: 0,
            duration: 0.0,
            looping: true,
            start_delay: 0.0,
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
        }
    }
}

impl ParticleEmitter3D {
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
            && (0.01..=60.0).contains(&self.lifetime)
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
    }
}

/// One live particle. Positions/velocities are world-space.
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
    emitter: ParticleEmitter3D,
    accumulator: f32,
    /// Seconds since this emitter became active (including start delays).
    clock: f64,
    /// World-space origin at the previous step, for `rate_over_distance`.
    last_origin: Vec3,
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
            emitter,
            accumulator: 0.0,
            clock: 0.0,
            last_origin: world.w_axis.truncate(),
            distance_accumulator: 0.0,
        }
    }

    /// Restarts the emission lifecycle from clock zero at the current origin.
    fn reset_emission(&mut self) {
        self.accumulator = 0.0;
        self.clock = 0.0;
        self.last_origin = self.world.w_axis.truncate();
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
    next_emitter_id: u32,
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
    /// world matrices or more than 64 emitters.
    pub fn build(scene: &SceneGraph, capacity: usize) -> Result<Self, GameplayError> {
        if capacity == 0 || capacity > 4096 {
            return Err("invalid particle capacity".into());
        }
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
            emitters.push(EmitterState::new(
                owner,
                next_emitter_id,
                world,
                emitter.clone(),
            ));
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
            next_emitter_id,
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
        Ok(system)
    }

    /// Reconciles with authored components so behavior-spawned emitters are tracked.
    /// # Errors
    /// Rejects invalid descriptors, nonfinite transforms or more than 64 emitters.
    pub fn sync(&mut self, scene: &SceneGraph) -> Result<(), GameplayError> {
        validate_particle_emitter_links(
            scene
                .active_components::<ParticleEmitter3D>()
                .map(|(_, emitter)| emitter),
        )?;
        let mut seen = std::collections::BTreeSet::new();
        let mut bursts = Vec::new();
        let mut active_count = 0_usize;
        for (owner, emitter) in scene.active_components::<ParticleEmitter3D>() {
            if !emitter.valid() {
                return Err("invalid game.particle-emitter-3d.v1 descriptor".into());
            }
            let world = scene.world_matrix(owner)?;
            if !world.is_finite() {
                return Err("invalid particle emitter transform".into());
            }
            seen.insert(owner);
            if let Some(state) = self.emitters.iter_mut().find(|state| state.owner == owner) {
                let was_active = state.active;
                state.active = true;
                state.world = world;
                state.emitter = emitter.clone();
                if !was_active {
                    state.reset_emission();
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
                self.emitters
                    .push(EmitterState::new(owner, id, world, emitter.clone()));
                active_count += 1;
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
        // A newly admitted emitter (including one re-entering a streamed group)
        // delivers its initial burst once on activation.
        for (id, origin, emitter, count) in bursts {
            self.spawn_particles(origin, id, &emitter, count, 0, Vec3::ZERO);
        }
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
        self.emitters
            .push(EmitterState::new(owner, id, world, emitter));
        let initial_burst = self
            .emitters
            .last()
            .map_or(0, |state| state.emitter.initial_burst);
        if initial_burst > 0 {
            self.burst(scene, owner, initial_burst as usize)?;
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

    #[expect(
        clippy::too_many_lines,
        reason = "ordered spawn, module and collider integration stays in one deterministic step"
    )]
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
        let mut spawn_jobs: Vec<(u32, Vec3, ParticleEmitter3D, usize)> = Vec::new();
        for state in &mut self.emitters {
            if !state.active {
                continue;
            }
            let origin = state.world.w_axis.truncate();
            let distance = (origin - state.last_origin).length();
            state.last_origin = origin;
            let old_clock = state.clock;
            let new_clock = old_clock + f64::from(dt);
            state.clock = new_clock;
            if !state.emitter.enabled {
                continue;
            }
            let (emitting_seconds, burst_spawn) =
                state.emitter.emission_due(old_clock, new_clock, dt);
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
                if window_open {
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
        let Self {
            emitters,
            particles,
            particle_emitters,
            particle_depths,
            particle_trails,
            ..
        } = self;
        for (index, particle) in particles.iter_mut().enumerate() {
            particle.age += dt;
            let emitter_id = particle_emitters[index];
            let emitter_index = lookup.get(&emitter_id).copied();
            let gravity = emitter_index.map_or([0.0; 3], |emitter_index| {
                [0.0, emitters[emitter_index].emitter.gravity, 0.0]
            });
            let damping = (-particle.damping * dt).exp();
            for axis in 0..3 {
                particle.velocity[axis] = particle.velocity[axis] * damping + gravity[axis] * dt;
            }
            let mut position = Vec3::from_array(particle.position);
            let mut velocity = Vec3::from_array(particle.velocity);
            let mut displacement = Vec3::ZERO;
            if let Some(emitter_index) = emitter_index
                && !emitters[emitter_index].emitter.modules.is_empty()
            {
                let world = worlds[emitter_index];
                let inverse = inverses[emitter_index];
                if inverse.is_finite() {
                    for module in &emitters[emitter_index].emitter.modules {
                        match module {
                            ParticleModule3D::ForceField {
                                shape,
                                offset,
                                strength_inside,
                                strength_outside,
                                falloff_start,
                                falloff_end,
                                directed,
                                vortex,
                                repulsive,
                                fixed,
                                energy_conservation,
                            } => {
                                let local =
                                    inverse.transform_point3(position) - Vec3::from_array(*offset);
                                let (distance, radial, axis, tangent) = field_basis(shape, local);
                                let span = (falloff_end - falloff_start).max(f32::EPSILON);
                                let blend = ((distance - falloff_start) / span).clamp(0.0, 1.0);
                                let strength =
                                    strength_inside + (strength_outside - strength_inside) * blend;
                                let local_force =
                                    axis * *directed + tangent * *vortex + radial * *repulsive;
                                let magnitude = local_force.length();
                                let world_force = if magnitude > 0.0 {
                                    let direction = world.transform_vector3(local_force);
                                    if direction.length_squared() > 1.0e-12 {
                                        direction.normalize() * (strength * magnitude)
                                    } else {
                                        Vec3::ZERO
                                    }
                                } else {
                                    Vec3::ZERO
                                };
                                let total = world_force + Vec3::from_array(*fixed) * strength;
                                velocity += total * (*energy_conservation * dt);
                                displacement += total * ((1.0 - energy_conservation) * dt);
                            }
                            ParticleModule3D::Noise {
                                strength,
                                frequency,
                                scroll,
                                seed,
                                octaves,
                            } => {
                                if *strength == 0.0 {
                                    continue;
                                }
                                let local = inverse.transform_point3(position);
                                let field = particle_noise_sample(
                                    local, *frequency, *scroll, *seed, *octaves,
                                );
                                let magnitude = field.length().min(1.0);
                                if magnitude > 0.0 {
                                    let world_force = world.transform_vector3(field);
                                    velocity += world_force.normalize_or_zero()
                                        * (magnitude * *strength * dt);
                                }
                            }
                            ParticleModule3D::Collider { .. } => {}
                        }
                    }
                }
            }
            let mut previous = position;
            position += velocity * dt + displacement;
            if let Some(emitter_index) = emitter_index
                && !emitters[emitter_index].emitter.modules.is_empty()
            {
                let world = worlds[emitter_index];
                let inverse = inverses[emitter_index];
                if inverse.is_finite() {
                    let mut alive = true;
                    for module in &emitters[emitter_index].emitter.modules {
                        let ParticleModule3D::Collider {
                            shape,
                            offset,
                            hollow,
                            kill,
                            restitution,
                            friction,
                        } = module
                        else {
                            continue;
                        };
                        let (contact, killed) = resolve_collider(
                            shape,
                            *offset,
                            *hollow,
                            *kill,
                            *restitution,
                            *friction,
                            world,
                            inverse,
                            previous,
                            &mut position,
                            &mut velocity,
                        );
                        if contact {
                            previous = position;
                        }
                        if killed {
                            alive = false;
                            break;
                        }
                    }
                    if !alive {
                        particle.age = particle.lifetime;
                    }
                }
            }
            particle.position = position.to_array();
            particle.velocity = velocity.to_array();
            let next_rotation = particle.rotation + particle.angular_velocity * dt;
            particle.rotation = if next_rotation.is_finite() {
                wrap_billboard_rotation(next_rotation)
            } else {
                0.0
            };
            if let Some(trail) = particle_trails[index].as_mut() {
                trail.sample(particle.position, particle.age);
            }
        }
        let mut write = 0;
        let mut dying: Vec<(Particle3D, u32, u32)> = Vec::new();
        for read in 0..particles.len() {
            if particles[read].age < particles[read].lifetime {
                if write != read {
                    particles[write] = particles[read];
                    particle_emitters[write] = particle_emitters[read];
                    particle_depths[write] = particle_depths[read];
                    particle_trails.swap(write, read);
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
        state.emitter = emitter;
        Ok(true)
    }

    fn spawn_particles(
        &mut self,
        origin: Vec3,
        emitter_id: u32,
        emitter: &ParticleEmitter3D,
        mut count: usize,
        depth: u32,
        inherited_velocity: Vec3,
    ) {
        while count > 0 && self.particles.len() < self.capacity {
            let direction = self.random_emitter_direction(emitter);
            let jitter = self.random_shape_point(emitter.shape);
            let mut velocity = direction * emitter.speed + jitter;
            if inherited_velocity != Vec3::ZERO {
                velocity += inherited_velocity;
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
            let position = (origin + jitter).to_array();
            self.particles.push(Particle3D {
                position,
                velocity: velocity.to_array(),
                age: 0.0,
                lifetime: emitter.lifetime,
                color,
                end_color: emitter.color_end.unwrap_or(color),
                size,
                end_size: emitter.size_end.unwrap_or(size),
                damping: emitter.damping,
                rotation,
                angular_velocity,
            });
            self.particle_emitters.push(emitter_id);
            self.particle_depths.push(depth);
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

    fn trigger_sub_emitters(
        &mut self,
        parent: &Particle3D,
        parent_emitter_id: u32,
        parent_depth: u32,
        event: SubEmitterEvent,
    ) {
        let Some(parent_state) = self
            .emitters
            .iter()
            .find(|state| state.id == parent_emitter_id)
        else {
            return;
        };
        if parent_state.emitter.sub_emitters.is_empty()
            || parent_depth >= ParticleSubEmitter3D::MAX_DEPTH
        {
            return;
        }
        let rules = parent_state.emitter.sub_emitters.clone();
        for rule in rules {
            let fires = match event {
                SubEmitterEvent::Birth => rule.on_birth,
                SubEmitterEvent::Death => rule.on_death,
            };
            if !fires || parent_depth >= rule.max_depth {
                continue;
            }
            let Some(target) = self.emitters.iter().find(|state| {
                state.active && state.emitter.name.as_deref() == Some(rule.target.as_str())
            }) else {
                continue;
            };
            let target_id = target.id;
            let target_emitter = target.emitter.clone();
            let inherited = Vec3::from_array(parent.velocity) * rule.inherit_velocity;
            self.spawn_particles(
                Vec3::from_array(parent.position),
                target_id,
                &target_emitter,
                rule.count.min(ParticleSubEmitter3D::MAX_COUNT) as usize,
                parent_depth + 1,
                inherited,
            );
        }
    }

    /// Resets all particles, trail histories and emitter accumulators.
    pub fn clear(&mut self) {
        self.particles.clear();
        self.particle_emitters.clear();
        self.particle_depths.clear();
        self.particle_trails.clear();
        for state in &mut self.emitters {
            state.reset_emission();
        }
    }

    #[must_use]
    pub fn particles(&self) -> &[Particle3D] {
        &self.particles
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

    fn random_emitter_direction(&mut self, emitter: &ParticleEmitter3D) -> Vec3 {
        let Some(direction) = emitter.direction else {
            return self.random_direction(emitter.spread);
        };
        let axis = Vec3::from_array(direction).normalize_or_zero();
        let half_angle = emitter.cone_angle.unwrap_or(0.0).to_radians();
        if half_angle <= 0.0 {
            return axis;
        }
        let cos_limit = half_angle.cos();
        let cos_theta = cos_limit + (1.0 - cos_limit) * self.random_unit();
        let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
        let phi = self.random_unit() * std::f32::consts::TAU;
        let helper = if axis.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let tangent = axis.cross(helper).normalize_or_zero();
        let bitangent = axis.cross(tangent).normalize_or_zero();
        (axis * cos_theta + (tangent * phi.cos() + bitangent * phi.sin()) * sin_theta)
            .normalize_or_zero()
    }

    fn random_u32(&mut self) -> u32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        self.seed
    }

    fn random_unit(&mut self) -> f32 {
        (self.random_u32() >> 8) as f32 / 16_777_216.0
    }

    fn random_signed(&mut self) -> f32 {
        self.random_unit() * 2.0 - 1.0
    }

    /// Samples a uniform value in `[min, max]`. A zero-width range (including
    /// the default `0..0`) returns the bound without consuming any RNG draw.
    fn random_range(&mut self, min: f32, max: f32) -> f32 {
        if max > min {
            min + self.random_unit() * (max - min)
        } else {
            min
        }
    }

    fn random_direction(&mut self, spread: f32) -> Vec3 {
        let theta = self.random_unit() * std::f32::consts::TAU;
        let up = 1.0 - spread * self.random_unit();
        let radial = (1.0 - up * up).max(0.0).sqrt();
        Vec3::new(radial * theta.cos(), up, radial * theta.sin()).normalize_or_zero()
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod lifecycle_tests;
