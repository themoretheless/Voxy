//! Host-testable browser keyboard routing for scene UI.
//!
//! `web/game.html` forwards every canvas `keydown`/`keyup` edge through the
//! `project_game_ui_key` wasm export. This module turns the DOM event fields
//! (`code`, `key`, modifier bits, repeat, pressed) into the same platform
//! neutral [`SceneUiRuntime`] calls the native player and editor use:
//!
//! * a focused editable field receives text, Backspace/Delete, Home/End,
//!   caret/word movement, selection, undo/redo and the clipboard chords;
//! * Tab/Shift+Tab traverse focus, arrows move spatial focus or adjust a
//!   focused slider along its direction axis, Enter/Space press and release
//!   the focused control, and PageUp/PageDown page the focused scroll
//!   container;
//! * Escape clears text focus, closes an open dropdown, or leaves keyboard
//!   navigation and focus without touching the browser when no UI state is
//!   active.
//!
//! The caller (`game.html`) only calls `preventDefault()` when this router
//! reports `consumed`, so page shortcuts (Tab when no scene focus, Ctrl+W,
//! Ctrl+S, Alt+Left, ...) keep their default behavior.
//!
//! The browser owns actual clipboard data: Ctrl/Cmd+C/X/V return `ignored`
//! here so the browser still dispatches its `copy`/`cut`/`paste` events, which
//! the page forwards to the host clipboard exports. Those events call
//! `SceneUiRuntime::{copy_text, cut_text, paste_text}`.

use voxy_gameplay::{
    GameplayError, SceneUiRuntime, TextCursorMove, UiActionEvent, UiControlKind, UiDropdown,
};
use voxy_player::replay::Key;
use voxy_player::scene_input::{self, KeyEdge};
use voxy_scene::SceneGraph;

/// DOM `KeyboardEvent.ctrlKey` bit in [`DomKey::modifiers`].
pub(crate) const MODIFIER_CTRL: u8 = 1;
/// DOM `KeyboardEvent.shiftKey` bit in [`DomKey::modifiers`].
pub(crate) const MODIFIER_SHIFT: u8 = 2;
/// DOM `KeyboardEvent.altKey` bit in [`DomKey::modifiers`].
pub(crate) const MODIFIER_ALT: u8 = 4;
/// DOM `KeyboardEvent.metaKey` (Command on macOS) bit in [`DomKey::modifiers`].
pub(crate) const MODIFIER_META: u8 = 8;

/// One DOM `keydown`/`keyup` edge after the page read `KeyboardEvent`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DomKey<'a> {
    /// `KeyboardEvent.code`: physical key (`KeyA`, `Space`, `ArrowLeft`, ...).
    pub code: &'a str,
    /// `KeyboardEvent.key`: produced text (`"a"`, `"A"`, `" "`) or key name
    /// (`"Enter"`, `"Tab"`, `"Backspace"`, `"Dead"`, ...).
    pub key: &'a str,
    /// Bit set made of [`MODIFIER_CTRL`], [`MODIFIER_SHIFT`], [`MODIFIER_ALT`]
    /// and [`MODIFIER_META`].
    pub modifiers: u8,
    /// `KeyboardEvent.repeat` (auto-repeat of a held key).
    pub repeat: bool,
    /// `true` for `keydown`, `false` for `keyup`.
    pub pressed: bool,
}

/// Outcome of routing one DOM key edge.
#[derive(Clone, Debug, Default)]
pub(crate) struct RoutedKey {
    /// The UI consumed the edge: the page must `preventDefault()` and skip
    /// gameplay key dispatch. `false` lets the legacy gameplay path run.
    pub consumed: bool,
    /// UI action/control event produced by this edge (button activation,
    /// checkbox/radio toggle, dropdown cycle, slider adjustment).
    pub action: Option<UiActionEvent>,
}

impl RoutedKey {
    fn ignored() -> Self {
        Self::default()
    }
    fn consumed() -> Self {
        Self {
            consumed: true,
            action: None,
        }
    }
}

/// Routes one canvas keyboard edge into the scene-UI runtime.
///
/// Returns `consumed == false` without mutating UI state when the edge is not
/// scene-UI input, so gameplay keys keep working and page hotkeys stay with
/// the browser. `activation` is the host's combined Enter/Space activation
/// bitmask (see [`voxy_player::scene_input::key`]).
///
/// # Errors
/// Rejects a failed UI refresh or a malformed scene on a UI operation.
pub(crate) fn route_key(
    ui: &mut SceneUiRuntime,
    activation: &mut u8,
    graph: &mut SceneGraph,
    viewport: [f32; 2],
    event: DomKey<'_>,
) -> Result<RoutedKey, GameplayError> {
    // Alt chords are browser/OS shortcuts and AltGr text input: never consume.
    if event.modifiers & MODIFIER_ALT != 0 {
        return Ok(RoutedKey::ignored());
    }
    let ctrl = event.modifiers & (MODIFIER_CTRL | MODIFIER_META) != 0;
    let shift = event.modifiers & MODIFIER_SHIFT != 0;
    ui.refresh(graph, viewport)?;

    if ui.text_focus().is_some()
        && let Some(routed) = route_text_key(ui, event, ctrl, shift)
    {
        return Ok(routed);
    }
    // Any other Ctrl/Cmd chord (browser tabs, reload, save, ...) stays with
    // the browser; text-edit shortcuts were handled above.
    if ctrl {
        return Ok(RoutedKey::ignored());
    }
    if event.code == "Escape" {
        return route_escape(ui, activation, graph, viewport, event);
    }
    if matches!(event.code, "PageUp" | "PageDown") {
        return route_page_scroll(ui, graph, event);
    }
    let Some(key) = scene_key(event.code) else {
        return Ok(RoutedKey::ignored());
    };
    let (consumed, action) = scene_input::key(
        ui,
        activation,
        graph,
        viewport,
        KeyEdge {
            code: key,
            pressed: event.pressed,
            repeat: event.repeat,
            reverse: shift,
        },
    )?;
    Ok(RoutedKey { consumed, action })
}

/// Routes one browser clipboard paste into the focused scene-UI text field.
/// Returns whether a text field owned the paste (even when the content filter,
/// character limit, read-only state or byte budget rejected the edit). The
/// runtime applies content-type filtering before truncating to the remaining
/// `character_limit` scalar budget; no host-side budget check bypasses it.
pub(crate) fn route_paste(ui: &mut SceneUiRuntime, text: &str) -> bool {
    if ui.text_focus().is_none() {
        return false;
    }
    let _ = ui.paste_text(text);
    true
}

/// Routes one browser IME composition commit into the focused scene-UI text
/// field. Returns whether a text field owned the commit; the runtime enforces
/// content-type filtering, `character_limit` truncation and `max_bytes`.
pub(crate) fn route_ime_commit(ui: &mut SceneUiRuntime, text: &str) -> bool {
    if ui.text_focus().is_none() {
        return false;
    }
    let _ = ui.insert_text(text);
    true
}

