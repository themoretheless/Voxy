//! Capsules: size, contacts with everything else, rolling and use as a part.
mod common;

use common::*;
use std::f32::consts::FRAC_PI_2;
use v2_ecs::{Entity, Parent, TransformComponent};
use v2_math::{DVec3, IVec3, Quat, Vec3};
use v2_physics::{
    BoxCollider, CapsuleCollider, Joint, JointKind, RigidBody, SphereCollider, collider_bounds,
};
use v2_world::BlockId;

fn axis(sim: &Sim, e: Entity) -> Vec3 {
    sim.at(e).rotation.rotate_vec3(Vec3::Y)
}

#[test]
fn capsule_rests_on_its_side_and_falls_over_from_its_end() {
    let mut sim = Sim::with_floor(8);
    let lying = sim.capsule(v(0.0, 2.0, -3.0), LYING, (0.3, 1.6), RigidBody::default());
    let standing = sim.capsule(
        v(0.0, 1.9, 3.0),
        Quat::IDENTITY,
        (0.3, 1.6),
        RigidBody::default(),
    );
    sim.world.get_mut::<RigidBody>(standing).unwrap().velocity.x = 0.3;
    sim.run(600);
    for e in [lying, standing] {
        let p = sim.at(e).position;
        assert!((p.y - 1.3).abs() < 0.01, "{p:?}");
        assert!(axis(&sim, e).y.abs() < 0.01, "{:?}", axis(&sim, e));
        assert!(sim.rb(e).sleeping && sim.rb(e).grounded, "{:?}", sim.rb(e));
    }
}

#[test]
fn scale_stretches_a_capsule_like_its_mesh() {
    let mut sim = Sim::default();
    let e = sim.capsule(
        v(0.0, 0.0, 0.0),
        Quat::IDENTITY,
        (0.5, 2.0),
        RigidBody::default(),
    );
    for (scale, half) in [
        (Vec3::ONE, Vec3::new(0.5, 1.0, 0.5)),
        (Vec3::splat(2.0), Vec3::new(1.0, 2.0, 1.0)),
        (Vec3::new(1.0, 3.0, 1.0), Vec3::new(0.5, 3.0, 0.5)),
        // The round section keeps the larger width, and a squashed capsule is a ball.
        (Vec3::new(1.0, 1.0, 1.5), Vec3::new(0.75, 1.0, 0.75)),
        (Vec3::new(1.0, 0.25, 1.0), Vec3::splat(0.5)),
    ] {
        sim.world.get_mut::<TransformComponent>(e).unwrap().scale = scale;
        let got = collider_bounds(&sim.world, e).unwrap().half_extents();
        assert!((got - half).length() < 1e-5, "{scale:?}: {got:?}");
    }
}

#[test]
fn capsule_rolls_across_and_slides_along() {
    let mut sim = Sim::with_floor(24);
    // The axis points along X, so it rolls along Z.
    let roll = sim.capsule(v(-6.0, 1.3, -8.0), LYING, (0.3, 1.6), RigidBody::default());
    let slide = sim.capsule(v(-8.0, 1.3, 8.0), LYING, (0.3, 1.6), RigidBody::default());
    sim.run(5);
    sim.world.get_mut::<RigidBody>(roll).unwrap().velocity.z = 4.0;
    sim.world.get_mut::<RigidBody>(slide).unwrap().velocity.x = 4.0;
    sim.run(90);
    let (rolled, slid) = (sim.rb(roll), sim.rb(slide));
    assert!(rolled.velocity.z > 1.5, "{rolled:?}");
    let slip = rolled.velocity.z - rolled.angular_velocity.x * 0.3;
    assert!(slip.abs() < 0.05, "does not roll: {rolled:?}");
    assert!(slid.velocity.length() < 0.01, "{slid:?}");
    let way = sim.at(slide).position.x + 8.0;
    // v^2 / (2 * friction * gravity)
    assert!((way - 0.67).abs() < 0.12, "{way}");
}

