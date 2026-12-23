//! Scene binding for the existing platform-neutral pointer and focus routers.
use crate::GameplayError;
use crate::ui_scene::{UiButtonTransition, UiButtonVisualState};
use crate::{
    SceneUiLocalizedExtras, SceneUiSnapshot, UiControl, UiControlKind, UiScroll,
    extract_scene_ui_with_localization,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use voxy_scene::{NodeId, SceneGraph};
use voxy_ui::{FocusRouter, HitRegion, KeyAction, PointerAction, PointerRouter, WidgetId};

mod button_transitions;
use button_transitions::ButtonTransitionState;
mod sprite_transitions;
use sprite_transitions::SpriteTransitionState;
mod caret;
mod direction;
mod scroll_inertia;
pub use caret::{MultilineCaretRects, TextCaretLayout, TextCaretLine};
use scroll_inertia::{ScrollDragState, ScrollMotionState};

// Image-sequence video players are a sibling feature of the UI runtime. The
// crate root re-exports this module's public items (see `lib.rs`).
#[path = "video.rs"]
pub mod video;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiActionEvent {
    pub owner: NodeId,
    pub action: String,
}
/// Value event for a checkbox or slider; buttons keep using [`UiActionEvent`].
#[derive(Clone, Debug, PartialEq)]
pub struct UiControlEvent {
    pub owner: NodeId,
    pub action: Option<String>,
    pub kind: UiControlKind,
    pub value: f32,
    pub checked: bool,
}
/// Text-editing event for a focused `UiTextInput`.
#[derive(Clone, Debug, PartialEq)]
pub struct UiTextEvent {
    pub owner: NodeId,
    pub text: String,
    pub cursor: usize,
    pub selection: Option<(usize, usize)>,
}
/// Spatial traversal direction for keyboard/gamepad UI focus.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FocusDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextCursorMove {
    Left,
    Right,
    Home,
    End,
}

fn quantize(value: f32, descriptor: UiControl) -> f32 {
    let mut value = value;
    if descriptor.step > 0.0 {
        value =
            descriptor.min + ((value - descriptor.min) / descriptor.step).round() * descriptor.step;
    }
    value.clamp(descriptor.min, descriptor.max)
}

#[derive(Clone, Debug)]
struct ControlBinding {
    owner: NodeId,
    descriptor: UiControl,
    action: Option<String>,
}
#[derive(Clone, Copy, Debug)]
struct ControlValue {
    value: f32,
    checked: bool,
}
#[derive(Clone, Copy, Debug)]
struct ScrollbarDragState {
    track: crate::ui_scrollbar::Track,
    grab: f32,
}

