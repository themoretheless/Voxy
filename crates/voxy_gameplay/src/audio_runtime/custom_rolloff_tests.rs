//! Runtime parity tests for `AudioRolloffMode::Custom`,
//! `AudioSource.rolloff_custom_curve` and the metadata-only `spatialize` flags:
//! all distance-stage consumers, composition with factor/bounds/spread/cone/
//! occlusion/elevation, local setters and authored re-sync without restarts,
//! and checkpoint continuation/tamper rejection.

use super::*;
use crate::{
    AudioCone, AudioListener, AudioRolloffMode, AudioSource, BoxCollider, extract_scene_audio,
};
use glam::Vec3;
use voxy_scene::{ObjectId, SceneGraph, Transform};

const RATE: u32 = 48_000;
const NEAR: f32 = 8.0;
const FAR: f32 = 20.0;

fn constant_clip(value: f32, frames: usize) -> Clip {
    Clip::new(RATE, vec![[value; 2]; frames]).unwrap()
}

fn custom_source() -> AudioSource {
    AudioSource {
        asset: "tone".into(),
        gain: 1.0,
        looping: true,
        spatial: true,
        near: NEAR,
        far: FAR,
        reverb_send: 0.0,
        rolloff_mode: AudioRolloffMode::Custom,
        rolloff_custom_curve: vec![1.0, 0.5, 0.0],
        ..Default::default()
    }
}

fn linear_source() -> AudioSource {
    AudioSource {
        asset: "tone".into(),
        gain: 1.0,
        looping: true,
        spatial: true,
        near: NEAR,
        far: FAR,
        reverb_send: 0.0,
        rolloff_mode: AudioRolloffMode::Linear,
        ..Default::default()
    }
}

fn scene_with(descriptor: AudioSource, position: Vec3) -> (SceneGraph, NodeId) {
    let mut scene = SceneGraph::new(8);
    let listener = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(listener, AudioListener::default())
        .unwrap();
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: position,
                ..Transform::default()
            },
        )
        .unwrap();
    scene.insert_component(owner, descriptor).unwrap();
    (scene, owner)
}

fn baked_runtime(scene: &SceneGraph, clip: &Clip) -> SceneAudioRuntime {
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    runtime
        .synchronize(
            &extract_scene_audio(scene, 8).unwrap(),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    runtime
}

fn resync(runtime: &mut SceneAudioRuntime, scene: &SceneGraph, clip: &Clip) {
    runtime
        .synchronize(
            &extract_scene_audio(scene, 8).unwrap(),
            |_| Ok(clip.clone()),
        )
        .unwrap();
}

fn steady(runtime: &mut SceneAudioRuntime) -> [f32; 2] {
    let mut output = vec![[0.0; 2]; 4096];
    runtime.render(&mut output);
    output[4095]
}

fn assert_close(actual: f32, expected: f32, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-5,
        "{what}: {actual} vs {expected}"
    );
}

#[test]
fn custom_rolloff_curve_applies_at_near_mid_far_and_beyond_boundaries() {
    let clip = constant_clip(0.25, 48_000);
    let curve = [0.8_f32, 0.4, 0.1];
    for (distance, expected_attenuation) in [
        (4.0, 0.8),
        (8.0, 0.8),
        (14.0, 0.4),
        (20.0, 0.1),
        (30.0, 0.1),
    ] {
        let mut descriptor = custom_source();
        descriptor.rolloff_custom_curve = curve.to_vec();
        let (scene, owner) = scene_with(descriptor, Vec3::new(distance, 0.0, 0.0));
        let mut runtime = baked_runtime(&scene, &clip);
        assert_eq!(
            runtime.source_rolloff_mode(owner),
            Some(AudioRolloffMode::Custom)
        );
        assert_eq!(runtime.source_rolloff_custom_curve(owner), Some(&curve[..]));
        let out = steady(&mut runtime);
        assert_eq!(out[0], 0.0);
        assert_close(
            out[1],
            0.25 * expected_attenuation,
            &format!("custom distance {distance}"),
        );
    }
}

