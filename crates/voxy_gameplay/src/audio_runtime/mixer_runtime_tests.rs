//! Runtime integration tests for the mixer model getters and the runtime
//! snapshot/group-gain override API: no-restart ramps, precedence against the
//! authored selector, checkpoint round-trips, legacy wires and tamper checks.
use super::*;
use crate::audio_scene::{
    AudioMixerGroupElement, AudioMixerSnapshotElement, AudioMixerSnapshotSelector,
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

fn close(left: f32, right: f32, tolerance: f32) -> bool {
    (left - right).abs() <= tolerance
}

fn select(scene: &mut SceneGraph, selector: NodeId, name: &str) {
    scene
        .component_mut::<AudioMixerSnapshotSelector>(selector)
        .unwrap()
        .unwrap()
        .snapshot = name.into();
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one model fixture checks every getter before and after both runtime overrides"
)]
fn mixer_model_getters_report_groups_snapshots_effective_gains_and_overrides() {
    let mut scene = SceneGraph::new(10);
    let source_node = spawn(&mut scene);
    let master = spawn(&mut scene);
    let music = spawn(&mut scene);
    let sfx = spawn(&mut scene);
    let quiet = spawn(&mut scene);
    let loud = spawn(&mut scene);
    let flat = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.8, 0, Some("sfx")))
        .unwrap();
    scene
        .insert_component(master, group("master", None, 0.8, Some(2)))
        .unwrap();
    scene
        .insert_component(music, group("music", Some("master"), 0.5, None))
        .unwrap();
    scene
        .insert_component(sfx, group("sfx", Some("music"), 0.5, None))
        .unwrap();
    scene
        .insert_component(quiet, snapshot("quiet", &[("master", 0.25)], None))
        .unwrap();
    scene
        .insert_component(loud, snapshot("loud", &[("sfx", 1.0)], Some(0.5)))
        .unwrap();
    scene
        .insert_component(flat, snapshot("flat", &[], Some(2.0)))
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "quiet".into(),
            },
        )
        .unwrap();
    let clip = clip(1024, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 4).unwrap();
    // Before the first sync there is no model: valid names are simply unknown.
    assert!(runtime.mixer_snapshot_names().is_empty());
    assert!(runtime.mixer_group_names().is_empty());
    assert_eq!(runtime.mixer_group_gain("master"), None);
    assert_eq!(runtime.mixer_snapshot_transition_seconds("quiet"), None);
    assert!(!runtime.set_mixer_snapshot("quiet", None).unwrap());
    assert!(!runtime.set_mixer_group_gain("master", 0.5).unwrap());

    let authored = extract_scene_audio(&scene, 1).unwrap();
    runtime
        .synchronize_published(&authored, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();

    assert_eq!(runtime.mixer_snapshot_names(), ["flat", "loud", "quiet"]);
    assert_eq!(runtime.mixer_group_names(), ["master", "music", "sfx"]);
    assert_eq!(runtime.mixer_group_gain("master"), Some(0.25));
    assert_eq!(runtime.mixer_group_gain("music"), Some(0.5));
    assert_eq!(runtime.mixer_group_gain("sfx"), Some(0.5));
    assert_eq!(runtime.mixer_group_authored_gain("master"), Some(0.8));
    assert_eq!(runtime.mixer_group_authored_gain("music"), Some(0.5));
    assert_eq!(runtime.mixer_group_authored_gain("sfx"), Some(0.5));
    assert_eq!(runtime.mixer_group_chain_gain("master"), Some(0.25));
    assert_eq!(runtime.mixer_group_chain_gain("music"), Some(0.125));
    assert_eq!(runtime.mixer_group_chain_gain("sfx"), Some(0.0625));
    assert_eq!(runtime.mixer_group_bus("master"), Some(2));
    assert_eq!(runtime.mixer_group_bus("sfx"), Some(2));
    assert_eq!(runtime.mixer_group_parent("music"), Some("master"));
    assert_eq!(runtime.mixer_group_parent("sfx"), Some("music"));
    assert_eq!(runtime.mixer_group_parent("master"), None);
    assert_eq!(runtime.mixer_group_depth("master"), Some((1, 2)));
    assert_eq!(runtime.mixer_group_depth("sfx"), Some((3, 2)));
    assert_eq!(runtime.mixer_group_gain("ghost"), None);
    assert_eq!(runtime.mixer_group_chain_gain("ghost"), None);
    assert_eq!(runtime.mixer_group_bus("ghost"), None);
    assert_eq!(
        runtime.mixer_snapshot_group_gains("quiet").unwrap()["master"],
        0.25
    );
    assert!(
        runtime
            .mixer_snapshot_group_gains("flat")
            .unwrap()
            .is_empty()
    );
    assert_eq!(runtime.mixer_snapshot_transition_seconds("loud"), Some(0.5));
    assert_eq!(runtime.mixer_snapshot_transition_seconds("flat"), Some(2.0));
    assert_eq!(
        runtime.mixer_snapshot_transition_seconds("quiet"),
        Some(0.0)
    );
    assert_eq!(runtime.mixer_snapshot_group_gains("ghost"), None);
    assert_eq!(runtime.active_mixer_snapshot(), Some("quiet"));
    assert_eq!(runtime.authored_mixer_snapshot(), Some("quiet"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), None);
    assert!(runtime.mixer_group_overrides().is_empty());
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.0625));
    assert_eq!(
        runtime.source_effective_gain(source_node),
        Some(0.8 * 0.0625)
    );

    // Selecting "loud" overrides only sfx absolutely and updates the getters.
    assert!(runtime.set_mixer_snapshot("loud", Some(0.0)).unwrap());
    assert_eq!(runtime.active_mixer_snapshot(), Some("loud"));
    assert_eq!(runtime.authored_mixer_snapshot(), Some("quiet"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), Some("loud"));
    assert_eq!(runtime.mixer_group_gain("master"), Some(0.8));
    assert_eq!(runtime.mixer_group_gain("music"), Some(0.5));
    assert_eq!(runtime.mixer_group_gain("sfx"), Some(1.0));
    assert_eq!(runtime.mixer_group_chain_gain("sfx"), Some(0.4));
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.4));
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.8 * 0.4));

    // Runtime group trims multiply on top of the selected snapshot override.
    assert!(runtime.set_mixer_group_gain("music", 0.5).unwrap());
    assert_eq!(runtime.mixer_group_gain("music"), Some(0.25));
    assert_eq!(runtime.mixer_group_chain_gain("music"), Some(0.2));
    assert_eq!(runtime.mixer_group_chain_gain("sfx"), Some(0.2));
    assert_eq!(runtime.mixer_group_override("music"), Some(0.5));
    assert_eq!(runtime.mixer_group_overrides(), [("music", 0.5)]);
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.2));
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.8 * 0.2));

    // reset returns to the authored selector and clears every override.
    assert!(runtime.reset_mixer_runtime_overrides().unwrap());
    assert_eq!(runtime.active_mixer_snapshot(), Some("quiet"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), None);
    assert!(runtime.mixer_group_overrides().is_empty());
    assert_eq!(runtime.mixer_group_gain("master"), Some(0.25));
    assert_eq!(runtime.mixer_group_gain("music"), Some(0.5));
    assert_eq!(runtime.mixer_group_gain("sfx"), Some(0.5));
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.0625));
    assert!(!runtime.reset_mixer_runtime_overrides().unwrap());
}

