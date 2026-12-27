//! Bodies that move only in the XY plane and turn only about Z.

mod common;
use common::*;
use v2_ecs::{Entity, Parent, TransformComponent};
use v2_math::{DVec3, IVec3, Quat, Vec3};
use v2_physics::{BoxCollider, Joint, JointKind, RigidBody, SphereCollider, Trigger};
use v2_world::BlockId;

const GRAVITY: f32 = -20.0;
const FLAT: RigidBody = RigidBody {
    velocity: Vec3::ZERO,
    angular_velocity: Vec3::ZERO,
    mass: 1.0,
    gravity_scale: 1.0,
    friction: 0.6,
    restitution: 0.0,
    linear_damping: 0.0,
    angular_damping: 0.0,
    flat: true,
    grounded: false,
    sleeping: false,
    still_time: 0.0,
};

fn turn(angle: f32) -> Quat {
    Quat::from_axis_angle(Vec3::Z, angle)
}

fn angle(sim: &Sim, e: Entity) -> f32 {
    let q = sim.at(e).rotation;
    2.0 * q.z.atan2(q.w)
}

/// Floor with its surface at `y = 0`.
fn hall() -> Sim {
    let mut sim = Sim::default();
    sim.wall(v(0.0, -0.5, 0.0), Vec3::new(20.0, 0.5, 2.0));
    sim
}

/// Adds a bar with a ball at its end and returns it.
fn hammer(sim: &mut Sim, at: DVec3, rb: RigidBody) -> Entity {
    let bar = sim.cube(at, Vec3::new(0.6, 0.15, 0.2), rb);
    let head = sim.world.spawn();
    let place = TransformComponent::from_position(at + v(0.6, 0.1, 0.3));
    sim.world.insert(head, place);
    let ball = SphereCollider {
        radius: 0.3,
        is_static: false,
    };
    sim.world.insert(head, ball);
    sim.world.insert(head, Parent { entity: bar });
    bar
}

fn assert_flat(sim: &Sim, e: Entity, z: f64) {
    let (tr, rb) = (sim.at(e), sim.rb(e));
    assert_eq!(tr.position.z.to_bits(), z.to_bits(), "{tr:?}");
    assert_eq!((tr.rotation.x, tr.rotation.y), (0.0, 0.0), "{tr:?}");
    let spin = rb.angular_velocity;
    assert_eq!((spin.x, spin.y, rb.velocity.z), (0.0, 0.0, 0.0), "{rb:?}");
}

#[test]
fn flat_bodies_stay_in_their_plane() {
    // On boxes, on blocks and on a mesh whose slopes lean to all sides.
    for floor in 0..3 {
        let mut sim = Sim::default();
        match floor {
            0 => drop(sim.wall(v(0.0, -0.5, 0.0), Vec3::new(9.0, 0.5, 2.0))),
            1 => sim = Sim::with_floor(9),
            _ => {
                let hills = |x: f32, z: f32| 0.3 * (x * 1.3).sin() + 0.25 * (z * 1.7 + x).cos();
                mesh(&mut sim, v(0.0, 0.0, 0.0), ground(24, 0.75, hills));
            }
        }
        for x in [-6.5, 6.5] {
            sim.wall(v(x, 10.0, 0.0), Vec3::new(0.5, 14.0, 2.0));
        }
        let mut random = random();
        let mut all = Vec::new();
        for i in 0..40 {
            let z = 0.1 + 0.05 * random() as f64;
            let at = v(4.5 * random() as f64, 3.0 + i as f64 * 0.4, z);
            let mut rb = FLAT;
            rb.velocity = Vec3::new(random(), random(), random()) * 5.0;
            rb.angular_velocity = Vec3::new(random(), random(), random()) * 5.0;
            rb.restitution = 0.2;
            let e = match i % 4 {
                0 => sim.cube(at, Vec3::new(0.4, 0.25, 0.5), rb),
                1 => sim.ball(at, 0.3, rb),
                2 => sim.capsule(at, turn(random()), (0.2, 1.0), rb),
                _ => hammer(&mut sim, at, rb),
            };
            all.push((e, z));
        }
        for _ in 0..600 {
            sim.run(1);
            for &(e, z) in &all {
                assert_flat(&sim, e, z);
            }
        }
        for &(e, _) in &all {
            let (at, speed) = (sim.at(e).position, sim.rb(e).velocity.length());
            assert!(at.x.abs() < 6.2 && at.y > -0.5, "{floor}: {at:?}");
            assert!(speed < 1.5, "{floor}: {speed}");
        }
    }
}

