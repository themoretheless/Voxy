//! Playable absolute-time sub-range of a mixer clip.

use crate::AudioError;

/// Maximum authored/queried sub-range end in seconds (24 hours). Keeps ranges
/// finite and bounded before they are checked against the actual clip duration.
pub const VOICE_RANGE_MAX_SECONDS: f32 = 86_400.0;
/// Playable sub-range of a mixer [`Clip`] expressed in absolute clip seconds.
///
/// A range is valid when both endpoints are finite, `0 <= start_seconds <
/// end_seconds <= VOICE_RANGE_MAX_SECONDS`, and the range fits inside the clip
/// duration. Endpoints map to the nearest absolute frame at the mixer rate
/// (rounded), with the end clamped to the clip end within the small f32 rounding
/// tolerance documented on [`Self::frame_bounds`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceRange {
    pub start_seconds: f32,
    pub end_seconds: f32,
}
impl VoiceRange {
    /// Whether both endpoints are finite/bounded and ordered (`0 <= start < end <= max`).
    #[must_use]
    pub fn valid(&self) -> bool {
        self.start_seconds.is_finite()
            && self.end_seconds.is_finite()
            && self.start_seconds >= 0.0
            && self.end_seconds > self.start_seconds
            && self.end_seconds <= VOICE_RANGE_MAX_SECONDS
    }
    /// Converts the range to absolute frame bounds `[start, end)` at `rate` for a
    /// clip with `frame_count` frames. Endpoints round to the nearest frame so
    /// frame-aligned f32 seconds stay aligned; an f32 duration-rounding tolerance
    /// of `1e-3 + frame_count * 1e-6` frames is clamped to the clip end. Rejects
    /// nonpositive rate/empty clips, invalid endpoints, ranges starting at/past
    /// the clip end, ranges extending past that tolerance beyond the clip end,
    /// and ranges that round to zero playable frames.
    /// # Errors
    /// Rejects malformed, nonfinite, reversed, zero-length or out-of-clip ranges.
    pub fn frame_bounds(
        &self,
        rate: u32,
        frame_count: usize,
    ) -> Result<(usize, usize), AudioError> {
        if rate == 0 || frame_count == 0 || !self.valid() {
            return Err(AudioError::InvalidFormat);
        }
        let rate_frames = f64::from(rate);
        let max_frames = frame_count as f64;
        let start_frames = f64::from(self.start_seconds) * rate_frames;
        let end_frames = f64::from(self.end_seconds) * rate_frames;
        let tolerance = 1.0e-3 + max_frames * 1.0e-6;
        if start_frames < 0.0 || start_frames >= max_frames || end_frames > max_frames + tolerance {
            return Err(AudioError::InvalidFormat);
        }
        let start = start_frames.round() as usize;
        let end = end_frames.min(max_frames).round() as usize;
        if start >= end {
            return Err(AudioError::InvalidFormat);
        }
        Ok((start, end))
    }
}
