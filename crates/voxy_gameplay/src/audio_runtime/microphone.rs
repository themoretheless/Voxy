//! Host-injected microphone ring buffers and live-loopback clip preparation.
//!
//! [`AudioMicrophoneElement`] is validated and extracted with the rest of the
//! scene audio snapshot; this module owns the transient PCM the host pushes at
//! runtime. See `audio_scene::microphone` for the authored fields, validation
//! and the documented live-loopback semantics (new PCM publications restart the
//! voice at the ring start, unchanged buffers keep playing, one-shots stop,
//! empty buffers stay silent and are not checkpointed).

use super::*;
use crate::AudioMicrophoneElement;

/// Bounded mono PCM window for one microphone owner: oldest frame first.
#[derive(Debug, Default)]
pub(super) struct MicrophoneBuffer {
    pub(super) frames: Vec<f32>,
    /// Monotonic stream revision advanced by every accepted non-empty push.
    pub(super) revision: u64,
}

impl MicrophoneBuffer {
    /// Appends `samples`, keeping only the newest `capacity` frames.
    fn append(&mut self, capacity: usize, samples: &[f32]) {
        let capacity = capacity.max(1);
        let keep_from = samples.len().saturating_sub(capacity);
        let incoming = &samples[keep_from..];
        if incoming.len() >= capacity {
            self.frames.clear();
        } else {
            let excess = self.frames.len() + incoming.len();
            if excess > capacity {
                self.frames.drain(..excess - capacity);
            }
        }
        self.frames.extend_from_slice(incoming);
        self.revision = self.revision.saturating_add(1);
    }

    /// Drops the oldest frames above `capacity` (descriptor capacity shrink).
    fn truncate_to(&mut self, capacity: usize) {
        let capacity = capacity.max(1);
        if self.frames.len() > capacity {
            let drop = self.frames.len() - capacity;
            self.frames.drain(..drop);
        }
    }
}

/// Whether a snapshot source's microphone fields are usable by the runtime:
/// valid bounds plus the extraction-time provider/container conflicts.
pub(super) fn valid_source(source: &AudioSourceSnapshot) -> bool {
    source.microphone.as_ref().is_none_or(|microphone| {
        microphone.valid() && source.sample_provider.is_none() && source.random_container.is_none()
    })
}

/// Effective looping for one snapshot source: microphone sources are driven by
/// `AudioMicrophoneElement::looping` (JSON `loop`); everyone else keeps
/// `AudioSource.looping`.
pub(super) fn effective_looping(source: &AudioSourceSnapshot) -> bool {
    source
        .microphone
        .as_ref()
        .map_or(source.descriptor.looping, |microphone| microphone.looping)
}

/// Current stream revision and whether any PCM is buffered for one snapshot
/// source. Non-microphone sources report `(0, false)`.
pub(super) fn buffer_state(
    buffers: &HashMap<NodeId, MicrophoneBuffer>,
    source: &AudioSourceSnapshot,
) -> (u64, bool) {
    if source.microphone.is_none() {
        return (0, false);
    }
    buffers.get(&source.owner).map_or((0, false), |buffer| {
        (buffer.revision, !buffer.frames.is_empty())
    })
}

/// Builds the stereo clip for one microphone from the current ring buffer.
/// `None` when the buffer is empty (the source stays silent). The mono sample
/// is duplicated to both channels, the clip is at the microphone's authored
/// sample rate, and a different mixer rate uses the bounded filtered resampler.
pub(super) fn clip_for(
    microphone: &AudioMicrophoneElement,
    buffer: Option<&MicrophoneBuffer>,
    output_rate: u32,
) -> Result<Option<Clip>, GameplayError> {
    let Some(buffer) = buffer else {
        return Ok(None);
    };
    let capacity = microphone.maximum_frames();
    let start = buffer.frames.len().saturating_sub(capacity);
    let samples = &buffer.frames[start..];
    if samples.is_empty() {
        return Ok(None);
    }
    let frames = samples.iter().map(|&sample| [sample, sample]).collect();
    let clip = Clip::new(microphone.sample_rate_hz, frames)
        .map_err(|_| "invalid audio microphone clip".to_string())?;
    if output_rate == microphone.sample_rate_hz {
        return Ok(Some(clip));
    }
    clip.resample_filtered(
        output_rate,
        SceneAudioSnapshot::MAX_CLIP_FRAMES,
        SceneAudioSnapshot::MAX_CLIP_FRAMES * 65,
    )
    .map(Some)
    .map_err(|_| "audio microphone clip exceeds the 480000-frame audio budget".into())
}

/// Drops buffers for owners that are no longer microphones, trims retained PCM
/// to the current capacity, and creates empty buffers for new microphone
/// owners. Called after a successful synchronization so failed snapshots leave
/// the live buffer state untouched.
pub(super) fn retain_buffers(
    buffers: &mut HashMap<NodeId, MicrophoneBuffer>,
    snapshot: &SceneAudioSnapshot,
) {
    let mut descriptors: HashMap<NodeId, &AudioMicrophoneElement> = HashMap::new();
    for source in &snapshot.sources {
        if let Some(microphone) = &source.microphone {
            descriptors.insert(source.owner, microphone);
        }
    }
    buffers.retain(|owner, buffer| match descriptors.get(owner) {
        Some(microphone) => {
            buffer.truncate_to(microphone.maximum_frames());
            true
        }
        None => false,
    });
    for owner in descriptors.keys() {
        buffers.entry(*owner).or_default();
    }
}

