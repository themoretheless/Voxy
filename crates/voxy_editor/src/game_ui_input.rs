//! Native pointer adapter. Revalidate live ownership before both activation edges.
use crate::EditorError;
use voxy_gameplay::{FocusDirection, SceneUiRuntime, UiActionEvent};
use voxy_scene::SceneGraph;
use winit::{event::ElementState, keyboard::KeyCode};

const MAX_TEXT_PRESSED_KEYS: usize = 32;

#[derive(Debug)]
pub(super) struct GameUiInput {
    runtime: SceneUiRuntime,
    activation_keys: u8,
    /// Keys whose press edge was consumed by the focused text field. Only
    /// their releases are swallowed; releases of keys that fell through to
    /// gameplay or UI activation must still reach those routers.
    text_pressed_keys: Vec<KeyCode>,
    admitted: Option<voxy_gameplay::SceneUiSnapshot>,
    stick_nav: Option<FocusDirection>,
    stick_nav_repeat: u32,
    last_hover: std::time::Instant,
}
impl GameUiInput {
    pub(super) fn portable_checkpoint(
        &self,
        view: &voxy_scene::SceneCheckpointView<'_>,
    ) -> Result<(voxy_gameplay::SceneUiCheckpoint, u8), EditorError> {
        Ok((
            self.runtime.checkpoint(
                |node| view.reserved_identity(node).cloned(),
                voxy_player::desktop::save::LIMIT,
            )?,
            self.activation_keys,
        ))
    }

    pub(super) fn portable_start(scene: &SceneGraph) -> Result<Self, EditorError> {
        let mut input = Self::new();
        input.runtime.refresh(scene, [1280., 720.])?;
        Ok(input)
    }

    pub(super) fn restore_portable(
        scene: &voxy_scene::LoadedScene,
        checkpoint: &voxy_gameplay::SceneUiCheckpoint,
        activation_keys: u8,
    ) -> Result<Self, EditorError> {
        let runtime = checkpoint.prepare_historical(
            &scene.checkpoint_view(),
            128,
            voxy_player::desktop::save::LIMIT,
        )?;
        let mut admitted = runtime.snapshot().cloned();
        // Checkpoints store the blended button-transition colour in the
        // accepted descriptor (and the base image for sprite transitions).
        // Re-derive the authored layout for the admitted base so the first
        // presented extract can be admitted; `runtime_frame` merges runtime
        // colours and sprite images back from the runtime getters.
        if let Some(authored) = admitted.as_ref().and_then(|snapshot| {
            voxy_gameplay::extract_scene_ui(&scene.graph, snapshot.viewport, 128).ok()
        }) {
            admitted = Some(authored);
        }
        // Earlier VOXYSAV1 files omitted label alignment. Only recover the
        // cosmetic placement from the same restored owner. Keep the accepted
        // action, rectangle, clip, enabled state and focus untouched.
        if let Some(snapshot) = &mut admitted {
            for element in &mut snapshot.elements {
                if element.text_align == voxy_gameplay::UiTextAlign::Start
                    && element.text_valign == voxy_gameplay::UiTextVAlign::Top
                    && let Ok(Some(alignment)) = scene
                        .graph
                        .component::<voxy_gameplay::UiTextAlignment>(element.owner)
                {
                    element.text_align = alignment.align;
                    element.text_valign = alignment.vertical;
                }
            }
        }
        Ok(Self {
            runtime,
            activation_keys,
            // A key may be down across the save boundary. Carry its historical
            // target until admit_presented checks the first actual frame. Any
            // difference in the scene, layout or displayed UI still cancels it.
            admitted,
            ..Self::new()
        })
    }

