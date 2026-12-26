//! Shared keyboard rebinding for both desktop hosts.
use super::DesktopKeys;
use voxy_input::{Control, InputMap, rebind::RebindSession};
use winit::keyboard::KeyCode;

#[derive(Debug)]
struct Row {
    action: String,
    direction: Option<i8>,
}

impl Row {
    fn label(&self) -> String {
        match (self.action.as_str(), self.direction) {
            ("move_x", Some(-1)) => "move left".into(),
            ("move_x", Some(1)) => "move right".into(),
            ("move_z", Some(-1)) => "move forward".into(),
            ("move_z", Some(1)) => "move back".into(),
            ("look_x", Some(-1)) => "look left".into(),
            ("look_x", Some(1)) => "look right".into(),
            ("look_y", Some(-1)) => "look up".into(),
            ("look_y", Some(1)) => "look down".into(),
            _ => self.action.replace('_', " "),
        }
    }
}

/// A physical key code for extra bindings. Desktop adapters store the layout in slots.
#[must_use]
pub fn key_control(key: KeyCode) -> Control {
    Control {
        device: 0,
        code: 1000 + key as u32,
    }
}

#[must_use]
pub fn describe_control(control: Control) -> String {
    if control.device != 0 {
        return match control {
            voxy_gameplay::GAMEPAD_X => "Pad LX".into(),
            voxy_gameplay::GAMEPAD_Z => "Pad LY".into(),
            voxy_gameplay::GAMEPAD_LOOK_X => "Pad RX".into(),
            voxy_gameplay::GAMEPAD_LOOK_Y => "Pad RY".into(),
            voxy_gameplay::GAMEPAD_START => "Pad Start".into(),
            voxy_gameplay::GAMEPAD_JUMP => "Pad South".into(),
            _ => format!("Pad {}", control.code),
        };
    }
    match control.code {
        1 => "LEFT/A".into(),
        2 => "RIGHT/D".into(),
        3 => "FORWARD/W".into(),
        4 => "BACK/S".into(),
        5 => "JUMP/Space".into(),
        code => key_name(code).unwrap_or_else(|| format!("Key {code}")),
    }
}

fn key_name(code: u32) -> Option<String> {
    use KeyCode as K;
    [
        K::KeyA,
        K::KeyB,
        K::KeyC,
        K::KeyD,
        K::KeyE,
        K::KeyF,
        K::KeyG,
        K::KeyH,
        K::KeyI,
        K::KeyJ,
        K::KeyK,
        K::KeyL,
        K::KeyM,
        K::KeyN,
        K::KeyO,
        K::KeyP,
        K::KeyQ,
        K::KeyR,
        K::KeyS,
        K::KeyT,
        K::KeyU,
        K::KeyV,
        K::KeyW,
        K::KeyX,
        K::KeyY,
        K::KeyZ,
        K::Digit0,
        K::Digit1,
        K::Digit2,
        K::Digit3,
        K::Digit4,
        K::Digit5,
        K::Digit6,
        K::Digit7,
        K::Digit8,
        K::Digit9,
        K::Space,
        K::ArrowLeft,
        K::ArrowRight,
        K::ArrowDown,
        K::ArrowUp,
        K::ShiftLeft,
        K::ShiftRight,
        K::ControlLeft,
        K::ControlRight,
    ]
    .into_iter()
    .find(|&key| key_control(key).code == code)
    .map(|key| {
        format!("{key:?}")
            .trim_start_matches("Key")
            .trim_start_matches("Digit")
            .to_owned()
    })
}

// Derive the label from the live key map. Once e.g. W is assigned to
// Jump, the default Forward control may have only the up arrow left.
fn physical_label(control: Control, keys: &DesktopKeys) -> Option<String> {
    if control.device != 0 {
        return Some(describe_control(control));
    }
    let names = keys
        .bindings()
        .iter()
        .filter(|(_, binding)| **binding == control)
        .map(|(&key, _)| {
            key.checked_add(1000)
                .and_then(key_name)
                .unwrap_or_else(|| format!("Key {key}"))
        })
        .collect::<Vec<_>>();
    if control == voxy_gameplay::JUMP && names == ["Space"] {
        return Some(describe_control(control));
    }
    (!names.is_empty()).then(|| names.join("/"))
}

#[derive(Debug)]
pub struct RebindPanel {
    rows: Vec<Row>,
    selected: usize,
    capturing: bool,
    notice: Option<String>,
}

impl RebindPanel {
    #[must_use]
    pub fn new(input: &InputMap) -> Option<Self> {
        let mut rows = Vec::new();
        for action in input.action_names() {
            if matches!(action, "move_x" | "move_z" | "look_x" | "look_y") {
                for direction in [-1, 1] {
                    rows.push(Row {
                        action: action.into(),
                        direction: Some(direction),
                    });
                }
            } else {
                rows.push(Row {
                    action: action.into(),
                    direction: None,
                });
            }
        }
        (!rows.is_empty()).then_some(Self {
            rows,
            selected: 0,
            capturing: false,
            notice: None,
        })
    }

