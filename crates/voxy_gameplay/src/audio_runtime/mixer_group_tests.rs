//! Runtime integration tests for Unity-style mixer groups and snapshots:
//! effective gain/bus application, no-restart routing changes, selector
//! switches, bounded snapshot transitions and checkpoint round-trips.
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

#[test]
fn mixer_group_gain_and_bus_apply_and_reroute_without_restart() {
    let mut scene = SceneGraph::new(5);
    let source_node = spawn(&mut scene);
    let root = spawn(&mut scene);
    let child = spawn(&mut scene);
    scene
        .insert_component(source_node, source(1.0, 0, Some("sfx")))
        .unwrap();
    scene
        .insert_component(root, group("master", None, 0.5, Some(1)))
        .unwrap();
    scene
        .insert_component(child, group("sfx", Some("master"), 0.5, None))
        .unwrap();
    let clip = clip(1024, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 2).unwrap();
    let snapshot = extract_scene_audio(&scene, 1).unwrap();
    assert_eq!(snapshot.sources[0].mixer_gain, 0.25);
    assert_eq!(snapshot.sources[0].output_bus, 1);
    runtime
        .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    assert_eq!(runtime.source_bus(source_node), Some(1));
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.25));
    assert_eq!(runtime.source_mixer_gain(source_node), Some(0.25));
    assert_eq!(runtime.source_mixer_group(source_node), Some("sfx"));
    assert_eq!(runtime.source_gain(source_node), Some(1.0));
    let mut output = vec![[0.0; 2]; 32];
    runtime.render(&mut output);
    assert!((output[31][0] - 0.25).abs() < 1e-6, "{:?}", output[31]);
    let after_first = runtime.source_time(source_node).unwrap();
    assert!(after_first > 0.0);

    // Authored root gain change: no restart, same cursor, new effective gain.
    scene
        .component_mut::<AudioMixerGroupElement>(root)
        .unwrap()
        .unwrap()
        .gain = 1.0;
    let raised = extract_scene_audio(&scene, 1).unwrap();
    assert_eq!(raised.sources[0].mixer_gain, 0.5);
    runtime
        .synchronize_published(&raised, |_| Ok(1), |_| panic!("gain change must keep clip"))
        .unwrap();
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.5));
    let after_sync = runtime.source_time(source_node).unwrap();
    assert!(after_sync >= after_first);
    runtime.render(&mut output);
    assert!((output[31][0] - 0.5).abs() < 1e-6);

    // Root bus change: no restart, voice routed to the new root bus.
    scene
        .component_mut::<AudioMixerGroupElement>(root)
        .unwrap()
        .unwrap()
        .bus = Some(0);
    let rerouted = extract_scene_audio(&scene, 1).unwrap();
    assert_eq!(rerouted.sources[0].output_bus, 0);
    runtime
        .synchronize_published(
            &rerouted,
            |_| Ok(1),
            |_| panic!("bus change must keep clip"),
        )
        .unwrap();
    assert_eq!(runtime.source_bus(source_node), Some(0));
    let after_bus = runtime.source_time(source_node).unwrap();
    assert!(
        after_bus >= after_sync + 32.0 / 48_000.0 - 1e-5,
        "{after_bus} {after_sync}"
    );
    runtime.render(&mut output);
    assert!((output[31][0] - 0.5).abs() < 1e-6);
}

