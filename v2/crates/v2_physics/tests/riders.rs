//! Characters on, beside and under statics that move, and what a `Mover` does.
mod common;

use common::*;
use std::f32::consts::{FRAC_PI_2, PI};
use v2_ecs::{Active, Entity, Parent, TransformComponent};
use v2_math::{DVec3, IVec3, Quat, Vec3};
use v2_physics::{
    CharacterController, MeshCollider, Mover, RigidBody, SphereCollider, Trigger, overlaps,
};
use v2_world::BlockId;

const TALL: f64 = 0.85;
const DECK: Vec3 = Vec3::new(1.5, 0.15, 1.5);

fn character(sim: &Sim, e: Entity) -> CharacterController {
    *sim.world.get::<CharacterController>(e).unwrap()
}

/// A box, the same with a hair of a turn, or a mesh with the same faces.
fn made_of(sim: &mut Sim, kind: usize, at: DVec3, half: Vec3) -> Entity {
    match kind {
        0 => sim.wall(at, half),
        1 => {
            let e = sim.wall(at, half);
            sim.turned(e, Quat::from_rotation_y(0.02))
        }
        _ => mesh(sim, at, closed(half)),
    }
}

/// Part of the full speed with which something starts that would else seem to jump.
fn start(step: i32) -> f32 {
    (0.02 * 3f32.powi(step.min(9))).min(1.0)
}

/// Moves a static like a game does before every step.
fn go(sim: &mut Sim, e: Entity, speed: Vec3, spin: f32) {
    let tr = sim.world.get_mut::<TransformComponent>(e).unwrap();
    tr.position += speed.as_dvec3() * DT as f64;
    tr.rotation = Quat::from_rotation_y(spin * DT) * tr.rotation;
    sim.run(1);
}

fn set_mover(sim: &mut Sim, e: Entity, velocity: Vec3, turn: f32) {
    sim.world.insert(e, Mover { velocity, turn });
}

/// How deep a character is in one of the statics at most, by trying smaller and smaller boxes.
fn depth(sim: &Sim, e: Entity, statics: &[Entity]) -> f32 {
    let (at, half) = (sim.at(e).position, character(sim, e).half_extents);
    let deep = |d: f32| {
        let half = half - Vec3::splat(d);
        statics.iter().any(|&s| overlaps(&sim.world, s, at, half))
    };
    let all = [0.3, 0.2, 0.1, 0.05, 0.02, 0.0101, 0.005, 0.001];
    all.into_iter().find(|&d| deep(d)).unwrap_or(0.0)
}

#[test]
fn a_deck_takes_a_character_along() {
    for kind in 0..3 {
        for by_itself in [false, true] {
            let mut sim = Sim::default();
            let deck = made_of(&mut sim, kind, DVec3::ZERO, DECK);
            let e = sim.player(v(0.4, 0.15 + TALL, 0.3));
            let speed = Vec3::new(0.0, 0.0, -0.32);
            sim.run(5);
            if by_itself {
                set_mover(&mut sim, deck, speed, 0.0);
            }
            let from = sim.at(e).position;
            let offset = from - sim.at(deck).position;
            for i in 0..300 {
                match by_itself {
                    true => sim.run(1),
                    false => go(&mut sim, deck, speed, 0.0),
                }
                let off = sim.at(e).position - sim.at(deck).position - offset;
                assert!(off.length() < 1e-3, "{kind} {by_itself} {i}: {off:?}");
                let cc = character(&sim, e);
                assert!(cc.grounded && !cc.squeezed && cc.velocity == Vec3::ZERO);
            }
            let way = sim.at(e).position - from;
            assert!((way - v(0.0, 0.0, -1.6)).length() < 1e-3, "{kind}: {way:?}");
        }
    }
}

#[test]
fn a_lift_takes_a_character_up_and_down() {
    for kind in 0..3 {
        for speed in [0.5f32, 3.0, 6.0, 12.0] {
            let mut sim = Sim::default();
            let deck = made_of(&mut sim, kind, DVec3::ZERO, DECK);
            let e = sim.player(v(0.0, 0.15 + TALL, 0.0));
            sim.run(5);
            // It starts gently, or its first step would be a jump to another place.
            for i in 0..240 {
                let part = (i as f32 * 0.1).min(1.0) * if i < 120 { 1.0 } else { -1.0 };
                go(&mut sim, deck, Vec3::Y * speed * part, 0.0);
                let gap = sim.at(e).position.y - TALL - sim.at(deck).position.y - 0.15;
                assert!(gap.abs() < 2e-3, "{kind} {speed} {i}: {gap}");
                assert!(character(&sim, e).grounded, "{kind} {speed} {i}");
            }
        }
    }
}

