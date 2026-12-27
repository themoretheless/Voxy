//! Triangle meshes as ground: rest, slides over inner edges, slopes, valleys and fast bodies.
mod common;

use common::*;
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;
use v2_ecs::{Parent, TransformComponent};
use v2_math::{DVec3, IVec3, Quat, Vec3};
use v2_physics::{BoxCollider, CollisionMesh, Joint, JointKind};
use v2_physics::{MeshCollider, RigidBody, TriMesh, overlaps};
use v2_world::BlockId;

fn flat(n: i32, size: f32) -> TriMesh {
    ground(n, size, |_, _| 0.0)
}

fn hills(x: f32, z: f32) -> f32 {
    (x * 0.9).sin() * (z * 0.7).cos() * 0.8 + (x * 2.3 + z * 1.1).sin() * 0.15
}

fn sliding(speed: f32, friction: f32) -> RigidBody {
    RigidBody {
        velocity: Vec3::X * speed,
        friction,
        restitution: 0.0,
        angular_damping: 0.0,
        ..RigidBody::default()
    }
}

#[test]
fn nothing_trips_over_the_edges_inside_a_flat_floor() {
    for (size, speed) in [
        (0.25, 1.0),
        (0.25, 10.0),
        (1.0, 4.0),
        (2.0, 1.0),
        (2.0, 10.0),
    ] {
        let mut sim = Sim::default();
        mesh(&mut sim, DVec3::ZERO, flat((48.0 / size) as i32, size));
        let mut all = Vec::new();
        for (i, z) in [-0.3, -0.13, 0.0, 0.1, 0.27, 0.41].into_iter().enumerate() {
            let z = z + i as f64 * 3.0 - 8.0;
            let rb = sliding(speed, 0.0);
            let (askew, long) = (Quat::from_rotation_y(0.5) * LYING, (0.3, 1.6));
            all.extend([
                sim.cube(v(-20.0, 0.5, z), HALF, rb),
                sim.ball(v(-16.0, 0.5, z), 0.5, rb),
                sim.capsule(v(-12.0, 0.8, z), Quat::IDENTITY, long, rb),
                sim.capsule(v(-8.0, 0.3, z), LYING, long, rb),
                sim.capsule(v(-4.0, 0.3, z), askew, long, rb),
            ]);
        }
        let start: Vec<_> = all.iter().map(|&e| sim.at(e).position.y).collect();
        for _ in 0..90 {
            sim.run(1);
            for (&e, start) in all.iter().zip(&start) {
                let (y, rb) = (sim.at(e).position.y - start, sim.rb(e));
                let off = (rb.velocity - Vec3::X * speed).length() + rb.angular_velocity.length();
                assert!(off < 0.001 && y.abs() < 0.001, "{size} {speed}: {rb:?} {y}");
            }
        }
    }
}

/// Boxes, meshes and blocks side by side, the second part up to 2 mm higher or lower.
#[test]
fn seams_between_the_parts_of_a_floor_are_not_felt() {
    for case in 0..9 * 3 * 2 {
        let (kinds, step) = ([case % 3, case / 3 % 3], [0.0, 0.002, -0.002][case / 9 % 3]);
        let speed = [3.0f32, 40.0][case / 27];
        let mut sim = Sim::default();
        for (kind, side) in kinds.into_iter().zip([-1, 1]) {
            let y = if side > 0 && kind < 2 { step } else { 0.0 };
            let at = v(20.0 * side as f64, y, 0.0);
            match kind {
                0 => drop(sim.wall(at - v(0.0, 1.0, 0.0), Vec3::new(20.0, 1.0, 10.0))),
                1 => drop(mesh(&mut sim, at, flat(40, 1.0))),
                _ => (0..40 * 20).for_each(|i| {
                    let at = IVec3::new(i % 40 - 20 + 20 * side, -1, i / 40 - 10);
                    sim.voxels.set_block(at, BlockId::STONE);
                }),
            }
        }
        let all: Vec<_> = (0..12)
            .map(|i| {
                let size = [1.0, 0.2][i % 2];
                let (z, r) = (i as f64 * 1.5 - 8.2, size as f64);
                let x = -1.5 - (i / 6) as f64 * 0.0043 * speed as f64;
                let rb = sliding(speed, 0.0);
                match i % 6 / 2 {
                    0 => sim.cube(v(x, 0.5 * r, z), HALF * size, rb),
                    1 => sim.ball(v(x, 0.5 * r, z), 0.5 * size, rb),
                    _ => sim.capsule(v(x, 0.3 * r, z), LYING, (0.3 * size, 1.6 * size), rb),
                }
            })
            .collect();
        // The least that a body needs or gains on the way over the step.
        let slack = 0.001 + 20.0 * step.abs() as f32;
        for _ in 0..(150.0 / speed) as usize {
            sim.run(1);
            for &e in &all {
                let lost = speed - sim.rb(e).velocity.x;
                assert!(
                    lost.abs() < slack,
                    "{kinds:?} {step} {speed}: {:?}",
                    sim.rb(e)
                );
            }
        }
    }
}

