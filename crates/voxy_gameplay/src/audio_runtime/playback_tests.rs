//! `AudioSource.play_on_awake` and `play_source`/`stop_source` parity tests.
//!
//! Covers default legacy auto-start and exact JSON, silent `play_on_awake:
//! false` sources (no voice, cursor, deferral or seat), explicit start/restart
//! from pending seeks, live/completed/stopped replay, priority admission and
//! stealing, deferred retry, `play_on_awake` false→true sync, container
//! selection on replay, checkpoint/restore state and legacy wire compatibility.

use super::*;
use crate::audio_scene::{AudioRandomContainerElement, AudioRandomPlaybackMode, AudioRange};
use crate::{AudioSource, SceneAudioCheckpoint, SceneAudioCheckpointLimits, extract_scene_audio};
use std::collections::BTreeMap;
use voxy_scene::{ObjectId, SceneGraph, Transform};

const RATE: u32 = 48_000;

fn source(asset: &str, looping: bool, play_on_awake: bool) -> AudioSource {
    AudioSource {
        asset: asset.into(),
        looping,
        spatial: false,
        gain: 1.0,
        near: 1.0,
        far: 10.0,
        reverb_send: 0.0,
        play_on_awake,
        ..Default::default()
    }
}

fn with_priority(mut descriptor: AudioSource, priority: u16) -> AudioSource {
    descriptor.priority = priority;
    descriptor
}

fn spawn(scene: &mut SceneGraph, descriptor: AudioSource) -> NodeId {
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, descriptor).unwrap();
    owner
}

fn sync_clip(
    runtime: &mut SceneAudioRuntime,
    scene: &SceneGraph,
    clip: &Clip,
) -> Result<(), GameplayError> {
    runtime.synchronize(&extract_scene_audio(scene, 16).unwrap(), |_| {
        Ok(clip.clone())
    })
}

fn sync_clip_rev(
    runtime: &mut SceneAudioRuntime,
    scene: &SceneGraph,
    clip: &Clip,
    revision: u64,
) -> Result<(), GameplayError> {
    runtime.synchronize_published(
        &extract_scene_audio(scene, 16).unwrap(),
        |_| Ok(revision),
        |_| Ok(clip.clone()),
    )
}

fn numbered_clip(frames: usize) -> Clip {
    Clip::new(
        RATE,
        (0..frames)
            .map(|index| {
                let value = (index + 1) as f32 * 0.1;
                [value, -value]
            })
            .collect(),
    )
    .unwrap()
}

fn constant_clip(value: f32, frames: usize) -> Clip {
    Clip::new(RATE, vec![[value; 2]; frames]).unwrap()
}

fn sample_bits(frames: &[[f32; 2]]) -> Vec<u32> {
    frames
        .iter()
        .flatten()
        .map(|value| value.to_bits())
        .collect()
}

#[test]
fn play_on_awake_defaults_serialize_legacy_and_roundtrip() {
    let default = AudioSource::default();
    assert!(default.play_on_awake);
    // Legacy JSON omits the default-true field and still deserializes true.
    let legacy = serde_json::to_value(&default).unwrap();
    assert!(legacy.get("play_on_awake").is_none(), "{legacy}");
    let parsed: AudioSource = serde_json::from_value(legacy).unwrap();
    assert!(parsed.play_on_awake);

    // `false` is explicit authored state and roundtrips.
    let asleep = AudioSource {
        play_on_awake: false,
        ..Default::default()
    };
    let json = serde_json::to_value(&asleep).unwrap();
    assert_eq!(json["play_on_awake"], false);
    let parsed: AudioSource = serde_json::from_value(json).unwrap();
    assert!(!parsed.play_on_awake);
}

#[test]
fn play_on_awake_false_is_silent_with_no_voice_cursor_deferral_or_seat() {
    let clip = constant_clip(0.25, 8);
    let mut scene = SceneGraph::new(4);
    let carrier = spawn(&mut scene, with_priority(source("tone", true, true), 10));
    let queued = spawn(&mut scene, with_priority(source("tone", true, true), 200));
    let asleep = spawn(&mut scene, with_priority(source("tone", true, false), 1));
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();

    // Only the auto-awake candidates took part in admission: the asleep
    // high-priority source neither takes the seat nor is marked deferred.
    assert!(runtime.is_source_playing(carrier));
    assert_eq!(runtime.deferred_sources(), vec![queued]);
    assert!(!runtime.source_has_voice(asleep));
    assert!(!runtime.is_source_playing(asleep));
    assert_eq!(runtime.source_voice_id(asleep), None);
    assert_eq!(runtime.source_time(asleep), None);
    assert_eq!(runtime.source_time_samples(asleep), None);
    assert_eq!(runtime.source_wants_play(asleep), Some(false));
    assert_eq!(runtime.source_play_on_awake(asleep), Some(false));
    assert_eq!(runtime.source_play_on_awake(carrier), Some(true));
    assert_eq!(runtime.source_clip_frames(asleep), Some(8));
    assert_eq!(runtime.voice_evictions(), 0);

    let mut out = [[0.0; 2]; 2];
    runtime.render(&mut out);
    assert_eq!(out, [[0.25; 2]; 2]);

    // Freeing the seat admits the previously deferred auto-awake source; the
    // asleep source stays completely silent across resyncs.
    assert!(runtime.stop_source(carrier).unwrap());
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(queued));
    assert!(!runtime.source_has_voice(asleep));
    assert_eq!(runtime.deferred_sources(), Vec::<NodeId>::new());
    assert_eq!(runtime.source_wants_play(asleep), Some(false));

    // A false→true authored flag wakes the high-priority source on this sync:
    // it enters admission, wins and evicts the live lower-priority voice.
    scene
        .component_mut::<AudioSource>(asleep)
        .unwrap()
        .unwrap()
        .play_on_awake = true;
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(asleep));
    assert!(!runtime.is_source_playing(queued));
    assert_eq!(runtime.deferred_sources(), vec![queued]);
    assert_eq!(runtime.voice_evictions(), 1);
}

