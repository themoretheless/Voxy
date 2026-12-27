//! Places and sizes of elements.
use v2_ecs::{Active, Entity, Parent, TypeRegistry, World};
use v2_ui::game::*;

const VIEW: [f32; 2] = [100.0, 100.0];

fn add(world: &mut World, parent: Option<Entity>, [x, y, w, h]: [f32; 4]) -> Entity {
    let entity = world.spawn();
    world.insert(entity, UiElement::new(x, y, w, h));
    if let Some(entity_above) = parent {
        let entity_above = Parent {
            entity: entity_above,
        };
        world.insert(entity, entity_above);
    }
    entity
}

/// A group of the whole view with children of these sizes.
fn group(layout: UiLayout, sizes: &[[f32; 2]]) -> (World, Entity, Vec<Entity>) {
    let mut world = World::new();
    let group = add(&mut world, None, [0.0, 0.0, 1.0, 1.0]);
    world.insert(group, layout);
    let children = sizes.iter();
    let children = children.map(|s| add(&mut world, Some(group), [0.9, 0.9, s[0], s[1]]));
    let children = children.collect();
    (world, group, children)
}

/// Places of elements in whole pixels, to a tenth.
fn places(world: &World, entities: &[Entity]) -> Vec<[f32; 4]> {
    let frame = lay_out(world, VIEW);
    let rect = |e: &Entity| frame.get(*e).map_or([-1.0; 4], |p| p.rect);
    let round = |v: f32| (v * 10.0).round() / 10.0;
    entities.iter().map(|e| rect(e).map(round)).collect()
}

fn order(frame: &UiFrame) -> Vec<Entity> {
    frame.elements.iter().map(|e| e.entity).collect()
}

#[test]
fn nested_rect_matches_v1() {
    let mut world = World::new();
    let top = add(&mut world, None, [0.1, 0.2, 0.5, 0.5]);
    // An object that is no element makes no difference, wherever it is.
    let between = world.spawn();
    let above = Parent { entity: top };
    world.insert(between, above);
    let below = add(&mut world, Some(between), [0.75, 0.0, 0.5, 1.0]);
    let frame = lay_out(&world, [1000.0, 800.0]);
    let placed = frame.get(below).unwrap();
    assert_eq!(placed.rect, [475.0, 160.0, 250.0, 400.0]);
    assert_eq!(placed.clip, [475.0, 160.0, 125.0, 400.0]);
    assert_eq!(order(&frame), [top, below]);
    // Outside of what is above it, an element is not there at all.
    world.get_mut::<UiElement>(below).unwrap().x = 1.0;
    assert_eq!(order(&lay_out(&world, [1000.0, 800.0])), [top]);
}

#[test]
fn layers_and_objects_give_the_order() {
    let mut world = World::new();
    let whole = [0.0, 0.0, 1.0, 1.0];
    let a = add(&mut world, None, whole);
    let b = add(&mut world, None, whole);
    let below_a = add(&mut world, Some(a), whole);
    let c = add(&mut world, Some(b), whole);
    assert_eq!(order(&lay_out(&world, VIEW)), [a, below_a, b, c]);
    world.get_mut::<UiElement>(a).unwrap().layer = 1;
    assert_eq!(order(&lay_out(&world, VIEW)), [b, c, a, below_a]);
    // What hangs on it goes with it, and may still be behind it.
    world.get_mut::<UiElement>(below_a).unwrap().layer = -1;
    assert_eq!(order(&lay_out(&world, VIEW)), [below_a, b, c, a]);
    world.get_mut::<UiElement>(below_a).unwrap().layer = i32::MAX;
    assert_eq!(order(&lay_out(&world, VIEW)), [b, c, a, below_a]);
}

