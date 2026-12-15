//! Bounded stereo Schroeder reverb network with optional pre-delay and one-pole
//! HF damping plus serialized delay/pre-delay/filter-memory state.
use crate::AudioError;

/// Minimum supported reverb RT60 in seconds.
pub const REVERB_MIN_RT60_SECONDS: f32 = 0.01;
/// Maximum supported reverb RT60 in seconds.
pub const REVERB_MAX_RT60_SECONDS: f32 = 10.0;
/// Highest mixer sample rate for which reverb state is admitted.
pub const REVERB_MAX_SAMPLE_RATE: u32 = 192_000;
/// Highest HF-damping coefficient in `[0, 1]`.
pub const REVERB_MAX_DAMPING: f32 = 1.0;
/// Highest wet pre-delay in seconds.
pub const REVERB_MAX_PRE_DELAY_SECONDS: f32 = 0.25;

/// Magnitude ceiling for restored delay-buffer samples. Input samples are bounded
/// to `[-1, 1]` and feedback stays below one, so legitimate history stays far below
/// this limit while corrupted huge values are rejected.
const REVERB_STATE_LIMIT: f32 = 1.0e6;
/// Comb delay tunings in samples at 44.1 kHz.
const COMB_DELAYS_REFERENCE: [usize; 4] = [893, 950, 1022, 1085];
/// All-pass delay tunings in samples at 44.1 kHz.
const ALLPASS_DELAYS_REFERENCE: [usize; 2] = [445, 353];
/// Right-channel delay offset in samples at 44.1 kHz for stereo decorrelation.
const STEREO_SPREAD_REFERENCE: usize = 23;
const REFERENCE_SAMPLE_RATE: f64 = 44_100.0;
const ALLPASS_FEEDBACK: f32 = 0.5;
const COMB_OUTPUT_SCALE: f32 = 0.25;
/// One-pole low-pass pole at `damping == 1`. Keeping the pole below one preserves
/// a finite DC loop gain (low-frequency RT60 stays governed by `rt60`) while
/// strongly attenuating high frequencies.
const REVERB_DAMPING_POLE_MAX: f32 = 0.8;

/// RT60, wet mix, pre-delay and HF damping for the mixer's stereo reverb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReverbSettings {
    /// Reverberation time in seconds used to derive comb feedback gains.
    pub rt60_seconds: f32,
    /// Wet mix in `[0, 1]`; `0.0` is an exact dry-only bypass.
    pub wet: f32,
    /// High-frequency damping in `[0, 1]`. `0.0` is an exact bit-identical
    /// bypass of the undamped comb network; larger values apply a one-pole
    /// low-pass in each comb feedback path (`a = 0.8 * damping`,
    /// `h[n] = (1 - a) * y[n] + a * h[n-1]`) so high frequencies decay faster
    /// while DC loop gain (and thus low-frequency RT60) stays unchanged.
    pub damping: f32,
    /// Wet pre-delay in seconds in `[0, 0.25]`. `0.0` feeds the comb network
    /// directly (exact legacy path); larger values delay only the wet input by
    /// `round(pre_delay * rate)` samples (at least one) while the dry path and
    /// comb-feedback RT60 stay unchanged.
    pub pre_delay: f32,
}
impl ReverbSettings {
    /// Whether these settings fit the documented ranges and supported mixer rate.
    #[must_use]
    pub fn valid_for_rate(&self, sample_rate: u32) -> bool {
        self.rt60_seconds.is_finite()
            && (REVERB_MIN_RT60_SECONDS..=REVERB_MAX_RT60_SECONDS).contains(&self.rt60_seconds)
            && self.wet.is_finite()
            && (0.0..=1.0).contains(&self.wet)
            && self.damping.is_finite()
            && (0.0..=REVERB_MAX_DAMPING).contains(&self.damping)
            && self.pre_delay.is_finite()
            && (0.0..=REVERB_MAX_PRE_DELAY_SECONDS).contains(&self.pre_delay)
            && (1..=REVERB_MAX_SAMPLE_RATE).contains(&sample_rate)
    }
}
pub(crate) fn validate_settings(
    settings: ReverbSettings,
    sample_rate: u32,
) -> Result<(), AudioError> {
    if settings.valid_for_rate(sample_rate) {
        Ok(())
    } else {
        Err(AudioError::InvalidFormat)
    }
}
fn delay_samples(reference: usize, rate: u32) -> usize {
    (((reference as f64) * f64::from(rate) / REFERENCE_SAMPLE_RATE).round() as usize).max(1)
}
fn feedback_for(delay: usize, rate: u32, rt60_seconds: f32) -> f32 {
    let delay_seconds = delay as f64 / f64::from(rate);
    let feedback = 10.0_f64.powf(-3.0 * delay_seconds / f64::from(rt60_seconds));
    feedback.clamp(0.0, 0.9999) as f32
}
fn damping_pole_for(damping: f32) -> f32 {
    damping * REVERB_DAMPING_POLE_MAX
}
/// Pre-delay ring length in samples: `round(pre_delay * rate)`, at least one
/// sample for any positive delay. Bounded to 48,000 samples/channel at 192 kHz
/// and `pre_delay <= 0.25`; zero means the exact legacy direct path.
fn pre_delay_samples(rate: u32, pre_delay: f32) -> usize {
    if pre_delay <= 0.0 {
        return 0;
    }
    ((f64::from(pre_delay) * f64::from(rate)).round() as usize).clamp(1, 48_000)
}

