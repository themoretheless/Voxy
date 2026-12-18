//! Runtime playback control for 3D particle emitters.
//!
//! [`ParticlePlayState`] is a runtime-only, per-emitter state. It is distinct
//! from the authored [`ParticleEmitter3D::enabled`] flag and from the
//! system-wide [`ParticleSystem::set_paused`] toggle:
//!
//! * [`ParticlePlayState::Playing`] is the legacy simulation: the lifecycle
//!   clock advances, authored continuous/timed emission runs and the emitter's
//!   live particles integrate and age.
//! * [`ParticlePlayState::Paused`] freezes this emitter only. Its lifecycle
//!   clock, emission accumulators, particles, trail histories and per-particle
//!   trigger/collision sampling do not change while paused; every other emitter
//!   keeps ticking. [`ParticleSystem::play`] resumes from the frozen state
//!   without restarting the lifecycle or re-running prewarm. Movement of the
//!   emitter node during the pause is handled exactly like the system-wide
//!   pause: the accumulated transform delta is applied on the first resumed
//!   step (Local simulation space) and counts as emitter movement for
//!   `rate_over_distance` / `InheritVelocity`.
//! * [`ParticlePlayState::Stopped`] stops continuous and timed emission
//!   (`rate`, `rate_over_distance`, `bursts`, prewarm). The lifecycle clock and
//!   emission accumulators are reset to zero. Existing particles, trails and
//!   event sampling continue to advance exactly as they do for an
//!   authored-disabled emitter, so `stop(owner, false)` lets live particles
//!   live out their lifetime. `stop(owner, true)` / [`ParticleSystem::clear_emitter`]
//!   additionally drop this emitter's particles, trail histories and its entries
//!   in the trigger/collision event logs.
//!
//! # Defaults and authored `enabled`
//!
//! After `build`, `spawn` and `sync` admission an active emitter with
//! `enabled == true` is [`ParticlePlayState::Playing`] and one with
//! `enabled == false` is [`ParticlePlayState::Stopped`]. `enabled == false`
//! always reports `Stopped` ("authored disabled = stopped"), regardless of any
//! runtime override; while disabled the legacy authored behavior is unchanged:
//! the lifecycle clock keeps running, continuous/timed emission is gated off
//! and existing particles keep simulating. A runtime pause/stop override is
//! retained while the emitter is disabled and takes effect again when the
//! emitter is authored-enabled. `play` on an authored-disabled emitter is a
//! no-op (it still returns `Ok(true)` because the owner exists).
//!
//! Runtime control is stored as an override (`None` follows the authored
//! `enabled` flag; `Some(Paused)` / `Some(Stopped)` are explicit). It persists
//! across an unchanged `sync`, across `set_emitter` and across `set_enabled`.
//! An unchanged `sync` never resets the lifecycle clock or replays prewarm.
//! `ParticleSystem::clear()` is the global hard reset: it drops every particle,
//! trail and event, resets every emission clock and discards all runtime
//! playback overrides back to the authored defaults (then re-runs legacy
//! prewarm for active prewarm emitters).
//!
//! Activation is the legacy Unity `playOnAwake` behavior: `build` and the
//! admission/reactivation paths of `sync` start authored-enabled emitters
//! `Playing` immediately (and deliver `initial_burst` / prewarm as before); an
//! authored-disabled emitter starts `Stopped`. There is no separate
//! play-on-awake flag to set.
//!
//! A runtime `Paused`/`Stopped` override also suppresses the activation-only
//! `initial_burst` and prewarm pass when a deactivated tracked emitter is
//! reactivated by `sync`; a default (`Playing`) emitter keeps the legacy
//! activation behavior. Newly admitted and authored-disabled emitters keep the
//! legacy activation burst/prewarm pass (`initial_burst` is triggered emission,
//! not continuous emission).
//!
//! # Transitions
//!
//! | state | `play` | `pause` | `stop(_, false)` | `stop(_, true)` / `clear_emitter` |
//! |---|---|---|---|---|
//! | `Playing` | no-op | `Paused` | `Stopped` | `Stopped`, clears |
//! | `Paused` | `Playing` (resume) | no-op | `Stopped` | `Stopped`, clears |
//! | `Stopped` | restart clock, `Playing`, re-run prewarm | no-op | `Stopped` | `Stopped`, clears |
//!
//! `play` from `Stopped` restarts the emission lifecycle at age zero:
//! `start_delay` and the `duration`/`looping` window begin again and, when
//! `prewarm` is enabled and `simulation_speed > 0`, the full prewarm pass runs
//! again exactly like a fresh activation. Because `play` has no scene
//! argument, that prewarm pass uses the emitter's last observed world
//! transform and is scene-less like the `clear()` re-prewarm (it skips
//! `WorldCollision` / `ExternalForces` for the pass; the next `step` uses the
//! scene again). `play` from `Stopped` does **not** replay `initial_burst`:
//! that is an activation-only burst (call `burst`/`emit` for an explicit
//! burst). `play` from `Paused` resumes the clock and particle simulation
//! without resetting the lifecycle or re-running prewarm. `play` from
//! `Playing` is a no-op. `pause` from `Stopped` is a no-op (use `play`, then
//! `pause`).
//!
//! `stop(owner, clear)` and `clear_emitter(owner)` reset this emitter's
//! lifecycle clock and emission accumulators to zero, so a later `play` starts
//! a fresh lifecycle. With `clear == true` they also remove the emitter's live
//! particles, trail histories and its trigger/collision events; other
//! emitters' particles and events are untouched. `clear_emitter(owner)` is the
//! convenience alias for `stop(owner, true)`.
//!
//! # Scope of the queries and controls
//!
//! All playback methods address **active** emitters (the emitters currently
//! present in the scene). Unknown owners, inactive nodes and removed emitters
//! return `None` / `false` from getters and `Ok(false)` from mutators. A
//! deactivated emitter whose particles are still alive is kept internal: its
//! runtime override survives and is restored if `sync` reactivates the same
//! owner; the entry (and therefore the override) is dropped once it is
//! inactive and owns no live particles (the next `sync` prunes it).
//! `ParticleSystem::remove` drops the active state immediately.
//!
//! The system-wide [`ParticleSystem::set_paused`] toggle still freezes every
//! emitter (and every prewarm/activation pass keeps its legacy behavior). A
//! per-emitter `Paused`/`Stopped` override is preserved while the system is
//! globally paused.
//!
//! # `simulation_speed == 0` and prewarm
//!
//! A `simulation_speed` of zero already freezes an emitter's simulation time:
//! no continuous or timed emission and no particle aging, while immediate
//! `initial_burst` / `burst` / `emit` spawns still happen at age zero. The
//! playback state is orthogonal and stays observable (`play`/`pause`/`stop`
//! and the getters still transition). `play` from `Stopped` resets the clock
//! but skips the prewarm pass when `simulation_speed == 0` (prewarm never
//! advances a frozen emitter); `prewarm` remains armed for the next fresh
//! activation. `pause` on such an emitter still freezes its particles
//! completely (including `Local` follow and trails) until `play`.

