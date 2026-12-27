//! What happens where terrain is loaded piece by piece.

mod common;
use common::*;
use v2_ecs::TransformComponent;
use v2_math::{IVec3, Ray, Vec3};
use v2_physics::{CharacterController, Mover, PickHit, RigidBody, pick_entity_or_voxel};
use v2_world::{BlockId, Generator, Window};

fn window(center: [i32; 2]) -> Window {
    Window {
        generator: Generator {
            seed: 0x564f_5859,
            vegetation: false,
        },
        center,
        radius: 1,
        height: 2,
        far_radius: 0,
    }
}

fn surface(x: i32, z: i32) -> f64 {
    let column = window([0, 0]).generator.column(x as i64, z as i64);
    column.height as f64 + 1.0
}

#[test]
fn unloaded_is_not_air() {
    let mut sim = Sim::default();
    sim.voxels.enter(Some(window([0, 0])));
    // Loaded are the blocks from -32 to 47.
    let speed = v(0.0, -3.0, 0.0).as_vec3();
    let falling = RigidBody {
        velocity: speed,
        ..RigidBody::default()
    };
    let crates = [100.5, 47.5, 40.5].map(|x| sim.cube(v(x, 60.0, 0.5), HALF, falling));
    let walkers = [100.5, 40.5].map(|x| sim.player(v(x, 60.0, 4.5)));
    let lifts = [100.5, 40.5].map(|x| {
        let e = sim.wall(v(x, 70.0, 10.5), HALF);
        let velocity = v(0.0, 1.0, 0.0).as_vec3();
        sim.world.insert(
            e,
            Mover {
                velocity,
                turn: 0.0,
            },
        );
        e
    });
    sim.run(60);
    let y = |sim: &Sim, e| sim.world.get::<TransformComponent>(e).unwrap().position.y;
    // The second crate reaches over the edge.
    for e in [crates[0], crates[1], walkers[0]] {
        assert_eq!(y(&sim, e), 60.0);
    }
    assert_eq!(y(&sim, lifts[0]), 70.0);
    assert_eq!(
        sim.world.get::<RigidBody>(crates[0]).unwrap().velocity,
        speed
    );
    assert!(y(&sim, crates[2]) < 55.0 && y(&sim, walkers[1]) < 57.0);
    assert!(y(&sim, lifts[1]) > 70.5);

    sim.voxels.enter(Some(window([6, 0])));
    sim.run(400);
    let ground = surface(100, 0);
    let lies = y(&sim, crates[0]) - 0.5 - ground;
    // It can lie on the edge of a higher block beside.
    assert!((-0.01..=2.1).contains(&lies), "{lies}");
    let cc = sim.world.get::<CharacterController>(walkers[0]).unwrap();
    assert!(cc.grounded && y(&sim, walkers[0]) < 40.0);
}

#[test]
fn who_waits_wakes_nobody() {
    let mut sim = Sim::default();
    sim.voxels.enter(Some(window([0, 0])));
    let flying = RigidBody {
        velocity: v(-3.0, 0.0, 0.0).as_vec3(),
        ..RigidBody::default()
    };
    let asleep = RigidBody {
        sleeping: true,
        ..RigidBody::default()
    };
    sim.wall(v(46.0, 59.5, 0.5), HALF);
    let sleeper = sim.cube(v(46.45, 60.5, 0.5), HALF, asleep);
    sim.cube(v(47.5, 60.5, 0.5), HALF, flying);
    sim.run(10);
    assert!(sim.rb(sleeper).sleeping);
    sim.voxels.enter(Some(window([1, 0])));
    sim.run(2);
    assert!(!sim.rb(sleeper).sleeping);
}

#[test]
fn rays_do_not_go_through_unknown_terrain() {
    let mut sim = Sim::default();
    sim.wall(v(60.5, 60.5, 0.5), HALF);
    let ray = Ray::new(v(0.5, 60.5, 0.5), Vec3::X);
    let hit = |sim: &Sim| pick_entity_or_voxel(&sim.world, &sim.voxels, ray, 100.0);
    assert!(matches!(hit(&sim), Some(PickHit::Entity { .. })));
    sim.voxels.enter(Some(window([0, 0])));
    assert_eq!(hit(&sim), None);
    sim.voxels.enter(Some(window([1, 0])));
    assert!(matches!(hit(&sim), Some(PickHit::Entity { .. })));
}

#[test]
fn only_blocks_of_its_own_wake_a_sleeper() {
    let mut sim = Sim::default();
    sim.voxels.enter(Some(window([0, 0])));
    let place = |x: i32, z: i32| IVec3::new(x, surface(x, z) as i32, z);
    let e = sim.cube(
        place(5, 5).as_dvec3() + v(0.5, 2.0, 0.5),
        HALF,
        RigidBody::default(),
    );
    // The chunk remembers that it was edited, also while it is away.
    sim.voxels.set_block(place(12, 12), BlockId::STONE);
    sim.run(300);
    let sleeps = |sim: &Sim| sim.world.get::<RigidBody>(e).unwrap().sleeping;
    assert!(sleeps(&sim));
    // A lamp in the next chunk only changes the light here.
    let light = |sim: &Sim| sim.voxels.light_at(place(15, 5));
    let before = light(&sim);
    sim.voxels.set_block(place(17, 5), BlockId::GLOW_AMBER);
    sim.voxels.relight();
    assert_ne!(light(&sim), before);
    sim.run(2);
    assert!(sleeps(&sim));
    // Neither does it wake up when it is left and found again.
    for center in [[9, 0], [0, 0]] {
        sim.voxels.enter(Some(window(center)));
        sim.run(2);
        assert!(sleeps(&sim));
    }
    let under = sim.at(e).position - v(0.0, 1.0, 0.0);
    sim.voxels.set_block(under.floor(), BlockId::AIR);
    sim.run(2);
    assert!(!sleeps(&sim));
}

/// Hills of blocks, walked over in the same way next to the origin and 100 km away.
#[test]
fn far_from_origin_walks_the_same() {
    let walk = |far: i32| {
        let mut sim = Sim::default();
        let land = window([0, 0]).generator;
        for (x, z) in (-4..60).flat_map(|x| (-4..4).map(move |z| (x, z))) {
            let height = land.column(x as i64 * 3, z as i64 * 3).height as i32;
            for y in 0..=height {
                sim.voxels
                    .set_block(IVec3::new(far + x, y, far + z), BlockId::STONE);
            }
        }
        let start = v(far as f64 + 0.5, 34.0, far as f64 + 0.5);
        let e = sim.player(start);
        sim.world
            .get_mut::<CharacterController>(e)
            .unwrap()
            .step_height = 1.01;
        let mut path = Vec::new();
        for i in 0..600 {
            let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
            (cc.velocity.x, cc.velocity.z) = (5.0, (i as f32 * 0.02).sin());
            sim.run(1);
            path.push(sim.at(e).position - start);
        }
        path
    };
    let (near, far) = (walk(0), walk(100_000));
    let apart = near.iter().zip(&far).map(|(a, b)| (*a - *b).length());
    let worst = apart.fold(0.0, f64::max);
    assert!(near.last().unwrap().x > 20.0);
    assert!(worst < 1e-3, "{worst}");
}
