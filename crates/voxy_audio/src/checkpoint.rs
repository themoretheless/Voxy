//! Codec-neutral mixer state; hosts persist immutable clip revision keys separately.
//! Low-pass cutoff and biquad history travel with each voice, and optional post-mix
//! reverb settings plus delay-buffer/damping-filter history travel with the mixer,
//! per-voice signed ITD bits and canonical base64 per-ear delay-line history
//! (fractional taps interpolate over the same rings; shape/validation unchanged),
//! optional head-shadow strength/far-ear side/filter memory, optional pinna
//! cutoff/per-ear memory (legacy missing both restores the exact bypass) and an
//! optional bounded drain-tail counter travel with the voice, so restored audio
//! continues bit-identically until the next scene synchronize.
//! Optional playable sub-range frame bounds (`range_start_frame`,
//! `range_end_frame`) travel with the voice; legacy/normal voices without a
//! range carry `None` for both and restore as unrestricted full-clip voices.
//! The optional authored filter chain (`filters`) travels per voice as f32
//! parameter bits plus bounded base64 echo/chorus delay-line history, biquad
//! state and the chorus LFO phase. `filter_tail_frames` is the authored-filter
//! portion of `tail_frames` (echo/chorus drain after a non-looping voice ends).
//! Legacy wires without these fields restore the exact bypass path; corrupt
//! bounds, lengths, ring indices, nonfinite samples and inconsistent tails are
//! rejected before a mixer is returned.
//! The bounded drain counter covers the ITD delay taps (`ceil(d)`, extended to
//! `max(remaining, filter_tail + ceil(new d))` by retunes during drain) plus the
//! authored filter tail (`filter_tail_frames`); far-ear head-shadow and pinna
//! IIR residue are processed during those frames and truncated at release, so
//! checkpoints preserve them only while the voice remains alive.
use super::*;
use crate::voice_filters::{HEAD_SHADOW_STATE_LIMIT, PINNA_STATE_LIMIT};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GainCheckpoint {
    pub current: u64,
    pub target: u64,
    pub remaining: u32,
}
impl Gain {
    fn checkpoint(self) -> GainCheckpoint {
        GainCheckpoint {
            current: self.current.to_bits(),
            target: self.target.to_bits(),
            remaining: self.remaining,
        }
    }
}
impl GainCheckpoint {
    fn prepare(&self) -> Result<Gain, AudioError> {
        let current = f64::from_bits(self.current);
        let target = f64::from_bits(self.target);
        if !current.is_finite()
            || !target.is_finite()
            || !(0.0..=1.0).contains(&current)
            || !(0.0..=1.0).contains(&target)
            || (self.remaining == 0 && current.to_bits() != target.to_bits())
        {
            return Err(AudioError::InvalidGain);
        }
        Ok(Gain {
            current,
            target,
            remaining: self.remaining,
        })
    }
}
/// Conservative magnitude limit for serialized low-pass history.
///
/// For clips bounded to `[-1, 1]` and a valid 2nd-order Butterworth biquad, the
/// transposed direct-form-II state stays O(1); the worst-case l1 gain over the
/// valid cutoff range is about 1.43. A `1e6` ceiling leaves ample headroom for
/// legitimate histories while rejecting corrupted finite states (such as `1e308`)
/// that would overflow downstream arithmetic and emit NaN.
const MAX_LOWPASS_STATE: f64 = 1.0e6;
/// Serialized 2nd-order Butterworth low-pass cutoff and per-channel filter history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LowPassCheckpoint {
    /// Cutoff frequency encoded with `f32::to_bits`.
    pub cutoff_hz: u32,
    /// Per-channel transposed direct-form-II state encoded with `f64::to_bits`.
    /// `prepare` rejects nonfinite values and finite magnitudes above `1e6`.
    pub state: [[u64; 2]; 2],
}
impl LowPassCheckpoint {
    fn prepare(&self, rate: u32) -> Result<LowPass, AudioError> {
        let cutoff_hz = f32::from_bits(self.cutoff_hz);
        let coefficients = biquad_lowpass_butterworth_coeffs(cutoff_hz, rate as f32)
            .ok_or(AudioError::InvalidFormat)?;
        let mut state = [[0.0_f64; 2]; 2];
        for (channel, saved) in state.iter_mut().zip(self.state) {
            for (value, bits) in channel.iter_mut().zip(saved) {
                *value = f64::from_bits(bits);
                if !value.is_finite() || value.abs() > MAX_LOWPASS_STATE {
                    return Err(AudioError::InvalidFormat);
                }
            }
        }
        let mut lowpass = LowPass::new(cutoff_hz, coefficients);
        lowpass.state = state;
        Ok(lowpass)
    }
}
/// Serialized authored low-pass/high-pass biquad: cutoff/resonance f32 bits
/// and per-ear transposed direct-form-II state (`[z1, z2]`, f64 bits).
///
/// For the low-pass biquad, `cutoff_hz` is the authored base cutoff,
/// `custom_cutoff_curve` carries the optional uniform normalized-distance
/// multiplier anchors (empty for legacy), and `applied_cutoff_hz` carries the
/// runtime-resolved cutoff when a curve is active (`None` = use `cutoff_hz`).
/// High-pass checkpoints always leave the latter two empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterBiquadCheckpoint {
    /// Authored cutoff frequency encoded with `f32::to_bits`.
    pub cutoff_hz: u32,
    /// Resonance Q encoded with `f32::to_bits`.
    pub resonance: u32,
    /// Per-ear filter memory encoded with `f64::to_bits`; `prepare` rejects
    /// nonfinite values and finite magnitudes above `1e6`.
    pub state: [[u64; 2]; 2],
    /// Custom low-pass cutoff curve anchors encoded with `f32::to_bits`;
    /// empty for legacy/constant-cutoff wires and for high-pass.
    pub custom_cutoff_curve: Vec<u32>,
    /// Runtime-resolved effective low-pass cutoff encoded with `f32::to_bits`;
    /// `None` for empty-curve legacy wires (use `cutoff_hz`) and high-pass.
    pub applied_cutoff_hz: Option<u32>,
}
/// Serialized authored distortion settings (memoryless, so no DSP state).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DistortionFilterCheckpoint {
    /// Distortion level `[0, 1]` encoded with `f32::to_bits`.
    pub distortion_level: u32,
}
/// Serialized authored echo settings plus bounded base64 stereo delay-line
/// history (little-endian interleaved `[left, right]` f32 frames in ring order).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EchoFilterCheckpoint {
    /// Delay in milliseconds encoded with `f32::to_bits`.
    pub delay_ms: u32,
    /// Feedback decay ratio encoded with `f32::to_bits`.
    pub decay_ratio: u32,
    /// Wet gain encoded with `f32::to_bits`.
    pub wet_mix: u32,
    /// Dry gain encoded with `f32::to_bits`.
    pub dry_mix: u32,
    /// Next write position; must be inside the delay-line frame count derived
    /// from `delay_ms` and the mixer rate.
    pub index: usize,
    /// Canonical base64 of exactly `delay_frames * 2` little-endian f32 samples
    /// in ring order; `prepare` rejects wrong lengths, nonfinite values and
    /// magnitudes above `1e6`.
    pub state: String,
}
/// Serialized authored chorus settings plus bounded base64 stereo delay-line
/// history and the shared LFO phase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChorusFilterCheckpoint {
    /// Base delay in milliseconds encoded with `f32::to_bits`.
    pub delay_ms: u32,
    /// LFO rate in Hz encoded with `f32::to_bits`.
    pub rate_hz: u32,
    /// Normalized depth encoded with `f32::to_bits`.
    pub depth: u32,
    /// Wet gain encoded with `f32::to_bits`.
    pub wet_mix: u32,
    /// Dry gain encoded with `f32::to_bits`.
    pub dry_mix: u32,
    /// Stereo LFO spread in degrees encoded with `f32::to_bits`.
    pub spread_degrees: u32,
    /// Feedback amount encoded with `f32::to_bits`; legacy wires without it
    /// restore `0.0` (the exact legacy no-feedback path).
    pub feedback: u32,
    /// Second chorus voice wet gain encoded with `f32::to_bits`; legacy wires
    /// without it restore `0.0`.
    pub wet_mix_2: u32,
    /// Third chorus voice wet gain encoded with `f32::to_bits`; legacy wires
    /// without it restore `0.0`.
    pub wet_mix_3: u32,
    /// LFO phase in turns (`[0, 1)`) encoded with `f64::to_bits`.
    pub phase: u64,
    /// Newest written frame index inside the derived delay-line length.
    pub index: usize,
    /// Canonical base64 of exactly `delay_frames * 2` little-endian f32 samples
    /// in ring order; `prepare` rejects wrong lengths, nonfinite values and
    /// magnitudes above `1e6`.
    pub state: String,
}
/// Serialized per-voice Unity-style reverb filter: all f32 parameter bits plus
/// one canonical base64 state blob (rotated pre-delay ring, per-ear comb and
/// all-pass delay buffers and the eight low-band feedback memories).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReverbFilterCheckpoint {
    /// `dry_level` `[0, 1]` encoded with `f32::to_bits`.
    pub dry_level: u32,
    /// `room` `[0, 1]` encoded with `f32::to_bits`.
    pub room: u32,
    /// `room_hf` `[0, 1]` encoded with `f32::to_bits`.
    pub room_hf: u32,
    /// `decay_time` seconds `[0.1, 20]` encoded with `f32::to_bits`.
    pub decay_time: u32,
    /// `decay_hf_ratio` `[0.1, 2]` encoded with `f32::to_bits`.
    pub decay_hf_ratio: u32,
    /// `reflections_level` `[0, 1]` encoded with `f32::to_bits`.
    pub reflections_level: u32,
    /// `reflections_delay` seconds `[0, 0.5]` encoded with `f32::to_bits`.
    pub reflections_delay: u32,
    /// `reverb_level` `[0, 1]` encoded with `f32::to_bits`.
    pub reverb_level: u32,
    /// `reverb_delay` seconds `[0, 0.5]` encoded with `f32::to_bits`.
    pub reverb_delay: u32,
    /// `diffusion` `[0, 1]` encoded with `f32::to_bits`.
    pub diffusion: u32,
    /// `density` `[0, 100]` encoded with `f32::to_bits`.
    pub density: u32,
    /// `hf_reference` Hz `[1000, 20000]` encoded with `f32::to_bits`.
    pub hf_reference: u32,
    /// `lf_reference` Hz `[20, 1000]` encoded with `f32::to_bits`.
    pub lf_reference: u32,
    /// Canonical base64 state whose byte length is derived from the settings
    /// and mixer rate: rotated pre-delay ring, per-ear comb/all-pass buffers as
    /// little-endian f32 samples, then the eight low-band feedback memories as
    /// little-endian f64 bits. `prepare` rejects wrong lengths, nonfinite or
    /// oversized samples and any invalid parameter bit pattern.
    pub state: String,
}
/// Optional per-voice authored filter chain checkpoint. Every field `None`
/// (and a legacy wire without the chain) restores the exact bypass path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceFilterCheckpoint {
    /// Authored low-pass biquad, params and state.
    pub low_pass: Option<FilterBiquadCheckpoint>,
    /// Authored high-pass biquad, params and state.
    pub high_pass: Option<FilterBiquadCheckpoint>,
    /// Distortion setting.
    pub distortion: Option<DistortionFilterCheckpoint>,
    /// Echo params and delay-line history.
    pub echo: Option<EchoFilterCheckpoint>,
    /// Chorus params, phase and delay-line history.
    pub chorus: Option<ChorusFilterCheckpoint>,
    /// Per-voice reverb filter params and delay/filter state; absent on legacy
    /// wires and when no reverb filter is configured.
    pub reverb_filter: Option<ReverbFilterCheckpoint>,
}
/// Serialized mixer reverb settings plus bounded base64 delay/pre-delay and
/// HF-damping filter history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReverbCheckpoint {
    /// RT60 in seconds encoded with `f32::to_bits`.
    pub rt60_seconds: u32,
    /// Wet mix encoded with `f32::to_bits`.
    pub wet: u32,
    /// HF damping `[0, 1]` encoded with `f32::to_bits`; legacy wires without
    /// this field restore `0.0` (undamped).
    pub damping: u32,
    /// Wet pre-delay `[0, 0.25]` seconds encoded with `f32::to_bits`; legacy
    /// wires without this field restore `0.0` (exact legacy wet onset).
    pub pre_delay: u32,
    /// Canonical base64 of little-endian f32 delay-buffer samples rotated so the
    /// current read index is zero, followed by per-channel pre-delay rings when
    /// `pre_delay > 0`, then per-comb one-pole filter memories when damping is
    /// nonzero. Legacy delay-only and damping-extended states restore with
    /// `pre_delay == 0`. Empty for a `wet == 0.0` bypass.
    pub state: String,
}
impl ReverbCheckpoint {
    fn prepare(&self, rate: u32) -> Result<Reverb, AudioError> {
        let settings = ReverbSettings {
            rt60_seconds: f32::from_bits(self.rt60_seconds),
            wet: f32::from_bits(self.wet),
            damping: f32::from_bits(self.damping),
            pre_delay: f32::from_bits(self.pre_delay),
        };
        let mut reverb = Reverb::new(settings, rate)?;
        reverb.restore_state(&self.state)?;
        Ok(reverb)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceCheckpoint {
    pub serial: u64,
    pub clip: String,
    pub cursor: usize,
    pub fraction: u32,
    pub speed: u32,
    /// Per-voice post-mix reverb send `[0, 1]` encoded with `f32::to_bits`;
    /// legacy wires without it restore `1.0` (full send).
    pub reverb_send: u32,
    /// Per-voice signed ITD seconds encoded with `f32::to_bits`; legacy wires
    /// without it restore `0.0` (exact legacy bypass).
    pub itd: u32,
    /// Canonical base64 per-ear ITD delay-line history (oldest-to-newest, left
    /// then right) when `itd != 0.0`; `None` when `itd == 0.0` and on legacy
    /// wires. The byte length is fixed by the mixer rate.
    pub itd_delay: Option<String>,
    /// Remaining zero-input drain frames for a non-looping voice whose clip
    /// ended with an active ITD tail; `0` for active/looping voices and legacy
    /// wires. Nonzero requires nonzero ITD delay memory and `cursor == clip
    /// length`, `looping == false`; the value is bounded by `ceil(d)` up to the
    /// ring's max delay, extended to `max(remaining, ceil(new d))` when ITD is
    /// retuned mid-drain. The count covers ITD delay taps only: the far-ear
    /// head-shadow one-pole is processed during these frames, but any residual
    /// IIR state at the end of the tail is truncated when the voice releases
    /// (looping voices retain filter memory indefinitely).
    pub tail_frames: u32,
    /// Portion of `tail_frames` during which the authored filter chain (plus
    /// the spatial low-pass) still drains its echo/chorus tail. `0` for legacy
    /// ITD-only drains and active voices; bounded by the derived filter tail
    /// for the saved settings at the mixer rate and requires an ended
    /// non-looping voice (`cursor == clip end`, `tail_frames >= this value`).
    pub filter_tail_frames: u32,
    /// Head-shadow strength `[0, 1]` encoded with `f32::to_bits`; legacy wires
    /// without it restore `0.0` (exact bypass).
    pub head_shadow: u32,
    /// Far-ear side code (`1` = left, `2` = right) when strength > 0 and ITD is
    /// nonzero; `None` for bypass/pending strength and legacy wires.
    pub head_shadow_side: Option<u8>,
    /// Far-ear one-pole filter memory (`y[n-1]`) encoded with `f64::to_bits`;
    /// `None` when no filter is active and on legacy wires. `prepare` rejects
    /// nonfinite values and magnitudes above `1e6`.
    pub head_shadow_state: Option<u64>,
    /// Front/back + elevation pinna low-pass cutoff bits; `None` is the exact
    /// level-front/center/legacy bypass. `prepare` accepts only finite cutoffs
    /// in `(0, 20 kHz]` paired with per-ear memory.
    pub pinna_cutoff_hz: Option<u32>,
    /// Per-ear pinna one-pole memory (`y[n-1]`, left then right) encoded with
    /// `f64::to_bits`; `Some` iff `pinna_cutoff_hz` is `Some`, bounded by `1e6`.
    pub pinna_state: Option<[u64; 2]>,
    /// Front/back spectral notch mix depth bits in `(0, 1]`; `None` is the
    /// exact level-front/legacy bypass. Requires `pinna_cutoff_hz`; `Some(0)` is
    /// accepted as an explicit bypass for extended wires.
    pub pinna_notch_depth: Option<u32>,
    /// Per-ear notch biquad state `[z1, z2]` (left then right) as `f64` bits;
    /// present iff depth is nonzero and bounded by `1e6`. Legacy wires missing
    /// notch fields restore the cutoff-only path bit-exactly.
    pub pinna_notch_state: Option<[u64; 4]>,
    pub bus: usize,
    pub gain: GainCheckpoint,
    pub channels: [GainCheckpoint; 2],
    pub looping: bool,
    pub paused: bool,
    pub lowpass: Option<LowPassCheckpoint>,
    /// Optional authored filter chain (settings + delay-line/biquad state).
    /// `None` is the exact legacy bypass; old wires without it restore no
    /// authored filters.
    pub filters: Option<VoiceFilterCheckpoint>,
    /// Optional per-ear FIR HRTF taps encoded with `f32::to_bits`. Both tap
    /// vectors are present together with `hrtf_state` (1..=32 finite taps per
    /// ear, `|tap| <= 8.0`); all three are `None` for the exact legacy bypass.
    pub hrtf_left_taps: Option<Vec<u32>>,
    /// Right-ear HRTF taps; see `hrtf_left_taps`.
    pub hrtf_right_taps: Option<Vec<u32>>,
    /// Canonical base64 of the oldest-to-newest mono input history (exactly
    /// `max(left taps, right taps)` little-endian `f32` samples); present iff
    /// the tap vectors are present.
    pub hrtf_state: Option<String>,
    /// First playable frame of an optional sub-range; `None` (with
    /// `range_end_frame == None`) is unrestricted full-clip playback and the
    /// legacy wire shape. Both fields must be present together with
    /// `start < end <= clip length`; a ranged one-shot drains its ITD tail at
    /// `cursor == range_end_frame`, and active cursors stay in
    /// `range_start_frame..range_end_frame`.
    pub range_start_frame: Option<usize>,
    /// Exclusive end frame of an optional sub-range; see `range_start_frame`.
    pub range_end_frame: Option<usize>,
}
/// Validates a voice's cursor/tail-frame invariant plus ITD range and delay
/// memory, returning `(itd, delay, tail_remaining)` for voice restoration. The
/// `tail_frames` counter covers the ITD delay ceiling (`ceil(d)`) plus the
/// bounded authored echo/chorus filter tail (`filter_tail_frames`); head-shadow
/// and pinna IIR residue are not part of it and are truncated at release.
#[expect(
    clippy::too_many_arguments,
    reason = "validates cursor/tail geometry plus ITD settings and delay memory in one pass"
)]
fn prepare_voice_itd(
    rate: u32,
    cursor: usize,
    clip_len: usize,
    play_start: usize,
    play_end: usize,
    looping: bool,
    saved: &VoiceCheckpoint,
    filter_tail_limit: usize,
    hrtf_tail_limit: usize,
) -> Result<(f32, Option<ItdDelay>, usize), AudioError> {
    let tail_frames = saved.tail_frames;
    if play_start >= play_end
        || play_end > clip_len
        || cursor < play_start
        || cursor > play_end
        || (cursor == play_end && tail_frames == 0)
        || tail_frames as usize
            > itd_max_delay_samples(rate)
                .saturating_add(filter_tail_limit)
                .saturating_add(hrtf_tail_limit)
        || (tail_frames > 0 && (cursor != play_end || looping))
        || saved.filter_tail_frames > tail_frames
    {
        return Err(AudioError::InvalidFormat);
    }
    let itd = f32::from_bits(saved.itd);
    if !itd.is_finite() || itd.abs() > MAX_INTERAURAL_DELAY_SECONDS {
        return Err(AudioError::InvalidFormat);
    }
    let itd = if itd == 0.0 { 0.0 } else { itd };
    let itd_delay = if itd == 0.0 {
        if saved
            .itd_delay
            .as_deref()
            .is_some_and(|state| !state.is_empty())
        {
            return Err(AudioError::InvalidFormat);
        }
        None
    } else {
        let state = saved
            .itd_delay
            .as_deref()
            .filter(|state| !state.is_empty())
            .ok_or(AudioError::InvalidFormat)?;
        Some(ItdDelay::prepare(rate, itd, state)?)
    };
    if tail_frames > 0
        && itd_delay.is_none()
        && saved.filter_tail_frames == 0
        && hrtf_tail_limit == 0
    {
        return Err(AudioError::InvalidFormat);
    }
    Ok((itd, itd_delay, tail_frames as usize))
}
/// Validates and rebuilds the optional per-voice FIR HRTF convolver. All three
/// fields are present together (1..=32 finite `|tap| <= 8` taps per ear plus a
/// canonical oldest-to-newest mono history of exactly `max(taps)` samples) or
/// all absent for the exact legacy bypass.
fn prepare_voice_hrtf(saved: &VoiceCheckpoint) -> Result<Option<HrtfConvolver>, AudioError> {
    let (Some(left_bits), Some(right_bits), Some(state)) = (
        &saved.hrtf_left_taps,
        &saved.hrtf_right_taps,
        &saved.hrtf_state,
    ) else {
        return if saved.hrtf_left_taps.is_none()
            && saved.hrtf_right_taps.is_none()
            && saved.hrtf_state.is_none()
        {
            Ok(None)
        } else {
            Err(AudioError::InvalidFormat)
        };
    };
    let decode = |bits: &[u32]| -> Result<Vec<f32>, AudioError> {
        bits.iter()
            .map(|bits| {
                let tap = f32::from_bits(*bits);
                if tap.is_finite() && tap.abs() <= AUDIO_HRTF_TAP_LIMIT {
                    Ok(tap)
                } else {
                    Err(AudioError::InvalidFormat)
                }
            })
            .collect()
    };
    Ok(Some(HrtfConvolver::restore(
        decode(left_bits)?,
        decode(right_bits)?,
        state,
    )?))
}
/// Validates the authored-filter part of the drain counter: nonzero only for
/// an ended non-looping voice with an actual echo/chorus tail in its saved
/// filter chain, never larger than `tail_frames` or the derived filter tail for
/// the saved settings.
fn prepare_voice_filter_tail(
    rate: u32,
    saved: &VoiceCheckpoint,
    filters: Option<&FilterChain>,
    cursor: usize,
    play_end: usize,
    looping: bool,
) -> Result<usize, AudioError> {
    let frames = saved.filter_tail_frames;
    if frames == 0 {
        return Ok(0);
    }
    if cursor != play_end
        || looping
        || frames > saved.tail_frames
        || frames as usize > AUDIO_FILTER_MAX_TAIL_FRAMES
    {
        return Err(AudioError::InvalidFormat);
    }
    let Some(filters) = filters else {
        return Err(AudioError::InvalidFormat);
    };
    if frames as usize > filters.settings.tail_frames(rate) {
        return Err(AudioError::InvalidFormat);
    }
    Ok(frames as usize)
}
/// Validates head-shadow strength, far-ear side and filter memory against the
/// saved ITD sign. Strength 0 is the exact legacy bypass; a nonzero strength
/// with zero ITD is a pending value without a far ear/filter; otherwise the
/// side must be the far ear opposite the ITD sign and memory must be finite and
/// bounded.
fn prepare_voice_head_shadow(
    rate: u32,
    itd: f32,
    saved: &VoiceCheckpoint,
) -> Result<(f32, Option<HeadShadowFilter>), AudioError> {
    let strength = f32::from_bits(saved.head_shadow);
    if !strength.is_finite() || !(0.0..=MAX_HEAD_SHADOW_STRENGTH).contains(&strength) {
        return Err(AudioError::InvalidFormat);
    }
    let strength = if strength == 0.0 { 0.0 } else { strength };
    let expected_side = if itd > 0.0 {
        Some(HEAD_SHADOW_FAR_LEFT)
    } else if itd < 0.0 {
        Some(HEAD_SHADOW_FAR_RIGHT)
    } else {
        None
    };
    if strength == 0.0 {
        if saved.head_shadow_side.is_some() || saved.head_shadow_state.is_some() {
            return Err(AudioError::InvalidFormat);
        }
        return Ok((0.0, None));
    }
    let Some(expected) = expected_side else {
        // Strength set before any ITD: no far ear/filter; retained as pending.
        if saved.head_shadow_side.is_some() || saved.head_shadow_state.is_some() {
            return Err(AudioError::InvalidFormat);
        }
        return Ok((strength, None));
    };
    if saved.head_shadow_side != Some(expected) {
        return Err(AudioError::InvalidFormat);
    }
    let bits = saved.head_shadow_state.ok_or(AudioError::InvalidFormat)?;
    let memory = f64::from_bits(bits);
    if !memory.is_finite() || memory.abs() > HEAD_SHADOW_STATE_LIMIT {
        return Err(AudioError::InvalidFormat);
    }
    Ok((
        strength,
        Some(HeadShadowFilter::new(rate, strength, expected, memory)),
    ))
}
/// Validates and rebuilds the optional pinna low-pass and front/back notch.
/// Legacy wires missing cutoff fields restore the exact bypass; legacy
/// cutoff-only wires restore the cutoff/pinna memory and no notch. Cutoff and
/// memory must be present together, finite/bounded, and within the public
/// cutoff range; nonzero notch depth requires the cutoff and bounded per-ear
/// biquad state.
fn prepare_voice_pinna(
    rate: u32,
    saved: &VoiceCheckpoint,
) -> Result<(Option<PinnaFilter>, Option<PinnaNotch>), AudioError> {
    let filter = match (saved.pinna_cutoff_hz, saved.pinna_state) {
        (None, None) => None,
        (Some(bits), Some(state)) => {
            let cutoff_hz = f32::from_bits(bits);
            if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz > PINNA_MAX_CUTOFF_HZ {
                return Err(AudioError::InvalidFormat);
            }
            let mut memory = [0.0_f64; 2];
            for (value, bits) in memory.iter_mut().zip(state) {
                let saved = f64::from_bits(bits);
                if !saved.is_finite() || saved.abs() > PINNA_STATE_LIMIT {
                    return Err(AudioError::InvalidFormat);
                }
                *value = saved;
            }
            Some(PinnaFilter::new(rate, cutoff_hz, memory))
        }
        _ => return Err(AudioError::InvalidFormat),
    };
    if saved.pinna_notch_depth.is_some() && filter.is_none() {
        return Err(AudioError::InvalidFormat);
    }
    let notch = match (saved.pinna_notch_depth, saved.pinna_notch_state) {
        (None, None) => None,
        (Some(bits), None) => {
            let depth = f32::from_bits(bits);
            if !depth.is_finite() || depth != 0.0 {
                return Err(AudioError::InvalidFormat);
            }
            None
        }
        (Some(bits), Some(state)) => {
            let depth = f32::from_bits(bits);
            if !depth.is_finite() || depth <= 0.0 || depth > 1.0 {
                return Err(AudioError::InvalidFormat);
            }
            let mut memory = [[0.0_f64; 2]; 2];
            for (ear, pair) in memory.iter_mut().zip(state.chunks_exact(2)) {
                for (slot, bits) in ear.iter_mut().zip(pair) {
                    let saved = f64::from_bits(*bits);
                    if !saved.is_finite() || saved.abs() > PINNA_NOTCH_STATE_LIMIT {
                        return Err(AudioError::InvalidFormat);
                    }
                    *slot = saved;
                }
            }
            Some(PinnaNotch::new(rate, depth, memory))
        }
        (None, Some(_)) => return Err(AudioError::InvalidFormat),
    };
    Ok((filter, notch))
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixerCheckpoint {
    pub version: u32,
    pub serial: u64,
    pub rate: u32,
    /// Slot order is retained because floating-point accumulation follows it.
    pub voices: Vec<Option<VoiceCheckpoint>>,
    pub buses: Vec<GainCheckpoint>,
    pub reverb: Option<ReverbCheckpoint>,
}
impl Mixer {
    /// Stable within this saved mixer; restored VoiceIds use a fresh owner identity.
    /// # Errors
    /// Rejects foreign, finished or stopped voices.
    pub fn voice_checkpoint_key(&self, id: VoiceId) -> Result<u64, AudioError> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .map(|v| v.id.serial)
            .ok_or(AudioError::InvalidVoice)
    }
    /// # Errors
    /// Rejects unresolved or conflicting immutable resource revision keys.
    pub fn checkpoint(
        &self,
        mut identify: impl FnMut(&Clip) -> Option<String>,
    ) -> Result<MixerCheckpoint, AudioError> {
        let mut keys: HashMap<String, &Clip> = HashMap::new();
        let mut voices = Vec::with_capacity(self.voices.len());
        for slot in &self.voices {
            let saved = if let Some(v) = slot {
                let clip = identify(&v.clip)
                    .filter(|k| !k.is_empty())
                    .ok_or(AudioError::InvalidFormat)?;
                if let Some(prior) = keys.get(&clip) {
                    if !Arc::ptr_eq(&prior.frames, &v.clip.frames) {
                        return Err(AudioError::InvalidFormat);
                    }
                } else {
                    keys.insert(clip.clone(), &v.clip);
                }
                Some(VoiceCheckpoint {
                    serial: v.id.serial,
                    clip,
                    cursor: v.cursor,
                    fraction: v.fraction.to_bits(),
                    speed: v.speed.to_bits(),
                    reverb_send: v.reverb_send.to_bits(),
                    itd: v.itd.to_bits(),
                    itd_delay: v.itd_delay.as_ref().map(ItdDelay::checkpoint).transpose()?,
                    tail_frames: v.tail_remaining as u32,
                    filter_tail_frames: v.filter_tail_remaining as u32,
                    head_shadow: v.head_shadow.to_bits(),
                    head_shadow_side: v.head_shadow_filter.as_ref().map(|filter| filter.side),
                    head_shadow_state: v
                        .head_shadow_filter
                        .as_ref()
                        .map(|filter| filter.memory.to_bits()),
                    pinna_cutoff_hz: v.pinna.as_ref().map(|filter| filter.cutoff_hz.to_bits()),
                    pinna_state: v
                        .pinna
                        .as_ref()
                        .map(|filter| filter.memory.map(f64::to_bits)),
                    pinna_notch_depth: v.pinna_notch.as_ref().map(|notch| notch.depth.to_bits()),
                    pinna_notch_state: v.pinna_notch.as_ref().map(|notch| {
                        [
                            notch.state[0][0].to_bits(),
                            notch.state[0][1].to_bits(),
                            notch.state[1][0].to_bits(),
                            notch.state[1][1].to_bits(),
                        ]
                    }),
                    bus: v.bus,
                    gain: v.gain.checkpoint(),
                    channels: v.channels.map(Gain::checkpoint),
                    looping: v.looping,
                    paused: v.paused,
                    lowpass: v.lowpass.map(|lowpass| LowPassCheckpoint {
                        cutoff_hz: lowpass.cutoff_hz.to_bits(),
                        state: lowpass.state.map(|channel| channel.map(f64::to_bits)),
                    }),
                    filters: v.filters.as_ref().map(FilterChain::checkpoint),
                    hrtf_left_taps: v
                        .hrtf
                        .as_ref()
                        .map(|hrtf| hrtf.left_taps().iter().map(|tap| tap.to_bits()).collect()),
                    hrtf_right_taps: v
                        .hrtf
                        .as_ref()
                        .map(|hrtf| hrtf.right_taps().iter().map(|tap| tap.to_bits()).collect()),
                    hrtf_state: v
                        .hrtf
                        .as_ref()
                        .map(HrtfConvolver::checkpoint_state)
                        .transpose()?,
                    range_start_frame: v.range.map(|range| range.start),
                    range_end_frame: v.range.map(|range| range.end),
                })
            } else {
                None
            };
            voices.push(saved);
        }
        let reverb = self.reverb.as_ref().map(|reverb| {
            let settings = reverb.settings();
            ReverbCheckpoint {
                rt60_seconds: settings.rt60_seconds.to_bits(),
                wet: settings.wet.to_bits(),
                damping: settings.damping.to_bits(),
                pre_delay: settings.pre_delay.to_bits(),
                state: if settings.wet == 0.0 {
                    String::new()
                } else {
                    reverb.encode_state()
                },
            }
        });
        Ok(MixerCheckpoint {
            version: 1,
            serial: self.serial,
            rate: self.rate,
            voices,
            buses: self.buses.iter().copied().map(Gain::checkpoint).collect(),
            reverb,
        })
    }
    /// Captures an allocated reference even after its one-shot voice completed.
    /// # Errors
    /// Rejects foreign or never-allocated references.
    pub fn voice_reference_key(&self, id: VoiceId) -> Result<u64, AudioError> {
        if id.owner != self.owner || id.serial == 0 || id.serial > self.serial {
            return Err(AudioError::InvalidVoice);
        }
        Ok(id.serial)
    }
    /// Rebinds an allocated reference, including a completed voice tombstone.
    /// # Errors
    /// Rejects zero and never-allocated serials.
    pub fn restore_voice_reference(&self, serial: u64) -> Result<VoiceId, AudioError> {
        if serial == 0 || serial > self.serial {
            return Err(AudioError::InvalidVoice);
        }
        Ok(VoiceId {
            owner: self.owner,
            serial,
        })
    }
    /// Resolve a saved serial in this newly restored mixer. Old VoiceIds stay invalid.
    #[must_use]
    pub fn restored_voice(&self, serial: u64) -> Option<VoiceId> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id.serial == serial)
            .map(|v| v.id)
    }
}
impl MixerCheckpoint {
    /// Rebuilds an independent mixer with exact cursors, ramps and slot ordering.
    /// The resolver must return the exact saved immutable PCM revision.
    /// # Errors
    /// Rejects resource/format mismatch, invalid state and caller capacity limits.
    #[expect(
        clippy::too_many_lines,
        reason = "one checkpoint constructor validates and restores every voice field in order"
    )]
    pub fn prepare(
        &self,
        mut resolve: impl FnMut(&str) -> Option<Clip>,
        max_voices: usize,
        max_buses: usize,
    ) -> Result<Mixer, AudioError> {
        if self.voices.len() > max_voices || self.buses.len() > max_buses {
            return Err(AudioError::Capacity);
        }
        if self.version != 1 || self.rate == 0 || self.voices.is_empty() || self.buses.is_empty() {
            return Err(AudioError::InvalidFormat);
        }
        let buses = self
            .buses
            .iter()
            .map(GainCheckpoint::prepare)
            .collect::<Result<Vec<_>, _>>()?;
        let reverb = self
            .reverb
            .as_ref()
            .map(|saved| saved.prepare(self.rate))
            .transpose()?;
        let mut ids = HashSet::new();
        let mut clips = HashMap::new();
        let mut voices = Vec::with_capacity(self.voices.len());
        for slot in &self.voices {
            let voice = if let Some(v) = slot {
                if v.serial == 0
                    || v.serial > self.serial
                    || !ids.insert(v.serial)
                    || v.clip.is_empty()
                {
                    return Err(AudioError::InvalidVoice);
                }
                if v.bus >= buses.len() {
                    return Err(AudioError::InvalidBus);
                }
                if !clips.contains_key(&v.clip) {
                    clips.insert(
                        v.clip.clone(),
                        resolve(&v.clip).ok_or(AudioError::InvalidFormat)?,
                    );
                }
                let clip: Clip = clips.get(&v.clip).ok_or(AudioError::InvalidFormat)?.clone();
                if clip.rate != self.rate {
                    return Err(AudioError::InvalidFormat);
                }
                let fraction = f32::from_bits(v.fraction);
                let speed = f32::from_bits(v.speed);
                let reverb_send = f32::from_bits(v.reverb_send);
                if !fraction.is_finite()
                    || !(0.0..1.0).contains(&fraction)
                    || !speed.is_finite()
                    || !(0.25..=4.0).contains(&speed)
                    || !reverb_send.is_finite()
                    || !(0.0..=1.0).contains(&reverb_send)
                {
                    return Err(AudioError::InvalidFormat);
                }
                let range = match (v.range_start_frame, v.range_end_frame) {
                    (None, None) => None,
                    (Some(start), Some(end)) if start < end && end <= clip.frames.len() => {
                        Some(SampleRange { start, end })
                    }
                    _ => return Err(AudioError::InvalidFormat),
                };
                let (play_start, play_end) =
                    range.map_or((0, clip.frames.len()), |range| (range.start, range.end));
                let filters = v
                    .filters
                    .as_ref()
                    .map(|saved| FilterChain::from_checkpoint(saved, self.rate))
                    .transpose()?
                    .flatten();
                let filter_tail_limit = filters
                    .as_ref()
                    .map_or(0, |chain| chain.settings.tail_frames(self.rate));
                let hrtf = prepare_voice_hrtf(v)?;
                let hrtf_tail_limit = hrtf.as_ref().map_or(0, HrtfConvolver::tail_samples);
                let (itd, itd_delay, tail_remaining) = prepare_voice_itd(
                    self.rate,
                    v.cursor,
                    clip.frames.len(),
                    play_start,
                    play_end,
                    v.looping,
                    v,
                    filter_tail_limit,
                    hrtf_tail_limit,
                )?;
                let (head_shadow, head_shadow_filter) =
                    prepare_voice_head_shadow(self.rate, itd, v)?;
                let (pinna, pinna_notch) = prepare_voice_pinna(self.rate, v)?;
                let lowpass = v
                    .lowpass
                    .as_ref()
                    .map(|saved| saved.prepare(self.rate))
                    .transpose()?;
                let filter_tail_remaining = prepare_voice_filter_tail(
                    self.rate,
                    v,
                    filters.as_ref(),
                    v.cursor,
                    play_end,
                    v.looping,
                )?;
                Some(Voice {
                    id: VoiceId {
                        owner: 0,
                        serial: v.serial,
                    },
                    clip,
                    cursor: v.cursor,
                    range,
                    fraction,
                    speed,
                    reverb_send,
                    itd,
                    itd_delay,
                    head_shadow,
                    head_shadow_filter,
                    pinna,
                    pinna_notch,
                    hrtf,
                    tail_remaining,
                    filters,
                    filter_tail_remaining,
                    loop_wraps: 0,
                    bus: v.bus,
                    gain: v.gain.prepare()?,
                    channels: [v.channels[0].prepare()?, v.channels[1].prepare()?],
                    looping: v.looping,
                    paused: v.paused,
                    lowpass,
                })
            } else {
                None
            };
            voices.push(voice);
        }
        let mut mixer = Mixer::new(self.rate, self.voices.len(), buses.len())?;
        for voice in voices.iter_mut().flatten() {
            voice.id.owner = mixer.owner;
        }
        mixer.serial = self.serial;
        mixer.voices = voices;
        mixer.buses = buses;
        mixer.reverb = reverb;
        Ok(mixer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_pcm_continuation_preserves_ramps_pauses_holes_and_new_identity() {
        let clip = Clip::new(
            48000,
            (0..97)
                .map(|i| {
                    let x = f32::from(i as u16) / 200.;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let mut original = Mixer::new(48000, 4, 2).unwrap();
        let dead = original.play(clip.clone(), 0, 0.2, true).unwrap();
        let active = original.play(clip.clone(), 1, 0.3, true).unwrap();
        let paused = original.play(clip.clone(), 0, 0.4, false).unwrap();
        original.stop(dead).unwrap();
        original.ramp_voice_gain(active, 0.9, 111).unwrap();
        original
            .ramp_channel_gains(active, [0.13, 0.71], 137)
            .unwrap();
        original.ramp_bus_gain(1, 0.17, 151).unwrap();
        original.pause(paused, true).unwrap();
        original.render(&mut [[0.; 2]; 19]);
        let saved = original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap();
        let mut restored = saved.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        assert!(restored.pause(active, true).is_err());
        let new_paused = restored
            .restored_voice(original.voice_checkpoint_key(paused).unwrap())
            .unwrap();
        for block in 0..120 {
            if block == 3 {
                original.pause(paused, false).unwrap();
                restored.pause(new_paused, false).unwrap();
            }
            let mut a = vec![[0.; 2]; [1, 7, 31, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-rev-1".into())).unwrap()
            );
        }
        let mut bad = saved.clone();
        bad.voices[1].as_mut().unwrap().cursor = clip.frame_count();
        assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        assert!(saved.prepare(|_| None, 4, 2).is_err());
        assert!(saved.prepare(|_| Some(clip.clone()), 3, 2).is_err());
        let mut bad = saved;
        bad.buses[0].current = f64::NAN.to_bits();
        assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
    }

    #[test]
    fn lowpass_state_continues_bit_exactly_across_checkpoint() {
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 1_200.0 / 48_000.0).sin() * 0.8;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let mut original = Mixer::new(48_000, 2, 1).unwrap();
        let id = original.play(clip.clone(), 0, 0.9, true).unwrap();
        original.set_voice_lowpass(id, Some(700.0)).unwrap();
        original.render(&mut [[0.; 2]; 37]);
        let saved = original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap();
        assert!(saved.voices[0].as_ref().unwrap().lowpass.is_some());
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        assert!(
            restored
                .voice_lowpass(restored.restored_voice(serial).unwrap())
                .is_some()
        );
        for block in 0..120 {
            let mut a = vec![[0.; 2]; [1, 7, 31, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-rev-1".into())).unwrap()
            );
        }
        let mut bad = saved.clone();
        bad.voices[0]
            .as_mut()
            .unwrap()
            .lowpass
            .as_mut()
            .unwrap()
            .cutoff_hz = f32::NAN.to_bits();
        assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        let mut bad = saved.clone();
        bad.voices[0]
            .as_mut()
            .unwrap()
            .lowpass
            .as_mut()
            .unwrap()
            .state[0][0] = f64::INFINITY.to_bits();
        assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        let mut legacy = saved;
        legacy.voices[0].as_mut().unwrap().lowpass = None;
        let restored_without = legacy.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        assert_eq!(
            restored_without.voice_lowpass(restored_without.restored_voice(serial).unwrap()),
            None
        );
    }

    #[test]
    fn voice_reverb_send_checkpoint_roundtrip_and_validation() {
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let settings = ReverbSettings {
            rt60_seconds: 0.7,
            wet: 0.6,
            damping: 0.5,
            pre_delay: 0.01,
        };
        let mut original = Mixer::new(48_000, 2, 1).unwrap();
        let id = original.play(clip.clone(), 0, 0.9, true).unwrap();
        original.set_reverb(Some(settings)).unwrap();
        original.set_reverb_send(id, 0.25).unwrap();
        original.render(&mut [[0.; 2]; 37]);
        let saved = original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap();
        assert_eq!(
            saved.voices[0].as_ref().unwrap().reverb_send,
            0.25_f32.to_bits()
        );
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.reverb_send(restored_id), Some(0.25));
        for block in 0..120 {
            let mut a = vec![[0.; 2]; [1, 7, 31, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-rev-1".into())).unwrap()
            );
        }
        for invalid in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
            let mut bad = saved.clone();
            bad.voices[0].as_mut().unwrap().reverb_send = invalid.to_bits();
            assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        }
    }

    #[test]
    fn voice_itd_checkpoint_preserves_pending_delayed_tail() {
        let itd = crate::woodworth_itd_seconds(
            std::f32::consts::FRAC_PI_2,
            crate::WOODWORTH_HEAD_RADIUS_M,
            343.0,
        );
        let mut frames = vec![[0.0; 2]; 64];
        frames[0] = [1.0, 0.5];
        let clip = Clip::new(48_000, frames).unwrap();
        let mut original = Mixer::new(48_000, 1, 1).unwrap();
        let id = original.play(clip.clone(), 0, 1.0, false).unwrap();
        original.set_voice_itd(id, itd).unwrap();
        let mut prefix = vec![[0.0; 2]; 10];
        original.render(&mut prefix);
        // Right ear leads with 0.5; the left-ear impulse is still inside the delay line.
        assert_eq!(prefix[0][1], 0.5);
        assert!(prefix.iter().all(|frame| frame[0] == 0.0));
        let saved = original.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        assert_eq!(saved.voices[0].as_ref().unwrap().itd, itd.to_bits());
        assert!(
            saved.voices[0]
                .as_ref()
                .unwrap()
                .itd_delay
                .as_deref()
                .is_some_and(|state| !state.is_empty())
        );
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.voice_itd(restored_id), Some(itd));
        let mut a = vec![[0.0; 2]; 60];
        let mut b = vec![[0.0; 2]; 60];
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        let delay = itd_delay_samples(itd, 48_000);
        let base = delay.floor() as usize;
        let fraction = delay - base as f32;
        assert!(base >= 10);
        // Fractional delay splits the impulse across the two adjacent taps.
        assert_eq!(a[base - 10][0], (1.0 - fraction) * 1.0 + fraction * 0.0);
        assert_eq!(a[base + 1 - 10][0], (1.0 - fraction) * 0.0 + fraction * 1.0);
        assert_eq!(a[base + 1 - 10][1], 0.0);
        assert!(a[..base - 10].iter().all(|frame| frame[0] == 0.0));
        assert_eq!(
            original.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
            restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
        );
        // A wire with ITD zeroed and no delay memory is the legacy path.
        let mut legacy = saved.clone();
        legacy.voices[0].as_mut().unwrap().itd = 0.0_f32.to_bits();
        legacy.voices[0].as_mut().unwrap().itd_delay = None;
        let restored_legacy = legacy.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        assert_eq!(
            restored_legacy.voice_itd(restored_legacy.restored_voice(serial).unwrap()),
            Some(0.0)
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers ITD with low-pass/reverb continuation, zero-ITD legacy, and delay-memory tamper validation"
    )]
    fn voice_itd_checkpoint_with_lowpass_reverb_continues_and_validates() {
        let itd = crate::woodworth_itd_seconds(
            -std::f32::consts::FRAC_PI_2,
            crate::WOODWORTH_HEAD_RADIUS_M,
            343.0,
        );
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 550.0 / 48_000.0).sin() * 0.7;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let settings = ReverbSettings {
            rt60_seconds: 0.7,
            wet: 0.6,
            damping: 0.5,
            pre_delay: 0.01,
        };
        let mut original = Mixer::new(48_000, 2, 1).unwrap();
        let id = original.play(clip.clone(), 0, 0.9, true).unwrap();
        original.set_voice_lowpass(id, Some(800.0)).unwrap();
        original.set_reverb(Some(settings)).unwrap();
        original.set_reverb_send(id, 0.75).unwrap();
        original.set_voice_itd(id, itd).unwrap();
        original.render(&mut [[0.0; 2]; 37]);
        let saved = original.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let saved_voice = saved.voices[0].as_ref().unwrap();
        assert_eq!(saved_voice.itd, itd.to_bits());
        assert!(saved_voice.itd_delay.is_some());
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.voice_itd(restored_id), Some(itd));
        for block in 0..120 {
            let mut a = vec![[0.0; 2]; [1, 7, 31, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "block {block}"
            );
            assert_eq!(
                original.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
            );
        }
        // Zero ITD / absent delay memory restores the exact legacy path.
        let mut center = Mixer::new(48_000, 2, 1).unwrap();
        let center_id = center.play(clip.clone(), 0, 0.9, true).unwrap();
        center.set_voice_lowpass(center_id, Some(800.0)).unwrap();
        center.set_reverb(Some(settings)).unwrap();
        center.render(&mut [[0.0; 2]; 37]);
        let center_saved = center.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        assert_eq!(center_saved.voices[0].as_ref().unwrap().itd, 0);
        assert_eq!(center_saved.voices[0].as_ref().unwrap().itd_delay, None);
        let mut center_restored = center_saved
            .clone()
            .prepare(|_| Some(clip.clone()), 4, 2)
            .unwrap();
        for block in 0..40 {
            let mut a = vec![[0.0; 2]; [3, 11, 0, 1][block % 4]];
            let mut b = a.clone();
            center.render(&mut a);
            center_restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                center.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
                center_restored
                    .checkpoint(|_| Some("pcm-v7".into()))
                    .unwrap()
            );
        }
        // ITD/delay presence invariant and range validation.
        let state = saved_voice.itd_delay.clone().unwrap();
        let prepare = |value: &MixerCheckpoint| {
            value
                .clone()
                .prepare(|_| Some(clip.clone()), 4, 2)
                .map(|_| ())
        };
        for invalid in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            -0.1,
            0.001_1,
            MAX_INTERAURAL_DELAY_SECONDS + 0.000_1,
        ] {
            let mut bad = saved.clone();
            bad.voices[0].as_mut().unwrap().itd = invalid.to_bits();
            assert!(prepare(&bad).is_err(), "{invalid}");
        }
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().itd = 0;
        assert!(prepare(&bad).is_err(), "zero ITD with memory");
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().itd_delay = None;
        assert!(prepare(&bad).is_err(), "nonzero ITD without memory");
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().itd_delay = Some(String::new());
        assert!(prepare(&bad).is_err(), "nonzero ITD with empty memory");
        // Corrupt delay memory: wrong length, noncanonical text, NaN, huge.
        let bytes = crate::reverb::base64_decode(&state).unwrap();
        for mutated in [
            {
                let mut short = bytes.clone();
                short.pop();
                crate::reverb::base64_encode(&short)
            },
            {
                let mut long = bytes.clone();
                long.push(0);
                crate::reverb::base64_encode(&long)
            },
            format!("{state}A"),
            format!("!{}", &state[1..]),
            {
                let mut nan = bytes.clone();
                nan[0..4].copy_from_slice(&f32::NAN.to_le_bytes());
                crate::reverb::base64_encode(&nan)
            },
            {
                let mut huge = bytes.clone();
                huge[0..4].copy_from_slice(&f32::MAX.to_le_bytes());
                crate::reverb::base64_encode(&huge)
            },
        ] {
            let mut bad = saved.clone();
            bad.voices[0].as_mut().unwrap().itd_delay = Some(mutated);
            assert!(prepare(&bad).is_err());
        }
    }

    #[test]
    fn voice_itd_checkpoint_mid_drain_continues_tail_and_validates_tail_frames() {
        let itd = crate::woodworth_itd_seconds(
            std::f32::consts::FRAC_PI_2,
            crate::WOODWORTH_HEAD_RADIUS_M,
            343.0,
        );
        let clip = Clip::new(48_000, vec![[0.5, 0.5]]).unwrap();
        let mut original = Mixer::new(48_000, 1, 1).unwrap();
        let id = original.play(clip.clone(), 0, 1.0, false).unwrap();
        original.set_voice_itd(id, itd).unwrap();
        let delay = itd_delay_samples(itd, 48_000);
        let base = delay.floor() as usize;
        let fraction = delay - base as f32;
        let tail = itd_tail_samples(itd, 48_000);
        // Frame 0 plays the click (right ear leads) and ends the one-frame clip;
        // frames 1..=4 drain zero input, leaving ceil(delay)-4 tail frames pending.
        let mut prefix = vec![[0.0; 2]; 5];
        original.render(&mut prefix);
        assert_eq!(prefix[0], [0.0, 0.5]);
        let saved = original.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let saved_voice = saved.voices[0].as_ref().unwrap();
        assert_eq!(saved_voice.cursor, 1);
        assert_eq!(saved_voice.tail_frames as usize, tail - 4);
        assert_eq!(saved_voice.itd, itd.to_bits());
        assert!(saved_voice.itd_delay.is_some());
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.voice_itd(restored_id), Some(itd));
        assert!((restored.voice_time(restored_id).unwrap() - 1.0 / 48_000.0).abs() < 1e-9);
        let mut a = vec![[0.0; 2]; 60];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        // The pending fractional left-ear click arrives at total frames
        // floor(delay) and +1 (continuation frames base-5 and base-4), well
        // after the checkpoint at frame 5.
        assert_eq!(base, 31);
        let first = (1.0 - fraction) * 0.5 + fraction * 0.0;
        let second = (1.0 - fraction) * 0.0 + fraction * 0.5;
        assert_eq!(a[base - 5], [first, 0.0]);
        assert_eq!(b[base - 5], [first, 0.0]);
        assert_eq!(a[base + 1 - 5], [second, 0.0]);
        assert_eq!(b[base + 1 - 5], [second, 0.0]);
        // Both drain out and release at the same frame.
        assert_eq!(original.voice_time(id), None);
        assert_eq!(restored.voice_time(restored_id), None);
        assert_eq!(
            original.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
            restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
        );
        // Tail-frame tamper: above the per-rate bound, cursor at the clip end
        // with zero tail, draining while looping, or tail with an active cursor.
        let prepare = |value: &MixerCheckpoint| {
            value
                .clone()
                .prepare(|_| Some(clip.clone()), 4, 2)
                .map(|_| ())
        };
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().tail_frames = 49;
        assert!(prepare(&bad).is_err());
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().tail_frames = 0;
        assert!(prepare(&bad).is_err(), "cursor at end without tail");
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().looping = true;
        assert!(prepare(&bad).is_err(), "draining loop");
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().cursor = 0;
        assert!(prepare(&bad).is_err(), "tail with active cursor");
        let mut bad = saved.clone();
        {
            let voice = bad.voices[0].as_mut().unwrap();
            voice.itd = 0;
            voice.itd_delay = None;
        }
        assert!(
            prepare(&bad).is_err(),
            "drain tail requires nonzero ITD and delay memory"
        );
        // A legacy/zero-tail active state at cursor 1 (the clip's only frame is
        // at 0) with ITD zero is valid, but cursor 1 with zero tail is treated
        // as an already-finished legacy voice and rejected.
        let mut legacy = saved.clone();
        {
            let voice = legacy.voices[0].as_mut().unwrap();
            voice.itd = 0;
            voice.itd_delay = None;
            voice.tail_frames = 0;
            voice.cursor = 0;
        }
        assert!(prepare(&legacy).is_ok());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers 44.1 kHz ring/checkpoint shape, rate mismatch, 44-frame tail bound and bit-exact restore"
    )]
    fn itd_44k1_checkpoint_ring_shape_tail_bound_and_rate_mismatch() {
        let rate = 44_100_u32;
        let clip = Clip::new(
            rate,
            (0..200)
                .map(|i| {
                    let x = (i as f32 * 0.13).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let itd = 43.5_f32 / rate as f32;
        let mut original = Mixer::new(rate, 1, 1).unwrap();
        let id = original.play(clip.clone(), 0, 1.0, true).unwrap();
        original.set_voice_itd(id, itd).unwrap();
        original.render(&mut [[0.0; 2]; 37]);
        let saved = original.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let saved_voice = saved.voices[0].as_ref().unwrap();
        assert_eq!(saved_voice.itd, itd.to_bits());
        let state = saved_voice.itd_delay.as_deref().unwrap();
        // ring capacity 45 taps x 2 ears x 4 bytes = 360 raw bytes = 480 base64 chars.
        assert_eq!(crate::itd_max_delay_samples(rate), 44);
        assert_eq!(state.len(), 480);
        let decoded = crate::reverb::base64_decode(state).unwrap();
        assert_eq!(decoded.len(), 45 * 2 * 4);
        assert_eq!(decoded.len(), 360);
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.voice_itd(restored_id), Some(itd));
        for block in 0..40 {
            let mut a = vec![[0.0; 2]; [1, 7, 23, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "44.1k block {block}"
            );
            assert_eq!(
                original.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
            );
        }
        // Corrupt or wrong-length state at 44.1 kHz is rejected.
        for corrupted in [
            state[..state.len() - 4].to_string(),
            format!("{state}A"),
            format!("!{}", &state[1..]),
            String::new(),
        ] {
            let mut bad = saved.clone();
            bad.voices[0].as_mut().unwrap().itd_delay = Some(corrupted);
            assert!(
                bad.prepare(|_| Some(clip.clone()), 4, 2).is_err(),
                "corrupt 44.1k state"
            );
        }
        // A 48 kHz state is 392 bytes / 524 chars and cannot decode into a
        // 44.1 kHz ring (and vice versa).
        let clip48 = Clip::new(48_000, vec![[0.25, -0.25]; 64]).unwrap();
        let mut mixer48 = Mixer::new(48_000, 1, 1).unwrap();
        let id48 = mixer48.play(clip48.clone(), 0, 1.0, true).unwrap();
        mixer48.set_voice_itd(id48, itd).unwrap();
        mixer48.render(&mut [[0.0; 2]; 3]);
        let saved48 = mixer48.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let state48 = saved48.voices[0]
            .as_ref()
            .unwrap()
            .itd_delay
            .as_deref()
            .unwrap();
        assert_eq!(state48.len(), 524);
        assert_eq!(
            crate::reverb::base64_decode(state48).unwrap().len(),
            49 * 2 * 4
        );
        let mut mixed = saved.clone();
        mixed.voices[0].as_mut().unwrap().itd_delay = Some(state48.to_string());
        assert!(
            mixed.prepare(|_| Some(clip.clone()), 4, 2).is_err(),
            "48k state in 44.1k checkpoint"
        );
        let mut mixed = saved48.clone();
        mixed.voices[0].as_mut().unwrap().itd_delay = Some(state.to_string());
        assert!(
            mixed.prepare(|_| Some(clip48.clone()), 4, 2).is_err(),
            "44.1k state in 48k checkpoint"
        );
        // Changing the advertised rate to 48 kHz while keeping the 44.1 kHz
        // ring must also reject rather than silently restoring the wrong shape.
        let mut wrong_rate = saved.clone();
        wrong_rate.rate = 48_000;
        assert!(
            wrong_rate.prepare(|_| Some(clip48.clone()), 4, 2).is_err(),
            "44.1k checkpoint relabelled 48 kHz"
        );
        // Max-delay tail at 44.1 kHz is bounded by 44 frames; a mid-drain
        // checkpoint restores and finishes bit-exactly, and 45 is rejected.
        let click = Clip::new(rate, vec![[0.5, 0.5]]).unwrap();
        let mut draining = Mixer::new(rate, 1, 1).unwrap();
        let drain_id = draining.play(click.clone(), 0, 1.0, false).unwrap();
        draining
            .set_voice_itd(drain_id, MAX_INTERAURAL_DELAY_SECONDS)
            .unwrap();
        draining.render(&mut [[0.0; 2]; 1]);
        let tail_saved = draining.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let tail_voice = tail_saved.voices[0].as_ref().unwrap();
        assert_eq!(tail_voice.tail_frames, 44);
        assert_eq!(tail_voice.itd_delay.as_deref().unwrap().len(), 480);
        let tail_serial = draining.voice_checkpoint_key(drain_id).unwrap();
        let mut tail_restored = tail_saved
            .clone()
            .prepare(|_| Some(click.clone()), 4, 2)
            .unwrap();
        let tail_restored_id = tail_restored.restored_voice(tail_serial).unwrap();
        let mut a = vec![[0.0; 2]; 64];
        let mut b = a.clone();
        draining.render(&mut a);
        tail_restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!(a[43], [0.5, 0.0]); // total frame 44 = continuation index 43
        assert_eq!(draining.voice_itd(drain_id), None);
        assert_eq!(tail_restored.voice_itd(tail_restored_id), None);
        let mut too_long = tail_saved.clone();
        too_long.voices[0].as_mut().unwrap().tail_frames = 45;
        assert!(
            too_long.prepare(|_| Some(click.clone()), 4, 2).is_err(),
            "tail_frames above 44.1k bound"
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers head-shadow filter continuation with low-pass/reverb, legacy stripping, and strength/side/memory tamper validation"
    )]
    fn head_shadow_checkpoint_continues_filtered_tails_and_validates() {
        let itd = crate::woodworth_itd_seconds(
            -std::f32::consts::FRAC_PI_2,
            crate::WOODWORTH_HEAD_RADIUS_M,
            343.0,
        );
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 650.0 / 48_000.0).sin() * 0.7;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let settings = ReverbSettings {
            rt60_seconds: 0.7,
            wet: 0.6,
            damping: 0.5,
            pre_delay: 0.01,
        };
        let mut original = Mixer::new(48_000, 2, 1).unwrap();
        let id = original.play(clip.clone(), 0, 0.9, true).unwrap();
        original.set_voice_lowpass(id, Some(800.0)).unwrap();
        original.set_reverb(Some(settings)).unwrap();
        original.set_reverb_send(id, 0.75).unwrap();
        original.set_voice_itd(id, itd).unwrap();
        original.set_voice_head_shadow(id, 0.75).unwrap();
        original.render(&mut [[0.0; 2]; 37]);
        let saved = original.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let saved_voice = saved.voices[0].as_ref().unwrap();
        assert_eq!(saved_voice.itd, itd.to_bits());
        assert_eq!(saved_voice.head_shadow, 0.75_f32.to_bits());
        // Negative ITD -> source left -> far ear is the right ear (code 2).
        assert_eq!(saved_voice.head_shadow_side, Some(HEAD_SHADOW_FAR_RIGHT));
        assert!(saved_voice.head_shadow_state.is_some());
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.head_shadow(restored_id), Some(0.75));
        for block in 0..120 {
            let mut a = vec![[0.0; 2]; [1, 7, 31, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "block {block}"
            );
            assert_eq!(
                original.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-v7".into())).unwrap()
            );
        }
        // Legacy stripping: a pre-head-shadow wire keeps ITD/delay history and
        // restores ITD-only output bit-exactly versus a reference mixer that
        // never had head shadow (no low-pass/reverb so state is directly comparable).
        let plain_clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 650.0 / 48_000.0).sin() * 0.7;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let itd_plain = crate::woodworth_itd_seconds(
            std::f32::consts::FRAC_PI_2,
            crate::WOODWORTH_HEAD_RADIUS_M,
            343.0,
        );
        let mut with_shadow = Mixer::new(48_000, 1, 1).unwrap();
        let shadow_id = with_shadow.play(plain_clip.clone(), 0, 1.0, true).unwrap();
        with_shadow.set_voice_itd(shadow_id, itd_plain).unwrap();
        with_shadow.set_voice_head_shadow(shadow_id, 0.5).unwrap();
        let mut reference = Mixer::new(48_000, 1, 1).unwrap();
        let reference_id = reference.play(plain_clip.clone(), 0, 1.0, true).unwrap();
        reference.set_voice_itd(reference_id, itd_plain).unwrap();
        with_shadow.render(&mut [[0.0; 2]; 23]);
        reference.render(&mut [[0.0; 2]; 23]);
        let shadow_saved = with_shadow.checkpoint(|_| Some("pcm-v7".into())).unwrap();
        let mut legacy = shadow_saved.clone();
        {
            let voice = legacy.voices[0].as_mut().unwrap();
            voice.head_shadow = 0;
            voice.head_shadow_side = None;
            voice.head_shadow_state = None;
        }
        let mut legacy_restored = legacy.prepare(|_| Some(plain_clip.clone()), 4, 2).unwrap();
        let legacy_id = legacy_restored
            .restored_voice(with_shadow.voice_checkpoint_key(shadow_id).unwrap())
            .unwrap();
        assert_eq!(legacy_restored.head_shadow(legacy_id), Some(0.0));
        assert!(
            legacy_restored.voices[0]
                .as_ref()
                .unwrap()
                .head_shadow_filter
                .is_none()
        );
        for block in 0..40 {
            let mut a = vec![[0.0; 2]; [3, 11, 0, 1][block % 4]];
            let mut b = a.clone();
            reference.render(&mut a);
            legacy_restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "legacy block {block}"
            );
            assert_eq!(
                reference.checkpoint(|_| Some("pcm-v7".into())).unwrap(),
                legacy_restored
                    .checkpoint(|_| Some("pcm-v7".into()))
                    .unwrap()
            );
        }
        // Head-shadow tamper validation.
        let prepare = |value: &MixerCheckpoint| {
            value
                .clone()
                .prepare(|_| Some(clip.clone()), 4, 2)
                .map(|_| ())
        };
        for invalid in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
            let mut bad = saved.clone();
            bad.voices[0].as_mut().unwrap().head_shadow = invalid.to_bits();
            assert!(prepare(&bad).is_err(), "strength {invalid}");
        }
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().head_shadow = 0;
        assert!(prepare(&bad).is_err(), "zero strength with side/state");
        let mut bad = saved.clone();
        {
            let voice = bad.voices[0].as_mut().unwrap();
            voice.head_shadow_side = Some(HEAD_SHADOW_FAR_LEFT);
        }
        assert!(prepare(&bad).is_err(), "wrong far side");
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().head_shadow_side = Some(3);
        assert!(prepare(&bad).is_err(), "invalid side code");
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().head_shadow_side = None;
        assert!(prepare(&bad).is_err(), "missing side");
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().head_shadow_state = None;
        assert!(prepare(&bad).is_err(), "missing filter memory");
        for invalid in [f64::NAN, f64::INFINITY, f64::MAX, -1.0e7] {
            let mut bad = saved.clone();
            bad.voices[0].as_mut().unwrap().head_shadow_state = Some(invalid.to_bits());
            assert!(prepare(&bad).is_err(), "memory {invalid}");
        }
        // Flipping ITD sign while keeping the old far side mismatches.
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().itd = (-itd).to_bits();
        assert!(prepare(&bad).is_err(), "ITD sign/far-side mismatch");
        // Strength zero with side/state stripped is the legacy bypass.
        let mut stripped = saved.clone();
        {
            let voice = stripped.voices[0].as_mut().unwrap();
            voice.head_shadow = 0;
            voice.head_shadow_side = None;
            voice.head_shadow_state = None;
        }
        assert!(prepare(&stripped).is_ok());
        // Zero ITD with strength > 0 but side/state present mismatches; with
        // side/state stripped it is accepted as pending strength without a far ear.
        let mut bad = saved.clone();
        {
            let voice = bad.voices[0].as_mut().unwrap();
            voice.itd = 0;
            voice.itd_delay = None;
        }
        assert!(prepare(&bad).is_err(), "zero ITD with side/state");
        let mut pending = bad.clone();
        {
            let voice = pending.voices[0].as_mut().unwrap();
            voice.head_shadow_side = None;
            voice.head_shadow_state = None;
        }
        let pending_restored = pending.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let pending_id = pending_restored.restored_voice(serial).unwrap();
        assert_eq!(pending_restored.head_shadow(pending_id), Some(0.75));
        assert!(
            pending_restored.voices[0]
                .as_ref()
                .unwrap()
                .head_shadow_filter
                .is_none()
        );
        assert_eq!(pending_restored.voice_itd(pending_id), Some(0.0));
    }

    #[test]
    fn lowpass_checkpoint_rejects_huge_finite_state_before_render() {
        let clip = Clip::new(48_000, vec![[0.5; 2]; 32]).unwrap();
        let mut original = Mixer::new(48_000, 1, 1).unwrap();
        let id = original.play(clip.clone(), 0, 1.0, true).unwrap();
        original.set_voice_lowpass(id, Some(1_000.0)).unwrap();
        original.render(&mut [[0.; 2]; 8]);
        let saved = original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap();
        let saved_state = &saved.voices[0]
            .as_ref()
            .unwrap()
            .lowpass
            .as_ref()
            .unwrap()
            .state;
        assert!(
            saved_state
                .iter()
                .flatten()
                .all(|bits| f64::from_bits(*bits).abs() <= MAX_LOWPASS_STATE)
        );
        for huge in [1.0e308_f64, -1.0e308, f64::MAX, MAX_LOWPASS_STATE + 1.0] {
            let mut tampered = saved.clone();
            tampered.voices[0]
                .as_mut()
                .unwrap()
                .lowpass
                .as_mut()
                .unwrap()
                .state[1][0] = huge.to_bits();
            assert!(matches!(
                tampered.prepare(|_| Some(clip.clone()), 4, 2),
                Err(AudioError::InvalidFormat)
            ));
        }
        // The documented boundary itself is admitted; one step beyond it is not.
        let mut boundary = saved;
        boundary.voices[0]
            .as_mut()
            .unwrap()
            .lowpass
            .as_mut()
            .unwrap()
            .state[1][1] = MAX_LOWPASS_STATE.to_bits();
        let restored = boundary.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let serial = original.voice_checkpoint_key(id).unwrap();
        assert!(
            restored
                .voice_lowpass(restored.restored_voice(serial).unwrap())
                .is_some()
        );
    }

    #[test]
    fn reverb_state_continues_bit_exactly_and_legacy_restores_dry() {
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.7;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let settings = ReverbSettings {
            rt60_seconds: 0.8,
            wet: 0.4,
            damping: 0.0,
            pre_delay: 0.0,
        };
        let mut control = Mixer::new(48_000, 2, 1).unwrap();
        control.play(clip.clone(), 0, 0.9, true).unwrap();
        control.render(&mut [[0.; 2]; 37]);
        let mut original = Mixer::new(48_000, 2, 1).unwrap();
        original.play(clip.clone(), 0, 0.9, true).unwrap();
        original.set_reverb(Some(settings)).unwrap();
        original.render(&mut [[0.; 2]; 37]);
        let saved = original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap();
        let reverb = saved.reverb.as_ref().expect("reverb checkpoint");
        assert!(!reverb.state.is_empty());
        assert_eq!(reverb.damping, 0.0_f32.to_bits());
        assert!(reverb.state.len() < 60_000, "state {}", reverb.state.len());
        let mut restored = saved.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        assert_eq!(restored.reverb(), Some(settings));
        for block in 0..120 {
            let mut a = vec![[0.; 2]; [1, 7, 31, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-rev-1".into())).unwrap()
            );
        }
        // Legacy wires without reverb restore bypassed and continue like a dry mixer.
        let mut legacy = saved.clone();
        legacy.reverb = None;
        let mut restored_dry = legacy.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        assert_eq!(restored_dry.reverb(), None);
        for block in 0..60 {
            let mut a = vec![[0.; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            control.render(&mut a);
            restored_dry.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
        }
        // Tampered reverb state or settings are rejected before install.
        let valid = saved.reverb.as_ref().unwrap();
        let mut bytes = super::reverb::base64_decode(&valid.state).unwrap();
        bytes[..4].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        let mut bad = saved.clone();
        bad.reverb.as_mut().unwrap().state = super::reverb::base64_encode(&bytes);
        assert!(matches!(
            bad.prepare(|_| Some(clip.clone()), 4, 2),
            Err(AudioError::InvalidFormat)
        ));
        bytes[..4].copy_from_slice(&f32::MAX.to_bits().to_le_bytes());
        let mut bad = saved.clone();
        bad.reverb.as_mut().unwrap().state = super::reverb::base64_encode(&bytes);
        assert!(matches!(
            bad.prepare(|_| Some(clip.clone()), 4, 2),
            Err(AudioError::InvalidFormat)
        ));
        for state in ["!!!!", "AAAA", &valid.state[..valid.state.len() - 4]] {
            let mut bad = saved.clone();
            bad.reverb.as_mut().unwrap().state = state.to_owned();
            assert!(matches!(
                bad.prepare(|_| Some(clip.clone()), 4, 2),
                Err(AudioError::InvalidFormat)
            ));
        }
        let mut bad = saved.clone();
        bad.reverb.as_mut().unwrap().rt60_seconds = f32::NAN.to_bits();
        assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        let mut bad = saved;
        bad.reverb.as_mut().unwrap().wet = 1.5_f32.to_bits();
        assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
    }

    #[test]
    fn reverb_damping_checkpoint_continues_bit_exactly_and_validates() {
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.7;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let settings = ReverbSettings {
            rt60_seconds: 0.8,
            wet: 0.5,
            damping: 0.6,
            pre_delay: 0.0,
        };
        let mut original = Mixer::new(48_000, 2, 1).unwrap();
        original.play(clip.clone(), 0, 0.9, true).unwrap();
        original.set_reverb(Some(settings)).unwrap();
        original.render(&mut [[0.; 2]; 37]);
        let saved = original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap();
        let reverb = saved.reverb.as_ref().expect("reverb checkpoint");
        assert_eq!(reverb.damping, settings.damping.to_bits());
        let bytes = super::reverb::base64_decode(&reverb.state).unwrap();
        assert!(bytes.len() > 32 && bytes.len().is_multiple_of(4));
        assert!(reverb.state.len() < 60_000, "state {}", reverb.state.len());
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        assert_eq!(restored.reverb(), Some(settings));
        for block in 0..120 {
            let mut a = vec![[0.; 2]; [1, 7, 31, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-rev-1".into())).unwrap()
            );
        }
        // Invalid damping and tampered filter memory are rejected before install.
        for bad_damping in [f32::NAN, -0.1, 1.1] {
            let mut bad = saved.clone();
            bad.reverb.as_mut().unwrap().damping = bad_damping.to_bits();
            assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        }
        for bad_value in [f32::NAN, f32::MAX] {
            let mut corrupted = bytes.clone();
            let last = corrupted.len() - 4;
            corrupted[last..].copy_from_slice(&bad_value.to_bits().to_le_bytes());
            let mut bad = saved.clone();
            bad.reverb.as_mut().unwrap().state = super::reverb::base64_encode(&corrupted);
            assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        }
        let mut bad = saved.clone();
        bad.reverb.as_mut().unwrap().state =
            super::reverb::base64_encode(&bytes[..bytes.len() - 4]);
        assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        // Extended filter memory cannot be paired with damping == 0.
        let mut bad = saved;
        bad.reverb.as_mut().unwrap().damping = 0.0_f32.to_bits();
        assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
    }

    #[test]
    fn reverb_pre_delay_checkpoint_continues_bit_exactly_and_validates() {
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.7;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let settings = ReverbSettings {
            rt60_seconds: 0.8,
            wet: 0.5,
            damping: 0.6,
            pre_delay: 0.02,
        };
        let mut original = Mixer::new(48_000, 2, 1).unwrap();
        original.play(clip.clone(), 0, 0.9, true).unwrap();
        original.set_reverb(Some(settings)).unwrap();
        original.render(&mut [[0.; 2]; 37]);
        let saved = original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap();
        let reverb = saved.reverb.as_ref().expect("reverb checkpoint");
        assert_eq!(reverb.pre_delay, settings.pre_delay.to_bits());
        assert_eq!(reverb.damping, settings.damping.to_bits());
        let bytes = super::reverb::base64_decode(&reverb.state).unwrap();
        // Delay-only byte length comes from a pre_delay=0, damping=0 control;
        // the pre-delay rings sit immediately after the delay buffers.
        let mut zero = Mixer::new(48_000, 2, 1).unwrap();
        zero.play(clip.clone(), 0, 0.9, true).unwrap();
        zero.set_reverb(Some(ReverbSettings {
            damping: 0.0,
            pre_delay: 0.0,
            ..settings
        }))
        .unwrap();
        zero.render(&mut [[0.; 2]; 37]);
        let zero_saved = zero.checkpoint(|_| Some("pcm-rev-1".into())).unwrap();
        let delay_bytes = super::reverb::base64_decode(&zero_saved.reverb.unwrap().state)
            .unwrap()
            .len();
        assert_eq!(bytes.len(), delay_bytes + 2 * 960 * 4 + 32);
        // A legacy damping-extended state (no pre-delay rings) cannot pair with
        // a pre_delay > 0 wire.
        let mut undelayed = Mixer::new(48_000, 2, 1).unwrap();
        undelayed.play(clip.clone(), 0, 0.9, true).unwrap();
        undelayed
            .set_reverb(Some(ReverbSettings {
                pre_delay: 0.0,
                ..settings
            }))
            .unwrap();
        undelayed.render(&mut [[0.; 2]; 37]);
        let undelayed_saved = undelayed.checkpoint(|_| Some("pcm-rev-1".into())).unwrap();
        let mut legacy = saved.clone();
        legacy.reverb.as_mut().unwrap().state = undelayed_saved.reverb.unwrap().state;
        assert!(legacy.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        // A state with pre-delay rings cannot pair with a pre_delay == 0 wire.
        let mut zero_delay = saved.clone();
        zero_delay.reverb.as_mut().unwrap().pre_delay = 0.0_f32.to_bits();
        assert!(zero_delay.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        for bad_pre_delay in [f32::NAN, -0.1, 0.26] {
            let mut bad = saved.clone();
            bad.reverb.as_mut().unwrap().pre_delay = bad_pre_delay.to_bits();
            assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        }
        for bad_value in [f32::NAN, f32::MAX] {
            let mut corrupted = bytes.clone();
            corrupted[delay_bytes..delay_bytes + 4]
                .copy_from_slice(&bad_value.to_bits().to_le_bytes());
            let mut bad = saved.clone();
            bad.reverb.as_mut().unwrap().state = super::reverb::base64_encode(&corrupted);
            assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        }
        let mut bad = saved.clone();
        bad.reverb.as_mut().unwrap().state =
            super::reverb::base64_encode(&bytes[..bytes.len() - 4]);
        assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        assert_eq!(restored.reverb(), Some(settings));
        for block in 0..120 {
            let mut a = vec![[0.; 2]; [1, 7, 31, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original.checkpoint(|_| Some("pcm-rev-1".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-rev-1".into())).unwrap()
            );
        }
    }

    #[test]
    fn wet_zero_reverb_checkpoint_is_bypass_without_state() {
        let clip = Clip::new(48_000, vec![[0.5; 2]]).unwrap();
        let settings = ReverbSettings {
            rt60_seconds: 0.5,
            wet: 0.0,
            damping: 0.5,
            pre_delay: 0.02,
        };
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        mixer.play(clip.clone(), 0, 1.0, true).unwrap();
        mixer.set_reverb(Some(settings)).unwrap();
        mixer.render(&mut [[0.0; 2]; 16]);
        let saved = mixer.checkpoint(|_| Some("pcm".into())).unwrap();
        let reverb = saved.reverb.as_ref().expect("reverb checkpoint");
        assert_eq!(reverb.state, "");
        let restored = saved.prepare(|_| Some(clip.clone()), 2, 1).unwrap();
        assert_eq!(restored.reverb(), Some(settings));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers ranged continuation, legacy absence, drain tail and tampered range fields"
    )]
    fn voice_range_checkpoint_continuation_legacy_and_tamper() {
        let rate = 48_000_u32;
        let frames: Vec<[f32; 2]> = (0..480)
            .map(|i| {
                let value = (i as f32 * 0.19).sin() * 0.5;
                [value, -value]
            })
            .collect();
        let clip = Clip::new(rate, frames).unwrap();
        let rate_seconds = 1.0 / rate as f32;
        let range = VoiceRange {
            start_seconds: 48.0 * rate_seconds,
            end_seconds: 120.0 * rate_seconds,
        };
        let itd =
            woodworth_itd_seconds(std::f32::consts::FRAC_PI_2, WOODWORTH_HEAD_RADIUS_M, 343.0);
        let configure = |mixer: &mut Mixer, id: VoiceId| {
            mixer.set_voice_lowpass(id, Some(1_500.0)).unwrap();
            mixer.set_voice_itd(id, itd).unwrap();
            mixer.set_voice_head_shadow(id, 0.5).unwrap();
            mixer.set_voice_pinna(id, Some(6_000.0)).unwrap();
            mixer.set_voice_pinna_notch(id, 0.3).unwrap();
        };
        let bits = |frames: &[[f32; 2]]| -> Vec<u32> {
            frames
                .iter()
                .flatten()
                .map(|sample| sample.to_bits())
                .collect()
        };
        let mut original = Mixer::new(rate, 1, 1).unwrap();
        let id = original
            .play_with_range(clip.clone(), 0, 1.0, true, Some(range))
            .unwrap();
        configure(&mut original, id);
        original.render(&mut [[0.0; 2]; 7]);
        let saved = original.checkpoint(|_| Some("pcm".into())).unwrap();
        let voice = saved.voices[0].as_ref().unwrap();
        assert_eq!(voice.range_start_frame, Some(48));
        assert_eq!(voice.range_end_frame, Some(120));
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        let original_range = original.voice_range(id).unwrap();
        let restored_range = restored.voice_range(restored_id).unwrap();
        assert!((original_range.start_seconds - restored_range.start_seconds).abs() < 1e-9);
        assert!((original_range.end_seconds - restored_range.end_seconds).abs() < 1e-9);
        assert_eq!(original.voice_time(id), restored.voice_time(restored_id));
        for block in 0..60 {
            let mut a = vec![[0.0; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(bits(&a), bits(&b), "ranged block {block}");
            assert_eq!(
                original.checkpoint(|_| Some("pcm".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm".into())).unwrap()
            );
        }
        // Legacy/unrestricted checkpoints carry no range fields and restore the
        // exact full-clip voice continuation.
        let mut plain = Mixer::new(rate, 1, 1).unwrap();
        let plain_id = plain.play(clip.clone(), 0, 1.0, true).unwrap();
        configure(&mut plain, plain_id);
        plain.render(&mut [[0.0; 2]; 7]);
        let plain_saved = plain.checkpoint(|_| Some("pcm".into())).unwrap();
        let plain_voice = plain_saved.voices[0].as_ref().unwrap();
        assert_eq!(plain_voice.range_start_frame, None);
        assert_eq!(plain_voice.range_end_frame, None);
        let plain_serial = plain.voice_checkpoint_key(plain_id).unwrap();
        let mut plain_restored = plain_saved.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let plain_restored_id = plain_restored.restored_voice(plain_serial).unwrap();
        assert_eq!(
            plain.voice_time(plain_id),
            plain_restored.voice_time(plain_restored_id)
        );
        for block in 0..40 {
            let mut a = vec![[0.0; 2]; [1, 5, 13][block % 3]];
            let mut b = a.clone();
            plain.render(&mut a);
            plain_restored.render(&mut b);
            assert_eq!(bits(&a), bits(&b), "legacy block {block}");
            assert_eq!(
                plain.checkpoint(|_| Some("pcm".into())).unwrap(),
                plain_restored.checkpoint(|_| Some("pcm".into())).unwrap()
            );
        }
        // Tampered range fields are rejected before a mixer is returned.
        let tamper = |mutate: &dyn Fn(&mut VoiceCheckpoint)| {
            let mut bad = saved.clone();
            mutate(bad.voices[0].as_mut().unwrap());
            assert!(bad.prepare(|_| Some(clip.clone()), 4, 2).is_err());
        };
        tamper(&|v| v.range_start_frame = None);
        tamper(&|v| v.range_end_frame = None);
        tamper(&|v| {
            v.range_start_frame = Some(120);
            v.range_end_frame = Some(48);
        });
        tamper(&|v| {
            v.range_start_frame = Some(0);
            v.range_end_frame = Some(481);
        });
        tamper(&|v| {
            v.range_start_frame = Some(480);
            v.range_end_frame = Some(480);
        });
        tamper(&|v| v.cursor = 47);
        tamper(&|v| v.cursor = 120);
        tamper(&|v| v.cursor = 121);
        // A ranged one-shot mid-ITD-drain checkpoints at the range end and
        // continues its delayed tail bit-exactly; tail/range mismatches reject.
        let click_frames: Vec<[f32; 2]> = (0..8)
            .map(|i| {
                let value = 0.1 + i as f32 * 0.05;
                [value, -value]
            })
            .collect();
        let click = Clip::new(rate, click_frames).unwrap();
        let short = VoiceRange {
            start_seconds: 2.0 * rate_seconds,
            end_seconds: 4.0 * rate_seconds,
        };
        let mut drain = Mixer::new(rate, 1, 1).unwrap();
        let drain_id = drain
            .play_with_range(click.clone(), 0, 1.0, false, Some(short))
            .unwrap();
        drain.set_voice_itd(drain_id, rate_seconds).unwrap();
        let mut first = vec![[0.0; 2]; 2];
        drain.render(&mut first);
        let drain_saved = drain.checkpoint(|_| Some("pcm".into())).unwrap();
        let drain_voice = drain_saved.voices[0].as_ref().unwrap();
        assert_eq!(drain_voice.cursor, 4);
        assert_eq!(drain_voice.tail_frames, 1);
        assert_eq!(drain_voice.range_start_frame, Some(2));
        assert_eq!(drain_voice.range_end_frame, Some(4));
        let drain_serial = drain.voice_checkpoint_key(drain_id).unwrap();
        let mut drain_restored = drain_saved
            .clone()
            .prepare(|_| Some(click.clone()), 4, 2)
            .unwrap();
        let drain_restored_id = drain_restored.restored_voice(drain_serial).unwrap();
        let mut a = vec![[0.0; 2]; 16];
        let mut b = a.clone();
        drain.render(&mut a);
        drain_restored.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        assert_ne!(a[0], [0.0; 2]);
        assert_eq!(drain.voice_time(drain_id), None);
        assert_eq!(drain_restored.voice_time(drain_restored_id), None);
        let drain_tamper = |mutate: &dyn Fn(&mut VoiceCheckpoint)| {
            let mut bad = drain_saved.clone();
            mutate(bad.voices[0].as_mut().unwrap());
            assert!(bad.prepare(|_| Some(click.clone()), 4, 2).is_err());
        };
        drain_tamper(&|v| v.range_end_frame = Some(5));
        drain_tamper(&|v| v.range_start_frame = None);
        drain_tamper(&|v| v.cursor = 3);
        drain_tamper(&|v| v.looping = true);
    }

    #[test]
    fn authored_filter_checkpoint_continues_bit_exactly_and_legacy_strips() {
        let clip = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.4
                        + if i == 0 { 0.4 } else { 0.0 };
                    [x, -x * 0.7]
                })
                .collect(),
        )
        .unwrap();
        let settings = AudioFilterSettings {
            low_pass: Some(LowPassFilterSettings {
                cutoff_hz: 1_500.0,
                resonance: 1.5,
                ..LowPassFilterSettings::default()
            }),
            high_pass: Some(HighPassFilterSettings {
                cutoff_hz: 80.0,
                resonance: 1.0,
            }),
            distortion: Some(DistortionFilterSettings {
                distortion_level: 0.4,
            }),
            chorus: Some(ChorusFilterSettings {
                delay_ms: 12.0,
                rate_hz: 1.7,
                depth: 0.4,
                wet_mix: 0.5,
                dry_mix: 0.7,
                spread_degrees: 90.0,
                ..ChorusFilterSettings::default()
            }),
            echo: Some(EchoFilterSettings {
                delay_ms: 20.0,
                decay_ratio: 0.45,
                wet_mix: 0.5,
                dry_mix: 0.9,
            }),
            reverb_filter: None,
        };
        let bits = |frames: &[[f32; 2]]| -> Vec<u32> {
            frames.iter().flatten().map(|v| v.to_bits()).collect()
        };
        let mut original = Mixer::new(48_000, 2, 1).unwrap();
        let id = original.play(clip.clone(), 0, 1.0, true).unwrap();
        original.set_voice_filters(id, &settings).unwrap();
        original.render(&mut [[0.0; 2]; 777]);
        let saved = original.checkpoint(|_| Some("pcm-filters".into())).unwrap();
        let voice = saved.voices[0].as_ref().unwrap();
        assert!(voice.filters.is_some());
        assert!(voice.filters.as_ref().unwrap().low_pass.is_some());
        assert!(voice.filters.as_ref().unwrap().chorus.is_some());
        assert!(voice.filters.as_ref().unwrap().echo.is_some());
        assert_eq!(voice.filter_tail_frames, 0);
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.voice_filters(restored_id), Some(settings));
        for block in 0..120 {
            let mut a = vec![[0.0; 2]; [1, 7, 31, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(bits(&a), bits(&b), "block {block}");
            assert_eq!(
                original.checkpoint(|_| Some("pcm-filters".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-filters".into())).unwrap()
            );
        }
        // An old wire without filters restores the exact bypass path.
        let mut legacy = saved.clone();
        legacy.voices[0].as_mut().unwrap().filters = None;
        legacy.voices[0].as_mut().unwrap().filter_tail_frames = 0;
        let mut legacy_restored = legacy.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        assert_eq!(
            legacy_restored.voice_filters(legacy_restored.restored_voice(serial).unwrap()),
            Some(AudioFilterSettings::default())
        );
        let mut legacy_out = vec![[0.0; 2]; 128];
        legacy_restored.render(&mut legacy_out);
        assert!(legacy_out.iter().flatten().all(|value| value.is_finite()));
        // A voice without authored filters emits no optional filter/tail fields.
        let mut plain = Mixer::new(48_000, 1, 1).unwrap();
        let plain_id = plain.play(clip.clone(), 0, 1.0, true).unwrap();
        plain.render(&mut [[0.0; 2]; 10]);
        let plain_saved = plain.checkpoint(|_| Some("pcm-filters".into())).unwrap();
        let plain_voice = plain_saved.voices[0].as_ref().unwrap();
        assert_eq!(plain_voice.filters, None);
        assert_eq!(plain_voice.filter_tail_frames, 0);
        let plain_serial = plain.voice_checkpoint_key(plain_id).unwrap();
        let plain_restored = plain_saved.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        assert_eq!(
            plain_restored.voice_filters(plain_restored.restored_voice(plain_serial).unwrap()),
            Some(AudioFilterSettings::default())
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers draining authored-filter checkpoints and corrupt filter/tail state rejection"
    )]
    fn authored_filter_checkpoint_preserves_draining_tail_and_rejects_tamper() {
        let rate = 48_000;
        let mut frames = vec![[0.0; 2]; 480];
        frames[0] = [0.6, -0.4];
        let clip = Clip::new(rate, frames).unwrap();
        let settings = AudioFilterSettings {
            low_pass: Some(LowPassFilterSettings {
                cutoff_hz: 1_200.0,
                resonance: 1.0,
                ..LowPassFilterSettings::default()
            }),
            distortion: Some(DistortionFilterSettings {
                distortion_level: 0.3,
            }),
            chorus: Some(ChorusFilterSettings {
                delay_ms: 8.0,
                rate_hz: 3.0,
                depth: 0.4,
                wet_mix: 0.6,
                dry_mix: 0.8,
                spread_degrees: 45.0,
                ..ChorusFilterSettings::default()
            }),
            echo: Some(EchoFilterSettings {
                delay_ms: 10.0,
                decay_ratio: 0.5,
                wet_mix: 1.0,
                dry_mix: 1.0,
            }),
            high_pass: None,
            reverb_filter: None,
        };
        let bits = |frames: &[[f32; 2]]| -> Vec<u32> {
            frames.iter().flatten().map(|v| v.to_bits()).collect()
        };
        let mut original = Mixer::new(rate, 1, 1).unwrap();
        let id = original.play(clip.clone(), 0, 1.0, false).unwrap();
        original.set_voice_filters(id, &settings).unwrap();
        let mut prefix = vec![[0.0; 2]; 600];
        original.render(&mut prefix);
        let saved = original.checkpoint(|_| Some("pcm-filters".into())).unwrap();
        let voice = saved.voices[0].as_ref().unwrap();
        assert_eq!(voice.tail_frames as usize, settings.tail_frames(rate) - 120);
        assert!(voice.filter_tail_frames > 0);
        assert_eq!(voice.filter_tail_frames, voice.tail_frames);
        assert!(voice.filters.as_ref().unwrap().echo.is_some());
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        for block in 0..80 {
            let mut a = vec![[0.0; 2]; [257, 31, 7, 1][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(bits(&a), bits(&b), "block {block}");
            assert_eq!(
                original.checkpoint(|_| Some("pcm-filters".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-filters".into())).unwrap()
            );
        }
        assert_eq!(original.voice_time(id), None);
        assert_eq!(restored.voice_time(restored_id), None);

        let prepare = |value: &MixerCheckpoint| {
            value
                .clone()
                .prepare(|_| Some(clip.clone()), 4, 2)
                .map(|_| ())
        };
        assert!(prepare(&saved).is_ok());
        let tamper = |mutate: &dyn Fn(&mut VoiceCheckpoint)| {
            let mut bad = saved.clone();
            mutate(bad.voices[0].as_mut().unwrap());
            assert!(prepare(&bad).is_err(), "tamper was accepted");
        };
        tamper(&|v| v.filter_tail_frames = 0);
        tamper(&|v| v.filter_tail_frames = v.tail_frames + 1);
        let max_tail = itd_max_delay_samples(rate) as u32 + settings.tail_frames(rate) as u32;
        tamper(&|v| v.tail_frames = max_tail + 1);
        tamper(&|v| v.tail_frames = 0);
        tamper(&|v| v.filters = None);
        tamper(&|v| v.cursor = 0);
        tamper(&|v| v.looping = true);
        tamper(&|v| {
            v.filters.as_mut().unwrap().echo.as_mut().unwrap().index = 1_000_000;
        });
        tamper(&|v| {
            v.filters.as_mut().unwrap().chorus.as_mut().unwrap().index = 1_000_000;
        });
        tamper(&|v| {
            v.filters.as_mut().unwrap().chorus.as_mut().unwrap().phase = 1.0_f64.to_bits();
        });
        tamper(&|v| {
            v.filters.as_mut().unwrap().chorus.as_mut().unwrap().phase = f64::NAN.to_bits();
        });
        tamper(&|v| {
            v.filters.as_mut().unwrap().echo.as_mut().unwrap().state = "AAAA".into();
        });
        tamper(&|v| {
            v.filters.as_mut().unwrap().echo.as_mut().unwrap().delay_ms = f32::NAN.to_bits();
        });
        tamper(&|v| {
            v.filters
                .as_mut()
                .unwrap()
                .low_pass
                .as_mut()
                .unwrap()
                .cutoff_hz = f32::NEG_INFINITY.to_bits();
        });
        tamper(&|v| {
            v.filters.as_mut().unwrap().low_pass.as_mut().unwrap().state[0][0] =
                f64::INFINITY.to_bits();
        });
        tamper(&|v| {
            v.filters
                .as_mut()
                .unwrap()
                .distortion
                .as_mut()
                .unwrap()
                .distortion_level = 1.5_f32.to_bits();
        });
        {
            let mut bad = saved.clone();
            let echo = bad.voices[0]
                .as_mut()
                .unwrap()
                .filters
                .as_mut()
                .unwrap()
                .echo
                .as_mut()
                .unwrap();
            let mut bytes = crate::reverb::base64_decode(&echo.state).unwrap();
            bytes[0..4].copy_from_slice(&f32::NAN.to_le_bytes());
            echo.state = crate::reverb::base64_encode(&bytes);
            assert!(prepare(&bad).is_err(), "nonfinite echo state accepted");
        }
        {
            let mut bad = saved.clone();
            let echo = bad.voices[0]
                .as_mut()
                .unwrap()
                .filters
                .as_mut()
                .unwrap()
                .echo
                .as_mut()
                .unwrap();
            let mut bytes = crate::reverb::base64_decode(&echo.state).unwrap();
            bytes.pop();
            echo.state = crate::reverb::base64_encode(&bytes);
            assert!(prepare(&bad).is_err(), "short echo state accepted");
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers extended chorus checkpoint roundtrip, legacy defaults, continuation and tamper rejection"
    )]
    fn extended_chorus_checkpoint_roundtrips_continues_and_validates() {
        let rate = 48_000;
        let clip = Clip::new(
            rate,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 310.0 / rate as f32).sin() * 0.35
                        + if i == 0 { 0.3 } else { 0.0 };
                    [x, -x * 0.6]
                })
                .collect(),
        )
        .unwrap();
        let settings = AudioFilterSettings {
            chorus: Some(ChorusFilterSettings {
                delay_ms: 12.0,
                rate_hz: 2.3,
                depth: 0.5,
                wet_mix: 0.4,
                dry_mix: 0.8,
                spread_degrees: 70.0,
                feedback: 0.45,
                wet_mix_2: 0.3,
                wet_mix_3: 0.2,
            }),
            ..AudioFilterSettings::default()
        };
        let mut original = Mixer::new(rate, 1, 1).unwrap();
        let id = original.play(clip.clone(), 0, 0.8, true).unwrap();
        original.set_voice_filters(id, &settings).unwrap();
        original.render(&mut vec![[0.0; 2]; 777]);
        let saved = original.checkpoint(|_| Some("pcm".into())).unwrap();
        let saved_chorus = saved.voices[0]
            .as_ref()
            .unwrap()
            .filters
            .as_ref()
            .unwrap()
            .chorus
            .as_ref()
            .unwrap();
        assert_eq!(f32::from_bits(saved_chorus.feedback), 0.45);
        assert_eq!(f32::from_bits(saved_chorus.wet_mix_2), 0.3);
        assert_eq!(f32::from_bits(saved_chorus.wet_mix_3), 0.2);
        let serial = original.voice_checkpoint_key(id).unwrap();
        let mut restored = saved.clone().prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        let restored_id = restored.restored_voice(serial).unwrap();
        assert_eq!(restored.voice_filters(restored_id), Some(settings.clone()));
        for block in 0..80 {
            let mut a = vec![[0.0; 2]; [257, 31, 7, 1][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            let bits = |frames: &[[f32; 2]]| -> Vec<u32> {
                frames.iter().flatten().map(|v| v.to_bits()).collect()
            };
            assert_eq!(bits(&a), bits(&b), "extended chorus block {block}");
        }
        assert_eq!(
            original.checkpoint(|_| Some("pcm".into())).unwrap(),
            restored.checkpoint(|_| Some("pcm".into())).unwrap()
        );

        // Zero extension fields restore the exact legacy chorus path.
        let legacy = AudioFilterSettings {
            chorus: Some(ChorusFilterSettings {
                feedback: 0.0,
                wet_mix_2: 0.0,
                wet_mix_3: 0.0,
                ..settings.chorus.unwrap()
            }),
            ..AudioFilterSettings::default()
        };
        let mut legacy_mixer = Mixer::new(rate, 1, 1).unwrap();
        let legacy_id = legacy_mixer.play(clip.clone(), 0, 0.8, true).unwrap();
        legacy_mixer.set_voice_filters(legacy_id, &legacy).unwrap();
        legacy_mixer.render(&mut vec![[0.0; 2]; 777]);
        let legacy_saved = legacy_mixer.checkpoint(|_| Some("pcm".into())).unwrap();
        let legacy_chorus = legacy_saved.voices[0]
            .as_ref()
            .unwrap()
            .filters
            .as_ref()
            .unwrap()
            .chorus
            .as_ref()
            .unwrap();
        assert_eq!(legacy_chorus.feedback, 0.0_f32.to_bits());
        assert_eq!(legacy_chorus.wet_mix_2, 0.0_f32.to_bits());
        assert_eq!(legacy_chorus.wet_mix_3, 0.0_f32.to_bits());
        let legacy_restored = legacy_saved.prepare(|_| Some(clip.clone()), 4, 2).unwrap();
        assert_eq!(
            legacy_restored.voice_filters(
                legacy_restored
                    .restored_voice(legacy_mixer.voice_checkpoint_key(legacy_id).unwrap())
                    .unwrap()
            ),
            Some(legacy)
        );

        let tamper = |mutate: &dyn Fn(&mut ChorusFilterCheckpoint)| {
            let mut bad = saved.clone();
            mutate(
                bad.voices[0]
                    .as_mut()
                    .unwrap()
                    .filters
                    .as_mut()
                    .unwrap()
                    .chorus
                    .as_mut()
                    .unwrap(),
            );
            assert!(
                bad.prepare(|_| Some(clip.clone()), 4, 2).is_err(),
                "tampered chorus extension accepted"
            );
        };
        tamper(&|chorus| chorus.feedback = 0.96_f32.to_bits());
        tamper(&|chorus| chorus.feedback = (-0.1_f32).to_bits());
        tamper(&|chorus| chorus.feedback = f32::NAN.to_bits());
        tamper(&|chorus| chorus.wet_mix_2 = 1.01_f32.to_bits());
        tamper(&|chorus| chorus.wet_mix_2 = f32::NAN.to_bits());
        tamper(&|chorus| chorus.wet_mix_3 = (-0.1_f32).to_bits());
        tamper(&|chorus| chorus.wet_mix_3 = f32::INFINITY.to_bits());
    }
}
