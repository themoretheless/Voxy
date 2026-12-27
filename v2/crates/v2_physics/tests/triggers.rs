//! Zones: who is inside, who came and who left.
mod common;

use common::*;
use std::sync::Arc;
use v2_ecs::{
    Entity, Parent, TransformComponent, TypeRegistry, World, capture_persist_snapshot,
    register_core_types, restore_snapshot, snapshot_from_json, snapshot_to_json,
};
use v2_math::{DVec3, Quat, Vec3};
use v2_physics::{
    BoxCollider, CapsuleCollider, CharacterController, CollisionMesh, MeshCollider, RigidBody,
    SphereCollider, Trigger, register_physics_types,
};

fn zone(sim: &mut Sim, pos: DVec3, half: Vec3) -> Entity {
    let e = sim.wall(pos, half);
    sim.world.insert(e, Trigger::default());
    e
}

/// Who is inside, who came and who left.
fn lists(sim: &Sim, zone: Entity) -> [Vec<Entity>; 3] {
    let t = sim.world.get::<Trigger>(zone).unwrap().clone();
    [t.inside, t.entered, t.left]
}

fn put(sim: &mut Sim, e: Entity, pos: DVec3) {
    sim.world.get_mut::<TransformComponent>(e).unwrap().position = pos;
}

fn floating() -> RigidBody {
    RigidBody {
        gravity_scale: 0.0,
        ..RigidBody::default()
    }
}

fn runner(sim: &mut Sim, pos: DVec3, half: f32, speed: f32) -> Entity {
    let e = sim.player(pos);
    let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
    cc.half_extents = Vec3::splat(half);
    cc.velocity.x = speed;
    e
}

#[test]
fn a_zone_lists_who_is_inside_until_he_leaves() {
    let mut sim = Sim::default();
    let gate = zone(&mut sim, DVec3::ZERO, Vec3::ONE);
    let body = sim.cube(v(3.0, 0.0, 0.0), Vec3::splat(0.25), floating());
    let (none, one) = (vec![], vec![body]);
    let mut check = |x: f64, wanted: [&Vec<Entity>; 3]| {
        put(&mut sim, body, v(x, 0.0, 0.0));
        sim.run(1);
        assert_eq!(lists(&sim, gate).each_ref(), wanted, "at {x}");
        assert_eq!(sim.at(body).position.x, x, "the zone pushed");
    };
    // At 1.25 the surfaces touch.
    check(3.0, [&none, &none, &none]);
    check(1.255, [&none, &none, &none]);
    check(1.25, [&one, &one, &none]);
    check(0.5, [&one, &none, &none]);
    check(0.0, [&one, &none, &none]);
    check(1.25, [&one, &none, &none]);
    // Who is inside is not thrown out by a hair's breadth.
    check(1.255, [&one, &none, &none]);
    check(1.3, [&none, &none, &one]);
    check(1.3, [&none, &none, &none]);
    check(1.0, [&one, &one, &none]);
}

#[test]
fn only_what_can_move_counts() {
    let mut sim = Sim::with_floor(4);
    let gate = zone(&mut sim, v(0.0, 1.5, 0.0), Vec3::new(3.0, 1.0, 3.0));
    zone(&mut sim, v(0.0, 1.5, 0.0), Vec3::ONE);
    sim.wall(v(2.0, 1.5, 0.0), HALF);
    let crate_ = sim.cube(v(-2.0, 1.5, 0.0), HALF, RigidBody::default());
    let player = sim.player(v(0.0, 1.9, 2.0));
    // A lift is moved by the game. With a RigidBody it wants to be noticed.
    let lift = sim.collider(v(0.0, 1.5, -2.0), HALF, true, Some(RigidBody::default()));
    sim.run(1);
    let all = vec![crate_, player, lift];
    assert_eq!(lists(&sim, gate), [all.clone(), all.clone(), vec![]]);
    sim.run(200);
    assert!(sim.rb(crate_).sleeping);
    assert_eq!(lists(&sim, gate), [all, vec![], vec![]]);
}