#[test]
fn set_mixer_snapshot_ramps_without_restart_and_ignores_repeats() {
    let mut scene = SceneGraph::new(8);
    let source_node = spawn(&mut scene);
    let music = spawn(&mut scene);
    let snapshot_a = spawn(&mut scene);
    let snapshot_b = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(source_node, source(1.0, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.5, Some(0)))
        .unwrap();
    scene
        .insert_component(snapshot_a, snapshot("a", &[], None))
        .unwrap();
    scene
        .insert_component(snapshot_b, snapshot("b", &[("music", 1.0)], Some(0.01)))
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "a".into(),
            },
        )
        .unwrap();
    let clip = clip(2048, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    let initial = extract_scene_audio(&scene, 1).unwrap();
    runtime
        .synchronize_published(&initial, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    let voice = runtime.source_voice_id(source_node).unwrap();
    let mut out = [[0.0; 2]; 1];
    runtime.render(&mut out);
    assert!(close(out[0][0], 0.5, 1e-6), "{}", out[0][0]);
    let before = runtime.source_time(source_node).unwrap();

    // The snapshot's default 0.01 s = 480 frames ramps 0.5 -> 1.0 linearly.
    assert!(runtime.set_mixer_snapshot("b", None).unwrap());
    assert_eq!(runtime.source_voice_id(source_node), Some(voice));
    let mut first = [[0.0; 2]; 1];
    runtime.render(&mut first);
    let expected_first = 0.5 + 0.5 / 480.0;
    assert!(
        (first[0][0] - expected_first).abs() < 2e-6,
        "{} != {expected_first}",
        first[0][0]
    );
    let after_first = runtime.source_time(source_node).unwrap();
    assert!(after_first > before);
    let mut mid = vec![[0.0; 2]; 239];
    runtime.render(&mut mid);
    assert!(close(mid[238][0], 0.75, 1e-4), "mid {}", mid[238][0]);

    // Repeating the already active snapshot (with an explicit immediate
    // duration) must not finish or restart the in-flight ramp.
    let time_before_repeat = runtime.source_time(source_node).unwrap();
    assert!(runtime.set_mixer_snapshot("b", Some(0.0)).unwrap());
    assert_eq!(runtime.source_voice_id(source_node), Some(voice));
    assert!(runtime.source_time(source_node).unwrap() >= time_before_repeat);
    let mut rest = vec![[0.0; 2]; 240];
    runtime.render(&mut rest);
    assert!(rest[238][0] < 1.0, "{}", rest[238][0]);
    assert!(close(rest[239][0], 1.0, 1e-9), "{}", rest[239][0]);

    // Explicit duration overrides the authored snapshot duration: 0.005 s =
    // 240 frames to return to "a".
    assert!(runtime.set_mixer_snapshot("a", Some(0.005)).unwrap());
    assert_eq!(runtime.source_voice_id(source_node), Some(voice));
    let mut down = [[0.0; 2]; 1];
    runtime.render(&mut down);
    let expected_down = 1.0 - 0.5 / 240.0;
    assert!(
        (down[0][0] - expected_down).abs() < 2e-6,
        "{} != {expected_down}",
        down[0][0]
    );
    let mut half = vec![[0.0; 2]; 119];
    runtime.render(&mut half);
    assert!(close(half[118][0], 0.75, 1e-4), "half {}", half[118][0]);
    // Repeating "a" mid-ramp ignores the authored 0 s transition and leaves the
    // remaining ramp alone.
    assert!(runtime.set_mixer_snapshot("a", None).unwrap());
    let mut done = vec![[0.0; 2]; 120];
    runtime.render(&mut done);
    assert!(done[118][0] > 0.5, "{}", done[118][0]);
    assert!(close(done[119][0], 0.5, 1e-9), "{}", done[119][0]);
    assert_eq!(runtime.source_voice_id(source_node), Some(voice));

    // An explicit immediate duration (0 s) switches without a ramp.
    assert!(runtime.set_mixer_snapshot("b", Some(0.0)).unwrap());
    let mut immediate = [[0.0; 2]; 1];
    runtime.render(&mut immediate);
    assert!(close(immediate[0][0], 1.0, 1e-9), "{}", immediate[0][0]);
    assert!(runtime.set_mixer_snapshot("a", Some(0.0)).unwrap());
    let mut immediate = [[0.0; 2]; 1];
    runtime.render(&mut immediate);
    assert!(close(immediate[0][0], 0.5, 1e-9), "{}", immediate[0][0]);
    assert_eq!(runtime.source_voice_id(source_node), Some(voice));
}

#[test]
fn set_mixer_snapshot_rejects_unknown_and_invalid_selectors_without_changes() {
    let mut scene = SceneGraph::new(5);
    let source_node = spawn(&mut scene);
    let music = spawn(&mut scene);
    let snapshot_a = spawn(&mut scene);
    let snapshot_b = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(source_node, source(1.0, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.5, Some(0)))
        .unwrap();
    scene
        .insert_component(snapshot_a, snapshot("a", &[], None))
        .unwrap();
    scene
        .insert_component(snapshot_b, snapshot("b", &[("music", 1.0)], None))
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "a".into(),
            },
        )
        .unwrap();
    let clip = clip(512, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    let snapshot = extract_scene_audio(&scene, 1).unwrap();
    runtime
        .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    let mut out = [[0.0; 2]; 1];
    runtime.render(&mut out);
    assert!(close(out[0][0], 0.5, 1e-6));
    let before_voice = runtime.source_voice_id(source_node);
    let before_time = runtime.source_time(source_node).unwrap();

    assert!(!runtime.set_mixer_snapshot("ghost", None).unwrap());
    assert!(!runtime.set_mixer_snapshot("ghost", Some(0.0)).unwrap());
    assert_eq!(runtime.active_mixer_snapshot(), Some("a"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), None);
    assert!(runtime.set_mixer_snapshot("", None).is_err());
    assert!(runtime.set_mixer_snapshot("bad\nname", None).is_err());
    assert!(runtime.set_mixer_snapshot(&"x".repeat(129), None).is_err());
    for seconds in [-0.01_f32, 5.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(runtime.set_mixer_snapshot("b", Some(seconds)).is_err());
        assert_eq!(runtime.active_mixer_snapshot(), Some("a"));
        assert_eq!(runtime.runtime_mixer_snapshot_override(), None);
    }
    // A rejected transition never changes the gain target: the next render is
    // still the unchanged authored 0.5.
    runtime.render(&mut out);
    assert!(close(out[0][0], 0.5, 1e-6), "{}", out[0][0]);
    assert_eq!(runtime.source_voice_id(source_node), before_voice);
    assert!(runtime.source_time(source_node).unwrap() > before_time);

    assert!(runtime.set_mixer_snapshot("b", Some(5.0)).unwrap());
    assert_eq!(runtime.active_mixer_snapshot(), Some("b"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), Some("b"));
}

