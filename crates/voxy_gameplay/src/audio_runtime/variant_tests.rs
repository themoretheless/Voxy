//! End-to-end AudioRandomContainer playback tests for `SceneAudioRuntime`.

use super::*;
use crate::audio_scene::{AudioRandomContainerElement, AudioRandomPlaybackMode};
use crate::{AudioSource, extract_scene_audio};
use std::collections::BTreeMap;
use voxy_scene::{ObjectId, SceneGraph, Transform};

const RATE: u32 = 48_000;

fn container(
    assets: &[&str],
    mode: AudioRandomPlaybackMode,
    avoid_repeating: bool,
    start_index: u16,
    seed: u64,
) -> AudioRandomContainerElement {
    AudioRandomContainerElement {
        assets: assets.iter().map(|asset| (*asset).into()).collect(),
        playback_mode: mode,
        avoid_repeating,
        start_index,
        seed,
    }
}

fn scene_with(container: Option<AudioRandomContainerElement>) -> (SceneGraph, NodeId) {
    let mut scene = SceneGraph::new(3);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    let source = AudioSource {
        asset: "authored".into(),
        looping: true,
        spatial: false,
        gain: 1.0,
        ..Default::default()
    };
    scene.insert_component(owner, source).unwrap();
    if let Some(container) = container {
        scene.insert_component(owner, container).unwrap();
    }
    (scene, owner)
}

fn constant_clip(value: f32, frames: usize) -> Clip {
    Clip::new(RATE, vec![[value; 2]; frames]).unwrap()
}

fn clip_map(values: &[(&str, f32, usize)]) -> BTreeMap<String, Clip> {
    values
        .iter()
        .map(|(name, value, frames)| ((*name).into(), constant_clip(*value, *frames)))
        .collect()
}

fn resolve_from(
    clips: &BTreeMap<String, Clip>,
) -> impl FnMut(&str) -> Result<Clip, GameplayError> + '_ {
    move |id| {
        clips
            .get(id)
            .cloned()
            .ok_or_else(|| format!("missing audio clip {id}").into())
    }
}

fn play_len(runtime: &mut SceneAudioRuntime, frames: usize) -> Vec<f32> {
    let mut out = vec![[0.0; 2]; frames];
    runtime.render(&mut out);
    out.into_iter().map(|frame| frame[0]).collect()
}

#[test]
fn sequential_container_wraps_through_variants_at_exact_boundaries() {
    let clips = clip_map(&[("a", 0.125, 4), ("b", 0.25, 4), ("c", 0.5, 4)]);
    let (scene, owner) = scene_with(Some(container(
        &["a", "b", "c"],
        AudioRandomPlaybackMode::Sequential,
        false,
        0,
        0,
    )));
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    assert_eq!(snapshot.sources[0].playback_assets, ["a", "b", "c"]);
    assert_eq!(snapshot.sources[0].descriptor.asset, "authored");
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    runtime
        .synchronize(&snapshot, resolve_from(&clips))
        .unwrap();
    assert_eq!(runtime.source_current_asset(owner), Some("a"));
    assert_eq!(runtime.source_asset(owner), Some("a"));

    // One 4-frame loop of the first variant, then the wrap selects "b".
    assert_eq!(play_len(&mut runtime, 4), vec![0.125; 4]);
    assert_eq!(runtime.source_current_asset(owner), Some("b"));

    // A block spanning three variants: b (4), c (4), then a (1).
    let out = play_len(&mut runtime, 9);
    let expected: Vec<f32> = [0.25; 4]
        .into_iter()
        .chain([0.5; 4])
        .chain([0.125; 1])
        .collect();
    assert_eq!(out, expected);
    assert_eq!(runtime.source_current_asset(owner), Some("a"));
}

