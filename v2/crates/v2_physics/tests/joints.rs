//! Behaviour of joints and motors that games rely on, checked over whole simulations.
mod common;

use common::*;
use std::f32::consts::PI;
use v2_ecs::{Entity, TransformComponent, TypeRegistry, capture_scene_snapshot, restore_snapshot};
use v2_math::{DVec3, Quat, Vec3};
use v2_physics::{BoxCollider, Joint, JointKind, RigidBody, register_physics_types};

const FREE: RigidBody = RigidBody {
    velocity: Vec3::ZERO,
    angular_velocity: Vec3::ZERO,
    mass: 1.0,
    gravity_scale: 1.0,
    friction: 0.6,
    restitution: 0.0,
    linear_damping: 0.0,
    angular_damping: 0.0,
    flat: false,
    grounded: false,
    sleeping: false,
    still_time: 0.0,
};
const WEIGHTLESS: RigidBody = RigidBody {
    gravity_scale: 0.0,
    ..FREE
};

impl Sim {
    fn join(
        &mut self,
        owner: Entity,
        target: Option<Entity>,
        kind: JointKind,
        pivot: DVec3,
        edit: impl FnOnce(&mut Joint),
    ) {
        let axis = Vec3::Z;
        let mut joint = Joint::connect(&self.world, owner, target, kind, pivot, axis).unwrap();
        edit(&mut joint);
        self.world.insert(owner, joint);
    }

    fn joint(&mut self, owner: Entity) -> &mut Joint {
        self.world.get_mut::<Joint>(owner).unwrap()
    }

    /// Hinge angle in degrees.
    fn angle(&self, owner: Entity) -> f32 {
        let joint = self.world.get::<Joint>(owner).unwrap();
        let target = self.world.get::<TransformComponent>(joint.target);
        let target = target.map_or(Quat::IDENTITY, |t| t.rotation);
        joint.angle(target, self.at(owner).rotation)
    }

    /// World position of a point given in the frame of a body.
    fn point(&self, e: Entity, local: Vec3) -> DVec3 {
        let tr = self.at(e);
        tr.position + tr.rotation.rotate_vec3(local).as_dvec3()
    }

    fn distance(&self, a: Entity, b: Entity) -> f64 {
        (self.at(a).position - self.at(b).position).length()
    }

    /// Row of links along +X hanging from the world at the origin.
    fn chain(&mut self, count: usize, kind: JointKind, last_mass: f32) -> Vec<Entity> {
        let mut links: Vec<Entity> = Vec::new();
        for i in 0..count {
            let mass = if i + 1 == count { last_mass } else { 1.0 };
            let half = Vec3::new(0.2, 0.05, 0.05);
            let x = i as f64 * 0.5;
            let link = self.cube(v(x + 0.25, 20.0, 0.0), half, RigidBody { mass, ..FREE });
            self.join(link, links.last().copied(), kind, v(x, 20.0, 0.0), |_| {});
            links.push(link);
        }
        links
    }
}

fn close(a: DVec3, b: DVec3, tolerance: f64) -> bool {
    (a - b).length() < tolerance
}

#[test]
fn rod_keeps_its_length_and_the_common_centre() {
    let mut sim = Sim::default();
    let thrown = RigidBody {
        velocity: Vec3::new(0.0, 6.0, 0.0),
        ..WEIGHTLESS
    };
    let a = sim.ball(v(0.0, 0.0, 0.0), 0.2, WEIGHTLESS);
    let b = sim.ball(v(2.0, 0.0, 0.0), 0.2, thrown);
    let pivot = v(0.0, 0.0, 0.0);
    sim.join(b, Some(a), JointKind::Distance, pivot, |_| {});
    for step in 1..=240 {
        sim.run(1);
        assert!((sim.distance(a, b) - 2.0).abs() < 0.02, "{step}");
        let centre = (sim.at(a).position + sim.at(b).position) * 0.5;
        let expected = v(1.0, 3.0 * step as f64 / 60.0, 0.0);
        assert!(close(centre, expected, 0.01), "{step}: {centre:?}");
    }
}

#[test]
fn spring_settles_where_it_carries_the_weight() {
    let mut sim = Sim::default();
    let ball = sim.ball(v(0.0, 9.0, 0.0), 0.2, RigidBody { mass: 2.0, ..FREE });
    sim.join(ball, None, JointKind::Spring, v(0.0, 10.0, 0.0), |j| {
        (j.stiffness, j.damping) = (100.0, 10.0);
    });
    sim.run(20);
    assert!(sim.at(ball).position.y < 8.8, "stretches at first");
    sim.run(400);
    // 2 kg * 20 m/s² / 100 N/m = 0.4 m
    let y = sim.at(ball).position.y;
    assert!((y - 8.6).abs() < 0.005, "{y}");
    assert!(sim.rb(ball).sleeping);

    sim.joint(ball).rest_length = 0.5;
    sim.run(400);
    let y = sim.at(ball).position.y;
    assert!((y - 9.1).abs() < 0.005, "an edit wakes it: {y}");
}

#[test]
fn undamped_spring_keeps_its_period_and_never_gains_energy() {
    let mut sim = Sim::default();
    let ball = sim.ball(v(0.0, 8.0, 0.0), 0.2, WEIGHTLESS);
    sim.join(ball, None, JointKind::Spring, v(0.0, 10.0, 0.0), |j| {
        (j.stiffness, j.damping, j.rest_length) = (40.0, 0.0, 1.0);
    });
    let mut crossings = Vec::new();
    let mut last = -1.0;
    for step in 0..600 {
        sim.run(1);
        let x = sim.at(ball).position.y - 9.0;
        assert!(x.abs() < 1.01, "{step}: {x}");
        if last < 0.0 && x >= 0.0 {
            crossings.push(step);
        }
        last = x;
    }
    let turns = crossings.len() - 1;
    let period = (crossings[turns] - crossings[0]) as f32 / turns as f32 / 60.0;
    let expected = 2.0 * PI / 40.0f32.sqrt();
    assert!(
        (period / expected - 1.0).abs() < 0.02,
        "{period} {expected}"
    );
}

