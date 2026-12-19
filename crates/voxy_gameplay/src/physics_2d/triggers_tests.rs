//! Tests for the 2D trigger component, exact SAT sampling, pair cap,
//! deterministic event ordering and checkpoint continuation.
use super::*;
use glam::{Quat, Vec3};
use voxy_scene::{
    NodeId, ObjectId, SceneCheckpointView, SceneGraph, Transform, TriggerEvent, TriggerPhase,
};

fn rigid(size: [f32; 2]) -> RigidBody2D {
    RigidBody2D {
        size,
        mass: 1.0,
        restitution: 0.0,
        friction: 0.5,
    }
}

fn spawn_trigger(scene: &mut SceneGraph, center: [f32; 2], half_extents: [f32; 2]) -> NodeId {
    spawn_trigger_at(scene, center, 0.0, [1.0, 1.0], half_extents, true)
}

fn spawn_trigger_at(
    scene: &mut SceneGraph,
    center: [f32; 2],
    angle: f32,
    scale: [f32; 2],
    half_extents: [f32; 2],
    enabled: bool,
) -> NodeId {
    let mut local = body_transform_2d_oriented(center, angle);
    local.scale = Vec3::new(scale[0], scale[1], 1.0);
    let node = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            node,
            BoxTrigger2D {
                half_extents,
                enabled,
            },
        )
        .unwrap();
    node
}

fn spawn_body(scene: &mut SceneGraph, center: [f32; 2], size: [f32; 2]) -> NodeId {
    spawn_body_oriented(scene, center, 0.0, size)
}

fn spawn_body_oriented(
    scene: &mut SceneGraph,
    center: [f32; 2],
    angle: f32,
    size: [f32; 2],
) -> NodeId {
    let node = scene
        .spawn(None, body_transform_2d_oriented(center, angle))
        .unwrap();
    scene.insert_component(node, rigid(size)).unwrap();
    node
}

fn set_position(scene: &mut SceneGraph, node: NodeId, center: [f32; 2]) {
    let mut local = scene.local(node).unwrap();
    local.translation.x = center[0];
    local.translation.y = center[1];
    scene.set_local(node, local).unwrap();
}

fn set_angle(scene: &mut SceneGraph, node: NodeId, angle: f32) {
    let mut local = scene.local(node).unwrap();
    local.rotation = Quat::from_rotation_z(angle);
    scene.set_local(node, local).unwrap();
}

fn set_scale(scene: &mut SceneGraph, node: NodeId, scale: [f32; 2]) {
    let mut local = scene.local(node).unwrap();
    local.scale = Vec3::new(scale[0], scale[1], 1.0);
    scene.set_local(node, local).unwrap();
}

fn set_enabled(scene: &mut SceneGraph, node: NodeId, enabled: bool) {
    let descriptor = *scene.component::<BoxTrigger2D>(node).unwrap().unwrap();
    scene
        .insert_component(
            node,
            BoxTrigger2D {
                enabled,
                ..descriptor
            },
        )
        .unwrap();
}

fn enter(trigger: NodeId, collider: NodeId) -> TriggerEvent {
    TriggerEvent {
        trigger,
        collider,
        phase: TriggerPhase::Enter,
    }
}

fn exit(trigger: NodeId, collider: NodeId) -> TriggerEvent {
    TriggerEvent {
        trigger,
        collider,
        phase: TriggerPhase::Exit,
    }
}

fn checkpoint_view<'a>(
    graph: &'a SceneGraph,
    bindings: &[(&str, NodeId)],
) -> SceneCheckpointView<'a> {
    SceneCheckpointView::new(
        graph,
        bindings
            .iter()
            .map(|(id, node)| (ObjectId((*id).to_owned()), *node)),
    )
    .unwrap()
}

