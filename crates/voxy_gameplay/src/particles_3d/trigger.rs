//! Bounded particle trigger volumes: enter/exit detection and an event log.
//!
//! A [`ParticleModule3D::Trigger`] shape is evaluated in the owning emitter's
//! local space (`inverse * world_position - offset`) after position
//! integration, the legacy `Collider` modules and the `WorldCollision` stage.
//! Containment uses the same shape distance as the `Collider` module
//! (`boundary_sample(shape, local).distance < 1`; the boundary itself counts as
//! outside).
//!
//! Every live particle carries a `u32` bitmask of the trigger volumes it was
//! inside at the last sample (bit `i` is the `Trigger` module at index `i` in
//! its emitter's `modules` list). A particle spawned inside a volume starts
//! with that bit set and does not log `Enter` for its birth; it logs `Exit`
//! when its sampled position leaves. A particle spawned outside logs `Enter`
//! on the first sample inside. A transition is logged at most once per
//! crossing: staying inside (or outside) logs nothing.
//!
//! Sampling happens once per step at the post-integration position. A particle
//! that crosses the whole volume inside one step without ending inside logs no
//! event (no swept trigger test in this first step), and an expired, killed or
//! cleared particle logs no synthetic `Exit`. `set_emitter` and `sync` re-baseline
//! the containment bits when the module list changes (from the particle's
//! current position, without logging), so editing a trigger's shape does not
//! fabricate a crossing on the next step. A moving emitter's volume does sweep
//! over stationary particles and logs the transition.
//!
//! Transitions append to the owning [`ParticleSystem`]'s bounded event log
//! (`MAX_TRIGGER_EVENTS` entries, oldest dropped first). `trigger_events`
//! returns the log, `drain_trigger_events` returns and empties it, and
//! `clear_trigger_events` empties it without advancing anything. `clear()`
//! resets the log and all containment bits with the rest of the particle state.
//! Events are ordered by particle index, then by module index in authored
//! order; a `kill_on_enter` / `kill_on_exit` event is logged with `killed = true`
//! before the particle is marked dead, and later trigger modules do not run
//! for that particle in the same step.
//!
//! Prewarm passes and initial bursts use the same sampling path, so a
//! prewarmed system can already hold events before its first `step`. That
//! includes the scene-less `clear()` re-prewarm: trigger sampling needs no
//! scene snapshot (`WorldCollision` is the only stage it skips).
//!
//! `emit_on_enter` / `emit_on_exit` add an optional sub-emitter action to a
//! transition. The named target is a unique active emitter (validated like a
//! `ParticleSubEmitter3D` target). Each matching transition queues one
//! [`TriggerEmitRequest`] carrying the sampled world position, the particle
//! velocity at the sample and the triggering particle's recursion depth. The
//! requests are resolved in particle-index then module-index order after the
//! step's integration loop and compaction; children use the target emitter's
//! descriptor, spawn at the triggering particle's position, inherit
//! `velocity * emit_inherit_velocity`, receive `depth + 1` and are bounded by
//! `emit_max_depth`, `ParticleSubEmitter3D::MAX_DEPTH` and the system
//! capacity. They are first integrated on the next step. A transition always
//! logs its event before queueing the emit action, and killing the particle
//! does not suppress that emit action.

use super::helpers::shape_contains;
use super::*;

/// Maximum number of trigger events retained by one [`ParticleSystem`].
pub const MAX_TRIGGER_EVENTS: usize = 256;

/// What a trigger transition did: the particle entered or left a volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleTriggerKind3D {
    /// The particle's sampled position moved from outside to inside.
    Enter,
    /// The particle's sampled position moved from inside to outside.
    Exit,
}

