//! Part-pair contact manifolds and aggregate contact queries between a
//! composite and static/dynamic shapes.
//!
//! The pair helpers delegate to the exact round-17 cores: SAT OBB-OBB
//! manifolds ([`crate::oriented_3d`]) and capsule-OBB, capsule-capsule,
//! sphere-OBB and capsule-sphere contacts ([`crate::oriented_capsule_3d`]).
//! Every returned normal points from the first shape toward the second shape.
use super::body::{OrientedCompositeBody3D, StaticOrientedComposite3D};
use super::part::{
    CompositePart, CompositeWorldShape, canonical_perpendicular, normalize3, part_pair_tolerance,
    quat_from_y_axis,
};
use crate::math::{add, finite3, norm, scale, sub};
use crate::oriented_3d::{
    Obb3, ObbBody3D, StaticObb3D, quat_rotate, sat_manifold_with_tolerance,
    sphere_obb_manifold_with_tolerance, world_to_local,
};
use crate::oriented_capsule_3d::{
    OrientedBox3D, OrientedCapsule3, OrientedCapsuleBody3D, StaticOrientedCapsule3D,
    capsule_capsule_contact_with_tolerance, capsule_obb_contact_with_tolerance,
    capsule_sphere_contact_with_tolerance,
};
use crate::sphere_3d::{SphereBody3D, StaticSphere3D};

/// One world-space contact point of a part-pair manifold.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct PartContactPoint {
    pub position: [f64; 3],
    pub penetration: f64,
}

/// Deterministic part-pair contact manifold: unit normal from the first shape
/// toward the second shape and up to four world-space contact points.
#[derive(Clone, Copy, Debug)]
pub(super) struct PartManifold {
    pub normal: [f64; 3],
    pub points: [PartContactPoint; 4],
    pub count: usize,
}

fn oriented_box(obb: Obb3) -> OrientedBox3D {
    OrientedBox3D {
        center: obb.center,
        half_extents: obb.half_extents,
        orientation: obb.rotation,
    }
}

/// One world-space contact point of a composite contact query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompositeContactPoint {
    /// World-space contact position.
    pub position: [f64; 3],
    /// Contact position in the first composite's body frame.
    pub local_position: [f64; 3],
    /// Contact position in the target's local frame (target body frame for a
    /// composite; box frame, `+Y`-axis capsule frame or centre-relative offset
    /// for a sphere).
    pub target_local_position: [f64; 3],
    /// Penetration depth (negative inside the contact tolerance band).
    pub penetration: f64,
}

/// Contacts between one part of the first composite and one target part.
#[derive(Clone, Debug, PartialEq)]
pub struct CompositePartContact {
    /// Part index in the first composite.
    pub part_a: usize,
    /// Part index in a composite target; `None` for a single-shape target.
    pub part_b: Option<usize>,
    /// Unit contact normal pointing from the first composite toward the target.
    pub normal: [f64; 3],
    /// `max` of both participants' restitution.
    pub restitution: f64,
    /// Fixed surface friction when the target is static, otherwise the larger
    /// friction of the two dynamic participants.
    pub friction: f64,
    /// Contact points in the pair's deterministic order.
    pub points: Vec<CompositeContactPoint>,
}

/// Aggregated contact result between a composite and a target, ordered by
/// `(part_a, part_b)` (or target part order for composite targets).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompositeContactManifold {
    pub contacts: Vec<CompositePartContact>,
}

impl CompositeContactManifold {
    /// True when no part pair is within its contact tolerance band.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.contacts.is_empty()
    }

    /// Number of contact points over all part pairs.
    #[must_use]
    pub fn total_points(&self) -> usize {
        self.contacts
            .iter()
            .map(|contact| contact.points.len())
            .sum()
    }

    /// Largest penetration over all points (`None` when there are no points).
    #[must_use]
    pub fn max_penetration(&self) -> Option<f64> {
        self.contacts
            .iter()
            .flat_map(|contact| contact.points.iter().map(|point| point.penetration))
            .fold(None, |best: Option<f64>, value| {
                Some(best.map_or(value, |current| current.max(value)))
            })
    }
}

