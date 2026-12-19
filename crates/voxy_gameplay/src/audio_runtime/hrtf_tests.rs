//! Runtime integration tests for optional measured-style HRTF profiles.

use super::*;
use crate::audio_scene::AudioRolloffMode;
use crate::audio_scene::{AudioHrtfProfileElement, HrtfDirection, blend_hrtf_raw_taps};
use crate::{AudioListener, AudioReverb, AudioSource, extract_scene_audio};
use glam::Vec3;
use voxy_audio::HrtfTaps;
use voxy_scene::{ObjectId, SceneGraph, Transform};

fn direction(azimuth_deg: f32, elevation_deg: f32, left: &[f32], right: &[f32]) -> HrtfDirection {
    HrtfDirection {
        azimuth_deg,
        elevation_deg,
        left_taps: left.to_vec(),
        right_taps: right.to_vec(),
    }
}

/// Four cardinal directions; the right (index 1) direction uses an asymmetric
/// left-ear tap pair so replacing the analytic cues is observable.
fn profile() -> AudioHrtfProfileElement {
    AudioHrtfProfileElement {
        directions: vec![
            direction(0.0, 0.0, &[1.0], &[1.0]),
            direction(90.0, 0.0, &[0.2, 0.0], &[1.0]),
            direction(180.0, 0.0, &[0.5], &[0.5]),
            direction(-90.0, 0.0, &[1.0], &[0.2]),
        ],
        enabled: true,
    }
}

fn spatial_source(position: Vec3, descriptor: AudioSource) -> (SceneGraph, NodeId, NodeId) {
    let mut scene = SceneGraph::new(4);
    let listener = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(listener, AudioListener::default())
        .unwrap();
    let source = scene
        .spawn(
            None,
            Transform {
                translation: position,
                ..Transform::default()
            },
        )
        .unwrap();
    scene.insert_component(source, descriptor).unwrap();
    (scene, listener, source)
}

fn default_source(gain: f32) -> AudioSource {
    AudioSource {
        asset: "tone".into(),
        bus: 0,
        gain,
        looping: true,
        spatial: true,
        near: 1.0,
        far: 10.0,
        ..Default::default()
    }
}

fn impulse_clip() -> Clip {
    let mut frames = vec![[0.0; 2]; 8];
    frames[0] = [1.0, 1.0];
    Clip::new(48_000, frames).unwrap()
}