#[test]
fn box_trigger_2d_serde_defaults_unknown_fields_and_validation() {
    let enabled: BoxTrigger2D = serde_json::from_str(r#"{"half_extents":[0.5,2.0]}"#).unwrap();
    assert_eq!(
        enabled,
        BoxTrigger2D {
            half_extents: [0.5, 2.0],
            enabled: true,
        }
    );
    assert!(enabled.valid());

    let disabled: BoxTrigger2D =
        serde_json::from_str(r#"{"half_extents":[1.5,0.25],"enabled":false}"#).unwrap();
    assert!(!disabled.enabled);
    assert!(disabled.valid());
    assert_eq!(
        serde_json::to_value(disabled).unwrap(),
        serde_json::json!({"half_extents": [1.5, 0.25], "enabled": false})
    );
    assert_eq!(
        serde_json::from_value::<BoxTrigger2D>(serde_json::to_value(disabled).unwrap()).unwrap(),
        disabled
    );

    for bad in [
        r#"{"half_extents":[1.0,1.0],"extra":1}"#,
        r#"{"enabled":true}"#,
        r#"{"half_extents":[1.0]}"#,
        r#"{"half_extents":[1.0,1.0],"enabled":1}"#,
        r#"{"half_extents":[1.0,1.0],"enabled":null}"#,
        "null",
    ] {
        assert!(
            serde_json::from_str::<BoxTrigger2D>(bad).is_err(),
            "accepted {bad}"
        );
    }

    for bad in [
        [0.0, 1.0],
        [1.0, 0.0],
        [-1.0, 1.0],
        [1.0, -0.5],
        [f32::NAN, 1.0],
        [1.0, f32::INFINITY],
        [f32::NEG_INFINITY, 1.0],
    ] {
        assert!(
            !BoxTrigger2D {
                half_extents: bad,
                enabled: true,
            }
            .valid(),
            "accepted {bad:?}"
        );
    }
    assert!(
        BoxTrigger2D {
            half_extents: [f32::MIN_POSITIVE, 1.0],
            enabled: false,
        }
        .valid()
    );
}

#[test]
fn validation_rejects_bad_descriptors_and_geometry_even_when_inactive() {
    // A valid inactive trigger passes authoring validation and is not sampled.
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    scene.set_active(trigger, false).unwrap();
    assert!(validate_box_triggers_2d(&scene).is_ok());
    assert!(crate::validate_game_descriptors(&scene, 8).is_ok());
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(tracker.update(&scene).unwrap().is_empty());

    // Invalid descriptor values are rejected while the node stays inactive.
    scene
        .insert_component(
            trigger,
            BoxTrigger2D {
                half_extents: [0.0, 1.0],
                enabled: true,
            },
        )
        .unwrap();
    let error = Scene2dTriggerTracker::new(&scene, 8).unwrap_err();
    assert!(error.to_string().contains("box-trigger-2d"), "{error}");
    assert!(crate::validate_game_descriptors(&scene, 8).is_err());
    assert!(tracker.update(&scene).is_err());

    // Parented triggers are rejected even while inactive.
    let mut scene = SceneGraph::new(3);
    let parent = scene.spawn(None, Transform::default()).unwrap();
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    scene.reparent(trigger, Some(parent)).unwrap();
    scene.set_active(trigger, false).unwrap();
    assert!(validate_box_triggers_2d(&scene).is_err());
    assert!(Scene2dTriggerTracker::new(&scene, 8).is_err());
    assert!(crate::validate_game_descriptors(&scene, 8).is_err());

    // Non-planar rotations are rejected even while inactive.
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let mut local = scene.local(trigger).unwrap();
    local.rotation = Quat::from_rotation_x(0.5);
    scene.set_local(trigger, local).unwrap();
    scene.set_active(trigger, false).unwrap();
    assert!(validate_box_triggers_2d(&scene).is_err());
    assert!(Scene2dTriggerTracker::new(&scene, 8).is_err());

    // Zero or negative scale is rejected even while inactive.
    for bad_scale in [[0.0, 1.0], [1.0, 0.0], [-1.0, 1.0]] {
        let mut scene = SceneGraph::new(2);
        let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
        set_scale(&mut scene, trigger, bad_scale);
        scene.set_active(trigger, false).unwrap();
        assert!(validate_box_triggers_2d(&scene).is_err(), "{bad_scale:?}");
        assert!(Scene2dTriggerTracker::new(&scene, 8).is_err());
    }

    // A trigger sharing its node with a dynamic or static 2D body is rejected
    // even when inactive.
    let mut scene = SceneGraph::new(1);
    let node = spawn_body(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    scene
        .insert_component(
            node,
            BoxTrigger2D {
                half_extents: [1.0, 1.0],
                enabled: true,
            },
        )
        .unwrap();
    scene.set_active(node, false).unwrap();
    let error = Scene2dTriggerTracker::new(&scene, 8).unwrap_err();
    assert!(error.to_string().contains("share a node"), "{error}");
    assert!(crate::validate_game_descriptors(&scene, 8).is_err());

    let mut scene = SceneGraph::new(1);
    let node = scene.spawn(None, body_transform_2d([0.0; 2])).unwrap();
    scene
        .insert_component(
            node,
            StaticBody2D {
                size: [1.0, 1.0],
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    scene
        .insert_component(
            node,
            BoxTrigger2D {
                half_extents: [1.0, 1.0],
                enabled: true,
            },
        )
        .unwrap();
    scene.set_active(node, false).unwrap();
    assert!(Scene2dTriggerTracker::new(&scene, 8).is_err());
    assert!(crate::validate_game_descriptors(&scene, 8).is_err());

    // Invalid dynamic body descriptors are rejected by the same sample path.
    let mut scene = SceneGraph::new(1);
    let node = scene.spawn(None, body_transform_2d([0.0; 2])).unwrap();
    scene.insert_component(node, rigid([0.0, 1.0])).unwrap();
    assert!(Scene2dTriggerTracker::new(&scene, 8).is_err());
    assert!(crate::validate_game_descriptors(&scene, 8).is_err());
}

#[test]
fn trigger_count_is_bounded() {
    let mut scene = SceneGraph::new(MAX_TRIGGERS_2D + 1);
    for index in 0..=MAX_TRIGGERS_2D {
        spawn_trigger(&mut scene, [index as f32 * 4.0, 0.0], [0.1, 0.1]);
    }
    assert!(validate_box_triggers_2d(&scene).is_err());
    assert!(Scene2dTriggerTracker::new(&scene, 8).is_err());
}

#[test]
fn validation_failure_preserves_previous_pairs_and_recovers() {
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let body = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    scene
        .insert_component(
            trigger,
            BoxTrigger2D {
                half_extents: [0.0, 1.0],
                enabled: true,
            },
        )
        .unwrap();
    assert!(tracker.update(&scene).is_err());
    assert_eq!(tracker.pairs().collect::<Vec<_>>(), [(trigger, body)]);

    scene
        .insert_component(
            trigger,
            BoxTrigger2D {
                half_extents: [1.0, 1.0],
                enabled: true,
            },
        )
        .unwrap();
    assert!(tracker.update(&scene).unwrap().is_empty());
    assert!(tracker.contains(trigger, body));

    let mut local = scene.local(trigger).unwrap();
    local.rotation = Quat::from_rotation_x(0.5);
    scene.set_local(trigger, local).unwrap();
    assert!(tracker.update(&scene).is_err());
    assert!(tracker.contains(trigger, body));

    set_angle(&mut scene, trigger, 0.0);
    assert!(tracker.update(&scene).unwrap().is_empty());
    assert!(tracker.contains(trigger, body));
}

#[test]
fn enter_stay_touch_and_exit_on_separation() {
    let mut scene = SceneGraph::new(3);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let body = spawn_body(&mut scene, [0.5, 0.0], [0.5, 0.5]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(tracker.is_empty());
    assert!(tracker.pairs().next().is_none());

    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
    assert!(tracker.contains(trigger, body));
    assert_eq!(tracker.len(), 1);
    assert_eq!(tracker.pairs().collect::<Vec<_>>(), [(trigger, body)]);
    assert!(tracker.update(&scene).unwrap().is_empty());

    // Touching edges still count as overlap (closed boxes).
    set_position(&mut scene, body, [1.25, 0.0]);
    assert!(tracker.update(&scene).unwrap().is_empty());
    assert!(tracker.contains(trigger, body));

    // One hundredth of a unit of separation exits.
    set_position(&mut scene, body, [1.30, 0.0]);
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);
    assert!(tracker.is_empty());
    assert!(tracker.update(&scene).unwrap().is_empty());

    set_position(&mut scene, body, [0.0, 0.75]);
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
}

#[test]
fn disabled_or_inactive_trigger_emits_exit_and_does_not_reenter() {
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let body = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    set_enabled(&mut scene, trigger, false);
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);
    assert!(tracker.update(&scene).unwrap().is_empty());

    set_enabled(&mut scene, trigger, true);
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    scene.set_active(trigger, false).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);
    assert!(tracker.update(&scene).unwrap().is_empty());

    scene.set_active(trigger, true).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    // A trigger that is disabled from the start is never sampled.
    set_enabled(&mut scene, trigger, false);
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);
    let mut fresh = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(fresh.update(&scene).unwrap().is_empty());
    assert!(fresh.is_empty());
}

#[test]
fn inactive_or_removed_body_emits_exit_with_the_old_handle() {
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let body = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    scene.set_active(body, false).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);
    assert!(tracker.update(&scene).unwrap().is_empty());

    scene.set_active(body, true).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    scene.remove_subtree(body).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);
    assert!(tracker.is_empty());
    assert!(tracker.update(&scene).unwrap().is_empty());

    // A body that is inactive from the start is not sampled at all.
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let body = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    scene.set_active(body, false).unwrap();
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(tracker.update(&scene).unwrap().is_empty());
    scene.set_active(body, true).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
}

