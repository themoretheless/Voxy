//! Priority-based voice stealing tests for `SceneAudioRuntime`: deterministic
//! victim selection, equal-priority tie-break, never stealing a higher
//! priority, deferred/rejected sources, paused/stopped/finished seats, control
//! after a steal, mid-tail eviction and checkpoint continuation.
use super::*;
use crate::audio_scene::AudioReverbFilter;
use crate::{AudioSource, SceneAudioCheckpoint, SceneAudioCheckpointLimits, extract_scene_audio};
use voxy_scene::{ObjectId, SceneGraph, Transform};

const RATE: u32 = 48_000;
/// Extraction cap used by these tests: larger than every fixture scene, while
/// the runtime voice capacity stays deliberately smaller.
const EXTRACTION_LIMIT: usize = 16;

fn constant_clip(value: f32, frames: usize) -> Clip {
    Clip::new(RATE, vec![[value, value]; frames]).unwrap()
}

fn source(asset: &str, priority: u16, looping: bool) -> AudioSource {
    AudioSource {
        asset: asset.into(),
        gain: 1.0,
        looping,
        spatial: false,
        near: 1.0,
        far: 10.0,
        reverb_send: 0.0,
        priority,
        ..Default::default()
    }
}

fn spawn_source(scene: &mut SceneGraph, asset: &str, priority: u16, looping: bool) -> NodeId {
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(owner, source(asset, priority, looping))
        .unwrap();
    owner
}

fn sync_with_clip(
    runtime: &mut SceneAudioRuntime,
    scene: &SceneGraph,
    clip: &Clip,
) -> Result<(), GameplayError> {
    runtime.synchronize(
        &extract_scene_audio(scene, EXTRACTION_LIMIT).unwrap(),
        |_| Ok(clip.clone()),
    )
}

fn object_id(node: NodeId, a: NodeId, b: NodeId, c: NodeId) -> Option<ObjectId> {
    if node == a {
        Some(ObjectId("a".into()))
    } else if node == b {
        Some(ObjectId("b".into()))
    } else if node == c {
        Some(ObjectId("c".into()))
    } else {
        None
    }
}

#[test]
fn priority_stealing_evicts_lowest_and_never_a_higher_priority() {
    let clip = constant_clip(0.25, 64);
    let mut scene = SceneGraph::new(8);
    let high = spawn_source(&mut scene, "tone", 10, true);
    let low = spawn_source(&mut scene, "tone", 200, true);
    let mut runtime = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(high));
    assert!(runtime.is_source_playing(low));
    assert_eq!(runtime.voice_evictions(), 0);
    assert!(runtime.deferred_sources().is_empty());
    let high_voice = runtime.source_voice_id(high).unwrap();
    let low_voice = runtime.source_voice_id(low).unwrap();
    assert_ne!(high_voice, low_voice);
    runtime.render(&mut [[0.0; 2]; 8]);
    let high_time = runtime.source_time(high).unwrap();
    assert!(high_time > 0.0);

    // A medium-priority source arrives: the lower-priority (200) voice is the
    // only victim; the higher-priority (10) voice is untouched and keeps its
    // cursor/voice id.
    let medium = spawn_source(&mut scene, "tone", 15, true);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(high));
    assert_eq!(runtime.source_voice_id(high), Some(high_voice));
    assert_eq!(runtime.source_time(high), Some(high_time));
    assert!(runtime.is_source_playing(medium));
    assert!(!runtime.is_source_playing(low));
    assert_eq!(runtime.source_voice_id(low), None);
    assert_eq!(runtime.source_time(low), None);
    assert_eq!(runtime.deferred_sources(), vec![low]);
    assert_eq!(runtime.voice_evictions(), 1);
    assert_eq!(runtime.source_priority(low), Some(200));
    assert_eq!(runtime.source_priority(medium), Some(15));
    let medium_voice = runtime.source_voice_id(medium).unwrap();
    assert_ne!(medium_voice, low_voice);

    // A worse-priority newcomer cannot displace either active voice.
    let worse = spawn_source(&mut scene, "tone", 250, true);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(high));
    assert!(runtime.is_source_playing(medium));
    assert!(!runtime.is_source_playing(worse));
    assert_eq!(runtime.source_voice_id(medium), Some(medium_voice));
    assert_eq!(runtime.voice_evictions(), 1);
    assert_eq!(runtime.deferred_sources(), vec![low, worse]);

    // A new best priority evicts the worst active voice (medium = 15), never
    // the better high-priority voice.
    let best = spawn_source(&mut scene, "tone", 5, true);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(best));
    assert!(runtime.is_source_playing(high));
    assert!(!runtime.is_source_playing(medium));
    assert_eq!(runtime.source_voice_id(high), Some(high_voice));
    assert_eq!(runtime.deferred_sources(), vec![low, medium, worse]);
    assert_eq!(runtime.voice_evictions(), 2);
}