#[test]
fn play_on_awake_false_still_validates_range_on_sync() {
    let clip = constant_clip(0.25, 8);
    let mut scene = SceneGraph::new(2);
    let asleep = spawn(&mut scene, source("tone", true, false));
    scene
        .insert_component(
            asleep,
            AudioRange {
                start_seconds: 0.0,
                end_seconds: 1.0,
            },
        )
        .unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    let error = sync_clip(&mut runtime, &scene, &clip).unwrap_err();
    assert!(
        error.to_string().contains("range exceeds clip duration"),
        "{error}"
    );
    assert!(!runtime.source_has_voice(asleep));
}

#[test]
fn play_on_awake_false_to_true_later_sync_starts_and_false_keeps_live_playing() {
    let clip = numbered_clip(8);
    let mut scene = SceneGraph::new(1);
    let owner = spawn(&mut scene, source("tone", true, false));
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(!runtime.is_source_playing(owner));

    scene
        .component_mut::<AudioSource>(owner)
        .unwrap()
        .unwrap()
        .play_on_awake = true;
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(owner));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    let voice = runtime.source_voice_id(owner).unwrap();
    let mut out = [[0.0; 2]; 2];
    runtime.render(&mut out);
    assert_eq!(out[0], [0.1, -0.1]);
    assert_eq!(runtime.source_time_samples(owner), Some(2));

    // Clearing play_on_awake is not Stop(): a live voice keeps its id/cursor
    // and the authored flag change alone never restarts or stops playback.
    scene
        .component_mut::<AudioSource>(owner)
        .unwrap()
        .unwrap()
        .play_on_awake = false;
    let mut frozen = [[0.0; 2]; 1];
    runtime.render(&mut frozen);
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(owner));
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time_samples(owner), Some(3));
}

#[test]
fn play_source_starts_stopped_source_from_beginning_or_pending_seek() {
    let clip = numbered_clip(8);
    let mut scene = SceneGraph::new(1);
    let owner = spawn(&mut scene, source("tone", true, true));
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    runtime.render(&mut [[0.0; 2]; 3]);
    assert_eq!(runtime.source_time_samples(owner), Some(3));

    // Stop ends playback and clears the cursor. Play starts from the playable
    // beginning again (Unity Stop/Play semantics), with a fresh voice.
    let old_voice = runtime.source_voice_id(owner).unwrap();
    assert!(runtime.stop_source(owner).unwrap());
    assert!(!runtime.is_source_playing(owner));
    assert_eq!(runtime.source_time(owner), None);
    assert!(runtime.play_source(owner).unwrap());
    assert!(runtime.is_source_playing(owner));
    assert_ne!(runtime.source_voice_id(owner), Some(old_voice));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    let mut out = [[0.0; 2]; 1];
    runtime.render(&mut out);
    assert_eq!(out[0], [0.1, -0.1]);

    // A pending seek is consumed by the explicit start, just like a deferred
    // retry. Stop clears pending seeks; a seek set after Stop is applied.
    assert!(runtime.stop_source(owner).unwrap());
    assert!(runtime.set_source_time_samples(owner, 5).unwrap());
    assert_eq!(runtime.source_pending_seek_samples(owner), Some(5));
    assert!(runtime.play_source(owner).unwrap());
    assert_eq!(runtime.source_time_samples(owner), Some(5));
    assert_eq!(runtime.source_pending_seek_samples(owner), None);
    runtime.render(&mut out);
    assert_eq!(out[0], [0.6, -0.6]);

    // Stop discards the pending seek and Play starts from the beginning.
    assert!(runtime.stop_source(owner).unwrap());
    assert!(runtime.set_source_time_samples(owner, 4).unwrap());
    assert!(runtime.stop_source(owner).unwrap());
    assert_eq!(runtime.source_pending_seek_samples(owner), None);
    assert!(runtime.play_source(owner).unwrap());
    assert_eq!(runtime.source_time_samples(owner), Some(0));
}

