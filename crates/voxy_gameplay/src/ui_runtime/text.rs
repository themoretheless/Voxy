//! Per-owner field state, selection, focus and text overlays.
use super::{GameplayError, NodeId, SceneUiRuntime, SceneUiSnapshot, TextCursorMove, UiTextEvent};
use crate::{UiTextInputContentType, UiTextInputLineType};

impl SceneUiRuntime {
    fn text_input_descriptor(&self, owner: NodeId) -> Option<&crate::UiTextInput> {
        self.snapshot
            .as_ref()?
            .elements
            .iter()
            .find(|element| element.owner == owner)?
            .text_input
            .as_ref()
    }

    fn text_input_content_type(&self, owner: NodeId) -> UiTextInputContentType {
        self.text_input_descriptor(owner)
            .map_or(UiTextInputContentType::Standard, |input| input.content_type)
    }

    /// Line type of a tracked editable field (`None` for unknown owners).
    #[must_use]
    pub fn text_input_line_type(&self, owner: NodeId) -> Option<UiTextInputLineType> {
        self.text_input_descriptor(owner)
            .map(|input| input.line_type)
    }

    /// Line type of the focused field, or `None` when no text field owns focus.
    #[must_use]
    pub fn focused_text_input_line_type(&self) -> Option<UiTextInputLineType> {
        self.text_input_line_type(self.text_focus?)
    }

    /// Whether Enter on the focused field inserts a newline through the normal
    /// text-edit path (`multi_line_newline`). For `single_line` and
    /// `multi_line_submit` Enter keeps the legacy submit/blur behavior and
    /// this returns `false`.
    #[must_use]
    pub fn focused_text_input_enter_inserts_newline(&self) -> bool {
        self.focused_text_input_line_type()
            .is_some_and(UiTextInputLineType::enter_inserts_newline)
    }

    /// Display value without placeholder substitution: password content is
    /// masked one `*` per raw scalar, every other content type stays raw.
    fn masked_text(&self, owner: NodeId, text: &str) -> String {
        self.text_input_content_type(owner).display_text(text)
    }

    /// Raw byte offset mapped into the display text. Password masking replaces
    /// each raw scalar with a one-byte `*`, so the offset becomes the scalar
    /// count before the caret; all other content types keep raw byte offsets.
    fn display_offset(&self, owner: NodeId, raw: &str, raw_byte: usize) -> usize {
        if self.text_input_content_type(owner) != UiTextInputContentType::Password {
            return raw_byte;
        }
        let mut byte = raw_byte.min(raw.len());
        while byte > 0 && !raw.is_char_boundary(byte) {
            byte -= 1;
        }
        raw[..byte].chars().count()
    }

    /// Placeholder policy shared by snapshots, overlays and display accessors:
    /// visible only for an empty, unfocused field with a non-empty placeholder.
    fn placeholder_visible(&self, owner: NodeId, text: &str) -> bool {
        self.text_focus != Some(owner)
            && text.is_empty()
            && self
                .text_input_descriptor(owner)
                .and_then(|input| input.placeholder.as_deref())
                .is_some_and(|placeholder| !placeholder.is_empty())
    }

    /// Whether `owner` currently displays its placeholder. Placeholder state is
    /// derived from authored descriptors, runtime text and focus, so it is not
    /// a separate checkpoint field.
    #[must_use]
    pub fn text_input_placeholder_active(&self, owner: NodeId) -> bool {
        self.text_inputs
            .get(&owner)
            .is_some_and(|input| self.placeholder_visible(owner, input.text()))
    }

    /// Text a host should paint for `owner`: the placeholder while it is
    /// active, otherwise the current runtime value shaped for display
    /// (password fields replace every raw scalar with [`crate::UI_TEXT_INPUT_PASSWORD_MASK`]).
    /// The placeholder is never masked. Use [`Self::text_value`] for the raw
    /// runtime value or [`Self::text_input_display_value`] to skip placeholder
    /// substitution.
    #[must_use]
    pub fn text_input_display(&self, owner: NodeId) -> Option<String> {
        let input = self.text_inputs.get(&owner)?;
        if self.placeholder_visible(owner, input.text()) {
            self.text_input_descriptor(owner)?.placeholder.clone()
        } else {
            Some(self.masked_text(owner, input.text()))
        }
    }

    /// Runtime value shaped for display and accessibility without placeholder
    /// substitution: password content is masked, all other content is raw.
    /// The raw value remains in [`Self::text_value`], events, clipboard,
    /// cursor/selection byte offsets and `text_input.text` of display snapshots.
    #[must_use]
    pub fn text_input_display_value(&self, owner: NodeId) -> Option<String> {
        let input = self.text_inputs.get(&owner)?;
        Some(self.masked_text(owner, input.text()))
    }

    /// Current caret of `owner` as a UTF-8 byte offset into the display text
    /// returned by [`Self::text_input_display`]. For non-password fields this
    /// equals [`Self::text_cursor`]; for password fields the masked display
    /// has one `*` per raw scalar.
    #[must_use]
    pub fn text_input_display_cursor(&self, owner: NodeId) -> Option<usize> {
        let input = self.text_inputs.get(&owner)?;
        Some(self.display_offset(owner, input.text(), input.cursor()))
    }

    /// Selection of `owner` as UTF-8 byte offsets into its display text.
    #[must_use]
    pub fn text_input_display_selection(&self, owner: NodeId) -> Option<(usize, usize)> {
        let input = self.text_inputs.get(&owner)?;
        let (start, end) = input.selection()?;
        Some((
            self.display_offset(owner, input.text(), start),
            self.display_offset(owner, input.text(), end),
        ))
    }

    /// Focused field's caret as a display-text byte offset. Hosts pass this
    /// to `prepare_ui_text_at_cursor`; [`Self::focused_text_cursor`] stays raw.
    #[must_use]
    pub fn focused_text_display_cursor(&self) -> Option<(NodeId, usize)> {
        let owner = self.text_focus?;
        Some((owner, self.text_input_display_cursor(owner)?))
    }

    /// Convert a display-text byte offset back to a raw runtime byte offset
    /// (caret hit-testing and accessibility selections use raw state).
    #[must_use]
    pub fn text_input_raw_cursor(&self, owner: NodeId, display_byte: usize) -> Option<usize> {
        let input = self.text_inputs.get(&owner)?;
        let raw = input.text();
        if self.text_input_content_type(owner) != UiTextInputContentType::Password {
            return (display_byte <= raw.len() && raw.is_char_boundary(display_byte))
                .then_some(display_byte);
        }
        let chars = raw.chars().count();
        let count = display_byte.min(chars);
        raw.char_indices()
            .nth(count)
            .map(|(byte, _)| byte)
            .or_else(|| (count == chars).then_some(raw.len()))
    }

    /// Authored read-only flag of a tracked field. Read-only fields still
    /// accept focus, caret movement, selection and copy.
    #[must_use]
    pub fn text_input_read_only(&self, owner: NodeId) -> Option<bool> {
        self.text_input_descriptor(owner)
            .map(|input| input.read_only)
    }

    /// Focused field that may accept runtime edits; read-only focus is skipped.
    fn editable_text_focus(&self) -> Option<NodeId> {
        let owner = self.text_focus?;
        (self.text_input_read_only(owner) != Some(true)).then_some(owner)
    }

    pub(super) fn text_state(
        &self,
        owner: NodeId,
        descriptor: &crate::UiTextInput,
    ) -> voxy_ui::TextInput {
        let character_limit = descriptor.character_limit.map(|limit| limit as usize);
        self.text_inputs
            .get(&owner)
            .cloned()
            .and_then(|mut input| {
                input.set_max_bytes(descriptor.max_bytes).ok()?;
                // A shrinking scalar limit drops undo/redo snapshots that no
                // longer fit, exactly like a shrinking byte budget.
                input.set_character_limit(character_limit).ok()?;
                Some(input)
            })
            .unwrap_or_else(|| {
                let mut input = voxy_ui::TextInput::new(descriptor.max_bytes);
                input
                    .set_character_limit(character_limit)
                    .expect("validated UI text input");
                input
                    .set_text(descriptor.text.clone())
                    .expect("validated UI text input");
                input
            })
    }

