//! What meets what: `Layers` for bodies, characters, zones and rays.
mod common;

use common::*;
use v2_ecs::{Entity, Parent, Reflect};
use v2_math::{Ray, Vec3};
use v2_physics::{CharacterController, Layers, Mover, PickHit, RigidBody, Trigger, pick_on_layers};

/// Is in the second layer and meets the first and the third one.
const GHOST: Layers = Layers {
    membership: 2,
    mask: 5,
};
/// Meets everything but the second layer.
const SOLID: Layers = Layers {
    membership: 1,
    mask: !2,
};

#[test]
fn both_masks_have_to_agree() {
    let layers = |membership, mask| Layers { membership, mask };
    assert!(Layers::default().interacts(Layers::default()));
    assert!(layers(2, 4).interacts(layers(4, 2)));
    assert!(layers(6, 1).interacts(layers(1, 4)));
    assert!(!layers(2, 4).interacts(layers(4, 1)));
    assert!(!layers(4, 1).interacts(layers(2, 4)));
    assert!(!layers(1, 0).interacts(Layers::default()));
}

#[test]
fn a_body_falls_through_what_it_does_not_meet() {
    for (ghost, on_top) in [(None, true), (Some(GHOST), false)] {
        for fast in [false, true] {
            let mut sim = Sim::with_floor(4);
            let table = sim.wall(v(0.0, 3.0, 0.0), Vec3::new(1.0, 0.05, 1.0));
            sim.world.insert(table, SOLID);
            let velocity = Vec3::Y * if fast { -90.0 } else { 0.0 };
            let body = RigidBody {
                velocity,
                ..RigidBody::default()
            };
            let cube = sim.cube(v(0.0, 6.0, 0.0), HALF, body);
            if let Some(layers) = ghost {
                sim.world.insert(cube, layers);
            }
            sim.run(180);
            let y = sim.at(cube).position.y;
            let wanted = if on_top { 3.55 } else { 1.5 };
            assert!((y - wanted).abs() < 0.02, "{on_top} {fast}: {y}");
        }
    }
}

#[test]
fn nothing_holds_up_a_fast_body_of_another_layer() {
    let fall = |table: bool| {
        let mut sim = Sim::default();
        if table {
            let table = sim.wall(v(0.0, 3.0, 0.0), Vec3::new(1.0, 0.05, 1.0));
            sim.world.insert(table, SOLID);
        }
        // Only what was just hit looks at more than what was near when the step began.
        let still = sim.cube(v(0.0, 4.0, 0.0), HALF * 0.2, RigidBody::default());
        let hammer = RigidBody {
            mass: 100.0,
            velocity: Vec3::Y * -200.0,
            ..RigidBody::default()
        };
        let hammer = sim.cube(v(0.0, 6.0, 0.0), HALF * 0.4, hammer);
        for e in [still, hammer] {
            let (membership, mask) = (2, 2);
            sim.world.insert(e, Layers { membership, mask });
        }
        sim.run(4);
        assert!(sim.at(still).position.y < 2.0);
        sim.at(still).position
    };
    assert_eq!(fall(true), fall(false));
}

#[test]
fn bodies_and_characters_pass_through_each_other() {
    for ghost in [false, true] {
        let mut sim = Sim::with_floor(8);
        let crates = [-1.5, 1.5].map(|x| sim.cube(v(x, 1.5, 0.0), HALF, RigidBody::default()));
        let speed = Vec3::X * 4.0;
        sim.world.get_mut::<RigidBody>(crates[0]).unwrap().velocity = speed;
        sim.world.get_mut::<RigidBody>(crates[0]).unwrap().friction = 0.0;
        let e = sim.player(v(1.5, 1.85, 3.0));
        if ghost {
            sim.world.insert(crates[0], GHOST);
            sim.world.insert(crates[1], SOLID);
            sim.world.insert(e, GHOST);
        }
        let before = sim.at(crates[1]).position;
        (0..60).for_each(|_| sim.walk(e, (0.0, -6.0)));
        let moved = (sim.at(crates[1]).position - before).length();
        assert!((moved < 1e-3) == ghost && (moved > 1.0) != ghost, "{moved}");
        assert!(sim.at(e).position.z < -2.0);
        assert_eq!(sim.at(crates[0]).position.x > 2.0, ghost);
    }
}