#[test]
fn play_source_restarts_live_and_paused_sources_with_a_new_voice() {
    let clip = numbered_clip(8);
    let mut scene = SceneGraph::new(1);
    let owner = spawn(&mut scene, source("tone", true, true));
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    runtime.render(&mut [[0.0; 2]; 3]);
    let voice = runtime.source_voice_id(owner).unwrap();
    assert_eq!(runtime.source_time_samples(owner), Some(3));

    // Playing source: Play() restarts it at the beginning with a new voice id.
    assert!(runtime.play_source(owner).unwrap());
    let restarted = runtime.source_voice_id(owner).unwrap();
    assert_ne!(restarted, voice);
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    let mut out = [[0.0; 2]; 1];
    runtime.render(&mut out);
    assert_eq!(out[0], [0.1, -0.1]);

    // Paused live source: Play() unpauses, clears the override and restarts.
    assert!(runtime.set_source_paused(owner, true).unwrap());
    assert!(!runtime.is_source_playing(owner));
    assert!(runtime.source_has_voice(owner));
    assert!(runtime.play_source(owner).unwrap());
    assert!(runtime.is_source_playing(owner));
    assert_eq!(runtime.source_paused(owner), Some(false));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    assert_eq!(runtime.source_wants_play(owner), Some(true));
    runtime.render(&mut out);
    assert_eq!(out[0], [0.1, -0.1]);

    // Calling Play() again while already playing is a restart, not a no-op.
    let voice = runtime.source_voice_id(owner).unwrap();
    runtime.render(&mut out);
    assert_eq!(runtime.source_time_samples(owner), Some(2));
    assert!(runtime.play_source(owner).unwrap());
    assert_ne!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    assert!(runtime.restart_source(owner).unwrap());
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    assert!(runtime.source_play(owner).unwrap());
}

#[test]
fn play_source_restarts_a_completed_one_shot_and_unknown_owner_is_false() {
    let clip = numbered_clip(2);
    let mut scene = SceneGraph::new(2);
    let owner = spawn(&mut scene, source("tone", false, true));
    let stranger = scene.spawn(None, Transform::default()).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    assert!(!runtime.play_source(stranger).unwrap());
    assert!(!runtime.source_play(stranger).unwrap());
    assert!(!runtime.restart_source(stranger).unwrap());
    assert_eq!(runtime.source_wants_play(stranger), None);
    assert_eq!(runtime.source_play_on_awake(stranger), None);
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    runtime.render(&mut [[0.0; 2]; 2]);
    assert!(!runtime.is_source_playing(owner));
    assert!(!runtime.source_has_voice(owner));
    assert_eq!(runtime.source_wants_play(owner), Some(false));
    assert_eq!(runtime.source_time(owner), None);

    // Play after completion starts a new voice from the beginning, and the
    // one-shot completes again after its two frames.
    assert!(runtime.play_source(owner).unwrap());
    assert!(runtime.is_source_playing(owner));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    let mut out = [[0.0; 2]; 2];
    runtime.render(&mut out);
    assert_eq!(out[0], [0.1, -0.1]);
    assert_eq!(out[1], [0.2, -0.2]);
    assert!(!runtime.is_source_playing(owner));
    assert_eq!(runtime.source_wants_play(owner), Some(false));
    // A second Play restarts the consumed one-shot again.
    assert!(runtime.play_source(owner).unwrap());
    assert!(runtime.is_source_playing(owner));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
}

#[test]
fn play_source_on_deferred_retries_admission_and_keeps_waiting_selection() {
    let clip = numbered_clip(8);
    let mut scene = SceneGraph::new(2);
    let holder = spawn(&mut scene, with_priority(source("tone", true, true), 10));
    let low = spawn(&mut scene, with_priority(source("tone", true, true), 200));
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(holder));
    assert_eq!(runtime.deferred_sources(), vec![low]);

    // Play on a deferred source retries admission; with the seat occupied it
    // stays deferred (keeps its pending seek and waiting state) without
    // stealing the better-priority live voice.
    assert!(runtime.set_source_time_samples(low, 4).unwrap());
    assert!(runtime.play_source(low).unwrap());
    assert!(!runtime.source_has_voice(low));
    assert_eq!(runtime.deferred_sources(), vec![low]);
    assert_eq!(runtime.source_wants_play(low), Some(true));
    assert_eq!(runtime.source_pending_seek_samples(low), Some(4));
    assert_eq!(runtime.voice_evictions(), 0);
    assert!(runtime.is_source_playing(holder));

    // Freeing the seat lets the next Play admit it immediately (no sync needed)
    // at the pending seek, consuming the deferred state.
    assert!(runtime.stop_source(holder).unwrap());
    assert!(runtime.play_source(low).unwrap());
    assert!(runtime.is_source_playing(low));
    assert_eq!(runtime.deferred_sources(), Vec::<NodeId>::new());
    assert_eq!(runtime.source_time_samples(low), Some(4));
    assert_eq!(runtime.source_pending_seek_samples(low), None);
    let mut out = [[0.0; 2]; 1];
    runtime.render(&mut out);
    assert_eq!(out[0], [0.5, -0.5]);
}