#[test]
fn a_zone_has_the_shape_and_pose_of_its_collider() {
    let mut sim = Sim::default();
    let turn = Quat::from_axis_angle(Vec3::Y, 0.7);
    let at = v(5.0, -2.0, 1e5);
    let mut zones = Vec::new();
    for kind in 0..4 {
        let e = sim.world.spawn();
        let mut tr = TransformComponent::from_position(at);
        (tr.rotation, tr.scale) = (turn, Vec3::new(4.0, 1.0, 1.0));
        match kind {
            0 => drop(sim.world.insert(e, BoxCollider::default())),
            1 => drop(sim.world.insert(e, SphereCollider::default())),
            2 => {
                tr.rotation = turn * LYING;
                tr.scale = Vec3::new(1.0, 2.0, 1.0);
                sim.world.insert(e, CapsuleCollider::default());
            }
            _ => {
                // The box around the mesh counts.
                sim.world.insert(e, MeshCollider::default());
                let mesh = CollisionMesh(Arc::new(ground(2, 0.5, |x, z| x + z)));
                sim.world.insert(e, mesh);
                tr.scale = Vec3::new(4.0, 0.5, 1.0);
            }
        }
        sim.world.insert(e, tr);
        sim.world.insert(e, Trigger::default());
        zones.push(e);
    }
    let ball = sim.ball(at, 0.1, floating());
    // Along the zone, across it, above its middle and near a corner of the box.
    for (offset, wanted) in [
        (Vec3::new(1.9, 0.0, 0.0), [true; 4]),
        (Vec3::new(2.15, 0.0, 0.0), [false; 4]),
        (Vec3::new(0.0, 0.0, 0.55), [true, true, true, true]),
        (Vec3::new(0.0, 0.0, 0.7), [false, true, false, false]),
        (Vec3::new(0.0, 0.55, 0.0), [true, true, true, true]),
        (Vec3::new(1.95, 0.45, 0.45), [true, true, false, true]),
        (Vec3::new(1.3, 0.0, 1.0), [false, true, false, false]),
    ] {
        put(&mut sim, ball, at + turn.rotate_vec3(offset).as_dvec3());
        sim.run(1);
        let found = [0, 1, 2, 3].map(|i| !lists(&sim, zones[i])[0].is_empty());
        assert_eq!(found, wanted, "{offset:?}");
    }
}

#[test]
fn nothing_fast_slips_through_unnoticed() {
    let thin = Vec3::new(0.05, 0.5, 0.5);
    let mut sim = Sim::default();
    let gate = zone(&mut sim, v(1.0, 0.0, 0.0), thin);
    let hero = runner(&mut sim, DVec3::ZERO, 0.1, 120.0);
    sim.run(1);
    assert!((sim.at(hero).position.x - 2.0).abs() < 1e-3);
    assert_eq!(lists(&sim, gate), [vec![], vec![hero], vec![hero]]);
    sim.run(1);
    assert_eq!(lists(&sim, gate), [vec![], vec![], vec![]]);

    // A wall behind the zone stops the runner.
    let mut sim = Sim::default();
    sim.wall(v(1.0, 0.0, 0.0), Vec3::new(0.1, 0.5, 0.5));
    let gate = zone(&mut sim, v(0.5, 0.0, 0.0), thin);
    let hero = runner(&mut sim, DVec3::ZERO, 0.1, 120.0);
    sim.run(1);
    assert!((sim.at(hero).position.x - 0.8).abs() < 1e-3);
    assert_eq!(lists(&sim, gate), [vec![], vec![hero], vec![hero]]);

    // The zone sits on a character that runs too, and does not notice its own bearer.
    let mut sim = Sim::default();
    let slow = runner(&mut sim, v(2.0, 0.0, 0.0), 0.1, 60.0);
    let half_extents = thin;
    let is_static = true;
    let collider = BoxCollider {
        half_extents,
        is_static,
    };
    sim.world.insert(slow, collider);
    sim.world.insert(slow, Trigger::default());
    let fast = runner(&mut sim, DVec3::ZERO, 0.1, 240.0);
    sim.run(1);
    assert_eq!(lists(&sim, slow), [vec![], vec![fast], vec![fast]]);

    // Every shape at every speed goes in once and comes out once.
    for (i, speed) in [3.0, 20.0, 70.0, 200.0].into_iter().enumerate() {
        for kind in 0..3 {
            let mut sim = Sim::default();
            let gate = zone(&mut sim, DVec3::ZERO, thin);
            let rb = RigidBody {
                velocity: Vec3::new(speed, 0.0, 0.0),
                angular_velocity: Vec3::new(1.0, 2.0, 3.0),
                ..floating()
            };
            let from = v(-3.0 - 0.13 * i as f64, 0.2, 0.1);
            let body = match kind {
                0 => sim.cube(from, Vec3::splat(0.1), rb),
                1 => sim.ball(from, 0.1, rb),
                _ => sim.capsule(from, LYING, (0.1, 0.4), rb),
            };
            let (mut came, mut left) = (0, 0);
            while sim.at(body).position.x < 3.0 {
                sim.run(1);
                let [_, entered, gone] = lists(&sim, gate);
                came += entered.len();
                left += gone.len();
                assert!(left <= came);
            }
            assert_eq!((came, left), (1, 1), "{kind} at {speed}");
        }
    }
}

