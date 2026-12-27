//! Behaviour of rigid bodies that games rely on, checked over whole simulations.
mod common;

use common::*;
use v2_ecs::TransformComponent;
use v2_math::{DVec3, IVec3, Quat, Vec3};
use v2_physics::{BoxCollider, CharacterController, Joint, JointKind, Physics, RigidBody};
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
fn what_falls_flat_does_not_jump_aside() {
    let mut random = random();
    for i in 0..400 {
        // On blocks, on tiles, on a crate, on two next to each other and on a stack of three.
        let mut sim = match i % 5 {
            0 => Sim::with_floor(4),
            1 => Sim::with_tiles(3),
            _ => Sim::default(),
        };
        let thin = 1.0 / 6.0;
        let (crates, half): (&[_], _) = match i % 5 {
            2 => (&[(0.0, 0.5)], Vec3::new(1.5, 0.5, 1.5)),
            3 => (&[(-0.8, 0.5), (0.8, 0.5)], Vec3::new(0.75, 0.5, 1.5)),
            4 => (
                &[(0.0, 1.0), (0.0, 3.0), (0.0, 5.0)],
                Vec3::new(1.5, thin, 1.5),
            ),
            _ => (&[], HALF),
        };
        if !crates.is_empty() {
            sim.wall(v(0.0, -0.5, 0.0), Vec3::new(3.0, 0.5, 3.0));
        }
        for &(x, y) in crates {
            let y = if crates.len() > 2 { y * thin } else { y };
            sim.cube(v(x, y as f64, 0.0), half, RigidBody::default());
        }
        sim.run(30);
        let speed = 5.5 + random() * 4.5;
        let rb = RigidBody {
            velocity: Vec3::Y * -speed,
            restitution: if i % 2 == 0 { 0.0 } else { 0.2 },
            ..RigidBody::default()
        };
        let half = Vec3::new(random(), random(), random()) * 0.2 + Vec3::splat(0.4);
        let mut at = v(random() as f64, 0.0, random() as f64) * 0.5;
        at.y = (1.0 + half.y + random().abs() * 0.3) as f64;
        let e = sim.cube(at, half, rb);
        sim.turned(e, Quat::from_rotation_y(random() * 3.0));
        for _ in 0..60 {
            sim.run(1);
            let v = sim.rb(e).velocity;
            assert!(v.x.hypot(v.z) < 0.08 * speed, "{i}: {v:?} at {speed}");
        }
        let d = sim.at(e).position - at;
        assert!(d.x.hypot(d.z) < 0.03, "{i}: {d:?}");
    }
}

#[test]
fn what_lands_almost_flat_does_not_tip_over() {
    let mut random = random();
    for i in 0..200 {
        let mut sim = Sim::with_floor(4);
        let rb = RigidBody {
            velocity: Vec3::Y * -10.0,
            restitution: 0.0,
            ..RigidBody::default()
        };
        let half = Vec3::new(random(), random(), random()) * 0.2 + Vec3::splat(0.4);
        let height = 1.01 + half.y + random().abs() * 0.3;
        let e = sim.cube(v(0.0, height as f64, 0.0), half, rb);
        let axis = Vec3::new(random(), 0.0, random()).normalize();
        sim.turned(e, Quat::from_axis_angle(axis, 0.002));
        for _ in 0..30 {
            sim.run(1);
            let v = sim.rb(e).velocity;
            assert!(v.x.hypot(v.z) < 0.3, "{i}: {v:?}");
        }
    }
}

