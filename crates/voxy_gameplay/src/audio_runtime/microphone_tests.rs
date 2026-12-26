//! Runtime and checkpoint coverage for `game.audio-microphone.v1`.
//!
//! Covers strict push validation, the bounded ring buffer (capacity, oldest
//! drop, oversized pushes), clip synthesis and resampling, live-loopback
//! restarts on new PCM, one-shot looping, gain/pan/spatial routing,
//! play_on_awake/play_source/stop, transient snapshots and the legacy asset
//! path staying intact.

use super::*;
use crate::audio_scene::{AudioMicrophoneElement, AudioRange};
use crate::{
    AudioListener, AudioSampleProviderElement, AudioSource, SceneAudioCheckpoint,
    SceneAudioCheckpointLimits, extract_scene_audio,
};
use voxy_scene::{ObjectId, SceneGraph, Transform};

const RATE: u32 = 48_000;
const LIMIT: usize = 1_000_000;

fn microphone(rate: u32, buffer_seconds: f32, looping: bool) -> AudioMicrophoneElement {
    AudioMicrophoneElement {
        device: None,
        sample_rate_hz: rate,
        buffer_seconds,
        looping,
    }
}

fn microphone_source(looping: bool, gain: f32) -> AudioSource {
    AudioSource {
        asset: String::new(),
        looping,
        spatial: false,
        gain,
        reverb_send: 0.0,
        ..Default::default()
    }
}

fn microphone_scene(
    microphone: AudioMicrophoneElement,
    source_looping: bool,
    gain: f32,
) -> (SceneGraph, NodeId) {
    let mut scene = SceneGraph::new(4);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(owner, microphone_source(source_looping, gain))
        .unwrap();
    scene.insert_component(owner, microphone).unwrap();
    (scene, owner)
}

fn sync_microphone(
    runtime: &mut SceneAudioRuntime,
    snapshot: &SceneAudioSnapshot,
) -> Result<(), GameplayError> {
    runtime.synchronize_published(
        snapshot,
        |_| -> Result<u64, GameplayError> {
            panic!("microphones must not consult the host revision resolver")
        },
        |_| -> Result<Clip, GameplayError> {
            panic!("microphones must not consult the host clip resolver")
        },
    )
}

fn render(runtime: &mut SceneAudioRuntime, frames: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; frames];
    runtime.render(&mut out);
    out
}

fn limits() -> SceneAudioCheckpointLimits {
    SceneAudioCheckpointLimits {
        sample_rate: RATE,
        max_sources: 16,
        max_buses: 4,
        max_bytes: LIMIT,
    }
}

fn assert_close(actual: f32, expected: f32, context: &str) {
    assert!(
        (actual - expected).abs() <= 1e-6,
        "{context}: expected {expected}, got {actual}"
    );
}

