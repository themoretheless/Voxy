use super::*;
use crate::{UiElement, UiScroll, extract_scene_ui};
use voxy_scene::{NodeId, Transform};

pub(in crate::ui_scene) fn panel(
    scene: &mut SceneGraph,
    parent: Option<NodeId>,
    y: f32,
    size: [f32; 2],
) -> NodeId {
    let node = scene.spawn(parent, Transform::default()).unwrap();
    let element = UiElement {
        origin: [0.0, y],
        size,
        color: [0.2, 0.3, 0.4, 1.0],
        layer: 0,
        enabled: true,
        action: Some("press".into()),
        text: None,
    };
    scene.insert_component(node, element).unwrap();
    node
}

/// A list with a row taller than itself, so it shows a scrollbar.
pub(in crate::ui_scene) fn scrolling_list(scene: &mut SceneGraph) {
    let list = panel(scene, None, 0.0, [0.5, 0.5]);
    scene.insert_component(list, UiScroll::default()).unwrap();
    panel(scene, Some(list), 0.0, [1.0, 2.0]);
}

#[test]
fn a_background_comes_before_the_indicators_of_its_control() {
    let mut scene = SceneGraph::new(1);
    panel(&mut scene, None, 0.0, [0.5, 0.5]);
    let mut element = extract_scene_ui(&scene, [200.0, 100.0], 1)
        .unwrap()
        .elements
        .remove(0);
    let clip = element.clip.unwrap();
    let slider = UiControl::slider(5.0, 0.0, 10.0, 0.0).unwrap();
    // The caller's state wins over the value authored in the control.
    let state = (2.5, false);
    let indicators = control_overlay_rects(slider, state, element.indicator_clip(clip), true);
    assert_eq!(indicators.len(), 2);

    let background = (clip, element.descriptor.color);
    assert_eq!(element_overlay_rects(&element, None), [background]);
    let rects = element_overlay_rects(&element, Some((slider, state)));
    assert_eq!(rects[0], background);
    assert_eq!(rects[1..], indicators);

    element.descriptor.color[3] = 0.0;
    let rects = element_overlay_rects(&element, Some((slider, state)));
    assert_eq!(rects, indicators, "a transparent panel keeps its control");
    element.enabled = false;
    let rects = element_overlay_rects(&element, Some((slider, state)));
    assert_ne!(rects, indicators, "a disabled control is dimmed");
    element.clip = None;
    assert!(element_overlay_rects(&element, Some((slider, state))).is_empty());
}

#[test]
fn the_focus_ring_comes_before_the_scrollbars() {
    let mut scene = SceneGraph::new(3);
    scrolling_list(&mut scene);
    let mut ui = SceneUiRuntime::new(3);
    ui.refresh(&scene, [200.0, 100.0]).unwrap();
    let snapshot = ui.snapshot().unwrap().clone();
    let bars: Vec<_> = crate::scrollbar_rects(&snapshot, &scene)
        .into_iter()
        .map(|(_, rect, color)| (rect, color))
        .collect();
    assert!(!bars.is_empty());
    assert_eq!(hud_focus_rects(&snapshot, &ui, None, &scene), bars);

    assert!(ui.focus_direction(crate::FocusDirection::Down));
    let owner = ui.focused_owner().unwrap();
    let focused = snapshot.elements.iter().find(|e| e.owner == owner).unwrap();
    let mut expected = Vec::new();
    append_focus_ring(&mut expected, focused.clip.unwrap());
    assert_eq!(expected.len(), 4);
    expected.extend(bars);
    assert_eq!(hud_focus_rects(&snapshot, &ui, None, &scene), expected);
}
