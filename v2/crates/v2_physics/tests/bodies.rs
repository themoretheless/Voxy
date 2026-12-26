//! Behaviour of rigid bodies that games rely on, checked over whole simulations.
mod common;

use common::*;
use v2_ecs::TransformComponent;
use v2_math::{DVec3, IVec3, Quat, Vec3};
use v2_physics::{BoxCollider, CharacterController, Physics, RigidBody};
use v2_world::BlockId;

#[test]
fn tower_stands_and_falls_asleep() {
    let mut sim = Sim::with_floor(8);
    let tower: Vec<_> = (0..10)
        .map(|i| sim.cube(v(0.3, 1.5 + i as f64, 0.2), HALF, RigidBody::default()))
        .collect();
    sim.run(300);
    for (i, &e) in tower.iter().enumerate() {
        let p = sim.at(e).position;
        // Every joint may give in a little under the load.
        let sag = v(0.3, 1.5 + i as f64, 0.2) - p;
        assert!((0.0..0.02 * (i + 1) as f64).contains(&sag.y), "{i}: {p:?}");
        assert!(sag.x.abs() < 0.02 && sag.z.abs() < 0.02, "{i}: {p:?}");
        assert!(sim.rb(e).sleeping, "{i}: {:?}", sim.rb(e));
    }
    sim.world.advance_tick();
    let tick = sim.world.tick();
    sim.run(5);
    let touched = sim.world.changed_since::<TransformComponent>(tick);
    assert!(touched.is_empty(), "sleeping bodies must not be written");
}

#[test]
fn tilted_box_falls_flat_on_a_face() {
    let mut sim = Sim::with_floor(8);
    let e = sim.cube(v(0.5, 3.0, 0.5), HALF, RigidBody::default());
    sim.world.get_mut::<TransformComponent>(e).unwrap().rotation =
        Quat::from_euler_yxz(0.4, 0.5, 0.3);
    sim.run(400);
    let tr = sim.at(e);
    assert!((tr.position.y - 1.5).abs() < 0.02, "{tr:?}");
    let up = [Vec3::X, Vec3::Y, Vec3::Z]
        .map(|a| tr.rotation.rotate_vec3(a).y.abs())
        .into_iter()
        .fold(0.0, f32::max);
    assert!(up > 0.999, "not flat: {up}");
    assert!(sim.rb(e).sleeping && sim.rb(e).grounded);
}

#[test]
fn friction_decides_whether_a_box_slides_on_a_slope() {
    let angle = 25f32.to_radians();
    let slide = |friction: f32| {
        let mut sim = Sim::default();
        let ramp = sim.wall(DVec3::ZERO, Vec3::new(20.0, 0.5, 5.0));
        let tilt = Quat::from_rotation_z(angle);
        sim.world
            .get_mut::<TransformComponent>(ramp)
            .unwrap()
            .rotation = tilt;
        let start = tilt.rotate_vec3(Vec3::new(5.0, 1.0, 0.0)).as_dvec3();
        let rb = RigidBody {
            friction,
            ..RigidBody::default()
        };
        let e = sim.cube(start, HALF, rb);
        sim.world.get_mut::<TransformComponent>(e).unwrap().rotation = tilt;
        sim.run(60);
        (sim.at(e).position - start).length() as f32
    };
    assert!(slide(0.6) < 0.02, "tan(25) is 0.47, so 0.6 has to hold");
    // One second of a = g (sin - mu cos).
    let expected = 0.5 * 20.0 * (angle.sin() - 0.2 * angle.cos());
    let got = slide(0.2);
    assert!(
        (got - expected).abs() < 0.1 * expected,
        "{got} vs {expected}"
    );
}

#[test]
fn rolling_ball_does_not_catch_on_block_edges() {
    let mut sim = Sim::with_floor(30);
    let rb = RigidBody {
        velocity: Vec3::new(6.0, 0.0, 0.7),
        angular_velocity: Vec3::new(0.7 / 0.4, 0.0, -6.0 / 0.4),
        angular_damping: 0.0,
        ..RigidBody::default()
    };
    let e = sim.ball(v(-20.0, 1.4, -5.0), 0.4, rb);
    let slab = sim.cube(
        v(-20.0, 1.25, 5.0),
        Vec3::new(0.6, 0.25, 0.4),
        RigidBody {
            velocity: Vec3::new(8.0, 0.0, 0.0),
            friction: 0.0,
            ..RigidBody::default()
        },
    );
    for _ in 0..180 {
        sim.run(1);
        assert!((sim.at(e).position.y - 1.4).abs() < 0.02, "ball hopped");
        assert!((sim.at(slab).position.y - 1.25).abs() < 0.02, "slab hopped");
    }
    assert!((sim.rb(e).velocity.x - 6.0).abs() < 0.1, "{:?}", sim.rb(e));
    assert!((sim.rb(slab).velocity.x - 8.0).abs() < 0.1);
}

