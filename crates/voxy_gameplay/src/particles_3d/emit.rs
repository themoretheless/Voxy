//! Explicit per-particle emission (`ParticleSystem::emit`).
//!
//! [`ParticleSystem::emit`] creates `count` particles for one active emitter
//! from explicit [`ParticleEmitParams3D`] without advancing that emitter's
//! lifecycle clock, emission accumulators or `rate_over_distance` budget. It is
//! triggered emission, like `burst()` / sub-emitters: it works regardless of
//! the emitter's runtime playback state and authored `enabled` flag (Unity's
//! `ParticleSystem.Emit` also works while stopped). A particle created for a
//! `Paused` emitter (or while the system is globally paused) is frozen until
//! `play` / `set_paused(false)`; a particle created for a `Stopped` or
//! authored-disabled emitter starts simulating on the next `step` because only
//! emission is stopped. `emit` never changes the emitter's play state and
//! never re-runs prewarm.
//!
//! # Defaults
//!
//! Unspecified (`None`) fields use the emitter's authored defaults:
//!
//! * `count` defaults to `1`; values `0..=1024` are accepted (`0` creates
//!   nothing). `count > 1024` is rejected.
//! * `position`: world-space initial position; `None` uses the emitter's last
//!   observed world origin (the transform `step`/`sync` last read — `emit` has
//!   no scene argument and does not refresh it).
//! * `velocity`: world-space initial velocity; `None` uses the deterministic
//!   centre of the emitter's launch distribution: the authored `direction`
//!   (normalized, `+Y` when absent) × `speed`, transformed to world in `Local`
//!   simulation space, plus any `InheritVelocity` multiplier × the emitter's
//!   last measured velocity. Shape-volume sampling, `spread`/`cone_angle`
//!   randomisation, spawn jitter and `cone_angle` cone rays are **not** sampled
//!   by `emit` (they are RNG-driven); an explicit velocity is used exactly as
//!   given (no `InheritVelocity` addition, no `Local` transform).
//! * `lifetime`: `None` uses the normal spawn default
//!   (`emitter.lifetime`, scaled by `LifetimeByEmitterSpeed` at the emitter's
//!   last measured speed, clamped like any spawn). An explicit lifetime is
//!   used exactly and must be within
//!   [`ParticleEmitter3D::MIN_LIFETIME`]`..=`[`ParticleEmitter3D::MAX_LIFETIME`]
//!   (0.01..=60 s).
//! * `size`: `None` uses `emitter.size`; an explicit size must be in
//!   `0.1..=64.0` (the authored range).
//! * `color`: `None` uses `emitter.color`; explicit channels must be finite
//!   and in `0.0..=1.0` (RGBA, same as authored).
//! * `rotation` (default `0.0`): initial billboard rotation in radians,
//!   `|rotation| <= 1000`; the emitter's `rotation_min..rotation_max` random
//!   range is not sampled.
//! * `angular_velocity` (default `0.0`): billboard angular velocity in
//!   radians/second, `|angular_velocity| <= 1000`; the emitter's
//!   `angular_velocity_min..angular_velocity_max` range is not sampled.
//! * `custom_data`: explicit `[[f32; 4]; 4]` payload; `None` uses the
//!   emitter's spawn-time `CustomData` payload (its last authored module, or
//!   no payload). Present channels must be finite and within
//!   `±ParticleModule3D::MAX_CUSTOM_DATA_COMPONENT` (1,000,000). An explicit
//!   payload overrides the emitter's module for the emitted particles only;
//!   see `custom_data`.
//!
//! `end_color` / `end_size` are `emitter.color_end.unwrap_or(color)` and
//! `emitter.size_end.unwrap_or(size)` exactly like a legacy spawn. Over-lifetime
//! curves (`color_over_lifetime`, `size_over_lifetime`,
//! `rotation_over_lifetime`) are sampled at normalized age zero and applied to
//! the visible birth values exactly like a legacy spawn; `damping` comes from
//! the emitter. Spawn-time `LifetimeByEmitterSpeed` / `InheritVelocity` only
//! shape the unspecified-field defaults; all per-step modules (forces,
//! velocities, limits, noise, colliders, triggers, world collisions, speed
//! colour/size/rotation, ...) apply on the next normal `step` exactly as for
//! any other live particle.
//!
//! `emit` itself never touches the legacy particle RNG (`ParticleSystem::seed`)
//! and never advances the legacy spawn counters: explicit values are
//! deterministic and no random jitter is applied. Per-particle module random
//! keys and texture-sheet sprite keys are still assigned from their separate
//! deterministic counters (like legacy spawns) so `randomized`
//! `ForceOverLifetime` and `random_start` texture sheets stay deterministic;
//! with `count == 0` nothing is consumed. If the emitter has birth
//! `sub_emitters`, each emitted particle fires them through the normal spawn
//! path exactly like a legacy birth (those children may consume RNG); the
//! returned "created" count is the total number of particles appended by the
//! call, including those children, matching `burst()`.
//!
//! # Capacity, trails, events and indexing
//!
//! The system-wide particle capacity is the hard bound: emission stops when
//! `particles.len() == capacity`, silently dropping the remainder of the
//! requested count, and `emit` returns the number of particles actually
//! created (so a full system returns `0`). Particles are appended to the
//! emitter's `particle_emitters` id and the parallel per-particle vectors, so
//! texture lookup (`particle_texture`, `sprite_frame`), sorting, modules and
//! trails address them exactly like legacy-spawned particles. If the emitter
//! has an enabled `trail`, each emitted particle starts with a one-vertex
//! trail strip at the emitted position. Trigger containment is initialised at
//! the emitted world position through the normal spawn mask (no synthetic
//! `Enter` event for a particle born inside a volume); world-collision and
//! trigger events are recorded by later steps. `emit` validates every field
//! before touching the system and returns `Err` for invalid parameters.
//!
//! `emit` returns `Ok(0)` for an unknown, inactive or removed owner (matching
//! `burst`). Invalid parameters are rejected even when the owner is unknown.