/// Silent voice-less source state for a microphone that has no buffered PCM
/// yet (first sync or restored checkpoint). The common apply loop fills in the
/// remaining fields from the snapshot on the same synchronization.
pub(super) fn silent_source_voice(
    source: &AudioSourceSnapshot,
    admission_order: u64,
    revision: u64,
    next_started: bool,
    mixer_gain: f32,
) -> SourceVoice {
    let target_gain = source_voice_gain(&source.descriptor, mixer_gain);
    SourceVoice {
        descriptor: source.descriptor.clone(),
        sample_provider: source.sample_provider,
        microphone: source.microphone.clone(),
        microphone_revision: 0,
        voice: None,
        deferred: false,
        admission_order,
        revision,
        paused_override: false,
        playback: PlaybackState::Stopped,
        started: next_started,
        active: source.active,
        clip: None,
        filters: voxy_audio::AudioFilterSettings::default(),
        occlusion_gain: source.occlusion_gain,
        forward: source.forward,
        cone: source.cone,
        cone_gain: 1.0,
        pinna: None,
        pinna_extended: false,
        hrtf: None,
        hrtf_raw: None,
        hrtf_direction: None,
        base_pitch: source.descriptor.pitch,
        doppler_pitch: 1.0,
        velocity: [0.0; 3],
        range: source.range.map(AudioRange::to_voice_range),
        clip_frames: 0,
        pending_seek: None,
        mixer_gain,
        output_bus: source.output_bus,
        voice_gain_target: target_gain,
        variants: None,
    }
}

/// Inserts a silent, voice-less entry for a microphone that has no buffered
/// PCM when the source is new to the runtime; a no-op for existing entries and
/// non-microphone sources.
pub(super) fn insert_silent_source(
    sources: &mut HashMap<NodeId, SourceVoice>,
    source: &AudioSourceSnapshot,
    admission_order: u64,
    revision: u64,
    next_started: bool,
    mixer_gain: f32,
) {
    if source.microphone.is_none() || sources.contains_key(&source.owner) {
        return;
    }
    sources.insert(
        source.owner,
        silent_source_voice(source, admission_order, revision, next_started, mixer_gain),
    );
}

impl SceneAudioRuntime {
    /// Pushes host-captured mono PCM into one microphone source's ring buffer.
    ///
    /// `samples` must all be finite and in `[-1, 1]`; they are stored as mono
    /// values and duplicated to both channels when the clip is built. A push
    /// longer than the owner's capacity (`floor(buffer_seconds *
    /// sample_rate_hz)`) keeps only its newest capacity frames; after an append
    /// the ring retains the newest capacity frames overall (oldest dropped).
    /// An empty slice is an accepted no-op. Invalid samples reject the whole
    /// push atomically: the buffer and its stream revision stay unchanged.
    ///
    /// An unknown owner and an owner without a microphone are strict errors.
    /// Accepted non-empty pushes advance the stream revision; the new PCM is
    /// not audible until the next [`Self::synchronize`] (or elapsed-time
    /// variant), which rebuilds the clip from the whole ring and restarts the
    /// voice at the buffer start. See the `audio_scene::microphone` module
    /// documentation for the full live-loopback, looping and checkpoint rules.
    ///
    /// # Errors
    /// Rejects an unknown or non-microphone owner, non-finite samples and
    /// samples outside `[-1, 1]`.
    pub fn push_microphone_pcm(
        &mut self,
        owner: NodeId,
        samples: &[f32],
    ) -> Result<(), GameplayError> {
        let Some(entry) = self.sources.get(&owner) else {
            return Err("unknown audio microphone owner".into());
        };
        let Some(microphone) = entry.microphone.clone() else {
            return Err("audio source is not a microphone".into());
        };
        if samples.is_empty() {
            return Ok(());
        }
        if let Some(index) = samples
            .iter()
            .position(|sample| !sample.is_finite() || !(-1.0..=1.0).contains(sample))
        {
            return Err(format!(
                "invalid audio microphone sample at index {index}: finite normalized -1..=1 required"
            )
            .into());
        }
        let buffer = self.microphones.entry(owner).or_default();
        buffer.append(microphone.maximum_frames(), samples);
        Ok(())
    }

    /// Number of buffered mono microphone frames for one owner, or `None` for
    /// an unknown/non-microphone owner. An empty buffer reports `Some(0)`.
    #[must_use]
    pub fn source_microphone_buffer_frames(&self, owner: NodeId) -> Option<usize> {
        let entry = self.sources.get(&owner)?;
        entry.microphone.as_ref()?;
        Some(
            self.microphones
                .get(&owner)
                .map_or(0, |buffer| buffer.frames.len()),
        )
    }
}