#[test]
fn custom_rolloff_curve_is_distance_stage_for_cone_occlusion_spread_and_elevation() {
    let clip = constant_clip(0.25, 48_000);
    let mut descriptor = custom_source();
    descriptor.spread = 180.0;
    let (mut scene, owner) = scene_with(descriptor, Vec3::new(8.0, 8.0, 0.0));
    scene
        .insert_component(
            owner,
            AudioCone {
                inner_cone_degrees: 0.0,
                outer_cone_degrees: 90.0,
                outer_gain: 0.25,
            },
        )
        .unwrap();
    let wall = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(4.0, 4.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            wall,
            BoxCollider {
                half_extents: [0.5; 3],
            },
        )
        .unwrap();
    let snapshot = extract_scene_audio(&scene, 8).unwrap();
    assert_eq!(snapshot.sources[0].occlusion_gain, 0.5);
    assert!(snapshot.sources[0].cone.is_some());
    assert_eq!(snapshot.sources[0].descriptor.spread, 180.0);
    assert_eq!(snapshot.sources[0].descriptor.spatial_weight(), 1.0);

    let render = |curve: Vec<f32>| -> [f32; 2] {
        let mut snapshot = snapshot.clone();
        snapshot.sources[0].descriptor.rolloff_custom_curve = curve;
        let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_cone_gain(owner), Some(0.25));
        assert_eq!(runtime.source_occlusion(owner), Some(0.5));
        assert_eq!(runtime.source_spread(owner), Some(180.0));
        let cue = runtime
            .source_pinna_cue(owner)
            .expect("elevated source retains a pinna cue");
        assert!(cue.elevation_ild_db.abs() > 0.1, "{cue:?}");
        steady(&mut runtime)
    };
    let unit = render(vec![1.0, 1.0]);
    let scaled = render(vec![0.4, 0.4]);
    assert!(unit[0] > 0.0 && unit[1] > 0.0);
    assert!(unit[0] != unit[1], "elevation ILD must remain active");
    assert_close(
        scaled[0],
        unit[0] * 0.4,
        "cone/occlusion/spread/elevation L",
    );
    assert_close(
        scaled[1],
        unit[1] * 0.4,
        "cone/occlusion/spread/elevation R",
    );
}