#[test]
fn sequential_start_index_is_the_first_selection_and_cycles_in_authored_order() {
    let clips = clip_map(&[("a", 0.125, 2), ("b", 0.25, 2), ("c", 0.5, 2)]);
    let (scene, owner) = scene_with(Some(container(
        &["a", "b", "c"],
        AudioRandomPlaybackMode::Sequential,
        true,
        2,
        0,
    )));
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    runtime
        .synchronize(&snapshot, resolve_from(&clips))
        .unwrap();
    assert_eq!(runtime.source_current_asset(owner), Some("c"));
    let out = play_len(&mut runtime, 5);
    // c c a a b, with two wraps already committed: c -> a -> b.
    assert_eq!(out, vec![0.5, 0.5, 0.125, 0.125, 0.25]);
    assert_eq!(runtime.source_current_asset(owner), Some("b"));
    // The second "b" frame wraps the sequence back around to "c".
    assert_eq!(play_len(&mut runtime, 1), vec![0.25]);
    assert_eq!(runtime.source_current_asset(owner), Some("c"));
}

#[test]
fn random_container_avoids_repeats_and_is_deterministic_across_runtimes() {
    let clips = clip_map(&[("a", 0.125, 4), ("b", 0.25, 4), ("c", 0.5, 4)]);
    let definition = container(
        &["a", "b", "c"],
        AudioRandomPlaybackMode::Random,
        true,
        0,
        42,
    );
    let (scene, owner) = scene_with(Some(definition));
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runs = Vec::new();
    for _ in 0..2 {
        let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
        runtime
            .synchronize(&snapshot, resolve_from(&clips))
            .unwrap();
        let mut sequence: Vec<String> =
            vec![runtime.source_current_asset(owner).unwrap().to_owned()];
        for _ in 0..16 {
            runtime.render(&mut [[0.0; 2]; 4]);
            sequence.push(runtime.source_current_asset(owner).unwrap().to_owned());
        }
        runs.push(sequence);
    }
    assert_eq!(runs[0], runs[1]);
    assert!(runs[0].windows(2).all(|pair| pair[0] != pair[1]));
    assert!(runs[0].iter().any(|asset| asset != &runs[0][0]));
    assert!(runs[0].contains(&"b".to_owned()));
}

#[test]
fn same_snapshot_sync_keeps_the_voice_cursor_and_selection() {
    let clips = clip_map(&[("a", 0.125, 4), ("b", 0.25, 4)]);
    let (scene, owner) = scene_with(Some(container(
        &["a", "b"],
        AudioRandomPlaybackMode::Sequential,
        false,
        0,
        0,
    )));
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    runtime
        .synchronize(&snapshot, resolve_from(&clips))
        .unwrap();
    let voice = runtime.source_voice_id(owner).unwrap();
    runtime.render(&mut [[0.0; 2]; 2]);
    let time = runtime.source_time(owner).unwrap();
    assert!(time > 0.0);
    assert_eq!(runtime.source_current_asset(owner), Some("a"));

    // A second synchronize with the identical snapshot must neither restart
    // the voice nor resolve clips nor reselect.
    let mut resolve_calls = 0;
    runtime
        .synchronize(&snapshot, |id| {
            resolve_calls += 1;
            clips
                .get(id)
                .cloned()
                .ok_or_else(|| format!("missing audio clip {id}").into())
        })
        .unwrap();
    assert_eq!(resolve_calls, 0);
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_time(owner), Some(time));
    assert_eq!(runtime.source_current_asset(owner), Some("a"));
    // The cursor kept advancing, so two more frames complete "a" and wrap to "b".
    assert_eq!(play_len(&mut runtime, 2), vec![0.125; 2]);
    assert_eq!(runtime.source_current_asset(owner), Some("b"));
}

