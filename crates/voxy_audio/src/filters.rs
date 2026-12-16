//! Bounded authored per-voice audio filters, modelled on Unity's source
//! filters: low-pass, high-pass, distortion, echo and chorus.
//!
//! A voice owns at most one instance of each filter. The chain processes a
//! resampled source sample in this fixed order:
//!
//! 1. distortion (memoryless `tanh` waveshaper mixed by `distortion_level`),
//! 2. low-pass (RBJ biquad, `resonance` = Q),
//! 3. high-pass (RBJ biquad, `resonance` = Q),
//! 4. chorus (bounded modulated delay, one stereo delay line),
//! 5. echo (bounded feedback delay, `delay_ms` max 1 s).
//!
//! The chain runs **before** the existing spatial propagation chain
//! (air-absorption/occlusion low-pass, signed ITD, far-ear head shadow, pinna
//! low-pass, pinna notch) so authored timbre is spatialized like a Unity
//! `AudioSource` filter chain. All filtering is deterministic, allocation-free
//! during rendering, finite-guarded and bounded per voice. `None`/`Default`
//! settings create no object at all and keep the legacy bit-identical path.
//!
//! Non-looping voices with an active echo/chorus wet path keep draining zero
//! input after the clip (or playable sub-range) ends for a finite tail:
//! `echo`: up to `delay * repeats` where `repeats` brings `decay_ratio^k` to
//! `AUDIO_ECHO_TAIL_FLOOR` (-60 dB), capped at `AUDIO_ECHO_MAX_TAIL_SECONDS`
//! (4 s, also capped by `AUDIO_FILTER_MAX_TAIL_FRAMES`); `chorus`: the delay
//! line length (max modulated delay + 2 frames). The tail continues through the
//! spatial chain (ITD adds its own `ceil(d)` flush) and the voice then releases;
//! echo repeats after the cap are truncated (documented -60 dB/4 s bound).
//! Looping voices never enter the drain: their delay/feedback history wraps
//! across the loop point. Pausing freezes filter state; seeking and relocating
//! range updates reset the authored filter state (delay lines cleared, chorus
//! phase zero) and cancel the drain. Delay times are output-time seconds at the
//! mixer rate and do not scale with playback `speed` (the source is resampled
//! first).
use crate::AudioError;
use crate::checkpoint::{
    ChorusFilterCheckpoint, DistortionFilterCheckpoint, EchoFilterCheckpoint,
    FilterBiquadCheckpoint, VoiceFilterCheckpoint,
};
use crate::reverb::{base64_decode, base64_encode};

/// Minimum authored cutoff for the low-pass/high-pass filters (Hz).
pub const AUDIO_FILTER_CUTOFF_MIN_HZ: f32 = 10.0;
/// Maximum authored cutoff for the low-pass/high-pass filters (Hz).
pub const AUDIO_FILTER_CUTOFF_MAX_HZ: f32 = 20_000.0;
/// Minimum biquad resonance Q (Unity `lowpassResonanceQ`/`highpassResonanceQ`).
pub const AUDIO_FILTER_RESONANCE_MIN: f32 = 1.0;
/// Maximum biquad resonance Q.
pub const AUDIO_FILTER_RESONANCE_MAX: f32 = 5.0;
/// Maximum distortion level (`distortion_level` in `0..=1`).
pub const AUDIO_DISTORTION_LEVEL_MAX: f32 = 1.0;
/// Minimum echo delay in milliseconds.
pub const AUDIO_ECHO_DELAY_MIN_MS: f32 = 10.0;
/// Maximum echo delay in milliseconds (bounded per-voice delay line).
pub const AUDIO_ECHO_DELAY_MAX_MS: f32 = 1000.0;
/// Maximum echo feedback decay ratio. Unity exposes `0..=1`; Voxy bounds it
/// below one so the feedback buffer has a finite geometric steady-state bound
/// and a finite -60 dB tail.
pub const AUDIO_ECHO_DECAY_RATIO_MAX: f32 = 0.99;
/// Echo repeat amplitude floor used to derive the bounded drain tail.
pub const AUDIO_ECHO_TAIL_FLOOR: f32 = 0.001;
/// Hard cap on the echo drain tail in seconds (documented truncation point).
pub const AUDIO_ECHO_MAX_TAIL_SECONDS: f32 = 4.0;
/// Minimum chorus delay in milliseconds.
pub const AUDIO_CHORUS_DELAY_MIN_MS: f32 = 5.0;
/// Maximum chorus base delay in milliseconds.
pub const AUDIO_CHORUS_DELAY_MAX_MS: f32 = 100.0;
/// Maximum chorus modulation rate in Hz.
pub const AUDIO_CHORUS_RATE_MAX_HZ: f32 = 20.0;
/// Maximum normalized chorus modulation depth.
pub const AUDIO_CHORUS_DEPTH_MAX: f32 = 1.0;
/// Maximum chorus stereo LFO spread in degrees.
pub const AUDIO_CHORUS_SPREAD_MAX_DEGREES: f32 = 180.0;
/// Maximum delay-line length in frames per channel for either the echo or the
/// chorus filter at one mixer rate. Larger requests are rejected with
/// [`AudioError::InvalidFormat`] instead of allocating unbounded memory.
pub const AUDIO_FILTER_MAX_DELAY_SAMPLES: usize = 1 << 20;
/// Maximum filter drain tail in frames (also the cap for echo repeats).
pub const AUDIO_FILTER_MAX_TAIL_FRAMES: usize = 1 << 20;
/// Magnitude ceiling for restored authored-filter memories.
pub const AUDIO_FILTER_STATE_LIMIT: f64 = 1.0e6;

/// Nyquist guard for RBJ biquad coefficient design, matching the spatial chain.
const NYQUIST_RATIO: f32 = 0.45;