#[test]
fn equal_priority_evicts_oldest_and_a_deferred_tie_does_not_thrash() {
    let clip = constant_clip(0.25, 64);
    let mut scene = SceneGraph::new(4);
    let a = spawn_source(&mut scene, "tone", 128, true);
    let b = spawn_source(&mut scene, "tone", 128, true);
    let mut runtime = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(a) && runtime.is_source_playing(b));
    let b_voice = runtime.source_voice_id(b).unwrap();

    // C is equal-priority but newer: the oldest active voice (A) is evicted.
    let c = spawn_source(&mut scene, "tone", 128, true);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(!runtime.is_source_playing(a));
    assert_eq!(runtime.deferred_sources(), vec![a]);
    assert!(runtime.is_source_playing(b));
    assert!(runtime.is_source_playing(c));
    assert_eq!(runtime.source_voice_id(b), Some(b_voice));
    assert_eq!(runtime.voice_evictions(), 1);

    // Re-syncing the same snapshot must not let the older deferred A displace
    // the newer equal-priority active voices (no equal-priority thrash).
    let c_voice = runtime.source_voice_id(c).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert_eq!(runtime.deferred_sources(), vec![a]);
    assert_eq!(runtime.source_voice_id(b), Some(b_voice));
    assert_eq!(runtime.source_voice_id(c), Some(c_voice));
    assert_eq!(runtime.voice_evictions(), 1);

    // Another equal-priority newcomer evicts the oldest active voice (B).
    let d = spawn_source(&mut scene, "tone", 128, true);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(!runtime.is_source_playing(b));
    assert!(runtime.is_source_playing(c));
    assert!(runtime.is_source_playing(d));
    assert_eq!(runtime.deferred_sources(), vec![a, b]);
    assert_eq!(runtime.voice_evictions(), 2);

    // A priority improvement lets the oldest deferred source back in. It
    // outranks the equal-priority active pair, so the oldest of those (C) is
    // evicted while the newer D stays.
    scene
        .component_mut::<AudioSource>(a)
        .unwrap()
        .unwrap()
        .priority = 100;
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(a));
    assert!(runtime.is_source_playing(d));
    assert!(!runtime.is_source_playing(c));
    assert_eq!(runtime.deferred_sources(), vec![b, c]);
    assert_eq!(runtime.voice_evictions(), 3);
}