#[test]
fn capsules_stack_like_logs_between_posts() {
    let mut sim = Sim::with_floor(8);
    for x in [-1.32, 1.32] {
        sim.wall(v(x, 3.0, 0.0), Vec3::new(0.3, 2.0, 1.0));
    }
    let turn = Quat::from_rotation_x(FRAC_PI_2);
    let mut logs = Vec::new();
    for row in 0..4 {
        let shift = if row % 2 == 0 { 0.0 } else { 0.5 };
        for i in 0..(2 - row % 2) {
            let x = i as f64 - 0.5 + shift;
            let at = v(x, 1.5 + row as f64 * 0.87, 0.0);
            logs.push(sim.capsule(at, turn, (0.5, 3.0), RigidBody::default()));
        }
    }
    sim.run(400);
    for &log in &logs {
        assert!(axis(&sim, log).z.abs() > 0.999, "{:?}", axis(&sim, log));
        assert!(sim.rb(log).sleeping, "{:?}", sim.rb(log));
    }
    let top = sim.at(logs[5]).position;
    assert!((top.y - 4.1).abs() < 0.1 && top.z.abs() < 0.05, "{top:?}");
}

#[test]
fn boxes_and_balls_rest_on_a_static_capsule() {
    let mut sim = Sim::default();
    let bar = sim.capsule(DVec3::ZERO, LYING, (0.5, 6.0), RigidBody::default());
    sim.world.remove::<RigidBody>(bar);
    sim.world.get_mut::<CapsuleCollider>(bar).unwrap().is_static = true;
    let plank = sim.cube(
        v(-1.0, 0.7, 0.0),
        Vec3::new(0.8, 0.1, 0.8),
        RigidBody::default(),
    );
    let ball = sim.ball(v(2.0, 2.0, 0.0), 0.25, RigidBody::default());
    sim.run(120);
    let (plank, ball) = (sim.at(plank).position, sim.at(ball).position);
    assert!((plank.y - 0.6).abs() < 0.02, "{plank:?}");
    assert!((ball.y - 0.75).abs() < 0.02, "{ball:?}");
}

#[test]
fn fast_capsules_are_stopped_by_thin_walls_and_blocks() {
    for (i, turn) in [Quat::IDENTITY, LYING, Quat::from_euler_yxz(0.5, 0.7, 0.9)]
        .into_iter()
        .enumerate()
    {
        for blocks in [false, true] {
            let mut sim = Sim::default();
            if blocks {
                for y in -3..4 {
                    for z in -3..4 {
                        sim.voxels.set_block(IVec3::new(3, y, z), BlockId::STONE);
                    }
                }
            } else {
                sim.wall(v(3.0, 0.0, 0.0), Vec3::new(0.02, 4.0, 4.0));
            }
            let e = sim.capsule(v(-3.0, 0.0, 0.0), turn, (0.1, 0.8), RigidBody::default());
            let rb = RigidBody {
                velocity: Vec3::new(150.0, 0.0, 0.0),
                angular_velocity: Vec3::new(3.0, 20.0, -11.0),
                gravity_scale: 0.0,
                ..RigidBody::default()
            };
            sim.world.insert(e, rb);
            for _ in 0..60 {
                sim.run(1);
                let x = sim.at(e).position.x;
                assert!(x < 3.0, "{i} {blocks}: {x}");
            }
        }
    }
}

#[test]
fn rolling_capsule_does_not_catch_on_block_edges() {
    let mut sim = Sim::with_floor(24);
    let e = sim.capsule(v(0.4, 1.3, -20.0), LYING, (0.3, 1.6), RigidBody::default());
    sim.run(5);
    let rb = sim.world.get_mut::<RigidBody>(e).unwrap();
    (rb.velocity.z, rb.angular_velocity.x) = (6.0, 20.0);
    rb.angular_damping = 0.0;
    for i in 0..200 {
        sim.run(1);
        let (tr, rb) = (sim.at(e), sim.rb(e));
        assert!((tr.position.y - 1.3).abs() < 0.01, "{i}: {tr:?}");
        assert!(rb.velocity.y.abs() < 0.05, "{i}: {rb:?}");
        assert!(rb.velocity.z > 5.8, "{i}: {rb:?}");
    }
}

