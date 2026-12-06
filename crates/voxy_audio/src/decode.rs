//! Bounded compressed-audio decoding into mixer PCM.
//!
//! The mixer owns already-decoded immutable stereo PCM. Container parsing and
//! codec work stay in this adapter so the mixer remains allocation-free during
//! rendering. Supported containers are OGG/Vorbis, MP3, FLAC and WAV/PCM.
//! Multichannel streams are rejected explicitly instead of being silently
//! folded, because this API does not inspect a container-specific channel map.
use crate::{AudioError, Clip};
use symphonia::core::audio::{AudioBuffer, Signal};
use symphonia::core::codecs::{
    CODEC_TYPE_FLAC, CODEC_TYPE_MP3, CODEC_TYPE_NULL, CODEC_TYPE_VORBIS, DecoderOptions,
};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Hard bounds applied before and during decoding. A caller may lower these
/// but every limit must stay positive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeLimits {
    pub max_input_bytes: usize,
    pub max_frames: usize,
    pub max_sample_rate: u32,
}

impl Default for DecodeLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: 8 * 1024 * 1024,
            max_frames: 480_000,
            max_sample_rate: 192_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioCodec {
    Wav,
    Mp3,
    Vorbis,
    Flac,
    Other,
}

impl AudioCodec {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
            Self::Vorbis => "vorbis",
            Self::Flac => "flac",
            Self::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioDecodeError {
    EmptyInput,
    InputTooLarge,
    UnsupportedFormat,
    UnsupportedCodec,
    NoAudioTrack,
    UnsupportedChannels,
    InvalidSampleRate,
    FrameLimit,
    NonFiniteSample,
    Malformed,
}

impl std::fmt::Display for AudioDecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "audio decode error: {self:?}")
    }
}

impl std::error::Error for AudioDecodeError {}

/// Decoded PCM in the source sample rate, downmixed only between mono and stereo.
#[derive(Debug)]
pub struct DecodedAudio {
    sample_rate: u32,
    source_channels: usize,
    codec: AudioCodec,
    frames: Vec<[f32; 2]>,
}

impl DecodedAudio {
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    #[must_use]
    pub fn source_channels(&self) -> usize {
        self.source_channels
    }

    #[must_use]
    pub fn codec(&self) -> AudioCodec {
        self.codec
    }

    #[must_use]
    pub fn frames(&self) -> &[[f32; 2]] {
        &self.frames
    }

    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    /// Converts into the mixer's immutable clip without copying the decoded
    /// frame allocation.
    /// # Errors
    /// Propagates PCM validation (empty output or non-finite/out-of-range samples).
    pub fn into_clip(self) -> Result<Clip, AudioError> {
        Clip::new(self.sample_rate, self.frames)
    }
}

/// Decodes the first decodable audio track of `bytes`.
///
/// Only the first logical stream is decoded. Chained OGG streams and container
/// edits are not traversed; the decoded prefix is returned. The input byte,
/// frame and sample-rate budgets are checked before unbounded allocation or
/// work can occur.
/// # Errors
/// Rejects empty/oversized input, unsupported containers/codecs, absent audio
/// tracks, multichannel streams, invalid sample rates, non-finite samples and
/// malformed or truncated streams.
pub fn decode_audio(bytes: &[u8], limits: DecodeLimits) -> Result<DecodedAudio, AudioDecodeError> {
    if bytes.is_empty() {
        return Err(AudioDecodeError::EmptyInput);
    }
    if bytes.len() > limits.max_input_bytes {
        return Err(AudioDecodeError::InputTooLarge);
    }
    if limits.max_frames == 0 {
        return Err(AudioDecodeError::FrameLimit);
    }

    let mut format = probe(bytes)?;
    let track = format
        .tracks()
        .iter()
        .find(|track| track.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or(AudioDecodeError::NoAudioTrack)?;
    let track_id = track.id;
    let expected_frames = track.codec_params.n_frames;
    let codec = classify_codec(track.codec_params.codec, bytes);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|_| AudioDecodeError::UnsupportedCodec)?;

    let mut state = DecodeState::default();
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(error))
                if error.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            // A chained stream may reset the track list. The first stream is
            // the bounded decode result; a caller can restart with a new slice.
            Err(SymphoniaError::ResetRequired) => break,
            Err(_) => return Err(AudioDecodeError::Malformed),
        };
        if packet.track_id() != track_id {
            continue;
        }
        decode_packet(decoder.as_mut(), &packet, &mut state, limits)?;
    }

    if state.frames.is_empty() || state.sample_rate == 0 {
        return Err(AudioDecodeError::Malformed);
    }
    if expected_frames.is_some_and(|expected| {
        u64::try_from(state.frames.len()).is_ok_and(|decoded| decoded < expected)
    }) {
        return Err(AudioDecodeError::Malformed);
    }
    Ok(DecodedAudio {
        sample_rate: state.sample_rate,
        source_channels: state.source_channels,
        codec,
        frames: state.frames,
    })
}

