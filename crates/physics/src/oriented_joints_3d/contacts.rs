//! Part-pair contact manifolds and sequential-impulse contact solving for the
//! oriented joints world.
//!
//! The manifold helpers mirror [`crate::oriented_composite_3d`] and delegate to
//! the public primitives of [`crate::oriented_3d`] and
//! [`crate::oriented_capsule_3d`], so contact behaviour matches the existing
//! oriented cores. Contact constraints carry full 3x3 world inverse inertia
//! terms, a Cholesky multi-point normal block with a projected Gauss-Seidel
//! fallback, and a two-axis Coulomb friction disk.
use super::world::{Motion3, WORLD, World};
use super::{
    CONTACT_SKIN_FACTOR, CONTACT_TOLERANCE_FACTOR, MAX_CONTACTS_3D, OrientedJoints3dError,
    RESTITUTION_VELOCITY_THRESHOLD,
};
use crate::math::{add, cholesky_solve_in_place, cross, dot, finite3, norm, scale, sub};
use crate::oriented_3d::{Obb3, sat_manifold_with_tolerance, sphere_obb_manifold_with_tolerance};
use crate::oriented_capsule_3d::{
    ContactManifold3D, OrientedBox3D, capsule_capsule_contact_with_tolerance,
    capsule_obb_contact_with_tolerance, capsule_sphere_contact_with_tolerance,
};
use crate::oriented_composite_3d::CompositeWorldShape;
use crate::oriented_triangle_3d::{
    MAX_BROADPHASE_CANDIDATES_3D, TriangleMesh3D, shape_mesh_nearest,
    shape_triangle_contact_with_tolerance, triangle_contact_tolerance,
};

/// One world-space contact point and its penetration depth (negative inside
/// the tolerance band).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PartContactPoint {
    pub(crate) position: [f64; 3],
    pub(crate) penetration: f64,
}

/// Deterministic part-pair contact manifold: unit normal from the first shape
/// toward the second shape and up to four world-space contact points.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PartManifold {
    pub(crate) normal: [f64; 3],
    pub(crate) points: [PartContactPoint; 4],
    pub(crate) count: usize,
}

fn oriented_box(obb: Obb3) -> OrientedBox3D {
    OrientedBox3D {
        center: obb.center,
        half_extents: obb.half_extents,
        orientation: obb.rotation,
    }
}

fn from_capsule_manifold(manifold: ContactManifold3D, normal_sign: f64) -> PartManifold {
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
        World::canonical_perpendicular([0.0, 0.0, 1.0])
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

/// Exact contact manifold between two world shapes with an explicit tolerance
/// band. The normal points from `a` toward `b`.
pub(crate) fn part_pair_manifold(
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

/// Contact tolerance for two world part shapes: size-relative base tolerance
/// over the larger extent plus the thinner participant's contact skin.
pub(crate) fn part_pair_tolerance(a: CompositeWorldShape, b: CompositeWorldShape) -> f64 {
    let max_extent = a.max_extent().max(b.max_extent());
    let min_feature = a.min_feature().min(b.min_feature());
    (CONTACT_TOLERANCE_FACTOR * max_extent.max(1.0)).max(CONTACT_SKIN_FACTOR * min_feature)
}

/// One contact point with precomputed effective masses and impulse state.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ContactPointState {
    pub(crate) position: [f64; 3],
    pub(crate) r_a: [f64; 3],
    pub(crate) r_b: [f64; 3],
    pub(crate) a_cross_n: [f64; 3],
    pub(crate) b_cross_n: [f64; 3],
    pub(crate) a_n: [f64; 3],
    pub(crate) b_n: [f64; 3],
    pub(crate) a_t1: [f64; 3],
    pub(crate) b_t1: [f64; 3],
    pub(crate) a_t2: [f64; 3],
    pub(crate) b_t2: [f64; 3],
    pub(crate) k_n: f64,
    pub(crate) k_t11: f64,
    pub(crate) k_t12: f64,
    pub(crate) k_t22: f64,
    pub(crate) target_vn: f64,
    pub(crate) jn: f64,
    pub(crate) jt: [f64; 2],
}

/// One contact manifold constraint between two motion slots.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ContactConstraint {
    pub(crate) a: usize,
    pub(crate) b: usize,
    pub(crate) normal: [f64; 3],
    pub(crate) t1: [f64; 3],
    pub(crate) t2: [f64; 3],
    pub(crate) friction: f64,
    pub(crate) points: [ContactPointState; 4],
    pub(crate) count: usize,
}