use super::helpers::SubEmitterEvent;
use super::module_step::ParticleBase3D;
use super::trails::TrailState;
use super::*;

/// Explicit parameters for [`ParticleSystem::emit`].
///
/// Every field is optional in the serialized form: `{}` deserializes to
/// `Default` (`count: 1`, no explicit overrides, zero rotation/angular
/// velocity). See the `emit` module documentation for the defaults, bounds and
/// play-state semantics.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ParticleEmitParams3D {
    /// Number of particles to create (`0..=1024`, default `1`).
    pub count: u32,
    /// World-space initial position; `None` uses the emitter origin.
    pub position: Option<[f32; 3]>,
    /// World-space initial velocity; `None` uses the emitter's default launch
    /// velocity (see the module documentation).
    pub velocity: Option<[f32; 3]>,
    /// Lifetime in seconds (`0.01..=60.0`); `None` uses the emitter's spawn
    /// lifetime (including `LifetimeByEmitterSpeed`).
    pub lifetime: Option<f32>,
    /// Billboard size (`0.1..=64.0`); `None` uses `emitter.size`.
    pub size: Option<f32>,
    /// Spawn colour RGBA (`0.0..=1.0` per channel); `None` uses
    /// `emitter.color`.
    pub color: Option<[f32; 4]>,
    /// Initial billboard rotation in radians (`|rotation| <= 1000`, default
    /// `0.0`). The emitter's random rotation range is not sampled.
    pub rotation: f32,
    /// Billboard angular velocity in radians/second
    /// (`|angular_velocity| <= 1000`, default `0.0`). The emitter's random
    /// angular-velocity range is not sampled.
    pub angular_velocity: f32,
    /// Explicit per-particle `CustomData` channels; `None` uses the emitter's
    /// last-authored `CustomData` module (or no payload). Present values must
    /// be finite and within `±ParticleModule3D::MAX_CUSTOM_DATA_COMPONENT`.
    pub custom_data: Option<ParticleCustomData3D>,
}

impl Default for ParticleEmitParams3D {
    fn default() -> Self {
        Self {
            count: 1,
            position: None,
            velocity: None,
            lifetime: None,
            size: None,
            color: None,
            rotation: 0.0,
            angular_velocity: 0.0,
            custom_data: None,
        }
    }
}

impl ParticleEmitParams3D {
    /// Largest accepted [`Self::count`] value.
    pub const MAX_COUNT: u32 = 1024;
    /// Smallest accepted explicit [`Self::lifetime`] in seconds.
    pub const MIN_LIFETIME: f32 = ParticleEmitter3D::MIN_LIFETIME;
    /// Largest accepted explicit [`Self::lifetime`] in seconds.
    pub const MAX_LIFETIME: f32 = ParticleEmitter3D::MAX_LIFETIME;
    /// Smallest accepted explicit [`Self::size`].
    pub const MIN_SIZE: f32 = 0.1;
    /// Largest accepted explicit [`Self::size`].
    pub const MAX_SIZE: f32 = 64.0;

