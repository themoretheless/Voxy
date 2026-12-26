//! CPU-only widget-state check; rendering and native events are caller-owned.
use voxy_ui::{Button, Checkbox, Slider, TextInput};

fn main() {
    let mut button = Button::new(true);
    button.set_hovered(true);
    assert!(button.pointer_press());
    assert!(button.pointer_release());

    let mut checkbox = Checkbox::new(false, true);
    checkbox.set_hovered(true);
    assert!(checkbox.pointer_press());
    assert!(checkbox.pointer_release());

    let rect = [0.0, 0.0, 100.0, 20.0];
    let mut slider = Slider::new(0.0, 0.0, 10.0, 1.0, true).expect("slider");
    assert!(slider.pointer_press(55.0, rect).expect("press"));
    assert!(slider.pointer_move(90.0, rect).expect("move"));
    assert!(slider.pointer_release());

    let mut text = TextInput::new(64);
    text.insert("Hello").expect("insert");
    text.move_left(false);
    text.insert("!").expect("insert");
    assert_eq!(text.text(), "Hell!o");
    assert!(text.backspace());
    assert_eq!(text.text(), "Hello");

    println!(
        "ui: button_clicked, checkbox={}, slider={}, text={:?}",
        checkbox.checked(),
        slider.value(),
        text.text()
    );
}