    pub(super) fn new() -> Self {
        Self {
            runtime: SceneUiRuntime::new(128),
            activation_keys: 0,
            text_pressed_keys: Vec::new(),
            admitted: None,
            stick_nav: None,
            stick_nav_repeat: 0,
            last_hover: std::time::Instant::now(),
        }
    }
    pub(super) fn cancel(&mut self) {
        self.runtime.cancel();
        self.activation_keys = 0;
        self.text_pressed_keys.clear();
        self.admitted = None;
    }
    pub(super) fn admit_presented(
        &mut self,
        scene: &SceneGraph,
        viewport: [f32; 2],
        presented: Option<&voxy_gameplay::SceneUiSnapshot>,
    ) -> Result<bool, EditorError> {
        let current = match voxy_gameplay::extract_scene_ui(scene, viewport, 128) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.cancel();
                return Err(error.into());
            }
        };
        let admitted = presented == Some(&current);
        if !admitted || self.admitted.as_ref() != Some(&current) {
            self.cancel();
        }
        self.admitted = admitted.then_some(current);
        Ok(admitted)
    }
    /// Replay advances on simulation time. A skipped presentation or an extra
    /// loading frame cannot change focus, tooltips, or the saved viewport.
    pub(super) fn advance_replay(
        &mut self,
        scene: &mut SceneGraph,
        viewport: Option<[u32; 2]>,
        dt: f32,
    ) -> Result<(), EditorError> {
        let viewport = viewport
            .map(|size| size.map(|n| n as f32))
            .or_else(|| self.runtime.snapshot().map(|snapshot| snapshot.viewport))
            .unwrap_or([1280., 720.]);
        self.runtime.advance_scroll_inertia(scene, dt)?;
        self.runtime.refresh(scene, viewport)?;
        self.runtime.update_hover(scene, dt)?;
        Ok(())
    }

    pub(super) fn update_hover(
        &mut self,
        scene: &mut SceneGraph,
        viewport: [f32; 2],
    ) -> Result<(), EditorError> {
        let now = std::time::Instant::now();
        let dt = now.duration_since(self.last_hover).as_secs_f32().min(0.25);
        self.last_hover = now;
        // Advance opt-in scroll inertia before refresh so this frame's accepted
        // snapshot observes the updated offsets.
        self.runtime.advance_scroll_inertia(scene, dt)?;
        self.runtime.refresh(scene, viewport)?;
        self.runtime.update_hover(scene, dt)?;
        Ok(())
    }

    pub(super) fn move_pointer(&mut self, point: Option<[f32; 2]>) {
        self.runtime.pointer_move(point);
    }

    pub(super) fn interactive_at(&self, cursor: [f32; 2]) -> bool {
        self.runtime.interactive_at(cursor)
    }

    pub(super) fn editing_text(&self) -> bool {
        self.runtime.text_focus().is_some()
    }

    pub(super) fn tooltip(&self) -> Option<&voxy_gameplay::UiTooltipView> {
        self.runtime.tooltip()
    }

    pub(super) fn focus_owner(
        &mut self,
        scene: &SceneGraph,
        viewport: [f32; 2],
        owner: voxy_scene::NodeId,
    ) -> Result<bool, EditorError> {
        if let Err(error) = self.runtime.refresh(scene, viewport) {
            self.cancel();
            return Err(error.into());
        }
        Ok(self.runtime.focus_owner(owner))
    }

    pub(super) fn accessibility_runtime(&self) -> &SceneUiRuntime {
        &self.runtime
    }

    pub(super) fn set_accessible_selection(
        &mut self,
        owner: voxy_scene::NodeId,
        range: &voxy_player::desktop::accessibility::Selection,
    ) -> bool {
        range.apply(&mut self.runtime, owner)
    }

    pub(super) fn text_caret_state(
        &self,
        owner: voxy_scene::NodeId,
    ) -> Option<(usize, Option<(usize, usize)>)> {
        if self.runtime.text_focus() != Some(owner) {
            return None;
        }
        Some((
            self.runtime.text_input_display_cursor(owner)?,
            self.runtime.text_input_display_selection(owner),
        ))
    }

    fn matches_admitted_layout(&self, admitted: &voxy_gameplay::SceneUiSnapshot) -> bool {
        self.runtime.snapshot_matches_layout(admitted)
    }

    pub(super) fn text_overlay_snapshot(&self) -> Option<voxy_gameplay::SceneUiSnapshot> {
        let admitted = self.admitted.as_ref()?;
        if !self.matches_admitted_layout(admitted) {
            return None;
        }
        self.runtime.text_overlay_snapshot()
    }

    /// Keep the painter order of the whole admitted layout. Painting fresh text
    /// or controls above their old, translucent pixels would expose both values.
    /// Runtime `UiButtonTransition` colours are merged from `button_color` and
    /// `UiSpriteTransition` images from `sprite_transition_image` so
    /// hover/pressed/disabled states are drawn without a host-side draw path.
    pub(super) fn runtime_frame(
        &self,
        presented: &voxy_gameplay::SceneUiSnapshot,
    ) -> Option<voxy_gameplay::SceneUiSnapshot> {
        if !(self.runtime.has_button_transitions()
            || self.runtime.has_sprite_transitions()
            || presented
                .elements
                .iter()
                .any(|e| e.control.is_some() || e.text_input.is_some()))
            || self.admitted.as_ref() != Some(presented)
            || !self.matches_admitted_layout(presented)
        {
            return None;
        }
        let edits = self.text_overlay_snapshot();
        let mut snapshot = presented.clone();
        let mut changed = false;
        for element in &mut snapshot.elements {
            if let Some(color) = self.runtime.button_color(element.owner)
                && element.descriptor.color != color
            {
                element.descriptor.color = color;
                changed = true;
            }
            if let Some(image) = self.runtime.sprite_transition_image(element.owner)
                && element.image.as_ref() != Some(image)
            {
                element.image = Some(image.clone());
                changed = true;
            }
            if let Some(value) = self.runtime.control_value(element.owner)
                && element.control_state != Some(value)
            {
                element.control_state = Some(value);
                changed = true;
            }
            if element.text_input.is_some() {
                if let Some(updated) = edits.as_ref().and_then(|ui| {
                    ui.elements
                        .iter()
                        .find(|edited| edited.owner == element.owner)
                }) {
                    element.descriptor.text.clone_from(&updated.descriptor.text);
                    element.text_input_placeholder_active = updated.text_input_placeholder_active;
                    // Display text is masked for password fields; the raw
                    // runtime value still travels in `text_input.text`.
                    if let (Some(field), Some(source)) =
                        (&mut element.text_input, &updated.text_input)
                    {
                        field.text.clone_from(&source.text);
                    }
                    changed = true;
                }
                changed |= self.runtime.text_focus() == Some(element.owner);
            }
        }
        changed.then_some(snapshot)
    }

    pub(super) fn ensure_focus_visible(&mut self, scene: &mut SceneGraph) -> bool {
        self.runtime.ensure_focus_visible(scene).unwrap_or(false)
    }

    pub(super) fn focus_ring(
        &self,
        snapshot: &voxy_gameplay::SceneUiSnapshot,
    ) -> Option<super::ui_draw::FocusRing> {
        if self.admitted.as_ref() != Some(snapshot) {
            return None;
        }
        let owner = self.runtime.focused_owner()?;
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)?;
        if !element.enabled || (element.descriptor.action.is_none() && element.text_input.is_none())
        {
            return None;
        }
        Some(super::ui_draw::FocusRing {
            owner,
            viewport: snapshot.viewport,
            clip: element.clip?,
        })
    }
    pub(super) fn activate_control(
        &mut self,
        owner: voxy_scene::NodeId,
    ) -> Option<voxy_gameplay::UiControlEvent> {
        self.runtime.activate_control(owner)
    }

    pub(super) fn set_control_value(
        &mut self,
        owner: voxy_scene::NodeId,
        value: f32,
    ) -> Option<voxy_gameplay::UiControlEvent> {
        self.runtime.set_control_value(owner, value)
    }

    pub(super) fn scroll_into_view(
        &mut self,
        scene: &mut SceneGraph,
        owner: voxy_scene::NodeId,
    ) -> Result<bool, voxy_gameplay::GameplayError> {
        self.runtime.scroll_into_view(scene, owner)
    }

    pub(super) fn set_scroll_owner(
        &mut self,
        scene: &mut SceneGraph,
        owner: voxy_scene::NodeId,
        offset: [f32; 2],
    ) -> Result<bool, voxy_gameplay::GameplayError> {
        self.runtime.set_scroll_owner(scene, owner, offset)
    }

    pub(super) fn scroll_owner(
        &mut self,
        scene: &mut SceneGraph,
        owner: voxy_scene::NodeId,
        delta: [f32; 2],
    ) -> Result<bool, voxy_gameplay::GameplayError> {
        self.runtime.scroll_owner(scene, owner, delta)
    }

    pub(super) fn replace_text(
        &mut self,
        owner: voxy_scene::NodeId,
        text: &str,
        selection_only: bool,
    ) -> Result<Option<voxy_gameplay::UiTextEvent>, voxy_gameplay::GameplayError> {
        if selection_only {
            self.runtime.replace_selected_text(owner, text)
        } else {
            self.runtime.replace_text(owner, text)
        }
    }

    fn stick_navigation_direction(
        &mut self,
        input: &voxy_input::InputMap,
    ) -> Option<FocusDirection> {
        let Some(stick) = stick_focus_direction(input) else {
            self.stick_nav = None;
            return None;
        };
        if self.stick_nav == Some(stick) {
            if self.stick_nav_repeat == 0 {
                self.stick_nav_repeat = 6;
                Some(stick)
            } else {
                self.stick_nav_repeat -= 1;
                None
            }
        } else {
            self.stick_nav = Some(stick);
            self.stick_nav_repeat = 18;
            Some(stick)
        }
    }

    pub(super) fn poll_gamepad_ui(
        &mut self,
        input: &voxy_input::InputMap,
    ) -> Option<UiActionEvent> {
        if input
            .state("ui_toggle_nav")
            .is_some_and(|state| state.pressed)
        {
            self.runtime.toggle_keyboard_navigation();
        }
        if !self.runtime.keyboard_navigation_active() {
            return None;
        }
        let pad_direction = if input.state("ui_up").is_some_and(|state| state.pressed) {
            Some(voxy_gameplay::FocusDirection::Up)
        } else if input.state("ui_down").is_some_and(|state| state.pressed) {
            Some(voxy_gameplay::FocusDirection::Down)
        } else if input.state("ui_left").is_some_and(|state| state.pressed) {
            Some(voxy_gameplay::FocusDirection::Left)
        } else if input.state("ui_right").is_some_and(|state| state.pressed) {
            Some(voxy_gameplay::FocusDirection::Right)
        } else {
            None
        };
        let direction = pad_direction.or_else(|| self.stick_navigation_direction(input));
        if let Some(direction) = direction {
            if let Some(delta) = self.runtime.focused_slider_key_delta(direction) {
                if let Some(event) = self.runtime.adjust_focused_control(delta)
                    && let Some(action) = event.action
                {
                    return Some(UiActionEvent {
                        owner: event.owner,
                        action,
                    });
                }
            } else {
                let _ = self.runtime.focus_direction(direction);
            }
        }
        if input
            .state("ui_activate")
            .is_some_and(|state| state.pressed)
        {
            self.runtime.key_press();
            let mut event = self.runtime.key_release();
            if event.is_none()
                && let Some(control) = self.runtime.take_control_event()
                && let Some(action) = control.action
            {
                event = Some(UiActionEvent {
                    owner: control.owner,
                    action,
                });
            }
            return event;
        }
        None
    }

    pub(super) fn adjust_control(
        &mut self,
        owner: voxy_scene::NodeId,
        direction: f32,
    ) -> Option<voxy_gameplay::UiControlEvent> {
        self.runtime.adjust_control(owner, direction)
    }

    pub(super) fn click_dropdown(
        &mut self,
        scene: &mut SceneGraph,
        viewport: [f32; 2],
        cursor: [f32; 2],
    ) -> Result<Option<voxy_gameplay::UiControlEvent>, EditorError> {
        if !self.runtime.click_dropdown(scene, viewport, cursor)? {
            return Ok(None);
        }
        Ok(self.runtime.take_control_event())
    }

    pub(super) fn drag(
        &mut self,
        scene: &mut SceneGraph,
        viewport: [f32; 2],
        cursor: [f32; 2],
    ) -> Result<bool, EditorError> {
        self.runtime.refresh(scene, viewport)?;
        if self.runtime.scrollbar_dragging() {
            return Ok(self.runtime.drag_scrollbar(scene, cursor)?);
        }
        self.runtime.pointer_move(Some(cursor));
        Ok(self.runtime.drag_scroll(scene)?)
    }

    pub(super) fn pinch(
        &mut self,
        scene: &mut SceneGraph,
        viewport: [f32; 2],
        cursor: [f32; 2],
        ratio: f32,
    ) -> Result<bool, EditorError> {
        self.runtime.refresh(scene, viewport)?;
        Ok(self.runtime.pinch_at(scene, cursor, ratio)?)
    }

    pub(super) fn scrollbar_track_click(
        &mut self,
        scene: &mut SceneGraph,
        cursor: [f32; 2],
    ) -> Result<bool, EditorError> {
        Ok(self.runtime.scrollbar_track_click(scene, cursor)?)
    }

    pub(super) fn page_scroll(
        &mut self,
        scene: &mut SceneGraph,
        direction: i32,
    ) -> Result<bool, EditorError> {
        Ok(self.runtime.scroll_focused_page(scene, direction)?)
    }

    pub(super) fn focused_owner(&self) -> Option<voxy_scene::NodeId> {
        self.runtime.focused_owner()
    }

    pub(super) fn scroll_drag_active(&self) -> bool {
        self.runtime.scroll_drag_active()
    }

    pub(super) fn scroll(
        &mut self,
        scene: &mut SceneGraph,
        viewport: [f32; 2],
        cursor: [f32; 2],
        delta: [f32; 2],
    ) -> Result<bool, EditorError> {
        self.runtime.refresh(scene, viewport)?;
        Ok(self.runtime.scroll_at(scene, cursor, delta)?)
    }

    pub(super) fn key(
        &mut self,
        scene: &SceneGraph,
        viewport: [f32; 2],
        key: KeyCode,
        state: ElementState,
        repeat: bool,
        reverse: bool,
    ) -> Result<(bool, Option<UiActionEvent>), EditorError> {
        match voxy_player::desktop::ui_key(
            &mut self.runtime,
            &mut self.activation_keys,
            scene,
            viewport,
            voxy_player::desktop::KeyEdge {
                code: key,
                state,
                repeat,
                reverse,
            },
        ) {
            Ok(result) => Ok(result),
            Err(error) => {
                self.cancel();
                Err(error.into())
            }
        }
    }
    /// Routes printable/editing keys to a focused scene text field. Returns
    /// whether the event was consumed before gameplay input.
    #[cfg(test)]
    pub(super) fn text_key(
        &mut self,
        scene: &SceneGraph,
        viewport: [f32; 2],
        key: KeyCode,
        state: ElementState,
        text: Option<&str>,
    ) -> Result<bool, EditorError> {
        let mut clipboard = String::new();
        self.text_key_with_clipboard(
            scene,
            viewport,
            key,
            state,
            text,
            false,
            false,
            &mut clipboard,
        )
    }

    fn remember_text_key(&mut self, key: KeyCode) {
        if !self.text_pressed_keys.contains(&key)
            && self.text_pressed_keys.len() < MAX_TEXT_PRESSED_KEYS
        {
            self.text_pressed_keys.push(key);
        }
    }

    fn take_text_consumed_key(&mut self, key: KeyCode) -> bool {
        let Some(index) = self
            .text_pressed_keys
            .iter()
            .position(|candidate| *candidate == key)
        else {
            return false;
        };
        self.text_pressed_keys.remove(index);
        true
    }

    /// Pre-validate editable text against the focused field's descriptor before
    /// mutating it. A budget or constraint error is then reported explicitly
    /// instead of falling through to gameplay or being misreported as no focus.
    fn ensure_text_insertable(&self, scene: &SceneGraph, text: &str) -> Result<(), EditorError> {
        let Some(owner) = self.runtime.text_focus() else {
            return Ok(());
        };
        if self.runtime.text_input_read_only(owner) == Some(true) {
            // Read-only fields ignore typed, pasted and IME text. Skip the
            // budget/control checks so the no-op edit cannot surface an error.
            return Ok(());
        }
        let line_type = self
            .runtime
            .focused_text_input_line_type()
            .unwrap_or_default();
        if text
            .chars()
            .any(|character| !line_type.allows_text_char(character))
        {
            return Err("UI text input rejects control characters".into());
        }
        let Some(descriptor) = scene.component::<voxy_gameplay::UiTextInput>(owner)? else {
            return Ok(());
        };
        let current = self.runtime.text_value(owner).unwrap_or("");
        let cursor = self.runtime.text_cursor(owner).unwrap_or(current.len());
        let range = self
            .runtime
            .text_selection(owner)
            .unwrap_or((cursor, cursor));
        // Content types filter first and character_limit truncates the accepted
        // scalars before the byte budget is measured, so text that is mostly
        // rejected (e.g. "a1b2c3" into an integer field with a three-byte
        // limit) or truncated by the scalar limit is admitted when the
        // accepted subset fits. A rejected-only or zero-budget payload is a
        // silent no-op, never a budget error.
        let accepted = descriptor.accept_insert(current, range, text);
        if accepted.is_empty() {
            return Ok(());
        }
        let required = current
            .len()
            .saturating_sub(range.1.saturating_sub(range.0))
            .saturating_add(accepted.len());
        if required > descriptor.max_bytes {
            return Err(format!(
                "text input exceeds the focused UI field budget ({required} UTF-8 bytes needed, {} allowed)",
                descriptor.max_bytes
            )
            .into());
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "text routing keeps scene, pointer viewport, key state and clipboard explicit"
    )]
    pub(super) fn text_key_with_clipboard(
        &mut self,
        scene: &SceneGraph,
        viewport: [f32; 2],
        key: KeyCode,
        state: ElementState,
        text: Option<&str>,
        ctrl: bool,
        shift: bool,
        clipboard: &mut String,
    ) -> Result<bool, EditorError> {
        if let Err(error) = self.runtime.refresh(scene, viewport) {
            self.cancel();
            return Err(error.into());
        }
        if state != ElementState::Pressed {
            // Swallow only releases of presses the text field consumed. Keys
            // that fell through on press (e.g. KeyW or Space without event
            // text) must still release gameplay bindings and UI activation.
            return Ok(self.take_text_consumed_key(key));
        }
        if self.runtime.text_focus().is_none() {
            return Ok(false);
        }
        let consumed = self.text_key_pressed(scene, key, text, ctrl, shift, clipboard)?;
        if consumed {
            self.remember_text_key(key);
        }
        Ok(consumed)
    }

    fn text_key_pressed(
        &mut self,
        scene: &SceneGraph,
        key: KeyCode,
        text: Option<&str>,
        ctrl: bool,
        shift: bool,
        clipboard: &mut String,
    ) -> Result<bool, EditorError> {
        if ctrl && let Some(consumed) = self.text_key_ctrl(scene, key, shift, clipboard)? {
            return Ok(consumed);
        }
        match key {
            KeyCode::Escape => {
                self.runtime.focus_text(None);
                Ok(true)
            }
            KeyCode::Enter => {
                if self.runtime.focused_text_input_enter_inserts_newline() {
                    self.ensure_text_insertable(scene, "\n")?;
                    self.runtime.insert_text("\n")?;
                } else {
                    // Legacy single-line and multi_line_submit Enter: clear
                    // text focus (the existing submit/blur path).
                    self.runtime.focus_text(None);
                }
                Ok(true)
            }
            KeyCode::Backspace => {
                self.runtime.backspace_text();
                Ok(true)
            }
            KeyCode::Delete => {
                self.runtime.delete_text();
                Ok(true)
            }
            KeyCode::ArrowLeft => {
                self.runtime
                    .move_text_cursor(voxy_gameplay::TextCursorMove::Left, shift);
                Ok(true)
            }
            KeyCode::ArrowRight => {
                self.runtime
                    .move_text_cursor(voxy_gameplay::TextCursorMove::Right, shift);
                Ok(true)
            }
            KeyCode::Home => {
                self.runtime
                    .move_text_cursor(voxy_gameplay::TextCursorMove::Home, shift);
                Ok(true)
            }
            KeyCode::End => {
                self.runtime
                    .move_text_cursor(voxy_gameplay::TextCursorMove::End, shift);
                Ok(true)
            }
            _ => {
                let line_type = self
                    .runtime
                    .focused_text_input_line_type()
                    .unwrap_or_default();
                if let Some(text) = text
                    && !text.is_empty()
                    && text
                        .chars()
                        .all(|character| line_type.allows_text_char(character))
                {
                    self.ensure_text_insertable(scene, text)?;
                    self.runtime.insert_text(text)?;
                    return Ok(true);
                }
                Ok(false)
            }
        }
    }

    /// Control-modified editing and clipboard shortcuts for a focused text
    /// field. Returns `None` when the key is not a text shortcut.
    fn text_key_ctrl(
        &mut self,
        scene: &SceneGraph,
        key: KeyCode,
        shift: bool,
        clipboard: &mut String,
    ) -> Result<Option<bool>, EditorError> {
        match key {
            KeyCode::KeyA => {
                self.runtime.select_all_text();
            }
            KeyCode::KeyC => {
                if let Some(text) = self.runtime.copy_text() {
                    *clipboard = text;
                }
            }
            KeyCode::KeyX => {
                if let Ok(Some((text, _))) = self.runtime.cut_text() {
                    *clipboard = text;
                }
            }
            KeyCode::KeyV => {
                if !clipboard.is_empty() {
                    self.ensure_text_insertable(scene, clipboard)?;
                    self.runtime.paste_text(clipboard)?;
                }
            }
            KeyCode::KeyZ => {
                if shift {
                    self.runtime.redo_text();
                } else {
                    self.runtime.undo_text();
                }
            }
            KeyCode::KeyY => {
                self.runtime.redo_text();
            }
            KeyCode::ArrowLeft => {
                self.runtime.move_text_word(-1, shift);
            }
            KeyCode::ArrowRight => {
                self.runtime.move_text_word(1, shift);
            }
            KeyCode::Backspace => {
                self.runtime.backspace_word_text();
            }
            KeyCode::Delete => {
                self.runtime.delete_word_text();
            }
            _ => return Ok(None),
        }
        Ok(Some(true))
    }

    pub(super) fn ime(
        &mut self,
        scene: &SceneGraph,
        viewport: [f32; 2],
        text: &str,
    ) -> Result<bool, EditorError> {
        if let Err(error) = self.runtime.refresh(scene, viewport) {
            self.cancel();
            return Err(error.into());
        }
        if self.runtime.text_focus().is_none() {
            return Ok(false);
        }
        self.ensure_text_insertable(scene, text)?;
        self.runtime.insert_text(text)?;
        Ok(true)
    }

    pub(super) fn refresh(
        &mut self,
        scene: &SceneGraph,
        viewport: [f32; 2],
    ) -> Result<(), EditorError> {
        self.runtime.refresh(scene, viewport)?;
        Ok(())
    }

    /// Test-facing pointer helper; production Play routes through
    /// [`Self::pointer_with_caret`] so rendered caret metrics are published.
    #[cfg(test)]
    pub(super) fn pointer(
        &mut self,
        scene: &SceneGraph,
        viewport: [f32; 2],
        cursor: [f32; 2],
        pressed: bool,
    ) -> Result<Option<UiActionEvent>, EditorError> {
        self.pointer_with_caret(scene, viewport, cursor, pressed, None, false)
    }

    pub(super) fn pointer_with_caret(
        &mut self,
        scene: &SceneGraph,
        viewport: [f32; 2],
        cursor: [f32; 2],
        pressed: bool,
        caret: Option<(voxy_scene::NodeId, voxy_gameplay::TextCaretLayout)>,
        shift: bool,
    ) -> Result<Option<UiActionEvent>, EditorError> {
        if let Err(error) = self.runtime.refresh(scene, viewport) {
            // Retained visuals must never authorize stale input after failed admission.
            self.cancel();
            return Err(error.into());
        }
        if pressed && let Some((owner, layout)) = caret {
            self.runtime.set_text_caret_layout(owner, layout);
        }
        self.runtime.pointer_move(Some(cursor));
        if pressed {
            if self.runtime.begin_scrollbar_drag(scene, cursor) {
                return Ok(None);
            }
            self.runtime.pointer_press_with_shift(shift)?;
            Ok(None)
        } else {
            let (_, mut event) = self.runtime.pointer_release();
            if event.is_none()
                && let Some(control) = self.runtime.take_control_event()
                && let Some(action) = control.action
            {
                event = Some(voxy_gameplay::UiActionEvent {
                    owner: control.owner,
                    action,
                });
            }
            Ok(event)
        }
    }
}