#[test]
fn push_validates_owner_samples_and_empty_is_a_noop() {
    let (scene, owner) = microphone_scene(microphone(RATE, 0.25, true), true, 1.0);
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();

    // Unknown owners are strict errors before any synchronization.
    let error = runtime
        .push_microphone_pcm(owner, &[0.5])
        .unwrap_err()
        .to_string();
    assert!(error.contains("unknown audio microphone owner"), "{error}");
    assert_eq!(runtime.source_microphone_buffer_frames(owner), None);

    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(!runtime.source_has_voice(owner));
    assert_eq!(runtime.source_microphone_buffer_frames(owner), Some(0));
    assert_eq!(runtime.source_clip_frames(owner), None);

    // An empty push is an accepted no-op: no buffer, clip or voice appears.
    runtime.push_microphone_pcm(owner, &[]).unwrap();
    assert_eq!(runtime.source_microphone_buffer_frames(owner), Some(0));
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(!runtime.source_has_voice(owner));
    assert_eq!(runtime.source_clip_frames(owner), None);

    // Non-finite and out-of-range samples reject the whole push atomically.
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0001, -1.0001] {
        let error = runtime
            .push_microphone_pcm(owner, &[0.25, bad, 0.5])
            .unwrap_err()
            .to_string();
        assert!(error.contains("invalid audio microphone sample"), "{error}");
    }
    assert_eq!(runtime.source_microphone_buffer_frames(owner), Some(0));
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(!runtime.source_has_voice(owner));

    // Endpoint values are accepted and become audible only after the sync.
    runtime
        .push_microphone_pcm(owner, &[-1.0, 1.0, 0.0])
        .unwrap();
    assert_eq!(runtime.source_microphone_buffer_frames(owner), Some(3));
    assert!(!runtime.source_has_voice(owner));
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(runtime.source_has_voice(owner));
    assert_eq!(runtime.source_clip_frames(owner), Some(3));
    let out = render(&mut runtime, 4);
    for (frame, expected) in out.iter().zip([-1.0, 1.0, 0.0, -1.0]) {
        assert_close(frame[0], expected, "endpoint clip");
        assert_close(frame[1], expected, "endpoint clip right");
    }

    // A synchronized non-microphone source rejects pushes without touching its
    // audio path.
    let mut legacy_scene = SceneGraph::new(4);
    let legacy_owner = legacy_scene.spawn(None, Transform::default()).unwrap();
    legacy_scene
        .insert_component(
            legacy_owner,
            AudioSource {
                asset: "tone".into(),
                spatial: false,
                reverb_send: 0.0,
                ..Default::default()
            },
        )
        .unwrap();
    let legacy_snapshot = extract_scene_audio(&legacy_scene, 4).unwrap();
    let clip = Clip::new(RATE, vec![[0.25; 2]; 8]).unwrap();
    let mut legacy = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    legacy
        .synchronize(&legacy_snapshot, |_| Ok(clip.clone()))
        .unwrap();
    let error = legacy
        .push_microphone_pcm(legacy_owner, &[0.5])
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("audio source is not a microphone"),
        "{error}"
    );
    assert_eq!(legacy.source_microphone_buffer_frames(legacy_owner), None);
    assert!(legacy.source_has_voice(legacy_owner));
}

#[test]
fn runtime_preflight_rejects_microphone_conflicts_and_invalid_descriptors() {
    let (scene, _) = microphone_scene(microphone(RATE, 0.25, true), true, 1.0);
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();

    let mut conflict = snapshot.clone();
    conflict.sources[0].sample_provider = Some(AudioSampleProviderElement::default());
    let error = sync_microphone(&mut runtime, &conflict)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("invalid or duplicate scene audio source"),
        "{error}"
    );

    let mut invalid = snapshot.clone();
    invalid.sources[0].microphone = Some(AudioMicrophoneElement {
        sample_rate_hz: 7_999,
        ..Default::default()
    });
    let error = sync_microphone(&mut runtime, &invalid)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("invalid or duplicate scene audio source"),
        "{error}"
    );

    // Rejected snapshots left no source or buffer state behind.
    assert_eq!(
        runtime.source_microphone_buffer_frames(snapshot.sources[0].owner),
        None
    );
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert_eq!(
        runtime.source_microphone_buffer_frames(snapshot.sources[0].owner),
        Some(0)
    );
}

#[test]
fn ring_buffer_keeps_newest_capacity_and_wraps() {
    // 0.05 s at 8 kHz => a 400-frame ring capacity.
    let mic = AudioMicrophoneElement {
        device: Some("host-0".into()),
        sample_rate_hz: 8_000,
        buffer_seconds: 0.05,
        looping: false,
    };
    let (scene, owner) = microphone_scene(mic, true, 1.0);
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(8_000, 4, 1).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();

    let first: Vec<f32> = (0..300).map(|index| index as f32 / 1000.0).collect();
    runtime.push_microphone_pcm(owner, &first).unwrap();
    assert_eq!(runtime.source_microphone_buffer_frames(owner), Some(300));
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert_eq!(runtime.source_clip_frames(owner), Some(300));
    assert!(runtime.source_has_voice(owner));

    // Append 250 over the 400 capacity: the oldest 150 frames are dropped and
    // the newest 400 remain in chronological order.
    let second: Vec<f32> = (0..250).map(|index| 0.3 + index as f32 / 1000.0).collect();
    runtime.push_microphone_pcm(owner, &second).unwrap();
    assert_eq!(runtime.source_microphone_buffer_frames(owner), Some(400));
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert_eq!(runtime.source_clip_frames(owner), Some(400));
    let out = render(&mut runtime, 2);
    assert_close(out[0][0], first[150], "wrapped first frame");
    assert_close(out[1][0], first[151], "wrapped second frame");
    let tail = render(&mut runtime, 398);
    assert_close(tail[397][0], second[249], "newest retained frame");
    assert!(!runtime.source_has_voice(owner));

    // A single push larger than the whole capacity keeps only its newest 400
    // samples, and starts a new one-shot publication after completion.
    let third: Vec<f32> = (0..500).map(|index| -0.5 + index as f32 / 1000.0).collect();
    runtime.push_microphone_pcm(owner, &third).unwrap();
    assert_eq!(runtime.source_microphone_buffer_frames(owner), Some(400));
    assert!(!runtime.source_has_voice(owner));
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(runtime.source_has_voice(owner));
    assert_eq!(runtime.source_clip_frames(owner), Some(400));
    let out = render(&mut runtime, 2);
    assert_close(out[0][0], third[100], "oversized push first kept frame");
    assert_close(out[1][0], third[101], "oversized push second kept frame");
}

