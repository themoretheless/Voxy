//! Bodies made of several objects.
mod common;
use common::*;
use v2_ecs::{Entity, Parent, TransformComponent};
use v2_math::{DVec3, IVec3, Quat, Vec3};
use v2_physics::{
    BoxCollider, CharacterController, Joint, JointKind, PickHit, RigidBody, SphereCollider,
    body_of, pick_entity_or_voxel,
};
use v2_world::{BlockId, VoxelWorld};

const WEIGHTLESS: RigidBody = RigidBody {
    velocity: Vec3::ZERO,
    angular_velocity: Vec3::ZERO,
    mass: 1.0,
    gravity_scale: 0.0,
    friction: 0.6,
    restitution: 0.0,
    linear_damping: 0.0,
    angular_damping: 0.0,
    flat: false,
    grounded: false,
    sleeping: false,
    still_time: 0.0,
};

fn heavy() -> RigidBody {
    RigidBody {
        gravity_scale: 1.0,
        ..WEIGHTLESS
    }
}

/// A box that belongs to `body`.
fn part(sim: &mut Sim, body: Entity, pos: DVec3, half: Vec3) -> Entity {
    let e = sim.collider(pos, half, true, None);
    sim.world.insert(e, Parent { entity: body });
    e
}

fn turn(sim: &mut Sim, e: Entity, q: Quat) {
    sim.world.get_mut::<TransformComponent>(e).unwrap().rotation = q;
}

/// Pose of a part as its body sees it.
fn local(sim: &Sim, body: Entity, part: Entity) -> (Vec3, Quat) {
    sim.at(body).local_pose(&sim.at(part))
}

fn assert_attached(sim: &Sim, body: Entity, part: Entity, rest: (Vec3, Quat)) {
    let now = local(sim, body, part);
    assert!((now.0 - rest.0).length() < 1e-4, "{:?} {:?}", now.0, rest.0);
    assert!(now.1.dot(rest.1).abs() > 1.0 - 1e-5);
}

/// Seat, back and four legs, standing on the floor at `y = 1`.
fn chair(sim: &mut Sim, x: f64) -> (Entity, Vec<Entity>) {
    let seat = sim.cube(v(x, 2.05, 0.0), Vec3::new(0.5, 0.05, 0.5), heavy());
    let mut parts = vec![part(sim, seat, v(x, 2.6, -0.45), Vec3::new(0.5, 0.5, 0.05))];
    for (dx, z) in [(-0.45, -0.45), (0.45, -0.45), (-0.45, 0.45), (0.45, 0.45)] {
        let leg = Vec3::new(0.05, 0.5, 0.05);
        parts.push(part(sim, seat, v(x + dx, 1.5, z), leg));
    }
    (seat, parts)
}

#[test]
fn chair_stands_on_its_legs_and_sleeps() {
    let mut sim = Sim::with_floor(5);
    let (seat, parts) = chair(&mut sim, 0.0);
    let rest: Vec<_> = parts.iter().map(|&p| local(&sim, seat, p)).collect();
    sim.run(240);
    let at = sim.at(seat);
    assert!((at.position - v(0.0, 2.05, 0.0)).length() < 0.02, "{at:?}");
    assert!(sim.rb(seat).sleeping && sim.rb(seat).grounded);
    for (&p, rest) in parts.iter().zip(rest) {
        assert_attached(&sim, seat, p, rest);
    }
}

#[test]
fn a_table_that_falls_flat_does_not_jump_aside() {
    let mut random = random();
    for i in 0..100 {
        let mut sim = Sim::with_tiles(3);
        let (x, z) = (0.6 + random() * 0.3, 0.6 + random() * 0.3);
        let speed = 5.5 + random() * 4.5;
        let rb = RigidBody {
            velocity: Vec3::Y * -speed,
            ..heavy()
        };
        let y = 2.0 + random().abs() * 0.3;
        let at = Vec3::new(random(), y, random()).as_dvec3();
        let top = sim.cube(at, Vec3::new(x, 0.05, z), rb);
        let q = Quat::from_rotation_y(random() * 3.0);
        turn(&mut sim, top, q);
        for (x, z) in [(-x, -z), (x, -z), (-x, z), (x, z)] {
            let leg = q.rotate_vec3(Vec3::new(x * 0.9, -0.5, z * 0.9));
            let leg = part(
                &mut sim,
                top,
                at + leg.as_dvec3(),
                Vec3::new(0.05, 0.45, 0.05),
            );
            turn(&mut sim, leg, q);
        }
        for _ in 0..60 {
            sim.run(1);
            let v = sim.rb(top).velocity;
            assert!(v.x.hypot(v.z) < 0.05 * speed, "{i}: {v:?} at {speed}");
        }
        let d = sim.at(top).position - at;
        assert!(d.x.hypot(d.z) < 0.01, "{i}: {d:?}");
    }
}

