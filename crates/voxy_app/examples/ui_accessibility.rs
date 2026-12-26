//! CPU-only accessibility-tree check; a platform AT bridge is a separate adapter.
use voxy_gameplay::{SceneUiSnapshot, UiAccessibility, UiElement, UiRole, extract_scene_ui};
use voxy_scene::{SceneGraph, Transform};

fn element(action: Option<&str>, enabled: bool) -> UiElement {
    UiElement {
        origin: [0.0; 2],
        size: [1.0; 2],
        color: [0.2, 0.3, 0.4, 1.0],
        layer: 0,
        enabled,
        action: action.map(str::to_owned),
        text: None,
    }
}

fn semantics(role: UiRole, label: &str, hidden: bool) -> UiAccessibility {
    UiAccessibility {
        role,
        label: label.into(),
        description: String::new(),
        hidden,
    }
}

fn main() {
    let mut scene = SceneGraph::new(3);
    let play = scene.spawn(None, Transform::default()).expect("play");
    scene
        .insert_component(play, element(Some("play"), true))
        .expect("element");
    scene
        .insert_component(play, semantics(UiRole::Button, "Play", false))
        .expect("a11y");
    let hidden = scene.spawn(None, Transform::default()).expect("hidden");
    scene
        .insert_component(hidden, element(None, true))
        .expect("element");
    scene
        .insert_component(hidden, semantics(UiRole::Panel, "Decorative", true))
        .expect("a11y");
    let slider = scene.spawn(None, Transform::default()).expect("slider");
    scene
        .insert_component(slider, element(Some("volume"), false))
        .expect("element");
    scene
        .insert_component(slider, semantics(UiRole::Slider, "Volume", false))
        .expect("a11y");

    let snapshot: SceneUiSnapshot = extract_scene_ui(&scene, [100.0; 2], 3).expect("extract");
    let tree = snapshot.accessibility_tree();
    assert_eq!(tree.len(), 2);
    assert_eq!(tree[0].role, UiRole::Button);
    assert!(!tree[1].enabled);
    println!(
        "a11y: {} nodes, first={:?} {}, second={:?} enabled={}",
        tree.len(),
        tree[0].role,
        tree[0].label,
        tree[1].role,
        tree[1].enabled
    );
}