#[test]
fn slow_heavy_damper_is_not_mistaken_for_rest() {
    let mut sim = Sim::default();
    let ball = sim.ball(v(0.0, 9.0, 0.0), 0.2, FREE);
    sim.join(ball, None, JointKind::Spring, v(0.0, 10.0, 0.0), |j| {
        (j.stiffness, j.damping) = (0.0, 500.0);
    });
    sim.run(600);
    // Creeps at 20 N / 500 Ns/m = 0.04 m/s, below the sleep threshold.
    let y = sim.at(ball).position.y;
    assert!((y - 8.6).abs() < 0.02, "{y}");
}

#[test]
fn force_cap_lets_a_heavy_load_go() {
    for (max_force, holds) in [(15.0, false), (25.0, true), (0.0, true)] {
        let mut sim = Sim::default();
        let ball = sim.ball(v(0.0, 9.0, 0.0), 0.2, FREE);
        let top = v(0.0, 10.0, 0.0);
        sim.join(ball, None, JointKind::Distance, top, |j| {
            j.max_force = max_force
        });
        sim.run(60);
        let y = sim.at(ball).position.y;
        let fell = if holds { 0.0 } else { 0.5 * (20.0 - 15.0) };
        assert!((9.0 - y - fell).abs() < 0.1, "{max_force}: {y}");
    }
}

#[test]
fn pendulum_keeps_its_pivot_and_its_energy() {
    for kind in [JointKind::Point, JointKind::Hinge] {
        let mut sim = Sim::default();
        let bob = sim.cube(v(1.0, 10.0, 0.0), Vec3::splat(0.2), FREE);
        sim.join(bob, None, kind, v(0.0, 10.0, 0.0), |_| {});
        let mut lowest = 0.0f64;
        let mut highest_after = -9.0f64;
        for step in 0..900 {
            sim.run(1);
            let pivot = sim.point(bob, Vec3::new(-1.0, 0.0, 0.0));
            assert!(close(pivot, v(0.0, 10.0, 0.0), 0.02), "{step}: {pivot:?}");
            let y = sim.at(bob).position.y - 10.0;
            assert!(y < 0.02, "{step}: gained energy: {y}");
            lowest = lowest.min(y);
            if step > 780 {
                highest_after = highest_after.max(y);
            }
        }
        assert!(lowest < -0.98, "{lowest}");
        assert!(
            highest_after > -0.25,
            "still swings after 15 s: {highest_after}"
        );
    }
}

#[test]
fn weld_keeps_offset_and_orientation_of_a_tumbling_pair() {
    let mut sim = Sim::with_floor(12);
    let spinning = RigidBody {
        velocity: Vec3::new(2.0, 3.0, 0.0),
        angular_velocity: Vec3::new(3.0, 1.0, 6.0),
        ..FREE
    };
    let a = sim.cube(v(0.0, 6.0, 0.0), Vec3::new(0.5, 0.2, 0.2), spinning);
    let b = sim.cube(v(0.7, 6.0, 0.0), Vec3::new(0.2, 0.6, 0.2), FREE);
    let turned = Quat::from_axis_angle(Vec3::Y, 0.4);
    let tr = sim.world.get_mut::<TransformComponent>(b).unwrap();
    tr.rotation = turned;
    sim.join(b, Some(a), JointKind::Weld, v(0.5, 6.0, 0.0), |_| {});
    let mut worst = (0.0f64, 0.0f32);
    for _ in 0..400 {
        sim.run(1);
        let gap = sim.point(a, Vec3::new(0.7, 0.0, 0.0)) - sim.at(b).position;
        let between = sim.at(a).rotation.conjugate() * sim.at(b).rotation;
        worst.0 = worst.0.max(gap.length());
        worst.1 = worst.1.max(2.0 * between.dot(turned).abs().min(1.0).acos());
    }
    // Gives in a little when it hits the floor, and comes back.
    assert!(worst.0 < 0.02 && worst.1 < 0.1, "{worst:?}");
    let between = sim.at(a).rotation.conjugate() * sim.at(b).rotation;
    assert!(between.dot(turned).abs() > 0.99995, "{between:?}");
    assert!(sim.rb(a).sleeping && sim.rb(b).sleeping, "lies still");
}

#[test]
fn welded_beam_carries_itself() {
    let mut sim = Sim::default();
    let beam = sim.chain(4, JointKind::Weld, 1.0);
    sim.run(300);
    // Welds are a little elastic: thin rods over 2 m sag by 15 cm.
    let end = sim.at(beam[3]).position;
    assert!(20.0 - end.y < 0.18, "{end:?}");
    assert!(sim.rb(beam[3]).sleeping);
}

#[test]
fn hinge_turns_only_around_its_axis() {
    let mut sim = Sim::default();
    let post = sim.wall(v(0.0, 5.0, 0.0), Vec3::new(0.1, 1.0, 0.1));
    let pushed = RigidBody {
        angular_velocity: Vec3::new(4.0, 5.0, 3.0),
        ..FREE
    };
    let door = sim.cube(v(0.7, 5.0, 0.0), Vec3::new(0.5, 1.0, 0.05), pushed);
    let at = v(0.1, 5.0, 0.0);
    sim.join(door, Some(post), JointKind::Hinge, at, |j| j.axis = Vec3::Y);
    let mut turned = 0.0f32;
    for step in 0..300 {
        sim.run(1);
        let up = sim.at(door).rotation.rotate_vec3(Vec3::Y);
        assert!(up.y > 0.9995, "{step}: {up:?}");
        let edge = sim.point(door, Vec3::new(-0.6, 0.0, 0.0));
        assert!(close(edge, at, 0.02), "{step}: {edge:?}");
        turned = turned.max(sim.angle(door).abs());
    }
    assert!(turned > 90.0, "{turned}");
}

#[test]
fn hinge_pulls_misaligned_axes_together() {
    for lean in [0.5, PI] {
        let mut sim = Sim::default();
        let wheel = sim.cube(v(0.0, 5.0, 0.0), HALF, WEIGHTLESS);
        sim.join(wheel, None, JointKind::Hinge, v(0.0, 5.0, 0.0), |_| {});
        let tr = sim.world.get_mut::<TransformComponent>(wheel).unwrap();
        tr.rotation = Quat::from_axis_angle(Vec3::X, lean);
        sim.run(60);
        let axis = sim.at(wheel).rotation.rotate_vec3(Vec3::Z);
        assert!(axis.z > 0.9999, "{lean}: {axis:?}");
        assert!(sim.rb(wheel).angular_velocity.length() < 0.1);
    }
}