#[test]
fn custom_rolloff_curve_factor_and_volume_bounds_compose_in_runtime() {
    let clip = constant_clip(0.25, 48_000);
    for (factor, min_volume, max_volume, expected_attenuation) in [
        (1.0_f32, 0.0, 1.0, 0.5_f32),
        (2.0, 0.0, 1.0, 0.25),
        (0.5, 0.0, 1.0, 0.5_f32.sqrt()),
        (2.0, 0.3, 1.0, 0.3),
        (2.0, 0.0, 0.2, 0.2),
        (2.0, 0.3, 0.3, 0.3),
    ] {
        let mut descriptor = custom_source();
        descriptor.rolloff_custom_curve = vec![1.0, 0.5, 0.0];
        descriptor.rolloff_factor = factor;
        descriptor.min_volume = min_volume;
        descriptor.max_volume = max_volume;
        let (scene, owner) = scene_with(descriptor, Vec3::new(14.0, 0.0, 0.0));
        let mut runtime = baked_runtime(&scene, &clip);
        assert_eq!(runtime.source_rolloff_factor(owner), Some(factor));
        assert_eq!(runtime.source_min_volume(owner), Some(min_volume));
        assert_eq!(runtime.source_max_volume(owner), Some(max_volume));
        assert_close(
            steady(&mut runtime)[1],
            0.25 * expected_attenuation,
            &format!("factor {factor} bounds {min_volume}..{max_volume}"),
        );
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers custom curve setter, mode switching, range moves and metadata setters without restarts"
)]
fn custom_rolloff_setters_mode_switch_and_range_moves_apply_without_restart() {
    let clip = constant_clip(0.25, 48_000);
    let (scene, owner) = scene_with(linear_source(), Vec3::new(14.0, 0.0, 0.0));
    let mut runtime = baked_runtime(&scene, &clip);
    let voice = runtime.source_voice_id(owner).unwrap();
    assert_eq!(
        runtime.source_rolloff_mode(owner),
        Some(AudioRolloffMode::Linear)
    );
    assert_eq!(runtime.source_rolloff_custom_curve(owner), Some(&[][..]));
    assert_eq!(runtime.source_spatialize(owner), Some(false));
    assert_eq!(runtime.source_spatialize_post_effects(owner), Some(false));

    // Linear at 14 m: t = 0.5, base = 0.5, sample 0.25 -> 0.125.
    assert_close(steady(&mut runtime)[1], 0.125, "linear baseline");

    // A curve stored in a non-custom mode is accepted and ignored.
    let cursor = runtime.source_time(owner).unwrap();
    assert!(
        runtime
            .set_source_rolloff_custom_curve(owner, &[1.0, 0.2, 0.0])
            .unwrap()
    );
    assert_eq!(
        runtime.source_rolloff_custom_curve(owner),
        Some(&[1.0, 0.2, 0.0][..])
    );
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner).unwrap(), cursor);
    assert_close(steady(&mut runtime)[1], 0.125, "linear ignores curve");

    // Switch Custom <-> Linear on the same voice, without restarting.
    let cursor = runtime.source_time(owner).unwrap();
    assert!(
        runtime
            .set_source_rolloff_mode(owner, AudioRolloffMode::Custom)
            .unwrap()
    );
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner).unwrap(), cursor);
    assert_eq!(
        runtime.source_rolloff_mode(owner),
        Some(AudioRolloffMode::Custom)
    );
    // Three anchors [1.0, 0.2, 0.0] at t = 0.5 hit anchor 1 = 0.2.
    assert_close(steady(&mut runtime)[1], 0.05, "custom mode");

    let cursor = runtime.source_time(owner).unwrap();
    assert!(runtime.set_source_rolloff_factor(owner, 2.0).unwrap());
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner).unwrap(), cursor);
    assert_close(steady(&mut runtime)[1], 0.25 * 0.04, "custom factor 2");
    assert!(runtime.set_source_rolloff_factor(owner, 1.0).unwrap());

    let cursor = runtime.source_time(owner).unwrap();
    assert!(
        runtime
            .set_source_rolloff_mode(owner, AudioRolloffMode::Linear)
            .unwrap()
    );
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner).unwrap(), cursor);
    assert_close(steady(&mut runtime)[1], 0.125, "back to linear");
    assert!(
        runtime
            .set_source_rolloff_mode(owner, AudioRolloffMode::Custom)
            .unwrap()
    );
    assert_close(steady(&mut runtime)[1], 0.05, "back to custom");

    // A range move re-samples the curve: t = (14 - 8) / (32 - 8) = 0.25,
    // [1.0, 0.2, 0.0] -> 0.6.
    let cursor = runtime.source_time(owner).unwrap();
    assert!(runtime.set_source_range(owner, 8.0, 32.0).unwrap());
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner).unwrap(), cursor);
    assert_close(steady(&mut runtime)[1], 0.25 * 0.6, "range move");
    assert!(runtime.set_source_range(owner, NEAR, FAR).unwrap());

    // A single anchor is a constant curve; invalid replacements reject first.
    let cursor = runtime.source_time(owner).unwrap();
    assert!(
        runtime
            .set_source_rolloff_custom_curve(owner, &[0.4])
            .unwrap()
    );
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner).unwrap(), cursor);
    assert_eq!(runtime.source_rolloff_custom_curve(owner), Some(&[0.4][..]));
    assert_close(steady(&mut runtime)[1], 0.1, "constant curve");

    for invalid in [
        &[][..],
        &[0.5; 33][..],
        &[1.1][..],
        &[-0.1][..],
        &[f32::NAN][..],
    ] {
        assert!(
            runtime
                .set_source_rolloff_custom_curve(owner, invalid)
                .is_err()
        );
    }
    assert_eq!(runtime.source_rolloff_custom_curve(owner), Some(&[0.4][..]));
    assert_eq!(runtime.source_voice_id(owner), Some(voice));

    // Clear the curve in Linear, then Custom without a curve is rejected.
    assert!(
        runtime
            .set_source_rolloff_mode(owner, AudioRolloffMode::Linear)
            .unwrap()
    );
    assert!(runtime.set_source_rolloff_custom_curve(owner, &[]).unwrap());
    assert!(
        runtime
            .set_source_rolloff_mode(owner, AudioRolloffMode::Custom)
            .is_err()
    );
    assert_eq!(
        runtime.source_rolloff_mode(owner),
        Some(AudioRolloffMode::Linear)
    );
    assert_eq!(runtime.source_rolloff_custom_curve(owner), Some(&[][..]));
    assert_eq!(runtime.source_voice_id(owner), Some(voice));

    // Metadata-only spatialize setters keep the voice, cursor and exact output.
    let unflagged = steady(&mut runtime);
    let cursor = runtime.source_time(owner).unwrap();
    assert!(runtime.set_source_spatialize(owner, true).unwrap());
    assert!(
        runtime
            .set_source_spatialize_post_effects(owner, true)
            .unwrap()
    );
    assert_eq!(runtime.source_spatialize(owner), Some(true));
    assert_eq!(runtime.source_spatialize_post_effects(owner), Some(true));
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner).unwrap(), cursor);
    let flagged = steady(&mut runtime);
    assert_eq!(unflagged.map(f32::to_bits), flagged.map(f32::to_bits));

    // Unknown owners are no-ops for every new getter/setter.
    let (_foreign_scene, foreign) = scene_with(linear_source(), Vec3::new(4.0, 0.0, 0.0));
    assert_eq!(runtime.source_rolloff_custom_curve(foreign), None);
    assert_eq!(runtime.source_spatialize(foreign), None);
    assert_eq!(runtime.source_spatialize_post_effects(foreign), None);
    assert!(
        !runtime
            .set_source_rolloff_mode(foreign, AudioRolloffMode::Custom)
            .unwrap()
    );
    assert!(
        !runtime
            .set_source_rolloff_custom_curve(foreign, &[0.5])
            .unwrap()
    );
    assert!(!runtime.set_source_spatialize(foreign, true).unwrap());
    assert!(
        !runtime
            .set_source_spatialize_post_effects(foreign, true)
            .unwrap()
    );
}