#[derive(Debug)]
pub struct SceneUiRuntime {
    pointer: PointerRouter,
    focus: FocusRouter,
    keyboard_navigation: bool,
    bindings: BTreeMap<WidgetId, (NodeId, Option<String>)>,
    controls: BTreeMap<WidgetId, ControlBinding>,
    control_state: BTreeMap<NodeId, ControlValue>,
    text_inputs: BTreeMap<NodeId, voxy_ui::TextInput>,
    text_focus: Option<NodeId>,
    text_caret_layouts: BTreeMap<NodeId, TextCaretLayout>,
    pending_text: Option<UiTextEvent>,
    geometry: BTreeMap<WidgetId, [f32; 4]>,
    identities: HashMap<NodeId, WidgetId>,
    snapshot: Option<SceneUiSnapshot>,
    dragging: Option<WidgetId>,
    scroll_drag: Option<ScrollDragState>,
    scroll_motion: BTreeMap<NodeId, ScrollMotionState>,
    scrollbar_drag: Option<ScrollbarDragState>,
    pending_control: Option<UiControlEvent>,
    hover_owner: Option<NodeId>,
    hover_elapsed: f32,
    button_transitions: BTreeMap<NodeId, ButtonTransitionState>,
    sprite_transitions: BTreeMap<NodeId, SpriteTransitionState>,
    /// Owners with an authored video descriptor, and whether it uses a
    /// texture sheet (runtime-written cell UVs); see `snapshot_matches_layout`.
    video_layout: BTreeMap<NodeId, bool>,
    tooltip: Option<crate::UiTooltipView>,
    localized: SceneUiLocalizedExtras,
    next: u64,
    capacity: usize,
}
impl SceneUiRuntime {
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            pointer: PointerRouter::new(capacity),
            focus: FocusRouter::new(capacity),
            keyboard_navigation: false,
            bindings: BTreeMap::new(),
            controls: BTreeMap::new(),
            control_state: BTreeMap::new(),
            text_inputs: BTreeMap::new(),
            text_focus: None,
            text_caret_layouts: BTreeMap::new(),
            pending_text: None,
            geometry: BTreeMap::new(),
            identities: HashMap::new(),
            snapshot: None,
            dragging: None,
            scroll_drag: None,
            scroll_motion: BTreeMap::new(),
            scrollbar_drag: None,
            pending_control: None,
            hover_owner: None,
            hover_elapsed: 0.0,
            button_transitions: BTreeMap::new(),
            sprite_transitions: BTreeMap::new(),
            video_layout: BTreeMap::new(),
            tooltip: None,
            localized: SceneUiLocalizedExtras::default(),
            next: 1,
            capacity,
        }
    }
    /// Starts dragging a scrollbar thumb under the cursor when one is hit.
    pub fn begin_scrollbar_drag(&mut self, graph: &SceneGraph, cursor: [f32; 2]) -> bool {
        self.cancel_scroll_inertia();
        let Some(snapshot) = &self.snapshot else {
            return false;
        };
        let Some(track) = crate::ui_scrollbar::track_at(snapshot, graph, cursor) else {
            return false;
        };
        if !track.thumb_hit(cursor) {
            return false;
        }
        self.scrollbar_drag = Some(ScrollbarDragState {
            track,
            grab: track.grab(cursor),
        });
        true
    }

    #[must_use]
    pub fn scrollbar_dragging(&self) -> bool {
        self.scrollbar_drag.is_some()
    }

    /// Continues an active scrollbar drag; returns whether an offset changed.
    /// # Errors
    /// Rejects a missing/malformed scroll component.
    pub fn drag_scrollbar(
        &mut self,
        scene: &mut SceneGraph,
        cursor: [f32; 2],
    ) -> Result<bool, GameplayError> {
        let Some(drag) = self.scrollbar_drag else {
            return Ok(false);
        };
        if !cursor.iter().all(|value| value.is_finite()) {
            return Ok(false);
        }
        let track = drag.track;
        if !self.snapshot.as_ref().is_some_and(|s| {
            s.elements.iter().any(|e| {
                e.owner == track.owner && e.raycast_target() && e.scrollable && e.clip.is_some()
            })
        }) {
            self.end_scrollbar_drag();
            return Ok(false);
        }
        let Some(scroll) = scene.component::<UiScroll>(track.owner)?.copied() else {
            self.end_scrollbar_drag();
            return Ok(false);
        };
        let mut offset = scroll.offset;
        offset[track.axis] = track.offset_at(cursor, drag.grab);
        self.set_scroll_owner(scene, track.owner, offset)
    }

    pub fn end_scrollbar_drag(&mut self) {
        self.scrollbar_drag = None;
    }

    fn clamp_scroll(&self, graph: &SceneGraph, owner: NodeId, offset: [f32; 2]) -> [f32; 2] {
        if let Some(snapshot) = &self.snapshot
            && let Some(bounds) = crate::ui_scrollbar::scroll_bounds(snapshot, graph, owner)
        {
            return bounds.clamp(offset);
        }
        [
            offset[0].clamp(-10_000.0, 10_000.0),
            offset[1].clamp(-10_000.0, 10_000.0),
        ]
    }

    /// Sets an explicit `UiScroll` owner's offset without pointer input. A
    /// disabled or non-interactable owner is ignored.
    /// # Errors
    /// Rejects nonfinite offsets or a missing/malformed scroll component.
    pub fn set_scroll_owner(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        offset: [f32; 2],
    ) -> Result<bool, GameplayError> {
        self.cancel_scroll_inertia();
        if !self.owner_interactive(owner) {
            return Ok(false);
        }
        self.set_scroll_owner_unchecked(scene, owner, offset)
    }

    /// Applies a scroll offset for an owner the caller already admitted (the
    /// focused element's scroll ancestors, for example).
    fn set_scroll_owner_unchecked(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        offset: [f32; 2],
    ) -> Result<bool, GameplayError> {
        if !offset.iter().all(|value| value.is_finite()) {
            return Ok(false);
        }
        if scene.component::<UiScroll>(owner)?.is_none() {
            return Ok(false);
        }
        let clamped = self.clamp_scroll(scene, owner, offset);
        let Some(scroll) = scene.component_mut::<UiScroll>(owner)? else {
            return Ok(false);
        };
        scroll.offset = clamped;
        Ok(true)
    }

    /// Scrolls the focused control into view, if any.
    /// # Errors
    /// Rejects malformed scene/UI components.
    pub fn ensure_focus_visible(&mut self, scene: &mut SceneGraph) -> Result<bool, GameplayError> {
        self.cancel_scroll_inertia();
        let Some(owner) = self.focused_owner() else {
            return Ok(false);
        };
        self.scroll_into_view(scene, owner)
    }

    /// Scrolls the nearest ancestor `UiScroll` so `owner` becomes visible.
    /// Returns `false` when there is no scroll ancestor or it is already visible.
    /// # Errors
    /// Rejects malformed scene/UI components.
    pub fn scroll_into_view(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
    ) -> Result<bool, GameplayError> {
        self.cancel_scroll_inertia();
        if !self.owner_interactive(owner) {
            return Ok(false);
        }
        let Some(snapshot) = self.snapshot.as_ref() else {
            return Ok(false);
        };
        let Some(target) = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)
        else {
            return Ok(false);
        };
        let target_rect = target.rect;
        let viewport = snapshot.viewport;
        let mut current = scene.parent(owner)?;
        let mut scroll_owner = None;
        while let Some(node) = current {
            if scene.component::<UiScroll>(node)?.is_some() {
                scroll_owner = Some(node);
                break;
            }
            current = scene.parent(node)?;
        }
        let Some(scroll_owner) = scroll_owner else {
            return Ok(false);
        };
        let Some(container) = snapshot
            .elements
            .iter()
            .find(|element| element.owner == scroll_owner)
        else {
            return Ok(false);
        };
        let container_rect = container.rect;
        let mut delta = [0.0_f32; 2];
        for (axis, value) in delta.iter_mut().enumerate() {
            let near = target_rect[axis] - container_rect[axis];
            let far = near + (target_rect[axis + 2] - container_rect[axis + 2]);
            // When a large child already covers the viewport, neither edge
            // should jump to the opposite side on repeated focus events.
            *value = if near < 0. && far < 0. {
                near.max(far)
            } else if near > 0. && far > 0. {
                near.min(far)
            } else {
                0.
            };
        }
        for value in &mut delta {
            if value.abs() < 0.1 {
                *value = 0.0;
            }
        }
        if delta == [0.0; 2] {
            return Ok(false);
        }
        if !self.scroll_owner_unchecked(scene, scroll_owner, delta)? {
            return Ok(false);
        }
        self.refresh(scene, viewport)?;
        Ok(true)
    }

    /// Scrolls an explicit `UiScroll` owner by `delta` without pointer input.
    /// A disabled or non-interactable owner is ignored.
    /// # Errors
    /// Rejects nonfinite deltas or a missing/malformed scroll component.
    pub fn scroll_owner(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        delta: [f32; 2],
    ) -> Result<bool, GameplayError> {
        self.cancel_scroll_inertia();
        if !self.owner_interactive(owner) {
            return Ok(false);
        }
        self.scroll_owner_unchecked(scene, owner, delta)
    }

    fn scroll_owner_unchecked(
        &mut self,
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
        self.set_scroll_owner_unchecked(
            scene,
            owner,
            [scroll.offset[0] + delta[0], scroll.offset[1] + delta[1]],
        )
    }

    /// Multiplies the zoom of the topmost scroll container under `cursor` by
    /// `ratio` and clamps it to `[0.5, 4]`. Returns `false` when no container
    /// was hit.
    /// # Errors
    /// Rejects a malformed/missing `UiScroll` component.
    pub fn pinch_at(
        &mut self,
        scene: &mut SceneGraph,
        cursor: [f32; 2],
        ratio: f32,
    ) -> Result<bool, GameplayError> {
        self.cancel_scroll_inertia();
        if !cursor.iter().all(|value| value.is_finite()) || !ratio.is_finite() || ratio <= 0.0 {
            return Ok(false);
        }
        let Some(owner) = self.scroll_owner_at(cursor) else {
            return Ok(false);
        };
        let Some(scroll) = scene.component_mut::<UiScroll>(owner)? else {
            return Ok(false);
        };
        scroll.zoom = (scroll.zoom * ratio).clamp(0.5, 4.0);
        Ok(true)
    }

    fn scroll_owner_at(&self, cursor: [f32; 2]) -> Option<NodeId> {
        let snapshot = self.snapshot.as_ref()?;
        let mut target: Option<(NodeId, f32)> = None;
        for element in snapshot.elements.iter().rev() {
            if !element.scrollable || !element.raycast_target() {
                continue;
            }
            let Some(rect) = element.clip else { continue };
            if cursor[0] < rect[0]
                || cursor[1] < rect[1]
                || cursor[0] > rect[0] + rect[2]
                || cursor[1] > rect[1] + rect[3]
            {
                continue;
            }
            let area = rect[2] * rect[3];
            if target.is_none_or(|(_, best)| area < best) {
                target = Some((element.owner, area));
            }
        }
        target.map(|(owner, _)| owner)
    }

    /// Toggles a dropdown under the cursor or selects one of its open option
    /// children. Returns `true` when the scene changed. The caller should use
    /// [`SceneUiRuntime::take_control_event`] after an option selection.
    /// # Errors
    /// Rejects malformed dropdown/option descriptors or a failed refresh.
    pub fn click_dropdown(
        &mut self,
        scene: &mut SceneGraph,
        viewport: [f32; 2],
        cursor: [f32; 2],
    ) -> Result<bool, GameplayError> {
        if !cursor.iter().all(|value| value.is_finite()) {
            return Ok(false);
        }
        let Some(snapshot) = self.snapshot.take() else {
            return Ok(false);
        };
        let mut best: Option<(NodeId, f32, bool)> = None;
        for element in &snapshot.elements {
            if !element.raycast_target() {
                continue;
            }
            let rect = element.rect;
            if cursor[0] < rect[0]
                || cursor[1] < rect[1]
                || cursor[0] > rect[0] + rect[2]
                || cursor[1] > rect[1] + rect[3]
            {
                continue;
            }
            let is_option = scene
                .component::<crate::UiDropdownOption>(element.owner)?
                .is_some();
            let is_dropdown = scene
                .component::<crate::UiDropdown>(element.owner)?
                .is_some();
            if !is_option && !is_dropdown {
                continue;
            }
            let area = rect[2] * rect[3];
            if best.is_none_or(|(_, best_area, _)| area < best_area) {
                best = Some((element.owner, area, is_option));
            }
        }
        self.snapshot = Some(snapshot);
        let Some((owner, _, is_option)) = best else {
            return Ok(false);
        };
        if is_option {
            let option = scene
                .component::<crate::UiDropdownOption>(owner)?
                .copied()
                .ok_or("dropdown option disappeared")?;
            let parent = scene
                .parent(owner)?
                .ok_or("dropdown option has no parent")?;
            let is_tab_bar = scene
                .component::<UiControl>(parent)?
                .is_some_and(|control| control.kind == UiControlKind::TabBar);
            if !is_tab_bar {
                if let Some(dropdown) = scene.component_mut::<crate::UiDropdown>(parent)? {
                    dropdown.open = false;
                } else {
                    return Ok(false);
                }
            }
            if let Some(control) = scene.component_mut::<UiControl>(parent)? {
                control.value = option.index as f32;
            }
            let mut pending = None;
            if let Some(id) = self.identities.get(&parent).copied()
                && let Some(binding) = self.controls.get(&id).cloned()
            {
                self.control_state.insert(
                    parent,
                    ControlValue {
                        value: option.index as f32,
                        checked: false,
                    },
                );
                pending = Some(self.control_event(binding));
            }
            self.refresh(scene, viewport)?;
            self.pending_control = pending;
            return Ok(true);
        }
        if scene
            .component::<UiControl>(owner)?
            .is_some_and(|control| control.kind == UiControlKind::TabBar)
        {
            return Ok(false);
        }
        let open = scene
            .component::<crate::UiDropdown>(owner)?
            .is_some_and(|dropdown| !dropdown.open);
        let dropdown_owners: Vec<NodeId> = scene
            .components::<crate::UiDropdown>()
            .map(|(node, _)| node)
            .collect();
        for node in dropdown_owners {
            if let Some(dropdown) = scene.component_mut::<crate::UiDropdown>(node)? {
                dropdown.open = node == owner && open;
            }
        }
        self.refresh(scene, viewport)?;
        Ok(true)
    }

    /// Applies the current pointer delta to the actively dragged scroll
    /// container. Returns `false` when no drag is active.
    /// # Errors
    /// Rejects a missing/malformed `UiScroll` component.
    pub fn drag_scroll(&mut self, scene: &mut SceneGraph) -> Result<bool, GameplayError> {
        scroll_inertia::drag_scroll(self, scene)
    }

    #[must_use]
    pub fn scroll_drag_active(&self) -> bool {
        self.scroll_drag.is_some() || self.scrollbar_drag.is_some()
    }

    #[must_use]
    pub fn snapshot(&self) -> Option<&SceneUiSnapshot> {
        self.snapshot.as_ref()
    }
    /// Whether `owner` is present in the accepted snapshot and accepts UI
    /// input: authored/inherited `enabled` and every affecting `UiCanvasGroup`
    /// is interactable. Raycast-transparent groups still count as interactive
    /// for keyboard and accessibility activation.
    fn owner_interactive(&self, owner: NodeId) -> bool {
        self.snapshot.as_ref().is_some_and(|snapshot| {
            snapshot
                .elements
                .iter()
                .any(|element| element.owner == owner && element.interactive())
        })
    }
    /// Localized tooltip, dropdown-option and input-hint values resolved for
    /// the latest successful [`Self::refresh`]. Empty before the first refresh
    /// or while no localization table is active.
    #[must_use]
    pub fn localized_extras(&self) -> &SceneUiLocalizedExtras {
        &self.localized
    }
    /// Localized dropdown option labels for an owner from the latest refresh,
    /// when the scene authored a matching `UiLocalizedDropdownOptions`.
    #[must_use]
    pub fn localized_dropdown_options(&self, owner: NodeId) -> Option<&[String]> {
        self.localized
            .dropdown_options
            .get(&owner)
            .map(Vec::as_slice)
    }
    #[must_use]
    pub fn focused_owner(&self) -> Option<NodeId> {
        self.focus
            .focused()
            .and_then(|id| self.bindings.get(&id).map(|(owner, _)| *owner))
    }
    /// Current checkbox/slider value for an owner.
    #[must_use]
    pub fn control_value(&self, owner: NodeId) -> Option<(f32, bool)> {
        self.control_state
            .get(&owner)
            .map(|state| (state.value, state.checked))
    }
    /// Consumes the latest value event. Buttons continue to use the action events.
    pub fn take_control_event(&mut self) -> Option<UiControlEvent> {
        self.pending_control.take()
    }
    /// Moves keyboard focus to the nearest focusable element in `direction`,
    /// measured from element centers; disabled/clipped/non-interactable
    /// elements are skipped.
    #[must_use]
    pub fn focus_direction(&mut self, direction: FocusDirection) -> bool {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return false;
        };
        let focusable = |element: &crate::UiElementSnapshot| {
            element.interactive()
                && element.clip.is_some()
                && (element.descriptor.action.is_some()
                    || element.control.is_some()
                    || element.text_input.is_some()
                    || element.scrollable)
        };
        let current = self.focused_owner();
        let Some(current_owner) = current else {
            let first = snapshot
                .elements
                .iter()
                .find(|element| focusable(element))
                .map(|element| element.owner);
            return first.is_some_and(|owner| self.focus_owner(owner));
        };
        let Some(current_element) = snapshot
            .elements
            .iter()
            .find(|element| element.owner == current_owner)
        else {
            return false;
        };
        let center = |element: &crate::UiElementSnapshot| {
            [
                element.rect[0] + element.rect[2] * 0.5,
                element.rect[1] + element.rect[3] * 0.5,
            ]
        };
        let [cx, cy] = center(current_element);
        let mut best: Option<(f32, NodeId)> = None;
        for element in &snapshot.elements {
            if element.owner == current_owner || !focusable(element) {
                continue;
            }
            let [x, y] = center(element);
            let dx = x - cx;
            let dy = y - cy;
            let score = match direction {
                FocusDirection::Left if dx < -1.0 => -dx + dy.abs() * 0.5,
                FocusDirection::Right if dx > 1.0 => dx + dy.abs() * 0.5,
                FocusDirection::Up if dy < -1.0 => -dy + dx.abs() * 0.5,
                FocusDirection::Down if dy > 1.0 => dy + dx.abs() * 0.5,
                _ => continue,
            };
            if best.is_none_or(|(best_score, _)| score < best_score) {
                best = Some((score, element.owner));
            }
        }
        best.is_some_and(|(_, owner)| self.focus_owner(owner))
    }

    /// Activates a control through its platform-neutral toggle/select/cycle
    /// semantics. Returns the resulting value event, or `None` for ordinary
    /// action buttons.
    #[must_use]
    pub fn activate_control(&mut self, owner: NodeId) -> Option<UiControlEvent> {
        if !self.owner_interactive(owner) {
            return None;
        }
        let binding = self
            .controls
            .values()
            .find(|binding| binding.owner == owner)
            .cloned()?;
        match binding.descriptor.kind {
            UiControlKind::Checkbox => self.toggle_checkbox(binding),
            UiControlKind::RadioButton => self.select_radio(binding),
            UiControlKind::Dropdown | UiControlKind::TabBar => self.cycle_dropdown(binding),
            UiControlKind::Slider | UiControlKind::ProgressBar => return None,
        }
        self.pending_control.clone()
    }

    /// Kind of the focused control, if focus is on a UI control node.
    #[must_use]
    pub fn focused_control_kind(&self) -> Option<UiControlKind> {
        let owner = self.focused_owner()?;
        self.controls
            .values()
            .find(|binding| binding.owner == owner)
            .map(|binding| binding.descriptor.kind)
    }

    /// Sets an explicit control value from an accessibility client. Sliders
    /// clamp/quantize to their authored step; dropdown/tab-bar values round to
    /// the nearest option index.
    pub fn set_control_value(&mut self, owner: NodeId, value: f32) -> Option<UiControlEvent> {
        if !value.is_finite() || !self.owner_interactive(owner) {
            return None;
        }
        let binding = self
            .controls
            .values()
            .find(|binding| binding.owner == owner)
            .cloned()?;
        let state = self.control_state.entry(owner).or_insert(ControlValue {
            value: binding.descriptor.value,
            checked: binding.descriptor.checked,
        });
        let next = match binding.descriptor.kind {
            UiControlKind::Slider | UiControlKind::ProgressBar => {
                let step = if binding.descriptor.step > 0.0 {
                    binding.descriptor.step
                } else {
                    0.0
                };
                let value = value.clamp(binding.descriptor.min, binding.descriptor.max);
                if step > 0.0 {
                    (value / step).round() * step
                } else {
                    value
                }
            }
            UiControlKind::Dropdown | UiControlKind::TabBar => value
                .round()
                .clamp(binding.descriptor.min, binding.descriptor.max),
            UiControlKind::Checkbox | UiControlKind::RadioButton => state.value,
        };
        state.value = next;
        let event = self.control_event(binding);
        self.pending_control = Some(event.clone());
        Some(event)
    }

    /// Adjusts the focused slider or dropdown, emitting one value event.
    /// `direction` is usually `1.0` for AccessKit Increment and `-1.0` for
    /// Decrement; other finite values scale slider steps.
    #[must_use]
    pub fn adjust_focused_control(&mut self, direction: f32) -> Option<UiControlEvent> {
        self.adjust_control(self.focused_owner()?, direction)
    }

    /// Adjusts the requested control without changing keyboard focus.
    #[must_use]
    pub fn adjust_control(&mut self, owner: NodeId, direction: f32) -> Option<UiControlEvent> {
        if !direction.is_finite() || direction == 0.0 || !self.owner_interactive(owner) {
            return None;
        }
        let binding = self
            .controls
            .values()
            .find(|binding| binding.owner == owner)
            .cloned()?;
        let state = self.control_state.entry(owner).or_insert(ControlValue {
            value: binding.descriptor.value,
            checked: binding.descriptor.checked,
        });
        match binding.descriptor.kind {
            UiControlKind::Slider => {
                let step = if binding.descriptor.step > 0.0 {
                    binding.descriptor.step
                } else {
                    (binding.descriptor.max - binding.descriptor.min) * 0.05
                };
                let next = (state.value + step * direction)
                    .clamp(binding.descriptor.min, binding.descriptor.max);
                state.value = quantize(next, binding.descriptor);
            }
            UiControlKind::Dropdown | UiControlKind::TabBar => {
                let next = (state.value + direction.signum())
                    .clamp(binding.descriptor.min, binding.descriptor.max);
                state.value = next.round();
            }
            _ => return None,
        }
        let event = self.control_event(binding);
        self.pending_control = Some(event.clone());
        Some(event)
    }
    fn control_for(
        &self,
        scene: &SceneGraph,
        element: &crate::UiElementSnapshot,
        id: WidgetId,
    ) -> Result<Option<(ControlBinding, ControlValue)>, GameplayError> {
        let Some(control) = scene.component::<UiControl>(element.owner)? else {
            return Ok(None);
        };
        if !control.valid() {
            return Err("invalid game.ui-control.v1 descriptor".into());
        }
        let previous = self.control_state.get(&element.owner).copied().filter(|_| {
            self.controls
                .get(&id)
                .is_some_and(|binding| binding.descriptor.kind == control.kind)
        });
        let state = previous.unwrap_or(ControlValue {
            value: control.value,
            checked: control.checked,
        });
        Ok(Some((
            ControlBinding {
                owner: element.owner,
                descriptor: *control,
                action: element.descriptor.action.clone(),
            },
            state,
        )))
    }

    /// Reconciles scene generation/activity/layout and both UI routers. A failed
    /// descriptor/layout admission preserves the last snapshot and input targets.
    /// Callers must handle failure before drawing/dispatching a deleted old owner.
    /// # Errors
    /// Returns bounded extraction, invalid controls, monotonic identity exhaustion
    /// or router errors.
    pub fn refresh(&mut self, scene: &SceneGraph, viewport: [f32; 2]) -> Result<(), GameplayError> {
        video::validate_video_player_descriptors(scene)?;
        let (mut snapshot, localized) =
            extract_scene_ui_with_localization(scene, viewport, self.capacity)?;
        let mut identities = HashMap::new();
        let mut bindings = BTreeMap::new();
        let mut controls = BTreeMap::new();
        let mut control_state = BTreeMap::new();
        let mut text_inputs = BTreeMap::new();
        let mut visible_text = BTreeSet::new();
        let mut geometry = BTreeMap::new();
        let mut regions = Vec::new();
        let mut order = Vec::new();
        let mut next = self.next;
        for element in &mut snapshot.elements {
            let retained = self.identities.get(&element.owner).copied().filter(|id| {
                self.bindings
                    .get(id)
                    .is_some_and(|(_, action)| *action == element.descriptor.action)
            });
            let id = if let Some(id) = retained {
                id
            } else {
                let id = WidgetId(next);
                next = next.checked_add(1).ok_or("scene UI identity exhausted")?;
                id
            };
            identities.insert(element.owner, id);
            bindings.insert(id, (element.owner, element.descriptor.action.clone()));
            let mut has_control = false;
            if let Some((binding, state)) = self.control_for(scene, element, id)? {
                has_control = true;
                control_state.insert(element.owner, state);
                element.control_state = Some((state.value, state.checked));
                controls.insert(id, binding);
            }
            if let Some(descriptor) = &element.text_input {
                let mut input = self.text_state(element.owner, descriptor);
                input.set_enabled(element.interactive() && element.clip.is_some());
                text_inputs.insert(element.owner, input);
                if element.clip.is_some() && element.interactive() {
                    visible_text.insert(element.owner);
                }
            }
            if let Some(clip) = element.clip {
                let is_dropdown_option = scene
                    .component::<crate::UiDropdownOption>(element.owner)?
                    .is_some();
                let enabled = element.interactive()
                    && (element.descriptor.action.is_some()
                        || has_control
                        || element.text_input.is_some()
                        || element.scrollable
                        || is_dropdown_option);
                geometry.insert(id, clip);
                // A raycast-transparent CanvasGroup subtree has no pointer
                // region at all, so the router sees the next element painted
                // beneath it. Interactable=false keeps a disabled occluder.
                if element.blocks_raycasts {
                    regions.push(HitRegion {
                        id,
                        origin: [clip[0], clip[1]],
                        size: [clip[2], clip[3]],
                        enabled,
                    });
                }
                if enabled {
                    order.push(id);
                }
            }
        }
        // Extraction guarantees finite clipped geometry and unique live owners.
        // Both lists fit the same capacity, so router admission is prevalidated.
        self.pointer.set_regions(&regions)?;
        self.focus.set_order(&order)?;
        self.identities = identities;
        self.bindings = bindings;
        self.controls = controls;
        self.control_state = control_state;
        self.text_inputs = text_inputs;
        self.text_focus = self.text_focus.filter(|owner| visible_text.contains(owner));
        self.text_caret_layouts.clear();
        self.pending_text = None;
        self.geometry = geometry;
        self.reconcile_pointer_drag(&snapshot);
        self.pending_control = None;
        self.next = next;
        self.snapshot = Some(snapshot);
        self.localized = localized;
        self.reconcile_transitions(scene)?;
        self.remember_video_layout(scene);
        Ok(())
    }

    /// Drops pointer drag state whose accepted element no longer qualifies:
    /// a slider that became non-interactable, or a scroll container that
    /// became disabled, non-interactable or raycast-transparent.
    fn reconcile_pointer_drag(&mut self, snapshot: &SceneUiSnapshot) {
        let interactive = |owner: NodeId| {
            snapshot
                .elements
                .iter()
                .any(|element| element.owner == owner && element.interactive())
        };
        self.dragging = self.dragging.filter(|id| {
            self.controls
                .get(id)
                .is_some_and(|binding| binding.descriptor.kind == UiControlKind::Slider)
                && self
                    .bindings
                    .get(id)
                    .is_some_and(|(owner, _)| interactive(*owner))
        });
        self.reconcile_scroll_state(snapshot);
        self.scrollbar_drag = self.scrollbar_drag.filter(|drag| {
            snapshot.elements.iter().any(|element| {
                element.owner == drag.track.owner
                    && element.raycast_target()
                    && element.scrollable
                    && element.clip.is_some()
            })
        });
    }

    /// Updates hover state and resolves a delayed tooltip view.
    /// # Errors
    /// Rejects malformed scene components.
    pub fn update_hover(&mut self, scene: &SceneGraph, dt: f32) -> Result<(), GameplayError> {
        if !dt.is_finite() || dt < 0.0 {
            return Ok(());
        }
        self.advance_transitions(dt);
        let Some(position) = self.pointer.position() else {
            self.hover_owner = None;
            self.hover_elapsed = 0.0;
            self.tooltip = None;
            return Ok(());
        };
        let mut target = None;
        if let Some(snapshot) = &self.snapshot {
            for element in snapshot.elements.iter().rev() {
                if !element.raycast_target()
                    || element.clip.is_none()
                    || position[0] < element.rect[0]
                    || position[1] < element.rect[1]
                    || position[0] > element.rect[0] + element.rect[2]
                    || position[1] > element.rect[1] + element.rect[3]
                {
                    continue;
                }
                if scene
                    .component::<crate::UiTooltip>(element.owner)?
                    .is_some()
                {
                    target = Some((element.owner, element.rect));
                    break;
                }
            }
        }
        if target.map(|(owner, _)| owner) != self.hover_owner {
            self.hover_owner = target.map(|(owner, _)| owner);
            self.hover_elapsed = 0.0;
            self.tooltip = None;
        }
        let Some((owner, anchor)) = target else {
            self.tooltip = None;
            return Ok(());
        };
        self.hover_elapsed += dt;
        let Some(tooltip) = scene.component::<crate::UiTooltip>(owner)? else {
            self.tooltip = None;
            return Ok(());
        };
        let text = self
            .localized
            .tooltips
            .get(&owner)
            .cloned()
            .unwrap_or_else(|| tooltip.text.clone());
        self.tooltip = (self.hover_elapsed >= tooltip.delay).then(|| crate::UiTooltipView {
            owner,
            text,
            font: tooltip.font.clone(),
            anchor,
        });
        Ok(())
    }

    /// Resolved tooltip for the current hover state.
    #[must_use]
    pub fn tooltip(&self) -> Option<&crate::UiTooltipView> {
        self.tooltip.as_ref()
    }

    /// Inspect the layout for the next input without altering focus, capture,
    /// caret, pending events, or the viewport stored in a save. Use the same
    /// retention rules for persistent values as a real refresh.
    ///
    /// # Errors
    /// Returns the same descriptor and capacity errors as [Self::refresh].
    pub fn preview_input(
        &self,
        scene: &SceneGraph,
        viewport: [f32; 2],
    ) -> Result<Self, GameplayError> {
        let mut preview = Self::new(self.capacity);
        preview.bindings.clone_from(&self.bindings);
        preview.identities.clone_from(&self.identities);
        preview.controls.clone_from(&self.controls);
        preview.control_state.clone_from(&self.control_state);
        preview.text_inputs.clone_from(&self.text_inputs);
        preview.next = self.next;
        preview.refresh(scene, viewport)?;
        Ok(preview)
    }

    /// Do not synthesize a second press while a physical press is outstanding.
    #[must_use]
    pub fn pointer_held(&self) -> bool {
        self.pointer.held() || self.scrollbar_drag.is_some()
    }

    /// Input geometry for diagnostics. Disabled regions occlude lower widgets.
    pub fn pointer_regions(&self) -> impl DoubleEndedIterator<Item = (NodeId, HitRegion)> + '_ {
        self.pointer.regions().iter().filter_map(|region| {
            self.bindings
                .get(&region.id)
                .map(|(owner, _)| (*owner, *region))
        })
    }

    /// Topmost element and whether it accepts a press. Does not move the pointer.
    #[must_use]
    pub fn pointer_target(&self, cursor: [f32; 2]) -> Option<(NodeId, bool)> {
        let hit = self.pointer.hit_at(cursor)?;
        Some((self.bindings.get(&hit.id)?.0, hit.enabled))
    }

    /// Whether the actual topmost region accepts input at this point.
    #[must_use]
    pub fn interactive_at(&self, cursor: [f32; 2]) -> bool {
        self.pointer_target(cursor)
            .is_some_and(|(_, enabled)| enabled)
    }

    /// Publish rendered caret boundaries for one editable field. Call after
    /// `refresh` and before pointer press; the next `refresh` or `cancel`
    /// clears published layouts. Invalid metrics are ignored.
    pub fn set_text_caret_layout(&mut self, owner: NodeId, layout: TextCaretLayout) {
        if layout.origin_x.is_finite()
            && layout.advance.is_finite()
            && layout.advance >= 0.0
            && layout.clip.iter().all(|value| value.is_finite())
            && layout.text_len <= 64 * 1024
        {
            self.text_caret_layouts.insert(owner, layout);
        }
    }

    pub fn pointer_move(&mut self, position: Option<[f32; 2]>) -> bool {
        let moved = self.pointer.move_to(position);
        self.resolve_transition_targets();
        if let Some(id) = self.dragging
            && let Some(position) = position
        {
            self.update_slider(id, position);
            return true;
        }
        moved
    }
    /// Disabled visual regions still consume/occlude pointer presses.
    /// # Errors
    /// Reports an inconsistent focus target; successful refresh prevalidates it.
    pub fn pointer_press(&mut self) -> Result<bool, GameplayError> {
        self.pointer_press_with_shift(false)
    }

    /// Pointer press with Shift-click semantics for editable text fields. A
    /// Shift press extends the selection from the current anchor/caret to the
    /// clicked byte boundary; a plain press collapses the selection and places
    /// the caret at the clicked boundary. Focus, hit-testing, pointer-away and
    /// focus-loss behavior are shared with [`Self::pointer_press`].
    /// # Errors
    /// Reports an inconsistent focus target; successful refresh prevalidates it.
    pub fn pointer_press_with_shift(&mut self, shift: bool) -> Result<bool, GameplayError> {
        self.cancel_scroll_inertia();
        let was_held = self.pointer.held();
        let result = self.pointer.press();
        if was_held {
            return Ok(result.consumed);
        }
        self.release_scroll_drag(false);
        self.keyboard_navigation = false;
        let target = match result.action {
            PointerAction::Press(id) => Some(id),
            _ => None,
        };
        self.focus.focus_to(target)?;
        // Pointer focus replaces text editing focus; pressing a non-text
        // element or empty space must stop routing text to the previous field.
        self.focus_text_from_focus();
        // An editable field click places or extends the caret at the clicked
        // character boundary; non-text presses leave the text caret untouched.
        self.place_text_caret_at_pointer(shift);
        if let Some(id) = target
            && let Some(binding) = self.controls.get(&id).cloned()
            && binding.descriptor.kind == UiControlKind::Slider
        {
            self.dragging = Some(id);
            if let Some(position) = self.pointer.position() {
                self.update_slider(id, position);
            }
        }
        if let Some(owner) = target.and_then(|id| self.bindings.get(&id).map(|(owner, _)| *owner))
            && !target.is_some_and(|id| self.controls.contains_key(&id))
            && self.snapshot.as_ref().is_some_and(|snapshot| {
                snapshot.elements.iter().any(|element| {
                    element.owner == owner && element.scrollable && element.raycast_target()
                })
            })
        {
            self.begin_scroll_drag(owner, self.pointer.position().unwrap_or([0.0; 2]));
        }
        self.resolve_transition_targets();
        Ok(result.consumed)
    }

    fn place_text_caret_at_pointer(&mut self, shift: bool) {
        let Some(owner) = self.text_focus else {
            return;
        };
        let Some(cursor) = self.pointer.position() else {
            return;
        };
        let Some(offset) = self.clicked_text_caret(owner, cursor) else {
            return;
        };
        if let Some(input) = self.text_inputs.get_mut(&owner) {
            let anchor = if shift {
                let cursor = input.cursor();
                input.selection().map_or(
                    cursor,
                    |(start, end)| {
                        if cursor == end { start } else { end }
                    },
                )
            } else {
                offset
            };
            let _ = input.set_selection(anchor, offset);
        }
    }

    fn clicked_text_caret(&self, owner: NodeId, click: [f32; 2]) -> Option<usize> {
        // Caret layouts are prepared from the painted (possibly masked) text;
        // map the display boundary back to the raw runtime byte offset.
        let text = self.text_input_display_value(owner)?;
        let display_byte = if let Some(layout) = self.text_caret_layouts.get(&owner)
            && let Some(byte) = layout.caret_byte_at(click[0], click[1], &text)
        {
            byte
        } else {
            let element = self
                .snapshot
                .as_ref()?
                .elements
                .iter()
                .find(|element| element.owner == owner)?;
            caret::fallback_caret_byte(element, &text, click)?
        };
        self.text_input_raw_cursor(owner, display_byte)
    }

    /// Moves keyboard focus to a known UI owner. Used by accessibility Focus
    /// actions; unknown or unmapped owners are ignored.
    pub fn focus_owner(&mut self, owner: NodeId) -> bool {
        let Some(id) = self.identities.get(&owner).copied() else {
            return false;
        };
        if self.focus.focus_to(Some(id)).is_err() {
            return false;
        }
        self.focus_text_from_focus();
        self.resolve_transition_targets();
        true
    }

    fn event(&self, id: WidgetId) -> Option<UiActionEvent> {
        self.bindings.get(&id).and_then(|(owner, action)| {
            action.as_ref().map(|action| UiActionEvent {
                owner: *owner,
                action: action.clone(),
            })
        })
    }
    pub fn pointer_release(&mut self) -> (bool, Option<UiActionEvent>) {
        self.scrollbar_drag = None;
        self.release_scroll_drag(true);
        let result = self.pointer.release();
        let mut event = None;
        match result.action {
            PointerAction::Release { id, clicked: true } => {
                // The accepted snapshot admits the target; a stale capture
                // whose owner became non-interactable without a refresh must
                // not dispatch an action or toggle a control.
                let admitted = self
                    .bindings
                    .get(&id)
                    .is_some_and(|(owner, _)| self.owner_interactive(*owner));
                if admitted {
                    if let Some(binding) = self.controls.get(&id).cloned() {
                        match binding.descriptor.kind {
                            UiControlKind::Checkbox => self.toggle_checkbox(binding),
                            UiControlKind::RadioButton => self.select_radio(binding),
                            UiControlKind::Slider => {
                                if let Some(position) = self.pointer.position() {
                                    self.update_slider(id, position);
                                }
                                self.dragging = None;
                                self.pending_control = Some(self.control_event(binding));
                            }
                            UiControlKind::ProgressBar => {}
                            UiControlKind::Dropdown | UiControlKind::TabBar => {}
                        }
                    } else {
                        event = self.event(id);
                    }
                } else if self.dragging == Some(id) {
                    self.dragging = None;
                }
            }
            PointerAction::Release { id, clicked: false } if self.dragging == Some(id) => {
                self.dragging = None;
            }
            _ => {}
        }
        self.resolve_transition_targets();
        (result.consumed, event)
    }
    fn control_event(&self, binding: ControlBinding) -> UiControlEvent {
        let state = self
            .control_state
            .get(&binding.owner)
            .copied()
            .unwrap_or(ControlValue {
                value: binding.descriptor.value,
                checked: binding.descriptor.checked,
            });
        UiControlEvent {
            owner: binding.owner,
            action: binding.action.clone(),
            kind: binding.descriptor.kind,
            value: state.value,
            checked: state.checked,
        }
    }
    fn toggle_checkbox(&mut self, binding: ControlBinding) {
        let state = self
            .control_state
            .entry(binding.owner)
            .or_insert(ControlValue {
                value: binding.descriptor.value,
                checked: binding.descriptor.checked,
            });
        state.checked = !state.checked;
        state.value = if state.checked { 1.0 } else { 0.0 };
        self.pending_control = Some(self.control_event(binding));
    }
    fn select_radio(&mut self, binding: ControlBinding) {
        let group = binding.descriptor.group;
        let peers: Vec<_> = self
            .controls
            .values()
            .filter(|other| {
                other.descriptor.kind == UiControlKind::RadioButton
                    && other.descriptor.group == group
            })
            .map(|other| (other.owner, other.descriptor))
            .collect();
        for (owner, descriptor) in peers {
            let state = self.control_state.entry(owner).or_insert(ControlValue {
                value: descriptor.value,
                checked: descriptor.checked,
            });
            state.checked = owner == binding.owner;
            state.value = if state.checked { 1.0 } else { 0.0 };
        }
        self.pending_control = Some(self.control_event(binding));
    }

    fn cycle_dropdown(&mut self, binding: ControlBinding) {
        let state = self
            .control_state
            .entry(binding.owner)
            .or_insert(ControlValue {
                value: binding.descriptor.value,
                checked: false,
            });
        let next = if state.value >= binding.descriptor.max {
            binding.descriptor.min
        } else {
            (state.value + 1.0).min(binding.descriptor.max)
        };
        state.value = next;
        self.pending_control = Some(self.control_event(binding));
    }

    fn update_slider(&mut self, id: WidgetId, position: [f32; 2]) {
        let Some(binding) = self.controls.get(&id).cloned() else {
            return;
        };
        if binding.descriptor.kind != UiControlKind::Slider {
            return;
        }
        let Some(rect) = self.geometry.get(&id).copied() else {
            return;
        };
        let descriptor = binding.descriptor;
        let value = descriptor.slider_value_at(position, rect);
        let state = self
            .control_state
            .entry(binding.owner)
            .or_insert(ControlValue {
                value,
                checked: false,
            });
        let changed = state.value != value;
        state.value = value;
        if changed {
            self.pending_control = Some(self.control_event(binding));
        }
    }
    pub fn traverse(&mut self, reverse: bool) {
        self.keyboard_navigation = true;
        self.focus.traverse(reverse);
        self.resolve_transition_targets();
    }

    /// Whether Tab entered keyboard/gamepad UI navigation mode. Spatial arrows
    /// only steal gameplay keys while this mode is active; pointer presses exit.
    #[must_use]
    pub fn keyboard_navigation_active(&self) -> bool {
        self.keyboard_navigation
    }

    /// Toggles keyboard/gamepad navigation mode. Entering mode focuses the first
    /// element (or keeps the current one); leaving mode restores gameplay keys.
    pub fn toggle_keyboard_navigation(&mut self) {
        if self.keyboard_navigation {
            self.keyboard_navigation = false;
            self.key_press();
            let _ = self.key_release();
        } else {
            self.traverse(false);
        }
    }
    /// Native adapters supply one combined activation edge for Enter/Space.
    pub fn key_press(&mut self) {
        self.focus.press();
        self.resolve_transition_targets();
    }
    /// Cancel a pending press without firing a button or changing a control's value.
    pub fn cancel_key_press(&mut self) {
        self.focus.release();
        self.resolve_transition_targets();
    }
    pub fn key_release(&mut self) -> Option<UiActionEvent> {
        let event = match self.focus.release() {
            KeyAction::Release { id, clicked: true }
                if self
                    .bindings
                    .get(&id)
                    .is_some_and(|(owner, _)| self.owner_interactive(*owner)) =>
            {
                if let Some(binding) = self.controls.get(&id).cloned()
                    && binding.descriptor.kind == UiControlKind::Checkbox
                {
                    self.toggle_checkbox(binding);
                    None
                } else if let Some(binding) = self.controls.get(&id).cloned()
                    && binding.descriptor.kind == UiControlKind::RadioButton
                {
                    self.select_radio(binding);
                    None
                } else if let Some(binding) = self.controls.get(&id).cloned()
                    && matches!(
                        binding.descriptor.kind,
                        UiControlKind::Dropdown | UiControlKind::TabBar
                    )
                {
                    self.cycle_dropdown(binding);
                    None
                } else {
                    self.event(id)
                }
            }
            _ => None,
        };
        self.resolve_transition_targets();
        event
    }
    pub fn cancel(&mut self) {
        self.keyboard_navigation = false;
        self.pointer.cancel();
        self.focus.cancel();
        self.text_focus = None;
        self.text_caret_layouts.clear();
        self.cancel_scroll_input();
        self.end_scrollbar_drag();
        self.dragging = None;
        self.pending_control = None;
        self.pending_text = None;
        self.resolve_transition_targets();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::{
        TextCursorMove, UiControl, UiControlKind, UiElement, UiText, UiTextAlign, UiTextAlignment,
        UiTextBestFit, UiTextInput, UiTextVAlign, extract_scene_ui,
    };
    use voxy_scene::{ObjectId, Transform};
    use voxy_text::{FontLimits, TextFont};

    fn element_at(origin: [f32; 2], size: [f32; 2], action: Option<&str>) -> UiElement {
        let mut element = element(action);
        element.origin = origin;
        element.size = size;
        element
    }

    fn text_field(
        text: &str,
        size: f32,
        align: UiTextAlign,
        origin: [f32; 2],
        field_size: [f32; 2],
    ) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut ui = element_at(origin, field_size, None);
        ui.text = Some(UiText {
            font: "interface".into(),
            content: text.into(),
            size,
            color: [1.0; 4],
        });
        scene.insert_component(owner, ui).unwrap();
        scene
            .insert_component(
                owner,
                UiTextAlignment {
                    align,
                    vertical: UiTextVAlign::Center,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: text.into(),
                    max_bytes: 64,
                    ..Default::default()
                },
            )
            .unwrap();
        (scene, owner)
    }

    fn click_text(ui: &mut SceneUiRuntime, point: [f32; 2]) -> bool {
        ui.pointer_move(Some(point));
        let consumed = ui.pointer_press().unwrap();
        let _ = ui.pointer_release();
        consumed
    }

    fn click_text_shift(ui: &mut SceneUiRuntime, point: [f32; 2], shift: bool) -> bool {
        ui.pointer_move(Some(point));
        let consumed = ui.pointer_press_with_shift(shift).unwrap();
        let _ = ui.pointer_release();
        consumed
    }

    fn unicode_font() -> Option<TextFont> {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())?;
        TextFont::parse(
            &bytes,
            FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .ok()
    }

    struct PreparedCaretFixture {
        scene: SceneGraph,
        owner: NodeId,
        layout: TextCaretLayout,
        origins: Vec<(usize, f32)>,
        advance: f32,
        positions: Vec<(usize, f32)>,
    }

    fn prepared_caret_fixture(text: &str, font: &TextFont) -> Option<PreparedCaretFixture> {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut ui = element_at([0.0, 0.0], [1.0, 0.5], None);
        ui.text = Some(UiText {
            font: "rtl".into(),
            content: text.into(),
            size: 24.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, ui).ok()?;
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: text.into(),
                    max_bytes: 64,
                    ..Default::default()
                },
            )
            .ok()?;
        scene
            .insert_component(
                owner,
                UiTextAlignment {
                    align: UiTextAlign::Start,
                    vertical: UiTextVAlign::Center,
                },
            )
            .ok()?;
        let snapshot = extract_scene_ui(&scene, [200.0, 100.0], 128).ok()?;
        let runs = crate::prepare_ui_text(&snapshot, |_| Some(font)).ok()?;
        let label = runs.iter().find(|label| label.owner == owner)?;
        let layout = TextCaretLayout::from_prepared(label)?;
        let positions = label.run.caret_positions(text)?;
        let origins = label
            .run
            .glyphs()
            .iter()
            .map(|glyph| (glyph.cluster as usize, glyph.origin[0]))
            .collect::<Vec<_>>();
        Some(PreparedCaretFixture {
            scene,
            owner,
            layout,
            origins,
            advance: label.run.advance()[0],
            positions,
        })
    }

    #[test]
    fn shared_pointer_focus_disabled_occlusion_and_generation_replacement() {
        let mut scene = SceneGraph::new(2);
        let lower = scene.spawn(None, Transform::default()).unwrap();
        let upper = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(lower, element(Some("lower")))
            .unwrap();
        let mut disabled = element(Some("upper"));
        disabled.layer = 1;
        disabled.enabled = false;
        scene.insert_component(upper, disabled).unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([50.0; 2]));
        assert!(ui.pointer_press().unwrap());
        assert!(ui.pointer_release().1.is_none());
        assert!(!ui.interactive_at([50.; 2]));
        assert_eq!(ui.pointer_target([50.; 2]), Some((upper, false)));
        ui.traverse(false);
        assert_eq!(ui.focused_owner(), Some(lower));
        ui.key_press();
        assert_eq!(ui.key_release().unwrap().action, "lower");
        scene.set_active(upper, false).unwrap();
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([50.0; 2]));
        ui.pointer_press().unwrap();
        scene.remove_subtree(lower).unwrap();
        let replacement = scene.spawn(None, Transform::default()).unwrap();
        assert_ne!(lower, replacement);
        scene
            .insert_component(replacement, element(Some("replacement")))
            .unwrap();
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(ui.pointer_release().1, None);
        ui.pointer_press().unwrap();
        assert_eq!(ui.pointer_release().1.unwrap().owner, replacement);
    }
    #[test]
    fn focused_text_input_edits_and_checkpoints() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, element(None)).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: "ab".into(),
                    max_bytes: 8,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([50.0; 2]));
        ui.pointer_press().unwrap();
        assert_eq!(ui.text_focus(), Some(owner));
        assert_eq!(ui.text_value(owner), Some("ab"));
        assert_eq!(ui.text_cursor(owner), Some(2));
        assert_eq!(ui.text_selection(owner), None);
        let event = ui.insert_text("cd").unwrap().unwrap();
        assert_eq!(event.text, "abcd");
        assert_eq!(ui.backspace_text().unwrap().text, "abc");
        let event = ui.move_text_cursor(TextCursorMove::Home, false).unwrap();
        assert_eq!(event.cursor, 0);
        ui.select_all_text();
        assert_eq!(ui.text_selection(owner), Some((0, 3)));
        let event = ui.insert_text("z").unwrap().unwrap();
        assert_eq!(event.text, "z");
        assert_eq!(ui.text_value(owner), Some("z"));
        ui.select_all_text();
        assert_eq!(ui.copy_text().as_deref(), Some("z"));
        let (cut, event) = ui.cut_text().unwrap().unwrap();
        assert_eq!(cut, "z");
        assert_eq!(event.text, "");
        ui.paste_text("xy").unwrap();
        assert_eq!(ui.text_value(owner), Some("xy"));
        assert_eq!(ui.undo_text().unwrap().text, "");
        assert_eq!(ui.redo_text().unwrap().text, "xy");
        ui.backspace_word_text().unwrap();
        assert_eq!(ui.text_value(owner), Some(""));
        ui.insert_text("xy").unwrap();
        ui.move_text_cursor(TextCursorMove::Home, false);
        ui.delete_word_text().unwrap();
        assert_eq!(ui.text_value(owner), Some(""));
        ui.select_all_text();
        ui.insert_text("z").unwrap();

        let id = ObjectId("input".into());
        let saved = ui
            .checkpoint(|node| (node == owner).then(|| id.clone()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        let saved = SceneUiCheckpoint::from_json(&json, 65536).unwrap();
        let mut target = SceneGraph::new(1);
        let fresh = target.spawn(None, Transform::default()).unwrap();
        let restored = saved
            .prepare(&target, |key| (key == &id).then_some(fresh), 1, 65536)
            .unwrap();
        assert_eq!(restored.text_value(fresh), Some("z"));
        assert_eq!(restored.text_focus(), Some(fresh));
    }

    #[test]
    fn text_caret_layout_maps_char_boundaries_and_clamps() {
        let text = "aé!";
        let layout = TextCaretLayout {
            origin_x: 10.0,
            advance: 25.0,
            clip: [0.0, 0.0, 100.0, 20.0],
            boundaries: vec![(0, 10.0), (1, 16.0), (2, 17.0), (3, 25.0), (4, 35.0)],
            text_len: 4,
            lines: Vec::new(),
        };
        for x in [0.0, 10.0, 13.0, 16.0, 18.0, 24.0, 30.0, 35.0, 80.0] {
            let byte = layout.caret_byte(x, text).unwrap();
            assert!(text.is_char_boundary(byte), "x={x} byte={byte}");
            assert_ne!(byte, 2, "mid-character byte must never be returned");
        }
        assert_eq!(layout.caret_byte(0.0, text), Some(0));
        assert_eq!(layout.caret_byte(13.0, text), Some(0));
        assert_eq!(layout.caret_byte(15.0, text), Some(1));
        assert_eq!(layout.caret_byte(21.0, text), Some(3));
        assert_eq!(layout.caret_byte(80.0, text), Some(4));
        assert_eq!(layout.caret_byte(10.0, "aé"), None);
        assert_eq!(layout.caret_byte(f32::NAN, text), None);
        let empty = TextCaretLayout {
            origin_x: 10.0,
            advance: 0.0,
            clip: [0.0, 0.0, 100.0, 20.0],
            boundaries: vec![(0, 10.0)],
            text_len: 0,
            lines: Vec::new(),
        };
        assert_eq!(empty.caret_byte(200.0, ""), Some(0));
    }

    #[test]
    fn pointer_click_places_text_caret_with_logical_fallback() {
        // Start-aligned "ABCD" at 20px: fallback 0.55 em => 11px per scalar.
        let (scene, owner) = text_field("ABCD", 20.0, UiTextAlign::Start, [0.0, 0.0], [1.0, 0.5]);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [200.0, 100.0]).unwrap();
        assert!(click_text(&mut ui, [22.0, 10.0]));
        assert_eq!(ui.text_focus(), Some(owner));
        assert_eq!(ui.text_cursor(owner), Some(2));
        assert_eq!(ui.text_selection(owner), None);
        // Left edge and right padding clamp to the text span.
        assert!(click_text(&mut ui, [1.0, 10.0]));
        assert_eq!(ui.text_cursor(owner), Some(0));
        assert!(click_text(&mut ui, [150.0, 10.0]));
        assert_eq!(ui.text_cursor(owner), Some(4));
        // Center-aligned text clamps padding on both sides.
        let (centered, centered_owner) =
            text_field("ABCD", 20.0, UiTextAlign::Center, [0.0, 0.0], [1.0, 0.5]);
        let mut centered_ui = SceneUiRuntime::new(1);
        centered_ui.refresh(&centered, [200.0, 100.0]).unwrap();
        assert!(click_text(&mut centered_ui, [10.0, 10.0]));
        assert_eq!(centered_ui.text_cursor(centered_owner), Some(0));
        assert!(click_text(&mut centered_ui, [100.0, 10.0]));
        assert_eq!(centered_ui.text_cursor(centered_owner), Some(2));
        assert!(click_text(&mut centered_ui, [190.0, 10.0]));
        assert_eq!(centered_ui.text_cursor(centered_owner), Some(4));
        // Empty fields always place the caret at byte zero.
        let (empty, empty_owner) = text_field("", 20.0, UiTextAlign::Start, [0.0, 0.0], [1.0, 0.5]);
        let mut empty_ui = SceneUiRuntime::new(1);
        empty_ui.refresh(&empty, [200.0, 100.0]).unwrap();
        assert!(click_text(&mut empty_ui, [50.0, 10.0]));
        assert_eq!(empty_ui.text_cursor(empty_owner), Some(0));
        assert_eq!(empty_ui.text_selection(empty_owner), None);
        empty_ui.insert_text("hi").unwrap();
        assert_eq!(empty_ui.text_value(empty_owner), Some("hi"));
    }

    #[test]
    fn pointer_click_logical_fallback_accounts_for_character_spacing() {
        let (scene, owner) = text_field("ABCD", 20.0, UiTextAlign::Start, [0.0, 0.0], [1.0, 0.5]);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [200.0, 100.0]).unwrap();
        // 0.55 em at 20 px is 11 px per scalar: x=22 picks byte 2.
        assert!(click_text(&mut ui, [22.0, 10.0]));
        assert_eq!(ui.text_cursor(owner), Some(2));

        let (spaced_scene, spaced_owner) =
            text_field("ABCD", 20.0, UiTextAlign::Start, [0.0, 0.0], [1.0, 0.5]);
        let mut spaced_scene = spaced_scene;
        spaced_scene
            .insert_component(
                spaced_owner,
                crate::UiTextSpacing {
                    word_spacing: 0.0,
                    line_spacing: 1.0,
                    character_spacing: 10.0,
                },
            )
            .unwrap();
        let mut spaced = SceneUiRuntime::new(1);
        spaced.refresh(&spaced_scene, [200.0, 100.0]).unwrap();
        // Fallback advance per scalar is now 11 + 10 = 21 px.
        assert!(click_text(&mut spaced, [22.0, 10.0]));
        assert_eq!(spaced.text_cursor(spaced_owner), Some(1));
        assert!(click_text(&mut spaced, [43.0, 10.0]));
        assert_eq!(spaced.text_cursor(spaced_owner), Some(2));
    }

    #[test]
    fn best_fit_prepared_layout_drives_click_and_shift_selection() {
        let Some(font) = unicode_font() else {
            return;
        };
        let (mut scene, owner) =
            text_field("Pilot", 20.0, UiTextAlign::Start, [0.0, 0.0], [0.9, 0.5]);
        scene
            .insert_component(
                owner,
                UiTextBestFit {
                    min_size: 8.0,
                    max_size: 32.0,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
        let labels =
            crate::prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((owner, 5))).unwrap();
        let label = labels.iter().find(|label| label.owner == owner).unwrap();
        assert_eq!(label.font_size, 32.0, "the wide field picks the max size");
        assert_eq!(label.source.size, 20.0);
        let layout = TextCaretLayout::from_prepared(label).unwrap();
        let x_of = |byte: usize| {
            layout
                .boundaries
                .iter()
                .filter(|(at, _)| *at == byte)
                .map(|(_, x)| *x)
                .fold(f32::INFINITY, f32::min)
        };
        assert!(x_of(2).is_finite() && x_of(4).is_finite());

        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [200.0, 100.0]).unwrap();
        ui.set_text_caret_layout(owner, layout.clone());
        assert!(click_text(&mut ui, [x_of(2), 10.0]));
        assert_eq!(ui.text_cursor(owner), Some(2));
        assert_eq!(ui.text_selection(owner), None);
        assert!(click_text_shift(&mut ui, [x_of(4), 10.0], true));
        assert_eq!(ui.text_selection(owner), Some((2, 4)));
        assert_eq!(ui.text_cursor(owner), Some(4));

        // Without the published chosen-size layout the logical fallback still
        // estimates from the authored UiText.size (20 px => 11 px/scalar).
        let mut fallback = SceneUiRuntime::new(1);
        fallback.refresh(&scene, [200.0, 100.0]).unwrap();
        assert!(click_text(&mut fallback, [x_of(2), 10.0]));
        assert_ne!(fallback.text_cursor(owner), Some(2));
    }

    #[test]
    fn published_caret_layout_overrides_fallback_and_collapses_selection() {
        let (scene, owner) = text_field("AB!", 20.0, UiTextAlign::Start, [0.0, 0.0], [0.5, 0.5]);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [200.0, 100.0]).unwrap();
        ui.set_text_caret_layout(
            owner,
            TextCaretLayout {
                origin_x: 10.0,
                advance: 30.0,
                clip: [0.0, 0.0, 100.0, 50.0],
                boundaries: vec![(0, 10.0), (1, 22.0), (2, 30.0), (3, 40.0)],
                text_len: 3,
                lines: Vec::new(),
            },
        );
        // Exact boundaries put x=22 on byte 1; the fallback would choose byte 2.
        assert!(click_text(&mut ui, [22.0, 10.0]));
        assert_eq!(ui.text_cursor(owner), Some(1));
        assert_eq!(ui.text_selection(owner), None);
        // Clicking collapses an existing selection at the clicked boundary.
        ui.select_all_text();
        assert_eq!(ui.text_selection(owner), Some((0, 3)));
        assert!(click_text(&mut ui, [30.0, 10.0]));
        assert_eq!(ui.text_selection(owner), None);
        assert_eq!(ui.text_cursor(owner), Some(2));
        // refresh clears transient metrics: x=22 falls back to byte 2.
        ui.refresh(&scene, [200.0, 100.0]).unwrap();
        assert!(click_text(&mut ui, [22.0, 10.0]));
        assert_eq!(ui.text_cursor(owner), Some(2));
        // Clicking empty space still clears text focus.
        assert!(!click_text(&mut ui, [150.0, 75.0]));
        assert_eq!(ui.text_focus(), None);
    }

    #[test]
    fn published_caret_layout_respects_utf8_boundaries() {
        let (scene, owner) = text_field("aé!", 20.0, UiTextAlign::Start, [0.0, 0.0], [1.0, 0.5]);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [200.0, 100.0]).unwrap();
        ui.set_text_caret_layout(
            owner,
            TextCaretLayout {
                origin_x: 0.0,
                advance: 35.0,
                clip: [0.0, 0.0, 200.0, 50.0],
                // Byte 2 is inside 'é' and must never be chosen.
                boundaries: vec![(0, 0.0), (1, 10.0), (2, 15.0), (3, 25.0), (4, 35.0)],
                text_len: 4,
                lines: Vec::new(),
            },
        );
        for (x, expected) in [
            (6.0, 1),
            (12.0, 1),
            (18.0, 3),
            (30.0, 3),
            (34.0, 4),
            (190.0, 4),
        ] {
            assert!(click_text(&mut ui, [x, 10.0]));
            let cursor = ui.text_cursor(owner).unwrap();
            assert_eq!(cursor, expected, "x={x}");
            assert!("aé!".is_char_boundary(cursor));
        }
    }

    #[test]
    fn pointer_click_ignores_stale_caret_metrics() {
        let (scene, owner) = text_field("AB", 20.0, UiTextAlign::Start, [0.0, 0.0], [1.0, 0.5]);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [200.0, 100.0]).unwrap();
        ui.set_text_caret_layout(
            owner,
            TextCaretLayout {
                origin_x: 0.0,
                advance: 90.0,
                clip: [0.0, 0.0, 200.0, 50.0],
                boundaries: vec![(0, 0.0), (1, 30.0), (2, 60.0), (3, 90.0)],
                text_len: 3,
                lines: Vec::new(),
            },
        );
        assert!(click_text(&mut ui, [22.0, 10.0]));
        // Stale metrics (text_len 3 vs "AB") are ignored; fallback gives byte 2.
        assert_eq!(ui.text_cursor(owner), Some(2));
    }

    fn assert_caret_clicks(
        ui: &mut SceneUiRuntime,
        owner: NodeId,
        text: &str,
        clicks: &[(f32, usize)],
    ) {
        for &(x, expected) in clicks {
            assert!(click_text(ui, [x, 10.0]));
            assert_eq!(ui.text_value(owner), Some(text));
            assert_eq!(ui.text_cursor(owner), Some(expected), "x={x} text={text:?}");
            assert!(text.is_char_boundary(expected));
        }
    }

    #[test]
    fn text_caret_layout_maps_rtl_logical_edges() {
        let text = "אבג";
        let layout = TextCaretLayout {
            origin_x: 0.0,
            advance: 36.09,
            clip: [0.0, 0.0, 200.0, 50.0],
            boundaries: vec![(0, 36.09), (2, 23.58), (4, 9.57), (6, 0.0)],
            text_len: 6,
            lines: Vec::new(),
        };
        // RTL logical start (byte 0) is the visual right edge and logical end
        // (byte 6) the visual left edge; visual gaps map to logical boundaries
        // in descending visual order.
        assert_eq!(layout.caret_byte(0.0, text), Some(6));
        assert_eq!(layout.caret_byte(36.0, text), Some(0));
        assert_eq!(layout.caret_byte(20.0, text), Some(2));
        assert_eq!(layout.caret_byte(10.0, text), Some(4));
        for x in [0.0, 5.0, 10.0, 20.0, 30.0, 36.0] {
            assert!(text.is_char_boundary(layout.caret_byte(x, text).unwrap()));
        }
    }

    #[test]
    fn scrolled_caret_layout_ignores_hidden_offclip_boundaries() {
        let text = "A".repeat(21);
        let layout = TextCaretLayout {
            origin_x: 0.0,
            advance: 76.8,
            clip: [0.0, 0.0, 76.8, 40.0],
            boundaries: vec![
                (16, -6.12),
                (17, 15.96),
                (18, 35.0),
                (19, 55.0),
                (20, 75.0),
                (21, 90.0),
            ],
            text_len: 21,
            lines: Vec::new(),
        };
        // Hidden prefix (byte 16 at -6.12) and clipped suffix (byte 21 at 90)
        // must never win a click; left-edge clicks choose the first visible
        // boundary (byte 17 at 15.96), right-edge clicks the last visible one.
        assert_eq!(layout.caret_byte(0.15, &text), Some(17));
        assert_eq!(layout.caret_byte(50.0, &text), Some(19));
        assert_eq!(layout.caret_byte(76.0, &text), Some(20));
        let wide = TextCaretLayout {
            clip: [0.0, 0.0, 200.0, 40.0],
            ..layout
        };
        assert_eq!(wide.caret_byte(0.15, &text), Some(17));
        let short = TextCaretLayout {
            origin_x: 0.0,
            advance: 22.0,
            clip: [0.0, 0.0, 200.0, 40.0],
            boundaries: vec![(0, 0.0), (1, 11.0), (2, 22.0)],
            text_len: 2,
            lines: Vec::new(),
        };
        assert_eq!(short.caret_byte(0.0, "AB"), Some(0));
        assert_eq!(short.caret_byte(11.0, "AB"), Some(1));
        assert_eq!(short.caret_byte(200.0, "AB"), Some(2));
        let clipped = TextCaretLayout {
            clip: [0.0, 0.0, 10.0, 40.0],
            ..short
        };
        assert_eq!(clipped.caret_byte(9.0, "AB"), Some(0));
    }

    #[test]
    fn pointer_click_uses_bidi_fallback_for_rtl_and_mixed_runs() {
        let (scene, owner) = text_field("אבג", 20.0, UiTextAlign::Start, [0.0, 0.0], [1.0, 0.5]);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [200.0, 100.0]).unwrap();
        // Uniform 0.55 em fallback: RTL boundaries are byte 0@33, 2@22, 4@11, 6@0.
        assert_caret_clicks(&mut ui, owner, "אבג", &[(0.5, 6), (32.5, 0), (19.5, 2)]);

        let (ltr_first, ltr_owner) =
            text_field("abc אבג", 20.0, UiTextAlign::Start, [0.0, 0.0], [1.0, 0.5]);
        let mut ltr_ui = SceneUiRuntime::new(1);
        ltr_ui.refresh(&ltr_first, [200.0, 100.0]).unwrap();
        assert_caret_clicks(
            &mut ltr_ui,
            ltr_owner,
            "abc אבג",
            &[
                (0.5, 0),
                (30.0, 3),
                (44.5, 4),
                (55.0, 8),
                (66.0, 6),
                (76.5, 4),
            ],
        );

        let (rtl_first, rtl_owner) =
            text_field("אבג abc", 20.0, UiTextAlign::Start, [0.0, 0.0], [1.0, 0.5]);
        let mut rtl_ui = SceneUiRuntime::new(1);
        rtl_ui.refresh(&rtl_first, [200.0, 100.0]).unwrap();
        assert_caret_clicks(
            &mut rtl_ui,
            rtl_owner,
            "אבג abc",
            &[
                (0.5, 7),
                (11.5, 8),
                (22.5, 9),
                (33.5, 7),
                (44.5, 6),
                (76.5, 0),
            ],
        );
    }

    #[test]
    fn shift_click_extends_text_selection_from_anchor_and_plain_click_collapses() {
        let (scene, owner) = text_field("ABCD", 20.0, UiTextAlign::Start, [0.0, 0.0], [0.5, 0.5]);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [200.0, 100.0]).unwrap();
        // Plain click places the caret at byte 1 and clears any selection.
        assert!(click_text_shift(&mut ui, [12.0, 10.0], false));
        assert_eq!(ui.text_cursor(owner), Some(1));
        assert_eq!(ui.text_selection(owner), None);
        // Shift+click extends from anchor 1 to the clicked byte 3.
        assert!(click_text_shift(&mut ui, [35.0, 10.0], true));
        assert_eq!(ui.text_cursor(owner), Some(3));
        assert_eq!(ui.text_selection(owner), Some((1, 3)));
        // Shift+click before the anchor preserves the anchor and reverses direction.
        assert!(click_text_shift(&mut ui, [2.0, 10.0], true));
        assert_eq!(ui.text_cursor(owner), Some(0));
        assert_eq!(ui.text_selection(owner), Some((0, 1)));
        // Plain click collapses the selection at the clicked byte.
        assert!(click_text_shift(&mut ui, [25.0, 10.0], false));
        assert_eq!(ui.text_cursor(owner), Some(2));
        assert_eq!(ui.text_selection(owner), None);
        // Shift+click outside the field still clears text focus (pointer-away).
        assert!(!click_text_shift(&mut ui, [150.0, 75.0], true));
        assert_eq!(ui.text_focus(), None);
    }

    #[test]
    fn prepared_rtl_caret_layout_maps_rendered_edges() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping prepared RTL caret test: no Unicode system font");
            return;
        };
        let fixture = prepared_caret_fixture("אבג", &font).unwrap();
        let origin_of = |cluster: usize| {
            fixture
                .origins
                .iter()
                .find(|(byte, _)| *byte == cluster)
                .unwrap()
                .1
        };
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&fixture.scene, [200.0, 100.0]).unwrap();
        ui.set_text_caret_layout(fixture.owner, fixture.layout.clone());
        assert_caret_clicks(
            &mut ui,
            fixture.owner,
            "אבג",
            &[
                (0.5, 6),
                (fixture.advance - 0.5, 0),
                (origin_of(0) + 0.25, 2),
                (origin_of(2) + 0.25, 4),
            ],
        );
    }

    #[test]
    fn prepared_mixed_rtl_caret_layout_maps_rendered_edges() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping prepared mixed RTL caret test: no Unicode system font");
            return;
        };
        let fixture = prepared_caret_fixture("abc אבג", &font).unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&fixture.scene, [200.0, 100.0]).unwrap();
        ui.set_text_caret_layout(fixture.owner, fixture.layout.clone());
        // Every published boundary whose x coordinate is unique (not a shared
        // direction-boundary tie) must resolve to its exact logical byte at
        // distance 0. Deriving the points from the layout itself avoids
        // hardcoding font-specific glyph advances or side bearings.
        let mut clicks: Vec<(f32, usize)> = Vec::new();
        for &(byte, x) in &fixture.layout.boundaries {
            let same_x = fixture
                .layout
                .boundaries
                .iter()
                .filter(|(_, other_x)| other_x.to_bits() == x.to_bits())
                .count();
            if same_x == 1 {
                clicks.push((x, byte));
            }
        }
        assert!(
            clicks.len() >= 4,
            "prepared layout exposes unambiguous edges"
        );
        clicks.push((0.5, 0));
        clicks.push((fixture.advance - 0.5, 4));
        assert_caret_clicks(&mut ui, fixture.owner, "abc אבג", &clicks);
    }
    #[test]
    fn prepared_rtl_omitted_space_clicks_match_drawn_positions() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping prepared RTL space click test: no Unicode system font");
            return;
        };
        fn check(font: &TextFont, text: &str, space_bytes: &[usize], stale_end: usize) {
            let fixture = prepared_caret_fixture(text, font).unwrap();
            let exact = fixture
                .positions
                .iter()
                .copied()
                .collect::<std::collections::BTreeMap<_, _>>();
            let origin = fixture.layout.origin_x;
            let x = |byte: usize| origin + exact[&byte];
            for byte in space_bytes {
                assert!(
                    fixture
                        .layout
                        .boundaries
                        .iter()
                        .any(|(at, value)| *at == *byte && (*value - x(*byte)).abs() < 0.01),
                    "text={text:?} byte={byte} boundaries={:?}",
                    fixture.layout.boundaries
                );
            }
            // The old space-end candidate equalled the space-start/next-cluster
            // edge; it must be replaced by the exact pen end.
            assert!(
                fixture.layout.boundaries.iter().all(|(at, value)| {
                    *at != stale_end || (*value - x(space_bytes[0])).abs() > 0.01
                }),
                "text={text:?} stale_end={stale_end} boundaries={:?}",
                fixture.layout.boundaries
            );
            let mut clicks = space_bytes
                .iter()
                .map(|byte| (x(*byte), *byte))
                .collect::<Vec<_>>();
            clicks.push((x(space_bytes[0]) - 0.2, space_bytes[0]));
            clicks.push((x(stale_end) + 0.2, stale_end));
            let mut ui = SceneUiRuntime::new(1);
            ui.refresh(&fixture.scene, [200.0, 100.0]).unwrap();
            ui.set_text_caret_layout(fixture.owner, fixture.layout);
            assert_caret_clicks(&mut ui, fixture.owner, text, &clicks);
        }
        check(&font, "אבג אבג", &[6, 7], 7);
        check(&font, "אבג  אבג", &[6, 7, 8], 8);
    }

    #[test]
    fn prepared_mixed_space_clicks_match_drawn_positions() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping prepared mixed space click test: no Unicode system font");
            return;
        };
        // LTR first then RTL: byte 3 is the exact space start; byte 4 keeps
        // both visual sides and the right-edge click still selects it.
        let fixture = prepared_caret_fixture("abc אבג", &font).unwrap();
        let exact = fixture
            .positions
            .iter()
            .copied()
            .collect::<std::collections::BTreeMap<_, _>>();
        let origin = fixture.layout.origin_x;
        let x = |byte: usize| origin + exact[&byte];
        assert!(
            fixture
                .layout
                .boundaries
                .iter()
                .any(|(at, value)| *at == 3 && (*value - x(3)).abs() < 0.01)
        );
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&fixture.scene, [200.0, 100.0]).unwrap();
        ui.set_text_caret_layout(fixture.owner, fixture.layout);
        assert_caret_clicks(
            &mut ui,
            fixture.owner,
            "abc אבג",
            &[(x(3), 3), (x(4), 4), (origin + fixture.advance - 0.5, 4)],
        );

        // Spaces on both sides of an RTL run: exact space starts/ends are
        // clickable and stale neighbour edges no longer steal the space end.
        let fixture = prepared_caret_fixture("ab אב cd", &font).unwrap();
        let exact = fixture
            .positions
            .iter()
            .copied()
            .collect::<std::collections::BTreeMap<_, _>>();
        let origin = fixture.layout.origin_x;
        let x = |byte: usize| origin + exact[&byte];
        for byte in [2, 3, 7, 8] {
            assert!(
                fixture
                    .layout
                    .boundaries
                    .iter()
                    .any(|(at, value)| *at == byte && (*value - x(byte)).abs() < 0.01),
                "byte={byte} boundaries={:?}",
                fixture.layout.boundaries
            );
        }
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&fixture.scene, [200.0, 100.0]).unwrap();
        ui.set_text_caret_layout(fixture.owner, fixture.layout);
        assert_caret_clicks(
            &mut ui,
            fixture.owner,
            "ab אב cd",
            &[
                (x(2), 2),
                (x(3), 3),
                (x(5), 5),
                (x(8), 8),
                (x(9), 9),
                (x(10), 10),
            ],
        );

        // RTL first then LTR: byte 6 is now the exact space edge; byte 7 keeps
        // the LTR-start (0) and exact space-end (32.246) candidates.
        let fixture = prepared_caret_fixture("אבג abc", &font).unwrap();
        let exact = fixture
            .positions
            .iter()
            .copied()
            .collect::<std::collections::BTreeMap<_, _>>();
        let origin = fixture.layout.origin_x;
        let x = |byte: usize| origin + exact[&byte];
        assert!(
            fixture
                .layout
                .boundaries
                .iter()
                .any(|(at, value)| *at == 6 && (*value - x(6)).abs() < 0.01)
        );
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&fixture.scene, [200.0, 100.0]).unwrap();
        ui.set_text_caret_layout(fixture.owner, fixture.layout);
        assert_caret_clicks(
            &mut ui,
            fixture.owner,
            "אבג abc",
            &[(x(6), 6), (x(7), 7), (x(8), 8), (x(9), 9), (x(0), 0)],
        );
    }

    #[test]
    fn prepared_ltr_caret_layout_keeps_legacy_click_boundaries() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping prepared LTR click test: no Unicode system font");
            return;
        };
        let text = "ab cd";
        let fixture = prepared_caret_fixture(text, &font).unwrap();
        let exact = fixture
            .positions
            .iter()
            .copied()
            .collect::<std::collections::BTreeMap<_, _>>();
        let origin = fixture.layout.origin_x;
        let x = |byte: usize| origin + exact[&byte];
        // LTR keeps the legacy boundary set: no space-start boundary at byte 2.
        assert!(fixture.layout.boundaries.iter().all(|(byte, _)| *byte != 2));
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&fixture.scene, [200.0, 100.0]).unwrap();
        ui.set_text_caret_layout(fixture.owner, fixture.layout);
        assert_caret_clicks(
            &mut ui,
            fixture.owner,
            text,
            &[
                (origin + 0.5, 0),
                (x(3), 3),
                (x(4), 4),
                (origin + fixture.advance - 0.5, 5),
            ],
        );
    }

    #[test]
    fn accessibility_replaces_only_the_requested_selection_and_can_remove_it() {
        let mut scene = SceneGraph::new(2);
        let a = scene.spawn(None, Transform::default()).unwrap();
        let b = scene.spawn(None, Transform::default()).unwrap();
        for (owner, text) in [(a, "aøß"), (b, "two")] {
            scene.insert_component(owner, element(None)).unwrap();
            scene
                .insert_component(
                    owner,
                    UiTextInput {
                        text: text.into(),
                        max_bytes: 6,
                        ..Default::default()
                    },
                )
                .unwrap();
        }
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.; 2]).unwrap();
        ui.focus_text(Some(a));
        ui.move_text_cursor(TextCursorMove::Left, true).unwrap();
        ui.focus_text(Some(b));
        assert!(ui.replace_selected_text(a, "1234").is_err());
        assert_eq!(ui.text_selection(a), Some((3, 5)));
        assert_eq!(
            ui.replace_selected_text(a, "猫").unwrap().unwrap().text,
            "aø猫"
        );
        assert_eq!(ui.text_focus(), Some(b));
        assert_eq!(ui.text_value(b), Some("two"));
        let tree = ui.snapshot_with_text().unwrap().accessibility_tree();
        let field = tree.iter().find(|entry| entry.owner == a).unwrap();
        assert_eq!(field.label, "");
        assert_eq!(field.text_content.as_deref(), Some("aø猫"));
        ui.focus_text(Some(a));
        ui.move_text_cursor(TextCursorMove::Left, true).unwrap();
        assert!(ui.insert_text("").unwrap().is_none());
        assert_eq!(ui.text_selection(a), Some((3, 6)));
        let event = ui.replace_selected_text(a, "").unwrap().unwrap();
        assert_eq!(event.text, "aø");
        assert_eq!(event.cursor, 3);
        assert_eq!(event.selection, None);
        assert!(ui.replace_selected_text(a, "").unwrap().is_none());
        assert_eq!(ui.undo_text().unwrap().text, "aø猫");
    }

    #[test]
    fn refreshed_text_limit_applies_to_edits_and_history_even_if_current_value_fits() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, element(None)).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: "x".into(),
                    max_bytes: 7,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.; 2]).unwrap();
        ui.focus_text(Some(owner));
        ui.insert_text("yz").unwrap();
        ui.insert_text("abc").unwrap();
        ui.backspace_text().unwrap();
        ui.backspace_text().unwrap();
        ui.backspace_text().unwrap();
        scene
            .component_mut::<UiTextInput>(owner)
            .unwrap()
            .unwrap()
            .max_bytes = 3;
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert_eq!(ui.text_value(owner), Some("xyz"));
        assert!(ui.replace_selected_text(owner, "a").is_err());
        assert!(ui.replace_text(owner, "long").is_err());
        assert!(ui.undo_text().is_none_or(|event| event.text.len() <= 3));
        scene
            .component_mut::<UiTextInput>(owner)
            .unwrap()
            .unwrap()
            .max_bytes = 8;
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert!(ui.replace_text(owner, "12345678").unwrap().is_some());
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .enabled = false;
        ui.refresh(&scene, [100.; 2]).unwrap();
        ui.focus_text(Some(owner));
        assert!(ui.text_focus().is_none());
        assert!(ui.replace_text(owner, "bad").is_err());
        assert!(ui.replace_selected_text(owner, "bad").is_err());
        assert_eq!(ui.text_value(owner), Some("12345678"));
    }

    #[test]
    fn shrinking_text_budget_resets_runtime_text_to_the_authored_value() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, element(None)).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: "ab".into(),
                    max_bytes: 8,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([50.0; 2]));
        ui.pointer_press().unwrap();
        ui.insert_text("cdef").unwrap();
        assert_eq!(ui.text_value(owner), Some("abcdef"));
        let descriptor = scene.component_mut::<UiTextInput>(owner).unwrap().unwrap();
        descriptor.text = "xy".into();
        descriptor.max_bytes = 2;
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(ui.text_value(owner), Some("xy"));
        assert!(ui.text_focus().is_some());
        let descriptor = scene.component_mut::<UiElement>(owner).unwrap().unwrap();
        descriptor.origin = [2.0, 2.0];
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.text_focus().is_none());
    }

    #[test]
    fn text_overlay_snapshot_carries_runtime_text_without_controls() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut descriptor = element(None);
        descriptor.text = Some(crate::UiText {
            font: "interface".into(),
            content: "authored".into(),
            size: 20.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, descriptor).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: "authored".into(),
                    max_bytes: 32,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.text_overlay_snapshot().is_none());
        // Click the right padding so the caret lands at the end of "authored".
        ui.pointer_move(Some([95.0, 50.0]));
        ui.pointer_press().unwrap();
        ui.insert_text("!").unwrap();
        let overlay = ui.text_overlay_snapshot().unwrap();
        assert_eq!(overlay.elements.len(), 1);
        assert_eq!(
            overlay.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "authored!"
        );
        assert!(overlay.elements[0].control.is_none());
        assert!(
            ui.snapshot().unwrap().elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content
                .eq("authored")
        );
    }

    #[test]
    fn hover_resolves_delayed_tooltip_and_clears() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, element(Some("click")))
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiTooltip {
                    text: "Open".into(),
                    font: "interface".into(),
                    delay: 0.2,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([10.0, 10.0]));
        ui.update_hover(&scene, 0.1).unwrap();
        assert!(ui.tooltip().is_none());
        ui.update_hover(&scene, 0.1).unwrap();
        assert_eq!(ui.tooltip().unwrap().text, "Open");
        ui.pointer_move(Some([500.0, 500.0]));
        ui.update_hover(&scene, 0.1).unwrap();
        assert!(ui.tooltip().is_none());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one runtime session exercises tooltip, extras, locale switch and fallback"
    )]
    fn runtime_uses_localized_tooltip_and_refresh_keeps_the_snapshot_identical() {
        let mut scene = SceneGraph::new(4);
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        let entry = |key: &str, en: &str, ru: &str| crate::LocalizationEntry {
            key: key.into(),
            translations: [
                ("en".to_owned(), en.to_owned()),
                ("ru".to_owned(), ru.to_owned()),
            ]
            .into_iter()
            .collect(),
        };
        scene
            .insert_component(
                table_owner,
                crate::LocalizationTable {
                    default_locale: "en".into(),
                    fallback_locale: None,
                    locales: vec!["en".into(), "ru".into()],
                    entries: vec![
                        entry("tip", "Open {name}", "Открыть {name}"),
                        entry("opt.first", "First", "Первый"),
                        entry("hint.gestures", "Swipe", "Смахните"),
                        entry("hint.buttons", "Buttons", "Кнопки"),
                    ],
                    ..Default::default()
                },
            )
            .unwrap();

        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut button = element(Some("click"));
        button.text = Some(UiText {
            font: "interface".into(),
            content: "Authored".into(),
            size: 16.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, button).unwrap();
        scene
            .insert_component(
                owner,
                crate::UiTooltip {
                    text: "Authored tooltip".into(),
                    font: "interface".into(),
                    delay: 0.2,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiLocalizedTooltip {
                    key: "tip".into(),
                    arguments: BTreeMap::from([("name".into(), "Ada".into())]),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiDropdown {
                    options: vec!["A".into()],
                    open: false,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiLocalizedDropdownOptions {
                    options: vec![crate::UiLocalizedText {
                        key: "opt.first".into(),
                        arguments: BTreeMap::new(),
                    }],
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiInputHints {
                    gestures: "Authored gestures".into(),
                    touch_buttons: "Authored buttons".into(),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiLocalizedInputHints {
                    gestures: crate::UiLocalizedText {
                        key: "hint.gestures".into(),
                        arguments: BTreeMap::new(),
                    },
                    touch_buttons: crate::UiLocalizedText {
                        key: "hint.buttons".into(),
                        arguments: BTreeMap::new(),
                    },
                },
            )
            .unwrap();

        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(
            ui.snapshot().unwrap(),
            &extract_scene_ui(&scene, [100.0; 2], 2).unwrap()
        );
        assert_eq!(
            ui.localized_extras()
                .tooltips
                .get(&owner)
                .map(String::as_str),
            Some("Open Ada")
        );
        assert_eq!(
            ui.localized_dropdown_options(owner),
            Some(&["First".to_owned()][..])
        );
        assert_eq!(
            ui.localized_extras()
                .input_hints
                .get(&owner)
                .map(|hints| hints.gestures.as_str()),
            Some("Swipe")
        );

        ui.pointer_move(Some([10.0, 10.0]));
        ui.update_hover(&scene, 0.2).unwrap();
        assert_eq!(ui.tooltip().unwrap().text, "Open Ada");

        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                crate::LocalizationLocale {
                    locale: "ru".into(),
                    fallback_locales: Vec::new(),
                    ..Default::default()
                },
            )
            .unwrap();
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(
            ui.snapshot().unwrap(),
            &extract_scene_ui(&scene, [100.0; 2], 2).unwrap()
        );
        ui.update_hover(&scene, 0.0).unwrap();
        assert_eq!(ui.tooltip().unwrap().text, "Открыть Ada");
        assert_eq!(
            ui.localized_dropdown_options(owner),
            Some(&["Первый".to_owned()][..])
        );
        let preview = ui.preview_input(&scene, [100.0; 2]).unwrap();
        assert_eq!(
            preview
                .localized_extras()
                .tooltips
                .get(&owner)
                .map(String::as_str),
            Some("Открыть Ada")
        );

        scene.set_active(table_owner, false).unwrap();
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.localized_extras().tooltips.is_empty());
        assert!(ui.localized_dropdown_options(owner).is_none());
        ui.update_hover(&scene, 0.0).unwrap();
        assert_eq!(ui.tooltip().unwrap().text, "Authored tooltip");
    }

    #[test]
    fn interactive_at_requires_action_and_visible_clip() {
        let mut scene = SceneGraph::new(2);
        let button = scene.spawn(None, Transform::default()).unwrap();
        let label = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(button, element(Some("click")))
            .unwrap();
        scene.insert_component(label, element(None)).unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        // This full-viewport label consumes presses even though it has no action.
        ui.pointer_move(Some([10., 10.]));
        assert!(ui.pointer_press().unwrap());
        assert!(ui.pointer_release().1.is_none());
        assert!(!ui.interactive_at([10., 10.]));
        scene.set_active(label, false).unwrap();
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert!(ui.interactive_at([10.0, 10.0]));
        assert!(!ui.interactive_at([100., 10.]));
        assert!(!ui.interactive_at([f32::NAN, 0.0]));
    }

    #[test]
    fn aspect_fitted_rect_drives_pointer_hit_raycast_and_tooltip_anchor() {
        let mut scene = SceneGraph::new(2);
        let back = scene.spawn(None, Transform::default()).unwrap();
        let mut back_value = element_at([0.0, 0.0], [1.0, 0.2], Some("back"));
        back_value.layer = 0;
        scene.insert_component(back, back_value).unwrap();
        let fitted = scene.spawn(None, Transform::default()).unwrap();
        let mut fitted_value = element_at([0.0, 0.0], [0.25, 0.5], Some("fit"));
        fitted_value.layer = 1;
        scene.insert_component(fitted, fitted_value).unwrap();
        scene
            .insert_component(
                fitted,
                crate::UiAspectRatioFitter {
                    aspect_ratio: 2.0,
                    mode: crate::UiAspectMode::FitInParent,
                },
            )
            .unwrap();
        scene
            .insert_component(
                fitted,
                crate::UiTooltip {
                    text: "tip".into(),
                    font: "interface".into(),
                    delay: 0.0,
                },
            )
            .unwrap();
        let viewport = [1000.0, 800.0];
        let mut ui = SceneUiRuntime::new(4);
        ui.refresh(&scene, viewport).unwrap();
        let snapshot = ui.snapshot().unwrap();
        let fitted_snapshot = snapshot
            .elements
            .iter()
            .find(|value| value.owner == fitted)
            .unwrap();
        assert_eq!(fitted_snapshot.rect, [0.0, 150.0, 1000.0, 500.0]);
        assert_eq!(fitted_snapshot.clip, Some([0.0, 150.0, 1000.0, 500.0]));

        // Inside the fitted rect but outside the authored [0, 0, 250, 400]
        // slot: the fitted element is the topmost raycast target.
        assert_eq!(ui.pointer_target([700.0, 400.0]), Some((fitted, true)));
        assert!(ui.interactive_at([700.0, 400.0]));
        // Authored-only strips fall through to the background element (top
        // 160 px) or to nothing; the fitted rect does not include them.
        assert_eq!(ui.pointer_target([100.0, 50.0]), Some((back, true)));
        assert_eq!(ui.pointer_target([100.0, 700.0]), None);
        assert!(!ui.interactive_at([100.0, 700.0]));

        ui.pointer_move(Some([700.0, 400.0]));
        ui.update_hover(&scene, 0.0).unwrap();
        assert_eq!(ui.tooltip().unwrap().anchor, [0.0, 150.0, 1000.0, 500.0]);
        assert!(ui.pointer_press().unwrap());
        let (_, event) = ui.pointer_release();
        assert_eq!(
            event,
            Some(UiActionEvent {
                owner: fitted,
                action: "fit".into()
            })
        );
    }

    #[test]
    fn accessibility_focus_owner_moves_keyboard_focus() {
        let mut scene = SceneGraph::new(2);
        let first = scene.spawn(None, Transform::default()).unwrap();
        let second = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(first, element(Some("first")))
            .unwrap();
        scene
            .insert_component(second, element(Some("second")))
            .unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.focus_owner(first));
        assert_eq!(ui.focused_owner(), Some(first));
        assert!(ui.focus_owner(second));
        assert_eq!(ui.focused_owner(), Some(second));
    }

    #[test]
    fn checkbox_and_slider_emit_values_and_respect_activity() {
        let mut scene = SceneGraph::new(2);
        let checkbox = scene.spawn(None, Transform::default()).unwrap();
        let slider = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(checkbox, element(Some("check")))
            .unwrap();
        scene
            .insert_component(checkbox, UiControl::checkbox(false))
            .unwrap();
        scene.insert_component(slider, element(None)).unwrap();
        scene
            .insert_component(slider, UiControl::slider(1.0, 0.0, 10.0, 1.0).unwrap())
            .unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.activate_control(checkbox).is_some());
        assert_eq!(ui.control_value(checkbox), Some((1.0, true)));
        assert!(ui.focus_owner(slider));
        let event = ui.adjust_focused_control(1.0).unwrap();
        assert_eq!(event.value, 2.0);
        assert_eq!(ui.control_value(slider), Some((2.0, false)));
    }

    #[test]
    fn adjustment_targets_the_requested_slider_independently_of_focus() {
        let mut scene = SceneGraph::new(2);
        let mut add = || {
            let id = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(id, element(Some("change"))).unwrap();
            scene
                .insert_component(id, UiControl::slider(1., 0., 10., 1.).unwrap())
                .unwrap();
            id
        };
        let (focused, other) = (add(), add());
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert!(ui.focus_owner(focused));
        let event = ui.adjust_control(other, 1.).unwrap();
        assert_eq!(event.owner, other);
        assert_eq!(ui.control_value(other), Some((2., false)));
        assert_eq!(ui.control_value(focused), Some((1., false)));
        assert_eq!(ui.focused_owner(), Some(focused));
    }

    #[test]
    fn control_checkpoint_round_trips_values() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, element(Some("check")))
            .unwrap();
        scene
            .insert_component(owner, UiControl::checkbox(false))
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.activate_control(owner).is_some());
        let id = ObjectId("control".into());
        let saved = ui
            .checkpoint(|node| (node == owner).then(|| id.clone()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        let restored = SceneUiCheckpoint::from_json(&json, 65536).unwrap();
        assert_eq!(restored.to_json(65536).unwrap(), json);
    }

    #[test]
    fn invalid_refresh_preserves_last_good_and_action_changes_cancel_capture() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, element(Some("old"))).unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.pointer_move(Some([10.0, 10.0])));
        assert!(ui.pointer_press().unwrap());
        assert!(ui.refresh(&scene, [0.0; 2]).is_err());
        assert!(ui.snapshot().is_some());
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .action = Some("new".into());
        ui.refresh(&scene, [100.0; 2]).unwrap();
        let _ = ui.pointer_release();
    }

    #[test]
    fn accessibility_activation_toggles_checkbox_and_radio_group() {
        let mut scene = SceneGraph::new(3);
        let checkbox = scene.spawn(None, Transform::default()).unwrap();
        let radio = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(checkbox, element(Some("check")))
            .unwrap();
        scene
            .insert_component(checkbox, UiControl::checkbox(false))
            .unwrap();
        scene
            .insert_component(radio, element(Some("radio")))
            .unwrap();
        scene
            .insert_component(radio, UiControl::radio(1, false).unwrap())
            .unwrap();
        let mut ui = SceneUiRuntime::new(3);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.activate_control(checkbox).is_some());
        assert_eq!(ui.control_value(checkbox), Some((1.0, true)));
        assert!(ui.activate_control(radio).is_some());
        assert_eq!(ui.control_value(radio), Some((1.0, true)));
    }

    #[test]
    fn focused_slider_kind_is_reported() {
        let mut scene = SceneGraph::new(1);
        let slider = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(slider, element(None)).unwrap();
        scene
            .insert_component(slider, UiControl::slider(1.0, 0.0, 5.0, 1.0).unwrap())
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.focus_owner(slider));
        assert_eq!(ui.focused_control_kind(), Some(UiControlKind::Slider));
    }

    #[test]
    fn accessibility_adjust_changes_focused_slider_with_step() {
        let mut scene = SceneGraph::new(1);
        let slider = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(slider, element(None)).unwrap();
        scene
            .insert_component(slider, UiControl::slider(5.0, 0.0, 10.0, 2.0).unwrap())
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.focus_owner(slider));
        let event = ui.adjust_focused_control(-1.0).unwrap();
        assert_eq!(event.kind, UiControlKind::Slider);
        assert_eq!(event.value, 4.0);
    }

    #[test]
    fn keyboard_navigation_mode_controls_spatial_arrow_ownership() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, element(Some("button")))
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(!ui.keyboard_navigation_active());
        assert!(ui.focus_direction(FocusDirection::Right));
        assert!(!ui.keyboard_navigation_active());
        ui.traverse(false);
        assert!(ui.keyboard_navigation_active());
        assert_eq!(ui.focused_owner(), Some(owner));
    }

    #[test]
    fn radio_buttons_are_mutually_exclusive_within_one_group() {
        let mut scene = SceneGraph::new(2);
        let first = scene.spawn(None, Transform::default()).unwrap();
        let second = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(first, element(Some("first")))
            .unwrap();
        scene
            .insert_component(first, UiControl::radio(1, false).unwrap())
            .unwrap();
        scene
            .insert_component(second, element(Some("second")))
            .unwrap();
        scene
            .insert_component(second, UiControl::radio(1, false).unwrap())
            .unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.activate_control(first).is_some());
        assert!(ui.activate_control(second).is_some());
        assert_eq!(ui.control_value(first), Some((0.0, false)));
        assert_eq!(ui.control_value(second), Some((1.0, true)));
    }

    #[test]
    fn spatial_focus_moves_to_nearest_element_in_direction() {
        let mut scene = SceneGraph::new(2);
        let left = scene.spawn(None, Transform::default()).unwrap();
        let right = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(left, element_at([0.0, 0.0], [0.2, 0.2], Some("left")))
            .unwrap();
        scene
            .insert_component(right, element_at([0.7, 0.0], [0.2, 0.2], Some("right")))
            .unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.focus_owner(left));
        assert!(ui.focus_direction(FocusDirection::Right));
        assert_eq!(ui.focused_owner(), Some(right));
    }
}