/// Authored low-pass filter settings (`game.audio-lowpass.v1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LowPassFilterSettings {
    /// Cutoff frequency in Hz (`AUDIO_FILTER_CUTOFF_MIN_HZ..=AUDIO_FILTER_CUTOFF_MAX_HZ`).
    pub cutoff_hz: f32,
    /// Biquad resonance Q (`AUDIO_FILTER_RESONANCE_MIN..=AUDIO_FILTER_RESONANCE_MAX`).
    pub resonance: f32,
}
impl Default for LowPassFilterSettings {
    fn default() -> Self {
        Self {
            cutoff_hz: 5000.0,
            resonance: 1.0,
        }
    }
}
impl LowPassFilterSettings {
    /// Whether the fields are finite and inside the authored bounds.
    #[must_use]
    pub fn valid(self) -> bool {
        filter_cutoff_valid(self.cutoff_hz) && filter_resonance_valid(self.resonance)
    }
}

/// Authored high-pass filter settings (`game.audio-highpass.v1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HighPassFilterSettings {
    /// Cutoff frequency in Hz (`AUDIO_FILTER_CUTOFF_MIN_HZ..=AUDIO_FILTER_CUTOFF_MAX_HZ`).
    pub cutoff_hz: f32,
    /// Biquad resonance Q (`AUDIO_FILTER_RESONANCE_MIN..=AUDIO_FILTER_RESONANCE_MAX`).
    pub resonance: f32,
}
impl Default for HighPassFilterSettings {
    fn default() -> Self {
        Self {
            cutoff_hz: 5000.0,
            resonance: 1.0,
        }
    }
}
impl HighPassFilterSettings {
    /// Whether the fields are finite and inside the authored bounds.
    #[must_use]
    pub fn valid(self) -> bool {
        filter_cutoff_valid(self.cutoff_hz) && filter_resonance_valid(self.resonance)
    }
}

/// Authored distortion filter settings (`game.audio-distortion.v1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DistortionFilterSettings {
    /// Distortion amount in `0..=1` (`0.0` is an exact bypass).
    pub distortion_level: f32,
}
impl Default for DistortionFilterSettings {
    fn default() -> Self {
        Self {
            distortion_level: 0.5,
        }
    }
}
impl DistortionFilterSettings {
    /// Whether the level is finite and in `0..=1`.
    #[must_use]
    pub fn valid(self) -> bool {
        self.distortion_level.is_finite()
            && (0.0..=AUDIO_DISTORTION_LEVEL_MAX).contains(&self.distortion_level)
    }
}

/// Authored echo filter settings (`game.audio-echo.v1`).
///
/// `out = input * dry_mix + delayed * wet_mix`, feedback writes
/// `input + delayed * decay_ratio` into a circular delay line of exactly
/// `delay_ms` (rounded, at least one frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EchoFilterSettings {
    /// Echo delay in milliseconds (`AUDIO_ECHO_DELAY_MIN_MS..=AUDIO_ECHO_DELAY_MAX_MS`).
    pub delay_ms: f32,
    /// Feedback decay ratio in `0..=AUDIO_ECHO_DECAY_RATIO_MAX`.
    pub decay_ratio: f32,
    /// Wet (delayed) gain in `0..=1`.
    pub wet_mix: f32,
    /// Dry (direct) gain in `0..=1`.
    pub dry_mix: f32,
}
impl Default for EchoFilterSettings {
    fn default() -> Self {
        Self {
            delay_ms: 500.0,
            decay_ratio: 0.5,
            wet_mix: 1.0,
            dry_mix: 1.0,
        }
    }
}
impl EchoFilterSettings {
    /// Whether all fields are finite and inside the authored bounds.
    #[must_use]
    pub fn valid(self) -> bool {
        self.delay_ms.is_finite()
            && (AUDIO_ECHO_DELAY_MIN_MS..=AUDIO_ECHO_DELAY_MAX_MS).contains(&self.delay_ms)
            && self.decay_ratio.is_finite()
            && (0.0..=AUDIO_ECHO_DECAY_RATIO_MAX).contains(&self.decay_ratio)
            && self.wet_mix.is_finite()
            && (0.0..=1.0).contains(&self.wet_mix)
            && self.dry_mix.is_finite()
            && (0.0..=1.0).contains(&self.dry_mix)
    }
}

/// Authored chorus filter settings (`game.audio-chorus.v1`).
///
/// The instantaneous delay for ear `c` is
/// `delay_ms * (1 + depth / 2 * sin(2*pi*(phase + c * spread_degrees / 360)))`
/// with linear interpolation over the stereo delay line. `spread_degrees` is
/// the right-ear LFO phase offset (`0` = same modulation both ears, `180` =
/// opposite). `depth == 0` gives a static `delay_ms` delay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChorusFilterSettings {
    /// Base delay in milliseconds (`AUDIO_CHORUS_DELAY_MIN_MS..=AUDIO_CHORUS_DELAY_MAX_MS`).
    pub delay_ms: f32,
    /// LFO rate in Hz (`0..=AUDIO_CHORUS_RATE_MAX_HZ`).
    pub rate_hz: f32,
    /// Normalized modulation depth in `0..=1` (fraction of the base delay).
    pub depth: f32,
    /// Wet (delayed) gain in `0..=1`.
    pub wet_mix: f32,
    /// Dry (direct) gain in `0..=1`.
    pub dry_mix: f32,
    /// Right-ear LFO phase offset in degrees (`0..=AUDIO_CHORUS_SPREAD_MAX_DEGREES`).
    pub spread_degrees: f32,
}
impl Default for ChorusFilterSettings {
    fn default() -> Self {
        Self {
            delay_ms: 40.0,
            rate_hz: 0.8,
            depth: 0.03,
            wet_mix: 0.5,
            dry_mix: 0.5,
            spread_degrees: 0.0,
        }
    }
}
impl ChorusFilterSettings {
    /// Whether all fields are finite and inside the authored bounds.
    #[must_use]
    pub fn valid(self) -> bool {
        self.delay_ms.is_finite()
            && (AUDIO_CHORUS_DELAY_MIN_MS..=AUDIO_CHORUS_DELAY_MAX_MS).contains(&self.delay_ms)
            && self.rate_hz.is_finite()
            && (0.0..=AUDIO_CHORUS_RATE_MAX_HZ).contains(&self.rate_hz)
            && self.depth.is_finite()
            && (0.0..=AUDIO_CHORUS_DEPTH_MAX).contains(&self.depth)
            && self.wet_mix.is_finite()
            && (0.0..=1.0).contains(&self.wet_mix)
            && self.dry_mix.is_finite()
            && (0.0..=1.0).contains(&self.dry_mix)
            && self.spread_degrees.is_finite()
            && (0.0..=AUDIO_CHORUS_SPREAD_MAX_DEGREES).contains(&self.spread_degrees)
    }
}