/// Deterministic tangent basis `(t1, t2)` perpendicular to `normal`.
pub(crate) fn tangent_basis(normal: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let reference = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let raw = cross(normal, reference);
    let length = norm(raw);
    let t1 = scale(raw, 1.0 / length);
    let t2 = cross(normal, t1);
    (t1, t2)
}

fn clamp_disk(vector: [f64; 2], limit: f64) -> [f64; 2] {
    if !vector[0].is_finite() || !vector[1].is_finite() || limit <= 0.0 {
        return [0.0, 0.0];
    }
    let length = libm::hypot(vector[0], vector[1]);
    if length <= limit || length == 0.0 {
        vector
    } else {
        let factor = limit / length;
        [vector[0] * factor, vector[1] * factor]
    }
}

/// Collects and precomputes all contact constraints at the current poses:
/// sorted part-pair contacts first, then per-part static-mesh contacts in part
/// index and candidate-triangle order. Mesh contacts are material-less and use
/// the dynamic part's own friction/restitution, matching the mesh path of
/// [`crate::oriented_composite_3d`].
#[allow(clippy::too_many_lines)]
pub(crate) fn collect_contacts(
    world: &World,
    mesh: Option<&TriangleMesh3D>,
) -> Result<Vec<ContactConstraint>, OrientedJoints3dError> {
    let mut constraints = Vec::new();
    for (a, b) in world.contact_pairs() {
        let shape_a = world.world_shape(a);
        let shape_b = world.world_shape(b);
        let tolerance = part_pair_tolerance(shape_a, shape_b);
        let Some(manifold) = part_pair_manifold(shape_a, shape_b, tolerance) else {
            continue;
        };
        let owner_a = world.parts[a].owner;
        let owner_b = world.parts[b].owner;
        let restitution = world.parts[a].restitution.max(world.parts[b].restitution);
        // A fixed surface prescribes tangential friction; two dynamic bodies
        // use the larger friction.
        let friction = if owner_b == WORLD {
            world.parts[b].friction
        } else if owner_a == WORLD {
            world.parts[a].friction
        } else {
            world.parts[a].friction.max(world.parts[b].friction)
        };
        if constraints.len() >= MAX_CONTACTS_3D {
            return Err(OrientedJoints3dError::Capacity);
        }
        let motion_a = world.motions[owner_a];
        let motion_b = world.motions[owner_b];
        let normal = manifold.normal;
        let (t1, t2) = tangent_basis(normal);
        let inv_sum = motion_a.inv_mass + motion_b.inv_mass;
        let mut points = [ContactPointState::default(); 4];
        let mut count = 0usize;
        for index in 0..manifold.count {
            let contact = manifold.points[index];
            if !finite3(contact.position) || !contact.penetration.is_finite() {
                return Err(OrientedJoints3dError::InvalidBody);
            }
            let arm_a = if owner_a == WORLD {
                [0.0; 3]
            } else {
                sub(contact.position, motion_a.com)
            };
            let arm_b = if owner_b == WORLD {
                [0.0; 3]
            } else {
                sub(contact.position, motion_b.com)
            };
            let a_cross_n = cross(arm_a, normal);
            let b_cross_n = cross(arm_b, normal);
            let a_n = motion_a.apply_inverse_inertia(a_cross_n);
            let b_n = motion_b.apply_inverse_inertia(b_cross_n);
            let a_cross_t1 = cross(arm_a, t1);
            let b_cross_t1 = cross(arm_b, t1);
            let a_cross_t2 = cross(arm_a, t2);
            let b_cross_t2 = cross(arm_b, t2);
            let a_t1 = motion_a.apply_inverse_inertia(a_cross_t1);
            let b_t1 = motion_b.apply_inverse_inertia(b_cross_t1);
            let a_t2 = motion_a.apply_inverse_inertia(a_cross_t2);
            let b_t2 = motion_b.apply_inverse_inertia(b_cross_t2);
            let k_n = inv_sum + dot(a_cross_n, a_n) + dot(b_cross_n, b_n);
            let k_t11 = inv_sum + dot(a_cross_t1, a_t1) + dot(b_cross_t1, b_t1);
            let k_t12 = dot(a_cross_t1, a_t2) + dot(b_cross_t1, b_t2);
            let k_t22 = inv_sum + dot(a_cross_t2, a_t2) + dot(b_cross_t2, b_t2);
            if !k_n.is_finite()
                || k_n <= 0.0
                || !k_t11.is_finite()
                || k_t11 <= 0.0
                || !k_t12.is_finite()
                || !k_t22.is_finite()
                || k_t22 <= 0.0
            {
                return Err(OrientedJoints3dError::InvalidBody);
            }
            let velocity_a = motion_a.point_velocity(arm_a);
            let velocity_b = motion_b.point_velocity(arm_b);
            let relative = sub(velocity_a, velocity_b);
            let normal_speed = dot(relative, normal);
            let target_vn = if normal_speed > RESTITUTION_VELOCITY_THRESHOLD {
                -restitution * normal_speed
            } else {
                0.0
            };
            points[count] = ContactPointState {
                position: contact.position,
                r_a: arm_a,
                r_b: arm_b,
                a_cross_n,
                b_cross_n,
                a_n,
                b_n,
                a_t1,
                b_t1,
                a_t2,
                b_t2,
                k_n,
                k_t11,
                k_t12,
                k_t22,
                target_vn,
                jn: 0.0,
                jt: [0.0; 2],
            };
            count += 1;
        }
        if count == 0 {
            continue;
        }
        constraints.push(ContactConstraint {
            a: owner_a,
            b: owner_b,
            normal,
            t1,
            t2,
            friction,
            points,
            count,
        });
    }
    if let Some(mesh) = mesh {
        collect_mesh_contacts(world, mesh, &mut constraints)?;
    }
    Ok(constraints)
}