use super::*;

/// Runtime playback state of one 3D particle emitter.
///
/// The state is runtime-only and separate from the authored
/// [`ParticleEmitter3D::enabled`] flag; see the `playback` module
/// documentation for the full transition table and its interaction with
/// `enabled`, `sync`, `set_emitter`, prewarm and `simulation_speed`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticlePlayState {
    /// Normal legacy simulation: emission and particle integration advance.
    #[default]
    Playing,
    /// Emission, lifecycle clock and this emitter's particles are frozen.
    Paused,
    /// Continuous/timed emission is off and the lifecycle clock is reset;
    /// existing particles and trails continue to advance.
    Stopped,
}

impl ParticlePlayState {
    /// Whether this is [`Self::Playing`].
    #[must_use]
    pub fn is_playing(self) -> bool {
        self == Self::Playing
    }

    /// Whether this is [`Self::Paused`].
    #[must_use]
    pub fn is_paused(self) -> bool {
        self == Self::Paused
    }

    /// Whether this is [`Self::Stopped`].
    #[must_use]
    pub fn is_stopped(self) -> bool {
        self == Self::Stopped
    }
}

impl EmitterState {
    /// The effective public playback state: authored `enabled == false` always
    /// reports `Stopped`; otherwise the runtime override (or `Playing`).
    pub(super) fn effective_play_state(&self) -> ParticlePlayState {
        if !self.emitter.enabled {
            ParticlePlayState::Stopped
        } else {
            self.runtime_play_state
                .unwrap_or(ParticlePlayState::Playing)
        }
    }

    /// Whether this emitter's particles and lifecycle clock are frozen by a
    /// runtime pause. An authored-disabled emitter keeps its legacy disabled
    /// behavior even when a pause override is retained for later re-enabling.
    pub(super) fn playback_paused(&self) -> bool {
        self.emitter.enabled && self.runtime_play_state == Some(ParticlePlayState::Paused)
    }

    /// Whether a runtime `stop` (not authored `enabled`) gates emission.
    pub(super) fn playback_stopped(&self) -> bool {
        self.runtime_play_state == Some(ParticlePlayState::Stopped)
    }

    /// A runtime pause/stop override suppresses activation-only effects
    /// (`initial_burst`, prewarm) when a tracked emitter re-enters the scene.
    pub(super) fn playback_blocks_activation(&self) -> bool {
        matches!(
            self.runtime_play_state,
            Some(ParticlePlayState::Paused | ParticlePlayState::Stopped)
        )
    }
}

impl ParticleSystem {
    fn active_emitter_index(&self, owner: NodeId) -> Option<usize> {
        self.emitters
            .iter()
            .position(|state| state.owner == owner && state.active)
    }

    /// Runtime playback state of the active emitter owned by `owner`.
    ///
    /// Returns `None` for an unknown owner, a node without an active emitter
    /// and a removed/deactivated emitter (its state may be retained internally
    /// while its particles live, but it is no longer an addressable emitter).
    #[must_use]
    pub fn emitter_play_state(&self, owner: NodeId) -> Option<ParticlePlayState> {
        self.active_emitter_index(owner)
            .map(|index| self.emitters[index].effective_play_state())
    }

    /// Whether the active emitter owned by `owner` is [`ParticlePlayState::Playing`].
    /// Unknown/inactive owners return `false`.
    #[must_use]
    pub fn is_emitter_playing(&self, owner: NodeId) -> bool {
        self.emitter_play_state(owner) == Some(ParticlePlayState::Playing)
    }