#[test]
fn set_mixer_group_gain_immediately_retargets_and_composes_with_snapshot_gain_and_mute() {
    let mut scene = SceneGraph::new(8);
    let source_node = spawn(&mut scene);
    let master = spawn(&mut scene);
    let music = spawn(&mut scene);
    let sfx = spawn(&mut scene);
    let duck = spawn(&mut scene);
    let open = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.5, 0, Some("sfx")))
        .unwrap();
    scene
        .insert_component(master, group("master", None, 1.0, Some(0)))
        .unwrap();
    scene
        .insert_component(music, group("music", Some("master"), 0.5, None))
        .unwrap();
    scene
        .insert_component(sfx, group("sfx", Some("music"), 0.5, None))
        .unwrap();
    scene
        .insert_component(duck, snapshot("duck", &[("sfx", 0.5)], None))
        .unwrap();
    scene
        .insert_component(open, snapshot("open", &[("sfx", 1.0)], Some(0.0)))
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "duck".into(),
            },
        )
        .unwrap();
    let clip = clip(1024, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    runtime
        .synchronize_published(
            &extract_scene_audio(&scene, 1).unwrap(),
            |_| Ok(1),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    let voice = runtime.source_voice_id(source_node).unwrap();
    let mut out = vec![[0.0; 2]; 16];
    runtime.render(&mut out);
    assert!(close(out[15][0], 0.125, 1e-6), "{:?}", out[15]);

    // Immediate trim: music 0.5 * 0.5 = 0.25 -> chain 0.125 -> 0.5 gain = 0.0625.
    assert!(runtime.set_mixer_group_gain("music", 0.5).unwrap());
    assert_eq!(runtime.source_voice_id(source_node), Some(voice));
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.125));
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.0625));
    runtime.render(&mut out);
    assert!(close(out[15][0], 0.0625, 1e-6), "{:?}", out[15]);
    assert_eq!(runtime.mixer_group_gain("music"), Some(0.25));

    // Per-source gain scales the trimmed group chain.
    assert!(runtime.set_source_gain(source_node, 0.25).unwrap());
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.03125));
    runtime.render(&mut out);
    assert!(close(out[15][0], 0.03125, 1e-6), "{:?}", out[15]);

    // Mute still forces zero while the reported effective gain is preserved and
    // a runtime group change keeps the muted voice silent.
    assert!(runtime.set_source_mute(source_node, true).unwrap());
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.03125));
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.0; 2]));
    assert!(runtime.set_mixer_group_gain("music", 1.0).unwrap());
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.25));
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.0625));
    assert_eq!(runtime.mixer_group_override("music"), None);
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.0; 2]));

    // Unmute returns to the *current* (trimmed) chain: 0.25 * 0.25 = 0.0625.
    assert!(runtime.set_source_mute(source_node, false).unwrap());
    runtime.render(&mut out);
    assert!(close(out[15][0], 0.0625, 1e-6), "{:?}", out[15]);

    // Re-trim, then switch the snapshot: the new snapshot's absolute sfx gain
    // multiplies the persisted music trim (0.25) -> chain 0.25 -> source 0.25.
    assert!(runtime.set_mixer_group_gain("music", 0.5).unwrap());
    runtime.render(&mut out);
    assert!(close(out[15][0], 0.03125, 1e-6), "{:?}", out[15]);
    assert!(runtime.set_mixer_snapshot("open", None).unwrap());
    assert_eq!(runtime.mixer_group_gain("sfx"), Some(1.0));
    assert_eq!(runtime.mixer_group_gain("music"), Some(0.25));
    assert_eq!(runtime.mixer_group_chain_gain("sfx"), Some(0.25));
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.25));
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.0625));
    runtime.render(&mut out);
    assert!(close(out[15][0], 0.0625, 1e-6), "{:?}", out[15]);
    assert_eq!(runtime.mixer_group_override("music"), Some(0.5));

    // Snapshot back to duck: sfx 0.5 * music 0.25 -> chain 0.125 -> 0.03125.
    assert!(runtime.set_mixer_snapshot("duck", None).unwrap());
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.125));
    runtime.render(&mut out);
    assert!(close(out[15][0], 0.03125, 1e-6), "{:?}", out[15]);

    // Unknown and invalid inputs leave the current trim untouched.
    assert!(!runtime.set_mixer_group_gain("ghost", 0.5).unwrap());
    assert!(runtime.set_mixer_group_gain("", 0.5).is_err());
    assert!(runtime.set_mixer_group_gain("music", -0.1).is_err());
    assert!(runtime.set_mixer_group_gain("music", 1.1).is_err());
    assert!(runtime.set_mixer_group_gain("music", f32::NAN).is_err());
    assert_eq!(runtime.mixer_group_override("music"), Some(0.5));
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.125));
}