#[test]
fn someone_put_elsewhere_does_not_pass_what_lies_between() {
    let mut sim = Sim::default();
    let gates = [0.0, 5.0, 10.0].map(|x| zone(&mut sim, v(x, 0.0, 0.0), Vec3::ONE));
    let body = sim.cube(DVec3::ZERO, Vec3::splat(0.25), floating());
    let hero = runner(&mut sim, v(0.0, 0.5, 0.0), 0.1, 0.0);
    sim.run(1);
    for e in [body, hero] {
        let y = sim.at(e).position.y;
        put(&mut sim, e, v(10.0, y, 0.0));
    }
    sim.run(1);
    let both = vec![body, hero];
    assert_eq!(lists(&sim, gates[0]), [vec![], vec![], both.clone()]);
    assert_eq!(lists(&sim, gates[1]), [vec![], vec![], vec![]]);
    assert_eq!(lists(&sim, gates[2]), [both.clone(), both, vec![]]);
}

#[test]
fn who_is_gone_has_left() {
    let mut sim = Sim::default();
    let gate = zone(&mut sim, DVec3::ZERO, Vec3::ONE);
    let cube = |sim: &mut Sim| sim.cube(DVec3::ZERO, Vec3::splat(0.25), floating());
    let old = cube(&mut sim);
    sim.run(1);
    // Somebody else takes the place and the number of the one who is gone.
    sim.world.despawn(old);
    let new = cube(&mut sim);
    assert_eq!((new.index, sim.world.is_alive(old)), (old.index, false));
    sim.run(1);
    assert_eq!(lists(&sim, gate), [vec![new], vec![new], vec![old]]);
    // Without a shape nobody can be inside, on either side.
    let shape = sim.world.remove::<BoxCollider>(new).unwrap();
    sim.run(1);
    assert_eq!(lists(&sim, gate), [vec![], vec![], vec![new]]);
    sim.world.insert(new, shape);
    sim.run(1);
    assert_eq!(lists(&sim, gate), [vec![new], vec![new], vec![]]);
    let shape = sim.world.remove::<BoxCollider>(gate).unwrap();
    sim.run(1);
    assert_eq!(lists(&sim, gate), [vec![], vec![], vec![new]]);
    // A zone that shrinks throws out who is no longer inside.
    sim.world.insert(gate, shape);
    put(&mut sim, new, v(1.0, 0.0, 0.0));
    sim.run(1);
    assert_eq!(lists(&sim, gate), [vec![new], vec![new], vec![]]);
    let half_extents = Vec3::splat(0.5);
    let small = BoxCollider {
        half_extents,
        ..shape
    };
    sim.world.insert(gate, small);
    sim.run(1);
    assert_eq!(lists(&sim, gate), [vec![], vec![], vec![new]]);
    // An occupied zone can go as well.
    put(&mut sim, new, DVec3::ZERO);
    sim.run(1);
    sim.world.despawn(gate);
    sim.run(2);
}