fn stick_focus_direction(input: &voxy_input::InputMap) -> Option<FocusDirection> {
    let x = input.state("move_x").map_or(0.0, |state| state.value);
    let z = input.state("move_z").map_or(0.0, |state| state.value);
    if x.abs() < 0.5 && z.abs() < 0.5 {
        return None;
    }
    if x.abs() >= z.abs() {
        Some(if x > 0.0 {
            FocusDirection::Right
        } else {
            FocusDirection::Left
        })
    } else if z > 0.0 {
        Some(FocusDirection::Down)
    } else {
        Some(FocusDirection::Up)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::{UiElement, UiTextInput};
    use voxy_scene::{NodeId, Transform};
    fn button() -> UiElement {
        UiElement {
            origin: [0.0; 2],
            size: [1.0; 2],
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: Some("start".into()),
            text: None,
        }
    }
    fn focused_text_field(
        text: &str,
        max_bytes: usize,
    ) -> (SceneGraph, NodeId, GameUiInput, [f32; 2]) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: text.into(),
                    max_bytes,
                    ..Default::default()
                },
            )
            .unwrap();
        let viewport = [100.0; 2];
        let mut input = GameUiInput::new();
        input.pointer(&scene, viewport, [50.0; 2], true).unwrap();
        input.pointer(&scene, viewport, [50.0; 2], false).unwrap();
        (scene, owner, input, viewport)
    }
    fn placeholder_font() -> Option<voxy_text::TextFont> {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())?;
        voxy_text::TextFont::parse(
            &bytes,
            voxy_text::FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .ok()
    }
    #[test]
    fn editor_hover_resolves_tooltip_for_admitted_button() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiTooltip {
                    text: "Start game".into(),
                    font: "interface".into(),
                    delay: 0.0,
                },
            )
            .unwrap();
        let mut input = GameUiInput::new();
        let viewport = [100.0; 2];
        input.pointer(&scene, viewport, [0.5, 0.5], false).unwrap();
        input.update_hover(&mut scene, viewport).unwrap();
        assert_eq!(input.tooltip().unwrap().text, "Start game");
        input.move_pointer(None);
        input.update_hover(&mut scene, viewport).unwrap();
        assert!(input.tooltip().is_none());
        input.move_pointer(Some([35., 70.]));
        input.update_hover(&mut scene, viewport).unwrap();
        assert_eq!(input.tooltip().unwrap().text, "Start game");
        assert_eq!(input.focused_owner(), None);
    }

    fn transition_button() -> (UiElement, voxy_gameplay::UiButtonTransition) {
        let mut value = button();
        value.color = [0.1, 0.2, 0.3, 1.0];
        (
            value,
            voxy_gameplay::UiButtonTransition {
                normal_color: [0.1, 0.2, 0.3, 1.0],
                hover_color: [0.9, 0.1, 0.1, 1.0],
                pressed_color: [0.1, 0.9, 0.1, 1.0],
                disabled_color: [0.5, 0.5, 0.5, 0.5],
                fade_duration: 0.0,
            },
        )
    }

    fn sprite_transition_button() -> (UiElement, voxy_gameplay::UiSpriteTransition) {
        let mut value = button();
        value.color = [0.1, 0.2, 0.3, 1.0];
        (
            value,
            voxy_gameplay::UiSpriteTransition {
                normal: "normal".into(),
                hover: Some("hover".into()),
                pressed: None,
                disabled: None,
            },
        )
    }

    fn add_transition_sprites(scene: &mut SceneGraph) {
        for (name, uv_min, uv_max) in [
            ("normal", [0.0, 0.0], [0.5, 1.0]),
            ("hover", [0.5, 0.0], [1.0, 1.0]),
        ] {
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    voxy_gameplay::UiSpriteElement {
                        name: name.into(),
                        texture: "ui/atlas".into(),
                        uv_min,
                        uv_max,
                        borders: [0.0; 4],
                        source_size: None,
                        pixels_per_unit: None,
                    },
                )
                .unwrap();
        }
    }

    #[test]
    fn runtime_frame_merges_button_transition_colours_and_keeps_layout_admission() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let (value, style) = transition_button();
        scene.insert_component(owner, value).unwrap();
        scene.insert_component(owner, style).unwrap();
        let viewport = [100.0; 2];
        let presented = voxy_gameplay::extract_scene_ui(&scene, viewport, 128).unwrap();
        let mut input = GameUiInput::new();
        assert!(
            input
                .admit_presented(&scene, viewport, Some(&presented))
                .unwrap()
        );
        assert!(input.runtime_frame(&presented).is_none());

        input.move_pointer(Some([50.0; 2]));
        input.update_hover(&mut scene, viewport).unwrap();
        assert!(input.matches_admitted_layout(&presented));
        let frame = input
            .runtime_frame(&presented)
            .expect("hover overlay frame");
        assert_eq!(frame.elements[0].descriptor.color, [0.9, 0.1, 0.1, 1.0]);
        assert_eq!(frame.elements[0].rect, presented.elements[0].rect);
        assert_eq!(frame.elements[0].owner, owner);
        assert_eq!(
            presented.elements[0].descriptor.color,
            [0.1, 0.2, 0.3, 1.0],
            "authored presentation stays untouched"
        );
        // Admission compares fresh authored extracts and stays true while the
        // runtime hover colour is displayed.
        assert!(
            input
                .admit_presented(&scene, viewport, Some(&presented))
                .unwrap()
        );
        assert!(input.matches_admitted_layout(&presented));

        assert_eq!(
            input.pointer(&scene, viewport, [50.0; 2], true).unwrap(),
            None
        );
        let pressed = input
            .runtime_frame(&presented)
            .expect("pressed overlay frame");
        assert_eq!(pressed.elements[0].descriptor.color, [0.1, 0.9, 0.1, 1.0]);
        let event = input.pointer(&scene, viewport, [50.0; 2], false).unwrap();
        assert_eq!(event.unwrap().action, "start");
        assert_eq!(
            input.runtime_frame(&presented).unwrap().elements[0]
                .descriptor
                .color,
            [0.9, 0.1, 0.1, 1.0]
        );
        input.move_pointer(None);
        input.update_hover(&mut scene, viewport).unwrap();
        assert!(
            input.runtime_frame(&presented).is_none(),
            "normal colour equals the authored colour"
        );
    }

    #[test]
    fn runtime_frame_merges_sprite_transition_image_and_keeps_layout_admission() {
        let mut scene = SceneGraph::new(3);
        add_transition_sprites(&mut scene);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let (value, style) = sprite_transition_button();
        scene.insert_component(owner, value).unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiImage {
                    texture: "ui/authored".into(),
                    tint: [0.5; 4],
                    ..Default::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, style).unwrap();
        let viewport = [100.0; 2];
        let presented = voxy_gameplay::extract_scene_ui(&scene, viewport, 128).unwrap();
        let mut input = GameUiInput::new();
        assert!(
            input
                .admit_presented(&scene, viewport, Some(&presented))
                .unwrap()
        );
        assert!(input.runtime_frame(&presented).is_none());

        input.move_pointer(Some([50.0; 2]));
        input.update_hover(&mut scene, viewport).unwrap();
        assert!(input.matches_admitted_layout(&presented));
        let frame = input
            .runtime_frame(&presented)
            .expect("hover sprite overlay frame");
        let hover = frame.elements[0].image.as_ref().unwrap();
        assert_eq!(hover.uv_min, [0.5, 0.0]);
        assert_eq!(hover.uv_max, [1.0, 1.0]);
        assert_eq!(hover.tint, [0.5; 4]);
        assert_eq!(frame.elements[0].owner, owner);
        assert_eq!(
            presented.elements[0].image.as_ref().unwrap().uv_min,
            [0.0, 0.0],
            "authored presentation stays untouched"
        );
        // Admission compares fresh authored extracts and stays true while the
        // runtime sprite is displayed.
        assert!(
            input
                .admit_presented(&scene, viewport, Some(&presented))
                .unwrap()
        );
        assert!(input.matches_admitted_layout(&presented));

        assert_eq!(
            input.pointer(&scene, viewport, [50.0; 2], true).unwrap(),
            None
        );
        let pressed = input
            .runtime_frame(&presented)
            .expect("pressed sprite overlay frame");
        assert_eq!(
            pressed.elements[0].image.as_ref().unwrap().uv_min,
            [0.0, 0.0],
            "missing pressed sprite falls back to normal"
        );
        let event = input.pointer(&scene, viewport, [50.0; 2], false).unwrap();
        assert_eq!(event.unwrap().action, "start");
        assert_eq!(
            input.runtime_frame(&presented).unwrap().elements[0]
                .image
                .as_ref()
                .unwrap()
                .uv_min,
            [0.5, 0.0]
        );
        input.move_pointer(None);
        input.update_hover(&mut scene, viewport).unwrap();
        let normal = input
            .runtime_frame(&presented)
            .expect("normal sprite overlay frame");
        assert_eq!(
            normal.elements[0].image.as_ref().unwrap().uv_min,
            [0.0, 0.0]
        );
    }

    #[test]
    fn portable_restore_keeps_transition_hover_and_admits_the_authored_layout() {
        let mut loaded = voxy_scene::SceneDocument {
            version: voxy_scene::SceneDocument::CURRENT_VERSION,
            objects: Vec::new(),
        }
        .load(&voxy_scene::ComponentRegistry::default(), 1)
        .unwrap();
        let node = loaded.graph.spawn(None, Transform::default()).unwrap();
        loaded
            .identify(node, voxy_scene::ObjectId("play".into()))
            .unwrap();
        let (value, style) = transition_button();
        loaded.graph.insert_component(node, value).unwrap();
        loaded.graph.insert_component(node, style).unwrap();
        let size = [960.0, 540.0];
        let visible = voxy_gameplay::extract_scene_ui(&loaded.graph, size, 128).unwrap();
        let mut live = GameUiInput::portable_start(&loaded.graph).unwrap();
        assert!(
            live.admit_presented(&loaded.graph, size, Some(&visible))
                .unwrap()
        );
        live.move_pointer(Some([480.0, 270.0]));
        live.update_hover(&mut loaded.graph, size).unwrap();
        assert_eq!(
            live.runtime_frame(&visible).unwrap().elements[0]
                .descriptor
                .color,
            [0.9, 0.1, 0.1, 1.0]
        );

        let (ui, keys) = live.portable_checkpoint(&loaded.checkpoint_view()).unwrap();
        let mut restored = GameUiInput::restore_portable(&loaded, &ui, keys).unwrap();
        // The checkpoint descriptor carries the blended hover colour; the
        // authored extract is still admitted after restore.
        assert!(
            restored
                .admit_presented(&loaded.graph, size, Some(&visible))
                .unwrap()
        );
        let frame = restored
            .runtime_frame(&visible)
            .expect("restored hover overlay");
        assert_eq!(frame.elements[0].descriptor.color, [0.9, 0.1, 0.1, 1.0]);
        assert!(restored.matches_admitted_layout(&visible));
    }

    #[test]
    fn portable_restore_keeps_aspect_fitted_layout_admitted() {
        let mut loaded = voxy_scene::SceneDocument {
            version: voxy_scene::SceneDocument::CURRENT_VERSION,
            objects: Vec::new(),
        }
        .load(&voxy_scene::ComponentRegistry::default(), 1)
        .unwrap();
        let node = loaded.graph.spawn(None, Transform::default()).unwrap();
        loaded
            .identify(node, voxy_scene::ObjectId("fit".into()))
            .unwrap();
        loaded.graph.insert_component(node, button()).unwrap();
        loaded
            .graph
            .insert_component(
                node,
                voxy_gameplay::UiAspectRatioFitter {
                    aspect_ratio: 2.0,
                    mode: voxy_gameplay::UiAspectMode::FitInParent,
                },
            )
            .unwrap();
        let size = [960.0, 540.0];
        let visible = voxy_gameplay::extract_scene_ui(&loaded.graph, size, 128).unwrap();
        assert_eq!(visible.elements[0].rect, [0.0, 30.0, 960.0, 480.0]);
        let mut live = GameUiInput::portable_start(&loaded.graph).unwrap();
        assert!(
            live.admit_presented(&loaded.graph, size, Some(&visible))
                .unwrap()
        );
        live.update_hover(&mut loaded.graph, size).unwrap();
        let (ui, keys) = live.portable_checkpoint(&loaded.checkpoint_view()).unwrap();
        let mut restored = GameUiInput::restore_portable(&loaded, &ui, keys).unwrap();
        assert!(
            restored
                .admit_presented(&loaded.graph, size, Some(&visible))
                .unwrap()
        );
        assert!(restored.matches_admitted_layout(&visible));
        // The restored snapshot keeps the fitted geometry and descriptor.
        let snapshot = restored.runtime.snapshot().unwrap();
        assert_eq!(snapshot.elements[0].rect, [0.0, 30.0, 960.0, 480.0]);
        assert_eq!(
            snapshot.elements[0].aspect_ratio_fitter,
            Some(voxy_gameplay::UiAspectRatioFitter {
                aspect_ratio: 2.0,
                mode: voxy_gameplay::UiAspectMode::FitInParent,
            })
        );
    }

    #[test]
    fn portable_restore_keeps_sprite_transition_hover_and_admits_the_authored_layout() {
        let mut loaded = voxy_scene::SceneDocument {
            version: voxy_scene::SceneDocument::CURRENT_VERSION,
            objects: Vec::new(),
        }
        .load(&voxy_scene::ComponentRegistry::default(), 8)
        .unwrap();
        add_transition_sprites(&mut loaded.graph);
        let node = loaded.graph.spawn(None, Transform::default()).unwrap();
        loaded
            .identify(node, voxy_scene::ObjectId("play".into()))
            .unwrap();
        let (value, style) = sprite_transition_button();
        loaded.graph.insert_component(node, value).unwrap();
        loaded
            .graph
            .insert_component(
                node,
                voxy_gameplay::UiImage {
                    texture: "ui/authored".into(),
                    tint: [0.5; 4],
                    ..Default::default()
                },
            )
            .unwrap();
        loaded.graph.insert_component(node, style).unwrap();
        let size = [100.0, 100.0];
        let visible = voxy_gameplay::extract_scene_ui(&loaded.graph, size, 128).unwrap();
        let mut live = GameUiInput::portable_start(&loaded.graph).unwrap();
        assert!(
            live.admit_presented(&loaded.graph, size, Some(&visible))
                .unwrap()
        );
        live.move_pointer(Some([50.0, 50.0]));
        live.update_hover(&mut loaded.graph, size).unwrap();
        assert_eq!(
            live.runtime_frame(&visible).unwrap().elements[0]
                .image
                .as_ref()
                .unwrap()
                .uv_min,
            [0.5, 0.0]
        );

        let (ui, keys) = live.portable_checkpoint(&loaded.checkpoint_view()).unwrap();
        let mut restored = GameUiInput::restore_portable(&loaded, &ui, keys).unwrap();
        // Sprite state is re-derived from the restored routers; the authored
        // extract is still admitted after restore.
        assert!(
            restored
                .admit_presented(&loaded.graph, size, Some(&visible))
                .unwrap()
        );
        let frame = restored
            .runtime_frame(&visible)
            .expect("restored hover sprite overlay");
        let image = frame.elements[0].image.as_ref().unwrap();
        assert_eq!(image.uv_min, [0.5, 0.0]);
        assert_eq!(image.uv_max, [1.0, 1.0]);
        assert_eq!(image.tint, [0.5; 4]);
        assert!(restored.matches_admitted_layout(&visible));
    }

    #[test]
    fn focus_visual_uses_admitted_visible_owner_and_clears_on_cancel_or_publication_change() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 128).unwrap();
        let mut input = GameUiInput::new();
        assert!(input.focus_ring(&snapshot).is_none());
        assert!(
            input
                .admit_presented(&scene, [100.0; 2], Some(&snapshot))
                .unwrap()
        );
        input
            .key(
                &scene,
                [100.0; 2],
                KeyCode::Tab,
                ElementState::Pressed,
                false,
                false,
            )
            .unwrap();
        let ring = input.focus_ring(&snapshot).unwrap();
        assert_eq!(ring.owner, owner);
        assert_eq!(ring.clip, [0.0, 0.0, 100.0, 100.0]);
        input.cancel();
        assert!(input.focus_ring(&snapshot).is_none());
        input
            .admit_presented(&scene, [100.0; 2], Some(&snapshot))
            .unwrap();
        input
            .key(
                &scene,
                [100.0; 2],
                KeyCode::Tab,
                ElementState::Pressed,
                false,
                false,
            )
            .unwrap();
        scene.remove_component::<UiElement>(owner).unwrap();
        let changed = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 128).unwrap();
        assert!(input.focus_ring(&changed).is_none());
        input
            .admit_presented(&scene, [100.0; 2], Some(&snapshot))
            .unwrap();
        assert!(input.focus_ring(&snapshot).is_none());
    }

    #[test]
    fn input_waits_for_visible_snapshot_and_cancels_capture_across_publications() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
        let old = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 128).unwrap();
        let mut input = GameUiInput::new();
        assert!(!input.admit_presented(&scene, [100.0; 2], None).unwrap());
        assert!(
            input
                .admit_presented(&scene, [100.0; 2], Some(&old))
                .unwrap()
        );
        input.pointer(&scene, [100.0; 2], [50.0; 2], true).unwrap();
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .origin[0] = 0.1;
        assert!(
            !input
                .admit_presented(&scene, [100.0; 2], Some(&old))
                .unwrap()
        );
        let new = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 128).unwrap();
        assert!(
            input
                .admit_presented(&scene, [100.0; 2], Some(&new))
                .unwrap()
        );
        assert_eq!(
            input.pointer(&scene, [100.0; 2], [50.0; 2], false).unwrap(),
            None
        );
        input.pointer(&scene, [100.0; 2], [50.0; 2], true).unwrap();
        // No intervening input event observes this publication change.
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .origin[0] = 0.2;
        let newest = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 128).unwrap();
        assert!(
            input
                .admit_presented(&scene, [100.0; 2], Some(&newest))
                .unwrap()
        );
        assert_eq!(
            input.pointer(&scene, [100.0; 2], [50.0; 2], false).unwrap(),
            None
        );
        input.pointer(&scene, [100.0; 2], [50.0; 2], true).unwrap();
        assert!(
            input
                .admit_presented(&scene, [100.0; 2], Some(&newest))
                .unwrap()
        );
        assert_eq!(
            input
                .pointer(&scene, [100.0; 2], [50.0; 2], false)
                .unwrap()
                .unwrap()
                .owner,
            owner
        );
        assert!(
            !input
                .admit_presented(&scene, [200.0; 2], Some(&newest))
                .unwrap()
        );
        scene.remove_component::<UiElement>(owner).unwrap();
        assert!(
            !input
                .admit_presented(&scene, [100.0; 2], Some(&newest))
                .unwrap()
        );
    }

    #[test]
    fn portable_enter_release_requires_the_same_presented_target() {
        let mut loaded = voxy_scene::SceneDocument {
            version: voxy_scene::SceneDocument::CURRENT_VERSION,
            objects: Vec::new(),
        }
        .load(&voxy_scene::ComponentRegistry::default(), 1)
        .unwrap();
        let node = loaded.graph.spawn(None, Transform::default()).unwrap();
        loaded
            .identify(node, voxy_scene::ObjectId("detail".into()))
            .unwrap();
        loaded.graph.insert_component(node, button()).unwrap();
        let scene = &loaded.graph;
        let size = [960., 540.];
        let visible = voxy_gameplay::extract_scene_ui(scene, size, 128).unwrap();
        let mut live = GameUiInput::portable_start(scene).unwrap();
        assert!(live.admit_presented(scene, size, Some(&visible)).unwrap());
        for code in [KeyCode::Tab, KeyCode::Enter] {
            live.key(scene, size, code, ElementState::Pressed, false, false)
                .unwrap();
        }
        let (ui, keys) = live.portable_checkpoint(&loaded.checkpoint_view()).unwrap();
        assert_ne!(keys, 0);
        for (viewport, activate) in [(size, true), ([640., 480.], false)] {
            let mut restored = GameUiInput::restore_portable(&loaded, &ui, keys).unwrap();
            let first = voxy_gameplay::extract_scene_ui(scene, viewport, 128).unwrap();
            assert!(
                restored
                    .admit_presented(scene, viewport, Some(&first))
                    .unwrap()
            );
            let mut release = || {
                restored
                    .key(
                        scene,
                        viewport,
                        KeyCode::Enter,
                        ElementState::Released,
                        false,
                        false,
                    )
                    .unwrap()
                    .1
            };
            assert_eq!(release().map(|e| e.owner), activate.then_some(node));
            assert!(release().is_none());
        }
        let mut hidden = GameUiInput::restore_portable(&loaded, &ui, keys).unwrap();
        assert!(!hidden.admit_presented(scene, size, None).unwrap());
        assert_eq!(hidden.activation_keys, 0);
    }

    #[test]
    fn keyboard_combines_activation_edges_and_revalidates_live_targets() {
        let mut scene = SceneGraph::new(2);
        let first = scene.spawn(None, Transform::default()).unwrap();
        let second = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(first, button()).unwrap();
        scene.insert_component(second, button()).unwrap();
        let mut input = GameUiInput::new();
        let mut key = |scene: &SceneGraph, code, pressed, repeat, reverse| {
            input
                .key(
                    scene,
                    [100.0; 2],
                    code,
                    if pressed {
                        ElementState::Pressed
                    } else {
                        ElementState::Released
                    },
                    repeat,
                    reverse,
                )
                .unwrap()
        };
        assert!(!key(&scene, KeyCode::Space, true, false, false).0);
        assert!(key(&scene, KeyCode::Tab, true, false, false).0);
        key(&scene, KeyCode::Tab, true, true, false);
        key(&scene, KeyCode::Enter, true, false, false);
        key(&scene, KeyCode::Space, true, false, false);
        key(&scene, KeyCode::Enter, true, true, false);
        assert_eq!(key(&scene, KeyCode::Enter, false, false, false).1, None);
        assert_eq!(
            key(&scene, KeyCode::Space, false, false, false)
                .1
                .unwrap()
                .owner,
            first
        );
        assert_eq!(key(&scene, KeyCode::Space, false, false, false).1, None);
        key(&scene, KeyCode::Tab, true, false, false);
        key(&scene, KeyCode::Tab, true, false, true);
        key(&scene, KeyCode::Tab, true, false, false);
        key(&scene, KeyCode::Enter, true, false, false);
        assert_eq!(
            key(&scene, KeyCode::Enter, false, false, false)
                .1
                .unwrap()
                .owner,
            second
        );
        key(&scene, KeyCode::Enter, true, false, false);
        key(&scene, KeyCode::Tab, true, false, false);
        assert_eq!(key(&scene, KeyCode::Enter, false, false, false).1, None);
        key(&scene, KeyCode::Tab, true, false, true);
        key(&scene, KeyCode::Enter, true, false, false);
        scene.remove_component::<UiElement>(second).unwrap();
        assert_eq!(key(&scene, KeyCode::Enter, false, false, false).1, None);
        key(&scene, KeyCode::Tab, true, false, false);
        key(&scene, KeyCode::Enter, true, false, false);
        input.cancel();
        assert_eq!(
            input
                .key(
                    &scene,
                    [100.0; 2],
                    KeyCode::Enter,
                    ElementState::Released,
                    false,
                    false
                )
                .unwrap()
                .1,
            None
        );
    }

    #[test]
    fn text_input_consumes_keys_only_after_pointer_focus() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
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
        let mut input = GameUiInput::new();
        assert!(
            !input
                .text_key(
                    &scene,
                    [100.0; 2],
                    KeyCode::KeyA,
                    ElementState::Pressed,
                    Some("a"),
                )
                .unwrap()
        );
        input.pointer(&scene, [100.0; 2], [50.0; 2], true).unwrap();
        assert!(
            input
                .text_key(
                    &scene,
                    [100.0; 2],
                    KeyCode::KeyC,
                    ElementState::Pressed,
                    Some("c"),
                )
                .unwrap()
        );
        input
            .text_key(
                &scene,
                [100.0; 2],
                KeyCode::Backspace,
                ElementState::Pressed,
                None,
            )
            .unwrap();
        assert!(input.ime(&scene, [100.0; 2], "z").unwrap());
        assert!(
            input
                .text_key(
                    &scene,
                    [100.0; 2],
                    KeyCode::Escape,
                    ElementState::Pressed,
                    None,
                )
                .unwrap()
        );
        assert!(
            !input
                .text_key(
                    &scene,
                    [100.0; 2],
                    KeyCode::KeyQ,
                    ElementState::Pressed,
                    Some("q"),
                )
                .unwrap()
        );
    }

    #[test]
    fn pointer_away_and_focus_loss_stop_text_editing_focus() {
        fn element_at(origin: [f32; 2], size: [f32; 2], action: Option<&str>) -> UiElement {
            UiElement {
                origin,
                size,
                color: [1.0; 4],
                layer: 0,
                enabled: true,
                action: action.map(str::to_owned),
                text: None,
            }
        }
        let mut scene = SceneGraph::new(2);
        let field = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(field, element_at([0.0, 0.0], [0.4, 0.4], None))
            .unwrap();
        scene
            .insert_component(
                field,
                UiTextInput {
                    text: "ab".into(),
                    max_bytes: 8,
                    ..Default::default()
                },
            )
            .unwrap();
        let other = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(other, element_at([0.5, 0.0], [0.4, 0.4], Some("start")))
            .unwrap();
        let viewport = [100.0; 2];
        let mut input = GameUiInput::new();
        let click = |input: &mut GameUiInput, point: [f32; 2]| {
            input.pointer(&scene, viewport, point, true).unwrap();
            input.pointer(&scene, viewport, point, false).unwrap();
        };
        click(&mut input, [10.0, 10.0]);
        assert!(input.ime(&scene, viewport, "c").unwrap());
        // Pointer focus on another control replaces text editing focus.
        click(&mut input, [70.0, 10.0]);
        assert!(!input.ime(&scene, viewport, "q").unwrap());
        assert!(
            !input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyQ,
                    ElementState::Pressed,
                    Some("q"),
                )
                .unwrap()
        );
        // Pressing empty space also stops text input.
        click(&mut input, [10.0, 10.0]);
        assert!(input.ime(&scene, viewport, "c").unwrap());
        click(&mut input, [95.0, 95.0]);
        assert!(!input.ime(&scene, viewport, "q").unwrap());
        // Focus loss cancels text editing, matching pointer capture cancellation.
        click(&mut input, [10.0, 10.0]);
        assert!(input.ime(&scene, viewport, "c").unwrap());
        input.cancel();
        assert!(!input.ime(&scene, viewport, "q").unwrap());
        assert!(
            !input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyQ,
                    ElementState::Pressed,
                    Some("q"),
                )
                .unwrap()
        );
    }

    #[test]
    fn text_focus_swallows_only_consumed_releases() {
        let (scene, owner, mut input, viewport) = focused_text_field("ab", 8);
        // A key that fell through on press must not have its release swallowed.
        assert!(
            !input
                .text_key(&scene, viewport, KeyCode::KeyW, ElementState::Pressed, None)
                .unwrap()
        );
        assert!(
            !input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyW,
                    ElementState::Released,
                    None
                )
                .unwrap()
        );
        // Text-editing keys consume both edges; the release is remembered once.
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyA,
                    ElementState::Pressed,
                    Some("a"),
                )
                .unwrap()
        );
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyA,
                    ElementState::Released,
                    Some("a"),
                )
                .unwrap()
        );
        assert!(
            !input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyA,
                    ElementState::Released,
                    None
                )
                .unwrap()
        );
        assert_eq!(input.runtime.text_value(owner), Some("aba"));
    }

    #[test]
    fn text_focus_tracked_releases_survive_escape() {
        let (scene, _owner, mut input, viewport) = focused_text_field("ab", 8);
        // Escape clears text focus; its release is consumed, as is the release
        // of a key whose press the text field consumed before Escape.
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyC,
                    ElementState::Pressed,
                    Some("c"),
                )
                .unwrap()
        );
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::Escape,
                    ElementState::Pressed,
                    None
                )
                .unwrap()
        );
        assert!(input.runtime.text_focus().is_none());
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::Escape,
                    ElementState::Released,
                    None,
                )
                .unwrap()
        );
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyC,
                    ElementState::Released,
                    None
                )
                .unwrap()
        );
        // Typing outside text focus was never consumed, so neither edge is.
        assert!(
            !input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyD,
                    ElementState::Pressed,
                    Some("d"),
                )
                .unwrap()
        );
        assert!(
            !input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyD,
                    ElementState::Released,
                    Some("d"),
                )
                .unwrap()
        );
    }

    #[test]
    fn text_focus_cancel_clears_tracked_presses() {
        let (scene, _owner, mut input, viewport) = focused_text_field("ab", 8);
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyD,
                    ElementState::Pressed,
                    Some("d"),
                )
                .unwrap()
        );
        input.cancel();
        assert!(
            !input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyD,
                    ElementState::Released,
                    None,
                )
                .unwrap()
        );
        assert!(
            !input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyD,
                    ElementState::Pressed,
                    Some("d"),
                )
                .unwrap()
        );
    }

    #[test]
    fn text_focus_space_release_clears_activation_without_leaking() {
        let (scene, owner, mut input, viewport) = focused_text_field("ab", 8);
        // Space without typed text falls through to the UI activation router.
        assert!(
            !input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::Space,
                    ElementState::Pressed,
                    None
                )
                .unwrap()
        );
        let (consumed, event) = input
            .key(
                &scene,
                viewport,
                KeyCode::Space,
                ElementState::Pressed,
                false,
                false,
            )
            .unwrap();
        assert!(consumed && event.is_none());
        assert_eq!(input.activation_keys, 2);
        assert!(
            !input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::Space,
                    ElementState::Released,
                    None
                )
                .unwrap()
        );
        let (consumed, event) = input
            .key(
                &scene,
                viewport,
                KeyCode::Space,
                ElementState::Released,
                false,
                false,
            )
            .unwrap();
        assert!(consumed);
        let event = event.expect("Space release must activate the focused action");
        assert_eq!(event.owner, owner);
        assert_eq!(event.action, "start");
        assert_eq!(
            input.activation_keys, 0,
            "Space activation must be released"
        );
        // Space with native text inserts a space and consumes both edges; the
        // activation router sees neither.
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::Space,
                    ElementState::Pressed,
                    Some(" "),
                )
                .unwrap()
        );
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::Space,
                    ElementState::Released,
                    Some(" "),
                )
                .unwrap()
        );
        assert_eq!(input.activation_keys, 0);
        assert_eq!(input.runtime.text_value(owner), Some("ab "));
    }

    #[test]
    fn text_budget_is_prevalidated_for_ime_and_key_text() {
        let (scene, owner, mut input, viewport) = focused_text_field("ab", 4);
        // IME: explicit budget error, field unchanged.
        let error = input.ime(&scene, viewport, "cde").unwrap_err().to_string();
        assert!(error.contains("budget") && error.contains('4'), "{error}");
        let error = input.ime(&scene, viewport, "c\n").unwrap_err().to_string();
        assert!(error.contains("control"), "{error}");
        assert_eq!(input.runtime.text_value(owner), Some("ab"));
        // Key+text: explicit budget error before insertion; press is not tracked.
        let error = input
            .text_key(
                &scene,
                viewport,
                KeyCode::KeyA,
                ElementState::Pressed,
                Some("cde"),
            )
            .unwrap_err()
            .to_string();
        assert!(error.contains("budget"), "{error}");
        assert_eq!(input.runtime.text_value(owner), Some("ab"));
        assert!(
            !input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyA,
                    ElementState::Released,
                    None
                )
                .unwrap(),
            "a rejected press must not make its release consumed"
        );
        // Insertions that fit still work; selection replacement counts.
        assert!(input.ime(&scene, viewport, "cd").unwrap());
        assert_eq!(input.runtime.text_value(owner), Some("abcd"));
        let error = input.ime(&scene, viewport, "e").unwrap_err().to_string();
        assert!(error.contains("budget"), "{error}");
        assert_eq!(input.runtime.text_value(owner), Some("abcd"));
        input.runtime.select_all_text();
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyA,
                    ElementState::Pressed,
                    Some("wxyz"),
                )
                .unwrap()
        );
        assert_eq!(input.runtime.text_value(owner), Some("wxyz"));
        let error = input
            .text_key(
                &scene,
                viewport,
                KeyCode::KeyB,
                ElementState::Pressed,
                Some("!"),
            )
            .unwrap_err()
            .to_string();
        assert!(error.contains("budget"), "{error}");
        assert_eq!(input.runtime.text_value(owner), Some("wxyz"));
        // No focus: IME returns Ok(false), not an error or a budget message.
        input.cancel();
        assert!(!input.ime(&scene, viewport, "x").unwrap());
    }

    #[test]
    fn tab_focus_reaches_text_inputs_through_the_keyboard_router() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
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
        let mut input = GameUiInput::new();
        input
            .key(
                &scene,
                [100.0; 2],
                KeyCode::Tab,
                ElementState::Pressed,
                false,
                false,
            )
            .unwrap();
        assert!(
            input
                .text_key(
                    &scene,
                    [100.0; 2],
                    KeyCode::KeyC,
                    ElementState::Pressed,
                    Some("c"),
                )
                .unwrap()
        );
    }

    #[test]
    fn edited_controls_keep_the_presented_painter_order_and_require_admission() {
        use voxy_gameplay::UiControl;
        let mut scene = SceneGraph::new(3);
        let checkbox = scene.spawn(None, Transform::default()).unwrap();
        let slider = scene.spawn(None, Transform::default()).unwrap();
        let foreground = scene.spawn(None, Transform::default()).unwrap();
        for (layer, owner) in [(0, checkbox), (1, slider), (2, foreground)] {
            let mut element = button();
            element.layer = layer;
            element.color[3] = 0.4;
            scene.insert_component(owner, element).unwrap();
        }
        let checkbox_control: UiControl = serde_json::from_str(r#"{"kind":"checkbox"}"#).unwrap();
        let slider_control: UiControl =
            serde_json::from_str(r#"{"kind":"slider","max":10,"step":1}"#).unwrap();
        scene.insert_component(checkbox, checkbox_control).unwrap();
        scene.insert_component(slider, slider_control).unwrap();
        let viewport = [400., 300.];
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, viewport, 128).unwrap();
        let mut input = GameUiInput::new();
        input.update_hover(&mut scene, viewport).unwrap();
        assert!(
            input
                .admit_presented(&scene, viewport, Some(&snapshot))
                .unwrap()
        );
        assert!(input.runtime_frame(&snapshot).is_none());
        input.activate_control(checkbox).unwrap();
        input.set_control_value(slider, 7.).unwrap();
        input.update_hover(&mut scene, viewport).unwrap();
        let frame = input.runtime_frame(&snapshot).unwrap();
        assert_eq!(frame.elements[0].control_state, Some((1., true)));
        assert_eq!(frame.elements[1].control_state, Some((7., false)));
        assert_eq!(frame.elements[2], snapshot.elements[2]);
        assert_ne!(frame, snapshot);
        let mut moved = snapshot.clone();
        moved.elements[0].rect[0] += 1.;
        assert!(input.runtime_frame(&moved).is_none());
        input.cancel();
        assert!(input.runtime_frame(&snapshot).is_none());
    }

    #[test]
    fn admitted_unedited_ui_needs_no_runtime_text() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
        let viewport = [960., 540.];
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, viewport, 128).unwrap();
        let mut input = GameUiInput::new();
        assert!(
            input
                .admit_presented(&scene, viewport, Some(&snapshot))
                .unwrap()
        );
        input.update_hover(&mut scene, viewport).unwrap();
        assert_eq!(input.runtime.snapshot(), Some(&snapshot));
        assert!(input.text_overlay_snapshot().is_none());
    }

    #[test]
    fn runtime_text_overlay_requires_admission_and_tracks_edits() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut element = button();
        element.text = Some(voxy_gameplay::UiText {
            font: "interface".into(),
            content: "authored".into(),
            size: 20.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, element).unwrap();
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
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 128).unwrap();
        let mut input = GameUiInput::new();
        assert!(input.text_overlay_snapshot().is_none());
        input
            .admit_presented(&scene, [100.0; 2], Some(&snapshot))
            .unwrap();
        // Click right padding so the caret starts after "authored".
        input
            .pointer(&scene, [100.0; 2], [95.0, 50.0], true)
            .unwrap();
        assert!(
            input
                .text_key(
                    &scene,
                    [100.0; 2],
                    KeyCode::KeyA,
                    ElementState::Pressed,
                    Some("!"),
                )
                .unwrap()
        );
        let overlay = input.text_overlay_snapshot().expect("overlay");
        assert_eq!(
            overlay.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "authored!"
        );
    }

    #[test]
    fn live_pointer_release_revalidates_removal_disable_and_failed_layout() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
        let mut input = GameUiInput::new();
        let mut edge =
            |scene: &SceneGraph, pressed| input.pointer(scene, [100.0; 2], [50.0; 2], pressed);
        assert_eq!(edge(&scene, true).unwrap(), None);
        assert_eq!(edge(&scene, false).unwrap().unwrap().owner, owner);
        edge(&scene, true).unwrap();
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .enabled = false;
        assert_eq!(edge(&scene, false).unwrap(), None);
        scene.insert_component(owner, button()).unwrap();
        edge(&scene, true).unwrap();
        scene.remove_component::<UiElement>(owner).unwrap();
        assert_eq!(edge(&scene, false).unwrap(), None);
        scene.insert_component(owner, button()).unwrap();
        edge(&scene, true).unwrap();
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .size[0] = 0.0;
        assert!(edge(&scene, false).is_err());
        scene.insert_component(owner, button()).unwrap();
        assert_eq!(edge(&scene, false).unwrap(), None);
        edge(&scene, true).unwrap();
        input.cancel();
        assert_eq!(
            input.pointer(&scene, [100.0; 2], [50.0; 2], false).unwrap(),
            None
        );
    }
    #[test]
    fn editor_stick_direction_uses_dominant_axis_and_deadzone() {
        let mut input = voxy_gameplay::player_input_with_gamepad().unwrap();
        input.event(voxy_gameplay::GAMEPAD_Z, -0.9).unwrap();
        assert_eq!(stick_focus_direction(&input), Some(FocusDirection::Up));
        input.event(voxy_gameplay::GAMEPAD_Z, 0.0).unwrap();
        input.event(voxy_gameplay::GAMEPAD_X, -0.8).unwrap();
        assert_eq!(stick_focus_direction(&input), Some(FocusDirection::Left));
    }

    #[test]
    fn text_key_routes_ctrl_clipboard_actions() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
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
        let mut input = GameUiInput::new();
        input.pointer(&scene, [100.0; 2], [50.0; 2], true).unwrap();
        let mut clipboard = String::new();
        input
            .text_key_with_clipboard(
                &scene,
                [100.0; 2],
                KeyCode::KeyA,
                ElementState::Pressed,
                None,
                true,
                false,
                &mut clipboard,
            )
            .unwrap();
        assert!(
            input
                .text_key_with_clipboard(
                    &scene,
                    [100.0; 2],
                    KeyCode::KeyC,
                    ElementState::Pressed,
                    None,
                    true,
                    false,
                    &mut clipboard,
                )
                .unwrap()
        );
        assert_eq!(clipboard, "ab");
        input
            .text_key_with_clipboard(
                &scene,
                [100.0; 2],
                KeyCode::KeyX,
                ElementState::Pressed,
                None,
                true,
                false,
                &mut clipboard,
            )
            .unwrap();
        assert_eq!(clipboard, "ab");
        assert_eq!(input.runtime.text_value(owner), Some(""));
        input
            .text_key_with_clipboard(
                &scene,
                [100.0; 2],
                KeyCode::KeyV,
                ElementState::Pressed,
                None,
                true,
                false,
                &mut clipboard,
            )
            .unwrap();
        assert_eq!(input.runtime.text_value(owner), Some("ab"));
    }

    #[test]
    fn shift_arrow_extends_text_selection_for_copy() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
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
        let mut input = GameUiInput::new();
        input.pointer(&scene, [100.0; 2], [50.0; 2], true).unwrap();
        let mut clipboard = String::new();
        input
            .text_key_with_clipboard(
                &scene,
                [100.0; 2],
                KeyCode::Home,
                ElementState::Pressed,
                None,
                false,
                false,
                &mut clipboard,
            )
            .unwrap();
        input
            .text_key_with_clipboard(
                &scene,
                [100.0; 2],
                KeyCode::ArrowRight,
                ElementState::Pressed,
                None,
                false,
                true,
                &mut clipboard,
            )
            .unwrap();
        input
            .text_key_with_clipboard(
                &scene,
                [100.0; 2],
                KeyCode::KeyC,
                ElementState::Pressed,
                None,
                true,
                false,
                &mut clipboard,
            )
            .unwrap();
        assert_eq!(clipboard, "a");
    }

    #[test]
    fn shift_pointer_click_extends_selection_and_plain_click_collapses() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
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
        let mut input = GameUiInput::new();
        // Click byte 1 (fallback boundary at 8.8 px) and release.
        input
            .pointer_with_caret(&scene, [100.0; 2], [9.0, 50.0], true, None, false)
            .unwrap();
        input
            .pointer_with_caret(&scene, [100.0; 2], [9.0, 50.0], false, None, false)
            .unwrap();
        assert_eq!(input.runtime.text_cursor(owner), Some(1));
        assert_eq!(input.runtime.text_selection(owner), None);
        // Shift+click at the right padding extends from anchor 1 to byte 2.
        input
            .pointer_with_caret(&scene, [100.0; 2], [50.0, 50.0], true, None, true)
            .unwrap();
        assert_eq!(input.runtime.text_cursor(owner), Some(2));
        assert_eq!(input.runtime.text_selection(owner), Some((1, 2)));
        input
            .pointer_with_caret(&scene, [100.0; 2], [50.0, 50.0], false, None, false)
            .unwrap();
        // A plain click collapses the selection and places the caret at byte 0.
        input
            .pointer_with_caret(&scene, [100.0; 2], [1.0, 50.0], true, None, false)
            .unwrap();
        assert_eq!(input.runtime.text_cursor(owner), Some(0));
        assert_eq!(input.runtime.text_selection(owner), None);
        input
            .pointer_with_caret(&scene, [100.0; 2], [1.0, 50.0], false, None, false)
            .unwrap();
    }

    #[test]
    fn page_scroll_moves_focused_scroll_container() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let child = scene.spawn(Some(owner), Transform::default()).unwrap();
        let mut oversized = button();
        oversized.size = [2.0, 2.0];
        scene.insert_component(child, oversized).unwrap();
        let mut input = GameUiInput::new();
        input.pointer(&scene, [100.0; 2], [50.0; 2], true).unwrap();
        assert!(input.focused_owner().is_some());
        assert!(input.page_scroll(&mut scene, 1).unwrap());
        let offset = scene
            .component::<voxy_gameplay::UiScroll>(owner)
            .unwrap()
            .unwrap()
            .offset;
        assert_eq!(offset, [0., 50.]);
        let view = voxy_gameplay::extract_scene_ui(&scene, [100.; 2], 2).unwrap();
        let item = view.elements.iter().find(|e| e.owner == child).unwrap();
        assert_eq!(item.rect, [0., -50., 200., 200.]);
        assert_eq!(item.clip, Some([0., 0., 100., 100.]));
        assert!(input.page_scroll(&mut scene, -1).unwrap());
        assert_eq!(
            scene
                .component::<voxy_gameplay::UiScroll>(owner)
                .unwrap()
                .unwrap()
                .offset,
            [0.; 2]
        );
    }

    #[test]
    fn ensure_focus_visible_scrolls_focused_child_into_view() {
        let mut scene = SceneGraph::new(3);
        let container = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(container, button()).unwrap();
        scene
            .insert_component(
                container,
                voxy_gameplay::UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let first = scene.spawn(Some(container), Transform::default()).unwrap();
        scene.insert_component(first, button()).unwrap();
        let second = scene.spawn(Some(container), Transform::default()).unwrap();
        let mut lower = button();
        lower.origin = [0.0, 0.8];
        scene.insert_component(second, lower).unwrap();
        let mut input = GameUiInput::new();
        assert!(input.focus_owner(&scene, [100.0; 2], second).unwrap());
        assert!(input.ensure_focus_visible(&mut scene));
        let offset = scene
            .component::<voxy_gameplay::UiScroll>(container)
            .unwrap()
            .unwrap()
            .offset;
        assert!(
            offset[1] >= 70.0,
            "focused child must scroll into view: {offset:?}"
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one editor session covers every read-only text edit path"
    )]
    fn read_only_field_blocks_editor_text_events_but_keeps_caret_and_copy() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: "lock".into(),
                    max_bytes: 8,
                    read_only: true,
                    ..Default::default()
                },
            )
            .unwrap();
        let viewport = [100.0; 2];
        let mut input = GameUiInput::new();
        input.pointer(&scene, viewport, [50.0; 2], true).unwrap();
        input.pointer(&scene, viewport, [50.0; 2], false).unwrap();
        assert_eq!(input.runtime.text_focus(), Some(owner));
        let mut clipboard = String::new();
        // Select all, copy and caret movement remain available.
        input
            .text_key_with_clipboard(
                &scene,
                viewport,
                KeyCode::KeyA,
                ElementState::Pressed,
                None,
                true,
                false,
                &mut clipboard,
            )
            .unwrap();
        assert_eq!(input.runtime.text_selection(owner), Some((0, 4)));
        input
            .text_key_with_clipboard(
                &scene,
                viewport,
                KeyCode::KeyC,
                ElementState::Pressed,
                None,
                true,
                false,
                &mut clipboard,
            )
            .unwrap();
        assert_eq!(clipboard, "lock");
        // Cut, paste, undo/redo, deletion, printable text and IME are consumed
        // no-ops; even an over-budget edit is not reported as an error.
        for key in [KeyCode::KeyX, KeyCode::KeyV, KeyCode::KeyZ, KeyCode::KeyY] {
            assert!(
                input
                    .text_key_with_clipboard(
                        &scene,
                        viewport,
                        key,
                        ElementState::Pressed,
                        None,
                        true,
                        false,
                        &mut clipboard,
                    )
                    .unwrap()
            );
        }
        assert_eq!(clipboard, "lock");
        for key in [KeyCode::Backspace, KeyCode::Delete] {
            assert!(
                input
                    .text_key(&scene, viewport, key, ElementState::Pressed, None)
                    .unwrap()
            );
        }
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyA,
                    ElementState::Pressed,
                    Some("over budget text"),
                )
                .unwrap()
        );
        assert!(input.ime(&scene, viewport, "猫").unwrap());
        assert_eq!(input.runtime.text_value(owner), Some("lock"));
        assert_eq!(input.runtime.text_selection(owner), Some((0, 4)));

        // Home collapses the selection; Shift+Right extends it again.
        assert!(
            input
                .text_key(&scene, viewport, KeyCode::Home, ElementState::Pressed, None)
                .unwrap()
        );
        assert_eq!(input.runtime.text_cursor(owner), Some(0));
        assert!(
            input
                .text_key_with_clipboard(
                    &scene,
                    viewport,
                    KeyCode::ArrowRight,
                    ElementState::Pressed,
                    None,
                    false,
                    true,
                    &mut clipboard,
                )
                .unwrap()
        );
        assert_eq!(input.runtime.text_selection(owner), Some((0, 1)));
        assert_eq!(input.runtime.copy_text().as_deref(), Some("l"));

        // Editing resumes only after the authored flag is cleared on refresh.
        scene
            .component_mut::<UiTextInput>(owner)
            .unwrap()
            .unwrap()
            .read_only = false;
        input.runtime.set_text_selection(owner, 4, 4);
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyA,
                    ElementState::Pressed,
                    Some("!"),
                )
                .unwrap()
        );
        assert_eq!(input.runtime.text_value(owner), Some("lock!"));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one draw session covers placeholder, focus, typed text and authored color"
    )]
    fn placeholder_runtime_frame_is_drawn_with_placeholder_color_until_focus() {
        let Some(font) = placeholder_font() else {
            eprintln!("skipping editor placeholder draw test: no Unicode system font");
            return;
        };
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut element = button();
        element.text = Some(voxy_gameplay::UiText {
            font: "interface".into(),
            content: String::new(),
            size: 20.0,
            color: [1.0, 0.9, 0.8, 1.0],
        });
        scene.insert_component(owner, element).unwrap();
        let placeholder_color = [0.25, 0.5, 0.75, 0.5];
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: String::new(),
                    max_bytes: 32,
                    placeholder: Some("Enter callsign".into()),
                    read_only: false,
                    placeholder_color,
                    content_type: voxy_gameplay::UiTextInputContentType::Standard,
                    character_limit: None,
                    line_type: voxy_gameplay::UiTextInputLineType::SingleLine,
                },
            )
            .unwrap();
        let viewport = [100.0; 2];
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, viewport, 128).unwrap();
        let mut input = GameUiInput::new();
        assert!(
            input
                .admit_presented(&scene, viewport, Some(&snapshot))
                .unwrap()
        );
        input.update_hover(&mut scene, viewport).unwrap();
        let frame = input
            .runtime_frame(&snapshot)
            .expect("placeholder runtime frame");
        let element = &frame.elements[0];
        assert!(element.text_input_placeholder_active);
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().content,
            "Enter callsign"
        );
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().color,
            placeholder_color
        );
        let labels = voxy_gameplay::prepare_ui_text(&frame, |_| Some(&font)).unwrap();
        assert_eq!(labels[0].source.content, "Enter callsign");
        let draws = crate::ui_draw::build(&frame, &labels).unwrap();
        let text_draws: Vec<_> = draws.iter().filter(|draw| draw.atlas.is_some()).collect();
        assert!(!text_draws.is_empty());
        assert_eq!(text_draws[0].mesh.vertices()[0].color, placeholder_color);

        // Focus hides the placeholder even though the runtime value is still empty.
        input.pointer(&scene, viewport, [50.0; 2], true).unwrap();
        input.pointer(&scene, viewport, [50.0; 2], false).unwrap();
        let focused = input.runtime_frame(&snapshot).expect("focused empty frame");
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
        let labels = voxy_gameplay::prepare_ui_text_at_cursor(
            &focused,
            |_| Some(&font),
            input.runtime.focused_text_display_cursor(),
        )
        .unwrap();
        let draws = crate::ui_draw::build(&focused, &labels).unwrap();
        assert!(
            draws.iter().all(|draw| draw.atlas.is_none()),
            "placeholder must not be drawn while focused: {} draws",
            draws.len()
        );

        // Typed text plus blur uses the authored text color and clears the flag.
        input.ime(&scene, viewport, "Pilot").unwrap();
        input.runtime.focus_text(None);
        let text_frame = input.runtime_frame(&snapshot).unwrap();
        assert!(!text_frame.elements[0].text_input_placeholder_active);
        assert_eq!(
            text_frame.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "Pilot"
        );
        assert_eq!(
            text_frame.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .color,
            [1.0, 0.9, 0.8, 1.0]
        );
        let labels = voxy_gameplay::prepare_ui_text(&text_frame, |_| Some(&font)).unwrap();
        let draws = crate::ui_draw::build(&text_frame, &labels).unwrap();
        let main = draws
            .iter()
            .find(|draw| draw.atlas.is_some())
            .expect("typed text draw");
        assert_eq!(main.mesh.vertices()[0].color, [1.0, 0.9, 0.8, 1.0]);
    }

    #[test]
    fn play_tick_advances_scroll_inertia_after_release() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0, 1.0],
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
                voxy_gameplay::UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    inertia: true,
                    deceleration_rate: 0.135,
                    elasticity: 0.0,
                },
            )
            .unwrap();
        let content = scene.spawn(Some(owner), Transform::default()).unwrap();
        scene
            .insert_component(
                content,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0, 2.0],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        // Content lets the pointer pass through to its scrollable owner.
        scene
            .insert_component(
                content,
                voxy_gameplay::UiCanvasGroup {
                    blocks_raycasts: false,
                    ..Default::default()
                },
            )
            .unwrap();
        let viewport = [100.0; 2];
        let mut input = GameUiInput::new();
        assert!(
            input
                .pointer(&scene, viewport, [50.0, 70.0], true)
                .unwrap()
                .is_none()
        );
        assert!(input.scroll_drag_active());
        input.drag(&mut scene, viewport, [50.0, 40.0]).unwrap();
        // The Play tick samples the drag motion using its elapsed time.
        input
            .advance_replay(&mut scene, Some([100, 100]), 0.1)
            .unwrap();
        assert_eq!(
            scene
                .component::<voxy_gameplay::UiScroll>(owner)
                .unwrap()
                .unwrap()
                .offset,
            [0.0, 30.0]
        );
        input
            .pointer(&scene, viewport, [50.0, 40.0], false)
            .unwrap();
        // The next Play tick coasts the released flick.
        input
            .advance_replay(&mut scene, Some([100, 100]), 0.1)
            .unwrap();
        let coasted = scene
            .component::<voxy_gameplay::UiScroll>(owner)
            .unwrap()
            .unwrap()
            .offset[1];
        assert!(coasted > 30.0 && coasted < 100.0, "coasted={coasted}");
        input
            .advance_replay(&mut scene, Some([100, 100]), 0.1)
            .unwrap();
        let later = scene
            .component::<voxy_gameplay::UiScroll>(owner)
            .unwrap()
            .unwrap()
            .offset[1];
        assert!(later > coasted, "coasted={coasted}, later={later}");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one editor session covers drag and wheel overscroll plus springback ticks"
    )]
    fn play_tick_springs_back_after_elastic_overscroll() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0, 1.0],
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
                voxy_gameplay::UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    inertia: false,
                    deceleration_rate: 0.135,
                    elasticity: 0.25,
                },
            )
            .unwrap();
        let content = scene.spawn(Some(owner), Transform::default()).unwrap();
        scene
            .insert_component(
                content,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0, 2.0],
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
                content,
                voxy_gameplay::UiCanvasGroup {
                    blocks_raycasts: false,
                    ..Default::default()
                },
            )
            .unwrap();
        let viewport = [100.0; 2];
        let offset = |scene: &SceneGraph| {
            scene
                .component::<voxy_gameplay::UiScroll>(owner)
                .unwrap()
                .unwrap()
                .offset
        };
        let mut input = GameUiInput::new();
        assert!(
            input
                .pointer(&scene, viewport, [50.0, 70.0], true)
                .unwrap()
                .is_none()
        );
        assert!(input.scroll_drag_active());
        // 200 px up: 100 px beyond the 100 px content bound at elasticity .25
        // -> 100 + 100 * 0.25 = 125.
        input.drag(&mut scene, viewport, [50.0, -130.0]).unwrap();
        assert_eq!(offset(&scene), [0.0, 125.0]);
        assert!(input.scroll_drag_active());
        input
            .pointer(&scene, viewport, [50.0, -130.0], false)
            .unwrap();
        assert!(!input.scroll_drag_active());

        // The next Play tick springs the overscrolled offset toward the bound.
        input
            .advance_replay(&mut scene, Some([100, 100]), 0.05)
            .unwrap();
        let springing = offset(&scene)[1];
        assert!(
            springing > 100.0 && springing < 125.0,
            "springing={springing}"
        );
        let mut steps = 1_u32;
        loop {
            let before = offset(&scene)[1];
            input
                .advance_replay(&mut scene, Some([100, 100]), 0.05)
                .unwrap();
            let after = offset(&scene)[1];
            if after == before {
                break;
            }
            steps += 1;
            assert!(
                after <= before + 1e-4 && after >= 100.0,
                "spring must approach the bound monotonically: {before} -> {after}"
            );
            assert!(steps < 100, "spring must settle");
        }
        assert!(steps >= 3, "springback must run over several Play ticks");
        assert_eq!(offset(&scene), [0.0, 100.0]);
        input
            .advance_replay(&mut scene, Some([100, 100]), 0.05)
            .unwrap();
        assert_eq!(offset(&scene), [0.0, 100.0]);

        // Wheel overscroll through the same host method also springs back on
        // subsequent Play ticks.
        assert!(
            input
                .scroll(&mut scene, viewport, [50.0, 50.0], [0.0, 100.0])
                .unwrap()
        );
        assert_eq!(offset(&scene), [0.0, 125.0]);
        input
            .advance_replay(&mut scene, Some([100, 100]), 0.05)
            .unwrap();
        let wheel_spring = offset(&scene)[1];
        assert!(
            wheel_spring > 100.0 && wheel_spring < 125.0,
            "wheel_spring={wheel_spring}"
        );
        for _ in 0..100 {
            input
                .advance_replay(&mut scene, Some([100, 100]), 0.05)
                .unwrap();
            if offset(&scene) == [0.0, 100.0] {
                break;
            }
        }
        assert_eq!(offset(&scene), [0.0, 100.0]);
    }

    fn content_type_field(
        kind: voxy_gameplay::UiTextInputContentType,
        text: &str,
        max_bytes: usize,
    ) -> (SceneGraph, NodeId, GameUiInput, [f32; 2]) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: text.into(),
                    max_bytes,
                    content_type: kind,
                    ..Default::default()
                },
            )
            .unwrap();
        let viewport = [100.0; 2];
        let mut input = GameUiInput::new();
        input.pointer(&scene, viewport, [50.0; 2], true).unwrap();
        input.pointer(&scene, viewport, [50.0; 2], false).unwrap();
        (scene, owner, input, viewport)
    }

    #[test]
    fn integer_content_type_filters_editor_typing_ime_and_clipboard_paste() {
        use voxy_gameplay::UiTextInputContentType;
        let (scene, owner, mut input, viewport) =
            content_type_field(UiTextInputContentType::IntegerNumber, "", 8);
        // A rejected key is consumed without changing text or reporting an error.
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyA,
                    ElementState::Pressed,
                    Some("a"),
                )
                .unwrap()
        );
        assert_eq!(input.runtime.text_value(owner), Some(""));
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::Digit1,
                    ElementState::Pressed,
                    Some("1"),
                )
                .unwrap()
        );
        assert_eq!(input.runtime.text_value(owner), Some("1"));
        // IME text is filtered as one insertion.
        assert!(input.ime(&scene, viewport, "a2b").unwrap());
        assert_eq!(input.runtime.text_value(owner), Some("12"));
        // Ctrl+V clipboard filtering goes through the editor pre-check.
        let mut clipboard = String::from("x-3");
        assert!(
            input
                .text_key_with_clipboard(
                    &scene,
                    viewport,
                    KeyCode::KeyV,
                    ElementState::Pressed,
                    None,
                    true,
                    false,
                    &mut clipboard,
                )
                .unwrap()
        );
        assert_eq!(input.runtime.text_value(owner), Some("123"));

        // Raw clipboard text over max_bytes is admitted when its filtered
        // subset fits; the stored raw value still respects max_bytes.
        let (scene, owner, mut input, viewport) =
            content_type_field(UiTextInputContentType::IntegerNumber, "", 3);
        let mut clipboard = String::from("a1b2c3");
        input
            .text_key_with_clipboard(
                &scene,
                viewport,
                KeyCode::KeyV,
                ElementState::Pressed,
                None,
                true,
                false,
                &mut clipboard,
            )
            .unwrap();
        assert_eq!(input.runtime.text_value(owner), Some("123"));
        let mut clipboard = String::from("4");
        assert!(
            input
                .text_key_with_clipboard(
                    &scene,
                    viewport,
                    KeyCode::KeyV,
                    ElementState::Pressed,
                    None,
                    true,
                    false,
                    &mut clipboard,
                )
                .is_err(),
            "filtered over-budget paste must still be rejected"
        );
        assert_eq!(input.runtime.text_value(owner), Some("123"));
        // Rejected-only paste is a silent no-op rather than a budget error.
        let mut clipboard = String::from("q");
        assert!(
            input
                .text_key_with_clipboard(
                    &scene,
                    viewport,
                    KeyCode::KeyV,
                    ElementState::Pressed,
                    None,
                    true,
                    false,
                    &mut clipboard,
                )
                .unwrap()
        );
        assert_eq!(input.runtime.text_value(owner), Some("123"));
    }

    #[test]
    fn password_content_type_editor_frame_is_masked_before_and_after_typing() {
        use voxy_gameplay::UiTextInputContentType;
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut element = button();
        element.text = Some(voxy_gameplay::UiText {
            font: "interface".into(),
            content: "secret".into(),
            size: 20.0,
            color: [1.0, 0.9, 0.8, 1.0],
        });
        scene.insert_component(owner, element).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: "secret".into(),
                    max_bytes: 32,
                    content_type: UiTextInputContentType::Password,
                    ..Default::default()
                },
            )
            .unwrap();
        let viewport = [100.0; 2];
        let presented = voxy_gameplay::extract_scene_ui(&scene, viewport, 128).unwrap();
        let mut input = GameUiInput::new();
        assert!(
            input
                .admit_presented(&scene, viewport, Some(&presented))
                .unwrap()
        );
        input.update_hover(&mut scene, viewport).unwrap();
        // The authored snapshot holds plain text, but the runtime frame paints
        // the mask even though runtime raw text equals authored text.
        let frame = input.runtime_frame(&presented).expect("password frame");
        assert_eq!(
            frame.elements[0].descriptor.text.as_ref().unwrap().content,
            "******"
        );
        assert_eq!(
            frame.elements[0].text_input.as_ref().unwrap().text,
            "secret"
        );
        input.pointer(&scene, viewport, [50.0; 2], true).unwrap();
        input.pointer(&scene, viewport, [50.0; 2], false).unwrap();
        assert!(input.runtime.set_text_selection(owner, 6, 6));
        assert!(input.ime(&scene, viewport, "猫").unwrap());
        let frame = input
            .runtime_frame(&presented)
            .expect("typed password frame");
        assert_eq!(
            frame.elements[0].descriptor.text.as_ref().unwrap().content,
            "*******"
        );
        assert_eq!(
            frame.elements[0].text_input.as_ref().unwrap().text,
            "secret猫",
            "runtime frame keeps the raw runtime value in text_input.text"
        );
        assert_eq!(input.runtime.text_value(owner), Some("secret猫"));
        let overlay = input.text_overlay_snapshot().expect("password overlay");
        assert_eq!(
            overlay.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "*******"
        );
    }

    fn character_limit_field(
        kind: voxy_gameplay::UiTextInputContentType,
        text: &str,
        max_bytes: usize,
        character_limit: u32,
    ) -> (SceneGraph, NodeId, GameUiInput, [f32; 2]) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: text.into(),
                    max_bytes,
                    content_type: kind,
                    character_limit: Some(character_limit),
                    ..Default::default()
                },
            )
            .unwrap();
        let viewport = [100.0; 2];
        let mut input = GameUiInput::new();
        input.pointer(&scene, viewport, [50.0; 2], true).unwrap();
        input.pointer(&scene, viewport, [50.0; 2], false).unwrap();
        (scene, owner, input, viewport)
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one editor test covers typing, IME, clipboard, runtime frame and content ordering"
    )]
    fn character_limit_truncates_editor_typing_ime_and_clipboard_and_runtime_frame() {
        use voxy_gameplay::UiTextInputContentType;
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut element = button();
        element.text = Some(voxy_gameplay::UiText {
            font: "interface".into(),
            content: String::new(),
            size: 20.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, element).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: String::new(),
                    max_bytes: 8,
                    character_limit: Some(3),
                    ..Default::default()
                },
            )
            .unwrap();
        let viewport = [100.0; 2];
        let presented = voxy_gameplay::extract_scene_ui(&scene, viewport, 128).unwrap();
        let mut input = GameUiInput::new();
        assert!(
            input
                .admit_presented(&scene, viewport, Some(&presented))
                .unwrap()
        );
        input.update_hover(&mut scene, viewport).unwrap();
        input.pointer(&scene, viewport, [50.0; 2], true).unwrap();
        input.pointer(&scene, viewport, [50.0; 2], false).unwrap();

        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyA,
                    ElementState::Pressed,
                    Some("a"),
                )
                .unwrap()
        );
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyB,
                    ElementState::Pressed,
                    Some("b"),
                )
                .unwrap()
        );
        assert_eq!(input.runtime.text_value(owner), Some("ab"));
        // Typing multi-byte text truncates on a scalar boundary.
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyX,
                    ElementState::Pressed,
                    Some("猫z"),
                )
                .unwrap()
        );
        assert_eq!(input.runtime.text_value(owner), Some("ab猫"));
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyQ,
                    ElementState::Pressed,
                    Some("q"),
                )
                .unwrap(),
            "typing at the scalar limit is consumed as a silent no-op"
        );
        assert_eq!(input.runtime.text_value(owner), Some("ab猫"));
        assert!(input.ime(&scene, viewport, "猫😊y").unwrap());
        assert_eq!(input.runtime.text_value(owner), Some("ab猫"));

        // Ctrl+V must not be rejected by the byte pre-check before the scalar
        // limit truncates the accepted text.
        let mut clipboard = String::from("abcdef");
        input.runtime.select_all_text();
        assert!(
            input
                .text_key_with_clipboard(
                    &scene,
                    viewport,
                    KeyCode::KeyV,
                    ElementState::Pressed,
                    None,
                    true,
                    false,
                    &mut clipboard,
                )
                .unwrap()
        );
        assert_eq!(input.runtime.text_value(owner), Some("abc"));
        // IME at a selection replaces it with the truncated accepted scalars.
        assert!(input.runtime.set_text_selection(owner, 0, 3));
        assert!(input.ime(&scene, viewport, "wxyz").unwrap());
        assert_eq!(input.runtime.text_value(owner), Some("wxy"));
        assert!(input.ime(&scene, viewport, "q").unwrap());
        assert_eq!(input.runtime.text_value(owner), Some("wxy"));

        // The runtime frame carries the truncated raw text and the limit.
        let frame = input
            .runtime_frame(&presented)
            .expect("limited runtime frame");
        let element = &frame.elements[0];
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "wxy");
        assert_eq!(element.text_input.as_ref().unwrap().text, "wxy");
        assert_eq!(
            element.text_input.as_ref().unwrap().character_limit,
            Some(3)
        );

        // Content-type filtering runs before the limit in the editor precheck.
        let (scene, owner, mut input, viewport) =
            character_limit_field(UiTextInputContentType::IntegerNumber, "", 3, 2);
        let mut clipboard = String::from("a1b2c3");
        input
            .text_key_with_clipboard(
                &scene,
                viewport,
                KeyCode::KeyV,
                ElementState::Pressed,
                None,
                true,
                false,
                &mut clipboard,
            )
            .unwrap();
        assert_eq!(input.runtime.text_value(owner), Some("12"));
        assert!(input.ime(&scene, viewport, "a3b").unwrap());
        assert_eq!(
            input.runtime.text_value(owner),
            Some("12"),
            "the filtered scalar at the limit is a silent no-op"
        );
    }

    #[test]
    fn character_limit_editor_budget_precheck_accounts_for_the_scalar_clamp() {
        use voxy_gameplay::UiTextInputContentType;
        // accepted "abc" fits max_bytes=4; raw "abcdef" would have been over budget.
        let (scene, owner, mut input, viewport) =
            character_limit_field(UiTextInputContentType::Standard, "", 4, 5);
        let mut clipboard = String::from("abcdef");
        assert!(
            input
                .text_key_with_clipboard(
                    &scene,
                    viewport,
                    KeyCode::KeyV,
                    ElementState::Pressed,
                    None,
                    true,
                    false,
                    &mut clipboard,
                )
                .is_err(),
            "accepted abcde still needs five bytes and must be rejected"
        );
        assert_eq!(input.runtime.text_value(owner), Some(""));
        let mut clipboard = String::from("abc");
        input
            .text_key_with_clipboard(
                &scene,
                viewport,
                KeyCode::KeyV,
                ElementState::Pressed,
                None,
                true,
                false,
                &mut clipboard,
            )
            .unwrap();
        assert_eq!(input.runtime.text_value(owner), Some("abc"));
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyD,
                    ElementState::Pressed,
                    Some("d")
                )
                .unwrap()
        );
        assert_eq!(input.runtime.text_value(owner), Some("abcd"));
        assert!(
            input
                .text_key(
                    &scene,
                    viewport,
                    KeyCode::KeyE,
                    ElementState::Pressed,
                    Some("e")
                )
                .is_err(),
            "a fifth byte is over max_bytes even though the scalar budget allows it"
        );
        assert_eq!(input.runtime.text_value(owner), Some("abcd"));

        // Multi-byte scalars: the clamp can make an otherwise over-budget paste fit.
        let (scene, owner, mut input, viewport) =
            character_limit_field(UiTextInputContentType::Standard, "", 4, 2);
        let mut clipboard = String::from("a猫b猫");
        input
            .text_key_with_clipboard(
                &scene,
                viewport,
                KeyCode::KeyV,
                ElementState::Pressed,
                None,
                true,
                false,
                &mut clipboard,
            )
            .unwrap();
        assert_eq!(input.runtime.text_value(owner), Some("a猫"));
        assert_eq!(input.runtime.text_value(owner).unwrap().len(), 4);
        assert_eq!(input.runtime.text_cursor(owner), Some(4));
    }
}

