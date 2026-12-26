use super::*;
use crate::ui_scene::tests::element as base_element;
use crate::{UiCanvasGroup, UiElement};
use voxy_scene::Transform;

const VIEWPORT: [f32; 2] = [100.0, 100.0];

fn element(origin: [f32; 2], size: [f32; 2]) -> UiElement {
    let mut element = base_element(None);
    element.origin = origin;
    element.size = size;
    element
}

/// 100x100 scroll viewport. `tall` adds a second 200 px child starting at
/// y=200, which extends the scrollable vertical bounds to 0..=300; without
/// it the single 200 px child clamps the offset to 0..=100.
fn scroll_scene(
    inertia: bool,
    deceleration_rate: f32,
    tall: bool,
) -> (SceneGraph, NodeId, Vec<NodeId>) {
    let mut scene = SceneGraph::new(4);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(owner, element([0.0; 2], [1.0, 1.0]))
        .unwrap();
    scene
        .insert_component(
            owner,
            UiScroll {
                offset: [0.0; 2],
                zoom: 1.0,
                inertia,
                deceleration_rate,
                elasticity: 0.0,
            },
        )
        .unwrap();
    let first = scene.spawn(Some(owner), Transform::default()).unwrap();
    scene
        .insert_component(first, element([0.0; 2], [1.0, 2.0]))
        .unwrap();
    // The content child is scrolled by dragging its container; keep it out
    // of pointer hit regions so the press reaches the scrollable owner.
    scene
        .insert_component(
            first,
            UiCanvasGroup {
                blocks_raycasts: false,
                ..Default::default()
            },
        )
        .unwrap();
    let mut children = vec![first];
    if tall {
        let second = scene.spawn(Some(owner), Transform::default()).unwrap();
        scene
            .insert_component(second, element([0.0, 2.0], [1.0, 2.0]))
            .unwrap();
        scene
            .insert_component(
                second,
                UiCanvasGroup {
                    blocks_raycasts: false,
                    ..Default::default()
                },
            )
            .unwrap();
        children.push(second);
    }
    (scene, owner, children)
}

fn offset(scene: &SceneGraph, owner: NodeId) -> [f32; 2] {
    scene.component::<UiScroll>(owner).unwrap().unwrap().offset
}

/// Presses inside the 100x100 viewport, drags `delta_y` logical px
/// (positive reveals content below) and samples the drag velocity with
/// `dt`; the drag stays active.
fn drag(ui: &mut SceneUiRuntime, scene: &mut SceneGraph, delta_y: f32, dt: f32) {
    ui.pointer_move(Some([50.0, 70.0]));
    assert!(ui.pointer_press().unwrap());
    assert!(ui.scroll_drag_active());
    ui.pointer_move(Some([50.0, 70.0 - delta_y]));
    assert!(ui.drag_scroll(scene).unwrap());
    assert!(!ui.advance_scroll_inertia(scene, dt).unwrap());
}

/// A released flick with `delta_y` logical px applied over 0.1 s, so the
/// sampled offset velocity is `delta_y / 0.1` px/s. With `dt * 10 >= 1`
/// the Unity velocity smoothing adopts the sample exactly.
fn released_flick(tall: bool, delta_y: f32) -> (SceneGraph, NodeId, SceneUiRuntime) {
    let (mut scene, owner, _) = scroll_scene(true, 0.135, tall);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, delta_y, 0.1);
    assert_eq!(offset(&scene, owner), [0.0, delta_y]);
    ui.pointer_release();
    (scene, owner, ui)
}

#[test]
fn legacy_no_inertia_drag_and_wheel_stay_exact() {
    let (mut scene, owner, _) = scroll_scene(false, 0.135, false);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, 30.0, 0.1);
    assert_eq!(offset(&scene, owner), [0.0, 30.0]);
    ui.pointer_release();
    assert!(!ui.scroll_drag_active());
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 30.0]);

    // Wheel scrolling is exact and never accumulates velocity.
    ui.refresh(&scene, VIEWPORT).unwrap();
    assert!(ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, 10.0]).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 40.0]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 40.0]);
}

#[test]
fn drag_release_coasts_with_unity_power_decay_until_threshold() {
    let (mut scene, owner, mut ui) = released_flick(true, 30.0);
    let mut previous_step = f32::INFINITY;
    let mut expected_velocity = 300.0_f32;
    let mut steps = 0_u32;
    loop {
        let before = offset(&scene, owner)[1];
        if !ui.advance_scroll_inertia(&mut scene, 0.1).unwrap() {
            break;
        }
        let after = offset(&scene, owner)[1];
        expected_velocity *= 0.135_f32.powf(0.1);
        let step = after - before;
        assert!(
            (step - expected_velocity * 0.1).abs() < 0.02,
            "step {step} must follow the Unity decay curve ({})",
            expected_velocity * 0.1
        );
        assert!(step > 0.0 && step <= previous_step + 1e-4);
        previous_step = step;
        steps += 1;
        assert!(steps < 100, "inertia must stop at the threshold");
    }
    assert!(steps >= 25, "coast must run for seconds, steps={steps}");
    assert!(steps <= 40, "coast must stop near 3.1 s, steps={steps}");
    let stopped = offset(&scene, owner);
    assert!(
        (150.0..300.0).contains(&stopped[1]),
        "decayed distance must stay inside the tall content: {stopped:?}"
    );
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), stopped);
}