/// Appends one contact constraint per dynamic part/triangle manifold against
/// the static mesh. The normal points from the part toward the triangle (the
/// same convention as pair contacts) and the world slot is `b`, so restitution,
/// friction, support-graph sleeping and contact-hull tests see mesh contacts as
/// ordinary fixed-surface constraints.
#[allow(clippy::too_many_lines)]
fn collect_mesh_contacts(
    world: &World,
    mesh: &TriangleMesh3D,
    constraints: &mut Vec<ContactConstraint>,
) -> Result<(), OrientedJoints3dError> {
    if mesh.is_empty() {
        return Ok(());
    }
    let mut examined = 0usize;
    let mut candidates: Vec<u32> = Vec::new();
    for part_index in 0..world.parts.len() {
        let part = world.parts[part_index];
        let owner_a = part.owner;
        if owner_a == WORLD {
            continue;
        }
        let shape = world.world_shape(part_index);
        let aabb = shape.aabb();
        let margin = world.tolerance_margin;
        let min = [
            aabb.center[0] - aabb.half_extents[0] - margin,
            aabb.center[1] - aabb.half_extents[1] - margin,
            aabb.center[2] - aabb.half_extents[2] - margin,
        ];
        let max = [
            aabb.center[0] + aabb.half_extents[0] + margin,
            aabb.center[1] + aabb.half_extents[1] + margin,
            aabb.center[2] + aabb.half_extents[2] + margin,
        ];
        mesh.query_aabb_raw(min, max, &mut candidates);
        examined += candidates.len();
        if examined > MAX_BROADPHASE_CANDIDATES_3D {
            return Err(OrientedJoints3dError::Capacity);
        }
        let motion_a = world.motions[owner_a];
        for &triangle_raw in &candidates {
            let triangle = mesh.triangle(triangle_raw as usize);
            let tolerance = triangle_contact_tolerance(shape, &triangle);
            let Some(manifold) = shape_triangle_contact_with_tolerance(shape, &triangle, tolerance)
            else {
                continue;
            };
            if constraints.len() >= MAX_CONTACTS_3D {
                return Err(OrientedJoints3dError::Capacity);
            }
            let normal = manifold.normal;
            if !finite3(normal) || (norm(normal) - 1.0).abs() > 1e-6 {
                return Err(OrientedJoints3dError::InvalidBody);
            }
            let (t1, t2) = tangent_basis(normal);
            let mut points = [ContactPointState::default(); 4];
            let mut count = 0usize;
            for index in 0..manifold.count {
                let contact = manifold.points[index];
                if !finite3(contact.position) || !contact.penetration.is_finite() {
                    return Err(OrientedJoints3dError::InvalidBody);
                }
                let arm_a = sub(contact.position, motion_a.com);
                let a_cross_n = cross(arm_a, normal);
                let a_n = motion_a.apply_inverse_inertia(a_cross_n);
                let a_cross_t1 = cross(arm_a, t1);
                let a_cross_t2 = cross(arm_a, t2);
                let a_t1 = motion_a.apply_inverse_inertia(a_cross_t1);
                let a_t2 = motion_a.apply_inverse_inertia(a_cross_t2);
                let k_n = motion_a.inv_mass + dot(a_cross_n, a_n);
                let k_t11 = motion_a.inv_mass + dot(a_cross_t1, a_t1);
                let k_t12 = dot(a_cross_t1, a_t2);
                let k_t22 = motion_a.inv_mass + dot(a_cross_t2, a_t2);
                if !k_n.is_finite()
                    || k_n <= 0.0
                    || !k_t11.is_finite()
                    || k_t11 <= 0.0
                    || !k_t12.is_finite()
                    || !k_t22.is_finite()
                    || k_t22 <= 0.0
                {
                    return Err(OrientedJoints3dError::InvalidBody);
                }
                let normal_speed = dot(motion_a.point_velocity(arm_a), normal);
                let target_vn = if normal_speed > RESTITUTION_VELOCITY_THRESHOLD {
                    -part.restitution * normal_speed
                } else {
                    0.0
                };
                points[count] = ContactPointState {
                    position: contact.position,
                    r_a: arm_a,
                    r_b: [0.0; 3],
                    a_cross_n,
                    b_cross_n: [0.0; 3],
                    a_n,
                    b_n: [0.0; 3],
                    a_t1,
                    b_t1: [0.0; 3],
                    a_t2,
                    b_t2: [0.0; 3],
                    k_n,
                    k_t11,
                    k_t12,
                    k_t22,
                    target_vn,
                    jn: 0.0,
                    jt: [0.0; 2],
                };
                count += 1;
            }
            if count == 0 {
                continue;
            }
            constraints.push(ContactConstraint {
                a: owner_a,
                b: WORLD,
                normal,
                t1,
                t2,
                friction: part.friction,
                points,
                count,
            });
        }
    }
    Ok(())
}

