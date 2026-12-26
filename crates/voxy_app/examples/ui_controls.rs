//! CPU-only scene UI control check: no window or GPU is required.
use voxy_gameplay::{SceneUiRuntime, UiControl, UiControlKind, UiElement};
use voxy_scene::{SceneGraph, Transform};

fn element(origin: [f32; 2], size: [f32; 2], action: Option<&str>) -> UiElement {
    UiElement {
        origin,
        size,
        color: [0.2, 0.3, 0.4, 1.0],
        layer: 0,
        enabled: true,
        action: action.map(str::to_owned),
        text: None,
    }
}

fn main() {
    let mut scene = SceneGraph::new(2);
    let checkbox = scene.spawn(None, Transform::default()).expect("node");
    scene
        .insert_component(checkbox, element([0.0, 0.0], [0.5, 1.0], Some("mute")))
        .expect("element");
    scene
        .insert_component(checkbox, UiControl::checkbox(false))
        .expect("control");
    let slider = scene.spawn(None, Transform::default()).expect("node");
    scene
        .insert_component(slider, element([0.5, 0.0], [0.5, 1.0], Some("volume")))
        .expect("element");
    scene
        .insert_component(
            slider,
            UiControl::slider(0.0, 0.0, 10.0, 1.0).expect("slider"),
        )
        .expect("control");

    let mut ui = SceneUiRuntime::new(2);
    ui.refresh(&scene, [100.0, 100.0]).expect("refresh");

    ui.pointer_move(Some([25.0, 50.0]));
    ui.pointer_press().expect("press");
    ui.pointer_release();
    let toggle = ui.take_control_event().expect("checkbox event");
    assert_eq!(toggle.kind, UiControlKind::Checkbox);
    assert!(toggle.checked);

    ui.pointer_move(Some([75.0, 50.0]));
    ui.pointer_press().expect("press");
    ui.take_control_event().expect("slider press event");
    ui.pointer_move(Some([95.0, 50.0]));
    ui.pointer_release();
    let volume = ui.take_control_event().expect("slider release event");
    assert_eq!(volume.kind, UiControlKind::Slider);
    assert!((volume.value - 9.0).abs() < f32::EPSILON);

    println!(
        "ui-controls: mute={}, volume={}, action={:?}",
        toggle.checked,
        ui.control_value(slider).expect("slider state").0,
        volume.action
    );
}
