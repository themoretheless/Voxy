//! Characters on slopes and along walls of meshes and turned boxes, and what they do to bodies.
mod common;

use common::*;
use std::sync::Arc;
use v2_ecs::{Entity, Parent, TransformComponent};
use v2_math::{DVec3, IVec3, Quat, Vec3};
use v2_physics::{
    BoxCollider, CharacterController, CollisionMesh, Joint, JointKind, MeshCollider, RigidBody,
    TriMesh, collider_bounds,
};
use v2_world::BlockId;

/// Half the width of a character and the height of its centre.
const WIDE: f64 = 0.32;
const TALL: f64 = 0.85;

fn character(sim: &Sim, e: Entity) -> CharacterController {
    *sim.world.get::<CharacterController>(e).unwrap()
}

/// Lets go of the ground at a speed that is enough for 1.61 m.
fn jump(sim: &mut Sim, e: Entity) {
    let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
    cc.velocity.y = cc.jump_speed;
}

/// How far the feet are above the ground at the corner of the character that is the nearest.
fn clearance(sim: &Sim, e: Entity) -> f32 {
    let at = sim.at(e).position;
    let mut least = f32::MAX;
    for x in [-WIDE, 0.0, WIDE] {
        for z in [-WIDE, 0.0, WIDE] {
            let from = at + v(x * 0.999, 0.0, z * 0.999);
            let hit = sim.pick(from, -Vec3::Y);
            least = least.min(hit.map_or(f32::MAX, |(_, t)| t - TALL as f32));
        }
    }
    least
}

/// Ground 10 m wide that looks like this from the side.
fn profile<const N: usize>(outline: [(f32, f32); N]) -> TriMesh {
    let ends = |(x, y)| [[x, y, -5.0], [x, y, 5.0]];
    let strip = |i: u32| [i, i + 1, i + 3, i, i + 3, i + 2];
    let points: Vec<_> = outline.into_iter().flat_map(ends).collect();
    let strips = (0..N as u32 - 1).flat_map(|i| strip(2 * i));
    TriMesh::new(&points, &strips.collect::<Vec<_>>()).unwrap()
}

/// Level ground that goes over into a slope along x and ends 4 m higher.
fn ramp(degrees: f32) -> TriMesh {
    let top = 4.0 / degrees.to_radians().tan();
    profile([(-20.0, 0.0), (0.0, 0.0), (top, 4.0), (top + 20.0, 4.0)])
}

#[test]
fn gentle_slopes_are_walked_up_and_down_without_losing_the_ground() {
    for degrees in [5.0f32, 20.0, 35.0, 45.0, 48.0] {
        let mut sim = Sim::default();
        mesh(&mut sim, DVec3::ZERO, ramp(degrees));
        let top = 4.0 / degrees.to_radians().tan() as f64;
        let e = sim.player(v(-1.0, 1.0, 0.0));
        sim.run(30);
        let mut steps = 0;
        while sim.at(e).position.x < top + 1.0 {
            sim.walk(e, (5.0, 0.0));
            let gap = clearance(&sim, e);
            assert!((-1e-3..2e-3).contains(&gap), "{degrees}: {gap}");
            assert!(character(&sim, e).grounded, "{degrees}: {:?}", sim.at(e));
            steps += 1;
            assert!(steps < 1200, "{degrees}: {:?}", sim.at(e));
        }
        // At most three metres per second upwards.
        let fastest = (4.0 / 3.0f64).max((top + 2.0) / 5.0);
        assert!(steps as f64 / 60.0 < fastest + 0.6, "{degrees}: {steps}");
        while sim.at(e).position.x > -1.0 {
            sim.walk(e, (-5.0, 0.0));
            let gap = clearance(&sim, e);
            assert!((-1e-3..2e-3).contains(&gap), "{degrees} down: {gap}");
            assert!(character(&sim, e).grounded, "{degrees} down");
        }
        let y = sim.at(e).position.y;
        assert!((y - TALL).abs() < 1e-3, "{degrees}: {y}");
    }
}

#[test]
fn steep_slopes_are_walls_from_below_and_slides_from_above() {
    for degrees in [52.0f32, 60.0, 75.0, 85.0] {
        let mut sim = Sim::default();
        mesh(&mut sim, DVec3::ZERO, ramp(degrees));
        let e = sim.player(v(-2.0, 1.0, 0.0));
        for _ in 0..120 {
            sim.walk(e, (5.0, 0.0));
        }
        let at = sim.at(e).position;
        assert!((at.x + WIDE).abs() < 0.01, "{degrees}: {at:?}");
        assert!((at.y - TALL).abs() < 0.01, "{degrees}: {at:?}");
        // Dropped onto the slope next to its top it cannot stay there or jump away.
        let top = 4.0 / degrees.to_radians().tan() as f64;
        let e = sim.player(v(top - WIDE - 0.05, 5.0, 2.0));
        let mut slides = 0;
        for _ in 0..600 {
            sim.walk(e, (0.0, 0.0));
            let at = sim.at(e).position;
            slides += (at.y < 3.0 && at.y > 0.9 && !character(&sim, e).grounded) as i32;
            assert!(clearance(&sim, e) > -2e-3, "{degrees}: {at:?}");
        }
        let at = sim.at(e).position;
        assert!(
            (at.y - TALL).abs() < 1e-3 && slides > 5,
            "{degrees}: {at:?}"
        );
        assert!(
            at.x < 0.0 && character(&sim, e).grounded,
            "{degrees}: {at:?}"
        );
        // It does not get up with a jump either, however long it keeps walking.
        let e = sim.player(v(-2.0, 1.0, -2.0));
        let (mut top, mut held) = (0.0f64, 0);
        for i in 0..400 {
            sim.walk(e, (6.5, 0.0));
            if i == 60 {
                jump(&mut sim, e);
            }
            let y = sim.at(e).position.y - TALL;
            held += (y > 0.05 && character(&sim, e).grounded) as i32;
            top = top.max(y);
        }
        assert!(
            top > 1.5 && top < 1.62 && held == 0,
            "{degrees}: {top} {held}"
        );
    }
}

/// Wall of 10 m whose face leaves the floor of `Sim::with_floor` at x = 0.
fn leaning(sim: &mut Sim, degrees: f32) -> Entity {
    let turn = Quat::from_axis_angle(Vec3::Z, degrees.to_radians());
    let middle = turn.rotate_vec3(Vec3::new(5.0, -0.5, 0.0)).as_dvec3();
    let wall = sim.wall(v(0.0, 1.0, 0.0) + middle, Vec3::new(5.0, 0.5, 3.0));
    sim.turned(wall, turn)
}

#[test]
fn walls_that_lean_a_little_are_neither_climbed_nor_in_the_way_of_a_jump() {
    for degrees in [80.0f32, 85.0, 88.0, 89.5, 90.0, 90.05, 90.1, 90.5, 92.0] {
        for held in [0.0f32, 6.5] {
            let mut sim = Sim::with_floor(12);
            leaning(&mut sim, degrees);
            let e = sim.player(v(-2.0, 1.0 + TALL, 0.0));
            (0..40).for_each(|_| sim.walk(e, (6.5, 0.0)));
            let mut top = 0.0f64;
            for _ in 0..300 {
                if character(&sim, e).grounded {
                    jump(&mut sim, e);
                }
                sim.walk(e, (held, 0.0));
                top = top.max(sim.at(e).position.y - TALL - 1.0);
            }
            assert!(top > 1.5 && top < 1.62, "{degrees} {held}: {top}");
        }
    }
    // A ceiling that is not quite level does not stop anyone either.
    let mut sim = Sim::with_floor(12);
    let ceiling = sim.wall(v(0.0, 3.6, 0.0), Vec3::new(9.0, 0.5, 9.0));
    sim.turned(ceiling, Quat::from_axis_angle(Vec3::Z, 2f32.to_radians()));
    let e = sim.player(v(3.0, 1.0 + TALL, 0.0));
    for i in 0..60 {
        if i % 20 == 0 {
            jump(&mut sim, e);
        }
        sim.walk(e, (-4.0, 0.0));
        let speed = character(&sim, e).velocity.x;
        assert!(speed < -3.7, "{i}: {speed}");
    }
    let x = sim.at(e).position.x;
    assert!(x < -0.75, "{x}");
}

