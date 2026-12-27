//! Clicks, controls and focus.
use v2_ecs::{Active, Entity, Parent, World};
use v2_ui::game::*;

const VIEW: [f32; 2] = [100.0, 100.0];

fn button(world: &mut World, name: &str, [x, y, w, h]: [f32; 4]) -> Entity {
    let entity = world.spawn();
    let [x, y, w, h] = [x, y, w, h].map(|v| v / 100.0);
    world.insert(entity, UiElement::new(x, y, w, h).acting(name));
    entity
}

fn control(world: &mut World, control: UiControl, area: [f32; 4]) -> Entity {
    let entity = button(world, "control", area);
    world.insert(entity, control);
    entity
}

fn at(x: f32, y: f32) -> UiKeys {
    UiKeys {
        pointer: Some([x, y]),
        ..UiKeys::default()
    }
}

fn press(x: f32, y: f32) -> UiKeys {
    UiKeys {
        press: true,
        down: true,
        ..at(x, y)
    }
}

fn release(x: f32, y: f32) -> UiKeys {
    UiKeys {
        release: true,
        ..at(x, y)
    }
}

const TAB: UiKeys = UiKeys { walk: 1, ..NOTHING };
const DOWN: UiKeys = UiKeys {
    activate: true,
    ..NOTHING
};
const UP: UiKeys = UiKeys {
    activate_release: true,
    ..NOTHING
};
const NOTHING: UiKeys = UiKeys {
    pointer: None,
    press: false,
    release: false,
    down: false,
    arrows: [0, 0],
    walk: 0,
    activate: false,
    activate_release: false,
    toggle: false,
    cancel: false,
};

fn arrow(x: i8, y: i8) -> UiKeys {
    UiKeys {
        arrows: [x, y],
        ..NOTHING
    }
}

struct Game {
    world: World,
    player: UiPlayer,
}

impl Game {
    fn new() -> Self {
        Self {
            world: World::new(),
            player: UiPlayer::default(),
        }
    }

    fn step(&mut self, keys: UiKeys) -> UiTaken {
        self.player.step(&mut self.world, VIEW, &keys)
    }

    /// The names of what was clicked in this step.
    fn clicked(&self) -> Vec<&str> {
        let all = self.world.iter::<UiState>().filter(|(_, s)| s.clicked);
        let name = |e: Entity| self.world.get::<UiElement>(e).unwrap().action.as_str();
        all.map(|(e, _)| name(e)).collect()
    }

    fn value(&self, entity: Entity) -> f32 {
        self.world.get::<UiControl>(entity).unwrap().value
    }

    fn checked(&self, entity: Entity) -> bool {
        self.world.get::<UiControl>(entity).unwrap().checked
    }

    fn state(&self, entity: Entity) -> UiState {
        self.world
            .get::<UiState>(entity)
            .copied()
            .unwrap_or_default()
    }

    fn click(&mut self, x: f32, y: f32) {
        self.step(press(x, y));
        self.step(release(x, y));
    }
}

#[test]
fn disabled_element_still_blocks() {
    let mut game = Game::new();
    button(&mut game.world, "below", [0.0, 0.0, 100.0, 100.0]);
    let above = button(&mut game.world, "above", [0.0, 0.0, 50.0, 50.0]);
    game.world.get_mut::<UiElement>(above).unwrap().enabled = false;
    assert!(game.step(press(10.0, 10.0)).press);
    game.step(release(10.0, 10.0));
    assert_eq!(game.clicked(), [""; 0]);
    game.click(60.0, 60.0);
    assert_eq!(game.clicked(), ["below"]);
    // An invisible frame does not block, and neither does a place without any element.
    let mut game = Game::new();
    let frame = button(&mut game.world, "", [0.0, 0.0, 50.0, 100.0]);
    assert!(game.step(press(10.0, 10.0)).press);
    let color = &mut game.world.get_mut::<UiElement>(frame).unwrap().color;
    color.a = 0.0;
    game.step(release(10.0, 10.0));
    assert!(!game.step(press(10.0, 10.0)).press);
    assert!(!game.step(press(60.0, 10.0)).press);
}

