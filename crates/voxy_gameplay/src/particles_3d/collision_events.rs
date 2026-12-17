//! Bounded world-collision contact event log.
//!
//! Every `WorldCollision` contact resolved by a stepping pass appends one
//! [`ParticleCollisionEvent3D`] to the owning [`ParticleSystem`]'s log. The log
//! is runtime-only (it contains a `NodeId` and is never serialized) and keeps
//! the latest [`MAX_COLLISION_EVENTS`] contacts, dropping the oldest first,
//! exactly like the trigger event log in `trigger`.
//!
//! Events are recorded in deterministic order: live particle index ascending,
//! then `WorldCollision` module index in authored order. A contact that kills
//! the particle (`kill = true`) and a contact whose `lifetime_loss` exhausts
//! the remaining lifetime both record an event before the particle is
//! removed; `killed` reports that contact-caused removal. Contacts are only
//! produced when a `WorldCollision` module actually resolves a hit, so
//! module-free and legacy emitters never append anything.
//!
//! `collision_events` returns the log, `drain_collision_events` returns and
//! empties it, and `clear_collision_events` empties it without touching any
//! particle state. `ParticleSystem::clear` resets the log with the rest of the
//! particle state. Prewarm passes use the same stepping path and therefore
//! record collisions too (except the scene-less `clear()` re-prewarm, where
//! world collision is skipped).

use super::world_collision::WorldCollisionEffect;
use super::*;

/// Maximum number of world-collision contact events retained by one [`ParticleSystem`].
pub const MAX_COLLISION_EVENTS: usize = 256;

/// One bounded `WorldCollision` contact recorded by a [`ParticleSystem`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleCollisionEvent3D {
    /// Scene node owning the colliding particle's emitter when the contact resolved.
    pub owner: NodeId,
    /// Runtime emitter id within the [`ParticleSystem`] (`ParticleSystem`-local).
    pub emitter: u32,
    /// Particle index in the live list when the contact resolved (the list is
    /// compacted at the end of the step, so indices are not stable across steps).
    pub particle: u32,
    /// Index of the `WorldCollision` module in the emitter's `modules` list.
    pub module: u32,
    /// World-space contact point on the collider face, before the `1e-4` contact
    /// skin push-out (`position = contact + normal * 1e-4`).
    pub position: [f32; 3],
    /// Outward world-space normal of the contacted collider face.
    pub normal: [f32; 3],
    /// Particle speed (`|velocity|`) immediately before this contact's response,
    /// in world units/second. For a `kill` contact this is the impact speed;
    /// for a bounce it is the pre-bounce speed, not the post-bounce speed.
    pub speed: f32,
    /// True for a non-kill contact: the bounce/dampen response path ran. False
    /// when `kill = true` removed the particle instead of bouncing. A
    /// `lifetime_loss` death still reports `bounced = true`, because the bounce
    /// response was applied before the loss ended the particle.
    pub bounced: bool,
    /// True when this contact removed the particle: either `kill = true` or
    /// `lifetime_loss` reduced its lifetime to at or below its age. Natural
    /// expiry unrelated to a contact is not reported as a collision kill.
    pub killed: bool,
}

/// Per-particle metadata and event sink for one `integrate_particle` call.
pub(super) struct CollisionEventStep<'a> {
    pub events: &'a mut Vec<ParticleCollisionEvent3D>,
    pub owner: NodeId,
    pub emitter: u32,
    pub particle: u32,
}

fn push_event(events: &mut Vec<ParticleCollisionEvent3D>, event: ParticleCollisionEvent3D) {
    if events.len() >= MAX_COLLISION_EVENTS {
        events.remove(0);
    }
    events.push(event);
}

/// Records one resolved contact for `step`'s particle and module index.
pub(super) fn record(
    step: &mut CollisionEventStep<'_>,
    module: u32,
    effect: &WorldCollisionEffect,
    killed: bool,
) {
    push_event(
        step.events,
        ParticleCollisionEvent3D {
            owner: step.owner,
            emitter: step.emitter,
            particle: step.particle,
            module,
            position: effect.contact_position,
            normal: effect.normal,
            speed: effect.speed,
            bounced: effect.bounced,
            killed,
        },
    );
}

impl ParticleSystem {
    /// Latest `WorldCollision` contacts recorded since the last drain, oldest first.
    ///
    /// At most `MAX_COLLISION_EVENTS` entries are retained; when a step records
    /// more contacts than the cap, the oldest entries are discarded so the most
    /// recent contacts survive. `clear` resets the log.
    #[must_use]
    pub fn collision_events(&self) -> &[ParticleCollisionEvent3D] {
        &self.collision_events
    }

    /// Empties the collision event log and returns its previous contents, oldest
    /// first. Particle state is unchanged, so an already recorded contact is not
    /// re-emitted.
    pub fn drain_collision_events(&mut self) -> Vec<ParticleCollisionEvent3D> {
        std::mem::take(&mut self.collision_events)
    }

    /// Drops the recorded collision event log without touching particle state.
    pub fn clear_collision_events(&mut self) {
        self.collision_events.clear();
    }
}