#[test]
fn a_flat_box_has_the_inertia_of_a_plate() {
    let half = Vec3::new(0.8, 0.3, 0.7);
    let floating = RigidBody {
        gravity_scale: 0.0,
        mass: 2.0,
        friction: 0.0,
        ..FLAT
    };
    let moment = 2.0 * (1.6f32.powi(2) + 0.6f32.powi(2)) / 12.0;
    // A ball hits it from below, 0.5 beside its middle.
    let mut sim = Sim::default();
    let plate = sim.cube(v(0.0, 0.0, 0.0), half, floating);
    let shot = RigidBody {
        velocity: Vec3::Y * 4.0,
        mass: 0.5,
        ..floating
    };
    let ball = sim.ball(v(0.5, -0.8, 0.0), 0.2, shot);
    sim.run(30);
    let impulse = 0.5 * (4.0 - sim.rb(ball).velocity.y);
    assert!(impulse > 0.5);
    let (spin, wanted) = (sim.rb(plate).angular_velocity.z, impulse * 0.5 / moment);
    assert!((spin / wanted - 1.0).abs() < 0.01, "{spin} {wanted}");
    let speed = sim.rb(plate).velocity.y;
    assert!((speed * 2.0 / impulse - 1.0).abs() < 0.01, "{speed}");

    // Made of two halves, one of them turned about, it answers the same.
    let mut cut = Sim::default();
    let body = cut.cube(v(-0.4, 0.0, 0.0), Vec3::new(0.4, 0.3, 0.7), floating);
    let part = cut.world.spawn();
    let mut place = TransformComponent::from_position(v(0.4, 0.0, 0.0));
    place.rotation = Quat::from_axis_angle(Vec3::X, std::f32::consts::FRAC_PI_2);
    cut.world.insert(part, place);
    let half_extents = Vec3::new(0.4, 0.7, 0.3);
    let is_static = false;
    let collider = BoxCollider {
        half_extents,
        is_static,
    };
    cut.world.insert(part, collider);
    cut.world.insert(part, Parent { entity: body });
    cut.ball(v(0.5, -0.8, 0.0), 0.2, shot);
    cut.run(30);
    let same = cut.rb(body).angular_velocity.z;
    assert!((same / spin - 1.0).abs() < 0.01, "{same} {spin}");
}

#[test]
fn flat_boxes_fall_slide_and_stack() {
    let mut sim = hall();
    let boxes = [(0.0, 4.0, 0.3), (0.35, 6.0, 0.0), (-0.3, 8.0, -0.5)].map(|(x, y, a)| {
        let e = sim.cube(v(x, y, 0.0), HALF, FLAT);
        sim.turned(e, turn(a))
    });
    let tower = [0.5, 1.5, 2.5].map(|y| sim.cube(v(10.0, y, 0.0), HALF, FLAT));
    let push = RigidBody {
        velocity: Vec3::X * 5.0,
        ..FLAT
    };
    let slider = sim.cube(v(-12.0, 0.5, 0.0), HALF, push);
    sim.run(360);
    for e in boxes {
        let (y, speed) = (sim.at(e).position.y, sim.rb(e).velocity.length());
        assert!((0.4..3.0).contains(&y) && speed < 0.1, "{y} {speed}");
        let lean = (angle(&sim, e) / std::f32::consts::FRAC_PI_2).fract().abs();
        assert!(!(0.01..=0.99).contains(&lean), "{lean}");
        assert!(sim.rb(e).sleeping);
    }
    for (e, y) in tower.into_iter().zip([0.5, 1.5, 2.5]) {
        let at = sim.at(e).position;
        assert!((at.x - 10.0).abs() < 0.02 && (at.y - y).abs() < 0.03);
        assert!(sim.rb(e).sleeping);
    }
    // v^2 / (2 mu g).
    let way = sim.at(slider).position.x + 12.0;
    let wanted = 25.0 / (2.0 * 0.6 * -GRAVITY as f64);
    assert!((way / wanted - 1.0).abs() < 0.05, "{way} {wanted}");
}

