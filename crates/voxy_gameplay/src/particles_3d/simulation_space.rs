//! Unity-style particle simulation space: `World` (legacy) and `Local`.
//!
//! [`ParticleSimulationSpace3D::World`] is the default and keeps the original
//! behavior: particles are stored and simulated in world space and stay where
//! they were spawned when the emitter node moves or rotates.
//!
//! [`ParticleSimulationSpace3D::Local`] makes live particles belong to the
//! emitter node's local frame after they are born. [`Particle3D::position`] and
//! [`Particle3D::velocity`] stay world-space for renderer compatibility, but
//! every simulation step first applies the emitter's world-transform delta
//! (from the transform tracked at the previous processed step to the current
//! world transform) to particles that already existed at the start of the
//! step:
//!
//! * `position = delta * position` — translation moves particles with the
//!   emitter; rotation orbits their offsets around the emitter origin; scale
//!   changes stretch offsets. The full affine delta
//!   (`current_world * previous_world⁻¹`) is used, so uniform scale is exact
//!   and non-uniform scale stretches along the emitter's local axes.
//! * `velocity = linear(delta) * velocity` — rotation rotates velocity
//!   directions and uniform scale scales speed.
//! * Stored trail vertices are transformed by the same delta, so a trail is
//!   part of the local simulation and stays attached to its particle.
//! * Lifetime, age, size, colour, billboard rotation and angular velocity are
//!   never touched by the follow transform; only the two world vectors above
//!   (and trail history) move.
//!
//! Particles spawned in `Local` space sample their shape offset and emission
//! direction exactly as in `World` (same RNG draws and the same local values)
//! and are then transformed to world by the emitter's current world matrix.
//! Spawn anchors (the emitter origin for regular emission, the parent
//! particle's world position for sub-emitters and trigger emits) stay
//! world-space points; only the local offset and direction are rotated and
//! scaled. Sub-emitter children belong to the target emitter, whose frame is
//! the one used for their spawn direction and for their later following.
//!
//! # Interaction with world-space stages
//!
//! After the delta, the step runs the unchanged world-space integration: world
//! gravity, module forces (including `space: local` modules, which sample the
//! current emitter world matrix), external-force volumes, legacy colliders,
//! `WorldCollision`, triggers and speed/curve modules all use the particle's
//! current world position and velocity. Gravity is therefore world `-Y` for
//! local particles, and world collision always probes current world positions.
//! `InheritVelocity` and `LifetimeByEmitterSpeed` still measure the world
//! origin delta; `InheritVelocity` adds its world-space velocity on top of the
//! frame-follow motion (leave it unset or zero for pure local following).
//! Every resulting world velocity is rotated/scaled by the next step's delta.
//!
//! # Tracking lifecycle
//!
//! Each emitter remembers the world transform it last followed in
//! `EmitterState::local_world`. It is seeded at activation (so a new emitter's
//! first step has an identity delta) and advanced by every step that processes
//! the emitter, including zero `dt` and `simulation_speed == 0` (frame
//! attachment is geometric, not simulation time). Paused steps do not run, so
//! the next unpaused step includes any transform change that happened
//! meanwhile. `prewarm` holds the transform fixed for its whole pass (no
//! per-substep deltas; local spawn transforms still apply to prewarmed
//! particles, and a pending activation delta is applied on the first substep).
//! `clear()` resets tracking to the last observed transform. `burst()` catches
//! existing local particles up to the current scene transform before spawning,
//! so a burst between ticks neither double-applies nor skips a delta.
//! Spawning into a local emitter that still has a pending delta (a
//! reactivation burst, or a prewarm target this pass did not advance) also
//! catches its existing particles up first, so freshly born particles are
//! never moved by a stale delta.
//! Changing `simulation_space` through `set_emitter` or `sync` rebases
//! tracking at the emitter's current world transform without moving existing
//! particles. Local particles follow their emitter across an
//! inactive/reactivate gap when the emitter state has been retained.
//! Emitters removed while live particles remain stop following (their
//! particles keep integrating in world space). If the previous transform is
//! singular (zero scale) and has no inverse, only its origin translation is
//! followed for that step; non-finite deltas are dropped.

use super::*;

/// Unity-style simulation space for one emitter.
///
/// `World` is the default and preserves the legacy behavior byte-for-byte.
/// `Local` makes spawned particles follow the emitter node's transform after
/// birth; see the `simulation_space` module documentation for the exact
/// per-step transform, spawn-frame and world-stage interactions.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleSimulationSpace3D {
    /// Legacy world-space simulation: particles stay at their world positions.
    #[default]
    World,
    /// Particles are simulated in and follow the emitter node's local frame.
    Local,
}

/// Serde skip predicate: `World` is the legacy default and is not serialized.
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
pub(super) fn is_world(space: &ParticleSimulationSpace3D) -> bool {
    *space == ParticleSimulationSpace3D::World
}

/// World-transform delta that maps the previous emitter frame to the current
/// one, or `None` when the transform did not change.
///
/// The delta is `current * previous⁻¹`, which keeps every particle's
/// emitter-local coordinate unchanged across translation, rotation and scale.
/// A singular previous transform has no inverse; only the origin translation
/// is followed in that case. Non-finite deltas are dropped.
pub(super) fn follow_delta(previous: Mat4, current: Mat4) -> Option<Mat4> {
    if previous == current {
        return None;
    }
    if let Some(inverse) = previous.try_inverse() {
        let delta = current * inverse;
        if delta.is_finite() {
            return Some(delta);
        }
    }
    let translation = current.w_axis.truncate() - previous.w_axis.truncate();
    (translation.is_finite() && translation != Vec3::ZERO)
        .then(|| Mat4::from_translation(translation))
}

/// Applies a follow `delta` to a live particle's world position and velocity.
///
/// Returns `false` and leaves the particle unchanged when either result is not
/// finite, keeping a degenerate transform from poisoning the whole system.
pub(super) fn apply_follow_delta(particle: &mut Particle3D, delta: Mat4) -> bool {
    let position = delta.transform_point3(Vec3::from_array(particle.position));
    let velocity = delta.transform_vector3(Vec3::from_array(particle.velocity));
    if !position.is_finite() || !velocity.is_finite() {
        return false;
    }
    particle.position = position.to_array();
    particle.velocity = velocity.to_array();
    true
}

impl ParticleSystem {
    /// Follows one local emitter up to `world` immediately before a `burst`.
    ///
    /// `burst()` can run between ticks after the scene transform changed. It
    /// catches the emitter's existing local particles (and their trail history)
    /// up to the burst's world transform and makes that transform the new
    /// tracked frame, so the next `step` neither skips nor double-applies the
    /// pending delta. Only called for `Local` emitters.
    pub(super) fn follow_local_emitter_now(&mut self, emitter_index: usize, world: Mat4) {
        let emitter_id = self.emitters[emitter_index].id;
        let previous = self.emitters[emitter_index].local_world;
        self.emitters[emitter_index].local_world = world;
        self.emitters[emitter_index].world = world;
        let Some(delta) = follow_delta(previous, world) else {
            return;
        };
        let Self {
            particles,
            particle_emitters,
            particle_trails,
            ..
        } = self;
        for (index, particle) in particles.iter_mut().enumerate() {
            if particle_emitters.get(index).copied() != Some(emitter_id) {
                continue;
            }
            if apply_follow_delta(particle, delta)
                && let Some(trail) = particle_trails.get_mut(index).and_then(Option::as_mut)
            {
                trail.transform(delta);
            }
        }
    }
}
