//! Transient microphone checkpoint support: descriptors travel, PCM does not.
//!
//! A microphone source contributes its optional `microphone` descriptor to the
//! checkpoint so restore recreates a live source that the host can push into
//! again. The ring buffer, stream revision and voice are transient and are not
//! serialized: during capture live microphone clips get synthetic identify keys
//! so the mixer wire can be built and their voice slots are then removed
//! again; restore validates the descriptor and yields a silent, voice-less
//! source with an empty buffer.

use super::*;
use std::collections::{HashMap, HashSet};

/// Validates a saved microphone source: field bounds, conflicts, content
/// revision and the absence of transient live state (voice, pending seek,
/// deferral, playing intent). Non-microphone sources are accepted unchanged.
pub(super) fn validate_checkpoint_source(saved: &Source) -> Result<(), GameplayError> {
    let Some(microphone) = &saved.microphone else {
        return Ok(());
    };
    if !microphone.valid()
        || saved.sample_provider.is_some()
        || saved.container.is_some()
        || saved.voice.is_some()
        || saved.deferred
        || saved.pending_seek_frame.is_some()
        || saved.revision != microphone.content_revision()
        || saved.playback.is_some_and(|playback| playback.playing)
    {
        return Err("invalid audio microphone checkpoint".into());
    }
    Ok(())
}

/// Synthetic clip identify keys for live microphone voices so the mixer wire
/// can be captured; the matching voice slots are removed by
/// [`strip_checkpoint_voices`] before the wire is serialized.
pub(super) fn capture_clip_keys(
    sources: &HashMap<NodeId, SourceVoice>,
    mixer: &Mixer,
    keys: &mut Vec<(Clip, String)>,
) {
    for (owner, source) in sources {
        if source.microphone.is_none() {
            continue;
        }
        let Some(clip) = &source.clip else {
            continue;
        };
        let live = source
            .voice
            .is_some_and(|voice| mixer.voice_time(voice).is_some());
        if !live {
            continue;
        }
        keys.push((
            clip.clone(),
            format!(
                "voxy-microphone:{owner:?}:{:016x}",
                source.microphone_revision
            ),
        ));
    }
}

/// Saved voice serial for a source: microphone voices are transient, so they
/// are always omitted (their serial is stripped from the mixer wire too).
pub(super) fn checkpoint_voice(
    source: &SourceVoice,
    mixer: &Mixer,
) -> Result<Option<u64>, GameplayError> {
    if source.microphone.is_some() {
        return Ok(None);
    }
    Ok(source
        .voice
        .map(|voice| mixer.voice_reference_key(voice))
        .transpose()?)
}

/// Playback wire for a source. A microphone checkpoint is always a stopped,
/// voice-less source (started state is retained so the next PCM publication
/// resumes normal publication semantics); all other sources keep the exact
/// legacy wire derivation.
pub(super) fn checkpoint_playback(source: &SourceVoice, mixer: &Mixer) -> Option<PlaybackWire> {
    if source.microphone.is_some() {
        return playback_wire(
            PlaybackState::Stopped,
            source.started,
            source.descriptor.play_on_awake,
            false,
            false,
            false,
        );
    }
    let live_voice = source
        .voice
        .is_some_and(|voice| mixer.voice_time(voice).is_some());
    playback_wire(
        source.playback,
        source.started,
        source.descriptor.play_on_awake,
        live_voice,
        source.voice.is_some(),
        source.deferred,
    )
}

/// Removes microphone voices from a just-captured mixer wire. Their clips were
/// identified only so capture would succeed; the PCM is transient and a
/// restored runtime starts with an empty buffer.
pub(super) fn strip_checkpoint_voices(
    sources: &HashMap<NodeId, SourceVoice>,
    mixer: &Mixer,
    wire: &mut MixerWire,
) {
    let mut serials = HashSet::new();
    for source in sources.values() {
        if source.microphone.is_none() {
            continue;
        }
        if let Some(voice) = source.voice
            && let Ok(serial) = mixer.voice_reference_key(voice)
        {
            serials.insert(serial);
        }
    }
    for slot in &mut wire.voices {
        if slot
            .as_ref()
            .is_some_and(|voice| serials.contains(&voice.serial))
        {
            *slot = None;
        }
    }
}