#[cfg(test)]
mod direction_tests {
    use super::*;
    use voxy_gameplay::{
        GAMEPAD_UI_DOWN, GAMEPAD_UI_LEFT, GAMEPAD_UI_RIGHT, GAMEPAD_UI_UP, UiControl,
        UiControlDirection, UiElement,
    };
    use voxy_scene::{NodeId, Transform};

    fn slider_scene(direction: UiControlDirection) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let slider = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                slider,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: Some("changed".into()),
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                slider,
                UiControl::slider(5.0, 0.0, 10.0, 1.0)
                    .unwrap()
                    .with_direction(direction),
            )
            .unwrap();
        (scene, slider)
    }

    #[test]
    fn editor_gamepad_arrows_follow_slider_direction_axis_and_sign() {
        for (direction, positive, negative, cross) in [
            (
                UiControlDirection::LeftToRight,
                GAMEPAD_UI_RIGHT,
                GAMEPAD_UI_LEFT,
                GAMEPAD_UI_UP,
            ),
            (
                UiControlDirection::RightToLeft,
                GAMEPAD_UI_LEFT,
                GAMEPAD_UI_RIGHT,
                GAMEPAD_UI_UP,
            ),
            (
                UiControlDirection::BottomToTop,
                GAMEPAD_UI_UP,
                GAMEPAD_UI_DOWN,
                GAMEPAD_UI_LEFT,
            ),
            (
                UiControlDirection::TopToBottom,
                GAMEPAD_UI_DOWN,
                GAMEPAD_UI_UP,
                GAMEPAD_UI_LEFT,
            ),
        ] {
            let (scene, slider) = slider_scene(direction);
            let viewport = [100.0; 2];
            let mut input = GameUiInput::new();
            assert!(input.focus_owner(&scene, viewport, slider).unwrap());
            input.runtime.toggle_keyboard_navigation();
            assert_eq!(input.focused_owner(), Some(slider));

            let mut pad = voxy_gameplay::player_input_with_gamepad().unwrap();
            pad.event(positive, 1.0).unwrap();
            let event = input.poll_gamepad_ui(&pad).expect("positive slider event");
            assert_eq!(event.action, "changed", "{direction:?}");
            assert_eq!(
                input.runtime.control_value(slider),
                Some((6.0, false)),
                "{direction:?}"
            );
            pad.event(positive, 0.0).unwrap();
            pad.finish_frame();

            pad.event(negative, 1.0).unwrap();
            let event = input.poll_gamepad_ui(&pad).expect("negative slider event");
            assert_eq!(event.action, "changed", "{direction:?}");
            assert_eq!(
                input.runtime.control_value(slider),
                Some((5.0, false)),
                "{direction:?}"
            );
            pad.event(negative, 0.0).unwrap();
            pad.finish_frame();

            pad.event(cross, 1.0).unwrap();
            assert!(input.poll_gamepad_ui(&pad).is_none(), "{direction:?}");
            assert_eq!(
                input.runtime.control_value(slider),
                Some((5.0, false)),
                "{direction:?}"
            );
            pad.event(cross, 0.0).unwrap();
            pad.finish_frame();
        }
    }
}