/// One mesh position-projection pass: pushes each penetrating dynamic part out
/// of the static triangle mesh along the nearest-triangle normal (same policy
/// as the composite mesh path).
pub(crate) fn project_mesh_once(
    world: &mut World,
    mesh: &TriangleMesh3D,
) -> Result<bool, OrientedJoints3dError> {
    if mesh.is_empty() {
        return Ok(false);
    }
    let mut corrected = false;
    for part_index in 0..world.parts.len() {
        let owner = world.parts[part_index].owner;
        if owner == WORLD || (!world.joints.is_empty() && world.motions[owner].sleeping) {
            continue;
        }
        let shape = world.world_shape(part_index);
        let Some((gap, normal, _)) = shape_mesh_nearest(shape, mesh) else {
            continue;
        };
        if !gap.is_finite() || !finite3(normal) {
            return Err(OrientedJoints3dError::InvalidBody);
        }
        if gap >= 0.0 {
            continue;
        }
        let penetration = -gap;
        let motion = &mut world.motions[owner];
        let shift = scale(normal, penetration);
        motion.center = sub(motion.center, shift);
        motion.com = sub(motion.com, shift);
        corrected = true;
    }
    Ok(corrected)
}

fn normal_velocity(motions: &[Motion3], constraint: &ContactConstraint, index: usize) -> f64 {
    let point = constraint.points[index];
    let velocity_a = motions[constraint.a].point_velocity(point.r_a);
    let velocity_b = motions[constraint.b].point_velocity(point.r_b);
    dot(sub(velocity_a, velocity_b), constraint.normal)
}

fn tangent_velocity(motions: &[Motion3], constraint: &ContactConstraint, index: usize) -> [f64; 2] {
    let point = constraint.points[index];
    let velocity_a = motions[constraint.a].point_velocity(point.r_a);
    let velocity_b = motions[constraint.b].point_velocity(point.r_b);
    let relative = sub(velocity_a, velocity_b);
    [dot(relative, constraint.t1), dot(relative, constraint.t2)]
}

