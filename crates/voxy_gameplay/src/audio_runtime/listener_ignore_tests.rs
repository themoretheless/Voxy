//! Unity `AudioSource.ignoreListenerPause` / `ignoreListenerVolume` parity
//! tests for `SceneAudioRuntime`: legacy exactness, paused advancement and
//! freeze equivalence, volume separation, setters, admission, empty listener
//! and checkpoint round-trips.

use super::*;
use crate::{
    AudioListener, AudioSource, SceneAudioCheckpoint, SceneAudioCheckpointLimits,
    extract_scene_audio,
};
use voxy_scene::{ObjectId, SceneGraph, Transform};

const RATE: u32 = 48_000;

fn constant_clip(value: f32, frames: usize) -> Clip {
    Clip::new(RATE, vec![[value; 2]; frames]).unwrap()
}

fn tone_clip(hz: f32, frames: usize) -> Clip {
    Clip::new(
        RATE,
        (0..frames)
            .map(|index| {
                let sample = (index as f32 * std::f32::consts::TAU * hz / RATE as f32).sin() * 0.5;
                [sample, sample]
            })
            .collect(),
    )
    .unwrap()
}

fn listener_scene(volume: f32, pause: bool) -> (SceneGraph, NodeId) {
    let mut scene = SceneGraph::new(64);
    let listener = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            listener,
            AudioListener {
                volume,
                pause,
                ..AudioListener::default()
            },
        )
        .unwrap();
    (scene, listener)
}

fn add_source(
    scene: &mut SceneGraph,
    asset: &str,
    gain: f32,
    ignore_pause: bool,
    ignore_volume: bool,
) -> NodeId {
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            AudioSource {
                asset: asset.into(),
                bus: 0,
                gain,
                looping: true,
                spatial: false,
                near: 1.0,
                far: 20.0,
                reverb_send: 1.0,
                ignore_listener_pause: ignore_pause,
                ignore_listener_volume: ignore_volume,
                ..Default::default()
            },
        )
        .unwrap();
    owner
}

fn bits(frames: &[[f32; 2]]) -> Vec<u32> {
    frames
        .iter()
        .flatten()
        .map(|sample| sample.to_bits())
        .collect()
}

#[test]
fn ignore_flags_deserialize_default_and_extract_into_descriptor() {
    let legacy = serde_json::json!({
        "asset": "tone",
        "bus": 0,
        "gain": 1.0,
        "looping": true,
        "spatial": false,
        "near": 1.0,
        "far": 20.0,
    });
    let parsed: AudioSource = serde_json::from_value(legacy.clone()).unwrap();
    assert!(!parsed.ignore_listener_pause);
    assert!(!parsed.ignore_listener_volume);
    assert!(parsed.valid());
    let value = serde_json::to_value(&parsed).unwrap();
    assert!(value.get("ignore_listener_pause").is_none());
    assert!(value.get("ignore_listener_volume").is_none());

    let mut enabled = legacy.clone();
    enabled["ignore_listener_pause"] = serde_json::json!(true);
    enabled["ignore_listener_volume"] = serde_json::json!(true);
    let parsed: AudioSource = serde_json::from_value(enabled.clone()).unwrap();
    assert!(parsed.ignore_listener_pause);
    assert!(parsed.ignore_listener_volume);
    assert!(parsed.valid());
    let value = serde_json::to_value(&parsed).unwrap();
    assert_eq!(value["ignore_listener_pause"], serde_json::json!(true));
    assert_eq!(value["ignore_listener_volume"], serde_json::json!(true));

    for (field, bad) in [
        ("ignore_listener_pause", serde_json::json!(1)),
        ("ignore_listener_pause", serde_json::json!("true")),
        ("ignore_listener_volume", serde_json::json!(0)),
        ("ignore_listener_volume", serde_json::json!(null)),
    ] {
        let mut invalid = enabled.clone();
        invalid[field] = bad;
        assert!(serde_json::from_value::<AudioSource>(invalid).is_err());
    }

    let (mut scene, _) = listener_scene(1.0, false);
    let owner = add_source(&mut scene, "tone", 1.0, true, false);
    let snapshot = extract_scene_audio(&scene, 32).unwrap();
    assert!(snapshot.sources[0].descriptor.ignore_listener_pause);
    assert!(!snapshot.sources[0].descriptor.ignore_listener_volume);
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    runtime
        .synchronize(&snapshot, |_| Ok(constant_clip(0.25, 1024)))
        .unwrap();
    assert_eq!(runtime.source_ignore_listener_pause(owner), Some(true));
    assert_eq!(runtime.source_ignore_listener_volume(owner), Some(false));
    // An owner from another scene is unknown and gets `None`.
    let (_, foreign) = listener_scene(1.0, false);
    assert_eq!(runtime.source_ignore_listener_pause(foreign), None);
    assert_eq!(runtime.source_ignore_listener_volume(foreign), None);

    // Extraction keeps the legacy default flags false and respects a snapshot
    // descriptor edit on the next sync without touching unrelated flags.
    let (mut legacy_scene, _) = listener_scene(1.0, false);
    add_source(&mut legacy_scene, "tone", 1.0, false, false);
    let legacy_snapshot = extract_scene_audio(&legacy_scene, 32).unwrap();
    assert!(!legacy_snapshot.sources[0].descriptor.ignore_listener_pause);
    assert!(!legacy_snapshot.sources[0].descriptor.ignore_listener_volume);
}

