//! Runtime and checkpoint coverage for `game.audio-sample-provider.v1`.
//!
//! Covers deterministic synthesis through the normal playback path (one-shot,
//! looping, gain, seek, range, `play_source`, priority and spatial routing),
//! provider-over-asset precedence, property-change restarts, the legacy
//! empty-asset error and checkpoint roundtrip/legacy wire compatibility.

use super::*;
use crate::audio_scene::{AudioRange, AudioSampleProviderElement, AudioSampleWaveform};
use crate::{
    AudioListener, AudioSource, SceneAudioCheckpoint, SceneAudioCheckpointLimits,
    extract_scene_audio,
};
use voxy_scene::{ObjectId, SceneGraph, Transform};

const RATE: u32 = 48_000;
const LIMIT: usize = 1_000_000;

fn provider(
    waveform: AudioSampleWaveform,
    frequency_hz: f32,
    duration_seconds: f32,
    sample_rate_hz: u32,
    amplitude: f32,
) -> AudioSampleProviderElement {
    AudioSampleProviderElement {
        waveform,
        frequency_hz,
        duration_seconds,
        sample_rate_hz,
        amplitude,
    }
}

fn tone() -> AudioSampleProviderElement {
    provider(AudioSampleWaveform::Sine, 1_000.0, 0.01, RATE, 0.5)
}

fn provider_source(looping: bool, gain: f32) -> AudioSource {
    AudioSource {
        asset: String::new(),
        looping,
        spatial: false,
        gain,
        reverb_send: 0.0,
        ..Default::default()
    }
}

fn spawn_source(scene: &mut SceneGraph, source: AudioSource) -> NodeId {
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, source).unwrap();
    owner
}

fn provider_scene(
    provider: AudioSampleProviderElement,
    looping: bool,
    gain: f32,
) -> (SceneGraph, NodeId) {
    let mut scene = SceneGraph::new(4);
    let owner = spawn_source(&mut scene, provider_source(looping, gain));
    scene.insert_component(owner, provider).unwrap();
    (scene, owner)
}