#[test]
fn mixer_snapshot_overrides_and_selector_switch_change_gain_without_restart() {
    let mut scene = SceneGraph::new(7);
    let source_node = spawn(&mut scene);
    let master = spawn(&mut scene);
    let sfx = spawn(&mut scene);
    let quiet_snapshot = spawn(&mut scene);
    let loud_snapshot = spawn(&mut scene);
    let selector_node = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.5, 0, Some("sfx")))
        .unwrap();
    scene
        .insert_component(master, group("master", None, 0.8, Some(0)))
        .unwrap();
    scene
        .insert_component(sfx, group("sfx", Some("master"), 0.5, None))
        .unwrap();
    scene
        .insert_component(quiet_snapshot, snapshot("quiet", &[("master", 0.25)], None))
        .unwrap();
    scene
        .insert_component(loud_snapshot, snapshot("loud", &[("sfx", 1.0)], Some(0.0)))
        .unwrap();
    scene
        .insert_component(
            selector_node,
            AudioMixerSnapshotSelector {
                snapshot: "quiet".into(),
            },
        )
        .unwrap();
    let clip = clip(1024, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    let quiet = extract_scene_audio(&scene, 1).unwrap();
    assert_eq!(quiet.sources[0].mixer_gain, 0.125);
    assert_eq!(runtime.active_mixer_snapshot(), None);
    runtime
        .synchronize_published(&quiet, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    assert_eq!(runtime.active_mixer_snapshot(), Some("quiet"));
    assert_eq!(
        runtime.source_effective_gain(source_node),
        Some(0.5 * 0.125)
    );
    let mut output = vec![[0.0; 2]; 16];
    runtime.render(&mut output);
    assert!((output[15][0] - 0.0625).abs() < 1e-6, "{:?}", output[15]);
    let after_quiet = runtime.source_time(source_node).unwrap();

    // Switching the selector overrides a different group absolutely and keeps
    // the voice cursor; transition_seconds = 0 applies immediately.
    scene
        .component_mut::<AudioMixerSnapshotSelector>(selector_node)
        .unwrap()
        .unwrap()
        .snapshot = "loud".into();
    let loud = extract_scene_audio(&scene, 1).unwrap();
    assert_eq!(loud.sources[0].mixer_gain, 0.8);
    assert_eq!(
        loud.mixer_selection
            .as_ref()
            .map(|selection| selection.transition_seconds),
        Some(0.0)
    );
    runtime
        .synchronize_published(
            &loud,
            |_| Ok(1),
            |_| panic!("selector switch must keep clip"),
        )
        .unwrap();
    assert_eq!(runtime.active_mixer_snapshot(), Some("loud"));
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.5 * 0.8));
    let after_loud = runtime.source_time(source_node).unwrap();
    assert!(after_loud >= after_quiet);
    runtime.render(&mut output);
    assert!((output[15][0] - 0.4).abs() < 1e-6, "{:?}", output[15]);

    // Deactivating the selector restores the authored group chain.
    scene.set_active(selector_node, false).unwrap();
    let authored = extract_scene_audio(&scene, 1).unwrap();
    assert!(authored.mixer_selection.is_none());
    assert_eq!(authored.sources[0].mixer_gain, 0.4);
    runtime
        .synchronize_published(
            &authored,
            |_| Ok(1),
            |_| panic!("selector removal must keep clip"),
        )
        .unwrap();
    assert_eq!(runtime.active_mixer_snapshot(), None);
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.5 * 0.4));
    let after_none = runtime.source_time(source_node).unwrap();
    assert!(after_none >= after_loud + 16.0 / 48_000.0 - 1e-5);
    runtime.render(&mut output);
    assert!((output[15][0] - 0.2).abs() < 1e-6, "{:?}", output[15]);
}