#[test]
fn ignore_pause_keeps_ignoring_source_advancing_while_others_freeze() {
    let (mut scene, _) = listener_scene(1.0, false);
    let keep = add_source(&mut scene, "keep", 1.0, true, false);
    let frozen = add_source(&mut scene, "frozen", 1.0, false, false);
    let mut runtime = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 32).unwrap(), |asset| {
            Ok(if asset == "keep" {
                constant_clip(0.25, 48_000)
            } else {
                constant_clip(0.5, 48_000)
            })
        })
        .unwrap();
    let keep_voice = runtime.source_voice_id(keep).unwrap();
    let frozen_voice = runtime.source_voice_id(frozen).unwrap();

    let mut normal = vec![[0.0; 2]; 64];
    runtime.render(&mut normal);
    assert!(normal.iter().all(|frame| *frame == [0.75, 0.75]));
    assert_eq!(runtime.source_time_samples(keep), Some(64));
    assert_eq!(runtime.source_time_samples(frozen), Some(64));

    assert!(runtime.set_listener_paused(true).unwrap());
    assert_eq!(runtime.listener_paused(), Some(true));
    let paused_time = runtime.source_time(keep).unwrap();
    let mut paused = vec![[0.0; 2]; 100];
    runtime.render(&mut paused);
    // Only the ignoring source is audible; the other voice is frozen silently.
    assert!(paused.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_time_samples(keep), Some(164));
    assert_eq!(runtime.source_time_samples(frozen), Some(64));
    assert!((runtime.source_time(keep).unwrap() - paused_time - 100.0 / 48_000.0).abs() < 1e-9);
    // The temporary pause does not leak into observable state, voice ids or
    // the mixer paused flag used by `is_source_playing`.
    assert_eq!(runtime.source_voice_id(keep), Some(keep_voice));
    assert_eq!(runtime.source_voice_id(frozen), Some(frozen_voice));
    assert!(runtime.is_source_playing(keep));
    assert!(runtime.is_source_playing(frozen));
    assert_eq!(runtime.source_paused(keep), Some(false));
    assert_eq!(runtime.source_paused(frozen), Some(false));

    assert!(runtime.set_listener_paused(false).unwrap());
    let mut resumed = vec![[0.0; 2]; 32];
    runtime.render(&mut resumed);
    assert!(resumed.iter().all(|frame| *frame == [0.75, 0.75]));
    assert_eq!(runtime.source_time_samples(keep), Some(196));
    assert_eq!(runtime.source_time_samples(frozen), Some(96));
    assert_eq!(runtime.source_voice_id(frozen), Some(frozen_voice));
}

#[test]
fn ignore_pause_equates_to_explicit_source_pause_and_resumes_bit_exactly() {
    let (mut scene, _) = listener_scene(1.0, false);
    let keep = add_source(&mut scene, "keep", 1.0, true, false);
    let frozen = add_source(&mut scene, "frozen", 1.0, false, false);
    let keep_clip = tone_clip(440.0, 4_800);
    let frozen_clip = tone_clip(660.0, 4_800);
    let snapshot = extract_scene_audio(&scene, 32).unwrap();
    let resolve = |asset: &str| -> Result<Clip, GameplayError> {
        Ok(if asset == "keep" {
            keep_clip.clone()
        } else {
            frozen_clip.clone()
        })
    };
    let mut paused_listener = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    let mut explicit_pause = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    paused_listener.synchronize(&snapshot, resolve).unwrap();
    explicit_pause.synchronize(&snapshot, resolve).unwrap();

    let mut control = vec![[0.0; 2]; 123];
    let mut actual = vec![[0.0; 2]; 123];
    paused_listener.render(&mut control);
    explicit_pause.render(&mut actual);
    assert_eq!(bits(&control), bits(&actual));
    let keep_cursor = paused_listener.source_time_samples(keep).unwrap();
    let frozen_cursor = paused_listener.source_time_samples(frozen).unwrap();
    let keep_voice = paused_listener.source_voice_id(keep).unwrap();

    // Listener pause with one ignoring voice must be indistinguishable from
    // explicitly pausing every other voice; the ignoring voice keeps advancing.
    paused_listener.set_listener_paused(true).unwrap();
    assert!(explicit_pause.set_source_paused(frozen, true).unwrap());
    for block in [17_usize, 64, 130] {
        let mut control = vec![[0.0; 2]; block];
        let mut actual = vec![[0.0; 2]; block];
        paused_listener.render(&mut control);
        explicit_pause.render(&mut actual);
        assert_eq!(bits(&control), bits(&actual));
        assert!(actual.iter().flatten().any(|sample| *sample != 0.0));
    }
    assert_eq!(
        paused_listener.source_time_samples(keep),
        Some(keep_cursor + 211)
    );
    assert_eq!(
        paused_listener.source_time_samples(frozen),
        Some(frozen_cursor)
    );
    assert_eq!(paused_listener.source_voice_id(keep), Some(keep_voice));

    // Unpausing restores the other source exactly where it froze and both
    // runtimes continue bit-identically (also across block boundaries).
    paused_listener.set_listener_paused(false).unwrap();
    explicit_pause.set_source_paused(frozen, false).unwrap();
    for block in [31_usize, 257, 19] {
        let mut control = vec![[0.0; 2]; block];
        let mut actual = vec![[0.0; 2]; block];
        paused_listener.render(&mut control);
        explicit_pause.render(&mut actual);
        assert_eq!(bits(&control), bits(&actual));
    }
    assert_eq!(
        paused_listener.source_time_samples(frozen),
        Some(frozen_cursor + 307)
    );
    assert_eq!(
        paused_listener.source_time_samples(keep),
        Some(keep_cursor + 211 + 307)
    );
    assert_eq!(paused_listener.listener_paused(), Some(false));
    assert_eq!(explicit_pause.source_paused(frozen), Some(false));
}