#[test]
fn lower_priority_newcomer_is_rejected_queued_and_promoted_later() {
    let clip = constant_clip(0.25, 64);
    let mut scene = SceneGraph::new(2);
    let active = spawn_source(&mut scene, "tone", 10, true);
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    let voice = runtime.source_voice_id(active).unwrap();
    runtime.render(&mut [[0.0; 2]; 8]);
    let time = runtime.source_time(active).unwrap();

    let low = spawn_source(&mut scene, "tone", 200, true);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(active));
    assert_eq!(runtime.source_voice_id(active), Some(voice));
    assert_eq!(runtime.source_time(active), Some(time));
    assert!(!runtime.is_source_playing(low));
    assert_eq!(runtime.source_time(low), None);
    assert_eq!(runtime.source_priority(low), Some(200));
    assert_eq!(runtime.deferred_sources(), vec![low]);
    // Rejection before ever holding a voice is not an eviction.
    assert_eq!(runtime.voice_evictions(), 0);

    // The rejected source stays silent and does not restart, even though its
    // metadata is tracked; re-syncing is stable.
    runtime.render(&mut [[0.0; 2]; 8]);
    assert!(runtime.source_time(active).unwrap() > time);
    assert_eq!(runtime.source_time(low), None);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert_eq!(runtime.source_voice_id(active), Some(voice));
    assert_eq!(runtime.deferred_sources(), vec![low]);
    assert_eq!(runtime.voice_evictions(), 0);

    // Priority changes on resync are reconsidered: the active source's number
    // worsens past the queued source, so the queued source is admitted.
    scene
        .component_mut::<AudioSource>(active)
        .unwrap()
        .unwrap()
        .priority = 250;
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(!runtime.is_source_playing(active));
    assert!(runtime.is_source_playing(low));
    assert_eq!(runtime.source_voice_id(active), None);
    assert_eq!(runtime.deferred_sources(), vec![active]);
    assert_eq!(runtime.voice_evictions(), 1);

    // An explicit stop clears the deferral: the stopped source stays silent on
    // resync instead of being retried, while the active source is unaffected.
    assert!(runtime.stop_source(active).unwrap());
    assert!(runtime.deferred_sources().is_empty());
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(low));
    assert!(!runtime.is_source_playing(active));
    assert!(runtime.deferred_sources().is_empty());
    assert_eq!(runtime.voice_evictions(), 1);
}

#[test]
fn paused_and_scene_inactive_voices_are_reclaimed_as_free_capacity() {
    let clip = constant_clip(0.25, 64);
    let mut scene = SceneGraph::new(2);
    let a = spawn_source(&mut scene, "tone", 5, true);
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(a));
    assert!(runtime.set_source_paused(a, true).unwrap());
    // Paused voices still hold a mixer seat, but are not audibly playing.
    assert!(runtime.source_has_voice(a));
    assert!(!runtime.is_source_playing(a));

    // B is audible (not paused) and worse-priority: paused A counts as free
    // capacity even though A has the higher priority.
    let b = spawn_source(&mut scene, "tone", 200, true);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.source_has_voice(b));
    assert!(runtime.is_source_playing(b));
    assert!(!runtime.is_source_playing(a));
    assert_eq!(runtime.deferred_sources(), vec![a]);
    assert_eq!(runtime.voice_evictions(), 1);

    // The user pause override survives the deferred retry: a paused, deferred
    // source stays out on resync instead of waking up and displacing B.
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(b));
    assert!(!runtime.is_source_playing(a));
    assert_eq!(runtime.deferred_sources(), vec![a]);
    assert_eq!(runtime.voice_evictions(), 1);

    // Unpausing A and resyncing lets its better priority (5) reclaim the seat.
    assert!(runtime.set_source_paused(a, false).unwrap());
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(a));
    assert!(!runtime.is_source_playing(b));
    assert_eq!(runtime.deferred_sources(), vec![b]);
    assert_eq!(runtime.voice_evictions(), 2);

    // A scene-inactive source is paused by synchronize and is likewise free
    // capacity for an audible newcomer, even with a better priority.
    let mut scene2 = SceneGraph::new(2);
    let inactive = spawn_source(&mut scene2, "tone", 1, true);
    let mut runtime2 = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_with_clip(&mut runtime2, &scene2, &clip).unwrap();
    assert!(runtime2.is_source_playing(inactive));
    scene2.set_active(inactive, false).unwrap();
    let newcomer = spawn_source(&mut scene2, "tone", 200, true);
    sync_with_clip(&mut runtime2, &scene2, &clip).unwrap();
    assert!(runtime2.is_source_playing(newcomer));
    assert!(!runtime2.is_source_playing(inactive));
    assert_eq!(runtime2.deferred_sources(), vec![inactive]);
    assert_eq!(runtime2.voice_evictions(), 1);

    // Reactivating the scene source lets it reclaim the seat via priority.
    scene2.set_active(inactive, true).unwrap();
    sync_with_clip(&mut runtime2, &scene2, &clip).unwrap();
    assert!(runtime2.is_source_playing(inactive));
    assert!(!runtime2.is_source_playing(newcomer));
    assert_eq!(runtime2.voice_evictions(), 2);
}