#[test]
fn mixer_snapshot_transition_ramps_bounded_gain_and_repeat_sync_does_not_reset_it() {
    let mut scene = SceneGraph::new(6);
    let source_node = spawn(&mut scene);
    let music = spawn(&mut scene);
    let snapshot_a = spawn(&mut scene);
    let snapshot_b = spawn(&mut scene);
    let selector_node = spawn(&mut scene);
    scene
        .insert_component(source_node, source(1.0, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.5, Some(0)))
        .unwrap();
    scene
        .insert_component(snapshot_a, snapshot("a", &[], None))
        .unwrap();
    // 0.01 s = 480 frames at 48 kHz.
    scene
        .insert_component(snapshot_b, snapshot("b", &[("music", 1.0)], Some(0.01)))
        .unwrap();
    scene
        .insert_component(
            selector_node,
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
    let mut one = [[0.0; 2]; 1];
    runtime.render(&mut one);
    assert!((one[0][0] - 0.5).abs() < 1e-6, "{}", one[0][0]);
    let before_switch = runtime.source_time(source_node).unwrap();

    // Switching to snapshot b starts a linear 480-frame ramp from 0.5 to 1.0.
    scene
        .component_mut::<AudioMixerSnapshotSelector>(selector_node)
        .unwrap()
        .unwrap()
        .snapshot = "b".into();
    let switched = extract_scene_audio(&scene, 1).unwrap();
    assert_eq!(switched.sources[0].mixer_gain, 1.0);
    assert_eq!(
        switched
            .mixer_selection
            .as_ref()
            .map(|selection| selection.transition_seconds),
        Some(0.01)
    );
    runtime
        .synchronize_published(
            &switched,
            |_| Ok(1),
            |_| panic!("snapshot transition must keep clip"),
        )
        .unwrap();
    assert_eq!(runtime.active_mixer_snapshot(), Some("b"));
    let mut first = [[0.0; 2]; 1];
    runtime.render(&mut first);
    let expected_first = 0.5 + 0.5 / 480.0;
    assert!(
        (first[0][0] - expected_first).abs() < 2e-6,
        "{} != {expected_first}",
        first[0][0]
    );
    assert!(first[0][0] > 0.5 && first[0][0] < 1.0);
    let mut mid = vec![[0.0; 2]; 239];
    runtime.render(&mut mid);
    assert!(
        (mid[238][0] - 0.75).abs() < 1e-4,
        "mid-frame {}",
        mid[238][0]
    );
    // A repeated sync mid-transition with an unchanged target must not reset
    // the in-flight ramp.
    runtime
        .synchronize_published(
            &switched,
            |_| Ok(1),
            |_| panic!("mid-transition resync must keep clip"),
        )
        .unwrap();
    let mut rest = vec![[0.0; 2]; 240];
    runtime.render(&mut rest);
    assert!(rest[238][0] < 1.0);
    assert!((rest[239][0] - 1.0).abs() < 1e-9, "{}", rest[239][0]);
    let after_ramp = runtime.source_time(source_node).unwrap();
    assert!(after_ramp > before_switch, "{after_ramp} {before_switch}");
    // Settled sync is a no-op for gain and keeps the cursor.
    runtime
        .synchronize_published(
            &switched,
            |_| Ok(1),
            |_| panic!("settled sync must keep clip"),
        )
        .unwrap();
    let mut settled = [[0.0; 2]; 2];
    runtime.render(&mut settled);
    assert!((settled[1][0] - 1.0).abs() < 1e-9);
    assert!(runtime.source_time(source_node).unwrap() > after_ramp);
}

#[test]
fn runtime_rejects_forged_mixer_snapshot_metadata_and_keeps_the_last_good_mix() {
    let mut scene = SceneGraph::new(5);
    let source_node = spawn(&mut scene);
    let master = spawn(&mut scene);
    let snapshot_node = spawn(&mut scene);
    let selector_node = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.5, 0, Some("master")))
        .unwrap();
    scene
        .insert_component(master, group("master", None, 0.5, Some(0)))
        .unwrap();
    scene
        .insert_component(snapshot_node, snapshot("duck", &[("master", 0.25)], None))
        .unwrap();
    scene
        .insert_component(
            selector_node,
            AudioMixerSnapshotSelector {
                snapshot: "duck".into(),
            },
        )
        .unwrap();
    let clip = clip(256, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    let good = extract_scene_audio(&scene, 1).unwrap();
    runtime
        .synchronize_published(&good, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    let mut out = vec![[0.0; 2]; 8];
    runtime.render(&mut out);
    assert!((out[7][0] - 0.125).abs() < 1e-6, "{:?}", out[7]);

    // Forged per-source chain product.
    let mut forged = good.clone();
    forged.sources[0].mixer_gain = 0.5;
    assert!(runtime.synchronize(&forged, |_| Ok(clip.clone())).is_err());
    // Forged transition outside 0..=5 s.
    let mut forged = good.clone();
    forged.mixer_selection.as_mut().unwrap().transition_seconds = 6.0;
    assert!(runtime.synchronize(&forged, |_| Ok(clip.clone())).is_err());
    // Forged routed bus that disagrees with the group root bus.
    let mut forged = good.clone();
    forged.sources[0].output_bus = 1;
    assert!(runtime.synchronize(&forged, |_| Ok(clip.clone())).is_err());
    // Forged group chain gain.
    let mut forged = good.clone();
    forged.mixer_groups[0].chain_gain = 0.5;
    assert!(runtime.synchronize(&forged, |_| Ok(clip.clone())).is_err());
    // Unknown snapshot referenced by the selection.
    let mut forged = good.clone();
    forged.mixer_selection.as_mut().unwrap().snapshot = "ghost".into();
    assert!(runtime.synchronize(&forged, |_| Ok(clip.clone())).is_err());

    // All rejected syncs left the previous mix and voice untouched.
    runtime.render(&mut out);
    assert!((out[7][0] - 0.125).abs() < 1e-6, "{:?}", out[7]);
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.125));

    // A group root bus beyond the runtime bus count is rejected by preflight.
    let mut scene = SceneGraph::new(4);
    let source_node = spawn(&mut scene);
    let master = spawn(&mut scene);
    scene
        .insert_component(source_node, source(1.0, 0, Some("master")))
        .unwrap();
    scene
        .insert_component(master, group("master", None, 0.5, Some(1)))
        .unwrap();
    let over_bus = extract_scene_audio(&scene, 1).unwrap();
    let mut narrow = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    assert!(
        narrow
            .synchronize_published(&over_bus, |_| Ok(1), |_| Ok(clip.clone()))
            .is_err()
    );
    let mut wide = SceneAudioRuntime::new(48_000, 1, 2).unwrap();
    wide.synchronize_published(&over_bus, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    assert_eq!(wide.source_bus(source_node), Some(1));
}