#[test]
fn inertia_stops_and_clamps_at_content_bounds() {
    // Content is only 200 px tall: vertical offset clamps to 100.
    let (mut scene, owner, mut ui) = released_flick(false, 60.0);
    // 600 px/s -> 491.1 px/s after 0.1 s -> 49.1 px -> clamps at 100.
    assert!(ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);

    // A drag that reaches the bound only samples the applied movement;
    // it must not store a velocity that keeps pushing into the bound.
    let (mut scene, owner, _) = scroll_scene(true, 0.135, false);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    assert!(ui.set_scroll_owner(&mut scene, owner, [0.0, 90.0]).unwrap());
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, 30.0, 0.1);
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
    ui.pointer_release();
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
}

#[test]
fn deceleration_rate_extremes_stop_immediately_or_never_decay() {
    // 0.0: the first tick decays the velocity to zero without moving.
    let (mut scene, owner, _) = scroll_scene(true, 0.0, false);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, 30.0, 0.1);
    ui.pointer_release();
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 30.0]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());

    // 1.0: velocity never decays, so the content moves at a constant
    // 300 px/s until it hits the 100 px content bound.
    let (mut scene, owner, _) = scroll_scene(true, 1.0, false);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, 30.0, 0.1);
    ui.pointer_release();
    let mut steps = 0_u32;
    loop {
        let before = offset(&scene, owner)[1];
        let changed = ui.advance_scroll_inertia(&mut scene, 0.1).unwrap();
        let after = offset(&scene, owner)[1];
        if !changed {
            break;
        }
        steps += 1;
        if before < 100.0 {
            assert_eq!(after, (before + 30.0).min(100.0));
        }
        assert!(steps < 20, "rate=1 must stop at the content bound");
    }
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
}

#[test]
fn new_input_cancels_coasting() {
    // Pointer press cancels the coast and starts a fresh drag.
    let (mut scene, owner, mut ui) = released_flick(true, 30.0);
    assert!(ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    let before = offset(&scene, owner);
    assert!(before[1] > 30.0);
    ui.pointer_move(Some([50.0, 50.0]));
    assert!(ui.pointer_press().unwrap());
    assert_eq!(offset(&scene, owner), before);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), before);
    ui.pointer_release();
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());

    // Wheel scrolling cancels the coast and never seeds a new velocity.
    let (mut scene, owner, mut ui) = released_flick(true, 30.0);
    assert!(ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    ui.refresh(&scene, VIEWPORT).unwrap();
    let before = offset(&scene, owner);
    assert!(ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, 10.0]).unwrap());
    let after_wheel = offset(&scene, owner);
    assert_eq!(after_wheel, [0.0, before[1] + 10.0]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), after_wheel);

    // Programmatic, keyboard and scrollbar scroll input cancel too.
    let (mut scene, owner, mut ui) = released_flick(true, 30.0);
    assert!(ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert!(ui.scroll_owner(&mut scene, owner, [0.0, 5.0]).unwrap());
    let after_owner = offset(&scene, owner);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), after_owner);

    let (mut scene, owner, mut ui) = released_flick(true, 30.0);
    assert!(ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    ui.refresh(&scene, VIEWPORT).unwrap();
    assert!(ui.focus_owner(owner));
    let before_page = offset(&scene, owner);
    assert!(ui.scroll_focused_page(&mut scene, 1).unwrap());
    let after_page = offset(&scene, owner);
    assert!(after_page[1] > before_page[1]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), after_page);

    let (mut scene, owner, mut ui) = released_flick(true, 30.0);
    assert!(ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert!(ui.set_scroll_owner(&mut scene, owner, [0.0, 10.0]).unwrap());
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 10.0]);

    let (mut scene, owner, mut ui) = released_flick(true, 30.0);
    assert!(ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    ui.refresh(&scene, VIEWPORT).unwrap();
    let areas = crate::scrollbar_input_rects(ui.snapshot().unwrap(), &scene);
    assert!(
        !areas.is_empty(),
        "the overflowing axis exposes a scrollbar"
    );
    let area = areas[0].1;
    let cursor = [area[0] + area[2] * 0.5, area[1] + area[3] * 0.5];
    assert!(ui.scrollbar_track_click(&mut scene, cursor).unwrap());
    let after_bar = offset(&scene, owner);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), after_bar);
}

