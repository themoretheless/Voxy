use super::{
    SceneUiSnapshot, UiCaretOverlay, UiControl, UiControlDirection, UiControlKind,
    UiElementSnapshot,
};
use crate::SceneUiRuntime;
use voxy_scene::SceneGraph;

#[cfg(test)]
#[path = "overlay_tests.rs"]
pub(super) mod tests;

/// Background of one element, then the indicators of its control: the solid
/// rectangles under its image and text. A hidden element has none.
#[must_use]
pub fn element_overlay_rects(
    element: &UiElementSnapshot,
    control: Option<(UiControl, (f32, bool))>,
) -> Vec<([f32; 4], [f32; 4])> {
    let Some(clip) = element.clip else {
        return Vec::new();
    };
    let mut rects = Vec::new();
    if element.descriptor.color[3] > 0.0 {
        rects.push((clip, element.descriptor.color));
    }
    if let Some((control, state)) = control {
        rects.extend(control_overlay_rects(
            control,
            state,
            element.indicator_clip(clip),
            element.enabled,
        ));
    }
    rects
}

/// Rectangles painted above every element background: the focus ring, the caret
/// with its selection, then the scrollbars.
#[must_use]
pub fn hud_focus_rects(
    snapshot: &SceneUiSnapshot,
    ui: &SceneUiRuntime,
    caret: Option<&UiCaretOverlay>,
    scene: &SceneGraph,
) -> Vec<([f32; 4], [f32; 4])> {
    let mut rects = Vec::new();
    if let Some(owner) = ui.focused_owner()
        && let Some(element) = snapshot.elements.iter().find(|item| item.owner == owner)
        && let Some(clip) = element.clip
    {
        append_focus_ring(&mut rects, clip);
    }
    if let Some(caret) = caret {
        caret.append(&mut rects, ui);
    }
    rects.extend(
        crate::scrollbar_rects(snapshot, scene)
            .into_iter()
            .map(|(_, rect, color)| (rect, color)),
    );
    rects
}

/// Overlay rectangles for a control's current state, in the same logical
/// coordinate space as the element clip. Each entry is `(rect, color)`.
#[must_use]
pub fn control_overlay_rects(
    control: UiControl,
    state: (f32, bool),
    clip: [f32; 4],
    enabled: bool,
) -> Vec<([f32; 4], [f32; 4])> {
    if clip.iter().any(|value| !value.is_finite()) || clip[2] <= 0.0 || clip[3] <= 0.0 {
        return Vec::new();
    }
    let alpha = if enabled { 1.0 } else { 0.35 };
    match control.kind {
        UiControlKind::Checkbox => checkbox_rects(clip, alpha, state.1),
        UiControlKind::RadioButton => radio_rects(clip, alpha, state.1),
        UiControlKind::Slider => slider_rects(control, state.0, clip, alpha),
        UiControlKind::ProgressBar => progress_rects(control, state.0, clip, alpha),
        UiControlKind::Dropdown => dropdown_rects(control, state.0, clip, alpha),
        UiControlKind::TabBar => tab_rects(control, state.0, clip, alpha),
    }
}

fn checkbox_rects(clip: [f32; 4], alpha: f32, checked: bool) -> Vec<([f32; 4], [f32; 4])> {
    let inset = clip[2].min(clip[3]) * 0.2;
    let size = [clip[2] - 2.0 * inset, clip[3] - 2.0 * inset];
    if size[0] <= 0.0 || size[1] <= 0.0 {
        return Vec::new();
    }
    let color = if checked {
        [0.95, 0.95, 0.95, alpha]
    } else {
        [0.0, 0.0, 0.0, 0.3 * alpha]
    };
    vec![([clip[0] + inset, clip[1] + inset, size[0], size[1]], color)]
}

