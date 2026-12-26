//! `AudioSource.rolloff_factor` / `min_volume` / `max_volume` and
//! `velocity_update_mode` parity tests: legacy defaults, power-law distance
//! curves, distance-stage clamping and composition, local setters and authored
//! re-sync without restarting the voice, and metadata-only velocity modes.

use super::*;
use crate::{
    AudioCone, AudioListener, AudioRolloffMode, AudioSource, BoxCollider, extract_scene_audio,
};
use glam::Vec3;
use voxy_scene::{SceneGraph, Transform};

const RATE: u32 = 48_000;
const NEAR: f32 = 8.0;
const FAR: f32 = 20.0;
const DISTANCE: f32 = 16.0;

fn constant_clip(value: f32, frames: usize) -> Clip {
    Clip::new(RATE, vec![[value; 2]; frames]).unwrap()
}

fn spatial_source() -> AudioSource {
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

fn scene_with(mut descriptor: AudioSource, distance: f32) -> (SceneGraph, NodeId) {
    descriptor.asset = "tone".into();
    let mut scene = SceneGraph::new(8);
    let listener = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(listener, AudioListener::default())
        .unwrap();
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(distance, 0.0, 0.0),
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
fn rolloff_factor_power_law_applies_to_linear_legacy_and_logarithmic_modes() {
    let clip = constant_clip(0.25, 48_000);
    let render = |mode: AudioRolloffMode, factor: f32| -> [f32; 2] {
        let mut descriptor = spatial_source();
        descriptor.rolloff_mode = mode;
        descriptor.rolloff_factor = factor;
        let (scene, _) = scene_with(descriptor, DISTANCE);
        let mut runtime = baked_runtime(&scene, &clip);
        steady(&mut runtime)
    };
    let base = 1.0_f32 / 3.0;
    let linear1 = render(AudioRolloffMode::Linear, 1.0);
    assert_close(linear1[1], 0.25 * base, "linear factor 1");
    assert_eq!(linear1[0], 0.0);
    let linear2 = render(AudioRolloffMode::Linear, 2.0);
    assert_close(linear2[1], 0.25 * base * base, "linear factor 2");
    let linear_half = render(AudioRolloffMode::Linear, 0.5);
    assert_close(linear_half[1], 0.25 * base.sqrt(), "linear factor 0.5");
    let linear4 = render(AudioRolloffMode::Linear, 4.0);
    assert_close(linear4[1], 0.25 * base.powi(4), "linear factor 4");
    assert!(linear_half[1] > linear1[1] && linear1[1] > linear2[1] && linear2[1] > linear4[1]);

    // Legacy shares the linear-windowed base curve exactly (bits at runtime).
    let legacy1 = render(AudioRolloffMode::Legacy, 1.0);
    let legacy2 = render(AudioRolloffMode::Legacy, 2.0);
    assert_eq!(legacy1.map(f32::to_bits), linear1.map(f32::to_bits));
    assert_eq!(legacy2.map(f32::to_bits), linear2.map(f32::to_bits));

    let log1 = render(AudioRolloffMode::Logarithmic, 1.0);
    assert_close(log1[1], 0.25 * 0.5, "log factor 1");
    let log2 = render(AudioRolloffMode::Logarithmic, 2.0);
    assert_close(log2[1], 0.25 * 0.25, "log factor 2");
    let log_half = render(AudioRolloffMode::Logarithmic, 0.5);
    assert_close(log_half[1], 0.25 * 0.5_f32.sqrt(), "log factor 0.5");
    assert!(log_half[1] > log1[1] && log1[1] > log2[1]);

    // The legacy default path is bit-identical to the pre-parity
    // `voxy_audio::spatial_gains` helper for the same geometry.
    let mut descriptor = spatial_source();
    descriptor.rolloff_mode = AudioRolloffMode::Legacy;
    let (scene, _) = scene_with(descriptor, DISTANCE);
    let snapshot = extract_scene_audio(&scene, 8).unwrap();
    let listener = snapshot.listener.unwrap();
    let source = &snapshot.sources[0];
    let gains = rolloff_spatial_gains(&listener, source.position, &source.descriptor).unwrap();
    let legacy = voxy_audio::spatial_gains(
        listener.position,
        listener.right,
        source.position,
        NEAR,
        FAR,
    )
    .unwrap();
    assert_eq!(gains.map(f32::to_bits), legacy.map(f32::to_bits));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers distance-stage clamping and composition with cone, occlusion, blend, pan, gain and mute"
)]
fn volume_bounds_clamp_distance_stage_before_cone_occlusion_blend_pan_gain_and_mute() {
    let clip = constant_clip(0.5, 48_000);

    // Base half-volume sample at 16 m with near 8 / far 20: raw linear gain 1/3.
    let mut floored = spatial_source();
    floored.min_volume = 0.5;
    let (scene, owner) = scene_with(floored.clone(), DISTANCE);
    let mut runtime = baked_runtime(&scene, &clip);
    assert_eq!(runtime.source_min_volume(owner), Some(0.5));
    let out = steady(&mut runtime);
    assert_close(out[1], 0.25, "min_volume floor");
    assert_eq!(out[0], 0.0);

    let mut capped = spatial_source();
    capped.max_volume = 0.25;
    let (scene, _) = scene_with(capped, DISTANCE);
    let mut runtime = baked_runtime(&scene, &clip);
    let out = steady(&mut runtime);
    assert_close(out[1], 0.125, "max_volume cap");

    let mut pinned = spatial_source();
    pinned.min_volume = 0.5;
    pinned.max_volume = 0.5;
    let (scene, _) = scene_with(pinned, DISTANCE);
    let mut runtime = baked_runtime(&scene, &clip);
    assert_close(steady(&mut runtime)[1], 0.25, "min == max pin");

    // Cone multiplies after the distance clamp: 0.5 * 0.25 = 0.125 gain.
    let (mut scene, owner) = scene_with(floored.clone(), DISTANCE);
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
    let mut runtime = baked_runtime(&scene, &clip);
    assert_close(runtime.source_cone_gain(owner).unwrap(), 0.25, "cone gain");
    assert_close(steady(&mut runtime)[1], 0.0625, "cone after clamp");

    // Occlusion multiplies after the distance clamp: 0.5 * 0.5 = 0.25 gain.
    let (mut scene, owner) = scene_with(floored.clone(), DISTANCE);
    let wall = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(8.0, 0.0, 0.0),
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
    let mut runtime = baked_runtime(&scene, &clip);
    assert_eq!(runtime.source_occlusion(owner), Some(0.5));
    assert_close(steady(&mut runtime)[1], 0.125, "occlusion after clamp");

    // Both multiply the clamped distance gain: 0.5 * 0.25 * 0.5 = 0.0625.
    let (mut scene, owner) = scene_with(floored.clone(), DISTANCE);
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
                translation: Vec3::new(8.0, 0.0, 0.0),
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
    let mut runtime = baked_runtime(&scene, &clip);
    assert_close(
        steady(&mut runtime)[1],
        0.03125,
        "cone + occlusion after clamp",
    );

    // A partial spatial blend interpolates the clamped 3D pair toward [1, 1]:
    // [0, 0.5] -> [0.5, 0.75], then pan_stereo -0.5 -> [0.5, 0.375].
    let mut blended = spatial_source();
    blended.min_volume = 0.5;
    blended.spatial_blend = Some(0.5);
    blended.pan_stereo = -0.5;
    let (scene, _) = scene_with(blended, DISTANCE);
    let mut runtime = baked_runtime(&scene, &clip);
    let out = steady(&mut runtime);
    assert_close(out[0], 0.25, "blended left");
    assert_close(out[1], 0.1875, "blended right");
    assert_eq!(out[0].to_bits(), steady(&mut runtime)[0].to_bits());

    // Authored gain multiplies the clamped distance stage; mute zeroes the voice
    // and restores the same gain without changing the clamp.
    let mut gained = spatial_source();
    gained.gain = 0.25;
    gained.min_volume = 0.5;
    gained.pan_stereo = 1.0;
    let (scene, owner) = scene_with(gained, DISTANCE);
    let mut runtime = baked_runtime(&scene, &clip);
    assert_close(steady(&mut runtime)[1], 0.0625, "gain * clamp");
    assert!(runtime.set_source_mute(owner, true).unwrap());
    assert_eq!(steady(&mut runtime), [0.0; 2]);
    assert!(runtime.set_source_mute(owner, false).unwrap());
    assert_close(steady(&mut runtime)[1], 0.0625, "mute restores clamp");
    assert_eq!(runtime.source_effective_gain(owner), Some(0.25));

    // The legacy 2D route ignores the distance clamp and stays unity.
    let mut flat = spatial_source();
    flat.spatial = false;
    flat.min_volume = 0.5;
    flat.max_volume = 0.5;
    let (scene, _) = scene_with(flat, DISTANCE);
    let mut runtime = baked_runtime(&scene, &clip);
    let out = steady(&mut runtime);
    assert_close(out[0], 0.5, "2D left unchanged");
    assert_close(out[1], 0.5, "2D right unchanged");
}

#[test]
fn rolloff_volume_setters_and_authored_resync_apply_without_voice_restart() {
    let clip = constant_clip(0.25, 48_000);
    let (mut scene, owner) = scene_with(spatial_source(), DISTANCE);
    let mut runtime = baked_runtime(&scene, &clip);
    let voice = runtime.source_voice_id(owner).unwrap();
    assert_close(steady(&mut runtime)[1], 0.25 / 3.0, "linear default");
    assert_eq!(runtime.source_rolloff_factor(owner), Some(1.0));
    assert_eq!(runtime.source_min_volume(owner), Some(0.0));
    assert_eq!(runtime.source_max_volume(owner), Some(1.0));
    assert_eq!(
        runtime.source_velocity_update_mode(owner),
        Some(AudioVelocityUpdateMode::Auto)
    );

    let cursor = runtime.source_time(owner).unwrap();
    assert!(runtime.set_source_rolloff_factor(owner, 2.0).unwrap());
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner).unwrap(), cursor);
    assert_eq!(runtime.source_rolloff_factor(owner), Some(2.0));
    assert_close(steady(&mut runtime)[1], 0.25 / 9.0, "factor 2 setter");

    assert!(runtime.set_source_rolloff_factor(owner, 1.0).unwrap());
    assert!(runtime.set_source_max_volume(owner, 0.25).unwrap());
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_close(steady(&mut runtime)[1], 0.0625, "max_volume setter");
    assert!(runtime.set_source_min_volume(owner, 0.3).is_err());
    assert_eq!(runtime.source_min_volume(owner), Some(0.0));
    assert!(runtime.set_source_max_volume(owner, 1.0).unwrap());
    assert!(runtime.set_source_rolloff_factor(owner, 2.0).unwrap());
    assert!(runtime.set_source_min_volume(owner, 0.3).unwrap());
    assert_eq!(runtime.source_min_volume(owner), Some(0.3));
    assert_close(steady(&mut runtime)[1], 0.075, "min_volume setter");
    assert_eq!(runtime.source_voice_id(owner), Some(voice));

    // Invalid local inputs reject before changing any state.
    for factor in [0.05_f32, 10.5, f32::NAN, f32::INFINITY] {
        assert!(runtime.set_source_rolloff_factor(owner, factor).is_err());
    }
    for value in [-0.1_f32, 1.1, f32::NAN] {
        assert!(runtime.set_source_min_volume(owner, value).is_err());
        assert!(runtime.set_source_max_volume(owner, value).is_err());
    }
    assert_eq!(runtime.source_rolloff_factor(owner), Some(2.0));
    assert_eq!(runtime.source_min_volume(owner), Some(0.3));
    assert_eq!(runtime.source_max_volume(owner), Some(1.0));
    assert_eq!(runtime.source_voice_id(owner), Some(voice));

    // Unknown owners are no-ops for every new setter/getter.
    let (_, foreign) = scene_with(spatial_source(), DISTANCE);
    assert_eq!(runtime.source_rolloff_factor(foreign), None);
    assert_eq!(runtime.source_min_volume(foreign), None);
    assert_eq!(runtime.source_max_volume(foreign), None);
    assert_eq!(runtime.source_velocity_update_mode(foreign), None);
    assert!(!runtime.set_source_rolloff_factor(foreign, 2.0).unwrap());
    assert!(!runtime.set_source_min_volume(foreign, 0.2).unwrap());
    assert!(!runtime.set_source_max_volume(foreign, 0.8).unwrap());
    assert!(
        !runtime
            .set_source_velocity_update_mode(foreign, AudioVelocityUpdateMode::FixedUpdate)
            .unwrap()
    );

    // A metadata-only velocity mode change keeps the voice and cursor.
    assert!(
        runtime
            .set_source_velocity_update_mode(owner, AudioVelocityUpdateMode::FixedUpdate)
            .unwrap()
    );
    assert_eq!(
        runtime.source_velocity_update_mode(owner),
        Some(AudioVelocityUpdateMode::FixedUpdate)
    );
    assert_eq!(runtime.source_voice_id(owner), Some(voice));

    // Authored changes apply on the next synchronize without a restart: the
    // same voice id and cursor continue, and the new curve/bounds take effect.
    let cursor = runtime.source_time(owner).unwrap();
    {
        let descriptor = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
        descriptor.rolloff_factor = 3.0;
        descriptor.min_volume = 0.25;
        descriptor.max_volume = 0.8;
        descriptor.velocity_update_mode = AudioVelocityUpdateMode::DynamicUpdate;
    }
    resync(&mut runtime, &scene, &clip);
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner).unwrap(), cursor);
    assert_eq!(runtime.source_rolloff_factor(owner), Some(3.0));
    assert_eq!(runtime.source_min_volume(owner), Some(0.25));
    assert_eq!(runtime.source_max_volume(owner), Some(0.8));
    assert_eq!(
        runtime.source_velocity_update_mode(owner),
        Some(AudioVelocityUpdateMode::DynamicUpdate)
    );
    // (1/3)^3 = 1/27, floored at 0.25; sample 0.25 -> 0.0625.
    assert_close(steady(&mut runtime)[1], 0.0625, "authored resync");
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
}