#[test]
fn walls_that_are_a_hair_off_an_axis_hold() {
    for degrees in [0.0f32, 0.005, 0.03, 0.055, 0.06] {
        // Walking along the wall and into it, or exactly along the axis next to it.
        for into in [4.0f32, 0.0] {
            let mut sim = Sim::default();
            sim.wall(v(0.0, -0.5, 0.0), Vec3::new(90.0, 0.5, 9.0));
            let quad = [
                [-80.0, 0.0, 0.0],
                [80.0, 0.0, 0.0],
                [80.0, 4.0, 0.0],
                [-80.0, 4.0, 0.0],
            ];
            let wall = TriMesh::new(&quad, &[0, 2, 1, 0, 3, 2]).unwrap();
            let wall = mesh(&mut sim, DVec3::ZERO, wall);
            sim.turned(wall, Quat::from_rotation_y(degrees.to_radians()));
            let front = |x: f64| -x * degrees.to_radians().tan() as f64;
            let e = sim.player(v(-70.0, TALL, front(-70.0) - WIDE - 0.002));
            for i in 0..420 {
                sim.walk(e, (20.0, into));
                let at = sim.at(e).position;
                assert!(
                    at.z + WIDE < front(at.x) + 0.006,
                    "{degrees} {into} {i}: {at:?}"
                );
            }
            assert!(sim.at(e).position.x > 69.0, "{degrees} {into}");
        }
    }
    // Rooms that were modelled by hand: every corner is a little off.
    let mut rnd = random();
    for off in [0.0005f32, 0.002, 0.02] {
        for room in 0..20 {
            let mut sim = Sim::with_floor(8);
            let corners = [(-4.0f32, -3.0f32), (4.0, -3.0), (4.0, 3.0), (-4.0, 3.0)];
            let mut points = Vec::new();
            for y in [-1.0f32, 5.0] {
                points.extend(corners.map(|(x, z)| [x + off * rnd(), y, z + off * rnd()]));
            }
            let quad = |i: u32| [i, (i + 1) % 4, (i + 1) % 4 + 4, i, (i + 1) % 4 + 4, i + 4];
            let walls = TriMesh::new(&points, &[0, 1, 2, 3].map(quad).concat()).unwrap();
            mesh(&mut sim, v(0.0, 1.0, 0.0), walls);
            let e = sim.player(v(0.0, 1.0 + TALL, 0.0));
            for i in 0..12 {
                let a = 3.0 * rnd();
                (0..90).for_each(|_| sim.walk(e, (4.0 * a.cos(), 4.0 * a.sin())));
                let at = sim.at(e).position;
                let inside = at.x.abs() < 3.71 && at.z.abs() < 2.71;
                assert!(inside, "{off} {room} {i}: {at:?}");
            }
        }
    }
}

#[test]
fn a_side_that_leans_does_not_lift_a_character() {
    let feet = |sim: &Sim, e: Entity| sim.at(e).position.y - TALL - 1.0;
    for degrees in [0.2f32, 0.5, 5.0] {
        let mut sim = Sim::with_floor(14);
        let rock = sim.wall(v(0.0, 2.5, 0.0), Vec3::new(0.5, 1.5, 0.5));
        let e = sim.player(v(1.6, 1.0 + TALL, 0.0));
        for i in 0..600 {
            let angle = degrees.to_radians() * (i as f32 * 0.026).sin();
            sim.turned(rock, Quat::from_axis_angle(Vec3::Z, angle));
            sim.walk(e, (-3.0, 0.0));
            assert!(feet(&sim, e) < 1e-3, "{degrees} {i}: {}", feet(&sim, e));
        }
    }
    // Neither does a crate that it presses against a wall.
    for (mass, turn, aside) in [(5.0, 20.0f32, 0.15), (2.0, 10.0, 0.0), (20.0, 33.0, -0.1)] {
        let mut sim = Sim::with_floor(9);
        sim.wall(v(5.0, 2.5, 0.0), Vec3::new(1.0, 1.5, 8.0));
        let rb = RigidBody {
            mass,
            ..RigidBody::default()
        };
        let load = sim.cube(v(2.5, 1.25, aside), Vec3::splat(0.25), rb);
        sim.turned(load, Quat::from_rotation_y(turn.to_radians()));
        let e = sim.player(v(1.0, 1.0 + TALL, 0.0));
        for i in 0..300 {
            sim.walk(e, (3.0, 0.0));
            assert!(feet(&sim, e) < 0.01, "{mass} {i}: {}", feet(&sim, e));
        }
    }
}

#[test]
fn a_character_held_by_steep_slopes_does_not_gather_speed() {
    let mut sim = Sim::default();
    let valley = ground(2, 8.0, |x, _| x.abs() * 80f32.to_radians().tan());
    mesh(&mut sim, DVec3::ZERO, valley);
    let e = sim.player(v(0.0, 6.0, 0.0));
    sim.run(300);
    let cc = character(&sim, e);
    assert!(cc.grounded && cc.velocity.y == 0.0, "{cc:?}");
}

#[test]
fn the_edge_of_a_plateau_does_not_pull() {
    for wide in [0.5f32, 1.0, 2.0, 3.0] {
        for (inside, speed) in [(0.05, 0.0), (0.25, 0.0), (0.05, 3.0), (0.25, 3.0)] {
            let mut sim = Sim::default();
            // The face of the plateau is steep and 4 m high.
            let height = move |x: f32, _| (4.0 + x * 4.0 / wide).clamp(0.0, 4.0);
            mesh(&mut sim, DVec3::ZERO, ground(40, 0.5, height));
            let e = sim.player(v(inside, 4.01 + TALL, -6.0));
            (0..180).for_each(|_| sim.walk(e, (0.0, speed)));
            let x = sim.at(e).position.x;
            assert!((x - inside).abs() < 1e-3, "{wide} {speed}: {inside} {x}");
        }
    }
}

#[test]
fn a_character_between_steep_slopes_can_jump_out() {
    let mut sim = Sim::default();
    let valley = ground(2, 6.0, |x, _| x.abs() * 60f32.to_radians().tan());
    mesh(&mut sim, DVec3::ZERO, valley);
    let e = sim.player(v(0.5, 4.0, 0.0));
    sim.run(300);
    assert!(character(&sim, e).grounded, "{:?}", character(&sim, e));
    let low = sim.at(e).position;
    let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
    cc.velocity.y = 8.0;
    sim.run(20);
    assert!(sim.at(e).position.y > low.y + 1.0);
}

#[test]
fn hills_carry_a_character_without_letting_it_in() {
    let hills = |x: f32, z: f32| (x * 0.9).sin() * 0.7 + (z * 0.8).cos() * 0.6;
    let mut sim = Sim::default();
    let hills = mesh(&mut sim, v(3.0, -2.0, 1.0), ground(80, 0.5, hills));
    sim.world
        .get_mut::<TransformComponent>(hills)
        .unwrap()
        .scale = Vec3::new(1.0, 0.9, 1.1);
    let e = sim.player(v(0.0, 4.0, 0.0));
    sim.run(90);
    let mut air = 0;
    for i in 0..3000 {
        let a = (i / 60) as f32 * 2.1;
        let mut way = (5.0 * a.cos(), 5.0 * a.sin());
        let at = sim.at(e).position;
        if at.x.abs().max(at.z.abs()) > 15.0 {
            way = (-at.x.signum() as f32 * 3.5, -at.z.signum() as f32 * 3.5);
        }
        sim.walk(e, way);
        let gap = clearance(&sim, e);
        assert!(gap > -5e-3, "{i}: {gap} {:?}", sim.at(e));
        air += !character(&sim, e).grounded as i32;
    }
    assert!(air < 30, "{air}");
}

#[test]
fn walls_of_a_mesh_turn_a_character_along() {
    for turn in [0.0f32, 0.3, 0.785, 1.2] {
        for cells in [1, 8] {
            let mut sim = Sim::default();
            let walls = mesh(&mut sim, v(0.0, 3.0, 0.0), room(3.0, cells));
            sim.turned(walls, Quat::from_rotation_y(turn));
            let e = sim.player(v(0.0, 1.0, 0.0));
            for k in 0..24 {
                let a = k as f32 * 0.7;
                let (mut path, mut top) = (0.0, 0.0f64);
                for i in 0..90 {
                    let before = sim.at(e).position;
                    if i == 30 {
                        let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
                        cc.velocity.y = 14.0;
                    }
                    sim.walk(e, (6.0 * a.cos(), 6.0 * a.sin()));
                    let at = sim.at(e).position;
                    path += (at - before).length();
                    top = top.max(at.y);
                    let inside = Quat::from_rotation_y(-turn).rotate_vec3(at.as_vec3());
                    let furthest = inside.x.abs().max(inside.z.abs());
                    // All four corners stay inside.
                    let corner = WIDE as f32 * (turn.sin().abs() + turn.cos().abs());
                    assert!(furthest + corner < 3.001, "{turn} {k}: {inside:?}");
                    assert!(at.y > TALL - 1e-3 && at.y < 6.0 - TALL + 1e-3);
                }
                assert!(path > 1.0, "{turn} {k}: got stuck");
                assert!(top > 5.1, "{turn} {k}: does not reach the ceiling: {top}");
            }
        }
    }
}

#[test]
fn mesh_blocks_and_boxes_work_together() {
    // From blocks over a box onto a mesh and down its slope to blocks again.
    let mut sim = Sim::default();
    for x in -12..12 {
        for z in -3..3 {
            sim.voxels.set_block(IVec3::new(x, 0, z), BlockId::STONE);
        }
        if x < -6 {
            for z in -3..3 {
                sim.voxels.set_block(IVec3::new(x, 1, z), BlockId::STONE);
            }
        }
    }
    sim.wall(v(-5.0, 1.5, 0.0), Vec3::new(1.0, 0.5, 3.0));
    let slope = ground(1, 6.0, |x, _| 0.5 - x / 6.0);
    mesh(&mut sim, v(-1.0, 1.0, 0.0), slope);
    let e = sim.player(v(-9.0, 3.0, 0.0));
    sim.run(30);
    let (mut heights, mut air) = (Vec::new(), 0);
    for _ in 0..200 {
        sim.walk(e, (5.0, 0.0));
        heights.push(sim.at(e).position.y - TALL);
        air += !character(&sim, e).grounded as i32;
    }
    // One centimetre is left between the end of the slope and the blocks.
    assert!(air < 4, "{air}");
    let falls = heights.windows(2).all(|h| h[1] <= h[0] + 1e-3);
    assert!(falls && (heights[0] - 2.0).abs() < 1e-3, "{heights:?}");
    assert!((heights[199] - 1.0).abs() < 1e-3, "{}", heights[199]);
}

