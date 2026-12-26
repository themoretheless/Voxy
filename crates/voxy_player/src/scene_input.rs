//! UI edges used by both native and browser game hosts.
use crate::replay::Key;
use voxy_gameplay::{
    FocusDirection, GameplayError, PreparedUiText, SceneUiRuntime, TextCaretLayout, UiActionEvent,
};
use voxy_scene::{NodeId, SceneGraph};

/// Logical key event after the host translates its physical control.
#[derive(Debug, Clone, Copy)]
pub struct KeyEdge {
    pub code: Key,
    pub pressed: bool,
    pub repeat: bool,
    pub reverse: bool,
}

/// Move focus, or emit one activation when the last activation key is released.
/// # Errors
/// Returns the UI layout error without activating a control.
pub fn key(
    ui: &mut SceneUiRuntime,
    activation_keys: &mut u8,
    scene: &SceneGraph,
    viewport: [f32; 2],
    edge: KeyEdge,
) -> Result<(bool, Option<UiActionEvent>), GameplayError> {
    let direction = match edge.code {
        Key::ArrowLeft => Some(FocusDirection::Left),
        Key::ArrowRight => Some(FocusDirection::Right),
        Key::ArrowUp => Some(FocusDirection::Up),
        Key::ArrowDown => Some(FocusDirection::Down),
        Key::Tab | Key::Enter | Key::Space => None,
        _ => return Ok((false, None)),
    };
    ui.refresh(scene, viewport)?;
    let pressed = edge.pressed;
    if let Some(direction) = direction {
        if !ui.keyboard_navigation_active() || ui.focused_owner().is_none() {
            return Ok((false, None));
        }
        if let Some(delta) = ui.focused_slider_key_delta(direction) {
            if pressed
                && let Some(event) = ui.adjust_focused_control(delta)
                && let Some(action) = event.action
            {
                return Ok((
                    true,
                    Some(UiActionEvent {
                        owner: event.owner,
                        action,
                    }),
                ));
            }
            return Ok((true, None));
        }
        if pressed && !edge.repeat {
            let _ = ui.focus_direction(direction);
        }
        return Ok((true, None));
    }
    if edge.code == Key::Tab {
        if pressed && !edge.repeat {
            // Moving focus while held must not activate either target.
            ui.cancel_key_press();
            ui.traverse(edge.reverse);
            ui.focus_text_from_focus();
        }
        return Ok((ui.focused_owner().is_some(), None));
    }
    let bit = if edge.code == Key::Enter { 1 } else { 2 };
    let before = *activation_keys;
    if before == 0 && ui.focused_owner().is_none() {
        return Ok((false, None));
    }
    if pressed {
        if edge.repeat {
            return Ok((true, None));
        }
        *activation_keys |= bit;
    } else {
        *activation_keys &= !bit;
    }
    if before == 0 && *activation_keys != 0 {
        ui.key_press();
    }
    let mut action = None;
    if before != 0 && *activation_keys == 0 {
        action = ui.key_release();
        if action.is_none()
            && let Some(control) = ui.take_control_event()
            && let Some(value) = control.action
        {
            action = Some(UiActionEvent {
                owner: control.owner,
                action: value,
            });
        }
    }
    Ok((true, action))
}

/// Deliver one complete click in viewport coordinates.
/// # Errors
/// Rejects layout and input failures before returning an action.
pub fn click(
    ui: &mut SceneUiRuntime,
    scene: &mut SceneGraph,
    pos: [f32; 2],
    viewport: [f32; 2],
) -> Result<(bool, Option<UiActionEvent>), GameplayError> {
    click_with_caret(ui, scene, pos, viewport, None)
}

/// Deliver one complete click with optional rendered caret metrics for an
/// editable text target. Hosts that prepare UI text publish the field's
/// [`TextCaretLayout`] so the click maps to visual character boundaries; hosts
/// without prepared metrics pass `None` and use the runtime's bidi-aware
/// logical fallback. This is a plain click (collapses selection); hosts with a
/// Shift modifier call [`click_with_caret_and_shift`]. Replay `Action::Click`
/// and `--ui-click` have no Shift field and use this plain path.
/// # Errors
/// Rejects layout and input failures before returning an action.
pub fn click_with_caret(
    ui: &mut SceneUiRuntime,
    scene: &mut SceneGraph,
    pos: [f32; 2],
    viewport: [f32; 2],
    caret: Option<(NodeId, TextCaretLayout)>,
) -> Result<(bool, Option<UiActionEvent>), GameplayError> {
    click_with_caret_and_shift(ui, scene, pos, viewport, caret, false)
}

