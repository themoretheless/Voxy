//! Per-owner field state, selection, focus and text overlays.
use super::{GameplayError, NodeId, SceneUiRuntime, SceneUiSnapshot, TextCursorMove, UiTextEvent};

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
    /// active, otherwise the current runtime value.
    #[must_use]
    pub fn text_input_display(&self, owner: NodeId) -> Option<&str> {
        let input = self.text_inputs.get(&owner)?;
        if self.placeholder_visible(owner, input.text()) {
            self.text_input_descriptor(owner)?.placeholder.as_deref()
        } else {
            Some(input.text())
        }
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
        self.text_inputs
            .get(&owner)
            .cloned()
            .and_then(|mut input| {
                input.set_max_bytes(descriptor.max_bytes).ok()?;
                Some(input)
            })
            .unwrap_or_else(|| {
                let mut input = voxy_ui::TextInput::new(descriptor.max_bytes);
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
                text.text().clone_into(&mut label.content);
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
            element.text_input.is_some()
                && (runtime.text() != authored.content
                    || self.placeholder_visible(element.owner, runtime.text()))
        });
        for element in &mut snapshot.elements {
            let text = self.text_inputs.get(&element.owner)?;
            let placeholder_active = self.placeholder_visible(element.owner, text.text());
            element.text_input_placeholder_active = placeholder_active;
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
                text.text().clone_into(&mut label.content);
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
    /// Read-only fields ignore the request (`Ok(None)`) and keep their value.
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
        let Some(input) = self.text_inputs.get_mut(&owner) else {
            return Err("unknown UI text input".into());
        };
        if !input.enabled() || value.chars().any(char::is_control) {
            return Err("invalid UI text input".into());
        }
        input
            .set_text(value.to_owned())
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
    /// Read-only fields return `Ok(None)` without changing text or selection.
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
        let Some(input) = self.text_inputs.get_mut(&owner) else {
            return Ok(None);
        };
        if !input.enabled() || value.chars().any(char::is_control) {
            return Err("invalid UI text input".into());
        }
        let changed = if value.is_empty() {
            input.selection().is_some() && input.backspace()
        } else {
            input.insert(value).map_err(|error| error.to_string())?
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
