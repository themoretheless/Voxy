//! Named actions: what keys, buttons and pads make of them, step by step.

use std::collections::HashMap;
use v2_ecs::{Name, World};
use v2_math::Vec2;
use v2_runtime::{
    ActionState, Control, EngineContext, EngineRuntime, GamePlugin, InputAction, InputKey,
    InputState, MouseBtn, PadControl, check_actions,
};
use v2_world::VoxelWorld;

/// An input that has read these actions from a world.
fn input_with(actions: &[InputAction]) -> (World, InputState) {
    let mut world = World::new();
    for action in actions {
        let e = world.spawn();
        world.insert(e, Name::new(format!("Object {}", action.name)));
        world.insert(e, action.clone());
    }
    let mut input = InputState::default();
    input.sync_actions(&world);
    (world, input)
}

fn tap(input: &mut InputState, key: InputKey) {
    input.on_key(key, true);
    input.on_key(key, false);
}

fn edges(state: ActionState) -> (bool, bool, bool) {
    (state.held, state.pressed, state.released)
}

#[test]
fn opposite_keys_cancel_and_values_clamp() {
    let mut input = InputState::default();
    input.on_key(InputKey::A, true);
    assert_eq!(input.action("move_x").value, -1.0);
    input.on_key(InputKey::D, true);
    assert_eq!(input.action("move_x").value, 0.0);
    assert!(!input.action("move_x").held);
    input.on_key(InputKey::A, false);
    input.on_key(InputKey::Right, true);
    assert_eq!(input.action("move_x").value, 1.0, "D and Right");
    // Forward is negative.
    input.on_key(InputKey::W, true);
    assert_eq!(input.action("move_z").value, -1.0);
}

#[test]
fn dead_zone_rescales_after_the_sum() {
    let action = InputAction {
        dead_zone: 0.2,
        ..InputAction::new("lean", "Pad LX, E*0.6, Q*0.2", "Z*0.6, X*0.15")
    };
    let (_, mut input) = input_with(&[action]);
    let mut value = |keys: &[InputKey]| {
        keys.iter().for_each(|&k| input.on_key(k, true));
        let value = input.action("lean").value;
        keys.iter().for_each(|&k| input.on_key(k, false));
        value
    };
    let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
    assert!(close(value(&[InputKey::E]), 0.5));
    assert!(close(value(&[InputKey::Z]), -0.5));
    assert_eq!(value(&[InputKey::Q]), 0.0);
    // 0.6 - 0.15 is beyond the zone, although one of the two alone is not.
    assert!(close(value(&[InputKey::E, InputKey::X]), 0.3125));
    input.on_pad(0, PadControl::LeftX, 1.0);
    assert_eq!(input.action("lean").value, 1.0);
}

/// Counts what the steps of a game see of one action.
#[derive(Default)]
struct Witness {
    steps: u32,
    pressed: u32,
    released: u32,
}

impl GamePlugin for Witness {
    fn name(&self) -> &'static str {
        "witness"
    }
    fn setup_world(&mut self, _: &mut World, _: &mut VoxelWorld) {}
    fn fixed_update(&mut self, _: &mut World, _: &mut VoxelWorld, input: &InputState, _: f32) {
        let jump = input.action("jump");
        self.steps += 1;
        self.pressed += jump.pressed as u32;
        self.released += jump.released as u32;
    }
}

#[test]
fn short_tap_reaches_exactly_one_step() {
    let mut ctx = EngineContext::new_headless().unwrap();
    let mut runtime = EngineRuntime::new(&ctx).unwrap();
    let mut game = Witness::default();
    tap(&mut runtime.input, InputKey::Space);
    runtime.advance(&mut ctx, &mut game, 0.001);
    assert_eq!((game.steps, game.pressed), (0, 0));
    assert!(runtime.input.action("jump").pressed, "it waits for a step");
    runtime.advance(&mut ctx, &mut game, 0.09);
    assert_eq!((game.steps, game.pressed, game.released), (5, 1, 1));

    // The game stands still behind the panel.
    runtime.input.on_key(InputKey::F2, true);
    runtime.advance(&mut ctx, &mut game, 0.09);
    assert_eq!(game.steps, 5);
}

#[test]
fn last_of_two_keys_releases() {
    let mut input = InputState::default();
    input.on_key(InputKey::D, true);
    input.on_key(InputKey::Right, true);
    input.end_step();
    input.on_key(InputKey::D, false);
    assert_eq!(edges(input.action("move_x")), (true, false, false));
    // A tap of the other key is no news either.
    tap(&mut input, InputKey::D);
    assert_eq!(edges(input.action("move_x")), (true, false, false));
    input.on_key(InputKey::Right, false);
    assert_eq!(edges(input.action("move_x")), (false, false, true));
    input.end_step();
    assert_eq!(input.action("move_x"), ActionState::default());
}