#[test]
fn mixer_group_checkpoint_roundtrip_preserves_gain_bus_and_snapshot_state() {
    let mut scene = SceneGraph::new(5);
    let source_node = spawn(&mut scene);
    let master = spawn(&mut scene);
    let snapshot_node = spawn(&mut scene);
    let selector_node = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.5, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(master, group("music", None, 0.5, Some(1)))
        .unwrap();
    scene
        .insert_component(snapshot_node, snapshot("duck", &[("music", 0.25)], None))
        .unwrap();
    scene
        .insert_component(
            selector_node,
            AudioMixerSnapshotSelector {
                snapshot: "duck".into(),
            },
        )
        .unwrap();
    let clip = clip(256, 1.0);
    let mut original = SceneAudioRuntime::new(48_000, 1, 2).unwrap();
    let snapshot = extract_scene_audio(&scene, 1).unwrap();
    original
        .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    original.render(&mut [[0.0; 2]; 16]);
    assert_eq!(original.source_effective_gain(source_node), Some(0.125));
    let identify = |node| (node == source_node).then(|| ObjectId("source".into()));
    let saved = original
        .checkpoint(identify, |_| Some("pcm-v1".into()), 65_536)
        .unwrap();
    let json = saved.to_json(65_536).unwrap();
    assert!(json.contains("\"mixer_snapshot\":\"duck\""), "{json}");
    assert!(json.contains("\"mixer_gain\""), "{json}");
    assert!(json.contains("\"mixer_bus\":1"), "{json}");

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
    assert_eq!(restored.source_effective_gain(source_node), Some(0.125));
    assert_eq!(restored.source_bus(source_node), Some(1));
    assert_eq!(restored.source_mixer_gain(source_node), Some(0.25));
    assert_eq!(restored.source_mixer_group(source_node), Some("music"));
    assert_eq!(restored.active_mixer_snapshot(), Some("duck"));
    let mut left = vec![[0.0; 2]; 32];
    let mut right = vec![[0.0; 2]; 32];
    original.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);
    original
        .synchronize_published(
            &snapshot,
            |_| Ok(1),
            |_| panic!("restored sync must keep clip"),
        )
        .unwrap();
    restored
        .synchronize_published(
            &snapshot,
            |_| Ok(1),
            |_| panic!("restored sync must keep clip"),
        )
        .unwrap();
    original.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);
    assert_eq!(restored.source_bus(source_node), Some(1));
    assert_eq!(restored.source_effective_gain(source_node), Some(0.125));
}

