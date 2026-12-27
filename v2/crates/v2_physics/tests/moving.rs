//! Statics that the game moves in every step: decks, lifts, turntables, doors and presses.
mod common;

use common::*;
use v2_ecs::{Entity, TransformComponent};
use v2_math::{DVec3, IVec3, Quat, Vec3};
use v2_physics::RigidBody;
use v2_world::BlockId;

/// A box or a mesh with the same faces.
fn mover(sim: &mut Sim, of_triangles: bool, at: DVec3, half: Vec3) -> Entity {
    match of_triangles {
        true => mesh(sim, at, closed(half)),
        false => sim.wall(at, half),
    }
}

/// Moves a static like a game does before every step.
fn go(sim: &mut Sim, e: Entity, speed: Vec3, spin: f32) {
    let tr = sim.world.get_mut::<TransformComponent>(e).unwrap();
    tr.position += (speed * DT).as_dvec3();
    tr.rotation = Quat::from_rotation_y(spin * DT) * tr.rotation;
    sim.run(1);
}

fn weighing(mass: f32) -> RigidBody {
    RigidBody {
        mass,
        ..RigidBody::default()
    }
}

#[test]
fn a_crate_that_sleeps_on_a_deck_goes_along() {
    for of_triangles in [false, true] {
        // How far it may stay behind. The faster the deck, the longer friction needs.
        for (speed, late) in [
            (Vec3::X, 0.1),
            (Vec3::X * 4.0, 0.8),
            (Vec3::Y * 2.0, 0.01),
            (Vec3::Y * 8.0, 0.02),
            (Vec3::Y * -4.0, 0.02),
        ] {
            let mut sim = Sim::default();
            let half = Vec3::new(3.0, 0.1, 3.0);
            let deck = mover(&mut sim, of_triangles, DVec3::ZERO, half);
            let e = sim.cube(v(0.0, 0.6, 0.0), HALF, RigidBody::default());
            sim.run(60);
            assert!(sim.rb(e).sleeping);
            (0..120).for_each(|_| go(&mut sim, deck, speed, 0.0));
            let off = |sim: &Sim| (sim.at(e).position - sim.at(deck).position).as_vec3();
            let at = off(&sim);
            let case = (of_triangles, speed, at);
            assert!(at.x.hypot(at.z) < late, "{case:?}");
            assert!(at.y > 0.59 && at.y < 0.605, "{case:?}");
            sim.run(120);
            assert!(sim.rb(e).sleeping && off(&sim).y > 0.599, "{case:?}");
        }
    }
}

#[test]
fn a_turntable_takes_a_crate_around() {
    for of_triangles in [false, true] {
        let mut sim = Sim::default();
        let half = Vec3::new(3.0, 0.1, 3.0);
        let table = mover(&mut sim, of_triangles, DVec3::ZERO, half);
        let e = sim.cube(v(1.0, 0.35, 0.0), HALF * 0.5, RigidBody::default());
        sim.run(60);
        (0..180).for_each(|_| go(&mut sim, table, Vec3::ZERO, 1.0));
        let back = sim.at(table).rotation.conjugate();
        let off = back.rotate_vec3(sim.at(e).position.as_vec3()) - Vec3::new(1.0, 0.35, 0.0);
        let turned = (back * sim.at(e).rotation).w.abs();
        assert!(off.length() < 0.1 && turned > 0.999, "{off:?} {turned}");
    }
}

