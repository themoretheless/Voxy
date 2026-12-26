//! Loop-boundary clip handoff support for AudioRandomContainer playback.
//!
//! [`Mixer::voice_loop_wraps`] reports how many times a looping voice wrapped
//! its cursor; [`Mixer::set_voice_clip`] swaps the clip of a live voice in
//! place at that boundary (cursor and sub-sample fraction reset to the new
//! playable start, filter/spatial state retained). The scene audio runtime
//! uses both to select and install a new variant at each loop wrap without
//! tearing down the voice. Legacy callers that never use these methods keep
//! the exact historical output; the only addition to the per-frame path is the
//! `loop_wraps` counter increment at a loop wrap.

use super::*;

impl Mixer {
    /// Number of loop wraps a playing voice has completed.
    ///
    /// Counts cursor wraps from the playable end back to the playable start
    /// (including ranged voices wrapping at the range end). Zero before the
    /// first wrap and for one-shots; restored checkpoints start from zero.
    /// `None` for foreign, stopped or finished voices.
    #[must_use]
    pub fn voice_loop_wraps(&self, id: VoiceId) -> Option<u64> {
        self.voices
            .iter()
            .flatten()
            .find(|voice| voice.id == id)
            .map(|voice| voice.loop_wraps)
    }

    /// Replaces the clip of a playing voice for a loop-boundary variant handoff.
    ///
    /// The new clip must match the mixer sample rate and `range` (absolute clip
    /// seconds, `None` for unrestricted playback) must fit its duration. The
    /// cursor resets to the new playable start and the sub-sample fraction to
    /// zero; filter, ITD, head-shadow, pinna and authored filter histories are
    /// retained so the variant change is continuous rather than a new voice.
    /// Low-pass/ITD/head-shadow/pinna settings and gain ramps are untouched.
    /// A pending one-shot drain tail is cancelled (the new clip restarts).
    ///
    /// Legacy callers that never call this method are unaffected.
    /// # Errors
    /// Rejects sample-rate mismatches, invalid/out-of-clip ranges and foreign,
    /// stopped or finished voices, leaving a valid voice unchanged.
    pub fn set_voice_clip(
        &mut self,
        id: VoiceId,
        clip: Clip,
        range: Option<VoiceRange>,
    ) -> Result<(), AudioError> {
        if clip.rate != self.rate || range.is_some_and(|range| !range.valid()) {
            return Err(AudioError::InvalidFormat);
        }
        let range = range
            .map(|range| {
                range
                    .frame_bounds(self.rate, clip.frame_count())
                    .map(|(start, end)| SampleRange { start, end })
            })
            .transpose()?;
        let voice = self
            .voices
            .iter_mut()
            .flatten()
            .find(|voice| voice.id == id)
            .ok_or(AudioError::InvalidVoice)?;
        voice.clip = clip;
        voice.range = range;
        voice.cursor = range.map_or(0, |range| range.start);
        voice.fraction = 0.0;
        voice.tail_remaining = 0;
        voice.filter_tail_remaining = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(frames: &[[f32; 2]]) -> Clip {
        Clip::new(48_000, frames.to_vec()).unwrap()
    }

    #[test]
    fn loop_wraps_counter_and_voice_clip_handoff_are_exact_at_the_boundary() {
        let mut mixer = Mixer::new(48_000, 1, 1).unwrap();
        let first = clip(&[[0.25; 2]; 2]);
        let second = clip(&[[0.5; 2]; 3]);
        let id = mixer.play(first, 0, 1.0, true).unwrap();
        assert_eq!(mixer.voice_loop_wraps(id), Some(0));
        let mut out = vec![[0.0; 2]; 2];
        mixer.render(&mut out);
        assert_eq!(out, vec![[0.25; 2]; 2]);
        assert_eq!(mixer.voice_loop_wraps(id), Some(1));
        // Installing the next variant resets the cursor to the new clip start
        // while keeping the same voice and its loop-wrap history.
        mixer.set_voice_clip(id, second.clone(), None).unwrap();
        assert_eq!(mixer.voice_clip_frames(id), Some(3));
        assert_eq!(mixer.voice_time(id), Some(0.0));
        assert_eq!(mixer.voice_loop_wraps(id), Some(1));
        let mut out = vec![[0.0; 2]; 3];
        mixer.render(&mut out);
        assert_eq!(out, vec![[0.5; 2]; 3]);
        assert_eq!(mixer.voice_loop_wraps(id), Some(2));
        assert_eq!(mixer.looping(id), Some(true));
        assert_eq!(mixer.paused(id), Some(false));

        // A one-shot never wraps and releases after its last frame.
        let mut one_shot = Mixer::new(48_000, 1, 1).unwrap();
        let short = clip(&[[0.125; 2]; 3]);
        let once = one_shot.play(short, 0, 1.0, false).unwrap();
        one_shot.render(&mut [[0.0; 2]; 1]);
        assert_eq!(one_shot.voice_loop_wraps(once), Some(0));
    }

    #[test]
    fn set_voice_clip_validates_rate_range_and_identity_without_mutation() {
        let mut mixer = Mixer::new(48_000, 2, 1).unwrap();
        let original = clip(&[[0.25; 2]; 4]);
        let id = mixer.play(original.clone(), 0, 1.0, true).unwrap();
        mixer.render(&mut [[0.0; 2]; 2]);

        let wrong_rate = Clip::new(24_000, vec![[0.5; 2]; 3]).unwrap();
        assert_eq!(
            mixer.set_voice_clip(id, wrong_rate, None),
            Err(AudioError::InvalidFormat)
        );
        let replacement = clip(&[[0.5; 2]; 3]);
        let invalid_range = VoiceRange {
            start_seconds: 0.0,
            end_seconds: 10.0,
        };
        assert_eq!(
            mixer.set_voice_clip(id, replacement.clone(), Some(invalid_range)),
            Err(AudioError::InvalidFormat)
        );
        // Failed attempts leave the voice cursor, clip and counters untouched.
        assert_eq!(mixer.voice_clip_frames(id), Some(4));
        assert_eq!(mixer.voice_loop_wraps(id), Some(0));
        assert!(mixer.voice_time(id).unwrap() > 0.0);

        // Foreign/stopped voices are rejected.
        let mut other = Mixer::new(48_000, 1, 1).unwrap();
        let foreign = other.play(original.clone(), 0, 1.0, true).unwrap();
        assert_eq!(
            mixer.set_voice_clip(foreign, replacement.clone(), None),
            Err(AudioError::InvalidVoice)
        );
        mixer.stop(id).unwrap();
        assert_eq!(mixer.voice_loop_wraps(id), None);
        assert_eq!(
            mixer.set_voice_clip(id, replacement, None),
            Err(AudioError::InvalidVoice)
        );
    }

    #[test]
    fn ranged_loop_wraps_count_at_the_range_end_and_handoff_reapplies_the_range() {
        let mut mixer = Mixer::new(4, 1, 1).unwrap();
        // 4 frames at rate 4: frames [0..4]. Range 0.25..0.75 s is frames 1..3.
        let first = Clip::new(4, vec![[0.1; 2], [0.2; 2], [0.3; 2], [0.4; 2]]).unwrap();
        let range = VoiceRange {
            start_seconds: 0.25,
            end_seconds: 0.75,
        };
        let id = mixer
            .play_with_range(first, 0, 1.0, true, Some(range))
            .unwrap();
        let mut out = vec![[0.0; 2]; 2];
        mixer.render(&mut out);
        assert_eq!(out, vec![[0.2; 2], [0.3; 2]]);
        assert_eq!(mixer.voice_loop_wraps(id), Some(1));
        let second = Clip::new(4, vec![[0.5; 2]; 4]).unwrap();
        mixer.set_voice_clip(id, second, Some(range)).unwrap();
        assert_eq!(mixer.voice_range(id), Some(range));
        assert_eq!(mixer.voice_time(id), Some(0.25));
        let mut out = vec![[0.0; 2]; 2];
        mixer.render(&mut out);
        assert_eq!(out, vec![[0.5; 2]; 2]);
        assert_eq!(mixer.voice_loop_wraps(id), Some(2));
    }
}