#[cfg(test)]
mod canvas_group_runtime_tests {
    use super::*;
    use crate::ui_scene::UiCanvasGroup;
    use crate::{UiElement, UiScroll, UiTextInput, UiTooltip};
    use voxy_scene::Transform;

    fn element(origin: [f32; 2], size: [f32; 2], action: Option<&str>, layer: i16) -> UiElement {
        UiElement {
            origin,
            size,
            color: [0.2, 0.3, 0.4, 1.0],
            layer,
            enabled: true,
            action: action.map(str::to_owned),
            text: None,
        }
    }

    fn spawn(scene: &mut SceneGraph, parent: Option<NodeId>, value: UiElement) -> NodeId {
        let node = scene.spawn(parent, Transform::default()).unwrap();
        scene.insert_component(node, value).unwrap();
        node
    }

    fn group(alpha: f32, interactable: bool, blocks_raycasts: bool) -> UiCanvasGroup {
        UiCanvasGroup {
            alpha,
            interactable,
            blocks_raycasts,
            ignore_parent_groups: false,
        }
    }

    fn tooltip(text: &str) -> UiTooltip {
        UiTooltip {
            text: text.into(),
            font: "interface".into(),
            delay: 0.5,
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one session walks pointer, focus, text, control and re-enable transitions"
    )]
    fn interactable_false_blocks_pointer_actions_controls_text_and_clears_focus() {
        let mut scene = SceneGraph::new(8);
        let root = spawn(
            &mut scene,
            None,
            element([0., 0.], [0.8, 1.], Some("group"), 0),
        );
        let inside = spawn(
            &mut scene,
            Some(root),
            element([0., 0.], [0.4, 0.4], Some("inside"), 0),
        );
        let checkbox = spawn(
            &mut scene,
            Some(root),
            element([0.5, 0.], [0.25, 0.2], None, 0),
        );
        scene
            .insert_component(checkbox, UiControl::checkbox(false))
            .unwrap();
        let text = spawn(
            &mut scene,
            Some(root),
            element([0., 0.5], [0.5, 0.25], None, 0),
        );
        scene
            .insert_component(
                text,
                UiTextInput {
                    text: "ab".into(),
                    max_bytes: 8,
                    ..Default::default()
                },
            )
            .unwrap();
        let outside = spawn(
            &mut scene,
            None,
            element([0.8, 0.8], [0.2, 0.2], Some("outside"), 0),
        );
        scene
            .insert_component(root, group(1.0, true, true))
            .unwrap();

        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert_eq!(ui.pointer_target([10., 10.]), Some((inside, true)));
        ui.pointer_move(Some([10., 10.]));
        assert!(ui.pointer_press().unwrap());
        assert_eq!(ui.focused_owner(), Some(inside));
        let (consumed, event) = ui.pointer_release();
        assert!(consumed);
        assert_eq!(event.unwrap().action, "inside");

        ui.pointer_move(Some([10., 60.]));
        assert!(ui.pointer_press().unwrap());
        assert_eq!(ui.focused_owner(), Some(text));
        assert_eq!(ui.text_focus(), Some(text));
        ui.pointer_release();

        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .interactable = false;
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert_eq!(ui.focused_owner(), None);
        assert_eq!(ui.text_focus(), None);
        let snapshot = ui.snapshot().unwrap();
        let snapshot_of = |owner| {
            snapshot
                .elements
                .iter()
                .find(|element| element.owner == owner)
                .unwrap()
        };
        assert!(!snapshot_of(inside).interactable);
        assert!(snapshot_of(inside).blocks_raycasts);
        assert!(
            !snapshot_of(root).interactable,
            "the group node's own UI element is included"
        );
        assert!(snapshot_of(outside).interactable);
        assert_eq!(ui.pointer_target([10., 10.]), Some((inside, false)));
        assert!(!ui.interactive_at([10., 10.]));
        assert!(!ui.interactive_at([10., 60.]));
        assert!(ui.interactive_at([90., 90.]));

        ui.pointer_move(Some([10., 10.]));
        assert!(ui.pointer_press().unwrap());
        assert_eq!(ui.focused_owner(), None);
        let (consumed, event) = ui.pointer_release();
        assert!(
            consumed,
            "non-interactable subtree keeps its disabled occluder"
        );
        assert!(event.is_none());

        // The checkbox is a disabled occluder: no toggle, no focus, no state
        // change and no accessibility activation.
        assert_eq!(ui.pointer_target([50., 10.]), Some((checkbox, false)));
        ui.pointer_move(Some([50., 10.]));
        assert!(ui.pointer_press().unwrap());
        assert_eq!(ui.focused_owner(), None);
        assert!(ui.pointer_release().1.is_none());
        assert!(ui.take_control_event().is_none());
        assert_eq!(ui.control_value(checkbox), Some((0.0, false)));
        assert!(ui.activate_control(checkbox).is_none());
        assert!(ui.set_control_value(checkbox, 1.0).is_none());
        assert!(ui.adjust_control(checkbox, 1.0).is_none());
        assert_eq!(ui.control_value(checkbox), Some((0.0, false)));

        // Text focus cannot be acquired through pointer or explicit focus.
        ui.pointer_move(Some([10., 60.]));
        assert!(ui.pointer_press().unwrap());
        assert_eq!(ui.focused_owner(), None);
        assert_eq!(ui.text_focus(), None);
        ui.pointer_release();

        // Focus traversal skips the whole subtree; only the outside button
        // remains focusable.
        ui.traverse(false);
        assert_eq!(ui.focused_owner(), Some(outside));
        assert!(!ui.focus_owner(inside));
        assert!(!ui.focus_owner(checkbox));
        assert!(!ui.focus_owner(text));
        ui.key_press();
        assert_eq!(ui.key_release().unwrap().action, "outside");
        assert!(!ui.focus_direction(FocusDirection::Left));

        // Re-enabling restores input without losing control state.
        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .interactable = true;
        ui.refresh(&scene, [100.; 2]).unwrap();
        ui.pointer_move(Some([10., 10.]));
        assert!(ui.pointer_press().unwrap());
        assert_eq!(ui.focused_owner(), Some(inside));
        assert_eq!(ui.pointer_release().1.unwrap().action, "inside");
        ui.pointer_move(Some([50., 10.]));
        assert!(ui.pointer_press().unwrap());
        ui.pointer_release();
        let control_event = ui.take_control_event().unwrap();
        assert_eq!(control_event.owner, checkbox);
        assert!(control_event.checked);
        assert_eq!(ui.control_value(checkbox), Some((1.0, true)));

        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .interactable = false;
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert_eq!(ui.control_value(checkbox), Some((1.0, true)));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one session walks wheel, pinch, drag, scrollbar and raycast-toggle transitions"
    )]
    fn interactable_false_blocks_scroll_input_and_blocks_raycasts_omits_scroll_yields() {
        let mut scene = SceneGraph::new(4);
        let root = spawn(&mut scene, None, element([0., 0.], [1., 1.], None, 1));
        scene
            .insert_component(
                root,
                UiScroll {
                    offset: [0.; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let content = spawn(&mut scene, Some(root), element([0., 0.], [2., 2.], None, 0));
        scene
            .insert_component(root, group(1.0, true, true))
            .unwrap();

        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert!(!crate::scrollbar_input_rects(ui.snapshot().unwrap(), &scene).is_empty());
        assert!(ui.scroll_at(&mut scene, [50., 50.], [0., 10.]).unwrap());
        assert_eq!(
            scene.component::<UiScroll>(root).unwrap().unwrap().offset,
            [0., 10.]
        );
        assert!(ui.pinch_at(&mut scene, [50., 50.], 1.5).unwrap());
        assert_eq!(
            scene.component::<UiScroll>(root).unwrap().unwrap().zoom,
            1.5
        );
        assert!(ui.begin_scrollbar_drag(&scene, [99., 50.]));
        ui.end_scrollbar_drag();
        assert!(ui.set_scroll_owner(&mut scene, root, [0., 0.]).unwrap());

        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .interactable = false;
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert!(!ui.scroll_at(&mut scene, [50., 50.], [0., 10.]).unwrap());
        assert!(!ui.pinch_at(&mut scene, [50., 50.], 2.0).unwrap());
        assert_eq!(
            scene.component::<UiScroll>(root).unwrap().unwrap().offset,
            [0., 0.]
        );
        assert_eq!(
            scene.component::<UiScroll>(root).unwrap().unwrap().zoom,
            1.5
        );
        assert!(!ui.scroll_owner(&mut scene, root, [0., 10.]).unwrap());
        assert!(!ui.set_scroll_owner(&mut scene, root, [0., 10.]).unwrap());
        assert!(!ui.scroll_into_view(&mut scene, content).unwrap());
        assert!(!ui.begin_scrollbar_drag(&scene, [99., 50.]));
        assert!(crate::scrollbar_input_rects(ui.snapshot().unwrap(), &scene).is_empty());
        ui.pointer_move(Some([50., 50.]));
        assert!(ui.pointer_press().unwrap(), "the container still occludes");
        assert!(!ui.scroll_drag_active());
        ui.pointer_release();
        assert!(!ui.drag_scroll(&mut scene).unwrap());

        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .interactable = true;
        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .blocks_raycasts = false;
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert_eq!(ui.pointer_target([50., 50.]), None);
        assert!(!ui.scroll_at(&mut scene, [50., 50.], [0., 10.]).unwrap());
        assert!(!ui.pinch_at(&mut scene, [50., 50.], 2.0).unwrap());
        assert!(!ui.begin_scrollbar_drag(&scene, [99., 50.]));
        assert!(crate::scrollbar_input_rects(ui.snapshot().unwrap(), &scene).is_empty());
        ui.pointer_move(Some([50., 50.]));
        assert!(
            !ui.pointer_press().unwrap(),
            "pointer passes through to the background"
        );
        ui.pointer_release();
        // Raycast transparency only affects pointer input: keyboard and
        // explicit scroll owners remain available.
        assert!(ui.scroll_owner(&mut scene, root, [0., 10.]).unwrap());
        assert!(ui.focus_owner(root));
        assert!(ui.scroll_focused_page(&mut scene, 1).unwrap());
        assert_eq!(
            scene.component::<UiScroll>(root).unwrap().unwrap().offset,
            [0., 60.]
        );

        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .blocks_raycasts = true;
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert!(ui.begin_scrollbar_drag(&scene, [99., 50.]));
        ui.end_scrollbar_drag();
        assert!(ui.scroll_at(&mut scene, [50., 50.], [0., 10.]).unwrap());

        // An in-flight drag ends when the group turns non-interactable ...
        ui.pointer_move(Some([50., 50.]));
        assert!(ui.pointer_press().unwrap());
        assert!(ui.scroll_drag_active());
        ui.pointer_move(Some([50., 70.]));
        assert!(ui.drag_scroll(&mut scene).unwrap());
        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .interactable = false;
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert!(!ui.scroll_drag_active());
        assert!(!ui.drag_scroll(&mut scene).unwrap());
        assert!(ui.pointer_release().1.is_none());

        // ... or when it becomes raycast-transparent.
        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .interactable = true;
        ui.refresh(&scene, [100.; 2]).unwrap();
        ui.pointer_move(Some([50., 50.]));
        assert!(ui.pointer_press().unwrap());
        assert!(ui.scroll_drag_active());
        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .blocks_raycasts = false;
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert!(!ui.scroll_drag_active());
        assert!(!ui.drag_scroll(&mut scene).unwrap());
        ui.pointer_release();
    }

    #[test]
    fn blocks_raycasts_false_passes_pointer_and_hover_but_keeps_keyboard_and_visuals() {
        let mut scene = SceneGraph::new(8);
        let below = spawn(
            &mut scene,
            None,
            element([0., 0.], [1., 1.], Some("below"), 0),
        );
        scene.insert_component(below, tooltip("below tip")).unwrap();
        let root = spawn(
            &mut scene,
            None,
            element([0., 0.], [1., 1.], Some("above"), 1),
        );
        let child = spawn(
            &mut scene,
            Some(root),
            element([0., 0.], [1., 1.], Some("above_child"), 2),
        );
        scene.insert_component(child, tooltip("above tip")).unwrap();
        scene
            .insert_component(root, group(1.0, true, true))
            .unwrap();

        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert_eq!(ui.pointer_target([50., 50.]), Some((child, true)));
        ui.pointer_move(Some([50., 50.]));
        ui.update_hover(&scene, 1.0).unwrap();
        assert_eq!(ui.tooltip().unwrap().owner, child);
        assert!(ui.pointer_press().unwrap());
        assert_eq!(ui.pointer_release().1.unwrap().action, "above_child");

        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .blocks_raycasts = false;
        ui.refresh(&scene, [100.; 2]).unwrap();
        let snapshot = ui.snapshot().unwrap();
        let child_snapshot = snapshot
            .elements
            .iter()
            .find(|element| element.owner == child)
            .unwrap();
        assert!(child_snapshot.interactable);
        assert!(!child_snapshot.blocks_raycasts);
        assert_eq!(
            child_snapshot.descriptor.color[3], 1.0,
            "visuals stay in the snapshot"
        );
        assert_eq!(ui.pointer_target([50., 50.]), Some((below, true)));
        assert!(ui.interactive_at([50., 50.]));
        assert_eq!(
            ui.pointer_regions()
                .map(|(owner, _)| owner)
                .collect::<Vec<_>>(),
            vec![below],
            "raycast-transparent subtree regions are omitted"
        );
        ui.pointer_move(Some([50., 50.]));
        ui.update_hover(&scene, 1.0).unwrap();
        assert_eq!(ui.tooltip().unwrap().owner, below);
        assert!(ui.pointer_press().unwrap());
        assert_eq!(ui.pointer_release().1.unwrap().action, "below");

        // Keyboard focus and activation stay available; only pointer raycasts
        // are blocked.
        assert!(ui.focus_owner(child));
        assert_eq!(ui.focused_owner(), Some(child));
        ui.key_press();
        assert_eq!(ui.key_release().unwrap().action, "above_child");

        // interactable=false alone (blocks_raycasts=true) is a disabled
        // occluder: the press is consumed and never reaches the button below.
        scene
            .insert_component(root, group(1.0, false, true))
            .unwrap();
        ui.refresh(&scene, [100.; 2]).unwrap();
        ui.update_hover(&scene, 1.0).unwrap();
        assert_eq!(ui.tooltip().unwrap().owner, below);
        assert_eq!(ui.pointer_target([50., 50.]), Some((child, false)));
        assert!(!ui.interactive_at([50., 50.]));
        ui.pointer_move(Some([50., 50.]));
        assert!(ui.pointer_press().unwrap());
        assert_eq!(ui.focused_owner(), None);
        let (consumed, event) = ui.pointer_release();
        assert!(consumed);
        assert!(event.is_none(), "disabled occluder swallows the press");

        // Both false: the subtree is transparent, so the press reaches below
        // even though the group is non-interactable.
        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .blocks_raycasts = false;
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert_eq!(ui.pointer_target([50., 50.]), Some((below, true)));
        ui.pointer_move(Some([50., 50.]));
        assert!(ui.pointer_press().unwrap());
        assert_eq!(ui.pointer_release().1.unwrap().action, "below");
    }
}

#[cfg(test)]
mod button_transition_runtime_tests {
    use super::*;
    use crate::ui_scene::{
        UiButtonTransition, UiButtonVisualState, UiCanvasGroup, UiTextOutline, UiTextShadow,
    };
    use crate::{
        UiAspectMode, UiAspectRatioFitter, UiElement, UiImage, UiText, UiTooltip, extract_scene_ui,
    };
    use voxy_scene::Transform;

    const NORMAL: [f32; 4] = [0.1, 0.2, 0.3, 1.0];
    const HOVER: [f32; 4] = [0.2, 0.3, 0.4, 1.0];
    const PRESSED: [f32; 4] = [0.3, 0.4, 0.5, 1.0];
    const DISABLED: [f32; 4] = [0.4, 0.5, 0.6, 0.5];
    const RAMP: UiButtonTransition = UiButtonTransition {
        normal_color: [0.0, 0.0, 0.0, 1.0],
        hover_color: [1.0, 0.0, 0.0, 1.0],
        pressed_color: [0.0, 1.0, 0.0, 1.0],
        disabled_color: [0.0, 0.0, 1.0, 1.0],
        fade_duration: 1.0,
    };

    fn block(fade_duration: f32) -> UiButtonTransition {
        UiButtonTransition {
            normal_color: NORMAL,
            hover_color: HOVER,
            pressed_color: PRESSED,
            disabled_color: DISABLED,
            fade_duration,
        }
    }

    fn button(origin: [f32; 2], size: [f32; 2], action: Option<&str>) -> UiElement {
        UiElement {
            origin,
            size,
            color: [0.7, 0.7, 0.7, 1.0],
            layer: 0,
            enabled: true,
            action: action.map(str::to_owned),
            text: None,
        }
    }

    fn spawn(scene: &mut SceneGraph, value: UiElement, style: UiButtonTransition) -> NodeId {
        let node = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(node, value).unwrap();
        scene.insert_component(node, style).unwrap();
        node
    }

    fn color(ui: &SceneUiRuntime, owner: NodeId) -> [f32; 4] {
        ui.snapshot()
            .unwrap()
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap()
            .descriptor
            .color
    }

    fn assert_color(actual: [f32; 4], expected: [f32; 4]) {
        for channel in 0..4 {
            assert!(
                (actual[channel] - expected[channel]).abs() < 1e-5,
                "channel {channel}: {actual:?} != {expected:?}"
            );
        }
    }

    #[test]
    fn pointer_hover_press_release_and_leave_choose_transition_colours() {
        let mut scene = SceneGraph::new(2);
        let owner = spawn(
            &mut scene,
            button([0.0, 0.0], [0.5, 1.0], Some("play")),
            block(0.0),
        );
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(color(&ui, owner), NORMAL);
        assert_eq!(ui.button_color(owner), Some(NORMAL));
        assert_eq!(
            ui.button_visual_state(owner),
            Some(UiButtonVisualState::Normal)
        );

        ui.pointer_move(Some([20.0, 50.0]));
        assert_eq!(color(&ui, owner), HOVER);
        assert_eq!(
            ui.button_visual_state(owner),
            Some(UiButtonVisualState::Hovered)
        );
        // The authored descriptor and a fresh extraction keep the authored colour.
        assert_eq!(
            scene.component::<UiElement>(owner).unwrap().unwrap().color,
            [0.7, 0.7, 0.7, 1.0]
        );
        assert_eq!(
            extract_scene_ui(&scene, [100.0; 2], 2).unwrap().elements[0]
                .descriptor
                .color,
            [0.7, 0.7, 0.7, 1.0]
        );

        assert!(ui.pointer_press().unwrap());
        assert_eq!(color(&ui, owner), PRESSED);
        assert_eq!(
            ui.button_visual_state(owner),
            Some(UiButtonVisualState::Pressed)
        );

        // Pointer capture keeps pressed while dragged away; release outside
        // cancels the click and returns to normal.
        ui.pointer_move(Some([90.0, 90.0]));
        assert_eq!(color(&ui, owner), PRESSED);
        let (consumed, event) = ui.pointer_release();
        assert!(consumed);
        assert!(event.is_none());
        assert_eq!(color(&ui, owner), NORMAL);
        assert_eq!(ui.focused_owner(), Some(owner));

        // A normal click still emits its action; pointer focus left behind by
        // the press must not keep the hover colour after the pointer leaves.
        ui.pointer_move(Some([20.0, 50.0]));
        assert!(ui.pointer_press().unwrap());
        let (consumed, event) = ui.pointer_release();
        assert!(consumed);
        assert_eq!(event.unwrap().action, "play");
        assert_eq!(
            ui.button_visual_state(owner),
            Some(UiButtonVisualState::Hovered)
        );
        ui.pointer_move(None);
        assert_eq!(color(&ui, owner), NORMAL);
        assert_eq!(
            ui.button_visual_state(owner),
            Some(UiButtonVisualState::Normal)
        );
    }

    #[test]
    fn fade_interpolates_across_refresh_retarget_and_advance_transitions() {
        let mut scene = SceneGraph::new(1);
        let owner = spawn(
            &mut scene,
            button([0.0, 0.0], [1.0, 1.0], Some("fade")),
            RAMP,
        );
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(color(&ui, owner), [0.0, 0.0, 0.0, 1.0]);

        ui.pointer_move(Some([50.0; 2]));
        assert_eq!(
            color(&ui, owner),
            [0.0, 0.0, 0.0, 1.0],
            "fade starts at current colour"
        );
        ui.update_hover(&scene, 0.25).unwrap();
        assert_color(color(&ui, owner), [0.25, 0.0, 0.0, 1.0]);
        // Refresh re-extracts authored colours and must restore fade progress.
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_color(color(&ui, owner), [0.25, 0.0, 0.0, 1.0]);
        ui.update_hover(&scene, 0.25).unwrap();
        assert_color(color(&ui, owner), [0.5, 0.0, 0.0, 1.0]);

        // A press mid-fade retargets from the currently blended colour.
        assert!(ui.pointer_press().unwrap());
        assert_color(color(&ui, owner), [0.5, 0.0, 0.0, 1.0]);
        ui.update_hover(&scene, 0.5).unwrap();
        assert_color(color(&ui, owner), [0.25, 0.5, 0.0, 1.0]);
        let (_, event) = ui.pointer_release();
        assert_eq!(event.unwrap().action, "fade");
        ui.update_hover(&scene, 1.0).unwrap();
        assert_color(color(&ui, owner), [1.0, 0.0, 0.0, 1.0]);

        ui.pointer_move(None);
        ui.update_hover(&scene, 0.5).unwrap();
        assert_color(color(&ui, owner), [0.5, 0.0, 0.0, 1.0]);
        ui.update_hover(&scene, 0.5).unwrap();
        assert_color(color(&ui, owner), [0.0, 0.0, 0.0, 1.0]);
        ui.update_hover(&scene, 1.0).unwrap();
        assert_color(color(&ui, owner), [0.0, 0.0, 0.0, 1.0]);

        // `advance_transitions` is the host-facing time step for hosts without
        // update_hover: it resolves the pointer target and returns change.
        ui.pointer_move(Some([50.0; 2]));
        assert!(ui.advance_transitions(0.5));
        assert_color(color(&ui, owner), [0.5, 0.0, 0.0, 1.0]);
        assert!(ui.advance_transitions(0.5));
        assert_color(color(&ui, owner), [1.0, 0.0, 0.0, 1.0]);
        assert!(!ui.advance_transitions(0.5));
        assert!(!ui.advance_transitions(-0.5));
        assert!(!ui.advance_transitions(f32::NAN));
        assert_color(color(&ui, owner), [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn canvas_group_disabled_and_alpha_override_hover_colours() {
        let mut scene = SceneGraph::new(3);
        let root = scene.spawn(None, Transform::default()).unwrap();
        let mut root_element = button([0.0, 0.0], [1.0, 1.0], None);
        root_element.color = [0.0; 4];
        scene.insert_component(root, root_element).unwrap();
        let child = scene.spawn(Some(root), Transform::default()).unwrap();
        scene
            .insert_component(child, button([0.0, 0.0], [0.5, 0.5], Some("child")))
            .unwrap();
        scene.insert_component(child, block(0.0)).unwrap();
        let group = |alpha, interactable| UiCanvasGroup {
            alpha,
            interactable,
            blocks_raycasts: true,
            ignore_parent_groups: false,
        };
        scene.insert_component(root, group(1.0, false)).unwrap();

        let mut ui = SceneUiRuntime::new(3);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(color(&ui, child), DISABLED);
        ui.pointer_move(Some([25.0, 25.0]));
        assert_eq!(color(&ui, child), DISABLED);
        assert!(ui.pointer_press().unwrap(), "disabled group still occludes");
        assert_eq!(color(&ui, child), DISABLED);
        ui.pointer_release();

        // Re-enabling the CanvasGroup while the pointer rests on the button
        // resolves hover immediately (zero fade) and keeps pointer focus.
        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .interactable = true;
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(
            ui.button_visual_state(child),
            Some(UiButtonVisualState::Hovered)
        );
        assert_eq!(color(&ui, child), HOVER);

        // Group alpha multiplies the transition alpha exactly once and is
        // re-applied identically across refreshes.
        scene
            .component_mut::<UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .alpha = 0.5;
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_color(color(&ui, child), [0.2, 0.3, 0.4, 0.5]);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_color(color(&ui, child), [0.2, 0.3, 0.4, 0.5]);

        scene
            .component_mut::<UiElement>(child)
            .unwrap()
            .unwrap()
            .enabled = false;
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(
            ui.button_visual_state(child),
            Some(UiButtonVisualState::Disabled)
        );
        assert_color(color(&ui, child), [0.4, 0.5, 0.6, 0.25]);
    }

    #[test]
    fn multiple_buttons_are_independent_and_keep_click_and_tooltip_paths() {
        let mut scene = SceneGraph::new(4);
        let first = spawn(
            &mut scene,
            button([0.0, 0.0], [0.5, 1.0], Some("first")),
            block(0.0),
        );
        scene
            .insert_component(
                first,
                UiTooltip {
                    text: "First".into(),
                    font: "interface".into(),
                    delay: 0.5,
                },
            )
            .unwrap();
        let second = spawn(
            &mut scene,
            button([0.5, 0.0], [0.5, 1.0], Some("second")),
            block(0.0),
        );
        let mut ui = SceneUiRuntime::new(4);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(color(&ui, first), NORMAL);
        assert_eq!(color(&ui, second), NORMAL);

        ui.pointer_move(Some([25.0, 50.0]));
        assert_eq!(color(&ui, first), HOVER);
        assert_eq!(color(&ui, second), NORMAL);
        ui.update_hover(&scene, 0.25).unwrap();
        assert!(ui.tooltip().is_none());
        ui.update_hover(&scene, 0.3).unwrap();
        assert_eq!(ui.tooltip().unwrap().text, "First");

        assert!(ui.pointer_press().unwrap());
        assert_eq!(color(&ui, first), PRESSED);
        assert_eq!(color(&ui, second), NORMAL);
        // Dragging onto the other button while held: capture stays pressed,
        // the newly hovered button independently shows hover.
        ui.pointer_move(Some([75.0, 50.0]));
        assert_eq!(color(&ui, first), PRESSED);
        assert_eq!(color(&ui, second), HOVER);
        let (consumed, event) = ui.pointer_release();
        assert!(consumed);
        assert!(
            event.is_none(),
            "release over a different button cancels the click"
        );
        assert_eq!(color(&ui, first), NORMAL);
        assert_eq!(color(&ui, second), HOVER);

        assert!(ui.pointer_press().unwrap());
        assert_eq!(color(&ui, second), PRESSED);
        assert_eq!(color(&ui, first), NORMAL);
        let (_, event) = ui.pointer_release();
        assert_eq!(event.unwrap().action, "second");
        assert_eq!(color(&ui, second), HOVER);
        ui.pointer_move(None);
        assert_eq!(color(&ui, second), NORMAL);
    }

    #[test]
    fn keyboard_navigation_and_activation_choose_hover_and_pressed() {
        let mut scene = SceneGraph::new(2);
        let first = spawn(
            &mut scene,
            button([0.0, 0.0], [0.5, 1.0], Some("first")),
            block(0.0),
        );
        let second = spawn(
            &mut scene,
            button([0.5, 0.0], [0.5, 1.0], Some("second")),
            block(0.0),
        );
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.traverse(false);
        assert_eq!(ui.focused_owner(), Some(first));
        assert_eq!(
            ui.button_visual_state(first),
            Some(UiButtonVisualState::Hovered)
        );
        assert_eq!(color(&ui, first), HOVER);

        ui.key_press();
        assert_eq!(
            ui.button_visual_state(first),
            Some(UiButtonVisualState::Pressed)
        );
        assert_eq!(color(&ui, first), PRESSED);
        ui.cancel_key_press();
        assert_eq!(
            ui.button_visual_state(first),
            Some(UiButtonVisualState::Hovered)
        );
        ui.key_press();
        let event = ui.key_release();
        assert_eq!(event.unwrap().action, "first");
        assert_eq!(
            ui.button_visual_state(first),
            Some(UiButtonVisualState::Hovered)
        );

        ui.traverse(false);
        assert_eq!(ui.focused_owner(), Some(second));
        assert_eq!(color(&ui, first), NORMAL);
        assert_eq!(color(&ui, second), HOVER);
        ui.cancel();
        assert_eq!(color(&ui, second), NORMAL);

        // Pointer focus does not count as keyboard navigation highlight.
        ui.pointer_move(Some([25.0, 50.0]));
        assert!(ui.pointer_press().unwrap());
        let _ = ui.pointer_release();
        assert_eq!(ui.focused_owner(), Some(first));
        assert_eq!(color(&ui, first), HOVER);
        ui.pointer_move(None);
        assert_eq!(color(&ui, first), NORMAL);
    }

    #[test]
    fn transitions_absent_leave_snapshot_exactly_equal_to_extract() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut plain = button([0.0, 0.0], [1.0, 1.0], Some("plain"));
        plain.text = Some(UiText {
            font: "interface".into(),
            content: "Plain".into(),
            size: 16.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, plain).unwrap();
        scene
            .insert_component(
                owner,
                UiImage {
                    texture: "ui/plain".into(),
                    ..UiImage::default()
                },
            )
            .unwrap();
        let expected = extract_scene_ui(&scene, [100.0; 2], 4).unwrap();
        let mut ui = SceneUiRuntime::new(4);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(ui.snapshot().unwrap(), &expected);
        assert!(ui.button_color(owner).is_none());
        assert!(ui.button_visual_state(owner).is_none());

        ui.pointer_move(Some([50.0; 2]));
        ui.update_hover(&scene, 0.5).unwrap();
        assert_eq!(ui.snapshot().unwrap(), &expected);
        assert!(ui.pointer_press().unwrap());
        ui.update_hover(&scene, 0.5).unwrap();
        assert_eq!(ui.snapshot().unwrap(), &expected);
        let _ = ui.pointer_release();
        ui.pointer_move(None);
        ui.update_hover(&scene, 0.5).unwrap();
        assert_eq!(ui.snapshot().unwrap(), &expected);
    }

    #[test]
    fn snapshot_matches_layout_ignores_transition_colour_and_detects_real_changes() {
        let mut scene = SceneGraph::new(1);
        let owner = spawn(
            &mut scene,
            button([0.0, 0.0], [1.0, 1.0], Some("match")),
            block(0.0),
        );
        let authored = extract_scene_ui(&scene, [100.0; 2], 2).unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_ne!(ui.snapshot().unwrap(), &authored);
        assert!(ui.snapshot_matches_layout(&authored));
        ui.pointer_move(Some([50.0; 2]));
        assert_ne!(ui.snapshot().unwrap(), &authored);
        assert!(ui.snapshot_matches_layout(&authored));

        let mut changed = authored.clone();
        changed.elements[0].descriptor.action = Some("different".into());
        assert!(!ui.snapshot_matches_layout(&changed));
        let mut changed = authored.clone();
        changed.elements[0].rect[0] += 1.0;
        assert!(!ui.snapshot_matches_layout(&changed));
        assert!(!SceneUiRuntime::new(1).snapshot_matches_layout(&authored));
        assert_eq!(owner, ui.snapshot().unwrap().elements[0].owner);
    }

    #[test]
    fn snapshot_matches_layout_ignores_aspect_fitted_rect_but_keeps_authored_edits() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, button([0.0, 0.0], [0.25, 0.5], Some("fit")))
            .unwrap();
        scene
            .insert_component(
                owner,
                UiAspectRatioFitter {
                    aspect_ratio: 2.0,
                    mode: UiAspectMode::FitInParent,
                },
            )
            .unwrap();
        let viewport = [1000.0, 800.0];
        let admitted = extract_scene_ui(&scene, viewport, 4).unwrap();
        assert_eq!(admitted.elements[0].rect, [0.0, 150.0, 1000.0, 500.0]);
        let mut ui = SceneUiRuntime::new(4);
        ui.refresh(&scene, viewport).unwrap();
        assert_eq!(ui.snapshot().unwrap(), &admitted);
        assert!(ui.snapshot_matches_layout(&admitted));

        // An admitted layout that carries the authored pre-fit rect is still
        // accepted: the fitted rect is derived from the descriptor at
        // extraction and is treated as runtime-derived.
        let mut prefit = admitted.clone();
        prefit.elements[0].rect = [0.0, 0.0, 250.0, 400.0];
        prefit.elements[0].clip = Some([0.0, 0.0, 250.0, 400.0]);
        assert!(ui.snapshot_matches_layout(&prefit));

        // Authored descriptor edits (including aspect/mode) remain real changes.
        let mut changed = admitted.clone();
        changed.elements[0].aspect_ratio_fitter = Some(UiAspectRatioFitter {
            aspect_ratio: 3.0,
            mode: UiAspectMode::FitInParent,
        });
        assert!(!ui.snapshot_matches_layout(&changed));
        let mut changed = admitted.clone();
        changed.elements[0].aspect_ratio_fitter = None;
        assert!(!ui.snapshot_matches_layout(&changed));
        let mut changed = admitted.clone();
        changed.elements[0].descriptor.origin = [0.1, 0.0];
        assert!(!ui.snapshot_matches_layout(&changed));

        // A real ratio edit re-extracts a different fitted rect and rejects
        // the previous admission.
        scene
            .insert_component(
                owner,
                UiAspectRatioFitter {
                    aspect_ratio: 1.0,
                    mode: UiAspectMode::FitInParent,
                },
            )
            .unwrap();
        ui.refresh(&scene, viewport).unwrap();
        assert_eq!(
            ui.snapshot().unwrap().elements[0].rect,
            [100.0, 0.0, 800.0, 800.0]
        );
        assert!(!ui.snapshot_matches_layout(&admitted));
        assert!(ui.snapshot_matches_layout(ui.snapshot().unwrap()));
    }

    #[test]
    fn text_shadow_and_outline_are_independent_of_button_tint() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut value = button([0.0, 0.0], [1.0, 1.0], Some("play"));
        value.text = Some(UiText {
            font: "interface".into(),
            content: "PLAY".into(),
            size: 20.0,
            color: [1.0, 0.5, 0.25, 1.0],
        });
        scene.insert_component(owner, value).unwrap();
        scene.insert_component(owner, block(0.0)).unwrap();
        let shadow = UiTextShadow {
            offset: [2.0, 3.0],
            color: [0.25, 0.5, 0.75, 0.8],
        };
        let outline = UiTextOutline {
            color: [0.1, 0.2, 0.3, 1.0],
            distance: 2.0,
        };
        scene.insert_component(owner, shadow).unwrap();
        scene.insert_component(owner, outline).unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        let before = ui.snapshot().unwrap().elements[0].clone();
        assert_eq!(before.text_shadow, Some(shadow));
        assert_eq!(before.text_outline, Some(outline));
        assert_eq!(before.descriptor.color, NORMAL);

        ui.pointer_move(Some([50.0; 2]));
        let after = ui.snapshot().unwrap().elements[0].clone();
        assert_eq!(after.descriptor.color, HOVER);
        // Button ColorTint changes only the fill. Text, shadow and outline
        // keep their own colours and order.
        assert_eq!(
            after.descriptor.text.as_ref().unwrap().color,
            [1.0, 0.5, 0.25, 1.0]
        );
        assert_eq!(after.text_shadow, Some(shadow));
        assert_eq!(after.text_outline, Some(outline));
        let passes = after.text_effect_passes();
        assert_eq!(passes.len(), 6);
        assert_eq!(passes[0].offset, [2.0, 3.0]);
        assert_eq!(passes[0].color, shadow.color);
        assert_eq!(passes[1].offset, [-2.0, 0.0]);
        for pass in &passes[1..5] {
            assert_eq!(pass.color, outline.color);
        }
        assert_eq!(passes[5].offset, [0.0, 0.0]);
        assert_eq!(passes[5].color, [1.0, 0.5, 0.25, 1.0]);
    }
}

#[path = "ui_runtime/scroll_page.rs"]
mod scroll_page;
mod text;

#[path = "ui_runtime_checkpoint.rs"]
mod checkpoint;
pub use checkpoint::{SceneUiCheckpoint, SceneUiSnapshotCheckpoint};

#[cfg(test)]
mod scroll_runtime_tests {
    use super::*;
    use crate::UiElement;
    use voxy_scene::Transform;

    #[test]
    fn wheel_scroll_updates_the_hit_container_only() {
        let mut scene = SceneGraph::new(1);
        let root = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                root,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                root,
                UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.scroll_at(&mut scene, [50.0, 50.0], [0.0, 10.0]).unwrap());
        assert_eq!(
            scene.component::<UiScroll>(root).unwrap().unwrap().offset,
            [0.0, 10.0]
        );
        assert!(
            !ui.scroll_at(&mut scene, [200.0, 200.0], [0.0, 10.0])
                .unwrap()
        );
    }

    #[test]
    fn pointer_drag_translates_the_scroll_container_and_release_ends_it() {
        let mut scene = SceneGraph::new(1);
        let root = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                root,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                root,
                UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([50.0, 50.0]));
        ui.pointer_press().unwrap();
        assert!(ui.scroll_drag_active());
        ui.pointer_move(Some([50.0, 70.0]));
        assert!(ui.drag_scroll(&mut scene).unwrap());
        assert_eq!(
            scene.component::<UiScroll>(root).unwrap().unwrap().offset,
            [0.0, -20.0]
        );
        ui.pointer_release();
        assert!(!ui.scroll_drag_active());
    }

    #[test]
    fn page_scroll_moves_focused_container_by_half_viewport() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: Some("scroll".into()),
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let child = scene.spawn(Some(owner), Transform::default()).unwrap();
        scene
            .insert_component(
                child,
                UiElement {
                    origin: [0.0; 2],
                    size: [2.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.focus_owner(owner));
        assert!(ui.scroll_focused_page(&mut scene, 1).unwrap());
        let offset = scene
            .component::<crate::UiScroll>(owner)
            .unwrap()
            .unwrap()
            .offset;
        assert_eq!(offset, [0., 50.]);
        ui.refresh(&scene, [100.; 2]).unwrap();
        let visible = ui
            .snapshot()
            .unwrap()
            .elements
            .iter()
            .find(|e| e.owner == child)
            .unwrap();
        assert_eq!(visible.rect[1], -offset[1]);
        assert_eq!(visible.clip, Some([0., 0., 100., 100.]));
    }

    #[test]
    fn scrollbar_track_click_pages_toward_cursor() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let child = scene.spawn(Some(owner), Transform::default()).unwrap();
        scene
            .insert_component(
                child,
                UiElement {
                    origin: [0.0; 2],
                    size: [2.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.scrollbar_track_click(&mut scene, [98.0, 90.0]).unwrap());
        let offset = scene
            .component::<crate::UiScroll>(owner)
            .unwrap()
            .unwrap()
            .offset;
        assert_eq!(offset, [0., 100.]);
        ui.refresh(&scene, [100.; 2]).unwrap();
        let visible = ui
            .snapshot()
            .unwrap()
            .elements
            .iter()
            .find(|e| e.owner == child)
            .unwrap();
        assert_eq!(visible.rect[1], -offset[1]);
        assert_eq!(visible.clip, Some([0., 0., 100., 100.]));
    }

    #[test]
    fn pinch_multiplies_container_zoom_and_clamps_it() {
        let mut scene = SceneGraph::new(1);
        let root = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                root,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                root,
                UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.pinch_at(&mut scene, [50.0; 2], 2.0).unwrap());
        assert_eq!(
            scene.component::<UiScroll>(root).unwrap().unwrap().zoom,
            2.0
        );
        assert!(ui.pinch_at(&mut scene, [50.0; 2], 10.0).unwrap());
        assert_eq!(
            scene.component::<UiScroll>(root).unwrap().unwrap().zoom,
            4.0
        );
        assert!(!ui.pinch_at(&mut scene, [500.0; 2], 2.0).unwrap());
    }

    #[test]
    fn scrollbar_thumb_drag_updates_offset() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let child = scene.spawn(Some(owner), Transform::default()).unwrap();
        scene
            .insert_component(
                child,
                UiElement {
                    origin: [0.0; 2],
                    size: [2.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.begin_scrollbar_drag(&scene, [98.0, 25.0]));
        assert!(ui.scrollbar_dragging());
        ui.drag_scrollbar(&mut scene, [98.0, 100.0]).unwrap();
        let offset = scene
            .component::<crate::UiScroll>(owner)
            .unwrap()
            .unwrap()
            .offset;
        assert_eq!(offset, [0., 100.]);
        ui.refresh(&scene, [100.; 2]).unwrap();
        let visible = ui
            .snapshot()
            .unwrap()
            .elements
            .iter()
            .find(|e| e.owner == child)
            .unwrap();
        assert_eq!(visible.rect[1], -offset[1]);
        assert_eq!(visible.clip, Some([0., 0., 100., 100.]));
        ui.end_scrollbar_drag();
        assert!(!ui.scrollbar_dragging());
    }
}

#[test]
fn scroll_offsets_clamp_to_content_extents() {
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            crate::UiElement {
                origin: [0.0; 2],
                size: [1.0; 2],
                color: [1.0; 4],
                layer: 0,
                enabled: true,
                action: None,
                text: None,
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            crate::UiScroll {
                offset: [0.0; 2],
                zoom: 1.0,
                ..Default::default()
            },
        )
        .unwrap();
    let child = scene
        .spawn(Some(owner), voxy_scene::Transform::default())
        .unwrap();
    scene
        .insert_component(
            child,
            crate::UiElement {
                origin: [0.0; 2],
                size: [2.0; 2],
                color: [1.0; 4],
                layer: 0,
                enabled: true,
                action: None,
                text: None,
            },
        )
        .unwrap();
    let mut ui = SceneUiRuntime::new(2);
    ui.refresh(&scene, [100.0, 100.0]).unwrap();
    ui.set_scroll_owner(&mut scene, owner, [10_000.0, 10_000.0])
        .unwrap();
    let scroll = scene.component::<crate::UiScroll>(owner).unwrap().unwrap();
    assert_eq!(scroll.offset, [100.0, 100.0]);
}

#[cfg(test)]
mod dropdown_runtime_tests {
    use super::*;
    use crate::UiElement;
    use voxy_scene::Transform;

    #[test]
    fn clicking_a_dropdown_cycles_to_the_next_option() {
        let mut scene = SceneGraph::new(1);
        let root = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                root,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(root, UiControl::dropdown(0, 3).unwrap())
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([50.0; 2]));
        ui.pointer_press().unwrap();
        ui.pointer_release();
        ui.key_press();
        let _ = ui.key_release();
        let event = ui.take_control_event().expect("dropdown value event");
        assert_eq!(event.value, 1.0);
        assert_eq!(ui.control_value(root), Some((1.0, false)));
    }

    #[test]
    fn dropdown_click_opens_options_and_selects_a_child_option() {
        let mut scene = SceneGraph::new(2);
        let parent = scene.spawn(None, Transform::default()).unwrap();
        let option = scene.spawn(Some(parent), Transform::default()).unwrap();
        let element = |origin: [f32; 2], size: [f32; 2]| UiElement {
            origin,
            size,
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: None,
        };
        scene
            .insert_component(parent, element([0.0; 2], [1.0; 2]))
            .unwrap();
        scene
            .insert_component(parent, UiControl::dropdown(0, 2).unwrap())
            .unwrap();
        scene
            .insert_component(
                parent,
                crate::UiDropdown {
                    options: vec!["a".into(), "b".into()],
                    open: false,
                },
            )
            .unwrap();
        scene
            .insert_component(option, element([0.0, 0.5], [0.5; 2]))
            .unwrap();
        scene
            .insert_component(option, crate::UiDropdownOption { index: 1 })
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(
            ui.click_dropdown(&mut scene, [100.0; 2], [50.0; 2])
                .unwrap()
        );
        assert!(
            scene
                .component::<crate::UiDropdown>(parent)
                .unwrap()
                .unwrap()
                .open
        );
        assert!(
            ui.click_dropdown(&mut scene, [100.0; 2], [10.0, 60.0])
                .unwrap()
        );
        assert!(
            !scene
                .component::<crate::UiDropdown>(parent)
                .unwrap()
                .unwrap()
                .open
        );
        assert_eq!(ui.control_value(parent), Some((1.0, false)));
        assert_eq!(ui.take_control_event().unwrap().value, 1.0);
    }
    #[test]
    fn tab_bar_option_selection_keeps_the_bar_open() {
        let mut scene = SceneGraph::new(2);
        let parent = scene.spawn(None, Transform::default()).unwrap();
        let option = scene.spawn(Some(parent), Transform::default()).unwrap();
        let element = |origin: [f32; 2], size: [f32; 2]| crate::UiElement {
            origin,
            size,
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: None,
        };
        let parent_element = element([0.0; 2], [1.0, 0.5]);
        let option_element = element([0.5, 0.0], [0.5; 2]);
        scene.insert_component(parent, parent_element).unwrap();
        scene.insert_component(option, option_element).unwrap();
        scene
            .insert_component(
                parent,
                crate::UiDropdown {
                    options: vec!["a".into(), "b".into()],
                    open: true,
                },
            )
            .unwrap();
        scene
            .insert_component(parent, UiControl::tab_bar(0, 2).unwrap())
            .unwrap();
        scene
            .insert_component(option, crate::UiDropdownOption { index: 1 })
            .unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(
            ui.click_dropdown(&mut scene, [100.0; 2], [75.0, 25.0])
                .unwrap()
        );
        assert_eq!(ui.control_value(parent), Some((1.0, false)));
        assert!(
            scene
                .component::<crate::UiDropdown>(parent)
                .unwrap()
                .unwrap()
                .open
        );
        assert!(
            !ui.click_dropdown(&mut scene, [100.0; 2], [25.0, 25.0])
                .unwrap()
        );
        assert!(
            scene
                .component::<crate::UiDropdown>(parent)
                .unwrap()
                .unwrap()
                .open
        );
    }
    #[test]
    fn focused_tab_bar_adjusts_selection() {
        let mut scene = SceneGraph::new(1);
        let bar = scene.spawn(None, Transform::default()).unwrap();
        let element = crate::UiElement {
            origin: [0.0; 2],
            size: [1.0; 2],
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: None,
        };
        scene.insert_component(bar, element).unwrap();
        scene
            .insert_component(bar, UiControl::tab_bar(0, 3).unwrap())
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.focus_owner(bar));
        let event = ui.adjust_focused_control(1.0).unwrap();
        assert_eq!(ui.control_value(bar), Some((1.0, false)));
        assert_eq!(event.kind, UiControlKind::TabBar);
        let event = ui.adjust_focused_control(-1.0).unwrap();
        assert_eq!(ui.control_value(bar), Some((0.0, false)));
        assert_eq!(event.kind, UiControlKind::TabBar);
    }
    #[test]
    fn accessibility_replace_text_updates_input_and_emits_event() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let element = crate::UiElement {
            origin: [0.0; 2],
            size: [1.0; 2],
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: Some(crate::UiText {
                font: "interface".into(),
                content: "old".into(),
                size: 16.0,
                color: [1.0; 4],
            }),
        };
        scene.insert_component(owner, element).unwrap();
        scene
            .insert_component(
                owner,
                crate::UiTextInput {
                    text: "old".into(),
                    max_bytes: 16,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        let event = ui.replace_text(owner, "new").unwrap().unwrap();
        assert_eq!(event.text, "new");
        let snapshot = ui.snapshot_with_text().unwrap();
        assert_eq!(
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "new"
        );
        assert!(ui.replace_text(owner, "too-long-for-max-bytes").is_err());
    }
    #[test]
    fn accessibility_scroll_owner_updates_authored_scroll() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                crate::UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.scroll_owner(&mut scene, owner, [10.0, -20.0]).unwrap());
        let scroll = scene.component::<UiScroll>(owner).unwrap().unwrap();
        assert_eq!(scroll.offset, [10.0, -20.0]);
        assert!(!ui.scroll_owner(&mut scene, owner, [f32::NAN, 0.0]).unwrap());
    }
    #[test]
    fn accessibility_set_scroll_offset_clamps_and_updates() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                crate::UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(
            ui.set_scroll_owner(&mut scene, owner, [20_000.0, -20.0])
                .unwrap()
        );
        assert_eq!(
            scene.component::<UiScroll>(owner).unwrap().unwrap().offset,
            [10_000.0, -20.0]
        );
        assert!(
            !ui.set_scroll_owner(&mut scene, owner, [f32::NAN, 0.0])
                .unwrap()
        );
    }
    #[test]
    fn start_toggle_enters_and_leaves_navigation_mode() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                crate::UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: Some("play".into()),
                    text: None,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(!ui.keyboard_navigation_active());
        ui.toggle_keyboard_navigation();
        assert!(ui.keyboard_navigation_active());
        assert_eq!(ui.focused_owner(), Some(owner));
        ui.toggle_keyboard_navigation();
        assert!(!ui.keyboard_navigation_active());
    }
    #[test]
    fn scroll_into_view_brings_a_child_into_the_container() {
        let mut scene = SceneGraph::new(2);
        let container = scene.spawn(None, Transform::default()).unwrap();
        let child = scene.spawn(Some(container), Transform::default()).unwrap();
        scene
            .insert_component(
                container,
                crate::UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                container,
                UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                child,
                crate::UiElement {
                    origin: [0.0, 1.2],
                    size: [1.0, 0.2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.scroll_into_view(&mut scene, child).unwrap());
        let offset = scene
            .component::<UiScroll>(container)
            .unwrap()
            .unwrap()
            .offset;
        let visible = ui
            .snapshot()
            .unwrap()
            .elements
            .iter()
            .find(|e| e.owner == child)
            .unwrap();
        assert!((visible.rect[1] - 80.).abs() < 0.001);
        assert_eq!(visible.clip, Some(visible.rect));
        assert!(offset[1] > 0.0, "offset={offset:?}");
        assert!(!ui.scroll_into_view(&mut scene, child).unwrap());
    }
    #[test]
    fn accessibility_set_control_value_clamps_and_quantizes() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                crate::UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(owner, UiControl::slider(2.0, 0.0, 10.0, 2.0).unwrap())
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        let event = ui.set_control_value(owner, 7.0).unwrap();
        assert_eq!(event.value, 8.0);
        assert_eq!(ui.control_value(owner), Some((8.0, false)));
        let event = ui.set_control_value(owner, -50.0).unwrap();
        assert_eq!(event.value, 0.0);
        assert!(ui.set_control_value(owner, f32::NAN).is_none());
    }
    #[test]
    fn focus_traversal_exposes_ensure_focus_visible() {
        let mut scene = SceneGraph::new(3);
        let container = scene.spawn(None, Transform::default()).unwrap();
        let first = scene.spawn(Some(container), Transform::default()).unwrap();
        let element = |origin: [f32; 2], size: [f32; 2], action: &str| crate::UiElement {
            origin,
            size,
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: Some(action.into()),
            text: None,
        };
        scene
            .insert_component(container, element([0.0; 2], [1.0; 2], "root"))
            .unwrap();
        scene
            .insert_component(
                container,
                UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(first, element([0.0, 0.0], [1.0, 0.2], "first"))
            .unwrap();
        let mut ui = SceneUiRuntime::new(3);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.focus_owner(first));
        assert!(!ui.ensure_focus_visible(&mut scene).unwrap());
    }
}