#[test]
fn play_source_enters_priority_admission_and_steals_a_worse_voice() {
    let clip = numbered_clip(8);
    let mut scene = SceneGraph::new(3);
    let holder = spawn(&mut scene, with_priority(source("tone", true, true), 100));
    let urgent = spawn(&mut scene, with_priority(source("tone", true, false), 1));
    let idle = spawn(&mut scene, with_priority(source("tone", true, false), 250));
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(holder));
    assert_eq!(runtime.voice_evictions(), 0);
    assert_eq!(runtime.deferred_sources(), Vec::<NodeId>::new());

    // Explicit Play enters the same admission ranking as sync. The sleeping
    // high-priority source outranks the live holder, steals its seat and
    // counts one eviction; the worse-priority sleeping source stays untouched.
    assert!(runtime.play_source(urgent).unwrap());
    assert!(runtime.is_source_playing(urgent));
    assert!(!runtime.is_source_playing(holder));
    assert_eq!(runtime.deferred_sources(), vec![holder]);
    assert_eq!(runtime.voice_evictions(), 1);
    assert!(!runtime.source_has_voice(idle));
    assert_eq!(runtime.source_wants_play(idle), Some(false));

    // The displaced holder can Play() too, but a worse priority cannot displace
    // the live urgent voice: it is queued without another eviction.
    assert!(runtime.play_source(holder).unwrap());
    assert!(runtime.is_source_playing(urgent));
    assert!(!runtime.source_has_voice(holder));
    assert_eq!(runtime.deferred_sources(), vec![holder]);
    assert_eq!(runtime.voice_evictions(), 1);

    // A lower-priority sleeping source explicitly played is queued too: Play
    // never bypasses priority admission or overcommits the voice capacity.
    assert!(runtime.play_source(idle).unwrap());
    assert!(runtime.is_source_playing(urgent));
    assert_eq!(runtime.deferred_sources(), vec![holder, idle]);
    assert_eq!(runtime.voice_evictions(), 1);
    assert!(!runtime.source_has_voice(idle));

    // Stopping the live voice + Play on the queued holder starts it with the
    // ordinary current descriptor; no eviction is counted for a queued source
    // and the worse-priority idle source keeps waiting.
    assert!(runtime.stop_source(urgent).unwrap());
    assert!(runtime.play_source(holder).unwrap());
    assert!(runtime.is_source_playing(holder));
    assert!(!runtime.source_has_voice(idle));
    assert_eq!(runtime.deferred_sources(), vec![idle]);
    assert_eq!(runtime.voice_evictions(), 1);
}

#[test]
fn removed_readded_source_resets_play_on_awake_and_playback_state() {
    let clip = numbered_clip(4);
    let mut scene = SceneGraph::new(2);
    let owner = spawn(&mut scene, source("tone", true, true));
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(owner));
    assert!(runtime.stop_source(owner).unwrap());

    // Removing the component drops the runtime entry (and its stopped state).
    scene.remove_component::<AudioSource>(owner).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert_eq!(runtime.source_wants_play(owner), None);
    assert!(!runtime.is_source_playing(owner));

    // Re-adding `play_on_awake: false` is a fresh source: never started, silent.
    scene
        .insert_component(owner, source("tone", true, false))
        .unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(!runtime.is_source_playing(owner));
    assert_eq!(runtime.source_wants_play(owner), Some(false));
    assert_eq!(runtime.source_play_on_awake(owner), Some(false));

    // Re-adding a default-awake source auto-starts again despite the old stop.
    scene
        .insert_component(owner, source("tone", true, true))
        .unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(owner));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
}

#[test]
fn play_source_on_a_never_started_play_on_awake_false_source_starts_it() {
    let clip = numbered_clip(4);
    let mut scene = SceneGraph::new(1);
    let owner = spawn(&mut scene, source("tone", true, false));
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(!runtime.source_has_voice(owner));
    assert!(runtime.play_source(owner).unwrap());
    assert!(runtime.is_source_playing(owner));
    // The authored flag is not flipped by an explicit Play.
    assert_eq!(runtime.source_play_on_awake(owner), Some(false));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    // The flag stays false and the live source continues across a resync.
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(owner));
    let mut out = [[0.0; 2]; 1];
    runtime.render(&mut out);
    assert_eq!(out[0], [0.1, -0.1]);
}

fn container(
    assets: &[&str],
    mode: AudioRandomPlaybackMode,
    start_index: u16,
) -> AudioRandomContainerElement {
    AudioRandomContainerElement {
        assets: assets.iter().map(|asset| (*asset).into()).collect(),
        playback_mode: mode,
        avoid_repeating: true,
        start_index,
        seed: 7,
    }
}

