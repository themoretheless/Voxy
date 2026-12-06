//! Scene binding for the existing platform-neutral pointer and focus routers.
use crate::GameplayError;
use crate::{SceneUiSnapshot, UiControl, UiControlKind, extract_scene_ui};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use voxy_scene::{NodeId, SceneGraph};
use voxy_ui::{FocusRouter, HitRegion, KeyAction, PointerAction, PointerRouter, WidgetId};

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextCursorMove {
    Left,
    Right,
    Home,
    End,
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
#[derive(Debug)]
pub struct SceneUiRuntime {
    pointer: PointerRouter,
    focus: FocusRouter,
    bindings: BTreeMap<WidgetId, (NodeId, Option<String>)>,
    controls: BTreeMap<WidgetId, ControlBinding>,
    control_state: BTreeMap<NodeId, ControlValue>,
    text_inputs: BTreeMap<NodeId, voxy_ui::TextInput>,
    text_focus: Option<NodeId>,
    pending_text: Option<UiTextEvent>,
    geometry: BTreeMap<WidgetId, [f32; 4]>,
    identities: HashMap<NodeId, WidgetId>,
    snapshot: Option<SceneUiSnapshot>,
    dragging: Option<WidgetId>,
    pending_control: Option<UiControlEvent>,
    next: u64,
    capacity: usize,
}
impl SceneUiRuntime {
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            pointer: PointerRouter::new(capacity),
            focus: FocusRouter::new(capacity),
            bindings: BTreeMap::new(),
            controls: BTreeMap::new(),
            control_state: BTreeMap::new(),
            text_inputs: BTreeMap::new(),
            text_focus: None,
            pending_text: None,
            geometry: BTreeMap::new(),
            identities: HashMap::new(),
            snapshot: None,
            dragging: None,
            pending_control: None,
            next: 1,
            capacity,
        }
    }
    #[must_use]
    pub fn snapshot(&self) -> Option<&SceneUiSnapshot> {
        self.snapshot.as_ref()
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

    fn text_state(&self, owner: NodeId, descriptor: &crate::UiTextInput) -> voxy_ui::TextInput {
        self.text_inputs
            .get(&owner)
            .cloned()
            .filter(|input| input.text().len() <= descriptor.max_bytes)
            .unwrap_or_else(|| {
                let mut input = voxy_ui::TextInput::new(descriptor.max_bytes);
                input
                    .set_text(descriptor.text.clone())
                    .expect("validated UI text input");
                input
            })
    }

    /// Reconciles scene generation/activity/layout and both UI routers. A failed
    /// descriptor/layout admission preserves the last snapshot and input targets.
    /// Callers must handle failure before drawing/dispatching a deleted old owner.
    /// # Errors
    /// Returns bounded extraction, invalid controls, monotonic identity exhaustion
    /// or router errors.
    pub fn refresh(&mut self, scene: &SceneGraph, viewport: [f32; 2]) -> Result<(), GameplayError> {
        let mut snapshot = extract_scene_ui(scene, viewport, self.capacity)?;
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
                text_inputs.insert(element.owner, self.text_state(element.owner, descriptor));
                if element.clip.is_some() && element.enabled {
                    visible_text.insert(element.owner);
                }
            }
            if let Some(clip) = element.clip {
                let enabled = element.enabled
                    && (element.descriptor.action.is_some()
                        || has_control
                        || element.text_input.is_some());
                geometry.insert(id, clip);
                regions.push(HitRegion {
                    id,
                    origin: [clip[0], clip[1]],
                    size: [clip[2], clip[3]],
                    enabled,
                });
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
        self.pending_text = None;
        self.geometry = geometry;
        self.dragging = self.dragging.filter(|id| {
            self.controls
                .get(id)
                .is_some_and(|binding| binding.descriptor.kind == UiControlKind::Slider)
        });
        self.pending_control = None;
        self.next = next;
        self.snapshot = Some(snapshot);
        Ok(())
    }
    pub fn pointer_move(&mut self, position: Option<[f32; 2]>) -> bool {
        let moved = self.pointer.move_to(position);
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
        let was_held = self.pointer.held();
        let result = self.pointer.press();
        if was_held {
            return Ok(result.consumed);
        }
        let target = match result.action {
            PointerAction::Press(id) => Some(id),
            _ => None,
        };
        self.focus.focus_to(target)?;
        if let Some(owner) = target.and_then(|id| self.bindings.get(&id).map(|(owner, _)| *owner))
            && self.text_inputs.contains_key(&owner)
        {
            self.text_focus = Some(owner);
        }
        if let Some(id) = target
            && let Some(binding) = self.controls.get(&id).cloned()
            && binding.descriptor.kind == UiControlKind::Slider
        {
            self.dragging = Some(id);
            if let Some(position) = self.pointer.position() {
                self.update_slider(id, position);
            }
        }
        Ok(result.consumed)
    }
    /// Snapshot containing only editable text fields with their current runtime
    /// text. Element geometry/colors are retained so a renderer can repaint the
    /// field before drawing the updated label.
    #[must_use]
    pub fn text_overlay_snapshot(&self) -> Option<SceneUiSnapshot> {
        let mut snapshot = (*self.snapshot.as_ref()?).clone();
        snapshot.elements.retain(|element| {
            let Some(authored) = &element.descriptor.text else {
                return false;
            };
            element.text_input.is_some()
                && self
                    .text_inputs
                    .get(&element.owner)
                    .is_some_and(|runtime| runtime.text() != authored.content)
        });
        for element in &mut snapshot.elements {
            let text = self.text_inputs.get(&element.owner)?;
            let label = element.descriptor.text.as_mut()?;
            text.text().clone_into(&mut label.content);
            element.control = None;
            element.control_state = None;
        }
        (!snapshot.elements.is_empty()).then_some(snapshot)
    }

    #[must_use]
    pub fn text_focus(&self) -> Option<NodeId> {
        self.text_focus
    }

    #[must_use]
    pub fn text_value(&self, owner: NodeId) -> Option<&str> {
        self.text_inputs.get(&owner).map(voxy_ui::TextInput::text)
    }

    pub fn focus_text(&mut self, owner: Option<NodeId>) {
        self.text_focus = owner.filter(|owner| self.text_inputs.contains_key(owner));
    }

    /// Couples text focus to the current keyboard focus owner. Call after
    /// `traverse`/`pointer_press`; non-text elements clear the text focus.
    pub fn focus_text_from_focus(&mut self) {
        self.text_focus = self
            .focused_owner()
            .filter(|owner| self.text_inputs.contains_key(owner));
    }

    pub fn take_text_event(&mut self) -> Option<UiTextEvent> {
        self.pending_text.take()
    }

    /// Inserts user text into the focused input.
    /// # Errors
    /// Rejects an over-budget insertion while preserving the previous text.
    pub fn insert_text(&mut self, value: &str) -> Result<Option<UiTextEvent>, GameplayError> {
        let Some(owner) = self.text_focus else {
            return Ok(None);
        };
        let Some(input) = self.text_inputs.get_mut(&owner) else {
            return Ok(None);
        };
        let changed = input.insert(value).map_err(|error| error.to_string())?;
        Ok(changed.then(|| self.text_event(owner)))
    }

    /// Deletes the selection or the previous character.
    pub fn backspace_text(&mut self) -> Option<UiTextEvent> {
        let owner = self.text_focus?;
        let changed = self.text_inputs.get_mut(&owner)?.backspace();
        changed.then(|| self.text_event(owner))
    }

    /// Deletes the selection or the next character.
    pub fn delete_text(&mut self) -> Option<UiTextEvent> {
        let owner = self.text_focus?;
        let changed = self.text_inputs.get_mut(&owner)?.delete();
        changed.then(|| self.text_event(owner))
    }

    pub fn move_text_cursor(
        &mut self,
        movement: TextCursorMove,
        select: bool,
    ) -> Option<UiTextEvent> {
        let owner = self.text_focus?;
        let input = self.text_inputs.get_mut(&owner)?;
        match movement {
            TextCursorMove::Left => input.move_left(select),
            TextCursorMove::Right => input.move_right(select),
            TextCursorMove::Home => input.home(select),
            TextCursorMove::End => input.end(select),
        }
        Some(self.text_event(owner))
    }

    pub fn select_all_text(&mut self) -> Option<UiTextEvent> {
        let owner = self.text_focus?;
        self.text_inputs.get_mut(&owner)?.select_all();
        Some(self.text_event(owner))
    }

    fn text_event(&self, owner: NodeId) -> UiTextEvent {
        let input = self
            .text_inputs
            .get(&owner)
            .expect("focused text input is tracked");
        UiTextEvent {
            owner,
            text: input.text().to_owned(),
            cursor: input.cursor(),
            selection: input.selection(),
        }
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
        let result = self.pointer.release();
        let mut event = None;
        match result.action {
            PointerAction::Release { id, clicked: true } => {
                if let Some(binding) = self.controls.get(&id).cloned() {
                    match binding.descriptor.kind {
                        UiControlKind::Checkbox => self.toggle_checkbox(binding),
                        UiControlKind::Slider => {
                            if let Some(position) = self.pointer.position() {
                                self.update_slider(id, position);
                            }
                            self.dragging = None;
                            self.pending_control = Some(self.control_event(binding));
                        }
                    }
                } else {
                    event = self.event(id);
                }
            }
            PointerAction::Release { id, clicked: false } if self.dragging == Some(id) => {
                self.dragging = None;
            }
            _ => {}
        }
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
        let fraction = ((position[0] - rect[0]) / rect[2]).clamp(0.0, 1.0);
        let descriptor = binding.descriptor;
        let mut value = descriptor.min + fraction * (descriptor.max - descriptor.min);
        if descriptor.step > 0.0 {
            value = descriptor.min
                + ((value - descriptor.min) / descriptor.step).round() * descriptor.step;
        }
        value = value.clamp(descriptor.min, descriptor.max);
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
        self.focus.traverse(reverse);
    }
    /// Native adapters supply one combined activation edge for Enter/Space.
    pub fn key_press(&mut self) {
        self.focus.press();
    }
    pub fn key_release(&mut self) -> Option<UiActionEvent> {
        match self.focus.release() {
            KeyAction::Release { id, clicked: true } => {
                if let Some(binding) = self.controls.get(&id).cloned()
                    && binding.descriptor.kind == UiControlKind::Checkbox
                {
                    self.toggle_checkbox(binding);
                    None
                } else {
                    self.event(id)
                }
            }
            _ => None,
        }
    }
    pub fn cancel(&mut self) {
        self.pointer.cancel();
        self.focus.cancel();
        self.dragging = None;
        self.pending_control = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::{TextCursorMove, UiControl, UiControlKind, UiElement, UiTextInput};
    use voxy_scene::{ObjectId, Transform};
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
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([50.0; 2]));
        ui.pointer_press().unwrap();
        assert_eq!(ui.text_focus(), Some(owner));
        assert_eq!(ui.text_value(owner), Some("ab"));
        let event = ui.insert_text("cd").unwrap().unwrap();
        assert_eq!(event.text, "abcd");
        assert_eq!(ui.backspace_text().unwrap().text, "abc");
        let event = ui.move_text_cursor(TextCursorMove::Home, false).unwrap();
        assert_eq!(event.cursor, 0);
        ui.select_all_text();
        let event = ui.insert_text("z").unwrap().unwrap();
        assert_eq!(event.text, "z");
        assert_eq!(ui.text_value(owner), Some("z"));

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
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.text_overlay_snapshot().is_none());
        ui.pointer_move(Some([50.0; 2]));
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
    fn checkbox_and_slider_emit_values_and_respect_activity() {
        let mut scene = SceneGraph::new(2);
        let checkbox = scene.spawn(None, Transform::default()).unwrap();
        let mut checkbox_element = element(Some("toggle"));
        checkbox_element.size = [0.5, 1.0];
        scene.insert_component(checkbox, checkbox_element).unwrap();
        scene
            .insert_component(checkbox, UiControl::checkbox(false))
            .unwrap();
        let slider = scene.spawn(None, Transform::default()).unwrap();
        let mut slider_element = element(None);
        slider_element.origin = [0.5, 0.0];
        slider_element.size = [0.5, 1.0];
        scene.insert_component(slider, slider_element).unwrap();
        scene
            .insert_component(slider, UiControl::slider(0.0, 0.0, 10.0, 1.0).unwrap())
            .unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([25.0; 2]));
        assert!(ui.pointer_press().unwrap());
        ui.pointer_release();
        let event = ui.take_control_event().unwrap();
        assert_eq!(event.owner, checkbox);
        assert_eq!(event.kind, UiControlKind::Checkbox);
        assert!(event.checked);
        assert_eq!(ui.control_value(checkbox), Some((1.0, true)));
        // The slider occupies the right half; 75 is the midpoint, 95 is 90%.
        ui.pointer_move(Some([75.0; 2]));
        assert!(ui.pointer_press().unwrap());
        let event = ui.take_control_event().unwrap();
        assert_eq!(event.owner, slider);
        assert_eq!(event.value, 5.0);
        ui.pointer_move(Some([95.0; 2]));
        ui.pointer_release();
        let event = ui.take_control_event().unwrap();
        assert_eq!(event.value, 9.0);
        assert_eq!(ui.control_value(slider), Some((9.0, false)));
        // A refresh keeps the runtime value even if the authoring descriptor is unchanged.
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(ui.control_value(slider), Some((9.0, false)));
        scene.set_active(slider, false).unwrap();
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([75.0; 2]));
        ui.pointer_press().unwrap();
        assert!(ui.take_control_event().is_none());
    }

    #[test]
    fn control_checkpoint_round_trips_values() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, element(Some("volume")))
            .unwrap();
        scene
            .insert_component(owner, UiControl::slider(0.0, 0.0, 10.0, 1.0).unwrap())
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([70.0; 2]));
        ui.pointer_press().unwrap();
        ui.pointer_release();
        let id = ObjectId("volume".into());
        let saved = ui
            .checkpoint(|node| (node == owner).then(|| id.clone()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        assert!(json.contains("\"control\""));
        let saved = SceneUiCheckpoint::from_json(&json, 65536).unwrap();
        let mut target = SceneGraph::new(1);
        let fresh = target.spawn(None, Transform::default()).unwrap();
        let restored = saved
            .prepare(&target, |key| (key == &id).then_some(fresh), 1, 65536)
            .unwrap();
        assert_eq!(restored.control_value(fresh), Some((7.0, false)));
    }

    #[test]
    fn invalid_refresh_preserves_last_good_and_action_changes_cancel_capture() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, element(Some("first")))
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        let previous = ui.snapshot().unwrap().clone();
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .size[0] = 0.0;
        assert!(ui.refresh(&scene, [100.0; 2]).is_err());
        assert_eq!(ui.snapshot(), Some(&previous));
        scene
            .insert_component(owner, element(Some("first")))
            .unwrap();
        ui.traverse(false);
        ui.key_press();
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .action = Some("second".into());
        ui.refresh(&scene, [200.0; 2]).unwrap();
        assert_eq!(ui.key_release(), None);
        assert_eq!(ui.focused_owner(), None);
        ui.traverse(false);
        ui.key_press();
        assert_eq!(ui.key_release().unwrap().action, "second");
        ui.key_press();
        ui.cancel();
        assert_eq!(ui.key_release(), None);
    }
}

#[path = "ui_runtime_checkpoint.rs"]
mod checkpoint;
pub use checkpoint::{SceneUiCheckpoint, SceneUiSnapshotCheckpoint};
