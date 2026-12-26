//! Unity `AudioSource.reverbZoneMix` / `bypassReverbZones` /
//! `bypassListenerEffects` and `AudioListener.velocityUpdateMode` parity tests:
//! legacy defaults, effective send composition, dry/filter preservation,
//! listener-level bypass, metadata-only listener mode, setters and no-restart
//! authored updates.

use super::*;
use crate::{
    AudioListener, AudioReverb, AudioSource, AudioVelocityUpdateMode, extract_scene_audio,
};
use glam::Vec3;
use voxy_scene::{SceneGraph, Transform};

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

fn bits(frames: &[[f32; 2]]) -> Vec<u32> {
    frames
        .iter()
        .flatten()
        .map(|sample| sample.to_bits())
        .collect()
}

fn descriptor(send: f32, mix: f32) -> AudioSource {
    AudioSource {
        asset: "tone".into(),
        gain: 1.0,
        looping: true,
        spatial: false,
        near: 1.0,
        far: 20.0,
        reverb_send: send,
        reverb_zone_mix: mix,
        ..Default::default()
    }
}

fn scene_with(descriptor: AudioSource) -> (SceneGraph, NodeId, NodeId) {
    let mut scene = SceneGraph::new(4);
    let listener = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(listener, AudioListener::default())
        .unwrap();
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, descriptor).unwrap();
    (scene, listener, owner)
}

fn add_reverb(scene: &mut SceneGraph) -> NodeId {
    let zone = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            zone,
            AudioReverb {
                preset: None,
                room_size: [8.0, 3.0, 10.0],
                absorption: 0.3,
                wet: 0.8,
                damping: 0.0,
                pre_delay: 0.0,
                falloff: 0.0,
            },
        )
        .unwrap();
    zone
}

