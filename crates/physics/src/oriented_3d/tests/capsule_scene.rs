//! Mixed oriented scene tests for `step_oriented_scene_with_capsules_3d`:
//! capsules against boxes, spheres, capsules and static obstacles.
use super::*;
use crate::oriented_capsule_3d::{OrientedCapsuleBody3D, StaticOrientedCapsule3D};
use crate::sphere_3d::{SphereBody3D, StaticSphere3D};

fn rot_y(angle: f64) -> [f64; 4] {
    quat_from_axis_angle([0.0, 1.0, 0.0], angle).unwrap()
}

fn rot_z(angle: f64) -> [f64; 4] {
    quat_from_axis_angle([0.0, 0.0, 1.0], angle).unwrap()
}

fn floor_obb(friction: f64) -> StaticObb3D {
    StaticObb3D::new([0.0, -0.5, 0.0], [20.0, 0.5, 20.0], 0.0, friction).unwrap()
}

fn capsule_y(
    center: [f64; 3],
    half_segment: f64,
    radius: f64,
    mass: f64,
    restitution: f64,
    friction: f64,
) -> OrientedCapsuleBody3D {
    OrientedCapsuleBody3D::new(
        center,
        [0.0, 1.0, 0.0],
        half_segment,
        radius,
        mass,
        restitution,
        friction,
    )
    .unwrap()
}

fn capsule_z(
    center: [f64; 3],
    half_segment: f64,
    radius: f64,
    mass: f64,
    restitution: f64,
    friction: f64,
) -> OrientedCapsuleBody3D {
    // Local +Y mapped onto world +X by a quarter turn about Z.
    OrientedCapsuleBody3D::new_with_orientation(
        center,
        rot_z(std::f64::consts::FRAC_PI_2),
        half_segment,
        radius,
        mass,
        restitution,
        friction,
    )
    .unwrap()
}

