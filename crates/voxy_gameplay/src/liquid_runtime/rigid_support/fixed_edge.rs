//! A clipped corner can change which of two parallel sides bounds a
//! sliding face patch. On the forward branch the fixed side stays active.
//! This selects a candidate only. Every slab and the normal gap still need
//! their complete time interval certificates in admit_pair_motion.
use super::*;
use physics::liquid::{RigidSupportPoint, RigidSupportPointMotion};

pub(in crate::liquid_runtime) const STATIONARY: RigidSupportPointMotion = RigidSupportPointMotion {
    velocity: [0.; 3],
    acceleration: [0.; 3],
    jerk: [0.; 3],
};

const ROUNDOFF: f64 = 4096. * f64::EPSILON;

pub(in crate::liquid_runtime) struct StationaryCorner {
    pub(super) released: Option<usize>,
}

/// A support query can reach a seam while the solids still have a
/// strictly positive gap. A transverse encounter must go through the
/// ordinary time-of-impact query. No claim about future clearance is made.
pub(super) fn crosses_seam(
    body: ContactBody,
    shape: AffineBox,
    wall: AffineBox,
    contacts: &[(crate::convex::AffineContact, AxisFeature)],
) -> bool {
    let transverse = contacts.iter().any(|(c, _)| {
        body.point_velocity(c.point.to_array()).is_ok_and(|v| {
            let v = DVec3::from_array(v);
            v.dot(c.normal).abs() > ROUNDOFF * (1. + v.length())
        })
    });
    transverse
        && contacts.iter().any(|(c, _)| {
            crate::angular_sweep::gap_lower(shape.center, shape.edges, &wall, c.normal, 0.)
                .is_ok_and(|gap| gap > 0.)
        })
}

fn incident(shape: AffineBox, p: DVec3, bound: f64) -> Option<[DVec3; 3]> {
    let [a, b, c] = shape.edges;
    let inverse = glam::DMat3::from_cols(a, b, c).inverse();
    if !inverse.is_finite() {
        return None;
    }
    let q = inverse * (p - shape.center);
    let mut result = [DVec3::ZERO; 3];
    for (k, axis) in result.iter_mut().enumerate() {
        let row = inverse.transpose().col(k);
        let distance = (q[k].abs() - 1.) / row.length();
        if !distance.is_finite() || distance > bound {
            return None;
        }
        if distance.abs() <= bound {
            *axis = row.normalize() * q[k].signum();
        }
    }
    Some(result)
}

/// Return the moving side which opens *into* the solid at this fixed point.
/// At a same-facing tie the inner plane after positive time is the static
/// side. Opposite or multiple changing sides have no such unique branch.
pub(in crate::liquid_runtime) fn branch(
    body: ContactBody,
    template: AffineBox,
    obstacle: AffineBox,
    geometry: RigidSupportPoint,
) -> Option<StationaryCorner> {
    let q = body
        .spin
        .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation));
    let shape = AffineBox {
        center: DVec3::from_array(body.motion.position) + rotate_vector(q, template.center),
        edges: template.edges.map(|e| rotate_vector(q, e)),
    };
    let contact = geometry.support.contact;
    let p = DVec3::from_array(contact.point);
    let n = DVec3::from_array(contact.normal);
    let bound = geometry.admission_error_m;
    if bound <= 0. || !bound.is_finite() || !n.is_finite() {
        return None;
    }
    let moving = incident(
        shape,
        p,
        bound + geometry.tolerance_m + 1024. * f64::EPSILON * (1. + p.length()),
    )?;
    let fixed = incident(obstacle, p, bound)?;
    let radius = shape
        .edges
        .iter()
        .chain(obstacle.edges.iter())
        .map(|e| e.length())
        .sum::<f64>();
    let parallel = (bound / radius).clamp(ROUNDOFF, 1e-8);
    let aligned = |a: DVec3, b: DVec3| (a - b).length() <= parallel;
    if !moving.iter().any(|&face| aligned(face, -n)) || !fixed.iter().any(|&face| aligned(face, n))
    {
        return None;
    }
    let velocity = DVec3::from_array(body.point_velocity(contact.point).ok()?);
    let guard = ROUNDOFF + parallel * velocity.length();
    let mut release = None;
    for (axis, &side) in moving.iter().enumerate() {
        let speed = velocity.dot(side);
        if speed.abs() <= guard {
            continue;
        }
        if speed < 0.
            || side.dot(n).abs() > parallel
            || !fixed.iter().any(|&face| aligned(face, side))
            || release.replace(axis).is_some()
        {
            return None;
        }
    }
    (release.is_some() || fixed.into_iter().all(|plane| plane != DVec3::ZERO))
        .then_some(StationaryCorner { released: release })
}