#[test]
fn stacks_ride_on_a_lift() {
    for of_triangles in [false, true] {
        for masses in [&[1.0f32; 5][..], &[1.0, 50.0], &[100.0, 1.0, 1.0]] {
            let mut sim = Sim::default();
            let half = Vec3::new(3.0, 0.2, 3.0);
            let deck = mover(&mut sim, of_triangles, DVec3::ZERO, half);
            let place = |i: usize| 0.45 + 0.5 * i as f64;
            let all: Vec<_> = (masses.iter().enumerate())
                .map(|(i, &mass)| sim.cube(v(0.0, place(i), 0.0), HALF * 0.5, weighing(mass)))
                .collect();
            sim.run(60);
            for step in 0..120 {
                go(&mut sim, deck, Vec3::Y, 0.0);
                for (i, &e) in all.iter().enumerate() {
                    let off = sim.at(e).position - sim.at(deck).position;
                    let case = (of_triangles, masses, step, i);
                    // The start presses the stack together and lets it go again.
                    assert!((off.y - place(i)).abs() < 0.1, "{case:?}: {off:?}");
                    assert!(off.x.hypot(off.z) < 0.1, "{case:?}: {off:?}");
                }
            }
        }
    }
}

#[test]
fn a_thin_door_sweeps_a_small_crate_along() {
    for of_triangles in [false, true] {
        for speed in [1.0f32, 6.0, 20.0] {
            let mut sim = Sim::default();
            sim.wall(v(0.0, -1.0, 0.0), Vec3::new(60.0, 1.0, 5.0));
            let half = Vec3::new(0.02, 1.0, 1.0);
            let door = mover(&mut sim, of_triangles, v(-1.0, 1.0, 0.0), half);
            let e = sim.cube(v(0.0, 0.1, 0.0), HALF * 0.2, RigidBody::default());
            for _ in 0..(3.0 / speed * 60.0) as i32 {
                go(&mut sim, door, Vec3::X * speed, 0.0);
                let gap = sim.at(e).position.x - sim.at(door).position.x;
                assert!(gap > 0.1, "{of_triangles} {speed}: {gap}");
            }
        }
    }
}

#[test]
fn a_single_jump_is_no_motion() {
    // A deck that is put elsewhere does not throw what stands on it.
    for way in [Vec3::X * 0.3, Vec3::Y * 0.1, Vec3::Y * -0.1] {
        let mut sim = Sim::default();
        let deck = sim.wall(DVec3::ZERO, Vec3::new(3.0, 0.25, 3.0));
        let e = sim.cube(v(0.0, 0.75, 0.0), HALF, RigidBody::default());
        sim.run(60);
        go(&mut sim, deck, way / DT, 0.0);
        for _ in 0..120 {
            sim.run(1);
            let speed = sim.rb(e).velocity.length();
            assert!(speed < 2.0, "{way:?}: {speed}");
        }
        let at = sim.at(e).position;
        assert!(at.x.abs() < 0.01, "{way:?}: {at:?}");
        assert!((at.y - 0.75 - way.y as f64).abs() < 0.01, "{way:?}: {at:?}");
    }
}

#[test]
fn a_press_does_not_push_bodies_through_walls_or_ground() {
    let mut random = random();
    for blocks in [false, true] {
        for down in [false, true] {
            for _ in 0..6 {
                let mut sim = Sim::default();
                // Ground up to y = 0 and a wall at x = 3.
                if blocks {
                    for i in 0..16 * 10 * 8 {
                        let at = IVec3::new(i % 16 - 12, i / 16 % 10 - 1, i / 160 - 4);
                        if at.y < 0 || at.x == 3 {
                            sim.voxels.set_block(at, BlockId::STONE);
                        }
                    }
                } else {
                    sim.wall(v(3.1, 3.0, 0.0), Vec3::new(0.1, 6.0, 4.0));
                    sim.wall(v(-4.0, -0.1, 0.0), Vec3::new(8.0, 0.1, 4.0));
                }
                let all = [0.6, 1.7, 2.8].map(|y| {
                    let half = Vec3::new(random(), random(), random()) * 0.2 + HALF * 0.6;
                    let at = v(1.0 + random() as f64, y, random() as f64);
                    sim.cube(at, half, RigidBody::default())
                });
                let (at, half, speed) = match down {
                    true => (v(0.5, 6.0, 0.0), Vec3::new(2.4, 0.3, 2.5), Vec3::Y * -4.0),
                    false => (v(-2.0, 2.0, 0.0), Vec3::new(0.3, 2.0, 2.5), Vec3::X * 4.0),
                };
                let press = sim.wall(at, half);
                sim.run(60);
                // Until only a gap of 5 cm is left, and back again.
                for way in [speed, -speed] {
                    let steps = if down { 84 } else { 69 };
                    (0..steps).for_each(|_| go(&mut sim, press, way, 0.0));
                }
                sim.run(60);
                for e in all {
                    let at = sim.at(e).position;
                    assert!(at.x < 3.0 && at.y > 0.0, "{blocks} {down}: {at:?}");
                }
            }
        }
    }
}