#[cfg(test)]
mod text_input_runtime_tests {
    use super::*;
    use crate::{UiElement, UiText, UiTextInput};
    use voxy_scene::{ObjectId, SceneGraph, Transform};

    const VIEWPORT: [f32; 2] = [200.0, 100.0];

    fn field_scene(text: &str, placeholder: Option<&str>, read_only: bool) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.1, 0.1],
                    size: [0.8, 0.4],
                    color: [0.1, 0.2, 0.3, 1.0],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: text.into(),
                        size: 20.0,
                        color: [1.0, 0.9, 0.8, 1.0],
                    }),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: text.into(),
                    max_bytes: 64,
                    placeholder: placeholder.map(str::to_owned),
                    read_only,
                    placeholder_color: [0.25, 0.5, 0.75, 0.5],
                    content_type: crate::UiTextInputContentType::Standard,
                    character_limit: None,
                    line_type: crate::UiTextInputLineType::SingleLine,
                },
            )
            .unwrap();
        (scene, owner)
    }

    #[test]
    fn placeholder_is_active_only_while_empty_and_unfocused() {
        let (scene, owner) = field_scene("", Some("Enter name"), false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.text_input_placeholder_active(owner));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("Enter name"));
        assert_eq!(ui.text_value(owner), Some(""));
        let snapshot = ui.snapshot_with_text().unwrap();
        let element = &snapshot.elements[0];
        assert!(element.text_input_placeholder_active);
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().content,
            "Enter name"
        );
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().color,
            [0.25, 0.5, 0.75, 0.5]
        );
        // The stored runtime value stays empty; only the display text is substituted.
        assert_eq!(element.text_input.as_ref().unwrap().text, "");
        // Extraction keeps the authored descriptor and never derives placeholder state.
        assert!(!ui.snapshot().unwrap().elements[0].text_input_placeholder_active);
        assert_eq!(
            ui.snapshot().unwrap().elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            ""
        );

        ui.focus_text(Some(owner));
        assert!(!ui.text_input_placeholder_active(owner));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some(""));
        let focused = ui.snapshot_with_text().unwrap();
        assert!(!focused.elements[0].text_input_placeholder_active);
        assert_eq!(
            focused.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            ""
        );
        assert_eq!(
            focused.elements[0].descriptor.text.as_ref().unwrap().color,
            [1.0, 0.9, 0.8, 1.0]
        );

        ui.insert_text("Ada").unwrap();
        ui.focus_text(None);
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("Ada"));
        assert!(!ui.text_input_placeholder_active(owner));
        assert_eq!(
            ui.snapshot_with_text().unwrap().elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "Ada"
        );
        // Clearing the value brings the placeholder back after blur.
        ui.focus_text(Some(owner));
        ui.select_all_text();
        ui.backspace_text().unwrap();
        assert!(!ui.text_input_placeholder_active(owner));
        ui.focus_text(None);
        assert!(ui.text_input_placeholder_active(owner));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("Enter name"));
    }

    #[test]
    fn authored_text_wins_and_empty_placeholder_is_never_active() {
        let (scene, owner) = field_scene("Pilot", Some("Callsign"), false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(!ui.text_input_placeholder_active(owner));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("Pilot"));
        assert_eq!(
            ui.snapshot_with_text().unwrap().elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "Pilot"
        );
        ui.focus_text(Some(owner));
        ui.select_all_text();
        ui.backspace_text().unwrap();
        assert!(!ui.text_input_placeholder_active(owner));
        ui.focus_text(None);
        assert!(ui.text_input_placeholder_active(owner));

        let (empty, owner) = field_scene("", Some(""), false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&empty, VIEWPORT).unwrap();
        assert!(!ui.text_input_placeholder_active(owner));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some(""));
        assert_eq!(
            ui.snapshot_with_text().unwrap().elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            ""
        );

        let (none, owner) = field_scene("", None, false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&none, VIEWPORT).unwrap();
        assert!(!ui.text_input_placeholder_active(owner));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some(""));
    }

    #[test]
    fn text_overlay_snapshot_carries_placeholder_color_and_flag() {
        let (scene, owner) = field_scene("", Some("Enter name"), false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        let overlay = ui.text_overlay_snapshot().unwrap();
        assert_eq!(overlay.elements.len(), 1);
        assert!(overlay.elements[0].text_input_placeholder_active);
        let text = overlay.elements[0].descriptor.text.as_ref().unwrap();
        assert_eq!(text.content, "Enter name");
        assert_eq!(text.color, [0.25, 0.5, 0.75, 0.5]);

        ui.focus_text(Some(owner));
        assert!(ui.text_overlay_snapshot().is_none());

        ui.insert_text("A").unwrap();
        ui.focus_text(None);
        let overlay = ui.text_overlay_snapshot().unwrap();
        assert!(!overlay.elements[0].text_input_placeholder_active);
        assert_eq!(
            overlay.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "A"
        );
        assert_eq!(
            overlay.elements[0].descriptor.text.as_ref().unwrap().color,
            [1.0, 0.9, 0.8, 1.0]
        );
    }

    #[test]
    fn read_only_blocks_every_text_mutation_but_keeps_focus_caret_selection_and_copy() {
        let (mut scene, owner) = field_scene("lock", None, true);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert_eq!(ui.text_input_read_only(owner), Some(true));
        assert!(
            ui.snapshot_with_text().unwrap().elements[0]
                .text_input
                .as_ref()
                .unwrap()
                .read_only
        );
        assert_eq!(ui.text_input_read_only(owner), Some(true));

        ui.focus_text(Some(owner));
        assert_eq!(ui.text_focus(), Some(owner));
        ui.set_text_selection(owner, 0, 2);
        assert_eq!(ui.text_selection(owner), Some((0, 2)));
        assert_eq!(ui.text_cursor(owner), Some(2));
        assert_eq!(ui.copy_text().as_deref(), Some("lo"));

        assert!(ui.insert_text("x").unwrap().is_none());
        assert!(ui.insert_text("猫").unwrap().is_none());
        assert!(ui.replace_selected_text(owner, "x").unwrap().is_none());
        assert!(ui.replace_text(owner, "other").unwrap().is_none());
        assert!(ui.paste_text("x").unwrap().is_none());
        assert!(ui.cut_text().unwrap().is_none());
        assert!(ui.backspace_text().is_none());
        assert!(ui.delete_text().is_none());
        assert!(ui.backspace_word_text().is_none());
        assert!(ui.delete_word_text().is_none());
        assert!(ui.undo_text().is_none());
        assert!(ui.redo_text().is_none());
        assert!(ui.take_text_event().is_none());
        assert_eq!(ui.text_value(owner), Some("lock"));
        assert_eq!(ui.text_selection(owner), Some((0, 2)));
        assert_eq!(ui.text_cursor(owner), Some(2));

        // Caret movement, selection, select-all and copy still work.
        assert!(ui.move_text_cursor(TextCursorMove::End, false).is_some());
        assert_eq!(ui.text_cursor(owner), Some(4));
        assert!(ui.move_text_cursor(TextCursorMove::Left, true).is_some());
        assert_eq!(ui.text_selection(owner), Some((3, 4)));
        assert_eq!(ui.copy_text().as_deref(), Some("k"));
        ui.select_all_text();
        assert_eq!(ui.text_selection(owner), Some((0, 4)));
        assert_eq!(ui.copy_text().as_deref(), Some("lock"));
        assert_eq!(
            ui.snapshot_with_text().unwrap().elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "lock"
        );

        // The authored flag governs the next refresh: turning it off re-enables edits.
        scene
            .component_mut::<UiTextInput>(owner)
            .unwrap()
            .unwrap()
            .read_only = false;
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        ui.set_text_selection(owner, 4, 4);
        assert!(ui.insert_text("!").unwrap().is_some());
        assert_eq!(ui.text_value(owner), Some("lock!"));
    }

    #[test]
    fn read_only_empty_field_still_shows_its_placeholder_until_focused() {
        let (scene, owner) = field_scene("", Some("Locked hint"), true);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.text_input_placeholder_active(owner));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("Locked hint"));
        ui.focus_text(Some(owner));
        assert!(!ui.text_input_placeholder_active(owner));
        assert!(ui.insert_text("x").unwrap().is_none());
        ui.focus_text(None);
        assert!(ui.text_input_placeholder_active(owner));
        assert_eq!(ui.text_value(owner), Some(""));
    }

    #[test]
    fn checkpoint_roundtrip_keeps_descriptors_and_recomputes_placeholder() {
        let (scene, owner) = field_scene("", Some("Enter name"), true);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        let id = ObjectId("field".into());
        let saved = ui.checkpoint(|_| Some(id.clone()), 100_000).unwrap();
        let json = saved.to_json(100_000).unwrap();
        assert!(json.contains("\"placeholder\":\"Enter name\""), "{json}");
        assert!(json.contains("\"read_only\":true"), "{json}");
        let loaded = SceneUiCheckpoint::from_json(&json, 100_000).unwrap();
        let restored = loaded.prepare(&scene, |_| Some(owner), 1, 100_000).unwrap();
        assert_eq!(restored.snapshot(), ui.snapshot());
        assert!(restored.text_input_placeholder_active(owner));
        assert_eq!(
            restored.text_input_display(owner).as_deref(),
            Some("Enter name")
        );
        assert_eq!(restored.text_input_read_only(owner), Some(true));
        // Placeholder state is derived, not a separate stored flag.
        assert!(!json.contains("placeholder_active"));
    }
}