#[test]
fn capsule_is_a_part_like_any_other() {
    let mut sim = Sim::with_floor(8);
    // A sledge: two runners below a board.
    let board = sim.cube(
        v(0.0, 1.5, 0.0),
        Vec3::new(1.0, 0.1, 0.5),
        RigidBody::default(),
    );
    for z in [-0.4, 0.4] {
        let runner = sim.capsule(v(0.0, 1.2, z), LYING, (0.2, 2.0), RigidBody::default());
        sim.world.remove::<RigidBody>(runner);
        sim.world.insert(runner, Parent { entity: board });
    }
    sim.run(200);
    let tr = sim.at(board);
    assert!((tr.position.y - 1.5).abs() < 0.02, "{tr:?}");
    assert!(tr.rotation.rotate_vec3(Vec3::Y).y > 0.9999, "{tr:?}");
    assert!(sim.rb(board).sleeping);
}

#[test]
fn rays_and_characters_meet_a_capsule() {
    let mut sim = Sim::with_floor(8);
    let post = sim.capsule(
        v(2.0, 2.0, 0.0),
        Quat::IDENTITY,
        (0.4, 2.0),
        RigidBody::default(),
    );
    sim.world.remove::<RigidBody>(post);
    sim.world
        .get_mut::<CapsuleCollider>(post)
        .unwrap()
        .is_static = true;
    let (e, t) = sim.pick(v(-8.0, 2.0, 0.0), Vec3::X).unwrap();
    assert!(e == post && (t - 9.6).abs() < 1e-4, "{t}");
    // Over the round end, where a cylinder would be hit.
    assert!(sim.pick(v(-8.0, 2.95, 0.3), Vec3::X).is_none());
    let (_, t) = sim.pick(v(2.0, 9.0, 0.0), -Vec3::Y).unwrap();
    assert!((t - 6.0).abs() < 1e-4, "{t}");
    let player = sim.player(v(-1.0, 1.85, 0.0));
    for _ in 0..90 {
        sim.walk(player, (5.0, 0.0));
    }
    let x = sim.at(player).position.x;
    assert!((x - (1.6 - 0.32)).abs() < 0.01, "{x}");
}

#[test]
fn first_collider_of_an_object_counts() {
    let mut sim = Sim::with_floor(8);
    let e = sim.capsule(
        v(0.0, 3.0, 0.0),
        Quat::IDENTITY,
        (0.2, 3.0),
        RigidBody::default(),
    );
    let half_extents = Vec3::splat(0.5);
    let is_static = false;
    sim.world.insert(
        e,
        BoxCollider {
            half_extents,
            is_static,
        },
    );
    sim.run(200);
    assert!((sim.at(e).position.y - 1.5).abs() < 0.02);
}

/// Heavier turning means slower rolling: how much of a push is left once a lying capsule rolls.
fn rolling_share(radius: f32, height: f32) -> f32 {
    let half = height * 0.5 - radius;
    let whole = 3.0 * half + 2.0 * radius;
    // A cylinder and two halves of a ball, for a mass and a radius of one.
    let inertia = 0.5 * 3.0 * half / whole + 0.4 * 2.0 * radius / whole;
    1.0 / (1.0 + inertia)
}

fn free(restitution: f32, friction: f32) -> RigidBody {
    RigidBody {
        restitution,
        friction,
        angular_damping: 0.0,
        ..RigidBody::default()
    }
}