#[test]
fn hinge_limits_stop_both_ways_and_fix_a_violation() {
    for (spin, stop) in [(6.0, 40.0), (-6.0, -20.0)] {
        let mut sim = Sim::default();
        let spinning = RigidBody {
            angular_velocity: Vec3::new(0.0, 0.0, spin),
            ..WEIGHTLESS
        };
        let door = sim.cube(v(0.0, 5.0, 0.0), HALF, spinning);
        sim.join(door, None, JointKind::Hinge, v(0.0, 5.0, 0.0), |j| {
            (j.min_angle, j.max_angle) = (-20.0, 40.0);
        });
        sim.run(60);
        assert!((sim.angle(door) - stop).abs() < 1.0, "{}", sim.angle(door));

        let tr = sim.world.get_mut::<TransformComponent>(door).unwrap();
        tr.rotation = Quat::from_axis_angle(Vec3::Z, (stop * 2.0).to_radians());
        sim.run(60);
        assert!((sim.angle(door) - stop).abs() < 1.0, "{}", sim.angle(door));
    }
}

#[test]
fn limits_past_half_a_turn_do_not_flip() {
    let mut sim = Sim::default();
    let lever = sim.cube(v(0.0, 5.0, 0.0), HALF, WEIGHTLESS);
    sim.join(lever, None, JointKind::Hinge, v(0.0, 5.0, 0.0), |j| {
        (j.min_angle, j.max_angle) = (0.0, 200.0);
        (j.motor_speed, j.motor_torque) = (180.0, 50.0);
    });
    sim.run(180);
    // 200 degrees reads as -160.
    assert!(
        (sim.angle(lever) + 160.0).abs() < 1.0,
        "{}",
        sim.angle(lever)
    );
    assert!(sim.rb(lever).sleeping, "pushing a stop is rest");
    sim.joint(lever).motor_speed = -180.0;
    sim.run(180);
    assert!(sim.angle(lever).abs() < 1.0, "{}", sim.angle(lever));
}

#[test]
fn motor_reaches_its_speed_and_no_more_than_its_torque() {
    let mut sim = Sim::default();
    let wheel = sim.cube(v(0.0, 5.0, 0.0), HALF, WEIGHTLESS);
    sim.join(wheel, None, JointKind::Hinge, v(0.0, 5.0, 0.0), |j| {
        (j.motor_speed, j.motor_torque) = (360.0, 1.0);
    });
    // Unit cube of 1 kg: inertia 1/6, so 1 N m gives 6 rad/s².
    sim.run(30);
    let spin = sim.rb(wheel).angular_velocity.z;
    assert!((spin - 3.0).abs() < 0.02, "{spin}");
    sim.run(120);
    let spin = sim.rb(wheel).angular_velocity.z;
    assert!((spin - 2.0 * PI).abs() < 0.01, "{spin}");

    sim.joint(wheel).motor_speed = 0.0;
    sim.run(120);
    let spin = sim.rb(wheel).angular_velocity.z;
    assert!(
        spin.abs() < 0.01 && sim.rb(wheel).sleeping,
        "brakes: {spin}"
    );
}

#[test]
fn motor_holds_a_load_only_when_strong_enough() {
    // 1 kg at 1 m needs 20 N m.
    for (torque, holds) in [(15.0, false), (30.0, true)] {
        let mut sim = Sim::default();
        let arm = sim.cube(v(1.0, 5.0, 0.0), Vec3::splat(0.2), FREE);
        sim.join(arm, None, JointKind::Hinge, v(0.0, 5.0, 0.0), |j| {
            j.motor_torque = torque;
        });
        sim.run(60);
        assert_eq!(sim.angle(arm).abs() < 1.0, holds, "{}", sim.angle(arm));
    }
}

#[test]
fn very_slow_motor_never_falls_asleep() {
    let mut sim = Sim::default();
    let hand = sim.cube(v(0.0, 5.0, 0.0), HALF, WEIGHTLESS);
    sim.join(hand, None, JointKind::Hinge, v(0.0, 5.0, 0.0), |j| {
        (j.motor_speed, j.motor_torque) = (1.0, 10.0);
    });
    sim.run(600);
    assert!((sim.angle(hand) - 10.0).abs() < 0.1, "{}", sim.angle(hand));
}

#[test]
fn bodies_follow_a_moving_and_turning_target_without_lag() {
    let mut sim = Sim::default();
    let lift = sim.world.spawn();
    let start = TransformComponent::from_position(v(0.0, 5.0, 0.0));
    sim.world.insert(lift, start);
    let crate_ = sim.cube(v(1.0, 5.0, 0.0), HALF, FREE);
    sim.join(
        crate_,
        Some(lift),
        JointKind::Weld,
        v(1.0, 5.0, 0.0),
        |_| {},
    );
    sim.run(60);
    assert!(sim.rb(crate_).sleeping);
    for step in 1..=300 {
        let t = step as f32 / 60.0;
        let tr = sim.world.get_mut::<TransformComponent>(lift).unwrap();
        tr.position = v(0.05 * t as f64, 5.0 + 3.0 * t as f64, 0.0);
        tr.rotation = Quat::from_axis_angle(Vec3::Y, t);
        sim.run(1);
        let expected = sim.point(lift, Vec3::X);
        let got = sim.at(crate_).position;
        // The first steps have to pick up speed.
        assert!(close(got, expected, 0.03), "{step}: {got:?} {expected:?}");
    }
    let speed = sim.rb(crate_).velocity;
    assert!((speed.y - 3.0).abs() < 0.05, "inherits speed: {speed:?}");
}

#[test]
fn creeping_target_drags_its_body_all_the_way() {
    let mut sim = Sim::default();
    let hook = sim.world.spawn();
    sim.world
        .insert(hook, TransformComponent::from_position(v(0.0, 5.0, 0.0)));
    let load = sim.cube(v(0.0, 4.0, 0.0), Vec3::splat(0.2), FREE);
    sim.join(
        load,
        Some(hook),
        JointKind::Distance,
        v(0.0, 5.0, 0.0),
        |_| {},
    );
    for _ in 0..600 {
        let tr = sim.world.get_mut::<TransformComponent>(hook).unwrap();
        tr.position.y += 0.0005;
        sim.run(1);
        assert!(
            !sim.rb(load).sleeping,
            "stopping and starting would jerk it"
        );
    }
    let y = sim.at(load).position.y;
    assert!((y - 4.3).abs() < 0.005, "{y}");
}

