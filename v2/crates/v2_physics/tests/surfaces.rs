//! What friction, bounce, damping and gravity do that belong to one object.
mod common;

use common::*;
use v2_ecs::{Entity, Parent, TransformComponent};
use v2_math::{DVec3, Quat, Vec3};
use v2_physics::{BoxCollider, Physics, RigidBody, Surface};

const G: f32 = 20.0;

fn surface(friction: f32, restitution: f32) -> Surface {
    Surface {
        friction,
        restitution,
    }
}

fn body(friction: f32, restitution: f32) -> RigidBody {
    RigidBody {
        friction,
        restitution,
        ..RigidBody::default()
    }
}

/// Large floor at `y = 0` made of a box or of triangles.
fn floor(sim: &mut Sim, of_triangles: bool, surface: Option<Surface>) -> Entity {
    let half = Vec3::new(40.0, 0.5, 40.0);
    let e = match of_triangles {
        true => mesh(sim, v(0.0, -0.5, 0.0), closed(half)),
        false => sim.wall(v(0.0, -0.5, 0.0), half),
    };
    if let Some(surface) = surface {
        sim.world.insert(e, surface);
    }
    e
}

/// How far a crate slides that starts at `speed`, and how fast it is after a second.
fn slide(sim: &mut Sim, friction: f32, speed: f32) -> (f32, f32) {
    let rb = RigidBody {
        velocity: Vec3::X * speed,
        ..body(friction, 0.0)
    };
    let e = sim.cube(v(-20.0, 0.5, 0.0), HALF, rb);
    sim.run(60);
    let after = sim.rb(e).velocity.x;
    sim.run(240);
    ((sim.at(e).position.x + 20.0) as f32, after)
}

#[test]
fn a_floor_with_a_surface_decides_the_friction() {
    for of_triangles in [false, true] {
        let mut sim = Sim::default();
        floor(&mut sim, of_triangles, Some(surface(0.0, 0.0)));
        let (_, speed) = slide(&mut sim, 1.5, 3.0);
        assert!((speed - 3.0).abs() < 1e-3, "{of_triangles}: {speed}");
        let mut sim = Sim::default();
        floor(&mut sim, of_triangles, Some(surface(0.5, 0.0)));
        let (way, speed) = slide(&mut sim, 0.0, 6.0);
        let wanted = 36.0 / (2.0 * 0.5 * G);
        assert!((way / wanted - 1.0).abs() < 0.03, "{of_triangles}: {way}");
        assert!(speed.abs() < 1e-2, "{of_triangles}: {speed}");
    }
    // Between two bodies the rougher one counts.
    for frictions in [(0.0, 0.8), (0.8, 0.0)] {
        let mut sim = Sim::default();
        let half = Vec3::new(3.0, 0.5, 3.0);
        let heavy = RigidBody {
            mass: 1e4,
            ..body(frictions.0, 0.0)
        };
        floor(&mut sim, false, None);
        sim.cube(v(0.0, 0.5, 0.0), half, heavy);
        let rb = RigidBody {
            velocity: Vec3::X * 3.0,
            ..body(frictions.1, 0.0)
        };
        let e = sim.cube(v(-1.0, 1.25, 0.0), HALF * 0.5, rb);
        sim.run(60);
        let way = sim.at(e).position.x + 1.0;
        assert!((way - 9.0 / 32.0).abs() < 0.03, "{frictions:?}: {way}");
    }
}

#[test]
fn the_bouncier_side_counts() {
    for of_triangles in [false, true] {
        for (ground, own) in [(0.0, 0.8), (0.8, 0.0), (0.8, 0.3)] {
            let mut sim = Sim::default();
            floor(&mut sim, of_triangles, Some(surface(0.6, ground)));
            let e = sim.ball(v(0.0, 1.25, 0.0), 0.25, body(0.6, own));
            let (mut top, mut up) = (0.0f64, false);
            for _ in 0..80 {
                sim.run(1);
                up |= sim.rb(e).velocity.y > 0.0;
                top = top.max(if up { sim.at(e).position.y - 0.25 } else { 0.0 });
            }
            assert!((top / 0.64 - 1.0).abs() < 0.05, "{ground} {own}: {top}");
        }
    }
}

#[test]
fn a_floor_without_a_surface_leaves_it_to_the_body() {
    for of_triangles in [false, true] {
        let ends = [None, Some(surface(0.45, 0.35))].map(|surface| {
            let mut sim = Sim::default();
            floor(&mut sim, of_triangles, surface);
            let rb = RigidBody {
                velocity: Vec3::new(4.0, 0.0, 1.0),
                angular_velocity: Vec3::new(1.0, 2.0, 3.0),
                ..body(0.45, 0.35)
            };
            let e = sim.cube(v(0.0, 1.5, 0.0), HALF, rb);
            sim.run(120);
            (sim.at(e).position, sim.at(e).rotation)
        });
        assert_eq!(ends[0], ends[1], "{of_triangles}");
    }
}

