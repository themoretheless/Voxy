//! Characters that climb edges and stairs.
mod common;

use common::*;
use v2_ecs::{Entity, TransformComponent};
use v2_math::{DVec3, IVec3, Quat, Vec3};
use v2_physics::{BoxCollider, CharacterController, RigidBody, overlaps};
use v2_world::BlockId;

/// Half the height of a character.
const TALL: f64 = 0.85;
/// Way of a step at the usual speed.
const PACE: f64 = 6.5 / 60.0;

fn character(sim: &Sim, e: Entity) -> CharacterController {
    *sim.world.get::<CharacterController>(e).unwrap()
}

/// A character that climbs edges of up to `step` metres.
fn climber(sim: &mut Sim, pos: DVec3, step: f32) -> Entity {
    let e = sim.player(pos + v(0.0, TALL, 0.0));
    let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
    cc.step_height = step;
    sim.run(5);
    e
}

fn block(sim: &mut Sim, x: i32, y: i32, z: i32) {
    sim.voxels.set_block(IVec3::new(x, y, z), BlockId::STONE);
}

/// How high its feet are.
fn feet(sim: &Sim, e: Entity) -> f64 {
    sim.at(e).position.y - TALL
}

#[test]
fn a_block_is_climbed_in_one_step() {
    for kind in ["blocks", "boxes", "mesh"] {
        let mut sim = match kind {
            "boxes" => Sim::with_tiles(8),
            _ => Sim::with_floor(8),
        };
        for (x, y) in [
            (2, 1),
            (3, 1),
            (4, 1),
            (4, 2),
            (5, 1),
            (5, 2),
            (6, 1),
            (6, 2),
        ] {
            for z in -1..=1 {
                let at = v(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                match kind {
                    "blocks" => block(&mut sim, x, y, z),
                    "boxes" => _ = sim.wall(at, HALF),
                    _ => _ = mesh(&mut sim, at, closed(HALF)),
                }
            }
        }
        let e = climber(&mut sim, v(-1.0, 1.0, 0.5), 1.01);
        let mut climbed = Vec::new();
        for i in 0..60 {
            let before = sim.at(e).position;
            sim.walk(e, (6.5, 0.0));
            let way = sim.at(e).position - before;
            let cc = character(&sim, e);
            assert!(cc.grounded && cc.velocity.x == 6.5, "{kind} {i}: {cc:?}");
            assert!((way.x - PACE).abs() < 1e-3, "{kind} {i}: {way:?}");
            assert!((way.y - cc.stepped as f64).abs() < 1e-3, "{kind} {i}");
            if cc.stepped > 0.0 {
                climbed.push(way.y);
            }
        }
        let ones = climbed.iter().all(|y| (y - 1.0).abs() < 1e-3);
        assert!(climbed.len() == 2 && ones, "{kind}: {climbed:?}");
        assert!((feet(&sim, e) - 3.0).abs() < 1e-3, "{kind}");
    }
}

#[test]
fn a_fast_step_gets_over_an_edge_like_in_the_first_engine() {
    // 8 m/s and a quarter of a second in one step there, here a step is at most a twentieth.
    let mut sim = Sim::with_floor(8);
    (2..6).for_each(|x| (-2..=2).for_each(|z| block(&mut sim, x, 1, z)));
    let e = climber(&mut sim, v(0.5, 1.0, 0.5), 1.01);
    let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
    cc.velocity.x = 40.0;
    let from = sim.at(e).position;
    sim.physics.step(&mut sim.world, &sim.voxels, 0.05);
    let way = sim.at(e).position - from;
    let right = (way.x - 2.0).abs() < 1e-3 && (way.y - 1.0).abs() < 1e-3;
    assert!(right && character(&sim, e).grounded, "{way:?}");
}

#[test]
fn no_step_without_headroom() {
    // Something above the character, above the step, or a gap that is too low for it.
    for above in [[(0, 3), (1, 3)], [(2, 3), (3, 3)]] {
        let mut sim = Sim::with_floor(8);
        for z in -1..=1 {
            block(&mut sim, 2, 1, z);
            above.iter().for_each(|&(x, y)| block(&mut sim, x, y, z));
        }
        let e = climber(&mut sim, v(0.5, 1.0, 0.5), 1.01);
        for i in 0..60 {
            sim.walk(e, (6.5, 0.0));
            let at = sim.at(e).position;
            assert!(at.x < 2.0 - 0.32, "{above:?} {i}: {at:?}");
            assert!((feet(&sim, e) - 1.0).abs() < 1e-3, "{above:?} {i}: {at:?}");
            assert_eq!(character(&sim, e).stepped, 0.0);
        }
    }
    // Room for a lower edge is enough for that.
    let mut sim = Sim::with_floor(8);
    sim.wall(v(3.0, 1.2, 0.0), Vec3::new(1.0, 0.2, 2.0));
    sim.wall(v(2.0, 3.7, 0.0), Vec3::new(4.0, 0.5, 2.0));
    let e = climber(&mut sim, v(0.5, 1.0, 0.0), 1.01);
    (0..25).for_each(|_| sim.walk(e, (6.5, 0.0)));
    assert!((feet(&sim, e) - 1.4).abs() < 1e-3, "{}", feet(&sim, e));
}

#[test]
fn no_step_in_the_air_or_when_it_is_off() {
    let walk = |step: f32, jumps: bool| {
        let mut sim = Sim::with_floor(8);
        (-2..=2).for_each(|z| (2..5).for_each(|x| block(&mut sim, x, 1, z)));
        let e = climber(&mut sim, v(1.0, 1.0, 0.5), step);
        let mut all = Vec::new();
        for i in 0..40 {
            if i == 1 && jumps {
                let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
                cc.velocity.y = 4.0;
            }
            sim.walk(e, (6.5, 0.0));
            all.push((sim.at(e).position, character(&sim, e)));
        }
        all
    };
    // Without a step it stays in front of the block for good.
    let still = walk(0.0, false);
    let edge = 2.0 - 0.32;
    assert!(
        still
            .iter()
            .all(|(at, cc)| at.x < edge && cc.stepped == 0.0)
    );
    // As long as it is in the air both go the same way to the last bit.
    let (off, on) = (walk(0.0, true), walk(1.01, true));
    let air = off
        .iter()
        .skip(1)
        .take_while(|(_, cc)| !cc.grounded)
        .count();
    assert!(air > 15 && off[10].0.x > edge - 0.01, "{air}");
    for (a, b) in off.iter().zip(&on).take(1 + air) {
        assert_eq!((a.0, a.1.velocity), (b.0, b.1.velocity));
    }
    assert!(on[39].0.y > off[39].0.y + 0.99);
}

#[test]
fn an_edge_that_is_too_high_is_a_wall() {
    for (step, edge, climbs) in [
        (1.01, 1.02, false),
        (1.01, 1.0, true),
        (0.5, 0.55, false),
        (0.5, 0.5, true),
        (0.5, 0.45, true),
        (0.04, 0.06, false),
    ] {
        let mut sim = Sim::with_floor(8);
        let half = 0.5 * edge;
        sim.wall(v(3.0, 1.0 + half as f64, 0.0), Vec3::new(1.0, half, 2.0));
        let e = climber(&mut sim, v(0.5, 1.0, 0.0), step);
        (0..25).for_each(|_| sim.walk(e, (6.5, 0.0)));
        let high = if climbs { 1.0 + edge as f64 } else { 1.0 };
        let y = feet(&sim, e);
        assert!((y - high).abs() < 1e-3, "{step} {edge}: {y}");
        assert_eq!(sim.at(e).position.x > 2.0, climbs, "{step} {edge}");
    }
}

#[test]
fn stairs_up_and_down_at_any_angle() {
    for kind in ["boxes", "meshes"] {
        for angle in (0..24).map(|i| (i * 15) as f32) {
            let mut sim = Sim::with_floor(14);
            // A pyramid of ten steps, so that there is a way up from every side.
            let stairs: Vec<_> = (0..10)
                .map(|i| {
                    let half = Vec3::new(6.0 - 0.5 * i as f32, 0.125, 6.0 - 0.5 * i as f32);
                    let at = v(0.0, 1.125 + 0.25 * i as f64, 0.0);
                    match kind {
                        "boxes" => sim.wall(at, half),
                        _ => mesh(&mut sim, at, closed(half)),
                    }
                })
                .collect();
            let (sin, cos) = angle.to_radians().sin_cos();
            let from = v(-10.0 * cos as f64, 1.0, -10.0 * sin as f64);
            let e = climber(&mut sim, from, 0.3);
            let mut top = 0.0f64;
            for i in 0..190 {
                sim.walk(e, (6.5 * cos, 6.5 * sin));
                let at = sim.at(e).position;
                let half = character(&sim, e).half_extents - Vec3::splat(1e-3);
                let clear = |&s: &Entity| !overlaps(&sim.world, s, at, half);
                assert!(stairs.iter().all(clear), "{kind} {angle} {i}: {at:?}");
                top = top.max(feet(&sim, e));
            }
            assert!((top - 3.5).abs() < 1e-3, "{kind} {angle}: {top}");
            // Down on the other side it falls off each edge.
            let at = sim.at(e).position;
            let gone = (at.x * cos as f64 + at.z * sin as f64) + 10.0;
            assert!((gone - 190.0 * PACE).abs() < 0.05, "{kind} {angle}: {gone}");
            assert!((feet(&sim, e) - 1.0).abs() < 1e-3, "{kind} {angle}: {at:?}");
        }
    }
}

#[test]
fn a_crate_is_pushed_not_climbed() {
    for (mass, climbs) in [(10.0, false), (1e6, true)] {
        let mut sim = Sim::with_floor(12);
        let rb = RigidBody {
            mass,
            ..RigidBody::default()
        };
        let e = climber(&mut sim, v(0.0, 1.0, 0.0), 1.01);
        let load = sim.cube(v(2.0, 1.5, 0.0), HALF, rb);
        sim.run(30);
        let mut top = 0.0f64;
        for _ in 0..60 {
            sim.walk(e, (3.0, 0.0));
            top = top.max(feet(&sim, e));
        }
        let moved = sim.at(load).position.x - 2.0;
        assert_eq!(top > 1.9, climbs, "{mass}: {top}");
        assert!(climbs || top < 1.01, "{mass}: {top}");
        assert_eq!(moved > 0.5, !climbs, "{mass}: {moved}");
    }
}

#[test]
fn a_crate_on_a_step_is_pushed_off_it_first() {
    // The second one hardly gives way.
    for (mass, friction) in [(2.0, 0.2), (18.0, 1.0)] {
        let mut sim = Sim::with_floor(12);
        sim.wall(v(4.0, 1.25, 0.0), Vec3::new(2.0, 0.25, 2.0));
        let rb = RigidBody {
            mass,
            friction,
            ..RigidBody::default()
        };
        let load = sim.cube(v(2.5, 1.9, 0.0), Vec3::splat(0.4), rb);
        let e = climber(&mut sim, v(0.5, 1.0, 0.0), 0.6);
        for i in 0..90 {
            sim.walk(e, (3.0, 0.0));
            let d = (sim.at(load).position - sim.at(e).position).as_vec3().abs();
            let deep = (Vec3::new(0.72, 1.25, 0.72) - d).to_array();
            let deep = deep.into_iter().fold(f32::MAX, f32::min);
            assert!(deep < 0.02, "{mass} {i}: {deep}");
        }
        assert!((feet(&sim, e) - 1.5).abs() < 1e-3, "{}", feet(&sim, e));
    }
}

#[test]
fn a_step_does_not_throw_what_is_on_the_head() {
    for (rise, size) in [(0.1, 0.25), (0.3, 0.5), (0.5, 0.25), (0.5, 0.5)] {
        let mut sim = Sim::with_floor(12);
        let half = Vec3::new(2.0, 0.5 * rise as f32, 2.0);
        sim.wall(v(4.0, 1.0 + 0.5 * rise, 0.0), half);
        let e = climber(&mut sim, v(1.6, 1.0, 0.0), 1.01);
        // However strong it is.
        let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
        cc.strength = 1e6;
        let half = Vec3::splat(size as f32);
        let load = sim.cube(v(1.6, 2.7 + size, 0.0), half, RigidBody::default());
        sim.run(30);
        let over = |sim: &Sim| sim.at(load).position.y - size - sim.at(e).position.y - TALL;
        let mut top = 0.0f64;
        for _ in 0..60 {
            sim.walk(e, (1.0, 0.0));
            top = top.max(over(&sim));
        }
        assert!((feet(&sim, e) - 1.0 - rise).abs() < 1e-3);
        assert!(top < 0.1 && over(&sim).abs() < 0.01, "{rise} {size}: {top}");
    }
}

#[test]
fn a_jump_against_an_edge_is_no_step() {
    let mut sim = Sim::with_floor(8);
    (-2..=2).for_each(|z| block(&mut sim, 2, 1, z));
    let e = climber(&mut sim, v(1.6, 1.0, 0.5), 1.01);
    let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
    cc.velocity.y = 3.0;
    sim.walk(e, (6.5, 0.0));
    let rise = feet(&sim, e) - 1.0;
    assert!(rise < 0.05 && !character(&sim, e).grounded, "{rise}");
}

#[test]
fn what_is_too_steep_to_stand_on_is_no_step() {
    let mut sim = Sim::with_floor(8);
    let ramp = sim.wall(v(3.0, 1.0, 0.0), Vec3::new(2.0, 0.5, 3.0));
    sim.turned(ramp, Quat::from_rotation_z(55f32.to_radians()));
    let e = climber(&mut sim, v(0.5, 1.0, 0.0), 1.01);
    for i in 0..60 {
        sim.walk(e, (6.5, 0.0));
        let (y, stepped) = (feet(&sim, e), character(&sim, e).stepped);
        assert!(y < 1.05 && stepped == 0.0, "{i}: {y} {stepped}");
    }
}

#[test]
fn a_ledge_in_front_of_a_wall_does_not_stop_who_slides_along() {
    let mut sim = Sim::with_floor(12);
    sim.wall(v(2.001, 1.5, 0.0), Vec3::new(0.001, 0.5, 9.0));
    sim.wall(v(3.002, 3.0, 0.0), Vec3::new(1.0, 2.0, 9.0));
    let e = climber(&mut sim, v(1.6, 1.0, -4.0), 1.01);
    for i in 0..60 {
        sim.walk(e, (2.0, 6.0));
        assert!((feet(&sim, e) - 1.0).abs() < 1e-3, "{i}");
    }
    assert!((sim.at(e).position.z - 2.0).abs() < 0.02);
}

#[test]
fn steps_are_the_same_far_away() {
    let walk = |far: IVec3| {
        let mut sim = Sim::default();
        for x in -8..8 {
            for z in -2..=2 {
                block(&mut sim, far.x + x, 0, far.z + z);
                if x > 1 {
                    block(&mut sim, far.x + x, 1, far.z + z);
                }
            }
        }
        let far = v(far.x as f64, 0.0, far.z as f64);
        // Something that is turned and a box, so that everything takes part.
        let turned = sim.wall(far + v(4.0, 2.1, 1.0), Vec3::new(0.7, 0.2, 0.7));
        sim.turned(turned, v2_math::Quat::from_rotation_y(0.4));
        sim.wall(far + v(5.0, 2.2, -1.0), Vec3::new(0.7, 0.2, 0.7));
        mesh(&mut sim, far + v(6.5, 2.2, 0.5), closed(HALF * 0.4));
        let e = climber(&mut sim, far + v(-1.3, 1.0, 0.31), 1.01);
        let all: Vec<_> = (0..90)
            .map(|i| {
                sim.walk(e, (6.1, 1.0 - 0.03 * i as f32));
                sim.at(e).position - far
            })
            .collect();
        all
    };
    let (here, there) = (
        walk(IVec3::ZERO),
        walk(IVec3::new(3_000_000, 0, -3_000_000)),
    );
    for (i, (a, b)) in here.iter().zip(&there).enumerate() {
        assert!((*a - *b).length() < 1e-6, "{i}: {a:?} {b:?}");
    }
    assert!(here[89].y > 2.8 && here[89].x > 5.0, "{:?}", here[89]);
}

#[test]
fn a_fall_has_a_limit() {
    let mut sim = Sim::default();
    let e = sim.player(DVec3::ZERO);
    sim.run(300);
    assert_eq!(character(&sim, e).velocity.y, -48.0);
    let before = sim.at(e).position.y;
    sim.run(60);
    assert!((sim.at(e).position.y - before + 48.0).abs() < 1e-3);
}

#[test]
fn a_step_height_without_a_meaning_is_refused() {
    let mut sim = Sim::with_floor(4);
    for wrong in [-0.1, 2.1, f32::NAN] {
        let e = climber(&mut sim, v(0.0, 1.0, 0.0), wrong);
        let before = sim.at(e).position;
        sim.walk(e, (1.0, 0.0));
        assert_eq!(sim.at(e).position, before, "{wrong}");
        let unit = TransformComponent::from_position(v(0.0, 9.0, 0.0));
        sim.world.insert(e, unit);
        sim.world.insert(e, BoxCollider::default());
        sim.world.remove::<CharacterController>(e);
    }
}
