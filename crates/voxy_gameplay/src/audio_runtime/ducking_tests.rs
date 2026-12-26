//! Runtime integration tests for AudioMixer sidechain ducking: deterministic
//! attack/release envelopes, source-group activity, composition with
//! authored/snapshot/runtime gains, multi-duck multiplication, checkpoint
//! continuation, legacy byte exactness and tamper validation.
use super::*;
use crate::audio_scene::{
    AudioMixerDuckElement, AudioMixerGroupElement, AudioMixerSnapshotElement,
    AudioMixerSnapshotSelector,
};
use crate::{SceneAudioCheckpoint, SceneAudioCheckpointLimits, extract_scene_audio};
use voxy_scene::{ObjectId, SceneGraph, Transform};

fn spawn(scene: &mut SceneGraph) -> NodeId {
    scene.spawn(None, Transform::default()).unwrap()
}

fn group(name: &str, parent: Option<&str>, gain: f32, bus: Option<u16>) -> AudioMixerGroupElement {
    AudioMixerGroupElement {
        name: name.into(),
        parent: parent.map(str::to_owned),
        gain,
        bus,
    }
}

fn duck(
    name: &str,
    source_group: &str,
    target_group: &str,
    amount: f32,
    attack_seconds: f32,
    release_seconds: f32,
) -> AudioMixerDuckElement {
    AudioMixerDuckElement {
        name: name.into(),
        source_group: source_group.into(),
        target_group: target_group.into(),
        amount,
        attack_seconds,
        release_seconds,
        enabled: true,
    }
}

fn snapshot(
    name: &str,
    gains: &[(&str, f32)],
    transition: Option<f32>,
) -> AudioMixerSnapshotElement {
    AudioMixerSnapshotElement {
        name: name.into(),
        group_gains: gains
            .iter()
            .map(|(name, gain)| ((*name).into(), *gain))
            .collect(),
        transition_seconds: transition,
    }
}

fn source(gain: f32, bus: u16, mixer_group: Option<&str>) -> AudioSource {
    AudioSource {
        asset: "tone".into(),
        import_settings: None,
        bus,
        gain,
        looping: true,
        spatial: false,
        near: 1.0,
        far: 5.0,
        reverb_send: 1.0,
        mixer_group: mixer_group.map(str::to_owned),
        ..Default::default()
    }
}

fn clip(frames: usize, sample: f32) -> Clip {
    Clip::new(48_000, vec![[sample; 2]; frames]).unwrap()
}

fn sync(runtime: &mut SceneAudioRuntime, snapshot: &SceneAudioSnapshot, clip: &Clip) {
    runtime.synchronize(snapshot, |_| Ok(clip.clone())).unwrap();
}

fn sync_at(runtime: &mut SceneAudioRuntime, snapshot: &SceneAudioSnapshot, clip: &Clip, dt: f64) {
    runtime
        .synchronize_at(snapshot, dt, |_| Ok(clip.clone()))
        .unwrap();
}