fn container_clips() -> BTreeMap<String, Clip> {
    BTreeMap::from([
        ("a".to_string(), constant_clip(0.125, 2)),
        ("b".to_string(), constant_clip(0.25, 2)),
        ("c".to_string(), constant_clip(0.5, 2)),
    ])
}

fn sync_container(
    runtime: &mut SceneAudioRuntime,
    scene: &SceneGraph,
    clips: &BTreeMap<String, Clip>,
) -> Result<(), GameplayError> {
    runtime.synchronize(&extract_scene_audio(scene, 4).unwrap(), |id| {
        clips
            .get(id)
            .cloned()
            .ok_or_else(|| format!("missing audio clip {id}").into())
    })
}

#[test]
fn container_selection_replays_from_first_pick_and_advances_on_each_play() {
    let clips = container_clips();
    let mut scene = SceneGraph::new(2);
    let owner = spawn(&mut scene, source("ignored", true, false));
    scene
        .insert_component(
            owner,
            container(&["a", "b", "c"], AudioRandomPlaybackMode::Sequential, 0),
        )
        .unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_container(&mut runtime, &scene, &clips).unwrap();
    // No auto-start, but the first deterministic pick is already staged.
    assert!(!runtime.is_source_playing(owner));
    assert_eq!(runtime.source_current_asset(owner), Some("a"));

    // First Play uses the staged start_index pick (does not skip it).
    assert!(runtime.play_source(owner).unwrap());
    assert_eq!(runtime.source_current_asset(owner), Some("a"));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    let mut out = [[0.0; 2]; 1];
    runtime.render(&mut out);
    assert_eq!(out, [[0.125; 2]; 1]);
    assert_eq!(runtime.source_current_asset(owner), Some("a"));

    // Stop + Play is a new playback start: the next variant becomes current.
    assert!(runtime.stop_source(owner).unwrap());
    assert!(runtime.play_source(owner).unwrap());
    assert_eq!(runtime.source_current_asset(owner), Some("b"));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    runtime.render(&mut out);
    assert_eq!(out, [[0.25; 2]; 1]);
    assert_eq!(runtime.source_current_asset(owner), Some("b"));

    // Replaying a live container source also advances and restarts at frame 0.
    assert_eq!(runtime.source_time_samples(owner), Some(1));
    assert!(runtime.play_source(owner).unwrap());
    assert_eq!(runtime.source_current_asset(owner), Some("c"));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    runtime.render(&mut out);
    assert_eq!(out, [[0.5; 2]; 1]);

    // Sequential cycle wraps back to "a" after "c".
    assert!(runtime.stop_source(owner).unwrap());
    assert!(runtime.play_source(owner).unwrap());
    assert_eq!(runtime.source_current_asset(owner), Some("a"));
}

#[test]
fn play_on_awake_false_container_restores_and_advances_on_replay_after_checkpoint() {
    let clips = container_clips();
    let mut scene = SceneGraph::new(2);
    let owner = spawn(&mut scene, source("ignored", true, false));
    scene
        .insert_component(
            owner,
            container(&["a", "b", "c"], AudioRandomPlaybackMode::Sequential, 2),
        )
        .unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_container(&mut runtime, &scene, &clips).unwrap();
    assert_eq!(runtime.source_current_asset(owner), Some("c"));
    assert!(!runtime.is_source_playing(owner));

    // First Play keeps start_index ("c"); the next Play advances ("a").
    assert!(runtime.play_source(owner).unwrap());
    assert_eq!(runtime.source_current_asset(owner), Some("c"));
    assert!(runtime.stop_source(owner).unwrap());
    assert!(runtime.play_source(owner).unwrap());
    assert_eq!(runtime.source_current_asset(owner), Some("a"));
    assert!(runtime.stop_source(owner).unwrap());

    let identify = |node: NodeId| (node == owner).then(|| ObjectId("src".into()));
    let json = runtime
        .checkpoint(
            identify,
            |clip| Some(format!("pcm-{}", clip.frame_count())),
            65_536,
        )
        .unwrap()
        .to_json(65_536)
        .unwrap();
    let saved = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
    let limits = SceneAudioCheckpointLimits {
        sample_rate: RATE,
        max_sources: 1,
        max_buses: 1,
        max_bytes: 65_536,
    };
    let restore_clips = clips.clone();
    let mut restored = saved
        .prepare(
            &scene,
            |id| (id.0 == "src").then_some(owner),
            |asset| restore_clips.get(asset).cloned(),
            limits,
        )
        .unwrap();
    assert_eq!(restored.source_current_asset(owner), Some("a"));
    assert_eq!(restored.source_wants_play(owner), Some(false));
    assert!(!restored.is_source_playing(owner));

    // Replay after restore advances to the next variant exactly like the
    // uninterrupted runtime, and renders the same samples.
    assert!(runtime.play_source(owner).unwrap());
    assert!(restored.play_source(owner).unwrap());
    assert_eq!(runtime.source_current_asset(owner), Some("b"));
    assert_eq!(restored.source_current_asset(owner), Some("b"));
    let mut left = [[0.0; 2]; 2];
    let mut right = left;
    runtime.render(&mut left);
    restored.render(&mut right);
    assert_eq!(sample_bits(&left), sample_bits(&right));
    assert_eq!(left, [[0.25; 2]; 2]);
}