#[test]
fn losing_focus_releases_and_forgets_unread_presses() {
    let mut input = InputState::default();
    input.on_key(InputKey::D, true);
    input.on_pad(0, PadControl::LeftY, 1.0);
    input.end_step();
    tap(&mut input, InputKey::Space);
    input.on_button(MouseBtn::Left, true);
    input.set_focused(false);
    assert_eq!(edges(input.action("move_x")), (false, false, true));
    assert_eq!(edges(input.action("move_z")), (false, false, true));
    assert!(!input.action("jump").pressed);
    assert!(!input.key_pressed(InputKey::Space) && !input.mouse_pressed(MouseBtn::Left));
    assert!(input.key_released(InputKey::D) && input.mouse_released(MouseBtn::Left));
    input.end_step();

    // Nothing gets in without focus, and focus alone brings nothing back.
    input.on_pad(0, PadControl::LeftY, 1.0);
    input.on_key(InputKey::D, true);
    input.on_button(MouseBtn::Left, true);
    input.activate("jump").unwrap();
    input.set_focused(true);
    for name in ["move_x", "move_z", "jump"] {
        assert_eq!(input.action(name), ActionState::default(), "{name}");
    }
    assert!(!input.key_down(InputKey::D) && !input.mouse_down(MouseBtn::Left));
    input.on_key(InputKey::D, true);
    assert_eq!(edges(input.action("move_x")), (true, true, false));
}

#[test]
fn the_pointer_does_not_jump_when_it_comes_back() {
    let mut input = InputState::default();
    input.on_pointer(Vec2::new(500.0, 300.0));
    assert_eq!(input.mouse_delta, Vec2::ZERO);
    input.on_pointer(Vec2::new(510.0, 300.0));
    assert_eq!(input.mouse_delta, Vec2::new(10.0, 0.0));
    input.end_step();
    input.set_focused(false);
    input.set_focused(true);
    input.on_pointer(Vec2::new(20.0, 20.0));
    assert_eq!(input.mouse_delta, Vec2::ZERO);
    assert_eq!(input.mouse_pos, Vec2::new(20.0, 20.0));
}

#[test]
fn pad_dead_zone_does_not_rescale() {
    let mut input = InputState::default();
    let mut x = |raw: f32| {
        input.on_pad(0, PadControl::LeftX, raw);
        input.action("move_x").value
    };
    for (raw, value) in [
        (0.14, 0.0),
        (0.15, 0.15),
        (-0.4, -0.4),
        (f32::NAN, 0.0),
        (3.0, 1.0),
        (f32::INFINITY, 0.0),
    ] {
        assert_eq!(x(raw), value, "{raw}");
    }
    // Only the right stick is turned over.
    input.on_pad(0, PadControl::LeftY, 0.5);
    input.on_pad(0, PadControl::RightY, 0.5);
    assert_eq!(input.action("move_z").value, 0.5);
    assert_eq!(input.action("look_y").value, -0.5);
    assert_eq!(input.pad(0).value(PadControl::RightY), -0.5);
}

#[test]
fn unplugging_a_pad_keeps_the_keyboard() {
    let twice = InputAction::new("fire", "Pad South, Pad2 South", "");
    let (_, mut input) = input_with(&[InputAction::new("jump", "Space, Pad South", ""), twice]);
    input.on_key(InputKey::Space, true);
    input.on_pad(0, PadControl::South, 1.0);
    input.end_step();
    assert!(input.pad(0).connected && !input.pad(1).connected);
    input.disconnect_pad(0);
    assert!(!input.pad(0).connected);
    assert_eq!(edges(input.action("jump")), (true, false, false));
    assert_eq!(edges(input.action("fire")), (false, false, true));
    input.end_step();

    // Another pad has nothing to do with it.
    input.on_pad(1, PadControl::South, 1.0);
    input.on_pad(0, PadControl::South, 1.0);
    input.disconnect_pad(0);
    assert!(input.action("fire").held);
    input.on_key(InputKey::Space, false);
    assert!(!input.action("jump").held, "the second pad is not in it");
    input.on_pad(99, PadControl::South, 1.0);
}

