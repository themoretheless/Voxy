//! Browser keyboard, clipboard and IME entry points for the running project.
//!
//! Split from `project_game.rs` to keep that file inside the source line
//! budget. The page calls these from its document-level `keydown`/`keyup`,
//! `copy`/`cut`/`paste` and `compositionend` listeners.

use super::ProjectGame;
use wasm_bindgen::JsValue;

impl ProjectGame {
    /// Routes one DOM keyboard edge through scene UI; returns whether the UI
    /// consumed it. Gameplay key dispatch is the page's fallback when this
    /// returns `false`.
    ///
    /// # Errors
    /// Rejects a failed UI refresh or action error.
    pub(crate) fn ui_key(
        &mut self,
        code: &str,
        key: &str,
        modifiers: u8,
        repeat: bool,
        pressed: bool,
    ) -> Result<bool, JsValue> {
        self.interface.ui_key(
            &mut self.loaded.graph,
            code,
            key,
            modifiers,
            repeat,
            pressed,
        )
    }

    /// Text of the focused field's selection for the page's `copy` event.
    pub(crate) fn ui_copy(&self) -> Option<String> {
        self.interface.copy_selection()
    }

    /// Cuts the focused field's selection and returns its text for the page's
    /// `cut` event.
    ///
    /// # Errors
    /// Rejects an unknown focused field while keeping it unchanged.
    pub(crate) fn ui_cut(&mut self) -> Result<Option<String>, JsValue> {
        self.interface.cut_selection()
    }

    /// Pastes clipboard text into the focused field; returns whether a text
    /// field owned the paste.
    pub(crate) fn ui_paste(&mut self, text: &str) -> bool {
        self.interface.paste_clipboard(text)
    }

    /// Inserts committed IME text into the focused field; returns whether a
    /// text field owned the composition commit.
    pub(crate) fn ui_ime(&mut self, text: &str) -> bool {
        self.interface.commit_ime(text)
    }
}