/// Runs the same scene on a mesh and on a box, both with the surface at zero.
fn on_both<T>(scene: impl Fn(&mut Sim) -> T) -> [T; 2] {
    [false, true].map(|plain| {
        let mut sim = Sim::default();
        match plain {
            true => sim.wall(v(0.0, -1.0, 0.0), Vec3::new(20.0, 1.0, 20.0)),
            false => mesh(&mut sim, DVec3::ZERO, flat(110, 0.35)),
        };
        scene(&mut sim)
    })
}

#[test]
fn a_flat_mesh_works_like_a_plain_floor() {
    // Friction brings a box to a halt and makes a ball and a capsule roll.
    let [on_mesh, on_box] = on_both(|sim| {
        let across = Quat::from_rotation_x(FRAC_PI_2);
        let bodies = [
            sim.cube(v(-9.0, 0.5, -3.0), HALF, sliding(4.0, 0.2)),
            sim.ball(v(-9.0, 0.5, 0.0), 0.5, sliding(4.0, 0.6)),
            sim.capsule(v(-9.0, 0.3, 3.0), across, (0.3, 1.6), sliding(2.0, 0.6)),
        ];
        sim.run(180);
        bodies.map(|e| (sim.at(e).position, sim.rb(e).velocity))
    });
    for (a, b) in on_mesh.into_iter().zip(on_box) {
        let off = (a.0 - b.0).as_vec3().length() + (a.1 - b.1).length();
        assert!(off < 0.002, "{a:?} {b:?}");
    }

    let [on_mesh, on_box] = on_both(|sim| {
        let rb = RigidBody {
            restitution: 0.6,
            ..RigidBody::default()
        };
        let bodies = [
            sim.ball(v(0.0, 2.0, 0.0), 0.25, rb),
            sim.cube(v(3.0, 2.0, 0.0), HALF * 0.5, rb),
            sim.capsule(v(-3.0, 2.0, 0.0), LYING, (0.25, 1.0), rb),
        ];
        // They come down after 25 steps and are up again after 40.
        sim.run(30);
        let mut peaks = [0.0f64; 3];
        for _ in 0..20 {
            sim.run(1);
            peaks = std::array::from_fn(|i| peaks[i].max(sim.at(bodies[i]).position.y));
        }
        peaks
    });
    for (a, b) in on_mesh.into_iter().zip(on_box) {
        assert!((a - b).abs() < 0.001, "{a} {b}");
        assert!((a - (0.25 + 1.75 * 0.36)).abs() < 0.03, "{a}");
    }
}

#[test]
fn things_come_to_rest() {
    let [on_mesh, on_box] = on_both(|sim| {
        let rb = RigidBody::default();
        let mut all = Vec::new();
        for i in 0..5 {
            let at = v(-3.0, 0.25 + i as f64 * 0.42, 0.1);
            let e = sim.cube(at, Vec3::new(0.4, 0.2, 0.3), rb);
            all.push((
                sim.turned(e, Quat::from_rotation_y(i as f32 * 0.2)),
                0.2 + i as f64 * 0.4,
            ));
        }
        let long = (0.25, 1.5);
        all.push((sim.ball(v(0.0, 1.0, 0.0), 0.3, rb), 0.3));
        all.push((sim.capsule(v(2.0, 1.0, 0.0), LYING, long, rb), 0.25));
        all.push((
            sim.capsule(v(4.0, 0.76, 0.0), Quat::IDENTITY, long, rb),
            0.75,
        ));
        // A table on four legs.
        let top = sim.cube(v(0.0, 1.3, 4.0), Vec3::new(0.8, 0.05, 0.5), rb);
        for (x, z) in [(-0.7, 3.6), (0.7, 3.6), (-0.7, 4.4), (0.7, 4.4)] {
            let leg = sim.collider(v(x, 0.75, z), Vec3::new(0.05, 0.5, 0.05), true, None);
            sim.world.insert(leg, Parent { entity: top });
        }
        all.push((top, 1.05));
        sim.run(240);
        all.into_iter()
            .map(|(e, height)| {
                let y = sim.at(e).position.y;
                assert!(
                    sim.rb(e).sleeping && (y - height).abs() < 0.04,
                    "{height} {y}"
                );
                y
            })
            .collect::<Vec<_>>()
    });
    for (a, b) in on_mesh.into_iter().zip(on_box) {
        assert!((a - b).abs() < 0.005, "{a} {b}");
    }
}