fn single_owner_checkpoint(runtime: &SceneAudioRuntime, owner: NodeId) -> String {
    runtime
        .checkpoint(
            |node| (node == owner).then(|| ObjectId("src".into())),
            |clip| Some(format!("pcm-{}", clip.frame_count())),
            65_536,
        )
        .unwrap()
        .to_json(65_536)
        .unwrap()
}

fn restore_single_owner(
    json: &str,
    scene: &SceneGraph,
    owner: NodeId,
    clip: &Clip,
) -> SceneAudioRuntime {
    SceneAudioCheckpoint::from_json(json, 65_536)
        .unwrap()
        .prepare(
            scene,
            |id| (id.0 == "src").then_some(owner),
            |_| Some(clip.clone()),
            SceneAudioCheckpointLimits {
                sample_rate: RATE,
                max_sources: 4,
                max_buses: 1,
                max_bytes: 65_536,
            },
        )
        .unwrap()
}

#[test]
fn legacy_checkpoint_json_stays_exact_and_restores_live_and_stopped_state() {
    let clip = numbered_clip(8);
    let mut scene = SceneGraph::new(2);
    let owner = spawn(&mut scene, source("tone", true, true));
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();

    // Default-awake live source: legacy JSON has neither the descriptor's
    // default-true field nor any new playback wire.
    let live_json = single_owner_checkpoint(&runtime, owner);
    let value: serde_json::Value = serde_json::from_str(&live_json).unwrap();
    assert!(value["sources"][0].get("playback").is_none(), "{live_json}");
    assert!(
        value["sources"][0]["descriptor"]
            .get("play_on_awake")
            .is_none(),
        "{live_json}"
    );
    assert!(!live_json.contains("playback"));
    let restored = restore_single_owner(&live_json, &scene, owner, &clip);
    assert!(restored.is_source_playing(owner));
    assert_eq!(restored.source_wants_play(owner), Some(true));
    assert_eq!(restored.source_play_on_awake(owner), Some(true));

    // Stopped legacy source stays derivable (started = true from play_on_awake),
    // so no optional field is emitted and the legacy JSON is unchanged.
    assert!(runtime.stop_source(owner).unwrap());
    let stopped_json = single_owner_checkpoint(&runtime, owner);
    let value: serde_json::Value = serde_json::from_str(&stopped_json).unwrap();
    assert!(
        value["sources"][0].get("playback").is_none(),
        "{stopped_json}"
    );
    assert!(!stopped_json.contains("playback"));
    let mut restored_stopped = restore_single_owner(&stopped_json, &scene, owner, &clip);
    assert!(!restored_stopped.is_source_playing(owner));
    assert!(!restored_stopped.source_has_voice(owner));
    assert_eq!(restored_stopped.source_wants_play(owner), Some(false));

    // Same-revision resync keeps both silent; a new publication revision
    // restarts both stopped runtimes bit-identically (existing semantics).
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    sync_clip(&mut restored_stopped, &scene, &clip).unwrap();
    assert!(!runtime.is_source_playing(owner));
    assert!(!restored_stopped.is_source_playing(owner));
    sync_clip_rev(&mut runtime, &scene, &clip, 2).unwrap();
    sync_clip_rev(&mut restored_stopped, &scene, &clip, 2).unwrap();
    assert!(runtime.is_source_playing(owner));
    assert!(restored_stopped.is_source_playing(owner));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    assert_eq!(restored_stopped.source_time_samples(owner), Some(0));
    let mut left = [[0.0; 2]; 3];
    let mut right = left;
    runtime.render(&mut left);
    restored_stopped.render(&mut right);
    assert_eq!(sample_bits(&left), sample_bits(&right));
}