#[test]
fn chair_tips_over_as_one_body() {
    let mut sim = Sim::with_floor(8);
    let (seat, parts) = chair(&mut sim, 0.0);
    let rest: Vec<_> = parts.iter().map(|&p| local(&sim, seat, p)).collect();
    sim.world.get_mut::<RigidBody>(seat).unwrap().velocity = Vec3::new(0.0, 0.0, -4.0);
    let push = Vec3::new(-6.0, 0.0, 0.0);
    sim.world
        .get_mut::<RigidBody>(seat)
        .unwrap()
        .angular_velocity = push;
    for _ in 0..400 {
        sim.run(1);
        for (&p, &rest) in parts.iter().zip(&rest) {
            assert_attached(&sim, seat, p, rest);
            assert!(sim.at(p).position.y > 1.0, "{:?}", sim.at(p));
        }
    }
    let up = sim.at(seat).rotation.rotate_vec3(Vec3::Y);
    assert!(up.y < 0.5, "{up:?}");
    assert!(sim.rb(seat).sleeping);
}

#[test]
fn box_cut_into_parts_moves_like_the_whole() {
    let run = |cut: bool| {
        let mut sim = Sim::with_floor(8);
        let body = RigidBody {
            velocity: Vec3::new(1.5, 0.0, 0.7),
            angular_velocity: Vec3::new(0.4, 1.0, -2.0),
            ..heavy()
        };
        let q = Quat::from_axis_angle(Vec3::new(1.0, 0.3, 0.2).normalize(), 0.4);
        let whole = Vec3::new(1.0, 0.2, 0.3);
        let e = if cut {
            let half = Vec3::new(0.5, 0.2, 0.3);
            let side = q.rotate_vec3(Vec3::X * 0.5).as_dvec3();
            let e = sim.cube(v(0.0, 4.0, 0.0) - side, half, body);
            turn(&mut sim, e, q);
            let p = part(&mut sim, e, v(0.0, 4.0, 0.0) + side, half);
            turn(&mut sim, p, q);
            e
        } else {
            let e = sim.cube(v(0.0, 4.0, 0.0), whole, body);
            turn(&mut sim, e, q);
            e
        };
        let mut path = Vec::new();
        for _ in 0..30 {
            sim.run(1);
            let tr = sim.at(e);
            let shift = if cut { Vec3::X * 0.5 } else { Vec3::ZERO };
            let center = tr.position + tr.rotation.rotate_vec3(shift).as_dvec3();
            path.push((center, tr.rotation));
        }
        sim.run(400);
        assert!(sim.rb(e).sleeping, "{cut}");
        path
    };
    for (i, (a, b)) in run(true).into_iter().zip(run(false)).enumerate() {
        assert!((a.0 - b.0).length() < 2e-3, "{i}: {a:?} {b:?}");
        assert!(a.1.dot(b.1).abs() > 1.0 - 1e-5, "{i}: {a:?} {b:?}");
    }
}

#[test]
fn free_body_spins_around_its_centre_of_mass() {
    let mut sim = Sim::default();
    let spin = RigidBody {
        velocity: Vec3::X,
        angular_velocity: Vec3::Z * 3.0,
        ..WEIGHTLESS
    };
    // The heavy end holds 8/9 of the mass.
    let small = sim.cube(v(0.0, 0.0, 0.0), Vec3::splat(0.25), spin);
    part(&mut sim, small, v(1.8, 0.0, 0.0), Vec3::splat(0.5));
    for step in 1..=240 {
        sim.run(1);
        let tr = sim.at(small);
        let center = tr.position + tr.rotation.rotate_vec3(Vec3::X * 1.6).as_dvec3();
        let wanted = v(1.6 + step as f64 / 60.0, 0.0, 0.0);
        assert!((center - wanted).length() < 2e-3, "{step}: {center:?}");
    }
}

#[test]
fn body_without_a_collider_uses_the_shapes_below_it() {
    let mut sim = Sim::with_floor(4);
    let root = sim.world.spawn();
    let at = TransformComponent::from_position(v(0.0, 3.0, 0.0));
    sim.world.insert(root, at);
    sim.world.insert(root, heavy());
    let foot = part(&mut sim, root, v(0.0, 2.0, 0.0), Vec3::splat(0.5));
    // A shapeless ornament on a part follows too.
    let lamp = sim.world.spawn();
    sim.world
        .insert(lamp, TransformComponent::from_position(v(0.4, 3.5, 0.0)));
    sim.world.insert(lamp, Parent { entity: foot });
    sim.run(180);
    assert!((sim.at(foot).position.y - 1.5).abs() < 0.02);
    assert!((sim.at(root).position.y - 2.5).abs() < 0.02);
    assert!((sim.at(lamp).position - v(0.4, 3.0, 0.0)).length() < 0.03);
    assert!(sim.rb(root).sleeping);
    assert_eq!(body_of(&sim.world, lamp), Some(root));
    assert_eq!(body_of(&sim.world, root), None);
}