#[test]
fn click_needs_release_on_the_same_element() {
    let mut game = Game::new();
    let a = button(&mut game.world, "a", [0.0, 0.0, 40.0, 40.0]);
    button(&mut game.world, "b", [50.0, 0.0, 40.0, 40.0]);
    game.step(press(10.0, 10.0));
    assert!(game.state(a).held && game.state(a).hovered);
    game.step(at(60.0, 10.0));
    assert!(!game.state(a).held && !game.state(a).hovered);
    game.step(release(60.0, 10.0));
    assert_eq!(game.clicked(), [""; 0]);
    // Away and back still counts.
    game.step(press(10.0, 10.0));
    game.step(at(60.0, 10.0));
    game.step(release(11.0, 11.0));
    assert_eq!(game.clicked(), ["a"]);
    // The window goes to the back, or the element is no longer the same.
    game.step(press(10.0, 10.0));
    let cancel = UiKeys {
        cancel: true,
        release: true,
        ..NOTHING
    };
    game.step(cancel);
    game.step(release(10.0, 10.0));
    assert_eq!(game.clicked(), [""; 0]);
    game.step(press(10.0, 10.0));
    game.world.get_mut::<UiElement>(a).unwrap().enabled = false;
    game.step(at(10.0, 10.0));
    game.world.get_mut::<UiElement>(a).unwrap().enabled = true;
    game.step(release(10.0, 10.0));
    assert_eq!(game.clicked(), [""; 0]);
    // Something came between the pointer and the button.
    game.step(press(10.0, 10.0));
    let top = button(&mut game.world, "top", [0.0, 0.0, 40.0, 40.0]);
    game.step(release(10.0, 10.0));
    assert_eq!(game.clicked(), [""; 0]);
    game.world.insert(top, Active { on: false });
    game.world.sync_active();
    game.click(10.0, 10.0);
    assert_eq!(game.clicked(), ["a"]);
    assert_eq!(ui_clicked(&game.world, "a"), Some(a));
    assert_eq!(ui_clicked(&game.world, "b"), None);
}

#[test]
fn a_quick_click_is_one_click() {
    let mut game = Game::new();
    let a = button(&mut game.world, "a", [0.0, 0.0, 40.0, 40.0]);
    let both = UiKeys {
        press: true,
        release: true,
        ..at(10.0, 10.0)
    };
    game.step(both);
    assert_eq!(game.clicked(), ["a"]);
    game.step(at(10.0, 10.0));
    assert_eq!(game.clicked(), [""; 0]);
    // Let go and pressed again within a step.
    game.step(press(10.0, 10.0));
    game.step(UiKeys { down: true, ..both });
    assert_eq!(game.clicked(), ["a"]);
    assert!(game.state(a).held);
}

#[test]
fn slider_steps_from_min() {
    let mut game = Game::new();
    let slider = UiControl::slider(1.0, 1.0, 2.0, 0.3);
    let slider = control(&mut game.world, slider, [0.0, 0.0, 100.0, 10.0]);
    game.step(press(50.0, 5.0));
    assert!((game.value(slider) - 1.6).abs() < 1e-6);
    assert!(game.state(slider).changed && ui_changed(&game.world, "control").is_some());
    game.step(at(52.0, 5.0));
    assert!(!game.state(slider).changed);
    // The pointer may leave it. The end is not a step, so the last one before it is.
    game.step(at(100.0, 90.0));
    assert!((game.value(slider) - 1.9).abs() < 1e-6);
    game.step(release(100.0, 90.0));
    game.step(at(0.0, 5.0));
    assert!(game.value(slider) > 1.8);

    // Only what can be seen of a slider counts.
    let free = UiControl::slider(0.0, 0.0, 10.0, 0.0);
    for (direction, share) in [
        (Direction::Right, 0.25),
        (Direction::Left, 0.75),
        (Direction::Down, 0.1),
        (Direction::Up, 0.9),
    ] {
        let mut game = Game::new();
        let free = UiControl { direction, ..free };
        let slider = control(&mut game.world, free, [20.0, 0.0, 160.0, 100.0]);
        game.step(press(40.0, 10.0));
        assert!(
            (game.value(slider) - share * 10.0).abs() < 1e-4,
            "{direction:?}"
        );
        // A twentieth per key, and other arrows move on.
        game.step(TAB);
        let before = game.value(slider);
        let ahead = match direction {
            Direction::Right => arrow(1, 0),
            Direction::Left => arrow(-1, 0),
            Direction::Down => arrow(0, 1),
            Direction::Up => arrow(0, -1),
        };
        assert!(game.step(ahead).arrows);
        assert!(
            (game.value(slider) - before - 0.5).abs() < 1e-4,
            "{direction:?}"
        );
    }
}