#[test]
fn play_on_awake_false_checkpoint_roundtrips_stopped_playing_and_explicit_stop() {
    let clip = numbered_clip(8);
    let mut scene = SceneGraph::new(2);
    let owner = spawn(&mut scene, source("tone", true, false));
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(!runtime.is_source_playing(owner));

    // Initial silent state is fully derivable: descriptor carries
    // play_on_awake:false and no optional playback wire is needed.
    let initial_json = single_owner_checkpoint(&runtime, owner);
    let value: serde_json::Value = serde_json::from_str(&initial_json).unwrap();
    assert_eq!(value["sources"][0]["descriptor"]["play_on_awake"], false);
    assert!(
        value["sources"][0].get("playback").is_none(),
        "{initial_json}"
    );
    let mut restored = restore_single_owner(&initial_json, &scene, owner, &clip);
    assert_eq!(restored.source_play_on_awake(owner), Some(false));
    assert_eq!(restored.source_wants_play(owner), Some(false));
    assert!(!restored.source_has_voice(owner));
    assert_eq!(restored.source_time(owner), None);

    // A never-started play_on_awake:false source ignores a new publication on
    // both the continuous and restored runtimes until explicit Play().
    sync_clip_rev(&mut runtime, &scene, &clip, 2).unwrap();
    sync_clip_rev(&mut restored, &scene, &clip, 2).unwrap();
    assert!(!runtime.is_source_playing(owner));
    assert!(!restored.is_source_playing(owner));

    // Explicit Play() starts both; a live false-awake source is still derivable
    // from its live voice, so no playback wire appears while it plays.
    assert!(runtime.play_source(owner).unwrap());
    assert!(restored.play_source(owner).unwrap());
    assert!(runtime.is_source_playing(owner));
    assert!(restored.is_source_playing(owner));
    let playing_json = single_owner_checkpoint(&runtime, owner);
    let value: serde_json::Value = serde_json::from_str(&playing_json).unwrap();
    assert!(
        value["sources"][0].get("playback").is_none(),
        "{playing_json}"
    );
    let mut restored_playing = restore_single_owner(&playing_json, &scene, owner, &clip);
    assert!(restored_playing.is_source_playing(owner));
    let mut left = [[0.0; 2]; 3];
    let mut right = left;
    runtime.render(&mut left);
    restored_playing.render(&mut right);
    assert_eq!(sample_bits(&left), sample_bits(&right));

    // Stop after an explicit Play on a play_on_awake:false source is the one
    // state the legacy wire cannot derive (started would look false). It is
    // emitted explicitly and restores the "already started" bit.
    assert!(runtime.stop_source(owner).unwrap());
    assert!(restored_playing.stop_source(owner).unwrap());
    let stopped_json = single_owner_checkpoint(&runtime, owner);
    let value: serde_json::Value = serde_json::from_str(&stopped_json).unwrap();
    assert_eq!(value["sources"][0]["playback"]["playing"], false);
    assert_eq!(value["sources"][0]["playback"]["started"], true);
    let mut restored_stopped = restore_single_owner(&stopped_json, &scene, owner, &clip);
    assert!(!restored_stopped.is_source_playing(owner));
    assert_eq!(restored_stopped.source_wants_play(owner), Some(false));
    assert_eq!(restored_stopped.source_play_on_awake(owner), Some(false));

    // A new publication revision restarts both because `started` survived the
    // checkpoint; without the wire the restored source would stay silent.
    sync_clip_rev(&mut runtime, &scene, &clip, 3).unwrap();
    sync_clip_rev(&mut restored_stopped, &scene, &clip, 3).unwrap();
    assert!(runtime.is_source_playing(owner));
    assert!(restored_stopped.is_source_playing(owner));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    assert_eq!(restored_stopped.source_time_samples(owner), Some(0));
    let mut left = [[0.0; 2]; 2];
    let mut right = left;
    runtime.render(&mut left);
    restored_stopped.render(&mut right);
    assert_eq!(sample_bits(&left), sample_bits(&right));

    // Tampered playback wires are rejected: playing must match the live/deferred
    // state, and started cannot contradict a live/awake/voiced source.
    let limits = SceneAudioCheckpointLimits {
        sample_rate: RATE,
        max_sources: 4,
        max_buses: 1,
        max_bytes: 65_536,
    };
    let mut tampered: serde_json::Value = serde_json::from_str(&stopped_json).unwrap();
    tampered["sources"][0]["playback"]["playing"] = serde_json::json!(true);
    let bad = SceneAudioCheckpoint::from_json(&tampered.to_string(), 65_536).unwrap();
    assert!(
        bad.prepare(
            &scene,
            |id| (id.0 == "src").then_some(owner),
            |_| Some(clip.clone()),
            limits
        )
        .is_err()
    );
    let mut tampered: serde_json::Value = serde_json::from_str(&stopped_json).unwrap();
    tampered["sources"][0]["playback"]["started"] = serde_json::json!(false);
    tampered["sources"][0]["descriptor"]["play_on_awake"] = serde_json::json!(true);
    let bad = SceneAudioCheckpoint::from_json(&tampered.to_string(), 65_536).unwrap();
    assert!(
        bad.prepare(
            &scene,
            |id| (id.0 == "src").then_some(owner),
            |_| Some(clip.clone()),
            limits
        )
        .is_err()
    );
}