#[test]
fn removed_trigger_emits_exit_with_old_handle_and_a_replacement_enters() {
    let mut scene = SceneGraph::new(3);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let body = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    scene.remove_subtree(trigger).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);
    assert!(tracker.update(&scene).unwrap().is_empty());

    let replacement = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    assert_ne!(replacement, trigger);
    assert_eq!(tracker.update(&scene).unwrap(), [enter(replacement, body)]);
}

#[test]
fn trigger_translation_moves_the_overlap() {
    let mut scene = SceneGraph::new(2);
    let body = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let trigger = spawn_trigger(&mut scene, [3.0, 0.0], [1.0, 1.0]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(tracker.update(&scene).unwrap().is_empty());

    set_position(&mut scene, trigger, [0.5, 0.0]);
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    set_position(&mut scene, trigger, [1.30, 0.0]);
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);
    assert!(tracker.update(&scene).unwrap().is_empty());
}

#[test]
fn trigger_rotation_changes_overlap_exactly() {
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [2.0, 0.25]);
    let body = spawn_body(&mut scene, [1.2, 0.8], [0.5, 0.5]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(tracker.update(&scene).unwrap().is_empty());

    set_angle(&mut scene, trigger, std::f32::consts::FRAC_PI_4);
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
    assert!(tracker.update(&scene).unwrap().is_empty());

    set_angle(&mut scene, trigger, 0.0);
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);

    // The opposite diagonal rotation points away from the body.
    set_angle(&mut scene, trigger, -std::f32::consts::FRAC_PI_4);
    assert!(tracker.update(&scene).unwrap().is_empty());
}