fn tone_clip() -> Clip {
    Clip::new(
        48_000,
        (0..4800)
            .map(|i| {
                let value = (i as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.5;
                [value, value]
            })
            .collect(),
    )
    .unwrap()
}

fn sync(runtime: &mut SceneAudioRuntime, scene: &SceneGraph, clip: &Clip) {
    runtime
        .synchronize(
            &extract_scene_audio(scene, 4).unwrap(),
            |_| Ok(clip.clone()),
        )
        .unwrap();
}

fn bits(output: &[[f32; 2]]) -> Vec<u32> {
    output
        .iter()
        .flatten()
        .map(|value| value.to_bits())
        .collect()
}

#[test]
fn hrtf_profile_replaces_analytic_cues_and_keeps_uniform_distance_gain() {
    // 0.5 m is inside `near`, so the air-absorption low-pass bypasses and the
    // FIR impulse response is observed exactly (distance stage = 1.0).
    let (mut scene, listener, source) = spatial_source(Vec3::X * 0.5, default_source(1.0));
    scene.insert_component(listener, profile()).unwrap();
    let clip = impulse_clip();
    let mut runtime = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    sync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_hrtf_direction(source), Some(1));
    assert_eq!(runtime.source_lowpass(source), None);
    let expected_taps = HrtfTaps::new(vec![0.2, 0.0], vec![1.0]).unwrap();
    assert_eq!(runtime.source_hrtf_taps(source), Some(expected_taps));
    // The analytic cue stage is bypassed while the FIR is active.
    assert_eq!(runtime.source_itd(source), Some(0.0));
    assert_eq!(runtime.source_head_shadow(source), Some(0.0));
    assert_eq!(runtime.source_pinna_cue(source), None);

    let mut out = [[0.0; 2]; 2];
    runtime.render(&mut out);
    // Right ear: full tap; left ear: the 0.2 coefficient. The FIR owns ILD, so
    // the old equal-power azimuth pair is not applied on top of it.
    assert_eq!(out[0][1], 1.0);
    assert_eq!(out[0][0], 0.2_f32);
    assert_eq!(out[1], [0.0, 0.0]);

    // A non-unit distance stage (Custom curve anchor 0.5 inside `near`) scales
    // the uniform HRTF gain exactly: [0.2, 1.0] * 0.5 = [0.1, 0.5].
    let mut attenuated = default_source(1.0);
    attenuated.rolloff_mode = AudioRolloffMode::Custom;
    attenuated.rolloff_custom_curve = vec![0.5];
    let (mut att_scene, att_listener, _att_source) = spatial_source(Vec3::X * 0.5, attenuated);
    att_scene.insert_component(att_listener, profile()).unwrap();
    let mut att_runtime = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    sync(&mut att_runtime, &att_scene, &clip);
    let mut att_out = [[0.0; 2]; 2];
    att_runtime.render(&mut att_out);
    assert_eq!(att_out[0], [0.1, 0.5]);

    // Without the profile the exact same geometry keeps the analytic ITD and
    // head shadow (and differs from the HRTF output).
    let (baseline_scene, _baseline_listener, baseline_source) =
        spatial_source(Vec3::X * 5.0, default_source(1.0));
    let mut baseline = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    sync(&mut baseline, &baseline_scene, &clip);
    assert_eq!(baseline.source_hrtf_direction(baseline_source), None);
    assert_eq!(baseline.source_hrtf_taps(baseline_source), None);
    assert!(baseline.source_itd(baseline_source).unwrap() > 0.0);
    assert!(baseline.source_head_shadow(baseline_source).unwrap() > 0.9);
    let mut baseline_out = [[0.0; 2]; 2];
    baseline.render(&mut baseline_out);
    assert_ne!(bits(&baseline_out), bits(&out));
}

#[test]
fn hrtf_direction_change_and_profile_update_retune_the_live_voice() {
    let (mut scene, listener, source) = spatial_source(Vec3::X * 0.5, default_source(0.8));
    scene.insert_component(listener, profile()).unwrap();
    let clip = tone_clip();
    let mut runtime = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    sync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_hrtf_direction(source), Some(1));
    let mut warmup = vec![[0.0; 2]; 37];
    runtime.render(&mut warmup);
    let time = runtime.source_time(source).unwrap();
    assert!(time > 0.0);

    // Move the source in front: the nearest direction index and taps update
    // while the voice keeps its cursor (no restart).
    scene
        .set_local(
            source,
            Transform {
                translation: Vec3::NEG_Z * 0.5,
                ..Transform::default()
            },
        )
        .unwrap();
    sync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_hrtf_direction(source), Some(0));
    assert_eq!(
        runtime.source_hrtf_taps(source),
        Some(HrtfTaps::new(vec![1.0], vec![1.0]).unwrap())
    );
    let mut after_move = vec![[0.0; 2]; 16];
    runtime.render(&mut after_move);
    assert!(
        runtime.source_time(source).unwrap() > time,
        "the live voice resumed rather than restarting from frame 0"
    );

    // Behind the listener selects index 2 with symmetric [0.5] taps.
    scene
        .set_local(
            source,
            Transform {
                translation: Vec3::Z * 0.5,
                ..Transform::default()
            },
        )
        .unwrap();
    sync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_hrtf_direction(source), Some(2));
    assert_eq!(
        runtime.source_hrtf_taps(source),
        Some(HrtfTaps::new(vec![0.5], vec![0.5]).unwrap())
    );

    // Replace the listener profile: the next sync installs the new taps for
    // the same direction without restarting the voice.
    let mut replacement = profile();
    replacement.directions[2] = direction(180.0, 0.0, &[0.25, 0.0], &[0.75]);
    scene.insert_component(listener, replacement).unwrap();
    let time = runtime.source_time(source).unwrap();
    sync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_hrtf_direction(source), Some(2));
    assert_eq!(
        runtime.source_hrtf_taps(source),
        Some(HrtfTaps::new(vec![0.25, 0.0], vec![0.75]).unwrap())
    );
    let mut after_profile = vec![[0.0; 2]; 16];
    runtime.render(&mut after_profile);
    assert!(runtime.source_time(source).unwrap() > time);
}