/// Complete authored filter chain of one voice. All fields default to `None`
/// (the exact legacy bypass: no filter state is allocated and the voice sample
/// path stays bit-identical).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AudioFilterSettings {
    /// Low-pass biquad.
    pub low_pass: Option<LowPassFilterSettings>,
    /// High-pass biquad.
    pub high_pass: Option<HighPassFilterSettings>,
    /// Memoryless distortion.
    pub distortion: Option<DistortionFilterSettings>,
    /// Bounded feedback echo.
    pub echo: Option<EchoFilterSettings>,
    /// Bounded modulated-delay chorus.
    pub chorus: Option<ChorusFilterSettings>,
}
impl AudioFilterSettings {
    /// Whether every configured filter's fields are finite and bounded.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.low_pass.is_none_or(LowPassFilterSettings::valid)
            && self.high_pass.is_none_or(HighPassFilterSettings::valid)
            && self.distortion.is_none_or(DistortionFilterSettings::valid)
            && self.echo.is_none_or(EchoFilterSettings::valid)
            && self.chorus.is_none_or(ChorusFilterSettings::valid)
    }
    /// `true` when no filter is configured (exact legacy bypass).
    #[must_use]
    pub fn is_bypass(&self) -> bool {
        self.low_pass.is_none()
            && self.high_pass.is_none()
            && self.distortion.is_none()
            && self.echo.is_none()
            && self.chorus.is_none()
    }
    /// Whether the chain is valid and its delay lines fit the bounded
    /// per-voice allocation at `rate`.
    #[must_use]
    pub fn valid_for_rate(&self, rate: u32) -> bool {
        if rate == 0 || !self.valid() {
            return false;
        }
        if let Some(echo) = self.echo
            && echo_delay_samples(echo, rate).is_none()
        {
            return false;
        }
        if let Some(chorus) = self.chorus
            && chorus_buffer_len(chorus, rate).is_none()
        {
            return false;
        }
        true
    }
    /// Zero-input drain frames needed for active echo/chorus wet paths after a
    /// non-looping voice's clip/range ends. `0` when invalid or when neither
    /// filter has a wet path.
    #[must_use]
    pub fn tail_frames(&self, rate: u32) -> usize {
        if !self.valid_for_rate(rate) {
            return 0;
        }
        let echo = self
            .echo
            .and_then(|settings| echo_tail_frames(settings, rate))
            .unwrap_or(0);
        let chorus = self
            .chorus
            .and_then(|settings| chorus_tail_frames(settings, rate))
            .unwrap_or(0);
        echo.max(chorus)
    }
}

fn filter_cutoff_valid(cutoff_hz: f32) -> bool {
    cutoff_hz.is_finite()
        && (AUDIO_FILTER_CUTOFF_MIN_HZ..=AUDIO_FILTER_CUTOFF_MAX_HZ).contains(&cutoff_hz)
}
fn filter_resonance_valid(resonance: f32) -> bool {
    resonance.is_finite()
        && (AUDIO_FILTER_RESONANCE_MIN..=AUDIO_FILTER_RESONANCE_MAX).contains(&resonance)
}

/// Upper bound for any authored filter tail at `rate` (used by checkpoint
/// validation for the total drain counter).
pub(crate) fn max_filter_tail_frames(rate: u32) -> usize {
    let cap = ((f64::from(rate) * f64::from(AUDIO_ECHO_MAX_TAIL_SECONDS)).ceil() as usize)
        .min(AUDIO_FILTER_MAX_TAIL_FRAMES);
    cap.max(1)
}

fn echo_delay_samples(settings: EchoFilterSettings, rate: u32) -> Option<usize> {
    if rate == 0 || !settings.valid() {
        return None;
    }
    let samples = (f64::from(settings.delay_ms) * f64::from(rate) / 1000.0).round();
    if !samples.is_finite() || samples < 1.0 || samples > AUDIO_FILTER_MAX_DELAY_SAMPLES as f64 {
        return None;
    }
    Some(samples as usize)
}

fn echo_tail_frames(settings: EchoFilterSettings, rate: u32) -> Option<usize> {
    let delay = echo_delay_samples(settings, rate)?;
    if settings.wet_mix <= 0.0 {
        return Some(0);
    }
    let repeats = if settings.decay_ratio <= 0.0 {
        1
    } else {
        let ratio = f64::from(settings.decay_ratio);
        (f64::from(AUDIO_ECHO_TAIL_FLOOR).ln() / ratio.ln())
            .ceil()
            .max(1.0) as usize
            + 1
    };
    Some(
        delay
            .saturating_mul(repeats)
            .min(max_filter_tail_frames(rate)),
    )
}

fn chorus_buffer_len(settings: ChorusFilterSettings, rate: u32) -> Option<usize> {
    if rate == 0 || !settings.valid() {
        return None;
    }
    let base = f64::from(settings.delay_ms) * f64::from(rate) / 1000.0;
    let max_delay = base * (1.0 + 0.5 * f64::from(settings.depth));
    let len = max_delay.ceil() + 2.0;
    if !len.is_finite() || len < 1.0 || len > AUDIO_FILTER_MAX_DELAY_SAMPLES as f64 {
        return None;
    }
    Some(len as usize)
}

fn chorus_tail_frames(settings: ChorusFilterSettings, rate: u32) -> Option<usize> {
    if settings.wet_mix <= 0.0 {
        return Some(0);
    }
    chorus_buffer_len(settings, rate)
}

