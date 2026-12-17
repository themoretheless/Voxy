//! `LifetimeByEmitterSpeed`: spawn-time lifetime scaling from emitter speed.
//!
//! Unity's `LifetimeByEmitterSpeed` maps the emitter's speed through a curve
//! that multiplies a particle's lifetime. Voxy approximates that curve with
//! two endpoints: `speed_range = [min, max]` is mapped exactly like the
//! `*BySpeed` modules (`t = clamp((speed - min) / (max - min), 0, 1)`; a
//! degenerate range returns `1` when `speed >= max` and `0` otherwise) and
//! `lifetime_multiplier = [slow, fast]` is interpolated linearly by `t`.
//!
//! The multiplier is evaluated **once at spawn** and applies only to the new
//! particle's `lifetime`; existing particles keep the lifetime they were born
//! with. Voxy has no lifetime jitter, so the result is
//! `emitter.lifetime * multiplier`. Multiple `LifetimeByEmitterSpeed` modules
//! compose multiplicatively in authored order and the final lifetime is
//! clamped to
//! `ParticleEmitter3D::MIN_LIFETIME..=ParticleEmitter3D::MAX_LIFETIME *
//! ParticleModule3D::MAX_LIFETIME_MULTIPLIER` (0.01..=960 seconds), so a zero
//! multiplier still yields a finite, positive lifetime.
//!
//! The measured speed is the magnitude of the same bounded world-space emitter
//! velocity that `InheritVelocity` consumes: the origin delta of the last
//! simulation step divided by its effective simulation-time step and clamped to
//! `ParticleModule3D::MAX_INHERITED_SPEED` (1000 world units/second); it is
//! zero before the first step. `speed_range` is validated up to 10000 like the
//! other speed-driven modules, but values above the inherited-speed clamp can
//! never be reached. Prewarm holds the emitter transform during its pass and
//! measures zero emitter speed, so prewarmed particles use the `speed = 0` end
//! of the mapping. Sub-emitter and trigger-spawned children use the target
//! emitter's measured speed, just like `InheritVelocity`.

use super::*;

/// Spawn-time lifetime for `emitter` at its currently measured velocity.
pub(super) fn spawn_lifetime(emitter: &ParticleEmitter3D, emitter_velocity: Vec3) -> f32 {
    let speed = emitter_velocity.length();
    let mut multiplier = 1.0_f32;
    for module in &emitter.modules {
        if let ParticleModule3D::LifetimeByEmitterSpeed {
            speed_range,
            lifetime_multiplier,
        } = *module
        {
            let amount = module_step::speed_range_fraction(speed, speed_range);
            multiplier *=
                lifetime_multiplier[0] + (lifetime_multiplier[1] - lifetime_multiplier[0]) * amount;
        }
    }
    // Validated modules and lifetimes keep `multiplier` finite; the guard is
    // defensive so a corrupted checkpoint cannot produce a non-finite lifetime.
    if !multiplier.is_finite() {
        return emitter.lifetime;
    }
    (emitter.lifetime * multiplier).clamp(
        ParticleEmitter3D::MIN_LIFETIME,
        ParticleEmitter3D::MAX_LIFETIME * ParticleModule3D::MAX_LIFETIME_MULTIPLIER,
    )
}