#[test]
fn only_a_sheet_stops_a_character_from_behind() {
    for two_sided in [false, true] {
        let mut sim = Sim::with_floor(8);
        let plate = mesh(&mut sim, v(0.0, 4.0, 0.0), ground(4, 1.0, |_, _| 0.0));
        let collider = sim.world.get_mut::<MeshCollider>(plate).unwrap();
        collider.two_sided = two_sided;
        let e = sim.player(v(0.2, 1.0 + TALL, 0.1));
        let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
        cc.velocity.y = 14.0;
        sim.run(120);
        let y = sim.at(e).position.y - TALL;
        let wanted = if two_sided { 1.0 } else { 4.0 };
        assert!((y - wanted).abs() < 1e-3, "{two_sided}: {y}");
    }
}

/// Box whose upper face goes up from the origin, by default along x.
fn plank(sim: &mut Sim, degrees: f32) -> Entity {
    plank_to(sim, 0.0, degrees)
}

fn plank_to(sim: &mut Sim, heading: f32, degrees: f32) -> Entity {
    let turn = Quat::from_axis_angle(Vec3::Z, degrees.to_radians());
    let turn = Quat::from_rotation_y(-heading.to_radians()) * turn;
    let half = Vec3::new(5.0, 0.5, 3.0);
    let middle = turn.rotate_vec3(Vec3::new(half.x, -half.y, 0.0));
    let e = sim.wall(v(0.0, 1.0, 0.0) + middle.as_dvec3(), half);
    sim.turned(e, turn)
}

#[test]
fn turned_boxes_are_slopes_and_walls_of_their_own_shape() {
    for degrees in [10.0f32, 30.0, 45.0] {
        let mut sim = Sim::with_floor(12);
        plank(&mut sim, degrees);
        let e = sim.player(v(-1.0, 1.0 + TALL, 0.0));
        let slope = degrees.to_radians().tan() as f64;
        // The front edge of the feet stands on the slope.
        let gap = |at: DVec3| at.y - TALL - 1.0 - (at.x + WIDE).max(0.0) * slope;
        let up_and_down = [3.0f32; 90].into_iter().chain([-3.0; 70]);
        for (i, speed) in up_and_down.enumerate() {
            sim.walk(e, (speed, 0.0));
            let (at, on) = (sim.at(e).position, character(&sim, e).grounded);
            assert!(gap(at).abs() < 2e-3 && on, "{degrees} {i}: {at:?} {on}");
            assert!(i != 89 || at.x > 1.0, "{degrees}: {at:?}");
        }
        // Going up across both axes it does not rise faster than a support may.
        let mut sim = Sim::with_floor(12);
        plank_to(&mut sim, 45.0, degrees);
        let e = sim.player(v(-1.0, 1.0 + TALL, -1.0));
        let mut before = sim.at(e).position;
        for i in 0..60 {
            sim.walk(e, (6.0, 6.0));
            let at = sim.at(e).position;
            let along = (at.x + at.z + 2.0 * WIDE).max(0.0) / 2f64.sqrt();
            let (risen, gap) = (at.y - before.y, at.y - TALL - 1.0 - along * slope);
            assert!(
                risen < 0.0501 && gap > -2e-3,
                "{degrees} {i}: {risen} {gap}"
            );
            before = at;
        }
        assert!(before.y > 2.0, "{degrees}: {before:?}");
    }
    let mut sim = Sim::with_floor(12);
    plank(&mut sim, 55.0);
    let e = sim.player(v(-1.0, 1.0 + TALL, 0.0));
    (0..90).for_each(|_| sim.walk(e, (3.0, 0.0)));
    let at = sim.at(e).position;
    assert!((at.x + WIDE).abs() < 1e-3 && (at.y - 1.0 - TALL).abs() < 1e-3);
}

#[test]
fn walls_only_take_the_part_of_a_speed_that_leads_into_them() {
    for turn in [0.0f32, 0.1, 1.0, 10.0, 30.0, 45.0, 60.0, 89.0] {
        for into in [10.0f32, 45.0, 80.0, 100.0, 135.0, 170.0] {
            let mut sim = Sim::default();
            sim.wall(v(0.0, -0.5, 0.0), Vec3::new(30.0, 0.5, 30.0));
            let q = Quat::from_rotation_y(-turn.to_radians());
            let (along, inwards) = (q.rotate_vec3(Vec3::X), q.rotate_vec3(Vec3::Z));
            let wall = sim.wall((inwards + Vec3::Y).as_dvec3(), Vec3::new(20.0, 1.0, 1.0));
            sim.turned(wall, q);
            let (sin, cos) = into.to_radians().sin_cos();
            let way = (along * cos + inwards * sin) * 4.0;
            let start = inwards * -0.6 - along * cos.signum();
            let e = sim.player(start.as_dvec3() + v(0.0, TALL, 0.0));
            (0..40).for_each(|_| sim.walk(e, (way.x, way.z)));
            let before = sim.at(e).position;
            (0..60).for_each(|_| sim.walk(e, (way.x, way.z)));
            let gone = (sim.at(e).position - before).as_vec3();
            let wanted = along * (4.0 * cos);
            assert!((gone - wanted).length() < 0.02, "{turn} {into}: {gone:?}");
        }
    }
}

/// Steps from 2 m before an edge to 1.5 m behind it, where two turned boxes meet of which one rises
/// and the other one falls.
fn cross((up, down): (f32, f32), turn: f32, aside: f32) -> Option<usize> {
    let mut sim = Sim::default();
    let turn = Quat::from_rotation_y(turn.to_radians());
    for (side, tilt) in [(-1.0f32, up), (1.0, -down)] {
        let q = turn * Quat::from_axis_angle(Vec3::Z, tilt.to_radians());
        let middle = q.rotate_vec3(Vec3::new(side * 10.0, -0.5, 0.0));
        let slab = sim.wall(middle.as_dvec3(), Vec3::new(10.0, 0.5, 20.0));
        sim.turned(slab, q);
    }
    let over = turn.rotate_vec3(Vec3::X);
    let e = sim.player((over * -2.0).as_dvec3() + v(0.0, TALL, 0.0));
    sim.run(60);
    let (sin, cos) = aside.to_radians().sin_cos();
    let way = turn.rotate_vec3(Vec3::new(cos, 0.0, sin)) * (3.0 / cos);
    (0..150).find(|_| {
        sim.walk(e, (way.x, way.z));
        sim.at(e).position.as_vec3().dot(over) > 1.5
    })
}

#[test]
fn edges_between_turned_boxes_are_crossed_at_any_angle() {
    let mut rnd = random();
    for i in 0..150 {
        let slopes = (20.0 + 15.0 * rnd(), 17.5 + 17.5 * rnd());
        let (turn, aside) = (180.0 * rnd(), 45.0 * rnd());
        let steps = cross(slopes, turn, aside);
        let even = steps.is_some_and(|n| (66..74).contains(&n));
        assert!(even, "{i}: {slopes:?} {turn} {aside}: {steps:?}");
    }
}

#[test]
fn low_edges_are_walked_over() {
    let lay: [fn(&mut Sim, f32); 4] = [
        |sim, high| _ = sim.wall(v(1.0, 1.0, 0.0), Vec3::new(1.0, high, 2.0)),
        |sim, high| {
            let e = sim.wall(v(1.0, 1.0, 0.0), Vec3::new(1.0, high, 2.0));
            sim.turned(e, Quat::from_rotation_y(0.1));
        },
        |sim, high| {
            let outline = [
                (-5.0, 0.0),
                (0.0, 0.0),
                (0.0, high),
                (2.0, high),
                (2.0, 0.0),
            ];
            mesh(sim, v(0.0, 1.0, 0.0), profile(outline));
        },
        |sim, high| {
            let half = Vec3::new(1.0, 0.5 * high, 2.0);
            let heavy = RigidBody {
                mass: 200.0,
                ..RigidBody::default()
            };
            sim.cube(v(1.0, 1.0 + 0.5 * high as f64, 0.0), half, heavy);
        },
    ];
    for (kind, lay) in lay.into_iter().enumerate() {
        for (high, speed) in [(0.005f32, 2.0f32), (0.024, 1.0), (0.024, 6.5), (0.06, 6.5)] {
            let mut sim = Sim::with_floor(6);
            lay(&mut sim, high);
            let e = sim.player(v(-1.5, 1.0 + TALL, 0.0));
            sim.run(30);
            let steps = (3.0 / speed * 60.0) as usize;
            for i in 0..steps {
                sim.walk(e, (speed, 0.0));
                let (at, up) = (sim.at(e).position, character(&sim, e).grounded);
                let feet = (at.y - TALL - 1.0) as f32;
                assert!(up, "{kind} {high} {speed} {i}: in the air");
                assert!(feet < high + 0.002, "{kind} {high} {speed} {i}: {feet}");
            }
            let gone = sim.at(e).position.x + 1.5;
            if high < 0.03 {
                let wanted = steps as f64 / 60.0 * speed as f64;
                assert!(gone > wanted - 0.01, "{kind} {high} {speed}: {gone}");
            } else if kind < 3 {
                assert!(gone < 1.5, "{kind} {high} {speed}: {gone}");
            }
        }
    }
}