/// Per-ear transposed direct-form-II RBJ biquad used by the authored low-pass
/// and high-pass filters. State is `[z1, z2]` per channel in `f64`; if any
/// intermediate becomes nonfinite or exceeds [`AUDIO_FILTER_STATE_LIMIT`] that
/// channel's history resets to zero and the frame is treated as silent.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FilterBiquad {
    pub(crate) cutoff_hz: f32,
    pub(crate) resonance: f32,
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    pub(crate) state: [[f64; 2]; 2],
}
impl FilterBiquad {
    fn coefficients(rate: u32, cutoff_hz: f32, resonance: f32, high_pass: bool) -> [f64; 5] {
        let rate = rate.max(1);
        let cutoff = f64::from(cutoff_hz.min(rate as f32 * NYQUIST_RATIO));
        let omega = 2.0 * std::f64::consts::PI * cutoff / f64::from(rate);
        let sin = omega.sin();
        let cos = omega.cos();
        let alpha = sin / (2.0 * f64::from(resonance));
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = if high_pass {
            ((1.0 + cos) * 0.5, -(1.0 + cos), (1.0 + cos) * 0.5)
        } else {
            ((1.0 - cos) * 0.5, 1.0 - cos, (1.0 - cos) * 0.5)
        };
        [
            b0 / a0,
            b1 / a0,
            b2 / a0,
            -2.0 * cos / a0,
            (1.0 - alpha) / a0,
        ]
    }
    pub(crate) fn new(rate: u32, cutoff_hz: f32, resonance: f32, high_pass: bool) -> Self {
        let [b0, b1, b2, a1, a2] = Self::coefficients(rate, cutoff_hz, resonance, high_pass);
        Self {
            cutoff_hz,
            resonance,
            b0,
            b1,
            b2,
            a1,
            a2,
            state: [[0.0; 2]; 2],
        }
    }
    pub(crate) fn retune(&mut self, rate: u32, cutoff_hz: f32, resonance: f32, high_pass: bool) {
        let [b0, b1, b2, a1, a2] = Self::coefficients(rate, cutoff_hz, resonance, high_pass);
        self.cutoff_hz = cutoff_hz;
        self.resonance = resonance;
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
                && next_z1.abs() <= AUDIO_FILTER_STATE_LIMIT
                && next_z2.abs() <= AUDIO_FILTER_STATE_LIMIT
            {
                self.state[channel] = [next_z1, next_z2];
                out[channel] = filtered as f32;
            } else {
                self.state[channel] = [0.0; 2];
                out[channel] = 0.0;
            }
        }
        out
    }
}

fn distort(sample: [f32; 2], level: f32) -> [f32; 2] {
    if level <= 0.0 {
        return sample;
    }
    let drive = 1.0 + 9.0 * f64::from(level);
    let norm = drive.tanh();
    let wet = f64::from(level);
    let dry = 1.0 - wet;
    let mut out = sample;
    for channel in 0..2 {
        let input = f64::from(sample[channel]);
        let shaped = (input * drive).tanh() / norm;
        let mixed = dry * input + wet * shaped;
        out[channel] = if mixed.is_finite() {
            mixed.clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };
    }
    out
}