#[test]
fn set_mixer_group_gain_affects_every_source_in_the_group_chain() {
    let mut scene = SceneGraph::new(10);
    let source_sfx = spawn(&mut scene);
    let source_music = spawn(&mut scene);
    let source_other = spawn(&mut scene);
    let source_legacy = spawn(&mut scene);
    let master = spawn(&mut scene);
    let music = spawn(&mut scene);
    let sfx = spawn(&mut scene);
    let other = spawn(&mut scene);
    scene
        .insert_component(source_sfx, source(1.0, 0, Some("sfx")))
        .unwrap();
    scene
        .insert_component(source_music, source(1.0, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(source_other, source(1.0, 0, Some("other")))
        .unwrap();
    scene
        .insert_component(source_legacy, source(1.0, 0, None))
        .unwrap();
    scene
        .insert_component(master, group("master", None, 0.8, Some(0)))
        .unwrap();
    scene
        .insert_component(music, group("music", Some("master"), 0.5, None))
        .unwrap();
    scene
        .insert_component(sfx, group("sfx", Some("music"), 0.5, None))
        .unwrap();
    scene
        .insert_component(other, group("other", None, 0.5, Some(1)))
        .unwrap();
    let clip = clip(1024, 0.25);
    let mut runtime = SceneAudioRuntime::new(48_000, 4, 2).unwrap();
    runtime
        .synchronize_published(
            &extract_scene_audio(&scene, 4).unwrap(),
            |_| Ok(1),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    let voices = [
        runtime.source_voice_id(source_sfx).unwrap(),
        runtime.source_voice_id(source_music).unwrap(),
        runtime.source_voice_id(source_other).unwrap(),
        runtime.source_voice_id(source_legacy).unwrap(),
    ];
    assert_eq!(runtime.source_mixer_gain(source_sfx), Some(0.2));
    assert_eq!(runtime.source_mixer_gain(source_music), Some(0.4));
    assert_eq!(runtime.source_mixer_gain(source_other), Some(0.5));
    assert_eq!(runtime.source_mixer_gain(source_legacy), Some(1.0));

    // A master trim applies down the whole chain (sfx and music) but not to the
    // separate "other" root nor to the ungrouped legacy source.
    assert!(runtime.set_mixer_group_gain("master", 0.5).unwrap());
    assert_eq!(runtime.source_mixer_gain(source_sfx), Some(0.1));
    assert_eq!(runtime.source_mixer_gain(source_music), Some(0.2));
    assert_eq!(runtime.source_mixer_gain(source_other), Some(0.5));
    assert_eq!(runtime.source_mixer_gain(source_legacy), Some(1.0));
    // Only the sources in the affected chain were retargeted; all ids persist.
    for (owner, voice) in [
        (source_sfx, voices[0]),
        (source_music, voices[1]),
        (source_other, voices[2]),
        (source_legacy, voices[3]),
    ] {
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
    }
    let mut out = vec![[0.0; 2]; 16];
    runtime.render(&mut out);
    assert!(
        close(out[15][0], 0.25 * (0.1 + 0.2 + 0.5 + 1.0), 1e-5),
        "{:?}",
        out[15]
    );

    // A leaf trim reaches only its own subtree: sfx * 0.5, music untouched.
    assert!(runtime.set_mixer_group_gain("sfx", 0.5).unwrap());
    assert_eq!(runtime.source_mixer_gain(source_sfx), Some(0.05));
    assert_eq!(runtime.source_mixer_gain(source_music), Some(0.2));
    runtime.render(&mut out);
    assert!(
        close(out[15][0], 0.25 * (0.05 + 0.2 + 0.5 + 1.0), 1e-5),
        "{:?}",
        out[15]
    );
}

#[test]
fn ramp_and_fade_mixer_group_gain_use_bounded_linear_ramps_without_restart() {
    let mut scene = SceneGraph::new(4);
    let source_node = spawn(&mut scene);
    let music = spawn(&mut scene);
    scene
        .insert_component(source_node, source(1.0, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.5, Some(0)))
        .unwrap();
    let clip = clip(2048, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    runtime
        .synchronize_published(
            &extract_scene_audio(&scene, 1).unwrap(),
            |_| Ok(1),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    let voice = runtime.source_voice_id(source_node).unwrap();
    let mut out = [[0.0; 2]; 1];
    runtime.render(&mut out);
    assert!(close(out[0][0], 0.5, 1e-6));

    // Trim 0.25 with a 240-frame ramp: 0.5 -> 0.125.
    assert!(runtime.ramp_mixer_group_gain("music", 0.25, 240).unwrap());
    runtime.render(&mut out);
    let expected = 0.5 - 0.375 / 240.0;
    assert!(
        (out[0][0] - expected).abs() < 2e-6,
        "{} != {expected}",
        out[0][0]
    );
    assert_eq!(runtime.source_voice_id(source_node), Some(voice));
    let mut mid = vec![[0.0; 2]; 119];
    runtime.render(&mut mid);
    assert!(close(mid[118][0], 0.3125, 2e-4), "{}", mid[118][0]);
    // Repeating the same target mid-ramp leaves the ramp untouched.
    assert!(runtime.ramp_mixer_group_gain("music", 0.25, 240).unwrap());
    let mut rest = vec![[0.0; 2]; 120];
    runtime.render(&mut rest);
    assert!(close(rest[119][0], 0.125, 1e-9), "{}", rest[119][0]);

    // Fade back to identity (trim 1.0 -> 0.5 target) over 0.01 s = 480 frames.
    assert!(runtime.fade_mixer_group_gain("music", 1.0, 0.01).unwrap());
    assert_eq!(runtime.mixer_group_override("music"), None);
    runtime.render(&mut out);
    let expected = 0.125 + 0.375 / 480.0;
    assert!(
        (out[0][0] - expected).abs() < 2e-6,
        "{} != {expected}",
        out[0][0]
    );
    let mut rest = vec![[0.0; 2]; 479];
    runtime.render(&mut rest);
    assert!(close(rest[478][0], 0.5, 1e-9), "{}", rest[478][0]);
    assert_eq!(runtime.source_voice_id(source_node), Some(voice));

    assert!(!runtime.ramp_mixer_group_gain("ghost", 0.5, 10).unwrap());
    assert!(runtime.ramp_mixer_group_gain("music", 1.5, 10).is_err());
    assert!(runtime.fade_mixer_group_gain("music", 0.5, -0.01).is_err());
    assert!(
        runtime
            .fade_mixer_group_gain("music", 0.5, f32::NAN)
            .is_err()
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "walks the full authored-selector precedence matrix in one fixture"
)]
fn runtime_snapshot_override_persists_until_authored_selector_changes() {
    let mut scene = SceneGraph::new(10);
    let source_node = spawn(&mut scene);
    let music = spawn(&mut scene);
    let snapshot_a = spawn(&mut scene);
    let snapshot_b = spawn(&mut scene);
    let snapshot_c = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(source_node, source(1.0, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.5, Some(0)))
        .unwrap();
    scene
        .insert_component(snapshot_a, snapshot("a", &[], None))
        .unwrap();
    scene
        .insert_component(snapshot_b, snapshot("b", &[("music", 1.0)], Some(0.0)))
        .unwrap();
    scene
        .insert_component(snapshot_c, snapshot("c", &[("music", 0.25)], Some(0.01)))
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "a".into(),
            },
        )
        .unwrap();
    let clip = clip(4096, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    let initial = extract_scene_audio(&scene, 1).unwrap();
    runtime
        .synchronize_published(&initial, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    let voice = runtime.source_voice_id(source_node).unwrap();
    runtime.render(&mut [[0.0; 2]; 1]);
    assert!(close(runtime.mixer_group_gain("music").unwrap(), 0.5, 1e-6));

    // Runtime select "b" (authored selector stays "a").
    assert!(runtime.set_mixer_snapshot("b", None).unwrap());
    assert_eq!(runtime.active_mixer_snapshot(), Some("b"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), Some("b"));
    assert_eq!(runtime.mixer_group_gain("music"), Some(1.0));
    let after_select = runtime.source_time(source_node).unwrap();
    runtime.render(&mut [[0.0; 2]; 8]);

    // A sync with the same authored selector keeps the runtime override, does
    // not restart the (already settled) target and keeps the voice/cursor.
    runtime
        .synchronize_published(
            &initial,
            |_| Ok(1),
            |_| panic!("precedence sync must keep clip"),
        )
        .unwrap();
    assert_eq!(runtime.active_mixer_snapshot(), Some("b"));
    assert_eq!(runtime.authored_mixer_snapshot(), Some("a"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), Some("b"));
    assert_eq!(runtime.mixer_group_gain("music"), Some(1.0));
    assert_eq!(runtime.source_voice_id(source_node), Some(voice));
    assert!(runtime.source_time(source_node).unwrap() > after_select);
    let mut out = [[0.0; 2]; 1];
    runtime.render(&mut out);
    assert!(close(out[0][0], 1.0, 1e-9), "{}", out[0][0]);

    // Group trims persist across the authored selector change too.
    assert!(runtime.set_mixer_group_gain("music", 0.5).unwrap());
    runtime.render(&mut [[0.0; 2]; 8]);
    select(&mut scene, selector, "c");
    let switched = extract_scene_audio(&scene, 1).unwrap();
    runtime
        .synchronize_published(
            &switched,
            |_| Ok(1),
            |_| panic!("selector switch must keep clip"),
        )
        .unwrap();
    assert_eq!(runtime.active_mixer_snapshot(), Some("c"));
    assert_eq!(runtime.authored_mixer_snapshot(), Some("c"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), None);
    assert_eq!(runtime.mixer_group_override("music"), Some(0.5));
    assert_eq!(runtime.mixer_group_gain("music"), Some(0.125));
    assert_eq!(runtime.source_voice_id(source_node), Some(voice));
    // The authored c transition is 0.01 s = 480 frames from 1.0 to 0.125.
    runtime.render(&mut out);
    let expected = 0.5 - 0.375 / 480.0;
    assert!(
        (out[0][0] - expected).abs() < 2e-6,
        "{} != {expected}",
        out[0][0]
    );

    // Runtime "a" (authored is "c"), then a sync with the same authored "c"
    // keeps it; changing the authored selector to that same "a" clears it.
    assert!(runtime.set_mixer_snapshot("a", Some(0.0)).unwrap());
    assert_eq!(runtime.active_mixer_snapshot(), Some("a"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), Some("a"));
    runtime
        .synchronize_published(
            &switched,
            |_| Ok(1),
            |_| panic!("precedence sync must keep clip"),
        )
        .unwrap();
    assert_eq!(runtime.active_mixer_snapshot(), Some("a"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), Some("a"));
    select(&mut scene, selector, "a");
    let authored_a = extract_scene_audio(&scene, 1).unwrap();
    runtime
        .synchronize_published(
            &authored_a,
            |_| Ok(1),
            |_| panic!("selector switch must keep clip"),
        )
        .unwrap();
    assert_eq!(runtime.active_mixer_snapshot(), Some("a"));
    assert_eq!(runtime.authored_mixer_snapshot(), Some("a"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), None);
    assert_eq!(runtime.mixer_group_gain("music"), Some(0.25));
}

#[test]
fn sync_drops_a_runtime_snapshot_override_whose_snapshot_left_the_model() {
    let mut scene = SceneGraph::new(8);
    let source_node = spawn(&mut scene);
    let music = spawn(&mut scene);
    let snapshot_a = spawn(&mut scene);
    let snapshot_b = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(source_node, source(1.0, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.5, Some(0)))
        .unwrap();
    scene
        .insert_component(snapshot_a, snapshot("a", &[], None))
        .unwrap();
    scene
        .insert_component(snapshot_b, snapshot("b", &[("music", 1.0)], None))
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "a".into(),
            },
        )
        .unwrap();
    let clip = clip(1024, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    let initial = extract_scene_audio(&scene, 1).unwrap();
    runtime
        .synchronize_published(&initial, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    assert!(runtime.set_mixer_snapshot("b", Some(0.0)).unwrap());
    assert_eq!(runtime.active_mixer_snapshot(), Some("b"));
    assert_eq!(runtime.source_mixer_gain(source_node), Some(1.0));

    // The authored selector still says "a"; only snapshot "b" disappears from
    // the active set. The next sync drops the override and falls back to "a".
    scene.set_active(snapshot_b, false).unwrap();
    let without_b = extract_scene_audio(&scene, 1).unwrap();
    runtime
        .synchronize_published(
            &without_b,
            |_| Ok(1),
            |_| panic!("snapshot removal must keep clip"),
        )
        .unwrap();
    assert_eq!(runtime.active_mixer_snapshot(), Some("a"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), None);
    assert_eq!(runtime.authored_mixer_snapshot(), Some("a"));
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.5));
    assert_eq!(runtime.mixer_snapshot_names(), ["a"]);
}

#[test]
fn selecting_the_authored_snapshot_canonicalizes_the_override_and_works_without_a_selector() {
    let mut scene = SceneGraph::new(6);
    let source_node = spawn(&mut scene);
    let music = spawn(&mut scene);
    let snapshot_a = spawn(&mut scene);
    let snapshot_b = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(source_node, source(1.0, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.5, Some(0)))
        .unwrap();
    scene
        .insert_component(snapshot_a, snapshot("a", &[], None))
        .unwrap();
    scene
        .insert_component(snapshot_b, snapshot("b", &[("music", 1.0)], None))
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "a".into(),
            },
        )
        .unwrap();
    let clip = clip(1024, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    runtime
        .synchronize_published(
            &extract_scene_audio(&scene, 1).unwrap(),
            |_| Ok(1),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    runtime.render(&mut [[0.0; 2]; 1]);

    assert!(runtime.set_mixer_snapshot("b", Some(0.0)).unwrap());
    assert_eq!(runtime.runtime_mixer_snapshot_override(), Some("b"));
    runtime.render(&mut [[0.0; 2]; 1]);
    // Selecting the authored snapshot is canonicalized to "no override".
    assert!(runtime.set_mixer_snapshot("a", Some(0.0)).unwrap());
    assert_eq!(runtime.active_mixer_snapshot(), Some("a"));
    assert_eq!(runtime.runtime_mixer_snapshot_override(), None);
    let mut out = [[0.0; 2]; 1];
    runtime.render(&mut out);
    assert!(close(out[0][0], 0.5, 1e-9), "{}", out[0][0]);
    // Calling the already authored snapshot again is a no-op.
    assert!(runtime.set_mixer_snapshot("a", Some(0.0)).unwrap());
    assert_eq!(runtime.runtime_mixer_snapshot_override(), None);

    // Removing the authored selector: a group trim survives, the active
    // snapshot falls back to authored group gains, and a runtime snapshot can
    // still be selected (there is no authored selector to canonicalize against).
    assert!(runtime.set_mixer_snapshot("b", Some(0.0)).unwrap());
    assert!(runtime.set_mixer_group_gain("music", 0.5).unwrap());
    runtime.render(&mut [[0.0; 2]; 1]);
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.5));
    scene.set_active(selector, false).unwrap();
    let unselected = extract_scene_audio(&scene, 1).unwrap();
    assert!(runtime.source_has_voice(source_node));
    assert!(runtime.deferred_sources().is_empty());
    assert!(runtime.source_time(source_node).is_some());
    assert_eq!(runtime.source_wants_play(source_node), Some(true));
    assert_eq!(runtime.source_muted(source_node), Some(false));
    assert_eq!(unselected.sources[0].owner, source_node);
    assert_eq!(
        runtime.sources[&source_node].descriptor,
        unselected.sources[0].descriptor
    );
    runtime
        .synchronize_published(&unselected, |_| Ok(1), |_| panic!("sync must keep clip"))
        .unwrap();
    assert_eq!(runtime.active_mixer_snapshot(), None);
    assert_eq!(runtime.authored_mixer_snapshot(), None);
    assert_eq!(runtime.runtime_mixer_snapshot_override(), None);
    assert_eq!(runtime.mixer_group_override("music"), Some(0.5));
    assert_eq!(runtime.mixer_group_gain("music"), Some(0.25));
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.25));
    assert!(runtime.set_mixer_snapshot("b", None).unwrap());
    assert_eq!(runtime.active_mixer_snapshot(), Some("b"));
    assert_eq!(runtime.authored_mixer_snapshot(), None);
    assert_eq!(runtime.runtime_mixer_snapshot_override(), Some("b"));
    assert_eq!(runtime.mixer_group_gain("music"), Some(0.5));
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.5));
    assert!(runtime.reset_mixer_runtime_overrides().unwrap());
    assert_eq!(runtime.active_mixer_snapshot(), None);
    assert_eq!(runtime.runtime_mixer_snapshot_override(), None);
    assert_eq!(runtime.mixer_group_gain("music"), Some(0.5));
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.5));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers mid-ramp checkpoint, restored continuation, sync and authored selector precedence"
)]
fn runtime_mixer_overrides_roundtrip_mid_ramp_and_continue_bit_identically() {
    let mut scene = SceneGraph::new(7);
    let source_node = spawn(&mut scene);
    let music = spawn(&mut scene);
    let snapshot_a = spawn(&mut scene);
    let snapshot_b = spawn(&mut scene);
    let snapshot_c = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.8, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.5, Some(1)))
        .unwrap();
    scene
        .insert_component(snapshot_a, snapshot("a", &[], None))
        .unwrap();
    scene
        .insert_component(snapshot_b, snapshot("b", &[("music", 1.0)], Some(0.02)))
        .unwrap();
    scene
        .insert_component(snapshot_c, snapshot("c", &[("music", 0.25)], Some(0.01)))
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "a".into(),
            },
        )
        .unwrap();
    let clip = clip(4096, 0.75);
    let mut original = SceneAudioRuntime::new(48_000, 1, 2).unwrap();
    let initial = extract_scene_audio(&scene, 1).unwrap();
    original
        .synchronize_published(&initial, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    original.render(&mut [[0.0; 2]; 1]);
    assert!(original.set_mixer_group_gain("music", 0.5).unwrap());
    original.render(&mut [[0.0; 2]; 1]);
    // Snapshot b ramps 0.2 -> 0.4 over 0.02 s = 960 frames.
    assert!(original.set_mixer_snapshot("b", None).unwrap());
    original.render(&mut vec![[0.0; 2]; 100]);
    assert_eq!(original.source_effective_gain(source_node), Some(0.4));
    assert_eq!(original.source_mixer_gain(source_node), Some(0.5));
    assert_eq!(original.mixer_group_gain("music"), Some(0.5));
    assert_eq!(original.authored_mixer_snapshot(), Some("a"));
    assert_eq!(original.runtime_mixer_snapshot_override(), Some("b"));

    let identify = |node| (node == source_node).then(|| ObjectId("source".into()));
    let saved = original
        .checkpoint(identify, |_| Some("pcm-v1".into()), 65_536)
        .unwrap();
    let json = saved.to_json(65_536).unwrap();
    assert!(json.contains("\"mixer_runtime\""), "{json}");
    assert!(json.contains("\"snapshot_override\":\"b\""), "{json}");
    assert!(json.contains("\"group_overrides\""), "{json}");
    assert!(json.contains("\"authored_snapshot\":\"a\""), "{json}");
    assert!(json.contains("\"mixer_snapshot\":\"b\""), "{json}");

    let reloaded = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
    let limits = SceneAudioCheckpointLimits {
        sample_rate: 48_000,
        max_sources: 1,
        max_buses: 2,
        max_bytes: 65_536,
    };
    let restore_clip = clip.clone();
    let mut restored = reloaded
        .prepare(
            &scene,
            |id| (id.0 == "source").then_some(source_node),
            |_| Some(restore_clip.clone()),
            limits,
        )
        .unwrap();
    assert!(restored.source_has_voice(source_node));
    assert_eq!(restored.active_mixer_snapshot(), Some("b"));
    assert_eq!(restored.authored_mixer_snapshot(), Some("a"));
    assert_eq!(restored.runtime_mixer_snapshot_override(), Some("b"));
    assert_eq!(restored.mixer_group_override("music"), Some(0.5));
    assert_eq!(restored.mixer_group_gain("music"), Some(0.5));
    assert_eq!(restored.mixer_group_gain("music"), Some(0.5));
    assert_eq!(restored.mixer_group_authored_gain("music"), Some(0.5));
    assert_eq!(restored.mixer_group_chain_gain("music"), Some(0.5));
    assert_eq!(restored.mixer_group_bus("music"), Some(1));
    assert_eq!(restored.mixer_group_names(), ["music"]);
    assert_eq!(restored.mixer_snapshot_names(), ["a", "b", "c"]);
    assert_eq!(restored.mixer_snapshot_transition_seconds("b"), Some(0.02));
    assert_eq!(restored.source_mixer_gain(source_node), Some(0.5));
    assert_eq!(restored.source_effective_gain(source_node), Some(0.4));

    // Mid-ramp continuation is bit-identical, including the post-restore sync
    // with the unchanged authored selector (override kept, ramp not reset).
    for _ in 0..4 {
        let mut left = vec![[0.0; 2]; 100];
        let mut right = vec![[0.0; 2]; 100];
        original.render(&mut left);
        restored.render(&mut right);
        assert_eq!(left, right);
    }
    original
        .synchronize_published(
            &initial,
            |_| Ok(1),
            |_| panic!("post-restore sync must keep clip"),
        )
        .unwrap();
    restored
        .synchronize_published(
            &initial,
            |_| Ok(1),
            |_| panic!("post-restore sync must keep clip"),
        )
        .unwrap();
    assert_eq!(restored.active_mixer_snapshot(), Some("b"));
    assert_eq!(restored.runtime_mixer_snapshot_override(), Some("b"));
    assert_eq!(restored.mixer_group_override("music"), Some(0.5));
    for _ in 0..4 {
        let mut left = vec![[0.0; 2]; 100];
        let mut right = vec![[0.0; 2]; 100];
        original.render(&mut left);
        restored.render(&mut right);
        assert_eq!(left, right);
    }
    let mut left = vec![[0.0; 2]; 40];
    let mut right = vec![[0.0; 2]; 40];
    original.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);
    assert!(
        left[39][0] > 0.2 * 0.75 && left[39][0] < 0.3,
        "{}",
        left[39][0]
    );
    let mut left = vec![[0.0; 2]; 20];
    let mut right = vec![[0.0; 2]; 20];
    original.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);
    assert!(close(left[19][0], 0.3, 1e-5), "{}", left[19][0]);

    // Both continue identically after an authored selector change: the runtime
    // override is dropped and the group trim persists into snapshot c.
    select(&mut scene, selector, "c");
    let switched = extract_scene_audio(&scene, 1).unwrap();
    original
        .synchronize_published(
            &switched,
            |_| Ok(1),
            |_| panic!("selector switch must keep clip"),
        )
        .unwrap();
    restored
        .synchronize_published(
            &switched,
            |_| Ok(1),
            |_| panic!("selector switch must keep clip"),
        )
        .unwrap();
    assert_eq!(restored.active_mixer_snapshot(), Some("c"));
    assert_eq!(restored.authored_mixer_snapshot(), Some("c"));
    assert_eq!(restored.runtime_mixer_snapshot_override(), None);
    assert_eq!(restored.mixer_group_override("music"), Some(0.5));
    assert_eq!(restored.mixer_group_gain("music"), Some(0.125));
    for _ in 0..5 {
        let mut left = vec![[0.0; 2]; 100];
        let mut right = vec![[0.0; 2]; 100];
        original.render(&mut left);
        restored.render(&mut right);
        assert_eq!(left, right);
    }
    let mut left = vec![[0.0; 2]; 40];
    let mut right = vec![[0.0; 2]; 40];
    original.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);

    // The restored model supports runtime calls before any further sync.
    assert!(restored.set_mixer_snapshot("b", Some(0.0)).unwrap());
    assert_eq!(restored.active_mixer_snapshot(), Some("b"));
    assert_eq!(restored.runtime_mixer_snapshot_override(), Some("b"));
    assert_eq!(restored.mixer_group_gain("music"), Some(0.5));
}