#[test]
fn elastic_collision_exchanges_momentum() {
    let mut sim = Sim::default();
    let rb = |vx: f32| RigidBody {
        velocity: Vec3::new(vx, 0.0, 0.0),
        gravity_scale: 0.0,
        restitution: 1.0,
        friction: 0.0,
        ..RigidBody::default()
    };
    let a = sim.ball(v(0.0, 0.0, 0.0), 0.5, rb(5.0));
    let b = sim.ball(v(3.0, 0.0, 0.0), 0.5, rb(0.0));
    sim.run(60);
    assert!(sim.rb(a).velocity.x.abs() < 0.05, "{:?}", sim.rb(a));
    assert!((sim.rb(b).velocity.x - 5.0).abs() < 0.05, "{:?}", sim.rb(b));
}

#[test]
fn fast_bodies_do_not_pass_through_thin_walls() {
    for speed in [30.0, 90.0, 190.0] {
        for offset in 0..12 {
            let mut sim = Sim::default();
            sim.wall(v(10.0, 0.0, 0.0), Vec3::new(0.05, 5.0, 5.0));
            let rb = RigidBody {
                velocity: Vec3::new(speed, 0.0, 0.0),
                angular_velocity: Vec3::new(3.0, 20.0, 5.0),
                gravity_scale: 0.0,
                ..RigidBody::default()
            };
            let x = offset as f64 * 0.27;
            let ball = sim.ball(v(x, 2.0, 0.0), 0.1, rb);
            let cube = sim.cube(v(x, -2.0, 0.0), Vec3::splat(0.1), rb);
            sim.run(60);
            for e in [ball, cube] {
                let p = sim.at(e).position;
                assert!(p.x < 10.0, "speed {speed}, offset {offset}: {p:?}");
            }
        }
    }
}