fn render_bits(scene: &SceneGraph, clip: &Clip, frames: usize) -> Vec<u32> {
    let mut runtime = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    runtime
        .synchronize(
            &extract_scene_audio(scene, 8).unwrap(),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    let mut out = vec![[0.0; 2]; frames];
    runtime.render(&mut out);
    bits(&out)
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers effective send levels, clamping, local setters, authored resync and absent owners"
)]
fn reverb_zone_mix_scales_send_and_updates_without_restart() {
    let clip = constant_clip(0.25, 48_000);
    let dry = {
        let (scene, _, _) = scene_with(descriptor(1.0, 1.0));
        render_bits(&scene, &clip, 3_000)
    };
    let with = |send: f32, mix: f32| {
        let (mut scene, _, _) = scene_with(descriptor(send, mix));
        add_reverb(&mut scene);
        render_bits(&scene, &clip, 3_000)
    };
    let full = with(1.0, 1.0);
    let half = with(1.0, 0.5);
    let zero = with(1.0, 0.0);
    assert_ne!(full, dry, "full send must add wet reverb");
    assert_ne!(half, dry, "half send must still add wet reverb");
    assert_ne!(half, full, "half send must be quieter than full send");
    assert_eq!(zero, dry, "zero reverb_zone_mix must be the exact dry path");
    // send * mix composes: 1.0 * 0.5 == 0.5 * 1.0 and 0.4 * 0.5 == 0.2.
    let explicit_half = with(0.5, 1.0);
    assert_eq!(half, explicit_half, "1.0 * 0.5 must equal 0.5 * 1.0");
    let composed = with(0.4, 0.5);
    let explicit_one_fifth = with(0.2, 1.0);
    assert_eq!(composed, explicit_one_fifth, "0.4 * 0.5 must equal 0.2");
    assert_eq!(with(0.4, 1.0), with(0.4, 1.0));

    let (mut scene, _, owner) = scene_with(descriptor(0.8, 1.0));
    add_reverb(&mut scene);
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 8).unwrap(), |_| {
            Ok(clip.clone())
        })
        .unwrap();
    let voice = runtime.source_voice_id(owner).unwrap();
    assert_eq!(runtime.source_reverb_send(owner), Some(0.8));
    assert_eq!(runtime.source_reverb_zone_mix(owner), Some(1.0));
    assert_eq!(runtime.source_effective_reverb_send(owner), Some(0.8));
    assert_eq!(runtime.mixer.reverb_send(voice), Some(0.8));
    runtime.render(&mut [[0.0; 2]; 480]);
    let time = runtime.source_time(owner).unwrap();
    let voice = runtime.source_voice_id(owner).unwrap();

    // Local mix/send/bypass setters compose without restarting or moving time.
    assert!(runtime.set_source_reverb_zone_mix(owner, 0.5).unwrap());
    assert_eq!(runtime.source_reverb_zone_mix(owner), Some(0.5));
    assert_eq!(runtime.source_effective_reverb_send(owner), Some(0.4));
    assert_eq!(runtime.mixer.reverb_send(voice), Some(0.4));
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner), Some(time));
    assert!(runtime.set_source_reverb_send(owner, 0.5).unwrap());
    assert_eq!(runtime.source_reverb_send(owner), Some(0.5));
    assert_eq!(runtime.source_effective_reverb_send(owner), Some(0.25));
    assert_eq!(runtime.mixer.reverb_send(voice), Some(0.25));
    for invalid in [f32::NAN, -0.1, 1.1, f32::INFINITY] {
        assert!(runtime.set_source_reverb_zone_mix(owner, invalid).is_err());
    }
    assert_eq!(runtime.source_reverb_zone_mix(owner), Some(0.5));
    assert!(runtime.set_source_bypass_reverb_zones(owner, true).unwrap());
    assert_eq!(runtime.source_bypass_reverb_zones(owner), Some(true));
    assert_eq!(runtime.source_effective_reverb_send(owner), Some(0.0));
    assert_eq!(runtime.mixer.reverb_send(voice), Some(0.0));
    assert_eq!(runtime.source_reverb_send(owner), Some(0.5));
    assert!(
        runtime
            .set_source_bypass_reverb_zones(owner, false)
            .unwrap()
    );
    assert_eq!(runtime.mixer.reverb_send(voice), Some(0.25));
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner), Some(time));

    // Authored mix/send changes apply on the next sync without a restart.
    {
        let state = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
        state.reverb_send = 0.8;
        state.reverb_zone_mix = 0.25;
    }
    runtime
        .synchronize(&extract_scene_audio(&scene, 8).unwrap(), |_| {
            panic!("reverb change must not restart the voice")
        })
        .unwrap();
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner), Some(time));
    assert_eq!(runtime.source_reverb_zone_mix(owner), Some(0.25));
    assert_eq!(runtime.source_reverb_send(owner), Some(0.8));
    assert_eq!(runtime.source_effective_reverb_send(owner), Some(0.2));
    assert_eq!(runtime.mixer.reverb_send(voice), Some(0.2));

    // Unknown owners are no-ops; foreign setters reject nothing and report false.
    let (_, _, foreign) = scene_with(descriptor(1.0, 1.0));
    for getter in [
        runtime.source_reverb_zone_mix(foreign),
        runtime.source_effective_reverb_send(foreign),
    ] {
        assert_eq!(getter, None);
    }
    assert_eq!(runtime.source_bypass_reverb_zones(foreign), None);
    assert_eq!(runtime.source_bypass_listener_effects(foreign), None);
    assert!(!runtime.set_source_reverb_zone_mix(foreign, 0.5).unwrap());
    assert!(
        !runtime
            .set_source_bypass_reverb_zones(foreign, true)
            .unwrap()
    );
    assert!(
        !runtime
            .set_source_bypass_listener_effects(foreign, true)
            .unwrap()
    );
}