    /// Whether every field is finite and inside its documented bounds.
    ///
    /// `count` must be `0..=1024`; `position` / `velocity` components must be
    /// finite; an explicit `lifetime` must be in
    /// `ParticleEmitter3D::MIN_LIFETIME..=MAX_LIFETIME`; an explicit `size`
    /// must be in `0.1..=64.0`; explicit colour channels must be in
    /// `0.0..=1.0`; `rotation` and `angular_velocity` must be finite and within
    /// `±ParticleEmitter3D::MAX_ROTATION` / `±MAX_ANGULAR_VELOCITY`.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.count <= Self::MAX_COUNT
            && self
                .position
                .is_none_or(|position| position.iter().all(|value| value.is_finite()))
            && self
                .velocity
                .is_none_or(|velocity| velocity.iter().all(|value| value.is_finite()))
            && self.lifetime.is_none_or(|lifetime| {
                lifetime.is_finite()
                    && (Self::MIN_LIFETIME..=Self::MAX_LIFETIME).contains(&lifetime)
            })
            && self.size.is_none_or(|size| {
                size.is_finite() && (Self::MIN_SIZE..=Self::MAX_SIZE).contains(&size)
            })
            && self.color.is_none_or(|color| {
                color
                    .iter()
                    .all(|channel| channel.is_finite() && (0.0..=1.0).contains(channel))
            })
            && self.rotation.is_finite()
            && self.rotation.abs() <= ParticleEmitter3D::MAX_ROTATION
            && self.angular_velocity.is_finite()
            && self.angular_velocity.abs() <= ParticleEmitter3D::MAX_ANGULAR_VELOCITY
            && self
                .custom_data
                .as_ref()
                .is_none_or(custom_data::valid_custom_data)
    }
}

/// Deterministic centre of the emitter's launch distribution for `emit`:
/// authored direction (or `+Y`) × speed, `Local`-transformed to world, plus
/// `InheritVelocity` × the emitter's last measured velocity. No RNG is used.
fn default_emit_velocity(emitter: &ParticleEmitter3D, world: Mat4, emitter_velocity: Vec3) -> Vec3 {
    let direction = emitter.direction.map_or(Vec3::Y, |direction| {
        Vec3::from_array(direction).normalize_or_zero()
    });
    let mut velocity = direction * emitter.speed;
    if emitter.simulation_space == ParticleSimulationSpace3D::Local {
        velocity = world.transform_vector3(velocity);
    }
    let inherit_multiplier: f32 = emitter
        .modules
        .iter()
        .filter_map(|module| match module {
            ParticleModule3D::InheritVelocity { multiplier } => Some(*multiplier),
            _ => None,
        })
        .sum();
    let inherited = emitter_velocity * inherit_multiplier;
    if inherited != Vec3::ZERO {
        velocity += inherited;
    }
    velocity
}

impl ParticleSystem {
    /// Spawns `params.count` particles from the active emitter owned by
    /// `owner` without advancing its lifecycle clock, rate or emission
    /// accumulators. Returns the number of particles actually created (bounded
    /// by the system capacity; `0` when the owner is unknown/inactive or the
    /// system is full).
    ///
    /// Triggered emission works regardless of runtime [`ParticlePlayState`] and
    /// authored `enabled`: particles emitted for a paused emitter (or a
    /// globally paused system) are created at age zero and stay frozen until
    /// playback resumes; particles emitted for a stopped or disabled emitter
    /// simulate on the next step. See the `emit` module documentation for the
    /// exact default values, validation bounds and module semantics.
    ///
    /// # Errors
    /// Rejects invalid parameters (`count > 1024`, non-finite or out-of-range
    /// position/velocity/lifetime/size/colour/rotation/angular velocity). An
    /// unknown owner returns `Ok(0)`.
    pub fn emit(
        &mut self,
        owner: NodeId,
        params: &ParticleEmitParams3D,
    ) -> Result<usize, GameplayError> {
        if !params.valid() {
            return Err("invalid particle emit parameters".into());
        }
        let Some(index) = self
            .emitters
            .iter()
            .position(|state| state.owner == owner && state.active)
        else {
            return Ok(0);
        };
        let emitter = self.emitters[index].emitter.clone();
        let emitter_id = self.emitters[index].id;
        let world = self.emitters[index].world;
        let emitter_velocity = self.emitters[index].velocity;
        let before = self.particles.len();
        self.emit_particles(emitter_id, &emitter, world, emitter_velocity, params);
        self.refresh_particle_lights();
        Ok(self.particles.len() - before)
    }