#[test]
fn a_turntable_turns_a_character() {
    for kind in 0..3 {
        for by_itself in [false, true] {
            let mut sim = Sim::default();
            let half = Vec3::new(3.0, 0.15, 3.0);
            let deck = made_of(&mut sim, kind, DVec3::ZERO, half);
            let e = sim.player(v(2.0, 0.15 + TALL, 0.0));
            sim.run(5);
            if by_itself {
                set_mover(&mut sim, deck, Vec3::ZERO, 90.0);
            }
            for i in 0..60 {
                match by_itself {
                    true => sim.run(1),
                    false => go(&mut sim, deck, Vec3::ZERO, FRAC_PI_2 * start(i)),
                }
            }
            // What the slow start left over.
            let turn = 2.0 * sim.at(deck).rotation.y.asin() - if kind == 1 { 0.02 } else { 0.0 };
            for _ in 0..if by_itself { 0 } else { 60 } {
                go(&mut sim, deck, Vec3::ZERO, FRAC_PI_2 - turn);
            }
            let (at, yaw) = (sim.at(e).position, character(&sim, e).yaw);
            assert!(at.x.abs() < 5e-3 && (at.z + 2.0).abs() < 5e-3, "{at:?}");
            assert!((yaw - FRAC_PI_2).abs() < 5e-3, "{kind}: {yaw}");
        }
    }
}

#[test]
fn a_rider_walks_and_jumps_on_a_deck() {
    let mut sim = Sim::default();
    let deck = sim.wall(DVec3::ZERO, Vec3::new(3.0, 0.15, 9.0));
    let e = sim.player(v(0.0, 0.15 + TALL, 0.0));
    sim.run(5);
    let speed = Vec3::Z * 2.0;
    for i in 0..60 {
        let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
        cc.velocity.x = 1.5;
        go(&mut sim, deck, speed * start(i), 0.0);
    }
    let at = sim.at(e).position;
    assert!(
        (at.x - 1.5).abs() < 0.01 && (at.z - sim.at(deck).position.z).abs() < 1e-3,
        "{at:?}"
    );
    // The deck goes on without it while it is in the air.
    let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
    cc.velocity = Vec3::Y * cc.jump_speed;
    go(&mut sim, deck, speed, 0.0);
    let start = sim.at(e).position;
    let mut steps = 0;
    while !character(&sim, e).grounded {
        go(&mut sim, deck, speed, 0.0);
        steps += 1;
    }
    let way = sim.at(e).position - start;
    assert!(steps > 40 && way.z.abs() < 1e-3, "{steps} {way:?}");
    let start = sim.at(e).position.z;
    (0..30).for_each(|_| go(&mut sim, deck, speed, 0.0));
    let way = sim.at(e).position.z - start;
    assert!((way - 1.0).abs() < 1e-3, "{way}");
}

#[test]
fn a_door_pushes_a_character() {
    for kind in 0..3 {
        for speed in [1.0f32, 5.0, 30.0] {
            for jumps in [false, true] {
                let mut sim = Sim::with_floor(20);
                let door = made_of(&mut sim, kind, v(-1.5, 2.5, 0.0), Vec3::new(0.05, 1.5, 2.0));
                let e = sim.player(v(0.0, 1.0 + TALL, 0.2));
                sim.run(5);
                for i in 0..(8.0 / speed * 60.0) as i32 {
                    if jumps && i % 7 == 6 && character(&sim, e).grounded {
                        let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
                        cc.velocity.y = 3.0;
                    }
                    let part = start(i);
                    go(&mut sim, door, Vec3::X * speed * part, 0.0);
                    let (at, front) = (sim.at(e).position, sim.at(door).position.x + 0.05);
                    let case = (kind, speed, jumps, i, at, front);
                    assert!(at.x - 0.32 > front - 0.05, "{case:?}");
                    assert!(depth(&sim, e, &[door]) < 0.01, "{case:?}");
                    assert!(!character(&sim, e).squeezed, "{case:?}");
                }
                assert!(sim.at(e).position.x > 4.0, "{kind} {speed}");
            }
        }
    }
}

#[test]
fn a_door_on_a_hinge_sweeps_a_character_aside() {
    for kind in 0..3 {
        for spin in [0.5f32, 2.0, 8.0] {
            let mut sim = Sim::with_floor(8);
            let half = Vec3::new(0.05, 1.5, 2.0);
            let door = made_of(&mut sim, kind, v(0.0, 2.5, 0.0), half);
            let e = sim.player(v(1.4, 1.0 + TALL, 1.2));
            sim.run(5);
            for i in 0..(2.0 * PI / spin * 60.0) as i32 {
                let part = start(i);
                go(&mut sim, door, Vec3::ZERO, spin * part);
                let deep = depth(&sim, e, &[door]);
                assert!(deep < 0.0101, "{kind} {spin} {i}: {deep}");
            }
            let at = sim.at(e).position;
            assert!(at.x.hypot(at.z) > 1.9, "{kind} {spin}: {at:?}");
        }
    }
}

#[test]
fn a_door_pushes_along_a_wall_that_stands_across() {
    // The door drives the character into a wall at 45 degrees, along which it gets away.
    for speed in [1.0f32, 5.0] {
        let mut sim = Sim::with_floor(12);
        let door = sim.wall(v(-1.5, 2.5, 0.0), Vec3::new(0.05, 1.5, 9.0));
        let wall = sim.wall(v(3.0, 2.5, 0.0), Vec3::new(0.2, 1.5, 9.0));
        sim.turned(wall, Quat::from_rotation_y(0.7));
        let e = sim.player(v(0.0, 1.0 + TALL, 0.0));
        sim.run(5);
        for i in 0..(4.0 / speed * 60.0) as i32 {
            let part = start(i);
            go(&mut sim, door, Vec3::X * speed * part, 0.0);
            let deep = depth(&sim, e, &[door, wall]);
            assert!(
                deep < 0.01 && !character(&sim, e).squeezed,
                "{speed} {i}: {deep}"
            );
        }
        let at = sim.at(e).position;
        assert!(at.z.abs() > 0.5 && at.x > sim.at(door).position.x, "{at:?}");
    }
}

