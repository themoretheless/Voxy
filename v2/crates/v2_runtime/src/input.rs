use crate::actions::{ActionMap, ActionState, Control, HeldAction};
use crate::pad::{MAX_PADS, PadControl, PadState};
use crate::rebind::{ControlsPanel, Overrides};
use crate::replay::TapeEvent;
use std::collections::HashSet;
use v2_ecs::World;
use v2_math::{Color, Vec2};
use v2_ui::game::{UiKeys, UiTaken};
use v2_ui::{Rect, UiDrawList};
use winit::keyboard::KeyCode;

/// Keys with their names in bindings and the physical keys behind them.
macro_rules! keys {
    ($($key:ident $name:literal $($code:ident)?,)*) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
        pub enum InputKey {
            $($key,)*
        }

        impl InputKey {
            pub const ALL: &[Self] = &[$(Self::$key,)*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$key => $name,)*
                }
            }
        }

        pub fn map_keycode(code: KeyCode) -> Option<InputKey> {
            match code {
                $($(KeyCode::$code => Some(InputKey::$key),)?)*
                _ => None,
            }
        }
    };
}

keys! {
    A "A" KeyA, B "B" KeyB, C "C" KeyC, D "D" KeyD, E "E" KeyE, F "F" KeyF, G "G" KeyG,
    H "H" KeyH, I "I" KeyI, J "J" KeyJ, K "K" KeyK, L "L" KeyL, M "M" KeyM, N "N" KeyN,
    O "O" KeyO, P "P" KeyP, Q "Q" KeyQ, R "R" KeyR, S "S" KeyS, T "T" KeyT, U "U" KeyU,
    V "V" KeyV, W "W" KeyW, X "X" KeyX, Y "Y" KeyY, Z "Z" KeyZ,
    Digit0 "0" Digit0, Digit1 "1" Digit1, Digit2 "2" Digit2, Digit3 "3" Digit3,
    Digit4 "4" Digit4, Digit5 "5" Digit5, Digit6 "6" Digit6, Digit7 "7" Digit7,
    Digit8 "8" Digit8, Digit9 "9" Digit9,
    F1 "F1" F1, F2 "F2" F2, F3 "F3" F3, F4 "F4" F4, F5 "F5" F5, F6 "F6" F6, F7 "F7" F7,
    F8 "F8" F8, F9 "F9" F9, F10 "F10" F10, F11 "F11" F11, F12 "F12" F12,
    Up "Up" ArrowUp, Down "Down" ArrowDown, Left "Left" ArrowLeft, Right "Right" ArrowRight,
    Space "Space" Space, Tab "Tab" Tab, Enter "Enter" Enter, Escape "Escape" Escape,
    Backspace "Backspace" Backspace, Insert "Insert" Insert, Delete "Delete" Delete,
    Home "Home" Home, End "End" End, PageUp "PageUp" PageUp, PageDown "PageDown" PageDown,
    CapsLock "CapsLock" CapsLock,
    Minus "Minus" Minus, Equal "Equal" Equal, LeftBracket "LeftBracket" BracketLeft,
    RightBracket "RightBracket" BracketRight, Backslash "Backslash" Backslash,
    Semicolon "Semicolon" Semicolon, Quote "Quote" Quote, Backquote "Backquote" Backquote,
    Comma "Comma" Comma, Period "Period" Period, Slash "Slash" Slash,
    LeftShift "Left Shift" ShiftLeft, RightShift "Right Shift" ShiftRight, Shift "Shift",
    LeftCtrl "Left Ctrl" ControlLeft, RightCtrl "Right Ctrl" ControlRight, Ctrl "Ctrl",
    LeftAlt "Left Alt" AltLeft, RightAlt "Right Alt" AltRight, Alt "Alt",
    LeftSuper "Left Super" SuperLeft, RightSuper "Right Super" SuperRight,
    Num0 "Num 0" Numpad0, Num1 "Num 1" Numpad1, Num2 "Num 2" Numpad2, Num3 "Num 3" Numpad3,
    Num4 "Num 4" Numpad4, Num5 "Num 5" Numpad5, Num6 "Num 6" Numpad6, Num7 "Num 7" Numpad7,
    Num8 "Num 8" Numpad8, Num9 "Num 9" Numpad9, NumPlus "Num Plus" NumpadAdd,
    NumMinus "Num Minus" NumpadSubtract, NumStar "Num Star" NumpadMultiply,
    NumSlash "Num Slash" NumpadDivide, NumPeriod "Num Period" NumpadDecimal,
    NumEnter "Num Enter" NumpadEnter,
}