#[test]
fn a_press_does_not_squeeze_a_body_into_a_wall() {
    for of_triangles in [false, true] {
        for is_ball in [false, true] {
            for speed in [0.5f32, 2.0] {
                let mut sim = Sim::with_floor(8);
                sim.wall(v(3.1, 3.0, 0.0), Vec3::new(0.1, 2.0, 4.0));
                let rb = RigidBody::default();
                let e = match is_ball {
                    true => sim.ball(v(2.4, 1.5, 0.0), 0.5, rb),
                    false => sim.cube(v(2.4, 1.5, 0.0), HALF, rb),
                };
                let half = Vec3::new(1.0, 1.9, 3.0);
                let press = mover(&mut sim, of_triangles, v(0.0, 3.0, 0.0), half);
                // In the end the gap is half as wide as the body.
                let steps = (1.5 / speed * 60.0) as i32;
                (0..steps).for_each(|_| go(&mut sim, press, Vec3::X * speed, 0.0));
                let x = sim.at(e).position.x;
                assert!(x < 2.502, "{of_triangles} {is_ball} {speed}: {x}");
            }
        }
    }
}

#[test]
fn nothing_creeps_outwards_on_a_turntable() {
    for of_triangles in [false, true] {
        for (spin, at) in [(1.0f32, 1.0f64), (0.5, 2.0)] {
            let mut sim = Sim::default();
            let half = Vec3::new(4.0, 0.1, 4.0);
            let table = mover(&mut sim, of_triangles, DVec3::ZERO, half);
            let e = sim.cube(v(at, 0.35, 0.0), HALF * 0.5, RigidBody::default());
            sim.run(60);
            let out = |sim: &Sim| sim.at(e).position.x.hypot(sim.at(e).position.z);
            (0..60).for_each(|_| go(&mut sim, table, Vec3::ZERO, spin));
            let first = out(&sim);
            (0..3600).for_each(|_| go(&mut sim, table, Vec3::ZERO, spin));
            let crept = out(&sim) - first;
            assert!(crept.abs() < 0.05, "{of_triangles} {spin}: {crept}");
        }
    }
}

#[test]
fn thin_things_stay_on_a_lift_that_starts_at_once() {
    for of_triangles in [false, true] {
        for thick in [0.002f32, 0.008, 0.03] {
            for speed_up in [2.0f64, 10.0, 40.0] {
                let mut sim = Sim::default();
                let half = Vec3::new(2.0, 0.05, 2.0);
                let deck = mover(&mut sim, of_triangles, v(0.0, -0.05, 0.0), half);
                let half = Vec3::new(0.05, thick * 0.5, 0.05);
                let at = v(0.137, thick as f64 * 0.5, 0.2);
                let coin = sim.cube(at, half, RigidBody::default());
                sim.run(60);
                for step in 1..=30 {
                    let time = step as f64 / 60.0;
                    let tr = sim.world.get_mut::<TransformComponent>(deck).unwrap();
                    tr.position.y = -0.05 + 0.5 * speed_up * time * time;
                    sim.run(1);
                }
                let above = sim.at(coin).position.y - sim.at(deck).position.y;
                assert!(above > 0.045, "{of_triangles} {thick} {speed_up}: {above}");
            }
        }
    }
}