#[test]
fn balls_settle_at_the_bottom_of_a_valley() {
    let mut sim = Sim::default();
    mesh(&mut sim, DVec3::ZERO, ground(2, 4.0, |x, _| x.abs() * 0.5));
    let rb = RigidBody {
        restitution: 0.1,
        ..RigidBody::default()
    };
    let balls = [v(0.0, 1.4, 0.0), v(-2.0, 2.0, 2.0)].map(|at| sim.ball(at, 0.5, rb));
    sim.run(960);
    for e in balls {
        // Touching both sides puts the centre at r / cos.
        let at = sim.at(e).position;
        assert!(at.x.abs() < 0.01 && (at.y - 0.559).abs() < 0.005, "{at:?}");
        assert!(sim.rb(e).sleeping, "{:?}", sim.rb(e));
    }
}

#[test]
fn friction_decides_whether_a_slope_holds() {
    let mut sim = Sim::default();
    let angle = 0.3f32;
    let turn = Quat::from_rotation_z(-angle);
    let slope = mesh(&mut sim, DVec3::ZERO, flat(60, 0.5));
    sim.turned(slope, turn);
    let boxes = [(-3.0, 0.9), (0.0, 0.05), (3.0, 0.0)].map(|(z, friction)| {
        let start = turn.rotate_vec3(Vec3::new(-8.0, 0.5, z)).as_dvec3();
        let e = sim.cube(start, HALF, sliding(0.0, friction));
        (sim.turned(e, turn), start, friction)
    });
    sim.run(120);
    for (e, start, friction) in boxes {
        let went = (sim.at(e).position - start).length() as f32;
        // g * t^2 / 2 with 20 m/s^2 over two seconds.
        let wanted = 40.0 * (angle.sin() - friction * angle.cos()).max(0.0);
        assert!((went - wanted).abs() < 0.04, "{friction}: {went} {wanted}");
        assert_eq!(sim.rb(e).sleeping, friction > 0.5);
    }
}

#[test]
fn fast_bodies_stay_in_a_closed_room() {
    for (n, speed, spin) in [(1, 60.0, 20.0), (8, 200.0, 60.0)] {
        let mut rnd = random();
        let mut sim = Sim::default();
        // Turned and far away, as a room of a real scene can be.
        let origin = v(1e5, 0.0, -3e4);
        let turn = Quat::from_axis_angle(Vec3::new(1.0, 2.0, 0.5).normalize(), 0.7);
        let walls = mesh(&mut sim, origin, room(5.0, n));
        sim.turned(walls, turn);
        let mut all = Vec::new();
        for i in 0..48 {
            let mut vec = || Vec3::new(rnd(), rnd(), rnd());
            let rb = RigidBody {
                velocity: vec().normalize() * speed,
                angular_velocity: vec() * spin,
                restitution: 0.95,
                friction: 0.1,
                gravity_scale: (i % 2) as f32,
                ..RigidBody::default()
            };
            let h = vec().abs() * 0.25 + Vec3::splat(0.12);
            let at = origin + (vec() * 3.0).as_dvec3();
            all.push(match i % 3 {
                0 => sim.cube(at, h, rb),
                1 => sim.ball(at, h.x, rb),
                _ => sim.capsule(at, Quat::IDENTITY, (h.x * 0.5, 0.8), rb),
            });
        }
        for _ in 0..300 {
            sim.run(1);
            for &e in &all {
                let p = (sim.at(e).position - origin).as_vec3();
                let p = turn.conjugate().rotate_vec3(p).abs();
                assert!(p.x.max(p.y).max(p.z) < 5.0, "{n}: {p:?}");
            }
        }
    }
}

#[test]
fn bodies_wake_when_the_mesh_changes() {
    let mut sim = Sim::default();
    let floor = mesh(&mut sim, DVec3::ZERO, flat(10, 1.0));
    let e = sim.cube(v(0.2, 0.5, 0.1), HALF, RigidBody::default());
    sim.run(60);
    assert!(sim.rb(e).sleeping);
    // The same geometry put in again is no change.
    let same = sim.world.get::<CollisionMesh>(floor).unwrap().clone();
    sim.world.insert(floor, same);
    sim.run(1);
    assert!(sim.rb(e).sleeping);
    let check = |sim: &Sim, height: f64| {
        let y = sim.at(e).position.y;
        assert!(
            sim.rb(e).sleeping && (y - height).abs() < 0.01,
            "{height}: {y}"
        );
    };
    let deep = |x: f32, z: f32| [0.0, -2.0][(x.abs() + z.abs() < 3.0) as usize];
    let hole = CollisionMesh(Arc::new(ground(10, 1.0, deep)));
    sim.world.insert(floor, hole);
    sim.run(120);
    check(&sim, -1.5);
    let tr = sim.world.get_mut::<TransformComponent>(floor).unwrap();
    tr.position.y -= 1.0;
    sim.run(120);
    check(&sim, -2.5);
    sim.world.remove::<CollisionMesh>(floor);
    sim.run(60);
    assert!(sim.at(e).position.y < -8.0);
}