#[test]
fn an_edge_makes_a_flat_box_turn() {
    for side in [-1.0f32, 1.0] {
        let mut sim = Sim::default();
        sim.wall(v(0.0, 0.0, 0.0), HALF);
        let e = sim.cube(v(0.8 * side as f64, 1.6, 0.0), HALF, FLAT);
        sim.run(40);
        let spin = sim.rb(e).angular_velocity.z * side;
        // It tips over the edge, to the outer side.
        assert!(spin < -0.5, "{spin}");
    }
}

#[test]
fn fast_flat_bodies_stop_at_thin_walls() {
    for spin in [0.0, 40.0] {
        for i in 0..20 {
            let mut sim = Sim::default();
            sim.wall(v(5.0, 0.0, 0.0), Vec3::new(0.01, 3.0, 1.0));
            // One that leans out of the plane stops them as well.
            let slanted = sim.wall(v(-5.0, 0.0, 0.0), Vec3::new(0.01, 3.0, 3.0));
            sim.turned(slanted, Quat::from_axis_angle(Vec3::Y, 0.35));
            let shot = |side: f32| RigidBody {
                velocity: Vec3::X * 60.0 * side,
                angular_velocity: Vec3::Z * spin,
                gravity_scale: 0.0,
                ..FLAT
            };
            let x = i as f64 * 0.05;
            let right = sim.cube(v(x, 0.0, 0.0), Vec3::splat(0.2), shot(1.0));
            let left = sim.ball(v(-x, 1.0, 0.0), 0.2, shot(-1.0));
            for _ in 0..30 {
                sim.run(1);
                assert!(sim.at(right).position.x < 5.0, "{spin} {i}");
                assert!(sim.at(left).position.x > -5.0, "{spin} {i}");
            }
            assert_flat(&sim, left, 0.0);
        }
    }
    // One that leans throws back in the plane, and all of it.
    let mut sim = Sim::default();
    let wall = sim.wall(v(5.0, 0.0, 0.0), Vec3::new(0.5, 3.0, 3.0));
    sim.turned(wall, Quat::from_axis_angle(Vec3::Y, 0.45));
    let bouncy = RigidBody {
        velocity: Vec3::X * 10.0,
        gravity_scale: 0.0,
        restitution: 1.0,
        ..FLAT
    };
    let ball = sim.ball(v(0.0, 0.0, 0.0), 0.3, bouncy);
    sim.run(60);
    let speed = sim.rb(ball).velocity;
    assert!((speed + Vec3::X * 10.0).length() < 0.05, "{speed:?}");
    // Sticks that whirl in planes close to each other, with and without such a wall between them.
    let mut random = random();
    for i in 0..60 {
        let mut sim = Sim::default();
        let has_wall = i % 2 == 0;
        if has_wall {
            let wall = sim.wall(v(0.0, 0.0, 0.0), Vec3::new(0.01, 5.0, 5.0));
            sim.turned(wall, Quat::from_axis_angle(Vec3::Y, 0.4));
        }
        // None of them ever gets to where these are.
        let zones = [-1.0, 1.0].map(|side| {
            let zone = sim.wall(v(0.0, 0.0, 0.65 * side), Vec3::new(9.0, 9.0, 0.4));
            sim.world.insert(zone, Trigger::default());
            zone
        });
        let sticks = [-1.0f32, 1.0].map(|side| {
            let rb = RigidBody {
                velocity: Vec3::X * -50.0 * side,
                angular_velocity: Vec3::Z * (400.0 * random()),
                gravity_scale: 0.0,
                ..FLAT
            };
            let at = v(
                (3.0 + random()) as f64 * side as f64,
                0.2 * random() as f64,
                0.04 * side as f64,
            );
            let turn = turn(3.0 * random());
            (sim.capsule(at, turn, (0.1, 1.5), rb), at.z)
        });
        for _ in 0..12 {
            sim.run(1);
            sticks.iter().for_each(|&(e, z)| assert_flat(&sim, e, z));
            for zone in zones {
                assert!(sim.world.get::<Trigger>(zone).unwrap().inside.is_empty());
            }
        }
        let [a, b] = sticks.map(|(e, _)| sim.at(e).position.x);
        assert!(!has_wall || a < 0.0 && b > 0.0, "{i}: {a} {b}");
    }
    // Two in a corridor cannot get by each other.
    let mut sim = Sim::default();
    for y in [-0.55, 0.55] {
        sim.wall(v(0.0, y, 0.0), Vec3::new(20.0, 0.25, 1.0));
    }
    let pair = [-1.0f32, 1.0].map(|side| {
        let rb = RigidBody {
            velocity: Vec3::X * -60.0 * side,
            gravity_scale: 0.0,
            ..FLAT
        };
        sim.cube(v(3.3 * side as f64, 0.0, 0.0), Vec3::splat(0.25), rb)
    });
    // Nor can two balls that lie a little beside each other.
    let balls = [-1.0f32, 1.0].map(|side| {
        let rb = RigidBody {
            velocity: Vec3::X * -60.0 * side,
            gravity_scale: 0.0,
            ..FLAT
        };
        let at = v(3.3 * side as f64, 0.0, 10.0 + 0.1 * side as f64);
        (sim.ball(at, 0.25, rb), at.z)
    });
    for _ in 0..60 {
        sim.run(1);
        let [a, b] = pair.map(|e| sim.at(e).position.x);
        assert!(a < b, "{a} {b}");
        let [a, b] = balls.map(|(e, z)| {
            assert_flat(&sim, e, z);
            sim.at(e).position.x
        });
        assert!(a < b, "{a} {b}");
    }
}