#[test]
fn hrtf_disable_restores_analytic_cues_and_reenable_reinstalls() {
    let (mut scene, listener, source) = spatial_source(Vec3::X * 0.5, default_source(1.0));
    scene.insert_component(listener, profile()).unwrap();
    let clip = tone_clip();
    let mut runtime = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    sync(&mut runtime, &scene, &clip);
    assert!(runtime.source_hrtf_taps(source).is_some());
    assert_eq!(runtime.source_itd(source), Some(0.0));

    let mut disabled = profile();
    disabled.enabled = false;
    scene.insert_component(listener, disabled).unwrap();
    sync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_hrtf_direction(source), None);
    assert_eq!(runtime.source_hrtf_taps(source), None);
    assert!(runtime.source_itd(source).unwrap() > 0.0);
    assert!(runtime.source_head_shadow(source).unwrap() > 0.9);

    // A disabled profile is ignored; the analytic output matches a scene that
    // never had a profile at all.
    let (baseline_scene, _baseline_listener, _baseline_source) =
        spatial_source(Vec3::X * 0.5, default_source(1.0));
    let mut baseline = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    sync(&mut baseline, &baseline_scene, &clip);
    assert_eq!(
        runtime.source_itd(source),
        baseline.source_itd(_baseline_source)
    );
    assert_eq!(
        runtime.source_head_shadow(source),
        baseline.source_head_shadow(_baseline_source)
    );
    let mut a = vec![[0.0; 2]; 64];
    let mut b = vec![[0.0; 2]; 64];
    runtime.render(&mut a);
    baseline.render(&mut b);
    assert_eq!(bits(&a), bits(&b));

    // Re-enabling restores the profile taps and bypasses analytic cues again.
    scene.insert_component(listener, profile()).unwrap();
    sync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_hrtf_direction(source), Some(1));
    assert_eq!(runtime.source_itd(source), Some(0.0));
    assert_eq!(runtime.source_head_shadow(source), Some(0.0));
    assert_eq!(runtime.source_pinna_cue(source), None);
}