/// Exact contact manifold between two world shapes with an explicit tolerance
/// band. The normal points from `a` toward `b`.
pub(super) fn part_pair_manifold(
    a: CompositeWorldShape,
    b: CompositeWorldShape,
    tolerance: f64,
) -> Option<PartManifold> {
    if !a.valid() || !b.valid() || !tolerance.is_finite() || tolerance < 0.0 {
        return None;
    }
    match (a, b) {
        (CompositeWorldShape::Box(box_a), CompositeWorldShape::Box(box_b)) => {
            let manifold = sat_manifold_with_tolerance(box_a, box_b, tolerance)?;
            Some(PartManifold {
                normal: manifold.normal,
                points: std::array::from_fn(|index| {
                    let point = manifold.points[index.min(3)];
                    PartContactPoint {
                        position: point.position,
                        penetration: point.penetration,
                    }
                }),
                count: manifold.count,
            })
        }
        (CompositeWorldShape::Capsule(capsule_a), CompositeWorldShape::Box(box_b)) => {
            let manifold =
                capsule_obb_contact_with_tolerance(capsule_a, oriented_box(box_b), tolerance)?;
            Some(from_capsule_manifold(manifold, 1.0))
        }
        (CompositeWorldShape::Box(box_a), CompositeWorldShape::Capsule(capsule_b)) => {
            let manifold =
                capsule_obb_contact_with_tolerance(capsule_b, oriented_box(box_a), tolerance)?;
            Some(from_capsule_manifold(manifold, -1.0))
        }
        (CompositeWorldShape::Capsule(capsule_a), CompositeWorldShape::Capsule(capsule_b)) => {
            let manifold = capsule_capsule_contact_with_tolerance(capsule_a, capsule_b, tolerance)?;
            Some(from_capsule_manifold(manifold, 1.0))
        }
        (CompositeWorldShape::Box(box_a), CompositeWorldShape::Sphere { center, radius }) => {
            let manifold = sphere_obb_manifold_with_tolerance(center, radius, box_a, tolerance)?;
            // The sphere-OBB helper reports the normal from the sphere toward
            // the box; flip it so the normal points from the box to the sphere.
            Some(PartManifold {
                normal: scale(manifold.normal, -1.0),
                points: [PartContactPoint {
                    position: manifold.points[0].position,
                    penetration: manifold.points[0].penetration,
                }; 4],
                count: 1,
            })
        }
        (CompositeWorldShape::Sphere { center, radius }, CompositeWorldShape::Box(box_b)) => {
            let manifold = sphere_obb_manifold_with_tolerance(center, radius, box_b, tolerance)?;
            Some(PartManifold {
                normal: manifold.normal,
                points: [PartContactPoint {
                    position: manifold.points[0].position,
                    penetration: manifold.points[0].penetration,
                }; 4],
                count: 1,
            })
        }
        (
            CompositeWorldShape::Capsule(capsule_a),
            CompositeWorldShape::Sphere { center, radius },
        ) => {
            let manifold =
                capsule_sphere_contact_with_tolerance(capsule_a, center, radius, tolerance)?;
            Some(from_capsule_manifold(manifold, 1.0))
        }
        (
            CompositeWorldShape::Sphere { center, radius },
            CompositeWorldShape::Capsule(capsule_b),
        ) => {
            let manifold =
                capsule_sphere_contact_with_tolerance(capsule_b, center, radius, tolerance)?;
            Some(from_capsule_manifold(manifold, -1.0))
        }
        (
            CompositeWorldShape::Sphere {
                center: center_a,
                radius: radius_a,
            },
            CompositeWorldShape::Sphere {
                center: center_b,
                radius: radius_b,
            },
        ) => sphere_sphere_manifold(center_a, radius_a, center_b, radius_b, tolerance),
    }
}

fn from_capsule_manifold(
    manifold: crate::oriented_capsule_3d::ContactManifold3D,
    normal_sign: f64,
) -> PartManifold {
    let mut points = [PartContactPoint::default(); 4];
    let count = manifold.count.min(2);
    for (index, slot) in points.iter_mut().enumerate().take(count) {
        let point = manifold.points[index];
        *slot = PartContactPoint {
            position: point.position,
            penetration: point.penetration,
        };
    }
    PartManifold {
        normal: scale(manifold.normal, normal_sign),
        points,
        count,
    }
}

fn sphere_sphere_manifold(
    center_a: [f64; 3],
    radius_a: f64,
    center_b: [f64; 3],
    radius_b: f64,
    tolerance: f64,
) -> Option<PartManifold> {
    let delta = sub(center_b, center_a);
    let distance = norm(delta);
    if !distance.is_finite() || distance > radius_a + radius_b + tolerance {
        return None;
    }
    let normal = if distance > 1e-12 {
        scale(delta, distance.recip())
    } else {
        canonical_perpendicular([0.0, 0.0, 1.0])
    };
    let penetration = radius_a + radius_b - distance;
    let position = add(center_a, scale(normal, radius_a - 0.5 * penetration));
    if !finite3(normal) || !finite3(position) || !penetration.is_finite() {
        return None;
    }
    Some(PartManifold {
        normal,
        points: [
            PartContactPoint {
                position,
                penetration,
            },
            PartContactPoint::default(),
            PartContactPoint::default(),
            PartContactPoint::default(),
        ],
        count: 1,
    })
}