#[test]
fn radio_group_is_exclusive() {
    let mut game = Game::new();
    let mut radio = |group: i32, y: f32| {
        let new = UiControl {
            group,
            ..UiControl::new(ControlKind::Radio)
        };
        control(&mut game.world, new, [0.0, y, 100.0, 10.0])
    };
    let [a, b, other] = [radio(1, 0.0), radio(1, 10.0), radio(2, 20.0)];
    for y in [25.0, 5.0, 15.0, 15.0] {
        game.click(5.0, y);
    }
    let all = [a, b, other];
    assert_eq!(all.map(|e| game.checked(e)), [false, true, true]);
    assert_eq!(all.map(|e| game.value(e)), [0.0, 1.0, 1.0]);
    // What is switched off takes no part.
    game.world.insert(b, Active { on: false });
    game.world.sync_active();
    game.click(5.0, 5.0);
    assert_eq!(all.map(|e| game.checked(e)), [true, true, true]);
}

#[test]
fn checkbox_lists_and_tabs() {
    let mut game = Game::new();
    let whole = |y: f32| [0.0, y, 90.0, 10.0];
    let check = control(&mut game.world, UiControl::default(), whole(0.0));
    let tabs = UiControl::choice(ControlKind::TabBar, 3);
    let tabs = control(&mut game.world, tabs, whole(10.0));
    let mut list = |y: f32| {
        let new = UiControl::choice(ControlKind::Dropdown, 3);
        let list = control(&mut game.world, new, whole(y));
        let option = button(&mut game.world, "", [0.0, 100.0, 100.0, 100.0]);
        let above = Parent { entity: list };
        game.world.insert(option, above);
        let option_two = UiOption {
            index: 2,
            page: false,
        };
        game.world.insert(option, option_two);
        list
    };
    let (first, second) = (list(20.0), list(50.0));
    game.click(5.0, 5.0);
    assert!(game.checked(check) && game.value(check) == 1.0);
    game.click(5.0, 5.0);
    assert!(!game.checked(check) && game.value(check) == 0.0);
    game.click(50.0, 15.0);
    assert_eq!(game.value(tabs), 1.0);
    // Opening a list closes the other one and is no change of its value.
    let is_open = |game: &Game, e: Entity| game.world.get::<UiControl>(e).unwrap().open;
    game.click(5.0, 25.0);
    assert!(is_open(&game, first) && !game.state(first).changed);
    game.click(5.0, 55.0);
    assert!(!is_open(&game, first) && is_open(&game, second));
    game.click(5.0, 65.0);
    assert!(!is_open(&game, second) && game.state(second).changed);
    assert_eq!((game.value(first), game.value(second)), (0.0, 2.0));
    // A key goes to the next option and from the last one to the first.
    for (n, wanted) in [(1, 2.0), (1, 0.0), (2, 2.0)] {
        while game.player.focus != Some(tabs) || !game.player.nav {
            game.step(TAB);
        }
        for _ in 0..n {
            game.step(DOWN);
            game.step(UP);
        }
        assert_eq!(game.value(tabs), wanted);
    }
}