#[test]
fn a_press_does_not_push_a_character_through_a_wall() {
    for kind in 0..3 {
        for speed in [0.5f32, 4.0] {
            let mut sim = Sim::with_floor(8);
            let wall = sim.wall(v(1.0, 2.5, 0.0), Vec3::new(0.02, 1.5, 3.0));
            let half = Vec3::new(0.5, 1.5, 3.0);
            let press = made_of(&mut sim, kind, v(-1.5, 2.5, 0.0), half);
            let e = sim.player(v(0.0, 1.0 + TALL, 0.0));
            sim.run(5);
            let steps = (1.6 / speed * 60.0) as i32 + 8;
            for i in 0..steps {
                go(
                    &mut sim,
                    press,
                    Vec3::X * speed * (0.05 + i as f32 * 0.1).min(1.0),
                    0.0,
                );
                let at = sim.at(e).position;
                assert!(
                    at.x < 1.0 - 0.02 - 0.32 + 1e-3,
                    "{kind} {speed} {i}: {at:?}"
                );
                let deep = depth(&sim, e, &[press, wall]) > 0.0101;
                assert!(!deep || character(&sim, e).squeezed, "{kind} {speed} {i}");
            }
            assert!(character(&sim, e).squeezed, "{kind} {speed}");
            for i in 0..steps {
                go(
                    &mut sim,
                    press,
                    Vec3::X * -speed * (0.05 + i as f32 * 0.1).min(1.0),
                    0.0,
                );
            }
            assert!(!character(&sim, e).squeezed, "{kind} {speed}");
            let from = sim.at(e).position;
            (0..10).for_each(|_| sim.walk(e, (-1.0, 0.0)));
            let way = sim.at(e).position - from;
            assert!(
                (way.x + 10.0 / 60.0).abs() < 1e-3,
                "{kind} {speed}: {way:?}"
            );
        }
    }
}

#[test]
fn a_jump_of_a_static_is_no_ride() {
    let mut sim = Sim::default();
    let deck = sim.wall(DVec3::ZERO, DECK);
    let e = sim.player(v(0.0, 0.15 + TALL, 0.0));
    sim.run(5);
    let tr = sim.world.get_mut::<TransformComponent>(deck).unwrap();
    tr.position.x += 5.0;
    sim.run(30);
    let at = sim.at(e).position;
    assert!(at.x == 0.0 && at.y < -0.5, "{at:?}");
}

#[test]
fn a_character_in_a_static_gets_out() {
    // How a box is put over it, and where it comes out.
    let half = Vec3::new(1.0, 1.0, 1.0);
    for (off, walls, wanted) in [
        (v(0.9, 0.0, 0.0), vec![], Vec3::new(-0.42, 0.0, 0.0)),
        (v(0.2, 0.0, 1.1), vec![], Vec3::new(0.0, 0.0, -0.22)),
        // A thin wall stands on the near side, so it goes to the other one or on top.
        (
            v(0.9, 0.0, 0.0),
            vec![v(-0.4, 1.0, 0.0)],
            Vec3::new(0.0, 0.0, 1.32),
        ),
    ] {
        for kind in 0..2 {
            let mut sim = Sim::with_floor(6);
            for at in &walls {
                sim.wall(v(0.0, 1.0, 0.0) + *at, Vec3::new(0.02, 1.5, 0.6));
            }
            let e = sim.player(v(0.0, 1.0 + TALL, 0.0));
            sim.run(5);
            let from = sim.at(e).position;
            made_of(&mut sim, kind, from + off, half);
            sim.run(1);
            let way = (sim.at(e).position - from).as_vec3();
            let side = Vec3::new(way.x, way.y, way.z.abs().copysign(wanted.z));
            let case = (off, kind, way);
            assert!((side - wanted).length() < 0.06, "{case:?}");
            assert!(!character(&sim, e).squeezed, "{case:?}");
        }
    }
    // Between walls on all sides and below a ceiling there is no way out.
    let mut sim = Sim::with_floor(6);
    let e = sim.player(v(0.0, 1.0 + TALL, 0.0));
    sim.run(5);
    for (x, z) in [(0.36f64, 0.0f64), (-0.36, 0.0), (0.0, 0.36), (0.0, -0.36)] {
        let half = Vec3::new(0.02 + z.abs() as f32, 1.0, 0.02 + x.abs() as f32);
        sim.wall(v(x, 1.0 + TALL, z), half);
    }
    sim.wall(v(0.0, 2.8, 0.0), Vec3::new(1.0, 0.02, 1.0));
    let from = sim.at(e).position;
    sim.wall(from + v(0.1, 0.0, 0.1), Vec3::splat(0.2));
    sim.run(3);
    assert!(character(&sim, e).squeezed && sim.at(e).position == from);
}