#[test]
fn a_crate_on_the_ground_throws_back_like_the_ground() {
    let up = |crates: usize| {
        let mut sim = Sim::with_floor(4);
        for i in 0..crates {
            sim.cube(v(0.0, 1.5 + i as f64, 0.0), HALF, RigidBody::default());
        }
        sim.run(40);
        let rb = RigidBody {
            velocity: Vec3::Y * -8.0,
            restitution: 0.6,
            ..RigidBody::default()
        };
        let ball = sim.ball(v(0.0, 1.6 + crates as f64, 0.0), 0.5, rb);
        let speeds = (0..8).map(|_| (sim.run(1), sim.rb(ball).velocity.y).1);
        speeds.fold(0.0, f32::max)
    };
    let (ground, one, two) = (up(0), up(1), up(2));
    assert!((ground - 0.6 * 8.0).abs() < 0.3, "{ground}");
    assert!((one / ground - 1.0).abs() < 0.03, "{one} {ground}");
    assert!((two / ground - 1.0).abs() < 0.3, "{two} {ground}");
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
fn a_sleeper_wakes_when_what_holds_it_changes() {
    let mut sim = Sim::default();
    let ramp = sim.wall(DVec3::ZERO, Vec3::new(8.0, 0.5, 4.0));
    sim.turned(ramp, Quat::from_axis_angle(Vec3::Z, 0.4));
    let rough = RigidBody {
        friction: 0.9,
        ..RigidBody::default()
    };
    let slope = sim.cube(v(0.0, 1.1, 0.0), HALF, rough);
    sim.turned(slope, Quat::from_axis_angle(Vec3::Z, 0.4));
    let light = RigidBody {
        gravity_scale: 0.0,
        ..RigidBody::default()
    };
    let air = sim.cube(v(20.0, 5.0, 0.0), HALF, light);
    let hung = sim.cube(v(40.0, 4.0, 0.0), HALF, RigidBody::default());
    let spring = Joint {
        kind: JointKind::Spring,
        to_world: true,
        target_anchor: v(40.0, 6.0, 0.0),
        rest_length: 1.0,
        stiffness: 20.0,
        damping: 9.0,
        ..Joint::default()
    };
    sim.world.insert(hung, spring);
    sim.run(300);
    for e in [slope, air, hung] {
        assert!(sim.rb(e).sleeping);
    }
    let (place, height) = (sim.at(slope).position, sim.at(hung).position.y);
    assert!((height - 4.0).abs() < 0.05, "{height}");
    sim.world.get_mut::<RigidBody>(slope).unwrap().friction = 0.0;
    sim.world.get_mut::<RigidBody>(air).unwrap().gravity_scale = 1.0;
    sim.world.get_mut::<RigidBody>(hung).unwrap().mass = 2.0;
    sim.run(30);
    assert!((sim.at(slope).position - place).length() > 0.5);
    assert!(sim.at(air).position.y < 4.0);
    sim.run(270);
    let height = sim.at(hung).position.y;
    assert!((height - 3.0).abs() < 0.05, "{height}");
}

#[test]
fn a_mirrored_object_is_as_solid_as_the_original() {
    let mut sim = Sim::with_floor(8);
    let rb = RigidBody::default();
    let cube = sim.cube(v(-4.0, 3.0, 0.0), HALF, rb);
    let ball = sim.ball(v(0.0, 3.0, 0.0), 0.5, rb);
    let capsule = sim.capsule(v(4.0, 3.0, 0.0), LYING, (0.5, 2.0), rb);
    for e in [cube, ball, capsule] {
        let tr = sim.world.get_mut::<TransformComponent>(e).unwrap();
        tr.scale = -Vec3::ONE;
    }
    sim.run(180);
    for e in [cube, ball, capsule] {
        let height = sim.at(e).position.y;
        assert!((height - 1.5).abs() < 0.01, "{height}");
    }
}

#[test]
fn what_is_scaled_to_nothing_touches_nothing() {
    for flat in [Vec3::new(1.0, 0.0, 1.0), Vec3::ZERO] {
        let mut sim = Sim::with_floor(8);
        let rb = RigidBody::default();
        let shelf = sim.wall(v(0.0, 2.0, 0.0), Vec3::new(2.0, 0.5, 2.0));
        let ghost = sim.cube(v(0.0, 1.5, 0.0), HALF, rb);
        for e in [shelf, ghost] {
            sim.world.get_mut::<TransformComponent>(e).unwrap().scale = flat;
        }
        let e = sim.cube(v(0.0, 4.0, 0.0), HALF, rb);
        sim.run(120);
        let at = sim.at(e).position;
        assert!((at - v(0.0, 1.5, 0.0)).length() < 0.01, "{flat:?}: {at:?}");
    }
}

#[test]
fn what_only_trembles_is_at_rest() {
    let mut sim = Sim::default();
    let floating = RigidBody {
        gravity_scale: 0.0,
        ..RigidBody::default()
    };
    let e = sim.cube(DVec3::ZERO, HALF, floating);
    let mut slept = false;
    for i in 0..60 {
        let rb = sim.world.get_mut::<RigidBody>(e).unwrap();
        rb.velocity = Vec3::X * if i % 2 == 0 { 0.2 } else { -0.2 };
        sim.run(1);
        slept |= sim.rb(e).sleeping;
    }
    assert!(slept);
}

#[test]
fn a_body_with_impossible_numbers_leaves_the_others_alone() {
    let plain = RigidBody::default();
    let nan = Vec3::splat(f32::NAN);
    let masses = [0.0, 1e-40, 1.2e-38, 1e-30, 1e30, f32::MAX, f32::INFINITY];
    let mut odd = masses.map(|mass| RigidBody { mass, ..plain }).to_vec();
    odd.push(RigidBody {
        velocity: nan,
        ..plain
    });
    odd.push(RigidBody {
        angular_velocity: nan,
        ..plain
    });
    for (i, rb) in odd.into_iter().enumerate() {
        let mut sim = Sim::with_floor(8);
        let all = [-3.0, 0.0, 3.0].map(|x| sim.cube(v(x, 1.5, 0.0), HALF, plain));
        sim.cube(v(0.0, 2.4, 0.0), HALF, rb);
        sim.run(120);
        for e in all {
            assert!((sim.at(e).position.y - 1.5).abs() < 0.01, "{i}");
        }
    }
    // The same goes for its size. What has none cannot be touched.
    let mut odd = [f32::NAN, f32::INFINITY, 0.0, -0.5]
        .map(|y| Vec3::new(0.5, y, 0.5))
        .to_vec();
    odd.push(Vec3::splat(1e-25));
    for odd in odd {
        let mut sim = Sim::with_floor(8);
        let e = sim.cube(v(0.0, 1.5, 0.0), HALF, plain);
        for is_static in [false, true] {
            sim.collider(v(0.3, 2.4, 0.0), odd, is_static, Some(plain));
        }
        sim.run(60);
        assert!((sim.at(e).position.y - 1.5).abs() < 0.01, "{odd:?}");
    }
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
    let player = sim.player(v(0.0, 1.86, 0.5));
    sim.run(60);
    assert!(sim.rb(crate_).sleeping);
    for _ in 0..90 {
        sim.walk(player, (3.0, 0.0));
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
fn free_spin_keeps_its_energy_and_momentum() {
    for speed in [2.0, 8.0, 60.0, 150.0] {
        let mut sim = Sim::default();
        let half = Vec3::new(1.0, 0.5, 0.1);
        let rb = RigidBody {
            // The middle axis is unstable, so the body keeps tumbling.
            angular_velocity: Vec3::new(0.01, 1.0, 0.01) * speed,
            gravity_scale: 0.0,
            angular_damping: 0.0,
            ..RigidBody::default()
        };
        let e = sim.cube(v(0.0, 0.0, 0.0), half, rb);
        let state = |sim: &Sim| {
            let (rot, sq) = (sim.at(e).rotation, half * half);
            let w = rot.conjugate().rotate_vec3(sim.rb(e).angular_velocity);
            let l = w * Vec3::new(sq.y + sq.z, sq.x + sq.z, sq.x + sq.y);
            (w.dot(l), rot.rotate_vec3(l))
        };
        let (energy, momentum) = state(&sim);
        for _ in 0..20 {
            sim.run(60);
            let (e, l) = state(&sim);
            assert!((e / energy - 1.0).abs() < 0.01, "{speed}: {e} {energy}");
            let same = l.normalize().dot(momentum.normalize());
            assert!(same > 0.9999, "{speed}: {l:?} {momentum:?}");
        }
        let size = state(&sim).1.length() / momentum.length();
        assert!(speed > 10.0 || (size - 1.0).abs() < 0.02, "{size}");
    }
}

#[test]
fn a_tumbling_stick_keeps_its_momentum() {
    for half in [
        Vec3::new(0.1, 0.5, 0.1),
        Vec3::new(0.1, 0.2, 0.3),
        Vec3::new(0.1, 0.5, 1.0),
    ] {
        for speed in [10.0, 20.0, 40.0] {
            let mut sim = Sim::default();
            let rb = RigidBody {
                angular_velocity: Vec3::new(0.7, 0.5, 0.5) * speed,
                gravity_scale: 0.0,
                angular_damping: 0.0,
                ..RigidBody::default()
            };
            let e = sim.cube(DVec3::ZERO, half, rb);
            let momentum = |sim: &Sim| {
                let sq = half * half;
                let turn = sim.at(e).rotation.conjugate();
                let w = turn.rotate_vec3(sim.rb(e).angular_velocity);
                (w * Vec3::new(sq.y + sq.z, sq.x + sq.z, sq.x + sq.y)).length()
            };
            let start = momentum(&sim);
            sim.run(600);
            let share = momentum(&sim) / start;
            let most = if speed > 30.0 { 0.1 } else { 0.01 };
            assert!((share - 1.0).abs() < most, "{half:?} {speed}: {share}");
        }
    }
}

#[test]
fn a_full_bounce_adds_no_energy() {
    let mut random = random();
    for half in [HALF * 0.8, Vec3::new(0.8, 0.1, 0.2)] {
        for i in 0..80 {
            let mut sim = Sim::default();
            sim.wall(v(0.0, -5.0, 0.0), Vec3::new(200.0, 5.0, 200.0));
            let mut any = || Vec3::new(random(), random(), random());
            let (way, spin) = (any(), any() * 9.0);
            let way = Vec3::new(way.x, -0.3 - way.y.abs(), way.z).normalize();
            let rb = RigidBody {
                velocity: way * 30.0,
                angular_velocity: spin,
                restitution: 1.0,
                friction: 0.0,
                gravity_scale: 0.0,
                angular_damping: 0.0,
                ..RigidBody::default()
            };
            let e = sim.cube(v(0.0, 3.0, 0.0), half, rb);
            sim.turned(e, any_turn(&mut random));
            let energy = |sim: &Sim| {
                let (sq, rb) = (half * half / 3.0, sim.rb(e));
                let turn = sim.at(e).rotation.conjugate();
                let w = turn.rotate_vec3(rb.angular_velocity);
                let inertia = Vec3::new(sq.y + sq.z, sq.x + sq.z, sq.x + sq.y);
                rb.velocity.length_sq() + (w * w).dot(inertia)
            };
            let before = energy(&sim);
            while sim.at(e).position.y < 3.5 {
                sim.run(1);
            }
            let share = energy(&sim) / before;
            assert!(share < 1.01, "{half:?} {i}: {share}");
        }
    }
}

#[test]
fn a_fast_ball_stops_at_the_surface_of_blocks() {
    for (start, speed) in [3.0f32, 6.0, 10.0, 20.0, 30.0].into_iter().enumerate() {
        for step in 0..10 {
            let mut sim = Sim::default();
            for i in 0..8 * 8 {
                let at = IVec3::new(0, i % 8, i / 8 - 4);
                sim.voxels.set_block(at, BlockId::STONE);
            }
            let rb = RigidBody {
                velocity: Vec3::X * speed,
                gravity_scale: 0.0,
                restitution: 0.6,
                ..RigidBody::default()
            };
            // Every start meets the wall at another moment of the step.
            let way = 1.0 + 0.0017 * (start + step) as f64 * speed as f64;
            let e = sim.ball(v(-0.25 - way, 4.3, 0.2), 0.25, rb);
            for _ in 0..60 {
                sim.run(1);
                let deep = sim.at(e).position.x + 0.25;
                assert!(deep < 1e-3, "{speed} {step}: {deep}");
            }
            let back = -sim.rb(e).velocity.x / speed;
            assert!((back - 0.6).abs() < 1e-3, "{speed} {step}: {back}");
        }
    }
}

#[test]
fn absurd_speeds_are_cut_down() {
    let mut sim = Sim::with_floor(6);
    let rb = RigidBody {
        velocity: Vec3::new(1e7, 3e6, 0.0),
        angular_velocity: Vec3::new(1e6, 2e8, 0.0),
        gravity_scale: 0.0,
        ..RigidBody::default()
    };
    let e = sim.cube(v(0.0, 5.0, 0.0), HALF, rb);
    sim.run(60);
    let rb = sim.rb(e);
    assert!(rb.velocity.length() < 201.0 && rb.angular_velocity.length() < 401.0);
    assert!((sim.at(e).position - v(0.0, 5.0, 0.0)).length() < 201.0);
    // The same goes for speed that is gained within a step.
    let rb = RigidBody {
        gravity_scale: -1e6,
        ..RigidBody::default()
    };
    let e = sim.cube(v(0.0, 9.0, 0.0), HALF, rb);
    sim.run(60);
    assert!(sim.rb(e).velocity.length() < 201.0);
    assert!(sim.at(e).position.y < 9.0 + 201.0);
}

#[test]
fn scale_changes_the_collider() {
    let mut sim = Sim::with_floor(6);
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
        let start = v(base as f64 + 0.3, 3.0, 0.2);
        let first = sim.cube(start, HALF, RigidBody::default());
        sim.turned(first, Quat::from_euler_yxz(0.4, 0.5, 0.3));
        sim.run(240);
        let thrown = RigidBody {
            velocity: Vec3::X * 8.0,
            ..RigidBody::default()
        };
        let beside = sim.at(first).position - v(2.0, 0.0, 0.1);
        let second = sim.cube(beside, HALF, thrown);
        sim.run(120);
        [first, second].map(|e| sim.at(e).position - start)
    };
    let (near, far) = (drop(0), drop(4_000_000));
    for (a, b) in near.into_iter().zip(far) {
        assert!((a - b).length() < 0.01, "{near:?} {far:?}");
    }
    assert!(near[0].x > 0.1, "{near:?}");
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

#[test]
fn slightly_twisted_stacks_come_to_rest_quickly() {
    for count in [3, 5, 8] {
        for turn in [0.0f32, 0.05, 0.3, std::f32::consts::FRAC_PI_4] {
            let mut sim = Sim::with_floor(8);
            let stack: Vec<_> = (0..count)
                .map(|i| {
                    let e = sim.cube(v(0.3, 1.5 + i as f64, 0.2), HALF, RigidBody::default());
                    sim.turned(e, Quat::from_rotation_y(turn * i as f32))
                })
                .collect();
            sim.run(120);
            for (i, &e) in stack.iter().enumerate() {
                assert!(sim.rb(e).sleeping, "{count} {turn} {i}: {:?}", sim.rb(e));
                let p = sim.at(e).position;
                assert!((p.y - 1.5 - i as f64).abs() < 0.02 * (i + 1) as f64);
            }
        }
    }
}

/// Four walls along X that leave no room for two bodies side by side.
fn corridor() -> Sim {
    let mut sim = Sim::default();
    for side in [-1.0, 1.0] {
        sim.wall(v(0.0, side * 0.97, 0.0), Vec3::new(20.0, 0.5, 2.0));
        sim.wall(v(0.0, 0.0, side * 0.97), Vec3::new(20.0, 2.0, 0.5));
    }
    sim
}

#[test]
fn crates_that_keep_each_other_off_stay_in_a_room_of_thin_walls() {
    let mut random = random();
    let mut some = |size: f32| Vec3::new(random(), random(), random()) * size;
    for run in 0..12 {
        let mut sim = Sim::default();
        for (axis, side) in [Vec3::X, Vec3::Y, Vec3::Z]
            .into_iter()
            .flat_map(|a| [(a, 1.0), (a, -1.0)])
        {
            let half = Vec3::splat(2.02) - axis * 2.0;
            sim.wall((axis * (2.0 * side)).as_dvec3(), half);
        }
        let mut all = Vec::new();
        for i in 0..14 {
            let cell = Vec3::new((i % 3) as f32, (i / 3 % 3) as f32, (i / 9) as f32);
            let rb = RigidBody {
                mass: [0.1, 1.0, 30.0][i % 3],
                velocity: some(1.0).normalize_or_zero() * 40.0,
                gravity_scale: 0.0,
                restitution: 1.0,
                friction: 0.0,
                ..RigidBody::default()
            };
            let at = (cell - Vec3::ONE) * 1.2 + some(0.2);
            let half = Vec3::splat(0.15 + some(0.1).x);
            all.push(sim.cube(at.as_dvec3(), half, rb));
        }
        for step in 0..180 {
            sim.run(1);
            for &e in &all {
                let p = sim.at(e).position.as_vec3().abs();
                assert!(p.x.max(p.y).max(p.z) < 2.0, "{run} {step}: {p:?}");
            }
        }
    }
}

#[test]
fn a_ball_that_got_into_a_crate_still_rolls_on() {
    let mut sim = Sim::with_floor(6);
    let heavy = RigidBody {
        mass: 1000.0,
        ..RigidBody::default()
    };
    let block = sim.cube(v(0.0, 1.2, 0.0), Vec3::splat(0.2), heavy);
    let rolling = RigidBody {
        velocity: Vec3::new(6.0, 0.0, 0.0),
        ..RigidBody::default()
    };
    let ball = sim.ball(v(-0.15, 1.5, 0.0), 0.15, rolling);
    sim.run(6);
    let at = sim.at(ball).position;
    assert!(at.x > 0.2 && at.y > 1.5, "{at:?}");
    assert!((sim.at(block).position - v(0.0, 1.2, 0.0)).length() < 0.01);
}

#[test]
fn fast_bodies_do_not_swap_places_in_a_corridor() {
    for speed in [25.0f32, 50.0, 100.0, 200.0] {
        for i in 0..40 {
            let mut sim = corridor();
            let mut start = |side: f32| {
                let rb = RigidBody {
                    velocity: Vec3::X * (-side * speed),
                    gravity_scale: 0.0,
                    ..RigidBody::default()
                };
                let far = side as f64 * (3.0 + (i % 7) as f64 * 0.13);
                let e = sim.cube(v(far, 0.0, 0.0), Vec3::splat(0.26), rb);
                let turn = (1.0 + 0.3 * side) * i as f32;
                sim.turned(e, Quat::from_euler_yxz(turn, 0.7 * turn, 0.3 * turn))
            };
            let (a, b) = (start(-1.0), start(1.0));
            for _ in 0..40 {
                sim.run(1);
                let gap = sim.at(b).position.x - sim.at(a).position.x;
                assert!(gap > 0.0, "{speed} {i}: {gap}");
            }
        }
    }
}

#[test]
fn a_row_of_fast_bodies_keeps_its_order() {
    let mut random = random();
    for i in 0..60 {
        let mut sim = corridor();
        let mut row = Vec::new();
        for k in 0..6 {
            // Three from each side meet in the middle.
            let x = (k as f32 - 2.5) * 1.2 + 0.2 * random();
            let rb = RigidBody {
                velocity: Vec3::X * (-x.signum() * (160.0 + 40.0 * random())),
                gravity_scale: 0.0,
                ..RigidBody::default()
            };
            let e = sim.cube(v(x as f64, 0.0, 0.0), Vec3::splat(0.26), rb);
            row.push(sim.turned(e, any_turn(&mut random)));
        }
        for step in 0..30 {
            sim.run(1);
            let x: Vec<_> = row.iter().map(|&e| sim.at(e).position.x).collect();
            assert!(x.is_sorted(), "{i} {step}: {x:?}");
        }
    }
}

#[test]
fn a_fast_body_does_not_miss_a_thin_post() {
    for speed in [40.0f32, 90.0] {
        for i in 0..20 {
            let mut sim = Sim::default();
            sim.wall(DVec3::ZERO, Vec3::new(0.05, 3.0, 0.05));
            let rb = RigidBody {
                velocity: Vec3::X * speed,
                gravity_scale: 0.0,
                ..RigidBody::default()
            };
            // It arrives at any time of a step and is hit beside its middle.
            let way = 3.0 + speed / 60.0 * i as f32 / 20.0;
            let e = sim.cube(v(-way as f64, 0.0, 0.15), Vec3::splat(0.2), rb);
            sim.run(20);
            let spin = sim.rb(e).angular_velocity.length();
            assert!(spin > 0.5, "{speed} {i}: {spin}");
        }
    }
}

#[test]
fn a_fast_ball_does_not_leave_a_narrow_wedge_through_its_tip() {
    let mut random = random();
    for i in 0..300 {
        // Two plates that meet at the origin and open to the right.
        let slope = 0.15 + 0.1 * random();
        let mut sim = Sim::default();
        let inwards = [1.0, -1.0].map(|side| {
            let turn = Quat::from_rotation_z(-side * slope);
            let normal = turn.rotate_vec3(Vec3::Y * side);
            let middle = turn.rotate_vec3(Vec3::X * 4.0) - normal * 0.05;
            let plate = sim.wall(middle.as_dvec3(), Vec3::new(4.0, 0.05, 40.0));
            sim.turned(plate, turn);
            normal
        });
        let from = Vec3::new(6.0, random() * 0.3, random());
        let to = Vec3::new(0.0, random() * 0.3, random());
        let rb = RigidBody {
            velocity: (to - from).normalize() * (110.0 + 90.0 * random()),
            gravity_scale: 0.0,
            ..RigidBody::default()
        };
        let e = sim.ball(from.as_dvec3(), 0.1, rb);
        let depth = |sim: &Sim| {
            let at = sim.at(e).position.as_vec3();
            at.dot(inwards[0]).min(at.dot(inwards[1]))
        };
        // It may get stuck between the plates, but its middle does not get behind them.
        for step in 0..60 {
            sim.run(1);
            assert!(depth(&sim) > 0.01, "{i} {step}: {:?}", sim.at(e).position);
        }
    }
}

/// A direction and an angle that differ for every call.
fn any_turn(random: &mut impl FnMut() -> f32) -> Quat {
    let axis = Vec3::new(random(), random(), random()).normalize_or_zero();
    Quat::from_axis_angle(axis, random() * 3.1)
}

#[test]
fn a_body_jammed_between_walls_lies_still() {
    let mut random = random();
    for i in 0..40 {
        let mut sim = Sim::default();
        sim.wall(v(0.0, -3.5, 0.0), Vec3::new(30.0, 0.5, 30.0));
        for _ in 0..8 {
            let at = v(random() as f64, random() as f64, random() as f64);
            let half = Vec3::new(random(), random(), random()) * 0.4 + Vec3::splat(0.6);
            let wall = sim.wall(at, half);
            sim.turned(wall, any_turn(&mut random));
        }
        let half = Vec3::new(random(), random(), random()) * 0.2 + Vec3::splat(0.4);
        let e = sim.cube(DVec3::ZERO, half, RigidBody::default());
        sim.turned(e, any_turn(&mut random));
        for step in 0..600 {
            sim.run(1);
            let speed = sim.rb(e).velocity.length();
            assert!(speed < 15.0, "{i} {step}: shot out with {speed}");
        }
        assert!(sim.rb(e).sleeping, "{i}: {:?}", sim.rb(e));
    }
}

#[test]
fn a_heavy_hit_does_not_drive_a_light_box_through_the_blocks() {
    let mut random = random();
    for speed in [14.0f32, 30.0, 150.0] {
        for i in 0..100 {
            let mut sim = Sim::with_floor(40);
            let at = v(random() as f64, 1.6, random() as f64);
            let half = Vec3::new(random(), random(), random()) * 0.15 + Vec3::splat(0.35);
            let e = sim.cube(at, half, RigidBody::default());
            sim.turned(e, any_turn(&mut random));
            let rb = RigidBody {
                mass: 6.0,
                velocity: Vec3::new(0.0, -speed, 0.0),
                ..RigidBody::default()
            };
            sim.ball(at + v(0.4 * random() as f64, 1.2, 0.3), 0.3, rb);
            sim.run(120);
            let at = sim.at(e).position;
            // Some fly away over the edge of the ground.
            let above = at.x.abs().max(at.z.abs()) < 40.0;
            assert!(!above || at.y > 1.15, "{speed} {i}: {at:?}");
        }
    }
}

#[test]
fn a_body_inside_the_ground_comes_out_slowly() {
    let mut random = random();
    let mut held = 0;
    for i in 0..200 {
        let mut sim = Sim::default();
        for x in -6i32..6 {
            for z in -6i32..6 {
                let hill = (x + z).rem_euclid(5) == 0;
                for y in 0..3 + hill as i32 {
                    sim.voxels.set_block(IVec3::new(x, y, z), BlockId::STONE);
                }
            }
        }
        let at = v(
            random() as f64 * 3.0,
            2.7 + 0.3 * random() as f64,
            random() as f64 * 3.0,
        );
        let turn = any_turn(&mut random);
        let rb = RigidBody::default();
        let e = match i % 3 {
            0 => sim.cube(at, Vec3::new(0.3, 0.4, 0.5), rb),
            1 => sim.ball(at, 0.4, rb),
            _ => sim.capsule(at, turn, (0.25, 1.4), rb),
        };
        sim.turned(e, turn);
        for _ in 0..180 {
            sim.run(1);
            let speed = sim.rb(e).velocity.length();
            assert!(speed < 15.0, "{i}: shot out with {speed}");
        }
        let at = sim.at(e).position;
        assert!(at.y > 2.0, "{i} fell through the ground: {at:?}");
        held += sim.voxels.is_solid(at.floor()) as i32;
    }
    // Between two hills a body can stay stuck.
    assert!(held < 20, "{held}");
}

#[test]
fn a_body_deep_in_the_ground_does_not_leave_it_at_the_bottom() {
    let mut random = random();
    for i in 0..60 {
        // The ground is 3 m thick, with nothing below it.
        let mut sim = Sim::default();
        for at in 0..10 * 10 * 3 {
            let at = IVec3::new(at % 10 - 5, at / 100, at / 10 % 10 - 5);
            sim.voxels.set_block(at, BlockId::STONE);
        }
        let at = v(
            random() as f64,
            1.7 + 0.8 * random() as f64,
            random() as f64,
        );
        let e = match i % 2 {
            0 => sim.cube(at, Vec3::new(0.3, 0.4, 0.5), RigidBody::default()),
            _ => sim.capsule(at, Quat::IDENTITY, (0.25, 1.4), RigidBody::default()),
        };
        sim.turned(e, any_turn(&mut random));
        sim.run(300);
        let at = sim.at(e).position;
        assert!(at.y > 3.0, "{i}: {at:?}");
    }
}

#[test]
fn blocks_put_over_a_sleeping_crate_do_not_drive_it_out_of_the_world() {
    for layers in [1, 2, 3, 6] {
        let mut sim = Sim::default();
        let fill = |sim: &mut Sim, half: i32, ys: std::ops::Range<i32>| {
            for i in 0..4 * half * half {
                let (x, z) = (i % (2 * half) - half, i / (2 * half) - half);
                for y in ys.clone() {
                    sim.voxels.set_block(IVec3::new(x, y, z), BlockId::STONE);
                }
            }
        };
        fill(&mut sim, 8, -3..1);
        let e = sim.cube(v(0.5, 1.4, 0.5), HALF * 0.8, RigidBody::default());
        sim.run(90);
        assert!(sim.rb(e).sleeping);
        fill(&mut sim, 4, 1..1 + layers);
        for _ in 0..300 {
            sim.run(1);
            let (y, speed) = (sim.at(e).position.y, sim.rb(e).velocity.length());
            assert!(y > 1.3 && speed < 5.0, "{layers}: {y} {speed}");
        }
    }
}

#[test]
fn a_heavy_load_does_not_press_a_light_box_into_the_ground() {
    let boxed = |sim: &mut Sim, y: f64, mass: f32| {
        let rb = RigidBody {
            mass,
            ..RigidBody::default()
        };
        sim.cube(v(0.3, y, 0.3), HALF, rb)
    };
    // The light one starts on the ground or in it, and comes out in spite of the load.
    for (load, start) in [(100.0f32, 1.5), (400.0, 1.5), (100.0, 1.48), (400.0, 1.3)] {
        let mut sim = Sim::with_floor(8);
        let low = boxed(&mut sim, start, 1.0);
        let high = boxed(&mut sim, start + 1.0, load);
        for i in 0..200 {
            sim.run(1);
            let (low, high) = (sim.at(low).position.y, sim.at(high).position.y);
            assert!(low > start - 2e-3, "{load} {start} {i}: {low}");
            assert!(high > 2.2, "{load} {start} {i}: {high}");
        }
        let y = sim.at(low).position.y;
        assert!(y > 1.49, "{load} {start}: {y}");
    }
}

#[test]
fn a_plank_across_a_corner_lies_still() {
    // The common part of the two faces is long and narrow, all of its corners have to hold.
    let mut sim = Sim::default();
    sim.wall(v(0.0, 0.0, 0.0), Vec3::new(1.0, 0.5, 1.0));
    let e = sim.cube(
        v(0.6, 0.65, 0.6),
        Vec3::new(1.0, 0.05, 0.1),
        RigidBody {
            restitution: 0.0,
            ..RigidBody::default()
        },
    );
    sim.turned(e, Quat::from_rotation_y(0.4));
    for _ in 0..120 {
        sim.run(1);
        let up = sim.at(e).rotation.rotate_vec3(Vec3::Y).y;
        assert!(up > 0.9999, "{up}");
    }
    assert!(sim.rb(e).sleeping);
}

#[test]
fn heaps_of_planks_fall_asleep() {
    // Where two edges cross at a small angle one point would let the planks rock on it.
    let mut random = random();
    let mut awake = 0;
    for half in [
        Vec3::new(0.6, 0.05, 0.05),
        Vec3::new(0.6, 0.03, 0.1),
        Vec3::new(0.5, 0.05, 0.4),
    ]
    .repeat(3)
    {
        let mut sim = Sim::with_floor(14);
        let all: Vec<_> = (0..20)
            .map(|i| {
                let [x, z, a, b, c, angle] = [0; 6].map(|_| random());
                let at = v(x as f64 * 0.4, 1.5 + i as f64 * 0.3, z as f64 * 0.4);
                let e = sim.cube(at, half, RigidBody::default());
                let axis = Vec3::new(a, b, c).normalize_or_zero();
                sim.turned(e, Quat::from_axis_angle(axis, angle * 3.0))
            })
            .collect();
        sim.run(1200);
        awake += all.iter().any(|&e| !sim.rb(e).sleeping) as i32;
    }
    // One heap in about 300 keeps rocking by a few millimetres.
    assert!(awake <= 1, "{awake}");
}

#[test]
fn numbers_without_a_meaning_hurt_nobody_else() {
    let spoil: [fn(&mut RigidBody); 8] = [
        |rb| rb.gravity_scale = f32::NAN,
        |rb| rb.gravity_scale = f32::INFINITY,
        |rb| rb.angular_damping = f32::NAN,
        |rb| rb.friction = f32::NAN,
        |rb| rb.restitution = f32::INFINITY,
        |rb| rb.mass = f32::MAX,
        |rb| rb.mass = 0.0,
        |rb| rb.velocity.x = f32::NAN,
    ];
    for (case, spoil) in spoil.into_iter().enumerate() {
        for moving in [false, true] {
            let mut sim = Sim::with_floor(4);
            let tower: Vec<_> = (0..5)
                .map(|i| sim.cube(v(0.0, 1.5 + i as f64, 0.0), HALF, RigidBody::default()))
                .collect();
            sim.run(if moving { 2 } else { 90 });
            spoil(sim.world.get_mut::<RigidBody>(tower[2]).unwrap());
            sim.run(60);
            for (i, &e) in tower.iter().enumerate().filter(|(i, _)| *i != 2) {
                let at = sim.at(e).position;
                assert!(at.is_finite() && at.y > 1.4, "{case} {moving} {i}: {at:?}");
            }
        }
    }
}

#[test]
fn a_stretched_ball_is_as_large_as_its_longest_side() {
    for scale in [Vec3::new(1.0, 2.0, 1.0), Vec3::new(1.0, 1.0, 2.0)] {
        let mut sim = Sim::with_floor(4);
        let e = sim.ball(v(0.0, 2.1, 0.0), 0.5, RigidBody::default());
        sim.world.get_mut::<TransformComponent>(e).unwrap().scale = scale;
        sim.run(90);
        assert!((sim.at(e).position.y - 2.0).abs() < 0.01, "{scale:?}");
    }
}

/// Energy of bodies of 1 kg above `y = 1`, without spin.
fn energy(sim: &Sim, all: &[v2_ecs::Entity]) -> f32 {
    let of = |&e: &v2_ecs::Entity| {
        let height = sim.at(e).position.y as f32 - 1.0;
        0.5 * sim.rb(e).velocity.length_sq() + 20.0 * height
    };
    all.iter().map(of).sum()
}

#[test]
fn columns_and_rows_never_gain_energy_when_they_bounce() {
    for restitution in [0.5f32, 0.8, 1.0] {
        let rb = RigidBody {
            restitution,
            ..RigidBody::default()
        };
        for case in 0..20 {
            // Balls right above each other, which land one after the other within a step.
            let mut sim = Sim::with_floor(4);
            let gap = 0.02 + 0.01 * case as f64;
            let place = |i: usize| 3.0 + case as f64 * 0.013 + i as f64 * (0.5 + gap);
            let all: Vec<_> = (0..3)
                .map(|i| sim.ball(v(0.0, place(i), 0.0), 0.25, rb))
                .collect();
            let before = energy(&sim, &all);
            sim.run(60);
            let after = energy(&sim, &all);
            assert!(
                after < before * 1.02,
                "{restitution} {case}: {after} {before}"
            );

            // A ball that hits a row of others in empty space.
            let mut sim = Sim::default();
            let mut fly = |x: f64, speed: f32| {
                let rb = RigidBody {
                    velocity: Vec3::X * speed,
                    gravity_scale: 0.0,
                    ..rb
                };
                sim.ball(v(x, 0.0, 0.0), 0.25, rb)
            };
            let row: Vec<_> = (0..4).map(|i| fly(i as f64 * 0.502, 0.0)).collect();
            let shot = fly(-1.0 - case as f64 * 0.004, 5.0);
            sim.run(60);
            let speeds = row.iter().chain([&shot]).map(|&e| sim.rb(e).velocity);
            let (sum, square) = speeds.fold((Vec3::ZERO, 0.0), |(sum, square), v| {
                (sum + v, square + v.length_sq())
            });
            assert!(square < 25.0 * 1.03, "{restitution} {case}: {square}");
            assert!((sum.x - 5.0).abs() < 0.01, "{restitution} {case}: {sum:?}");
        }
    }
}

#[test]
fn a_ball_bounces_off_a_crate_as_off_the_floor() {
    // Also where the crate stands beside a wall.
    for wall in [None, Some(0.0), Some(0.1), Some(3.0)] {
        for restitution in [0.5f32, 0.8] {
            let mut sim = Sim::with_floor(6);
            if let Some(gap) = wall {
                sim.wall(v(1.0 + gap, 3.0, 0.0), Vec3::new(0.5, 2.0, 2.0));
            }
            sim.cube(v(0.0, 1.5, 0.0), HALF, RigidBody::default());
            sim.run(60);
            let rb = RigidBody {
                velocity: Vec3::Y * -6.0,
                restitution,
                ..RigidBody::default()
            };
            let ball = sim.ball(v(0.0, 2.8, 0.0), 0.5, rb);
            let (mut down, mut up) = (0.0f32, 0.0f32);
            for _ in 0..12 {
                sim.run(1);
                let speed = sim.rb(ball).velocity.y;
                (down, up) = (down.max(-speed), up.max(speed));
            }
            let share = up / (down * restitution);
            assert!(
                (share - 1.0).abs() < 0.12,
                "{wall:?} {restitution}: {share}"
            );
        }
    }
}

#[test]
fn balls_on_top_of_each_other_bounce_together() {
    for phase in 0..40 {
        let mut sim = Sim::default();
        sim.wall(v(0.0, -5.0, 0.0), Vec3::new(50.0, 5.0, 50.0));
        let rb = RigidBody {
            velocity: Vec3::Y * -10.0,
            restitution: 0.8,
            gravity_scale: 0.0,
            ..RigidBody::default()
        };
        let y = |i: i32| 0.8 + phase as f64 / 240.0 + i as f64;
        let all: Vec<_> = (0..6)
            .map(|i| sim.ball(v(0.0, y(i), 0.0), 0.5, rb))
            .collect();
        sim.run(40);
        let speeds: Vec<_> = all.iter().map(|&e| sim.rb(e).velocity.y).collect();
        let ends = speeds
            .iter()
            .fold((99.0f32, 0.0f32), |(a, b), &x| (a.min(x), b.max(x)));
        assert!(ends.0 > 5.0 && ends.1 < 8.4, "{phase}: {speeds:?}");
        assert!(ends.1 - ends.0 < 0.3, "{phase}: {speeds:?}");
    }
}

#[test]
fn a_crate_beside_a_seam_is_hit_away_like_any_other() {
    // Place, size, mass, friction and the steps before the hit. Each of these was held by the seam.
    for (tile, size, x, z, mass, friction, wait) in [
        (
            1.0f32,
            2.0f32,
            2.9864166f32,
            1.0f32,
            1.0f32,
            0.230521f32,
            47,
        ),
        (1.0, 2.0, 2.9934404, 1.0005121, 1.0, 0.11748219, 32),
        (2.0, 2.0, 2.9942417, 1.0001762, 1.0, 0.08226922, 36),
        (1.0, 1.0, 0.49650583, 0.501966, 5.0, 0.48623338, 46),
    ] {
        let mut sim = Sim::default();
        let n = (6.0 / tile) as i32;
        for (i, k) in (-n / 2..n + 4).flat_map(|i| (-n / 2..n / 2).map(move |k| (i, k))) {
            let at = Vec3::new((i as f32 + 0.5) * tile, -0.25, (k as f32 + 0.5) * tile);
            sim.wall(at.as_dvec3(), Vec3::new(tile * 0.5, 0.25, tile * 0.5));
        }
        let rb = RigidBody {
            mass,
            friction,
            ..RigidBody::default()
        };
        let half = 0.5 * size;
        let crate_ = sim.cube(Vec3::new(x, half, z).as_dvec3(), Vec3::splat(half), rb);
        sim.run(wait);
        let fast = RigidBody {
            velocity: Vec3::X * 6.0,
            ..rb
        };
        sim.ball(Vec3::new(x - half - 0.35, half, z).as_dvec3(), 0.2, fast);
        sim.run(60);
        let went = sim.at(crate_).position.x - x as f64;
        let least = 1.8 * 1.8 / (40.0 * friction as f64);
        assert!(went > least.min(1.0), "{x} {z}: {went} of {least}");
    }
}