#[test]
fn checkpoint_restores_deferred_play_on_awake_false_intent_and_pending_seek() {
    let clip = numbered_clip(8);
    let mut scene = SceneGraph::new(3);
    let holder = spawn(&mut scene, with_priority(source("tone", true, true), 10));
    let asleep = spawn(&mut scene, with_priority(source("tone", true, false), 200));
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(holder));
    assert!(!runtime.source_has_voice(asleep));

    // Explicit Play() on the sleeping lower-priority source enters admission,
    // loses to the live holder and stays deferred (state Playing + pending seek).
    assert!(runtime.set_source_time_samples(asleep, 3).unwrap());
    assert!(runtime.play_source(asleep).unwrap());
    assert!(!runtime.source_has_voice(asleep));
    assert_eq!(runtime.deferred_sources(), vec![asleep]);
    assert_eq!(runtime.source_wants_play(asleep), Some(true));
    assert_eq!(runtime.voice_evictions(), 0);

    let identify = |node: NodeId| {
        Some(ObjectId(
            if node == holder { "holder" } else { "asleep" }.into(),
        ))
    };
    let json = runtime
        .checkpoint(
            identify,
            |clip| Some(format!("pcm-{}", clip.frame_count())),
            65_536,
        )
        .unwrap()
        .to_json(65_536)
        .unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    let sources = value["sources"].as_array().unwrap();
    let asleep_json = sources.iter().find(|s| s["owner"] == "asleep").unwrap();
    assert_eq!(asleep_json["deferred"], true);
    assert_eq!(asleep_json["pending_seek_frame"], 3);
    // A deferred source's Playing intent derives from `deferred`, so the
    // optional playback wire is not written even though play_on_awake is false.
    assert!(asleep_json.get("playback").is_none(), "{json}");

    let limits = SceneAudioCheckpointLimits {
        sample_rate: RATE,
        max_sources: 1,
        max_buses: 1,
        max_bytes: 65_536,
    };
    let mut restored = SceneAudioCheckpoint::from_json(&json, 65_536)
        .unwrap()
        .prepare(
            &scene,
            |id| match id.0.as_str() {
                "holder" => Some(holder),
                "asleep" => Some(asleep),
                _ => None,
            },
            |_| Some(clip.clone()),
            limits,
        )
        .unwrap();
    assert_eq!(restored.deferred_sources(), vec![asleep]);
    assert_eq!(restored.source_wants_play(asleep), Some(true));
    assert_eq!(restored.source_play_on_awake(asleep), Some(false));
    assert!(!restored.source_has_voice(asleep));
    assert_eq!(restored.source_pending_seek_samples(asleep), Some(3));

    // Freeing the seat admits the restored deferred source at its pending seek
    // on both runtimes, and both produce identical samples.
    assert!(runtime.stop_source(holder).unwrap());
    assert!(restored.stop_source(holder).unwrap());
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    sync_clip(&mut restored, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(asleep));
    assert!(restored.is_source_playing(asleep));
    assert_eq!(runtime.source_time_samples(asleep), Some(3));
    assert_eq!(restored.source_time_samples(asleep), Some(3));
    let mut left = [[0.0; 2]; 3];
    let mut right = left;
    runtime.render(&mut left);
    restored.render(&mut right);
    assert_eq!(sample_bits(&left), sample_bits(&right));
}

#[test]
fn play_source_uses_current_descriptor_and_runtime_setters_after_stop() {
    let clip = numbered_clip(2);
    let mut scene = SceneGraph::new(2);
    let owner = spawn(&mut scene, source("tone", true, true));
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 2).unwrap();
    runtime.set_bus_gain(1, 0.5).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.stop_source(owner).unwrap());

    // Setters made while stopped are the current descriptor: play_source uses
    // the new gain, bus and non-looping flag for the fresh voice.
    assert!(runtime.set_source_gain(owner, 0.5).unwrap());
    assert!(runtime.set_source_bus(owner, 1).unwrap());
    assert!(runtime.set_source_looping(owner, false).unwrap());
    assert!(runtime.play_source(owner).unwrap());
    let mut out = [[0.0; 2]; 3];
    runtime.render(&mut out);
    assert_eq!(out[0], [0.025, -0.025]);
    assert_eq!(out[1], [0.05, -0.05]);
    // Non-looping the restart plays the 2-frame clip once and then consumes it.
    assert_eq!(out[2], [0.0; 2]);
    assert!(!runtime.is_source_playing(owner));
    assert_eq!(runtime.source_wants_play(owner), Some(false));
}

#[test]
fn play_source_respects_scene_inactive_pause_gate_and_resumes_on_sync() {
    let clip = numbered_clip(8);
    let mut scene = SceneGraph::new(2);
    let owner = spawn(&mut scene, source("tone", true, false));
    scene.set_active(owner, false).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(!runtime.source_has_voice(owner));

    // Explicit Play on a scene-inactive source allocates a seat but the scene
    // pause gate keeps it inaudible (same as a synchronize-created paused
    // voice); it is still Playing intent.
    assert!(runtime.play_source(owner).unwrap());
    assert!(runtime.source_has_voice(owner));
    assert!(!runtime.is_source_playing(owner));
    assert_eq!(runtime.source_wants_play(owner), Some(true));
    let mut out = [[0.0; 2]; 2];
    runtime.render(&mut out);
    assert_eq!(out, [[0.0; 2]; 2]);
    assert_eq!(runtime.source_time_samples(owner), Some(0));

    // Reactivating in the scene and syncing un-pauses the same voice.
    scene.set_active(owner, true).unwrap();
    sync_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(owner));
    runtime.render(&mut out);
    assert_eq!(out[0], [0.1, -0.1]);
    assert_eq!(out[1], [0.2, -0.2]);
}
