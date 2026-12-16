//! Owner-thread PCM mixer with per-voice low-pass, signed fractional Woodworth
//! ITD delay lines, azimuth-driven far-ear head-shadow filtering, a bounded
//! front/back + elevation pinna low-pass, reverb send and post-mix stereo
//! reverb. Voices may also opt into a bounded authored filter chain (distortion
//! → low-pass → high-pass → chorus → echo) processed before the spatial
//! propagation chain. Device I/O and decoding belong to separate adapters.
mod checkpoint;
mod pcm_archive;
pub use checkpoint::{
    ChorusFilterCheckpoint, DistortionFilterCheckpoint, EchoFilterCheckpoint,
    FilterBiquadCheckpoint, GainCheckpoint, LowPassCheckpoint, MixerCheckpoint, ReverbCheckpoint,
    VoiceCheckpoint, VoiceFilterCheckpoint,
};
mod filters;
use filters::FilterChain;
pub use filters::{
    AUDIO_CHORUS_DELAY_MAX_MS, AUDIO_CHORUS_DELAY_MIN_MS, AUDIO_CHORUS_DEPTH_MAX,
    AUDIO_CHORUS_RATE_MAX_HZ, AUDIO_CHORUS_SPREAD_MAX_DEGREES, AUDIO_DISTORTION_LEVEL_MAX,
    AUDIO_ECHO_DECAY_RATIO_MAX, AUDIO_ECHO_DELAY_MAX_MS, AUDIO_ECHO_DELAY_MIN_MS,
    AUDIO_ECHO_MAX_TAIL_SECONDS, AUDIO_ECHO_TAIL_FLOOR, AUDIO_FILTER_CUTOFF_MAX_HZ,
    AUDIO_FILTER_CUTOFF_MIN_HZ, AUDIO_FILTER_MAX_DELAY_SAMPLES, AUDIO_FILTER_MAX_TAIL_FRAMES,
    AUDIO_FILTER_RESONANCE_MAX, AUDIO_FILTER_RESONANCE_MIN, AUDIO_FILTER_STATE_LIMIT,
    AudioFilterSettings, ChorusFilterSettings, DistortionFilterSettings, EchoFilterSettings,
    HighPassFilterSettings, LowPassFilterSettings,
};
mod reverb;
use reverb::Reverb;
pub use reverb::{
    REVERB_MAX_DAMPING, REVERB_MAX_PRE_DELAY_SECONDS, REVERB_MAX_RT60_SECONDS,
    REVERB_MAX_SAMPLE_RATE, REVERB_MIN_RT60_SECONDS, ReverbSettings,
};
mod resample;
pub use resample::lanczos_windowed_sinc_weight;
mod stream;
pub use stream::{PcmStream, StreamRead};
mod wav;
pub use wav::decode_wav;
mod decode;
pub use decode::{AudioCodec, AudioDecodeError, DecodeLimits, DecodedAudio, decode_audio};
mod itd;
#[cfg(test)]
use itd::itd_delay_samples;
use itd::{ItdDelay, itd_max_delay_samples, itd_tail_samples};
mod pinna_notch;
use pinna_notch::{PINNA_NOTCH_STATE_LIMIT, PinnaNotch};
mod voice_range;
pub use voice_range::{VOICE_RANGE_MAX_SECONDS, VoiceRange};
mod spatial;
pub use spatial::{
    AIR_ABSORPTION_MAX_CUTOFF_HZ, AIR_ABSORPTION_MIN_CUTOFF_HZ, AIR_ABSORPTION_REFERENCE_HZ,
    AIR_ABSORPTION_REFERENCE_PRESSURE_KPA, AIR_ABSORPTION_REFERENCE_RH_PCT,
    AIR_ABSORPTION_REFERENCE_TEMP_C, ATMOSPHERE_MAX_HUMIDITY_PERCENT, ATMOSPHERE_MAX_PRESSURE_KPA,
    ATMOSPHERE_MAX_TEMPERATURE_C, ATMOSPHERE_MIN_HUMIDITY_PERCENT, ATMOSPHERE_MIN_PRESSURE_KPA,
    ATMOSPHERE_MIN_TEMPERATURE_C, HEAD_SHADOW_FAR_LEFT, HEAD_SHADOW_FAR_RIGHT,
    HEAD_SHADOW_MAX_CUTOFF_HZ, HEAD_SHADOW_MIN_CUTOFF_HZ, MAX_HEAD_SHADOW_STRENGTH,
    OCCLUSION_MUFFLE_FLOOR_CUTOFF_HZ, OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ, PINNA_BYPASS_EPSILON,
    PINNA_ELEVATION_ABOVE_CUTOFF_HZ, PINNA_ELEVATION_BELOW_CUTOFF_HZ, PINNA_ELEVATION_ILD_MAX_DB,
    PINNA_ELEVATION_ITD_MAX_SECONDS, PINNA_LATERAL_EPSILON, PINNA_MAX_CUTOFF_HZ,
    PINNA_NOTCH_CENTER_HZ, PINNA_NOTCH_MAX_DEPTH, PINNA_NOTCH_Q, PINNA_REAR_CUTOFF_HZ,
    air_absorption_lowpass_cutoff_hz, air_absorption_lowpass_cutoff_hz_at, atmosphere_valid,
    biquad_lowpass_butterworth_coeffs, directional_cone_gain, head_shadow_cutoff_hz,
    iso9613_air_absorption_db_per_m, iso9613_air_absorption_db_per_m_at,
    occlusion_muffle_cutoff_hz, pinna_cutoff_hz, pinna_elevation_ild_db,
    pinna_elevation_itd_seconds, pinna_notch_depth, sabine_eyring_rt60, spatial_gains,
    trace_voxel_occlusion_gain,
};

/// Evaluates Woodworth's spherical-head Interaural Time Difference (ITD) in seconds
/// for horizontal azimuth `azimuth_rad` (`-pi/2..=pi/2`), `head_radius_m`, and `speed_of_sound_m_s`.
/// Positive azimuth (source to the listener's right) returns a positive ITD.
#[must_use]
pub fn woodworth_itd_seconds(azimuth_rad: f32, head_radius_m: f32, speed_of_sound_m_s: f32) -> f32 {
    if !azimuth_rad.is_finite()
        || !head_radius_m.is_finite()
        || head_radius_m <= 0.0
        || !speed_of_sound_m_s.is_finite()
        || speed_of_sound_m_s <= 0.0
    {
        return 0.0;
    }
    let theta = azimuth_rad.clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
    let abs_theta = theta.abs();
    let delay = (head_radius_m / speed_of_sound_m_s) * (abs_theta + abs_theta.sin());
    delay.copysign(theta)
}
/// Standard adult head radius used by Woodworth ITD spatialization (metres).
pub const WOODWORTH_HEAD_RADIUS_M: f32 = 0.0875;
/// Maximum supported per-voice absolute interaural time delay (seconds).
/// The Woodworth maximum over the authored `-50..=60 °C` atmosphere range is
/// about `0.00075 s`, so this bound has headroom while keeping delay-line
/// memory bounded (193 samples per ear at 192 kHz).
pub const MAX_INTERAURAL_DELAY_SECONDS: f32 = 0.001;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
static NEXT_MIXER: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioError {
    InvalidFormat,
    InvalidGain,
    InvalidSpatial,
    Capacity,
    InvalidVoice,
    InvalidBus,
    Exhausted,
}

impl std::fmt::Display for AudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "audio error: {self:?}")
    }
}
impl std::error::Error for AudioError {}