/// Deliver one complete click with optional rendered caret metrics and Shift
/// state. A Shift click extends an editable text selection from the current
/// anchor/caret to the clicked boundary; a plain click collapses it.
/// # Errors
/// Rejects layout and input failures before returning an action.
pub fn click_with_caret_and_shift(
    ui: &mut SceneUiRuntime,
    scene: &mut SceneGraph,
    pos: [f32; 2],
    viewport: [f32; 2],
    caret: Option<(NodeId, TextCaretLayout)>,
    shift: bool,
) -> Result<(bool, Option<UiActionEvent>), GameplayError> {
    ui.refresh(scene, viewport)?;
    if let Some((owner, layout)) = caret {
        ui.set_text_caret_layout(owner, layout);
    }
    ui.pointer_move(Some(pos));
    let mut consumed = ui.pointer_press_with_shift(shift)?;
    let (_, mut maybe_event) = ui.pointer_release();
    if ui.click_dropdown(scene, viewport, pos)? {
        consumed = true;
    }
    if maybe_event.is_none()
        && let Some(control) = ui.take_control_event()
        && let Some(action) = control.action
    {
        maybe_event = Some(voxy_gameplay::UiActionEvent {
            owner: control.owner,
            action,
        });
    }
    Ok((consumed || maybe_event.is_some(), maybe_event))
}