#[test]
fn flat_bodies_in_other_planes_do_not_meet() {
    let mut sim = Sim::default();
    sim.wall(v(0.0, -0.5, 0.0), Vec3::new(5.0, 0.5, 10.0));
    let near = sim.cube(v(0.0, 3.0, 0.0), HALF, FLAT);
    let far = sim.cube(v(0.0, 0.5, 5.0), HALF, FLAT);
    // This one stands right behind its way.
    let behind = sim.cube(v(0.3, 0.5, -1.0), HALF, FLAT);
    // Blocks beside the way do not stop anything either.
    sim.voxels.set_block(IVec3::new(3, 1, 0), BlockId::STONE);
    let passing = sim.cube(v(3.7, 3.0, 1.5), HALF, FLAT);
    // Two balls whose round sides hardly reach each other.
    let low = sim.ball(v(-3.0, 0.5, 3.0), 0.5, FLAT);
    let over = sim.ball(v(-3.1, 2.5, 3.8), 0.5, FLAT);
    sim.run(200);
    for (e, x, z) in [
        (near, 0.0, 0.0),
        (far, 0.0, 5.0),
        (behind, 0.3, -1.0),
        (passing, 3.7, 1.5),
        (low, -3.0, 3.0),
        (over, -3.1, 3.8),
    ] {
        let at = sim.at(e).position;
        assert!((at.y - 0.5).abs() < 0.01 && (at.x - x).abs() < 1e-3);
        assert_flat(&sim, e, z);
    }
}