#[test]
fn only_the_front_is_solid_unless_it_is_a_sheet() {
    for two_sided in [false, true] {
        let mut sim = Sim::default();
        let sheet = mesh(&mut sim, DVec3::ZERO, flat(10, 1.0));
        let collider = sim.world.get_mut::<MeshCollider>(sheet).unwrap();
        collider.two_sided = two_sided;
        let rb = RigidBody {
            gravity_scale: 0.0,
            velocity: Vec3::Y * 5.0,
            ..RigidBody::default()
        };
        let all = [
            sim.cube(v(-3.0, -2.0, 0.0), HALF, rb),
            sim.ball(v(0.0, -2.0, 0.0), 0.3, rb),
            sim.capsule(v(3.0, -2.0, 0.0), LYING, (0.2, 1.0), rb),
        ];
        sim.run(120);
        for e in all {
            let y = sim.at(e).position.y;
            match two_sided {
                true => assert!(y < -1.0, "{y}"),
                false => assert!((y - 8.0).abs() < 0.001, "{y}"),
            }
        }
        let below = sim.pick(v(1.3, -3.0, 2.2), Vec3::Y);
        assert_eq!(below, two_sided.then_some((sheet, 3.0)));
        assert_eq!(sim.pick(v(1.3, 3.0, 2.2), -Vec3::Y), Some((sheet, 3.0)));
    }
}

#[test]
fn no_ray_slips_through_between_two_triangles() {
    let mut sim = Sim::default();
    mesh(&mut sim, DVec3::ZERO, ground(16, 0.37, hills));
    let corner = |x: i32, z: i32| {
        let (x, z) = (x as f32 * 0.37, z as f32 * 0.37);
        Vec3::new(x, hills(x, z), z)
    };
    for i in 0..4000 {
        let (x, z, share) = (i % 14 - 7, i / 14 % 14 - 7, (i % 97) as f32 / 97.0);
        let on = corner(x, z).lerp(corner(x + 1, z), share);
        let from = on + Vec3::new((i % 13) as f32 * 0.05 - 0.3, 2.0, (i % 11) as f32 * 0.05);
        let dir = (on - from).normalize();
        assert!(sim.pick(from.as_dvec3(), dir).is_some(), "{i}");
    }
}

#[test]
fn mesh_follows_its_transform() {
    let mut sim = Sim::default();
    let origin = v(1e6, 50.0, -2e6);
    let floor = mesh(&mut sim, origin, flat(4, 0.5));
    let turn = Quat::from_rotation_y(0.6);
    let tr = sim.world.get_mut::<TransformComponent>(floor).unwrap();
    (tr.rotation, tr.scale) = (turn, Vec3::new(3.0, 7.0, 1.0));
    for (x, z, on) in [
        (2.7, 0.7, true),
        (-2.7, -0.7, true),
        (2.7, -0.7, true),
        (0.0, 1.7, false),
        (3.7, 0.0, false),
    ] {
        let at = origin + turn.rotate_vec3(Vec3::new(x, 1.0, z)).as_dvec3();
        let ball = sim.ball(at, 0.3, RigidBody::default());
        sim.run(90);
        let y = sim.at(ball).position.y - origin.y;
        assert!(
            if on {
                (y - 0.3).abs() < 0.001
            } else {
                y < -5.0
            },
            "{x} {z}: {y}"
        );
    }
}

