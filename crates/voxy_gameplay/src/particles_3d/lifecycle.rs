//! Emission lifecycle: duration, looping, start delay, rate over distance and
//! timed bursts.
//!
//! `duration == 0` is the legacy infinite emission window. A finite
//! `duration` starts after `start_delay`; with `looping` the whole
//! `start_delay + duration` cycle restarts, otherwise emission stops for good
//! after one window (live particles keep integrating). The emission clock runs
//! while the emitter is active, including while `enabled` is false.
//!
//! Timed bursts fire when their scheduled time is reached inside the emission
//! window. A burst fires at `time + i * interval` for `0 <= i < cycles`; the
//! window start includes time 0, and later boundaries are inclusive at the
//! end of a step, so a burst is never lost to floating point step sizes.
//! `initial_burst` remains the immediate activation burst and is independent
//! of the lifecycle clock. Bursts, like continuous rate, are bounded by the
//! system-wide particle capacity.
//!
//! `prewarm` (see the `prewarm` module) requires a finite `duration` and a
//! `start_delay + duration` span of at most [`ParticleEmitter3D::MAX_PREWARM_SECONDS`];
//! `valid_lifecycle` rejects `prewarm` with `duration == 0` or a longer span.
//!
//! `simulation_speed` is a per-emitter simulation-time multiplier in
//! `0.0..=16.0` (see [`ParticleEmitter3D::MAX_SIMULATION_SPEED`]). The step
//! multiplies only that emitter's simulation time by it; other emitters keep
//! their own speed.

use super::*;

fn default_burst_count() -> u32 {
    1
}
fn default_burst_cycles() -> u32 {
    1
}

/// One timed burst entry in an emitter's emission cycle.
///
/// The burst emits `count` particles at `time`, then repeats every `interval`
/// seconds for a total of `cycles` firings per cycle. Every loop of a looping
/// emitter replays its burst list. With `duration == 0` (infinite emission)
/// the schedule runs once instead of wrapping.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleBurst3D {
    /// Time in seconds after the emission window starts (`0..=3600`).
    #[serde(default)]
    pub time: f32,
    /// Particles per firing (`1..=4096`).
    #[serde(default = "default_burst_count")]
    pub count: u32,
    /// Firings per emission cycle (`1..=64`).
    #[serde(default = "default_burst_cycles")]
    pub cycles: u32,
    /// Seconds between firings (`0..=3600`); zero fires all `cycles` at once.
    #[serde(default)]
    pub interval: f32,
}

impl ParticleBurst3D {
    /// Maximum particles in one firing.
    pub const MAX_COUNT: u32 = 4096;
    /// Maximum firings per emission cycle.
    pub const MAX_CYCLES: u32 = 64;
    /// Maximum authored burst time and repeat interval in seconds.
    pub const MAX_TIME: f32 = 3600.0;

    #[must_use]
    pub fn valid(&self) -> bool {
        self.time.is_finite()
            && (0.0..=Self::MAX_TIME).contains(&self.time)
            && (1..=Self::MAX_COUNT).contains(&self.count)
            && (1..=Self::MAX_CYCLES).contains(&self.cycles)
            && self.interval.is_finite()
            && (0.0..=Self::MAX_TIME).contains(&self.interval)
    }

    /// Number of scheduled firings whose time falls in `(from, to]`, except
    /// that the window start (`from == 0`) also includes scheduled time zero.
    /// Times are relative to the start of the emission window.
    fn firings_between(&self, from: f64, to: f64) -> usize {
        if to <= from {
            return 0;
        }
        let time = f64::from(self.time);
        let cycles = self.cycles as usize;
        if self.interval <= 0.0 {
            let fires = if from == 0.0 {
                time <= to
            } else {
                time > from && time <= to
            };
            return if fires { cycles } else { 0 };
        }
        let interval = f64::from(self.interval);
        let first = if from == 0.0 {
            0
        } else {
            let raw = ((from - time) / interval).floor();
            if raw < 0.0 {
                0
            } else {
                (raw as usize).saturating_add(1)
            }
        };
        let last = ((to - time) / interval).floor();
        if last < 0.0 {
            return 0;
        }
        let end = (last as usize).saturating_add(1).min(cycles);
        end.saturating_sub(first.min(cycles))
    }
}