#[test]
fn stopped_and_finished_voices_are_free_for_over_capacity_snapshots() {
    // Explicit stop: the source is no longer a candidate, so a snapshot with
    // more sources than seats still admits the new source without stealing.
    let clip = constant_clip(0.25, 64);
    let mut scene = SceneGraph::new(2);
    let stopped = spawn_source(&mut scene, "tone", 1, true);
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(stopped));
    assert!(runtime.stop_source(stopped).unwrap());
    assert!(!runtime.is_source_playing(stopped));
    let fresh = spawn_source(&mut scene, "tone", 200, true);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(fresh));
    assert!(!runtime.is_source_playing(stopped));
    assert!(runtime.deferred_sources().is_empty());
    assert_eq!(runtime.voice_evictions(), 0);

    // Finished one-shot: the mixer slot is released at clip end. The next
    // (over-capacity) sync may admit a newcomer into that free seat without
    // counting an eviction, and the consumed one-shot stays silent.
    let mut one_shot_scene = SceneGraph::new(2);
    let consumed = spawn_source(&mut one_shot_scene, "tone", 1, false);
    let mut one_shot_runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    let short = constant_clip(0.25, 2);
    sync_with_clip(&mut one_shot_runtime, &one_shot_scene, &short).unwrap();
    assert!(one_shot_runtime.is_source_playing(consumed));
    one_shot_runtime.render(&mut [[0.0; 2]; 2]);
    assert!(!one_shot_runtime.is_source_playing(consumed));
    let later = spawn_source(&mut one_shot_scene, "tone", 200, true);
    sync_with_clip(&mut one_shot_runtime, &one_shot_scene, &short).unwrap();
    assert!(one_shot_runtime.is_source_playing(later));
    assert!(!one_shot_runtime.is_source_playing(consumed));
    assert!(one_shot_runtime.deferred_sources().is_empty());
    assert_eq!(one_shot_runtime.voice_evictions(), 0);
    // The completed one-shot is consumed and is not restarted by resync.
    sync_with_clip(&mut one_shot_runtime, &one_shot_scene, &short).unwrap();
    assert!(!one_shot_runtime.is_source_playing(consumed));
    assert!(one_shot_runtime.deferred_sources().is_empty());
}

#[test]
fn over_capacity_first_sync_admits_the_best_priorities_and_retries_later() {
    let clip = constant_clip(0.2, 64);
    let mut scene = SceneGraph::new(4);
    let a = spawn_source(&mut scene, "tone", 100, true);
    let b = spawn_source(&mut scene, "tone", 20, true);
    let c = spawn_source(&mut scene, "tone", 10, true);
    let d = spawn_source(&mut scene, "tone", 30, true);
    let mut runtime = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    // Four authored sources, two voices: best priorities C (10) and B (20) win.
    assert!(runtime.is_source_playing(c));
    assert!(runtime.is_source_playing(b));
    assert!(!runtime.is_source_playing(a));
    assert!(!runtime.is_source_playing(d));
    assert_eq!(runtime.deferred_sources(), vec![a, d]);
    // No active voice was stolen; the others were never started.
    assert_eq!(runtime.voice_evictions(), 0);

    let mut out = [[0.0; 2]; 4];
    runtime.render(&mut out);
    let b_time = runtime.source_time(b).unwrap();
    let c_time = runtime.source_time(c).unwrap();
    assert!(b_time > 0.0 && c_time > 0.0);
    assert_eq!(runtime.source_time(a), None);
    assert_eq!(runtime.source_time(d), None);

    // Re-sync: the same two winners stay, the deferred pair does not churn.
    let b_voice = runtime.source_voice_id(b).unwrap();
    let c_voice = runtime.source_voice_id(c).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert_eq!(runtime.source_voice_id(b), Some(b_voice));
    assert_eq!(runtime.source_voice_id(c), Some(c_voice));
    assert_eq!(runtime.deferred_sources(), vec![a, d]);

    // Remove C: one seat frees up and the best deferred source (D = 30)
    // starts; A (100) stays queued.
    scene.remove_subtree(c).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(b));
    assert!(runtime.is_source_playing(d));
    assert!(!runtime.is_source_playing(a));
    assert_eq!(runtime.deferred_sources(), vec![a]);
    assert_eq!(runtime.voice_evictions(), 0);
}