#[test]
fn ignore_pause_composes_with_overrides_and_scene_inactivity() {
    let (mut scene, _) = listener_scene(1.0, true);
    let keep = add_source(&mut scene, "keep", 1.0, true, false);
    let other = add_source(&mut scene, "other", 1.0, true, false);
    let inactive = add_source(&mut scene, "inactive", 1.0, true, false);
    scene.set_active(inactive, false).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 3, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 32).unwrap(), |_| {
            Ok(constant_clip(0.25, 48_000))
        })
        .unwrap();

    // An explicit pause still wins over ignore_listener_pause.
    assert!(runtime.set_source_paused(keep, true).unwrap());
    let mut out = vec![[0.0; 2]; 40];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_time_samples(keep), Some(0));
    assert_eq!(runtime.source_time_samples(other), Some(40));
    assert_eq!(runtime.source_time_samples(inactive), Some(0));
    assert!(!runtime.is_source_playing(inactive));
    assert!(runtime.source_has_voice(inactive));

    assert!(runtime.set_source_paused(keep, false).unwrap());
    let mut out = vec![[0.0; 2]; 30];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.5, 0.5]));
    assert_eq!(runtime.source_time_samples(keep), Some(30));
    assert_eq!(runtime.source_time_samples(other), Some(70));
    assert_eq!(runtime.source_time_samples(inactive), Some(0));

    // Pausing the other ignoring source freezes only it; the explicit pause
    // override persists across listener unpause.
    assert!(runtime.set_source_paused(other, true).unwrap());
    let mut out = vec![[0.0; 2]; 20];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_time_samples(keep), Some(50));
    assert_eq!(runtime.source_time_samples(other), Some(70));

    runtime.set_listener_paused(false).unwrap();
    let mut out = vec![[0.0; 2]; 25];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_time_samples(keep), Some(75));
    assert_eq!(runtime.source_time_samples(other), Some(70));
    assert_eq!(runtime.source_time_samples(inactive), Some(0));
    assert_eq!(runtime.source_paused(other), Some(true));

    assert!(runtime.set_source_paused(other, false).unwrap());
    let mut out = vec![[0.0; 2]; 5];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.5, 0.5]));
    assert_eq!(runtime.source_time_samples(keep), Some(80));
    assert_eq!(runtime.source_time_samples(other), Some(75));
    assert_eq!(runtime.source_time_samples(inactive), Some(0));
}

#[test]
fn ignore_pause_handles_sources_added_and_stopped_while_paused() {
    let (mut scene, _) = listener_scene(1.0, true);
    let keep = add_source(&mut scene, "keep", 1.0, true, false);
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 32).unwrap(), |_| {
            Ok(constant_clip(0.25, 48_000))
        })
        .unwrap();
    let mut out = vec![[0.0; 2]; 40];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_time_samples(keep), Some(40));

    // Sources that first appear while the listener is already paused: a normal
    // one starts frozen, an ignoring one starts advancing immediately.
    let normal = add_source(&mut scene, "normal", 1.0, false, false);
    let new_keep = add_source(&mut scene, "new-keep", 1.0, true, false);
    runtime
        .synchronize(&extract_scene_audio(&scene, 32).unwrap(), |_| {
            Ok(constant_clip(0.25, 48_000))
        })
        .unwrap();
    assert!(runtime.source_voice_id(normal).is_some());
    let mut out = vec![[0.0; 2]; 50];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.5, 0.5]));
    assert_eq!(runtime.source_time_samples(keep), Some(90));
    assert_eq!(runtime.source_time_samples(new_keep), Some(50));
    assert_eq!(runtime.source_time_samples(normal), Some(0));

    // Stopping an ignoring source while paused makes it silent immediately.
    assert!(runtime.stop_source(new_keep).unwrap());
    let mut out = vec![[0.0; 2]; 20];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_time_samples(keep), Some(110));
    assert_eq!(runtime.source_time_samples(new_keep), None);
    assert_eq!(runtime.source_time_samples(normal), Some(0));

    // A source explicitly played while paused gets a live seat but stays
    // frozen; unpausing lets it advance from zero.
    assert!(runtime.play_source(normal).unwrap());
    assert!(runtime.source_has_voice(normal));
    let mut out = vec![[0.0; 2]; 30];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_time_samples(normal), Some(0));
    assert_eq!(runtime.source_time_samples(keep), Some(140));

    runtime.set_listener_paused(false).unwrap();
    let mut out = vec![[0.0; 2]; 10];
    runtime.render(&mut out);
    assert_eq!(runtime.source_time_samples(normal), Some(10));
    assert_eq!(runtime.source_time_samples(keep), Some(150));

    // A stopped ignoring source stays silent while paused until played again;
    // once played it advances during the paused listener.
    runtime.set_listener_paused(true).unwrap();
    assert!(runtime.stop_source(new_keep).unwrap());
    let mut out = vec![[0.0; 2]; 15];
    runtime.render(&mut out);
    assert_eq!(runtime.source_time_samples(new_keep), None);
    assert_eq!(runtime.source_time_samples(keep), Some(165));
    assert_eq!(runtime.source_time_samples(normal), Some(10));
    assert!(runtime.play_source(new_keep).unwrap());
    let mut out = vec![[0.0; 2]; 15];
    runtime.render(&mut out);
    assert_eq!(runtime.source_time_samples(new_keep), Some(15));
    assert_eq!(runtime.source_time_samples(keep), Some(180));
    assert_eq!(runtime.source_time_samples(normal), Some(10));
    assert!(out.iter().all(|frame| *frame == [0.5, 0.5]));
}