/// Ten planks between two banks. They give way under the feet, so the end of the next one is a
/// little higher.
#[test]
fn a_hanging_bridge_is_crossed() {
    let mut rnd = random();
    for i in 0..16 {
        let mut sim = Sim::default();
        let (turn, aside) = (Quat::from_rotation_y(rnd()), 0.02 * rnd());
        let place = |x: f64, y: f32| turn.rotate_vec3(Vec3::new(x as f32, y, 0.0)).as_dvec3();
        let banks = [-8.0, 8.0].map(|x| {
            let e = sim.wall(place(x, -1.0), Vec3::new(3.0, 1.0, 3.0));
            sim.turned(e, turn)
        });
        let planks = [(); 10].map(|_| {
            let rb = RigidBody {
                mass: 50.0,
                ..RigidBody::default()
            };
            sim.cube(DVec3::ZERO, Vec3::new(0.49, 0.1, 1.5), rb)
        });
        for (k, &e) in planks.iter().enumerate() {
            sim.turned(e, turn);
            let tr = sim.world.get_mut::<TransformComponent>(e).unwrap();
            tr.position = place(k as f64 - 4.5, -0.1);
        }
        let row: Vec<_> = banks[..1]
            .iter()
            .chain(&planks)
            .chain(&banks[1..])
            .collect();
        for (k, pair) in row.windows(2).enumerate() {
            let axis = turn.rotate_vec3(Vec3::Z);
            let at = place(k as f64 - 5.0, -0.1);
            let hinge = JointKind::Hinge;
            let j = Joint::connect(&sim.world, *pair[1], Some(*pair[0]), hinge, at, axis);
            sim.world.insert(*pair[1], j.unwrap());
        }
        let e = sim.player(place(-6.0, TALL as f32));
        sim.run(60);
        let speed = 3.0 + rnd();
        let way = turn.rotate_vec3(Vec3::new(speed * aside.cos(), 0.0, speed * aside.sin()));
        let over = turn.rotate_vec3(Vec3::X);
        let along = |sim: &Sim| sim.at(e).position.as_vec3().dot(over);
        let steps = (0..400).find(|_| {
            sim.walk(e, (way.x, way.z));
            along(&sim) > 6.0
        });
        let even = steps.is_some_and(|n| (n as f32) < 1.1 * 12.0 * 60.0 / speed);
        assert!(even, "{i}: {steps:?} at {speed} m/s, {}", along(&sim));
    }
}

#[test]
fn a_walk_does_not_depend_on_the_order_of_storage() {
    let walk = |scene: usize, shuffled: bool| {
        let mut rnd = random();
        (0..scene * 13).for_each(|_| _ = rnd());
        let mut sim = Sim::with_floor(8);
        let rocks = [(); 18].map(|_| {
            let at = [3.0, 0.5, 3.0].map(|w| (w * rnd()) as f64);
            let half = Vec3::new(1.2 + rnd(), 1.2 + rnd(), 1.2 + rnd()) * 0.4;
            let axis = Vec3::new(rnd(), rnd(), rnd()).normalize();
            let e = sim.wall(v(at[0], 1.3 + at[1], at[2]), half);
            sim.turned(e, Quat::from_axis_angle(axis, 3.0 * rnd()))
        });
        for &e in rocks.iter().step_by(3).filter(|_| shuffled) {
            let collider = sim.world.remove::<BoxCollider>(e).unwrap();
            sim.world.insert(e, collider);
        }
        let e = sim.player(v(5.0, 1.0 + TALL, 5.0));
        let mut a = 0.0f32;
        for i in 0..600 {
            if i % 40 == 0 {
                let at = sim.at(e).position;
                a = (-at.z as f32).atan2(-at.x as f32) + rnd();
            }
            if i % 61 == 0 && character(&sim, e).grounded {
                jump(&mut sim, e);
            }
            sim.walk(e, (4.0 * a.cos(), 4.0 * a.sin()));
        }
        sim.at(e).position
    };
    for scene in 0..60 {
        assert_eq!(walk(scene, false), walk(scene, true), "{scene}");
    }
}

#[test]
fn a_slope_ends_where_the_ceiling_is_too_low() {
    let ceilings: [fn(&mut Sim); 3] = [
        |sim| {
            for i in 0..14 * 6 {
                let at = IVec3::new(i / 6, 4, i % 6 - 3);
                sim.voxels.set_block(at, BlockId::STONE);
            }
        },
        |sim| _ = sim.wall(v(7.0, 5.0, 0.0), Vec3::new(7.0, 1.0, 3.0)),
        |sim| {
            let plate = mesh(sim, v(7.0, 4.0, 0.0), ground(1, 14.0, |_, _| 0.0));
            let collider = sim.world.get_mut::<MeshCollider>(plate).unwrap();
            collider.two_sided = true;
        },
    ];
    for (kind, ceiling) in ceilings.into_iter().enumerate() {
        for (degrees, on_mesh) in [(15.0f32, false), (45.0, false), (15.0, true), (45.0, true)] {
            let mut sim = Sim::with_floor(12);
            if on_mesh {
                mesh(&mut sim, v(0.0, 1.0, 0.0), ramp(degrees));
            } else {
                plank(&mut sim, degrees);
            }
            ceiling(&mut sim);
            let e = sim.player(v(-2.0, 1.0 + TALL, 0.0));
            // The ceiling is at y = 4, so the feet can go up to 2.3.
            let end = 1.3 / degrees.to_radians().tan() as f64 - WIDE;
            for i in 0..300 {
                sim.walk(e, (4.0, 0.5));
                let at = sim.at(e).position;
                let fits = at.y + TALL < 4.0 + 1e-4 && at.x < end + 1e-3;
                assert!(fits, "{kind} {degrees} {on_mesh} {i}: {at:?}");
            }
            let at = sim.at(e).position;
            assert!(at.x > end - 0.02, "{kind} {degrees} {on_mesh}: {at:?}");
            // It still goes along the ceiling, and back.
            assert!(at.z > 2.0, "{kind} {degrees} {on_mesh}: {at:?}");
            assert_eq!(character(&sim, e).velocity.x, 0.0);
            (0..60).for_each(|_| sim.walk(e, (-4.0, 0.0)));
            assert!(sim.at(e).position.x < end - 1.0, "{kind} {degrees}");
        }
    }
}

/// Steps with a character that walks against bodies in front of a wall at x = 4. Returns how far
/// they get into the wall at most and in the end.
fn press(sim: &mut Sim, bodies: &[Entity], speed: f32) -> (f32, f32) {
    let player = sim.player(v(-0.3, 1.0 + TALL, 0.5));
    let past = |sim: &Sim| {
        let end = |&e: &Entity| collider_bounds(&sim.world, e).unwrap().max.x - 4.0;
        bodies.iter().map(end).fold(f32::MIN, f32::max)
    };
    let mut most = f32::MIN;
    for _ in 0..200 {
        sim.walk(player, (speed, 0.0));
        most = most.max(past(sim));
        for &e in bodies {
            let d = (sim.at(e).position - sim.at(player).position)
                .as_vec3()
                .abs();
            let inside = d.x < WIDE as f32 && d.y < TALL as f32 && d.z < WIDE as f32;
            assert!(!inside, "body in the character: {:?}", sim.at(e));
        }
    }
    (most, past(sim))
}

#[test]
fn a_character_does_not_press_bodies_through_a_wall() {
    let walls: [fn(&mut Sim); 3] = [
        |sim| {
            for i in 0..16 * 2 * 4 {
                let at = IVec3::new(4 + i % 4, 1 + i / 4 % 2, i / 8 - 8);
                sim.voxels.set_block(at, BlockId::STONE);
            }
        },
        |sim| _ = sim.wall(v(6.0, 2.0, 0.0), Vec3::new(2.0, 1.0, 8.0)),
        |sim| {
            let upright = ground(1, 16.0, |_, _| 0.0);
            let e = mesh(sim, v(4.0, 1.0, 0.0), upright);
            sim.turned(e, Quat::from_axis_angle(Vec3::Z, 90f32.to_radians()));
        },
    ];
    for (kind, wall) in walls.into_iter().enumerate() {
        for mass in [0.1f32, 1.0, 50.0] {
            for speed in [3.0f32, 6.5, 9.0] {
                for shape in 0..7 {
                    let mut sim = Sim::with_floor(9);
                    wall(&mut sim);
                    let rb = RigidBody {
                        mass,
                        ..RigidBody::default()
                    };
                    let at = |x: f64, half: f32| v(x, 1.0 + half as f64, 0.5);
                    let cube = |sim: &mut Sim, x: f64, half: f32| {
                        sim.cube(at(x, half), Vec3::splat(half), rb)
                    };
                    let bodies = match shape {
                        0 => vec![cube(&mut sim, 2.0, 0.5)],
                        1 => vec![cube(&mut sim, 2.0, 0.25)],
                        2 => vec![sim.ball(at(2.0, 0.5), 0.5, rb)],
                        3 => vec![sim.capsule(at(2.0, 0.25), LYING, (0.25, 1.8), rb)],
                        5 => vec![cube(&mut sim, 2.0, 0.1)],
                        4 => [1.0, 2.01, 3.02].map(|x| cube(&mut sim, x, 0.5)).to_vec(),
                        _ => {
                            let e = cube(&mut sim, 2.0, 0.5);
                            vec![sim.turned(e, Quat::from_rotation_y(0.6))]
                        }
                    };
                    let (most, end) = press(&mut sim, &bodies, speed);
                    let case = (kind, mass, speed, shape);
                    // A row of crates gives way sideways, and then one of them hits the wall.
                    let row = shape == 4;
                    let limit = if speed > 7.0 || row { 0.05 } else { 0.003 };
                    assert!(most < limit && end < 0.02, "{case:?}: {most} {end}");
                }
            }
        }
    }
}

