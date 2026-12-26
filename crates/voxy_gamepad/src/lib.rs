//! Native desktop gamepad events mapped onto the platform-neutral input map.
//!
//! The first connected pad drives the existing player actions: left-stick X/Z
//! and the south button use the shared gamepad controls, while additional
//! buttons/axes receive stable codes for project-specific bindings.
use gilrs::ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder, Replay, Ticks};
use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};
use voxy_input::{Control, InputMap};

/// Left-stick X control code (matches `voxy_gameplay::GAMEPAD_X`).
pub const AXIS_MOVE_X: u32 = 1;
/// Left-stick Y control code (matches `voxy_gameplay::GAMEPAD_Z`).
pub const AXIS_MOVE_Z: u32 = 2;
/// South/action button code (matches `voxy_gameplay::GAMEPAD_JUMP`).
pub const BUTTON_JUMP: u32 = 3;
pub const BUTTON_EAST: u32 = 10;
pub const BUTTON_NORTH: u32 = 11;
pub const BUTTON_WEST: u32 = 12;
pub const BUTTON_LEFT_TRIGGER: u32 = 13;
pub const BUTTON_RIGHT_TRIGGER: u32 = 14;
pub const BUTTON_SELECT: u32 = 15;
pub const BUTTON_START: u32 = 16;
pub const BUTTON_DPAD_UP: u32 = 17;
pub const BUTTON_DPAD_DOWN: u32 = 18;
pub const BUTTON_DPAD_LEFT: u32 = 19;
pub const BUTTON_DPAD_RIGHT: u32 = 20;
pub const BUTTON_LEFT_THUMB: u32 = 21;
pub const BUTTON_RIGHT_THUMB: u32 = 22;
pub const AXIS_RIGHT_X: u32 = 4;
pub const AXIS_RIGHT_Y: u32 = 5;
pub const AXIS_DPAD_X: u32 = 6;
pub const AXIS_DPAD_Y: u32 = 7;
const DEADZONE: f32 = 0.15;

pub struct GamepadAdapter {
    gilrs: Gilrs,
    effects: Vec<Effect>,
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "gilrs/ff internals are not part of the public debug view"
)]
impl std::fmt::Debug for GamepadAdapter {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GamepadAdapter")
            .field("effects", &self.effects.len())
            .finish()
    }
}

impl GamepadAdapter {
    /// # Errors
    /// Propagates native gamepad-backend initialization failures.
    pub fn new() -> Result<Self, String> {
        Gilrs::new()
            .map(|gilrs| Self {
                gilrs,
                effects: Vec::new(),
            })
            .map_err(|error| format!("gamepad backend: {error}"))
    }

    /// Number of currently connected native pads.
    #[must_use]
    pub fn connected_count(&self) -> usize {
        self.gilrs.gamepads().count()
    }

    /// Native pad names in backend order.
    #[must_use]
    pub fn connected_names(&self) -> Vec<String> {
        self.gilrs
            .gamepads()
            .map(|(_, pad)| pad.name().to_owned())
            .collect()
    }

    /// Discards queued native events without touching an input map.
    pub fn drain(&mut self) {
        while self.gilrs.next_event().is_some() {}
    }

    /// Plays a strong+weak rumble pulse on every force-feedback-capable pad.
    /// `strength` is clamped to `[0, 1]`; zero clears active pulses.
    /// # Errors
    /// Rejects nonfinite strength/zero duration and backend effect failures.
    pub fn rumble(&mut self, strength: f32, duration_ms: u32) -> Result<(), String> {
        let (magnitude, duration_ms) = validated_rumble(strength, duration_ms)?;
        self.effects.clear();
        if magnitude == 0 {
            return Ok(());
        }
        let pads: Vec<GamepadId> = self
            .gilrs
            .gamepads()
            .filter_map(|(id, pad)| pad.is_ff_supported().then_some(id))
            .collect();
        if pads.is_empty() {
            return Err("no force-feedback gamepad".into());
        }
        let duration = Ticks::from_ms(duration_ms);
        let effect = EffectBuilder::new()
            .add_effect(BaseEffect {
                kind: BaseEffectType::Strong { magnitude },
                scheduling: Replay {
                    play_for: duration,
                    ..Default::default()
                },
                envelope: Default::default(),
            })
            .add_effect(BaseEffect {
                kind: BaseEffectType::Weak { magnitude },
                scheduling: Replay {
                    play_for: duration,
                    ..Default::default()
                },
                envelope: Default::default(),
            })
            .gamepads(&pads)
            .finish(&mut self.gilrs)
            .map_err(|error| format!("gamepad effect: {error}"))?;
        effect
            .play()
            .map_err(|error| format!("gamepad rumble: {error}"))?;
        self.effects.push(effect);
        Ok(())
    }

    /// Drains every queued native event into `input`. A disconnected pad clears
    /// its controls so held actions cannot survive removal.
    /// # Errors
    /// Propagates input-map admission failures (capacity/control validation).
    pub fn poll(&mut self, input: &mut InputMap) -> Result<(), String> {
        while let Some(event) = self.gilrs.next_event() {
            let device = u32::try_from(usize::from(event.id))
                .ok()
                .and_then(|id| id.checked_add(1))
                .ok_or_else(|| "gamepad device overflow".to_owned())?;
            match event.event {
                EventType::ButtonPressed(button, _) => {
                    if let Some(code) = button_code(button) {
                        apply_control(input, device, code, 1.0)?;
                    }
                }
                EventType::ButtonReleased(button, _) => {
                    if let Some(code) = button_code(button) {
                        apply_control(input, device, code, 0.0)?;
                    }
                }
                EventType::ButtonChanged(button, value, _) => {
                    if let Some(code) = button_code(button) {
                        apply_control(input, device, code, value)?;
                    }
                }
                EventType::AxisChanged(axis, value, _) => {
                    if let Some(code) = axis_code(axis) {
                        // gilrs reports stick-up as negative Y; `move_z` uses the
                        // same negative-forward convention as the keyboard.
                        apply_control(input, device, code, axis_value(code, value))?;
                    }
                }
                EventType::Disconnected => input.disconnect(device),
                _ => {}
            }
        }
        Ok(())
    }
}

