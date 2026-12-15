//! Window-local Play debugging. Never serialize a debugger's pause into a game save.
use crate::*;

impl App {
    fn require_debug_play(&self) -> Result<(), Box<dyn std::error::Error>> {
        if self.standalone
            || self.replay_viewport.is_some()
            || self.play.playing.is_none()
            || self.play.simulation.is_none()
        {
            return Err("Start Play in the editor to debug the game.".into());
        }
        if self.restore_barrier.is_some()
            || self.editor_file_status().is_some()
            || self.snapshot_draft.is_some()
            || self.rebind.is_some()
        {
            return Err("Finish the current editor operation before debugging Play.".into());
        }
        Ok(())
    }

    pub(crate) fn set_play_paused(
        &mut self,
        paused: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.require_debug_play()?;
        if self.play_paused != paused {
            if paused {
                // Release input without serializing a false focus loss. Physical
                // events during inspection must not turn into actions on Resume.
                self.play_paused = true;
                let focused = self.play.player_input.focused();
                self.set_game_focus(false);
                self.set_game_focus(focused);
                self.game_ui_drag = false;
                self.touch_scroll = None;
                self.touch_points.clear();
                self.touch_pan_last = None;
                self.touch_pinch_last = None;
                self.camera_drag = None;
            } else {
                self.clear_play_pause();
            }
            self.refresh_debug_ui();
        }
        Ok(())
    }

    pub(crate) fn clear_play_pause(&mut self) {
        if std::mem::take(&mut self.play_paused) {
            self.play.simulation_time = Instant::now();
            self.audio.set_focus(self.play.player_input.focused());
        }
    }

    pub(crate) fn step_paused_play(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.require_debug_play()?;
        if !self.play_paused {
            return Err("Pause Play before stepping.".into());
        }
        self.advance_game_frame(voxy_scene::SimulationAdvance::SingleStep)?;
        self.refresh_debug_ui();
        Ok(())
    }

    fn refresh_debug_ui(&mut self) {
        if let Some(panels) = &mut self.panels {
            panels.invalidate_presentation();
        }
        self.panel_cache = None;
        self.update_edit_title();
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    pub(super) fn play_debug_key(
        &mut self,
        key: KeyCode,
        repeat: bool,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if self.standalone
            || self.play.playing.is_none()
            || self.replay_viewport.is_some()
            || self.modifiers.shift_key()
            || self.modifiers.alt_key()
            || !(self.modifiers.super_key() || self.modifiers.control_key())
        {
            return Ok(false);
        }
        match key {
            KeyCode::KeyP if !repeat => self.set_play_paused(!self.play_paused)?,
            KeyCode::Period if !repeat => self.step_paused_play()?,
            KeyCode::KeyP | KeyCode::Period => (),
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub(crate) fn inspected_index(&self) -> usize {
        if self.play.playing.is_some()
            && self.inspector == InspectorMode::Profiler
            && let Some(node) = self.inspected_node
            && let Some(index) = self.instances.iter().position(|owner| *owner == node)
        {
            index
        } else {
            self.selected
        }
    }

    pub(crate) fn selected_translation(&self) -> Option<[f32; 3]> {
        let owner = *self.instances.get(self.selected)?;
        Some(self.scene.local(owner).ok()?.translation.to_array())
    }
}