#[test]
fn arrows_pick_the_nearest() {
    let mut game = Game::new();
    let mut add = |x: f32, y: f32| button(&mut game.world, "x", [x, y, 10.0, 10.0]);
    let [a, right, below, far] = [
        add(0.0, 0.0),
        add(30.0, 4.0),
        add(0.0, 30.0),
        add(20.0, 60.0),
    ];
    // Until the keys are for the interface, the game has them.
    assert_eq!(game.step(arrow(1, 0)), UiTaken::default());
    assert_eq!(game.step(DOWN), UiTaken::default());
    let toggle = UiKeys {
        toggle: true,
        ..NOTHING
    };
    game.step(toggle);
    assert_eq!(game.player.focus, Some(a));
    let mut go = |x: i8, y: i8, wanted: Entity| {
        assert!(game.step(arrow(x, y)).arrows);
        assert_eq!(game.player.focus, Some(wanted), "{x} {y}");
        assert!(game.state(wanted).focused);
    };
    go(1, 0, right);
    // Nothing is further to the right.
    go(1, 0, right);
    // 26 down and 30 aside, which counts half, against 56 down and 10 aside.
    go(0, 1, below);
    go(0, 1, far);
    go(0, -1, below);
    go(0, -1, a);
    game.step(toggle);
    assert_eq!(game.step(arrow(1, 0)), UiTaken::default());
    assert!(!game.state(a).focused);
}

#[test]
fn tab_walks_and_a_press_ends_it() {
    let mut game = Game::new();
    assert_eq!(
        game.step(TAB),
        UiTaken::default(),
        "there is nothing to walk to"
    );
    let mut add = |x: f32| button(&mut game.world, "x", [x, 0.0, 10.0, 10.0]);
    let [a, b, c] = [add(50.0), add(0.0), add(20.0)];
    game.world.get_mut::<UiElement>(a).unwrap().layer = 1;
    game.world.get_mut::<UiElement>(c).unwrap().enabled = false;
    let d = button(&mut game.world, "d", [70.0, 0.0, 10.0, 10.0]);
    let back = UiKeys {
        walk: -1,
        ..NOTHING
    };
    for (keys, wanted) in [(TAB, b), (TAB, d), (TAB, a), (TAB, b), (back, a), (back, d)] {
        assert!(game.step(keys).walk);
        assert_eq!(game.player.focus, Some(wanted));
    }
    game.step(press(90.0, 90.0));
    assert!(!game.player.nav && game.player.focus.is_none());
    assert!(!game.step(arrow(1, 0)).arrows);
    // Whatever is focused and goes away loses the focus.
    game.step(TAB);
    game.world.despawn(b);
    game.step(NOTHING);
    assert_eq!(game.player.focus, None);
}

#[test]
fn enter_acts_on_release() {
    let mut game = Game::new();
    let a = button(&mut game.world, "a", [0.0, 0.0, 10.0, 10.0]);
    button(&mut game.world, "b", [50.0, 0.0, 10.0, 10.0]);
    game.step(TAB);
    assert!(game.step(DOWN).activate);
    assert!(game.state(a).held);
    assert_eq!(game.clicked(), [""; 0]);
    game.step(UP);
    assert_eq!(game.clicked(), ["a"]);
    assert!(!game.state(a).held);
    // Moving on while it is held activates neither of the two.
    game.step(DOWN);
    game.step(TAB);
    game.step(UP);
    assert_eq!(game.clicked(), [""; 0]);
}

/// Nobody checks what the code of a game writes into a control.
#[test]
fn odd_numbers_do_no_harm() {
    let odd = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX, -1.0];
    for (min, max) in odd.into_iter().flat_map(|a| odd.map(|b| (a, b))) {
        for step in odd {
            for value in odd {
                let mut game = Game::new();
                let all = [
                    ControlKind::Slider,
                    ControlKind::Progress,
                    ControlKind::Dropdown,
                ];
                for (i, kind) in all.into_iter().enumerate() {
                    let me = UiControl {
                        value,
                        min,
                        max,
                        step,
                        ..UiControl::new(kind)
                    };
                    control(&mut game.world, me, [0.0, i as f32 * 20.0, 50.0, 20.0]);
                }
                for y in [10.0, 30.0, 50.0] {
                    game.click(20.0, y);
                }
                game.step(TAB);
                game.step(arrow(1, 0));
                UiPainter::default().draw(
                    &game.world,
                    &lay_out(&game.world, VIEW),
                    &Default::default(),
                    &Default::default(),
                );
            }
        }
    }
}
