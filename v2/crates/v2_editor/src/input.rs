//! Pointer and keyboard routing, independent of the window so tests can drive it directly.

use crate::{EditorMode, EditorState, Tool};
use v2_math::Vec2;
use v2_runtime::{GamePlugin, InputKey, MouseBtn, map_keycode};
use winit::keyboard::KeyCode;

impl EditorState {
    pub fn pointer_moved(&mut self, p: Vec2) {
        if self.orbiting {
            let delta = p - self.last_orbit_pos;
            match self.camera.flat {
                true => self.camera.pan(delta, self.viewport_rect.h),
                false => self.camera.orbit(delta),
            }
        }
        self.last_orbit_pos = p;
        self.ui_mouse_pos = p;
        let at = self.pointer_in_viewport();
        if let Some(play) = self.play_runtime.as_mut() {
            play.input.on_pointer(at);
        }
    }

    pub fn pointer_button(&mut self, button: MouseBtn, pressed: bool) {
        if button == MouseBtn::Left {
            self.ui_mouse_down = pressed;
            if pressed {
                self.ui_mouse_pressed = true;
            } else {
                self.ui_mouse_released = true;
            }
        } else if button == MouseBtn::Right {
            self.orbiting = pressed;
        }
        // A click on a panel is not for the game.
        let is_inside = self.viewport_rect.contains(self.ui_mouse_pos);
        if let Some(play) = self.play_runtime.as_mut()
            && (is_inside || !pressed)
        {
            play.input.on_button(button, pressed);
        }
    }

    /// Scrolls the panel under the pointer, otherwise the game gets it or the camera zooms.
    pub fn scroll(&mut self, amount: f32) {
        if self.scene_rect.contains(self.ui_mouse_pos) {
            self.scene_scroll = (self.scene_scroll - amount).max(0.0);
        } else if self.inspector_rect.contains(self.ui_mouse_pos) {
            self.inspector_scroll = (self.inspector_scroll - amount * 24.0).max(0.0);
        } else if let Some(play) = self.play_runtime.as_mut().filter(|_| !self.eject_camera) {
            play.input.on_scroll(amount);
        } else {
            self.camera.zoom(amount);
        }
    }

    /// `command` is Cmd on macOS and Ctrl elsewhere.
    pub fn modifiers(&mut self, shift: bool, command: bool) {
        self.shift = shift;
        self.command = command;
    }

    pub fn key(
        &mut self,
        code: KeyCode,
        pressed: bool,
        text: Option<&str>,
        plugin: &mut dyn GamePlugin,
    ) {
        if pressed && self.text_state.focused_id.is_some() {
            match code {
                KeyCode::Backspace => self.key_backspace = true,
                KeyCode::Enter | KeyCode::NumpadEnter => self.key_enter = true,
                KeyCode::Escape => self.key_escape = true,
                _ if self.command => {}
                _ => {
                    let typed = text.unwrap_or_default().chars();
                    self.typed_chars.extend(typed.filter(|ch| !ch.is_control()));
                }
            }
            return;
        }
        if pressed {
            match code {
                KeyCode::F6 if self.mode == EditorMode::Edit => {
                    let result = self.enter_play(plugin);
                    self.report(result);
                }
                KeyCode::F6 => self.stop_play(),
                KeyCode::F5 => {
                    let result = self.save_scene(&self.scene_path());
                    self.report(result);
                }
                _ if self.mode == EditorMode::Edit => self.edit_shortcut(code),
                _ => {}
            }
        }
        if let (Some(key), Some(play)) = (map_keycode(code), self.play_runtime.as_mut())
            && !matches!(key, InputKey::F5 | InputKey::F6)
        {
            play.input.on_key(key, pressed);
        }
    }

    fn edit_shortcut(&mut self, code: KeyCode) {
        match code {
            KeyCode::KeyZ if self.shift => {
                let result = self.redo();
                self.report(result);
            }
            KeyCode::KeyZ => {
                let result = self.undo();
                self.report(result);
            }
            KeyCode::KeyY => {
                let result = self.redo();
                self.report(result);
            }
            KeyCode::KeyD if self.command => {
                let result = self.duplicate_selected();
                self.report(result);
            }
            KeyCode::Delete | KeyCode::Backspace => {
                let result = self.delete_selected();
                self.report(result);
            }
            KeyCode::Digit2 => {
                self.camera.flat = !self.camera.flat;
                let what = if self.camera.flat { "2D" } else { "3D" };
                self.last_status = format!("{what} view");
            }
            KeyCode::Escape => {
                self.tool = Tool::Select;
                self.menu = None;
            }
            _ => {}
        }
    }
}