    /// Returns false when the modal should close. Repeated key-down edges are
    /// filtered by the host so Enter cannot bind itself during capture.
    #[must_use]
    pub fn press(&mut self, key: KeyCode, input: &mut InputMap, keys: &mut DesktopKeys) -> bool {
        match key {
            KeyCode::Escape if self.capturing => {
                self.capturing = false;
                self.notice = Some("Capture cancelled".into());
            }
            KeyCode::Escape | KeyCode::F2 => return false,
            KeyCode::ArrowUp if !self.capturing => self.selected = self.selected.saturating_sub(1),
            KeyCode::ArrowDown if !self.capturing => {
                self.selected = (self.selected + 1).min(self.rows.len() - 1);
            }
            KeyCode::Enter if !self.capturing => {
                self.capturing = true;
                self.notice = None;
            }
            _ if self.capturing => self.capture(key, input, keys),
            _ => {}
        }
        true
    }

    fn capture(&mut self, key: KeyCode, input: &mut InputMap, keys: &mut DesktopKeys) {
        if matches!(
            key,
            KeyCode::F5
                | KeyCode::F6
                | KeyCode::F9
                | KeyCode::F10
                | KeyCode::F11
                | KeyCode::F12
                | KeyCode::KeyP
                | KeyCode::Tab
                | KeyCode::Enter
        ) {
            self.notice = Some("Reserved key. Choose another".into());
            return;
        }
        let row = &self.rows[self.selected];
        let control = key_control(key);
        let result = (|| {
            let mut session = RebindSession::begin(input, &row.action)?;
            session.capture_scaled(input, control, f32::from(row.direction.unwrap_or(1)))?;
            session.apply(input, true)
        })();
        match result {
            Ok(()) => {
                keys.insert(key as u32, control);
                self.capturing = false;
                self.notice = Some(format!("{} > {}", row.label(), describe_control(control)));
            }
            Err(error) => self.notice = Some(error.to_string()),
        }
    }

    #[must_use]
    pub fn lines(&self, input: &InputMap, keys: &DesktopKeys) -> Vec<String> {
        let mut lines = vec!["REBIND CONTROLS  /  F2 or Esc close".to_owned()];
        // Keep the selected action visible even on the minimum-size window.
        let start = self
            .selected
            .saturating_sub(4)
            .min(self.rows.len().saturating_sub(8));
        for (index, row) in self.rows.iter().enumerate().skip(start).take(8) {
            let bindings = input
                .bindings(&row.action)
                .unwrap_or_default()
                .iter()
                .filter(|b| {
                    row.direction
                        .is_none_or(|dir| b.control.device != 0 || (dir < 0) == (b.scale < 0.))
                })
                .filter_map(|binding| physical_label(binding.control, keys))
                .collect::<Vec<_>>()
                .join("  ");
            let marker = if self.selected == index { ">" } else { " " };
            lines.push(format!("{marker} {}: {bindings}", row.label()));
        }
        if self.capturing {
            lines.push(format!(
                "Press a key for {}...",
                self.rows[self.selected].label()
            ));
        } else {
            lines.push("Enter: rebind   Up/Down: select".to_owned());
        }
        if let Some(notice) = &self.notice {
            lines.push(notice.clone());
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assigning_a_default_key_leaves_only_the_remaining_alias_on_the_old_row() {
        let mut input = voxy_gameplay::player_input_with_gamepad().unwrap();
        let mut keys = super::super::default_key_map();
        let mut panel = RebindPanel::new(&input).unwrap();
        panel.selected = panel
            .rows
            .iter()
            .position(|row| row.action == "jump")
            .unwrap();
        assert!(panel.press(KeyCode::Enter, &mut input, &mut keys));
        assert!(panel.press(KeyCode::KeyW, &mut input, &mut keys));
        assert_eq!(
            physical_label(voxy_gameplay::FORWARD, &keys).as_deref(),
            Some("ArrowUp")
        );
        assert!(
            panel
                .lines(&input, &keys)
                .iter()
                .any(|line| line.starts_with("> jump:") && line.contains(" W"))
        );
        keys.event(&mut input, KeyCode::KeyW, true).unwrap();
        assert!(input.state("jump").unwrap().held);
        assert_eq!(input.state("move_z").unwrap().value, 0.);
        keys.event(&mut input, KeyCode::ArrowUp, true).unwrap();
        assert_eq!(input.state("move_z").unwrap().value, -1.);
    }

    #[test]
    fn desktop_defaults_allow_real_signed_binding_and_conflict_replacement() {
        let mut input = voxy_gameplay::player_input_with_gamepad().unwrap();
        let mut keys = super::super::default_key_map();
        let mut panel = RebindPanel::new(&input).unwrap();
        for (action, direction) in [("move_z", Some(-1)), ("jump", None)] {
            panel.selected = panel
                .rows
                .iter()
                .position(|row| row.action == action && row.direction == direction)
                .unwrap();
            assert!(panel.press(KeyCode::Enter, &mut input, &mut keys));
            assert!(panel.press(KeyCode::F5, &mut input, &mut keys));
            assert!(panel.capturing);
            assert!(panel.press(KeyCode::KeyQ, &mut input, &mut keys));
            assert!(!panel.capturing);
            keys.event(&mut input, KeyCode::KeyQ, true).unwrap();
            assert_eq!(
                input.state("move_z").unwrap().value,
                if direction.is_some() { -1. } else { 0. }
            );
            assert_eq!(input.state("jump").unwrap().held, direction.is_none());
            keys.event(&mut input, KeyCode::KeyQ, false).unwrap();
        }
        assert!(!panel.press(KeyCode::Escape, &mut input, &mut keys));
        assert_ne!(
            describe_control(voxy_gameplay::GAMEPAD_X),
            describe_control(voxy_gameplay::LEFT)
        );
    }
}