#[test]
fn who_is_in_a_corner_by_a_hair_gets_no_deeper() {
    let half = Vec3::new(0.5, 1.5, 0.5);
    let mut seen = 0;
    for kind in 0..3 {
        // The last ones show the character an edge instead of a face.
        for turn in [0.0f32, 0.3, 0.7] {
            for (x, z) in [(0.03, 0.008), (0.3, 0.008), (0.025, 0.003), (0.008, 0.04)] {
                for angle in (0..72).map(|i| (i as f32 * 5.0).to_radians()) {
                    let mut sim = Sim::with_floor(4);
                    let wall = made_of(&mut sim, kind, v(0.0, 2.5, 0.0), half);
                    sim.turned(wall, Quat::from_rotation_y(turn));
                    let (sin, cos) = (turn.sin() as f64, turn.cos() as f64);
                    // Its corner at +x and +z, or the edge that is furthest along +z.
                    let edge = v(0.5 * (cos + sin), 0.0, 0.5 * (cos - sin));
                    let edge = if turn == 0.0 {
                        edge
                    } else {
                        v(0.5 * (sin - cos), 0.0, 0.5 * (cos + sin))
                    };
                    let at = edge + v(0.32 - x, 1.0 + TALL, 0.32 - z);
                    let e = sim.player(at);
                    if depth(&sim, e, &[wall]) > 0.01 {
                        continue;
                    }
                    sim.walk(e, (6.0 * angle.cos(), 6.0 * angle.sin()));
                    let deep = depth(&sim, e, &[wall]);
                    let case = (kind, turn, x, z, angle.to_degrees());
                    assert!(deep < 0.0101, "{case:?}: {deep}");
                    seen += 1;
                }
            }
        }
    }
    assert!(seen > 1500, "{seen}");
}

#[test]
fn a_mover_stops_when_its_rider_has_no_room() {
    let mut sim = Sim::with_floor(8);
    let lift = sim.wall(v(0.0, 1.15, 0.0), DECK);
    sim.wall(v(0.0, 6.0, 0.0), Vec3::new(1.0, 0.5, 1.0));
    let e = sim.player(v(0.8, 1.3 + TALL, 0.0));
    // Crates do not stop it.
    let load = sim.cube(v(-0.8, 1.6, 0.0), HALF * 0.6, RigidBody::default());
    sim.run(5);
    set_mover(&mut sim, lift, Vec3::Y * 2.0, 0.0);
    for _ in 0..240 {
        sim.run(1);
        let cc = character(&sim, e);
        assert!(
            !cc.squeezed,
            "{:?} {:?} {cc:?}",
            sim.at(lift).position,
            sim.at(e).position
        );
    }
    // The ceiling is at 5.5 m and the character 1.7 m tall.
    let y = sim.at(lift).position.y + 0.15;
    assert!((y - 3.8).abs() < 2e-3, "{y}");
    assert!(character(&sim, e).grounded);
    assert!(sim.rb(load).sleeping || sim.at(load).position.y > 4.0);
    // When the rider is gone it goes on until the crate would be flat, and it does not mind that.
    sim.world.despawn(e);
    sim.run(60);
    let y = sim.at(lift).position.y + 0.15;
    assert!((y - 5.5).abs() < 2e-3, "{y}");
}

#[test]
fn a_mover_stops_at_statics_and_blocks() {
    for (speed, thin) in [(0.5f32, 0.5f32), (3.0, 0.5), (60.0, 0.05)] {
        for kind in 0..4 {
            let mut sim = Sim::default();
            let deck = sim.wall(v(0.0, 0.5, 0.5), Vec3::new(1.0, 0.1, 0.4));
            match kind {
                3 => _ = sim.voxels.set_block(IVec3::new(4, 0, 0), BlockId::STONE),
                _ => {
                    _ = made_of(
                        &mut sim,
                        kind,
                        v(4.0 + thin as f64, 0.5, 0.5),
                        Vec3::new(thin, 0.5, 0.5),
                    )
                }
            }
            sim.run(1);
            set_mover(&mut sim, deck, Vec3::X * speed, 0.0);
            sim.run((5.0 / speed * 60.0) as usize + 5);
            let x = sim.at(deck).position.x;
            assert!((x - 3.0).abs() < 0.02, "{speed} {kind}: {x}");
            // It is not stuck there.
            set_mover(&mut sim, deck, Vec3::X * -1.0, 0.0);
            sim.run(60);
            assert!(
                (sim.at(deck).position.x - x + 1.0).abs() < 1e-3,
                "{speed} {kind}"
            );
        }
    }
    // Neither is thick enough to be met by chance.
    let mut sim = Sim::default();
    let half = Vec3::new(0.05, 0.4, 0.4);
    let (blade, _) = (
        sim.wall(v(0.0, 0.0, 0.0), half),
        sim.wall(v(4.5, 0.0, 0.0), half),
    );
    sim.run(1);
    set_mover(&mut sim, blade, Vec3::X * 60.0, 0.0);
    sim.run(10);
    let x = sim.at(blade).position.x;
    assert!((x - 4.4).abs() < 2e-3, "{x}");
    // A turning one stops as well.
    let mut sim = Sim::default();
    let vane = sim.wall(v(0.0, 0.5, 0.0), Vec3::new(2.0, 0.1, 0.1));
    let post = sim.wall(v(0.0, 0.5, 1.5), Vec3::splat(0.2));
    sim.run(1);
    set_mover(&mut sim, vane, Vec3::ZERO, -90.0);
    sim.run(120);
    let turn = 2.0 * sim.at(vane).rotation.y.asin().abs();
    assert!(turn > 1.2 && turn < 1.45, "{turn}");
    sim.world.despawn(post);
    sim.run(30);
    let on = 2.0 * sim.at(vane).rotation.y.asin().abs();
    assert!((on - turn - PI / 4.0).abs() < 0.03, "{turn} {on}");
}