#[test]
fn ignore_flags_leave_priority_admission_and_voice_stealing_unchanged() {
    // A deferred ignoring source is not treated as a paused candidate: the
    // higher-priority normal source wins the only seat.
    let (mut scene, _) = listener_scene(1.0, true);
    let high = add_source(&mut scene, "high", 1.0, false, false);
    let low = add_source(&mut scene, "low", 1.0, true, false);
    scene
        .component_mut::<AudioSource>(high)
        .unwrap()
        .unwrap()
        .priority = 0;
    scene
        .component_mut::<AudioSource>(low)
        .unwrap()
        .unwrap()
        .priority = 200;
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 32).unwrap(), |_| {
            Ok(constant_clip(0.25, 48_000))
        })
        .unwrap();
    assert!(runtime.source_voice_id(high).is_some());
    assert_eq!(runtime.source_voice_id(low), None);
    assert_eq!(runtime.deferred_sources(), vec![low]);
    assert_eq!(runtime.voice_evictions(), 0);
    let mut out = vec![[0.0; 2]; 20];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.0, 0.0]));
    assert_eq!(runtime.source_time_samples(high), Some(0));
    assert_eq!(runtime.source_time_samples(low), None);

    // Freeing the seat admits the deferred ignoring source; it then advances
    // while the listener remains paused.
    assert!(runtime.stop_source(high).unwrap());
    runtime
        .synchronize(&extract_scene_audio(&scene, 32).unwrap(), |_| {
            Ok(constant_clip(0.25, 48_000))
        })
        .unwrap();
    assert!(runtime.source_voice_id(low).is_some());
    assert!(runtime.deferred_sources().is_empty());
    let mut out = vec![[0.0; 2]; 20];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_time_samples(low), Some(20));

    // Equal-priority stealing still follows the newest-admission rule with an
    // ignoring newcomer; the evicted source becomes deferred. The newcomer is
    // added after the first sync so `old` holds a live voice.
    let (mut under_construction, _) = listener_scene(1.0, false);
    let old = add_source(&mut under_construction, "old", 1.0, false, false);
    let mut stealing = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    stealing
        .synchronize(
            &extract_scene_audio(&under_construction, 32).unwrap(),
            |_| Ok(constant_clip(0.25, 48_000)),
        )
        .unwrap();
    assert!(stealing.source_voice_id(old).is_some());
    let newcomer = add_source(&mut under_construction, "new", 1.0, true, true);
    stealing
        .synchronize(
            &extract_scene_audio(&under_construction, 32).unwrap(),
            |_| Ok(constant_clip(0.25, 48_000)),
        )
        .unwrap();
    assert_eq!(stealing.voice_evictions(), 1);
    assert_eq!(stealing.source_voice_id(old), None);
    assert!(stealing.source_voice_id(newcomer).is_some());
    assert_eq!(stealing.deferred_sources(), vec![old]);
    let mut out = vec![[0.0; 2]; 30];
    stealing.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(stealing.source_time_samples(newcomer), Some(30));
    // Resynchronizing the same snapshot does not thrash the admission.
    stealing
        .synchronize(
            &extract_scene_audio(&under_construction, 32).unwrap(),
            |_| Ok(constant_clip(0.25, 48_000)),
        )
        .unwrap();
    assert_eq!(stealing.voice_evictions(), 1);
    assert!(stealing.source_voice_id(newcomer).is_some());
}

#[test]
fn ignore_volume_keeps_source_unattenuated_at_half_and_zero_while_others_scale() {
    let (mut scene, _) = listener_scene(0.5, false);
    let keep = add_source(&mut scene, "keep", 1.0, false, true);
    let scaled = add_source(&mut scene, "scaled", 1.0, false, false);
    let mut runtime = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 32).unwrap(), |asset| {
            Ok(if asset == "keep" {
                constant_clip(0.25, 48_000)
            } else {
                constant_clip(0.5, 48_000)
            })
        })
        .unwrap();
    let keep_voice = runtime.source_voice_id(keep).unwrap();
    let scaled_voice = runtime.source_voice_id(scaled).unwrap();

    // 0.25 (ignored) + 0.5 * 0.5 (scaled) = 0.5.
    let mut out = vec![[0.0; 2]; 8];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.5, 0.5]));
    assert_eq!(runtime.source_time_samples(keep), Some(8));
    assert_eq!(runtime.source_time_samples(scaled), Some(8));

    // Listener volume 0 still leaves the ignoring source audible; the other
    // source contributes silence.
    assert!(runtime.set_listener_volume(0.0).unwrap());
    let mut out = vec![[0.0; 2]; 8];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_voice_id(keep), Some(keep_voice));
    assert_eq!(runtime.source_voice_id(scaled), Some(scaled_voice));

    // Back to the legacy bypass at 1.0, then a quarter volume for separation.
    assert!(runtime.set_listener_volume(1.0).unwrap());
    let mut out = vec![[0.0; 2]; 8];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.75, 0.75]));
    assert!(runtime.set_listener_volume(0.25).unwrap());
    let mut out = vec![[0.0; 2]; 8];
    runtime.render(&mut out);
    // 0.25 (ignored) + 0.5 * 0.25 = 0.375.
    assert!(out.iter().all(|frame| *frame == [0.375, 0.375]));

    // Changing the listener volume never restarts either voice.
    assert_eq!(runtime.source_voice_id(keep), Some(keep_voice));
    assert_eq!(runtime.source_voice_id(scaled), Some(scaled_voice));
    assert_eq!(runtime.source_time_samples(keep), Some(32));
    assert_eq!(runtime.source_time_samples(scaled), Some(32));

    // A scene with only non-ignoring sources keeps the legacy post-multiply
    // path at half volume: 0.5 * 0.5.
    let (mut plain_scene, _) = listener_scene(0.5, false);
    let plain = add_source(&mut plain_scene, "plain", 1.0, false, false);
    let mut plain_runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    plain_runtime
        .synchronize(&extract_scene_audio(&plain_scene, 32).unwrap(), |_| {
            Ok(constant_clip(0.5, 48_000))
        })
        .unwrap();
    let mut out = vec![[0.0; 2]; 8];
    plain_runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert!(plain_runtime.source_voice_id(plain).is_some());
}