#[test]
fn bad_binding_disables_only_its_action() {
    for (positive, negative, problem) in [
        ("Hyperspace", "", "no control `Hyperspace`"),
        ("E, E", "", "twice"),
        ("E", "e", "twice"),
        ("E*0", "", "scale"),
        ("E*2", "", "scale"),
        ("E*-1", "", "scale"),
        ("E*NaN", "", "scale"),
        ("E*much", "", "scale"),
        ("E,,Q", "", "no control ``"),
        ("Pad5 South", "", "no control"),
        ("Pad0 South", "", "no control"),
    ] {
        let bad = InputAction::new("bad", positive, negative);
        let (world, mut input) = input_with(&[bad, InputAction::new("good", "E", "")]);
        input.on_key(InputKey::E, true);
        assert!(input.action("good").held);
        let told = input.problem().expect(positive);
        assert!(told.contains("Object bad"), "{told}");
        assert!(told.contains(problem), "{told}");
        assert_eq!(check_actions(&world).unwrap_err(), told);
        assert_eq!(input.action("bad"), ActionState::default());
    }
}

#[test]
fn of_two_actions_with_one_name_the_first_object_works() {
    let actions = [
        InputAction::new("fire", "E", ""),
        InputAction::new("fire", "Q", ""),
        InputAction::new("", "Q", ""),
    ];
    let (mut world, mut input) = input_with(&actions);
    input.on_key(InputKey::Q, true);
    assert!(!input.action("fire").held);
    let told = input.problem().unwrap();
    assert!(told.contains("another object"), "{told}");
    // When it is gone, the other one steps in with the key that is held.
    let first = world.entities()[0];
    world.advance_tick();
    world.despawn(first);
    input.sync_actions(&world);
    assert!(input.action("fire").held);
    assert!(input.problem().unwrap().contains("no name"));
}

#[test]
fn authored_actions_replace_defaults() {
    let (mut world, mut input) = input_with(&[]);
    assert_eq!(input.problem(), None);
    for action in InputAction::defaults() {
        input.action(&action.name);
    }
    assert_eq!(input.problem(), None, "all of them exist");
    let e = world.spawn();
    world.insert(e, InputAction::new("jump", "J", ""));
    world.advance_tick();
    input.sync_actions(&world);
    tap(&mut input, InputKey::Space);
    assert!(!input.action("jump").pressed);
    tap(&mut input, InputKey::J);
    assert!(input.action("jump").pressed);
    assert_eq!(input.action("move_x"), ActionState::default());
    let told = input.problem().unwrap();
    assert!(told.contains("unknown input action `move_x`"), "{told}");

    // A change is noticed also when it comes later in the tick that was read last.
    input.end_step();
    world.get_mut::<InputAction>(e).unwrap().positive = "K".into();
    input.on_key(InputKey::K, true);
    input.sync_actions(&world);
    assert_eq!(edges(input.action("jump")), (true, true, false));
    world.despawn(e);
    input.sync_actions(&world);
    tap(&mut input, InputKey::D);
    assert!(input.action("move_x").pressed);
}

#[test]
fn a_tool_can_press_an_action() {
    let mut input = InputState::default();
    input.activate("jump").unwrap();
    assert_eq!(edges(input.action("jump")), (false, true, true));
    input.end_step();
    input.on_key(InputKey::Space, true);
    input.end_step();
    input.activate("jump").unwrap();
    assert_eq!(edges(input.action("jump")), (true, true, false));
    assert!(input.activate("fly").unwrap_err().contains("fly"));

    input.press_action("move_x", -0.5, 2).unwrap();
    let mut seen = Vec::new();
    for _ in 0..4 {
        let state = input.action("move_x");
        seen.push((state.value, state.pressed, state.released));
        input.end_step();
    }
    let expected = [
        (-0.5, true, false),
        (-0.5, false, false),
        (0.0, false, true),
        (0.0, false, false),
    ];
    assert_eq!(seen, expected);
    for bad in [1.5, f32::NAN] {
        assert!(input.press_action("move_x", bad, 1).is_err());
    }
    assert!(input.press_action("fly", 1.0, 1).is_err());
}

#[test]
fn every_control_has_a_name_that_reads_back() {
    let keys = InputKey::ALL.iter().map(|&k| Control::Key(k));
    let buttons = [MouseBtn::Left, MouseBtn::Right, MouseBtn::Middle].map(Control::Mouse);
    let pads = (0..4).flat_map(|p| PadControl::ALL.iter().map(move |&c| Control::Pad(p, c)));
    let mut names = std::collections::HashSet::new();
    for control in keys.chain(buttons).chain(pads) {
        let name = control.name();
        assert_eq!(Control::parse(&name), Some(control), "{name}");
        assert_eq!(Control::parse(&name.to_lowercase()), Some(control));
        assert!(!name.contains([',', '*']) && names.insert(name));
    }
}