#[test]
fn pointer_cancel_starts_a_coast_and_invalid_dt_is_ignored() {
    let (mut scene, owner, _) = scroll_scene(true, 0.135, true);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, 30.0, 0.1);
    // Pointer cancel ends the drag like a release: the flick coasts.
    ui.cancel();
    assert!(!ui.scroll_drag_active());
    for invalid in [0.0, -0.1, f32::NAN, f32::INFINITY] {
        assert!(!ui.advance_scroll_inertia(&mut scene, invalid).unwrap());
    }
    assert_eq!(offset(&scene, owner), [0.0, 30.0]);
    assert!(ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert!(offset(&scene, owner)[1] > 30.0);
    // Repeated advances after the threshold are stable and idempotent.
    for _ in 0..200 {
        let _ = ui.advance_scroll_inertia(&mut scene, 0.1).unwrap();
    }
    let stopped = offset(&scene, owner);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), stopped);
}

#[test]
fn checkpoint_does_not_persist_scroll_velocity() {
    use voxy_scene::ObjectId;
    let (mut scene, owner, _) = scroll_scene(true, 0.135, true);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, 30.0, 0.1);
    ui.pointer_release();
    // Reflect the dragged offset in the accepted snapshot and drop the
    // press focus (scroll-only owners are not part of a snapshot's focus
    // order, independent of inertia state) before taking the checkpoint.
    ui.refresh(&scene, VIEWPORT).unwrap();
    ui.focus.cancel();
    // Velocity exists in runtime right now: the next tick would coast.
    let snapshot = ui.snapshot().unwrap().clone();
    let owners: Vec<NodeId> = snapshot.elements.iter().map(|e| e.owner).collect();
    let mapping: std::collections::BTreeMap<NodeId, ObjectId> = owners
        .iter()
        .enumerate()
        .map(|(index, owner)| (*owner, ObjectId(format!("node-{index}"))))
        .collect();
    let identify = |owner: NodeId| mapping.get(&owner).cloned();
    let saved = ui.checkpoint(identify, 65536).unwrap();
    let json = saved.to_json(65536).unwrap();
    assert!(
        !json.contains("velocity"),
        "checkpoint stores transient velocity: {json}"
    );
    assert!(
        !json.contains("inertia"),
        "checkpoint stores authored inertia: {json}"
    );
    let resolve = |id: &ObjectId| {
        mapping
            .iter()
            .find_map(|(owner, value)| (value == id).then_some(*owner))
    };
    let mut restored = saved.prepare(&scene, resolve, 4, 65536).unwrap();
    let before = offset(&scene, owner);
    assert!(!restored.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), before);
}

/// 100x100 viewport with one raycast-transparent content child sized
/// `content` in viewport fractions: `[1.0, 2.0]` gives vertical bounds
/// 0..=100, `[2.0, 2.0]` gives both axes 0..=100 and `[0.5, 0.5]` has
/// zero scrollable range on both axes.
fn elastic_scene(elasticity: f32, inertia: bool, content: [f32; 2]) -> (SceneGraph, NodeId) {
    let mut scene = SceneGraph::new(4);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(owner, element([0.0; 2], [1.0, 1.0]))
        .unwrap();
    scene
        .insert_component(
            owner,
            UiScroll {
                offset: [0.0; 2],
                zoom: 1.0,
                inertia,
                deceleration_rate: 0.135,
                elasticity,
            },
        )
        .unwrap();
    let child = scene.spawn(Some(owner), Transform::default()).unwrap();
    scene
        .insert_component(child, element([0.0; 2], content))
        .unwrap();
    scene
        .insert_component(
            child,
            UiCanvasGroup {
                blocks_raycasts: false,
                ..Default::default()
            },
        )
        .unwrap();
    (scene, owner)
}

/// Presses inside the viewport, moves the pointer so the applied scroll
/// delta is `delta` and calls `drag_scroll`.
fn drag_pointer(ui: &mut SceneUiRuntime, scene: &mut SceneGraph, from: [f32; 2], delta: [f32; 2]) {
    ui.pointer_move(Some(from));
    assert!(ui.pointer_press().unwrap());
    ui.pointer_move(Some([from[0] - delta[0], from[1] - delta[1]]));
    assert!(ui.drag_scroll(scene).unwrap());
}

/// Runs `advance_scroll_inertia` at `dt` until it reports no change.
fn settle(ui: &mut SceneUiRuntime, scene: &mut SceneGraph, dt: f32) -> u32 {
    let mut steps = 0;
    loop {
        if !ui.advance_scroll_inertia(scene, dt).unwrap() {
            break;
        }
        steps += 1;
        assert!(steps < 400, "scroll motion did not settle");
    }
    steps
}