/// Immutable stereo PCM at an explicit sample rate; samples must be finite and within [-1, 1].
#[derive(Clone, Debug)]
pub struct Clip {
    rate: u32,
    frames: Arc<[[f32; 2]]>,
}
impl Clip {
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.rate
    }
    /// Whether two handles refer to the same immutable PCM allocation.
    #[must_use]
    pub fn shares_pcm(&self, other: &Self) -> bool {
        self.rate == other.rate && Arc::ptr_eq(&self.frames, &other.frames)
    }
    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    /// # Errors
    /// Rejects zero rate, empty clips, and samples outside finite [-1, 1].
    pub fn new(rate: u32, frames: Vec<[f32; 2]>) -> Result<Self, AudioError> {
        if rate == 0
            || frames.is_empty()
            || frames
                .iter()
                .flatten()
                .any(|x| !x.is_finite() || !(-1.0..=1.0).contains(x))
        {
            return Err(AudioError::InvalidFormat);
        }
        Ok(Self {
            rate,
            frames: frames.into(),
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceId {
    owner: u64,
    serial: u64,
}
#[derive(Clone, Copy, Debug)]
struct Gain {
    current: f64,
    target: f64,
    remaining: u32,
}
impl Gain {
    fn new(value: f32) -> Self {
        Self {
            current: f64::from(value),
            target: f64::from(value),
            remaining: 0,
        }
    }
    fn retarget(&mut self, value: f32, frames: u32) {
        self.target = f64::from(value);
        self.remaining = frames;
        if frames == 0 {
            self.current = self.target;
        }
    }
    fn advance(&mut self) {
        if self.remaining > 0 {
            self.current += (self.target - self.current) / f64::from(self.remaining);
            self.remaining -= 1;
            if self.remaining == 0 {
                self.current = self.target;
            }
        }
    }
}
/// Per-voice stereo 2nd-order Butterworth low-pass in transposed direct form II.
/// `f64` history keeps long-running filters stable; coefficients come from
/// [`biquad_lowpass_butterworth_coeffs`] so the response matches the pure acoustic helper.
/// If arithmetic ever produces a nonfinite result, that channel's history is discarded
/// and the frame is treated as silent instead of leaking NaN into the mix.
#[derive(Clone, Copy, Debug)]
struct LowPass {
    cutoff_hz: f32,
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    state: [[f64; 2]; 2],
}
impl LowPass {
    fn new(cutoff_hz: f32, [b0, b1, b2, a1, a2]: [f32; 5]) -> Self {
        Self {
            cutoff_hz,
            b0: f64::from(b0),
            b1: f64::from(b1),
            b2: f64::from(b2),
            a1: f64::from(a1),
            a2: f64::from(a2),
            state: [[0.0; 2]; 2],
        }
    }
    fn retune(&mut self, cutoff_hz: f32, [b0, b1, b2, a1, a2]: [f32; 5]) {
        self.cutoff_hz = cutoff_hz;
        self.b0 = f64::from(b0);
        self.b1 = f64::from(b1);
        self.b2 = f64::from(b2);
        self.a1 = f64::from(a1);
        self.a2 = f64::from(a2);
    }
    fn reset(&mut self) {
        self.state = [[0.0; 2]; 2];
    }
    fn process(&mut self, channel: usize, sample: f32) -> f32 {
        let x = f64::from(sample);
        let z1 = self.state[channel][0];
        let z2 = self.state[channel][1];
        let y = self.b0 * x + z1;
        let next_z1 = self.b1 * x - self.a1 * y + z2;
        let next_z2 = self.b2 * x - self.a2 * y;
        let out = y as f32;
        if out.is_finite() && next_z1.is_finite() && next_z2.is_finite() {
            self.state[channel] = [next_z1, next_z2];
            out
        } else {
            self.state[channel] = [0.0; 2];
            0.0
        }
    }
}
/// Magnitude ceiling for restored head-shadow far-ear filter memory.
const HEAD_SHADOW_STATE_LIMIT: f64 = 1.0e6;
/// Magnitude ceiling for restored pinna filter memory.
const PINNA_STATE_LIMIT: f64 = 1.0e6;
/// Head-shadow far-ear cutoff design ceiling as a fraction of the mixer rate,
/// matching the spatial low-pass Nyquist guard.
const HEAD_SHADOW_NYQUIST_RATIO: f32 = 0.45;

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
struct HeadShadowFilter {
    /// Far-ear side code ([`HEAD_SHADOW_FAR_LEFT`] or [`HEAD_SHADOW_FAR_RIGHT`]).
    side: u8,
    /// One-pole smoothing coefficient in `(0, 1]`.
    alpha: f64,
    /// Previous far-ear output `y[n-1]`.
    memory: f64,
}
impl HeadShadowFilter {
    fn alpha(rate: u32, strength: f32) -> f64 {
        let cutoff = head_shadow_cutoff_hz(strength).min(rate as f32 * HEAD_SHADOW_NYQUIST_RATIO);
        let omega = 2.0 * std::f64::consts::PI * f64::from(cutoff) / f64::from(rate);
        1.0 - (-omega).exp()
    }
    fn new(rate: u32, strength: f32, side: u8, memory: f64) -> Self {
        Self {
            side,
            alpha: Self::alpha(rate, strength),
            memory,
        }
    }
    fn retune(&mut self, rate: u32, strength: f32) {
        self.alpha = Self::alpha(rate, strength);
    }
    fn process(&mut self, sample: [f32; 2]) -> [f32; 2] {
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
struct PinnaFilter {
    /// Requested cutoff in Hz (`0 < cutoff <= PINNA_MAX_CUTOFF_HZ`).
    cutoff_hz: f32,
    /// One-pole smoothing coefficient in `(0, 1]`.
    alpha: f64,
    /// Previous output `y[n-1]` per ear.
    memory: [f64; 2],
}
impl PinnaFilter {
    fn alpha(rate: u32, cutoff_hz: f32) -> f64 {
        let cutoff = cutoff_hz.min(rate as f32 * HEAD_SHADOW_NYQUIST_RATIO);
        let omega = 2.0 * std::f64::consts::PI * f64::from(cutoff) / f64::from(rate);
        1.0 - (-omega).exp()
    }
    fn new(rate: u32, cutoff_hz: f32, memory: [f64; 2]) -> Self {
        Self {
            cutoff_hz,
            alpha: Self::alpha(rate, cutoff_hz),
            memory,
        }
    }
    fn retune(&mut self, rate: u32, cutoff_hz: f32) {
        self.cutoff_hz = cutoff_hz;
        self.alpha = Self::alpha(rate, cutoff_hz);
    }
    fn reset(&mut self) {
        self.memory = [0.0; 2];
    }
    fn process(&mut self, sample: [f32; 2]) -> [f32; 2] {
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

#[derive(Clone, Copy, Debug)]
struct SampleRange {
    start: usize,
    end: usize,
}
#[derive(Debug)]
struct Voice {
    id: VoiceId,
    clip: Clip,
    cursor: usize,
    /// Optional playable sub-range; `None` is unrestricted full-clip playback
    /// (the legacy bit-identical path).
    range: Option<SampleRange>,
    bus: usize,
    gain: Gain,
    channels: [Gain; 2],
    looping: bool,
    paused: bool,
    fraction: f32,
    speed: f32,
    /// Per-voice post-mix reverb send in `[0, 1]`; `1.0` is the legacy full send.
    reverb_send: f32,
    /// Signed interaural time delay in seconds; positive = source to the right,
    /// so the right ear leads and the left ear is delayed. `0.0` is an exact
    /// legacy bypass.
    itd: f32,
    /// Per-ear fractional delay lines, present iff `itd != 0.0`.
    itd_delay: Option<ItdDelay>,
    /// Head-shadow strength in `[0, 1]` (`0` = exact bypass).
    head_shadow: f32,
    /// Far-ear one-pole filter, present iff `head_shadow > 0.0` and `itd != 0.0`
    /// (far-ear side derived from the ITD sign).
    head_shadow_filter: Option<HeadShadowFilter>,
    /// Front/back + elevation pinna low-pass, present iff the derived cue cutoff
    /// is `Some` (level front-hemisphere/center bypass is `None`).
    pinna: Option<PinnaFilter>,
    /// Front/back spectral notch, present iff the derived rear notch depth is
    /// nonzero and the cutoff cue is active; bypass is `None`.
    pinna_notch: Option<PinnaNotch>,
    /// Remaining zero-input frames used to drain a trailing ear after a
    /// non-looping clip ends while ITD is active; zero for active voices and
    /// the exact legacy path. Bounded by [`itd_max_delay_samples`]. The count
    /// covers ITD delay taps only (`ceil(d)`); the far-ear head-shadow one-pole
    /// is processed during these frames, but residual IIR memory is dropped
    /// when the voice releases (looping voices keep it).
    tail_remaining: usize,
    lowpass: Option<LowPass>,
    /// Optional authored filter chain (distortion → low-pass → high-pass →
    /// chorus → echo), present only while at least one authored filter is
    /// configured. `None` is the exact legacy sample path.
    filters: Option<FilterChain>,
    /// Remaining zero-input drain frames during which the authored filter
    /// chain (and the spatial low-pass) still emits its echo/chorus tail.
    /// Counted inside `tail_remaining` and bounded by
    /// [`AUDIO_FILTER_MAX_TAIL_FRAMES`].
    filter_tail_remaining: usize,
}
impl Voice {
    /// Effective absolute frame bounds `[start, end)` for this voice. Unrestricted
    /// voices span the whole clip (`0..clip length`).
    fn play_bounds(&self) -> (usize, usize) {
        self.range.map_or((0, self.clip.frames.len()), |range| {
            (range.start, range.end)
        })
    }
}

/// Reconciles the head-shadow filter with the current strength and ITD sign.
/// Changing strength with the same far-ear side retunes the cutoff while
/// preserving filter memory; a side change (ITD sign flip) starts a fresh
/// filter; strength 0 or ITD 0 drops the filter entirely.
fn sync_head_shadow(voice: &mut Voice, rate: u32) {
    let desired_side = if voice.itd > 0.0 {
        Some(HEAD_SHADOW_FAR_LEFT)
    } else if voice.itd < 0.0 {
        Some(HEAD_SHADOW_FAR_RIGHT)
    } else {
        None
    };
    let desired = if voice.head_shadow > 0.0 {
        desired_side
    } else {
        None
    };
    match (desired, voice.head_shadow_filter.as_mut()) {
        (Some(side), Some(filter)) if filter.side == side => {
            filter.retune(rate, voice.head_shadow);
        }
        (Some(side), _) => {
            voice.head_shadow_filter =
                Some(HeadShadowFilter::new(rate, voice.head_shadow, side, 0.0));
        }
        (None, _) => {
            voice.head_shadow_filter = None;
        }
    }
}

/// Advances one voice by one output frame and returns its spatialized stereo
/// sample plus whether the voice releases capacity after this frame. Active
/// voices read/resample the clip, run the optional authored filter chain
/// (distortion → low-pass → high-pass → chorus → echo), then the optional
/// spatial low-pass, then per-ear fractional ITD, then the optional far-ear
/// head-shadow one-pole, then the optional pinna low-pass/notch on both ears;
/// the head-shadow near ear stays untouched. Non-looping voices with active ITD
/// or an echo/chorus wet tail stay alive to drain with zero input: the authored
/// filter chain and spatial low-pass run while `filter_tail_remaining > 0`, then
/// ITD/head-shadow/pinna (and any ITD flush frames) continue. Without authored
/// filters or echo/chorus tail the drain length is ITD-only (`ceil(d)`), the
/// legacy path. Draining always implies `looping == false`; `set_looping(true)`
/// cancels the tail and restarts at cursor 0. When the drain ends the voice
/// releases and any residual IIR state is discarded rather than drained further.
#[expect(
    clippy::too_many_lines,
    reason = "one frame through the authored filter chain, spatial chain and filter/ITD drain"
)]
fn next_voice_sample(voice: &mut Voice, rate: u32) -> ([f32; 2], bool) {
    if voice.tail_remaining > 0 {
        // Drain a one-shot voice's tail with zero input. While the authored
        // filter chain still has an echo/chorus tail to emit, feed the zeros
        // through the chain and the spatial low-pass; once that tail is done
        // only already-scheduled ITD/head-shadow/pinna output remains.
        let mut input = [0.0, 0.0];
        if voice.filter_tail_remaining > 0 {
            if let Some(filters) = voice.filters.as_mut() {
                input = filters.process(input, rate);
            }
            if let Some(lowpass) = voice.lowpass.as_mut() {
                input = [lowpass.process(0, input[0]), lowpass.process(1, input[1])];
            }
            voice.filter_tail_remaining -= 1;
        }
        let delayed = match voice.itd_delay.as_mut() {
            Some(delay) => delay.process(input),
            None => input,
        };
        let shadowed = match voice.head_shadow_filter.as_mut() {
            Some(filter) => filter.process(delayed),
            None => delayed,
        };
        let spatialized = match voice.pinna.as_mut() {
            Some(filter) => filter.process(shadowed),
            None => shadowed,
        };
        let notched = match voice.pinna_notch.as_mut() {
            Some(notch) => notch.process(spatialized),
            None => spatialized,
        };
        voice.tail_remaining -= 1;
        return (notched, voice.tail_remaining == 0);
    }
    let (play_start, play_end) = voice.play_bounds();
    let current = voice.clip.frames[voice.cursor];
    let next = if voice.cursor + 1 < play_end {
        voice.clip.frames[voice.cursor + 1]
    } else if voice.looping {
        voice.clip.frames[play_start]
    } else {
        current
    };
    let sample = [
        current[0] + (next[0] - current[0]) * voice.fraction,
        current[1] + (next[1] - current[1]) * voice.fraction,
    ];
    // Authored filters run on the resampled source sample before the spatial
    // propagation chain; `None` is an exact copy so legacy voices stay
    // bit-identical.
    let filtered = match voice.filters.as_mut() {
        Some(filters) => filters.process(sample, rate),
        None => sample,
    };
    // Bypass is an exact copy so unfiltered voices keep bit-identical output.
    let filtered = match voice.lowpass.as_mut() {
        Some(lowpass) => [
            lowpass.process(0, filtered[0]),
            lowpass.process(1, filtered[1]),
        ],
        None => filtered,
    };
    let delayed = match voice.itd_delay.as_mut() {
        Some(delay) => delay.process(filtered),
        None => filtered,
    };
    // Head shadow applies after ITD and before gain/bus/channel and dry/wet
    // routing; the near ear passes through untouched.
    let shadowed = match voice.head_shadow_filter.as_mut() {
        Some(filter) => filter.process(delayed),
        None => delayed,
    };
    // Pinna front/back + elevation cue applies after head shadow and before
    // gain/bus/channel and dry/wet routing; both ears share the same low-pass.
    let spatialized = match voice.pinna.as_mut() {
        Some(filter) => filter.process(shadowed),
        None => shadowed,
    };
    let spatialized = match voice.pinna_notch.as_mut() {
        Some(notch) => notch.process(spatialized),
        None => spatialized,
    };
    voice.fraction += voice.speed;
    let mut release = false;
    while voice.fraction >= 1.0 {
        voice.fraction -= 1.0;
        voice.cursor += 1;
        if voice.cursor == play_end {
            if voice.looping {
                voice.cursor = play_start;
            } else {
                // Keep the voice alive just long enough to emit the lagging
                // ear's delayed tail (ceil(fractional delay), bounded by the
                // ring's max delay) plus the authored echo/chorus tail. The
                // legacy zero-filter path keeps exactly the ITD-only count.
                let itd_tail = if voice.itd_delay.is_some() {
                    itd_tail_samples(voice.itd, rate)
                } else {
                    0
                };
                let filter_tail = voice
                    .filters
                    .as_ref()
                    .map_or(0, |filters| filters.settings.tail_frames(rate));
                let tail = filter_tail.saturating_add(itd_tail);
                if tail > 0 {
                    voice.cursor = play_end;
                    voice.fraction = 0.0;
                    voice.tail_remaining = tail;
                    voice.filter_tail_remaining = filter_tail;
                } else {
                    release = true;
                }
                break;
            }
        }
    }
    (spatialized, release)
}

/// Discards per-voice low-pass, ITD delay, head-shadow, pinna and notch history,
/// resets the authored filter chain (delay lines cleared, chorus phase zero) and
/// cancels any pending drain tail. Used by seeks and by range updates that
/// relocate the cursor (playback discontinuities).
fn reset_voice_filters(voice: &mut Voice) {
    if let Some(lowpass) = voice.lowpass.as_mut() {
        lowpass.reset();
    }
    if let Some(filters) = voice.filters.as_mut() {
        filters.reset();
    }
    if let Some(delay) = voice.itd_delay.as_mut() {
        delay.reset();
    }
    if let Some(filter) = voice.head_shadow_filter.as_mut() {
        filter.memory = 0.0;
    }
    if let Some(pinna) = voice.pinna.as_mut() {
        pinna.reset();
    }
    if let Some(notch) = voice.pinna_notch.as_mut() {
        notch.reset();
    }
    voice.tail_remaining = 0;
    voice.filter_tail_remaining = 0;
}

/// Fixed voice capacity and fixed bus count. Render performs no allocations.
/// Summed output is clamped to [-1, 1]; this is not a dynamics limiter.
#[derive(Debug)]
pub struct Mixer {
    owner: u64,
    serial: u64,
    rate: u32,
    voices: Vec<Option<Voice>>,
    buses: Vec<Gain>,
    reverb: Option<Reverb>,
}
impl Mixer {
    /// # Errors
    /// Rejects empty configuration or exhausted process identity space.
    pub fn new(rate: u32, voices: usize, buses: usize) -> Result<Self, AudioError> {
        if rate == 0 || voices == 0 || buses == 0 {
            return Err(AudioError::InvalidFormat);
        }
        let owner = NEXT_MIXER
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |x| x.checked_add(1))
            .map_err(|_| AudioError::Exhausted)?;
        Ok(Self {
            owner,
            serial: 0,
            rate,
            voices: (0..voices).map(|_| None).collect(),
            buses: vec![Gain::new(1.0); buses],
            reverb: None,
        })
    }
    /// # Errors
    /// Rejects invalid gain, bus, mismatched sample rate or full voice capacity.
    pub fn play(
        &mut self,
        clip: Clip,
        bus: usize,
        gain: f32,
        looping: bool,
    ) -> Result<VoiceId, AudioError> {
        self.play_impl(clip, bus, gain, looping, None)
    }
    /// Starts a voice constrained to the playable sub-range `range` (absolute
    /// clip seconds). A newly played ranged voice starts at the range start
    /// frame instead of frame 0; `None` is identical to [`Self::play`]. The
    /// range is validated against the clip duration before a voice slot is
    /// consumed. With looping enabled the voice wraps to the range start at the
    /// range end; otherwise it stops at the range end (with the same bounded
    /// ITD drain tail as a full-clip one-shot).
    /// # Errors
    /// Rejects invalid gain, invalid or out-of-clip ranges, bus, mismatched
    /// sample rate or full voice capacity.
    pub fn play_with_range(
        &mut self,
        clip: Clip,
        bus: usize,
        gain: f32,
        looping: bool,
        range: Option<VoiceRange>,
    ) -> Result<VoiceId, AudioError> {
        self.play_impl(clip, bus, gain, looping, range)
    }
    fn play_impl(
        &mut self,
        clip: Clip,
        bus: usize,
        gain: f32,
        looping: bool,
        range: Option<VoiceRange>,
    ) -> Result<VoiceId, AudioError> {
        valid_gain(gain)?;
        if bus >= self.buses.len() {
            return Err(AudioError::InvalidBus);
        }
        if clip.rate != self.rate {
            return Err(AudioError::InvalidFormat);
        }
        let range = range
            .map(|range| {
                range
                    .frame_bounds(self.rate, clip.frame_count())
                    .map(|(start, end)| SampleRange { start, end })
            })
            .transpose()?;
        let slot = self
            .voices
            .iter_mut()
            .find(|x| x.is_none())
            .ok_or(AudioError::Capacity)?;
        let serial = self.serial.checked_add(1).ok_or(AudioError::Exhausted)?;
        self.serial = serial;
        let id = VoiceId {
            owner: self.owner,
            serial,
        };
        *slot = Some(Voice {
            id,
            clip,
            cursor: range.map_or(0, |range| range.start),
            range,
            bus,
            gain: Gain::new(gain),
            channels: [Gain::new(1.0); 2],
            looping,
            paused: false,
            fraction: 0.0,
            speed: 1.0,
            reverb_send: 1.0,
            itd: 0.0,
            itd_delay: None,
            head_shadow: 0.0,
            head_shadow_filter: None,
            pinna: None,
            pinna_notch: None,
            tail_remaining: 0,
            lowpass: None,
            filters: None,
            filter_tail_remaining: 0,
        });
        Ok(id)
    }
    /// # Errors
    /// Rejects foreign, stopped or finished voices.
    pub fn stop(&mut self, id: VoiceId) -> Result<(), AudioError> {
        let slot = self
            .voices
            .iter_mut()
            .find(|v| v.as_ref().is_some_and(|v| v.id == id))
            .ok_or(AudioError::InvalidVoice)?;
        *slot = None;
        Ok(())
    }
    /// Moves a voice cursor to an absolute clip position in seconds. A seek is a
    /// discontinuity: low-pass, ITD delay, far-ear head-shadow, pinna and notch
    /// filter memory plus the authored filter chain (delay lines cleared, chorus
    /// phase zero) are reset, any pending drain tail is cancelled, and the
    /// cursor jumps to the new frame while strength/side/cutoff/range/filter
    /// settings are preserved.
    ///
    /// Seeks are always relative to the absolute clip start, never the range
    /// start. For a voice with a playable sub-range `[start, end)`, a target
    /// before the range clamps to the range start frame and a target at/after the
    /// range end clamps to the last frame of the range (`end - 1`) for both
    /// looping and non-looping voices; the returned time is the actual clamped
    /// frame time.
    /// # Errors
    /// Rejects nonfinite/negative times or foreign, stopped voices.
    pub fn seek_seconds(&mut self, id: VoiceId, seconds: f64) -> Result<f32, AudioError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(AudioError::InvalidFormat);
        }
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        let mut frame = ((seconds * f64::from(voice.clip.rate)) as usize)
            .min(voice.clip.frames.len().saturating_sub(1));
        if let Some(range) = voice.range {
            frame = frame.clamp(range.start, range.end.saturating_sub(1));
        }
        voice.cursor = frame;
        voice.fraction = 0.0;
        // A seek is a discontinuity; discard filter and ITD delay history instead
        // of ringing into the new position, and cancel any pending drain tail.
        reset_voice_filters(voice);
        Ok((frame as f64 / f64::from(voice.clip.rate)) as f32)
    }

    /// Current cursor position of a playing voice in absolute clip seconds.
    /// Ranged voices report the absolute cursor (range-start .. range-end), never
    /// a time relative to the range start. While draining an ITD tail after a
    /// one-shot range ends, this reports the range end time.
    #[must_use]
    pub fn voice_time(&self, id: VoiceId) -> Option<f32> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .map(|v| v.cursor as f32 / v.clip.rate as f32)
    }

    /// Effective playable range of a playing voice in absolute clip seconds, or
    /// `None` for an unknown/stopped/finished voice. Unrestricted voices report
    /// `(0, clip duration)`; ranged voices report the frame-rounded bounds.
    #[must_use]
    pub fn voice_range(&self, id: VoiceId) -> Option<VoiceRange> {
        self.voices.iter().flatten().find(|v| v.id == id).map(|v| {
            let (start, end) = v.play_bounds();
            VoiceRange {
                start_seconds: start as f32 / v.clip.rate as f32,
                end_seconds: end as f32 / v.clip.rate as f32,
            }
        })
    }

    /// Frame count of the immutable clip backing a playing voice, or `None` for
    /// an unknown/stopped/finished voice. Clip duration is `frame_count / rate`.
    #[must_use]
    pub fn voice_clip_frames(&self, id: VoiceId) -> Option<usize> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .map(|v| v.clip.frames.len())
    }

    /// Sets or clears the playable sub-range of a playing voice in absolute clip
    /// seconds.
    ///
    /// `None` restores unrestricted full-clip playback while keeping the current
    /// cursor. Ranges are validated against the clip duration and converted to
    /// absolute frame bounds; equivalent frame bounds are a no-op except for
    /// recording whether the range is explicit. When the frame bounds change:
    /// - a cursor already inside the new range keeps its cursor, fraction and
    ///   filter/delay history;
    /// - a one-shot filter/ITD drain whose end still equals the new range end
    ///   keeps the pending drain;
    /// - otherwise the cursor relocates to the new range start, the fraction is
    ///   cleared, any pending drain tail is cancelled and low-pass/ITD/head-
    ///   shadow/pinna/notch plus authored filter histories are reset as a
    ///   playback discontinuity.
    ///
    /// Malformed, reversed or out-of-clip ranges leave the voice unchanged.
    /// # Errors
    /// Rejects invalid ranges or foreign, stopped or finished voices.
    pub fn set_voice_range(
        &mut self,
        id: VoiceId,
        range: Option<VoiceRange>,
    ) -> Result<(), AudioError> {
        if range.is_some_and(|range| !range.valid()) {
            return Err(AudioError::InvalidFormat);
        }
        let rate = self.rate;
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        let clip_frames = voice.clip.frame_count();
        let new_range = range
            .map(|range| {
                range
                    .frame_bounds(rate, clip_frames)
                    .map(|(start, end)| SampleRange { start, end })
            })
            .transpose()?;
        let old_bounds = voice.play_bounds();
        let new_bounds = new_range.map_or((0, clip_frames), |range| (range.start, range.end));
        voice.range = new_range;
        if old_bounds == new_bounds {
            return Ok(());
        }
        if voice.tail_remaining > 0 && voice.cursor == new_bounds.1 && !voice.looping {
            return Ok(());
        }
        if voice.tail_remaining > 0 || voice.cursor < new_bounds.0 || voice.cursor >= new_bounds.1 {
            voice.cursor = new_bounds.0;
            voice.fraction = 0.0;
            reset_voice_filters(voice);
        }
        Ok(())
    }

    /// Routes a voice to another existing bus.
    /// # Errors
    /// Rejects unknown buses or foreign, stopped/finished voices.
    pub fn set_voice_bus(&mut self, id: VoiceId, bus: usize) -> Result<(), AudioError> {
        if bus >= self.buses.len() {
            return Err(AudioError::InvalidBus);
        }
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        voice.bus = bus;
        Ok(())
    }

    /// Current bus of a playing voice.
    #[must_use]
    pub fn voice_bus(&self, id: VoiceId) -> Option<usize> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .map(|v| v.bus)
    }

    /// Changes whether a voice loops at its end.
    /// # Errors
    /// Rejects foreign, stopped or finished voices.
    /// Enables or disables looping for a playing voice.
    ///
    /// Enabling looping on a one-shot voice that is currently in its ITD drain
    /// tail (the clip or ranged interval already ended and only lagging-ear
    /// history is pending) cancels the drain, restarts the cursor at frame 0
    /// (or the range start for a ranged voice) and retains low-pass,
    /// ITD delay and far-ear head-shadow filter history so the delayed tail
    /// feeds into the loop. The voice then continues looping normally and remains
    /// checkpointable/restorable
    /// (`cursor < clip length`, `tail == 0`). Disabling looping during normal
    /// playback is unchanged: the voice plays to the current clip end and then
    /// drains/releases (or releases immediately with ITD zero).
    /// # Errors
    /// Rejects foreign, stopped or finished voices.
    pub fn set_looping(&mut self, id: VoiceId, looping: bool) -> Result<(), AudioError> {
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        if looping && voice.tail_remaining > 0 {
            voice.cursor = voice.range.map_or(0, |range| range.start);
            voice.fraction = 0.0;
            voice.tail_remaining = 0;
            voice.filter_tail_remaining = 0;
        }
        voice.looping = looping;
        Ok(())
    }

    /// Whether a playing voice loops.
    #[must_use]
    pub fn looping(&self, id: VoiceId) -> Option<bool> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .map(|v| v.looping)
    }

    /// Changes a voice playback speed in `0.25..=4.0`.
    /// # Errors
    /// Rejects invalid speed or foreign, stopped/finished voices.
    pub fn set_speed(&mut self, id: VoiceId, speed: f32) -> Result<(), AudioError> {
        if !speed.is_finite() || !(0.25..=4.0).contains(&speed) {
            return Err(AudioError::InvalidFormat);
        }
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        voice.speed = speed;
        Ok(())
    }

    /// Playback speed of a playing voice.
    #[must_use]
    pub fn speed(&self, id: VoiceId) -> Option<f32> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .map(|v| v.speed)
    }

    /// Sets the signed interaural time delay in seconds (`+/- 0.001 s`). Positive
    /// ITD means the source is to the listener's right, so the right ear leads
    /// and the left ear is delayed by `d = min(|itd| * rate, round(0.001*rate))`
    /// samples with linear interpolation between the two adjacent taps; negative
    /// ITD delays the right ear instead. Zero delay and exact integer taps
    /// (including a one-sample delay) add no interpolation arithmetic and keep
    /// the legacy bit-exact path. The delay is applied per ear after the voice
    /// low-pass, before head shadow and gain/bus/channel and dry/reverb routing.
    ///
    /// `0.0` is an exact legacy bypass (`-0.0` is normalized to `+0.0`) and
    /// releases delay history. Changing between nonzero ITDs retunes the read
    /// offsets without clearing the delay lines, restarting the voice or moving
    /// its cursor. The first nonzero setting starts with empty history.
    /// A non-looping clip with active ITD keeps the voice alive for
    /// `ceil(d)` zero-input drain frames (bounded by `round(0.001 * rate)`; `0`
    /// ITD keeps the legacy immediate release) so the lagging ear's scheduled
    /// history, including a fractional second tap, is emitted before capacity is
    /// released. The same drain carries any authored echo/chorus tail (see
    /// [`Self::set_voice_filters`]); with filters active these ITD flush frames
    /// follow the filter tail. Calling with `0.0` while a one-shot is in that
    /// drain tail cancels the remaining ITD-only silent drain and releases the
    /// voice immediately, since no delayed history remains to emit; if an
    /// authored filter tail is still pending only the ITD flush is dropped and
    /// the echo/chorus tail continues. Enabling looping during drain
    /// instead restarts at cursor 0 and retains history. Retuning during drain
    /// to another nonzero ITD keeps `max(remaining, filter_tail + ceil(new d))`
    /// drain frames so the ring history can serve the new delay; any residual
    /// far-ear head-shadow IIR state is truncated at release.
    /// Head-shadow far-ear state follows the ITD sign (side flip resets filter
    /// memory; zero ITD drops the filter).
    /// # Errors
    /// Rejects nonfinite or out-of-range delays or foreign, stopped or finished voices.
    pub fn set_voice_itd(&mut self, id: VoiceId, seconds: f32) -> Result<(), AudioError> {
        if !seconds.is_finite() || seconds.abs() > MAX_INTERAURAL_DELAY_SECONDS {
            return Err(AudioError::InvalidFormat);
        }
        let seconds = if seconds == 0.0 { 0.0 } else { seconds };
        let rate = self.rate;
        let slot = self
            .voices
            .iter_mut()
            .find(|slot| slot.as_ref().is_some_and(|v| v.id == id))
            .ok_or(AudioError::InvalidVoice)?;
        let voice = slot.as_mut().ok_or(AudioError::InvalidVoice)?;
        if seconds == 0.0 {
            if voice.tail_remaining > 0 && voice.filter_tail_remaining == 0 {
                // No delayed or authored-filter history remains to emit: cancel
                // silent drain frames and release capacity immediately.
                *slot = None;
                return Ok(());
            }
            voice.itd = 0.0;
            voice.itd_delay = None;
            if voice.tail_remaining > 0 {
                // Only the echo/chorus filter tail remains; ITD's flush frames
                // are no longer needed.
                voice.tail_remaining = voice.filter_tail_remaining;
            }
        } else {
            match voice.itd_delay.as_mut() {
                Some(delay) => delay.retune(rate, seconds),
                None => voice.itd_delay = Some(ItdDelay::new(rate, seconds)),
            }
            if voice.tail_remaining > 0 {
                voice.tail_remaining = voice.tail_remaining.max(
                    voice
                        .filter_tail_remaining
                        .saturating_add(itd_tail_samples(seconds, rate)),
                );
            }
            voice.itd = seconds;
        }
        sync_head_shadow(voice, rate);
        Ok(())
    }

    /// Signed interaural time delay in seconds, or `None` for an unknown/stopped voice.
    #[must_use]
    pub fn voice_itd(&self, id: VoiceId) -> Option<f32> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .map(|v| v.itd)
    }

    /// Sets the head-shadow strength in `[0, 1]` (`0.0` = exact bypass). The
    /// far ear (left for positive ITD, right for negative ITD) is low-passed by
    /// a one-pole filter whose cutoff falls linearly from 20 kHz at strength 0
    /// to 1.5 kHz at strength 1; the near ear is untouched. Changing strength
    /// with the same far-ear side retunes the cutoff without clearing filter
    /// memory, restarting the voice or moving its cursor; a zero strength (or
    /// zero ITD) drops the filter. Head shadow applies after ITD and before
    /// gain/bus/channel and dry/reverb routing. During an ITD drain tail, a
    /// same-side strength change preserves the filter memory/side and leaves the
    /// pending ITD drain intact; strength 0 clears the filter while the ITD
    /// drain continues unfiltered. The far-ear one-pole has unity DC gain
    /// (constant input converges to the same DC as the near ear), and residual
    /// IIR state is truncated when a one-shot voice releases at the end of its
    /// bounded ITD drain.
    /// # Errors
    /// Rejects nonfinite/out-of-range strengths or foreign, stopped or finished voices.
    pub fn set_voice_head_shadow(&mut self, id: VoiceId, strength: f32) -> Result<(), AudioError> {
        if !strength.is_finite() || !(0.0..=MAX_HEAD_SHADOW_STRENGTH).contains(&strength) {
            return Err(AudioError::InvalidFormat);
        }
        let strength = if strength == 0.0 { 0.0 } else { strength };
        let rate = self.rate;
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        voice.head_shadow = strength;
        sync_head_shadow(voice, rate);
        Ok(())
    }

    /// Head-shadow strength in `[0, 1]`, or `None` for an unknown/stopped voice.
    #[must_use]
    pub fn head_shadow(&self, id: VoiceId) -> Option<f32> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .map(|v| v.head_shadow)
    }

    /// Sets or clears the front/back + elevation pinna cue for one voice.
    ///
    /// `Some(cutoff_hz)` applies one bounded one-pole low-pass to both ears after
    /// ITD/head shadow and before gain/bus/channel and dry/wet routing; `None` is
    /// the exact bit-identical bypass used for level front-hemisphere, center,
    /// non-spatial and listenerless geometry and also clears any front/back
    /// spectral notch. Retuning the cutoff preserves filter memory, and
    /// re-applying the same cutoff is a no-op. The scene runtime derives the
    /// cutoff with [`pinna_cutoff_hz`]; callers may also set it directly (for
    /// example in mixer tests or custom hosts). See
    /// [`Self::set_voice_pinna_notch`] for the rear spectral notch applied after
    /// this low-pass.
    /// # Errors
    /// Rejects nonfinite/out-of-range cutoffs (`0 < cutoff <= 20 kHz`) or foreign,
    /// stopped or finished voices.
    pub fn set_voice_pinna(&mut self, id: VoiceId, cutoff: Option<f32>) -> Result<(), AudioError> {
        let cutoff = match cutoff {
            Some(hz) if hz.is_finite() && hz > 0.0 && hz <= PINNA_MAX_CUTOFF_HZ => Some(hz),
            Some(_) => return Err(AudioError::InvalidFormat),
            None => None,
        };
        let rate = self.rate;
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        match cutoff {
            Some(hz) => {
                if let Some(pinna) = voice.pinna.as_mut() {
                    pinna.retune(rate, hz);
                } else {
                    voice.pinna = Some(PinnaFilter::new(rate, hz, [0.0; 2]));
                }
            }
            None => {
                voice.pinna = None;
                voice.pinna_notch = None;
            }
        }
        Ok(())
    }

    /// Pinna low-pass cutoff in Hz, or `None` when bypassed or for an
    /// unknown/stopped voice.
    #[must_use]
    pub fn pinna(&self, id: VoiceId) -> Option<f32> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .and_then(|v| v.pinna.as_ref().map(|pinna| pinna.cutoff_hz))
    }

    /// Sets or clears the front/back spectral notch mix depth for one voice.
    ///
    /// `depth == 0.0` clears the notch (exact bypass); nonzero values in
    /// `(0, 1]` apply a bounded two-pole notch at [`PINNA_NOTCH_CENTER_HZ`] to
    /// both ears after the pinna low-pass. A notch requires an active pinna
    /// cutoff (`set_voice_pinna(Some(..))`); retuning depth preserves biquad
    /// memory, and `set_voice_pinna(None)` clears both cues.
    /// # Errors
    /// Rejects nonfinite/out-of-range depths, a notch without an active pinna
    /// cutoff, or foreign, stopped or finished voices.
    pub fn set_voice_pinna_notch(&mut self, id: VoiceId, depth: f32) -> Result<(), AudioError> {
        if !depth.is_finite() || !(0.0..=1.0).contains(&depth) {
            return Err(AudioError::InvalidFormat);
        }
        let rate = self.rate;
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        if depth == 0.0 {
            voice.pinna_notch = None;
            return Ok(());
        }
        if voice.pinna.is_none() {
            return Err(AudioError::InvalidFormat);
        }
        if let Some(notch) = voice.pinna_notch.as_mut() {
            notch.retune(rate, depth);
        } else {
            voice.pinna_notch = Some(PinnaNotch::new(rate, depth, [[0.0; 2]; 2]));
        }
        Ok(())
    }

    /// Pinna spectral notch mix depth in `(0, 1]`, or `None` when bypassed or
    /// for an unknown/stopped voice.
    #[must_use]
    pub fn pinna_notch(&self, id: VoiceId) -> Option<f32> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .and_then(|v| v.pinna_notch.as_ref().map(|notch| notch.depth))
    }

    /// Sets the per-voice post-mix reverb send in `[0, 1]`. Dry bus output is
    /// unaffected; the reverb input sums each voice's post-gain output multiplied
    /// by its send, and a send of `1.0` is the exact legacy full-send path.
    /// # Errors
    /// Rejects nonfinite/out-of-range sends or foreign, stopped or finished voices.
    pub fn set_reverb_send(&mut self, id: VoiceId, send: f32) -> Result<(), AudioError> {
        valid_gain(send)?;
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        voice.reverb_send = send;
        Ok(())
    }

    /// Per-voice post-mix reverb send, or `None` for an unknown/stopped voice.
    #[must_use]
    pub fn reverb_send(&self, id: VoiceId) -> Option<f32> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .map(|v| v.reverb_send)
    }

    /// # Errors
    /// Rejects foreign, stopped or finished voices.
    pub fn pause(&mut self, id: VoiceId, paused: bool) -> Result<(), AudioError> {
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        voice.paused = paused;
        Ok(())
    }
    /// # Errors
    /// Rejects unknown buses and gains outside [0, 1].
    pub fn set_bus_gain(&mut self, bus: usize, gain: f32) -> Result<(), AudioError> {
        valid_gain(gain)?;
        self.buses
            .get_mut(bus)
            .ok_or(AudioError::InvalidBus)?
            .retarget(gain, 0);
        Ok(())
    }
    /// Current bus gain.
    #[must_use]
    pub fn bus_gain(&self, bus: usize) -> Option<f32> {
        self.buses.get(bus).map(|gain| gain.current as f32)
    }

    /// Linearly ramps a bus gain over output frames, including silent frames.
    /// Zero duration sets the gain immediately; retargeting starts at current gain.
    /// # Errors
    /// Rejects unknown buses or invalid gains without changing the ramp.
    pub fn ramp_bus_gain(&mut self, bus: usize, gain: f32, frames: u32) -> Result<(), AudioError> {
        valid_gain(gain)?;
        self.buses
            .get_mut(bus)
            .ok_or(AudioError::InvalidBus)?
            .retarget(gain, frames);
        Ok(())
    }
    /// Ramps voice gain over playing frames. Pausing freezes this ramp.
    /// # Errors
    /// Rejects invalid gains and foreign, stopped or finished voices.
    pub fn ramp_voice_gain(
        &mut self,
        id: VoiceId,
        gain: f32,
        frames: u32,
    ) -> Result<(), AudioError> {
        valid_gain(gain)?;
        self.voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?
            .gain
            .retarget(gain, frames);
        Ok(())
    }
    /// Applies stereo gains, typically from `spatial_gains` for a dual-mono clip.
    /// Each channel ramps independently; pausing freezes both ramps.
    /// # Errors
    /// Rejects either invalid gain or invalid voice without partial changes.
    pub fn ramp_channel_gains(
        &mut self,
        id: VoiceId,
        gains: [f32; 2],
        frames: u32,
    ) -> Result<(), AudioError> {
        for gain in gains {
            valid_gain(gain)?;
        }
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        for (channel, gain) in voice.channels.iter_mut().zip(gains) {
            channel.retarget(gain, frames);
        }
        Ok(())
    }

    /// Sets or clears one voice's 2nd-order Butterworth low-pass cutoff in Hz.
    ///
    /// `None` removes the filter with bit-identical bypass output. Setting a cutoff
    /// on a bypassed voice starts from zero state; changing an active cutoff retunes
    /// the biquad and keeps filter history; clearing discards history. A seek also
    /// resets filter history. Cutoff and state are persisted in [`MixerCheckpoint`].
    /// # Errors
    /// Rejects nonfinite, nonpositive or Nyquist-or-higher cutoffs and foreign,
    /// stopped or finished voices. Invalid cutoffs leave the voice unchanged.
    pub fn set_voice_lowpass(
        &mut self,
        id: VoiceId,
        cutoff: Option<f32>,
    ) -> Result<(), AudioError> {
        let validated = cutoff
            .map(|hz| {
                biquad_lowpass_butterworth_coeffs(hz, self.rate as f32)
                    .map(|coeffs| (hz, coeffs))
                    .ok_or(AudioError::InvalidFormat)
            })
            .transpose()?;
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|v| v.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        if let Some((hz, coeffs)) = validated {
            if let Some(lowpass) = voice.lowpass.as_mut() {
                lowpass.retune(hz, coeffs);
            } else {
                voice.lowpass = Some(LowPass::new(hz, coeffs));
            }
        } else {
            voice.lowpass = None;
        }
        Ok(())
    }

    /// Current low-pass cutoff of a playing voice in Hz, or `None` when bypassed
    /// or unknown.
    #[must_use]
    pub fn voice_lowpass(&self, id: VoiceId) -> Option<f32> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .and_then(|v| v.lowpass.as_ref().map(|lowpass| lowpass.cutoff_hz))
    }

    /// Replaces one voice's authored Unity-style filter chain: distortion →
    /// low-pass → high-pass → chorus → echo.
    ///
    /// The chain is evaluated on the resampled source sample **before** the
    /// existing spatial propagation chain (air-absorption/occlusion low-pass,
    /// signed ITD, far-ear head shadow, pinna low-pass, pinna notch) and before
    /// gain/bus/channel and dry/wet routing. [`AudioFilterSettings::default`]
    /// removes all authored filters and restores the bit-identical legacy
    /// bypass. Calling with the current settings is a no-op. Parameter changes
    /// preserve state for retuned biquads, echo feedback and chorus modulation;
    /// a changed echo delay or chorus delay/depth layout rebuilds only that
    /// filter's delay line (cleared). Invalid settings, including delay lines
    /// over the bounded per-voice allocation, leave the voice unchanged.
    ///
    /// A non-looping voice at its clip/range end drains the authored echo/chorus
    /// wet tail with zero input for a finite bound before releasing (see
    /// [`AudioFilterSettings::tail_frames`]); looped voices keep their history
    /// across the loop point. Pausing freezes filter state. Seeking and range
    /// relocations reset it. A change while a voice is already draining re-arms
    /// the filter part of the drain from the new settings and releases the
    /// voice if no tail remains. Checkpoints persist settings and filter state;
    /// legacy checkpoints without them restore the bypass path.
    /// # Errors
    /// Rejects nonfinite/out-of-range settings, rate-dependent delay-line
    /// bounds, or foreign, stopped or finished voices.
    pub fn set_voice_filters(
        &mut self,
        id: VoiceId,
        settings: AudioFilterSettings,
    ) -> Result<(), AudioError> {
        if !settings.valid_for_rate(self.rate) {
            return Err(AudioError::InvalidFormat);
        }
        let rate = self.rate;
        let slot = self
            .voices
            .iter_mut()
            .find(|slot| slot.as_ref().is_some_and(|v| v.id == id))
            .ok_or(AudioError::InvalidVoice)?;
        let voice = slot.as_mut().ok_or(AudioError::InvalidVoice)?;
        let current = voice
            .filters
            .as_ref()
            .map_or(AudioFilterSettings::default(), |chain| chain.settings);
        if current == settings {
            return Ok(());
        }
        if settings.is_bypass() {
            voice.filters = None;
        } else if let Some(chain) = voice.filters.as_mut() {
            chain.update(settings, rate);
        } else {
            voice.filters = FilterChain::new(settings, rate);
        }
        if voice.tail_remaining > 0 {
            let itd_flush = if voice.itd_delay.is_some() {
                itd_tail_samples(voice.itd, rate)
            } else {
                0
            };
            let filter_tail = voice
                .filters
                .as_ref()
                .map_or(0, |chain| chain.settings.tail_frames(rate));
            voice.filter_tail_remaining = filter_tail;
            voice.tail_remaining = filter_tail.saturating_add(itd_flush);
            if voice.tail_remaining == 0 {
                *slot = None;
            }
        }
        Ok(())
    }

    /// Complete authored filter chain of a playing voice. A voice with no
    /// authored filters reports `Some(AudioFilterSettings::default())`; `None`
    /// means the voice is unknown, stopped or finished.
    #[must_use]
    pub fn voice_filters(&self, id: VoiceId) -> Option<AudioFilterSettings> {
        self.voices.iter().flatten().find(|v| v.id == id).map(|v| {
            v.filters
                .as_ref()
                .map_or(AudioFilterSettings::default(), |chain| chain.settings)
        })
    }

    /// Sets or clears the post-mix stereo reverb.
    ///
    /// `None` or `Some` with `wet == 0.0` is an exact dry-only bypass. Changing
    /// RT60/wet/damping while active retunes comb feedback/damping and keeps
    /// delay/comb/allpass/filter history; changing pre-delay resizes/clears only
    /// the pre-delay rings (to zero clears them); entering bypass resets
    /// everything, so re-enabling starts from silence. Settings and
    /// delay/pre-delay/filter state are persisted in [`MixerCheckpoint`].
    /// # Errors
    /// Rejects nonfinite or out-of-range RT60/wet/damping/pre-delay values, or
    /// sample rates above [`REVERB_MAX_SAMPLE_RATE`]. Invalid settings leave the
    /// previous reverb unchanged.
    pub fn set_reverb(&mut self, settings: Option<ReverbSettings>) -> Result<(), AudioError> {
        match settings {
            None => {
                self.reverb = None;
                Ok(())
            }
            Some(settings) => {
                reverb::validate_settings(settings, self.rate)?;
                if let Some(reverb) = self.reverb.as_mut() {
                    reverb.retune(settings)?;
                } else {
                    self.reverb = Some(Reverb::new(settings, self.rate)?);
                }
                Ok(())
            }
        }
    }

    /// Current mixer reverb settings, or `None` when bypassed.
    #[must_use]
    pub fn reverb(&self) -> Option<ReverbSettings> {
        self.reverb.as_ref().map(Reverb::settings)
    }

    /// Overwrites caller-owned stereo output. Muted voices still advance;
    /// paused voices preserve their cursor. Finished voices release capacity
    /// after a bounded drain: `ceil(d)` trailing-ear ITD flush frames when ITD
    /// is active plus the authored echo/chorus filter tail (see
    /// [`AudioFilterSettings::tail_frames`]). At release any residual far-ear
    /// head-shadow/pinna IIR state is truncated. The first output frame applies
    /// the first step of each active gain ramp.
    pub fn render(&mut self, output: &mut [[f32; 2]]) {
        for frame in output {
            for bus in &mut self.buses {
                bus.advance();
            }
            let mut sum = [0.0_f64; 2];
            let mut reverb_sum = [0.0_f64; 2];
            for slot in &mut self.voices {
                let Some(voice) = slot.as_mut() else { continue };
                if voice.paused {
                    continue;
                }
                voice.gain.advance();
                let gain = voice.gain.current * self.buses[voice.bus].current;
                // ITD is applied per ear before gain/bus/channel and dry/wet
                // routing; `itd_delay == None` (itd == 0) keeps the legacy bits.
                let (spatialized, release) = next_voice_sample(voice, self.rate);
                for channel in 0..2 {
                    voice.channels[channel].advance();
                    let contribution =
                        f64::from(spatialized[channel]) * gain * voice.channels[channel].current;
                    sum[channel] += contribution;
                    // send == 1.0 multiplies by exactly one, so an all-full-send
                    // mix keeps the legacy reverb input bit-identical.
                    reverb_sum[channel] += contribution * f64::from(voice.reverb_send);
                }
                if release {
                    *slot = None;
                }
            }
            // Post-mix reverb: bypass skips all arithmetic so dry output is bit-exact.
            let mut mixed = [sum[0], sum[1]];
            if let Some(reverb) = self.reverb.as_mut() {
                let wet = reverb.wet();
                if wet > 0.0 {
                    let input = [
                        reverb_sum[0].clamp(-1.0, 1.0) as f32,
                        reverb_sum[1].clamp(-1.0, 1.0) as f32,
                    ];
                    let processed = reverb.process(input);
                    mixed[0] += f64::from(wet) * f64::from(processed[0]);
                    mixed[1] += f64::from(wet) * f64::from(processed[1]);
                }
            }
            // Clamped normalized output.
            for channel in 0..2 {
                frame[channel] = mixed[channel].clamp(-1.0, 1.0) as f32;
            }
        }
    }
}
fn valid_gain(gain: f32) -> Result<(), AudioError> {
    if gain.is_finite() && (0.0..=1.0).contains(&gain) {
        Ok(())
    } else {
        Err(AudioError::InvalidGain)
    }
}