#[test]
fn a_character_walks_through_a_wall_of_another_layer() {
    for kind in 0..4 {
        for ghost in [false, true] {
            let mut sim = Sim::with_floor(6);
            let half = Vec3::new(0.2, 1.0, 1.0);
            let wall = match kind {
                2 => mesh(&mut sim, v(1.5, 2.0, 0.0), closed(half)),
                _ => sim.wall(v(1.5, 2.0, 0.0), half),
            };
            if kind == 1 {
                sim.turned(wall, v2_math::Quat::from_rotation_y(0.1));
            }
            // Nor does it push then.
            if kind == 3 {
                let velocity = Vec3::X * -0.5;
                sim.world.insert(
                    wall,
                    Mover {
                        velocity,
                        turn: 0.0,
                    },
                );
            }
            sim.world.insert(wall, SOLID);
            let e = sim.player(v(0.0, 1.85, 0.0));
            if ghost {
                sim.world.insert(e, GHOST);
            }
            (0..60).for_each(|_| sim.walk(e, (3.0, 0.0)));
            let x = sim.at(e).position.x;
            assert_eq!((x - 3.0).abs() < 1e-3, ghost, "{kind}: {x}");
        }
    }
}

#[test]
fn a_mover_goes_through_what_it_does_not_meet() {
    for ghost in [false, true] {
        let mut sim = Sim::default();
        let deck = sim.wall(v(0.0, 0.0, 0.0), HALF);
        let wall = sim.wall(v(2.0, 0.0, 0.0), HALF);
        sim.world.insert(wall, SOLID);
        if ghost {
            sim.world.insert(deck, GHOST);
        }
        sim.run(1);
        let velocity = Vec3::X;
        sim.world.insert(
            deck,
            Mover {
                velocity,
                turn: 0.0,
            },
        );
        sim.run(180);
        let x = sim.at(deck).position.x;
        assert!((x - if ghost { 3.0 } else { 1.0 }).abs() < 2e-3, "{x}");
    }
}

#[test]
fn parts_are_in_the_layers_of_their_body() {
    let mut sim = Sim::with_floor(4);
    let table = sim.wall(v(0.0, 3.0, 0.0), Vec3::new(3.0, 0.1, 3.0));
    sim.world.insert(table, SOLID);
    let body = sim.cube(v(0.0, 5.0, 0.0), HALF, RigidBody::default());
    let part = sim.collider(v(1.0, 5.0, 0.0), HALF, false, None);
    sim.world.insert(part, Parent { entity: body });
    // Its own ones do not count.
    sim.world.insert(part, SOLID);
    sim.world.insert(body, GHOST);
    sim.run(120);
    let y = sim.at(body).position.y;
    assert!((y - 1.5).abs() < 0.02, "{y}");
}

#[test]
fn a_zone_reports_only_its_layers() {
    let mut sim = Sim::with_floor(4);
    let zone = sim.wall(v(0.0, 2.0, 0.0), Vec3::splat(2.0));
    sim.world.insert(zone, Trigger::default());
    sim.world.insert(zone, SOLID);
    let seen = sim.cube(v(-1.0, 1.5, 0.0), HALF * 0.8, RigidBody::default());
    let ghost = sim.cube(v(1.0, 1.5, 0.0), HALF * 0.8, RigidBody::default());
    let e = sim.player(v(0.0, 1.85, 1.0));
    sim.world.insert(ghost, GHOST);
    sim.world.insert(e, GHOST);
    sim.run(3);
    let inside = |sim: &Sim| sim.world.get::<Trigger>(zone).unwrap().inside.clone();
    assert_eq!(inside(&sim), [seen]);
    sim.world.remove::<Layers>(e);
    sim.run(2);
    assert_eq!(inside(&sim), [seen, e]);
}