#[test]
fn bodies_on_hills_come_to_rest() {
    let mut rnd = random();
    let mut sim = Sim::default();
    mesh(&mut sim, DVec3::ZERO, ground(32, 0.5, hills));
    let mut all = Vec::new();
    for i in 0..40 {
        let mut vec = || Vec3::new(rnd(), rnd(), rnd());
        let (at, h) = (vec(), vec().abs() * 0.3 + Vec3::splat(0.12));
        let pos = (at * Vec3::new(4.0, 1.5, 4.0) + Vec3::Y * 3.5).as_dvec3();
        // Nothing else would stop a capsule that rolls to and fro in a hollow.
        let rb = RigidBody {
            angular_damping: 1.0,
            ..RigidBody::default()
        };
        all.push(match i % 3 {
            0 | 1 => sim.cube(pos, h, rb),
            _ => sim.capsule(pos, Quat::from_rotation_y(at.y), (h.x * 0.6, 1.0), rb),
        });
    }
    // A chain of boxes on hinges across them.
    let mut last = None;
    for i in 0..8 {
        let at = v(i as f64 * 0.8 - 3.0, 3.0, 5.5);
        let e = sim.cube(at, Vec3::new(0.38, 0.1, 0.2), RigidBody::default());
        if last.is_some() {
            let pivot = at - v(0.4, 0.0, 0.0);
            let joint = Joint::connect(&sim.world, e, last, JointKind::Hinge, pivot, Vec3::Z);
            sim.world.insert(e, joint.unwrap());
        }
        last = Some(e);
        all.push(e);
    }
    sim.run(1500);
    for &e in &all {
        let p = sim.at(e).position.as_vec3();
        assert!(p.y > hills(p.x, p.z) + 0.05, "{p:?}");
        assert!(sim.rb(e).sleeping, "{p:?} {:?}", sim.rb(e));
    }
}

#[test]
fn mesh_needs_triangles_and_never_moves() {
    let mut sim = Sim::default();
    let e = sim.world.spawn();
    sim.world.insert(e, TransformComponent::default());
    sim.world.insert(e, MeshCollider::default());
    sim.world.insert(e, RigidBody::default());
    let ball = sim.ball(v(0.0, 1.0, 0.0), 0.3, RigidBody::default());
    sim.run(60);
    assert!(sim.at(ball).position.y < -3.0);
    sim.world.insert(e, CollisionMesh(Arc::new(flat(4, 1.0))));
    let ball = sim.ball(v(0.0, 1.0, 0.0), 0.3, RigidBody::default());
    sim.run(120);
    assert!((sim.at(ball).position.y - 0.3).abs() < 0.001);
    assert_eq!(sim.at(e), TransformComponent::default());
}

#[test]
fn a_mesh_is_not_a_part_of_a_body() {
    let [bare, with_mesh] = [false, true].map(|hangs| {
        let mut sim = Sim::with_floor(6);
        let body = sim.cube(v(0.3, 4.0, 0.0), HALF, RigidBody::default());
        sim.turned(body, Quat::from_euler_yxz(0.4, 0.5, 0.3));
        // Nothing holds this one, because it has no shape of its own.
        let empty = sim.cube(v(3.0, 4.0, 0.0), HALF, RigidBody::default());
        sim.world.remove::<BoxCollider>(empty);
        for body in [body, empty].into_iter().filter(|_| hangs) {
            let at = sim.at(body).position - v(0.0, 1.0, 0.0);
            let sheet = mesh(&mut sim, at, flat(4, 1.0));
            sim.world.insert(sheet, Parent { entity: body });
        }
        sim.run(100);
        [sim.at(body), sim.at(empty)]
    });
    assert_eq!(bare, with_mesh);
}

#[test]
fn what_starts_a_little_too_deep_comes_out_on_top() {
    let mut random = random();
    for i in 0..60 {
        let mut sim = Sim::default();
        mesh(&mut sim, DVec3::ZERO, flat(20, 0.5));
        let [x, y, z, a, b] = [0; 5].map(|_| random());
        // The middle is up to 0.09 below the surface.
        let at = v(x as f64, 0.045 * (y as f64 - 1.0), z as f64);
        let turn = Quat::from_euler_yxz(a * 3.0, b * 3.0, x * 3.0);
        let e = match i % 3 {
            0 => sim.cube(at, Vec3::new(0.2, 0.3, 0.4), RigidBody::default()),
            1 => sim.ball(at, 0.2, RigidBody::default()),
            _ => sim.capsule(at, turn, (0.2, 1.0), RigidBody::default()),
        };
        sim.turned(e, turn);
        sim.run(120);
        let y = sim.at(e).position.y;
        assert!(y > 0.19, "{i}: {y}");
    }
}

