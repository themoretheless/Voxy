//! Legacy particle RNG draws shared by spawning and spawn-shape sampling.
//!
//! These helpers are the original deterministic LCG stream: every call that
//! consumes a draw keeps the encoding and ordering documented at the spawn
//! sites. `random_range` and the zero-width ranges never draw.

use super::*;

impl ParticleSystem {
    pub(super) fn random_emitter_direction(&mut self, emitter: &ParticleEmitter3D) -> Vec3 {
        let Some(direction) = emitter.direction else {
            return self.random_direction(emitter.spread);
        };
        let axis = Vec3::from_array(direction).normalize_or_zero();
        let half_angle = emitter.cone_angle.unwrap_or(0.0).to_radians();
        if half_angle <= 0.0 {
            return axis;
        }
        let cos_limit = half_angle.cos();
        let cos_theta = cos_limit + (1.0 - cos_limit) * self.random_unit();
        let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
        let phi = self.random_unit() * std::f32::consts::TAU;
        let helper = if axis.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let tangent = axis.cross(helper).normalize_or_zero();
        let bitangent = axis.cross(tangent).normalize_or_zero();
        (axis * cos_theta + (tangent * phi.cos() + bitangent * phi.sin()) * sin_theta)
            .normalize_or_zero()
    }

    fn random_u32(&mut self) -> u32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        self.seed
    }

    pub(super) fn random_unit(&mut self) -> f32 {
        (self.random_u32() >> 8) as f32 / 16_777_216.0
    }

    pub(super) fn random_signed(&mut self) -> f32 {
        self.random_unit() * 2.0 - 1.0
    }

    /// Samples a uniform value in `[min, max]`. A zero-width range (including
    /// the default `0..0`) returns the bound without consuming any RNG draw.
    pub(super) fn random_range(&mut self, min: f32, max: f32) -> f32 {
        if max > min {
            min + self.random_unit() * (max - min)
        } else {
            min
        }
    }

    pub(super) fn random_direction(&mut self, spread: f32) -> Vec3 {
        let theta = self.random_unit() * std::f32::consts::TAU;
        let up = 1.0 - spread * self.random_unit();
        let radial = (1.0 - up * up).max(0.0).sqrt();
        Vec3::new(radial * theta.cos(), up, radial * theta.sin()).normalize_or_zero()
    }
}