#[test]
fn simultaneous_admission_keeps_the_best_set_without_transient_starts() {
    // Snapshot order is by NodeId (spawn order): C(30), B(20), A(10). A
    // sequential "start then steal" loop could leave C active after B was
    // evicted; simultaneous selection keeps the best capacity-sized set A, B
    // and never starts/stops a voice just to steal it in the same pass.
    let clip = constant_clip(0.25, 64);
    let mut scene = SceneGraph::new(3);
    let c = spawn_source(&mut scene, "tone", 30, true);
    let b = spawn_source(&mut scene, "tone", 20, true);
    let a = spawn_source(&mut scene, "tone", 10, true);
    let mut runtime = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(a));
    assert!(runtime.is_source_playing(b));
    assert!(!runtime.is_source_playing(c));
    assert_eq!(runtime.deferred_sources(), vec![c]);
    assert_eq!(runtime.voice_evictions(), 0);

    // The deferred C (newer but worse priority) cannot displace A or B.
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(a));
    assert!(runtime.is_source_playing(b));
    assert_eq!(runtime.deferred_sources(), vec![c]);
    assert_eq!(runtime.voice_evictions(), 0);
}

#[test]
fn stop_and_control_after_a_steal_target_the_new_voice_and_readmit_old() {
    let clip = constant_clip(0.25, 64);
    let mut scene = SceneGraph::new(2);
    let low = spawn_source(&mut scene, "tone", 100, true);
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    runtime.render(&mut [[0.0; 2]; 8]);
    let low_voice = runtime.source_voice_id(low).unwrap();
    assert!(runtime.source_time(low).unwrap() > 0.0);

    let high = spawn_source(&mut scene, "tone", 10, true);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(high));
    assert!(!runtime.is_source_playing(low));
    let high_voice = runtime.source_voice_id(high).unwrap();
    assert_ne!(high_voice, low_voice);
    assert!(runtime.mixer.voice_time(low_voice).is_none());
    assert!(runtime.mixer.voice_time(high_voice).is_some());
    // Stale victim handles are gone: lookups/controls for the victim find no
    // live voice, while the new voice accepts seek/pause/gain controls.
    assert_eq!(runtime.source_voice_id(low), None);
    assert_eq!(runtime.source_time(low), None);
    // A seek on the deferred victim is remembered as a pending seek (applied
    // when the victim is re-admitted) rather than failing for lack of a voice.
    assert!(runtime.seek_source(low, 0.0).unwrap());
    assert_eq!(runtime.source_time(low), Some(0.0));
    assert!(runtime.seek_source(high, 1.0 / f64::from(RATE)).unwrap());
    assert!(
        (runtime.source_time(high).unwrap() - 1.0 / f64::from(RATE)).abs() < 1e-9,
        "seek should target the new voice"
    );
    assert!(runtime.set_source_paused(high, true).unwrap());
    assert_eq!(runtime.source_paused(high), Some(true));
    assert!(runtime.set_source_paused(high, false).unwrap());
    assert!(runtime.set_source_gain(high, 0.5).unwrap());
    assert_eq!(runtime.source_gain(high), Some(0.5));

    // Stopping the new voice frees the seat; the next resync re-admits the
    // deferred old source (and does not restart the explicitly stopped one).
    assert!(runtime.stop_source(high).unwrap());
    assert!(!runtime.is_source_playing(high));
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(low));
    assert!(!runtime.is_source_playing(high));
    assert!(runtime.deferred_sources().is_empty());
    assert_eq!(runtime.source_time(low), Some(0.0));
}