#[test]
fn only_an_upright_capsule_stands_on_its_end() {
    let mut sim = Sim::with_floor(8);
    let size = (0.3, 1.6);
    let upright = sim.capsule(v(3.0, 3.0, 0.0), Quat::IDENTITY, size, RigidBody::default());
    let tilted = Quat::from_rotation_x(1.0);
    let tilted = sim.capsule(v(0.0, 3.0, 0.0), tilted, size, RigidBody::default());
    sim.run(420);
    assert!((sim.at(upright).position.y - 1.8).abs() < 0.01);
    assert!(axis(&sim, upright).y > 0.9999);
    assert!((sim.at(tilted).position.y - 1.3).abs() < 0.01);
    assert!(axis(&sim, tilted).y.abs() < 0.01);
    for e in [upright, tilted] {
        assert!(sim.rb(e).sleeping, "{:?}", sim.rb(e));
    }
}

#[test]
fn pushed_capsule_ends_up_rolling_as_its_weight_is_spread() {
    for (radius, height) in [(0.35, 1.7), (0.25, 1.5), (0.4, 0.8)] {
        let mut sim = Sim::with_floor(32);
        let rb = RigidBody {
            velocity: Vec3::new(0.0, 0.0, 4.0),
            ..free(0.0, 0.6)
        };
        let at = v(0.0, 1.0 + radius as f64, -20.0);
        let e = sim.capsule(at, LYING, (radius, height), rb);
        sim.run(120);
        let wanted = 4.0 * rolling_share(radius, height);
        let got = sim.rb(e).velocity.z;
        assert!((got - wanted).abs() < 0.03, "{radius}: {got} {wanted}");
        sim.run(240);
        let later = sim.rb(e).velocity.z;
        assert!((later - got).abs() < 0.03, "{radius}: {got} {later}");
    }
}

#[test]
fn capsule_rolls_or_slides_down_a_slope() {
    let angle = 0.25f32;
    for friction in [0.8, 0.0] {
        let mut sim = Sim::default();
        let ramp = sim.wall(DVec3::ZERO, Vec3::new(5.0, 0.5, 40.0));
        let tilt = Quat::from_rotation_x(angle);
        sim.turned(ramp, tilt);
        let start = tilt.rotate_vec3(Vec3::new(0.0, 0.8, -30.0)).as_dvec3();
        let e = sim.capsule(start, tilt * LYING, (0.3, 1.6), free(0.0, friction));
        sim.run(90);
        let way = (sim.at(e).position - start).length() as f32;
        let share = if friction > 0.0 {
            rolling_share(0.3, 1.6)
        } else {
            1.0
        };
        let wanted = 0.5 * 20.0 * angle.sin() * share * (1.5 * 1.5);
        assert!(
            (way / wanted - 1.0).abs() < 0.03,
            "{friction}: {way} {wanted}"
        );
    }
}

#[test]
fn stacks_with_capsules_stand() {
    let mut sim = Sim::with_floor(12);
    let rb = RigidBody::default();
    let half = Vec3::splat(0.5);
    // Logs on top of each other, a box on a log, a log on a box, a ball on a log and two
    // upright ones.
    let logs = [(0.0, 1.28), (0.02, 1.82), (-0.02, 2.36)];
    let logs = logs.map(|(x, y)| sim.capsule(v(x, y, -8.0), LYING, (0.25, 1.7), rb));
    let mut all: Vec<_> = (0..3).map(|i| (logs[i], 1.25 + 0.5 * i as f64)).collect();
    all.push((sim.capsule(v(0.0, 1.35, -4.0), LYING, (0.3, 1.6), rb), 1.3));
    all.push((sim.cube(v(0.0, 2.15, -4.0), half, rb), 2.1));
    all.push((sim.cube(v(0.0, 1.55, 0.0), half, rb), 1.5));
    all.push((sim.capsule(v(0.0, 2.4, 0.0), LYING, (0.3, 1.6), rb), 2.3));
    all.push((sim.capsule(v(0.0, 1.35, 4.0), LYING, (0.3, 1.8), rb), 1.3));
    all.push((sim.ball(v(0.0, 2.1, 4.0), 0.4, rb), 2.0));
    let upright = Quat::IDENTITY;
    all.push((sim.capsule(v(0.0, 1.9, 8.0), upright, (0.3, 1.6), rb), 1.8));
    all.push((sim.capsule(v(0.0, 3.5, 8.0), upright, (0.3, 1.6), rb), 3.4));
    sim.run(480);
    for (i, &(e, y)) in all.iter().enumerate() {
        let tr = sim.at(e);
        assert!((tr.position.y - y).abs() < 0.03, "{i}: {tr:?}");
        assert!(sim.rb(e).sleeping, "{i}: {:?}", sim.rb(e));
    }
}