#[test]
fn grow_shares_free_space() {
    let row = UiLayout {
        spacing: 0.1,
        padding: 0.05,
        ..UiLayout::default()
    };
    let (mut world, _, c) = group(row, &[[0.2, 0.2], [0.1, 0.3], [0.1, 0.1]]);
    for (i, grow) in [(0, 1.0), (1, 3.0)] {
        let item = UiLayoutItem { grow, shrink: 1.0 };
        world.insert(c[i], item);
    }
    // 100 without the edges, the gaps and the sizes are 30, of which one gets 7.5.
    let wanted = [
        [5.0, 5.0, 27.5, 20.0],
        [42.5, 5.0, 32.5, 30.0],
        [85.0, 5.0, 10.0, 10.0],
    ];
    assert_eq!(places(&world, &c), wanted);
}

#[test]
fn shrink_is_weighted_by_size() {
    let (mut world, _, c) = group(UiLayout::default(), &[[0.8, 0.1], [0.4, 0.1], [0.3, 0.1]]);
    let shrink = |shrink| UiLayoutItem { grow: 0.0, shrink };
    world.insert(c[2], shrink(0.0));
    // 50 too many: two thirds from the one that is twice as large.
    let sizes = |world: &World| places(world, &c).iter().map(|p| p[2]).collect::<Vec<_>>();
    assert_eq!(sizes(&world), [46.7, 23.3, 30.0]);
    world.insert(c[1], shrink(100.0));
    assert_eq!(sizes(&world)[1], 1.0, "never less than a hundredth");
    world.insert(c[0], shrink(0.0));
    world.insert(c[1], shrink(0.0));
    // The last one is pushed out of the view.
    assert_eq!(sizes(&world), [80.0, 40.0, -1.0]);
}

#[test]
fn justify_and_align() {
    for (justify, wanted) in [
        (Justify::Start, [10.0, 40.0]),
        (Justify::Center, [20.0, 50.0]),
        (Justify::End, [30.0, 60.0]),
        (Justify::SpaceBetween, [10.0, 60.0]),
        (Justify::SpaceAround, [15.0, 55.0]),
    ] {
        let row = UiLayout {
            justify,
            spacing: 0.1,
            padding: 0.1,
            ..UiLayout::default()
        };
        // The second one is wider, so that nothing works by symmetry.
        let (world, _, c) = group(row, &[[0.2, 0.2], [0.3, 0.2]]);
        let lefts: Vec<f32> = places(&world, &c).iter().map(|p| p[0]).collect();
        assert_eq!(lefts, wanted, "{justify:?}");
    }
    for (align, y, h) in [
        (CrossAlign::Start, 10.0, 20.0),
        (CrossAlign::Center, 40.0, 20.0),
        (CrossAlign::End, 70.0, 20.0),
        (CrossAlign::Stretch, 10.0, 80.0),
    ] {
        let row = UiLayout {
            align,
            padding: 0.1,
            ..UiLayout::default()
        };
        let (world, _, c) = group(row, &[[0.2, 0.2]]);
        assert_eq!(places(&world, &c), [[10.0, y, 20.0, h]], "{align:?}");
        let column = UiLayout {
            direction: Axis::Vertical,
            ..row
        };
        let (world, _, c) = group(column, &[[0.2, 0.2]]);
        assert_eq!(places(&world, &c), [[y, 10.0, h, 20.0]], "{align:?}");
    }
}

#[test]
fn columns_and_wrap() {
    let grid = UiLayout {
        spacing: 0.1,
        columns: 2,
        ..UiLayout::default()
    };
    let (world, _, c) = group(grid, &[[0.2, 0.2], [0.2, 0.3], [0.2, 0.2], [0.2, 0.2]]);
    let corners = |world: &World, c: &[Entity]| {
        let all = places(world, c);
        all.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>()
    };
    let wanted = [[0.0, 0.0], [30.0, 0.0], [0.0, 40.0], [30.0, 40.0]];
    assert_eq!(corners(&world, &c), wanted);

    // Three of 25 with gaps of 2.5 are exactly the 80 between the edges.
    let wrap = UiLayout {
        spacing: 0.025,
        padding: 0.1,
        wrap: true,
        align: CrossAlign::End,
        ..UiLayout::default()
    };
    let sizes = [[0.25, 0.1], [0.25, 0.2], [0.25, 0.1], [0.25, 0.1]];
    let (mut world, _, c) = group(wrap, &sizes);
    let wanted = [[10.0, 20.0], [37.5, 10.0], [65.0, 20.0], [10.0, 32.5]];
    assert_eq!(corners(&world, &c), wanted);
    // The room that is left in a row belongs to this row.
    let item = UiLayoutItem {
        grow: 1.0,
        shrink: 1.0,
    };
    world.insert(c[3], item);
    assert_eq!(places(&world, &c)[3], [10.0, 32.5, 80.0, 10.0]);
    assert_eq!(places(&world, &c)[0][2], 25.0);
    // One that is too wide for any row shrinks in its own.
    world.get_mut::<UiElement>(c[3]).unwrap().w = 1.5;
    assert_eq!(places(&world, &c)[3][2], 80.0);
}