#[test]
fn dumbbell_of_balls_rolls_and_bodies_stack_on_an_assembly() {
    let mut sim = Sim::with_floor(8);
    let spin = RigidBody {
        velocity: Vec3::Z * 2.0,
        ..heavy()
    };
    let bar = sim.cube(v(4.0, 1.5, -3.0), Vec3::new(0.8, 0.1, 0.1), spin);
    for x in [3.2, 4.8] {
        let ball = sim.world.spawn();
        let at = TransformComponent::from_position(v(x, 1.5, -3.0));
        sim.world.insert(ball, at);
        let shape = SphereCollider {
            radius: 0.5,
            is_static: false,
        };
        sim.world.insert(ball, shape);
        sim.world.insert(ball, Parent { entity: bar });
    }
    let (_, legs) = chair(&mut sim, 0.0);
    let load = sim.cube(v(0.0, 2.5, 0.1), Vec3::splat(0.3), heavy());
    sim.run(60);
    let rolled = sim.at(bar).position;
    assert!((rolled.y - 1.5).abs() < 0.03, "{rolled:?}");
    assert!(rolled.z > -2.0 && sim.rb(bar).angular_velocity.x > 2.0);
    sim.run(240);
    assert!((sim.at(load).position.y - 2.4).abs() < 0.03);
    assert!(sim.rb(load).sleeping);
    assert!(sim.at(legs[1]).position.y < 1.51);
}

#[test]
fn long_beam_of_parts_stays_straight() {
    let mut sim = Sim::with_floor(12);
    for x in [-3.8, 3.8] {
        sim.wall(v(x, 2.0, 0.0), Vec3::new(0.2, 1.0, 0.5));
    }
    let beam = sim.cube(v(-3.5, 3.1, 0.0), Vec3::new(0.5, 0.1, 0.2), heavy());
    let parts: Vec<_> = (1..8)
        .map(|i| {
            let at = v(-3.5 + i as f64, 3.1, 0.0);
            part(&mut sim, beam, at, Vec3::new(0.5, 0.1, 0.2))
        })
        .collect();
    let load = sim.cube(v(0.0, 3.5, 0.0), Vec3::splat(0.25), heavy());
    sim.run(300);
    for p in parts {
        assert!((sim.at(p).position.y - 3.1).abs() < 0.02);
    }
    assert!(sim.rb(beam).sleeping && sim.rb(load).sleeping);
}

#[test]
fn every_part_is_stopped_by_thin_walls() {
    for speed in [30.0, 90.0, 180.0] {
        let mut sim = Sim::default();
        sim.wall(v(6.0, 0.0, 0.0), Vec3::new(0.02, 20.0, 20.0));
        let fast = RigidBody {
            velocity: Vec3::X * speed,
            ..WEIGHTLESS
        };
        // The centre of mass is far behind the leading part.
        let body = sim.cube(v(0.0, 0.0, 0.0), Vec3::splat(0.4), fast);
        let nose = part(&mut sim, body, v(2.0, 0.0, 0.0), Vec3::splat(0.1));
        for _ in 0..60 {
            sim.run(1);
            for e in [body, nose] {
                assert!(sim.at(e).position.x < 6.0, "{speed}: {:?}", sim.at(e));
            }
        }
    }
}

#[test]
fn spinning_arm_does_not_sweep_through_a_wall() {
    let mut sim = Sim::default();
    sim.wall(v(0.0, 2.2, 0.0), Vec3::new(20.0, 0.05, 5.0));
    let spin = RigidBody {
        angular_velocity: Vec3::Z * 40.0,
        mass: 5.0,
        ..WEIGHTLESS
    };
    let hub = sim.cube(v(0.0, 0.0, 0.0), Vec3::splat(0.6), spin);
    let tips = [3.0, -3.0].map(|x| part(&mut sim, hub, v(x, 0.0, 0.0), Vec3::splat(0.1)));
    for step in 0..120 {
        sim.run(1);
        for tip in tips {
            assert!(sim.at(tip).position.y < 2.2, "{step}: {:?}", sim.at(tip));
        }
    }
}