#[test]
fn nothing_bumps_into_a_zone() {
    let fall = |with_zones: bool| {
        let mut sim = Sim::with_floor(6);
        let player = sim.player(v(3.0, 4.0, 0.0));
        let crate_ = sim.cube(v(0.0, 4.0, 0.0), HALF, RigidBody::default());
        let hammer = sim.cube(v(-3.0, 4.0, 0.0), HALF, RigidBody::default());
        let head = sim.wall(v(-3.0, 5.5, 0.4), Vec3::new(0.2, 1.0, 0.2));
        sim.world.insert(head, Parent { entity: hammer });
        if with_zones {
            zone(&mut sim, v(0.0, 2.0, 0.0), Vec3::new(5.0, 0.5, 2.0));
            // One more hangs on the hammer and must not weigh anything.
            let part = zone(&mut sim, v(-4.0, 4.0, 0.0), Vec3::new(1.0, 3.0, 1.0));
            sim.world.insert(part, Parent { entity: hammer });
        }
        for _ in 0..150 {
            sim.walk(player, (-1.0, 0.3));
        }
        [player, crate_, hammer, head].map(|e| (sim.at(e).position, sim.at(e).rotation))
    };
    assert_eq!(fall(true), fall(false));

    let mut sim = Sim::default();
    let gate = zone(&mut sim, v(0.0, 0.0, -5.0), Vec3::ONE);
    assert_eq!(sim.pick(DVec3::ZERO, -Vec3::Z), None);
    let solid = sim.wall(v(0.0, 0.0, -9.0), Vec3::ONE);
    assert_eq!(sim.pick(DVec3::ZERO, -Vec3::Z), Some((solid, 8.0)));
    sim.world.remove::<Trigger>(gate);
    assert_eq!(sim.pick(DVec3::ZERO, -Vec3::Z), Some((gate, 4.0)));
}

#[test]
fn a_solid_turned_into_a_zone_lets_go() {
    let mut sim = Sim::with_floor(4);
    let shelf = sim.wall(v(0.0, 3.0, 0.0), Vec3::new(1.0, 0.1, 1.0));
    let crate_ = sim.cube(v(0.0, 3.6, 0.0), HALF, RigidBody::default());
    sim.run(120);
    assert!(sim.rb(crate_).sleeping);
    sim.world.insert(shelf, Trigger::default());
    sim.run(1);
    assert_eq!(lists(&sim, shelf)[1], [crate_]);
    sim.run(120);
    assert!((sim.at(crate_).position.y - 1.5).abs() < 0.01);
    assert_eq!(lists(&sim, shelf)[0], []);
}