#[cfg(test)]
mod multiline_caret_tests {
    use super::*;
    use crate::{
        TextCaretLayout, TextCaretLine, UiElement, UiText, UiTextInput, UiTextInputLineType,
    };
    use voxy_scene::{SceneGraph, Transform};

    fn row(
        start: usize,
        end: usize,
        newline: bool,
        top: f32,
        advance: f32,
        boundaries: &[(usize, f32)],
    ) -> TextCaretLine {
        TextCaretLine {
            start,
            end,
            newline,
            top,
            height: 20.0,
            origin_x: 10.0,
            advance,
            boundaries: boundaries.to_vec(),
        }
    }

    fn layout(rows: Vec<TextCaretLine>, clip: [f32; 4], text_len: usize) -> TextCaretLayout {
        TextCaretLayout {
            origin_x: 10.0,
            advance: rows.iter().map(|row| row.advance).fold(0.0, f32::max),
            clip,
            boundaries: rows
                .iter()
                .flat_map(|row| row.boundaries.iter().copied())
                .collect(),
            text_len,
            lines: rows,
        }
    }

    fn two_row_layout() -> TextCaretLayout {
        layout(
            vec![
                row(
                    0,
                    4,
                    true,
                    0.0,
                    40.0,
                    &[(0, 10.0), (1, 20.0), (2, 30.0), (3, 40.0), (4, 50.0)],
                ),
                row(5, 7, false, 20.0, 20.0, &[(5, 10.0), (6, 20.0), (7, 30.0)]),
            ],
            [0.0, 0.0, 100.0, 60.0],
            7,
        )
    }

