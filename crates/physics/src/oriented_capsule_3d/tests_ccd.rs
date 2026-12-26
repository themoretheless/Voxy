//! Conservative continuous collision tests: fast and spinning capsules must
//! not tunnel through thin boxes, static capsules or spheres, and fast dynamic
//! capsules must not cross each other.
use super::*;
use crate::rigid_3d::StaticBox3D;
use crate::sphere_3d::StaticSphere3D;

fn body(
    center: [f64; 3],
    axis: [f64; 3],
    half_segment: f64,
    radius: f64,
    restitution: f64,
    friction: f64,
) -> OrientedCapsuleBody3D {
    OrientedCapsuleBody3D::new(
        center,
        axis,
        half_segment,
        radius,
        1.0,
        restitution,
        friction,
    )
    .unwrap()
}

fn step_ccd(
    bodies: &mut [OrientedCapsuleBody3D],
    boxes: &[StaticBox3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedCapsule3dError> {
    step_oriented_capsules_3d_ccd(bodies, boxes, &[], &[], &[], gravity, dt, iterations)
}

fn step_discrete(
    bodies: &mut [OrientedCapsuleBody3D],
    boxes: &[StaticBox3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedCapsule3dError> {
    step_oriented_capsules_3d(bodies, boxes, &[], &[], &[], gravity, dt, iterations)
}

#[test]
fn ccd_fast_capsule_does_not_tunnel_through_a_thin_floor_while_discrete_does() {
    let thin = StaticBox3D::new([0.0, 0.0, 0.0], [5.0, 0.02, 5.0], 0.0, 0.6).unwrap();
    let mut bodies = [body([0.0, 10.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.3, 0.0, 0.6)];
    bodies[0].velocity = [0.0, -6000.0, 0.0];
    step_ccd(&mut bodies, &[thin], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
    // Resting centre height is radius + top = 0.32; the capsule must stay above
    // the thin plate rather than appearing below it.
    assert!(
        bodies[0].center[1] >= 0.27 && bodies[0].center[1] < 2.0,
        "ccd tunnelled: {:?}",
        bodies[0].center
    );
    assert!(bodies[0].velocity[1] > -1.0, "v={:?}", bodies[0].velocity);

    let mut discrete = [body([0.0, 10.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.3, 0.0, 0.6)];
    discrete[0].velocity = [0.0, -6000.0, 0.0];
    step_discrete(&mut discrete, &[thin], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
    assert!(
        discrete[0].center[1] < 0.0,
        "discrete should tunnel for this test setup: {:?}",
        discrete[0].center
    );
}

#[test]
fn ccd_fast_capsule_does_not_tunnel_through_an_oriented_thin_wall() {
    // A thin wall rotated about Z; the capsule travels along the wall normal.
    let rotation = quaternion_from_axis_angle([0.0, 0.0, 1.0], 0.2).unwrap();
    let normal = rotate_by_orientation(rotation, [1.0, 0.0, 0.0]).unwrap();
    let wall = StaticOrientedBox3D::new([0.0; 3], [0.05, 3.0, 3.0], rotation, 0.0, 0.0).unwrap();
    let start = scale3(normal, -3.0);
    let mut bodies = [body(start, [0.0, 1.0, 0.0], 0.6, 0.3, 0.0, 0.0)];
    bodies[0].velocity = scale3(normal, 600.0);
    for _ in 0..2 {
        step_oriented_capsules_3d_ccd(&mut bodies, &[], &[wall], &[], &[], [0.0; 3], 1.0 / 60.0, 8)
            .unwrap();
    }
    let signed = dot3(bodies[0].center, normal);
    assert!(
        signed < 0.15,
        "capsule crossed the oriented wall: signed={signed} center={:?}",
        bodies[0].center
    );
    assert!(
        bodies[0].velocity[0] * normal[0] + bodies[0].velocity[1] * normal[1] < 1.0,
        "capsule kept moving through the wall: {:?}",
        bodies[0].velocity
    );

    // A diagonal fast path through an axis-aligned thin wall also stops.
    let wall_axis = StaticBox3D::new([2.0, 0.0, 0.0], [0.05, 2.0, 2.0], 0.0, 0.0).unwrap();
    let mut diagonal = [body([-2.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.6, 0.25, 0.0, 0.0)];
    diagonal[0].velocity = [600.0, 20.0, 0.0];
    for _ in 0..2 {
        step_ccd(&mut diagonal, &[wall_axis], [0.0; 3], 1.0 / 60.0, 8).unwrap();
        assert!(
            diagonal[0].center[0] < 2.0,
            "diagonal capsule tunnelled: {:?}",
            diagonal[0].center
        );
    }
    assert!(
        diagonal[0].velocity[0] <= 1.0,
        "v={:?}",
        diagonal[0].velocity
    );
}

#[test]
fn ccd_fast_capsule_does_not_tunnel_through_a_static_capsule() {
    // Static capsule runs along Z through the origin; the moving capsule's
    // core end must stop at distance r1 + r2 from it.
    let static_capsule =
        StaticOrientedCapsule3D::new([0.0; 3], [0.0, 0.0, 1.0], 0.5, 0.25, 0.0, 0.6).unwrap();
    let mut bodies = [body([0.0, 8.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.25, 0.0, 0.6)];
    bodies[0].velocity = [0.0, -3000.0, 0.0];
    step_oriented_capsules_3d_ccd(
        &mut bodies,
        &[],
        &[],
        &[static_capsule],
        &[],
        [0.0; 3],
        1.0 / 60.0,
        8,
    )
    .unwrap();
    assert!(
        bodies[0].center[1] > 0.3 && bodies[0].center[1] < 2.0,
        "tunnelled through static capsule: {:?}",
        bodies[0].center
    );
    assert!(bodies[0].velocity[1] > -1.0, "v={:?}", bodies[0].velocity);

    let mut discrete = [body([0.0, 8.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.25, 0.0, 0.6)];
    discrete[0].velocity = [0.0, -3000.0, 0.0];
    step_oriented_capsules_3d(
        &mut discrete,
        &[],
        &[],
        &[static_capsule],
        &[],
        [0.0; 3],
        1.0 / 60.0,
        8,
    )
    .unwrap();
    assert!(
        discrete[0].center[1] < 0.0,
        "discrete should tunnel: {:?}",
        discrete[0].center
    );
}

#[test]
fn ccd_fast_capsule_does_not_tunnel_through_a_static_sphere() {
    let sphere = StaticSphere3D::new([0.0; 3], 0.8, 0.0, 0.6).unwrap();
    let mut bodies = [body([0.0, 8.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.3, 0.0, 0.6)];
    bodies[0].velocity = [0.0, -3000.0, 0.0];
    step_oriented_capsules_3d_ccd(
        &mut bodies,
        &[],
        &[],
        &[],
        &[sphere],
        [0.0; 3],
        1.0 / 60.0,
        8,
    )
    .unwrap();
    assert!(
        bodies[0].center[1] > 0.8 && bodies[0].center[1] < 2.0,
        "tunnelled through sphere: {:?}",
        bodies[0].center
    );
    assert!(bodies[0].velocity[1] > -1.0, "v={:?}", bodies[0].velocity);

    let mut discrete = [body([0.0, 8.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.3, 0.0, 0.6)];
    discrete[0].velocity = [0.0, -3000.0, 0.0];
    step_oriented_capsules_3d(
        &mut discrete,
        &[],
        &[],
        &[],
        &[sphere],
        [0.0; 3],
        1.0 / 60.0,
        8,
    )
    .unwrap();
    assert!(
        discrete[0].center[1] < 0.0,
        "discrete should tunnel: {:?}",
        discrete[0].center
    );
}

#[test]
fn ccd_spinning_capsule_does_not_tunnel_through_a_thin_wall_or_platform() {
    // Spinning capsule flying at a thin wall.
    let wall = StaticBox3D::new([2.0, 0.0, 0.0], [0.05, 2.0, 2.0], 0.0, 0.0).unwrap();
    let mut spinner = [body([-2.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.6, 0.25, 0.0, 0.0)];
    spinner[0].velocity = [400.0, 0.0, 0.0];
    spinner[0].angular_velocity = [0.0, 0.0, 20.0];
    for _ in 0..2 {
        step_ccd(&mut spinner, &[wall], [0.0; 3], 1.0 / 60.0, 12).unwrap();
        assert!(
            spinner[0].center[0] < 2.0,
            "spinning wall tunnel: {:?}",
            spinner[0].center
        );
    }
    assert!(spinner[0].velocity[0] <= 1.0, "v={:?}", spinner[0].velocity);
    // The impact couples the spin to the normal impulse: the initial 20 rad/s
    // spin about Z is changed even though the contact is frictionless.
    assert!(
        (norm3(spinner[0].angular_velocity) - 20.0).abs() > 1e-6,
        "spin did not change: {:?}",
        spinner[0].angular_velocity
    );

    // Spinning capsule dropping onto a very thin platform.
    let thin = StaticBox3D::new([0.0; 3], [5.0, 0.015625, 5.0], 0.0, 0.0).unwrap();
    let mut dropping = [body([0.0, 1.0, 0.0], [0.86, 0.5, 0.0], 0.6, 0.25, 0.0, 0.0)];
    dropping[0].velocity = [2.0, -300.0, 0.0];
    dropping[0].angular_velocity = [0.0, 0.0, 30.0];
    step_ccd(&mut dropping, &[thin], [0.0; 3], 1.0 / 60.0, 12).unwrap();
    assert!(
        dropping[0].center[1] > 0.02,
        "spinning platform tunnel: {:?}",
        dropping[0].center
    );
    assert!(
        dropping[0].velocity[1] > -300.0,
        "v={:?}",
        dropping[0].velocity
    );
}

#[test]
fn ccd_fast_dynamic_capsules_do_not_cross_in_a_corridor() {
    let top = StaticBox3D::new([0.0, 1.0, 0.0], [10.0, 0.2, 2.0], 0.0, 0.0).unwrap();
    let bottom = StaticBox3D::new([0.0, -1.0, 0.0], [10.0, 0.2, 2.0], 0.0, 0.0).unwrap();
    let mut rng = 0x5eed_u64;
    let mut next = || {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((rng >> 11) as f64) / ((1_u64 << 53) as f64)
    };
    for _ in 0..12 {
        let axis_a = normalize3([next() - 0.5, next() - 0.5, 1.0]).unwrap();
        let axis_b = normalize3([next() - 0.5, next() - 0.5, 1.0]).unwrap();
        let speed = 50.0 + 400.0 * next();
        let mut bodies = [
            OrientedCapsuleBody3D::new([-1.5, 0.0, 0.0], axis_a, 0.5, 0.25, 1.0, 0.5, 0.1).unwrap(),
            OrientedCapsuleBody3D::new([1.5, 0.0, 0.0], axis_b, 0.5, 0.25, 1.0, 0.5, 0.1).unwrap(),
        ];
        bodies[0].velocity = [speed, (next() - 0.5) * 5.0, (next() - 0.5) * 2.0];
        bodies[1].velocity = [-speed, (next() - 0.5) * 5.0, (next() - 0.5) * 2.0];
        for _ in 0..2 {
            step_ccd(&mut bodies, &[top, bottom], [0.0; 3], 1.0 / 60.0, 12).unwrap();
            assert!(
                bodies[0].center[0] < bodies[1].center[0],
                "fast capsules crossed: {:?} {:?}",
                bodies[0].center,
                bodies[1].center
            );
        }
    }
}

#[test]
fn ccd_and_discrete_slow_drops_settle_at_the_same_height() {
    let floor = StaticBox3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.6).unwrap();
    let mut ccd_body = [body([0.0, 2.0, 0.0], [1.0, 0.0, 0.0], 0.6, 0.3, 0.0, 0.6)];
    let mut discrete_body = [body([0.0, 2.0, 0.0], [1.0, 0.0, 0.0], 0.6, 0.3, 0.0, 0.6)];
    for _ in 0..200 {
        step_ccd(&mut ccd_body, &[floor], [0.0, -9.81, 0.0], 1.0 / 60.0, 10).unwrap();
        step_discrete(
            &mut discrete_body,
            &[floor],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            10,
        )
        .unwrap();
    }
    assert!(ccd_body[0].sleeping);
    assert!(discrete_body[0].sleeping);
    assert!(
        (ccd_body[0].center[1] - 0.3).abs() < 0.03,
        "ccd center={:?}",
        ccd_body[0].center
    );
    assert!(
        (discrete_body[0].center[1] - 0.3).abs() < 0.03,
        "discrete center={:?}",
        discrete_body[0].center
    );
    assert!(
        (ccd_body[0].center[1] - discrete_body[0].center[1]).abs() < 0.02,
        "ccd={:?} discrete={:?}",
        ccd_body[0].center,
        discrete_body[0].center
    );
}