#[test]
fn hrtf_spatial_blend_crossfades_taps_and_zero_is_bit_identical_2d() {
    // weight 0.5: effective taps = 0.5 * raw + 0.5 * identity and the uniform
    // attenuation gain blends toward the 2D [1, 1] pair.
    let mut blended_source = default_source(1.0);
    blended_source.spatial_blend = Some(0.5);
    blended_source.rolloff_mode = AudioRolloffMode::Custom;
    blended_source.rolloff_custom_curve = vec![0.5];
    let (mut scene, listener, source) = spatial_source(Vec3::X * 0.5, blended_source.clone());
    scene.insert_component(listener, profile()).unwrap();
    let clip = impulse_clip();
    let mut runtime = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    sync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_hrtf_direction(source), Some(1));
    let expected_taps = blend_hrtf_raw_taps(&[0.2, 0.0], &[1.0], 0.5).unwrap();
    assert_eq!(
        runtime.source_hrtf_taps(source),
        Some(expected_taps.clone())
    );
    let mut out = [[0.0; 2]; 2];
    runtime.render(&mut out);
    // Distance stage = Custom curve anchor 0.5; weight 0.5 blends the uniform
    // 0.5 gain with the 2D [1, 1] pair, i.e. 0.75 per ear.
    let blended_gain = 0.75_f32;
    assert!(
        (out[0][0] - blended_gain * expected_taps.left()[0]).abs() < 1.0e-6,
        "{out:?}"
    );
    assert!((out[0][1] - blended_gain).abs() < 1.0e-6, "{out:?}");
    assert_ne!(out[0][0], 0.0);
    assert_eq!(runtime.source_hrtf_direction(source), Some(1));

    // weight 0 keeps the exact legacy 2D route: no HRTF is installed and the
    // output is bit-identical to the same scene without any profile.
    blended_source.spatial_blend = Some(0.0);
    let (mut flat_scene, flat_listener, flat_source) =
        spatial_source(Vec3::X * 0.5, blended_source.clone());
    flat_scene
        .insert_component(flat_listener, profile())
        .unwrap();
    let (bare_scene, _bare_listener, _bare_source) =
        spatial_source(Vec3::X * 0.5, blended_source.clone());
    let mut flat = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    let mut bare = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    sync(&mut flat, &flat_scene, &clip);
    sync(&mut bare, &bare_scene, &clip);
    assert_eq!(flat.source_hrtf_taps(flat_source), None);
    assert_eq!(flat.source_itd(flat_source), Some(0.0));
    assert_eq!(flat.source_head_shadow(flat_source), Some(0.0));
    let mut a = [[0.0; 2]; 2];
    let mut b = [[0.0; 2]; 2];
    flat.render(&mut a);
    bare.render(&mut b);
    assert_eq!(bits(&a), bits(&b));
    assert_eq!(a[0], [1.0, 1.0]);

    // spatial_blend: Some(1.0) is bit-identical to the legacy full-3D route
    // with the same profile.
    let mut full_source = default_source(1.0);
    full_source.spatial_blend = Some(1.0);
    let (mut full_scene, full_listener, full_owner) = spatial_source(Vec3::X * 0.5, full_source);
    full_scene
        .insert_component(full_listener, profile())
        .unwrap();
    let (mut legacy_scene, legacy_listener, legacy_owner) =
        spatial_source(Vec3::X * 0.5, default_source(1.0));
    legacy_scene
        .insert_component(legacy_listener, profile())
        .unwrap();
    let mut full = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    let mut legacy = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    sync(&mut full, &full_scene, &clip);
    sync(&mut legacy, &legacy_scene, &clip);
    assert_eq!(full.source_hrtf_direction(full_owner), Some(1));
    assert_eq!(
        full.source_hrtf_taps(full_owner),
        legacy.source_hrtf_taps(legacy_owner)
    );
    let mut a = [[0.0; 2]; 2];
    let mut b = [[0.0; 2]; 2];
    full.render(&mut a);
    legacy.render(&mut b);
    assert_eq!(bits(&a), bits(&b));
}