#[test]
fn reverb_zone_mix_setter_composes_with_send_setter_and_gain_ramp() {
    let clip = constant_clip(0.25, 48_000);
    let (mut scene_mix, _, owner_mix) = scene_with(descriptor(1.0, 0.25));
    let (mut scene_send, _, owner_send) = scene_with(descriptor(0.25, 1.0));
    add_reverb(&mut scene_mix);
    add_reverb(&mut scene_send);
    let mut by_mix = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    let mut by_send = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    by_mix
        .synchronize(&extract_scene_audio(&scene_mix, 8).unwrap(), |_| {
            Ok(clip.clone())
        })
        .unwrap();
    by_send
        .synchronize(&extract_scene_audio(&scene_send, 8).unwrap(), |_| {
            Ok(clip.clone())
        })
        .unwrap();
    let voice_mix = by_mix.source_voice_id(owner_mix).unwrap();
    let voice_send = by_send.source_voice_id(owner_send).unwrap();
    assert_eq!(by_mix.mixer.reverb_send(voice_mix), Some(0.25));
    assert_eq!(by_send.mixer.reverb_send(voice_send), Some(0.25));
    assert!(by_mix.ramp_source_gain(owner_mix, 0.1, 300).unwrap());
    assert!(by_send.ramp_source_gain(owner_send, 0.1, 300).unwrap());
    let compare = |by_mix: &mut SceneAudioRuntime, by_send: &mut SceneAudioRuntime| {
        let mut mix_out = vec![[0.0; 2]; 100];
        let mut send_out = vec![[0.0; 2]; 100];
        by_mix.render(&mut mix_out);
        by_send.render(&mut send_out);
        assert_eq!(bits(&mix_out), bits(&send_out));
        assert_eq!(
            by_mix.source_time(owner_mix),
            by_send.source_time(owner_send)
        );
    };
    compare(&mut by_mix, &mut by_send);
    assert!(by_mix.set_source_reverb_zone_mix(owner_mix, 0.5).unwrap());
    assert!(by_send.set_source_reverb_send(owner_send, 0.5).unwrap());
    assert_eq!(by_mix.mixer.reverb_send(voice_mix), Some(0.5));
    assert_eq!(by_send.mixer.reverb_send(voice_send), Some(0.5));
    assert_eq!(by_mix.source_voice_id(owner_mix), Some(voice_mix));
    assert_eq!(by_send.source_voice_id(owner_send), Some(voice_send));
    compare(&mut by_mix, &mut by_send);
    assert!(by_mix.set_source_reverb_send(owner_mix, 0.4).unwrap());
    assert!(by_send.set_source_reverb_zone_mix(owner_send, 0.4).unwrap());
    assert_eq!(by_mix.mixer.reverb_send(voice_mix), Some(0.2));
    assert_eq!(by_send.mixer.reverb_send(voice_send), Some(0.2));
    compare(&mut by_mix, &mut by_send);
    // The in-flight ramp is still running after both reverb retunes.
    assert_eq!(by_mix.source_voice_id(owner_mix), Some(voice_mix));
    assert_eq!(by_mix.source_time_samples(owner_mix), Some(300));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers dry parity, filter preservation, listener-volume independence and toggle-by-sync without restart"
)]
fn bypass_reverb_zones_zeroes_only_wet_and_preserves_dry_filters_and_listener_volume() {
    use crate::audio_scene::AudioLowPassFilter;
    let clip = tone_clip(2_000.0, 12_000);
    let (mut wet_scene, _wet_listener, wet_owner) = scene_with(descriptor(1.0, 1.0));
    add_reverb(&mut wet_scene);
    let (mut bypass_scene, _bypass_listener, bypass_owner) = scene_with(descriptor(1.0, 1.0));
    add_reverb(&mut bypass_scene);
    {
        let state = bypass_scene
            .component_mut::<AudioSource>(bypass_owner)
            .unwrap()
            .unwrap();
        state.bypass_reverb_zones = true;
    }
    let (mut dry_scene, _, dry_owner) = scene_with(descriptor(1.0, 1.0));
    let wet = render_bits(&wet_scene, &clip, 4_000);
    let bypassed = render_bits(&bypass_scene, &clip, 4_000);
    let dry = render_bits(&dry_scene, &clip, 4_000);
    assert_ne!(wet, dry, "authoring a zone must add wet");
    assert_eq!(bypassed, dry, "bypass_reverb_zones must match the dry path");

    // A low-pass filter on the source is untouched by the reverb-zone bypass.
    let low = AudioLowPassFilter {
        cutoff_hz: 500.0,
        resonance: 1.0,
        ..AudioLowPassFilter::default()
    };
    wet_scene.insert_component(wet_owner, low.clone()).unwrap();
    bypass_scene
        .insert_component(bypass_owner, low.clone())
        .unwrap();
    dry_scene.insert_component(dry_owner, low).unwrap();
    assert_ne!(render_bits(&bypass_scene, &clip, 4_000), dry);
    assert_eq!(
        render_bits(&bypass_scene, &clip, 4_000),
        render_bits(&dry_scene, &clip, 4_000),
        "filtered dry path is preserved"
    );
    let mut probe = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    probe
        .synchronize(&extract_scene_audio(&bypass_scene, 8).unwrap(), |_| {
            Ok(clip.clone())
        })
        .unwrap();
    assert_eq!(probe.source_bypass(bypass_owner), Some(false));
    assert!(
        probe
            .source_filters(bypass_owner)
            .unwrap()
            .low_pass
            .is_some(),
        "source filter chain stays active"
    );

    // Listener volume still attenuates the bypassed source.
    let (mut scene_half, listener_half, half_owner) = scene_with(descriptor(1.0, 1.0));
    add_reverb(&mut scene_half);
    {
        let state = scene_half
            .component_mut::<AudioSource>(half_owner)
            .unwrap()
            .unwrap();
        state.bypass_reverb_zones = true;
    }
    scene_half
        .component_mut::<AudioListener>(listener_half)
        .unwrap()
        .unwrap()
        .volume = 0.5;
    let half = render_bits(&scene_half, &clip, 4_000);
    let expected: Vec<u32> = dry
        .iter()
        .map(|sample| (f32::from_bits(*sample) * 0.5).to_bits())
        .collect();
    assert_eq!(half, expected, "listener volume still scales bypassed dry");

    // Toggling the flag through a sync updates only the send, without restart.
    let (mut scene, _, owner) = scene_with(descriptor(0.8, 1.0));
    add_reverb(&mut scene);
    {
        let state = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
        state.bypass_reverb_zones = true;
    }
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 8).unwrap(), |_| {
            Ok(clip.clone())
        })
        .unwrap();
    let voice = runtime.source_voice_id(owner).unwrap();
    assert_eq!(runtime.source_bypass_reverb_zones(owner), Some(true));
    assert_eq!(runtime.source_reverb_send(owner), Some(0.8));
    assert_eq!(runtime.source_effective_reverb_send(owner), Some(0.0));
    assert_eq!(runtime.mixer.reverb_send(voice), Some(0.0));
    runtime.render(&mut [[0.0; 2]; 200]);
    let time = runtime.source_time(owner).unwrap();
    {
        let state = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
        state.bypass_reverb_zones = false;
    }
    runtime
        .synchronize(&extract_scene_audio(&scene, 8).unwrap(), |_| {
            panic!("bypass toggle must not restart the voice")
        })
        .unwrap();
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner), Some(time));
    assert_eq!(runtime.mixer.reverb_send(voice), Some(0.8));
    let mut after = vec![[0.0; 2]; 4_000];
    runtime.render(&mut after);
    assert!(bits(&after).iter().any(|bits| *bits != 0));

    // The filter-chain `bypass` is independent and leaves the reverb send on.
    let (mut filter_bypass_scene, _, filter_owner) = scene_with(descriptor(0.8, 1.0));
    add_reverb(&mut filter_bypass_scene);
    filter_bypass_scene
        .component_mut::<AudioSource>(filter_owner)
        .unwrap()
        .unwrap()
        .bypass = true;
    filter_bypass_scene
        .insert_component(
            filter_owner,
            AudioLowPassFilter {
                cutoff_hz: 500.0,
                resonance: 1.0,
                ..AudioLowPassFilter::default()
            },
        )
        .unwrap();
    let mut independent = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    independent
        .synchronize(
            &extract_scene_audio(&filter_bypass_scene, 8).unwrap(),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    let filter_voice = independent.source_voice_id(filter_owner).unwrap();
    assert_eq!(independent.source_bypass(filter_owner), Some(true));
    assert!(
        independent
            .source_filters(filter_owner)
            .unwrap()
            .is_bypass()
    );
    assert_eq!(independent.mixer.reverb_send(filter_voice), Some(0.8));
}

