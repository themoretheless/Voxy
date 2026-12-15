//! Deterministic trauma-based camera shake sampling.

/// Trauma decays linearly; amplitude scales with trauma squared.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraShake {
    trauma: f32,
    time: f32,
}

impl CameraShake {
    /// Adds trauma in `[0, 1]`, clamped to one.
    pub fn add(&mut self, amount: f32) {
        if amount.is_finite() && amount > 0.0 {
            self.trauma = (self.trauma + amount).min(1.0);
        }
    }

    /// Advances time and decays trauma. Nonfinite/negative `dt` is ignored.
    pub fn update(&mut self, dt: f32) {
        if !dt.is_finite() || dt < 0.0 {
            return;
        }
        self.time = (self.time + dt).rem_euclid(1_000.0);
        self.trauma = (self.trauma - dt * 1.5).max(0.0);
    }

    /// Deterministic camera-space offset. Zero when trauma reaches zero.
    #[must_use]
    pub fn sample(&self) -> [f32; 3] {
        if self.trauma <= 0.0 {
            return [0.0; 3];
        }
        let amplitude = self.trauma * self.trauma;
        [
            (self.time * 23.3).sin() * 0.12 * amplitude,
            (self.time * 31.7).sin() * 0.10 * amplitude,
            (self.time * 41.1).sin() * 0.12 * amplitude,
        ]
    }

    /// Small deterministic yaw/pitch offsets in radians.
    #[must_use]
    pub fn sample_angles(&self) -> [f32; 2] {
        if self.trauma <= 0.0 {
            return [0.0; 2];
        }
        let amplitude = self.trauma * self.trauma;
        [
            (self.time * 17.3).sin() * 0.12 * amplitude,
            (self.time * 27.1).sin() * 0.08 * amplitude,
        ]
    }

    #[must_use]
    pub fn trauma(&self) -> f32 {
        self.trauma
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.trauma > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trauma_decays_and_sample_is_bounded_and_deterministic() {
        let mut shake = CameraShake::default();
        assert_eq!(shake.sample(), [0.0; 3]);
        shake.add(0.8);
        let sample = shake.sample();
        assert!(sample.iter().all(|value| value.abs() <= 0.12));
        assert_eq!(sample, shake.sample());
        let angles = shake.sample_angles();
        assert!(angles[0].abs() <= 0.12 && angles[1].abs() <= 0.08);
        assert_eq!(angles, shake.sample_angles());
        shake.update(0.1);
        assert!((shake.trauma() - 0.65).abs() < 1e-6);
        shake.update(10.0);
        assert!(!shake.is_active());
        assert_eq!(shake.sample(), [0.0; 3]);
        shake.add(f32::NAN);
        shake.update(f32::NAN);
        assert!(!shake.is_active());
    }
}