#[test]
fn trigger_scale_multiplies_half_extents_per_axis() {
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let body = spawn_body(&mut scene, [1.25, 0.0], [0.5, 0.5]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(tracker.update(&scene).unwrap().is_empty());

    set_scale(&mut scene, trigger, [2.5, 1.0]); // x half 1.25 overlaps [1.0, 1.5]
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    set_scale(&mut scene, trigger, [2.0, 1.0]); // x half 1.0, exact touch
    assert!(tracker.update(&scene).unwrap().is_empty());
    assert!(tracker.contains(trigger, body));

    set_scale(&mut scene, trigger, [1.9, 1.0]); // x half 0.95 separates
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);

    // The Y scale multiplies the Y half extent independently.
    set_position(&mut scene, body, [1.0, 0.4]);
    set_scale(&mut scene, trigger, [2.5, 1.0]);
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
    set_scale(&mut scene, trigger, [2.5, 0.2]); // y half 0.1, body bottom 0.15
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);
}

#[test]
fn body_translation_and_rotation_change_overlap() {
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let body = spawn_body(&mut scene, [3.0, 0.0], [0.5, 0.5]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(tracker.update(&scene).unwrap().is_empty());

    set_position(&mut scene, body, [0.9, 0.0]);
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
    set_position(&mut scene, body, [2.0, 0.0]);
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);

    // At zero rotation the body's vertical bounds miss the trigger; after a
    // 45-degree rotation one of its corners enters the trigger.
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 0.3]);
    let body = spawn_body_oriented(&mut scene, [0.9, 0.85], 0.0, [1.2, 0.4]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(tracker.update(&scene).unwrap().is_empty());
    set_angle(&mut scene, body, std::f32::consts::FRAC_PI_4);
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
    set_angle(&mut scene, body, 0.0);
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);
}