    #[test]
    fn multiline_caret_click_maps_the_clicked_row() {
        let layout = two_row_layout();
        let text = "abcd\nef";
        // x=20 on row 0 is byte 1; the same x on row 1 is byte 6.
        assert_eq!(layout.caret_byte_at(20.0, 5.0, text), Some(1));
        assert_eq!(layout.caret_byte_at(20.0, 25.0, text), Some(6));
        // x-only lookup stays deterministic on the first row.
        assert_eq!(layout.caret_byte(20.0, text), Some(1));
        // Nearest boundary tie resolves to the smaller byte (legacy rule).
        assert_eq!(layout.caret_byte_at(45.0, 5.0, text), Some(3));
        assert_eq!(layout.caret_byte_at(45.0, 25.0, text), Some(7));
        // Clamping to the clip and row span.
        assert_eq!(layout.caret_byte_at(-50.0, 5.0, text), Some(0));
        assert_eq!(layout.caret_byte_at(500.0, 25.0, text), Some(7));
        // y outside the clip clamps to the nearest edge row.
        assert_eq!(layout.caret_byte_at(20.0, -100.0, text), Some(1));
        assert_eq!(layout.caret_byte_at(20.0, 1000.0, text), Some(6));
        // Stale metrics, non-finite input and off-boundary offsets fail closed.
        assert_eq!(layout.caret_byte_at(20.0, 5.0, "abcd\n"), None);
        assert_eq!(layout.caret_byte_at(f32::NAN, 5.0, text), None);
        assert_eq!(layout.caret_byte_at(20.0, f32::NAN, text), None);
    }