impl ParticleEmitter3D {
    /// Largest finite emission duration in seconds.
    pub const MAX_DURATION: f32 = 3600.0;
    /// Smallest accepted finite (non-zero) duration in seconds.
    pub const MIN_DURATION: f32 = 0.01;
    /// Largest accepted start delay in seconds.
    pub const MAX_START_DELAY: f32 = 3600.0;
    /// Largest accepted rate-over-distance multiplier.
    pub const MAX_RATE_OVER_DISTANCE: f32 = 1000.0;
    /// Maximum timed bursts accepted on one emitter.
    pub const MAX_BURSTS: usize = 16;
    /// Largest accepted per-emitter simulation-speed multiplier.
    pub const MAX_SIMULATION_SPEED: f32 = 16.0;
    /// Fixed simulation-time step used by the prewarm pass (1/64 second);
    /// the last step is shortened so the pass lands on the cycle boundary.
    /// A binary-exact step keeps common authored boundaries (0.125, 0.25, 0.5,
    /// 1.0 ...) exactly on step boundaries.
    pub const PREWARM_STEP_SECONDS: f32 = 1.0 / 64.0;
    /// Largest accepted `start_delay + duration` span when `prewarm` is set.
    pub const MAX_PREWARM_SECONDS: f32 = 10.0;
    /// Maximum fixed steps one prewarm pass may run (10 s at 1/64 s).
    pub const MAX_PREWARM_STEPS: u32 = 640;

    pub(super) fn valid_lifecycle(&self) -> bool {
        self.duration.is_finite()
            && (self.duration == 0.0
                || (Self::MIN_DURATION..=Self::MAX_DURATION).contains(&self.duration))
            && self.start_delay.is_finite()
            && (0.0..=Self::MAX_START_DELAY).contains(&self.start_delay)
            && self.rate_over_distance.is_finite()
            && (0.0..=Self::MAX_RATE_OVER_DISTANCE).contains(&self.rate_over_distance)
            && self.bursts.len() <= Self::MAX_BURSTS
            && self.bursts.iter().all(ParticleBurst3D::valid)
            && self.valid_timing()
    }

    /// Validates `prewarm` / `simulation_speed`. `prewarm` is only meaningful
    /// for a finite, non-zero `duration`; its total simulated span is bounded
    /// so the fixed-step prewarm pass cannot run away.
    pub(super) fn valid_timing(&self) -> bool {
        self.simulation_speed.is_finite()
            && (0.0..=Self::MAX_SIMULATION_SPEED).contains(&self.simulation_speed)
            && (!self.prewarm
                || (self.duration > 0.0
                    && f64::from(self.start_delay) + f64::from(self.duration)
                        <= f64::from(Self::MAX_PREWARM_SECONDS)))
    }

    pub(super) fn emission_window_open(&self, clock: f64) -> bool {
        let delay = f64::from(self.start_delay);
        let duration = f64::from(self.duration);
        if duration == 0.0 {
            return clock >= delay;
        }
        if self.looping {
            let cycle = delay + duration;
            return clock.rem_euclid(cycle) >= delay;
        }
        clock >= delay && clock < delay + duration
    }

    /// Returns the part of `(old_clock, new_clock]` covered by the emission
    /// window and the number of particles due from timed bursts in that span.
    pub(super) fn emission_due(&self, old_clock: f64, new_clock: f64, dt: f32) -> (f32, usize) {
        if new_clock <= old_clock {
            return (0.0, 0);
        }
        // Exact legacy path: an always-open window must keep `rate * dt` and
        // the RNG stream bit-identical to the pre-lifecycle implementation.
        if self.duration == 0.0 && self.start_delay == 0.0 {
            return (dt, self.burst_spawns_between(old_clock, new_clock));
        }
        let delay = f64::from(self.start_delay);
        let duration = f64::from(self.duration);
        let mut seconds = 0.0_f64;
        let mut bursts = 0_usize;
        if duration == 0.0 {
            let from = (old_clock - delay).max(0.0);
            let to = new_clock - delay;
            if to > 0.0 {
                seconds = (to - from).max(0.0);
                bursts = self.burst_spawns_between(from, to);
            }
        } else if self.looping {
            let cycle = delay + duration;
            let first = (old_clock / cycle).floor().max(0.0) as u64;
            let last = (new_clock / cycle).floor() as u64;
            for cycle_index in first..=last {
                let cycle_start = cycle_index as f64 * cycle;
                let window_start = cycle_start + delay;
                let from_clock = old_clock.max(window_start);
                let to_clock = new_clock.min(cycle_start + cycle);
                if to_clock <= from_clock {
                    continue;
                }
                let from = from_clock - window_start;
                let to = to_clock - window_start;
                seconds += to - from;
                bursts = bursts.saturating_add(self.burst_spawns_between(from, to));
            }
        } else {
            let from = (old_clock - delay).clamp(0.0, duration);
            let to = (new_clock - delay).clamp(0.0, duration);
            if to > from {
                seconds = to - from;
                bursts = self.burst_spawns_between(from, to);
            }
        }
        (seconds as f32, bursts)
    }

    fn burst_spawns_between(&self, from: f64, to: f64) -> usize {
        if to <= from || self.bursts.is_empty() {
            return 0;
        }
        let mut total = 0_usize;
        for burst in &self.bursts {
            let firings = burst.firings_between(from, to);
            total = total.saturating_add(firings.saturating_mul(burst.count as usize));
        }
        total
    }
}