/// One bounded trigger transition recorded by a [`ParticleSystem`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleTriggerEvent3D {
    /// Scene node owning the emitting particle's emitter when the event fired.
    pub owner: NodeId,
    /// Runtime emitter id within the [`ParticleSystem`] (`ParticleSystem`-local).
    pub emitter: u32,
    /// Particle index in the live list when the event was sampled (the list is
    /// compacted at the end of the step, so indices are not stable across steps).
    pub particle: u32,
    /// Index of the `Trigger` module in the emitter's `modules` list.
    pub module: u32,
    /// Enter or Exit.
    pub kind: ParticleTriggerKind3D,
    /// World-space particle position at the post-integration sample.
    pub position: [f32; 3],
    /// Whether this event's action killed the particle (`kill_on_enter` /
    /// `kill_on_exit`); a killed particle is removed at the end of the step.
    pub killed: bool,
}

/// One queued `Trigger` sub-emitter action, resolved after the integration loop.
///
/// See the module documentation for ordering, bounds and inheritance.
pub(super) struct TriggerEmitRequest {
    /// Unique `name` of the active target emitter whose descriptor spawns children.
    pub target: String,
    /// World-space particle position at the sampled transition.
    pub position: Vec3,
    /// World-space particle velocity at the sampled transition.
    pub velocity: Vec3,
    /// Recursion depth of the triggering particle (children receive `depth + 1`).
    pub depth: u32,
    /// Children spawned per triggering particle.
    pub count: u32,
    /// Children may be emitted while the triggering depth is below this value.
    pub max_depth: u32,
    /// Fraction of the triggering particle's velocity added to each child.
    pub inherit_velocity: f32,
}

/// Per-particle, per-module trigger containment state and event sink for one
/// `integrate_particle` call. `state` is the live particle's bitmask.
pub(super) struct TriggerStep<'a> {
    pub state: &'a mut u32,
    pub events: &'a mut Vec<ParticleTriggerEvent3D>,
    pub emits: &'a mut Vec<TriggerEmitRequest>,
    pub emitter_id: u32,
    pub owner: NodeId,
    pub particle: u32,
    /// Recursion depth of the triggering particle.
    pub depth: u32,
}

/// Whether `position` is inside `shape` in emitter-local space around `offset`.
/// The boundary counts as outside, matching the `Collider` module's definition.
pub(super) fn contains(
    shape: &ParticleFieldShape3D,
    offset: [f32; 3],
    inverse: Mat4,
    position: Vec3,
) -> bool {
    let local = inverse.transform_point3(position) - Vec3::from_array(offset);
    shape_contains(shape, local)
}

/// Containment bitmask for `modules` at `position` (bit `i` = `Trigger` module
/// `i` contains the position). Non-trigger modules always leave their bit clear.
pub(super) fn inside_mask(modules: &[ParticleModule3D], inverse: Mat4, position: Vec3) -> u32 {
    if !inverse.is_finite() {
        return 0;
    }
    let mut mask = 0_u32;
    for (index, module) in modules.iter().enumerate() {
        if let ParticleModule3D::Trigger { shape, offset, .. } = module
            && contains(shape, *offset, inverse, position)
        {
            mask |= 1_u32 << index;
        }
    }
    mask
}

/// Spawn-time containment mask for one particle at `position` (see
/// [`inside_mask`]); a small `[f32; 3]` wrapper for the spawn loop.
pub(super) fn spawn_mask(modules: &[ParticleModule3D], inverse: Mat4, position: [f32; 3]) -> u32 {
    inside_mask(modules, inverse, Vec3::from_array(position))
}

fn push_event(events: &mut Vec<ParticleTriggerEvent3D>, event: ParticleTriggerEvent3D) {
    if events.len() >= MAX_TRIGGER_EVENTS {
        events.remove(0);
    }
    events.push(event);
}