#[test]
fn body_catches_up_with_a_teleported_target_and_stops_there() {
    let mut sim = Sim::default();
    let hook = sim.world.spawn();
    let start = TransformComponent::from_position(v(0.0, 5.0, 0.0));
    sim.world.insert(hook, start);
    let load = sim.cube(v(0.0, 4.0, 0.0), Vec3::splat(0.2), FREE);
    sim.join(load, Some(hook), JointKind::Weld, v(0.0, 5.0, 0.0), |_| {});
    sim.run(60);
    let tr = sim.world.get_mut::<TransformComponent>(hook).unwrap();
    tr.position = v(10.0, 5.0, 0.0);
    sim.run(1);
    let speed = sim.rb(load).velocity.length();
    assert!(speed < 10.0, "not thrown after it at 600 m/s: {speed}");
    sim.run(90);
    let p = sim.at(load).position;
    assert!(close(p, v(10.0, 4.0, 0.0), 0.02), "{p:?}");
    assert!(sim.rb(load).velocity.length() < 0.1);
}

#[test]
fn chain_holds_a_heavy_weight() {
    let mut sim = Sim::default();
    let chain = sim.chain(12, JointKind::Point, 30.0);
    let mut worst = 0.0f64;
    for step in 0..900 {
        sim.run(1);
        for pair in chain.windows(2) {
            let end = sim.point(pair[0], Vec3::new(0.25, 0.0, 0.0));
            let start = sim.point(pair[1], Vec3::new(-0.25, 0.0, 0.0));
            worst = worst.max((end - start).length());
        }
        let reach = sim.at(chain[11]).position - v(0.0, 20.0, 0.0);
        assert!(reach.length() < 6.3, "{step}: {reach:?}");
    }
    assert!(worst < 0.06, "{worst}");
}

#[test]
fn joined_bodies_sleep_and_wake_together() {
    let mut sim = Sim::default();
    let mut chain: Vec<Entity> = Vec::new();
    for i in 0..10 {
        let y = 20.0 - i as f64 * 0.5;
        let half = Vec3::new(0.05, 0.2, 0.05);
        let link = sim.cube(v(0.0, y - 0.25, 0.0), half, FREE);
        let above = chain.last().copied();
        sim.join(link, above, JointKind::Hinge, v(0.0, y, 0.0), |_| {});
        chain.push(link);
    }
    sim.run(120);
    assert!(chain.iter().all(|&e| sim.rb(e).sleeping), "hangs still");

    let rb = sim.world.get_mut::<RigidBody>(chain[9]).unwrap();
    rb.velocity = Vec3::new(1.0, 0.0, 0.0);
    sim.run(1);
    assert!(
        chain.iter().all(|&e| !sim.rb(e).sleeping),
        "push at the end"
    );

    let other = sim.ball(v(3.0, 19.0, 0.0), 0.2, FREE);
    sim.run(5);
    assert!(
        sim.rb(other).velocity.y < -1.0,
        "an unjoined body is not held"
    );
}

#[test]
fn removing_the_joint_or_its_target_drops_the_load() {
    for target_goes in [false, true] {
        let mut sim = Sim::default();
        let hung = [0.0, 2.0].map(|x| {
            let hook = sim.wall(v(x, 5.0, 0.0), Vec3::splat(0.1));
            let load = sim.cube(v(x, 4.0, 0.0), Vec3::splat(0.2), FREE);
            sim.join(
                load,
                Some(hook),
                JointKind::Distance,
                v(x, 5.0, 0.0),
                |_| {},
            );
            (hook, load)
        });
        sim.run(120);
        assert!(hung.iter().all(|&(_, load)| sim.rb(load).sleeping));
        for (i, (hook, load)) in hung.into_iter().enumerate() {
            if target_goes {
                sim.world.despawn(hook);
            } else {
                sim.world.remove::<Joint>(load);
            }
            sim.run(60);
            let fallen = hung.map(|(_, load)| sim.at(load).position.y < 0.0);
            assert_eq!(fallen, [true, i == 1], "target goes: {target_goes}");
        }
    }
}

#[test]
fn joint_can_belong_to_the_static_side() {
    let mut sim = Sim::default();
    let hook = sim.wall(v(0.0, 5.0, 0.0), Vec3::splat(0.1));
    let load = sim.cube(v(1.0, 5.0, 0.0), Vec3::splat(0.2), FREE);
    sim.join(hook, Some(load), JointKind::Point, v(0.0, 5.0, 0.0), |_| {});
    sim.run(30);
    let pivot = sim.point(load, Vec3::new(-1.0, 0.0, 0.0));
    assert!(close(pivot, v(0.0, 5.0, 0.0), 0.02), "{pivot:?}");
    assert!(sim.at(load).position.y < 4.8);
    assert_eq!(sim.at(hook).position, v(0.0, 5.0, 0.0));
}

#[test]
fn joined_pair_overlaps_freely_but_meets_everything_else() {
    let mut sim = Sim::with_floor(6);
    let a = sim.cube(v(0.0, 3.0, 0.0), HALF, FREE);
    let b = sim.cube(v(0.4, 3.0, 0.0), HALF, FREE);
    sim.join(b, Some(a), JointKind::Weld, v(0.2, 3.0, 0.0), |_| {});
    let other = sim.cube(v(0.2, 1.5, 0.0), HALF, FREE);
    sim.run(300);
    assert!((sim.distance(a, b) - 0.4).abs() < 0.01);
    assert!(sim.at(a).position.y > 2.4, "lies on the third box");
    assert!(sim.rb(a).sleeping && sim.rb(other).sleeping);
}