#[test]
fn multiple_triggers_and_bodies_are_deterministic_with_exits_before_enters() {
    let mut scene = SceneGraph::new(5);
    let trigger_a = spawn_trigger(&mut scene, [-1.0, 0.0], [1.0, 1.0]);
    let trigger_b = spawn_trigger(&mut scene, [1.0, 0.0], [1.0, 1.0]);
    let body_a = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let body_b = spawn_body(&mut scene, [10.0, 10.0], [0.5, 0.5]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    let mut mirror = Scene2dTriggerTracker::new(&scene, 8).unwrap();

    let first = tracker.update(&scene).unwrap();
    assert_eq!(first, [enter(trigger_a, body_a), enter(trigger_b, body_a)]);
    assert_eq!(first, mirror.update(&scene).unwrap());
    assert_eq!(
        tracker.pairs().collect::<Vec<_>>(),
        mirror.pairs().collect::<Vec<_>>()
    );

    // Swap which body is inside: sorted exits first, then sorted enters.
    set_position(&mut scene, body_a, [10.0, 10.0]);
    set_position(&mut scene, body_b, [0.0, 0.0]);
    let expected = [
        exit(trigger_a, body_a),
        exit(trigger_b, body_a),
        enter(trigger_a, body_b),
        enter(trigger_b, body_b),
    ];
    let events = tracker.update(&scene).unwrap();
    assert_eq!(events, expected);
    assert_eq!(events, mirror.update(&scene).unwrap());
    let pairs = tracker.pairs().collect::<Vec<_>>();
    assert_eq!(pairs, [(trigger_a, body_b), (trigger_b, body_b)]);
    assert_eq!(pairs, mirror.pairs().collect::<Vec<_>>());
    assert!(tracker.update(&scene).unwrap().is_empty());
    assert!(mirror.update(&scene).unwrap().is_empty());
}

#[test]
fn max_pairs_is_a_cap_and_failed_updates_leave_pairs_unchanged() {
    let mut scene = SceneGraph::new(3);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let body_a = spawn_body(&mut scene, [-0.25, 0.0], [0.5, 0.5]);
    let body_b = spawn_body(&mut scene, [0.25, 0.0], [0.5, 0.5]);

    let mut tracker = Scene2dTriggerTracker::new(&scene, 1).unwrap();
    assert!(
        tracker
            .update(&scene)
            .unwrap_err()
            .to_string()
            .contains("capacity")
    );
    assert!(tracker.is_empty());

    let mut tracker = Scene2dTriggerTracker::new(&scene, 2).unwrap();
    assert_eq!(
        tracker.update(&scene).unwrap(),
        [enter(trigger, body_a), enter(trigger, body_b)]
    );
    assert_eq!(tracker.len(), 2);
    assert_eq!(tracker.max_pairs(), 2);

    // With cap 1 an extra overlap fails without disturbing the existing pair.
    set_position(&mut scene, body_b, [8.0, 0.0]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 1).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body_a)]);
    let before = tracker.pairs().collect::<Vec<_>>();
    assert_eq!(before, [(trigger, body_a)]);

    set_position(&mut scene, body_b, [0.25, 0.0]);
    assert!(
        tracker
            .update(&scene)
            .unwrap_err()
            .to_string()
            .contains("capacity")
    );
    assert_eq!(tracker.pairs().collect::<Vec<_>>(), before);
    assert!(
        tracker
            .update(&scene)
            .unwrap_err()
            .to_string()
            .contains("capacity")
    );

    set_position(&mut scene, body_b, [8.0, 0.0]);
    assert!(tracker.update(&scene).unwrap().is_empty());
    assert_eq!(tracker.pairs().collect::<Vec<_>>(), before);

    assert!(Scene2dTriggerTracker::new(&scene, MAX_TRIGGER_PAIRS_2D + 1).is_err());

    let empty = SceneGraph::new(1);
    let mut zero = Scene2dTriggerTracker::new(&empty, 0).unwrap();
    assert!(zero.update(&empty).unwrap().is_empty());

    let mut scene = SceneGraph::new(2);
    spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let mut zero = Scene2dTriggerTracker::new(&scene, 0).unwrap();
    assert!(
        zero.update(&scene)
            .unwrap_err()
            .to_string()
            .contains("capacity")
    );
    assert!(zero.is_empty());
}