#[test]
fn group_override_only_checkpoint_roundtrips_and_keeps_overrides_across_sync() {
    let mut scene = SceneGraph::new(5);
    let source_node = spawn(&mut scene);
    let music = spawn(&mut scene);
    let snapshot_node = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.5, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.5, Some(0)))
        .unwrap();
    scene
        .insert_component(snapshot_node, snapshot("duck", &[("music", 0.25)], None))
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "duck".into(),
            },
        )
        .unwrap();
    let clip = clip(512, 1.0);
    let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    let snapshot = extract_scene_audio(&scene, 1).unwrap();
    original
        .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    assert!(original.set_mixer_group_gain("music", 0.5).unwrap());
    assert_eq!(original.source_mixer_gain(source_node), Some(0.125));
    assert_eq!(original.source_effective_gain(source_node), Some(0.0625));
    assert_eq!(original.runtime_mixer_snapshot_override(), None);

    let identify = |node| (node == source_node).then(|| ObjectId("source".into()));
    let saved = original
        .checkpoint(identify, |_| Some("pcm-v1".into()), 65_536)
        .unwrap();
    let json = saved.to_json(65_536).unwrap();
    assert!(json.contains("\"mixer_runtime\""), "{json}");
    assert!(!json.contains("\"snapshot_override\""), "{json}");
    assert!(json.contains("\"authored_snapshot\":\"duck\""), "{json}");
    let reloaded = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
    let restore_clip = clip.clone();
    let mut restored = reloaded
        .prepare(
            &scene,
            |id| (id.0 == "source").then_some(source_node),
            |_| Some(restore_clip.clone()),
            SceneAudioCheckpointLimits {
                sample_rate: 48_000,
                max_sources: 1,
                max_buses: 1,
                max_bytes: 65_536,
            },
        )
        .unwrap();
    assert_eq!(restored.authored_mixer_snapshot(), Some("duck"));
    assert_eq!(restored.runtime_mixer_snapshot_override(), None);
    assert_eq!(restored.mixer_group_override("music"), Some(0.5));
    assert_eq!(restored.mixer_group_gain("music"), Some(0.125));
    assert_eq!(restored.source_mixer_gain(source_node), Some(0.125));
    let mut left = vec![[0.0; 2]; 32];
    let mut right = vec![[0.0; 2]; 32];
    original.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);
    original
        .synchronize_published(&snapshot, |_| Ok(1), |_| panic!("sync must keep clip"))
        .unwrap();
    restored
        .synchronize_published(&snapshot, |_| Ok(1), |_| panic!("sync must keep clip"))
        .unwrap();
    assert_eq!(restored.mixer_group_override("music"), Some(0.5));
    assert_eq!(restored.source_mixer_gain(source_node), Some(0.125));
    original.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one override checkpoint is mutated field by field to cover every tamper gate"
)]
fn checkpoint_with_runtime_overrides_rejects_tampered_model_overrides_and_gains() {
    let mut scene = SceneGraph::new(9);
    let source_node = spawn(&mut scene);
    let master = spawn(&mut scene);
    let music = spawn(&mut scene);
    let sfx = spawn(&mut scene);
    let snapshot_a = spawn(&mut scene);
    let snapshot_b = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.8, 0, Some("sfx")))
        .unwrap();
    scene
        .insert_component(master, group("master", None, 0.8, Some(0)))
        .unwrap();
    scene
        .insert_component(music, group("music", Some("master"), 0.5, None))
        .unwrap();
    scene
        .insert_component(sfx, group("sfx", Some("music"), 0.5, None))
        .unwrap();
    scene
        .insert_component(snapshot_a, snapshot("a", &[], None))
        .unwrap();
    scene
        .insert_component(snapshot_b, snapshot("b", &[("sfx", 1.0)], Some(0.01)))
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "a".into(),
            },
        )
        .unwrap();
    let clip = clip(1024, 1.0);
    let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    original
        .synchronize_published(
            &extract_scene_audio(&scene, 1).unwrap(),
            |_| Ok(1),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    assert!(original.set_mixer_snapshot("b", None).unwrap());
    assert!(original.set_mixer_group_gain("music", 0.5).unwrap());
    original.render(&mut vec![[0.0; 2]; 48]);
    let json = original
        .checkpoint(
            |node| (node == source_node).then(|| ObjectId("source".into())),
            |_| Some("pcm-v1".into()),
            65_536,
        )
        .unwrap()
        .to_json(65_536)
        .unwrap();
    let base: serde_json::Value = serde_json::from_str(&json).unwrap();
    let limits = SceneAudioCheckpointLimits {
        sample_rate: 48_000,
        max_sources: 1,
        max_buses: 1,
        max_bytes: 65_536,
    };
    let try_restore = |value: &serde_json::Value| -> Result<SceneAudioRuntime, GameplayError> {
        let checkpoint = SceneAudioCheckpoint::from_json(&value.to_string(), 65_536)?;
        let clip = clip.clone();
        checkpoint.prepare(
            &scene,
            |id| (id.0 == "source").then_some(source_node),
            |_| Some(clip.clone()),
            limits,
        )
    };
    assert!(try_restore(&base).is_ok());
    assert_eq!(base["mixer_runtime"]["groups"].as_array().unwrap().len(), 3);
    assert_eq!(
        base["mixer_runtime"]["snapshots"].as_array().unwrap().len(),
        2
    );

    let mut unknown_override = base.clone();
    unknown_override["mixer_runtime"]["snapshot_override"] = serde_json::json!("ghost");
    assert!(try_restore(&unknown_override).is_err());

    let mut unknown_authored = base.clone();
    unknown_authored["mixer_runtime"]["authored_snapshot"] = serde_json::json!("ghost");
    assert!(try_restore(&unknown_authored).is_err());

    let mut empty_override = base.clone();
    empty_override["mixer_runtime"]["snapshot_override"] = serde_json::json!("");
    assert!(try_restore(&empty_override).is_err());

    // The override must agree with the legacy active-snapshot field.
    let mut mismatched_active = base.clone();
    mismatched_active["mixer_snapshot"] = serde_json::json!("a");
    assert!(try_restore(&mismatched_active).is_err());

    let mut unknown_group_override = base.clone();
    unknown_group_override["mixer_runtime"]["group_overrides"] = serde_json::json!({
        "ghost": 0.5_f32.to_bits()
    });
    assert!(try_restore(&unknown_group_override).is_err());

    let mut bad_trim_gain = base.clone();
    bad_trim_gain["mixer_runtime"]["group_overrides"]["music"] =
        serde_json::json!(1.5_f32.to_bits());
    assert!(try_restore(&bad_trim_gain).is_err());

    let mut ninf_trim = base.clone();
    ninf_trim["mixer_runtime"]["group_overrides"]["music"] =
        serde_json::json!(f32::NEG_INFINITY.to_bits());
    assert!(try_restore(&ninf_trim).is_err());

    // Group model: invalid gain, invalid depth/hierarchy, duplicate/missing name.
    let mut bad_group_gain = base.clone();
    bad_group_gain["mixer_runtime"]["groups"][0]["gain"] = serde_json::json!(1.5_f32.to_bits());
    assert!(try_restore(&bad_group_gain).is_err());

    let mut bad_depth = base.clone();
    bad_depth["mixer_runtime"]["groups"][1]["depth"] = serde_json::json!(3);
    assert!(try_restore(&bad_depth).is_err());

    let mut missing_parent = base.clone();
    missing_parent["mixer_runtime"]["groups"][1]["parent"] = serde_json::json!("ghost");
    assert!(try_restore(&missing_parent).is_err());

    let mut duplicate_group = base.clone();
    duplicate_group["mixer_runtime"]["groups"][2]["name"] = serde_json::json!("music");
    assert!(try_restore(&duplicate_group).is_err());

    let mut unknown_snapshot_gain_group = base.clone();
    unknown_snapshot_gain_group["mixer_runtime"]["snapshots"][1]["group_gains"] =
        serde_json::json!({"ghost": 1.0_f32.to_bits()});
    assert!(try_restore(&unknown_snapshot_gain_group).is_err());

    let mut bad_snapshot_gain = base.clone();
    bad_snapshot_gain["mixer_runtime"]["snapshots"][1]["group_gains"]["sfx"] =
        serde_json::json!(2.0_f32.to_bits());
    assert!(try_restore(&bad_snapshot_gain).is_err());

    let mut bad_transition = base.clone();
    bad_transition["mixer_runtime"]["snapshots"][1]["transition_seconds"] =
        serde_json::json!(6.0_f32.to_bits());
    assert!(try_restore(&bad_transition).is_err());

    let mut missing_snapshot = base.clone();
    missing_snapshot["mixer_runtime"]["snapshots"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert!(try_restore(&missing_snapshot).is_err());

    // Per-source chain product must match the rebuilt model (the trimmed chain
    // is 0.8 * 0.5 * 0.5 * 1.0 = 0.2, not the untrimmed 0.4).
    let mut bad_source_gain = base.clone();
    bad_source_gain["sources"][0]["mixer_gain"] = serde_json::json!(0.4_f32.to_bits());
    assert!(try_restore(&bad_source_gain).is_err());

    // Unknown group in a source descriptor is rejected once a model is present.
    let mut bad_source_group = base.clone();
    bad_source_group["sources"][0]["descriptor"]["mixer_group"] = serde_json::json!("ghost");
    assert!(try_restore(&bad_source_group).is_err());

    // Unknown wire keys and an empty model wire are rejected by serde/validation.
    let mut extra_key = base.clone();
    extra_key["mixer_runtime"]["extra"] = serde_json::json!(1);
    assert!(try_restore(&extra_key).is_err());
    let mut empty_model = base.clone();
    empty_model["mixer_runtime"]["groups"] = serde_json::json!([]);
    empty_model["mixer_runtime"]["snapshots"] = serde_json::json!([]);
    assert!(try_restore(&empty_model).is_err());

    // An override wire is required for the runtime override fields: stripping
    // it is still accepted as a legacy wire (no model => no consistency gate),
    // but keeping override fields without a model is not expressible.
    let mut legacy = base.clone();
    legacy.as_object_mut().unwrap().remove("mixer_runtime");
    assert!(try_restore(&legacy).is_ok());
}

#[test]
fn legacy_mixer_checkpoint_json_has_no_runtime_wire_and_roundtrips_unchanged() {
    let mut scene = SceneGraph::new(5);
    let source_node = spawn(&mut scene);
    let music = spawn(&mut scene);
    let snapshot_node = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.5, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.5, Some(1)))
        .unwrap();
    scene
        .insert_component(snapshot_node, snapshot("duck", &[("music", 0.25)], None))
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "duck".into(),
            },
        )
        .unwrap();
    let clip = clip(512, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 2).unwrap();
    runtime
        .synchronize_published(
            &extract_scene_audio(&scene, 1).unwrap(),
            |_| Ok(1),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    runtime.render(&mut [[0.0; 2]; 8]);
    let identify = |node| (node == source_node).then(|| ObjectId("source".into()));
    let saved = runtime
        .checkpoint(identify, |_| Some("pcm-v1".into()), 65_536)
        .unwrap();
    let json = saved.to_json(65_536).unwrap();
    assert!(
        !json.contains("mixer_runtime"),
        "override-free mixer JSON must stay legacy: {json}"
    );

    // A legacy wire (no runtime override block) restores with an empty runtime
    // model and an authored-only selection; re-checkpointing is byte-identical.
    let reloaded = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
    let restore_clip = clip.clone();
    let mut restored = reloaded
        .prepare(
            &scene,
            |id| (id.0 == "source").then_some(source_node),
            |_| Some(restore_clip.clone()),
            SceneAudioCheckpointLimits {
                sample_rate: 48_000,
                max_sources: 1,
                max_buses: 2,
                max_bytes: 65_536,
            },
        )
        .unwrap();
    assert_eq!(restored.active_mixer_snapshot(), Some("duck"));
    assert_eq!(restored.authored_mixer_snapshot(), None);
    assert_eq!(restored.runtime_mixer_snapshot_override(), None);
    assert!(restored.mixer_group_names().is_empty());
    assert!(restored.mixer_snapshot_names().is_empty());
    assert_eq!(restored.source_mixer_gain(source_node), Some(0.25));
    let reparsed = restored
        .checkpoint(identify, |_| Some("pcm-v1".into()), 65_536)
        .unwrap()
        .to_json(65_536)
        .unwrap();
    assert_eq!(reparsed, json);

    // The next sync re-populates the model and keeps the authored snapshot.
    let snapshot = extract_scene_audio(&scene, 1).unwrap();
    restored
        .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    assert_eq!(restored.authored_mixer_snapshot(), Some("duck"));
    assert_eq!(restored.mixer_group_names(), ["music"]);
    assert_eq!(restored.mixer_snapshot_names(), ["duck"]);
    assert_eq!(restored.source_mixer_gain(source_node), Some(0.25));
}

