//! Bounded per-voice Unity-style `AudioReverbFilter` approximation.
//!
//! A voice owns at most one reverb filter. It runs **after** the existing
//! authored filter chain (`distortion → low-pass → high-pass → chorus → echo`
//! in [`crate::AudioFilterSettings`]) and **before** the spatial propagation
//! chain (air-absorption/occlusion low-pass, signed ITD, far-ear head shadow,
//! pinna low-pass and pinna notch) and before gain/bus/channel and dry/wet
//! routing. It is a source filter, so it is spatialized like the rest of the
//! authored timbre instead of being a post-mix send.
//!
//! # Unity mapping (approximate)
//!
//! Unity's `AudioReverbFilter` drives a proprietary licensed reverb whose exact
//! circuit is not public; this module is an original, deterministic
//! approximation, not a bit-for-bit port. The descriptor exposes a validated
//! subset of Unity's field names with linear `0..=1` levels instead of Unity's
//! `-10000..=0` mB dB encodings:
//!
//! | field | range | mapping |
//! |-------|-------|---------|
//! | `dry_level` | `0..=1` | linear dry gain; `1.0` is unity |
//! | `room` | `0..=1` | room size: scales all reflection/comb/allpass delays by `0.5 + room` (0.5×..1.5×) |
//! | `room_hf` | `0..=1` | extra high-frequency room absorption: divides the high-band RT60 by `1 + 3*room_hf` |
//! | `decay_time` | `0.1..=20 s` | mid/low-band RT60 used to derive comb feedback gains |
//! | `decay_hf_ratio` | `0.1..=2` | high-band RT60 = `decay_time * decay_hf_ratio` (before `room_hf`); values above 1 let highs ring longer than lows |
//! | `reflections_level` | `0..=1` | linear gain of the early-reflection tap bank |
//! | `reflections_delay` | `0..=0.5 s` | pre-delay added to every early-reflection tap |
//! | `reverb_level` | `0..=1` | linear gain of the late (comb/allpass) reverb |
//! | `reverb_delay` | `0..=0.5 s` | pre-delay of the late-reverb input |
//! | `diffusion` | `0..=1` | all-pass coefficient `0.7 * diffusion` of the two late all-passes |
//! | `density` | `0..=100` | scales the active part of the fixed bank: `1..=4` combs and `1..=8` early taps |
//! | `hf_reference` | `1000..=20000 Hz` | crossover of the one-pole low/high band split in the comb feedback path |
//! | `lf_reference` | `20..=1000 Hz` | validated for Unity schema compatibility; no low-frequency branch (`room_lf`) is modelled, so it has no audible effect |
//!
//! The late path is a stereo Schroeder network: four parallel feedback combs
//! per ear (with a small right-ear offset for stereo decorrelation), followed by
//! two series all-passes; the early path reads eight alternating-sign taps from
//! the shared pre-delay ring. Each comb's feedback is split at `hf_reference`
//! into a low band with RT60 `decay_time` and a high band with RT60
//! `decay_time * decay_hf_ratio / (1 + 3*room_hf)`:
//! `feedback = g_low * low + g_high * high`, where `g = 10^(-3 * delay / rt60)`.
//! This is a compact, real damping model (highs decay faster when
//! `decay_hf_ratio < 1`) rather than a fixed low-pass colour; `decay_hf_ratio == 1`
//! and `room_hf == 0` bypass the band split so the undamped network uses the
//! plain `g * delayed` path. `room` changes delay lengths and therefore rebuilds
//! the filter state; the purely scalar parameters retune in place and preserve
//! history.
//!
//! Not modelled: Unity's `roomLF`/low-frequency branch (hence `lf_reference` is
//! neutral), `room_rolloff_factor`, and Unity's dB/mB unit conventions — levels
//! here are linear `0..=1`. The reflected/tail spectra are a deterministic
//! comb/all-pass approximation, not the licensed Unity reverb's measured IR.
//!
//! # Bypass, tails and bounds
//!
//! [`AudioReverbFilterSettings::default`] is a dry bypass: `dry_level == 1.0`
//! with both wet levels zero, so a default descriptor leaves the signal dry.
//! Absent components allocate no state and keep the legacy bit-identical path.
//! Scene extraction maps a default (dry) `AudioReverbFilter` descriptor to
//! `reverb_filter: None`, identical to an absent component; passing
//! `Some(AudioReverbFilterSettings::default())` directly to
//! `set_voice_reverb_filter` creates a zero-effect filter that is also
//! bit-identical and has no drain tail.
//! A non-looping voice drains a bounded zero-input tail for
//! [`AudioReverbFilterSettings::tail_frames`] frames after the clip/range ends;
//! [`crate::AudioFilterSettings::tail_frames`] adds this to the echo/chorus
//! tail so echo output still feeds the reverb. The combined authored-filter
//! drain is capped by [`AUDIO_FILTER_MAX_TAIL_FRAMES`], which can truncate very
//! long decays (`decay_time` up to 20 s) on one-shots. Looping voices keep
//! their state across the loop point. Pausing freezes the state; seeking or a
//! cursor-relocating range change resets it. The source sample is resampled
//! before filtering, so all delay times are output-time seconds independent of
//! playback `speed`.
//!
//! Delay memory is bounded by [`AUDIO_REVERB_FILTER_MAX_SAMPLE_RATE`] and
//! [`AUDIO_REVERB_FILTER_MAX_DELAY_FRAMES`]; settings whose derived ring would
//! exceed the cap are rejected by [`AudioReverbFilterSettings::valid_for_rate`].
//! Every intermediate is finite-checked and magnitude-guarded by
//! [`AUDIO_FILTER_STATE_LIMIT`]; a corrupted state restarts the filter from
//! silence instead of propagating NaN/inf. Checkpoints persist every parameter
//! bit and one canonical base64 state blob (rotated pre-delay ring, per-ear
//! comb/all-pass delays and the eight low-band feedback memories), validated
//! for length, finiteness, magnitude and ring layout before a mixer is
//! returned.
use crate::filters::{AUDIO_FILTER_MAX_TAIL_FRAMES, AUDIO_FILTER_STATE_LIMIT};
use crate::reverb::{base64_decode, base64_encode};
use crate::{AudioError, Mixer, VoiceId};

/// Highest mixer rate at which a per-voice reverb filter is admitted.
pub const AUDIO_REVERB_FILTER_MAX_SAMPLE_RATE: u32 = 192_000;
/// Minimum `decay_time` in seconds.
pub const AUDIO_REVERB_FILTER_MIN_DECAY_TIME: f32 = 0.1;
/// Maximum `decay_time` in seconds.
pub const AUDIO_REVERB_FILTER_MAX_DECAY_TIME: f32 = 20.0;
/// Minimum `decay_hf_ratio`.
pub const AUDIO_REVERB_FILTER_MIN_DECAY_HF_RATIO: f32 = 0.1;
/// Maximum `decay_hf_ratio`.
pub const AUDIO_REVERB_FILTER_MAX_DECAY_HF_RATIO: f32 = 2.0;
/// Maximum `reflections_delay`/`reverb_delay` in seconds.
pub const AUDIO_REVERB_FILTER_MAX_PRE_DELAY_SECONDS: f32 = 0.5;
/// Minimum `hf_reference` in Hz.
pub const AUDIO_REVERB_FILTER_MIN_HF_REFERENCE_HZ: f32 = 1_000.0;
/// Maximum `hf_reference` in Hz.
pub const AUDIO_REVERB_FILTER_MAX_HF_REFERENCE_HZ: f32 = 20_000.0;
/// Minimum `lf_reference` in Hz.
pub const AUDIO_REVERB_FILTER_MIN_LF_REFERENCE_HZ: f32 = 20.0;
/// Maximum `lf_reference` in Hz.
pub const AUDIO_REVERB_FILTER_MAX_LF_REFERENCE_HZ: f32 = 1_000.0;
/// Maximum delay-ring length in frames per channel for the pre-delay and for
/// every comb/all-pass at one mixer rate. Settings whose derived layout would
/// exceed this cap are rejected instead of allocating unbounded memory.
pub const AUDIO_REVERB_FILTER_MAX_DELAY_FRAMES: usize = 1 << 17;