#[path = "game_ui_input_checkpoint.rs"]
pub(crate) mod checkpoint;

#[cfg(test)]
mod multiline_text_tests {
    use super::*;
    use voxy_gameplay::{
        UiElement, UiText, UiTextInput, UiTextInputContentType, UiTextInputLineType,
    };
    use voxy_scene::{NodeId, Transform};

    const VIEWPORT: [f32; 2] = [100.0; 2];

    fn field_scene(
        text: &str,
        line_type: UiTextInputLineType,
        content_type: UiTextInputContentType,
        character_limit: Option<u32>,
        read_only: bool,
    ) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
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
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: text.into(),
                    max_bytes: 32,
                    content_type,
                    character_limit,
                    line_type,
                    read_only,
                    ..Default::default()
                },
            )
            .unwrap();
        (scene, owner)
    }

    fn focused_input(scene: &SceneGraph, owner: NodeId) -> GameUiInput {
        let mut input = GameUiInput::new();
        input.pointer(scene, VIEWPORT, [50.0; 2], true).unwrap();
        input.pointer(scene, VIEWPORT, [50.0; 2], false).unwrap();
        assert_eq!(input.runtime.text_focus(), Some(owner));
        input
    }

    fn key(input: &mut GameUiInput, scene: &SceneGraph, code: KeyCode, text: Option<&str>) -> bool {
        input
            .text_key(scene, VIEWPORT, code, ElementState::Pressed, text)
            .unwrap()
    }

    #[test]
    fn enter_on_multiline_newline_inserts_through_the_text_edit_path() {
        let (scene, owner) = field_scene(
            "ab",
            UiTextInputLineType::MultiLineNewline,
            UiTextInputContentType::Standard,
            None,
            false,
        );
        let mut input = focused_input(&scene, owner);
        assert!(key(&mut input, &scene, KeyCode::Enter, None));
        assert_eq!(input.runtime.text_value(owner), Some("ab\n"));
        assert_eq!(input.runtime.text_cursor(owner), Some(3));
        assert_eq!(input.runtime.text_focus(), Some(owner));
        assert!(key(&mut input, &scene, KeyCode::Enter, None));
        assert_eq!(input.runtime.text_value(owner), Some("ab\n\n"));
        // Home/End route through the per-hard-line runtime cursor movement.
        assert!(key(&mut input, &scene, KeyCode::ArrowLeft, None));
        assert_eq!(input.runtime.text_cursor(owner), Some(3));
        assert!(key(&mut input, &scene, KeyCode::Home, None));
        assert_eq!(input.runtime.text_cursor(owner), Some(3));
        assert!(key(&mut input, &scene, KeyCode::KeyX, Some("x")));
        assert_eq!(input.runtime.text_value(owner), Some("ab\nx\n"));
        assert!(key(&mut input, &scene, KeyCode::End, None));
        assert_eq!(input.runtime.text_cursor(owner), Some(4));
        // Escape still blurs a multiline field.
        assert!(key(&mut input, &scene, KeyCode::Escape, None));
        assert_eq!(input.runtime.text_focus(), None);
        // A text payload carrying a hard newline is accepted by the routed
        // text path for multiline fields (single-line stays rejected below).
        input.runtime.focus_text(Some(owner));
        input.runtime.set_text_selection(owner, 4, 4);
        assert!(key(&mut input, &scene, KeyCode::KeyY, Some("y\nz")));
        assert_eq!(input.runtime.text_value(owner), Some("ab\nxy\nz\n"));
    }

    #[test]
    fn enter_newline_edit_is_filtered_clamped_and_read_only_in_editor_routing() {
        // Character limit counts the newline scalar; a full field is a no-op
        // and Enter stays consumed with text focus intact.
        let (scene, owner) = field_scene(
            "ab",
            UiTextInputLineType::MultiLineNewline,
            UiTextInputContentType::Standard,
            Some(2),
            false,
        );
        let mut input = focused_input(&scene, owner);
        assert!(key(&mut input, &scene, KeyCode::Enter, None));
        assert_eq!(input.runtime.text_value(owner), Some("ab"));
        assert_eq!(input.runtime.text_focus(), Some(owner));

        // Numeric multiline fields reject the newline input through the
        // content-type filter.
        let (scene, owner) = field_scene(
            "12",
            UiTextInputLineType::MultiLineNewline,
            UiTextInputContentType::IntegerNumber,
            None,
            false,
        );
        let mut input = focused_input(&scene, owner);
        assert!(key(&mut input, &scene, KeyCode::Enter, None));
        assert_eq!(input.runtime.text_value(owner), Some("12"));
        assert_eq!(input.runtime.text_focus(), Some(owner));

        // Read-only fields consume Enter without editing.
        let (scene, owner) = field_scene(
            "ab",
            UiTextInputLineType::MultiLineNewline,
            UiTextInputContentType::Standard,
            None,
            true,
        );
        let mut input = focused_input(&scene, owner);
        assert!(key(&mut input, &scene, KeyCode::Enter, None));
        assert_eq!(input.runtime.text_value(owner), Some("ab"));
        assert_eq!(input.runtime.text_focus(), Some(owner));
    }

    #[test]
    fn enter_on_multiline_submit_and_single_line_keeps_the_legacy_submit_blur() {
        let (scene, owner) = field_scene(
            "ab",
            UiTextInputLineType::MultiLineSubmit,
            UiTextInputContentType::Standard,
            None,
            false,
        );
        let mut input = focused_input(&scene, owner);
        // Paste/IME line breaks are accepted by multiline submit fields.
        assert!(input.ime(&scene, VIEWPORT, "x\ny").unwrap());
        assert_eq!(input.runtime.text_value(owner), Some("abx\ny"));
        assert!(key(&mut input, &scene, KeyCode::Enter, None));
        assert_eq!(
            input.runtime.text_focus(),
            None,
            "submit Enter blurs the field"
        );
        assert_eq!(input.runtime.text_value(owner), Some("abx\ny"));

        let (scene, owner) = field_scene(
            "ab",
            UiTextInputLineType::SingleLine,
            UiTextInputContentType::Standard,
            None,
            false,
        );
        let mut input = focused_input(&scene, owner);
        assert!(key(&mut input, &scene, KeyCode::Enter, None));
        assert_eq!(input.runtime.text_focus(), None);
        assert_eq!(input.runtime.text_value(owner), Some("ab"));
        // The single-line text route still ignores a payload containing a
        // control character (it falls through rather than editing).
        input.runtime.focus_text(Some(owner));
        assert!(!key(&mut input, &scene, KeyCode::KeyY, Some("y\nz")));
        assert_eq!(input.runtime.text_value(owner), Some("ab"));
    }

    #[test]
    fn shift_home_end_and_left_right_work_per_hard_line_through_editor_keys() {
        let (scene, owner) = field_scene(
            "ab\ncd",
            UiTextInputLineType::MultiLineNewline,
            UiTextInputContentType::Standard,
            None,
            false,
        );
        let mut input = focused_input(&scene, owner);
        assert_eq!(input.runtime.text_cursor(owner), Some(5));
        assert!(key(&mut input, &scene, KeyCode::Home, None));
        assert_eq!(input.runtime.text_cursor(owner), Some(3));
        assert!(key(&mut input, &scene, KeyCode::End, None));
        assert_eq!(input.runtime.text_cursor(owner), Some(5));
        assert!(input.runtime.set_text_selection(owner, 3, 3));
        input
            .text_key_with_clipboard(
                &scene,
                VIEWPORT,
                KeyCode::End,
                ElementState::Pressed,
                None,
                false,
                true,
                &mut String::new(),
            )
            .unwrap();
        assert_eq!(input.runtime.text_selection(owner), Some((3, 5)));
        assert!(key(&mut input, &scene, KeyCode::ArrowLeft, None));
        assert_eq!(input.runtime.text_cursor(owner), Some(3));
        assert!(key(&mut input, &scene, KeyCode::ArrowLeft, None));
        assert_eq!(
            input.runtime.text_cursor(owner),
            Some(2),
            "Left crosses the newline byte"
        );
        assert!(key(&mut input, &scene, KeyCode::ArrowRight, None));
        assert_eq!(input.runtime.text_cursor(owner), Some(3));
    }
}