#[test]
fn a_mover_goes_on_in_what_it_stands_in_but_no_deeper() {
    for deep in [0.0005, 0.01, 0.1] {
        for turn in [0.0, 5.0] {
            let mut sim = Sim::default();
            sim.wall(v(0.0, 0.5, 0.0), Vec3::new(9.0, 0.5, 9.0));
            let slab = sim.wall(v(0.0, 1.2 - deep, 0.0), Vec3::new(1.0, 0.2, 1.0));
            sim.run(1);
            set_mover(&mut sim, slab, Vec3::new(1.0, 0.0, 0.3), turn);
            sim.run(120);
            let off = sim.at(slab).position - v(2.0, 1.2 - deep, 0.6);
            assert!(off.length() < 1e-3, "{deep} {turn}: {off:?}");
            // Down there is no way, however long it tries.
            set_mover(&mut sim, slab, Vec3::Y * -0.005, turn);
            sim.run(9000);
            let sunk = 1.2 - deep - sim.at(slab).position.y;
            assert!(sunk < 1.1e-3, "{deep} {turn}: {sunk}");
        }
    }
}

#[test]
fn a_mover_does_not_stop_at_bodies_beside_and_above_its_rider() {
    // One that a character cannot push, on the side to which it goes and on its head.
    for (at, speed) in [
        (v(0.83, 0.65, 0.0), Vec3::X),
        (v(0.0, 2.35, 0.0), Vec3::Y),
        (v(0.0, 0.65, -0.83), Vec3::new(0.0, 0.5, -1.0)),
    ] {
        let mut sim = Sim::default();
        let deck = sim.wall(DVec3::ZERO, Vec3::new(3.0, 0.15, 3.0));
        let e = sim.player(v(0.0, 0.15 + TALL, 0.0));
        let rb = RigidBody {
            mass: 100.0,
            ..RigidBody::default()
        };
        sim.cube(at, HALF, rb);
        sim.run(60);
        let from = sim.at(e).position;
        set_mover(&mut sim, deck, speed, 0.0);
        sim.run(60);
        let gone = speed.as_dvec3();
        assert!((sim.at(deck).position - gone).length() < 1e-3, "{speed:?}");
        assert!(
            (sim.at(e).position - from - gone).length() < 5e-3,
            "{speed:?}"
        );
    }
}

#[test]
fn what_a_mover_leaves_is_free() {
    for speed in [1.0f32, 6.0, 40.0] {
        // A step behind it there is nothing, neither for its rider nor for who follows it.
        let mut sim = Sim::with_floor(40);
        let deck = sim.wall(v(0.0, 30.0, 0.0), DECK);
        let e = sim.player(v(0.0, 30.15 + TALL, 0.0));
        let door = sim.wall(v(0.0, 2.0, 20.0), Vec3::new(1.0, 1.0, 0.1));
        let after = sim.player(v(0.0, 1.0 + TALL, 20.4201));
        sim.run(5);
        set_mover(&mut sim, deck, -Vec3::Y * speed, 0.0);
        set_mover(&mut sim, door, -Vec3::Z * speed, 0.0);
        sim.run(1);
        for i in 0..(20.0 / speed).min(3.0) as i32 * 10 {
            let from = sim.at(after).position.z;
            sim.walk(after, (0.0, -speed));
            let gap = sim.at(e).position.y - TALL - sim.at(deck).position.y - 0.15;
            assert!(gap.abs() < 2e-3, "{speed} {i}: {gap}");
            let way = from - sim.at(after).position.z;
            assert!(
                (way - (speed * DT) as f64).abs() < 2e-3,
                "{speed} {i}: {way}"
            );
        }
    }
}

#[test]
fn movers_follow_each_other_closely() {
    for kind in 0..3 {
        let mut sim = Sim::default();
        let train = [0.0, -1.01, -2.02].map(|x| made_of(&mut sim, kind, v(x, 0.0, 0.0), HALF));
        sim.run(1);
        for e in train {
            set_mover(&mut sim, e, Vec3::X * 3.0, 0.0);
        }
        // Those behind find the place free that the first has left in the same step.
        sim.run(61);
        for (e, x) in train.into_iter().zip([0.0, -1.01, -2.02]) {
            let way = sim.at(e).position.x - x;
            assert!((way - 3.05).abs() < 0.051, "{kind}: {way}");
        }
        let gap = sim.at(train[0]).position.x - sim.at(train[2]).position.x;
        assert!((gap - 2.02).abs() < 1e-5, "{kind}: {gap}");
    }
}