#[test]
fn one_shot_reverb_tail_voice_can_be_stolen_mid_drain() {
    let mut scene = SceneGraph::new(2);
    let tailed = scene.spawn(None, Transform::default()).unwrap();
    let mut tail_source = source("tone", 100, false);
    tail_source.spatial = false;
    scene.insert_component(tailed, tail_source).unwrap();
    let filter = AudioReverbFilter {
        dry_level: 0.0,
        reflections_level: 0.0,
        reverb_level: 0.5,
        decay_time: 0.3,
        decay_hf_ratio: 1.0,
        ..AudioReverbFilter::default()
    };
    scene.insert_component(tailed, filter).unwrap();
    let short = constant_clip(0.25, 480);
    let mut runtime = SceneAudioRuntime::new(RATE, 1, 1).unwrap();
    sync_with_clip(&mut runtime, &scene, &short).unwrap();
    runtime.render(&mut [[0.0; 2]; 480]);
    // The one-shot clip ended, but the bounded reverb tail keeps the voice.
    assert!(runtime.is_source_playing(tailed));
    assert_eq!(
        runtime.source_reverb_filter(tailed),
        Some(filter.settings())
    );

    // A new higher-priority looping source steals the draining tail voice.
    let high = spawn_source(&mut scene, "tone", 10, true);
    sync_with_clip(&mut runtime, &scene, &short).unwrap();
    assert!(runtime.is_source_playing(high));
    assert!(!runtime.is_source_playing(tailed));
    assert_eq!(runtime.source_voice_id(tailed), None);
    assert_eq!(runtime.deferred_sources(), vec![tailed]);
    assert_eq!(runtime.voice_evictions(), 1);
    // The old tail voice was stopped cleanly: filter state is gone and the
    // mixer/render keeps working with only the new voice.
    assert_eq!(runtime.source_reverb_filter(tailed), None);
    let mut out = [[0.0; 2]; 32];
    runtime.render(&mut out);
    assert!(out.iter().flatten().all(|value| value.is_finite()));
    assert!(runtime.source_time(high).unwrap() > 0.0);
    assert_eq!(runtime.source_time(tailed), None);
}