#[test]
fn hinge_holds_a_part_of_a_body() {
    let mut sim = Sim::with_floor(6);
    // The hinge sits on a part that is turned and off the centre of its body.
    let base = sim.cube(v(0.0, 1.5, 0.0), Vec3::new(1.0, 0.5, 1.0), heavy());
    let post = part(&mut sim, base, v(0.6, 3.0, 0.0), Vec3::new(0.1, 1.0, 0.1));
    turn(&mut sim, post, Quat::from_euler_yxz(0.7, 0.0, 0.2));
    let gate = sim.cube(v(1.2, 3.0, 0.0), Vec3::new(0.3, 0.4, 0.05), heavy());
    let handle = part(&mut sim, gate, v(1.4, 3.0, 0.1), Vec3::splat(0.05));
    turn(&mut sim, handle, Quat::from_euler_yxz(-0.4, 1.1, 0.5));
    let pivot = v(0.8, 3.0, 0.0);
    // Owner is a part as well.
    let joint = Joint::connect(
        &sim.world,
        handle,
        Some(post),
        JointKind::Hinge,
        pivot,
        Vec3::Y,
    );
    let motor = Joint {
        motor_speed: 60.0,
        motor_torque: 20.0,
        ..joint.unwrap()
    };
    sim.world.insert(handle, motor);
    for step in 1..=120 {
        sim.run(1);
        let g = sim.at(gate);
        let edge = g.position + g.rotation.rotate_vec3(Vec3::X * -0.4).as_dvec3();
        assert!((edge - pivot).length() < 0.03, "{step}: {edge:?}");
        let up = g.rotation.rotate_vec3(Vec3::Y);
        assert!(up.y > 0.999, "{step}: {up:?}");
    }
    let angle = motor.angle(sim.at(post).rotation, sim.at(handle).rotation);
    assert!((angle - 120.0).abs() < 4.0, "{angle}");
}

#[test]
fn moved_part_wakes_its_body_and_a_moved_body_takes_its_parts() {
    let mut sim = Sim::with_floor(8);
    let (seat, parts) = chair(&mut sim, 0.0);
    sim.run(240);
    assert!(sim.rb(seat).sleeping);

    // The whole chair is put elsewhere.
    let rest = local(&sim, seat, parts[2]);
    let tr = sim.world.get_mut::<TransformComponent>(seat).unwrap();
    tr.position += v(3.0, 0.5, 0.0);
    sim.run(1);
    assert!(!sim.rb(seat).sleeping);
    assert_attached(&sim, seat, parts[2], rest);
    sim.run(240);
    assert!(sim.rb(seat).sleeping);

    // Two legs are shortened, so it falls to that side.
    for leg in [parts[1], parts[3]] {
        let tr = sim.world.get_mut::<TransformComponent>(leg).unwrap();
        tr.position.y += 0.4;
    }
    sim.run(120);
    let up = sim.at(seat).rotation.rotate_vec3(Vec3::Y);
    assert!(up.x < -0.2, "{up:?}");
}

#[test]
fn part_with_its_own_body_or_without_a_parent_is_on_its_own() {
    let mut sim = Sim::with_floor(8);
    let (seat, parts) = chair(&mut sim, 0.0);
    sim.run(240);
    // Taking a leg out and giving it a body lets it fall over separately.
    sim.world.remove::<Parent>(parts[1]);
    let free = BoxCollider {
        half_extents: Vec3::new(0.05, 0.5, 0.05),
        is_static: false,
    };
    sim.world.insert(parts[1], free);
    let away = RigidBody {
        velocity: Vec3::new(-3.0, 0.0, -3.0),
        ..heavy()
    };
    sim.world.insert(parts[1], away);
    sim.run(300);
    assert!((sim.at(parts[1]).position.y - 1.05).abs() < 0.03);
    assert!(sim.at(seat).position.y > 1.5);
    // A lost body leaves its static parts standing where they are.
    let leg = sim.at(parts[3]).position;
    sim.world.despawn(seat);
    sim.run(30);
    assert_eq!(sim.at(parts[3]).position, leg);
    // A loop of parents belongs to nobody.
    sim.world.insert(parts[2], Parent { entity: parts[3] });
    sim.world.insert(parts[3], Parent { entity: parts[2] });
    assert_eq!(body_of(&sim.world, parts[2]), None);
    sim.run(1);
}

#[test]
fn no_drift_after_a_long_tumble() {
    let mut sim = Sim::default();
    let far = v(200_000.0, 5_000.0, -300_000.0);
    let spin = RigidBody {
        angular_velocity: Vec3::new(3.0, 5.0, 1.0),
        ..WEIGHTLESS
    };
    let body = sim.cube(far, Vec3::new(0.5, 0.2, 0.3), spin);
    let p = part(&mut sim, body, far + v(0.7, 0.4, 0.0), Vec3::splat(0.2));
    let rest = local(&sim, body, p);
    sim.run(20_000);
    assert_attached(&sim, body, p, rest);
}