/// Exact caret layout for a press on an editable field from host-prepared UI
/// text. Hosts prepare labels with their font provider (browser, editor or
/// native player) and publish the result before pointer press; returning
/// `None` lets the runtime keep its bidi-aware logical fallback.
#[must_use]
pub fn caret_layout_from_prepared(
    ui: &SceneUiRuntime,
    position: [f32; 2],
    prepared: &[PreparedUiText],
) -> Option<(NodeId, TextCaretLayout)> {
    let (owner, enabled) = ui.pointer_target(position)?;
    if !enabled {
        return None;
    }
    let snapshot = ui.snapshot_with_text()?;
    let element = snapshot
        .elements
        .iter()
        .find(|element| element.owner == owner)?;
    element.text_input.as_ref()?;
    let label = prepared.iter().find(|label| label.owner == owner)?;
    Some((owner, TextCaretLayout::from_prepared(label)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::{UiControl, UiControlDirection, UiElement, UiText, UiTextInput};
    use voxy_scene::Transform;

    fn slider_scene() -> (SceneGraph, voxy_scene::NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: Some("changed".into()),
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(owner, UiControl::slider(5.0, 0.0, 10.0, 1.0).unwrap())
            .unwrap();
        (scene, owner)
    }

    fn slider_scene_with(direction: UiControlDirection) -> (SceneGraph, voxy_scene::NodeId) {
        let (mut scene, owner) = slider_scene();
        scene
            .insert_component(
                owner,
                UiControl::slider(5.0, 0.0, 10.0, 1.0)
                    .unwrap()
                    .with_direction(direction),
            )
            .unwrap();
        (scene, owner)
    }

    #[test]
    fn slider_arrow_keys_adjust_value_instead_of_moving_focus() {
        let (scene, slider) = slider_scene();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.focus_owner(slider));
        ui.toggle_keyboard_navigation();
        let mut keys = 0_u8;
        let edge = |code, pressed| KeyEdge {
            code,
            pressed,
            repeat: false,
            reverse: false,
        };
        let (consumed, event) = key(
            &mut ui,
            &mut keys,
            &scene,
            [100.0; 2],
            edge(Key::ArrowRight, true),
        )
        .unwrap();
        assert!(consumed);
        assert_eq!(event.unwrap().action, "changed");
        assert_eq!(ui.control_value(slider), Some((6.0, false)));
        assert_eq!(ui.focused_owner(), Some(slider));
        let (_, event) = key(
            &mut ui,
            &mut keys,
            &scene,
            [100.0; 2],
            edge(Key::ArrowLeft, true),
        )
        .unwrap();
        assert!(event.is_some());
        assert_eq!(ui.control_value(slider), Some((5.0, false)));
    }

    #[test]
    fn slider_arrows_follow_direction_axis_and_sign() {
        for (direction, positive, negative, cross) in [
            (
                UiControlDirection::LeftToRight,
                Key::ArrowRight,
                Key::ArrowLeft,
                Key::ArrowUp,
            ),
            (
                UiControlDirection::RightToLeft,
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::ArrowDown,
            ),
            (
                UiControlDirection::BottomToTop,
                Key::ArrowUp,
                Key::ArrowDown,
                Key::ArrowLeft,
            ),
            (
                UiControlDirection::TopToBottom,
                Key::ArrowDown,
                Key::ArrowUp,
                Key::ArrowRight,
            ),
        ] {
            let (scene, slider) = slider_scene_with(direction);
            let mut ui = SceneUiRuntime::new(1);
            ui.refresh(&scene, [100.0; 2]).unwrap();
            assert!(ui.focus_owner(slider));
            ui.toggle_keyboard_navigation();
            let mut keys = 0_u8;
            let edge = |code, pressed| KeyEdge {
                code,
                pressed,
                repeat: false,
                reverse: false,
            };
            let (consumed, event) =
                key(&mut ui, &mut keys, &scene, [100.0; 2], edge(positive, true)).unwrap();
            assert!(consumed, "{direction:?}");
            assert_eq!(event.unwrap().action, "changed", "{direction:?}");
            assert_eq!(
                ui.control_value(slider),
                Some((6.0, false)),
                "{direction:?}"
            );

            let (_, event) =
                key(&mut ui, &mut keys, &scene, [100.0; 2], edge(negative, true)).unwrap();
            assert!(event.is_some(), "{direction:?}");
            assert_eq!(
                ui.control_value(slider),
                Some((5.0, false)),
                "{direction:?}"
            );

            let (consumed, event) =
                key(&mut ui, &mut keys, &scene, [100.0; 2], edge(cross, true)).unwrap();
            assert!(consumed, "{direction:?}");
            assert!(event.is_none(), "{direction:?}");
            assert_eq!(
                ui.control_value(slider),
                Some((5.0, false)),
                "{direction:?}"
            );
        }
    }

    #[test]
    fn prepared_caret_layout_ignores_non_text_targets_and_missing_prepared_text() {
        let (scene, _slider) = slider_scene();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(caret_layout_from_prepared(&ui, [50.0, 50.0], &[]), None);

        let mut scene = SceneGraph::new(1);
        let field = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                field,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.5, 0.5],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                field,
                UiTextInput {
                    text: "abc".into(),
                    max_bytes: 16,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(
            caret_layout_from_prepared(&ui, [10.0, 10.0], &[]),
            None,
            "an editable field without prepared runs keeps the fallback"
        );
    }

    #[test]
    fn shift_click_extends_text_selection_and_plain_click_collapses() {
        let mut scene = SceneGraph::new(1);
        let field = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                field,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: "ABCD".into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        scene
            .insert_component(
                field,
                UiTextInput {
                    text: "ABCD".into(),
                    max_bytes: 16,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        let viewport = [100.0; 2];
        // Fallback mapping with size 20: 11 px per character.
        click_with_caret_and_shift(&mut ui, &mut scene, [12.0, 10.0], viewport, None, false)
            .unwrap();
        assert_eq!(ui.text_cursor(field), Some(1));
        assert_eq!(ui.text_selection(field), None);
        click_with_caret_and_shift(&mut ui, &mut scene, [35.0, 10.0], viewport, None, true)
            .unwrap();
        assert_eq!(ui.text_cursor(field), Some(3));
        assert_eq!(ui.text_selection(field), Some((1, 3)));
        click_with_caret_and_shift(&mut ui, &mut scene, [25.0, 10.0], viewport, None, false)
            .unwrap();
        assert_eq!(ui.text_cursor(field), Some(2));
        assert_eq!(ui.text_selection(field), None);
    }

    #[test]
    fn shift_click_uses_published_exact_caret_layout() {
        let mut scene = SceneGraph::new(1);
        let field = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                field,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: "ABCD".into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        scene
            .insert_component(
                field,
                UiTextInput {
                    text: "ABCD".into(),
                    max_bytes: 16,
                    ..Default::default()
                },
            )
            .unwrap();
        let layout = TextCaretLayout {
            origin_x: 0.0,
            advance: 60.0,
            clip: [0.0, 0.0, 100.0, 100.0],
            boundaries: vec![(0, 0.0), (1, 15.0), (2, 30.0), (3, 50.0), (4, 60.0)],
            text_len: 4,
            lines: Vec::new(),
        };
        let mut ui = SceneUiRuntime::new(1);
        let viewport = [100.0; 2];
        // x=51 maps to exact byte 3; the equal-advance fallback would pick 4.
        click_with_caret_and_shift(
            &mut ui,
            &mut scene,
            [51.0, 10.0],
            viewport,
            Some((field, layout.clone())),
            false,
        )
        .unwrap();
        assert_eq!(ui.text_cursor(field), Some(3));
        assert_eq!(ui.text_selection(field), None);
        // Shift+click on the exact byte-2 edge extends from anchor 3.
        click_with_caret_and_shift(
            &mut ui,
            &mut scene,
            [31.0, 10.0],
            viewport,
            Some((field, layout.clone())),
            true,
        )
        .unwrap();
        assert_eq!(ui.text_cursor(field), Some(2));
        assert_eq!(ui.text_selection(field), Some((2, 3)));
        // A plain exact click collapses the selection at byte 0.
        click_with_caret_and_shift(
            &mut ui,
            &mut scene,
            [1.0, 10.0],
            viewport,
            Some((field, layout)),
            false,
        )
        .unwrap();
        assert_eq!(ui.text_cursor(field), Some(0));
        assert_eq!(ui.text_selection(field), None);
    }
}