#[derive(Clone, Debug)]
pub(crate) struct EchoState {
    pub(crate) delay_ms: f32,
    pub(crate) decay_ratio: f32,
    pub(crate) wet_mix: f32,
    pub(crate) dry_mix: f32,
    pub(crate) delay_samples: usize,
    pub(crate) buffer: Vec<[f32; 2]>,
    /// Next write position (also the oldest sample: exactly `delay_samples`
    /// frames behind the newest write).
    pub(crate) index: usize,
}
impl EchoState {
    fn new(settings: EchoFilterSettings, rate: u32) -> Option<Self> {
        let delay_samples = echo_delay_samples(settings, rate)?;
        Some(Self {
            delay_ms: settings.delay_ms,
            decay_ratio: settings.decay_ratio,
            wet_mix: settings.wet_mix,
            dry_mix: settings.dry_mix,
            delay_samples,
            buffer: vec![[0.0; 2]; delay_samples],
            index: 0,
        })
    }
    fn retune(&mut self, settings: EchoFilterSettings) {
        self.delay_ms = settings.delay_ms;
        self.decay_ratio = settings.decay_ratio;
        self.wet_mix = settings.wet_mix;
        self.dry_mix = settings.dry_mix;
    }
    pub(crate) fn reset(&mut self) {
        self.buffer.fill([0.0; 2]);
        self.index = 0;
    }
    fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        let delayed = self.buffer[self.index];
        let mut out = [0.0_f32; 2];
        let mut next = [0.0_f32; 2];
        let mut bad = false;
        for channel in 0..2 {
            let x = f64::from(input[channel]);
            let d = f64::from(delayed[channel]);
            let y = x * f64::from(self.dry_mix) + d * f64::from(self.wet_mix);
            let write = x + d * f64::from(self.decay_ratio);
            if !y.is_finite() || !write.is_finite() || write.abs() > AUDIO_FILTER_STATE_LIMIT {
                bad = true;
                break;
            }
            out[channel] = y.clamp(-1.0, 1.0) as f32;
            next[channel] = write as f32;
        }
        if bad {
            self.reset();
            return [0.0; 2];
        }
        self.buffer[self.index] = next;
        self.index = (self.index + 1) % self.delay_samples;
        out
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ChorusState {
    pub(crate) delay_ms: f32,
    pub(crate) rate_hz: f32,
    pub(crate) depth: f32,
    pub(crate) wet_mix: f32,
    pub(crate) dry_mix: f32,
    pub(crate) spread_degrees: f32,
    base_delay_samples: f64,
    /// LFO phase in turns (`0..1`), shared by both ears; the right ear adds
    /// `spread_degrees / 360`.
    pub(crate) phase: f64,
    pub(crate) buffer: Vec<[f32; 2]>,
    /// Index of the newest written frame.
    pub(crate) index: usize,
}
impl ChorusState {
    fn new(settings: ChorusFilterSettings, rate: u32) -> Option<Self> {
        let len = chorus_buffer_len(settings, rate)?;
        Some(Self {
            delay_ms: settings.delay_ms,
            rate_hz: settings.rate_hz,
            depth: settings.depth,
            wet_mix: settings.wet_mix,
            dry_mix: settings.dry_mix,
            spread_degrees: settings.spread_degrees,
            base_delay_samples: f64::from(settings.delay_ms) * f64::from(rate) / 1000.0,
            phase: 0.0,
            buffer: vec![[0.0; 2]; len],
            index: len - 1,
        })
    }
    fn retune(&mut self, settings: ChorusFilterSettings, rate: u32) {
        self.delay_ms = settings.delay_ms;
        self.rate_hz = settings.rate_hz;
        self.depth = settings.depth;
        self.wet_mix = settings.wet_mix;
        self.dry_mix = settings.dry_mix;
        self.spread_degrees = settings.spread_degrees;
        self.base_delay_samples = f64::from(settings.delay_ms) * f64::from(rate) / 1000.0;
    }
    pub(crate) fn reset(&mut self) {
        self.buffer.fill([0.0; 2]);
        self.index = self.buffer.len() - 1;
        self.phase = 0.0;
    }
    fn process(&mut self, input: [f32; 2], rate: u32) -> [f32; 2] {
        let len = self.buffer.len();
        self.index = (self.index + 1) % len;
        self.buffer[self.index] = input;
        let tau = 2.0 * std::f64::consts::PI;
        let spread = f64::from(self.spread_degrees) / 360.0;
        let mut out = [0.0_f32; 2];
        let mut bad = false;
        for channel in 0..2 {
            let offset = if channel == 0 { 0.0 } else { spread };
            let lfo = (tau * (self.phase + offset)).sin();
            let delay = self.base_delay_samples * (1.0 + 0.5 * f64::from(self.depth) * lfo);
            let position = self.index as f64 - delay;
            let floor = position.floor();
            let fraction = position - floor;
            let first = floor.rem_euclid(len as f64) as usize;
            let second = (first + 1) % len;
            let a = f64::from(self.buffer[first][channel]);
            let b = f64::from(self.buffer[second][channel]);
            let delayed = a + (b - a) * fraction;
            let mixed = f64::from(input[channel]) * f64::from(self.dry_mix)
                + delayed * f64::from(self.wet_mix);
            if !mixed.is_finite() {
                bad = true;
                break;
            }
            out[channel] = mixed.clamp(-1.0, 1.0) as f32;
        }
        if bad {
            self.reset();
            return [0.0; 2];
        }
        if self.rate_hz > 0.0 {
            self.phase += f64::from(self.rate_hz) / f64::from(rate.max(1));
            self.phase -= self.phase.floor();
            if self.phase >= 1.0 || self.phase < 0.0 {
                self.phase = 0.0;
            }
        }
        out
    }
}

/// Per-voice authored filter chain state. Present only while at least one
/// authored filter is configured; `None` keeps the legacy voice path exactly.
#[derive(Clone, Debug)]
pub(crate) struct FilterChain {
    pub(crate) settings: AudioFilterSettings,
    low_pass: Option<FilterBiquad>,
    high_pass: Option<FilterBiquad>,
    echo: Option<EchoState>,
    chorus: Option<ChorusState>,
}
impl FilterChain {
    pub(crate) fn new(settings: AudioFilterSettings, rate: u32) -> Option<Self> {
        if settings.is_bypass() {
            return None;
        }
        Some(Self {
            settings,
            low_pass: settings
                .low_pass
                .map(|s| FilterBiquad::new(rate, s.cutoff_hz, s.resonance, false)),
            high_pass: settings
                .high_pass
                .map(|s| FilterBiquad::new(rate, s.cutoff_hz, s.resonance, true)),
            echo: settings.echo.and_then(|s| EchoState::new(s, rate)),
            chorus: settings.chorus.and_then(|s| ChorusState::new(s, rate)),
        })
    }
    /// Applies validated `settings`, preserving history for retuned filters
    /// whose delay-line layout is unchanged. A changed echo delay or chorus
    /// delay/depth layout rebuilds (clears) only that filter's delay line;
    /// other filters keep their state.
    pub(crate) fn update(&mut self, settings: AudioFilterSettings, rate: u32) {
        match settings.low_pass {
            Some(s) => match self.low_pass.as_mut() {
                Some(biquad) => biquad.retune(rate, s.cutoff_hz, s.resonance, false),
                None => {
                    self.low_pass = Some(FilterBiquad::new(rate, s.cutoff_hz, s.resonance, false));
                }
            },
            None => self.low_pass = None,
        }
        match settings.high_pass {
            Some(s) => match self.high_pass.as_mut() {
                Some(biquad) => biquad.retune(rate, s.cutoff_hz, s.resonance, true),
                None => {
                    self.high_pass = Some(FilterBiquad::new(rate, s.cutoff_hz, s.resonance, true));
                }
            },
            None => self.high_pass = None,
        }
        match settings.echo {
            Some(s) => {
                let delay = echo_delay_samples(s, rate);
                match self.echo.as_mut() {
                    Some(state) if Some(state.delay_samples) == delay => state.retune(s),
                    _ => self.echo = EchoState::new(s, rate),
                }
            }
            None => self.echo = None,
        }
        match settings.chorus {
            Some(s) => {
                let len = chorus_buffer_len(s, rate);
                match self.chorus.as_mut() {
                    Some(state) if Some(state.buffer.len()) == len => state.retune(s, rate),
                    _ => self.chorus = ChorusState::new(s, rate),
                }
            }
            None => self.chorus = None,
        }
        self.settings = settings;
    }
    pub(crate) fn reset(&mut self) {
        if let Some(biquad) = self.low_pass.as_mut() {
            biquad.reset();
        }
        if let Some(biquad) = self.high_pass.as_mut() {
            biquad.reset();
        }
        if let Some(echo) = self.echo.as_mut() {
            echo.reset();
        }
        if let Some(chorus) = self.chorus.as_mut() {
            chorus.reset();
        }
    }
    /// Process one mixer-rate frame through the fixed authored order:
    /// distortion, low-pass, high-pass, chorus, echo.
    pub(crate) fn process(&mut self, sample: [f32; 2], rate: u32) -> [f32; 2] {
        let out = match self.settings.distortion {
            Some(settings) => distort(sample, settings.distortion_level),
            None => sample,
        };
        let out = match self.low_pass.as_mut() {
            Some(biquad) => biquad.process(out),
            None => out,
        };
        let out = match self.high_pass.as_mut() {
            Some(biquad) => biquad.process(out),
            None => out,
        };
        let out = match self.chorus.as_mut() {
            Some(chorus) => chorus.process(out, rate),
            None => out,
        };
        match self.echo.as_mut() {
            Some(echo) => echo.process(out),
            None => out,
        }
    }
}

fn encode_buffer(buffer: &[[f32; 2]]) -> String {
    let mut bytes = Vec::with_capacity(buffer.len() * 8);
    for frame in buffer {
        for sample in frame {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
    }
    base64_encode(&bytes)
}
fn decode_buffer(state: &str, frames: usize, limit: f64) -> Result<Vec<[f32; 2]>, AudioError> {
    let bytes = base64_decode(state)?;
    let expected = frames.checked_mul(8).ok_or(AudioError::InvalidFormat)?;
    if bytes.len() != expected {
        return Err(AudioError::InvalidFormat);
    }
    let mut buffer = Vec::with_capacity(frames);
    for chunk in bytes.chunks_exact(8) {
        let left = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let right = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        if !left.is_finite()
            || !right.is_finite()
            || f64::from(left).abs() > limit
            || f64::from(right).abs() > limit
        {
            return Err(AudioError::InvalidFormat);
        }
        buffer.push([left, right]);
    }
    Ok(buffer)
}

fn decode_biquad_state(bits: [[u64; 2]; 2]) -> Result<[[f64; 2]; 2], AudioError> {
    let mut state = [[0.0_f64; 2]; 2];
    for (channel, saved) in state.iter_mut().zip(bits) {
        for (value, bits) in channel.iter_mut().zip(saved) {
            let decoded = f64::from_bits(bits);
            if !decoded.is_finite() || decoded.abs() > AUDIO_FILTER_STATE_LIMIT {
                return Err(AudioError::InvalidFormat);
            }
            *value = decoded;
        }
    }
    Ok(state)
}

impl FilterChain {
    pub(crate) fn checkpoint(&self) -> VoiceFilterCheckpoint {
        VoiceFilterCheckpoint {
            low_pass: self.low_pass.as_ref().map(|biquad| FilterBiquadCheckpoint {
                cutoff_hz: biquad.cutoff_hz.to_bits(),
                resonance: biquad.resonance.to_bits(),
                state: biquad.state.map(|channel| channel.map(f64::to_bits)),
            }),
            high_pass: self
                .high_pass
                .as_ref()
                .map(|biquad| FilterBiquadCheckpoint {
                    cutoff_hz: biquad.cutoff_hz.to_bits(),
                    resonance: biquad.resonance.to_bits(),
                    state: biquad.state.map(|channel| channel.map(f64::to_bits)),
                }),
            distortion: self
                .settings
                .distortion
                .map(|settings| DistortionFilterCheckpoint {
                    distortion_level: settings.distortion_level.to_bits(),
                }),
            echo: self.echo.as_ref().map(|echo| EchoFilterCheckpoint {
                delay_ms: echo.delay_ms.to_bits(),
                decay_ratio: echo.decay_ratio.to_bits(),
                wet_mix: echo.wet_mix.to_bits(),
                dry_mix: echo.dry_mix.to_bits(),
                index: echo.index,
                state: encode_buffer(&echo.buffer),
            }),
            chorus: self.chorus.as_ref().map(|chorus| ChorusFilterCheckpoint {
                delay_ms: chorus.delay_ms.to_bits(),
                rate_hz: chorus.rate_hz.to_bits(),
                depth: chorus.depth.to_bits(),
                wet_mix: chorus.wet_mix.to_bits(),
                dry_mix: chorus.dry_mix.to_bits(),
                spread_degrees: chorus.spread_degrees.to_bits(),
                phase: chorus.phase.to_bits(),
                index: chorus.index,
                state: encode_buffer(&chorus.buffer),
            }),
        }
    }

    /// Rebuilds a chain from a saved checkpoint, validating every float bit
    /// pattern, range, buffer length and ring index. Returns `None` for an
    /// all-absent checkpoint (legacy bypass).
    #[expect(
        clippy::too_many_lines,
        reason = "validates every optional filter, delay-line layout, index, phase and state sample"
    )]
    pub(crate) fn from_checkpoint(
        saved: &VoiceFilterCheckpoint,
        rate: u32,
    ) -> Result<Option<Self>, AudioError> {
        if rate == 0 {
            return Err(AudioError::InvalidFormat);
        }
        let low_pass = match &saved.low_pass {
            None => None,
            Some(saved) => {
                let settings = LowPassFilterSettings {
                    cutoff_hz: f32::from_bits(saved.cutoff_hz),
                    resonance: f32::from_bits(saved.resonance),
                };
                if !settings.valid() {
                    return Err(AudioError::InvalidFormat);
                }
                let state = decode_biquad_state(saved.state)?;
                let mut biquad =
                    FilterBiquad::new(rate, settings.cutoff_hz, settings.resonance, false);
                biquad.state = state;
                Some((settings, biquad))
            }
        };
        let high_pass = match &saved.high_pass {
            None => None,
            Some(saved) => {
                let settings = HighPassFilterSettings {
                    cutoff_hz: f32::from_bits(saved.cutoff_hz),
                    resonance: f32::from_bits(saved.resonance),
                };
                if !settings.valid() {
                    return Err(AudioError::InvalidFormat);
                }
                let state = decode_biquad_state(saved.state)?;
                let mut biquad =
                    FilterBiquad::new(rate, settings.cutoff_hz, settings.resonance, true);
                biquad.state = state;
                Some((settings, biquad))
            }
        };
        let distortion = match &saved.distortion {
            None => None,
            Some(saved) => {
                let settings = DistortionFilterSettings {
                    distortion_level: f32::from_bits(saved.distortion_level),
                };
                if !settings.valid() {
                    return Err(AudioError::InvalidFormat);
                }
                Some(settings)
            }
        };
        let echo = match &saved.echo {
            None => None,
            Some(saved) => {
                let settings = EchoFilterSettings {
                    delay_ms: f32::from_bits(saved.delay_ms),
                    decay_ratio: f32::from_bits(saved.decay_ratio),
                    wet_mix: f32::from_bits(saved.wet_mix),
                    dry_mix: f32::from_bits(saved.dry_mix),
                };
                let delay_samples =
                    echo_delay_samples(settings, rate).ok_or(AudioError::InvalidFormat)?;
                if saved.index >= delay_samples {
                    return Err(AudioError::InvalidFormat);
                }
                let buffer = decode_buffer(&saved.state, delay_samples, AUDIO_FILTER_STATE_LIMIT)?;
                let mut state = EchoState::new(settings, rate).ok_or(AudioError::InvalidFormat)?;
                state.buffer = buffer;
                state.index = saved.index;
                Some(state)
            }
        };
        let chorus = match &saved.chorus {
            None => None,
            Some(saved) => {
                let settings = ChorusFilterSettings {
                    delay_ms: f32::from_bits(saved.delay_ms),
                    rate_hz: f32::from_bits(saved.rate_hz),
                    depth: f32::from_bits(saved.depth),
                    wet_mix: f32::from_bits(saved.wet_mix),
                    dry_mix: f32::from_bits(saved.dry_mix),
                    spread_degrees: f32::from_bits(saved.spread_degrees),
                };
                let len = chorus_buffer_len(settings, rate).ok_or(AudioError::InvalidFormat)?;
                if saved.index >= len {
                    return Err(AudioError::InvalidFormat);
                }
                let phase = f64::from_bits(saved.phase);
                if !phase.is_finite() || !(0.0..1.0).contains(&phase) {
                    return Err(AudioError::InvalidFormat);
                }
                let buffer = decode_buffer(&saved.state, len, AUDIO_FILTER_STATE_LIMIT)?;
                let mut state =
                    ChorusState::new(settings, rate).ok_or(AudioError::InvalidFormat)?;
                state.buffer = buffer;
                state.index = saved.index;
                state.phase = phase;
                Some(state)
            }
        };
        let settings = AudioFilterSettings {
            low_pass: low_pass.map(|(settings, _)| settings),
            high_pass: high_pass.map(|(settings, _)| settings),
            distortion,
            echo: echo.as_ref().map(|echo| EchoFilterSettings {
                delay_ms: echo.delay_ms,
                decay_ratio: echo.decay_ratio,
                wet_mix: echo.wet_mix,
                dry_mix: echo.dry_mix,
            }),
            chorus: chorus.as_ref().map(|chorus| ChorusFilterSettings {
                delay_ms: chorus.delay_ms,
                rate_hz: chorus.rate_hz,
                depth: chorus.depth,
                wet_mix: chorus.wet_mix,
                dry_mix: chorus.dry_mix,
                spread_degrees: chorus.spread_degrees,
            }),
        };
        if settings.is_bypass() {
            return Ok(None);
        }
        if !settings.valid_for_rate(rate) {
            return Err(AudioError::InvalidFormat);
        }
        Ok(Some(Self {
            settings,
            low_pass: low_pass.map(|(_, biquad)| biquad),
            high_pass: high_pass.map(|(_, biquad)| biquad),
            echo,
            chorus,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_bounds_and_defaults_are_valid_and_bypass_has_no_tail() {
        let defaults = AudioFilterSettings {
            low_pass: Some(LowPassFilterSettings::default()),
            high_pass: Some(HighPassFilterSettings::default()),
            distortion: Some(DistortionFilterSettings::default()),
            echo: Some(EchoFilterSettings::default()),
            chorus: Some(ChorusFilterSettings::default()),
        };
        assert!(defaults.valid());
        assert!(defaults.valid_for_rate(48_000));
        assert!(defaults.tail_frames(48_000) > 0);
        assert!(AudioFilterSettings::default().is_bypass());
        assert_eq!(AudioFilterSettings::default().tail_frames(48_000), 0);
        for bad in [
            LowPassFilterSettings {
                cutoff_hz: f32::NAN,
                resonance: 1.0,
            },
            LowPassFilterSettings {
                cutoff_hz: 9.0,
                resonance: 1.0,
            },
            LowPassFilterSettings {
                cutoff_hz: 20_001.0,
                resonance: 1.0,
            },
            LowPassFilterSettings {
                cutoff_hz: 1000.0,
                resonance: 0.9,
            },
            LowPassFilterSettings {
                cutoff_hz: 1000.0,
                resonance: f32::INFINITY,
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
        }
        for bad in [
            EchoFilterSettings {
                delay_ms: 9.0,
                ..EchoFilterSettings::default()
            },
            EchoFilterSettings {
                delay_ms: 1001.0,
                ..EchoFilterSettings::default()
            },
            EchoFilterSettings {
                decay_ratio: 1.0,
                ..EchoFilterSettings::default()
            },
            EchoFilterSettings {
                wet_mix: 1.1,
                ..EchoFilterSettings::default()
            },
            EchoFilterSettings {
                dry_mix: -0.1,
                ..EchoFilterSettings::default()
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
        }
        for bad in [
            ChorusFilterSettings {
                delay_ms: 4.0,
                ..ChorusFilterSettings::default()
            },
            ChorusFilterSettings {
                delay_ms: 101.0,
                ..ChorusFilterSettings::default()
            },
            ChorusFilterSettings {
                rate_hz: 20.1,
                ..ChorusFilterSettings::default()
            },
            ChorusFilterSettings {
                depth: 1.1,
                ..ChorusFilterSettings::default()
            },
            ChorusFilterSettings {
                spread_degrees: 181.0,
                ..ChorusFilterSettings::default()
            },
            ChorusFilterSettings {
                spread_degrees: f32::NAN,
                ..ChorusFilterSettings::default()
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
        }
        assert!(
            !DistortionFilterSettings {
                distortion_level: 1.01
            }
            .valid()
        );
        assert!(
            !DistortionFilterSettings {
                distortion_level: f32::NAN
            }
            .valid()
        );
    }

    #[test]
    fn lowpass_and_highpass_attenuate_their_stopbands() {
        let rate = 48_000;
        let rms = |frequency: f32, cutoff: f32, high_pass: bool| {
            let mut biquad = FilterBiquad::new(rate, cutoff, 1.0, high_pass);
            let mut sum = 0.0_f64;
            for i in 0..rate {
                let x = (i as f32 * std::f32::consts::TAU * frequency / rate as f32).sin() * 0.5;
                let y = biquad.process([x, x]);
                if i > 4_000 {
                    sum += f64::from(y[0]) * f64::from(y[0]);
                }
            }
            (sum / f64::from(rate - 4_000)).sqrt()
        };
        let low_pass_pass = rms(200.0, 1_000.0, false);
        let low_pass_stop = rms(8_000.0, 1_000.0, false);
        assert!(
            low_pass_stop < low_pass_pass * 0.1,
            "low-pass stopband: {low_pass_pass} -> {low_pass_stop}"
        );
        let high_pass_stop = rms(100.0, 2_000.0, true);
        let high_pass_pass = rms(8_000.0, 2_000.0, true);
        assert!(
            high_pass_stop < high_pass_pass * 0.1,
            "high-pass stopband: {high_pass_pass} -> {high_pass_stop}"
        );
    }

    #[test]
    fn distortion_is_bounded_and_adds_odd_harmonics() {
        let mut dry = vec![0.0_f32; 4096];
        let mut wet = vec![0.0_f32; 4096];
        for i in 0..4096 {
            let x = (i as f32 * std::f32::consts::TAU * 1_000.0 / 48_000.0).sin() * 0.8;
            dry[i] = x;
            wet[i] = distort([x, -x], 1.0)[0];
        }
        assert!(
            wet.iter()
                .all(|value| value.is_finite() && value.abs() <= 1.0)
        );
        assert!(dry.iter().all(|value| value.abs() <= 1.0));
        let energy = |samples: &[f32], frequency: f32| {
            let mut re = 0.0_f64;
            let mut im = 0.0_f64;
            for (i, sample) in samples.iter().enumerate() {
                let angle = std::f64::consts::TAU * f64::from(frequency) * i as f64 / 48_000.0;
                re += f64::from(*sample) * angle.cos();
                im -= f64::from(*sample) * angle.sin();
            }
            (re * re + im * im).sqrt()
        };
        let fundamental = energy(&wet, 1_000.0);
        let third = energy(&wet, 3_000.0);
        let dry_third = energy(&dry, 3_000.0);
        assert!(third > dry_third * 100.0 + 1.0, "{third} vs {dry_third}");
        assert!(third > fundamental * 0.01, "{third} vs {fundamental}");
        assert_eq!(distort([0.3, -0.2], 0.0), [0.3, -0.2]);
    }

    #[test]
    fn echo_repeats_at_delay_with_decay_and_tail_is_bounded() {
        let rate = 48_000;
        let settings = EchoFilterSettings {
            delay_ms: 10.0,
            decay_ratio: 0.5,
            wet_mix: 1.0,
            dry_mix: 1.0,
        };
        let mut echo = EchoState::new(settings, rate).unwrap();
        assert_eq!(echo.delay_samples, 480);
        let mut out = vec![[0.0_f32; 2]; 2_000];
        for (i, frame) in out.iter_mut().enumerate() {
            let input = if i == 0 { [0.5, -0.5] } else { [0.0; 2] };
            *frame = echo.process(input);
        }
        assert_eq!(out[0], [0.5, -0.5]);
        let mut previous = 1.0_f32;
        for repeat in 1..=4 {
            let at = 480 * repeat;
            assert!(
                (out[at][0].abs() - previous * 0.5).abs() < 0.01,
                "repeat {repeat}: {:?}",
                out[at]
            );
            previous = out[at][0].abs();
            assert!(
                out[at - 100..at - 1].iter().all(|frame| frame[0] == 0.0),
                "silent before repeat {repeat}"
            );
        }
        assert_eq!(
            AudioFilterSettings {
                echo: Some(settings),
                ..AudioFilterSettings::default()
            }
            .tail_frames(rate),
            5_280
        );
        assert!(
            AudioFilterSettings {
                echo: Some(EchoFilterSettings {
                    delay_ms: 1000.0,
                    ..settings
                }),
                ..AudioFilterSettings::default()
            }
            .tail_frames(rate)
                <= 4 * rate as usize
        );
    }

    #[test]
    fn chorus_modulates_delay_at_the_lfo_rate() {
        let rate = 48_000;
        let settings = ChorusFilterSettings {
            delay_ms: 10.0,
            rate_hz: 2.0,
            depth: 0.5,
            wet_mix: 1.0,
            dry_mix: 0.0,
            spread_degrees: 0.0,
        };
        let len = chorus_buffer_len(settings, rate).unwrap();
        let mut chorus = ChorusState::new(settings, rate).unwrap();
        assert_eq!(chorus.buffer.len(), len);
        let mut out = Vec::new();
        let impulse = 1.0_f32;
        for i in 0..2_400 {
            let x = if i == 0 { [impulse, impulse] } else { [0.0; 2] };
            out.push(chorus.process(x, rate));
        }
        assert!(out.iter().all(|frame| frame[0].is_finite()));
        let peak = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1[0].abs().total_cmp(&b.1[0].abs()))
            .map(|(index, _)| index)
            .unwrap();
        assert!(peak > 300 && peak < 700, "first delayed impulse at {peak}");
        let nonzero: Vec<_> = out
            .iter()
            .enumerate()
            .filter(|(_, frame)| frame[0].abs() > 0.01)
            .map(|(index, _)| index)
            .collect();
        assert!(!nonzero.is_empty());
        assert!(
            out.iter().skip(1_000).all(|frame| frame[0] == 0.0),
            "finite impulse leaves bounded delay line"
        );
        // phase advances by 2 Hz / 48 kHz per processed frame.
        assert!((chorus.phase - ((2_400.0_f64 * 2.0 / 48_000.0).fract())).abs() < 1e-9);
        let mut spread = ChorusState::new(
            ChorusFilterSettings {
                spread_degrees: 180.0,
                ..settings
            },
            rate,
        )
        .unwrap();
        let mut spread_out = Vec::new();
        for i in 0..2_400 {
            let x = if i == 0 { [1.0, 1.0] } else { [0.0; 2] };
            spread_out.push(spread.process(x, rate));
        }
        // With spread 180 the right-ear LFO is inverted; the left ear is unchanged.
        assert!(spread_out.iter().any(|frame| frame[0] != frame[1]));
        for (plain, offset) in out.iter().zip(&spread_out) {
            assert_eq!(plain[0].to_bits(), offset[0].to_bits());
        }
    }
}