#[test]
fn an_assembly_counts_as_one_body() {
    let mut sim = Sim::default();
    let gate = zone(&mut sim, DVec3::ZERO, Vec3::ONE);
    let car = sim.cube(v(5.0, 0.0, 0.0), Vec3::splat(0.2), floating());
    for x in [4.0, 3.0, 6.0] {
        let part = sim.wall(v(x, 0.0, 0.0), Vec3::splat(0.2));
        sim.world.insert(part, Parent { entity: car });
    }
    // The first part touches at 3.2, the last one leaves at -2.2.
    let mut log = Vec::new();
    let mut x = 5.0;
    while x > -3.0 {
        x -= 0.1;
        sim.world.get_mut::<RigidBody>(car).unwrap().velocity = Vec3::new(-6.0, 0.0, 0.0);
        sim.run(1);
        let [inside, entered, left] = lists(&sim, gate);
        assert!(inside.is_empty() || inside == [car]);
        for (list, what) in [(entered, "in"), (left, "out")] {
            if !list.is_empty() {
                assert_eq!(list, [car]);
                log.push((what, (sim.at(car).position.x * 10.0).round() as i32));
            }
        }
    }
    assert_eq!(log, [("in", 32), ("out", -23)]);

    // A zone that is a part goes with the body and does not list it.
    let mut sim = Sim::default();
    let drive = RigidBody {
        velocity: Vec3::new(30.0, 0.0, 0.0),
        ..floating()
    };
    let car = sim.cube(DVec3::ZERO, HALF, drive);
    let bumper = zone(&mut sim, v(1.0, 0.0, 0.0), Vec3::splat(0.6));
    sim.world.insert(bumper, Parent { entity: car });
    let other = sim.cube(v(4.0, 1.6, 0.0), HALF, floating());
    let ahead = sim.cube(v(8.0, 0.95, 0.0), Vec3::splat(0.4), floating());
    let mut seen = Vec::new();
    for _ in 0..30 {
        sim.run(1);
        seen.extend(lists(&sim, bumper)[1].clone());
    }
    assert!((sim.at(bumper).position - sim.at(car).position - v(1.0, 0.0, 0.0)).length() < 1e-2);
    assert_eq!(seen, [ahead], "{other:?} is too high");
}

#[test]
fn every_part_of_a_fast_assembly_goes_its_own_way() {
    let mut sim = Sim::default();
    let thin = Vec3::new(0.05, 0.5, 0.5);
    let rush = RigidBody {
        velocity: Vec3::new(120.0, 0.0, 0.0),
        ..floating()
    };
    let car = sim.cube(DVec3::ZERO, Vec3::splat(0.2), rush);
    for (x, z) in [(0.0, 3.0), (0.0, -3.0), (-1.0, -3.0)] {
        let part = sim.wall(v(x, 0.0, z), Vec3::splat(0.2));
        sim.world.insert(part, Parent { entity: car });
    }
    // Between the parts nothing passes. The first part on the other side has gone through when
    // the second one gets there.
    let gates = [3.0, 1.5, -1.5].map(|z| zone(&mut sim, v(1.0, 0.0, z), thin));
    let last = zone(&mut sim, v(1.0, 0.0, -3.0), thin);
    sim.run(1);
    assert!((sim.at(car).position.x - 2.0).abs() < 1e-3);
    assert_eq!(lists(&sim, gates[0]), [vec![], vec![car], vec![car]]);
    assert_eq!(lists(&sim, gates[1]), [vec![], vec![], vec![]]);
    assert_eq!(lists(&sim, gates[2]), [vec![], vec![], vec![]]);
    assert_eq!(lists(&sim, last), [vec![car], vec![car], vec![]]);
    sim.run(1);
    assert_eq!(lists(&sim, last), [vec![], vec![], vec![car]]);
}

#[test]
fn a_zone_on_a_turning_arm_misses_nobody() {
    for k in 0..24 {
        let mut sim = Sim::default();
        let spin = RigidBody {
            angular_velocity: Vec3::Y * 40.0,
            angular_damping: 0.0,
            ..floating()
        };
        let hub = sim.cube(DVec3::ZERO, HALF, spin);
        let arm = zone(&mut sim, v(2.0, 0.0, 0.0), Vec3::splat(0.1));
        sim.world.insert(arm, Parent { entity: hub });
        let angle = 0.5 + 0.23 * k as f64;
        let at = v(2.0 * angle.cos(), 0.0, -2.0 * angle.sin());
        let ball = sim.ball(at, 0.1, floating());
        let met = (0..12).any(|_| {
            sim.run(1);
            lists(&sim, arm)[1].contains(&ball)
        });
        assert!(met, "{k}");
    }
}