#[test]
fn elasticity_zero_keeps_legacy_drag_wheel_and_serialized_shape_exact() {
    let (mut scene, owner) = elastic_scene(0.0, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag_pointer(&mut ui, &mut scene, [50.0, 80.0], [0.0, 300.0]);
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
    assert_eq!(ui.scroll_overscroll(&scene, owner), [0.0; 2]);
    assert!(!ui.is_scroll_overscrolled(&scene, owner));
    ui.pointer_release();
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);

    ui.refresh(&scene, VIEWPORT).unwrap();
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, 300.0])
            .unwrap()
    );
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
    assert_eq!(ui.scroll_overscroll(&scene, owner), [0.0; 2]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);

    // Default elasticity never enters the serde payload: legacy JSON and
    // default values serialize byte-identically.
    assert_eq!(
        serde_json::to_string(&UiScroll::default()).unwrap(),
        r#"{"offset":[0.0,0.0],"zoom":1.0}"#
    );
    let legacy: UiScroll = serde_json::from_str(r#"{"offset":[1.0,2.0],"zoom":1.5}"#).unwrap();
    assert_eq!(legacy.elasticity, 0.0);
    assert_eq!(
        serde_json::to_string(&legacy).unwrap(),
        r#"{"offset":[1.0,2.0],"zoom":1.5}"#
    );
}

#[test]
fn elastic_drag_scales_excess_and_caps_at_max_overscroll() {
    // elasticity 0.25: 200 px of drag beyond the 100 px bound -> 25 px over.
    let (mut scene, owner) = elastic_scene(0.25, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag_pointer(&mut ui, &mut scene, [50.0, 80.0], [0.0, 200.0]);
    assert_eq!(offset(&scene, owner), [0.0, 125.0]);
    assert_eq!(ui.scroll_overscroll(&scene, owner), [0.0, 25.0]);
    assert!(ui.is_scroll_overscrolled(&scene, owner));

    // Another 200 raw px deepens the overscroll: raw excess 200 -> 400 ->
    // 100 + 300 * 0.25 = 175.
    ui.pointer_move(Some([50.0, -320.0]));
    assert!(ui.drag_scroll(&mut scene).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 175.0]);
    // 500 more raw px hits the +100 px overscroll cap.
    ui.pointer_move(Some([50.0, -820.0]));
    assert!(ui.drag_scroll(&mut scene).unwrap());
    assert_eq!(
        offset(&scene, owner),
        [0.0, 100.0 + UI_SCROLL_MAX_OVERSCROLL]
    );
    ui.pointer_move(Some([50.0, -920.0]));
    assert!(ui.drag_scroll(&mut scene).unwrap());
    assert_eq!(
        offset(&scene, owner),
        [0.0, 100.0 + UI_SCROLL_MAX_OVERSCROLL],
        "overscroll stays capped"
    );
    // Unwinding starts immediately from the cap: -100 raw = -25 px.
    ui.pointer_move(Some([50.0, -820.0]));
    assert!(ui.drag_scroll(&mut scene).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 175.0]);
    ui.pointer_move(Some([50.0, -620.0]));
    assert!(ui.drag_scroll(&mut scene).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 125.0]);
    ui.pointer_move(Some([50.0, -420.0]));
    assert!(ui.drag_scroll(&mut scene).unwrap());
    assert_eq!(
        offset(&scene, owner),
        [0.0, 0.0],
        "dragging back re-enters content"
    );
    ui.pointer_release();

    // elasticity 1.0 lets the full excess through, still capped at 100 px.
    let (mut scene, owner) = elastic_scene(1.0, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag_pointer(&mut ui, &mut scene, [50.0, 80.0], [0.0, 150.0]);
    assert_eq!(offset(&scene, owner), [0.0, 150.0]);
    ui.pointer_move(Some([50.0, -170.0]));
    assert!(ui.drag_scroll(&mut scene).unwrap());
    assert_eq!(
        offset(&scene, owner),
        [0.0, 100.0 + UI_SCROLL_MAX_OVERSCROLL]
    );
    ui.pointer_move(Some([50.0, -120.0]));
    assert!(ui.drag_scroll(&mut scene).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 150.0]);
    ui.pointer_release();
}

