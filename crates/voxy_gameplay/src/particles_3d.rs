//! Bounded deterministic CPU particle emitters for gameplay VFX.

use crate::GameplayError;
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use voxy_scene::{NodeId, SceneGraph, Transform};

/// Spawn-volume shape for an emitter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParticleShape3D {
    #[default]
    Point,
    Sphere {
        radius: f32,
    },
    Box {
        half_extents: [f32; 3],
    },
}

impl ParticleShape3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        match self {
            Self::Point => true,
            Self::Sphere { radius } => radius.is_finite() && (0.0..=1000.0).contains(radius),
            Self::Box { half_extents } => half_extents
                .iter()
                .all(|extent| extent.is_finite() && (0.0..=1000.0).contains(extent)),
        }
    }
}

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

/// One post-spawn behaviour owned by an emitter (Stride-style particle updater).
///
/// Shapes are expressed in the emitter's local space around `offset`; the
/// emitter transform position, rotation and scale therefore move the module.
/// `fixed` is a world-space vector that ignores emitter orientation and scale.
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
}

fn finite_bounded(values: impl IntoIterator<Item = f32>, limit: f32) -> bool {
    values
        .into_iter()
        .all(|value| value.is_finite() && value.abs() <= limit)
}

impl ParticleModule3D {
    /// Maximum modules accepted on one emitter.
    pub const MAX_PER_EMITTER: usize = 16;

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
        }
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
    #[serde(default)]
    pub damping: f32,
    #[serde(default)]
    pub color_jitter: f32,
    #[serde(default)]
    pub size_jitter: f32,
    /// Ordered post-spawn modules (force fields and colliders) for this emitter.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<ParticleModule3D>,
}

fn default_true() -> bool {
    true
}

fn default_color() -> [f32; 4] {
    [1.0, 0.8, 0.3, 1.0]
}
fn default_size() -> f32 {
    2.0
}

impl ParticleEmitter3D {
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
            && self.damping.is_finite()
            && (0.0..=100.0).contains(&self.damping)
            && self.color_jitter.is_finite()
            && (0.0..=1.0).contains(&self.color_jitter)
            && self.size_jitter.is_finite()
            && (0.0..=1.0).contains(&self.size_jitter)
            && self.modules.len() <= ParticleModule3D::MAX_PER_EMITTER
            && self.modules.iter().all(ParticleModule3D::valid)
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
}