#[test]
fn turning_a_floor_into_ice_wakes_what_sleeps_on_it() {
    let mut sim = Sim::default();
    let ramp = floor(&mut sim, false, None);
    let turn = Quat::from_axis_angle(Vec3::Z, 15f32.to_radians());
    sim.turned(ramp, turn);
    let at = sim.at(ramp).position + turn.rotate_vec3(Vec3::Y).as_dvec3();
    let e = sim.cube(at, HALF, body(0.6, 0.0));
    sim.turned(e, turn);
    sim.run(120);
    assert!(sim.rb(e).sleeping);
    sim.world.insert(ramp, surface(0.0, 0.0));
    sim.run(1);
    assert!(!sim.rb(e).sleeping);
    sim.run(59);
    let (speed, wanted) = (sim.rb(e).velocity.length(), G * 15f32.to_radians().sin());
    assert!((speed / wanted - 1.0).abs() < 0.02, "{speed}");
}

#[test]
fn a_part_has_its_own_grip() {
    // A sledge on two runners that starts at 4 m/s. The runner at +z may be rough.
    let ride = |rough: f32| {
        let mut sim = Sim::default();
        floor(&mut sim, false, None);
        let rb = RigidBody {
            velocity: Vec3::X * 4.0,
            ..body(1.5, 0.0)
        };
        let sledge = sim.cube(v(0.0, 0.3, 0.0), Vec3::new(0.6, 0.05, 0.5), rb);
        for (z, friction) in [(-0.45, 0.0), (0.45, rough)] {
            let runner = sim.wall(v(0.0, 0.125, z), Vec3::new(0.6, 0.125, 0.05));
            sim.world.insert(runner, Parent { entity: sledge });
            sim.world.insert(runner, surface(friction, 0.0));
        }
        sim.run(30);
        (
            sim.rb(sledge).velocity.x,
            sim.at(sledge).rotation.rotate_vec3(Vec3::X),
        )
    };
    let (speed, ahead) = ride(0.0);
    assert!((speed - 4.0).abs() < 1e-2 && ahead.x > 0.9999, "{speed}");
    let (speed, ahead) = ride(0.4);
    assert!(speed < 3.5 && ahead.z > 0.1, "{speed} {ahead:?}");
}

#[test]
fn the_surface_of_a_body_wins_over_its_own_numbers() {
    let mut sim = Sim::with_floor(24);
    let rb = RigidBody {
        velocity: Vec3::X * 3.0,
        ..body(1.5, 0.0)
    };
    let e = sim.cube(v(-10.0, 1.5, 0.0), HALF, rb);
    sim.world.insert(e, surface(0.0, 0.0));
    sim.run(60);
    let speed = sim.rb(e).velocity.x;
    assert!((speed - 3.0).abs() < 1e-3, "{speed}");
}

#[test]
fn linear_damping_matches_the_formula() {
    for dt in [1.0 / 30.0, DT, 1.0 / 120.0] {
        let mut sim = Sim::default();
        let rb = RigidBody {
            velocity: Vec3::new(6.0, 0.0, 8.0),
            gravity_scale: 0.0,
            linear_damping: 1.5,
            ..RigidBody::default()
        };
        let e = sim.cube(DVec3::ZERO, HALF, rb);
        for _ in 0..(1.0 / dt).round() as i32 {
            sim.physics.step(&mut sim.world, &sim.voxels, dt);
        }
        let speed = sim.rb(e).velocity.length();
        let wanted = 10.0 * (-1.5f32).exp();
        assert!((speed - wanted).abs() < 1e-3, "{dt}: {speed}");
    }
}

#[test]
fn a_damped_fall_reaches_its_terminal_speed() {
    for scale in [1.0, 0.5, -2.0] {
        let mut sim = Sim::default();
        let rb = RigidBody {
            linear_damping: 2.0,
            gravity_scale: scale,
            ..RigidBody::default()
        };
        let e = sim.cube(DVec3::ZERO, HALF, rb);
        sim.run(240);
        let (speed, wanted) = (sim.rb(e).velocity.y, -G * scale / 2.0);
        assert!((speed / wanted - 1.0).abs() < 0.02, "{scale}: {speed}");
    }
}