#[test]
fn container_option_changes_keep_the_voice_and_asset_changes_restart_and_reselect() {
    let clips = clip_map(&[("a", 0.125, 4), ("b", 0.25, 4), ("c", 0.5, 4)]);
    let (mut scene, owner) = scene_with(Some(container(
        &["a", "b", "c"],
        AudioRandomPlaybackMode::Sequential,
        false,
        0,
        0,
    )));
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    runtime
        .synchronize(&snapshot, resolve_from(&clips))
        .unwrap();
    let voice = runtime.source_voice_id(owner).unwrap();
    runtime.render(&mut [[0.0; 2]; 4]);
    assert_eq!(runtime.source_current_asset(owner), Some("b"));

    // Changing only container options keeps the voice and current selection.
    scene
        .insert_component(
            owner,
            container(
                &["a", "b", "c"],
                AudioRandomPlaybackMode::Sequential,
                true,
                0,
                0,
            ),
        )
        .unwrap();
    let options_snapshot = extract_scene_audio(&scene, 4).unwrap();
    runtime
        .synchronize(&options_snapshot, resolve_from(&clips))
        .unwrap();
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_current_asset(owner), Some("b"));
    assert_eq!(play_len(&mut runtime, 4), vec![0.25; 4]);
    assert_eq!(runtime.source_current_asset(owner), Some("c"));

    // Changing the asset list is a new playback identity: the voice restarts
    // and the sequence resets to the authored start index.
    scene
        .insert_component(
            owner,
            container(
                &["b", "c"],
                AudioRandomPlaybackMode::Sequential,
                false,
                0,
                0,
            ),
        )
        .unwrap();
    let assets_snapshot = extract_scene_audio(&scene, 4).unwrap();
    runtime
        .synchronize(&assets_snapshot, resolve_from(&clips))
        .unwrap();
    assert_ne!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_current_asset(owner), Some("b"));
    assert_eq!(runtime.source_time(owner), Some(0.0));

    // A looping-flag change is also a playback identity change and advances
    // the deterministic sequence (b -> c) on the new voice.
    let before_looping = runtime.source_voice_id(owner).unwrap();
    scene
        .component_mut::<AudioSource>(owner)
        .unwrap()
        .unwrap()
        .looping = false;
    let looping_snapshot = extract_scene_audio(&scene, 4).unwrap();
    runtime
        .synchronize(&looping_snapshot, resolve_from(&clips))
        .unwrap();
    assert_ne!(runtime.source_voice_id(owner), Some(before_looping));
    assert_eq!(runtime.source_current_asset(owner), Some("c"));
    // Non-looping container playback ends after its variant and stays consumed
    // until the playback identity changes again.
    assert_eq!(play_len(&mut runtime, 4), vec![0.5; 4]);
    assert_eq!(runtime.source_current_asset(owner), Some("c"));
    assert!(!runtime.source_has_voice(owner));
}

#[test]
fn container_preflights_range_against_every_variant() {
    let clips = clip_map(&[("a", 0.125, 4), ("b", 0.25, 2)]);
    let (mut scene, owner) = scene_with(Some(container(
        &["a", "b"],
        AudioRandomPlaybackMode::Sequential,
        false,
        0,
        0,
    )));
    // 3 frames at 48 kHz fit "a" (4 frames) but not "b" (2 frames).
    let three_frames = 3.0 / RATE as f32;
    scene
        .insert_component(
            owner,
            AudioRange {
                start_seconds: 0.0,
                end_seconds: three_frames,
            },
        )
        .unwrap();
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    let error = runtime
        .synchronize(&snapshot, resolve_from(&clips))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("scene audio range exceeds clip duration"),
        "{error}"
    );
    // The failed preflight must not start any voice.
    assert_eq!(runtime.source_current_asset(owner), None);

    // A range that fits both variants is accepted.
    scene
        .component_mut::<AudioRange>(owner)
        .unwrap()
        .unwrap()
        .end_seconds = 2.0 / RATE as f32;
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    runtime
        .synchronize(&snapshot, resolve_from(&clips))
        .unwrap();
    assert_eq!(runtime.source_current_asset(owner), Some("a"));
}

#[test]
fn legacy_source_without_container_keeps_the_exact_legacy_playback_path() {
    let clip = Clip::new(RATE, vec![[0.125; 2], [0.25; 2], [0.5; 2], [0.75; 2]]).unwrap();
    let (scene, owner) = scene_with(None);
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    assert_eq!(snapshot.sources[0].playback_assets, ["authored"]);
    assert!(snapshot.sources[0].random_container.is_none());
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    let mut calls = 0;
    runtime
        .synchronize(&snapshot, |_| {
            calls += 1;
            Ok(clip.clone())
        })
        .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(runtime.source_current_asset(owner), Some("authored"));
    assert_eq!(runtime.source_asset(owner), Some("authored"));
    // The legacy voice loops the same clip: no variant switching at all.
    let out = play_len(&mut runtime, 6);
    assert_eq!(out, vec![0.125, 0.25, 0.5, 0.75, 0.125, 0.25]);
    assert_eq!(runtime.source_current_asset(owner), Some("authored"));
    // An unchanged legacy sync still resolves nothing and restarts nothing.
    runtime
        .synchronize(&snapshot, |_| {
            panic!("legacy unchanged sync must not resolve")
        })
        .unwrap();
    assert_eq!(play_len(&mut runtime, 2), vec![0.5, 0.75]);
}