/// Deterministic particle simulation sampled from active emitters.
pub struct ParticleSystem {
    emitters: Vec<EmitterState>,
    particles: Vec<Particle3D>,
    /// Emitter id owning each live particle, parallel to `particles`.
    particle_emitters: Vec<u32>,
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
            emitters.push(EmitterState {
                owner,
                id: next_emitter_id,
                active: true,
                world,
                emitter: emitter.clone(),
                accumulator: 0.0,
            });
            next_emitter_id = next_emitter_id
                .checked_add(1)
                .ok_or("particle emitter identity exhausted")?;
        }
        let mut system = Self {
            emitters,
            particles: Vec::new(),
            particle_emitters: Vec::new(),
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
                self.emitters.push(EmitterState {
                    owner,
                    id,
                    active: true,
                    world,
                    emitter: emitter.clone(),
                    accumulator: 0.0,
                });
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
            self.spawn_particles(origin, id, &emitter, count);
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
        self.emitters.push(EmitterState {
            owner,
            id,
            active: true,
            world,
            emitter,
            accumulator: 0.0,
        });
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
        self.emitters[index].accumulator = 0.0;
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
            if !state.active || !state.emitter.enabled {
                continue;
            }
            let origin = state.world.w_axis.truncate();
            state.accumulator += state.emitter.rate * dt;
            let spawn = state.accumulator.floor().max(0.0) as usize;
            state.accumulator -= spawn as f32;
            if spawn > 0 {
                spawn_jobs.push((state.id, origin, state.emitter.clone(), spawn));
            }
        }
        for (emitter_id, origin, emitter, spawn) in spawn_jobs {
            self.spawn_particles(origin, emitter_id, &emitter, spawn);
        }
        let mut lookup = std::collections::BTreeMap::new();
        let mut worlds = Vec::with_capacity(self.emitters.len());
        let mut inverses = Vec::with_capacity(self.emitters.len());
        for (index, state) in self.emitters.iter().enumerate() {
            lookup.insert(state.id, index);
            worlds.push(state.world);
            inverses.push(state.world.inverse());
        }
        let Self {
            emitters,
            particles,
            particle_emitters,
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
                        let ParticleModule3D::ForceField {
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
                        } = module
                        else {
                            continue;
                        };
                        let local = inverse.transform_point3(position) - Vec3::from_array(*offset);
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
        }
        let mut write = 0;
        for read in 0..particles.len() {
            if particles[read].age < particles[read].lifetime {
                if write != read {
                    particles[write] = particles[read];
                    particle_emitters[write] = particle_emitters[read];
                }
                write += 1;
            }
        }
        particles.truncate(write);
        particle_emitters.truncate(write);
        Ok(())
    }

    /// Emits an immediate burst from one existing emitter. Returns the number
    /// of particles actually spawned (bounded by capacity).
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
        self.spawn_particles(matrix.w_axis.truncate(), emitter_id, &emitter, count);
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
    ) {
        while count > 0 && self.particles.len() < self.capacity {
            let direction = self.random_emitter_direction(emitter);
            let jitter = self.random_shape_point(emitter.shape);
            let velocity = direction * emitter.speed + jitter;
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
            self.particles.push(Particle3D {
                position: (origin + jitter).to_array(),
                velocity: velocity.to_array(),
                age: 0.0,
                lifetime: emitter.lifetime,
                color,
                end_color: emitter.color_end.unwrap_or(color),
                size,
                end_size: emitter.size_end.unwrap_or(size),
                damping: emitter.damping,
            });
            self.particle_emitters.push(emitter_id);
            count -= 1;
        }
    }

    /// Resets all particles and emitter accumulators.
    pub fn clear(&mut self) {
        self.particles.clear();
        self.particle_emitters.clear();
        for state in &mut self.emitters {
            state.accumulator = 0.0;
        }
    }

    #[must_use]
    pub fn particles(&self) -> &[Particle3D] {
        &self.particles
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

    fn random_shape_point(&mut self, shape: ParticleShape3D) -> Vec3 {
        match shape {
            ParticleShape3D::Point => Vec3::ZERO,
            ParticleShape3D::Sphere { radius } => {
                let direction = self.random_direction(1.0);
                direction * radius * self.random_unit().cbrt()
            }
            ParticleShape3D::Box { half_extents } => Vec3::new(
                self.random_signed() * half_extents[0],
                self.random_signed() * half_extents[1],
                self.random_signed() * half_extents[2],
            ),
        }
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

    fn random_direction(&mut self, spread: f32) -> Vec3 {
        let theta = self.random_unit() * std::f32::consts::TAU;
        let up = 1.0 - spread * self.random_unit();
        let radial = (1.0 - up * up).max(0.0).sqrt();
        Vec3::new(radial * theta.cos(), up, radial * theta.sin()).normalize_or_zero()
    }
}

/// Shape-relative falloff distance plus local basis vectors for a force field.
///
/// Returned vectors are `(distance, radial, central_axis, vortex_tangent)`.
fn field_basis(shape: &ParticleFieldShape3D, point: Vec3) -> (f32, Vec3, Vec3, Vec3) {
    let up = Vec3::Y;
    match shape {
        ParticleFieldShape3D::Sphere { radius } => {
            let length = point.length();
            let radial = if length > 1.0e-12 {
                point / length
            } else {
                Vec3::ZERO
            };
            let tangent = up.cross(radial).normalize_or_zero();
            (length / radius, radial, up, tangent)
        }
        ParticleFieldShape3D::Box { half_extents } => {
            let extents = Vec3::from_array(*half_extents);
            let distance = (point.abs() / extents).max_element();
            let radial = point.normalize_or_zero();
            let tangent = up.cross(radial).normalize_or_zero();
            (distance, radial, up, tangent)
        }
        ParticleFieldShape3D::Cylinder {
            radius,
            half_height,
        } => {
            let radial_planar = Vec3::new(point.x, 0.0, point.z);
            let rho = radial_planar.length();
            let radial = if rho > 1.0e-12 {
                radial_planar / rho
            } else {
                Vec3::ZERO
            };
            let distance = (rho / radius).max(point.y.abs() / half_height);
            let tangent = up.cross(radial).normalize_or_zero();
            (distance, radial, up, tangent)
        }
        ParticleFieldShape3D::Torus {
            major_radius,
            minor_radius,
        } => {
            let radial_planar = Vec3::new(point.x, 0.0, point.z);
            let rho = radial_planar.length();
            let radial = if rho > 1.0e-12 {
                radial_planar / rho
            } else {
                Vec3::ZERO
            };
            let circle_direction = if rho > 1.0e-12 { radial } else { Vec3::X };
            let center = circle_direction * *major_radius;
            let offset = point - center;
            let axis = up.cross(circle_direction).normalize_or_zero();
            let tangent = axis.cross(offset).normalize_or_zero();
            (offset.length() / *minor_radius, radial, axis, tangent)
        }
    }
}

struct BoundarySample {
    distance: f32,
    outward: Vec3,
    surface: Vec3,
}

#[expect(
    clippy::too_many_lines,
    reason = "the four shape formulas share one boundary table for consistent collision semantics"
)]
fn boundary_sample(shape: &ParticleFieldShape3D, point: Vec3) -> BoundarySample {
    match shape {
        ParticleFieldShape3D::Sphere { radius } => {
            let length = point.length();
            let outward = if length > 1.0e-12 {
                point / length
            } else {
                Vec3::Y
            };
            BoundarySample {
                distance: length / radius,
                outward,
                surface: outward * *radius,
            }
        }
        ParticleFieldShape3D::Box { half_extents } => {
            let extents = Vec3::from_array(*half_extents);
            let ratios = point.abs() / extents;
            let distance = ratios.max_element();
            let clamped = point.clamp(-extents, extents);
            let delta = point - clamped;
            if delta.length_squared() > 1.0e-12 {
                return BoundarySample {
                    distance,
                    outward: delta.normalize(),
                    surface: clamped,
                };
            }
            let axis = if ratios.x >= ratios.y && ratios.x >= ratios.z {
                0
            } else if ratios.y >= ratios.z {
                1
            } else {
                2
            };
            let sign = if point[axis] >= 0.0 { 1.0 } else { -1.0 };
            let mut outward = Vec3::ZERO;
            outward[axis] = sign;
            let mut surface = point;
            surface[axis] = sign * extents[axis];
            BoundarySample {
                distance,
                outward,
                surface,
            }
        }
        ParticleFieldShape3D::Cylinder {
            radius,
            half_height,
        } => {
            let radial_planar = Vec3::new(point.x, 0.0, point.z);
            let rho = radial_planar.length();
            let radial = if rho > 1.0e-12 {
                radial_planar / rho
            } else {
                Vec3::X
            };
            let distance = (rho / radius).max(point.y.abs() / half_height);
            let outside_radial = rho > *radius;
            let outside_vertical = point.y.abs() > *half_height;
            if outside_radial || outside_vertical {
                let clamped_radial = radial * rho.min(*radius);
                let clamped_y = point.y.clamp(-*half_height, *half_height);
                let surface = Vec3::new(clamped_radial.x, clamped_y, clamped_radial.z);
                let delta = point - surface;
                let outward = if delta.length_squared() > 1.0e-12 {
                    delta.normalize()
                } else if outside_radial {
                    radial
                } else if point.y >= 0.0 {
                    Vec3::Y
                } else {
                    -Vec3::Y
                };
                return BoundarySample {
                    distance,
                    outward,
                    surface,
                };
            }
            if rho / radius >= point.y.abs() / half_height {
                BoundarySample {
                    distance,
                    outward: radial,
                    surface: Vec3::new(radial.x * radius, point.y, radial.z * radius),
                }
            } else {
                let sign = if point.y >= 0.0 { 1.0 } else { -1.0 };
                BoundarySample {
                    distance,
                    outward: Vec3::Y * sign,
                    surface: Vec3::new(point.x, sign * half_height, point.z),
                }
            }
        }
        ParticleFieldShape3D::Torus {
            major_radius,
            minor_radius,
        } => {
            let radial_planar = Vec3::new(point.x, 0.0, point.z);
            let rho = radial_planar.length();
            let circle_direction = if rho > 1.0e-12 {
                radial_planar / rho
            } else {
                Vec3::X
            };
            let center = circle_direction * *major_radius;
            let offset = point - center;
            let length = offset.length();
            let outward = if length > 1.0e-12 {
                offset / length
            } else {
                Vec3::Y
            };
            BoundarySample {
                distance: length / minor_radius,
                outward,
                surface: center + outward * *minor_radius,
            }
        }
    }
}