#[test]
fn fast_joined_bodies_do_not_pass_through_a_wall() {
    let mut sim = Sim::default();
    sim.wall(v(5.0, 0.0, 0.0), Vec3::new(0.05, 3.0, 3.0));
    let fast = RigidBody {
        velocity: Vec3::new(80.0, 0.0, 0.0),
        ..WEIGHTLESS
    };
    let a = sim.ball(v(0.0, 0.0, 0.0), 0.2, fast);
    let b = sim.ball(v(-1.0, 0.0, 0.0), 0.2, fast);
    sim.join(b, Some(a), JointKind::Distance, v(0.0, 0.0, 0.0), |_| {});
    for step in 0..120 {
        sim.run(1);
        for e in [a, b] {
            assert!(sim.at(e).position.x < 5.0, "{step}: {:?}", sim.at(e));
        }
    }
}

#[test]
fn a_body_that_was_just_hit_passes_what_holds_it() {
    let fly = |is_solid: bool| {
        let mut sim = Sim::default();
        // Too far for the ball.
        let at = v(1.1, 0.0, 0.0);
        let hook = match is_solid {
            true => sim.wall(at, Vec3::splat(0.3)),
            false => marker(&mut sim, at),
        };
        // The ball gives all its speed to the body, which goes much further than expected.
        let bouncy = RigidBody {
            restitution: 1.0,
            ..WEIGHTLESS
        };
        let body = sim.cube(DVec3::ZERO, Vec3::splat(0.2), bouncy);
        sim.join(body, Some(hook), JointKind::Spring, at, |j| {
            j.max_force = 1.0;
        });
        let velocity = Vec3::X * 150.0;
        sim.ball(v(-1.0, 0.0, 0.0), 0.2, RigidBody { velocity, ..bouncy });
        [(); 3].map(|()| {
            sim.run(1);
            sim.at(body).position.x
        })
    };
    let (solid, empty) = (fly(true), fly(false));
    assert!(solid[0] > 0.9, "{solid:?}");
    let same = solid.iter().zip(&empty).all(|(a, b)| (a - b).abs() < 1e-3);
    assert!(same, "{solid:?} {empty:?}");
}

#[test]
fn anchors_follow_the_scale_of_their_objects() {
    let mut sim = Sim::default();
    let bob = sim.cube(v(2.0, 5.0, 0.0), HALF, FREE);
    sim.world.get_mut::<TransformComponent>(bob).unwrap().scale = Vec3::new(4.0, 0.5, 0.5);
    sim.join(bob, None, JointKind::Point, v(0.0, 5.0, 0.0), |j| {
        assert_eq!(j.anchor, Vec3::new(-0.5, 0.0, 0.0), "the end of the box");
    });
    sim.run(30);
    let end = sim.point(bob, Vec3::new(-2.0, 0.0, 0.0));
    assert!(close(end, v(0.0, 5.0, 0.0), 0.03), "{end:?}");
}

#[test]
fn far_from_the_origin_joints_are_as_exact() {
    let mut sim = Sim::default();
    let far = v(3.0e6, 100.0, -2.0e6);
    let bob = sim.cube(far + v(1.0, 0.0, 0.0), Vec3::splat(0.2), FREE);
    sim.join(bob, None, JointKind::Point, far, |_| {});
    for _ in 0..240 {
        sim.run(1);
        let pivot = sim.point(bob, Vec3::new(-1.0, 0.0, 0.0));
        assert!(close(pivot, far, 0.02), "{:?}", pivot - far);
    }
}

#[test]
fn same_scene_gives_the_same_result_and_survives_saving() {
    let build = || {
        let mut sim = Sim::with_floor(8);
        sim.chain(10, JointKind::Hinge, 5.0);
        sim
    };
    let state = |sim: &Sim| -> Vec<_> {
        let all = sim.world.iter::<TransformComponent>();
        all.map(|(_, t)| (t.position, t.rotation)).collect()
    };
    let (mut one, mut two) = (build(), build());
    one.run(300);
    two.run(300);
    assert_eq!(state(&one), state(&two));

    let mut types = TypeRegistry::new();
    register_physics_types(&mut types);
    types.register::<TransformComponent>();
    let snapshot = capture_scene_snapshot(&one.world, &types);
    let mut loaded = Sim::with_floor(8);
    loaded.world.spawn(); // Handles differ after loading.
    restore_snapshot(&snapshot, &mut loaded.world, &types).unwrap();
    loaded.run(120);
    let links: Vec<_> = loaded.world.iter::<Joint>().map(|(e, _)| e).collect();
    for pair in links.windows(2) {
        assert_eq!(loaded.world.get::<Joint>(pair[1]).unwrap().target, pair[0]);
        assert!((loaded.distance(pair[0], pair[1])) < 0.55);
    }
}

#[test]
fn broken_joints_are_ignored() {
    let mut sim = Sim::with_floor(4);
    let e = sim.cube(v(0.5, 1.5, 0.5), HALF, FREE);
    let gone = sim.world.spawn();
    sim.world.despawn(gone);
    for target in [e, gone, Entity::INVALID] {
        let joint = Joint {
            target,
            axis: Vec3::ZERO,
            ..Joint::default()
        };
        sim.world.insert(e, joint);
        sim.run(60);
        assert!(close(sim.at(e).position, v(0.5, 1.5, 0.5), 0.02));
    }
    let pivot = v(0.0, 0.0, 0.0);
    let to_itself = Joint::connect(&sim.world, e, Some(e), JointKind::Weld, pivot, Vec3::Y);
    assert!(to_itself.is_none());
}

#[test]
fn small_body_on_a_long_arm_obeys_limit_brake_and_motor() {
    for (radius, arm) in [(0.2, 1.0), (0.1, 2.0), (0.05, 2.0)] {
        let run = |gravity: f32, edit: fn(&mut Joint)| {
            let mut sim = Sim::default();
            let free = RigidBody {
                gravity_scale: gravity,
                ..FREE
            };
            let bob = sim.ball(v(arm, 10.0, 0.0), radius, free);
            sim.join(bob, None, JointKind::Hinge, v(0.0, 10.0, 0.0), edit);
            let mut lowest = 0.0f32;
            for step in 0..300 {
                sim.run(1);
                lowest = lowest.min(sim.angle(bob));
                let pivot = sim.point(bob, Vec3::new(-arm as f32, 0.0, 0.0));
                let gap = (pivot - v(0.0, 10.0, 0.0)).length();
                assert!(gap < 0.05, "{radius} {arm} {step}: {gap}");
            }
            (lowest, sim.rb(bob))
        };
        let (lowest, rb) = run(1.0, |j| (j.min_angle, j.max_angle) = (-45.0, 45.0));
        assert!(lowest > -47.0 && rb.sleeping, "limit {radius}: {lowest}");
        let (lowest, _) = run(1.0, |j| j.motor_torque = 1000.0);
        assert!(lowest > -1.0, "brake {radius}: {lowest}");
        let (lowest, _) = run(1.0, |j| j.motor_torque = 5.0);
        assert!(lowest < -80.0, "weak brake {radius}: {lowest}");
        let (_, rb) = run(0.0, |j| {
            (j.motor_speed, j.motor_torque) = (90.0, 1000.0);
        });
        let spin = rb.angular_velocity.z;
        assert!((spin - PI / 2.0).abs() < 0.02, "motor {radius}: {spin}");
    }
}