#[test]
fn auto_size_of_nested_groups() {
    let column = UiLayout {
        direction: Axis::Vertical,
        spacing: 0.1,
        padding: 0.05,
        auto_size: true,
        ..UiLayout::default()
    };
    // Numbers of v1 for a group of the whole view.
    let (mut world, top, c) = group(column, &[[0.3, 0.3], [0.3, 0.3]]);
    assert_eq!(places(&world, &[top]), [[0.0, 0.0, 40.0, 80.0]]);
    // What is in it keeps its size.
    assert_eq!(
        places(&world, &c),
        [[5.0, 5.0, 30.0, 30.0], [5.0, 45.0, 30.0, 30.0]]
    );
    // A group in it is measured first.
    let inner = UiLayout {
        auto_size: true,
        ..UiLayout::default()
    };
    world.insert(c[0], inner);
    let deep = [[0.5, 0.5], [1.0, 0.5]].map(|[w, h]| add(&mut world, Some(c[0]), [0.0, 0.0, w, h]));
    assert_eq!(places(&world, &[c[0]]), [[5.0, 5.0, 45.0, 15.0]]);
    assert_eq!(
        places(&world, &deep),
        [[5.0, 5.0, 15.0, 15.0], [20.0, 5.0, 30.0, 15.0]]
    );
    assert_eq!(places(&world, &[top]), [[0.0, 0.0, 55.0, 65.0]]);
    // Without anything in it a group stays as it is.
    let (world, top, _) = group(column, &[]);
    assert_eq!(places(&world, &[top]), [[0.0, 0.0, 100.0, 100.0]]);
    // Rows count as well.
    let rows = UiLayout {
        columns: 2,
        auto_size: true,
        ..UiLayout::default()
    };
    let (world, top, _) = group(rows, &[[0.2, 0.1], [0.3, 0.2], [0.1, 0.1]]);
    assert_eq!(places(&world, &[top]), [[0.0, 0.0, 50.0, 30.0]]);
}

#[test]
fn a_group_fills_all_of_itself() {
    let (mut world, top, c) = group(UiLayout::default(), &[[0.4, 1.0], [0.4, 1.0]]);
    world.get_mut::<UiElement>(top).unwrap().w = 0.5;
    assert_eq!(
        places(&world, &c),
        [[0.0, 0.0, 20.0, 100.0], [20.0, 0.0, 20.0, 100.0]]
    );
}

#[test]
fn hidden_parent_hides_children() {
    let (mut world, top, c) = group(UiLayout::default(), &[[0.4, 1.0], [0.4, 1.0]]);
    world.insert(c[0], Active { on: false });
    world.sync_active();
    // It takes no room either.
    assert_eq!(places(&world, &c), [[-1.0; 4], [0.0, 0.0, 40.0, 100.0]]);
    world.insert(top, Active { on: false });
    world.sync_active();
    assert!(lay_out(&world, VIEW).elements.is_empty());
}

#[test]
fn disabling_reaches_down() {
    let (mut world, top, c) = group(UiLayout::default(), &[[0.4, 1.0]]);
    assert!(lay_out(&world, VIEW).get(c[0]).unwrap().enabled);
    world.get_mut::<UiElement>(top).unwrap().enabled = false;
    assert!(!lay_out(&world, VIEW).get(c[0]).unwrap().enabled);
}

