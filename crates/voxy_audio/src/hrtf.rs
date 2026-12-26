//! Optional per-voice stereo FIR head-related transfer function (HRTF)
//! convolution.
//!
//! A [`HrtfTaps`] value is a validated pair of finite FIR tap arrays: `1..=32`
//! taps per ear, each `|tap| <= AUDIO_HRTF_TAP_LIMIT`. Taps are applied
//! verbatim (no normalisation and no implied equal-power gain), so a single
//! `[1.0]` tap pair is an exact identity and a left-only `[1.0]` tap pair
//! emits the mono input on the left ear only. Per-ear tap counts may differ:
//! the convolution is causal, `y_ear[n] = sum_k tap_ear[k] * x[n-k]`, and the
//! zero-input tail is `max(left.len(), right.len()) - 1` frames.
//!
//! The convolution input is the mono mix `0.5 * (left + right)`. When a voice
//! has active HRTF taps the FIR **replaces** the analytic interaural time
//! delay, head-shadow, pinna low-pass and pinna-notch stages for that voice.
//! Everything around that cue stage is unchanged: authored filters and the
//! spatial low-pass still run before the FIR, and gain/channel ramps, bus,
//! reverb send, speed/Doppler and dry/wet routing still run after it. A
//! non-looping voice drains `tail_samples()` extra zero-input frames so the
//! last tap is emitted before the voice releases.
//!
//! Activating HRTF starts from an empty input history. Changing taps on an
//! already-active voice retunes the coefficients and preserves the most recent
//! mono input history (it is resized to the new maximum tap count: the newest
//! samples are kept, older slots are zero-filled or dropped). Clearing HRTF
//! drops taps and history and restores the exact legacy bypass. Seeks and
//! range relocations reset the history; enabling looping during a drain keeps
//! it (matching ITD history retention). Checkpoints carry the tap bits and the
//! canonical oldest-to-newest mono history; legacy wires without them restore
//! the exact legacy bypass.
use super::*;
use crate::reverb::{base64_decode, base64_encode};

/// Maximum supported taps per ear.
pub const AUDIO_HRTF_MAX_TAPS: usize = 32;
/// Maximum absolute FIR tap value (`|tap| <= 8.0`).
pub const AUDIO_HRTF_TAP_LIMIT: f32 = 8.0;
/// Magnitude limit for restored input-history samples. Restored clips are
/// bounded to `[-1, 1]` and the authored filter chain is numerically guarded,
/// so legitimate history stays far below this ceiling while corrupted finite
/// states (for example `1e308`) are rejected.
const HRTF_HISTORY_LIMIT: f32 = 1.0e6;

/// Validated stereo FIR HRTF taps for one voice.
///
/// `left` taps feed output channel 0 and `right` taps output channel 1. Both
/// slices are non-empty, at most [`AUDIO_HRTF_MAX_TAPS`] long, finite and
/// bounded by [`AUDIO_HRTF_TAP_LIMIT`]. Taps are never normalised: the
/// authored profile controls absolute per-ear gain.
#[derive(Clone, Debug, PartialEq)]
pub struct HrtfTaps {
    left: Vec<f32>,
    right: Vec<f32>,
}
impl HrtfTaps {
    /// Builds validated HRTF taps.
    /// # Errors
    /// Rejects empty/oversized tap arrays, nonfinite taps or `|tap| > 8.0`.
    pub fn new(left: Vec<f32>, right: Vec<f32>) -> Result<Self, AudioError> {
        Self::validate(&left, &right)?;
        Ok(Self { left, right })
    }
    /// Validates a left/right tap pair without allocating.
    /// # Errors
    /// Rejects empty/oversized tap arrays, nonfinite taps or `|tap| > 8.0`.
    pub fn validate(left: &[f32], right: &[f32]) -> Result<(), AudioError> {
        let valid = |taps: &[f32]| {
            !taps.is_empty()
                && taps.len() <= AUDIO_HRTF_MAX_TAPS
                && taps
                    .iter()
                    .all(|tap| tap.is_finite() && tap.abs() <= AUDIO_HRTF_TAP_LIMIT)
        };
        if valid(left) && valid(right) {
            Ok(())
        } else {
            Err(AudioError::InvalidFormat)
        }
    }
    /// Left-ear (output channel 0) FIR taps.
    #[must_use]
    pub fn left(&self) -> &[f32] {
        &self.left
    }
    /// Right-ear (output channel 1) FIR taps.
    #[must_use]
    pub fn right(&self) -> &[f32] {
        &self.right
    }
    /// Largest per-ear tap count.
    #[must_use]
    pub fn max_taps(&self) -> usize {
        self.left.len().max(self.right.len())
    }
    /// Zero-input frames needed to flush the longest FIR (`max taps - 1`).
    #[must_use]
    pub fn tail_samples(&self) -> usize {
        self.max_taps() - 1
    }
}