#[test]
fn a_crate_of_any_size_can_be_pressed_against_a_wall() {
    let mut random = random();
    // Half sizes, mass, speed and place of the character, and how it goes on along the wall.
    let mut cases = vec![
        (Vec3::new(0.46, 0.29, 0.45), 7.1, 7.3, 0.36, -0.9, 190),
        (Vec3::new(0.48, 0.26, 0.5), 0.12, 3.9, 0.39, -1.9, 231),
        (Vec3::new(0.26, 0.47, 0.45), 6.18, 5.8, 0.7, -2.4, 219),
        (Vec3::new(0.23, 0.24, 0.48), 0.21, 7.0, 0.36, 0.1, 102),
        (Vec3::new(0.47, 0.2, 0.41), 3.43, 5.6, 0.3, 2.7, 230),
        (Vec3::new(0.12, 0.24, 0.41), 3.97, 5.3, 0.28, 2.1, 201),
    ];
    for _ in 0..100 {
        let half = Vec3::new(random(), random(), random()) * 0.2 + Vec3::splat(0.3);
        let (mass, speed) = (0.4 + 0.3 * random(), 7.0 + 2.0 * random());
        cases.push((half, mass, speed, 0.5 + 0.3 * random(), 3.0 * random(), 100));
    }
    for (i, (half, mass, speed, place, aside, turn)) in cases.into_iter().enumerate() {
        for wall in 0..3 {
            let mut sim = Sim::with_floor(9);
            match wall {
                0 => _ = sim.wall(v(4.1, 2.5, 0.0), Vec3::new(0.1, 1.5, 9.0)),
                1 => {
                    let upright = ground(1, 18.0, |_, _| 0.0);
                    let e = mesh(&mut sim, v(4.0, 1.0, 0.0), upright);
                    sim.turned(e, Quat::from_axis_angle(Vec3::Z, 90f32.to_radians()));
                }
                _ => {
                    for i in 0..18 * 3 {
                        let at = IVec3::new(4, 1 + i % 3, i / 3 - 9);
                        sim.voxels.set_block(at, BlockId::STONE);
                    }
                }
            }
            let rb = RigidBody {
                mass,
                ..RigidBody::default()
            };
            let e = sim.cube(v(2.5, 1.0 + half.y as f64, 0.5), half, rb);
            let p = sim.player(v(-0.2, 1.86, place as f64));
            for step in 0..turn + 100 {
                let c = sim.world.get_mut::<CharacterController>(p).unwrap();
                c.velocity.x = speed;
                c.velocity.z = if step > turn { aside } else { 0.0 };
                sim.run(1);
                let deep = collider_bounds(&sim.world, e).unwrap().max.x - 4.0;
                assert!(deep < 0.04, "{i} {wall} {step}: {deep}");
            }
        }
    }
}

#[test]
fn a_crate_held_against_a_wall_stays_out_of_it() {
    // For ten seconds, and in the end along the wall.
    for (mass, speed) in [(3.0f32, 6.5f32), (5.0, 6.5), (6.0, 5.5), (10.0, 6.5)] {
        for start in 0..6 {
            let mut sim = Sim::with_floor(8);
            for i in 0..16 * 3 {
                let at = IVec3::new(4, 1 + i % 3, i / 3 - 8);
                sim.voxels.set_block(at, BlockId::STONE);
            }
            let rb = RigidBody {
                mass,
                ..RigidBody::default()
            };
            let at = v(1.6 + 0.07 * start as f64, 1.4, 0.0);
            let crate_ = sim.cube(at, HALF * 0.8, rb);
            let e = sim.player(v(0.0, 1.0 + TALL, 0.0));
            for step in 0..600 {
                sim.walk(e, (speed, if step < 500 { 0.0 } else { 2.0 }));
                let b = collider_bounds(&sim.world, crate_).unwrap();
                let deep = (b.max.x - 4.0).max(1.0 - b.min.y);
                assert!(deep < 0.05, "{mass} {speed} {start} {step}: {deep}");
            }
        }
    }
}

#[test]
fn a_held_plank_stays_in_front_of_a_thin_wall() {
    // Half the size of what is held by its near end and the speed of the character.
    for (half, speed) in [
        (Vec3::new(0.6, 0.04, 0.12), 5.0f32),
        (Vec3::new(0.5, 0.04, 0.5), 8.0),
        (Vec3::new(0.5, 0.5, 0.04), 8.0),
    ] {
        for thick in [0.1f64, 0.2, 0.5] {
            for kind in [JointKind::Point, JointKind::Weld, JointKind::Hinge] {
                let mut sim = Sim::default();
                sim.wall(v(0.0, -0.5, 0.0), Vec3::new(8.0, 0.5, 8.0));
                let wall = Vec3::new(thick as f32 / 2.0, 2.0, 5.0);
                sim.wall(v(5.0 + thick / 2.0, 2.0, 0.0), wall);
                let (e, plank) = bearer(&mut sim, kind, half, 5.0);
                for step in 0..300 {
                    sim.walk(e, (speed, 0.0));
                    let far = collider_bounds(&sim.world, plank).unwrap().max.x;
                    assert!(far < 5.06, "{half:?} {thick} {kind:?} {step}: {far}");
                }
                // The wall stops the character, not what it holds.
                assert!((sim.at(e).position.x - 4.68).abs() < 0.01);
            }
        }
    }
}

/// A character with something of the given mass on a joint 0.5 m in front of its middle.
fn bearer(sim: &mut Sim, kind: JointKind, half: Vec3, mass: f32) -> (Entity, Entity) {
    let e = sim.player(v(2.0, 0.01 + TALL, 0.0));
    let rb = RigidBody {
        mass,
        ..RigidBody::default()
    };
    let hand = v(2.5, 1.0, 0.0);
    let held = sim.cube(hand + v(half.x as f64, 0.0, 0.0), half, rb);
    let hold = Joint::connect(&sim.world, held, Some(e), kind, hand, Vec3::Y);
    sim.world.insert(held, hold.unwrap());
    (e, held)
}

#[test]
fn a_character_walks_freely_with_what_it_holds() {
    // Whatever swings against its legs or hangs at an angle in front of it.
    for kind in [
        JointKind::Point,
        JointKind::Weld,
        JointKind::Hinge,
        JointKind::Distance,
    ] {
        for (half, turn) in [
            (Vec3::splat(0.3), 0.3f32),
            (Vec3::new(1.0, 0.05, 0.05), -0.2),
        ] {
            let mut sim = Sim::default();
            sim.wall(v(0.0, -0.5, 0.0), Vec3::new(40.0, 0.5, 40.0));
            let (e, held) = bearer(&mut sim, kind, half, 5.0);
            sim.turned(held, Quat::from_rotation_y(turn));
            for _ in 0..120 {
                sim.walk(e, (5.0, 0.0));
            }
            let at = sim.at(e).position;
            assert!(
                (at.x - 12.0).abs() < 0.01 && at.z == 0.0,
                "{kind:?}: {at:?}"
            );
            for _ in 0..120 {
                sim.walk(e, (0.0, -5.0));
            }
            let at = sim.at(e).position;
            assert!((at.z + 10.0).abs() < 0.01, "{kind:?}: {at:?}");
            // It comes along.
            let behind = (sim.at(held).position - at).length();
            assert!(behind < 2.0, "{kind:?}: {behind}");
        }
    }
}

#[test]
fn a_character_holds_no_more_than_it_is_strong() {
    for kind in [
        JointKind::Point,
        JointKind::Weld,
        JointKind::Hinge,
        JointKind::Distance,
    ] {
        for (mass, strength, lifted) in
            [(10.0, 400.0, true), (40.0, 400.0, false), (40.0, 2e3, true)]
        {
            let mut sim = Sim::default();
            sim.wall(v(0.0, -0.5, 0.0), Vec3::new(8.0, 0.5, 8.0));
            let (e, held) = bearer(&mut sim, kind, Vec3::splat(0.2), mass);
            let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
            cc.strength = strength;
            sim.run(180);
            let low = collider_bounds(&sim.world, held).unwrap().min.y;
            assert_eq!(low > 0.2, lifted, "{kind:?} {mass} {strength}: {low}");
        }
    }
}