#[test]
fn rays_and_characters_meet_the_parts() {
    let mut sim = Sim::with_floor(8);
    let table = sim.cube(v(0.0, 2.1, 0.0), Vec3::new(1.5, 0.1, 1.5), heavy());
    for (x, z) in [(-1.3, -1.3), (1.3, -1.3), (-1.3, 1.3), (1.3, 1.3)] {
        part(&mut sim, table, v(x, 1.5, z), Vec3::new(0.1, 0.5, 0.1));
    }
    let step = part(&mut sim, table, v(0.0, 2.4, 0.0), Vec3::new(0.4, 0.2, 0.4));
    sim.world.get_mut::<BoxCollider>(step).unwrap().is_static = false;
    let ray = v2_math::Ray::new(v(0.0, 6.0, 0.0), Vec3::NEG_Y);
    match pick_entity_or_voxel(&sim.world, &sim.voxels, ray, 20.0) {
        Some(PickHit::Entity { entity, .. }) => assert_eq!(entity, step),
        other => panic!("{other:?}"),
    }
    let player = sim.player(v(0.0, 4.0, 0.0));
    sim.run(120);
    let feet = sim.at(player).position.y - 0.85;
    assert!((feet - 2.6).abs() < 0.03, "{feet}");
    assert!(
        sim.world
            .get::<CharacterController>(player)
            .unwrap()
            .grounded
    );
}

#[test]
fn storage_order_of_parts_does_not_matter() {
    let run = |reversed: bool| {
        let mut sim = Sim::with_floor(8);
        let (seat, parts) = chair(&mut sim, 0.0);
        if reversed {
            for &p in parts.iter().rev() {
                let parent = sim.world.remove::<Parent>(p).unwrap();
                sim.world.insert(p, parent);
                let c = sim.world.remove::<BoxCollider>(p).unwrap();
                sim.world.insert(p, c);
            }
        }
        sim.world.get_mut::<RigidBody>(seat).unwrap().velocity = Vec3::new(2.0, 3.0, 1.0);
        sim.run(90);
        sim.at(seat)
    };
    assert_eq!(run(false), run(true));
}

#[test]
fn turned_part_alone_moves_like_a_turned_box() {
    let q = Quat::from_axis_angle(Vec3::new(1.0, 2.0, 0.5).normalize(), 0.9);
    let spin = RigidBody {
        angular_velocity: Vec3::new(4.0, 1.0, -3.0),
        ..WEIGHTLESS
    };
    let half = Vec3::new(0.1, 0.4, 0.9);
    let mut plain = Sim::default();
    let whole = plain.cube(v(0.0, 0.0, 0.0), half, spin);
    turn(&mut plain, whole, q);
    let mut sim = Sim::default();
    let root = sim.world.spawn();
    let at = TransformComponent::from_position(v(0.3, 0.0, 0.0));
    sim.world.insert(root, at);
    sim.world.insert(root, spin);
    let p = part(&mut sim, root, v(0.0, 0.0, 0.0), half);
    turn(&mut sim, p, q);
    for step in 0..180 {
        plain.run(1);
        sim.run(1);
        let (a, b) = (sim.at(p), plain.at(whole));
        assert!((a.position - b.position).length() < 1e-3, "{step}");
        assert!(a.rotation.dot(b.rotation).abs() > 1.0 - 1e-4, "{step}");
    }
}

#[test]
fn joint_inside_a_body_does_nothing() {
    for kind in [JointKind::Spring, JointKind::Weld, JointKind::Point] {
        let mut sim = Sim::default();
        let body = sim.cube(v(0.0, 0.0, 0.0), HALF, WEIGHTLESS);
        let ends = [v(1.0, 0.0, 0.0), v(0.0, 2.0, 0.0)].map(|at| part(&mut sim, body, at, HALF));
        let joint = Joint::connect(
            &sim.world,
            ends[0],
            Some(ends[1]),
            kind,
            DVec3::ZERO,
            Vec3::Y,
        );
        let pulling = Joint {
            anchor: Vec3::X,
            rest_length: 0.0,
            stiffness: 500.0,
            ..joint.unwrap()
        };
        sim.world.insert(ends[0], pulling);
        sim.run(60);
        assert_eq!(sim.at(body).position, DVec3::ZERO, "{kind:?}");
    }
}

#[test]
fn immovable_body_and_character_keep_what_hangs_on_them_free() {
    let mut sim = Sim::with_floor(6);
    // A body with a static collider does not move, so its parts are ordinary statics.
    let fixed = sim.collider(v(0.0, 3.0, 0.0), HALF, true, Some(heavy()));
    let shelf = part(&mut sim, fixed, v(1.0, 3.0, 0.0), Vec3::new(0.5, 0.1, 0.5));
    let load = sim.cube(v(1.1, 3.6, 0.0), Vec3::splat(0.2), heavy());
    // A character below a body still walks by itself.
    let raft = sim.cube(v(-3.0, 1.25, 0.0), Vec3::new(1.0, 0.25, 1.0), heavy());
    let player = sim.player(v(-3.0, 3.5, 0.0));
    sim.world.insert(player, Parent { entity: raft });
    sim.run(90);
    assert_eq!(body_of(&sim.world, shelf), None);
    assert!((sim.at(load).position.y - 3.3).abs() < 0.02);
    assert!((sim.at(player).position.y - 2.35).abs() < 0.02);
}