impl InputKey {
    /// For a key with a twin on the other side: the twin and the name of both.
    pub(crate) fn pair(self) -> Option<(Self, Self)> {
        Some(match self {
            Self::LeftShift => (Self::RightShift, Self::Shift),
            Self::RightShift => (Self::LeftShift, Self::Shift),
            Self::LeftCtrl => (Self::RightCtrl, Self::Ctrl),
            Self::RightCtrl => (Self::LeftCtrl, Self::Ctrl),
            Self::LeftAlt => (Self::RightAlt, Self::Alt),
            Self::RightAlt => (Self::LeftAlt, Self::Alt),
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum MouseBtn {
    Left,
    Right,
    Middle,
}

/// Keys that click the focused element, whatever the scene binds.
const ACTIVATE: [Control; 2] = [Control::Key(InputKey::Enter), Control::Key(InputKey::Space)];

/// Viewport-relative input state shared identically between Standalone and Editor viewports.
/// Games read named actions; keys, buttons and pads are there for tools and special cases.
#[derive(Clone, Debug)]
pub struct InputState {
    pub mouse_pos: Vec2,
    pub mouse_delta: Vec2,
    pub scroll_delta: f32,
    pub viewport_size: Vec2,
    /// Nothing but releases gets through while the window is not in front.
    pub viewport_focused: bool,
    pub keys_down: HashSet<InputKey>,
    pub keys_pressed: HashSet<InputKey>,
    pub keys_released: HashSet<InputKey>,
    pub buttons_down: HashSet<MouseBtn>,
    pub buttons_pressed: HashSet<MouseBtn>,
    pub buttons_released: HashSet<MouseBtn>,
    pads: [PadState; MAX_PADS],
    actions: ActionMap,
    panel: Option<ControlsPanel>,
    /// Keys that went down for the panel and are still held.
    panel_keys: HashSet<InputKey>,
    /// `mouse_pos` is where the pointer was last, so the next motion starts from it.
    pointer_known: bool,
    /// What the devices do, while somebody records it.
    pub(crate) log: Option<Vec<TapeEvent>>,
    /// Held controls that the user interface has taken: the game knows nothing of them.
    taken: Vec<Control>,
    /// Those of them that have come up since the last step.
    let_go: Vec<Control>,
    /// `release_all` was called since the last step.
    cancelled: bool,
}

/// What the devices do, apart from what belongs to the window and the player.
#[derive(Clone, Debug)]
pub(crate) struct Held {
    pub down: Vec<Control>,
    pub pressed: Vec<Control>,
    pub released: Vec<Control>,
    pub taken: Vec<Control>,
    pub let_go: Vec<Control>,
    pub cancelled: bool,
    pub pointer_known: bool,
    pub mouse_pos: Vec2,
    pub mouse_delta: Vec2,
    pub scroll: f32,
    connected: [bool; MAX_PADS],
    pub pads: Vec<(Control, f32)>,
    values: Vec<(Control, f32)>,
    actions: Vec<HeldAction>,
}

v2_ecs::pack!(Held {
    down,
    pressed,
    released,
    taken,
    let_go,
    cancelled,
    pointer_known,
    mouse_pos,
    mouse_delta,
    scroll,
    connected,
    pads,
    values,
    actions
});

impl Default for InputState {
    fn default() -> Self {
        Self {
            mouse_pos: Vec2::ZERO,
            mouse_delta: Vec2::ZERO,
            scroll_delta: 0.0,
            viewport_size: Vec2::ZERO,
            viewport_focused: true,
            keys_down: HashSet::new(),
            keys_pressed: HashSet::new(),
            keys_released: HashSet::new(),
            buttons_down: HashSet::new(),
            buttons_pressed: HashSet::new(),
            buttons_released: HashSet::new(),
            pads: Default::default(),
            actions: ActionMap::default(),
            panel: None,
            panel_keys: HashSet::new(),
            pointer_known: false,
            log: None,
            taken: Vec::new(),
            let_go: Vec::new(),
            cancelled: false,
        }
    }
}

impl InputState {
    pub fn key_down(&self, k: InputKey) -> bool {
        self.keys_down.contains(&k)
    }

    pub fn key_pressed(&self, k: InputKey) -> bool {
        self.keys_pressed.contains(&k)
    }

    pub fn key_released(&self, k: InputKey) -> bool {
        self.keys_released.contains(&k)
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

    /// State of a named action. One that does not exist is at rest and is reported by `problem`.
    pub fn action(&self, name: &str) -> ActionState {
        self.actions.state(name)
    }

    /// The pad with this number, counted from 0.
    pub fn pad(&self, pad: usize) -> PadState {
        self.pads.get(pad).copied().unwrap_or_default()
    }

    /// What is wrong with the bindings or with the name of an action that the game has asked for.
    pub fn problem(&self) -> Option<String> {
        self.actions.problem()
    }

    /// Takes over the `InputAction`s of a world, if they have changed.
    pub fn sync_actions(&mut self, world: &World) {
        self.actions.sync(world);
    }

    /// The same for a world that took the place of another one.
    pub(crate) fn start_over(&mut self, world: &World) {
        self.actions.start_over(world);
    }

    pub fn on_key(&mut self, key: InputKey, pressed: bool) {
        if pressed {
            if !self.viewport_focused || self.panel_keys.contains(&key) {
                return;
            }
            if self.panel.is_some() || key == InputKey::F2 {
                self.panel_keys.insert(key);
                self.panel_key(key);
                return;
            }
        } else {
            self.panel_keys.remove(&key);
        }
        // The one that opens the panel never gets as far as the game.
        if key != InputKey::F2 {
            self.note(TapeEvent::held(Control::Key(key), pressed));
        }
        self.set_key(key, pressed);
        if let Some((twin, both)) = key.pair() {
            self.set_key(both, pressed || self.keys_down.contains(&twin));
        }
    }

    fn set_key(&mut self, key: InputKey, down: bool) {
        if self.is_taken(Control::Key(key), down) {
            return;
        }
        if down {
            if self.keys_down.insert(key) {
                self.keys_pressed.insert(key);
            }
        } else if self.keys_down.remove(&key) {
            self.keys_released.insert(key);
        }
        self.actions.set(Control::Key(key), down as u8 as f32);
    }

    pub fn on_button(&mut self, btn: MouseBtn, pressed: bool) {
        let control = Control::Mouse(btn);
        if pressed {
            let is_free = self.viewport_focused && !self.is_taken(control, true);
            if !is_free || self.panel_takes(control, 1.0) {
                return;
            }
        }
        self.note(TapeEvent::held(control, pressed));
        if pressed {
            if self.buttons_down.insert(btn) {
                self.buttons_pressed.insert(btn);
            }
        } else if self.is_taken(control, false) {
            return;
        } else {
            // The panel may have kept the press for itself.
            if self.buttons_down.remove(&btn) {
                self.buttons_released.insert(btn);
            }
        }
        self.actions.set(control, pressed as u8 as f32);
    }

    /// The pointer is at `p`. The first position is no motion: nobody knows where it came from.
    pub fn on_pointer(&mut self, p: Vec2) {
        if self.pointer_known && self.panel.is_none() {
            self.mouse_delta += p - self.mouse_pos;
        }
        self.note_pointer(p);
        self.pointer_known = true;
        self.mouse_pos = p;
    }

    /// Where the pointer is, if anybody knows.
    pub(crate) fn pointer(&self) -> Option<Vec2> {
        self.pointer_known.then_some(self.mouse_pos)
    }

    fn note(&mut self, event: TapeEvent) {
        if let Some(log) = &mut self.log {
            log.push(event);
        }
    }

    /// One event is enough for all the ways of a quick mouse. Their sum is written down, because
    /// it is not quite the way from the first place to the last.
    fn note_pointer(&mut self, at: Vec2) {
        let delta = self.mouse_delta;
        let is_motion = self.pointer_known && self.panel.is_none();
        if let Some(log) = &mut self.log {
            let is_more = matches!(log.last(), Some(TapeEvent::Mouse(..)));
            if is_more {
                log.pop();
            }
            log.push(TapeEvent::Mouse(
                at,
                (is_more || !is_motion).then_some(delta),
            ));
        }
    }

    /// Begins with what is held now, for somebody who has nothing.
    pub(crate) fn start_log(&mut self) {
        let mut log = Vec::new();
        if self.cancelled || !self.viewport_focused {
            log.push(TapeEvent::Focus(false));
        }
        if self.cancelled && self.viewport_focused {
            log.push(TapeEvent::Focus(true));
        }
        if self.pointer_known {
            log.push(TapeEvent::Mouse(self.mouse_pos, Some(self.mouse_delta)));
        }
        if self.scroll_delta != 0.0 {
            log.push(TapeEvent::Scroll(self.scroll_delta));
        }
        let held = self.held();
        for control in Control::all().filter(|c| !c.is_both()) {
            let [is_down, is_new, is_up] =
                [&held.down, &held.pressed, &held.released].map(|list| list.contains(&control));
            // It has gone down and up again, and maybe down once more.
            if is_new && (is_up || !is_down) {
                log.extend([TapeEvent::Press(control), TapeEvent::Release(control)]);
            }
            if is_down {
                log.push(TapeEvent::Press(control));
            }
        }
        self.log = Some(log);
    }

    /// Whether something else than keys and the mouse acts.
    pub(crate) fn has_more_than_keys(&self) -> bool {
        let is_used = |pad: &PadState| pad.values.iter().any(|v| *v != 0.0);
        self.actions.is_pushed() || self.pads.iter().any(is_used)
    }

    /// Whether the player is changing the keys.
    pub(crate) fn has_panel(&self) -> bool {
        self.panel.is_some()
    }

    pub fn on_scroll(&mut self, amount: f32) {
        if self.panel.is_none() {
            self.note(TapeEvent::Scroll(amount));
            self.scroll_delta += amount;
        }
    }

    /// News from a pad, counted from 0: the raw value of an axis, or how far a button is pressed.
    pub fn on_pad(&mut self, pad: usize, control: PadControl, value: f32) {
        let Some(state) = self.pads.get_mut(pad) else {
            return;
        };
        let value = control.shape(value);
        state.connected = true;
        let news = Control::Pad(pad as u8, control);
        // A stick that comes to rest gets through, like a key that comes up.
        if value != 0.0 && (!self.viewport_focused || self.panel_takes(news, value)) {
            return;
        }
        if self.is_taken(news, value != 0.0) {
            return;
        }
        self.pads[pad].values[control as usize] = value;
        self.actions.set(news, value);
    }

    /// Lets go of everything that this pad holds.
    pub fn disconnect_pad(&mut self, pad: usize) {
        if let Some(state) = self.pads.get_mut(pad) {
            *state = PadState::default();
            for &control in PadControl::ALL {
                self.actions.set(Control::Pad(pad as u8, control), 0.0);
            }
        }
    }

    /// Taps an action without a device.
    pub fn activate(&mut self, name: &str) -> Result<(), String> {
        self.actions.activate(name, self.viewport_focused)
    }

    /// Holds an action at `value` for the next `steps` steps, on top of what the devices do.
    pub fn press_action(&mut self, name: &str, value: f32, steps: u32) -> Result<(), String> {
        self.actions.hold(name, value, steps)
    }

    pub fn set_focused(&mut self, focused: bool) {
        if focused && !self.viewport_focused {
            self.note(TapeEvent::Focus(true));
        }
        self.viewport_focused = focused;
        if !focused {
            self.release_all();
        }
    }

    /// The window is no longer in front, so nobody will tell when the keys come up. What was
    /// pressed and not seen by any step is forgotten.
    pub fn release_all(&mut self) {
        self.note(TapeEvent::Focus(false));
        if self.viewport_focused {
            self.note(TapeEvent::Focus(true));
        }
        self.keys_released.extend(self.keys_down.drain());
        self.buttons_released.extend(self.buttons_down.drain());
        self.keys_pressed.clear();
        self.buttons_pressed.clear();
        self.panel_keys.clear();
        for pad in &mut self.pads {
            pad.values = Default::default();
        }
        self.pointer_known = false;
        (self.mouse_delta, self.scroll_delta) = (Vec2::ZERO, 0.0);
        self.taken.clear();
        self.let_go.clear();
        self.cancelled = true;
        self.actions.release_all();
    }

    /// Forgets what one step has seen.
    pub fn end_step(&mut self) {
        self.mouse_delta = Vec2::ZERO;
        self.scroll_delta = 0.0;
        self.keys_pressed.clear();
        self.keys_released.clear();
        self.buttons_pressed.clear();
        self.buttons_released.clear();
        self.let_go.clear();
        self.cancelled = false;
        self.actions.end_step();
    }

    pub(crate) fn held(&self) -> Held {
        let list = |keys: &HashSet<InputKey>, buttons: &HashSet<MouseBtn>| {
            let is_in = |c: &Control| match c {
                Control::Key(key) => keys.contains(key),
                Control::Mouse(button) => buttons.contains(button),
                Control::Pad(..) => false,
            };
            Control::all().filter(is_in).collect()
        };
        let pads = Control::all().filter_map(|c| match c {
            Control::Pad(pad, control) => Some((c, self.pads[pad as usize].value(control))),
            _ => None,
        });
        let (values, actions) = self.actions.held();
        Held {
            down: list(&self.keys_down, &self.buttons_down),
            pressed: list(&self.keys_pressed, &self.buttons_pressed),
            released: list(&self.keys_released, &self.buttons_released),
            taken: self.taken.clone(),
            let_go: self.let_go.clone(),
            cancelled: self.cancelled,
            pointer_known: self.pointer_known,
            mouse_pos: self.mouse_pos,
            mouse_delta: self.mouse_delta,
            scroll: self.scroll_delta,
            connected: self.pads.map(|p| p.connected),
            pads: pads.filter(|(_, v)| *v != 0.0).collect(),
            values,
            actions,
        }
    }

    /// Puts back what was held. The player's own keys and the window stay as they are.
    pub(crate) fn hold(&mut self, held: Held) {
        for (list, keys, buttons) in [
            (held.down, &mut self.keys_down, &mut self.buttons_down),
            (
                held.pressed,
                &mut self.keys_pressed,
                &mut self.buttons_pressed,
            ),
            (
                held.released,
                &mut self.keys_released,
                &mut self.buttons_released,
            ),
        ] {
            keys.clear();
            buttons.clear();
            for control in list {
                match control {
                    Control::Key(key) => _ = keys.insert(key),
                    Control::Mouse(button) => _ = buttons.insert(button),
                    Control::Pad(..) => {}
                }
            }
        }
        (self.taken, self.let_go) = (held.taken, held.let_go);
        (self.cancelled, self.pointer_known) = (held.cancelled, held.pointer_known);
        (self.mouse_pos, self.mouse_delta) = (held.mouse_pos, held.mouse_delta);
        self.scroll_delta = held.scroll;
        self.pads = held.connected.map(|connected| PadState {
            connected,
            ..PadState::default()
        });
        for (control, value) in held.pads {
            if let Control::Pad(pad, control) = control {
                self.pads[pad as usize].values[control as usize] = value;
            }
        }
        self.actions.hold_all(held.values, held.actions);
    }

    /// Whether the user interface holds a control. It only waits for it to come up.
    fn is_taken(&mut self, control: Control, down: bool) -> bool {
        let Some(i) = self.taken.iter().position(|c| *c == control) else {
            return false;
        };
        if !down {
            self.taken.remove(i);
            self.let_go.push(control);
        }
        true
    }

    /// Keeps a press from the game until it is let go.
    fn take(&mut self, control: Control) {
        let is_down = match control {
            Control::Key(key) => {
                self.keys_pressed.remove(&key);
                self.keys_released.remove(&key);
                self.keys_down.remove(&key)
            }
            Control::Mouse(button) => {
                self.buttons_pressed.remove(&button);
                self.buttons_released.remove(&button);
                self.buttons_down.remove(&button)
            }
            Control::Pad(pad, control) => {
                let value = &mut self.pads[pad as usize].values[control as usize];
                std::mem::take(value) != 0.0
            }
        };
        self.actions.take(control);
        if is_down {
            self.taken.push(control);
        }
    }

    /// What of the input matters to the user interface.
    pub(crate) fn ui_keys(&self) -> UiKeys {
        let tapped = |name: &str| self.actions.get(name).is_some_and(|a| a.state().pressed);
        let left = Control::Mouse(MouseBtn::Left);
        let arrow = |back: InputKey, ahead: InputKey, names: [&str; 2]| {
            let on = |key, name| self.key_pressed(key) || tapped(name);
            on(ahead, names[1]) as i8 - on(back, names[0]) as i8
        };
        let press = self.mouse_pressed(MouseBtn::Left);
        let down = self.mouse_down(MouseBtn::Left) || self.taken.contains(&left);
        let has_pointer = self.pointer_known || press || down;
        let let_go = |c: &Control| ACTIVATE.contains(c) || self.actions.uses("ui_activate", *c);
        let came_up = self.actions.get("ui_activate");
        UiKeys {
            pointer: has_pointer.then_some([self.mouse_pos.x, self.mouse_pos.y]),
            press,
            release: self.mouse_released(MouseBtn::Left) || self.let_go.contains(&left),
            down,
            arrows: [
                arrow(InputKey::Left, InputKey::Right, ["ui_left", "ui_right"]),
                arrow(InputKey::Up, InputKey::Down, ["ui_up", "ui_down"]),
            ],
            walk: match (
                self.key_pressed(InputKey::Tab),
                self.key_down(InputKey::Shift),
            ) {
                (false, _) => 0,
                (true, false) => 1,
                (true, true) => -1,
            },
            activate: ACTIVATE.iter().any(|c| self.is_new(*c)) || tapped("ui_activate"),
            activate_release: self.let_go.iter().any(let_go)
                || self.keys_released.contains(&InputKey::Enter)
                || self.keys_released.contains(&InputKey::Space)
                || came_up.is_some_and(|a| a.state().released),
            toggle: tapped("ui_toggle_nav"),
            cancel: self.cancelled || !self.viewport_focused,
        }
    }

    /// Whether a key or button went down since the last step.
    fn is_new(&self, control: Control) -> bool {
        match control {
            Control::Key(key) => self.key_pressed(key),
            Control::Mouse(button) => self.mouse_pressed(button),
            Control::Pad(..) => false,
        }
    }

    /// Hides from the game what the user interface has made use of.
    pub(crate) fn hide_taken(&mut self, taken: UiTaken) {
        let arrows = [
            InputKey::Up,
            InputKey::Down,
            InputKey::Left,
            InputKey::Right,
        ];
        let arrows = arrows.map(Control::Key);
        let names = ["ui_up", "ui_down", "ui_left", "ui_right"];
        for (on, keys, names) in [
            (taken.press, &[Control::Mouse(MouseBtn::Left)][..], &[][..]),
            (taken.walk, &[Control::Key(InputKey::Tab)], &[]),
            (taken.arrows, &arrows, &names),
            (taken.activate, &ACTIVATE, &["ui_activate"]),
        ] {
            if !on {
                continue;
            }
            for &key in keys {
                if self.is_new(key) {
                    self.take(key);
                }
            }
            for name in names {
                for control in self.actions.pushed_now(name) {
                    self.take(control);
                }
            }
        }
    }

    /// The player's own keys.
    pub fn overrides(&self) -> &Overrides {
        self.actions.overrides()
    }

    pub fn set_overrides(&mut self, overrides: Overrides) {
        self.actions.set_overrides(overrides);
    }

    /// The panel for changing keys, which `F2` opens. The game stands still behind it.
    pub fn panel_open(&self) -> bool {
        self.panel.is_some()
    }

    /// The text of the open panel.
    pub fn panel_lines(&self) -> Vec<String> {
        let panel = self.panel.as_ref();
        panel.map_or(Vec::new(), |p| p.lines(&self.actions))
    }

    /// Draws the panel, if it is open, in the middle of `area`.
    pub fn draw_panel(&self, ui: &mut UiDrawList, area: Rect) {
        let lines = self.panel_lines();
        if lines.is_empty() {
            return;
        }
        let width = lines.iter().map(|l| UiDrawList::text_width(l, 1.25));
        let width = width.fold(420.0f32, f32::max).min(area.w - 48.0) + 32.0;
        let height = lines.len() as f32 * 22.0 + 24.0;
        let x = area.x + ((area.w - width) * 0.5).max(0.0);
        let y = area.y + ((area.h - height) * 0.5).max(0.0);
        ui.rect(x, y, width, height, Color::rgba(0.04, 0.06, 0.09, 0.94));
        ui.rect_outline(x, y, width, height, 1.0, Color::hex(0x3FB9B0));
        ui.push_clip(x, y, width, height);
        for (i, line) in lines.iter().enumerate() {
            let color = if line.starts_with('>') {
                0x3FB9B0
            } else {
                0xE6EDF3
            };
            let y = y + 16.0 + i as f32 * 22.0;
            ui.text(x + 16.0, y, line, 1.25, Color::hex(color));
        }
        ui.pop_clip();
    }

    fn panel_key(&mut self, key: InputKey) {
        let Some(mut panel) = self.panel.take() else {
            self.panel = ControlsPanel::open(&self.actions);
            return;
        };
        if panel.press(key, &mut self.actions) {
            self.panel = Some(panel);
        }
    }

    /// Whether the panel is open and so keeps this from the game.
    fn panel_takes(&mut self, control: Control, value: f32) -> bool {
        let Some(panel) = &mut self.panel else {
            return false;
        };
        if value.abs() > 0.5 {
            panel.capture(control, value.signum(), &mut self.actions);
        }
        true
    }
}