/// Reference sample rate of the fixed delay tunings (44.1 kHz).
const REFERENCE_RATE: f64 = 44_100.0;
/// Early-reflection tap delays at 44.1 kHz for `room == 0.5` (7.5..=45.7 ms).
const EARLY_TAPS_REFERENCE: [usize; 8] = [331, 463, 617, 799, 1021, 1289, 1627, 2017];
/// Alternating-sign early-reflection tap weights (sum of magnitudes < 1).
const EARLY_TAP_GAINS: [f64; 8] = [0.22, -0.18, 0.15, -0.12, 0.10, -0.08, 0.06, -0.05];
/// Right-ear offset added to every early-reflection tap at 44.1 kHz.
const EARLY_EAR_SPREAD_REFERENCE: usize = 97;
/// Late-reverb comb delays at 44.1 kHz for `room == 0.5` (25.3..=30.7 ms).
const COMB_DELAYS_REFERENCE: [usize; 4] = [1116, 1188, 1277, 1356];
/// Late-reverb all-pass delays at 44.1 kHz for `room == 0.5`.
const ALLPASS_DELAYS_REFERENCE: [usize; 2] = [556, 441];
/// Right-ear offset added to every comb/all-pass delay at 44.1 kHz.
const STEREO_SPREAD_REFERENCE: usize = 23;
/// All-pass coefficient at `diffusion == 1`.
const MAX_ALLPASS_GAIN: f64 = 0.7;
/// Upper bound on any comb feedback gain, keeping the geometric decay finite.
const MAX_FEEDBACK_GAIN: f64 = 0.9995;

/// Authored per-voice Unity-style reverb filter settings
/// (`game.audio-reverb-filter.v1`).
///
/// The default is a dry bypass: `dry_level == 1.0`, both wet levels `0.0`.
/// Levels are linear `0..=1` (not Unity's mB dB encodings). See the module
/// documentation for the approximate mapping of each field to the bounded
/// comb/all-pass network.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioReverbFilterSettings {
    /// Linear dry gain in `0..=1` (`1.0` is unity).
    pub dry_level: f32,
    /// Room size in `0..=1`, scaling all reflection/comb/all-pass delays by
    /// `0.5 + room`.
    pub room: f32,
    /// Extra high-frequency room absorption in `0..=1` (`0.0` = none); divides
    /// the high-band RT60 by `1 + 3 * room_hf`.
    pub room_hf: f32,
    /// Mid/low-band reverberation time in seconds (`0.1..=20`).
    pub decay_time: f32,
    /// High-band decay relative to `decay_time` (`0.1..=2.0`).
    pub decay_hf_ratio: f32,
    /// Linear early-reflection level in `0..=1` (`0.0` = no early taps).
    pub reflections_level: f32,
    /// Early-reflection pre-delay in seconds (`0..=0.5`).
    pub reflections_delay: f32,
    /// Linear late-reverb level in `0..=1` (`0.0` = no late reverb).
    pub reverb_level: f32,
    /// Late-reverb pre-delay in seconds (`0..=0.5`).
    pub reverb_delay: f32,
    /// All-pass diffusion in `0..=1` (coefficient `0.7 * diffusion`).
    pub diffusion: f32,
    /// Active bank density in `0..=100` (scales active comb and early-tap
    /// counts of the fixed bank).
    pub density: f32,
    /// High-band damping crossover in Hz (`1000..=20000`).
    pub hf_reference: f32,
    /// Low-frequency reference in Hz (`20..=1000`); validated for schema
    /// compatibility and neutral in this approximation (no LF branch).
    pub lf_reference: f32,
}
impl Default for AudioReverbFilterSettings {
    /// Dry bypass: unity dry, no early reflections, no late reverb.
    fn default() -> Self {
        Self {
            dry_level: 1.0,
            room: 0.5,
            room_hf: 0.0,
            decay_time: 1.0,
            decay_hf_ratio: 0.5,
            reflections_level: 0.0,
            reflections_delay: 0.0,
            reverb_level: 0.0,
            reverb_delay: 0.0,
            diffusion: 1.0,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        }
    }
}
impl AudioReverbFilterSettings {
    /// Whether every field is finite and inside its authored range.
    #[must_use]
    pub fn valid(self) -> bool {
        in_unit(self.dry_level)
            && in_unit(self.room)
            && in_unit(self.room_hf)
            && in_range(
                self.decay_time,
                AUDIO_REVERB_FILTER_MIN_DECAY_TIME,
                AUDIO_REVERB_FILTER_MAX_DECAY_TIME,
            )
            && in_range(
                self.decay_hf_ratio,
                AUDIO_REVERB_FILTER_MIN_DECAY_HF_RATIO,
                AUDIO_REVERB_FILTER_MAX_DECAY_HF_RATIO,
            )
            && in_unit(self.reflections_level)
            && in_range(
                self.reflections_delay,
                0.0,
                AUDIO_REVERB_FILTER_MAX_PRE_DELAY_SECONDS,
            )
            && in_unit(self.reverb_level)
            && in_range(
                self.reverb_delay,
                0.0,
                AUDIO_REVERB_FILTER_MAX_PRE_DELAY_SECONDS,
            )
            && in_unit(self.diffusion)
            && in_range(self.density, 0.0, 100.0)
            && in_range(
                self.hf_reference,
                AUDIO_REVERB_FILTER_MIN_HF_REFERENCE_HZ,
                AUDIO_REVERB_FILTER_MAX_HF_REFERENCE_HZ,
            )
            && in_range(
                self.lf_reference,
                AUDIO_REVERB_FILTER_MIN_LF_REFERENCE_HZ,
                AUDIO_REVERB_FILTER_MAX_LF_REFERENCE_HZ,
            )
    }
    /// `true` when the filter is an exact dry bypass and needs no drain tail:
    /// unity dry with both wet levels zero.
    #[must_use]
    pub fn is_bypass(self) -> bool {
        self.dry_level == 1.0 && self.reflections_level == 0.0 && self.reverb_level == 0.0
    }
    /// Whether the settings are valid and their derived delay layout fits the
    /// bounded per-voice allocation at `rate`.
    #[must_use]
    pub fn valid_for_rate(self, rate: u32) -> bool {
        if rate == 0 || rate > AUDIO_REVERB_FILTER_MAX_SAMPLE_RATE || !self.valid() {
            return false;
        }
        ReverbGeometry::new(self, rate).within_bounds()
    }
    /// Bounded zero-input drain frames needed by the active wet paths after a
    /// non-looping voice's clip/range ends. `0` for the dry bypass or a
    /// dry-gain-only configuration. The value is capped by
    /// [`AUDIO_FILTER_MAX_TAIL_FRAMES`]; echo/chorus tails are added separately
    /// by [`AudioFilterSettings::tail_frames`].
    #[must_use]
    pub fn tail_frames(self, rate: u32) -> usize {
        if !self.valid_for_rate(rate) {
            return 0;
        }
        let geometry = ReverbGeometry::new(self, rate);
        let rate_f = f64::from(rate);
        let mut seconds = 0.0_f64;
        if self.reverb_level > 0.0 {
            let rt60_high = f64::from(self.decay_time) * f64::from(self.decay_hf_ratio)
                / (1.0 + 3.0 * f64::from(self.room_hf));
            let slowest = f64::from(self.decay_time).max(rt60_high);
            let comb_max = geometry
                .comb_delays
                .iter()
                .flatten()
                .copied()
                .max()
                .unwrap_or(0) as f64
                / rate_f;
            let allpass_total = geometry
                .allpass_delays
                .iter()
                .map(|ear| ear.iter().sum::<usize>() as f64)
                .fold(0.0_f64, f64::max)
                / rate_f;
            let late_delay = f64::from(self.reverb_delay) + comb_max + allpass_total;
            seconds = seconds.max(slowest + late_delay);
        }
        if self.reflections_level > 0.0 {
            let early = geometry
                .early_taps
                .iter()
                .flatten()
                .copied()
                .max()
                .unwrap_or(0) as f64
                / rate_f;
            seconds = seconds.max(early);
        }
        if seconds <= 0.0 {
            return 0;
        }
        let frames = (seconds * rate_f).ceil() as usize + 1;
        frames.min(AUDIO_FILTER_MAX_TAIL_FRAMES)
    }
}
fn in_unit(value: f32) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}
fn in_range(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && (min..=max).contains(&value)
}