#[test]
fn ignore_volume_only_scene_is_bit_identical_at_any_listener_volume() {
    let (mut scene, _) = listener_scene(1.0, false);
    add_source(&mut scene, "keep", 1.0, false, true);
    let clip = tone_clip(440.0, 4_800);
    let snapshot = extract_scene_audio(&scene, 32).unwrap();
    let mut control = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    control
        .synchronize(&snapshot, |_| Ok(clip.clone()))
        .unwrap();
    runtime
        .synchronize(&snapshot, |_| Ok(clip.clone()))
        .unwrap();

    for volume in [0.5_f32, 0.0, 0.25] {
        assert!(runtime.set_listener_volume(volume).unwrap());
        let mut expected = vec![[0.0; 2]; 77];
        let mut actual = vec![[0.0; 2]; 77];
        control.render(&mut expected);
        runtime.render(&mut actual);
        assert_eq!(bits(&expected), bits(&actual), "volume {volume}");
    }
}

#[test]
fn ignore_pause_and_ignore_volume_compose() {
    let (mut scene, _) = listener_scene(0.5, false);
    let both = add_source(&mut scene, "both", 1.0, true, true);
    let pause_only = add_source(&mut scene, "pause-only", 1.0, true, false);
    let normal = add_source(&mut scene, "normal", 1.0, false, false);
    let mut runtime = SceneAudioRuntime::new(RATE, 3, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 32).unwrap(), |asset| {
            Ok(match asset {
                "both" => constant_clip(0.25, 48_000),
                "pause-only" => constant_clip(0.5, 48_000),
                _ => constant_clip(0.25, 48_000),
            })
        })
        .unwrap();

    // Unpaused: 0.25 (ignored) + 0.5 * 0.5 + 0.25 * 0.5 = 0.625.
    let mut out = vec![[0.0; 2]; 10];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.625, 0.625]));
    assert_eq!(runtime.source_time_samples(both), Some(10));
    assert_eq!(runtime.source_time_samples(pause_only), Some(10));
    assert_eq!(runtime.source_time_samples(normal), Some(10));

    // Paused: `both` and `pause_only` advance; `normal` is frozen. Volume
    // still scales `pause_only` (0.25) and leaves `both` at 0.25 -> 0.5.
    assert!(runtime.set_listener_paused(true).unwrap());
    let mut out = vec![[0.0; 2]; 20];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.5, 0.5]));
    assert_eq!(runtime.source_time_samples(both), Some(30));
    assert_eq!(runtime.source_time_samples(pause_only), Some(30));
    assert_eq!(runtime.source_time_samples(normal), Some(10));

    // Volume 0 while paused: only the ignore-volume source sounds.
    assert!(runtime.set_listener_volume(0.0).unwrap());
    let mut out = vec![[0.0; 2]; 10];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_time_samples(both), Some(40));
    assert_eq!(runtime.source_time_samples(pause_only), Some(40));
    assert_eq!(runtime.source_time_samples(normal), Some(10));

    // Volume 1 while paused: both advancing sources sound at unity.
    assert!(runtime.set_listener_volume(1.0).unwrap());
    let mut out = vec![[0.0; 2]; 10];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.75, 0.75]));
    assert_eq!(runtime.source_time_samples(both), Some(50));
    assert_eq!(runtime.source_time_samples(pause_only), Some(50));
    assert_eq!(runtime.source_time_samples(normal), Some(10));

    runtime.set_listener_paused(false).unwrap();
    let mut out = vec![[0.0; 2]; 5];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [1.0, 1.0]));
    assert_eq!(runtime.source_time_samples(normal), Some(15));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers source flag setters, listener pause, authored sync updates and unknown owners"
)]
fn ignore_flag_setters_and_sync_updates_do_not_restart_voices() {
    let (mut scene, _) = listener_scene(0.5, false);
    let first = add_source(&mut scene, "first", 1.0, false, false);
    let second = add_source(&mut scene, "second", 1.0, false, false);
    let mut runtime = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 32).unwrap(), |asset| {
            Ok(if asset == "first" {
                constant_clip(0.25, 48_000)
            } else {
                constant_clip(0.5, 48_000)
            })
        })
        .unwrap();
    let first_voice = runtime.source_voice_id(first).unwrap();
    let second_voice = runtime.source_voice_id(second).unwrap();
    let mut out = vec![[0.0; 2]; 10];
    runtime.render(&mut out);
    // 0.5 * (0.25 + 0.5) = 0.375.
    assert!(out.iter().all(|frame| *frame == [0.375, 0.375]));

    assert!(
        runtime
            .set_source_ignore_listener_volume(first, true)
            .unwrap()
    );
    assert_eq!(runtime.source_ignore_listener_volume(first), Some(true));
    assert_eq!(runtime.source_voice_id(first), Some(first_voice));
    let mut out = vec![[0.0; 2]; 10];
    runtime.render(&mut out);
    // 0.25 (ignored) + 0.5 * 0.5 = 0.5.
    assert!(out.iter().all(|frame| *frame == [0.5, 0.5]));
    assert_eq!(runtime.source_time_samples(first), Some(20));
    assert_eq!(runtime.source_time_samples(second), Some(20));

    assert!(
        runtime
            .set_source_ignore_listener_volume(first, false)
            .unwrap()
    );
    let mut out = vec![[0.0; 2]; 10];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.375, 0.375]));

    // Toggling ignore_listener_pause while the listener is already paused
    // changes behaviour on the very next render without restarting a voice.
    runtime.set_listener_paused(true).unwrap();
    let mut out = vec![[0.0; 2]; 10];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.0, 0.0]));
    assert_eq!(runtime.source_time_samples(first), Some(30));
    assert!(
        runtime
            .set_source_ignore_listener_pause(first, true)
            .unwrap()
    );
    let mut out = vec![[0.0; 2]; 10];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.125, 0.125]));
    assert_eq!(runtime.source_time_samples(first), Some(40));
    assert_eq!(runtime.source_time_samples(second), Some(30));
    assert_eq!(runtime.source_voice_id(first), Some(first_voice));
    assert_eq!(runtime.source_voice_id(second), Some(second_voice));

    assert!(
        runtime
            .set_source_ignore_listener_pause(first, false)
            .unwrap()
    );
    let mut out = vec![[0.0; 2]; 10];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.0, 0.0]));
    assert_eq!(runtime.source_time_samples(first), Some(40));

    // Authored snapshot changes re-derive the descriptor fields without a
    // restart as well.
    let mut snapshot = extract_scene_audio(&scene, 32).unwrap();
    let first_snapshot = snapshot
        .sources
        .iter_mut()
        .find(|source| source.owner == first)
        .unwrap();
    first_snapshot.descriptor.ignore_listener_pause = true;
    first_snapshot.descriptor.ignore_listener_volume = true;
    snapshot.listener.as_mut().unwrap().pause = true;
    runtime
        .synchronize(&snapshot, |_| Ok(constant_clip(0.25, 48_000)))
        .unwrap();
    assert_eq!(runtime.source_ignore_listener_pause(first), Some(true));
    assert_eq!(runtime.source_ignore_listener_volume(first), Some(true));
    assert_eq!(runtime.source_voice_id(first), Some(first_voice));
    assert_eq!(runtime.source_voice_id(second), Some(second_voice));
    let mut out = vec![[0.0; 2]; 10];
    runtime.render(&mut out);
    // Listener is paused (snapshot re-derives listener.pause = true): only
    // the now-ignoring first source is audible and advances; the second stays
    // frozen. Its ignore_listener_volume flag also keeps it at 0.25.
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_time_samples(first), Some(50));
    assert_eq!(runtime.source_time_samples(second), Some(30));

    // A known owner accepts the setter even when the flag is already false;
    // unknown owners are rejected without changing state.
    assert!(
        runtime
            .set_source_ignore_listener_pause(second, false)
            .unwrap()
    );
    assert_eq!(runtime.source_ignore_listener_pause(second), Some(false));
    let (_, foreign) = listener_scene(1.0, false);
    assert!(
        !runtime
            .set_source_ignore_listener_pause(foreign, true)
            .unwrap()
    );
    assert!(
        !runtime
            .set_source_ignore_listener_volume(foreign, true)
            .unwrap()
    );
    assert_eq!(runtime.source_ignore_listener_pause(foreign), None);
}