#[test]
fn bypass_listener_effects_bypasses_listener_pause_and_volume_like_ignore_flags() {
    let clip = constant_clip(0.25, 48_000);
    let (mut scene, listener, owner) = scene_with(descriptor(1.0, 1.0));
    scene
        .component_mut::<AudioListener>(listener)
        .unwrap()
        .unwrap()
        .volume = 0.5;
    {
        let state = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
        state.bypass_listener_effects = true;
    }
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 8).unwrap(), |_| {
            Ok(clip.clone())
        })
        .unwrap();
    assert_eq!(runtime.source_bypass_listener_effects(owner), Some(true));
    assert_eq!(runtime.source_ignore_listener_pause(owner), Some(false));
    assert_eq!(runtime.source_ignore_listener_volume(owner), Some(false));
    let voice = runtime.source_voice_id(owner).unwrap();
    let mut out = vec![[0.0; 2]; 64];
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.25, 0.25]));
    // The control (no umbrella) is attenuated by listener volume 0.5.
    let (mut control_scene, control_listener, control_owner) = scene_with(descriptor(1.0, 1.0));
    control_scene
        .component_mut::<AudioListener>(control_listener)
        .unwrap()
        .unwrap()
        .volume = 0.5;
    let mut control = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    control
        .synchronize(&extract_scene_audio(&control_scene, 8).unwrap(), |_| {
            Ok(clip.clone())
        })
        .unwrap();
    let mut control_out = vec![[0.0; 2]; 64];
    control.render(&mut control_out);
    assert!(control_out.iter().all(|frame| *frame == [0.125, 0.125]));

    // Listener pause: the umbrella source advances and renders; the control is
    // silent and frozen.
    runtime.set_listener_paused(true).unwrap();
    control.set_listener_paused(true).unwrap();
    let mut paused = vec![[0.0; 2]; 100];
    runtime.render(&mut paused);
    assert!(paused.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_time_samples(owner), Some(164));
    let mut control_paused = vec![[0.0; 2]; 100];
    control.render(&mut control_paused);
    assert!(control_paused.iter().all(|frame| *frame == [0.0; 2]));
    assert_eq!(control.source_time_samples(control_owner), Some(64));

    // Setter toggle and authored sync update without restarting or moving time.
    let time = runtime.source_time(owner).unwrap();
    assert!(
        runtime
            .set_source_bypass_listener_effects(owner, false)
            .unwrap()
    );
    assert_eq!(runtime.source_bypass_listener_effects(owner), Some(false));
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner), Some(time));
    let mut muted = vec![[0.0; 2]; 32];
    runtime.render(&mut muted);
    assert!(muted.iter().all(|frame| *frame == [0.0; 2]));
    assert_eq!(runtime.source_time_samples(owner), Some(164));
    assert!(
        runtime
            .set_source_bypass_listener_effects(owner, true)
            .unwrap()
    );
    let mut resumed = vec![[0.0; 2]; 16];
    runtime.render(&mut resumed);
    assert!(resumed.iter().all(|frame| *frame == [0.25, 0.25]));
    assert_eq!(runtime.source_voice_id(owner), Some(voice));

    // Authored flag changes apply on the next sync without a restart.
    runtime.set_listener_paused(false).unwrap();
    {
        let state = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
        state.bypass_listener_effects = false;
    }
    runtime
        .synchronize(&extract_scene_audio(&scene, 8).unwrap(), |_| {
            panic!("umbrella toggle must not restart the voice")
        })
        .unwrap();
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    let mut attenuated = vec![[0.0; 2]; 16];
    runtime.render(&mut attenuated);
    assert!(attenuated.iter().all(|frame| *frame == [0.125, 0.125]));
    let (_, _, foreign) = scene_with(descriptor(1.0, 1.0));
    assert_eq!(runtime.source_bypass_listener_effects(foreign), None);
    assert!(
        !runtime
            .set_source_bypass_listener_effects(foreign, true)
            .unwrap()
    );
}

