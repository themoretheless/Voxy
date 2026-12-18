//! Direction-aware slider keyboard mapping for the scene UI runtime.

use super::*;
use crate::UiControlDirection;

impl SceneUiRuntime {
    /// Authored value-axis direction of the focused control, if any. Sliders
    /// and progress indicators use it for geometry; slider arrow keys follow
    /// the same axis and sign.
    #[must_use]
    pub fn focused_control_direction(&self) -> Option<UiControlDirection> {
        let owner = self.focused_owner()?;
        self.controls
            .values()
            .find(|binding| binding.owner == owner)
            .map(|binding| binding.descriptor.direction)
    }

    /// Signed slider increment for a spatial focus key, or `None` when the key
    /// should move focus instead (non-slider focus or the slider's cross
    /// axis). Left/Right drive horizontal sliders and Up/Down vertical
    /// sliders; `RightToLeft` and `TopToBottom` invert the sign so the knob
    /// follows the pressed arrow.
    #[must_use]
    pub fn focused_slider_key_delta(&self, key: FocusDirection) -> Option<f32> {
        let owner = self.focused_owner()?;
        let binding = self
            .controls
            .values()
            .find(|binding| binding.owner == owner)?;
        if binding.descriptor.kind != UiControlKind::Slider {
            return None;
        }
        binding.descriptor.slider_direction().slider_key_delta(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{UiControl, UiControlDirection, UiElement};
    use voxy_scene::Transform;

    const VIEWPORT: [f32; 2] = [200.0, 100.0];

    fn slider_scene(direction: UiControlDirection) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.1, 0.2],
                    size: [0.5, 0.4],
                    color: [0.2, 0.3, 0.4, 1.0],
                    layer: 0,
                    enabled: true,
                    action: Some("changed".into()),
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiControl::slider(10.0, 0.0, 20.0, 0.0)
                    .unwrap()
                    .with_direction(direction),
            )
            .unwrap();
        (scene, owner)
    }

    fn slider_rect(ui: &SceneUiRuntime) -> [f32; 4] {
        ui.snapshot().unwrap().elements[0].rect
    }

    /// Point on the value axis at `fraction` of the way from the minimum end.
    fn axis_point(direction: UiControlDirection, rect: [f32; 4], fraction: f32) -> [f32; 2] {
        let [x, y, width, height] = rect;
        match direction {
            UiControlDirection::LeftToRight => [x + width * fraction, y + height * 0.5],
            UiControlDirection::RightToLeft => [x + width * (1.0 - fraction), y + height * 0.5],
            UiControlDirection::BottomToTop => [x + width * 0.5, y + height * (1.0 - fraction)],
            UiControlDirection::TopToBottom => [x + width * 0.5, y + height * fraction],
        }
    }

    /// Point beyond the minimum (`min_end`) or maximum end of the value axis.
    fn beyond(direction: UiControlDirection, rect: [f32; 4], min_end: bool) -> [f32; 2] {
        let [x, y, width, height] = rect;
        match direction {
            UiControlDirection::LeftToRight => [
                if min_end { x - 25.0 } else { x + width + 25.0 },
                y + height * 0.5,
            ],
            UiControlDirection::RightToLeft => [
                if min_end { x + width + 25.0 } else { x - 25.0 },
                y + height * 0.5,
            ],
            UiControlDirection::BottomToTop => [
                x + width * 0.5,
                if min_end { y + height + 25.0 } else { y - 25.0 },
            ],
            UiControlDirection::TopToBottom => [
                x + width * 0.5,
                if min_end { y - 25.0 } else { y + height + 25.0 },
            ],
        }
    }

    const DIRECTIONS: [UiControlDirection; 4] = [
        UiControlDirection::LeftToRight,
        UiControlDirection::RightToLeft,
        UiControlDirection::BottomToTop,
        UiControlDirection::TopToBottom,
    ];

    #[test]
    fn pointer_click_maps_quarters_for_every_direction() {
        for direction in DIRECTIONS {
            let (scene, owner) = slider_scene(direction);
            let mut ui = SceneUiRuntime::new(1);
            ui.refresh(&scene, VIEWPORT).unwrap();
            let clip = slider_rect(&ui);
            for (fraction, value) in [
                (0.125, 2.5),
                (0.25, 5.0),
                (0.5, 10.0),
                (0.75, 15.0),
                (0.875, 17.5),
            ] {
                ui.pointer_move(Some(axis_point(direction, clip, fraction)));
                assert!(ui.pointer_press().unwrap(), "{direction:?} at {fraction}");
                assert_eq!(
                    ui.control_value(owner),
                    Some((value, false)),
                    "{direction:?} at {fraction}"
                );
                let _ = ui.pointer_release();
                let _ = ui.take_control_event();
            }
        }
    }

    #[test]
    fn pointer_drag_follows_direction_and_clamps_at_both_ends() {
        for direction in DIRECTIONS {
            let (scene, owner) = slider_scene(direction);
            let mut ui = SceneUiRuntime::new(1);
            ui.refresh(&scene, VIEWPORT).unwrap();
            let clip = slider_rect(&ui);
            ui.pointer_move(Some(axis_point(direction, clip, 0.25)));
            assert!(ui.pointer_press().unwrap());
            assert_eq!(ui.control_value(owner), Some((5.0, false)));
            ui.pointer_move(Some(axis_point(direction, clip, 0.75)));
            assert_eq!(
                ui.control_value(owner),
                Some((15.0, false)),
                "{direction:?}"
            );
            ui.pointer_move(Some(axis_point(direction, clip, 1.0)));
            assert_eq!(
                ui.control_value(owner),
                Some((20.0, false)),
                "{direction:?}"
            );
            ui.pointer_move(Some(beyond(direction, clip, false)));
            assert_eq!(
                ui.control_value(owner),
                Some((20.0, false)),
                "{direction:?}"
            );
            ui.pointer_move(Some(beyond(direction, clip, true)));
            assert_eq!(ui.control_value(owner), Some((0.0, false)), "{direction:?}");
            let (consumed, action) = ui.pointer_release();
            assert!(consumed);
            assert!(action.is_none());
            assert_eq!(ui.take_control_event().unwrap().value, 0.0);
        }
    }

    #[test]
    fn pointer_click_quantizes_along_every_direction() {
        for direction in DIRECTIONS {
            let mut scene = SceneGraph::new(1);
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    UiElement {
                        origin: [0.1, 0.2],
                        size: [0.5, 0.4],
                        color: [0.2, 0.3, 0.4, 1.0],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    UiControl::slider(0.0, 0.0, 20.0, 2.0)
                        .unwrap()
                        .with_direction(direction),
                )
                .unwrap();
            let mut ui = SceneUiRuntime::new(1);
            ui.refresh(&scene, VIEWPORT).unwrap();
            let clip = slider_rect(&ui);
            for (fraction, value) in [(0.24, 4.0), (0.26, 6.0)] {
                ui.pointer_move(Some(axis_point(direction, clip, fraction)));
                assert!(ui.pointer_press().unwrap());
                assert_eq!(
                    ui.control_value(owner),
                    Some((value, false)),
                    "{direction:?} at {fraction}"
                );
                let _ = ui.pointer_release();
                let _ = ui.take_control_event();
            }
        }
    }

    #[test]
    fn focused_slider_key_delta_follows_direction_axis_and_sign() {
        for (direction, positive, negative, cross) in [
            (
                UiControlDirection::LeftToRight,
                FocusDirection::Right,
                FocusDirection::Left,
                [FocusDirection::Up, FocusDirection::Down],
            ),
            (
                UiControlDirection::RightToLeft,
                FocusDirection::Left,
                FocusDirection::Right,
                [FocusDirection::Up, FocusDirection::Down],
            ),
            (
                UiControlDirection::BottomToTop,
                FocusDirection::Up,
                FocusDirection::Down,
                [FocusDirection::Left, FocusDirection::Right],
            ),
            (
                UiControlDirection::TopToBottom,
                FocusDirection::Down,
                FocusDirection::Up,
                [FocusDirection::Left, FocusDirection::Right],
            ),
        ] {
            let (scene, owner) = slider_scene(direction);
            let mut ui = SceneUiRuntime::new(1);
            ui.refresh(&scene, VIEWPORT).unwrap();
            assert!(ui.focus_owner(owner));
            assert_eq!(ui.focused_control_direction(), Some(direction));
            assert_eq!(ui.focused_slider_key_delta(positive), Some(1.0));
            assert_eq!(ui.focused_slider_key_delta(negative), Some(-1.0));
            for key in cross {
                assert_eq!(ui.focused_slider_key_delta(key), None, "{direction:?}");
            }
            let delta = ui.focused_slider_key_delta(positive).unwrap();
            let event = ui.adjust_focused_control(delta).unwrap();
            assert_eq!(event.kind, UiControlKind::Slider);
            assert_eq!(event.value, 11.0);
            assert_eq!(ui.control_value(owner), Some((11.0, false)));
            let delta = ui.focused_slider_key_delta(negative).unwrap();
            let event = ui.adjust_focused_control(delta).unwrap();
            assert_eq!(event.value, 10.0);
            assert_eq!(ui.control_value(owner), Some((10.0, false)));
        }
    }

    #[test]
    fn non_slider_focus_has_no_slider_key_delta() {
        let mut scene = SceneGraph::new(1);
        let checkbox = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                checkbox,
                UiElement {
                    origin: [0.1, 0.2],
                    size: [0.5, 0.4],
                    color: [0.2, 0.3, 0.4, 1.0],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(checkbox, UiControl::checkbox(false))
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert_eq!(ui.focused_control_direction(), None);
        assert!(ui.focus_owner(checkbox));
        assert_eq!(ui.focused_control_kind(), Some(UiControlKind::Checkbox));
        assert_eq!(
            ui.focused_control_direction(),
            Some(UiControlDirection::LeftToRight)
        );
        for key in [
            FocusDirection::Left,
            FocusDirection::Right,
            FocusDirection::Up,
            FocusDirection::Down,
        ] {
            assert_eq!(ui.focused_slider_key_delta(key), None);
        }
    }
}