fn apply_normal(
    motions: &mut [Motion3],
    constraint: &ContactConstraint,
    index: usize,
    impulse: f64,
) {
    let point = constraint.points[index];
    let normal = constraint.normal;
    let motion_a = &mut motions[constraint.a];
    motion_a.velocity = sub(
        motion_a.velocity,
        scale(normal, impulse * motion_a.inv_mass),
    );
    motion_a.angular_velocity = sub(motion_a.angular_velocity, scale(point.a_n, impulse));
    let motion_b = &mut motions[constraint.b];
    motion_b.velocity = add(
        motion_b.velocity,
        scale(normal, impulse * motion_b.inv_mass),
    );
    motion_b.angular_velocity = add(motion_b.angular_velocity, scale(point.b_n, impulse));
}

fn apply_tangent(
    motions: &mut [Motion3],
    constraint: &ContactConstraint,
    index: usize,
    impulse: [f64; 2],
) {
    let point = constraint.points[index];
    let vector = add(
        scale(constraint.t1, impulse[0]),
        scale(constraint.t2, impulse[1]),
    );
    let motion_a = &mut motions[constraint.a];
    motion_a.velocity = sub(motion_a.velocity, scale(vector, motion_a.inv_mass));
    motion_a.angular_velocity = sub(
        motion_a.angular_velocity,
        add(scale(point.a_t1, impulse[0]), scale(point.a_t2, impulse[1])),
    );
    let motion_b = &mut motions[constraint.b];
    motion_b.velocity = add(motion_b.velocity, scale(vector, motion_b.inv_mass));
    motion_b.angular_velocity = add(
        motion_b.angular_velocity,
        add(scale(point.b_t1, impulse[0]), scale(point.b_t2, impulse[1])),
    );
}

/// Tries a multi-point normal block solve; `None` falls back to projected
/// Gauss-Seidel.
fn try_normal_block(
    motions: &mut [Motion3],
    constraint: &mut ContactConstraint,
    count: usize,
) -> Option<bool> {
    let inv_sum = motions[constraint.a].inv_mass + motions[constraint.b].inv_mass;
    let mut matrix = [0.0_f64; 16];
    let mut rhs = [0.0_f64; 4];
    for i in 0..count {
        rhs[i] = normal_velocity(motions, constraint, i) - constraint.points[i].target_vn;
        for j in 0..count {
            matrix[i * count + j] = inv_sum
                + dot(constraint.points[i].a_cross_n, constraint.points[j].a_n)
                + dot(constraint.points[i].b_cross_n, constraint.points[j].b_n);
        }
    }
    for i in 0..count {
        for j in (i + 1)..count {
            let symmetric = 0.5 * (matrix[i * count + j] + matrix[j * count + i]);
            matrix[i * count + j] = symmetric;
            matrix[j * count + i] = symmetric;
        }
    }
    let max_diagonal = (0..count)
        .map(|i| matrix[i * count + i].abs())
        .fold(0.0_f64, f64::max);
    if !max_diagonal.is_finite() || max_diagonal <= 0.0 {
        return None;
    }
    let mut a = matrix;
    let mut b = rhs;
    let tolerance = 1e-12 * max_diagonal;
    if !cholesky_solve_in_place(&mut a, &mut b, count, tolerance) {
        a = matrix;
        for i in 0..count {
            a[i * count + i] += 1e-9 * max_diagonal;
        }
        b = rhs;
        if !cholesky_solve_in_place(&mut a, &mut b, count, tolerance) {
            return None;
        }
    }
    let mut next = [0.0_f64; 4];
    for i in 0..count {
        if !b[i].is_finite() {
            return None;
        }
        next[i] = constraint.points[i].jn + b[i];
        if !next[i].is_finite() || next[i] < 0.0 {
            return None;
        }
    }
    let mut changed = false;
    for i in 0..count {
        let delta = b[i];
        if delta != 0.0 {
            apply_normal(motions, constraint, i, delta);
            changed = true;
        }
        constraint.points[i].jn = next[i];
    }
    Some(changed)
}

fn solve_normal_pgs(
    motions: &mut [Motion3],
    constraint: &mut ContactConstraint,
    count: usize,
) -> bool {
    let mut changed = false;
    for index in 0..count {
        let residual =
            normal_velocity(motions, constraint, index) - constraint.points[index].target_vn;
        let delta = residual / constraint.points[index].k_n;
        let next = (constraint.points[index].jn + delta).max(0.0);
        let apply = next - constraint.points[index].jn;
        if apply != 0.0 {
            apply_normal(motions, constraint, index, apply);
            constraint.points[index].jn = next;
            changed = true;
        }
    }
    changed
}

