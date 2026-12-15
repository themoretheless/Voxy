//! One physical key map and focus policy for desktop Play and the packaged player.
//! This optional adapter stays out of non-desktop project and archive consumers.
pub mod accessibility;
pub mod controls;
pub mod placement;
mod windows;
pub use windows::event_loop;
pub mod save;
pub mod slots;
use crate::replay::Key;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use voxy_gameplay::{
    BACK, FORWARD, GameplayError, JUMP, LEFT, RIGHT, SceneUiRuntime, UiActionEvent,
};
use voxy_input::{Control, InputError, InputMap};
use voxy_scene::SceneGraph;
use winit::{event::ElementState, keyboard::KeyCode};

impl From<Key> for KeyCode {
    fn from(key: Key) -> Self {
        match key {
            Key::W => Self::KeyW,
            Key::A => Self::KeyA,
            Key::S => Self::KeyS,
            Key::D => Self::KeyD,
            Key::Space => Self::Space,
            Key::ArrowLeft => Self::ArrowLeft,
            Key::ArrowRight => Self::ArrowRight,
            Key::ArrowUp => Self::ArrowUp,
            Key::ArrowDown => Self::ArrowDown,
            Key::Tab => Self::Tab,
            Key::Enter => Self::Enter,
        }
    }
}

#[must_use]
pub fn default_key_map() -> DesktopKeys {
    let bindings = [
        (KeyCode::ArrowLeft as u32, LEFT),
        (KeyCode::KeyA as u32, LEFT),
        (KeyCode::ArrowRight as u32, RIGHT),
        (KeyCode::KeyD as u32, RIGHT),
        (KeyCode::ArrowUp as u32, FORWARD),
        (KeyCode::KeyW as u32, FORWARD),
        (KeyCode::ArrowDown as u32, BACK),
        (KeyCode::KeyS as u32, BACK),
        (KeyCode::Space as u32, JUMP),
    ]
    .into_iter()
    .collect();
    DesktopKeys {
        bindings,
        held: BTreeSet::new(),
    }
}

/// Physical keys can share the same control (for example W and ArrowUp).
/// Keep both sources until the final release, including through a save/load.
#[derive(Debug, Clone)]
pub struct DesktopKeys {
    bindings: BTreeMap<u32, Control>,
    held: BTreeSet<u32>,
}

/// The optional held bit preserves the original slot format for idle keys.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedKeyMapping {
    key: u32,
    device: u32,
    code: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    held: bool,
}

impl DesktopKeys {
    #[must_use]
    pub fn bindings(&self) -> &BTreeMap<u32, Control> {
        &self.bindings
    }

    /// A mapping can be added on capture or installed by an embedding host.
    pub fn insert(&mut self, key: u32, control: Control) {
        self.held.remove(&key);
        self.bindings.insert(key, control);
    }

    /// Drop physical sources together with the input map on focus loss.
    pub fn clear_held(&mut self) {
        self.held.clear();
    }

    /// # Errors
    /// Returns an input error if the logical control cannot be updated.
    pub fn event(
        &mut self,
        input: &mut InputMap,
        key: KeyCode,
        pressed: bool,
    ) -> Result<bool, InputError> {
        let key = key as u32;
        let Some(&control) = self.bindings.get(&key) else {
            return Ok(false);
        };
        if !input.focused() {
            self.clear_held();
            return Ok(false);
        }
        if pressed {
            self.held.insert(key);
        } else {
            self.held.remove(&key);
        }
        let down = pressed
            || self
                .held
                .iter()
                .any(|id| self.bindings.get(id) == Some(&control));
        input.event(control, if down { 1. } else { 0. })?;
        if pressed && input.control_value(control) == 0. {
            // An unbound key can remain in an older host's physical layout.
            self.held.remove(&key);
        }
        Ok(true)
    }

    #[must_use]
    pub fn checkpoint(&self) -> Vec<SavedKeyMapping> {
        self.bindings
            .iter()
            .map(|(&key, control)| SavedKeyMapping {
                key,
                device: control.device,
                code: control.code,
                held: self.held.contains(&key),
            })
            .collect()
    }