#[test]
fn what_falls_on_a_block_is_not_thrown_and_stays_outside() {
    // Half the size of the block and of the plank that falls on it, or else a pole does.
    let (wall, block) = (Vec3::new(0.05, 0.5, 1.0), Vec3::new(1.0, 0.5, 1.0));
    let plank = |y: f32, z: f32| Some(Vec3::new(1.0, y, z));
    let cases = [
        (wall, plank(0.1, 0.5)),
        (wall, None),
        (block, plank(0.02, 0.1)),
        (block, plank(0.025, 0.15)),
        (block, plank(0.05, 0.15)),
        (block, None),
    ];
    for as_mesh in [true, false] {
        let mut random = random();
        for (i, &(half, plank)) in cases.iter().cycle().take(420).enumerate() {
            let mut sim = Sim::default();
            sim.wall(v(0.0, -1.0, 0.0), Vec3::new(20.0, 1.0, 20.0));
            let base = v(0.0, 0.5, 0.0);
            match as_mesh {
                true => mesh(&mut sim, base, closed(half)),
                false => sim.wall(base, half),
            };
            let [x, z, yaw, tilt, roll, fall] = [0; 6].map(|_| random());
            let turn = Quat::from_rotation_y(yaw * 1.5)
                * Quat::from_rotation_z(tilt * 0.6)
                * Quat::from_rotation_x(roll * 0.6);
            let turn = if plank.is_some() { turn } else { turn * LYING };
            let up = turn.conjugate().rotate_vec3(Vec3::Y).abs();
            let low = up.dot(plank.unwrap_or(Vec3::new(0.1, 1.0, 0.1)));
            let height = 1.6 + low + fall * 0.5;
            let start = v(
                (x * half.x) as f64,
                height as f64,
                (z * half.z) as f64 * 0.9,
            );
            let rb = RigidBody {
                restitution: 0.0,
                ..RigidBody::default()
            };
            let e = match plank {
                Some(half) => sim.cube(start, half, rb),
                None => sim.capsule(start, turn, (0.1, 2.0), rb),
            };
            sim.turned(e, turn);
            let (mut rise, mut up) = (0.0f64, 0.0f32);
            for _ in 0..240 {
                sim.run(1);
                rise = rise.max(sim.at(e).position.y - start.y);
                up = up.max(sim.rb(e).velocity.y);
            }
            let away = (sim.at(e).position - base).as_vec3().abs() - half;
            let outside = away.x.max(away.y).max(away.z);
            let case = format!("{i} mesh {as_mesh}: {rise} {up} {outside}");
            assert!(rise < 0.01 && up < 1.9 && outside > 0.0, "{case}");
        }
    }
}

#[test]
fn a_crate_on_a_staircase_stays_on_its_step() {
    // Treads of 30 cm and risers of 15 cm that go up along X, one surface.
    let (mut points, mut indices) = (Vec::new(), Vec::new());
    let mut quad = |a: [f32; 2], b: [f32; 2]| {
        let k = points.len() as u32;
        points.extend(
            [[a, b], [b, a]]
                .concat()
                .iter()
                .zip([1.0, 1.0, -1.0, -1.0])
                .map(|(p, z)| [p[0], p[1], z]),
        );
        indices.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    };
    for i in 0..8 {
        let (x, y) = (i as f32 * 0.3, i as f32 * 0.15);
        quad([x, y], [x + 0.3, y]);
        quad([x + 0.3, y], [x + 0.3, y + 0.15]);
    }
    let mut sim = Sim::default();
    mesh(
        &mut sim,
        DVec3::ZERO,
        TriMesh::new(&points, &indices).unwrap(),
    );
    // It touches the next riser and gets a push against it.
    let start = v(0.96, 0.65, 0.0);
    let e = sim.cube(start, Vec3::new(0.24, 0.2, 0.4), sliding(2.0, 0.6));
    for _ in 0..60 {
        sim.run(1);
        let away = (sim.at(e).position - start).as_vec3().length();
        assert!(away < 0.02 && sim.rb(e).velocity.length() < 1.0, "{away}");
    }
}

#[test]
fn a_crate_does_not_sink_into_the_side_of_a_pit() {
    // A pyramid upside down in flat ground, 1 m wide and 1 m deep.
    let pit = |x: f32, z: f32| {
        if x.abs().max(z.abs()) < 0.1 {
            -1.0
        } else {
            0.0
        }
    };
    let mut random = random();
    for i in 0..60 {
        let mut sim = Sim::default();
        mesh(&mut sim, DVec3::ZERO, ground(16, 0.5, pit));
        let turn = Quat::from_axis_angle(Vec3::new(random(), random(), random()), random() * 3.0);
        let low = turn.conjugate().rotate_vec3(Vec3::Y).abs().dot(HALF);
        let start = v(random() as f64 * 0.4, low as f64 + 0.1, 0.0);
        let rb = RigidBody {
            restitution: 0.0,
            ..RigidBody::default()
        };
        let e = sim.cube(start, HALF, rb);
        sim.turned(e, turn);
        for _ in 0..120 {
            sim.run(1);
            let (at, turn) = (sim.at(e).position.as_vec3(), sim.at(e).rotation);
            let corners = (0..8).map(|i| [0, 1, 2].map(|bit| (i >> bit & 1) as f32 - 0.5));
            for c in corners.map(|c| at + turn.rotate_vec3(Vec3::new(c[0], c[1], c[2]))) {
                // The way out through the side next to it, or up.
                let side = (2.0 * c.x.abs().max(c.z.abs()) - 1.0 - c.y) / 5.0f32.sqrt();
                assert!(side.min(-c.y) < 0.06, "{i}: {c:?} is {side} deep");
            }
        }
    }
}