#[test]
fn authored_custom_linear_mode_switch_and_spatialize_flags_reconcile_without_restart() {
    let clip = constant_clip(0.25, 48_000);
    let mut descriptor = custom_source();
    descriptor.rolloff_custom_curve = vec![1.0, 0.2, 0.0];
    let (mut scene, owner) = scene_with(descriptor, Vec3::new(14.0, 0.0, 0.0));
    let mut runtime = baked_runtime(&scene, &clip);
    let voice = runtime.source_voice_id(owner).unwrap();
    assert_close(steady(&mut runtime)[1], 0.05, "authored custom");

    let cursor = runtime.source_time(owner).unwrap();
    scene
        .component_mut::<AudioSource>(owner)
        .unwrap()
        .unwrap()
        .rolloff_mode = AudioRolloffMode::Linear;
    resync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner).unwrap(), cursor);
    assert_eq!(
        runtime.source_rolloff_mode(owner),
        Some(AudioRolloffMode::Linear)
    );
    assert_close(steady(&mut runtime)[1], 0.125, "authored linear");

    let cursor = runtime.source_time(owner).unwrap();
    {
        let descriptor = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
        descriptor.rolloff_mode = AudioRolloffMode::Custom;
        descriptor.rolloff_custom_curve = vec![0.4];
    }
    resync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner).unwrap(), cursor);
    assert_eq!(runtime.source_rolloff_custom_curve(owner), Some(&[0.4][..]));
    assert_close(steady(&mut runtime)[1], 0.1, "authored constant curve");

    // spatialize / spatialize_post_effects are metadata only: changing both on
    // a re-sync keeps the voice, cursor and output bits bit-identical.
    let unflagged = steady(&mut runtime);
    let cursor = runtime.source_time(owner).unwrap();
    {
        let descriptor = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
        descriptor.spatialize = true;
        descriptor.spatialize_post_effects = true;
    }
    resync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner).unwrap(), cursor);
    assert_eq!(runtime.source_spatialize(owner), Some(true));
    assert_eq!(runtime.source_spatialize_post_effects(owner), Some(true));
    assert_eq!(
        unflagged.map(f32::to_bits),
        steady(&mut runtime).map(f32::to_bits)
    );
}

