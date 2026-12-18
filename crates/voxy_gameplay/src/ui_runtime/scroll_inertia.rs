//! Unity `ScrollRect`-style inertia for opt-in [`crate::UiScroll`] containers.
//!
//! Velocity is runtime-only state: it is sampled from pointer-drag movement
//! (using the host's elapsed time between `advance_scroll_inertia` calls) and
//! discarded when the drag ends or any new scroll input arrives. Only pointer
//! drag motion feeds velocity; wheel, scrollbar, keyboard and programmatic
//! scroll input cancel inertia without adding velocity. Checkpoints persist
//! the offset and zoom only, never the transient velocity.

use super::*;

/// Logical pixels per second below which coasting stops on one axis.
pub(super) const SCROLL_INERTIA_STOP_SPEED: f32 = 0.5;
/// Unity `ScrollRect` drag-velocity smoothing: `Lerp(v, sample, dt * 10)`.
const SCROLL_VELOCITY_SMOOTHING: f32 = 10.0;

/// Pointer drag state for one scrollable owner. `motion` is the offset
/// displacement applied since the previous inertia tick; `velocity` is the
/// smoothed logical-pixels-per-second offset velocity from earlier ticks.
#[derive(Clone, Debug)]
pub(super) struct ScrollDragState {
    pub(super) owner: NodeId,
    pub(super) last: [f32; 2],
    pub(super) motion: [f32; 2],
    pub(super) velocity: [f32; 2],
    pub(super) inertia: bool,
}

impl ScrollDragState {
    fn new(owner: NodeId, last: [f32; 2]) -> Self {
        Self {
            owner,
            last,
            motion: [0.0; 2],
            velocity: [0.0; 2],
            inertia: false,
        }
    }
}

impl SceneUiRuntime {
    /// Starts a pointer drag for `owner`, cancelling coastal inertia and any
    /// previous drag velocity. Inertia flags are adopted from the owner's
    /// `UiScroll` on the next [`Self::drag_scroll`] sample.
    pub(super) fn begin_scroll_drag(&mut self, owner: NodeId, last: [f32; 2]) {
        self.scroll_inertia.clear();
        self.scroll_drag = Some(ScrollDragState::new(owner, last));
    }

    /// Cancels active inertia and pending drag velocity without changing any
    /// offset. Called by new pointer/wheel/scrollbar/keyboard/programmatic
    /// scroll input.
    pub(super) fn cancel_scroll_inertia(&mut self) {
        self.scroll_inertia.clear();
        if let Some(drag) = self.scroll_drag.as_mut() {
            drag.motion = [0.0; 2];
            drag.velocity = [0.0; 2];
        }
    }

    /// Handles a host pointer cancel: a drag still in flight ends like a
    /// release and may start coasting; otherwise any active coast is cleared.
    pub(super) fn cancel_scroll_input(&mut self) {
        if self.scroll_drag.is_some() {
            self.release_scroll_drag(true);
        } else {
            self.cancel_scroll_inertia();
        }
    }

    /// Ends the pointer drag, optionally starting a coast from the last
    /// sampled drag velocity when the owner opted into inertia.
    pub(super) fn release_scroll_drag(&mut self, coast: bool) {
        let Some(drag) = self.scroll_drag.take() else {
            return;
        };
        if coast
            && drag.inertia
            && drag
                .velocity
                .iter()
                .any(|value| value.abs() >= SCROLL_INERTIA_STOP_SPEED)
        {
            self.scroll_inertia.insert(drag.owner, drag.velocity);
        }
    }

    /// Drops a drag/coast whose owner no longer accepts pointer scroll input.
    pub(super) fn reconcile_scroll_state(&mut self, snapshot: &SceneUiSnapshot) {
        let live = |owner: NodeId| {
            snapshot.elements.iter().any(|element| {
                element.owner == owner && element.raycast_target() && element.scrollable
            })
        };
        self.scroll_drag = self.scroll_drag.take().filter(|drag| live(drag.owner));
        self.scroll_inertia.retain(|owner, _| live(*owner));
    }