#[test]
fn tall_stack_of_assemblies_falls_asleep() {
    let mut sim = Sim::with_floor(6);
    let half = Vec3::new(0.25, 0.25, 0.5);
    let bricks: Vec<_> = (0..12)
        .map(|i| {
            let y = 1.25 + 0.5 * i as f64;
            let brick = sim.cube(v(-0.25, y, 0.0), half, heavy());
            part(&mut sim, brick, v(0.25, y, 0.0), half);
            brick
        })
        .collect();
    sim.run(120);
    assert!(bricks.iter().all(|&b| sim.rb(b).sleeping));
    assert!((sim.at(bricks[11]).position - v(-0.25, 6.75, 0.0)).length() < 0.15);
}

#[test]
fn landing_on_several_parts_adds_no_energy() {
    for restitution in [0.5, 1.0] {
        let mut sim = Sim::with_floor(6);
        let (seat, parts) = chair(&mut sim, 0.0);
        for e in parts.into_iter().chain([seat]) {
            let tr = sim.world.get_mut::<TransformComponent>(e).unwrap();
            tr.position.y += 5.0;
        }
        sim.world.get_mut::<RigidBody>(seat).unwrap().restitution = restitution;
        let (mut down, mut up) = (0.0f32, 0.0f32);
        for _ in 0..90 {
            sim.run(1);
            let speed = sim.rb(seat).velocity.y;
            if up == 0.0 && speed < 0.0 {
                down = -speed;
            }
            up = up.max(speed);
        }
        assert!(down > 5.0 && up > 0.5 * restitution * down, "{down} {up}");
        assert!(up < restitution * down * 1.02 + 0.1, "{down} {up}");
    }
}

#[test]
fn parts_can_hang_on_each_other_in_a_long_chain() {
    let mut sim = Sim::with_floor(4);
    let root = sim.cube(v(0.0, 3.0, 0.0), Vec3::splat(0.1), heavy());
    let mut last = root;
    for i in 1..=100 {
        last = part(
            &mut sim,
            last,
            v(0.0, 3.0 + 0.2 * i as f64, 0.0),
            Vec3::splat(0.1),
        );
    }
    sim.run(30);
    assert_eq!(body_of(&sim.world, last), Some(root));
    let gap = sim.at(last).position - sim.at(root).position;
    assert!((gap.length() - 20.0).abs() < 1e-3, "{gap:?}");
    assert!(sim.at(root).position.y < 2.5);
}

#[test]
fn joined_post_does_not_stop_the_blade() {
    let mut sim = Sim::default();
    let post = sim.wall(v(0.0, 0.0, 0.0), Vec3::new(0.3, 3.0, 0.3));
    let spin = RigidBody {
        angular_velocity: Vec3::Z * 6.0,
        ..WEIGHTLESS
    };
    let at = v(0.0, 2.0, 0.0);
    let hub = sim.cube(at, Vec3::splat(0.2), spin);
    for x in [-1.2, 1.2] {
        part(&mut sim, hub, v(x, 2.0, 0.0), Vec3::new(1.0, 0.1, 0.1));
    }
    let hinge = Joint::connect(&sim.world, hub, Some(post), JointKind::Hinge, at, Vec3::Z);
    sim.world.insert(hub, hinge.unwrap());
    for _ in 0..200 {
        sim.run(1);
        assert!((sim.at(hub).position - at).length() < 0.01);
    }
    assert!((sim.rb(hub).angular_velocity.z - 6.0).abs() < 0.1);
}

#[test]
fn spinning_body_keeps_its_motion_when_parts_come_and_go() {
    let spin = RigidBody {
        angular_velocity: Vec3::Z * 6.0,
        ..WEIGHTLESS
    };
    let mut sim = Sim::default();
    let body = sim.cube(v(0.0, 0.0, 0.0), HALF, spin);
    let far = part(&mut sim, body, v(4.0, 0.0, 0.0), HALF);
    // The common centre rests, so the body circles it at 2 m.
    sim.run(10);
    let before = sim.at(body).position;
    sim.world.remove::<Parent>(far);
    sim.run(1);
    let speed = (sim.at(body).position - before).length() as f32 / DT;
    assert!((speed - 12.0).abs() < 0.2, "{speed}");
    assert!((sim.rb(body).velocity.length() - 12.0).abs() < 0.2);

    // The other way round: what spins in place does not start to fly away.
    let mut sim = Sim::default();
    let body = sim.cube(v(0.0, 0.0, 0.0), HALF, spin);
    sim.run(10);
    part(&mut sim, body, v(4.0, 0.0, 0.0), HALF);
    let before = sim.at(body).position;
    sim.run(1);
    assert!((sim.at(body).position - before).length() < 0.02);
}