/// Derived delay layout and scalar coefficients for one settings/rate pair.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ReverbGeometry {
    pre_delay_len: usize,
    reverb_delay_frames: usize,
    early_taps: [[usize; 8]; 2],
    comb_delays: [[usize; 4]; 2],
    allpass_delays: [[usize; 2]; 2],
    active_taps: usize,
    active_combs: usize,
    comb_scale: f64,
    allpass_gain: f64,
    hf_alpha: f64,
    damped: bool,
    low_gain: [[f64; 4]; 2],
    high_gain: [[f64; 4]; 2],
}
impl ReverbGeometry {
    fn new(settings: AudioReverbFilterSettings, rate: u32) -> Self {
        let rate_f = f64::from(rate.max(1));
        let room_scale = 0.5 + f64::from(settings.room);
        let reflections_delay = seconds_to_frames(settings.reflections_delay, rate);
        let reverb_delay_frames = seconds_to_frames(settings.reverb_delay, rate);
        let stereo_spread = scaled(STEREO_SPREAD_REFERENCE, rate, room_scale).max(1);
        let early_spread = scaled(EARLY_EAR_SPREAD_REFERENCE, rate, room_scale).max(1);
        let mut early_taps = [[0_usize; 8]; 2];
        for (ear, taps) in early_taps.iter_mut().enumerate() {
            for (tap, reference) in taps.iter_mut().zip(EARLY_TAPS_REFERENCE) {
                *tap = reflections_delay + scaled(reference, rate, room_scale) + ear * early_spread;
            }
        }
        let max_early = early_taps.iter().flatten().copied().max().unwrap_or(0);
        let pre_delay_len = max_early.max(reverb_delay_frames) + 1;
        let mut comb_delays = [[0_usize; 4]; 2];
        let mut allpass_delays = [[0_usize; 2]; 2];
        for ear in 0..2 {
            for (delay, reference) in comb_delays[ear].iter_mut().zip(COMB_DELAYS_REFERENCE) {
                *delay = scaled(reference, rate, room_scale) + ear * stereo_spread;
            }
            for (delay, reference) in allpass_delays[ear].iter_mut().zip(ALLPASS_DELAYS_REFERENCE) {
                *delay = scaled(reference, rate, room_scale) + ear * stereo_spread;
            }
        }
        let decay = f64::from(settings.decay_time);
        let rt60_high = (decay * f64::from(settings.decay_hf_ratio)
            / (1.0 + 3.0 * f64::from(settings.room_hf)))
        .max(0.02);
        let mut low_gain = [[0.0_f64; 4]; 2];
        let mut high_gain = [[0.0_f64; 4]; 2];
        for ear in 0..2 {
            for (comb, delay) in comb_delays[ear].iter().enumerate() {
                let delay_seconds = *delay as f64 / rate_f;
                low_gain[ear][comb] = feedback_gain(delay_seconds, decay);
                high_gain[ear][comb] = feedback_gain(delay_seconds, rt60_high);
            }
        }
        let hf = f64::from(settings.hf_reference).min(rate_f * 0.45);
        let hf_alpha = 1.0 - (-2.0 * std::f64::consts::PI * hf / rate_f).exp();
        let active_combs = ((f64::from(settings.density) / 100.0) * 4.0)
            .round()
            .clamp(1.0, 4.0) as usize;
        let active_taps = ((f64::from(settings.density) / 100.0) * 8.0)
            .round()
            .clamp(1.0, 8.0) as usize;
        Self {
            pre_delay_len,
            reverb_delay_frames,
            early_taps,
            comb_delays,
            allpass_delays,
            active_taps,
            active_combs,
            comb_scale: 1.0 / active_combs as f64,
            allpass_gain: f64::from(settings.diffusion) * MAX_ALLPASS_GAIN,
            hf_alpha,
            damped: settings.decay_hf_ratio != 1.0 || settings.room_hf != 0.0,
            low_gain,
            high_gain,
        }
    }
    fn within_bounds(&self) -> bool {
        self.pre_delay_len <= AUDIO_REVERB_FILTER_MAX_DELAY_FRAMES
            && self
                .comb_delays
                .iter()
                .flatten()
                .all(|delay| (1..=AUDIO_REVERB_FILTER_MAX_DELAY_FRAMES).contains(delay))
            && self
                .allpass_delays
                .iter()
                .flatten()
                .all(|delay| (1..=AUDIO_REVERB_FILTER_MAX_DELAY_FRAMES).contains(delay))
    }
    fn same_layout(&self, other: &Self) -> bool {
        self.pre_delay_len == other.pre_delay_len
            && self.reverb_delay_frames == other.reverb_delay_frames
            && self.early_taps == other.early_taps
            && self.comb_delays == other.comb_delays
            && self.allpass_delays == other.allpass_delays
    }
}
fn seconds_to_frames(seconds: f32, rate: u32) -> usize {
    (f64::from(seconds) * f64::from(rate)).round() as usize
}
fn scaled(reference: usize, rate: u32, room_scale: f64) -> usize {
    ((reference as f64 * room_scale * f64::from(rate) / REFERENCE_RATE).round() as usize).max(1)
}
fn feedback_gain(delay_seconds: f64, rt60_seconds: f64) -> f64 {
    let gain = 10.0_f64.powf(-3.0 * delay_seconds / rt60_seconds.max(0.02));
    gain.clamp(0.0, MAX_FEEDBACK_GAIN)
}

/// One mono feedback comb with an optional low/high band split in its feedback
/// path (one per ear).
#[derive(Clone, Debug)]
struct CombLine {
    buffer: Vec<f32>,
    index: usize,
    /// One-pole low-band memory; always zero on the undamped path.
    low_memory: f64,
}
impl CombLine {
    fn new(delay: usize) -> Self {
        Self {
            buffer: vec![0.0; delay],
            index: 0,
            low_memory: 0.0,
        }
    }
    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.index = 0;
        self.low_memory = 0.0;
    }
    /// Emits the delayed sample and feeds back the band-split signal. Returns
    /// `None` when an intermediate is nonfinite or beyond the state limit.
    fn process(
        &mut self,
        input: f64,
        low_gain: f64,
        high_gain: f64,
        hf_alpha: f64,
        damped: bool,
    ) -> Option<f64> {
        let delayed = f64::from(self.buffer[self.index]);
        let fed_back = if damped {
            let low = self.low_memory + hf_alpha * (delayed - self.low_memory);
            let high = delayed - low;
            let feedback = low_gain * low + high_gain * high;
            if !low.is_finite() || !feedback.is_finite() {
                return None;
            }
            self.low_memory = low;
            feedback
        } else {
            self.low_memory = 0.0;
            low_gain * delayed
        };
        let next = input + fed_back;
        if !next.is_finite() || next.abs() > AUDIO_FILTER_STATE_LIMIT {
            return None;
        }
        self.buffer[self.index] = next as f32;
        self.index = (self.index + 1) % self.buffer.len();
        Some(delayed)
    }
}

