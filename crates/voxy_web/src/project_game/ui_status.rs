//! Read-only scene-UI state diagnostics for browser E2E and host qualification.
//!
//! Mirrors the `project_game_audio_status` / `project_game_observation`
//! diagnostic exports: one JSON document describing the accepted UI snapshot,
//! focus, text editing state, control values, dropdowns and scroll offsets.
//! It never mutates the scene or input state.

use super::ProjectGame;
use crate::keyboard_input::control_kind_name;
use serde_json::{Value, json};
use voxy_gameplay::{UiDropdown, UiScroll};
use wasm_bindgen::JsValue;

impl ProjectGame {
    /// Serializes the current scene-UI state as JSON.
    ///
    /// # Errors
    /// Rejects missing snapshots or JSON serialization failures.
    pub(crate) fn ui_status(&self) -> Result<String, JsValue> {
        let ui = &self.interface.ui;
        let Some(snapshot) = ui.snapshot_with_text() else {
            return serde_json::to_string(&json!({
                "snapshot": false,
                "keyboard_navigation": ui.keyboard_navigation_active(),
                "activation": self.interface.activation,
                "focused": Value::Null,
                "text_focus": Value::Null,
                "text": Value::Null,
                "cursor": Value::Null,
                "selection": Value::Null,
                "text_inputs": [],
                "controls": [],
                "dropdowns": [],
                "scrolls": [],
            }))
            .map_err(super::error);
        };
        let name = |owner| {
            self.loaded
                .identity(owner)
                .map_or(Value::Null, |identity| Value::String(identity.0.clone()))
        };
        let pair = |selection: Option<(usize, usize)>| match selection {
            Some((start, end)) => json!([start, end]),
            None => Value::Null,
        };
        let focused = ui.focused_owner();
        let text_focus = ui.text_focus();
        let text_inputs: Vec<Value> = snapshot
            .elements
            .iter()
            .filter(|element| element.text_input.is_some())
            .map(|element| {
                json!({
                    "id": name(element.owner),
                    "text": ui.text_value(element.owner).unwrap_or(""),
                    "display": ui.text_input_display(element.owner).unwrap_or_default(),
                    "cursor": ui.text_input_display_cursor(element.owner),
                    "selection": pair(ui.text_input_display_selection(element.owner)),
                    "placeholder_active": ui.text_input_placeholder_active(element.owner),
                    "read_only": ui.text_input_read_only(element.owner).unwrap_or(false),
                    "enabled": element.enabled,
                })
            })
            .collect();
        let controls: Vec<Value> = snapshot
            .elements
            .iter()
            .filter_map(|element| {
                let control = element.control?;
                // Runtime control state, not the snapshot copy: a key or
                // pointer toggle must be visible before the next presented
                // frame refreshes the accepted snapshot.
                let (value, checked) = ui.control_value(element.owner)?;
                Some(json!({
                    "id": name(element.owner),
                    "kind": control_kind_name(control.kind),
                    "value": value,
                    "checked": checked,
                    "enabled": element.enabled,
                    "min": control.min,
                    "max": control.max,
                    "step": control.step,
                }))
            })
            .collect();
        let dropdowns: Vec<Value> = self
            .loaded
            .graph
            .components::<UiDropdown>()
            .map(|(owner, dropdown)| json!({"id": name(owner), "open": dropdown.open}))
            .collect();
        let scrolls: Vec<Value> = self
            .loaded
            .graph
            .components::<UiScroll>()
            .map(|(owner, scroll)| json!({"id": name(owner), "offset": scroll.offset}))
            .collect();
        let status = json!({
            "snapshot": true,
            "keyboard_navigation": ui.keyboard_navigation_active(),
            "activation": self.interface.activation,
            "focused": focused.map_or(Value::Null, name),
            "text_focus": text_focus.map_or(Value::Null, name),
            "text": text_focus.and_then(|owner| ui.text_value(owner)).map_or(Value::Null, Value::from),
            "cursor": text_focus.and_then(|owner| ui.text_input_display_cursor(owner)).map_or(Value::Null, Value::from),
            "selection": pair(text_focus.and_then(|owner| ui.text_input_display_selection(owner))),
            "text_inputs": text_inputs,
            "controls": controls,
            "dropdowns": dropdowns,
            "scrolls": scrolls,
        });
        serde_json::to_string(&status).map_err(super::error)
    }
}