#[test]
fn crates_do_not_get_stuck_in_a_table_top() {
    let mut random = random();
    let top = Vec3::new(0.8, 0.03, 0.5);
    let mut stuck = Vec::new();
    for i in 0..400 {
        let mut sim = Sim::default();
        mesh(&mut sim, DVec3::ZERO, closed(top));
        let size = 0.1 * 6f32.powf(random().abs());
        let half = Vec3::new(1.0, 0.65 + 0.35 * random(), 0.65 + 0.35 * random()) * size;
        let height = top.y + 1.7 * size + 0.05;
        let at = Vec3::new(random() * top.x, height, random() * top.z);
        let rb = RigidBody {
            velocity: Vec3::new(random(), 1.5 * random() - 1.5, random()),
            angular_velocity: Vec3::new(random(), random(), random()) * 3.0,
            restitution: 0.0,
            ..RigidBody::default()
        };
        let e = sim.cube(at.as_dvec3(), half, rb);
        let axis = Vec3::new(random(), random(), random()).normalize();
        sim.turned(e, Quat::from_axis_angle(axis, random() * 3.0));
        // It may tip over the edge, but no part of it gets into the middle of the plate.
        let inside = |sim: &Sim| overlaps(&sim.world, e, DVec3::ZERO, top - Vec3::splat(0.02));
        if (0..200).any(|_| (sim.run(1), inside(&sim)).1) {
            stuck.push(i);
        }
    }
    assert!(stuck.len() < 2, "{stuck:?}");
}

/// Floors with their top at `y = 0` that consist of tiles of one metre.
fn tiles(sim: &mut Sim, kind: usize, turn: Quat) {
    for (x, z) in (-3..8).flat_map(|x| (-3..3).map(move |z| (x, z))) {
        let at = Vec3::new(x as f32 + 0.5, -0.25, z as f32 + 0.5);
        let half = Vec3::new(0.5, 0.25, 0.5);
        let place = |at: Vec3| turn.rotate_vec3(at).as_dvec3();
        let e = match kind {
            0 => sim.wall(place(at), half),
            1 => mesh(sim, place(at), closed(half)),
            _ => mesh(sim, place(at + Vec3::Y * 0.25), flat(1, 1.0)),
        };
        sim.turned(e, turn);
    }
}

#[test]
fn a_crate_on_the_grid_of_a_floor_can_always_be_moved() {
    let mut random = random();
    for case in 0..180 {
        let kind = case % 3;
        let half = [0.25, 0.5, 1.0][case / 3 % 3];
        // Its edges lie on the seams or a hair beside them.
        let near = [0.0, 0.001, 0.015][case / 9 % 3];
        let x = half + random() * 0.015;
        let z = half + random() * near;
        let place = v(x as f64, half as f64, z as f64);
        let rb = RigidBody {
            mass: [1.0, 20.0][case % 2],
            friction: 0.3,
            ..RigidBody::default()
        };
        let start = |turn: Quat| {
            let mut sim = Sim::default();
            tiles(&mut sim, kind, turn);
            let at = turn.rotate_vec3(place.as_vec3()).as_dvec3();
            let e = sim.cube(at, Vec3::splat(half), rb);
            sim.turned(e, turn);
            (sim, e)
        };
        let went = |sim: &Sim, e| (sim.at(e).position - place).length();

        let (mut sim, e) = start(Quat::IDENTITY);
        let player = sim.player(v(place.x - half as f64 - 0.6, 0.85, place.z));
        sim.run(40);
        (0..60).for_each(|_| sim.walk(player, (2.0, 0.0)));
        assert!(went(&sim, e) > 1.0, "{case}: pushed {}", went(&sim, e));

        let (mut sim, e) = start(Quat::IDENTITY);
        sim.run(40);
        let from = v(place.x - half as f64 - 0.35, place.y, place.z);
        let velocity = Vec3::X * 6.0;
        sim.ball(from, 0.2, RigidBody { velocity, ..rb });
        sim.run(60);
        assert!(went(&sim, e) > 0.2, "{case}: hit {}", went(&sim, e));

        let (mut sim, e) = start(Quat::from_rotation_z(-0.4));
        sim.run(60);
        assert!(went(&sim, e) > 0.3, "{case}: slid {}", went(&sim, e));
    }
}