#[test]
fn a_fast_deck_does_not_take_its_rider_through_a_wall() {
    for speed in [30.0f32, 90.0, 180.0] {
        for i in 0..20 {
            let mut sim = Sim::default();
            let deck = sim.wall(DVec3::ZERO, Vec3::new(8.0, 0.15, 1.5));
            let e = sim.player(v(0.0, 0.15 + TALL, 0.0));
            // Only the rider meets it.
            let far = 0.5 + 0.2 * i as f64;
            sim.wall(v(far, 1.3, 0.0), Vec3::new(0.05, 1.0, 1.5));
            sim.run(5);
            set_mover(&mut sim, deck, Vec3::X * speed, 0.0);
            sim.run(20);
            let x = sim.at(e).position.x;
            assert!(x < far - 0.36 && x > far - 0.4, "{speed} {far}: {x}");
        }
    }
}

#[test]
fn a_rider_climbs_what_is_too_heavy_for_it() {
    let mut sim = Sim::default();
    let deck = sim.wall(DVec3::ZERO, Vec3::new(6.0, 0.15, 3.0));
    let e = sim.player(v(0.0, 0.15 + TALL, 0.0));
    let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
    cc.step_height = 1.01;
    let rb = RigidBody {
        mass: 1e6,
        ..RigidBody::default()
    };
    sim.cube(v(2.0, 0.65, 0.0), HALF, rb);
    sim.run(30);
    set_mover(&mut sim, deck, Vec3::Z, 0.0);
    let mut top = 0.0f64;
    for _ in 0..60 {
        sim.walk(e, (3.0, 0.0));
        top = top.max(sim.at(e).position.y);
    }
    assert!(top > 1.9, "{top}");
}

#[test]
fn the_speed_and_size_of_a_mover_do_not_matter_to_a_step() {
    // Neither looks at every block of air on its way, which would take minutes.
    let began = std::time::Instant::now();
    for speed in [1e3f32, 1e6, 1e18, f32::MAX] {
        let mut sim = Sim::with_floor(4);
        let deck = sim.wall(v(0.0, 5.0, 0.0), HALF);
        let e = sim.player(v(0.0, 5.5 + TALL, 0.0));
        sim.run(3);
        set_mover(&mut sim, deck, Vec3::splat(speed), 1e30);
        sim.run(5);
        assert!(sim.at(deck).position.is_finite() && sim.at(e).position.is_finite());
    }
    let mut sim = Sim::with_floor(4);
    let deck = sim.wall(v(0.0, 5.0, 0.0), Vec3::new(4000.0, 20.0, 4000.0));
    sim.run(1);
    set_mover(&mut sim, deck, Vec3::Y, 10.0);
    sim.run(5);
    assert!(began.elapsed().as_secs() < 5, "{:?}", began.elapsed());
}

#[test]
fn a_mover_needs_a_static_that_stands_alone() {
    let mut sim = Sim::with_floor(8);
    let wall = |sim: &mut Sim, x: f64| sim.wall(v(x, 1.8, 0.0), HALF);
    let base = wall(&mut sim, -6.0);
    let child = wall(&mut sim, -4.0);
    sim.world.insert(child, Parent { entity: base });
    let zone = wall(&mut sim, -2.0);
    sim.world.insert(zone, Trigger::default());
    let body = sim.cube(v(0.0, 1.5, 0.0), HALF, RigidBody::default());
    let wrong = wall(&mut sim, 2.0);
    let empty = sim.world.spawn();
    sim.world
        .insert(empty, TransformComponent::from_position(v(4.0, 1.5, 0.0)));
    let all = [child, zone, body, empty];
    all.iter()
        .for_each(|&e| set_mover(&mut sim, e, Vec3::Z, 10.0));
    set_mover(&mut sim, wrong, Vec3::Z * f32::NAN, 0.0);
    let before = all.map(|e| sim.at(e));
    sim.run(30);
    for (e, old) in all.iter().zip(before) {
        let tr = sim.at(*e);
        let turned = (tr.rotation * old.rotation.conjugate()).w.abs();
        assert!((tr.position.z - old.position.z).abs() < 1e-5 && turned > 0.99999);
    }
    assert_eq!(sim.at(wrong).position, v(2.0, 1.8, 0.0));
    set_mover(&mut sim, wrong, Vec3::Z, f32::INFINITY);
    sim.run(5);
    let tr = sim.at(wrong);
    assert_eq!(
        (tr.position, tr.rotation),
        (v(2.0, 1.8, 0.0), Quat::IDENTITY)
    );
    // Balls and meshes go, too.
    let ball = sim.world.spawn();
    sim.world
        .insert(ball, TransformComponent::from_position(v(4.0, 3.0, 0.0)));
    sim.world.insert(ball, SphereCollider::default());
    let plate = mesh(&mut sim, v(6.0, 3.0, 0.0), closed(HALF));
    assert!(sim.world.has::<MeshCollider>(plate));
    for e in [ball, plate] {
        set_mover(&mut sim, e, Vec3::Y, 90.0);
    }
    sim.run(61);
    for e in [ball, plate] {
        assert!((sim.at(e).position.y - 4.0).abs() < 1e-3);
        assert!((sim.at(e).rotation.y - (PI / 4.0).sin()).abs() < 1e-3);
    }
}