#[test]
fn a_character_cannot_hold_a_long_plank_by_its_end() {
    // It could bear the weight, but not at an arm of 4 m.
    for kind in [JointKind::Weld, JointKind::Hinge] {
        for (mass, strength, level) in [(4.0, 400.0, true), (6.0, 400.0, false), (6.0, 2e3, true)] {
            let mut sim = Sim::default();
            sim.wall(v(0.0, -0.5, 0.0), Vec3::new(8.0, 0.5, 8.0));
            let (e, held) = bearer(&mut sim, kind, Vec3::new(4.0, 0.05, 0.2), mass);
            let cc = sim.world.get_mut::<CharacterController>(e).unwrap();
            cc.strength = strength;
            let joint = sim.world.get_mut::<Joint>(held).unwrap();
            joint.axis = Vec3::Z;
            (joint.min_angle, joint.max_angle) = (0.0, 5.0);
            sim.run(180);
            let low = collider_bounds(&sim.world, held).unwrap().min.y;
            assert_eq!(low > 0.9, level, "{kind:?} {mass} {strength}: {low}");
        }
    }
}

#[test]
fn a_rigid_body_does_not_make_a_static_loose() {
    // A mesh and a box with a body hold bodies, so they hold characters, too.
    let mut sim = Sim::default();
    let floor = mesh(&mut sim, v(0.0, 1.0, 0.0), ground(16, 1.0, |_, _| 0.0));
    let ceiling = sim.wall(v(3.0, 3.3, 0.0), Vec3::new(3.0, 0.25, 2.0));
    for e in [floor, ceiling] {
        sim.world.insert(e, RigidBody::default());
    }
    let e = sim.player(v(-2.0, 1.01 + TALL, 0.0));
    for i in 0..120 {
        if i == 40 {
            jump(&mut sim, e);
        }
        sim.walk(e, (4.0, 0.0));
        let at = sim.at(e).position;
        assert!(at.y > 0.999 + TALL, "{i}: {at:?}");
        assert!(at.x < 0.0 || at.y < 3.06 - TALL, "{i}: {at:?}");
    }
}

#[test]
fn a_character_with_impossible_numbers_stands_still() {
    let odd: [fn(&mut CharacterController); 4] = [
        |cc| cc.half_extents.x = -0.03,
        |cc| cc.half_extents.y = f32::NAN,
        |cc| cc.velocity.y = f32::NAN,
        |cc| cc.strength = -1e5,
    ];
    for (i, odd) in odd.into_iter().enumerate() {
        let mut sim = Sim::with_floor(8);
        let e = sim.player(v(0.0, 2.0, 0.0));
        let crates = [-0.4, 0.7].map(|x| sim.cube(v(x, 1.5, 0.0), HALF, RigidBody::default()));
        odd(sim.world.get_mut::<CharacterController>(e).unwrap());
        (0..120).for_each(|_| sim.walk(e, (3.0, 0.0)));
        assert_eq!(sim.at(e).position, v(0.0, 2.0, 0.0), "{i}");
        assert!(crates.iter().all(|&e| sim.rb(e).sleeping), "{i}");
    }
}

#[test]
fn a_character_kicks_nothing_faster_than_it_walks() {
    for (mass, speed) in [(0.2, 2.0), (0.2, 6.5), (1.0, 2.0), (1.0, 6.5), (5.0, 2.0)] {
        let mut sim = Sim::with_floor(12);
        let rb = RigidBody {
            mass,
            friction: 0.0,
            restitution: 1.0,
            ..RigidBody::default()
        };
        let ball = sim.ball(v(2.0, 1.4, 0.0), 0.4, rb);
        let e = sim.player(v(0.0, 1.0 + TALL, 0.0));
        let mut most = 0.0f32;
        for _ in 0..90 {
            sim.walk(e, (speed, 0.0));
            most = most.max(sim.rb(ball).velocity.x);
        }
        assert!((most / speed - 1.0).abs() < 0.01, "{mass} {speed}: {most}");
    }
}

#[test]
fn a_character_pushes_as_hard_as_it_is_strong() {
    let speeds = |mass: f32, strength: f32| {
        let mut sim = Sim::with_floor(16);
        let rb = RigidBody {
            mass,
            ..RigidBody::default()
        };
        let crate_ = sim.cube(v(-10.0, 1.5, 0.5), HALF, rb);
        let player = sim.player(v(-10.83, 1.0 + TALL, 0.5));
        let cc = sim.world.get_mut::<CharacterController>(player);
        cc.unwrap().strength = strength;
        [2, 28, 60].map(|steps| {
            let from = sim.at(crate_).position.x;
            (0..steps).for_each(|_| sim.walk(player, (4.0, 0.0)));
            (sim.at(crate_).position.x - from) as f32 / (steps as f32 * DT)
        })
    };
    // Something light goes along at once.
    let [first, .., last] = speeds(1.0, 400.0);
    assert!(first > 2.0 && (last - 4.0).abs() < 0.1, "{first} {last}");
    // The friction of 20 kg is 240 N, so it takes half a second to get to 4 m/s.
    let [first, middle, last] = speeds(20.0, 400.0);
    assert!(first < 0.5 && middle > 1.0 && middle < 3.0, "{middle}");
    assert!((last - 4.0).abs() < 0.2, "{last}");
    // With 600 N of friction it does not move, unless the character is stronger.
    assert!(speeds(50.0, 400.0)[2].abs() < 1e-3);
    assert!((speeds(50.0, 2000.0)[2] - 4.0).abs() < 0.2);
    assert!(speeds(1.0, 0.0)[2].abs() < 1e-3);
    // The number of parts does not matter.
    for parts in [1, 2, 4] {
        let mut sim = Sim::with_floor(16);
        let body = sim.world.spawn();
        let at = |z: f32| TransformComponent::from_position(v(-10.0, 1.5, z as f64));
        sim.world.insert(body, at(0.0));
        let mass = 100.0;
        sim.world.insert(
            body,
            RigidBody {
                mass,
                ..RigidBody::default()
            },
        );
        let half = 0.5 / parts as f32;
        for i in 0..parts {
            let z = half * (2 * i + 1) as f32 - 0.5;
            let part = sim.collider(at(z).position, Vec3::new(0.5, 0.5, half), false, None);
            sim.world.insert(part, Parent { entity: body });
        }
        let e = sim.player(v(-10.83, 1.0 + TALL, 0.0));
        (0..120).for_each(|_| sim.walk(e, (4.0, 0.0)));
        let moved = sim.at(body).position.x + 10.0;
        assert!(moved.abs() < 0.01, "{parts}: {moved}");
    }
}

#[test]
fn what_sleeps_on_a_head_falls_when_the_head_is_gone() {
    for (how, y) in [("moved", 1.3), ("smaller", 2.2), ("gone", 1.3)] {
        let mut sim = Sim::with_floor(14);
        let e = sim.player(v(0.0, 1.0 + TALL, 0.0));
        let load = sim.cube(v(0.0, 3.01, 0.0), Vec3::splat(0.3), RigidBody::default());
        sim.run(200);
        assert!(sim.rb(load).sleeping);
        let world = &mut sim.world;
        let tr = world.get_mut::<TransformComponent>(e).unwrap();
        match how {
            "moved" => tr.position.x = 6.0,
            "smaller" => {
                tr.position.y -= 0.4;
                let cc = world.get_mut::<CharacterController>(e).unwrap();
                cc.half_extents.y -= 0.4;
            }
            _ => _ = world.despawn(e),
        }
        sim.run(120);
        let at = sim.at(load).position.y;
        assert!((at - y).abs() < 0.01, "{how}: {at}");
    }
}

#[test]
fn what_falls_on_a_head_stays_there_and_goes_along_uphill() {
    for mass in [0.5f32, 5.0, 80.0] {
        let mut sim = Sim::with_floor(12);
        plank(&mut sim, 30.0);
        let rb = RigidBody {
            mass,
            ..RigidBody::default()
        };
        let player = sim.player(v(-1.0, 1.0 + TALL, 0.0));
        let crate_ = sim.cube(v(-1.0, 6.0, 0.0), Vec3::new(0.4, 0.3, 0.4), rb);
        let above = |sim: &Sim| {
            let d = sim.at(crate_).position - sim.at(player).position;
            (d.y - TALL - 0.3, d.x.hypot(d.z))
        };
        for i in 0..150 {
            sim.walk(player, (0.0, 0.0));
            assert!(above(&sim).0 > -0.05, "{mass} {i}: {:?}", above(&sim));
        }
        assert!(sim.rb(crate_).sleeping, "{mass}");
        assert!(above(&sim).1 < 1e-3, "{mass}: {:?}", above(&sim));
        // Something that heavy is held up, but too heavy to be taken along.
        if mass > 20.0 {
            continue;
        }
        // Friction needs 11 cm to bring the crate up to speed.
        for i in 0..120 {
            sim.walk(player, (1.5, 0.0));
            let (gap, aside) = above(&sim);
            assert!(
                gap.abs() < 0.01 && aside < 0.115,
                "{mass} {i}: {gap} {aside}"
            );
        }
        let at = sim.at(player).position;
        assert!(at.x > 1.5 && at.y > 2.0 + TALL, "{mass}: {at:?}");
    }
}

/// Sideways velocity in the direction of an angle around Y.
fn heading(degrees: f32, speed: f32) -> (f32, f32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    (cos * speed, sin * speed)
}

/// A static box as a collider or as a mesh. The turn goes around the origin.
fn slab(sim: &mut Sim, center: Vec3, half: Vec3, turn: Quat, as_mesh: bool) -> Entity {
    let at = turn.rotate_vec3(center).as_dvec3();
    let e = match as_mesh {
        true => mesh(sim, at, closed(half)),
        false => sim.wall(at, half),
    };
    sim.turned(e, turn)
}

