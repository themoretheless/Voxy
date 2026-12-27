//! The panel with the player's keys, driven with keys, and the file that keeps them.

use v2_ecs::World;
use v2_runtime::{
    CONTROLS_FILE, InputAction, InputKey, InputState, MouseBtn, Overrides, PadControl,
};

fn press(input: &mut InputState, keys: &[InputKey]) {
    for &key in keys {
        input.on_key(key, true);
        input.on_key(key, false);
    }
}

fn selected(input: &InputState) -> String {
    let lines = input.panel_lines();
    let line = lines.iter().find(|l| l.starts_with('>'));
    line.map_or(String::new(), |l| l[2..].to_string())
}

/// Opens the panel, if it is closed, and moves to the row with this label.
fn go_to(input: &mut InputState, label: &str) {
    if !input.panel_open() {
        press(input, &[InputKey::F2]);
    }
    press(input, &[InputKey::Up; 30]);
    for _ in 0..30 {
        if selected(input).starts_with(&format!("{label}:")) {
            return;
        }
        press(input, &[InputKey::Down]);
    }
    panic!("no row `{label}`");
}

fn keys(input: &mut InputState, label: &str) -> String {
    go_to(input, label);
    selected(input)[label.len() + 1..].trim().to_string()
}

fn capture(input: &mut InputState, label: &str, key: InputKey) {
    go_to(input, label);
    press(input, &[InputKey::Enter, key]);
}

#[test]
fn captured_key_is_added_and_taken_from_the_other_action() {
    let mut input = InputState::default();
    capture(&mut input, "jump", InputKey::W);
    assert_eq!(keys(&mut input, "jump"), "Space  Pad South  W");
    assert_eq!(keys(&mut input, "move forward"), "Pad LY  Up");
    press(&mut input, &[InputKey::Escape]);
    assert!(!input.panel_open());
    input.on_key(InputKey::W, true);
    assert!(input.action("jump").held && !input.action("move_z").held);
    input.on_key(InputKey::Up, true);
    assert_eq!(input.action("move_z").value, -1.0);

    // The same key for the other side of one axis changes sides.
    capture(&mut input, "move right", InputKey::A);
    assert_eq!(keys(&mut input, "move left"), "Pad LX  Left");
    press(&mut input, &[InputKey::F2]);
    input.on_key(InputKey::A, true);
    assert_eq!(input.action("move_x").value, 1.0);
}

#[test]
fn one_shift_can_be_taken_from_an_action_with_both() {
    let mut input = InputState::default();
    let mut world = World::new();
    for (name, keys) in [
        ("run", "Shift"),
        ("jump", "Space"),
        ("roll", "Shift, Right Shift*0.5"),
    ] {
        let e = world.spawn();
        world.insert(e, InputAction::new(name, keys, ""));
    }
    input.sync_actions(&world);
    capture(&mut input, "jump", InputKey::LeftShift);
    assert_eq!(keys(&mut input, "run"), "Right Shift");
    assert_eq!(keys(&mut input, "roll"), "Right Shift");
    assert_eq!(input.problem(), None);
    press(&mut input, &[InputKey::F2]);
    input.on_key(InputKey::LeftShift, true);
    assert!(input.action("jump").held && !input.action("run").held);
    assert!(!input.action("roll").held);
    input.on_key(InputKey::LeftShift, false);
    // With its original keys it gets both back.
    go_to(&mut input, "run");
    press(&mut input, &[InputKey::Backspace]);
    assert_eq!(keys(&mut input, "run"), "Shift");
    assert_eq!(keys(&mut input, "jump"), "Space");
}

#[test]
fn cancel_restores_both() {
    let mut input = InputState::default();
    // Out of a capture nothing has changed.
    go_to(&mut input, "jump");
    press(&mut input, &[InputKey::Enter, InputKey::Escape]);
    assert!(input.panel_open(), "the first Esc only ends the capture");
    assert!(input.overrides().is_empty());
    // After it the last change can be taken back, with what the other action has lost.
    capture(&mut input, "jump", InputKey::W);
    assert!(!input.overrides().is_empty());
    press(&mut input, &[InputKey::Delete]);
    assert!(input.overrides().is_empty());
    assert_eq!(keys(&mut input, "jump"), "Space  Pad South");
    assert_eq!(keys(&mut input, "move forward"), "Pad LY  W  Up");
}