fn bits(frames: &[[f32; 2]]) -> Vec<u32> {
    frames
        .iter()
        .flatten()
        .map(|value| value.to_bits())
        .collect()
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers checkpoint roundtrip, tamper rejection, missing variant and legacy JSON shape"
)]
fn container_checkpoint_roundtrips_playback_state_and_omits_legacy_wire() {
    const LIMIT: usize = 65_536;
    let clips = clip_map(&[
        ("a", 0.125, 4),
        ("b", 0.25, 4),
        ("c", 0.5, 4),
        ("authored", 0.75, 4),
    ]);
    let (scene, owner) = scene_with(Some(container(
        &["a", "b", "c"],
        AudioRandomPlaybackMode::Sequential,
        false,
        0,
        7,
    )));
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut original = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    original
        .synchronize(&snapshot, resolve_from(&clips))
        .unwrap();
    // 6 frames: all of "a" (wrapping to "b"), then 2 frames of "b".
    original.render(&mut [[0.0; 2]; 6]);
    assert_eq!(original.source_current_asset(owner), Some("b"));
    let identify = |node: NodeId| (node == owner).then(|| ObjectId("audio".into()));
    let identify_clip = |clip: &Clip| {
        clips
            .iter()
            .find(|(_, other)| clip.shares_pcm(other))
            .map(|(name, _)| name.clone())
    };
    let saved = original.checkpoint(identify, identify_clip, LIMIT).unwrap();
    let json = saved.to_json(LIMIT).unwrap();
    assert!(json.contains("\"container\":{"), "{json}");
    let saved = SceneAudioCheckpoint::from_json(&json, LIMIT).unwrap();

    let (fresh_scene, fresh_owner) = scene_with(Some(container(
        &["a", "b", "c"],
        AudioRandomPlaybackMode::Sequential,
        false,
        0,
        7,
    )));
    let limits = SceneAudioCheckpointLimits {
        sample_rate: RATE,
        max_sources: 4,
        max_buses: 1,
        max_bytes: LIMIT,
    };
    let resolve = |id: &ObjectId| (id.0 == "audio").then_some(fresh_owner);
    let mut restored = saved
        .prepare(&fresh_scene, resolve, |id| clips.get(id).cloned(), limits)
        .unwrap();
    assert_eq!(restored.source_current_asset(fresh_owner), Some("b"));
    assert_eq!(
        restored.source_time(fresh_owner),
        original.source_time(owner)
    );

    // Continued playback (crossing further wraps) is bit-identical and the
    // selection sequence matches.
    for (index, frames) in [1usize, 3, 4, 2, 7, 5].into_iter().enumerate() {
        let mut a = vec![[0.0; 2]; frames];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(bits(&a), bits(&b), "frame block {index}");
        assert_eq!(
            original.source_current_asset(owner),
            restored.source_current_asset(fresh_owner),
            "selection after block {index}"
        );
    }

    // Checkpointing original and restored continuations yields the same wire.
    let identify_fresh = |node: NodeId| (node == fresh_owner).then(|| ObjectId("audio".into()));
    let re_saved = restored
        .checkpoint(identify_fresh, identify_clip, LIMIT)
        .unwrap()
        .to_json(LIMIT)
        .unwrap();
    let orig_saved = original
        .checkpoint(identify, identify_clip, LIMIT)
        .unwrap()
        .to_json(LIMIT)
        .unwrap();
    assert_eq!(orig_saved, re_saved);

    // A tampered selection index is rejected before a runtime is returned.
    let mut tampered: serde_json::Value = serde_json::from_str(&json).unwrap();
    tampered["sources"][0]["container"]["selected"] = serde_json::json!(9);
    let tampered = SceneAudioCheckpoint::from_json(&tampered.to_string(), LIMIT).unwrap();
    assert!(
        tampered
            .prepare(
                &fresh_scene,
                |id: &ObjectId| (id.0 == "audio").then_some(fresh_owner),
                |id| clips.get(id).cloned(),
                limits
            )
            .is_err()
    );

    // Every variant clip is required on restore, not just the current one.
    assert!(
        saved
            .prepare(
                &fresh_scene,
                |id: &ObjectId| (id.0 == "audio").then_some(fresh_owner),
                |id| (id != "c").then(|| clips.get(id).cloned()).flatten(),
                limits
            )
            .is_err()
    );

    // A legacy source checkpoint stays byte-shape compatible: no container key.
    let (legacy_scene, legacy_owner) = scene_with(None);
    let legacy_snapshot = extract_scene_audio(&legacy_scene, 4).unwrap();
    let mut legacy = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    legacy
        .synchronize(&legacy_snapshot, resolve_from(&clips))
        .unwrap();
    legacy.render(&mut [[0.0; 2]; 1]);
    let legacy_json = legacy
        .checkpoint(
            |node: NodeId| (node == legacy_owner).then(|| ObjectId("audio".into())),
            |clip: &Clip| {
                clips
                    .iter()
                    .find(|(_, other)| clip.shares_pcm(other))
                    .map(|(name, _)| name.clone())
            },
            LIMIT,
        )
        .unwrap()
        .to_json(LIMIT)
        .unwrap();
    assert!(!legacy_json.contains("container"), "{legacy_json}");
    assert!(!legacy_json.contains("\"container\""));
}