#[test]
fn velocity_update_mode_is_metadata_only_for_doppler_and_output() {
    let clip = constant_clip(0.25, 48_000);
    let mut measured = Vec::new();
    for mode in [
        AudioVelocityUpdateMode::Auto,
        AudioVelocityUpdateMode::FixedUpdate,
        AudioVelocityUpdateMode::DynamicUpdate,
    ] {
        let mut descriptor = AudioSource {
            asset: "tone".into(),
            gain: 0.8,
            looping: true,
            spatial: true,
            near: 1.0,
            far: 100.0,
            velocity_update_mode: mode,
            ..Default::default()
        };
        descriptor.reverb_send = 0.0;
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(10.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
        runtime
            .synchronize_at(&extract_scene_audio(&scene, 8).unwrap(), 0.1, |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_velocity_update_mode(owner), Some(mode));
        scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        runtime
            .synchronize_at(&extract_scene_audio(&scene, 8).unwrap(), 0.1, |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let mut output = vec![[0.0; 2]; 32];
        runtime.render(&mut output);
        let bits: Vec<u32> = output
            .iter()
            .flatten()
            .map(|sample| sample.to_bits())
            .collect();
        measured.push((runtime.source_doppler_pitch(owner).unwrap(), bits));
    }
    assert!(measured[0].0 > 1.0, "moving source must pitch up");
    assert_eq!(measured[0].0, measured[1].0);
    assert_eq!(measured[0].0, measured[2].0);
    assert_eq!(measured[0].1, measured[1].1);
    assert_eq!(measured[0].1, measured[2].1);
}
