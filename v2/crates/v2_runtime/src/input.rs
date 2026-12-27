use std::collections::HashSet;
use v2_math::Vec2;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum InputKey {
    W,
    A,
    S,
    D,
    Space,
    Shift,
    Up,
    Down,
    Left,
    Right,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Escape,
    F5,
    F6,
    Z,
    Y,
    Period,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum MouseBtn {
    Left,
    Right,
    Middle,
}

/// Viewport-relative input state shared identically between Standalone and Editor viewports.
#[derive(Clone, Debug, Default)]
pub struct InputState {
    pub mouse_pos: Vec2,
    pub mouse_delta: Vec2,
    pub scroll_delta: f32,
    pub viewport_size: Vec2,
    pub viewport_focused: bool,
    pub keys_down: HashSet<InputKey>,
    pub keys_pressed: HashSet<InputKey>,
    pub buttons_down: HashSet<MouseBtn>,
    pub buttons_pressed: HashSet<MouseBtn>,
    pub buttons_released: HashSet<MouseBtn>,
}

impl InputState {
    pub fn key_down(&self, k: InputKey) -> bool {
        self.keys_down.contains(&k)
    }

    pub fn key_pressed(&self, k: InputKey) -> bool {
        self.keys_pressed.contains(&k)
    }

    pub fn mouse_down(&self, b: MouseBtn) -> bool {
        self.buttons_down.contains(&b)
    }

    pub fn mouse_pressed(&self, b: MouseBtn) -> bool {
        self.buttons_pressed.contains(&b)
    }

    pub fn mouse_released(&self, b: MouseBtn) -> bool {
        self.buttons_released.contains(&b)
    }

    pub fn on_key(&mut self, key: InputKey, pressed: bool) {
        if pressed {
            if self.keys_down.insert(key) {
                self.keys_pressed.insert(key);
            }
        } else {
            self.keys_down.remove(&key);
        }
    }

    pub fn on_button(&mut self, btn: MouseBtn, pressed: bool) {
        if pressed {
            if self.buttons_down.insert(btn) {
                self.buttons_pressed.insert(btn);
            }
        } else {
            self.buttons_down.remove(&btn);
            self.buttons_released.insert(btn);
        }
    }

    /// The window is no longer in front, so nobody will tell when the keys come up.
    pub fn release_all(&mut self) {
        self.keys_down.clear();
        self.buttons_released.extend(self.buttons_down.drain());
    }

    /// Forgets what one step has seen.
    pub fn end_step(&mut self) {
        self.mouse_delta = Vec2::ZERO;
        self.scroll_delta = 0.0;
        self.keys_pressed.clear();
        self.buttons_pressed.clear();
        self.buttons_released.clear();
    }
}
