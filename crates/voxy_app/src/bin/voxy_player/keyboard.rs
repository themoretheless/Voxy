//! Routes window keyboard input and manages the rebinding overlay.
use super::*;
use voxy_gameplay::SceneUiSnapshot;
use voxy_native_player::render::overlay_line;

impl WindowedPlayer {
    /// A modal or text field can take focus between a key press and its release.
    /// Release the binding first, then let the UI receive its own key-up.
    pub(super) fn modal_key(&mut self, key: KeyCode, state: ElementState, repeat: bool) -> bool {
        if state == ElementState::Released {
            let _ = self.runtime.set_key(key, false);
        }
        if key == KeyCode::F2 && state == ElementState::Pressed {
            return repeat || self.toggle_rebind();
        }
        self.rebind.is_some() && (repeat || self.handle_rebind_key(key, state))
    }

    pub(super) fn refresh_rebind_overlay(&mut self) {
        let Some(panel) = &self.rebind else {
            self.runtime.rebind_overlay = None;
            return;
        };
        let viewport = self.window.as_ref().map_or([1280.0, 720.0], |window| {
            let size = window.inner_size();
            [size.width.max(1) as f32, size.height.max(1) as f32]
        });
        self.runtime.rebind_overlay = build_rebind_overlay(&self.runtime, viewport, panel);
    }

    fn toggle_rebind(&mut self) -> bool {
        if self.rebind.is_some() {
            self.rebind = None;
            self.runtime.rebind_overlay = None;
            return true;
        }
        let Some(panel) = RebindPanel::new(&self.runtime.input) else {
            return false;
        };
        self.runtime.ui.cancel();
        self.runtime.activation_keys = 0;
        self.ui_pointer_down = false;
        self.right_drag = false;
        self.touch_scroll = None;
        self.touch_points.clear();
        self.touch_pan_last = None;
        self.touch_pinch_last = None;
        self.rebind = Some(panel);
        self.refresh_rebind_overlay();
        true
    }

    fn handle_rebind_key(&mut self, key: KeyCode, state: ElementState) -> bool {
        let Some(panel) = &mut self.rebind else {
            return false;
        };
        if state == ElementState::Pressed {
            if !panel.press(key, &mut self.runtime.input, &mut self.runtime.key_map) {
                self.rebind = None;
            }
            self.refresh_rebind_overlay();
        }
        true
    }

    /// Routes printable/editing keys to a focused UI text field. Returns whether
    /// the event was consumed before gameplay input.
    #[expect(
        clippy::too_many_lines,
        reason = "text editing routes clipboard, selection, word deletion and IME in one dispatch"
    )]
    pub(super) fn text_input_key(
        &mut self,
        code: KeyCode,
        state: ElementState,
        text: Option<&str>,
    ) -> bool {
        if self.runtime.ui.text_focus().is_none() {
            return false;
        }
        if state != ElementState::Pressed {
            return true;
        }
        let shift = self.modifiers.shift_key();
        if self.modifiers.control_key() || self.modifiers.super_key() {
            match code {
                KeyCode::KeyA => {
                    self.runtime.ui.select_all_text();
                    return true;
                }
                KeyCode::KeyC => {
                    if let Some(text) = self.runtime.ui.copy_text() {
                        self.text_clipboard.clone_from(&text);
                        self.write_system_clipboard(&text);
                    }
                    return true;
                }
                KeyCode::KeyX => {
                    if let Ok(Some((text, _))) = self.runtime.ui.cut_text() {
                        self.text_clipboard.clone_from(&text);
                        self.write_system_clipboard(&text);
                    }
                    return true;
                }
                KeyCode::KeyV => {
                    if let Some(text) = self.read_system_clipboard()
                        && !text.is_empty()
                    {
                        self.text_clipboard = text;
                    }
                    if !self.text_clipboard.is_empty()
                        && let Err(error) = self.runtime.ui.paste_text(&self.text_clipboard)
                    {
                        eprintln!("voxy_player: text paste rejected: {error}");
                    }
                    return true;
                }
                KeyCode::KeyZ => {
                    if shift {
                        self.runtime.ui.redo_text();
                    } else {
                        self.runtime.ui.undo_text();
                    }
                    return true;
                }
                KeyCode::KeyY => {
                    self.runtime.ui.redo_text();
                    return true;
                }
                KeyCode::ArrowLeft => {
                    self.runtime.ui.move_text_word(-1, shift);
                    return true;
                }
                KeyCode::ArrowRight => {
                    self.runtime.ui.move_text_word(1, shift);
                    return true;
                }
                KeyCode::Backspace => {
                    self.runtime.ui.backspace_word_text();
                    return true;
                }
                KeyCode::Delete => {
                    self.runtime.ui.delete_word_text();
                    return true;
                }
                _ => {}
            }
        }
        match code {
            KeyCode::Escape => {
                self.runtime.ui.focus_text(None);
                true
            }
            KeyCode::Enter => {
                if self.runtime.ui.focused_text_input_enter_inserts_newline() {
                    if let Err(error) = self.runtime.ui.insert_text("\n") {
                        eprintln!("voxy_player: text input rejected: {error}");
                    }
                } else {
                    // Legacy single-line and multi_line_submit Enter: clear
                    // text focus (the existing submit/blur path).
                    self.runtime.ui.focus_text(None);
                }
                true
            }
            KeyCode::Backspace => {
                self.runtime.ui.backspace_text();
                true
            }
            KeyCode::Delete => {
                self.runtime.ui.delete_text();
                true
            }
            KeyCode::ArrowLeft => {
                self.runtime
                    .ui
                    .move_text_cursor(voxy_gameplay::TextCursorMove::Left, shift);
                true
            }
            KeyCode::ArrowRight => {
                self.runtime
                    .ui
                    .move_text_cursor(voxy_gameplay::TextCursorMove::Right, shift);
                true
            }
            KeyCode::Home => {
                self.runtime
                    .ui
                    .move_text_cursor(voxy_gameplay::TextCursorMove::Home, shift);
                true
            }
            KeyCode::End => {
                self.runtime
                    .ui
                    .move_text_cursor(voxy_gameplay::TextCursorMove::End, shift);
                true
            }
            _ => {
                let line_type = self
                    .runtime
                    .ui
                    .focused_text_input_line_type()
                    .unwrap_or_default();
                if let Some(text) = text
                    && !text.is_empty()
                    && text
                        .chars()
                        .all(|character| line_type.allows_text_char(character))
                {
                    if let Err(error) = self.runtime.ui.insert_text(text) {
                        eprintln!("voxy_player: text input rejected: {error}");
                    }
                    return true;
                }
                false
            }
        }
    }
}