#[test]
fn bypass_listener_effects_zeroes_shared_reverb_but_not_source_filters() {
    use crate::audio_scene::AudioLowPassFilter;
    let clip = tone_clip(2_000.0, 12_000);
    let (mut scene, _, owner) = scene_with(descriptor(1.0, 1.0));
    add_reverb(&mut scene);
    {
        let state = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
        state.bypass_listener_effects = true;
    }
    let (dry_scene, _, _) = scene_with(descriptor(1.0, 1.0));
    let dry = render_bits(&dry_scene, &clip, 4_000);
    assert_eq!(
        render_bits(&scene, &clip, 4_000),
        dry,
        "the listener umbrella must zero the shared reverb wet"
    );
    let low = AudioLowPassFilter {
        cutoff_hz: 500.0,
        resonance: 1.0,
        ..AudioLowPassFilter::default()
    };
    scene.insert_component(owner, low.clone()).unwrap();
    let (mut dry_filtered, _, dry_filtered_owner) = scene_with(descriptor(1.0, 1.0));
    dry_filtered
        .insert_component(dry_filtered_owner, low)
        .unwrap();
    assert_eq!(
        render_bits(&scene, &clip, 4_000),
        render_bits(&dry_filtered, &clip, 4_000),
        "source filter chain is applied while the umbrella bypasses the reverb"
    );
    let mut probe = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    probe
        .synchronize(&extract_scene_audio(&scene, 8).unwrap(), |_| {
            Ok(clip.clone())
        })
        .unwrap();
    assert_eq!(probe.source_bypass_reverb_zones(owner), Some(false));
    assert!(probe.source_filters(owner).unwrap().low_pass.is_some());

    // Toggle the umbrella back off: the send (and wet) returns with no restart.
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 8).unwrap(), |_| {
            Ok(clip.clone())
        })
        .unwrap();
    let voice = runtime.source_voice_id(owner).unwrap();
    assert_eq!(runtime.mixer.reverb_send(voice), Some(0.0));
    assert_eq!(runtime.source_effective_reverb_send(owner), Some(0.0));
    runtime.render(&mut [[0.0; 2]; 100]);
    let time = runtime.source_time(owner).unwrap();
    {
        let state = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
        state.bypass_listener_effects = false;
    }
    runtime
        .synchronize(&extract_scene_audio(&scene, 8).unwrap(), |_| {
            panic!("umbrella toggle must not restart the voice")
        })
        .unwrap();
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner), Some(time));
    assert_eq!(runtime.source_effective_reverb_send(owner), Some(1.0));
    assert_eq!(runtime.mixer.reverb_send(voice), Some(1.0));
    let mut wet = vec![[0.0; 2]; 4_000];
    runtime.render(&mut wet);
    assert!(bits(&wet).iter().any(|bits| *bits != 0));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers metadata-only Doppler parity across all modes, setter/sync updates and listenerless runtime"
)]
fn listener_velocity_update_mode_is_metadata_only_and_updates_without_restart() {
    let clip = constant_clip(0.25, 48_000);
    let mut measured = Vec::new();
    for mode in [
        AudioVelocityUpdateMode::Auto,
        AudioVelocityUpdateMode::FixedUpdate,
        AudioVelocityUpdateMode::DynamicUpdate,
    ] {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                listener,
                AudioListener {
                    velocity_update_mode: mode,
                    ..Default::default()
                },
            )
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
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    gain: 0.8,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 100.0,
                    reverb_send: 0.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
        runtime
            .synchronize_at(&extract_scene_audio(&scene, 8).unwrap(), 0.1, |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.listener_velocity_update_mode(), Some(mode));
        let snapshot = extract_scene_audio(&scene, 8).unwrap();
        assert_eq!(
            snapshot.listener.unwrap().velocity_update_mode,
            mode,
            "snapshot must carry the listener mode"
        );
        scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .set_local(
                listener,
                Transform {
                    translation: Vec3::new(0.5, 0.0, 0.0),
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
        measured.push((
            runtime.source_doppler_pitch(owner).unwrap(),
            runtime.listener_velocity(),
            bits(&output),
        ));
    }
    assert!(
        measured[0].0 > 1.0,
        "moving source/listener must produce Doppler"
    );
    for other in &measured[1..] {
        assert_eq!(measured[0].0, other.0, "Doppler must be mode-independent");
        assert_eq!(measured[0].1, other.1, "listener velocity must match");
        assert_eq!(measured[0].2, other.2, "rendered output must match");
    }

    // Setter/sync updates are metadata only: the voice and cursor stay put.
    let mut scene = SceneGraph::new(2);
    let listener = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(listener, AudioListener::default())
        .unwrap();
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, descriptor(0.0, 1.0)).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    runtime
        .synchronize(&extract_scene_audio(&scene, 8).unwrap(), |_| {
            Ok(clip.clone())
        })
        .unwrap();
    let voice = runtime.source_voice_id(owner).unwrap();
    runtime.render(&mut [[0.0; 2]; 37]);
    let time = runtime.source_time(owner).unwrap();
    assert_eq!(
        runtime.listener_velocity_update_mode(),
        Some(AudioVelocityUpdateMode::Auto)
    );
    assert!(
        runtime
            .set_listener_velocity_update_mode(AudioVelocityUpdateMode::FixedUpdate)
            .unwrap()
    );
    assert_eq!(
        runtime.listener_velocity_update_mode(),
        Some(AudioVelocityUpdateMode::FixedUpdate)
    );
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner), Some(time));
    {
        let listener_state = scene
            .component_mut::<AudioListener>(listener)
            .unwrap()
            .unwrap();
        listener_state.velocity_update_mode = AudioVelocityUpdateMode::DynamicUpdate;
    }
    runtime
        .synchronize(&extract_scene_audio(&scene, 8).unwrap(), |_| {
            panic!("listener mode change must not restart the source voice")
        })
        .unwrap();
    assert_eq!(
        runtime.listener_velocity_update_mode(),
        Some(AudioVelocityUpdateMode::DynamicUpdate)
    );
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner), Some(time));

    // No active listener: getter is None and the setter is a no-op.
    let mut bare = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    assert_eq!(bare.listener_velocity_update_mode(), None);
    assert!(
        !bare
            .set_listener_velocity_update_mode(AudioVelocityUpdateMode::FixedUpdate)
            .unwrap()
    );
}
