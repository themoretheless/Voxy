//! Unity-style Custom Data: four constant per-particle channels.
//!
//! A [`ParticleModule3D::CustomData`] module assigns four `[f32; 4]` vectors to
//! each particle spawned by its emitter. The payload is resolved **at spawn**
//! and then stays constant for that particle's lifetime: it is not rewritten by
//! simulation steps, over-lifetime curves, speed modules, trails, `Local`
//! simulation-space follow deltas or `Trigger` containment sampling. When an
//! emitter carries several `CustomData` modules the **last** one in authored
//! order wins; modules do not add or compose (Unity has one Custom Data module
//! per system). If the emitter has no `CustomData` module at spawn, the
//! particle has no payload.
//!
//! # Runtime storage and queries
//!
//! The payload is deliberately not part of the public [`Particle3D`] layout.
//! [`ParticleSystem`] keeps an `Option<[[f32; 4]; 4]>` slot per live particle
//! parallel to `particles` (see [`ParticleSystem::custom_data`]): a slot is
//! appended with its particle, moved by every compaction (step expiry,
//! `stop(..., clear = true)` / `clear_emitter`), and cleared by
//! `ParticleSystem::clear`. Prewarm, sub-emitter and trigger-emitted children
//! go through the normal spawn path and therefore receive their own emitter's
//! spawn-time payload. `Local` simulation-space follow deltas only move
//! position/velocity/trails, so the payload follows the particle index
//! unchanged; trails and triggers never read or mutate it.
//!
//! [`ParticleSystem::particle_custom_data`] returns `None` when the index is
//! out of range **or** the particle was spawned without a `CustomData` module;
//! a present payload is the four channels `[vector0, vector1, vector2,
//! vector3]`, constant and finite within `±1_000_000`
//! ([`ParticleModule3D::MAX_CUSTOM_DATA_COMPONENT`]). The serde default for
//! every channel is `[1.0; 4]`.
//!
//! # Explicit emission override
//!
//! [`ParticleEmitParams3D::custom_data`] optionally supplies an explicit
//! payload for [`ParticleSystem::emit`]. `Some(data)` overrides the emitter's
//! spawn-time module payload (and works when the emitter has no `CustomData`
//! module at all); `None` uses the emitter's last-authored `CustomData` module
//! exactly like a normal spawn. Explicit data has the same finite `±1_000_000`
//! bounds as authored data.
//!
//! Existing particles keep their spawn-time payload across `set_emitter` /
//! `sync` edits of the module list; only particles spawned afterwards see the
//! new module. `set_emitter` does not rewrite a live particle's channels.
//!
//! # Legacy compatibility
//!
//! Module-free emitters behave bit-for-bit as before: no RNG draw is added and
//! [`Particle3D`] is unchanged. [`ParticleSystem::custom_data`] holds `None`
//! for every particle spawned without a module.

use super::*;

/// Four `[f32; 4]` custom-data channels attached to one live particle:
/// `[vector0, vector1, vector2, vector3]` (see [`ParticleModule3D::CustomData`]).
pub type ParticleCustomData3D = [[f32; 4]; 4];

/// Spawn-time CustomData payload for `emitter`: the last authored
/// `CustomData` module wins; `None` when the emitter has no such module.
pub(super) fn spawn_custom_data(emitter: &ParticleEmitter3D) -> Option<ParticleCustomData3D> {
    emitter
        .modules
        .iter()
        .rev()
        .find_map(|module| match module {
            ParticleModule3D::CustomData {
                vector0,
                vector1,
                vector2,
                vector3,
            } => Some([*vector0, *vector1, *vector2, *vector3]),
            _ => None,
        })
}

/// Whether `data` satisfies the authored `CustomData` bounds (finite
/// components bounded to `±ParticleModule3D::MAX_CUSTOM_DATA_COMPONENT`).
pub(super) fn valid_custom_data(data: &ParticleCustomData3D) -> bool {
    data.iter().all(|channel| {
        channel.iter().all(|value| {
            value.is_finite() && value.abs() <= ParticleModule3D::MAX_CUSTOM_DATA_COMPONENT
        })
    })
}

impl ParticleSystem {
    /// Custom-data payload of the live particle at `index`, or `None` when the
    /// index is out of range or the particle was spawned without a
    /// `CustomData` module.
    ///
    /// The four channels are constant for the particle's lifetime and follow
    /// its index through compaction. See the `custom_data` module documentation
    /// for the spawn, override and storage semantics.
    #[must_use]
    pub fn particle_custom_data(&self, index: usize) -> Option<&ParticleCustomData3D> {
        self.particle_custom_data.get(index)?.as_ref()
    }

    /// Custom-data slots for all live particles, parallel to
    /// [`Self::particles`]: `None` for particles spawned without a `CustomData`
    /// module, otherwise the four spawn-time channels.
    #[must_use]
    pub fn custom_data(&self) -> &[Option<ParticleCustomData3D>] {
        &self.particle_custom_data
    }
}
