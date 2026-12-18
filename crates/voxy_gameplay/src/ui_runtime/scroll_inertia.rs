//! Unity `ScrollRect`-style inertia and elastic overscroll for opt-in
//! [`crate::UiScroll`] containers.
//!
//! Velocity is runtime-only state: it is sampled from pointer-drag movement
//! (using the host's elapsed time between `advance_scroll_inertia` calls) and
//! discarded when the drag ends or any new scroll input arrives. Only pointer
//! drag motion feeds coasting velocity; wheel, scrollbar, keyboard and
//! programmatic scroll input cancel motion without adding velocity. Checkpoints
//! persist the offset and zoom only, never the transient velocity or spring.
//!
//! `UiScroll::elasticity > 0` adds a critically damped spring that returns an
//! overscrolled offset to the exact content bound. Drag and wheel input move
//! the offset through the resistance mapping `boundary + excess * elasticity`
//! (capped at [`UI_SCROLL_MAX_OVERSCROLL`]); a coasting flick that crosses a
//! bound is mapped the same way and then springs back. Any overscrolled offset
//! on an elastic owner, including one restored from a checkpoint, starts the
//! spring on the next `advance_scroll_inertia` tick. With `elasticity == 0`
//! every path clamps exactly like the legacy runtime.
//!
//! Reset policy: new scroll input cancels the active motion velocity without
//! moving the offset. A pointer press suspends springback while its drag is
//! held (dragging continues from the overscrolled offset through the same
//! resistance mapping); a wheel scroll re-enters that mapping from the current
//! offset; scrollbar, keyboard, `scroll_into_view` and programmatic scroll
//! paths keep their legacy clamped offsets, which settles any overscroll
//! immediately. If an offset is still outside its bounds, the next tick starts
//! a fresh spring from rest.

use super::*;
use crate::UI_SCROLL_MAX_OVERSCROLL;
use crate::ui_scrollbar::Bounds;

/// Logical pixels per second below which coasting stops on one axis.
pub(super) const SCROLL_INERTIA_STOP_SPEED: f32 = 0.5;
/// Unity `ScrollRect` drag-velocity smoothing: `Lerp(v, sample, dt * 10)`.
const SCROLL_VELOCITY_SMOOTHING: f32 = 10.0;
/// Angular frequency (radians per second) of the critically damped overscroll
/// spring. Larger values snap back faster.
const SCROLL_SPRING_FREQUENCY: f32 = 16.0;
/// Overscroll displacement at or below which the spring snaps to the exact
/// content bound (logical pixels).
const SCROLL_SPRING_SNAP: f32 = 0.05;

