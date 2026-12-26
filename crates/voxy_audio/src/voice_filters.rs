//! Per-voice head-shadow and pinna one-pole filters.

use crate::spatial::{HEAD_SHADOW_FAR_LEFT, head_shadow_cutoff_hz};

/// Magnitude ceiling for restored head-shadow far-ear filter memory.
pub(super) const HEAD_SHADOW_STATE_LIMIT: f64 = 1.0e6;
/// Magnitude ceiling for restored pinna filter memory.
pub(super) const PINNA_STATE_LIMIT: f64 = 1.0e6;
/// Head-shadow far-ear cutoff design ceiling as a fraction of the mixer rate,
/// matching the spatial low-pass Nyquist guard.
pub(super) const HEAD_SHADOW_NYQUIST_RATIO: f32 = 0.45;

/// Far-ear one-pole head-shadow filter for one voice.
///
/// The far ear (the ear opposite the source side) is low-passed with
/// `y[n] = y[n-1] + alpha * (x[n] - y[n-1])`, where
/// `alpha = 1 - exp(-2*pi*fc/rate)` and `fc = head_shadow_cutoff_hz(strength)`
/// (20 kHz at strength 0, 1.5 kHz at strength 1, clamped below Nyquist). The
/// near ear passes through untouched. Strength 0 (or zero ITD) uses no filter
/// object at all, keeping centered/legacy output bit-identical. The one-pole
/// has unity DC gain (a constant far-ear input converges to the same DC as the
/// near ear) and is IIR: a one-shot voice that releases at the end of its
/// bounded ITD drain truncates the remaining far-ear impulse tail.
#[derive(Debug, Clone, Copy)]
pub(super) struct HeadShadowFilter {
    /// Far-ear side code ([`HEAD_SHADOW_FAR_LEFT`] or [`HEAD_SHADOW_FAR_RIGHT`]).
    pub(super) side: u8,
    /// One-pole smoothing coefficient in `(0, 1]`.
    pub(super) alpha: f64,
    /// Previous far-ear output `y[n-1]`.
    pub(super) memory: f64,
}
impl HeadShadowFilter {
    pub(super) fn alpha(rate: u32, strength: f32) -> f64 {
        let cutoff = head_shadow_cutoff_hz(strength).min(rate as f32 * HEAD_SHADOW_NYQUIST_RATIO);
        let omega = 2.0 * std::f64::consts::PI * f64::from(cutoff) / f64::from(rate);
        1.0 - libm::exp(-omega)
    }
    pub(super) fn new(rate: u32, strength: f32, side: u8, memory: f64) -> Self {
        Self {
            side,
            alpha: Self::alpha(rate, strength),
            memory,
        }
    }
    pub(super) fn retune(&mut self, rate: u32, strength: f32) {
        self.alpha = Self::alpha(rate, strength);
    }
    pub(super) fn process(&mut self, sample: [f32; 2]) -> [f32; 2] {
        let far = match self.side {
            HEAD_SHADOW_FAR_LEFT => 0,
            _ => 1,
        };
        let input = f64::from(sample[far]);
        let filtered = self.memory + self.alpha * (input - self.memory);
        let mut out = sample;
        if filtered.is_finite() {
            self.memory = filtered;
            out[far] = filtered as f32;
        } else {
            self.memory = 0.0;
            out[far] = 0.0;
        }
        out
    }
}

/// Deterministic front/back + elevation pinna approximation for one voice.
///
/// Both ears pass through the same bounded one-pole low-pass:
/// `y[n] = y[n-1] + alpha * (x[n] - y[n-1])`, with
/// `alpha = 1 - exp(-2*pi*cutoff/rate)` and `cutoff` clamped below Nyquist.
/// The scene/runtime derives `cutoff` from the listener-relative rear and
/// signed elevation factors (see [`pinna_cutoff_hz`]); level front-hemisphere
/// geometry, coincident sources and non-spatial/listenerless sources create no
/// filter object at all, keeping the existing center/front legacy path
/// bit-identical. This is a bounded spherical-head/pinna approximation, not a
/// measured HRTF dataset: front/back and elevation change the high-frequency
/// spectrum (rear 20 kHz→5 kHz, above 20 kHz→11 kHz, below 20 kHz→6.5 kHz) while
/// DC gain stays one and the near/far ILD/ITD/head-shadow cues remain intact.
#[derive(Debug, Clone, Copy)]
pub(super) struct PinnaFilter {
    /// Requested cutoff in Hz (`0 < cutoff <= PINNA_MAX_CUTOFF_HZ`).
    pub(super) cutoff_hz: f32,
    /// One-pole smoothing coefficient in `(0, 1]`.
    pub(super) alpha: f64,
    /// Previous output `y[n-1]` per ear.
    pub(super) memory: [f64; 2],
}
impl PinnaFilter {
    pub(super) fn alpha(rate: u32, cutoff_hz: f32) -> f64 {
        let cutoff = cutoff_hz.min(rate as f32 * HEAD_SHADOW_NYQUIST_RATIO);
        let omega = 2.0 * std::f64::consts::PI * f64::from(cutoff) / f64::from(rate);
        1.0 - libm::exp(-omega)
    }
    pub(super) fn new(rate: u32, cutoff_hz: f32, memory: [f64; 2]) -> Self {
        Self {
            cutoff_hz,
            alpha: Self::alpha(rate, cutoff_hz),
            memory,
        }
    }
    pub(super) fn retune(&mut self, rate: u32, cutoff_hz: f32) {
        self.cutoff_hz = cutoff_hz;
        self.alpha = Self::alpha(rate, cutoff_hz);
    }
    pub(super) fn reset(&mut self) {
        self.memory = [0.0; 2];
    }
    pub(super) fn process(&mut self, sample: [f32; 2]) -> [f32; 2] {
        let mut out = sample;
        for channel in 0..2 {
            let input = f64::from(sample[channel]);
            let filtered = self.memory[channel] + self.alpha * (input - self.memory[channel]);
            if filtered.is_finite() {
                self.memory[channel] = filtered;
                out[channel] = filtered as f32;
            } else {
                self.memory[channel] = 0.0;
                out[channel] = 0.0;
            }
        }
        out
    }
}