/// Target local frame used to report `target_local_position`.
#[derive(Clone, Copy, Debug)]
enum TargetFrame {
    Box(Obb3),
    Capsule {
        center: [f64; 3],
        orientation: [f64; 4],
    },
    Sphere {
        center: [f64; 3],
    },
    Composite {
        center: [f64; 3],
        orientation: [f64; 4],
    },
}

impl TargetFrame {
    fn local(self, point: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Box(obb) => obb.world_to_local(point),
            Self::Capsule {
                center,
                orientation,
            }
            | Self::Composite {
                center,
                orientation,
            } => world_to_local(center, orientation, point),
            Self::Sphere { center } => sub(point, center),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct TargetPart {
    shape: CompositeWorldShape,
    part_index: Option<usize>,
    frame: TargetFrame,
    restitution: f64,
    friction: f64,
    fixed: bool,
}

fn capsule_world_shape(
    center: [f64; 3],
    orientation: [f64; 4],
    radius: f64,
    half_segment: f64,
) -> (CompositeWorldShape, [f64; 4]) {
    if half_segment == 0.0 {
        (CompositeWorldShape::Sphere { center, radius }, orientation)
    } else {
        let axis = normalize3(quat_rotate(orientation, [0.0, 1.0, 0.0])).unwrap_or([0.0, 1.0, 0.0]);
        (
            CompositeWorldShape::Capsule(OrientedCapsule3 {
                center,
                axis,
                half_segment,
                radius,
            }),
            orientation,
        )
    }
}

fn static_capsule_target(fixed: &StaticOrientedCapsule3D) -> TargetPart {
    let (shape, _) = capsule_world_shape(
        fixed.center,
        quat_from_y_axis(fixed.axis),
        fixed.radius,
        fixed.half_segment,
    );
    let frame_orientation = quat_from_y_axis(fixed.axis);
    TargetPart {
        shape,
        part_index: None,
        frame: TargetFrame::Capsule {
            center: fixed.center,
            orientation: frame_orientation,
        },
        restitution: fixed.restitution,
        friction: fixed.friction,
        fixed: true,
    }
}

fn dynamic_capsule_target(body: &OrientedCapsuleBody3D) -> TargetPart {
    let (shape, _) = capsule_world_shape(
        body.center,
        body.orientation,
        body.radius,
        body.half_segment,
    );
    TargetPart {
        shape,
        part_index: None,
        frame: TargetFrame::Capsule {
            center: body.center,
            orientation: body.orientation,
        },
        restitution: body.restitution,
        friction: body.friction,
        fixed: false,
    }
}

fn static_composite_targets(fixed: &StaticOrientedComposite3D) -> Vec<TargetPart> {
    fixed
        .shape
        .parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            composite_target_part(part, index, fixed.center, fixed.orientation, true)
        })
        .collect()
}

fn dynamic_composite_targets(body: &OrientedCompositeBody3D) -> Vec<TargetPart> {
    body.shape
        .parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            composite_target_part(part, index, body.center, body.orientation, false)
        })
        .collect()
}

fn composite_target_part(
    part: &CompositePart,
    index: usize,
    center: [f64; 3],
    orientation: [f64; 4],
    fixed: bool,
) -> TargetPart {
    TargetPart {
        shape: part.world_shape(center, orientation),
        part_index: Some(index),
        frame: TargetFrame::Composite {
            center,
            orientation,
        },
        restitution: part.restitution,
        friction: part.friction,
        fixed,
    }
}

fn aggregate_against_targets(
    body: &OrientedCompositeBody3D,
    targets: &[TargetPart],
) -> CompositeContactManifold {
    let mut result = CompositeContactManifold::default();
    if !body.valid() {
        return result;
    }
    for (part_a, part) in body.shape.parts.iter().enumerate() {
        let shape_a = part.world_shape(body.center, body.orientation);
        for target in targets {
            let tolerance = part_pair_tolerance(shape_a, target.shape);
            let Some(manifold) = part_pair_manifold(shape_a, target.shape, tolerance) else {
                continue;
            };
            let points = (0..manifold.count)
                .map(|index| {
                    let point = manifold.points[index];
                    CompositeContactPoint {
                        position: point.position,
                        local_position: world_to_local(
                            body.center,
                            body.orientation,
                            point.position,
                        ),
                        target_local_position: target.frame.local(point.position),
                        penetration: point.penetration,
                    }
                })
                .collect();
            result.contacts.push(CompositePartContact {
                part_a,
                part_b: target.part_index,
                normal: manifold.normal,
                restitution: part.restitution.max(target.restitution),
                friction: if target.fixed {
                    target.friction
                } else {
                    part.friction.max(target.friction)
                },
                points,
            });
        }
    }
    result
}