#[test]
fn a_body_can_be_a_zone_with_solid_parts() {
    let mut sim = Sim::with_floor(8);
    // The collider of the body itself is only the zone around it, static or not.
    let field = sim.collider(
        v(0.0, 5.0, 0.0),
        Vec3::splat(1.5),
        true,
        Some(RigidBody::default()),
    );
    sim.world.insert(field, Trigger::default());
    let core = sim.wall(v(0.0, 5.0, 0.0), HALF);
    sim.world.insert(core, Parent { entity: field });
    let near = sim.cube(v(1.8, 1.5, 0.0), HALF, RigidBody::default());
    sim.cube(v(4.0, 1.5, 0.0), HALF, RigidBody::default());
    sim.run(1);
    assert_eq!(lists(&sim, field)[0], []);
    sim.run(120);
    assert!((sim.at(field).position.y - 1.5).abs() < 0.01, "it fell");
    assert_eq!(sim.at(field).position, sim.at(core).position);
    assert_eq!(lists(&sim, field)[0], [near]);
    // Without a solid part it is no body.
    sim.world.despawn(core);
    let before = sim.at(field).position;
    sim.run(30);
    assert_eq!(sim.at(field).position, before);
}

#[test]
fn nobody_comes_and_goes_at_the_border() {
    // Changes of a zone in ten seconds.
    let changes = |sim: &mut Sim, gate: Entity, mut before: Box<dyn FnMut(&mut Sim)>| {
        let mut n = 0;
        for _ in 0..600 {
            before(sim);
            sim.run(1);
            let [_, entered, left] = lists(sim, gate);
            n += entered.len() + left.len();
        }
        n
    };

    // A plate as large as the block that it stands for, with a load that settles on it.
    let mut sim = Sim::with_floor(6);
    let plate = zone(&mut sim, v(0.0, 0.5, 0.0), HALF);
    let turn = Quat::from_axis_angle(Vec3::new(1.0, 0.4, 0.2).normalize(), 0.4);
    let dull = RigidBody {
        restitution: 0.0,
        ..RigidBody::default()
    };
    let load = sim.cube(v(0.1, 2.2, 0.1), HALF, dull);
    sim.turned(load, turn);
    sim.cube(v(0.1, 3.5, 0.1), HALF, dull);
    let n = changes(&mut sim, plate, Box::new(|_| ()));
    assert!(lists(&sim, plate)[0].contains(&load));
    assert_eq!(n, 1, "load");

    // Someone who walks along the border and back.
    let mut sim = Sim::with_floor(12);
    let gate = zone(&mut sim, v(0.0, 2.0, 0.0), Vec3::new(10.0, 1.0, 1.0));
    let hero = sim.player(v(-8.0, 1.85, 1.32));
    let mut time = 0;
    let walk = move |sim: &mut Sim| {
        time += 1;
        let cc = sim.world.get_mut::<CharacterController>(hero).unwrap();
        cc.velocity.x = if time < 300 { 3.0 } else { -3.0 };
        cc.velocity.z = 0.02 * (time as f32 * 0.7).sin();
    };
    let n = changes(&mut sim, gate, Box::new(walk));
    assert!(n <= 1, "walk {n}");

    // A slope of 20 degrees with a zone lying on it and a box that slides along inside its edge.
    let mut sim = Sim::default();
    let turn = Quat::from_axis_angle(Vec3::Z, -20f32.to_radians());
    let on_slope = |x: f32, y: f32| turn.rotate_vec3(Vec3::new(x, y, 0.0)).as_dvec3();
    let slope = sim.wall(DVec3::ZERO, Vec3::new(40.0, 0.5, 5.0));
    sim.turned(slope, turn);
    let gate = zone(&mut sim, on_slope(0.0, 1.5), Vec3::new(40.0, 0.5, 5.0));
    sim.turned(gate, turn);
    let smooth = RigidBody {
        friction: 0.0,
        gravity_scale: 0.1,
        restitution: 0.0,
        ..RigidBody::default()
    };
    let body = sim.cube(on_slope(-30.0, 0.75), Vec3::splat(0.25), smooth);
    sim.turned(body, turn);
    let n = changes(&mut sim, gate, Box::new(|_| ()));
    assert!(sim.at(body).position.x > 0.0);
    assert!(n <= 1, "slope {n}");
}