#[test]
fn a_character_does_not_collide_with_what_hangs_on_it() {
    let half_extents = Vec3::new(0.32, 0.85, 0.32);
    for depth in 0..3 {
        for degrees in [0.0f32, 17.0] {
            for as_mesh in [false, true] {
                let mut sim = Sim::with_floor(9);
                let e = sim.player(v(0.0, 1.0 + TALL, 0.0));
                let mut hung = e;
                for _ in 0..depth {
                    let child = sim.world.spawn();
                    let at = TransformComponent::from_position(v(0.0, 1.0 + TALL, 0.0));
                    sim.world.insert(child, at);
                    sim.world.insert(child, Parent { entity: hung });
                    hung = child;
                }
                if as_mesh {
                    let triangles = CollisionMesh(Arc::new(closed(half_extents)));
                    sim.world.insert(hung, MeshCollider::default());
                    sim.world.insert(hung, triangles);
                } else {
                    let is_static = true;
                    let collider = BoxCollider {
                        half_extents,
                        is_static,
                    };
                    sim.world.insert(hung, collider);
                }
                sim.turned(hung, Quat::from_rotation_y(degrees.to_radians()));
                for side in [0.0f32, 90.0, 180.0, 270.0] {
                    let from = sim.at(e).position;
                    for _ in 0..60 {
                        // The game moves along what hangs on it.
                        let at = sim.at(e).position;
                        sim.world
                            .get_mut::<TransformComponent>(hung)
                            .unwrap()
                            .position = at;
                        sim.walk(e, heading(side, 5.0));
                    }
                    let way = (sim.at(e).position - from).length();
                    assert!(way > 4.99, "{depth} {degrees} {as_mesh} {side}: {way}");
                }
                // Another character is stopped by it.
                sim.walk(e, (0.0, 0.0));
                let at = sim.at(e).position;
                let other = sim.player(at + v(2.0, 0.0, 0.0));
                (0..24).for_each(|_| sim.walk(other, (-5.0, 0.0)));
                let gap = sim.at(other).position.x - at.x;
                assert!(
                    gap > 2.0 * WIDE - 0.01,
                    "{depth} {degrees} {as_mesh}: {gap}"
                );
            }
        }
    }
}

#[test]
fn ramps_beside_a_wall_that_leans_over_them_are_climbed() {
    for as_mesh in [false, true] {
        for lean in [0.1f32, 1.0, 5.0] {
            for (yaw, slope) in [
                (0.0f32, 20.0f32),
                (90.0, 10.0),
                (180.0, 30.0),
                (270.0, 20.0),
                (33.0, 15.0),
            ] {
                for into in [5.0f32, 20.0, 40.0] {
                    let mut sim = Sim::default();
                    let along = Quat::from_rotation_y(-yaw.to_radians());
                    let up = along * Quat::from_rotation_z(slope.to_radians());
                    let half = Vec3::new(30.0, 0.5, 10.0);
                    slab(&mut sim, Vec3::new(0.0, -0.5, 0.0), half, up, as_mesh);
                    let over = along * Quat::from_rotation_x(lean.to_radians());
                    let half = Vec3::new(30.0, 30.0, 0.5);
                    slab(&mut sim, Vec3::new(0.0, 0.0, -1.5), half, over, as_mesh);
                    let e = sim.player(v(0.0, 1.6, 0.0));
                    (0..60).for_each(|_| sim.walk(e, (0.0, 0.0)));
                    let way = heading(yaw - into, 4.0);
                    (0..60).for_each(|_| sim.walk(e, way));
                    let from = sim.at(e).position;
                    (0..60).for_each(|_| sim.walk(e, way));
                    let gone = (sim.at(e).position - from).as_vec3();
                    let ahead = along.rotate_vec3(Vec3::X).dot(gone);
                    let least = 0.8 * 4.0 * into.to_radians().cos();
                    assert!(
                        ahead > least,
                        "mesh {as_mesh}, wall {lean}, ramp {slope} to {yaw}, {into} into it: {ahead}"
                    );
                }
            }
        }
    }
}

/// A level floor and two walls that meet at the origin, with a character between them. The walls
/// lean over the room by `leans`.
fn corner(yaw: f32, angle: f32, leans: [f32; 2], as_mesh: bool) -> (Sim, Entity) {
    let mut sim = Sim::default();
    sim.wall(v(0.0, -0.5, 0.0), Vec3::new(20.0, 0.5, 20.0));
    for (yaw, side, lean) in [(yaw, 1.0f32, leans[0]), (yaw + angle, -1.0, leans[1])] {
        let turn = Quat::from_rotation_y(-yaw.to_radians())
            * Quat::from_rotation_x((side * lean).to_radians());
        let center = Vec3::new(3.0, 1.5, -side * 0.25);
        slab(&mut sim, center, Vec3::new(3.0, 1.9, 0.25), turn, as_mesh);
    }
    let far = 0.9 / (0.5 * angle.to_radians()).sin();
    let (x, z) = heading(yaw + 0.5 * angle, far);
    let e = sim.player(v(x as f64, TALL + 0.01, z as f64));
    (sim, e)
}

#[test]
fn a_character_leaves_every_corner_that_it_walked_into() {
    for as_mesh in [false, true] {
        for i in 0..36 {
            let yaw = i as f32 * 10.0 + 3.0;
            let angle = [30.0f32, 45.0, 60.0][i % 3];
            let leans = [[0.0f32, 0.0], [1.0, 0.0], [3.0, 5.0], [0.1, 0.1]][i % 4];
            let (mut sim, e) = corner(yaw, angle, leans, as_mesh);
            let out = yaw + 0.5 * angle;
            (0..90).for_each(|_| sim.walk(e, heading(out + 180.0, 5.0)));
            let from = sim.at(e).position;
            (0..30).for_each(|_| sim.walk(e, heading(out, 5.0)));
            let way = (sim.at(e).position - from).length();
            assert!(
                way > 2.4,
                "mesh {as_mesh}, {angle} at {yaw}, {leans:?}: {way}"
            );
        }
    }
}