#[test]
fn release_springback_converges_monotonically_to_exact_bounds_and_stops() {
    let (mut scene, owner) = elastic_scene(0.25, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    // 400 raw px -> 100 px bound + 300 * 0.25 = 175.
    drag_pointer(&mut ui, &mut scene, [50.0, 80.0], [0.0, 400.0]);
    assert_eq!(offset(&scene, owner), [0.0, 175.0]);
    ui.pointer_release();
    assert!(!ui.scroll_drag_active());

    let mut previous = 175.0_f32;
    let mut steps = 0_u32;
    loop {
        let changed = ui.advance_scroll_inertia(&mut scene, 0.05).unwrap();
        let now = offset(&scene, owner)[1];
        if !changed {
            break;
        }
        steps += 1;
        assert!(
            now <= previous + 1e-5,
            "spring must approach the bound monotonically: {previous} -> {now}"
        );
        assert!(now >= 100.0, "spring must not cross the bound: {now}");
        previous = now;
        assert!(steps < 100, "spring must settle");
    }
    assert!(
        steps >= 3,
        "springback must animate over several ticks: {steps}"
    );
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
    assert_eq!(ui.scroll_overscroll(&scene, owner), [0.0; 2]);
    assert!(!ui.is_scroll_overscrolled(&scene, owner));
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
}

#[test]
fn wheel_overscroll_uses_resistance_unwinds_and_springs_back() {
    let (mut scene, owner) = elastic_scene(0.25, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    // 200 px of wheel delta beyond the 100 px bound -> 25 px over.
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, 200.0])
            .unwrap()
    );
    assert_eq!(offset(&scene, owner), [0.0, 125.0]);
    assert_eq!(ui.scroll_overscroll(&scene, owner), [0.0, 25.0]);
    // A small back-scroll unwinds the raw excess: raw 200 -> 180 -> 120.
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, -20.0])
            .unwrap()
    );
    assert_eq!(offset(&scene, owner), [0.0, 120.0]);
    // Another 500 px hits the +100 px cap; -200 unwinds to raw 300 -> 150.
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, 500.0])
            .unwrap()
    );
    assert_eq!(
        offset(&scene, owner),
        [0.0, 100.0 + UI_SCROLL_MAX_OVERSCROLL]
    );
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, -200.0])
            .unwrap()
    );
    assert_eq!(offset(&scene, owner), [0.0, 150.0]);
    assert_eq!(ui.scroll_overscroll(&scene, owner), [0.0, 50.0]);

    // Wheel overscroll is not velocity: the next ticks spring from rest.
    let mut previous = 150.0_f32;
    let mut steps = 0_u32;
    loop {
        if !ui.advance_scroll_inertia(&mut scene, 0.05).unwrap() {
            break;
        }
        let now = offset(&scene, owner)[1];
        steps += 1;
        assert!(now <= previous + 1e-5 && now >= 100.0);
        previous = now;
        assert!(steps < 100);
    }
    assert!(steps >= 3);
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());

    // A wheel scroll that stays inside bounds never enters the spring.
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, -60.0])
            .unwrap()
    );
    assert_eq!(offset(&scene, owner), [0.0, 40.0]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 40.0]);
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, -40.0])
            .unwrap()
    );
    assert_eq!(offset(&scene, owner), [0.0, 0.0]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());

    // elasticity 1.0 lets the full wheel excess through, capped at 100 px.
    let (mut scene, owner) = elastic_scene(1.0, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, 150.0])
            .unwrap()
    );
    assert_eq!(offset(&scene, owner), [0.0, 150.0]);
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, 100.0])
            .unwrap()
    );
    assert_eq!(
        offset(&scene, owner),
        [0.0, 100.0 + UI_SCROLL_MAX_OVERSCROLL]
    );
}

#[test]
fn inertia_coast_crosses_into_overscroll_then_springs_to_bound() {
    // A flick that stays inside the content until release coasts past the
    // bound, resists, and finally springs back to the exact bound.
    let (mut scene, owner) = elastic_scene(0.25, true, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, 80.0, 0.1);
    assert_eq!(offset(&scene, owner), [0.0, 80.0]);
    ui.pointer_release();
    assert!(ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    let decay = 0.135_f32.powf(0.1);
    let expected = 100.0 + (80.0 + 800.0 * decay * 0.1 - 100.0) * 0.25;
    let crossed = offset(&scene, owner)[1];
    assert!(
        (crossed - expected).abs() < 0.01,
        "coast crossing must use boundary + excess * elasticity: {crossed} != {expected}"
    );
    assert!(crossed > 100.0 && crossed < 100.0 + UI_SCROLL_MAX_OVERSCROLL);
    assert_eq!(ui.scroll_overscroll(&scene, owner), [0.0, crossed - 100.0]);

    // The mapped coast velocity may overshoot outward once, then the
    // spring must never reverse direction again.
    let mut previous = crossed;
    let mut peaked = false;
    let mut steps = 0_u32;
    loop {
        if !ui.advance_scroll_inertia(&mut scene, 0.05).unwrap() {
            break;
        }
        let now = offset(&scene, owner)[1];
        steps += 1;
        if now > previous + 1e-4 {
            assert!(!peaked, "spring must not oscillate");
        } else {
            peaked = true;
        }
        assert!(now >= 100.0 && now <= 100.0 + UI_SCROLL_MAX_OVERSCROLL);
        previous = now;
        assert!(steps < 200);
    }
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());

    // Releasing while already overscrolled keeps the flick's applied
    // velocity as spring momentum, then also settles to the exact bound.
    let (mut scene, owner) = elastic_scene(0.25, true, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, 200.0, 0.1);
    assert_eq!(offset(&scene, owner), [0.0, 125.0]);
    ui.pointer_release();
    assert!(ui.advance_scroll_inertia(&mut scene, 0.1).unwrap());
    let boosted = offset(&scene, owner)[1];
    assert!(
        boosted > 125.0,
        "release momentum carries further out: {boosted}"
    );
    assert!(boosted <= 100.0 + UI_SCROLL_MAX_OVERSCROLL);
    let mut previous = boosted;
    let mut steps = 0_u32;
    loop {
        if !ui.advance_scroll_inertia(&mut scene, 0.05).unwrap() {
            break;
        }
        let now = offset(&scene, owner)[1];
        steps += 1;
        assert!(
            now <= previous + 1e-4,
            "spring must not oscillate: {previous} -> {now}"
        );
        assert!(now >= 100.0);
        previous = now;
        assert!(steps < 200);
    }
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
}