#[test]
fn a_neighbour_who_moves_along_stays_outside() {
    // Two centimetres apart at 50 m/s: a bearer of a zone and one who runs next to him.
    let mut sim = Sim::default();
    let bearer = runner(&mut sim, DVec3::ZERO, 0.3, 50.0);
    let collider = BoxCollider {
        half_extents: Vec3::splat(0.6),
        is_static: true,
    };
    sim.world.insert(bearer, collider);
    sim.world.insert(bearer, Trigger::default());
    let next = runner(&mut sim, v(0.92, 0.0, 0.0), 0.3, 50.0);
    let truck = RigidBody {
        velocity: Vec3::new(50.0, 0.0, 0.0),
        ..floating()
    };
    let car = sim.cube(v(0.0, 5.0, 0.0), HALF, truck);
    let bumper = zone(&mut sim, v(0.0, 5.0, 0.0), Vec3::splat(0.6));
    sim.world.insert(bumper, Parent { entity: car });
    sim.cube(v(1.12, 5.0, 0.0), HALF, truck);
    for _ in 0..120 {
        sim.run(1);
        assert_eq!(lists(&sim, bearer), [vec![], vec![], vec![]]);
        assert_eq!(lists(&sim, bumper), [vec![], vec![], vec![]]);
    }
    assert!(sim.at(next).position.x > 90.0 && sim.at(car).position.x > 90.0);
}

#[test]
fn a_saved_zone_knows_its_visitors() {
    let mut types = TypeRegistry::new();
    register_core_types(&mut types);
    register_physics_types(&mut types);
    let mut sim = Sim::with_floor(4);
    let gone = sim.wall(v(9.0, 0.0, 0.0), HALF);
    let gate = zone(&mut sim, v(0.0, 1.5, 0.0), Vec3::ONE);
    let body = sim.cube(v(0.0, 1.5, 0.0), HALF, RigidBody::default());
    let hero = sim.player(v(0.5, 1.9, 1.2));
    sim.run(1);
    sim.world.despawn(gone);
    sim.run(5);

    let text = snapshot_to_json(&capture_persist_snapshot(&sim.world, &types));
    let mut loaded = Sim::with_floor(4);
    // Every number is another one after loading.
    for _ in 0..7 {
        loaded.world.spawn();
    }
    let snapshot = snapshot_from_json(&text).unwrap();
    let new = restore_snapshot(&snapshot, &mut loaded.world, &types).unwrap();
    let old = sim.world.entities();
    let same = |e: Entity| new[old.iter().position(|&o| o == e).unwrap()];
    for step in 0..60 {
        let [inside, entered, left] = lists(&loaded, same(gate));
        let all: Vec<_> = lists(&sim, gate)
            .map(|l| l.into_iter().map(same).collect::<Vec<_>>())
            .into_iter()
            .collect();
        assert_eq!(all, [inside, entered, left], "{step}");
        for (sim, hero) in [(&mut sim, hero), (&mut loaded, same(hero))] {
            sim.walk(hero, (1.0, 2.0));
        }
    }
    assert_eq!(lists(&sim, gate)[0], [body]);
}