    /// Complete accepted snapshot with runtime text substituted for editable
    /// fields. Renderers that do not maintain a separate authored text layer use
    /// this view.
    #[must_use]
    pub fn snapshot_with_text(&self) -> Option<SceneUiSnapshot> {
        let mut snapshot = (*self.snapshot.as_ref()?).clone();
        for element in &mut snapshot.elements {
            if element.text_input.is_none() {
                continue;
            }
            let Some(text) = self.text_inputs.get(&element.owner) else {
                continue;
            };
            let placeholder_active = self.placeholder_visible(element.owner, text.text());
            element.text_input_placeholder_active = placeholder_active;
            if let Some(field) = &mut element.text_input {
                // `text_input.text` keeps the raw runtime value; only the
                // painted label (and accessibility text_content) is masked.
                text.text().clone_into(&mut field.text);
            }
            let Some(label) = element.descriptor.text.as_mut() else {
                continue;
            };
            if placeholder_active {
                if let Some(input) = &element.text_input {
                    input
                        .placeholder
                        .as_deref()
                        .unwrap_or_default()
                        .clone_into(&mut label.content);
                    label.color = input.placeholder_color;
                }
            } else {
                self.masked_text(element.owner, text.text())
                    .clone_into(&mut label.content);
            }
        }
        Some(snapshot)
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
            let Some(runtime) = self.text_inputs.get(&element.owner) else {
                return false;
            };
            if element.text_input.is_none() {
                return false;
            }
            let placeholder_active = self.placeholder_visible(element.owner, runtime.text());
            // Compare the display text, not the raw runtime value: a password
            // field whose runtime text equals authored text still needs its
            // masked label painted over the authored snapshot.
            self.masked_text(element.owner, runtime.text()) != authored.content
                || placeholder_active
        });
        for element in &mut snapshot.elements {
            let text = self.text_inputs.get(&element.owner)?;
            let placeholder_active = self.placeholder_visible(element.owner, text.text());
            element.text_input_placeholder_active = placeholder_active;
            if let Some(field) = &mut element.text_input {
                // The overlay paints masked display text but keeps the raw
                // runtime value in `text_input.text`, like snapshot_with_text.
                text.text().clone_into(&mut field.text);
            }
            let label = element.descriptor.text.as_mut()?;
            if placeholder_active {
                if let Some(input) = &element.text_input {
                    input
                        .placeholder
                        .as_deref()
                        .unwrap_or_default()
                        .clone_into(&mut label.content);
                    label.color = input.placeholder_color;
                }
            } else {
                self.masked_text(element.owner, text.text())
                    .clone_into(&mut label.content);
            }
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
        self.text_focus = owner.filter(|owner| {
            self.text_inputs
                .get(owner)
                .is_some_and(voxy_ui::TextInput::enabled)
        });
    }

    /// Couples text focus to the current keyboard focus owner. Call after
    /// `traverse`/`pointer_press`; non-text elements clear the text focus.
    pub fn focus_text_from_focus(&mut self) {
        self.focus_text(self.focused_owner());
    }

    pub fn take_text_event(&mut self) -> Option<UiTextEvent> {
        self.pending_text.take()
    }

    /// Replaces an editable field's text from an accessibility client.
    /// The replacement is filtered by the field's `content_type` and then
    /// truncated to the remaining `character_limit` budget; a non-empty value
    /// that yields no accepted scalars (all rejected or no budget) is a silent
    /// no-op (`Ok(None)`) that keeps the current value and selection, while an
    /// empty value still clears the field. Read-only fields ignore the request
    /// (`Ok(None)`).
    /// # Errors
    /// Rejects unknown owners, over-budget text or disabled inputs.
    pub fn replace_text(
        &mut self,
        owner: NodeId,
        value: &str,
    ) -> Result<Option<UiTextEvent>, GameplayError> {
        if self.text_input_read_only(owner) == Some(true) {
            return Ok(None);
        }
        let Some(descriptor) = self.text_input_descriptor(owner).cloned() else {
            return Err("unknown UI text input".into());
        };
        let Some(input) = self.text_inputs.get_mut(&owner) else {
            return Err("unknown UI text input".into());
        };
        if !input.enabled()
            || value
                .chars()
                .any(|character| !descriptor.line_type.allows_text_char(character))
        {
            return Err("invalid UI text input".into());
        }
        let accepted = descriptor.accept_insert(input.text(), (0, input.text().len()), value);
        if !value.is_empty() && accepted.is_empty() {
            return Ok(None);
        }
        input
            .set_text(accepted)
            .map_err(|_| GameplayError::Message("invalid UI text input".into()))?;
        let event = UiTextEvent {
            owner,
            text: input.text().to_owned(),
            cursor: input.cursor(),
            selection: input.selection(),
        };
        self.pending_text = Some(event.clone());
        Ok(Some(event))
    }

    /// Inserts user text into the focused input. A read-only field consumes
    /// the request without changing text or publishing an event.
    /// # Errors
    /// Rejects an over-budget insertion while preserving the previous text.
    pub fn insert_text(&mut self, value: &str) -> Result<Option<UiTextEvent>, GameplayError> {
        let Some(owner) = self.editable_text_focus() else {
            return Ok(None);
        };
        if value.is_empty() {
            return Ok(None);
        }
        self.replace_selected_text(owner, value)
    }

    /// Replaces the selection of a particular input, leaving other focus and text intact.
    /// The value is filtered by the field's `content_type` first and then
    /// clamped by `character_limit` to the scalar budget left after the
    /// replaced range. A value that yields no accepted scalars is a no-op that
    /// keeps the selection and publishes no event; an empty value deletes the
    /// selection as before. Read-only fields return `Ok(None)` without
    /// changing text or selection.
    /// # Errors
    /// Rejects invalid insertions without partially changing the field.
    pub fn replace_selected_text(
        &mut self,
        owner: NodeId,
        value: &str,
    ) -> Result<Option<UiTextEvent>, GameplayError> {
        if self.text_input_read_only(owner) == Some(true) {
            return Ok(None);
        }
        let descriptor = self
            .text_input_descriptor(owner)
            .cloned()
            .unwrap_or_default();
        let Some(input) = self.text_inputs.get_mut(&owner) else {
            return Ok(None);
        };
        if !input.enabled()
            || value
                .chars()
                .any(|character| !descriptor.line_type.allows_text_char(character))
        {
            return Err("invalid UI text input".into());
        }
        let changed = if value.is_empty() {
            input.selection().is_some() && input.backspace()
        } else {
            let range = input
                .selection()
                .unwrap_or((input.cursor(), input.cursor()));
            let accepted = descriptor.accept_insert(input.text(), range, value);
            if accepted.is_empty() {
                return Ok(None);
            }
            input.insert(&accepted).map_err(|error| error.to_string())?
        };
        Ok(changed.then(|| self.text_event(owner)))
    }

    /// Sets the range of one live input without moving keyboard focus.
    pub fn set_text_selection(&mut self, owner: NodeId, anchor: usize, cursor: usize) -> bool {
        if !self.owner_interactive(owner) {
            return false;
        }
        self.text_inputs
            .get_mut(&owner)
            .is_some_and(|input| input.set_selection(anchor, cursor))
    }

    /// Current caret for a horizontally scrolled editable field.
    #[must_use]
    pub fn focused_text_cursor(&self) -> Option<(NodeId, usize)> {
        let owner = self.text_focus?;
        Some((owner, self.text_cursor(owner)?))
    }

    /// Cursor byte offset of a tracked text input.
    #[must_use]
    pub fn text_cursor(&self, owner: NodeId) -> Option<usize> {
        self.text_inputs.get(&owner).map(voxy_ui::TextInput::cursor)
    }

    /// Byte selection range of a tracked text input.
    #[must_use]
    pub fn text_selection(&self, owner: NodeId) -> Option<(usize, usize)> {
        self.text_inputs.get(&owner)?.selection()
    }

    /// Returns the focused field's selected text without changing it.
    #[must_use]
    pub fn copy_text(&self) -> Option<String> {
        self.text_focus.and_then(|owner| {
            self.text_inputs
                .get(&owner)?
                .selected_text()
                .map(str::to_owned)
        })
    }

    /// Cuts the focused field's selection and publishes the resulting event.
    /// Read-only fields return `Ok(None)` and keep the selection/copy available.
    /// # Errors
    /// Rejects unknown focus while keeping the field unchanged.
    pub fn cut_text(&mut self) -> Result<Option<(String, UiTextEvent)>, GameplayError> {
        let Some(owner) = self.editable_text_focus() else {
            return Ok(None);
        };
        let Some(input) = self.text_inputs.get_mut(&owner) else {
            return Ok(None);
        };
        let Some(text) = input.cut() else {
            return Ok(None);
        };
        let event = self.text_event(owner);
        self.pending_text = Some(event.clone());
        Ok(Some((text, event)))
    }

    /// Inserts clipboard text into the focused field. Read-only fields ignore it.
    /// # Errors
    /// Rejects an over-budget paste while preserving the previous text.
    pub fn paste_text(&mut self, value: &str) -> Result<Option<UiTextEvent>, GameplayError> {
        if value.is_empty() {
            return Ok(None);
        }
        let event = self.insert_text(value)?;
        if let Some(event) = &event {
            self.pending_text = Some(event.clone());
        }
        Ok(event)
    }

    /// Reverts the focused field's last edit. Read-only fields ignore undo.
    pub fn undo_text(&mut self) -> Option<UiTextEvent> {
        let owner = self.editable_text_focus()?;
        self.text_inputs
            .get_mut(&owner)?
            .undo()
            .then(|| self.text_event(owner))
    }

    /// Reapplies the focused field's last undone edit. Read-only fields ignore redo.
    pub fn redo_text(&mut self) -> Option<UiTextEvent> {
        let owner = self.editable_text_focus()?;
        self.text_inputs
            .get_mut(&owner)?
            .redo()
            .then(|| self.text_event(owner))
    }

    /// Deletes the selection or the previous word. Read-only fields ignore it.
    pub fn backspace_word_text(&mut self) -> Option<UiTextEvent> {
        let owner = self.editable_text_focus()?;
        let changed = self.text_inputs.get_mut(&owner)?.delete_word_left();
        changed.then(|| self.text_event(owner))
    }

    /// Deletes the selection or the next word. Read-only fields ignore it.
    pub fn delete_word_text(&mut self) -> Option<UiTextEvent> {
        let owner = self.editable_text_focus()?;
        let changed = self.text_inputs.get_mut(&owner)?.delete_word_right();
        changed.then(|| self.text_event(owner))
    }

    /// Deletes the selection or the previous character. Read-only fields ignore it.
    pub fn backspace_text(&mut self) -> Option<UiTextEvent> {
        let owner = self.editable_text_focus()?;
        let changed = self.text_inputs.get_mut(&owner)?.backspace();
        changed.then(|| self.text_event(owner))
    }

    /// Deletes the selection or the next character. Read-only fields ignore it.
    pub fn delete_text(&mut self) -> Option<UiTextEvent> {
        let owner = self.editable_text_focus()?;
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

    pub fn move_text_word(&mut self, direction: i32, select: bool) -> Option<UiTextEvent> {
        let owner = self.text_focus?;
        let input = self.text_inputs.get_mut(&owner)?;
        if direction < 0 {
            input.move_word_left(select);
        } else {
            input.move_word_right(select);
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
}

#[cfg(test)]
mod content_type_tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::{
        DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR, SceneUiCheckpoint, TextCaretLayout, UiText,
        UiTextInput, UiTextInputContentType, extract_scene_ui,
    };
    use voxy_scene::{ObjectId, SceneGraph, Transform};

    const VIEWPORT: [f32; 2] = [200.0, 100.0];

    fn field_scene(
        kind: UiTextInputContentType,
        text: &str,
        max_bytes: usize,
        placeholder: Option<&str>,
        read_only: bool,
    ) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut ui = element(None);
        ui.origin = [0.0, 0.0];
        ui.size = [1.0, 1.0];
        ui.text = Some(UiText {
            font: "interface".into(),
            content: text.into(),
            size: 20.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, ui).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: text.into(),
                    max_bytes,
                    placeholder: placeholder.map(str::to_owned),
                    read_only,
                    content_type: kind,
                    ..Default::default()
                },
            )
            .unwrap();
        (scene, owner)
    }

    fn runtime_for(
        kind: UiTextInputContentType,
        text: &str,
        max_bytes: usize,
    ) -> (SceneGraph, NodeId, SceneUiRuntime) {
        let (scene, owner) = field_scene(kind, text, max_bytes, None, false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        (scene, owner, ui)
    }

    #[test]
    fn content_type_filters_typing_paste_ime_and_accessibility_replacement() {
        let (_scene, owner, mut ui) = runtime_for(UiTextInputContentType::IntegerNumber, "", 32);
        let event = ui.insert_text("a1b2").unwrap().unwrap();
        assert_eq!(event.text, "12");
        assert!(
            ui.take_text_event().is_none(),
            "typing returns its event directly without queueing it"
        );
        // A rejected-only edit publishes no event and changes nothing.
        assert!(ui.insert_text("x").unwrap().is_none());
        assert_eq!(ui.text_value(owner), Some("12"));
        assert!(ui.paste_text("x").unwrap().is_none());
        assert!(ui.take_text_event().is_none());
        // Paste accepts the filtered subset; the minus cannot move past the lead.
        let event = ui.paste_text("-3x").unwrap().unwrap();
        assert_eq!(event.text, "123");
        assert_eq!(ui.take_text_event(), Some(event));
        // Selection replacement also filters (IME/replace_selected path).
        ui.select_all_text();
        let event = ui.replace_selected_text(owner, "4.5").unwrap().unwrap();
        assert_eq!(event.text, "45");
        // Accessibility full replacement filters too and queues its event.
        let event = ui.replace_text(owner, " 7a ").unwrap().unwrap();
        assert_eq!(event.text, "7");
        assert_eq!(ui.take_text_event(), Some(event));
        assert!(ui.replace_text(owner, "abc").unwrap().is_none());
        assert!(ui.take_text_event().is_none());
        assert_eq!(ui.text_value(owner), Some("7"));
        // An empty replacement still clears the field.
        let event = ui.replace_text(owner, "").unwrap().unwrap();
        assert_eq!(event.text, "");
        assert_eq!(event.cursor, 0);
    }

    #[test]
    fn runtime_filter_matches_each_content_type() {
        let (_s, owner, mut ui) = runtime_for(UiTextInputContentType::Alphanumeric, "", 64);
        assert_eq!(ui.insert_text("a1-_ 猫!?").unwrap().unwrap().text, "a1猫");
        assert!(ui.insert_text("!").unwrap().is_none());
        assert_eq!(ui.text_value(owner), Some("a1猫"));

        let (_s, owner, mut ui) = runtime_for(UiTextInputContentType::Name, "", 64);
        assert_eq!(
            ui.insert_text("O'Neil-Jones 3.0_猫!@")
                .unwrap()
                .unwrap()
                .text,
            "O'Neil-Jones 3.0_猫"
        );
        assert!(ui.insert_text("@").unwrap().is_none());
        assert_eq!(ui.text_value(owner), Some("O'Neil-Jones 3.0_猫"));

        let (_s, owner, mut ui) = runtime_for(UiTextInputContentType::EmailAddress, "", 64);
        assert_eq!(ui.insert_text("a@@b.c ").unwrap().unwrap().text, "a@b.c");
        assert!(ui.insert_text("@").unwrap().is_none());
        let event = ui.replace_text(owner, "x y@z").unwrap().unwrap();
        assert_eq!(event.text, "xy@z");
        assert_eq!(ui.text_value(owner), Some("xy@z"));

        let (_s, owner, mut ui) = runtime_for(UiTextInputContentType::DecimalNumber, "", 64);
        assert_eq!(ui.insert_text("12,5").unwrap().unwrap().text, "12.5");
        assert_eq!(ui.paste_text(".6").unwrap().unwrap().text, "12.56");
        assert_eq!(ui.text_value(owner), Some("12.56"));

        let (_s, owner, mut ui) = runtime_for(UiTextInputContentType::Standard, "", 64);
        assert_eq!(
            ui.insert_text("a1-_ 猫!@").unwrap().unwrap().text,
            "a1-_ 猫!@"
        );
        assert_eq!(ui.text_value(owner), Some("a1-_ 猫!@"));

        let (_s, owner, mut ui) = runtime_for(UiTextInputContentType::Password, "", 64);
        assert_eq!(
            ui.insert_text("a1-_ 猫!@").unwrap().unwrap().text,
            "a1-_ 猫!@"
        );
        assert_eq!(ui.text_value(owner), Some("a1-_ 猫!@"));
    }

    #[test]
    fn rejected_only_edit_keeps_selection_and_undo_redo_are_unaffected() {
        let (_scene, owner, mut ui) = runtime_for(UiTextInputContentType::IntegerNumber, "12", 16);
        ui.select_all_text();
        assert_eq!(ui.text_selection(owner), Some((0, 2)));
        assert!(ui.replace_selected_text(owner, "abc").unwrap().is_none());
        assert!(ui.take_text_event().is_none());
        assert_eq!(ui.text_value(owner), Some("12"));
        assert_eq!(ui.text_selection(owner), Some((0, 2)));

        let event = ui.insert_text("-").unwrap().unwrap();
        assert_eq!(event.text, "-");
        assert_eq!(event.cursor, 1);
        assert_eq!(event.selection, None);
        let undone = ui.undo_text().unwrap();
        assert_eq!(undone.text, "12");
        assert_eq!(undone.selection, Some((0, 2)));
        let redone = ui.redo_text().unwrap();
        assert_eq!(redone.text, "-");
        // Deletion is not filtered: removing the minus leaves an empty value.
        ui.set_text_selection(owner, 1, 1);
        assert_eq!(ui.backspace_text().unwrap().text, "");
        assert_eq!(ui.undo_text().unwrap().text, "-");
        assert_eq!(ui.text_value(owner), Some("-"));
        // Deleting the minus and other deletion paths remain available too.
        ui.set_text_selection(owner, 1, 1);
        assert!(
            ui.insert_text("-").unwrap().is_none(),
            "second minus rejected"
        );
        ui.set_text_selection(owner, 1, 1);
        assert_eq!(ui.backspace_text().unwrap().text, "");
        assert_eq!(ui.undo_text().unwrap().text, "-");
        assert_eq!(ui.delete_text(), None, "nothing after the minus");
        assert_eq!(ui.text_value(owner), Some("-"));
        assert!(ui.undo_text().is_some());
        assert_eq!(ui.text_value(owner), Some("12"));
        assert!(ui.undo_text().is_none(), "history is fully unwound");
    }

    #[test]
    fn filtered_byte_budget_applies_to_the_stored_raw_value() {
        // Raw paste is over budget but its filtered subset fits: accept it.
        let (_scene, owner, mut ui) = runtime_for(UiTextInputContentType::IntegerNumber, "", 3);
        let event = ui.paste_text("a1b2c3").unwrap().unwrap();
        assert_eq!(event.text, "123");
        assert_eq!(ui.text_value(owner), Some("123"));
        // Filtered result over budget is still rejected without partial writes.
        assert!(ui.paste_text("4").is_err());
        assert_eq!(ui.text_value(owner), Some("123"));
        assert!(ui.insert_text("x").unwrap().is_none());
        assert_eq!(ui.text_value(owner), Some("123"));
        assert!(ui.replace_text(owner, "a1234b").is_err());
        assert_eq!(ui.text_value(owner), Some("123"));
        let event = ui.replace_text(owner, "a12b").unwrap().unwrap();
        assert_eq!(event.text, "12");

        // Password masking does not bypass the raw byte budget: "ab猫" is five
        // UTF-8 bytes even though its masked display is three characters.
        let (_scene, owner, mut ui) = runtime_for(UiTextInputContentType::Password, "", 4);
        assert!(ui.insert_text("ab猫").is_err());
        assert_eq!(ui.text_value(owner), Some(""));
        assert_eq!(ui.insert_text("ab").unwrap().unwrap().text, "ab");
        assert!(ui.insert_text("猫").is_err());
        assert_eq!(ui.text_value(owner), Some("ab"));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("**"));
        assert_eq!(ui.insert_text("c").unwrap().unwrap().text, "abc");
        assert_eq!(ui.insert_text("d").unwrap().unwrap().text, "abcd");
        assert!(ui.insert_text("e").is_err());
        assert_eq!(ui.text_value(owner), Some("abcd"));

        // Decimal replacement filters before checking the byte budget.
        let (_scene, owner, mut ui) = runtime_for(UiTextInputContentType::DecimalNumber, "", 4);
        let event = ui.paste_text("1.2.3").unwrap().unwrap();
        assert_eq!(event.text, "1.23");
        assert_eq!(ui.text_value(owner), Some("1.23"));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test covers password mask, standard text, overlay and placeholder policy"
    )]
    fn password_display_masks_snapshot_and_keeps_placeholder_unmasked() {
        let (scene, owner) = field_scene(
            UiTextInputContentType::Password,
            "S3cr3t猫",
            32,
            Some("Enter password"),
            false,
        );
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert_eq!(ui.text_value(owner), Some("S3cr3t猫"));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("*******"));
        assert_eq!(
            ui.text_input_display_value(owner).as_deref(),
            Some("*******")
        );
        assert!(!ui.text_input_placeholder_active(owner));
        let snapshot = ui.snapshot_with_text().unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "*******");
        assert_eq!(
            element.text_input.as_ref().unwrap().text,
            "S3cr3t猫",
            "snapshot text_input.text keeps the raw runtime value"
        );
        assert_eq!(
            element.text_input.as_ref().unwrap().content_type,
            UiTextInputContentType::Password
        );
        assert!(!element.text_input_placeholder_active);
        // The overlay must be painted even though runtime text equals the
        // authored text: its display text differs because of masking.
        let overlay = ui.text_overlay_snapshot().unwrap();
        assert_eq!(overlay.elements.len(), 1);
        assert_eq!(
            overlay.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "*******"
        );
        assert_eq!(
            overlay.elements[0].text_input.as_ref().unwrap().text,
            "S3cr3t猫"
        );

        // Non-password fields keep displaying their raw runtime value.
        let (standard_scene, standard_owner) = field_scene(
            UiTextInputContentType::Standard,
            "S3cr3t猫",
            32,
            None,
            false,
        );
        let mut standard_ui = SceneUiRuntime::new(1);
        standard_ui.refresh(&standard_scene, VIEWPORT).unwrap();
        assert_eq!(
            standard_ui.text_input_display(standard_owner).as_deref(),
            Some("S3cr3t猫")
        );
        assert_eq!(
            standard_ui.snapshot_with_text().unwrap().elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "S3cr3t猫"
        );

        // Placeholder logic is unchanged: an empty unfocused password field
        // paints its literal placeholder (never masked), focusing hides it.
        let (empty_scene, empty_owner) = field_scene(
            UiTextInputContentType::Password,
            "",
            32,
            Some("Enter password"),
            false,
        );
        let mut empty_ui = SceneUiRuntime::new(1);
        empty_ui.refresh(&empty_scene, VIEWPORT).unwrap();
        assert!(empty_ui.text_input_placeholder_active(empty_owner));
        assert_eq!(
            empty_ui.text_input_display(empty_owner).as_deref(),
            Some("Enter password")
        );
        let placeholder_snapshot = empty_ui.snapshot_with_text().unwrap();
        assert!(placeholder_snapshot.elements[0].text_input_placeholder_active);
        let label = placeholder_snapshot.elements[0]
            .descriptor
            .text
            .as_ref()
            .unwrap();
        assert_eq!(label.content, "Enter password");
        assert_eq!(label.color, DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR);
        assert_eq!(
            placeholder_snapshot.elements[0]
                .text_input
                .as_ref()
                .unwrap()
                .text,
            ""
        );
        empty_ui.focus_text(Some(empty_owner));
        assert_eq!(
            empty_ui.text_input_display(empty_owner).as_deref(),
            Some("")
        );
        empty_ui.insert_text("ab").unwrap();
        assert_eq!(
            empty_ui.text_input_display(empty_owner).as_deref(),
            Some("**")
        );
        assert_eq!(empty_ui.text_value(empty_owner), Some("ab"));
        empty_ui.focus_text(None);
        assert_eq!(
            empty_ui.text_input_display(empty_owner).as_deref(),
            Some("**")
        );
        assert_eq!(
            empty_ui.snapshot_with_text().unwrap().elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "**"
        );
    }

    #[test]
    fn password_raw_value_events_copy_and_history_stay_raw() {
        let (_scene, owner, mut ui) = runtime_for(UiTextInputContentType::Password, "S3cr3t猫", 32);
        ui.set_text_selection(owner, 0, 2);
        assert_eq!(ui.copy_text().as_deref(), Some("S3"));
        let (cut, event) = ui.cut_text().unwrap().unwrap();
        assert_eq!(cut, "S3");
        assert_eq!(event.text, "cr3t猫");
        assert_eq!(ui.text_value(owner), Some("cr3t猫"));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("*****"));
        let event = ui.insert_text("ab").unwrap().unwrap();
        assert_eq!(event.text, "abcr3t猫");
        assert_eq!(event.cursor, 2);
        assert_eq!(event.selection, None);
        ui.select_all_text();
        assert_eq!(ui.copy_text().as_deref(), Some("abcr3t猫"));
        assert_eq!(ui.undo_text().unwrap().text, "cr3t猫");
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("*****"));
    }

    #[test]
    fn password_display_cursors_map_raw_byte_offsets() {
        let (scene, owner) = field_scene(UiTextInputContentType::Password, "a猫b", 32, None, false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        assert_eq!(ui.text_cursor(owner), Some(5));
        assert_eq!(ui.focused_text_cursor(), Some((owner, 5)));
        assert_eq!(ui.text_input_display_cursor(owner), Some(3));
        assert_eq!(ui.text_input_display_selection(owner), None);
        assert!(ui.set_text_selection(owner, 1, 4));
        assert_eq!(ui.text_selection(owner), Some((1, 4)));
        assert_eq!(ui.text_cursor(owner), Some(4));
        assert_eq!(ui.focused_text_cursor(), Some((owner, 4)));
        assert_eq!(ui.text_input_display_cursor(owner), Some(2));
        assert_eq!(ui.text_input_display_selection(owner), Some((1, 2)));
        assert_eq!(ui.focused_text_display_cursor(), Some((owner, 2)));
        assert_eq!(ui.text_input_raw_cursor(owner, 1), Some(1));
        assert_eq!(ui.text_input_raw_cursor(owner, 2), Some(4));
        assert_eq!(ui.text_input_raw_cursor(owner, 3), Some(5));
        assert_eq!(ui.text_input_raw_cursor(owner, 99), Some(5));

        let (_scene, owner, ui) = runtime_for(UiTextInputContentType::Standard, "a猫b", 32);
        assert_eq!(ui.focused_text_display_cursor(), Some((owner, 5)));
        assert_eq!(ui.text_input_display_selection(owner), None);
        assert_eq!(ui.text_input_raw_cursor(owner, 4), Some(4));
        assert_eq!(ui.text_input_raw_cursor(owner, 2), None);
    }

    #[test]
    fn clicked_text_caret_maps_masked_display_boundaries_to_raw_bytes() {
        let (_scene, owner, mut ui) = runtime_for(UiTextInputContentType::Password, "a猫b", 32);
        // Fallback logical layout reads the masked display text.
        assert_eq!(ui.clicked_text_caret(owner, [0.0, 10.0]), Some(0));
        assert_eq!(ui.clicked_text_caret(owner, [200.0, 10.0]), Some(5));
        // Published glyph boundaries are display byte offsets and map back.
        ui.set_text_caret_layout(
            owner,
            TextCaretLayout {
                origin_x: 0.0,
                advance: 30.0,
                clip: [0.0, 0.0, 200.0, 100.0],
                boundaries: vec![(0, 0.0), (1, 10.0), (2, 20.0), (3, 30.0)],
                text_len: 3,
                lines: Vec::new(),
            },
        );
        assert_eq!(ui.clicked_text_caret(owner, [9.0, 10.0]), Some(1));
        assert_eq!(ui.clicked_text_caret(owner, [19.0, 10.0]), Some(4));
        assert_eq!(ui.clicked_text_caret(owner, [30.0, 10.0]), Some(5));

        // Standard fields keep the legacy raw byte mapping.
        let (_s, standard, mut standard_ui) =
            runtime_for(UiTextInputContentType::Standard, "a猫b", 32);
        standard_ui.set_text_caret_layout(
            standard,
            TextCaretLayout {
                origin_x: 0.0,
                advance: 50.0,
                clip: [0.0, 0.0, 200.0, 100.0],
                boundaries: vec![(0, 0.0), (1, 10.0), (4, 20.0), (5, 30.0)],
                text_len: 5,
                lines: Vec::new(),
            },
        );
        assert_eq!(
            standard_ui.clicked_text_caret(standard, [19.0, 10.0]),
            Some(4)
        );
        assert_eq!(
            standard_ui.clicked_text_caret(standard, [30.0, 10.0]),
            Some(5)
        );
    }

    #[test]
    fn password_accessibility_value_is_masked_and_standard_is_raw() {
        let (scene, owner) = field_scene(
            UiTextInputContentType::Password,
            "S3cr3t猫",
            32,
            None,
            false,
        );
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        let snapshot = ui.snapshot_with_text().unwrap();
        let tree = snapshot.accessibility_tree();
        let field = tree.iter().find(|node| node.owner == owner).unwrap();
        assert_eq!(field.label, "");
        assert_eq!(field.text_content.as_deref(), Some("*******"));
        let update = snapshot.accesskit_tree_update();
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, node)| node.value() == Some("*******")),
            "AccessKit value must be masked"
        );
        assert!(
            update
                .nodes
                .iter()
                .all(|(_, node)| node.value().is_none_or(|value| !value.contains("S3"))),
            "raw password text must never reach the accessibility tree"
        );
        // Extraction (authored snapshot) masks the same way.
        let extracted = extract_scene_ui(&scene, VIEWPORT, 1).unwrap();
        assert_eq!(
            extracted.accessibility_tree()[0].text_content.as_deref(),
            Some("*******")
        );
        // Placeholder is still not exposed as the editable value.
        let (empty_scene, _empty_owner) = field_scene(
            UiTextInputContentType::Password,
            "",
            32,
            Some("Enter password"),
            false,
        );
        let mut empty_ui = SceneUiRuntime::new(1);
        empty_ui.refresh(&empty_scene, VIEWPORT).unwrap();
        assert_eq!(
            empty_ui.snapshot_with_text().unwrap().accessibility_tree()[0]
                .text_content
                .as_deref(),
            Some("")
        );

        let (_s, _standard, standard_ui) =
            runtime_for(UiTextInputContentType::Standard, "S3cr3t猫", 32);
        assert_eq!(
            standard_ui
                .snapshot_with_text()
                .unwrap()
                .accessibility_tree()[0]
                .text_content
                .as_deref(),
            Some("S3cr3t猫")
        );
    }

    #[test]
    fn checkpoint_roundtrip_preserves_content_type_and_masks_restored_password() {
        let (scene, owner) = field_scene(
            UiTextInputContentType::Password,
            "pw",
            32,
            Some("Enter password"),
            false,
        );
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        ui.insert_text("猫").unwrap();
        assert_eq!(ui.text_value(owner), Some("pw猫"));
        let id = ObjectId("field".into());
        let saved = ui.checkpoint(|_| Some(id.clone()), 100_000).unwrap();
        let json = saved.to_json(100_000).unwrap();
        assert!(json.contains(r#""content_type":"password""#), "{json}");
        let loaded = SceneUiCheckpoint::from_json(&json, 100_000).unwrap();
        let restored = loaded.prepare(&scene, |_| Some(owner), 1, 100_000).unwrap();
        assert_eq!(restored.snapshot(), ui.snapshot());
        assert_eq!(restored.text_value(owner), Some("pw猫"));
        assert_eq!(restored.text_input_display(owner).as_deref(), Some("***"));
        assert_eq!(
            restored.snapshot_with_text().unwrap().elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "***"
        );
        assert_eq!(
            restored.snapshot().unwrap().elements[0]
                .text_input
                .as_ref()
                .unwrap()
                .content_type,
            UiTextInputContentType::Password
        );

        // Standard checkpoints stay legacy-shaped and restore the default.
        let (standard_scene, standard_owner) =
            field_scene(UiTextInputContentType::Standard, "plain", 32, None, false);
        let mut standard_ui = SceneUiRuntime::new(1);
        standard_ui.refresh(&standard_scene, VIEWPORT).unwrap();
        let saved = standard_ui
            .checkpoint(|_| Some(id.clone()), 100_000)
            .unwrap();
        let json = saved.to_json(100_000).unwrap();
        assert!(!json.contains("content_type"), "{json}");
        let loaded = SceneUiCheckpoint::from_json(&json, 100_000).unwrap();
        let restored = loaded
            .prepare(&standard_scene, |_| Some(standard_owner), 1, 100_000)
            .unwrap();
        assert_eq!(restored.text_value(standard_owner), Some("plain"));
        assert_eq!(
            restored.snapshot().unwrap().elements[0]
                .text_input
                .as_ref()
                .unwrap()
                .content_type,
            UiTextInputContentType::Standard
        );
    }

    #[test]
    fn read_only_content_type_field_still_masks_and_blocks_every_edit() {
        let (scene, owner) = field_scene(UiTextInputContentType::Password, "pw", 16, None, true);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        assert!(ui.insert_text("x").unwrap().is_none());
        assert!(ui.replace_selected_text(owner, "x").unwrap().is_none());
        assert!(ui.replace_text(owner, "abc").unwrap().is_none());
        assert!(ui.paste_text("x").unwrap().is_none());
        assert!(ui.cut_text().unwrap().is_none());
        assert!(ui.backspace_text().is_none());
        assert!(ui.undo_text().is_none());
        assert_eq!(ui.text_value(owner), Some("pw"));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("**"));
        assert_eq!(
            ui.snapshot_with_text().unwrap().accessibility_tree()[0]
                .text_content
                .as_deref(),
            Some("**")
        );
        // Focus, selection and copy remain available and stay raw.
        assert!(ui.set_text_selection(owner, 0, 1));
        assert_eq!(ui.copy_text().as_deref(), Some("p"));
        assert_eq!(ui.text_selection(owner), Some((0, 1)));
        assert_eq!(ui.text_input_display_selection(owner), Some((0, 1)));
    }

    #[test]
    fn content_type_refresh_does_not_rewrite_existing_text_and_filters_new_edits() {
        let (mut scene, owner) =
            field_scene(UiTextInputContentType::Standard, "a1!", 16, None, false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        assert_eq!(ui.insert_text("b").unwrap().unwrap().text, "a1!b");
        scene
            .component_mut::<UiTextInput>(owner)
            .unwrap()
            .unwrap()
            .content_type = UiTextInputContentType::Alphanumeric;
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        assert_eq!(
            ui.text_value(owner),
            Some("a1!b"),
            "switching content_type never retroactively rewrites stored text"
        );
        assert!(ui.insert_text("@").unwrap().is_none());
        assert_eq!(ui.insert_text("2").unwrap().unwrap().text, "a1!b2");
        scene
            .component_mut::<UiTextInput>(owner)
            .unwrap()
            .unwrap()
            .content_type = UiTextInputContentType::Password;
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert_eq!(ui.text_value(owner), Some("a1!b2"));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("*****"));
        assert_eq!(
            ui.snapshot_with_text().unwrap().elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "*****"
        );
    }
}