#[test]
fn ungrouped_checkpoint_wire_has_no_mixer_fields_and_restores_bit_identically() {
    let mut scene = SceneGraph::new(3);
    let source_node = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.6, 0, None))
        .unwrap();
    let clip = clip(256, 0.75);
    let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    let snapshot = extract_scene_audio(&scene, 1).unwrap();
    assert_eq!(snapshot.sources[0].mixer_gain, 1.0);
    original
        .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    original.render(&mut [[0.0; 2]; 7]);
    let identify = |node| (node == source_node).then(|| ObjectId("source".into()));
    let saved = original
        .checkpoint(identify, |_| Some("pcm-v1".into()), 65_536)
        .unwrap();
    let json = saved.to_json(65_536).unwrap();
    assert!(
        !json.contains("mixer_"),
        "legacy wire leaked mixer fields: {json}"
    );
    let reloaded = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
    let limits = SceneAudioCheckpointLimits {
        sample_rate: 48_000,
        max_sources: 1,
        max_buses: 1,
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
    assert_eq!(restored.source_effective_gain(source_node), Some(0.6));
    assert_eq!(restored.source_mixer_gain(source_node), Some(1.0));
    assert_eq!(restored.active_mixer_snapshot(), None);
    let mut left = vec![[0.0; 2]; 24];
    let mut right = vec![[0.0; 2]; 24];
    original.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);
    original
        .synchronize(&snapshot, |_| Ok(clip.clone()))
        .unwrap();
    restored
        .synchronize(&snapshot, |_| Ok(clip.clone()))
        .unwrap();
    assert_eq!(restored.source_effective_gain(source_node), Some(0.6));
    assert_eq!(restored.source_bus(source_node), Some(0));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one checkpoint wire covers missing, forged and mismatched mixer fields"
)]
fn grouped_checkpoint_wire_rejects_missing_forged_or_mismatched_mixer_fields() {
    let mut scene = SceneGraph::new(5);
    let source_node = spawn(&mut scene);
    let master = spawn(&mut scene);
    let snapshot_node = spawn(&mut scene);
    let selector_node = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.5, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(master, group("music", None, 0.5, Some(1)))
        .unwrap();
    scene
        .insert_component(snapshot_node, snapshot("duck", &[("music", 0.25)], None))
        .unwrap();
    scene
        .insert_component(
            selector_node,
            AudioMixerSnapshotSelector {
                snapshot: "duck".into(),
            },
        )
        .unwrap();
    let clip = clip(256, 1.0);
    let mut original = SceneAudioRuntime::new(48_000, 1, 2).unwrap();
    original
        .synchronize_published(
            &extract_scene_audio(&scene, 1).unwrap(),
            |_| Ok(1),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    let identify = |node| (node == source_node).then(|| ObjectId("source".into()));
    let saved = original
        .checkpoint(identify, |_| Some("pcm-v1".into()), 65_536)
        .unwrap();
    let json = saved.to_json(65_536).unwrap();
    let base: serde_json::Value = serde_json::from_str(&json).unwrap();
    let limits = SceneAudioCheckpointLimits {
        sample_rate: 48_000,
        max_sources: 1,
        max_buses: 2,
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

    let mut missing_gain = base.clone();
    missing_gain["sources"][0]
        .as_object_mut()
        .unwrap()
        .remove("mixer_gain");
    assert!(try_restore(&missing_gain).is_err());

    let mut missing_bus = base.clone();
    missing_bus["sources"][0]
        .as_object_mut()
        .unwrap()
        .remove("mixer_bus");
    assert!(try_restore(&missing_bus).is_err());

    let mut foraged_gain = base.clone();
    foraged_gain["sources"][0]["mixer_gain"] = serde_json::json!(1.5_f32.to_bits());
    assert!(try_restore(&foraged_gain).is_err());

    let mut wrong_bus = base.clone();
    wrong_bus["sources"][0]["mixer_bus"] = serde_json::json!(0);
    assert!(try_restore(&wrong_bus).is_err());

    let mut out_of_range_bus = base.clone();
    out_of_range_bus["sources"][0]["mixer_bus"] = serde_json::json!(2);
    assert!(try_restore(&out_of_range_bus).is_err());

    let mut bad_selection = base.clone();
    bad_selection["mixer_snapshot"] = serde_json::json!("");
    assert!(try_restore(&bad_selection).is_err());

    let mut ungrouped_descriptor = base.clone();
    ungrouped_descriptor["sources"][0]["descriptor"]
        .as_object_mut()
        .unwrap()
        .remove("mixer_group");
    assert!(try_restore(&ungrouped_descriptor).is_err());

    // An ungrouped checkpoint wire must not carry grouped fields.
    let mut scene = SceneGraph::new(2);
    let legacy_node = spawn(&mut scene);
    scene
        .insert_component(legacy_node, source(0.5, 0, None))
        .unwrap();
    let mut legacy = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    legacy
        .synchronize_published(
            &extract_scene_audio(&scene, 1).unwrap(),
            |_| Ok(1),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    let legacy_saved = legacy
        .checkpoint(
            |node| (node == legacy_node).then(|| ObjectId("source".into())),
            |_| Some("pcm-v1".into()),
            65_536,
        )
        .unwrap();
    let mut legacy_wire: serde_json::Value =
        serde_json::from_str(&legacy_saved.to_json(65_536).unwrap()).unwrap();
    legacy_wire["sources"][0]["mixer_gain"] = serde_json::json!(0.5_f32.to_bits());
    legacy_wire["sources"][0]["mixer_bus"] = serde_json::json!(0);
    let legacy_checkpoint =
        SceneAudioCheckpoint::from_json(&legacy_wire.to_string(), 65_536).unwrap();
    assert!(
        legacy_checkpoint
            .prepare(
                &scene,
                |id| (id.0 == "source").then_some(legacy_node),
                |_| Some(clip.clone()),
                SceneAudioCheckpointLimits {
                    sample_rate: 48_000,
                    max_sources: 1,
                    max_buses: 1,
                    max_bytes: 65_536,
                },
            )
            .is_err()
    );
}

#[test]
fn in_progress_snapshot_transition_survives_checkpoint_and_continues_bit_identically() {
    let mut scene = SceneGraph::new(6);
    let source_node = spawn(&mut scene);
    let music = spawn(&mut scene);
    let snapshot_a = spawn(&mut scene);
    let snapshot_b = spawn(&mut scene);
    let selector_node = spawn(&mut scene);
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
            selector_node,
            AudioMixerSnapshotSelector {
                snapshot: "a".into(),
            },
        )
        .unwrap();
    let clip = clip(2048, 1.0);
    let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    original
        .synchronize_published(
            &extract_scene_audio(&scene, 1).unwrap(),
            |_| Ok(1),
            |_| Ok(clip.clone()),
        )
        .unwrap();
    original.render(&mut [[0.0; 2]; 1]);
    scene
        .component_mut::<AudioMixerSnapshotSelector>(selector_node)
        .unwrap()
        .unwrap()
        .snapshot = "b".into();
    let switched = extract_scene_audio(&scene, 1).unwrap();
    original
        .synchronize_published(
            &switched,
            |_| Ok(1),
            |_| panic!("snapshot switch must keep clip"),
        )
        .unwrap();
    // Mid-ramp: 100 of 480 frames.
    original.render(&mut vec![[0.0; 2]; 100]);
    let identify = |node| (node == source_node).then(|| ObjectId("source".into()));
    let saved = original
        .checkpoint(identify, |_| Some("pcm-v1".into()), 65_536)
        .unwrap();
    let reloaded =
        SceneAudioCheckpoint::from_json(&saved.to_json(65_536).unwrap(), 65_536).unwrap();
    let limits = SceneAudioCheckpointLimits {
        sample_rate: 48_000,
        max_sources: 1,
        max_buses: 1,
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
    assert_eq!(restored.active_mixer_snapshot(), Some("b"));
    // The in-flight ramp must not be restarted by the first post-restore sync.
    original
        .synchronize_published(
            &switched,
            |_| Ok(1),
            |_| panic!("mid-transition sync must keep clip"),
        )
        .unwrap();
    restored
        .synchronize_published(
            &switched,
            |_| Ok(1),
            |_| panic!("mid-transition sync must keep clip"),
        )
        .unwrap();
    for _ in 0..4 {
        let mut left = vec![[0.0; 2]; 90];
        let mut right = vec![[0.0; 2]; 90];
        original.render(&mut left);
        restored.render(&mut right);
        assert_eq!(left, right);
    }
    let mut left = vec![[0.0; 2]; 20];
    let mut right = vec![[0.0; 2]; 20];
    original.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);
    assert!((left[19][0] - 1.0).abs() < 1e-9, "{}", left[19][0]);
}

#[test]
fn mixer_group_mute_bypass_and_local_gain_overrides_preserve_routing_semantics() {
    let mut scene = SceneGraph::new(3);
    let source_node = spawn(&mut scene);
    let music = spawn(&mut scene);
    scene
        .insert_component(source_node, source(0.5, 0, Some("music")))
        .unwrap();
    scene
        .insert_component(music, group("music", None, 0.5, Some(0)))
        .unwrap();
    // Bypass only disables the authored filter chain; gain/routing follow the
    // group chain unchanged.
    scene
        .component_mut::<AudioSource>(source_node)
        .unwrap()
        .unwrap()
        .bypass = true;
    let clip = clip(1024, 1.0);
    let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
    let snapshot = extract_scene_audio(&scene, 1).unwrap();
    assert_eq!(snapshot.sources[0].mixer_gain, 0.5);
    assert_eq!(snapshot.sources[0].output_bus, 0);
    runtime
        .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
        .unwrap();
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.25));
    let mut out = vec![[0.0; 2]; 16];
    runtime.render(&mut out);
    assert!((out[15][0] - 0.25).abs() < 1e-6);

    // Mute drives the voice gain to zero while the authored × group gain is
    // kept reported and the cursor keeps advancing.
    let before_mute = runtime.source_time(source_node).unwrap();
    assert!(runtime.set_source_mute(source_node, true).unwrap());
    assert_eq!(runtime.source_muted(source_node), Some(true));
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.25));
    runtime.render(&mut out);
    assert!(out.iter().all(|frame| *frame == [0.0; 2]));
    assert!(runtime.source_time(source_node).unwrap() > before_mute);
    assert!(runtime.set_source_mute(source_node, false).unwrap());
    runtime.render(&mut out);
    assert!((out[15][0] - 0.25).abs() < 1e-6, "{:?}", out[15]);

    // Local gain overrides replace the authored gain and still compose with
    // the mixer group product; they never change the routed bus.
    assert!(runtime.set_source_gain(source_node, 0.4).unwrap());
    assert_eq!(runtime.source_gain(source_node), Some(0.4));
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.2));
    runtime.render(&mut out);
    assert!((out[15][0] - 0.2).abs() < 1e-6, "{:?}", out[15]);
    assert!(runtime.ramp_source_gain(source_node, 0.2, 0).unwrap());
    assert_eq!(runtime.source_effective_gain(source_node), Some(0.1));
    runtime.render(&mut out);
    assert!((out[15][0] - 0.1).abs() < 1e-6, "{:?}", out[15]);
    assert_eq!(runtime.source_bus(source_node), Some(0));
}