#[allow(clippy::too_many_arguments)]
fn step_with_capsules(
    boxes: &mut [ObbBody3D],
    spheres: &mut [SphereBody3D],
    capsules: &mut [OrientedCapsuleBody3D],
    statics: &[StaticObb3D],
    static_spheres: &[StaticSphere3D],
    static_capsules: &[StaticOrientedCapsule3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Oriented3dError> {
    let mut bodies = OrientedBodies3D { boxes, spheres };
    let fixed = OrientedStatics3D {
        boxes: statics,
        spheres: static_spheres,
    };
    step_oriented_scene_with_capsules_3d_ccd(
        &mut bodies,
        capsules,
        &fixed,
        static_capsules,
        gravity,
        dt,
        iterations,
    )
}

#[test]
fn capsule_falls_rests_and_sleeps_upright_and_on_its_side() {
    let statics = [floor_obb(0.8)];
    let mut boxes = [];
    let mut spheres = [];
    let mut capsules = [
        capsule_y([0.0, 2.0, 0.0], 0.5, 0.3, 1.0, 0.0, 0.6),
        OrientedCapsuleBody3D::new_with_orientation(
            [3.0, 2.0, 0.0],
            quat_x(1.0),
            0.5,
            0.3,
            1.0,
            0.0,
            0.6,
        )
        .unwrap(),
    ];
    for _ in 0..420 {
        step_with_capsules(
            &mut boxes,
            &mut spheres,
            &mut capsules,
            &statics,
            &[],
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            12,
        )
        .unwrap();
    }
    let upright = capsules[0];
    let tipped = capsules[1];
    assert!(
        (upright.center[1] - 0.8).abs() < 0.06,
        "upright center={:?}",
        upright.center
    );
    assert!(upright.sleeping, "upright capsule should sleep");
    assert!(
        (tipped.center[1] - 0.3).abs() < 0.08,
        "tipped center={:?}",
        tipped.center
    );
    assert!(
        tipped.axis[1].abs() < 0.2,
        "tipped capsule should lie on its side: axis={:?}",
        tipped.axis
    );
    assert!(tipped.sleeping, "tipped capsule should sleep");
    assert!(
        (tipped.axis[0] * tipped.axis[0]
            + tipped.axis[1] * tipped.axis[1]
            + tipped.axis[2] * tipped.axis[2]
            - 1.0)
            .abs()
            < 1e-6
    );
}

#[test]
fn capsule_capsule_and_capsule_box_momentum_exchange() {
    // Head-on elastic box into capsule along X.
    let mut boxes = [ObbBody3D::new([-2.0, 0.0, 0.0], [0.5; 3], 1.0, 1.0, 0.0).unwrap()];
    boxes[0].velocity = [40.0, 0.0, 0.0];
    let mut spheres = [];
    let mut capsules = [capsule_y([2.0, 0.0, 0.0], 0.5, 0.3, 1.0, 1.0, 0.0)];
    capsules[0].velocity = [-20.0, 0.0, 0.0];
    let before = boxes[0].velocity[0] + capsules[0].velocity[0];
    let statics = [];
    step_with_capsules(
        &mut boxes,
        &mut spheres,
        &mut capsules,
        &statics,
        &[],
        &[],
        [0.0; 3],
        0.2,
        8,
    )
    .unwrap();
    let after = boxes[0].velocity[0] + capsules[0].velocity[0];
    assert!(
        (after - before).abs() < 1e-9,
        "momentum {before} -> {after}"
    );
    assert!(boxes[0].center[0] < capsules[0].center[0]);
    assert!(boxes[0].velocity[0] < capsules[0].velocity[0]);

    // Head-on elastic capsule into sphere along Z.
    let mut spheres = [SphereBody3D::new([0.0, 0.0, -2.0], 0.4, 1.0, 1.0, 0.0).unwrap()];
    spheres[0].velocity = [0.0, 0.0, 30.0];
    let mut capsules = [capsule_y([0.0, 0.0, 2.0], 0.5, 0.3, 1.0, 1.0, 0.0)];
    capsules[0].velocity = [0.0, 0.0, -15.0];
    let mut boxes = [];
    let before = spheres[0].velocity[2] + capsules[0].velocity[2];
    step_with_capsules(
        &mut boxes,
        &mut spheres,
        &mut capsules,
        &statics,
        &[],
        &[],
        [0.0; 3],
        0.2,
        8,
    )
    .unwrap();
    let after = spheres[0].velocity[2] + capsules[0].velocity[2];
    assert!(
        (after - before).abs() < 1e-9,
        "momentum {before} -> {after}"
    );
    assert!(spheres[0].center[2] < capsules[0].center[2]);
    assert!(spheres[0].velocity[2] < capsules[0].velocity[2]);

    // Head-on elastic capsule-capsule along Y.
    let mut capsules = [
        capsule_y([0.0, -2.0, 0.0], 0.3, 0.3, 1.0, 1.0, 0.0),
        capsule_y([0.0, 2.0, 0.0], 0.3, 0.3, 1.0, 1.0, 0.0),
    ];
    capsules[0].velocity = [0.0, 25.0, 0.0];
    capsules[1].velocity = [0.0, -10.0, 0.0];
    let before = capsules[0].velocity[1] + capsules[1].velocity[1];
    step_with_capsules(
        &mut boxes,
        &mut spheres,
        &mut capsules,
        &statics,
        &[],
        &[],
        [0.0; 3],
        0.2,
        8,
    )
    .unwrap();
    let after = capsules[0].velocity[1] + capsules[1].velocity[1];
    assert!(
        (after - before).abs() < 1e-9,
        "momentum {before} -> {after}"
    );
    assert!(capsules[0].center[1] < capsules[1].center[1]);
    assert!(capsules[0].velocity[1] < capsules[1].velocity[1]);
}

#[test]
fn horizontal_capsule_supports_a_box_on_the_floor_and_all_sleep() {
    let statics = [floor_obb(0.8)];
    let mut boxes = [ObbBody3D::new([0.0, 1.25, 0.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap()];
    let mut spheres = [SphereBody3D::new([3.0, 1.2, 0.0], 0.4, 1.0, 0.0, 0.6).unwrap()];
    let mut capsules = [capsule_z([0.0, 0.35, 0.0], 0.7, 0.3, 1.2, 0.0, 0.7)];
    for _ in 0..480 {
        step_with_capsules(
            &mut boxes,
            &mut spheres,
            &mut capsules,
            &statics,
            &[],
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            12,
        )
        .unwrap();
    }
    // Lying capsule rests at y = radius (0.3), so its top is at 0.6; the box
    // rests on that top with its half extent 0.5, centre around y = 1.1.
    assert!(
        (capsules[0].center[1] - 0.3).abs() < 0.08,
        "capsule={:?}",
        capsules[0].center
    );
    assert!(
        capsules[0].axis[1].abs() < 0.2,
        "capsule axis={:?}",
        capsules[0].axis
    );
    assert!(
        (boxes[0].center[1] - 1.1).abs() < 0.12,
        "box={:?}",
        boxes[0].center
    );
    assert!(
        boxes[0].center[1] > capsules[0].center[1] + 0.3,
        "box should rest on the capsule"
    );
    assert!(
        (spheres[0].center[1] - 0.4).abs() < 0.06,
        "sphere={:?}",
        spheres[0].center
    );
    assert!(capsules[0].sleeping, "capsule sleep");
    assert!(boxes[0].sleeping, "box sleep");
    assert!(spheres[0].sleeping, "sphere sleep");
}

#[test]
fn fast_capsule_and_spinning_capsule_do_not_tunnel() {
    // Fast capsule against a thin rotated OBB wall.
    let wall = [
        StaticObb3D::new_oriented([0.0, 0.0, 0.0], [0.2, 8.0, 8.0], rot_y(0.3), 0.0, 0.0).unwrap(),
    ];
    let mut boxes = [];
    let mut spheres = [];
    let mut capsules = [capsule_y([-2.5, 0.0, 0.0], 0.5, 0.3, 1.0, 0.0, 0.0)];
    capsules[0].velocity = [300.0, 0.0, 0.0];
    capsules[0].angular_velocity = [0.0, 160.0, 0.0];
    step_with_capsules(
        &mut boxes,
        &mut spheres,
        &mut capsules,
        &wall,
        &[],
        &[],
        [0.0; 3],
        1.0 / 60.0,
        8,
    )
    .unwrap();
    assert!(
        capsules[0].center[0] < 0.0,
        "capsule tunneled through wall: {:?}",
        capsules[0].center
    );

    // Fast box against a static tilted capsule.
    let static_capsule =
        [
            StaticOrientedCapsule3D::new([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 2.0, 0.5, 0.0, 0.0)
                .unwrap(),
        ];
    let mut boxes = [ObbBody3D::new([-3.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.0).unwrap()];
    boxes[0].velocity = [300.0, 0.0, 0.0];
    let mut capsules = [];
    step_with_capsules(
        &mut boxes,
        &mut spheres,
        &mut capsules,
        &[],
        &[],
        &static_capsule,
        [0.0; 3],
        1.0 / 60.0,
        8,
    )
    .unwrap();
    assert!(
        boxes[0].center[0] < -0.5,
        "box tunneled through static capsule: {:?}",
        boxes[0].center
    );

    // Fast capsule against a static sphere.
    let static_spheres = [StaticSphere3D::new([0.0, 0.0, 0.0], 0.5, 0.0, 0.0).unwrap()];
    let mut capsules = [capsule_y([-3.0, 0.0, 0.0], 0.5, 0.3, 1.0, 0.0, 0.0)];
    capsules[0].velocity = [300.0, 0.0, 0.0];
    let mut boxes = [];
    step_with_capsules(
        &mut boxes,
        &mut spheres,
        &mut capsules,
        &[],
        &static_spheres,
        &[],
        [0.0; 3],
        1.0 / 60.0,
        8,
    )
    .unwrap();
    assert!(
        capsules[0].center[0] < -0.5,
        "capsule tunneled through static sphere: {:?}",
        capsules[0].center
    );
}

#[test]
fn capsule_scene_is_deterministic_and_validates_inputs() {
    let run = || {
        let statics = [floor_obb(0.8)];
        let mut boxes = [ObbBody3D::new([1.5, 1.4, 0.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap()];
        let mut spheres = [SphereBody3D::new([-1.5, 1.8, 0.0], 0.4, 1.0, 0.0, 0.6).unwrap()];
        let mut capsules = [OrientedCapsuleBody3D::new_with_orientation(
            [0.0, 1.6, 0.0],
            quat_z(0.8),
            0.5,
            0.3,
            1.0,
            0.0,
            0.6,
        )
        .unwrap()];
        for _ in 0..120 {
            step_with_capsules(
                &mut boxes,
                &mut spheres,
                &mut capsules,
                &statics,
                &[],
                &[],
                [0.0, -9.81, 0.0],
                1.0 / 60.0,
                10,
            )
            .unwrap();
        }
        (boxes[0], spheres[0], capsules[0])
    };
    assert_eq!(run(), run());

    let mut boxes = [ObbBody3D::new([0.0, 2.0, 0.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap()];
    let mut spheres = [];
    let mut bad = capsule_y([0.0, 2.0, 0.0], 0.5, 0.3, 1.0, 0.0, 0.6);
    bad.velocity = [f64::INFINITY, 0.0, 0.0];
    let before = (boxes[0], bad);
    let mut capsules = [bad];
    let mut bodies = OrientedBodies3D {
        boxes: &mut boxes,
        spheres: &mut spheres,
    };
    let fixed = OrientedStatics3D {
        boxes: &[],
        spheres: &[],
    };
    assert_eq!(
        step_oriented_scene_with_capsules_3d_ccd(
            &mut bodies,
            &mut capsules,
            &fixed,
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            8,
        ),
        Err(Oriented3dError::InvalidBody)
    );
    assert_eq!(capsules[0], before.1);
    assert_eq!(boxes[0], before.0);
}

#[test]
fn direct_axis_mutation_is_authoritative_and_resyncs_orientation() {
    // The capsule core treats `axis` as authoritative; a mutated axis with a
    // stale orientation is honoured and the orientation resynchronised.
    let statics = [floor_obb(0.8)];
    let mut boxes = [];
    let mut spheres = [];
    let mut capsule = capsule_y([0.0, 2.0, 0.0], 0.5, 0.3, 1.0, 0.0, 0.6);
    capsule.axis = [1.0, 0.0, 0.0];
    assert_eq!(capsule.orientation, [0.0, 0.0, 0.0, 1.0]);
    assert!(capsule.valid());
    let mut capsules = [capsule];
    step_with_capsules(
        &mut boxes,
        &mut spheres,
        &mut capsules,
        &[],
        &[],
        &[],
        [0.0; 3],
        1.0 / 60.0,
        4,
    )
    .unwrap();
    let after = capsules[0];
    assert!(
        (after.axis[0] - 1.0).abs() < 1e-9
            && after.axis[1].abs() < 1e-9
            && after.axis[2].abs() < 1e-9,
        "axis={:?}",
        after.axis
    );
    let mapped = quat_rotate(after.orientation, [0.0, 1.0, 0.0]);
    assert!(
        (mapped[0] - 1.0).abs() < 1e-6 && mapped[1].abs() < 1e-6,
        "orientation maps local +Y to {mapped:?}"
    );
    // Under gravity the mutated capsule lies along X: rest height is the
    // radius (0.3), not the upright half_segment + radius (0.8).
    for _ in 0..240 {
        step_with_capsules(
            &mut boxes,
            &mut spheres,
            &mut capsules,
            &statics,
            &[],
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            12,
        )
        .unwrap();
    }
    assert!(
        (capsules[0].center[1] - 0.3).abs() < 0.08,
        "center={:?}",
        capsules[0].center
    );
    assert!(capsules[0].sleeping);
    assert!(capsules[0].axis[1].abs() < 1e-6);
    let mapped = quat_rotate(capsules[0].orientation, [0.0, 1.0, 0.0]);
    assert!((mapped[0] - 1.0).abs() < 1e-6, "mapped={mapped:?}");

    // Mutating only `orientation` while `axis` stays +Y is overridden by the
    // authoritative axis: the capsule remains upright.
    let mut capsule = capsule_y([0.0, 2.0, 0.0], 0.5, 0.3, 1.0, 0.0, 0.6);
    capsule.orientation = quat_x(1.0);
    assert!(capsule.valid());
    let mut capsules = [capsule];
    for _ in 0..240 {
        step_with_capsules(
            &mut boxes,
            &mut spheres,
            &mut capsules,
            &statics,
            &[],
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            12,
        )
        .unwrap();
    }
    let upright = capsules[0];
    assert!(
        (upright.axis[1] - 1.0).abs() < 1e-9
            && upright.axis[0].abs() < 1e-9
            && upright.axis[2].abs() < 1e-9,
        "axis={:?}",
        upright.axis
    );
    let mapped = quat_rotate(upright.orientation, [0.0, 1.0, 0.0]);
    assert!((mapped[1] - 1.0).abs() < 1e-6, "mapped={mapped:?}");
    assert!(
        (upright.center[1] - 0.8).abs() < 0.06,
        "center={:?}",
        upright.center
    );
    assert!(upright.sleeping);
}