    #[test]
    fn multiline_caret_rects_draw_caret_and_selection_per_row() {
        let layout = layout(
            vec![
                row(0, 2, true, 0.0, 20.0, &[(0, 10.0), (1, 20.0), (2, 30.0)]),
                row(3, 3, true, 20.0, 0.0, &[(3, 10.0)]),
                row(4, 6, false, 40.0, 20.0, &[(4, 10.0), (5, 20.0), (6, 30.0)]),
            ],
            [0.0, 0.0, 50.0, 60.0],
            6,
        );

        let caret = |cursor: usize| layout.multiline_rects(cursor, None, 16.0).unwrap().caret;
        assert_eq!(caret(1), Some([20.0, 0.0, 2.0, 16.0]));
        assert_eq!(caret(2), Some([30.0, 0.0, 2.0, 16.0]));
        assert_eq!(caret(3), Some([10.0, 20.0, 2.0, 16.0]));
        assert_eq!(caret(4), Some([10.0, 40.0, 2.0, 16.0]));
        assert_eq!(caret(6), Some([30.0, 40.0, 2.0, 16.0]));
        assert_eq!(caret(99), None);

        // Select-all spans every row, including the empty newline row, to the
        // clip right edge.
        let all = layout
            .multiline_rects(0, Some((0, 6)), 16.0)
            .unwrap()
            .selection;
        assert_eq!(
            all,
            vec![
                [10.0, 0.0, 40.0, 16.0],
                [10.0, 20.0, 40.0, 16.0],
                [10.0, 40.0, 20.0, 16.0],
            ]
        );
        // A selection that stops before the newline does not extend the row.
        let content = layout
            .multiline_rects(0, Some((0, 2)), 16.0)
            .unwrap()
            .selection;
        assert_eq!(content, vec![[10.0, 0.0, 20.0, 16.0]]);
        // A mid-row start extends from that boundary across the newline rows.
        let mid = layout
            .multiline_rects(0, Some((1, 5)), 16.0)
            .unwrap()
            .selection;
        assert_eq!(
            mid,
            vec![
                [20.0, 0.0, 30.0, 16.0],
                [10.0, 20.0, 40.0, 16.0],
                [10.0, 40.0, 10.0, 16.0],
            ]
        );
        // Reversed selections render left-to-right identically.
        let reversed = layout
            .multiline_rects(0, Some((6, 0)), 16.0)
            .unwrap()
            .selection;
        assert_eq!(reversed, all);

        // Rows below the clip do not draw a caret or selection.
        let clipped = layout_with_low_clip();
        assert_eq!(clipped.multiline_rects(5, None, 16.0).unwrap().caret, None);
        assert_eq!(
            clipped
                .multiline_rects(0, Some((0, 6)), 16.0)
                .unwrap()
                .selection
                .len(),
            1,
            "only row 0 intersects the 30 px clip"
        );
        // Single-line layouts keep the legacy host path.
        let mut single = layout.clone();
        single.lines.clear();
        assert_eq!(single.multiline_rects(0, None, 16.0), None);
    }