fn build_rebind_overlay(
    runtime: &StandaloneRuntime,
    viewport: [f32; 2],
    panel: &RebindPanel,
) -> Option<SceneUiSnapshot> {
    let lines = panel.lines(&runtime.input, &runtime.key_map);
    // These render-only nodes never enter the authored graph. Empty games and
    // scenes made entirely of UI controls both need a visible modal.
    let mut owners = voxy_scene::SceneGraph::new(lines.len());
    let mut elements = Vec::with_capacity(lines.len());
    let width = (viewport[0] - 20.).clamp(1., 580.);
    let pitch = ((viewport[1] - 20.) / lines.len() as f32).clamp(1., 30.);
    let top = ((viewport[1] - pitch * lines.len() as f32) * 0.5).max(0.);
    for line in lines {
        let owner = owners.spawn(None, voxy_scene::Transform::default()).ok()?;
        let rect = [
            (viewport[0] - width) * 0.5,
            top + elements.len() as f32 * pitch,
            width,
            pitch,
        ];
        let selected = line.starts_with('>');
        let text_size = (pitch * 0.64).min(width / 23.).max(1.);
        let color = if selected {
            [0.06, 0.32, 0.27, 0.99]
        } else {
            [0.015, 0.021, 0.03, 0.97]
        };
        elements.push(overlay_line(
            owner,
            rect,
            line.replace(['(', ')', ',', '_'], " "),
            text_size,
            color,
            voxy_gameplay::UiTextAlign::Start,
        ));
    }
    Some(SceneUiSnapshot { viewport, elements })
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_player::desktop::controls::{describe_control, key_control};

    #[test]
    fn rebind_keys_use_stable_non_gamepad_codes() {
        let control = key_control(KeyCode::KeyQ);
        assert_eq!(control.device, 0);
        assert_eq!(control.code, 1000 + KeyCode::KeyQ as u32);
        assert_eq!(describe_control(voxy_gameplay::LEFT), "LEFT/A");
    }

    #[test]
    fn movement_key_released_during_rebinding_stays_released() {
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&path, &registry).unwrap();
        let runtime = StandaloneRuntime::start(registry, project, true).unwrap();
        let mut player = WindowedPlayer::new(
            runtime,
            None,
            None,
            std::env::temp_dir(),
            "quick".into(),
            960,
            540,
            false,
            false,
        );
        player.runtime.set_key(KeyCode::KeyW, true).unwrap();
        assert_eq!(player.runtime.input.state("move_z").unwrap().value, -1.0);
        assert!(player.modal_key(KeyCode::F2, ElementState::Pressed, false));
        assert!(player.modal_key(KeyCode::F2, ElementState::Pressed, true));
        assert!(player.rebind.is_some());
        let overlay = player.runtime.rebind_overlay.as_ref().unwrap();
        assert!(overlay.elements.len() >= 3);
        let runs = voxy_gameplay::prepare_ui_text(overlay, |id| player.runtime.display_font(id))
            .expect("the built-in controls face must rasterize every visible line");
        assert_eq!(runs.len(), overlay.elements.len());
        assert!(
            !player
                .runtime
                .ui_fonts
                .contains_key(voxy_native_player::runtime::OVERLAY_FONT)
        );
        assert!(player.modal_key(KeyCode::KeyW, ElementState::Released, false));
        assert!(player.modal_key(KeyCode::Escape, ElementState::Pressed, false));
        assert!(player.rebind.is_none());
        assert_eq!(player.runtime.input.state("move_z").unwrap().value, 0.0);
    }

    #[test]
    fn native_text_key_routes_through_character_limit() {
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&path, &registry).unwrap();
        let runtime = StandaloneRuntime::start(registry, project, true).unwrap();
        let mut player = WindowedPlayer::new(
            runtime,
            None,
            None,
            std::env::temp_dir(),
            "quick".into(),
            960,
            540,
            false,
            false,
        );
        let owner = player
            .runtime
            .project
            .loaded
            .graph
            .spawn(None, voxy_scene::Transform::default())
            .unwrap();
        player
            .runtime
            .project
            .loaded
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiElement {
                    origin: [0.2, 0.2],
                    size: [0.4, 0.2],
                    color: [0.0, 0.0, 0.0, 0.0],
                    layer: 40,
                    enabled: true,
                    action: None,
                    text: Some(voxy_gameplay::UiText {
                        font: "interface".into(),
                        content: String::new(),
                        size: 24.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        player
            .runtime
            .project
            .loaded
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiTextInput {
                    text: String::new(),
                    max_bytes: 8,
                    character_limit: Some(2),
                    ..Default::default()
                },
            )
            .unwrap();
        let viewport = [960.0, 540.0];
        player
            .runtime
            .ui
            .refresh(&player.runtime.project.loaded.graph, viewport)
            .unwrap();
        player.runtime.ui.focus_text(Some(owner));

        // The native printable-text route truncates to the scalar limit and
        // consumes keys at the limit as no-ops.
        assert!(player.text_input_key(KeyCode::KeyA, ElementState::Pressed, Some("abc")));
        assert_eq!(player.runtime.ui.text_value(owner), Some("ab"));
        assert!(player.text_input_key(KeyCode::KeyQ, ElementState::Pressed, Some("q")));
        assert_eq!(player.runtime.ui.text_value(owner), Some("ab"));

        // Shift+ArrowLeft selects the trailing scalar; typing replaces it.
        player.modifiers = winit::keyboard::ModifiersState::SHIFT;
        assert!(player.text_input_key(KeyCode::ArrowLeft, ElementState::Pressed, None));
        player.modifiers = winit::keyboard::ModifiersState::empty();
        assert_eq!(player.runtime.ui.text_selection(owner), Some((1, 2)));
        assert!(player.text_input_key(KeyCode::KeyX, ElementState::Pressed, Some("x")));
        assert_eq!(player.runtime.ui.text_value(owner), Some("ax"));

        // Ctrl+Z undo still goes through the runtime text-limit history.
        player.modifiers = winit::keyboard::ModifiersState::CONTROL;
        assert!(player.text_input_key(KeyCode::KeyZ, ElementState::Pressed, None));
        player.modifiers = winit::keyboard::ModifiersState::empty();
        assert_eq!(player.runtime.ui.text_value(owner), Some("ab"));
    }

    fn native_multiline_player(
        text: &str,
        line_type: voxy_gameplay::UiTextInputLineType,
        content_type: voxy_gameplay::UiTextInputContentType,
        character_limit: Option<u32>,
    ) -> (WindowedPlayer, voxy_scene::NodeId) {
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&path, &registry).unwrap();
        let runtime = StandaloneRuntime::start(registry, project, true).unwrap();
        let mut player = WindowedPlayer::new(
            runtime,
            None,
            None,
            std::env::temp_dir(),
            "quick".into(),
            960,
            540,
            false,
            false,
        );
        let owner = player
            .runtime
            .project
            .loaded
            .graph
            .spawn(None, voxy_scene::Transform::default())
            .unwrap();
        player
            .runtime
            .project
            .loaded
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiElement {
                    origin: [0.2, 0.2],
                    size: [0.6, 0.2],
                    color: [0.0, 0.0, 0.0, 0.0],
                    layer: 40,
                    enabled: true,
                    action: None,
                    text: Some(voxy_gameplay::UiText {
                        font: "interface".into(),
                        content: text.into(),
                        size: 24.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        player
            .runtime
            .project
            .loaded
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiTextInput {
                    text: text.into(),
                    max_bytes: 32,
                    content_type,
                    character_limit,
                    line_type,
                    ..Default::default()
                },
            )
            .unwrap();
        let viewport = [960.0, 540.0];
        player
            .runtime
            .ui
            .refresh(&player.runtime.project.loaded.graph, viewport)
            .unwrap();
        player.runtime.ui.focus_text(Some(owner));
        (player, owner)
    }

    #[test]
    fn native_enter_inserts_multiline_newline_and_submit_blurs() {
        let (mut player, owner) = native_multiline_player(
            "ab",
            voxy_gameplay::UiTextInputLineType::MultiLineNewline,
            voxy_gameplay::UiTextInputContentType::Standard,
            None,
        );
        assert!(player.text_input_key(KeyCode::Enter, ElementState::Pressed, None));
        assert_eq!(player.runtime.ui.text_value(owner), Some("ab\n"));
        assert_eq!(player.runtime.ui.text_focus(), Some(owner));
        assert_eq!(player.runtime.ui.text_cursor(owner), Some(3));
        assert!(player.text_input_key(KeyCode::Enter, ElementState::Pressed, None));
        assert_eq!(player.runtime.ui.text_value(owner), Some("ab\n\n"));
        assert!(player.text_input_key(KeyCode::KeyX, ElementState::Pressed, Some("x")));
        assert_eq!(player.runtime.ui.text_value(owner), Some("ab\n\nx"));
        assert!(player.text_input_key(KeyCode::Home, ElementState::Pressed, None));
        assert_eq!(player.runtime.ui.text_cursor(owner), Some(4));
        assert!(player.text_input_key(KeyCode::End, ElementState::Pressed, None));
        assert_eq!(player.runtime.ui.text_cursor(owner), Some(5));
        // Text payloads containing a hard newline route through the edit path.
        assert!(player.text_input_key(KeyCode::KeyY, ElementState::Pressed, Some("y\nz")));
        assert_eq!(player.runtime.ui.text_value(owner), Some("ab\n\nxy\nz"));
        // Escape still blurs the multiline field.
        assert!(player.text_input_key(KeyCode::Escape, ElementState::Pressed, None));
        assert_eq!(player.runtime.ui.text_focus(), None);

        let (mut player, owner) = native_multiline_player(
            "ab",
            voxy_gameplay::UiTextInputLineType::MultiLineSubmit,
            voxy_gameplay::UiTextInputContentType::Standard,
            None,
        );
        assert!(player.text_input_key(KeyCode::Enter, ElementState::Pressed, None));
        assert_eq!(player.runtime.ui.text_focus(), None);
        assert_eq!(player.runtime.ui.text_value(owner), Some("ab"));

        let (mut player, owner) = native_multiline_player(
            "ab",
            voxy_gameplay::UiTextInputLineType::SingleLine,
            voxy_gameplay::UiTextInputContentType::Standard,
            None,
        );
        assert!(player.text_input_key(KeyCode::Enter, ElementState::Pressed, None));
        assert_eq!(player.runtime.ui.text_focus(), None);
        assert_eq!(player.runtime.ui.text_value(owner), Some("ab"));
        assert!(!player.text_input_key(KeyCode::KeyY, ElementState::Pressed, Some("y\nz")));
        assert_eq!(player.runtime.ui.text_value(owner), Some("ab"));
    }

    #[test]
    fn native_multiline_newline_enter_respects_filter_limit_and_read_only() {
        let (mut player, owner) = native_multiline_player(
            "ab",
            voxy_gameplay::UiTextInputLineType::MultiLineNewline,
            voxy_gameplay::UiTextInputContentType::Standard,
            Some(2),
        );
        assert!(player.text_input_key(KeyCode::Enter, ElementState::Pressed, None));
        assert_eq!(player.runtime.ui.text_value(owner), Some("ab"));
        assert_eq!(player.runtime.ui.text_focus(), Some(owner));

        let (mut player, owner) = native_multiline_player(
            "12",
            voxy_gameplay::UiTextInputLineType::MultiLineNewline,
            voxy_gameplay::UiTextInputContentType::IntegerNumber,
            None,
        );
        assert!(player.text_input_key(KeyCode::Enter, ElementState::Pressed, None));
        assert_eq!(player.runtime.ui.text_value(owner), Some("12"));
        assert_eq!(player.runtime.ui.text_focus(), Some(owner));

        let (mut player, owner) = native_multiline_player(
            "ab",
            voxy_gameplay::UiTextInputLineType::MultiLineNewline,
            voxy_gameplay::UiTextInputContentType::Password,
            None,
        );
        assert!(player.text_input_key(KeyCode::Enter, ElementState::Pressed, None));
        assert_eq!(
            player.runtime.ui.text_value(owner),
            Some("ab"),
            "password strips newline input"
        );
        assert_eq!(player.runtime.ui.text_focus(), Some(owner));
    }
}
