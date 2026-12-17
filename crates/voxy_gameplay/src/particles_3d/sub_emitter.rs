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
