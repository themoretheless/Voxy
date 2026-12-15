//! Adapter from portable input tapes to the live standalone runtime.
use crate::runtime::{FIXED_DT, StandaloneRuntime};
use glam::Vec2;
use voxy_player::{
    desktop::KeyEdge,
    replay::{Action, ReplayHost},
};
use winit::event::ElementState;

impl ReplayHost for StandaloneRuntime {
    fn input(&mut self, action: Action, viewport: [u32; 2]) -> Result<(), String> {
        let viewport = viewport.map(|n| n as f32);
        match action {
            Action::Click(pos) => {
                // Replay clicks have no Shift modifier (the portable tape
                // schema stays unchanged), so they use plain-click semantics:
                // place the caret and collapse any selection. Shift+click
                // selection extension is delivered by live desktop pointer
                // input through `Runtime::ui_pointer_press_with_shift_at`.
                self.click_ui_at(pos.map(|n| n as f32), viewport)?;
            }
            Action::Press(key) | Action::Release(key) => {
                let pressed = matches!(action, Action::Press(_));
                let code = key.into();
                let edge = KeyEdge {
                    code,
                    state: if pressed {
                        ElementState::Pressed
                    } else {
                        ElementState::Released
                    },
                    repeat: false,
                    reverse: false,
                };
                let (consumed, event) = self.ui_key_at(edge, viewport)?;
                if let Some(event) = event {
                    self.trigger_ui_action(event)?;
                }
                if !consumed || !pressed {
                    self.set_key(code, pressed)?;
                }
            }
        }
        Ok(())
    }

    fn step(&mut self, viewport: [u32; 2]) -> Result<(), String> {
        let steps = self.advance(FIXED_DT, Vec2::from_array(viewport.map(|n| n as f32)), None)?;
        if steps != 1 {
            return Err(format!("expected one fixed tick, got {steps}"));
        }
        Ok(())
    }

    fn observe(&self) -> Result<(u64, String, voxy_scene::SceneDocument), String> {
        let document = self.capture_scene().map_err(|e| e.to_string())?;
        Ok((self.ticks, self.project.active_scene_path.clone(), document))
    }
}