#[test]
fn a_crate_on_a_mover_goes_along() {
    let mut sim = Sim::default();
    let deck = sim.wall(DVec3::ZERO, DECK);
    let load = sim.cube(v(0.5, 0.45, 0.2), HALF * 0.6, RigidBody::default());
    sim.run(60);
    assert!(sim.rb(load).sleeping);
    let offset = sim.at(load).position;
    set_mover(&mut sim, deck, Vec3::new(1.0, 0.5, 0.0), 0.0);
    sim.run(120);
    let off = sim.at(load).position - sim.at(deck).position - offset;
    assert!(off.length() < 0.1, "{off:?}");
    assert!((sim.at(deck).position - v(2.0, 1.0, 0.0)).length() < 1e-3);
}

#[test]
fn a_rider_keeps_a_crate_on_its_head_and_beside_it() {
    let mut sim = Sim::default();
    let deck = sim.wall(DVec3::ZERO, Vec3::new(3.0, 0.15, 3.0));
    let e = sim.player(v(0.0, 0.15 + TALL, 0.0));
    let small = HALF * 0.5;
    let on_head = sim.cube(
        v(0.0, 0.15 + 2.0 * TALL + 0.25, 0.0),
        small,
        RigidBody::default(),
    );
    let beside = sim.cube(v(-0.6, 0.4, 0.0), small, RigidBody::default());
    sim.run(60);
    let all = [on_head, beside];
    let before = all.map(|c| sim.at(c).position - sim.at(e).position);
    for i in 0..180 {
        let speed = (i as f32 * 0.02).min(1.0);
        go(&mut sim, deck, Vec3::new(speed, 0.0, 0.0), 0.0);
    }
    for (c, old) in all.iter().zip(before) {
        let off = sim.at(*c).position - sim.at(e).position - old;
        assert!(off.length() < 0.1, "{off:?}");
    }
}

#[test]
fn a_ride_does_not_depend_on_storage() {
    let run = |order: &[usize]| {
        let mut sim = Sim::with_floor(8);
        // Handles are taken first, so that only the storage differs.
        let ids: Vec<_> = (0..6).map(|_| sim.world.spawn()).collect();
        for &i in order {
            let x = i as f64;
            let at = match i {
                // Three decks side by side, a door behind them and two characters on the seams.
                0..3 => v(2.0 * x - 2.0, 1.5, 0.0),
                3 => v(-4.0, 2.8, 0.0),
                4 => v(-1.0, 1.65 + TALL, 0.3),
                _ => v(1.02, 1.65 + TALL, -0.3),
            };
            let e = ids[i];
            sim.world.insert(e, TransformComponent::from_position(at));
            if i > 3 {
                sim.world.insert(e, CharacterController::default());
                continue;
            }
            let half_extents = match i {
                3 => Vec3::new(0.05, 1.0, 1.0),
                _ => Vec3::new(1.0, 0.15, 1.0),
            };
            let collider = v2_physics::BoxCollider {
                half_extents,
                is_static: true,
            };
            sim.world.insert(e, collider);
            let velocity = [Vec3::Z, Vec3::ZERO, Vec3::Z * -1.0, Vec3::X * 2.0][i];
            set_mover(&mut sim, e, velocity, if i == 1 { 20.0 } else { 0.0 });
        }
        let mut all = Vec::new();
        for _ in 0..90 {
            sim.run(1);
            all.extend(
                ids.iter()
                    .map(|&e| (sim.at(e).position, sim.at(e).rotation)),
            );
        }
        all
    };
    let first = run(&[0, 1, 2, 3, 4, 5]);
    for order in [[5, 4, 3, 2, 1, 0], [3, 5, 1, 0, 4, 2], [2, 0, 4, 5, 3, 1]] {
        assert_eq!(first, run(&order), "{order:?}");
    }
}

/// Whether the middle of a character is on one side of a wall that stands across X.
fn beyond(sim: &Sim, e: Entity, wall: f64) -> bool {
    sim.at(e).position.x > wall
}