#[derive(Debug)]
pub(crate) struct Reverb {
    rate: u32,
    settings: ReverbSettings,
    channels: [ReverbChannel; 2],
}
#[derive(Debug)]
struct ReverbChannel {
    pre_delay: Option<PreDelay>,
    combs: [Comb; 4],
    allpasses: [AllPass; 2],
}
#[derive(Debug)]
struct PreDelay {
    buffer: Vec<f32>,
    index: usize,
}
impl PreDelay {
    fn new(delay: usize) -> Self {
        Self {
            buffer: vec![0.0; delay],
            index: 0,
        }
    }
    fn process(&mut self, input: f32) -> f32 {
        let output = self.buffer[self.index];
        self.buffer[self.index] = input;
        self.index += 1;
        if self.index == self.buffer.len() {
            self.index = 0;
        }
        output
    }
    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.index = 0;
    }
}
#[derive(Debug)]
struct Comb {
    buffer: Vec<f32>,
    index: usize,
    feedback: f32,
    damping_pole: f32,
    /// One-pole low-pass memory in the feedback path; always zero when damping is 0.
    filter: f32,
}
impl Comb {
    fn new(delay: usize, feedback: f32, damping_pole: f32) -> Self {
        Self {
            buffer: vec![0.0; delay],
            index: 0,
            feedback,
            damping_pole,
            filter: 0.0,
        }
    }
    fn process(&mut self, input: f32) -> f32 {
        let output = self.buffer[self.index];
        let fed_back = if self.damping_pole == 0.0 {
            // Exact legacy arithmetic for damping == 0.
            output * self.feedback
        } else {
            self.filter = output * (1.0 - self.damping_pole) + self.filter * self.damping_pole;
            self.filter * self.feedback
        };
        self.buffer[self.index] = input + fed_back;
        self.index += 1;
        if self.index == self.buffer.len() {
            self.index = 0;
        }
        output
    }
}
#[derive(Debug)]
struct AllPass {
    buffer: Vec<f32>,
    index: usize,
}
impl AllPass {
    fn new(delay: usize) -> Self {
        Self {
            buffer: vec![0.0; delay],
            index: 0,
        }
    }
    fn process(&mut self, input: f32) -> f32 {
        let buffered = self.buffer[self.index];
        let output = -input + buffered;
        self.buffer[self.index] = input + buffered * ALLPASS_FEEDBACK;
        self.index += 1;
        if self.index == self.buffer.len() {
            self.index = 0;
        }
        output
    }
}
impl Reverb {
    pub(crate) fn new(settings: ReverbSettings, rate: u32) -> Result<Self, AudioError> {
        validate_settings(settings, rate)?;
        Ok(Self::with_settings(settings, rate))
    }
    fn with_settings(settings: ReverbSettings, rate: u32) -> Self {
        let spread = delay_samples(STEREO_SPREAD_REFERENCE, rate);
        let damping_pole = damping_pole_for(settings.damping);
        let pre_delay = pre_delay_samples(rate, settings.pre_delay);
        let channels = std::array::from_fn(|channel| {
            let offset = if channel == 0 { 0 } else { spread };
            let combs = COMB_DELAYS_REFERENCE.map(|reference| {
                let delay = delay_samples(reference, rate) + offset;
                Comb::new(
                    delay,
                    feedback_for(delay, rate, settings.rt60_seconds),
                    damping_pole,
                )
            });
            let allpasses = ALLPASS_DELAYS_REFERENCE
                .map(|reference| AllPass::new(delay_samples(reference, rate) + offset));
            ReverbChannel {
                pre_delay: (pre_delay > 0).then(|| PreDelay::new(pre_delay)),
                combs,
                allpasses,
            }
        });
        Self {
            rate,
            settings,
            channels,
        }
    }
    pub(crate) fn settings(&self) -> ReverbSettings {
        self.settings
    }
    pub(crate) fn wet(&self) -> f32 {
        self.settings.wet
    }
    /// Keeps delay history across RT60/wet/damping changes; entering bypass resets
    /// it. Damping changes retune the per-comb low-pass pole and preserve existing
    /// filter memory while damping stays nonzero; setting damping to zero clears
    /// that memory and uses the legacy arithmetic branch. Changing `pre_delay`
    /// resizes/clears only the wet pre-delay ring (comb/allpass history is kept);
    /// changing RT60/wet/damping with the same pre-delay keeps pre-delay history
    /// too. Existing delay history is retained across retune, so only a fresh
    /// damping=0/pre_delay=0 run is bit-identical to a legacy run.
    pub(crate) fn retune(&mut self, settings: ReverbSettings) -> Result<(), AudioError> {
        validate_settings(settings, self.rate)?;
        if self.settings == settings {
            return Ok(());
        }
        self.settings = settings;
        let damping_pole = damping_pole_for(settings.damping);
        let pre_delay = pre_delay_samples(self.rate, settings.pre_delay);
        for channel in &mut self.channels {
            for comb in &mut channel.combs {
                comb.feedback = feedback_for(comb.buffer.len(), self.rate, settings.rt60_seconds);
                comb.damping_pole = damping_pole;
                if damping_pole == 0.0 {
                    comb.filter = 0.0;
                }
            }
            match (
                pre_delay,
                channel.pre_delay.as_ref().map(|ring| ring.buffer.len()),
            ) {
                (0, _) => channel.pre_delay = None,
                (len, Some(current)) if current == len => {}
                (len, _) => channel.pre_delay = Some(PreDelay::new(len)),
            }
        }
        if settings.wet == 0.0 {
            self.reset();
        }
        Ok(())
    }
    pub(crate) fn reset(&mut self) {
        for channel in &mut self.channels {
            if let Some(pre_delay) = &mut channel.pre_delay {
                pre_delay.reset();
            }
            for comb in &mut channel.combs {
                comb.buffer.fill(0.0);
                comb.index = 0;
                comb.filter = 0.0;
            }
            for allpass in &mut channel.allpasses {
                allpass.buffer.fill(0.0);
                allpass.index = 0;
            }
        }
    }
    pub(crate) fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        let mut output = [0.0_f32; 2];
        for (index, sample) in input.into_iter().enumerate() {
            let channel = &mut self.channels[index];
            let input = match &mut channel.pre_delay {
                Some(pre_delay) => pre_delay.process(sample),
                None => sample,
            };
            let mut wet = 0.0_f32;
            for comb in &mut channel.combs {
                wet += comb.process(input);
            }
            wet *= COMB_OUTPUT_SCALE;
            for allpass in &mut channel.allpasses {
                wet = allpass.process(wet);
            }
            output[index] = wet;
        }
        if output[0].is_finite() && output[1].is_finite() {
            output
        } else {
            self.reset();
            [0.0; 2]
        }
    }
    pub(crate) fn state_len(&self) -> usize {
        self.channels
            .iter()
            .map(|channel| {
                channel
                    .combs
                    .iter()
                    .map(|comb| comb.buffer.len())
                    .sum::<usize>()
                    + channel
                        .allpasses
                        .iter()
                        .map(|allpass| allpass.buffer.len())
                        .sum::<usize>()
            })
            .sum()
    }
    fn filter_state_len(&self) -> usize {
        self.channels
            .iter()
            .map(|channel| channel.combs.len())
            .sum()
    }
    fn pre_delay_state_len(&self) -> usize {
        self.channels
            .iter()
            .filter_map(|channel| channel.pre_delay.as_ref())
            .map(|pre_delay| pre_delay.buffer.len())
            .sum()
    }
    fn push_rotated(buffer: &[f32], index: usize, bytes: &mut Vec<u8>) {
        for offset in 0..buffer.len() {
            let value = buffer[(index + offset) % buffer.len()];
            bytes.extend_from_slice(&value.to_bits().to_le_bytes());
        }
    }
    /// Canonical base64 of the delay buffers rotated so the current read index is
    /// 0. When pre-delay is nonzero, per-channel pre-delay rings follow the delay
    /// buffers; when damping is nonzero, the per-comb one-pole filter memories
    /// follow. `pre_delay == 0 && damping == 0` emits the legacy delay-only
    /// format, and `pre_delay == 0` with damping emits the legacy damping-extended
    /// format.
    pub(crate) fn encode_state(&self) -> String {
        let with_filters = self.settings.damping > 0.0;
        let pre_delay_len = self.pre_delay_state_len();
        let filter_len = if with_filters {
            self.filter_state_len()
        } else {
            0
        };
        let mut bytes = Vec::with_capacity((self.state_len() + pre_delay_len + filter_len) * 4);
        for channel in &self.channels {
            for comb in &channel.combs {
                Self::push_rotated(&comb.buffer, comb.index, &mut bytes);
            }
            for allpass in &channel.allpasses {
                Self::push_rotated(&allpass.buffer, allpass.index, &mut bytes);
            }
        }
        if pre_delay_len > 0 {
            for channel in &self.channels {
                if let Some(pre_delay) = &channel.pre_delay {
                    Self::push_rotated(&pre_delay.buffer, pre_delay.index, &mut bytes);
                }
            }
        }
        if with_filters {
            for channel in &self.channels {
                for comb in &channel.combs {
                    bytes.extend_from_slice(&comb.filter.to_bits().to_le_bytes());
                }
            }
        }
        base64_encode(&bytes)
    }
    /// Restores a canonical encoded state. `wet == 0.0` requires an empty state.
    /// With `pre_delay == 0`, legacy delay-only (damping 0) and damping-extended
    /// states restore exactly as before; states carrying a pre-delay ring are
    /// rejected. With `pre_delay > 0`, the state must contain delay buffers,
    /// pre-delay rings and (when damping is nonzero) filter memories; legacy
    /// states are rejected because the wire's pre-delay must match the state.
    /// Every restored sample must be finite and bounded by [`REVERB_STATE_LIMIT`].
    pub(crate) fn restore_state(&mut self, state: &str) -> Result<(), AudioError> {
        if self.settings.wet == 0.0 {
            if !state.is_empty() {
                return Err(AudioError::InvalidFormat);
            }
            self.reset();
            return Ok(());
        }
        let bytes = base64_decode(state)?;
        let delay_bytes = self.state_len() * 4;
        let pre_delay_state_len = self.pre_delay_state_len();
        let pre_delay_bytes = pre_delay_state_len * 4;
        let filter_bytes = self.filter_state_len() * 4;
        let with_filters = self.settings.damping > 0.0;
        let expected = if self.settings.pre_delay > 0.0 {
            if pre_delay_state_len == 0 {
                return Err(AudioError::InvalidFormat);
            }
            delay_bytes + pre_delay_bytes + if with_filters { filter_bytes } else { 0 }
        } else if with_filters {
            delay_bytes + filter_bytes
        } else {
            delay_bytes
        };
        if bytes.len() != expected {
            return Err(AudioError::InvalidFormat);
        }
        let mut values = Vec::with_capacity(bytes.len() / 4);
        for chunk in bytes.chunks_exact(4) {
            let bits = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            let value = f32::from_bits(bits);
            if !value.is_finite() || value.abs() > REVERB_STATE_LIMIT {
                return Err(AudioError::InvalidFormat);
            }
            values.push(value);
        }
        let mut cursor = 0;
        for channel in &mut self.channels {
            for comb in &mut channel.combs {
                let len = comb.buffer.len();
                comb.buffer.copy_from_slice(&values[cursor..cursor + len]);
                comb.index = 0;
                cursor += len;
            }
            for allpass in &mut channel.allpasses {
                let len = allpass.buffer.len();
                allpass
                    .buffer
                    .copy_from_slice(&values[cursor..cursor + len]);
                allpass.index = 0;
                cursor += len;
            }
        }
        if pre_delay_state_len > 0 {
            for channel in &mut self.channels {
                let Some(pre_delay) = channel.pre_delay.as_mut() else {
                    return Err(AudioError::InvalidFormat);
                };
                let len = pre_delay.buffer.len();
                pre_delay
                    .buffer
                    .copy_from_slice(&values[cursor..cursor + len]);
                pre_delay.index = 0;
                cursor += len;
            }
        }
        for channel in &mut self.channels {
            for comb in &mut channel.combs {
                comb.filter = if with_filters {
                    let value = values[cursor];
                    cursor += 1;
                    value
                } else {
                    0.0
                };
            }
        }
        if cursor != values.len() {
            return Err(AudioError::InvalidFormat);
        }
        Ok(())
    }
}

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        out.push(BASE64_ALPHABET[usize::from(first >> 2)] as char);
        out.push(BASE64_ALPHABET[usize::from((first & 0x03) << 4 | second >> 4)] as char);
        if chunk.len() > 1 {
            out.push(BASE64_ALPHABET[usize::from((second & 0x0f) << 2 | third >> 6)] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(BASE64_ALPHABET[usize::from(third & 0x3f)] as char);
        } else {
            out.push('=');
        }
    }
    out
}
fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}
pub(crate) fn base64_decode(text: &str) -> Result<Vec<u8>, AudioError> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return Err(AudioError::InvalidFormat);
    }
    let total = bytes.len() / 4;
    let mut out = Vec::with_capacity(total * 3);
    for (index, chunk) in bytes.chunks_exact(4).enumerate() {
        let last = index + 1 == total;
        let mut values = [0_u8; 4];
        let mut padding = 0_usize;
        for (slot, &byte) in values.iter_mut().zip(chunk) {
            if byte == b'=' {
                if !last {
                    return Err(AudioError::InvalidFormat);
                }
                padding += 1;
                *slot = 0;
            } else {
                if padding > 0 {
                    return Err(AudioError::InvalidFormat);
                }
                *slot = base64_value(byte).ok_or(AudioError::InvalidFormat)?;
            }
        }
        if padding > 2 {
            return Err(AudioError::InvalidFormat);
        }
        out.push((values[0] << 2) | (values[1] >> 4));
        if padding < 2 {
            out.push((values[1] << 4) | (values[2] >> 2));
        }
        if padding < 1 {
            out.push((values[2] << 6) | values[3]);
        }
    }
    if base64_encode(&out) != text {
        return Err(AudioError::InvalidFormat);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn base64_roundtrips_and_rejects_noncanonical_text() {
        for input in [
            &b""[..],
            &b"f"[..],
            &b"fo"[..],
            &b"foo"[..],
            &b"foob"[..],
            &b"fooba"[..],
            &b"foobar"[..],
        ] {
            let encoded = base64_encode(input);
            assert_eq!(base64_decode(&encoded).unwrap(), input);
        }
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        for invalid in ["Zg", "Zg=", "Zg===", "Zm9v=", "Zm9!", "Zg==AAAA", "Zh=="] {
            assert_eq!(base64_decode(invalid), Err(AudioError::InvalidFormat));
        }
    }
    #[test]
    fn reverb_state_roundtrip_preserves_history_and_validates_bounds() {
        let settings = ReverbSettings {
            rt60_seconds: 0.8,
            wet: 0.5,
            damping: 0.0,
            pre_delay: 0.0,
        };
        let mut original = Reverb::new(settings, 48_000).unwrap();
        for index in 0..64 {
            original.process([index as f32 / 64.0, -index as f32 / 64.0]);
        }
        let state = original.encode_state();
        assert!(!state.is_empty());
        let mut restored = Reverb::new(settings, 48_000).unwrap();
        restored.restore_state(&state).unwrap();
        let mut a = original;
        let mut b = restored;
        for index in 0..32 {
            let input = [index as f32 / 32.0, 1.0 - index as f32 / 32.0];
            assert_eq!(
                a.process(input).map(f32::to_bits),
                b.process(input).map(f32::to_bits)
            );
        }
        // Noncanonical, wrong-length, nonfinite and huge finite histories are rejected.
        for bad in ["!!!", "AAAA", &state[..state.len() - 4]] {
            assert_eq!(b.restore_state(bad), Err(AudioError::InvalidFormat));
        }
        let mut bytes = base64_decode(&state).unwrap();
        bytes[..4].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        assert_eq!(
            b.restore_state(&base64_encode(&bytes)),
            Err(AudioError::InvalidFormat)
        );
        bytes[..4].copy_from_slice(&f32::MAX.to_bits().to_le_bytes());
        assert_eq!(
            b.restore_state(&base64_encode(&bytes)),
            Err(AudioError::InvalidFormat)
        );
    }

    #[test]
    fn reverb_damping_zero_matches_legacy_network_bit_exactly() {
        struct LegacyComb {
            buffer: Vec<f32>,
            index: usize,
            feedback: f32,
        }
        impl LegacyComb {
            fn process(&mut self, input: f32) -> f32 {
                let output = self.buffer[self.index];
                self.buffer[self.index] = input + output * self.feedback;
                self.index = (self.index + 1) % self.buffer.len();
                output
            }
        }
        struct LegacyAllPass {
            buffer: Vec<f32>,
            index: usize,
        }
        impl LegacyAllPass {
            fn process(&mut self, input: f32) -> f32 {
                let buffered = self.buffer[self.index];
                let output = -input + buffered;
                self.buffer[self.index] = input + buffered * ALLPASS_FEEDBACK;
                self.index = (self.index + 1) % self.buffer.len();
                output
            }
        }
        let settings = ReverbSettings {
            rt60_seconds: 0.8,
            wet: 0.5,
            damping: 0.0,
            pre_delay: 0.0,
        };
        let input: Vec<[f32; 2]> = (0..4_096)
            .map(|index| {
                let sample = (index as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.4;
                [sample, -0.5 * sample]
            })
            .collect();
        let spread = delay_samples(STEREO_SPREAD_REFERENCE, 48_000);
        let mut channels: Vec<(Vec<LegacyComb>, Vec<LegacyAllPass>)> = (0..2)
            .map(|channel| {
                let offset = if channel == 0 { 0 } else { spread };
                let combs = COMB_DELAYS_REFERENCE
                    .iter()
                    .map(|&reference| {
                        let delay = delay_samples(reference, 48_000) + offset;
                        LegacyComb {
                            buffer: vec![0.0; delay],
                            index: 0,
                            feedback: feedback_for(delay, 48_000, settings.rt60_seconds),
                        }
                    })
                    .collect();
                let allpasses = ALLPASS_DELAYS_REFERENCE
                    .iter()
                    .map(|&reference| LegacyAllPass {
                        buffer: vec![0.0; delay_samples(reference, 48_000) + offset],
                        index: 0,
                    })
                    .collect();
                (combs, allpasses)
            })
            .collect();
        let expected: Vec<[f32; 2]> = input
            .iter()
            .map(|frame| {
                std::array::from_fn(|channel| {
                    let (combs, allpasses) = &mut channels[channel];
                    let mut wet = 0.0_f32;
                    for comb in combs {
                        wet += comb.process(frame[channel]);
                    }
                    wet *= COMB_OUTPUT_SCALE;
                    for allpass in allpasses {
                        wet = allpass.process(wet);
                    }
                    wet
                })
            })
            .collect();
        let mut reverb = Reverb::new(settings, 48_000).unwrap();
        let actual: Vec<[f32; 2]> = input.iter().map(|frame| reverb.process(*frame)).collect();
        assert_eq!(
            actual
                .iter()
                .flatten()
                .map(|value| value.to_bits())
                .collect::<Vec<_>>(),
            expected
                .iter()
                .flatten()
                .map(|value| value.to_bits())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn reverb_damping_state_roundtrip_is_bit_exact_and_bounded() {
        let settings = ReverbSettings {
            rt60_seconds: 0.8,
            wet: 0.5,
            damping: 0.6,
            pre_delay: 0.0,
        };
        let mut original = Reverb::new(settings, 48_000).unwrap();
        for index in 0..256 {
            let sample = (index as f32 / 256.0) * 0.6;
            original.process([sample, -sample]);
        }
        let state = original.encode_state();
        let bytes = base64_decode(&state).unwrap();
        assert_eq!(
            bytes.len(),
            (original.state_len() + original.filter_state_len()) * 4
        );
        let mut restored = Reverb::new(settings, 48_000).unwrap();
        restored.restore_state(&state).unwrap();
        for index in 0..256 {
            let sample = (index as f32 / 256.0) * 0.6;
            assert_eq!(
                original.process([sample, -sample]).map(f32::to_bits),
                restored.process([sample, -sample]).map(f32::to_bits)
            );
        }
        // A legacy delay-only state cannot carry nonzero damping.
        let legacy = base64_encode(&bytes[..original.state_len() * 4]);
        let mut damped = Reverb::new(settings, 48_000).unwrap();
        assert_eq!(
            damped.restore_state(&legacy),
            Err(AudioError::InvalidFormat)
        );
        // Undamped state is delay-only; extended state cannot masquerade as undamped.
        let undamped = ReverbSettings {
            damping: 0.0,
            pre_delay: 0.0,
            ..settings
        };
        let mut zero = Reverb::new(undamped, 48_000).unwrap();
        let zero_state = zero.encode_state();
        assert_eq!(
            base64_decode(&zero_state).unwrap().len(),
            original.state_len() * 4
        );
        assert_eq!(zero.restore_state(&state), Err(AudioError::InvalidFormat));
        // Tampered filter memory and truncated states are rejected.
        for bad_value in [f32::NAN, f32::MAX] {
            let mut corrupted = bytes.clone();
            let last = corrupted.len() - 4;
            corrupted[last..].copy_from_slice(&bad_value.to_bits().to_le_bytes());
            let mut target = Reverb::new(settings, 48_000).unwrap();
            assert_eq!(
                target.restore_state(&base64_encode(&corrupted)),
                Err(AudioError::InvalidFormat)
            );
        }
        let mut target = Reverb::new(settings, 48_000).unwrap();
        assert_eq!(
            target.restore_state(&base64_encode(&bytes[..bytes.len() - 4])),
            Err(AudioError::InvalidFormat)
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers impulse shift, pre-delay+damping state roundtrip, legacy/tamper and retune"
    )]
    fn reverb_pre_delay_shifts_impulse_and_roundtrips_state() {
        let rate = 48_000_u32;
        let base_settings = ReverbSettings {
            rt60_seconds: 0.5,
            wet: 1.0,
            damping: 0.0,
            pre_delay: 0.0,
        };
        let delay_seconds = 0.02_f32;
        let delay = pre_delay_samples(rate, delay_seconds);
        assert_eq!(delay, 960);
        let delayed_settings = ReverbSettings {
            pre_delay: delay_seconds,
            ..base_settings
        };
        let mut base = Reverb::new(base_settings, rate).unwrap();
        let mut delayed = Reverb::new(delayed_settings, rate).unwrap();
        let mut base_out = Vec::with_capacity(4_096);
        let mut delayed_out = Vec::with_capacity(4_096);
        for index in 0..4_096 {
            let frame = if index == 0 { [0.5, -0.5] } else { [0.0, 0.0] };
            base_out.push(base.process(frame));
            delayed_out.push(delayed.process(frame));
        }
        let onset = base_out
            .iter()
            .position(|frame| frame.iter().any(|sample| *sample != 0.0))
            .expect("legacy reverb impulse response");
        assert!(
            delayed_out[..delay]
                .iter()
                .flatten()
                .all(|sample| *sample == 0.0),
            "pre-delay must keep the wet path silent before its ring length"
        );
        assert!(
            delayed_out[delay + onset]
                .iter()
                .any(|sample| *sample != 0.0)
        );
        for index in 0..4_096 - delay {
            assert_eq!(
                delayed_out[index + delay].map(f32::to_bits),
                base_out[index].map(f32::to_bits),
                "wet frame {index} must shift by exactly {delay} samples"
            );
        }
        // Pre-delay + damping state round-trip, containing delay buffers,
        // pre-delay rings and filter memories.
        let settings = ReverbSettings {
            rt60_seconds: 0.8,
            wet: 0.5,
            damping: 0.6,
            pre_delay: 0.01,
        };
        let mut original = Reverb::new(settings, rate).unwrap();
        for index in 0..512 {
            let sample = (index as f32 / 512.0) * 0.6;
            original.process([sample, -sample]);
        }
        let state = original.encode_state();
        let bytes = base64_decode(&state).unwrap();
        assert_eq!(
            bytes.len(),
            (original.state_len() + original.pre_delay_state_len() + original.filter_state_len())
                * 4
        );
        assert!(original.pre_delay_state_len() > 0);
        let mut restored = Reverb::new(settings, rate).unwrap();
        restored.restore_state(&state).unwrap();
        for index in 0..256 {
            let sample = (index as f32 / 256.0) * 0.7;
            assert_eq!(
                original.process([sample, -sample]).map(f32::to_bits),
                restored.process([sample, -sample]).map(f32::to_bits)
            );
        }
        // Legacy delay-only / damping-extended states cannot carry pre_delay > 0.
        let legacy_state = base64_encode(&bytes[..original.state_len() * 4]);
        assert_eq!(
            Reverb::new(settings, rate)
                .unwrap()
                .restore_state(&legacy_state),
            Err(AudioError::InvalidFormat)
        );
        // Pre-delay without damping uses delay + pre-delay rings (no filters).
        let undamped_settings = ReverbSettings {
            damping: 0.0,
            ..settings
        };
        let mut undamped_original = Reverb::new(undamped_settings, rate).unwrap();
        for index in 0..256 {
            let sample = (index as f32 / 256.0) * 0.5;
            undamped_original.process([sample, -sample]);
        }
        let undamped_state = undamped_original.encode_state();
        let undamped_bytes = base64_decode(&undamped_state).unwrap();
        assert_eq!(
            undamped_bytes.len(),
            (undamped_original.state_len() + undamped_original.pre_delay_state_len()) * 4
        );
        assert_eq!(
            Reverb::new(undamped_settings, rate)
                .unwrap()
                .restore_state(&base64_encode(
                    &undamped_bytes[..undamped_original.state_len() * 4]
                )),
            Err(AudioError::InvalidFormat)
        );
        let mut undamped_restored = Reverb::new(undamped_settings, rate).unwrap();
        undamped_restored.restore_state(&undamped_state).unwrap();
        for index in 0..128 {
            let sample = (index as f32 / 128.0) * 0.4;
            assert_eq!(
                undamped_original
                    .process([sample, -sample])
                    .map(f32::to_bits),
                undamped_restored
                    .process([sample, -sample])
                    .map(f32::to_bits)
            );
        }
        // New pre-delay state cannot restore into a pre_delay == 0 wire.
        let zero_delay = ReverbSettings {
            pre_delay: 0.0,
            ..settings
        };
        assert_eq!(
            Reverb::new(zero_delay, rate).unwrap().restore_state(&state),
            Err(AudioError::InvalidFormat)
        );
        // Truncated pre-delay state and tampered pre-delay samples are rejected.
        let mut target = Reverb::new(settings, rate).unwrap();
        assert_eq!(
            target.restore_state(&base64_encode(&bytes[..bytes.len() - 4])),
            Err(AudioError::InvalidFormat)
        );
        let pre_delay_offset = original.state_len() * 4;
        let mut corrupted = bytes;
        corrupted[pre_delay_offset..pre_delay_offset + 4]
            .copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        let mut target = Reverb::new(settings, rate).unwrap();
        assert_eq!(
            target.restore_state(&base64_encode(&corrupted)),
            Err(AudioError::InvalidFormat)
        );
        corrupted[pre_delay_offset..pre_delay_offset + 4]
            .copy_from_slice(&f32::MAX.to_bits().to_le_bytes());
        let mut target = Reverb::new(settings, rate).unwrap();
        assert_eq!(
            target.restore_state(&base64_encode(&corrupted)),
            Err(AudioError::InvalidFormat)
        );
        // Retune resizes only the pre-delay ring; removing pre-delay drops it.
        let mut retuned = Reverb::new(settings, rate).unwrap();
        retuned.process([0.3, -0.3]);
        retuned
            .retune(ReverbSettings {
                pre_delay: 0.02,
                ..settings
            })
            .unwrap();
        assert_eq!(
            retuned.pre_delay_state_len(),
            2 * pre_delay_samples(rate, 0.02)
        );
        retuned
            .retune(ReverbSettings {
                pre_delay: 0.0,
                ..settings
            })
            .unwrap();
        assert_eq!(retuned.pre_delay_state_len(), 0);
    }
}
