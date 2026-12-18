//! CPU-only scene text-input editing check.
use voxy_gameplay::{SceneUiRuntime, TextCursorMove, UiElement, UiTextInput};
use voxy_scene::{SceneGraph, Transform};

fn main() {
    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).expect("node");
    scene
        .insert_component(
            owner,
            UiElement {
                origin: [0.0; 2],
                size: [1.0; 2],
                color: [0.2, 0.3, 0.4, 1.0],
                layer: 0,
                enabled: true,
                action: None,
                text: None,
            },
        )
        .expect("element");
    scene
        .insert_component(
            owner,
            UiTextInput {
                text: "name".into(),
                max_bytes: 32,
                ..Default::default()
            },
        )
        .expect("input");
    let mut ui = SceneUiRuntime::new(1);
    ui.refresh(&scene, [100.0; 2]).expect("refresh");
    ui.pointer_move(Some([50.0; 2]));
    ui.pointer_press().expect("press");
    ui.select_all_text();
    ui.insert_text("Voxy").expect("insert");
    ui.move_text_cursor(TextCursorMove::End, false);
    ui.insert_text("!").expect("insert");
    assert_eq!(ui.text_value(owner), Some("Voxy!"));
    let event = ui.backspace_text().expect("backspace");
    assert_eq!(event.text, "Voxy");
    println!(
        "text-input: value={:?} cursor={} focused={:?}",
        ui.text_value(owner),
        event.cursor,
        ui.text_focus()
    );
}