#[test]
fn parent_cycle_ends() {
    let mut world = World::new();
    let whole = [0.0, 0.0, 1.0, 1.0];
    let [a, b, c] = [(); 3].map(|()| add(&mut world, None, whole));
    let [x, y] = [(); 2].map(|()| world.spawn());
    for (child, entity) in [(a, b), (b, a), (x, y), (y, x), (c, x)] {
        let above = Parent { entity };
        world.insert(child, above);
    }
    assert_eq!(order(&lay_out(&world, VIEW)), [c]);
}

#[test]
fn lists_and_pages_show_what_is_chosen() {
    let mut world = World::new();
    let panel = add(&mut world, None, [0.0, 0.0, 0.5, 0.5]);
    let list = add(&mut world, Some(panel), [0.0, 0.0, 1.0, 0.2]);
    world.insert(list, UiControl::choice(ControlKind::Dropdown, 2));
    let option = add(&mut world, Some(list), [0.0, 1.0, 1.0, 1.0]);
    let sign = add(&mut world, Some(option), [0.0, 0.0, 0.1, 0.1]);
    world.insert(option, UiOption::default());
    let after = add(&mut world, Some(panel), [0.0, 0.2, 1.0, 0.8]);
    assert_eq!(order(&lay_out(&world, VIEW)), [panel, list, after]);
    world.get_mut::<UiControl>(list).unwrap().open = true;
    let frame = lay_out(&world, VIEW);
    // Open, it is in front of everything and the list does not cut it off.
    assert_eq!(order(&frame), [panel, list, after, option, sign]);
    assert_eq!(frame.get(option).unwrap().clip, [0.0, 10.0, 50.0, 10.0]);

    let mut world = World::new();
    let bar = add(&mut world, None, [0.0, 0.0, 1.0, 1.0]);
    world.insert(bar, UiControl::choice(ControlKind::TabBar, 3));
    let pages: Vec<Entity> = (0..3)
        .map(|index| {
            let page = add(&mut world, Some(bar), [0.0, 0.5, 1.0, 0.5]);
            world.insert(page, UiOption { index, page: true });
            page
        })
        .collect();
    for (chosen, page) in pages.iter().enumerate() {
        world.get_mut::<UiControl>(bar).unwrap().value = chosen as f32;
        assert_eq!(order(&lay_out(&world, VIEW)), [bar, *page]);
    }
}

#[test]
fn components_refuse_what_makes_no_sense() {
    let mut types = TypeRegistry::new();
    register_ui_types(&mut types);
    let mut world = World::new();
    let entity = world.spawn();
    let mut set = |id: &str, json: &str| {
        let json = v2_ecs::parse_json(json).unwrap();
        let value = v2_ecs::dynamic_from_json(&json);
        let done = world.insert_reflected(&types, entity, id, &value);
        done.map(|()| world.clone_control(entity))
            .map_err(|e| e.to_string())
    };
    let kind = |kind: &str, rest: &str| format!(r#"{{"kind":"{kind}",{rest}}}"#);
    let set_control = |json: String| set("ui.control", &json);
    let mut set_control = set_control;
    let slider = kind("Slider", r#""min":1,"max":3,"value":9"#);
    assert_eq!(set_control(slider).unwrap().value, 3.0);
    let list = kind("Dropdown", r#""max":900,"value":70.4"#);
    let list = set_control(list).unwrap();
    assert_eq!((list.max, list.value, list.options()), (63.0, 63.0, 64));
    assert!(set_control(kind("Slider", r#""min":3,"max":3"#)).is_err());
    assert!(set_control(kind("Slider", r#""step":-1"#)).is_err());
}

trait Peek {
    fn clone_control(&self, entity: Entity) -> UiControl;
}

impl Peek for World {
    fn clone_control(&self, entity: Entity) -> UiControl {
        self.get::<UiControl>(entity).copied().unwrap_or_default()
    }
}