    /// # Errors
    /// Rejects duplicate physical keys, non-keyboard sources, and held bits
    /// inconsistent with the restored logical input.
    pub fn restore(records: &[SavedKeyMapping], input: &InputMap) -> Result<Self, InputError> {
        if records.is_empty() {
            return Ok(default_key_map());
        }
        if records.len() > 512 {
            return Err(InputError::Capacity);
        }
        let mut keys = Self {
            bindings: BTreeMap::new(),
            held: BTreeSet::new(),
        };
        for record in records {
            let control = Control {
                device: record.device,
                code: record.code,
            };
            if record.device != 0 || keys.bindings.insert(record.key, control).is_some() {
                return Err(InputError::InvalidBinding);
            }
            if record.held {
                if input.control_value(control) != 1. {
                    return Err(InputError::InvalidValue);
                }
                keys.held.insert(record.key);
            }
        }
        Ok(keys)
    }
}

/// Keyboard state maintained by the native window or the replay adapter.
#[derive(Debug, Clone, Copy)]
pub struct KeyEdge {
    pub code: KeyCode,
    pub state: ElementState,
    pub repeat: bool,
    pub reverse: bool,
}

/// Dispatch an edge to a live UI. The caller must still release a previously
/// held gameplay binding on key-up, even if focus changed in the meantime.
/// # Errors
/// Reports UI admission errors before any new activation.
pub fn ui_key(
    ui: &mut SceneUiRuntime,
    activation_keys: &mut u8,
    scene: &SceneGraph,
    viewport: [f32; 2],
    edge: KeyEdge,
) -> Result<(bool, Option<UiActionEvent>), GameplayError> {
    let code = match edge.code {
        KeyCode::ArrowLeft => Key::ArrowLeft,
        KeyCode::ArrowRight => Key::ArrowRight,
        KeyCode::ArrowUp => Key::ArrowUp,
        KeyCode::ArrowDown => Key::ArrowDown,
        KeyCode::Tab => Key::Tab,
        KeyCode::Enter => Key::Enter,
        KeyCode::Space => Key::Space,
        _ => return Ok((false, None)),
    };
    crate::scene_input::key(
        ui,
        activation_keys,
        scene,
        viewport,
        crate::scene_input::KeyEdge {
            code,
            pressed: edge.state == ElementState::Pressed,
            repeat: edge.repeat,
            reverse: edge.reverse,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn either_key_holds_the_axis_after_checkpoint_restore() {
        for (first, second) in [
            (KeyCode::KeyW, KeyCode::ArrowUp),
            (KeyCode::ArrowUp, KeyCode::KeyW),
        ] {
            let mut keys = default_key_map();
            let mut input = voxy_gameplay::player_input_with_gamepad().unwrap();
            keys.event(&mut input, first, true).unwrap();
            input.finish_frame();
            keys.event(&mut input, second, true).unwrap();
            let saved = serde_json::to_string(&keys.checkpoint()).unwrap();
            let records: Vec<SavedKeyMapping> = serde_json::from_str(&saved).unwrap();
            let mut restored = DesktopKeys::restore(&records, &input).unwrap();
            restored.event(&mut input, first, false).unwrap();
            let still_held = input.state("move_z").unwrap();
            assert!(still_held.held && !still_held.pressed && !still_held.released);
            assert_eq!(still_held.value, -1.);
            restored.event(&mut input, second, false).unwrap();
            assert!(input.state("move_z").unwrap().released);
            assert_eq!(input.state("move_z").unwrap().value, 0.);
        }
    }

    #[test]
    fn old_keyboard_records_restore_but_duplicate_and_stale_held_records_fail() {
        let mut input = voxy_gameplay::player_input_with_gamepad().unwrap();
        let mut keys = default_key_map();
        let mut records = keys.checkpoint();
        let text = serde_json::to_string(&records).unwrap();
        assert!(!text.contains("held"));
        DesktopKeys::restore(&serde_json::from_str::<Vec<_>>(&text).unwrap(), &input).unwrap();
        records.push(records[0].clone());
        assert!(DesktopKeys::restore(&records, &input).is_err());
        keys.event(&mut input, KeyCode::KeyW, true).unwrap();
        let held = keys.checkpoint();
        input.set_focused(false);
        keys.clear_held();
        assert!(DesktopKeys::restore(&held, &input).is_err());
        assert!(!keys.event(&mut input, KeyCode::KeyW, true).unwrap());
        input.set_focused(true);
        keys.event(&mut input, KeyCode::ArrowUp, true).unwrap();
        keys.event(&mut input, KeyCode::ArrowUp, false).unwrap();
        assert!(!input.state("move_z").unwrap().held);
    }
}
