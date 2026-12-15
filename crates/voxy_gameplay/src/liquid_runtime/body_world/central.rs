//! An interior line of action for a translating body on a flat wall.
use physics::contact::{ContactBody, NormalContact};

/// The first scalar impulse may then balance a central load without introducing
/// roundoff torque at alternate corners. Retain every extremal contact. They
/// still enforce the velocity and acceleration inequalities if the load changes.
pub(super) fn add_central_contact(body: &ContactBody, contacts: &mut Vec<NormalContact>) {
    let Some(spin) = body.spin else {
        return;
    };
    if spin.angular_momentum == [0.; 3] {
        add_interior(body, contacts, false);
    }
}

/// The reaction solver has already admitted every corner with its own
/// position allowance. A convex combination gives the same normal-force
/// wrench as a distribution on those corners, including on a tilted patch.
/// No velocity or orientation is rounded to rest.
pub(super) fn add_central_support(body: &ContactBody, contacts: &mut Vec<NormalContact>) {
    let Some(spin) = body.spin else { return };
    if spin.angular_momentum == [0.; 3] {
        return add_interior(body, contacts, false);
    }
    // Keep the original clipped vertices for rotating patches. Only
    // reorder a near-translation if the corner speeds are indistinguishable
    // at the contact solver's arithmetic scale. The extra point still
    // undergoes all of the ordinary acceleration and ownership checks.
    let linear = glam::DVec3::from_array(body.motion.velocity);
    let guard = 4096. * f64::EPSILON * (1. + linear.length());
    if contacts.len() == 4
        && contacts.iter().all(|c| {
            body.point_velocity(c.point)
                .is_ok_and(|v| (glam::DVec3::from_array(v) - linear).length() <= guard)
        })
    {
        add_interior(body, contacts, true);
    }
}

fn add_interior(body: &ContactBody, contacts: &mut Vec<NormalContact>, interpolate: bool) {
    if contacts.len() != 4 || !body.motion.position.iter().all(|x| x.is_finite()) {
        return;
    }
    let NormalContact { point, normal } = contacts[0];
    let Some(axis) = normal.iter().position(|v| v.abs() == 1.) else {
        return;
    };
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    if normal[u] != 0. || normal[v] != 0. {
        return;
    }
    let mut center = body.motion.position;
    center[axis] = point[axis];
    // All four open quadrants about the projected COM must contain a point
    // of this single convex patch. This proves strict interior membership
    // without computing barycentric weights or accepting an epsilon outside.
    let mut mask = 0_u8;
    let mut corners = [[0.; 3]; 4];
    for contact in contacts.iter() {
        let p = contact.point;
        if contact.normal != normal
            || (!interpolate && p[axis] != center[axis])
            || p[u] == center[u]
            || p[v] == center[v]
            || !p.iter().all(|x| x.is_finite())
        {
            return;
        }
        let quadrant = u8::from(p[u] > center[u]) + 2 * u8::from(p[v] > center[v]);
        corners[usize::from(quadrant)] = p;
        mask |= 1 << quadrant;
    }
    if mask == 15 {
        if interpolate {
            // Intersect both rows with u=COM.u, then the segment
            // joining those intersections with v=COM.v.
            let cut = |a: [f64; 3], b: [f64; 3], k: usize| -> Option<[f64; 3]> {
                let t = (center[k] - a[k]) / (b[k] - a[k]);
                if !(0. ..=1.).contains(&t) {
                    return None;
                }
                let point = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
                point.iter().all(|c| c.is_finite()).then_some(point)
            };
            let Some(p) = cut(corners[0], corners[1], u)
                .zip(cut(corners[2], corners[3], u))
                .and_then(|(lower, upper)| cut(lower, upper, v))
            else {
                return;
            };
            center[axis] = p[axis];
        }
        contacts.insert(
            0,
            NormalContact {
                point: center,
                normal,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (ContactBody, Vec<NormalContact>) {
        let body = ContactBody {
            motion: physics::gravity::Body {
                mass: 4.,
                position: [-2. + f64::EPSILON, 0.25, 1.25],
                velocity: [0.2, 0., 0.],
            },
            spin: Some(physics::rotation::Spin {
                orientation: [0., 0., 0., 1.],
                angular_momentum: [0.; 3],
                inertia: [1. / 6.; 3],
            }),
        };
        let patch = [
            [-2.25, 0., 1.],
            [-1.75, 0., 1.],
            [-1.75, 0., 1.5],
            [-2.25, 0., 1.5],
        ]
        .map(|point| NormalContact {
            point,
            normal: [0., 1., 0.],
        })
        .to_vec();
        (body, patch)
    }

    #[test]
    fn pressure_candidate_preserves_rotation_and_live_corner_order() {
        let (mut body, patch) = setup();
        body.spin.as_mut().unwrap().angular_momentum[1] = 1.;
        let mut actual = patch.clone();
        add_central_support(&body, &mut actual);
        assert_eq!(actual, patch);
        body.spin.as_mut().unwrap().angular_momentum[1] = 1e-16;
        actual[0].point[1] = 4e-15;
        let before = actual.clone();
        add_central_support(&body, &mut actual);
        assert_eq!(&actual[1..], &before);
        assert!((actual[0].point[1] - 1e-15).abs() < 1e-29);
        assert_eq!(actual[0].point[0], body.motion.position[0]);
        assert_eq!(actual[0].point[2], body.motion.position[2]);
    }

    #[test]
    fn central_load_retains_all_face_constraints_in_input_order() {
        let (body, mut patch) = setup();
        let original = patch.clone();
        add_central_contact(&body, &mut patch);
        assert_eq!(patch[0].point, [body.motion.position[0], 0., 1.25]);
        assert_eq!(&patch[1..], &original);
        let mut incoming = body;
        incoming.motion.velocity[1] = -1.7;
        let report = physics::contact::resolve_normal_manifold(
            &mut incoming,
            None,
            &patch,
            physics::contact::ManifoldConfig {
                max_sweeps: 8,
                velocity_tolerance: 1e-12,
            },
        )
        .unwrap();
        assert_eq!(incoming, body);
        assert_eq!(report.impulses[0], [0., 6.8, 0.]);
        assert!(report.impulses[1..].iter().all(|v| *v == [0.; 3]));
    }

    #[test]
    fn offset_nonplanar_and_spinning_patches_keep_the_original_solver_input() {
        let (body, patch) = setup();
        for case in 0..6 {
            let mut b = body;
            let mut p = patch.clone();
            match case {
                0 => b.motion.position[0] = -1.75,
                1 => b.motion.position[2] = 1.6,
                2 => p[0].point[1] = f64::EPSILON,
                3 => p[0].normal[2] = f64::EPSILON,
                4 => b.spin.as_mut().unwrap().angular_momentum[0] = 1e-30,
                _ => {
                    p.remove(1);
                }
            }
            let before = p.clone();
            add_central_contact(&b, &mut p);
            assert_eq!(p, before);
        }
    }
}