#[test]
fn synchronize_builds_clip_applies_gain_and_resamples_to_mixer_rate() {
    let (scene, owner) = microphone_scene(microphone(RATE, 0.25, true), true, 0.5);
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(!runtime.source_has_voice(owner));
    assert_eq!(runtime.source_effective_gain(owner), Some(0.5));

    runtime.push_microphone_pcm(owner, &[0.4, 0.4]).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert_eq!(runtime.source_clip_frames(owner), Some(2));
    let out = render(&mut runtime, 3);
    // Loop flag true with AudioSource.looping false: the microphone flag wins.
    for frame in &out {
        assert_close(frame[0], 0.2, "gain left");
        assert_close(frame[1], 0.2, "gain right");
    }

    // An 8 kHz microphone clip resamples to a 48 kHz mixer: 100 frames become
    // ceil(100 * 48000 / 8000) = 600 stereo frames.
    let resampled = AudioMicrophoneElement {
        device: None,
        sample_rate_hz: 8_000,
        buffer_seconds: 0.05,
        looping: true,
    };
    let (scene, owner) = microphone_scene(resampled, true, 1.0);
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    let samples: Vec<f32> = (0..100).map(|index| (index as f32 * 0.01).sin()).collect();
    runtime.push_microphone_pcm(owner, &samples).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert_eq!(runtime.source_clip_frames(owner), Some(600));
    assert!(runtime.source_has_voice(owner));
    let out = render(&mut runtime, 16);
    assert!(
        out.iter().all(|frame| frame[0] == frame[1]),
        "mono is duplicated to both channels"
    );
    assert!(out.iter().any(|frame| frame[0] != 0.0));
    assert!(
        out.iter()
            .flatten()
            .all(|sample| { sample.is_finite() && (-1.0..=1.0).contains(sample) })
    );
}

#[test]
fn live_loop_restarts_on_new_pcm_and_keeps_cursor_otherwise() {
    // AudioSource.looping is false: the microphone `loop` flag drives looping.
    let (scene, owner) = microphone_scene(microphone(RATE, 0.25, true), false, 1.0);
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    runtime
        .push_microphone_pcm(owner, &[0.1, 0.2, 0.3, 0.4])
        .unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    let first_voice = runtime.source_voice_id(owner).unwrap();
    assert_eq!(runtime.source_clip_frames(owner), Some(4));
    let out = render(&mut runtime, 5);
    for (index, frame) in out.iter().enumerate() {
        assert_close(
            frame[0],
            [0.1, 0.2, 0.3, 0.4][index % 4],
            "ring-buffer loop",
        );
    }
    assert_eq!(runtime.source_time_samples(owner), Some(1));

    // An unchanged buffer does not restart the voice: the cursor continues.
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert_eq!(runtime.source_voice_id(owner), Some(first_voice));
    assert_eq!(runtime.source_time_samples(owner), Some(1));
    assert_close(render(&mut runtime, 1)[0][0], 0.2, "cursor continues");

    // A local seek addresses the current buffered clip exactly like any clip.
    assert!(runtime.set_source_time_samples(owner, 3).unwrap());
    assert_eq!(runtime.source_time_samples(owner), Some(3));
    assert_close(render(&mut runtime, 1)[0][0], 0.4, "seeked frame");
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    assert_close(render(&mut runtime, 1)[0][0], 0.1, "loop after seek");
    assert_eq!(runtime.source_time_samples(owner), Some(1));

    // New PCM appends to the ring and is a new publication: the next sync
    // restarts the voice from the start of the refreshed ring (not gapless),
    // without touching the voice before the sync.
    runtime.push_microphone_pcm(owner, &[0.8, -0.8]).unwrap();
    assert_eq!(runtime.source_microphone_buffer_frames(owner), Some(6));
    assert_eq!(runtime.source_voice_id(owner), Some(first_voice));
    assert_eq!(runtime.source_time_samples(owner), Some(1));
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert_ne!(runtime.source_voice_id(owner), Some(first_voice));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    assert_eq!(runtime.source_clip_frames(owner), Some(6));
    let out = render(&mut runtime, 8);
    let ring = [0.1, 0.2, 0.3, 0.4, 0.8, -0.8];
    for (index, frame) in out.iter().enumerate() {
        assert_close(frame[0], ring[index % ring.len()], "restarted publication");
    }
}