#[test]
fn capsule_bounces_as_told() {
    for (restitution, wanted) in [(0.8, 1.7 * 0.64), (0.0, 0.0)] {
        let mut sim = Sim::with_floor(8);
        let e = sim.capsule(v(0.0, 3.0, 0.0), LYING, (0.3, 1.6), free(restitution, 0.0));
        let (mut fell, mut top) = (false, 0.0f64);
        for _ in 0..240 {
            sim.run(1);
            let y = sim.at(e).position.y - 1.3;
            assert!(y > -0.03, "{y}");
            fell |= y < 0.05;
            if fell {
                top = top.max(y);
            }
        }
        assert!((top - wanted).abs() < 0.06, "{restitution}: {top}");
    }
}

#[test]
fn landing_on_an_edge_turns_a_capsule() {
    let mut sim = Sim::default();
    sim.wall(DVec3::ZERO, Vec3::new(0.5, 0.25, 2.0));
    let e = sim.capsule(v(0.6, 2.0, 0.0), LYING, (0.25, 1.5), free(0.0, 0.6));
    let mut spin = 0.0f32;
    for _ in 0..40 {
        sim.run(1);
        spin = spin.max(sim.rb(e).angular_velocity.length());
    }
    assert!(spin > 0.5 && axis(&sim, e).y.abs() > 0.02, "{spin}");
    assert!(sim.at(e).position.x > 0.55);
}

#[test]
fn nothing_thin_or_round_lets_a_fast_capsule_through() {
    let shot = |velocity: Vec3| RigidBody {
        velocity,
        gravity_scale: 0.0,
        ..free(0.0, 0.3)
    };
    // A thin plate, also with a spin.
    for spin in [0.0, 30.0] {
        let mut sim = Sim::default();
        sim.wall(DVec3::ZERO, Vec3::new(5.0, 0.0156, 5.0));
        let mut rb = shot(Vec3::new(2.0, -200.0, 0.0));
        rb.angular_velocity.z = spin;
        let e = sim.capsule(v(0.0, 10.0, 0.0), LYING, (0.3, 1.6), rb);
        for _ in 0..30 {
            sim.run(1);
            assert!(sim.at(e).position.y > 0.02, "{spin}: {:?}", sim.at(e));
        }
    }
    // A turned wall.
    let mut sim = Sim::default();
    let wall = sim.wall(v(4.0, 0.0, 0.0), Vec3::new(0.05, 6.0, 6.0));
    let turn = Quat::from_rotation_y(0.2);
    sim.turned(wall, turn);
    let e = sim.capsule(DVec3::ZERO, LYING, (0.3, 1.8), shot(Vec3::X * 200.0));
    for _ in 0..30 {
        sim.run(1);
        let from = (sim.at(e).position - v(4.0, 0.0, 0.0)).as_vec3();
        assert!(from.dot(turn.rotate_vec3(Vec3::X)) < 0.0, "{from:?}");
    }
    // Round things that cannot move.
    for round in [false, true] {
        let mut sim = Sim::default();
        let radius = if round {
            let e = sim.ball(DVec3::ZERO, 0.8, RigidBody::default());
            sim.world.remove::<RigidBody>(e);
            sim.world.get_mut::<SphereCollider>(e).unwrap().is_static = true;
            0.8
        } else {
            let across = Quat::from_rotation_x(FRAC_PI_2);
            let e = sim.capsule(DVec3::ZERO, across, (0.25, 1.5), RigidBody::default());
            sim.world.remove::<RigidBody>(e);
            sim.world.get_mut::<CapsuleCollider>(e).unwrap().is_static = true;
            0.25
        };
        let e = sim.capsule(v(0.0, 8.0, 0.0), LYING, (0.3, 1.6), shot(Vec3::Y * -200.0));
        for _ in 0..30 {
            sim.run(1);
            let y = sim.at(e).position.y;
            assert!(y > radius + 0.2, "{round}: {y}");
        }
    }
    // Two that fly at each other in a corridor too narrow to pass.
    for i in 0..12 {
        let mut sim = Sim::default();
        for side in [-1.0, 1.0] {
            sim.wall(v(0.0, side * 0.97, 0.0), Vec3::new(20.0, 0.5, 2.0));
            sim.wall(v(0.0, 0.0, side * 0.97), Vec3::new(20.0, 2.0, 0.5));
        }
        let turn = Quat::from_euler_yxz(i as f32, 0.7 * i as f32, 0.3);
        let speed = 50.0 + 12.0 * i as f32;
        let mut start = |x: f64, speed: f32| {
            sim.capsule(v(x, 0.0, 0.0), turn, (0.25, 0.9), shot(Vec3::X * speed))
        };
        let (a, b) = (start(-5.0, speed), start(5.0, -speed));
        for _ in 0..30 {
            sim.run(1);
            let gap = sim.at(b).position.x - sim.at(a).position.x;
            assert!(gap > 0.0, "{i}: {gap}");
        }
    }
}