fn button_code(button: Button) -> Option<u32> {
    Some(match button {
        Button::South => BUTTON_JUMP,
        Button::East => BUTTON_EAST,
        Button::North => BUTTON_NORTH,
        Button::West => BUTTON_WEST,
        Button::LeftTrigger | Button::LeftTrigger2 => BUTTON_LEFT_TRIGGER,
        Button::RightTrigger | Button::RightTrigger2 => BUTTON_RIGHT_TRIGGER,
        Button::Select => BUTTON_SELECT,
        Button::Start => BUTTON_START,
        Button::DPadUp => BUTTON_DPAD_UP,
        Button::DPadDown => BUTTON_DPAD_DOWN,
        Button::DPadLeft => BUTTON_DPAD_LEFT,
        Button::DPadRight => BUTTON_DPAD_RIGHT,
        Button::LeftThumb => BUTTON_LEFT_THUMB,
        Button::RightThumb => BUTTON_RIGHT_THUMB,
        _ => return None,
    })
}

pub fn validated_rumble(strength: f32, duration_ms: u32) -> Result<(u16, u32), String> {
    if !strength.is_finite() || duration_ms == 0 || duration_ms > 5_000 {
        return Err("invalid gamepad rumble".into());
    }
    let magnitude = (strength.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16;
    Ok((magnitude, duration_ms))
}

/// Stable project-facing code for a native axis.
#[must_use]
pub fn axis_code(axis: Axis) -> Option<u32> {
    Some(match axis {
        Axis::LeftStickX => AXIS_MOVE_X,
        Axis::LeftStickY => AXIS_MOVE_Z,
        Axis::RightStickX => AXIS_RIGHT_X,
        Axis::RightStickY => AXIS_RIGHT_Y,
        Axis::DPadX => AXIS_DPAD_X,
        Axis::DPadY => AXIS_DPAD_Y,
        _ => return None,
    })
}

fn axis_value(code: u32, value: f32) -> f32 {
    if code == AXIS_RIGHT_Y { -value } else { value }
}

fn apply_control(input: &mut InputMap, device: u32, code: u32, value: f32) -> Result<(), String> {
    let value = if !value.is_finite() || value.abs() < DEADZONE {
        0.0
    } else {
        value.clamp(-1.0, 1.0)
    };
    input
        .event(Control { device, code }, value)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_buttons_and_axes_have_stable_codes() {
        assert_eq!(button_code(Button::South), Some(BUTTON_JUMP));
        assert_eq!(button_code(Button::Start), Some(BUTTON_START));
        assert_eq!(button_code(Button::Unknown), None);
        assert_eq!(axis_code(Axis::LeftStickX), Some(AXIS_MOVE_X));
        assert_eq!(axis_code(Axis::LeftStickY), Some(AXIS_MOVE_Z));
        assert_eq!(axis_code(Axis::Unknown), None);
    }

    #[test]
    fn left_stick_up_stays_forward_and_right_y_is_inverted() {
        assert_eq!(axis_value(AXIS_MOVE_Z, -1.0), -1.0);
        assert_eq!(axis_value(AXIS_MOVE_X, 0.5), 0.5);
        assert_eq!(axis_value(AXIS_RIGHT_Y, -0.5), 0.5);
    }

    #[test]
    fn values_are_clamped_deadzoned_and_disconnect_clears_controls() {
        let mut input = InputMap::new(8, 8);
        input
            .bind(
                "move_x",
                vec![voxy_input::Binding {
                    control: Control {
                        device: 1,
                        code: AXIS_MOVE_X,
                    },
                    scale: 1.0,
                }],
            )
            .unwrap();
        apply_control(&mut input, 1, AXIS_MOVE_X, 0.05).unwrap();
        assert_eq!(input.state("move_x").unwrap().value, 0.0);
        apply_control(&mut input, 1, AXIS_MOVE_X, 2.0).unwrap();
        assert_eq!(input.state("move_x").unwrap().value, 1.0);
        input.disconnect(1);
        assert_eq!(input.state("move_x").unwrap().value, 0.0);
        apply_control(&mut input, 1, AXIS_MOVE_X, f32::NAN).unwrap();
        assert_eq!(input.state("move_x").unwrap().value, 0.0);
    }

    #[test]
    fn rumble_validation_clamps_and_rejects_bad_input() {
        assert_eq!(validated_rumble(0.5, 80).unwrap().1, 80);
        assert_eq!(validated_rumble(2.0, 80).unwrap().0, u16::MAX);
        assert_eq!(validated_rumble(-1.0, 80).unwrap().0, 0);
        assert!(validated_rumble(f32::NAN, 80).is_err());
        assert!(validated_rumble(0.5, 0).is_err());
        assert!(validated_rumble(0.5, 10_000).is_err());
    }
}