/// Per-voice HRTF convolver: tap pair plus the shared mono input-history ring.
#[derive(Clone, Debug)]
pub(crate) struct HrtfConvolver {
    left_taps: Vec<f32>,
    right_taps: Vec<f32>,
    /// Mono input history ring; `history.len() == max(left, right) taps`.
    /// `write` points at the slot holding the newest sample after a write
    /// (and, when read oldest-to-newest, the oldest retained sample).
    history: Vec<f32>,
    write: usize,
}
impl HrtfConvolver {
    /// Creates a convolver with empty (zero) history for fresh taps.
    pub(crate) fn new(taps: HrtfTaps) -> Self {
        let length = taps.max_taps();
        Self {
            left_taps: taps.left,
            right_taps: taps.right,
            history: vec![0.0; length],
            write: 0,
        }
    }
    /// Current taps as a copied [`HrtfTaps`].
    pub(crate) fn taps(&self) -> HrtfTaps {
        HrtfTaps {
            left: self.left_taps.clone(),
            right: self.right_taps.clone(),
        }
    }
    /// Left-ear tap slice (checkpoint serialization).
    pub(crate) fn left_taps(&self) -> &[f32] {
        &self.left_taps
    }
    /// Right-ear tap slice (checkpoint serialization).
    pub(crate) fn right_taps(&self) -> &[f32] {
        &self.right_taps
    }
    /// Zero-input drain frames needed to flush this FIR.
    pub(crate) fn tail_samples(&self) -> usize {
        self.history.len() - 1
    }
    /// Discards the input history and restarts the ring at slot zero.
    pub(crate) fn reset(&mut self) {
        self.history.fill(0.0);
        self.write = 0;
    }
    /// Replaces the taps without discarding the most recent mono input history.
    ///
    /// The history is resized to the new maximum tap count: the newest samples
    /// are kept, older slots are zero-filled (growth) or dropped (shrink),
    /// and the ring restarts at slot zero holding oldest-to-newest order.
    pub(crate) fn retune(&mut self, taps: HrtfTaps) {
        let old_len = self.history.len();
        let new_len = taps.max_taps();
        let mut oldest_to_newest = Vec::with_capacity(old_len);
        for index in 0..old_len {
            oldest_to_newest.push(self.history[(self.write + index) % old_len]);
        }
        let keep = old_len.min(new_len);
        let mut history = vec![0.0; new_len];
        history[new_len - keep..].copy_from_slice(&oldest_to_newest[old_len - keep..]);
        self.left_taps = taps.left;
        self.right_taps = taps.right;
        self.history = history;
        self.write = 0;
    }
    /// Processes one stereo frame: mono mix, causal stereo FIR, ring advance.
    pub(crate) fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        let length = self.history.len();
        let mono = ((f64::from(input[0]) + f64::from(input[1])) * 0.5) as f32;
        self.history[self.write] = mono;
        let mut left = 0.0_f64;
        for (tap_index, &tap) in self.left_taps.iter().enumerate() {
            let index = (self.write + length - tap_index) % length;
            left += f64::from(tap) * f64::from(self.history[index]);
        }
        let mut right = 0.0_f64;
        for (tap_index, &tap) in self.right_taps.iter().enumerate() {
            let index = (self.write + length - tap_index) % length;
            right += f64::from(tap) * f64::from(self.history[index]);
        }
        self.write = (self.write + 1) % length;
        [left as f32, right as f32]
    }
    /// Canonical base64 of the oldest-to-newest mono input history as
    /// little-endian `f32` samples. Rejects nonfinite or oversized history.
    pub(crate) fn checkpoint_state(&self) -> Result<String, AudioError> {
        let length = self.history.len();
        let mut bytes = Vec::with_capacity(length * 4);
        for index in 0..length {
            let value = self.history[(self.write + index) % length];
            if !value.is_finite() || value.abs() > HRTF_HISTORY_LIMIT {
                return Err(AudioError::InvalidFormat);
            }
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        Ok(base64_encode(&bytes))
    }
    /// Rebuilds a convolver from validated tap arrays and canonical
    /// oldest-to-newest history at `write = 0`.
    pub(crate) fn restore(
        left_taps: Vec<f32>,
        right_taps: Vec<f32>,
        state: &str,
    ) -> Result<Self, AudioError> {
        let taps = HrtfTaps::new(left_taps, right_taps)?;
        let length = taps.max_taps();
        let bytes = base64_decode(state)?;
        if bytes.len() != length * 4 {
            return Err(AudioError::InvalidFormat);
        }
        let mut history = Vec::with_capacity(length);
        for chunk in bytes.chunks_exact(4) {
            let value = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            if !value.is_finite() || value.abs() > HRTF_HISTORY_LIMIT {
                return Err(AudioError::InvalidFormat);
            }
            history.push(value);
        }
        Ok(Self {
            left_taps: taps.left,
            right_taps: taps.right,
            history,
            write: 0,
        })
    }
}