/// One mono Schroeder all-pass stage (generalised coefficient, unity gain).
#[derive(Clone, Debug)]
struct AllPassLine {
    buffer: Vec<f32>,
    index: usize,
}
impl AllPassLine {
    fn new(delay: usize) -> Self {
        Self {
            buffer: vec![0.0; delay],
            index: 0,
        }
    }
    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.index = 0;
    }
    fn process(&mut self, input: f64, gain: f64) -> Option<f64> {
        let delayed = f64::from(self.buffer[self.index]);
        let out = delayed - gain * input;
        let next = input + gain * out;
        if !out.is_finite() || !next.is_finite() || next.abs() > AUDIO_FILTER_STATE_LIMIT {
            return None;
        }
        self.buffer[self.index] = next as f32;
        self.index = (self.index + 1) % self.buffer.len();
        Some(out)
    }
}

#[derive(Clone, Debug)]
struct ReverbEar {
    combs: [CombLine; 4],
    allpasses: [AllPassLine; 2],
}
impl ReverbEar {
    fn new(geometry: &ReverbGeometry, ear: usize) -> Self {
        let combs = std::array::from_fn(|index| CombLine::new(geometry.comb_delays[ear][index]));
        let allpasses =
            std::array::from_fn(|index| AllPassLine::new(geometry.allpass_delays[ear][index]));
        Self { combs, allpasses }
    }
    fn reset(&mut self) {
        for comb in &mut self.combs {
            comb.reset();
        }
        for allpass in &mut self.allpasses {
            allpass.reset();
        }
    }
    /// Processes one mono ear: all four combs (summing only the `density`
    /// active part, so inactive-comb state stays current) then the two
    /// all-passes. `None` reports a nonfinite/oversized intermediate.
    fn process(&mut self, input: f64, geometry: &ReverbGeometry, ear: usize) -> Option<f64> {
        let mut wet = 0.0_f64;
        for index in 0..self.combs.len() {
            let output = self.combs[index].process(
                input,
                geometry.low_gain[ear][index],
                geometry.high_gain[ear][index],
                geometry.hf_alpha,
                geometry.damped,
            )?;
            if index < geometry.active_combs {
                wet += output;
            }
        }
        wet *= geometry.comb_scale;
        for allpass in &mut self.allpasses {
            wet = allpass.process(wet, geometry.allpass_gain)?;
        }
        Some(wet)
    }
}

/// Per-voice reverb DSP state: pre-delay ring, early taps, stereo comb bank
/// and all-pass chain. Allocated only while an `AudioReverbFilter` component is
/// authored on the voice's source owner.
#[derive(Clone, Debug)]
pub(crate) struct ReverbFilter {
    rate: u32,
    settings: AudioReverbFilterSettings,
    geometry: ReverbGeometry,
    pre_delay: Vec<[f32; 2]>,
    pre_delay_index: usize,
    ears: [ReverbEar; 2],
}
impl ReverbFilter {
    /// Builds a filter for validated `settings`; `None` when the settings or the
    /// derived delay layout are invalid for `rate`.
    pub(crate) fn new(settings: AudioReverbFilterSettings, rate: u32) -> Option<Self> {
        if !settings.valid_for_rate(rate) {
            return None;
        }
        let geometry = ReverbGeometry::new(settings, rate);
        let ears = [ReverbEar::new(&geometry, 0), ReverbEar::new(&geometry, 1)];
        Some(Self {
            rate,
            settings,
            pre_delay: vec![[0.0; 2]; geometry.pre_delay_len],
            pre_delay_index: 0,
            ears,
            geometry,
        })
    }
    /// Whether `settings` describe the same delay layout as the current state,
    /// so it can be retuned in place without rebuilding (and clearing) buffers.
    pub(crate) fn same_layout(&self, settings: AudioReverbFilterSettings) -> bool {
        settings.valid_for_rate(self.rate)
            && ReverbGeometry::new(settings, self.rate).same_layout(&self.geometry)
    }
    /// Applies validated settings whose delay layout is unchanged, preserving
    /// all delay/filter history (only scalar coefficients change).
    pub(crate) fn retune(&mut self, settings: AudioReverbFilterSettings) {
        debug_assert!(self.same_layout(settings));
        self.geometry = ReverbGeometry::new(settings, self.rate);
        self.settings = settings;
    }
    pub(crate) fn settings(&self) -> AudioReverbFilterSettings {
        self.settings
    }
    pub(crate) fn reset(&mut self) {
        self.pre_delay.fill([0.0; 2]);
        self.pre_delay_index = 0;
        for ear in &mut self.ears {
            ear.reset();
        }
    }
    /// Reads a delay (0 = the frame just pushed) from the pre-delay ring. The
    /// ring was just written at `pre_delay_index`, which now points at the next
    /// write slot.
    fn read_delayed(&self, delay: usize) -> [f32; 2] {
        let len = self.pre_delay.len();
        let delay = delay.min(len - 1);
        self.pre_delay[(self.pre_delay_index + len - 1 - delay) % len]
    }
    /// Processes one stereo frame: pre-delay ring, early taps, late comb/all-pass
    /// network, dry/wet mix and output clamp. Deterministic and allocation-free.
    pub(crate) fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        let len = self.pre_delay.len();
        self.pre_delay[self.pre_delay_index] = input;
        self.pre_delay_index = (self.pre_delay_index + 1) % len;

        let geometry = self.geometry;
        let mut early = [0.0_f64; 2];
        if self.settings.reflections_level > 0.0 {
            for channel in 0..2 {
                let mut sum = 0.0_f64;
                for (tap, gain) in geometry.early_taps[channel]
                    .iter()
                    .zip(EARLY_TAP_GAINS)
                    .take(geometry.active_taps)
                {
                    sum += gain * f64::from(self.read_delayed(*tap)[channel]);
                }
                early[channel] = sum;
            }
        }
        let late_input = self.read_delayed(geometry.reverb_delay_frames);
        let mut late = [0.0_f64; 2];
        for ear in 0..2 {
            let Some(wet) = self.ears[ear].process(f64::from(late_input[ear]), &geometry, ear)
            else {
                self.reset();
                return [0.0; 2];
            };
            late[ear] = wet;
        }