fn close(actual: Option<f32>, expected: f32) {
    let actual = actual.expect("expected Some(f32)");
    assert!(
        (actual - expected).abs() <= 1.0e-6,
        "expected {expected}, got {actual}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one fixture step sequence covers attack, hold, release, invalid elapsed time and source-group invariance"
)]
fn duck_envelope_attacks_and_releases_linearly_across_elapsed_syncs() {
    let mut scene = SceneGraph::new(8);
    let master = spawn(&mut scene);
    let music = spawn(&mut scene);
    let voice = spawn(&mut scene);
    let voice_source = spawn(&mut scene);
    let music_source = spawn(&mut scene);
    let duck_node = spawn(&mut scene);
    scene
        .insert_component(master, group("master", None, 0.5, Some(1)))
        .unwrap();
    scene
        .insert_component(music, group("music", Some("master"), 0.8, None))
        .unwrap();
    scene
        .insert_component(voice, group("voice", None, 1.0, Some(0)))
        .unwrap();
    scene
        .insert_component(voice_source, source(0.5, 0, Some("voice")))
        .unwrap();
    scene
        .insert_component(music_source, source(0.5, 1, Some("music")))
        .unwrap();
    scene
        .insert_component(duck_node, duck("duck", "voice", "music", 0.5, 0.2, 0.4))
        .unwrap();
    let snapshot = extract_scene_audio(&scene, 2).unwrap();
    assert_eq!(snapshot.mixer_ducks.len(), 1);
    assert_eq!(snapshot.mixer_ducks[0].amount, 0.5);
    let clip = clip(256, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 2, 2).unwrap();

    // The first sync starts the envelope at level 0 with the source group
    // already observed active: no elapsed time has passed yet.
    sync(&mut runtime, &snapshot, &clip);
    assert_eq!(runtime.mixer_duck_names(), ["duck"]);
    assert_eq!(runtime.mixer_duck_source_group("duck"), Some("voice"));
    assert_eq!(runtime.mixer_duck_target_group("duck"), Some("music"));
    assert_eq!(runtime.mixer_duck_amount("duck"), Some(0.5));
    assert_eq!(runtime.mixer_duck_active("duck"), Some(true));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.0));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(1.0));
    close(runtime.mixer_duck_group_factor("music"), 1.0);
    close(runtime.mixer_group_gain("music"), 0.8);
    close(runtime.mixer_group_chain_gain("music"), 0.4);
    close(runtime.source_mixer_gain(music_source), 0.4);
    close(runtime.source_effective_gain(music_source), 0.2);
    assert_eq!(runtime.mixer_duck_factor("ghost"), None);
    assert_eq!(runtime.mixer_duck_active("ghost"), None);
    assert_eq!(runtime.mixer_duck_level("ghost"), None);
    assert_eq!(runtime.mixer_duck_group_factor("ghost"), None);
    let music_voice = runtime.source_voice_id(music_source);
    let voice_voice = runtime.source_voice_id(voice_source);
    assert!(music_voice.is_some());
    assert!(voice_voice.is_some());

    // 0.05 s of a 0.2 s attack -> level 0.25, factor 1 - 0.5 * 0.25 = 0.875.
    sync_at(&mut runtime, &snapshot, &clip, 0.05);
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.25));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.875));
    close(runtime.mixer_duck_group_factor("music"), 0.875);
    close(runtime.mixer_group_gain("music"), 0.8 * 0.875);
    close(runtime.mixer_group_chain_gain("music"), 0.5 * 0.8 * 0.875);
    close(runtime.source_mixer_gain(music_source), 0.5 * 0.8 * 0.875);
    close(
        runtime.source_effective_gain(music_source),
        0.5 * 0.5 * 0.8 * 0.875,
    );
    // The non-elapsed synchronize advances no envelope time.
    sync(&mut runtime, &snapshot, &clip);
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.25));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.875));

    sync_at(&mut runtime, &snapshot, &clip, 0.05);
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.5));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.75));
    close(runtime.mixer_group_gain("music"), 0.8 * 0.75);
    close(runtime.mixer_group_chain_gain("music"), 0.5 * 0.8 * 0.75);
    close(runtime.source_mixer_gain(music_source), 0.5 * 0.8 * 0.75);
    close(
        runtime.source_effective_gain(music_source),
        0.5 * 0.5 * 0.8 * 0.75,
    );

    sync_at(&mut runtime, &snapshot, &clip, 0.05);
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.75));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.625));
    sync_at(&mut runtime, &snapshot, &clip, 0.05);
    assert_eq!(runtime.mixer_duck_level("duck"), Some(1.0));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.5));
    close(runtime.mixer_group_gain("music"), 0.4);
    close(runtime.mixer_group_chain_gain("music"), 0.2);
    close(runtime.source_mixer_gain(music_source), 0.2);
    close(runtime.source_effective_gain(music_source), 0.1);
    // Saturates at full duck while the source group stays active.
    sync_at(&mut runtime, &snapshot, &clip, 0.5);
    assert_eq!(runtime.mixer_duck_level("duck"), Some(1.0));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.5));

    // The source group, its ancestors and the target's parent are untouched.
    assert_eq!(runtime.mixer_group_gain("voice"), Some(1.0));
    assert_eq!(runtime.mixer_group_chain_gain("voice"), Some(1.0));
    assert_eq!(runtime.source_mixer_gain(voice_source), Some(1.0));
    assert_eq!(runtime.source_effective_gain(voice_source), Some(0.5));
    assert_eq!(runtime.mixer_duck_group_factor("voice"), Some(1.0));
    assert_eq!(runtime.mixer_duck_group_factor("master"), Some(1.0));
    assert_eq!(runtime.mixer_group_gain("master"), Some(0.5));
    assert_eq!(runtime.mixer_group_chain_gain("master"), Some(0.5));

    // Pausing the source group's only voice targets release: 0.1 s of a
    // 0.4 s release from level 1 -> 0.75; activity is already false.
    runtime.set_source_paused(voice_source, true).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.1);
    assert_eq!(runtime.mixer_duck_active("duck"), Some(false));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.75));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.625));
    close(runtime.mixer_group_gain("music"), 0.8 * 0.625);
    close(runtime.mixer_group_chain_gain("music"), 0.5 * 0.8 * 0.625);
    sync_at(&mut runtime, &snapshot, &clip, 0.1);
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.5));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.75));
    sync_at(&mut runtime, &snapshot, &clip, 0.2);
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.0));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(1.0));
    close(runtime.mixer_group_gain("music"), 0.8);
    close(runtime.mixer_group_chain_gain("music"), 0.4);
    close(runtime.source_mixer_gain(music_source), 0.4);
    close(runtime.source_effective_gain(music_source), 0.2);

    // Unpausing attacks again from level 0; invalid elapsed time advances no
    // envelope time.
    runtime.set_source_paused(voice_source, false).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.1);
    assert_eq!(runtime.mixer_duck_active("duck"), Some(true));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.5));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.75));
    sync_at(&mut runtime, &snapshot, &clip, -1.0);
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.5));
    sync_at(&mut runtime, &snapshot, &clip, f64::NAN);
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.5));
    sync_at(&mut runtime, &snapshot, &clip, 0.1);
    assert_eq!(runtime.mixer_duck_level("duck"), Some(1.0));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.5));

    // Ducking only retargets gains: no voice id was restarted or replaced.
    assert_eq!(runtime.source_voice_id(music_source), music_voice);
    assert_eq!(runtime.source_voice_id(voice_source), voice_voice);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one fixture sequence covers voice start, pause, mute, group switch, stop and one-shot completion"
)]
fn duck_activity_tracks_voice_start_pause_mute_switch_stop_and_descendants() {
    let mut scene = SceneGraph::new(8);
    let voice = spawn(&mut scene);
    let voice_sub = spawn(&mut scene);
    let music = spawn(&mut scene);
    let voice_source = spawn(&mut scene);
    let music_source = spawn(&mut scene);
    let duck_node = spawn(&mut scene);
    scene
        .insert_component(voice, group("voice", None, 1.0, Some(0)))
        .unwrap();
    scene
        .insert_component(voice_sub, group("voice_sub", Some("voice"), 0.5, None))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 1.0, Some(1)))
        .unwrap();
    let mut voice_descriptor = source(0.5, 0, Some("voice_sub"));
    voice_descriptor.play_on_awake = false;
    scene
        .insert_component(voice_source, voice_descriptor)
        .unwrap();
    scene
        .insert_component(music_source, source(0.5, 1, Some("music")))
        .unwrap();
    scene
        .insert_component(duck_node, duck("duck", "voice", "music", 0.5, 0.0, 0.0))
        .unwrap();
    let mut snapshot = extract_scene_audio(&scene, 2).unwrap();
    let clip = clip(64, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 2, 2).unwrap();

    // A never-woken `play_on_awake: false` source holds no voice: inactive.
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert!(!runtime.source_has_voice(voice_source));
    assert_eq!(runtime.mixer_duck_active("duck"), Some(false));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.0));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(1.0));
    assert_eq!(runtime.source_mixer_gain(music_source), Some(1.0));

    // An explicit Play starts the voice; `voice_sub` is a descendant of the
    // duck's source group `voice`, so the duck turns on immediately.
    assert!(runtime.play_source(voice_source).unwrap());
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert!(runtime.source_has_voice(voice_source));
    assert_eq!(runtime.mixer_duck_active("duck"), Some(true));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(1.0));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.5));
    close(runtime.source_mixer_gain(music_source), 0.5);
    close(runtime.source_effective_gain(music_source), 0.25);
    // The duck never changes the source group's own chain (voice 1.0 *
    // voice_sub 0.5).
    close(runtime.source_mixer_gain(voice_source), 0.5);
    close(runtime.source_effective_gain(voice_source), 0.25);

    // A paused voice is not active.
    runtime.set_source_paused(voice_source, true).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_active("duck"), Some(false));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.0));
    runtime.set_source_paused(voice_source, false).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_active("duck"), Some(true));

    // Authored mute removes the source from duck activity while the voice and
    // cursor keep running.
    scene
        .component_mut::<AudioSource>(voice_source)
        .unwrap()
        .unwrap()
        .mute = true;
    snapshot = extract_scene_audio(&scene, 2).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.source_muted(voice_source), Some(true));
    assert!(runtime.source_has_voice(voice_source));
    assert_eq!(runtime.mixer_duck_active("duck"), Some(false));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.0));
    scene
        .component_mut::<AudioSource>(voice_source)
        .unwrap()
        .unwrap()
        .mute = false;
    snapshot = extract_scene_audio(&scene, 2).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_active("duck"), Some(true));

    // Switching the source to a group outside the source group's subtree
    // clears activity; switching to the source group itself restores it.
    scene
        .component_mut::<AudioSource>(voice_source)
        .unwrap()
        .unwrap()
        .mixer_group = Some("music".into());
    snapshot = extract_scene_audio(&scene, 2).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_active("duck"), Some(false));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.0));
    assert_eq!(runtime.source_mixer_group(voice_source), Some("music"));
    scene
        .component_mut::<AudioSource>(voice_source)
        .unwrap()
        .unwrap()
        .mixer_group = Some("voice".into());
    snapshot = extract_scene_audio(&scene, 2).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_active("duck"), Some(true));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(1.0));

    // An explicit stop ends activity; Play restores it.
    assert!(runtime.stop_source(voice_source).unwrap());
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_active("duck"), Some(false));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.0));
    assert!(runtime.play_source(voice_source).unwrap());
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_active("duck"), Some(true));

    // A non-looping one-shot ending naturally also ends duck activity.
    scene
        .component_mut::<AudioSource>(voice_source)
        .unwrap()
        .unwrap()
        .looping = false;
    snapshot = extract_scene_audio(&scene, 2).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_active("duck"), Some(true));
    runtime.render(&mut [[0.0; 2]; 128]);
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert!(!runtime.source_has_voice(voice_source));
    assert_eq!(runtime.mixer_duck_active("duck"), Some(false));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(0.0));
    assert_eq!(runtime.source_mixer_gain(music_source), Some(1.0));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one fixture sequence checks amount 0, amount 1 and multi-duck multiplication on one target"
)]
fn duck_amount_zero_is_transparent_amount_one_silences_and_ducks_multiply_on_one_target() {
    // Amount 0 is a transparent envelope (level still follows activity);
    // amount 1 reaches a zero target gain.
    let mut scene = SceneGraph::new(10);
    let voice = spawn(&mut scene);
    let voice2 = spawn(&mut scene);
    let music = spawn(&mut scene);
    let voice_source = spawn(&mut scene);
    let voice2_source = spawn(&mut scene);
    let music_source = spawn(&mut scene);
    let zero = spawn(&mut scene);
    let full = spawn(&mut scene);
    let half = spawn(&mut scene);
    scene
        .insert_component(voice, group("voice", None, 1.0, Some(0)))
        .unwrap();
    scene
        .insert_component(voice2, group("voice2", None, 1.0, Some(1)))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 1.0, Some(2)))
        .unwrap();
    scene
        .insert_component(voice_source, source(1.0, 0, Some("voice")))
        .unwrap();
    let mut second_descriptor = source(1.0, 1, Some("voice2"));
    second_descriptor.play_on_awake = false;
    scene
        .insert_component(voice2_source, second_descriptor)
        .unwrap();
    scene
        .insert_component(music_source, source(1.0, 2, Some("music")))
        .unwrap();
    scene
        .insert_component(zero, duck("zero", "voice", "music", 0.0, 0.0, 0.0))
        .unwrap();
    scene
        .insert_component(full, duck("full", "voice2", "music", 1.0, 0.0, 0.0))
        .unwrap();
    scene
        .insert_component(half, duck("half", "voice2", "music", 0.5, 0.0, 0.0))
        .unwrap();
    let snapshot = extract_scene_audio(&scene, 3).unwrap();
    let clip = clip(64, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 3, 3).unwrap();

    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_active("zero"), Some(true));
    assert_eq!(runtime.mixer_duck_level("zero"), Some(1.0));
    assert_eq!(runtime.mixer_duck_factor("zero"), Some(1.0));
    assert_eq!(runtime.mixer_duck_active("full"), Some(false));
    assert_eq!(runtime.mixer_duck_factor("full"), Some(1.0));
    assert_eq!(runtime.mixer_duck_factor("half"), Some(1.0));
    assert_eq!(runtime.mixer_duck_group_factor("music"), Some(1.0));
    assert_eq!(runtime.source_mixer_gain(music_source), Some(1.0));

    assert!(runtime.play_source(voice2_source).unwrap());
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_active("zero"), Some(true));
    assert_eq!(runtime.mixer_duck_factor("zero"), Some(1.0));
    assert_eq!(runtime.mixer_duck_active("full"), Some(true));
    assert_eq!(runtime.mixer_duck_level("full"), Some(1.0));
    assert_eq!(runtime.mixer_duck_factor("full"), Some(0.0));
    assert_eq!(runtime.mixer_duck_factor("half"), Some(0.5));
    assert_eq!(runtime.mixer_duck_group_factor("music"), Some(0.0));
    assert_eq!(runtime.mixer_group_gain("music"), Some(0.0));
    assert_eq!(runtime.mixer_group_chain_gain("music"), Some(0.0));
    assert_eq!(runtime.source_mixer_gain(music_source), Some(0.0));
    assert_eq!(runtime.source_effective_gain(music_source), Some(0.0));

    assert!(runtime.stop_source(voice2_source).unwrap());
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_active("full"), Some(false));
    assert_eq!(runtime.mixer_duck_factor("full"), Some(1.0));
    assert_eq!(runtime.mixer_duck_factor("half"), Some(1.0));
    assert_eq!(runtime.mixer_duck_group_factor("music"), Some(1.0));
    assert_eq!(runtime.mixer_group_gain("music"), Some(1.0));
    assert_eq!(runtime.source_mixer_gain(music_source), Some(1.0));

    assert!(runtime.stop_source(voice_source).unwrap());
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_active("zero"), Some(false));
    assert_eq!(runtime.mixer_duck_level("zero"), Some(0.0));
    assert_eq!(runtime.mixer_duck_factor("zero"), Some(1.0));

    // Two ducks on the same target multiply: 0.5 * 0.75 = 0.375.
    let mut scene = SceneGraph::new(9);
    let voice = spawn(&mut scene);
    let voice2 = spawn(&mut scene);
    let music = spawn(&mut scene);
    let voice_source = spawn(&mut scene);
    let voice2_source = spawn(&mut scene);
    let music_source = spawn(&mut scene);
    let first = spawn(&mut scene);
    let second = spawn(&mut scene);
    scene
        .insert_component(voice, group("voice", None, 1.0, Some(0)))
        .unwrap();
    scene
        .insert_component(voice2, group("voice2", None, 1.0, Some(1)))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.8, Some(2)))
        .unwrap();
    scene
        .insert_component(voice_source, source(1.0, 0, Some("voice")))
        .unwrap();
    scene
        .insert_component(voice2_source, source(1.0, 1, Some("voice2")))
        .unwrap();
    scene
        .insert_component(music_source, source(0.5, 2, Some("music")))
        .unwrap();
    scene
        .insert_component(first, duck("a", "voice", "music", 0.5, 0.0, 0.0))
        .unwrap();
    scene
        .insert_component(second, duck("b", "voice2", "music", 0.25, 0.0, 0.0))
        .unwrap();
    let snapshot = extract_scene_audio(&scene, 3).unwrap();
    let mut runtime = SceneAudioRuntime::new(48_000, 3, 3).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_names(), ["a", "b"]);
    assert_eq!(runtime.mixer_duck_factor("a"), Some(0.5));
    assert_eq!(runtime.mixer_duck_factor("b"), Some(0.75));
    close(runtime.mixer_duck_group_factor("music"), 0.375);
    close(runtime.mixer_group_gain("music"), 0.8 * 0.375);
    close(runtime.mixer_group_chain_gain("music"), 0.8 * 0.375);
    close(runtime.source_mixer_gain(music_source), 0.8 * 0.375);
    close(
        runtime.source_effective_gain(music_source),
        0.5 * 0.8 * 0.375,
    );

    // Releasing one duck leaves the other factor in place.
    runtime.set_source_paused(voice2_source, true).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_factor("a"), Some(0.5));
    assert_eq!(runtime.mixer_duck_factor("b"), Some(1.0));
    close(runtime.mixer_duck_group_factor("music"), 0.5);
    close(runtime.mixer_group_gain("music"), 0.4);

    runtime.set_source_paused(voice_source, true).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.01);
    assert_eq!(runtime.mixer_duck_group_factor("music"), Some(1.0));
    close(runtime.mixer_group_gain("music"), 0.8);
    close(runtime.source_mixer_gain(music_source), 0.8);
}