/// Walls right behind the plane, which reach 2 cm into the bodies, do not even slow them down.
#[test]
fn what_lies_behind_does_not_count() {
    let mut sim = Sim::default();
    sim.wall(v(0.0, 0.0, -0.98), Vec3::new(1.0, 30.0, 0.5));
    for (x, y) in (4..7).flat_map(|x| (-30..5).map(move |y| (x, y))) {
        sim.voxels.set_block(IVec3::new(x, y, -1), BlockId::STONE);
    }
    let sheet = mesh(&mut sim, v(10.0, 0.0, -0.48), ground(8, 8.0, |_, _| 0.0));
    let upright = Quat::from_axis_angle(Vec3::X, std::f32::consts::FRAC_PI_2);
    sim.turned(sheet, upright);
    let spinning = RigidBody {
        angular_velocity: Vec3::Z * 3.0,
        ..FLAT
    };
    let free = sim.cube(v(-10.0, 0.0, 0.0), HALF, spinning);
    let others = [(0.0, 0.0), (5.5, 0.48), (20.0, 0.0)];
    let others = others.map(|(x, z)| sim.cube(v(x, 0.0, z), HALF, spinning));
    sim.run(80);
    assert!(sim.at(free).position.y < -15.0);
    for e in others {
        assert_eq!(sim.at(e).position.y, sim.at(free).position.y);
        assert_eq!(sim.at(e).rotation, sim.at(free).rotation);
    }
}

/// Friction turns spin into speed as it does with an ordinary ball.
#[test]
fn a_flat_ball_rolls_like_any_other() {
    let ends = [true, false].map(|flat| {
        let mut sim = hall();
        let spinning = RigidBody {
            angular_velocity: Vec3::Z * -40.0,
            friction: 2.0,
            flat,
            ..FLAT
        };
        let e = sim.ball(v(-15.0, 0.4, 0.0), 0.4, spinning);
        sim.run(90);
        (sim.at(e).position.x, sim.rb(e).velocity.x)
    });
    let [(x, speed), (other_x, other)] = ends;
    assert!(speed > 4.0 && (speed - other).abs() < 0.01, "{ends:?}");
    assert!((x - other_x).abs() < 0.01, "{ends:?}");
}

#[test]
fn flat_bodies_meet_blocks_and_ordinary_crates() {
    let mut sim = Sim::with_floor(12);
    sim.voxels.set_block(IVec3::new(6, 1, 0), BlockId::STONE);
    let push = RigidBody {
        velocity: Vec3::X * 8.0,
        friction: 0.1,
        mass: 3.0,
        ..FLAT
    };
    let flat = sim.cube(v(-4.0, 1.5, 0.4), HALF, push);
    // It stands a little beside, so that a hit would turn an ordinary body.
    let ordinary = sim.cube(v(0.0, 1.5, 0.7), HALF, RigidBody::default());
    sim.run(240);
    assert_flat(&sim, flat, 0.4);
    let (a, b) = (sim.at(flat).position, sim.at(ordinary).position);
    assert!((a.y - 1.5).abs() < 0.01 && a.x > -3.0, "{a:?}");
    assert!(b.x > 0.5 && b.x < 5.6, "{b:?}");
    // What comes from the side does not move a flat body, and stops at it.
    let shot = RigidBody {
        velocity: Vec3::new(0.0, 0.0, -3.0),
        ..RigidBody::default()
    };
    let before = sim.at(flat).position;
    let ball = sim.ball(before + v(0.0, 0.0, 2.0), 0.4, shot);
    sim.run(120);
    assert_flat(&sim, flat, 0.4);
    assert!(sim.at(ball).position.is_finite());

    // Neither does the ground when it goes sideways. It only takes away the hold.
    let mut sim = Sim::default();
    let belt = sim.wall(v(0.0, -0.5, 0.0), Vec3::new(5.0, 0.5, 5.0));
    let e = sim.cube(v(0.0, 0.5, 0.25), HALF, FLAT);
    for _ in 0..60 {
        let tr = sim.world.get_mut::<TransformComponent>(belt).unwrap();
        tr.position.z += 0.02;
        sim.run(1);
        assert_flat(&sim, e, 0.25);
    }
    assert!((sim.at(e).position - v(0.0, 0.5, 0.25)).length() < 0.02);
}