#[test]
fn new_pointer_press_cancels_spring_and_other_input_resets_it() {
    // Press pauses springback while the drag is held; release resumes it.
    let (mut scene, owner) = elastic_scene(0.25, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, 200.0, 0.1);
    assert_eq!(offset(&scene, owner), [0.0, 125.0]);
    ui.pointer_release();
    assert!(ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    let springing = offset(&scene, owner);
    assert!(springing[1] > 100.0 && springing[1] < 125.0);
    ui.pointer_move(Some([50.0, 50.0]));
    assert!(ui.pointer_press().unwrap());
    assert_eq!(offset(&scene, owner), springing, "press changes no offset");
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    assert_eq!(
        offset(&scene, owner),
        springing,
        "spring pauses during drag"
    );
    // Dragging inward from the overscrolled offset moves toward the bound.
    ui.pointer_move(Some([50.0, 60.0]));
    assert!(ui.drag_scroll(&mut scene).unwrap());
    let dragged = offset(&scene, owner)[1];
    assert!(
        dragged < springing[1] && dragged > 100.0,
        "dragged={dragged}"
    );
    ui.pointer_release();
    assert!(settle(&mut ui, &mut scene, 0.05) >= 2);
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());

    // Press and release without moving: the spring resumes to the bound.
    let (mut scene, owner) = elastic_scene(0.25, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, 200.0, 0.1);
    ui.pointer_release();
    assert!(ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    let springing = offset(&scene, owner);
    ui.pointer_move(Some([50.0, 50.0]));
    assert!(ui.pointer_press().unwrap());
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    assert_eq!(offset(&scene, owner), springing);
    ui.pointer_release();
    assert!(ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    assert!(settle(&mut ui, &mut scene, 0.05) + 1 < 400);
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);

    // Programmatic and wheel input cancel the active spring rather than
    // letting old momentum continue.
    let (mut scene, owner) = elastic_scene(0.25, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, 200.0])
            .unwrap()
    );
    assert_eq!(offset(&scene, owner), [0.0, 125.0]);
    assert!(ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    let before_wheel = offset(&scene, owner);
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, -20.0])
            .unwrap()
    );
    let after_wheel = offset(&scene, owner);
    assert!(after_wheel[1] < before_wheel[1] && after_wheel[1] > 100.0);
    assert!(settle(&mut ui, &mut scene, 0.05) > 0);
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);

    let (mut scene, owner) = elastic_scene(0.25, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, 200.0])
            .unwrap()
    );
    assert!(ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    assert!(ui.scroll_owner(&mut scene, owner, [0.0, 0.0]).unwrap());
    assert_eq!(
        offset(&scene, owner),
        [0.0, 100.0],
        "programmatic scroll clamps"
    );
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
}