#[test]
fn a_spinning_capsule_does_not_sweep_through_a_plate() {
    let mut random = random();
    for i in 0..40 {
        let mut sim = Sim::default();
        sim.wall(DVec3::ZERO, Vec3::new(30.0, 0.02, 30.0));
        let mut vec = || Vec3::new(random(), random(), random()).normalize();
        let rb = RigidBody {
            angular_velocity: vec() * 40.0,
            ..free(0.2, 0.6)
        };
        let turn = Quat::from_axis_angle(vec(), 3.0 * vec().x);
        let e = sim.capsule(v(0.0, 2.5, 0.0), turn, (0.2, 4.0), rb);
        for _ in 0..90 {
            sim.run(1);
            // The contacts of the next step bring back what is too close.
            let y = sim.at(e).position.y;
            assert!(y > 0.02, "{i}: {y}");
        }
    }
}

#[test]
fn a_slow_capsule_that_spins_fast_does_not_pass_a_thin_wall() {
    for i in 0..40 {
        let mut sim = Sim::default();
        sim.wall(DVec3::ZERO, Vec3::new(0.03, 4.0, 4.0));
        let axis = Vec3::new(0.5, 0.2, 1.0).normalize();
        let rb = RigidBody {
            velocity: Vec3::X * 1.35,
            angular_velocity: axis * (30.0 + 2.5 * i as f32),
            gravity_scale: 0.0,
            ..free(0.2, 0.6)
        };
        let e = sim.capsule(v(-1.2, 0.0, 0.0), Quat::IDENTITY, (0.05, 2.0), rb);
        for _ in 0..200 {
            sim.run(1);
            let x = sim.at(e).position.x;
            assert!(x < 0.03, "{i}: {x}");
        }
    }
}

#[test]
fn an_end_behind_a_thin_wall_comes_back() {
    for tilt in [0.0, 0.3, -0.6] {
        let mut sim = Sim::default();
        sim.wall(DVec3::ZERO, Vec3::new(0.01, 5.0, 5.0));
        let at_rest = RigidBody {
            gravity_scale: 0.0,
            ..free(0.0, 0.3)
        };
        let turn = Quat::from_rotation_z(FRAC_PI_2 + tilt);
        let e = sim.capsule(v(-0.3, 0.0, 0.0), turn, (0.1, 1.4), at_rest);
        sim.run(60);
        let reach = 0.6 * axis(&sim, e).x.abs() + 0.1;
        let x = sim.at(e).position.x as f32;
        assert!(x + reach < 0.0, "{tilt}: {x} {reach}");
    }
}