#[test]
fn soft_spring_moves_even_a_very_heavy_body() {
    for (mass, stiffness) in [(1000.0, 100.0), (1.0, 0.1)] {
        let mut sim = Sim::default();
        let body = RigidBody { mass, ..WEIGHTLESS };
        let cube = sim.cube(v(2.0, 5.0, 0.0), HALF, body);
        sim.join(cube, None, JointKind::Spring, v(0.0, 5.0, 0.0), |j| {
            (j.stiffness, j.damping, j.rest_length) = (stiffness, 0.0, 1.0);
        });
        sim.run(596); // Half a period.
        let x = sim.at(cube).position.x;
        assert!(x.abs() < 0.02, "{mass}: {x}");
    }
}

/// An empty object at `pos` that a test moves by hand.
fn marker(sim: &mut Sim, pos: DVec3) -> Entity {
    let e = sim.world.spawn();
    sim.world.insert(e, TransformComponent::from_position(pos));
    e
}

#[test]
fn joint_does_not_drag_a_body_through_blocks_or_walls() {
    use v2_math::IVec3;
    use v2_world::BlockId;
    for blocks in [true, false] {
        for kind in [JointKind::Point, JointKind::Weld, JointKind::Distance] {
            for step in [0.005, 0.02, 0.05, 0.2] {
                let mut sim = Sim::default();
                if blocks {
                    for i in 0..3 * 8 * 8 {
                        let cell = IVec3::new(3 + i % 3, 1 + i / 3 % 8, i / 24 - 4);
                        sim.voxels.set_block(cell, BlockId::STONE);
                    }
                } else {
                    sim.wall(v(3.1, 5.0, 0.0), Vec3::new(0.1, 4.0, 4.0));
                }
                let hook = marker(&mut sim, v(1.0, 5.0, 0.1));
                let half = Vec3::splat(0.2);
                let cube = sim.cube(v(0.0, 5.0, 0.1), half, WEIGHTLESS);
                sim.join(cube, Some(hook), kind, v(1.0, 5.0, 0.1), |_| {});
                let mut furthest = 0.0f64;
                for _ in 0..(9.0 / step) as usize {
                    let tr = sim.world.get_mut::<TransformComponent>(hook).unwrap();
                    tr.position.x += step;
                    sim.run(1);
                    // Around the edge of the wall is a fair way to go.
                    let p = sim.at(cube).position;
                    if (p.y - 5.0).abs() < 3.8 && (p.z - 0.1).abs() < 3.7 {
                        furthest = furthest.max(p.x);
                    }
                }
                assert!(furthest < 3.0, "{blocks} {kind:?} {step}: {furthest}");
            }
        }
    }
}

#[test]
fn a_shaken_joint_does_not_work_a_body_through_a_wall() {
    use v2_math::IVec3;
    use v2_physics::{MeshCollider, TriMesh};
    use v2_world::BlockId;
    let mut random = random();
    for i in 0..160 {
        // All four walls begin at x = 0, and the last one is not thicker than a triangle.
        let mut sim = Sim::default();
        let (at, half) = (v(0.05, 0.0, 0.0), Vec3::new(0.05, 8.0, 8.0));
        match i % 4 {
            0 => {
                for at in 0..16 * 16 {
                    let cell = IVec3::new(0, at / 16 - 8, at % 16 - 8);
                    sim.voxels.set_block(cell, BlockId::STONE);
                }
            }
            1 => _ = sim.wall(at, half),
            2 => _ = mesh(&mut sim, at, closed(half)),
            _ => {
                let corners = [(-8.0, -8.0), (-8.0, 8.0), (8.0, 8.0), (8.0, -8.0)];
                let corners = corners.map(|(y, z)| [0.0, y, z]);
                let sheet = TriMesh::new(&corners, &[0, 1, 2, 0, 2, 3]).unwrap();
                let wall = mesh(&mut sim, DVec3::ZERO, sheet);
                let both = |c: &mut MeshCollider| c.two_sided = true;
                sim.world.get_mut::<MeshCollider>(wall).map(both);
            }
        }
        let start = v(-1.2, 0.0, 0.0);
        let hook = marker(&mut sim, start);
        let axis = Vec3::new(random(), random(), random()).normalize_or_zero();
        let turn = Quat::from_axis_angle(axis, 3.0 * random());
        let body = match i / 4 % 4 {
            0 => sim.cube(start, Vec3::new(0.05, 0.6, 0.05), FREE),
            1 => sim.cube(start, Vec3::new(0.3, 0.2, 0.2), FREE),
            2 => sim.cube(start, Vec3::new(0.5, 0.03, 0.4), FREE),
            _ => sim.capsule(start, turn, (0.12, 1.2), FREE),
        };
        sim.turned(body, turn);
        let kind = [JointKind::Point, JointKind::Weld][i / 16 % 2];
        sim.join(body, Some(hook), kind, start, |_| {});
        for step in 0..300 {
            let x = (step as f64 * 0.1 - 1.2).min(2.0);
            let place = v(x, 0.3 * random() as f64, 0.3 * random() as f64);
            let tr = sim.world.get_mut::<TransformComponent>(hook).unwrap();
            tr.position = place;
            sim.run(1);
            let x = sim.at(body).position.x;
            assert!(x < 0.0, "{i} {kind:?} {step}: {x}");
        }
    }
}