#[test]
fn either_shift_is_shift() {
    let (_, mut input) = input_with(&[InputAction::new("run", "Shift", "")]);
    input.on_key(InputKey::LeftShift, true);
    input.on_key(InputKey::RightShift, true);
    input.on_key(InputKey::LeftShift, false);
    assert!(input.action("run").held && input.key_down(InputKey::Shift));
    input.on_key(InputKey::RightShift, false);
    assert!(!input.action("run").held && input.key_released(InputKey::Shift));
}

/// Name, controls with their scales, dead zone.
type ModelAction = (String, Vec<(Control, f32)>, f32);

/// The rules in their plainest form: everything is computed anew after each event.
struct Model {
    actions: Vec<ModelAction>,
    values: HashMap<String, f32>,
    states: Vec<ActionState>,
}

impl Model {
    fn set(&mut self, control: Control, value: f32) {
        self.values.insert(control.name(), value);
        self.update();
    }

    fn update(&mut self) {
        for ((_, bindings, zone), state) in self.actions.iter().zip(&mut self.states) {
            let value = |c: &Control| self.values.get(&c.name()).copied().unwrap_or(0.0);
            let sum: f32 = bindings.iter().map(|(c, scale)| value(c) * scale).sum();
            let sum = sum.clamp(-1.0, 1.0);
            let value = match sum.abs() <= *zone {
                true => 0.0,
                false => sum.signum() * (sum.abs() - zone) / (1.0 - zone),
            };
            let held = value.abs() > 1e-6;
            state.pressed |= held && !state.held;
            state.released |= !held && state.held;
            (state.value, state.held) = (value, held);
        }
    }
}

#[test]
fn random_events_match_a_simple_model() {
    let mut seed = 7u64;
    let mut random = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let mut controls: Vec<Control> = InputKey::ALL[..12]
        .iter()
        .map(|&k| Control::Key(k))
        .collect();
    controls.extend([MouseBtn::Left, MouseBtn::Right].map(Control::Mouse));
    for pad in 0..2 {
        let pads = [PadControl::LeftX, PadControl::DpadY, PadControl::South];
        controls.extend(pads.map(|c| Control::Pad(pad, c)));
    }
    let mut model = Model {
        actions: Vec::new(),
        values: HashMap::new(),
        states: vec![ActionState::default(); 9],
    };
    let mut scene = Vec::new();
    for i in 0..9 {
        let (mut bindings, mut lists) = (Vec::new(), [Vec::new(), Vec::new()]);
        for _ in 0..4 {
            let control = controls[random(controls.len())];
            if bindings.iter().any(|(c, _)| *c == control) {
                continue;
            }
            let (side, scale) = (random(2), [1.0, 0.5, 0.25][random(3)]);
            bindings.push((control, scale * [1.0, -1.0][side]));
            lists[side].push(format!("{} * {scale}", control.name()));
        }
        let dead_zone = [0.0, 0.3][random(2)];
        scene.push(InputAction {
            dead_zone,
            ..InputAction::new(&format!("a{i}"), &lists[0].join(","), &lists[1].join(","))
        });
        model.actions.push((format!("a{i}"), bindings, dead_zone));
    }
    let (_, mut input) = input_with(&scene);
    assert_eq!(input.problem(), None);
    let mut presses = 0;
    for event in 0..10_000 {
        match random(100) {
            0 => {
                input.set_focused(false);
                input.set_focused(true);
                model.values.clear();
                model.update();
                model.states.iter_mut().for_each(|s| s.pressed = false);
            }
            1 | 2 => {
                let pad = random(2);
                input.disconnect_pad(pad);
                for &c in controls
                    .iter()
                    .filter(|c| matches!(c, Control::Pad(p, _) if *p as usize == pad))
                {
                    model.values.remove(&c.name());
                }
                model.update();
            }
            3..=20 => {
                input.end_step();
                for state in &mut model.states {
                    (state.pressed, state.released) = (false, false);
                }
            }
            _ => {
                let control = controls[random(controls.len())];
                let down = random(2) == 0;
                match control {
                    Control::Key(key) => input.on_key(key, down),
                    Control::Mouse(button) => input.on_button(button, down),
                    Control::Pad(pad, c) => {
                        let value = [0.0, 0.5, -0.75, 1.0][random(4)];
                        input.on_pad(pad as usize, c, value);
                        model.set(control, value);
                    }
                }
                if !matches!(control, Control::Pad(..)) {
                    model.set(control, down as u8 as f32);
                }
            }
        }
        for ((name, ..), want) in model.actions.iter().zip(&model.states) {
            let got = input.action(name);
            assert!(
                (got.value - want.value).abs() < 1e-5,
                "{event} {name}: {got:?} {want:?}"
            );
            assert_eq!(edges(got), edges(*want), "{event} {name}");
            presses += got.pressed as u32;
        }
    }
    assert!(presses > 1000);
}