#[test]
fn ignore_flags_do_not_affect_listenerless_scenes() {
    let mut scene = SceneGraph::new(2);
    let owner = add_source(&mut scene, "tone", 1.0, true, true);
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 32).unwrap(), |_| {
            Ok(constant_clip(0.25, 48_000))
        })
        .unwrap();
    assert_eq!(runtime.listener_volume(), None);
    assert_eq!(runtime.listener_paused(), None);
    assert_eq!(runtime.source_ignore_listener_pause(owner), Some(true));
    assert_eq!(runtime.source_ignore_listener_volume(owner), Some(true));
    assert!(!runtime.set_listener_volume(0.5).unwrap());
    assert!(!runtime.set_listener_paused(true).unwrap());
    let mut out = vec![[0.0; 2]; 16];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_time_samples(owner), Some(16));

    // The listenerless path is unchanged: identical scene without flags is
    // bit-identical.
    let mut control_scene = SceneGraph::new(2);
    add_source(&mut control_scene, "tone", 1.0, false, false);
    let mut control = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    control
        .synchronize(&extract_scene_audio(&control_scene, 32).unwrap(), |_| {
            Ok(constant_clip(0.25, 48_000))
        })
        .unwrap();
    let mut expected = vec![[0.0; 2]; 16];
    control.render(&mut expected);
    assert_eq!(bits(&out), bits(&expected));
}

