//! CPU-only AccessKit tree check for the scene UI accessibility bridge.
use voxy_gameplay::{UiAccessibility, UiElement, UiRole, extract_scene_ui};
use voxy_scene::{SceneGraph, Transform};

fn main() {
    let mut scene = SceneGraph::new(2);
    let button = scene.spawn(None, Transform::default()).expect("button");
    scene
        .insert_component(
            button,
            UiElement {
                origin: [0.0; 2],
                size: [1.0; 2],
                color: [0.2, 0.3, 0.4, 1.0],
                layer: 0,
                enabled: true,
                action: Some("play".into()),
                text: None,
            },
        )
        .expect("element");
    scene
        .insert_component(
            button,
            UiAccessibility {
                role: UiRole::Button,
                label: "Play".into(),
                description: "Start the level".into(),
                hidden: false,
            },
        )
        .expect("a11y");
    let snapshot = extract_scene_ui(&scene, [100.0; 2], 2).expect("snapshot");
    let update = snapshot.accesskit_tree_update();
    assert_eq!(update.nodes.len(), 2);
    println!(
        "accesskit: nodes={} root={:?} button={:?} label={:?}",
        update.nodes.len(),
        update.tree.as_ref().map(|tree| tree.root),
        update.nodes[1].1.role(),
        update.nodes[1].1.label()
    );
}