#[test]
fn a_flat_pendulum_and_a_flat_motor() {
    let (hub, bob) = (v(0.0, 10.0, 0.25), v(0.0, 8.0, 0.25));
    let hang = |sim: &mut Sim, rb: RigidBody, axis: Vec3| {
        let e = sim.cube(bob, Vec3::splat(0.1), rb);
        let kind = JointKind::Hinge;
        let joint = Joint::connect(&sim.world, e, None, kind, hub, axis).unwrap();
        sim.world.insert(e, joint);
        e
    };
    let mut sim = Sim::default();
    let start = RigidBody {
        velocity: Vec3::X * 0.6,
        angular_velocity: Vec3::Z * 0.3,
        ..FLAT
    };
    let e = hang(&mut sim, start, Vec3::Z);
    let (mut last, mut crossed) = (0.0, Vec::new());
    for step in 0..900 {
        sim.run(1);
        assert_flat(&sim, e, 0.25);
        let x = sim.at(e).position.x;
        if last < 0.0 && x >= 0.0 {
            crossed.push(step as f64);
        }
        last = x;
    }
    let swings = crossed.len() - 1;
    let period = (crossed[swings] - crossed[0]) / swings as f64 * DT as f64;
    // The moment of the small cube counts a little.
    let arm = 2.0 + 0.2f64.powi(2) / 6.0 / 2.0;
    let wanted = std::f64::consts::TAU * (arm / -GRAVITY as f64).sqrt();
    assert!((period / wanted - 1.0).abs() < 0.02, "{period} {wanted}");

    // A motor turns it all the way round, also when the axis is not quite straight.
    for axis in [Vec3::Z, Vec3::NEG_Z, Vec3::new(0.03, -0.02, 1.0)] {
        let mut sim = Sim::default();
        let e = hang(&mut sim, FLAT, axis);
        let joint = sim.world.get_mut::<Joint>(e).unwrap();
        (joint.motor_speed, joint.motor_torque) = (180.0, 500.0);
        sim.run(120);
        let spin = sim.rb(e).angular_velocity.z * axis.z.signum();
        assert!((spin - std::f32::consts::PI).abs() < 0.05, "{spin}");
        assert!((sim.at(e).position - hub).length() - 2.0 < 0.02);
    }

    // Around another axis it cannot turn. The hinge holds it like a string.
    let mut sim = Sim::default();
    let e = hang(&mut sim, start, Vec3::X);
    let joint = sim.world.get_mut::<Joint>(e).unwrap();
    (joint.motor_speed, joint.motor_torque) = (180.0, 500.0);
    let mut widest = 0.0f64;
    for _ in 0..300 {
        sim.run(1);
        assert_flat(&sim, e, 0.25);
        widest = widest.max(sim.at(e).position.x);
    }
    assert!((0.1..0.4).contains(&widest), "{widest}");
    // Its motor has nothing to do, so the body may fall asleep.
    let rb = sim.world.get_mut::<RigidBody>(e).unwrap();
    (rb.linear_damping, rb.angular_damping) = (5.0, 5.0);
    sim.run(300);
    assert!(sim.rb(e).sleeping);

    // Neither does it go on turning what the body hangs on.
    let mut sim = Sim::default();
    let floating = RigidBody {
        gravity_scale: 0.0,
        ..FLAT
    };
    let flat = false;
    let hub = sim.cube(v(0.0, 0.0, 0.0), HALF, RigidBody { flat, ..floating });
    let e = sim.cube(v(0.0, 2.0, 0.0), HALF, floating);
    let kind = JointKind::Hinge;
    let joint = Joint::connect(&sim.world, e, Some(hub), kind, v(0.0, 0.5, 0.0), Vec3::Z);
    let mut joint = joint.unwrap();
    (joint.motor_speed, joint.motor_torque) = (36000.0, 5.0);
    sim.world.insert(e, joint);
    sim.run(5);
    sim.world.get_mut::<Joint>(e).unwrap().axis = Vec3::X;
    sim.run(100);
    let spin = sim.rb(hub).angular_velocity;
    assert!(spin.x.abs() < 0.1 && spin.y.abs() < 0.1, "{spin:?}");
}