#[test]
fn ignore_pause_shared_reverb_and_bus_ramp_advance_deterministically() {
    let build = || {
        let (mut scene, _) = listener_scene(1.0, false);
        let keep = add_source(&mut scene, "keep", 1.0, true, false);
        let frozen = add_source(&mut scene, "frozen", 1.0, false, false);
        // A reverb zone containing the listener (shared post-mix reverb).
        let zone = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(zone, crate::AudioReverb::default())
            .unwrap();
        (scene, keep, frozen)
    };
    let (scene, keep, frozen) = build();
    let clip = tone_clip(220.0, 4_800);
    let snapshot = extract_scene_audio(&scene, 32).unwrap();
    let mut first = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    let mut second = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    first.synchronize(&snapshot, |_| Ok(clip.clone())).unwrap();
    second.synchronize(&snapshot, |_| Ok(clip.clone())).unwrap();

    // A bus gain ramp is mixer-global: it keeps advancing while the ignoring
    // voice renders during listener pause.
    first.ramp_bus_gain(0, 0.25, 128).unwrap();
    second.ramp_bus_gain(0, 0.25, 128).unwrap();
    let mut warmup = vec![[0.0; 2]; 8];
    let mut warmup_control = warmup.clone();
    first.render(&mut warmup);
    second.render(&mut warmup_control);
    assert_eq!(bits(&warmup), bits(&warmup_control));
    let keep_before = first.source_time_samples(keep).unwrap();
    let frozen_before = first.source_time_samples(frozen).unwrap();

    first.set_listener_paused(true).unwrap();
    second.set_listener_paused(true).unwrap();
    for block in [16_usize, 16, 32] {
        let mut a = vec![[0.0; 2]; block];
        let mut b = vec![[0.0; 2]; block];
        first.render(&mut a);
        second.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        assert!(a.iter().flatten().any(|sample| *sample != 0.0));
    }
    assert_eq!(first.source_time_samples(keep), Some(keep_before + 64));
    assert_eq!(first.source_time_samples(frozen), Some(frozen_before));
    assert!((first.bus_gain(0).unwrap() - 0.578125).abs() < 1e-6);
    assert_eq!(second.bus_gain(0), first.bus_gain(0));

    first.set_listener_paused(false).unwrap();
    second.set_listener_paused(false).unwrap();
    for block in [37_usize, 64] {
        let mut a = vec![[0.0; 2]; block];
        let mut b = vec![[0.0; 2]; block];
        first.render(&mut a);
        second.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
    }
    assert_eq!(first.source_time_samples(frozen), Some(frozen_before + 101));
    assert_eq!(
        first.source_time_samples(keep),
        Some(keep_before + 64 + 101)
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers checkpoint round-trip while paused, legacy wire bytes, tamper rejection and continuation"
)]
fn ignore_flags_checkpoint_roundtrip_legacy_bytes_and_paused_continuation() {
    let build = || {
        let (mut scene, _) = listener_scene(0.5, true);
        let a = add_source(&mut scene, "tone", 0.75, true, true);
        let b = add_source(&mut scene, "tone", 0.4, false, false);
        (scene, a, b)
    };
    let (scene, source_a, source_b) = build();
    let (fresh, fresh_a, fresh_b) = build();
    let clip = tone_clip(330.0, 4_800);
    let mut original = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    original
        .synchronize(&extract_scene_audio(&scene, 32).unwrap(), |_| {
            Ok(clip.clone())
        })
        .unwrap();
    original.render(&mut vec![[0.0; 2]; 37]);
    assert_eq!(original.source_time_samples(source_a), Some(37));
    assert_eq!(original.source_time_samples(source_b), Some(0));

    let identify = |node: NodeId| -> Option<ObjectId> {
        if node == source_a {
            Some(ObjectId("a".into()))
        } else if node == source_b {
            Some(ObjectId("b".into()))
        } else {
            None
        }
    };
    let saved = original
        .checkpoint(identify, |_| Some("pcm".into()), 131_072)
        .unwrap();
    let json = saved.to_json(131_072).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        value["sources"][0]["descriptor"]["ignore_listener_pause"],
        serde_json::json!(true)
    );
    assert_eq!(
        value["sources"][0]["descriptor"]["ignore_listener_volume"],
        serde_json::json!(true)
    );
    assert!(
        value["sources"][1]["descriptor"]
            .get("ignore_listener_pause")
            .is_none()
    );
    assert!(
        value["sources"][1]["descriptor"]
            .get("ignore_listener_volume")
            .is_none()
    );

    let limits = SceneAudioCheckpointLimits {
        sample_rate: RATE,
        max_sources: 2,
        max_buses: 1,
        max_bytes: 131_072,
    };
    let parsed = SceneAudioCheckpoint::from_json(&json, 131_072).unwrap();
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "a" => Some(fresh_a),
        "b" => Some(fresh_b),
        _ => None,
    };
    let mut restored = parsed
        .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
        .unwrap();
    assert_eq!(restored.listener_paused(), Some(true));
    assert_eq!(restored.listener_volume(), Some(0.5));
    assert_eq!(restored.source_ignore_listener_pause(fresh_a), Some(true));
    assert_eq!(restored.source_ignore_listener_volume(fresh_a), Some(true));
    assert_eq!(restored.source_ignore_listener_pause(fresh_b), Some(false));
    assert_eq!(restored.source_ignore_listener_volume(fresh_b), Some(false));
    assert_eq!(restored.source_time_samples(fresh_a), Some(37));
    assert_eq!(restored.source_time_samples(fresh_b), Some(0));

    // While paused, the restored ignoring voice keeps advancing; the other
    // stays frozen, and both runtimes remain bit-identical.
    for block in [13_usize, 64, 100] {
        let mut a = vec![[0.0; 2]; block];
        let mut b = vec![[0.0; 2]; block];
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
    }
    assert_eq!(original.source_time_samples(source_a), Some(214));
    assert_eq!(original.source_time_samples(source_b), Some(0));
    assert_eq!(restored.source_time_samples(fresh_a), Some(214));
    assert_eq!(restored.source_time_samples(fresh_b), Some(0));

    original.set_listener_paused(false).unwrap();
    restored.set_listener_paused(false).unwrap();
    for block in [31_usize, 11, 128] {
        let mut a = vec![[0.0; 2]; block];
        let mut b = vec![[0.0; 2]; block];
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
    }
    assert_eq!(original.source_time_samples(source_b), Some(170));
    assert_eq!(restored.source_time_samples(fresh_b), Some(170));

    // Descriptor booleans are serde-validated on restore.
    let mut tampered: serde_json::Value = serde_json::from_str(&json).unwrap();
    tampered["sources"][0]["descriptor"]["ignore_listener_pause"] = serde_json::json!("yes");
    assert!(SceneAudioCheckpoint::from_json(&tampered.to_string(), 131_072).is_err());

    // Legacy wire (fields stripped) restores both flags to their `false`
    // default. A default-flag scene emits neither field at all.
    let mut stripped: serde_json::Value = serde_json::from_str(&json).unwrap();
    for source in stripped["sources"].as_array_mut().unwrap() {
        let descriptor = source["descriptor"].as_object_mut().unwrap();
        descriptor.remove("ignore_listener_pause");
        descriptor.remove("ignore_listener_volume");
    }
    let legacy = SceneAudioCheckpoint::from_json(&stripped.to_string(), 131_072).unwrap();
    let legacy_restored = legacy
        .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
        .unwrap();
    assert_eq!(
        legacy_restored.source_ignore_listener_pause(fresh_a),
        Some(false)
    );
    assert_eq!(
        legacy_restored.source_ignore_listener_volume(fresh_a),
        Some(false)
    );
    assert_eq!(
        legacy_restored.source_ignore_listener_pause(fresh_b),
        Some(false)
    );
    assert_eq!(
        legacy_restored.source_ignore_listener_volume(fresh_b),
        Some(false)
    );

    let legacy_build = || {
        let (mut scene, _) = listener_scene(1.0, false);
        let a = add_source(&mut scene, "tone", 0.75, false, false);
        let b = add_source(&mut scene, "tone", 0.4, false, false);
        (scene, a, b)
    };
    let (legacy_scene, legacy_a, legacy_b) = legacy_build();
    let mut legacy_runtime = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    legacy_runtime
        .synchronize(&extract_scene_audio(&legacy_scene, 32).unwrap(), |_| {
            Ok(clip.clone())
        })
        .unwrap();
    legacy_runtime.render(&mut [[0.0; 2]; 11]);
    let identify_legacy = |node: NodeId| -> Option<ObjectId> {
        if node == legacy_a {
            Some(ObjectId("a".into()))
        } else if node == legacy_b {
            Some(ObjectId("b".into()))
        } else {
            None
        }
    };
    let legacy_json = legacy_runtime
        .checkpoint(identify_legacy, |_| Some("pcm".into()), 131_072)
        .unwrap()
        .to_json(131_072)
        .unwrap();
    assert!(
        !legacy_json.contains("ignore_listener_pause"),
        "{legacy_json}"
    );
    assert!(
        !legacy_json.contains("ignore_listener_volume"),
        "{legacy_json}"
    );
}