    fn emit_particles(
        &mut self,
        emitter_id: u32,
        emitter: &ParticleEmitter3D,
        world: Mat4,
        emitter_velocity: Vec3,
        params: &ParticleEmitParams3D,
    ) {
        let position = params
            .position
            .map_or(world.w_axis.truncate(), Vec3::from_array);
        let velocity = params.velocity.map_or_else(
            || default_emit_velocity(emitter, world, emitter_velocity),
            Vec3::from_array,
        );
        let lifetime = params
            .lifetime
            .unwrap_or_else(|| lifetime_speed::spawn_lifetime(emitter, emitter_velocity));
        let base_color = params.color.unwrap_or(emitter.color);
        let base_size = params.size.unwrap_or(emitter.size);
        let end_color = emitter.color_end.unwrap_or(base_color);
        let end_size = emitter.size_end.unwrap_or(base_size);
        let mut visible_color = base_color;
        let mut visible_end_color = end_color;
        let mut visible_size = base_size;
        let mut visible_end_size = end_size;
        let mut visible_angular_velocity = params.angular_velocity;
        let curves = curves::EmitterCurves3D::from_emitter(emitter);
        curves.apply(
            0.0,
            lifetime,
            &mut visible_color,
            &mut visible_end_color,
            &mut visible_size,
            &mut visible_end_size,
            &mut visible_angular_velocity,
        );
        let position_array = position.to_array();
        let trigger_mask = trigger::spawn_mask(&emitter.modules, world.inverse(), position_array);
        let trail = emitter
            .trail
            .as_ref()
            .filter(|trail| trail.enabled)
            .cloned();
        let damping = emitter.damping;
        let rotation = params.rotation;
        let custom_data_payload = params
            .custom_data
            .or_else(|| custom_data::spawn_custom_data(emitter));
        let mut remaining =
            (params.count as usize).min(self.capacity.saturating_sub(self.particles.len()));
        while remaining > 0 && self.particles.len() < self.capacity {
            // Separate deterministic streams, exactly like a legacy spawn:
            // they never touch the legacy particle RNG `seed`.
            let random_key = self.next_particle_random;
            self.next_particle_random = self.next_particle_random.wrapping_add(0x9e37_79b9);
            let sprite_key = self.next_sprite_random;
            self.next_sprite_random = self.next_sprite_random.wrapping_add(0x9e37_79b9);
            self.particles.push(Particle3D {
                position: position_array,
                velocity: velocity.to_array(),
                age: 0.0,
                lifetime,
                color: visible_color,
                end_color: visible_end_color,
                size: visible_size,
                end_size: visible_end_size,
                damping,
                rotation,
                angular_velocity: visible_angular_velocity,
            });
            self.particle_emitters.push(emitter_id);
            self.particle_depths.push(0);
            self.particle_bases.push(ParticleBase3D {
                color: base_color,
                end_color,
                size: base_size,
                end_size,
                angular_velocity: params.angular_velocity,
                random: random_key,
            });
            self.particle_sprite_keys.push(sprite_key);
            self.particle_triggers.push(trigger_mask);
            self.particle_custom_data.push(custom_data_payload);
            self.particle_trails.push(
                trail
                    .clone()
                    .map(|config| Box::new(TrailState::new(config, position_array))),
            );
            remaining -= 1;
            if !emitter.sub_emitters.is_empty()
                && let Some(&born) = self.particles.last()
            {
                self.trigger_sub_emitters(&born, emitter_id, 0, SubEmitterEvent::Birth);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;

    fn scene_with(emitter: ParticleEmitter3D) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(3);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, emitter).unwrap();
        (scene, owner)
    }

    fn emit_emitter() -> ParticleEmitter3D {
        ParticleEmitter3D {
            rate: 0.0,
            lifetime: 2.0,
            speed: 3.0,
            gravity: 0.0,
            direction: Some([1.0, 0.0, 0.0]),
            color: [0.2, 0.3, 0.4, 0.5],
            size: 2.5,
            damping: 0.1,
            ..ParticleEmitter3D::default()
        }
    }

    #[test]
    fn emit_defaults_use_emitter_values() {
        let (scene, owner) = scene_with(emit_emitter());
        let mut system = ParticleSystem::build(&scene, 16).unwrap();
        assert_eq!(
            system
                .emit(owner, &ParticleEmitParams3D::default())
                .unwrap(),
            1
        );
        assert_eq!(system.len(), 1);
        let particle = system.particles()[0];
        assert_eq!(particle.position, [0.0, 0.0, 0.0]);
        assert_eq!(
            particle.velocity,
            [3.0, 0.0, 0.0],
            "default direction × speed"
        );
        assert_eq!(particle.age, 0.0);
        assert_eq!(particle.lifetime, 2.0);
        assert_eq!(particle.color, [0.2, 0.3, 0.4, 0.5]);
        assert_eq!(particle.end_color, particle.color);
        assert_eq!(particle.size, 2.5);
        assert_eq!(particle.end_size, particle.size);
        assert_eq!(particle.damping, 0.1);
        assert_eq!(particle.rotation, 0.0);
        assert_eq!(particle.angular_velocity, 0.0);
        assert_eq!(system.particle_emitters, [0]);
        assert_eq!(system.particle_depths, [0]);

        // No authored direction: the legacy default launch axis is +Y.
        let mut upward = emit_emitter();
        upward.direction = None;
        let (scene, owner) = scene_with(upward);
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        system
            .emit(owner, &ParticleEmitParams3D::default())
            .unwrap();
        assert_eq!(system.particles()[0].velocity, [0.0, 3.0, 0.0]);

        // Authored end colour / end size and damping cover unspecified fields.
        let mut with_ends = emit_emitter();
        with_ends.color_end = Some([0.9, 0.8, 0.7, 0.6]);
        with_ends.size_end = Some(0.75);
        let (scene, owner) = scene_with(with_ends);
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        system
            .emit(owner, &ParticleEmitParams3D::default())
            .unwrap();
        assert_eq!(system.particles()[0].end_color, [0.9, 0.8, 0.7, 0.6]);
        assert_eq!(system.particles()[0].end_size, 0.75);
    }

    #[test]
    fn emit_explicit_fields_override_defaults() {
        let (scene, owner) = scene_with(emit_emitter());
        let mut system = ParticleSystem::build(&scene, 16).unwrap();
        let params = ParticleEmitParams3D {
            count: 3,
            position: Some([1.0, 2.0, 3.0]),
            velocity: Some([4.0, 5.0, 6.0]),
            lifetime: Some(0.75),
            size: Some(1.25),
            color: Some([1.0, 0.0, 0.0, 1.0]),
            rotation: 0.5,
            angular_velocity: 1.5,
            custom_data: None,
        };
        assert!(params.valid());
        assert_eq!(system.emit(owner, &params).unwrap(), 3);
        assert_eq!(system.len(), 3);
        for particle in system.particles() {
            assert_eq!(particle.position, [1.0, 2.0, 3.0]);
            assert_eq!(particle.velocity, [4.0, 5.0, 6.0]);
            assert_eq!(particle.age, 0.0);
            assert_eq!(particle.lifetime, 0.75);
            assert_eq!(particle.color, [1.0, 0.0, 0.0, 1.0]);
            assert_eq!(particle.end_color, [1.0, 0.0, 0.0, 1.0]);
            assert_eq!(particle.size, 1.25);
            assert_eq!(particle.end_size, 1.25);
            assert_eq!(particle.rotation, 0.5);
            assert_eq!(particle.angular_velocity, 1.5);
            assert_eq!(particle.damping, 0.1);
        }
    }

    #[test]
    fn emit_does_not_advance_emitter_clock_or_accumulators() {
        let mut authored = emit_emitter();
        authored.rate = 10.0;
        authored.speed = 0.0;
        let (scene, owner) = scene_with(authored);
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.125).unwrap();
        let clock = system.emitters[0].clock;
        let accumulator = system.emitters[0].accumulator;
        let distance_accumulator = system.emitters[0].distance_accumulator;
        assert_eq!(system.len(), 1);
        let before = system.len();
        assert_eq!(
            system
                .emit(owner, &ParticleEmitParams3D::default())
                .unwrap(),
            1
        );
        assert_eq!(system.len(), before + 1);
        assert_eq!(system.emitters[0].clock, clock);
        assert_eq!(system.emitters[0].accumulator, accumulator);
        assert_eq!(
            system.emitters[0].distance_accumulator,
            distance_accumulator
        );
    }