#[test]
fn the_floor_also_holds_an_end_behind_a_wall() {
    // The wall and the floor are only solid in front. Where the middle is, where the capsule
    // points to, its velocity and its spin.
    let thrown = [
        (
            v(0.228, 0.673, 0.0),
            Vec3::new(0.587, 0.575, 0.569),
            Vec3::new(6.84, -13.8, -7.45),
            Vec3::new(0.41, 3.83, 19.7),
        ),
        (
            v(0.647, 0.243, 0.0),
            Vec3::new(0.851, -0.164, -0.498),
            Vec3::new(3.99, -6.18, 19.9),
            Vec3::new(7.07, -18.9, 19.5),
        ),
    ];
    for (case, (at, dir, velocity, angular_velocity)) in thrown.into_iter().enumerate() {
        for i in 0..40 {
            let mut sim = Sim::default();
            let sheet = || ground(1, 40.0, |_, _| 0.0);
            mesh(&mut sim, DVec3::ZERO, sheet());
            let wall = mesh(&mut sim, DVec3::ZERO, sheet());
            sim.turned(wall, Quat::from_rotation_z(-FRAC_PI_2));
            let side = Vec3::Y.cross(dir);
            let turn = Quat::from_axis_angle(side.normalize(), side.length().atan2(dir.y));
            let rb = RigidBody {
                velocity: velocity * (0.96 + 0.002 * i as f32),
                angular_velocity,
                ..RigidBody::default()
            };
            let e = sim.capsule(at, turn, (0.02, 2.2), rb);
            sim.run(60);
            let low = sim.at(e).position.y as f32 - axis(&sim, e).y.abs() * 1.08;
            assert!(low > 0.0, "{case} {i}: {low}");
        }
    }
}

#[test]
fn no_part_of_the_middle_of_a_thrown_capsule_gets_into_a_wall() {
    let (radius, arm) = (0.12, 0.48);
    for wall in ["blocks", "plate", "sheet"] {
        let mut random = random();
        let mut some = || Vec3::new(random(), random(), random());
        for i in 0..400 {
            let mut sim = Sim::default();
            match wall {
                "blocks" => {
                    for at in 0..256 {
                        let at = IVec3::new(0, at / 16 - 8, at % 16 - 8);
                        sim.voxels.set_block(at, BlockId::STONE);
                    }
                }
                "plate" => {
                    let half = Vec3::new(0.05, 8.0, 8.0);
                    mesh(&mut sim, v(0.05, 0.0, 0.0), closed(half));
                }
                _ => {
                    // Only its front is solid.
                    let sheet = mesh(&mut sim, DVec3::ZERO, ground(1, 16.0, |_, _| 0.0));
                    sim.turned(sheet, LYING);
                }
            }
            let turn = Quat::from_axis_angle(some().normalize_or_zero(), 3.0);
            let rb = RigidBody {
                velocity: Vec3::X * 20.0 + some() * 6.0,
                angular_velocity: some() * 60.0,
                gravity_scale: 0.0,
                ..RigidBody::default()
            };
            let at = (some() * 0.5 - Vec3::X * 2.0).as_dvec3();
            let e = sim.capsule(at, turn, (radius, 2.0 * (arm + radius)), rb);
            for step in 0..40 {
                sim.run(1);
                let x = sim.at(e).position.x as f32;
                let ahead = axis(&sim, e).x.abs() * arm;
                let case = (wall, i, step);
                assert!(x < -0.8 * radius, "{case:?}: {x}");
                assert!(x + ahead < 0.0, "{case:?}: {x} {ahead}");
            }
        }
    }
}