        let dry = f64::from(self.settings.dry_level);
        let reflections = f64::from(self.settings.reflections_level);
        let reverb = f64::from(self.settings.reverb_level);
        let mut output = [0.0_f32; 2];
        for channel in 0..2 {
            let mixed = dry * f64::from(input[channel])
                + reflections * early[channel]
                + reverb * late[channel];
            if !mixed.is_finite() {
                self.reset();
                return [0.0; 2];
            }
            output[channel] = mixed.clamp(-1.0, 1.0) as f32;
        }
        output
    }

    /// Serialised settings bits plus one canonical state blob: rotated
    /// pre-delay ring, per-ear comb/all-pass delays (ear 0 then ear 1) and the
    /// eight low-band feedback memories as f64 bits.
    pub(crate) fn checkpoint(&self) -> crate::ReverbFilterCheckpoint {
        let mut bytes = Vec::new();
        push_rotated_stereo(&self.pre_delay, self.pre_delay_index, &mut bytes);
        for ear in &self.ears {
            for comb in &ear.combs {
                push_rotated(&comb.buffer, comb.index, &mut bytes);
            }
            for allpass in &ear.allpasses {
                push_rotated(&allpass.buffer, allpass.index, &mut bytes);
            }
        }
        for ear in &self.ears {
            for comb in &ear.combs {
                bytes.extend_from_slice(&comb.low_memory.to_bits().to_le_bytes());
            }
        }
        crate::ReverbFilterCheckpoint {
            dry_level: self.settings.dry_level.to_bits(),
            room: self.settings.room.to_bits(),
            room_hf: self.settings.room_hf.to_bits(),
            decay_time: self.settings.decay_time.to_bits(),
            decay_hf_ratio: self.settings.decay_hf_ratio.to_bits(),
            reflections_level: self.settings.reflections_level.to_bits(),
            reflections_delay: self.settings.reflections_delay.to_bits(),
            reverb_level: self.settings.reverb_level.to_bits(),
            reverb_delay: self.settings.reverb_delay.to_bits(),
            diffusion: self.settings.diffusion.to_bits(),
            density: self.settings.density.to_bits(),
            hf_reference: self.settings.hf_reference.to_bits(),
            lf_reference: self.settings.lf_reference.to_bits(),
            state: base64_encode(&bytes),
        }
    }
    /// Rebuilds a filter from a checkpoint, rejecting invalid settings bits,
    /// wrong state lengths, nonfinite/oversized samples and memory corruption.
    #[expect(
        clippy::too_many_lines,
        reason = "validates settings bits, state length, every f32 sample and the f64 filter memories in one pass"
    )]
    pub(crate) fn from_checkpoint(
        saved: &crate::ReverbFilterCheckpoint,
        rate: u32,
    ) -> Result<Self, AudioError> {
        let settings = AudioReverbFilterSettings {
            dry_level: f32::from_bits(saved.dry_level),
            room: f32::from_bits(saved.room),
            room_hf: f32::from_bits(saved.room_hf),
            decay_time: f32::from_bits(saved.decay_time),
            decay_hf_ratio: f32::from_bits(saved.decay_hf_ratio),
            reflections_level: f32::from_bits(saved.reflections_level),
            reflections_delay: f32::from_bits(saved.reflections_delay),
            reverb_level: f32::from_bits(saved.reverb_level),
            reverb_delay: f32::from_bits(saved.reverb_delay),
            diffusion: f32::from_bits(saved.diffusion),
            density: f32::from_bits(saved.density),
            hf_reference: f32::from_bits(saved.hf_reference),
            lf_reference: f32::from_bits(saved.lf_reference),
        };
        let mut filter = Self::new(settings, rate).ok_or(AudioError::InvalidFormat)?;
        let frames = filter.geometry.pre_delay_len * 2
            + filter.geometry.comb_delays.iter().flatten().sum::<usize>()
            + filter
                .geometry
                .allpass_delays
                .iter()
                .flatten()
                .sum::<usize>();
        let expected = frames
            .checked_mul(4)
            .and_then(|bytes| bytes.checked_add(8 * 8))
            .ok_or(AudioError::InvalidFormat)?;
        let bytes = base64_decode(&saved.state)?;
        if bytes.len() != expected {
            return Err(AudioError::InvalidFormat);
        }
        let mut cursor = 0_usize;
        let next_frame = |cursor: &mut usize| -> Result<[f32; 2], AudioError> {
            let mut frame = [0.0_f32; 2];
            for channel in &mut frame {
                let chunk = bytes
                    .get(*cursor..*cursor + 4)
                    .ok_or(AudioError::InvalidFormat)?;
                let value =
                    f32::from_bits(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
                if !value.is_finite() || value.abs() > AUDIO_FILTER_STATE_LIMIT as f32 {
                    return Err(AudioError::InvalidFormat);
                }
                *channel = value;
                *cursor += 4;
            }
            Ok(frame)
        };
        for frame in &mut filter.pre_delay {
            *frame = next_frame(&mut cursor)?;
        }
        filter.pre_delay_index = 0;
        for ear in &mut filter.ears {
            for comb in &mut ear.combs {
                for sample in &mut comb.buffer {
                    let chunk = bytes
                        .get(cursor..cursor + 4)
                        .ok_or(AudioError::InvalidFormat)?;
                    let value = f32::from_bits(u32::from_le_bytes([
                        chunk[0], chunk[1], chunk[2], chunk[3],
                    ]));
                    if !value.is_finite() || value.abs() > AUDIO_FILTER_STATE_LIMIT as f32 {
                        return Err(AudioError::InvalidFormat);
                    }
                    *sample = value;
                    cursor += 4;
                }
                comb.index = 0;
            }
            for allpass in &mut ear.allpasses {
                for sample in &mut allpass.buffer {
                    let chunk = bytes
                        .get(cursor..cursor + 4)
                        .ok_or(AudioError::InvalidFormat)?;
                    let value = f32::from_bits(u32::from_le_bytes([
                        chunk[0], chunk[1], chunk[2], chunk[3],
                    ]));
                    if !value.is_finite() || value.abs() > AUDIO_FILTER_STATE_LIMIT as f32 {
                        return Err(AudioError::InvalidFormat);
                    }
                    *sample = value;
                    cursor += 4;
                }
                allpass.index = 0;
            }
        }
        for ear in &mut filter.ears {
            for comb in &mut ear.combs {
                let chunk = bytes
                    .get(cursor..cursor + 8)
                    .ok_or(AudioError::InvalidFormat)?;
                let bits = u64::from_le_bytes([
                    chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
                ]);
                let memory = f64::from_bits(bits);
                if !memory.is_finite() || memory.abs() > AUDIO_FILTER_STATE_LIMIT {
                    return Err(AudioError::InvalidFormat);
                }
                comb.low_memory = memory;
                cursor += 8;
            }
        }
        if cursor != bytes.len() {
            return Err(AudioError::InvalidFormat);
        }
        Ok(filter)
    }
}
fn push_rotated(buffer: &[f32], index: usize, bytes: &mut Vec<u8>) {
    for offset in 0..buffer.len() {
        let sample = buffer[(index + offset) % buffer.len()];
        bytes.extend_from_slice(&sample.to_bits().to_le_bytes());
    }
}
fn push_rotated_stereo(buffer: &[[f32; 2]], index: usize, bytes: &mut Vec<u8>) {
    for offset in 0..buffer.len() {
        let frame = buffer[(index + offset) % buffer.len()];
        for sample in frame {
            bytes.extend_from_slice(&sample.to_bits().to_le_bytes());
        }
    }
}

impl Mixer {
    /// Sets or clears the per-voice Unity-style reverb filter while preserving
    /// the rest of the voice's authored filter chain.
    ///
    /// Equivalent to reading [`Self::voice_filters`], replacing its
    /// `reverb_filter` field and calling [`Self::set_voice_filters`]. The
    /// reverb filter runs after distortion → low-pass → high-pass → chorus →
    /// echo and before the spatial chain. `None` restores the legacy bypass;
    /// `Some(settings)` validates bounds and the derived delay layout. Invalid
    /// settings leave the voice unchanged. Parameter-only changes retune in
    /// place and keep history; changing `room` or either pre-delay rebuilds
    /// only the reverb filter state (cleared). Existing echo/chorus state and
    /// the rest of the chain are untouched.
    /// # Errors
    /// Rejects invalid settings, rate-dependent layout bounds, or a foreign,
    /// stopped or finished voice.
    pub fn set_voice_reverb_filter(
        &mut self,
        id: VoiceId,
        settings: Option<AudioReverbFilterSettings>,
    ) -> Result<(), AudioError> {
        let mut current = self.voice_filters(id).ok_or(AudioError::InvalidVoice)?;
        current.reverb_filter = settings;
        self.set_voice_filters(id, &current)
    }