#[test]
fn a_mirrored_mesh_is_as_solid_as_the_original() {
    for signs in [
        Vec3::ONE,
        Vec3::new(-1.0, 1.0, 1.0),
        Vec3::new(1.0, -1.0, 1.0),
        Vec3::new(-1.0, 1.0, -1.0),
        Vec3::new(-1.0, -1.0, -1.0),
    ] {
        let mut sim = Sim::default();
        let e = mesh(&mut sim, DVec3::ZERO, closed(Vec3::new(3.0, 0.5, 3.0)));
        sim.world.get_mut::<TransformComponent>(e).unwrap().scale = signs;
        let crate_ = sim.cube(v(1.0, 1.1, 1.0), HALF, RigidBody::default());
        let player = sim.player(v(-1.0, 1.5, -1.0));
        sim.run(120);
        let heights = [crate_, player].map(|e| sim.at(e).position.y);
        assert!((heights[0] - 1.0).abs() < 0.01, "{signs:?}: {heights:?}");
        assert!((heights[1] - 1.35).abs() < 0.01, "{signs:?}: {heights:?}");
    }
}

#[test]
fn what_lies_under_a_moving_crane_sleeps_on() {
    // One mesh of two legs and a beam, with nothing but air between them.
    let mut points = Vec::new();
    let mut indices = Vec::new();
    for (at, half) in [
        (Vec3::new(0.0, 0.0, -6.0), Vec3::new(0.5, 4.0, 0.5)),
        (Vec3::new(0.0, 0.0, 6.0), Vec3::new(0.5, 4.0, 0.5)),
        (Vec3::new(0.0, 4.5, 0.0), Vec3::new(0.5, 0.5, 6.5)),
    ] {
        let start = points.len() as u32;
        let corner = |i: u32, bit: u32| (i >> bit & 1) as f32 * 2.0 - 1.0;
        let corners = (0..8).map(|i| Vec3::new(corner(i, 0), corner(i, 1), corner(i, 2)));
        points.extend(corners.map(|c| (at + c * half).to_array()));
        let sides = [
            1, 3, 7, 1, 7, 5, 0, 4, 6, 0, 6, 2, 2, 6, 7, 2, 7, 3, 0, 1, 5, 0, 5, 4, 4, 5, 7, 4, 7,
            6, 0, 2, 3, 0, 3, 1,
        ];
        indices.extend(sides.map(|i| start + i));
    }
    let mut sim = Sim::default();
    sim.wall(v(0.0, -0.5, 0.0), Vec3::new(30.0, 0.5, 30.0));
    let crane = mesh(
        &mut sim,
        v(-3.0, 4.1, 0.0),
        TriMesh::new(&points, &indices).unwrap(),
    );
    let below = sim.cube(v(0.0, 0.5, 0.0), HALF, RigidBody::default());
    let ahead = sim.cube(v(0.0, 0.5, 6.0), HALF, RigidBody::default());
    sim.run(60);
    for _ in 0..180 {
        sim.world
            .get_mut::<TransformComponent>(crane)
            .unwrap()
            .position
            .x += 2.0 / 60.0;
        sim.run(1);
        assert!(sim.rb(below).sleeping);
    }
    assert!(sim.at(ahead).position.x > 2.5, "{:?}", sim.at(ahead));
}

#[test]
fn a_sheet_with_one_side_lets_things_through_from_below() {
    for (speed, turn, weight) in [
        (8.0, 0.0f32, 1.0),
        (6.0, 0.3, 1.0),
        (12.0, 0.7, 1.0),
        (1.0, 0.0, 0.0),
        (0.5, 0.4, 0.0),
    ] {
        let mut sim = Sim::default();
        mesh(&mut sim, DVec3::ZERO, flat(12, 1.0));
        let rb = RigidBody {
            velocity: Vec3::Y * speed,
            gravity_scale: weight,
            ..RigidBody::default()
        };
        let crate_ = sim.cube(v(0.3, -1.0, 0.2), Vec3::new(0.3, 0.5, 0.4), rb);
        sim.turned(crate_, Quat::from_axis_angle(Vec3::X, turn));
        for _ in 0..300 {
            sim.run(1);
            let now = sim.rb(crate_).velocity.y;
            assert!(now < speed + 0.1, "{speed}: {now}");
        }
        let y = sim.at(crate_).position.y;
        println!("{speed} {y}");
        assert!(
            weight == 0.0 || y > 0.28 && y < 0.52,
            "{speed}: ends at {y}"
        );
    }
}