#[test]
fn a_kicked_pole_stays_in_its_yard() {
    // Speed, turn of the pole and direction of the kick.
    for (speed, turn, way) in [(10.0f32, 2.2, 5.6f32), (12.0, 0.6, 3.6)] {
        for blocks in [false, true] {
            let mut sim = Sim::default();
            // The floor is at y = 0, the walls are 8 m apart.
            if blocks {
                for i in 0..16 * 11 * 16 {
                    let (x, y, z) = (i % 16 - 8, i / 16 % 11 - 3, i / 176 - 8);
                    if y < 0 || !(-4..4).contains(&x) || !(-4..4).contains(&z) {
                        let at = IVec3::new(x, y, z);
                        sim.voxels.set_block(at, BlockId::STONE);
                    }
                }
            } else {
                sim.wall(v(0.0, -1.0, 0.0), Vec3::new(20.0, 1.0, 20.0));
                for side in [-5.0, 5.0] {
                    sim.wall(v(side, 4.0, 0.0), Vec3::new(1.0, 4.0, 6.0));
                    sim.wall(v(0.0, 4.0, side), Vec3::new(6.0, 4.0, 1.0));
                }
            }
            let rb = RigidBody {
                velocity: Vec3::new(way.cos(), 0.0, way.sin()) * speed,
                ..RigidBody::default()
            };
            let turn = Quat::from_rotation_y(turn) * LYING;
            let e = sim.capsule(v(0.0, 0.1, 0.0), turn, (0.1, 2.0), rb);
            for _ in 0..600 {
                sim.run(1);
                let low = collider_bounds(&sim.world, e).unwrap().min.y;
                assert!(low > -0.03, "{blocks} {speed}: {low}");
            }
            let at = sim.at(e).position;
            let inside = at.x.abs().max(at.z.abs()) < 4.0;
            assert!(inside, "{blocks} {speed}: {at:?}");
        }
    }
}

#[test]
fn joints_and_assemblies_take_capsules() {
    // A rope holds a capsule by its middle, wherever it swings.
    let mut sim = Sim::default();
    let hook = v(0.0, 5.0, 0.0);
    let post = sim.wall(hook, Vec3::splat(0.1));
    let e = sim.capsule(v(2.0, 5.0, 0.0), LYING, (0.3, 1.6), free(0.0, 0.0));
    let joint = Joint::connect(
        &sim.world,
        e,
        Some(post),
        JointKind::Distance,
        hook,
        Vec3::Y,
    );
    sim.world.insert(e, joint.unwrap());
    let mut lowest = f64::MAX;
    for _ in 0..180 {
        sim.run(1);
        let at = sim.at(e).position;
        let rope = (at - hook).length();
        assert!((rope - 2.0).abs() < 0.02, "{rope} {at:?}");
        lowest = lowest.min(at.y);
    }
    assert!((lowest - 3.0).abs() < 0.03, "{lowest}");
    // Momentum passes on from an assembly of boxes to a capsule.
    let mut sim = Sim::default();
    let rb = RigidBody {
        velocity: Vec3::new(6.0, 0.0, 0.0),
        gravity_scale: 0.0,
        mass: 2.0,
        ..free(0.0, 0.0)
    };
    let hammer = sim.cube(v(-3.0, 0.0, 0.0), Vec3::splat(0.4), rb);
    let head = sim.collider(v(-2.2, 0.0, 0.0), Vec3::splat(0.4), false, None);
    sim.world.insert(head, Parent { entity: hammer });
    let still = RigidBody {
        velocity: Vec3::ZERO,
        mass: 1.0,
        ..rb
    };
    let e = sim.capsule(DVec3::ZERO, Quat::IDENTITY, (0.3, 1.6), still);
    sim.run(60);
    let (a, b) = (sim.rb(hammer).velocity.x, sim.rb(e).velocity.x);
    assert!((2.0 * a + b - 12.0).abs() < 1e-3, "{a} {b}");
    assert!((a - 4.0).abs() < 0.05 && (b - 4.0).abs() < 0.05, "{a} {b}");
}