#[test]
fn wheel_turned_by_the_game_stays_on_a_teleported_car() {
    let mut sim = Sim::with_floor(6);
    let car = sim.cube(v(0.0, 1.5, 0.0), HALF, heavy());
    let wheel = part(&mut sim, car, v(0.8, 1.6, 0.0), Vec3::splat(0.2));
    for step in 0..60 {
        let tr = sim.world.get_mut::<TransformComponent>(wheel).unwrap();
        tr.rotation = tr.rotation * Quat::from_axis_angle(Vec3::X, 0.1);
        if step == 30 {
            let tr = sim.world.get_mut::<TransformComponent>(car).unwrap();
            tr.position += v(0.0, 20.0, 0.0);
        }
        sim.run(1);
    }
    let (at, turn) = local(&sim, car, wheel);
    assert!((at - Vec3::new(0.8, 0.1, 0.0)).length() < 1e-3, "{at:?}");
    assert!(turn.dot(Quat::from_axis_angle(Vec3::X, 6.0)).abs() > 0.999);
}

#[test]
fn sleeping_body_notices_what_happens_to_its_hook() {
    for case in 0..3 {
        let mut sim = Sim::with_floor(6);
        let crate_ = sim.cube(v(0.0, 4.0, 0.0), HALF, heavy());
        let other = sim.cube(v(3.0, 1.5, 0.0), HALF, heavy());
        let hook = sim.world.spawn();
        let at = v(0.0, 4.8, 0.0);
        sim.world
            .insert(hook, TransformComponent::from_position(at));
        sim.world.insert(hook, Parent { entity: crate_ });
        let weld = Joint::connect(&sim.world, hook, None, JointKind::Weld, at, Vec3::Y);
        sim.world.insert(hook, weld.unwrap());
        sim.run(200);
        assert!(sim.rb(crate_).sleeping);
        assert!((sim.at(crate_).position.y - 4.0).abs() < 0.05);
        let expected = match case {
            0 => {
                sim.world.insert(hook, Parent { entity: other });
                1.5
            }
            1 => {
                sim.world.remove::<Parent>(hook);
                1.5
            }
            _ => {
                let tr = sim.world.get_mut::<TransformComponent>(hook).unwrap();
                tr.position.y -= 1.0;
                5.0
            }
        };
        sim.run(200);
        let y = sim.at(crate_).position.y;
        assert!((y - expected).abs() < 0.05, "{case}: {y}");
    }
}

#[test]
fn what_a_character_carries_is_not_a_part_of_its_vehicle() {
    let mut sim = Sim::with_floor(6);
    let car = sim.cube(v(0.0, 1.5, 0.0), HALF, heavy());
    let player = sim.player(v(0.0, 2.9, 0.0));
    sim.world.insert(player, Parent { entity: car });
    let hat = part(&mut sim, player, v(0.0, 4.2, 0.0), Vec3::splat(0.2));
    assert_eq!(body_of(&sim.world, hat), None);
    assert_eq!(body_of(&sim.world, player), None);
}

#[test]
fn small_part_on_a_long_arm_does_not_pass_a_thin_wall() {
    for (spin, speed, arm, tilt) in [
        (20.0, 150.0, 3.0, 0.6),
        (40.0, 150.0, 3.0, 0.0),
        (80.0, 60.0, 6.0, 1.3),
    ] {
        let mut sim = Sim::default();
        sim.wall(v(0.0, 7.5, 0.0), Vec3::new(20.0, 0.03, 20.0));
        let moving = RigidBody {
            velocity: Vec3::Y * speed,
            angular_velocity: Vec3::Z * spin,
            ..WEIGHTLESS
        };
        let q = Quat::from_rotation_z(tilt);
        let hub = sim.cube(v(0.0, 0.0, 0.0), Vec3::splat(0.3), moving);
        turn(&mut sim, hub, q);
        let ends = [arm, -arm].map(|x| {
            let at = q.rotate_vec3(Vec3::X * x).as_dvec3();
            part(&mut sim, hub, at, Vec3::splat(0.03))
        });
        for _ in 0..60 {
            sim.run(1);
            for e in ends {
                assert!(sim.at(e).position.y < 7.6, "{spin} {speed} {arm}");
            }
        }
    }
}