impl Mixer {
    /// Installs or clears the optional per-voice FIR HRTF taps.
    ///
    /// `Some(taps)` activates the HRTF cue stage for this voice starting from
    /// empty input history (or, when already active, retunes the coefficients
    /// while preserving the most recent mono input history). While active the
    /// FIR convolution of `0.5 * (left + right)` **replaces** the analytic
    /// ITD/head-shadow/pinna/notch stages for this voice; configured analytic
    /// state is left untouched and resumes if HRTF is cleared. Authored
    /// filters, the spatial low-pass, gain/channel ramps, bus, reverb send and
    /// speed/Doppler are unaffected. `None` clears the taps and history and
    /// restores the exact legacy bypass. A non-looping voice at its clip end
    /// gains `max(taps) - 1` zero-input drain frames (on top of any authored
    /// filter tail) so the FIR tail is emitted before release.
    ///
    /// Changing HRTF during a drain re-arms the remaining drain length:
    /// enabling or retuning extends it to cover the new FIR tail, clearing
    /// drops the HRTF drain and releases the voice immediately when no other
    /// tail remains. Enabling looping during a drain keeps the history.
    /// # Errors
    /// Rejects foreign, stopped or finished voices (invalid taps cannot be
    /// constructed through [`HrtfTaps::new`]).
    pub fn set_voice_hrtf(
        &mut self,
        id: VoiceId,
        taps: Option<HrtfTaps>,
    ) -> Result<(), AudioError> {
        let rate = self.rate;
        let slot = self
            .voices
            .iter_mut()
            .find(|slot| slot.as_ref().is_some_and(|v| v.id == id))
            .ok_or(AudioError::InvalidVoice)?;
        let voice = slot.as_mut().ok_or(AudioError::InvalidVoice)?;
        let mut cleared = false;
        match taps {
            Some(taps) => match voice.hrtf.as_mut() {
                Some(convolver) => convolver.retune(taps),
                None => voice.hrtf = Some(HrtfConvolver::new(taps)),
            },
            None => {
                if voice.hrtf.is_none() {
                    return Ok(());
                }
                voice.hrtf = None;
                cleared = true;
            }
        }
        if voice.tail_remaining > 0 {
            let remaining = voice
                .filter_tail_remaining
                .saturating_add(spatial_tail_samples(voice, rate));
            if cleared {
                if remaining == 0 {
                    *slot = None;
                    return Ok(());
                }
                voice.tail_remaining = remaining;
            } else {
                voice.tail_remaining = voice.tail_remaining.max(remaining);
            }
        }
        Ok(())
    }
    /// Active HRTF taps of a playing voice, or `None` when bypassed or for an
    /// unknown/stopped voice. Mirrors [`Self::set_voice_hrtf`].
    #[must_use]
    pub fn voice_hrtf(&self, id: VoiceId) -> Option<HrtfTaps> {
        self.voices
            .iter()
            .flatten()
            .find(|v| v.id == id)
            .and_then(|v| v.hrtf.as_ref().map(HrtfConvolver::taps))
    }
}