/// Contacts between a composite and a static oriented box. Normals point from
/// the composite toward the static box.
#[must_use]
pub fn composite_static_obb_contacts(
    body: &OrientedCompositeBody3D,
    fixed: &StaticObb3D,
) -> CompositeContactManifold {
    let obb = fixed.obb();
    let targets = [TargetPart {
        shape: CompositeWorldShape::Box(obb),
        part_index: None,
        frame: TargetFrame::Box(obb),
        restitution: fixed.restitution,
        friction: fixed.friction,
        fixed: true,
    }];
    aggregate_against_targets(body, &targets)
}

/// Contacts between a composite and a static oriented capsule. Normals point
/// from the composite toward the capsule.
#[must_use]
pub fn composite_static_capsule_contacts(
    body: &OrientedCompositeBody3D,
    fixed: &StaticOrientedCapsule3D,
) -> CompositeContactManifold {
    aggregate_against_targets(body, &[static_capsule_target(fixed)])
}

/// Contacts between a composite and a static sphere. Normals point from the
/// composite toward the sphere.
#[must_use]
pub fn composite_static_sphere_contacts(
    body: &OrientedCompositeBody3D,
    fixed: &StaticSphere3D,
) -> CompositeContactManifold {
    let targets = [TargetPart {
        shape: CompositeWorldShape::Sphere {
            center: fixed.center,
            radius: fixed.radius,
        },
        part_index: None,
        frame: TargetFrame::Sphere {
            center: fixed.center,
        },
        restitution: fixed.restitution,
        friction: fixed.friction,
        fixed: true,
    }];
    aggregate_against_targets(body, &targets)
}

/// Contacts between a composite and a static composite. Normals point from the
/// dynamic composite toward the static composite.
#[must_use]
pub fn composite_static_composite_contacts(
    body: &OrientedCompositeBody3D,
    fixed: &StaticOrientedComposite3D,
) -> CompositeContactManifold {
    aggregate_against_targets(body, &static_composite_targets(fixed))
}

/// Contacts between a composite and a dynamic oriented box. Normals point from
/// the composite toward the box.
#[must_use]
pub fn composite_dynamic_obb_contacts(
    body: &OrientedCompositeBody3D,
    other: &ObbBody3D,
) -> CompositeContactManifold {
    let obb = Obb3::new(other.center, other.half_extents, other.orientation);
    let targets = [TargetPart {
        shape: CompositeWorldShape::Box(obb),
        part_index: None,
        frame: TargetFrame::Box(obb),
        restitution: other.restitution,
        friction: other.friction,
        fixed: false,
    }];
    aggregate_against_targets(body, &targets)
}

/// Contacts between a composite and a dynamic oriented capsule. Normals point
/// from the composite toward the capsule.
#[must_use]
pub fn composite_dynamic_capsule_contacts(
    body: &OrientedCompositeBody3D,
    other: &OrientedCapsuleBody3D,
) -> CompositeContactManifold {
    aggregate_against_targets(body, &[dynamic_capsule_target(other)])
}

/// Contacts between a composite and a dynamic sphere. Normals point from the
/// composite toward the sphere.
#[must_use]
pub fn composite_dynamic_sphere_contacts(
    body: &OrientedCompositeBody3D,
    other: &SphereBody3D,
) -> CompositeContactManifold {
    let targets = [TargetPart {
        shape: CompositeWorldShape::Sphere {
            center: other.center,
            radius: other.radius,
        },
        part_index: None,
        frame: TargetFrame::Sphere {
            center: other.center,
        },
        restitution: other.restitution,
        friction: other.friction,
        fixed: false,
    }];
    aggregate_against_targets(body, &targets)
}

/// Contacts between two dynamic composites. Normals point from `a` toward `b`;
/// pairs are ordered by `(part_a, part_b)`.
#[must_use]
pub fn composite_composite_contacts(
    a: &OrientedCompositeBody3D,
    b: &OrientedCompositeBody3D,
) -> CompositeContactManifold {
    aggregate_against_targets(a, &dynamic_composite_targets(b))
}