#[test]
fn sleeping_bodies_wake_when_their_support_changes() {
    let settled = || {
        let mut sim = Sim::with_floor(8);
        let shelf = sim.wall(v(4.5, 2.0, 0.5), Vec3::new(1.0, 0.25, 1.0));
        let low = sim.cube(v(0.5, 1.5, 0.5), HALF, RigidBody::default());
        let top = sim.cube(v(0.5, 2.5, 0.5), HALF, RigidBody::default());
        let shelved = sim.cube(v(4.5, 2.75, 0.5), HALF, RigidBody::default());
        sim.run(120);
        for e in [low, top, shelved] {
            assert!(sim.rb(e).sleeping);
        }
        (sim, shelf, low, top, shelved)
    };

    let (mut sim, _, low, top, shelved) = settled();
    for (x, z) in [(-1, 0), (0, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (0, -1)] {
        sim.voxels.set_block(IVec3::new(x, 0, z), BlockId::AIR);
    }
    sim.run(30);
    assert!(sim.at(low).position.y < 0.5 && sim.at(top).position.y < 1.5);
    assert!(sim.rb(shelved).velocity == Vec3::ZERO);

    let (mut sim, shelf, _, top, shelved) = settled();
    sim.world.despawn(shelf);
    sim.run(60);
    assert!(sim.at(shelved).position.y < 2.0, "{:?}", sim.at(shelved));
    assert!(sim.rb(top).sleeping, "the other pile is not affected");

    let (mut sim, _, low, top, _) = settled();
    sim.world.despawn(low);
    sim.run(60);
    assert!(sim.at(top).position.y < 1.6);

    let (mut sim, _, low, top, _) = settled();
    sim.world.get_mut::<RigidBody>(low).unwrap().velocity = Vec3::new(9.0, 0.0, 0.0);
    sim.run(120);
    assert!(sim.at(low).position.x > 1.0);
    assert!(sim.at(top).position.y < 2.4 || sim.at(top).position.x > 1.0);
}

#[test]
fn sleep_survives_a_reload() {
    let mut sim = Sim::with_floor(4);
    let e = sim.cube(v(0.5, 1.5, 0.5), HALF, RigidBody::default());
    sim.run(120);
    sim.physics = Physics::default();
    sim.run(10);
    assert!(sim.rb(e).sleeping);
}

#[test]
fn character_pushes_a_crate_and_can_stand_on_it() {
    let mut sim = Sim::with_floor(12);
    let crate_ = sim.cube(v(2.0, 1.5, 0.5), HALF, RigidBody::default());
    let player = sim.world.spawn();
    sim.world
        .insert(player, TransformComponent::from_position(v(0.0, 1.86, 0.5)));
    sim.world.insert(player, CharacterController::default());
    sim.run(60);
    assert!(sim.rb(crate_).sleeping);
    for _ in 0..90 {
        let cc = sim.world.get_mut::<CharacterController>(player).unwrap();
        cc.velocity.x = 3.0;
        sim.run(1);
    }
    let (p, c) = (sim.at(player).position, sim.at(crate_).position);
    assert!(c.x > 3.5, "crate did not move: {c:?}");
    assert!(p.x < c.x - 0.7, "player entered the crate: {p:?} {c:?}");

    let c = sim.at(crate_).position;
    sim.world
        .get_mut::<TransformComponent>(player)
        .unwrap()
        .position = c + v(0.0, 2.5, 0.0);
    let cc = sim.world.get_mut::<CharacterController>(player).unwrap();
    cc.velocity = Vec3::ZERO;
    sim.run(90);
    let height = sim.at(player).position.y - sim.at(crate_).position.y;
    assert!((height - 1.35).abs() < 0.05, "{height}");
    assert!((sim.at(crate_).position.y - 1.5).abs() < 0.05);
}

#[test]
fn free_spin_keeps_its_energy_and_scale_changes_the_collider() {
    let mut sim = Sim::with_floor(6);
    let spin = RigidBody {
        angular_velocity: Vec3::new(0.05, 8.0, 0.05),
        gravity_scale: 0.0,
        angular_damping: 0.0,
        ..RigidBody::default()
    };
    // The middle axis is unstable, so an explicit integrator would gain energy here.
    let e = sim.cube(v(0.0, 20.0, 0.0), Vec3::new(1.0, 0.5, 0.1), spin);
    sim.run(1200);
    let w = sim.rb(e).angular_velocity.length();
    assert!((3.0..16.0).contains(&w), "{w}");

    let big = sim.cube(v(0.0, 4.0, 0.0), HALF, RigidBody::default());
    sim.world.get_mut::<TransformComponent>(big).unwrap().scale = Vec3::splat(2.0);
    sim.run(200);
    assert!((sim.at(big).position.y - 2.0).abs() < 0.02);
}

#[test]
fn far_from_the_origin_nothing_changes() {
    let drop = |base: i32| {
        let mut sim = Sim::default();
        for x in -4..4 {
            for z in -4..4 {
                let cell = IVec3::new(base + x, 0, z);
                sim.voxels.set_block(cell, BlockId::STONE);
            }
        }
        let e = sim.cube(v(base as f64 + 0.3, 3.0, 0.2), HALF, RigidBody::default());
        sim.world.get_mut::<TransformComponent>(e).unwrap().rotation =
            Quat::from_euler_yxz(0.4, 0.5, 0.3);
        sim.run(240);
        sim.at(e).position - v(base as f64, 0.0, 0.0)
    };
    assert!((drop(0) - drop(4_000_000)).length() < 0.01);
}

#[test]
fn result_does_not_depend_on_storage_order() {
    let run = |shuffle: bool| {
        let mut sim = Sim::with_floor(6);
        let mut bodies = Vec::new();
        for i in 0..40 {
            let pos = v(
                (i % 3) as f64 * 0.7,
                2.0 + i as f64 * 0.6,
                (i % 2) as f64 * 0.8,
            );
            bodies.push(sim.cube(pos, Vec3::splat(0.4), RigidBody::default()));
        }
        if shuffle {
            for &e in bodies.iter().step_by(3) {
                let c = sim.world.remove::<BoxCollider>(e).unwrap();
                sim.world.insert(e, c);
            }
        }
        sim.run(200);
        bodies.iter().map(|&e| sim.at(e)).collect::<Vec<_>>()
    };
    assert_eq!(run(false), run(true));
}

#[test]
fn body_bounces_off_a_block_ceiling() {
    let mut sim = Sim::with_floor(4);
    for x in -4..4 {
        for z in -4..4 {
            sim.voxels.set_block(IVec3::new(x, 5, z), BlockId::STONE);
        }
    }
    let rb = RigidBody {
        velocity: Vec3::new(0.0, 25.0, 0.0),
        ..RigidBody::default()
    };
    let e = sim.cube(v(0.5, 2.0, 0.5), HALF, rb);
    let mut top = 0.0f64;
    for _ in 0..200 {
        sim.run(1);
        top = top.max(sim.at(e).position.y);
    }
    assert!((4.4..4.55).contains(&top), "{top}");
    assert!((sim.at(e).position.y - 1.5).abs() < 0.02);
}

#[test]
fn sliding_along_a_wall_over_seams_is_smooth() {
    let mut sim = Sim::with_floor(24);
    for x in -22..22 {
        sim.voxels.set_block(IVec3::new(x, 1, 1), BlockId::STONE);
        if x % 3 == 0 {
            // Holes cut the merged ground into boxes that end in the middle of the path.
            sim.voxels.set_block(IVec3::new(x, 0, -1), BlockId::AIR);
        }
    }
    let rb = RigidBody {
        velocity: Vec3::new(7.0, 0.0, 0.3),
        friction: 0.0,
        ..RigidBody::default()
    };
    let slab = sim.cube(v(-18.0, 1.25, 0.45), Vec3::new(0.6, 0.25, 0.5), rb);
    for step in 0..240 {
        sim.run(1);
        let p = sim.at(slab).position;
        assert!((p.y - 1.25).abs() < 0.02, "hopped at step {step}: {p:?}");
    }
    let speed = sim.rb(slab).velocity.x;
    assert!((speed - 7.0).abs() < 0.2, "caught on a seam: {speed}");
}

#[test]
fn body_knocked_by_a_fast_one_stays_behind_a_wall() {
    for gap in [0.05, 0.3, 0.6, 1.0] {
        let mut sim = Sim::default();
        sim.wall(v(0.0, 0.0, 0.0), Vec3::new(0.05, 3.0, 3.0));
        let rb = |speed: f32, mass: f32| RigidBody {
            velocity: Vec3::new(speed, 0.0, 0.0),
            gravity_scale: 0.0,
            mass,
            ..RigidBody::default()
        };
        let target = sim.ball(v(-0.15 - gap, 0.0, 0.0), 0.1, rb(0.0, 0.2));
        sim.ball(v(-6.0, 0.0, 0.0), 0.1, rb(150.0, 5.0));
        sim.run(30);
        let p = sim.at(target).position;
        assert!(p.x < 0.0, "gap {gap}: {p:?}");
    }
}

#[test]
fn thin_bodies_do_not_hang_on_a_block_edge() {
    use v2_math::IVec3;
    use v2_world::BlockId;
    for half in [Vec3::new(0.5, 0.1, 0.1), Vec3::new(0.3, 0.02, 0.3)] {
        for i in 0..48 {
            let mut sim = Sim::default();
            for y in 0..3 {
                sim.voxels.set_block(IVec3::new(0, y, 0), BlockId::STONE);
            }
            let start = v(-0.4 + 0.15 * (i % 12) as f64, 4.0 + (i / 12) as f64, 0.29);
            let body = sim.cube(start, half, RigidBody::default());
            let mut hanging = 0;
            for step in 0..300 {
                let before = sim.at(body).position;
                sim.run(1);
                let still = sim.at(body).position == before;
                let falling = sim.rb(body).velocity.length() > 1.0;
                hanging = if still && falling { hanging + 1 } else { 0 };
                assert!(hanging < 3, "{half:?} {start:?} {step}");
            }
        }
    }
}

#[test]
fn heavy_heap_does_not_press_plates_through_the_floor() {
    for seed in [13.0, 26.0] {
        let mut sim = Sim::with_floor(6);
        let half = Vec3::new(0.3, 0.05, 0.3);
        let plates: Vec<_> = (0..60)
            .map(|i| {
                let a = i as f64 * 7.0 + seed;
                let (x, z) = (0.3 * (a * 1.7).sin(), 0.3 * (a * 2.3).cos());
                let start = v(x, 2.0 + 0.4 * i as f64, z);
                sim.cube(start, half, RigidBody::default())
            })
            .collect();
        sim.run(600);
        let lost = plates.iter().filter(|&&e| sim.at(e).position.y < 0.95);
        assert_eq!(lost.count(), 0, "{seed}");
    }
}

#[test]
fn fast_body_slides_along_a_turned_wall_it_hits() {
    let mut sim = Sim::default();
    let turn = Quat::from_axis_angle(Vec3::Z, 0.5);
    let wall = sim.wall(v(5.0, 0.0, 0.0), Vec3::new(0.05, 30.0, 3.0));
    let tr = sim.world.get_mut::<TransformComponent>(wall).unwrap();
    tr.rotation = turn;
    let fast = RigidBody {
        velocity: turn.rotate_vec3(Vec3::new(90.0, 60.0, 0.0)),
        gravity_scale: 0.0,
        friction: 0.0,
        restitution: 0.0,
        ..RigidBody::default()
    };
    let ball = sim.ball(v(0.0, 0.0, 0.0), 0.1, fast);
    for step in 1..=24 {
        sim.run(1);
        // In the frame of the wall.
        let at = (sim.at(ball).position - v(5.0, 0.0, 0.0)).as_vec3();
        let at = turn.conjugate().rotate_vec3(at);
        let along = at.y - turn.conjugate().rotate_vec3(Vec3::X * -5.0).y;
        assert!(at.x < 0.0, "{step}: {at:?}");
        assert!((along - step as f32).abs() < 0.1, "{step}: {along}");
    }
}
