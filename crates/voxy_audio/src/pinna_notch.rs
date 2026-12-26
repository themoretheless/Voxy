//! Front/back spectral notch filter used by mixer voices.

use crate::spatial::{PINNA_NOTCH_CENTER_HZ, PINNA_NOTCH_Q};

/// Magnitude ceiling for restored pinna notch biquad state.
pub(crate) const PINNA_NOTCH_STATE_LIMIT: f64 = 1.0e6;
/// Same Nyquist guard as the head-shadow filter.
const NYQUIST_RATIO: f32 = 0.45;

/// Deterministic front/back spectral notch for one voice (both ears).
///
/// A normalized two-pole peaking notch at [`PINNA_NOTCH_CENTER_HZ`] (clamped
/// below Nyquist), `Q = PINNA_NOTCH_Q`, mixed over dry by `depth`:
/// `out = x + depth * (notch(x) - x)`. Filters are applied to both ears after
/// the pinna low-pass and before gain/bus routing. `depth == 0` (level
/// front/hemisphere) creates no filter object at all, preserving the exact
/// legacy bypass; `depth` is bounded to `[0, 1]` and state is guarded finite.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PinnaNotch {
    /// Mix depth in `(0, 1]`.
    pub(crate) depth: f32,
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    /// Direct-form-II-transposed state `[z1, z2]` per ear.
    pub(crate) state: [[f64; 2]; 2],
}
impl PinnaNotch {
    fn coefficients(rate: u32) -> (f64, f64, f64, f64, f64) {
        let center = PINNA_NOTCH_CENTER_HZ.min(rate as f32 * NYQUIST_RATIO);
        let omega = 2.0 * std::f64::consts::PI * f64::from(center) / f64::from(rate.max(1));
        let alpha = libm::sin(omega) / (2.0 * f64::from(PINNA_NOTCH_Q));
        let a0 = 1.0 + alpha;
        let b0 = 1.0 / a0;
        let b1 = -2.0 * libm::cos(omega) / a0;
        let b2 = b0;
        let a1 = -2.0 * libm::cos(omega) / a0;
        let a2 = (1.0 - alpha) / a0;
        (b0, b1, b2, a1, a2)
    }
    pub(crate) fn new(rate: u32, depth: f32, state: [[f64; 2]; 2]) -> Self {
        let (b0, b1, b2, a1, a2) = Self::coefficients(rate);
        Self {
            depth,
            b0,
            b1,
            b2,
            a1,
            a2,
            state,
        }
    }
    pub(crate) fn retune(&mut self, rate: u32, depth: f32) {
        let (b0, b1, b2, a1, a2) = Self::coefficients(rate);
        self.depth = depth;
        self.b0 = b0;
        self.b1 = b1;
        self.b2 = b2;
        self.a1 = a1;
        self.a2 = a2;
    }
    pub(crate) fn reset(&mut self) {
        self.state = [[0.0; 2]; 2];
    }
    pub(crate) fn process(&mut self, sample: [f32; 2]) -> [f32; 2] {
        let mut out = sample;
        for channel in 0..2 {
            let input = f64::from(sample[channel]);
            let [z1, z2] = self.state[channel];
            let filtered = self.b0 * input + z1;
            let next_z1 = self.b1 * input - self.a1 * filtered + z2;
            let next_z2 = self.b2 * input - self.a2 * filtered;
            if filtered.is_finite()
                && next_z1.is_finite()
                && next_z2.is_finite()
                && next_z1.abs() <= PINNA_NOTCH_STATE_LIMIT
                && next_z2.abs() <= PINNA_NOTCH_STATE_LIMIT
            {
                self.state[channel] = [next_z1, next_z2];
                let mixed = input + f64::from(self.depth) * (filtered - input);
                out[channel] = mixed as f32;
            } else {
                self.state[channel] = [0.0; 2];
                out[channel] = 0.0;
            }
        }
        out
    }
}