/// Text-field ownership for one key edge, before generic UI routing.
/// `None` means the edge falls through (Tab traversal, browser shortcuts).
fn route_text_key(
    ui: &mut SceneUiRuntime,
    event: DomKey<'_>,
    ctrl: bool,
    shift: bool,
) -> Option<RoutedKey> {
    if !event.pressed {
        // While a field keeps text focus every release belongs to the field
        // (the native/editor text route returns true for releases too).
        return Some(RoutedKey::consumed());
    }
    if ctrl {
        return text_shortcut(ui, event.code, shift);
    }
    let consumed = match event.code {
        // Escape always blurs the field like native.
        "Escape" => {
            ui.focus_text(None);
            true
        }
        // MultiLineNewline inserts a newline through the normal edit path
        // (content filter / character_limit / max_bytes); single-line and
        // MultiLineSubmit keep the legacy submit/blur behavior.
        "Enter" | "NumpadEnter" => {
            if ui.focused_text_input_enter_inserts_newline() {
                let _ = ui.insert_text("\n");
            } else {
                ui.focus_text(None);
            }
            true
        }
        "Backspace" => {
            let _ = ui.backspace_text();
            true
        }
        "Delete" => {
            let _ = ui.delete_text();
            true
        }
        "ArrowLeft" => {
            let _ = ui.move_text_cursor(TextCursorMove::Left, shift);
            true
        }
        "ArrowRight" => {
            let _ = ui.move_text_cursor(TextCursorMove::Right, shift);
            true
        }
        "Home" => {
            let _ = ui.move_text_cursor(TextCursorMove::Home, shift);
            true
        }
        "End" => {
            let _ = ui.move_text_cursor(TextCursorMove::End, shift);
            true
        }
        // Single-line fields have no vertical caret movement: consume instead
        // of letting arrow keys move focus or drive gameplay while editing.
        "ArrowUp" | "ArrowDown" => true,
        _ => match dom_text(event.key) {
            Some(text) => {
                // Content-type filtering and the byte budget reject over-limit
                // edits without mutating the field; keep the key owned so it
                // never leaks into gameplay or the page.
                let _ = ui.insert_text(text);
                true
            }
            None => false,
        },
    };
    consumed.then(RoutedKey::consumed)
}

/// Ctrl/Cmd editing and clipboard shortcuts for a focused text field.
///
/// Copy/Cut/Paste deliberately return `ignored` so the page lets the browser
/// dispatch its clipboard events (which carry `clipboardData`).
fn text_shortcut(ui: &mut SceneUiRuntime, code: &str, shift: bool) -> Option<RoutedKey> {
    match code {
        "KeyA" => {
            let _ = ui.select_all_text();
        }
        "KeyC" | "KeyX" | "KeyV" => return Some(RoutedKey::ignored()),
        "KeyZ" => {
            if shift {
                let _ = ui.redo_text();
            } else {
                let _ = ui.undo_text();
            }
        }
        "KeyY" => {
            let _ = ui.redo_text();
        }
        "ArrowLeft" => {
            let _ = ui.move_text_word(-1, shift);
        }
        "ArrowRight" => {
            let _ = ui.move_text_word(1, shift);
        }
        "Backspace" => {
            let _ = ui.backspace_word_text();
        }
        "Delete" => {
            let _ = ui.delete_word_text();
        }
        _ => return None,
    }
    Some(RoutedKey::consumed())
}

/// Escape cancels the innermost UI state; with no UI state it is left to the
/// page (the web host's existing "leave the canvas" shortcut).
fn route_escape(
    ui: &mut SceneUiRuntime,
    activation: &mut u8,
    graph: &mut SceneGraph,
    viewport: [f32; 2],
    event: DomKey<'_>,
) -> Result<RoutedKey, GameplayError> {
    if !event.pressed {
        return Ok(RoutedKey::ignored());
    }
    if event.repeat {
        // Swallow repeats of the edge that cancelled UI state so they cannot
        // fall through to the page after focus/text was cleared.
        return Ok(RoutedKey::consumed());
    }
    if close_open_dropdowns(graph) {
        ui.refresh(graph, viewport)?;
        return Ok(RoutedKey::consumed());
    }
    if ui.keyboard_navigation_active() || ui.focused_owner().is_some() {
        *activation = 0;
        ui.cancel();
        return Ok(RoutedKey::consumed());
    }
    Ok(RoutedKey::ignored())
}

/// PageUp/PageDown scroll the nearest scroll container of the focused owner
/// (native player parity); without a focused owner they keep page defaults.
fn route_page_scroll(
    ui: &mut SceneUiRuntime,
    graph: &mut SceneGraph,
    event: DomKey<'_>,
) -> Result<RoutedKey, GameplayError> {
    if !event.pressed || event.repeat || ui.focused_owner().is_none() {
        return Ok(RoutedKey::ignored());
    }
    let direction = if event.code == "PageDown" { 1 } else { -1 };
    let _ = ui.scroll_focused_page(graph, direction)?;
    Ok(RoutedKey::consumed())
}

/// Closes every open `UiDropdown`; returns whether any changed.
fn close_open_dropdowns(graph: &mut SceneGraph) -> bool {
    let owners: Vec<_> = graph
        .components::<UiDropdown>()
        .filter(|(_, dropdown)| dropdown.open)
        .map(|(owner, _)| owner)
        .collect();
    let mut changed = false;
    for owner in owners {
        if let Ok(Some(dropdown)) = graph.component_mut::<UiDropdown>(owner) {
            dropdown.open = false;
            changed = true;
        }
    }
    changed
}

/// DOM `KeyboardEvent.key` text for printable input. Named keys (`"Enter"`,
/// `"Tab"`, `"Dead"`, `"Unidentified"`, ...) and control characters are not
/// text; a multi-scalar key is left to IME composition handling instead.
fn dom_text(key: &str) -> Option<&str> {
    let mut chars = key.chars();
    let first = chars.next()?;
    (chars.next().is_none() && !first.is_control()).then_some(key)
}

/// DOM `KeyboardEvent.code` -> replay/shared UI key.
fn scene_key(code: &str) -> Option<Key> {
    Some(match code {
        "Tab" => Key::Tab,
        "Enter" | "NumpadEnter" => Key::Enter,
        "Space" => Key::Space,
        "ArrowLeft" => Key::ArrowLeft,
        "ArrowRight" => Key::ArrowRight,
        "ArrowUp" => Key::ArrowUp,
        "ArrowDown" => Key::ArrowDown,
        _ => return None,
    })
}