#[test]
fn container_publication_revisions_cover_every_variant_and_restart_to_advance() {
    let clips = clip_map(&[("a", 0.125, 4), ("b", 0.25, 4)]);
    let (scene, owner) = scene_with(Some(container(
        &["a", "b"],
        AudioRandomPlaybackMode::Sequential,
        false,
        0,
        0,
    )));
    let snapshot = extract_scene_audio(&scene, 4).unwrap();
    let mut runtime = SceneAudioRuntime::new(RATE, 4, 1).unwrap();
    let revisions = |id: &str| -> Result<u64, GameplayError> {
        Ok(match id {
            "a" => 1,
            "b" => 2,
            _ => 0,
        })
    };
    runtime
        .synchronize_published(&snapshot, revisions, resolve_from(&clips))
        .unwrap();
    assert_eq!(runtime.source_current_asset(owner), Some("a"));
    runtime.render(&mut [[0.0; 2]; 4]);
    assert_eq!(runtime.source_current_asset(owner), Some("b"));
    let voice = runtime.source_voice_id(owner).unwrap();

    // Same revisions: nothing restarts and no clip is re-resolved.
    runtime
        .synchronize_published(&snapshot, revisions, |_| {
            panic!("unchanged container revisions must not resolve")
        })
        .unwrap();
    assert_eq!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_current_asset(owner), Some("b"));

    // A new publication of the *unselected* variant also changes the
    // aggregate revision: the voice restarts and the sequence advances b -> a.
    runtime
        .synchronize_published(
            &snapshot,
            |id| {
                Ok(match id {
                    "a" => 10,
                    "b" => 2,
                    _ => 0,
                })
            },
            resolve_from(&clips),
        )
        .unwrap();
    assert_ne!(runtime.source_voice_id(owner), Some(voice));
    assert_eq!(runtime.source_current_asset(owner), Some("a"));
    assert_eq!(runtime.source_time(owner), Some(0.0));

    // A revision bump that changes neither the selected clip's identity nor the
    // snapshot is not required to resolve on an unchanged follow-up sync.
    runtime
        .synchronize_published(
            &snapshot,
            |id| {
                Ok(match id {
                    "a" => 10,
                    "b" => 2,
                    _ => 0,
                })
            },
            |_| panic!("no revision change must not resolve"),
        )
        .unwrap();
}