#[test]
fn the_seams_of_a_moving_floor_are_not_felt() {
    // Tiles that go at 5 to 20 m/s and a crate that slides along on them.
    for case in 0..48 {
        let of_triangles = case % 2 == 1;
        let speed = [5.0f32, 10.0, 20.0][case / 2 % 3];
        let ahead = [1.0f32, 3.0][case / 6 % 2];
        let mut sim = Sim::default();
        let half = Vec3::new(0.5, 0.25, 0.5);
        let floor: Vec<_> = (0..16 * 3)
            .map(|i| v((i % 16) as f64, -0.25, (i / 16) as f64 - 1.0))
            .map(|at| mover(&mut sim, of_triangles, at, half))
            .collect();
        let rb = RigidBody {
            friction: 0.0,
            ..RigidBody::default()
        };
        let at = v(1.5 + 0.13 * (case / 12) as f64, 0.25, 0.007 * case as f64);
        let e = sim.cube(at, HALF * 0.5, rb);
        sim.run(30);
        let wanted = speed + ahead;
        sim.world.get_mut::<RigidBody>(e).unwrap().velocity = Vec3::X * wanted;
        for step in 0..150 {
            for &part in &floor {
                let tr = sim.world.get_mut::<TransformComponent>(part).unwrap();
                tr.position.x += (speed * DT) as f64;
            }
            sim.run(1);
            let (rb, y) = (sim.rb(e), sim.at(e).position.y);
            assert!(
                (rb.velocity.x - wanted).abs() < 0.05 && (y - 0.25).abs() < 0.01,
                "{case} {step} {y} {rb:?}"
            );
        }
    }
}

#[test]
fn nothing_gets_out_of_a_closed_truck() {
    let mut random = random();
    for of_triangles in [false, true] {
        let mut sim = Sim::default();
        let walls: Vec<_> = (0..6)
            .map(|side| {
                let (axis, sign) = (side / 2, side % 2);
                let mut half = [1.3f32; 3];
                let mut at = [0.0f32; 3];
                half[axis] = 0.05;
                at[axis] = if sign == 0 { -1.25 } else { 1.25 };
                let [half, at] = [half, at].map(|[x, y, z]| Vec3::new(x, y, z));
                (mover(&mut sim, of_triangles, at.as_dvec3(), half), at)
            })
            .collect();
        let load: Vec<_> = (0..24)
            .map(|i| {
                let at = Vec3::new(random(), random(), random()).as_dvec3();
                let size = 0.06 + 0.06 * random().abs();
                match i % 2 {
                    0 => sim.ball(at, size, RigidBody::default()),
                    _ => sim.cube(at, Vec3::splat(size), RigidBody::default()),
                }
            })
            .collect();
        let (mut speed, mut place, mut angle) = (Vec3::ZERO, DVec3::ZERO, 0.0f32);
        let (mut wanted, mut turn) = (Vec3::ZERO, 0.0f32);
        for step in 0..900 {
            if step % 30 == 0 {
                wanted = Vec3::new(random(), 0.0, random()) * 12.0;
                turn = random() * 1.2;
            }
            let change = wanted - speed;
            speed += change * (20.0 * DT / change.length().max(20.0 * DT));
            place += (speed * DT).as_dvec3();
            angle += turn * DT;
            let turned = Quat::from_rotation_y(angle);
            for &(wall, at) in &walls {
                let tr = sim.world.get_mut::<TransformComponent>(wall).unwrap();
                tr.position = place + turned.rotate_vec3(at).as_dvec3();
                tr.rotation = turned;
            }
            sim.run(1);
        }
        for e in load {
            let at = turned_back(angle, sim.at(e).position - place);
            let most = at.x.abs().max(at.y.abs()).max(at.z.abs());
            assert!(most < 1.25, "{of_triangles}: {at:?}");
        }
    }
}

fn turned_back(angle: f32, d: DVec3) -> Vec3 {
    Quat::from_rotation_y(-angle).rotate_vec3(d.as_vec3())
}

