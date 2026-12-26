//! Per-voice ITD, head-shadow, pinna and reverb-send controls for [`Mixer`].
//!
//! Split from `lib.rs` to keep its production line count within the source
//! budget. The methods and behaviour are unchanged.
use super::*;

impl Mixer {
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
    /// memory; zero ITD drops the filter). While HRTF is active the delay stage
    /// is bypassed, so setting `0.0` leaves a pending HRTF tail untouched
    /// instead of releasing the voice.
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
            // While HRTF is active the delay stage is bypassed and its flush
            // frames are not needed; only the authored filter and HRTF tails
            // remain.
            let remaining = voice.filter_tail_remaining.saturating_add(
                voice
                    .hrtf
                    .as_ref()
                    .map_or(0, hrtf::HrtfConvolver::tail_samples),
            );
            if voice.tail_remaining > 0 && remaining == 0 {
                // No delayed, filtered or HRTF history remains to emit: cancel
                // silent drain frames and release capacity immediately.
                *slot = None;
                return Ok(());
            }
            voice.itd = 0.0;
            voice.itd_delay = None;
            if voice.tail_remaining > 0 {
                // Only echo/chorus and/or HRTF tails remain; ITD's flush frames
                // are no longer needed.
                voice.tail_remaining = remaining;
            }
        } else {
            match voice.itd_delay.as_mut() {
                Some(delay) => delay.retune(rate, seconds),
                None => voice.itd_delay = Some(ItdDelay::new(rate, seconds)),
            }
            voice.itd = seconds;
            if voice.tail_remaining > 0 {
                voice.tail_remaining = voice.tail_remaining.max(
                    voice
                        .filter_tail_remaining
                        .saturating_add(hrtf::spatial_tail_samples(voice, rate)),
                );
            }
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
}