    /// Advances opt-in scroll inertia by `dt` seconds. Returns whether any
    /// `UiScroll` offset changed.
    ///
    /// While a pointer drag is active, the offset displacement applied since
    /// the previous call is sampled into the drag velocity using Unity
    /// `ScrollRect`'s `Lerp(velocity, delta / dt, dt * 10)` smoothing. After a
    /// release, coasting owners move by `velocity * dt`, decay their velocity
    /// with `deceleration_rate.powf(dt)` (Unity's power curve), stop below
    /// [`SCROLL_INERTIA_STOP_SPEED`] per axis and clamp to the content bounds;
    /// an axis that reaches a bound stops immediately. Non-finite or
    /// non-positive `dt` is ignored.
    ///
    /// Inertia is transient runtime state: it is not part of
    /// `SceneUiCheckpoint` and restoring a checkpoint never restarts a coast.
    /// Hosts that do not call this per tick never observe coasting.
    /// # Errors
    /// Rejects malformed scene/UI components.
    pub fn advance_scroll_inertia(
        &mut self,
        scene: &mut SceneGraph,
        dt: f32,
    ) -> Result<bool, GameplayError> {
        if !dt.is_finite() || dt <= 0.0 {
            return Ok(false);
        }
        if let Some(drag) = self.scroll_drag.as_mut() {
            let scroll = scene.component::<UiScroll>(drag.owner)?;
            let enabled = scroll.is_some_and(|scroll| scroll.inertia && scroll.valid());
            let motion = std::mem::take(&mut drag.motion);
            if enabled {
                let blend = (dt * SCROLL_VELOCITY_SMOOTHING).clamp(0.0, 1.0);
                for axis in 0..2 {
                    let sample = motion[axis] / dt;
                    let velocity = drag.velocity[axis] + (sample - drag.velocity[axis]) * blend;
                    drag.velocity[axis] =
                        if !velocity.is_finite() || velocity.abs() < SCROLL_INERTIA_STOP_SPEED {
                            0.0
                        } else {
                            velocity
                        };
                }
                drag.inertia = true;
            } else {
                drag.velocity = [0.0; 2];
                drag.inertia = false;
            }
            return Ok(false);
        }
        let owners: Vec<NodeId> = self.scroll_inertia.keys().copied().collect();
        let mut changed = false;
        for owner in owners {
            let Some(&initial) = self.scroll_inertia.get(&owner) else {
                continue;
            };
            let Some(scroll) = scene.component::<UiScroll>(owner)?.copied() else {
                self.scroll_inertia.remove(&owner);
                continue;
            };
            if !scroll.inertia || !scroll.valid() || !self.owner_interactive(owner) {
                self.scroll_inertia.remove(&owner);
                continue;
            }
            let decay = scroll.deceleration_rate.powf(dt);
            let mut velocity = initial;
            let mut target = scroll.offset;
            for axis in 0..2 {
                velocity[axis] *= decay;
                if !velocity[axis].is_finite() || velocity[axis].abs() < SCROLL_INERTIA_STOP_SPEED {
                    velocity[axis] = 0.0;
                }
                target[axis] += velocity[axis] * dt;
            }
            let clamped = self.clamp_scroll(scene, owner, target);
            for axis in 0..2 {
                if clamped[axis] != target[axis] {
                    velocity[axis] = 0.0;
                }
            }
            if clamped != scroll.offset
                && let Some(component) = scene.component_mut::<UiScroll>(owner)?
            {
                component.offset = clamped;
                changed = true;
            }
            if velocity == [0.0; 2] {
                self.scroll_inertia.remove(&owner);
            } else {
                self.scroll_inertia.insert(owner, velocity);
            }
        }
        Ok(changed)
    }
}

/// Applies the current pointer delta to the actively dragged scroll container
/// and records the actually applied offset movement for inertia sampling.
/// Returns `false` when no drag is active.
/// # Errors
/// Rejects a missing/malformed `UiScroll` component.
pub(super) fn drag_scroll(
    runtime: &mut SceneUiRuntime,
    scene: &mut SceneGraph,
) -> Result<bool, GameplayError> {
    let Some(drag) = runtime.scroll_drag.as_ref() else {
        return Ok(false);
    };
    let owner = drag.owner;
    let last = drag.last;
    let Some(position) = runtime.pointer.position() else {
        return Ok(false);
    };
    if !position.iter().all(|value| value.is_finite()) {
        return Ok(false);
    }
    // A raycast-transparent or deactivated scroll container ends an
    // in-flight pointer drag instead of continuing to scroll it.
    if !runtime.snapshot.as_ref().is_some_and(|snapshot| {
        snapshot
            .elements
            .iter()
            .any(|element| element.owner == owner && element.raycast_target())
    }) {
        runtime.release_scroll_drag(false);
        runtime.scroll_inertia.remove(&owner);
        return Ok(false);
    }
    let Some(scroll) = scene.component::<UiScroll>(owner)?.copied() else {
        runtime.release_scroll_drag(false);
        runtime.scroll_inertia.remove(&owner);
        return Ok(false);
    };
    if !runtime.owner_interactive(owner) {
        runtime.release_scroll_drag(false);
        runtime.scroll_inertia.remove(&owner);
        return Ok(false);
    }
    if let Some(drag) = runtime.scroll_drag.as_mut() {
        drag.inertia = scroll.inertia && scroll.valid();
    }
    let delta = [last[0] - position[0], last[1] - position[1]];
    let before = scroll.offset;
    if !runtime.scroll_owner_unchecked(scene, owner, delta)? {
        runtime.release_scroll_drag(false);
        runtime.scroll_inertia.remove(&owner);
        return Ok(false);
    }
    let after = scene
        .component::<UiScroll>(owner)?
        .map_or(before, |scroll| scroll.offset);
    if let Some(drag) = runtime.scroll_drag.as_mut() {
        drag.last = position;
        drag.motion[0] += after[0] - before[0];
        drag.motion[1] += after[1] - before[1];
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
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
}
