//! Bounded deterministic CPU particle emitters for gameplay VFX.

use crate::GameplayError;
use glam::Vec3;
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

/// Bounded radial particle emitter anchored to an active scene node.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleEmitter3D {
    pub rate: f32,
    pub lifetime: f32,
    pub speed: f32,
    #[serde(default)]
    pub spread: f32,
    #[serde(default)]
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
    emitter: ParticleEmitter3D,
    accumulator: f32,
}

/// Deterministic particle simulation sampled from active emitters.
pub struct ParticleSystem {
    emitters: Vec<EmitterState>,
    particles: Vec<Particle3D>,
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
        for (owner, emitter) in scene.active_components::<ParticleEmitter3D>() {
            if !emitter.valid() {
                return Err("invalid game.particle-emitter-3d.v1 descriptor".into());
            }
            if emitters.len() >= 64 {
                return Err("particle emitter capacity".into());
            }
            if !scene.world_matrix(owner)?.is_finite() {
                return Err("invalid particle emitter transform".into());
            }
            emitters.push(EmitterState {
                owner,
                emitter: *emitter,
                accumulator: 0.0,
            });
        }
        let mut system = Self {
            emitters,
            particles: Vec::new(),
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
        for (owner, emitter) in scene.active_components::<ParticleEmitter3D>() {
            if !emitter.valid() {
                return Err("invalid game.particle-emitter-3d.v1 descriptor".into());
            }
            if !scene.world_matrix(owner)?.is_finite() {
                return Err("invalid particle emitter transform".into());
            }
            seen.insert(owner);
            if let Some(state) = self.emitters.iter_mut().find(|state| state.owner == owner) {
                state.emitter = *emitter;
            } else {
                if self.emitters.len() >= 64 {
                    return Err("particle emitter capacity".into());
                }
                self.emitters.push(EmitterState {
                    owner,
                    emitter: *emitter,
                    accumulator: 0.0,
                });
            }
        }
        self.emitters.retain(|state| seen.contains(&state.owner));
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
        if self.emitters.len() >= 64 {
            return Err("particle emitter capacity".into());
        }
        let owner = scene.spawn(parent, transform)?;
        scene.insert_component(owner, emitter)?;
        if !scene.world_matrix(owner)?.is_finite() {
            return Err("invalid particle emitter transform".into());
        }
        self.emitters.push(EmitterState {
            owner,
            emitter,
            accumulator: 0.0,
        });
        if emitter.initial_burst > 0 {
            self.burst(scene, owner, emitter.initial_burst as usize)?;
        }
        Ok(owner)
    }

    /// Removes one emitter node and its runtime state; live particles remain.
    /// # Errors
    /// Rejects scene removal failures.
    pub fn remove(&mut self, scene: &mut SceneGraph, owner: NodeId) -> Result<bool, GameplayError> {
        let Some(index) = self.emitters.iter().position(|state| state.owner == owner) else {
            return Ok(false);
        };
        scene.remove_subtree(owner)?;
        self.emitters.remove(index);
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
        for index in 0..self.emitters.len() {
            if !self.emitters[index].emitter.enabled {
                continue;
            }
            let (owner, emitter, spawn) = {
                let state = &mut self.emitters[index];
                let matrix = scene.world_matrix(state.owner)?;
                if !matrix.is_finite() {
                    return Err("invalid particle emitter transform".into());
                }
                let origin = matrix.w_axis.truncate();
                state.accumulator += state.emitter.rate * dt;
                let spawn = state.accumulator.floor().max(0.0) as usize;
                state.accumulator -= spawn as f32;
                (state.owner, state.emitter, (spawn, origin))
            };
            let _ = owner;
            let (spawn, origin) = spawn;
            self.spawn_particles(origin, emitter, spawn);
        }
        let gravity = [0.0, -9.81, 0.0];
        for particle in &mut self.particles {
            particle.age += dt;
            let damping = (-particle.damping * dt).exp();
            for axis in 0..3 {
                particle.velocity[axis] = particle.velocity[axis] * damping + gravity[axis] * dt;
                particle.position[axis] += particle.velocity[axis] * dt;
            }
        }
        self.particles
            .retain(|particle| particle.age < particle.lifetime);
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
        let Some(index) = self.emitters.iter().position(|state| state.owner == owner) else {
            return Ok(0);
        };
        let emitter = self.emitters[index].emitter;
        let matrix = scene.world_matrix(owner)?;
        if !matrix.is_finite() {
            return Err("invalid particle emitter transform".into());
        }
        let before = self.particles.len();
        self.spawn_particles(matrix.w_axis.truncate(), emitter, count);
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
        let Some(state) = self.emitters.iter_mut().find(|state| state.owner == owner) else {
            return Ok(false);
        };
        state.emitter = emitter;
        Ok(true)
    }

    fn spawn_particles(&mut self, origin: Vec3, emitter: ParticleEmitter3D, mut count: usize) {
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
            count -= 1;
        }
    }

    /// Resets all particles and emitter accumulators.
    pub fn clear(&mut self) {
        self.particles.clear();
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
        self.emitters.len()
    }

    /// Enables or disables continuous emission for one emitter. Existing
    /// particles continue to integrate.
    /// # Errors
    /// Rejects unknown emitters.
    pub fn set_enabled(&mut self, owner: NodeId, enabled: bool) -> Result<bool, GameplayError> {
        let Some(state) = self.emitters.iter_mut().find(|state| state.owner == owner) else {
            return Ok(false);
        };
        state.emitter.enabled = enabled;
        Ok(true)
    }

    fn random_emitter_direction(&mut self, emitter: ParticleEmitter3D) -> Vec3 {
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
            .copied()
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
        };
        let owner = system
            .spawn(&mut scene, None, Transform::default(), emitter)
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
}