#[test]
fn ignore_volume_scaled_render_leaves_in_flight_ramp_checkpoint_state_identical() {
    let (mut scene, _) = listener_scene(0.5, false);
    let keep = add_source(&mut scene, "tone", 1.0, false, true);
    let normal = add_source(&mut scene, "tone", 1.0, false, false);
    let clip = constant_clip(0.25, 4_800);
    let snapshot = extract_scene_audio(&scene, 32).unwrap();
    let mut scaled = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    let mut plain = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    scaled.synchronize(&snapshot, |_| Ok(clip.clone())).unwrap();
    plain.synchronize(&snapshot, |_| Ok(clip.clone())).unwrap();
    plain.set_listener_volume(1.0).unwrap();

    for runtime in [&mut scaled, &mut plain] {
        runtime.ramp_source_gain(keep, 0.3, 16).unwrap();
        runtime.ramp_source_gain(normal, 0.6, 9).unwrap();
        runtime.ramp_bus_gain(0, 0.5, 11).unwrap();
    }
    for block in [5_usize, 7, 4, 6] {
        let mut a = vec![[0.0; 2]; block];
        let mut b = vec![[0.0; 2]; block];
        scaled.render(&mut a);
        plain.render(&mut b);
    }
    // The scaled path changes only output contributions: every in-flight
    // voice/bus gain ramp advanced exactly as in the legacy path.
    let identify = |node: NodeId| -> Option<ObjectId> {
        if node == keep {
            Some(ObjectId("keep".into()))
        } else if node == normal {
            Some(ObjectId("normal".into()))
        } else {
            None
        }
    };
    let scaled_json = scaled
        .checkpoint(identify, |_| Some("pcm".into()), 131_072)
        .unwrap()
        .to_json(131_072)
        .unwrap();
    let plain_json = plain
        .checkpoint(identify, |_| Some("pcm".into()), 131_072)
        .unwrap()
        .to_json(131_072)
        .unwrap();
    let scaled_value: serde_json::Value = serde_json::from_str(&scaled_json).unwrap();
    let plain_value: serde_json::Value = serde_json::from_str(&plain_json).unwrap();
    assert_eq!(scaled_value["mixer"], plain_value["mixer"]);
    assert_eq!(scaled_value["sources"], plain_value["sources"]);
    assert_ne!(
        scaled_value["listener_motion"]["volume"],
        plain_value["listener_motion"]["volume"]
    );
}
