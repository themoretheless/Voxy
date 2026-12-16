//! Oriented 2D rigid boxes: angular dynamics, SAT contact manifolds and swept CCD.
//!
//! A planar body is a rectangle centred at `center` with half extents
//! `half_extents` and a Z rotation `angle` (radians, counter-clockwise). Every
//! dynamic body carries one angular degree of freedom: angular velocity
//! `angular_velocity`, inertia `m * (w^2 + h^2) / 12` for the full rectangle
//! width `w = 2*hx` and height `h = 2*hy`, and the matching inverse inertia.
//!
//! Contacts are generated with the separating axis theorem (four candidate
//! axes: both boxes' local X and Y axes) and clipped into a manifold of up to
//! two points. The normal points from the first box toward the second box, so
//! a positive normal impulse moves the first box along `-normal` and the second
//! along `+normal`. Two-point manifolds are solved with a 2x2 block normal
//! solve and per-point Coulomb friction; single-point manifolds use the scalar
//! equivalent. Contacts slower than [`RESTITUTION_VELOCITY_THRESHOLD`] are
//! inelastic so resting bodies can sleep without micro-bouncing. Contact
//! restitution uses the more elastic material; a fixed surface prescribes
//! tangential friction (two dynamic bodies use the larger friction), matching
//! the legacy AABB material rule.
//!
//! Continuous mode advances bodies to their earliest impact and resolves the
//! contact there before integrating the rest of the tick. Sweeps are exact for
//! pure translation (swept SAT, both orientations fixed). When either body has
//! angular velocity the contact time uses an interval-valid per-axis closing
//! bound: `r(theta) = hx*|cos(theta - phi)| + hy*|sin(theta - phi)|` is
//! monotonic inside each quadrant, so the maximum projection growth over the
//! remaining time is attained at an endpoint or a quadrant crossing. The bound
//! may stop before the true contact; the loop then recomputes and advances
//! again, so a rotating box can never tunnel. The contact time is therefore
//! conservative rather than closed-form for spinning boxes. A contact skin of
//! 1% of the thinner participant's smaller half extent and in-contact substeps
//! keep grazing/rolling contacts out of asymptotic conservative-advancement
//! loops and stop a rotating contact from sweeping through the other body
//! during the remainder of the tick; the skin bounds resting gaps and is a
//! documented approximation.
//!
//! Zero-angle bodies take the same axis-aligned solver paths and all existing
//! AABB tests are preserved, but general trajectories are not bit-identical to
//! the former linear adapter: restitution uses the more elastic participant
//! (a body's restitution now applies against a fixed floor), friction keeps
//! the fixed-surface rule, and multi-body contacts use the SAT manifold solver.
//!
//! Geometry (SAT manifolds, ray/sweep helpers and query distances) lives in the
//! private `geometry` module and the stepping loop lives in `solver`; both are
//! re-exported here.

mod geometry;
mod solver;

pub use geometry::*;
pub use solver::*;

/// Maximum contact constraints collected in one solver pass.
pub const MAX_CONTACTS_2D: usize = 65_536;
/// Maximum impact/advance iterations in one continuous tick.
pub const MAX_IMPACTS_2D: usize = 1024;
/// Linear or rim speed below which a supported body is allowed to sleep.
pub const SLEEP_LINEAR_VELOCITY_2D: f64 = 0.05;
/// Relative tolerance factor shared with the 3D solver and the 2D query band.
pub const CONTACT_TOLERANCE_FACTOR: f64 = 64.0 * f64::EPSILON;
/// Impacts slower than this do not bounce, keeping resting contacts stable.
pub const RESTITUTION_VELOCITY_THRESHOLD: f64 = 0.5;
/// Contact skin relative to the thinner participant's smaller half extent.
///
/// Pairs inside this band are solved as contacts instead of being swept: this
/// keeps grazing/rolling contacts out of asymptotic conservative-advancement
/// loops and bounds resting gaps by the skin. It is a documented approximation;
/// the exact AABB pins (impact at gap zero) are unaffected.
pub const CONTACT_SKIN_FACTOR: f64 = 1e-2;