#[test]
fn hrtf_composes_with_voice_gain_bus_gain_and_reverb_send() {
    let (mut scene, listener, source) = spatial_source(Vec3::X * 0.5, default_source(0.5));
    scene.insert_component(listener, profile()).unwrap();
    let clip = impulse_clip();
    let mut runtime = SceneAudioRuntime::new(48_000, 2, 2).unwrap();
    sync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_lowpass(source), None);
    runtime.set_bus_gain(0, 0.5).unwrap();
    let mut out = [[0.0; 2]; 2];
    runtime.render(&mut out);
    let expected = 0.5 * 0.5;
    assert!((out[0][1] - expected).abs() < 1.0e-6, "{out:?}");
    assert!((out[0][0] - 0.2 * expected).abs() < 1.0e-6, "{out:?}");

    // Reverb send: the dry output is unchanged by the send and the send is kept.
    assert_eq!(runtime.source_reverb_send(source), Some(1.0));
    runtime.set_source_reverb_send(source, 0.25).unwrap();
    assert_eq!(runtime.source_reverb_send(source), Some(0.25));
    assert!(runtime.source_hrtf_taps(source).is_some());
    let mut after_send = [[0.0; 2]; 1];
    runtime.render(&mut after_send);
    assert_eq!(after_send[0], [0.0, 0.0]);

    // A reverb zone adds its wet tail after the HRTF dry path without changing
    // the dry impulse and without disturbing the selected HRTF taps.
    let mut wet_source = default_source(1.0);
    wet_source.reverb_send = 0.5;
    let (mut wet_scene, wet_listener, wet_owner) =
        spatial_source(Vec3::X * 0.5, wet_source.clone());
    wet_scene.insert_component(wet_listener, profile()).unwrap();
    let zone = wet_scene.spawn(None, Transform::default()).unwrap();
    wet_scene
        .insert_component(zone, AudioReverb::default())
        .unwrap();
    let (mut plain_scene, plain_listener, plain_owner) = spatial_source(Vec3::X * 0.5, wet_source);
    plain_scene
        .insert_component(plain_listener, profile())
        .unwrap();
    let mut wet = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    let mut plain = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    sync(&mut wet, &wet_scene, &clip);
    sync(&mut plain, &plain_scene, &clip);
    assert!(wet.reverb().is_some());
    assert!(plain.reverb().is_none());
    assert_eq!(
        wet.source_hrtf_taps(wet_owner),
        plain.source_hrtf_taps(plain_owner)
    );
    let mut a = vec![[0.0; 2]; 4096];
    let mut b = vec![[0.0; 2]; 4096];
    wet.render(&mut a);
    plain.render(&mut b);
    assert_eq!(a[0], b[0]);
    assert!(a.iter().flatten().all(|value| value.is_finite()));
    assert!(a.iter().zip(&b).any(|(wet, dry)| wet != dry));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one end-to-end checkpoint fixture covering continuation, legacy wire and tamper rejection"
)]
fn hrtf_checkpoint_continues_bit_exactly_and_restores_legacy_and_tamper() {
    let (mut scene, listener, source) = spatial_source(Vec3::X * 0.5, default_source(0.8));
    scene.insert_component(listener, profile()).unwrap();
    let clip = tone_clip();
    let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    sync(&mut original, &scene, &clip);
    let mut prefix = vec![[0.0; 2]; 37];
    original.render(&mut prefix);
    let identify = |node: NodeId| (node == source).then(|| ObjectId("source".into()));
    let saved = original
        .checkpoint(identify, |_| Some("pcm-rev".into()), 65_536)
        .unwrap();
    let json = saved.to_json(65_536).unwrap();
    assert!(json.contains("hrtf_left_taps"));
    assert!(json.contains("hrtf_right_taps"));
    assert!(json.contains("hrtf_state"));
    let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        wire["mixer"]["voices"][0]["hrtf_left_taps"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(wire["mixer"]["voices"][0]["hrtf_state"].as_str().is_some());

    // Restore into a fresh scene with a fresh source node and identical
    // geometry: the saved taps/history continue bit-identically.
    let (mut target, target_listener, fresh_source) =
        spatial_source(Vec3::X * 0.5, default_source(0.8));
    target.insert_component(target_listener, profile()).unwrap();
    let saved = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
    let limits = SceneAudioCheckpointLimits {
        sample_rate: 48_000,
        max_sources: 2,
        max_buses: 1,
        max_bytes: 65_536,
    };
    let mut restored = saved
        .prepare(
            &target,
            |id| (id.0 == "source").then_some(fresh_source),
            |_| Some(clip.clone()),
            limits,
        )
        .unwrap();
    assert_eq!(restored.source_hrtf_direction(fresh_source), None);
    assert_eq!(
        restored.source_hrtf_taps(fresh_source),
        original.source_hrtf_taps(source)
    );
    for block in 0..80 {
        let mut a = vec![[0.0; 2]; [1, 7, 31, 0][block % 4]];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
    }
    // After the next synchronize the direction index is re-derived while the
    // restored taps match the same profile selection.
    sync(&mut restored, &target, &clip);
    assert_eq!(restored.source_hrtf_direction(fresh_source), Some(1));
    assert_eq!(
        restored.source_hrtf_taps(fresh_source),
        original.source_hrtf_taps(source)
    );

    // A legacy wire (all HRTF fields absent) still restores; its voice has no
    // HRTF taps and renders as the bypassed cue path.
    let mut legacy_wire = wire.clone();
    let voice = legacy_wire["mixer"]["voices"][0].as_object_mut().unwrap();
    voice.remove("hrtf_left_taps");
    voice.remove("hrtf_right_taps");
    voice.remove("hrtf_state");
    let legacy_json = serde_json::to_string(&legacy_wire).unwrap();
    assert!(!legacy_json.contains("hrtf"));
    let legacy_saved = SceneAudioCheckpoint::from_json(&legacy_json, 65_536).unwrap();
    let mut legacy_restored = legacy_saved
        .prepare(
            &target,
            |id| (id.0 == "source").then_some(fresh_source),
            |_| Some(clip.clone()),
            limits,
        )
        .unwrap();
    assert_eq!(legacy_restored.source_hrtf_taps(fresh_source), None);
    let mut legacy_out = vec![[0.0; 2]; 64];
    legacy_restored.render(&mut legacy_out);

    // Tampering with the HRTF wire fields is rejected by the mixer checkpoint.
    for mutate in [0_u8, 1, 2, 3] {
        let mut bad = wire.clone();
        match mutate {
            0 => {
                bad["mixer"]["voices"][0]["hrtf_left_taps"] = serde_json::json!([]);
            }
            1 => {
                bad["mixer"]["voices"][0]["hrtf_state"] = serde_json::json!("not-base64!!");
            }
            2 => {
                bad["mixer"]["voices"][0]["hrtf_left_taps"] = serde_json::json!(vec![0_u32; 33]);
            }
            _ => {
                bad["mixer"]["voices"][0]["hrtf_left_taps"] =
                    serde_json::json!([9.0_f32.to_bits()]);
            }
        }
        let bad_json = serde_json::to_string(&bad).unwrap();
        let bad_saved = SceneAudioCheckpoint::from_json(&bad_json, 65_536).unwrap();
        assert!(
            bad_saved
                .prepare(
                    &target,
                    |id| (id.0 == "source").then_some(fresh_source),
                    |_| Some(clip.clone()),
                    limits,
                )
                .is_err(),
            "mutation {mutate} was accepted"
        );
    }
    // HRTF state requires a nonzero spatial weight: flipping spatial off in the
    // saved descriptor rejects the checkpoint as inconsistent.
    let mut inconsistent = wire.clone();
    inconsistent["sources"][0]["descriptor"]["spatial"] = serde_json::json!(false);
    let inconsistent_json = serde_json::to_string(&inconsistent).unwrap();
    let inconsistent_saved = SceneAudioCheckpoint::from_json(&inconsistent_json, 65_536).unwrap();
    assert!(
        inconsistent_saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_source),
                |_| Some(clip.clone()),
                limits,
            )
            .is_err()
    );

    // A scene without any profile produces legacy checkpoint JSON with none of
    // the optional HRTF keys.
    let (plain_scene, _plain_listener, plain_source) =
        spatial_source(Vec3::X * 0.5, default_source(0.8));
    let mut plain = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    sync(&mut plain, &plain_scene, &clip);
    let plain_identify = |node: NodeId| (node == plain_source).then(|| ObjectId("source".into()));
    let plain_json = plain
        .checkpoint(plain_identify, |_| Some("pcm-rev".into()), 65_536)
        .unwrap()
        .to_json(65_536)
        .unwrap();
    assert!(!plain_json.contains("hrtf"));
}

