//! Scene UI has first refusal. One finger per gesture bounds input state and
//! keeps the UI pointer independent of the movement and orbit fingers.
use crate::runtime::StandaloneRuntime;
use glam::Vec2;
use voxy_player::desktop::KeyEdge;
use winit::{
    event::{ElementState, TouchPhase},
    keyboard::KeyCode,
};

const KEYS: [KeyCode; 5] = [
    KeyCode::KeyW,
    KeyCode::KeyA,
    KeyCode::KeyS,
    KeyCode::KeyD,
    KeyCode::Space,
];
const JUMP: u8 = 1 << 4;

#[derive(Default)]
pub(super) struct Controls {
    pub(super) ui: Option<u64>,
    #[cfg(feature = "mobile-qa")]
    pub(super) dispatched: u64,
    movement: Option<(u64, Vec2)>,
    look: Option<(u64, Vec2, Vec2, bool)>,
    touch: u8,
    keys: u8,
}

fn axes(displacement: Vec2, threshold: f32) -> u8 {
    let d = displacement;
    u8::from(d.y < -threshold)
        | (u8::from(d.x < -threshold) << 1)
        | (u8::from(d.y > threshold) << 2)
        | (u8::from(d.x > threshold) << 3)
}

impl Controls {
    // Each source may hold the same physical binding independently.
    fn publish(
        &mut self,
        runtime: &mut StandaloneRuntime,
        touch: u8,
        keys: u8,
    ) -> Result<(), String> {
        let next = touch | keys;
        let changed = (self.touch | self.keys) ^ next;
        for (i, k) in KEYS.iter().enumerate() {
            if changed & (1 << i) != 0 {
                runtime.set_key(*k, next & (1 << i) != 0)?;
            }
        }
        self.touch = touch;
        self.keys = keys;
        Ok(())
    }

    pub(super) fn resized(&mut self, runtime: &mut StandaloneRuntime) -> Result<(), String> {
        // Existing touch coordinates no longer refer to the same UI or camera.
        // Release the touch contribution without cancelling a held hardware key.
        if self.ui.take().is_some() {
            runtime.ui.cancel();
            runtime.ui.pointer_move(None);
        }
        self.movement = None;
        self.look = None;
        self.publish(runtime, 0, self.keys)
    }

    pub(super) fn after_step(&mut self, runtime: &mut StandaloneRuntime) -> Result<(), String> {
        self.publish(runtime, self.touch & !JUMP, self.keys)
    }

    pub(super) fn key(
        &mut self,
        runtime: &mut StandaloneRuntime,
        edge: KeyEdge,
        size: Vec2,
    ) -> Result<(), String> {
        let code = edge.code;
        let pressed = edge.state == ElementState::Pressed;
        let (consumed, event) = runtime.ui_key_at(edge, size.to_array())?;
        if let Some(event) = event {
            runtime.trigger_ui_action(event)?;
        }
        if !pressed || !consumed {
            if let Some(i) = KEYS.iter().position(|k| *k == code) {
                let keys = if pressed {
                    self.keys | (1 << i)
                } else {
                    self.keys & !(1 << i)
                };
                self.publish(runtime, self.touch, keys)?;
            } else {
                runtime.set_key(code, pressed)?;
            }
        }
        Ok(())
    }

    pub(super) fn touch(
        &mut self,
        runtime: &mut StandaloneRuntime,
        id: u64,
        phase: TouchPhase,
        p: Vec2,
        size: Vec2,
    ) -> Result<(), String> {
        if !p.is_finite() || size.min_element() <= 0.0 {
            return Ok(());
        }
        let viewport = size.to_array();
        if phase == TouchPhase::Started {
            // A gesture begun in a system margin must not become a jump or
            // a HUD press. Keep routing releases of gestures begun inside.
            if p.min_element() < 0. || !p.cmplt(size).all() {
                return Ok(());
            }
            if self.ui == Some(id)
                || self.movement.is_some_and(|t| t.0 == id)
                || self.look.is_some_and(|t| t.0 == id)
            {
                return Ok(());
            }
            if self.ui.is_none() && runtime.ui_pointer_press_at(p.to_array(), viewport)? {
                self.ui = Some(id);
            } else if p.x < size.x * 0.5 {
                self.movement.get_or_insert((id, p));
            } else {
                self.look.get_or_insert((id, p, p, false));
            }
            return Ok(());
        }
        if self.ui == Some(id) {
            if phase == TouchPhase::Moved {
                runtime.ui_drag_at(p.to_array(), viewport)?;
            } else {
                self.ui = None;
                if phase == TouchPhase::Ended {
                    let (_, action) = runtime.ui_pointer_release_at(p.to_array(), viewport)?;
                    if let Some(action) = action {
                        runtime.trigger_ui_action(action)?;
                        #[cfg(feature = "mobile-qa")]
                        {
                            self.dispatched += 1;
                        }
                    }
                } else {
                    runtime.ui.cancel();
                }
                runtime.ui.pointer_move(None);
            }
        } else if let Some((finger, start)) = self.movement
            && finger == id
        {
            let mut next = self.touch & JUMP;
            if phase == TouchPhase::Moved {
                next |= axes(p - start, size.min_element() * 0.035);
            } else {
                self.movement = None;
            }
            self.publish(runtime, next, self.keys)?;
        } else if let Some((finger, start, last, drag)) = self.look
            && finger == id
        {
            let moved = drag || (p - start).length() > size.min_element() * 0.017;
            if phase == TouchPhase::Moved {
                if moved {
                    let delta = (p - last) * (3.0 / size.min_element());
                    runtime.orbit_camera(delta.x, -delta.y);
                }
                self.look = Some((id, start, p, moved));
            } else {
                self.look = None;
                if !moved && phase == TouchPhase::Ended {
                    self.publish(runtime, self.touch | JUMP, self.keys)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_dead_zone_and_diagonals_keep_both_axes() {
        assert_eq!(axes(Vec2::new(-4.0, 4.0), 4.0), 0);
        assert_eq!(axes(Vec2::new(-5.0, -5.0), 4.0), 3);
        assert_eq!(axes(Vec2::new(5.0, 5.0), 4.0), 12);
    }
}