/// First boundary crossing of a local-space segment with a particle shape.
/// Returns the local surface point and its outward normal.
#[expect(
    clippy::too_many_lines,
    reason = "the four shape intersections share one local-space table for consistent entry points"
)]
fn segment_boundary(shape: &ParticleFieldShape3D, from: Vec3, to: Vec3) -> Option<(Vec3, Vec3)> {
    let direction = to - from;
    if direction.length_squared() <= 1.0e-20 {
        return None;
    }
    match shape {
        ParticleFieldShape3D::Sphere { radius } => {
            let a = direction.dot(direction);
            let b = 2.0 * from.dot(direction);
            let c = from.dot(from) - radius * radius;
            let discriminant = b * b - 4.0 * a * c;
            if discriminant < 0.0 {
                return None;
            }
            let root = discriminant.sqrt();
            let first = (-b - root) / (2.0 * a);
            let second = (-b + root) / (2.0 * a);
            let t = if (-1.0e-6..=1.0).contains(&first) {
                first.max(0.0)
            } else if (-1.0e-6..=1.0).contains(&second) {
                second.max(0.0)
            } else {
                return None;
            };
            let point = from + direction * t;
            let outward = if point.length_squared() > 1.0e-12 {
                point.normalize()
            } else {
                Vec3::Y
            };
            Some((point, outward))
        }
        ParticleFieldShape3D::Box { half_extents } => {
            let extents = Vec3::from_array(*half_extents);
            let mut enter = f32::NEG_INFINITY;
            let mut exit = f32::INFINITY;
            let mut enter_normal = Vec3::ZERO;
            let mut exit_normal = Vec3::ZERO;
            for axis in 0..3 {
                let start = from[axis];
                let delta = direction[axis];
                if delta.abs() < 1.0e-12 {
                    if start.abs() > extents[axis] {
                        return None;
                    }
                    continue;
                }
                let mut unit = Vec3::ZERO;
                unit[axis] = 1.0;
                let (near_t, far_t, near_normal, far_normal) = if delta > 0.0 {
                    (
                        (-extents[axis] - start) / delta,
                        (extents[axis] - start) / delta,
                        -unit,
                        unit,
                    )
                } else {
                    (
                        (extents[axis] - start) / delta,
                        (-extents[axis] - start) / delta,
                        unit,
                        -unit,
                    )
                };
                if near_t > enter {
                    enter = near_t;
                    enter_normal = near_normal;
                }
                if far_t < exit {
                    exit = far_t;
                    exit_normal = far_normal;
                }
                if enter > exit {
                    return None;
                }
            }
            let use_enter = enter >= -1.0e-6 && enter <= 1.0;
            let t = if use_enter {
                enter.max(0.0)
            } else if exit > 0.0 && exit <= 1.0 {
                exit
            } else {
                return None;
            };
            let outward = if use_enter { enter_normal } else { exit_normal };
            if outward.length_squared() <= 1.0e-12 {
                return None;
            }
            Some((from + direction * t, outward))
        }
        ParticleFieldShape3D::Cylinder {
            radius,
            half_height,
        } => {
            let mut best: Option<(f32, Vec3)> = None;
            let mut consider = |t: f32, normal: Vec3| {
                if !(-1.0e-6..=1.0).contains(&t) {
                    return;
                }
                let t = t.max(0.0);
                if best.is_none_or(|(current, _)| t < current) {
                    best = Some((t, normal));
                }
            };
            let a = direction.x * direction.x + direction.z * direction.z;
            if a > 1.0e-12 {
                let b = 2.0 * (from.x * direction.x + from.z * direction.z);
                let c = from.x * from.x + from.z * from.z - radius * radius;
                let discriminant = b * b - 4.0 * a * c;
                if discriminant >= 0.0 {
                    let root = discriminant.sqrt();
                    for t in [(-b - root) / (2.0 * a), (-b + root) / (2.0 * a)] {
                        let point = from + direction * t;
                        if point.y.abs() <= *half_height + 1.0e-5 {
                            let radial = Vec3::new(point.x, 0.0, point.z);
                            let normal = if radial.length_squared() > 1.0e-12 {
                                radial.normalize()
                            } else {
                                Vec3::X
                            };
                            consider(t, normal);
                        }
                    }
                }
            }
            if direction.y.abs() > 1.0e-12 {
                for sign in [1.0_f32, -1.0] {
                    let plane = sign * *half_height;
                    let t = (plane - from.y) / direction.y;
                    let point = from + direction * t;
                    if point.x * point.x + point.z * point.z <= radius * radius + 1.0e-5 {
                        consider(t, Vec3::Y * sign);
                    }
                }
            }
            let (t, outward) = best?;
            Some((from + direction * t, outward))
        }
        ParticleFieldShape3D::Torus { minor_radius, .. } => {
            let length = direction.length();
            let steps = ((length / (minor_radius * 0.25)).ceil() as usize).clamp(4, 64);
            let mut previous_t = 0.0_f32;
            let mut previous_d = boundary_sample(shape, from).distance - 1.0;
            for step in 1..=steps {
                let t = step as f32 / steps as f32;
                let distance = boundary_sample(shape, from + direction * t).distance - 1.0;
                let crossed = if previous_d <= 0.0 {
                    distance > 0.0
                } else {
                    distance <= 0.0
                };
                if crossed {
                    let mut low = previous_t;
                    let mut high = t;
                    let low_inside = previous_d <= 0.0;
                    for _ in 0..12 {
                        let middle = (low + high) * 0.5;
                        let inside =
                            boundary_sample(shape, from + direction * middle).distance <= 1.0;
                        if inside == low_inside {
                            low = middle;
                        } else {
                            high = middle;
                        }
                    }
                    let hit = from + direction * ((low + high) * 0.5);
                    return Some((hit, boundary_sample(shape, hit).outward));
                }
                previous_t = t;
                previous_d = distance;
            }
            None
        }
    }
}