    fn layout_with_low_clip() -> TextCaretLayout {
        layout(
            vec![
                row(0, 2, true, 0.0, 20.0, &[(0, 10.0), (1, 20.0), (2, 30.0)]),
                row(3, 3, true, 20.0, 0.0, &[(3, 10.0)]),
                row(4, 6, false, 40.0, 20.0, &[(4, 10.0), (5, 20.0), (6, 30.0)]),
            ],
            [0.0, 0.0, 50.0, 20.0],
            6,
        )
    }

    fn multiline_field(text: &str, width: f32) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let field = UiElement {
            origin: [0.0; 2],
            size: [width / 200.0, 1.0],
            color: [0.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: Some(UiText {
                font: "interface".into(),
                content: text.into(),
                size: 20.0,
                color: [1.0; 4],
            }),
        };
        scene.insert_component(owner, field).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: text.into(),
                    max_bytes: 64,
                    line_type: UiTextInputLineType::MultiLineNewline,
                    ..Default::default()
                },
            )
            .unwrap();
        (scene, owner)
    }

    fn click(ui: &mut SceneUiRuntime, point: [f32; 2]) -> bool {
        ui.pointer_move(Some(point));
        let consumed = ui.pointer_press_with_shift(false).unwrap();
        let _ = ui.pointer_release();
        consumed
    }

    #[test]
    fn fallback_multiline_click_uses_hard_newline_rows() {
        let (scene, owner) = multiline_field("ab\ncd", 200.0);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [200.0, 100.0]).unwrap();
        // 20 px font => 24 px fallback row height, 11 px per scalar advance.
        assert!(!ui.focused_text_input_enter_inserts_newline());
        assert!(click(&mut ui, [5.0, 30.0]));
        assert_eq!(ui.text_focus(), Some(owner));
        assert_eq!(ui.text_cursor(owner), Some(3), "row 2 starts at byte 3");
        assert!(click(&mut ui, [5.0, 5.0]));
        assert_eq!(ui.text_cursor(owner), Some(0));
        assert!(click(&mut ui, [15.0, 5.0]));
        assert_eq!(ui.text_cursor(owner), Some(1));
        assert!(click(&mut ui, [15.0, 30.0]));
        assert_eq!(ui.text_cursor(owner), Some(4));
        // Shift-click extends from the caret across rows.
        ui.set_text_selection(owner, 1, 1);
        ui.pointer_move(Some([15.0, 30.0]));
        ui.pointer_press_with_shift(true).unwrap();
        let _ = ui.pointer_release();
        assert_eq!(ui.text_selection(owner), Some((1, 4)));
    }

    #[test]
    fn fallback_multiline_wraps_long_lines_without_prepared_metrics() {
        let (scene, owner) = multiline_field("abcd", 20.0);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [200.0, 100.0]).unwrap();
        // 20 px clip / 11 px per scalar => one scalar per fallback row.
        assert!(click(&mut ui, [5.0, 5.0]));
        assert_eq!(ui.text_cursor(owner), Some(0));
        assert!(click(&mut ui, [5.0, 30.0]));
        assert_eq!(ui.text_cursor(owner), Some(1));
        assert!(click(&mut ui, [5.0, 80.0]));
        assert_eq!(ui.text_cursor(owner), Some(3));
        // Out-of-clip y clamps to the last row in the pure layout mapping.
        assert_eq!(ui.clicked_text_caret(owner, [5.0, 1000.0]), Some(3));
    }
}