/// Applies every `Trigger` module of `modules` to one particle at `position`.
///
/// Updates the particle's containment bitmask, logs each Enter/Exit transition
/// and returns `true` when the event's `kill_on_enter` / `kill_on_exit` action
/// ended the particle (the caller marks it dead).
pub(super) fn apply(
    step: &mut TriggerStep<'_>,
    modules: &[ParticleModule3D],
    inverse: Mat4,
    position: Vec3,
    velocity: Vec3,
) -> bool {
    let mut killed = false;
    for (index, module) in modules.iter().enumerate() {
        let ParticleModule3D::Trigger {
            shape,
            offset,
            kill_on_enter,
            kill_on_exit,
            emit_on_enter,
            emit_on_exit,
            emit_count,
            emit_max_depth,
            emit_inherit_velocity,
        } = module
        else {
            continue;
        };
        let now_inside = contains(shape, *offset, inverse, position);
        let bit = 1_u32 << index;
        let was_inside = (*step.state & bit) != 0;
        let kind = match (was_inside, now_inside) {
            (false, true) => ParticleTriggerKind3D::Enter,
            (true, false) => ParticleTriggerKind3D::Exit,
            _ => continue,
        };
        if now_inside {
            *step.state |= bit;
        } else {
            *step.state &= !bit;
        }
        let killed_now = match kind {
            ParticleTriggerKind3D::Enter => *kill_on_enter,
            ParticleTriggerKind3D::Exit => *kill_on_exit,
        };
        let emit_target = match kind {
            ParticleTriggerKind3D::Enter => emit_on_enter.as_deref(),
            ParticleTriggerKind3D::Exit => emit_on_exit.as_deref(),
        };
        push_event(
            step.events,
            ParticleTriggerEvent3D {
                owner: step.owner,
                emitter: step.emitter_id,
                particle: step.particle,
                module: index as u32,
                kind,
                position: position.to_array(),
                killed: killed_now,
            },
        );
        if let Some(target) = emit_target
            && step.depth < *emit_max_depth
            && step.depth < ParticleSubEmitter3D::MAX_DEPTH
        {
            step.emits.push(TriggerEmitRequest {
                target: target.to_owned(),
                position,
                velocity,
                depth: step.depth,
                count: *emit_count,
                max_depth: *emit_max_depth,
                inherit_velocity: *emit_inherit_velocity,
            });
        }
        if killed_now {
            killed = true;
            break;
        }
    }
    killed
}

impl ParticleSystem {
    /// Latest trigger transitions recorded since the last drain, oldest first.
    ///
    /// At most `MAX_TRIGGER_EVENTS` entries are retained; when a step records
    /// more transitions than the cap, the oldest entries are discarded so the
    /// most recent transitions survive. `clear` resets the log.
    #[must_use]
    pub fn trigger_events(&self) -> &[ParticleTriggerEvent3D] {
        &self.trigger_events
    }

    /// Empties the trigger event log and returns its previous contents, oldest
    /// first. Particle containment state is unchanged, so an event already
    /// recorded is not re-emitted.
    pub fn drain_trigger_events(&mut self) -> Vec<ParticleTriggerEvent3D> {
        std::mem::take(&mut self.trigger_events)
    }

    /// Drops the recorded trigger events without touching particle state.
    pub fn clear_trigger_events(&mut self) {
        self.trigger_events.clear();
    }

    /// Re-baselines the trigger containment bits of every live particle owned
    /// by `emitter_id` from its current position, without logging transitions.
    /// Called when an emitter's module list changes so a re-authored trigger
    /// shape does not fabricate a crossing on the next step.
    pub(super) fn reset_trigger_states(&mut self, emitter_id: u32) {
        let Some(state) = self.emitters.iter().find(|state| state.id == emitter_id) else {
            return;
        };
        let inverse = state.world.inverse();
        let modules = state.emitter.modules.clone();
        for index in 0..self.particles.len() {
            if self.particle_emitters[index] == emitter_id {
                self.particle_triggers[index] = inside_mask(
                    &modules,
                    inverse,
                    Vec3::from_array(self.particles[index].position),
                );
            }
        }
    }
}
