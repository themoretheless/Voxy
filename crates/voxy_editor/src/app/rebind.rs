//! Keyboard rebinding overlay for editor Play mode.
use crate::*;
pub(crate) use voxy_player::desktop::controls::RebindPanel as EditorRebind;

impl App {
    /// Send key-up to gameplay even if focus changed after key-down.
    pub(crate) fn modal_key(&mut self, key: KeyCode, state: ElementState, repeat: bool) -> bool {
        if state == ElementState::Released
            && let Err(error) = self.game_key(key, state)
        {
            self.report_edit_error(error);
        }
        if state == ElementState::Pressed && key == KeyCode::F2 && self.play.playing.is_some() {
            return repeat || self.toggle_rebind();
        }
        self.rebind.is_some() && (repeat || self.handle_rebind_key(key, state))
    }

    pub(crate) fn toggle_rebind(&mut self) -> bool {
        if self.rebind.is_some() {
            self.rebind = None;
            if let Some(graphics) = &mut self.graphics {
                graphics.rebind_geometry = None;
            }
            return true;
        }
        if self.play.playing.is_none() {
            return false;
        }
        let Some(panel) = EditorRebind::new(&self.play.player_input) else {
            return false;
        };
        self.game_ui_input.cancel();
        self.rebind = Some(panel);
        true
    }

    pub(crate) fn handle_rebind_key(&mut self, key: KeyCode, state: ElementState) -> bool {
        let Some(panel) = &mut self.rebind else {
            return false;
        };
        if state == ElementState::Pressed
            && !panel.press(key, &mut self.play.player_input, &mut self.play.key_map)
        {
            self.rebind = None;
            if let Some(graphics) = &mut self.graphics {
                graphics.rebind_geometry = None;
            }
        }
        true
    }

    pub(crate) fn update_rebind_geometry(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let Some(panel) = &self.rebind else {
            if let Some(graphics) = &mut self.graphics {
                graphics.rebind_geometry = None;
            }
            return Ok(());
        };
        let Some(window) = &self.window else {
            return Ok(());
        };
        let Some(panels) = &self.panels else {
            return Ok(());
        };
        let size = window.inner_size();
        let lines = panel.lines(&self.play.player_input, &self.play.key_map);
        let mesh = panels.rebind_mesh(&lines, Vec2::new(size.width as f32, size.height as f32))?;
        let Some(graphics) = &mut self.graphics else {
            return Ok(());
        };
        graphics.rebind_geometry = Some(graphics.renderer.upload_mesh(&graphics.device, &mesh)?);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_input::Binding;

    #[test]
    fn play_delivers_movement_release_while_rebinding() -> Result<(), Box<dyn std::error::Error>> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-3d-action");
        let mut app =
            App::from_project_with_model_package(&path, editor_component_registry()?, None)?;
        app.audio.set_output_mode(AudioOutputMode::Offline);
        app.start_standalone()?;
        app.game_key(KeyCode::KeyW, ElementState::Pressed)?;
        assert!(app.play.player_input.state("move_z").unwrap().held);
        assert!(app.modal_key(KeyCode::F2, ElementState::Pressed, false));
        assert!(app.modal_key(KeyCode::F2, ElementState::Pressed, true));
        assert!(app.rebind.is_some());
        assert!(app.modal_key(KeyCode::KeyW, ElementState::Released, false));
        assert!(app.modal_key(KeyCode::Escape, ElementState::Pressed, false));
        assert!(app.rebind.is_none());
        assert!(!app.play.player_input.state("move_z").unwrap().held);
        app.stop_workers()
    }

    #[test]
    fn rebind_lines_describe_actions_and_selected_marker() {
        let mut input = voxy_input::InputMap::new(2, 2);
        input
            .bind(
                "jump",
                vec![Binding {
                    control: voxy_gameplay::JUMP,
                    scale: 1.0,
                }],
            )
            .unwrap();
        let panel = EditorRebind::new(&input).unwrap();
        let lines = panel.lines(&input, &crate::play_session::default_key_map());
        assert!(lines[1].starts_with("> jump: JUMP/Space"));
        assert!(lines.iter().any(|line| line.contains("Enter: rebind")));
        let keys = crate::play_session::default_key_map();
        let map = keys.bindings();
        assert_eq!(map.len(), 9);
        for (wasd, arrow, control) in [
            (KeyCode::KeyA, KeyCode::ArrowLeft, voxy_gameplay::LEFT),
            (KeyCode::KeyD, KeyCode::ArrowRight, voxy_gameplay::RIGHT),
            (KeyCode::KeyW, KeyCode::ArrowUp, voxy_gameplay::FORWARD),
            (KeyCode::KeyS, KeyCode::ArrowDown, voxy_gameplay::BACK),
        ] {
            assert_eq!(map[&(wasd as u32)], control);
            assert_eq!(map[&(arrow as u32)], control);
        }
        assert_eq!(map[&(KeyCode::Space as u32)], voxy_gameplay::JUMP);
    }
}