    /// Whether the active emitter owned by `owner` is [`ParticlePlayState::Paused`].
    /// Unknown/inactive owners return `false`.
    #[must_use]
    pub fn is_emitter_paused(&self, owner: NodeId) -> bool {
        self.emitter_play_state(owner) == Some(ParticlePlayState::Paused)
    }

    /// Whether the active emitter owned by `owner` is [`ParticlePlayState::Stopped`].
    /// Authored-disabled emitters are `Stopped`; unknown/inactive owners return
    /// `false`.
    #[must_use]
    pub fn is_emitter_stopped(&self, owner: NodeId) -> bool {
        self.emitter_play_state(owner) == Some(ParticlePlayState::Stopped)
    }

    /// Starts or resumes one emitter's runtime playback.
    ///
    /// * `Playing` → no-op.
    /// * `Paused` → `Playing`, continuing the frozen lifecycle clock and
    ///   particles exactly where they stopped (no restart, no prewarm).
    /// * `Stopped` → restarts the lifecycle clock and emission accumulators at
    ///   zero, sets `Playing`, and re-runs the `prewarm` pass when enabled and
    ///   `simulation_speed > 0`. The pass uses the last observed transform
    ///   scene-lessly (like the `clear()` re-prewarm); `initial_burst` is not
    ///   replayed.
    ///
    /// An authored-disabled emitter stays `Stopped`: `play` is a no-op and
    /// returns `Ok(true)` because the owner exists. Use `sync`/`set_emitter`/
    /// `set_enabled` to enable it first.
    ///
    /// Returns `Ok(false)` for an unknown, inactive or removed owner.
    ///
    /// # Errors
    /// Propagates a prewarm failure (a scene-less prewarm cannot fail on scene
    /// queries, so in practice this is always `Ok`).
    pub fn play(&mut self, owner: NodeId) -> Result<bool, GameplayError> {
        let Some(index) = self.active_emitter_index(owner) else {
            return Ok(false);
        };
        if !self.emitters[index].emitter.enabled {
            return Ok(true);
        }
        match self.emitters[index].effective_play_state() {
            ParticlePlayState::Playing => {}
            ParticlePlayState::Paused => {
                self.emitters[index].runtime_play_state = None;
            }
            ParticlePlayState::Stopped => {
                self.emitters[index].runtime_play_state = None;
                self.emitters[index].reset_emission();
                let id = self.emitters[index].id;
                let prewarm = self.emitters[index].emitter.prewarm
                    && self.emitters[index].emitter.simulation_speed > 0.0;
                if prewarm {
                    // Scene-less, like the `clear()` re-prewarm: the last
                    // observed transform is used and scene queries are skipped.
                    self.prewarm_activated(&[id], None)?;
                }
            }
        }
        Ok(true)
    }

    /// Pauses one emitter: its emission, lifecycle clock, particles, trails and
    /// per-particle trigger/collision sampling freeze; other emitters keep
    /// ticking. Resuming with [`Self::play`] continues where it stopped.
    ///
    /// A `Playing` emitter becomes `Paused`. `Paused` and `Stopped` emitters
    /// are unchanged (pausing a stopped emitter is a no-op), and an
    /// authored-disabled emitter stays `Stopped` (its retained runtime override
    /// is unchanged). Returns `Ok(false)` for an unknown/inactive/removed
    /// owner.
    ///
    /// # Errors
    /// This call currently has no failure path besides the owner lookup; the
    /// `Result` mirrors the other playback mutators.
    pub fn pause(&mut self, owner: NodeId) -> Result<bool, GameplayError> {
        let Some(index) = self.active_emitter_index(owner) else {
            return Ok(false);
        };
        if self.emitters[index].emitter.enabled
            && self.emitters[index].effective_play_state() == ParticlePlayState::Playing
        {
            self.emitters[index].runtime_play_state = Some(ParticlePlayState::Paused);
        }
        Ok(true)
    }

    /// Stops one emitter: continuous/timed emission stops, the lifecycle clock
    /// and emission accumulators reset to zero and the runtime state becomes
    /// [`ParticlePlayState::Stopped`].
    ///
    /// `clear == false` keeps existing particles, trails and events, which
    /// continue to live and advance (only emission stops). `clear == true` also
    /// removes this emitter's live particles, trail histories and its entries in
    /// the trigger/collision event logs (other emitters' particles and events
    /// are untouched). A later [`Self::play`] restarts from clock zero and
    /// re-runs prewarm when enabled.
    ///
    /// Returns `Ok(false)` for an unknown/inactive/removed owner.
    ///
    /// # Errors
    /// This call currently has no failure path besides the owner lookup; the
    /// `Result` mirrors the other playback mutators.
    pub fn stop(&mut self, owner: NodeId, clear: bool) -> Result<bool, GameplayError> {
        let Some(index) = self.active_emitter_index(owner) else {
            return Ok(false);
        };
        self.stop_emitter_at(index, clear);
        Ok(true)
    }