/// Runtime motion for one elastic scroll owner.
///
/// `velocity` is the Unity-style coasting velocity (logical pixels per second)
/// while `spring` is false on an axis and the critically damped spring
/// velocity once `spring` is true. `spring` is tracked per axis so one axis can
/// keep coasting while the other is already returning to its bound.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct ScrollMotionState {
    pub(super) velocity: [f32; 2],
    pub(super) spring: [bool; 2],
}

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
    /// previous drag velocity or spring. Inertia/elasticity flags are adopted
    /// from the owner's `UiScroll` on the next [`Self::drag_scroll`] sample.
    pub(super) fn begin_scroll_drag(&mut self, owner: NodeId, last: [f32; 2]) {
        self.scroll_motion.clear();
        self.scroll_drag = Some(ScrollDragState::new(owner, last));
    }

    /// Cancels active coasting, spring velocity and pending drag velocity
    /// without changing any offset. Called by new pointer/wheel/scrollbar/
    /// keyboard/programmatic scroll input. A still-overscrolled elastic
    /// offset starts a fresh spring from rest on the next tick unless a drag
    /// takes ownership of it.
    pub(super) fn cancel_scroll_inertia(&mut self) {
        self.scroll_motion.clear();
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
            self.scroll_motion.insert(
                drag.owner,
                ScrollMotionState {
                    velocity: drag.velocity,
                    spring: [false; 2],
                },
            );
        }
        // Without a coast, an overscrolled offset is picked up by the spring
        // on the next `advance_scroll_inertia` tick (see `advance_scroll_owner`).
    }

    /// Drops a drag/coast whose owner no longer accepts pointer scroll input.
    pub(super) fn reconcile_scroll_state(&mut self, snapshot: &SceneUiSnapshot) {
        let live = |owner: NodeId| {
            snapshot.elements.iter().any(|element| {
                element.owner == owner && element.raycast_target() && element.scrollable
            })
        };
        self.scroll_drag = self.scroll_drag.take().filter(|drag| live(drag.owner));
        self.scroll_motion.retain(|owner, _| live(*owner));
    }

    /// Advances opt-in scroll inertia and elastic springback by `dt` seconds.
    /// Returns whether any `UiScroll` offset changed.
    ///
    /// While a pointer drag is active, the offset displacement applied since
    /// the previous call is sampled into the drag velocity using Unity
    /// `ScrollRect`'s `Lerp(velocity, delta / dt, dt * 10)` smoothing; neither
    /// coasting nor springback runs while a drag holds the container. After a
    /// release, coasting owners move by `velocity * dt`, decay their velocity
    /// with `deceleration_rate.powf(dt)` (Unity's power curve) and stop below
    /// [`SCROLL_INERTIA_STOP_SPEED`] per axis.
    ///
    /// With `elasticity == 0` a coasting axis that reaches a content bound
    /// stops exactly at the bound (legacy behavior). With `elasticity > 0` the
    /// coast may cross the bound through `boundary + excess * elasticity`
    /// (capped at [`UI_SCROLL_MAX_OVERSCROLL`]) and then returns to the exact
    /// bound with a critically damped spring. An overscrolled axis on an
    /// elastic owner always springs back: after a drag release without inertia,
    /// after a wheel overscroll, and after restoring a checkpoint whose offset
    /// was captured while overscrolled. The spring snaps to the exact bound
    /// once its displacement falls below its epsilon. Non-finite or
    /// non-positive `dt` is ignored and leaves offsets and motion untouched.
    ///
    /// `dt` is not clamped: the closed-form spring step and the exponential
    /// decay are unconditionally stable for any finite positive `dt`.
    ///
    /// Inertia/spring are transient runtime state: they are not part of
    /// `SceneUiCheckpoint` and restoring a checkpoint never restarts a coast.
    /// Hosts that do not call this per tick never observe coasting or
    /// springback.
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
        // A scrollbar thumb drag owns the offset just like a content drag:
        // no coast or spring runs until it ends.
        if self.scrollbar_drag.is_some() {
            return Ok(false);
        }
        // Motion owners are the union of owners with active coast/spring state
        // and interactive elastic owners whose current offset is outside its
        // content bounds. The latter covers release without inertia, wheel
        // overscroll and overscrolled offsets restored from a checkpoint
        // without persisting any runtime spring state.
        let mut owners: BTreeSet<NodeId> = self.scroll_motion.keys().copied().collect();
        if let Some(snapshot) = self.snapshot.as_ref() {
            let candidates: Vec<NodeId> = snapshot
                .elements
                .iter()
                .filter(|element| element.scrollable && element.raycast_target())
                .map(|element| element.owner)
                .collect();
            for owner in candidates {
                let Some(scroll) = scene.component::<UiScroll>(owner)? else {
                    continue;
                };
                if scroll.valid()
                    && scroll.elasticity > 0.0
                    && self.clamp_scroll(scene, owner, scroll.offset) != scroll.offset
                {
                    owners.insert(owner);
                }
            }
        }
        let mut changed = false;
        for owner in owners {
            changed |= self.advance_scroll_owner(scene, owner, dt)?;
        }
        Ok(changed)
    }

    /// Advances one owner's coast/spring state; returns whether its offset
    /// changed.
    fn advance_scroll_owner(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        dt: f32,
    ) -> Result<bool, GameplayError> {
        let state = self.scroll_motion.get(&owner).copied().unwrap_or_default();
        let Some(scroll) = scene.component::<UiScroll>(owner)?.copied() else {
            self.scroll_motion.remove(&owner);
            return Ok(false);
        };
        if !scroll.valid() || !self.owner_interactive(owner) {
            self.scroll_motion.remove(&owner);
            return Ok(false);
        }
        if scroll.elasticity <= 0.0 {
            return self.advance_scroll_owner_clamped(scene, owner, scroll, state, dt);
        }
        let elasticity = scroll.elasticity;
        let start = scroll.offset;
        let mut offset = start;
        let mut velocity = state.velocity;
        let mut spring = state.spring;

        // Normalise phases against the current bounds: any overscrolled axis
        // springs (authored/restored overscroll, release after dragging past an
        // edge, wheel overscroll); an in-bounds axis keeps its coast velocity
        // only while inertia is enabled.
        let in_bounds = self.clamp_scroll(scene, owner, offset);
        for axis in 0..2 {
            if offset[axis] != in_bounds[axis] {
                spring[axis] = true;
            } else if spring[axis] {
                spring[axis] = false;
                velocity[axis] = 0.0;
            }
            if !spring[axis] && !scroll.inertia {
                velocity[axis] = 0.0;
            }
        }

        // 1. Spring axes move toward their nearest content bound.
        for axis in 0..2 {
            if !spring[axis] {
                continue;
            }
            let boundary = in_bounds[axis];
            let (displacement, next_velocity) =
                scroll_spring_step(offset[axis] - boundary, velocity[axis], dt);
            offset[axis] = boundary + displacement;
            velocity[axis] = next_velocity;
            if displacement == 0.0 {
                spring[axis] = false;
                velocity[axis] = 0.0;
            }
        }

        // 2. Coast in-bounds axes. With elasticity a coast may cross a bound:
        // map the excess through the same resistance and switch the axis to
        // the spring, using the mapped derivative `velocity * elasticity` as
        // its initial spring velocity.
        let mut target = offset;
        let decay = scroll.deceleration_rate.powf(dt);
        for axis in 0..2 {
            if spring[axis] || velocity[axis] == 0.0 {
                continue;
            }
            velocity[axis] *= decay;
            if !velocity[axis].is_finite() || velocity[axis].abs() < SCROLL_INERTIA_STOP_SPEED {
                velocity[axis] = 0.0;
            }
            target[axis] += velocity[axis] * dt;
        }
        let clamped_target = self.clamp_scroll(scene, owner, target);
        for axis in 0..2 {
            if spring[axis] || velocity[axis] == 0.0 {
                continue;
            }
            if target[axis] == clamped_target[axis] {
                offset[axis] = target[axis];
                continue;
            }
            let boundary = clamped_target[axis];
            let scaled = (target[axis] - boundary) * elasticity;
            if scaled.abs() >= UI_SCROLL_MAX_OVERSCROLL {
                offset[axis] = boundary + scaled.signum() * UI_SCROLL_MAX_OVERSCROLL;
                velocity[axis] = 0.0;
            } else {
                offset[axis] = boundary + scaled;
                velocity[axis] *= elasticity;
            }
            spring[axis] = true;
        }

        let mut changed = false;
        if offset != start
            && let Some(component) = scene.component_mut::<UiScroll>(owner)?
        {
            component.offset = offset;
            changed = true;
        }
        if spring.iter().any(|value| *value) || velocity != [0.0; 2] {
            self.scroll_motion
                .insert(owner, ScrollMotionState { velocity, spring });
        } else {
            self.scroll_motion.remove(&owner);
        }
        Ok(changed)
    }

    /// Legacy clamped coast used when `elasticity == 0`: identical arithmetic
    /// to the pre-elastic implementation, including zeroing the velocity of an
    /// axis that reaches its bound.
    fn advance_scroll_owner_clamped(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        scroll: UiScroll,
        state: ScrollMotionState,
        dt: f32,
    ) -> Result<bool, GameplayError> {
        if state.spring.iter().any(|value| *value) {
            // Elasticity was switched off while a spring was active: settle to
            // the legacy clamped bounds instead of drifting.
            let clamped = self.clamp_scroll(scene, owner, scroll.offset);
            self.scroll_motion.remove(&owner);
            if clamped != scroll.offset
                && let Some(component) = scene.component_mut::<UiScroll>(owner)?
            {
                component.offset = clamped;
                return Ok(true);
            }
            return Ok(false);
        }
        if !scroll.inertia {
            self.scroll_motion.remove(&owner);
            return Ok(false);
        }
        let decay = scroll.deceleration_rate.powf(dt);
        let mut velocity = state.velocity;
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
        let mut changed = false;
        if clamped != scroll.offset
            && let Some(component) = scene.component_mut::<UiScroll>(owner)?
        {
            component.offset = clamped;
            changed = true;
        }
        if velocity == [0.0; 2] {
            self.scroll_motion.remove(&owner);
        } else {
            self.scroll_motion.insert(
                owner,
                ScrollMotionState {
                    velocity,
                    spring: [false; 2],
                },
            );
        }
        Ok(changed)
    }
}