/// Zero-input frames still needed after the clip ends for the active spatial
/// cue stage. HRTF bypasses the analytic delay/shadow/pinna stages, so while it
/// is active only its own FIR tail counts; otherwise the ITD lagging-ear flush
/// is counted exactly as before.
pub(crate) fn spatial_tail_samples(voice: &Voice, rate: u32) -> usize {
    if let Some(hrtf) = voice.hrtf.as_ref() {
        hrtf.tail_samples()
    } else if voice.itd_delay.is_some() {
        itd_tail_samples(voice.itd, rate)
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(frames: Vec<[f32; 2]>) -> Clip {
        Clip::new(48_000, frames).unwrap()
    }
    fn taps(left: &[f32], right: &[f32]) -> HrtfTaps {
        HrtfTaps::new(left.to_vec(), right.to_vec()).unwrap()
    }
    fn output_bits(output: &[[f32; 2]]) -> Vec<u32> {
        output
            .iter()
            .flatten()
            .map(|value| value.to_bits())
            .collect()
    }
    fn tone_clip(frames: usize) -> Clip {
        clip(
            (0..frames)
                .map(|i| {
                    let sample = (i as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.5;
                    [sample, sample]
                })
                .collect(),
        )
    }

    #[test]
    fn hrtf_taps_validate_bounds_and_voice_getters() {
        assert!(HrtfTaps::new(vec![], vec![1.0]).is_err());
        assert!(HrtfTaps::new(vec![1.0], vec![]).is_err());
        assert!(HrtfTaps::new(vec![0.0; 33], vec![1.0]).is_err());
        assert!(HrtfTaps::new(vec![0.0; 32], vec![0.0; 32]).is_ok());
        assert!(HrtfTaps::new(vec![f32::NAN], vec![1.0]).is_err());
        assert!(HrtfTaps::new(vec![f32::INFINITY], vec![1.0]).is_err());
        assert!(HrtfTaps::new(vec![8.0001], vec![1.0]).is_err());
        assert!(HrtfTaps::new(vec![-8.0001], vec![1.0]).is_err());
        let boundary = HrtfTaps::new(vec![8.0], vec![-8.0]).unwrap();
        assert_eq!(boundary.left(), &[8.0]);
        assert_eq!(boundary.right(), &[-8.0]);
        assert_eq!(boundary.max_taps(), 1);
        assert_eq!(boundary.tail_samples(), 0);

        let asymmetric = taps(&[0.5, 0.25], &[0.125]);
        assert_eq!(asymmetric.left(), &[0.5, 0.25]);
        assert_eq!(asymmetric.right(), &[0.125]);
        assert_eq!(asymmetric.max_taps(), 2);
        assert_eq!(asymmetric.tail_samples(), 1);

        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(clip(vec![[0.1, 0.1]; 4]), 0, 1.0, true).unwrap();
        assert_eq!(mixer.voice_hrtf(id), None);
        mixer.set_voice_hrtf(id, Some(asymmetric.clone())).unwrap();
        assert_eq!(mixer.voice_hrtf(id), Some(asymmetric));
        mixer.set_voice_hrtf(id, None).unwrap();
        assert_eq!(mixer.voice_hrtf(id), None);
        assert_eq!(mixer.set_voice_hrtf(id, None), Ok(()));
        assert_eq!(mixer.voice_hrtf(id), None);
        let foreign = Mixer::new(48_000, 1, 1)
            .unwrap()
            .play(clip(vec![[0.1, 0.1]; 4]), 0, 1.0, true)
            .unwrap();
        assert_eq!(
            mixer.set_voice_hrtf(foreign, Some(taps(&[1.0], &[1.0]))),
            Err(AudioError::InvalidVoice)
        );
        assert_eq!(mixer.voice_hrtf(foreign), None);
    }

    #[test]
    fn hrtf_impulse_is_causal_per_ear_and_replaces_analytic_cues() {
        let mut frames = vec![[0.0; 2]; 8];
        frames[0] = [1.0, 1.0];
        let impulse = clip(frames);
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(impulse.clone(), 0, 1.0, true).unwrap();
        // Analytic cues are configured first; an active HRTF must replace all
        // of them (no delay, head-shadow filtering or pinna low-pass).
        mixer.set_voice_itd(id, 0.0005).unwrap();
        mixer.set_voice_head_shadow(id, 1.0).unwrap();
        mixer.set_voice_pinna(id, Some(1_000.0)).unwrap();
        mixer.set_voice_pinna_notch(id, 0.5).unwrap();
        mixer
            .set_voice_hrtf(id, Some(taps(&[1.0], &[0.0, 0.5])))
            .unwrap();
        let mut out = [[0.0; 2]; 4];
        mixer.render(&mut out);
        assert_eq!(out[0], [1.0, 0.0]);
        assert_eq!(out[1], [0.0, 0.5]);
        assert_eq!(out[2], [0.0, 0.0]);
        assert_eq!(out[3], [0.0, 0.0]);

        // Clearing HRTF restores the analytic cue chain (the configured ITD
        // delays the left ear by a rounded sample delay at 48 kHz).
        mixer.set_voice_hrtf(id, None).unwrap();
        mixer.seek_frame(id, 0).unwrap();
        let mut analytic = [[0.0; 2]; 4];
        mixer.render(&mut analytic);
        assert_ne!(analytic, out);
        assert!(analytic[0][0] < 0.01);
        assert!(analytic[0][1] > 0.01);
    }

    #[test]
    fn hrtf_mono_mix_and_per_ear_tap_lengths() {
        // A left-only stereo impulse is mono-mixed to 0.5 before the FIR.
        let mut frames = vec![[0.0; 2]; 6];
        frames[0] = [1.0, 0.0];
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(clip(frames), 0, 1.0, true).unwrap();
        mixer
            .set_voice_hrtf(id, Some(taps(&[1.0, 0.5], &[0.25, 0.5, 0.25])))
            .unwrap();
        let mut out = [[0.0; 2]; 4];
        mixer.render(&mut out);
        assert_eq!(out[0], [0.5, 0.125]);
        assert_eq!(out[1], [0.25, 0.25]);
        assert_eq!(out[2], [0.0, 0.125]);
        assert_eq!(out[3], [0.0, 0.0]);
    }

    #[test]
    fn hrtf_tail_drains_non_looping_voice_for_fir_length() {
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(clip(vec![[0.5, 0.5]]), 0, 1.0, false).unwrap();
        mixer
            .set_voice_hrtf(id, Some(taps(&[1.0, 0.25], &[0.0, 0.5, 0.25])))
            .unwrap();
        let mut out = [[0.0; 2]; 6];
        mixer.render(&mut out);
        assert_eq!(out[0], [0.5, 0.0]);
        assert_eq!(out[1], [0.125, 0.25]);
        assert_eq!(out[2], [0.0, 0.125]);
        assert!(out[3..].iter().all(|frame| *frame == [0.0, 0.0]));
        assert_eq!(mixer.voice_time(id), None);

        // A 32-tap FIR drains exactly 31 zero-input frames after the clip.
        let mut wide = Mixer::new(48_000, 1, 1).unwrap();
        let wide_id = wide.play(clip(vec![[0.25, 0.25]]), 0, 1.0, false).unwrap();
        wide.set_voice_hrtf(
            wide_id,
            Some(HrtfTaps::new(vec![1.0; 32], vec![1.0; 32]).unwrap()),
        )
        .unwrap();
        let mut first = [[0.0; 2]; 31];
        wide.render(&mut first);
        assert!(wide.voice_time(wide_id).is_some());
        assert_eq!(first[30], [0.25, 0.25]);
        let mut last = [[0.0; 2]; 1];
        wide.render(&mut last);
        assert_eq!(last[0], [0.25, 0.25]);
        assert_eq!(wide.voice_time(wide_id), None);
        // A further frame is silent: the voice already released.
        let mut after = [[0.7; 2]; 1];
        wide.render(&mut after);
        assert_eq!(after[0], [0.0, 0.0]);
    }

    #[test]
    fn hrtf_history_resets_on_seek_and_retune_preserves_recent_input() {
        let ramp = clip(vec![[0.1, 0.1], [0.2, 0.2], [0.3, 0.3], [0.4, 0.4]]);
        // A one-sample delayed tap starts from empty history: the first frame
        // emits silence, the second uses frame 0.
        let delayed = taps(&[0.0, 1.0], &[0.0, 1.0]);
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(ramp.clone(), 0, 1.0, true).unwrap();
        mixer.set_voice_hrtf(id, Some(delayed.clone())).unwrap();
        let mut first = [[0.0; 2]; 2];
        mixer.render(&mut first);
        assert_eq!(first, [[0.0, 0.0], [0.1, 0.1]]);
        // Seek is a discontinuity: HRTF keeps its taps but clears history, so
        // the post-seek output matches a freshly started voice.
        mixer.seek_frame(id, 0).unwrap();
        let mut after_seek = [[0.0; 2]; 2];
        mixer.render(&mut after_seek);
        assert_eq!(after_seek, first);
        assert_eq!(mixer.voice_hrtf(id), Some(delayed.clone()));

        // Retuning from a one-tap to a two-tap filter keeps the most recent
        // mono input: the one-sample-delayed tap reads the previous frame.
        let mut retune = Mixer::new(48_000, 1, 1).unwrap();
        let rid = retune.play(ramp.clone(), 0, 1.0, true).unwrap();
        retune
            .set_voice_hrtf(rid, Some(taps(&[1.0], &[1.0])))
            .unwrap();
        let mut two = [[0.0; 2]; 2];
        retune.render(&mut two);
        assert_eq!(two, [[0.1, 0.1], [0.2, 0.2]]);
        retune
            .set_voice_hrtf(rid, Some(taps(&[0.0, 1.0], &[0.0, 1.0])))
            .unwrap();
        let mut retuned = [[0.0; 2]; 1];
        retune.render(&mut retuned);
        assert_eq!(retuned, [[0.2, 0.2]]);

        // Activation from bypass starts from empty history (no pre-activation
        // mono samples are reused).
        let mut activation = Mixer::new(48_000, 1, 1).unwrap();
        let aid = activation.play(ramp.clone(), 0, 1.0, true).unwrap();
        let mut warmup = [[0.0; 2]; 2];
        activation.render(&mut warmup);
        activation.set_voice_hrtf(aid, Some(delayed)).unwrap();
        let mut started = [[0.0; 2]; 1];
        activation.render(&mut started);
        assert_eq!(started, [[0.0, 0.0]]);

        // Clearing and re-applying the same taps also starts empty.
        activation.set_voice_hrtf(aid, None).unwrap();
        activation
            .set_voice_hrtf(aid, Some(taps(&[0.0, 1.0], &[0.0, 1.0])))
            .unwrap();
        let mut rearmed = [[0.0; 2]; 1];
        activation.render(&mut rearmed);
        assert_eq!(rearmed, [[0.0, 0.0]]);
    }

    #[test]
    fn hrtf_drain_rearms_on_retune_and_clears_with_release() {
        let one = clip(vec![[1.0, 1.0]]);
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let id = mixer.play(one.clone(), 0, 1.0, false).unwrap();
        mixer
            .set_voice_hrtf(id, Some(taps(&[1.0, 0.5], &[1.0])))
            .unwrap();
        let mut out = [[0.0; 2]; 1];
        mixer.render(&mut out);
        assert_eq!(out[0], [1.0, 1.0]);
        assert!(mixer.voice_time(id).is_some());
        // A longer tap pair during the drain extends it to cover the new FIR
        // tail while keeping the recent input history.
        mixer
            .set_voice_hrtf(id, Some(taps(&[1.0, 0.25, 0.25], &[1.0])))
            .unwrap();
        let mut tail = [[0.0; 2]; 3];
        mixer.render(&mut tail);
        assert_eq!(tail[0][0], 0.25);
        assert_eq!(tail[1][0], 0.25);
        assert_eq!(tail[2], [0.0, 0.0]);
        assert_eq!(mixer.voice_time(id), None);

        // Clearing HRTF while only its FIR tail remains releases the voice.
        let mut clearing = Mixer::new(48_000, 1, 1).unwrap();
        let cid = clearing.play(one, 0, 1.0, false).unwrap();
        clearing
            .set_voice_hrtf(cid, Some(taps(&[1.0, 0.5], &[1.0])))
            .unwrap();
        let mut first = [[0.0; 2]; 1];
        clearing.render(&mut first);
        assert!(clearing.voice_time(cid).is_some());
        clearing.set_voice_hrtf(cid, None).unwrap();
        assert_eq!(clearing.voice_time(cid), None);
        let mut silent = [[0.7; 2]; 1];
        clearing.render(&mut silent);
        assert_eq!(silent[0], [0.0, 0.0]);
    }

    #[test]
    fn hrtf_composes_with_gain_bus_and_scaled_render() {
        let mut frames = vec![[0.0; 2]; 4];
        frames[0] = [1.0, 1.0];
        let impulse = clip(frames);
        let mut mixer = Mixer::new(48_000, 1, 2).unwrap();
        let id = mixer.play(impulse.clone(), 1, 0.5, true).unwrap();
        mixer.set_bus_gain(1, 0.5).unwrap();
        mixer
            .set_voice_hrtf(id, Some(taps(&[1.0], &[0.5])))
            .unwrap();
        let mut out = [[0.0; 2]; 1];
        mixer.render_scaled(&mut out, |_| 0.5);
        // 0.5 voice gain × 0.5 bus gain × 0.5 render scale = 0.125 per tap.
        assert_eq!(out[0], [0.125, 0.0625]);
        let mut unscaled = [[0.0; 2]; 1];
        mixer.render(&mut unscaled);
        assert_eq!(unscaled[0], [0.0, 0.0]);
    }

    #[test]
    fn hrtf_checkpoint_continues_bit_exactly_and_rejects_tamper() {
        let source = tone_clip(480);
        let mut original = Mixer::new(48_000, 1, 1).unwrap();
        let id = original.play(source.clone(), 0, 0.9, true).unwrap();
        original
            .set_voice_hrtf(id, Some(taps(&[0.8, 0.2, -0.1], &[0.3, 0.6, 0.05])))
            .unwrap();
        let mut prefix = [[0.0; 2]; 37];
        original.render(&mut prefix);
        let saved = original.checkpoint(|_| Some("pcm-rev".into())).unwrap();
        let voice = saved.voices[0].as_ref().unwrap();
        assert_eq!(voice.hrtf_left_taps.as_ref().unwrap().len(), 3);
        assert_eq!(voice.hrtf_right_taps.as_ref().unwrap().len(), 3);
        assert!(
            voice
                .hrtf_state
                .as_deref()
                .is_some_and(|state| !state.is_empty())
        );
        let mut restored = saved
            .clone()
            .prepare(|_| Some(source.clone()), 2, 1)
            .unwrap();
        let restored_id = restored.restored_voice(1).unwrap();
        assert_eq!(restored.voice_hrtf(restored_id), original.voice_hrtf(id));
        assert_eq!(
            restored.checkpoint(|_| Some("pcm-rev".into())).unwrap(),
            saved
        );
        for block in 0..120 {
            let mut a = vec![[0.0; 2]; [1, 7, 31, 0][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(output_bits(&a), output_bits(&b));
            assert_eq!(
                original.checkpoint(|_| Some("pcm-rev".into())).unwrap(),
                restored.checkpoint(|_| Some("pcm-rev".into())).unwrap()
            );
        }

        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().hrtf_left_taps = Some(Vec::new());
        assert!(bad.prepare(|_| Some(source.clone()), 2, 1).is_err());
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().hrtf_left_taps = Some(vec![0; 33]);
        assert!(bad.prepare(|_| Some(source.clone()), 2, 1).is_err());
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().hrtf_right_taps =
            Some(vec![f32::NAN.to_bits(), 0.5_f32.to_bits()]);
        assert!(bad.prepare(|_| Some(source.clone()), 2, 1).is_err());
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().hrtf_left_taps = Some(vec![8.5_f32.to_bits()]);
        assert!(bad.prepare(|_| Some(source.clone()), 2, 1).is_err());
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().hrtf_state = None;
        assert!(bad.prepare(|_| Some(source.clone()), 2, 1).is_err());
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().hrtf_right_taps = None;
        assert!(bad.prepare(|_| Some(source.clone()), 2, 1).is_err());
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().hrtf_state = Some("!!!not-base64!!!".into());
        assert!(bad.prepare(|_| Some(source.clone()), 2, 1).is_err());
        let mut bad = saved.clone();
        bad.voices[0].as_mut().unwrap().hrtf_state = Some(base64_encode(&[0u8; 4]));
        assert!(bad.prepare(|_| Some(source.clone()), 2, 1).is_err());

        // Stripping the optional HRTF fields restores the exact legacy bypass.
        let mut legacy = saved;
        let voice = legacy.voices[0].as_mut().unwrap();
        voice.hrtf_left_taps = None;
        voice.hrtf_right_taps = None;
        voice.hrtf_state = None;
        let restored_legacy = legacy.prepare(|_| Some(source.clone()), 2, 1).unwrap();
        let legacy_id = restored_legacy.restored_voice(1).unwrap();
        assert_eq!(restored_legacy.voice_hrtf(legacy_id), None);
        let legacy_saved = restored_legacy
            .checkpoint(|_| Some("pcm-rev".into()))
            .unwrap();
        let legacy_voice = legacy_saved.voices[0].as_ref().unwrap();
        assert!(legacy_voice.hrtf_left_taps.is_none());
        assert!(legacy_voice.hrtf_right_taps.is_none());
        assert!(legacy_voice.hrtf_state.is_none());
    }

    #[test]
    fn hrtf_checkpoint_preserves_pending_fir_tail() {
        let mut original = Mixer::new(48_000, 1, 1).unwrap();
        let id = original
            .play(clip(vec![[0.5, 0.5]]), 0, 1.0, false)
            .unwrap();
        original
            .set_voice_hrtf(id, Some(taps(&[1.0, 0.5, 0.25], &[1.0])))
            .unwrap();
        let mut prefix = [[0.0; 2]; 1];
        original.render(&mut prefix);
        let saved = original.checkpoint(|_| Some("pcm-rev".into())).unwrap();
        let voice = saved.voices[0].as_ref().unwrap();
        assert_eq!(voice.tail_frames, 2);
        assert_eq!(voice.hrtf_state.as_deref().map(str::len), Some(16));
        let mut restored = saved
            .clone()
            .prepare(|_| Some(clip(vec![[0.5, 0.5]])), 2, 1)
            .unwrap();
        let restored_id = restored.restored_voice(1).unwrap();
        let mut a = [[0.0; 2]; 4];
        let mut b = [[0.0; 2]; 4];
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(output_bits(&a), output_bits(&b));
        assert_eq!(a[0][0], 0.25);
        assert_eq!(a[1][0], 0.125);
        assert_eq!(a[2], [0.0, 0.0]);
        assert_eq!(restored.voice_time(restored_id), None);

        // A tail without any ITD/filter/HRTF source is still rejected.
        let mut bad = saved.clone();
        let voice = bad.voices[0].as_mut().unwrap();
        voice.hrtf_left_taps = None;
        voice.hrtf_right_taps = None;
        voice.hrtf_state = None;
        assert!(bad.prepare(|_| Some(clip(vec![[0.5, 0.5]])), 2, 1).is_err());
    }
}