#[test]
fn original_keys_come_back_to_their_action() {
    let mut input = InputState::default();
    capture(&mut input, "jump", InputKey::W);
    capture(&mut input, "jump", InputKey::J);
    capture(&mut input, "move left", InputKey::B);
    go_to(&mut input, "move forward");
    press(&mut input, &[InputKey::Backspace]);
    assert_eq!(keys(&mut input, "move forward"), "Pad LY  W  Up");
    assert_eq!(keys(&mut input, "jump"), "Space  Pad South  J");
    go_to(&mut input, "move right");
    press(&mut input, &[InputKey::Backspace]);
    assert_eq!(keys(&mut input, "move left"), "Pad LX  A  Left");
    // Two actions may share a control in the scene, and this does not part them.
    go_to(&mut input, "jump");
    press(&mut input, &[InputKey::Backspace]);
    assert_eq!(keys(&mut input, "ui activate"), "Pad South");
    assert!(input.overrides().is_empty());
}

#[test]
fn reserved_keys_are_refused() {
    let mut input = InputState::default();
    go_to(&mut input, "jump");
    press(&mut input, &[InputKey::Enter]);
    for key in [
        InputKey::F5,
        InputKey::F6,
        InputKey::F9,
        InputKey::F10,
        InputKey::F11,
        InputKey::F12,
        InputKey::P,
        InputKey::Tab,
        InputKey::Enter,
    ] {
        press(&mut input, &[key]);
        let lines = input.panel_lines();
        assert!(lines.last().unwrap().contains("Reserved"), "{key:?}");
        assert!(input.overrides().is_empty());
    }
    // It still waits for a good one.
    press(&mut input, &[InputKey::Backspace]);
    assert_eq!(keys(&mut input, "jump"), "Space  Pad South  Backspace");
}

#[test]
fn key_up_passes_through_the_open_panel() {
    let mut input = InputState::default();
    input.on_key(InputKey::D, true);
    input.on_pad(0, PadControl::LeftY, 1.0);
    input.on_button(MouseBtn::Left, true);
    press(&mut input, &[InputKey::F2]);
    input.end_step();
    // The game hears of nothing new.
    press(&mut input, &[InputKey::Space]);
    input.on_button(MouseBtn::Right, true);
    input.on_pad(0, PadControl::South, 1.0);
    input.on_scroll(1.0);
    assert!(!input.action("jump").pressed && !input.mouse_down(MouseBtn::Right));
    assert!(input.keys_pressed.is_empty() && input.scroll_delta == 0.0);
    // What was held is let go.
    input.on_key(InputKey::D, false);
    input.on_pad(0, PadControl::LeftY, 0.0);
    input.on_button(MouseBtn::Left, false);
    input.on_button(MouseBtn::Right, false);
    assert!(input.action("move_x").released && input.action("move_z").released);
    assert!(input.mouse_released(MouseBtn::Left) && !input.mouse_released(MouseBtn::Right));
    press(&mut input, &[InputKey::Escape]);
    assert!(!input.action("move_x").held && !input.key_down(InputKey::Escape));
}

#[test]
fn a_held_key_is_one_press_for_the_panel() {
    let mut input = InputState::default();
    for _ in 0..3 {
        input.on_key(InputKey::F2, true);
        assert!(input.panel_open());
    }
    input.on_key(InputKey::F2, false);
    let first = selected(&input);
    for _ in 0..3 {
        input.on_key(InputKey::Down, true);
    }
    input.on_key(InputKey::Down, false);
    let second = selected(&input);
    press(&mut input, &[InputKey::Up]);
    assert_eq!(selected(&input), first);
    assert_ne!(first, second);
}

#[test]
fn mouse_and_pad_can_be_captured() {
    let mut input = InputState::default();
    go_to(&mut input, "jump");
    input.on_button(MouseBtn::Left, true);
    assert!(input.overrides().is_empty(), "nobody has asked for it");
    press(&mut input, &[InputKey::Enter]);
    input.on_button(MouseBtn::Middle, true);
    press(&mut input, &[InputKey::Enter]);
    let own = input.overrides().clone();
    input.on_pad(1, PadControl::East, 0.3);
    assert_eq!(*input.overrides(), own, "barely touched");
    input.on_pad(1, PadControl::East, 1.0);
    let expected = "Space  Pad South  Mouse Middle  Pad2 East";
    assert_eq!(keys(&mut input, "jump"), expected);
    // A stick pushed to the left for "move right" is turned over.
    go_to(&mut input, "move right");
    press(&mut input, &[InputKey::Enter]);
    input.on_pad(0, PadControl::LeftX, -0.9);
    press(&mut input, &[InputKey::F2]);
    input.on_pad(0, PadControl::LeftX, -1.0);
    assert_eq!(input.action("move_x").value, 1.0);
}