/// Movers, doors, presses and stairs with random speeds and headings in a closed room.
fn wild(from: usize, to: usize) {
    let mut failed = Vec::new();
    'cases: for case in from..to {
        let mut random = random();
        (0..case * 7).for_each(|_| _ = random());
        let mut next = |low: f32, high: f32| low + (high - low) * (random() * 0.5 + 0.5);
        let mut sim = Sim::with_floor(7);
        let mut statics = Vec::new();
        // A room of 10 m with a thin wall through the middle.
        for (x, z, half) in [
            (-5.2, 0.0, Vec3::new(0.2, 6.0, 5.4)),
            (5.2, 0.0, Vec3::new(0.2, 6.0, 5.4)),
            (0.0, -5.2, Vec3::new(5.4, 6.0, 0.2)),
            (0.0, 5.2, Vec3::new(5.4, 6.0, 0.2)),
            (0.0, 0.0, Vec3::new(0.03, 6.0, 5.4)),
        ] {
            statics.push(sim.wall(v(x, 7.0, z), half));
        }
        for i in 0..4 {
            let half = Vec3::new(1.4 - 0.3 * i as f32, 0.125, 1.4 - 0.3 * i as f32);
            statics.push(sim.wall(v(3.2, 1.125 + 0.25 * i as f64, -3.2), half));
        }
        let chars: Vec<Entity> = [(-2.5, 0.0), (-2.5, 3.0), (2.5, 0.0), (2.5, 3.0)]
            .map(|(x, z)| {
                let e = sim.player(v(x, 3.5 + TALL, z));
                let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
                cc.step_height = if next(0.0, 1.0) < 0.5 { 1.01 } else { 0.3 };
                e
            })
            .to_vec();
        let mut moving = Vec::new();
        for i in 0..5 {
            let half = match i % 3 {
                0 => Vec3::new(next(0.6, 1.4), 0.15, next(0.6, 1.4)),
                1 => Vec3::new(next(0.03, 0.3), next(0.4, 1.2), next(0.6, 1.4)),
                _ => Vec3::splat(next(0.2, 0.7)),
            };
            let side = if i % 2 == 0 { -2.5 } else { 2.5 };
            let at = v(
                side + next(-0.5, 0.5) as f64,
                1.05 + half.y as f64 + next(0.0, 0.6) as f64,
                next(-3.0, 3.0) as f64,
            );
            let e = made_of(&mut sim, (next(0.0, 2.999)) as usize, at, half);
            let fast = if next(0.0, 1.0) < 0.2 { 12.0 } else { 3.0 };
            let speed = Vec3::new(next(-1.0, 1.0), next(-0.4, 0.4), next(-1.0, 1.0)) * fast;
            let spin = if next(0.0, 1.0) < 0.5 {
                next(-3.0, 3.0)
            } else {
                0.0
            };
            let by_itself = next(0.0, 1.0) < 0.4;
            statics.push(e);
            moving.push((e, at, speed, spin, by_itself, next(20.0, 90.0) as i32));
        }
        sim.run(2);
        let mut walks = [(0.0f32, 0.0f32); 4];
        for step in 0..240 {
            for &(e, at, speed, spin, by_itself, turn) in &moving {
                // There and back again. The game slows down before it turns.
                let phase = (step + turn / 2) % (2 * turn);
                let sign = if phase < turn { 1.0 } else { -1.0 };
                let edge = (phase % turn).min(turn - phase % turn) as f32;
                let part = sign * (edge * 0.15).min(1.0);
                if by_itself {
                    set_mover(&mut sim, e, speed * part, (spin * part).to_degrees());
                } else {
                    let tr = sim.world.get_mut::<TransformComponent>(e).unwrap();
                    tr.position += (speed * part * DT).as_dvec3();
                    // It does not leave the room.
                    let p = tr.position;
                    tr.position = v(
                        p.x.clamp(at.x - 1.2, at.x + 1.2),
                        p.y.clamp(at.y - 0.2, at.y + 1.5),
                        p.z.clamp(-3.5, 3.5),
                    );
                    tr.rotation = Quat::from_rotation_y(spin * part * DT) * tr.rotation;
                }
            }
            for (k, &e) in chars.iter().enumerate() {
                if step % 40 == 0 {
                    let (angle, fast) = (next(-PI, PI), next(0.0, 7.0));
                    walks[k] = (fast * angle.cos(), fast * angle.sin());
                }
                let jumps = next(0.0, 1.0) < 0.02;
                let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
                (cc.velocity.x, cc.velocity.z) = walks[k];
                if jumps && cc.grounded {
                    cc.velocity.y = cc.jump_speed;
                }
            }
            sim.run(1);
            for (k, &e) in chars.iter().enumerate() {
                let (at, cc) = (sim.at(e).position, character(&sim, e));
                let inside = at.x.abs() < 5.0 && at.z.abs() < 5.0 && at.y > 1.0;
                let deep = depth(&sim, e, &statics);
                let good = beyond(&sim, e, 0.0) == (k > 1) && inside;
                if !good || deep > 0.0101 && !cc.squeezed {
                    failed.push((case, step, k, at, deep));
                    continue 'cases;
                }
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn nobody_gets_into_a_static_or_through_a_wall() {
    wild(0, 40);
    // Corners of something that turns got into a character here, and it into one in the last case.
    [2539, 2954, 3595, 13643]
        .iter()
        .for_each(|&case| wild(case, case + 1));
}

#[test]
#[ignore = "takes minutes: cargo test --release --test riders wilder -- --ignored"]
fn wilder() {
    wild(40, 4000);
}

#[test]
fn a_mover_that_is_off_stands_still_and_is_not_stopped_by_what_is_off() {
    let mut sim = Sim::default();
    let deck = sim.wall(DVec3::ZERO, DECK);
    set_mover(&mut sim, deck, Vec3::X, 0.0);
    // Between a wall and the end of its way there is no room for a character, who stands on a post.
    let end = f64::from(DECK.x);
    sim.wall(v(end + 1.2, 0.5, 0.0), Vec3::new(0.2, 2.0, 2.0));
    sim.wall(v(end + 0.5, -1.4, 0.0), Vec3::new(0.4, 0.5, 0.4));
    let e = sim.player(v(end + 0.35, -0.05, 0.0));
    for (off, way) in [(&[deck, e][..], 0.0), (&[], 0.36), (&[e], 0.5)] {
        for x in [deck, e] {
            let on = !off.contains(&x);
            sim.world.insert(x, Active { on });
        }
        sim.world.sync_active();
        let from = sim.at(deck).position.x;
        sim.run(30);
        let went = sim.at(deck).position.x - from;
        assert!((went - way).abs() < 0.02, "{went} instead of {way}");
    }
}