#[test]
fn elastic_axes_are_independent_and_handle_diagonal_corners() {
    // Drag beyond both bounds: each axis maps its own excess with 0.5.
    let (mut scene, owner) = elastic_scene(0.5, false, [2.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag_pointer(&mut ui, &mut scene, [50.0, 50.0], [200.0, 200.0]);
    assert_eq!(offset(&scene, owner), [150.0, 150.0]);
    assert_eq!(ui.scroll_overscroll(&scene, owner), [50.0, 50.0]);
    ui.pointer_release();

    // Wheel only y: x stays overscrolled while y unwinds 200 -> 160 raw.
    assert!(
        ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, -40.0])
            .unwrap()
    );
    assert_eq!(offset(&scene, owner), [150.0, 130.0]);
    assert_eq!(ui.scroll_overscroll(&scene, owner), [50.0, 30.0]);
    // Both springs converge to the exact diagonal corner.
    let mut steps = 0_u32;
    loop {
        if !ui.advance_scroll_inertia(&mut scene, 0.05).unwrap() {
            break;
        }
        steps += 1;
        let [x, y] = offset(&scene, owner);
        assert!(x >= 100.0 && y >= 100.0, "must not cross bounds: {x},{y}");
        assert!(steps < 100);
    }
    assert!(steps >= 2);
    assert_eq!(offset(&scene, owner), [100.0, 100.0]);

    // One axis at its bound (inside content), the other overscrolled.
    let (mut scene, owner) = elastic_scene(0.5, false, [2.0, 1.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag_pointer(&mut ui, &mut scene, [50.0, 50.0], [100.0, 60.0]);
    assert_eq!(offset(&scene, owner), [100.0, 30.0]);
    assert_eq!(ui.scroll_overscroll(&scene, owner), [0.0, 30.0]);
    ui.pointer_release();
    assert!(ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    assert_eq!(
        offset(&scene, owner)[0],
        100.0,
        "in-bounds x axis stays put"
    );
    assert!(offset(&scene, owner)[1] < 30.0);
    let _ = settle(&mut ui, &mut scene, 0.05);
    assert_eq!(offset(&scene, owner), [100.0, 0.0]);
}

#[test]
fn zero_range_tiny_content_uses_bounds_resistance_and_springs_to_origin() {
    let (mut scene, owner) = elastic_scene(0.5, false, [0.5, 0.5]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    // Content smaller than the viewport: bounds are 0..=0 on both axes.
    drag_pointer(&mut ui, &mut scene, [50.0, 50.0], [40.0, 30.0]);
    assert_eq!(offset(&scene, owner), [20.0, 15.0]);
    assert_eq!(ui.scroll_overscroll(&scene, owner), [20.0, 15.0]);
    ui.pointer_release();
    let mut steps = 0_u32;
    loop {
        if !ui.advance_scroll_inertia(&mut scene, 0.05).unwrap() {
            break;
        }
        steps += 1;
        let [x, y] = offset(&scene, owner);
        assert!(x >= 0.0 && y >= 0.0, "spring must approach origin: {x},{y}");
        assert!(steps < 100);
    }
    assert!(steps >= 2);
    assert_eq!(offset(&scene, owner), [0.0, 0.0]);
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());

    // With legacy clamping the tiny content cannot move at all.
    let (mut scene, owner) = elastic_scene(0.0, false, [0.5, 0.5]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag_pointer(&mut ui, &mut scene, [50.0, 50.0], [40.0, 30.0]);
    assert_eq!(offset(&scene, owner), [0.0, 0.0]);
    ui.pointer_release();
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
}

#[test]
fn invalid_dt_is_a_noop_and_elastic_advance_is_deterministic() {
    fn run() -> Vec<[f32; 2]> {
        let (mut scene, owner) = elastic_scene(0.25, true, [1.0, 2.0]);
        let mut ui = SceneUiRuntime::new(4);
        ui.refresh(&scene, VIEWPORT).unwrap();
        drag(&mut ui, &mut scene, 80.0, 0.1);
        ui.pointer_release();
        let mut trace = vec![offset(&scene, owner)];
        for invalid in [0.0, -0.1, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!ui.advance_scroll_inertia(&mut scene, invalid).unwrap());
            assert_eq!(offset(&scene, owner), *trace.last().unwrap());
        }
        for _ in 0..120 {
            let changed = ui.advance_scroll_inertia(&mut scene, 0.05).unwrap();
            trace.push(offset(&scene, owner));
            if !changed {
                break;
            }
        }
        trace
    }
    let first = run();
    let second = run();
    assert_eq!(
        first, second,
        "repeated runs must produce identical offsets"
    );
    assert!(first.len() > 4);
    assert_eq!(*first.first().unwrap(), [0.0, 80.0]);
    assert!(first[1..].iter().any(|offset| offset[1] > 100.0));
    assert!(first[1..].iter().all(|offset| offset[1] >= 100.0));
    assert_eq!(*first.last().unwrap(), [0.0, 100.0]);
}

#[test]
fn overscrolled_checkpoint_restores_offset_and_springs_on_next_tick() {
    use voxy_scene::ObjectId;
    let (mut scene, owner) = elastic_scene(0.25, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, 200.0, 0.1);
    assert_eq!(offset(&scene, owner), [0.0, 125.0]);
    ui.pointer_release();
    ui.refresh(&scene, VIEWPORT).unwrap();
    ui.focus.cancel();
    let snapshot = ui.snapshot().unwrap().clone();
    let owners: Vec<NodeId> = snapshot.elements.iter().map(|e| e.owner).collect();
    let mapping: std::collections::BTreeMap<NodeId, ObjectId> = owners
        .iter()
        .enumerate()
        .map(|(index, owner)| (*owner, ObjectId(format!("node-{index}"))))
        .collect();
    let identify = |owner: NodeId| mapping.get(&owner).cloned();
    let saved = ui.checkpoint(identify, 65536).unwrap();
    let json = saved.to_json(65536).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    let saved_scroll = value["elements"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|element| {
            element
                .get("layout")
                .and_then(|layout| layout.get("scroll"))
        })
        .expect("checkpoint keeps the scroll offset");
    assert_eq!(
        saved_scroll["offset"],
        serde_json::json!([0.0, 125.0]),
        "checkpoint must preserve the overscrolled offset rather than clamp it"
    );
    assert!(
        saved_scroll.get("elasticity").is_none(),
        "elasticity is authored; the checkpoint layout stays offset/zoom only"
    );
    assert!(!json.contains("velocity"));
    assert!(!json.contains("spring"));
    let resolve = |id: &ObjectId| {
        mapping
            .iter()
            .find_map(|(owner, value)| (value == id).then_some(*owner))
    };
    let mut restored = saved.prepare(&scene, resolve, 4, 65536).unwrap();
    let restored_owner = restored
        .snapshot()
        .unwrap()
        .elements
        .iter()
        .find(|element| element.scrollable)
        .unwrap()
        .owner;
    assert_eq!(restored_owner, owner);
    assert_eq!(
        restored
            .snapshot()
            .unwrap()
            .elements
            .iter()
            .find(|element| element.scrollable)
            .unwrap()
            .scroll,
        [0.0, 125.0]
    );
    // The spring itself is transient, but the restored overscrolled offset
    // seeds it on the first tick instead of being stuck out of bounds.
    assert!(restored.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    let mut previous = offset(&scene, owner)[1];
    assert!(previous > 100.0 && previous < 125.0);
    let mut steps = 1_u32;
    loop {
        if !restored.advance_scroll_inertia(&mut scene, 0.05).unwrap() {
            break;
        }
        let now = offset(&scene, owner)[1];
        steps += 1;
        assert!(now <= previous + 1e-5 && now >= 100.0);
        previous = now;
        assert!(steps < 100);
    }
    assert!(steps >= 3);
    assert_eq!(offset(&scene, owner), [0.0, 100.0]);
    assert!(!restored.advance_scroll_inertia(&mut scene, 0.05).unwrap());
}

#[test]
fn overscrolled_layout_matches_and_scroll_controls_reset_to_bounds() {
    let (mut scene, owner) = elastic_scene(0.25, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag(&mut ui, &mut scene, 200.0, 0.1);
    ui.pointer_release();
    ui.refresh(&scene, VIEWPORT).unwrap();
    let snapshot = ui.snapshot().unwrap().clone();
    assert_eq!(
        snapshot
            .elements
            .iter()
            .find(|element| element.scrollable)
            .unwrap()
            .scroll,
        [0.0, 125.0]
    );
    let extracted = crate::extract_scene_ui(&scene, VIEWPORT, 8).unwrap();
    assert_eq!(
        extracted
            .elements
            .iter()
            .find(|element| element.scrollable)
            .unwrap()
            .scroll,
        [0.0, 125.0],
        "extraction keeps the runtime overscroll instead of normalizing it"
    );
    assert!(
        ui.snapshot_matches_layout(&extracted),
        "snapshot matching accepts an overscrolled runtime offset"
    );

    // scroll_into_view clamps the offset back into content bounds.
    let child = snapshot
        .elements
        .iter()
        .find(|element| element.owner != owner)
        .unwrap()
        .owner;
    assert!(ui.scroll_into_view(&mut scene, child).unwrap());
    let clamped = offset(&scene, owner);
    assert!(
        clamped[1] >= 0.0 && clamped[1] <= 100.0,
        "scroll_into_view clamps: {clamped:?}"
    );
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());

    // A scrollbar thumb drag also clamps and cancels the spring.
    let (mut scene, owner) = elastic_scene(0.25, false, [1.0, 2.0]);
    let mut ui = SceneUiRuntime::new(4);
    ui.refresh(&scene, VIEWPORT).unwrap();
    drag_pointer(&mut ui, &mut scene, [50.0, 80.0], [0.0, 200.0]);
    ui.pointer_release();
    ui.refresh(&scene, VIEWPORT).unwrap();
    let areas = crate::scrollbar_input_rects(ui.snapshot().unwrap(), &scene);
    assert!(!areas.is_empty(), "overflowing content exposes a scrollbar");
    let area = areas[0].1;
    let grab = [area[0] + area[2] * 0.5, area[1] + area[3] * 0.5];
    assert!(ui.begin_scrollbar_drag(&scene, grab));
    assert!(
        ui.drag_scrollbar(&mut scene, [grab[0], area[1] + area[3] * 0.2])
            .unwrap()
    );
    let after_drag = offset(&scene, owner);
    assert!(
        after_drag[1] >= 0.0 && after_drag[1] <= 100.0,
        "scrollbar drag clamps: {after_drag:?}"
    );
    assert!(!ui.advance_scroll_inertia(&mut scene, 0.05).unwrap());
    assert_eq!(offset(&scene, owner), after_drag);
}