#[test]
fn overrides_round_trip_and_ignore_unknown_actions() {
    let folder = std::env::temp_dir().join(format!("voxy_v2_controls_{}", std::process::id()));
    let path = folder.join("deep").join(CONTROLS_FILE);
    assert!(Overrides::load(&path).unwrap().is_empty(), "no file yet");
    let mut input = InputState::default();
    capture(&mut input, "jump", InputKey::W);
    capture(&mut input, "move left", InputKey::Comma);
    input.overrides().save(&path).unwrap();
    let own = Overrides::load(&path).unwrap();
    assert_eq!(own, *input.overrides());

    let text = own.to_json().replace("\"move_x\"", "\"swim\"");
    let mut other = InputState::default();
    other.set_overrides(Overrides::from_json(&text).unwrap());
    assert_eq!(other.problem(), None);
    press(&mut other, &[InputKey::W, InputKey::Comma]);
    assert!(other.action("jump").pressed && !other.action("move_x").pressed);

    // They hold for the actions of a scene, too, and one that is broken leaves the scene's keys.
    let mut world = World::new();
    let e = world.spawn();
    world.insert(e, InputAction::new("jump", "J", ""));
    other.sync_actions(&world);
    other.end_step();
    press(&mut other, &[InputKey::W]);
    assert!(other.action("jump").pressed);
    let broken = own.to_json().replace("Pad South", "Pad Nowhere");
    other.set_overrides(Overrides::from_json(&broken).unwrap());
    other.end_step();
    press(&mut other, &[InputKey::W]);
    assert!(!other.action("jump").pressed);
    press(&mut other, &[InputKey::J]);
    assert!(other.action("jump").pressed);
    assert!(other.problem().unwrap().contains("Pad Nowhere"));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn broken_file_gives_defaults() {
    let path = std::env::temp_dir().join(format!("voxy_v2_broken_{}.json", std::process::id()));
    for text in [
        "",
        "{",
        "[]",
        "{}",
        r#"{"actions":{"jump":{"positive":"J"}}}"#,
    ] {
        std::fs::write(&path, text).unwrap();
        let error = Overrides::load(&path).unwrap_err();
        assert!(error.contains("voxy_v2_broken"), "{error}");
    }
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn eight_rows_keep_the_selected_one_visible() {
    let mut input = InputState::default();
    press(&mut input, &[InputKey::F2]);
    let rows = |input: &InputState| {
        let lines = input.panel_lines();
        let rows = lines.iter().filter(|l| l.starts_with(['>', ' ']));
        rows.cloned().collect::<Vec<_>>()
    };
    // Eleven actions, four of them with two sides.
    let mut marks = Vec::new();
    for _ in 0..16 {
        let rows = rows(&input);
        assert_eq!(rows.len(), 8);
        marks.push(rows.iter().position(|r| r.starts_with('>')).unwrap());
        press(&mut input, &[InputKey::Down]);
    }
    assert_eq!(marks, [0, 1, 2, 3, 4, 4, 4, 4, 4, 4, 4, 4, 5, 6, 7, 7]);
}

#[test]
fn a_held_key_works_at_once_and_is_not_pressed_again() {
    let mut input = InputState::default();
    let mut world = World::new();
    let e = world.spawn();
    world.insert(e, InputAction::new("run", "R", ""));
    world.insert(e, InputAction::new("jump", "J, K", ""));
    input.sync_actions(&world);
    input.on_key(InputKey::J, true);
    input.on_key(InputKey::R, true);
    input.end_step();
    let change = |text: &str| {
        Overrides::from_json(&format!(
            r#"{{"actions":{{"jump":{{"positive":"{text}","negative":""}}}}}}"#
        ))
    };
    input.set_overrides(change("K, J").unwrap());
    let jump = input.action("jump");
    assert!(jump.held && !jump.pressed);
    input.set_overrides(change("K").unwrap());
    assert!(input.action("jump").released);
    input.end_step();
    input.set_overrides(change("R").unwrap());
    let jump = input.action("jump");
    assert!(jump.held && jump.pressed);
}