#[test]
fn checkpoint_roundtrips_and_restore_continues_without_reenter() {
    let mut scene = SceneGraph::new(3);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let inside = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let outside = spawn_body(&mut scene, [5.0, 0.0], [0.5, 0.5]);
    let bindings = [
        ("trigger", trigger),
        ("inside", inside),
        ("outside", outside),
    ];
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, inside)]);

    let checkpoint = tracker
        .checkpoint(&checkpoint_view(&scene, &bindings))
        .unwrap();
    assert_eq!(checkpoint.version, 1);
    assert_eq!(
        checkpoint.pairs,
        [[ObjectId("trigger".into()), ObjectId("inside".into())]]
    );
    let json = serde_json::to_string(&checkpoint).unwrap();
    assert_eq!(json, r#"{"version":1,"pairs":[["trigger","inside"]]}"#);
    let decoded: Scene2dTriggerCheckpoint = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, checkpoint);

    let mut resumed = Scene2dTriggerTracker::from_checkpoint(
        &checkpoint_view(&scene, &bindings),
        Some(&decoded),
        8,
    )
    .unwrap();
    assert!(resumed.contains(trigger, inside));
    assert_eq!(resumed.pairs().collect::<Vec<_>>(), [(trigger, inside)]);
    assert!(resumed.update(&scene).unwrap().is_empty());

    // The restored inside pair exits; the outside body enters.
    set_position(&mut scene, inside, [5.0, 0.0]);
    set_position(&mut scene, outside, [0.0, 0.0]);
    assert_eq!(
        resumed.update(&scene).unwrap(),
        [exit(trigger, inside), enter(trigger, outside)]
    );
    assert_eq!(resumed.pairs().collect::<Vec<_>>(), [(trigger, outside)]);
    assert!(resumed.update(&scene).unwrap().is_empty());

    set_position(&mut scene, outside, [5.0, 0.0]);
    assert_eq!(resumed.update(&scene).unwrap(), [exit(trigger, outside)]);
    let empty = resumed
        .checkpoint(&checkpoint_view(&scene, &bindings))
        .unwrap();
    assert_eq!(
        empty,
        Scene2dTriggerCheckpoint {
            version: 1,
            pairs: Vec::new(),
        }
    );
    assert_eq!(
        serde_json::to_string(&empty).unwrap(),
        r#"{"version":1,"pairs":[]}"#
    );
}