fn probe(
    bytes: &[u8],
) -> Result<Box<dyn symphonia::core::formats::FormatReader>, AudioDecodeError> {
    let source = MediaSourceStream::new(
        Box::new(std::io::Cursor::new(bytes.to_vec())),
        Default::default(),
    );
    symphonia::default::get_probe()
        .format(
            &Hint::new(),
            source,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map(|probed| probed.format)
        .map_err(map_probe_error)
}

#[derive(Default)]
struct DecodeState {
    sample_rate: u32,
    source_channels: usize,
    frames: Vec<[f32; 2]>,
}

fn decode_packet(
    decoder: &mut dyn symphonia::core::codecs::Decoder,
    packet: &symphonia::core::formats::Packet,
    state: &mut DecodeState,
    limits: DecodeLimits,
) -> Result<(), AudioDecodeError> {
    let decoded = match decoder.decode(packet) {
        Ok(decoded) => decoded,
        Err(SymphoniaError::IoError(error))
            if error.kind() == std::io::ErrorKind::UnexpectedEof =>
        {
            return Ok(());
        }
        Err(_) => return Err(AudioDecodeError::Malformed),
    };
    let spec = *decoded.spec();
    let packet_rate = spec.rate;
    let packet_channels = spec.channels.count();
    if packet_rate == 0 || packet_rate > limits.max_sample_rate {
        return Err(AudioDecodeError::InvalidSampleRate);
    }
    if !(1..=2).contains(&packet_channels) {
        return Err(AudioDecodeError::UnsupportedChannels);
    }
    if state.sample_rate == 0 {
        state.sample_rate = packet_rate;
        state.source_channels = packet_channels;
    } else if state.sample_rate != packet_rate || state.source_channels != packet_channels {
        return Err(AudioDecodeError::Malformed);
    }
    let count = decoded.frames();
    if state
        .frames
        .len()
        .checked_add(count)
        .is_none_or(|total| total > limits.max_frames)
    {
        return Err(AudioDecodeError::FrameLimit);
    }
    let capacity = u64::try_from(decoded.capacity()).map_err(|_| AudioDecodeError::FrameLimit)?;
    let mut pcm = AudioBuffer::<f32>::new(capacity, spec);
    decoded.convert(&mut pcm);
    let left = pcm.chan(0);
    let right = (packet_channels == 2).then(|| pcm.chan(1));
    for index in 0..count {
        let l = left[index];
        let r = right.map_or(l, |channel| channel[index]);
        if !l.is_finite() || !r.is_finite() {
            return Err(AudioDecodeError::NonFiniteSample);
        }
        state.frames.push([l.clamp(-1.0, 1.0), r.clamp(-1.0, 1.0)]);
    }
    Ok(())
}

fn map_probe_error(error: SymphoniaError) -> AudioDecodeError {
    match error {
        SymphoniaError::Unsupported(_) => AudioDecodeError::UnsupportedFormat,
        SymphoniaError::LimitError(_) => AudioDecodeError::FrameLimit,
        _ => AudioDecodeError::Malformed,
    }
}

fn classify_codec(codec: symphonia::core::codecs::CodecType, bytes: &[u8]) -> AudioCodec {
    if codec == CODEC_TYPE_MP3 {
        AudioCodec::Mp3
    } else if codec == CODEC_TYPE_VORBIS {
        AudioCodec::Vorbis
    } else if codec == CODEC_TYPE_FLAC {
        AudioCodec::Flac
    } else if is_pcm_wav(bytes) {
        AudioCodec::Wav
    } else {
        AudioCodec::Other
    }
}

fn is_pcm_wav(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE"
}

#[cfg(test)]
mod tests {
    use super::*;

    const OGG: &[u8] = include_bytes!("../tests/fixtures/tone.ogg");
    const MP3: &[u8] = include_bytes!("../tests/fixtures/tone.mp3");
    const FLAC: &[u8] = include_bytes!("../tests/fixtures/tone.flac");
    const FLAC_51: &[u8] = include_bytes!("../tests/fixtures/tone51.flac");
    const WAV: &[u8] = include_bytes!("../tests/fixtures/tone.wav");

    fn decode(bytes: &[u8]) -> DecodedAudio {
        decode_audio(bytes, DecodeLimits::default()).expect("fixture decodes")
    }

    #[test]
    fn decodes_supported_compressed_containers() {
        for (bytes, codec) in [
            (OGG, AudioCodec::Vorbis),
            (MP3, AudioCodec::Mp3),
            (FLAC, AudioCodec::Flac),
        ] {
            let audio = decode(bytes);
            assert_eq!(audio.codec(), codec);
            assert_eq!(audio.sample_rate(), 44_100);
            assert_eq!(
                audio.source_channels(),
                if codec == AudioCodec::Vorbis { 2 } else { 1 }
            );
            assert!(audio.frame_count() > 1_000);
            assert!(audio.frame_count() <= DecodeLimits::default().max_frames);
            assert!(audio.frames().iter().flatten().all(|x| x.is_finite()));
            assert!(audio.frames().iter().flatten().any(|x| x.abs() > 0.05));
            assert!(audio.into_clip().is_ok());
        }
    }

    #[test]
    fn rejects_multichannel_and_truncated_streams() {
        assert_eq!(
            decode_audio(FLAC_51, DecodeLimits::default()).unwrap_err(),
            AudioDecodeError::UnsupportedChannels
        );
        for bytes in [OGG, MP3, FLAC] {
            let cutoff = bytes.len() / 2;
            assert!(
                decode_audio(&bytes[..cutoff], DecodeLimits::default()).is_err(),
                "truncated stream must not decode"
            );
        }
    }

    #[test]
    fn enforces_input_and_frame_budgets() {
        let small = DecodeLimits {
            max_input_bytes: 16,
            ..DecodeLimits::default()
        };
        assert_eq!(
            decode_audio(OGG, small).unwrap_err(),
            AudioDecodeError::InputTooLarge
        );
        let short = DecodeLimits {
            max_frames: 32,
            ..DecodeLimits::default()
        };
        assert_eq!(
            decode_audio(OGG, short).unwrap_err(),
            AudioDecodeError::FrameLimit
        );
        assert_eq!(
            decode_audio(&[], DecodeLimits::default()).unwrap_err(),
            AudioDecodeError::EmptyInput
        );
    }

    #[test]
    fn rejects_invalid_bytes_and_sample_rates() {
        let garbage = [0_u8; 64];
        assert_eq!(
            decode_audio(&garbage, DecodeLimits::default()).unwrap_err(),
            AudioDecodeError::UnsupportedFormat
        );
        let low_rate = DecodeLimits {
            max_sample_rate: 8_000,
            ..DecodeLimits::default()
        };
        assert_eq!(
            decode_audio(OGG, low_rate).unwrap_err(),
            AudioDecodeError::InvalidSampleRate
        );
    }

    #[test]
    fn wav_is_decoded_through_the_same_contract() {
        let audio = decode(WAV);
        assert_eq!(audio.codec(), AudioCodec::Wav);
        assert_eq!(audio.sample_rate(), 44_100);
        assert_eq!(audio.source_channels(), 2);
        assert_eq!(audio.frame_count(), 11_025);
    }
}