#[test]
fn non_looping_microphone_plays_once_per_publication() {
    let (scene, owner) = microphone_scene(microphone(RATE, 0.25, false), true, 1.0);
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    runtime
        .push_microphone_pcm(owner, &[0.25, -0.25, 0.5])
        .unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(runtime.source_has_voice(owner));
    let out = render(&mut runtime, 3);
    assert_close(out[0][0], 0.25, "one-shot first");
    assert_close(out[1][0], -0.25, "one-shot second");
    assert_close(out[2][0], 0.5, "one-shot third");
    assert!(!runtime.source_has_voice(owner));
    assert!(!runtime.source_playing(owner));
    assert_eq!(runtime.source_time_samples(owner), None);

    // An unchanged buffer stays consumed: no automatic retry.
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(!runtime.source_has_voice(owner));
    assert!(
        render(&mut runtime, 3)
            .iter()
            .all(|frame| *frame == [0.0; 2])
    );

    // A non-empty push appends to the ring and is a new publication that
    // replays the whole ring once from the oldest kept frame.
    runtime.push_microphone_pcm(owner, &[0.5, 0.5]).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(runtime.source_has_voice(owner));
    assert_eq!(runtime.source_clip_frames(owner), Some(5));
    let out = render(&mut runtime, 7);
    let ring = [0.25, -0.25, 0.5, 0.5, 0.5];
    for (index, frame) in out.iter().take(5).enumerate() {
        assert_close(frame[0], ring[index], "second publication ring");
    }
    assert_eq!(out[5], [0.0; 2]);
    assert_eq!(out[6], [0.0; 2]);
    assert!(!runtime.source_has_voice(owner));
}

#[test]
fn play_on_awake_play_source_and_stop_start_work() {
    let (mut scene, owner) = microphone_scene(microphone(RATE, 0.25, true), true, 1.0);
    scene
        .component_mut::<AudioSource>(owner)
        .unwrap()
        .unwrap()
        .play_on_awake = false;
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();

    // No samples => silent and no voice; play_source has no clip to start.
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(!runtime.source_has_voice(owner));
    let mut empty = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_microphone(&mut empty, &snapshot).unwrap();
    assert!(empty.play_source(owner).is_err());
    assert!(!empty.source_has_voice(owner));

    // Pushing PCM builds the stored clip on sync but play_on_awake=false keeps
    // the source silent until play_source.
    runtime.push_microphone_pcm(owner, &[0.2, 0.4]).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert_eq!(runtime.source_clip_frames(owner), Some(2));
    assert!(!runtime.source_has_voice(owner));
    assert_eq!(runtime.source_time_samples(owner), None);

    assert!(runtime.play_source(owner).unwrap());
    assert!(runtime.source_has_voice(owner));
    assert_close(render(&mut runtime, 1)[0][0], 0.2, "play_source frame 0");
    assert_close(render(&mut runtime, 1)[0][0], 0.4, "play_source frame 1");

    assert!(runtime.stop_source(owner).unwrap());
    assert!(!runtime.source_has_voice(owner));
    assert!(!runtime.source_playing(owner));

    // A sync with the unchanged buffer does not restart the explicitly stopped
    // source; explicit play_source starts it again from the buffer start.
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(!runtime.source_has_voice(owner));
    assert!(
        render(&mut runtime, 2)
            .iter()
            .all(|frame| *frame == [0.0; 2])
    );
    assert!(runtime.play_source(owner).unwrap());
    assert_close(render(&mut runtime, 1)[0][0], 0.2, "replayed frame 0");

    // A new PCM publication follows the normal publication rule: a source that
    // was started before restarts, even after an explicit stop, replaying the
    // whole ring (old appended samples included) from its oldest frame.
    assert!(runtime.stop_source(owner).unwrap());
    runtime.push_microphone_pcm(owner, &[0.75]).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(runtime.source_has_voice(owner));
    assert_eq!(runtime.source_clip_frames(owner), Some(3));
    let out = render(&mut runtime, 3);
    assert_close(out[0][0], 0.2, "publication after stop ring[0]");
    assert_close(out[1][0], 0.4, "publication after stop ring[1]");
    assert_close(out[2][0], 0.75, "publication after stop ring[2]");
}