#[test]
fn absent_or_empty_checkpoint_is_legacy_empty_state() {
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let body = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let view = checkpoint_view(&scene, &[("trigger", trigger), ("body", body)]);

    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
    tracker.restore(&view, None).unwrap();
    assert!(tracker.is_empty());
    // Legacy absent state starts fresh and reports the current overlap.
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    // A minimal version-only legacy checkpoint is an empty pair set.
    let minimal: Scene2dTriggerCheckpoint = serde_json::from_str(r#"{"version":1}"#).unwrap();
    assert_eq!(
        minimal,
        Scene2dTriggerCheckpoint {
            version: 1,
            pairs: Vec::new(),
        }
    );
    let mut resumed = Scene2dTriggerTracker::from_checkpoint(&view, Some(&minimal), 8).unwrap();
    assert!(resumed.is_empty());
    assert_eq!(resumed.update(&scene).unwrap(), [enter(trigger, body)]);
    assert!(tracker.update(&scene).unwrap().is_empty());

    // restore(None) clears an existing pair set too.
    tracker.restore(&view, None).unwrap();
    assert!(tracker.is_empty());
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
}

#[test]
fn checkpoint_keeps_retired_identities_for_a_pending_exit() {
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let body = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let view = checkpoint_view(&scene, &[("trigger", trigger), ("body", body)]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
    let entered = tracker.checkpoint(&view).unwrap();

    scene.remove_subtree(body).unwrap();
    assert!(scene.local(body).is_err());
    // The removed handle no longer resolves live, but its reserved identity
    // can still encode the pair while the exit is pending.
    let retired_view = checkpoint_view(&scene, &[("trigger", trigger), ("body", body)]);
    let pending = tracker.checkpoint(&retired_view).unwrap();
    assert_eq!(pending, entered);

    // A view without the retired identity cannot encode the pending pair.
    let live_only = checkpoint_view(&scene, &[("trigger", trigger)]);
    assert!(tracker.checkpoint(&live_only).is_err());

    // Restoring the pending pair delivers exactly one exit with the old handle.
    let mut resumed =
        Scene2dTriggerTracker::from_checkpoint(&retired_view, Some(&pending), 8).unwrap();
    assert!(resumed.contains(trigger, body));
    assert_eq!(resumed.update(&scene).unwrap(), [exit(trigger, body)]);
    assert!(resumed.is_empty());
    assert!(resumed.update(&scene).unwrap().is_empty());

    // The still-live tracker emits the same retired exit.
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);
    assert!(tracker.is_empty());
    assert_eq!(
        tracker.checkpoint(&retired_view).unwrap().pairs,
        Vec::<[ObjectId; 2]>::new()
    );
}

#[test]
fn tampered_checkpoints_are_rejected_without_changing_pairs() {
    let mut scene = SceneGraph::new(4);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let inside = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let outside = spawn_body(&mut scene, [5.0, 0.0], [0.5, 0.5]);
    let second_trigger = spawn_trigger(&mut scene, [8.0, 0.0], [1.0, 1.0]);
    let view = checkpoint_view(
        &scene,
        &[
            ("trigger", trigger),
            ("inside", inside),
            ("outside", outside),
            ("second-trigger", second_trigger),
        ],
    );
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, inside)]);
    let before = tracker.pairs().collect::<Vec<_>>();
    assert_eq!(before, [(trigger, inside)]);

    let pair = |a: &str, b: &str| [ObjectId(a.into()), ObjectId(b.into())];
    let bad = [
        Scene2dTriggerCheckpoint {
            version: 0,
            pairs: vec![pair("trigger", "inside")],
        },
        Scene2dTriggerCheckpoint {
            version: 2,
            pairs: vec![pair("trigger", "inside")],
        },
        Scene2dTriggerCheckpoint {
            version: 1,
            pairs: vec![pair("trigger", "ghost")],
        },
        Scene2dTriggerCheckpoint {
            version: 1,
            pairs: vec![pair("ghost", "inside")],
        },
        Scene2dTriggerCheckpoint {
            version: 1,
            pairs: vec![pair("trigger", "trigger")],
        },
        Scene2dTriggerCheckpoint {
            version: 1,
            pairs: vec![pair("trigger", "inside"), pair("trigger", "inside")],
        },
    ];
    for checkpoint in &bad {
        assert!(
            tracker.restore(&view, Some(checkpoint)).is_err(),
            "accepted {checkpoint:?}"
        );
        assert_eq!(tracker.pairs().collect::<Vec<_>>(), before);
    }
    assert!(tracker.update(&scene).unwrap().is_empty());
    assert_eq!(tracker.pairs().collect::<Vec<_>>(), before);

    // Pairs above the tracker's capacity are rejected.
    let mut tight = Scene2dTriggerTracker::new(&scene, 1).unwrap();
    let too_many = Scene2dTriggerCheckpoint {
        version: 1,
        pairs: vec![pair("trigger", "inside"), pair("trigger", "outside")],
    };
    assert!(tight.restore(&view, Some(&too_many)).is_err());
    assert!(tight.is_empty());

    // Malformed wire JSON is rejected before restore.
    for json in [
        r#"{"version":1,"pairs":[["trigger","inside"]],"extra":0}"#,
        r#"{"pairs":[["trigger","inside"]]}"#,
        r#"{"version":1,"pairs":[["trigger"]]}"#,
        r#"{"version":1,"pairs":[["trigger","inside","extra"]]}"#,
        r#"{"version":1,"pairs":"trigger"}"#,
        r#"{"version":1,"pairs":[["trigger",1]]}"#,
    ] {
        assert!(
            serde_json::from_str::<Scene2dTriggerCheckpoint>(json).is_err(),
            "accepted {json}"
        );
    }

    // A valid checkpoint for the same scene still restores and continues.
    let valid = Scene2dTriggerCheckpoint {
        version: 1,
        pairs: vec![pair("trigger", "inside")],
    };
    let mut restored = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    restored.restore(&view, Some(&valid)).unwrap();
    assert_eq!(restored.pairs().collect::<Vec<_>>(), before);
    assert!(restored.update(&scene).unwrap().is_empty());
    set_position(&mut scene, inside, [5.0, 0.0]);
    assert_eq!(restored.update(&scene).unwrap(), [exit(trigger, inside)]);
}