#[test]
fn what_sleeps_on_a_head_goes_along_however_slowly() {
    for speed in [0.02f32, 0.05, 0.079] {
        let mut sim = Sim::with_floor(4);
        let player = sim.player(v(0.0, 1.85, 0.0));
        let e = sim.cube(v(0.0, 3.0, 0.0), HALF * 0.6, weighing(20.0));
        sim.run(200);
        assert!(sim.rb(e).sleeping);
        for _ in 0..(1.0 / speed * 60.0) as usize {
            sim.walk(player, (speed, 0.0));
        }
        let off = sim.at(player).position.x - sim.at(e).position.x;
        assert!(off < 0.03 && sim.at(e).position.y > 2.9, "{speed}: {off}");
    }
}

/// Small balls and boxes in a corridor that ends at `side` on both sides.
fn loot(
    sim: &mut Sim,
    side: f64,
    count: usize,
    mut next: impl FnMut(usize) -> (DVec3, Vec3, f32),
) -> Vec<Entity> {
    sim.wall(v(0.0, -1.0, 0.0), Vec3::new(200.0, 1.0, 20.0));
    for z in [-side, side] {
        sim.wall(v(0.0, 1.0, z), Vec3::new(200.0, 1.0, 0.1));
    }
    let mut one = |i| {
        let (at, half, turn) = next(i);
        let e = match i % 3 {
            0 => sim.ball(at, half.x, RigidBody::default()),
            _ => sim.cube(at, half, RigidBody::default()),
        };
        sim.turned(e, Quat::from_rotation_y(turn))
    };
    (0..count).map(&mut one).collect()
}

#[test]
fn a_fast_blade_leaves_nothing_behind() {
    for (as_mesh, thick) in [(false, 0.05f32), (false, 0.1), (true, 0.05), (true, 0.1)] {
        let mut rnd = random();
        for run in 0..6 {
            let mut sim = Sim::default();
            let all = loot(&mut sim, 2.1, 30, |i| {
                let half = Vec3::new(rnd(), rnd(), rnd()).abs() * 0.12 + Vec3::splat(0.06);
                let z = (i / 10) as f64 - 1.0 + 0.2 * rnd() as f64;
                (v((i % 10) as f64 * 0.5 + 0.2, 0.2, z), half, rnd())
            });
            let (at, half) = (v(-2.0, 1.55, 0.0), Vec3::new(thick * 0.5, 1.5, 1.95));
            let blade = mover(&mut sim, as_mesh, at, half);
            sim.run(60);
            for _ in 0..60 {
                let tr = sim.world.get_mut::<TransformComponent>(blade).unwrap();
                tr.position.x += 20.0 / 60.0;
                sim.run(1);
            }
            let x = sim.at(blade).position.x;
            let lost = all.iter().filter(|&&e| sim.at(e).position.x < x).count();
            assert_eq!(lost, 0, "{as_mesh} {thick} run {run}");
        }
    }
}

#[test]
fn small_things_do_not_slip_through_a_fast_door() {
    let mut rnd = random();
    for run in 0..6 {
        let mut sim = Sim::default();
        let all = loot(&mut sim, 0.6, 60, |i| {
            let half = Vec3::new(rnd(), rnd(), rnd()).abs() * 0.03 + Vec3::splat(0.015);
            let x = 3.0 + 0.5 * rnd().abs() as f64;
            let at = v(x, 0.1 + 0.05 * i as f64, 0.35 * rnd() as f64);
            (at, half, rnd())
        });
        let door = sim.wall(v(-6.0, 1.01, 0.0), Vec3::new(0.025, 1.0, 0.495));
        sim.run(180);
        let mut speed = 0.0f64;
        while sim.at(door).position.x < 10.0 {
            speed = (speed + 0.4).min(12.0);
            let tr = sim.world.get_mut::<TransformComponent>(door).unwrap();
            tr.position.x += speed / 60.0;
            sim.run(1);
        }
        let x = sim.at(door).position.x;
        let lost = all.iter().filter(|&&e| sim.at(e).position.x < x).count();
        assert_eq!(lost, 0, "run {run}");
    }
}