#[cfg(test)]
// Exact PCM copy, zero and saturation are contractual here.
mod tests {
    use super::*;
    fn clip(frames: Vec<[f32; 2]>) -> Clip {
        Clip::new(48_000, frames).unwrap()
    }
    /// Linear-interpolation impulse response matching `delayed_sample`: zero
    /// and exact integer delays are single taps; fractional delays split the
    /// amplitude across `floor(d)` and `floor(d)+1`.
    fn delayed_impulse(delay_samples: f32, amplitude: f32, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames];
        if delay_samples <= 0.0 {
            out[0] = amplitude;
            return out;
        }
        let base = delay_samples.floor();
        let fraction = delay_samples - base;
        let index = base as usize;
        if fraction == 0.0 || index + 1 >= frames {
            out[index] = amplitude;
        } else {
            out[index] = (1.0 - fraction) * amplitude + fraction * 0.0;
            out[index + 1] = (1.0 - fraction) * 0.0 + fraction * amplitude;
        }
        out
    }
    fn head_shadow_alpha(strength: f32, rate: u32) -> f64 {
        let cutoff = head_shadow_cutoff_hz(strength).min(rate as f32 * 0.45);
        1.0 - (-2.0 * std::f64::consts::PI * f64::from(cutoff) / f64::from(rate)).exp()
    }
    fn channel_rms(frames: &[[f32; 2]], channel: usize, skip: usize) -> f32 {
        let sum: f64 = frames[skip..]
            .iter()
            .map(|frame| f64::from(frame[channel]).powi(2))
            .sum();
        (sum / (frames.len() - skip) as f64).sqrt() as f32
    }
    #[test]
    fn spatial_gains_route_mono_voice_without_affecting_bus() {
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(clip(vec![[1.0; 2]]), 0, 1.0, true).unwrap();
        let gains = spatial_gains([0.0; 3], [1.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1.0, 3.0).unwrap();
        mixer.ramp_channel_gains(id, gains, 0).unwrap();
        assert_eq!(
            mixer.ramp_channel_gains(id, [0.5, f32::NAN], 0),
            Err(AudioError::InvalidGain)
        );
        let mut out = [[0.0; 2]; 1];
        mixer.render(&mut out);
        assert_eq!(out[0], [0.0, 1.0]);
    }
    #[test]
    fn ramps_retarget_and_pause_on_sample_clock() {
        let pcm = clip(vec![[1.0; 2]]);
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(pcm, 0, 1.0, true).unwrap();
        mixer.ramp_bus_gain(0, 0.0, 4).unwrap();
        let mut first = [[0.0; 2]; 2];
        mixer.render(&mut first);
        assert_eq!(first, [[0.75; 2], [0.5; 2]]);
        assert_eq!(
            mixer.ramp_bus_gain(0, f32::NAN, 1),
            Err(AudioError::InvalidGain)
        );
        mixer.ramp_bus_gain(0, 1.0, 2).unwrap();
        mixer.ramp_voice_gain(id, 0.0, 2).unwrap();
        mixer.pause(id, true).unwrap();
        let mut silent = [[1.0; 2]; 2];
        mixer.render(&mut silent);
        assert_eq!(silent, [[0.0; 2]; 2]);
        mixer.pause(id, false).unwrap();
        mixer.render(&mut first);
        assert_eq!(first, [[0.5; 2], [0.0; 2]]);
        mixer.ramp_voice_gain(id, 1.0, 0).unwrap();
        mixer.render(&mut first);
        assert_eq!(first, [[1.0; 2]; 2]);
    }
    #[test]
    fn ramp_results_are_block_partition_independent() {
        let mut a = Mixer::new(48_000, 1, 1).unwrap();
        let mut b = Mixer::new(48_000, 1, 1).unwrap();
        for mixer in [&mut a, &mut b] {
            let id = mixer.play(clip(vec![[0.8; 2]]), 0, 1.0, true).unwrap();
            mixer.ramp_bus_gain(0, 0.25, 7).unwrap();
            mixer.ramp_voice_gain(id, 0.5, 11).unwrap();
        }
        let mut whole = [[0.0; 2]; 16];
        let mut split = whole;
        a.render(&mut whole);
        b.render(&mut split[..3]);
        b.render(&mut []);
        b.render(&mut split[3..9]);
        b.render(&mut split[9..]);
        assert_eq!(whole, split);
    }
    #[test]
    fn rendering_is_independent_of_block_partition() {
        let pcm = clip(vec![[0.125, -0.25], [0.5, -0.5], [1.0, -1.0]]);
        let mut whole = Mixer::new(48_000, 1, 1).unwrap();
        let mut split = Mixer::new(48_000, 1, 1).unwrap();
        whole.play(pcm.clone(), 0, 0.5, true).unwrap();
        split.play(pcm, 0, 0.5, true).unwrap();
        let mut expected = [[0.0; 2]; 11];
        let mut actual = [[0.0; 2]; 11];
        whole.render(&mut expected);
        split.render(&mut actual[..2]);
        split.render(&mut []);
        split.render(&mut actual[2..7]);
        split.render(&mut actual[7..]);
        assert_eq!(actual, expected);
    }
    fn sine_clip(hz: f32, frames: usize) -> Clip {
        Clip::new(
            48_000,
            (0..frames)
                .map(|i| {
                    let sample = (i as f32 * std::f32::consts::TAU * hz / 48_000.0).sin() * 0.5;
                    [sample, sample]
                })
                .collect(),
        )
        .unwrap()
    }
    fn render_with_lowpass(clip: Clip, cutoff: Option<f32>, frames: usize) -> Vec<[f32; 2]> {
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(clip, 0, 1.0, true).unwrap();
        if let Some(cutoff) = cutoff {
            mixer.set_voice_lowpass(id, Some(cutoff)).unwrap();
        }
        let mut out = vec![[0.0; 2]; frames];
        mixer.render(&mut out);
        out
    }
    fn render_reverb(settings: Option<ReverbSettings>, clip: Clip, frames: usize) -> Vec<[f32; 2]> {
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        mixer.play(clip, 0, 1.0, false).unwrap();
        if let Some(settings) = settings {
            mixer.set_reverb(Some(settings)).unwrap();
        }
        let mut out = vec![[0.0; 2]; frames];
        mixer.render(&mut out);
        out
    }
    fn fitted_reverb_rt60(output: &[[f32; 2]], channel: usize, target: f32) -> f64 {
        const WINDOW: usize = 960;
        let start = 2_400;
        let end = ((f64::from(target) * 48_000.0 * 0.8) as usize).min(output.len() - WINDOW);
        let mut points = Vec::new();
        for begin in (start..=end).step_by(WINDOW) {
            let level = f64::from(rms(&output[begin..begin + WINDOW], channel));
            if level > 1e-6 {
                points.push((begin as f64 / 48_000.0, 20.0 * level.log10()));
            }
        }
        assert!(points.len() >= 4, "insufficient decay windows");
        let mean_x = points.iter().map(|(x, _)| x).sum::<f64>() / points.len() as f64;
        let mean_y = points.iter().map(|(_, y)| y).sum::<f64>() / points.len() as f64;
        let slope = points
            .iter()
            .map(|(x, y)| (x - mean_x) * (y - mean_y))
            .sum::<f64>()
            / points
                .iter()
                .map(|(x, _)| (x - mean_x).powi(2))
                .sum::<f64>();
        -60.0 / slope
    }
    fn rms(frames: &[[f32; 2]], channel: usize) -> f32 {
        let sum: f64 = frames
            .iter()
            .map(|frame| f64::from(frame[channel]).powi(2))
            .sum();
        (sum / frames.len() as f64).sqrt() as f32
    }
    fn split_bands(frames: &[[f32; 2]], coefficient: f32) -> (Vec<[f32; 2]>, Vec<[f32; 2]>) {
        let mut state = [0.0_f32; 2];
        let mut low = Vec::with_capacity(frames.len());
        let mut high = Vec::with_capacity(frames.len());
        for frame in frames {
            let filtered: [f32; 2] = std::array::from_fn(|channel| {
                state[channel] =
                    (1.0 - coefficient) * frame[channel] + coefficient * state[channel];
                state[channel]
            });
            low.push(filtered);
            high.push([frame[0] - filtered[0], frame[1] - filtered[1]]);
        }
        (low, high)
    }
    fn window_rms(frames: &[[f32; 2]], start: usize, end: usize) -> f32 {
        let sum: f64 = frames[start..end]
            .iter()
            .map(|frame| f64::from(frame[0]).powi(2) + f64::from(frame[1]).powi(2))
            .sum();
        (sum / ((end - start) * 2) as f64).sqrt() as f32
    }
    fn bits(frames: &[[f32; 2]]) -> Vec<u32> {
        frames
            .iter()
            .flatten()
            .map(|sample| sample.to_bits())
            .collect()
    }
    #[test]
    fn lowpass_attenuates_high_frequencies_and_preserves_low_frequencies() {
        let lf = sine_clip(100.0, 4_800);
        let hf = sine_clip(8_000.0, 4_800);
        let lf_bypass = render_with_lowpass(lf.clone(), None, 9_600);
        let lf_filtered = render_with_lowpass(lf, Some(500.0), 9_600);
        let hf_bypass = render_with_lowpass(hf.clone(), None, 9_600);
        let hf_filtered = render_with_lowpass(hf, Some(500.0), 9_600);
        let lf_b = rms(&lf_bypass[4_800..], 0);
        let lf_f = rms(&lf_filtered[4_800..], 0);
        let hf_b = rms(&hf_bypass[4_800..], 0);
        let hf_f = rms(&hf_filtered[4_800..], 0);
        assert!((lf_b - hf_b).abs() < 1e-3, "{lf_b} vs {hf_b}");
        assert!((lf_f / lf_b - 1.0).abs() < 0.01, "LF {lf_f} vs {lf_b}");
        assert!(hf_f < hf_b * 0.1, "HF {hf_f} vs {hf_b}");
        assert!(hf_f > hf_b * 0.001, "HF filter must not silence: {hf_f}");
        assert!(
            lf_filtered
                .iter()
                .all(|frame| frame[0].to_bits() == frame[1].to_bits())
        );
    }
    #[test]
    fn lowpass_bypass_is_bit_identical_and_clear_discards_history() {
        let source = sine_clip(1_000.0, 512);
        let mut control = Mixer::new(48_000, 1, 1).unwrap();
        let control_id = control.play(source.clone(), 0, 0.75, true).unwrap();
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(source, 0, 0.75, true).unwrap();
        let mut a = [[0.0; 2]; 257];
        let mut b = [[0.0; 2]; 257];
        control.render(&mut a);
        mixer.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        control.render(&mut a);
        mixer.set_voice_lowpass(id, Some(500.0)).unwrap();
        assert_eq!(mixer.voice_lowpass(id), Some(500.0));
        mixer.render(&mut b);
        assert_ne!(bits(&a), bits(&b));
        control.render(&mut a);
        mixer.set_voice_lowpass(id, None).unwrap();
        assert_eq!(mixer.voice_lowpass(id), None);
        mixer.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        // Re-enabling starts from zero history, exactly like enabling on the control.
        control.set_voice_lowpass(control_id, Some(500.0)).unwrap();
        mixer.set_voice_lowpass(id, Some(500.0)).unwrap();
        control.render(&mut a);
        mixer.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
    }
    #[test]
    fn lowpass_survives_block_partitioning_and_cutoff_changes() {
        let source = sine_clip(3_000.0, 4_096);
        let mut whole = Mixer::new(48_000, 1, 1).unwrap();
        let mut split = Mixer::new(48_000, 1, 1).unwrap();
        let whole_id = whole.play(source.clone(), 0, 0.8, true).unwrap();
        let split_id = split.play(source, 0, 0.8, true).unwrap();
        for (mixer, id) in [(&mut whole, whole_id), (&mut split, split_id)] {
            mixer.set_voice_lowpass(id, Some(4_000.0)).unwrap();
        }
        let mut expected = vec![[0.0; 2]; 1_024];
        let mut actual = vec![[0.0; 2]; 1_024];
        whole.render(&mut expected[..400]);
        whole.set_voice_lowpass(whole_id, Some(800.0)).unwrap();
        assert_eq!(whole.voice_lowpass(whole_id), Some(800.0));
        whole.render(&mut expected[400..]);
        split.render(&mut actual[..3]);
        split.render(&mut []);
        split.render(&mut actual[3..17]);
        split.render(&mut actual[17..399]);
        split.render(&mut actual[399..400]);
        split.set_voice_lowpass(split_id, Some(800.0)).unwrap();
        assert_eq!(split.voice_lowpass(split_id), Some(800.0));
        split.render(&mut actual[400..401]);
        split.render(&mut actual[401..]);
        assert_eq!(bits(&actual), bits(&expected));
        // The retune at frame 400 is audible against a mixer kept at 4 kHz.
        let mut fixed = Mixer::new(48_000, 1, 1).unwrap();
        let fixed_id = fixed.play(sine_clip(3_000.0, 4_096), 0, 0.8, true).unwrap();
        fixed.set_voice_lowpass(fixed_id, Some(4_000.0)).unwrap();
        let mut unchanged = vec![[0.0; 2]; 1_024];
        fixed.render(&mut unchanged);
        assert_ne!(bits(&expected), bits(&unchanged));
    }
    #[test]
    fn lowpass_pause_freezes_history_and_seek_resets_it() {
        let source = sine_clip(1_000.0, 4_800);
        let mut paused = Mixer::new(48_000, 1, 1).unwrap();
        let paused_id = paused.play(source.clone(), 0, 1.0, true).unwrap();
        paused.set_voice_lowpass(paused_id, Some(500.0)).unwrap();
        let mut reference = Mixer::new(48_000, 1, 1).unwrap();
        let reference_id = reference.play(source, 0, 1.0, true).unwrap();
        reference
            .set_voice_lowpass(reference_id, Some(500.0))
            .unwrap();
        let mut a = [[0.0; 2]; 64];
        let mut b = [[0.0; 2]; 64];
        paused.render(&mut a);
        reference.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        paused.pause(paused_id, true).unwrap();
        let mut silence = [[1.0; 2]; 17];
        paused.render(&mut silence);
        assert_eq!(silence, [[0.0; 2]; 17]);
        paused.pause(paused_id, false).unwrap();
        let mut resumed = vec![[0.0; 2]; 128];
        let mut expected = vec![[0.0; 2]; 128];
        paused.render(&mut resumed);
        reference.render(&mut expected);
        assert_eq!(bits(&resumed), bits(&expected));
        // Seek discards biquad history: seeking to frame 0 of a zero-crossing tone
        // yields the fresh-filter zero output instead of a ringing state tail.
        let mut fresh = Mixer::new(48_000, 1, 1).unwrap();
        let fresh_id = fresh.play(sine_clip(1_000.0, 4_800), 0, 1.0, true).unwrap();
        fresh.set_voice_lowpass(fresh_id, Some(500.0)).unwrap();
        paused.seek_seconds(paused_id, 0.0).unwrap();
        let mut after_seek = [[0.0; 2]; 1];
        let mut fresh_out = [[0.0; 2]; 1];
        paused.render(&mut after_seek);
        fresh.render(&mut fresh_out);
        assert_eq!(after_seek, fresh_out);
        assert_eq!(after_seek, [[0.0; 2]]);
    }
    #[test]
    fn lowpass_rejects_invalid_cutoffs_and_unknown_voices() {
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(clip(vec![[0.5; 2]]), 0, 1.0, true).unwrap();
        for invalid in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            0.0,
            -1.0,
            24_000.0,
            30_000.0,
        ] {
            assert_eq!(
                mixer.set_voice_lowpass(id, Some(invalid)),
                Err(AudioError::InvalidFormat)
            );
            assert_eq!(mixer.voice_lowpass(id), None);
        }
        mixer.set_voice_lowpass(id, Some(1_000.0)).unwrap();
        assert_eq!(mixer.voice_lowpass(id), Some(1_000.0));
        assert_eq!(
            mixer.set_voice_lowpass(id, Some(f32::NAN)),
            Err(AudioError::InvalidFormat)
        );
        assert_eq!(mixer.voice_lowpass(id), Some(1_000.0));
        let mut other = Mixer::new(48_000, 1, 1).unwrap();
        let foreign = other.play(clip(vec![[0.5; 2]]), 0, 1.0, true).unwrap();
        assert_eq!(
            mixer.set_voice_lowpass(foreign, Some(1_000.0)),
            Err(AudioError::InvalidVoice)
        );
        mixer.stop(id).unwrap();
        assert_eq!(
            mixer.set_voice_lowpass(id, Some(1_000.0)),
            Err(AudioError::InvalidVoice)
        );
        assert_eq!(
            mixer.set_voice_lowpass(id, None),
            Err(AudioError::InvalidVoice)
        );
    }
    #[test]
    fn lowpass_render_guards_against_nonfinite_history() {
        for bad in [1.0e308_f64, f64::INFINITY, f64::NAN] {
            let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
            let id = mixer.play(sine_clip(1_000.0, 512), 0, 1.0, true).unwrap();
            mixer.set_voice_lowpass(id, Some(1_000.0)).unwrap();
            mixer.voices[0]
                .as_mut()
                .unwrap()
                .lowpass
                .as_mut()
                .unwrap()
                .state = [[bad; 2]; 2];
            let mut first = [[1.0; 2]; 1];
            mixer.render(&mut first);
            assert_eq!(first, [[0.0; 2]], "bad history {bad}");
            assert_eq!(
                mixer.voices[0]
                    .as_ref()
                    .unwrap()
                    .lowpass
                    .as_ref()
                    .unwrap()
                    .state,
                [[0.0; 2]; 2],
                "history must reset after {bad}"
            );
            let mut next = [[0.0; 2]; 16];
            mixer.render(&mut next);
            assert!(next.iter().flatten().all(|sample| sample.is_finite()));
            assert!(next.iter().any(|frame| frame[0] != 0.0));
        }
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "validates reverb bypass plus RT60/wet/damping/pre-delay parameter bounds"
    )]
    fn reverb_bypass_is_bit_identical_and_parameters_validate() {
        let source = sine_clip(440.0, 512);
        let mut control = Mixer::new(48_000, 1, 1).unwrap();
        control.play(source.clone(), 0, 0.8, true).unwrap();
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        mixer.play(source, 0, 0.8, true).unwrap();
        let mut a = vec![[0.0; 2]; 777];
        let mut b = vec![[0.0; 2]; 777];
        control.render(&mut a);
        mixer.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        let zero_wet = ReverbSettings {
            rt60_seconds: 1.0,
            wet: 0.0,
            damping: 0.0,
            pre_delay: 0.0,
        };
        mixer.set_reverb(Some(zero_wet)).unwrap();
        assert_eq!(mixer.reverb(), Some(zero_wet));
        control.render(&mut a);
        mixer.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        for invalid in [
            ReverbSettings {
                rt60_seconds: f32::NAN,
                wet: 0.5,
                damping: 0.0,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: REVERB_MIN_RT60_SECONDS * 0.5,
                wet: 0.5,
                damping: 0.0,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: REVERB_MAX_RT60_SECONDS * 2.0,
                wet: 0.5,
                damping: 0.0,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: f32::NAN,
                damping: 0.0,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: -0.1,
                damping: 0.0,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 1.1,
                damping: 0.0,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 0.5,
                damping: f32::NAN,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 0.5,
                damping: -0.1,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 0.5,
                damping: 1.1,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 0.5,
                damping: 0.0,
                pre_delay: f32::NAN,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 0.5,
                damping: 0.0,
                pre_delay: -0.1,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 0.5,
                damping: 0.0,
                pre_delay: 0.26,
            },
        ] {
            assert_eq!(
                mixer.set_reverb(Some(invalid)),
                Err(AudioError::InvalidFormat)
            );
        }
        assert_eq!(mixer.reverb(), Some(zero_wet));
        let mut fast = Mixer::new(REVERB_MAX_SAMPLE_RATE + 1, 1, 1).unwrap();
        assert_eq!(
            fast.set_reverb(Some(ReverbSettings {
                rt60_seconds: 1.0,
                wet: 0.5,
                damping: 0.0,
                pre_delay: 0.0,
            })),
            Err(AudioError::InvalidFormat)
        );
        mixer.set_reverb(None).unwrap();
        assert_eq!(mixer.reverb(), None);
        control.render(&mut a);
        mixer.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
    }
    #[test]
    fn reverb_wet_mix_adds_stereo_tail_scaled_by_wet() {
        let impulse = Clip::new(48_000, vec![[0.5; 2]]).unwrap();
        let settings = |wet| ReverbSettings {
            rt60_seconds: 0.6,
            wet,
            damping: 0.0,
            pre_delay: 0.0,
        };
        let dry = render_reverb(None, impulse.clone(), 9_600);
        assert!(dry[0].iter().all(|sample| (*sample - 0.5).abs() < 1e-6));
        assert!(dry[1..].iter().flatten().all(|sample| *sample == 0.0));
        let half = render_reverb(Some(settings(0.35)), impulse.clone(), 9_600);
        let full = render_reverb(Some(settings(0.7)), impulse.clone(), 9_600);
        assert_eq!(half[0], dry[0]);
        assert_eq!(full[0], dry[0]);
        let half_rms = rms(&half[2_400..], 0);
        let full_rms = rms(&full[2_400..], 0);
        assert!(half_rms > 0.0, "reverb tail must be audible");
        assert!(full_rms > half_rms * 1.9, "{full_rms} vs {half_rms}");
        assert!(rms(&full[2_400..], 1) > 0.0);
        assert!(
            full[2_400..]
                .iter()
                .any(|frame| frame[0].to_bits() != frame[1].to_bits()),
            "left/right reverb tails must be decorrelated"
        );
        assert!(dry[2_400..].iter().flatten().all(|sample| *sample == 0.0));
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers default/send=1 bit-exactness, send=0 dry-only, per-voice independence and validation"
    )]
    fn reverb_send_scales_per_voice_wet_without_changing_dry() {
        let reverb = ReverbSettings {
            rt60_seconds: 0.6,
            wet: 0.5,
            damping: 0.0,
            pre_delay: 0.0,
        };
        let frames = 3_000usize;
        let render = |sends: [f32; 2], explicit_one: bool| -> Vec<[f32; 2]> {
            let mut mixer = Mixer::new(48_000, 2, 1).unwrap();
            let a = mixer
                .play(
                    Clip::new(48_000, vec![[0.2, -0.2]; frames]).unwrap(),
                    0,
                    0.8,
                    true,
                )
                .unwrap();
            let b = mixer
                .play(
                    Clip::new(48_000, vec![[-0.1, 0.1]; frames]).unwrap(),
                    0,
                    0.8,
                    true,
                )
                .unwrap();
            mixer.set_reverb(Some(reverb)).unwrap();
            if explicit_one {
                mixer.set_reverb_send(a, 1.0).unwrap();
                mixer.set_reverb_send(b, 1.0).unwrap();
            }
            if sends != [1.0, 1.0] {
                mixer.set_reverb_send(a, sends[0]).unwrap();
                mixer.set_reverb_send(b, sends[1]).unwrap();
            }
            let mut out = vec![[0.0; 2]; frames];
            mixer.render(&mut out);
            out
        };
        let bits = |frames: &[[f32; 2]]| -> Vec<u32> {
            frames
                .iter()
                .flatten()
                .map(|sample| sample.to_bits())
                .collect()
        };
        // Default send 1.0 and explicit send 1.0 are bit-identical legacy paths.
        let default_full = render([1.0, 1.0], false);
        let explicit_full = render([1.0, 1.0], true);
        assert_eq!(bits(&default_full), bits(&explicit_full));
        // send 0 for every voice is an exact dry-only path (fresh reverb state).
        let silent = render([0.0, 0.0], false);
        let mut dry_mixer = Mixer::new(48_000, 2, 1).unwrap();
        dry_mixer
            .play(
                Clip::new(48_000, vec![[0.2, -0.2]; frames]).unwrap(),
                0,
                0.8,
                true,
            )
            .unwrap();
        dry_mixer
            .play(
                Clip::new(48_000, vec![[-0.1, 0.1]; frames]).unwrap(),
                0,
                0.8,
                true,
            )
            .unwrap();
        let mut dry = vec![[0.0; 2]; frames];
        dry_mixer.render(&mut dry);
        assert_eq!(bits(&silent), bits(&dry));
        // Half sends scale the wet tail approximately linearly while the dry
        // contribution is unchanged.
        let half = render([0.5, 0.5], false);
        let dry_control = render([0.0, 0.0], false);
        for frame in 0..frames {
            for channel in 0..2 {
                let full_wet = f64::from(default_full[frame][channel])
                    - f64::from(dry_control[frame][channel]);
                let half_wet =
                    f64::from(half[frame][channel]) - f64::from(dry_control[frame][channel]);
                assert!(
                    (half_wet - full_wet * 0.5).abs() < 5.0e-5,
                    "frame {frame} ch {channel}: {half_wet} vs {}",
                    full_wet * 0.5
                );
            }
        }
        // Independent per-voice sends: voice A only vs voice B only produce
        // distinct wet tails; combined [1,1] input equals the sum of the two.
        let only_a = render([1.0, 0.0], false);
        let only_b = render([0.0, 1.0], false);
        let delta = |output: &[[f32; 2]]| -> Vec<[f64; 2]> {
            output
                .iter()
                .zip(&dry_control)
                .map(|(out, dry)| {
                    [
                        f64::from(out[0]) - f64::from(dry[0]),
                        f64::from(out[1]) - f64::from(dry[1]),
                    ]
                })
                .collect()
        };
        let a_wet = delta(&only_a);
        let b_wet = delta(&only_b);
        assert!(
            a_wet[2_400..]
                .iter()
                .flatten()
                .any(|sample| sample.abs() > 1e-4)
        );
        assert!(
            b_wet[2_400..]
                .iter()
                .flatten()
                .any(|sample| sample.abs() > 1e-4)
        );
        let full_delta = delta(&default_full);
        for (index, (full, (a, b))) in full_delta.iter().zip(a_wet.iter().zip(&b_wet)).enumerate() {
            for channel in 0..2 {
                assert!(
                    (full[channel] - (a[channel] + b[channel])).abs() < 5.0e-5,
                    "frame {index} ch {channel}"
                );
            }
        }
        // Setter/getter validation, including stopped and foreign voices.
        let clip = Clip::new(48_000, vec![[0.1; 2]; 8]).unwrap();
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let voice = mixer.play(clip, 0, 1.0, true).unwrap();
        assert_eq!(mixer.reverb_send(voice), Some(1.0));
        mixer.set_reverb_send(voice, 0.25).unwrap();
        assert_eq!(mixer.reverb_send(voice), Some(0.25));
        for invalid in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
            assert_eq!(
                mixer.set_reverb_send(voice, invalid),
                Err(AudioError::InvalidGain)
            );
        }
        assert_eq!(mixer.reverb_send(voice), Some(0.25));
        mixer.stop(voice).unwrap();
        assert_eq!(mixer.reverb_send(voice), None);
        assert_eq!(
            mixer.set_reverb_send(voice, 0.5),
            Err(AudioError::InvalidVoice)
        );
        let mut foreign_mixer = Mixer::new(48_000, 1, 1).unwrap();
        let foreign = foreign_mixer
            .play(Clip::new(48_000, vec![[0.1; 2]]).unwrap(), 0, 1.0, true)
            .unwrap();
        assert_eq!(
            mixer.set_reverb_send(foreign, 0.5),
            Err(AudioError::InvalidVoice)
        );
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers impulse ear leads at 48/192 kHz, stereo/mono, retune, zero bypass, low-pass order and validation"
    )]
    fn voice_itd_delays_lagging_ear_bit_exactly_and_validates() {
        let itd_right =
            woodworth_itd_seconds(std::f32::consts::FRAC_PI_2, WOODWORTH_HEAD_RADIUS_M, 343.0);
        let itd_left =
            woodworth_itd_seconds(-std::f32::consts::FRAC_PI_2, WOODWORTH_HEAD_RADIUS_M, 343.0);
        assert!(itd_right > 0.0 && itd_left < 0.0);
        assert!((itd_right + itd_left).abs() < 1e-8);
        assert!(itd_right <= MAX_INTERAURAL_DELAY_SECONDS);
        let max_cold =
            woodworth_itd_seconds(std::f32::consts::FRAC_PI_2, WOODWORTH_HEAD_RADIUS_M, 300.58);
        assert!(max_cold > itd_right && max_cold < MAX_INTERAURAL_DELAY_SECONDS);
        // Mono impulse: positive ITD (source right) advances the right ear and
        // delays the left ear by the fractional Woodworth delay; negative ITD
        // reverses it. Leading/integer taps stay exact; fractional taps split
        // linearly across floor(d) and floor(d)+1.
        for (itd, lead, lag) in [(itd_right, 1, 0), (itd_left, 0, 1), (max_cold, 1, 0)] {
            let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
            let mut frames = vec![[0.0; 2]; 128];
            frames[0] = [0.75, 0.75];
            let id = mixer
                .play(Clip::new(48_000, frames).unwrap(), 0, 1.0, false)
                .unwrap();
            assert_eq!(mixer.voice_itd(id), Some(0.0));
            mixer.set_voice_itd(id, itd).unwrap();
            assert_eq!(mixer.voice_itd(id), Some(itd));
            let mut out = vec![[0.0; 2]; 128];
            mixer.render(&mut out);
            let delay = itd_delay_samples(itd, 48_000);
            let expected_lag = delayed_impulse(delay, 0.75, 128);
            for (frame, sample) in out.iter().enumerate() {
                assert_eq!(sample[lead], if frame == 0 { 0.75 } else { 0.0 });
                assert_eq!(
                    sample[lag], expected_lag[frame],
                    "lagging ear frame {frame} delay {delay}"
                );
            }
            let base = delay.floor() as usize;
            assert!(out[base][lag] != 0.0 && out[base + 1][lag] != 0.0);
            assert!((out[base][lag] + out[base + 1][lag] - 0.75).abs() < 1e-6);
        }
        // Exact one-sample delay and zero remain the legacy exact tap paths;
        // sub-sample delays 0.3/0.5/0.7 interpolate instead of quantizing.
        let one_sample = 1.0_f32 / 48_000.0;
        assert_eq!(itd_delay_samples(one_sample, 48_000), 1.0);
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let mut frames = vec![[0.0; 2]; 64];
        frames[0] = [0.75, 0.75];
        let id = mixer
            .play(Clip::new(48_000, frames).unwrap(), 0, 1.0, false)
            .unwrap();
        mixer.set_voice_itd(id, one_sample).unwrap();
        let mut out = vec![[0.0; 2]; 64];
        mixer.render(&mut out);
        assert_eq!(out[0], [0.0, 0.75]);
        assert_eq!(out[1], [0.75, 0.0]);
        assert!(out[2..].iter().all(|frame| *frame == [0.0; 2]));
        for (fraction, expected_lead, expected_tail) in [
            (0.3_f32, (1.0_f32 - 0.3) * 0.75, 0.3 * 0.75),
            (0.5, 0.5 * 0.75, 0.5 * 0.75),
            (0.7, (1.0 - 0.7) * 0.75, 0.7 * 0.75),
        ] {
            let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
            let mut frames = vec![[0.0; 2]; 32];
            frames[0] = [0.75, 0.75];
            let id = mixer
                .play(Clip::new(48_000, frames).unwrap(), 0, 1.0, false)
                .unwrap();
            mixer.set_voice_itd(id, fraction / 48_000.0).unwrap();
            let delay = itd_delay_samples(fraction / 48_000.0, 48_000);
            assert!((delay - fraction).abs() < 1e-4, "{delay} vs {fraction}");
            let mut out = vec![[0.0; 2]; 32];
            mixer.render(&mut out);
            assert_eq!(out[0][1], 0.75);
            assert!(
                (out[0][0] - expected_lead).abs() < 1e-5,
                "fraction {fraction}: lead {} vs {expected_lead}",
                out[0][0]
            );
            assert!(
                (out[1][0] - expected_tail).abs() < 1e-5,
                "fraction {fraction}: tail {} vs {expected_tail}",
                out[1][0]
            );
            assert!(out[2..].iter().all(|frame| *frame == [0.0; 2]));
        }
        // Stereo clips preserve each ear's value independently through the
        // per-ear delay lines.
        let mut frames = vec![[0.0; 2]; 64];
        frames[0] = [0.25, -0.5];
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer
            .play(Clip::new(48_000, frames).unwrap(), 0, 1.0, false)
            .unwrap();
        mixer.set_voice_itd(id, itd_right).unwrap();
        let mut out = vec![[0.0; 2]; 64];
        mixer.render(&mut out);
        let delay = itd_delay_samples(itd_right, 48_000);
        let expected_left = delayed_impulse(delay, 0.25, 64);
        for (frame, sample) in out.iter().enumerate() {
            assert_eq!(sample[0], expected_left[frame]);
            assert_eq!(sample[1], if frame == 0 { -0.5 } else { 0.0 });
        }
        // A one-frame non-looping click still emits the lagging-ear tail: the
        // voice drains zero input for the bounded ITD tail, then releases.
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer
            .play(Clip::new(48_000, vec![[0.5, 0.5]]).unwrap(), 0, 1.0, false)
            .unwrap();
        mixer.set_voice_itd(id, itd_right).unwrap();
        let mut clicked = vec![[0.0; 2]; 128];
        mixer.render(&mut clicked);
        let click_delay = itd_delay_samples(itd_right, 48_000);
        let expected_click = delayed_impulse(click_delay, 0.5, 128);
        for (frame, sample) in clicked.iter().enumerate() {
            assert_eq!(sample[1], if frame == 0 { 0.5 } else { 0.0 });
            assert_eq!(
                sample[0], expected_click[frame],
                "drain click frame {frame}"
            );
        }
        // Released after the ceil(fractional delay) tail, not before the
        // lagging-ear click.
        assert!(click_delay.fract() > 0.0);
        assert_eq!(mixer.voice_itd(id), None);
        assert_eq!(mixer.voice_time(id), None);
        // Bounds cover the full +/-0.001 s at 192 kHz: 192-sample delay, 193-sample rings.
        let mut mixer = Mixer::new(192_000, 1, 1).unwrap();
        let mut frames = vec![[0.0; 2]; 256];
        frames[0] = [0.5, 0.5];
        let id = mixer
            .play(Clip::new(192_000, frames).unwrap(), 0, 1.0, false)
            .unwrap();
        mixer
            .set_voice_itd(id, MAX_INTERAURAL_DELAY_SECONDS)
            .unwrap();
        let mut out = vec![[0.0; 2]; 256];
        mixer.render(&mut out);
        assert_eq!(out[0][1], 0.5);
        assert_eq!(out[192][0], 0.5);
        assert_eq!(out[191][0], 0.0);
        assert_eq!(out[193][0], 0.0);
        let head_delay = itd_delay_samples(itd_right, 192_000);
        assert!(head_delay > 125.0 && head_delay < 126.0);
        let mut head_out = vec![[0.0; 2]; 256];
        let mut head_mixer = Mixer::new(192_000, 1, 1).unwrap();
        let mut frames = vec![[0.0; 2]; 256];
        frames[0] = [0.5, 0.5];
        let head_id = head_mixer
            .play(Clip::new(192_000, frames).unwrap(), 0, 1.0, false)
            .unwrap();
        head_mixer.set_voice_itd(head_id, itd_right).unwrap();
        head_mixer.render(&mut head_out);
        let expected_head = delayed_impulse(head_delay, 0.5, 256);
        for (frame, sample) in head_out.iter().enumerate() {
            assert_eq!(sample[0], expected_head[frame], "192k head frame {frame}");
            assert_eq!(sample[1], if frame == 0 { 0.5 } else { 0.0 });
        }
        // Default and explicit zero are exact legacy paths (bit-identical).
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let bits = |out: &[[f32; 2]]| -> Vec<u32> {
            out.iter()
                .flatten()
                .map(|sample| sample.to_bits())
                .collect()
        };
        let mut default_mixer = Mixer::new(48_000, 2, 1).unwrap();
        default_mixer.play(clip.clone(), 0, 0.8, true).unwrap();
        let mut zero_mixer = Mixer::new(48_000, 2, 1).unwrap();
        let zero_id = zero_mixer.play(clip.clone(), 0, 0.8, true).unwrap();
        zero_mixer.set_voice_itd(zero_id, 0.0).unwrap();
        zero_mixer.set_voice_itd(zero_id, -0.0).unwrap();
        assert_eq!(zero_mixer.voice_itd(zero_id), Some(0.0));
        assert_eq!(
            zero_mixer.voice_itd(zero_id).unwrap().to_bits(),
            0.0_f32.to_bits()
        );
        let mut default_out = vec![[0.0; 2]; 480];
        let mut zero_out = vec![[0.0; 2]; 480];
        default_mixer.render(&mut default_out);
        zero_mixer.render(&mut zero_out);
        assert_eq!(bits(&default_out), bits(&zero_out));
        // Retuning between nonzero ITDs preserves the cursor and delay history;
        // zero releases delay history and returns to the exact current-sample path.
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer
            .play(
                Clip::new(48_000, vec![[0.25; 2]; 512]).unwrap(),
                0,
                1.0,
                false,
            )
            .unwrap();
        mixer.set_voice_itd(id, itd_right).unwrap();
        mixer.render(&mut [[0.0; 2]; 10]);
        let time = mixer.voice_time(id).unwrap();
        mixer.set_voice_itd(id, itd_left).unwrap();
        assert_eq!(mixer.voice_time(id), Some(time));
        assert_eq!(mixer.voice_itd(id), Some(itd_left));
        mixer.render(&mut [[0.0; 2]; 3]);
        let time = mixer.voice_time(id).unwrap();
        mixer.set_voice_itd(id, itd_right).unwrap();
        assert_eq!(mixer.voice_time(id), Some(time));
        let mut steady = [[0.0; 2]; 64];
        mixer.render(&mut steady);
        // After both retunes plus enough frames to refill the delay history,
        // both ears carry the constant input.
        assert!(
            steady[32..]
                .iter()
                .all(|frame| { (frame[0] - 0.25).abs() < 1e-6 && (frame[1] - 0.25).abs() < 1e-6 })
        );
        mixer.set_voice_itd(id, 0.0).unwrap();
        let mut immediate = [[0.0; 2]; 1];
        let time = mixer.voice_time(id).unwrap();
        mixer.render(&mut immediate);
        assert_eq!(immediate[0], [0.25, 0.25]);
        assert!(mixer.voice_time(id).unwrap() > time);
        // Low-pass runs before ITD: the leading ear stays bit-identical to the
        // no-ITD path while the lagging ear replays the same low-passed history.
        let clip = Clip::new(
            48_000,
            (0..128)
                .map(|i| {
                    let x = (i as f32 * 0.11).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let mut plain = Mixer::new(48_000, 1, 1).unwrap();
        let plain_id = plain.play(clip.clone(), 0, 1.0, false).unwrap();
        plain.set_voice_lowpass(plain_id, Some(1_200.0)).unwrap();
        let mut clear = Mixer::new(48_000, 1, 1).unwrap();
        let clear_id = clear.play(clip, 0, 1.0, false).unwrap();
        clear.set_voice_lowpass(clear_id, Some(1_200.0)).unwrap();
        clear.set_voice_itd(clear_id, itd_right).unwrap();
        let mut plain_out = vec![[0.0; 2]; 128];
        let mut clear_out = vec![[0.0; 2]; 128];
        plain.render(&mut plain_out);
        clear.render(&mut clear_out);
        let delay = itd_delay_samples(itd_right, 48_000);
        let delay_base = delay.floor() as usize;
        let delay_fraction = delay - delay_base as f32;
        for frame in 0..128 {
            assert_eq!(
                clear_out[frame][1].to_bits(),
                plain_out[frame][1].to_bits(),
                "leading right ear frame {frame}"
            );
        }
        for frame in 0..128 {
            let x0 = if frame >= delay_base {
                plain_out[frame - delay_base][0]
            } else {
                0.0
            };
            let x1 = if frame > delay_base {
                plain_out[frame - delay_base - 1][0]
            } else {
                0.0
            };
            let expected = (1.0 - delay_fraction) * x0 + delay_fraction * x1;
            assert_eq!(
                clear_out[frame][0].to_bits(),
                expected.to_bits(),
                "lagging left ear frame {frame}"
            );
        }
        // Validation, foreign/stopped voices, and unchanged state on failure.
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer
            .play(Clip::new(48_000, vec![[0.1; 2]; 8]).unwrap(), 0, 1.0, true)
            .unwrap();
        mixer.set_voice_itd(id, itd_right).unwrap();
        for invalid in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            MAX_INTERAURAL_DELAY_SECONDS + 0.000_1,
            -(MAX_INTERAURAL_DELAY_SECONDS + 0.000_1),
            0.01,
        ] {
            assert_eq!(
                mixer.set_voice_itd(id, invalid),
                Err(AudioError::InvalidFormat)
            );
        }
        assert_eq!(mixer.voice_itd(id), Some(itd_right));
        mixer.stop(id).unwrap();
        assert_eq!(mixer.voice_itd(id), None);
        assert_eq!(mixer.set_voice_itd(id, 0.0), Err(AudioError::InvalidVoice));
        let mut foreign_mixer = Mixer::new(48_000, 1, 1).unwrap();
        let foreign = foreign_mixer
            .play(Clip::new(48_000, vec![[0.1; 2]]).unwrap(), 0, 1.0, true)
            .unwrap();
        assert_eq!(
            mixer.set_voice_itd(foreign, 0.000_5),
            Err(AudioError::InvalidVoice)
        );
        assert_eq!(mixer.voice_itd(foreign), None);
    }

    #[test]
    fn itd_drain_capacity_is_bounded_and_zero_itd_releases_mid_drain() {
        let click = Clip::new(48_000, vec![[0.5, 0.5]]).unwrap();
        let second = Clip::new(48_000, vec![[0.25, 0.25]]).unwrap();
        let itd =
            woodworth_itd_seconds(std::f32::consts::FRAC_PI_2, WOODWORTH_HEAD_RADIUS_M, 343.0);
        // A draining ITD one-shot holds one voice slot for exactly ceil(delay)
        // frames; at the +/-0.001 s bound (48 samples / 48 kHz) that is the
        // bounded 48-frame tail, released on its final drain frame.
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(click.clone(), 0, 1.0, false).unwrap();
        mixer
            .set_voice_itd(id, MAX_INTERAURAL_DELAY_SECONDS)
            .unwrap();
        let mut first = [[0.0; 2]; 1];
        mixer.render(&mut first);
        assert!((mixer.voice_time(id).unwrap() - 1.0 / 48_000.0).abs() < 1e-9);
        assert_eq!(
            mixer.play(second.clone(), 0, 1.0, true),
            Err(AudioError::Capacity)
        );
        let mut drain_47 = vec![[0.0; 2]; 47];
        mixer.render(&mut drain_47);
        assert!(
            mixer.voice_itd(id).is_some(),
            "still draining after 47 tail frames"
        );
        assert_eq!(
            mixer.play(second.clone(), 0, 1.0, true),
            Err(AudioError::Capacity)
        );
        let mut final_frame = [[0.0; 2]; 1];
        mixer.render(&mut final_frame);
        assert_eq!(mixer.voice_itd(id), None);
        assert_eq!(mixer.voice_time(id), None);
        let next = mixer.play(second.clone(), 0, 1.0, true).unwrap();
        assert!(mixer.voice_time(next).is_some());
        // A fractional sub-sample delay needs only its ceil tap: a 0.3-sample
        // ITD drains for one frame and then releases capacity.
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(click.clone(), 0, 1.0, false).unwrap();
        mixer.set_voice_itd(id, 0.3 / 48_000.0).unwrap();
        mixer.render(&mut first);
        assert!(mixer.voice_itd(id).is_some());
        assert_eq!(
            mixer.play(second.clone(), 0, 1.0, true),
            Err(AudioError::Capacity)
        );
        let mut one_drain = [[0.0; 2]; 1];
        mixer.render(&mut one_drain);
        assert_eq!(mixer.voice_itd(id), None);
        assert!(mixer.play(second.clone(), 0, 1.0, true).is_ok());
        // Setting ITD to zero in the drain tail cancels remaining silent frames
        // and releases the voice/capacity immediately.
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(click.clone(), 0, 1.0, false).unwrap();
        mixer.set_voice_itd(id, itd).unwrap();
        mixer.render(&mut first);
        assert!(mixer.voice_time(id).is_some());
        assert!(mixer.looping(id).is_some());
        mixer.set_voice_itd(id, 0.0).unwrap();
        assert_eq!(mixer.voice_itd(id), None);
        assert_eq!(mixer.voice_time(id), None);
        assert_eq!(mixer.looping(id), None);
        let mut silent = vec![[1.0; 2]; 8];
        mixer.render(&mut silent);
        assert!(silent.iter().all(|frame| *frame == [0.0; 2]));
        let next = mixer.play(second, 0, 1.0, true).unwrap();
        assert!(mixer.voice_time(next).is_some());
        // Setting ITD to zero on an active voice keeps it active at its cursor.
        let long = Clip::new(48_000, vec![[0.25; 2]; 16]).unwrap();
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(long, 0, 1.0, false).unwrap();
        mixer.set_voice_itd(id, itd).unwrap();
        mixer.render(&mut [[0.0; 2]; 2]);
        let time = mixer.voice_time(id).unwrap();
        mixer.set_voice_itd(id, 0.0).unwrap();
        assert_eq!(mixer.voice_itd(id), Some(0.0));
        assert_eq!(mixer.voice_time(id), Some(time));
        let mut active = [[0.0; 2]; 1];
        mixer.render(&mut active);
        assert_eq!(active[0], [0.25, 0.25]);
    }
    #[test]
    fn set_looping_during_itd_drain_restarts_loop_and_checkpoints() {
        let itd =
            woodworth_itd_seconds(std::f32::consts::FRAC_PI_2, WOODWORTH_HEAD_RADIUS_M, 343.0);
        let delay = itd_delay_samples(itd, 48_000);
        let delay_base = delay.floor() as usize;
        let delay_fraction = delay - delay_base as f32;
        let clip = Clip::new(48_000, vec![[0.5, 0.5]]).unwrap();
        let mut original = Mixer::new(48_000, 1, 1).unwrap();
        let id = original.play(clip.clone(), 0, 1.0, false).unwrap();
        original.set_voice_itd(id, itd).unwrap();
        let mut first = [[0.0; 2]; 1];
        original.render(&mut first);
        assert_eq!(first[0], [0.0, 0.5]);
        assert_eq!(original.looping(id), Some(false));
        assert!((original.voice_time(id).unwrap() - 1.0 / 48_000.0).abs() < 1e-9);
        // Enabling looping in the drain tail cancels the drain, restarts at
        // cursor 0 and keeps ITD delay history so the tail feeds the loop.
        original.set_looping(id, true).unwrap();
        assert_eq!(original.looping(id), Some(true));
        assert_eq!(original.voice_time(id), Some(0.0));
        assert_eq!(original.voice_itd(id), Some(itd));
        let saved = original.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let saved_voice = saved.voices[0].as_ref().unwrap();
        assert!(saved_voice.looping);
        assert_eq!(saved_voice.cursor, 0);
        assert_eq!(saved_voice.tail_frames, 0);
        assert_eq!(saved_voice.itd, itd.to_bits());
        assert!(saved_voice.itd_delay.is_some());
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.looping(restored_id), Some(true));
        assert_eq!(restored.voice_time(restored_id), Some(0.0));
        assert_eq!(restored.voice_itd(restored_id), Some(itd));
        // Continued looping audio: a one-frame loop emits the leading right-ear
        // click every frame; the left ear follows from retained/delayed history.
        let mut a = vec![[0.0; 2]; 60];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        for (frame, sample) in a.iter().enumerate() {
            assert_eq!(sample[1], 0.5, "right loop frame {frame}");
            // History at restart: slot 0 holds the pre-toggle click; the loop
            // then writes 0.5 every frame. The two fractional taps read those
            // history slots at floor(d) and floor(d)+1.
            let x0 = if frame + 1 >= delay_base { 0.5 } else { 0.0 };
            let x1 = if frame + 1 > delay_base { 0.5 } else { 0.0 };
            let expected = (1.0 - delay_fraction) * x0 + delay_fraction * x1;
            assert_eq!(sample[0], expected, "left loop frame {frame}");
        }
        assert_eq!(original.looping(id), Some(true));
        assert_eq!(original.voice_time(id), Some(0.0));
        assert_eq!(
            original.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
            restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
        );
        // Disabling looping during looping playback is unchanged: the voice
        // plays to the end, enters the bounded ITD drain and then releases.
        original.set_looping(id, false).unwrap();
        restored.set_looping(restored_id, false).unwrap();
        assert_eq!(original.looping(id), Some(false));
        assert_eq!(restored.looping(restored_id), Some(false));
        let mut a = vec![[0.0; 2]; 60];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!(original.voice_time(id), None);
        assert_eq!(restored.voice_time(restored_id), None);
        assert_eq!(original.looping(id), None);
        assert_eq!(
            original.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
            restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
        );
        // Capacity is free after release.
        let next = original.play(clip, 0, 1.0, true).unwrap();
        assert!(original.voice_time(next).is_some());
    }
    #[test]
    fn loop_disable_during_normal_playback_is_unchanged() {
        let clip = Clip::new(48_000, vec![[0.25, 0.25]; 4]).unwrap();
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(clip, 0, 1.0, true).unwrap();
        let mut out = vec![[0.0; 2]; 2];
        mixer.render(&mut out);
        assert_eq!(out, [[0.25; 2], [0.25; 2]]);
        let time = mixer.voice_time(id).unwrap();
        mixer.set_looping(id, false).unwrap();
        assert_eq!(mixer.looping(id), Some(false));
        assert_eq!(mixer.voice_time(id), Some(time));
        // The remaining two frames complete the clip; zero-ITD legacy release is
        // immediate at the clip end.
        let mut out = vec![[0.0; 2]; 2];
        mixer.render(&mut out);
        assert_eq!(out, [[0.25; 2], [0.25; 2]]);
        assert_eq!(mixer.voice_time(id), None);
        assert_eq!(mixer.looping(id), None);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers far-ear-only filtering, monotonic HF attenuation, L/R symmetry, zero/ITD0 bypass and validation"
    )]
    fn head_shadow_filters_far_ear_only_with_monotonic_hf_attenuation() {
        let frames = 4_800;
        let clip = Clip::new(
            48_000,
            (0..frames)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 9_000.0 / 48_000.0).sin() * 0.8;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let itd =
            woodworth_itd_seconds(std::f32::consts::FRAC_PI_2, WOODWORTH_HEAD_RADIUS_M, 343.0);
        let render = |strength: f32, itd: f32, apply_head_shadow: bool| -> Vec<[f32; 2]> {
            let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
            let id = mixer.play(clip.clone(), 0, 1.0, true).unwrap();
            mixer.set_voice_itd(id, itd).unwrap();
            if apply_head_shadow {
                mixer.set_voice_head_shadow(id, strength).unwrap();
            }
            let mut out = vec![[0.0; 2]; frames];
            mixer.render(&mut out);
            out
        };
        let bits = |frames: &[[f32; 2]]| -> Vec<u32> {
            frames
                .iter()
                .flatten()
                .map(|sample| sample.to_bits())
                .collect()
        };
        let base = render(0.0, itd, false);
        let near_base = channel_rms(&base, 1, 1_200);
        let mut previous_far = channel_rms(&base, 0, 1_200);
        for (index, strength) in [0.0_f32, 0.2, 0.4, 0.6, 0.8, 1.0].into_iter().enumerate() {
            let out = render(strength, itd, true);
            // The near (right) ear is untouched at every strength: bit-identical
            // to the no-head-shadow path and unchanged RMS.
            for (frame, (with_hs, without)) in out.iter().zip(&base).enumerate() {
                assert_eq!(
                    with_hs[1].to_bits(),
                    without[1].to_bits(),
                    "near ear changed at strength {strength}, frame {frame}"
                );
            }
            assert_eq!(channel_rms(&out, 1, 1_200), near_base);
            if index == 0 {
                assert_eq!(bits(&out), bits(&base), "zero strength must bypass");
                continue;
            }
            let far = channel_rms(&out, 0, 1_200);
            assert!(
                far < previous_far,
                "far HF RMS must fall monotonically: strength {strength}: {far} !< {previous_far}"
            );
            previous_far = far;
        }
        // Head shadow is symmetric: negative ITD swaps near/far ears bit-exactly
        // for a mono-duplicated signal.
        for strength in [0.0_f32, 0.5, 1.0] {
            let positive = render(strength, itd, true);
            let negative = render(strength, -itd, true);
            for frame in 0..frames {
                assert_eq!(
                    positive[frame][1].to_bits(),
                    negative[frame][0].to_bits(),
                    "near symmetry strength {strength} frame {frame}"
                );
                assert_eq!(
                    positive[frame][0].to_bits(),
                    negative[frame][1].to_bits(),
                    "far symmetry strength {strength} frame {frame}"
                );
            }
        }
        // Validation and getter defaults.
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(clip.clone(), 0, 1.0, true).unwrap();
        assert_eq!(mixer.head_shadow(id), Some(0.0));
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.1, 1.1] {
            assert_eq!(
                mixer.set_voice_head_shadow(id, invalid),
                Err(AudioError::InvalidFormat)
            );
        }
        assert_eq!(mixer.head_shadow(id), Some(0.0));
        mixer.set_voice_head_shadow(id, 0.5).unwrap();
        assert_eq!(mixer.head_shadow(id), Some(0.5));
        mixer.stop(id).unwrap();
        assert_eq!(mixer.head_shadow(id), None);
        assert_eq!(
            mixer.set_voice_head_shadow(id, 0.5),
            Err(AudioError::InvalidVoice)
        );
        // Strength set before any ITD is pending/no-op; zero ITD output stays
        // bit-exact, and adding a negative ITD then shadows only the far right ear
        // while the near left ear stays bit-identical.
        let short = Clip::new(
            48_000,
            (0..960)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 9_000.0 / 48_000.0).sin() * 0.8;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let mut plain = Mixer::new(48_000, 1, 1).unwrap();
        plain.play(short.clone(), 0, 1.0, true).unwrap();
        let mut plain_out = vec![[0.0; 2]; 960];
        plain.render(&mut plain_out);
        let mut pending = Mixer::new(48_000, 1, 1).unwrap();
        let pending_id = pending.play(short.clone(), 0, 1.0, true).unwrap();
        pending.set_voice_head_shadow(pending_id, 1.0).unwrap();
        assert_eq!(pending.head_shadow(pending_id), Some(1.0));
        assert!(
            pending.voices[0]
                .as_ref()
                .unwrap()
                .head_shadow_filter
                .is_none()
        );
        let mut pending_out = vec![[0.0; 2]; 960];
        pending.render(&mut pending_out);
        assert_eq!(bits(&pending_out), bits(&plain_out));
        let mut delayed = Mixer::new(48_000, 1, 1).unwrap();
        let delayed_id = delayed.play(short, 0, 1.0, true).unwrap();
        delayed.set_voice_head_shadow(delayed_id, 1.0).unwrap();
        delayed.set_voice_itd(delayed_id, -itd).unwrap();
        let filter = delayed.voices[0]
            .as_ref()
            .unwrap()
            .head_shadow_filter
            .expect("negative ITD creates a far-ear filter");
        assert_eq!(filter.side, HEAD_SHADOW_FAR_RIGHT);
        let mut delayed_out = vec![[0.0; 2]; 960];
        delayed.render(&mut delayed_out);
        for frame in 0..960 {
            assert_eq!(
                delayed_out[frame][0].to_bits(),
                plain_out[frame][0].to_bits(),
                "near left ear must stay bit-identical at frame {frame}"
            );
        }
        assert_ne!(bits(&delayed_out), bits(&plain_out));
    }
    #[test]
    fn head_shadow_and_fractional_itd_localize_seek_retune_and_flip() {
        let alpha = head_shadow_alpha(1.0, 48_000);
        let itd = 5.3_f32 / 48_000.0;
        let delay = itd_delay_samples(itd, 48_000);
        let base = delay.floor() as usize;
        let fraction = delay - base as f32;
        assert_eq!(base, 5);
        let expected_far = {
            let mut delayed = vec![0.0_f32; 64];
            delayed[base] = (1.0 - fraction) * 0.5 + fraction * 0.0;
            delayed[base + 1] = (1.0 - fraction) * 0.0 + fraction * 0.5;
            let mut memory = 0.0_f64;
            delayed
                .into_iter()
                .map(|sample| {
                    memory += alpha * (f64::from(sample) - memory);
                    memory as f32
                })
                .collect::<Vec<_>>()
        };
        let mut impulse = vec![[0.0; 2]; 64];
        impulse[0] = [0.5, 0.5];
        let clip = Clip::new(48_000, impulse).unwrap();
        for (signed_itd, near, far) in [(itd, 1, 0), (-itd, 0, 1)] {
            let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
            let id = mixer.play(clip.clone(), 0, 1.0, false).unwrap();
            mixer.set_voice_itd(id, signed_itd).unwrap();
            mixer.set_voice_head_shadow(id, 1.0).unwrap();
            let mut out = vec![[0.0; 2]; 64];
            mixer.render(&mut out);
            // Near ear: exact fractional-ITD leading impulse, untouched by shadow.
            assert_eq!(out[0][near], 0.5);
            assert!(out[1..].iter().all(|frame| frame[near] == 0.0));
            // Far ear: fractional delayed taps then the one-pole far-ear response.
            for frame in 0..64 {
                assert!(
                    (out[frame][far] - expected_far[frame]).abs() < 1e-6,
                    "far frame {frame}: {} vs {}",
                    out[frame][far],
                    expected_far[frame]
                );
            }
        }
        // Seek resets far-ear filter memory (and ITD/low-pass history) while
        // preserving strength, side and cutoff.
        let long = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * 0.17).sin() * 0.6;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(long, 0, 1.0, true).unwrap();
        mixer.set_voice_itd(id, itd).unwrap();
        mixer.set_voice_head_shadow(id, 1.0).unwrap();
        mixer.render(&mut [[0.0; 2]; 40]);
        let before = *mixer.voices[0]
            .as_ref()
            .unwrap()
            .head_shadow_filter
            .as_ref()
            .unwrap();
        assert!(before.memory.abs() > 1e-6);
        mixer.seek_seconds(id, 0.0).unwrap();
        let after = *mixer.voices[0]
            .as_ref()
            .unwrap()
            .head_shadow_filter
            .as_ref()
            .unwrap();
        assert_eq!(after.side, before.side);
        assert_eq!(after.alpha, before.alpha);
        assert_eq!(after.memory, 0.0);
        assert_eq!(mixer.head_shadow(id), Some(1.0));
        mixer.render(&mut [[0.0; 2]; 8]);
        assert!(mixer.voice_time(id).is_some());
    }
    #[test]
    fn head_shadow_retune_and_sign_flip_preserve_near_ear_and_reset_far_memory() {
        let itd =
            woodworth_itd_seconds(std::f32::consts::FRAC_PI_2, WOODWORTH_HEAD_RADIUS_M, 343.0);
        let clip = Clip::new(
            48_000,
            (0..2_400)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 2_500.0 / 48_000.0).sin() * 0.7;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let mut original = Mixer::new(48_000, 1, 1).unwrap();
        let id = original.play(clip.clone(), 0, 1.0, true).unwrap();
        original.set_voice_itd(id, itd).unwrap();
        original.set_voice_head_shadow(id, 0.5).unwrap();
        let mut control = Mixer::new(48_000, 1, 1).unwrap();
        let control_id = control.play(clip.clone(), 0, 1.0, true).unwrap();
        control.set_voice_itd(control_id, itd).unwrap();
        control.set_voice_head_shadow(control_id, 0.5).unwrap();
        original.render(&mut [[0.0; 2]; 240]);
        control.render(&mut [[0.0; 2]; 240]);
        let time = original.voice_time(id).unwrap();
        let memory_before = original.voices[0]
            .as_ref()
            .unwrap()
            .head_shadow_filter
            .as_ref()
            .unwrap()
            .memory;
        let alpha_before = original.voices[0]
            .as_ref()
            .unwrap()
            .head_shadow_filter
            .as_ref()
            .unwrap()
            .alpha;
        // Retune strength only: cursor, far-ear filter memory and near ear stay
        // unchanged; cutoff/alpha updates immediately.
        original.set_voice_head_shadow(id, 1.0).unwrap();
        assert_eq!(original.voice_time(id), Some(time));
        assert_eq!(original.head_shadow(id), Some(1.0));
        let filter = original.voices[0]
            .as_ref()
            .unwrap()
            .head_shadow_filter
            .as_ref()
            .unwrap();
        assert_eq!(filter.memory, memory_before);
        assert_ne!(filter.alpha, alpha_before);
        assert_eq!(filter.side, HEAD_SHADOW_FAR_LEFT);
        let mut a = vec![[0.0; 2]; 240];
        let mut b = vec![[0.0; 2]; 240];
        original.render(&mut a);
        control.render(&mut b);
        for frame in 0..240 {
            assert_eq!(
                a[frame][1].to_bits(),
                b[frame][1].to_bits(),
                "near ear must stay identical across strength retune at frame {frame}"
            );
        }
        assert_eq!(original.voice_time(id), control.voice_time(control_id));
        assert_ne!(a, b);
        // Flipping the ITD sign switches the far ear and resets only that new
        // far-ear filter's memory; near ear stays bit-identical to a fresh
        // negative-ITD/strength control.
        let time = original.voice_time(id).unwrap();
        original.set_voice_itd(id, -itd).unwrap();
        assert_eq!(original.head_shadow(id), Some(1.0));
        assert_eq!(original.voice_time(id), Some(time));
        let flipped = original.voices[0]
            .as_ref()
            .unwrap()
            .head_shadow_filter
            .as_ref()
            .unwrap();
        assert_eq!(flipped.side, HEAD_SHADOW_FAR_RIGHT);
        assert_eq!(flipped.memory, 0.0);
        assert_eq!(flipped.alpha, head_shadow_alpha(1.0, 48_000));
        let mut flipped_out = vec![[0.0; 2]; 48];
        original.render(&mut flipped_out);
        // Strength zero clears the filter and leaves the voice/ITD active.
        let time = original.voice_time(id).unwrap();
        original.set_voice_head_shadow(id, 0.0).unwrap();
        assert_eq!(original.head_shadow(id), Some(0.0));
        assert_eq!(original.voice_time(id), Some(time));
        assert!(
            original.voices[0]
                .as_ref()
                .unwrap()
                .head_shadow_filter
                .is_none()
        );
        let mut clear_out = vec![[0.0; 2]; 8];
        original.render(&mut clear_out);
        assert!(original.voice_time(id).is_some());
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers head-shadow drain, mid-drain checkpoint, set-zero/set-ITD-zero edges and loop toggle during drain"
    )]
    fn head_shadow_drain_checkpoint_and_zero_edges() {
        let itd = 5.3_f32 / 48_000.0;
        let delay = itd_delay_samples(itd, 48_000);
        let base = delay.floor() as usize;
        let fraction = delay - base as f32;
        let tail = itd_tail_samples(itd, 48_000);
        assert_eq!(base, 5);
        assert_eq!(tail, 6);
        let click = Clip::new(48_000, vec![[0.5, 0.5]]).unwrap();
        let alpha = head_shadow_alpha(1.0, 48_000);
        // One-frame click with head shadow: the far ear is delayed and filtered,
        // and drain stops after ceil(delay) frames (truncating the remaining IIR
        // tail at release, matching the bounded ITD drain policy).
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(click.clone(), 0, 1.0, false).unwrap();
        mixer.set_voice_itd(id, itd).unwrap();
        mixer.set_voice_head_shadow(id, 1.0).unwrap();
        let mut out = vec![[0.0; 2]; 32];
        mixer.render(&mut out);
        assert_eq!(out[0][1], 0.5);
        let far_base = (alpha * f64::from((1.0 - fraction) * 0.5)) as f32;
        assert!((out[base][0] - far_base).abs() < 1e-6);
        assert_eq!(mixer.voice_time(id), None);
        assert_eq!(mixer.head_shadow(id), None);
        assert!(out[tail + 1..].iter().all(|frame| *frame == [0.0; 2]));
        // Mid-drain checkpoint carries head-shadow strength, far side and filter
        // memory, and continues bit-exactly through the pending filtered click.
        let mut original = Mixer::new(48_000, 1, 1).unwrap();
        let id = original.play(click.clone(), 0, 1.0, false).unwrap();
        original.set_voice_itd(id, itd).unwrap();
        original.set_voice_head_shadow(id, 1.0).unwrap();
        let mut prefix = vec![[0.0; 2]; 3];
        original.render(&mut prefix);
        assert!(prefix.iter().all(|frame| frame[0] == 0.0));
        let saved = original.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let saved_voice = saved.voices[0].as_ref().unwrap();
        assert_eq!(saved_voice.head_shadow, 1.0_f32.to_bits());
        assert_eq!(saved_voice.head_shadow_side, Some(HEAD_SHADOW_FAR_LEFT));
        assert!(saved_voice.head_shadow_state.is_some());
        assert_eq!(saved_voice.tail_frames as usize, tail - 2);
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved
            .clone()
            .prepare(|_| Some(click.clone()), 4, 2)
            .unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.head_shadow(restored_id), Some(1.0));
        let mut a = vec![[0.0; 2]; 32];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!(
            original.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
            restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
        );
        // Clearing head shadow mid-drain keeps the ITD tail (now unfiltered),
        // clears the far-ear filter, and keeps the checkpoint valid/restorable.
        let mut unfiltered = Mixer::new(48_000, 1, 1).unwrap();
        let u_id = unfiltered.play(click.clone(), 0, 1.0, false).unwrap();
        unfiltered.set_voice_itd(u_id, itd).unwrap();
        unfiltered.set_voice_head_shadow(u_id, 1.0).unwrap();
        unfiltered.render(&mut [[0.0; 2]; 4]);
        unfiltered.set_voice_head_shadow(u_id, 0.0).unwrap();
        assert_eq!(unfiltered.head_shadow(u_id), Some(0.0));
        assert!(
            unfiltered.voices[0]
                .as_ref()
                .unwrap()
                .head_shadow_filter
                .is_none()
        );
        let mid = unfiltered.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        assert_eq!(mid.voices[0].as_ref().unwrap().head_shadow, 0);
        assert_eq!(mid.voices[0].as_ref().unwrap().head_shadow_side, None);
        assert_eq!(mid.voices[0].as_ref().unwrap().head_shadow_state, None);
        assert!((mid.voices[0].as_ref().unwrap().tail_frames as usize) > 0);
        assert!(mid.clone().prepare(|_| Some(click.clone()), 4, 2).is_ok());
        let mut unfiltered_out = vec![[0.0; 2]; 32];
        unfiltered.render(&mut unfiltered_out);
        // The near right-ear click already played in the 4-frame prefix; the
        // far left-ear fractional taps arrive at total frames floor(delay) and
        // +1 (continuation indices base-4 and base-3) now unfiltered.
        let expected_left = delayed_impulse(delay, 0.5, 36);
        for frame in 0..32 {
            assert_eq!(unfiltered_out[frame][0], expected_left[4 + frame]);
            assert_eq!(unfiltered_out[frame][1], 0.0);
        }
        // Setting ITD to zero mid-drain releases immediately and drops the filter.
        let mut zeroed = Mixer::new(48_000, 1, 1).unwrap();
        let z_id = zeroed.play(click.clone(), 0, 1.0, false).unwrap();
        zeroed.set_voice_itd(z_id, itd).unwrap();
        zeroed.set_voice_head_shadow(z_id, 1.0).unwrap();
        zeroed.render(&mut [[0.0; 2]; 1]);
        zeroed.set_voice_itd(z_id, 0.0).unwrap();
        assert_eq!(zeroed.voice_itd(z_id), None);
        assert_eq!(zeroed.head_shadow(z_id), None);
        assert_eq!(zeroed.voice_time(z_id), None);
        // Enabling looping during drain restarts at cursor 0 and retains the
        // head-shadow far-ear filter/state across a checkpoint restore.
        let mut looping = Mixer::new(48_000, 1, 1).unwrap();
        let l_id = looping.play(click.clone(), 0, 1.0, false).unwrap();
        looping.set_voice_itd(l_id, itd).unwrap();
        looping.set_voice_head_shadow(l_id, 1.0).unwrap();
        looping.render(&mut [[0.0; 2]; 1]);
        looping.set_looping(l_id, true).unwrap();
        assert_eq!(looping.looping(l_id), Some(true));
        assert_eq!(looping.voice_time(l_id), Some(0.0));
        looping.render(&mut [[0.0; 2]; 12]);
        let loop_saved = looping.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let loop_voice = loop_saved.voices[0].as_ref().unwrap();
        assert!(loop_voice.looping);
        assert_eq!(loop_voice.tail_frames, 0);
        assert_eq!(loop_voice.head_shadow_side, Some(HEAD_SHADOW_FAR_LEFT));
        assert!(loop_voice.head_shadow_state.is_some());
        let loop_serial = looping.voice_checkpoint_key(l_id).unwrap();
        let mut loop_restored = loop_saved.prepare(|_| Some(click.clone()), 4, 2).unwrap();
        let loop_restored_id = loop_restored.restored_voice(loop_serial).unwrap();
        let mut a = vec![[0.0; 2]; 32];
        let mut b = a.clone();
        looping.render(&mut a);
        loop_restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert!(a.iter().all(|frame| frame[1] == 0.5));
        assert!(a[base..].iter().any(|frame| frame[0] != 0.0));
        assert_eq!(looping.head_shadow(l_id), Some(1.0));
        assert_eq!(loop_restored.head_shadow(loop_restored_id), Some(1.0));
        // Disabling looping during head-shadowed looping playback plays to the
        // clip end, drains the filtered far-ear tail for ceil(delay) frames and
        // releases both voices identically.
        looping.set_looping(l_id, false).unwrap();
        loop_restored.set_looping(loop_restored_id, false).unwrap();
        let mut a = vec![[0.0; 2]; 32];
        let mut b = a.clone();
        looping.render(&mut a);
        loop_restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!(looping.head_shadow(l_id), None);
        assert_eq!(loop_restored.head_shadow(loop_restored_id), None);
        assert_eq!(
            looping.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
            loop_restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers retune-during-drain tail extension and remaining-tail preservation with bit-exact checkpoint restore"
    )]
    fn itd_retune_during_drain_extends_or_keeps_tail_and_restores() {
        let rate = 48_000_u32;
        let click = Clip::new(rate, vec![[0.5, 0.5]]).unwrap();
        let alpha = head_shadow_alpha(1.0, rate);
        let bits = |frames: &[[f32; 2]]| -> Vec<u32> {
            frames
                .iter()
                .flatten()
                .map(|sample| sample.to_bits())
                .collect()
        };
        // Extend: old delay 2.5 (tail 3); after frame 0 and one drain frame two
        // tail frames remain. Retuning to 8.5 during drain extends the tail to
        // max(2, ceil(8.5)=9) and changes head-shadow strength 0.5 -> 1.0
        // without resetting the (still zero) filter memory or flipping the side.
        let mut original = Mixer::new(rate, 1, 1).unwrap();
        let id = original.play(click.clone(), 0, 1.0, false).unwrap();
        let old_itd = 2.5_f32 / rate as f32;
        let new_itd = 8.5_f32 / rate as f32;
        original.set_voice_itd(id, old_itd).unwrap();
        original.set_voice_head_shadow(id, 0.5).unwrap();
        let mut prefix = vec![[0.0; 2]; 2];
        original.render(&mut prefix);
        assert_eq!(prefix[0], [0.0, 0.5]);
        assert_eq!(prefix[1], [0.0, 0.0]);
        let time = original.voice_time(id).unwrap();
        original.set_voice_itd(id, new_itd).unwrap();
        original.set_voice_head_shadow(id, 1.0).unwrap();
        assert_eq!(original.voice_time(id), Some(time));
        assert_eq!(original.head_shadow(id), Some(1.0));
        let saved = original.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let saved_voice = saved.voices[0].as_ref().unwrap();
        assert_eq!(saved_voice.tail_frames, 9);
        assert_eq!(saved_voice.itd, new_itd.to_bits());
        assert_eq!(saved_voice.head_shadow, 1.0_f32.to_bits());
        assert_eq!(saved_voice.head_shadow_side, Some(HEAD_SHADOW_FAR_LEFT));
        assert!(saved_voice.head_shadow_state.is_some());
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved
            .clone()
            .prepare(|_| Some(click.clone()), 4, 2)
            .unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.voice_itd(restored_id), Some(new_itd));
        assert_eq!(restored.head_shadow(restored_id), Some(1.0));
        let mut a = vec![[0.0; 2]; 16];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        assert_eq!(
            original.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
            restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
        );
        // Continuation index = total frame - 2. New delay 8.5 reads the click
        // from ring slot 0 at total frames 8 and 9 (.25 each); the far-ear
        // one-pole yields y8, y9, y10, then the voice releases after ceil(8.5)
        // drain frames and truncates the remaining IIR tail (ideal y11 != 0).
        let y8 = alpha * 0.25;
        let y9 = y8 + alpha * (0.25 - y8);
        let y10 = y9 + alpha * (0.0 - y9);
        let ideal_y11 = y10 * (1.0 - alpha);
        assert!(ideal_y11 > 1e-4);
        for (frame, expected) in [(6, y8), (7, y9), (8, y10)] {
            assert!(
                (f64::from(a[frame][0]) - expected).abs() < 1e-6,
                "extended drain frame {frame}: {} vs {expected}",
                a[frame][0]
            );
        }
        assert_eq!(a[9][0], 0.0, "far IIR tail is truncated at release");
        assert!(a.iter().all(|frame| frame[1] == 0.0));
        assert_eq!(original.voice_itd(id), None);
        assert_eq!(restored.voice_itd(restored_id), None);
        // Keep: old delay 8.5 (tail 9); after frame 0 and two drain frames seven
        // tail frames remain. Retuning to a shorter 2.5-sample delay (ceil 3)
        // keeps max(7, 3) = 7 drain frames, emits the retuned tap at total frame
        // 3, then lets the far filter decay until release after total frame 9.
        let mut keep = Mixer::new(rate, 1, 1).unwrap();
        let keep_id = keep.play(click.clone(), 0, 1.0, false).unwrap();
        keep.set_voice_itd(keep_id, new_itd).unwrap();
        keep.set_voice_head_shadow(keep_id, 1.0).unwrap();
        let mut prefix = vec![[0.0; 2]; 3];
        keep.render(&mut prefix);
        assert_eq!(prefix[0], [0.0, 0.5]);
        assert!(prefix[1..].iter().all(|frame| *frame == [0.0; 2]));
        assert!(keep.voice_time(keep_id).is_some());
        keep.set_voice_itd(keep_id, old_itd).unwrap();
        let keep_saved = keep.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let keep_voice = keep_saved.voices[0].as_ref().unwrap();
        assert_eq!(keep_voice.tail_frames, 7);
        assert_eq!(keep_voice.itd, old_itd.to_bits());
        assert_eq!(keep_voice.head_shadow_side, Some(HEAD_SHADOW_FAR_LEFT));
        let keep_serial = keep.voice_checkpoint_key(keep_id).unwrap();
        let mut keep_restored = keep_saved
            .clone()
            .prepare(|_| Some(click.clone()), 4, 2)
            .unwrap();
        let keep_restored_id = keep_restored.restored_voice(keep_serial).unwrap();
        let mut a = vec![[0.0; 2]; 16];
        let mut b = a.clone();
        keep.render(&mut a);
        keep_restored.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        assert_eq!(
            keep.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
            keep_restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
        );
        // Retuned delay 2.5: tap .25 enters the filter at total frame 3
        // (continuation index 0); the remaining six drains are IIR decay only.
        let mut expected = alpha * 0.25;
        for frame in 0..7 {
            let sample = f64::from(a[frame][0]);
            assert!(
                (sample - expected).abs() < 1e-6,
                "kept drain frame {frame}: {sample} vs {expected}"
            );
            expected *= 1.0 - alpha;
        }
        assert!(
            expected > 1e-4,
            "ideal truncated tail would still be audible"
        );
        assert_eq!(a[7][0], 0.0, "far IIR tail is truncated at release");
        assert!(a.iter().all(|frame| frame[1] == 0.0));
        assert_eq!(keep.voice_itd(keep_id), None);
        assert_eq!(keep_restored.voice_itd(keep_restored_id), None);
    }

    #[test]
    fn head_shadow_strength_change_during_drain_preserves_memory_and_side() {
        let rate = 48_000_u32;
        let click = Clip::new(rate, vec![[0.5, 0.5]]).unwrap();
        let itd = 10.3_f32 / rate as f32;
        let alpha_old = head_shadow_alpha(0.5, rate);
        let alpha_new = head_shadow_alpha(1.0, rate);
        let mut original = Mixer::new(rate, 1, 1).unwrap();
        let id = original.play(click.clone(), 0, 1.0, false).unwrap();
        original.set_voice_itd(id, itd).unwrap();
        original.set_voice_head_shadow(id, 0.5).unwrap();
        // Render through the first far-ear tap at total frame 10 (continuation
        // prefix 11 frames): the one-pole memory becomes nonzero; one tail
        // frame remains pending.
        let mut prefix = vec![[0.0; 2]; 11];
        original.render(&mut prefix);
        assert_eq!(prefix[0], [0.0, 0.5]);
        let first_tap = (1.0 - 0.3) * 0.5;
        assert!(
            (f64::from(prefix[10][0]) - alpha_old * first_tap).abs() < 1e-6,
            "far first tap {}",
            prefix[10][0]
        );
        let filter_before = *original.voices[0]
            .as_ref()
            .unwrap()
            .head_shadow_filter
            .as_ref()
            .expect("head-shadow filter active");
        assert_eq!(filter_before.side, HEAD_SHADOW_FAR_LEFT);
        assert!(filter_before.memory.abs() > 1e-6);
        let time = original.voice_time(id).unwrap();
        // Changing strength during the drain tail retunes alpha while keeping
        // the side, the existing far-ear filter memory and the pending tail.
        original.set_voice_head_shadow(id, 1.0).unwrap();
        assert_eq!(original.voice_time(id), Some(time));
        assert_eq!(original.head_shadow(id), Some(1.0));
        let filter_after = *original.voices[0]
            .as_ref()
            .unwrap()
            .head_shadow_filter
            .as_ref()
            .unwrap();
        assert_eq!(filter_after.side, filter_before.side);
        assert_eq!(
            filter_after.memory.to_bits(),
            filter_before.memory.to_bits()
        );
        assert_eq!(filter_after.alpha, alpha_new);
        assert_ne!(filter_after.alpha, filter_before.alpha);
        let saved = original.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let saved_voice = saved.voices[0].as_ref().unwrap();
        assert_eq!(saved_voice.tail_frames, 1);
        assert_eq!(saved_voice.head_shadow, 1.0_f32.to_bits());
        assert_eq!(saved_voice.head_shadow_side, Some(HEAD_SHADOW_FAR_LEFT));
        assert_eq!(
            saved_voice.head_shadow_state,
            Some(filter_before.memory.to_bits())
        );
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved
            .clone()
            .prepare(|_| Some(click.clone()), 4, 2)
            .unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.head_shadow(restored_id), Some(1.0));
        let mut a = vec![[0.0; 2]; 8];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!(
            original.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
            restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
        );
        // Final drain frame emits the second fractional tap through the retuned
        // filter using the preserved memory; the ideal next IIR sample is
        // truncated when the voice releases.
        let second_tap = 0.3 * 0.5;
        let y11 = filter_before.memory + alpha_new * (second_tap - filter_before.memory);
        let ideal_y12 = y11 * (1.0 - alpha_new);
        assert!((f64::from(a[0][0]) - y11).abs() < 1e-6);
        assert!(ideal_y12 > 1e-4);
        assert_eq!(a[1][0], 0.0);
        assert!(a[2..].iter().all(|frame| *frame == [0.0; 2]));
        assert_eq!(original.head_shadow(id), None);
        assert_eq!(restored.head_shadow(restored_id), None);
    }

    #[test]
    fn head_shadow_dc_response_and_iir_truncation_at_bounded_release() {
        let rate = 48_000_u32;
        // Explicit DC-response check for the far-ear one-pole: for constant
        // input the filter state converges to that same DC (DC gain 1) while
        // the near ear is bit-identical at every frame.
        for strength in [0.25_f32, 0.5, 0.75, 1.0] {
            for side in [HEAD_SHADOW_FAR_LEFT, HEAD_SHADOW_FAR_RIGHT] {
                let input = [0.6_f32, -0.4_f32];
                let mut filter = HeadShadowFilter::new(rate, strength, side, 0.0);
                let mut out = input;
                for _ in 0..6_000 {
                    out = filter.process(input);
                }
                let (near, far) = if side == HEAD_SHADOW_FAR_LEFT {
                    (1, 0)
                } else {
                    (0, 1)
                };
                assert_eq!(out[near], input[near], "near ear untouched");
                assert!(
                    (out[far] - input[far]).abs() < 1e-6,
                    "strength {strength} side {side}: DC {} vs {}",
                    out[far],
                    input[far]
                );
                assert!((filter.memory - f64::from(input[far])).abs() < 1e-6);
            }
        }
        // Mixer-level constant far-ear input: near ear stays exact, far ear
        // converges to the same DC after the fractional ITD delay, for both
        // far-ear sides.
        let constant = Clip::new(rate, vec![[0.5, 0.5]; 4_800]).unwrap();
        let itd = 5.3_f32 / rate as f32;
        for (signed_itd, near, far) in [(itd, 1, 0), (-itd, 0, 1)] {
            let mut mixer = Mixer::new(rate, 1, 1).unwrap();
            let id = mixer.play(constant.clone(), 0, 1.0, true).unwrap();
            mixer.set_voice_itd(id, signed_itd).unwrap();
            mixer.set_voice_head_shadow(id, 1.0).unwrap();
            let mut out = vec![[0.0; 2]; 4_800];
            mixer.render(&mut out);
            assert!(
                out.iter().all(|frame| frame[near] == 0.5),
                "near ear must stay exact DC"
            );
            assert!(out[..5].iter().all(|frame| frame[far] == 0.0));
            for frame in &out[4_700..] {
                assert!(
                    (frame[far] - 0.5).abs() < 1e-5,
                    "far DC {} vs 0.5",
                    frame[far]
                );
            }
        }
        // Focused truncation pin: a one-frame click at 48 kHz with fractional
        // 5.3-sample ITD and full head shadow drains ceil(5.3)=6 frames. The
        // far-ear one-pole emits its filtered taps at frames 5 and 6, then the
        // voice releases: the residual IIR state at frame 7 would produce a
        // nonzero next sample, but it is intentionally truncated at release.
        let click = Clip::new(rate, vec![[0.5, 0.5]]).unwrap();
        let alpha = head_shadow_alpha(1.0, rate);
        let delay = itd_delay_samples(itd, rate);
        let base = delay.floor() as usize;
        let fraction = delay - base as f32;
        assert_eq!(base, 5);
        assert!((fraction - 0.3).abs() < 1e-4);
        assert_eq!(itd_tail_samples(itd, rate), 6);
        let mut mixer = Mixer::new(rate, 1, 1).unwrap();
        let id = mixer.play(click, 0, 1.0, false).unwrap();
        mixer.set_voice_itd(id, itd).unwrap();
        mixer.set_voice_head_shadow(id, 1.0).unwrap();
        let mut out = vec![[0.0; 2]; 16];
        mixer.render(&mut out);
        assert_eq!(out[0][1], 0.5);
        assert!(out[1..].iter().all(|frame| frame[1] == 0.0));
        let mut delayed = [0.0_f32; 16];
        delayed[base] = (1.0 - fraction) * 0.5 + fraction * 0.0;
        delayed[base + 1] = (1.0 - fraction) * 0.0 + fraction * 0.5;
        let mut memory = 0.0_f64;
        let mut expected = [0.0_f32; 16];
        for (frame, input) in delayed.iter().enumerate() {
            memory += alpha * (f64::from(*input) - memory);
            expected[frame] = memory as f32;
        }
        for (frame, expected) in expected.iter().enumerate().take(7) {
            assert!(
                (out[frame][0] - expected).abs() < 1e-6,
                "emitted far tap frame {frame}: {} vs {expected}",
                out[frame][0]
            );
        }
        let ideal_next = memory * (1.0 - alpha);
        assert!(
            ideal_next > 1e-4,
            "residual IIR state would be audible: {ideal_next}"
        );
        assert_eq!(
            out[7][0], 0.0,
            "far IIR tail is truncated at bounded ITD drain release"
        );
        assert!(out[7..].iter().all(|frame| *frame == [0.0; 2]));
        assert_eq!(mixer.voice_time(id), None);
        assert_eq!(mixer.head_shadow(id), None);
    }

    #[test]
    fn pinna_filter_attenuates_high_frequencies_both_ears_and_bypass_is_bit_exact() {
        let high = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 8_000.0 / 48_000.0).sin() * 0.7;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let low = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 200.0 / 48_000.0).sin() * 0.7;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let render = |clip: Clip, pinna: Option<f32>| -> Vec<[f32; 2]> {
            let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
            let id = mixer.play(clip, 0, 1.0, true).unwrap();
            if let Some(cutoff) = pinna {
                mixer.set_voice_pinna(id, Some(cutoff)).unwrap();
            }
            let mut out = vec![[0.0; 2]; 4_800];
            mixer.render(&mut out);
            out
        };
        let bits = |frames: &[[f32; 2]]| -> Vec<u32> {
            frames
                .iter()
                .flatten()
                .map(|sample| sample.to_bits())
                .collect()
        };
        // Default and explicit None are exact bypasses.
        let no_pinna = render(high.clone(), None);
        let mut explicit = Mixer::new(48_000, 1, 1).unwrap();
        let explicit_id = explicit.play(high.clone(), 0, 1.0, true).unwrap();
        explicit.set_voice_pinna(explicit_id, None).unwrap();
        let mut explicit_out = vec![[0.0; 2]; 4_800];
        explicit.render(&mut explicit_out);
        assert_eq!(bits(&no_pinna), bits(&explicit_out));
        // A 5 kHz pinna low-pass attenuates 8 kHz on both ears (same filter on
        // stereo-duplicated input) while leaving 200 Hz nearly untouched.
        let filtered = render(high.clone(), Some(5_000.0));
        let before = channel_rms(&no_pinna, 0, 1_200);
        let after = channel_rms(&filtered, 0, 1_200);
        assert!(after < before * 0.7, "{after} !< {before} * 0.7");
        assert_eq!(
            channel_rms(&filtered, 0, 1_200),
            channel_rms(&filtered, 1, 1_200)
        );
        for frame in 0..4_800 {
            assert_eq!(filtered[frame][0].to_bits(), filtered[frame][1].to_bits());
        }
        let low_bypass = render(low.clone(), None);
        let low_filtered = render(low, Some(5_000.0));
        let low_before = channel_rms(&low_bypass, 0, 1_200);
        let low_after = channel_rms(&low_filtered, 0, 1_200);
        assert!(
            low_after / low_before > 0.98,
            "low frequency ratio {}",
            low_after / low_before
        );
        // A lower cutoff attenuates the same high frequency more.
        let lower = render(high, Some(2_500.0));
        assert!(channel_rms(&lower, 0, 1_200) < after);
        // Validation and foreign/stopped voices.
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer
            .play(Clip::new(48_000, vec![[0.1; 2]; 8]).unwrap(), 0, 1.0, true)
            .unwrap();
        assert_eq!(mixer.pinna(id), None);
        for invalid in [
            0.0,
            -1.0,
            f32::NAN,
            f32::INFINITY,
            PINNA_MAX_CUTOFF_HZ + 1.0,
        ] {
            assert_eq!(
                mixer.set_voice_pinna(id, Some(invalid)),
                Err(AudioError::InvalidFormat),
                "cutoff {invalid}"
            );
        }
        assert_eq!(mixer.pinna(id), None);
        mixer.set_voice_pinna(id, Some(6_000.0)).unwrap();
        assert_eq!(mixer.pinna(id), Some(6_000.0));
        mixer.stop(id).unwrap();
        assert_eq!(mixer.pinna(id), None);
        assert_eq!(
            mixer.set_voice_pinna(id, Some(6_000.0)),
            Err(AudioError::InvalidVoice)
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers pinna checkpoint continuation, legacy strip, tamper, seek/retune/drain and loop edges"
    )]
    fn pinna_checkpoint_continuation_tamper_and_lifecycle_edges() {
        let clip = Clip::new(
            48_000,
            (0..240)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 2_400.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let mut original = Mixer::new(48_000, 1, 1).unwrap();
        let id = original.play(clip.clone(), 0, 1.0, true).unwrap();
        original.set_voice_pinna(id, Some(6_000.0)).unwrap();
        original.render(&mut [[0.0; 2]; 31]);
        let saved = original.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let saved_voice = saved.voices[0].as_ref().unwrap();
        assert_eq!(saved_voice.pinna_cutoff_hz, Some(6_000.0_f32.to_bits()));
        assert!(saved_voice.pinna_state.is_some());
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.pinna(restored_id), Some(6_000.0));
        for block in 0..60 {
            let mut a = vec![[0.0; 2]; [1, 7, 23, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "pinna block {block}"
            );
            assert_eq!(
                original.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
            );
        }
        // Legacy strip: pre-pinna wires keep playing bit-exactly like a mixer
        // that never had the cue.
        let mut control = Mixer::new(48_000, 1, 1).unwrap();
        control.play(clip.clone(), 0, 1.0, true).unwrap();
        control.render(&mut [[0.0; 2]; 31]);
        let mut legacy = saved.clone();
        {
            let voice = legacy.voices[0].as_mut().unwrap();
            voice.pinna_cutoff_hz = None;
            voice.pinna_state = None;
        }
        let mut legacy_restored = legacy.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let legacy_id = legacy_restored
            .restored_voice(original.voice_checkpoint_key(id).unwrap())
            .unwrap();
        assert_eq!(legacy_restored.pinna(legacy_id), None);
        for block in 0..20 {
            let mut a = vec![[0.0; 2]; [3, 11, 0, 1][block % 4]];
            let mut b = a.clone();
            control.render(&mut a);
            legacy_restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "legacy pinna block {block}"
            );
        }
        // Tamper validation: cutoff/state presence mismatch, range, corrupt
        // memory.
        let prepare = |value: &MixerCheckpoint| {
            value
                .clone()
                .prepare(|_| Some(clip.clone()), 4, 2)
                .map(|_| ())
        };
        for invalid in [0.0, -1.0, f32::NAN, f32::INFINITY, 20_001.0] {
            let mut bad = saved.clone();
            bad.voices[0].as_mut().unwrap().pinna_cutoff_hz = Some(invalid.to_bits());
            assert!(prepare(&bad).is_err(), "cutoff {invalid}");
        }
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().pinna_state = None;
        assert!(prepare(&bad).is_err(), "cutoff without memory");
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().pinna_cutoff_hz = None;
        assert!(prepare(&bad).is_err(), "memory without cutoff");
        for invalid in [f64::NAN, f64::INFINITY, f64::MAX, -1.0e7] {
            let mut bad = saved.clone();
            bad.voices[0].as_mut().unwrap().pinna_state = Some([invalid.to_bits(), 0]);
            assert!(prepare(&bad).is_err(), "memory {invalid}");
        }
        // Retune preserves memory; seek resets memory but keeps the cutoff.
        let before = *original.voices[0].as_ref().unwrap().pinna.as_ref().unwrap();
        original.set_voice_pinna(id, Some(12_000.0)).unwrap();
        let after = *original.voices[0].as_ref().unwrap().pinna.as_ref().unwrap();
        assert_eq!(after.cutoff_hz, 12_000.0);
        assert_eq!(after.memory, before.memory);
        assert_ne!(after.alpha, before.alpha);
        original.seek_seconds(id, 0.0).unwrap();
        let sought = *original.voices[0].as_ref().unwrap().pinna.as_ref().unwrap();
        assert_eq!(sought.cutoff_hz, 12_000.0);
        assert_eq!(sought.memory, [0.0, 0.0]);
        original.set_voice_pinna(id, None).unwrap();
        assert_eq!(original.pinna(id), None);
        // Drain/loop edges: a one-frame click with ITD and pinna drains its
        // bounded ITD tail with the pinna filter applied and then releases;
        // enabling looping during drain keeps the pinna state across a
        // checkpoint restore.
        let click = Clip::new(48_000, vec![[0.5, 0.5]]).unwrap();
        let itd = 5.3_f32 / 48_000.0;
        let mut drain = Mixer::new(48_000, 1, 1).unwrap();
        let drain_id = drain.play(click.clone(), 0, 1.0, false).unwrap();
        drain.set_voice_itd(drain_id, itd).unwrap();
        drain.set_voice_pinna(drain_id, Some(5_000.0)).unwrap();
        let mut drained = vec![[0.0; 2]; 32];
        drain.render(&mut drained);
        assert_eq!(drain.voice_time(drain_id), None);
        assert_eq!(drain.pinna(drain_id), None);
        // Near right ear starts on frame 0 (pinna-filtered); far left arrives at
        // the fractional ITD taps around frames 5..=6 and is pinna-filtered too.
        assert!(drained[0][1] != 0.0);
        assert!(drained[5..8].iter().any(|frame| frame[0] != 0.0));
        let mut looping = Mixer::new(48_000, 1, 1).unwrap();
        let loop_id = looping.play(click.clone(), 0, 1.0, false).unwrap();
        looping.set_voice_itd(loop_id, itd).unwrap();
        looping.set_voice_pinna(loop_id, Some(5_000.0)).unwrap();
        looping.render(&mut [[0.0; 2]; 1]);
        looping.set_looping(loop_id, true).unwrap();
        looping.render(&mut [[0.0; 2]; 12]);
        let loop_saved = looping.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        assert_eq!(
            loop_saved.voices[0].as_ref().unwrap().pinna_cutoff_hz,
            Some(5_000.0_f32.to_bits())
        );
        assert!(loop_saved.voices[0].as_ref().unwrap().pinna_state.is_some());
        let mut loop_restored = loop_saved.prepare(|_| Some(click.clone()), 4, 2).unwrap();
        let mut a = vec![[0.0; 2]; 24];
        let mut b = a.clone();
        looping.render(&mut a);
        loop_restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn pinna_notch_attenuates_center_tone_both_ears_and_validates() {
        let center = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 4_800.0 / 48_000.0).sin() * 0.7;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let low = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 200.0 / 48_000.0).sin() * 0.7;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        // Keep the pinna low-pass at its 20 kHz ceiling so the notch is isolated.
        let render = |clip: Clip, depth: Option<f32>| -> Vec<[f32; 2]> {
            let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
            let id = mixer.play(clip, 0, 1.0, true).unwrap();
            mixer.set_voice_pinna(id, Some(20_000.0)).unwrap();
            if let Some(depth) = depth {
                mixer.set_voice_pinna_notch(id, depth).unwrap();
            }
            let mut out = vec![[0.0; 2]; 4_800];
            mixer.render(&mut out);
            out
        };
        let plain = render(center.clone(), None);
        let half = render(center.clone(), Some(0.45));
        let deep = render(center.clone(), Some(0.9));
        let plain_rms = channel_rms(&plain, 0, 1_200);
        let half_rms = channel_rms(&half, 0, 1_200);
        let deep_rms = channel_rms(&deep, 0, 1_200);
        assert!(
            deep_rms < half_rms * 0.75,
            "{deep_rms} !< {half_rms} * 0.75"
        );
        assert!(
            half_rms < plain_rms * 0.85,
            "{half_rms} !< {plain_rms} * 0.85"
        );
        for out in [&plain, &half, &deep] {
            for frame in out {
                assert_eq!(frame[0].to_bits(), frame[1].to_bits());
            }
        }
        // A 200 Hz tone is far below the 4.8 kHz notch and stays nearly intact.
        let low_plain = render(low.clone(), None);
        let low_notched = render(low, Some(0.9));
        let ratio = channel_rms(&low_notched, 0, 1_200) / channel_rms(&low_plain, 0, 1_200);
        assert!(ratio > 0.98, "low ratio {ratio}");
        // Validation and bypass semantics.
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer
            .play(Clip::new(48_000, vec![[0.1; 2]; 16]).unwrap(), 0, 1.0, true)
            .unwrap();
        assert_eq!(
            mixer.set_voice_pinna_notch(id, 0.5),
            Err(AudioError::InvalidFormat),
            "notch requires an active cutoff"
        );
        mixer.set_voice_pinna(id, Some(20_000.0)).unwrap();
        for invalid in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
            assert_eq!(
                mixer.set_voice_pinna_notch(id, invalid),
                Err(AudioError::InvalidFormat),
                "depth {invalid}"
            );
        }
        mixer.set_voice_pinna_notch(id, 0.7).unwrap();
        assert_eq!(mixer.pinna_notch(id), Some(0.7));
        assert_eq!(mixer.set_voice_pinna_notch(id, 0.0), Ok(()));
        assert_eq!(mixer.pinna_notch(id), None);
        assert_eq!(mixer.pinna(id), Some(20_000.0));
        mixer.set_voice_pinna_notch(id, 0.7).unwrap();
        mixer.set_voice_pinna(id, None).unwrap();
        assert_eq!(mixer.pinna(id), None);
        assert_eq!(mixer.pinna_notch(id), None);
        assert_eq!(
            mixer.set_voice_pinna_notch(id, 0.5),
            Err(AudioError::InvalidFormat),
            "notch after full bypass requires a cutoff"
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers notch checkpoint continuation, legacy strip, tamper, retune/seek/drain and clear semantics"
    )]
    fn pinna_notch_checkpoint_continuation_tamper_and_lifecycle_edges() {
        let clip = Clip::new(
            48_000,
            (0..240)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 1_234.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let mut original = Mixer::new(48_000, 1, 1).unwrap();
        let id = original.play(clip.clone(), 0, 1.0, true).unwrap();
        original.set_voice_pinna(id, Some(20_000.0)).unwrap();
        original.set_voice_pinna_notch(id, 0.65).unwrap();
        original.render(&mut [[0.0; 2]; 31]);
        let saved = original.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        {
            let voice = saved.voices[0].as_ref().unwrap();
            assert_eq!(voice.pinna_notch_depth, Some(0.65_f32.to_bits()));
            assert_eq!(voice.pinna_notch_state.map(|state| state.len()), Some(4));
        }
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.pinna_notch(restored_id), Some(0.65));
        for block in 0..60 {
            let mut a = vec![[0.0; 2]; [1, 7, 23, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "notch block {block}"
            );
            assert_eq!(
                original.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
            );
        }
        // Legacy cutoff-only: strip notch fields; continue bit-exactly like a
        // mixer that never applied the notch.
        let mut control = Mixer::new(48_000, 1, 1).unwrap();
        let control_id = control.play(clip.clone(), 0, 1.0, true).unwrap();
        control.set_voice_pinna(control_id, Some(20_000.0)).unwrap();
        control.render(&mut [[0.0; 2]; 31]);
        let mut legacy = saved.clone();
        {
            let voice = legacy.voices[0].as_mut().unwrap();
            voice.pinna_notch_depth = None;
            voice.pinna_notch_state = None;
        }
        let mut legacy_restored = legacy
            .clone()
            .prepare(|_| Some(clip.clone()), 4, 2)
            .unwrap();
        let legacy_id = legacy_restored
            .restored_voice(original.voice_checkpoint_key(id).unwrap())
            .unwrap();
        assert_eq!(legacy_restored.pinna_notch(legacy_id), None);
        assert_eq!(legacy_restored.pinna(legacy_id), Some(20_000.0));
        for block in 0..20 {
            let mut a = vec![[0.0; 2]; [3, 11, 0, 1][block % 4]];
            let mut b = a.clone();
            control.render(&mut a);
            legacy_restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "legacy notch block {block}"
            );
        }
        // Tamper validation: range, presence pairing, corrupt state, and notch
        // without a cutoff.
        let prepare = |value: &MixerCheckpoint| {
            value
                .clone()
                .prepare(|_| Some(clip.clone()), 4, 2)
                .map(|_| ())
        };
        for invalid in [0.0, -0.1, 1.1, f32::NAN, f32::INFINITY] {
            let mut bad = saved.clone();
            bad.voices[0].as_mut().unwrap().pinna_notch_depth = Some(invalid.to_bits());
            assert!(prepare(&bad).is_err(), "notch depth {invalid}");
        }
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().pinna_notch_state = None;
        assert!(prepare(&bad).is_err(), "notch depth without state");
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().pinna_notch_depth = None;
        assert!(prepare(&bad).is_err(), "notch state without depth");
        for invalid in [f64::NAN, f64::INFINITY, f64::MAX, -1.0e7] {
            let mut bad = saved.clone();
            bad.voices[0].as_mut().unwrap().pinna_notch_state = Some([invalid.to_bits(), 0, 0, 0]);
            assert!(prepare(&bad).is_err(), "notch state {invalid}");
        }
        let mut bad = saved.clone();
        {
            let voice = bad.voices[0].as_mut().unwrap();
            voice.pinna_cutoff_hz = None;
            voice.pinna_state = None;
        }
        assert!(prepare(&bad).is_err(), "notch without cutoff");
        // Explicit zero depth with no state is an accepted bypass marker.
        let mut zero = saved.clone();
        {
            let voice = zero.voices[0].as_mut().unwrap();
            voice.pinna_notch_depth = Some(0.0_f32.to_bits());
            voice.pinna_notch_state = None;
        }
        assert!(prepare(&zero).is_ok());
        // Retune preserves biquad state; seek resets both pinna memories while
        // preserving cutoff/depth.
        let before = *original.voices[0]
            .as_ref()
            .unwrap()
            .pinna_notch
            .as_ref()
            .unwrap();
        original.set_voice_pinna_notch(id, 0.35).unwrap();
        let after = *original.voices[0]
            .as_ref()
            .unwrap()
            .pinna_notch
            .as_ref()
            .unwrap();
        assert_eq!(after.depth, 0.35);
        assert_eq!(after.state, before.state);
        original.seek_seconds(id, 0.0).unwrap();
        let sought = *original.voices[0]
            .as_ref()
            .unwrap()
            .pinna_notch
            .as_ref()
            .unwrap();
        assert_eq!(sought.depth, 0.35);
        assert_eq!(sought.state, [[0.0; 2]; 2]);
        // Drain edges: notch rings during the bounded ITD drain and is truncated
        // at release.
        let click = Clip::new(48_000, vec![[0.5, 0.5]]).unwrap();
        let mut drain = Mixer::new(48_000, 1, 1).unwrap();
        let drain_id = drain.play(click, 0, 1.0, false).unwrap();
        drain.set_voice_itd(drain_id, 5.3_f32 / 48_000.0).unwrap();
        drain.set_voice_pinna(drain_id, Some(20_000.0)).unwrap();
        drain.set_voice_pinna_notch(drain_id, 0.9).unwrap();
        let mut out = vec![[0.0; 2]; 32];
        drain.render(&mut out);
        assert_eq!(drain.voice_time(drain_id), None);
        assert_eq!(drain.pinna_notch(drain_id), None);
        assert!(out.iter().flatten().all(|value| value.is_finite()));
        assert!(out[..8].iter().any(|frame| *frame != [0.0; 2]));
    }

    #[test]
    fn itd_44k1_clamps_ring_drain_and_fractional_taps() {
        let rate = 44_100_u32;
        // 0.001 s at 44.1 kHz is 44.1 samples; the pre-existing ring admits only
        // round(0.001 * rate) = 44 delay samples plus one guard tap.
        assert_eq!(itd_max_delay_samples(rate), 44);
        assert_eq!(ItdDelay::capacity(rate), 45);
        assert_eq!(itd_delay_samples(MAX_INTERAURAL_DELAY_SECONDS, rate), 44.0);
        assert_eq!(itd_tail_samples(MAX_INTERAURAL_DELAY_SECONDS, rate), 44);
        let click = Clip::new(rate, vec![[0.5, 0.5]]).unwrap();
        // At the clamped max delay the one-frame click drains for exactly 44
        // frames: capacity stays held through 43 drain frames and releases on
        // the 44th.
        let mut mixer = Mixer::new(rate, 1, 1).unwrap();
        let id = mixer.play(click.clone(), 0, 1.0, false).unwrap();
        mixer
            .set_voice_itd(id, MAX_INTERAURAL_DELAY_SECONDS)
            .unwrap();
        assert_eq!(
            mixer.voice_itd(id).unwrap().to_bits(),
            MAX_INTERAURAL_DELAY_SECONDS.to_bits()
        );
        let second = Clip::new(rate, vec![[0.25, 0.25]]).unwrap();
        let mut first = [[0.0; 2]; 1];
        mixer.render(&mut first);
        assert_eq!(first[0], [0.0, 0.5]);
        assert_eq!(
            mixer.play(second.clone(), 0, 1.0, true),
            Err(AudioError::Capacity)
        );
        let mut drain_43 = vec![[0.0; 2]; 43];
        mixer.render(&mut drain_43);
        assert!(
            mixer.voice_itd(id).is_some(),
            "still draining after 43 of 44 tail frames"
        );
        assert!(drain_43.iter().all(|frame| *frame == [0.0; 2]));
        assert_eq!(
            mixer.play(second.clone(), 0, 1.0, true),
            Err(AudioError::Capacity)
        );
        let mut final_frame = [[0.0; 2]; 1];
        mixer.render(&mut final_frame);
        assert_eq!(final_frame[0], [0.5, 0.0]);
        assert_eq!(mixer.voice_itd(id), None);
        assert_eq!(mixer.voice_time(id), None);
        assert_eq!(mixer.head_shadow(id), None);
        assert!(mixer.play(second.clone(), 0, 1.0, true).is_ok());
        // Same max-delay click over a full render: lagging ear at frame 44,
        // leading ear at frame 0, everything else zero, then released.
        let mut full = Mixer::new(rate, 1, 1).unwrap();
        let full_id = full.play(click.clone(), 0, 1.0, false).unwrap();
        full.set_voice_itd(full_id, MAX_INTERAURAL_DELAY_SECONDS)
            .unwrap();
        let mut out = vec![[0.0; 2]; 64];
        full.render(&mut out);
        assert_eq!(out[0], [0.0, 0.5]);
        assert_eq!(out[44], [0.5, 0.0]);
        for (frame, sample) in out.iter().enumerate() {
            assert_eq!(
                *sample,
                if frame == 0 {
                    [0.0, 0.5]
                } else if frame == 44 {
                    [0.5, 0.0]
                } else {
                    [0.0, 0.0]
                },
                "44.1k max-delay frame {frame}"
            );
        }
        assert_eq!(full.voice_itd(full_id), None);
        // Sub-sample fractional delay at 44.1 kHz: 0.5 sample splits the .5
        // impulse into .25/.25 at frames 0/1 (ring length 45, drain ceil(.5)=1).
        let half = 0.5_f32 / rate as f32;
        assert_eq!(itd_delay_samples(half, rate), 0.5);
        assert_eq!(itd_tail_samples(half, rate), 1);
        let mut half_mixer = Mixer::new(rate, 1, 1).unwrap();
        let half_id = half_mixer.play(click.clone(), 0, 1.0, false).unwrap();
        half_mixer.set_voice_itd(half_id, half).unwrap();
        let mut half_out = vec![[0.0; 2]; 8];
        half_mixer.render(&mut half_out);
        assert_eq!(half_out[0], [0.25, 0.5]);
        assert_eq!(half_out[1], [0.25, 0.0]);
        assert!(half_out[2..].iter().all(|frame| *frame == [0.0; 2]));
        assert_eq!(half_mixer.voice_itd(half_id), None);
        // Near-max fractional delay (43.5 samples): the second tap reads the
        // ring's last representable offset (44), and the tail is ceil(43.5)=44.
        let near_max = 43.5_f32 / rate as f32;
        assert_eq!(itd_delay_samples(near_max, rate), 43.5);
        assert_eq!(itd_tail_samples(near_max, rate), 44);
        let mut near_mixer = Mixer::new(rate, 1, 1).unwrap();
        let near_id = near_mixer.play(click.clone(), 0, 1.0, false).unwrap();
        near_mixer.set_voice_itd(near_id, near_max).unwrap();
        let mut near_out = vec![[0.0; 2]; 48];
        near_mixer.render(&mut near_out);
        assert_eq!(near_out[0], [0.0, 0.5]);
        assert_eq!(near_out[43], [0.25, 0.0]);
        assert_eq!(near_out[44], [0.25, 0.0]);
        assert!(near_out[1..43].iter().all(|frame| *frame == [0.0; 2]));
        assert!(near_out[45..].iter().all(|frame| *frame == [0.0; 2]));
        assert_eq!(near_mixer.voice_itd(near_id), None);
    }

    #[test]
    fn reverb_tail_decay_matches_rt60() {
        let impulse = Clip::new(48_000, vec![[0.5; 2]]).unwrap();
        for target in [0.5_f32, 1.0_f32] {
            let frames = (48_000.0 * (f64::from(target) * 1.5 + 0.2)) as usize;
            let output = render_reverb(
                Some(ReverbSettings {
                    rt60_seconds: target,
                    wet: 1.0,
                    damping: 0.0,
                    pre_delay: 0.0,
                }),
                impulse.clone(),
                frames,
            );
            for channel in 0..2 {
                let fitted = fitted_reverb_rt60(&output, channel, target);
                let error = (fitted - f64::from(target)).abs() / f64::from(target);
                assert!(error < 0.25, "target {target}: fitted {fitted}");
            }
        }
    }
    #[test]
    fn reverb_hf_damping_attenuates_high_frequencies_faster() {
        let target = 0.8_f32;
        let frames = (48_000.0 * (f64::from(target) * 2.0 + 0.2)) as usize;
        let impulse = Clip::new(48_000, vec![[0.5; 2]]).unwrap();
        let mut high_ratios = Vec::new();
        for damping in [0.0_f32, 0.5, 1.0] {
            let output = render_reverb(
                Some(ReverbSettings {
                    rt60_seconds: target,
                    wet: 1.0,
                    damping,
                    pre_delay: 0.0,
                }),
                impulse.clone(),
                frames,
            );
            // Low band (< ~230 Hz) for RT60, high band (> ~2 kHz) for HF decay.
            let (low, _) = split_bands(&output, 0.97);
            let (_, high) = split_bands(&output, 0.77);
            // Low-frequency RT60 stays governed by rt60 for all damping values.
            for channel in 0..2 {
                let fitted = fitted_reverb_rt60(&low, channel, target);
                let error = (fitted - f64::from(target)).abs() / f64::from(target);
                assert!(
                    error < 0.25,
                    "damping {damping} channel {channel}: fitted {fitted}"
                );
            }
            let low_ratio = window_rms(&low, 19_200, 28_800) / window_rms(&low, 2_400, 7_200);
            let high_ratio = window_rms(&high, 19_200, 28_800) / window_rms(&high, 2_400, 7_200);
            assert!(low_ratio > 0.0 && high_ratio > 0.0);
            if damping > 0.0 {
                assert!(
                    high_ratio < low_ratio,
                    "damping {damping}: high {high_ratio} low {low_ratio}"
                );
            }
            high_ratios.push(high_ratio);
        }
        // Damping=0 keeps the legacy undamped tail; increasing damping shrinks
        // the high-band late tail monotonically.
        assert!(
            high_ratios[0] > high_ratios[1] * 1.5,
            "high ratios {high_ratios:?}"
        );
        assert!(
            high_ratios[1] > high_ratios[2] * 1.5,
            "high ratios {high_ratios:?}"
        );
        assert!(
            high_ratios[0] > high_ratios[2] * 5.0,
            "high ratios {high_ratios:?}"
        );
    }
    #[test]
    fn reverb_pre_delay_delays_wet_onset_and_zero_is_bit_legacy() {
        let impulse = Clip::new(48_000, vec![[0.5; 2]]).unwrap();
        let frames = 9_600;
        let settings = |pre_delay| ReverbSettings {
            rt60_seconds: 0.8,
            wet: 1.0,
            damping: 0.0,
            pre_delay,
        };
        let dry = render_reverb(None, impulse.clone(), frames);
        let base = render_reverb(Some(settings(0.0)), impulse.clone(), frames);
        let delayed = render_reverb(Some(settings(0.02)), impulse.clone(), frames);
        let delay = 960usize; // round(0.02 * 48_000)
        // Dry direct path is unchanged by pre-delay.
        assert_eq!(delayed[0], dry[0]);
        assert_eq!(base[0], dry[0]);
        // Wet energy shifts by exactly `delay` samples: subtracting the dry
        // impulse leaves the delayed network response equal to the base response
        // shifted right by `delay` frames, bit-for-bit.
        let wet = |output: &[[f32; 2]], index: usize| -> [f32; 2] {
            [
                output[index][0] - dry[index][0],
                output[index][1] - dry[index][1],
            ]
        };
        for index in 0..frames - delay {
            assert_eq!(
                wet(&delayed, index + delay).map(f32::to_bits),
                wet(&base, index).map(f32::to_bits),
                "wet frame {index} must shift by {delay}"
            );
        }
        let onset = |output: &[[f32; 2]]| -> usize {
            (0..frames)
                .find(|index| {
                    let frame = wet(output, *index);
                    frame[0].abs() > 1e-12 || frame[1].abs() > 1e-12
                })
                .expect("reverb onset")
        };
        let base_onset = onset(&base);
        assert_eq!(onset(&delayed), base_onset + delay);
        // `pre_delay == 0` remains the exact legacy path (no pre-delay ring).
        assert!(base[1..].iter().flatten().any(|sample| *sample != 0.0));
    }
    #[test]
    fn chunk_boundaries_pause_loop_and_completion() {
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer
            .play(clip(vec![[0.2, 0.4], [0.6, 0.8]]), 0, 1.0, false)
            .unwrap();
        let mut out = [[0.0; 2]; 1];
        mixer.render(&mut out);
        assert_eq!(out[0], [0.2, 0.4]);
        mixer.pause(id, true).unwrap();
        mixer.render(&mut out);
        assert_eq!(out[0], [0.0; 2]);
        mixer.pause(id, false).unwrap();
        mixer.render(&mut out);
        assert_eq!(out[0], [0.6, 0.8]);
        assert_eq!(mixer.stop(id), Err(AudioError::InvalidVoice));
        let next = mixer.play(clip(vec![[0.25; 2]]), 0, 1.0, true).unwrap();
        assert_ne!(id, next);
        let mut out = [[0.0; 2]; 3];
        mixer.render(&mut out);
        assert_eq!(out, [[0.25; 2]; 3]);
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers range start/stop/loop wrapping, validation and full-clip equivalence"
    )]
    fn voice_range_starts_stops_wraps_and_validates() {
        let rate = 48_000_u32;
        let frames: Vec<[f32; 2]> = (0..8)
            .map(|i| {
                let value = (i + 1) as f32 * 0.1;
                [value, -value]
            })
            .collect();
        let source = Clip::new(rate, frames.clone()).unwrap();
        let range = |start: f32, end: f32| {
            let rate_seconds = 1.0 / rate as f32;
            VoiceRange {
                start_seconds: start * rate_seconds,
                end_seconds: end * rate_seconds,
            }
        };
        let mut mixer = Mixer::new(rate, 2, 1).unwrap();
        // Non-looping sub-range starts at range start, stops at range end and
        // releases without playing any frame outside the range.
        let id = mixer
            .play_with_range(source.clone(), 0, 1.0, false, Some(range(2.0, 5.0)))
            .unwrap();
        assert_eq!(mixer.voice_clip_frames(id), Some(8));
        assert!((mixer.voice_time(id).unwrap() - 2.0 / rate as f32).abs() < 1e-9);
        let effective = mixer.voice_range(id).unwrap();
        assert!((effective.start_seconds - 2.0 / rate as f32).abs() < 1e-9);
        assert!((effective.end_seconds - 5.0 / rate as f32).abs() < 1e-9);
        let mut out = vec![[0.0; 2]; 6];
        mixer.render(&mut out);
        assert_eq!(out[0], frames[2]);
        assert_eq!(out[1], frames[3]);
        assert_eq!(out[2], frames[4]);
        assert!(out[3..].iter().all(|frame| *frame == [0.0; 2]));
        assert_eq!(mixer.voice_time(id), None);
        assert_eq!(mixer.voice_range(id), None);
        assert_eq!(mixer.voice_clip_frames(id), None);
        // Looping wraps to range start, never to clip frame 0.
        let loop_id = mixer
            .play_with_range(source.clone(), 0, 1.0, true, Some(range(2.0, 5.0)))
            .unwrap();
        let mut out = vec![[0.0; 2]; 8];
        mixer.render(&mut out);
        let expected = [2, 3, 4, 2, 3, 4, 2, 3].map(|index| frames[index]);
        assert_eq!(out, expected);
        assert!(mixer.voice_time(loop_id).is_some());
        assert_eq!(mixer.looping(loop_id), Some(true));
        let rate_seconds = 1.0 / rate as f32;
        for bad in [
            VoiceRange {
                start_seconds: -rate_seconds,
                end_seconds: 0.00002,
            },
            VoiceRange {
                start_seconds: f32::NAN,
                end_seconds: 0.0001,
            },
            VoiceRange {
                start_seconds: 0.0,
                end_seconds: f32::INFINITY,
            },
            VoiceRange {
                start_seconds: 3.0 * rate_seconds,
                end_seconds: 2.0 * rate_seconds,
            },
            VoiceRange {
                start_seconds: 2.0 * rate_seconds,
                end_seconds: 2.0 * rate_seconds,
            },
            VoiceRange {
                start_seconds: 0.0,
                end_seconds: 9.0 * rate_seconds,
            },
            VoiceRange {
                start_seconds: 0.0,
                end_seconds: 100_000.0,
            },
        ] {
            assert_eq!(
                mixer.play_with_range(source.clone(), 0, 1.0, false, Some(bad)),
                Err(AudioError::InvalidFormat),
                "invalid range {bad:?}"
            );
        }
        mixer.stop(loop_id).unwrap();
        // An explicit full-clip range matches unrestricted playback bit-exactly.
        let full = range(0.0, 8.0);
        let source_full = Clip::new(rate, frames.clone()).unwrap();
        let mut ranged_mixer = Mixer::new(rate, 1, 1).unwrap();
        let ranged = ranged_mixer
            .play_with_range(source_full.clone(), 0, 0.8, true, Some(full))
            .unwrap();
        let mut control = Mixer::new(rate, 1, 1).unwrap();
        let control_id = control
            .play_with_range(source_full.clone(), 0, 0.8, true, None)
            .unwrap();
        let mut plain_mixer = Mixer::new(rate, 1, 1).unwrap();
        let plain = plain_mixer.play(source, 0, 0.8, true).unwrap();
        let mut a = vec![[0.0; 2]; 17];
        let mut b = vec![[0.0; 2]; 17];
        let mut c = vec![[0.0; 2]; 17];
        ranged_mixer.render(&mut a);
        control.render(&mut b);
        plain_mixer.render(&mut c);
        assert_eq!(bits(&a), bits(&b));
        assert_eq!(bits(&a), bits(&c));
        assert!(ranged_mixer.voice_time(ranged).is_some());
        assert!(plain_mixer.voice_time(plain).is_some());
        assert!(control.voice_time(control_id).is_some());
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers pause, seek clamping, speed, live range updates and validation on one voice"
    )]
    fn voice_range_seek_pause_speed_and_updates() {
        let rate = 48_000_u32;
        let frames: Vec<[f32; 2]> = (0..10)
            .map(|i| {
                let value = (i + 1) as f32 * 0.08;
                [value, -value]
            })
            .collect();
        let source = Clip::new(rate, frames.clone()).unwrap();
        let rate_seconds = 1.0 / rate as f32;
        let range = |start: f32, end: f32| VoiceRange {
            start_seconds: start * rate_seconds,
            end_seconds: end * rate_seconds,
        };
        let mut mixer = Mixer::new(rate, 4, 1).unwrap();
        let id = mixer
            .play_with_range(source.clone(), 0, 1.0, true, Some(range(2.0, 8.0)))
            .unwrap();
        let mut out = [[0.0; 2]; 1];
        mixer.render(&mut out);
        assert_eq!(out[0], frames[2]);
        assert!((mixer.voice_time(id).unwrap() - 3.0 * rate_seconds).abs() < 1e-9);
        mixer.pause(id, true).unwrap();
        let mut paused_out = [[1.0; 2]; 1];
        mixer.render(&mut paused_out);
        assert_eq!(paused_out[0], [0.0; 2]);
        assert!((mixer.voice_time(id).unwrap() - 3.0 * rate_seconds).abs() < 1e-9);
        mixer.pause(id, false).unwrap();
        mixer.render(&mut out);
        assert_eq!(out[0], frames[3]);
        // Seeks are absolute clip times; targets outside clamp into the range.
        let seek = |mixer: &mut Mixer, id, seconds: f64| mixer.seek_seconds(id, seconds).unwrap();
        assert!((seek(&mut mixer, id, 0.0) as f64 - 2.0 / f64::from(rate)).abs() < 1e-7);
        assert!((mixer.voice_time(id).unwrap() - 2.0 * rate_seconds).abs() < 1e-9);
        mixer.render(&mut out);
        assert_eq!(out[0], frames[2]);
        assert!(
            (seek(&mut mixer, id, 5.0 / f64::from(rate)) as f64 - 5.0 / f64::from(rate)).abs()
                < 1e-7
        );
        mixer.render(&mut out);
        assert_eq!(out[0], frames[5]);
        assert!(
            (seek(&mut mixer, id, 9.0 / f64::from(rate)) as f64 - 7.0 / f64::from(rate)).abs()
                < 1e-7
        );
        assert!((mixer.voice_time(id).unwrap() - 7.0 * rate_seconds).abs() < 1e-9);
        mixer.render(&mut out);
        assert_eq!(out[0], frames[7]);
        mixer.render(&mut out);
        assert_eq!(out[0], frames[2], "looping wraps after range end");
        assert!((seek(&mut mixer, id, 1_000.0) as f64 - 7.0 / f64::from(rate)).abs() < 1e-7);
        assert_eq!(mixer.seek_seconds(id, -1.0), Err(AudioError::InvalidFormat));
        assert_eq!(
            mixer.seek_seconds(id, f64::NAN),
            Err(AudioError::InvalidFormat)
        );
        mixer.stop(id).unwrap();
        // Speed scales range progress and still stops at range end / wraps
        // inside the range for looping voices.
        let fast = mixer
            .play_with_range(source.clone(), 0, 1.0, false, Some(range(2.0, 6.0)))
            .unwrap();
        mixer.set_speed(fast, 2.0).unwrap();
        let mut fast_out = vec![[0.0; 2]; 6];
        mixer.render(&mut fast_out);
        assert_eq!(&fast_out[..2], &[frames[2], frames[4]]);
        assert!(fast_out[2..].iter().all(|frame| *frame == [0.0; 2]));
        assert_eq!(mixer.voice_time(fast), None);
        let slow = mixer
            .play_with_range(source.clone(), 0, 1.0, true, Some(range(2.0, 4.0)))
            .unwrap();
        mixer.set_speed(slow, 0.5).unwrap();
        let mut slow_out = vec![[0.0; 2]; 5];
        mixer.render(&mut slow_out);
        let midpoint =
            |a: [f32; 2], b: [f32; 2]| [a[0] + (b[0] - a[0]) * 0.5, a[1] + (b[1] - a[1]) * 0.5];
        assert_eq!(slow_out[0], frames[2]);
        assert_eq!(slow_out[1], midpoint(frames[2], frames[3]));
        assert_eq!(slow_out[2], frames[3]);
        assert_eq!(slow_out[3], midpoint(frames[3], frames[2]));
        assert_eq!(slow_out[4], frames[2]);
        mixer.stop(slow).unwrap();
        // Live range updates preserve an in-range cursor and relocate an
        // out-of-range cursor to the new range start.
        let updated = mixer
            .play_with_range(source.clone(), 0, 1.0, true, None)
            .unwrap();
        let mut one = [[0.0; 2]; 1];
        mixer.render(&mut one);
        assert_eq!(one[0], frames[0]);
        mixer
            .set_voice_range(updated, Some(range(3.0, 6.0)))
            .unwrap();
        assert!((mixer.voice_time(updated).unwrap() - 3.0 * rate_seconds).abs() < 1e-9);
        mixer.render(&mut one);
        assert_eq!(one[0], frames[3]);
        mixer
            .set_voice_range(updated, Some(range(4.0, 7.0)))
            .unwrap();
        assert!((mixer.voice_time(updated).unwrap() - 4.0 * rate_seconds).abs() < 1e-9);
        mixer.render(&mut one);
        assert_eq!(one[0], frames[4]);
        mixer
            .set_voice_range(updated, Some(range(0.0, 2.0)))
            .unwrap();
        assert_eq!(mixer.voice_time(updated), Some(0.0));
        mixer.render(&mut one);
        assert_eq!(one[0], frames[0]);
        mixer.set_voice_range(updated, None).unwrap();
        assert!((mixer.voice_time(updated).unwrap() - rate_seconds).abs() < 1e-9);
        mixer.render(&mut one);
        assert_eq!(one[0], frames[1]);
        let before = mixer.voice_time(updated);
        for bad in [
            VoiceRange {
                start_seconds: f32::NAN,
                end_seconds: 0.001,
            },
            VoiceRange {
                start_seconds: 0.004,
                end_seconds: 0.002,
            },
            VoiceRange {
                start_seconds: 0.0,
                end_seconds: 1.0,
            },
        ] {
            assert_eq!(
                mixer.set_voice_range(updated, Some(bad)),
                Err(AudioError::InvalidFormat)
            );
        }
        assert_eq!(mixer.voice_time(updated), before);
        assert_eq!(
            mixer.set_voice_range(updated, Some(range(2.0, 4.0))),
            Ok(())
        );
        assert!((mixer.voice_time(updated).unwrap() - 2.0 * rate_seconds).abs() < 1e-9);
        mixer.stop(updated).unwrap();
        assert_eq!(
            mixer.set_voice_range(updated, Some(range(2.0, 4.0))),
            Err(AudioError::InvalidVoice)
        );
    }
    #[test]
    fn voice_range_filter_tails_match_sliced_clip_and_drain_restart() {
        let rate = 48_000_u32;
        let frames: Vec<[f32; 2]> = (0..32)
            .map(|i| {
                let left = (i as f32 * 0.37).sin() * 0.5;
                let right = (i as f32 * 0.53).cos() * 0.4;
                [left, right]
            })
            .collect();
        let source = Clip::new(rate, frames.clone()).unwrap();
        let sliced = Clip::new(rate, frames[6..12].to_vec()).unwrap();
        let range = VoiceRange {
            start_seconds: 6.0 / rate as f32,
            end_seconds: 12.0 / rate as f32,
        };
        let itd =
            woodworth_itd_seconds(std::f32::consts::FRAC_PI_2, WOODWORTH_HEAD_RADIUS_M, 343.0);
        let configure = |mixer: &mut Mixer, id: VoiceId, looping: bool| {
            mixer.set_voice_lowpass(id, Some(1_800.0)).unwrap();
            mixer.set_voice_itd(id, itd).unwrap();
            mixer.set_voice_head_shadow(id, 0.6).unwrap();
            mixer.set_voice_pinna(id, Some(4_000.0)).unwrap();
            mixer.set_voice_pinna_notch(id, 0.4).unwrap();
            assert_eq!(mixer.looping(id), Some(looping));
        };
        // Non-looping range output (including ITD/head-shadow/pinna/notch tail)
        // matches playing the sliced PCM with the same chain bit-exactly.
        let mut ranged = Mixer::new(rate, 1, 1).unwrap();
        let ranged_id = ranged
            .play_with_range(source.clone(), 0, 1.0, false, Some(range))
            .unwrap();
        configure(&mut ranged, ranged_id, false);
        let mut reference = Mixer::new(rate, 1, 1).unwrap();
        let reference_id = reference.play(sliced.clone(), 0, 1.0, false).unwrap();
        configure(&mut reference, reference_id, false);
        let mut a = vec![[0.0; 2]; 160];
        let mut b = vec![[0.0; 2]; 160];
        ranged.render(&mut a);
        reference.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        assert!(
            a[6..].iter().flatten().any(|sample| *sample != 0.0),
            "ranged one-shot must emit its filtered ITD tail after range end"
        );
        assert_eq!(ranged.voice_time(ranged_id), None);
        assert_eq!(reference.voice_time(reference_id), None);
        // Looping range wraps to range start while preserving filter history,
        // matching the looping sliced clip bit-exactly.
        let mut loop_range = Mixer::new(rate, 1, 1).unwrap();
        let loop_range_id = loop_range
            .play_with_range(source.clone(), 0, 1.0, true, Some(range))
            .unwrap();
        configure(&mut loop_range, loop_range_id, true);
        let mut loop_ref = Mixer::new(rate, 1, 1).unwrap();
        let loop_ref_id = loop_ref.play(sliced.clone(), 0, 1.0, true).unwrap();
        configure(&mut loop_ref, loop_ref_id, true);
        let mut a = vec![[0.0; 2]; 257];
        let mut b = vec![[0.0; 2]; 257];
        loop_range.render(&mut a[..17]);
        loop_range.render(&mut a[17..]);
        loop_ref.render(&mut b[..17]);
        loop_ref.render(&mut b[17..]);
        assert_eq!(bits(&a), bits(&b));
        assert!(loop_range.voice_time(loop_range_id).is_some());
        // Seeking before the range clamps to range start and resets all filter
        // histories, matching a freshly configured ranged voice.
        loop_range.seek_seconds(loop_range_id, 0.0).unwrap();
        let mut fresh = Mixer::new(rate, 1, 1).unwrap();
        let fresh_id = fresh
            .play_with_range(source.clone(), 0, 1.0, true, Some(range))
            .unwrap();
        configure(&mut fresh, fresh_id, true);
        let mut a = vec![[0.0; 2]; 39];
        let mut b = vec![[0.0; 2]; 39];
        loop_range.render(&mut a);
        fresh.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        // Enabling looping during a ranged one-shot's ITD drain restarts at the
        // range start (not clip frame 0) and keeps delay history.
        let click_frames: Vec<[f32; 2]> = (0..8)
            .map(|i| {
                let value = 0.1 + i as f32 * 0.05;
                [value, value]
            })
            .collect();
        let click_clip = Clip::new(rate, click_frames.clone()).unwrap();
        let short = VoiceRange {
            start_seconds: 2.0 / rate as f32,
            end_seconds: 4.0 / rate as f32,
        };
        let mut drain = Mixer::new(rate, 1, 1).unwrap();
        let drain_id = drain
            .play_with_range(click_clip, 0, 1.0, false, Some(short))
            .unwrap();
        drain.set_voice_itd(drain_id, 1.0 / rate as f32).unwrap();
        let mut first = vec![[0.0; 2]; 2];
        drain.render(&mut first);
        assert_eq!(first[0], [0.0, click_frames[2][1]]);
        assert_eq!(drain.looping(drain_id), Some(false));
        drain.set_looping(drain_id, true).unwrap();
        assert_eq!(drain.looping(drain_id), Some(true));
        assert!((drain.voice_time(drain_id).unwrap() - 2.0 / rate as f32).abs() < 1e-9);
        let mut restarted = [[0.0; 2]; 1];
        drain.render(&mut restarted);
        assert_eq!(restarted[0][1], click_frames[2][1]);
        assert!(drain.voice_time(drain_id).is_some());
    }
    #[test]
    fn buses_capacity_foreign_handles_and_invalid_inputs() {
        let mut mixer = Mixer::new(48_000, 2, 2).unwrap();
        let pcm = clip(vec![[0.75; 2]; 2]);
        let id = mixer.play(pcm.clone(), 0, 1.0, false).unwrap();
        mixer.play(pcm.clone(), 1, 1.0, false).unwrap();
        assert_eq!(
            mixer.play(pcm.clone(), 0, 1.0, false),
            Err(AudioError::Capacity)
        );
        let mut other = Mixer::new(48_000, 1, 1).unwrap();
        assert_eq!(other.stop(id), Err(AudioError::InvalidVoice));
        assert_eq!(
            mixer.set_bus_gain(0, f32::NAN),
            Err(AudioError::InvalidGain)
        );
        mixer.set_bus_gain(1, 0.0).unwrap();
        let mut out = [[0.0; 2]; 3];
        mixer.render(&mut out);
        assert_eq!(out, [[0.75; 2], [0.75; 2], [0.0; 2]]);
        mixer.play(pcm.clone(), 0, 1.0, false).unwrap();
        mixer.play(pcm, 1, 1.0, false).unwrap();
        mixer.set_bus_gain(1, 1.0).unwrap();
        mixer.render(&mut out);
        assert_eq!(out[0], [1.0; 2]);
        assert!(Clip::new(0, vec![[0.0; 2]]).is_err());
        assert!(Clip::new(48_000, vec![[f32::INFINITY; 2]]).is_err());
        let itd_right = woodworth_itd_seconds(std::f32::consts::FRAC_PI_2, 0.0875, 343.0);
        let itd_left = woodworth_itd_seconds(-std::f32::consts::FRAC_PI_2, 0.0875, 343.0);
        assert!(itd_right > 0.0006 && (itd_right + itd_left).abs() < 1e-7);
    }

    #[test]
    fn authored_filters_attenuate_shape_distort_and_bypass_is_bit_identical() {
        let low = sine_clip(300.0, 9_600);
        let high = sine_clip(6_000.0, 9_600);
        let render = |clip: Clip, settings: AudioFilterSettings| {
            let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
            let id = mixer.play(clip, 0, 1.0, true).unwrap();
            mixer.set_voice_filters(id, settings).unwrap();
            let mut out = vec![[0.0; 2]; 9_600];
            mixer.render(&mut out);
            out
        };
        let low_pass = AudioFilterSettings {
            low_pass: Some(LowPassFilterSettings {
                cutoff_hz: 500.0,
                resonance: 1.0,
            }),
            ..AudioFilterSettings::default()
        };
        let low_wet = render(low.clone(), low_pass);
        let high_wet = render(high.clone(), low_pass);
        let low_dry = render(low.clone(), AudioFilterSettings::default());
        let high_dry = render(high.clone(), AudioFilterSettings::default());
        assert!(channel_rms(&high_wet, 0, 1_000) < channel_rms(&high_dry, 0, 1_000) * 0.2);
        assert!(channel_rms(&low_wet, 0, 1_000) > channel_rms(&low_dry, 0, 1_000) * 0.7);

        let high_pass = AudioFilterSettings {
            high_pass: Some(HighPassFilterSettings {
                cutoff_hz: 2_000.0,
                resonance: 1.0,
            }),
            ..AudioFilterSettings::default()
        };
        let low_hp = render(low.clone(), high_pass);
        let high_hp = render(high.clone(), high_pass);
        assert!(channel_rms(&low_hp, 0, 1_000) < channel_rms(&low_dry, 0, 1_000) * 0.2);
        assert!(channel_rms(&high_hp, 0, 1_000) > channel_rms(&high_dry, 0, 1_000) * 0.7);

        let wet = render(
            sine_clip(1_000.0, 4_096),
            AudioFilterSettings {
                distortion: Some(DistortionFilterSettings {
                    distortion_level: 1.0,
                }),
                ..AudioFilterSettings::default()
            },
        );
        assert!(
            wet.iter()
                .flatten()
                .all(|value| value.is_finite() && value.abs() <= 1.0)
        );
        let energy = |samples: &[[f32; 2]], frequency: f32| {
            let mut re = 0.0_f64;
            let mut im = 0.0_f64;
            for (i, frame) in samples.iter().enumerate() {
                let angle = std::f64::consts::TAU * f64::from(frequency) * i as f64 / 48_000.0;
                re += f64::from(frame[0]) * angle.cos();
                im -= f64::from(frame[0]) * angle.sin();
            }
            (re * re + im * im).sqrt()
        };
        let third = energy(&wet, 3_000.0);
        let dry_input = render(sine_clip(1_000.0, 4_096), AudioFilterSettings::default());
        assert!(third > energy(&dry_input, 3_000.0) * 100.0 + 1.0);

        // Distortion level 0, and an explicitly empty chain, are exact bypasses.
        let zero = render(
            sine_clip(1_000.0, 4_096),
            AudioFilterSettings {
                distortion: Some(DistortionFilterSettings {
                    distortion_level: 0.0,
                }),
                ..AudioFilterSettings::default()
            },
        );
        assert_eq!(
            zero.iter()
                .flatten()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>(),
            dry_input
                .iter()
                .flatten()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers exact echo timing/tail, pause/seek, speed and range interaction"
    )]
    fn echo_tail_drains_exactly_pauses_seeks_and_respects_speed_and_range() {
        let rate = 48_000;
        let mut frames = vec![[0.0; 2]; 480];
        frames[0] = [0.5, 0.25];
        let clip = Clip::new(rate, frames).unwrap();
        let echo = EchoFilterSettings {
            delay_ms: 10.0,
            decay_ratio: 0.5,
            wet_mix: 1.0,
            dry_mix: 1.0,
        };
        let settings = AudioFilterSettings {
            echo: Some(echo),
            ..AudioFilterSettings::default()
        };
        let tail = settings.tail_frames(rate);
        assert_eq!(tail, 480 * 11);
        let total = 480 + tail;

        let mut mixer = Mixer::new(rate, 1, 1).unwrap();
        let id = mixer.play(clip.clone(), 0, 1.0, false).unwrap();
        mixer.set_voice_filters(id, settings).unwrap();
        assert_eq!(mixer.voice_filters(id), Some(settings));
        let mut out = vec![[0.0; 2]; total];
        mixer.render(&mut out);
        assert!(
            out.iter()
                .flatten()
                .all(|value| value.is_finite() && value.abs() <= 1.0)
        );
        assert_eq!(out[0], [0.5, 0.25]);
        assert!(out[1..480].iter().all(|frame| *frame == [0.0; 2]));
        assert!((out[480][0] - 0.5).abs() < 1e-6, "{:?}", out[480]);
        assert!((out[960][0] - 0.25).abs() < 1e-6, "{:?}", out[960]);
        assert!((out[1_440][0] - 0.125).abs() < 1e-6, "{:?}", out[1_440]);
        // Voice was alive through the echo tail (not released at clip end) and
        // released after exactly clip length + bounded tail.
        assert_eq!(mixer.voice_time(id), None);
        assert_eq!(mixer.voice_filters(id), None);

        let mut alive = Mixer::new(rate, 1, 1).unwrap();
        let alive_id = alive.play(clip.clone(), 0, 1.0, false).unwrap();
        alive.set_voice_filters(alive_id, settings).unwrap();
        let mut probe = vec![[0.0; 2]; total - 1];
        alive.render(&mut probe);
        assert!(alive.voice_time(alive_id).is_some());
        let mut last = [[0.0; 2]; 1];
        alive.render(&mut last);
        assert_eq!(alive.voice_time(alive_id), None);

        // A dry-only echo has no tail and releases at the clip end.
        let dry_only = AudioFilterSettings {
            echo: Some(EchoFilterSettings {
                wet_mix: 0.0,
                ..echo
            }),
            ..AudioFilterSettings::default()
        };
        assert_eq!(dry_only.tail_frames(rate), 0);
        let mut dry = Mixer::new(rate, 1, 1).unwrap();
        let dry_id = dry.play(clip.clone(), 0, 1.0, false).unwrap();
        dry.set_voice_filters(dry_id, dry_only).unwrap();
        let mut dry_out = vec![[0.0; 2]; 480];
        dry.render(&mut dry_out);
        assert_eq!(dry.voice_time(dry_id), None);

        // Pause freezes the filter state; unpausing continues bit-identically.
        for pause_after in [100_usize, 700] {
            let mut free = Mixer::new(rate, 1, 1).unwrap();
            let free_id = free.play(clip.clone(), 0, 1.0, false).unwrap();
            free.set_voice_filters(free_id, settings).unwrap();
            let mut paused = Mixer::new(rate, 1, 1).unwrap();
            let paused_id = paused.play(clip.clone(), 0, 1.0, false).unwrap();
            paused.set_voice_filters(paused_id, settings).unwrap();
            let mut a = vec![[0.0; 2]; pause_after];
            let mut b = a.clone();
            free.render(&mut a);
            paused.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            paused.pause(paused_id, true).unwrap();
            let mut frozen = [[0.0; 2]; 333];
            paused.render(&mut frozen);
            assert_eq!(frozen, [[0.0; 2]; 333]);
            paused.pause(paused_id, false).unwrap();
            let mut a = vec![[0.0; 2]; 1_000];
            let mut b = a.clone();
            free.render(&mut a);
            paused.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "pause at {pause_after}"
            );
        }

        // Seek resets the echo buffer and restarts playback from the target.
        let mut seek = Mixer::new(rate, 1, 1).unwrap();
        let seek_id = seek.play(clip.clone(), 0, 1.0, false).unwrap();
        seek.set_voice_filters(seek_id, settings).unwrap();
        let mut pre = vec![[0.0; 2]; 700];
        seek.render(&mut pre);
        assert_eq!(seek.seek_seconds(seek_id, 0.0).unwrap(), 0.0);
        let mut after = vec![[0.0; 2]; 481];
        seek.render(&mut after);
        assert_eq!(after[0], [0.5, 0.25]);
        // 480 frames after the seek the *new* impulse's echo arrives; the old
        // echo history is gone.
        assert!((after[480][0] - 0.5).abs() < 1e-6);

        // Speed changes only source resampling; echo delay stays in output frames.
        let mut fast_frames = vec![[0.0; 2]; 960];
        fast_frames[0] = [0.5, 0.5];
        let fast_clip = Clip::new(rate, fast_frames).unwrap();
        let mut fast = Mixer::new(rate, 1, 1).unwrap();
        let fast_id = fast.play(fast_clip, 0, 1.0, false).unwrap();
        fast.set_speed(fast_id, 2.0).unwrap();
        fast.set_voice_filters(fast_id, settings).unwrap();
        let mut fast_out = vec![[0.0; 2]; 481];
        fast.render(&mut fast_out);
        assert!((fast_out[480][0] - 0.5).abs() < 1e-6);

        // Range end drains the same bounded echo tail; enabling looping during
        // the drain restarts at the range start and retains filter history.
        let range = VoiceRange {
            start_seconds: 0.0,
            end_seconds: 480.0 / rate as f32,
        };
        let mut ranged = Mixer::new(rate, 1, 1).unwrap();
        let ranged_id = ranged
            .play_with_range(clip.clone(), 0, 1.0, false, Some(range))
            .unwrap();
        ranged.set_voice_filters(ranged_id, settings).unwrap();
        let mut range_out = vec![[0.0; 2]; 490];
        ranged.render(&mut range_out);
        assert!((range_out[480][0] - 0.5).abs() < 1e-6, "range echo tail");
        assert!(ranged.voice_time(ranged_id).is_some());
        ranged.set_looping(ranged_id, true).unwrap();
        assert_eq!(ranged.voice_time(ranged_id).unwrap(), range.start_seconds);
        let mut replayed = [[0.0; 2]; 1];
        ranged.render(&mut replayed);
        assert_eq!(replayed[0], [0.5, 0.25]);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers bounded chorus tail drain plus invalid filter settings and delay-line limits"
    )]
    fn chorus_tail_is_bounded_drains_and_validation_rejects_bad_requests() {
        let rate = 48_000;
        let mut frames = vec![[0.0; 2]; 480];
        frames[0] = [0.5, 0.25];
        let clip = Clip::new(rate, frames).unwrap();
        let chorus = ChorusFilterSettings {
            delay_ms: 20.0,
            rate_hz: 4.0,
            depth: 0.5,
            wet_mix: 1.0,
            dry_mix: 1.0,
            spread_degrees: 90.0,
        };
        let settings = AudioFilterSettings {
            chorus: Some(chorus),
            ..AudioFilterSettings::default()
        };
        let tail = settings.tail_frames(rate);
        // base 960 frames, max delay 960 * 1.25 = 1200, + 2 interpolation frames
        assert_eq!(tail, 1_202);
        let mut mixer = Mixer::new(rate, 1, 1).unwrap();
        let id = mixer.play(clip.clone(), 0, 1.0, false).unwrap();
        mixer.set_voice_filters(id, settings).unwrap();
        let mut out = vec![[0.0; 2]; 480 + tail];
        mixer.render(&mut out);
        assert!(
            out.iter()
                .flatten()
                .all(|value| value.is_finite() && value.abs() <= 1.0)
        );
        assert!(out[480..].iter().any(|frame| *frame != [0.0; 2]));
        assert_eq!(
            mixer.voice_time(id),
            None,
            "voice released after chorus tail"
        );

        // Legacy one-shot without filters still releases exactly at clip end.
        let mut legacy = Mixer::new(rate, 1, 1).unwrap();
        let legacy_id = legacy.play(clip.clone(), 0, 1.0, false).unwrap();
        let mut legacy_out = vec![[0.0; 2]; 480];
        legacy.render(&mut legacy_out);
        assert_eq!(legacy.voice_time(legacy_id), None);

        // Validation: invalid fields, rate-dependent delay bounds and unknown voices.
        let mut guarded = Mixer::new(rate, 1, 1).unwrap();
        let guarded_id = guarded.play(clip.clone(), 0, 1.0, false).unwrap();
        for invalid in [
            AudioFilterSettings {
                low_pass: Some(LowPassFilterSettings {
                    cutoff_hz: 0.0,
                    resonance: 1.0,
                }),
                ..AudioFilterSettings::default()
            },
            AudioFilterSettings {
                distortion: Some(DistortionFilterSettings {
                    distortion_level: 1.5,
                }),
                ..AudioFilterSettings::default()
            },
            AudioFilterSettings {
                chorus: Some(ChorusFilterSettings {
                    depth: f32::NAN,
                    ..chorus
                }),
                ..AudioFilterSettings::default()
            },
            settings,
        ] {
            let before = guarded.voice_filters(guarded_id);
            // The final valid one is rejected only on a rate whose delay line
            // exceeds the bounded allocation.
            let result = guarded.set_voice_filters(guarded_id, invalid);
            if invalid == settings {
                assert!(result.is_ok());
            } else {
                assert_eq!(result, Err(AudioError::InvalidFormat));
                assert_eq!(guarded.voice_filters(guarded_id), before);
            }
        }
        let mut small = Mixer::new(1_000, 1, 1).unwrap();
        let small_id = small
            .play(Clip::new(1_000, vec![[0.0; 2]]).unwrap(), 0, 1.0, false)
            .unwrap();
        let too_long = AudioFilterSettings {
            echo: Some(EchoFilterSettings {
                delay_ms: 1000.0,
                ..EchoFilterSettings::default()
            }),
            ..AudioFilterSettings::default()
        };
        // 1 s at 1 kHz is only 1000 samples: valid. A 2 MHz mixer rate would
        // need two million samples, over the 1<<20 sample allocation bound.
        assert!(small.set_voice_filters(small_id, too_long).is_ok());
        let high_rate = 2_000_000;
        let mut tiny = Mixer::new(high_rate, 1, 1).unwrap();
        let tiny_id = tiny
            .play(Clip::new(high_rate, vec![[0.0; 2]]).unwrap(), 0, 1.0, false)
            .unwrap();
        assert_eq!(
            tiny.set_voice_filters(tiny_id, too_long),
            Err(AudioError::InvalidFormat)
        );
        assert_eq!(
            guarded.set_voice_filters(
                VoiceId {
                    owner: u64::MAX,
                    serial: 1
                },
                settings
            ),
            Err(AudioError::InvalidVoice)
        );
        assert_eq!(
            guarded.voice_filters(VoiceId {
                owner: u64::MAX,
                serial: 1
            }),
            None
        );
    }

    #[test]
    fn echo_tail_caps_at_four_seconds_at_small_rate_and_itd_extends_drain() {
        let rate = 1_000;
        let clip = Clip::new(rate, vec![[0.5, 0.5]]).unwrap();
        let settings = AudioFilterSettings {
            echo: Some(EchoFilterSettings {
                delay_ms: 1000.0,
                decay_ratio: 0.99,
                wet_mix: 1.0,
                dry_mix: 1.0,
            }),
            ..AudioFilterSettings::default()
        };
        assert_eq!(settings.tail_frames(rate), 4_000);
        let mut mixer = Mixer::new(rate, 1, 1).unwrap();
        let id = mixer.play(clip.clone(), 0, 1.0, false).unwrap();
        mixer.set_voice_filters(id, settings).unwrap();
        let mut out = vec![[0.0; 2]; 1 + 4_000];
        mixer.render(&mut out);
        assert!(out.iter().flatten().all(|value| value.is_finite()));
        assert_eq!(mixer.voice_time(id), None);
        // The echo truncation is documented: the last emitted sample is at
        // exactly the bounded 4 s tail (no unbounded growth).
        assert!(out[4_000][0] != 0.0);

        // Active ITD adds its ceil(d) flush after the filter tail.
        let itd = 1.0 / rate as f32; // one-sample ITD
        let mut spatial = Mixer::new(rate, 1, 1).unwrap();
        let spatial_id = spatial.play(clip, 0, 1.0, false).unwrap();
        spatial.set_voice_filters(spatial_id, settings).unwrap();
        spatial.set_voice_itd(spatial_id, itd).unwrap();
        let mut spatial_out = vec![[0.0; 2]; 1 + 4_000 + 1];
        spatial.render(&mut spatial_out);
        assert!(spatial_out.iter().flatten().all(|value| value.is_finite()));
        assert_eq!(spatial.voice_time(spatial_id), None);
    }

    #[test]
    fn authored_filter_tail_lifecycle_edges_zero_itd_retune_and_release() {
        let rate = 48_000;
        let mut frames = vec![[0.0; 2]; 480];
        frames[0] = [0.5, 0.5];
        let clip = Clip::new(rate, frames).unwrap();
        let settings = AudioFilterSettings {
            echo: Some(EchoFilterSettings {
                delay_ms: 10.0,
                decay_ratio: 0.5,
                wet_mix: 1.0,
                dry_mix: 1.0,
            }),
            ..AudioFilterSettings::default()
        };
        // Echo + ITD drain: clearing ITD keeps the echo tail draining instead
        // of releasing the voice, and the tail still finishes and releases.
        let mut mixer = Mixer::new(rate, 1, 1).unwrap();
        let id = mixer.play(clip.clone(), 0, 1.0, false).unwrap();
        mixer.set_voice_filters(id, settings).unwrap();
        mixer.set_voice_itd(id, 0.001).unwrap();
        let mut out = vec![[0.0; 2]; 500];
        mixer.render(&mut out);
        assert!(mixer.voice_time(id).is_some());
        mixer.set_voice_itd(id, 0.0).unwrap();
        assert!(
            mixer.voice_time(id).is_some(),
            "filter tail survives ITD clearing"
        );
        let mut rest = vec![[0.0; 2]; 6_000];
        mixer.render(&mut rest);
        assert_eq!(mixer.voice_time(id), None);

        // A legacy ITD-only drain still releases immediately when ITD is zeroed.
        let mut legacy = Mixer::new(rate, 1, 1).unwrap();
        let legacy_id = legacy.play(clip.clone(), 0, 1.0, false).unwrap();
        legacy.set_voice_itd(legacy_id, 0.001).unwrap();
        let mut legacy_out = vec![[0.0; 2]; 500];
        legacy.render(&mut legacy_out);
        assert!(legacy.voice_time(legacy_id).is_some());
        legacy.set_voice_itd(legacy_id, 0.0).unwrap();
        assert_eq!(legacy.voice_time(legacy_id), None);

        // Clearing the filter chain during its drain releases when no ITD flush
        // remains, and a delay change during drain re-arms the larger tail.
        let mut cleared = Mixer::new(rate, 1, 1).unwrap();
        let cleared_id = cleared.play(clip.clone(), 0, 1.0, false).unwrap();
        cleared.set_voice_filters(cleared_id, settings).unwrap();
        let mut prefix = vec![[0.0; 2]; 500];
        cleared.render(&mut prefix);
        assert!(cleared.voice_time(cleared_id).is_some());
        cleared
            .set_voice_filters(cleared_id, AudioFilterSettings::default())
            .unwrap();
        assert_eq!(cleared.voice_time(cleared_id), None);

        let retuned = AudioFilterSettings {
            echo: Some(EchoFilterSettings {
                delay_ms: 20.0,
                ..EchoFilterSettings::default()
            }),
            ..AudioFilterSettings::default()
        };
        let mut changed = Mixer::new(rate, 1, 1).unwrap();
        let changed_id = changed.play(clip.clone(), 0, 1.0, false).unwrap();
        changed.set_voice_filters(changed_id, settings).unwrap();
        let mut prefix = vec![[0.0; 2]; 500];
        changed.render(&mut prefix);
        changed.set_voice_filters(changed_id, retuned).unwrap();
        let mut old_tail = vec![[0.0; 2]; 5_300];
        changed.render(&mut old_tail);
        assert!(
            changed.voice_time(changed_id).is_some(),
            "retuned echo delay re-arms a larger tail"
        );
        let mut more = vec![[0.0; 2]; 6_000];
        changed.render(&mut more);
        assert_eq!(changed.voice_time(changed_id), None);
    }
}
