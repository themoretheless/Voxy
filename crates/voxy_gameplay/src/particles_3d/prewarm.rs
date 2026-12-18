//! Unity-style prewarm for finite-duration emitters.
//!
//! [`ParticleEmitter3D::prewarm`] makes an emitter's first activation (`build`,
//! `spawn`, `sync` admission or reactivation, and `clear`) run a bounded
//! pre-simulation pass that advances its lifecycle clock by one full cycle
//! (`start_delay + duration` seconds of simulation time) before normal ticking
//! resumes. The pass reuses the normal step path at the fixed
//! [`ParticleEmitter3D::PREWARM_STEP_SECONDS`] simulation step (with a short
//! final step so the clock lands exactly on the cycle boundary), so emission
//! windows, start delays, looping, timed bursts, sub-emitters, modules, curves,
//! trails and the legacy RNG stream behave exactly as during normal stepping.
//!
//! Only the prewarmed emitter's clock, accumulators and particles are advanced
//! (plus sub-emitter children spawned during the pass); other live emitters and
//! their particles are untouched. `prewarm` requires a finite non-zero
//! `duration` with `start_delay + duration <= MAX_PREWARM_SECONDS`, which
//! [`ParticleEmitter3D::valid`] enforces; the pass therefore runs at most
//! [`ParticleEmitter3D::MAX_PREWARM_STEPS`] fixed steps and never allocates
//! beyond the system's particle `capacity`.
//!
//! `WorldCollision` needs a scene snapshot. Build, sync and spawn pass their
//! scene through to every prewarm substep; `clear()` has no scene, so a
//! prewarm pass re-armed by `clear()` skips world-collision probes (the next
//! normal `step` uses the scene again). Trigger containment and events work
//! identically in every prewarm pass because they need no scene snapshot.
//! `ExternalForces` has the same scene requirement: every prewarm pass with a
//! scene samples the active external-force volumes exactly like a normal step,
//! while the scene-less `clear()` re-prewarm skips the stage. `LifetimeBy`
//! `EmitterSpeed` runs through the normal spawn path, so prewarm-spawned
//! particles use the `speed = 0` end of the mapping: prewarm holds the emitter
//! at its current transform and measures zero emitter speed for the whole
//! pass.
//!
//! Prewarm runs once per activation. A plain `sync` of an already-active
//! emitter and `set_emitter` never re-run it. `clear`, a deactivate/reactivate
//! `sync` and remove + re-add re-arm it. Particles that are still live when an
//! emitter reactivates belong to that emitter and are therefore aged along with
//! its new prewarm pass; `clear` drops them first. Prewarm runs during
//! activation even while the system is paused (like the activation
//! `initial_burst`), because it is part of constructing the active state rather
//! than a later tick. An emitter with `simulation_speed == 0.0` skips prewarm:
//! no simulation time may advance for a frozen emitter. `simulation_speed` does
//! not change the amount of simulated time prewarm covers; prewarm always
//! advances the full cycle in simulation time, and the speed only controls how
//! quickly subsequent ticks traverse that timeline.

use super::*;

/// Simulation-time deltas of one full prewarm pass for `emitter`: fixed
/// `PREWARM_STEP_SECONDS` steps plus one short final step so the pass lands on
/// the end of the cycle instead of overshooting into the next looping cycle.
pub(super) fn prewarm_step_dts(emitter: &ParticleEmitter3D) -> Vec<f32> {
    let span = f64::from(emitter.start_delay) + f64::from(emitter.duration);
    let total_steps = ((span / f64::from(ParticleEmitter3D::PREWARM_STEP_SECONDS)).ceil() as u32)
        .min(ParticleEmitter3D::MAX_PREWARM_STEPS);
    let mut dts = Vec::with_capacity(total_steps as usize);
    let mut elapsed = 0.0_f64;
    for step_index in 0..total_steps {
        let is_last = step_index + 1 == total_steps;
        let mut dt = if is_last {
            (span - elapsed).max(0.0) as f32
        } else {
            ParticleEmitter3D::PREWARM_STEP_SECONDS
        };
        if is_last && dt > 0.0 && f64::from(dt) < span - elapsed {
            // Round the short final step up, never down, so the clock covers
            // the whole window (and inclusive boundary bursts) exactly.
            dt = dt.next_up();
        }
        if dt > 0.0 {
            elapsed += f64::from(dt);
            dts.push(dt);
        }
    }
    dts
}

impl ParticleSystem {
    /// Runs the prewarm pass for each given emitter id, in order.
    pub(super) fn prewarm_activated(
        &mut self,
        ids: &[u32],
        scene: Option<&SceneGraph>,
    ) -> Result<(), GameplayError> {
        for id in ids {
            self.prewarm_emitter(*id, scene)?;
        }
        Ok(())
    }

    fn prewarm_emitter(
        &mut self,
        id: u32,
        scene: Option<&SceneGraph>,
    ) -> Result<(), GameplayError> {
        let Some(index) = self
            .emitters
            .iter()
            .position(|state| state.id == id && state.active)
        else {
            return Ok(());
        };
        // A runtime pause/stop override suppresses activation prewarm; the
        // legacy authored-disabled emitter (no override) still runs its
        // clock-only pass exactly as before.
        if self.emitters[index].playback_blocks_activation() {
            return Ok(());
        }
        let emitter = &self.emitters[index].emitter;
        if !emitter.prewarm || emitter.simulation_speed <= 0.0 {
            return Ok(());
        }
        // `valid()` bounds the span to MAX_PREWARM_SECONDS, so this is at most
        // MAX_PREWARM_STEPS deltas; the cap is defensive only.
        let dts = prewarm_step_dts(emitter);
        // The emitter is held at its current world transform for the whole
        // pass: moving while paused or before a reactivation must not bank
        // `rate_over_distance` or leak an inherited emitter velocity into the
        // prewarmed particles.
        let origin = self.emitters[index].world.w_axis.truncate();
        self.emitters[index].last_origin = origin;
        self.emitters[index].velocity = Vec3::ZERO;
        for dt in dts {
            self.advance(dt, Some(id), scene)?;
        }
        Ok(())
    }
}
