//! Scene-UI keyboard, clipboard and IME entry points on the browser interface.
//!
//! `keyboard_input::route_key` owns the DOM-event-to-runtime decisions; this
//! module only bridges it to the wasm-facing `Interface` state (activation
//! bits, focus reveal and pending actions) and exposes the clipboard/IME
//! actions the page's `copy`/`cut`/`paste`/`compositionend` listeners call.

use super::Interface;
use crate::keyboard_input::{self, DomKey};
use voxy_scene::SceneGraph;
use wasm_bindgen::JsValue;

impl Interface {
    /// Routes one DOM keyboard edge through scene UI. Returns whether the UI
    /// consumed it; the page prevents the browser default only in that case.
    ///
    /// Focus moves reveal the newly focused control inside its scroll
    /// container (`ensure_focus_visible`), matching the native player/editor,
    /// and UI actions are queued exactly like the legacy key path.
    ///
    /// # Errors
    /// Rejects a failed UI refresh, invalid scene data or action error.
    pub(crate) fn ui_key(
        &mut self,
        graph: &mut SceneGraph,
        code: &str,
        key: &str,
        modifiers: u8,
        repeat: bool,
        pressed: bool,
    ) -> Result<bool, JsValue> {
        let before = self.ui.focused_owner();
        let routed = keyboard_input::route_key(
            &mut self.ui,
            &mut self.activation,
            graph,
            self.viewport,
            DomKey {
                code,
                key,
                modifiers,
                repeat,
                pressed,
            },
        )
        .map_err(super::error)?;
        if self.ui.focused_owner() != before {
            self.ui.ensure_focus_visible(graph).map_err(super::error)?;
        }
        self.action(graph, routed.action)?;
        Ok(routed.consumed)
    }

    /// Selected text of the focused field for the page's `copy` event.
    pub(crate) fn copy_selection(&self) -> Option<String> {
        self.ui.copy_text()
    }

    /// Removes and returns the focused field's selection for the page's `cut`
    /// event. Read-only fields and empty selections return `None`.
    ///
    /// # Errors
    /// Rejects an unknown focused field while keeping it unchanged.
    pub(crate) fn cut_selection(&mut self) -> Result<Option<String>, JsValue> {
        let cut = self.ui.cut_text().map_err(super::error)?;
        Ok(cut.map(|(text, _)| text))
    }

    /// Inserts clipboard text into the focused field for the page's `paste`
    /// event. Returns whether a text field owned the paste (even when the
    /// content filter, read-only state or byte budget rejected the edit).
    ///
    /// # Errors
    /// No error is surfaced for a rejected edit; the field stays unchanged.
    pub(crate) fn paste_clipboard(&mut self, text: &str) -> bool {
        if self.ui.text_focus().is_none() {
            return false;
        }
        let _ = self.ui.paste_text(text);
        true
    }

    /// Inserts committed IME text into the focused field. Returns whether a
    /// text field owned the composition commit.
    pub(crate) fn commit_ime(&mut self, text: &str) -> bool {
        if self.ui.text_focus().is_none() {
            return false;
        }
        let _ = self.ui.insert_text(text);
        true
    }
}