#[test]
fn a_ray_can_ask_for_layers() {
    let mut sim = Sim::with_floor(4);
    let near = sim.wall(v(0.0, 6.0, 0.0), HALF);
    let body = sim.cube(v(0.0, 4.0, 0.0), HALF, RigidBody::default());
    let part = sim.collider(v(0.0, 3.0, 0.0), HALF, false, None);
    sim.world.insert(part, Parent { entity: body });
    sim.world.insert(body, GHOST);
    let pick = |layers: Option<Layers>| -> Option<Entity> {
        let ray = Ray::new(v(0.0, 9.0, 0.0), -Vec3::Y);
        let hit = match layers {
            Some(layers) => pick_on_layers(&sim.world, &sim.voxels, ray, 20.0, layers),
            None => v2_physics::pick_entity_or_voxel(&sim.world, &sim.voxels, ray, 20.0),
        };
        match hit.unwrap() {
            PickHit::Entity { entity, .. } => Some(entity),
            PickHit::Voxel(_) => None,
        }
    };
    let only = |mask| {
        let membership = 1;
        Some(Layers { membership, mask })
    };
    assert_eq!(pick(None), Some(near));
    assert_eq!(pick(only(1)), Some(near));
    assert_eq!(pick(only(2)), Some(body));
    let ray = Ray::new(v(-3.0, 3.0, 0.0), Vec3::X);
    let hit = pick_on_layers(&sim.world, &sim.voxels, ray, 20.0, only(2).unwrap());
    assert!(matches!(hit, Some(PickHit::Entity { entity, .. }) if entity == part));
    assert_eq!(
        pick_on_layers(&sim.world, &sim.voxels, ray, 20.0, only(1).unwrap()),
        None
    );
    // Blocks are met always.
    assert_eq!(pick(only(4)), None);
}

#[test]
fn a_change_of_layers_wakes() {
    for of_ground in [false, true] {
        let mut sim = Sim::with_floor(4);
        let table = sim.wall(v(0.0, 3.0, 0.0), HALF);
        let cube = sim.cube(v(0.0, 4.0, 0.0), HALF, RigidBody::default());
        sim.run(120);
        assert!(sim.rb(cube).sleeping);
        sim.world.insert(table, SOLID);
        sim.run(60);
        let changed = if of_ground { table } else { cube };
        sim.world
            .insert(changed, if of_ground { GHOST } else { SOLID });
        if of_ground {
            let mask = 1;
            sim.world.insert(
                cube,
                Layers {
                    membership: 1,
                    mask,
                },
            );
        } else {
            sim.world.insert(cube, GHOST);
        }
        sim.run(120);
        let y = sim.at(cube).position.y;
        assert!(y < 2.0, "{of_ground}: {y}");
    }
    // The ground alone changes.
    let mut sim = Sim::with_floor(4);
    let table = sim.wall(v(0.0, 3.0, 0.0), HALF);
    let cube = sim.cube(v(0.0, 4.0, 0.0), HALF, RigidBody::default());
    sim.run(120);
    assert!(sim.rb(cube).sleeping);
    let mask = 0;
    sim.world.insert(
        table,
        Layers {
            membership: 1,
            mask,
        },
    );
    sim.run(120);
    assert!(sim.at(cube).position.y < 2.0);
}

#[test]
fn what_sleeps_on_a_character_notices_its_layers() {
    let mut sim = Sim::with_floor(4);
    let e = sim.player(v(0.0, 1.85, 0.0));
    let load = sim.cube(v(0.0, 2.95, 0.0), HALF * 0.5, RigidBody::default());
    sim.run(120);
    assert!(sim.rb(load).sleeping);
    sim.world.insert(
        e,
        Layers {
            membership: 1,
            mask: 0,
        },
    );
    sim.run(60);
    assert!(sim.at(load).position.y < 2.0);
}

#[test]
fn a_character_that_leaves_a_layer_gets_in_the_way_again() {
    let mut sim = Sim::with_floor(4);
    let wall = sim.wall(v(0.0, 2.0, 0.0), Vec3::new(0.5, 1.0, 1.0));
    sim.world.insert(wall, SOLID);
    let e = sim.player(v(0.3, 1.85, 0.0));
    sim.world.insert(e, GHOST);
    sim.run(5);
    assert_eq!(sim.at(e).position.x, 0.3f32 as f64);
    assert!(!sim.world.get::<CharacterController>(e).unwrap().squeezed);
    sim.world.remove::<Layers>(e);
    sim.run(1);
    let x = sim.at(e).position.x;
    assert!((x - 0.82).abs() < 2e-3, "{x}");
}

#[test]
fn layers_are_whole_numbers_of_32_bits() {
    let mut layers = Layers::default();
    let set = |layers: &mut Layers, mask: u64| {
        let value = v2_ecs::DynamicValue::U64(mask);
        layers.set_field("mask", &value)
    };
    assert!(set(&mut layers, u32::MAX as u64 + 2).is_err());
    assert_eq!(layers, Layers::default());
    set(&mut layers, 6).unwrap();
    assert_eq!(layers.mask, 6);
}