#[cfg(test)]
mod character_limit_tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::{SceneUiCheckpoint, UiText, UiTextInput, UiTextInputContentType, extract_scene_ui};
    use voxy_scene::{ObjectId, SceneGraph, Transform};

    const VIEWPORT: [f32; 2] = [200.0, 100.0];

    fn limited_scene(
        kind: UiTextInputContentType,
        text: &str,
        max_bytes: usize,
        character_limit: Option<u32>,
        read_only: bool,
    ) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut ui = element(None);
        ui.origin = [0.0, 0.0];
        ui.size = [1.0, 1.0];
        ui.text = Some(UiText {
            font: "interface".into(),
            content: text.into(),
            size: 20.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, ui).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: text.into(),
                    max_bytes,
                    read_only,
                    content_type: kind,
                    character_limit,
                    ..Default::default()
                },
            )
            .unwrap();
        (scene, owner)
    }

    fn limited_runtime(
        kind: UiTextInputContentType,
        text: &str,
        max_bytes: usize,
        character_limit: u32,
    ) -> (SceneGraph, NodeId, SceneUiRuntime) {
        let (scene, owner) = limited_scene(kind, text, max_bytes, Some(character_limit), false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        (scene, owner, ui)
    }

    #[test]
    fn character_limit_truncates_typing_paste_ime_and_programmatic_replacements() {
        let (_scene, owner, mut ui) = limited_runtime(UiTextInputContentType::Standard, "", 64, 3);
        let event = ui.insert_text("ab").unwrap().unwrap();
        assert_eq!(event.text, "ab");
        assert_eq!(event.cursor, 2);
        assert_eq!(event.selection, None);
        let event = ui.insert_text("cdef").unwrap().unwrap();
        assert_eq!(
            event.text, "abc",
            "accepted insertion is truncated to the budget"
        );
        assert_eq!(event.cursor, 3);
        assert!(
            ui.insert_text("g").unwrap().is_none(),
            "full field is a no-op"
        );
        assert_eq!(ui.text_value(owner), Some("abc"));
        assert!(ui.take_text_event().is_none());
        assert!(ui.paste_text("12").unwrap().is_none());
        assert!(ui.take_text_event().is_none());

        // Selection replacement only accepts what fits after removing the range.
        assert!(ui.set_text_selection(owner, 1, 3));
        let event = ui.replace_selected_text(owner, "猫😊z").unwrap().unwrap();
        assert_eq!(event.text, "a猫😊");
        assert_eq!(event.cursor, 1 + "猫😊".len());
        assert_eq!(event.selection, None);
        // Paste replacing the leading scalar: room = 3 - 2 retained = 1.
        assert!(ui.set_text_selection(owner, 0, 1));
        let event = ui.paste_text("XY").unwrap().unwrap();
        assert_eq!(event.text, "X猫😊");
        assert_eq!(ui.take_text_event(), Some(event));
        // IME commits use the same focused insertion path.
        assert!(ui.set_text_selection(owner, 1, 1 + "猫".len()));
        let event = ui.insert_text("q猫").unwrap().unwrap();
        assert_eq!(event.text, "Xq😊");
        // Accessibility full replacement truncates from the start.
        let event = ui.replace_text(owner, "abcdef").unwrap().unwrap();
        assert_eq!(event.text, "abc");
        assert_eq!(event.cursor, 3);
        assert_eq!(ui.take_text_event(), Some(event));
        // A full replacement does not retain the old value, so a one-scalar
        // value fits even though the previous text was at the limit.
        let event = ui.replace_text(owner, "z").unwrap().unwrap();
        assert_eq!(event.text, "z");
        assert_eq!(ui.take_text_event(), Some(event));
        let event = ui.replace_text(owner, "").unwrap().unwrap();
        assert_eq!(event.text, "");
        assert_eq!(event.cursor, 0);
    }

    #[test]
    fn character_limit_filters_content_first_and_preserves_rejected_only_noops() {
        let (_scene, owner, mut ui) =
            limited_runtime(UiTextInputContentType::IntegerNumber, "", 3, 2);
        // Leading rejected letters never consume the scalar budget.
        let event = ui.paste_text("a1b2c3").unwrap().unwrap();
        assert_eq!(event.text, "12");
        assert_eq!(ui.take_text_event(), Some(event));
        assert!(ui.insert_text("3").unwrap().is_none());
        assert!(ui.paste_text("9").unwrap().is_none());
        assert!(ui.take_text_event().is_none());
        assert_eq!(ui.text_value(owner), Some("12"));

        ui.select_all_text();
        assert_eq!(ui.text_selection(owner), Some((0, 2)));
        assert!(ui.replace_selected_text(owner, "abc").unwrap().is_none());
        assert_eq!(ui.text_selection(owner), Some((0, 2)));
        assert!(ui.take_text_event().is_none());
        assert_eq!(ui.text_value(owner), Some("12"));
        let event = ui.replace_selected_text(owner, "x7y8z9").unwrap().unwrap();
        assert_eq!(
            event.text, "78",
            "selection frees the budget; content filter runs first"
        );
        assert_eq!(event.cursor, 2);
        assert_eq!(event.selection, None);
        // A filtered-empty full replacement is a silent no-op as well.
        assert!(ui.replace_text(owner, "abc").unwrap().is_none());
        assert!(ui.take_text_event().is_none());
        assert_eq!(ui.text_value(owner), Some("78"));

        let (_scene, owner, mut ui) =
            limited_runtime(UiTextInputContentType::DecimalNumber, "", 8, 2);
        let event = ui.insert_text("1,5x").unwrap().unwrap();
        assert_eq!(
            event.text, "1.",
            "comma normalization happens before truncation"
        );
        assert_eq!(ui.text_value(owner), Some("1."));
    }

    #[test]
    fn character_limit_and_max_bytes_are_both_enforced() {
        // The scalar clamp runs first, then the raw UTF-8 byte budget still
        // rejects an over-budget result without partial writes.
        let (_scene, owner, mut ui) = limited_runtime(UiTextInputContentType::Standard, "", 4, 5);
        assert!(ui.insert_text("abcdef").is_err());
        assert_eq!(ui.text_value(owner), Some(""));
        let event = ui.insert_text("abc").unwrap().unwrap();
        assert_eq!(event.text, "abc");
        let event = ui.insert_text("d").unwrap().unwrap();
        assert_eq!(event.text, "abcd", "4 scalars = 4 bytes fit both limits");
        assert!(ui.insert_text("e").is_err(), "5 bytes over max_bytes=4");
        assert_eq!(ui.text_value(owner), Some("abcd"));

        // Multi-byte scalars count once for character_limit but by UTF-8 bytes
        // for max_bytes.
        let (_scene, owner, mut ui) = limited_runtime(UiTextInputContentType::Standard, "", 32, 2);
        let event = ui.insert_text("猫😊").unwrap().unwrap();
        assert_eq!(event.text, "猫😊");
        assert!(ui.insert_text("x").unwrap().is_none(), "scalar budget full");
        assert!(ui.insert_text("猫").unwrap().is_none());
        assert_eq!(ui.text_value(owner), Some("猫😊"));

        let (_scene, owner, mut ui) = limited_runtime(UiTextInputContentType::Standard, "", 3, 8);
        let event = ui.insert_text("猫").unwrap().unwrap();
        assert_eq!(event.text, "猫");
        assert!(
            ui.insert_text("a").is_err(),
            "3 one-byte scalars would be 4 bytes over max_bytes=3"
        );
        assert_eq!(ui.text_value(owner), Some("猫"));

        // Replacing a selection frees bytes before both limits are applied.
        let (_scene, owner, mut ui) =
            limited_runtime(UiTextInputContentType::Standard, "abcd", 4, 4);
        assert!(ui.set_text_selection(owner, 0, 2));
        assert!(
            ui.insert_text("猫").is_err(),
            "retained cd (2) + 猫 (3) > 4"
        );
        let event = ui.insert_text("a").unwrap().unwrap();
        assert_eq!(event.text, "acd");
    }

    #[test]
    fn character_limit_rejected_only_keeps_selection_and_undo_redo_respect_limit() {
        let (_scene, owner, mut ui) =
            limited_runtime(UiTextInputContentType::Standard, "ab", 16, 2);
        assert!(
            ui.insert_text("c").unwrap().is_none(),
            "no scalar budget left"
        );
        assert_eq!(ui.text_value(owner), Some("ab"));
        assert!(ui.take_text_event().is_none());
        ui.select_all_text();
        let event = ui.insert_text("wxyz").unwrap().unwrap();
        assert_eq!(event.text, "wx");
        assert_eq!(event.selection, None);
        assert_eq!(event.cursor, 2);
        let undone = ui.undo_text().unwrap();
        assert_eq!(undone.text, "ab");
        assert_eq!(undone.selection, Some((0, 2)));
        assert_eq!(ui.redo_text().unwrap().text, "wx");

        // Deletion is unfiltered; undo/redo snapshots all stay within the limit.
        assert!(ui.set_text_selection(owner, 2, 2));
        assert_eq!(ui.backspace_text().unwrap().text, "w");
        let event = ui.insert_text("yz").unwrap().unwrap();
        assert_eq!(event.text, "wy", "only one scalar fits after the deletion");
        assert_eq!(ui.undo_text().unwrap().text, "w");
        assert_eq!(ui.undo_text().unwrap().text, "wx");
        let undone = ui.undo_text().unwrap();
        assert_eq!(undone.text, "ab");
        assert_eq!(undone.selection, Some((0, 2)));
        assert!(ui.undo_text().is_none(), "history fully unwound");
        assert_eq!(ui.redo_text().unwrap().text, "wx");
        assert_eq!(ui.redo_text().unwrap().text, "w");
        assert_eq!(ui.redo_text().unwrap().text, "wy");
        assert!(ui.redo_text().is_none());

        // A content-rejected-only selection replacement is also a no-op that
        // keeps the selection.
        let (_scene, owner, mut ui) =
            limited_runtime(UiTextInputContentType::IntegerNumber, "12", 16, 2);
        ui.select_all_text();
        assert!(ui.replace_selected_text(owner, "abc").unwrap().is_none());
        assert_eq!(ui.text_selection(owner), Some((0, 2)));
        assert_eq!(ui.text_value(owner), Some("12"));
    }

    #[test]
    fn refreshed_character_limit_applies_to_edits_and_history() {
        let (mut scene, owner) =
            limited_scene(UiTextInputContentType::Standard, "x", 64, Some(7), false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        ui.insert_text("yz").unwrap();
        ui.insert_text("abc").unwrap();
        assert_eq!(ui.text_value(owner), Some("xyzabc"));
        for _ in 0..3 {
            ui.backspace_text().unwrap();
        }
        assert_eq!(ui.text_value(owner), Some("xyz"));
        scene
            .component_mut::<UiTextInput>(owner)
            .unwrap()
            .unwrap()
            .character_limit = Some(3);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert_eq!(ui.text_value(owner), Some("xyz"));
        assert!(
            ui.replace_selected_text(owner, "a").unwrap().is_none(),
            "the refreshed scalar limit leaves no insertion room"
        );
        assert!(ui.take_text_event().is_none());
        let event = ui.replace_text(owner, "long").unwrap().unwrap();
        assert_eq!(event.text, "lon");
        // Undo/redo snapshots over the new limit were dropped, mirroring
        // max_bytes history pruning.
        assert_eq!(ui.undo_text().unwrap().text, "xyz");
        assert_eq!(ui.undo_text().unwrap().text, "x");
        assert!(ui.undo_text().is_none());
        assert_eq!(ui.redo_text().unwrap().text, "xyz");
    }

    #[test]
    fn shrinking_character_limit_resets_runtime_text_to_the_authored_value() {
        let (mut scene, owner) =
            limited_scene(UiTextInputContentType::Standard, "ab", 64, Some(8), false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        ui.insert_text("cdef").unwrap();
        assert_eq!(ui.text_value(owner), Some("abcdef"));
        scene
            .component_mut::<UiTextInput>(owner)
            .unwrap()
            .unwrap()
            .character_limit = Some(3);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert_eq!(
            ui.text_value(owner),
            Some("ab"),
            "runtime text over a shrunk scalar limit falls back to the authored value"
        );
        assert!(ui.insert_text("c").unwrap().is_some());
        assert_eq!(ui.text_value(owner), Some("abc"));
    }

    #[test]
    fn character_limit_password_mask_read_only_and_changed_only_events() {
        let (_scene, owner, mut ui) = limited_runtime(UiTextInputContentType::Password, "", 16, 2);
        let event = ui.insert_text("a猫b").unwrap().unwrap();
        assert_eq!(event.text, "a猫", "two scalars, four raw UTF-8 bytes");
        assert_eq!(event.cursor, "a猫".len());
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("**"));
        assert_eq!(ui.text_input_display_cursor(owner), Some(2));
        assert!(ui.insert_text("x").unwrap().is_none());
        assert_eq!(ui.text_value(owner), Some("a猫"));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("**"));
        let snapshot = ui.snapshot_with_text().unwrap();
        assert_eq!(
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "**"
        );
        assert_eq!(
            snapshot.elements[0]
                .text_input
                .as_ref()
                .unwrap()
                .character_limit,
            Some(2)
        );
        ui.select_all_text();
        let event = ui.replace_selected_text(owner, "猫😊z").unwrap().unwrap();
        assert_eq!(event.text, "猫😊");
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("**"));
        assert_eq!(ui.undo_text().unwrap().text, "a猫");
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("**"));
        assert_eq!(ui.redo_text().unwrap().text, "猫😊");

        // Read-only still blocks every edit path before any truncation.
        let (scene, owner) =
            limited_scene(UiTextInputContentType::Password, "pw", 16, Some(3), true);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        assert!(ui.insert_text("x").unwrap().is_none());
        assert!(ui.replace_selected_text(owner, "x").unwrap().is_none());
        assert!(ui.replace_text(owner, "abc").unwrap().is_none());
        assert!(ui.paste_text("x").unwrap().is_none());
        assert_eq!(ui.text_value(owner), Some("pw"));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("**"));
    }

    #[test]
    fn checkpoint_roundtrip_preserves_character_limit_and_rejects_tampering() {
        let (scene, owner) =
            limited_scene(UiTextInputContentType::Standard, "", 32, Some(3), false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        ui.insert_text("a猫bcd").unwrap();
        assert_eq!(ui.text_value(owner), Some("a猫b"));
        let id = ObjectId("limited".into());
        let saved = ui.checkpoint(|_| Some(id.clone()), 100_000).unwrap();
        let json = saved.to_json(100_000).unwrap();
        assert!(json.contains(r#""character_limit":3"#), "{json}");
        let loaded = SceneUiCheckpoint::from_json(&json, 100_000).unwrap();
        let mut restored = loaded.prepare(&scene, |_| Some(owner), 1, 100_000).unwrap();
        assert_eq!(restored.text_value(owner), Some("a猫b"));
        assert_eq!(
            restored.snapshot().unwrap().elements[0]
                .text_input
                .as_ref()
                .unwrap()
                .character_limit,
            Some(3)
        );
        restored.focus_text(Some(owner));
        assert!(restored.insert_text("x").unwrap().is_none());
        restored.backspace_text().unwrap();
        assert_eq!(restored.text_value(owner), Some("a猫"));
        let event = restored.insert_text("😊").unwrap().unwrap();
        assert_eq!(event.text, "a猫😊");
        assert_eq!(restored.text_value(owner), Some("a猫😊"));

        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        for limit in [0, 4097] {
            let mut tampered = value.clone();
            tampered["elements"][0]["text_input"]["character_limit"] = serde_json::json!(limit);
            let parsed = SceneUiCheckpoint::from_json(&tampered.to_string(), 100_000)
                .expect("bounds are semantic checkpoint validation");
            assert!(
                parsed.prepare(&scene, |_| Some(owner), 1, 100_000).is_err(),
                "tampered character_limit={limit} must be rejected on restore"
            );
        }
        for bad in [
            serde_json::json!(-1),
            serde_json::json!("3"),
            serde_json::json!(3.5),
        ] {
            let mut tampered = value.clone();
            tampered["elements"][0]["text_input"]["character_limit"] = bad;
            assert!(
                SceneUiCheckpoint::from_json(&tampered.to_string(), 100_000).is_err(),
                "non-u32 character_limit must fail the checkpoint codec"
            );
        }
        // Runtime text tampering beyond the scalar limit is rejected.
        let mut tampered = value.clone();
        tampered["elements"][0]["text"] = serde_json::json!("abcd");
        let parsed = SceneUiCheckpoint::from_json(&tampered.to_string(), 100_000).unwrap();
        assert!(parsed.prepare(&scene, |_| Some(owner), 1, 100_000).is_err());
        // Authored descriptor text tampering beyond the scalar limit is rejected.
        let mut tampered = value.clone();
        tampered["elements"][0]["text_input"]["text"] = serde_json::json!("abcd");
        let parsed = SceneUiCheckpoint::from_json(&tampered.to_string(), 100_000).unwrap();
        assert!(parsed.prepare(&scene, |_| Some(owner), 1, 100_000).is_err());
        // Removing the optional field restores legacy unlimited behavior.
        let mut removed = value.clone();
        removed["elements"][0]["text_input"]
            .as_object_mut()
            .unwrap()
            .remove("character_limit");
        let parsed = SceneUiCheckpoint::from_json(&removed.to_string(), 100_000).unwrap();
        let mut unlimited = parsed.prepare(&scene, |_| Some(owner), 1, 100_000).unwrap();
        assert_eq!(
            unlimited.snapshot().unwrap().elements[0]
                .text_input
                .as_ref()
                .unwrap()
                .character_limit,
            None
        );
        unlimited.focus_text(Some(owner));
        assert_eq!(
            unlimited.insert_text("xyz").unwrap().unwrap().text,
            "a猫bxyz"
        );

        // Legacy checkpoints without the field stay legacy-shaped.
        let (plain_scene, plain_owner) =
            limited_scene(UiTextInputContentType::Standard, "plain", 32, None, false);
        let mut plain_ui = SceneUiRuntime::new(1);
        plain_ui.refresh(&plain_scene, VIEWPORT).unwrap();
        let plain_saved = plain_ui
            .checkpoint(|_| Some(id.clone()), 100_000)
            .unwrap()
            .to_json(100_000)
            .unwrap();
        assert!(!plain_saved.contains("character_limit"), "{plain_saved}");
        let loaded = SceneUiCheckpoint::from_json(&plain_saved, 100_000).unwrap();
        let restored = loaded
            .prepare(&plain_scene, |_| Some(plain_owner), 1, 100_000)
            .unwrap();
        assert_eq!(restored.text_value(plain_owner), Some("plain"));
    }

    #[test]
    fn character_limit_validation_rejects_bad_descriptors_on_extraction() {
        for limit in [0, 4097] {
            let (scene, _) =
                limited_scene(UiTextInputContentType::Standard, "", 16, Some(limit), false);
            assert!(
                extract_scene_ui(&scene, VIEWPORT, 1).is_err(),
                "extraction must reject character_limit={limit}"
            );
        }
        let (scene, _) =
            limited_scene(UiTextInputContentType::Standard, "猫😊", 16, Some(1), false);
        assert!(
            extract_scene_ui(&scene, VIEWPORT, 1).is_err(),
            "authored text over the scalar limit is invalid"
        );
        let (scene, _) =
            limited_scene(UiTextInputContentType::Standard, "猫😊", 16, Some(2), false);
        assert!(extract_scene_ui(&scene, VIEWPORT, 1).is_ok());
    }
}

#[cfg(test)]
mod multiline_edit_tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::{
        SceneUiCheckpoint, UiText, UiTextInput, UiTextInputContentType, UiTextInputLineType,
    };
    use voxy_scene::{ObjectId, SceneGraph, Transform};

    const VIEWPORT: [f32; 2] = [200.0, 100.0];

    fn multiline_scene(
        kind: UiTextInputContentType,
        line_type: UiTextInputLineType,
        text: &str,
        max_bytes: usize,
        character_limit: Option<u32>,
        read_only: bool,
    ) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut ui = element(None);
        ui.origin = [0.0, 0.0];
        ui.size = [1.0, 1.0];
        ui.text = Some(UiText {
            font: "interface".into(),
            content: text.into(),
            size: 20.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, ui).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: text.into(),
                    max_bytes,
                    character_limit,
                    content_type: kind,
                    line_type,
                    read_only,
                    ..Default::default()
                },
            )
            .unwrap();
        (scene, owner)
    }

    fn multiline_runtime(
        kind: UiTextInputContentType,
        line_type: UiTextInputLineType,
        text: &str,
        max_bytes: usize,
        character_limit: Option<u32>,
    ) -> (SceneGraph, NodeId, SceneUiRuntime) {
        let (scene, owner) =
            multiline_scene(kind, line_type, text, max_bytes, character_limit, false);
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        (scene, owner, ui)
    }

    #[test]
    fn enter_newline_accessors_and_insertion_for_each_line_type() {
        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Standard,
            UiTextInputLineType::MultiLineNewline,
            "ab",
            64,
            None,
        );
        assert_eq!(
            ui.text_input_line_type(owner),
            Some(UiTextInputLineType::MultiLineNewline)
        );
        assert_eq!(
            ui.focused_text_input_line_type(),
            Some(UiTextInputLineType::MultiLineNewline)
        );
        assert!(ui.focused_text_input_enter_inserts_newline());
        let event = ui.insert_text("\n").unwrap().unwrap();
        assert_eq!(event.owner, owner);
        assert_eq!(event.text, "ab\n");
        assert_eq!(event.cursor, 3);
        assert_eq!(event.selection, None);
        assert_eq!(ui.text_value(owner), Some("ab\n"));
        let event = ui.insert_text("cd").unwrap().unwrap();
        assert_eq!(event.text, "ab\ncd");
        assert_eq!(event.cursor, 5);

        let (_scene, _owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Standard,
            UiTextInputLineType::MultiLineSubmit,
            "ab",
            64,
            None,
        );
        assert_eq!(
            ui.focused_text_input_line_type(),
            Some(UiTextInputLineType::MultiLineSubmit)
        );
        assert!(!ui.focused_text_input_enter_inserts_newline());
        // Paste still accepts a line break in a multi_line_submit field; only
        // the Enter key keeps the submit/blur semantics.
        let event = ui.paste_text("x\ny").unwrap().unwrap();
        assert_eq!(event.text, "abx\ny");
        assert_eq!(event.cursor, 5);

        // Single-line text still rejects newline insertion exactly as before.
        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Standard,
            UiTextInputLineType::SingleLine,
            "ab",
            64,
            None,
        );
        assert_eq!(
            ui.text_input_line_type(owner),
            Some(UiTextInputLineType::SingleLine)
        );
        assert!(!ui.focused_text_input_enter_inserts_newline());
        assert!(ui.insert_text("\n").is_err());
        assert_eq!(ui.text_value(owner), Some("ab"));
    }

    #[test]
    fn multiline_enter_newline_is_filtered_clamped_and_byte_budgeted() {
        // Filtered content type rejects the newline as a silent no-op.
        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::IntegerNumber,
            UiTextInputLineType::MultiLineNewline,
            "12",
            64,
            None,
        );
        assert!(ui.insert_text("\n").unwrap().is_none());
        assert_eq!(ui.text_value(owner), Some("12"));

        // Password multiline strips newline input (authored text is untouched).
        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Password,
            UiTextInputLineType::MultiLineNewline,
            "ab",
            64,
            None,
        );
        assert!(ui.insert_text("\n").unwrap().is_none());
        assert_eq!(ui.text_value(owner), Some("ab"));
        let event = ui.insert_text("x").unwrap().unwrap();
        assert_eq!(event.text, "abx");
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("***"));

        // Character limit counts the newline scalar.
        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Standard,
            UiTextInputLineType::MultiLineNewline,
            "ab",
            64,
            Some(2),
        );
        assert!(ui.insert_text("\n").unwrap().is_none());
        assert_eq!(ui.text_value(owner), Some("ab"));
        let (_scene, _owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Standard,
            UiTextInputLineType::MultiLineNewline,
            "a",
            64,
            Some(2),
        );
        let event = ui.insert_text("\n").unwrap().unwrap();
        assert_eq!(event.text, "a\n");
        assert_eq!(event.cursor, 2);

        // max_bytes stays the raw UTF-8 byte budget.
        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Standard,
            UiTextInputLineType::MultiLineNewline,
            "ab",
            2,
            None,
        );
        assert!(ui.insert_text("\n").is_err());
        assert_eq!(ui.text_value(owner), Some("ab"));

        // Read-only multiline fields consume Enter without editing.
        let (_scene, owner, mut ui) = {
            let (scene, owner) = multiline_scene(
                UiTextInputContentType::Standard,
                UiTextInputLineType::MultiLineNewline,
                "ab",
                64,
                None,
                true,
            );
            let mut ui = SceneUiRuntime::new(1);
            ui.refresh(&scene, VIEWPORT).unwrap();
            ui.focus_text(Some(owner));
            (scene, owner, ui)
        };
        assert!(ui.insert_text("\n").unwrap().is_none());
        assert_eq!(ui.text_value(owner), Some("ab"));

        // A pasted multiline value is filtered and truncated in one go.
        let (_scene, _owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Alphanumeric,
            UiTextInputLineType::MultiLineNewline,
            "",
            64,
            Some(3),
        );
        let event = ui.paste_text("a\nb\nc\nd").unwrap().unwrap();
        assert_eq!(event.text, "abc");
        let (_scene, _owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Standard,
            UiTextInputLineType::MultiLineNewline,
            "",
            64,
            Some(4),
        );
        let event = ui.paste_text("ab\ncd").unwrap().unwrap();
        assert_eq!(event.text, "ab\nc");
        assert_eq!(event.cursor, 4);
    }

    #[test]
    fn home_end_move_per_hard_line_and_left_right_cross_newlines() {
        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Standard,
            UiTextInputLineType::MultiLineNewline,
            "ab\ncd\nef",
            64,
            None,
        );
        assert_eq!(ui.text_cursor(owner), Some(8));
        ui.move_text_cursor(TextCursorMove::Home, false);
        assert_eq!(ui.text_cursor(owner), Some(6));
        ui.move_text_cursor(TextCursorMove::End, false);
        assert_eq!(ui.text_cursor(owner), Some(8));
        ui.move_text_cursor(TextCursorMove::Home, false);
        ui.move_text_cursor(TextCursorMove::Left, false);
        assert_eq!(ui.text_cursor(owner), Some(5));
        ui.move_text_cursor(TextCursorMove::Home, false);
        assert_eq!(ui.text_cursor(owner), Some(3));
        ui.move_text_cursor(TextCursorMove::End, false);
        assert_eq!(ui.text_cursor(owner), Some(5));
        // Shift+Home/End select within the hard line.
        assert!(ui.set_text_selection(owner, 3, 3));
        ui.move_text_cursor(TextCursorMove::End, true);
        assert_eq!(ui.text_selection(owner), Some((3, 5)));
        assert_eq!(ui.copy_text().as_deref(), Some("cd"));
        ui.move_text_cursor(TextCursorMove::Home, true);
        assert_eq!(ui.text_selection(owner), None);

        // Left/Right cross newline scalars one character at a time; shift
        // selection can cover only the newline byte.
        assert!(ui.set_text_selection(owner, 2, 2));
        ui.move_text_cursor(TextCursorMove::Right, true);
        assert_eq!(ui.text_selection(owner), Some((2, 3)));
        assert_eq!(ui.copy_text().as_deref(), Some("\n"));
        ui.move_text_cursor(TextCursorMove::Right, true);
        assert_eq!(ui.text_selection(owner), Some((2, 4)));
        ui.move_text_cursor(TextCursorMove::Left, false);
        assert_eq!(ui.text_cursor(owner), Some(2));
        ui.move_text_cursor(TextCursorMove::Right, false);
        assert_eq!(ui.text_cursor(owner), Some(3));
    }

    #[test]
    fn multiline_replace_text_and_cut_paste_keep_newlines_where_allowed() {
        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Standard,
            UiTextInputLineType::MultiLineNewline,
            "ab",
            64,
            None,
        );
        let event = ui.replace_text(owner, "x\ny\n").unwrap().unwrap();
        assert_eq!(event.text, "x\ny\n");
        assert_eq!(event.cursor, 4);
        assert_eq!(ui.text_value(owner), Some("x\ny\n"));

        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Standard,
            UiTextInputLineType::MultiLineNewline,
            "a\nb",
            64,
            None,
        );
        assert!(ui.set_text_selection(owner, 1, 3));
        let (cut, event) = ui.cut_text().unwrap().unwrap();
        assert_eq!(cut, "\nb");
        assert_eq!(event.text, "a");
        let event = ui.paste_text("X\nY").unwrap().unwrap();
        assert_eq!(event.text, "aX\nY");
        assert_eq!(ui.copy_text(), None);

        // Single-line accessibility replacement still rejects newline text.
        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Standard,
            UiTextInputLineType::SingleLine,
            "ab",
            64,
            None,
        );
        assert!(ui.replace_text(owner, "x\ny").is_err());
        assert_eq!(ui.text_value(owner), Some("ab"));

        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Password,
            UiTextInputLineType::MultiLineNewline,
            "ab",
            64,
            None,
        );
        let event = ui.replace_text(owner, "a\nb").unwrap().unwrap();
        assert_eq!(event.text, "ab");
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("**"));

        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::IntegerNumber,
            UiTextInputLineType::MultiLineNewline,
            "12",
            64,
            None,
        );
        let event = ui.replace_text(owner, "1\n2").unwrap().unwrap();
        assert_eq!(event.text, "12");
    }

    #[test]
    fn multiline_undo_redo_and_snapshots_roundtrip_newlines() {
        let (_scene, owner, mut ui) = multiline_runtime(
            UiTextInputContentType::Standard,
            UiTextInputLineType::MultiLineNewline,
            "ab",
            64,
            None,
        );
        ui.insert_text("\n").unwrap();
        ui.insert_text("cd").unwrap();
        assert_eq!(ui.text_value(owner), Some("ab\ncd"));
        assert_eq!(ui.undo_text().unwrap().text, "ab\n");
        assert_eq!(ui.undo_text().unwrap().text, "ab");
        assert_eq!(ui.redo_text().unwrap().text, "ab\n");
        assert_eq!(ui.redo_text().unwrap().text, "ab\ncd");
        assert!(ui.backspace_text().is_some());
        assert_eq!(ui.text_value(owner), Some("ab\nc"));
        ui.move_text_cursor(TextCursorMove::Home, false);
        assert_eq!(ui.text_cursor(owner), Some(3));
        assert!(ui.delete_text().is_some());
        assert_eq!(ui.text_value(owner), Some("ab\n"));

        let snapshot = ui.snapshot_with_text().unwrap();
        let label = snapshot.elements[0].descriptor.text.as_ref().unwrap();
        assert_eq!(label.content, "ab\n");
        assert_eq!(
            snapshot.elements[0].text_input.as_ref().unwrap().text,
            "ab\n"
        );
        let overlay = ui.text_overlay_snapshot().unwrap();
        assert_eq!(
            overlay.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "ab\n"
        );

        let (scene, owner, ui) = multiline_runtime(
            UiTextInputContentType::Password,
            UiTextInputLineType::MultiLineNewline,
            "a\nb",
            64,
            None,
        );
        assert_eq!(ui.text_value(owner), Some("a\nb"));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("***"));
        assert_eq!(ui.text_input_display_cursor(owner), Some(3));
        assert_eq!(ui.text_input_raw_cursor(owner, 3), Some(3));
        assert_eq!(
            ui.snapshot_with_text().unwrap().elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "***"
        );
        let _ = (scene, owner);
    }

    #[test]
    fn checkpoint_roundtrip_preserves_line_type_and_newline_text() {
        let (scene, owner) = multiline_scene(
            UiTextInputContentType::Standard,
            UiTextInputLineType::MultiLineNewline,
            "a\nb",
            32,
            Some(8),
            false,
        );
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.focus_text(Some(owner));
        ui.insert_text("c").unwrap();
        assert_eq!(ui.text_value(owner), Some("a\nbc"));
        let id = ObjectId("multiline".into());
        let saved = ui.checkpoint(|_| Some(id.clone()), 100_000).unwrap();
        let json = saved.to_json(100_000).unwrap();
        assert!(
            json.contains(r#""line_type":"multi_line_newline""#),
            "{json}"
        );
        let loaded = SceneUiCheckpoint::from_json(&json, 100_000).unwrap();
        let mut restored = loaded.prepare(&scene, |_| Some(owner), 1, 100_000).unwrap();
        assert_eq!(
            restored.text_input_line_type(owner),
            Some(UiTextInputLineType::MultiLineNewline)
        );
        assert_eq!(restored.text_value(owner), Some("a\nbc"));
        assert_eq!(restored.text_cursor(owner), Some(4));
        restored.focus_text(Some(owner));
        assert!(restored.focused_text_input_enter_inserts_newline());
        let event = restored.insert_text("\n").unwrap().unwrap();
        assert_eq!(event.text, "a\nbc\n");
        assert_eq!(
            restored.snapshot().unwrap().elements[0]
                .text_input
                .as_ref()
                .unwrap()
                .line_type,
            UiTextInputLineType::MultiLineNewline
        );

        // Legacy checkpoints omit the single_line default and stay byte-exact.
        let (legacy_scene, legacy_owner) = multiline_scene(
            UiTextInputContentType::Standard,
            UiTextInputLineType::SingleLine,
            "legacy",
            32,
            None,
            false,
        );
        let mut legacy = SceneUiRuntime::new(1);
        legacy.refresh(&legacy_scene, VIEWPORT).unwrap();
        let legacy_json = legacy
            .checkpoint(|_| Some(ObjectId("legacy".into())), 100_000)
            .unwrap()
            .to_json(100_000)
            .unwrap();
        assert!(!legacy_json.contains("line_type"), "{legacy_json}");
        let parsed: serde_json::Value = serde_json::from_str(&legacy_json).unwrap();
        assert_eq!(parsed["elements"][0]["text_input"].get("line_type"), None);
        let _ = legacy_owner;

        // Unknown line_type names reject at JSON decode time.
        let mut tampered: serde_json::Value = serde_json::from_str(&json).unwrap();
        tampered["elements"][0]["text_input"]["line_type"] = serde_json::json!("MultiLineNewline");
        assert!(SceneUiCheckpoint::from_json(&tampered.to_string(), 100_000).is_err());
    }
}