fn solve_friction(
    motions: &mut [Motion3],
    constraint: &mut ContactConstraint,
    count: usize,
) -> bool {
    let mut changed = false;
    if constraint.friction <= 0.0 {
        return false;
    }
    for index in 0..count {
        let point = constraint.points[index];
        let slip = tangent_velocity(motions, constraint, index);
        let k11 = point.k_t11;
        let k12 = point.k_t12;
        let k22 = point.k_t22;
        let determinant = k11 * k22 - k12 * k12;
        let well_conditioned = determinant.is_finite()
            && determinant > 1e-12 * k11.abs().max(1.0) * k22.abs().max(1.0);
        let delta = if well_conditioned {
            let d1 = (slip[0] * k22 - k12 * slip[1]) / determinant;
            let d2 = (k11 * slip[1] - k12 * slip[0]) / determinant;
            if d1.is_finite() && d2.is_finite() {
                [d1, d2]
            } else {
                [slip[0] / k11, slip[1] / k22]
            }
        } else {
            [slip[0] / k11, slip[1] / k22]
        };
        let limit = constraint.friction * point.jn.max(0.0);
        let candidate = [point.jt[0] + delta[0], point.jt[1] + delta[1]];
        let clamped = clamp_disk(candidate, limit);
        let apply = [clamped[0] - point.jt[0], clamped[1] - point.jt[1]];
        if apply[0] != 0.0 || apply[1] != 0.0 {
            apply_tangent(motions, constraint, index, apply);
            constraint.points[index].jt = clamped;
            changed = true;
        }
    }
    changed
}

fn solve_contact_constraint(motions: &mut [Motion3], constraint: &mut ContactConstraint) -> bool {
    let count = constraint.count;
    let normal_changed = if count >= 2 {
        match try_normal_block(motions, constraint, count) {
            Some(changed) => changed,
            None => solve_normal_pgs(motions, constraint, count),
        }
    } else {
        solve_normal_pgs(motions, constraint, count)
    };
    let friction_changed = solve_friction(motions, constraint, count);
    normal_changed || friction_changed
}

/// Runs one projected Gauss-Seidel pass over all contact constraints.
/// Returns `true` when any impulse changed.
pub(crate) fn solve_contacts_once(
    world: &mut World,
    constraints: &mut [ContactConstraint],
) -> bool {
    let mut changed = false;
    let skip_sleeping = !world.joints.is_empty();
    for constraint in constraints.iter_mut() {
        if skip_sleeping
            && (world.motions[constraint.a].sleeping || world.motions[constraint.b].sleeping)
        {
            continue;
        }
        changed |= solve_contact_constraint(&mut world.motions, constraint);
    }
    changed
}

/// Runs one contact position-projection pass: pushes overlapping part pairs
/// apart along the manifold normal split by inverse mass. Returns `true` when
/// any body moved.
pub(crate) fn project_contacts_once(world: &mut World) -> bool {
    let mut corrected = false;
    for (a, b) in world.contact_pairs() {
        let shape_a = world.world_shape(a);
        let shape_b = world.world_shape(b);
        let tolerance = part_pair_tolerance(shape_a, shape_b);
        let Some(manifold) = part_pair_manifold(shape_a, shape_b, tolerance) else {
            continue;
        };
        let penetration = manifold
            .points
            .iter()
            .take(manifold.count)
            .fold(0.0_f64, |best, point| best.max(point.penetration));
        if penetration <= 0.0 {
            continue;
        }
        let owner_a = world.parts[a].owner;
        let owner_b = world.parts[b].owner;
        if !world.joints.is_empty()
            && (world.motions[owner_a].sleeping || world.motions[owner_b].sleeping)
        {
            continue;
        }
        let inv_a = world.motions[owner_a].inv_mass;
        let inv_b = world.motions[owner_b].inv_mass;
        let total = inv_a + inv_b;
        if total <= 0.0 || !total.is_finite() {
            continue;
        }
        let split = penetration / total;
        let normal = manifold.normal;
        if inv_a > 0.0 {
            let shift = scale(normal, split * inv_a);
            let motion = &mut world.motions[owner_a];
            motion.com = sub(motion.com, shift);
            motion.center = sub(motion.center, shift);
            corrected = true;
        }
        if inv_b > 0.0 {
            let shift = scale(normal, split * inv_b);
            let motion = &mut world.motions[owner_b];
            motion.com = add(motion.com, shift);
            motion.center = add(motion.center, shift);
            corrected = true;
        }
    }
    corrected
}