#[test]
fn a_character_stands_still_in_a_corner() {
    for as_mesh in [false, true] {
        for i in 0..24 {
            let yaw = i as f32 * 15.0 + 3.0;
            let angle = [60.0f32, 75.0, 90.0, 105.0, 120.0][i % 5];
            for part in [0.3f32, 0.5, 0.7] {
                let (mut sim, e) = corner(yaw, angle, [0.0, 0.0], as_mesh);
                let way = heading(yaw + part * angle + 180.0, 6.5);
                (0..90).for_each(|_| sim.walk(e, way));
                let start = sim.at(e).position;
                for _ in 0..20 {
                    sim.walk(e, way);
                    let off = (sim.at(e).position - start).length();
                    assert!(
                        off < 1e-3,
                        "mesh {as_mesh}, {angle} at {yaw}, {part}: {off}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_row_of_loose_crates_is_passed() {
    for mass in [35.0f32, 50.0] {
        for (into, speed) in [(10.0f32, 3.0f32), (20.0, 5.0), (35.0, 4.0)] {
            for along_z in [false, true] {
                let mut sim = Sim::with_floor(9);
                let place = |x: f64, y: f64, z: f64| match along_z {
                    true => v(z, y, x),
                    false => v(x, y, z),
                };
                for i in 0..9 {
                    let rb = RigidBody {
                        mass,
                        ..RigidBody::default()
                    };
                    sim.cube(place(i as f64 * 1.01 - 4.0, 1.5, -0.5), HALF, rb);
                }
                let e = sim.player(place(-4.0, 1.0 + TALL, 0.5));
                let (ahead, aside) = heading(-into, speed);
                let way = if along_z {
                    (aside, ahead)
                } else {
                    (ahead, aside)
                };
                let steps = 60.0 * 6.0 / ahead;
                (0..steps as usize).for_each(|_| sim.walk(e, way));
                let at = sim.at(e).position;
                let gone = 4.0 + if along_z { at.z } else { at.x };
                assert!(
                    gone > 5.0,
                    "{mass} kg, {into} at {speed}, {along_z}: {gone}"
                );
            }
        }
    }
}

#[test]
fn a_body_that_is_too_heavy_is_a_ceiling() {
    for (mass, degrees, speed) in [
        (50.0f32, 20.0f32, 4.0f32),
        (500.0, 35.0, 4.0),
        (5000.0, 20.0, 6.5),
        (5000.0, 10.0, 6.5),
    ] {
        let mut sim = Sim::default();
        mesh(&mut sim, DVec3::ZERO, ramp(degrees));
        // A roof on two walls beside the ramp.
        let middle = 1.6 / degrees.to_radians().tan() as f64 - 5.0;
        for z in [-2.0, 2.0] {
            sim.wall(v(middle, 1.25, z), Vec3::new(5.0, 1.25, 0.5));
        }
        let rb = RigidBody {
            mass,
            ..RigidBody::default()
        };
        let roof = sim.cube(v(middle, 2.75, 0.0), Vec3::new(5.0, 0.25, 2.5), rb);
        let e = sim.player(v(-1.0, TALL + 0.01, 0.0));
        sim.run(30);
        let rest = sim.at(roof).position.y;
        for i in 0..300 {
            sim.walk(e, (speed, 0.0));
            let (roof, at) = (sim.at(roof).position.y, sim.at(e).position);
            let raised = roof - rest;
            assert!(raised < 1e-3, "{mass} {degrees} {i}: raised by {raised}");
            let deep = at.y + TALL - (roof - 0.25);
            assert!(deep < 1e-3, "{mass} {degrees} {i}: head in by {deep}");
        }
        // It got to where the head meets the roof.
        let feet = sim.at(e).position.y - TALL;
        assert!(feet > 0.6, "{mass} {degrees}: {feet}");
    }
}

#[test]
fn flush_walls_of_turned_boxes_do_not_stop_a_character() {
    for as_mesh in [false, true] {
        for i in 0..40 {
            // Most of them are nearly parallel to an axis.
            let off = [0.0f32, 0.04, 0.3, 1.2, 25.0][i / 4 % 5];
            let yaw = (i % 4) as f32 * 90.0 + off;
            let (into, speed) = (10.0 + 1.3 * i as f32, 2.0 + 0.7 * (i % 7) as f32);
            let mut sim = Sim::default();
            sim.wall(v(0.0, -0.5, 0.0), Vec3::new(20.0, 0.5, 20.0));
            let turn = Quat::from_rotation_y(-yaw.to_radians());
            for k in 0..8 {
                let center = Vec3::new(k as f32 - 3.5, 1.5, -0.5);
                slab(&mut sim, center, Vec3::new(0.5, 1.5, 0.5), turn, as_mesh);
            }
            let start = turn.rotate_vec3(Vec3::new(-3.0, 0.86, 0.5)).as_dvec3();
            let e = sim.player(start);
            let steps = 6.0 * 60.0 / heading(into, speed).0;
            (0..steps as usize).for_each(|_| sim.walk(e, heading(yaw - into, speed)));
            let gone = (sim.at(e).position - start).as_vec3();
            let ahead = turn.rotate_vec3(Vec3::X).dot(gone);
            assert!(
                ahead > 5.7,
                "mesh {as_mesh}, wall at {yaw}, {into}: {ahead}"
            );
        }
    }
}

#[test]
fn a_long_way_along_a_turned_wall_does_not_lead_into_it() {
    for as_mesh in [false, true] {
        for degrees in [0.0003f32, 0.003, 0.02, -0.003] {
            for quarter in 0..4 {
                let mut sim = Sim::default();
                sim.wall(v(0.0, -0.5, 0.0), Vec3::new(900.0, 0.5, 900.0));
                let side = quarter as f32 * 90.0;
                let turn = Quat::from_rotation_y(-(side + degrees).to_radians());
                let half = Vec3::new(800.0, 3.0, 0.5);
                slab(&mut sim, Vec3::new(0.0, 3.0, -0.5), half, turn, as_mesh);
                let start = turn.rotate_vec3(Vec3::new(0.0, 0.86, WIDE as f32 + 0.01));
                let e = sim.player(start.as_dvec3());
                // Exactly along the axis.
                let (x, z) = heading(side, 20.0);
                let way = (x.round(), z.round());
                let normal = turn.rotate_vec3(Vec3::Z).as_dvec3();
                let reach = (normal.x.abs() + normal.z.abs()) * WIDE;
                for i in 0..600 {
                    sim.walk(e, way);
                    let at = sim.at(e).position;
                    let deep = reach - normal.x * at.x - normal.z * at.z;
                    assert!(
                        deep < 1e-3,
                        "mesh {as_mesh}, {side} + {degrees}, {i}: {deep}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_mesh_that_moves_pushes_a_character() {
    for degrees in [0.0f32, 20.0] {
        for speed in [0.1f32, 0.25] {
            for walk in [0.0f32, -3.0] {
                let mut sim = Sim::with_floor(12);
                let wall = mesh(
                    &mut sim,
                    v(-2.0, 2.5, 0.0),
                    closed(Vec3::new(0.5, 1.5, 8.0)),
                );
                sim.turned(wall, Quat::from_rotation_y(degrees.to_radians()));
                let e = sim.player(v(-0.6, 1.0 + TALL, 0.3));
                for i in 0..240 {
                    let at = sim.world.get_mut::<TransformComponent>(wall).unwrap();
                    at.position.x += speed as f64 / 60.0;
                    let front = at.position + v(0.5 / degrees.to_radians().cos() as f64, 0.0, 0.0);
                    sim.walk(e, (walk, 0.0));
                    let at = sim.at(e).position;
                    let slope = degrees.to_radians().tan() as f64;
                    let gap = at.x - WIDE - (front.x + (at.z - WIDE - front.z) * slope);
                    assert!(gap > -0.02, "{degrees} {speed} {walk} {i}: {gap}");
                }
            }
        }
    }
}

#[test]
fn a_steep_gully_is_walked_along_at_any_angle() {
    for (steep, yaw) in [(50.0f32, 15.0f32), (55.0, 45.0), (60.0, 30.0), (70.0, 80.0)] {
        let mut sim = Sim::default();
        let turn = Quat::from_axis_angle(Vec3::Y, yaw.to_radians());
        for side in [-1.0, 1.0] {
            let rot = turn * Quat::from_axis_angle(Vec3::X, -side * steep.to_radians());
            // Both tops meet at the origin.
            let at = rot.rotate_vec3(Vec3::new(0.0, -0.5, 4.0 * side));
            let slope = sim.wall(DVec3::ZERO, Vec3::new(30.0, 0.5, 4.0));
            let tr = sim.world.get_mut::<TransformComponent>(slope).unwrap();
            (tr.position, tr.rotation) = (at.as_dvec3(), rot);
        }
        let player = sim.player(v(0.0, 3.0, 0.0));
        sim.run(120);
        let start = sim.at(player).position;
        let along = turn.rotate_vec3(Vec3::X);
        for _ in 0..120 {
            sim.walk(player, (along.x * 4.0, along.z * 4.0));
            sim.run(1);
        }
        let went = (sim.at(player).position - start).as_vec3().dot(along);
        assert!(went > 7.0, "slopes of {steep}, turned by {yaw}: {went}");
    }
}

#[test]
fn a_small_crate_is_not_worked_into_a_wall() {
    // Pressed between the floor, the wall and the character these got into the wall by 27 to 36 cm.
    for (i, step, mass) in [
        (24, 2, 1.0),
        (22, 15, 1.0),
        (4, 4, 3.0),
        (17, 13, 3.0),
        (23, 5, 6.0),
    ] {
        let (size, speed) = (0.12 + 0.0123 * i as f32, 3.0 + 0.19 * step as f32);
        let mut sim = Sim::with_floor(8);
        for (x, y, z) in (0..64).map(|i| (4 + i % 2, 1 + i / 2 % 2, i / 4 - 8)) {
            sim.voxels.set_block(IVec3::new(x, y, z), BlockId::STONE);
        }
        let rb = RigidBody {
            mass,
            ..RigidBody::default()
        };
        let small = sim.cube(v(2.0, 1.0 + size as f64, 0.5), Vec3::splat(size), rb);
        let player = sim.player(v(-0.2, 1.86, 0.5));
        for step in 0..360 {
            let aside = if step > 240 { 2.0 } else { 0.0 };
            sim.walk(player, (speed, aside));
            sim.run(1);
            let past = collider_bounds(&sim.world, small).unwrap().max.x - 4.0;
            assert!(past < 0.1, "{size} at {speed} m/s, step {step}: {past}");
        }
    }
}

#[test]
fn a_shield_of_a_character_does_not_stop_it() {
    for degrees in [0.0f32, 90.0, 180.0] {
        let mut sim = Sim::with_floor(9);
        let player = sim.player(v(0.0, 1.0 + TALL, 0.0));
        let (x, z) = heading(degrees, 0.4);
        let before = v(x as f64, 0.0, z as f64);
        let plate = closed(Vec3::new(0.05, 0.5, 0.4));
        let shield = mesh(&mut sim, v(0.0, 1.0 + TALL, 0.0) + before, plate);
        sim.turned(shield, Quat::from_rotation_y(-degrees.to_radians()));
        sim.world.insert(shield, Parent { entity: player });
        for _ in 0..60 {
            let at = sim.at(player).position + before;
            let tr = sim.world.get_mut::<TransformComponent>(shield);
            tr.unwrap().position = at;
            sim.walk(player, heading(degrees, 5.0));
        }
        let way = (sim.at(player).position - v(0.0, 1.0 + TALL, 0.0)).length();
        assert!(way > 4.9, "{degrees}: {way}");
    }
}

#[test]
fn a_mesh_does_not_push_a_character_into_a_wall() {
    let mut sim = Sim::with_floor(9);
    let press = mesh(
        &mut sim,
        v(-1.5, 2.5, 0.0),
        closed(Vec3::new(0.5, 1.5, 4.0)),
    );
    sim.wall(v(1.0, 2.5, 0.0), Vec3::new(0.5, 1.5, 4.0));
    let player = sim.player(v(0.0, 1.0 + TALL, 0.0));
    for step in 0..300 {
        let tr = sim.world.get_mut::<TransformComponent>(press).unwrap();
        tr.position.x += 0.25 / 60.0;
        sim.run(1);
        let right = sim.at(player).position.x + WIDE;
        assert!(right < 0.501, "{right} at step {step}");
    }
}