fn dot2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn finite2(value: [f64; 2]) -> bool {
    value[0].is_finite() && value[1].is_finite()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rigid_2d::{
        Body2D, MAX_BODIES_2D, Rigid2dError, StaticBox2D, step_bodies_2d, step_bodies_2d_ccd,
    };

    fn floor(restitution: f64, friction: f64) -> StaticBox2D {
        StaticBox2D::new([0.0, -0.5], [20.0, 0.5], restitution, friction).unwrap()
    }

    #[test]
    fn inertia_and_angle_helpers_match_closed_forms() {
        // Full rectangle 2x1: I = m*(w^2+h^2)/12 = 2*(4+1)/12 = 5/6.
        let body = Body2D::new([0.0; 2], [1.0, 0.5], 2.0, 0.0, 0.5).unwrap();
        assert!((body.inertia() - 5.0 / 6.0).abs() < 1e-15);
        assert!((body.inverse_inertia() - 6.0 / 5.0).abs() < 1e-15);
        assert!((body.rotation()[0] - 1.0).abs() < 1e-15);
        assert!(body.rotation()[1].abs() < 1e-15);
        assert!((body.sleep_radius() - 1.0).abs() < 1e-15);
        assert!((box_inertia_2d(2.0, [1.0, 0.5]) - 5.0 / 6.0).abs() < 1e-15);
        assert!((box_inverse_inertia_2d(2.0, [1.0, 0.5]) - 6.0 / 5.0).abs() < 1e-15);
        assert_eq!(wrap_angle(0.0), 0.0);
        assert!((wrap_angle(std::f64::consts::TAU) - 0.0).abs() < 1e-15);
        assert!((wrap_angle(std::f64::consts::PI) - std::f64::consts::PI).abs() < 1e-15);
        assert!((wrap_angle(-std::f64::consts::PI) - std::f64::consts::PI).abs() < 1e-15);
        assert!(
            (wrap_angle(3.0 * std::f64::consts::FRAC_PI_2) + std::f64::consts::FRAC_PI_2).abs()
                < 1e-15
        );
        assert!((angle_difference(0.2, -0.2) - 0.4).abs() < 1e-15);
        assert!(
            (angle_difference(std::f64::consts::PI - 0.1, -std::f64::consts::PI + 0.1) - 0.2).abs()
                < 1e-15
        );
        assert!((sleep_speed_2d([3.0, 4.0], 10.0, 0.5) - 5.0).abs() < 1e-15);
        assert!((sleep_speed_2d([0.0, 0.0], 10.0, 0.5) - 5.0).abs() < 1e-15);
    }

    #[test]
    fn sat_face_contact_has_two_points_and_consistent_normal() {
        let a = Obb2::new([0.0, 0.0], [0.5, 0.5], 0.0);
        let b = Obb2::new([0.75, 0.0], [0.5, 0.5], 0.0);
        assert!((sat_gap_2d(a, b) + 0.25).abs() < 1e-15);
        let manifold = sat_manifold(a, b).expect("overlapping boxes");
        assert_eq!(manifold.count, 2);
        assert_eq!(manifold.normal, [1.0, 0.0]);
        // Sorted along tangent [0, 1]: lower point first.
        for (point, expected_y) in manifold.points.iter().zip([-0.5, 0.5]) {
            assert!((point.penetration - 0.25).abs() < 1e-15);
            assert!((point.position[1] - expected_y).abs() < 1e-15);
            assert!((point.position[0] - 0.375).abs() < 1e-15);
        }
        // Reversing the argument order flips the normal and keeps the manifold.
        let reversed = sat_manifold(b, a).expect("reversed overlap");
        assert_eq!(reversed.normal, [-1.0, 0.0]);
        assert_eq!(reversed.count, 2);
    }

    #[test]
    fn sat_rotated_face_contact_is_equivariant() {
        let angle = 0.3;
        let (_, uy) = rotation_axes(angle);
        let a = Obb2::new([0.0, 0.0], [0.5, 0.5], angle);
        let b = Obb2::new([uy[0] * 0.9, uy[1] * 0.9], [0.5, 0.5], angle);
        let manifold = sat_manifold(a, b).expect("rotated overlap");
        assert_eq!(manifold.count, 2);
        assert!((manifold.normal[0] - uy[0]).abs() < 1e-12);
        assert!((manifold.normal[1] - uy[1]).abs() < 1e-12);
        for point in manifold.points.iter().take(manifold.count) {
            assert!((point.penetration - 0.1).abs() < 1e-12);
        }
    }

    #[test]
    fn sat_corner_contact_is_a_single_point() {
        // A square tilted 45 degrees touches the horizontal floor with one corner.
        let body = Obb2::new(
            [0.0, 0.5 * std::f64::consts::SQRT_2],
            [0.5, 0.5],
            std::f64::consts::FRAC_PI_4,
        );
        let ground = Obb2::new([0.0, -0.5], [5.0, 0.5], 0.0);
        let gap = sat_gap_2d(body, ground);
        assert!(gap.abs() < 1e-12, "gap={gap}");
        let manifold = sat_manifold(body, ground).expect("corner touch");
        assert_eq!(manifold.count, 1);
        assert_eq!(manifold.normal, [0.0, -1.0]);
        let point = manifold.points[0];
        assert!((point.penetration).abs() < 1e-12);
        assert!(point.position[0].abs() < 1e-9);
        assert!(point.position[1].abs() < 1e-9);
    }

    #[test]
    fn sat_separation_tolerance_and_tie_break_are_deterministic() {
        let a = Obb2::new([0.0, 0.0], [0.5, 0.5], 0.0);
        let far = Obb2::new([2.0, 0.0], [0.5, 0.5], 0.0);
        assert!((sat_gap_2d(a, far) - 1.0).abs() < 1e-15);
        assert!(sat_manifold(a, far).is_none());
        assert!(sat_manifold_with_tolerance(a, far, 0.5).is_none());
        let band = sat_manifold_with_tolerance(a, far, 1.05).expect("inside tolerance band");
        assert_eq!(band.count, 2);
        assert!(band.points[0].penetration < 0.0);
        assert!((band.points[0].penetration + 1.0).abs() < 1e-12);

        // Coincident identical boxes: the first candidate axis (A's local X)
        // wins the exact overlap tie, for any common rotation.
        for angle in [0.0, 0.4, -1.1] {
            let box_a = Obb2::new([1.0, -2.0], [0.5, 0.5], angle);
            let box_b = box_a;
            let (ux, _) = rotation_axes(angle);
            let first = sat_manifold(box_a, box_b).expect("coincident");
            let second = sat_manifold(box_a, box_b).expect("coincident repeat");
            assert_eq!(first, second);
            assert!((first.normal[0] - ux[0]).abs() < 1e-12);
            assert!((first.normal[1] - ux[1]).abs() < 1e-12);
        }
    }

    #[test]
    fn ray_obb_hits_rotated_face_and_misses_above() {
        let angle: f64 = 0.3;
        // The ray through the centre enters the left face, which is tilted:
        // local x = -0.5 is reached at world distance 7 - 0.5 / cos(angle).
        let hit = ray_obb_2d([-5.0, 0.0], [1.0, 0.0], [2.0, 0.0], [0.5, 0.5], angle)
            .expect("ray through the centre");
        let expected_distance = 7.0 - 0.5 / angle.cos();
        assert!(
            (hit.0 - expected_distance).abs() < 1e-12,
            "distance={}",
            hit.0
        );
        assert!((hit.1[0] + angle.cos()).abs() < 1e-12);
        assert!((hit.1[1] + angle.sin()).abs() < 1e-12);
        let miss = ray_obb_2d([-5.0, 0.8], [1.0, 0.0], [2.0, 0.0], [0.5, 0.5], angle);
        assert!(miss.is_none());
        // Ray that starts inside reports the exit distance.
        let inside = ray_obb_2d([2.0, 0.0], [1.0, 0.0], [2.0, 0.0], [0.5, 0.5], angle)
            .expect("ray from inside");
        assert!((inside.0 - 0.5 / angle.cos()).abs() < 1e-12);
    }

    #[test]
    fn swept_sat_entry_is_exact_for_translation_and_corners() {
        let a = Obb2::new([0.0, 0.0], [0.5, 0.5], 0.0);
        let b = Obb2::new([2.0, 0.0], [0.5, 0.5], 0.0);
        let (time, normal) = swept_sat_entry(a, [10.0, 0.0], b, [0.0, 0.0], 1.0).expect("hit");
        assert!((time - 0.1).abs() < 1e-15);
        assert_eq!(normal, [1.0, 0.0]);
        // Moving away never hits.
        assert!(swept_sat_entry(a, [-10.0, 0.0], b, [0.0, 0.0], 1.0).is_none());
        // Already overlapping is the discrete path.
        assert!(swept_sat_entry(a, [10.0, 0.0], a, [0.0, 0.0], 1.0).is_none());
        // Corner contact: diagonal motion closes both axes at t = 0.625; the
        // deterministic tie keeps the first axis (A's local X).
        let corner = Obb2::new([4.0, 4.0], [1.0, 1.0], 0.0);
        let (time, normal) =
            swept_sat_entry(a, [4.0, 4.0], corner, [0.0, 0.0], 1.0).expect("corner");
        assert!((time - 0.625).abs() < 1e-15, "time={time}");
        assert_eq!(normal, [1.0, 0.0]);
        // A rotated box keeps the same sweep geometry in its own frame.
        let angle = 0.6;
        let rotated_a = Obb2::new([0.0, 0.0], [0.5, 0.5], angle);
        let (_, ux) = rotation_axes(angle);
        let rotated_b = Obb2::new([ux[0] * 2.0, ux[1] * 2.0], [0.5, 0.5], angle);
        let (time, normal) = swept_sat_entry(
            rotated_a,
            [ux[0] * 10.0, ux[1] * 10.0],
            rotated_b,
            [0.0, 0.0],
            1.0,
        )
        .expect("rotated hit");
        assert!((time - 0.1).abs() < 1e-12);
        assert!((normal[0] - ux[0]).abs() < 1e-12);
        assert!((normal[1] - ux[1]).abs() < 1e-12);
    }

    #[test]
    fn off_center_impulse_and_torque_drive_angular_state() {
        // I = 2*(4+1)/12 = 5/6 for half extents [1, 0.5], mass 2.
        let mut body = Body2D::new([0.0, 0.0], [1.0, 0.5], 2.0, 0.0, 0.5).unwrap();
        body.apply_impulse_at_point([1.0, 0.0], [0.0, 0.5]).unwrap();
        // r x J = (0, 0.5) x (1, 0) = -0.5; delta omega = -0.5 / (5/6) = -0.6.
        assert!((body.velocity[0] - 0.5).abs() < 1e-15);
        assert!(body.velocity[1].abs() < 1e-15);
        assert!((body.angular_velocity + 0.6).abs() < 1e-15);

        let mut body = Body2D::new([0.0, 0.0], [1.0, 0.5], 2.0, 0.0, 0.5).unwrap();
        body.sleeping = true;
        body.apply_angular_impulse(5.0 / 6.0).unwrap();
        assert!(!body.sleeping);
        assert!((body.angular_velocity - 1.0).abs() < 1e-15);
        body.apply_torque(2.0, 0.5).unwrap();
        // torque*dt / I = 1.0 / (5/6) = 1.2.
        assert!((body.angular_velocity - 2.2).abs() < 1e-15);
        body.set_angular_velocity(-3.0).unwrap();
        assert!((body.angular_velocity + 3.0).abs() < 1e-15);
        body.set_angle(std::f64::consts::TAU + 0.25).unwrap();
        assert!((body.angle - 0.25).abs() < 1e-12);
        body.apply_impulse([0.0, 2.0]).unwrap();
        assert!((body.velocity[1] - 1.0).abs() < 1e-15);

        for result in [
            body.apply_impulse([f64::NAN, 0.0]),
            body.apply_impulse_at_point([0.0, 1.0], [f64::INFINITY, 0.0]),
            body.apply_angular_impulse(f64::NAN),
            body.apply_torque(f64::NAN, 0.1),
            body.apply_torque(1.0, 0.0),
            body.apply_torque(1.0, -0.1),
            body.set_angular_velocity(f64::INFINITY),
            body.set_angle(f64::NAN),
        ] {
            assert!(result.is_err());
        }
        assert!((body.angular_velocity + 3.0).abs() < 1e-15);
    }

    #[test]
    fn angular_velocity_advances_orientation_in_free_flight() {
        let mut bodies =
            [Body2D::new_oriented([1.0, 2.0], [0.5, 0.25], 0.0, 1.0, 0.0, 0.0).unwrap()];
        bodies[0].angular_velocity = 2.0;
        for _ in 0..2 {
            step_bodies_2d_ccd(&mut bodies, &[], [0.0, 0.0], 0.25, 8).unwrap();
        }
        assert!((bodies[0].angle - 1.0).abs() < 1e-12);
        assert_eq!(bodies[0].center, [1.0, 2.0]);
        bodies[0].wake();
        bodies[0].velocity = [0.0, 0.0];
        bodies[0].angular_velocity = 0.0;
        step_bodies_2d(&mut bodies, &[], [0.0, 0.0], 0.25, 8).unwrap();
        assert!((bodies[0].angle - 1.0).abs() < 1e-12);
    }

    #[test]
    fn restitution_bounces_a_resting_body() {
        let ground = floor(0.0, 0.0);
        let mut body = [Body2D::new([0.0, 3.0], [0.5, 0.5], 1.0, 0.8, 0.0).unwrap()];
        let mut saw_bounce = false;
        let mut peak = 0.0_f64;
        let mut min_y = f64::INFINITY;
        for _ in 0..240 {
            step_bodies_2d_ccd(&mut body, &[ground], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
            min_y = min_y.min(body[0].center[1]);
            if body[0].velocity[1] > 1.0 {
                saw_bounce = true;
            }
            if saw_bounce {
                peak = peak.max(body[0].center[1]);
            }
        }
        assert!(min_y > 0.49 && min_y < 0.65, "min_y={min_y}");
        assert!(saw_bounce, "body did not rebound");
        // Impact at about 7 m/s with restitution 0.8 peaks near 1.6 above contact.
        assert!(peak > 1.3 && peak < 2.5, "peak={peak}");

        // A perfectly inelastic body stays near the floor and sleeps.
        let mut dead = [Body2D::new([0.0, 3.0], [0.5, 0.5], 1.0, 0.0, 0.0).unwrap()];
        for _ in 0..240 {
            step_bodies_2d_ccd(&mut dead, &[ground], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        }
        assert!(dead[0].sleeping);
        assert!((dead[0].center[1] - 0.5).abs() < 0.01);
    }

    #[test]
    fn friction_slows_sliding_box_and_frictionless_floor_preserves_speed() {
        let rough = floor(0.0, 0.8);
        let mut sliding = [Body2D::new([0.0, 0.5], [0.5, 0.5], 1.0, 0.0, 0.7).unwrap()];
        sliding[0].velocity[0] = 5.0;
        for _ in 0..30 {
            step_bodies_2d_ccd(&mut sliding, &[rough], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        }
        assert!(
            sliding[0].velocity[0] > 0.0 && sliding[0].velocity[0] < 5.0,
            "v={:?}",
            sliding[0].velocity
        );
        assert!(sliding[0].center[0] > 0.0);

        let smooth = floor(0.0, 0.0);
        let mut gliding = [Body2D::new([0.0, 0.5], [0.5, 0.5], 1.0, 0.0, 0.0).unwrap()];
        gliding[0].velocity[0] = 5.0;
        for _ in 0..30 {
            step_bodies_2d_ccd(&mut gliding, &[smooth], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        }
        assert!(
            (gliding[0].velocity[0] - 5.0).abs() < 1e-12,
            "v={:?}",
            gliding[0].velocity
        );
        assert!((gliding[0].center[0] - 2.5).abs() < 1e-9);
        assert!(gliding[0].angular_velocity.abs() < 1e-12);
    }

    #[test]
    fn off_center_landing_on_a_platform_edge_induces_rotation() {
        let platform = StaticBox2D::new([0.0, 0.0], [0.5, 0.25], 0.0, 0.6).unwrap();
        let mut body = [Body2D::new([0.6, 2.0], [0.5, 0.5], 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..40 {
            step_bodies_2d_ccd(&mut body, &[platform], [0.0, -9.81], 1.0 / 60.0, 10).unwrap();
        }
        assert!(
            body[0].angular_velocity < -0.5,
            "omega={}",
            body[0].angular_velocity
        );
        assert!(body[0].angle < -0.05, "angle={}", body[0].angle);
        assert!(body[0].center[0] > 0.55);
    }

    #[test]
    fn tilted_box_settles_flat_and_sleeps() {
        let ground = floor(0.0, 0.6);
        let mut body = [Body2D::new_oriented([0.0, 3.0], [0.5, 0.5], 0.5, 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..300 {
            step_bodies_2d_ccd(&mut body, &[ground], [0.0, -9.81], 1.0 / 60.0, 12).unwrap();
        }
        assert!(body[0].sleeping);
        assert!(body[0].angle.abs() < 0.01, "angle={}", body[0].angle);
        assert!(
            (body[0].center[1] - 0.5).abs() < 0.01,
            "center={:?}",
            body[0].center
        );
        assert!(body[0].velocity[0].abs() < 1e-9 && body[0].velocity[1].abs() < 1e-9);
        assert!(body[0].angular_velocity.abs() < 1e-9);
    }

    #[test]
    fn stacked_oriented_boxes_sleep_while_separated() {
        let ground = floor(0.0, 0.6);
        let mut bodies = [
            Body2D::new_oriented([0.0, 0.5], [0.5, 0.5], 0.02, 1.0, 0.0, 0.6).unwrap(),
            Body2D::new_oriented([0.02, 1.5], [0.5, 0.5], -0.03, 1.0, 0.0, 0.6).unwrap(),
            Body2D::new_oriented([-0.02, 2.5], [0.5, 0.5], 0.04, 1.0, 0.0, 0.6).unwrap(),
        ];
        for _ in 0..400 {
            step_bodies_2d_ccd(&mut bodies, &[ground], [0.0, -9.81], 1.0 / 60.0, 12).unwrap();
        }
        for (index, body) in bodies.iter().enumerate() {
            assert!(body.sleeping, "body {index} is not sleeping");
            assert!(body.angle.abs() < 0.05, "body {index} angle={}", body.angle);
            assert!(
                (body.center[1] - (0.5 + index as f64)).abs() < 0.05,
                "body {index} center={:?}",
                body.center
            );
        }
        assert!(bodies[1].center[1] > bodies[0].center[1] + 0.9);
        assert!(bodies[2].center[1] > bodies[1].center[1] + 0.9);
    }

    #[test]
    fn rotation_invariance_of_an_oblique_head_on_collision() {
        let simulate = |phi: f64| -> ([Body2D; 2], ([f64; 2], [f64; 2])) {
            let (ux, _) = rotation_axes(phi);
            let mut a = Body2D::new_oriented(
                [-2.0 * ux[0], -2.0 * ux[1]],
                [0.5, 0.3],
                phi + 0.2,
                1.2,
                0.5,
                0.2,
            )
            .unwrap();
            let mut b = Body2D::new_oriented(
                [2.0 * ux[0], 2.0 * ux[1]],
                [0.5, 0.3],
                phi - 0.15,
                0.8,
                0.5,
                0.2,
            )
            .unwrap();
            a.velocity = [40.0 * ux[0], 40.0 * ux[1]];
            b.velocity = [-40.0 * ux[0], -40.0 * ux[1]];
            let mut bodies = [a, b];
            for _ in 0..5 {
                step_bodies_2d_ccd(&mut bodies, &[], [0.0, 0.0], 1.0 / 60.0, 12).unwrap();
            }
            (bodies, rotation_axes(phi))
        };
        let (baseline, _) = simulate(0.0);
        let phi = 0.7;
        let (rotated, (ux, uy)) = simulate(phi);
        for index in 0..2 {
            let expected_center = [
                baseline[index].center[0] * ux[0] + baseline[index].center[1] * uy[0],
                baseline[index].center[0] * ux[1] + baseline[index].center[1] * uy[1],
            ];
            let expected_velocity = [
                baseline[index].velocity[0] * ux[0] + baseline[index].velocity[1] * uy[0],
                baseline[index].velocity[0] * ux[1] + baseline[index].velocity[1] * uy[1],
            ];
            for axis in 0..2 {
                assert!(
                    (rotated[index].center[axis] - expected_center[axis]).abs() < 1e-9,
                    "body {index} center axis {axis}: {:?} vs {expected_center:?}",
                    rotated[index].center
                );
                assert!(
                    (rotated[index].velocity[axis] - expected_velocity[axis]).abs() < 1e-9,
                    "body {index} velocity axis {axis}: {:?} vs {expected_velocity:?}",
                    rotated[index].velocity
                );
            }
            assert!(
                angle_difference(rotated[index].angle, baseline[index].angle + phi) < 1e-9,
                "body {index} angle: {} vs {}",
                rotated[index].angle,
                baseline[index].angle + phi
            );
            assert!(
                (rotated[index].angular_velocity - baseline[index].angular_velocity).abs() < 1e-9,
                "body {index} omega: {} vs {}",
                rotated[index].angular_velocity,
                baseline[index].angular_velocity
            );
        }
        // The oblique contact must actually have exchanged momentum.
        assert!(baseline[0].velocity[0].abs() < 40.0);
        assert!(
            baseline
                .iter()
                .any(|body| body.angular_velocity.abs() > 1e-3)
        );
    }

    #[test]
    fn ccd_rotated_box_does_not_tunnel_through_a_thin_wall() {
        let wall = StaticBox2D::new([2.0, 0.0], [0.05, 2.0], 0.0, 0.0).unwrap();
        let mut body = [Body2D::new_oriented([-2.0, 0.0], [0.8, 0.2], 0.6, 1.0, 0.2, 0.0).unwrap()];
        body[0].velocity = [400.0, 0.0];
        for _ in 0..3 {
            step_bodies_2d_ccd(&mut body, &[wall], [0.0, 0.0], 1.0 / 60.0, 12).unwrap();
            assert!(body[0].center[0] < 2.0, "tunnelled: {:?}", body[0].center);
        }
        // The corner impact transfers momentum into rotation and rebounds.
        assert!(body[0].velocity[0] < 0.0, "v={:?}", body[0].velocity);
        assert!(
            body[0].angular_velocity.abs() > 1.0,
            "omega={}",
            body[0].angular_velocity
        );
    }

    #[test]
    fn ccd_spinning_box_does_not_tunnel_through_a_thin_wall_or_platform() {
        let wall = StaticBox2D::new([2.0, 0.0], [0.05, 2.0], 0.0, 0.0).unwrap();
        let mut spinner =
            [Body2D::new_oriented([-2.0, 0.0], [0.8, 0.2], 0.0, 1.0, 0.0, 0.0).unwrap()];
        spinner[0].velocity = [300.0, 0.0];
        spinner[0].angular_velocity = 20.0;
        step_bodies_2d_ccd(&mut spinner, &[wall], [0.0, 0.0], 1.0 / 60.0, 12).unwrap();
        assert!(
            spinner[0].center[0] < 2.0,
            "spinning wall tunnel: {:?}",
            spinner[0].center
        );

        let thin = StaticBox2D::new([0.0, 0.0], [5.0, 0.015625], 0.0, 0.0).unwrap();
        let mut spinner =
            [Body2D::new_oriented([0.0, 1.0], [0.8, 0.2], 0.3, 1.0, 0.0, 0.0).unwrap()];
        spinner[0].velocity = [2.0, -300.0];
        spinner[0].angular_velocity = 30.0;
        step_bodies_2d_ccd(&mut spinner, &[thin], [0.0, 0.0], 1.0 / 60.0, 12).unwrap();
        assert!(
            spinner[0].center[1] > 0.05,
            "spinning platform tunnel: {:?}",
            spinner[0].center
        );
        assert!(spinner[0].velocity[1] > -300.0);
    }

    #[test]
    fn ccd_fast_dynamic_boxes_do_not_cross_in_a_corridor() {
        let top = StaticBox2D::new([0.0, 1.0], [10.0, 0.2], 0.0, 0.0).unwrap();
        let bottom = StaticBox2D::new([0.0, -1.0], [10.0, 0.2], 0.0, 0.0).unwrap();
        let mut rng = 0x5eed_u64;
        let mut next = || {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((rng >> 11) as f64) / ((1_u64 << 53) as f64)
        };
        for _ in 0..12 {
            let angle_a = next() - 0.5;
            let angle_b = next() - 0.5;
            let speed = 50.0 + 400.0 * next();
            let mut bodies = [
                Body2D::new_oriented([-1.5, 0.0], [0.5, 0.2], angle_a, 1.0, 0.5, 0.1).unwrap(),
                Body2D::new_oriented([1.5, 0.0], [0.5, 0.2], angle_b, 1.0, 0.5, 0.1).unwrap(),
            ];
            bodies[0].velocity = [speed, (next() - 0.5) * 5.0];
            bodies[1].velocity = [-speed, (next() - 0.5) * 5.0];
            for _ in 0..2 {
                step_bodies_2d_ccd(&mut bodies, &[top, bottom], [0.0, 0.0], 1.0 / 60.0, 12)
                    .unwrap();
            }
            assert!(
                bodies[0].center[0] < bodies[1].center[0],
                "fast boxes crossed: {:?} {:?}",
                bodies[0].center,
                bodies[1].center
            );
        }
    }

    #[test]
    fn oriented_sleep_wakes_on_velocity_or_missing_support() {
        let ground = floor(0.0, 0.6);
        let mut body = [Body2D::new_oriented([0.0, 2.0], [0.5, 0.5], 0.4, 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..300 {
            step_bodies_2d_ccd(&mut body, &[ground], [0.0, -9.81], 1.0 / 60.0, 12).unwrap();
        }
        assert!(body[0].sleeping);
        let resting_y = body[0].center[1];
        let resting_angle = body[0].angle;
        for _ in 0..30 {
            step_bodies_2d_ccd(&mut body, &[ground], [0.0, -9.81], 1.0 / 60.0, 12).unwrap();
        }
        assert!((body[0].center[1] - resting_y).abs() < 1e-12);
        assert!((body[0].angle - resting_angle).abs() < 1e-12);

        body[0].set_angular_velocity(2.0).unwrap();
        assert!(!body[0].sleeping);
        step_bodies_2d_ccd(&mut body, &[ground], [0.0, -9.81], 1.0 / 60.0, 12).unwrap();
        assert!((body[0].angle - resting_angle).abs() > 0.005);

        // Put the body to sleep again, then remove the floor: it wakes and falls.
        for _ in 0..300 {
            step_bodies_2d_ccd(&mut body, &[ground], [0.0, -9.81], 1.0 / 60.0, 12).unwrap();
        }
        assert!(body[0].sleeping);
        step_bodies_2d_ccd(&mut body, &[], [0.0, -9.81], 1.0 / 60.0, 12).unwrap();
        assert!(!body[0].sleeping);
        let before = body[0].center[1];
        step_bodies_2d_ccd(&mut body, &[], [0.0, -9.81], 1.0 / 60.0, 12).unwrap();
        assert!(body[0].center[1] < before);
    }

    #[test]
    fn discrete_mode_resolves_rotated_overlap() {
        let ground = floor(0.0, 0.6);
        let mut body = [Body2D::new_oriented([0.0, 2.0], [0.5, 0.5], 0.4, 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..200 {
            step_bodies_2d(&mut body, &[ground], [0.0, -9.81], 1.0 / 60.0, 12).unwrap();
        }
        assert!(
            (body[0].center[1] - 0.5).abs() < 0.03,
            "center={:?}",
            body[0].center
        );
        assert!(body[0].angle.abs() < 0.03, "angle={}", body[0].angle);
        assert!(body[0].sleeping);
    }

    #[test]
    fn capacity_and_validation_errors_leave_inputs_unchanged() {
        let mut bodies = [Body2D::new([0.0, 1.0], [0.5, 0.5], 1.0, 0.0, 0.5).unwrap()];
        let before = bodies;
        assert_eq!(
            step_bodies_2d(&mut bodies, &[], [0.0, -9.81], 0.0, 8),
            Err(Rigid2dError::InvalidConfig)
        );
        assert_eq!(
            step_bodies_2d(&mut bodies, &[], [0.0, -9.81], 1.0 / 60.0, 0),
            Err(Rigid2dError::InvalidConfig)
        );
        assert_eq!(
            step_bodies_2d(&mut bodies, &[], [0.0, -9.81], 1.0 / 60.0, 65),
            Err(Rigid2dError::InvalidConfig)
        );
        assert_eq!(
            step_bodies_2d(&mut bodies, &[], [f64::NAN, 0.0], 1.0 / 60.0, 8),
            Err(Rigid2dError::InvalidConfig)
        );
        assert_eq!(bodies, before);

        let mut invalid = [Body2D::new([0.0, 1.0], [0.5, 0.5], 1.0, 0.0, 0.5).unwrap()];
        invalid[0].angle = f64::NAN;
        assert_eq!(
            step_bodies_2d(&mut invalid, &[], [0.0, -9.81], 1.0 / 60.0, 8),
            Err(Rigid2dError::InvalidBody)
        );
        let mut invalid = [Body2D::new([0.0, 1.0], [0.5, 0.5], 1.0, 0.0, 0.5).unwrap()];
        invalid[0].angular_velocity = f64::INFINITY;
        assert_eq!(
            step_bodies_2d(&mut invalid, &[], [0.0, -9.81], 1.0 / 60.0, 8),
            Err(Rigid2dError::InvalidBody)
        );
        let mut bad_static = StaticBox2D::new([0.0, 0.0], [1.0, 1.0], 0.0, 0.5).unwrap();
        bad_static.angle = f64::NAN;
        let mut ok = [Body2D::new([0.0, 2.0], [0.5, 0.5], 1.0, 0.0, 0.5).unwrap()];
        assert_eq!(
            step_bodies_2d(&mut ok, &[bad_static], [0.0, -9.81], 1.0 / 60.0, 8),
            Err(Rigid2dError::InvalidBody)
        );
        // Overflowing motion is rejected without publishing partial state.
        let mut huge = [Body2D::new([1e308, 0.0], [0.5, 0.5], 1.0, 0.0, 0.5).unwrap()];
        huge[0].velocity = [1e308, 0.0];
        let before = huge;
        assert_eq!(
            step_bodies_2d_ccd(&mut huge, &[], [0.0, 0.0], 1.0, 8),
            Err(Rigid2dError::InvalidBody)
        );
        assert_eq!(huge, before);

        // Capacity: too many bodies or statics for the bounded solver.
        let mut too_many: Vec<Body2D> = (0..=MAX_BODIES_2D)
            .map(|_| Body2D::new([0.0, 0.0], [0.5, 0.5], 1.0, 0.0, 0.5).unwrap())
            .collect();
        assert_eq!(
            step_bodies_2d(&mut too_many, &[], [0.0, 0.0], 1.0 / 60.0, 8),
            Err(Rigid2dError::Capacity)
        );
        let too_many_statics: Vec<StaticBox2D> = (0..=MAX_BODIES_2D)
            .map(|_| StaticBox2D::new([0.0, 0.0], [1.0, 1.0], 0.0, 0.5).unwrap())
            .collect();
        let mut one = [Body2D::new([0.0, 3.0], [0.5, 0.5], 1.0, 0.0, 0.5).unwrap()];
        assert_eq!(
            step_bodies_2d(&mut one, &too_many_statics, [0.0, 0.0], 1.0 / 60.0, 8),
            Err(Rigid2dError::Capacity)
        );
    }

    #[test]
    fn stepped_scene_is_bitwise_deterministic() {
        let ground = floor(0.0, 0.7);
        let wall = StaticBox2D::new([3.0, 1.0], [0.25, 1.0], 0.0, 0.2).unwrap();
        let run = || -> Vec<Body2D> {
            let mut bodies = vec![
                Body2D::new_oriented([0.0, 2.0], [0.5, 0.3], 0.25, 1.0, 0.0, 0.6).unwrap(),
                Body2D::new_oriented([0.4, 3.2], [0.4, 0.4], -0.4, 2.0, 0.4, 0.5).unwrap(),
                Body2D::new_oriented([2.0, 2.0], [0.6, 0.2], 0.1, 1.0, 0.2, 0.4).unwrap(),
            ];
            bodies[0].velocity = [1.0, 0.0];
            bodies[1].angular_velocity = 1.5;
            bodies[2].velocity = [-2.0, 0.0];
            for _ in 0..90 {
                step_bodies_2d_ccd(&mut bodies, &[ground, wall], [0.0, -9.81], 1.0 / 60.0, 10)
                    .unwrap();
            }
            bodies
        };
        assert_eq!(run(), run());
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn public_query_helpers_cover_oriented_geometry() {
        let target = Obb2::new([2.0, 0.0], [0.5, 0.25], 0.4);
        let point = [0.0, 0.0];
        let closest = closest_point_on_obb(point, target);
        assert!(finite2(closest));
        assert!(
            (point_obb_distance_2d(point, target)
                - (point[0] - closest[0]).hypot(point[1] - closest[1]))
            .abs()
                < 1e-12
        );
        let inside = closest_point_on_obb([2.0, 0.0], target);
        assert!((inside[0] - 2.0).abs() < 1e-15 && inside[1].abs() < 1e-15);
        assert!(point_obb_distance_2d([2.0, 0.0], target).abs() < 1e-15);

        // AABB at the same place and angle is exactly the old AABB distance.
        let aabb = Obb2::new([2.0, 0.0], [0.5, 0.25], 0.4);
        let query_center = [0.0, 0.0];
        let query_half = [0.5, 0.5];
        let distance = aabb_obb_distance_2d(
            query_center,
            query_half,
            target.center,
            target.half_extents,
            target.angle,
        );
        assert!(distance > 0.0 && distance.is_finite());
        let overlapping = aabb_obb_distance_2d(
            [2.0, 0.0],
            [0.2, 0.2],
            target.center,
            target.half_extents,
            target.angle,
        );
        assert_eq!(overlapping, 0.0);
        let zero_angle = aabb_obb_distance_2d([0.0, 0.0], [0.5, 0.5], [2.0, 0.0], [0.5, 0.5], 0.0);
        assert!((zero_angle - 1.0).abs() < 1e-15);
        let _ = aabb;

        // Sweeping an AABB at a rotated target: face hit and miss.
        let (fraction, normal, point) = sweep_box_against_obb(
            [-5.0, 0.0],
            [0.25, 0.25],
            [10.0, 0.0],
            [0.0, 0.0],
            [0.5, 0.5],
            0.0,
            1e-9,
        )
        .expect("face sweep");
        assert!((fraction - 0.425).abs() < 1e-12, "fraction={fraction}");
        assert!((normal[0] + 1.0).abs() < 1e-12 && normal[1].abs() < 1e-12);
        assert!((point[0] + 0.5).abs() < 1e-12);
        assert!(
            sweep_box_against_obb(
                [-5.0, 2.0],
                [0.25, 0.25],
                [10.0, 0.0],
                [0.0, 0.0],
                [0.5, 0.5],
                0.0,
                1e-9
            )
            .is_none()
        );
        let rotated = sweep_box_against_obb(
            [-5.0, 0.0],
            [0.25, 0.25],
            [10.0, 0.0],
            [0.0, 0.0],
            [0.5, 0.5],
            0.4,
            1e-9,
        )
        .expect("rotated sweep");
        assert!(rotated.0 > 0.4 && rotated.0 < 0.5, "fraction={}", rotated.0);

        // Sweeping a circle at a rotated target: face hit and miss.
        let (fraction, normal, _) = sweep_circle_against_obb(
            [-5.0, 0.0],
            0.5,
            [10.0, 0.0],
            [0.0, 0.0],
            [0.5, 0.5],
            0.0,
            1e-9,
        )
        .expect("circle sweep");
        assert!((fraction - 0.4).abs() < 1e-12, "fraction={fraction}");
        assert!((normal[0] + 1.0).abs() < 1e-12);
        assert!(
            sweep_circle_against_obb(
                [-5.0, 3.0],
                0.5,
                [10.0, 0.0],
                [0.0, 0.0],
                [0.5, 0.5],
                0.0,
                1e-9
            )
            .is_none()
        );
        let rotated_circle = sweep_circle_against_obb(
            [-5.0, 0.0],
            0.5,
            [10.0, 0.0],
            [0.0, 0.0],
            [0.5, 0.5],
            0.4,
            1e-9,
        )
        .expect("rotated circle sweep");
        assert!(rotated_circle.0 > 0.35 && rotated_circle.0 < 0.5);
    }
}