#[test]
fn a_spinning_arm_does_not_work_its_way_into_a_wall() {
    // Its ends go around in curves, which a contact takes for straight ways.
    let mut ceiling = VoxelWorld::new();
    for at in 0..80 * 80 {
        let cell = IVec3::new(at / 80 - 40, 6, at % 80 - 40);
        ceiling.set_block(cell, BlockId::STONE);
    }
    let mut random = random();
    let mut dir = || Vec3::new(random(), random(), random()).normalize_or_zero();
    for i in 0..300 {
        let mut sim = Sim::default();
        let (at, half) = (v(0.0, 6.05, 0.0), Vec3::new(40.0, 0.05, 40.0));
        match i % 3 {
            0 => _ = sim.wall(at, half),
            1 => _ = mesh(&mut sim, at, closed(half)),
            _ => sim.voxels = ceiling.clone(),
        }
        let (way, spin, q) = (dir(), dir(), Quat::from_axis_angle(dir(), 3.0 * dir().x));
        let moving = RigidBody {
            velocity: Vec3::new(way.x, way.y.abs().max(0.3), way.z).normalize() * 12.0,
            angular_velocity: spin * 50.0,
            ..WEIGHTLESS
        };
        let hub = sim.cube(DVec3::ZERO, Vec3::splat(0.3), moving);
        turn(&mut sim, hub, q);
        let ends = [3.0, -3.0].map(|x| {
            let at = q.rotate_vec3(Vec3::X * x).as_dvec3();
            part(&mut sim, hub, at, Vec3::splat(0.04))
        });
        for step in 0..160 {
            sim.run(1);
            let high = ends.map(|e| sim.at(e).position.y);
            assert!(high[0].max(high[1]) < 6.001, "{i} {step}: {high:?}");
        }
    }
}

#[test]
fn furniture_of_boards_is_pushed_like_a_box() {
    for mass in [10.0f32, 20.0, 25.0] {
        let way = |boards: bool| {
            let mut sim = Sim::with_floor(14);
            let rb = RigidBody {
                mass,
                ..RigidBody::default()
            };
            let place = |x: f64, y: f64| v(-9.0 + x, 1.6 + y, 0.0);
            let e = if boards {
                let e = sim.cube(place(0.0, -0.58), Vec3::new(0.15, 0.02, 0.5), rb);
                let mut board = |x: f64, y: f64, z: f64, half| {
                    let part = sim.wall(place(x, y) + v(0.0, 0.0, z), half);
                    sim.world.insert(part, Parent { entity: e });
                };
                for i in 1..=6 {
                    // Set back behind the front, so that they never touch what pushes.
                    let y = -0.58 + 0.19 * i as f64;
                    board(0.01, y, 0.0, Vec3::new(0.13, 0.02, 0.45));
                }
                board(0.0, 0.0, 0.48, Vec3::new(0.15, 0.56, 0.02));
                board(0.0, 0.0, -0.48, Vec3::new(0.15, 0.56, 0.02));
                board(0.13, 0.0, 0.0, Vec3::new(0.02, 0.56, 0.45));
                board(-0.13, 0.0, 0.0, Vec3::new(0.02, 0.56, 0.45));
                e
            } else {
                sim.cube(place(0.0, 0.0), Vec3::new(0.15, 0.6, 0.5), rb)
            };
            let player = sim.player(v(-10.0, 1.85, 0.0));
            sim.run(30);
            let from = sim.at(e).position.x;
            (0..180).for_each(|_| sim.walk(player, (3.0, 0.0)));
            sim.at(e).position.x - from
        };
        let ways = [way(true), way(false)];
        assert!(ways[0] > 0.9 * ways[1] && ways[0] > 5.0, "{mass}: {ways:?}");
    }
}

#[test]
fn a_hull_scaled_down_to_nothing_leaves_the_parts() {
    let mut sim = Sim::with_floor(4);
    let hull = sim.cube(v(0.0, 4.0, 0.0), HALF, RigidBody::default());
    let part = sim.wall(v(0.0, 3.0, 0.0), HALF);
    sim.world.insert(part, Parent { entity: hull });
    sim.world.get_mut::<TransformComponent>(hull).unwrap().scale = Vec3::ZERO;
    let load = sim.cube(v(0.0, 4.5, 0.0), HALF * 0.6, RigidBody::default());
    sim.run(120);
    let heights = [part, hull, load].map(|e| sim.at(e).position.y);
    for (y, right) in heights.into_iter().zip([1.5, 2.5, 2.3]) {
        assert!((y - right).abs() < 0.02, "{heights:?}");
    }
}

#[test]
fn a_lift_whose_mesh_is_missing_stays_where_it_is() {
    let mut sim = Sim::with_floor(4);
    let lift = sim.world.spawn();
    let at = TransformComponent::from_position(v(0.0, 5.0, 0.0));
    sim.world.insert(lift, at);
    sim.world.insert(lift, v2_physics::MeshCollider::default());
    sim.world.insert(lift, RigidBody::default());
    let railing = sim.wall(v(0.0, 6.0, 0.0), HALF);
    sim.world.insert(railing, Parent { entity: lift });
    sim.run(60);
    assert_eq!(sim.at(lift).position.y, 5.0);
    assert_eq!(sim.at(railing).position.y, 6.0);
}