    /// Current per-voice reverb filter settings, or `None` when the voice is
    /// unknown, stopped or finished, or has no `AudioReverbFilter` configured.
    #[must_use]
    pub fn voice_reverb_filter(&self, id: VoiceId) -> Option<AudioReverbFilterSettings> {
        self.voices
            .iter()
            .flatten()
            .find(|voice| voice.id == id)
            .and_then(|voice| voice.filters.as_ref())
            .and_then(|chain| chain.settings.reverb_filter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reverb::{base64_decode, base64_encode};
    use crate::{AudioFilterSettings, Clip};

    const RATE: u32 = 48_000;

    fn bits(frames: &[[f32; 2]]) -> Vec<u32> {
        frames
            .iter()
            .flatten()
            .map(|value| value.to_bits())
            .collect()
    }
    fn render(mixer: &mut Mixer, frames: usize) -> Vec<[f32; 2]> {
        let mut output = vec![[0.0; 2]; frames];
        mixer.render(&mut output);
        output
    }
    fn sine_clip(frames: usize) -> Clip {
        Clip::new(
            RATE,
            (0..frames)
                .map(|index| {
                    let value = (index as f32 * 0.03).sin() * 0.4;
                    [value, -value]
                })
                .collect(),
        )
        .unwrap()
    }
    fn impulse_clip() -> Clip {
        let mut frames = vec![[0.0; 2]; 1];
        frames[0] = [1.0, 1.0];
        Clip::new(RATE, frames).unwrap()
    }
    fn active_settings() -> AudioReverbFilterSettings {
        AudioReverbFilterSettings {
            dry_level: 0.0,
            room: 0.5,
            room_hf: 0.0,
            decay_time: 0.5,
            decay_hf_ratio: 1.0,
            reflections_level: 0.6,
            reflections_delay: 0.0,
            reverb_level: 0.4,
            reverb_delay: 0.0,
            diffusion: 0.7,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        }
    }

    #[test]
    fn settings_validate_defaults_and_tail_bounds() {
        let default = AudioReverbFilterSettings::default();
        assert!(default.valid());
        assert!(default.valid_for_rate(RATE));
        assert!(default.is_bypass());
        assert_eq!(default.tail_frames(RATE), 0);
        assert!(AudioFilterSettings::default().is_bypass());
        assert_eq!(AudioFilterSettings::default().tail_frames(RATE), 0);

        let wet = AudioReverbFilterSettings {
            reverb_level: 0.4,
            ..default
        };
        assert!(!wet.is_bypass());
        assert!(wet.tail_frames(RATE) > 0);
        let early = AudioReverbFilterSettings {
            reflections_level: 0.4,
            ..default
        };
        assert!(!early.is_bypass());
        assert!(early.tail_frames(RATE) > 0);
        let dry_gain_only = AudioReverbFilterSettings {
            dry_level: 0.5,
            ..default
        };
        assert!(!dry_gain_only.is_bypass());
        assert_eq!(dry_gain_only.tail_frames(RATE), 0);

        let mut bads = Vec::new();
        for (field, value) in [
            ("dry_level", 1.01),
            ("dry_level", -0.01),
            ("room", 1.01),
            ("room_hf", -0.1),
            ("decay_time", 0.09),
            ("decay_time", 20.1),
            ("decay_hf_ratio", 0.09),
            ("decay_hf_ratio", 2.01),
            ("reflections_level", 1.01),
            ("reflections_delay", 0.51),
            ("reverb_level", 1.01),
            ("reverb_delay", -0.01),
            ("diffusion", 1.01),
            ("density", -0.1),
            ("density", 100.1),
            ("hf_reference", 999.0),
            ("hf_reference", 20_001.0),
            ("lf_reference", 19.0),
            ("lf_reference", 1_001.0),
        ] {
            let mut settings = default;
            match field {
                "dry_level" => settings.dry_level = value,
                "room" => settings.room = value,
                "room_hf" => settings.room_hf = value,
                "decay_time" => settings.decay_time = value,
                "decay_hf_ratio" => settings.decay_hf_ratio = value,
                "reflections_level" => settings.reflections_level = value,
                "reflections_delay" => settings.reflections_delay = value,
                "reverb_level" => settings.reverb_level = value,
                "reverb_delay" => settings.reverb_delay = value,
                "diffusion" => settings.diffusion = value,
                "density" => settings.density = value,
                "hf_reference" => settings.hf_reference = value,
                "lf_reference" => settings.lf_reference = value,
                _ => unreachable!(),
            }
            bads.push((field, value, settings));
        }
        for (field, value, settings) in bads {
            assert!(!settings.valid(), "{field}={value} must be rejected");
        }
        let mut nan = default;
        nan.decay_time = f32::NAN;
        assert!(!nan.valid());
        assert!(!default.valid_for_rate(0));
        assert!(!default.valid_for_rate(AUDIO_REVERB_FILTER_MAX_SAMPLE_RATE + 1));
        assert!(default.valid_for_rate(AUDIO_REVERB_FILTER_MAX_SAMPLE_RATE));
    }

    #[test]
    fn default_reverb_filter_is_dry_and_absent_is_bit_identical() {
        let clip = sine_clip(3_000);
        let mut plain = Mixer::new(RATE, 2, 1).unwrap();
        let mut defaulted = Mixer::new(RATE, 2, 1).unwrap();
        let plain_id = plain.play(clip.clone(), 0, 1.0, false).unwrap();
        let default_id = defaulted.play(clip.clone(), 0, 1.0, false).unwrap();
        let default_settings = AudioReverbFilterSettings::default();
        defaulted
            .set_voice_reverb_filter(default_id, Some(default_settings))
            .unwrap();
        assert_eq!(
            defaulted.voice_reverb_filter(default_id),
            Some(default_settings)
        );
        assert_eq!(plain.voice_reverb_filter(plain_id), None);
        let a = render(&mut plain, 3_500);
        let b = render(&mut defaulted, 3_500);
        assert_eq!(bits(&a), bits(&b));
        assert_eq!(defaulted.voice_reverb_filter(default_id), None);
    }

    #[test]
    fn impulse_response_early_taps_decay_and_bounded_tail() {
        let settings = active_settings();
        let tail = settings.tail_frames(RATE);
        assert!(tail > 0);
        assert!(tail < AUDIO_FILTER_MAX_TAIL_FRAMES);
        let mut mixer = Mixer::new(RATE, 2, 1).unwrap();
        let id = mixer.play(impulse_clip(), 0, 1.0, false).unwrap();
        mixer.set_voice_reverb_filter(id, Some(settings)).unwrap();
        let output = render(&mut mixer, tail + 64);
        assert!(output.iter().flatten().all(|value| value.is_finite()));
        // The first early tap for room=0.5 at 48 kHz lands at frame 360.
        let first_tap = (331.0_f64 * 48_000.0 / 44_100.0).round() as usize;
        assert_eq!(first_tap, 360);
        assert!(output[..first_tap].iter().flatten().all(|v| *v == 0.0));
        assert!(output[first_tap].iter().any(|v| v.abs() > 1e-4));
        // The tail is bounded: after release the mixer emits exact zeros.
        assert!(output[tail + 1..].iter().flatten().all(|v| *v == 0.0));
        assert_eq!(mixer.voice_reverb_filter(id), None);
        // Late tail energy decays: late window RMS is below an early window.
        let rms = |start: usize, end: usize| -> f64 {
            let sum: f64 = output[start..end]
                .iter()
                .flatten()
                .map(|v| f64::from(*v) * f64::from(*v))
                .sum();
            (sum / ((end - start) * 2) as f64).sqrt()
        };
        assert!(
            rms(1_000, 3_000) > rms(12_000, 14_000),
            "late window should be quieter"
        );
    }

    #[test]
    fn late_reverb_decay_time_is_approximate_and_damping_attenuates_highs() {
        let mut base = AudioReverbFilterSettings {
            dry_level: 0.0,
            reflections_level: 0.0,
            reverb_level: 0.5,
            decay_time: 0.5,
            decay_hf_ratio: 1.0,
            diffusion: 1.0,
            ..AudioReverbFilterSettings::default()
        };
        let rt60_estimate = |settings: AudioReverbFilterSettings| -> f64 {
            let mut mixer = Mixer::new(RATE, 2, 1).unwrap();
            let id = mixer.play(impulse_clip(), 0, 1.0, false).unwrap();
            mixer.set_voice_reverb_filter(id, Some(settings)).unwrap();
            let output = render(&mut mixer, 24_000);
            // Linear regression of dB energy over 25 ms windows from 60 to 400 ms.
            let window = 1_200_usize;
            let mut samples = Vec::new();
            for start in (2_880..19_200).step_by(window) {
                let sum: f64 = output[start..start + window]
                    .iter()
                    .flatten()
                    .map(|v| f64::from(*v) * f64::from(*v))
                    .sum();
                let db = 10.0 * (sum / (window * 2) as f64 + 1e-30).log10();
                samples.push(((start + window / 2) as f64 / f64::from(RATE), db));
            }
            let n = samples.len() as f64;
            let mean_t = samples.iter().map(|(t, _)| *t).sum::<f64>() / n;
            let mean_db = samples.iter().map(|(_, db)| *db).sum::<f64>() / n;
            let numerator: f64 = samples
                .iter()
                .map(|(t, db)| (*t - mean_t) * (*db - mean_db))
                .sum();
            let denominator: f64 = samples.iter().map(|(t, _)| (*t - mean_t).powi(2)).sum();
            let slope = numerator / denominator;
            -60.0 / slope
        };
        let measured = rt60_estimate(base);
        println!("measured RT60 {measured}");
        assert!(
            measured > 0.25 && measured < 0.9,
            "measured RT60 {measured}"
        );

        // A shorter decay_time shortens the late tail.
        base.decay_time = 0.25;
        let shorter_tail = base.tail_frames(RATE);
        base.decay_time = 0.5;
        assert!(shorter_tail < base.tail_frames(RATE));

        // With a low-frequency reference band, a sub-unity decay_hf_ratio
        // damps the high band: high-frequency (first-difference) energy decays
        // faster than for ratio 1.0.
        let high_energy = |settings: AudioReverbFilterSettings| -> f64 {
            let mut mixer = Mixer::new(RATE, 2, 1).unwrap();
            let id = mixer.play(impulse_clip(), 0, 1.0, false).unwrap();
            mixer.set_voice_reverb_filter(id, Some(settings)).unwrap();
            let output = render(&mut mixer, 16_000);
            let start = 9_600_usize;
            output[start..]
                .windows(2)
                .map(|pair| {
                    let d = f64::from(pair[1][0]) - f64::from(pair[0][0]);
                    d * d
                })
                .sum()
        };
        let undamped = AudioReverbFilterSettings {
            hf_reference: 1_000.0,
            ..base
        };
        let damped = AudioReverbFilterSettings {
            decay_hf_ratio: 0.3,
            hf_reference: 1_000.0,
            ..base
        };
        let undamped_high = high_energy(undamped);
        let damped_high = high_energy(damped);
        println!("high energy undamped {undamped_high} damped {damped_high}");
        assert!(
            damped_high < undamped_high * 0.5,
            "{damped_high} should be well below {undamped_high}"
        );
    }

    #[test]
    fn pause_freezes_seek_resets_and_looping_keeps_reverb_history() {
        let clip = sine_clip(2_400);
        let settings = AudioReverbFilterSettings {
            decay_time: 0.3,
            reverb_level: 0.4,
            reflections_level: 0.2,
            ..AudioReverbFilterSettings::default()
        };
        let mut a = Mixer::new(RATE, 2, 1).unwrap();
        let mut b = Mixer::new(RATE, 2, 1).unwrap();
        let a_id = a.play(clip.clone(), 0, 1.0, true).unwrap();
        let b_id = b.play(clip.clone(), 0, 1.0, true).unwrap();
        a.set_voice_reverb_filter(a_id, Some(settings)).unwrap();
        b.set_voice_reverb_filter(b_id, Some(settings)).unwrap();
        let a_head = render(&mut a, 500);
        let b_head = render(&mut b, 500);
        assert_eq!(bits(&a_head), bits(&b_head));

        a.pause(a_id, true).unwrap();
        let paused = render(&mut a, 200);
        assert!(paused.iter().flatten().all(|value| *value == 0.0));
        a.pause(a_id, false).unwrap();
        let a_after = render(&mut a, 500);
        let b_after = render(&mut b, 500);
        assert_eq!(bits(&a_after), bits(&b_after));

        // A seek resets the reverb state: output equals a fresh voice at frame 0.
        a.seek_seconds(a_id, 0.0).unwrap();
        let mut fresh = Mixer::new(RATE, 2, 1).unwrap();
        let fresh_id = fresh.play(clip.clone(), 0, 1.0, true).unwrap();
        fresh
            .set_voice_reverb_filter(fresh_id, Some(settings))
            .unwrap();
        let after_seek = render(&mut a, 800);
        let fresh_out = render(&mut fresh, 800);
        assert_eq!(bits(&after_seek), bits(&fresh_out));

        // Looping keeps state across the loop point (crop 2400 frames -> second
        // pass is not a restart) and remains alive.
        let looped = render(&mut a, 3_200);
        assert!(looped.iter().flatten().all(|value| value.is_finite()));
        assert!(
            looped[2_400..]
                .iter()
                .flatten()
                .any(|value| value.abs() > 1e-5)
        );
        assert!(a.voice_reverb_filter(a_id).is_some());

        a.stop(a_id).unwrap();
        assert_eq!(a.voice_reverb_filter(a_id), None);
    }

    #[test]
    fn retune_preserves_same_layout_state_and_invalid_requests_leave_voice_unchanged() {
        let clip = sine_clip(4_000);
        let mut mixer = Mixer::new(RATE, 2, 1).unwrap();
        let id = mixer.play(clip, 0, 1.0, true).unwrap();
        let settings = active_settings();
        mixer.set_voice_reverb_filter(id, Some(settings)).unwrap();
        assert_eq!(mixer.voice_reverb_filter(id), Some(settings));
        render(&mut mixer, 777);
        let before = mixer.checkpoint(|_| Some("rev".into())).unwrap();
        let before_state = before.voices[0]
            .as_ref()
            .unwrap()
            .filters
            .as_ref()
            .unwrap()
            .reverb_filter
            .as_ref()
            .unwrap()
            .state
            .clone();

        // Parameter-only change (same delay layout) keeps the delay history.
        let retuned = AudioReverbFilterSettings {
            decay_time: 0.8,
            reverb_level: 0.5,
            ..settings
        };
        mixer.set_voice_reverb_filter(id, Some(retuned)).unwrap();
        assert_eq!(mixer.voice_reverb_filter(id), Some(retuned));
        let after = mixer.checkpoint(|_| Some("rev".into())).unwrap();
        let after_state = after.voices[0]
            .as_ref()
            .unwrap()
            .filters
            .as_ref()
            .unwrap()
            .reverb_filter
            .as_ref()
            .unwrap()
            .state
            .clone();
        assert_eq!(before_state, after_state);

        // A room change relayouts (and clears) only the reverb state.
        let room_changed = AudioReverbFilterSettings {
            room: 0.7,
            ..retuned
        };
        mixer
            .set_voice_reverb_filter(id, Some(room_changed))
            .unwrap();
        let rebuilt = mixer.checkpoint(|_| Some("rev".into())).unwrap();
        assert_ne!(
            after_state,
            rebuilt.voices[0]
                .as_ref()
                .unwrap()
                .filters
                .as_ref()
                .unwrap()
                .reverb_filter
                .as_ref()
                .unwrap()
                .state
        );

        // Invalid settings are rejected and leave the previous filter intact.
        let invalid = AudioReverbFilterSettings {
            decay_time: 0.0,
            ..room_changed
        };
        assert!(mixer.set_voice_reverb_filter(id, Some(invalid)).is_err());
        assert_eq!(mixer.voice_reverb_filter(id), Some(room_changed));
        assert!(mixer.set_voice_reverb_filter(id, None).is_ok());
        assert_eq!(mixer.voice_reverb_filter(id), None);
        assert!(mixer.voice_filters(id).unwrap().is_bypass());
        assert!(mixer.set_voice_reverb_filter(id, Some(invalid)).is_err());
        assert!(mixer.voice_reverb_filter(id).is_none());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers checkpoint continuation, legacy stripping and several tamper vectors"
    )]
    fn reverb_filter_checkpoint_continues_legacy_and_rejects_tamper() {
        let settings = active_settings();
        let mut original = Mixer::new(RATE, 2, 1).unwrap();
        let id = original.play(impulse_clip(), 0, 1.0, false).unwrap();
        original
            .set_voice_reverb_filter(id, Some(settings))
            .unwrap();
        let _warmup = render(&mut original, 500);
        let serial = original.voice_checkpoint_key(id).unwrap();
        let saved = original
            .checkpoint(|_| Some("rev-checkpoint".into()))
            .unwrap();
        let saved_filter = saved.voices[0]
            .as_ref()
            .unwrap()
            .filters
            .as_ref()
            .unwrap()
            .reverb_filter
            .as_ref()
            .expect("saved reverb filter");
        assert_eq!(f32::from_bits(saved_filter.decay_time), 0.5);
        assert!(!saved_filter.state.is_empty());
        assert!(saved.voices[0].as_ref().unwrap().filter_tail_frames > 0);

        let mut restored = saved
            .clone()
            .prepare(|_| Some(impulse_clip()), 4, 2)
            .unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.voice_reverb_filter(restored_id), Some(settings));
        let remaining = saved.voices[0].as_ref().unwrap().tail_frames as usize + 64;
        let sizes = [1_usize, 7, 31, 0, 1_024];
        let mut done = 0_usize;
        let mut block = 0_usize;
        while done < remaining {
            let mut a = vec![[0.0; 2]; sizes[block % sizes.len()]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(bits(&a), bits(&b), "block {block}");
            done += sizes[block % sizes.len()];
            block += 1;
        }
        assert_eq!(original.voice_reverb_filter(id), None);
        assert_eq!(restored.voice_reverb_filter(restored_id), None);

        // Legacy chain without any reverb filter restores the dry bypass.
        let mut legacy = saved.clone();
        legacy.voices[0]
            .as_mut()
            .unwrap()
            .filters
            .as_mut()
            .unwrap()
            .reverb_filter = None;
        legacy.voices[0].as_mut().unwrap().filter_tail_frames = 0;
        legacy.voices[0].as_mut().unwrap().tail_frames = 0;
        // Restored pre-tail legacy voice (active cursor) for the dry bypass path.
        legacy.voices[0].as_mut().unwrap().cursor = 0;
        let legacy_restored = legacy
            .clone()
            .prepare(|_| Some(impulse_clip()), 4, 2)
            .unwrap();
        let legacy_id = legacy_restored.restored_voice(serial).unwrap();
        assert!(
            legacy_restored
                .voice_filters(legacy_id)
                .unwrap()
                .is_bypass()
        );
        assert!(legacy_restored.voice_reverb_filter(legacy_id).is_none());

        // Tampered parameter bits, state lengths and state samples are rejected.
        let mut bad = saved.clone();
        let filter = bad.voices[0]
            .as_mut()
            .unwrap()
            .filters
            .as_mut()
            .unwrap()
            .reverb_filter
            .as_mut()
            .unwrap();
        filter.room = f32::NAN.to_bits();
        assert!(bad.clone().prepare(|_| Some(impulse_clip()), 4, 2).is_err());
        let mut bad = saved.clone();
        bad.voices[0]
            .as_mut()
            .unwrap()
            .filters
            .as_mut()
            .unwrap()
            .reverb_filter
            .as_mut()
            .unwrap()
            .decay_time = 0.0_f32.to_bits();
        assert!(bad.clone().prepare(|_| Some(impulse_clip()), 4, 2).is_err());
        let mut bad = saved.clone();
        let filter = bad.voices[0]
            .as_mut()
            .unwrap()
            .filters
            .as_mut()
            .unwrap()
            .reverb_filter
            .as_mut()
            .unwrap();
        filter.state.pop();
        assert!(bad.clone().prepare(|_| Some(impulse_clip()), 4, 2).is_err());
        let mut bad = saved.clone();
        let filter = bad.voices[0]
            .as_mut()
            .unwrap()
            .filters
            .as_mut()
            .unwrap()
            .reverb_filter
            .as_mut()
            .unwrap();
        let mut bytes = base64_decode(&filter.state).unwrap();
        bytes[..4].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        filter.state = base64_encode(&bytes);
        assert!(bad.clone().prepare(|_| Some(impulse_clip()), 4, 2).is_err());
        let mut bad = saved.clone();
        let filter = bad.voices[0]
            .as_mut()
            .unwrap()
            .filters
            .as_mut()
            .unwrap()
            .reverb_filter
            .as_mut()
            .unwrap();
        let mut bytes = base64_decode(&filter.state).unwrap();
        let end = bytes.len();
        bytes[end - 8..].copy_from_slice(&1.0e300_f64.to_bits().to_le_bytes());
        filter.state = base64_encode(&bytes);
        assert!(bad.clone().prepare(|_| Some(impulse_clip()), 4, 2).is_err());
        let mut bad = saved.clone();
        let filter = bad.voices[0]
            .as_mut()
            .unwrap()
            .filters
            .as_mut()
            .unwrap()
            .reverb_filter
            .as_mut()
            .unwrap();
        filter.room = 0.9_f32.to_bits();
        assert!(bad.prepare(|_| Some(impulse_clip()), 4, 2).is_err());
    }

    #[test]
    fn reflection_delay_is_output_time_after_resampling() {
        let mut frames = vec![[0.0; 2]; 960];
        frames[0] = [1.0, 1.0];
        let clip = Clip::new(RATE, frames).unwrap();
        let settings = AudioReverbFilterSettings {
            dry_level: 0.0,
            reflections_level: 0.6,
            reverb_level: 0.0,
            ..AudioReverbFilterSettings::default()
        };
        for speed in [1.0_f32, 0.25] {
            let mut mixer = Mixer::new(RATE, 1, 1).unwrap();
            let id = mixer.play(clip.clone(), 0, 1.0, false).unwrap();
            mixer.set_speed(id, speed).unwrap();
            mixer.set_voice_reverb_filter(id, Some(settings)).unwrap();
            let out = render(&mut mixer, 600);
            let first = out
                .iter()
                .position(|frame| frame.iter().any(|value| value.abs() > 1e-6))
                .unwrap();
            assert_eq!(first, 360, "speed {speed}");
        }
    }

    #[test]
    fn nonfinite_and_oversized_input_resets_state_and_stays_finite() {
        let mut filter = ReverbFilter::new(active_settings(), RATE).unwrap();
        assert_eq!(filter.process([f32::NAN, 0.0]), [0.0, 0.0]);
        let after_nan = filter.process([1.0, 1.0]);
        assert!(after_nan.iter().all(|value| value.is_finite()));
        assert_eq!(filter.process([f32::MAX, f32::MAX]), [0.0, 0.0]);
        for index in 0..2_000 {
            let value = (index as f32 * 0.01).sin() * 0.5;
            let out = filter.process([value, -value]);
            assert!(out.iter().all(|value| value.is_finite()), "frame {index}");
        }
        let checkpoint = filter.checkpoint();
        let restored = ReverbFilter::from_checkpoint(&checkpoint, RATE).unwrap();
        assert_eq!(restored.settings(), active_settings());
    }
}
