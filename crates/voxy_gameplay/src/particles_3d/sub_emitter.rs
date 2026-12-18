//! Shared sub-emitter spawning for birth/death rules and `Trigger` actions.
//!
//! `ParticleSubEmitter3D` rules (birth/death) and `ParticleModule3D::Trigger`
//! `emit_on_enter` / `emit_on_exit` actions both resolve a unique active
//! target emitter by name and spawn children from that target's descriptor at
//! the parent particle's position through [`ParticleSystem::spawn_particles`].
//! This module owns target lookup, count/depth clamps and velocity inheritance
//! so both paths stay deterministic and equally bounded.

use super::helpers::SubEmitterEvent;
use super::trigger::TriggerEmitRequest;
use super::*;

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

impl ParticleSystem {
    /// Spawns children for `event` from the parent emitter's `sub_emitters`
    /// rules.
    ///
    /// Called for `Birth` during `spawn_particles` and for `Death` after the
    /// step's compaction. Children inherit `parent_velocity * inherit_velocity`
    /// and receive `parent_depth + 1`; rules fire only while
    /// `parent_depth < rule.max_depth`, so cycles terminate at
    /// [`ParticleSubEmitter3D::MAX_DEPTH`].
    pub(super) fn trigger_sub_emitters(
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
        let position = Vec3::from_array(parent.position);
        let velocity = Vec3::from_array(parent.velocity);
        for rule in rules {
            let fires = match event {
                SubEmitterEvent::Birth => rule.on_birth,
                SubEmitterEvent::Death => rule.on_death,
            };
            if !fires || parent_depth >= rule.max_depth {
                continue;
            }
            self.spawn_named_sub_emitter(
                &rule.target,
                position,
                velocity,
                parent_depth,
                rule.count,
                rule.inherit_velocity,
            );
        }
    }

    /// Resolves queued `Trigger` emit actions in their recorded order.
    ///
    /// Runs after the step's integration loop and compaction, before the
    /// death sub-emitter rules of the same step. Each request targets the
    /// unique active emitter named by the trigger; a request whose triggering
    /// depth has reached `max_depth` (or the hard
    /// [`ParticleSubEmitter3D::MAX_DEPTH`]) spawns nothing. The system
    /// `capacity` bounds the total number of children.
    pub(super) fn process_trigger_emits(&mut self, requests: Vec<TriggerEmitRequest>) {
        for request in requests {
            if request.depth >= request.max_depth
                || request.depth >= ParticleSubEmitter3D::MAX_DEPTH
            {
                continue;
            }
            self.spawn_named_sub_emitter(
                &request.target,
                request.position,
                request.velocity,
                request.depth,
                request.count,
                request.inherit_velocity,
            );
        }
    }

    /// Spawns `count` children (clamped to [`ParticleSubEmitter3D::MAX_COUNT`])
    /// from the unique active emitter named `target_name`.
    ///
    /// Children spawn at `position` (not at the target emitter's origin), get
    /// recursion depth `parent_depth + 1` and inherit
    /// `parent_velocity * inherit_velocity`. A missing or inactive target
    /// spawns nothing; the target's `enabled` flag is ignored for triggered
    /// emission, matching `ParticleSubEmitter3D`.
    fn spawn_named_sub_emitter(
        &mut self,
        target_name: &str,
        position: Vec3,
        parent_velocity: Vec3,
        parent_depth: u32,
        count: u32,
        inherit_velocity: f32,
    ) {
        let Some(target) = self
            .emitters
            .iter()
            .find(|state| state.active && state.emitter.name.as_deref() == Some(target_name))
        else {
            return;
        };
        let target_id = target.id;
        let target_emitter = target.emitter.clone();
        let inherited = parent_velocity * inherit_velocity;
        self.spawn_particles(
            position,
            target_id,
            &target_emitter,
            count.min(ParticleSubEmitter3D::MAX_COUNT) as usize,
            parent_depth + 1,
            inherited,
        );
    }
}