#[test]
fn zones_see_flat_bodies() {
    let mut sim = hall();
    let zone = sim.wall(v(0.0, 1.0, 0.0), Vec3::new(1.0, 1.0, 0.5));
    sim.world.insert(zone, Trigger::default());
    let runner = |sim: &mut Sim, x: f64, speed: f32| {
        let rb = RigidBody {
            velocity: Vec3::X * speed,
            gravity_scale: 0.0,
            ..FLAT
        };
        sim.cube(v(x, 1.0, 0.0), Vec3::splat(0.2), rb)
    };
    let slow = runner(&mut sim, -3.0, 6.0);
    // So fast that it is never inside at the end of a step.
    let fast = runner(&mut sim, -13.05, 190.0);
    let mut seen = Vec::new();
    for _ in 0..90 {
        sim.run(1);
        let zone = sim.world.get::<Trigger>(zone).unwrap();
        seen.extend(zone.entered.iter().map(|&e| (e, true)));
        seen.extend(zone.left.iter().map(|&e| (e, false)));
    }
    let of = |who: Entity| {
        let own = seen.iter().filter(|(e, _)| *e == who);
        own.map(|(_, came)| *came).collect::<Vec<_>>()
    };
    assert_eq!((of(slow), of(fast)), (vec![true, false], vec![true, false]));
}

#[test]
fn switching_flat_on_wakes_and_straightens() {
    let mut sim = hall();
    let lying = Quat::from_axis_angle(Vec3::X, std::f32::consts::FRAC_PI_2);
    let e = sim.cube(v(0.0, 0.5, 0.0), HALF, RigidBody::default());
    let tilted = sim.cube(v(4.0, 0.5, 0.0), HALF, RigidBody::default());
    sim.turned(tilted, lying);
    let floating = RigidBody {
        gravity_scale: 0.0,
        flat: false,
        ..FLAT
    };
    let free = sim.cube(v(8.0, 5.0, 0.0), HALF, floating);
    sim.run(120);
    assert!(sim.rb(free).sleeping);
    sim.world.get_mut::<RigidBody>(free).unwrap().flat = true;
    sim.run(1);
    assert!(!sim.rb(free).sleeping);
    sim.run(60);
    assert!(sim.rb(free).sleeping);
    // The game leans it. Its own pose is still the same, but the object has to follow.
    sim.turned(free, Quat::from_axis_angle(Vec3::X, 0.4));
    sim.run(1);
    assert_flat(&sim, free, 0.0);
    sim.run(60);
    assert!([e, tilted].iter().all(|&e| sim.rb(e).sleeping));
    let z = [e, tilted].map(|e| sim.at(e).position.z);
    for e in [e, tilted] {
        sim.world.get_mut::<RigidBody>(e).unwrap().flat = true;
    }
    sim.run(1);
    for (e, z) in [(e, z[0]), (tilted, z[1])] {
        assert!(!sim.rb(e).sleeping);
        assert_flat(&sim, e, z);
    }
    assert!(angle(&sim, tilted).abs() < 1e-4);
    sim.run(120);
    assert!([e, tilted].iter().all(|&e| sim.rb(e).sleeping));
    // The game leans one that sleeps.
    let lean = Quat::from_euler_yxz(0.3, 0.4, 0.2);
    sim.turned(e, lean);
    sim.run(1);
    assert_flat(&sim, e, z[0]);
    assert!(angle(&sim, e) > 0.1);
}