#[test]
fn damping_does_not_wake_and_zero_changes_nothing() {
    let mut sim = Sim::with_floor(4);
    let e = sim.cube(v(0.0, 1.5, 0.0), HALF, RigidBody::default());
    sim.run(60);
    assert!(sim.rb(e).sleeping);
    let rb = sim.world.get_mut::<RigidBody>(e).unwrap();
    rb.linear_damping = 3.0;
    let at = sim.at(e);
    sim.run(1);
    assert!(sim.rb(e).sleeping && sim.at(e) == at);
    // A body that is not damped goes exactly its old way beside one that is.
    let ends = [false, true].map(|beside| {
        let mut sim = Sim::with_floor(8);
        let rb = RigidBody {
            velocity: Vec3::new(3.0, 0.0, 0.5),
            ..RigidBody::default()
        };
        let e = sim.cube(v(0.0, 3.0, 0.0), HALF, rb);
        if beside {
            let rb = RigidBody {
                linear_damping: 1.0,
                gravity_scale: 0.0,
                ..rb
            };
            sim.cube(v(0.0, 3.0, 4.0), HALF, rb);
        }
        sim.run(120);
        (sim.at(e), sim.rb(e))
    });
    assert_eq!(ends[0], ends[1]);
}

#[test]
fn bodies_float_and_fall_upwards() {
    let floating = |scale| RigidBody {
        gravity_scale: scale,
        restitution: 0.0,
        ..RigidBody::default()
    };
    let mut sim = Sim::default();
    let e = sim.cube(v(0.0, 2.0, 0.0), HALF, floating(0.0));
    sim.run(120);
    assert_eq!(sim.at(e).position, v(0.0, 2.0, 0.0));
    for of_triangles in [false, true] {
        for half in [HALF, Vec3::splat(0.1)] {
            for start in [-1.0, -3.0, -half.y as f64 - 0.03] {
                let mut sim = Sim::default();
                let ceiling = Vec3::new(3.0, 0.025, 3.0);
                match of_triangles {
                    true => mesh(&mut sim, v(0.0, 0.025, 0.0), closed(ceiling)),
                    false => sim.wall(v(0.0, 0.025, 0.0), ceiling),
                };
                let e = sim.cube(v(0.3, start, 0.2), half, floating(-10.0));
                sim.run(300);
                let gap = sim.at(e).position.y + half.y as f64;
                assert!(gap.abs() < 0.01, "{of_triangles} {half:?} {start}: {gap}");
                assert!(!sim.rb(e).grounded && sim.rb(e).sleeping);
            }
        }
    }
}

#[test]
fn a_ceiling_holds_what_falls_up_like_a_floor_what_falls_down() {
    for (scale, i) in (0..80).map(|i| ([1.0f32, 10.0][i % 2], i / 2)) {
        let gap = 0.002 + 0.003 * i as f64;
        let mut way = [1.0, -1.0].map(|up| {
            let mut sim = Sim::default();
            sim.wall(v(0.0, -0.5 * up, 0.0), Vec3::new(3.0, 0.5, 3.0));
            let rb = RigidBody {
                velocity: Vec3::Y * (-3.0 * up as f32),
                gravity_scale: scale * up as f32,
                restitution: 0.0,
                ..RigidBody::default()
            };
            let e = sim.cube(v(0.0, up * (0.5 + gap), 0.0), HALF, rb);
            (0..30).map(move |_| {
                sim.run(1);
                sim.at(e).position.y * up - 0.5
            })
        });
        while let [Some(a), Some(b)] = [way[0].next(), way[1].next()] {
            assert!((a - b).abs() < 1e-3, "{scale} {gap}: {a} {b}");
        }
    }
}

#[test]
fn strong_gravity_does_not_sink_bodies() {
    let shapes = [HALF, HALF * 0.2, Vec3::new(0.4, 0.03, 0.4)];
    for (ground, half, dt) in (0..18).map(|i| (i % 3, shapes[i / 3 % 3], [DT, 1.0 / 30.0][i / 9])) {
        let mut sim = Sim::with_floor(if ground == 2 { 4 } else { 0 });
        if ground < 2 {
            let slab = Vec3::new(4.0, 0.5, 4.0);
            match ground {
                0 => sim.wall(v(0.0, 0.5, 0.0), slab),
                _ => mesh(&mut sim, v(0.0, 0.5, 0.0), closed(slab)),
            };
        }
        let rb = RigidBody {
            gravity_scale: 10.0,
            restitution: 0.0,
            ..RigidBody::default()
        };
        let rest = 1.0 + half.y as f64;
        // The second one is further away than an unscaled fall goes in a step.
        let all = [(-2.0, 0.0), (0.0, 0.045), (2.0, 0.5)]
            .map(|(x, above)| sim.cube(v(x, rest + above, 0.3), half, rb));
        for step in 0..300 {
            sim.physics.step(&mut sim.world, &sim.voxels, dt);
            for e in all {
                let off = sim.at(e).position.y - rest;
                let case = (ground, half, dt, step);
                assert!(off > -0.01, "{case:?}: {off}");
                assert!(step < 60 || off < 0.01, "{case:?}: {off}");
            }
        }
    }
}