#[test]
fn hrtf_follows_moving_source_and_elapsed_time_doppler_wiring() {
    // A moving spatial source with a profile keeps HRTF selected across an
    // elapsed-time sync (Doppler pitch still composes with the FIR voice).
    let (mut scene, listener, source) = spatial_source(Vec3::X * 0.5, default_source(0.8));
    scene.insert_component(listener, profile()).unwrap();
    let clip = tone_clip();
    let mut runtime = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
    runtime
        .synchronize_at(&extract_scene_audio(&scene, 4).unwrap(), 0.0, |_| {
            Ok(clip.clone())
        })
        .unwrap();
    assert_eq!(runtime.source_hrtf_direction(source), Some(1));
    scene
        .set_local(
            source,
            Transform {
                translation: Vec3::new(0.5, 0.0, -0.2),
                ..Transform::default()
            },
        )
        .unwrap();
    runtime
        .synchronize_at(&extract_scene_audio(&scene, 4).unwrap(), 0.1, |_| {
            Ok(clip.clone())
        })
        .unwrap();
    assert_ne!(runtime.source_doppler_pitch(source), Some(1.0));
    assert!(runtime.source_hrtf_taps(source).is_some());
    assert!(runtime.source_hrtf_direction(source).is_some());
    let mut out = [[0.0; 2]; 16];
    runtime.render(&mut out);
    assert!(out.iter().flatten().all(|value| value.is_finite()));
    assert!(out.iter().any(|frame| frame[0] != 0.0 || frame[1] != 0.0));
}
