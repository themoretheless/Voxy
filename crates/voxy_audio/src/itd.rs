//! Per-ear fractional interaural time delay lines.

use crate::reverb::{base64_decode, base64_encode};
use crate::{AudioError, MAX_INTERAURAL_DELAY_SECONDS};

/// Magnitude ceiling for restored ITD delay-line samples. Clip samples are
/// bounded to `[-1, 1]` and the low-pass is numerically guarded, so legitimate
/// delay history stays far below this limit while corrupted values are rejected.
const ITD_STATE_LIMIT: f32 = 1.0e6;

/// Per-ear fractional ITD delay lines for one voice.
///
/// The delay is relative: the leading ear reads with zero delay (its samples
/// are still written to history so later retunes stay continuous), and the
/// lagging ear is delayed by `d = min(|itd| * rate, round(0.001 * rate))`
/// samples using linear interpolation:
///
/// `y[n] = (1 - f) * x[n - floor(d)] + f * x[n - floor(d) - 1]`, `f = d - floor(d)`
///
/// `d == 0` returns the current sample unchanged and exact integer taps
/// (`f == 0`, including a one-sample delay) return the ring sample with no
/// interpolation arithmetic, so zero/one-sample legacy paths remain bit-exact.
/// Positive ITD means the source is to the listener's right, so the right ear
/// leads and the left ear is delayed; negative ITD reverses the ears. This is a
/// causal relative delay (no lookahead), matching [`woodworth_itd_seconds`].
#[derive(Debug)]
pub(crate) struct ItdDelay {
    left: Vec<f32>,
    right: Vec<f32>,
    /// Next slot to overwrite in both rings; ring length is `max delay + 1`.
    write: usize,
    /// Per-ear fractional delays in samples `[left, right]` (0 for leading ear).
    delays: [f32; 2],
}
impl ItdDelay {
    /// Ring length: the largest admitted delay plus one so reading
    /// `max_delay` samples back never aliases the slot being written.
    pub(crate) fn capacity(rate: u32) -> usize {
        itd_max_delay_samples(rate) + 1
    }
    pub(crate) fn ear_delays(itd: f32, rate: u32) -> [f32; 2] {
        let samples = itd_delay_samples(itd, rate);
        if itd > 0.0 {
            [samples, 0.0]
        } else if itd < 0.0 {
            [0.0, samples]
        } else {
            [0.0, 0.0]
        }
    }
    pub(crate) fn new(rate: u32, itd: f32) -> Self {
        let capacity = Self::capacity(rate);
        Self {
            left: vec![0.0; capacity],
            right: vec![0.0; capacity],
            write: 0,
            delays: Self::ear_delays(itd, rate),
        }
    }
    /// Updates the per-ear delays without clearing history. Only valid between
    /// nonzero ITDs at the fixed mixer rate; zero ITD releases the lines.
    pub(crate) fn retune(&mut self, rate: u32, itd: f32) {
        self.delays = Self::ear_delays(itd, rate);
    }
    pub(crate) fn reset(&mut self) {
        self.left.fill(0.0);
        self.right.fill(0.0);
        self.write = 0;
    }
    pub(crate) fn process(&mut self, sample: [f32; 2]) -> [f32; 2] {
        let length = self.left.len();
        let out = [
            delayed_sample(&mut self.left, self.write, self.delays[0], sample[0]),
            delayed_sample(&mut self.right, self.write, self.delays[1], sample[1]),
        ];
        self.write = (self.write + 1) % length;
        out
    }
    /// Canonical base64 of little-endian f32 history rotated oldest-to-newest
    /// per ear (`left` then `right`), matching ring length at the mixer rate.
    pub(crate) fn checkpoint(&self) -> Result<String, AudioError> {
        let length = self.left.len();
        let mut bytes = Vec::with_capacity(length * 2 * 4);
        for ring in [&self.left, &self.right] {
            for index in 0..length {
                let value = ring[(self.write + index) % length];
                if !value.is_finite() || value.abs() > ITD_STATE_LIMIT {
                    return Err(AudioError::InvalidFormat);
                }
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        Ok(base64_encode(&bytes))
    }
    /// Restores canonical oldest-to-newest history at `write = 0` for a nonzero
    /// ITD; the stored length must match this mixer rate's ring length.
    pub(crate) fn prepare(rate: u32, itd: f32, state: &str) -> Result<Self, AudioError> {
        let capacity = Self::capacity(rate);
        let bytes = base64_decode(state)?;
        if bytes.len() != capacity * 2 * 4 {
            return Err(AudioError::InvalidFormat);
        }
        let mut rings = [Vec::with_capacity(capacity), Vec::with_capacity(capacity)];
        for (ear, ring) in rings.iter_mut().enumerate() {
            let start = ear * capacity * 4;
            for chunk in bytes[start..start + capacity * 4].chunks_exact(4) {
                let value = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                if !value.is_finite() || value.abs() > ITD_STATE_LIMIT {
                    return Err(AudioError::InvalidFormat);
                }
                ring.push(value);
            }
        }
        let [left, right] = rings;
        Ok(Self {
            left,
            right,
            write: 0,
            delays: Self::ear_delays(itd, rate),
        })
    }
}
/// Largest admitted per-ear delay in samples (the ring's last tap/guard slot):
/// `round(0.001 * rate)`. The ring length is this plus one.
pub(crate) fn itd_max_delay_samples(rate: u32) -> usize {
    (MAX_INTERAURAL_DELAY_SECONDS * rate as f32).round() as usize
}
/// One-shot drain frames needed to flush the lagging ear: `ceil(d)` for the
/// snapped/clamped `d = itd_delay_samples(itd, rate)` (exact integer tap `d == 1`
/// needs one frame; `d == 0` needs none). Bounded by [`itd_max_delay_samples`].
pub(crate) fn itd_tail_samples(itd: f32, rate: u32) -> usize {
    let delay = itd_delay_samples(itd, rate);
    if delay <= 0.0 {
        0
    } else {
        delay.ceil() as usize
    }
}
/// Per-ear fractional delay in samples for `itd` at `rate`: clamped to the
/// ring's representable maximum `round(0.001 * rate)` (exact for 48/96/192 kHz;
/// e.g. 44.1 kHz clamps 44.1 -> 44) and normalized to an exact integer when it
/// lies within `1e-4` sample of one, so intended zero/one/integer-sample taps
/// take the exact legacy tap path despite f32 seconds->samples rounding.
pub(crate) fn itd_delay_samples(itd: f32, rate: u32) -> f32 {
    let max_delay = itd_max_delay_samples(rate) as f32;
    let raw = (itd.abs() * rate as f32).min(max_delay);
    if raw <= 0.0 {
        return 0.0;
    }
    let nearest = raw.round();
    if (raw - nearest).abs() <= 1e-4 {
        nearest
    } else {
        raw
    }
}
/// Writes `sample` into `ring[write]` and returns the per-ear delayed value at
/// fractional `delay` samples. Zero delay returns the sample and exact integer
/// delays return the ring tap directly (both bit-exact legacy paths); only
/// fractional delays perform linear interpolation.
pub(crate) fn delayed_sample(ring: &mut [f32], write: usize, delay: f32, sample: f32) -> f32 {
    let length = ring.len();
    if delay <= 0.0 {
        ring[write] = sample;
        return sample;
    }
    let base = delay.floor();
    let fraction = delay - base;
    let index0 = base as usize;
    if fraction == 0.0 || index0 + 1 >= length {
        let read0 = (write + length - index0) % length;
        ring[write] = sample;
        return ring[read0];
    }
    let read0 = (write + length - index0) % length;
    let read1 = (write + length - (index0 + 1)) % length;
    ring[write] = sample;
    let x0 = ring[read0];
    let x1 = ring[read1];
    (1.0 - fraction) * x0 + fraction * x1
}