impl SceneUiRuntime {
    /// Changes a visible container's offset by logical pixels.
    /// Positive deltas reveal content to the right and below.
    ///
    /// When the hit container opts into `UiScroll::elasticity > 0`, the delta
    /// is applied through the elastic resistance mapping, so a wheel scroll
    /// may overscroll beyond the content bounds (capped at
    /// [`UI_SCROLL_MAX_OVERSCROLL`]); later ticks spring it back. With
    /// `elasticity == 0` the offset clamps exactly like the legacy runtime.
    /// # Errors
    /// Rejects malformed scroll components.
    pub fn scroll_at(
        &mut self,
        scene: &mut SceneGraph,
        cursor: [f32; 2],
        delta: [f32; 2],
    ) -> Result<bool, GameplayError> {
        self.cancel_scroll_inertia();
        if !cursor.iter().all(|value| value.is_finite())
            || !delta.iter().all(|value| value.is_finite())
        {
            return Ok(false);
        }
        let Some(owner) = self.scroll_owner_at(cursor) else {
            return Ok(false);
        };
        if !self.owner_interactive(owner) {
            return Ok(false);
        }
        scroll_owner_elastic(self, scene, owner, delta)
    }

    /// Signed logical-pixel distance the owner's current scroll offset sits
    /// beyond its content bounds on each axis: zero inside the bounds,
    /// positive past the far edge (content shifted left/up) and negative
    /// before the near edge. Uses the accepted snapshot's content bounds (the
    /// legacy ±10 000 logical-pixel fallback when the owner has none) and the
    /// scene's current `UiScroll` offset. Non-scroll owners report `[0.0; 2]`.
    #[must_use]
    pub fn scroll_overscroll(&self, scene: &SceneGraph, owner: NodeId) -> [f32; 2] {
        let Ok(Some(scroll)) = scene.component::<UiScroll>(owner) else {
            return [0.0; 2];
        };
        let bounds = elastic_scroll_bounds(self, scene, owner);
        let clamped = bounds.clamp(scroll.offset);
        [scroll.offset[0] - clamped[0], scroll.offset[1] - clamped[1]]
    }