#[test]
fn cargo_follows_a_platform_that_creeps() {
    for creep in [0.0008, -0.0008] {
        let mut sim = Sim::default();
        let hook = marker(&mut sim, v(0.0, 5.0, 0.0));
        let [far, plate] =
            [2.0, 0.0].map(|x| sim.cube(v(x, 5.0, 0.0), Vec3::new(1.0, 0.1, 1.0), FREE));
        sim.join(plate, Some(hook), JointKind::Weld, v(0.0, 5.0, 0.0), |_| {});
        // The cargo stands on a second plate, which only the first one holds.
        sim.join(far, Some(plate), JointKind::Weld, v(1.0, 5.0, 0.0), |_| {});
        let cargo = [0.35, 0.85].map(|y| sim.cube(v(2.0, 5.0 + y, 0.0), Vec3::splat(0.25), FREE));
        sim.run(120);
        assert!(sim.rb(cargo[1]).sleeping);
        let sag = sim.at(plate).position.y - sim.at(far).position.y;
        for _ in 0..600 {
            let tr = sim.world.get_mut::<TransformComponent>(hook).unwrap();
            tr.position.y += creep;
            sim.run(1);
        }
        let held = sim.at(plate).position.y - sim.at(hook).position.y;
        assert!(held.abs() < 0.02, "{creep}: {held}");
        for (e, y) in cargo.into_iter().zip([0.35, 0.85]) {
            let gap = sim.at(e).position.y - sim.at(plate).position.y + sag;
            assert!((gap - y).abs() < 0.02, "{creep}: {gap}");
        }
    }
}

#[test]
fn target_turned_at_once_does_not_throw_its_body() {
    // The arm belongs to the target, to the body, or there is none.
    for (at, pivot, turn) in [
        (2.0, 2.0, PI),
        (4.0, 4.0, 0.8),
        (4.0, 0.0, 0.8),
        (0.0, 0.0, 1.5),
    ] {
        for kind in [JointKind::Point, JointKind::Weld, JointKind::Distance] {
            let mut sim = Sim::default();
            let hook = marker(&mut sim, v(0.0, 5.0, 0.0));
            let load = sim.cube(v(at, 4.9, 0.0), Vec3::splat(0.2), FREE);
            sim.join(load, Some(hook), kind, v(pivot, 5.0, 0.0), |_| {});
            sim.run(60);
            let tr = sim.world.get_mut::<TransformComponent>(hook).unwrap();
            tr.rotation = Quat::from_axis_angle(Vec3::Y, turn);
            for _ in 0..60 {
                sim.run(1);
                let rb = sim.rb(load);
                let (speed, spin) = (rb.velocity.length(), rb.angular_velocity.length());
                assert!(speed < 40.0, "{kind:?} {at} {pivot} {turn}: {speed}");
                assert!(spin < 60.0 || kind != JointKind::Weld, "{turn}: {spin}");
            }
        }
    }
}

#[test]
fn lost_support_and_moved_anchors_wake_a_sleeper() {
    let mut sim = Sim::default();
    let cube = sim.cube(v(0.0, 5.0, 0.0), Vec3::splat(0.2), FREE);
    sim.join(cube, None, JointKind::Weld, v(0.0, 5.0, 0.0), |_| {});
    let ball = sim.ball(v(3.0, 4.0, 0.0), 0.2, FREE);
    let tr = sim.world.get_mut::<TransformComponent>(ball).unwrap();
    tr.scale = Vec3::new(2.0, 1.0, 1.0);
    sim.join(ball, None, JointKind::Point, v(3.0, 5.0, 0.0), |_| {});
    sim.run(120);
    assert!(sim.rb(cube).sleeping && sim.rb(ball).sleeping);

    let set_static = |sim: &mut Sim, on: bool| {
        let collider = sim.world.get_mut::<BoxCollider>(cube).unwrap();
        collider.is_static = on;
        sim.run(1);
    };
    set_static(&mut sim, true);
    sim.world.remove::<Joint>(cube);
    set_static(&mut sim, true);
    set_static(&mut sim, false);
    // Doubles the arm but not the radius, which follows the largest axis.
    let tr = sim.world.get_mut::<TransformComponent>(ball).unwrap();
    tr.scale.y = 2.0;
    sim.run(120);
    assert!(sim.at(cube).position.y < 0.0, "nothing holds it");
    let y = sim.at(ball).position.y;
    assert!((y - 3.0).abs() < 0.01, "{y}");
}

#[test]
fn object_shrunk_to_nothing_does_not_spoil_its_partner() {
    for kind in [JointKind::Point, JointKind::Weld, JointKind::Hinge] {
        let mut sim = Sim::with_floor(4);
        let [a, b] = [0.0, 1.0].map(|x| sim.cube(v(x, 3.0, 0.0), Vec3::splat(0.2), FREE));
        sim.join(b, Some(a), kind, v(0.5, 3.0, 0.0), |_| {});
        for scale in [Vec3::ZERO, Vec3::ONE] {
            sim.world.get_mut::<TransformComponent>(b).unwrap().scale = scale;
            sim.run(60);
        }
        let p = sim.at(a).position;
        assert!((p.y - 1.2).abs() < 0.05, "{kind:?}: {p:?}");
        // Joined while it is flat.
        sim.world.get_mut::<TransformComponent>(b).unwrap().scale = Vec3::new(0.0, 1.0, 1.0);
        sim.join(b, Some(a), kind, p + v(0.5, 0.0, 0.0), |j| {
            assert!(j.anchor.is_finite() && j.anchor.x == 0.0, "{j:?}");
        });
        sim.run(60);
        assert!(sim.at(a).position.is_finite() && sim.at(b).position.is_finite());
        // Nothing can turn what has no size, not even the world.
        let nothing = sim.cube(v(2.0, 3.0, 0.0), Vec3::ZERO, FREE);
        sim.join(nothing, None, kind, v(2.0, 3.0, 0.0), |_| {});
        sim.run(60);
        let p = sim.at(nothing).position;
        assert!((p - v(2.0, 3.0, 0.0)).length() < 0.01, "{kind:?}: {p:?}");
    }
}