    #[test]
    fn emit_capacity_is_a_hard_bound_and_returns_created() {
        let (scene, owner) = scene_with(emit_emitter());
        let mut system = ParticleSystem::build(&scene, 4).unwrap();
        assert_eq!(
            system
                .emit(
                    owner,
                    &ParticleEmitParams3D {
                        count: 10,
                        ..ParticleEmitParams3D::default()
                    }
                )
                .unwrap(),
            4
        );
        assert_eq!(system.len(), 4);
        assert_eq!(
            system
                .emit(owner, &ParticleEmitParams3D::default())
                .unwrap(),
            0
        );
        assert_eq!(system.len(), 4);

        let (scene, owner) = scene_with(emit_emitter());
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        assert_eq!(
            system
                .emit(
                    owner,
                    &ParticleEmitParams3D {
                        count: ParticleEmitParams3D::MAX_COUNT,
                        ..ParticleEmitParams3D::default()
                    }
                )
                .unwrap(),
            8
        );
        assert_eq!(system.len(), 8);

        let (scene, owner) = scene_with(emit_emitter());
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        assert_eq!(
            system
                .emit(
                    owner,
                    &ParticleEmitParams3D {
                        count: 0,
                        ..ParticleEmitParams3D::default()
                    }
                )
                .unwrap(),
            0
        );
        assert!(system.is_empty());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "table-driven validation coverage lists every bounded field"
    )]
    fn emit_validation_rejects_nonfinite_and_out_of_range_fields() {
        let (scene, owner) = scene_with(emit_emitter());
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        let base = ParticleEmitParams3D::default();
        assert!(base.valid());
        assert!(
            ParticleEmitParams3D {
                count: ParticleEmitParams3D::MAX_COUNT,
                ..base
            }
            .valid()
        );
        assert!(
            !ParticleEmitParams3D {
                count: ParticleEmitParams3D::MAX_COUNT + 1,
                ..base
            }
            .valid()
        );

        let invalid = [
            ParticleEmitParams3D {
                position: Some([f32::NAN, 0.0, 0.0]),
                ..base
            },
            ParticleEmitParams3D {
                position: Some([0.0, f32::INFINITY, 0.0]),
                ..base
            },
            ParticleEmitParams3D {
                velocity: Some([0.0, 0.0, f32::NEG_INFINITY]),
                ..base
            },
            ParticleEmitParams3D {
                lifetime: Some(0.0),
                ..base
            },
            ParticleEmitParams3D {
                lifetime: Some(ParticleEmitParams3D::MIN_LIFETIME - 0.001),
                ..base
            },
            ParticleEmitParams3D {
                lifetime: Some(ParticleEmitParams3D::MAX_LIFETIME + 0.1),
                ..base
            },
            ParticleEmitParams3D {
                lifetime: Some(f32::NAN),
                ..base
            },
            ParticleEmitParams3D {
                size: Some(0.0),
                ..base
            },
            ParticleEmitParams3D {
                size: Some(65.0),
                ..base
            },
            ParticleEmitParams3D {
                size: Some(f32::INFINITY),
                ..base
            },
            ParticleEmitParams3D {
                color: Some([1.1, 0.0, 0.0, 1.0]),
                ..base
            },
            ParticleEmitParams3D {
                color: Some([0.0, -0.1, 0.0, 1.0]),
                ..base
            },
            ParticleEmitParams3D {
                color: Some([0.0, 0.0, 0.0, f32::NAN]),
                ..base
            },
            ParticleEmitParams3D {
                rotation: 1000.5,
                ..base
            },
            ParticleEmitParams3D {
                angular_velocity: -1000.5,
                ..base
            },
            ParticleEmitParams3D {
                angular_velocity: f32::NAN,
                ..base
            },
        ];
        for params in invalid {
            assert!(!params.valid(), "invalid params accepted: {params:?}");
            assert!(system.emit(owner, &params).is_err(), "{params:?}");
        }
        assert!(system.is_empty(), "rejected emits create nothing");

        // The inclusive bounds are accepted.
        let valid = ParticleEmitParams3D {
            count: 0,
            lifetime: Some(ParticleEmitParams3D::MAX_LIFETIME),
            size: Some(ParticleEmitParams3D::MAX_SIZE),
            color: Some([0.0, 0.5, 1.0, 1.0]),
            rotation: 1000.0,
            angular_velocity: -1000.0,
            position: Some([1.0e6, -1.0e6, 0.0]),
            velocity: Some([0.0, 0.0, 0.0]),
            custom_data: None,
        };
        assert!(valid.valid());
        assert_eq!(system.emit(owner, &valid).unwrap(), 0);
    }

    #[test]
    fn emit_default_lifetime_honours_lifetime_by_emitter_speed() {
        let mut authored = emit_emitter();
        authored.speed = 0.0;
        authored.lifetime = 2.0;
        authored.modules = vec![ParticleModule3D::LifetimeByEmitterSpeed {
            speed_range: [0.0, 10.0],
            lifetime_multiplier: [0.5, 2.0],
        }];
        let (scene, owner) = scene_with(authored);
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        system
            .emit(owner, &ParticleEmitParams3D::default())
            .unwrap();
        assert_eq!(system.particles()[0].lifetime, 1.0);
        system
            .emit(
                owner,
                &ParticleEmitParams3D {
                    lifetime: Some(1.75),
                    ..ParticleEmitParams3D::default()
                },
            )
            .unwrap();
        assert_eq!(
            system.particles()[1].lifetime,
            1.75,
            "explicit lifetime wins"
        );
    }

    #[test]
    fn emit_modules_apply_on_the_next_step() {
        let mut authored = emit_emitter();
        authored.speed = 0.0;
        authored.direction = None;
        authored.modules = vec![ParticleModule3D::ForceOverLifetime {
            force: [10.0, 0.0, 0.0],
            randomized: false,
            space: ParticleModuleSpace3D::World,
        }];
        let (scene, owner) = scene_with(authored);
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        system
            .emit(owner, &ParticleEmitParams3D::default())
            .unwrap();
        assert_eq!(system.particles()[0].velocity, [0.0; 3]);
        assert_eq!(system.particles()[0].position, [0.0; 3]);
        system.step(&scene, 0.1).unwrap();
        let particle = system.particles()[0];
        assert!((particle.velocity[0] - 1.0).abs() < 1e-5);
        assert!((particle.position[0] - 0.1).abs() < 1e-5);
        assert!((particle.age - 0.1).abs() < 1e-6);
    }

    #[test]
    fn emit_works_when_stopped_paused_disabled_or_globally_paused() {
        let mut authored = emit_emitter();
        authored.lifetime = 5.0;
        authored.speed = 1.0;
        authored.gravity = 0.0;
        authored.damping = 0.0;
        let (scene, owner) = scene_with(authored);
        let mut system = ParticleSystem::build(&scene, 32).unwrap();

        // Stopped: emit works and the particles simulate on the next step.
        system.stop(owner, true).unwrap();
        assert_eq!(
            system
                .emit(
                    owner,
                    &ParticleEmitParams3D {
                        count: 1,
                        ..ParticleEmitParams3D::default()
                    }
                )
                .unwrap(),
            1
        );
        system.step(&scene, 0.25).unwrap();
        assert!((system.particles()[0].age - 0.25).abs() < 1e-6);
        assert!((system.particles()[0].position[0] - 0.25).abs() < 1e-5);

        // Paused: emit creates but the new particle stays frozen until play.
        // (`pause` from Stopped is a no-op, so start playing first.)
        system.play(owner).unwrap();
        system.pause(owner).unwrap();
        assert_eq!(
            system
                .emit(owner, &ParticleEmitParams3D::default())
                .unwrap(),
            1
        );
        assert_eq!(system.len(), 2);
        let frozen = system.particles().to_vec();
        system.step(&scene, 0.5).unwrap();
        assert_eq!(system.particles(), frozen.as_slice());
        system.play(owner).unwrap();
        system.step(&scene, 0.25).unwrap();
        assert!((system.particles()[1].age - 0.25).abs() < 1e-6);

        // Authored disabled: emit works, particles keep simulating.
        let mut disabled = emit_emitter();
        disabled.enabled = false;
        disabled.lifetime = 5.0;
        let (disabled_scene, disabled_owner) = scene_with(disabled);
        let mut disabled_system = ParticleSystem::build(&disabled_scene, 8).unwrap();
        assert_eq!(
            disabled_system
                .emit(disabled_owner, &ParticleEmitParams3D::default())
                .unwrap(),
            1
        );
        disabled_system.step(&disabled_scene, 0.25).unwrap();
        assert!((disabled_system.particles()[0].age - 0.25).abs() < 1e-6);

        // Globally paused: emit creates, nothing simulates until unpaused.
        let (scene, owner) = scene_with(emit_emitter());
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        system.set_paused(true);
        assert_eq!(
            system
                .emit(owner, &ParticleEmitParams3D::default())
                .unwrap(),
            1
        );
        system.step(&scene, 0.5).unwrap();
        assert_eq!(system.particles()[0].age, 0.0);
        system.set_paused(false);
        system.step(&scene, 0.25).unwrap();
        assert!((system.particles()[0].age - 0.25).abs() < 1e-6);
    }

    #[test]
    fn emit_creates_trails_and_uses_emitter_texture_mapping() {
        let mut authored = emit_emitter();
        authored.trail = Some(ParticleTrail3D::default());
        authored.texture = Some("fx/spark.png".to_owned());
        let (scene, owner) = scene_with(authored);
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        let params = ParticleEmitParams3D {
            count: 2,
            position: Some([5.0, 6.0, 7.0]),
            ..ParticleEmitParams3D::default()
        };
        assert_eq!(system.emit(owner, &params).unwrap(), 2);
        let strips = system.trail_strips();
        assert_eq!(strips.len(), 2);
        for (index, strip) in strips.iter().enumerate() {
            assert_eq!(strip.particle_index, index);
            assert_eq!(strip.points.len(), 1, "one initial trail point");
            assert_eq!(strip.points[0].position, [5.0, 6.0, 7.0]);
        }
        assert!(system.has_textured_particles());
        assert_eq!(system.particle_texture(0), Some("fx/spark.png"));
        assert_eq!(system.sprite_frame(0), Some([0.0, 0.0, 1.0, 1.0]));
        assert_eq!(system.particle_texture(2), None);
        assert_eq!(system.sprite_frame(2), None);
    }

    #[test]
    fn emit_does_not_consume_the_legacy_rng_stream() {
        let mut authored = emit_emitter();
        authored.rate = 10.0;
        authored.spread = 0.5;
        authored.speed = 2.0;
        authored.color_jitter = 0.25;
        authored.size_jitter = 0.25;
        authored.shape = ParticleShape3D::Sphere { radius: 0.5 };
        let (scene, owner) = scene_with(authored);
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        let mut twin = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.1).unwrap();
        twin.step(&scene, 0.1).unwrap();
        let seed = system.seed;
        let next_particle_random = system.next_particle_random;
        let next_sprite_random = system.next_sprite_random;
        let params = ParticleEmitParams3D {
            count: 2,
            position: Some([3.0, 0.0, 0.0]),
            velocity: Some([1.0, 2.0, 3.0]),
            ..ParticleEmitParams3D::default()
        };
        assert_eq!(system.emit(owner, &params).unwrap(), 2);
        assert_eq!(system.seed, seed, "legacy RNG seed must not advance");
        assert_eq!(
            system.next_particle_random,
            next_particle_random
                .wrapping_add(0x9e37_79b9)
                .wrapping_add(0x9e37_79b9)
        );
        assert_eq!(
            system.next_sprite_random,
            next_sprite_random
                .wrapping_add(0x9e37_79b9)
                .wrapping_add(0x9e37_79b9)
        );
        system.step(&scene, 0.1).unwrap();
        twin.step(&scene, 0.1).unwrap();
        let emitted = system.particles().last().copied().unwrap();
        let twin_last = twin.particles().last().copied().unwrap();
        assert_eq!(
            emitted, twin_last,
            "normal spawns after emit follow the untouched legacy RNG stream"
        );
    }

    #[test]
    fn emit_local_simulation_space_uses_world_position_and_velocity() {
        let mut scene = SceneGraph::new(2);
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: glam::Vec3::new(10.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let mut authored = emit_emitter();
        authored.speed = 2.0;
        authored.simulation_space = ParticleSimulationSpace3D::Local;
        scene.insert_component(owner, authored).unwrap();
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        system
            .emit(owner, &ParticleEmitParams3D::default())
            .unwrap();
        let particle = system.particles()[0];
        assert_eq!(particle.position, [10.0, 0.0, 0.0], "None = emitter origin");
        assert_eq!(
            particle.velocity,
            [2.0, 0.0, 0.0],
            "default launch in world"
        );

        // Explicit position/velocity are world-space and used exactly.
        system
            .emit(
                owner,
                &ParticleEmitParams3D {
                    position: Some([1.0, 2.0, 3.0]),
                    velocity: Some([0.0, 0.0, 5.0]),
                    ..ParticleEmitParams3D::default()
                },
            )
            .unwrap();
        let explicit = system.particles()[1];
        assert_eq!(explicit.position, [1.0, 2.0, 3.0]);
        assert_eq!(explicit.velocity, [0.0, 0.0, 5.0]);
    }

    #[test]
    fn emit_triggers_birth_sub_emitters_and_counts_children() {
        let mut parent = emit_emitter();
        parent.name = Some("parent".to_owned());
        parent.speed = 0.0;
        parent.sub_emitters = vec![ParticleSubEmitter3D {
            target: "child".to_owned(),
            on_birth: true,
            on_death: false,
            count: 2,
            max_depth: 1,
            inherit_velocity: 0.0,
        }];
        let mut child = emit_emitter();
        child.name = Some("child".to_owned());
        child.speed = 0.0;
        let mut scene = SceneGraph::new(4);
        let parent_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(parent_owner, parent).unwrap();
        let child_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(child_owner, child).unwrap();
        let mut system = ParticleSystem::build(&scene, 16).unwrap();
        assert_eq!(
            system
                .emit(parent_owner, &ParticleEmitParams3D::default())
                .unwrap(),
            3
        );
        assert_eq!(system.len(), 3);
        assert_eq!(
            system
                .particle_emitters
                .iter()
                .filter(|id| **id == 0)
                .count(),
            1
        );
        assert_eq!(
            system
                .particle_emitters
                .iter()
                .filter(|id| **id == 1)
                .count(),
            2
        );
    }

    #[test]
    fn emit_unknown_owner_returns_zero_and_defaults_serde() {
        let (scene, _) = scene_with(emit_emitter());
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        let mut other = SceneGraph::new(1);
        let stranger = other.spawn(None, Transform::default()).unwrap();
        assert_eq!(
            system
                .emit(stranger, &ParticleEmitParams3D::default())
                .unwrap(),
            0
        );
        assert!(
            system
                .emit(
                    stranger,
                    &ParticleEmitParams3D {
                        count: ParticleEmitParams3D::MAX_COUNT + 1,
                        ..ParticleEmitParams3D::default()
                    }
                )
                .is_err(),
            "invalid parameters are rejected before the owner lookup"
        );

        let default: ParticleEmitParams3D = serde_json::from_str("{}").unwrap();
        assert_eq!(default, ParticleEmitParams3D::default());
        assert_eq!(default.count, 1);
        assert_eq!(default.rotation, 0.0);
        assert_eq!(default.angular_velocity, 0.0);
        let full: ParticleEmitParams3D = serde_json::from_str(
            r#"{"count":4,"position":[1.0,2.0,3.0],"velocity":[0.0,4.0,0.0],"lifetime":0.75,"size":1.5,"color":[1.0,0.25,0.1,1.0],"rotation":0.5,"angular_velocity":1.2}"#,
        )
        .unwrap();
        assert_eq!(full.count, 4);
        assert_eq!(full.position, Some([1.0, 2.0, 3.0]));
        assert_eq!(full.velocity, Some([0.0, 4.0, 0.0]));
        assert_eq!(full.lifetime, Some(0.75));
        assert_eq!(full.size, Some(1.5));
        assert_eq!(full.color, Some([1.0, 0.25, 0.1, 1.0]));
        assert_eq!(full.rotation, 0.5);
        assert_eq!(full.angular_velocity, 1.2);
        assert!(
            serde_json::from_str::<ParticleEmitParams3D>(r#"{"bogus":1}"#).is_err(),
            "unknown emit fields are rejected"
        );
    }
}