#[test]
fn no_overflow_legacy_output_and_checkpoint_shape_stay_unchanged() {
    let clip = constant_clip(0.25, 32);
    let mut scene = SceneGraph::new(3);
    let a = spawn_source(&mut scene, "tone", 128, true);
    let b = spawn_source(&mut scene, "tone", 128, true);
    let mut runtime = SceneAudioRuntime::new(RATE, 3, 1).unwrap();
    assert_eq!(runtime.voice_capacity(), 3);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(a) && runtime.is_source_playing(b));
    assert_eq!(runtime.voice_evictions(), 0);
    assert!(runtime.deferred_sources().is_empty());

    // Headroom: both voices mix at the authored gain, equal priorities and
    // changed priorities apply in place without any eviction/restart.
    let mut out = [[0.0; 2]; 8];
    runtime.render(&mut out);
    for frame in &out {
        assert!((frame[0] - 0.5).abs() < 1e-6, "{frame:?}");
        assert!((frame[1] - 0.5).abs() < 1e-6, "{frame:?}");
    }
    let a_voice = runtime.source_voice_id(a).unwrap();
    scene
        .component_mut::<AudioSource>(a)
        .unwrap()
        .unwrap()
        .priority = 250;
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert_eq!(runtime.source_voice_id(a), Some(a_voice));
    assert!(runtime.is_source_playing(b));
    assert_eq!(runtime.voice_evictions(), 0);
    assert!(runtime.deferred_sources().is_empty());

    // Legacy no-steal checkpoint JSON must not grow any new fields.
    let identify = |node: NodeId| {
        if node == a {
            Some(ObjectId("a".into()))
        } else if node == b {
            Some(ObjectId("b".into()))
        } else {
            None
        }
    };
    let saved = runtime
        .checkpoint(identify, |_| Some("pcm".into()), 65_536)
        .unwrap();
    let json = saved.to_json(65_536).unwrap();
    for field in ["voice_evictions", "admission_order", "deferred"] {
        assert!(!json.contains(field), "legacy wire leaked {field}: {json}");
    }
    // The unchanged legacy wire still restores and continues bit-exactly.
    let reloaded = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
    let limits = SceneAudioCheckpointLimits {
        sample_rate: RATE,
        max_sources: 3,
        max_buses: 1,
        max_bytes: 65_536,
    };
    let restore_clip = clip.clone();
    let mut restored = reloaded
        .prepare(
            &scene,
            |id| match id.0.as_str() {
                "a" => Some(a),
                "b" => Some(b),
                _ => None,
            },
            |_| Some(restore_clip.clone()),
            limits,
        )
        .unwrap();
    let mut left = vec![[0.0; 2]; 16];
    let mut right = left.clone();
    runtime.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);
    assert!(restored.is_source_playing(a) && restored.is_source_playing(b));
    assert_eq!(restored.voice_evictions(), 0);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers stealing checkpoint wire fields, restore, resync and bit-exact continuation"
)]
fn checkpoint_roundtrips_stealing_deferred_state_and_continues_bit_exactly() {
    let clip = constant_clip(0.25, 64);
    let mut scene = SceneGraph::new(4);
    let a = spawn_source(&mut scene, "tone", 10, true);
    let b = spawn_source(&mut scene, "tone", 20, true);
    let mut runtime = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    // Start from a full, no-overflow pair, then add a better-priority source:
    // B is genuinely stolen (eviction counter 1) and kept as deferred.
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    let c = spawn_source(&mut scene, "tone", 15, true);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(a));
    assert!(runtime.is_source_playing(c));
    assert!(!runtime.is_source_playing(b));
    assert_eq!(runtime.deferred_sources(), vec![b]);
    assert_eq!(runtime.voice_evictions(), 1);
    runtime.render(&mut [[0.0; 2]; 8]);
    let a_time = runtime.source_time(a).unwrap();
    let c_time = runtime.source_time(c).unwrap();

    let saved = runtime
        .checkpoint(
            |node| object_id(node, a, b, c),
            |_| Some("pcm".into()),
            65_536,
        )
        .unwrap();
    let json = saved.to_json(65_536).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["voice_evictions"], 1, "{json}");
    let sources = value["sources"].as_array().unwrap();
    let entry = |owner: &str| {
        sources
            .iter()
            .find(|entry| entry["owner"] == owner)
            .unwrap()
    };
    // The stolen voice is absent from its source mapping and from the mixer.
    assert!(entry("b")["voice"].is_null(), "{json}");
    assert_eq!(entry("b")["deferred"], true, "{json}");
    assert!(entry("a")["voice"].is_u64(), "{json}");
    assert!(entry("c")["voice"].is_u64(), "{json}");
    assert!(entry("a").get("deferred").is_none(), "{json}");
    let voice_slots = value["mixer"]["voices"].as_array().unwrap();
    assert_eq!(
        voice_slots.iter().filter(|slot| !slot.is_null()).count(),
        2,
        "stolen slot must be released: {json}"
    );
    let live_serials: Vec<u64> = voice_slots
        .iter()
        .filter_map(|slot| slot["serial"].as_u64())
        .collect();
    assert!(!live_serials.is_empty());
    assert!(
        entry("a")["voice"]
            .as_u64()
            .is_some_and(|s| live_serials.contains(&s))
    );
    assert!(
        entry("c")["voice"]
            .as_u64()
            .is_some_and(|s| live_serials.contains(&s))
    );

    // Restore with host max_sources = voice capacity (2) even though the
    // checkpoint tracks three sources; only two hold voices.
    let limits = SceneAudioCheckpointLimits {
        sample_rate: RATE,
        max_sources: 2,
        max_buses: 1,
        max_bytes: 65_536,
    };
    let reloaded = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
    let restore_clip = clip.clone();
    let mut restored = reloaded
        .prepare(
            &scene,
            |id| match id.0.as_str() {
                "a" => Some(a),
                "b" => Some(b),
                "c" => Some(c),
                _ => None,
            },
            |_| Some(restore_clip.clone()),
            limits,
        )
        .unwrap();
    assert_eq!(restored.voice_evictions(), 1);
    assert_eq!(restored.deferred_sources(), vec![b]);
    assert!(restored.is_source_playing(a) && restored.is_source_playing(c));
    assert!(!restored.is_source_playing(b));
    assert_eq!(restored.source_time(a), Some(a_time));
    assert_eq!(restored.source_time(c), Some(c_time));
    assert_eq!(restored.source_priority(b), Some(20));
    let mut left = vec![[0.0; 2]; 16];
    let mut right = left.clone();
    runtime.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);

    // Identical resync stays identical and produces the same checkpoint wire.
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    sync_with_clip(&mut restored, &scene, &clip).unwrap();
    assert_eq!(restored.deferred_sources(), vec![b]);
    assert_eq!(restored.voice_evictions(), 1);
    let recheck = |runtime: &SceneAudioRuntime| {
        runtime
            .checkpoint(
                |node| object_id(node, a, b, c),
                |_| Some("pcm".into()),
                65_536,
            )
            .unwrap()
            .to_json(65_536)
            .unwrap()
    };
    assert_eq!(recheck(&runtime), recheck(&restored));
    let mut left = vec![[0.0; 2]; 8];
    let mut right = left.clone();
    runtime.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);

    // Removing the new source frees a seat: the deferred B is admitted by
    // both the continuous and restored runtimes, still bit-identically.
    scene.remove_subtree(c).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    sync_with_clip(&mut restored, &scene, &clip).unwrap();
    assert!(runtime.is_source_playing(b));
    assert!(restored.is_source_playing(b));
    assert_eq!(restored.deferred_sources(), Vec::<NodeId>::new());
    assert_eq!(restored.voice_evictions(), 1);
    assert_eq!(recheck(&runtime), recheck(&restored));
    let mut left = vec![[0.0; 2]; 16];
    let mut right = left.clone();
    runtime.render(&mut left);
    restored.render(&mut right);
    assert_eq!(left, right);
}

#[test]
fn paused_priority_tie_is_reclaimed_before_an_audible_equal_priority_voice() {
    let clip = constant_clip(0.25, 64);
    let mut scene = SceneGraph::new(3);
    let a = spawn_source(&mut scene, "tone", 128, true);
    let b = spawn_source(&mut scene, "tone", 128, true);
    let mut runtime = SceneAudioRuntime::new(RATE, 2, 1).unwrap();
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(runtime.set_source_paused(a, true).unwrap());
    // Equal priority with a paused A and a new audible C: the paused voice is
    // reclaimed first (it is "free" capacity), not the audible B.
    let c = spawn_source(&mut scene, "tone", 128, true);
    sync_with_clip(&mut runtime, &scene, &clip).unwrap();
    assert!(!runtime.is_source_playing(a));
    assert!(runtime.is_source_playing(b));
    assert!(runtime.is_source_playing(c));
    assert_eq!(runtime.deferred_sources(), vec![a]);
    assert_eq!(runtime.voice_evictions(), 1);
}