#[test]
fn gain_pan_and_spatial_routing_apply_to_microphone_clips() {
    // 2D gain and pan: gain 0.5, full-right pan => left 0, right 0.2.
    let (mut scene, owner) = microphone_scene(microphone(RATE, 0.25, true), true, 0.5);
    scene
        .component_mut::<AudioSource>(owner)
        .unwrap()
        .unwrap()
        .pan_stereo = 1.0;
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    runtime.push_microphone_pcm(owner, &[0.4]).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    let out = render(&mut runtime, 2);
    assert_close(out[0][0], 0.0, "pan left muted");
    assert_close(out[0][1], 0.2, "pan right gain");
    assert_eq!(runtime.source_effective_gain(owner), Some(0.5));

    // Spatial source on the listener's right: nonzero output with per-ear
    // differences from the normal spatial route (rolloff/pan/ITD).
    let mut scene = SceneGraph::new(6);
    let listener = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(listener, AudioListener::default())
        .unwrap();
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: glam::Vec3::new(2.0, 0.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            AudioSource {
                asset: String::new(),
                looping: true,
                spatial: true,
                gain: 0.8,
                near: 1.0,
                far: 20.0,
                reverb_send: 0.0,
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(owner, microphone(RATE, 0.25, true))
        .unwrap();
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    let samples: Vec<f32> = (0..480)
        .map(|index| (index as f32 * 0.06).sin() * 0.5)
        .collect();
    runtime.push_microphone_pcm(owner, &samples).unwrap();
    sync_microphone(&mut runtime, &snapshot).unwrap();
    assert!(runtime.source_has_voice(owner));
    assert_eq!(runtime.source_spatial(owner), Some(true));
    assert!(runtime.source_spatial_weight(owner).unwrap() > 0.0);
    assert_eq!(runtime.source_clip_frames(owner), Some(480));
    let out = render(&mut runtime, 512);
    assert!(out.iter().any(|frame| frame[0] != 0.0 || frame[1] != 0.0));
    assert!(out.iter().any(|frame| frame[0] != frame[1]));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one test covers transient capture, restore, tamper and legacy wire roundtrip"
)]
fn checkpoint_is_transient_for_microphone_pcm_and_legacy_wire_omits_it() {
    let mic = AudioMicrophoneElement {
        device: Some("usb-0".into()),
        sample_rate_hz: RATE,
        buffer_seconds: 0.25,
        looping: true,
    };
    let (scene, owner) = microphone_scene(mic, false, 0.5);
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut original = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_microphone(&mut original, &snapshot).unwrap();
    original
        .push_microphone_pcm(owner, &[0.1, 0.2, 0.3, 0.4])
        .unwrap();
    sync_microphone(&mut original, &snapshot).unwrap();
    render(&mut original, 2);

    let identify = |node: NodeId| (node == owner).then(|| ObjectId("mic".into()));
    let saved = original
        .checkpoint(
            identify,
            |_| panic!("microphone clip must not hit host identify_clip"),
            LIMIT,
        )
        .unwrap();
    let json = saved.to_json(LIMIT).unwrap();
    assert!(json.contains("\"microphone\":{"), "{json}");
    assert!(json.contains("\"device\":\"usb-0\""), "{json}");
    assert!(!json.contains("voxy-microphone"), "{json}");
    let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(wire["sources"][0]["voice"].is_null(), "{json}");
    assert!(wire["sources"][0]["pending_seek_frame"].is_null(), "{json}");
    assert!(
        wire["mixer"]["voices"]
            .as_array()
            .unwrap()
            .iter()
            .all(serde_json::Value::is_null),
        "{json}"
    );

    let saved = SceneAudioCheckpoint::from_json(&json, LIMIT).unwrap();
    let mut restored = saved
        .prepare(
            &scene,
            |id| (id.0 == "mic").then_some(owner),
            |_| panic!("microphone restore must not resolve host clips"),
            limits(),
        )
        .unwrap();
    assert!(!restored.source_has_voice(owner));
    assert_eq!(restored.source_microphone_buffer_frames(owner), Some(0));
    assert_eq!(restored.source_clip_frames(owner), None);

    // Restore resets the buffer: silent until new PCM arrives, then the same
    // microphone source starts a fresh clip.
    sync_microphone(&mut restored, &snapshot).unwrap();
    assert!(!restored.source_has_voice(owner));
    assert!(
        render(&mut restored, 4)
            .iter()
            .all(|frame| *frame == [0.0; 2])
    );
    restored.push_microphone_pcm(owner, &[0.5, -0.5]).unwrap();
    sync_microphone(&mut restored, &snapshot).unwrap();
    assert!(restored.source_has_voice(owner));
    assert_eq!(restored.source_clip_frames(owner), Some(2));
    let out = render(&mut restored, 2);
    assert_close(out[0][0], 0.25, "restored gain frame 0");
    assert_close(out[1][0], -0.25, "restored gain frame 1");

    // Tampering with the microphone descriptor (without its revision) is
    // rejected before a runtime is returned.
    let mut tampered: serde_json::Value = serde_json::from_str(&json).unwrap();
    tampered["sources"][0]["microphone"]["sample_rate_hz"] = serde_json::json!(44_100);
    let tampered = SceneAudioCheckpoint::from_json(&tampered.to_string(), LIMIT).unwrap();
    let error = tampered
        .prepare(
            &scene,
            |id| (id.0 == "mic").then_some(owner),
            |_| panic!("microphone restore must not resolve host clips"),
            limits(),
        )
        .unwrap_err()
        .to_string();
    assert!(error.contains("microphone"), "{error}");

    // A legacy asset-only checkpoint has no microphone field and keeps
    // restoring through the host clip resolver.
    let mut legacy_scene = SceneGraph::new(4);
    let legacy_owner = legacy_scene.spawn(None, Transform::default()).unwrap();
    legacy_scene
        .insert_component(
            legacy_owner,
            AudioSource {
                asset: "tone".into(),
                spatial: false,
                reverb_send: 0.0,
                ..Default::default()
            },
        )
        .unwrap();
    let legacy_snapshot = extract_scene_audio(&legacy_scene, 4).unwrap();
    let legacy_clip = Clip::new(RATE, vec![[0.25; 2]; 8]).unwrap();
    let mut legacy = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    legacy
        .synchronize(&legacy_snapshot, |_| Ok(legacy_clip.clone()))
        .unwrap();
    render(&mut legacy, 3);
    let legacy_json = legacy
        .checkpoint(
            |node| (node == legacy_owner).then(|| ObjectId("tone".into())),
            |_| Some("tone".into()),
            LIMIT,
        )
        .unwrap()
        .to_json(LIMIT)
        .unwrap();
    assert!(!legacy_json.contains("microphone"), "{legacy_json}");
    assert!(!legacy_json.contains("voxy-microphone"), "{legacy_json}");
    let legacy_saved = SceneAudioCheckpoint::from_json(&legacy_json, LIMIT).unwrap();
    let restored = legacy_saved
        .prepare(
            &legacy_scene,
            |id| (id.0 == "tone").then_some(legacy_owner),
            |key| (key == "tone").then(|| legacy_clip.clone()),
            limits(),
        )
        .unwrap();
    assert!(restored.source_has_voice(legacy_owner));
    assert_eq!(restored.source_time_samples(legacy_owner), Some(3));
}

#[test]
fn checkpoint_preserves_started_state_for_play_on_awake_false_microphone() {
    let (mut scene, owner) = microphone_scene(microphone(RATE, 0.25, true), true, 1.0);
    scene
        .component_mut::<AudioSource>(owner)
        .unwrap()
        .unwrap()
        .play_on_awake = false;
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut original = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_microphone(&mut original, &snapshot).unwrap();
    let saved = original
        .checkpoint(
            |node| (node == owner).then(|| ObjectId("mic".into())),
            |_| panic!("microphone clip must not hit host identify_clip"),
            LIMIT,
        )
        .unwrap();
    let saved = SceneAudioCheckpoint::from_json(&saved.to_json(LIMIT).unwrap(), LIMIT).unwrap();
    let mut restored = saved
        .prepare(
            &scene,
            |id| (id.0 == "mic").then_some(owner),
            |_| panic!("microphone restore must not resolve host clips"),
            limits(),
        )
        .unwrap();

    // The never-started source stays silent after restored PCM: started=false
    // survives the transient checkpoint.
    restored.push_microphone_pcm(owner, &[0.5]).unwrap();
    sync_microphone(&mut restored, &snapshot).unwrap();
    assert!(!restored.source_has_voice(owner));
    assert_eq!(restored.source_clip_frames(owner), Some(1));
    assert!(restored.play_source(owner).unwrap());
    assert_close(render(&mut restored, 1)[0][0], 0.5, "restored play_source");
}

#[test]
fn legacy_asset_sources_keep_their_resolution_path_next_to_microphones() {
    let mut scene = SceneGraph::new(4);
    let legacy_owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            legacy_owner,
            AudioSource {
                asset: "tone".into(),
                spatial: false,
                reverb_send: 0.0,
                ..Default::default()
            },
        )
        .unwrap();
    let mic_owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(mic_owner, microphone_source(true, 1.0))
        .unwrap();
    scene
        .insert_component(mic_owner, microphone(RATE, 0.25, true))
        .unwrap();
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let clip = Clip::new(RATE, vec![[0.25; 2]; 8]).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();

    let mut revisions = 0;
    runtime
        .synchronize_published(
            &snapshot,
            |id| {
                assert_eq!(id, "tone");
                revisions += 1;
                Ok(9)
            },
            |id| {
                assert_eq!(id, "tone");
                Ok(clip.clone())
            },
        )
        .unwrap();
    assert_eq!(revisions, 1);
    assert!(runtime.source_has_voice(legacy_owner));
    assert!(!runtime.source_has_voice(mic_owner));

    // Pushing PCM and resynchronizing changes only the microphone; the legacy
    // source keeps its voice and cursor while the host revision closure still
    // runs for the asset (and never for the microphone).
    render(&mut runtime, 2);
    let legacy_voice = runtime.source_voice_id(legacy_owner).unwrap();
    runtime.push_microphone_pcm(mic_owner, &[0.3, 0.3]).unwrap();
    runtime
        .synchronize_published(
            &snapshot,
            |id| {
                assert_eq!(id, "tone");
                revisions += 1;
                Ok(9)
            },
            |id| {
                assert_eq!(id, "tone");
                Ok(clip.clone())
            },
        )
        .unwrap();
    assert_eq!(revisions, 2);
    assert_eq!(runtime.source_voice_id(legacy_owner), Some(legacy_voice));
    assert_eq!(runtime.source_time_samples(legacy_owner), Some(2));
    assert!(runtime.source_has_voice(mic_owner));
    assert_eq!(runtime.source_clip_frames(mic_owner), Some(2));

    // Authored ranges still apply to the microphone clip on preflight.
    let mut ranged = SceneGraph::new(4);
    let ranged_owner = ranged.spawn(None, Transform::default()).unwrap();
    ranged
        .insert_component(ranged_owner, microphone_source(true, 1.0))
        .unwrap();
    ranged
        .insert_component(ranged_owner, microphone(RATE, 0.25, true))
        .unwrap();
    ranged
        .insert_component(
            ranged_owner,
            AudioRange {
                start_seconds: 0.001,
                end_seconds: 0.002,
            },
        )
        .unwrap();
    let ranged_snapshot = extract_scene_audio(&ranged, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_microphone(&mut runtime, &ranged_snapshot).unwrap();
    runtime
        .push_microphone_pcm(ranged_owner, &[0.1, 0.2, 0.3, 0.4])
        .unwrap();
    // 0.001..0.002 s at 48 kHz => frames [48, 96) of the 4-frame clip is out
    // of range, so the preflight rejects it.
    let error = sync_microphone(&mut runtime, &ranged_snapshot)
        .unwrap_err()
        .to_string();
    assert!(error.contains("range exceeds clip duration"), "{error}");
}