fn radio_rects(clip: [f32; 4], alpha: f32, checked: bool) -> Vec<([f32; 4], [f32; 4])> {
    let inset = clip[2].min(clip[3]) * 0.25;
    let size = [clip[2] - 2.0 * inset, clip[3] - 2.0 * inset];
    if size[0] <= 0.0 || size[1] <= 0.0 {
        return Vec::new();
    }
    let color = if checked {
        [0.95, 0.95, 0.95, alpha]
    } else {
        [0.0, 0.0, 0.0, 0.3 * alpha]
    };
    vec![([clip[0] + inset, clip[1] + inset, size[0], size[1]], color)]
}

fn slider_rects(
    control: UiControl,
    value: f32,
    clip: [f32; 4],
    alpha: f32,
) -> Vec<([f32; 4], [f32; 4])> {
    let mut rects = Vec::with_capacity(2);
    let range = control.max - control.min;
    let fraction = if range > 0.0 {
        ((value - control.min) / range).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let direction = control.value_direction();
    if direction.is_vertical() {
        // Vertical sliders centre their 20%-wide track in the element width.
        let track_width = clip[2] * 0.2;
        let track_x = clip[0] + (clip[2] - track_width) * 0.5;
        let fill_height = clip[3] * fraction;
        if fill_height > 0.0 {
            let fill_y = if direction == UiControlDirection::BottomToTop {
                clip[1] + clip[3] - fill_height
            } else {
                clip[1]
            };
            rects.push((
                [track_x, fill_y, track_width, fill_height],
                [0.95, 0.95, 0.95, alpha],
            ));
        }
        let knob = clip[2] * 0.45;
        if knob > 0.0 && knob <= clip[2].min(clip[3]) {
            let center = if direction == UiControlDirection::BottomToTop {
                clip[1] + clip[3] * (1.0 - fraction)
            } else {
                clip[1] + clip[3] * fraction
            };
            let x = clip[0] + (clip[2] - knob) * 0.5;
            let y = (center - knob * 0.5).clamp(clip[1], clip[1] + clip[3] - knob);
            rects.push(([x, y, knob, knob], [1.0, 1.0, 1.0, alpha]));
        }
        return rects;
    }
    // Horizontal tracks keep the legacy bottom-aligned 20% band and knob size.
    let track_height = clip[3] * 0.2;
    let track_width = clip[2] * fraction;
    if track_width > 0.0 {
        let track_x = if direction == UiControlDirection::RightToLeft {
            clip[0] + clip[2] - track_width
        } else {
            clip[0]
        };
        rects.push((
            [track_x, clip[1] + clip[3] * 0.7, track_width, track_height],
            [0.95, 0.95, 0.95, alpha],
        ));
    }
    let knob = clip[3] * 0.45;
    if knob > 0.0 && knob <= clip[2].min(clip[3]) {
        let center = if direction == UiControlDirection::RightToLeft {
            clip[0] + clip[2] * (1.0 - fraction)
        } else {
            clip[0] + clip[2] * fraction
        };
        let x = (center - knob * 0.5).clamp(clip[0], clip[0] + clip[2] - knob);
        let y = clip[1] + (clip[3] - knob) * 0.5;
        rects.push(([x, y, knob, knob], [1.0, 1.0, 1.0, alpha]));
    }
    rects
}

fn progress_rects(
    control: UiControl,
    value: f32,
    clip: [f32; 4],
    alpha: f32,
) -> Vec<([f32; 4], [f32; 4])> {
    let range = control.max - control.min;
    let fraction = if range > 0.0 {
        ((value - control.min) / range).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let direction = control.value_direction();
    if direction.is_vertical() {
        let track_width = clip[2] * 0.25;
        let track_x = clip[0] + (clip[2] - track_width) * 0.5;
        let mut rects = vec![(
            [track_x, clip[1], track_width, clip[3]],
            [0.0, 0.0, 0.0, 0.45 * alpha],
        )];
        let fill_height = clip[3] * fraction;
        if fill_height > 0.0 {
            let fill_y = if direction == UiControlDirection::BottomToTop {
                clip[1] + clip[3] - fill_height
            } else {
                clip[1]
            };
            rects.push((
                [track_x, fill_y, track_width, fill_height],
                [0.95, 0.95, 0.95, alpha],
            ));
        }
        return rects;
    }
    let track_height = clip[3] * 0.25;
    let track_y = clip[1] + (clip[3] - track_height) * 0.5;
    let mut rects = vec![(
        [clip[0], track_y, clip[2], track_height],
        [0.0, 0.0, 0.0, 0.45 * alpha],
    )];
    let fill_width = clip[2] * fraction;
    if fill_width > 0.0 {
        let fill_x = if direction == UiControlDirection::RightToLeft {
            clip[0] + clip[2] - fill_width
        } else {
            clip[0]
        };
        rects.push((
            [fill_x, track_y, fill_width, track_height],
            [0.95, 0.95, 0.95, alpha],
        ));
    }
    rects
}

fn tab_rects(
    control: UiControl,
    value: f32,
    clip: [f32; 4],
    alpha: f32,
) -> Vec<([f32; 4], [f32; 4])> {
    let count = usize::try_from(control.max as i32 + 1).unwrap_or(0);
    if count == 0 || clip[2] <= 0.0 || clip[3] <= 0.0 {
        return Vec::new();
    }
    let selected = usize::try_from(value.round() as i32).unwrap_or(0);
    let width = clip[2] / count as f32;
    (0..count)
        .filter_map(|index| {
            let color = if index == selected {
                [0.95, 0.95, 0.95, alpha]
            } else {
                [0.0, 0.0, 0.0, 0.3 * alpha]
            };
            (width > 0.0).then_some((
                [clip[0] + width * index as f32, clip[1], width, clip[3]],
                color,
            ))
        })
        .collect()
}

fn dropdown_rects(
    control: UiControl,
    value: f32,
    clip: [f32; 4],
    alpha: f32,
) -> Vec<([f32; 4], [f32; 4])> {
    let range = control.max - control.min;
    let fraction = if range > 0.0 {
        ((value - control.min) / range).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let inset = (clip[2].min(clip[3]) * 0.12).min(clip[2] * 0.2);
    let width = (clip[2] - 2.0 * inset).max(0.0);
    let height = (clip[3] - 2.0 * inset).max(0.0);
    if width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }
    let mut rects = vec![(
        [clip[0] + inset, clip[1] + inset, width, height],
        [0.0, 0.0, 0.0, 0.45 * alpha],
    )];
    let fill = width * fraction;
    if fill > 0.0 {
        rects.push((
            [clip[0] + inset, clip[1] + inset, fill, height],
            [0.95, 0.95, 0.95, alpha],
        ));
    }
    let arrow = (height * 0.2).min(width * 0.1);
    if arrow > 0.0 {
        rects.push((
            [
                clip[0] + clip[2] - inset - arrow,
                clip[1] + inset,
                arrow,
                arrow,
            ],
            [1.0, 1.0, 1.0, alpha],
        ));
    }
    rects
}

/// Append the four clipped edges of a keyboard focus outline.
pub fn append_focus_ring(rects: &mut Vec<([f32; 4], [f32; 4])>, clip: [f32; 4]) {
    let [x, y, width, height] = clip;
    if [x, y, width, height].iter().any(|value| !value.is_finite()) || width <= 0.0 || height <= 0.0
    {
        return;
    }
    let thickness = 2.0_f32.min(width * 0.5).min(height * 0.5);
    for (origin, size) in [
        ([x, y], [width, thickness]),
        ([x, y + height - thickness], [width, thickness]),
        ([x, y + thickness], [thickness, height - 2.0 * thickness]),
        (
            [x + width - thickness, y + thickness],
            [thickness, height - 2.0 * thickness],
        ),
    ] {
        if size[0] > 0.0 && size[1] > 0.0 {
            rects.push((
                [origin[0], origin[1], size[0], size[1]],
                [1.0, 0.85, 0.15, 1.0],
            ));
        }
    }
}