#[test]
fn a_joint_far_from_its_body_holds() {
    for arm in [10.0, 100.0, 1000.0, 2000.0, 3000.0] {
        for kind in [JointKind::Weld, JointKind::Hinge] {
            let mut sim = Sim::default();
            let half = Vec3::new(0.1, 0.2, 0.15);
            let e = sim.cube(v(arm, 0.0, 0.0), half, RigidBody::default());
            sim.turned(e, Quat::from_euler_yxz(0.4, 0.5, 0.3));
            sim.join(e, None, kind, DVec3::ZERO, |_| {});
            sim.run(240);
            let p = sim.at(e).position;
            let off = match kind {
                JointKind::Weld => (p - v(arm, 0.0, 0.0)).length(),
                _ => (p.length() - arm).abs(),
            };
            assert!(off < 0.005, "{kind:?} {arm}: {p:?}");
        }
    }
    // This is too far for the numbers, but the body must not fly away for good.
    let mut sim = Sim::default();
    let far = v(1.0e7, 0.0, 0.0);
    let e = sim.cube(far, Vec3::splat(0.1), RigidBody::default());
    sim.join(e, None, JointKind::Weld, DVec3::ZERO, |_| {});
    sim.run(60);
    assert!((sim.at(e).position - far).length() < 201.0);
    assert!(sim.rb(e).velocity.length() < 201.0);
}

#[test]
fn a_motor_does_not_spin_faster_than_anything_may() {
    let mut sim = Sim::default();
    let wheel = sim.ball(DVec3::ZERO, 0.5, FREE);
    sim.join(wheel, None, JointKind::Hinge, DVec3::ZERO, |j| {
        (j.motor_speed, j.motor_torque) = (1.0e6, 1.0e6);
    });
    sim.run(60);
    let spin = sim.rb(wheel).angular_velocity.length();
    assert!((390.0..401.0).contains(&spin), "{spin}");
}

#[test]
fn motor_keeps_its_speed_while_the_joint_is_shaken() {
    let mut sim = Sim::default();
    let hook = marker(&mut sim, v(0.0, 5.0, 0.0));
    let arm = sim.cube(v(1.0, 5.0, 0.0), Vec3::splat(0.2), FREE);
    sim.join(arm, Some(hook), JointKind::Hinge, v(0.0, 5.0, 0.0), |j| {
        (j.motor_speed, j.motor_torque) = (90.0, 1000.0);
    });
    for step in 0..240 {
        let tr = sim.world.get_mut::<TransformComponent>(hook).unwrap();
        tr.position.y = 5.0 + 0.2 * (step as f64 * 0.5).sin();
        sim.run(1);
        let spin = sim.rb(arm).angular_velocity.z;
        assert!((spin - PI / 2.0).abs() < 0.01, "{step}: {spin}");
    }
}

#[test]
fn strong_motor_does_not_pass_a_limit() {
    for (mass, torque) in [(0.1, 10.0), (0.1, 1000.0), (1.0, 1.0e6)] {
        let mut sim = Sim::default();
        let light = RigidBody { mass, ..WEIGHTLESS };
        let lever = sim.cube(v(0.1, 5.0, 0.0), Vec3::splat(0.1), light);
        sim.join(lever, None, JointKind::Hinge, v(0.0, 5.0, 0.0), |j| {
            (j.min_angle, j.max_angle) = (-90.0, 90.0);
            (j.motor_speed, j.motor_torque) = (90.0, torque);
        });
        for step in 0..300 {
            sim.run(1);
            let angle = sim.angle(lever);
            assert!(angle.abs() < 91.0, "{torque} {step}: {angle}");
        }
        assert!(sim.rb(lever).sleeping, "{torque}");
    }
}

#[test]
fn flat_plates_are_not_pulled_through_blocks() {
    use v2_math::IVec3;
    use v2_world::BlockId;
    let kinds = [
        JointKind::Point,
        JointKind::Distance,
        JointKind::Weld,
        JointKind::Hinge,
    ];
    for (thick, side) in [(0.04, 0.3), (0.04, 0.5), (0.15, 0.5)] {
        for kind in kinds {
            for step in [0.03, 0.05, 0.1] {
                let mut sim = Sim::default();
                for i in 0..14 * 14 {
                    let cell = IVec3::new(3, i / 14 - 2, i % 14 - 7);
                    sim.voxels.set_block(cell, BlockId::STONE);
                }
                let hook = marker(&mut sim, v(1.0, 5.0, 0.1));
                let half = Vec3::new(thick, side, side);
                let plate = sim.cube(v(0.0, 5.0, 0.1), half, WEIGHTLESS);
                sim.join(plate, Some(hook), kind, v(1.0, 5.0, 0.1), |_| {});
                for _ in 0..(7.0 / step) as usize {
                    let tr = sim.world.get_mut::<TransformComponent>(hook).unwrap();
                    tr.position.x += step;
                    sim.run(1);
                    let x = sim.at(plate).position.x;
                    assert!(x < 3.15, "{thick} {side} {kind:?} {step}: {x}");
                }
            }
        }
    }
}

#[test]
fn numbers_without_a_meaning_do_not_end_the_game() {
    let spoil: [fn(&mut Joint); 7] = [
        |j| j.motor_torque = -10.0,
        |j| j.motor_torque = f32::NAN,
        |j| j.motor_speed = f32::NAN,
        |j| j.min_angle = f32::NAN,
        |j| j.anchor = Vec3::splat(f32::NAN),
        |j| j.target_anchor = v(1e300, 0.0, 0.0),
        |j| j.rest_rotation = Quat::new(0.0, 0.0, 0.0, 0.0),
    ];
    for (case, spoil) in spoil.into_iter().enumerate() {
        let mut sim = Sim::with_floor(4);
        let stack: Vec<_> = (0..3)
            .map(|i| sim.cube(v(0.0, 1.5 + i as f64, 0.0), HALF, RigidBody::default()))
            .collect();
        let at = v(0.5, 2.5, 0.0);
        let hinge = JointKind::Hinge;
        let mut j = Joint::connect(&sim.world, stack[1], None, hinge, at, Vec3::Y).unwrap();
        (j.min_angle, j.max_angle, j.motor_speed) = (-10.0, 10.0, 30.0);
        sim.world.insert(stack[1], j);
        sim.run(30);
        spoil(sim.world.get_mut::<Joint>(stack[1]).unwrap());
        sim.run(30);
        for &e in &stack {
            let at = sim.at(e).position;
            assert!(at.is_finite() && at.y > 1.4, "{case}: {at:?}");
        }
    }
}