/// `UiControlKind` names used by the host UI status diagnostics and tests.
pub(crate) fn control_kind_name(kind: UiControlKind) -> &'static str {
    match kind {
        UiControlKind::Checkbox => "checkbox",
        UiControlKind::RadioButton => "radio_button",
        UiControlKind::Slider => "slider",
        UiControlKind::ProgressBar => "progress_bar",
        UiControlKind::Dropdown => "dropdown",
        UiControlKind::TabBar => "tab_bar",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::{
        SceneUiSnapshot, UiControl, UiControlDirection, UiElement, UiText, UiTextAlign,
        UiTextAlignment, UiTextInput, UiTextInputContentType, UiTextInputLineType, UiTextVAlign,
        extract_scene_ui,
    };
    use voxy_scene::{SceneGraph, Transform};

    const VIEWPORT: [f32; 2] = [400.0, 300.0];

    fn element(origin: [f32; 2], size: [f32; 2], color: [f32; 4]) -> UiElement {
        UiElement {
            origin,
            size,
            color,
            layer: 0,
            enabled: true,
            action: None,
            text: None,
        }
    }

    fn text_input(origin: [f32; 2], size: [f32; 2], text: &str) -> UiElement {
        let mut element = element(origin, size, [0.1, 0.15, 0.2, 1.0]);
        element.text = Some(UiText {
            font: "interface".into(),
            content: text.into(),
            size: 20.0,
            color: [1.0; 4],
        });
        element
    }

    /// A scene with a button, a text field and a checkbox, in painter order.
    fn form_scene() -> (
        SceneGraph,
        voxy_scene::NodeId,
        voxy_scene::NodeId,
        voxy_scene::NodeId,
    ) {
        let mut scene = SceneGraph::new(8);
        let button = scene.spawn(None, Transform::default()).unwrap();
        let field = scene.spawn(None, Transform::default()).unwrap();
        let checkbox = scene.spawn(None, Transform::default()).unwrap();
        let mut button_element = element([0.05, 0.05], [0.30, 0.13], [0.2, 0.3, 0.4, 1.0]);
        button_element.action = Some("activated".into());
        scene.insert_component(button, button_element).unwrap();
        scene
            .insert_component(field, text_input([0.05, 0.27], [0.50, 0.15], "Pilot"))
            .unwrap();
        scene
            .insert_component(
                field,
                UiTextInput {
                    text: "Pilot".into(),
                    max_bytes: 32,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                field,
                UiTextAlignment {
                    align: UiTextAlign::Start,
                    vertical: UiTextVAlign::Center,
                },
            )
            .unwrap();
        let mut checkbox_element = element([0.05, 0.50], [0.30, 0.13], [0.2, 0.3, 0.4, 1.0]);
        checkbox_element.action = Some("changed".into());
        scene.insert_component(checkbox, checkbox_element).unwrap();
        scene
            .insert_component(checkbox, UiControl::checkbox(false))
            .unwrap();
        (scene, button, field, checkbox)
    }

    fn key<'a>(code: &'a str, key: &'a str, pressed: bool) -> DomKey<'a> {
        DomKey {
            code,
            key,
            modifiers: 0,
            repeat: false,
            pressed,
        }
    }

    fn with_modifiers<'a>(code: &'a str, key: &'a str, modifiers: u8, pressed: bool) -> DomKey<'a> {
        DomKey {
            code,
            key,
            modifiers,
            repeat: false,
            pressed,
        }
    }

    fn press(
        ui: &mut SceneUiRuntime,
        activation: &mut u8,
        scene: &mut SceneGraph,
        event: DomKey<'_>,
    ) -> RoutedKey {
        route_key(ui, activation, scene, VIEWPORT, event).unwrap()
    }

    fn focused_text(ui: &SceneUiRuntime, field: voxy_scene::NodeId) -> String {
        ui.text_value(field).unwrap_or_default().to_owned()
    }

    #[test]
    fn focused_text_field_types_backspaces_and_moves_the_caret() {
        let (mut scene, _button, field, _checkbox) = form_scene();
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        assert_eq!(ui.text_focus(), Some(field));
        let mut activation = 0;

        assert!(press(&mut ui, &mut activation, &mut scene, key("KeyA", "a", true)).consumed);
        assert_eq!(focused_text(&ui, field), "Pilota");

        let routed = press(
            &mut ui,
            &mut activation,
            &mut scene,
            with_modifiers("KeyB", "B", MODIFIER_SHIFT, true),
        );
        assert!(routed.consumed);
        assert_eq!(focused_text(&ui, field), "PilotaB");

        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Backspace", "Backspace", true)
            )
            .consumed
        );
        assert_eq!(focused_text(&ui, field), "Pilota");

        // Ctrl+A selects all, then a plain printable key replaces the selection.
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("KeyA", "a", MODIFIER_CTRL, true),
            )
            .consumed
        );
        assert_eq!(ui.text_selection(field), Some((0, 6)));
        assert!(press(&mut ui, &mut activation, &mut scene, key("KeyX", "x", true)).consumed);
        assert_eq!(focused_text(&ui, field), "x");
        assert_eq!(ui.text_selection(field), None);
    }

    #[test]
    fn text_caret_selection_home_end_and_word_movement_are_consumed() {
        let (mut scene, _button, field, _checkbox) = form_scene();
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let mut activation = 0;
        // "Pilot" cursor starts at the end (5).
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("ArrowLeft", "ArrowLeft", true)
            )
            .consumed
        );
        assert_eq!(ui.text_cursor(field), Some(4));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("ArrowLeft", "ArrowLeft", MODIFIER_SHIFT, true),
            )
            .consumed
        );
        assert_eq!(ui.text_cursor(field), Some(3));
        assert_eq!(ui.text_selection(field), Some((3, 4)));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Home", "Home", true)
            )
            .consumed
        );
        assert_eq!(ui.text_cursor(field), Some(0));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("End", "End", true)
            )
            .consumed
        );
        assert_eq!(ui.text_cursor(field), Some(5));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("ArrowLeft", "ArrowLeft", MODIFIER_CTRL, true),
            )
            .consumed
        );
        assert_eq!(ui.text_cursor(field), Some(0));
        // Delete removes forward from the cursor.
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Delete", "Delete", true)
            )
            .consumed
        );
        assert_eq!(focused_text(&ui, field), "ilot");
    }

    #[test]
    fn integer_content_type_filters_keyboard_inserts() {
        // Integer field: rejected letters are consumed no-ops; digits insert.
        let mut integer_scene = SceneGraph::new(2);
        let integer = integer_scene.spawn(None, Transform::default()).unwrap();
        integer_scene
            .insert_component(integer, text_input([0.05, 0.05], [0.40, 0.12], "12"))
            .unwrap();
        integer_scene
            .insert_component(
                integer,
                UiTextInput {
                    text: "12".into(),
                    max_bytes: 3,
                    content_type: UiTextInputContentType::IntegerNumber,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&integer_scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(integer));
        let mut activation = 0;
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut integer_scene,
                key("KeyA", "a", true),
            )
            .consumed
        );
        assert_eq!(
            ui.text_value(integer),
            Some("12"),
            "a letter is filtered out"
        );
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut integer_scene,
                key("Key5", "5", true)
            )
            .consumed
        );
        assert_eq!(ui.text_value(integer), Some("125"));
        let over_budget = press(
            &mut ui,
            &mut activation,
            &mut integer_scene,
            key("Key7", "7", true),
        );
        assert!(over_budget.consumed, "over-budget typing stays UI-owned");
        assert_eq!(
            ui.text_value(integer),
            Some("125"),
            "an over-budget insert leaves the field unchanged"
        );
    }

    #[test]
    fn password_mask_maps_display_cursor_through_keyboard_editing() {
        // Password field: raw text is edited, display is masked one `*` per scalar.
        let mut password_scene = SceneGraph::new(2);
        let secret = password_scene.spawn(None, Transform::default()).unwrap();
        password_scene
            .insert_component(secret, text_input([0.05, 0.05], [0.40, 0.12], "secret"))
            .unwrap();
        password_scene
            .insert_component(
                secret,
                UiTextInput {
                    text: "secret".into(),
                    max_bytes: 16,
                    content_type: UiTextInputContentType::Password,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&password_scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(secret));
        assert_eq!(ui.text_input_display(secret).as_deref(), Some("******"));
        assert_eq!(ui.text_input_display_cursor(secret), Some(6));
        let mut activation = 0;
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut password_scene,
                key("KeyX", "x", true)
            )
            .consumed
        );
        assert_eq!(ui.text_value(secret), Some("secretx"));
        assert_eq!(ui.text_input_display(secret).as_deref(), Some("*******"));
        assert_eq!(ui.text_input_display_cursor(secret), Some(7));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut password_scene,
                key("Backspace", "Backspace", true)
            )
            .consumed
        );
        assert_eq!(ui.text_input_display(secret).as_deref(), Some("******"));
        assert_eq!(ui.text_value(secret), Some("secret"));
    }

    #[test]
    fn clipboard_chords_are_left_to_browser_events_and_edit_shortcuts_apply() {
        let (mut scene, _button, field, _checkbox) = form_scene();
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let mut activation = 0;
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("KeyA", "a", MODIFIER_CTRL, true),
            )
            .consumed
        );
        assert_eq!(ui.text_selection(field), Some((0, 5)));
        // Copy/cut/paste must bubble so the page's clipboard listeners run.
        for code in ["KeyC", "KeyX", "KeyV"] {
            let routed = press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers(code, "c", MODIFIER_CTRL, true),
            );
            assert!(
                !routed.consumed,
                "{code} must leave the clipboard event to the browser"
            );
        }
        assert_eq!(focused_text(&ui, field), "Pilot");
        // Cmd (Meta) is a clipboard modifier too.
        assert!(
            !press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("KeyC", "c", MODIFIER_META, true),
            )
            .consumed
        );
        // Unknown Ctrl/Cmd chords and Alt combinations stay with the browser.
        assert!(
            !press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("KeyS", "s", MODIFIER_CTRL, true),
            )
            .consumed
        );
        assert!(
            !press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("KeyA", "a", MODIFIER_ALT, true),
            )
            .consumed
        );
        assert!(
            !press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("KeyA", "a", MODIFIER_ALT | MODIFIER_CTRL, true),
            )
            .consumed
        );
    }

    #[test]
    fn word_editing_and_undo_shortcuts_are_consumed() {
        let (mut scene, _button, field, _checkbox) = form_scene();
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let mut activation = 0;
        // Collapse the selection, then Ctrl+Backspace deletes the word.
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("End", "End", true)
            )
            .consumed
        );
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("Backspace", "Backspace", MODIFIER_CTRL, true),
            )
            .consumed
        );
        assert_eq!(focused_text(&ui, field), "");

        // Type "one two" one character at a time, then delete the last word.
        for (code, key_name) in [
            ("KeyO", "o"),
            ("KeyN", "n"),
            ("KeyE", "e"),
            ("Space", " "),
            ("KeyT", "t"),
            ("KeyW", "w"),
            ("KeyO", "o"),
        ] {
            assert!(
                press(
                    &mut ui,
                    &mut activation,
                    &mut scene,
                    key(code, key_name, true)
                )
                .consumed
            );
        }
        assert_eq!(focused_text(&ui, field), "one two");
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("Backspace", "Backspace", MODIFIER_CTRL, true),
            )
            .consumed
        );
        assert_eq!(focused_text(&ui, field), "one ");
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("ArrowLeft", "ArrowLeft", MODIFIER_CTRL, true),
            )
            .consumed
        );
        assert_eq!(ui.text_cursor(field), Some(0));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("ArrowRight", "ArrowRight", MODIFIER_CTRL, true),
            )
            .consumed
        );
        assert_eq!(ui.text_cursor(field), Some(3));
    }

    #[test]
    fn undo_and_redo_shortcuts_restore_edits() {
        let (mut scene, _button, field, _checkbox) = form_scene();
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let mut activation = 0;
        for (code, key_name) in [("Space", " "), ("KeyX", "x")] {
            assert!(
                press(
                    &mut ui,
                    &mut activation,
                    &mut scene,
                    key(code, key_name, true)
                )
                .consumed
            );
        }
        assert_eq!(focused_text(&ui, field), "Pilot x");
        // Each keystroke insert is its own undo step: two undos remove both.
        for (modifiers, expected) in [
            (MODIFIER_CTRL, "Pilot "),
            (MODIFIER_CTRL, "Pilot"),
            (MODIFIER_CTRL | MODIFIER_SHIFT, "Pilot "),
            (MODIFIER_CTRL | MODIFIER_SHIFT, "Pilot x"),
            (MODIFIER_CTRL, "Pilot "),
            (MODIFIER_CTRL, "Pilot"),
        ] {
            assert!(
                press(
                    &mut ui,
                    &mut activation,
                    &mut scene,
                    with_modifiers("KeyZ", "z", modifiers, true),
                )
                .consumed
            );
            assert_eq!(focused_text(&ui, field), expected);
        }
        for expected in ["Pilot ", "Pilot x"] {
            assert!(
                press(
                    &mut ui,
                    &mut activation,
                    &mut scene,
                    with_modifiers("KeyY", "y", MODIFIER_CTRL, true),
                )
                .consumed
            );
            assert_eq!(focused_text(&ui, field), expected);
        }
    }

    #[test]
    fn enter_and_escape_blur_text_focus_without_activating_the_button() {
        for code in ["Enter", "Escape"] {
            let (mut scene, button, field, _checkbox) = form_scene();
            let mut ui = SceneUiRuntime::new(16);
            ui.refresh(&scene, VIEWPORT).unwrap();
            assert!(ui.focus_owner(field));
            let mut activation = 0;
            let routed = press(&mut ui, &mut activation, &mut scene, key(code, code, true));
            assert!(routed.consumed);
            assert!(routed.action.is_none());
            assert_eq!(ui.text_focus(), None, "{code} must blur the text field");
            // The release is no longer text-owned and must not activate.
            let release = press(&mut ui, &mut activation, &mut scene, key(code, code, false));
            assert!(release.action.is_none());
            assert_eq!(release.consumed, code == "Enter");
            assert_eq!(ui.focused_owner(), Some(field));
            assert_eq!(
                focused_text(&ui, field),
                "Pilot",
                "{code} must not edit text"
            );
            let _ = button;
        }
    }

    #[test]
    fn tab_traverses_focus_and_enters_keyboard_navigation() {
        let (mut scene, button, field, checkbox) = form_scene();
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        let mut activation = 0;
        assert!(!ui.keyboard_navigation_active());
        assert!(
            !press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("ArrowRight", "ArrowRight", true)
            )
            .consumed
        );

        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Tab", "Tab", true)
            )
            .consumed
        );
        assert!(ui.keyboard_navigation_active());
        assert_eq!(ui.focused_owner(), Some(button));
        assert_eq!(ui.text_focus(), None);
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Tab", "Tab", true)
            )
            .consumed
        );
        assert_eq!(ui.focused_owner(), Some(field));
        assert_eq!(ui.text_focus(), Some(field));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Tab", "Tab", true)
            )
            .consumed
        );
        assert_eq!(ui.focused_owner(), Some(checkbox));
        assert_eq!(ui.text_focus(), None);
        // Shift+Tab reverses.
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("Tab", "Tab", MODIFIER_SHIFT, true),
            )
            .consumed
        );
        assert_eq!(ui.focused_owner(), Some(field));
        assert_eq!(ui.text_focus(), Some(field));
    }

    #[test]
    fn tab_without_focusable_scene_ui_is_not_consumed() {
        let mut scene = SceneGraph::new(1);
        let mut ui = SceneUiRuntime::new(4);
        ui.refresh(&scene, VIEWPORT).unwrap();
        let mut activation = 0;
        assert!(
            !press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Tab", "Tab", true)
            )
            .consumed
        );
    }

    #[test]
    fn arrows_move_spatial_focus_only_after_keyboard_navigation_starts() {
        let (mut scene, button, field, checkbox) = form_scene();
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        let mut activation = 0;
        // Before Tab, arrows are not UI-owned: gameplay keeps them.
        assert!(
            !press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("ArrowDown", "ArrowDown", true)
            )
            .consumed
        );
        assert_eq!(ui.focused_owner(), None);
        assert!(!ui.keyboard_navigation_active());

        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Tab", "Tab", true)
            )
            .consumed
        );
        assert_eq!(ui.focused_owner(), Some(button));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("ArrowDown", "ArrowDown", true)
            )
            .consumed
        );
        assert_eq!(ui.focused_owner(), Some(field));
        assert_eq!(ui.text_focus(), Some(field));
        // A text field owns arrows for the caret, so focus stays put.
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("ArrowDown", "ArrowDown", true)
            )
            .consumed
        );
        assert_eq!(ui.focused_owner(), Some(field));
        // Escape blurs text first (native text-field rule), keeping focus.
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Escape", "Escape", true)
            )
            .consumed
        );
        assert_eq!(ui.focused_owner(), Some(field));
        assert_eq!(ui.text_focus(), None);
        assert!(ui.keyboard_navigation_active());
        // A second Escape leaves keyboard navigation and clears focus.
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Escape", "Escape", true)
            )
            .consumed
        );
        assert_eq!(ui.focused_owner(), None);
        assert!(!ui.keyboard_navigation_active());
        // A third Escape has no UI state to cancel: leave it to the page.
        assert!(
            !press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Escape", "Escape", true)
            )
            .consumed
        );
        assert_eq!(ui.focused_owner(), None);
        let _ = checkbox;
    }

    #[test]
    fn enter_and_space_activate_once_on_release_and_combine_key_holds() {
        let (mut scene, button, _field, _checkbox) = form_scene();
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(button));
        let mut activation = 0;

        let down = press(
            &mut ui,
            &mut activation,
            &mut scene,
            key("Enter", "Enter", true),
        );
        assert!(down.consumed && down.action.is_none());
        let up = press(
            &mut ui,
            &mut activation,
            &mut scene,
            key("Enter", "Enter", false),
        );
        assert!(up.consumed);
        assert_eq!(up.action.unwrap().action, "activated");

        // Space also activates, and holding Enter+Space delays activation
        // until the last one is released (native scene_input parity).
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Space", " ", true)
            )
            .consumed
        );
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Enter", "Enter", true)
            )
            .consumed
        );
        let first_release = press(
            &mut ui,
            &mut activation,
            &mut scene,
            key("Enter", "Enter", false),
        );
        assert!(first_release.action.is_none());
        let last_release = press(
            &mut ui,
            &mut activation,
            &mut scene,
            key("Space", " ", false),
        );
        assert_eq!(last_release.action.unwrap().action, "activated");
        // A repeat press is consumed but never re-activates.
        let repeat = DomKey {
            code: "Enter",
            key: "Enter",
            modifiers: 0,
            repeat: true,
            pressed: true,
        };
        assert!(press(&mut ui, &mut activation, &mut scene, repeat).consumed);
    }

    #[test]
    fn space_activates_buttons_and_toggles_checkboxes_while_text_keeps_spaces() {
        let (mut scene, button, field, checkbox) = form_scene();
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        let mut activation = 0;
        assert!(ui.focus_owner(checkbox));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Space", " ", true)
            )
            .consumed
        );
        ui.refresh(&scene, VIEWPORT).unwrap();
        ui.update_hover(&scene, 0.016).unwrap();
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(
            ui.focused_owner().is_some(),
            "focus survives refresh while pressed"
        );
        let released = press(
            &mut ui,
            &mut activation,
            &mut scene,
            key("Space", " ", false),
        );
        assert_eq!(released.action.unwrap().action, "changed");
        assert_eq!(ui.control_value(checkbox), Some((1.0, true)));

        // Same Space key inside a text field inserts a space instead.
        assert!(ui.focus_owner(field));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Space", " ", true)
            )
            .consumed
        );
        assert_eq!(focused_text(&ui, field), "Pilot ");
        assert_eq!(ui.control_value(checkbox), Some((1.0, true)));
        let _ = button;
    }

    #[test]
    fn slider_arrows_adjust_and_checkbox_enter_activation_emit_actions() {
        let mut scene = SceneGraph::new(4);
        let slider = scene.spawn(None, Transform::default()).unwrap();
        let mut slider_element = element([0.05, 0.07], [0.50, 0.14], [0.2, 0.3, 0.4, 1.0]);
        slider_element.action = Some("moved".into());
        scene.insert_component(slider, slider_element).unwrap();
        scene
            .insert_component(slider, UiControl::slider(5.0, 0.0, 10.0, 1.0).unwrap())
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, VIEWPORT).unwrap();
        let mut activation = 0;
        assert!(ui.focus_owner(slider));
        // Slider arrows only adjust inside keyboard navigation mode.
        assert!(
            !press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("ArrowRight", "ArrowRight", true)
            )
            .consumed
        );
        assert_eq!(ui.control_value(slider), Some((5.0, false)));
        ui.toggle_keyboard_navigation();
        assert!(ui.keyboard_navigation_active());
        let routed = press(
            &mut ui,
            &mut activation,
            &mut scene,
            key("ArrowRight", "ArrowRight", true),
        );
        assert!(routed.consumed);
        assert_eq!(routed.action.unwrap().action, "moved");
        assert_eq!(ui.control_value(slider), Some((6.0, false)));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("ArrowLeft", "ArrowLeft", true)
            )
            .consumed
        );
        assert_eq!(ui.control_value(slider), Some((5.0, false)));
    }

    #[test]
    fn slider_arrows_follow_direction_axis_and_sign_in_the_browser() {
        for (direction, positive, negative, cross) in [
            (
                UiControlDirection::LeftToRight,
                "ArrowRight",
                "ArrowLeft",
                "ArrowUp",
            ),
            (
                UiControlDirection::RightToLeft,
                "ArrowLeft",
                "ArrowRight",
                "ArrowUp",
            ),
            (
                UiControlDirection::BottomToTop,
                "ArrowUp",
                "ArrowDown",
                "ArrowLeft",
            ),
            (
                UiControlDirection::TopToBottom,
                "ArrowDown",
                "ArrowUp",
                "ArrowLeft",
            ),
        ] {
            let mut scene = SceneGraph::new(1);
            let slider = scene.spawn(None, Transform::default()).unwrap();
            let mut slider_element = element([0.05, 0.07], [0.50, 0.14], [0.2, 0.3, 0.4, 1.0]);
            slider_element.action = Some("moved".into());
            scene.insert_component(slider, slider_element).unwrap();
            scene
                .insert_component(
                    slider,
                    UiControl::slider(5.0, 0.0, 10.0, 1.0)
                        .unwrap()
                        .with_direction(direction),
                )
                .unwrap();
            let mut ui = SceneUiRuntime::new(8);
            ui.refresh(&scene, VIEWPORT).unwrap();
            let mut activation = 0;
            assert!(ui.focus_owner(slider));
            ui.toggle_keyboard_navigation();
            let routed = press(
                &mut ui,
                &mut activation,
                &mut scene,
                key(positive, positive, true),
            );
            assert!(routed.consumed, "{direction:?}");
            assert_eq!(routed.action.unwrap().action, "moved", "{direction:?}");
            assert_eq!(
                ui.control_value(slider),
                Some((6.0, false)),
                "{direction:?}"
            );
            let routed = press(
                &mut ui,
                &mut activation,
                &mut scene,
                key(negative, negative, true),
            );
            assert!(routed.consumed, "{direction:?}");
            assert_eq!(routed.action.unwrap().action, "moved", "{direction:?}");
            assert_eq!(
                ui.control_value(slider),
                Some((5.0, false)),
                "{direction:?}"
            );
            let routed = press(
                &mut ui,
                &mut activation,
                &mut scene,
                key(cross, cross, true),
            );
            assert!(routed.consumed, "{direction:?}");
            assert!(routed.action.is_none(), "{direction:?}");
            assert_eq!(
                ui.control_value(slider),
                Some((5.0, false)),
                "{direction:?}"
            );
        }
    }

    #[test]
    fn escape_closes_an_open_dropdown_before_clearing_focus() {
        let mut scene = SceneGraph::new(3);
        let dropdown = scene.spawn(None, Transform::default()).unwrap();
        let option = scene.spawn(Some(dropdown), Transform::default()).unwrap();
        let mut dropdown_element = element([0.05, 0.05], [0.45, 0.14], [0.2, 0.3, 0.4, 1.0]);
        dropdown_element.action = Some("chosen".into());
        scene.insert_component(dropdown, dropdown_element).unwrap();
        scene
            .insert_component(dropdown, UiControl::dropdown(0, 2).unwrap())
            .unwrap();
        scene
            .insert_component(
                dropdown,
                UiDropdown {
                    options: vec!["Alpha".into(), "Beta".into()],
                    open: false,
                },
            )
            .unwrap();
        scene
            .insert_component(
                option,
                element([0.0, 1.1], [1.0, 0.4], [0.3, 0.4, 0.5, 1.0]),
            )
            .unwrap();
        scene
            .insert_component(option, voxy_gameplay::UiDropdownOption { index: 1 })
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(dropdown));
        assert!(
            ui.click_dropdown(&mut scene, VIEWPORT, [60.0, 40.0])
                .unwrap()
        );
        assert!(
            scene
                .component::<UiDropdown>(dropdown)
                .unwrap()
                .unwrap()
                .open
        );
        let mut activation = 0;
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Escape", "Escape", true)
            )
            .consumed
        );
        assert!(
            !scene
                .component::<UiDropdown>(dropdown)
                .unwrap()
                .unwrap()
                .open
        );
        // Focus survives closing the dropdown; a second Escape clears it.
        assert_eq!(ui.focused_owner(), Some(dropdown));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Escape", "Escape", true)
            )
            .consumed
        );
        assert_eq!(ui.focused_owner(), None);
    }

    #[test]
    fn dropdown_and_tab_bar_cycle_on_enter() {
        let mut scene = SceneGraph::new(3);
        let dropdown = scene.spawn(None, Transform::default()).unwrap();
        let option = scene.spawn(Some(dropdown), Transform::default()).unwrap();
        let mut dropdown_element = element([0.05, 0.05], [0.45, 0.14], [0.2, 0.3, 0.4, 1.0]);
        dropdown_element.action = Some("chosen".into());
        scene.insert_component(dropdown, dropdown_element).unwrap();
        scene
            .insert_component(dropdown, UiControl::dropdown(0, 3).unwrap())
            .unwrap();
        scene
            .insert_component(
                dropdown,
                UiDropdown {
                    options: vec!["Alpha".into(), "Beta".into(), "Gamma".into()],
                    open: false,
                },
            )
            .unwrap();
        scene
            .insert_component(
                option,
                element([0.0, 1.1], [1.0, 0.4], [0.3, 0.4, 0.5, 1.0]),
            )
            .unwrap();
        scene
            .insert_component(option, voxy_gameplay::UiDropdownOption { index: 1 })
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(dropdown));
        let mut activation = 0;
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Enter", "Enter", true)
            )
            .consumed
        );
        let released = press(
            &mut ui,
            &mut activation,
            &mut scene,
            key("Enter", "Enter", false),
        );
        assert_eq!(ui.control_value(dropdown), Some((1.0, false)));
        assert!(released.action.is_some());
    }

    /// Builds a scrollable list with two text fields to exercise focus reveal
    /// and page scrolling.
    fn scroll_scene() -> (SceneGraph, voxy_scene::NodeId, voxy_scene::NodeId) {
        let mut scene = SceneGraph::new(4);
        let scroll = scene.spawn(None, Transform::default()).unwrap();
        let first = scene.spawn(Some(scroll), Transform::default()).unwrap();
        let second = scene.spawn(Some(scroll), Transform::default()).unwrap();
        let mut container = element([0.05, 0.05], [0.5, 0.27], [0.05, 0.08, 0.1, 1.0]);
        container.layer = 0;
        scene.insert_component(scroll, container).unwrap();
        scene
            .insert_component(
                scroll,
                voxy_gameplay::UiScroll {
                    offset: [0.0; 2],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(first, text_input([0.0, 0.0], [1.0, 0.4], "First"))
            .unwrap();
        scene
            .insert_component(
                first,
                UiTextInput {
                    text: "First".into(),
                    max_bytes: 32,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(second, text_input([0.0, 0.8], [1.0, 0.4], "Second"))
            .unwrap();
        scene
            .insert_component(
                second,
                UiTextInput {
                    text: "Second".into(),
                    max_bytes: 32,
                    ..Default::default()
                },
            )
            .unwrap();
        (scene, first, second)
    }

    #[test]
    fn page_down_scrolls_the_focused_container_only_with_focus() {
        let (mut scene, first, second) = scroll_scene();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, VIEWPORT).unwrap();
        let mut activation = 0;
        // No focused owner: PageDown keeps the page default.
        assert!(
            !press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("PageDown", "PageDown", true)
            )
            .consumed
        );
        assert!(ui.focus_owner(first));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("PageDown", "PageDown", true)
            )
            .consumed
        );
        ui.refresh(&scene, VIEWPORT).unwrap();
        let scroll = scene
            .component::<voxy_gameplay::UiScroll>(scene.parent(first).unwrap().unwrap())
            .unwrap()
            .unwrap();
        assert!(scroll.offset[1] > 0.0, "PageDown should scroll: {scroll:?}");
        let _ = second;
    }

    #[test]
    fn dom_text_rejects_named_keys_and_controls() {
        assert_eq!(dom_text("a"), Some("a"));
        assert_eq!(dom_text("Ж"), Some("Ж"));
        assert_eq!(dom_text(" "), Some(" "));
        assert_eq!(dom_text("Enter"), None);
        assert_eq!(dom_text("Tab"), None);
        assert_eq!(dom_text("Dead"), None);
        assert_eq!(dom_text("\n"), None);
        assert_eq!(dom_text(""), None);
    }

    #[test]
    fn control_kind_and_direction_names_are_stable() {
        assert_eq!(control_kind_name(UiControlKind::Checkbox), "checkbox");
        assert_eq!(
            control_kind_name(UiControlKind::RadioButton),
            "radio_button"
        );
        assert_eq!(
            control_kind_name(UiControlKind::ProgressBar),
            "progress_bar"
        );
        assert_eq!(control_kind_name(UiControlKind::TabBar), "tab_bar");
        let _snapshot: SceneUiSnapshot = extract_scene_ui(&form_scene().0, VIEWPORT, 16).unwrap();
    }

    fn limited_field(
        kind: UiTextInputContentType,
        text: &str,
        max_bytes: usize,
        character_limit: u32,
    ) -> (SceneGraph, voxy_scene::NodeId) {
        let mut scene = SceneGraph::new(2);
        let field = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(field, text_input([0.05, 0.05], [0.50, 0.15], text))
            .unwrap();
        scene
            .insert_component(
                field,
                UiTextInput {
                    text: text.into(),
                    max_bytes,
                    content_type: kind,
                    character_limit: Some(character_limit),
                    ..Default::default()
                },
            )
            .unwrap();
        (scene, field)
    }

    #[test]
    fn character_limit_truncates_web_keyboard_inserts_and_selection_replacement() {
        let (mut scene, field) = limited_field(UiTextInputContentType::Standard, "", 8, 2);
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let mut activation = 0;
        assert!(press(&mut ui, &mut activation, &mut scene, key("KeyA", "a", true)).consumed);
        assert!(press(&mut ui, &mut activation, &mut scene, key("KeyB", "b", true)).consumed);
        assert_eq!(ui.text_value(field), Some("ab"));
        let routed = press(&mut ui, &mut activation, &mut scene, key("KeyC", "c", true));
        assert!(routed.consumed, "a full field still consumes the key");
        assert_eq!(ui.text_value(field), Some("ab"), "no scalar budget left");

        // Shift+ArrowLeft selects the last scalar; typing replaces it.
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("ArrowLeft", "ArrowLeft", MODIFIER_SHIFT, true)
            )
            .consumed
        );
        assert_eq!(ui.text_selection(field), Some((1, 2)));
        assert!(press(&mut ui, &mut activation, &mut scene, key("KeyX", "x", true)).consumed);
        assert_eq!(ui.text_value(field), Some("ax"));
        assert_eq!(ui.text_selection(field), None);

        // Ctrl+A frees both scalars, then multi-byte keys fill the budget.
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("KeyA", "a", MODIFIER_CTRL, true)
            )
            .consumed
        );
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("KeyX", "猫", true)
            )
            .consumed
        );
        assert_eq!(ui.text_value(field), Some("猫"));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("KeyY", "😊", true)
            )
            .consumed
        );
        assert_eq!(ui.text_value(field), Some("猫😊"));
        assert_eq!(ui.text_value(field).unwrap().len(), 7);
        assert!(press(&mut ui, &mut activation, &mut scene, key("KeyC", "c", true)).consumed);
        assert_eq!(ui.text_value(field), Some("猫😊"));
    }

    #[test]
    fn web_paste_and_ime_commit_route_through_character_limit() {
        let (mut scene, field) = limited_field(UiTextInputContentType::Standard, "", 8, 2);
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, VIEWPORT).unwrap();
        // Without a focused field neither browser event is owned.
        assert!(!route_paste(&mut ui, "x"));
        assert!(!route_ime_commit(&mut ui, "x"));
        assert!(ui.focus_owner(field));
        assert!(route_paste(&mut ui, "abcde"));
        assert_eq!(ui.text_value(field), Some("ab"));
        assert!(route_paste(&mut ui, "z"));
        assert_eq!(
            ui.text_value(field),
            Some("ab"),
            "paste at the limit is a no-op"
        );
        assert!(route_ime_commit(&mut ui, "q"));
        assert_eq!(
            ui.text_value(field),
            Some("ab"),
            "IME at the limit is a no-op"
        );

        // Replacing a selection accepts the truncated multi-byte text.
        assert!(ui.set_text_selection(field, 0, 2));
        assert!(route_paste(&mut ui, "猫😊x"));
        assert_eq!(ui.text_value(field), Some("猫😊"));
        assert!(route_ime_commit(&mut ui, "q"));
        assert_eq!(ui.text_value(field), Some("猫😊"));
        let mut activation = 0;
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Backspace", "Backspace", true)
            )
            .consumed
        );
        assert_eq!(ui.text_value(field), Some("猫"));
        assert!(route_ime_commit(&mut ui, "y"));
        assert_eq!(ui.text_value(field), Some("猫y"));

        // Content-type filtering runs before the limit for browser paste/IME.
        let (integer_scene, integer) =
            limited_field(UiTextInputContentType::IntegerNumber, "", 3, 2);
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&integer_scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(integer));
        assert!(route_paste(&mut ui, "a1b2c3"));
        assert_eq!(ui.text_value(integer), Some("12"));
        assert!(route_ime_commit(&mut ui, "x9y"));
        assert_eq!(
            ui.text_value(integer),
            Some("12"),
            "the filtered digit cannot exceed the scalar limit"
        );
        assert_eq!(
            integer_scene
                .component::<UiTextInput>(integer)
                .unwrap()
                .unwrap()
                .character_limit,
            Some(2)
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers Enter insertion, releases, per-line Home/End and arrow navigation"
    )]
    fn multiline_newline_enter_inserts_text_and_stays_focused() {
        let (mut scene, _button, field, _checkbox) = form_scene();
        scene
            .component_mut::<UiTextInput>(field)
            .unwrap()
            .unwrap()
            .line_type = UiTextInputLineType::MultiLineNewline;
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let mut activation = 0;

        let routed = press(
            &mut ui,
            &mut activation,
            &mut scene,
            key("Enter", "Enter", true),
        );
        assert!(routed.consumed);
        assert!(routed.action.is_none());
        assert_eq!(ui.text_focus(), Some(field));
        assert_eq!(focused_text(&ui, field), "Pilot\n");
        assert_eq!(ui.text_cursor(field), Some(6));
        let routed = press(
            &mut ui,
            &mut activation,
            &mut scene,
            key("NumpadEnter", "Enter", true),
        );
        assert!(routed.consumed);
        assert_eq!(focused_text(&ui, field), "Pilot\n\n");
        // The key release stays text-owned, matching native/editor routing.
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Enter", "Enter", false)
            )
            .consumed
        );
        assert_eq!(ui.text_focus(), Some(field));

        // Type on the empty third line, then exercise per-hard-line Home/End
        // and Shift selection in the web path.
        assert!(press(&mut ui, &mut activation, &mut scene, key("KeyX", "x", true)).consumed);
        assert_eq!(focused_text(&ui, field), "Pilot\n\nx");
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Home", "Home", true)
            )
            .consumed
        );
        assert_eq!(ui.text_cursor(field), Some(7));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                with_modifiers("End", "End", MODIFIER_SHIFT, true),
            )
            .consumed
        );
        assert_eq!(ui.text_selection(field), Some((7, 8)));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("End", "End", true)
            )
            .consumed
        );
        assert_eq!(ui.text_selection(field), None);
        assert_eq!(ui.text_cursor(field), Some(8));
        // ArrowLeft crosses the newline bytes one scalar at a time.
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("ArrowLeft", "ArrowLeft", true)
            )
            .consumed
        );
        assert_eq!(ui.text_cursor(field), Some(7));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("ArrowLeft", "ArrowLeft", true)
            )
            .consumed
        );
        assert_eq!(ui.text_cursor(field), Some(6));
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("ArrowLeft", "ArrowLeft", true)
            )
            .consumed
        );
        assert_eq!(ui.text_cursor(field), Some(5));
    }

    #[test]
    fn multiline_newline_enter_respects_limit_content_filter_and_read_only() {
        // Character limit counts the inserted newline scalar.
        let (mut scene, _button, field, _checkbox) = form_scene();
        {
            let input = scene.component_mut::<UiTextInput>(field).unwrap().unwrap();
            input.line_type = UiTextInputLineType::MultiLineNewline;
            input.character_limit = Some(6);
        }
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let mut activation = 0;
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Enter", "Enter", true)
            )
            .consumed
        );
        assert_eq!(focused_text(&ui, field), "Pilot\n");
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Enter", "Enter", true)
            )
            .consumed
        );
        assert_eq!(
            focused_text(&ui, field),
            "Pilot\n",
            "limit blocks the second newline"
        );
        assert_eq!(ui.text_focus(), Some(field));

        // Numeric multiline fields filter newline input as a silent no-op.
        let (mut scene, _button, field, _checkbox) = form_scene();
        {
            let input = scene.component_mut::<UiTextInput>(field).unwrap().unwrap();
            input.line_type = UiTextInputLineType::MultiLineNewline;
            input.content_type = UiTextInputContentType::IntegerNumber;
        }
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let mut activation = 0;
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Enter", "Enter", true)
            )
            .consumed
        );
        assert_eq!(focused_text(&ui, field), "Pilot");
        assert_eq!(ui.text_focus(), Some(field));

        // Read-only multiline fields stay focused but never edit.
        let (mut scene, _button, field, _checkbox) = form_scene();
        {
            let input = scene.component_mut::<UiTextInput>(field).unwrap().unwrap();
            input.line_type = UiTextInputLineType::MultiLineNewline;
            input.read_only = true;
        }
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let mut activation = 0;
        assert!(
            press(
                &mut ui,
                &mut activation,
                &mut scene,
                key("Enter", "Enter", true)
            )
            .consumed
        );
        assert_eq!(focused_text(&ui, field), "Pilot");
        assert_eq!(ui.text_focus(), Some(field));

        // Pasting line breaks goes through the multiline runtime filter.
        let (mut scene, _button, field, _checkbox) = form_scene();
        scene
            .component_mut::<UiTextInput>(field)
            .unwrap()
            .unwrap()
            .line_type = UiTextInputLineType::MultiLineNewline;
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        assert!(route_paste(&mut ui, "p\nq"));
        assert_eq!(focused_text(&ui, field), "Pilotp\nq");
        assert!(route_ime_commit(&mut ui, "\nr"));
        assert_eq!(focused_text(&ui, field), "Pilotp\nq\nr");
    }

    #[test]
    fn multiline_submit_enter_keeps_the_legacy_blur_and_accepts_pasted_newlines() {
        let (mut scene, _button, field, _checkbox) = form_scene();
        scene
            .component_mut::<UiTextInput>(field)
            .unwrap()
            .unwrap()
            .line_type = UiTextInputLineType::MultiLineSubmit;
        let mut ui = SceneUiRuntime::new(16);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let mut activation = 0;
        assert!(route_paste(&mut ui, "p\nq"));
        assert_eq!(focused_text(&ui, field), "Pilotp\nq");
        let routed = press(
            &mut ui,
            &mut activation,
            &mut scene,
            key("Enter", "Enter", true),
        );
        assert!(routed.consumed);
        assert!(routed.action.is_none());
        assert_eq!(
            ui.text_focus(),
            None,
            "multi_line_submit Enter blurs like single line"
        );
        assert_eq!(focused_text(&ui, field), "Pilotp\nq");
        // The release falls back to generic activation only if a control is
        // focused; the button was never focused, so nothing activates.
        let _ = press(
            &mut ui,
            &mut activation,
            &mut scene,
            key("Enter", "Enter", false),
        );
    }
}