#[test]
fn no_gravity_is_too_strong_for_a_step() {
    // The way that a body looks ahead must not grow with it.
    let began = std::time::Instant::now();
    for scale in [1e4f32, 1e8, 1e20, f32::MAX, -f32::MAX] {
        let mut sim = Sim::with_floor(4);
        let rb = RigidBody {
            gravity_scale: scale,
            ..RigidBody::default()
        };
        let e = sim.cube(v(0.0, 1.5, 0.0), HALF, rb);
        sim.run(5);
        let y = sim.at(e).position.y;
        let right = if scale > 0.0 {
            (y - 1.5).abs() < 0.01
        } else {
            y > 9.0
        };
        assert!(right, "{scale}: {y}");
    }
    assert!(began.elapsed().as_secs() < 5, "{:?}", began.elapsed());
}

#[test]
fn surfaces_without_a_meaning_are_ignored() {
    let run = |odd: Option<Surface>| {
        let mut sim = Sim::default();
        floor(&mut sim, false, odd);
        let (way, _) = slide(&mut sim, 0.5, 4.0);
        way
    };
    let plain = run(None);
    for odd in [
        surface(f32::NAN, 0.0),
        surface(-1.0, 0.0),
        surface(f32::INFINITY, 0.0),
        surface(0.0, 1.1),
        surface(0.0, f32::NAN),
    ] {
        assert_eq!(run(Some(odd)), plain, "{odd:?}");
    }
    // Neither does one do anything without a collider.
    let mut sim = Sim::default();
    floor(&mut sim, false, None);
    let nothing = sim.world.spawn();
    sim.world.insert(nothing, TransformComponent::default());
    sim.world.insert(nothing, surface(0.0, 1.0));
    assert_eq!(slide(&mut sim, 0.5, 4.0).0, plain);
}

/// Sliding ways over random surfaces, shapes and time steps against the formula of a sliding mass.
#[test]
fn any_surface_slows_things_down_as_the_formula_says() {
    let mut random = random();
    let mut any = |from: f32, to: f32| from + (to - from) * (0.5 + 0.5 * random());
    for i in 0..400 {
        let (ground, own) = (any(0.05, 1.2), any(0.0, 1.5));
        let (speed, dt) = (any(1.0, 8.0), any(1.0 / 144.0, 1.0 / 40.0));
        let damping = if i % 2 == 0 { 0.0 } else { any(0.0, 3.0) };
        let set = i % 3 != 0;
        let mut sim = Sim::default();
        floor(&mut sim, i % 4 > 1, set.then(|| surface(ground, 0.0)));
        // Flat, so that nothing tips over.
        let half = Vec3::new(any(0.3, 1.0), any(0.05, 0.12), any(0.3, 1.0));
        let turn = Quat::from_rotation_y(any(-3.0, 3.0));
        let rb = RigidBody {
            velocity: Vec3::X * speed,
            linear_damping: damping,
            mass: any(0.1, 50.0),
            ..body(own, 0.0)
        };
        let e = sim.cube(v(-20.0, half.y as f64, 0.0), half, rb);
        sim.turned(e, turn);
        // The same in tiny steps for a point.
        let friction = if set { ground } else { own };
        let (mut way, mut left) = (0.0f64, speed as f64);
        let (steps, h) = (((2.0 / dt) as usize).min(300), 1e-5);
        for _ in 0..(steps as f64 * dt as f64 / h) as usize {
            left = (left - h * (friction * G) as f64 - h * damping as f64 * left).max(0.0);
            way += left * h;
        }
        for _ in 0..steps {
            sim.physics.step(&mut sim.world, &sim.voxels, dt);
        }
        let got = sim.at(e).position.x + 20.0;
        // Of the step in which it starts and the one in which it stops only a part counts.
        let off = 0.02 * way + (speed * dt) as f64 * 0.6;
        assert!((got - way).abs() < off, "{i}: {got} instead of {way}");
    }
}

#[test]
fn a_saved_sleeper_on_ice_stays_asleep() {
    let mut sim = Sim::default();
    let ground = floor(&mut sim, false, Some(surface(0.0, 0.0)));
    let e = sim.cube(v(0.0, 0.5, 0.0), HALF, RigidBody::default());
    sim.run(60);
    assert!(sim.rb(e).sleeping && sim.world.has::<BoxCollider>(ground));
    sim.physics = Physics::default();
    sim.run(5);
    assert!(sim.rb(e).sleeping);
}