/// Minimum signed gap between a composite and a static oriented box over all
/// part pairs (positive separated, negative overlapping).
///
/// Box parts use the SAT gap; capsule parts use the exact segment-to-box
/// distance minus the capsule radius (which equals the true distance when the
/// core segment is outside the box and `-radius` when it touches or crosses).
#[must_use]
pub fn composite_static_obb_gap(body: &OrientedCompositeBody3D, fixed: &StaticObb3D) -> f64 {
    let target = fixed.obb();
    let mut best = f64::INFINITY;
    for shape in body.world_parts() {
        let gap = super::sweep::shape_pair_gap(shape, CompositeWorldShape::Box(target));
        best = best.min(gap);
    }
    if best == f64::INFINITY {
        f64::NAN
    } else {
        best
    }
}

/// Minimum signed gap between a composite and a static capsule.
#[must_use]
pub fn composite_static_capsule_gap(
    body: &OrientedCompositeBody3D,
    fixed: &StaticOrientedCapsule3D,
) -> f64 {
    let target = static_capsule_target(fixed).shape;
    let mut best = f64::INFINITY;
    for shape in body.world_parts() {
        let gap = super::sweep::shape_pair_gap(shape, target);
        best = best.min(gap);
    }
    if best == f64::INFINITY {
        f64::NAN
    } else {
        best
    }
}

/// Minimum signed distance between a composite and a static sphere.
#[must_use]
pub fn composite_static_sphere_gap(body: &OrientedCompositeBody3D, fixed: &StaticSphere3D) -> f64 {
    let target = CompositeWorldShape::Sphere {
        center: fixed.center,
        radius: fixed.radius,
    };
    let mut best = f64::INFINITY;
    for shape in body.world_parts() {
        let gap = super::sweep::shape_pair_gap(shape, target);
        best = best.min(gap);
    }
    if best == f64::INFINITY {
        f64::NAN
    } else {
        best
    }
}

/// Minimum signed gap between a composite and a static composite over all
/// part pairs.
#[must_use]
pub fn composite_static_composite_gap(
    body: &OrientedCompositeBody3D,
    fixed: &StaticOrientedComposite3D,
) -> f64 {
    composite_gap_against_targets(body, &static_composite_targets(fixed))
}

/// Minimum signed gap between two dynamic composites over all part pairs.
#[must_use]
pub fn composite_composite_gap(a: &OrientedCompositeBody3D, b: &OrientedCompositeBody3D) -> f64 {
    composite_gap_against_targets(a, &dynamic_composite_targets(b))
}

fn composite_gap_against_targets(body: &OrientedCompositeBody3D, targets: &[TargetPart]) -> f64 {
    let mut best = f64::INFINITY;
    for shape in body.world_parts() {
        for target in targets {
            let gap = super::sweep::shape_pair_gap(shape, target.shape);
            best = best.min(gap);
        }
    }
    if best == f64::INFINITY {
        f64::NAN
    } else {
        best
    }
}

/// True when any part of the composite is within or inside a static oriented
/// box (`composite_static_obb_gap <= 0`).
#[must_use]
pub fn composite_overlaps_static_obb(body: &OrientedCompositeBody3D, fixed: &StaticObb3D) -> bool {
    composite_static_obb_gap(body, fixed) <= 0.0
}

/// True when any part of the composite is within or inside a static capsule.
#[must_use]
pub fn composite_overlaps_static_capsule(
    body: &OrientedCompositeBody3D,
    fixed: &StaticOrientedCapsule3D,
) -> bool {
    composite_static_capsule_gap(body, fixed) <= 0.0
}

/// True when any part of the composite is within or inside a static sphere.
#[must_use]
pub fn composite_overlaps_sphere(body: &OrientedCompositeBody3D, fixed: &StaticSphere3D) -> bool {
    composite_static_sphere_gap(body, fixed) <= 0.0
}

/// True when any part of the composite is within or inside a static composite.
#[must_use]
pub fn composite_overlaps_static_composite(
    body: &OrientedCompositeBody3D,
    fixed: &StaticOrientedComposite3D,
) -> bool {
    composite_static_composite_gap(body, fixed) <= 0.0
}

/// True when two dynamic composites touch or overlap.
#[must_use]
pub fn composite_overlaps_composite(
    a: &OrientedCompositeBody3D,
    b: &OrientedCompositeBody3D,
) -> bool {
    composite_composite_gap(a, b) <= 0.0
}
