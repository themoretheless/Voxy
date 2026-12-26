//! Browser pointer/wheel entry points for the running project. Split from
//! `project_game.rs` to stay inside the production line budget.

use super::ProjectGame;
use wasm_bindgen::JsValue;

impl ProjectGame {
    pub(crate) fn pointer_move(&mut self, pos: [f32; 2]) -> Result<bool, JsValue> {
        self.interface.pointer_move(&mut self.loaded.graph, pos)
    }

    pub(crate) fn pointer_leave(&mut self) {
        self.interface.pointer_leave();
    }

    pub(crate) fn pointer_wheel(
        &mut self,
        pos: [f32; 2],
        delta: [f32; 2],
    ) -> Result<bool, JsValue> {
        self.interface.wheel(&mut self.loaded.graph, pos, delta)
    }

    pub(crate) fn pointer_down(&mut self, pos: [f32; 2], shift: bool) -> Result<bool, JsValue> {
        self.interface
            .pointer_down(&mut self.loaded.graph, pos, shift)
    }

    pub(crate) fn pointer_up(&mut self, pos: [f32; 2]) -> Result<bool, JsValue> {
        self.interface.pointer_up(&mut self.loaded.graph, pos)
    }

    pub(crate) fn pointer_cancel(&mut self) {
        self.interface.pointer_cancel();
    }
}