/// Many zones and visitors at once give the same as every pair alone.
#[test]
fn crowds_are_sorted_out() {
    let mut rnd = random();
    let mut place = |spread: f32| {
        let turn = Vec3::new(rnd(), rnd(), rnd());
        let at = Vec3::new(rnd(), 0.3 * rnd(), rnd()) * spread;
        let mut tr = TransformComponent::from_position(at.as_dvec3());
        tr.rotation = Quat::from_axis_angle(turn.normalize(), 3.0 * rnd());
        tr.scale = Vec3::new(1.2 + rnd(), 1.2 + rnd(), 1.2 + rnd());
        tr
    };
    let build = |world: &mut World, i: usize, tr: TransformComponent, is_zone: bool| {
        let e = world.spawn();
        world.insert(e, tr);
        match i % 3 {
            0 => drop(world.insert(e, BoxCollider::default())),
            1 => drop(world.insert(e, SphereCollider::default())),
            _ => drop(world.insert(e, CapsuleCollider::default())),
        }
        // Static colliders with a RigidBody are noticed and stay where they are put.
        match is_zone {
            true => drop(world.insert(e, Trigger::default())),
            false => drop(world.insert(e, RigidBody::default())),
        }
        e
    };
    let zones: Vec<_> = (0..25).map(|_| place(5.0)).collect();
    let visitors: Vec<_> = (0..80).map(|_| [place(6.0), place(6.0)]).collect();

    let mut sim = Sim::default();
    let all: Vec<_> = (0..80)
        .map(|i| build(&mut sim.world, i, visitors[i][0], false))
        .collect();
    let gates: Vec<_> = (0..25)
        .map(|i| build(&mut sim.world, i, zones[i], true))
        .collect();
    let mut together = Vec::new();
    for round in 0..2 {
        for (e, tr) in all.iter().zip(&visitors) {
            sim.world.insert(*e, tr[round]);
        }
        sim.run(1);
        together.push(gates.iter().map(|&g| lists(&sim, g)).collect::<Vec<_>>());
    }
    let (mut met, mut alone) = (0, vec![vec![[vec![], vec![], vec![]]; 25]; 2]);
    for (g, zone) in zones.iter().enumerate() {
        for (i, visitor) in visitors.iter().enumerate() {
            let mut sim = Sim::default();
            let gate = build(&mut sim.world, g, *zone, true);
            let e = build(&mut sim.world, i, visitor[0], false);
            for round in 0..2 {
                sim.world.insert(e, visitor[round]);
                sim.run(1);
                for (list, found) in alone[round][g].iter_mut().zip(lists(&sim, gate)) {
                    list.extend(found.iter().map(|_| all[i]));
                    met += found.len();
                }
            }
        }
    }
    assert!(met > 200, "{met}");
    assert_eq!(together, alone);
}

#[test]
fn a_zone_does_not_tell_what_carries_it() {
    let half = Vec3::splat(3.0);
    for lift in [false, true] {
        let mut sim = Sim::with_floor(6);
        let above = match lift {
            false => sim.player(v(0.0, 1.85, 0.0)),
            true => sim.collider(v(0.0, 2.0, 0.0), HALF, true, Some(RigidBody::default())),
        };
        // The zone hangs on something that hangs on the carrier.
        let hat = sim.world.spawn();
        sim.world.insert(hat, sim.at(above));
        sim.world.insert(hat, Parent { entity: above });
        let at = sim.at(above).position;
        let near = zone(&mut sim, at, half);
        sim.world.insert(near, Parent { entity: hat });
        let other = sim.cube(v(1.5, 1.5, 0.0), HALF, RigidBody::default());
        sim.run(5);
        let inside = &sim.world.get::<Trigger>(near).unwrap().inside;
        assert_eq!(*inside, [other], "{lift}");
    }
}

#[test]
fn a_mirrored_mesh_is_a_zone_like_the_original() {
    for signs in [Vec3::ONE, Vec3::new(-1.0, 1.0, 1.0), -Vec3::ONE] {
        let mut sim = Sim::with_floor(6);
        let space = closed(Vec3::new(2.0, 1.0, 2.0));
        let e = mesh(&mut sim, v(0.0, 2.0, 0.0), space);
        sim.world.get_mut::<TransformComponent>(e).unwrap().scale = signs;
        sim.world.insert(e, Trigger::default());
        let crate_ = sim.cube(v(1.0, 1.5, 0.5), HALF, RigidBody::default());
        let far = sim.cube(v(4.0, 1.5, 0.5), HALF, RigidBody::default());
        sim.run(10);
        let inside = &sim.world.get::<Trigger>(e).unwrap().inside;
        assert!(
            inside.contains(&crate_) && !inside.contains(&far),
            "{signs:?}"
        );
    }
}