fn sync_provider(
    runtime: &mut SceneAudioRuntime,
    snapshot: &SceneAudioSnapshot,
) -> Result<(), GameplayError> {
    runtime.synchronize_published(
        snapshot,
        |_| -> Result<u64, GameplayError> {
            panic!("providers must not consult the host revision resolver")
        },
        |_| -> Result<Clip, GameplayError> {
            panic!("providers must not consult the host clip resolver")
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
fn provider_clip_plays_as_one_shot_and_then_releases() {
    let value = tone();
    let clip = value.synthesize_at_rate(RATE).unwrap();
    assert_eq!(clip.sample_rate(), RATE);
    assert_eq!(clip.frame_count(), 480);
    let (scene, owner) = provider_scene(value, false, 0.5);
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    assert_eq!(snapshot.sources[0].sample_provider, Some(value));
    assert!(snapshot.sources[0].playback_assets.is_empty());
    assert!(snapshot.import_recipes().unwrap().is_empty());

    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_provider(&mut runtime, &snapshot).unwrap();
    assert!(runtime.source_has_voice(owner));
    assert_eq!(runtime.source_clip_frames(owner), Some(480));
    assert_eq!(runtime.source_time_samples(owner), Some(0));

    // Gain 0.5 multiplies the synthesized (amplitude 0.5) clip.
    let out = render(&mut runtime, 8);
    for (index, frame) in out.iter().enumerate() {
        let expected = clip.frames()[index][0] * 0.5;
        assert_close(frame[0], expected, "one-shot gain left");
        assert_close(frame[1], expected, "one-shot gain right");
    }
    assert_eq!(runtime.source_time_samples(owner), Some(8));

    // Render to the end of the clip: the one-shot voice is released.
    let tail = render(&mut runtime, 480 - 8);
    assert_eq!(tail.len(), 472);
    assert!(!runtime.source_has_voice(owner));
    assert!(!runtime.source_playing(owner));
    assert_eq!(runtime.source_time_samples(owner), None);
    // A repeated sync keeps the consumed one-shot stopped, and does not
    // re-synthesize or restart it.
    sync_provider(&mut runtime, &snapshot).unwrap();
    assert!(!runtime.source_has_voice(owner));
    assert!(
        render(&mut runtime, 4)
            .iter()
            .all(|frame| *frame == [0.0; 2])
    );
}

#[test]
fn provider_clip_loops_gains_and_supports_seek_and_range() {
    let value = tone();
    let clip = value.synthesize_at_rate(RATE).unwrap();
    let (scene, owner) = provider_scene(value, true, 0.5);
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_provider(&mut runtime, &snapshot).unwrap();

    // Loop boundary: frame 480 is the clip's first frame again.
    let out = render(&mut runtime, 482);
    assert_close(out[0][0], clip.frames()[0][0] * 0.5, "loop start");
    assert_close(out[479][0], clip.frames()[479][0] * 0.5, "loop last");
    assert_close(out[480][0], clip.frames()[0][0] * 0.5, "loop wrap");
    assert_close(out[481][0], clip.frames()[1][0] * 0.5, "loop wrap +1");

    // A local seek addresses absolute clip time (frame 240 = 5 ms).
    assert!(runtime.set_source_time(owner, 0.005).unwrap());
    assert_eq!(runtime.source_time_samples(owner), Some(240));
    let out = render(&mut runtime, 2);
    assert_close(out[0][0], clip.frames()[240][0] * 0.5, "seek frame");
    assert_close(out[1][0], clip.frames()[241][0] * 0.5, "seek frame +1");
    assert_eq!(runtime.source_time_samples(owner), Some(242));

    // Authored range: a looping source wraps inside [start, end).
    let start = 96.0 / RATE as f32;
    let end = 288.0 / RATE as f32;
    let (mut scene, owner) = provider_scene(value, true, 0.5);
    let ranged = AudioRange {
        start_seconds: start,
        end_seconds: end,
    };
    scene.insert_component(owner, ranged).unwrap();
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_provider(&mut runtime, &snapshot).unwrap();
    let range = runtime.source_playback_range(owner).unwrap();
    assert_eq!(range, (start, end));
    let out = render(&mut runtime, 194);
    assert_close(out[0][0], clip.frames()[96][0] * 0.5, "range start");
    assert_close(out[191][0], clip.frames()[287][0] * 0.5, "range last");
    assert_close(out[192][0], clip.frames()[96][0] * 0.5, "range wrap");
    assert_close(out[193][0], clip.frames()[97][0] * 0.5, "range wrap +1");

    // A non-looping range ends at the range end, not at the clip end.
    let (mut scene, owner) = provider_scene(value, false, 0.5);
    scene.insert_component(owner, ranged).unwrap();
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_provider(&mut runtime, &snapshot).unwrap();
    assert_eq!(render(&mut runtime, 192).len(), 192);
    assert!(!runtime.source_has_voice(owner));
    let clip_after = render(&mut runtime, 2);
    assert!(clip_after.iter().all(|frame| *frame == [0.0; 2]));

    // A range beyond the synthesized clip length is rejected by preflight.
    let (mut scene, owner) = provider_scene(value, false, 0.5);
    scene
        .insert_component(
            owner,
            AudioRange {
                start_seconds: 0.0,
                end_seconds: 0.02,
            },
        )
        .unwrap();
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    let error = sync_provider(&mut runtime, &snapshot)
        .unwrap_err()
        .to_string();
    assert!(error.contains("range exceeds clip duration"), "{error}");
    assert!(!runtime.source_has_voice(owner));
}

#[test]
fn provider_play_on_awake_play_source_and_priority_are_normal() {
    // play_on_awake: false stays silent but keeps the provider clip ready;
    // play_source starts it without any resolver.
    let value = tone();
    let clip = value.synthesize_at_rate(RATE).unwrap();
    let (mut scene, owner) = provider_scene(value, false, 1.0);
    scene
        .component_mut::<AudioSource>(owner)
        .unwrap()
        .unwrap()
        .play_on_awake = false;
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_provider(&mut runtime, &snapshot).unwrap();
    assert!(!runtime.source_has_voice(owner));
    assert_eq!(runtime.source_clip_frames(owner), Some(480));
    assert!(runtime.play_source(owner).unwrap());
    assert!(runtime.source_has_voice(owner));
    let out = render(&mut runtime, 2);
    assert_close(out[0][0], clip.frames()[0][0], "play_source frame 0");
    assert_close(out[1][0], clip.frames()[1][0], "play_source frame 1");
    assert!(runtime.stop_source(owner).unwrap());
    assert!(!runtime.source_has_voice(owner));
    // A fresh Play restarts from the pending/current start.
    assert!(runtime.play_source(owner).unwrap());
    let out = render(&mut runtime, 2);
    assert_close(out[0][0], clip.frames()[0][0], "replay frame 0");

    // Priority admission uses the normal path for provider sources.
    let mut scene = SceneGraph::new(4);
    let important = spawn_source(&mut scene, provider_source(true, 1.0));
    scene
        .component_mut::<AudioSource>(important)
        .unwrap()
        .unwrap()
        .priority = 10;
    scene.insert_component(important, tone()).unwrap();
    let less = spawn_source(&mut scene, provider_source(true, 1.0));
    scene
        .component_mut::<AudioSource>(less)
        .unwrap()
        .unwrap()
        .priority = 200;
    scene.insert_component(less, tone()).unwrap();
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_provider(&mut runtime, &snapshot).unwrap();
    assert!(runtime.source_has_voice(important));
    assert!(!runtime.source_has_voice(less));
    assert_eq!(runtime.deferred_sources(), vec![less]);
    assert_eq!(runtime.source_wants_play(less), Some(true));
}

#[test]
fn provider_spatial_source_uses_the_normal_spatial_route() {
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
                gain: 1.0,
                near: 1.0,
                far: 20.0,
                reverb_send: 0.0,
                ..Default::default()
            },
        )
        .unwrap();
    scene.insert_component(owner, tone()).unwrap();
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_provider(&mut runtime, &snapshot).unwrap();
    assert!(runtime.source_has_voice(owner));
    assert_eq!(runtime.source_spatial(owner), Some(true));
    assert!(runtime.source_spatial_weight(owner).unwrap() > 0.0);
    assert_eq!(runtime.source_clip_frames(owner), Some(480));
    let out = render(&mut runtime, 512);
    assert!(out.iter().any(|frame| frame[0] != 0.0 || frame[1] != 0.0));
    // A right-side spatial source pans/ITD-delays left vs right differently.
    assert!(out.iter().any(|frame| frame[0] != frame[1]));
}

#[test]
fn provider_overrides_asset_and_property_changes_restart_normal_rules() {
    let value = tone();
    let mut scene = SceneGraph::new(4);
    let owner = spawn_source(
        &mut scene,
        AudioSource {
            asset: "missing-asset".into(),
            looping: true,
            spatial: false,
            gain: 1.0,
            reverb_send: 0.0,
            ..Default::default()
        },
    );
    scene.insert_component(owner, value).unwrap();
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    assert_eq!(snapshot.sources[0].descriptor.asset, "missing-asset");
    assert!(snapshot.sources[0].playback_assets.is_empty());
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_provider(&mut runtime, &snapshot).unwrap();
    let original_voice = runtime.source_voice_id(owner).unwrap();
    render(&mut runtime, 10);
    assert_eq!(runtime.source_time_samples(owner), Some(10));
    // An unchanged snapshot does not re-synthesize or restart.
    sync_provider(&mut runtime, &snapshot).unwrap();
    assert_eq!(runtime.source_voice_id(owner), Some(original_voice));
    assert_eq!(runtime.source_time_samples(owner), Some(10));
    // The ignored authored asset changing is not a playback identity change.
    scene
        .component_mut::<AudioSource>(owner)
        .unwrap()
        .unwrap()
        .asset = "another-ignored-asset".into();
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    sync_provider(&mut runtime, &snapshot).unwrap();
    assert_eq!(runtime.source_voice_id(owner), Some(original_voice));
    assert_eq!(runtime.source_time_samples(owner), Some(10));

    // Changing any provider field re-extracts and restarts with the new clip,
    // exactly like a changed asset publication revision.
    let changed = provider(AudioSampleWaveform::Square, 2_000.0, 0.02, RATE, 0.5);
    scene.insert_component(owner, changed).unwrap();
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    sync_provider(&mut runtime, &snapshot).unwrap();
    assert_ne!(runtime.source_voice_id(owner), Some(original_voice));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    assert_eq!(runtime.source_clip_frames(owner), Some(960));
    let clip = changed.synthesize_at_rate(RATE).unwrap();
    let out = render(&mut runtime, 2);
    assert_close(out[0][0], clip.frames()[0][0], "changed waveform frame 0");
    assert_close(out[1][0], clip.frames()[1][0], "changed waveform frame 1");

    // Changing only amplitude also restarts (content revision).
    let voice_before = runtime.source_voice_id(owner).unwrap();
    scene
        .component_mut::<AudioSampleProviderElement>(owner)
        .unwrap()
        .unwrap()
        .amplitude = 0.25;
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    sync_provider(&mut runtime, &snapshot).unwrap();
    assert_ne!(runtime.source_voice_id(owner), Some(voice_before));
    assert_eq!(runtime.source_time_samples(owner), Some(0));
    let clip = scene
        .component::<AudioSampleProviderElement>(owner)
        .unwrap()
        .unwrap()
        .synthesize_at_rate(RATE)
        .unwrap();
    let out = render(&mut runtime, 2);
    assert_close(out[0][0], clip.frames()[0][0], "changed amplitude");

    // A different authored provider rate is resampled to the mixer rate.
    let voice_before = runtime.source_voice_id(owner).unwrap();
    let resampled = provider(AudioSampleWaveform::Sine, 440.0, 0.02, 24_000, 0.5);
    scene.insert_component(owner, resampled).unwrap();
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    sync_provider(&mut runtime, &snapshot).unwrap();
    assert_ne!(runtime.source_voice_id(owner), Some(voice_before));
    assert_eq!(runtime.source_clip_frames(owner), Some(960));
    assert_eq!(
        runtime.source_clip_frames(owner),
        Some(resampled.synthesize_at_rate(RATE).unwrap().frame_count() as u64)
    );
}

#[test]
fn provider_checkpoint_roundtrips_and_legacy_wire_is_unchanged() {
    let value = tone();
    let (scene, owner) = provider_scene(value, true, 0.25);
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut original = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_provider(&mut original, &snapshot).unwrap();
    render(&mut original, 123);
    let identify = |node: NodeId| (node == owner).then(|| ObjectId("tone".into()));
    // Provider clip capture must ignore the host clip resolver: its clip is
    // derived from the descriptor and identified by a synthetic key.
    let saved = original
        .checkpoint(
            identify,
            |_| panic!("provider clip must not hit host identify"),
            LIMIT,
        )
        .unwrap();
    let json = saved.to_json(LIMIT).unwrap();
    assert!(json.contains("\"sample_provider\":{"), "{json}");
    assert!(json.contains("voxy-sample-provider:tone:"), "{json}");
    let saved = SceneAudioCheckpoint::from_json(&json, LIMIT).unwrap();
    let mut restored = saved
        .prepare(
            &scene,
            |id| (id.0 == "tone").then_some(owner),
            |_| panic!("provider clip must not hit host restore resolver"),
            limits(),
        )
        .unwrap();
    assert_eq!(restored.source_clip_frames(owner), Some(480));
    assert_eq!(restored.source_time_samples(owner), Some(123));
    // Continuation is bit-exact with uninterrupted playback.
    let mut expected = vec![[0.0; 2]; 200];
    original.render(&mut expected);
    let mut actual = vec![[0.0; 2]; 200];
    restored.render(&mut actual);
    assert_eq!(
        expected
            .iter()
            .flatten()
            .map(|v| v.to_bits())
            .collect::<Vec<_>>(),
        actual
            .iter()
            .flatten()
            .map(|v| v.to_bits())
            .collect::<Vec<_>>()
    );
    // The restored runtime re-checkpoints to the same provider wire shape.
    let again = restored.checkpoint(identify, |_| None, LIMIT).unwrap();
    let again_json = again.to_json(LIMIT).unwrap();
    assert!(again_json.contains("\"sample_provider\":{"), "{again_json}");
    assert!(
        again_json.contains("voxy-sample-provider:tone:"),
        "{again_json}"
    );
    // Tampering with the provider descriptor is rejected before a runtime is returned.
    let mut tampered: serde_json::Value = serde_json::from_str(&json).unwrap();
    tampered["sources"][0]["sample_provider"]["frequency_hz"] = serde_json::json!(2000.0);
    let tampered = SceneAudioCheckpoint::from_json(&tampered.to_string(), LIMIT).unwrap();
    let error = tampered
        .prepare(
            &scene,
            |id| (id.0 == "tone").then_some(owner),
            |_| None,
            limits(),
        )
        .unwrap_err()
        .to_string();
    assert!(error.contains("sample provider"), "{error}");

    // A legacy asset-only checkpoint keeps its exact JSON shape: no provider
    // field and no synthetic provider clip key.
    let legacy_clip = Clip::new(RATE, vec![[0.25; 2]; 8]).unwrap();
    let mut legacy_scene = SceneGraph::new(4);
    let legacy_owner = spawn_source(
        &mut legacy_scene,
        AudioSource {
            asset: "tone".into(),
            spatial: false,
            reverb_send: 0.0,
            ..Default::default()
        },
    );
    let snapshot = extract_scene_audio(&legacy_scene, 4).unwrap();
    let mut legacy = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    legacy
        .synchronize(&snapshot, |_| Ok(legacy_clip.clone()))
        .unwrap();
    let legacy_json = legacy
        .checkpoint(
            |node| (node == legacy_owner).then(|| ObjectId("tone".into())),
            |candidate| candidate.shares_pcm(&legacy_clip).then(|| "tone".into()),
            LIMIT,
        )
        .unwrap()
        .to_json(LIMIT)
        .unwrap();
    assert!(!legacy_json.contains("sample_provider"), "{legacy_json}");
    assert!(
        !legacy_json.contains("voxy-sample-provider"),
        "{legacy_json}"
    );
}

#[test]
fn provider_checkpoint_restores_a_stopped_source_for_play_source() {
    let value = tone();
    let (mut scene, owner) = provider_scene(value, false, 1.0);
    scene
        .component_mut::<AudioSource>(owner)
        .unwrap()
        .unwrap()
        .play_on_awake = false;
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut original = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    sync_provider(&mut original, &snapshot).unwrap();
    assert!(!original.source_has_voice(owner));
    let saved = original
        .checkpoint(
            |node| (node == owner).then(|| ObjectId("stopped".into())),
            |_| panic!("provider clip must not hit host identify"),
            LIMIT,
        )
        .unwrap();
    let saved = SceneAudioCheckpoint::from_json(&saved.to_json(LIMIT).unwrap(), LIMIT).unwrap();
    let mut restored = saved
        .prepare(
            &scene,
            |id| (id.0 == "stopped").then_some(owner),
            |_| panic!("provider clip must not hit host restore resolver"),
            limits(),
        )
        .unwrap();
    assert!(!restored.source_has_voice(owner));
    assert_eq!(restored.source_clip_frames(owner), Some(480));
    assert!(restored.play_source(owner).unwrap());
    let clip = value.synthesize_at_rate(RATE).unwrap();
    let out = render(&mut restored, 2);
    assert_close(out[0][0], clip.frames()[0][0], "restored stopped frame 0");
    assert_close(out[1][0], clip.frames()[1][0], "restored stopped frame 1");
}