    /// Stops one emitter and clears its particles, trail histories and events.
    ///
    /// Equivalent to `stop(owner, true)`: resets the emitter's lifecycle clock
    /// and emission accumulators to zero, sets [`ParticlePlayState::Stopped`]
    /// and removes only this emitter's live particles, trail histories and its
    /// entries in the trigger/collision event logs. Other emitters are
    /// untouched. Returns `Ok(false)` for an unknown/inactive/removed owner.
    ///
    /// # Errors
    /// This call currently has no failure path besides the owner lookup; the
    /// `Result` mirrors the other playback mutators.
    pub fn clear_emitter(&mut self, owner: NodeId) -> Result<bool, GameplayError> {
        self.stop(owner, true)
    }

    fn stop_emitter_at(&mut self, index: usize, clear: bool) {
        let owner = self.emitters[index].owner;
        let emitter_id = self.emitters[index].id;
        self.emitters[index].runtime_play_state = Some(ParticlePlayState::Stopped);
        self.emitters[index].reset_emission();
        if clear {
            self.clear_emitter_particles(owner, emitter_id);
        }
    }

    /// Drops the live particles, trails and event-log entries owned by one
    /// emitter while keeping the other particles in their original order and
    /// alignment across the parallel particle vectors.
    fn clear_emitter_particles(&mut self, owner: NodeId, emitter_id: u32) {
        let mut write = 0_usize;
        for read in 0..self.particles.len() {
            if self.particle_emitters[read] == emitter_id {
                continue;
            }
            if write != read {
                self.particles[write] = self.particles[read];
                self.particle_emitters[write] = self.particle_emitters[read];
                self.particle_depths[write] = self.particle_depths[read];
                self.particle_trails.swap(write, read);
                self.particle_bases[write] = self.particle_bases[read];
                self.particle_sprite_keys[write] = self.particle_sprite_keys[read];
                self.particle_triggers[write] = self.particle_triggers[read];
                self.particle_custom_data[write] = self.particle_custom_data[read];
            }
            write += 1;
        }
        self.particles.truncate(write);
        self.particle_emitters.truncate(write);
        self.particle_depths.truncate(write);
        self.particle_trails.truncate(write);
        self.particle_bases.truncate(write);
        self.particle_sprite_keys.truncate(write);
        self.particle_triggers.truncate(write);
        self.particle_custom_data.truncate(write);
        self.trigger_events
            .retain(|event| event.emitter != emitter_id && event.owner != owner);
        self.collision_events
            .retain(|event| event.emitter != emitter_id && event.owner != owner);
        self.refresh_particle_lights();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;

    fn scene_with(emitter: ParticleEmitter3D) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, emitter).unwrap();
        (scene, owner)
    }

    fn emitter(rate: f32, lifetime: f32) -> ParticleEmitter3D {
        ParticleEmitter3D {
            rate,
            lifetime,
            speed: 1.0,
            gravity: 0.0,
            direction: Some([1.0, 0.0, 0.0]),
            ..ParticleEmitter3D::default()
        }
    }

    #[test]
    fn play_state_defaults_follow_authored_enabled() {
        let (scene, owner) = scene_with(emitter(4.0, 1.0));
        let system = ParticleSystem::build(&scene, 32).unwrap();
        assert_eq!(
            system.emitter_play_state(owner),
            Some(ParticlePlayState::Playing)
        );
        assert!(system.is_emitter_playing(owner));
        assert!(!system.is_emitter_paused(owner));
        assert!(!system.is_emitter_stopped(owner));

        let mut disabled = emitter(4.0, 1.0);
        disabled.enabled = false;
        let (disabled_scene, disabled_owner) = scene_with(disabled);
        let system = ParticleSystem::build(&disabled_scene, 32).unwrap();
        assert_eq!(
            system.emitter_play_state(disabled_owner),
            Some(ParticlePlayState::Stopped),
            "authored disabled emitters are not playing"
        );
        assert!(system.is_emitter_stopped(disabled_owner));
        assert!(!system.is_emitter_playing(disabled_owner));
        assert!(!system.is_emitter_paused(disabled_owner));

        let mut bare = SceneGraph::new(1);
        let bare_owner = bare.spawn(None, Transform::default()).unwrap();
        let unknown = ParticleSystem::build(&bare, 8).unwrap();
        assert_eq!(unknown.emitter_play_state(bare_owner), None);
        assert_eq!(unknown.emitter_play_state(owner), None);
        assert!(!unknown.is_emitter_playing(owner));
        assert!(!unknown.is_emitter_paused(owner));
        assert!(!unknown.is_emitter_stopped(owner));
    }

    #[test]
    fn unknown_owner_controls_return_false() {
        let (scene, _) = scene_with(emitter(4.0, 1.0));
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        let mut other_scene = SceneGraph::new(1);
        let stranger = other_scene.spawn(None, Transform::default()).unwrap();
        assert!(!system.play(stranger).unwrap());
        assert!(!system.pause(stranger).unwrap());
        assert!(!system.stop(stranger, false).unwrap());
        assert!(!system.stop(stranger, true).unwrap());
        assert!(!system.clear_emitter(stranger).unwrap());
    }

    #[test]
    fn pause_freezes_emission_and_existing_particles_until_play() {
        let mut authored = emitter(10.0, 5.0);
        authored.trail = Some(ParticleTrail3D::default());
        let (scene, owner) = scene_with(authored);
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.2).unwrap();
        assert_eq!(system.len(), 2);
        let before = system.particles().to_vec();
        let strips_before = system.trail_strips();
        assert_eq!(strips_before.len(), 2);
        assert!(strips_before.iter().all(|strip| strip.points.len() >= 2));

        assert!(system.pause(owner).unwrap());
        assert_eq!(
            system.emitter_play_state(owner),
            Some(ParticlePlayState::Paused)
        );
        assert!(system.is_emitter_paused(owner));
        assert!(!system.is_emitter_playing(owner));
        assert!(!system.is_emitter_stopped(owner));

        for _ in 0..4 {
            system.step(&scene, 0.25).unwrap();
        }
        assert_eq!(
            system.particles(),
            before.as_slice(),
            "paused particles freeze"
        );
        assert_eq!(system.trail_strips(), strips_before, "paused trails freeze");
        assert_eq!(system.len(), 2, "paused emitter does not emit");

        // Pausing twice is a no-op; playing resumes from the frozen age.
        assert!(system.pause(owner).unwrap());
        assert!(system.play(owner).unwrap());
        assert!(system.is_emitter_playing(owner));
        system.step(&scene, 0.15).unwrap();
        assert!(system.len() >= 3, "resumed emission continues");
        let resumed = &system.particles()[0];
        assert!(
            (resumed.age - 0.35).abs() < 1e-5,
            "age resumes from the frozen value: {}",
            resumed.age
        );
        assert_ne!(system.particles()[0].position[0], before[0].position[0]);
    }

    #[test]
    fn pause_is_per_emitter() {
        let mut scene = SceneGraph::new(4);
        let first = scene.spawn(None, Transform::default()).unwrap();
        let second = scene
            .spawn(
                None,
                Transform {
                    translation: glam::Vec3::new(20.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(first, emitter(10.0, 5.0)).unwrap();
        scene.insert_component(second, emitter(10.0, 5.0)).unwrap();
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.2).unwrap();
        assert_eq!(system.len(), 4);
        let first_before: Vec<_> = system
            .particles()
            .iter()
            .filter(|particle| particle.position[0] < 10.0)
            .copied()
            .collect();
        system.pause(first).unwrap();
        let second_ages: Vec<f32> = system
            .particles()
            .iter()
            .filter(|particle| particle.position[0] >= 10.0)
            .map(|particle| particle.age)
            .collect();
        system.step(&scene, 0.25).unwrap();
        let first_after: Vec<_> = system
            .particles()
            .iter()
            .filter(|particle| particle.position[0] < 10.0)
            .copied()
            .collect();
        assert_eq!(first_after, first_before, "paused emitter particles froze");
        let second_after: Vec<f32> = system
            .particles()
            .iter()
            .filter(|particle| particle.position[0] >= 10.0)
            .map(|particle| particle.age)
            .collect();
        assert!(
            second_after
                .iter()
                .zip(&second_ages)
                .any(|(after, before)| after > before),
            "the other emitter keeps ticking"
        );
    }

    #[test]
    fn stop_without_clear_stops_emission_but_live_particles_continue() {
        let (scene, owner) = scene_with(emitter(10.0, 5.0));
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.2).unwrap();
        assert_eq!(system.len(), 2);
        let before = system.particles().to_vec();

        assert!(system.stop(owner, false).unwrap());
        assert!(system.is_emitter_stopped(owner));
        assert_eq!(system.len(), 2, "stop(false) keeps existing particles");

        system.step(&scene, 0.25).unwrap();
        assert_eq!(system.len(), 2, "stopped emitter emits nothing new");
        for (after, before) in system.particles().iter().zip(&before) {
            assert!(after.age > before.age, "existing particle keeps aging");
            assert!(
                after.position[0] > before.position[0],
                "existing particle keeps moving"
            );
        }

        // A stopped emitter keeps living particles even beyond the lifetime the
        // authored clock would have used, and `play` restarts the clock at 0.
        system.step(&scene, 0.5).unwrap();
        assert_eq!(system.len(), 2);
        assert!(system.play(owner).unwrap());
        system.step(&scene, 0.25).unwrap();
        assert!(system.len() > 2, "play from stopped restarts emission");
        assert!(system.particles().last().unwrap().age < 0.5);
    }

    #[test]
    fn play_from_stopped_restarts_age_and_respects_start_delay() {
        let mut authored = emitter(10.0, 5.0);
        authored.start_delay = 0.5;
        let (scene, owner) = scene_with(authored);
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.2).unwrap();
        assert!(system.is_empty(), "start_delay keeps the window closed");
        system.stop(owner, false).unwrap();

        assert!(system.play(owner).unwrap());
        system.step(&scene, 0.25).unwrap();
        assert!(system.is_empty(), "delay restarts from zero on play");
        system.step(&scene, 0.25).unwrap();
        assert!(
            system.is_empty(),
            "the window opens at exactly start_delay, not before"
        );
        system.step(&scene, 0.25).unwrap();
        assert_eq!(system.len(), 2, "delay elapsed after restart");
    }

    #[test]
    fn play_from_stopped_reruns_prewarm_but_resume_does_not() {
        let mut authored = emitter(20.0, 1.0);
        authored.duration = 0.5;
        authored.prewarm = true;
        let (scene, owner) = scene_with(authored);
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        let prewarmed = system.len();
        assert_eq!(prewarmed, 10);
        assert!(system.particles().iter().all(|particle| particle.age > 0.0));

        system.stop(owner, true).unwrap();
        assert!(system.is_empty());
        assert!(system.is_emitter_stopped(owner));

        assert!(system.play(owner).unwrap());
        assert_eq!(system.len(), prewarmed, "play from stopped re-runs prewarm");
        assert!(system.particles().iter().all(|particle| particle.age > 0.0));

        let count = system.len();
        assert!(system.pause(owner).unwrap());
        system.step(&scene, 0.25).unwrap();
        assert_eq!(system.len(), count, "paused prewarmed emitter freezes");
        assert!(system.play(owner).unwrap());
        assert_eq!(
            system.len(),
            count,
            "resuming from pause does not re-run prewarm"
        );
    }

    #[test]
    fn play_from_stopped_does_not_replay_initial_burst() {
        let mut authored = emitter(0.0, 5.0);
        authored.initial_burst = 3;
        let (scene, owner) = scene_with(authored);
        let mut system = ParticleSystem::build(&scene, 16).unwrap();
        assert_eq!(system.len(), 3, "build activation delivers initial_burst");
        system.stop(owner, true).unwrap();
        assert!(system.is_empty());
        assert!(system.play(owner).unwrap());
        assert_eq!(system.len(), 0, "play does not replay initial_burst");
        assert_eq!(system.burst(&scene, owner, 2).unwrap(), 2);
        assert_eq!(
            system
                .emit(owner, &ParticleEmitParams3D::default())
                .unwrap(),
            1
        );
        assert_eq!(system.len(), 3, "explicit burst/emit still work");
    }

    #[test]
    fn runtime_state_persists_across_unchanged_sync() {
        let (scene, owner) = scene_with(emitter(10.0, 5.0));
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.2).unwrap();
        let before = system.particles().to_vec();
        system.pause(owner).unwrap();
        system.sync(&scene).unwrap();
        assert!(system.is_emitter_paused(owner), "sync keeps pause override");
        system.step(&scene, 0.3).unwrap();
        assert_eq!(system.particles(), before.as_slice());

        system.stop(owner, false).unwrap();
        system.sync(&scene).unwrap();
        assert!(system.is_emitter_stopped(owner), "sync keeps stop override");
        let len = system.len();
        system.step(&scene, 0.3).unwrap();
        assert_eq!(system.len(), len, "stopped state still gates emission");
    }

    #[test]
    fn authored_disable_masks_runtime_state_and_reenable_resumes() {
        let (mut scene, owner) = scene_with(emitter(10.0, 5.0));
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.pause(owner).unwrap();
        assert!(system.is_emitter_paused(owner));

        // Authored disable always reports Stopped and restores legacy behavior:
        // clock/live particles continue, emission is gated.
        let mut disabled = emitter(10.0, 5.0);
        disabled.enabled = false;
        scene.insert_component(owner, disabled).unwrap();
        system.sync(&scene).unwrap();
        assert!(system.is_emitter_stopped(owner));
        assert!(!system.is_emitter_paused(owner));
        let before = system.len();
        system.step(&scene, 0.2).unwrap();
        assert!(system.len() >= before, "disabled emitter still integrates");

        // Re-enabling restores the retained runtime override (Paused).
        scene.insert_component(owner, emitter(10.0, 5.0)).unwrap();
        system.sync(&scene).unwrap();
        assert!(
            system.is_emitter_paused(owner),
            "runtime pause survives authored disable + re-enable"
        );
        let frozen = system.particles().to_vec();
        system.step(&scene, 0.2).unwrap();
        assert_eq!(system.particles(), frozen.as_slice());
        assert!(system.play(owner).unwrap());
        assert!(system.is_emitter_playing(owner));
    }

    #[test]
    fn default_disabled_reenable_via_sync_resumes_legacy_clock() {
        let mut disabled = emitter(10.0, 5.0);
        disabled.enabled = false;
        disabled.start_delay = 0.5;
        let (mut scene, owner) = scene_with(disabled);
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.2).unwrap();
        assert!(system.is_empty());
        scene.insert_component(owner, emitter(10.0, 5.0)).unwrap();
        // Re-add the same start_delay but enabled (fresh descriptor).
        let mut enabled = emitter(10.0, 5.0);
        enabled.start_delay = 0.5;
        scene.insert_component(owner, enabled).unwrap();
        system.sync(&scene).unwrap();
        assert!(system.is_emitter_playing(owner));
        // Legacy clock kept running while disabled: 0.2 already elapsed, so
        // the 0.5 s delay closes after 0.3 more seconds (not a fresh 0.5 s).
        system.step(&scene, 0.2).unwrap();
        assert!(system.is_empty(), "clock continued while disabled");
        system.step(&scene, 0.2).unwrap();
        assert_eq!(system.len(), 1, "emission resumes at the continuing clock");
    }

    #[test]
    fn set_emitter_and_set_enabled_keep_runtime_state() {
        let (scene, owner) = scene_with(emitter(10.0, 5.0));
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.2).unwrap();
        system.pause(owner).unwrap();
        system.set_emitter(owner, emitter(20.0, 2.0)).unwrap();
        assert!(system.is_emitter_paused(owner), "set_emitter keeps pause");
        let frozen = system.particles().to_vec();
        system.step(&scene, 0.2).unwrap();
        assert_eq!(system.particles(), frozen.as_slice());

        assert!(system.set_enabled(owner, false).unwrap());
        assert!(
            system.is_emitter_stopped(owner),
            "authored disabled = stopped"
        );
        assert!(system.set_enabled(owner, true).unwrap());
        assert!(
            system.is_emitter_paused(owner),
            "set_enabled keeps the retained pause override"
        );
        assert!(system.play(owner).unwrap());
        assert!(system.is_emitter_playing(owner));

        system.stop(owner, false).unwrap();
        system.set_emitter(owner, emitter(20.0, 2.0)).unwrap();
        assert!(system.is_emitter_stopped(owner), "set_emitter keeps stop");
        assert!(system.set_enabled(owner, true).unwrap());
        assert!(
            system.is_emitter_stopped(owner),
            "set_enabled(true) does not override a runtime stop"
        );
    }

    #[test]
    fn deactivated_and_removed_emitters_are_not_addressable_and_state_drops() {
        let mut authored = emitter(10.0, 0.5);
        authored.initial_burst = 2;
        let (mut scene, owner) = scene_with(authored);
        let mut system = ParticleSystem::build(&scene, 32).unwrap();
        assert_eq!(system.len(), 2);
        system.pause(owner).unwrap();

        // Deactivation: state retained internally while particles live, but the
        // public queries address active emitters only.
        scene.set_active(owner, false).unwrap();
        system.sync(&scene).unwrap();
        assert_eq!(system.emitter_play_state(owner), None);
        assert!(!system.is_emitter_paused(owner));
        assert!(!system.play(owner).unwrap());
        let frozen = system.particles().to_vec();
        system.step(&scene, 0.2).unwrap();
        assert_eq!(
            system.particles(),
            frozen.as_slice(),
            "a paused tracked emitter stays frozen while inactive"
        );

        // Reactivation restores the retained pause override.
        scene.set_active(owner, true).unwrap();
        system.sync(&scene).unwrap();
        assert!(
            system.is_emitter_paused(owner),
            "sync reactivation restores the runtime override"
        );
        assert!(system.play(owner).unwrap());
        assert!(system.is_emitter_playing(owner));

        // remove() drops the active state immediately (live particles remain).
        assert!(system.remove(&mut scene, owner).unwrap());
        assert_eq!(system.emitter_play_state(owner), None);
        assert!(!system.pause(owner).unwrap());
        assert!(!system.stop(owner, false).unwrap());
        assert!(!system.play(owner).unwrap());
        // The detached emitter keeps those particles until they expire.
        assert_eq!(system.len(), 2);
    }

    #[test]
    fn clear_is_a_global_reset_of_runtime_overrides() {
        let (scene, owner) = scene_with(emitter(10.0, 5.0));
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.2).unwrap();
        system.pause(owner).unwrap();
        assert!(system.is_emitter_paused(owner));
        system.clear();
        assert!(system.is_empty());
        assert!(
            system.is_emitter_playing(owner),
            "clear resets runtime playback overrides to authored defaults"
        );
        system.step(&scene, 0.2).unwrap();
        assert!(!system.is_empty(), "emission resumes after global clear");
    }

    #[test]
    fn global_pause_and_simulation_speed_zero_interact_with_play_state() {
        let mut frozen = emitter(10.0, 5.0);
        frozen.simulation_speed = 0.0;
        let (scene, owner) = scene_with(frozen);
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.5).unwrap();
        assert!(system.is_empty(), "simulation_speed 0 freezes emission");
        assert!(system.is_emitter_playing(owner));
        assert!(system.pause(owner).unwrap());
        assert!(system.is_emitter_paused(owner));
        assert!(system.play(owner).unwrap());
        assert!(system.is_emitter_playing(owner));
        assert!(system.stop(owner, true).unwrap());
        assert!(system.is_emitter_stopped(owner));
        assert!(system.play(owner).unwrap());
        assert!(system.is_emitter_playing(owner));
        system.step(&scene, 0.5).unwrap();
        assert!(
            system.is_empty(),
            "playing a zero-speed emitter emits nothing"
        );
        // Explicit burst still spawns at age zero while frozen.
        assert_eq!(system.burst(&scene, owner, 2).unwrap(), 2);

        // System-wide pause freezes a playing emitter; per-emitter state stays.
        let (scene, owner) = scene_with(emitter(10.0, 5.0));
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.set_paused(true);
        system.step(&scene, 0.5).unwrap();
        assert!(system.is_empty());
        system.set_paused(false);
        system.step(&scene, 0.2).unwrap();
        assert!(!system.is_empty());
        system.pause(owner).unwrap();
        system.set_paused(true);
        system.step(&scene, 0.5).unwrap();
        system.set_paused(false);
        assert!(system.is_emitter_paused(owner));
    }

    #[test]
    fn global_pause_freezes_paused_and_playing_emitters_identically() {
        let (scene, owner) = scene_with(emitter(10.0, 5.0));
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.2).unwrap();
        let before = system.particles().to_vec();
        system.set_paused(true);
        system.pause(owner).unwrap();
        system.step(&scene, 0.5).unwrap();
        assert_eq!(system.particles(), before.as_slice());
        system.set_paused(false);
        system.step(&scene, 0.5).unwrap();
        assert_eq!(system.particles(), before.as_slice());
    }

    #[test]
    fn stop_with_clear_removes_only_that_emitters_particles_trails_and_events() {
        let trigger = ParticleModule3D::Trigger {
            shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
            offset: [0.0, 0.0, 0.0],
            kill_on_enter: false,
            kill_on_exit: false,
            emit_on_enter: None,
            emit_on_exit: None,
            emit_count: 1,
            emit_max_depth: 1,
            emit_inherit_velocity: 0.0,
        };
        let mut authored = emitter(0.0, 10.0);
        authored.trail = Some(ParticleTrail3D::default());
        authored.modules = vec![trigger];
        let mut scene = SceneGraph::new(4);
        let first = scene.spawn(None, Transform::default()).unwrap();
        let second = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(first, authored.clone()).unwrap();
        scene.insert_component(second, authored).unwrap();
        let mut system = ParticleSystem::build(&scene, 16).unwrap();
        let first_id = system.emitters[0].id;
        let second_id = system.emitters[1].id;
        let params = ParticleEmitParams3D {
            position: Some([-3.0, 0.0, 0.0]),
            velocity: Some([1.0, 0.0, 0.0]),
            lifetime: Some(10.0),
            ..ParticleEmitParams3D::default()
        };
        assert_eq!(system.emit(first, &params).unwrap(), 1);
        assert_eq!(system.emit(second, &params).unwrap(), 1);
        for _ in 0..3 {
            system.step(&scene, 1.0).unwrap();
        }
        assert_eq!(system.len(), 2);
        assert_eq!(system.trigger_events().len(), 2, "both particles entered");
        assert_eq!(system.trail_strips().len(), 2);

        // stop(false) keeps particles, trails and events while stopping emission.
        assert!(system.stop(first, false).unwrap());
        assert!(system.is_emitter_stopped(first));
        assert_eq!(system.len(), 2);
        assert_eq!(system.trigger_events().len(), 2);
        assert_eq!(system.trail_strips().len(), 2);

        // stop(true) drops only the first emitter's particle/trail/events.
        assert!(system.stop(first, true).unwrap());
        assert!(system.is_emitter_stopped(first));
        assert_eq!(system.len(), 1);
        assert_eq!(system.particle_emitters, [second_id]);
        assert_eq!(system.trail_strips().len(), 1);
        assert_eq!(system.trail_strips()[0].particle_index, 0);
        assert_eq!(system.trigger_events().len(), 1);
        assert!(
            system
                .trigger_events()
                .iter()
                .all(|event| event.emitter == second_id)
        );

        // clear_emitter is the same clear+stop convenience for a second round.
        assert_eq!(system.emit(first, &params).unwrap(), 1);
        for _ in 0..3 {
            system.step(&scene, 1.0).unwrap();
        }
        assert_eq!(system.len(), 2);
        assert!(
            system
                .trigger_events()
                .iter()
                .any(|event| event.emitter == first_id)
        );
        assert_eq!(system.trail_strips().len(), 2);
        assert!(system.clear_emitter(first).unwrap());
        assert!(system.is_emitter_stopped(first));
        assert_eq!(system.len(), 1);
        assert_eq!(system.particle_emitters, [second_id]);
        assert_eq!(system.trail_strips().len(), 1);
        assert!(
            system
                .trigger_events()
                .iter()
                .all(|event| event.emitter == second_id)
        );
    }

    #[test]
    fn play_from_stopped_skips_prewarm_when_simulation_speed_is_zero() {
        let mut authored = emitter(20.0, 1.0);
        authored.duration = 0.5;
        authored.prewarm = true;
        authored.simulation_speed = 0.0;
        let (scene, owner) = scene_with(authored);
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        assert!(system.is_empty(), "zero-speed prewarm is skipped on build");
        system.stop(owner, true).unwrap();
        assert!(system.play(owner).unwrap());
        assert!(system.is_emitter_playing(owner));
        assert!(
            system.is_empty(),
            "play from stopped skips prewarm for a frozen emitter"
        );
        system.step(&scene, 0.5).unwrap();
        assert!(system.is_empty(), "simulation_speed 0 never emits");
    }

    #[test]
    fn play_from_playing_and_pause_from_stopped_are_noops() {
        let (scene, owner) = scene_with(emitter(10.0, 5.0));
        let mut system = ParticleSystem::build(&scene, 64).unwrap();
        system.step(&scene, 0.25).unwrap();
        let clock = system.emitters[0].clock;
        let before = system.particles().to_vec();
        assert!(system.play(owner).unwrap());
        assert_eq!(
            system.emitters[0].clock, clock,
            "play from Playing does not reset the lifecycle clock"
        );
        assert_eq!(system.particles(), before.as_slice());

        system.stop(owner, false).unwrap();
        assert!(system.pause(owner).unwrap());
        assert!(
            system.is_emitter_stopped(owner),
            "pause from Stopped is a no-op"
        );
        assert!(system.play(owner).unwrap());
        assert!(system.is_emitter_playing(owner));
        assert_eq!(
            system.emitters[0].clock, 0.0,
            "play from Stopped restarts the lifecycle clock"
        );
    }
}