/// Resolves one collider module for a particle. Returns `(contact, killed)`.
#[expect(
    clippy::too_many_arguments,
    reason = "collider resolution keeps the module parameters explicit at the call site"
)]
fn resolve_collider(
    shape: &ParticleFieldShape3D,
    offset: [f32; 3],
    hollow: bool,
    kill: bool,
    restitution: f32,
    friction: f32,
    world: Mat4,
    inverse: Mat4,
    previous: Vec3,
    position: &mut Vec3,
    velocity: &mut Vec3,
) -> (bool, bool) {
    let offset = Vec3::from_array(offset);
    let local_previous = inverse.transform_point3(previous) - offset;
    let local_current = inverse.transform_point3(*position) - offset;
    let before = boundary_sample(shape, local_previous);
    let after = boundary_sample(shape, local_current);
    let hit = if hollow {
        if before.distance <= 1.0 && after.distance > 1.0 {
            segment_boundary(shape, local_previous, local_current)
                .or(Some((after.surface, after.outward)))
        } else {
            None
        }
    } else if before.distance >= 1.0 {
        if after.distance < 1.0 {
            segment_boundary(shape, local_previous, local_current)
                .or(Some((after.surface, after.outward)))
        } else {
            segment_boundary(shape, local_previous, local_current)
        }
    } else {
        Some((after.surface, after.outward))
    };
    let Some((surface_local, outward_local)) = hit else {
        return (false, false);
    };
    if kill {
        return (true, true);
    }
    // Normals transform by inverse-transpose; this keeps non-uniform emitter
    // scale correct instead of rotating the normal by the scale itself.
    let outward_world = inverse
        .transpose()
        .transform_vector3(outward_local)
        .normalize_or_zero();
    if outward_world.length_squared() <= 1.0e-12 {
        return (false, false);
    }
    let allowed_world = if hollow {
        -outward_world
    } else {
        outward_world
    };
    let allowed_local = if hollow {
        -outward_local
    } else {
        outward_local
    };
    let pushed_local = surface_local + offset + allowed_local * 1.0e-4;
    *position = world.transform_point3(pushed_local);
    let normal_speed = velocity.dot(allowed_world);
    if normal_speed < 0.0 {
        let tangent = *velocity - allowed_world * normal_speed;
        *velocity = tangent * (1.0 - friction) + allowed_world * (-normal_speed * restitution);
    }
    (true, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;

    fn emitter_scene(rate: f32, lifetime: f32) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                ParticleEmitter3D {
                    rate,
                    lifetime,
                    speed: 2.0,
                    spread: 0.5,
                    gravity: -1.0,
                    color: [1.0, 0.5, 0.25, 1.0],
                    size: 3.0,
                    color_end: None,
                    size_end: None,
                    shape: ParticleShape3D::Point,
                    direction: None,
                    cone_angle: None,
                    enabled: true,
                    initial_burst: 0,
                    damping: 0.0,
                    color_jitter: 0.0,
                    size_jitter: 0.0,
                    modules: Vec::new(),
                },
            )
            .unwrap();
        (scene, owner)
    }

    #[test]
    fn particles_spawn_integrate_and_expire_deterministically() {
        let (scene, _) = emitter_scene(10.0, 0.25);
        let mut first = ParticleSystem::build(&scene, 64).unwrap();
        let mut second = ParticleSystem::build(&scene, 64).unwrap();
        first.step(&scene, 0.1).unwrap();
        second.step(&scene, 0.1).unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(first.particles(), second.particles());
        assert_eq!(first.emitter_count(), 1);
        first.clear();
        assert!(first.is_empty());
        assert!(first.step(&scene, f32::NAN).is_err());
        let (short_scene, _) = emitter_scene(10.0, 0.05);
        let mut short = ParticleSystem::build(&short_scene, 8).unwrap();
        short.step(&short_scene, 0.1).unwrap();
        assert!(short.is_empty());
    }

    #[test]
    fn particle_capacity_is_bounded() {
        let (scene, _) = emitter_scene(1000.0, 5.0);
        let mut system = ParticleSystem::build(&scene, 4).unwrap();
        system.step(&scene, 1.0).unwrap();
        assert_eq!(system.len(), 4);
        assert!(ParticleSystem::build(&scene, 0).is_err());
        assert!(ParticleSystem::build(&scene, 5000).is_err());
    }
    #[test]
    fn bursts_and_emitter_replacement_are_bounded() {
        let (scene, owner) = emitter_scene(0.0, 1.0);
        let mut system = ParticleSystem::build(&scene, 3).unwrap();
        assert_eq!(system.burst(&scene, owner, 10).unwrap(), 3);
        assert_eq!(system.len(), 3);
        assert!(
            system
                .set_emitter(
                    owner,
                    ParticleEmitter3D {
                        rate: 1.0,
                        lifetime: 0.5,
                        speed: 1.0,
                        spread: 0.0,
                        gravity: 0.0,
                        color: [1.0; 4],
                        size: 2.0,
                        color_end: None,
                        size_end: None,
                        shape: ParticleShape3D::Point,
                        direction: None,
                        cone_angle: None,
                        enabled: true,
                        initial_burst: 0,
                        damping: 0.0,
                        color_jitter: 0.0,
                        size_jitter: 0.0,
                        modules: Vec::new(),
                    }
                )
                .unwrap()
        );
        assert!(
            system
                .set_emitter(
                    owner,
                    ParticleEmitter3D {
                        rate: -1.0,
                        lifetime: 0.5,
                        speed: 1.0,
                        spread: 0.0,
                        gravity: 0.0,
                        color: [1.0; 4],
                        size: 2.0,
                        color_end: None,
                        size_end: None,
                        shape: ParticleShape3D::Point,
                        direction: None,
                        cone_angle: None,
                        enabled: true,
                        initial_burst: 0,
                        damping: 0.0,
                        color_jitter: 0.0,
                        size_jitter: 0.0,
                        modules: Vec::new(),
                    }
                )
                .is_err()
        );
    }
    #[test]
    fn spawn_shapes_bound_particle_origins() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                ParticleEmitter3D {
                    rate: 0.0,
                    lifetime: 1.0,
                    speed: 0.0,
                    spread: 0.0,
                    gravity: 0.0,
                    color: [1.0; 4],
                    size: 1.0,
                    color_end: None,
                    size_end: None,
                    shape: ParticleShape3D::Sphere { radius: 2.0 },
                    direction: None,
                    cone_angle: None,
                    enabled: true,
                    initial_burst: 0,
                    damping: 0.0,
                    color_jitter: 0.0,
                    size_jitter: 0.0,
                    modules: Vec::new(),
                },
            )
            .unwrap();
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        assert_eq!(system.burst(&scene, owner, 8).unwrap(), 8);
        for particle in system.particles() {
            let distance = Vec3::from_array(particle.position).length();
            assert!(distance <= 2.0 + 1e-4);
        }
        assert!(!ParticleShape3D::Sphere { radius: -1.0 }.valid());
        assert!(
            !ParticleShape3D::Box {
                half_extents: [1.0, f32::NAN, 1.0]
            }
            .valid()
        );
    }
    #[test]
    fn cone_emitter_aligns_velocities_with_direction() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                ParticleEmitter3D {
                    rate: 0.0,
                    lifetime: 1.0,
                    speed: 3.0,
                    spread: 0.0,
                    gravity: 0.0,
                    color: [1.0; 4],
                    size: 1.0,
                    color_end: None,
                    size_end: None,
                    shape: ParticleShape3D::Point,
                    direction: Some([1.0, 0.0, 0.0]),
                    cone_angle: Some(0.0),
                    enabled: true,
                    initial_burst: 0,
                    damping: 0.0,
                    color_jitter: 0.0,
                    size_jitter: 0.0,
                    modules: Vec::new(),
                },
            )
            .unwrap();
        let mut system = ParticleSystem::build(&scene, 4).unwrap();
        system.burst(&scene, owner, 4).unwrap();
        for particle in system.particles() {
            assert!((particle.velocity[0] - 3.0).abs() < 1e-4);
            assert!(particle.velocity[1].abs() < 1e-4);
            assert!(particle.velocity[2].abs() < 1e-4);
        }
        assert!(
            !ParticleEmitter3D {
                rate: 0.0,
                lifetime: 1.0,
                speed: 0.0,
                spread: 0.0,
                gravity: 0.0,
                color: [1.0; 4],
                size: 1.0,
                color_end: None,
                size_end: None,
                shape: ParticleShape3D::Point,
                direction: Some([0.0; 3]),
                cone_angle: None,
                enabled: true,
                initial_burst: 0,
                damping: 0.0,
                color_jitter: 0.0,
                size_jitter: 0.0,
                modules: Vec::new(),
            }
            .valid()
        );
    }
    #[test]
    fn initial_burst_and_enabled_toggle_work() {
        let (mut scene, owner) = emitter_scene(10.0, 1.0);
        let mut emitter = scene
            .component::<ParticleEmitter3D>(owner)
            .unwrap()
            .cloned()
            .unwrap();
        emitter.initial_burst = 3;
        scene.insert_component(owner, emitter).unwrap();
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        assert_eq!(system.len(), 3);
        assert!(system.set_enabled(owner, false).unwrap());
        let before = system.len();
        system.step(&scene, 0.2).unwrap();
        assert!(system.len() <= before);
        assert!(system.set_enabled(owner, true).unwrap());
        system.step(&scene, 0.2).unwrap();
        assert!(!system.is_empty());
        assert!(system.set_enabled(owner, true).unwrap());
    }
    #[test]
    fn damping_decays_particle_velocity() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                ParticleEmitter3D {
                    rate: 0.0,
                    lifetime: 2.0,
                    speed: 10.0,
                    spread: 0.0,
                    gravity: 0.0,
                    color: [1.0; 4],
                    size: 1.0,
                    color_end: None,
                    size_end: None,
                    shape: ParticleShape3D::Point,
                    direction: Some([0.0, 1.0, 0.0]),
                    cone_angle: Some(0.0),
                    enabled: true,
                    initial_burst: 0,
                    damping: 5.0,
                    color_jitter: 0.0,
                    size_jitter: 0.0,
                    modules: Vec::new(),
                },
            )
            .unwrap();
        let mut system = ParticleSystem::build(&scene, 1).unwrap();
        system.burst(&scene, owner, 1).unwrap();
        system.step(&scene, 0.1).unwrap();
        let velocity = system.particles()[0].velocity[1];
        assert!(velocity > 4.0 && velocity < 10.0);
    }
    #[test]
    fn color_and_size_jitter_are_bounded_and_varied() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                ParticleEmitter3D {
                    rate: 0.0,
                    lifetime: 1.0,
                    speed: 0.0,
                    spread: 0.0,
                    gravity: 0.0,
                    color: [0.5, 0.5, 0.5, 1.0],
                    size: 2.0,
                    color_end: None,
                    size_end: None,
                    shape: ParticleShape3D::Point,
                    direction: None,
                    cone_angle: None,
                    enabled: true,
                    initial_burst: 0,
                    damping: 0.0,
                    color_jitter: 1.0,
                    size_jitter: 1.0,
                    modules: Vec::new(),
                },
            )
            .unwrap();
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        system.burst(&scene, owner, 8).unwrap();
        let colors: std::collections::BTreeSet<u32> = system
            .particles()
            .iter()
            .map(|particle| particle.color[0].to_bits())
            .collect();
        assert!(colors.len() > 1);
        assert!(
            system
                .particles()
                .iter()
                .all(|particle| (1.0..=3.0).contains(&particle.size))
        );
        assert!(
            !ParticleEmitter3D {
                rate: 0.0,
                lifetime: 1.0,
                speed: 0.0,
                spread: 0.0,
                gravity: 0.0,
                color: [1.0; 4],
                size: 1.0,
                color_end: None,
                size_end: None,
                shape: ParticleShape3D::Point,
                direction: None,
                cone_angle: None,
                enabled: true,
                initial_burst: 0,
                damping: 0.0,
                color_jitter: 2.0,
                size_jitter: 0.0,
                modules: Vec::new(),
            }
            .valid()
        );
    }
    #[test]
    fn runtime_spawn_sync_and_remove_emitter() {
        let mut scene = SceneGraph::new(4);
        let mut system = ParticleSystem::build(&scene, 16).unwrap();
        let emitter = ParticleEmitter3D {
            rate: 0.0,
            lifetime: 1.0,
            speed: 0.0,
            spread: 0.0,
            gravity: 0.0,
            color: [1.0; 4],
            size: 1.0,
            color_end: None,
            size_end: None,
            shape: ParticleShape3D::Point,
            direction: None,
            cone_angle: None,
            enabled: true,
            initial_burst: 2,
            damping: 0.0,
            color_jitter: 0.0,
            size_jitter: 0.0,
            modules: Vec::new(),
        };
        let owner = system
            .spawn(&mut scene, None, Transform::default(), emitter.clone())
            .unwrap();
        assert_eq!(system.particles().len(), 2);
        assert_eq!(system.emitter_count(), 1);
        let other = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(other, emitter).unwrap();
        system.sync(&scene).unwrap();
        assert_eq!(system.emitter_count(), 2);
        assert!(system.remove(&mut scene, owner).unwrap());
        assert_eq!(system.emitter_count(), 1);
        assert!(scene.component::<ParticleEmitter3D>(owner).is_err());
    }
    #[test]
    fn particle_pause_freezes_state_until_resumed() {
        let (scene, _) = emitter_scene(10.0, 0.5);
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.1).unwrap();
        assert!(!system.is_empty());
        system.set_paused(true);
        assert!(system.paused());
        let count = system.len();
        system.step(&scene, 1.0).unwrap();
        assert_eq!(system.len(), count);
        system.set_paused(false);
        system.step(&scene, 0.1).unwrap();
        assert!(system.len() >= count);
    }

    fn module_emitter(gravity: f32, modules: Vec<ParticleModule3D>) -> ParticleEmitter3D {
        ParticleEmitter3D {
            rate: 0.0,
            lifetime: 4.0,
            speed: 0.0,
            spread: 0.0,
            gravity,
            color: [1.0; 4],
            size: 1.0,
            color_end: None,
            size_end: None,
            shape: ParticleShape3D::Point,
            direction: None,
            cone_angle: None,
            enabled: true,
            initial_burst: 1,
            damping: 0.0,
            color_jitter: 0.0,
            size_jitter: 0.0,
            modules,
        }
    }

    fn module_scene(
        translation: [f32; 3],
        emitter: ParticleEmitter3D,
    ) -> (SceneGraph, NodeId, ParticleSystem) {
        let mut scene = SceneGraph::new(2);
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::from_array(translation),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, emitter).unwrap();
        let system = ParticleSystem::build(&scene, 4).unwrap();
        (scene, owner, system)
    }

    fn force_field(
        shape: ParticleFieldShape3D,
        offset: [f32; 3],
        directed: f32,
        vortex: f32,
        repulsive: f32,
        fixed: [f32; 3],
    ) -> ParticleModule3D {
        ParticleModule3D::ForceField {
            shape,
            offset,
            strength_inside: 1.0,
            strength_outside: 1.0,
            falloff_start: 0.0,
            falloff_end: 1.0,
            directed,
            vortex,
            repulsive,
            fixed,
            energy_conservation: 1.0,
        }
    }

    #[test]
    fn gravity_is_read_from_the_emitter_and_can_be_disabled() {
        let (scene, _, mut system) = module_scene([0.0; 3], module_emitter(0.0, Vec::new()));
        system.step(&scene, 0.25).unwrap();
        let particle = system.particles()[0];
        assert_eq!(particle.position, [0.0; 3]);
        assert_eq!(particle.velocity, [0.0; 3]);
        let (scene, _, mut falling) = module_scene([0.0; 3], module_emitter(-4.0, Vec::new()));
        falling.step(&scene, 0.25).unwrap();
        let particle = falling.particles()[0];
        assert!((particle.velocity[1] + 1.0).abs() < 1.0e-6);
        assert!((particle.position[1] + 0.25).abs() < 1.0e-6);
    }

    #[test]
    fn force_field_repulsive_vortex_directed_and_fixed_accelerate_particles() {
        let sphere = ParticleFieldShape3D::Sphere { radius: 1.0 };
        let (scene, _, mut repulsive) = module_scene(
            [1.0, 0.0, 0.0],
            module_emitter(
                0.0,
                vec![force_field(
                    sphere,
                    [-1.0, 0.0, 0.0],
                    0.0,
                    0.0,
                    2.0,
                    [0.0; 3],
                )],
            ),
        );
        repulsive.step(&scene, 0.25).unwrap();
        let particle = repulsive.particles()[0];
        assert!((particle.velocity[0] - 0.5).abs() < 1.0e-5);
        assert!(particle.position[0] > 1.0);

        let (scene, _, mut vortex) = module_scene(
            [1.0, 0.0, 0.0],
            module_emitter(
                0.0,
                vec![force_field(
                    sphere,
                    [-1.0, 0.0, 0.0],
                    0.0,
                    1.0,
                    0.0,
                    [0.0; 3],
                )],
            ),
        );
        vortex.step(&scene, 0.25).unwrap();
        let particle = vortex.particles()[0];
        assert!(particle.velocity[2] < -0.2);
        assert!(particle.velocity[0].abs() < 1.0e-6);

        let (scene, _, mut directed) = module_scene(
            [1.0, 0.0, 0.0],
            module_emitter(
                0.0,
                vec![force_field(
                    sphere,
                    [-1.0, 0.0, 0.0],
                    1.0,
                    0.0,
                    0.0,
                    [0.0; 3],
                )],
            ),
        );
        directed.step(&scene, 0.25).unwrap();
        let particle = directed.particles()[0];
        assert!((particle.velocity[1] - 0.25).abs() < 1.0e-5);

        let (scene, _, mut fixed) = module_scene(
            [1.0, 0.0, 0.0],
            module_emitter(
                0.0,
                vec![force_field(
                    sphere,
                    [-1.0, 0.0, 0.0],
                    0.0,
                    0.0,
                    0.0,
                    [0.0, 2.0, 0.0],
                )],
            ),
        );
        fixed.step(&scene, 0.25).unwrap();
        let particle = fixed.particles()[0];
        assert!((particle.velocity[1] - 0.5).abs() < 1.0e-5);
    }

    #[test]
    fn force_field_falloff_and_energy_conservation_blend_velocity_and_position() {
        let module = ParticleModule3D::ForceField {
            shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
            offset: [-1.0, 0.0, 0.0],
            strength_inside: 2.0,
            strength_outside: 0.4,
            falloff_start: 0.5,
            falloff_end: 2.0,
            directed: 0.0,
            vortex: 0.0,
            repulsive: 1.0,
            fixed: [0.0; 3],
            energy_conservation: 0.5,
        };
        let (scene, _, mut system) =
            module_scene([1.0, 0.0, 0.0], module_emitter(0.0, vec![module]));
        system.step(&scene, 0.2).unwrap();
        let particle = system.particles()[0];
        let strength = 2.0 + (0.4 - 2.0) * ((1.0 - 0.5) / (2.0 - 0.5));
        let expected_velocity = strength * 0.5 * 0.2;
        let expected_displacement = strength * 0.5 * 0.2;
        assert!((particle.velocity[0] - expected_velocity).abs() < 1.0e-5);
        assert!(
            (particle.position[0] - (1.0 + expected_displacement + expected_velocity * 0.2)).abs()
                < 1.0e-5
        );
    }

    #[test]
    fn field_basis_handles_sphere_box_cylinder_and_torus_distances() {
        let sphere = ParticleFieldShape3D::Sphere { radius: 2.0 };
        assert!((field_basis(&sphere, Vec3::new(0.0, 3.0, 0.0)).0 - 1.5).abs() < 1e-6);
        let cuboid = ParticleFieldShape3D::Box {
            half_extents: [1.0, 2.0, 1.0],
        };
        assert!((field_basis(&cuboid, Vec3::new(2.0, 0.0, 0.0)).0 - 2.0).abs() < 1e-6);
        assert!((field_basis(&cuboid, Vec3::new(0.0, 4.0, 0.0)).0 - 2.0).abs() < 1e-6);
        let cylinder = ParticleFieldShape3D::Cylinder {
            radius: 2.0,
            half_height: 1.0,
        };
        assert!((field_basis(&cylinder, Vec3::new(1.0, 0.5, 0.0)).0 - 0.5).abs() < 1e-6);
        assert!((field_basis(&cylinder, Vec3::new(1.0, 2.0, 0.0)).0 - 2.0).abs() < 1e-6);
        let torus = ParticleFieldShape3D::Torus {
            major_radius: 2.0,
            minor_radius: 0.5,
        };
        let (distance, radial, axis, tangent) = field_basis(&torus, Vec3::new(2.25, 0.0, 0.0));
        assert!((distance - 0.5).abs() < 1e-6);
        assert!((radial - Vec3::X).length() < 1e-6);
        assert!((axis - (-Vec3::Z)).length() < 1e-6);
        assert!(tangent.is_finite());
    }

    #[test]
    fn sphere_collider_bounces_with_restitution_and_friction() {
        let module = ParticleModule3D::Collider {
            shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
            offset: [2.0, 0.0, 0.0],
            hollow: false,
            kill: false,
            restitution: 0.5,
            friction: 0.0,
        };
        let mut emitter = module_emitter(0.0, vec![module]);
        emitter.speed = 4.0;
        emitter.direction = Some([1.0, 0.0, 0.0]);
        emitter.cone_angle = Some(0.0);
        let (scene, _, mut system) = module_scene([0.0; 3], emitter);
        system.step(&scene, 0.3).unwrap();
        let particle = system.particles()[0];
        assert!(particle.position[0] > 0.99 && particle.position[0] < 1.0);
        assert!((particle.velocity[0] + 2.0).abs() < 1.0e-5);
    }

    #[test]
    fn hollow_collider_keeps_particles_inside_and_kill_removes_them() {
        let hollow = ParticleModule3D::Collider {
            shape: ParticleFieldShape3D::Box {
                half_extents: [1.0, 1.0, 1.0],
            },
            offset: [0.0; 3],
            hollow: true,
            kill: false,
            restitution: 1.0,
            friction: 0.0,
        };
        let mut emitter = module_emitter(0.0, vec![hollow]);
        emitter.speed = 10.0;
        emitter.direction = Some([1.0, 0.0, 0.0]);
        emitter.cone_angle = Some(0.0);
        let (scene, _, mut system) = module_scene([0.0; 3], emitter);
        system.step(&scene, 0.2).unwrap();
        let particle = system.particles()[0];
        assert!(particle.position[0] < 1.0);
        assert!(particle.velocity[0] < 0.0);

        let kill = ParticleModule3D::Collider {
            shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
            offset: [2.0, 0.0, 0.0],
            hollow: false,
            kill: true,
            restitution: 0.0,
            friction: 0.0,
        };
        let mut emitter = module_emitter(0.0, vec![kill]);
        emitter.speed = 4.0;
        emitter.direction = Some([1.0, 0.0, 0.0]);
        emitter.cone_angle = Some(0.0);
        let (scene, _, mut system) = module_scene([0.0; 3], emitter);
        system.step(&scene, 0.3).unwrap();
        assert!(system.is_empty());
    }

    #[test]
    fn particle_module_validation_and_serde_defaults_are_bounded() {
        let legacy: ParticleEmitter3D =
            serde_json::from_str(r#"{"rate":1.0,"lifetime":2.0,"speed":0.0}"#).unwrap();
        assert_eq!(legacy.gravity, -9.81);
        assert!(legacy.modules.is_empty());
        let valid = module_emitter(
            0.0,
            vec![force_field(
                ParticleFieldShape3D::Sphere { radius: 1.0 },
                [1.0, 2.0, 3.0],
                1.0,
                0.0,
                0.0,
                [0.0; 3],
            )],
        );
        assert!(valid.valid());
        let json = serde_json::to_string(&valid).unwrap();
        let restored: ParticleEmitter3D = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, valid);
        assert!(
            !module_emitter(
                0.0,
                vec![ParticleModule3D::ForceField {
                    shape: ParticleFieldShape3D::Sphere { radius: 0.0 },
                    offset: [0.0; 3],
                    strength_inside: 1.0,
                    strength_outside: 0.0,
                    falloff_start: 0.0,
                    falloff_end: 1.0,
                    directed: 0.0,
                    vortex: 0.0,
                    repulsive: 0.0,
                    fixed: [0.0; 3],
                    energy_conservation: 1.0,
                }],
            )
            .valid()
        );
        assert!(
            !module_emitter(
                0.0,
                vec![ParticleModule3D::Collider {
                    shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
                    offset: [0.0; 3],
                    hollow: false,
                    kill: false,
                    restitution: 1.5,
                    friction: 0.0,
                }],
            )
            .valid()
        );
        let too_many = module_emitter(
            0.0,
            vec![
                force_field(
                    ParticleFieldShape3D::Sphere { radius: 1.0 },
                    [0.0; 3],
                    0.0,
                    0.0,
                    0.0,
                    [0.0; 3],
                );
                ParticleModule3D::MAX_PER_EMITTER + 1
            ],
        );
        assert!(!too_many.valid());
        assert!(!module_emitter(1001.0, Vec::new()).valid());
    }

    #[test]
    fn retired_emitter_keeps_modules_for_live_particles() {
        let module = force_field(
            ParticleFieldShape3D::Sphere { radius: 1.0 },
            [-1.0, 0.0, 0.0],
            0.0,
            0.0,
            2.0,
            [0.0; 3],
        );
        let (mut scene, owner, mut system) =
            module_scene([1.0, 0.0, 0.0], module_emitter(0.0, vec![module]));
        assert!(system.remove(&mut scene, owner).unwrap());
        system.step(&scene, 0.25).unwrap();
        let particle = system.particles()[0];
        assert!((particle.velocity[0] - 0.5).abs() < 1.0e-5);
        assert_eq!(particle.velocity[1], 0.0);
        assert_eq!(particle.position[1], 0.0);
    }

    #[test]
    fn streamed_in_emitter_delivers_initial_burst_once_per_activation() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut emitter = module_emitter(0.0, Vec::new());
        emitter.initial_burst = 2;
        scene.insert_component(owner, emitter).unwrap();
        scene.set_active(owner, false).unwrap();
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        assert!(system.is_empty());
        scene.set_active(owner, true).unwrap();
        system.sync(&scene).unwrap();
        assert_eq!(system.len(), 2);
        system.sync(&scene).unwrap();
        assert_eq!(system.len(), 2);
        system.clear();
        scene.set_active(owner, false).unwrap();
        system.sync(&scene).unwrap();
        scene.set_active(owner, true).unwrap();
        system.sync(&scene).unwrap();
        assert_eq!(system.len(), 2);
    }

    #[test]
    fn fast_particle_cannot_tunnel_through_solid_collider() {
        let module = ParticleModule3D::Collider {
            shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
            offset: [3.0, 0.0, 0.0],
            hollow: false,
            kill: false,
            restitution: 0.5,
            friction: 0.0,
        };
        let mut emitter = module_emitter(0.0, vec![module]);
        emitter.speed = 20.0;
        emitter.direction = Some([1.0, 0.0, 0.0]);
        emitter.cone_angle = Some(0.0);
        let (scene, _, mut system) = module_scene([0.0; 3], emitter);
        system.step(&scene, 0.25).unwrap();
        let particle = system.particles()[0];
        assert!((particle.position[0] - 1.9999).abs() < 1.0e-4);
        assert!((particle.velocity[0] + 10.0).abs() < 1.0e-5);
    }

    #[test]
    fn segment_boundary_reports_entry_for_box_cylinder_and_torus() {
        let cuboid = ParticleFieldShape3D::Box {
            half_extents: [1.0, 1.0, 1.0],
        };
        let (surface, outward) =
            segment_boundary(&cuboid, Vec3::new(-3.0, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0)).unwrap();
        assert!((surface - Vec3::new(-1.0, 0.0, 0.0)).length() < 1.0e-5);
        assert!((outward - (-Vec3::X)).length() < 1.0e-5);
        let cylinder = ParticleFieldShape3D::Cylinder {
            radius: 1.0,
            half_height: 2.0,
        };
        let (surface, outward) = segment_boundary(
            &cylinder,
            Vec3::new(-3.0, 0.0, 0.0),
            Vec3::new(3.0, 0.0, 0.0),
        )
        .unwrap();
        assert!((surface - Vec3::new(-1.0, 0.0, 0.0)).length() < 1.0e-5);
        assert!((outward - (-Vec3::X)).length() < 1.0e-5);
        let torus = ParticleFieldShape3D::Torus {
            major_radius: 2.0,
            minor_radius: 0.5,
        };
        let (surface, outward) =
            segment_boundary(&torus, Vec3::new(-5.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 0.0)).unwrap();
        assert!((surface - Vec3::new(-2.5, 0.0, 0.0)).length() < 1.0e-3);
        assert!((outward - (-Vec3::X)).length() < 1.0e-3);
    }
}