#[test]
fn duck_scales_target_effective_gain_and_descendants_but_never_the_source_group() {
    let mut scene = SceneGraph::new(12);
    let master = spawn(&mut scene);
    let music = spawn(&mut scene);
    let music_sub = spawn(&mut scene);
    let voice = spawn(&mut scene);
    let voice_sub = spawn(&mut scene);
    let sfx = spawn(&mut scene);
    let music_source = spawn(&mut scene);
    let voice_source = spawn(&mut scene);
    let sfx_source = spawn(&mut scene);
    let duck_node = spawn(&mut scene);
    scene
        .insert_component(master, group("master", None, 0.5, Some(1)))
        .unwrap();
    scene
        .insert_component(music, group("music", Some("master"), 0.8, None))
        .unwrap();
    scene
        .insert_component(music_sub, group("music_sub", Some("music"), 0.5, None))
        .unwrap();
    scene
        .insert_component(voice, group("voice", None, 1.0, Some(0)))
        .unwrap();
    scene
        .insert_component(voice_sub, group("voice_sub", Some("voice"), 0.5, None))
        .unwrap();
    scene
        .insert_component(sfx, group("sfx", None, 0.9, Some(2)))
        .unwrap();
    scene
        .insert_component(music_source, source(0.4, 1, Some("music_sub")))
        .unwrap();
    scene
        .insert_component(voice_source, source(0.8, 0, Some("voice_sub")))
        .unwrap();
    scene
        .insert_component(sfx_source, source(0.7, 2, Some("sfx")))
        .unwrap();
    scene
        .insert_component(duck_node, duck("duck", "voice", "music", 0.5, 0.0, 0.0))
        .unwrap();
    let snapshot = extract_scene_audio(&scene, 3).unwrap();
    let clip = clip(64, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 3, 3).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.01);

    // Authored chain: master 0.5 * music 0.8 * music_sub 0.5 = 0.2.
    // The duck multiplies the target's effective gain only: music 0.8 * 0.5
    // = 0.4, so music chain = 0.5 * 0.4 = 0.2 and music_sub chain = 0.5 *
    // 0.4 * 0.5 = 0.1.
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.5));
    assert_eq!(runtime.mixer_duck_group_factor("music"), Some(0.5));
    assert_eq!(runtime.mixer_duck_group_factor("music_sub"), Some(1.0));
    assert_eq!(runtime.mixer_duck_group_factor("gig"), None);
    close(runtime.mixer_group_gain("master"), 0.5);
    close(runtime.mixer_group_gain("music"), 0.4);
    close(runtime.mixer_group_gain("music_sub"), 0.5);
    close(runtime.mixer_group_chain_gain("master"), 0.5);
    close(runtime.mixer_group_chain_gain("music"), 0.2);
    close(runtime.mixer_group_chain_gain("music_sub"), 0.1);
    close(runtime.source_mixer_gain(music_source), 0.1);
    close(runtime.source_effective_gain(music_source), 0.04);

    // The source group and its child are unaffected.
    close(runtime.mixer_group_gain("voice"), 1.0);
    close(runtime.mixer_group_gain("voice_sub"), 0.5);
    close(runtime.mixer_group_chain_gain("voice"), 1.0);
    close(runtime.mixer_group_chain_gain("voice_sub"), 0.5);
    close(runtime.source_mixer_gain(voice_source), 0.5);
    close(runtime.source_effective_gain(voice_source), 0.4);
    assert_eq!(runtime.mixer_duck_group_factor("voice"), Some(1.0));
    assert_eq!(runtime.mixer_duck_group_factor("voice_sub"), Some(1.0));

    // A sibling root group is also unaffected.
    close(runtime.mixer_group_gain("sfx"), 0.9);
    close(runtime.mixer_group_chain_gain("sfx"), 0.9);
    close(runtime.source_mixer_gain(sfx_source), 0.9);
    close(runtime.source_effective_gain(sfx_source), 0.63);
    assert_eq!(runtime.mixer_duck_group_factor("sfx"), Some(1.0));

    // The target's descendants also inherit the factor through their chains
    // even though their own effective gain is untouched.
    assert_eq!(runtime.mixer_duck_active("duck"), Some(true));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(1.0));
}

