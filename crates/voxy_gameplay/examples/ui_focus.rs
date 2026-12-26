//! Spatial UI focus traversal over authored elements.
use voxy_gameplay::{FocusDirection, SceneUiRuntime, UiElement};
use voxy_scene::{SceneGraph, Transform};

fn main() {
    let mut scene = SceneGraph::new(4);
    let mut owners = Vec::new();
    for (index, label) in ["left", "middle", "right"].into_iter().enumerate() {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.02 + index as f32 * 0.33, 0.4],
                    size: [0.28, 0.2],
                    color: [0.2, 0.3, 0.5, 1.0],
                    layer: 0,
                    enabled: true,
                    action: Some(label.into()),
                    text: None,
                },
            )
            .unwrap();
        owners.push(owner);
    }
    let mut ui = SceneUiRuntime::new(3);
    ui.refresh(&scene, [1280.0, 720.0]).unwrap();
    assert!(ui.focus_owner(owners[0]));
    assert!(ui.focus_direction(FocusDirection::Right));
    let focused = ui.focused_owner().unwrap();
    println!("focused after right: {focused:?}");
    assert!(ui.focus_direction(FocusDirection::Right));
    assert!(!ui.focus_direction(FocusDirection::Right));
    assert!(ui.focus_direction(FocusDirection::Left));
    println!("spatial focus ok");
}