#[test]
fn tracker_scene_identity_is_enforced_for_update_checkpoint_and_restore() {
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let body = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    let view = checkpoint_view(&scene, &[("trigger", trigger), ("body", body)]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    let mut foreign = SceneGraph::new(1);
    let foreign_trigger = spawn_trigger(&mut foreign, [0.0, 0.0], [1.0, 1.0]);
    let foreign_view = checkpoint_view(&foreign, &[("foreign-trigger", foreign_trigger)]);
    assert!(tracker.update(&foreign).is_err());
    assert!(tracker.checkpoint(&foreign_view).is_err());
    assert!(tracker.restore(&foreign_view, None).is_err());
    assert!(
        tracker
            .restore(
                &foreign_view,
                Some(&Scene2dTriggerCheckpoint {
                    version: 1,
                    pairs: Vec::new(),
                })
            )
            .is_err()
    );
    assert_eq!(tracker.pairs().collect::<Vec<_>>(), [(trigger, body)]);
    assert!(tracker.update(&scene).unwrap().is_empty());

    // A view from the same scene still works.
    let checkpoint = tracker.checkpoint(&view).unwrap();
    let mut other = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    other.restore(&view, Some(&checkpoint)).unwrap();
    assert!(other.contains(trigger, body));
}

#[test]
fn empty_scenes_static_bodies_and_clear_behave_as_documented() {
    let empty = SceneGraph::new(1);
    let empty_view = checkpoint_view(&empty, &[]);
    let mut tracker = Scene2dTriggerTracker::new(&empty, 8).unwrap();
    assert!(tracker.update(&empty).unwrap().is_empty());
    assert_eq!(
        tracker.checkpoint(&empty_view).unwrap(),
        Scene2dTriggerCheckpoint {
            version: 1,
            pairs: Vec::new(),
        }
    );
    tracker.restore(&empty_view, None).unwrap();
    assert!(tracker.pairs().next().is_none());

    let mut scene = SceneGraph::new(3);
    spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(tracker.update(&scene).unwrap().is_empty());

    let mut body_only = SceneGraph::new(1);
    spawn_body(&mut body_only, [0.0, 0.0], [0.5, 0.5]);
    let mut tracker = Scene2dTriggerTracker::new(&body_only, 8).unwrap();
    assert!(tracker.update(&body_only).unwrap().is_empty());

    // Static bodies are obstacles, not tracked trigger colliders.
    let mut scene = SceneGraph::new(3);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let wall = scene.spawn(None, body_transform_2d([0.0, 0.0])).unwrap();
    scene
        .insert_component(
            wall,
            StaticBody2D {
                size: [1.0, 1.0],
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(tracker.update(&scene).unwrap().is_empty());
    let body = spawn_body(&mut scene, [0.0, 0.0], [0.5, 0.5]);
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
    assert!(tracker.contains(trigger, body));
    assert!(!tracker.contains(wall, body));
    assert_eq!(tracker.pairs().collect::<Vec<_>>(), [(trigger, body)]);

    // clear() forgets pairs without emitting; the next update enters again.
    tracker.clear();
    assert!(tracker.is_empty());
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
}

#[test]
fn sat_overlap_uses_four_axes_not_aabb_bounds() {
    // The AABBs overlap, but the body's local Y axis separates the boxes:
    // an AABB-only test would wrongly report Enter here.
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [2.0, 0.2]);
    let body = spawn_body_oriented(
        &mut scene,
        [1.8, 0.8],
        std::f32::consts::FRAC_PI_4,
        [0.4, 2.0],
    );
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(tracker.update(&scene).unwrap().is_empty());
    set_angle(&mut scene, body, 0.0);
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    // A diagonal trigger overlaps a body that a zero-rotation trigger misses.
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.5, 0.25]);
    let body = spawn_body(&mut scene, [1.0, 1.0], [0.5, 0.5]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert!(tracker.update(&scene).unwrap().is_empty());
    set_angle(&mut scene, trigger, std::f32::consts::FRAC_PI_4);
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);

    // Exact corner touch counts as overlap; 0.001 separation exits.
    let mut scene = SceneGraph::new(2);
    let trigger = spawn_trigger(&mut scene, [0.0, 0.0], [1.0, 1.0]);
    let body = spawn_body(&mut scene, [1.5, 1.5], [1.0, 1.0]);
    let mut tracker = Scene2dTriggerTracker::new(&scene, 8).unwrap();
    assert_eq!(tracker.update(&scene).unwrap(), [enter(trigger, body)]);
    set_position(&mut scene, body, [1.501, 1.501]);
    assert_eq!(tracker.update(&scene).unwrap(), [exit(trigger, body)]);
}