#[test]
fn duck_composes_with_snapshot_override_and_runtime_group_trim() {
    let mut scene = SceneGraph::new(10);
    let master = spawn(&mut scene);
    let music = spawn(&mut scene);
    let voice = spawn(&mut scene);
    let music_source = spawn(&mut scene);
    let voice_source = spawn(&mut scene);
    let duck_node = spawn(&mut scene);
    let authored_snapshot = spawn(&mut scene);
    let loud_snapshot = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(master, group("master", None, 0.8, Some(0)))
        .unwrap();
    scene
        .insert_component(music, group("music", Some("master"), 0.5, None))
        .unwrap();
    scene
        .insert_component(voice, group("voice", None, 1.0, Some(1)))
        .unwrap();
    scene
        .insert_component(music_source, source(0.5, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(voice_source, source(0.75, 1, Some("voice")))
        .unwrap();
    scene
        .insert_component(duck_node, duck("duck", "voice", "music", 0.5, 0.0, 0.0))
        .unwrap();
    scene
        .insert_component(
            authored_snapshot,
            snapshot("duck-snap", &[("music", 0.25)], Some(0.0)),
        )
        .unwrap();
    scene
        .insert_component(
            loud_snapshot,
            snapshot("loud", &[("music", 1.0)], Some(0.0)),
        )
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "duck-snap".into(),
            },
        )
        .unwrap();
    let snapshot = extract_scene_audio(&scene, 2).unwrap();
    let clip = clip(64, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 2, 2).unwrap();
    sync_at(&mut runtime, &snapshot, &clip, 0.01);

    // Effective music gain = snapshot override 0.25 * trim 1.0 * duck 0.5 =
    // 0.125; chain = master 0.8 * 0.125 = 0.1. Authored gain stays 0.5.
    assert_eq!(runtime.mixer_group_authored_gain("music"), Some(0.5));
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.5));
    close(runtime.mixer_group_gain("music"), 0.125);
    close(runtime.mixer_group_chain_gain("music"), 0.1);
    close(runtime.source_mixer_gain(music_source), 0.1);
    close(runtime.source_effective_gain(music_source), 0.05);

    // Runtime trim multiplies on top of snapshot and duck: 0.25 * 0.5 * 0.5
    // = 0.0625.
    assert!(runtime.set_mixer_group_gain("music", 0.5).unwrap());
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.5));
    close(runtime.mixer_group_gain("music"), 0.0625);
    close(runtime.mixer_group_chain_gain("music"), 0.05);
    close(runtime.source_mixer_gain(music_source), 0.05);
    close(runtime.source_effective_gain(music_source), 0.025);
    close(runtime.source_mixer_gain(voice_source), 1.0);
    close(runtime.source_effective_gain(voice_source), 0.75);

    // Switching snapshots keeps the duck factor and the runtime trim:
    // 1.0 * 0.5 * 0.5 = 0.25, chain = 0.8 * 0.25 = 0.2.
    assert!(runtime.set_mixer_snapshot("loud", Some(0.0)).unwrap());
    close(runtime.mixer_group_gain("music"), 0.25);
    close(runtime.mixer_group_chain_gain("music"), 0.2);
    close(runtime.source_mixer_gain(music_source), 0.2);
    close(runtime.source_effective_gain(music_source), 0.1);
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.5));

    // Clearing runtime overrides returns to the authored snapshot while the
    // duck envelope remains: 0.25 * 1.0 * 0.5 = 0.125.
    assert!(runtime.reset_mixer_runtime_overrides().unwrap());
    close(runtime.mixer_group_gain("music"), 0.125);
    close(runtime.mixer_group_chain_gain("music"), 0.1);
    assert!(runtime.mixer_group_overrides().is_empty());

    // Clearing a trim with 1.0 keeps the same ducked result and removes the
    // override, proving the duck factor lives in the shared recompute.
    assert!(runtime.set_mixer_group_gain("music", 0.5).unwrap());
    close(runtime.mixer_group_gain("music"), 0.0625);
    assert!(runtime.set_mixer_group_gain("music", 1.0).unwrap());
    close(runtime.mixer_group_gain("music"), 0.125);
    assert!(runtime.mixer_group_overrides().is_empty());
    assert_eq!(runtime.mixer_duck_factor("duck"), Some(0.5));
    assert_eq!(runtime.mixer_duck_level("duck"), Some(1.0));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one checkpoint fixture covers mid-attack roundtrip, continuation, release and forged duck wires"
)]
fn duck_checkpoint_roundtrips_envelope_continues_and_rejects_tampering() {
    let mut scene = SceneGraph::new(8);
    let voice = spawn(&mut scene);
    let music = spawn(&mut scene);
    let voice_source = spawn(&mut scene);
    let music_source = spawn(&mut scene);
    let duck_node = spawn(&mut scene);
    scene
        .insert_component(voice, group("voice", None, 1.0, Some(0)))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.8, Some(1)))
        .unwrap();
    scene
        .insert_component(voice_source, source(0.5, 0, Some("voice")))
        .unwrap();
    scene
        .insert_component(music_source, source(0.5, 1, Some("music")))
        .unwrap();
    scene
        .insert_component(duck_node, duck("duck", "voice", "music", 0.5, 0.2, 0.4))
        .unwrap();
    let snapshot = extract_scene_audio(&scene, 2).unwrap();
    let clip = clip(256, 1.0);
    let mut original = SceneAudioRuntime::new(48_000, 2, 2).unwrap();
    sync_at(&mut original, &snapshot, &clip, 0.05);
    assert_eq!(original.mixer_duck_level("duck"), Some(0.25));
    assert_eq!(original.mixer_duck_factor("duck"), Some(0.875));
    original.render(&mut [[0.0; 2]; 20]);

    let identify = |node: NodeId| match node {
        node if node == voice_source => Some(ObjectId("voice-source".into())),
        node if node == music_source => Some(ObjectId("music-source".into())),
        _ => None,
    };
    let saved = original
        .checkpoint(identify, |_| Some("pcm-v1".into()), 65_536)
        .unwrap();
    let json = saved.to_json(65_536).unwrap();
    assert!(json.contains("\"mixer_runtime\""), "{json}");
    assert!(json.contains("\"ducks\""), "{json}");
    assert!(json.contains("\"active\":true"), "{json}");
    let base: serde_json::Value = serde_json::from_str(&json).unwrap();
    let limits = SceneAudioCheckpointLimits {
        sample_rate: 48_000,
        max_sources: 2,
        max_buses: 2,
        max_bytes: 65_536,
    };
    let restore = |value: &serde_json::Value| -> Result<SceneAudioRuntime, GameplayError> {
        let checkpoint = SceneAudioCheckpoint::from_json(&value.to_string(), 65_536)?;
        checkpoint.prepare(
            &scene,
            |id| match id.0.as_str() {
                "voice-source" => Some(voice_source),
                "music-source" => Some(music_source),
                _ => None,
            },
            |_| Some(clip.clone()),
            limits,
        )
    };
    let mut restored = restore(&base).expect("valid duck checkpoint restores");
    assert_eq!(restored.mixer_duck_names(), ["duck"]);
    assert_eq!(restored.mixer_duck_active("duck"), Some(true));
    assert_eq!(restored.mixer_duck_level("duck"), Some(0.25));
    assert_eq!(restored.mixer_duck_factor("duck"), Some(0.875));
    assert_eq!(restored.mixer_duck_source_group("duck"), Some("voice"));
    assert_eq!(restored.mixer_duck_target_group("duck"), Some("music"));
    assert_eq!(restored.mixer_duck_amount("duck"), Some(0.5));
    close(restored.mixer_group_gain("music"), 0.8 * 0.875);
    close(restored.mixer_group_chain_gain("music"), 0.8 * 0.875);
    close(restored.source_mixer_gain(music_source), 0.8 * 0.875);
    close(
        restored.source_effective_gain(music_source),
        0.5 * 0.8 * 0.875,
    );

    // Restored playback and envelope continuation are bit-identical to the
    // uninterrupted original across the rest of the attack and the release.
    let mut left = vec![[0.0; 2]; 32];
    let mut right = vec![[0.0; 2]; 32];
    original.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);
    for _ in 0..2 {
        sync_at(&mut original, &snapshot, &clip, 0.05);
        sync_at(&mut restored, &snapshot, &clip, 0.05);
    }
    assert_eq!(original.mixer_duck_level("duck"), Some(0.75));
    assert_eq!(restored.mixer_duck_level("duck"), Some(0.75));
    assert_eq!(restored.mixer_duck_factor("duck"), Some(0.625));
    assert_eq!(
        restored.source_mixer_gain(music_source),
        original.source_mixer_gain(music_source)
    );
    original.set_source_paused(voice_source, true).unwrap();
    restored.set_source_paused(voice_source, true).unwrap();
    sync_at(&mut original, &snapshot, &clip, 0.1);
    sync_at(&mut restored, &snapshot, &clip, 0.1);
    assert_eq!(restored.mixer_duck_active("duck"), Some(false));
    assert_eq!(original.mixer_duck_level("duck"), Some(0.5));
    assert_eq!(restored.mixer_duck_level("duck"), Some(0.5));
    assert_eq!(restored.mixer_duck_factor("duck"), Some(0.75));
    sync_at(&mut original, &snapshot, &clip, 0.2);
    sync_at(&mut restored, &snapshot, &clip, 0.2);
    assert_eq!(original.mixer_duck_level("duck"), Some(0.0));
    assert_eq!(restored.mixer_duck_level("duck"), Some(0.0));
    assert_eq!(restored.mixer_duck_factor("duck"), Some(1.0));
    assert_eq!(restored.source_mixer_gain(music_source), Some(0.8));
    original.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);

    // Forged duck wire state is rejected before a runtime is returned.
    let tamper = |value: &serde_json::Value| -> bool { restore(value).is_err() };
    let mut bad = base.clone();
    bad["mixer_runtime"]["ducks"][0]["level"] = serde_json::json!(1.25_f32.to_bits());
    assert!(tamper(&bad));
    let mut bad = base.clone();
    bad["mixer_runtime"]["ducks"][0]["level"] = serde_json::json!(f32::NAN.to_bits());
    assert!(tamper(&bad));
    let mut bad = base.clone();
    bad["mixer_runtime"]["ducks"][0]["amount"] = serde_json::json!(2.0_f32.to_bits());
    assert!(tamper(&bad));
    let mut bad = base.clone();
    bad["mixer_runtime"]["ducks"][0]["attack_seconds"] = serde_json::json!(5.5_f32.to_bits());
    assert!(tamper(&bad));
    let mut bad = base.clone();
    bad["mixer_runtime"]["ducks"][0]["release_seconds"] = serde_json::json!((-0.1_f32).to_bits());
    assert!(tamper(&bad));
    let mut bad = base.clone();
    bad["mixer_runtime"]["ducks"][0]["source_group"] = serde_json::json!("ghost");
    assert!(tamper(&bad));
    let mut bad = base.clone();
    bad["mixer_runtime"]["ducks"][0]["target_group"] = serde_json::json!("voice");
    assert!(tamper(&bad));
    let mut bad = base.clone();
    bad["mixer_runtime"]["ducks"][0]["name"] = serde_json::json!("");
    assert!(tamper(&bad));
    let mut bad = base.clone();
    bad["mixer_runtime"]["ducks"][0]["active"] = serde_json::json!("yes");
    assert!(tamper(&bad));
    let mut bad = base.clone();
    bad["mixer_runtime"]["ducks"][0]
        .as_object_mut()
        .unwrap()
        .remove("level");
    assert!(tamper(&bad));
    let mut bad = base.clone();
    bad["mixer_runtime"]["ducks"][0]["extra"] = serde_json::json!(1);
    assert!(tamper(&bad));
    let mut bad = base.clone();
    let duplicate = bad["mixer_runtime"]["ducks"][0].clone();
    bad["mixer_runtime"]["ducks"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    assert!(tamper(&bad));
    let mut bad = base.clone();
    let template = bad["mixer_runtime"]["ducks"][0].clone();
    let mut many = Vec::new();
    for index in 0..=64 {
        let mut entry = template.clone();
        entry["name"] = serde_json::json!(format!("d{index}"));
        many.push(entry);
    }
    bad["mixer_runtime"]["ducks"] = serde_json::json!(many);
    assert!(tamper(&bad));
    // A changed saved source gain no longer matches the ducked chain.
    let mut bad = base.clone();
    for source in bad["sources"].as_array_mut().unwrap() {
        if source["descriptor"]["mixer_group"] == "music" {
            source["mixer_gain"] = serde_json::json!(0.5_f32.to_bits());
        }
    }
    assert!(tamper(&bad));
    // The untouched wire still restores.
    assert!(restore(&base).is_ok());
}