#[test]
fn mixer_only_snapshot_without_groups_roundtrips_runtime_override() {
    let mut scene = SceneGraph::new(5);
    let source_node = spawn(&mut scene);
    let snapshot_a = spawn(&mut scene);
    let snapshot_b = spawn(&mut scene);
    let selector = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.5, 0, None))
        .unwrap();
    scene
        .insert_component(snapshot_a, snapshot("a", &[], None))
        .unwrap();
    scene
        .insert_component(snapshot_b, snapshot("b", &[], Some(0.0)))
        .unwrap();
    scene
        .insert_component(
            selector,
            AudioMixerSnapshotSelector {
                snapshot: "a".into(),
            },
        )
        .unwrap();
    let clip = clip(256, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    runtime
        .synchronize_published(
            &extract_scene_audio(&scene, 1).unwrap(),
            |_| Ok(1),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    assert!(runtime.set_mixer_snapshot("b", None).unwrap());
    assert_eq!(runtime.active_mixer_snapshot(), Some("b"));
    assert!(runtime.mixer_group_names().is_empty());
    let json = runtime
        .checkpoint(
            |node| (node == source_node).then(|| ObjectId("source".into())),
            |_| Some("pcm-v1".into()),
            65_536,
        )
        .unwrap()
        .to_json(65_536)
        .unwrap();
    assert!(json.contains("\"mixer_runtime\""), "{json}");
    let reloaded = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
    let restore_clip = clip.clone();
    let restored = reloaded
        .prepare(
            &scene,
            |id| (id.0 == "source").then_some(source_node),
            |_| Some(restore_clip.clone()),
            SceneAudioCheckpointLimits {
                sample_rate: 48_000,
                max_sources: 1,
                max_buses: 1,
                max_bytes: 65_536,
            },
        )
        .unwrap();
    assert_eq!(restored.active_mixer_snapshot(), Some("b"));
    assert_eq!(restored.authored_mixer_snapshot(), Some("a"));
    assert_eq!(restored.runtime_mixer_snapshot_override(), Some("b"));
    assert_eq!(restored.mixer_snapshot_names(), ["a", "b"]);
    assert!(restored.mixer_group_names().is_empty());
}