#[test]
fn legacy_rolloff_modes_runtime_unchanged_by_ignored_custom_curve() {
    let clip = constant_clip(0.25, 48_000);
    for mode in [
        AudioRolloffMode::Legacy,
        AudioRolloffMode::Linear,
        AudioRolloffMode::Logarithmic,
    ] {
        let mut with_curve = custom_source();
        with_curve.rolloff_mode = mode;
        with_curve.rolloff_custom_curve = vec![0.2, 0.9, 0.1];
        let mut without_curve = with_curve.clone();
        without_curve.rolloff_custom_curve.clear();
        let (plain_scene, _) = scene_with(without_curve, Vec3::new(16.0, 0.0, 0.0));
        let (curved_scene, _) = scene_with(with_curve, Vec3::new(16.0, 0.0, 0.0));
        let mut plain = baked_runtime(&plain_scene, &clip);
        let mut curved = baked_runtime(&curved_scene, &clip);
        assert_eq!(
            steady(&mut plain).map(f32::to_bits),
            steady(&mut curved).map(f32::to_bits),
            "{mode:?}"
        );
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers custom rolloff/spatialize checkpoint wire, continuation and tamper rejection"
)]
fn custom_rolloff_curve_and_spatialize_checkpoint_roundtrip_continuation_and_tamper() {
    let clip = constant_clip(0.25, 48_000);
    let mut descriptor = custom_source();
    descriptor.spatialize = true;
    descriptor.spatialize_post_effects = true;
    let (scene, owner) = scene_with(descriptor.clone(), Vec3::new(14.0, 0.0, 0.0));
    let snapshot = extract_scene_audio(&scene, 8).unwrap();
    let mut original = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    original
        .synchronize(&snapshot, |_| Ok(clip.clone()))
        .unwrap();
    assert_close(steady(&mut original)[1], 0.125, "custom before checkpoint");

    let identify = |node: NodeId| (node == owner).then(|| ObjectId("source".into()));
    let saved = original
        .checkpoint(identify, |_| Some("pcm".into()), 65_536)
        .unwrap();
    let json = saved.to_json(65_536).unwrap();
    for expected in [
        r#""rolloff_mode":"custom""#,
        r#""rolloff_custom_curve":[1.0,0.5,0.0]"#,
        r#""spatialize":true"#,
        r#""spatialize_post_effects":true"#,
    ] {
        assert!(json.contains(expected), "{expected}: {json}");
    }

    let mut target = SceneGraph::new(8);
    let fresh_listener = target.spawn(None, Transform::default()).unwrap();
    target
        .insert_component(fresh_listener, AudioListener::default())
        .unwrap();
    let fresh_owner = target
        .spawn(
            None,
            Transform {
                translation: Vec3::new(14.0, 0.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    target
        .insert_component(fresh_owner, descriptor.clone())
        .unwrap();
    let resolve = |id: &ObjectId| (id.0 == "source").then_some(fresh_owner);
    let limits = SceneAudioCheckpointLimits {
        sample_rate: RATE,
        max_sources: 1,
        max_buses: 1,
        max_bytes: 65_536,
    };
    let parsed = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
    let mut restored = parsed
        .prepare(&target, resolve, |_| Some(clip.clone()), limits)
        .unwrap();
    assert_eq!(
        restored.source_rolloff_mode(fresh_owner),
        Some(AudioRolloffMode::Custom)
    );
    assert_eq!(
        restored.source_rolloff_custom_curve(fresh_owner),
        Some(&[1.0, 0.5, 0.0][..])
    );
    assert_eq!(restored.source_spatialize(fresh_owner), Some(true));
    assert_eq!(
        restored.source_spatialize_post_effects(fresh_owner),
        Some(true)
    );

    // Restored voices continue bit-exactly before and after the next sync.
    for frames in [1usize, 7, 0, 11, 256] {
        let mut a = vec![[0.0; 2]; frames];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            "restored render {frames}"
        );
    }
    let target_snapshot = extract_scene_audio(&target, 8).unwrap();
    original
        .synchronize(&snapshot, |_| Ok(clip.clone()))
        .unwrap();
    restored
        .synchronize(&target_snapshot, |_| Ok(clip.clone()))
        .unwrap();
    assert_close(steady(&mut original)[1], 0.125, "custom after sync");
    assert_close(
        steady(&mut restored)[1],
        0.125,
        "restored custom after sync",
    );
    for frames in [1usize, 7, 0, 11, 64] {
        let mut a = vec![[0.0; 2]; frames];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            "continued render {frames}"
        );
    }

    // Tampered wire values are rejected by descriptor validation.
    let tamper = |mutate: &dyn Fn(&mut serde_json::Value)| {
        let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
        mutate(&mut value["sources"][0]["descriptor"]);
        let rejected = SceneAudioCheckpoint::from_json(&value.to_string(), 65_536)
            .and_then(|checkpoint| {
                checkpoint.prepare(&target, resolve, |_| Some(clip.clone()), limits)
            })
            .is_err();
        assert!(rejected, "tampered custom rolloff wire was accepted");
    };
    tamper(&|descriptor| {
        descriptor["rolloff_custom_curve"] = serde_json::json!([]);
    });
    tamper(&|descriptor| {
        descriptor["rolloff_custom_curve"] = serde_json::json!([1.0, 1.1, 0.0]);
    });
    tamper(&|descriptor| {
        descriptor["rolloff_custom_curve"] = serde_json::json!([-0.1]);
    });
    tamper(&|descriptor| {
        descriptor["rolloff_custom_curve"] = serde_json::json!(vec![0.5_f32; 33]);
    });
    tamper(&|descriptor| {
        descriptor
            .as_object_mut()
            .unwrap()
            .remove("rolloff_custom_curve");
    });
    tamper(&|descriptor| {
        descriptor["rolloff_custom_curve"] = serde_json::json!([f32::NAN]);
    });
    tamper(&|descriptor| {
        descriptor["rolloff_mode"] = serde_json::json!("bogus");
    });
    tamper(&|descriptor| {
        descriptor["spatialize"] = serde_json::json!("yes");
    });

    // Defaults stay omitted from non-custom checkpoint wires: no new fields
    // appear, so legacy wire bytes stay identical.
    let mut legacy = descriptor.clone();
    legacy.rolloff_mode = AudioRolloffMode::Linear;
    legacy.rolloff_custom_curve.clear();
    legacy.spatialize = false;
    legacy.spatialize_post_effects = false;
    let (legacy_scene, legacy_owner) = scene_with(legacy, Vec3::new(14.0, 0.0, 0.0));
    let legacy_runtime = baked_runtime(&legacy_scene, &clip);
    let legacy_json = legacy_runtime
        .checkpoint(
            |node| (node == legacy_owner).then(|| ObjectId("legacy".into())),
            |_| Some("pcm".into()),
            65_536,
        )
        .unwrap()
        .to_json(65_536)
        .unwrap();
    for field in [
        "rolloff_custom_curve",
        "spatialize",
        "spatialize_post_effects",
    ] {
        assert!(!legacy_json.contains(field), "{field}: {legacy_json}");
    }
    assert!(legacy_json.contains(r#""rolloff_mode":"linear""#));
}