    /// Whether the owner's current scroll offset lies outside its content
    /// bounds on either axis (an elastic overscroll or an authored/restored
    /// out-of-bounds offset).
    #[must_use]
    pub fn is_scroll_overscrolled(&self, scene: &SceneGraph, owner: NodeId) -> bool {
        self.scroll_overscroll(scene, owner) != [0.0; 2]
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
        runtime.scroll_motion.remove(&owner);
        return Ok(false);
    }
    let Some(scroll) = scene.component::<UiScroll>(owner)?.copied() else {
        runtime.release_scroll_drag(false);
        runtime.scroll_motion.remove(&owner);
        return Ok(false);
    };
    if !runtime.owner_interactive(owner) {
        runtime.release_scroll_drag(false);
        runtime.scroll_motion.remove(&owner);
        return Ok(false);
    }
    if let Some(drag) = runtime.scroll_drag.as_mut() {
        drag.inertia = scroll.inertia && scroll.valid();
    }
    let delta = [last[0] - position[0], last[1] - position[1]];
    let before = scroll.offset;
    if !scroll_owner_elastic(runtime, scene, owner, delta)? {
        runtime.release_scroll_drag(false);
        runtime.scroll_motion.remove(&owner);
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

/// Applies a drag or wheel delta to an elastic `UiScroll`: the current offset
/// is inverted back to the unclamped target, the delta is added there and the
/// result is compressed through `boundary + excess * elasticity` (capped at
/// [`UI_SCROLL_MAX_OVERSCROLL`]). Inverting the current mapping keeps repeated
/// pointer/wheel events independent of their sampling granularity, and lets a
/// wheel event both deepen an overscroll and unwind it toward the bound.
///
/// `elasticity == 0` (or an invalid descriptor) delegates to the legacy
/// clamped scroll path unchanged.
pub(super) fn scroll_owner_elastic(
    runtime: &mut SceneUiRuntime,
    scene: &mut SceneGraph,
    owner: NodeId,
    delta: [f32; 2],
) -> Result<bool, GameplayError> {
    if !delta.iter().all(|value| value.is_finite()) {
        return Ok(false);
    }
    let Some(scroll) = scene.component::<UiScroll>(owner)?.copied() else {
        return Ok(false);
    };
    if scroll.elasticity <= 0.0 || !scroll.valid() {
        return runtime.scroll_owner_unchecked(scene, owner, delta);
    }
    let bounds = elastic_scroll_bounds(runtime, scene, owner);
    let raw = unclamped_scroll(scroll.offset, bounds, scroll.elasticity);
    let target = [raw[0] + delta[0], raw[1] + delta[1]];
    let next = elastic_scroll_offset(target, bounds, scroll.elasticity);
    if let Some(component) = scene.component_mut::<UiScroll>(owner)? {
        component.offset = next;
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Content bounds used by elastic mapping, matching [`SceneUiRuntime::clamp_scroll`]:
/// the accepted snapshot's content bounds, or the legacy ±10 000 logical-pixel
/// fallback when the owner has no snapshot bounds.
fn elastic_scroll_bounds(runtime: &SceneUiRuntime, scene: &SceneGraph, owner: NodeId) -> Bounds {
    runtime
        .snapshot
        .as_ref()
        .and_then(|snapshot| crate::ui_scrollbar::scroll_bounds(snapshot, scene, owner))
        .unwrap_or(Bounds {
            min: [-10_000.0; 2],
            max: [10_000.0; 2],
            viewport: [0.0; 2],
        })
}

/// Maps an unclamped scroll target to the applied elastic offset:
/// in-bounds targets pass through, while excess beyond a bound is scaled by
/// `elasticity` and capped at [`UI_SCROLL_MAX_OVERSCROLL`].
fn elastic_scroll_offset(raw: [f32; 2], bounds: Bounds, elasticity: f32) -> [f32; 2] {
    std::array::from_fn(|axis| {
        let min = bounds.min[axis];
        let max = bounds.max[axis];
        if raw[axis] < min {
            min - ((min - raw[axis]) * elasticity).min(UI_SCROLL_MAX_OVERSCROLL)
        } else if raw[axis] > max {
            max + ((raw[axis] - max) * elasticity).min(UI_SCROLL_MAX_OVERSCROLL)
        } else {
            raw[axis]
        }
    })
}

/// Inverts [`elastic_scroll_offset`] for the current offset. Raw excess is
/// capped at `UI_SCROLL_MAX_OVERSCROLL / elasticity` so an overscroll that has
/// already hit the cap cannot accumulate hidden excess beyond it.
fn unclamped_scroll(offset: [f32; 2], bounds: Bounds, elasticity: f32) -> [f32; 2] {
    std::array::from_fn(|axis| {
        let min = bounds.min[axis];
        let max = bounds.max[axis];
        let limit = UI_SCROLL_MAX_OVERSCROLL / elasticity;
        if offset[axis] < min {
            min - ((min - offset[axis]) / elasticity).min(limit)
        } else if offset[axis] > max {
            max + ((offset[axis] - max) / elasticity).min(limit)
        } else {
            offset[axis]
        }
    })
}

/// One closed-form critically damped spring step for an overscroll
/// displacement (`offset - boundary`) and its velocity.
///
/// For `x'' = -2 w x' - w^2 x` the exact solution is
/// `x(t) = (x0 + (v0 + w x0) t) e^(-w t)`. The displacement is never allowed
/// to cross the boundary (it snaps to zero) and is capped at
/// [`UI_SCROLL_MAX_OVERSCROLL`] unless the axis started further out (an
/// authored/restored overscroll beyond the input cap only shrinks). A zero
/// displacement is the exact bound and drops the axis out of the spring.
fn scroll_spring_step(displacement: f32, velocity: f32, dt: f32) -> (f32, f32) {
    if displacement == 0.0 {
        return (0.0, 0.0);
    }
    let omega = SCROLL_SPRING_FREQUENCY;
    let decay = (-omega * dt).exp();
    let next_displacement = (displacement + (velocity + omega * displacement) * dt) * decay;
    let next_velocity = (velocity - omega * (velocity + omega * displacement) * dt) * decay;
    if !next_displacement.is_finite() || !next_velocity.is_finite() {
        return (0.0, 0.0);
    }
    if next_displacement * displacement < 0.0 || next_displacement.abs() <= SCROLL_SPRING_SNAP {
        return (0.0, 0.0);
    }
    let limit = UI_SCROLL_MAX_OVERSCROLL.max(displacement.abs());
    if next_displacement.abs() > limit {
        return (next_displacement.signum() * limit, 0.0);
    }
    (next_displacement, next_velocity)
}

#[cfg(test)]
#[path = "scroll_inertia_tests.rs"]
mod tests;
