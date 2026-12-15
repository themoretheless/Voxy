use super::*;

fn stick_focus_direction(input: &voxy_input::InputMap) -> Option<voxy_gameplay::FocusDirection> {
    let x = input.state("move_x").map_or(0.0, |state| state.value);
    let z = input.state("move_z").map_or(0.0, |state| state.value);
    if x.abs() < 0.5 && z.abs() < 0.5 {
        return None;
    }
    if x.abs() >= z.abs() {
        Some(if x > 0.0 {
            voxy_gameplay::FocusDirection::Right
        } else {
            voxy_gameplay::FocusDirection::Left
        })
    } else if z > 0.0 {
        Some(voxy_gameplay::FocusDirection::Down)
    } else {
        Some(voxy_gameplay::FocusDirection::Up)
    }
}

impl WindowedPlayer {
    pub(super) fn poll_game_ui_navigation(&mut self) -> Result<(), String> {
        if self
            .runtime
            .input
            .state("ui_toggle_nav")
            .is_some_and(|state| state.pressed)
        {
            self.runtime.ui.toggle_keyboard_navigation();
        }
        if !self.runtime.ui.keyboard_navigation_active() {
            return Ok(());
        }
        let pad_direction = if self
            .runtime
            .input
            .state("ui_up")
            .is_some_and(|state| state.pressed)
        {
            Some(voxy_gameplay::FocusDirection::Up)
        } else if self
            .runtime
            .input
            .state("ui_down")
            .is_some_and(|state| state.pressed)
        {
            Some(voxy_gameplay::FocusDirection::Down)
        } else if self
            .runtime
            .input
            .state("ui_left")
            .is_some_and(|state| state.pressed)
        {
            Some(voxy_gameplay::FocusDirection::Left)
        } else if self
            .runtime
            .input
            .state("ui_right")
            .is_some_and(|state| state.pressed)
        {
            Some(voxy_gameplay::FocusDirection::Right)
        } else {
            None
        };
        let direction = pad_direction.or_else(|| self.stick_navigation_direction());
        if let Some(direction) = direction {
            let slider = self.runtime.ui.focused_control_kind()
                == Some(voxy_gameplay::UiControlKind::Slider);
            if slider
                && matches!(
                    direction,
                    voxy_gameplay::FocusDirection::Left | voxy_gameplay::FocusDirection::Right
                )
            {
                let delta = if direction == voxy_gameplay::FocusDirection::Left {
                    -1.0
                } else {
                    1.0
                };
                if let Some(event) = self.runtime.ui.adjust_focused_control(delta)
                    && let Some(action) = event.action
                {
                    self.runtime
                        .trigger_ui_action(voxy_gameplay::UiActionEvent {
                            owner: event.owner,
                            action,
                        })?;
                    self.ui_haptic();
                }
            } else {
                let _ = self.runtime.ui.focus_direction(direction);
                let _ = self
                    .runtime
                    .ui
                    .ensure_focus_visible(&mut self.runtime.project.loaded.graph);
            }
        }
        if self
            .runtime
            .input
            .state("ui_activate")
            .is_some_and(|state| state.pressed)
        {
            self.runtime.ui.key_press();
            let mut event = self.runtime.ui.key_release();
            if event.is_none()
                && let Some(control) = self.runtime.ui.take_control_event()
                && let Some(action) = control.action
            {
                event = Some(voxy_gameplay::UiActionEvent {
                    owner: control.owner,
                    action,
                });
            }
            if let Some(event) = event {
                self.runtime.trigger_ui_action(event)?;
                self.ui_haptic();
            }
        }
        Ok(())
    }

    fn ui_haptic(&mut self) {
        if let Some(gamepad) = &mut self.gamepad {
            let _ = gamepad.rumble(0.15, 40);
        }
    }

    fn stick_navigation_direction(&mut self) -> Option<voxy_gameplay::FocusDirection> {
        let Some(stick) = stick_focus_direction(&self.runtime.input) else {
            self.stick_nav = None;
            return None;
        };
        if self.stick_nav == Some(stick) {
            if self.stick_nav_repeat == 0 {
                self.stick_nav_repeat = 6;
                Some(stick)
            } else {
                self.stick_nav_repeat -= 1;
                None
            }
        } else {
            self.stick_nav = Some(stick);
            self.stick_nav_repeat = 18;
            Some(stick)
        }
    }

    pub(super) fn adjust_accessibility_control(
        &mut self,
        owner: voxy_scene::NodeId,
        action: accesskit::Action,
        data: Option<accesskit::ActionData>,
    ) -> Result<(), String> {
        if let Some(delta) = voxy_player::desktop::accessibility::scroll_step(action) {
            let _ =
                self.runtime
                    .ui
                    .scroll_owner(&mut self.runtime.project.loaded.graph, owner, delta);
            return Ok(());
        }
        match action {
            accesskit::Action::ScrollIntoView => {
                let _ = self
                    .runtime
                    .ui
                    .scroll_into_view(&mut self.runtime.project.loaded.graph, owner);
            }
            accesskit::Action::SetScrollOffset => {
                if let Some(accesskit::ActionData::SetScrollOffset(point)) = data {
                    let _ = self.runtime.ui.set_scroll_owner(
                        &mut self.runtime.project.loaded.graph,
                        owner,
                        [point.x as f32, point.y as f32],
                    );
                }
            }
            accesskit::Action::Increment | accesskit::Action::Decrement => {
                let direction = if action == accesskit::Action::Increment {
                    1.0
                } else {
                    -1.0
                };
                if let Some(event) = self.runtime.ui.adjust_control(owner, direction)
                    && let Some(action) = event.action
                {
                    self.runtime
                        .trigger_ui_action(voxy_gameplay::UiActionEvent {
                            owner: event.owner,
                            action,
                        })?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_direction_uses_dominant_axis_and_deadzone() {
        let mut input = voxy_gameplay::player_input_with_gamepad().unwrap();
        input.event(voxy_gameplay::GAMEPAD_X, 0.9).unwrap();
        assert_eq!(
            stick_focus_direction(&input),
            Some(voxy_gameplay::FocusDirection::Right)
        );
        input.event(voxy_gameplay::GAMEPAD_X, 0.0).unwrap();
        input.event(voxy_gameplay::GAMEPAD_Z, 0.8).unwrap();
        assert_eq!(
            stick_focus_direction(&input),
            Some(voxy_gameplay::FocusDirection::Down)
        );
        input.event(voxy_gameplay::GAMEPAD_Z, 0.0).unwrap();
        assert_eq!(stick_focus_direction(&input), None);
    }
}