#[test]
fn duck_free_checkpoint_wire_stays_legacy_exact() {
    fn plain_scene(with_disabled_duck: bool) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(5);
        let master = spawn(&mut scene);
        let music = spawn(&mut scene);
        let source_node = spawn(&mut scene);
        scene
            .insert_component(master, group("master", None, 0.5, Some(0)))
            .unwrap();
        scene
            .insert_component(music, group("music", None, 1.0, Some(1)))
            .unwrap();
        scene
            .insert_component(source_node, source(0.5, 0, Some("master")))
            .unwrap();
        if with_disabled_duck {
            let duck_node = spawn(&mut scene);
            let mut disabled = duck("disabled", "master", "music", 0.5, 0.1, 0.3);
            disabled.enabled = false;
            scene.insert_component(duck_node, disabled).unwrap();
        }
        (scene, source_node)
    }

    let clip = clip(64, 0.5);
    let identify = |node: NodeId, source_node: NodeId| {
        (node == source_node).then(|| ObjectId("source".into()))
    };
    let (scene, source_node) = plain_scene(false);
    let snapshot = extract_scene_audio(&scene, 1).unwrap();
    assert!(snapshot.mixer_ducks.is_empty());
    let mut plain = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    sync_at(&mut plain, &snapshot, &clip, 0.01);
    let plain_json = plain
        .checkpoint(
            |node| identify(node, source_node),
            |_| Some("pcm-v1".into()),
            65_536,
        )
        .unwrap()
        .to_json(65_536)
        .unwrap();
    assert!(!plain_json.contains("mixer_runtime"), "{plain_json}");
    assert!(!plain_json.contains("\"ducks\""), "{plain_json}");

    // A disabled duck is validated but ignored, so extraction and the legacy
    // checkpoint wire are byte-identical to the duck-free scene.
    let (disabled_scene, disabled_source) = plain_scene(true);
    let disabled_snapshot = extract_scene_audio(&disabled_scene, 1).unwrap();
    assert!(disabled_snapshot.mixer_ducks.is_empty());
    assert_eq!(
        snapshot.mixer_groups.len(),
        disabled_snapshot.mixer_groups.len()
    );
    assert_eq!(snapshot.sources.len(), disabled_snapshot.sources.len());
    let mut disabled = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    sync_at(&mut disabled, &disabled_snapshot, &clip, 0.01);
    let disabled_json = disabled
        .checkpoint(
            |node| identify(node, disabled_source),
            |_| Some("pcm-v1".into()),
            65_536,
        )
        .unwrap()
        .to_json(65_536)
        .unwrap();
    assert_eq!(plain_json, disabled_json);

    // A runtime override without ducks still emits no duck wire.
    assert!(disabled.set_mixer_group_gain("master", 0.5).unwrap());
    let override_json = disabled
        .checkpoint(
            |node| identify(node, disabled_source),
            |_| Some("pcm-v1".into()),
            65_536,
        )
        .unwrap()
        .to_json(65_536)
        .unwrap();
    assert!(
        override_json.contains("\"mixer_runtime\""),
        "{override_json}"
    );
    assert!(!override_json.contains("\"ducks\""), "{override_json}");
    assert!(!override_json.contains("\"level\""), "{override_json}");
}
